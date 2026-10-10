//! Pins for lane `feat/w13-self-ipi` -- the LAPIC ICR write path:
//! the guest Alpine kernel parks at `kernel_init_freeable` on
//! `local IPI:TIMEOUT` -- it wrote an ICR targeting itself (self
//! shorthand) and the interrupt never delivered. The lane extends
//! `con::Lapic`'s `note_icr` from the w10 census/two-mode latch to a
//! full, honestly-bounded decode: destination shorthands
//! (Self / All-including-self / All-excluding-self / targeted),
//! physical vs logical destination forms (APIC-id compare / LDR flat
//! mask, cluster-model a named park), all seven delivery modes
//! (Fixed/LowestPriority deliver, SMI/INIT/SIPI/ExtINT counted
//! parks), level/trigger decode (INIT-assert is the only level leg;
//! trigger=1 on non-INIT is a misprogrammed count), and
//! misprogrammed shapes (vector<16 fixed, reserved DM=3). The leg's
//! inject site moves to peek -> inject -> consume-on-ok (F-4: a
//! latch never dies before `vm_inject_interrupt` commits -- the same
//! invariant the w10 corr lands on the IRQ legs).
//!
//! Base: the MERGED `impl/w10-guest-tick` head fused onto
//! `origin/wave1/integration` -- w12-pit-rtc + w12-virtio-net chains
//! and w10's LAPIC model coexist at the fused tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LANE_DOC: &str = "docs/tracku/W13_SELF_IPI.md";
    const ADR: &str = "docs/adr/W13_SELF_IPI.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w13-self-ipi.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOG: &str = "kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log";

    /// ICR field packing helper -- one 64-bit ICR value the way the
    /// guest's x2APIC MSR write (or ICRH<<32|ICRL MMIO pair) lands.
    fn icr(
        vector: u8,
        dm: u32,
        logical: bool,
        level: u32,
        trigger: u32,
        shorthand: u32,
        dest8: u32,
    ) -> u64 {
        (dest8 as u64) << 56
            | u64::from(vector)
            | u64::from(dm) << 8
            | u64::from(logical) << 11
            | u64::from(level) << 14
            | u64::from(trigger) << 15
            | u64::from(shorthand) << 18
    }

    /// Model surface -- the decode function, the w13 tally, the peek
    /// methods, and the new MMIO-folds are all present in the
    /// consumer source.
    #[test]
    fn lapic_icr_decode_surface_present() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "fn note_icr",
            "fn icr_self_targeted",
            "pub fn icr_tally",
            "pub fn local_apic_id",
            "pub fn pending_nmi",
            "pub fn pending_ipi",
            "pub fn due_vector",
            "pub fn take_nmi",
            "pub fn take_ipi",
            "pub fn take_due",
            "MMIO_ICRL",
            "MMIO_ICRH",
            "MMIO_LDR",
            "MMIO_DFR",
            "MMIO_LINT0",
            "MMIO_LINT1",
            "LAPIC_ICR",
            "icr_parked_init",
            "icr_parked_sipi",
            "icr_parked_smi",
            "icr_parked_extint",
            "icr_remote",
            "icr_illegal",
            "icr_fixed",
            "icr_lowest",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// Both halves of the ICR write decode: an x2APIC MSR write to
    /// 0x830 decodes the full 64-bit value, and an xAPIC MMIO store
    /// to 0x300/0x310 is polled into the same `note_icr` path --
    /// the `mmio_sync` fold carries both halves.
    #[test]
    fn icr_write_decode_both_interfaces() {
        // x2APIC door: shorthand self + fixed, vector 0xe0.
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(t.fixed, 1);
        assert_eq!(l.pending_ipi(), Some(0xe0));
        // xAPIC MMIO door: ICRL store lands in the stub page; the
        // poller folds ICRH<<32 | ICRL into the same decode.
        let mut m = Lapic::new();
        let mut page = [0u8; 4096];
        let icrl = icr(0, 4, false, 0, 0, 1, 0) as u32; // self NMI
        page[con::Lapic::MMIO_ICRL..con::Lapic::MMIO_ICRL + 4].copy_from_slice(&icrl.to_le_bytes());
        page[con::Lapic::MMIO_ICRH..con::Lapic::MMIO_ICRH + 4].copy_from_slice(&0u32.to_le_bytes());
        m.mmio_sync(&page);
        let t = m.icr_tally();
        assert_eq!(t.seen, 1, "MMIO ICRL write did not decode");
        assert_eq!(t.nmi, 1);
        assert!(m.pending_nmi());
    }

    /// Destination shorthand resolution over the single-BSP model:
    /// Self(1) and All-including-self(2) deliver; All-excluding-self
    /// (3) is the empty set -- counted remote, never latched.
    #[test]
    fn shorthand_resolution() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0xe1, 0, false, 0, 0, 1, 0));
        assert_eq!(l.icr_tally().fixed, 1);
        l.take_ipi();
        l.write(con::LAPIC_ICR, icr(0xe2, 0, false, 0, 0, 2, 0));
        assert_eq!(l.icr_tally().fixed, 2);
        l.take_ipi();
        // All-excluding-self: no other CPUs exist -> remote drop,
        // no latch.
        l.write(con::LAPIC_ICR, icr(0xe3, 0, false, 0, 0, 3, 0));
        let t = l.icr_tally();
        assert_eq!(t.remote, 1);
        assert_eq!(t.fixed, 2, "all-exc must not latch");
        assert_eq!(l.pending_ipi(), None);
    }

    /// Targeted-form destination decode: physical needs the BSP's
    /// own APIC id (reset 0 -- dest8=0 IS a real target); logical
    /// flat matches the guest-programmed LDR mask; empty masks and
    /// remote ids drop. Cluster-model logical is a named park.
    #[test]
    fn targeted_destination_decode() {
        let mut l = Lapic::new();
        // Physical, dest8 = 0 = APIC0 (the BSP) -> delivers.
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 0, 0));
        assert_eq!(l.icr_tally().fixed, 1);
        l.take_ipi();
        // Physical, dest8 = 1 -> APIC1 does not exist -> remote.
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 0, 1));
        assert_eq!(l.icr_tally().remote, 1);
        assert_eq!(l.icr_tally().fixed, 1);
        // Logical flat, DFR reset-flat, LDR unprogrammed -> the
        // w10-proven bit-0 fallback accepts the BSP bit.
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 1));
        assert_eq!(l.icr_tally().fixed, 2);
        l.take_ipi();
        // Logical flat, empty mask (dest8=0) -> nobody -> remote.
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 0));
        assert_eq!(l.icr_tally().remote, 2);
        // Logical flat with a programmed LDR: program LDR=0x02 via
        // the register file, send dest8=0x04 -> remote; dest8=0x02
        // -> self.
        l.write(con::LAPIC_LDR, 0x02 << 24);
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 0x04));
        assert_eq!(l.icr_tally().remote, 3);
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 0x02));
        assert_eq!(l.icr_tally().fixed, 3);
        // Cluster model (DFR bits 31:28 = 0) leaves the logical
        // decode UNRESOLVED on this flat model: the send counts
        // `undecoded`, never `remote`.
        // Re-aim (corr-w13-self-ipi): cluster sends are a named
        // undecoded disposition, not remote (F-W13SIPI-REV-3) --
        // remote stays 3, undecoded takes the send.
        l.write(con::LAPIC_DFR, 0x0000_0000);
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 0x02));
        let t = l.icr_tally();
        assert_eq!(t.remote, 3);
        assert_eq!(t.undecoded, 1);
    }

    /// Delivery modes: Fixed and LowestPriority both deliver the
    /// IF-gated vector latch; NMI latches the unmaskable leg;
    /// SMI/INIT/SIPI/ExtINT are named parks -- counted, never
    /// delivered.
    #[test]
    fn delivery_modes_named() {
        let mut l = Lapic::new();
        // Fixed vec 0xe0 self-shorthand.
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        assert_eq!(l.pending_ipi(), Some(0xe0));
        l.take_ipi();
        // LowestPriority -- degenerate arbitration lands on self.
        l.write(con::LAPIC_ICR, icr(0x40, 1, false, 0, 0, 1, 0));
        assert_eq!(l.pending_ipi(), Some(0x40));
        assert_eq!(l.icr_tally().lowest, 1);
        l.take_ipi();
        // NMI -- vector field ignored, unmaskable latch.
        l.write(con::LAPIC_ICR, icr(0x99, 4, false, 0, 0, 1, 0));
        assert!(l.pending_nmi());
        assert_eq!(l.icr_tally().nmi, 1);
        l.take_nmi();
        // SMI -- no SMM model: parked, counted.
        l.write(con::LAPIC_ICR, icr(0, 2, false, 0, 0, 1, 0));
        assert_eq!(l.icr_tally().smi, 1);
        // INIT assert (level=1 trigger=1) and deassert -- parked both.
        l.write(con::LAPIC_ICR, icr(0, 5, false, 1, 1, 1, 0));
        l.write(con::LAPIC_ICR, icr(0, 5, false, 0, 0, 1, 0));
        assert_eq!(l.icr_tally().init, 2);
        // SIPI -- no APs.
        l.write(con::LAPIC_ICR, icr(0, 6, false, 0, 0, 1, 0));
        assert_eq!(l.icr_tally().sipi, 1);
        // ExtINT -- needs the PIC vector path: parked.
        l.write(con::LAPIC_ICR, icr(0, 7, false, 0, 0, 1, 0));
        assert_eq!(l.icr_tally().extint, 1);
        // Reserved DM=3 -> illegal.
        l.write(con::LAPIC_ICR, icr(0xe0, 3, false, 0, 0, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.illegal, 1);
        assert_eq!(l.pending_ipi(), None);
        assert!(!l.pending_nmi());
    }

    /// Level/trigger decode: trigger=1 (level) on a non-INIT send is
    /// a misprogrammed shape -- delivered per spec-edge semantics but
    /// counted illegal; INIT-assert's level shape is the legitimate
    /// level leg (and still parked -- no reset machinery).
    #[test]
    fn level_trigger_decode() {
        let mut l = Lapic::new();
        // Fixed + trigger=1: delivered edge (spec ignores the bit)
        // and counted as misprogrammed -- the census is a
        // partition, so it lands in `illegal` ALONE, but the
        // spec-edge delivery still latches the vector.
        // Re-aim (corr-w13-self-ipi): the malformed count no
        // longer double-books `fixed` (F-W13SIPI-REV-2); the
        // spec-edge latch is asserted instead.
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 1, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.fixed, 0);
        assert_eq!(t.illegal, 1);
        assert_eq!(l.pending_ipi(), Some(0xe0));
        l.take_ipi();
        // INIT assert level=1/trigger=1: the legal level send --
        // parked (no live reset) but NOT counted illegal.
        l.write(con::LAPIC_ICR, icr(0, 5, false, 1, 1, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.init, 1);
        assert_eq!(t.illegal, 1, "INIT-assert is not misprogrammed");
    }

    /// Misprogrammed/illegal shapes: Fixed/LowestPriority with
    /// vector < 16 is a hw programming error -- dropped and counted,
    /// never latched; reserved DM likewise.
    #[test]
    fn illegal_shapes_dropped() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0x05, 0, false, 0, 0, 1, 0));
        l.write(con::LAPIC_ICR, icr(0x0f, 1, false, 0, 0, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.illegal, 2);
        assert_eq!(l.pending_ipi(), None, "vector<16 must not latch");
    }

    /// F-4 ordering on the model side: peek observes the latch
    /// without consuming it; the take_* consume only when the leg
    /// commits the inject. A peek->inject-fail->peek sequence must
    /// still see the pending vector.
    #[test]
    fn peek_commit_ordering() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        // Peeking twice must not consume -- the latch survives until
        // the inject commits.
        assert_eq!(l.pending_ipi(), Some(0xe0));
        assert_eq!(l.pending_ipi(), Some(0xe0));
        assert_eq!(l.take_ipi(), Some(0xe0));
        assert_eq!(l.pending_ipi(), None);
        // NMI same shape.
        l.write(con::LAPIC_ICR, icr(0, 4, false, 0, 0, 1, 0));
        assert!(l.pending_nmi());
        assert!(l.pending_nmi());
        assert_eq!(l.take_nmi(), Some(2));
        assert!(!l.pending_nmi());
    }

    /// The leg-side inject door: the want_vector chain peeks the
    /// LAPIC latches, injects through the SAME `vm_inject_interrupt`
    /// door the w10 tick uses, and consumes the latch only after
    /// `is_ok()` -- the take_* calls sit behind the commit leg.
    #[test]
    fn self_delivery_reaches_inject_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "lapic.pending_nmi()",
            "lapic.due()",
            "lapic.pending_ipi()",
            "vm_inject_interrupt(vm_cptr, vector).is_ok()",
            "lapic.take_nmi()",
            "lapic.take_due()",
            "lapic.take_ipi()",
            "w10 inject vec=",
            "w13 icr fx=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Ordering pin: the inject call precedes every take_ commit
        // inside the w13 block -- a latch never dies before the
        // inject commits.
        let inject_at = leg
            .find("vm_inject_interrupt(vm_cptr, vector).is_ok()")
            .expect("inject site");
        for take in ["lapic.take_nmi()", "lapic.take_due()", "lapic.take_ipi()"] {
            let at = leg.find(take).expect(take);
            assert!(at > inject_at, "{take} must run after the inject");
        }
        // The vmxrun event-type encoder is the same door the tick
        // rides: 2 -> NMI, <32 -> HW-exception, >=32 -> external.
        let run = read_anchor(VMXRUN_RS);
        for needle in ["0x4016", "vector == 2", "vector < 32"] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
        // Re-aim (corr-w13-self-ipi): pin anchors for the two
        // named fused-tip drift fixes (F-W13SIPI-REV-7) -- the
        // flat-window bound stretched over the stub page and the
        // w9 census locals moved to .bss statics.
        assert!(
            leg.contains("LAPIC_STUB_GPA + 0x1000"),
            "the stub-covering gmap bound fix is gone"
        );
        assert!(
            leg.contains("W9_LOGBUF_PAGE"),
            "the w9 census .bss statics fix is gone"
        );
    }

    /// Parked decodes are named -- in code (the tally fields), in the
    /// ADR, and in the lane doc -- never silently dropped.
    #[test]
    fn parked_decodes_named() {
        let adr = read_anchor(ADR);
        for needle in [
            "local IPI:TIMEOUT",
            "kernel_init_freeable",
            "INIT",
            "SIPI",
            "SMI",
            "ExtINT",
            "LowestPriority",
            "parked",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["local IPI", "SMI", "INIT", "SIPI", "ExtINT", "parked"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// The carrier/KVM evidence leg ran and the log carries the
    /// w13 census line beside the w10 one -- the decode dispositions
    /// are visible in the serial stream, the IPI deliver is proven,
    /// and the guest's new park point is named verbatim. The leg
    /// parks in the guest's panic-idle loop (a two-rip alternation
    /// that defeats the streak bound -- `w4 run done` is NOT the
    /// honest tail here; the park census + dumps are).
    #[test]
    fn evidence_log_verbatim() {
        let log = read_anchor(LOG);
        for needle in [
            "Linux version 6.6.14-0-virt",
            "local IPI:  ok",
            "[vmm_smoke] w10 icr v=",
            "[vmm_smoke] w10 inject vec=0x2",
            "[vmm_smoke] w13 icr fx=",
            "System is deadlocked on memory",
            "[vmm_smoke] w9 timer park census",
            "[vmm_smoke] w9 halt:",
            "[vmm_smoke] w9 logbuf",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// Bookkeeping: ADR + lane doc + sidecar + TRACK-U END row + the
    /// sorted MODS/ROWS census admits and the END decl.
    #[test]
    fn evidence_and_bookkeeping() {
        let sc = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "feat/w13-self-ipi",
            "GATES",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w13-self-ipi | `feat/w13-self-ipi`"),
            "TRACK-U w13-self-ipi row missing"
        );
        // The END row IS this lane's row (decl appended at END).
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| w13-guest-oom |") /* Re-aim (merge-w13-guest-oom union): guest-oom END row landed after this lane */ || last_row.starts_with("| w13-self-ipi |") || last_row.starts_with("| sweep-w16-census |") || last_row.starts_with("| corr-w25-fix-cap-lifecycle-rev |") || last_row.starts_with("| corr-w25-lsr-doccell |"), /* Re-aim (merge-corr-w25-lsr-doccell): later lane rows land at END */
            "w13 row is not the END row"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod.trim() == "pub mod r_w13_guest_oom;" /* Re-aim (merge-w13-guest-oom union): END decl is the guest-oom lane at fused tip */ || last_mod.trim() == "pub mod r_w13_self_ipi;" || last_mod.trim() == "pub mod r_sweep_w16_census;" /* Re-aim (sweep-w16-census): END decl is the sweep lane at merged tip */ || crate::successor_admits(last_mod.trim()) /* Re-aim (merge-corr-w25-lsr-doccell): later lane decls land at END */
        );
        assert!(successor_admits("pub mod r_w13_self_ipi;"));
        assert!(successor_admits("| w13-self-ipi |"));
    }
}
