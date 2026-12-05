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
        decide_reserved_window, derive_framebuffer_window, gated_overlap, publish, Candidate,
        CarveDecision, GatePolicy, NothingReason, PublishedWindow, PublishedWindows,
        ReservedWindow, GATE_REFUSAL, FRAMEBUFFER_DEVICE_ID, FRAMEBUFFER_PAGE_SIZE,
        MAX_PUBLISHED_WINDOWS, RESERVED_PAGE_DEVICE_ID,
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

    /// REGRESSION (host, including Windows). Integrated boot: the authored
    /// reserved page is ineligible, the carve re-anchors to the first
    /// eligible region (`0x800_0000`), publishes it with
    /// `RequireOwnership`, and an unowned 4 KiB IoMem retype must be
    /// fail-closed via `gated_overlap` — the predicate
    /// `retype_into_slot` consults before minting.
    #[test]
    fn sec02_reanchored_carve_fail_closed_unowned_iomem_retype() {
        const RETYPE_SIZE: u64 = 0x1000;
        let declared_ineligible = ReservedWindow {
            base: 0x9f000,
            len: RETYPE_SIZE,
        };
        // Boot-shaped map: `0x9f000` is not an eligible carve; `0x800_0000` is.
        let candidates = [
            cand(0x100_0000, 0x70_0000, true),  // usable RAM
            cand(0x9f000, RETYPE_SIZE, true),     // authored page, blocked/ineligible
            cand(0x800_0000, 0x8000, false),      // first eligible (TCG armed window)
            cand(0x8000_0000, 0x40_0000, true),   // framebuffer band, blocked
        ];

        let with_declaration = decide_reserved_window(
            Some(declared_ineligible),
            candidates.iter().copied(),
            RETYPE_SIZE,
        );
        assert_eq!(
            with_declaration,
            CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible),
            "ineligible declaration must not carve a substitute page"
        );

        // Mirror `cap/space.rs`: re-decide without the declaration.
        let reanchored = decide_reserved_window(None, candidates.iter().copied(), RETYPE_SIZE);
        let carved = reanchored
            .window()
            .expect("re-anchor must install the eligible reserved/MMIO window");
        assert_eq!(carved.base, 0x800_0000);

        let mut published = empty_set();
        assert!(publish(
            &mut published,
            PublishedWindow {
                window: carved,
                device_id: RESERVED_PAGE_DEVICE_ID,
                policy: GatePolicy::RequireOwnership,
            },
        ));

        let gate = gated_overlap(&published, carved.base, RETYPE_SIZE);
        assert!(
            gate.is_some(),
            "SEC-02 FAIL-OPEN: an unowned IoMem retype over the published carve \
             would not be gated (predicate returned None)"
        );
        assert_eq!(gate.unwrap().device_id, RESERVED_PAGE_DEVICE_ID);
        assert!(
            GATE_REFUSAL.contains("F-L7-SEC02-1"),
            "refusal signature must stay image-versioned for serial proof"
        );
    }

    /// Source pin: `kernel/src/cap/space.rs` must retain the slot-20
    /// re-anchor — a second `decide_reserved_window(None, …)` only inside
    /// the `DeclaredBaseNotEligible` arm. Deleting that branch would not
    /// be caught by the behavioural predicate test above.
    #[test]
    fn sec02_source_pin_reanchor_redide_only_in_declared_base_not_eligible_arm() {
        use std::path::PathBuf;

        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/cap/space.rs");
        let src = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!("read {}: {e}", path.display());
        });

        const GUARD: &str = "CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible)";
        const REANCHOR_LOG: &str = "re-anchoring the carve to the eligible page";
        const PUBLISH_ARM: &str = "if let Some(window) = decision.window()";
        const FIRST_DECIDE: &str = "let mut decision = reserved_window::decide_reserved_window(";
        const REDECIDE: &str = "\n                decision = reserved_window::decide_reserved_window(";

        let first = src
            .find(FIRST_DECIDE)
            .expect("slot-20 carve must call decide_reserved_window on declared_window");
        let guard = src
            .find(GUARD)
            .expect("slot-20 carve must compare against DeclaredBaseNotEligible");
        assert!(
            guard > first,
            "DeclaredBaseNotEligible guard must follow the initial decide"
        );
        assert!(
            src[first..guard].contains("declared_window,"),
            "initial decide must pass declared_window"
        );

        let guard_tail = &src[guard..];
        let publish_rel = guard_tail
            .find(PUBLISH_ARM)
            .expect("publish arm must follow the re-anchor if-block");
        let reanchor_if_block = &guard_tail[..publish_rel];

        assert!(
            reanchor_if_block.contains(REANCHOR_LOG),
            "re-anchor arm must log the SEC-02 wiring repair"
        );
        let redide_rel = reanchor_if_block
            .find(REDECIDE)
            .expect("re-decide must live inside the DeclaredBaseNotEligible arm");
        assert!(
            reanchor_if_block[redide_rel..].contains("None,"),
            "re-decide must call decide_reserved_window with None"
        );

        assert_eq!(
            src.matches("reserved_window::decide_reserved_window(").count(),
            2,
            "cap/space.rs must have exactly one initial decide and one re-decide"
        );
        assert_eq!(
            src.matches(REDECIDE).count(),
            1,
            "re-decide assignment must not move outside the DeclaredBaseNotEligible arm"
        );
    }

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

    // ---- SEC02-NARROW-1: the framebuffer derivation ------------------
    //
    // Three derivations used to name the framebuffer: the slot-21 carve
    // (raw `fb.address` + `checked_ilog2`), the inventory hint
    // (`main.rs`, aligned base + `next_power_of_two`), and the `Display`
    // record (`platform/wiring.rs`), which bound the hint's length as
    // `_len` and discarded it for a hardcoded `0x1000`. So the record
    // described 4 KiB of a ~4 MiB buffer. These tests pin the one
    // derivation all three now consume.

    /// 1024x768 @ 4 bytes/px = 3 MiB: the record must declare 2 MiB
    /// (floor), not the discarded `0x1000`.
    #[test]
    fn the_display_record_length_is_derived_from_the_framebuffer() {
        let d = derive_framebuffer_window(0xFD00_0000, 0x30_0000).expect("framebuffer");
        assert_eq!(d.window.base, 0xFD00_0000);
        assert_eq!(d.window.len, 0x20_0000, "floor of the 3 MiB buffer");
        assert_eq!(d.size_bits, 21);
        assert_ne!(
            d.window.len, 0x1000,
            "0x1000 is the hardcoded length `wiring.rs` substituted for the derived one"
        );
    }

    /// Firmware GOP bases are not guaranteed page-aligned; the window is
    /// the aligned span covering the buffer, so both the carve and the
    /// record name the same base.
    ///
    /// Note the span semantics: the buffer `0xFD00_0800..0xFD00_1800`
    /// touches **two** pages, so the covering span is 8 KiB and the floor
    /// inside it is 8 KiB. This test originally expected 4 KiB -- the
    /// derivation was right and the expectation was wrong. The window may
    /// therefore cover the partial pages at each end of the buffer; it can
    /// never escape the aligned span (`the_framebuffer_window_never_
    /// exceeds_the_buffer`), and page granularity makes covering the
    /// partial first/last page unavoidable.
    #[test]
    fn the_framebuffer_base_is_aligned_down() {
        let d = derive_framebuffer_window(0xFD00_0800, 0x1000).expect("framebuffer");
        assert_eq!(d.window.base, 0xFD00_0000, "base aligned down");
        assert_eq!(d.window.len, 0x2000, "both touched pages are covered");
        assert_eq!(d.size_bits, 13);
        // A buffer that fits inside one page keeps a one-page window.
        let one = derive_framebuffer_window(0xFD00_0800, 0x400).expect("framebuffer");
        assert_eq!(one.window.len, 0x1000);
        assert_eq!(one.size_bits, 12);
    }

    /// F-CNODE-1-4: the window must never cover more than the real
    /// framebuffer (ceil would claim up to 2x past the device), and it
    /// must stay inside the aligned span.
    #[test]
    fn the_framebuffer_window_never_exceeds_the_buffer() {
        for (base, size) in [
            (0xFD00_0000u64, 0x1000u64),
            (0xFD00_0000, 0x30_0000),
            (0xFD00_0000, 0x3F_C000),
            (0xFD00_0000, 0x40_0000),
            (0xFD00_0000, 0x7F_FFFF),
            (0xFD00_0800, 0x2A_3000),
        ] {
            let d = derive_framebuffer_window(base, size).expect("framebuffer");
            let aligned_end = (base + size + FRAMEBUFFER_PAGE_SIZE - 1) & !(FRAMEBUFFER_PAGE_SIZE - 1);
            assert_eq!(d.window.len.count_ones(), 1, "power-of-two object");
            assert!(d.window.len >= FRAMEBUFFER_PAGE_SIZE, "at least one page");
            assert_eq!(d.window.base % FRAMEBUFFER_PAGE_SIZE, 0, "page-aligned base");
            assert!(
                d.window.base + d.window.len <= aligned_end,
                "window {:#x}+{:#x} escapes the aligned span ending {:#x}",
                d.window.base,
                d.window.len,
                aligned_end
            );
            assert_eq!(d.window.len, 1u64 << d.size_bits, "size_bits matches len");
        }
    }

    /// Nothing expressible => carve and declare nothing, rather than
    /// rounding up into a neighbouring device.
    #[test]
    fn an_inexpressible_framebuffer_derives_nothing() {
        assert_eq!(derive_framebuffer_window(0xFD00_0000, 0), None, "zero-sized");
        assert_eq!(derive_framebuffer_window(u64::MAX, 0x2000), None, "overflow");
    }

    /// The explicit narrowing invariant: for BOTH carves, what the carve
    /// publishes is what the record declares.
    #[test]
    fn published_window_equals_declared_window_for_both_carves() {
        // Carve 1 -- slot 20. The carve decides through the predicate and
        // publishes that window; the record is authored from the same
        // `hints.reserved_page`, so the two are the same value by
        // construction, and the gate reads it.
        let declared_reserved = ReservedWindow { base: 0x80_0000, len: 0x1000 };
        let decision = decide_reserved_window(
            Some(declared_reserved),
            [Candidate { base: 0x80_0000, len: 0x10_0000, blocked: false }].into_iter(),
            0x1000,
        );
        assert_eq!(decision, CarveDecision::Carve(declared_reserved));
        let published_reserved = PublishedWindow {
            window: decision.window().expect("carved"),
            device_id: 2,
            policy: GatePolicy::RequireOwnership,
        };
        assert_eq!(published_reserved.window, declared_reserved, "slot 20: published == declared");

        // Carve 2 -- slot 21. One derivation feeds the hint (`main.rs`
        // takes `(base, len)` from it), the carve's untyped shape, and
        // the length the Display record must declare.
        let d = derive_framebuffer_window(0xFD00_0000, 0x30_0000).expect("framebuffer");
        let hint_tuple = (d.window.base, d.window.len);
        let published_fb = PublishedWindow {
            window: d.window,
            device_id: FRAMEBUFFER_DEVICE_ID,
            policy: GatePolicy::Exempt("console display path retypes this window"),
        };
        assert_eq!((published_fb.window.base, published_fb.window.len), hint_tuple);
        assert_eq!(
            published_fb.window.len, d.window.len,
            "slot 21: the record must declare exactly the published length"
        );
        assert_ne!(published_fb.window.len, 0x1000, "the discarded `_len`, not the buffer");
    }
}
