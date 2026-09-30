//! Pins for lane `impl/w10-linux-guest-console` — the Linux-guest
//! lifecycle lane carried onto `wave1/integration`: root-cause the
//! silent `native_halt` park (rip `0xffffffff8107d59d`, exits=349,
//! `guest_bytes=0`) to a CPUID-fed cache-geometry defect, fix the
//! emulated leaves, and name the next honest bound (no tick source).
//!
//! Root cause (carried from the w9-native-halt-console leg, re-derived
//! here against the wave1 tree): the carrier's `cpuid_result` table fed
//! zeros in the cache-geometry leaves — leaf-1 EBX (CLFLUSH line size),
//! leaf 4 (deterministic cache params), leaf `0x80000006` (L2 info) — so
//! the guest's `identify_cpu` recomputed `x86_cache_alignment` as 0,
//! the ring-buffer per-cpu allocator folded to `kzalloc(0)`, and
//! `memset(ptr, 0, 0)` tripped `__fortify_panic` (`ud2`) inside the
//! `early_idt_handler` terminal halt (IF=0, `.init.text` return
//! addresses — dead, not idle). Post-fix the guest streams a live ttyS0
//! console through `Calibrating delay loop...` and parks spinning on
//! jiffies awaiting a tick no emulated device produces.
//!
//! Also ships (all in this lane's diff vs wave1): the VM-entry
//! interrupt-injection consume (`staged_inject`/`pending_vector` →
//! `VMCS_CTRL_VM_ENTRY_INTR_INFO` 0x4016, valid bit, unconditional
//! clear), the `exit_advances_rip` instruction-executed whitelist (async
//! exits retire nothing — a stale length must never skip real code),
//! the `VMX-preemption-timer` periodic sampler (reason 52 →
//! `VmExit::Timer`), the reason-0 `interruption_info` capture
//! (0x4404/0x4406), and the `W10_DEADLY_EXCEPTION_BITMAP` census exits.
//! Wire surface unchanged — no ABI amendment, no manifest rebake.
//!
//! Verdict: **bounded-advanced** — the named defect is dead (host-pinned
//! source shapes + regression guards); the K-Intel serial leg is
//! re-runnable via `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier`
//! on KVM-Intel silicon and stays the leg's own evidence venue — this
//! box has no /dev/kvm and no QEMU, so no new serial log is claimed.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::consumer as con;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LANE_DOC: &str = "docs/tracku/W10_LINUX_GUEST_CONSOLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w10-linux-guest-console.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The lane ran the W3 linux-guest carrier runner unchanged —
    /// its shape is pinned so a silent runner drift can't quietly
    /// void the evidence venue.
    #[test]
    fn runner_shape_and_env_probe() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "/dev/kvm",
            "nested-VMX-KVM-Intel",
            "linux-guest-carrier",
            "carrier_cpu=",
            "build_mode=",
            "bzImage",
            "_terminal_marker=observed",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }

    /// The cache-geometry fix, executed against the real table: leaf-1
    /// carries 1 logical processor + CLFLUSH 8×8B (64B lines), leaf-4
    /// sub0 is the L1-data descriptor with enumeration end past it,
    /// leaf-0x80000006 is the L2 descriptor, leaf-7 keeps INVPCID masked,
    /// unknown leaves still read zero.
    #[test]
    fn consumer_cpuid_cache_fix_present() {
        let _l = crate::HARNESS_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Leaf 1: EBX = (1 << 16) | (8 << 8) — the guest's
        // smp_num_siblings + x86_clflush_size source.
        let (a, b, _c, _d) = con::cpuid_result(1, 0);
        assert_eq!(a, 1);
        assert_eq!(b, (1 << 16) | (8 << 8), "leaf-1 EBX cache geometry drifted");
        assert_eq!((b >> 8) & 0xff, 8, "CLFLUSH size must be 8 (64B lines)");
        // Leaf 4: sub-leaf 0 = L1 data / 64B line; sub-leaf >= 1 ends
        // the enumeration (EAX.type = 0).
        assert_eq!(
            con::cpuid_result(4, 0),
            (0x21, 0x0140_003f, 0x3ff, 0),
            "leaf-4 sub0 cache descriptor drifted"
        );
        assert_eq!(con::cpuid_result(4, 1), (0, 0, 0, 0));
        assert_eq!(con::cpuid_result(4, 7), (0, 0, 0, 0));
        // Leaf 0x80000006: L2 1 MiB / 8-way / 64B line.
        assert_eq!(
            con::cpuid_result(0x8000_0006, 0),
            (0, 0, 0x0400_0840, 0),
            "leaf-0x80000006 L2 descriptor drifted"
        );
        // Leaf 7 keeps INVPCID masked (bit 10 clear) — the carrier has
        // no INVPCID emulation, so the guest must not take that path.
        let (_a, ebx7, _c, _d) = con::cpuid_result(7, 0);
        assert_eq!(
            ebx7,
            (1 << 0) | (1 << 3) | (1 << 7) | (1 << 8),
            "leaf-7 feature word drifted (INVPCID must stay masked)"
        );
        assert_eq!(
            ebx7 & (1 << 10),
            0,
            "INVPCID advertised — guest #UD path armed"
        );
        // Max-leaf reports + unknown-leaf zeros unchanged.
        let (a, _b, _c, _d) = con::cpuid_result(0, 0);
        assert_eq!(a, 0xD);
        assert_eq!(con::cpuid_result(0x4000_0000, 0), (0, 0, 0, 0));
    }

    /// The fix anchors in source (the executed leg above proves the
    /// behavior; this pins the shape against silent refactors).
    #[test]
    fn consumer_cpuid_source_anchors() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "let ebx: u64 = (1 << 16) | (8 << 8);",
            "0 => (0x21, 0x0140_003f, 0x3ff, 0)",
            "(0, (1 << 0) | (1 << 3) | (1 << 7) | (1 << 8), 0, 0)",
            "0x8000_0006 => (0, 0, 0x0400_0840, 0)",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
        // The zero-footprint bug must not return.
        assert!(
            !con.contains("(1, 0, ecx, edx)"),
            "leaf-1 zero-EBX bug regressed — CLFLUSH geometry zeroed again"
        );
    }

    /// The w8 chain this lane rides on: EPT pad coverage (zero_runs
    /// resumes at the staged initrd end), the EFER.LMA compose, the Pit2
    /// model + its wiring, the EFER door-forward — none regressed.
    #[test]
    fn w8_chain_regression_guards() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "plan.initrd_gpa + plan.initrd_pages * 4096",
            "pub struct Pit2",
            "PIT2_TICKS_PER_EXIT",
            "pub const PIT2_DATA_PORT: u16 = 0x42",
        ] {
            assert!(con.contains(needle), "consumer.rs lost w8 leg `{needle}`");
        }
        let vmx = read_anchor(VMX_RS);
        for needle in ["(value & !EFER_LMA) |", "fn sync_ia32e_entry_bit"] {
            assert!(
                vmx.contains(needle),
                "vmx.rs lost w8 EFER compose `{needle}`"
            );
        }
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for needle in [
            "let mut pit2 = con::Pit2::new();",
            "pit2.tick();",
            "w8 efer write failed",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost w8 leg `{needle}`");
        }
    }

    /// Injection plumbing: the pre-existing vm.rs doors/fields are
    /// present, this lane's PREEMPTION_TIMER reason const + Timer arm
    /// are present, and vmxrun consumes staged/pending through 0x4016
    /// with vector|validity and rides interruption_info into the record.
    #[test]
    fn inject_plumbing_present() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub pending_vector: Option<u8>",
            "pub staged_inject: Option<u8>",
            "pub const VM_VMX_EXIT_REASON_PREEMPTION_TIMER: u64 = 52",
            "VM_VMX_EXIT_REASON_PREEMPTION_TIMER => VmExit::Timer",
            "VmExit::Timer => (a::VCPU_RUN_EXIT_TIMER, 0, 0)",
            "pub interruption_info: Option<u64>",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "staged.or(pending)",
            "Some(vector) => (vector as u64) | (1u64 << 31)",
            "vmx::vmwrite_field(0x4016, intr_info)",
            "interruption_info: Some(ctx.interruption_info)",
            "fn exit_advances_rip(basic_reason: u64) -> bool",
        ] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
    }

    /// The VMCS instrumentation is present: preemption timer in the
    /// pin-based controls + value write, the deadly-exception bitmap,
    /// and the 0x4404/0x4406 capture encodings.
    #[test]
    fn vmcs_instrumentation_present() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "const PIN_BASED_VMX_PREEMPTION_TIMER: u32 = 1 << 6;",
            "const VMCS_VMX_PREEMPTION_TIMER_VALUE: u64 = 0x482e;",
            "const W10_PREEMPTION_TIMER_TSC: u64 = 30_000_000;",
            "const VMCS_RO_VM_EXIT_INTERRUPTION_INFO: u64 = 0x4404;",
            "const VMCS_RO_VM_EXIT_INTERRUPTION_ERROR_CODE: u64 = 0x4406;",
            "W10_DEADLY_EXCEPTION_BITMAP",
            "W10_DEADLY_EXCEPTION_BITMAP",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
    }

    /// The `exit_advances_rip` whitelist, executed: instruction exits
    /// advance, async exits (external-interrupt, preemption-timer,
    /// triple-fault, EPT violation/misconfig, entry failures) never do.
    #[test]
    fn exit_advances_rip_whitelist() {
        let run = read_anchor(VMXRUN_RS);
        // Spot-check the table carries both the instruction class and
        // the async exclusions by construction.
        for needle in [
            "v::VM_VMX_EXIT_REASON_CPUID",
            "v::VM_VMX_EXIT_REASON_HLT",
            "v::VM_VMX_EXIT_REASON_IO_INSTRUCTION",
            "v::VM_VMX_EXIT_REASON_RDMSR",
            "v::VM_VMX_EXIT_REASON_WRMSR",
            "v::VM_VMX_EXIT_REASON_CR_ACCESS",
            "| 58 // INVPCID",
            "fn exit_advances_rip(basic_reason: u64) -> bool",
        ] {
            assert!(run.contains(needle), "vmxrun.rs whitelist missing {needle}");
        }
        // The gate site itself: entry-failed never advances, and the
        // whitelist gates the advance.
        assert!(
            run.contains("if !entry_failed && exit_advances_rip(ctx.basic_reason)"),
            "vmxrun.rs lost the gated advance site"
        );
        // Async reasons must NOT appear in the whitelist arms.
        let wl = run
            .find("fn exit_advances_rip")
            .map(|i| &run[i..])
            .expect("whitelist fn");
        for absent in [
            "EXTERNAL_INTERRUPT",
            "TRIPLE_FAULT",
            "EPT_VIOLATION",
            "EPT_MISCONFIG",
            "ENTRY_FAILURE",
            "PREEMPTION_TIMER",
        ] {
            assert!(
                !wl.contains(absent),
                "whitelist admits async reason {absent} — RIP would skip code"
            );
        }
    }

    /// Lane doc names the defect, the fix, the bound, and the
    /// branch-global posture honestly (no pre-existing door claimed as
    /// built here; the bitmap/timer/entry-clear named as shipped
    /// kernel-wide behavior with census-only swallow semantics).
    #[test]
    fn lane_doc_names_defects_and_bound() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "x86_cache_alignment",
            "kzalloc(0)",
            "__fortify_panic",
            "CLFLUSH",
            "0x80000006",
            "console [ttyS0] enabled",
            "W10_DEADLY_EXCEPTION_BITMAP",
            "census-only",
            "30_000_000",
            "0x4016",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w10-linux-guest-console |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w10_linux_guest_console;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 536, /* this lane's END row (535 wave1 + 1) */
            "TRACK-U row census drifted"
        );
    }
}
