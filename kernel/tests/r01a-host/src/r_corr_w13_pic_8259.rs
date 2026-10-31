//! CORRECTIVE leg -- lane `corr-w13-pic-8259` closing all eleven
//! findings of the hostile review `rev-w13-pic-8259` (verdict
//! REVISE -- 0c/1M/6m/4n, `docs/reviews/REVIEW_W13_PIC_8259.md`,
//! review PR #148 of impl lane PR #146 @`1febfe6a4`, reviewed at
//! the fused head `465db2e9a`). Branched off the review head
//! `21d5b0dff`.
//!
//!   * F-W13PIC-REV-1 (M): `resolve()` gates on `init_done` -- a
//!     master mid-ICW (or never initialized) holds the whole
//!     pair's INT deasserted like silicon; edges latch IRR and
//!     deliver once the sequence completes, never a vector under
//!     `icw2 = 0`.
//!   * F-W13PIC-REV-2 (m): ICW1's request-file reset retires that
//!     unit's `out` half -- a resolved-but-undrained delivery can
//!     no longer drain as a phantom INT under the new ICW2 base.
//!   * F-W13PIC-REV-3 (m): the special mask masks the in-service
//!     level itself (`cand &= !isr` in `winner()` and the master
//!     loop) -- an in-service line cannot re-fire; other lines
//!     still release.
//!   * F-W13PIC-REV-4 (m): the cascade re-arm runs every resolve
//!     iteration, not once at the head -- under AEOI a second
//!     pending slave line re-presents IR2 in the same pass (lost
//!     INT removed).
//!   * F-W13PIC-REV-5 (m): an empty-slave cascade resolve hands
//!     the INTA to the slave, which answers its own spurious
//!     shape `(15, slave.icw2 | 7)` -- the architected spurious
//!     IRQ15, not master's `(7, icw2 | 7)`.
//!   * F-W13PIC-REV-6 (m): the HPET leg-rt fire loop twin-raises
//!     the pair -- routes onto pins 2/8 feed `pic.raise_line`
//!     (IRQ0/IRQ8 wires) beside `ioapic.assert_line`, so the
//!     pair's inputs live while HPET owns the legacy lines.
//!   * F-W13PIC-REV-7 (m): the OCW3 poll-read is an INTA -- full
//!     in-service arbitration (a blocked line reports 0) plus
//!     IRR->ISR commit on the reported line.
//!   * F-W13PIC-REV-8 (n): ELCR0 bits 2:0 (IRQ0/1/2 trigger
//!     select) are hardwired edge -- writes drop, reads return 0.
//!   * F-W13PIC-REV-9 (n): `cascade_line()` returns `Option<u8>`;
//!     a declared-single master (SNGL or ICW3 = 0) has no cascade
//!     input and never delivers slave lines -- the unprogrammed
//!     IR2 default is gone (`PIC_CASCADE_DEFAULT` removed).
//!   * F-W13PIC-REV-10 (n): the lane doc and TRACK-U row re-aimed
//!     to the real count ("20 tests").
//!   * F-W13PIC-REV-11 (n): census honesty -- `init_done` only on
//!     a completed ICW sequence (a bare OCW1 no longer reports
//!     init), `raises` counts only lines that latch, `last`
//!     records the drain-time vector.
//!
//! `defect_*_w13pic_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W13_PIC_8259_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w13-pic-8259.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pic::{self, PicPair};

    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W13_PIC_8259.md";
    const CORR_DOC: &str = "docs/tracku/W13_PIC_8259_CORR.md";
    const ADR: &str = "docs/adr/W13_PIC_8259.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_PIC_8259.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w13_pic_8259.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_pic_8259.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w13-pic-8259.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// The Linux `init_8259A` shape: ICW1 0x11 (edge, cascade,
    /// ICW4 needed), bases 0x20/0x28, cascade words 0x04/0x02,
    /// ICW4 0x01, then both masks open.
    fn init_pair() -> PicPair {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x01);
        p.write_data(true, 0x00);
        p.write_data(false, 0x00);
        p
    }

    // === F-1 (M): the master holds INT deasserted mid-ICW ===

    /// A unit that never completed an ICW sequence (or sits
    /// mid-sequence) holds INT low like silicon; latched edges
    /// deliver once init lands.
    #[test]
    fn corr_rev1_master_holds_int_mid_icw() {
        // Never-initialized pair: no unit ever ran ICW1.
        let mut p = PicPair::new();
        assert!(!p.initialized());
        p.raise_line(0);
        p.raise_line(8);
        assert!(p.take_pending().is_none() && !p.int_asserted());
        // Mid-ICW master (the defect's exact shape): ICW1 landed,
        // ICW2 not yet -- the edge must not resolve under icw2 = 0.
        let mut m = PicPair::new();
        m.write_cmd(true, 0x11); // expect = ICW2|ICW3|ICW4
        m.raise_line(0);
        assert!(!m.initialized() && m.take_pending().is_none());
        m.write_data(true, 0x20);
        m.write_data(true, 0x04);
        m.write_data(true, 0x01);
        assert_eq!(m.take_pending(), Some((0, 0x20)));
        // Deferred, not dropped -- same for a mid-ICW slave.
        let mut s = PicPair::new();
        s.write_cmd(true, 0x11);
        s.write_data(true, 0x20);
        s.write_data(true, 0x04);
        s.write_data(true, 0x01);
        s.write_cmd(false, 0x11); // slave ICW1 only
        s.raise_line(9);
        assert!(s.take_pending().is_none() && !s.int_asserted());
        s.write_data(false, 0x28);
        s.write_data(false, 0x02);
        s.write_data(false, 0x01);
        assert_eq!(s.take_pending(), Some((9, 0x29)));
    }

    // === F-2 (m): ICW1 retires the unit's `out` half ===

    /// A resolved-but-undrained delivery is a phantom INT after
    /// re-init -- the request file no longer backs it and it would
    /// drain under the NEW ICW2 base. Each unit's ICW1 clears its
    /// own half of `out`, not its sibling's.
    #[test]
    fn corr_rev2_icw1_retires_out() {
        let mut p = init_pair();
        // Slave first: once IR2 is in service a master IR0 still
        // delivers (it outranks the in-service level), giving the
        // latch both halves to retire.
        p.raise_line(8);
        p.raise_line(0);
        assert_eq!(p.pending_out(), 0x101);
        p.write_cmd(true, 0x11); // master re-init
        assert_eq!(p.pending_out() & 0xFF, 0);
        assert_eq!(p.pending_out() & 0xFF00, 0x100); // slave half kept
        p.write_cmd(false, 0x11); // slave re-init
        assert_eq!(p.pending_out(), 0);
    }

    // === F-3 (m): SMM keeps the in-service level masked ===

    /// Silicon's special mask releases only the lines NOT in
    /// service; the in-service line itself stays masked. Other
    /// lines still deliver.
    #[test]
    fn corr_rev3_smm_keeps_in_service_masked() {
        let mut p = init_pair();
        p.raise_line(0);
        assert_eq!(p.take_pending(), Some((0, 0x20))); // ISR0 set
        p.raise_line(0); // re-raise the in-service line: latches IRR
        p.raise_line(5);
        p.write_cmd(true, 0x68); // OCW3: ESMM=1 SMM=1
        assert_eq!(p.take_pending(), Some((5, 0x25)));
        assert_eq!(p.take_pending(), None); // IR0 could not re-fire
    }

    // === F-4 (m): the cascade re-arms every resolve pass ===

    /// Under AEOI a second pending slave line re-presents IR2 in
    /// the same resolve pass -- nothing strands in the slave IRR
    /// with INT low (the lost-INT defect).
    #[test]
    fn corr_rev4_aeoi_cascade_rearm() {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x03); // master AEOI
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x03); // slave AEOI
        p.write_data(false, 0xFF); // mask every slave line
        p.raise_line(8);
        p.raise_line(9);
        p.write_data(false, 0x00); // unmask: both deliverable
        assert_eq!(p.take_pending(), Some((8, 0x28)));
        assert_eq!(p.take_pending(), Some((9, 0x29)));
        assert_eq!(p.pending_out(), 0);
        // Manual EOI keeps the same re-arm: a late slave line still
        // re-presents the cascade once the in-service IR2 clears.
        let mut q = init_pair();
        q.raise_line(8);
        assert_eq!(q.take_pending(), Some((8, 0x28)));
        q.raise_line(9);
        assert!(q.take_pending().is_none() && !q.int_asserted());
        q.write_cmd(false, 0x20); // slave EOI
        q.write_cmd(true, 0x20); // master EOI: cascade clears
        assert_eq!(q.take_pending(), Some((9, 0x29)));
    }

    // === F-5 (m): the cascade INTA hands off to the slave ===

    /// An empty-slave cascade resolve is answered by the SLAVE --
    /// `(15, slave.icw2 | 7)`, the architected spurious IRQ15 --
    /// with no slave ISR commit, counted in `spurious`.
    #[test]
    fn corr_rev5_spurious_is_slave_answer() {
        let mut p = init_pair();
        p.raise_line(2); // direct assert on master's cascade input
        assert_eq!(p.spurious(), 1);
        assert_eq!(p.take_pending(), Some((15, 0x2F)));
        // The slave's files stay clean: nothing in service, nothing
        // pending on it.
        let regs = p.regs();
        assert_eq!(regs.4, 0); // slave ISR
        assert_eq!(regs.3, 0); // slave IRR
        p.raise_line(11); // a real slave line still delivers via the cascade
        assert_eq!(p.take_pending(), Some((11, 0x2B)));
    }

    // === F-6 (m): HPET leg-rt fires reach the pair ===

    /// The fire loop twin-raises the PIC on the IRQ0/IRQ8 wires
    /// (pins 2/8) beside `ioapic.assert_line` -- the pair's inputs
    /// live while `legacy_irq0_claimed()` holds.
    #[test]
    fn corr_rev6_hpet_fires_reach_pic() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.matches("pic.raise_line(").count() >= 3,
            "HPET leg-rt fires never reach the pair"
        );
        for needle in [
            "2=>pic.raise_line(pic::PIC_IRQ_PIT)",
            "8=>pic.raise_line(pic::PIC_IRQ_RTC)",
        ] {
            assert!(leg.contains(needle), "missing twin raise {needle}");
        }
    }

    // === F-7 (m): the poll-read is an INTA ===

    /// Poll applies the delivery's in-service arbitration (a
    /// blocked line reports 0) and commits the reported line
    /// IRR -> ISR. Between ops the master request file only ever
    /// holds non-deliverable lines (resolve-at-assert), so the
    /// commit path is exercised through the slave: a pending slave
    /// line while the cascade ISR is in service.
    #[test]
    fn corr_rev7_poll_read_is_inta() {
        let mut p = init_pair();
        p.raise_line(0);
        assert_eq!(p.take_pending(), Some((0, 0x20))); // ISR0 set
        p.raise_line(4); // blocked behind ISR0
        p.write_cmd(true, 0x0C); // OCW3 poll
        assert_eq!(p.read_cmd(true), 0);
        // Slave commit path: a slave line that outranks the slave's
        // in-service level latches while master's IR2 blocks the
        // cascade -- the slave file holds a deliverable line, and
        // the poll commits it (silicon: the poll IS the slave's
        // INTA).
        let mut q = init_pair();
        q.raise_line(13); // slave IR5 -> cascade -> (13, 0x2D)
        assert_eq!(q.take_pending(), Some((13, 0x2D))); // isr2 + sir5
        q.raise_line(8); // slave IR0: outranks IR5, stays latched
        q.write_cmd(false, 0x0C);
        assert_eq!(q.read_cmd(false), 0x80); // pending bit7 | line 0
        q.write_cmd(false, 0x0C); // re-armed poll: IRR consumed
        assert_eq!(q.read_cmd(false), 0);
        // Poll on an uninitialized unit answers 0.
        let mut r = PicPair::new();
        r.write_cmd(true, 0x0C);
        assert_eq!(r.read_cmd(true), 0);
    }

    // === F-8 (n): ELCR0 IRQ0/1/2 bits are hardwired edge ===

    #[test]
    fn corr_rev8_elcr_hardwired_bits() {
        let mut p = init_pair();
        p.write_elcr(0, 0xFF);
        assert_eq!(p.read_elcr(0) & 0x07, 0);
        assert_eq!(p.read_elcr(0) & 0xF8, 0xF8); // the rest round-trips
        p.write_elcr(1, 0xFF); // ELCR1 has no hardwired bits
        assert_eq!(p.read_elcr(1), 0xFF);
    }

    // === F-9 (n): a declared-single master has no cascade ===

    #[test]
    fn corr_rev9_single_master_no_cascade() {
        // SNGL=1: no ICW3 lands at all.
        let mut p = PicPair::new();
        p.write_cmd(true, 0x12);
        p.write_data(true, 0x20);
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x01);
        p.raise_line(8);
        assert!(p.take_pending().is_none() && !p.int_asserted());
        // ICW3 = 0 programmed: still no cascade.
        let mut q = PicPair::new();
        q.write_cmd(true, 0x11);
        q.write_data(true, 0x20);
        q.write_data(true, 0x00); // ICW3: no slave line
        q.write_data(true, 0x01);
        q.write_cmd(false, 0x11);
        q.write_data(false, 0x28);
        q.write_data(false, 0x02);
        q.write_data(false, 0x01);
        q.raise_line(8);
        assert!(q.take_pending().is_none() && !q.int_asserted());
        // The const is gone and the resolver consults ICW3.
        let src = flat(&read_anchor(PIC_RS));
        assert!(!src.contains("PIC_CASCADE_DEFAULT"));
        assert!(src.contains("master.icw3==0"));
    }

    // === F-10 (n): the pinned test count is honest ===

    /// The lane pin file carries 20 `#[test]`s; the lane doc and
    /// the TRACK-U row now read "20 tests".
    #[test]
    fn corr_rev10_test_count() {
        let pins = read_anchor(LANE_PIN);
        assert_eq!(pins.matches("#[test]").count(), 20);
        let row = read_anchor(TRACKER)
            .lines()
            .find(|line| line.starts_with("| w13-pic-8259 |"))
            .expect("lane row")
            .to_string();
        assert!(row.contains("20 tests") && !row.contains("16 tests"));
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("20 tests") && !doc.contains("16 tests"));
    }

    // === F-11 (n): census honesty ===

    /// `initialized()` reflects a completed ICW sequence, `raises`
    /// counts only lines that latch, and `last` records the vector
    /// actually injected at the drain.
    #[test]
    fn corr_rev11_census_honesty() {
        let mut p = PicPair::new();
        p.write_data(true, 0xFF); // bare OCW1 -- no ICW ever landed
        p.write_data(false, 0xFF);
        assert!(!p.initialized());
        let before = p.raises();
        p.raise_line(16); // out of range: ignored, not counted
        assert_eq!(p.raises(), before);
        p.raise_line(0xFF);
        assert_eq!(p.raises(), before);
        // `last` is set at drain: it is the (irq, vector) pair the
        // guest was actually injected with.
        let mut q = init_pair();
        q.raise_line(3);
        assert_eq!(q.pending_out() & 0xFF, 1 << 3);
        assert_eq!(q.take_pending(), Some((3, 0x23)));
        assert_eq!(q.last_delivery(), (3, 0x23));
        q.raise_line(10);
        assert_eq!(q.take_pending(), Some((10, 0x2A)));
        assert_eq!(q.last_delivery(), (10, 0x2A));
    }

    // === defect pins verbatim ===

    /// The review file's eleven defect pins assert the correct
    /// state and flip green only through this lane's production
    /// fixes -- the pin names exist verbatim, zero edits.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_M_w13pic_rev1_master_holds_int_mid_icw",
            "defect_m_w13pic_rev2_icw1_clears_out",
            "defect_m_w13pic_rev3_smm_keeps_in_service_masked",
            "defect_m_w13pic_rev4_aeoi_cascade_rearm",
            "defect_m_w13pic_rev5_spurious_is_slave_answer",
            "defect_m_w13pic_rev6_hpet_fires_reach_pic",
            "defect_m_w13pic_rev7_poll_is_inta",
            "defect_n_w13pic_rev8_elcr_hardwired_bits",
            "defect_n_w13pic_rev9_single_master_no_cascade",
            "defect_n_w13pic_rev10_test_count",
            "defect_n_w13pic_rev11_census_honesty",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        // The review doc's findings stay byte-stable; the corrective
        // addendum marks each one CLOSED.
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W13PIC-REV-1",
            "F-W13PIC-REV-2",
            "F-W13PIC-REV-3",
            "F-W13PIC-REV-4",
            "F-W13PIC-REV-5",
            "F-W13PIC-REV-6",
            "F-W13PIC-REV-7",
            "F-W13PIC-REV-8",
            "F-W13PIC-REV-9",
            "F-W13PIC-REV-10",
            "F-W13PIC-REV-11",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 11);
    }

    // === bookkeeping ===

    /// TRACK-U `| w13-pic-8259-corr |` END row + lib.rs END decl +
    /// corr doc + sidecar all present; the census print keeps the
    /// fields the merge window drains.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w13-pic-8259-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w13-pic-8259-corr |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w13_pic_8259;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w13_pic_8259;"),
            "corr decl absent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W13PIC-REV-1",
            "F-W13PIC-REV-2",
            "F-W13PIC-REV-3",
            "F-W13PIC-REV-4",
            "F-W13PIC-REV-5",
            "F-W13PIC-REV-6",
            "F-W13PIC-REV-7",
            "F-W13PIC-REV-8",
            "F-W13PIC-REV-9",
            "F-W13PIC-REV-10",
            "F-W13PIC-REV-11",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The leg's census print keeps the raises/injects/latched/
        // spurious fields the merge window drains.
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "pic_raises=",
            "pic_injects=",
            "pic_out=",
            "pic_spurious=",
            "pic_imr=",
        ] {
            assert!(leg.contains(needle), "missing census {needle}");
        }
        let _ = pic::PIC_MASTER_CMD_PORT;
        let _ = pic::PIC_SLAVE_CMD_PORT;
    }
}
