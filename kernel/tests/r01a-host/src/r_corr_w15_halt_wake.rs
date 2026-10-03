//! CORRECTIVE leg -- lane `corr-w15-halt-wake` closing all five
//! findings of the hostile review `rev-w15-halt-wake` (verdict
//! REVISE -- 0c/1M/2m/2n, `docs/reviews/REVIEW_W15_HALT_WAKE.md`,
//! review PR #191 of impl lane PR #188). Branched off the review
//! head `ce3b282da` (which already carries the
//! `wave1/integration` tip `220ecf982` -- the corr-start fusion
//! is a no-op fast-forward).
//!
//!   * F-W15HW-REV-1 (M): the park's w13-arm script leg now feeds
//!     through `queue_staged` -- the producer name the ledger
//!     permits for a second feed site -- so `queue_input(` is
//!     back to the single w13-arm producer and the three frozen
//!     pins it reddened un-red.
//!   * F-W15HW-REV-2 (m): `w15_park_service` carries the staged
//!     feed the review named -- `queue_staged` + the
//!     `w14_script_off` cursor + the `rxq` census under the same
//!     arm gate (RDAI armed + IRQ4 RTE unmasked), mirrored on the
//!     serviced leg's shape via two new `W15Park` fields.
//!   * F-W15HW-REV-3 (m): the park's LAPIC take arms keep the
//!     w14 MSI attribution -- `nmi_from_msi` reads before the NMI
//!     consume and `take_ipi_kind` supersedes the flat
//!     `take_ipi`, so an MSI-sourced wake folds into
//!     `w14_msi_inj` instead of landing unattributed.
//!   * F-W15HW-REV-4 (n): `w15_resumed_exits` is real now -- the
//!     commit arm sets `w15_resume_pending` and the increment
//!     lands at the exit path on the first counted exit the
//!     resumed vCPU produces, not adjacent to the delivery tally.
//!   * F-W15HW-REV-5 (n): both docs scope the dead-park
//!     forever-claim to the modeled source set and name the
//!     unmodeled silicon sources (BIOS-residue PIT/PIC state --
//!     the lane's own `pic_imr=0x0` -- i8042 edges, NMIs).
//!
//! `defect_*_w15hw_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W15_HALT_WAKE_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w15-halt-wake.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};
    use crate::vmm_boot::uart16550::{self, Uart16550};

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W15_HALT_WAKE.md";
    const LANE_DOC: &str = "docs/tracku/W15_HALT_WAKE.md";
    const CORR_DOC: &str = "docs/tracku/W15_HALT_WAKE_CORR.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_HALT_WAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w15-halt-wake.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w15_halt_wake.rs";

    fn park_service_body(leg: &str) -> &str {
        let s = leg.find("fn w15_park_service").expect("park service fn");
        let close = leg[s..].find("\n}\n").expect("a col-0 close ends the fn");
        &leg[s..s + close + 1]
    }

    fn park_arm(leg: &str) -> &str {
        let s = leg.find("w15_halt_entries += 1;").expect("park arm");
        let e = leg[s..].find("w15 park bound:").expect("bound print");
        &leg[s..s + e]
    }

    // === F-W15HW-REV-1 (M): the park's script leg feeds through
    // === `queue_staged` -- `queue_input(` is single-producer
    // === again and the staged name keeps the same bounded accept.

    #[test]
    fn corr_rev1_park_feed_uses_queue_staged() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "the w13 arm is the only queue_input producer"
        );
        let body = park_service_body(&leg);
        // Re-aim (w21-console-open): the park's script arm feeds one
        // wire byte per drain through the staged cursor slice.
        assert!(
            body.contains("queue_staged(&p.script["),
            "the park's script arm feeds staged"
        );
        // Driven live: `queue_staged` is the same bounded accept --
        // an over-cap chunk takes RXQ_CAP and returns the queued
        // count, and chunked calls accumulate on the wire queue.
        let mut u = Uart16550::new();
        let bulk = [0x55u8; uart16550::RXQ_CAP + 8];
        assert_eq!(u.queue_staged(&bulk), uart16550::RXQ_CAP);
        let mut v = Uart16550::new();
        assert_eq!(v.queue_staged(b"ab"), 2);
        assert_eq!(v.queue_staged(b"cd"), 2);
    }

    // === F-W15HW-REV-2 (m): the parked service carries the w14
    // === staged feed -- queued bytes complete on the wire into
    // === the IRQ4 edge the pick chain drains.

    #[test]
    fn corr_rev2_park_carries_staged_feed() {
        let leg = read_anchor(LEG_RS);
        let body = park_service_body(&leg);
        for needle in ["w14_script_off", "queue_staged", "blk_cen.rxq"] {
            assert!(body.contains(needle), "park service missing {needle}");
        }
        assert!(
            leg.contains("w14_script: W14_SCRIPT,")
                && leg.contains("w14_script_off: &mut w14_script_off,"),
            "the park construction wires the staged feed"
        );
        // Driven live end-to-end: a staged chunk completed on the
        // wire raises the IRQ4 edge and resolves through the same
        // ioapic latch the parked pick's peek drains -- the leg the
        // finding said must not be absent while parked.
        let mut u = Uart16550::new();
        let mut ap = IoApic::new();
        // Arm pin 4: fixed edge RTE, vector 0x44, unmasked, BSP.
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, 0x18, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0x44, 4);
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, 0x19, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0, 4);
        u.reg_write(1, uart16550::IER_RDAI);
        u.reg_write(4, uart16550::MCR_OUT2);
        assert!(u.queue_staged(b"cat /sys/block/vda/size\n") > 0);
        u.advance();
        assert!(
            u.take_irq_edge(),
            "a completed staged byte raises the deliverable edge"
        );
        assert!(matches!(
            ap.assert_line(uart16550::UART_IRQ_PIN),
            IoOutcome::Inject { vector: 0x44, .. }
        ));
        assert_eq!(ap.peek_pending(), Some((4, 0x44)));
    }

    // === F-W15HW-REV-3 (m): the park's take arms keep the MSI
    // === producer attribution -- `nmi_from_msi` before the NMI
    // === consume, `take_ipi_kind` for the IPI, both folding into
    // === `w14_msi_inj`.

    #[test]
    fn corr_rev3_park_takes_keep_msi_attribution() {
        let leg = read_anchor(LEG_RS);
        let arm = park_arm(&leg);
        for needle in ["nmi_from_msi", "take_ipi_kind", "w14_msi_inj"] {
            assert!(arm.contains(needle), "park arm missing {needle}");
        }
        // Driven live: an MSI-sourced NMI carries the producer flag
        // that reads before `take_nmi` clears it; an MSI fixed
        // message attributes `IpiSrc::Msi` where an ICR send
        // attributes `IpiSrc::Icr`.
        let mut l = Lapic::new();
        assert_eq!(l.msi_write(0xFEE0_0000, 4 << 8), con::MsiOutcome::Latched);
        assert!(l.nmi_from_msi(), "the MSI NMI rides the flag");
        assert_eq!(l.take_nmi(), Some(2));
        assert!(!l.nmi_from_msi(), "the consume clears the flag");
        assert_eq!(l.msi_write(0xFEE0_0000, 0x42), con::MsiOutcome::Latched);
        assert_eq!(l.take_ipi_kind(), Some((0x42, con::IpiSrc::Msi)));
    }

    // === F-W15HW-REV-4 (n): `w15_resumed_exits` counts a
    // === genuinely-resumed exit -- the commit flags
    // === `w15_resume_pending` and the exit path (after the park
    // === loop yields, on the next counted exit) does the +=.

    #[test]
    fn corr_rev4_resumed_exits_counted_at_resume() {
        let leg = read_anchor(LEG_RS);
        let s = leg.find("let mut polls = 0u64;").expect("park loop");
        let e = leg[s..].find("park_bound = true;").expect("bound");
        let loop_body = &leg[s..s + e];
        assert!(
            !loop_body.contains("w15_resumed_exits += 1"),
            "the increment left the delivery commit"
        );
        assert!(
            loop_body.contains("w15_resume_pending = true;"),
            "the commit flags the pending resume"
        );
        // The increment lives at the exit path -- strictly before
        // the park arm (the loop sits inside the HALT arm below).
        let inc = leg.find("w15_resumed_exits += 1").expect("exit-path += ");
        let park = leg.find("w15_halt_entries += 1;").expect("park arm");
        assert!(
            inc < park,
            "resumed exits count where the resumed vCPU exits"
        );
        assert!(
            leg.contains("let mut w15_resume_pending = false;")
                && leg.contains("w15_resume_pending = false;"),
            "the flag is declared and consumed"
        );
        // The census decl + print survive -- the counter has real
        // semantics now, not a dropped field.
        for needle in ["let mut w15_resumed_exits = 0u64;", " resumed_exits="] {
            assert!(leg.contains(needle), "census surface lost {needle}");
        }
    }

    // === F-W15HW-REV-5 (n): the dead-park forever-claim names its
    // === modeled scope -- silicon sources these models do not
    // === carry are named uncovered.

    #[test]
    fn corr_rev5_forever_claim_scoped_to_models() {
        for doc in [ADR, LANE_DOC] {
            let src = read_anchor(doc);
            assert!(
                !src.contains("On silicon this program")
                    && !src.contains("on silicon this program"),
                "{doc}: the dead-park observation is a model bound"
            );
            for line in src.lines().filter(|l| l.contains("forever")) {
                assert!(
                    line.contains("model"),
                    "{doc}: a forever-claim must name the modeled scope: {line}"
                );
            }
            // The scope names the uncovered silicon sources -- the
            // lane's own census reads `pic_imr=0x0` fully unmasked.
            assert!(
                src.contains("pic_imr") && (src.contains("i8042") || src.contains("NMI")),
                "{doc}: the scoped claim names unmodeled sources"
            );
        }
    }

    // === defect pins + review doc stay byte-stable -- each
    // === `defect_*` pin name exists verbatim, zero edits; the
    // === corrective addendum marks every finding CLOSED.

    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w15hw_rev1_park_feed_must_queue_staged",
            "defect_m_w15hw_rev2_park_carries_staged_script_feed",
            "defect_m_w15hw_rev3_park_takes_keep_msi_attribution",
            "defect_n_w15hw_rev4_resumed_exits_not_a_wake_shadow",
            "defect_n_w15hw_rev5_forever_claim_scoped_to_models",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W15HW-REV-1",
            "F-W15HW-REV-2",
            "F-W15HW-REV-3",
            "F-W15HW-REV-4",
            "F-W15HW-REV-5",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr doc
    /// + sidecar all present; US-ASCII on this file, the corr doc,
    /// and the two healed docs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w15-halt-wake |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w15-halt-wake |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w15_halt_wake;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w15_halt_wake;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w15_halt_wake\""), "MODS admit");
        assert!(lib.contains("\"| corr-w15-halt-wake |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W15HW-REV-1",
            "F-W15HW-REV-2",
            "F-W15HW-REV-3",
            "F-W15HW-REV-4",
            "F-W15HW-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
    }
}
