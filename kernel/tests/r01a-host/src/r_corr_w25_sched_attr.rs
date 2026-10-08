//! CORRECTIVE leg -- lane `corr-w25-sched-attr` closing the
//! four findings of the hostile review `rev-w25-sched-attr`
//! (verdict REVISE -- 0C/0M/0m/4nn, report
//! `docs/tracku/reviews/w25-sched-attr.md`; the review
//! merged at `8663685da` onto `origin/wave1/integration`
//! and this lane branched off that tip). The four
//! `defect_F_w25at_rev{1..4}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_sched_attr.rs`
//! assert the corrected states; the closures land with
//! zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-sched-attr)` section
//! closes the report). The impl pin file was touched only
//! at its header comment, at the one spot F-2 documents
//! (the nonexistent EINVAL-family narration).
//!
//! Contract recovery: the dispatch's brief file
//! (/home/ubuntu/brief_corr_w25_sched_attr.txt) was absent
//! on this box; the contract was reconstructed from the
//! dispatch text + the review doc's findings + the defect
//! pins' FIXED assertions + the merged corr-w25-mempolicy
//! sibling shape (disclosed in the corr doc + sidecar).
//!
//! Findings + closures:
//!  F-W25AT-REV-1 -- committed .gitignore diff3 conflict
//!      residue (`<<<<<<<`/`|||||||`/`=======`/`>>>>>>>`
//!      at :2072+:2089+:2090+:2096..EOF). Integrator-healed
//!      at the merge: verified zero marker lines remain;
//!      the defect pin was green at base.
//!  F-W25AT-REV-2 -- stage narrative scrambled on ~12
//!      points across five surfaces while code + wire were
//!      honest: doc EINVAL bullets (sfz/sfx/sfo/sip/sp4/
//!      sp7/cls), init.c header (rof nice=5 -> -5, ekm
//!      "policy applied pol 3" -> params+policy kept pol 0),
//!      impl sidecar (dlr 20ms -> 30/30, all/all+ 40/26 ->
//!      38/27), impl pin header ("prio 99/128/130 on
//!      OTHER"), cnt comment decomposition. CLOSED: every
//!      surface now narrates the committed stage bodies.
//!  F-W25AT-REV-3 -- union-ELF provenance transposed (the
//!      lane tip's 188/207 sha 4d2c06e0 recorded as the
//!      merged union's; the mempolicy parent's 189/208
//!      substituted as the baseline). CLOSED: this lane
//!      rebuilt the FEATURED union byte-exact -- 189
//!      PT_LOAD demand 208 sha 542c4393 at the reviewed
//!      merge 0cc1cbb1d, +1 over the real parent
//!      8c36d0a9b's 188/207; the loader clause, impl
//!      sidecar, and impl row record that pair plus the
//!      ambient drift the re-measure surfaced: the pkeys
//!      union (b0b3b029c) grew the third LOAD one page, so
//!      the merge-base union is 190 PT_LOAD demand 209 sha
//!      cba80d2e -- armed span 3888..4096 OVER by 1 page,
//!      integrator's fence call.
//!  F-W25AT-REV-4 -- "zero hits" firstness phrasing
//!      falsified (the door names occur mention-level at
//!      w25-sched-uart.h:61 + W25_SCHED.md :202/:204/:232;
//!      the substance -- nrs 314/315 never CALLED -- holds).
//!      CLOSED: "zero call-sites" on doc + impl sidecar +
//!      the TRACK-U impl row.
//!
//! Scope: the lane's falsified narrative surfaces + the
//! corr record surfaces. ZERO kernel/src/shared/
//! libveridian/pm/vmm_smoke bytes; the init delta is
//! exactly the loader.rs sched-attr clause's comment text
//! inside its one mega-line (the F-3-mandated heal); the
//! tools delta is exactly w25-sched-attr-init.c comment
//! lines; the kernel/tests delta is exactly this pin +
//! lib.rs admits + the impl pin's header comment; TRACKER
//! touches only the sched-attr rows; the review doc is
//! append-only.
//!
//! Corr doc `docs/tracku/CORR_W25_SCHED_ATTR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-sched-attr.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-sched-attr/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_attr.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_sched_attr.rs";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w25_sched_attr.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-sched-attr.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED_ATTR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-sched-attr.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED_ATTR.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sched-attr.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-sched-attr-init.c";
    const SIBLING_UART: &str = "tools/linux-guest/src/w25-sched-uart.h";
    const SIBLING_DOC: &str = "docs/tracku/W25_SCHED.md";
    const LOADER_RS: &str = "init/src/loader.rs";
    const EVID: &str = "kernel/logs/corr-w25-sched-attr/elf-remeasure.txt";
    const MARK: &str = "corr-w25-sched-attr";
    /// `git merge-base HEAD origin/wave1/integration`: the
    /// integration tip this lane lands on. Re-aim
    /// (integrator): the corr-w25-close-range merge landed
    /// between dispatch and delivery, so the true base is
    /// the newer tip `9d3a46e0` (the dispatch-time pin
    /// `8663685d` was the rev-w25-sched-attr merge).
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6" /* heal (integrator, merge-base-drift): b1cec22c6 -> 686bc6b02 -- correct const, stale anchor: several merges landed while the heal lane was in flight; re-anchored to the live merge-base at this union fuse (P1 686bc6b02). Prior heals: f82af57b9 -> b1cec22c6 (w25-heal-mechanical, AMBIENT_RED L982) */; /* Re-aim (integrator): union merge-base drifted to the post-kcmp-corr tip as further merges landed */
    /// The scope/ASCII diff windows pin the lane's own
    /// commit range `BASE_SHA..LANE_HEAD` so union grafts
    /// landing later never enter the window -- same class
    /// as the cfg8-fixes/corr-w25-mempolicy LANE_HEAD heal.
    const BASE_SHA: &str = "8663685dad6fb9b553c3efcdffa2ade3bc9cf5d4";
    const LANE_HEAD: &str = "e3a322edf2ca5c4f1e8184d5f979f8e38d9ce30c";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <range> -- <paths...>`; a plain
    /// sha means `<base>..HEAD`, a `a..b` string is used
    /// verbatim (the union-pinned lane window).
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git diff <range> -- <path>` (full text); same
    /// base-vs-range convention as `diff_names`.
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Changed-payload lines of a diff (`+`/`-` lines, no
    /// `+++`/`---` headers).
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `key: N` u64 field inside a short window.
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    // === F-W25AT-REV-1: .gitignore diff3 residue (integrator-healed)

    /// Re-run the defect pin's own scan: zero conflict-marker
    /// lines remain in `.gitignore` at the corr base -- the
    /// integrator's merge resolution carried the heal. Both
    /// lanes' gate-log negations live on and function.
    #[test]
    fn corr_rev1_gitignore_residue_healed() {
        let gi = read_anchor(GITIGNORE);
        let bad: Vec<&str> = gi
            .lines()
            .filter(|l| {
                l.starts_with("<<<<<<<")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")
                    || l.trim() == "======="
            })
            .collect();
        assert!(
            bad.is_empty(),
            "F-W25AT-REV-1: .gitignore still carries committed \
             diff3 conflict markers: {bad:?}"
        );
        for needle in [
            "!kernel/logs/rev-w25-sched-attr/**/*.log",
            "!kernel/logs/rev-w25-sched-attr/**/*.txt",
            "!kernel/logs/corr-w25-sched-attr/**/*.log",
            "!kernel/logs/corr-w25-sched-attr/**/*.txt",
        ] {
            assert!(
                gi.contains(needle),
                "F-W25AT-REV-1: .gitignore lost negation {needle}"
            );
        }
        // Live semantics: the corr lane's own gate-log dir
        // is unignored by the negation pair.
        let out = Command::new("git")
            .args([
                "check-ignore",
                "-q",
                "kernel/logs/corr-w25-sched-attr/probe.log",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git check-ignore runs");
        assert!(
            !out.status.success(),
            "kernel/logs/corr-w25-sched-attr/ evidence still ignored"
        );
    }

    // === F-W25AT-REV-2: scrambled stage narrative

    /// Every falsified narration re-derived against the
    /// committed code + the wire's 66 marks: the doc's EINVAL
    /// bullets name the real stages (sfz FIFO prio=0, sfx
    /// FIFO prio=100, sfo OTHER prio=7, sip IDLE prio=1, sp4
    /// policy=4, sp7 policy=7, spn policy=0xffffffff) and
    /// `cls` is the go/ack pipe-close counter; init.c's rof
    /// arms the privileged nice=-5 and ekm keeps the policy
    /// too; the impl sidecar narrates dlr 10/30/30 and the
    /// 38/27 presence split; the impl pin header no longer
    /// names fictional prio stages. The persona's own set/get
    /// call ledger re-counts to the wire's sa=45 ga=35.
    #[test]
    fn corr_rev2_stage_narratives_healed() {
        let doc = read_anchor(LANE_DOC);
        for healed in [
            "FIFO prio=0",
            "FIFO prio=100",
            "OTHER prio=7",
            "IDLE prio=1",
            "policy=0xffffffff",
            "pipe-close counter",
        ] {
            assert!(doc.contains(healed), "F-2 heal absent in doc: {healed}");
        }
        for falsified in [
            "prio=99",
            "prio=128",
            "prio=-4",
            "nice=40",
            "policy=4 (SCHED_ISO, reserved)",
            "unused-field counter",
        ] {
            assert!(
                !doc.contains(falsified),
                "F-2 falsified phrasing survives in doc: {falsified}"
            );
        }
        let init = read_anchor(INIT_C);
        for healed in [
            "rof   set OTHER nice=-5",
            "inheriting nice=-5",
            "the policy is kept",
            "(readback pol 0)",
        ] {
            assert!(init.contains(healed), "F-2 heal absent in init.c: {healed}");
        }
        for falsified in ["rof   set OTHER nice=5", "policy applied (readback pol 3)"] {
            assert!(
                !init.contains(falsified),
                "F-2 falsified phrasing survives in init.c: {falsified}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for healed in ["30ms deadline", "<38 names>", "<27 names>"] {
            assert!(
                sidecar.contains(healed),
                "F-2 heal absent in sidecar: {healed}"
            );
        }
        for falsified in ["20ms deadline", "<40 names>", "<26 names>"] {
            assert!(
                !sidecar.contains(falsified),
                "F-2 falsified phrasing survives in sidecar: {falsified}"
            );
        }
        let pins = read_anchor(IMPL_PINS);
        assert!(
            pins.contains("policy 4/7/0xffffffff"),
            "F-2 heal absent in impl pin header"
        );
        assert!(
            !pins.contains("prio 99/128/130"),
            "F-2 falsified phrasing survives in impl pin header"
        );
        // Re-derive the cnt ledger from the persona's call
        // sites: sa = w25at_s() call sites + the eft/sfa raw
        // pairs (w25at_n_sa++ outside the wrapper); ga =
        // w25at_g() + w25at_gsz() call sites + the manual
        // bump sites outside the two wrappers (gfl/gfk/gft/
        // eft/sfa). The wire's cnt ledger reads 45/35.
        let sa =
            (init.matches("w25at_s(").count() - 1) + (init.matches("w25at_n_sa++").count() - 1);
        let ga = (init.matches("w25at_g(").count() - 1)
            + (init.matches("w25at_gsz(").count() - 1)
            + (init.matches("w25at_n_ga++").count() - 2);
        assert_eq!(sa, 45, "persona setattr-call ledger != wire sa=45");
        assert_eq!(ga, 35, "persona getattr-call ledger != wire ga=35");
        for needle in [
            "7 EINVAL arg",
            "5 flag/edge sets",
            "size/tail edges",
            "get-door legs",
            "set-side read-backs",
            "eft/sfa raw pairs",
        ] {
            assert!(
                init.contains(needle),
                "cnt comment decomposition missing {needle}"
            );
        }
    }

    // === F-W25AT-REV-3: transposed union-ELF provenance

    /// The corr lane rebuilt the FEATURED union byte-exact:
    /// 189 PT_LOAD (161+17+11) demand 208 sha 542c4393.. at
    /// the reviewed merge 0cc1cbb1d -- the review's true
    /// pair, +1 over the real parent 8c36d0a9b's 188/207.
    /// The same re-measure surfaced ambient drift: the
    /// pkeys union (b0b3b029c) grew LOAD3 one page, so the
    /// merge-base union is 190 PT_LOAD demand 209 sha
    /// cba80d2e.. -- armed span 3888..4096 over by 1 page.
    /// The loader clause + impl sidecar + impl row record
    /// both; the re-measure record carries all three shas.
    #[test]
    fn corr_rev3_union_elf_provenance_healed() {
        let loader = read_anchor(LOADER_RS);
        let clause_at = loader.find("Re-aim (w25-sched-attr").expect("clause");
        let clause_end = loader[clause_at..]
            .find("*/")
            .map(|i| clause_at + i)
            .unwrap_or(clause_at + 4000);
        let clause = &loader[clause_at..clause_end];
        for needle in [
            "189 PT_LOAD",
            "542c4393",
            "188/207",
            "190 PT_LOAD",
            "cba80d2e",
        ] {
            assert!(
                clause.contains(needle),
                "F-3 heal absent in loader clause: {needle}"
            );
        }
        for f in [LANE_DOC, LANE_SIDECAR] {
            let s = read_anchor(f);
            assert!(
                s.contains("542c4393") && s.contains("cba80d2e"),
                "F-3 heal absent in {f}: both the reviewed-merge \
                 measure and the merge-base drift must be recorded"
            );
            assert!(
                !s.contains("189/208"),
                "F-3 falsified pair survives in {f} (189/208 is the \
                 union at the reviewed merge; the parent was 188/207)"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-sched-attr");
        assert!(
            row.contains("542c4393") && row.contains("cba80d2e"),
            "F-3 heal absent in impl row FENCE"
        );
        assert!(
            !row.contains("189/208"),
            "F-3 falsified pair survives in TRACK-U impl row"
        );
        let evid = read_anchor(EVID);
        for needle in [
            "F-W25AT-REV-3",
            "0cc1cbb1d",
            "b0b3b029c",
            "8663685da",
            "542c4393",
            "189 PT_LOAD",
            "demand 208",
            "190 PT_LOAD",
            "demand 209",
            "cba80d2e",
        ] {
            assert!(evid.contains(needle), "re-measure record missing {needle}");
        }
        // Live-parsed armed span + stack arm, the pin's own
        // arithmetic re-run honestly: the reviewed-merge
        // demand (189+18+1 = 208) fits 3888..4096
        // fence-exact; the merge-base demand (190+18+1 =
        // 209) is over by one page -- the ambient breach
        // this lane records but does not repair (zero
        // census bytes, and the span literals are pinned).
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        let arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("vmm_smoke stack arm");
        let arm_tail = &loader[arm..arm + 120];
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        assert_eq!((base, limit, stack), (3840, 4096, 18), "armed span drifted");
        assert!(
            base + (189 + stack + 1) <= limit,
            "reviewed-merge demand 208 fits the repartitioned span"
        );
        assert!(
            3_888 + (190 + stack + 1) > 4_096,
            "merge-base demand 209 overflow was real (over by 1) at the 3888 band"
        );
    }

    // === F-W25AT-REV-4: "zero hits" firstness phrasing

    /// The honest claim is "zero call-sites": nrs 314/315
    /// were never CALLED, but the door names do occur
    /// mention-level (w25-sched-uart.h:61 names the
    /// sched_attr 314/315 door; W25_SCHED.md references it
    /// at :202/:204/:232). Re-derive both sides.
    #[test]
    fn corr_rev4_firstness_healed() {
        for f in [LANE_DOC, LANE_SIDECAR] {
            let s = read_anchor(f);
            assert!(
                s.contains("call-sites"),
                "F-4 heal absent in {f}: zero call-sites"
            );
            assert!(
                !s.contains("zero hits"),
                "F-4 falsified phrasing survives in {f}"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-sched-attr");
        assert!(row.contains("call-sites"), "F-4 heal absent in impl row");
        assert!(
            !row.contains("zero hits"),
            "F-4 falsified phrasing survives in impl row"
        );
        // The mention-level occurrences are real and must
        // still exist -- the re-derived claim counts CALL
        // sites, not names.
        assert!(
            read_anchor(SIBLING_UART).contains("314/315"),
            "the w25-sched-uart.h:61 mention must still exist"
        );
        let sched_doc = read_anchor(SIBLING_DOC);
        assert!(
            sched_doc.contains("sched_setattr") && sched_doc.contains("sched_getattr"),
            "the W25_SCHED.md mentions must still exist"
        );
    }

    // === The defect pins assert FIXED; this lane lands the fixes

    /// The review pin file and the review doc's findings are
    /// frozen surfaces: the four defect_* pin names and the
    /// FIXED-state assertions carry through verbatim, the
    /// finding IDs stand in the doc, and the corrective
    /// addendum closes exactly the four findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_F_w25at_rev1_gitignore_residue",
            "defect_F_w25at_rev2_stage_narrative",
            "defect_F_w25at_rev3_union_elf_provenance",
            "defect_F_w25at_rev4_firstness_phrasing",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for fixed in [
            "l.starts_with(\"<<<<<<<\")",
            "l.trim() == \"=======\"",
            "\"prio=99\"",
            "\"prio=128\"",
            "\"prio=-4\"",
            "\"nice=40\"",
            "\"policy=4 (SCHED_ISO, reserved)\"",
            "\"unused-field counter\"",
            "\"rof   set OTHER nice=5\"",
            "\"policy applied (readback pol 3)\"",
            "\"20ms deadline\"",
            "\"<40 names>\"",
            "\"<26 names>\"",
            "\"prio 99/128/130\"",
            "\"542c4393\"",
            "\"189 PT_LOAD\"",
            "\"supersession\"",
            "\"lane measure recorded verbatim\"",
            "\"189/208\"",
            "\"zero hits\"",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25AT-REV-1",
            "F-W25AT-REV-2",
            "F-W25AT-REV-3",
            "F-W25AT-REV-4",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-sched-attr)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: only the declared surfaces

    /// The lane delta over the lane window is exactly the
    /// declared set: zero kernel/src/shared/libveridian/pm/
    /// vmm_smoke bytes; the init delta is exactly the
    /// loader.rs mega-line (the sched-attr clause heal --
    /// one line out, one in); the tools delta is exactly
    /// init.c comment lines; kernel/tests is exactly this
    /// pin + lib.rs + the impl pin's header comment;
    /// TRACKER touches only the sched-attr rows; the review
    /// doc is append-only; the rest is corr record surface
    /// + the lane's evidence dir.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        assert_eq!(
            base, MERGE_BASE,
            "merge-base drifted off the lane's pinned base sha"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let base = window.as_str();
        for scope in ["kernel/src", "shared", "libveridian", "pm", "vmm_smoke"] {
            let names = diff_names(base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        // init: exactly the loader mega-line, and the single
        // changed line is the sched-attr clause on both
        // sides of the diff.
        let init_delta = diff_names(base, &["init"]);
        assert_eq!(
            init_delta,
            vec![LOADER_RS.to_string()],
            "init delta must be exactly the loader.rs clause line"
        );
        let ld = diff_text(base, LOADER_RS);
        let rm = diff_payload(&ld, '-');
        let add = diff_payload(&ld, '+');
        assert_eq!(
            (rm.len(), add.len()),
            (1, 1),
            "loader.rs clause heal must be one line each way"
        );
        assert!(
            rm[0].contains("Re-aim (w25-sched-attr") && add[0].contains("Re-aim (w25-sched-attr"),
            "the loader delta must stay inside the sched-attr clause"
        );
        // tools: exactly init.c, and every removed line is a
        // comment line -- no mark-emission or syscall bytes
        // move.
        assert_eq!(
            diff_names(base, &["tools"]),
            vec![INIT_C.to_string()],
            "tools delta must be exactly w25-sched-attr-init.c"
        );
        let initc = diff_text(base, INIT_C);
        for line in diff_payload(&initc, '-') {
            let t = line.trim_start();
            assert!(
                t.starts_with('*') || t.starts_with("/*"),
                "init.c heal removed a non-comment line: {line}"
            );
        }
        // kernel/tests: exactly this pin + lib.rs + the impl
        // pin, and the impl pin's removed lines are all
        // header-comment lines.
        let mut pins = diff_names(base, &["kernel/tests/r01a-host/src"]);
        pins.sort();
        assert_eq!(
            pins,
            vec![
                LIB_RS.to_string(),
                SELF_RS.to_string(),
                IMPL_PINS.to_string()
            ],
            "kernel/tests delta must be exactly the corr pin + lib.rs + impl pin header"
        );
        for line in diff_payload(&diff_text(base, IMPL_PINS), '-') {
            assert!(
                line.trim_start().starts_with("//!"),
                "impl pin edit outside the header comment: {line}"
            );
        }
        // TRACKER touched only the sched-attr rows (added
        // blank separator lines are neutral).
        let tr_diff = diff_text(base, TRACKER);
        for sign in ['+', '-'] {
            for line in diff_payload(&tr_diff, sign) {
                assert!(
                    line.trim().is_empty()
                        || line.starts_with("| w25-sched-attr |")
                        || line.starts_with("| corr-w25-sched-attr"),
                    "TRACKER delta outside the sched-attr rows: {line}"
                );
            }
        }
        // lib.rs: removed lines only inside the sched-attr
        // family seats (none -- pure admits).
        for line in diff_payload(&diff_text(base, LIB_RS), '-') {
            assert!(
                line.contains("sched-attr") || line.contains("sched_attr"),
                "lib.rs removed a line outside the sched-attr seat: {line}"
            );
        }
        // The review doc is append-only.
        let rv_diff = diff_text(base, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        // And the review pin file was never edited.
        assert!(
            !diff_names(base, &["kernel/tests/r01a-host/src"])
                .iter()
                .any(|f| f == REV_PIN),
            "corr lane edited the review pin file"
        );
        // The full delta is the declared record surface +
        // this pin + the lane's own evidence dir.
        let declared = [
            GITIGNORE,
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            IMPL_PINS,
            LANE_DOC,
            LANE_SIDECAR,
            INIT_C,
            LOADER_RS,
        ];
        for f in diff_names(base, &[]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-sched-attr/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, review addendum marker, US-ASCII
    /// authored files + authored lines, and the `.gitignore`
    /// negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-sched-attr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-sched-attr |"));
        assert!(
            tracker_row(&ledger, "corr-w25-sched-attr").is_ascii(),
            "corr row must be US-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_corr_w25_sched_attr\"",
            "\"| corr-w25-sched-attr |\"",
            "pub mod r_corr_w25_sched_attr;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        for f in [CORR_DOC, SIDECAR] {
            let s = read_anchor(f);
            assert!(s.is_ascii(), "{f} must be US-ASCII");
            assert!(s.contains(MARK), "{f} does not name the lane");
        }
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-W25AT-REV-1",
            "F-W25AT-REV-2",
            "F-W25AT-REV-3",
            "F-W25AT-REV-4",
            "8663685da",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP", "BRANCH", "VERDICT", "8663685da"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sched-attr/**/*.log",
            "!kernel/logs/corr-w25-sched-attr/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The committed authored-diff lines are US-ASCII.
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let authored: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| {
                [
                    GITIGNORE,
                    TRACKER,
                    CORR_DOC,
                    REVIEW_DOC,
                    SIDECAR,
                    LIB_RS,
                    SELF_RS,
                    IMPL_PINS,
                    LANE_DOC,
                    LANE_SIDECAR,
                    INIT_C,
                    LOADER_RS,
                ]
                .contains(&f.as_str())
            })
            .collect();
        for f in authored {
            if f == LOADER_RS {
                // The mega-line carries a pre-existing em-dash
                // inside another lane's clause, so the whole
                // line diffs as one `+` line and the per-line
                // check cannot isolate it. Assert the lane's
                // own clause is ASCII instead.
                let loader = read_anchor(LOADER_RS);
                let clause_at = loader.find("Re-aim (w25-sched-attr").unwrap();
                let clause_end = loader[clause_at..]
                    .find("*/")
                    .map(|i| clause_at + i)
                    .unwrap();
                assert!(
                    loader[clause_at..clause_end].is_ascii(),
                    "the sched-attr clause must be US-ASCII"
                );
                continue;
            }
            for line in diff_payload(&diff_text(&window, &f), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {f}: {line}");
            }
        }
    }
}
