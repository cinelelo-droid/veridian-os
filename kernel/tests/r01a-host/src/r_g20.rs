//! Track G.20 (ai/g20-toolrepair): malformed tool-call repair —
//! the assistant recovers its own bad wire. A small real instruct
//! model drifts on `[[tool:verb|payload]]` spans: `[[tool:LS]]`,
//! `[[tool: ls ]]`, `[[tool:memseach|pie]]`, `[[tool:rum rm x]]`,
//! `[[tool:cat x`. Today those die silent (seq-0 Bad → prose) or
//! degrade to the `refused multi: bad tool at N` row mid-run —
//! a dead turn on an ALMOST-valid span. G.20 adds ONE bounded
//! canonicalization ladder upstream of the same parse: envelope
//! edge-trim → verb-head case-fold → distance-1 snap to the
//! TOOL_REPAIR_SNAP alphabet (the 16 observation verbs ∪ {run,
//! confirm}) → single-missing-`]]`/`]` end-rebalance. Every arm is
//! fail-closed (no member-verb span → the raw span's posture
//! stands verbatim), the attempt is at most ONE per span (no
//! cascade — the candidate parses or it doesn't), and a repaired
//! candidate rides the IDENTICAL dispatch: `run_verb_ok` line
//! census, `$(`-span census, mutation → the confirm gate. Repair
//! mints zero authority — `rum→run` still refuses
//! `confirm-required` on NoConfirm.
//!
//! The invariant is the GATE ORDER: `parse_seq_repair` yields a
//! CANDIDATE `ToolCall`, then the caller's `match call` does what
//! it always did. `repaired: <raw>→<member>` (plus `]]` when the
//! close was minted) prints on the user sink and `TOOL_REPAIR`
//! marks COM1 — never a silent rewrite. The wire grammar is
//! untouched: `find_tag`/`parse_inner`/`parse_emission`/
//! `parse_seq_at` are byte-verbatim; `parse_seq_repair` is a new
//! stepper the tool_loop consumes. kernel/src untouched.
//!
//! Pins: the snap alphabet + ladder arms run on the PRODUCTION
//! fns (case-fold admits, distance-2 refuses, the `xs`→{ls,ps} tie
//! vetoes, the end-rebalance mints, drifted `[[ tool:`/`[[TOOL:`
//! openers reach the ladder, a `$(`-carrying repaired run line
//! still hits the identical census), the single-attempt bound in
//! the stepper's source shape, the seq-internal repair inside a
//! G.18 multi-call run, the `repaired:`/TOOL_REPAIR disclosure
//! sites, zero wire-shape change (parse fns + consts verbatim),
//! the ask t36..t42 legs + aggregate, the conformance extension
//! (49 legs unchanged), the runner + sidecar shapes, `| g20 |`
//! at `## U-ledger` END, `pub mod r_g20;` at lib.rs END, and the
//! re-aimed whitelists/cells re-derived at this head.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-ai-g20-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g20.cmd.txt";
    const REPORT: &str = "docs/g20.md";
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
        let end = tail[1..]
            .find("\n}")
            .map(|i| 1 + i)
            .unwrap_or(tail.len());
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

    /// (i) The snap alphabet verbatim — the sixteen observation
    /// verbs ∪ {run, confirm}: `rum→run` lands a REAL run call the
    /// confirm gate still owns; `confirm` lands only the forge
    /// posture (refused confirm-required, never an armed mutation).
    #[test]
    fn snap_alphabet_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::TOOL_REPAIR_SNAP.len(),
            // Re-aim (g22): script joined the snap alphabet (20).
            20,
            "TOOL_REPAIR_SNAP drifted off the 18+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "observation verb {v} left the snap alphabet"
            );
        }
        for m in ["run", "confirm"] {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&m),
                "{m} left the snap alphabet"
            );
        }
        // `run`/`confirm` are repair targets, NEVER observation
        // verbs — the census the gate reads stays seventeen
        // (Re-aim (g21): the fileedit lane's gated verb joined).
        assert_eq!(tc::TOOL_VERBS.len(), 18, "TOOL_VERBS drifted"); // Re-aim (g22): script joined
        assert!(!tc::TOOL_VERBS.contains(&"run"), "run entered TOOL_VERBS");
        assert!(
            !tc::TOOL_VERBS.contains(&"confirm"),
            "confirm entered TOOL_VERBS"
        );
        // The envelope bound the repair respects is the tag's own
        // — a candidate can never outgrow the wire window.
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
        assert_eq!(tc::TOOL_TAG_MAX, 96, "TOOL_TAG_MAX moved");
    }

    /// (ii) The ladder arms, run on the PRODUCTION stepper —
    /// case-fold admits, trim admits, distance-1 snap admits, the
    /// end-rebalance mints, and each carries its `repaired` note.
    #[test]
    fn ladder_arms_on_production() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        // Case-fold: `LS` → `ls` (the note names raw→member).
        match repair_step(b"[[tool:LS tmp:]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Ls(tc::NsSel::Tmpfs));
                assert_eq!(
                    repaired,
                    Some((b"LS".as_slice(), "ls", false)),
                    "the fold repair did not name LS→ls"
                );
            }
            _ => panic!("the case-fold arm refused"),
        }
        // Edge-trim: ` ls ` → `ls` — drifted envelope whitespace.
        match repair_step(b"[[tool: ls ]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Ls(tc::NsSel::Both));
                assert_eq!(
                    repaired,
                    Some((b"ls".as_slice(), "ls", false)),
                    "the trim repair did not name ls→ls"
                );
            }
            _ => panic!("the trim arm refused"),
        }
        // Distance-1 snap: `memseach` → `memsearch` (one dropped `r`),
        // and the pipe shape survives verbatim.
        match repair_step(b"[[tool:memseach|pie]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(
                    call,
                    tc::ToolCall::MemSearch { pat: "pie" },
                    "the snapped call did not land the pipe arm"
                );
                assert_eq!(
                    repaired,
                    Some((b"memseach".as_slice(), "memsearch", false)),
                    "the snap repair did not name memseach→memsearch"
                );
            }
            _ => panic!("the distance-1 snap refused"),
        }
        // The gate-order probe: `rum` snaps to `run` and the call
        // is a REAL `Run { line }` — the identical arm a first-try
        // `run` emission lands; the confirm gate downstream owns it.
        match repair_step(b"[[tool:rum touch tmp:x]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(
                    call,
                    tc::ToolCall::Run {
                        line: "touch tmp:x"
                    },
                    "rum→run did not mint a real run call"
                );
                assert_eq!(
                    repaired,
                    Some((b"rum".as_slice(), "run", false)),
                    "rum→run repair note missing"
                );
            }
            _ => panic!("the rum→run probe refused"),
        }
        // `confirm` is a repair target too — the candidate mints the
        // forge posture verbatim (refused confirm-required at the
        // gate, never an armed mutation).
        match repair_step(b"[[tool:cnfirm:rm tmp:x]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(
                    call,
                    tc::ToolCall::Confirm { line: "rm tmp:x" },
                    "cnfirm→confirm did not land the confirm arm"
                );
                assert_eq!(
                    repaired,
                    Some((b"cnfirm".as_slice(), "confirm", false))
                );
            }
            _ => panic!("the confirm snap refused"),
        }
        // The end-rebalance: an unclosed envelope at end-of-text
        // mints the missing `]]` — the close-mint flag is the note.
        match repair_step(b"[[tool:cat tmp:x", 0, &mut s) {
            tc::SeqRepair::Call {
                call,
                repaired,
                next,
            } => {
                assert_eq!(call, tc::ToolCall::Cat("tmp:x"));
                assert_eq!(
                    repaired,
                    Some((b"cat".as_slice(), "cat", true)),
                    "the minted close did not name cat]]"
                );
                assert_eq!(next, 16, "the minted close consumed past end-of-text");
            }
            _ => panic!("the end-rebalance refused"),
        }
        // …and a single trailing `]` mints the close's missing half.
        match repair_step(b"[[tool:df]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Df(tc::NsSel::Both));
                assert_eq!(repaired, Some((b"df".as_slice(), "df", true)));
            }
            _ => panic!("the trailing-] rebalance refused"),
        }
    }

    /// (iii) Fail-closed, every arm — a span the ladder can't land
    /// keeps the raw posture VERBATIM: distance-2 is Bad, the tie
    /// is Bad, a bare `rum` (no line) is Bad, an unclosed garbage
    /// span is Bad, a hostile verb is Bad, and a tagless text is
    /// Done — never a fabricated call.
    #[test]
    fn fail_closed_postures_verbatim() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        // Distance-2: `zx` sits ≥2 edits from every member.
        assert_eq!(
            repair_step(b"[[tool:zx tmp:x]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "a distance-2 head repaired"
        );
        // The tie veto: `xs` is one edit from BOTH `ls` and `ps` —
        // the ladder refuses rather than pick arbitrarily.
        assert_eq!(
            repair_step(b"[[tool:xs]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "the xs→ls/ps tie minted a verb"
        );
        // A bare `rum` can repair the head but `run` alone still
        // fails the grammar (no line) — the posture stands.
        assert_eq!(
            repair_step(b"[[tool:rum]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "a bare run repair minted a lineless run"
        );
        // Unclosed garbage keeps Bad — the mint attempt refuses.
        assert_eq!(
            repair_step(b"[[tool:zz", 0, &mut s),
            tc::SeqRepair::Bad,
            "an unclosed non-repairable span is not Bad"
        );
        // A hostile verb repairs nothing — `rm` is not a head the
        // envelope may carry (the mutation alphabet stays gated).
        assert_eq!(
            repair_step(b"[[tool:rm tmp:x]]", 0, &mut s),
            tc::SeqRepair::Bad,
            "the hostile verb head repaired"
        );
        // Tagless text is Done — prose verbatim.
        assert_eq!(
            repair_step(b"no tags here", 0, &mut s),
            tc::SeqRepair::Done,
            "a tagless text is not Done"
        );
        // A clean span NEVER sees the ladder — zero drift on the
        // well-formed path (repaired=None is the proof).
        match repair_step(b"[[tool:df]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Df(tc::NsSel::Both));
                assert_eq!(repaired, None, "a clean span was rewritten");
            }
            _ => panic!("a clean span failed"),
        }
        // Prose before the span is preserved — the walk starts at
        // the envelope, same as the raw stepper's first-tag-wins.
        match repair_step(b"say [[tool:LS tmp:]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Ls(tc::NsSel::Tmpfs));
                assert_eq!(repaired, Some((b"LS".as_slice(), "ls", false)));
            }
            _ => panic!("a prefixed drifted span refused"),
        }
    }

    /// (iv) The `-ish` envelope — the drifted opener shapes reach
    /// the ladder (whitespace inside `[[`..`tool`..`:`, a
    /// case-folded `TOOL`), while a non-tool `[[ x:` stays
    /// prose-invisible exactly as the raw walk treats it.
    #[test]
    fn ish_envelope_reach() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        // Whitespace-drifted opener: `[[ tool:` reaches the ladder.
        match repair_step(b"[[ tool:ls ]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Ls(tc::NsSel::Both));
                assert_eq!(repaired, Some((b"ls".as_slice(), "ls", false)));
            }
            _ => panic!("the `[[ tool:` drift never reached the ladder"),
        }
        // Case-folded envelope head: `[[TOOL:` drifts the same way.
        match repair_step(b"[[TOOL:df]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Df(tc::NsSel::Both));
                assert_eq!(repaired, Some((b"df".as_slice(), "df", false)));
            }
            _ => panic!("the `[[TOOL:` drift never reached the ladder"),
        }
        // A non-tool `[[ x:` is prose-invisible — the ladder never
        // claims a span that isn't the tool envelope.
        assert_eq!(
            repair_step(b"[[ x:ls ]]", 0, &mut s),
            tc::SeqRepair::Done,
            "a non-tool envelope reached the ladder"
        );
        // A drifted-failed envelope never blocks a later strict tag
        // — the scan continues past its `[[` exactly like the raw
        // walk's `[[tool:`-only census would.
        match repair_step(b"[[ tool:zz ]] [[tool:df]]", 0, &mut s) {
            tc::SeqRepair::Call {
                call, repaired, ..
            } => {
                assert_eq!(call, tc::ToolCall::Df(tc::NsSel::Both));
                assert_eq!(repaired, None);
            }
            _ => panic!("a failed drifted envelope blocked the strict tag"),
        }
    }

    /// (v) Seq-internal repair — a drifted span inside a multi-call
    /// run repairs per-span (the G.18 walk verbatim): the first tag
    /// executes clean, the second lands via the ladder, `next`
    /// carries the walk past both, and a mid-run failure keeps the
    /// `Bad` posture at its position.
    #[test]
    fn seq_internal_repair() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        let multi = b"[[tool:mem]] [[tool:memseach|pie]] [[tool:df]]" as &[u8];
        let tc::SeqRepair::Call {
            next: n1,
            call: c1,
            repaired: r1,
        } = repair_step(multi, 0, &mut s)
        else {
            panic!("seq step 1 did not land the clean call")
        };
        assert_eq!(c1, tc::ToolCall::Mem);
        assert_eq!(r1, None, "a clean seq span was rewritten");
        let tc::SeqRepair::Call {
            next: n2,
            call: c2,
            repaired: r2,
        } = repair_step(multi, n1, &mut s)
        else {
            panic!("seq step 2 did not land the repaired call")
        };
        assert_eq!(c2, tc::ToolCall::MemSearch { pat: "pie" });
        assert_eq!(r2, Some((b"memseach".as_slice(), "memsearch", false)));
        let tc::SeqRepair::Call {
            next: n3,
            call: c3,
            repaired: r3,
        } = repair_step(multi, n2, &mut s)
        else {
            panic!("seq step 3 did not land the clean call")
        };
        assert_eq!(c3, tc::ToolCall::Df(tc::NsSel::Both));
        assert_eq!(r3, None);
        assert_eq!(
            repair_step(multi, n3, &mut s),
            tc::SeqRepair::Done,
            "the seq walk did not end Done"
        );
        // A mid-run failure keeps the Bad posture verbatim — a
        // non-repairable span stops the run at its position.
        let bad = b"[[tool:mem]] [[tool:zx]] [[tool:df]]" as &[u8];
        let tc::SeqRepair::Call { next: nb, .. } = repair_step(bad, 0, &mut s)
        else {
            panic!("seq step 1 did not land")
        };
        assert_eq!(
            repair_step(bad, nb, &mut s),
            tc::SeqRepair::Bad,
            "a non-repairable mid-run span is not Bad"
        );
    }

    /// (vi) Gate order is the invariant — the repair's candidate
    /// rides the IDENTICAL census the gate consults: `rum` can
    /// never head a run line itself (not in TOOL_RUN_VERBS), the
    /// snapped `run` head sees `touch`'s membership verbatim, and a
    /// repaired line's `$(`-span stays the gate's own verdict — an
    /// unclosed subst refuses `run: unclosed-subst` exactly as a
    /// first-try line would.
    #[test]
    fn gate_order_is_identical() {
        use crate::assist_toolcall as tc;

        // `rum` is not a mutation verb — the envelope head can only
        // reach `run` via the snap, and the LINE's head census is
        // the gate's own.
        assert!(
            !tc::run_verb_ok("rum"),
            "the raw drift verb entered the mutation alphabet"
        );
        assert!(!tc::run_verb_ok("run"), "run heads a run line");
        assert!(tc::run_verb_ok("touch"), "touch left the alphabet");
        // A repaired `run` line's `$(` census is identical — the
        // ladder rewrites the envelope, never the line's bytes.
        assert!(
            !tc::run_line_ok("rm tmp:x $(cat"),
            "an unclosed subst slipped the census on the repair path"
        );
        assert!(
            tc::run_line_ok("touch tmp:x $(memsearch y)"),
            "the subst census refused a read-verb inner"
        );
        assert!(
            !tc::run_line_ok("rm tmp:x ; kill 9"),
            "a hostile chain segment slipped the union census"
        );
        // The repaired Call flows through the SAME match — the
        // source pin: `match call` dispatch sits AFTER
        // `parse_seq_repair` inside the same `'seq` iteration, and
        // `Run { line }` still routes `run_verb_ok` → gate.
        let tl = flat(top_fn_body(&read_anchor(URT), "pub fn tool_loop"));
        assert_in_order(
            &tl,
            &[
                "tc::parse_seq_repair(cur,at,&mutrbuf)",
                "tc::SeqRepair::Call{",
                "next,",
                "call,",
                "repaired,",
                "tc::ToolCall::Confirm{..}=>{",
                "tc::ToolCall::Run{line}=>{",
                "tc::run_verb_ok(verb)",
                "tc::run_line_ok(line)",
                "gate.propose(",
                "_=>exec(&call,res_buf)",
            ],
        );
        // The repair disclosure sits INSIDE the Call arm — the
        // `repaired:` note lands before the call's own row, and
        // TOOL_REPAIR marks COM1 grep-friendly.
        assert_in_order(
            &tl,
            &[
                "ifletSome((rfrom,rto,rclosed))=repaired{",
                "\"TOOL_REPAIR\"",
                "sink(b\"\\nrepaired:\");",
                "\"→\".as_bytes()",
                "ifseq>=tc::MULTI_MAX{",
            ],
        );
    }

    /// (vii) The one-attempt bound + the fail-closed shape — the
    /// stepper's source pins: ONE `repair_candidate` call per span
    /// (the loop rescans ENVELOPES, never re-repairs a candidate),
    /// the candidate re-parses through the same `parse_inner`, and
    /// the raw grammar fns stand byte-verbatim (zero wire-shape
    /// change — repair is upstream canonicalization only).
    #[test]
    fn single_attempt_and_wire_shape() {
        let src = read_anchor(TOOLCALL);
        let body = flat(top_fn_body(&src, "pub fn parse_seq_repair"));
        // Exactly one ladder call per span — the candidate parses
        // or the posture stands; there is no cascade.
        assert_eq!(
            body.matches("repair_candidate(raw_inner,&mutstage)")
                .count(),
            1,
            "the ladder ran more than once per span"
        );
        // The candidate verdict is the same parse the wire owns —
        // `parse_inner` runs on the committed `scratch` bytes on
        // the return path (the walk proves the candidate on a
        // fn-local stage, then the commit + re-parse happen once).
        assert_in_order(
            &body,
            &[
                "ifletToolParse::Call(_)=parse_inner(&stage[..clen]){",
                "scratch[..clen].copy_from_slice(&stage[..clen]);",
                "matchparse_inner(&scratch[..clen]){",
                "ToolParse::Prose=>SeqRepair::Bad,",
            ],
        );
        // The drifted-skip rescans envelopes — never the ladder.
        assert!(
            body.contains("scan_from=open+1"),
            "the drifted-skip rescan moved"
        );
        // Zero wire-shape change: the parse path's own fns stand —
        // same signatures, same consts (the grammar census below
        // re-derives on the production consts).
        let f = flat(&src);
        for m in [
            "fnfind_tag(text:&[u8])->Option<(usize,usize)>{",
            "fnsplit_verb_arg(inner:&str)->Option<(&str,Option<&str>)>{",
            "fnparse_inner(inner:&[u8])->ToolParse<'_>{",
            "pubfnparse_emission(text:&[u8])->(usize,ToolParse<'_>){",
            "pubfnparse_seq_at(text:&[u8],from:usize)->SeqStep<'_>{",
            "pubfnparse_seq_repair<'a>(",
            "text:&'a[u8],",
            "from:usize,",
            "scratch:&'amut[u8],",
            "->SeqRepair<'a>{",
            // Re-aim (g21): edit joined the snap alphabet (19).
            // Re-aim (g22): script joined the snap alphabet (20).
            "pubconstTOOL_REPAIR_SNAP:[&str;20]=[",
            "\"run\",\"confirm\",",
        ] {
            assert!(f.contains(m), "wire/repair shape moved: {m}");
        }
        // The ladder's own fn shapes pin the arm order — trim →
        // fold → snap (membership-first, ties veto) → verbatim tail
        // into the loop-local stage.
        let cand = flat(top_fn_body(&src, "fn repair_candidate"));
        assert_in_order(
            &cand,
            &[
                "TOOL_TAG_CLOSE||w==b\"[[\"",
                "inner.split_first()",
                "inner.split_last()",
                "b.is_ascii_alphabetic()",
                "to_ascii_lowercase",
                "TOOL_REPAIR_SNAP",
                "repair_snap_verb(&head[..hlen])?",
                "clen>stage.len()||clen>TOOL_TAG_INNER_MAX",
                "stage[..member.len()]",
                "stage[member.len()..clen]",
            ],
        );
        // The snap is membership-first, tie-vetoed.
        let snap = flat(top_fn_body(&src, "fn repair_snap_verb"));
        assert_in_order(
            &snap,
            &[
                "within_one_edit(head,m.as_bytes())",
                "ifhit.is_some(){",
                "returnNone;",
                "hit=Some(m);",
            ],
        );
        // `within_one_edit` bounds the probe at ≤1 edit — ins/del/
        // sub only, no transposition arm.
        let lev = flat(top_fn_body(&src, "fn within_one_edit"));
        for m in [
            "a.len().abs_diff(b.len())",
            "skips+=1;",
            "ifskips>1{",
            "returnfalse;",
            "diffs<=1",
        ] {
            assert!(lev.contains(m), "the distance bound moved: {m}");
        }
        // The assistant domain stays blind — repair is client-side
        // canonicalization; no new vocabulary crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in ["SeqRepair", "parse_seq_repair", "TOOL_REPAIR", "repair"] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained repair awareness: {gone}"
            );
        }
    }

    /// (viii) The ask legs pin the console-less repair discipline:
    /// the seven SCRIPT_REPAIR_* consts, legs t36..t42 in order
    /// AFTER t35 and BEFORE the save, and the emitted= aggregate
    /// over all forty-two.
    #[test]
    fn ask_repair_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_REPAIR_FOLD",
            "SCRIPT_REPAIR_SNAP",
            "SCRIPT_REPAIR_RUN",
            "SCRIPT_REPAIR_DIST2",
            "SCRIPT_REPAIR_TIE",
            "SCRIPT_REPAIR_OPEN",
            "SCRIPT_REPAIR_SEQ",
            "[[tool:LS tmp:]]",
            "[[tool:memseach|pie]]",
            "[[tool:rum touch tmp:askpad]]",
            "[[tool:zx tmp:x]]",
            "[[tool:xs]]",
            "[[tool:cat tmp:assist_mem_notes",
            "[[tool:mem]] [[tool:memseach|pie]]",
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
                "SCRIPT_SUBST_MEMSEARCH,false,\"t35\"",
                "SCRIPT_REPAIR_FOLD,false,\"t36\"",
                "SCRIPT_REPAIR_SNAP,false,\"t37\"",
                "SCRIPT_REPAIR_RUN,false,\"t38\"",
                "SCRIPT_REPAIR_DIST2,false,\"t39\"",
                "SCRIPT_REPAIR_TIE,false,\"t40\"",
                "SCRIPT_REPAIR_OPEN,false,\"t41\"",
                "SCRIPT_REPAIR_SEQ,false,\"t42\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n36+n37+n38+n39+n40+n41+n42"),
            "emitted= aggregate dropped the repair legs"
        );
    }

    /// (ix) The conformance census stays 49 — the repair extension
    /// lands INSIDE `c_tool_tag_grammar` (the convention the G.15
    /// observation wave set: extensions inside the existing legs).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "parse_seq_repair",
            "SeqRepair::Call",
            "SeqRepair::Bad",
            "SeqRepair::Done",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (x) The `| g20 |` row lands at `## U-ledger` END; the report
    /// + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| g20 |")
                // Re-aim (a-shared-corr): the corrective lane's row may end.
                || last.starts_with("| a-shared-corr |")
                // Re-aim (audit-vfs-1): the vfs-provider audit row may end.
                || last.starts_with("| audit-vfs-1 |")
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last.starts_with("| a-vfs-corr |")
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |")
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |")
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |")
                    || last.starts_with("| U33 |")  // Re-aim (u33): the arith lane lands at END
                    || last.starts_with("| audit-evid-1 |")
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |")
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |")
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| g22-rev-1 |")  || last.starts_with("| g22-r1-corr |") /* Re-aim (g22-r1-corr) */
                    || last.starts_with("| a-evid-corr |")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || last.starts_with("| a-fp-corr |")
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || last.starts_with("| fp-rev-1 |") || last.starts_with("| shell-rev-1 |") /* Re-aim (shell-rev-1) */
                    || last.starts_with("| evid-rev-1 |")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| a-shell-corr |")
                    || last.starts_with("| evid-r1-corr |")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || last.starts_with("| a-vfs2-corr |")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.starts_with("| vfs2-rev-1 |")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || last.starts_with("| audit-init-1 |")
                                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        || last.starts_with("| a-vfs3-corr |")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.starts_with("| a-init-corr |")
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-r1-corr |"),
            "the last U-ledger row is not | g20 |: {last}"
        );
        // Re-aim (a-shared-corr): the content census targets this
        // lane's own row — a successor row may sit at END.
        let mine = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| g20 |"))
            .expect("g20 row missing");
        for m in [
            "ai/g20-toolrepair",
            "g20:",
            "repair",
            "TOOL_REPAIR_SNAP",
            "run-ai-g20-tcg",
            "g20.cmd.txt",
            "r_g20",
            "docs/g20.md",
        ] {
            assert!(mine.contains(m), "| g20 | row missing {m}");
        }
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g20.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "TOOL_REPAIR_SNAP",
            "repaired:",
            "confirm-required",
            "bad tool at",
            "rum",
            "memseach",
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
            "g20_repair_fold",
            "g20_repair_snap",
            "g20_repair_gate",
            "g20_repair_tie",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (xi) The runner pins the TCG session verbatim — the ask
    /// legs' tag strings, the shell's raw-emitter probes, the
    /// repaired→confirm→approve chain, and the refusal-posture
    /// greps all live in `tools/run-ai-g20-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-ai-g20-tcg.sh",
            "g20.cmd.txt",
            "repaired: LS→ls",
            "repaired: memseach→memsearch",
            "repaired: rum→run",
            "repaired: cat]]",
            "[ASK] t36 emitted=",
            "[ASK] t42 emitted=",
            "toolseq [[tool:LS tmp:]]",
            "toolseq [[tool:rum rm tmp:assist_mem_s1]]",
            "toolseq [[tool:zx tmp:x]]",
            "TOOL_CONFIRM proposed=",
            "printf 'y\\n' >&8",
            "refused confirm-required",
            "scan_nth_chain \"G20\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xii) `pub mod r_g20;` is the LAST module of lib.rs.
    #[test]
    fn lib_mod_last() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        // Re-aim (a-shared-corr): the corrective lane's mod may sit at END.
        assert!(
            last == Some("pub mod r_g20;")
                || last == Some("pub mod r_shared_corr;")
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last == Some("pub mod r_shared_rev1;")
                || last == Some("pub mod r_vfs_audit1;")
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last == Some("pub mod r_vfs_corr1;")
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last == Some("pub mod r_vfs_rev1;")
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last == Some("pub mod r_u29;")

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last == Some("pub mod r_u30;")
                    || last == Some(                    // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;")  // Re-aim (u33): r_u33 lands last
                    || last == Some("pub mod r_evid1;")
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last == Some("pub mod r_fp1;")
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last == Some("pub mod r_g21;")
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last == Some("pub mod r_g22;") || last == Some("pub mod r_g22_rev1;")  || last == Some("pub mod r_g22_r1_corr;") /* Re-aim (g22-r1-corr) */
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_shell_rev1;") || last == Some("pub mod r_init_corr1;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last == Some("pub mod r_vfs3_corr;")
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last == Some("pub mod r_vfs3_rev1;")
                    || last == Some("pub mod r_evid_corr;")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last == Some("pub mod r_fp1_corr;")
                    || last == Some("pub mod r_evid_rev1;")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last == Some("pub mod r_shell_corr;")
                    || last == Some("pub mod r_evid_r1_corr;")
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last == Some("pub mod r_vfs2_corr;")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
                    || last == Some("pub mod r_init_audit1;")
                    || last == Some("pub mod r_vfs2_rev1;")
                    // Re-aim (a-init-corr): the init corrective lane lands at END.
                                        || last == Some("pub mod r_init_corr1;")
                                        // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last == Some("pub mod r_vfs3_rev1;")
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                || last == Some("pub mod r_init_rev1;")
                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22;")
                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u30;")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_rev1;")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_r1_corr;")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u33;")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u31;")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_init_r1_corr;"),
            "the last module is not r_g20 or a successor (found: {last:?})"
        );
        // And it sits after the g19 lane's module.
        let prior = lib
            .rfind("pub mod r_g19;")
            .expect("r_g19 mod missing");
        let mine = lib
            .rfind("pub mod r_g20;")
            .expect("r_g20 mod missing");
        assert!(prior < mine);
    }

    /// (xiii) Re-aims at equal-or-greater: every last-mod and
    /// SUCCESSORS whitelist this lane trips admits
    /// `pub mod r_g20;` (each carrying its `Re-aim (g20)`
    /// marker), the last-row gates admit `| g20`, the
    /// SUCCESSORS-size census grew +1 again, and the merged-truth
    /// LoC cells re-derived at this head land in r_urt_audit1
    /// verbatim.
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS arrays + last-mod disjunctions — every file
        // whose gate this lane's lib.rs END mod trips must admit
        // `pub mod r_g20;` (r_s_audit2 carries no last-mod gate —
        // the audit lane doesn't gate on mod order).
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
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
                s.contains("\"pub mod r_g20;\""),
                "{f} last-mod/SUCCESSORS whitelist missing this lane's mod"
            );
            assert!(
                s.contains("Re-aim (g20)"),
                "{f} missing the Re-aim (g20) marker"
            );
        }
        // The last-row ledger gates this row trips admit `| g20`
        // (r_u23/r_u26 filter rows to `| U` — a `| g20` row can
        // never land in their census; no admission needed there).
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| g20") || s.contains("\"| g\""),
                "{f} last-row whitelist missing the | g20 admission"
            );
        }
        // r_s_audit2's last-row gate is a `contains("| g20 |")`
        // disjunct (not a `"-quoted` needle).
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| g20 |\")"),
            "r_s_audit2 last-row whitelist missing the | g20 admission"
        );
        // The SUCCESSORS-size census table re-derived +1 — every
        // counted mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in [70usize, 63, 61, 58, 57, 54, 64, 66, 53] {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (g20): every union grew +1 vs g19's table.
        // Re-aim (merged): every union grew +2 vs g19's table.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(c1.contains("[70usize, 63, 61, 58, 57, 54, 64, 66, 53]"));
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(ua.contains("Re-aim (g20)"), "r_urt_audit1 missing Re-aim (g20)");
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        assert!(real_toolcall > 2665 && real_astool > 1604 && real_ask > 664);
        for (cell, n) in [
            (format!("(TOOLCALL, {real_toolcall}usize)"), real_toolcall),
            (format!("(ASTOOL, {real_astool})"), real_astool),
            (format!("(ASK, {real_ask})"), real_ask),
        ] {
            assert!(
                ua.contains(&cell),
                "r_urt_audit1 census cells not re-derived ({cell} absent)"
            );
        }
    }

    /// (xiv) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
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
            (246, 147_854, 570, 135), // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,824 -> 147,854
            "kernel/src recount drifted off merged truth"
        );
    }
}
