//! Pins for lane `impl/w10-guest-tick` — the w9 follow-up that
//! supplies the interrupt *source* w9 proved was missing. The lane
//! runs the linux-guest carrier (`vmm_smoke` + Alpine vmlinuz-virt
//! 6.6.14-0-virt + initramfs) under `-accel kvm -cpu host` on QEMU
//! 6.2 nested-VMX.
//!
//! Verdict: **bounded-advanced** — the named bound is dead. The guest
//! no longer parks inside `Calibrating delay loop`: CPUID leaves
//! 0x15/0x16 give `cpu_khz_from_cpuid` a real lpj preset, so the
//! guest prints `Calibrating delay loop (skipped), value calculated
//! using timer frequency.. 4800.00 BogoMIPS (lpj=24000000)` — the
//! same path a bare QEMU boot takes. The LAPIC device model then
//! feeds the later waits: the guest programs the xAPIC MMIO window
//! at `0xFEE0_0000` (`x2apic: IRQ remapping doesn't support X2APIC
//! mode` → flat xAPIC), `mmio_sync` polls SVR/LVTT/DCR/ICR/TMICT each
//! exit into one register file, the TSC-deadline MSR `0x6E0` arms the
//! tick, and `w10 inject vec=0xec` streams into the guest's own
//! LAPIC-timer vector — interrupts land, jiffies advance, the boot
//! streams to `Freeing unused kernel image (initmem) memory: 2636K`
//! (266 s guest-time) before parking in `kernel_init_freeable`.
//!
//! Run-proven findings the model records:
//!
//! - xAPIC MMIO is the live interface — the w9 stub page is committed
//!   guest RAM, so register stores land verbatim; `mmio_sync` maps
//!   them `off/0x10 + 0x800` onto the x2APIC register file and the
//!   leg writes the live TMCCT back to `+0x390`.
//! - TSC-deadline is the load-bearing mode — the guest writes
//!   ABSOLUTE host-TSC deadlines; the model (re-aimed w24) compares
//!   the armed deadline against the guest's real TSC at each
//!   `tick()` so the fire lands at the armed expiry.
//!   (The w10-era `tsc_accum` anchor that fired every arm ~1 exit
//!   later was the w24 root-cause -- see docs/tracku/W24_GUEST_TICK.)
//! - CPUID leaf 0x80000001 EDX bit27 (RDTSCP) is masked — the guest
//!   alternatives patched `rdtsc_ordered` onto `0f 01 f9`, which #UDs
//!   in L2 without enable-RDTSCP in the vmcs12 (swapper died,
//!   `Attempted to kill init`).
//! - Trapped exceptions are reflected: the EXCEPTION arm calls
//!   `vm_inject_interrupt(vm_cptr, vector)` and the kernel encoder
//!   types vector 2 → NMI, <32 → hardware-exception, >=32 → external.
//! - ICR sends are a third source: `note_icr` delivers Self(1)/
//!   All-inc(2) shorthands, refuses All-but-self(3), accepts targeted
//!   sends whose flat-logical dest carries the BSP bit — the
//!   `local IPI` NMI selftest is a targeted `__apic_send_IPI_mask`,
//!   not a self shorthand.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str = "kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w10-guest-tick.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W10_GUEST_TICK.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The lane ran the W3 linux-guest carrier runner unchanged —
    /// its shape is pinned so a silent runner drift can't quietly
    /// void the evidence.
    #[test]
    fn runner_shape_and_env_probe() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "/dev/kvm",
            "nested-VMX-KVM-Intel",
            "linux-guest-carrier",
            "carrier_cpu=",
            "--release",
            "bzImage",
            "_terminal_marker=observed",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }

    /// The serial evidence is a single ordered chain: VMXON →
    /// vmlaunch → the guest's own boot stream → the lpj preset line
    /// → the APIC mode decision → the NMI testsuite → kernel-init
    /// completion → the park census → the run's own done record.
    #[test]
    fn leg_serial_chain_ordered() {
        let log = read_anchor(LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "Linux version 6.6.14-0-virt",
            "printk: console [ttyS0] enabled",
            "x2apic: IRQ remapping doesn't support X2APIC mode",
            "Calibrating delay loop (skipped)",
            "remote IPI",
            "local IPI",
            "Freeing unused kernel image (initmem) memory",
            "[vmm_smoke] w4 run done: exits=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The named bound is dead AND the delivery evidence is in the
    /// stream: timer interrupts land on the guest's LAPIC vector, the
    /// guest re-arms the TSC-deadline MSR between fires, and the boot
    /// reached the end of kernel init — past every park w9 named.
    #[test]
    fn bound_dead_delivery_proven() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("Calibrating delay loop (skipped)"),
            "the w10 bound line is missing"
        );
        assert!(
            log.contains("w10 inject vec=0xec"),
            "no LAPIC timer inject in the stream"
        );
        assert!(
            log.contains("Freeing unused kernel image (initmem)"),
            "kernel init never completed"
        );
        assert!(
            !log.contains("Attempted to kill init!"),
            "the rdtscp #UD panic is present — a regression"
        );
    }

    /// The CPUID block in consumer.rs: the lpj preset leaves (0x15
    /// crystal→2400 MHz, 0x16 base) that skip the calibration wait,
    /// and RDTSCP masked off leaf 0x80000001.
    #[test]
    fn consumer_cpuid_ticks_present() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "0x15 =>",
            "25_000_000",
            "0x16 =>",
            "(2400, 2400, 0, 0)",
            "0x8000_0001",
            "RDTSCP",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// The LAPIC device model — xAPIC MMIO shadow-poll onto the
    /// x2APIC register file, the TSC-deadline anchor, and the ICR
    /// send decode (self/all-inc, all-but-self refused, flat-logical
    /// BSP-bit targeted sends accepted).
    #[test]
    fn lapic_model_present() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "pub fn mmio_sync",
            "MMIO_ICRL",
            "MMIO_TMCCT",
            "LAPIC_TSCD_MSR",
            "self.tsc_deadline = value;",
            "fn note_icr",
            "take_nmi",
            "take_ipi",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// The inject encoding in vmxrun.rs — vector→event-type map:
    /// 2 → NMI (2), <32 → hardware-exception (3), else external (0)
    /// — consumed into VMCS_CTRL_VM_ENTRY_INTR_INFO 0x4016.
    #[test]
    fn inject_encoding_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in ["0x4016", "vector == 2", "vector < 32", "(1u64 << 31)"] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "vm_inject_interrupt(vm_cptr",
            "lapic.take_nmi()",
            "lapic.due()",
            "w10 icr v=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The lane doc names the tick model, the CPUID work, the
    /// exception reflection, the ICR decode, and the honest bound.
    #[test]
    fn lane_doc_names_model_and_bound() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "LAPIC",
            "TSC-deadline",
            "0xFEE0_0000",
            "RDTSCP",
            "local IPI",
            "Calibrating delay loop",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census 554 (553 + this lane's row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w10-guest-tick |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w10_guest_tick;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "impl/w10-guest-tick", "GATES", "BOUNDED-ADVANCED"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            1008, /* heal (integrator, w25-sched-affinity union tip): TRACK-U | rows 1007 -> 1008 (w25-sched-affinity END row) */ /* heal (integrator, rev-w25-sendfile union tip): TRACK-U | rows 1006 -> 1007 (w25-sendfile-rev END row) */ /* heal (integrator, rev-w25-statx union tip): TRACK-U | rows 1005 -> 1006 (w25-statx-rev END row) */ /* heal (integrator, w25-sendfile union tip): TRACK-U | rows 1004 -> 1005 (w25-sendfile END row) */ /* heal (integrator, w25-irq-delivery-fixes union tip): TRACK-U | rows 1003 -> 1004 (irq-fixes END row) */ /* heal (integrator, w25-statfs union tip): TRACK-U | rows 997 -> 998 (w25-statfs END row) */ /* heal (integrator, rev-w25-vfs-links union tip): TRACK-U | rows 996 -> 997 (rev-vfs-links END row) */ /* heal (integrator, corr-w25-futex union tip): TRACK-U | rows 995 -> 996 (corr-futex END row) */ /* heal (integrator, ext-timer union tip): TRACK-U | rows 625 -> 995 (cascade of later lane END rows; same census class as the sibling r_rev_w10 pin) */ /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 554 -> 565 — both merged chains admitted at sweep tip */
            /* this lane's END row */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w10_guest_tick::evidence_and_bookkeeping): == 1008 -> >= 1008 -- rows-through-lane; later END rows appended  */);
    }
}
