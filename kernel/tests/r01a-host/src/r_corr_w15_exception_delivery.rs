//! CORRECTIVE leg -- lane `corr-w15-exception-delivery` closing
//! all six findings of the hostile review
//! `rev-w15-exception-delivery` (verdict REVISE -- 0c/0M/2m/4n,
//! `docs/reviews/REVIEW_W15_EXCEPTION_DELIVERY.md`). Branched off
//! the review head `ba327ff82` and fused with the
//! `wave1/integration` tip `52d048e41` (fast-forward -- the rev
//! head was already merged at the tip).
//!
//!   * F-W15ED-REV-1 (m): `GpaMap` keeps the frozen
//!     `recs: [GpaRec; 64]` literal (the sibling green pin
//!     requires it verbatim), so the silent-drop class closes on
//!     the counted arm: a `dropped` field counts every push past
//!     capacity, an `else` arm increments it, and the
//!     `w4 gmem recs=... dropped=` census line prints it at
//!     commit time -- the next overflow announces itself.
//!   * F-W15ED-REV-2 (m): the upstream heal is disclosed -- the
//!     fused wave1 tip carried committed merge-conflict markers
//!     inside `linux_leg.rs` (the `w15 done:` census block, merge
//!     `ab436d34f`) and did not parse; the union heal kept both
//!     census prints. Disclosed in the ADR, the lane doc, and
//!     the impl sidecar.
//!   * F-W15ED-REV-3 (n): every bound figure re-derived from the
//!     committed log -- exits=34,113 (the committed tail), the
//!     61,532-page zero fill of the 256 MiB plan
//!     (`zeros=604 (+119x2MiB)` over `ram=0x10000000`); the
//!     `io_serial_*`/`pv_native_safe_halt`/`serial_putc` symbol
//!     attributions are scoped to offline resolutions, and the
//!     `w10 inject vec=0xec exits=N ok=1` committed form is
//!     quoted.
//!   * F-W15ED-REV-4 (n): the nine `No irq handler for 0.48`
//!     deliveries are named -- the W9 cadence's direct-inject of
//!     ISA IRQ0 vector 0x30 (decimal 48) when
//!     `ioapic.assert_line(2)` resolves no route; the door is now
//!     counted as `w15_vec30_injects` and printed at the bound
//!     (`w15 tick w9inj vec=0x30 n=`).
//!   * F-W15ED-REV-5 (n): the absolute claim is qualified --
//!     "no ARMED producer missed a delivery", with the unarmed/
//!     unmodeled door scoped as invisible to this census.
//!   * F-W15ED-REV-6 (n): the w15-exception-delivery ROWS pair
//!     sits in sorted position before `| w15-halt-wake |`.
//!
//! `defect_*_w15ed_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the
//! review doc's findings (a corrective addendum marks each
//! CLOSED). Lane doc `docs/tracku/W15_CORR_EXCEPTION_DELIVERY.md`;
//! sidecar `kernel/logs/solo-integration/corr-w15-exception-delivery.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W15_EXCEPTION_DELIVERY.md";
    const LANE_DOC: &str = "docs/tracku/W15_EXCEPTION_DELIVERY.md";
    const CORR_DOC: &str = "docs/tracku/W15_CORR_EXCEPTION_DELIVERY.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-exception-delivery.cmd.txt";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w15_exception_delivery.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w15_exception_delivery.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_EXCEPTION_DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w15-exception-delivery.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w15_exception_delivery.rs";

    // === F-W15ED-REV-1 (m): the drop class counts itself ===

    /// The counted arm lands: `dropped` is a named field, the
    /// `push` else arm increments it, and the `w4 gmem` census
    /// prints `dropped=` at commit time. The frozen
    /// `recs: [GpaRec; 64]` literal and the `if self.len <
    /// self.recs.len()` guard stay verbatim (sibling green pins
    /// require them).
    #[test]
    fn corr_rev1_gmap_drop_counted() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "recs: [GpaRec; 64]",
            "dropped: u64",
            "if self.len < self.recs.len() {",
            "self.dropped += 1;",
            "dropped=",
            "w4 gmem recs=",
            "print_u64(gmap.dropped)",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The counter sits inside the push else arm, ordered
        // after the bounded write.
        let write = leg.find("self.len += 1;").expect("bounded write");
        let drop = leg.find("self.dropped += 1;").expect("drop arm");
        assert!(write < drop, "drop arm ordered after the write arm");
    }

    // === F-W15ED-REV-2 (m): the base-damage heal is disclosed ===

    /// All three narrative files name the committed-marker base
    /// and the union heal (what was kept, that nothing was
    /// dropped). The finding's merge id is on record.
    #[test]
    fn corr_rev2_marker_heal_disclosed() {
        for path in [ADR, LANE_DOC, SIDECAR_IMPL] {
            let s = read_anchor(path);
            assert!(
                s.contains("conflict marker"),
                "{path} does not disclose the committed markers"
            );
            assert!(
                s.contains("ab436d34f"),
                "{path} does not name the damaging merge"
            );
        }
    }

    // === F-W15ED-REV-3 (n): bound numbers re-derived or scoped ===

    /// The committed log's own census drives the corrected
    /// figures: exits=34113 tail, zeros=604 (+119x2MiB) = 61,532
    /// pages over ram=0x10000000 = 256 MiB. The banned figures
    /// are absent from every file the finding names and the
    /// re-derived values are present where the narrative quotes
    /// them.
    #[test]
    fn corr_rev3_bound_numbers_rederived() {
        for path in [ADR, LANE_DOC, SIDECAR_IMPL, IMPL_PINS, TRACKER] {
            let s = read_anchor(path);
            for bad in ["~150 K", "~150K", "768 MiB guest", "33,856", "~20 K PIO"] {
                assert!(!s.contains(bad), "{path} still quotes {bad}");
            }
        }
        for path in [ADR, LANE_DOC] {
            let s = read_anchor(path);
            assert!(s.contains("61,532"), "{path} missing 61,532");
            assert!(s.contains("256 MiB"), "{path} missing 256 MiB");
            assert!(s.contains("34,113"), "{path} missing 34,113");
        }
        // The symbol attributions are scoped to offline
        // resolutions, not asserted as committed evidence.
        for path in [ADR, LANE_DOC, SIDECAR_IMPL] {
            let s = read_anchor(path);
            assert!(
                s.contains("resolved offline") || s.contains("offline symbol"),
                "{path} does not scope the symbol attribution"
            );
        }
        // The committed inject-line form is quoted (and the stale
        // `vec=0xec ok=1` form is gone everywhere).
        for path in [ADR, LANE_DOC, SIDECAR_IMPL, TRACKER] {
            let s = read_anchor(path);
            assert!(
                !s.contains("vec=0xec ok=1"),
                "{path} still quotes the stale inject form"
            );
        }
        assert!(
            read_anchor(ADR).contains("vec=0xec exits=N ok=1"),
            "ADR inject form"
        );
        assert!(
            read_anchor(SIDECAR_IMPL).contains("w10 inject vec=0xec exits=N ok=1"),
            "sidecar inject form"
        );
    }

    // === F-W15ED-REV-4 (n): the 0.48 class is named + counted ===

    /// All three narrative files name the 0.48 class, and the leg
    /// counts the door the ioapic ledger cannot see: the W9
    /// cadence's direct-inject of vector 0x30 (decimal 48).
    #[test]
    fn corr_rev4_unhandled_48_named() {
        for path in [ADR, LANE_DOC, SIDECAR_IMPL] {
            let s = read_anchor(path);
            assert!(s.contains("0.48"), "{path} does not name the class");
            assert!(s.contains("0x30"), "{path} does not name the vector");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w15_vec30_injects",
            "w15_vec30_injects += 1;",
            "w15 tick w9inj vec=0x30 n=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The counter increments only on the direct-inject door:
        // decl precedes the bound census print.
        let decl = leg.find("let w15_vec30_injects" /* heal (w25-heal-derived, needle): mut dropped -- union const init */).expect("decl");
        let census = leg
            .find("w15 tick w9inj vec=0x30 n=")
            .expect("bound census print");
        assert!(decl < census, "decl precedes the census print");
    }

    // === F-W15ED-REV-5 (n): the negative is qualified ===

    /// The absolute phrase is gone from the two files the finding
    /// names, replaced by the armed-producer qualification with
    /// the unarmed door scoped as invisible.
    #[test]
    fn corr_rev5_model_miss_scoped() {
        for path in [ADR, SIDECAR_IMPL] {
            let s = read_anchor(path);
            assert!(
                !s.contains("not a model miss"),
                "{path} still asserts the absolute"
            );
            assert!(
                s.contains("ARMED producer missed") || s.contains("armed producer missed"),
                "{path} missing the qualified claim"
            );
        }
    }

    // === F-W15ED-REV-6 (n): the ROWS pair sits sorted ===

    /// The impl+rev row pair precedes `| w15-halt-wake |` -- the
    /// sorted position the sidecar claimed.
    #[test]
    fn corr_rev6_rows_admit_sorted() {
        let lib = read_anchor(LIB);
        let impl_row = lib
            .find("\"| w15-exception-delivery |\"")
            .expect("impl ROWS admit");
        let rev_row = lib
            .find("\"| w15-exception-delivery-rev |\"")
            .expect("rev ROWS admit");
        let halt_row = lib
            .find("\"| w15-halt-wake |\"")
            .expect("halt-wake ROWS admit");
        assert!(
            impl_row < rev_row && rev_row < halt_row,
            "impl < rev < halt-wake ordering"
        );
    }

    // === defect pins verbatim ===

    /// The review file's six defect pins assert the correct
    /// state and flip green only through this lane's fixes --
    /// the pin names exist verbatim, zero edits; the review doc's
    /// findings stay byte-stable and the corrective addendum
    /// marks each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w15ed_rev1_gmap_drop_class_armed",
            "defect_m_w15ed_rev2_base_marker_heal_disclosed",
            "defect_n_w15ed_rev3_bound_numbers_rederived",
            "defect_n_w15ed_rev4_unhandled_48_named",
            "defect_n_w15ed_rev5_model_miss_scoped",
            "defect_n_w15ed_rev6_rows_admit_sorted",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W15ED-REV-{n}")),
                "missing finding F-W15ED-REV-{n}"
            );
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 6);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w15-exception-delivery |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w15-exception-delivery |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w15_exception_delivery;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w15_exception_delivery;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w15_exception_delivery\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w15-exception-delivery |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=6 {
            assert!(
                corr.contains(&format!("F-W15ED-REV-{n}")),
                "corr doc missing F-W15ED-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
