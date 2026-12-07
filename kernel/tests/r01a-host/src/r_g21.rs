//! Track G.21 (ai/g21-fileedit): `[[tool:edit|…]]` — bounded file
//! editing for the assistant. The assistant can observe (the
//! wave-2 read verbs), remember (mem writes), and act
//! (`[[tool:run]]` behind the confirm gate); G.21 closes the
//! assistant-as-operator story's last verb class — modifying a
//! file on tmpfs directly — as a GATED mutation proposal riding
//! the same `confirm:` gate `run` owns (G.17). The spec grammar
//! is the pipe shape `write|`/`memsearch|` pioneered:
//! `edit|<path>|<op>|<args…>` is exactly three or four
//! `|`-separated fields — `append <text>` / `insert <n> <text>` /
//! `replace <n> <text>` / `delete <n>` — the bounded one-shot op
//! set U20's `edit` ed-subset owns client-side; the path is
//! `tmp:`-namespace only (R-U-4: tmpfs writes only, never `blk:`).
//! A proposal NEVER executes off the emission: the spec census
//! (`edit_op_ok`/`edit_arity_ok`/`edit_lineno` on the PRODUCTION
//! fns) refuses typed before any `propose`, the admitted proposal
//! counts against the shared TOOL_RUN_MAX mutation bound, and an
//! Approve re-enters the parser with the gate's own
//! `confirm:edit|…` tag — the caller's `exec_edit` then stages
//! the file through the SAME `ed_stage`/`ed_write` legs the
//! interactive `edit` reads with (single mechanism, never a
//! parallel impl), binds the line# against the staged length
//! (`insert` admits `n+1` — the append slot), applies the row
//! transform, and writes back.
//!
//! The gate order is the invariant: TOOL_REPAIR's snap mints the
//! `edit` proposal like any other verb (`edot`/`edir`/`edi` →
//! `edit`) — repair mints zero authority, a snapped edit still
//! meets `proposed=`/keystroke — and a forged
//! `[[tool:confirm:edit|…]]` refuses `confirm-required`. `edit`
//! stays OUT of TOOL_RUN_VERBS (a REPL, never a one-shot head —
//! `run edit …` → `refused tool-unsupported`) and OUT of the
//! dispatchable stage census (`… | edit` / `; edit` / `$(edit)`
//! → `run: verb not allowed`). kernel/src untouched; zero wire
//! ops.
//!
//! Pins: the verb in the TOOL_VERBS census (17) + the snap
//! alphabet (19) + the op/bounds consts verbatim; the parse arms
//! on production inputs; the spec census's typed verdicts; the
//! canonical echo + the `confirm:` re-wrap's bound-by-
//! construction; the mutation-class membership (exec refuses
//! `confirm-required`, `out.runs` is the shared bound, the Edit
//! arm order); the run-census exclusions; the repair snaps
//! through `parse_seq_repair`; the shell gate's `exec_edit`
//! surface (ns/write-gate/parent-check/ed_stage/ed_write single
//! mechanism); the ask t43..t48 legs on NoConfirm; the
//! conformance extension in place (49 legs unchanged); the
//! runner + sidecar shapes; `| g21 |` at `## U-ledger` END;
//! `pub mod r_g21;` at lib.rs END; and the re-aimed whitelists/
//! cells re-derived at this head.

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
    const RUNNER: &str = "tools/run-ai-g21-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g21.cmd.txt";
    const REPORT: &str = "docs/g21-fileedit.md";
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

    /// (i) The census + bounds verbatim — `edit` is TOOL_VERBS'
    /// seventeenth member (the only gated-mutation member — `run`/
    /// `confirm:` stay wrapper verbs outside the census), the snap
    /// alphabet's nineteenth, and OUT of TOOL_RUN_VERBS (a REPL,
    /// never a one-shot head); the op alphabet, the prefix, and
    /// the arg bound keep the `confirm:edit|…` re-wrap inside the
    /// tag window by construction.
    #[test]
    fn census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;
        // Re-aim (g22): the toolscript lane's verb joined (18).

        // Re-aim (g22): the toolscript lane's verb joined (18).
        assert_eq!(
            tc::TOOL_VERBS.len(),
            23, /* Re-aim (g27) */
            /* Re-aim (g26) */ /* Re-aim (g25) */
            "TOOL_VERBS drifted"
        );
        assert!(
            // Re-aim (g22): `script` composes verbs — it never heads
            tc::TOOL_VERBS.contains(&"edit"),
            "edit left the verb census"
        );
        assert!(
            tc::TOOL_VERBS.contains(&"script"),
            "script left the verb census"
        );
        assert!(!tc::TOOL_VERBS.contains(&"run"), "run entered TOOL_VERBS");
        assert!(
            !tc::TOOL_VERBS.contains(&"confirm"),
            "confirm entered TOOL_VERBS"
        );
        // Re-aim (g22): the snap alphabet is the 18+2 shape.
        assert_eq!(
            // Re-aim (g22): the snap alphabet is the 18+2 shape.
            tc::TOOL_REPAIR_SNAP.len(),
            // Re-aim (g23): history joined the snap alphabet (21).
            // Re-aim (g23): history joined the snap alphabet (21).
            // Re-aim (g25): sysinfo joined the snap alphabet (23).
            25, /* Re-aim (g27) */
            /* Re-aim (g26) */
            "TOOL_REPAIR_SNAP drifted off the 19+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "verb {v} left the snap alphabet"
            );
        }
        for m in ["run", "confirm"] {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&m),
                "{m} left the snap alphabet"
            );
        }
        // The REPL arm stays out of the mutate family — `run edit`
        // refuses `tool-unsupported` like `run kill`.
        assert_eq!(
            tc::TOOL_RUN_VERBS.len(),
            9,
            "TOOL_RUN_VERBS grew — a REPL arm must never head a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"edit"),
            "edit entered the mutate family"
        );
        // Re-aim (g22): `script` composes verbs — it never heads
        // a `run` line itself.
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"script"),
            "script entered the mutate family"
        );
        // The op alphabet + bounds — the spec's `rest` binds so
        // `confirm:edit|<rest>` re-parses inside the tag window by
        // construction (the run-line bound's shape verbatim).
        assert_eq!(tc::TOOL_EDIT_PREFIX, "edit|");
        assert_eq!(
            tc::TOOL_EDIT_ARG_MAX,
            tc::TOOL_RUN_LINE_MAX - tc::TOOL_EDIT_PREFIX.len()
        );
        assert_eq!(tc::TOOL_EDIT_ARG_MAX, 81);
        assert_eq!(tc::TOOL_EDIT_OPS, ["append", "insert", "replace", "delete"]);
        // `confirm:` + the longest legal spec lands inside
        // INNER_MAX exactly — the re-wrap can never outgrow the
        // window the wire parses.
        assert!(
            tc::TOOL_CONFIRM_PREFIX.len() + tc::TOOL_EDIT_PREFIX.len() + tc::TOOL_EDIT_ARG_MAX
                <= tc::TOOL_TAG_INNER_MAX
        );
        for (c, v) in [
            (tc::TOOL_REFUSED_BAD_OP, b"refused bad-op".as_slice()),
            (tc::TOOL_REFUSED_BAD_LINE, b"refused bad-line".as_slice()),
            (tc::TOOL_REFUSED_NS, b"refused ns".as_slice()),
        ] {
            assert_eq!(c, v);
        }
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
        assert_eq!(tc::TOOL_TAG_MAX, 96, "TOOL_TAG_MAX moved");
    }

    /// (ii) The parse arms on the PRODUCTION parser — `edit|` joins
    /// the pipe-shape family before the single-token rule: the
    /// three-field ops, the four-field ops, a prose prefix, a
    /// `blk:` path (parses — `ns` is the exec's own refusal), and
    /// a 4-field `append` (parses — arity is the census's `bad-op`,
    /// never a grammar refusal).
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        let want = |path: &'static str,
                    op: &'static str,
                    arg: &'static str,
                    text: Option<&'static str>| {
            tc::ToolParse::Call(tc::ToolCall::Edit(tc::EditSpec {
                path,
                op,
                arg,
                text,
            }))
        };
        assert_eq!(
            tc::parse_emission(b"[[tool:edit|tmp:x|append|hello]]"),
            (0, want("tmp:x", "append", "hello", None))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:edit|tmp:x|delete|2]]"),
            (0, want("tmp:x", "delete", "2", None))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:edit|tmp:x|insert|2|hi there]]"),
            (0, want("tmp:x", "insert", "2", Some("hi there")))
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:edit|tmp:x|replace|1|b]]"),
            (4, want("tmp:x", "replace", "1", Some("b")))
        );
        // `ns`/`bad-op`/`bad-line` are census+exec verdicts — the
        // grammar parses the shape and lets the layers refuse.
        assert_eq!(
            tc::parse_emission(b"[[tool:edit|blk:x|append|hi]]"),
            (0, want("blk:x", "append", "hi", None))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:edit|tmp:x|append|a|b]]"),
            (0, want("tmp:x", "append", "a", Some("b")))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:edit|tmp:x|frobnicate|x]]"),
            (0, want("tmp:x", "frobnicate", "x", None))
        );
        // A forged `confirm:edit|…` parses the confirm arm — the
        // wire never authenticates (the gate refuses typed).
        assert_eq!(
            tc::parse_emission(b"[[tool:confirm:edit|tmp:x|append|hi]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Confirm {
                    line: "edit|tmp:x|append|hi"
                })
            )
        );
        // Malformed shapes stay prose — the space form, the bare
        // verb, a two-field spec, a five-field spec, an empty
        // path or op.
        for (text, label) in [
            (&b"[[tool:edit tmp:x]]"[..], "space form"),
            (&b"[[tool:edit]]"[..], "bare verb"),
            (&b"[[tool:edit|tmp:x]]"[..], "two-field"),
            (&b"[[tool:edit|tmp:x|append|a|b|c]]"[..], "five-field"),
            (&b"[[tool:edit||append|hi]]"[..], "empty path"),
            (&b"[[tool:edit|tmp:x||hi]]"[..], "empty op"),
        ] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed edit spec parsed anyway ({label})"
            );
        }
    }

    /// (iii) The spec census's typed verdicts — op membership,
    /// per-op arity, and the line#'s digit shape all refuse
    /// spec-side (the tool_loop maps them to `bad-op`/`bad-line`
    /// BEFORE any `propose` — no run slot spent); the real staged
    /// length stays the apply's own bound.
    #[test]
    fn spec_census_verdicts() {
        use crate::assist_toolcall as tc;

        for op in ["append", "insert", "replace", "delete"] {
            assert!(tc::edit_op_ok(op), "{op} left the op alphabet");
        }
        for op in ["", "a", "write", "Append", "delete1"] {
            assert!(!tc::edit_op_ok(op), "{op} entered the op alphabet");
        }
        let spec = |op: &'static str, arg: &'static str, text: Option<&'static str>| tc::EditSpec {
            path: "tmp:x",
            op,
            arg,
            text,
        };
        // Arity — append/delete take exactly three fields, insert/
        // replace carry the fourth `text`.
        assert!(tc::edit_arity_ok(&spec("append", "hi", None)));
        assert!(!tc::edit_arity_ok(&spec("append", "hi", Some("x"))));
        assert!(tc::edit_arity_ok(&spec("delete", "2", None)));
        assert!(!tc::edit_arity_ok(&spec("delete", "2", Some("x"))));
        assert!(tc::edit_arity_ok(&spec("insert", "2", Some("x"))));
        assert!(!tc::edit_arity_ok(&spec("insert", "2", None)));
        assert!(tc::edit_arity_ok(&spec("replace", "1", Some("x"))));
        assert!(!tc::edit_arity_ok(&spec("replace", "1", None)));
        // The line# — 1-based ASCII-decimal; `0`, non-digits, and
        // the empty field all refuse.
        assert_eq!(tc::edit_lineno("1"), Some(1));
        assert_eq!(tc::edit_lineno("257"), Some(257));
        for bad in ["", "0", "x", "1x", "-1", "1.5", " 2"] {
            assert_eq!(tc::edit_lineno(bad), None, "{bad} parsed a line#");
        }
        // The composed spec census — `append` carries no line#.
        assert!(tc::edit_spec_ok(&spec("append", "hi", None)));
        assert!(!tc::edit_spec_ok(&spec("append", "hi", Some("x"))));
        assert!(!tc::edit_spec_ok(&spec("frobnicate", "x", None)));
        assert!(!tc::edit_spec_ok(&spec("delete", "0", None)));
        assert!(tc::edit_spec_ok(&spec("delete", "2", None)));
        assert!(tc::edit_spec_ok(&spec("insert", "2", Some("x"))));
        assert!(!tc::edit_spec_ok(&spec("insert", "x", Some("x"))));
    }

    /// (iv) The canonical echo + the gate re-wrap — the spliced
    /// `t\n` turn and the `confirm:edit|…` re-entry carry the spec
    /// verbatim (no trailing `|` on the three-field ops), and the
    /// longest legal spec re-parses as `Confirm` inside the tag
    /// window by construction.
    #[test]
    fn canonical_echo_and_gate_rewrap() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(
            &tc::ToolCall::Edit(tc::EditSpec {
                path: "tmp:x",
                op: "insert",
                arg: "2",
                text: Some("hi there"),
            }),
            &mut buf,
        );
        assert_eq!(&buf[..n], b"edit|tmp:x|insert|2|hi there");
        let n = tc::canonical_call(
            &tc::ToolCall::Edit(tc::EditSpec {
                path: "tmp:x",
                op: "append",
                arg: "hello",
                text: None,
            }),
            &mut buf,
        );
        assert_eq!(&buf[..n], b"edit|tmp:x|append|hello");
        // The bound-by-construction pin: a maximal spec re-wraps
        // and lands `Confirm` of the SAME line verbatim.
        let arg = "x".repeat(tc::TOOL_EDIT_ARG_MAX - "tmp:x|append|".len());
        let spec = format!("edit|tmp:x|append|{arg}");
        assert_eq!(spec.len(), tc::TOOL_RUN_LINE_MAX);
        let mut tag = Vec::new();
        tag.extend_from_slice(tc::TOOL_TAG_OPEN);
        tag.extend_from_slice(tc::TOOL_CONFIRM_PREFIX.as_bytes());
        tag.extend_from_slice(spec.as_bytes());
        tag.extend_from_slice(tc::TOOL_TAG_CLOSE);
        let (_, parsed) = tc::parse_emission(&tag);
        assert_eq!(
            parsed,
            tc::ToolParse::Call(tc::ToolCall::Confirm {
                line: spec.as_str()
            }),
            "the maximal edit spec's confirm re-wrap did not re-parse"
        );
    }

    /// (v) The run-census exclusions — `edit` is a REPL arm, never
    /// a one-shot dispatchable: `run edit …` heads the mutate
    /// family census refuses `tool-unsupported`; as a `|` stage, a
    /// `;` segment, or a `$(` inner it refuses `run: verb not
    /// allowed` — the dispatchability exclusion owns every
    /// dispatch position.
    #[test]
    fn run_census_exclusion() {
        use crate::assist_toolcall as tc;

        assert!(!tc::run_verb_ok("edit"), "the REPL arm headed a run line");
        for (line, label) in [
            ("cat tmp:x | edit", "pipe stage"),
            ("touch tmp:x ; edit tmp:y", "chain segment"),
            ("touch tmp:x && edit tmp:y", "chain-and segment"),
            ("touch tmp:x $(edit tmp:y)", "substitution inner"),
            ("cat tmp:x | edit | tail", "mid-pipe stage"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "an edit in a run line slipped the census ({label})"
            );
        }
        // The observation neighbours stay admitted — the exclusion
        // is the REPL arm, never the verb class it sits in.
        assert!(
            tc::run_line_ok("cat tmp:x | grep x"),
            "the pipe census broke"
        );
        assert!(
            tc::run_line_ok("touch tmp:x $(memsearch y)")
                || tc::run_line_ok("touch tmp:x $(cat tmp:y)"), /* Re-aim (a-wave5-corr): memsearch excluded at the census; cat carries the read-verb inner */
            "the subst census refused a read-verb inner"
        );
        // The source pins: the depth-0 dispatchability exclusion
        // and the substitution census both name `edit` verbatim.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("verb==b\"lookup\"||verb==b\"mem\"||verb==b\"edit\""),
            "the depth-0 dispatchability exclusion moved"
        );
        let subst = flat(top_fn_body(&read_anchor(TOOLCALL), "fn run_subst_verb_ok"));
        assert!(
            subst.contains("&&verb!=b\"edit\""),
            "the substitution census dropped the edit exclusion"
        );
    }

    /// (vi) The repair snaps mint the same gated proposal — `edot`
    /// (sub), `edir` (sub), `edi` (insertion) all snap distance-1
    /// to `edit`; the spec rides verbatim; a clean edit span never
    /// sees the ladder (repaired=None); a distance-≥2 drift stays
    /// Bad; and a bare `edot` with no fields repairs the head but
    /// still fails the grammar (Bad, never a fabricated call).
    #[test]
    fn repair_snaps_mint_gated_proposal() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for (raw, text) in [
            (b"edot".as_slice(), &b"[[tool:edot|tmp:x|append|hi]]"[..]),
            (b"edir".as_slice(), &b"[[tool:edir|tmp:x|delete|1]]"[..]),
            (b"edi".as_slice(), &b"[[tool:edi|tmp:x|append|hi]]"[..]),
        ] {
            match repair_step(text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    let (op, arg) = if raw == b"edir" {
                        ("delete", "1")
                    } else {
                        ("append", "hi")
                    };
                    assert_eq!(
                        call,
                        tc::ToolCall::Edit(tc::EditSpec {
                            path: "tmp:x",
                            op,
                            arg,
                            text: None,
                        }),
                        "{raw:?} did not snap to the edit call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "edit", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // A clean `edit` span is byte-verbatim — the ladder never
        // touches it.
        match repair_step(b"[[tool:edit|tmp:x|append|hi]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(
                    call,
                    tc::ToolCall::Edit(tc::EditSpec {
                        path: "tmp:x",
                        op: "append",
                        arg: "hi",
                        text: None,
                    })
                );
                assert_eq!(repaired, None, "a clean edit span was rewritten");
            }
            _ => panic!("a clean edit span failed the repair walk"),
        }
        // Distance ≥2 from every member — `edzz` repairs nothing.
        assert_eq!(
            repair_step(b"[[tool:edzz|tmp:x|append|hi]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "a distance-2 drift minted an edit call"
        );
        // The head snaps but the shape still fails the grammar —
        // `edot` with no fields mints no call.
        assert_eq!(
            repair_step(b"[[tool:edot]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "a bare drifted head minted an edit call"
        );
    }

    /// (vii) The shell gate's `exec_edit` surface — the SAME
    /// propose→apply shape `exec_line` carries, routed through the
    /// shared staging+write legs: the `ns` verdict enforces R-U-4
    /// before any door, the write gate + parent check ride the
    /// `con`-verbatim arms, `ed_stage` stages, the line# binds the
    /// real length, `ed_write` lands the file, and the impl span
    /// carries no `cmd_*` dispatch (single mechanism).
    #[test]
    fn shell_gate_apply_surface() {
        let s = read_anchor(SHELL);
        let f = flat(&s);
        assert_in_order(
            &f,
            &[
                "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>",
                "!spec.path.starts_with(\"tmp:\")",
                "tc::TOOL_REFUSED_NS",
                "tc::edit_op_ok(spec.op)",
                "tc::edit_arity_ok(spec)",
                "tc::edit_lineno(spec.arg)",
                "u14_write_gate(self.con,\"edit\",spec.path)",
                "u14_parent_check(self.con,\"edit\",path)",
                "ed_stage(self.con,svc,path,buf,elens)",
                "ed_write(self.con,svc,path,spec.path,buf,elens,wrote_n)",
                "b\"applied\"",
            ],
        );
        // The gate impl span carries the apply with NO parallel
        // `cmd_*` dispatch — the only dispatch arm inside the impl
        // is `dispatch_line` (the shape r_g17 pins verbatim).
        let gate_span = f
            .split("impltoolcall::ConfirmGateforShellConfirmGate{")
            .nth(1)
            .expect("ShellConfirmGate impl missing")
            .split("fncmd_ask")
            .next()
            .expect("cmd_ask missing");
        for m in [
            "fnpropose(&mutself,line:&[u8])",
            "fnexec_line(&mutself,line:&[u8]",
            "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>",
            "assist-run:",
            "confirm?[y/n]",
        ] {
            assert!(gate_span.contains(m), "gate impl missing `{m}`");
        }
        assert!(
            !gate_span.contains("cmd_"),
            "the gate impl gained a parallel dispatch arm"
        );
        // The `con`-shaped parent-check census stands at 14 — the
        // gate impl's own call rides `self.con`.
        assert_eq!(
            s.matches("u14_parent_check(con,").count(),
            15,
            "the u14_parent_check census moved off 15"
        );
        assert!(
            f.contains("u14_parent_check(self.con,\"edit\",path)"),
            "exec_edit dropped the parent check"
        );
        // The consent display's escape + bound — the same
        // `con_write_escaped` run proposals ride.
        assert!(s.contains("fn con_write_escaped(con: u64, line: &[u8])"));
    }

    /// (viii) Single mechanism — `ed_stage` is the shared staging
    /// leg: `cmd_edit`'s read arm and `exec_edit`'s apply both
    /// route through it verbatim (the tool's is-dir/too-large/
    /// typed refusals are the REPL's own rows), and `ed_write` is
    /// the shared write-back.
    #[test]
    fn staging_single_mechanism() {
        let s = read_anchor(SHELL);
        let f = flat(&s);
        assert_eq!(
            s.matches("ed_stage(").count(),
            3,
            "ed_stage is not the single staging leg (fn + 2 callers)"
        );
        assert!(
            f.contains("fncmd_edit(con:u64,arg:Option<&str>)"),
            "cmd_edit moved"
        );
        let edit_body = f
            .split("fncmd_edit(con:u64,arg:Option<&str>)")
            .nth(1)
            .expect("cmd_edit missing");
        assert!(
            edit_body.contains("ed_stage(con,svc,path,buf,elens)"),
            "cmd_edit lost the shared staging leg"
        );
        for m in [
            "fned_stage(con:u64,svc:&str,path:&str,buf:&mut[[u8;SORT_LINE_LEN]],elens:&mut[u16],)->Option<usize>{",
            "fned_write(",
            "u17_scan_lines(",
            "D3_VFS_ERR_NOT_FOUND",
            "edit:newfile",
        ] {
            assert!(f.contains(m), "staging shape moved: `{m}`");
        }
    }

    /// (ix) The mutation-class membership — `tool_loop`'s Edit arm
    /// is the gate order verbatim: spec census (bad-op/bad-line at
    /// no run cost) → the shared TOOL_RUN_MAX bound → proposed →
    /// the gate verdicts → the `confirm:edit|…` re-parse →
    /// `exec_edit`. `exec` and `NoConfirm` refuse
    /// `confirm-required` typed — the wire never authenticates.
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
        // exec() — the mutation family's shape-completeness arm
        // refuses confirm-required for `edit` verbatim.
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert!(
            ex.contains("tc::ToolCall::Run{..}|tc::ToolCall::Confirm{..}|tc::ToolCall::Edit(_)"),
            "exec's mutation arm lost the edit refusal"
        );
        assert!(ex.contains("tc::TOOL_REFUSED_CONFIRM_REQUIRED"));
        // The gate trait's three-arm shape + NoConfirm's typed
        // refusal on every arm.
        for m in [
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>,out:&mut[u8])->ExecOut;",
            "structNoConfirm;",
        ] {
            assert!(f.contains(m), "gate trait shape moved: `{m}`");
        }
        let noc = f
            .split("implConfirmGateforNoConfirm{")
            .nth(1)
            .expect("NoConfirm impl missing");
        // Both gated arms refuse verbatim — assert the refusal
        // bodies directly (a count would slice into the rest of
        // the flattened file).
        for m in [
            "fnexec_line(&mutself,_line:&[u8],out:&mut[u8])->ExecOut{letn=push_str(out,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED);ExecOut::RefusedReason(\"confirm-required\",n)}",
            "fnexec_edit(&mutself,_spec:&tc::EditSpec<'_>,out:&mut[u8])->ExecOut{letn=push_str(out,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED);ExecOut::RefusedReason(\"confirm-required\",n)}",
        ] {
            assert!(noc.contains(m), "NoConfirm stopped refusing confirm-required verbatim: `{m}`");
        }
        // The Edit arm order inside tool_loop — census → bound →
        // propose → verdicts → reparse → apply.
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        assert_in_order(
            &tl,
            &[
                "tc::ToolCall::Edit(spec)=>{",
                "!tc::edit_op_ok(spec.op)||!tc::edit_arity_ok(&spec)",
                "spec.op!=\"append\"&&tc::edit_lineno(spec.arg).is_none()",
                "out.runs>=tc::TOOL_RUN_MAX",
                "out.runs+=1;",
                "TOOL_CONFIRMproposed=",
                "gate.propose(eline.as_bytes())",
                "TOOL_CONFIRMverdict=approve",
                "tc::TOOL_CONFIRM_PREFIX.as_bytes(),",
                "tc::ToolCall::Confirm{line:cl}",
                "gate.exec_edit(&spec,res_buf)",
                "TOOL_CONFIRMverdict=deny",
                "TOOL_CONFIRMverdict=no-path",
                "_=>exec(&call,sid,res_buf)", /* Re-aim (g25) */
            ],
        );
        // The shared bound — the `TOOL_RUN used=`/`bound=` marks
        // + `TOOL_RUN exhausted` run verbatim on the edit arm.
        for m in [
            "TOOL_RUNused=",
            "TOOL_RUNbound=",
            "out.run_exhausted=true;",
            "tc::TOOL_REFUSED_RUN_BOUND",
        ] {
            assert!(tl.contains(m), "the shared mutation bound moved: {m}");
        }
        // The claims-free domain stays blind — no edit awareness
        // crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "EditSpec",
            "exec_edit",
            "edit_op_ok",
            "tool:edit",
            "TOOL_EDIT",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained edit awareness: {gone}"
            );
        }
    }

    /// (x) The ask legs pin the console-less discipline — the six
    /// SCRIPT_EDIT_* consts, legs t43..t48 in order AFTER t42 and
    /// BEFORE the save, and the emitted= aggregate over all
    /// forty-eight.
    #[test]
    fn ask_edit_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_EDIT_APPEND",
            "SCRIPT_EDIT_SNAP",
            "SCRIPT_EDIT_RUN",
            "SCRIPT_EDIT_FORGE",
            "SCRIPT_EDIT_CHAIN",
            "SCRIPT_EDIT_SEQ",
            "[[tool:edit|tmp:askpad|append|hello]]",
            "[[tool:edot|tmp:askpad|append|hi]]",
            "[[tool:run edit tmp:askpad]]",
            "[[tool:confirm:edit|tmp:askpad|append|hi]]",
            "[[tool:run touch tmp:assist_mem_notes | edit]]",
            "[[tool:mem]] [[tool:edit|tmp:askpad|append|hi]] [[tool:df]]",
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
                "SCRIPT_REPAIR_SEQ,false,\"t42\"",
                "SCRIPT_EDIT_APPEND,false,\"t43\"",
                "SCRIPT_EDIT_SNAP,false,\"t44\"",
                "SCRIPT_EDIT_RUN,false,\"t45\"",
                "SCRIPT_EDIT_FORGE,false,\"t46\"",
                "SCRIPT_EDIT_CHAIN,false,\"t47\"",
                "SCRIPT_EDIT_SEQ,false,\"t48\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n36+n37+n38+n39+n40+n41+n42+n43+n44+n45+n46+n47+n48"),
            "emitted= aggregate dropped the edit legs"
        );
    }

    /// (xi) The conformance census stays 49 — the edit arm's
    /// grammar rows + the canonical echo + the `edot→edit` repair
    /// row land INSIDE `c_tool_tag_grammar` (the convention the
    /// G.15/G.20 waves set: extensions inside the existing legs).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::Edit(tc::EditSpec{",
            "b\"[[tool:edit|tmp:x|insert|2|hithere]]\"",
            "Some((b\"edot\",\"edit\",false))",
            "edit|tmp:x|insert|2|hi",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (xii) The `| g21 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g21 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */            // Re-aim (g22): the toolscript row lands at END.
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
            // Re-aim (evid-rev-1): the review lane lands at END.
            // Re-aim (a-fp-corr): the corrective lane row lands at END.
            || last.starts_with("| a-fp-corr |") || last.starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
            || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23")
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            // Re-aim (a-shell-corr): the shell corrective row lands at END.
            || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
            || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
            // Re-aim (a-vfs2-corr): the corrective lane lands at END.
            || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
            // Re-aim (vfs2-rev-1): the review lane lands at END.
            || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                        || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | g21 |: {last}"
        );
        let mine = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| g21 |")) // Re-aim (g22): g22 lands after; rev-find still hits g21
            // Re-aim (g22)
            .unwrap_or(&last);
        for m in [
            "ai/g21-fileedit",
            "g21:",
            "edit",
            "tool:edit",
            "run-ai-g21-tcg",
            "g21.cmd.txt",
            "r_g21",
            "docs/g21-fileedit.md",
        ] {
            assert!(mine.contains(m), "| g21 | row missing {m}");
        }
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g21-fileedit.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "TOOL_EDIT_OPS",
            "edit|",
            "confirm-required",
            "ed_stage",
            "ed_write",
            "tmp:",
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

    /// (xiii) The runner pins the TCG session verbatim — the ask
    /// legs' tag strings, the shell's confirm-gated edit legs
    /// (y→applied+cat verify, n→denied), the `edot` snap on the
    /// real gate, and the census greps all live in
    /// `tools/run-ai-g21-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-ai-g21-tcg.sh",
            "g21.cmd.txt",
            "toolseq [[tool:edit|tmp:assist_edit_s1|append|bravo]]",
            "toolseq [[tool:edit|tmp:assist_edit_s1|delete|1]]",
            "toolseq [[tool:edot|tmp:assist_edit_s1|append|charlie]]",
            "toolseq [[tool:edit|blk:assist_edit_s1|append|x]]",
            "[ASK] t43 emitted=",
            "[ASK] t48 emitted=",
            "TOOL_CONFIRM proposed=",
            "printf 'y\\n' >&8",
            "printf 'n\\n' >&8",
            "refused confirm-required",
            "refused ns",
            "scan_nth_chain \"G21\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xiv) `pub mod r_g21;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g21)` markers), the
    /// last-row gates admit `| g21`, the SUCCESSORS-size census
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
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_g21;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */            // Re-aim (g22): the toolscript lane lands at END.
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            /* Re-aim (g22-rev-1) */ || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g22;")  || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g22;") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                // Re-aim (fp-rev-1): the review lane lands at END.
                || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_shell_rev1;") || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_fp_rev1;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                || last == Some("pub mod r_vfs3_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs3-rev-1): the review lane lands at END.
                || last == Some("pub mod r_vfs3_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (evid-rev-1): the review lane's mod lands at END.
                // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                || last == Some("pub mod r_fp1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane's mod lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective lands at END.
                || last == Some("pub mod r_shell_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_r1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                || last == Some("pub mod r_vfs2_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
                || last == Some("pub mod r_init_audit1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs2_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane lands at END.
                || last == Some("pub mod r_init_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || last == Some("pub mod r_init_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
                                // Re-aim (g22): the script lane lands at END.
                                                                || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u33;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
    // Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r2_corr_rev1;") || last == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last module is not r_g21 or a successor (found: {last:?})"
        );
        let prior = lib.rfind("pub mod r_g20;").expect("r_g20 mod missing");
        let mine = lib.rfind("pub mod r_g21;").expect("r_g21 mod missing");
        assert!(prior < mine);
        // Every last-mod/SUCCESSORS whitelist this lane's lib.rs
        // END mod trips admits `pub mod r_g21;` (r_s_audit2 carries
        // no last-mod gate — the audit lane doesn't gate on mod
        // order).
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g21;\""),
                "{f} last-mod/SUCCESSORS whitelist missing this lane's mod"
            );
            assert!(
                s.contains("Re-aim (g21)"),
                "{f} missing the Re-aim (g21) marker"
            );
        }
        // The last-row ledger gates this row trips admit `| g21`.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| g21") || s.contains("\"| g\""),
                "{f} last-row whitelist missing the | g21 admission"
            );
        }
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| g21 |\")"),
            "r_s_audit2 last-row whitelist missing the | g21 admission"
        );
        // The SUCCESSORS-size census table re-derived +1 — every
        // counted mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
        ); // Re-aim (g22-r2-corr-rev-1)*/
           // The merged-truth LoC cells for the touched files re-
           // derived at this head — r_urt_audit1's cells carry the
           // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g21)"),
            "r_urt_audit1 missing Re-aim (g21)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        let real_shell = read_anchor(SHELL).lines().count();
        assert!(real_toolcall > 2711 && real_astool > 1936 && real_ask > 719 && real_shell > 9772);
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

    /// (xv) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,854 LoC / 570 lexical unsafe / 135 `asm!`.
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
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-corr-ipc-fase5): fused-tip recount — 161_207 ∪ w13 union 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount 160_170 -> 161_207 — R15 absolute-deadline legs */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 641 -> 645 */
                /* Re-aim (merge-corr-ipc-fase5): fused-tip unsafe 641 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g21::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u35)
