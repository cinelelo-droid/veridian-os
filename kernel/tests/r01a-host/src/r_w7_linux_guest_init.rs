//! Pins for lane `feat/w7-linux-guest-init` — the KI-2 literal
//! `/init` retry on top of the wave1/integration HEAD carrying the
//! KV-U-1 scheduler-mutex fix (`Merge w6-dma-bind-perms chain`,
//! `6e3c5cb4`). The leg ran the linux-guest carrier (`vmm_smoke` +
//! Alpine vmlinuz-virt 6.6.14-0-virt + initramfs riding the tar)
//! under `-accel kvm -cpu host` on QEMU 6.2 nested-VMX.
//!
//! Verdict: **bounded-advanced** — the leg is no longer
//! hypervisor-blocked. Three nested-KVM compose defects were fixed
//! (entry-ctl bit9 re-glue per resume; CR4 VMXE|SMXE mask+shadow;
//! guest EFER door-write swallow) and four guest-visible carrier
//! accommodations landed (PIT ch2 rolling reply; 16550 SCR/IIR/MSR;
//! earlycon cmdline; CPUID leaf7 drops INVPCID). The L2 guest now
//! boots through `setup_arch` and parks at a guest-software bound:
//! `sparse_init+0xa28` NULL read inside `paging_init` -> panic ->
//! `hlt` at exits=13958, guest_bytes=5255. `/init` is not reached
//! — the marker `VeridianOS Linux guest init reached` stays absent
//! (pinned negative).
//!
//! Named residual: `reason=0x80000021` entry-fail storms recur at
//! frozen rip `0xffffffff8100023b` between real exits — the
//! KVM-normalized entry-ctl bit9 flap; the consumer receives them
//! as `VCPU_RUN_EXIT_UNKNOWN` and resumes. Instrumentation left in
//! for the next lane: `[HYP] entry-fail image:` +
//! `[vmm_smoke] w7 state/w7 seg` door dumps.
//!
//! Brief caveat (verbatim honesty): the lane brief file lives on
//! the parent orchestrator's VM only — this session's filesystem is
//! isolated and parent messaging was refused; the spec was
//! reconstructed from the W3 prompt + W4/W6 grammar + parent notes
//! (sibling precedent `feat/w7-sf-dma-unbind`, PR #88). Recorded in
//! the sidecar, the lane doc, and the PR.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str = "kernel/logs/w7-linux-guest-init/carrier-release.host-smp1-m512.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w7-linux-guest-init.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W7_LINUX_GUEST_INIT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The lane ran the W3 linux-guest carrier runner unchanged —
    /// its shape (nested-VMX probe, linux-guest payload staging,
    /// carrier_cpu sidecar field, terminal-marker gate) is pinned
    /// so a silent runner drift can't quietly void the evidence.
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
    /// VMXON -> vmlaunch -> the guest's own console output ->
    /// earlycon -> e820/RAMDISK/ACPI -> the sparse_init NULL-deref
    /// Oops -> panic -> the consumer's halt/run-done/teardown
    /// markers. Any stage vanishing breaks the chain. (The `[guest]`
    /// tag is followed by a raw UART byte — needles anchor on the
    /// payload text, not the prefix.)
    #[test]
    fn leg_serial_chain_ordered() {
        let log = read_anchor(LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "Linux version 6.6.14-0-virt",
            "earlycon=uart,io,0x3f8,115200 nokaslr",
            "earlycon: uart0 at I/O port 0x3f8",
            "printk: bootconsole [uart0] enabled",
            "RAMDISK: [mem 0x03200000-0x032c7fff]",
            "ACPI: RSDP 0x00000000000F0000 000024 (v02 VERIDN)",
            "BUG: kernel NULL pointer dereference",
            "RIP: 0010:sparse_init+0xa28/0xd00",
            " ? paging_init+0x18/0x40",
            " ? setup_arch+0x10e7/0x1820",
            "Kernel panic - not syncing: Attempted to kill the idle task!",
            "[vmm_smoke] w4 guest halt after exits=13958",
            "[vmm_smoke] w4 run done: exits=13958 guest_bytes=5255 unsupported_msrs=0",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The leg's compose fixes are visible in the serial evidence:
    /// the EFER door swallow, the masked-CR0 write's door dump, and
    /// the re-glued entry controls flapping under KVM's normalize.
    #[test]
    fn leg_evidence_carries_the_fixes() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w7 efer write swallowed",
            "[vmm_smoke] w7 state cr0-pg:",
            "[vmm_smoke] w7 seg cs: sel=",
            "[HYP] VMCS controls ok: pin=",
            "[HYP] VM-exit reason=0x80000021",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// Honest bound: `/init` was NOT reached — the guest panicked in
    /// `setup_arch` long before `kernel_init` could run it. The
    /// phase-11.5 marker must stay absent from the staged log; a
    /// future lane reaching it must update this pin.
    #[test]
    fn init_marker_honestly_absent() {
        let log = read_anchor(LOG);
        assert!(
            !log.contains("VeridianOS Linux guest init reached"),
            "the /init marker is present — update the bound pins"
        );
        assert!(log.contains("Kernel panic"), "panic line missing");
    }

    /// The vmx.rs compose fixes the leg needed: the bit9 re-glue at
    /// the controls tail, the CR4 mask+shadow pair, the CR4 write
    /// emulator, and the entry-fail image instrumentation.
    #[test]
    fn vmx_compose_fixes_present() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "sync_ia32e_entry_bit(guest_efer)?;",
            "CR4_VMXE | CR4_SMXE",
            "VMCS_CTRL_CR4_GUEST_HOST_MASK",
            "VMCS_CTRL_CR4_READ_SHADOW",
            "pub(crate) fn emulate_cr4_write",
            "fn sreg_shadow_field",
            "entry-fail image:",
            "fn sync_ia32e_entry_bit",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
    }

    /// The run arm's CR-access legs: the bidirectional GPR decode,
    /// the mov-to-CR4 emulation call, and the mov-from-CR shadow
    /// serve (the guest reads its authored value, not the
    /// fixed0-forced effective).
    #[test]
    fn vmxrun_cr_access_arms_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "fn cr_access_source_gpr",
            "fn cr_access_set_gpr",
            "vmx::emulate_cr4_write(value)",
            "VMCS_CTRL_CR4_READ_SHADOW",
            "w7 entry image:",
        ] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
    }

    /// The carrier's guest-visible accommodations: earlycon cmdline,
    /// PIT ch2 rolling reply, 16550 SCR/IIR/MSR, EFER-door swallow
    /// marker, and the CPUID leaf-7 INVPCID drop.
    #[test]
    fn carrier_accommodations_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "earlycon=uart,io,0x3f8,115200 nokaslr",
            "pit_count",
            "uart_scratch",
            // Re-aim (corr-w8-sparse-init-null): the unioned merge
            // replaced the carrier swallow with w8's door-forward —
            // the leg now forwards the authored word through
            // `vcpu_sreg_write` while the VMX layer re-derives LMA.
            "w8 efer write failed",
            "0x8000_0021",
            "fn dump_guest_state",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let con = read_anchor(CONSUMER_RS);
        for needle in ["INVPCID stays out", "SERIAL_PORT"] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// The lane doc names the bound + the caveat verbatim.
    #[test]
    fn lane_doc_names_bound_and_caveat() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "sparse_init+0xa28",
            "paging_init",
            "setup_arch",
            "exits=13958",
            "guest_bytes=5255",
            "nested-VMX",
            "VM_ENTRY_CONTROLS",
            "CR4",
            "EFER",
            "earlycon",
            "INVPCID",
            "Brief caveat",
            "0x80000021",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census 508 (507 + this lane's row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w7-linux-guest-init |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w7_linux_guest_init;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: feat/w7-linux-guest-init",
            "GATES:",
            "BOUNDED-ADVANCED",
            "BRIEF CAVEAT",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */ /* Re-aim (corr-w7-linux-guest-init): merged union tip +1 corr END row */ /* this lane's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* heal (w25-heal-derived, r_w7_linux_guest_init::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }

    /// Lane 4 (wave1) carrier-host pins: the W3 runner's vendor
    /// resolution is auto-detect by default (svm -> amd/host, vmx ->
    /// intel/Icelake named model), mirroring
    /// tools/run-qemu-linux-kvm.sh. Before this, an AMD host died
    /// with "host CPU missing vmx" before building anything even
    /// though the kernel SVM run arm exists. An explicit --cpu
    /// always wins; an explicit --vendor still fail-closes.
    #[test]
    fn runner_auto_vendor_resolution() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "carrier_vendor=\"auto\"",
            "carrier_cpu_explicit=0",
            "grep -qw svm /proc/cpuinfo",
            "grep -qw vmx /proc/cpuinfo",
            "neither svm nor vmx in /proc/cpuinfo flags",
            "carrier_cpu=\"host\"",
            "Icelake-Server-v5,+invtsc",
            "AMD carrier requires --cpu host",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }

    /// Lane 4 (wave1) opt-in payload staging: with
    /// LINUX_GUEST_COMMITTED_FALLBACK=1 the carrier stages the
    /// committed kernel/payloads/linux pair (Alpine 6.6.14) into
    /// target/linux-guest when the Buildroot image is absent. The
    /// fallback is opt-in only (default :-0, exact == "1") so the
    /// canonical Buildroot payload path is never silently swapped.
    #[test]
    fn runner_committed_payload_fallback_opt_in() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "LINUX_GUEST_COMMITTED_FALLBACK",
            "${LINUX_GUEST_COMMITTED_FALLBACK:-0}",
            "kernel/payloads/linux",
            "committed fallback payload missing under $committed_dir",
            "NOT the Buildroot 7.1.13 image",
            "linux-guest payload missing under $guest_dir",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }
}
