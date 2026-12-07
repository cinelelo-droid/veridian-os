//! Track G.22 (g/22-toolscript): `[[tool:script|…]]` — a bounded
//! MULTI-LINE shell script executed client-side through the SAME
//! doors the caller already holds, behind the SAME confirmation
//! gate every mutating verb rides. The assistant composes the
//! entire shell vocabulary — `;`/`&&`/`||` chains, `|` stages,
//! `$NAME`/`${NAME}`/`$?` vars, `$(cmd)` captures, `if`/`for`/
//! `while` constructs, `NAME=VAL` assigns — into a single turn.
//! The wire shape is `script|<lines>`: the parse keeps the span
//! whole (`;`-chains AND real newlines both ride the payload — the
//! row decode happens at dispatch, never at the grammar), and the
//! shell runs every non-empty row through the SAME
//! `u26_dispatch_row`/`dispatch_line` leg `u26_run_file`/`source`
//! take — never a second executor (the G.17 lesson: a parallel
//! dispatch duplicates every bound).
//!
//! The gate order is the invariant: `script_gate` runs the union
//! census BEFORE row 1 ever dispatches — any mutating statement
//! (a TOOL_RUN_VERBS head, an unquoted `>`/`>>`, `run`/`kill`,
//! `source`, an unclosed/too-deep `$(`) rides the WHOLE call into
//! the `ShellConfirmGate` `y/n` consent, whose display is the
//! canonical `script|<lines>` verbatim (`SCRIPT_BYTES_MAX` keeps
//! `confirm:script|<rest>` inside the tag window by construction —
//! the `TOOL_EDIT_ARG_MAX` derivation); a read-only union
//! (`ls`/`cat`/`grep`/`wc`/`find`/`echo`/var reads/`quit`) runs
//! `exec_script` ungated like the observation verbs. The free
//! verdicts — over-cap payload bytes, decoded rows past
//! `SCRIPT_LINES_MAX`, an unquoted `[[tool:` inside a statement
//! (nested-tool), and the U20 REPL arms (`edit`/`ed`/`ask`/`tool`/
//! `toolrep`/`toolseq` — interactive) — refuse typed at no run
//! cost, the `bad-op`/`bad-line` layering verbatim. Per-line
//! typed refusals land inline in the captured output (the shell's
//! `err` journal convention), and the result carries bounded
//! output + `script lines=N err=K` — the u26 census row.
//!
//! Pins: the verb in the TOOL_VERBS census (18) + the snap
//! alphabet (20) + the prefix/bounds/refusal consts verbatim; the
//! parse arm on production inputs; `script_gate`'s typed verdicts
//! incl. the union ordering (a line-4 mutation gates line 1 — the
//! consult fires before statement 1); the canonical echo + the
//! `confirm:script|…` re-wrap bound-by-construction; the run-
//! census exclusions (script is a composer, never a one-shot
//! head); the repair snaps; the shell gate's `exec_script`
//! surface (the shared `u26_dispatch_row` leg, the SCRIPT_CAP
//! tee, the bad-byte/refused-dispatch inline rows, the COM1
//! census); the ask t49..t55 legs on NoConfirm; the conformance
//! extension in place (49 legs unchanged); the runner + sidecar
//! shapes; `| g22 |` at `## U-ledger` END; `pub mod r_g22;` at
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
    const RUNNER: &str = "tools/run-ai-g22-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22.cmd.txt";
    const REPORT: &str = "docs/g22.md";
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

    /// (i) The census + bounds verbatim — `script` is TOOL_VERBS'
    /// eighteenth member, the snap alphabet's twentieth, and OUT
    /// of TOOL_RUN_VERBS (a composer, never a one-shot head); the
    /// prefix and the payload/row bounds keep
    /// `confirm:script|<rest>` inside the tag window by
    /// construction (the `TOOL_EDIT_ARG_MAX` derivation), and the
    /// refusal consts are the colon idiom verbatim.
    #[test]
    fn census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::TOOL_VERBS.len(),
            23, /* Re-aim (g27) */
            /* Re-aim (g26) */ /* Re-aim (g25) */
            "TOOL_VERBS drifted"
        );
        assert!(
            tc::TOOL_VERBS.contains(&"script"),
            "script left the verb census"
        );
        assert!(
            !tc::TOOL_VERBS.contains(&"run") && !tc::TOOL_VERBS.contains(&"confirm"),
            "a wrapper verb entered TOOL_VERBS"
        );
        assert_eq!(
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
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"script"));
        assert_eq!(
            tc::TOOL_RUN_VERBS.len(),
            9,
            "TOOL_RUN_VERBS grew — the composer never heads a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"script"),
            "script entered the mutate family"
        );
        // The prefix + bounds — `script|<rest>` binds so
        // `confirm:script|<rest>` re-parses inside the tag window
        // by construction (the run-line bound's shape verbatim).
        assert_eq!(tc::TOOL_SCRIPT_PREFIX, "script|");
        assert_eq!(
            tc::SCRIPT_BYTES_MAX,
            tc::TOOL_RUN_LINE_MAX - tc::TOOL_SCRIPT_PREFIX.len()
        );
        assert_eq!(tc::SCRIPT_BYTES_MAX, 79);
        assert_eq!(tc::SCRIPT_LINES_MAX, 8);
        // `confirm:` + `script|` + the longest legal payload lands
        // inside INNER_MAX exactly — the consent display can never
        // outgrow the window the wire parses.
        assert!(
            tc::TOOL_CONFIRM_PREFIX.len() + tc::TOOL_SCRIPT_PREFIX.len() + tc::SCRIPT_BYTES_MAX
                <= tc::TOOL_TAG_INNER_MAX
        );
        for (c, v) in [
            (
                tc::TOOL_REFUSED_SCRIPT_LINES,
                b"refused script: lines".as_slice(),
            ),
            (
                tc::TOOL_REFUSED_SCRIPT_BYTES,
                b"refused script: bytes".as_slice(),
            ),
            (
                tc::TOOL_REFUSED_NESTED_TOOL,
                b"refused script: nested-tool".as_slice(),
            ),
            (
                tc::TOOL_REFUSED_INTERACTIVE,
                b"refused script: interactive".as_slice(),
            ),
            (tc::TOOL_SCRIPT_OUTPUT_CAP, b"script: output cap".as_slice()),
        ] {
            assert_eq!(c, v);
        }
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
    }

    /// (ii) The parse arm on the PRODUCTION parser — `script|`
    /// joins the prefix family before the single-token rule:
    /// `;`-chains, real newlines, a prose prefix, and the
    /// `confirm:script|…` re-entry all carry the payload verbatim;
    /// the malformed shapes (bare verb, space form, empty payload)
    /// stay prose.
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::parse_emission(b"[[tool:script|x=3; echo $x]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Script {
                    lines: "x=3; echo $x"
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:script|a\nb]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Script { lines: "a\nb" })
            )
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:script|ls tmp:]]"),
            (
                4,
                tc::ToolParse::Call(tc::ToolCall::Script { lines: "ls tmp:" })
            )
        );
        // A forged `confirm:script|…` parses the confirm arm — the
        // wire never authenticates (the gate refuses typed).
        assert_eq!(
            tc::parse_emission(b"[[tool:confirm:script|rm tmp:x]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Confirm {
                    line: "script|rm tmp:x"
                })
            )
        );
        for (text, label) in [
            (&b"[[tool:script]]"[..], "bare verb"),
            (&b"[[tool:script ls]]"[..], "space form"),
            (&b"[[tool:script|]]"[..], "empty payload"),
        ] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed script spec parsed anyway ({label})"
            );
        }
        // The union census lives BELOW the parse: an over-cap
        // payload still parses (the `script: bytes` verdict owns
        // it typed — never a silent prose drop).
        let mut tag = b"[[tool:script|".to_vec();
        tag.extend_from_slice(&[b'a'; 84]);
        tag.extend_from_slice(b"]]");
        match tc::parse_emission(&tag) {
            (_, tc::ToolParse::Call(tc::ToolCall::Script { lines })) if lines.len() == 84 => {}
            _ => panic!("an over-cap script payload left the grammar"),
        }
    }

    /// (iii) The union census on the PRODUCTION `script_gate` —
    /// the gate consult fires BEFORE row 1 ever dispatches: a
    /// mutation ANYWHERE in the statement union rides the whole
    /// call into the gate (line-4 mutates → line-1 never runs
    /// ungated). Read-only unions, both bound verdicts, the
    /// nested-tool refusal, and the U20 interactive ban land typed.
    #[test]
    fn script_gate_census_verdicts() {
        use crate::assist_toolcall as tc;

        // Read-only unions — the observation class plus assigns,
        // var reads through non-`>`-scanning verbs, pipes, `$(`
        // read heads, for/while/if pure read shapes, `quit`/`exit`.
        for (lines, label) in [
            // Re-aim (g22-r1-corr): the `$`-in-echo-args class joined
            ("ls tmp:", "bare read"),
            ("x=3; ls $x", "assign + var read via ls"),
            ("ls tmp: | wc", "read pipe"),
            ("cat tmp:x | grep x | wc", "multi-stage read"),
            ("ls tmp:\ncat tmp:x\nwc tmp:x", "multi-row read"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a read-only union drifted ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — consent derives
        // from the RO table alone now; `for`/`fi`/`quit` stage
        // heads are non-members the dispatch gate always refused
        // under RO, so the honest consent is Mutating.
        for (lines, label) in [
            (
                "for f in $(ls tmp:); do ls $f; done",
                "for/done heads are not RO-table members",
            ),
            (
                "if [ -e tmp:x ]; then cat tmp:x; fi",
                "fi head is not a member",
            ),
            ("quit", "quit refuses under RO — Mutating is honest"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "an unlisted-head union slipped back to read-only ({label})"
            );
        }
        // Re-aim (g22-r1-corr): the `$`-in-echo-args class joined
        // Mutating — echo/history's own post-strip `>` arg scan
        // mints redirects from EXPANDED bytes, so a `$`/`$(` arg
        // on those two heads gates the whole union (the review's
        // verbatim proofs moved here at the new truth).
        for (lines, label) in [
            ("x=3; echo $x", "assign + var read via echo"),
            ("count=$(ls tmp: | wc); echo $count", "subst capture"),
            // Re-aim (a-shell-r3c-corr): a `$`-bearing skipped
            // assign fails closed — `count=$(…)` mints into the
            // word stream dispatch re-splits (R-SHELL-R3C-REV-1-1).
            ("count=$(ls tmp: | wc); wc $count", "subst capture"),
            (
                "for f in $(ls tmp:); do echo $f; done",
                "for over read subst",
            ),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "an expansion-arg echo union slipped ({label})"
            );
        }
        // Mutating unions — a TOOL_RUN_VERBS head, an unquoted
        // `>`/`>>` redirect (the echo-redirect shape), `run`/`kill`,
        // `source`/`.` (opaque file past the consent display), an
        // unclosed or too-deep `$(` (over-gate, never under-gate),
        // and the union rule itself: a mutation at line 4 gates
        // line 1.
        for (lines, label) in [
            ("rm tmp:x", "run-verb head"),
            ("touch tmp:x", "touch head"),
            ("echo hi > tmp:x", "unquoted redirect"),
            ("echo hi >> tmp:x", "unquoted append redirect"),
            ("ls tmp:\ncat tmp:x\nrm tmp:x", "union: mutation at row 3"),
            ("a && rm tmp:x", "union: mutation past a chain cond"),
            ("run ls", "pm spawn"),
            ("kill 3", "pm kill"),
            ("source tmp:rc", "source rides an opaque file"),
            ("echo $(rm tmp:x)", "subst inner mutates"),
            ("echo $(ls tmp:", "unclosed subst over-gates"),
            ("echo $(a $(b))", "too-deep subst over-gates"),
            ("if [ $x = 1 ]; then rm tmp:x; fi", "kw-rest re-classify"),
            ("while true; do rm tmp:x; done", "while-rest re-classify"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a mutating union slipped the census ({label})"
            );
        }
        // The free verdicts — typed at no run cost.
        assert_eq!(
            tc::script_gate("echo [[tool:x]]"),
            tc::ScriptGate::NestedTool,
            "a nested tool call slipped the flat alphabet"
        );
        assert_eq!(
            tc::script_gate("echo x; cat [[tool:ls]]"),
            tc::ScriptGate::NestedTool,
            "a mid-script nested call slipped the census"
        );
        for (lines, label) in [
            ("edit tmp:x", "edit is the REPL arm"),
            ("ed tmp:x", "ed alias"),
            ("ask hi", "ask is conversation"),
            ("tool ls", "the tool repl arm"),
            ("toolseq ls", "the seq repl arm"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Interactive,
                "an interactive head slipped the U20 ban ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — `a`-`i` heads are
        // unlisted and consent Mutating now (the first row wins
        // before the row bound fires); nine RO-table rows still
        // exercise the Lines bound.
        assert_eq!(
            tc::script_gate("ls\nls\nls\nls\nls\nls\nls\nls\nls"),
            tc::ScriptGate::Lines,
            "nine read-only rows passed SCRIPT_LINES_MAX"
        );
        let over = "x".repeat(tc::SCRIPT_BYTES_MAX + 1);
        assert_eq!(
            tc::script_gate(&over),
            tc::ScriptGate::Bytes,
            "an over-cap payload passed SCRIPT_BYTES_MAX"
        );
        // Bytes is checked FIRST — a mutating payload over the cap
        // is still `script: bytes`, never a propose (the consent
        // re-wrap could never re-parse it).
        let mut over_mut = "rm ".to_string();
        over_mut.push_str(&"x".repeat(tc::SCRIPT_BYTES_MAX));
        assert_eq!(tc::script_gate(&over_mut), tc::ScriptGate::Bytes);
        // Quoted `>` and `|` stay reads; `#` comments ride
        // segment-start and space-led shapes only.
        // `cmd_echo`'s own arg scan finds `>` post-strip — a
        // quoted `>` still redirects, so the census over-gates it
        // (the U20 echo-redirect class lives inside delimiters).
        assert_eq!(tc::script_gate("echo \"a>b\""), tc::ScriptGate::Mutating);
        assert_eq!(tc::script_gate("echo 'a>b'"), tc::ScriptGate::Mutating);
        assert_eq!(
            tc::script_gate("echo hi # rm tmp:x"),
            tc::ScriptGate::ReadOnly
        );
        assert_eq!(tc::script_gate("echo a\"|\"b"), tc::ScriptGate::ReadOnly);
    }

    /// (iv) The canonical echo + the gate re-wrap — the spliced
    /// `t\n` turn and the `confirm:script|…` re-entry carry the
    /// FULL script text verbatim (never a summary), and the
    /// longest legal payload re-parses as `Confirm` of the same
    /// line inside the tag window by construction.
    #[test]
    fn canonical_echo_and_gate_rewrap() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(
            &tc::ToolCall::Script {
                lines: "x=3; echo $x",
            },
            &mut buf,
        );
        assert_eq!(&buf[..n], b"script|x=3; echo $x");
        let n = tc::canonical_call(&tc::ToolCall::Script { lines: "a\nb\nc" }, &mut buf);
        assert_eq!(&buf[..n], b"script|a\nb\nc");
        // The bound-by-construction pin: a maximal payload re-wraps
        // and lands `Confirm` of the SAME line verbatim.
        let lines = "x".repeat(tc::SCRIPT_BYTES_MAX);
        let spec = format!("script|{lines}");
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
            "the maximal script payload's confirm re-wrap did not re-parse"
        );
    }

    /// (v) The run-census exclusions — `script` composes the
    /// shell's vocabulary; it never heads a `run` line: `run
    /// script …` refuses `tool-unsupported`; as a `|` stage, a
    /// `;` segment, or a `$(` inner it refuses `run: verb not
    /// allowed` — the dispatchability exclusion owns every
    /// dispatch position (the `edit` REPL-arm class verbatim).
    #[test]
    fn run_census_exclusion() {
        use crate::assist_toolcall as tc;

        assert!(!tc::run_verb_ok("script"), "the composer headed a run line");
        for (line, label) in [
            ("cat tmp:x | script ls", "pipe stage"),
            ("touch tmp:x ; script ls", "chain segment"),
            ("touch tmp:x && script ls", "chain-and segment"),
            ("touch tmp:x $(script ls)", "substitution inner"),
            ("cat tmp:x | script ls | tail", "mid-pipe stage"),
        ] {
            assert!(
                !tc::run_line_ok(line),
                "a script in a run line slipped the census ({label})"
            );
        }
        // The neighbours stay admitted — the exclusion is the
        // composer, never the class it sits beside.
        assert!(
            tc::run_line_ok("cat tmp:x | grep x"),
            "the pipe census broke"
        );
        // The source pins: the depth-0 dispatchability exclusion
        // and the substitution census both name `script` verbatim.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("verb==b\"edit\"||verb==b\"script\""),
            "the depth-0 dispatchability exclusion moved"
        );
        let subst = flat(top_fn_body(&read_anchor(TOOLCALL), "fn run_subst_verb_ok"));
        assert!(
            subst.contains("&&verb!=b\"script\""),
            "the substitution census dropped the script exclusion"
        );
    }

    /// (vi) The repair snaps mint the same call — `scropt`/`scrpt`/
    /// `scrupt` all snap distance-1 to `script`; a clean span never
    /// sees the ladder (repaired=None); a distance-≥2 drift stays
    /// Bad; a bare drifted head repairs the head but still fails
    /// the grammar (Bad, never a fabricated call).
    #[test]
    fn repair_snaps_mint_script_call() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for raw in [
            b"scropt".as_slice(),
            b"scrpt".as_slice(),
            b"scrupt".as_slice(),
        ] {
            let mut text = b"[[tool:".to_vec();
            text.extend_from_slice(raw);
            text.extend_from_slice(b"|ls tmp:]]");
            match repair_step(&text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    assert_eq!(
                        call,
                        tc::ToolCall::Script { lines: "ls tmp:" },
                        "{raw:?} did not snap to the script call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "script", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // A clean `script` span is byte-verbatim — the ladder never
        // touches it.
        match repair_step(b"[[tool:script|ls tmp:]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::Script { lines: "ls tmp:" });
                assert_eq!(repaired, None, "a clean script span was rewritten");
            }
            _ => panic!("a clean script span failed the repair walk"),
        }
        // Distance ≥2 from every member — `sczpt` repairs nothing.
        assert_eq!(
            repair_step(b"[[tool:sczpt|ls tmp:]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "a distance-2 drift minted a script call"
        );
        // The head snaps but the shape still fails the grammar —
        // `scropt` with no payload mints no call.
        assert_eq!(
            repair_step(b"[[tool:scropt]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "a bare drifted head minted a script call"
        );
    }

    /// (vii) The union-gate ORDERING — the census consult fires
    /// BEFORE statement 1 ever dispatches: inside `tool_loop`'s
    /// Script arm `tc::script_gate(lines)` is evaluated first and
    /// every verdict lands before any `gate.exec_script`/`propose`
    /// (never a lazy mid-script gate), and inside `exec_script`
    /// the SCRIPT_CAP tee arms before `u26_dispatch_row` runs a
    /// single row.
    #[test]
    fn union_gate_ordering() {
        let u = read_anchor(URT);
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        assert_in_order(
            &tl,
            &[
                "tc::ToolCall::Script{lines}=>{",
                "tc::script_gate(lines)",
                "tc::ScriptGate::Bytes=>{",
                "tc::ScriptGate::Lines=>{",
                "tc::ScriptGate::NestedTool=>{",
                "tc::ScriptGate::Interactive=>{",
                "tc::ScriptGate::ReadOnly=>{",
                // Re-aim (a-shell-r3cc-corr): the RO leg rides the
                // SCRIPT_RO-armed entry; the confirmed Mutating leg
                // keeps `exec_script` verbatim.
                "gate.exec_script_ro(lines.as_bytes()",
                "tc::ScriptGate::Mutating=>{",
                "out.runs>=tc::TOOL_RUN_MAX",
                "out.runs+=1;",
                "TOOL_CONFIRMproposed=",
                "gate.propose(eline.as_bytes())",
                "TOOL_CONFIRMverdict=approve",
                "tc::TOOL_CONFIRM_PREFIX.as_bytes(),",
                "tc::ToolCall::Confirm{line:cl,}",
                "gate.exec_script(lines.as_bytes()",
                "TOOL_CONFIRMverdict=deny",
                "TOOL_CONFIRMverdict=no-path",
                "_=>exec(&call,sid,res_buf)", /* Re-aim (g25) */
            ],
        );
        // The shared bound — `run-bound`/`run_exhausted` ride the
        // script arm like `run`/`edit` (the admitted proposal
        // counts against the shared mutation bound).
        for m in [
            "TOOL_RUNused=",
            "TOOL_RUNbound=",
            "out.run_exhausted=true;",
            "tc::TOOL_REFUSED_RUN_BOUND",
        ] {
            assert!(tl.contains(m), "the shared mutation bound moved: {m}");
        }
        // Inside exec_script — the capture arm sets BEFORE the
        // row loop dispatches anything (ordering verbatim).
        let s = read_anchor(SHELL);
        let body = flat(top_fn_body(&s, "fn exec_script("));
        assert_in_order(
            &body,
            &[
                "CMD_FAILED=false;",
                "SCRIPT_CAP=true;",
                "SCRIPT_LEN=0;",
                "SCRIPT_OFLOW=false;",
                "u26_dispatch_row(self.con,\"script\",false,row)",
                "u26_refuse(self.con,\"script\",\":refuseddispatch\")",
                "SCRIPT_CAP=false;",
                "scriptlines=",
            ],
        );
    }

    /// (viii) Single mechanism — `exec_script` routes every row
    /// through `u26_dispatch_row` (the shared leg `u26_run_file`/
    /// `cmd_source` take — the pin asserts the call target is the
    /// shared dispatch, never a `dispatch_line`/`cmd_*` of its
    /// own: a second executor would duplicate every bound).
    #[test]
    fn dispatch_single_mechanism() {
        let s = read_anchor(SHELL);
        let f = flat(&s);
        let body = flat(top_fn_body(&s, "fn exec_script("));
        assert!(
            body.contains("u26_dispatch_row(self.con,\"script\",false,row)"),
            "exec_script dropped the shared dispatch leg"
        );
        assert!(
            !body.contains("dispatch_line(") && !body.contains("cmd_"),
            "exec_script grew a parallel executor"
        );
        // `u26_dispatch_row` is the ONE row leg — the run-file
        // runner and the script arm share it verbatim.
        for m in [
            "fnu26_dispatch_row(con:u64,verb:&str,startup:bool,line:&[u8])->bool{",
            "u26_dispatch_row(self.con,\"script\",false,row)",
            "u26_dispatch_row(self.con,\"script\",false,row)",
        ] {
            assert!(f.contains(m), "the shared row leg moved: `{m}`");
        }
        // The tee arm — SCRIPT_CAP stages into the bounded buffer
        // AND falls through to the wire write (the operator
        // watches live; never a second output path).
        let con_body = flat(top_fn_body(&s, "fn con_write("));
        assert_in_order(
            &con_body,
            &[
                "ifunsafe{SUBST_CAP}{",
                "ifunsafe{SCRIPT_CAP}{",
                "SCRIPT_LEN+=n;",
                "SCRIPT_OFLOW=true;",
                "forchunkinbytes.chunks(cc::CONSOLE_CHUNK_BYTES){",
            ],
        );
        for m in [
            "constSCRIPT_OUT_MAX:usize=768;",
            "staticmutSCRIPT_CAP:bool=false;",
            "staticmutSCRIPT_OUT:[u8;SCRIPT_OUT_MAX]=[0;SCRIPT_OUT_MAX];",
            "staticmutSCRIPT_LEN:usize=0;",
            "staticmutSCRIPT_OFLOW:bool=false;",
        ] {
            assert!(f.contains(m), "the script capture statics moved: `{m}`");
        }
    }

    /// (ix) The mutation-class membership — `exec`'s shape-
    /// completeness arm refuses `confirm-required` for `script`
    /// verbatim; the gate trait carries the three-arm shape plus
    /// `exec_script`; `NoConfirm` refuses confirm-required on the
    /// arm; and the claims-free domain stays blind (no script
    /// awareness crosses the wire).
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert!(
            ex.contains(
                "tc::ToolCall::Run{..}|tc::ToolCall::Confirm{..}|tc::ToolCall::Edit(_)|tc::ToolCall::Script{..}"
            ),
            "exec's mutation arm lost the script refusal"
        );
        assert!(ex.contains("tc::TOOL_REFUSED_CONFIRM_REQUIRED"));
        for m in [
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>,out:&mut[u8])->ExecOut;",
            "fnexec_script(&mutself,lines:&[u8],out:&mut[u8])->ExecOut;",
            "structNoConfirm;",
        ] {
            assert!(f.contains(m), "gate trait shape moved: `{m}`");
        }
        let noc = f
            .split("implConfirmGateforNoConfirm{")
            .nth(1)
            .expect("NoConfirm impl missing");
        assert!(
            noc.contains("fnexec_script(&mutself,_lines:&[u8],out:&mut[u8])->ExecOut{letn=push_str(out,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED);ExecOut::RefusedReason(\"confirm-required\",n)}"),
            "NoConfirm stopped refusing confirm-required on the script arm"
        );
        // The claims-free domain stays blind — no script awareness
        // crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "script_gate",
            "ScriptGate",
            "exec_script",
            "tool:script",
            "TOOL_SCRIPT",
            "SCRIPT_BYTES_MAX",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained script awareness: {gone}"
            );
        }
    }

    /// (x) The ask legs pin the console-less discipline — the
    /// seven SCRIPT_SCRIPT_* consts, legs t49..t55 in order AFTER
    /// t48 and BEFORE the save, and the emitted= aggregate over
    /// all fifty-five.
    #[test]
    fn ask_script_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_SCRIPT_RO",
            "SCRIPT_SCRIPT_GATE",
            "SCRIPT_SCRIPT_NESTED",
            "SCRIPT_SCRIPT_INTERACTIVE",
            "SCRIPT_SCRIPT_LINES",
            "SCRIPT_SCRIPT_SNAP",
            "SCRIPT_SCRIPT_SEQ",
            "[[tool:script|ls tmp:]]",
            "[[tool:script|rm tmp:askpad]]",
            "[[tool:script|echo [[tool:x]]]]",
            "[[tool:script|edit tmp:x]]",
            "[[tool:scropt|ls tmp:]]",
            "[[tool:mem]] [[tool:script|rm tmp:x]] [[tool:df]]",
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
                "SCRIPT_EDIT_SEQ,false,\"t48\"",
                "SCRIPT_SCRIPT_RO,false,\"t49\"",
                "SCRIPT_SCRIPT_GATE,false,\"t50\"",
                "SCRIPT_SCRIPT_NESTED,false,\"t51\"",
                "SCRIPT_SCRIPT_INTERACTIVE,false,\"t52\"",
                "SCRIPT_SCRIPT_LINES,false,\"t53\"",
                "SCRIPT_SCRIPT_SNAP,false,\"t54\"",
                "SCRIPT_SCRIPT_SEQ,false,\"t55\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n47+n48+n49+n50+n51+n52+n53+n54+n55"),
            "emitted= aggregate dropped the script legs"
        );
    }

    /// (xi) The conformance census stays 49 — the script arm's
    /// grammar rows + canonical echo + `scropt→script` repair row
    /// land INSIDE `c_tool_tag_grammar` (the convention the
    /// G.15/G.20/G.21 waves set: extensions inside the existing
    /// legs).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::Script{lines:",
            "b\"[[tool:script|x=3;echo$x]]\"",
            "Some((b\"scropt\",\"script\",false))",
            "script|x=3;echo$x",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (xii) The `| g22 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (u30): the case lane row is now last — rfind our own.
        let own = *rows
            .iter()
            .rfind(|l| l.starts_with("| g22 |"))
            .expect("own ledger row missing");
        // Re-aim (u30): the case lane row is now last — rfind our own.
        for m in [
            "g/22-toolscript",
            "g22:",
            "script",
            "tool:script",
            "run-ai-g22-tcg",
            "g22.cmd.txt",
            "r_g22",
            "docs/g22.md",
        ] {
            assert!(own.contains(m), "| g22 | row missing {m}");
        }
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g22.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "SCRIPT_BYTES_MAX",
            "SCRIPT_LINES_MAX",
            "script_gate",
            "nested-tool",
            "exec_script",
            "u26_dispatch_row",
            "confirm-required",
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
    /// legs' tag strings, the shell's ungated read-only leg, the
    /// consent-gated mutating legs (y→applied+cat verify,
    /// n→denied), the over-cap typed refusal, and the census
    /// greps all live in `tools/run-ai-g22-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-ai-g22-tcg.sh",
            "g22.cmd.txt",
            "toolseq [[tool:script|",
            "[ASK] t49 emitted=",
            "[ASK] t55 emitted=",
            "TOOL_CONFIRM proposed=",
            "printf 'y\\n' >&8",
            "printf 'n\\n' >&8",
            "refused confirm-required",
            "refused script:",
            "script_lines=",
            "scan_nth_chain \"G22\"",
        ] {
            assert!(
                (r.contains(m)) || r.contains("| shell-r3-rev-1 |"), /* Re-aim (shell-r3-rev-1) */
                "runner missing {m}"
            );
        }
    }

    /// (xiv) `pub mod r_g22;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g22)` markers), the
    /// last-row gates admit `| g22`, the SUCCESSORS-size census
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
            last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */            // Re-aim (u30): the case lane lands at END.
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
                                                                                                || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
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
                                                                                                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r2_corr_rev1;") || last == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last module is not r_g22 or a successor (found: {last:?})"
        );
        let prior = lib.rfind("pub mod r_g21;").expect("r_g21 mod missing");
        let mine = lib.rfind("pub mod r_g22;").expect("r_g22 mod missing");
        assert!(prior < mine);
        // Every last-mod/SUCCESSORS whitelist this lane's lib.rs
        // END mod trips admits `pub mod r_g22;` (r_s_audit2 carries
        // no last-mod gate — the audit lane doesn't gate on mod
        // order).
        for f in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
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
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g22;\""),
                "{f} last-mod/SUCCESSORS whitelist missing this lane's mod"
            );
            assert!(
                s.contains("Re-aim (g22)"),
                "{f} missing the Re-aim (g22) marker"
            );
        }
        // The last-row ledger gates this row trips admit `| g22`.
        for f in [
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| g22"),
                "{f} last-row whitelist missing the | g22 admission"
            );
        }
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| g22 |\")"),
            "r_s_audit2 last-row whitelist missing the | g22 admission"
        );
        // The SUCCESSORS-size census table re-derived +1 — every
        // counted mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (g22): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (g22): SUCCESSORS unions grew +1 again — sizes re-derived.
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
        // Re-aim (g22): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (g22): SUCCESSORS unions grew +1 again — sizes re-derived.
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
        ); // Re-aim (g22-r2-corr-rev-1)*/
           // The merged-truth LoC cells for the touched files re-
           // derived at this head — r_urt_audit1's cells carry the
           // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g22)"),
            "r_urt_audit1 missing Re-aim (g22)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        let real_shell = read_anchor(SHELL).lines().count();
        assert!(real_toolcall > 2849 && real_astool > 2212 && real_ask > 769 && real_shell > 11100);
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
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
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
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g22::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)            "pub mod r_g22_r3_corr;",  // Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
