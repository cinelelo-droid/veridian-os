//! Pins for lane `impl/w9-native-halt-console` — the w8 follow-up
//! that root-caused and closed the VeridianOS-side defect behind the
//! silent `native_halt` park (rip `0xffffffff8107d59d`, exits=349,
//! `guest_bytes=0`): the leg ran the linux-guest carrier
//! (`vmm_smoke` + Alpine vmlinuz-virt 6.6.14-0-virt + initramfs)
//! under `-accel kvm -cpu host` on QEMU 6.2 nested-VMX.
//!
//! Verdict: **bounded-advanced** — the named defect is dead. The
//! park was NOT an interrupt wait: the halt census showed IF=0 with
//! return addresses in `.init.text` — `early_idt_handler`'s
//! terminal halt on a `ud2` at `__fortify_panic("detected buffer
//! overflow in memset")`, reached from
//! `panic("Attempted to kill the idle task!")` after the
//! ring-buffer per-cpu allocator computed `kzalloc(0)` —
//! `boot_cpu_data.x86_cache_alignment` (`cpuinfo_x86 +0xdc`, gpa
//! `0x25ab7bc`) read 0. A 3-cell watch proved the guest itself
//! wrote `0x40` there at exit 24 (`early_cpu_init`), then
//! `identify_cpu` overwrote it by exit ~68 — recomputing the
//! alignment from the leg's emulated CPUID leaves, which returned
//! **zeros** for the cache-geometry fields: leaf-1 EBX (CLFLUSH
//! size 15:8), leaf 4 (deterministic cache params), leaf
//! `0x80000006` (L2 info). Fixed in `cpuid_result`: leaf1
//! `ebx=(1<<16)|(8<<8)` (1 proc, 64-byte lines), leaf4 sub0 =
//! `(0x21, 0x0140_003f, 0x3ff, 0)` (L1 data/64B), leaf
//! `0x80000006` = `(0, 0, 0x0400_0840, 0)` (L2 1MiB/8-way/64B).
//!
//! The guest now streams **85 `[guest]` lines** — `Linux version
//! 6.6.14-0-virt` through `printk: console [ttyS0] enabled`, IRQ
//! remap, `tsc: Unable to calibrate`, `Calibrating delay loop...`
//! — a live console, the mission target. Interrupt *delivery* was
//! built and proven (`vm_inject_interrupt` →
//! `VMCS_CTRL_VM_ENTRY_INTR_INFO` 0x4016; vectors 0x20/0x30 →
//! guest "No irq handler", 0xec → "Spurious LAPIC timer",
//! 0xef → "Spurious interrupt") — what is missing is an interrupt
//! *source*: LAPIC LVT/TMICT/TSC-deadline-MSR, IO-APIC IRQ0, and
//! HPET are all unemulated. Named bound: the guest spins on
//! jiffies `0x824079c0` inside the per-cpu-init delay loop at
//! `rip=0xffffffff8100247a` (IF=1), serviced by VMX-preemption
//! (reason 0x34) exits alone — it awaits a clock tick no device
//! model produces. `/init` marker absent (pinned negative).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str = "kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w9-native-halt-console.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W9_NATIVE_HALT_CONSOLE.md";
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

    /// The leg's serial evidence is a single ordered chain: real
    /// VMXON -> vmlaunch -> the staged plan -> the watch catching
    /// `early_cpu_init`'s own `0x40` write -> clean EFER image ->
    /// guest console streaming -> ttyS0 enabled -> the jiffies
    /// delay-loop park census -> final globals census.
    #[test]
    fn leg_serial_chain_ordered() {
        let log = read_anchor(LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "[vmm_smoke] w4 plan: ram=0x3400000",
            "[vmm_smoke] w9 watch g[0] pa=0x25ab7bc v=0x0",
            "efer=0xd01 entry_ctls=0x13fb",
            "[vmm_smoke] w9 watch g[0] pa=0x25ab7bc v=0x40",
            "Linux version 6.6.14-0-virt",
            "printk: console [ttyS0] enabled",
            "Calibrating delay loop...",
            "[vmm_smoke] w9 timer park census rip=",
            "[vmm_smoke] w9 idt vectors_present=144",
            "[vmm_smoke] w9 g[0]0xffffffff825ab7bc=0x40",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The defect classes are GONE from the leg: no INVPCID `ud2`,
    /// no fortify panic, no entry-fail storm inside guest execution,
    /// no park with `guest_bytes=0` — the guest's own console proves
    /// it. Pinned-negative: a future regression must re-derive them.
    #[test]
    fn defect_classes_absent() {
        let log = read_anchor(LOG);
        for gone in [
            "detected buffer overflow",
            "__fortify_panic",
            "Attempted to kill the idle task",
            "Kernel panic",
            "BUG: kernel NULL pointer dereference",
        ] {
            assert!(!log.contains(gone), "defect class present: {gone}");
        }
    }

    /// The guest DID reach a live console — the w8 bound
    /// (`guest_bytes=0`) is dead: 85 `[guest]` lines including
    /// `console [ttyS0] enabled`. But `/init` was NOT reached —
    /// the guest still parks, now on a missing tick source. Both
    /// halves are pinned.
    #[test]
    fn console_reached_init_marker_absent() {
        let log = read_anchor(LOG);
        let guest_lines = log.matches("[guest]").count();
        assert!(
            guest_lines >= 50,
            "expected a streamed console (>=50 guest lines), saw {guest_lines}"
        );
        assert!(
            log.contains("printk: console [ttyS0] enabled"),
            "ttyS0 enable line missing — console never went live"
        );
        assert!(
            !log.contains("VeridianOS Linux guest init reached"),
            "the /init marker is present — update the bound pins"
        );
    }

    /// The CPUID fix in consumer.rs: the cache-geometry leaves the
    /// guest's `identify_cpu` reads now return real values — leaf-1
    /// CLFLUSH=8, leaf-4 L1-data 64B, leaf-0x80000006 L2 1MiB/8-way.
    #[test]
    fn consumer_cpuid_cache_fix_present() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "(1 << 16) | (8 << 8)",
            "0x0140_003f",
            "0x8000_0006",
            "0x0400_0840",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// The inject plumbing: vm.rs doors + vmxrun.rs consumption into
    /// VM_ENTRY_INTR_INFO (0x4016) with the unconditional clear — a
    /// stale valid bit can never double-deliver.
    #[test]
    fn inject_plumbing_present() {
        let vm = read_anchor(VM_RS);
        for needle in ["fn inject_interrupt", "pending_vector", "staged_inject"] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let run = read_anchor(VMXRUN_RS);
        for needle in ["0x4016", "staged_inject", "(1u64 << 31)"] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
    }

    /// The leg's w9 census instrumentation — the evidence hooks the
    /// root-cause ran on (halt stack/IDT dump, cell watch, timer
    /// park census, inject cadence).
    #[test]
    fn leg_w9_instrumentation_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "[vmm_smoke] w9 halt:",
            "[vmm_smoke] w9 watch g[",
            "[vmm_smoke] w9 timer park census",
            "[vmm_smoke] w9 idt vectors_present=",
            "[vmm_smoke] w9 g[",
            "vm_inject_interrupt",
            "W9_IRQ_PERIOD",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The lane doc names the defect, the watch proof, the vector
    /// probes, and the honest bound.
    #[test]
    fn lane_doc_names_defects_and_bound() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "x86_cache_alignment",
            "0x25ab7bc",
            "CLFLUSH",
            "0x80000006",
            "__fortify_panic",
            "native_halt",
            "console [ttyS0] enabled",
            "LOCAL_TIMER_VECTOR",
            "0x824079c0",
            "0x8100247a",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census 534 (532 + impl + rev rows).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w9-native-halt-console |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w9_native_halt_console;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "impl/w9-native-halt-console",
            "GATES",
            "BOUNDED-ADVANCED",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-w9-native-halt-console): +1 impl END row + +1 rev END row onto integ 532 (this lane's END row) */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w9_native_halt_console::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
