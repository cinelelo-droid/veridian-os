//! CORRECTIVE leg -- lane `corr-w25-posix-mq` closing the
//! seven findings of the hostile review `rev-w25-posix-mq`
//! (verdict REVISE -- 0c/0M/2m/5n, report
//! `docs/reviews/REVIEW-W25-POSIX-MQ.md`, merged at
//! `0d37c687a` -- the review's own merge and this lane's
//! branch point). The `defect_*_w25mq_rev{1..7}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs` assert
//! the corrected states; zero edits to the review pin file
//! and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum (corr-w25-posix-mq)`
//! section closes the report).
//!
//! Findings + closures (record-domain -- the lane delta
//! carries zero kernel/src/shared/init/libveridian/vmm_smoke
//! bytes; the only test-domain source edit is the persona's
//! own record emit + comments in `w25-mq-init.c`, the
//! review-named fix surface for F-5/F-6):
//!  F-W25MQ-REV-1 (m) -- the counted `w25mq opn a=` mark
//!      emits unconditionally BEFORE the `if (!ok_opn)`
//!      abort check, so an aborted open rides the wire with
//!      both the stage mark and the `w25mq opn fail` line
//!      and still counts opn=1 -- falsifying the doc's
//!      never-count claim (the `opn fail` exclusion binds
//!      only the fail line). CLOSED: the lane doc re-scopes
//!      the claim to the fail-mark level and discloses the
//!      emit order; the persona code is unchanged.
//!  F-W25MQ-REV-2 (m) -- `r_audit_merge32.rs::defect_m_am32_1`
//!      's stale-side needle was healed to the LIVE literal
//!      (unsatisfiable: `matches("limit: <live>") == 1` AND
//!      `!contains("limit: <live>")`). CLOSED: the
//!      stale-side needle names the literal the w25-splice
//!      union superseded -- 4038 at this tip -- so the pin
//!      is satisfiable again; the semantic defect is
//!      re-derived live in `corr_rev2_*` (the frozen rev
//!      pin's 4038-shaped re-anchors ride the
//!      superseded-literal class).
//!  F-W25MQ-REV-3 (n) -- the TRACK-U impl row recorded
//!      "mints `/w25mq`"; the code opens the bare key
//!      `w25mq` ('/' names are -EACCES under this kernel,
//!      the lane's own first-run `opn a=-13`). CLOSED: the
//!      row names the bare key.
//!  F-W25MQ-REV-4 (n) -- the impl sidecar attributed the
//!      hush mark's garble to a pre-mute era; the mark's own
//!      `rc=1` says the mute write landed and the same
//!      shred persists into the :44359 mark. CLOSED: the
//!      annotation names post-mute host-side print
//!      interleave.
//!  F-W25MQ-REV-5 (n) -- init.c comments claimed
//!      mq_getsetattr reports the creation shape on both
//!      descriptions with flags differing by description;
//!      the code reads mqd1 only. CLOSED: the header +
//!      stage comments scope to the mqd1 read-back and
//!      disclose mqd2 is never queried.
//!  F-W25MQ-REV-6 (n) -- the `w25mq nfy rc=` field printed
//!      `n0`, the rt_sigaction return; the mq_notify rc
//!      lived in `r` unprinted. CLOSED: `rc=` prints `r` --
//!      the mq_notify return; `n0` stays captured for the
//!      arm guard and `ok_nfy`.
//!  F-W25MQ-REV-7 (n) -- the heal's mechanical demand bumps
//!      paired wrong arithmetic into two union records:
//!      `r_rev_w25_sysv_shm.rs` `limit: 4037` with demand
//!      151 (its union was 149) and `r_audit_merge32.rs`
//!      "demand 151 = 131 PT_LOAD" (131 PT_LOAD is demand
//!      148). CLOSED: both records pair the honest literals.
//!
//! The lane doc `docs/tracku/W25_POSIX_MQ.md`, the impl
//! sidecar `kernel/logs/solo-integration/w25-posix-mq.cmd.txt`,
//! the impl TRACK-U row, the two heal sites, and init.c are
//! the corrected surfaces; the committed carrier stays the
//! runtime evidence (its wire marks are historical record;
//! the persona emit correction changes the built artifact
//! sha, disclosed in the corr doc + sidecar).
//!
//! Corr doc `docs/tracku/CORR_W25_POSIX_MQ.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-posix-mq.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-posix-mq/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-POSIX-MQ.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_POSIX_MQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-posix-mq.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_POSIX_MQ.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-posix-mq.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mq-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const AUDIT32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const REV_SYSV: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs";
    const MARK: &str = "corr-w25-posix-mq";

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
            .expect("vmm_smoke stage_span limit literal")
    }

    // === F-W25MQ-REV-1: the doc's claim is re-scoped to the
    //        fail-mark level; the emit order is disclosed.

    /// Re-derived: the persona's `opn` stage emit still rides
    /// the wire before its `!ok_opn` abort check (the code is
    /// unchanged -- the fix is claim scope), the census arm
    /// still excludes the `w25mq opn fail` line at both scan
    /// sites, and the lane doc binds the exclusion to the
    /// fail line while disclosing the emit order.
    #[test]
    fn corr_rev1_claim_scoped_to_fail_marks() {
        let init = read_anchor(INIT_C);
        // The defect mechanism is still present and pinned as
        // such: the counted emit precedes the abort check.
        assert!(
            line_idx(&init, "veridian-ldd guest: w25mq opn a=") < line_idx(&init, "w25mq opn fail"),
            "opn emit order changed -- the defect's re-anchor"
        );
        assert!(init.contains("if (!ok_opn)"));
        // `opn` stays the only stage carrying a fail mark.
        for line in init.lines() {
            if line.contains("w25mq ") && line.contains(" fail") {
                assert!(line.contains("opn fail"), "other fail mark: {line}");
            }
        }
        // The census arm excludes the fail line at both sites.
        let leg = read_anchor(LEG_RS);
        let lines: Vec<&str> = leg.lines().collect();
        let mut arms = 0;
        for (i, l) in lines.iter().enumerate() {
            if l.contains("\"w25mq opn \"") {
                arms += 1;
                assert!(
                    lines[i + 1].contains("opn fail"),
                    "w25mq opn arm at :{} lacks the fail exclusion",
                    i + 1
                );
            }
        }
        assert_eq!(arms, 2, "opn arm not at both scan sites");
        // The corrected claim: the exclusion binds the fail
        // line itself, and the emit order is disclosed.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("is excluded from its stage's count"),
            "fail-mark-level claim missing"
        );
        assert!(
            doc.contains("the wire would carry both"),
            "emit-order disclosure missing"
        );
        assert!(
            doc.contains("the exclusion binds the fail line"),
            "exclusion scope not bound to the fail line"
        );
    }

    // === F-W25MQ-REV-2: the am32 stale-side needle names a
    //        superseded literal, never the live one.

    /// Re-derived: `defect_m_am32_1_loader_marker_orphan` keeps
    /// its live census on the extracted limit literal and its
    /// stale-side needle now names the literal the w25-splice
    /// union superseded -- so the pin is satisfiable by
    /// construction. The semantic obligation (the stale side
    /// never names the live literal) is re-derived live: the
    /// frozen rev pin's re-anchors ride the
    /// superseded-literal class.
    #[test]
    fn corr_rev2_stale_needle_not_live() {
        let audit = read_anchor(AUDIT32);
        let loader = read_anchor(LOADER_RS);
        let live = live_stage_span_limit(&loader);
        assert!(audit.contains("defect_m_am32_1_loader_marker_orphan"));
        // The live census still asserts exactly one surviving
        // limit row at the extracted literal.
        assert!(
            audit.contains(&format!("matches(\"limit: {live}\")")),
            "the am32 census no longer tracks the live literal"
        );
        assert_eq!(
            loader.matches(&format!("limit: {live}")).count(),
            1,
            "live limit row census != 1"
        );
        // The semantic defect: the stale-side needle must not
        // name the live literal (that pairing is
        // unsatisfiable by construction).
        assert!(
            !audit.contains(&format!("!loader.contains(\"limit: {live}\")")),
            "stale-side needle names the live literal"
        );
        // And it exists, naming the literal the w25-sysv-sem
        // union superseded (Re-aim corr-w25-sysv-sem: tracked
        // 4038 -> 4039 as the supersession advanced; the
        // sysv-sem merge's mechanical heal had pointed this
        // census at the live literal `loader.matches("limit: 4096" /* heal (w25-heal-derived, needle): stage_span superseded to fence */)`
        // -- unsatisfiable by construction, F-W25SE-REV-4b.
        // Integrator re-aim at the sysv-msq-review merge: the
        // am32 stale-side needle now names 4042, so this
        // re-anchor tracks 4042).
        assert!(
            audit.contains("!loader.contains(\"limit: 4042\")"),
            "the stale-side assert is gone"
        );
        assert_eq!(
            loader.matches("limit: 4042").count(),
            0,
            "a stale 4042 limit row survives in loader.rs"
        );
    }

    // === F-W25MQ-REV-3: the impl row names the bare key.

    /// Re-derived: the persona opens the bare `w25mq` key
    /// (the '/' form provably -EACCES under this kernel per
    /// the lane's own first-run record) and the TRACK-U impl
    /// row now names that same key.
    #[test]
    fn corr_rev3_tracku_row_names_bare_key() {
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25_mq_open(\"w25mq\""));
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-posix-mq");
        assert!(!row.is_empty(), "impl tracker row missing");
        assert!(
            row.contains("mints `w25mq`"),
            "the row does not name the bare key"
        );
        assert!(
            !row.contains("mints `/w25mq`"),
            "TRACK-U row still mints the '/' name"
        );
    }

    // === F-W25MQ-REV-4: the sidecar attributes the byte loss
    //        to the post-mute class.

    /// Re-derived: the carrier's own garbled printk-mute mark
    /// lands before the :44359 echo-off shred with rc=1 (the
    /// mute write succeeded), and the impl sidecar's
    /// annotation now names the post-mute host-side
    /// print-interleave class.
    #[test]
    fn corr_rev4_attribution_post_mute() {
        let log = read_anchor(LOG);
        let mute = line_idx(&log, "prhintk-omute");
        let loss = line_idx(&log, "ver1idian");
        assert!(mute < loss, "mute/loss ordering drifted");
        assert!(log.contains("prhintk-omute  rc=1w"));
        assert!(log.contains("rc=1w"), "mute rc shred missing");
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("post-mute host-side"),
            "sidecar does not name the post-mute class"
        );
        assert!(side.contains("rc=1"), "the mute's rc cite is gone");
        assert!(side.contains("44359"), "the persisting-shred cite is gone");
    }

    // === F-W25MQ-REV-5: init.c scopes the getattr claim to
    //        the mqd1 read-back.

    /// Re-derived: the only getsetattr call still reads mqd1
    /// (mqd2's blocking shape is never queried) and the
    /// header + stage comments now scope the claim to that
    /// single read-back.
    #[test]
    fn corr_rev5_getattr_scoped_to_mqd1() {
        let init = read_anchor(INIT_C);
        // The single call site and its target are the
        // re-anchor -- the code is unchanged.
        assert_eq!(
            init.matches("w25_mq_getsetattr(").count(),
            1,
            "getsetattr call count drifted"
        );
        assert!(init.contains("w25_mq_getsetattr((int)mqd1, 0, &oattr)"));
        assert!(
            !init.contains("w25_mq_getsetattr((int)mqd2"),
            "mqd2 is now read -- the wire shape changed"
        );
        // The comments scope to the mqd1 read-back.
        assert!(init.contains("the creation shape read back on mqd1"));
        assert!(
            init.contains("is never queried"),
            "mqd2's non-read is not disclosed"
        );
    }

    // === F-W25MQ-REV-6: `nfy rc=` reports the mq_notify
    //        return.

    /// Re-derived: the `w25mq nfy rc=` emit prints `r` -- the
    /// last mq_notify return at that point -- with `n0` still
    /// captured from rt_sigaction for the arm guard and
    /// `ok_nfy`. The sigaction rc is no longer mislabeled as
    /// the notify rc.
    #[test]
    fn corr_rev6_nfy_rc_reports_notify() {
        let init = read_anchor(INIT_C);
        // Re-anchors: both calls and the n0 capture exist.
        assert!(init.contains("r = w25_rt_sigaction(W25_SIGUSR1, act, 0);"));
        assert!(init.contains("n0 = r;"));
        assert!(init.contains("r = w25_mq_notify((int)mqd1, &sev);"));
        // `r` at the emit holds the last mq_notify return:
        // the emit follows the second `w25_mq_notify` call.
        let nfy2 = init
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("r = w25_mq_notify("))
            .map(|(i, _)| i)
            .last()
            .expect("re-arm notify call");
        let rc_emit = line_idx(&init, "w25mq nfy rc=");
        assert!(rc_emit > nfy2, "the emit no longer follows the notify");
        // rc= prints `r`; n0 is no longer in the emit window.
        assert_eq!(
            init.lines().nth(rc_emit + 1).unwrap_or("").trim(),
            "mq_ln_long(&ln, r);",
            "nfy rc= does not print the notify return"
        );
        assert!(
            !init
                .lines()
                .skip(rc_emit)
                .take(4)
                .any(|l| l.contains("mq_ln_long(&ln, n0)")),
            "nfy rc= still prints the sigaction rc"
        );
        // n0 stays used: the arm guard and ok_nfy still read
        // it (no dead variable, no new warning class).
        assert!(init.contains("if (n0 == 0 && r == 0)"));
        assert!(init.contains("ok_nfy = n0 == 0"));
    }

    // === F-W25MQ-REV-7: the historical-union comments pair
    //        the honest literals.

    /// Re-derived: `r_rev_w25_sysv_shm.rs`'s union record now
    /// pairs `limit: 4037` with demand 149 (the loader
    /// chain's own sysv-shm union arithmetic: 132 PT_LOAD +
    /// 16 stack + DDENV) and `r_audit_merge32.rs`'s
    /// inotify-union comment pairs 131 PT_LOAD with demand
    /// 148 (131 + 16 + 1).
    #[test]
    fn corr_rev7_heal_comments_pair_honestly() {
        let rev = read_anchor(REV_SYSV);
        let audit = read_anchor(AUDIT32);
        let loader = read_anchor(LOADER_RS);
        // The loader's own union provenance is the arithmetic
        // source: the 4037 band pairs demand 149.
        assert!(loader.contains("demand 149, band 3888..4037"));
        assert!(rev.contains("union `limit: 4037`, demand 149"));
        // The audit32 inotify-union comment pairs 131 PT_LOAD
        // with its real demand: 131 + 16 stack + 1 DDENV = 148.
        assert!(audit.contains("demand 148 = 131 PT_LOAD"));
        // The drifted pairings are gone. (Re-aim
        // corr-w25-sysv-sem: the sysv-sem merge's heal had
        // bumped the defect needles to "`limit: 4037`, demand 153"
        // and "demand 153 = 131 PT_LOAD" -- pairings that
        // were never F-W25MQ-REV-7's; restored to the true 151
        // pairings, F-W25SE-REV-8a.)
        assert!(!rev.contains("`limit: 4037`, demand 150"));
        assert!(!rev.contains("`limit: 4037`, demand 151"));
        assert!(!audit.contains("demand 150 = 131 PT_LOAD"));
        assert!(!audit.contains("demand 151 = 131 PT_LOAD"));
    }

    // === The seven defect pins + finding ids are intact;
    //        the addendum closes exactly the seven findings.

    /// The seven `defect_*_w25mq_revN` pin names exist
    /// verbatim in the frozen review pin file, the seven
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25mq_rev1_abort_counts_stage",
            "defect_m_w25mq_rev2_am32_stale_needle_is_live",
            "defect_n_w25mq_rev3_tracku_minted_name",
            "defect_n_w25mq_rev4_mute_mark_attribution",
            "defect_n_w25mq_rev5_getattr_both_claim",
            "defect_n_w25mq_rev6_nfy_rc_mislabel",
            "defect_n_w25mq_rev7_heal_comment_arithmetic",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25MQ-REV-1",
            "F-W25MQ-REV-2",
            "F-W25MQ-REV-3",
            "F-W25MQ-REV-4",
            "F-W25MQ-REV-5",
            "F-W25MQ-REV-6",
            "F-W25MQ-REV-7",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-posix-mq)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            7,
            "the addendum must close exactly the seven findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the only tools byte is the
    //        review-named init.c fix surface.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`, or
    /// `vmm_smoke` bytes; `tools` delta is exactly the
    /// review-named `tools/linux-guest/src/w25-mq-init.c`
    /// (F-5/F-6 fix surface); the frozen review pin file is
    /// byte-identical; every touched path is a declared
    /// record surface.
    #[test]
    fn corr_scope_record_surfaces_only() {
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
        // The only test-domain source edit is the persona's
        // own record emit + comments -- the surface the
        // review's fix column names for F-5 and F-6.
        assert_eq!(
            diff_names(&base, &["tools"]),
            vec![INIT_C.to_string()],
            "tools delta is not exactly the named fix surface"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-POSIX-MQ.md",
            "docs/tracku/CORR_W25_POSIX_MQ.md",
            "docs/tracku/W25_POSIX_MQ.md",
            "kernel/logs/solo-integration/corr-w25-posix-mq.cmd.txt",
            "kernel/logs/solo-integration/w25-posix-mq.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs",
            INIT_C,
            AUDIT32,
            REV_SYSV,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-posix-mq/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, US-ASCII, the review addendum marked, and the
    /// `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-posix-mq |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-posix-mq |"));
        assert!(
            tracker_row(&ledger, "w25-posix-mq").is_ascii()
                && tracker_row(&ledger, "corr-w25-posix-mq").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_posix_mq;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_posix_mq;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_posix_mq\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-posix-mq |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25MQ-REV-1",
            "F-W25MQ-REV-2",
            "F-W25MQ-REV-3",
            "F-W25MQ-REV-4",
            "F-W25MQ-REV-5",
            "F-W25MQ-REV-6",
            "F-W25MQ-REV-7",
        ] {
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
        // kernel/logs/corr-w25-posix-mq/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-posix-mq/**/*.log",
            "!kernel/logs/corr-w25-posix-mq/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
