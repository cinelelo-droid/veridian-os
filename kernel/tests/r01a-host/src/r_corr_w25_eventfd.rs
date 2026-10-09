//! CORRECTIVE leg -- lane `corr-w25-eventfd` closing the
//! three findings of the hostile review `rev-w25-eventfd`
//! (verdict REVISE -- 0c/0M/0m/3n, report
//! `docs/reviews/REVIEW-W25-EVENTFD.md`, merged at
//! `df79c9ef7`). The `defect_n_w25efd_rev{1..3}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_eventfd.rs` assert
//! the corrected states; all three flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-eventfd)` section closes the report).
//!
//! Findings + closures (record-domain only -- the lane
//! delta carries zero code bytes):
//!  F-W25EFD-REV-1 (n) -- three of the four guarded stages
//!      emit the counted stage mark BEFORE their own fail
//!      check (`w25ef efd fd=` :219 < `if (efd < 0)` :224;
//!      `sem fd=` :347 < `if (mfd < 0)` :352; `tfd fd=`
//!      :457 < `if (tfd < 0)` :462), so an aborted mint
//!      still posts census=1 -- the arm exclusion dedups
//!      the fail line only. `frk` alone is clean (`c < 0`
//!      :397 precedes the `w25ef frk rc=` emit :404).
//!      CLOSED: the lane doc's census claim is re-scoped to
//!      the fail-mark level and discloses the
//!      emit-before-check order verbatim.
//!  F-W25EFD-REV-2 (n) -- "served sibling censuses ...
//!      (all-zero fields)" is falsified by this carrier's
//!      own census block (`w25fp` `stq=250` :114681,
//!      `w25fm` `stq=54` :114682, `w25rtc` `drd=30`
//!      :114676, `w25mf` sentinels :114680, `w18`
//!      `samples=1` :114695, `w23` `ipi=28` :114658,
//!      `w19sb` `exits=19478` :114672, `w21` `efer_ok=2`
//!      :114673, ...); the phrase also propagated into the
//!      impl's TRACK-U row. CLOSED: the impl sidecar + the
//!      `| w25-eventfd |` row scope the claim to the
//!      genuinely zero-fielded sets and name the live
//!      siblings' nonzero counts verbatim.
//!  F-W25EFD-REV-3 (n) -- the `one` leg presets
//!      `cur.it_interval = {1,1}` before
//!      `w25_timerfd_gettime` but `one_ok` re-checks only
//!      `it_value` -- the interval half of the spent-spec
//!      record is unverified. CLOSED: the record
//!      (impl sidecar + lane doc) re-scopes to the asserted
//!      `it_value` field and discloses the preset-dirtied
//!      interval half as a silent-pass guard `one_ok` does
//!      not re-check.
//!
//! All three are claim-text corrections on
//! `docs/tracku/W25_EVENTFD.md`,
//! `kernel/logs/solo-integration/w25-eventfd.cmd.txt`, and
//! `TRACK-U-NATIVE-USERLAND.md`; no corrective carrier
//! re-run is owed (wire bytes unchanged) and the committed
//! carrier stays the runtime evidence under the frozen
//! pins. Zero `kernel/src`/`shared`/`init`/`libveridian`/
//! `vmm_smoke`/`tools` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_EVENTFD.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-eventfd.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-eventfd/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_eventfd.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_eventfd.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-EVENTFD.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_EVENTFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-eventfd.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_EVENTFD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-eventfd.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-eventfd-init.c";
    const MARK: &str = "corr-w25-eventfd";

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
    /// (`df79c9ef7`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `2bc961864`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "57260240a71f8677a9b078d24e1fcdc23ffd11dc";
    fn merge_base() -> String {
        "df79c9ef709b7d63a3b25d5c7d5854f35d649d81".to_string()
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

    // === F-W25EFD-REV-1: the doc claim is re-scoped to the
    //        fail-mark level with the emit order disclosed.

    /// Re-derived: efd/sem/tfd still emit the counted stage
    /// mark before their fail branches (the code is
    /// unchanged -- the fix is claim scope), `frk` stays the
    /// clean control, the census arms still exclude the
    /// `<stage> fail` lines at both scan sites, and the doc
    /// now binds the exclusion to the fail line and
    /// discloses the emit-before-check order.
    #[test]
    fn corr_rev1_fail_line_scope_disclosed() {
        let init = read_anchor(INIT_C);
        // The buggy order re-anchored per stage so the
        // re-scope can't pass vacuously.
        for (emit, check) in [
            ("veridian-ldd guest: w25ef efd fd=", "if (efd < 0)"),
            ("veridian-ldd guest: w25ef sem fd=", "if (mfd < 0)"),
            ("veridian-ldd guest: w25ef tfd fd=", "if (tfd < 0)"),
        ] {
            assert!(
                line_idx(&init, emit) < line_idx(&init, check),
                "{emit} no longer precedes {check} -- the defect's re-anchor"
            );
        }
        // The frk control stays clean: its check precedes
        // the emit.
        let frk_check = line_idx(&init, "if (c < 0)");
        let frk_emit = line_idx(&init, "veridian-ldd guest: w25ef frk rc=");
        assert!(frk_check < frk_emit, "frk emit order regressed");
        // The arm exclusions still guard the fail lines at
        // both scan sites.
        let leg = read_anchor(LEG_RS);
        for fail in ["efd fail", "sem fail", "frk fail", "tfd fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The corrected claim: fail-line scope + the emit
        // order disclosed + the clean frk control named.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("line is excluded from its") && doc.contains("stage's count."),
            "fail-mark-level claim missing"
        );
        assert!(
            doc.contains("emits unconditionally") && doc.contains("BEFORE"),
            "emit-before-check disclosure missing"
        );
        assert!(
            doc.contains("stage still counts"),
            "the surviving stage mark is undisclosed"
        );
        assert!(
            doc.contains("emits only on"),
            "the clean frk control is undisclosed"
        );
        assert!(doc.contains("w25ef done"), "census paragraph gone");
        // The falsified stage-level claim is gone.
        assert!(
            !doc.contains("an abort mark can never count as"),
            "the falsified claim still on record"
        );
    }

    // === F-W25EFD-REV-2: the sibling-census claim is
    //        scoped to the zero-fielded sets on both record
    //        surfaces.

    /// Re-derived: this carrier's own census block reports
    /// nonzero sibling counts (the staged-feed consumers
    /// `w25fp` `stq=250` :114681 + `w25fm` `stq=54` :114682,
    /// `w25rtc` `drd=30` :114676, `w23` `ipi=28` :114658,
    /// `w19sb` `exits=19478` :114672, `w21` `efer_ok=2`
    /// :114673) alongside the genuinely zero-fielded sets
    /// (the fifo-shape `w25fp` :114688 among them), and
    /// both the impl sidecar and the `| w25-eventfd |` row
    /// now scope the byte-identical-shape claim to the
    /// zero-fielded sets with the nonzero counts named.
    #[test]
    fn corr_rev2_sibling_census_scoped() {
        let log = read_anchor(LOG);
        // Re-anchors: the falsifying censuses are real.
        assert!(line_at(&log, 114681).contains("w25fp done:"));
        assert!(line_at(&log, 114681).contains("stq=250"));
        assert!(line_at(&log, 114682).contains("w25fm done:"));
        assert!(line_at(&log, 114682).contains("stq=54"));
        assert!(line_at(&log, 114676).contains("w25rtc done:"));
        assert!(line_at(&log, 114676).contains("drd=30"));
        assert!(line_at(&log, 114680).contains("w25mf done:"));
        assert!(line_at(&log, 114680).contains("18446744073709551615"));
        assert!(line_at(&log, 114695).contains("samples=1"));
        assert!(line_at(&log, 114658).contains("ipi=28"));
        assert!(line_at(&log, 114672).contains("exits=19478"));
        assert!(line_at(&log, 114673).contains("efer_ok=2"));
        // A genuinely zero-fielded sibling set, for
        // contrast: the fifo-shape w25fp census.
        assert!(line_at(&log, 114688).contains("w25fp done:"));
        assert!(line_at(&log, 114688).contains("all=0"));
        // The corrected sidecar claim: scoped to the
        // zero-fielded sets, the nonzero counts named.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("all-zero fields"),
            "the falsified all-zero claim still on the sidecar"
        );
        assert!(
            side.contains("zero-fielded"),
            "the sidecar does not name the zero-fielded sets"
        );
        assert!(
            side.contains("stq=250") && side.contains("stq=54"),
            "the nonzero staged-feed consumers are undisclosed"
        );
        // The corrected impl row: same scoping, no
        // all-zero claim anywhere on the row.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-eventfd");
        assert!(!row.is_empty(), "impl tracker row missing");
        assert!(
            !row.contains("all-zero"),
            "the falsified all-zero claim still on the impl row"
        );
        assert!(
            row.contains("zero-fielded"),
            "the row does not name the zero-fielded sets"
        );
        assert!(
            row.contains("stq=250") && row.contains("stq=54"),
            "the nonzero staged-feed consumers are undisclosed on the row"
        );
    }

    // === F-W25EFD-REV-3: the `one` leg's spent-spec record
    //        is re-scoped to the asserted it_value field.

    /// Re-derived: `cur.it_interval` is still preset to
    /// {1,1} before the gettime call and the `one_ok`
    /// conjunct still re-checks `it_value` only (the code
    /// is unchanged -- the fix is record scope), and the
    /// impl sidecar + lane doc now record the spent spec at
    /// the it_value level with the interval half disclosed
    /// as the unverified preset-guard.
    #[test]
    fn corr_rev3_interval_scoped_to_it_value() {
        let init = read_anchor(INIT_C);
        // The preset-then-unverified shape re-anchored --
        // the fix is record scope, not code.
        let preset = line_idx(&init, "cur.it_interval.tv_sec = 1;");
        let gettime = line_idx(&init, "v3 = w25_timerfd_gettime((int)tfd, &cur);");
        let conjunct = line_idx(&init, "one_ok = e1 == W25_POLLIN");
        assert!(preset < gettime && gettime < conjunct);
        assert!(init.contains("cur.it_value.tv_sec == 0"));
        // The conjunct still checks it_value only -- the
        // record no longer claims the whole spec.
        let mut conj_text = String::new();
        for l in init.lines().skip(conjunct) {
            match l.find(';') {
                Some(end) => {
                    conj_text.push_str(&l[..end]);
                    break;
                }
                None => conj_text.push_str(l),
            }
        }
        assert!(conj_text.contains("it_value.tv_sec == 0"));
        assert!(
            !conj_text.contains("it_interval.tv_sec == 0"),
            "the conjunct gained an interval check -- re-derive"
        );
        // The corrected record on both surfaces.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("spent spec all-zero"),
            "the whole-spec claim still on the sidecar"
        );
        assert!(
            side.contains("it_value all-zero") || side.contains("it_value` all-zero"),
            "the sidecar is not scoped to it_value"
        );
        assert!(
            side.contains("it_interval"),
            "the unverified interval half is undisclosed"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("spent spec all-zero"),
            "the whole-spec claim still on the lane doc"
        );
        assert!(
            doc.contains("it_value") && doc.contains("it_interval"),
            "the lane doc does not scope the record to it_value"
        );
    }

    // === The three defect pins + finding ids are intact;
    //        the addendum closes exactly the three
    //        findings.

    /// The three `defect_n_w25efd_revN` pin names exist
    /// verbatim in the frozen review pin file, the three
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25efd_rev1_abort_still_counts_stage",
            "defect_n_w25efd_rev2_sibling_censuses_not_all_zero",
            "defect_n_w25efd_rev3_one_interval_unverified",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25EFD-REV-1", "F-W25EFD-REV-2", "F-W25EFD-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-eventfd)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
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
            "docs/reviews/REVIEW-W25-EVENTFD.md",
            "docs/tracku/CORR_W25_EVENTFD.md",
            "docs/tracku/W25_EVENTFD.md",
            "kernel/logs/solo-integration/corr-w25-eventfd.cmd.txt",
            "kernel/logs/solo-integration/w25-eventfd.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_eventfd.rs",
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-eventfd/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr
    /// doc, sidecar, US-ASCII, the review addendum marked,
    /// and the `.gitignore` negations for the lane's gate
    /// logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-eventfd |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-eventfd |"));
        assert!(
            tracker_row(&ledger, "w25-eventfd").is_ascii()
                && tracker_row(&ledger, "corr-w25-eventfd").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_eventfd;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_eventfd;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_eventfd\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-eventfd |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25EFD-REV-1", "F-W25EFD-REV-2", "F-W25EFD-REV-3"] {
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
        // kernel/logs/corr-w25-eventfd/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-eventfd/**/*.log",
            "!kernel/logs/corr-w25-eventfd/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
