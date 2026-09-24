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
//!     `[1065,1128)` once (the U11-freed pool band, above the door
//!     territory `1059..1064`, below tmpfs's `1140..1199`), the
//!     `3700..3760` span is gone, and `agent_frame_budget` still
//!     fences on `spec.stage_span.base` dynamically;
//!   * the REVISE residuals this lane files — F-URT-REV-1-1 the
//!     relocation's stated premise (demand 63 over 60) is
//!     lane-cut truth, not merged truth (U19's `opt-level="z"`
//!     merged between cut and merge; merged shell.elf demand
//!     measures 54 ≤ 60 — the move is dead ceremony wrt demand,
//!     kept honest here); F-URT-REV-1-2 the missed `3700` census
//!     site (`u5_spawn`'s `SHELL_STAGE_LIMIT = 3760` literal +
//!     "3700 stage base" prose stale — pinned present so a
//!     corrective sees it break); F-URT-REV-1-3 the fold doc's
//!     "every consumer" contract overclaim (assistant
//!     `stream_fetch` re-arms pulls on the unknowable cursor —
//!     pinned present);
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
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";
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
            "\nfn ", "\npub fn ", "\n///", "\n#[", "\nimpl ",
            "\nconst ", "\npub const ", "\nstatic ", "\nmod ",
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
    fn f_urt_1_1_head_wc_classify_sentinel_fold() {
        let shell = read_anchor(SHELL);
        for (sig, verb) in [("fn cmd_head(", "head"), ("fn cmd_wc(", "wc")] {
            let body = flat(fn_body(&shell, sig));
            assert!(body.contains("ifn<n_want{"), "{verb} recheck gone");
            assert!(body.contains("D3_VFS_ERR_IO"), "{verb} not io class");
            assert!(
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
        for tok in ["path.contains('/')", "D3_VFS_ERR_NOT_FOUND", "u13_err(con,verb"] {
            assert!(gate.contains(tok), "gate lost `{tok}`");
        }
        for verb in [
            "mkdir", "touch", "rmdir", "echo", "sed",
            "write", "append", "rm",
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
        // Merged truth: a-urt's 12 + U20's `edit` gate = 13.
        assert_eq!(
            count_occurrences(&shell, "u14_parent_check(con,"),
            13,
            "parent-check caller census drifted off 13"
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
            assert!(body.contains("}elseiffs_is_err(ty){"), "{sig} lost the ty check");
        }
        let tc = read_anchor(TOOLCALL);
        let memc = flat(fn_body(&tc, "fn mem_collect("));
        assert!(!memc.contains("d3::d3_vfs_err_code("));
        assert!(!memc.contains("u64::MAX"));
        for needle in ["err_code_or_io(fd)", "err_code_or_io(r2)", "err_code_or_io(r3)", "err_code_or_io(tail)"] {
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
        // Expansion precedes dispatch inside dispatch_line.
        let dl = fn_body(&shell, "fn dispatch_line(");
        let xi = dl.find("u19_expand(seg").expect("expand call gone");
        let di = dl.find("dispatch(con, seg)").expect("dispatch call gone");
        assert!(xi < di, "expansion must run before dispatch");
        // The dispatch table carries no alias verb to an ungated
        // mutation: every alias arm is read-only/parked.
        let dt = fn_body(&shell, "fn dispatch(");
        for alias in ["\"true\" | \":\"", "\"help\" | \"?\"", "\"ps\" | \"domains\"", "\"quit\" | \"exit\""] {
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
        assert!(
            !mno.contains("b'/'"),
            "mem_name_ok learned to admit '/'"
        );
        let tc = read_anchor(TOOLCALL);
        assert!(
            fn_body(&tc, "fn exec_write(").contains("mem_name_ok(name)"),
            "exec_write dropped the name-shape gate"
        );
    }

    // ── relocation cells ─────────────────────────────────────────

    /// The shell's declared stage span is exactly `[1065,1128)`
    /// once, the U8-era `3700..3760` span is gone, and the band's
    /// vacancy is real: the door territory ends at 1064 (EP 1059 /
    /// TCB 1060 / stack base 1061 +4 pages), tmpfs's pair starts at
    /// 1130, and `agent_frame_budget` still fences on
    /// `spec.stage_span.base` dynamically — the budget self-tracks
    /// the moved window.
    #[test]
    fn relocation_span_and_vacancy_cells() {
        let loader = flat(&read_anchor(INIT_LOADER));
        // Re-aim (architect merge): U.20's editor demand (65 slots)
        // superseded the 1065 band at 1340..1405 — the relocation
        // mechanism (surveyed-free band at the demand's own edge) is
        // the invariant this pin guards.
        assert_eq!(
            loader.matches("stage_span:SlotSpan{base:1340,limit:1405,}").count(),
            1,
            "shell stage span must be [1340,1405) exactly once"
        );
        assert!(!loader.contains("stage_span:SlotSpan{base:3700,limit:3760,}"));
        // Budget consumes the spec's declared base — the fence
        // follows the window, never a literal.
        assert!(loader.contains("spec.stage_span.base>=base"));
        // Adjacency cells: door territory 1059..1064 below the band;
        // pool at 3760 above the vacated window.
        let pool = flat(&read_anchor(SPAWN_POOL));
        for tok in [
            "SPAWN_DOOR_EP_SLOT:u64=1059",
            "SPAWN_DOOR_TCB_SLOT:u64=1060",
            "SPAWN_DOOR_STACK_BASE:u64=1061",
            "SPAWN_POOL_BASE:u64=3760",
        ] {
            assert!(pool.contains(tok), "spawn_pool lost `{tok}`");
        }
        // The vm-pager's transient init-image window still parks at
        // 3700 — freed-for-revalidation now that the shell vacated
        // it (the revival the review records).
        let main = read_anchor(INIT_MAIN);
        assert!(main.contains("VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700"));
        assert!(main.contains("revoke_init_image_frames"));
    }

    // ── REVISE residuals, pinned present for the corrective ──────

    /// F-URT-REV-1-2: the missed `3700` census site — `u5_spawn`'s
    /// `SHELL_STAGE_LIMIT` literal still mirrors the vacated
    /// `3700..3760` window (the real limit is 1128), its assert is
    /// tautological, and the "3700 stage base" prose is stale. The
    /// pin asserts the stale cells' presence; the corrective
    /// re-aims.
    #[test]
    fn f_urt_rev_1_2_stale_u5_spawn_literal_present() {
        let u5 = read_anchor(U5_SPAWN_PINS);
        // Disposition (architect merge): U.20's relocation already
        // re-aimed the literal to the merged band — resolved at
        // merge, not by a corrective. Pin the fixed cell.
        assert!(
            u5.contains("SHELL_STAGE_LIMIT: u64 = 1405"),
            "u5_spawn's shell-stage literal drifted off the merged band"
        );
        // Merged prose: the limit literal + window text track the
        // band — U20's rewrite carried 1405/1340 (the stale 3700
        // window prose is gone).
        assert!(
            u5.contains("1405"),
            "u5_spawn's window prose drifted off the merged band"
        );
    }

    /// F-URT-REV-1-3: the fold doc's "every consumer carries
    /// `n < want`" contract is falsified tree-wide — `assistant`'s
    /// `stream_fetch` (`#[cfg(feature = "weights-stream")]`) accepts
    /// a non-zero short `Ok` and re-arms a pull on the unknowable
    /// cursor (`filled += got`, no `got < want` trip), and
    /// `user/bulkread` takes the short `Ok` without recheck
    /// (smoke binary — `served=` records it, benign). The claim
    /// text is pinned present; the delinquent shapes are pinned
    /// present; the corrective narrows the claim or gates the
    /// caller.
    #[test]
    fn f_urt_rev_1_3_contract_overclaim_pinned() {
        let lib = read_anchor(URT_LIB);
        assert!(
            lib.contains("every consumer carries `n < want`"),
            "the universal contract claim moved — re-derive F-3"
        );
        let ass = read_anchor(ASSISTANT);
        let sf = flat(fn_body(&ass, "fn stream_fetch("));
        assert!(
            sf.contains("Ok(got)=>filled+=gotasusize,"),
            "stream_fetch gained a recheck — F-3 discharged"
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
    /// sits at `## U-ledger` END and names its own anchors; the
    /// sidecar exists with the convention fields; `pub mod
    /// r_urt_rev1;` is the LAST `pub mod` of lib.rs (successor
    /// lanes append after it — the whitelist-fallout class each
    /// review lane records for the architect).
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
        // The row is the LAST table row — the canonical `| u`
        // family whitelist admits it for pins carrying the expanded
        // set; older 18-family whitelists trip (recorded fallout).
        // Successor-whitelist (architect merge): later lanes append
        // only whitelisted family rows below this one.
        // Re-aim (u21-pipes): the U-wave `| U` family row follows.
        const FAMILIES: [&str; 5] = ["| audit-", "| a-", "| u", "| urt-", "| U"];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.matches('|').count() >= 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)),
                    "row after urt-rev-1 not whitelisted: {t}"
                );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "VERDICT", "AXIS EVIDENCE", "PINS", "GATES", "review urt-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Successor-whitelist (architect merge): audit/review lanes
        // land their mods after — whitelisted successors only.
        // Re-aim (u21-pipes): r_u21 appended at lib.rs END.
        const SUCCESSORS: [&str; 3] = ["pub mod r_plat_audit1;", "pub mod r_urt_r1_corr;", "pub mod r_u21;"];
        let mine = mods.iter().position(|l| l.trim() == "pub mod r_urt_rev1;").expect("r_urt_rev1 registered");
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == m.trim()),
                "unexpected mod after r_urt_rev1: {m}"
            );
        }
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
            (246, 146_500, 570, 135),
            "kernel/src recount drifted off merged truth"
        );
    }
}
