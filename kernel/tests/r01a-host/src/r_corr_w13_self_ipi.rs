//! CORRECTIVE leg -- lane `corr-w13-self-ipi` closing all eight
//! findings of the hostile review `rev-w13-self-ipi` (verdict
//! REVISE -- 0c/0M/1m/7n, `docs/reviews/REVIEW_W13_SELF_IPI.md`,
//! review PR #156 of impl lane PR #152 @`06e1b4f11`, reviewed at
//! the fused head `623833c1e`). Branched off the review head
//! `5246ed0e9` and fused with `wave1/integration`.
//!
//!   * F-W13SIPI-REV-1 (m): the ICR latch surface (`pending_nmi`/
//!     `take_nmi`/`pending_ipi`/`take_ipi` and the fused `peek_*`
//!     twins) now honors the same enable gates `due()` enforces --
//!     `IA32_APIC_BASE` bit 11 (or the x2APIC bit the guest paired
//!     it with) plus the guest's *programmed* `SVR` bit 8. A
//!     disabled unit offers nothing; the latch stays latent, never
//!     cleared by the gate.
//!   * F-W13SIPI-REV-2 (n): `note_icr` counts by defined
//!     precedence -- malformed (`illegal`) first, then
//!     undecoded-destination, then remote, then the DM dispatch --
//!     so every send lands in exactly one census bucket (the tally
//!     is a partition).
//!   * F-W13SIPI-REV-3 (n): cluster-model logical sends (DFR[31:28]
//!     != 0xF) resolve `IcrDest::Undecoded` and count `undecoded`,
//!     not `remote` -- an unresolved destination never claims a
//!     resolved-away-from-BSP disposition.
//!   * F-W13SIPI-REV-4 (n): `write(LAPIC_ICR)` stores the
//!     destination half in `icr_hi`; `read(LAPIC_ICR)` restores
//!     `icr_hi << 32 | lo` with delivery-status bit 12 masked
//!     RO-idle (stored, never echoed).
//!   * F-W13SIPI-REV-5 (n): the lane doc's `v=0x88500` description
//!     re-aimed to the true decode -- shorthand 2
//!     (all-including-self), level 0 (deassert shape).
//!   * F-W13SIPI-REV-6 (n): `tick()` latches `due_vec` at fire
//!     time on both legs (TSC-deadline + TMCCT); `due_vector`/
//!     `peek_due`/`take_due` return the latched vector -- a
//!     reprogrammed LVTT cannot move a pending fire.
//!   * F-W13SIPI-REV-7 (n): the lane pin anchors the two named
//!     drift fixes -- `LAPIC_STUB_GPA + 0x1000` and
//!     `W9_LOGBUF_PAGE` now pinned in `r_w13_self_ipi.rs`.
//!   * F-W13SIPI-REV-8 (n): the ADR names the 16..31 ->
//!     `vector < 32` -> ty=3 (hardware-exception) intersection.
//!
//! `defect_*_w13sipi_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W13_SELF_IPI_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w13-self-ipi.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W13_SELF_IPI.md";
    const CORR_DOC: &str = "docs/tracku/W13_SELF_IPI_CORR.md";
    const ADR: &str = "docs/adr/W13_SELF_IPI.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_SELF_IPI.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w13_self_ipi.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_self_ipi.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w13-self-ipi.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// ICR field packing helper (same shape the lane/rev pins use):
    /// dest8 in ICRH bits 31:24, shorthand 19:18, trigger 15,
    /// level 14, dest-mode 11, DM 10:8, vector 7:0.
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

    // === F-1 (m): the ICR latch surface honors the enable gates ===

    /// Software-disable (SVR bit 8 clear on a programmed unit) and
    /// global disable (APIC_BASE bit 11 clear) close the whole
    /// peek/take surface; the latch itself is latent -- re-enable
    /// delivers the send latched under disable.
    #[test]
    fn corr_rev1_icr_latches_respect_enable_gate() {
        // Explicit SVR=0 program: nothing is offered.
        let mut l = Lapic::new();
        l.write(con::LAPIC_SVR, 0);
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        l.write(con::LAPIC_ICR, icr(0, 4, false, 0, 0, 1, 0));
        assert!(l.pending_ipi().is_none());
        assert!(!l.pending_nmi());
        assert!(l.peek_ipi().is_none());
        assert!(l.peek_nmi().is_none());
        assert_eq!(l.take_ipi(), None);
        assert_eq!(l.take_nmi(), None);
        // Re-enable: the sends latched under disable now surface --
        // the gate refused the OFFER, it never cleared the latch.
        l.write(con::LAPIC_SVR, (1 << 8) | 0xff);
        assert_eq!(l.pending_ipi(), Some(0xe0));
        assert_eq!(l.take_nmi(), Some(2));
        // Global disable: IA32_APIC_BASE bit 11 + EXTD both clear.
        let mut m = Lapic::new();
        m.write(con::LAPIC_BASE_MSR, 0);
        m.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        assert!(m.pending_ipi().is_none());
        assert!(m.peek_ipi().is_none());
        assert_eq!(m.take_ipi(), None);
        // A send latched while enabled goes latent across a
        // software-disable and re-delivers on re-enable.
        let mut k = Lapic::new();
        k.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        k.write(con::LAPIC_SVR, 0);
        assert!(k.peek_ipi().is_none());
        assert_eq!(k.take_ipi(), None);
        k.write(con::LAPIC_SVR, 1 << 8);
        assert_eq!(k.take_ipi(), Some(0xe0));
    }

    // === F-2 (n): the census is a partition ===

    /// Malformed shapes count `illegal` alone (never `fixed` or
    /// `remote` in addition); a resolved-BSP send still latches its
    /// vector per spec-edge even while it counts malformed.
    #[test]
    fn corr_rev2_census_is_partition() {
        // trigger-level + vector<16 on a Fixed self send: ONE send,
        // ONE bucket.
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0x05, 0, false, 0, 1, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(
            t.fixed
                + t.lowest
                + t.nmi
                + t.smi
                + t.init
                + t.sipi
                + t.extint
                + t.remote
                + t.undecoded
                + t.illegal,
            1,
            "the disposition tally is a partition"
        );
        assert_eq!(t.illegal, 1);
        // trigger-level on a remote-dest send: still one bucket.
        let mut m = Lapic::new();
        m.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 1, 0, 9));
        let t = m.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(t.illegal, 1);
        assert_eq!(t.remote, 0, "malformed preempts remote");
        // A malformed-but-deliverable send still latches per
        // spec-edge -- the count never gated the latch.
        let mut k = Lapic::new();
        k.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 1, 1, 0));
        let t = k.icr_tally();
        assert_eq!(t.illegal, 1);
        assert_eq!(t.fixed, 0);
        assert_eq!(k.pending_ipi(), Some(0xe0));
    }

    // === F-3 (n): cluster sends are undecoded, not remote ===

    /// A DFR-cluster logical send's destination set is UNRESOLVED
    /// on this flat model -- it counts `undecoded` and never
    /// claims a resolved-away-from-BSP `remote` disposition.
    #[test]
    fn corr_rev3_cluster_send_is_undecoded() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_DFR, 0x0000_0000); // cluster model
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 0x02));
        let t = l.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(t.remote, 0);
        assert_eq!(t.undecoded, 1);
        assert_eq!(l.pending_ipi(), None);
        // A flat-model logical send still decodes normally.
        let mut f = Lapic::new();
        f.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 1));
        let t = f.icr_tally();
        assert_eq!(t.fixed, 1);
        assert_eq!(t.undecoded, 0);
    }

    // === F-4 (n): the ICR read restores both halves, DS RO-idle ===

    /// The 64-bit store keeps the destination half; a read of
    /// 0x830 restores ICRH<<32|ICRL with bit 12 (delivery status)
    /// masked -- never echoing the guest's write.
    #[test]
    fn corr_rev4_icr_readback_restores_pair() {
        let mut l = Lapic::new();
        l.write(
            con::LAPIC_ICR,
            icr(0xe0, 0, false, 0, 0, 1, 0x55) | (1u64 << 12),
        );
        let rb = l.read(con::LAPIC_ICR);
        assert_eq!(rb >> 32, 0x5500_0000, "the hi half must ride");
        assert_eq!(rb & (1 << 12), 0, "DS is RO-idle, never echoed");
        assert_eq!(rb & 0xff, 0xe0, "the lo half's vector survives");
    }

    // === F-5 (n): the logged send's doc description is honest ===

    /// `v=0x88500` decodes DM=5 INIT, shorthand 2
    /// (all-including-self), level 0 -- the park stands, the field
    /// description is re-aimed (doc-side fix only).
    #[test]
    fn corr_rev5_init_send_decode_honest() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, 0x88500);
        let t = l.icr_tally();
        assert_eq!(t.init, 1);
        assert_eq!((0x88500u64 >> 18) & 3, 2);
        assert_eq!((0x88500u64 >> 14) & 1, 0);
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("INIT-assert, shorthand self"),
            "the misdecode description is still in the lane doc"
        );
        assert!(
            doc.contains("all-including-self"),
            "the re-aimed decode must name shorthand 2"
        );
    }

    // === F-6 (n): the latched fire carries the fire-time vector ===

    /// A pending timer fire's vector is the value LVTT held at
    /// FIRE time -- reprogramming LVTT before the drain cannot move
    /// it (the IRR bit IS the vector).
    #[test]
    fn corr_rev6_fire_time_vector_latched() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_SVR, 1 << 8);
        l.write(con::LAPIC_LVTT, 0x50); // vec 0x50, unmasked
        l.write(con::LAPIC_TMICT, 1);
        l.tick();
        assert!(l.due(), "armed one-shot must fire");
        l.write(con::LAPIC_LVTT, 0x60); // reprogram before drain
        assert_eq!(l.due_vector(), Some(0x50));
        assert_eq!(l.peek_due(), Some(0x50));
        assert_eq!(l.take_due(), Some(0x50));
        assert!(!l.due(), "consume retires the latch");
    }

    // === F-7 (n): the named drift fixes carry pin anchors ===

    /// The lane pin file now anchors both fused-tip drift fixes:
    /// the flat-window bound stretched over `LAPIC_STUB_GPA +
    /// 0x1000` and the w9 census's `W9_LOGBUF_*` .bss statics.
    #[test]
    fn corr_rev7_drift_fixes_pinned() {
        let lane = read_anchor(LANE_PIN);
        assert!(
            lane.contains("LAPIC_STUB_GPA + 0x1000") && lane.contains("W9_LOGBUF_PAGE"),
            "the drift fixes must anchor in the lane pin"
        );
        // And the mechanisms still stand in the leg source.
        let leg = flat(&read_anchor(LEG_RS));
        assert!(leg.contains("staticmutW9_LOGBUF_PAGE:[u8;4096]"));
        assert_eq!(
            leg.matches(".max(con::LAPIC_STUB_GPA+0x1000)").count(),
            2,
            "both set_window sites keep the stub-covering bound"
        );
    }

    // === F-8 (n): the 16..31 -> ty=3 intersection is named ===

    /// Fixed/Lowest IPI vectors 16..31 the decode admits ride the
    /// door's `vector < 32` -> ty=3 (hardware-exception) encoding;
    /// the ADR names the bound intersection verbatim.
    #[test]
    fn corr_rev8_door_ty16_31_named() {
        let adr = read_anchor(ADR);
        let doc = read_anchor(LANE_DOC);
        let named = |s: &str| {
            s.contains("hardware exception")
                || s.contains("hardware-exception")
                || s.contains("ty=3")
                || s.contains("16..31")
                || s.contains("16-31")
        };
        assert!(named(&adr) || named(&doc));
        // And the decode still admits the range honestly.
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0x10, 0, false, 0, 0, 1, 0));
        assert_eq!(l.pending_ipi(), Some(0x10));
    }

    // === defect pins verbatim ===

    /// The review file's eight defect pins assert the correct
    /// state and flip green only through this lane's production
    /// fixes -- the pin names exist verbatim, zero edits; the
    /// review doc's findings stay byte-stable under an append-only
    /// corrective addendum marking each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w13sipi_rev1_icr_latches_bypass_enable_gate",
            "defect_n_w13sipi_rev2_census_double_count",
            "defect_n_w13sipi_rev3_cluster_send_is_undecoded",
            "defect_n_w13sipi_rev4_icr_readback",
            "defect_n_w13sipi_rev5_init_send_doc_desc",
            "defect_n_w13sipi_rev6_timer_vector_at_drain",
            "defect_n_w13sipi_rev7_drift_fixes_unpinned",
            "defect_n_w13sipi_rev8_door_ty16_31_unnamed",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W13SIPI-REV-1",
            "F-W13SIPI-REV-2",
            "F-W13SIPI-REV-3",
            "F-W13SIPI-REV-4",
            "F-W13SIPI-REV-5",
            "F-W13SIPI-REV-6",
            "F-W13SIPI-REV-7",
            "F-W13SIPI-REV-8",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 8);
    }

    // === bookkeeping ===

    /// TRACK-U `| corr-w13-self-ipi |` END row + lib.rs END decl +
    /// corr doc + sidecar all present; the leg's census print keeps
    /// the `und` field the corrected partition drains.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w13-self-ipi |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w13-self-ipi |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w13_self_ipi;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w13_self_ipi;"),
            "corr decl absent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W13SIPI-REV-1",
            "F-W13SIPI-REV-2",
            "F-W13SIPI-REV-3",
            "F-W13SIPI-REV-4",
            "F-W13SIPI-REV-5",
            "F-W13SIPI-REV-6",
            "F-W13SIPI-REV-7",
            "F-W13SIPI-REV-8",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The leg's census print carries the new undecoded bucket
        // beside the existing disposition fields.
        let leg = flat(&read_anchor(LEG_RS));
        for needle in ["w13icrfx=", "und="] {
            assert!(leg.contains(needle), "missing census {needle}");
        }
        let con_src = read_anchor(CONSUMER_RS);
        for needle in ["icr_undecoded", "icr_hi", "due_vec"] {
            assert!(con_src.contains(needle), "consumer missing {needle}");
        }
    }
}
