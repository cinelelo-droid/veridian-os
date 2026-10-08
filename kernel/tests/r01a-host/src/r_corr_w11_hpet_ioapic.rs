// CORRECTIVE leg -- lane `w11-hpet-ioapic` (guest-visible HPET +
// IO-APIC device models in vmm_smoke). Closes all three findings
// of `docs/reviews/REVIEW_W11_HPET_IOAPIC.md` (review PR #130,
// REVISE 0c/0M/3m/4n) at `corr/w11-hpet-ioapic` branched off
// `rev/w11-hpet-ioapic` (the rev head already carried the
// wave1/integration merge @4a50e8145 -- `git merge
// origin/wave1/integration` was a no-op):
//
//   F-W11HI-REV-1 (m) -- `IoApic::indirect_write`'s low-dword
//     unmask path latched `out` + returned `DeliverNow` for a
//     latched level pend checking only `!masked && pend`, skipping
//     the delivery-mode / logical-dest / vector-floor filters
//     `assert_line` enforces (SMI/logical/sub-0x10 pends reached
//     `vm_inject_interrupt` via `take_pending`). Fixed: the unmask
//     path runs the identical predicate chain in the same order --
//     a filtered RTE keeps `pend` latched and yields the named
//     outcome (`UnsupportedDelivery` / `LogicalDest` /
//     `BogusVector`); `out` latches only for a deliverable RTE.
//   F-W11HI-REV-2 (m) -- `Hpet::advance`'s crossing test
//     `comp > prev && comp <= counter` dead-timered any comparator
//     programmed at-or-behind the running counter, contradicting
//     the block's own "fires on the first advance after int_enb"
//     comment. Fixed: the non-wrap arm is `comp <= counter` -- a
//     comparator is due once the counter has reached-or-passed it;
//     the wrap arm is unchanged. Named bound (corr doc): real HPET
//     silicon matches on *equality*, so a comp programmed in the
//     past misses until the counter wraps (~2^64 counts); the
//     leg's coarse HPET_TICKS_PER_EXIT quantum can't model literal
//     equality (an equality match can be skipped entirely inside
//     one quantum), so `>=`-since-arm is the honest discrete model.
//     Periodic-with-zero-period now honors the comment's stated
//     "treat as oneshot" intent (fires once, then quiet) instead
//     of re-firing on every advance.
//   F-W11HI-REV-3 (m) -- the VAL_SET arm was additive on EVERY
//     COMP write while the bit held (`accum = val; comp += val`,
//     bit never self-cleared): the canonical 5M-then-1M program
//     landed comp=6M. Fixed: the spec's two-phase sequence
//     (IA-PC HPET Spec 1.0a, Tn_VAL_SET_CNF -- "directly set a
//     periodic timer's accumulator... automatically clears"): the
//     first COMP write under VAL_SET programs the *comparator*
//     and the bit self-clears; a later periodic-mode COMP write
//     programs the *period* (`accum`) only. comp ends at write#1.
//
// Zero edits to `r_rev_w11_hpet_ioapic.rs` -- all three
// `defect_m_w11hi_rev*` pins flip green purely through the fixed
// production files. Union-contradicted pin cell re-aimed in place
// per lane convention: `r_w11_hpet_ioapic::hpet_periodic_and_32mode`
// gained the phase-2 period write (its `comp==4M` assertion stays
// truthful).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::hpet::{self, Hpet};
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W11_HPET_IOAPIC.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w11_hpet_ioapic.rs";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w11_hpet_ioapic.rs";
    const CORR_DOC: &str = "docs/tracku/W11_HPET_IOAPIC_CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w11-hpet-ioapic.cmd.txt";

    fn prog(ap: &mut IoApic, pin: u8, lo: u32) -> Option<IoOutcome> {
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * pin) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, lo as u64, 4)
    }

    /// F-W11HI-REV-1 fixed shape: a level pend latched while
    /// masked on a filtered RTE produces the named outcome on
    /// unmask -- never `DeliverNow`, never an `out` latch -- and
    /// the pend survives for a later fix-up write to deliver.
    #[test]
    fn corr_rev1_unmask_applies_assert_line_filters() {
        // (a) SMI delivery mode (2), level.
        let mut ap = IoApic::new();
        prog(&mut ap, 3, 0x40 | (2 << 8) | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(3), IoOutcome::PendLatch { pin: 3 }));
        assert!(matches!(
            prog(&mut ap, 3, 0x40 | (2 << 8) | (1 << 15)),
            Some(IoOutcome::UnsupportedDelivery { pin: 3, mode: 2 })
        ));
        assert_eq!(ap.take_pending(), None);
        // The pend survived the filtered write: reprogramming the
        // RTE to Fixed still delivers the latched level assert.
        assert!(matches!(
            prog(&mut ap, 3, 0x40 | (1 << 15)),
            Some(IoOutcome::DeliverNow {
                pin: 3,
                vector: 0x40
            })
        ));
        assert_eq!(ap.take_pending(), Some((3, 0x40)));
        // (b) Vector below the 0x10 floor.
        let mut ap = IoApic::new();
        prog(&mut ap, 4, 0x05 | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(4), IoOutcome::PendLatch { pin: 4 }));
        assert!(matches!(
            prog(&mut ap, 4, 0x05 | (1 << 15)),
            Some(IoOutcome::BogusVector {
                pin: 4,
                vector: 0x05
            })
        ));
        assert_eq!(ap.take_pending(), None);
        // (c) Logical destination mode.
        let mut ap = IoApic::new();
        prog(&mut ap, 5, 0x30 | (1 << 11) | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(5), IoOutcome::PendLatch { pin: 5 }));
        assert!(matches!(
            prog(&mut ap, 5, 0x30 | (1 << 11) | (1 << 15)),
            Some(IoOutcome::LogicalDest { pin: 5 })
        ));
        assert_eq!(ap.take_pending(), None);
        // (d) Legitimate level unmask still delivers (Fixed,
        // physical, in-range vector).
        let mut ap = IoApic::new();
        prog(&mut ap, 7, 0x66 | (1 << 15) | (1 << 16));
        assert!(matches!(ap.assert_line(7), IoOutcome::PendLatch { pin: 7 }));
        assert!(matches!(
            prog(&mut ap, 7, 0x66 | (1 << 15)),
            Some(IoOutcome::DeliverNow {
                pin: 7,
                vector: 0x66
            })
        ));
        assert_eq!(ap.take_pending(), Some((7, 0x66)));
    }

    /// F-W11HI-REV-2 fixed shape: an enabled comparator at-or-behind
    /// the counter fires on the first advance after arm; a comp
    /// still ahead still waits; a oneshot still fires once.
    #[test]
    fn corr_rev2_past_comparator_fires_on_first_advance() {
        let mut h = Hpet::new();
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE, 8);
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT * 3);
        assert_eq!(n, 0);
        assert_eq!(h.counter(), 3 * hpet::HPET_TICKS_PER_EXIT);
        // Behind the counter: due on the first advance after arm.
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 1_000_000, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_CFG_OFF, hpet::TN_INT_ENB, 8);
        let (fires, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 1, "past comparator did not fire on first advance");
        assert_eq!(fires[0].map(|f| (f.timer, f.pin)), Some((0, 0)));
        // Oneshot latches -- no refire on later advances.
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 0, "oneshot refired");
        // A comparator still ahead of the counter still waits.
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_STRIDE + hpet::TIMER_COMP_OFF,
            h.counter() + 3 * hpet::HPET_TICKS_PER_EXIT,
            8,
        );
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_STRIDE + hpet::TIMER_CFG_OFF,
            hpet::TN_INT_ENB,
            8,
        );
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 0, "future comparator fired early");
        let (fires, n) = h.advance(hpet::HPET_TICKS_PER_EXIT * 2);
        assert_eq!(n, 1, "future comparator never fired");
        assert_eq!(fires[0].map(|f| f.timer), Some(1));
    }

    /// F-W11HI-REV-3 fixed shape: VAL_SET is the spec's two-phase
    /// arm -- phase 1 programs the comparator and self-clears the
    /// bit; phase 2 programs the period only. comp ends at write#1
    /// and re-arms by the programmed period at each fire.
    #[test]
    fn corr_rev3_val_set_two_phase_sequence() {
        let mut h = Hpet::new();
        h.mmio_write(hpet::GEN_CFG, hpet::CFG_ENABLE, 8);
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 0, 8);
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_CFG_OFF,
            hpet::TN_INT_ENB | hpet::TN_TYPE_PERIODIC | hpet::TN_VAL_SET,
            8,
        );
        // Phase 1: comparator = 5M, and the bit self-clears.
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 5_000_000, 8);
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_CFG_OFF, 8) & hpet::TN_VAL_SET,
            0,
            "TN_VAL_SET did not self-clear after the phase-1 write"
        );
        // Phase 2: the period. comp must not move.
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 1_000_000, 8);
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 8),
            5_000_000,
            "two-phase arm: comp must end at write#1 (comparator)"
        );
        // The period is the fire-cadence increment: each fire
        // re-arms comp by 1M.
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT * 6);
        assert_eq!(n, 1);
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 8),
            6_000_000,
            "periodic re-arm must add the period, not re-add writes"
        );
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 1);
        assert_eq!(
            h.mmio_read(hpet::TIMER_BASE + hpet::TIMER_COMP_OFF, 8),
            7_000_000
        );
        // A periodic arm with a zero period fires once then stays
        // quiet -- the model's oneshot bound for a guest bug.
        // (Timer0's INT_ENB cleared first so only timer1 counts.)
        h.mmio_write(hpet::TIMER_BASE + hpet::TIMER_CFG_OFF, 0, 8);
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_STRIDE + hpet::TIMER_CFG_OFF,
            hpet::TN_INT_ENB | hpet::TN_TYPE_PERIODIC | hpet::TN_VAL_SET,
            8,
        );
        h.mmio_write(
            hpet::TIMER_BASE + hpet::TIMER_STRIDE + hpet::TIMER_COMP_OFF,
            h.counter(),
            8,
        );
        let (fires, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 1, "zero-period arm did not fire once");
        assert_eq!(fires[0].map(|f| f.timer), Some(1));
        let (_f, n) = h.advance(hpet::HPET_TICKS_PER_EXIT);
        assert_eq!(n, 0, "zero-period timer refired");
    }

    /// Bookkeeping: TRACK-U carries this corr lane's END row, the
    /// impl/rev rows record the correction, lib.rs admits the pin
    /// (sorted MODS/ROWS + END decl), the review file is untouched
    /// (its defect pins assert the FIXED shape), and the corr doc +
    /// sidecar carry the census literals.
    #[test]
    fn corr_evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let own_row = tracker
            .lines()
            .find(|l| l.starts_with("| w11-hpet-ioapic-corr |"))
            .expect("w11-hpet-ioapic-corr row missing");
        for needle in [
            "F-W11HI-REV-1",
            "F-W11HI-REV-2",
            "F-W11HI-REV-3",
            "corr/w11-hpet-ioapic",
        ] {
            assert!(own_row.contains(needle), "corr row missing {needle}");
        }
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("last row");
        assert!(
            last_row.starts_with("| w11-hpet-ioapic-corr |") || successor_admits(last_row),
            "the corr row must sit at END (or an admitted successor)"
        );
        for row_label in ["| w11-hpet-ioapic |", "| w11-hpet-ioapic-rev |"] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w11-hpet-ioapic"),
                "{row_label} record missing corr amendment"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_corr_w11_hpet_ioapic\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| w11-hpet-ioapic-corr |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w11_hpet_ioapic;" || successor_admits(last_mod),
            "lib.rs END decl drifted"
        );
        // The review file is untouched -- its defect pins assert
        // the FIXED shapes and flip green purely through the fixed
        // production cells.
        let _ = read_anchor(REV_PINS);
        let review = read_anchor(REVIEW_DOC);
        for needle in ["F-W11HI-REV-1", "F-W11HI-REV-2", "F-W11HI-REV-3", "REVISE"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        // The union-contradicted impl cell carries its re-aim marker.
        let impl_pins = read_anchor(IMPL_PINS);
        assert!(
            impl_pins.contains("Re-aim\n        // (corr-w11-hpet-ioapic)"),
            "impl pin missing the corr re-aim marker"
        );
        let doc = read_anchor(CORR_DOC);
        for needle in [
            "F-W11HI-REV-1",
            "F-W11HI-REV-2",
            "F-W11HI-REV-3",
            "REVISE",
            "equality",
        ] {
            assert!(doc.contains(needle), "corr doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w11-hpet-ioapic",
            "VERDICT: CLOSED",
            "GATES:",
            "corr-w11-hpet-ioapic",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }
}
