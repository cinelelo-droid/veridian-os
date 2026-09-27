//! `r_shellverbs_rev1` — the shellverbs-rev-1 REVIEW pins.
//!
//! `docs/reviews/REVIEW-SHELLVERBS-1.md` — adversarial review of the
//! seven un-reviewed verb lanes (g25 sysinfo, u37 diffcmp, u38 sed,
//! g26 search, u39 textreshape, u40 pipeutils, g27 diff) plus
//! a-wave5-corr, merged at `3adada79`/`f8e040a5`/`5c1b0d04`/
//! `bc9f9239`/`aefdc451`/`93af707f`/`1704cfae`/`8da2f1eb`. Verdict
//! REVISE — 0c/0M/2m/1n: the RO dispatch architecture verifies
//! fail-closed end to end, the `[[tool:]]` verbs are genuinely
//! read-only door-side, R-U-4 and the frozen manifest are intact,
//! and all seven pin modules are substantive — but two unchecked-
//! arithmetic defects survive in the u40 verb bodies:
//!
//!   F-SV1-1 (m) `cmd_mktemp`: `(base >> (4 * (xrun - 1 - k)))`
//!               shift overflow — `xrun ∈ [1,32]` (template ≤
//!               VFS_NAME_CAP) admits shift amounts ≤124 ≥64 →
//!               debug panic / release masked-shift name
//!               degradation. Reach: `mktemp <17+X>`.
//!   F-SV1-2 (m) `cmd_split`: `(nl + per - 1) / per` add overflow —
//!               `per` parses any `u64 ≥ 1` while `nl ≤ 256` →
//!               `split -l u64::MAX tmp:f` panics debug / wraps to
//!               `chunks=0` → `wrote 0 chunks` in release.
//!   F-SV1-3 (n) consent/dispatch asymmetry: sed + the 11 u39/u40
//!               read-side streams consent `read-only` then refuse
//!               `script: read-only` — deliberate fail-closed,
//!               pinned; consent semantically over-promises.
//!
//! Review pins are needle-shaped on CURRENT source: F-1/F-2 pin the
//! buggy expressions verbatim so a corrective that replaces them
//! must re-aim this module (equal-or-stronger, marked).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const RT_TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const RT_LIB: &str = "userland_rt/src/lib.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const REPORT: &str = "docs/reviews/REVIEW-SHELLVERBS-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/shellverbs-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[start..].to_string()
    }

    /// The RO gate machinery is present end to end: the armed flag,
    /// the Drop-restoring guard, the single RO entry point, the
    /// dispatch-stage refusal, and the assign pre-check.
    #[test]
    fn ro_gate_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "staticmutSCRIPT_RO:bool",
            "structScriptRoGuard",
            "fnexec_script_ro(",
            "ScriptRoGuard::arm()",
            "tc::script_ro_stage_ok(",
            "\"script\",\":read-only\"",
            "u19_assign_shape(",
        ] {
            assert!(f.contains(needle), "RO gate missing {needle}");
        }
        // The assign pre-check runs only under SCRIPT_CAP && SCRIPT_RO.
        assert!(
            f.contains("ifunsafe{SCRIPT_CAP&&SCRIPT_RO}"),
            "assign pre-check lost its SCRIPT_RO predicate"
        );
        // The ask-side confirm path: Mutating scripts must pass the
        // confirm gate; the console-less client refuses typed.
        let ask = flat(&read_anchor(ASK));
        assert!(
            ask.contains("confirm-required"),
            "ask side lost its console-less confirm refusal"
        );
    }

    /// The RO verb table is exactly 46 entries and carries the
    /// expected membership/non-membership classes — nothing
    /// mutating is inside it, and the known deliberately-excluded
    /// read-only verbs stay out (fail-closed).
    #[test]
    fn ro_verb_table_classification() {
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("SCRIPT_RO_VERBS:[&str;46]"),
            "RO table resized or retyped"
        );
        let seg = &f[f.find("SCRIPT_RO_VERBS:[&str;46]").unwrap()
            ..f.find("pubfnscript_ro_stage_ok").unwrap()];
        // Members the review confirmed safe (tail-gated where needed).
        for m in [
            "\"echo\"", "\"history\"", "\"trap\"", "\"xargs\"",
            "\"set\"", "\"export\"", "\"diff\"", "\"cmp\"", "\"grep\"",
            "\"ls\"", "\"cat\"",
        ] {
            assert!(seg.contains(m), "expected RO member {m} absent");
        }
        // Mutating / interactive / control heads absent by
        // construction — presence here would be a silent mutating
        // admit under a read-only consent.
        for m in [
            "\"write\"", "\"append\"", "\"rm\"", "\"cp\"", "\"mv\"",
            "\"mkdir\"", "\"touch\"", "\"rmdir\"", "\"tee\"",
            "\"run\"", "\"kill\"", "\"source\"", "\"eval\"",
            "\"split\"", "\"mktemp\"", "\"time\"", "\"unset\"",
            "\"let\"", "\"read\"", "\"getopts\"", "\"shift\"",
            "\"edit\"", "\"ed\"", "\"ask\"", "\"tool\"",
            "\"toolrep\"", "\"toolseq\"", "\"quit\"", "\"exit\"",
            // F-SV1-3: the deliberate exclusions — genuinely
            // read-only impls the dispatch alphabet refuses.
            "\"sed\"", "\"nl\"", "\"tac\"", "\"rev\"", "\"fold\"",
            "\"comm\"", "\"join\"", "\"paste\"", "\"fmt\"",
            "\"seq\"", "\"yes\"", "\"uname\"",
        ] {
            assert!(
                !seg.contains(m),
                "mutating or deliberately-excluded head {m} leaked into RO table"
            );
        }
    }

    /// `script_ro_stage_ok` keeps all three conjuncts: table
    /// membership, the post-expansion `>`-byte refusal, and the
    /// stage class verdict.
    #[test]
    fn ro_stage_ok_conjuncts() {
        let f = flat(&read_anchor(TOOLCALL));
        let s = f.find("pubfnscript_ro_stage_ok").unwrap();
        let seg = &f[s..s + 3000.min(f.len() - s)];
        for needle in [
            "SCRIPT_RO_VERBS.iter().any(|v|v.as_bytes()==head)",
            "!tail.contains(&b'>')",
            "script_stage_class(head,tail,consume)==ScriptClass::ReadOnly",
        ] {
            assert!(seg.contains(needle), "stage_ok lost {needle}");
        }
    }

    /// Census counts: the tool alphabet, the run verbs, the repair
    /// snapshot, and the head-class Mutating additions stay in
    /// lock-step.
    #[test]
    fn census_counts() {
        let f = flat(&read_anchor(TOOLCALL));
        for needle in [
            "TOOL_VERBS:[&str;23]",
            "TOOL_RUN_VERBS:[&str;9]",
            "TOOL_REPAIR_SNAP:[&str;25]",
        ] {
            assert!(f.contains(needle), "census missing {needle}");
        }
        // The u38 corrective: sed is OFF the run-verb family.
        let seg = &f[f.find("TOOL_RUN_VERBS:[&str;9]").unwrap()..];
        let open = seg.find("=[").unwrap() + 1;
        let end = seg[open..].find(']').unwrap() + open;
        assert!(
            !seg[open..end].contains("\"sed\""),
            "sed leaked back into TOOL_RUN_VERBS"
        );
        // The r3cc-corr Mutating seats stay Mutating.
        for m in [
            "head==b\"split\"", "head==b\"mktemp\"", "head==b\"time\"",
            "head==b\"unset\"", "head==b\"let\"", "head==b\"read\"",
            "head==b\"getopts\"", "head==b\"shift\"",
        ] {
            assert!(f.contains(m), "head_class lost Mutating {m}");
        }
    }

    /// Bound anchors: every staged cap the review verified is still
    /// the const the verb bodies consult.
    #[test]
    fn bounds_anchors() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "DIFF_MAX_LINES",
            "DIFF_LINE_LEN",
            "DIFF_SYNC_MAX",
            "SED_MAX_LINES",
            "SED_MAX_CMDS:usize=8",
            "SED_PAT_MAX",
            "U39_MAX_LINES",
            "U40_MAX_LINES",
            "U40_ROW_MAX",
            "FOLD_W_MAX",
            "FMT_W_MAX",
            "MKTEMP_TRIES:u64=32",
            "SPLIT_L_DEFAULT:u64=1000",
            "U40_TMPFS_SLOTS",
            "fnu17_scan_lines(",
            "fnu21_pipe_lines(",
            "fnu17_stage_lines(",
            "fnu17_two_names<'a>(",
        ] {
            assert!(f.contains(needle), "bound anchor {needle} gone");
        }
        // join enforces sortedness on BOTH operands before the merge.
        assert!(
            count(&f, "\"join:unsorted\"") >= 2,
            "join lost a sortedness gate"
        );
        // The bounded drains carry typed verdicts.
        let rt = flat(&read_anchor(RT_LIB));
        for needle in [
            "fnpull_bounded(",
            "Ambiguous",
            "Overrun",
            "Lapsed",
        ] {
            assert!(rt.contains(needle), "pull verdict {needle} gone");
        }
        let rtt = flat(&read_anchor(RT_TOOLCALL));
        for needle in [
            "fnls_drain(",
            "fnemit_more_rows(",
            "fnemit_more_bytes(",
            "fnexec_sysinfo(",
            "fnexec_search(",
            "fnexec_diff(",
            "fnexec_memsearch(",
            "refusedbad-pattern",
            "refusedns",
        ] {
            assert!(rtt.contains(needle), "door-side {needle} gone");
        }
        // wave5 floors — the zero-divisor guards stay armed.
        for needle in ["*rows>0", "*n>0"] {
            assert!(
                rtt.contains(needle),
                "wave5 floor {needle} lost"
            );
        }
        // search_file bounds the name BEFORE the 36-byte pathb copy.
        let sf = rtt.find("fnsearch_file(").unwrap();
        let seg = &rtt[sf..sf + 4000.min(rtt.len() - sf)];
        let bound = seg.find("D3_VFS_NAME_WORDS*8").unwrap();
        let copy = seg.find("pathb[").unwrap();
        assert!(
            bound < copy,
            "search_file name bound moved below the pathb copy"
        );
    }

    /// R-U-4: the write gate still refuses bare vfs names, mktemp
    /// and split mint tmpfs-only names, and sed is tmp:-operand-only
    /// with `-i` refused outright.
    #[test]
    fn ru4_tmpfs_only_writes() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "fnu14_write_gate<'a>(",
            ":barenamesareread-path-usetmp:<name>",
            "sed:in-placenotsupported;useedit",
            "onlytmp:",
            "split:toomanychunks",
            "mktemp:badtemplate",
        ] {
            assert!(f.contains(needle), "R-U-4 anchor {needle} gone");
        }
        // Frozen manifest: the D3 contract file is byte-stable across
        // all eight lanes — the abi-freeze gate is the live witness;
        // pin that the table of op consts still anchors here.
        let c = flat(&read_anchor(CONTRACT));
        for needle in [
            "D3_VFS_ERR_NOT_FOUND",
            "D3_VFS_",
        ] {
            assert!(c.contains(needle), "contract {needle} gone");
        }
    }

    /// F-SV1-1 — the mktemp shift-overflow shape pins the CURRENT
    /// defect: the unbounded shift expression is present and there
    /// is no xrun cap above 16. A corrective replacing it re-aims
    /// this pin (equal-or-stronger, marked).
    #[test]
    fn defect_f1_mktemp_shift() {
        let f = flat(&read_anchor(SHELL_MAIN));
        assert!(
            f.contains("base>>(4*(xrun-1-k)asu64)"),
            "F-SV1-1 site changed — corrective must re-aim"
        );
        // No upper bound on xrun exists anywhere in cmd_mktemp.
        let s = f.find("fncmd_mktemp(").unwrap();
        let seg = &f[s..s + 9000.min(f.len() - s)];
        assert!(
            !seg.contains("xrun>") && !seg.contains("xrun>=")
                && !seg.contains(".min(16)") && !seg.contains("xrun.min("),
            "an xrun bound silently appeared — re-aim instead"
        );
    }

    /// F-SV1-2 — the split div-ceil add-overflow pins the CURRENT
    /// defect: the unchecked `nl + per - 1` product survives and
    /// `-l` still parses any `u64 >= 1` with no cap.
    #[test]
    fn defect_f2_split_ceil_overflow() {
        let f = flat(&read_anchor(SHELL_MAIN));
        assert!(
            f.contains("(nlasu64+per-1)/per"),
            "F-SV1-2 site changed — corrective must re-aim"
        );
        let s = f.find("fncmd_split(").unwrap();
        let seg = &f[s..s + 4000.min(f.len() - s)];
        // `-l` admits every u64 >= 1 — no upper bound beside the gate.
        assert!(
            seg.contains("Some(v)ifv>=1"),
            "split -l parse gained a bound — re-aim instead"
        );
        assert!(
            !seg.contains("per>") && !seg.contains("checked_add"),
            "a per bound silently appeared — re-aim instead"
        );
    }

    /// F-SV1-3 — the consent/dispatch asymmetry: the twelve
    /// excluded-but-read-only verbs are NOT in SCRIPT_RO_VERBS and
    /// NOT in the Mutating head list — consent calls them ReadOnly,
    /// dispatch refuses. Deliberate fail-closed; pinned so a
    /// corrective must choose deliberately (widen table or tighten
    /// consent) and re-aim.
    #[test]
    fn note_f3_consent_dispatch_asymmetry() {
        let f = flat(&read_anchor(TOOLCALL));
        let ro = &f[f.find("SCRIPT_RO_VERBS:[&str;46]").unwrap()
            ..f.find("pubfnscript_ro_stage_ok").unwrap()];
        let hc = &f[f.find("pubfnscript_head_class").unwrap()..];
        let hc = &hc[..hc.find("ScriptClass::ReadOnly}").unwrap()];
        for v in ["sed", "nl", "tac", "rev", "fold", "comm", "join",
                  "paste", "fmt", "seq", "yes", "uname"] {
            let b = format!("\"{v}\"");
            assert!(!ro.contains(&b), "{v} entered the RO table — re-aim");
            let hb = format!("head==b\"{v}\"");
            assert!(
                !hc.contains(&hb),
                "{v} became Mutating-classed — re-aim"
            );
        }
    }

    /// The report exists and binds the verdict + the three finding
    /// ids.
    #[test]
    fn report_shape() {
        let r = read_anchor(REPORT);
        assert!(r.contains("REVISE — 0c / 0M / 2m / 1n"), "verdict");
        for id in ["F-SV1-1", "F-SV1-2", "F-SV1-3"] {
            assert!(r.contains(id), "report missing {id}");
        }
        for sha in ["3adada79", "f8e040a5", "5c1b0d04", "bc9f9239",
                    "aefdc451", "93af707f", "1704cfae", "8da2f1eb"] {
            assert!(r.contains(sha), "report missing merge {sha}");
        }
    }

    /// Bookkeeping: this module declared exactly once at lib.rs END;
    /// the ledger row lands at the U-ledger END; the sidecar exists;
    /// MODS/ROWS sorted inserts present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            count(&lib, "pub mod r_shellverbs_rev1;"),
            1,
            "declared more or fewer than once"
        );
        // Own decl is at lib.rs END (or a successor's is).
        let last_mod = lib.rfind("pub mod ").map(|i| &lib[i..]);
        let lm = last_mod.unwrap_or("");
        let end = lm.find(';').map(|i| &lm[..i + 1]).unwrap_or("");
        assert!(
            end == "pub mod r_shellverbs_rev1;"
                || crate::successor_admits(
                    end.strip_prefix("pub mod ")
                        .and_then(|s| s.strip_suffix(';'))
                        .unwrap_or("")
                ),
            "own decl not at END (or successor-admitted): {end}"
        );
        // MODS + ROWS entries exist and sit sorted.
        let mods_i = lib.find("\"r_shellverbs_rev1\"").expect("MODS");
        let before = lib[..mods_i].rfind("r_shell_ro_gate_rev1");
        let after = lib[mods_i..].find("r_sys_audit1");
        assert!(
            before.is_some() && after.is_some(),
            "MODS insert not sorted between r_shell_ro_gate_rev1 / r_sys_audit1"
        );
        let rows_i = lib.find("\"| shellverbs-rev-1 |\"").expect("ROWS");
        let rb = lib[..rows_i].rfind("| shell-ro-gate-rev-1 |");
        let ra = lib[rows_i..].find("| sys-r1-corr |");
        assert!(
            rb.is_some() && ra.is_some(),
            "ROWS insert not sorted between | shell-ro-gate-rev-1 | / | sys-r1-corr |"
        );
        // Ledger row is the last content row of the U-ledger.
        let u = u_ledger();
        let last_row = u.trim_end().rsplit('\n').next().unwrap_or("");
        assert!(
            last_row.starts_with("| shellverbs-rev-1 |")
                || crate::successor_admits(last_row.trim_start()),
            "ledger END row not this lane (or successor-admitted): {last_row}"
        );
        assert!(
            last_row.contains("rev/shellverbs-1")
                || crate::successor_admits(last_row.trim_start()),
            "ledger row missing the branch cell"
        );
        // Sidecar exists and is non-empty.
        let sc = repo_root().join(SIDECAR);
        let meta = std::fs::metadata(&sc).expect("sidecar missing");
        assert!(meta.len() > 0, "sidecar empty");
    }

    /// This lane moves zero kernel/src bytes — the merged recount
    /// pins the frozen truth.
    #[test]
    fn kernel_src_recount_unchanged() {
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
            (246, 148_753, 574, 138),
            "kernel/src recount drifted — review lane moves zero kernel/src bytes"
        );
    }

    /// This lane's re-aims are the two successor_admits inserts in
    /// lib.rs — both marked, both additions-only.
    #[test]
    fn re_aims_marked() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            count(&lib, "Re-aim (shellverbs-rev-1)"),
            2,
            "missing a shellverbs-rev-1 re-aim marker"
        );
    }
}
