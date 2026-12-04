//! # SEC-02 — the reserved-window predicate, driven directly
//!
//! This is the test that can catch SEC-02 at the host level. The
//! behavioural gate tests in `r01a-host` cannot: they install a record
//! that already covers the retype window, so they never exercise the
//! *coverage* question — which page is declared versus which page is
//! carved.
//!
//! `platform::reserved_window::decide_reserved_window` is the single
//! definition both the slot-20 carve and the §1.3 retype ownership gate
//! consume. It is a pure function of plain data, so every divergence
//! case is reachable here.
//!
//! ## The defect these tests pin
//!
//! Pre-fix, the declaration and the carve were derived independently:
//! the `Generic(0x20)` record from `hints.reserved_page` ("first
//! non-Usable memory-map region") and the slot-20 untyped from the first
//! *eligible* `Reserved`/`MMIO` region. On the integrated baseline they
//! named different pages — the record described a page nobody retypes,
//! and the retypeable page (`0x800000`) was declared by nobody — so the
//! ownership gate matched no record and an unowned caller minted an
//! IoMem cap over real MMIO.
//!
//! `pre_fix_decision` below is that old logic, written out. The
//! `pre_fix_logic_*` tests assert it diverges from the predicate on
//! exactly that input, so the regression is demonstrated, not asserted
//! in prose.

#[cfg(test)]
#[path = "../../../src/platform/reserved_window.rs"]
mod reserved_window;

#[cfg(test)]
mod tests {
    use super::reserved_window::{
        decide_reserved_window, gated_overlap, publish, Candidate, CarveDecision, GatePolicy,
        NothingReason, PublishedWindow, PublishedWindows, ReservedWindow, MAX_PUBLISHED_WINDOWS,
    };

    fn entry(base: u64, device_id: u64, policy: GatePolicy) -> PublishedWindow {
        PublishedWindow {
            window: ReservedWindow { base, len: 0x1000 },
            device_id,
            policy,
        }
    }

    fn empty_set() -> PublishedWindows {
        [None; MAX_PUBLISHED_WINDOWS]
    }

    fn cand(base: u64, len: u64, blocked: bool) -> Candidate {
        Candidate { base, len, blocked }
    }

    fn window(base: u64, len: u64) -> Option<ReservedWindow> {
        Some(ReservedWindow { base, len })
    }

    /// The pre-SEC-02 rule, verbatim: take the first eligible region and
    /// ignore any declaration entirely.
    fn pre_fix_decision(
        candidates: &[Candidate],
        object_size: u64,
    ) -> Option<ReservedWindow> {
        candidates
            .iter()
            .find(|c| !c.blocked && c.len >= object_size)
            .map(|c| ReservedWindow {
                base: c.base,
                len: c.len,
            })
    }

    // ── the divergence that caused SEC-02 ──────────────────────────

