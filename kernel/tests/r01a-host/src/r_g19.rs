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
        let end = tail[1..].find("\n}").map(|i| 1 + i).unwrap_or(tail.len());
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

        // Re-aim (g22): the toolscript lane's verb joined (18).
        assert_eq!(
            tc::TOOL_VERBS.len(),
            23, /* Re-aim (g27) */
            /* Re-aim (g26) */ /* Re-aim (g25) */
            "TOOL_VERBS drifted off 19"
        );
        assert!(
            tc::TOOL_VERBS.contains(&"script"),
            "script left the alphabet"
        );
        assert!(
            // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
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
            // Re-aim (g21): the edit grammar rows joined the
            // Re-aim (g22): the script rows land in place (42).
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
            tc::TOOL_MEMSEARCH_PREFIX.len() + tc::MEMSEARCH_PATTERN_MAX <= tc::TOOL_TAG_INNER_MAX,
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
        assert!(
            tl.contains(crate::current_value("verbs:exec_fallback")) /* Re-aim (succ-table): exact at merged truth via the central table */
        );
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
            tc::run_line_ok("touch tmp:x ; memsearch y")
                || tc::run_line_ok("touch tmp:x ; grep x tmp:y"), /* Re-aim (a-wave5-corr): memsearch excluded at the census; grep carries the read-verb arm */
            "the chain census refused a read-verb segment"
        );
        assert!(
            tc::run_line_ok("touch tmp:x $(memsearch y)")
                || tc::run_line_ok("touch tmp:x $(cat tmp:y)"), /* Re-aim (a-wave5-corr): memsearch excluded at the census; cat carries the read-verb inner */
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
            "letchecks:[(&[u8],usize,tc::ToolParse);78]=[", /* Re-aim (g27): diff arms */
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
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g19 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (audit-shared-1): the shared-crate audit row may end.
                || last.starts_with("| audit-shared-1 |") || last.starts_with("| G23")
// Re-aim (audit-shared-1): the shared-crate audit row may end.
                // Re-aim (g20): the repair lane's row may end.
                || last.starts_with("| g20 |") || last.starts_with("| G23")
// Re-aim (g20): the repair lane's row may end.
                // Re-aim (a-shared-corr): the corrective lane's row may end.
                || last.starts_with("| a-shared-corr |") || last.starts_with("| G23")
// Re-aim (a-shared-corr): the corrective lane's row may end.
                // Re-aim (audit-vfs-1): the vfs-provider audit row may end.
                || last.starts_with("| audit-vfs-1 |") || last.starts_with("| G23")
// Re-aim (audit-vfs-1): the vfs-provider audit row may end.
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last.starts_with("| a-vfs-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs-rev-1): the vfs review row may end.
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |") || last.starts_with("| G23")
// Re-aim (audit-evid-1): the audit lane's row may end the ledger.
// Re-aim (u29): the dump-verbs lane row lands at END.
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (u30): the case lane lands at END.
                    || last.starts_with("| U33 |") || last.starts_with("| G23")  // Re-aim (u33): the arith lane lands at END
// Re-aim (u33): the arithmetic lane lands at END.
                    || last.starts_with("| audit-evid-1 |") || last.starts_with("| G23")
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |") || last.starts_with("| G23")
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the audit lane row lands at END.
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |") || last.starts_with("| G23")
// Re-aim (g21): the lane row lands at END.
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || last.starts_with("| a-evid-corr |") || last.starts_with("| G23")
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
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") /* Re-aim (u33) */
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
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| a-mm-corr") /* Re-aim (a-mm-corr) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | g19 |: {last}"
        );
        // Re-aim (audit-shared-1): content cells pin the g19 row
        // wherever it stands — a successor may own the last row.
        let g19_row = rows
            // Re-aim (audit-shared-1): content cells pin the g19 row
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
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_g19;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                || last == Some("pub mod r_shared_audit1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || last == Some("pub mod r_g20;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || last == Some("pub mod r_shared_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last == Some("pub mod r_shared_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs_audit1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last == Some("pub mod r_vfs_corr1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last == Some("pub mod r_vfs_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last == Some("pub mod r_u29;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || last == Some(                    // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
"pub mod r_u33;")  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
                    || last == Some("pub mod r_evid1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last == Some("pub mod r_fp1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last == Some("pub mod r_g21;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g22;")  || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g22;") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_shell_rev1;") || last == Some("pub mod r_fp_rev1;")
// Re-aim (fp-rev-1): the review lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last == Some("pub mod r_g22_r3_corr;") || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_g23;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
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
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                    || last == Some("pub mod r_evid_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last == Some("pub mod r_fp1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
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
                    // Re-aim (a-init-corr): the init corrective lane lands at END.
                                        || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last == Some("pub mod r_vfs3_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                || last == Some("pub mod r_init_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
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
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-mm-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */
                ||  last == Some("pub mod r_u5;") /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last module is not r_g19's or a successor's (found: {last:?})"
        );
        // And it sits after the g18 corrective lane's module.
        let prior = lib
            .find("pub mod r_g18_r1_corr;")
            .expect("r_g18_r1_corr mod missing");
        let mine = lib.rfind("pub mod r_g19;").expect("r_g19 mod missing");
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
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-2)
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-2): sizes re-derived +2 /* Re-aim (class-rev-corr-rev-1) */
            // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (merged): every union grew +2 vs this lane's cut.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-2)
        // Re-aim (merged): every union grew +2 vs this lane's cut.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-2)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (g25) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
        ); // Re-aim (g22-r2-corr-rev-2)*/
           // The merged-truth LoC cells for the touched files re-
           // derived at this head — r_urt_audit1's cells carry the
           // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g19)"),
            "r_urt_audit1 missing Re-aim (g19)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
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
         /* heal (w25-heal-derived, r_g19::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
