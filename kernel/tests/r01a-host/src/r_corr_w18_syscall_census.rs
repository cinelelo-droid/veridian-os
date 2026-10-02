//! CORRECTIVE leg -- lane `corr-w18-syscall-census` closing all
//! three findings of the hostile review `rev-w18-syscall-census`
//! (verdict REVISE -- 0c/0M/1m/2n,
//! `kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md`).
//! The `defect_*_w18sc_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w18_syscall_census.rs assert
//! the correct state and flip green on this tree with zero edits
//! to the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). Every fix lands inside
//! `vmm_smoke/src/linux_leg.rs` (`w18_frame_sample` +
//! `w18_frame_walk`) -- zero `kernel/src`/`shared`/`tools` bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W18SC-REV-1 (m) -- the errno-band arm now excludes the
//!      exact -ENOSYS entry stamp (`ax != 0xFFFF_FFFF_FFFF_FFDA`);
//!      the in-flight -38 no longer counts as a staged error or
//!      lands `first_ret`/`nr_err`. The residual bound is named
//!      honestly: a genuine -ENOSYS completion stages the same ax
//!      and is unobservable by the live-frame method (a (nr,ip)
//!      transition carries completions via `nr_done`; a frame torn
//!      down between samples loses the errno).
//!  F-W18SC-REV-2 (n) -- the admit gate reads `nr > 453`, the
//!      verified table top do_syscall_64's `cmp $0x1c6`
//!      establishes (dispatch indices 0..=453); the pre-corr
//!      `nr >= 450` gate silently unsampled the real nrs
//!      450..=453 and survives only as a quoted absorbed comment.
//!  F-W18SC-REV-3 (n) -- `w18 walk done` prints `trunc=`
//!      (`u64::from(node != sentinel)`): 0 iff the init_task
//!      sentinel was observed inside the 24-iteration cap, 1 on
//!      any other end -- cap, dead link, or dead node -- so
//!      tasks=24 no longer reads both "complete" and "capped".
//!
//! Corr doc `docs/tracku/W18_SYSCALL_CENSUS_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w18-syscall-census.cmd.txt`;
//! fresh carrier run `kernel/logs/corr-w18-syscall-census/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const IMPL_DOC: &str = "docs/tracku/W18_SYSCALL_CENSUS.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w18_syscall_census.rs";
    const CORR_DOC: &str = "docs/tracku/W18_SYSCALL_CENSUS_CORR.md";
    const CORR_LOG: &str = "kernel/logs/corr-w18-syscall-census/carrier-release.host-smp1-m768.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w18-syscall-census.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w18_syscall_census.rs";
    const MARK: &str = "corr (w18-syscall-census)";

    /// Slice out a function's source region between two markers
    /// (the second needle bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    // === F-W18SC-REV-1 (m): the -ENOSYS entry stamp is excluded ===

    /// The errno-band arm's predicate re-derived, not just grepped:
    /// the band floor admits every staged errno EXCEPT the exact
    /// -ENOSYS entry stamp, which entry_SYSCALL_64 parks in regs->ax
    /// until the post-dispatch store. Driven over the boundary
    /// vectors: the stamp is out, the band floor and an ordinary
    /// errno are in, non-errno ax values are out, and a second hit
    /// on the same slot stays uncounted. The residual bound is named
    /// in the arm comment, the census tail print, and the committed
    /// re-run log (first-ret still shows the u64::MAX empty marker
    /// while the parked frame does carry the raw ax=..ffda stamp).
    #[test]
    fn corr_rev1_errno_band_exclusion_rederived() {
        let leg = read_anchor(LEG_RS);
        let sample = fn_region(&leg, "fn w18_frame_sample(", "fn w18_slots_live(");
        for needle in [
            "ax >= 0xFFFF_FFFF_FFFF_F001",
            "ax != 0xFFFF_FFFF_FFFF_FFDA",
            "entry_SYSCALL_64",
            "unobservable",
        ] {
            assert!(sample.contains(needle), "errno-band arm lost {needle}");
        }

        // The arm, modeled: band membership minus the entry stamp,
        // counted once per slot.
        const BAND_FLOOR: u64 = 0xFFFF_FFFF_FFFF_F001;
        const ENOSYS_STAMP: u64 = 0xFFFF_FFFF_FFFF_FFDA;
        fn staged_error(ax: u64, counted: bool) -> bool {
            ax >= BAND_FLOOR && ax != ENOSYS_STAMP && !counted
        }
        // -38 in-flight stamp (the exact bytes entry_SYSCALL_64
        // parks): excluded even though it sits inside the band.
        assert!(!staged_error(ENOSYS_STAMP, false));
        // -4095 (the band floor itself): a real staged errno.
        assert!(staged_error(0xFFFF_FFFF_FFFF_F001, false));
        // -22 (-EINVAL): a real staged errno.
        assert!(staged_error(0xFFFF_FFFF_FFFF_FFEA, false));
        // -4096 and below are outside Linux's errno band.
        assert!(!staged_error(0xFFFF_FFFF_FFFF_F000, false));
        // Successful returns never reach the arm.
        assert!(!staged_error(0, false));
        assert!(!staged_error(42, false));
        // The once-per-frame latch still holds.
        assert!(!staged_error(0xFFFF_FFFF_FFFF_FFEA, true));
        assert!(!staged_error(ENOSYS_STAMP, true));

        // The residual bound propagates: census tail print + the
        // impl doc's corrective addendum name what the method
        // cannot see.
        assert!(
            leg.contains(
                "w18 err bound: band excl -ENOSYS entry stamp; \
                          real -ENOSYS completion unobservable live"
            ),
            "census tail lost the err-bound line"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("unobservable"),
            "impl doc lost the unobservable bound"
        );
        assert!(doc.contains(MARK), "impl doc corrections unmarked");

        // The fresh carrier log proves the corrected sensor end to
        // end: the parked frame does print the raw -ENOSYS ax stamp
        // (it is data), yet first-ret still shows the empty marker
        // (it did not count as a staged error), and the tail names
        // the bound.
        let log = read_anchor(CORR_LOG);
        let frame = log
            .lines()
            .find(|l| l.contains("w18 frame "))
            .expect("a w18 frame line");
        assert!(
            frame.contains("ax=0xffffffffffffffda"),
            "log lost the raw entry-stamp ax on the parked frame"
        );
        assert!(
            log.contains("w18 first-ret nr=18446744073709551615"),
            "first-ret lost the empty marker (entry stamp stamped it)"
        );
        assert!(
            log.contains("w18 err bound:"),
            "log lost the err-bound line"
        );
    }

    // === F-W18SC-REV-2 (n): the admit bound reaches the table top ===

    /// The gate re-derived against the guest's own bound:
    /// do_syscall_64's `cmp $0x1c6` admits indices 0..=453, so
    /// `nr > 453` is the verified reject and nrs 450..=453 -- which
    /// the pre-corr `nr >= 450` silently dropped -- are now sampled.
    /// Driven over the boundary: 449/450/453 admit, 454 (the ni arm)
    /// rejects. The pre-corr gate survives only as a quoted absorbed
    /// comment keeping the frozen verbatim needles green.
    #[test]
    fn corr_rev2_admit_bound_rederived() {
        let leg = read_anchor(LEG_RS);
        let sample = fn_region(&leg, "fn w18_frame_sample(", "fn w18_slots_live(");
        assert!(
            sample.contains("nr > 453 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000"),
            "admit gate not raised to the table top"
        );
        assert!(
            sample.contains("0x1c6"),
            "gate comment lost the do_syscall_64 bound it cites"
        );

        // The bound, re-derived: 0x1c6 == 454 is the table's
        // one-past-top; a user-range frame admits iff nr <= 453.
        const TABLE_ONE_PAST_TOP: u64 = 0x1c6;
        assert_eq!(TABLE_ONE_PAST_TOP, 454);
        fn admitted(nr: u64) -> bool {
            !(nr > 453)
        }
        assert!(admitted(449), "nr=449 must stay admitted");
        assert!(admitted(450), "nr=450 was silently unsampled pre-corr");
        assert!(admitted(453), "nr=453 is the guest's real table top");
        assert!(!admitted(454), "nr=454 lands the ni arm");
        assert!(!admitted(u64::MAX), "huge orig_ax still rejects");

        // The frozen verbatim needle `nr >= 450 ...` survives exactly
        // once, inside the absorbed comment -- never as code.
        assert_eq!(
            leg.matches("nr >= 450").count(),
            1,
            "pre-corr gate must survive only as the quoted comment"
        );
        assert!(
            sample.contains(
                "// `if nr >= 450 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000 {`"
            ),
            "absorbed pre-corr gate line lost"
        );

        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("<=453") || doc.contains("<= 453"),
            "impl doc lost the corrected admit bound"
        );
    }

    // === F-W18SC-REV-3 (n): the walk cap is flagged ===

    /// The trunc flag re-derived by driving the walk's own end
    /// states over a modeled task chain: `trunc=0` iff the loop saw
    /// init_task's sentinel before anything else ended it -- a
    /// 24-task chain whose 24th link reads sentinel discharges fully
    /// (trunc=0), while a chain longer than the cap, a dead link,
    /// and a dead node all flag trunc=1. tasks=24 trunc=0 and a
    /// capped 24-print now read differently; the committed re-run
    /// log carries the flag live.
    #[test]
    fn corr_rev3_trunc_flag_rederived() {
        let leg = read_anchor(LEG_RS);
        let walk = fn_region(&leg, "fn w18_frame_walk(", "fn w15_lin(");
        for needle in [
            "for _ in 0..24u8",
            "let trunc = u64::from(node != sentinel);",
            " trunc=",
        ] {
            assert!(walk.contains(needle), "walk lost {needle}");
        }

        // The walk's tail, modeled: a chain of task nodes ending at
        // `sentinel` (next link None = dead read; a low address =
        // dead link). Returns (tasks, trunc) exactly as the leg
        // computes them.
        const SENTINEL: u64 = 0xffff_ffff_8240_b160; // INIT_TASK+TASKS
        const CANON_FLOOR: u64 = 0xffff_8000_0000_0000;
        fn model_walk(chain: &[u64], dead_read_at: Option<usize>) -> (u64, u64) {
            let mut node = *chain.first().unwrap_or(&SENTINEL);
            let mut tasks = 0u64;
            let mut idx = 0usize;
            for _ in 0..24u8 {
                if node == SENTINEL || node < CANON_FLOOR {
                    break;
                }
                tasks += 1;
                if dead_read_at == Some(idx) {
                    break; // `next` unreadable: node stays put
                }
                node = chain.get(idx + 1).copied().unwrap_or(SENTINEL);
                idx += 1;
            }
            (tasks, u64::from(node != SENTINEL))
        }
        let canon = |i: u64| 0xffff_8880_0000_1000 + i * 0x100;
        // A short chain discharges at the sentinel.
        assert_eq!(
            model_walk(&[canon(0), canon(1), canon(2), SENTINEL], None),
            (3, 0),
            "discharged chain must read trunc=0"
        );
        // Exactly-24 tasks whose last link reads sentinel: the cap
        // is hit at the check, node IS sentinel -- fully enumerated.
        let exact: Vec<u64> = (0..24).map(canon).chain([SENTINEL]).collect();
        assert_eq!(
            model_walk(&exact, None),
            (24, 0),
            "a chain of exactly 24 fully discharges (trunc=0)"
        );
        // A 25+ chain: the cap ends the walk mid-list.
        let over: Vec<u64> = (0..30).map(canon).chain([SENTINEL]).collect();
        assert_eq!(
            model_walk(&over, None),
            (24, 1),
            "a capped walk flags trunc=1 -- tasks=24 no longer ambiguous"
        );
        // A dead (low) link and a dead node read both flag.
        assert_eq!(model_walk(&[canon(0), 0x40], None), (1, 1));
        assert_eq!(model_walk(&[canon(0), canon(1)], Some(1)), (2, 1));

        // The committed re-run log carries the flag live: this
        // guest's chain exceeded the cap, so tasks=24 trunc=1.
        let log = read_anchor(CORR_LOG);
        assert!(
            log.contains("w18 walk done: tasks=24 user_frames=1 trunc=1"),
            "re-run log lost the trunc flag"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w18sc_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes exactly the three
    /// findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w18sc_rev1_entry_stamp_is_not_a_staged_error",
            "defect_n_w18sc_rev2_admit_bound_below_table_top",
            "defect_n_w18sc_rev3_walk_cap_indistinguishable",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=3 {
            assert!(
                doc.contains(&format!("F-W18SC-REV-{n}")),
                "finding F-W18SC-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + committed re-run log all present; US-ASCII
    /// on this file, the corr doc, the corrected impl doc, and the
    /// review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w18-syscall-census |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w18-syscall-census |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w18_syscall_census;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w18_syscall_census;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w18_syscall_census\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w18-syscall-census |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        assert!(anchor_path(CORR_LOG).exists(), "carrier re-run log absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=3 {
            assert!(
                corr.contains(&format!("F-W18SC-REV-{n}")),
                "corr doc missing F-W18SC-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(IMPL_DOC).is_ascii(), "impl doc US-ASCII");
    }
}
