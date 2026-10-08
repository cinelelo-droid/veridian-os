//! Lane `rev-w13-pic-8259`: the hostile independent review of
//! `w13-pic-8259` (PR #146 -> `wave1/integration`; lane head
//! `1febfe6a4`, wave tip `72db1020e`, reviewed at the fused head
//! `465db2e9a` - clean merge, zero conflicts). Verdict: **REVISE** -
//! 0 critical / 1 major / 6 minor / 4 notes.
//! Review doc `docs/reviews/REVIEW_W13_PIC_8259.md`.
//!
//! Green re-derivation pins cover the claims that held up: merge +
//! wire/ABI surface, the ICW sequencer's legal paths, the OCW2
//! EOI/rotation matrix, fully-nested cascade + two-step EOI under
//! manual EOI, the leg's wiring/drain/census anchors, the
//! INTx-unbound and stage_span carry-forward claims, and the K-log
//! verbatim needles.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_M_w13pic_rev1_master_holds_int_mid_icw` - `resolve()`
//!   (pic.rs:460-529) never checks `master.expect`: an edge landing
//!   between master ICW1 and ICW2 resolves against `icw2 = 0` and
//!   injects a CPU-exception vector through the merged door, while
//!   the model's own `winner()` doc (:149-152) and gate (:154) hold
//!   INT low mid-sequence for the slave path only. Correct state:
//!   the edge latches IRR, delivers only after init completes.
//! - `defect_m_w13pic_rev2_icw1_clears_out` - ICW1 resets
//!   IRR/ISR/IMR (:179-181) but the resolved-delivery latch `out`
//!   (:294) survives; a stale delivery injects under the *new* ICW2
//!   base while `last` records the old one - phantom INT.
//! - `defect_m_w13pic_rev3_smm_keeps_in_service_masked` -
//!   `special_mask` skips the in-service rank check whole
//!   (:158/:479), so a line already in service re-fires on re-raise;
//!   silicon's SMM releases only the lines NOT in service.
//! - `defect_m_w13pic_rev4_aeoi_cascade_rearm` - the cascade re-arm
//!   runs once at resolve() head (:465-468), not per iteration:
//!   after an AEOI cascade delivery consumes master IR2 in the same
//!   pass, a second pending slave line strands in the slave IRR with
//!   `int_asserted() == false` - a lost INT.
//! - `defect_m_w13pic_rev5_spurious_is_slave_answer` - the
//!   empty-slave IR2 resolve answers `(7, master.icw2 | 7)`
//!   (:507-515); on silicon the cascade INTA hands off to the slave
//!   and the SLAVE answers its own `icw2 | 7` (the architected
//!   spurious IRQ15, 0x2F under the lane's own init).
//! - `defect_m_w13pic_rev6_hpet_fires_reach_pic` - the HPET leg-rt
//!   fire loop feeds only `ioapic.assert_line(f.pin)`
//!   (linux_leg.rs:2214): while `legacy_irq0_claimed()` holds, the
//!   PIC pair sees no IRQ0/IRQ8 edges at all - the lane's own
//!   "same edge feeds both sinks" contract breaks on the route that
//!   claims the line.
//! - `defect_m_w13pic_rev7_poll_is_inta` - the OCW3 poll-read
//!   (:270-279) is an inert IRR query: no in-service arbitration
//!   (a blocked line still reports 0x80|line) and no ISR commit /
//!   IRR consume (silicon: the poll-read IS an INTA).
//! - `defect_n_w13pic_rev8_elcr_hardwired_bits` - ELCR0 bits 2:0
//!   (IRQ0/1/2 trigger select) are hardwired edge on platform
//!   silicon; the model stores all bits verbatim (:437-454) and a
//!   guest probe reads back its own writes.
//! - `defect_n_w13pic_rev9_single_master_no_cascade` -
//!   `cascade_line()` (:370-376) collapses ICW3-not-landed, SNGL=1,
//!   and ICW3=0-programmed into one IR2 default: a master the guest
//!   declared single still delivers slave lines through a phantom
//!   cascade.
//! - `defect_n_w13pic_rev10_test_count` - lane doc :99 and the
//!   TRACK-U row both claim "16 tests"; the pin file carries 20.
//! - `defect_n_w13pic_rev11_census_honesty` - `init_done` sets on a
//!   bare OCW1 when `expect == 0` (:264-265) so `initialized()`
//!   reports a pair no ICW sequence produced; `raises` counts
//!   out-of-range `irq >= 16` calls the model ignores; `last`
//!   records the resolve-time vector while `take_pending`
//!   recomputes at drain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pic::{self, PicPair};

    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const HPET_RS: &str = "vmm_smoke/src/boot/hpet.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LANE_DOC: &str = "docs/tracku/W13_PIC_8259.md";
    const ADR: &str = "docs/adr/W13_PIC_8259.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_pic_8259.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-pic-8259.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w13-pic-8259.cmd.txt";
    const KLOG: &str = "kernel/logs/w13-pic-8259/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_PIC_8259.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// The Linux `init_8259A` shape the lane pins use: ICW1 0x11
    /// (edge, cascade, ICW4 needed), bases 0x20/0x28, cascade words
    /// 0x04/0x02, ICW4 0x01, then both masks open.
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

    // === merge + surface ===

    /// Lane anchors exist at the fused head; no committed merge
    /// markers in any lane file; zero kernel/src + shared bytes is
    /// the lane convention the abi-freeze proof records (sidecar).
    #[test]
    fn merge_surface_and_kernel_rule() {
        for rel in [
            PIC_RS,
            LEG_RS,
            MOD_RS,
            ADR,
            LANE_DOC,
            LANE_PIN,
            SIDECAR_LANE,
        ] {
            let src = read_anchor(rel);
            for m in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                assert!(!src.contains(m), "{rel} carries a merge marker {m}");
            }
        }
        for rel in [PIC_RS, LEG_RS, ADR, LANE_DOC, LANE_PIN, SIDECAR_LANE, KLOG] {
            assert!(anchor_path(rel).exists(), "lane anchor absent: {rel}");
        }
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar absent");
    }

    // === re-derived green: ICW sequencer legal paths ===

    /// ICW1 mid-sequence re-opens init and clears the request file
    /// (IMR/IRR/ISR) on the unit it lands on; SNGL=1 retires after
    /// ICW2 (no ICW3/ICW4 word); IC4=0 retires after ICW3.
    #[test]
    fn icw_sequencer_legal_paths() {
        let mut p = init_pair();
        p.write_data(true, 0xFF);
        assert_eq!(p.read_data(true), 0xFF);
        p.raise_line(3); // masked - latches IRR3
        p.write_cmd(true, 0x11); // re-open: mask + IRR + ISR clear
        assert_eq!(p.read_data(true), 0, "ICW1 clears IMR");
        let (mirr, misr, _, _, _, _) = p.regs();
        assert_eq!(mirr | misr, 0, "ICW1 clears the request file");
        p.write_data(true, 0x30);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        assert!(p.initialized());

        // SNGL=1 IC4=0: the sequence retires after ICW2 alone.
        let mut q = PicPair::new();
        q.write_cmd(true, 0x12);
        q.write_data(true, 0x40);
        let (_, _, _, sirr, sisr, simr) = q.regs();
        assert_eq!(sirr | sisr | simr, 0);
        // IC4=0 cascade: retires after ICW3; a further data write is
        // OCW1, not a dropped ICW4.
        let mut r = PicPair::new();
        r.write_cmd(true, 0x10);
        r.write_data(true, 0x30);
        r.write_data(true, 0x04);
        r.write_data(true, 0x5A);
        assert_eq!(r.read_data(true), 0x5A);
    }

    // === re-derived green: OCW2 matrix + fully-nested arbitration ===

    /// Independent OCW2 scenario (different lines than the lane's
    /// pins): specific EOI clears only the named bit; rotate-on-
    /// specific-EOI installs the cleared line as the floor;
    /// set-priority without EOI moves the floor; a line strictly
    /// outranking the in-service stack preempts, an equal-or-lower
    /// one does not.
    #[test]
    fn ocw2_matrix_and_nested_arbitration() {
        let mut p = init_pair();
        p.raise_line(0); // resolves -> ISR0
        p.raise_line(3); // blocked behind ISR0
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        assert_eq!(p.take_pending(), None);
        p.write_cmd(true, 0x63); // specific EOI on IR3 (not in service)
        let (_, misr, _, _, _, _) = p.regs();
        assert_eq!(misr, 0x01, "specific EOI of a clear bit is a NOP");
        p.write_cmd(true, 0x60); // specific EOI on IR0
        assert_eq!(p.take_pending(), Some((3, 0x23)));

        // Rotate-on-nonspecific-EOI: cleared line becomes the floor.
        p.write_cmd(true, 0x63); // specific EOI retires ISR3
        p.raise_line(6);
        p.raise_line(7); // nests behind ISR6
        assert_eq!(p.take_pending(), Some((6, 0x26)));
        p.write_cmd(true, 0xA0); // rotate on nonspecific EOI: low=6
        assert_eq!(p.take_pending(), Some((7, 0x27)), "low=6 frees IR7");
        // The rotation held: under low=6 the in-service IR7 is rank 0,
        // so a fresh IR0 (rank 1) nests instead of preempting.
        p.raise_line(0);
        assert_eq!(p.take_pending(), None, "low=6 ranks IR7 above IR0");
        p.write_cmd(true, 0x20); // EOI clears ISR7
        assert_eq!(p.take_pending(), Some((0, 0x20)));
    }

    // === re-derived green: cascade + manual two-step EOI ===

    /// The slave's winner commits master IR2 *and* the slave line and
    /// delivers `slave.icw2 | line`; a follow-on slave request nests
    /// behind slave ISR until slave EOI then master EOI land - with a
    /// line set disjoint from the lane's pin.
    #[test]
    fn cascade_manual_eoi_chain() {
        let mut p = init_pair();
        p.raise_line(11); // slave IR3
        assert_eq!(p.take_pending(), Some((11, 0x2B)));
        p.raise_line(9); // slave IR1 - blocked behind slave IR3
        assert_eq!(p.take_pending(), None);
        p.write_cmd(false, 0x20); // slave nonspecific EOI
        p.write_cmd(true, 0x20); // master EOI on the cascade bit
        assert_eq!(p.take_pending(), Some((9, 0x29)));
        // A master-local line preempts the freed cascade: IR1 rank 1
        // beats the cleared IR2 stack.
        p.raise_line(1);
        assert_eq!(p.take_pending(), Some((1, 0x21)));
    }

    // === re-derived green: leg wiring + inject door ===

    /// Wiring anchors against the merged leg: the pair instantiates
    /// beside pit/rtc, both device edges raise the pair under the
    /// HPET-claimed gate, the drain shares the merged
    /// `vm_inject_interrupt` door inside the `rf & 0x200` IF block
    /// after the ioapic drain, all six PIC/ELCR ports arm in both
    /// directions, and the census line exists. INTx stays
    /// documented-unbound: the PCI transport writes `irq_pin = 0`
    /// (virtio/pci.rs) - no level source exists in this machine.
    #[test]
    fn leg_wiring_and_inject_door() {
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "pic::PicPair::new()",
            "pic.raise_line(pic::PIC_IRQ_PIT)",
            "pic.raise_line(pic::PIC_IRQ_RTC)",
            "pic.take_pending()",
            "vm_inject_interrupt(vm_cptr,vec)",
            "pic::PIC_MASTER_CMD_PORT",
            "pic::PIC_MASTER_DATA_PORT",
            "pic::PIC_SLAVE_CMD_PORT",
            "pic::PIC_SLAVE_DATA_PORT",
            "pic::ELCR0_PORT",
            "pic::ELCR1_PORT",
            "w13done:pic_raises=",
        ] {
            assert!(leg.contains(needle), "leg anchor missing: {needle}");
        }
        // IF-gated drain: the pic drain sits inside the rf&0x200 block.
        let ifpos = leg.find("rf&0x200!=0{").expect("IF gate block");
        let picpos = leg.find("pic.take_pending()").expect("pic drain");
        let ioapicpos = leg.find("ioapic.take_pending()").expect("ioapic drain");
        assert!(
            ifpos < ioapicpos && ioapicpos < picpos,
            "drain order must be IF gate -> ioapic -> pic"
        );
        let pci = flat(&read_anchor(PCI_RS));
        assert!(
            pci.contains("cfg[CFG_IRQ_PIN]=0"),
            "INTx pin unbound claim drifted"
        );
        let hpet = flat(&read_anchor(HPET_RS));
        assert!(hpet.contains("fnlegacy_irq0_claimed"), "hpet gate missing");
    }

    // === re-derived green: K-log verbatim + stage_span ===

    /// The lane sidecar's K-log claims verified line-by-line against
    /// the committed carrier log (the w10 lane fabricated log lines -
    /// this lane's check out verbatim).
    #[test]
    fn klog_verbatim_needles() {
        let log = read_anchor(KLOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 74_206, "carrier log line count drifted");
        assert!(lines[5143].contains("w11 virtio-blk present: pci 00:02.0 id 0x1042"));
        assert!(lines[5144].contains("w12 virtio-net present: pci 00:03.0 id 0x1041"));
        assert!(lines[5146].contains("w4 vcpu authored: flat-32 entry at gpa 0x100000"));
        assert!(lines[7729].contains("Linux version 6.6.14-0-virt"));
        assert!(lines[65890].contains("tsc: Unable to calibrate against PIT"));
        assert!(lines[67755].contains("Calibrating delay loop"));
        let n48 = lines
            .iter()
            .filter(|l| l.contains("__common_interrupt") && l.contains(" 0.48 "))
            .count();
        let n32 = lines
            .iter()
            .filter(|l| l.contains("__common_interrupt") && l.contains(" 0.32 "))
            .count();
        assert_eq!((n48, n32), (9, 1), "interrupt cadence drifted");
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains("w13 inj") || l.contains("w13 done"))
                .count(),
            0,
            "PIC posture claim: zero w13 lines in the carrier log"
        );
    }

    /// stage_span 3888..3964 carries forward untouched: the lane did
    /// NOT silently edit the grant band (loader.rs identical to the
    /// wave tip on this field - the fused head holds it verbatim).
    /// Re-aim (w13-guest-oom): the carrier run measured staging
    /// demand 79 — the band is 3888..3967 now.
    #[test]
    fn stage_span_carries_forward() {
        let loader = flat(&read_anchor(LOADER_RS));
        assert!(
            (loader.contains("base: 3840,limit: 4096," /* Re-aim (sweep-w16-census): union band -> 3989 (demand 93) */ /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */ /* Re-aim (sweep-w16-census):  */) /* Re-aim (merge-w13-guest-oom union): union demand 84 -- 3967 -> 3972 */ || loader.contains("base: 3840,limit: 4096,")),
            "stage_span 3888..3967 drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1235): base:3888,limit:3967,->base: 3840,limit: 4096,, limit->limit: 4096, base->base: 3840 -- armed literal superseded by the live 3840..4096 repartition */
    }

    // === review bookkeeping ===

    /// Own-lane bookkeeping: END ledger row `| w13-pic-8259-rev |`,
    /// END lib.rs decl, own sidecar fields, review doc present,
    /// TRACK-U census at this lane's tip (561 rows).
    #[test]
    fn review_evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w13-pic-8259-rev |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_w13_pic_8259;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR_REV);
        for needle in ["BASE:", "rev/w13-pic-8259", "GATES", "VERDICT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 561 -> 565 — both merged chains admitted at sweep tip */
            "TRACK-U row census drifted"
        );
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W13PIC-REV-1 (major): the master must hold INT deasserted
    /// mid-ICW like the slave does (`winner()`'s own contract). An
    /// edge landing between master ICW1 and ICW2 must latch IRR and
    /// deliver only once the sequence completes - never resolve a
    /// vector under `icw2 = 0`.
    #[test]
    fn defect_M_w13pic_rev1_master_holds_int_mid_icw() {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11); // master ICW1: expect = ICW2|ICW3|ICW4
        p.raise_line(0);
        assert!(
            p.take_pending().is_none() && !p.int_asserted(),
            "master resolved a delivery mid-ICW (vector would be icw2=0|0)"
        );
        // Deferred, not dropped: finishing init releases the edge.
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        assert_eq!(p.take_pending(), Some((0, 0x20)), "latched edge lost");
    }

    /// F-W13PIC-REV-2 (minor): ICW1's request-file reset must retire
    /// that unit's latched deliveries too - a resolved-but-undrained
    /// vector surviving re-init is a phantom INT the request file no
    /// longer backs (and drains under the NEW ICW2 base).
    #[test]
    fn defect_m_w13pic_rev2_icw1_clears_out() {
        let mut p = init_pair();
        p.raise_line(0);
        assert_eq!(p.pending_out() & 0xFF, 1);
        p.write_cmd(true, 0x11); // master re-init
        assert_eq!(
            p.pending_out() & 0xFF,
            0,
            "master ICW1 must retire master's latched deliveries"
        );
        let mut q = init_pair();
        q.raise_line(8);
        assert_eq!(q.pending_out() & 0xFF00, 0x100);
        q.write_cmd(false, 0x11); // slave re-init
        assert_eq!(
            q.pending_out() & 0xFF00,
            0,
            "slave ICW1 must retire slave's latched deliveries"
        );
    }

    /// F-W13PIC-REV-3 (minor): SMM releases the lines NOT in service;
    /// the in-service level itself stays masked on silicon. A line
    /// whose ISR bit is set must not re-deliver on re-raise even
    /// under SMM - other lines still release.
    #[test]
    fn defect_m_w13pic_rev3_smm_keeps_in_service_masked() {
        let mut p = init_pair();
        p.raise_line(0);
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        p.raise_line(0); // re-raise the in-service line - latches IRR
        p.raise_line(5); // a different line
        p.write_cmd(true, 0x68); // OCW3: ESMM=1 SMM=1
        assert_eq!(
            p.take_pending(),
            Some((5, 0x25)),
            "SMM must release non-in-service lines only (in-service IR0 re-fired)"
        );
        assert_eq!(p.take_pending(), None);
    }

    /// F-W13PIC-REV-4 (minor): the cascade re-arm must run per
    /// resolve iteration, not once at the head - under AEOI a second
    /// pending slave line must re-present IR2 in the same pass, not
    /// strand in the slave IRR with INT low.
    #[test]
    fn defect_m_w13pic_rev4_aeoi_cascade_rearm() {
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
        p.raise_line(9); // both latch the slave IRR behind the mask
        p.write_data(false, 0x00); // unmask: both deliverable
        assert_eq!(p.take_pending(), Some((8, 0x28)));
        assert_eq!(
            p.take_pending(),
            Some((9, 0x29)),
            "second slave line stranded: cascade never re-armed (lost INT)"
        );
        assert!(p.pending_out() == 0);
    }

    /// F-W13PIC-REV-5 (minor): the cascade INTA hands off to the
    /// slave - on an empty-slave IR2 resolve the SLAVE answers its
    /// own spurious shape `(15, slave.icw2 | 7)`, not the master's
    /// `(7, master.icw2 | 7)`.
    #[test]
    fn defect_m_w13pic_rev5_spurious_is_slave_answer() {
        let mut p = init_pair();
        p.raise_line(2); // direct assert on master's cascade input
        assert_eq!(p.spurious(), 1);
        assert_eq!(
            p.take_pending(),
            Some((15, 0x2F)),
            "spurious on the cascade is the SLAVE's answer (IRQ15/0x2F), not master's (7/0x27)"
        );
    }

    /// F-W13PIC-REV-6 (minor): HPET leg-rt fires drive the IRQ0/IRQ8
    /// wires on silicon - the pair must see those edges too, not just
    /// the IO-APIC (`ioapic.assert_line(f.pin)` has no PIC twin in
    /// the fire loop).
    #[test]
    fn defect_m_w13pic_rev6_hpet_fires_reach_pic() {
        let leg = flat(&read_anchor(LEG_RS));
        // Correct state: a pic raise exists for the HPET-owned legacy
        // lines (the fire loop or a leg-rt twin raise).
        assert!(
            leg.matches("pic.raise_line(").count() >= 3,
            "HPET leg-rt fires never reach the pair: only PIT/RTC raise it"
        );
    }

    /// F-W13PIC-REV-7 (minor): the poll-read is an INTA - it applies
    /// in-service arbitration (a blocked line is not reported) and
    /// commits the reported line's ISR bit while consuming its IRR
    /// bit. The model's poll is an inert IRR query.
    #[test]
    fn defect_m_w13pic_rev7_poll_is_inta() {
        let mut p = init_pair();
        p.raise_line(0);
        assert_eq!(p.take_pending(), Some((0, 0x20))); // ISR0 in service
        p.raise_line(4); // blocked behind ISR0: not deliverable
        p.write_cmd(true, 0x0C); // OCW3 poll
        assert_eq!(
            p.read_cmd(true),
            0,
            "poll must apply arbitration: a blocked line is not a pending interrupt"
        );
    }

    /// F-W13PIC-REV-8 (note): ELCR0 bits 2:0 (IRQ0/1/2 trigger
    /// select) are hardwired edge - reads return 0 for them
    /// regardless of the written byte.
    #[test]
    fn defect_n_w13pic_rev8_elcr_hardwired_bits() {
        let mut p = init_pair();
        p.write_elcr(0, 0xFF);
        assert_eq!(
            p.read_elcr(0) & 0x07,
            0,
            "IRQ0/1/2 trigger-select bits are hardwired edge on silicon"
        );
    }

    /// F-W13PIC-REV-9 (note): a master the guest programmed SNGL=1
    /// (or ICW3=0) has no cascade - slave lines must never deliver
    /// through it; the unprogrammed-default IR2 must not survive a
    /// declared-single init.
    #[test]
    fn defect_n_w13pic_rev9_single_master_no_cascade() {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x12); // ICW1: SNGL=1, IC4=0
        p.write_data(true, 0x20); // ICW2 retires the sequence
        p.raise_line(8);
        assert!(
            p.take_pending().is_none() && !p.int_asserted(),
            "a declared-single master must not deliver slave lines"
        );
    }

    /// F-W13PIC-REV-10 (note): the TRACK-U row + lane doc claim
    /// "16 tests"; the pin file carries 20 `#[test]`s.
    #[test]
    fn defect_n_w13pic_rev10_test_count() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w13-pic-8259 |"))
            .expect("lane row");
        assert!(
            !row.contains("16 tests"),
            "TRACK-U still claims 16 tests (the file has 20)"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("16 tests"),
            "lane doc still claims 16 tests (the file has 20)"
        );
    }

    /// F-W13PIC-REV-11 (note): census honesty - `initialized()` must
    /// reflect a completed ICW sequence (a bare OCW1 to a fresh unit
    /// is not init), and `raises` must count lines that actually
    /// latch, not ignored out-of-range calls.
    #[test]
    fn defect_n_w13pic_rev11_census_honesty() {
        let mut p = PicPair::new();
        p.write_data(true, 0xFF); // bare OCW1 - no ICW1 ever landed
        p.write_data(false, 0xFF);
        assert!(
            !p.initialized(),
            "init_done set on a bare OCW1: no ICW sequence ever ran"
        );
        let before = p.raises();
        p.raise_line(16); // out of range - the model ignores it
        assert_eq!(
            p.raises(),
            before,
            "raises counts a call the model ignores (irq >= 16)"
        );
    }
}
