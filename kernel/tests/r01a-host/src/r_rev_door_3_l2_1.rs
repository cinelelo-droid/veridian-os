//! Lane `rev/door-3-l2-1` (r_rev_door_3_l2_1): hostile review of the
//! merged `corr/door-3-l2` corrective (squash `9ce062d9`, merge
//! `41b76056`) which closed rev/door-3-l1-1's latent L-D3L1-1.
//! Verdict SOUND — 0c/0M/0m/0L/2n (`docs/audits/REV-DOOR3-L2-1.md`):
//!   * `arm_budget` stages every BUDGET word from spawn_pool's shared
//!     pub const-fn enumerators `budget_totals_words`/`budget_row_words`
//!     — zero row literals remain in spawn_door.rs;
//!   * the `const _: ()` proof sweeps the same fns over exactly the
//!     production input domain (`live` ∈ 0..=MAX — `live`'s only
//!     writers are acquire/release under `used[]` — band × used ∈
//!     MAX × {0,1});
//!   * enumerator output is byte-identical to the pre-fix literals at
//!     every reachable input — zero wire/ABI drift;
//!   * the pub boundary is intra-crate (private `mod spawn_pool` /
//!     `mod spawn_door` in pm/src/main.rs) — clean;
//!   * both claimed fail-to-build probes re-executed live: sentinel
//!     inside `budget_row_words` → E0080, 7th element → E0308;
//!   * defect pin re-derived to post-fix truth, non-vacuous; LoC
//!     cells recount live to 400/1319.
//!   * n-D3L2R-1 (n): the two-site census pins the literal
//!     `self.words[self.len] = ` idiom only — a differently-shaped
//!     stage in the same body escapes census and sweep alike;
//!   * n-D3L2R-2 (n, pre-existing): `arm_budget`'s write is
//!     unguarded (no `len < PULL_WORDS_CAP` like `arm_rows`) — a
//!     MAX bump past 19 panics loudly, never drifts silently.
//! Ledger `| door-3-l2-rev |`; commit `rev-door-3-l2-1: ×N`.
// Re-aim (rev-door-3-l2-1): this file reads expected_count for the
// LoC cells — central-table user (census 82 via r_audit_merge4).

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
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-door-3-l2-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/REV-DOOR3-L2-1.md";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const MAIN: &str = "pm/src/main.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_door_3_l2.rs";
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

    /// V1 — the enumerators are the sole source of every staged word:
    /// arm_budget's body writes the stream through exactly two
    /// `self.words[self.len] = ` sites, both enumerator-fed, and no
    /// row literal survives beside them; `SPAWN_OP_BUDGET` arms one
    /// producer and the budget_*_words fns have exactly two
    /// production consumers (arm_budget + the const block).
    #[test]
    fn enumerators_sole_staging_source() {
        let door = read_anchor(DOOR);
        let arm = fn_body(&door, "fn arm_budget(");
        assert_eq!(
            arm.matches("self.words[self.len] = ").count(),
            2,
            "arm_budget staging-site census drifted"
        );
        for needle in [
            "spawn_pool::budget_totals_words(pool.live() as u64)",
            "spawn_pool::budget_row_words(i as u64, pool.is_used(i))",
        ] {
            assert!(arm.contains(needle), "arm_budget lost {needle}");
        }
        // No row literal remains: the pre-fix literal names are gone
        // from arm's body except inside the enumerator calls above.
        for absent in [
            "let totals = [",
            "let row = [",
            "let b = spawn_pool::program_band",
            "SPAWN_POOL_BASE,",
            "b.cnode_slot",
        ] {
            assert!(
                !arm.contains(absent),
                "row literal survives in arm_budget: {absent}"
            );
        }
        // Single BUDGET producer — one arm site.
        assert_eq!(
            door.matches("pull.arm_budget(&pool)").count(),
            1,
            "a second BUDGET arming site appeared"
        );
        // Enumerators referenced exactly by decls + sweep calls in
        // pool and by the two staging calls in door — any extra
        // reference is a new producer or second sweep to re-audit.
        let pool = read_anchor(POOL);
        let consumers = pool.matches("budget_totals_words(").count()
            + pool.matches("budget_row_words(").count()
            + door.matches("budget_totals_words(").count()
            + door.matches("budget_row_words(").count();
        // pool: `pub const fn` decls (2) + sweep calls (2); door:
        // staging calls (2).
        assert_eq!(consumers, 6, "budget_*_words reference census drifted");
    }

    /// V2 — the const proof's sweep domain equals the production
    /// input domain exactly: `live` is a private field whose only
    /// writers are acquire (bounded above by the `used` array's MAX
    /// slots) and release (bounded below by `used[index]`), so
    /// `live ∈ 0..=MAX`; the band index loops `0..MAX` on both sides;
    /// `used` is bool — the sweep's `u ∈ {0,1}` is total.
    #[test]
    fn sweep_domain_equals_production_domain() {
        let pool = read_anchor(POOL);
        let proof_at = pool.find("const _: () = {").expect("const proof gone");
        let proof = &pool[proof_at..];
        for needle in [
            "while l <= MAX_SPAWNED_PROGRAMS as u64",
            "budget_totals_words(l)",
            "while i < MAX_SPAWNED_PROGRAMS as u64",
            "budget_row_words(i, u == 1)",
            "u < 2",
        ] {
            assert!(
                proof.contains(needle),
                "sweep bound/input missing: {needle}"
            );
        }
        // `live` writer census: constructor zero + acquire inc +
        // release dec — a fourth writer (or an unbounded one) breaks
        // the 0..=MAX domain proof the sweep relies on.
        assert_eq!(
            pool.matches("self.live += ").count(),
            1,
            "live grew a writer"
        );
        assert_eq!(
            pool.matches("self.live -= ").count(),
            1,
            "live grew a writer"
        );
        assert_eq!(
            pool.matches("self.live = ").count(),
            0,
            "live direct-assign"
        );
        assert_eq!(
            pool.matches("live: 0").count(),
            1,
            "SpawnPool::new no longer zeroes live"
        );
        let acquire = fn_body(&pool, "pub fn acquire(");
        assert!(
            acquire.contains("for i in 0..MAX_SPAWNED_PROGRAMS"),
            "acquire's free-band bound changed — live's MAX ceiling unproven"
        );
        // Production passes the same three input classes.
        let door = read_anchor(DOOR);
        let arm = fn_body(&door, "fn arm_budget(");
        assert!(
            arm.contains("for i in 0..spawn_pool::MAX_SPAWNED_PROGRAMS"),
            "arm_budget's band loop bound diverged from the sweep's"
        );
    }

    /// V3 — wire bytes are byte-identical to the pre-fix literals at
    /// every reachable input, and every staged word is pull-safe
    /// under the same ruling the const block applies. Executes the
    /// production const fns (host crate #[path]-includes
    /// pm/src/spawn_pool.rs), not a replica.
    #[test]
    fn wire_bytes_identical_and_pull_safe() {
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
                "totals enumerator diverged from pre-fix wire literals"
            );
            assert!(
                budget_totals_words(l).iter().all(|&w| !sentinel(w)),
                "totals word sentinel-shaped at live {l}"
            );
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
                    "band enumerator diverged from pre-fix wire literals"
                );
                assert!(
                    row.iter().all(|&w| !sentinel(w)),
                    "band {i} word sentinel-shaped (used {used})"
                );
            }
        }
        // Wire shape downstream of the stage is untouched: the ACK
        // still names (1 + MAX) rows and NEXT streams pull.words.
        let door = read_anchor(DOOR);
        assert!(
            door.contains("(1 + spawn_pool::MAX_SPAWNED_PROGRAMS) as u64"),
            "BUDGET ACK row-count reply changed"
        );
    }

    /// V4 — the module boundary is intra-crate: spawn_pool and
    /// spawn_door are private `mod`s in pm/src/main.rs, so the pub
    /// const fns cross no crate line; and the claim-evidence is
    /// structural — the sweep fns are `const` (compile-time evaluable
    /// by the proof) and `pub` (reachable from spawn_door).
    #[test]
    fn boundary_and_proof_shape() {
        let main = read_anchor(MAIN);
        for needle in ["mod spawn_door;", "mod spawn_pool;"] {
            assert!(main.contains(needle), "pm main missing {needle}");
        }
        for needle in ["pub mod spawn_door", "pub mod spawn_pool"] {
            assert!(
                !main.contains(needle),
                "spawn mod widened to pub — boundary no longer intra-crate-only"
            );
        }
        let pool = read_anchor(POOL);
        for needle in [
            "pub const fn budget_totals_words(live: u64) -> [u64; 6]",
            "pub const fn budget_row_words(i: u64, used: bool) -> [u64; 6]",
        ] {
            assert!(pool.contains(needle), "enumerator shape drifted: {needle}");
        }
    }

    /// Nits — pinned as current truth: the drift-detection surface is
    /// the `self.words[self.len] = ` idiom inside arm_budget's body
    /// only (n-D3L2R-1), and arm_budget's write is unguarded while
    /// arm_rows carries the PULL_WORDS_CAP guard (n-D3L2R-2,
    /// pre-existing — today's 30 ≤ cap is asserted).
    #[test]
    fn nits_pinned_at_current_truth() {
        let door = read_anchor(DOOR);
        let arm = fn_body(&door, "fn arm_budget(");
        assert!(
            !arm.contains("self.len < "),
            "arm_budget gained a bounds guard — re-derive n-D3L2R-2"
        );
        let rows = fn_body(&door, "fn arm_rows(");
        assert!(
            rows.contains("self.len < PULL_WORDS_CAP"),
            "arm_rows lost its PULL_WORDS_CAP guard"
        );
        // Today's staged total stays under the pull cap.
        assert!(6 + MAX_SPAWNED_PROGRAMS * 6 <= 20 * 6);
    }

    /// V7 — the corr lane's re-aims assert post-fix truth: the defect
    /// pin binds both sides to the enumerators non-vacuously, the
    /// LoC cells recount live through the central table, and the
    /// door-3-l2 pin file's re-aim marker is present.
    #[test]
    fn reaims_assert_post_fix_truth() {
        let rev = read_anchor(REV_PIN);
        for needle in [
            "Re-aim (door-3-l2)",
            "spawn_pool::budget_totals_words(",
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
        assert_eq!(
            read_anchor(POOL).lines().count(),
            crate::expected_count(POOL)
        );
        assert_eq!(
            read_anchor(DOOR).lines().count(),
            crate::expected_count(DOOR)
        );
        // Re-aim (pm-internals-r1-corr): pool -2 (F-PMINT-9 dead
        // constants), door +19 (F-PMINT-2 gate + F-PMINT-8 rollback).
        assert_eq!(
            crate::expected_count(POOL),
            400 /* Re-aim (w13-guest-oom): +3 pool census comments */
        ); // Re-aim (corr-probe-death-siblings): -1 — retired-probe doc rewrites
        assert_eq!(crate::expected_count(DOOR), 1_307); // Re-aim (ipc-fase5): +1 — r15 instant derivation leg // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired
        let corr = read_anchor(CORR_PIN);
        assert!(
            corr.contains("Re-aim (door-3-l2)"),
            "r_door_3_l2 missing its Re-aim marker"
        );
    }

    /// Report + lane bookkeeping: audit doc carries the verdict and
    /// finding ids; own mod at lib.rs END; MODS/ROWS members; ledger
    /// row at END; sidecar with gate tails.
    #[test]
    fn report_and_bookkeeping() {
        let r = read_anchor(REPORT);
        for needle in [
            "REV-DOOR3-L2-1",
            "SOUND",
            "L-D3L1-1",
            "n-D3L2R-1",
            "n-D3L2R-2",
            "budget_row_words",
            "door-3-l2-rev",
        ] {
            assert!(r.contains(needle), "REV-DOOR3-L2-1.md missing {needle}");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_door_3_l2_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_door_3_l2_1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_rev_door_3_l2_1\"", "\"| door-3-l2-rev |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door-3-l2-rev |") || crate::successor_admits(last),
            "door-3-l2-rev must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
