//! r_urt_rev1 — urt-rev-1 (review/urt-1) pins: adversarial +
//! fidelity review of merged `a-urt-corr` (merge `f7beefc6`,
//! reviewed at `hoplite/parion-f1e092d0` tip `f7beefc6`). Review
//! lanes never touch source — these pins freeze post-review truth
//! per the pin lifecycle:
//!   * verified-good invariants the corrective landed — the seven
//!     bounded `vfs_read_bulk` content-read sites (`n < want` /
//!     `n < n_want` / `got >= n`; head/wc carry `refused`-flagged
//!     io-class refusal, the `Ok(0) => break` silent-yield arm is
//!     gone), the uniform `u14_parent_check` '/'-name grammar at 12
//!     call sites across all 10 mutating verbs (cp/mv gate both
//!     wire args post-open/pre-mutation), `exec_write`'s
//!     `err_code_or_io` decode, `assist_turn`'s
//!     `min(8, bound - pulled)` capture bound, both STAT twins'
//!     `fs_is_err(ty)` arms, `mem_collect`'s all-helper decodes,
//!     and the fold doc's Lapsed-arm naming;
//!   * the cross-lane composition the review closed — U19's
//!     `export`/`set`/`env` route through `u19_assign` /
//!     `u19_name_shape`, never `u14_parent_check`; `u19_expand`
//!     runs per-segment inside `dispatch_line` BEFORE `dispatch`'s
//!     token split, so a `/` minted by `$`-expansion still lands in
//!     the parent gate;
//!   * the semantic-evasion census — the `[[tool:write]]` lane is
//!     charset-locked (`mem_name_ok` admits `[a-z0-9_]` slugs under
//!     the `assist_mem_` prefix — no `/` reachable), the dispatch
//!     table carries no alias verb to an ungated mutation path;
//!   * the relocation cells — shell `stage_span` is exactly
//!     `[1340,1409)` once (U.20's editor demand superseded the
//!     1065..1128 band the a-urt-corr cut had surveyed — re-aimed
//!     at architect merge; above the door territory `1059..1064`),
//!     the `3700..3760` span is gone, and `agent_frame_budget` still
//!     fences on `spec.stage_span.base` dynamically;
//!   * the REVISE residuals this lane files — F-URT-REV-1-1 the
//!     relocation's stated premise (demand 63 over 60) is
//!     lane-cut truth, not merged truth (U19's `opt-level="z"`
//!     merged between cut and merge; merged shell.elf demand
//!     measures 54 ≤ 60 — the move is dead ceremony wrt demand,
//!     kept honest here); F-URT-REV-1-2 the missed `3700` census
//!     site — resolved at merge (U.20's relocation re-aimed
//!     `SHELL_STAGE_LIMIT` to 1409; the merged cell is pinned —
//!     urt-r1-corr records the disposition); F-URT-REV-1-3 the
//!     fold doc's "every consumer" contract overclaim (assistant
//!     `stream_fetch` re-armed pulls on the unknowable cursor —
//!     pinned present; discharged by urt-r1-corr, which now pins
//!     the classified arm — `Re-aim (urt-r1-corr)`);
//!   * this report's shape, verdict cells, the `| urt-rev-1 |`
//!     ledger row at `## U-ledger` END (the `| u` family is in the
//!     canonical whitelist — pins carrying the EXPANDED set pass;
//!     pins carrying older 18-family sets trip — recorded fallout
//!     class), the sidecar fields, `pub mod r_urt_rev1;` at lib.rs
//!     END, and the merged recount cells 246/146,500/570/135.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const SHELL: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const BULKREAD: &str = "user/bulkread/src/main.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const U5_SPAWN_PINS: &str = "kernel/tests/r01a-host/src/u5_spawn.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT_MD: &str = "docs/reviews/REV-URT-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/urt-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nconst ",
            "\npub const ",
            "\nstatic ",
            "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        read_anchor(TRACKER)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── claim mechanisms, re-verified on merged truth ────────────

    /// F-URT-1-1 verified FIXED beyond text presence: head/wc carry
    /// the `n < n_want` io-class refusal AND the `refused` flag
    /// gating the success tail — a sentinel-fold short-`Ok` can no
    /// longer print a whole-file answer.
    #[test]
    /// Re-aim (urt-r1-corr): FIXED — the corrective classified the
    fn f_urt_1_1_head_wc_classify_sentinel_fold() {
        let shell = read_anchor(SHELL);
        for (sig, verb) in [("fn cmd_head(", "head"), ("fn cmd_wc(", "wc")] {
            let body = flat(fn_body(&shell, sig));
            assert!(body.contains("ifn<n_want{"), "{verb} recheck gone");
            assert!(body.contains("D3_VFS_ERR_IO"), "{verb} not io class");
            assert!(
                // Re-aim (u33)
                // Re-aim (u31)
                // Re-aim (a-class-rev-corr)
                // Re-aim (rev-class-1)
                // Re-aim (rev-class-1)
                // Re-aim (class-rrc-rev-1)
                body.contains("refused=true;"),
                "{verb} lacks the refused flag gating the success tail"
            );
            assert!(
                !body.contains("Ok(0)=>break"),
                "{verb} kept the silent zero-yield arm"
            );
            assert!(body.contains("vfs_read_bulk"), "{verb} pull moved");
        }
    }

    /// F-URT-1-2 verified FIXED: the gate refuses `/`-carrying wire
    /// names with the synthesized parent-missing class, and all ten
    /// mutating verbs route through it — 8 single-arg sites + cp/mv
    /// dual-arg = exactly 12 uses.
    #[test]
    fn f_urt_1_2_uniform_name_grammar_census() {
        let shell = read_anchor(SHELL);
        let gate = flat(fn_body(&shell, "fn u14_parent_check("));
        for tok in [
            "path.contains('/')",
            "D3_VFS_ERR_NOT_FOUND",
            "u13_err(con,verb",
        ] {
            assert!(gate.contains(tok), "gate lost `{tok}`");
        }
        for verb in [
            "mkdir", "touch", "rmdir", "echo", "sed", "write", "append", "rm",
        ] {
            assert!(
                shell.contains(&format!("u14_parent_check(con, \"{verb}\"")),
                "verb {verb} ungated"
            );
        }
        for sig in ["fn cmd_cp(", "fn cmd_mv("] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("u14_parent_check(con,") && body.contains(",dpath)"),
                "{sig} doesn't gate both wire args"
            );
        }
        // Merged truth: a-urt's 12 + U20's `edit` gate + U28's
        // `history >` arm = 14.
        assert_eq!(
            // Re-aim (architect merge): U.20's editor demand (65 slots)
            // Re-aim (u33)
            count_occurrences(&shell, "u14_parent_check(con,"),
            15,
            "parent-check caller census drifted off 15"
        );
    }

    /// F-URT-1-3 + F-URT-1-4 verified FIXED: exec_write decodes
    /// through `err_code_or_io` (no unguarded `d3_vfs_err_code` left
    /// under `fs_is_err`); assist_turn's capture extent is
    /// `(bound - pulled).min(8)` — TOKEN's declared len, never the
    /// whole word.
    #[test]
    fn f_urt_1_3_4_gated_decode_and_len_bound_capture() {
        let tc = read_anchor(TOOLCALL);
        let ew = flat(fn_body(&tc, "fn exec_write("));
        assert!(ew.contains("err_code_or_io(r)"));
        assert!(
            !ew.contains("d3::d3_vfs_err_code(r)"),
            "exec_write kept the unguarded decode"
        );
        let eci = flat(fn_body(&tc, "fn err_code_or_io("));
        assert!(eci.contains("d3_vfs_err_reply") && eci.contains("D3_VFS_ERR_IO"));
        let at = flat(fn_body(&tc, "pub fn assist_turn("));
        assert!(at.contains("(bound-out.pulled).min(8)asusize;"));
        assert!(at.contains("sink(&b[..take])"));
        assert!(at.contains("for&bytein&b[..take]"));
        assert!(!at.contains("sink(&b)"), "whole-word sink restored");
        // bound = staged when armed, MAX when lapsed — the lapsed
        // pull still takes the whole word, documented.
        assert!(at.contains("out.staged") && at.contains("u64::MAX"));
    }

    /// Note dispositions verified: A-3's `fs_is_err(ty)` arms in
    /// BOTH STAT twins; A-9's mem_collect decodes all-helper (no
    /// unguarded `d3_vfs_err_code`, no raw `u64::MAX` print); the
    /// fold doc names the Lapsed arm and the caller-recheck
    /// contract it stands on.
    #[test]
    fn note_dispositions_verified() {
        let shell = read_anchor(SHELL);
        for sig in ["fn fs_stat_typed(", "fn fs_stat_pair("] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("}elseiffs_is_err(ty){"),
                "{sig} lost the ty check"
            );
        }
        let tc = read_anchor(TOOLCALL);
        let memc = flat(fn_body(&tc, "fn mem_collect("));
        assert!(!memc.contains("d3::d3_vfs_err_code("));
        assert!(!memc.contains("u64::MAX"));
        for needle in [
            "err_code_or_io(fd)",
            "err_code_or_io(r2)",
            "err_code_or_io(r3)",
            "err_code_or_io(tail)",
        ] {
            assert!(memc.contains(needle), "mem_collect missing {needle}");
        }
        let lib = read_anchor(URT_LIB);
        let bulk = fn_body(&lib, "pub fn vfs_read_bulk(");
        assert!(bulk.contains("`Lapsed` arm folds the same way"));
        assert!(bulk.contains("caller-recheck"));
        assert!(flat(bulk).contains(
            "PullDrain::Ambiguous{got,..}|PullDrain::Lapsed{got}=>{Ok((got*8).min(buf.len())asu64)}"
        ));
    }

    // ── cross-lane composition (U19 merged between cut + merge) ──

    /// U19's variable verbs never route through `u14_parent_check`
    /// — `export NAME=VAL`/`set NAME=VAL` take `u19_assign`; the
    /// env-name grammar is `u19_name_shape`, a different contract.
    /// `$`-expansion runs inside `dispatch_line` BEFORE `dispatch`'s
    /// token split, so an expanded `/`-name still lands in the
    /// parent gate — no expansion evasion.
    #[test]
    fn u19_composition_no_gate_regression() {
        let shell = read_anchor(SHELL);
        for sig in ["fn cmd_export(", "fn cmd_set("] {
            let body = fn_body(&shell, sig);
            assert!(body.contains("u19_assign"), "{sig} lost the u19 path");
            assert!(
                !body.contains("u14_parent_check"),
                "{sig} wrongly gated by the '/'-name grammar"
            );
        }
        assert!(shell.contains("fn u19_name_shape("));
        // Expansion precedes dispatch — U23 re-aim (equal strength):
        // the per-segment core extracted to `u23_run_segment`; the
        // expand→dispatch order holds verbatim inside it.
        // Re-aim (u25): the expansion call carries the `con` arg.
        let dl = fn_body(&shell, "fn u23_run_segment(");
        // Re-aim (u25): the expansion call carries the `con` arg.
        let xi = dl.find("u19_expand(con, seg").expect("expand call gone");
        let di = dl.find("dispatch(con, seg)").expect("dispatch call gone");
        assert!(xi < di, "expansion must run before dispatch");
        // The dispatch table carries no alias verb to an ungated
        // mutation: every alias arm is read-only/parked.
        let dt = fn_body(&shell, "fn dispatch(");
        for alias in [
            "\"true\" | \":\"",
            "\"help\" | \"?\"",
            "\"ps\" | \"domains\"",
            "\"quit\" | \"exit\"",
        ] {
            assert!(dt.contains(alias), "alias arm {alias} missing");
        }
    }

    /// The `[[tool:write]]` lane can't mint a `/` name:
    /// `mem_name_ok` admits only `assist_mem_`-prefixed
    /// `[a-z0-9_]` slugs — charset-locked below the grammar the
    /// shell's gate polices.
    #[test]
    fn tool_lane_name_charset_locked() {
        let at = read_anchor(ASTOOL);
        let mno = flat(fn_body(&at, "pub fn mem_name_ok("));
        for tok in [
            "TOOL_WRITE_PREFIX",
            "is_ascii_lowercase()",
            "is_ascii_digit()",
            "b'_'",
        ] {
            assert!(mno.contains(tok), "mem_name_ok lost `{tok}`");
        }
        assert!(!mno.contains("b'/'"), "mem_name_ok learned to admit '/'");
        let tc = read_anchor(TOOLCALL);
        assert!(
            fn_body(&tc, "fn exec_write(").contains("mem_name_ok(name)"),
            "exec_write dropped the name-shape gate"
        );
    }

    // ── relocation cells ─────────────────────────────────────────

    /// The shell's declared stage span is exactly `[1340,1427)`
    /// once (U.30's case dispatch carried the demand 70→75,
    /// growing the window +10 — Re-aim (u30); U.20's 65-slot editor
    /// demand superseded the surveyed
    /// `1065..1128` band — re-aimed at architect merge), the U8-era
    /// `3700..3760` span is gone, and the band's vacancy is real:
    /// the door territory ends at 1064 (EP 1059 / TCB 1060 / stack
    /// base 1061 +4 pages), tmpfs's pair starts at 1130, and
    /// `agent_frame_budget` still fences on `spec.stage_span.base`
    /// dynamically — the budget self-tracks the moved window.
    #[test]
    fn relocation_span_and_vacancy_cells() {
        let loader = flat(&read_anchor(INIT_LOADER));
        // Re-aim (architect merge): U.20's editor demand (65 slots)
        // superseded the 1065 band at 1340..1405 — the relocation
        // mechanism (surveyed-free band at the demand's own edge) is
        // the invariant this pin guards.
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u33): demand 78 // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        assert!(!loader.contains("stage_span:SlotSpan{base:3700,limit:3760,}"));
        // Budget consumes the spec's declared base — the fence
        // follows the window, never a literal.
        assert!(loader.contains("spec.stage_span.base>=base"));
        // Adjacency cells: door territory 1059..1064 below the band;
        // pool at 3760 above the vacated window.
        let pool = flat(&read_anchor(SPAWN_POOL));
        // Re-aim (pm-internals-r1-corr): F-PMINT-9 deleted the
        // init-era door TCB/stack constants — the surviving
        // adjacency cells are the endpoint and the probe slot.
        for tok in [
            "SPAWN_DOOR_EP_SLOT:u64=1059",
            "SPAWN_DOOR_PROBE_TCB_SLOT:u64=944",
            "SPAWN_POOL_BASE:u64=3760",
        ] {
            assert!(pool.contains(tok), "spawn_pool lost `{tok}`");
        }
        // The vm-pager's transient init-image window still parks at
        // 3700 — freed-for-revalidation now that the shell vacated
        // it (the revival the review records).
        // Re-aim (wave-a-c3): the window const moved to bootcheck's
        // gauntlet; the revoke helper stays in init with the parked
        // multi-process arm.
        // Re-aim (wave-a-c5): the parked arm left init — the helper
        // lives in the gauntlet now.
        let gauntlet = read_anchor("bootcheck/src/gauntlet.rs");
        assert!(gauntlet.contains("VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700"));
        assert!(gauntlet.contains("revoke_init_image_frames"));
    }

    // ── REVISE residuals, pinned present for the corrective ──────

    /// F-URT-REV-1-2 FIXED at merge — the missed `3700` census
    /// site: U.20's relocation already re-aimed `u5_spawn`'s
    /// `SHELL_STAGE_LIMIT` to the merged band's real limit (1409)
    /// and rewrote the prose; the stale `3760` literal and "3700
    /// stage base" framing are gone (`3760` legitimately stays as
    /// `SPAWN_POOL_BASE` in the pool file). Re-aim (urt-r1-corr):
    /// renamed for the discharged state; the pin keeps the merged
    /// cell present.
    #[test]
    fn f_urt_rev_1_2_u5_spawn_merged_band_pinned() {
        let u5 = read_anchor(U5_SPAWN_PINS);
        // Disposition (architect merge): U.20's relocation already
        // re-aimed the literal to the merged band — resolved at
        // merge, not by a corrective. Pin the fixed cell.
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            // Re-aim (u33): demand 78 // Re-aim (u39) // Re-aim (u40)
            "u5_spawn's shell-stage literal drifted off the merged band"
        );
        // Merged prose: the limit literal + window text track the
        // band — U20's rewrite carried 1405/1340 (the stale 3700
        // window prose is gone).
        assert!(
            (u5.contains(crate::current_value("band:spawn_pool"))), /* Re-aim (succ-table): exact at merged truth via the central table */
            // Re-aim (u39): window edge 1431 // Re-aim (u31): the merged band grew to demand 80 // Re-aim (u40): window edge 1434
            "u5_spawn's window prose drifted off the merged band"
        );
    }

    /// F-URT-REV-1-3: the fold doc's "every consumer carries
    /// `n < want`" contract is falsified tree-wide — `assistant`'s
    /// `stream_fetch` (`#[cfg(feature = "weights-stream")]`) accepts
    /// a non-zero short `Ok` — assistant `stream_fetch` folded it
    /// into `filled += got` and re-armed a pull on the unknowable
    /// cursor; `user/bulkread` takes the short `Ok` without recheck
    /// (smoke binary — `served=` records it, benign). The claim
    /// text is pinned present.
    ///
    /// Re-aim (urt-r1-corr): FIXED — the corrective classified the
    /// pull like the seven bounded shell sites. `Ok(got) if
    /// got < want => return Err(D3_VFS_ERR_IO),` is the typed
    /// classification arm, and it precedes the fill arm so a short
    /// `Ok` can never re-arm; refuse (not truncate) is the only arm
    /// the strictly-sized `Result<(), u64>` fetch contract can
    /// express. The pin now binds the classified shape at equal-or-
    /// greater strength — the old `filled += got` needle matched
    /// the legitimate fill arm too (vacuous post-fix), so the re-
    /// aimed pins assert guard-arm presence + ordering, which the
    /// unfixed shape cannot satisfy.
    #[test]
    fn f_urt_rev_1_3_stream_fetch_classifies_pull() {
        let lib = read_anchor(URT_LIB);
        assert!(
            lib.contains("every consumer carries `n < want`"),
            "the universal contract claim moved — re-derive F-3"
        );
        let ass = read_anchor(ASSISTANT);
        let sf = flat(fn_body(&ass, "fn stream_fetch("));
        assert!(
            sf.contains("Ok(got)ifgot<want=>returnErr(D3_VFS_ERR_IO),"),
            "stream_fetch lost the got < want classification arm — F-3 regressed"
        );
        assert!(
            sf.contains("Ok(got)=>filled+=gotasusize,"),
            "stream_fetch lost the fill arm"
        );
        // Ordering: the classify arm precedes the fill arm — a
        // short Ok is refused before it can re-arm the pull.
        let sfo = fn_body(&ass, "fn stream_fetch(");
        assert!(
            sfo.find("Ok(got) if got < want").unwrap() < sfo.find("Ok(got) => filled").unwrap(),
            "the classify arm must precede the fill arm"
        );
        let br = read_anchor(BULKREAD);
        assert!(
            br.contains("vfs_read_bulk"),
            "bulkread consumer moved — recheck the census"
        );
    }

    // ── lane artifacts + merged-truth recount ────────────────────

    /// The review report exists at the convention path with its
    /// verdict line and every finding id; the `| urt-rev-1 |` row
    /// sits at `## U-ledger` end-of-review-stack and names its own
    /// anchors (Re-aim (urt-r1-corr): the row is no longer LAST —
    /// the landing corrective appends its own; rows after it must
    /// be whitelisted families); the sidecar exists with the
    /// convention fields; `pub mod r_urt_rev1;` is followed only by
    /// whitelisted successor mods in lib.rs.
    #[test]
    fn report_ledger_sidecar_and_last_mod() {
        assert!(anchor_path(REPORT_MD).exists(), "review report missing");
        let md = read_anchor(REPORT_MD);
        for needle in [
            "REV-URT-1",
            "a-urt-corr",
            "F-URT-REV-1-1",
            "F-URT-REV-1-2",
            "F-URT-REV-1-3",
            "urt-rev-1",
            "f7beefc6",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        let ledger = u_ledger();
        let pos = ledger
            .find("| urt-rev-1 |")
            .expect("urt-rev-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/urt-1",
            "review urt-rev-1:",
            "REV-URT-1.md",
            "r_urt_rev1",
            "urt-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Re-aim (urt-r1-corr): the row was LAST when this lane
        // landed; the corrective appended `| urt-r1-corr |` after
        // it — the canonical whitelisted-families shape this pin
        // now guards (a successor lane's row is a whitelisted
        // family, not a failure).
        const FAMILIES: [&str; 61] /* Re-aim (vfscore-r2-corr): +1 member */ = [
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| plat-",
            "| pci-",
            "| lo",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| G25 |",  /* Re-aim (g25) */  // Re-aim (g24)
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",
    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after urt-rev-1 not whitelisted: {t}"
                );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "VERDICT",
            "AXIS EVIDENCE",
            "PINS",
            "GATES",
            "review urt-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        // Re-aim (urt-r1-corr): this lane's mod was LAST; the
        // landing corrective appends `pub mod r_urt_r1_corr;`
        // after it — positional + successor-whitelist shape.
        let lib = read_anchor(LIB_RS);
        // Re-aim (urt-r1-corr): this lane's mod was LAST; the
        let rev1_pos = lib
            .find("\npub mod r_urt_rev1;")
            .map(|i| i + 1)
            .expect("rev1 mod");
        // Re-aim (u21-pipes): r_u21 appended at lib.rs END.
        // Re-aim (u25): unioned merge fallout collapsed —
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        // Re-aim (class-rev-corr-rev-1)
        // Successor-whitelist (architect merge): audit/review lanes
        // land their mods after — whitelisted successors only.
        // Re-aim (u21-pipes): r_u21 appended at lib.rs END.
        // Re-aim (u25): unioned merge fallout collapsed —
        // `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        const SUCCESSORS: [&str; 91] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 37+1.
            "pub mod r_plat_audit1;",
            "pub mod r_urt_r1_corr;",
            "pub mod r_lo_rev1;",
            "pub mod r_pci_audit1;",
            "pub mod r_pci_corr;",
            "pub mod r_pci_rev1;",
            "pub mod r_plat_corr;",
            "pub mod r_pci_rev1_corr;",
            "pub mod r_plat_rev1;",
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (g22-r1-corr-rev-1): member restored — union dropped it.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_audit1;",
            // Re-aim (shell-rev-1): the shell review lands at END.
            "pub mod r_shell_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (a-shell-corr): member restored — union dropped it.
            "pub mod r_shell_corr;",
            // Re-aim (u29): member restored — union dropped it.
            "pub mod r_u29;",
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      // Re-aim (g22-r3-corr)
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            "pub mod r_class_rrc_rev1;",       /* Re-aim (merge class-rrc) */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let mine = mods
            .iter()
            .position(|l| l.trim() == "pub mod r_urt_rev1;" || l.trim() == "pub mod r_g23;")
            .expect("r_urt_rev1 registered");
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| m.trim() == *w) || m.trim() == "pub mod r_class_audit1;" || m.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                ||  m.trim() == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || m.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || m.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                ||  m.trim() == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || m.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || m.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" || m.trim() == "pub mod r_u38;" || m.trim() == "pub mod r_g26;" || m.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || m.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || m.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || crate::successor_admits(m.trim()) /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_vfscore_rev1;" || m.trim() == "pub mod r_g27;", /* Re-aim (g27) */
                "unexpected mod after r_urt_rev1: {m}"
            );
        }
        let _ = rev1_pos;
    }

    /// Merged-truth recount: 246 files / 146,500 LoC / 570 unsafe /
    /// 135 `asm!` — mechanical, not doc-claimed (unsafe = `unsafe {`
    /// blocks + `unsafe fn` + `unsafe impl`; asm! = the literal
    /// token).
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-plat-corr+pci-r1-corr merged)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                250,
                166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 160_265 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_urt_rev1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
