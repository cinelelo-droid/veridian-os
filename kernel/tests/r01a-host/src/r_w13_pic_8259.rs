//! Pins for lane `w13-pic-8259` -- the dual i8259A PIC pair (master
//! `0x20`/`0x21` + slave `0xA0`/`0xA1` on the IR2 cascade, ELCR
//! `0x4D0`/`0x4D1`), the legacy interrupt front-end the w11/w12
//! lanes named as their bound.
//!
//!   * `vmm_smoke/src/boot/pic.rs` -- the pair model: ICW1-4 init
//!     sequencer, IRR/ISR/IMR with fully-nested resolution (a pending
//!     line preempts only when it strictly outranks the in-service
//!     stack), OCW2 EOI/rotation matrix, OCW3 read-select/special-
//!     mask/poll, the slave->IR2 cascade with the slave's spurious
//!     IRQ15 answer on an empty cascade, and the `out` delivery
//!     latch the leg drains under its RFLAGS.IF gate (the
//!     `ioapic_guest` convention).
//!   * `vmm_smoke/src/linux_leg.rs` -- the wiring: the same PIT ch0
//!     and RTC IRQ8 edges that assert the IO-APIC also `raise_line`
//!     the pair (both sinks see the line on silicon); resolved
//!     (irq, ICW2+irq) vectors ride the same `vm_inject_interrupt`
//!     door; the port arms sit beside the PIT/RTC dispatch; the
//!     `w13 done:` census prints raises/injects/latched/spurious.
//!
//! Named bounds carried verbatim from the model header: LTIM/ELCR
//! stored-but-edge-modeled (every leg source is edge-class; PCI
//! INTx pins advertise `irq_pin=0` in this machine), poll answered
//! but unused, SFNM/buffered ICW4 bits stored, resolve-at-assert vs
//! INTA-at-ack equivalence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pic::{self, PicPair};

    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const LANE_DOC: &str = "docs/tracku/W13_PIC_8259.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w13-pic-8259.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The Linux `init_8259A` sequence: ICW1 0x11 (edge, cascade,
    /// ICW4 needed), ICW2 vector base, ICW3 cascade word, ICW4
    /// 8086-mode byte -- then both masks open.
    fn init_pair() -> PicPair {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20); // master base vectors 0x20-0x27
        p.write_data(true, 0x04); // ICW3: slave INT on IR2
        p.write_data(true, 0x01); // ICW4: 8086, no AEOI
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28); // slave base vectors 0x28-0x2F
        p.write_data(false, 0x02); // ICW3: slave identity 2
        p.write_data(false, 0x01);
        p.write_data(true, 0x00); // OCW1: unmask all
        p.write_data(false, 0x00);
        p
    }

    /// A fresh pair never ran an ICW sequence (`initialized`
    /// false): an edge still lands on the master's IR0 and latches
    /// IRR, but an uninitialized unit holds INT deasserted like
    /// silicon -- the delivery resolves only once the guest's init
    /// sequence completes (deferred, never a `icw2 = 0` answer).
    /* Re-aim (corr-w13-pic-8259): F-W13PIC-REV-1 -- the uninit
     * delivery `Some((0, 0))` baked the defect; the edge now waits
     * for init, then delivers under the programmed base. */
    #[test]
    fn reset_state_and_uninit_delivery() {
        let mut p = PicPair::new();
        assert!(!p.initialized());
        p.raise_line(pic::PIC_IRQ_PIT);
        assert_eq!(p.raises(), 1);
        assert_eq!(p.take_pending(), None);
        assert_eq!(p.delivered(), 0);
        assert!(!p.int_asserted());
        let (mirr, _, _, _, _, _) = p.regs();
        assert_eq!(mirr, 0x01, "the edge latched IRR, not a delivery");
        // ICW1's request-file reset drops the latched edge like
        // silicon; a post-init raise then delivers under the real
        // base. `initialized()` is pair-wide, so the slave's
        // sequence lands too.
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x01);
        assert!(p.initialized());
        assert_eq!(p.take_pending(), None, "ICW1 cleared the stale request");
        p.raise_line(pic::PIC_IRQ_PIT);
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        assert_eq!(p.delivered(), 1);
        assert!(!p.int_asserted());
    }

    /// The full ICW sequence retires `initialized`, leaves both
    /// request files empty, and the default power-on mask is zero
    /// until OCW1 lands (open after `init_pair`'s unmask writes).
    #[test]
    fn icw_sequence_init_8259a() {
        let p = init_pair();
        assert!(p.initialized());
        assert_eq!(p.regs(), (0, 0, 0, 0, 0, 0));
        assert_eq!(p.imr16(), 0);
    }

    /// ICW1 mid-sequence resets the unit: a mask written before a
    /// re-init is cleared, matching silicon's ICW1 IMR reset.
    #[test]
    fn icw1_reinit_clears_mask() {
        let mut p = init_pair();
        p.write_data(true, 0xFF); // mask every master line
        assert_eq!(p.read_data(true), 0xFF);
        p.write_cmd(true, 0x11); // re-open init
        assert_eq!(p.read_data(true), 0); // IMR cleared by ICW1
                                          // Finish the sequence; the pair is deliverable again.
        p.write_data(true, 0x30);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        assert!(p.initialized());
    }

    /// A raised line resolves to (global irq, ICW2 | line) and latches
    /// into `out` for the leg's drain.
    #[test]
    fn raise_delivers_icw2_vector() {
        let mut p = init_pair();
        p.raise_line(pic::PIC_IRQ_PIT);
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        assert_eq!(p.last_delivery(), (0, 0x20));
        assert_eq!(p.take_pending(), None);
    }

    /// IMR gates delivery: a masked line latches IRR and never
    /// resolves; unmasking releases it like silicon.
    #[test]
    fn mask_gates_and_unmask_releases() {
        let mut p = init_pair();
        p.write_data(true, 0x01); // mask IR0
        assert_eq!(p.imr16(), 0x0001);
        p.raise_line(0);
        assert_eq!(p.take_pending(), None, "masked line must not resolve");
        p.write_data(true, 0x00); // unmask
        assert_eq!(p.take_pending(), Some((0, 0x20)));
    }

    /// Fully-nested priority: with IR0 in service, the lower-priority
    /// IR1 stays pending until the master's nonspecific EOI lands.
    #[test]
    fn isr_nesting_gates_lower_priority() {
        let mut p = init_pair();
        p.raise_line(0);
        p.raise_line(1);
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        assert_eq!(p.take_pending(), None, "IR1 blocked behind in-service IR0");
        let (mirr, misr, _, sirr, sisr, _) = p.regs();
        assert_eq!(mirr, 0x02, "IR1 still in the request file");
        assert_eq!(misr, 0x01, "IR0 committed in-service");
        assert_eq!(sirr | sisr, 0);
        p.write_cmd(true, 0x20); // OCW2 nonspecific EOI
        assert_eq!(p.take_pending(), Some((1, 0x21)));
    }

    /// The special mask releases resolution: with SMM set, a lower
    /// line resolves despite the higher in-service bit; the latch
    /// drains lowest global line first.
    #[test]
    fn special_mask_releases_nesting() {
        let mut p = init_pair();
        p.raise_line(0);
        p.write_cmd(true, 0x68); // OCW3: ESMM=1 SMM=1
        p.raise_line(5);
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        assert_eq!(p.take_pending(), Some((5, 0x25)));
    }

    /// Slave delivery rides the cascade: IRQ8 commits master IR2
    /// *and* slave IR0; the vector is the slave's base. A follow-on
    /// slave request waits behind slave ISR until both EOIs land
    /// (slave first, then the master's cascade bit).
    #[test]
    fn cascade_delivery_and_two_step_eoi() {
        let mut p = init_pair();
        p.raise_line(pic::PIC_IRQ_RTC);
        assert_eq!(p.take_pending(), Some((8, 0x28)));
        p.raise_line(9);
        assert_eq!(p.take_pending(), None, "slave IR1 blocked behind slave IR0");
        p.write_cmd(false, 0x20); // slave EOI
        p.write_cmd(true, 0x20); // master EOI (the cascade bit)
        assert_eq!(p.take_pending(), Some((9, 0x29)));
        // IRQ14 (slave IR6) still nests behind the in-service IR1 --
        // clear both sides again, then it resolves identically.
        p.raise_line(14);
        assert_eq!(p.take_pending(), None);
        p.write_cmd(false, 0x20);
        p.write_cmd(true, 0x20);
        assert_eq!(p.take_pending(), Some((14, 0x2E)));
    }

    /// An assert on the cascade line with an empty slave hands the
    /// INTA off to the slave, which answers its own spurious shape
    /// (global 15, slave.ICW2|7 = the architected spurious IRQ15)
    /// without committing slave ISR.
    /* Re-aim (corr-w13-pic-8259): F-W13PIC-REV-5 -- the
     * master-shaped `(7, 0x27)` answer baked the defect; the slave
     * answers its own `(15, 0x2F)` on the cascade. */
    #[test]
    fn spurious_irq15_on_empty_cascade() {
        let mut p = init_pair();
        p.raise_line(2); // direct assert on master's cascade input
        assert_eq!(p.spurious(), 1);
        assert_eq!(p.take_pending(), Some((15, 0x2F)));
        // The slave request file is untouched by the spurious answer.
        let (_, _, _, sirr, sisr, _) = p.regs();
        assert_eq!(sirr | sisr, 0);
    }

    /// OCW3 read-select: the command port returns IRR by default,
    /// ISR after RR/RIS selects it; reads are non-destructive.
    #[test]
    fn ocw3_irr_isr_read_select() {
        let mut p = init_pair();
        p.raise_line(5); // resolves: IRR->ISR on the master
        assert_eq!(p.read_cmd(true), 0, "IRR view post-resolve");
        p.write_cmd(true, 0x0B); // OCW3: read ISR next
        assert_eq!(p.read_cmd(true), 0x20);
        assert_eq!(p.read_cmd(true), 0x20, "ISR read is a latch, not a pop");
        p.write_cmd(true, 0x0A); // back to IRR
        assert_eq!(p.read_cmd(true), 0);
    }

    /// The OCW3 poll-read is an INTA on silicon: it applies the
    /// same in-service arbitration a delivery does (a line blocked
    /// behind the in-service stack is NOT a pending interrupt) and
    /// commits the reported line IRR -> ISR -- then the poll latch
    /// clears.
    /* Re-aim (corr-w13-pic-8259): F-W13PIC-REV-7 -- the inert
     * `0x80 | 4` answer for a blocked line baked the defect; the
     * poll now arbitrates and commits like an acknowledge. */
    #[test]
    fn poll_command_answers_pending() {
        let mut p = init_pair();
        p.raise_line(0); // resolves: IRR0 -> ISR0
        p.raise_line(4); // blocked by nesting: stays in IRR
        p.write_cmd(true, 0x0C); // OCW3 poll
        assert_eq!(
            p.read_cmd(true),
            0,
            "a line blocked behind ISR is not a pending interrupt"
        );
        // One-shot: the next read resumes the IRR view (IR4 still
        // pending in the request file -- a blocked line is not
        // consumed either).
        assert_eq!(p.read_cmd(true), 0x10, "poll is a one-shot answer");
    }

    /// Rotation: the set-priority command makes the line after `low`
    /// rank 0 -- with low=2, IR3 preempts an in-service IR0.
    #[test]
    fn ocw2_rotation_and_set_priority() {
        let mut p = init_pair();
        p.raise_line(0);
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        p.write_cmd(true, 0xC2); // set-priority: lowest = IR2
        p.raise_line(3);
        assert_eq!(
            p.take_pending(),
            Some((3, 0x23)),
            "IR3 outranks the in-service IR0 under low=2"
        );
    }

    /// AEOI (ICW4 bit1): the in-service bit clears at delivery, so
    /// the next line resolves without an EOI write.
    #[test]
    fn auto_eoi_never_blocks() {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x03); // ICW4: 8086 + AEOI
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x03);
        assert!(p.initialized());
        p.raise_line(1);
        p.raise_line(3); // would nest-block under manual EOI
        p.raise_line(9);
        assert_eq!(p.take_pending(), Some((1, 0x21)));
        assert_eq!(p.take_pending(), Some((3, 0x23)));
        assert_eq!(p.take_pending(), Some((9, 0x29)));
    }

    /// ELCR: the trigger-mode bytes store and read back verbatim at
    /// 0x4D0/0x4D1 (the edge-semantics bound is the model's named
    /// simplification -- every leg source is edge-class).
    #[test]
    fn elcr_round_trip() {
        let mut p = init_pair();
        p.write_elcr(0, 0xF8);
        p.write_elcr(1, 0xE0);
        assert_eq!(p.read_elcr(0), 0xF8);
        assert_eq!(p.read_elcr(1), 0xE0);
    }

    /// The cascade exists only through the master's programmed
    /// ICW3 word: a master the guest declared single (SNGL=1, or
    /// ICW3 written with no slave bits) has no cascade input and
    /// never delivers slave lines; the programmed IR2 word rides
    /// the normal delivery.
    /* Re-aim (corr-w13-pic-8259): F-W13PIC-REV-9 -- the IR2
     * default before ICW3 landed (and the phantom cascade under a
     * declared-single master) baked the defect; cascade_line() now
     * reports None for SNGL/ICW3=0. */
    #[test]
    fn cascade_requires_programmed_icw3() {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x12); // ICW1: SNGL=1, IC4=0
        p.write_data(true, 0x20); // ICW2 retires the sequence
        assert!(!p.initialized(), "slave side never ran init");
        p.raise_line(8);
        assert_eq!(
            p.take_pending(),
            None,
            "declared-single master has no cascade"
        );
        assert!(!p.int_asserted());
        // A cascade programmed via ICW3 delivers normally.
        let mut q = init_pair();
        q.raise_line(8);
        assert_eq!(q.take_pending(), Some((8, 0x28)));
    }

    /// The INT line toward the CPU is the `out` latch: asserted while
    /// a resolved delivery waits at the inject door, deasserted once
    /// drained; a masked or nesting-blocked request never raises it.
    #[test]
    fn int_asserts_and_deasserts() {
        let mut p = init_pair();
        assert!(!p.int_asserted(), "idle pair holds INT low");
        p.raise_line(4); // masked? no -- unmasked, resolves
        assert!(p.int_asserted());
        assert_eq!(p.take_pending(), Some((4, 0x24)));
        assert!(!p.int_asserted(), "drained latch drops INT");
        // A blocked request does not assert INT.
        p.raise_line(0);
        p.raise_line(7); // nests behind in-service IR0
        assert_eq!(p.take_pending(), Some((0, 0x20)));
        assert!(!p.int_asserted(), "blocked IR7 must not assert INT");
    }

    /// Misprogramming shapes the model accepts verbatim rather than
    /// refusing: an unaligned ICW2 drops its low three bits (silicon
    /// behavior -- the irq's own offset lives there), the reserved
    /// OCW2 pattern (SL set, EOI clear) is a NOP, and a data write
    /// mid-sequence lands as the next ICW word, never a mask.
    #[test]
    fn misprogramming_shapes() {
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11); // ICW1
        p.write_data(true, 0x3F); // ICW2 with low bits set -> 0x38
        p.write_data(true, 0x04); // ICW3
        p.write_data(true, 0x01); // ICW4
        p.raise_line(1);
        assert_eq!(p.take_pending(), Some((1, 0x38 | 1)), "ICW2 8-aligned");
        // Reserved OCW2 (0x40: R=0 SL=1 EOI=0) is a silicon NOP.
        let before = p.regs();
        p.write_cmd(true, 0x40);
        assert_eq!(p.regs(), before, "reserved OCW2 mutates nothing");
        // ICW1 with IC4=0 retires after ICW3 -- the next data write is
        // OCW1, not a dropped ICW4.
        let mut q = PicPair::new();
        q.write_cmd(true, 0x10); // ICW1: cascade, no ICW4
        q.write_data(true, 0x30); // ICW2
        q.write_data(true, 0x04); // ICW3 retires the sequence (IC4=0)
        q.write_data(true, 0xFF); // lands as OCW1, not a dropped ICW4
        assert_eq!(q.read_data(true), 0xFF);
        assert!(!q.initialized(), "slave side never ran init");
    }

    /// The leg wiring anchors: instantiation beside the PIT/RTC,
    /// raises on both device edges, the IF-gated drain, all six port
    /// arms, and the census print.
    #[test]
    fn leg_wiring_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "pic::PicPair::new()",
            "pic.raise_line(pic::PIC_IRQ_PIT)",
            "pic.raise_line(pic::PIC_IRQ_RTC)",
            "pic.take_pending()",
            "pic::PIC_MASTER_CMD_PORT",
            "pic::PIC_SLAVE_CMD_PORT",
            "pic::ELCR0_PORT",
            "pic::ELCR1_PORT",
            "w13 done: pic_raises=",
        ] {
            assert!(leg.contains(needle), "leg anchor missing: {needle}");
        }
        let md = read_anchor(MOD_RS);
        assert!(md.contains("pub mod pic;"), "boot/mod.rs mount missing");
        let src = read_anchor(PIC_RS);
        for needle in [
            "PIC_MASTER_CMD_PORT: u16 = 0x20",
            "PIC_SLAVE_CMD_PORT: u16 = 0xA0",
            "ELCR0_PORT: u16 = 0x4D0",
        ] {
            assert!(src.contains(needle), "model anchor missing: {needle}");
        }
    }

    /// The lane doc names every simplification the model carries --
    /// nothing is silently unmodeled.
    #[test]
    fn lane_doc_names_bounds() {
        let doc = read_anchor(LANE_DOC);
        for needle in ["ELCR", "LTIM", "spurious", "poll", "SFNM", "INTA"] {
            assert!(doc.contains(needle), "bound unnamed in lane doc: {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census at the lane tip.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w13-pic-8259 |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w13_pic_8259;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w13-pic-8259", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        /* Re-aim (corr-w13-pic-8259): 560 -> 562, the rev + corr
         * END rows landed since this literal froze. */
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 562 -> 565 — both merged chains admitted at sweep tip */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w13_pic_8259::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
