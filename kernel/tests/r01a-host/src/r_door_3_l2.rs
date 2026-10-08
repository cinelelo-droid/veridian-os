//! Lane `corr/door-3-l2` (r_door_3_l2): closes L-D3L1-1 — the latent
//! filed by the merged `rev/door-3-l1-1` review
//! (`docs/audits/REV-DOOR3-L1-1.md`). The latent: the `const _: ()`
//! BUDGET-word proof in `spawn_pool.rs` re-derived `arm_budget`'s
//! staging literals as a second list, so a word added to the staged
//! stream in `spawn_door.rs` compiled green and escaped the sweep.
//!
//! Fix shape — ONE shared enumerator both sides consume:
//!   * `spawn_pool::budget_totals_words(live)` and
//!     `spawn_pool::budget_row_words(i, used)` are pub const fns
//!     returning the exact wire rows the pull publishes.
//!   * `Pull::arm_budget` stages its totals and per-band literals
//!     from those enumerators — no row literal lives in
//!     `spawn_door.rs` anymore.
//!   * The `const _: ()` proof sweeps the same enumerators at every
//!     reachable input (`live` ∈ 0..=MAX, band × used ∈ MAX × {0,1}),
//!     so a sentinel-shaped word added to either row shape fails the
//!     build, and any word added to a row is swept automatically.
//! Wire bytes are identical to the pre-fix staging literals — zero
//! contract/ABI drift; `spawn_contract`/`door_contract` untouched.
//! Ledger `| door-3-l2 |`; commit `door-3-l2: ×N`.
//! Report `docs/corr/DOOR3-L1-CORRECTIVE.md`.
// Re-aim (door-3-l2): this file reads expected_count for the touched
// LoC cells — central-table user (census 80 via r_audit_merge4).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::spawn_contract as sc;
    use crate::spawn_pool::{
        budget_row_words, budget_totals_words, program_band, MAX_SPAWNED_PROGRAMS,
        PROGRAM_BAND_STRIDE, SPAWNED_STAGE_SLOTS, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT,
    };
    use crate::syscall_abi::is_lapse_word;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-3-l2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/corr/DOOR3-L1-CORRECTIVE.md";
    const REVIEW: &str = "docs/audits/REV-DOOR3-L1-1.md";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs";

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let a = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[a + sig.len()..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
        ]
        .iter()
        .filter_map(|p| rest.find(p))
        .min()
        .map(|i| a + sig.len() + i)
        .unwrap_or(src.len());
        &src[a..end]
    }

    /// The fix shape: both rows are single shared const-fn
    /// enumerators exported by spawn_pool — `arm_budget` consumes
    /// them (no row literals left in spawn_door.rs) and the
    /// `const _: ()` proof sweeps the same fns, so the staged set IS
    /// the swept set.
    #[test]
    fn shared_enumerator_both_sides() {
        let pool = read_anchor(POOL);
        for needle in [
            "pub const fn budget_totals_words(live: u64) -> [u64; 6]",
            "pub const fn budget_row_words(i: u64, used: bool) -> [u64; 6]",
        ] {
            assert!(pool.contains(needle), "spawn_pool missing {needle}");
        }
        let proof = pool.find("const _: () = {").expect("const proof gone");
        let proof_body = &pool[proof..];
        for needle in ["budget_totals_words(l)", "budget_row_words(i, u == 1)"] {
            assert!(
                proof_body.contains(needle),
                "const proof dropped the {needle} sweep — parallel enumeration regressed"
            );
        }
        let door = read_anchor(DOOR);
        let arm = fn_body(&door, "fn arm_budget(");
        for needle in [
            "spawn_pool::budget_totals_words(pool.live() as u64)",
            "spawn_pool::budget_row_words(i as u64, pool.is_used(i))",
        ] {
            assert!(
                arm.contains(needle),
                "arm_budget no longer stages from {needle}"
            );
        }
        // Exactly two staging sites (totals loop + band loop) — a
        // hand-written literal row reappearing beside the enumerators
        // would mint a third.
        assert_eq!(
            arm.matches("self.words[self.len] = ").count(),
            2,
            "arm_budget gained a staging site outside the enumerators"
        );
        // The un-staged band fields stay un-staged.
        for absent in ["anchor_base", "band_tid", ".tids"] {
            assert!(
                !arm.contains(absent),
                "arm_budget stages {absent} — outside the swept set"
            );
        }
    }

    /// The enumerators reproduce the pre-fix staged literals
    /// byte-for-byte at every reachable input — the wire shape did
    /// not move — and every word is pull-sentinel-free under the same
    /// ruling the const block and the funnel guard apply.
    #[test]
    fn enumerator_output_matches_staged_wire() {
        let sentinel = |w: u64| w == sc::SPAWN_OP_DONE || w == sc::SPAWN_OP_ERR || is_lapse_word(w);
        for l in 0..=MAX_SPAWNED_PROGRAMS as u64 {
            assert_eq!(
                budget_totals_words(l),
                [
                    MAX_SPAWNED_PROGRAMS as u64,
                    l,
                    PROGRAM_BAND_STRIDE,
                    SPAWNED_STAGE_SLOTS,
                    SPAWN_POOL_BASE,
                    SPAWN_POOL_LIMIT,
                ],
                "totals enumerator drifted from the wire literals"
            );
            for w in budget_totals_words(l) {
                assert!(!sentinel(w), "totals word {w} sentinel-shaped at live {l}");
            }
        }
        for i in 0..MAX_SPAWNED_PROGRAMS as u64 {
            let b = program_band(i);
            for used in [false, true] {
                let row = budget_row_words(i, used);
                assert_eq!(
                    row,
                    [
                        i,
                        used as u64,
                        b.cnode_slot,
                        b.tcb_slot,
                        b.stage_span.base,
                        b.stage_span.limit,
                    ],
                    "row enumerator drifted from the wire literals"
                );
                for w in row {
                    assert!(!sentinel(w), "band {i} word {w} sentinel-shaped");
                }
            }
        }
    }

    /// The wire contract did not change: the BUDGET pull still
    /// publishes a 6-word totals row then MAX_SPAWNED_PROGRAMS 6-word
    /// band rows, in the documented order — the doc comment on
    /// `arm_budget` still names that layout.
    #[test]
    fn wire_layout_unchanged() {
        let door = read_anchor(DOOR);
        let arm = fn_body(&door, "fn arm_budget(");
        assert!(
            arm.contains("self.cursor = 0") && arm.contains("self.armed = true"),
            "arm_budget lost its arm/reset sequence"
        );
        // Row arities are fixed by the enumerator return types.
        assert_eq!(budget_totals_words(0).len(), 6);
        assert_eq!(budget_row_words(0, false).len(), 6);
        // Total staged words: 6 + 4*6 = 30 — the pull's declared
        // budget shape.
        assert_eq!(6 + MAX_SPAWNED_PROGRAMS * 6, 30);
    }

    /// L-D3L1-1 close-out: the review lane's defect pin is re-derived
    /// to post-fix truth (asserts the shared-enumerator shape instead
    /// of failing), the staged↔swept equivalence pin sweeps the
    /// enumerators directly, and the shifted LoC censuses ride the
    /// central table.
    #[test]
    fn reaims_assert_post_fix_truth() {
        let rev = read_anchor(REV_PIN);
        for needle in [
            "Re-aim (door-3-l2)",
            "spawn_pool::budget_totals_words(",
            "spawn_pool::budget_row_words(",
            "budget_totals_words(l)",
            "budget_row_words(i, used)",
        ] {
            assert!(
                rev.contains(needle),
                "rev-door-3-l1-1 pin not re-derived: {needle}"
            );
        }
        assert!(
            !rev.contains("FAILS on the current tree"),
            "defect pin still marked failing at post-fix truth"
        );
        // Shifted censuses ride the central table at live truth.
        assert_eq!(
            read_anchor(POOL).lines().count(),
            crate::expected_count(POOL),
            "spawn_pool.rs LoC cell stale"
        );
        assert_eq!(
            read_anchor(DOOR).lines().count(),
            crate::expected_count(DOOR),
            "spawn_door.rs LoC cell stale"
        );
        // Re-aim (pm-internals-r1-corr): pool -2 (F-PMINT-9 dead
        // constants), door +19 (F-PMINT-2 gate + F-PMINT-8 rollback).
        assert_eq!(
            crate::expected_count(POOL),
            400 /* Re-aim (w13-guest-oom): +3 pool census comments */
        ); // Re-aim (corr-probe-death-siblings): -1 — retired-probe doc rewrites
        assert_eq!(crate::expected_count(DOOR), 1_307); // Re-aim (ipc-fase5): +1 — r15 instant derivation leg // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired
    }

    /// Report pins: the corrective doc carries the finding id, the
    /// fix shape, and the verification result.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "L-D3L1-1",
            "budget_row_words",
            "budget_totals_words",
            "parallel enumeration",
            "CLOSED",
            "arm_budget",
        ] {
            assert!(
                r.contains(needle),
                "DOOR3-L1-CORRECTIVE.md missing {needle}"
            );
        }
        let _ = read_anchor(REVIEW);
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door_3_l2;" || crate::successor_admits(last_mod.trim()),
            "r_door_3_l2 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_door_3_l2\"", "\"| door-3-l2 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door-3-l2 |") || crate::successor_admits(last),
            "door-3-l2 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
