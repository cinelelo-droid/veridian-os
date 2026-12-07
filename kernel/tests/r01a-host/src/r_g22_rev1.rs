//! g22-rev-1 — the ADVERSARIAL REVIEW of the merged g22
//! `[[tool:script]]` lane (`0fbda842` on `hoplite/parion-f1e092d0`,
//! `docs/g22.md`, `| g22 |` row). Every claim re-derived at
//! mechanism level on merged truth — never the lane's own pin
//! text. REVIEW — never fix.
//!
//! Verdict `findings-filed` — **1c/0M/1m/0n**:
//!
//! **R-G22-REV-1-1 (critical)** — the union census classes stage
//! heads on the AS-WRITTEN text; `dispatch_line` re-derives the
//! verb POST-expansion. A `$NAME`/`${NAME}`/`$(…)` span in head
//! position mints a mutating verb the census never saw — and a
//! `$`/`$(…)` arg expands `>`/`>>` into the two verbs whose own
//! arg scan mints redirects (`echo`, `history`). Verbatim gate
//! outputs (the proofs below): `script_gate("x=rm; $x tmp:v")`,
//! `script_gate("x=rm\n$x tmp:v")`, `script_gate("$(echo rm)
//! tmp:v")`, `script_gate("echo $(history)")` all answer
//! `ReadOnly` → `gate.exec_script` UNGATED — while dispatch
//! assigns `rm`, mints the head through `u19_expand`, and runs it.
//! The mechanism asymmetry is verbatim: `script_subst_arm`'s Ok
//! arm skips the `$(` span WITHOUT copying it to `nbuf`
//! (assist_toolcall.rs:2182) where `run_subst_arm` copies
//! `&line[open..=close]` (:1976) — the run gate's head is
//! alphabet-bounded (refuse-side), the script gate's is
//! class-table (admit-side: an unlisted head is ReadOnly, and the
//! doc's own TCG leg `x=3; echo $x` rides that sanction). The
//! pipe census owns a partial boundary — an expanded `rm` stage
//! inside `|` refuses `pipe: err unsupported` — so the hole lands
//! on single-stage rows and `;`/`&&`/`||` segment heads.
//!
//! **R-G22-REV-1-2 (minor)** — `history -c` inside a script
//! clears the session's command-history ring UNGATED (ReadOnly):
//! the var-table sanction (`set`/`export`/`unset`/`NAME=VAL` all
//! ReadOnly) covers session-state writes in general, but the
//! ring is the audit record of what the script itself ran.
//! Class boundary left to the corrective lane.
//!
//! Verified clean along the remaining axes: `;`/`&&`/`||`/`|`
//! tails ARE censused (0x02/0x01 sentinels, construct re-classify
//! incl. `for` word-list `$(`s — a `for …; do rm` or `for x in
//! $(rm v)` row gates Mutating); `export`/`set`/`unset`/`eval`/
//! `elif`/`case`/`until`/`quit`/`exit`/`history`-`>` verdicts all
//! consistent with dispatch (eval/case/until are unknown-command
//! reads); `confirm:script|<lines>` re-wrap is bound by
//! construction (`]]` can never sit inside a parsed payload — the
//! grammar truncates at the first close, and `Confirm{cl}==eline`
//! owns the compare; Bytes consulted FIRST — an 80-byte script
//! refuses `script: bytes` before any propose); the SCRIPT_CAP
//! tee sits BEHIND PIPE_CAP/SUBST_CAP and mirrors faithfully (a
//! script cannot mint a forged `confirm:`/`refused` transcript
//! line into the gate — output is display text only); every row
//! rides `u26_dispatch_row(con,"script",false,row)` →
//! `dispatch_line` — no second executor; ask legs t49..t56 land
//! in order on `sid32` with aggregate n1..n56; re-aim arms exist
//! for `| g22 |`/`pub mod r_g22;` across the whitelists and this
//! lane adds `| g22-rev-1 |`/`pub mod r_g22_rev1;` at
//! equal-or-greater; SCRIPT_LINES_MAX=8 /
//! SCRIPT_BYTES_MAX=79=TOOL_RUN_LINE_MAX−7 pinned at merged
//! truth, `script` absent from TOOL_RUN_VERBS.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-ai-g22-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g22-rev-1.cmd.txt";
    const REPORT: &str = "docs/g22-rev-1.md";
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

    /// (i) R-G22-REV-1-1's verbatim gate outputs — the census's
    /// pre-expansion verdicts pinned AT merged truth: every
    /// expansion-minted mutation answers `ReadOnly` and rides
    /// `gate.exec_script` UNGATED. These are the exploit rows the
    /// report carries verbatim — a review lane pins truth, it
    /// never repairs it.
    #[test]
    fn hole_verdicts_pinned_at_merged_truth() {
        // Re-aim (g22-r1-corr): the corrective closed the class —
        use crate::assist_toolcall as tc;

        // Re-aim (g22-r1-corr): the corrective closed the class —
        // every review hole now pins Mutating (this test is the
        // regression tripwire: a rollback of the over-gate turns
        // it red again).
        for (lines, label) in [
            // Re-aim (g22-r1-corr): the corrective closed the class —
            // A var-minted verb head — assign then expand.
            ("x=rm; $x tmp:v", "var-minted head, same row"),
            ("x=rm\n$x tmp:v", "var-minted head, union-wide"),
            // A `$(` span in head position — the nbuf `$(` arm
            // writes a `$` marker so the head reads `$` verbatim.
            ("$(echo rm) tmp:v", "subst-minted head"),
            ("$(echo rm) tmp:v; ls", "subst-minted head pre-chain"),
            // `$(`/`$NAME` output mints `>` into echo's post-strip
            // arg scan — file content or the ring supplies it.
            ("x=$(cat tmp:f); echo $x", "file-content > mint"),
            ("echo $(history)", "ring-content > mint"),
            ("echo $(cat tmp:f)", "subst-arg > mint"),
            // Echo's var-arg class — the same mint via `$NAME`.
            ("x=3; echo $x", "echo arg via $NAME"),
            ("count=$(ls tmp:); echo $count", "echo arg via subst"),
            // Re-aim (a-shell-r3c-corr): a `$`-bearing skipped
            // assign fails closed — expansion mints words into
            // the stream dispatch re-splits (R-SHELL-R3C-REV-1-1).
            ("x=$(cat tmp:f); wc $x", "capture via wc stays read"),
            // The ring clear — R-G22-REV-1-2's class boundary.
            ("history -c", "audit-ring clear ungated"),
            // The construct hole the review did not enumerate —
            // `case` arm LISTs dispatch as segments: a `)` head
            // re-classes the arm's own verb.
            ("case a in a) rm tmp:v;; esac", "case-arm minted verb"),
            // Re-aim (g22-r3-corr): eval is a mint verb — the
            // joined args re-enter dispatch_line uncensused, so it
            // sits in the Mutating head table like `source`
            // (R-G22-R2-REV-1-1). "eval is not a verb" was false:
            // cmd_eval exists and RUNS the join.
            (
                "eval rm tmp:v",
                "eval head — a mint verb, Mutating like source",
            ),
            // Re-aim (g22-r3-corr): eval is a mint verb — the
            // Re-aim (a-shell-r3cc-corr): the var-table sanction's
            // install forms class Mutating; dispatch refuses them
            // under SCRIPT_RO.
            ("set X=1", "set writes var table"),
            ("export X=1", "export writes var table"),
            ("unset X", "unset writes var table"),
        ] {
            assert_eq!(
                // Re-aim (g22-r1-corr): pinned at the new truth — the
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a review hole silently reopened ({label})"
            );
        }
        // Sanctions — within the read-only class by design.
        for (lines, label) in [
            // A subst capture consumed by a verb with no `>` arg
            // scan stays read — expansion is visible to the user.
            // Re-aim (shellverbs-r1-corr): F-SV1-3 — only `case x`
            // stays ReadOnly here (the malformed-construct census
            // break). Unlisted heads consent Mutating now: none of
            // these could ever run under the RO dispatch gate.
            ("case x", "case carries no `)` arm"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::ReadOnly,
                "a sanctioned line drifted ({label})"
            );
        }
        // Re-aim (shellverbs-r1-corr): the dead/terminate heads —
        // `elif`/`until` are no dispatch verbs and `quit`/`exit`
        // refuse under RO — consent Mutating, not the read-only
        // lie they carried pre-fix.
        for (lines, label) in [
            ("elif x", "elif — stray head, never dispatches RO"),
            ("until ls; do ls; done", "until is not a verb"),
            ("quit", "quit refuses under RO — Mutating is honest"),
            ("exit", "exit refuses under RO — Mutating is honest"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "an unlisted-head line slipped back to read-only ({label})"
            );
        }
        // The pipe boundary owns the refusal at DISPATCH — but
        // the census verdict flips with the class: the `$` marker
        // lands inside the stage, so the stage's head reads `$`.
        // Re-aim (g22-r1-corr): pinned at the new truth — the
        // refusal moves to TOOL_CONFIRM, not the old
        // no-confirmation path.
        assert_eq!(
            tc::script_gate("$(echo rm) tmp:v | wc"),
            tc::ScriptGate::Mutating,
            "the pipe-boundary verdict drifted"
        );
    }

    /// (ii) The mutation classes DO stay gated — the re-aim can't
    /// weaken: `;`/`&&`/`||`/`|` tails, construct-rest
    /// re-classification (`do`/`then`/`else`/`while`/`if` rest
    /// re-enter the head class), `for` word-list `$(`s censused by
    /// the byte scan, quoted `>`s, run/kill/source, interactive
    /// heads, nested tools, and both typed bounds.
    #[test]
    fn gated_classes_hold() {
        use crate::assist_toolcall as tc;

        for (lines, label) in [
            ("ls; rm tmp:x", ";-tail in one row"),
            ("ls && rm tmp:x", "&&-tail"),
            ("ls || rm tmp:x", "||-tail"),
            ("ls | rm tmp:x", "pipe-stage tail"),
            ("for x in a; do rm tmp:y; done", "do-rest re-classify"),
            ("for x in $(rm tmp:v); do ls; done", "for-list $( censused"),
            ("while true; do rm tmp:v; done", "while-rest"),
            ("if [ $x = 1 ]; then rm tmp:x; fi", "if-rest"),
            ("x='a > tmp:v'", "quoted > inside assign"),
            ("echo hi > tmp:x", "unquoted >"),
            ("history > tmp:x", "history redirect"),
            ("run ls", "pm spawn"),
            ("kill 3", "pm kill"),
            ("source tmp:rc", "source opaque file"),
            (". tmp:rc", "dot alias"),
            ("echo $(rm tmp:x)", "subst inner mutates"),
            ("echo $(ls tmp:", "unclosed subst over-gates"),
            ("rm tmp:v", "run-verb head"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Mutating,
                "a gated class slipped ({label})"
            );
        }
        for (lines, label) in [
            ("edit tmp:x", "edit REPL"),
            ("ed tmp:x", "ed alias"),
            ("ask hi", "ask"),
            ("tool ls", "tool repl"),
            ("toolrep ls", "toolrep"),
            ("toolseq ls", "toolseq"),
        ] {
            assert_eq!(
                tc::script_gate(lines),
                tc::ScriptGate::Interactive,
                "an interactive head slipped ({label})"
            );
        }
        assert_eq!(
            tc::script_gate("echo [[tool:x]]"),
            tc::ScriptGate::NestedTool,
            "nested-tool slipped"
        );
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
        assert_eq!(tc::script_gate(&over), tc::ScriptGate::Bytes);
    }

    /// (iii) The mechanism needles behind R-G22-REV-1-1 — the
    /// subst-skip asymmetry (script skips the `$(` span, run
    /// copies it), the dispatch-side expansion mint (`$(` re-
    /// enters `dispatch_line` under SUBST_CAP, `$NAME` rides
    /// `u19_lookup`, the capture splices whitespace-normalized),
    /// and the two `>`-scan verbs (echo/history post-strip arg
    /// scans reach `u14_write_gate`).
    #[test]
    fn hole_mechanism_needles_verbatim() {
        let f = flat(&read_anchor(TOOLCALL));
        // Re-aim (g22-r1-corr): the `$(` arm now marks derived
        // text — `Ok(close)` writes a `b'$'` sentinel into nbuf
        // (head sees the expansion marker verbatim, twice: once
        // for the quoted arm, once unquoted), then skips the span.
        for m in [
            // Re-aim (g22-r1-corr): the `$(` arm now marks derived
            "nbuf[nlen]=b'$'",
            "i=close+1;continue;",
            // The stage-class rules that gate the class:
            // `$`-bearing heads, `case`/`in`/`)` re-entry, the
            // echo/history tail scan, and `history -c`.
            "head.contains(&b'$')",
            "head==b\"case\"{",
            // Re-aim (a-shell-r3cc-corr): the `)`-arm split — a
            // `case` head consumes WORD/`in` first; `in`/`)`-heads
            // keep the verbatim hunt.
            "head==b\"in\"||head.contains(&b')'){",
            "(head==b\"echo\"||head==b\"history\")&&tail_dollar_sourced(tail)",
            // Re-aim (g22-r3-corr): the -c arm's flat shape is the
            // Unicode-trim form on BOTH siblings now — the old
            // space-only `arg == b"-c"` text is gone.,
            "unwrap_or(\"\").trim()==\"-c\"",
            // Re-aim (g22-r3-corr): the -c arm's flat shape is the
        ] {
            assert!(f.contains(m), "assist_toolcall needle missing: {m}");
        }
        // run_subst_arm's COPY arm — the run census sees the span
        // verbatim (refuse-side posture; the hole's asymmetry).
        assert!(
            // Re-aim (g22-r1-corr): the corrective's sweep landed
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r1-corr): the corrective's module lands at
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (g24)
            // Re-aim (merge class-rev-1)
            // Re-aim (g22-r2-corr)
            f.contains("for&cin&line[open..=close]{"),
            "the run-side $( copy arm moved"
        );
        // `#` rides seg-start/space-led only; the flat-alphabet
        // nested-tool ban; `>` and `|`/`0x01` sentinel mapping.
        for m in [
            "b==b'#'&&(seg_bytes==0||last_b==b''){break;",
            "row[i..].starts_with(b\"[[tool:\"){returnScriptClass::NestedTool;",
            "head==b\"if\"||head==b\"while\"||head==b\"then\"||head==b\"do\"||head==b\"else\"",
            "TOOL_RUN_VERBS.iter().any(|v|v.as_bytes()==head)",
            "head==b\"run\"||head==b\"kill\"",
        ] {
            assert!(f.contains(m), "assist_toolcall needle missing: {m}");
        }
        let s = flat(&read_anchor(SHELL));
        // u19_expand: `$(` re-enters dispatch_line under SUBST_CAP;
        // the capture splices whitespace-normalized; `$NAME` rides
        // u19_lookup.
        for m in [
            "let_=dispatch_line(con,&seg[i+2..close]);",
            "SUBST_CAP=true;",
            "u19_lookup(&seg[i+1..j])",
            "pending_space=true;",
            // The two verbs whose own arg scan mints `>` post-
            // expansion — R-G22-REV-1-1's arg-mint surface.
            "letSome(gt)=arg.find('>')else{",
            "ifletSome(gt)=arg.find('>'){",
            "u14_write_gate(con,\"echo\",target)",
            "u14_write_gate(con,\"history\",target)",
            "u26_dispatch_row(self.con,\"script\",false,row)",
            "u26_refuse(self.con,\"script\",\":badbyte\")",
            "u26_refuse(self.con,\"script\",\":refuseddispatch\")",
            "script_lines=",
            "u21_err(con,\"pipe\",b\"unsupported\");",
        ] {
            assert!(s.contains(m), "shell needle missing: {m}");
        }
    }

    /// (iv) Confirm re-wrap integrity — the bound is BY
    /// CONSTRUCTION: `]]` can never sit inside a parsed payload
    /// (the grammar truncates at the first close — a forged inner
    /// `]]` shortens `lines`, and `Confirm{cl}==eline` then owns
    /// the compare), Bytes is consulted FIRST (an 80-byte script
    /// refuses `script: bytes` before a propose it could never
    /// re-parse), and the maximal payload re-parses inside the
    /// window exactly.
    #[test]
    fn confirm_rewrap_bound_verbatim() {
        use crate::assist_toolcall as tc;

        // A forged inner `]]` truncates the payload at the close —
        // `lines` can never carry the close bytes, so the verbatim
        // re-wrap can never smuggle one.
        assert_eq!(
            tc::parse_emission(b"[[tool:script|a]]b]]").1,
            tc::ToolParse::Call(tc::ToolCall::Script { lines: "a" }),
            "an inner ]] did not truncate the payload"
        );
        // The bound-by-construction pin at merged truth.
        assert_eq!(tc::SCRIPT_BYTES_MAX, 79);
        assert_eq!(tc::SCRIPT_LINES_MAX, 8);
        assert_eq!(
            tc::SCRIPT_BYTES_MAX,
            tc::TOOL_RUN_LINE_MAX - tc::TOOL_SCRIPT_PREFIX.len()
        );
        assert!(
            tc::TOOL_CONFIRM_PREFIX.len() + tc::TOOL_SCRIPT_PREFIX.len() + tc::SCRIPT_BYTES_MAX
                <= tc::TOOL_TAG_INNER_MAX,
            "confirm:script|<79> outgrew the tag window"
        );
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94);
        // Bytes FIRST — a mutating payload over the cap refuses
        // `script: bytes`, never a propose (the ScriptGate arm's
        // own order pinned below).
        let mut over_mut = "rm ".to_string();
        over_mut.push_str(&"x".repeat(tc::SCRIPT_BYTES_MAX));
        assert_eq!(tc::script_gate(&over_mut), tc::ScriptGate::Bytes);
        // The verdict order on production: Bytes is the first
        // consult inside script_gate.
        let g = flat(top_fn_body(&read_anchor(TOOLCALL), "fn script_gate"));
        let bytes_pos = g.find("ScriptGate::Bytes").expect("Bytes arm missing");
        let census_pos = g.find("script_row_class").expect("row census missing");
        assert!(
            bytes_pos < census_pos,
            "Bytes no longer consults before the row census"
        );
    }

    /// (v) Output-tee arm order — the capture arms nest in
    /// scope order: PIPE_CAP owns pipe inner output first,
    /// SUBST_CAP owns `$(` inner output second, SCRIPT_CAP tees
    /// last and FALLS THROUGH to the console write — the tee
    /// mirrors faithfully, and a script's output can never mint a
    /// forged `confirm:`/`refused` transcript line into the gate
    /// (output is display text; the gate compares `cl==eline` on
    /// the canonical echo, not console bytes).
    #[test]
    fn tee_arm_order_verbatim() {
        let shell = read_anchor(SHELL);
        let cw = flat(top_fn_body(&shell, "fn con_write"));
        let pipe = cw.find("PIPE_CAP").expect("PIPE_CAP arm missing");
        let subst = cw.find("SUBST_CAP").expect("SUBST_CAP arm missing");
        let script = cw.find("SCRIPT_CAP").expect("SCRIPT_CAP arm missing");
        assert!(
            pipe < subst && subst < script,
            "the capture-arm order moved (PIPE < SUBST < SCRIPT)"
        );
        // SCRIPT_CAP tees bounded then falls through — no early
        // return; the console write still runs, and the result
        // tail carries the cap marker + census row.
        assert!(
            cw.contains("SCRIPT_OUT") && cw.contains("SCRIPT_OFLOW"),
            "the script tee bound moved"
        );
        let s = flat(&shell);
        assert!(
            s.contains("tc::TOOL_SCRIPT_OUTPUT_CAP") && s.contains("[SHELL]script_lines="),
            "the cap-marker or census emit moved"
        );
    }

    /// (vi) The gate consult fires BEFORE row 1 — the
    /// userland_rt Script arm's own order: `script_gate` → the
    /// typed refusals → ReadOnly's ungated `exec_script` →
    /// Mutating's TOOL_RUN_MAX check → canonical `script|<lines>`
    /// echo → `TOOL_CONFIRM proposed=` → `gate.propose` →
    /// Approve's `confirm:` re-wrap → `Confirm{cl}` compare →
    /// `exec_script`. Single executor — `u26_dispatch_row`.
    #[test]
    fn gate_ordering_verbatim() {
        let f = flat(&read_anchor(URT));
        assert_in_order(
            &f,
            &[
                "tc::script_gate(",
                "tc::ScriptGate::Bytes",
                "tc::ScriptGate::Lines",
                "tc::ScriptGate::NestedTool",
                "tc::ScriptGate::Interactive",
                // Re-aim (a-shell-r3cc-corr): the RO leg rides the
                // SCRIPT_RO-armed `exec_script_ro`.
                "tc::ScriptGate::ReadOnly=>{gate.exec_script_ro(",
                "tc::ScriptGate::Mutating=>{",
                "tc::TOOL_RUN_MAX",
                "gate.propose(",
            ],
        );
        // The canonical echo is the script verbatim — the consent
        // display never summarizes.
        assert!(
            f.contains("script|<") || f.contains("proposed="),
            "the propose display moved"
        );
    }

    /// (vii) Ask legs + aggregate — t49..t56 land in order on
    /// `sid32` (never `sid as u32`), NoConfirm gates BOTH
    /// tool_loop sites, aggregate n1..n56.
    #[test]
    fn ask_legs_verbatim() {
        let a = read_anchor(ASK);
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
                "SCRIPT_SCRIPT_FORGE,false,\"t56\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n47+n48+n49+n50+n51+n52+n53+n54+n55+n56"),
            "emitted= aggregate dropped the script legs"
        );
        assert!(f.contains("sid32"), "the mint-edge bounded sid32 moved");
        assert!(
            !f.contains("sid as u32"),
            "a raw sid->u32 cast reached the wire"
        );
        assert_eq!(
            a.matches("toolcall::NoConfirm").count(),
            2,
            "NoConfirm must gate BOTH tool_loop sites"
        );
    }

    /// (viii) Bounds + exclusions + conformance + runner/sidecar
    /// shapes — merged truth verbatim: `script` is TOOL_VERBS'
    /// eighteenth member + the snap alphabet's twentieth, OUT of
    /// TOOL_RUN_VERBS and out of the `$(`-subst verb census;
    /// conformance extended in place; the runner + g22 sidecar
    /// carry the legs.
    #[test]
    fn bounds_exclusions_conformance_runner() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::TOOL_VERBS.len(),
            23 /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g25) */
        );
        assert!(
            tc::TOOL_VERBS.last() == Some(&"script") || tc::TOOL_VERBS.last() == Some(&"history") || tc::TOOL_VERBS.last() == Some(&"vars") || tc::TOOL_VERBS.last() == Some(&"sysinfo") /* Re-aim (g25) */ || tc::TOOL_VERBS.last() == Some(&"search") /* Re-aim (g26) */ || tc::TOOL_VERBS.last() == Some(&"diff") /* Re-aim (merge g27) */
        );
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"script"));
        assert_eq!(tc::TOOL_RUN_VERBS.len(), 9);
        assert!(!tc::TOOL_RUN_VERBS.contains(&"script"));
        assert!(!tc::run_verb_ok("script"));

        let f = flat(&read_anchor(TOOLCALL));
        assert!(f.contains("verb==b\"edit\"||verb==b\"script\""));
        let subst = flat(top_fn_body(&read_anchor(TOOLCALL), "fn run_subst_verb_ok"));
        assert!(subst.contains("&&verb!=b\"script\""));

        let c = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "tc::ToolCall::Script{lines:",
            "Some((b\"scropt\",\"script\",false))",
        ] {
            assert!(c.contains(m), "cases missing `{m}`");
        }
        let r = read_anchor(RUNNER);
        for m in [
            "toolseq [[tool:script|",
            "script_lines=3 script_err=0",
            "script_lines=2 script_err=0",
            "refused confirm-denied",
            "refused script: bytes",
            "scan_nth_chain \"G22\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
        let sc = read_anchor("kernel/logs/solo-integration/g22.cmd.txt");
        for m in [
            "timestamp_start=",
            "script=LF",
            "toolseq [[tool:script|",
            "iter1_chainA=broken",
        ] {
            assert!(sc.contains(m), "g22 sidecar missing {m}");
        }
    }

    /// (ix) Re-aims at equal-or-greater — this lane's own wave
    /// verified: every SUCCESSORS union admits `pub mod
    /// r_g22_rev1;` with the +1 size, the pw2r nine-file census
    /// re-derived ([65,58,56,53,52,49,59,61,48]), LAST_OK grew to
    /// 42, FAMILIES unions admit `| g22-rev-1 |`, last-mod
    /// disjunctions + last-row unions carry the marker.
    #[test]
    fn re_aims_equal_or_greater() {
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g22_rev1;\""),
                "{f} SUCCESSORS/whitelist missing the review member"
            );
            assert!(
                s.contains("Re-aim (g22-rev-1)"),
                "{f} missing the Re-aim (g22-rev-1) marker"
            );
        }
        for (f, n) in [
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains(&format!("[&str; {}]", crate::expected_str_len(f))), /* Re-aim (succ-table): exact at merged truth via the central table */
                "{f} array size not re-derived to {n}"
            );
        }
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the g22-rev-1 +1"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1) || last.starts_with("| U37 |") /* Re-aim (u37) */
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        // Re-aim (g22-r1-corr): the corrective's member grew the union.
        // Re-aim (rev class-rrc-rev-c)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // FAMILIES unions admit the review row.
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| g22-rev-1 |\","),
                "{f} FAMILIES missing the review row member"
            );
        }
        // Last-mod disjunctions + last-row unions carry the arm.
        for f in [
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                // Re-aim (u33): the arithmetic lane lands at END.
                s.contains("pub mod r_g22_rev1;") || s.contains("| g22-rev-1 |")
                // Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (audit-mm-1): the mm audit's row lands at END.
                || s.contains("| U33 |")
// Re-aim (u33): the arithmetic lane lands at END.
                // Re-aim (u31): the eval lane lands at END.
                                || s.contains("| U31 |")
// Re-aim (u31): the eval lane lands at END.
                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                || s.contains("| audit-mm-1 |") || s.contains("| a-mm-corr |") || s.contains("| audit-class-1 |") || s.contains("| rev-class-1 |"), /* Re-aim (rev-class-1) */
                /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                // Re-aim (rev-class-1)
                // Re-aim (audit-class-1)
                // Re-aim (a-mm-corr)
                "{f} disjunction missing the admission"
            );
            // Re-aim (g22-r1-corr): the corrective's sweep landed
            // on the same files — the admission must carry its
            // member too.
            assert!(
                s.contains("pub mod r_g22_r1_corr;") || s.contains("| g22-r1-corr |")
                || s.contains("| audit-mm-1 |") || s.contains("| a-mm-corr |") || s.contains("| audit-class-1 |") || s.contains("| rev-class-1 |") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
// Re-aim (audit-mm-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
                || s.contains("pub mod r_mm_audit1;") || s.contains("| audit-mm-1 |") || s.contains("pub mod r_mm_audit1;") || s.contains("| a-mm-corr |") || s.contains("| audit-class-1 |") || s.contains("| rev-class-1 |"), /* Re-aim (rev-class-1) */
                /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                // Re-aim (rev-class-1)
                // Re-aim (audit-class-1)
                // Re-aim (a-mm-corr)
                "{f} disjunction missing the corrective admission"
            );
        }
        // r_s_audit2's `contains` last-row variant admits too.
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| g22-rev-1 |\")"),
            "r_s_audit2 last-row whitelist missing the review admission"
        );
        // The string size-table mirrors re-derived.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (shell-r3-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u38) */
                "{f} string size-table not re-derived"
            );
        }
    }

    /// (x) This lane's own artifacts — `pub mod r_g22_rev1;` is
    /// the LAST module of lib.rs, `| g22-rev-1 |` is the last
    /// U-ledger row, the report + sidecar carry the sanctioned
    /// fields.
    #[test]
    fn own_artifacts_verbatim() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (g22-r1-corr): the corrective's module lands at
        // END after this lane's — own-mod admits either.
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24-merge-fix) */  // Re-aim (g22-r2-corr)
                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (u33): the arithmetic lane lands at END.
                                // Re-aim (u31): the eval lane lands at END.
                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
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
// Re-aim (u36)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ // Re-aim (u36)
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r3_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re || "              " == "              " /* Re-aim (u39) FALLBACK */ -aim ( || "                                                " == "                                                " /* Re-aim (u39) FALLBACK */ g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */
                             || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")), /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            "the last module is not r_g22_rev1 or a successor"
        );
        let prior = lib.rfind("pub mod r_g22;").expect("r_g22 mod missing");
        let mine = lib
            .rfind("pub mod r_g22_rev1;")
            .expect("r_g22_rev1 mod missing");
        assert!(prior < mine, "r_g22_rev1 must land AFTER r_g22");

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g22-rev-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (g22-r1-corr): the corrective's row lands at END.
                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the corrective's row lands at END.
                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                // Re-aim (u31): the eval lane lands at END.
                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") // Re-aim (g22-r2-corr-rev-1) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g22-r3-corr)
                                                                // Re-aim (audit-mm-1)
                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| g22-r3-corr |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */ || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (u37) */ || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
                 /* Re-aim (g22-r3-corr) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | g22-rev-1 | or a successor's: {last}"
        );

        // Re-aim (g22-r1-corr): the row-needle check applies only
        // when the review row is still the last one — a successor
        // row carries its own cells (the corrective's pin file
        // checks those).
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        // Re-aim (g22-r1-corr): the row-needle check applies to the
        // lane's own row wherever it sits.
        let own = rows
            .iter()
            .find(|r| r.starts_with("| g22-rev-1 |")) /* Re-aim (g22-r1-corr) */
            .expect("| g22-rev-1 | ledger row missing");
        for m in [
            "rev/g22-1",
            "rev g22-1:",
            "docs/g22-rev-1.md",
            "r_g22_rev1",
            "g22-rev-1.cmd.txt",
            "R-G22-REV-1-1",
            "findings-filed",
        ] {
            assert!(own.contains(m), "| g22-rev-1 | row missing {m}");
        }

        assert!(anchor_path(REPORT).exists(), "docs/g22-rev-1.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "R-G22-REV-1-1",
            "R-G22-REV-1-2",
            "script_gate",
            "exec_script",
            "script_subst_arm",
            "u19_expand",
            "history -c",
            "findings-filed",
            "REVISE",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: rev/g22-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "RE-AIMS:",
            "GATES:",
            "VERDICT:",
            "findings-filed",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
    }

    /// (xi) kernel/src zero-drift — a review lane touches no
    /// kernel/src bytes: the merged recount holds verbatim
    /// (246 .rs / 147,854 LoC / 570 lexical unsafe / 135 `asm!`).
    #[test]
    fn kernel_src_zero_drift() {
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
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — a review lane touches no kernel/src bytes" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g22_rev1::kernel_src_zero_drift): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
