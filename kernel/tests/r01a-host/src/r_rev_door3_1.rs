//! Lane `rev/door-3-1` (r_rev_door3_1): independent hostile REVIEW of
//! the merged `corr/door-3` corrective (`b184dc3f`..`2bb2033a`,
//! merge `ac044e69` on `hoplite/parion-f1e092d0`). Review lane — zero
//! production bytes; the pins bind the verified-sound mechanisms AND
//! the open latent at current truth, so a corrective that hoists the
//! refusal into `record` flips its pin.
//! Report `docs/audits/REV-DOOR3-1.md`; commit `rev-door-3-1: ×N`.
//!
//! Verdict SOUND — 0c/0M/0m/1L/2n:
//!   * F-DOOR2-3 CLOSED — verified: `decode_name` gates BOTH mint
//!     arms (RUN + RUNV share `spawn_named`); the pull emits the
//!     validated field bytes verbatim (`.elf` strip inert on minted
//!     names, `.` fails charset first); the NEXT arm emits only a
//!     staged word or bare DONE to a bound holder, so the sentinel
//!     set {`0x77`, `0x78`, lapse band} is complete; pid (<20) and
//!     `state | code<<32` (state ∈ 1..=4, code ≤ u32::MAX) row words
//!     can never be bare sentinels or lapse words.
//!   * L-D3R-1 (latent): `proc_table::record` carries no sentinel
//!     check — the pack-seed replay (`pm_delegation::record_proc`)
//!     and the BUDGET pull's raw slot words are unguarded producers;
//!     sentinel-free today by enumeration, pinned below.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-door-3-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/REV-DOOR3-1.md";
    const URT: &str = "userland_rt/src/lib.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const PT: &str = "pm/src/proc_table.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const LOADER: &str = "init/src/loader.rs";
    const DELEG: &str = "init/src/pm_delegation.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// V1 — the mint gate covers every minted-name path to the pull:
    /// `decode_name` is called exactly inside `op_run` and `op_runv`
    /// (the def plus two call sites, census-pinned centrally), and
    /// both commit legs funnel through `spawn_named` → the single
    /// `proc_table::record` call in the door.
    #[test]
    fn mint_gate_covers_both_arms() {
        let door = read_anchor(DOOR);
        assert_eq!(
            door.matches("decode_name(").count().to_string(),
            crate::current_value("census:spawn_door_decode_name_refs"),
            "decode_name call census drifted — a new mint path bypasses the gate"
        );
        for arm in ["fn op_run(", "fn op_runv("] {
            let a = door.find(arm).expect("mint arm gone");
            let end = door[a..].find("\nfn ").map(|i| a + i).unwrap();
            assert!(
                door[a..end].contains("decode_name("),
                "{arm} lost its decode_name gate"
            );
        }
        // The runtime mint has exactly one proc-row writer in the door.
        assert_eq!(
            door.matches("proc_table::record(").count(),
            1,
            "a second proc-row producer appeared in the door — gate coverage re-audit"
        );
    }

    /// V2 — the NEXT arm's reply alphabet to a bound holder is exactly
    /// {staged word, bare DONE}: the arm contains no ERR reply, so no
    /// typed `ERR|code<<32` can ever ride the pull wire mid-stream and
    /// the {DONE, ERR, lapse-band} sentinel set is complete.
    #[test]
    fn next_arm_reply_alphabet_closed() {
        let door = read_anchor(DOOR);
        let arm = door.find("sc::SPAWN_OP_NEXT => {").expect("NEXT arm gone");
        let end = door[arm..].find("_ =>").expect("NEXT arm unterminated") + arm;
        let body = &door[arm..end];
        assert!(
            body.contains("sc::spawn_reply(sc::SPAWN_OP_DONE, 0)"),
            "NEXT lost the bare-DONE terminator"
        );
        assert!(
            !body.contains("SPAWN_OP_ERR"),
            "NEXT arm gained a typed-ERR reply — the pull alphabet reopened"
        );
    }

    /// V2+V3 — the classifier and the reachable-collision model: bare
    /// `0x77`/`0x78` are still Sentinels, class-band words are Data,
    /// the lapse band lapses; and a minted name can collide ONLY as a
    /// bare word at `len ≡ 1 (mod 8)` ending `w`/`x` — the mint gate's
    /// refused class exactly.
    #[test]
    fn exact_word_reachability_model() {
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains("elseifw==spawn_contract::SPAWN_OP_DONE||w==spawn_contract::SPAWN_OP_ERR{PullWord::Sentinel}"),
            "spawn_pull_word exact-word shape moved — re-audit"
        );
        // Model the wire: pack a name into its 4 field words.
        let pack = |name: &str| -> [u64; 4] {
            let mut words = [0u64; 4];
            for (i, &b) in name.as_bytes().iter().enumerate() {
                words[i / 8] |= (b as u64) << (8 * (i % 8));
            }
            words
        };
        let sentinel = |w: u64| w == 0x77 || w == 0x78 || w >= u64::MAX - 19;
        // Every seed name — the un-gated producers' set (L-D3R-1) —
        // verified sentinel-free BY ENUMERATION at merged truth.
        for name in [
            "registry",
            "llm",
            "vision",
            "vfs",
            "vmm_smoke",
            "tcg_driver",
            "virtio_blk_driver",
            "e1000_claim_stub",
            "assistant",
            "vfs_server",
            "console",
            "tmpfs",
            "shell",
            "bootcheck",
            "pm",
        ] {
            assert!(
                pack(name).iter().all(|&w| !sentinel(w)),
                "{name}: seed name packs a sentinel word — L-D3R-1 is live"
            );
        }
        // Every shipped user-program member likewise.
        for name in [
            "hello",
            "pmprobe",
            "fetch",
            "filereader",
            "fsbind",
            "fsprobe",
            "bulkread",
            "bye",
            "ask",
            "bench",
        ] {
            assert!(
                pack(name).iter().all(|&w| !sentinel(w)),
                "{name}: shipped program name collides with the mint refusal"
            );
        }
        // The collision class itself: len ≡ 1 (mod 8) ending w/x.
        for (name, hits) in [
            ("w", true),
            ("abcdefghw", true),
            ("abcdefghijklmnopx", true),
            ("aw", false),
            ("wx", false),
        ] {
            assert_eq!(
                pack(name).iter().any(|&w| sentinel(w)),
                hits,
                "{name}: sentinel-shape boundary drifted"
            );
        }
    }

    /// V4 — the refusal is the typed `malformed` on BOTH mint arms
    /// (wire-shape class, the d3_wire_name_ok precedent).
    #[test]
    fn refusal_class_is_malformed() {
        let door = flat(&read_anchor(DOOR));
        assert_eq!(
            door.matches("None=>returnsc::spawn_reply(sc::SPAWN_OP_ERR,sc::SPAWN_ERR_MALFORMED)")
                .count(),
            2,
            "a decode_name refusal leg changed class or an arm lost it"
        );
        assert!(
            read_anchor("shared/src/spawn_contract.rs").contains("SPAWN_ERR_MALFORMED"),
            "malformed code gone"
        );
    }

    /// V5 — `spawn_wait`'s request-level tail decode stays class-band
    /// (the pull rule does not govern it) and every pm pull consumer
    /// drains through `pull_bounded` with `spawn_pull_word`.
    #[test]
    fn consumers_bounded_and_typed() {
        let urt = read_anchor(URT);
        assert!(
            urt.contains("let (tc, tcode) = spawn_contract::spawn_reply_split(tail);"),
            "spawn_wait tail decode moved"
        );
        assert!(
            urt.contains("pub const SPAWN_WAIT_POLLS: u32 = 256;"),
            "spawn_wait poll bound moved — stall surface re-check"
        );
        let tc = read_anchor("userland_rt/src/toolcall.rs");
        assert_eq!(
            tc.matches("spawn_pull_word,").count(),
            4,
            "a pm pull consumer drifted off spawn_pull_word (import + 3 drains)"
        );
        let sh = read_anchor("shell/src/main.rs");
        assert_eq!(
            sh.matches("spawn_pull_word,").count(),
            4,
            "a shell pm pull drifted off spawn_pull_word (import + 3 drains)"
        );
    }

    /// V6+L-D3R-1 — the BUDGET pull's words are constant-bounded
    /// non-sentinels: totals {4, ≤4, 32, 29, 3760, 3888} and band rows
    /// {index<4, used≤1, slots ⊂ [3760,3888)} — sentinel-free by
    /// construction today, unguarded like the seeds.
    #[test]
    fn budget_pull_words_bounded() {
        let pool = read_anchor(POOL);
        for needle in [
            "pub const SPAWN_POOL_BASE: u64 = 3760;",
            "pub const MAX_SPAWNED_PROGRAMS: usize = 4;",
            "pub const PROGRAM_BAND_STRIDE: u64 = 32;",
            "pub const SPAWNED_STAGE_SLOTS: u64 = 29;",
        ] {
            assert!(pool.contains(needle), "spawn_pool bound moved: {needle}");
        }
        assert!(
            pool.contains("SPAWN_POOL_BASE + MAX_SPAWNED_PROGRAMS as u64 * PROGRAM_BAND_STRIDE"),
            "pool limit formula moved — re-check 3888 bound"
        );
        // Model: every word arm_budget can stage is < 0x77 or inside
        // [3760, 3888] — never a bare sentinel, never a lapse word.
        let sentinel = |w: u64| w == 0x77 || w == 0x78 || w >= u64::MAX - 19;
        for w in [0u64, 1, 4, 29, 32, 3760, 3761, 3763, 3888] {
            assert!(!sentinel(w), "budget word {w} is sentinel-shaped");
        }
        let door = read_anchor(DOOR);
        assert!(door.contains("fn arm_budget("), "BUDGET pull arm gone");
    }

    /// L-D3R-1 at current truth — `proc_table::record` carries the
    /// sentinel check at the funnel (corr/door-3-l1): the seed-replay
    /// producer (`pack::mount` ← `pm_delegation::record_proc`) can no
    /// longer mint a pull-sentinel-shaped row, and an unrecordable
    /// seed halts the mount.
    /// Re-aim (door-3-l1): this pin re-derived at the gated shape —
    /// it now fails if the funnel guard or the loud seed halt is
    /// dropped.
    #[test]
    fn latent_record_path_ungated() {
        let pt = read_anchor(PT);
        assert!(
            pt.contains("SPAWN_OP_DONE")
                && pt.contains("SPAWN_OP_ERR")
                && pt.contains("is_lapse_word")
                && pt.contains("fn name_field_pull_safe"),
            "Re-aim (door-3-l1): proc_table::record lost the funnel \
             sentinel check — L-D3R-1 reopened"
        );
        let pack_body = read_anchor("pm/src/pack.rs");
        assert!(
            pack_body.contains("proc_table::record(name, band_base, false) == 0") // Re-aim (pm-internals-r1-corr): F-PMINT-2 provenance arg
                && pack_body.contains("unrecordable"),
            "Re-aim (door-3-l1): unrecordable seed rows must halt, not \
             record silently"
        );
        let pack = read_anchor("pm/src/pack.rs");
        assert_eq!(
            pack.matches("proc_table::record(").count(),
            1,
            "seed replay producers drifted"
        );
        let deleg = read_anchor(DELEG);
        assert!(
            deleg.contains("pub(crate) fn record_proc("),
            "init-side seed recorder moved"
        );
        // The seed-name sources remain the declared constants.
        let loader = read_anchor(LOADER);
        for name in ["\"registry\"", "\"llm\"", "\"vision\"", "\"vfs\""] {
            assert!(loader.contains(name), "agent name {name} moved");
        }
    }

    /// V8 — the audit's defect pin was re-aimed to the FIXED shape:
    /// it asserts the exact-word classifier present AND the band
    /// match absent — it fails on the pre-fix tree.
    #[test]
    fn audit_pin_reaimed_to_fixed_shape() {
        let ad = read_anchor("kernel/tests/r01a-host/src/r_audit_door2.rs");
        assert!(
            ad.contains("Re-aim (door-3): F-DOOR2-3 closed"),
            "r_audit_door2 defect pin not re-aimed"
        );
        assert!(
            ad.contains("class-band sentinel match back — F-DOOR2-3 regressed"),
            "re-aimed pin lost the regression direction"
        );
        // The disjunct-admission census (17) counts assert bodies
        // carrying `Re-aim (` + `||` + `.contains(` — this file adds
        // none by construction; assert the shape holds locally.
        let me = read_anchor("kernel/tests/r01a-host/src/r_rev_door3_1.rs");
        let mut rest = me.as_str();
        let mut disjuncts = 0usize;
        while let Some(i) = rest.find("assert") {
            rest = &rest[i + 6..];
            if !(rest.starts_with("!(") || rest.starts_with("_eq!(")) {
                continue;
            }
            let end = rest.find(");").unwrap_or(rest.len());
            let body = &rest[..end];
            if body.contains("Re-aim (") && body.contains("||") && body.contains(".contains(") {
                disjuncts += 1;
            }
            rest = &rest[end.min(rest.len())..];
        }
        assert_eq!(disjuncts, 0, "r_rev_door3_1 grew a census disjunct");
    }

    /// Report pins: the review doc carries the verdict and findings.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "SOUND",
            "L-D3R-1",
            "N-D3R-1",
            "N-D3R-2",
            "exact-word",
            "decode_name",
            "mint gate",
            "F-DOOR2-3",
        ] {
            assert!(r.contains(needle), "REV-DOOR3-1.md missing {needle}");
        }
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
        // Re-aim (merge shell-envp): END decl admits a successor
        // through the MODS hatch (r_shell_envp now holds END).
        assert!(
            last_mod.trim() == "pub mod r_rev_door3_1;" || crate::successor_admits(last_mod.trim()),
            "r_rev_door3_1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_rev_door3_1\"", "\"| rev-door-3-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-door-3-1 |") || crate::successor_admits(last),
            "rev-door-3-1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
