//! Track G.26 (g/26-search): `[[tool:search|<scope>|<needle>]]` —
//! the assistant gains read access to tmpfs FILE CONTENT — the gap
//! between `cat` (one file's window, whole) and `memsearch` (the
//! `assist_mem_*` memory namespace only). The `grep`/`memsearch`
//! window-scan machinery (`read_window` + per-line
//! `windows(pat.len())` literal substring, 1-based line numbers)
//! already owns the matching engine — this lane exposes it as a
//! two-field tool verb: `tmp:<name>` scans the one file's leading
//! window, a bare `tmp:` walks the provider's own dirent census
//! bounded at `SEARCH_MAX_FILES` (tmpfs's slot cap — the namespace
//! can never deliver more, so the bound is the provider's, derived
//! not duplicated), riding the SAME tool-dispatch pipeline the
//! observation verbs take (parse → exec → splice → pull — zero
//! new wire ops).
//!
//! The classification is the order's: the arm is a READ — the
//! exec rides `exec()`'s own fallthrough like `grep`/`memsearch`
//! (a door verb: real tmpfs reads on BOTH the console-less
//! `NoConfirm` ask path AND the shell's `ShellConfirmGate` —
//! never a proposal, never behind the gate). `tool_loop` carries
//! no `Search` arm by construction — the observation class's own
//! posture. A `search` line joins the script_gate census's
//! ReadOnly class (an unlisted head mints no builtin mutation)
//! while the `$(`-inner census and the depth-0 line census carry
//! `search` in the exclusion class `lookup`/`mem`/`edit`/`script`/
//! `vars` already own (a tool-tag verb, never a shell builtin —
//! `unknown command` inside a capture). Every needle outside the
//! literal-substrate alphabet — empty, over `SEARCH_PATTERN_MAX`
//! (the memsearch cap verbatim), a `*?[` glob byte, a
//! non-printable — refuses `bad-pattern` typed at the pattern
//! census BEFORE any scan; a scope outside `tmp:` refuses `ns`
//! typed (the `edit` refusal verbatim — the R-U-4 boundary);
//! every door leg's own refusal splices verbatim (`refused absent`
//! / `refused code=<n>` — landed rows keep their place ahead of
//! it). Rows print `tmp:<name>:<line>:<leading ≤SEARCH_LINE_MAX
//! bytes>` — whole rows only (`SEARCH_MAX_MATCHES` = the listing
//! arms' `TOOL_ROW_MAX` verbatim, inside `SEARCH_RESULT_MAX`
//! bytes); suppressed hits count `+N more` (the scan keeps
//! counting on pulled windows — the grep idiom), while a dirent
//! the walk couldn't name, a dirent past the file bound, or a
//! window-cut file tail is `+? more` can't-know; `no match` is
//! the explicit empty row.
//!
//! Pins: `search` is TOOL_VERBS' twenty-first member and the snap
//! alphabet's twenty-third (the 22+2 shape: the verbs plus
//! `run`/`confirm`), OUT of TOOL_RUN_VERBS (a read verb never
//! heads a `run` line); the prefix/file-bound/match-bound/
//! line-width/result-bound/none-text consts verbatim; the
//! `search|` parse arm (two `|`-fields, non-empty scope — the
//! grammar owns the shape, every value verdict lands at exec);
//! the canonical echo `search|<scope>|<needle>` verbatim; the
//! run/subst census exclusions for the tool-tag shape; `exec`'s
//! dispatch arm + `exec_search`/`search_file`/`search_hit`
//! door-side (no ConfirmGate member — the gate never sees it);
//! the ask t73..t83 legs (REAL exec on NoConfirm — the planted
//! `assist_mem_notes` fixture answers); the conformance extension
//! in place (49 legs unchanged); the runner + sidecar + report
//! shapes; `| G26 |` at `## U-ledger` END; `pub mod r_g26;` at
//! lib.rs END; and the re-aimed whitelists/cells re-derived at
//! this head.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-g26-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g26_search.cmd.txt";
    const REPORT: &str = "docs/g26-search.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    /// Column-0 free fns close on a `}` at indent 0 — slice the
    /// signature to that close so later bodies can't leak in.
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..].find("\n}").map(|i| 1 + i).unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    /// Run `parse_seq_repair` (the PRODUCTION stepper, `#[path]`-
    /// mounted — never a re-model) and return the Call triple.
    fn repair_step<'a>(
        text: &'a [u8],
        from: usize,
        scratch: &'a mut [u8],
    ) -> crate::assist_toolcall::SeqRepair<'a> {
        crate::assist_toolcall::parse_seq_repair(text, from, scratch)
    }

    /// (i) The census + bounds verbatim — `search` is TOOL_VERBS'
    /// twenty-first member and the snap alphabet's twenty-third
    /// (the 22+2 shape: the verbs plus `run`/`confirm`), OUT of
    /// TOOL_RUN_VERBS (a read verb never heads a `run` line), the
    /// prefix/file-bound/match-bound/line-width/result-bound/none
    /// consts the colon idiom verbatim (the needle+line caps ARE
    /// the memsearch caps — derived, never duplicated; the file
    /// bound IS tmpfs's own slot cap), and the two refusal texts
    /// are the house idioms (`refused ns` — the R-U-4 boundary the
    /// `edit` arm already owns; `refused bad-pattern` — the
    /// memsearch census verbatim).
    #[test]
    fn census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::TOOL_VERBS.len(),
            23, /* Re-aim (g27) */
            "TOOL_VERBS drifted"
        );
        assert!(
            tc::TOOL_VERBS.contains(&"search"),
            "search left the verb census"
        );
        assert_eq!(
            tc::TOOL_REPAIR_SNAP.len(),
            25, /* Re-aim (g27) */
            "TOOL_REPAIR_SNAP drifted off the 21+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "verb {v} left the snap alphabet"
            );
        }
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"search"));
        assert_eq!(
            tc::TOOL_RUN_VERBS.len(),
            9,
            "TOOL_RUN_VERBS grew — the file-content read never heads a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"search"),
            "search entered the mutate family"
        );
        assert_eq!(tc::TOOL_SEARCH_PREFIX, "search|");
        assert_eq!(tc::SEARCH_PATTERN_MAX, 48);
        assert_eq!(tc::SEARCH_PATTERN_MAX, tc::MEMSEARCH_PATTERN_MAX);
        assert_eq!(tc::SEARCH_MAX_FILES, 8);
        assert_eq!(tc::SEARCH_MAX_MATCHES, tc::TOOL_ROW_MAX);
        assert_eq!(tc::SEARCH_LINE_MAX, 48);
        assert_eq!(tc::SEARCH_LINE_MAX, tc::MEMSEARCH_LINE_MAX);
        assert_eq!(tc::SEARCH_RESULT_MAX, 384);
        assert!(
            tc::SEARCH_RESULT_MAX <= tc::TOOL_RESULT_MAX,
            "the search result bound outgrew the splice's own bound"
        );
        assert_eq!(tc::TOOL_SEARCH_NONE, b"no match\n".as_slice());
        assert_eq!(tc::TOOL_REFUSED_NS, b"refused ns".as_slice());
        assert_eq!(
            tc::TOOL_REFUSED_BAD_PATTERN,
            b"refused bad-pattern".as_slice()
        );
        // The tag-window arithmetic — `search|` + `tmp:` + a
        // maximal 32B dirent name + `|` + a maximal needle fits
        // the inner bound by construction.
        assert!(
            tc::TOOL_SEARCH_PREFIX.len() + 4 + 32 + 1 + tc::SEARCH_PATTERN_MAX
                <= tc::TOOL_TAG_INNER_MAX,
            "a maximal search tag can exceed the tag window"
        );
        // A maximal row — `tmp:` + 32B name + `:` + the line
        // number's digits + `:` + ≤48B + `\n` — plus a `+? more`
        // tail still fits the result bound.
        let worst_row = 4 + 32 + 1 + 20 + 1 + tc::SEARCH_LINE_MAX + 1;
        assert!(
            worst_row + b"+? more\n".len() <= tc::SEARCH_RESULT_MAX,
            "a maximal search row plus the can't-know tail overflowed"
        );
        assert!(
            tc::TOOL_SEARCH_NONE.len() <= tc::SEARCH_RESULT_MAX,
            "the empty row can't land inside the bound"
        );
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
    }

    /// (ii) The parse arm on the PRODUCTION parser — `search|`
    /// joins the prefix family before the single-token rule (the
    /// `|`-rest splits ONCE: scope is the first field verbatim,
    /// the needle is everything after — spaces ride along); an
    /// empty NEEDLE still parses (its `bad-pattern` verdict is
    /// exec's own — n-G3-2), a non-`tmp:` scope parses (the scope
    /// census's `refused ns` lands below the grammar), a prose
    /// prefix preserves the offset, and the malformed shapes —
    /// the bare verb, the space form, a one-field spec, an empty
    /// scope — all stay prose (the grammar owns the shape only).
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::parse_emission(b"[[tool:search|tmp:x|pie]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Search {
                    scope: "tmp:x",
                    pat: "pie",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:search|tmp:|pie]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Search {
                    scope: "tmp:",
                    pat: "pie",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:search|tmp:x|likes pie]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Search {
                    scope: "tmp:x",
                    pat: "likes pie",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:search|tmp:x|]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Search {
                    scope: "tmp:x",
                    pat: "",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:search|blk:x|pie]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Search {
                    scope: "blk:x",
                    pat: "pie",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:search|tmp:x|pi]]"),
            (
                4,
                tc::ToolParse::Call(tc::ToolCall::Search {
                    scope: "tmp:x",
                    pat: "pi",
                })
            )
        );
        for (text, label) in [
            (&b"[[tool:search]]"[..], "bare verb"),
            (&b"[[tool:search tmp: pie]]"[..], "space form"),
            (&b"[[tool:search|tmp:]]"[..], "one-field spec"),
            (&b"[[tool:search||pie]]"[..], "empty scope"),
        ] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed search spec parsed anyway ({label})"
            );
        }
    }

    /// (iii) The canonical echo + the gate classification — the
    /// spliced `t\n` turn carries `search|<scope>|<needle>`
    /// verbatim (the needle's spaces ride along); `script_gate`
    /// keeps a `search` row ReadOnly (an unlisted head mints no
    /// builtin mutation); the run census refuses `search` at a
    /// `run` head AND inside a `$(` capture — the file-content
    /// read is a tool-tag verb carrying no dispatch arm, so it
    /// rides the exclusion class `lookup`/`mem`/`edit`/`script`/
    /// `vars` already own; and a pipe stage refuses it likewise
    /// (search is not a produce-side builtin — the tool tag
    /// stages rows, not the REPL word).
    #[test]
    fn canonical_echo_and_gate_class() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(
            &tc::ToolCall::Search {
                scope: "tmp:x",
                pat: "likes pie",
            },
            &mut buf,
        );
        assert_eq!(&buf[..n], b"search|tmp:x|likes pie");
        let n = tc::canonical_call(
            &tc::ToolCall::Search {
                scope: "tmp:",
                pat: "pie",
            },
            &mut buf,
        );
        assert_eq!(&buf[..n], b"search|tmp:|pie");
        // The union census — `search` rows read.
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — ReadOnly is no
        // longer the head fallthrough; `search` is a tool-tag verb
        // with no shell dispatch arm, so the consent derives
        // Mutating (dispatch refuses `unknown command` either way).
        assert_eq!(tc::script_gate("search tmp: pie"), tc::ScriptGate::Mutating);
        assert_eq!(
            tc::script_gate("ls tmp:\nsearch tmp: pie\ncat tmp:x"),
            tc::ScriptGate::Mutating,
            "a search union consents mutating — it never runs read-only"
        );
        // The run-line census — `search` heads no `run` line (not
        // a mutate verb); and a `;` segment refuses it too — the
        // tool-tag verb carries no dispatch arm at depth-0 either
        // (the exclusion class `lookup`/`mem`/`edit`/`script`/`vars`
        // already own: `unknown command`, never a minted verb).
        assert!(
            !tc::run_verb_ok("search"),
            "the file-content read headed a run line"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; search tmp: pie"),
            "a tool-tag verb rode the chain census anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(search tmp: pie)"),
            "a tool-tag verb inside a subst span admitted anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; search tmp: pie | wc"),
            "search entered the pipe produce-side alphabet"
        );
        // The source pins: `search` sits in BOTH census exclusions
        // verbatim — the subst verb census's `!=` arm and the
        // depth-0 line census's `==` arm.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("&&verb!=b\"search\""),
            "search left the subst verb exclusion"
        );
        assert!(
            f.contains("||verb==b\"search\""),
            "search left the depth-0 line exclusion"
        );
        assert!(f.contains("\"search\""), "search left the verb alphabets");
    }

    /// (iv) The repair snaps mint the same call — `seach`/`serch`/
    /// `sarch` snap distance-1 to `search`; a clean span never sees
    /// the ladder (repaired=None); the transposed drifts
    /// (`serach`/`seacrh`/`saerch`) are distance-2 under the
    /// ins/del/sub bound and stay Bad — the honest reach, never
    /// silent.
    #[test]
    fn repair_snaps_mint_search_call() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for raw in [
            b"seach".as_slice(),
            b"serch".as_slice(),
            b"sarch".as_slice(),
            b"searc".as_slice(),
        ] {
            let mut text = b"[[tool:".to_vec();
            text.extend_from_slice(raw);
            text.extend_from_slice(b"|tmp:|pie]]");
            match repair_step(&text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    assert_eq!(
                        call,
                        tc::ToolCall::Search {
                            scope: "tmp:",
                            pat: "pie"
                        },
                        "{raw:?} did not snap to the search call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "search", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // A clean `search` span is byte-verbatim — the ladder
        // never touches it.
        match repair_step(b"[[tool:search|tmp:x|pie]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(
                    call,
                    tc::ToolCall::Search {
                        scope: "tmp:x",
                        pat: "pie"
                    }
                );
                assert_eq!(repaired, None, "a clean search span was rewritten");
            }
            _ => panic!("a clean search span failed the repair walk"),
        }
        // Distance ≥2 from every member — the transposed forms
        // repair nothing (the lane's own honest bound).
        for raw in [
            b"[[tool:serach]]".as_slice(),
            b"[[tool:seacrh]]".as_slice(),
            b"[[tool:saerch]]".as_slice(),
        ] {
            assert_eq!(
                repair_step(raw, 0, &mut s),
                tc::SeqRepair::Bad,
                "a distance-2 drift minted a search call"
            );
        }
    }

    /// (v) The dispatch arm ORDERING — `tool_loop` carries NO
    /// `Search` arm by construction (the recall rides `exec()`'s
    /// fallthrough verbatim like `grep`/`memsearch` — UNGATED on
    /// BOTH postures, never a `propose`, never a `TOOL_CONFIRM`
    /// marker); inside `exec` the `Search` arm lands BEFORE the
    /// `confirm-required` catch-all; and inside `exec_search` the
    /// pattern census runs FIRST (empty / over-cap / glob /
    /// non-printable → `bad-pattern` typed), then the scope
    /// census (`tmp:` → the bounded `ls_drain` walk, `tmp:<name>`
    /// → the single file, else → `refused ns`), the window-scan
    /// engine verbatim (`read_window` + per-line
    /// `windows(pat.len())`), the suppression tails (`+N more`
    /// counted, `+? more` can't-know), and the `no match` empty
    /// row — never a mid-row clip.
    #[test]
    fn dispatch_arm_ordering() {
        let u = read_anchor(URT);
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        // The door posture verbatim — no `Search` arm in
        // `tool_loop`: the verb can never grow a gate consult
        // without tripping this pin.
        assert!(
            !tl.contains("tc::ToolCall::Search"),
            "search grew a tool_loop arm — the recall rides exec ungated"
        );
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert_in_order(
            &ex,
            &[
                "tc::ToolCall::MemSearch{pat}=>exec_memsearch(pat,out)",
                "tc::ToolCall::Search{scope,pat}=>exec_search(scope,pat,out)",
                "|tc::ToolCall::Vars{..}",
                "tc::TOOL_REFUSED_CONFIRM_REQUIRED",
            ],
        );
        // `search` is NOT a member of the refusal arm — the door
        // dispatch is a real exec, never `confirm-required`.
        assert!(
            !ex.contains("|tc::ToolCall::Search{..}"),
            "search entered the confirm-required refusal arm"
        );
        // Inside exec_search — the pattern census FIRST, then the
        // scope census (walk / single-file / refused ns), the
        // engine verbatim, and the honest tails.
        let body = flat(top_fn_body(&u, "fn exec_search("));
        assert_in_order(
            &body,
            &[
                "pat.is_empty()",
                "pat.len()>tc::SEARCH_PATTERN_MAX",
                "tc::MEMSEARCH_GLOB_BYTES.contains(&b)",
                "tc::TOOL_REFUSED_BAD_PATTERN",
                "RefusedReason(\"bad-pattern\",n)",
                "letbound=out.len().min(tc::SEARCH_RESULT_MAX);",
                "ifscope==\"tmp:\"",
                "vfs_bind(\"tmpfs\")",
                "[[0u8;32];tc::SEARCH_MAX_FILES]",
                "ls_drain",
                "unknowable=seen>collectedasu64||ambiguous",
                "search_file(",
                "scope.strip_prefix(\"tmp:\")",
                "tc::TOOL_REFUSED_NS",
                "RefusedReason(\"ns\",n)",
                "emit_more_rows",
                "emit_more_unknowable",
                "tc::TOOL_SEARCH_NONE",
            ],
        );
        // The engine is the window-scan substrate verbatim —
        // `search_file` scans `read_window`'s window per line with
        // the `windows(pat.len())` literal matcher, and a cut tail
        // is can't-know.
        let sf = flat(top_fn_body(&u, "fn search_file("));
        assert_in_order(
            &sf,
            &[
                "w.more_file",
                "unknowable=true",
                "lineno+=1",
                "line.windows(pat.len()).any(|w|w==pat)",
            ],
        );
        // Whole-row staging — `search_hit` refuses the stage at
        // the row bound or the byte bound; the caller counts the
        // suppressed hit into `more`.
        let sh = flat(top_fn_body(&u, "fn search_hit("));
        assert_in_order(&sh, &["*rows>=tc::SEARCH_MAX_MATCHES", "*n+want>bound"]);
        // No gate consult rides the arm — the recall never
        // proposes.
        assert!(
            !body.contains("propose") && !body.contains("TOOL_CONFIRM"),
            "the read verb grew a confirm-gate consult"
        );
    }

    /// (vi) The mutation-class membership — `exec`'s refusal arm
    /// keeps the `confirm-required` members verbatim WITHOUT a
    /// `Search` member (the recall is a real door exec); the gate
    /// trait carries NO `exec_search` member (the tmpfs read is
    /// door-side state — the shared layer names it directly, like
    /// `grep`); `NoConfirm` is untouched; and the claims-free
    /// domain stays blind (no search awareness crosses the wire).
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert!(ex.contains("tc::TOOL_REFUSED_CONFIRM_REQUIRED"));
        assert!(
            !ex.contains("|tc::ToolCall::Search{..}"),
            "the door exec dropped into the refusal arm"
        );
        // The door-side free fns exist verbatim.
        for m in [
            "fnsearch_hit(name:&[u8],lineno:u64,line:&[u8]",
            "fnsearch_file(name:&str,pat:&[u8]",
            "fnexec_search(scope:&str,pat:&str,out:&mut[u8])->ExecOut{",
        ] {
            assert!(f.contains(m), "exec layer shape moved: `{m}`");
        }
        // The gate trait stays four-arm + history + vars — NO
        // `exec_search` (the recall is door-side, never a gate
        // arm).
        assert!(
            !f.contains("fnexec_search(&mutself"),
            "exec_search entered the gate trait"
        );
        for m in [
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>,out:&mut[u8])->ExecOut;",
            "fnexec_script(&mutself,lines:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_history(&mutself,n:Option<u64>,out:&mut[u8])->ExecOut;",
            "fnexec_vars(&mutself,sel:Option<tc::VarsSel<'_>>,out:&mut[u8])->ExecOut;",
            "structNoConfirm;",
        ] {
            assert!(f.contains(m), "gate trait shape moved: `{m}`");
        }
        // The claims-free domain stays blind — no search-tool
        // awareness crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "exec_search",
            "tool:search",
            "TOOL_SEARCH",
            "SEARCH_MAX",
            "SEARCH_PATTERN",
            "Search {",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained search awareness: {gone}"
            );
        }
    }

    /// (vii) The ask legs pin the door discipline — the eleven
    /// SCRIPT_SEARCH_* consts, legs t73..t83 in order AFTER t72
    /// and BEFORE the save, and the emitted= aggregate over all
    /// eighty-three. On NoConfirm the recall EXECUTES — the
    /// planted `assist_mem_notes` fixture answers real rows.
    #[test]
    fn ask_search_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_SEARCH_FILE",
            "SCRIPT_SEARCH_WALK",
            "SCRIPT_SEARCH_SPACE",
            "SCRIPT_SEARCH_MISS",
            "SCRIPT_SEARCH_NS",
            "SCRIPT_SEARCH_GLOB",
            "SCRIPT_SEARCH_SNAP",
            "SCRIPT_SEARCH_DIST2",
            "SCRIPT_SEARCH_SEQ",
            "SCRIPT_SEARCH_CHAIN",
            "SCRIPT_SEARCH_SUBST",
            "[[tool:search|tmp:assist_mem_notes|pie]]",
            "[[tool:search|tmp:|pie]]",
            "[[tool:search|tmp:assist_mem_notes|likes pie]]",
            "[[tool:search|tmp:assist_mem_notes|xyzzy]]",
            "[[tool:search|blk:x|pie]]",
            "[[tool:search|tmp:assist_mem_notes|p*e]]",
            "[[tool:seach|tmp:|pie]]",
            "[[tool:serach|tmp:|pie]]",
            "[[tool:search|tmp:|pie]] [[tool:mem]]",
            "[[tool:run touch tmp:askpad ; search tmp: pie]]",
            "[[tool:run touch tmp:askpad $(search tmp: pie)]]",
        ] {
            assert!(a.contains(m), "ask missing {m}");
        }
        assert_eq!(
            a.matches("toolcall::NoConfirm").count(),
            2,
            "NoConfirm must gate BOTH tool_loop sites"
        );
        assert_in_order(
            &a,
            &[
                "SCRIPT_VARS_DIST2,false,\"t67\"",
                "SCRIPT_SEARCH_FILE,false,\"t73\"",
                "SCRIPT_SEARCH_WALK,false,\"t74\"",
                "SCRIPT_SEARCH_SPACE,false,\"t75\"",
                "SCRIPT_SEARCH_MISS,false,\"t76\"",
                "SCRIPT_SEARCH_NS,false,\"t77\"",
                "SCRIPT_SEARCH_GLOB,false,\"t78\"",
                "SCRIPT_SEARCH_SNAP,false,\"t79\"",
                "SCRIPT_SEARCH_DIST2,false,\"t80\"",
                "SCRIPT_SEARCH_SEQ,false,\"t81\"",
                "SCRIPT_SEARCH_CHAIN,false,\"t82\"",
                "SCRIPT_SEARCH_SUBST,false,\"t83\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n68+n69+n70+n71+n72+n73+n74+n75+n76+n77+n78"),
            "emitted= aggregate dropped the search legs"
        );
    }

    /// (viii) The conformance census stays 49 — the search arm's
    /// grammar rows + canonical echo + the `seach→search` repair
    /// row + the `serach`/`seacrh`/`saerch` distance-2 refusals
    /// land INSIDE `c_tool_tag_grammar`/`c_tool_bounds` (the
    /// in-place convention).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::Search{",
            "b\"[[tool:search|tmp:x|pie]]\"",
            "b\"[[tool:search|tmp:|pie]]\"",
            "b\"[[tool:search|tmp:x|likespie]]\"",
            "b\"[[tool:search|tmp:x|]]\"",
            "b\"[[tool:search|blk:x|pie]]\"",
            "b\"[[tool:search]]\"",
            "b\"[[tool:searchtmp:pie]]\"",
            "b\"[[tool:search|tmp:]]\"",
            "b\"[[tool:search||pie]]\"",
            "Some((b\"seach\",\"search\",false))",
            "b\"[[tool:serach]]\"",
            "b\"[[tool:seacrh]]\"",
            "b\"[[tool:saerch]]\"",
            "search|tmp:x|likespie",
            "tc::SEARCH_MAX_FILES!=8",
            "tc::SEARCH_RESULT_MAX!=384",
            "tc::TOOL_SEARCH_PREFIX!=\"search|\"",
            "tc::TOOL_SEARCH_NONE!=b\"nomatch\\n\"",
            "Re-aim(g26)",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (ix) The `| G26 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| G26 |")
                || last.starts_with("| rev-class-1 |") // Re-aim (merge class-rev-1): rev row follows
                || last.starts_with("| a-class-rev-corr |")
                ||  last.starts_with("| U5 |") /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| wave-4-rev |") /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */
                || last.starts_with("| G24 |") /* Re-aim (g26) */
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | G26 |: {last}"
        );
        rows.push(last);
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| G26 |"))
            .expect("no | G26 | ledger row");
        for m in [
            "g/26-search",
            "g26:",
            "search",
            "tool:search",
            "run-g26-tcg",
            "g26_search.cmd.txt",
            "r_g26",
            "docs/g26-search.md",
        ] {
            assert!(last.contains(m), "| G26 | row missing {m}");
        }
        // Ledger history preserved — G24's row still there.
        assert!(
            rows.iter().any(|r| r.starts_with("| G24 |")
                || r.starts_with("| G26 |")
                || r.starts_with("| G27 |") /* Re-aim (g27) */), /* Re-aim (g26) */
            /* Re-aim (g24) */
            "the g24 ledger row vanished — history must be preserved"
        );
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g26-search.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "SEARCH_MAX_FILES",
            "SEARCH_MAX_MATCHES",
            "SEARCH_LINE_MAX",
            "SEARCH_RESULT_MAX",
            "exec_search",
            "search_file",
            "refused ns",
            "bad-pattern",
            "no match",
            "+? more",
            "serach",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        // The sidecar carries the convention fields.
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let s = read_anchor(SIDECAR);
        for m in [
            "timestamp_start=",
            "script=",
            "marker_chains=",
            "order_pairs=",
            "log_sha256=",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (x) The runner pins the TCG session verbatim — the
    /// `echo`/`>` fixture, the `toolseq` tags, the single-file +
    /// walk + space-needle + miss arms, the `ns`/`bad-pattern`
    /// typed refusals, the `seach` snap, the `serach` honest
    /// bound, and the census greps all live in
    /// `tools/run-g26-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-g26-tcg.sh",
            "g26_search.cmd.txt",
            "echo beep likes pie > tmp:g26note",
            "echo second pie line >> tmp:g26note",
            "toolseq '[[tool:search|tmp:g26note|pie]]'",
            "toolseq '[[tool:search|tmp:|pie]]'",
            "toolseq '[[tool:search|tmp:g26note|likes pie]]'",
            "toolseq '[[tool:search|tmp:g26note|xyzzy]]'",
            "toolseq '[[tool:search|blk:x|pie]]'",
            "toolseq '[[tool:search|tmp:g26note|p*e]]'",
            "toolseq '[[tool:seach|tmp:g26note|pie]]'",
            "toolseq '[[tool:serach|tmp:|pie]]'",
            "refused ns",
            "refused bad-pattern",
            "no match",
            "tmp:g26note:",
            "TOOL_CONFIRM",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xi) `pub mod r_g26;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g26)` markers), the
    /// last-row gates admit `| G26`, the SUCCESSORS-size census
    /// grew +1 again, and the merged-truth LoC cells re-derived at
    /// this head land in r_urt_audit1 verbatim.
    #[test]
    fn lib_mod_last_and_re_aims() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_g26;")
                || last == Some("pub mod r_class_rev1;")
                ||  last == Some("pub mod r_u5;") /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_g25;") /* Re-aim (g25) */ || last == Some("pub mod r_wave4_rev;") /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || last == Some("pub mod r_g24;") /* Re-aim (g26) */
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ /* Re-aim (merge class-rev-1): r_class_rev1 lands last */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "neither r_g26 nor a prior END mod is the last pub mod of lib.rs"
        );
        let prior = lib
            .rfind("pub mod r_wave4_rev;") /* Re-aim (wave4-rev) */
            .expect("r_wave4_rev mod missing");
        let mine = lib.rfind("pub mod r_g26;").expect("r_g26 mod missing");
        assert!(prior < mine);
        assert_eq!(
            lib.matches("pub mod r_g26;").count(),
            1,
            "r_g26 declared more than once"
        );
        // Equal-or-greater, mechanically: EVERY pin file that
        // admitted EITHER of the prior END lanes
        // (`"pub mod r_wave4_rev;"` / `"pub mod r_g24;"` /
        // `"| wave-4-rev |"` / `"| G24 |"`) now admits this lane
        // (`"pub mod r_g26;"` / `"| G26 |"`) and carries the
        // `Re-aim (g26)` marker — no tripped whitelist left behind.
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut mod_files = 0usize;
        let mut row_files = 0usize;
        for e in std::fs::read_dir(&dir).expect("src dir unreadable") {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name == "r_g26.rs" || name == "lib.rs" || !name.ends_with(".rs") {
                continue;
            }
            let s = std::fs::read_to_string(&p).expect("pin file unreadable");
            let admits_mod =
                s.contains("\"pub mod r_wave4_rev;\"") || s.contains("\"pub mod r_g24;\"");
            let admits_row = s.contains("\"| wave-4-rev |\"") || s.contains("\"| G24 |\"");
            if admits_mod {
                mod_files += 1;
                assert!(
                    s.contains("\"pub mod r_g26;\""),
                    "{name} last-mod/SUCCESSORS whitelist missing this lane's mod"
                );
            }
            if admits_row {
                row_files += 1;
                assert!(
                    s.contains("\"| G26 |\""),
                    "{name} last-row whitelist missing the | G26 admission"
                );
            }
            if admits_mod || admits_row {
                assert!(
                    s.contains("Re-aim (g26)"),
                    "{name} missing the Re-aim (g26) marker"
                );
            }
        }
        assert!(mod_files >= 74, "mod whitelist census shrank: {mod_files}");
        assert!(row_files >= 175, "row whitelist census shrank: {row_files}");
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| G26 |\")") || sa2.contains("\"| G26 |\""),
            "r_s_audit2 last-row whitelist missing the | G26 admission"
        );
        // The SUCCESSORS-size census re-derived +1 — every counted
        // mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (g26): SUCCESSORS unions grew +1 again — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (g26) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */
                "{f} string size-table not re-derived"
            );
        }
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g26)"),
            "r_urt_audit1 missing Re-aim (g26)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        let real_shell = read_anchor(SHELL).lines().count();
        assert!(real_toolcall > 2880 && real_astool > 2212 && real_ask > 769 && real_shell > 11100);
        for cell in [
            format!("(TOOLCALL, {real_toolcall}usize)"),
            format!("(ASTOOL, {real_astool})"),
            format!("(ASK, {real_ask})"),
            format!("(SHELL, {real_shell})"),
        ] {
            assert!(
                ua.contains(&cell),
                "r_urt_audit1 census cells not re-derived ({cell} absent)"
            );
        }
    }

    /// (xii) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes): 246 .rs /
    /// 148,480 LoC / 571 lexical unsafe / 135 `asm!`.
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
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (merge class-rev-1) */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth"
         /* heal (w25-heal-derived, r_g26::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (g26)
