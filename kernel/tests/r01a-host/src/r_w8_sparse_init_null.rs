//! Pins for lane `impl/w8-sparse-init-null` — the KI-2 follow-up that
//! root-caused and closed the VeridianOS-side defect behind
//! w7-linux-guest-init's `sparse_init+0xa28` NULL-read panic, plus the
//! `0x80000021` entry-fail storm that gated it. The leg ran the
//! linux-guest carrier (`vmm_smoke` + Alpine vmlinuz-virt 6.6.14-0-virt
//! + initramfs) under `-accel kvm -cpu host` on QEMU 6.2 nested-VMX.
//!
//! Verdict: **bounded-advanced** — the named defect is dead. Two
//! VeridianOS-side defects were fixed:
//!
//!   1. `plan_layout` leaf-aligned the initrd span but only committed
//!      `initrd_pages` — the pad between the staged cpio end and the
//!      2 MiB edge stayed unmapped INSIDE the e820-usable span at the
//!      top of guest RAM. Memblock's top-down early allocations (the
//!      guest's first page tables + the sparsemem `mem_section` arrays
//!      at 0x33fcXXX) landed on the black hole — w7's 3,083 EPT
//!      violations — and `memory_present` found no present sections,
//!      so `sparse_early_nid(__nr_to_section(-1))` dereferenced NULL
//!      (`mov 0x0,%r14`). Fix: `zero_runs` resumes at the STAGED
//!      initrd end — every e820-usable GPA is EPT-backed.
//!
//!   2. `sreg_effective` applied the door's raw `EFER` verbatim —
//!      `EFER.LMA` is hardware-derived, not door-writable, so the
//!      guest's `wrmsr EFER` in `secondary_startup_64` (0x901 =
//!      SCE|LME|NXE) clobbered LMA on an already-ia32e guest; the
//!      ia32e entry bit re-baselined clear and L0's guest-state check
//!      rejected the 64-bit-CS image — the entry-fail storm. Fix:
//!      compose LMA from the live `VMCS_GUEST_EFER` and re-sync the
//!      entry bit from the landed field, not the stash.
//!
//! Plus a carrier accommodation: an 8254 ch2 counting model (`Pit2`)
//! so `pit_calibrate_tsc`'s `in $0x42` poll sees a moving counter
//! instead of a dead bus burning its 50,000-iteration bound at
//! ~10 ms/exit service latency.
//!
//! The guest now boots through `verify_cpu`/`identify`/`secondary_
//! startup_64` (entered clean at `efer=0xd01`, `entry=0x13fb`),
//! PCI config probing, `pat_init` (`wrmsr 0x277=0x407050600070106`),
//! MTRR/PAT setup, `APIC_BASE`/`KERNEL_GS_BASE` reads, and parks at
//! `native_halt` (rip 0xffffffff8107d59d) after exits=349 with
//! guest_bytes=0 — a silent pre-console park, the named bound.
//! `/init` is not reached — the marker stays absent (pinned
//! negative). No panic, no NULL-deref, no EPT violations in guest
//! execution, no entry-fail exits.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str =
        "kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W8_SPARSE_INIT_NULL.md";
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
    /// VMXON -> vmlaunch -> the staged plan (initrd member + pad-zero
    /// coverage) -> the EFER compose landing `0xd01` -> PIT/PCI/MSR
    /// work -> the `native_halt` park -> run-done/teardown.
    #[test]
    fn leg_serial_chain_ordered() {
        let log = read_anchor(LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "[vmm_smoke] w4 plan: ram=0x3400000",
            "[vmm_smoke] w4 map_range gpa=0x3309000",
            "[vmm_smoke] w4 guest zeros=",
            "efer=0xd01 entry_ctls=0x13fb",
            "[vmm_smoke] w8 msr w0x277=0x407050600070106",
            "[vmm_smoke] w8 msr r0xc0000102",
            "[vmm_smoke] w4 guest halt after exits=349",
            "[vmm_smoke] w4 run done: exits=349 guest_bytes=0 unsupported_msrs=0",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The w7 defect classes are GONE from the leg: no entry-fail
    /// (`0x80000021`) exits, no service-arm EPT-violation prints, no
    /// guest NULL-deref/panic — the pins are pinned-negative, a future
    /// regression must re-derive them.
    #[test]
    fn defect_classes_absent() {
        let log = read_anchor(LOG);
        for gone in [
            "reason=0x80000021",
            "w4 ept violation gpa=",
            "BUG: kernel NULL pointer dereference",
            "sparse_init+",
            "Kernel panic",
        ] {
            assert!(!log.contains(gone), "defect class present: {gone}");
        }
    }

    /// Honest bound: `/init` was NOT reached — the guest parked at
    /// `native_halt` (post-`tsc_early_init`, pre-console) after 349
    /// exits. The phase-11.5 marker must stay absent; a future lane
    /// reaching it updates this pin.
    #[test]
    fn init_marker_honestly_absent() {
        let log = read_anchor(LOG);
        assert!(
            !log.contains("VeridianOS Linux guest init reached"),
            "the /init marker is present — update the bound pins"
        );
        assert!(
            !log.contains("[guest]"),
            "guest emitted UART bytes — console is live, re-pin the bound"
        );
    }

    /// The vmx.rs compose fix: `sreg_effective`'s EFER arm composes
    /// LMA from the live VMCS field, and both apply/configure paths
    /// re-sync the ia32e entry bit off the landed field value (the
    /// stash's LMA bit is meaningless — `0x901` never carries it).
    #[test]
    fn vmx_efer_compose_fix_present() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "(value & !EFER_LMA) |",
            "vmread(VMCS_GUEST_EFER)",
            "sync_ia32e_entry_bit(landed)?;",
            "fn sync_ia32e_entry_bit",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        // The stash-fed sync is gone — a raw door EFER (0x901) must
        // never drive the entry bit.
        assert!(
            !vmx.contains("sync_ia32e_entry_bit(sregs.get("),
            "raw-stash EFER sync still drives VM_ENTRY_CONTROLS"
        );
    }

    /// The consumer's EPT-coverage fix: `zero_runs` resumes at the
    /// STAGED initrd end (`initrd_gpa + initrd_pages * 4096`), not the
    /// leaf-aligned plan edge — every e820-usable GPA is backed.
    #[test]
    fn consumer_pad_coverage_fix_present() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "plan.initrd_gpa + plan.initrd_pages * 4096",
            "pub struct Pit2",
            "pub const PIT2_DATA_PORT: u16 = 0x42",
            "PIT2_TICKS_PER_EXIT",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
        // The buggy form must not survive — `initrd_end_gpa` may not
        // appear as the final zero-run's start.
        assert!(
            !con.contains("push(\n        plan.initrd_end_gpa,"),
            "zero run resumes at the leaf-aligned edge — pad unmapped"
        );
    }

    /// The leg binds the PIT model: gate/mode/data writes feed `Pit2`,
    /// `in $0x42` reads the moving counter, every serviced exit ticks.
    #[test]
    fn leg_pit2_wiring_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut pit2 = con::Pit2::new();",
            "pit2.tick();",
            "pit2.write_mode();",
            "pit2.write_data(p1);",
            "pit2.write_gate(p1);",
            "pit2.read()",
            "[vmm_smoke] w8 msr ",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The lane doc names the two defects, the evidence chain, and
    /// the honest bound.
    #[test]
    fn lane_doc_names_defects_and_bound() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "sparse_init+0xa28",
            "initrd",
            "EFER.LMA (bit10)",
            "0xd01",
            "0x80000021",
            "native_halt",
            "exits=349",
            "guest_bytes=0",
            "mem_section",
            "Pit2",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census 517 (516 + this lane's row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w8-sparse-init-null |") || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w8_sparse_init_null;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "impl/w8-sparse-init-null", "GATES", "BOUNDED-ADVANCED"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 518 /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* this lane's END row */, "TRACK-U row census drifted");
    }
}
