//! Track G.19 (ai/g19-memsearch): `memsearch` — on-demand recall
//! over the assistant's persistent-memory namespace. G.14's
//! `[memory]` inject block is budget-evicted (whole-record eviction
//! is load-bearing — G18-REV-1-CORRECTIVE N6), so once a memory
//! scrolls off the inject budget the model can never see it again;
//! `memsearch` is the pull path. `[[tool:memsearch|<pattern>]]`
//! searches the caller's own tmpfs `assist_mem_*` namespace — the
//! same files the `write|assist_mem_*` arm mints — matching a
//! literal ASCII substring against dirent NAMES and content LINES
//! alike. Verb #16 of the observation class: never a mutation,
//! never behind `y/n` (same class as `ls`/`grep`), never a `run`
//! head — and admitted wherever the read-only union lives (`$(`
//! inner census, `run` chain census).
//!
//! Shape: the pattern gate refuses typed (`refused bad-pattern` on
//! empty / >MEMSEARCH_PATTERN_MAX=48 / a `*?[` glob byte / a
//! non-printable byte — the exec layer owns the verdict, n-G3-2
//! layering: `memsearch|` parses unconditionally). Rows are
//! `name` (dirent hit) or `name:<leading ≤MEMSEARCH_LINE_MAX=48
//! bytes of the hit line>` — the row names WHERE to `cat`, never
//! the file. The scan is O(8 names × one TOOL_WIN_MAX window):
//! `mem_drain` (the inject census's own door) bounds the dirent
//! census; `read_window` bounds each file. Hits land whole-rows-
//! only inside `MEMSEARCH_RESULT_MAX=192`: a row that can't land
//! stops the scan and `+? more` names the can't-know tail after
//! reclaiming dropped-row space; `mem > filled`, an undecodable
//! name, or a file past the window are can't-know the same way —
//! the count is never fabricated. Zero hits print the explicit
//! `no memory match` row — never silence.
//!
//! Pins: the sixteen-verb census + the G.19 consts verbatim; the
//! pipe-arm parse shape + canonical echo; the exec scan's door
//! order and whole-row gate; observer discipline (no `propose`,
//! no dispatch-mutation arm); the run/subst census admissions and
//! `run memsearch` → `tool-unsupported`; the ask t25..t35 legs +
//! emitted= aggregate; the conformance census 28→31; the runner +
//! sidecar shapes; `| g19 |` at `## U-ledger` END; `pub mod
//! r_g19;` at lib.rs END; the re-aimed whitelists + re-derived
//! census cells; kernel/src merged recount 246/147,624/570/135
//! (this lane touches no kernel/src bytes).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-ai-g19-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g19.cmd.txt";
    const REPORT: &str = "docs/g19.md";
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

    /// (i) The verb census + the named bounds, run on the
    /// PRODUCTION consts (`#[path]`-mounted — never a re-model):
    /// `memsearch` is the sixteenth observation verb and sits OUT
    /// of the nine-verb mutation alphabet; every bound relation
    /// the splice stands on is proven, not asserted.
    #[test]
    fn verb_census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        // Re-aim (g22): the toolscript lane's verb joined (18).
        assert_eq!(tc::TOOL_VERBS.len(), 18, "TOOL_VERBS drifted off 18");
        assert!(tc::TOOL_VERBS.contains(&"script"), "script left the alphabet");
        assert!(
            tc::TOOL_VERBS.contains(&"memsearch"),
            "memsearch left the observation census"
        );
        assert_eq!(tc::TOOL_RUN_VERBS.len(), 9, "TOOL_RUN_VERBS drifted");
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"memsearch"),
            "memsearch entered the mutation alphabet"
        );
        // The named consts verbatim.
        assert_eq!(tc::MEMSEARCH_PATTERN_MAX, 48, "PATTERN_MAX moved");
        assert_eq!(tc::MEMSEARCH_RESULT_MAX, 192, "RESULT_MAX moved");
        assert_eq!(tc::MEMSEARCH_LINE_MAX, 48, "LINE_MAX moved");
        assert_eq!(tc::TOOL_MEMSEARCH_PREFIX, "memsearch|");
        assert_eq!(tc::MEMSEARCH_GLOB_BYTES, b"*?[");
        // The refusal/empty texts pin VERBATIM (raw source — flat
        // would eat the spaces inside the literals).
        let raw = read_anchor(TOOLCALL);
        for m in [
            "b\"refused bad-pattern\"",
            "b\"no memory match\\n\"",
        ] {
            assert!(raw.contains(m), "refusal/empty text moved: `{m}`");
        }
        // Bounds provably upper — the row grammar the result
        // stands on, derived from the consts themselves:
        //   a maximal tag: `memsearch|` + 48B pattern ≤ the inner
        //   bound (the tag always fits the find_tag window).
        assert!(
            tc::TOOL_MEMSEARCH_PREFIX.len() + tc::MEMSEARCH_PATTERN_MAX
                <= tc::TOOL_TAG_INNER_MAX,
            "a maximal memsearch tag outgrew the tag window"
        );
        //   a result row: name ≤32 + ':' + line ≤48 + '\n' = ≤82B
        //   must fit the result bound AND still leave room for the
        //   `+? more\n` can't-know tail after it (90 ≤ 192) — the
        //   bound can always carry ≥1 row + the tail.
        let worst_row = 32usize + 1 + tc::MEMSEARCH_LINE_MAX + 1;
        assert!(
            worst_row + b"+? more\n".len() <= tc::MEMSEARCH_RESULT_MAX,
            "RESULT_MAX can't carry one row + the can't-know tail"
        );
        //   the empty row always fits (17B ≤ 192).
        assert!(
            tc::TOOL_MEMSEARCH_NONE.len() <= tc::MEMSEARCH_RESULT_MAX,
            "the empty row outgrew the result bound"
        );
        //   the result itself never exceeds the splice's
        //   TOOL_RESULT_MAX stage.
        assert!(
            tc::MEMSEARCH_RESULT_MAX <= tc::TOOL_RESULT_MAX,
            "a memsearch result can outgrow the splice stage"
        );
        //   the scan is bounded: ≤8 dirents (the namespace census's
        //   own MEM cap) × one read window each — O(8 × bound).
        assert_eq!(tc::MEM_FILES_MAX, 2, "MEM_FILES_MAX moved");
    }

    /// (ii) The parse arm's shape: `memsearch|` parses like
    /// `write|` — the pipe shape carries the pattern verbatim
    /// (spaces included) and EVERY pattern bound refuses typed at
    /// exec, so the arm returns `Call` unconditionally — the
    /// grammar owns only the shape (n-G3-2 layering). The
    /// canonical echo is `memsearch|<pat>` verbatim.
    #[test]
    fn parse_arm_and_canonical_shape() {
        let f = flat(&read_anchor(TOOLCALL));
        // The variant and its arm.
        assert!(f.contains("MemSearch{pat:&'astr}"), "variant moved");
        assert_in_order(
            &f,
            &[
                "ifletSome(rest)=inner.strip_prefix(TOOL_MEMSEARCH_PREFIX){",
                "returnToolParse::Call(ToolCall::MemSearch{pat:rest});",
                // The single-token rule still follows — non-pipe
                // shapes (`memsearch`, `memsearch pie`) fall to
                // split_verb_arg and stay Prose.
                "split_verb_arg(inner)",
            ],
        );
        // The arm must land BEFORE the run-line's own census — the
        // `|` in `memsearch|pat` can never be mistaken for a chain
        // connector inside a tag.
        let arm = f.find("TOOL_MEMSEARCH_PREFIX){").expect("arm missing");
        let split = f.find("split_verb_arg(inner)").expect("split missing");
        assert!(arm < split, "the memsearch arm must precede the verb split");
        // Canonical echo — `memsearch|<pat>` verbatim.
        assert_in_order(
            &f,
            &[
                "ToolCall::MemSearch{pat}=>{",
                "push(b\"memsearch|\");",
                "push(pat.as_bytes());",
            ],
        );
    }

    /// (iii) The exec scan's door order: pattern gate → bound →
    /// tmpfs bind → `mem_drain` (the inject census's own door) →
    /// per-name decode → name hit → `read_window` content leg →
    /// per-line match — `+? more` on any can't-know, `no memory
    /// match` on zero, `ExecOut::Ok` always. Every refusal text is
    /// typed and lands after the landed rows.
    #[test]
    fn exec_scan_order_and_doors() {
        let src = read_anchor(URT);
        let body = flat(top_fn_body(&src, "fn exec_memsearch"));
        assert_in_order(
            &body,
            &[
                // The pattern gate leads — every bad shape refuses
                // `refused bad-pattern` before a door opens.
                "pat.is_empty()",
                "pat.len()>tc::MEMSEARCH_PATTERN_MAX",
                "tc::MEMSEARCH_GLOB_BYTES.contains(&b)",
                "tc::TOOL_REFUSED_BAD_PATTERN",
                "ExecOut::RefusedReason(\"bad-pattern\",n)",
                // The bound is the caller's own stage capped at the
                // named const — the splice never reads mid-row.
                "letbound=out.len().min(tc::MEMSEARCH_RESULT_MAX);",
                "vfs_bind(\"tmpfs\")",
                "mem_drain(ep,\"\",&mutnames)",
                // `mem > filled` names unexamined dirents — the
                // can't-know flag, never a fabricated count.
                "letmutunknowable=mem_seen>filledasu64;",
                // Names are substring targets too.
                "name.as_bytes().windows(pat.len()).any(|w|w==pat)",
                // Content leg rides the read arms' own window.
                "read_window(path,false,&mutwindow)",
                "w.more_file",
                "window[..w.got].split(|&b|b==b'\\n')",
                "line.windows(pat.len()).any(|w|w==pat)",
                // Can't-know beats the empty row — `no memory
                // match` only when the scan is provably complete.
                "emit_more_unknowable",
                "tc::TOOL_MEMSEARCH_NONE",
                "ExecOut::Ok(n)",
            ],
        );
        // The whole-row gate — a hit lands only when the full row
        // fits (name + ':' + line-prefix + '\n'), else the scan
        // stops and the tail discloses.
        let hit = flat(top_fn_body(&src, "fn memsearch_hit"));
        for m in [
            "letwant=name.len()+line.map_or(0,|_|1)+take+1;",
            "starts.get_mut(*rowsasusize)",
            "if*n+want>bound{returnfalse;}",
            "*slot=*n;*rows+=1;",
        ] {
            assert!(hit.contains(m), "memsearch_hit shape moved: {m}");
        }
        // The dispatch arm lands inside `exec` — an observer, so it
        // sits with the read arms (never the gate's match).
        let raw = read_anchor(URT);
        assert!(
            raw.contains("tc::ToolCall::MemSearch { pat } => exec_memsearch(pat, out)"),
            "the exec dispatch arm moved"
        );
    }

    /// (iv) Observer discipline — memsearch never proposes, never
    /// confirms, never dispatches a mutation: `tool_loop`'s
    /// run/confirm match carries NO `MemSearch` arm (the call
    /// falls through to `_ => exec` verbatim like every read
    /// verb), and the scan's own body names no gate surface.
    #[test]
    fn observer_never_gated() {
        let src = read_anchor(URT);
        let tl = flat(top_fn_body(&src, "pub fn tool_loop"));
        // The gate match arms name ONLY Confirm and Run — the read
        // class rides `_ => exec(&call, res_buf)` verbatim.
        assert!(tl.contains("tc::ToolCall::Confirm{..}=>{"));
        assert!(tl.contains("tc::ToolCall::Run{line}=>{"));
        assert!(tl.contains("_=>exec(&call,res_buf)"));
        assert!(
            !tl.contains("MemSearch"),
            "tool_loop grew a memsearch arm — the observer must ride the read path"
        );
        // The scan body never touches the confirm machinery.
        let body = top_fn_body(&src, "fn exec_memsearch");
        for gone in ["propose", "TOOL_CONFIRM", "GateVerdict", "dispatch"] {
            assert!(
                !body.contains(gone),
                "exec_memsearch touched the gate/dispatch surface: {gone}"
            );
        }
    }

    /// (v) The run-line census admissions — production calls on
    /// the real gate fns (the union alphabet = mutation verbs ∪
    /// the sixteen observation verbs; the `$(` inner census is
    /// TOOL_VERBS minus `write` plus `echo`):
    ///   * `run memsearch …` — the verb can't head a run line
    ///     (not a mutate verb) → tool-unsupported;
    ///   * `; memsearch x` — a chain segment head in the read
    ///     union admits;
    ///   * `$(memsearch x)` — the subst inner admits;
    ///   * a hostile segment still refuses the whole line
    ///     (`kill` is outside the union entirely).
    #[test]
    fn run_census_admissions() {
        use crate::assist_toolcall as tc;

        assert!(
            !tc::run_verb_ok("memsearch"),
            "memsearch became a run head — the mutation alphabet must refuse it"
        );
        assert!(
            tc::run_line_ok("touch tmp:x ; memsearch y"),
            "the chain census refused a read-verb segment"
        );
        assert!(
            tc::run_line_ok("touch tmp:x $(memsearch y)"),
            "the subst census refused a read-verb inner"
        );
        assert!(
            !tc::run_line_ok("kill 9 ; memsearch y"),
            "a hostile segment head slipped the union census"
        );
        // The inner census keeps `write` out verbatim — the
        // mutation exclusion stands under the new verb.
        assert!(
            !tc::run_line_ok("touch tmp:x $(write tmp:y z)"),
            "write slipped back into the $( inner census"
        );
    }

    /// (vi) The ask legs pin the console-less recall discipline:
    /// the eleven SCRIPT_* consts, legs t25..t35 in order AFTER
    /// t24 and BEFORE the save, and the emitted= aggregate over
    /// all thirty-five.
    #[test]
    fn ask_recall_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_MEMSEARCH_HIT",
            "SCRIPT_MEMSEARCH_NAME",
            "SCRIPT_MEMSEARCH_EMPTY",
            "SCRIPT_MEMSEARCH_GLOB",
            "SCRIPT_MEMSEARCH_NONE",
            "SCRIPT_MEM_FILL",
            "SCRIPT_MEMSEARCH_MORE",
            "SCRIPT_SEQ_MEMSEARCH",
            "SCRIPT_RUN_MEMSEARCH",
            "SCRIPT_CHAIN_MEMSEARCH",
            "SCRIPT_SUBST_MEMSEARCH",
            "[[tool:memsearch|pie]]",
            "[[tool:memsearch|notes]]",
            "[[tool:memsearch|]]",
            "[[tool:memsearch|p*e]]",
            "[[tool:memsearch|xyzzy]]",
            "[[tool:memsearch|a]]",
            "[[tool:memsearch|pie]] [[tool:mem]]",
            "[[tool:run memsearch|pie]]",
            "[[tool:run touch tmp:askpad ; memsearch x]]",
            "[[tool:run touch tmp:askpad $(memsearch x)]]",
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
                "SCRIPT_SEQ_MIXED,false,\"t24\"",
                "SCRIPT_MEMSEARCH_HIT,false,\"t25\"",
                "SCRIPT_MEMSEARCH_NAME,false,\"t26\"",
                "SCRIPT_MEMSEARCH_EMPTY,false,\"t27\"",
                "SCRIPT_MEMSEARCH_GLOB,false,\"t28\"",
                "SCRIPT_MEMSEARCH_NONE,false,\"t29\"",
                "SCRIPT_MEM_FILL,false,\"t30\"",
                "SCRIPT_MEMSEARCH_MORE,false,\"t31\"",
                "SCRIPT_SEQ_MEMSEARCH,false,\"t32\"",
                "SCRIPT_RUN_MEMSEARCH,false,\"t33\"",
                "SCRIPT_CHAIN_MEMSEARCH,false,\"t34\"",
                "SCRIPT_SUBST_MEMSEARCH,false,\"t35\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n25+n26+n27+n28+n29+n30+n31+n32+n33+n34+n35"),
            "emitted= aggregate dropped the memsearch legs"
        );
    }

    /// (vii) The conformance grammar census grew 28→31: the three
    /// memsearch rows (pipe parse, empty-pattern Call, prose
    /// prefix), the canonical echo check, the bounds block, and
    /// the hostile-prose rows.
    #[test]
    fn conformance_census_grew() {
        let f = flat(&read_anchor(CASES));
        for m in [
            // Re-aim (g21): the edit grammar rows joined the
            // census — checks now 38.
            // Re-aim (g22): the script rows land in place (42).
            "letchecks:[(&[u8],usize,tc::ToolParse);42]=[",
            "b\"[[tool:memsearch|pie]]\"",
            "b\"[[tool:memsearch|]]\"",
            "b\"pre[[tool:memsearch|likespie]]\"",
            "tc::ToolParse::Call(tc::ToolCall::MemSearch{pat:\"pie\"})",
            "b\"memsearch|likespie\"",
            "b\"[[tool:memsearch]]\"",
            "b\"[[tool:memsearchpie]]\"",
            "tc::TOOL_VERBS.contains(&\"memsearch\")",
            "tc::TOOL_RUN_VERBS.contains(&\"memsearch\")",
            "tc::TOOL_MEMSEARCH_PREFIX.len()+tc::MEMSEARCH_PATTERN_MAX",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (viii) Zero new wire ops — the claims-free domain stays
    /// blind: no memsearch awareness anywhere in the assistant
    /// domain, and kernel/src is byte-identical (the lane is
    /// userland+shared only).
    #[test]
    fn no_new_wire_surface() {
        let a = read_anchor(ASSISTANT);
        for gone in ["memsearch", "MemSearch", "assist_mem_", "TOOL_MEMSEARCH"] {
            assert!(!a.contains(gone), "domain gained recall awareness: {gone}");
        }
        // The wire contract file carries no memsearch vocabulary.
        let abi = read_anchor("shared/src/assist_contract.rs");
        for gone in ["memsearch", "MemSearch", "MEMSEARCH"] {
            assert!(!abi.contains(gone), "the wire grew a recall op: {gone}");
        }
    }

    /// (ix) The `| g19 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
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
            last.starts_with("| g19 |")
                // Re-aim (audit-shared-1): the shared-crate audit row may end.
                || last.starts_with("| audit-shared-1 |")
                // Re-aim (g20): the repair lane's row may end.
                || last.starts_with("| g20 |")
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
            "the last U-ledger row is not | g19 |: {last}"
        );
        // Re-aim (audit-shared-1): content cells pin the g19 row
        // wherever it stands — a successor may own the last row.
        let g19_row = rows
            .iter()
            .find(|r| r.starts_with("| g19 |"))
            .expect("| g19 | row missing");
        for m in [
            "ai/g19-memsearch",
            "g19:",
            "memsearch",
            "MEMSEARCH_RESULT_MAX",
            "run-ai-g19-tcg",
            "g19.cmd.txt",
            "r_g19",
            "docs/g19.md",
        ] {
            assert!(g19_row.contains(m), "| g19 | row missing {m}");
        }
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g19.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "memsearch",
            "MEMSEARCH_PATTERN_MAX",
            "MEMSEARCH_RESULT_MAX",
            "MEMSEARCH_LINE_MAX",
            "bad-pattern",
            "no memory match",
            "+? more",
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
            "g19_ask_memsearch_calls",
            "g19_bad_pattern",
            "g19_more_tail",
            "g19_no_match",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (x) The runner pins the TCG session verbatim — the ask
    /// legs' tag strings, the shell's plant/approve/post-rm legs,
    /// the census-admission evidence, and the can't-know/empty
    /// row greps all live in `tools/run-ai-g19-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-ai-g19-tcg.sh",
            "g19.cmd.txt",
            "[[tool:memsearch|pie]]",
            "[[tool:memsearch|notes]]",
            "[[tool:memsearch|]]",
            "[[tool:memsearch|p*e]]",
            "[[tool:memsearch|xyzzy]]",
            "[[tool:memsearch|a]]",
            "[[tool:run memsearch|pie]]",
            "[[tool:run touch tmp:askpad ; memsearch x]]",
            "\\$(memsearch x)",
            "assist_mem_notes:beep likes pie",
            "+? more",
            "no memory match",
            "refused bad-pattern",
            "verb not allowed",
            "write tmp:assist_mem_s1 pie",
            "toolseq [[tool:memsearch|pie]] [[tool:run rm tmp:assist_mem_s1]]",
            "toolseq [[tool:run memsearch|pie]]",
            "printf 'y\\n' >&8",
            "[ASK] t25 emitted=",
            "[ASK] t35 emitted=",
            "TOOL_CONFIRM proposed=",
            "scan_nth_chain \"G19\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xi) `pub mod r_g19;` is the LAST module of lib.rs.
    #[test]
    fn lib_mod_last() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_g19;")
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || last == Some("pub mod r_shared_audit1;")
                // Re-aim (g20): the repair lane's mod lands at END.
                || last == Some("pub mod r_g20;")
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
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
            "the last module is not r_g19's or a successor's (found: {last:?})"
        );
        // And it sits after the g18 corrective lane's module.
        let prior = lib
            .find("pub mod r_g18_r1_corr;")
            .expect("r_g18_r1_corr mod missing");
        let mine = lib
            .rfind("pub mod r_g19;")
            .expect("r_g19 mod missing");
        assert!(prior < mine);
    }

    /// (xii) Re-aims at equal-or-greater: every last-mod and
    /// SUCCESSORS whitelist this lane trips admits
    /// `pub mod r_g19;` (each carrying its `Re-aim (g19)`
    /// marker), the last-row gates admit `| g19`, and the
    /// merged-truth census cells re-derived at this head land in
    /// r_urt_audit1 verbatim.
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS arrays + last-mod disjunctions — every file
        // must admit this lane's mod.
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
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
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g19;\""),
                "{f} last-mod/SUCCESSORS whitelist missing this lane's mod"
            );
            assert!(
                s.contains("Re-aim (g19)"),
                "{f} missing the Re-aim (g19) marker"
            );
        }
        // The last-row ledger gates this row trips admit `| g19`
        // (r_u23/r_u26 filter rows to `| U` — a `| g19` row can
        // never land in their census; no admission needed there).
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| g19") || s.contains("\"| g\""),
                "{f} last-row whitelist missing the | g19 admission"
            );
        }
        // The SUCCESSORS-size census table re-derived +1 — every
        // counted mod list grew by one.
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
        // Re-aim (merged): every union grew +2 vs this lane's cut.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(c1.contains("[70usize, 63, 61, 58, 57, 54, 64, 66, 53]"));
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(ua.contains("Re-aim (g19)"), "r_urt_audit1 missing Re-aim (g19)");
        let real_toolcall =
            read_anchor(URT).lines().count();
        let real_astool =
            read_anchor(TOOLCALL).lines().count();
        let real_ask =
            read_anchor(ASK).lines().count();
        assert!(real_toolcall > 2480 && real_astool > 1426 && real_ask > 576);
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

    /// (xiii) kernel/src recount cell — merged truth carried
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