    /// THE REGRESSION. The declared page and the first eligible page
    /// differ: nothing may be carved. Carving the eligible page would
    /// expose a window no declaration names — and the ownership gate
    /// keys off the declaration, so it would not cover it.
    #[test]
    fn divergent_declared_base_carves_nothing() {
        let declared = ReservedWindow {
            base: 0xFEC0_0000,
            len: 0x1000,
        };
        let candidates = [
            cand(0x8000_0000, 0x1_0000, true), // framebuffer, blocked
            cand(0x800_0000, 0x1000, false),   // first eligible — the old carve
            cand(0xFEC0_0000, 0x1000, true),   // the declared page, not eligible
        ];
        let decision = decide_reserved_window(Some(declared), candidates.iter().copied(), 0x1000);

        assert_eq!(
            decision,
            CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible),
            "a declaration the eligibility scan rejects must carve nothing"
        );
        assert_eq!(decision.window(), None);
    }

    /// Executable proof that the old rule produced the vulnerable shape
    /// on those same inputs: it returns the eligible page `0x800_0000`,
    /// which is *not* the declared page, so the gate's record never
    /// covered what Ring 3 could retype.
    #[test]
    fn pre_fix_logic_diverges_from_the_single_definition() {
        let declared = ReservedWindow {
            base: 0xFEC0_0000,
            len: 0x1000,
        };
        let candidates = [
            cand(0x800_0000, 0x1000, false),
            cand(0xFEC0_0000, 0x1000, true),
        ];

        let post = decide_reserved_window(Some(declared), candidates.iter().copied(), 0x1000);
        let pre = pre_fix_decision(&candidates, 0x1000);

        assert_eq!(pre, window(0x800_0000, 0x1000), "old rule carved the eligible page");
        assert_eq!(post, CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible));
        assert_ne!(
            pre, post.window(),
            "the divergence is exactly what the single definition removes"
        );
    }

    /// The agreement case: the declaration names the eligible page, so
    /// it is carved — and because the record is anchored on that same
    /// page, the gate covers it ("carved and gated").
    #[test]
    fn agreeing_declared_base_carves_and_is_gated() {
        let declared = ReservedWindow {
            base: 0x800_0000,
            len: 0x1000,
        };
        let candidates = [cand(0x800_0000, 0x1000, false)];
        let decision = decide_reserved_window(Some(declared), candidates.iter().copied(), 0x1000);

        assert_eq!(decision, CarveDecision::Carve(declared));
        let carved = decision.window().expect("carved");

        // The gate's test: does the record's window cover the window a
        // 4 KiB retype out of the carved page would name?
        assert!(
            carved.overlaps(carved.base, 0x1000),
            "the declared window must cover the retypeable page"
        );
        // And the divergent declaration did not cover it.
        let stale = ReservedWindow {
            base: 0xFEC0_0000,
            len: 0x1000,
        };
        assert!(
            !stale.overlaps(carved.base, 0x1000),
            "the mis-anchored record never covered the carved page — the SEC-02 hole"
        );
    }

    // ── the predicate's other arms ─────────────────────────────────

    /// No inventory profile: the first eligible region wins, unchanged
    /// from the baseline default build.
    #[test]
    fn no_declaration_carves_the_first_eligible_region() {
        let candidates = [
            cand(0x1000, 0x1000, true),
            cand(0x2000, 0x1000, true),
            cand(0x800_0000, 0x1000, false),
            cand(0x900_0000, 0x1000, false),
        ];
        assert_eq!(
            decide_reserved_window(None, candidates.iter().copied(), 0x1000),
            CarveDecision::Carve(ReservedWindow {
                base: 0x800_0000,
                len: 0x1000
            }),
            "first eligible, not merely first"
        );
    }

    #[test]
    fn no_eligible_region_carves_nothing() {
        let candidates = [cand(0x1000, 0x1000, true), cand(0, 0, false)];
        assert_eq!(
            decide_reserved_window(None, candidates.iter().copied(), 0x1000),
            CarveDecision::Nothing(NothingReason::NoEligibleRegion)
        );
        assert_eq!(
            decide_reserved_window(None, core::iter::empty(), 0x1000),
            CarveDecision::Nothing(NothingReason::NoEligibleRegion)
        );
    }

    #[test]
    fn a_region_smaller_than_the_object_is_never_carved() {
        let candidates = [cand(0x800_0000, 0x800, false), cand(0x900_0000, 0x1000, false)];
        assert_eq!(
            decide_reserved_window(None, candidates.iter().copied(), 0x1000),
            CarveDecision::Carve(ReservedWindow {
                base: 0x900_0000,
                len: 0x1000
            })
        );
        // A declared base whose region is too small is also refused.
        assert_eq!(
            decide_reserved_window(
                Some(ReservedWindow {
                    base: 0x800_0000,
                    len: 0x1000
                }),
                candidates.iter().copied(),
                0x1000
            ),
            CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible)
        );
    }

    #[test]
    fn a_blocked_declared_base_carves_nothing_even_when_it_is_first() {
        // Kernel-owned MMIO / framebuffer / bootloader-reserved pages are
        // blocked; a declaration on one of them must not override that.
        let candidates = [cand(0xFEC0_0000, 0x1000, true)];
        assert_eq!(
            decide_reserved_window(
                Some(ReservedWindow {
                    base: 0xFEC0_0000,
                    len: 0x1000
                }),
                candidates.iter().copied(),
                0x1000
            ),
            CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible)
        );
    }

    #[test]
    fn a_declared_base_further_down_the_map_is_still_honoured() {
        let candidates = [
            cand(0x800_0000, 0x1000, false),
            cand(0x8200_0000, 0x4000, false),
        ];
        let declared = ReservedWindow {
            base: 0x8200_0000,
            len: 0x1000,
        };
        assert_eq!(
            decide_reserved_window(Some(declared), candidates.iter().copied(), 0x1000),
            CarveDecision::Carve(declared),
            "the declared page wins even when an earlier region is eligible"
        );
    }

    #[test]
    fn window_overlap_matches_the_gate_semantics() {
        let w = ReservedWindow {
            base: 0x800_0000,
            len: 0x1000,
        };
        assert!(w.overlaps(0x800_0000, 0x1000), "exact page");
        assert!(w.overlaps(0x8000_0000 - 0x8000_0000 + 0x800_0400, 0x100), "inside");
        assert!(!w.overlaps(0x800_1000, 0x1000), "immediately after");
        assert!(!w.overlaps(0x7FF_F000, 0x1000), "immediately before");
        assert!(w.overlaps(0x7FF_FC00, 0x1000), "straddling the start");
        assert!(w.overlaps(0x800_0C00, 0x1000), "straddling the end");
        assert!(!w.overlaps(0x800_0000, 0), "zero-length names nothing");
        let empty = ReservedWindow { base: 0, len: 0 };
        assert!(!empty.overlaps(0, 0x1000), "no declared window covers nothing");
    }

    // ── the published set: dedupe, policy, capacity ────────────────

    /// REGRESSION GUARD. Every cspace root creation re-runs the same
    /// carves (init then each spawned domain), so the set sees the same
    /// window many times. Without idempotent publication the 4 slots fill
    /// after four roots and the next `publish` returns false -- which the
    /// carve treats as a failure, i.e. cspace creation starts failing for
    /// later domains. Caught in review before it shipped; pinned here.
    #[test]
    fn republishing_the_same_window_is_idempotent() {
        let mut set = empty_set();
        let e = entry(0x800_0000, 2, GatePolicy::RequireOwnership);
        for _ in 0..64 {
            assert!(publish(&mut set, e), "repeat publication must not fail");
        }
        assert_eq!(set.iter().flatten().count(), 1, "collapsed to one entry");
        assert!(gated_overlap(&set, 0x800_0000, 0x1000).is_some());
    }

    /// A carve that is deliberately ungated must stay ungated: the display
    /// window is retyped page-by-page by the console server, so gating it
    /// would break the console.
    #[test]
    fn an_exempt_window_is_never_gated() {
        let mut set = empty_set();
        assert!(publish(
            &mut set,
            entry(0x8000_0000, 1, GatePolicy::Exempt("console display path"))
        ));
        assert_eq!(gated_overlap(&set, 0x8000_0000, 0x1000), None);
        assert_eq!(gated_overlap(&set, 0x8000_0000, 0x40_0000), None);
    }

    /// Gated and exempt entries coexist; only the gated one answers.
    #[test]
    fn the_set_separates_gated_from_exempt_windows() {
        let mut set = empty_set();
        assert!(publish(&mut set, entry(0x800_0000, 2, GatePolicy::RequireOwnership)));
        assert!(publish(
            &mut set,
            entry(0x8000_0000, 1, GatePolicy::Exempt("console"))
        ));
        assert!(gated_overlap(&set, 0x800_0000, 0x1000).is_some(), "reserved page gated");
        assert_eq!(gated_overlap(&set, 0x8000_0000, 0x1000), None, "display exempt");
        assert_eq!(gated_overlap(&set, 0x900_0000, 0x1000), None, "undeclared stays legal");
    }

    /// Distinct windows are kept, and a genuinely full set refuses instead
    /// of silently dropping a window (a dropped window would be ungated).
    #[test]
    fn a_full_set_refuses_rather_than_dropping_a_window() {
        let mut set = empty_set();
        for i in 0..MAX_PUBLISHED_WINDOWS {
            assert!(publish(
                &mut set,
                entry(0x1000 * (i as u64 + 1), 2, GatePolicy::RequireOwnership)
            ));
        }
        assert!(
            !publish(&mut set, entry(0x900_0000, 2, GatePolicy::RequireOwnership)),
            "a full set must report failure, never drop the window"
        );
        // Every window that WAS accepted is gated -- none silently lost.
        for i in 0..MAX_PUBLISHED_WINDOWS {
            assert!(gated_overlap(&set, 0x1000 * (i as u64 + 1), 0x1000).is_some());
        }
    }
}
