//! CORRECTIVE leg -- lane `corr-w25-sysv-msq` closing the
//! two findings of the hostile review `rev-w25-sysv-msq`
//! (verdict REVISE -- 0c/0M/1m/1n, report
//! `docs/reviews/REVIEW-W25-SYSV-MSQ.md`, merged at
//! `36c8ac12e`). The `defect_*_w25sm_rev{1,2}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_sysv_msq.rs` assert
//! the corrected states; the review pin file is byte-
//! identical (zero edits) and the review doc's findings are
//! untouched (an append-only `## Corrective addendum
//! (corr-w25-sysv-msq)` section closes the report).
//!
//! Findings + closures (record-domain only -- the lane
//! delta carries zero code bytes):
//!  F-W25MSQ-REV-1 (n) -- the uncounted hush chain was
//!      misordered + under-disclosed: the FIRST hush emit
//!      is `w25nz printk-mute` (persona init.c :104, before
//!      `w25nz echo-off` :117), which landed at carrier
//!      :43187 mangled worst of the three
//!      (`[guest] ?veridian-ldd guest:e w25ncz
//!      prhintk-omute  rc=1w`); TRACK-U called :44359
//!      `echo-off` the first and no surface named :43187.
//!      CLOSED: all three claims surfaces (impl sidecar,
//!      TRACK-U impl row, lane doc) enumerate the
//!      three-mark chain in emit order -- printk-mute
//!      :43187 -> echo-off :44359 -> mounts :45348 -- and
//!      name :43187 the first hush mark with its mangled
//!      wire form quoted verbatim (the wire bytes are the
//!      evidence; the fix corrects the documents' claims
//!      about them, never the log).
//!  F-W25MSQ-REV-2 (m, integrator-owned) -- the post-merge
//!      heal `01789650c` re-committed the live-literal
//!      class in `r_corr_w25_posix_mq::
//!      corr_rev2_stale_needle_not_live`. CLOSED as
//!      healed-by-integrator: merge `36c8ac12e` re-aimed
//!      the stale-side needles to superseded literals
//!      (`loader.matches("limit: 4042") == 0`;
//!      `!loader.contains("limit: 4042")` tracking am32's
//!      own stale needle) -- the pin is satisfiable again
//!      and green at tip. Residual, recorded not chased:
//!      the frozen defect pin's own cut-time re-anchor
//!      asserts the buggy shape
//!      `loader.matches("limit: 4043")` is present, which
//!      the heal falsified -- unsatisfiable by
//!      construction (the m-AM34-1 self-contradiction
//!      class), red at both paired ends, never edited.
//!
//! Both closures are claim-text on
//! `docs/tracku/W25_SYSV_MSQ.md`,
//! `kernel/logs/solo-integration/w25-sysv-msq.cmd.txt`,
//! `TRACK-U-NATIVE-USERLAND.md`, and the review doc's
//! append-only addendum; no corrective carrier re-run is
//! owed (wire bytes unchanged) and the committed carrier
//! (`kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log`)
//! stays the runtime evidence under the frozen pins. Zero
//! `kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`/
//! `tools` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_SYSV_MSQ.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-sysv-msq.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-sysv-msq/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sysv_msq.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_msq.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSV-MSQ.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SYSV_MSQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-sysv-msq.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_MSQ.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-msq.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvmsq-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const CORR_MQ: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs";
    const AUDIT32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const MARK: &str = "corr-w25-sysv-msq";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`36c8ac12e`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `4fc4e7a4d`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "3f74c3e7788380161e9ce072b0c6c968915feccf";
    fn merge_base() -> String {
        "36c8ac12e2713296c2d3f2d9f24d9d5a40fa60ae".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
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

    // === F-W25MSQ-REV-1: the uncounted hush chain is
    //        enumerated in emit order on every claims
    //        surface, with :43187 named the first hush mark
    //        and its mangled wire form quoted verbatim.

    /// Re-derived: the wire state is unchanged (:43187
    /// carries the mangled mute mark, :44359 echo-off,
    /// :45348 mounts), the persona still emits printk-mute
    /// before echo-off before mounts, and all three claims
    /// surfaces now enumerate the chain in that order --
    /// each names :43187 + `printk-mute`, quotes the
    /// mangled `w25ncz prhintk-omute` wire bytes verbatim,
    /// and no line binding "first hush mark" leaves the
    /// mute mark unnamed.
    #[test]
    fn corr_rev1_hush_chain_disclosed() {
        let log = read_anchor(LOG);
        // Re-anchors: the wire state is what it is (the
        // carrier is the evidence -- never repaired).
        assert!(
            line_at(&log, 43_187).contains("w25ncz prhintk-omute"),
            "the mangled printk-mute mark moved off :43187"
        );
        assert!(
            line_at(&log, 44_359).contains("w25nz echo-off rc=0"),
            "echo-off mark moved off :44359"
        );
        assert!(
            line_at(&log, 45_348).contains("w25nz mounts="),
            "mounts mark moved off :45348"
        );
        // The persona emits printk-mute BEFORE echo-off
        // BEFORE mounts.
        let init = read_anchor(INIT_C);
        let mute = line_idx(&init, "w25nz printk-mute");
        let echo = line_idx(&init, "w25nz echo-off rc=");
        let mounts = line_idx(&init, "w25nz mounts=");
        assert!(
            mute < echo && echo < mounts,
            "persona hush emit order changed"
        );
        // Every claims surface names :43187, printk-mute,
        // and the verbatim mangled wire form, and no
        // "first hush mark" phrase leaves the mute mark
        // unnamed.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-sysv-msq");
        for (surf, name) in [
            (read_anchor(LANE_SIDECAR), "impl sidecar"),
            (row.to_string(), "TRACK-U impl row"),
            (read_anchor(LANE_DOC), "lane doc"),
        ] {
            assert!(surf.contains("43187"), "{name} omits :43187");
            assert!(surf.contains("printk-mute"), "{name} omits printk-mute");
            // The mangled wire form must be recorded
            // verbatim -- prose may line-wrap it, so the
            // needle is checked on the flattened text
            // (token order + adjacency preserved).
            let flat = surf.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                flat.contains("w25ncz prhintk-omute"),
                "{name} omits the verbatim mangled wire form"
            );
            let low = surf.to_lowercase();
            let mut at = 0;
            while let Some(hit) = low[at..].find("first hush mark") {
                let win_end = (at + hit + 160).min(surf.len());
                let win = &low[at + hit..win_end];
                assert!(
                    win.contains("43187") || win.contains("printk-mute"),
                    "{name} calls something other than :43187 the first \
                     hush mark: {win}"
                );
                at += hit + 15;
            }
        }
        // The defect pin's own FIXED disjunct on the impl
        // row holds: the row names :43187.
        assert!(
            row.contains("43187") || !row.contains("the first hush mark"),
            "TRACK-U still calls :44359 the first hush mark"
        );
    }

    // === F-W25MSQ-REV-2: healed by the integrator in the
    //        review's own merge -- the stale-side needles
    //        name superseded literals, never the live one;
    //        the frozen pin's cut-time re-anchor stays red
    //        at both ends (m-AM34-1 class, never edited).

    /// Re-derived: `r_corr_w25_posix_mq::corr_rev2` now
    /// cross-checks a superseded literal (`limit: 4042`,
    /// never the live `limit: 4043`), its audit-side assert
    /// names am32's own current stale needle, the live
    /// literal re-extracts to 4043, and the frozen defect
    /// pin's FIXED-side asserts hold at tip -- while its
    /// cut-time re-anchor still asserts the pre-heal buggy
    /// shape (the recorded residual).
    #[test]
    fn corr_rev2_healed_by_integrator() {
        let corr = read_anchor(CORR_MQ);
        let loader = read_anchor(LOADER_RS);
        let live = live_stage_span_limit(&loader);
        assert_eq!(live, "4096", "live literal moved off 4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L989): quoted->"4096", 4043->4096, quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        // The healed tail cross-check counts a superseded
        // literal, never the live one.
        assert!(
            corr.contains("loader.matches(\"limit: 4042\")"),
            "corr_rev2 tail cross-check no longer names 4042"
        );
        assert!(
            !corr.contains(&format!("loader.matches(\"limit: {live}\")")),
            "corr_rev2 tail cross-check re-committed the live \
             literal {live}"
        );
        // am32's own stale-side needle names 4042, and the
        // corr pin's audit-side assert tracks it.
        let audit = read_anchor(AUDIT32);
        assert!(
            audit.contains("!loader.contains(\"limit: 4042\")"),
            "am32 stale-side needle no longer names 4042"
        );
        let needle_pos = audit
            .find("!loader.contains(\"limit: ")
            .expect("am32 stale-side needle missing");
        let stale: String = audit[needle_pos + 25..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        assert!(!stale.is_empty(), "could not parse stale literal");
        assert!(
            corr.contains(&format!("!loader.contains(\\\"limit: {}\\\")", stale)),
            "corr_rev2 audit-side assert does not name the \
             current stale literal {stale}"
        );
        // The frozen defect pin's cut-time re-anchor still
        // asserts the buggy pre-heal shape -- unsatisfiable
        // post-heal, the m-AM34-1 self-contradiction class
        // (red at both paired ends; the assertion is never
        // edited).
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("corr.contains(\"loader.matches(\\\"limit: 4043\\\")\")"),
            "the frozen defect pin's cut-time re-anchor is gone"
        );
    }

    // === The two defect pins + finding ids are intact; the
    //        addendum closes exactly the two findings.

    /// The two `defect_*_w25sm_revN` pin names exist
    /// verbatim in the frozen review pin file, the two
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25sm_rev1_hush_first_mark_misnamed",
            "defect_m_w25sm_rev2_heal_live_literal_recommitted",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25MSQ-REV-1", "F-W25MSQ-REV-2"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-sysv-msq)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "the addendum must close exactly the two findings"
        );
    }

    // === Scope guard: record surfaces only -- zero code
    //        bytes anywhere in the lane delta.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, `vmm_smoke`, or `tools` bytes; the
    /// frozen review pin file is byte-identical; every
    /// touched path is a declared record surface.
    #[test]
    fn corr_scope_record_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "init",
            "libveridian",
            "vmm_smoke",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SYSV-MSQ.md",
            "docs/tracku/CORR_W25_SYSV_MSQ.md",
            "docs/tracku/W25_SYSV_MSQ.md",
            "kernel/logs/solo-integration/corr-w25-sysv-msq.cmd.txt",
            "kernel/logs/solo-integration/w25-sysv-msq.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_sysv_msq.rs",
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-sysv-msq/"),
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
            last_row.starts_with("| corr-w25-sysv-msq |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-sysv-msq |"));
        assert!(
            tracker_row(&ledger, "w25-sysv-msq").is_ascii()
                && tracker_row(&ledger, "corr-w25-sysv-msq").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_sysv_msq;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sysv_msq;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_sysv_msq\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-sysv-msq |\""), "ROWS admit");
        // The corr MODS insert sits ASCII-sorted between the
        // splice and shm corr pins; the ROWS insert sits
        // pair-adjacent after the rev row.
        assert!(
            lib.find("\"r_corr_w25_splice\"").unwrap()
                < lib.find("\"r_corr_w25_sysv_msq\"").unwrap()
                && lib.find("\"r_corr_w25_sysv_msq\"").unwrap()
                    < lib.find("\"r_corr_w25_sysv_shm\"").unwrap(),
            "MODS insert not ASCII-sorted"
        );
        assert!(
            lib.find("\"| w25-sysv-msq-rev |\"").unwrap()
                < lib.find("\"| corr-w25-sysv-msq |\"").unwrap()
                && lib.find("\"| corr-w25-sysv-msq |\"").unwrap()
                    < lib.find("\"| w25-sysv-sem |\"").unwrap(),
            "ROWS insert not pair-adjacent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MSQ-REV-1", "F-W25MSQ-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-sysv-msq/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sysv-msq/**/*.log",
            "!kernel/logs/corr-w25-sysv-msq/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
