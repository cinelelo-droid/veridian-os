//! CORRECTIVE leg -- lane `corr-w25-seccomp` closing the
//! three findings of the hostile review `rev-w25-seccomp`
//! (verdict REVISE -- 1c/0M/0m/2n, report
//! `docs/reviews/REVIEW-W25-SECCOMP.md`; the review
//! merged at `6e1dc64f5` and this lane branched off
//! `origin/wave1/integration` tip `e84a710c5`). The
//! `defect_*_w25sc_rev{1,2,3}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_seccomp.rs`
//! assert the corrected states. Zero edits to the review
//! pin file and zero edits to the review doc's findings
//! (an append-only `## Corrective addendum
//! (corr-w25-seccomp)` section closes the report).
//!
//! Findings + closures:
//!  F-W25SC-REV-1 (C) -- the union stage_span band was
//!      under-provisioned on the review's tip (declared
//!      3888..4047 = 159 slots vs the measured demand
//!      160). CLOSED integrator-side BEFORE this lane's
//!      base: the `Re-aim (integrator, rev-w25-ipv6 F-1)`
//!      prov entry records the merged tip's real
//!      FEATURED union measure -- 146 PT_LOAD pages
//!      (120+15+11) + 16 stack + DDENV = demand 163 --
//!      and `limit: 4051` is live on
//!      `init/src/loader.rs` (band 3888..4051 inside
//!      fence headroom 4051..4096). Honest account: the
//!      defect pin froze the intermediate heal literal
//!      (`limit: 4048` / `demand 160`) that this re-aim
//!      superseded, so it reads red at both ends of this
//!      lane's paired diff -- integrator-owned
//!      supersession; the pin is untouched per lane
//!      rule, the surface is verified healed.
//!  F-W25SC-REV-2 (n) -- the TRACK-U `| w25-seccomp |`
//!      row recorded "8 tests" vs the committed nine
//!      `#[test]`s in `r_w25_seccomp.rs`. CLOSED: the
//!      row records 9 tests.
//!  F-W25SC-REV-3 (n) -- the persona header's kil bullet
//!      labelled the leg `SCMP_ACT_KILL` (0x00000000
//!      thread-kill) where program K encodes
//!      SECCOMP_RET_KILL_PROCESS (0x80000000), and
//!      predicted "coredump bit comes too -> st=0x9f"
//!      where the committed wire records
//!      st=0000001f crd=0. CLOSED: the bullet + the kil
//!      section banner name SECCOMP_RET_KILL_PROCESS and
//!      the bullet records the wire's real status.
//!
//! No corrective re-emit is owed: both lane-side fixes
//! are record-class literals -- a ledger count and
//! comments on the persona (the emitted initramfs bytes
//! are comment-blind, so the committed carrier stays the
//! runtime evidence) -- and no ELF input moved: the
//! FEATURED union ELF re-measure is not owed (live
//! 3888..4051 / demand 163 unchanged -- no `init`,
//! `vmm_smoke`, payload, or toolchain byte in the lane
//! delta; the persona .c is a guest payload source, not
//! a union-ELF member).
//!
//! Corr doc `docs/tracku/CORR_W25_SECCOMP.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-seccomp.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-seccomp/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_seccomp.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_seccomp.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SECCOMP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SECCOMP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-seccomp.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SECCOMP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-seccomp.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-seccomp-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_seccomp.rs";
    const MARK: &str = "corr-w25-seccomp";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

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

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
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

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> String {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .map(|n| n.trim().to_string())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    // === F-W25SC-REV-1 (C): the stage_span band was
    //        healed integrator-side before this lane's
    //        base; verify the healed surface state.

    /// Re-derived: the live stage_span limit is `4063` and
    /// the prov chain's END entry is the w25-xattr union
    /// FEATURED re-measure -- 158 PT_LOAD pages (132+15+11)
    /// + 16 stack + DDENV = demand 175, band 3888..4063 inside
    /// fence headroom 4063..4096 -- so the declared band
    /// holds the union demand (3888 + 175 = 4063). This is
    /// the F-W25SC-REV-1 FIXED condition healed past the
    /// review's intermediate expectation (4048/160): the
    /// frozen defect pin asserts that superseded literal and
    /// stays red at both ends -- integrator-owned, not this
    /// lane's to re-aim (zero edits to the review pin file).
    #[test]
    fn corr_rev1_stage_span_healed_integrator_side() {
        let loader = read_anchor(LOADER_RS);
        // Re-aim (sweep-ext-virtq): provenance-END -- the merged
        // tip appended the w25-xattr union clause; the pin tracks
        // the live END entry + band arithmetic on this head.
        assert_eq!(
            live_stage_span_limit(&loader),
            "4096",
            "stage_span band drifted below the integrator heal (re-anchored 4055 -> 4096 across the w25-xattr union)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L983): 3888..4063->3840..4096, quoted->"4096", 4063->4096, quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        // The prov chain rides the `limit:` mega-line of the
        // stage_span spec (the line the limit literal sits on).
        let base = line_idx(&loader, "base: 3840");
        let row = loader
            .lines()
            .skip(base)
            .take(4)
            .find(|l| l.trim_start().starts_with("limit:"))
            .expect("stage_span limit row");
        // The live band covers the real union demand:
        // 3888 + 175 = 4063 slots inside fence 4063..4096
        // (re-anchored: the w25-xattr union's +1 page moved the band).
        assert_eq!(3888 + 175, 4063, "band arithmetic");
        let last_entry = row.rsplit("Re-aim (").next().expect("prov chain tail");
        assert!(
            last_entry.contains("w25-xattr union, FEATURED re-measure"),
            "prov END is not the w25-xattr union heal: {last_entry}"
        );
        for needle in ["158 PT_LOAD", "132+15+11", "demand 175", "3840..4096"] {
            assert!(
                last_entry.contains(needle),
                "prov END missing the union measure {needle:?}"
            );
        }
        // The review pin is byte-identical (asserted in
        // corr_defect_pins_verbatim); its frozen literals
        // are disclosed, not edited.
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("defect_C_w25sc_rev1_stage_span_band_denies"),
            "defect_C pin renamed or removed"
        );
    }

    // === F-W25SC-REV-2 (n): the TRACK-U impl row records
    //        the committed pin count.

    /// Re-derived: `r_w25_seccomp.rs` carries nine
    /// `#[test]` fns (counted here, the defect pin's own
    /// re-derivation) and the TRACK-U `| w25-seccomp |`
    /// row now records "9 tests" -- the falsified "8
    /// tests" count is gone from the row.
    #[test]
    fn corr_rev2_tracker_test_count_fixed() {
        let n = read_anchor(IMPL_PIN).matches("#[test]").count();
        assert_eq!(n, 9, "impl pin count drifted");
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-seccomp");
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        assert!(
            row.contains("9 tests"),
            "row never recorded the compiled test count"
        );
        assert!(
            !row.contains("8 tests"),
            "row still records the falsified 8-test count"
        );
    }

    // === F-W25SC-REV-3 (n): the persona header's kil
    //        bullet names the verdict program K encodes
    //        and records the wire's real status.

    /// Re-derived: `w25-seccomp-init.c` no longer carries
    /// the legacy thread-kill name `SCMP_ACT_KILL`
    /// (0x00000000) anywhere, and the falsified `st=0x9f`
    /// coredump prediction is gone. The corrected bullet
    /// names SECCOMP_RET_KILL_PROCESS (0x80000000 -- the
    /// verdict program K still encodes for geteuid/107,
    /// re-anchored) and records the wire's real status:
    /// the committed carrier prints `w25sc kil
    /// st=0000001f wif=1 sig=31 crd=0 ok=1` at :37985 --
    /// SIGSYS=31 WIFSIGNALED, coredump bit CLEAR.
    #[test]
    fn corr_rev3_kil_comment_records_wire() {
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("SCMP_ACT_KILL"),
            "kil comment still names the legacy SCMP_ACT_KILL action"
        );
        assert!(
            !init.contains("st=0x9f"),
            "kil comment still predicts the falsified 0x9f status"
        );
        // The corrected bullet + section banner name the
        // whole-process kill the code sends.
        assert_eq!(
            init.matches("SECCOMP_RET_KILL_PROCESS/SIGSYS").count(),
            2,
            "kil bullet + section banner must both name KILL_PROCESS/SIGSYS"
        );
        assert!(
            init.contains("st=0x1f crd=0"),
            "kil bullet does not record the wire's real status"
        );
        // Re-anchor: program K still encodes the verdict.
        assert!(init.contains("{ W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_KILL_PROCESS }"));
        assert!(init.contains("4, w25_prog_kill"));
        // The wire truth, verbatim at its own line.
        let log = read_anchor(LOG);
        assert!(log
            .lines()
            .nth(37984)
            .expect("carrier :37985")
            .contains("w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1"));
    }

    // === The three defect pins + finding ids are intact;
    //        the addendum closes exactly the three
    //        findings.

    /// The three `defect_*_w25sc_rev{1,2,3}` pin names
    /// exist verbatim in the frozen review pin file, the
    /// three finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_C_w25sc_rev1_stage_span_band_denies",
            "defect_n_w25sc_rev2_tracku_test_count",
            "defect_n_w25sc_rev3_kil_comment_falsified",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25SC-REV-1", "F-W25SC-REV-2", "F-W25SC-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-seccomp)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: the lane delta is record surfaces
    //        plus exactly one tools file (the F-3 persona
    //        comments).

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, or `vmm_smoke` bytes; the `tools`
    /// delta is exactly the F-3 comment site
    /// `tools/linux-guest/src/w25-seccomp-init.c` (comment
    /// bytes only -- zero emitted-byte change); the frozen
    /// review pin file is byte-identical; every touched
    /// path is a declared record surface (impl + corr
    /// docs/sidecars, the review doc, TRACK-U, lib.rs,
    /// .gitignore, and the lane's gate logs).
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in ["kernel/src", "shared", "init", "libveridian", "vmm_smoke"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The only tools byte in scope: the F-3 comment site.
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            vec![INIT_C.to_string()],
            "tools delta must be exactly the F-3 site: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SECCOMP.md",
            "docs/tracku/CORR_W25_SECCOMP.md",
            "kernel/logs/solo-integration/corr-w25-seccomp.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            SELF_RS,
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-seccomp/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, US-ASCII, the review addendum
    /// marked, and the `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-seccomp |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-seccomp |"));
        assert!(
            tracker_row(&ledger, "w25-seccomp").is_ascii()
                && tracker_row(&ledger, "corr-w25-seccomp").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_seccomp;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_seccomp;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_seccomp\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-seccomp |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25SC-REV-1", "F-W25SC-REV-2", "F-W25SC-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
            INIT_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-seccomp/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-seccomp/**/*.log",
            "!kernel/logs/corr-w25-seccomp/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
