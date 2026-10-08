//! CORRECTIVE leg -- lane `corr-w25-sysv-sem` closing the
//! eight findings of the hostile review `rev-w25-sysv-sem`
//! (verdict REVISE -- 0c/0M/4m/4n, report
//! `docs/reviews/REVIEW-W25-SYSV-SEM.md`, merged at
//! `62a270504`). The `defect_{m,n}_w25se_rev{1..8}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs` assert
//! the corrected states. Zero edits to the review pin file
//! and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum (corr-w25-sysv-sem)`
//! section closes the report).
//!
//! Findings + closures:
//!  F-W25SE-REV-1 (m) -- the doc + sidecar described the
//!      mno batch as `{s0 -1, s3 0|NOWAIT, s1 -1}` "middle
//!      op refuses"; the real batch is `{s0 -1, s1 +2,
//!      s2 0|NOWAIT}` with the refusal on the LAST op.
//!      CLOSED record-domain: both surfaces name the real
//!      batch.
//!  F-W25SE-REV-2 (m) -- `w25se get id=` / `w25se sal rc=`
//!      emitted unconditionally BEFORE their abort checks,
//!      so an ENOSYS abort still posted census=1. CLOSED by
//!      real fix: both emits now sit behind the abort
//!      checks in `w25-sysvsem-init.c` (the frk/fr2 shape --
//!      the fail mark inside the failure branch, the counted
//!      stage mark after it).
//!  F-W25SE-REV-3 (m) -- the doc claimed an 88-byte
//!      semid64_ds (ctime +56, nsems +64); the real x86_64
//!      record is 104 bytes (ctime +64, nsems +80) and
//!      TRACK-U repeated "88-byte-wide". CLOSED
//!      record-domain: all surfaces name the 104-byte
//!      layout.
//!  F-W25SE-REV-4 (m) -- the sysv-sem merge's mechanical
//!      stage_span heal wrote live-literal substitutions
//!      onto stale-side surfaces (the eventfd verbatim
//!      needle, the corr_rev2 tail, the am32
//!      contradiction). The am32-side half was already
//!      re-aimed by the integrator's own later heal
//!      (stale-side at 4042) -- the healed-by-integrator
//!      class. CLOSED: the eventfd needle is restored to
//!      its verbatim 151 measure, corr_rev2's tail names
//!      the superseded literal 4039, and the am32
//!      stale-side is restored to 4039 (the literal the
//!      sysv-sem union superseded) with the integrator's
//!      4042 step folded into the comment chain.
//!  F-W25SE-REV-5 (n) -- the doc attributed the fail-line
//!      exclusion to "a trailing space" (the `!contains`
//!      guards do it -- `w25se get fail` contains `w25se
//!      get `) and miscounted the fail marks (five exist;
//!      `w25se pipe fail` rides the uncounted `w25se pipe `
//!      stem). CLOSED: the paragraph attributes the
//!      exclusion to the guards and reconciles five real
//!      fail marks with the four counted-stage guards.
//!  F-W25SE-REV-6 (n) -- the doc asserted "printk is muted"
//!      while the `w25ez printk-mute` mark never reached the
//!      carrier (mounts=0 + echo-off landed; the emit sits
//!      inside `if (fd >= 0)` on /proc/sys/kernel/printk).
//!      CLOSED: the claim is re-scoped to
//!      attempted-but-unevidenced.
//!  F-W25SE-REV-7 (n) -- the sidecar recorded three
//!      -Wunused-function warnings including w25_nanosleep;
//!      this persona calls it twice, so the real -Os build
//!      emits exactly two (w25_execve + w25_dup2).
//!      CLOSED: the record names this build's two-warning
//!      set, re-verified on the pack script's real -Os
//!      compile.
//!  F-W25SE-REV-8 (n) -- the same heal drifted
//!      defect-detection needles + comments: corr_rev7's
//!      guards tested `demand 153` pairings that were never
//!      F-W25MQ-REV-7's (the true pairings are 151) and ///
//!      comments in r_rev_w25_splice / r_rev_w25_signalfd /
//!      r_w25_eventfd paired demand 153 with bands
//!      3888..4039/3888..4040. CLOSED: the guards test the
//!      151 pairings again and every comment pairs honest
//!      arithmetic (the drifted literals stay quoted
//!      verbatim inside `Re-aim (corr-w25-sysv-sem)` labels
//!      where the review's re-anchors still name them).
//!
//! Seven findings are claim-text corrections; F-2 is the
//! lane's only code bytes (`w25-sysvsem-init.c` emit
//! reorder -- the happy-path wire marks are byte-identical,
//! so the committed carrier stays the runtime evidence; the
//! green pin `stage_emit_ordering_rederived`, which pins
//! the defect ordering itself, goes honestly red and is
//! classified in the corr doc + sidecar, not edited).
//!
//! Corr doc `docs/tracku/CORR_W25_SYSV_SEM.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-sysv-sem.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-sysv-sem/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sysv_sem.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSV-SEM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SYSV_SEM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-sysv-sem.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_SEM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-sem.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvsem-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvsem-uart.h";
    const EVENTFD_PIN: &str = "kernel/tests/r01a-host/src/r_w25_eventfd.rs";
    const CORR_MQ: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs";
    const AUDIT32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const REV_SPLICE: &str = "kernel/tests/r01a-host/src/r_rev_w25_splice.rs";
    const REV_SIGFD: &str = "kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs";
    const MARK: &str = "corr-w25-sysv-sem";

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

    // === F-W25SE-REV-1: doc + sidecar name the real mno
    //        batch `{s0 -1, s1 +2, s2 0|NOWAIT}` with the
    //        refusal on the last op.

    /// Re-derived: the persona really arms the batch
    /// {s0 -1, s1 +2, s2 0|NOWAIT} (the ops[] sites are the
    /// re-anchor), and both record surfaces now name it with
    /// the refusal on the LAST op -- the described-batch and
    /// middle-op literals are gone.
    #[test]
    fn corr_rev1_mno_batch_recorded() {
        let init = read_anchor(INIT_C);
        // The real batch, re-anchored at the ops sites.
        for needle in [
            "ops[0].sem_num = 0;",
            "ops[0].sem_op = -1;",
            "ops[1].sem_num = 1;",
            "ops[1].sem_op = 2;",
            "ops[2].sem_num = 2;",
            "ops[2].sem_op = 0;",
            "ops[2].sem_flg = W25_IPC_NOWAIT;",
            "w25_semop(semid, ops, 3)",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("s1 +2,"), "doc batch ops drifted");
        assert!(
            doc.contains("s2 0|NOWAIT} whose last op refuses"),
            "doc does not name the real batch + refusal position"
        );
        assert!(
            !doc.contains("s3 0|NOWAIT") && !doc.contains("whose middle op refuses"),
            "doc still describes the wrong batch"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("s1 +2, s2 0|NOWAIT"),
            "sidecar does not name the real batch"
        );
        assert!(
            !side.contains("s3 0|NOWAIT") && !side.contains("middle op"),
            "sidecar still describes the wrong batch"
        );
    }

    // === F-W25SE-REV-2: both counted-stage emits sit behind
    //        their abort checks (the frk/fr2 shape).

    /// Re-derived by real fix: `w25se get id=` now emits after
    /// `w25se get fail rc=`'s abort branch and `w25se sal rc=`
    /// after `w25se sal fail rc=`'s -- an aborted leg carries
    /// only the fail mark. frk/fr2 stay the reference shape
    /// (fail inside `if (c < 0)` before the success emit), and
    /// the census arms still count the stage stems while
    /// excluding the four fail lines at both scan sites.
    #[test]
    fn corr_rev2_emits_behind_abort_checks() {
        let init = read_anchor(INIT_C);
        // The corrected ordering, re-anchored on real emits.
        let get_emit = line_idx(&init, "veridian-ldd guest: w25se get id=");
        let get_fail = line_idx(&init, "veridian-ldd guest: w25se get fail rc=");
        assert!(
            get_emit > get_fail,
            "get emit still precedes its abort check"
        );
        let sal_emit = line_idx(&init, "veridian-ldd guest: w25se sal rc=");
        let sal_fail = line_idx(&init, "veridian-ldd guest: w25se sal fail rc=");
        assert!(
            sal_emit > sal_fail,
            "sal emit still precedes its abort check"
        );
        // The frk/fr2 reference shape is unchanged.
        assert!(
            line_idx(&init, "veridian-ldd guest: w25se frk fail")
                < line_idx(&init, "veridian-ldd guest: w25se frk rc="),
            "frk fail emit not inside the failure branch"
        );
        assert!(
            line_idx(&init, "veridian-ldd guest: w25se fr2 fail")
                < line_idx(&init, "veridian-ldd guest: w25se fr2 rc="),
            "fr2 fail emit not inside the failure branch"
        );
        // The arms still guard the four fail lines at both
        // sites (the stems and the exclusions are unchanged).
        let leg = read_anchor(LEG_RS);
        for stem in ["\"w25se get \"", "\"w25se sal \""] {
            assert!(leg.contains(stem), "linux_leg.rs missing {stem}");
        }
        for fail in ["get fail", "sal fail", "frk fail", "fr2 fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    // === F-W25SE-REV-3: the semid64_ds record names the real
    //        104-byte layout (ctime +64, nsems +80).

    /// Re-derived: the lane's own uart.h mirror is the 104-byte
    /// record (sem_nsems at +80 behind the ctime field), the
    /// doc names the real layout, and TRACK-U's impl row no
    /// longer repeats "88-byte-wide".
    #[test]
    fn corr_rev3_semid_ds_recorded_104() {
        let uart = read_anchor(UART_H);
        assert!(uart.contains("struct w25_semid_ds"));
        assert!(uart.contains("unsigned long sem_nsems;"));
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("104-byte") && doc.contains("ctime at +64"),
            "doc does not name the 104-byte/+64 record"
        );
        assert!(
            doc.contains("nsems u64 at +80"),
            "doc does not name nsems at +80"
        );
        for lit in ["88-byte", "ctime at +56", "nsems u64 at +64"] {
            assert!(!doc.contains(lit), "doc still names {lit}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-sysv-sem");
        assert!(!row.is_empty(), "impl tracker row missing");
        assert!(
            row.contains("104-byte"),
            "impl row does not name the 104-byte record"
        );
        assert!(
            !row.contains("88-byte"),
            "impl row still names the 88-byte layout"
        );
    }

    // === F-W25SE-REV-4: the stale-side surfaces name the
    //        superseded literals again (healed-by-integrator
    //        on the am32 side).

    /// Re-derived: the eventfd verbatim-measure needle pairs
    /// 134 PT_LOAD with its real demand 151 (the impossible
    /// 153 needle stays quoted verbatim in the Re-aim label);
    /// corr_rev2's tail counts the superseded literal 4039
    /// with the live 4043 shape quoted in the label; and the
    /// am32 stale-side names the superseded literal 4039 with
    /// the live-literal negation deliberately absent (the
    /// guards' own unsatisfiable-pairing class).
    #[test]
    fn corr_rev4_stale_sides_name_superseded() {
        let eventfd = read_anchor(EVENTFD_PIN);
        assert!(
            eventfd.contains("134 PT_LOAD 109+14+11 demand 151"),
            "eventfd verbatim measure not restored"
        );
        assert!(
            eventfd.contains("134 PT_LOAD 109+14+11 demand 153"),
            "eventfd Re-aim label lost the healed needle quote"
        );
        let corr = read_anchor(CORR_MQ);
        assert!(
            corr.contains("loader.matches(\"limit: 4096\")"),
            "corr_rev2 tail not naming the superseded literal"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L990): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            corr.contains("loader.matches(\"limit: 4043\")"),
            "corr_rev2 Re-aim label lost the live-literal quote"
        );
        let audit = read_anchor(AUDIT32);
        assert!(
            audit.contains("!loader.contains(\"limit: 4039\")"),
            "am32 stale-side not naming the superseded literal"
        );
        assert!(
            !audit.contains("!loader.contains(\"limit: 4043\")"),
            "am32 live-literal negation re-authored"
        );
        assert!(
            audit.contains("loader.matches(\"limit: 4043\")"),
            "am32 live-side census missing"
        );
    }

    // === F-W25SE-REV-5: the census paragraph attributes the
    //        exclusion to the guards and reconciles five real
    //        fail marks with the four counted-stage guards.

    /// Re-derived: the leg's `!contains("<stage> fail")` guard
    /// is the mechanism (`w25se get fail` contains `w25se get
    /// `), `w25se pipe fail` is a real fifth fail mark on the
    /// uncounted `w25se pipe ` stem, and the doc says so.
    #[test]
    fn corr_rev5_mechanism_attributed() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("!uart.line(n).contains(\"get fail\")"));
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25se pipe fail"));
        assert!("w25se get fail".contains("w25se get "));
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("trailing space so"));
        assert!(
            doc.contains("contains `w25se get `, so the space alone"),
            "doc does not attribute the exclusion to the guard"
        );
        assert!(doc.contains("the four abort-capable"));
        assert!(doc.contains("abort-capable stages (get/sal/pipe/frk/fr2)"));
        assert!(doc.contains("marks exist across the abort-capable"));
        assert!(!doc.contains("abort lines can"));
        assert!(!doc.contains("real fail marks that ride those stage prefixes"));
    }

    // === F-W25SE-REV-6: the doc scopes the printk-mute claim
    //        to attempted-but-unevidenced.

    /// Re-derived: the conditional emit + the mark's carrier
    /// absence both still hold (mounts=0 and echo-off landed;
    /// `w25ez printk-mute` never reached the wire), and the
    /// doc no longer asserts the mute as fact.
    #[test]
    fn corr_rev6_mute_scoped_unevidenced() {
        let init = read_anchor(INIT_C);
        assert!(init.contains("/proc/sys/kernel/printk"));
        assert!(init.contains("w25ez printk-mute rc="));
        let log = read_anchor(LOG);
        assert!(log.contains("w25ez mounts=0"));
        assert!(log.contains("w25ez echo-off"));
        assert_eq!(log.matches("printk-mute").count(), 0);
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("attempted") && doc.contains("unevidenced"),
            "doc does not scope the mute to attempted-but-unevidenced"
        );
        assert!(!doc.contains("printk is muted"));
    }

    // === F-W25SE-REV-7: the sidecar names this build's real
    //        two-warning set.

    /// Re-derived: the persona really calls w25_nanosleep
    /// twice (the helper is used on this lane, so the real
    /// -Os build warns on exactly w25_execve + w25_dup2), and
    /// the sidecar's gate record names that two-warning set.
    #[test]
    fn corr_rev7_warning_set_recorded() {
        let init = read_anchor(INIT_C);
        assert!(init.matches("w25_nanosleep(").count() >= 2);
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("w25_execve"));
        assert!(side.contains("w25_dup2"));
        assert!(!side.contains("warnings (w25_nanosleep"));
        assert!(
            side.contains("two") || side.contains("2 warnings"),
            "sidecar does not name the two-warning set"
        );
    }

    // === F-W25SE-REV-8: the defect-detection guards test the
    //        true 151 pairings and the comments pair honest
    //        arithmetic.

    /// Re-derived: corr_rev7's guards are back on the real
    /// F-W25MQ-REV-7 pairings (151) with the drifted 153
    /// literals quoted in the Re-aim label; the splice +
    /// signalfd + eventfd comments pair their own union's
    /// honest arithmetic (splice 151@4039, signalfd 151@4039
    /// HELD, eventfd 152@4040) with the live sysv-sem pairing
    /// named where it belongs.
    #[test]
    fn corr_rev8_pairings_honest() {
        let corr = read_anchor(CORR_MQ);
        assert!(corr.contains("`limit: 4037`, demand 151"));
        assert!(corr.contains("demand 151 = 131 PT_LOAD"));
        // The healed literals stay quoted verbatim in the
        // Re-aim labels (the review's re-anchors name them).
        assert!(corr.contains("`limit: 4037`, demand 153"));
        assert!(corr.contains("demand 153 = 131 PT_LOAD"));
        let splice = read_anchor(REV_SPLICE);
        assert!(splice.contains("demand 151, band 3888..4039"));
        assert!(
            splice.contains("demand 153, band"),
            "the live-pairing note is gone"
        );
        assert!(!splice.contains("demand 153, band 3888..4039"));
        let sigfd = read_anchor(REV_SIGFD);
        assert!(sigfd.contains("demand 151, band 3888..4039"));
        assert!(!sigfd.contains("demand 153, band 3888..4039"));
        let eventfd = read_anchor(EVENTFD_PIN);
        assert!(eventfd.contains("demand 152, band 3888..4040"));
        assert!(!eventfd.contains("demand 153, band 3888..4040"));
    }

    // === The eight defect pins + finding ids are intact; the
    //        addendum closes exactly the eight findings.

    /// The eight `defect_{m,n}_w25se_revN` pin names exist
    /// verbatim in the frozen review pin file, the eight
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25se_rev1_mno_batch_misdescribed",
            "defect_m_w25se_rev2_get_sal_emit_before_check",
            "defect_m_w25se_rev3_semid_ds_layout",
            "defect_m_w25se_rev4_heal_stale_side_live",
            "defect_n_w25se_rev5_census_mechanism",
            "defect_n_w25se_rev6_printk_mute_unproven",
            "defect_n_w25se_rev7_warnings_count",
            "defect_n_w25se_rev8_heal_guard_comment_drift",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25SE-REV-1",
            "F-W25SE-REV-2",
            "F-W25SE-REV-3",
            "F-W25SE-REV-4",
            "F-W25SE-REV-5",
            "F-W25SE-REV-6",
            "F-W25SE-REV-7",
            "F-W25SE-REV-8",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-sysv-sem)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            8,
            "the addendum must close exactly the eight findings"
        );
    }

    // === Scope guard: the lane delta carries exactly one
    //        code file (the F-2 emit reorder) plus declared
    //        record surfaces.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`, or
    /// `vmm_smoke` bytes; the `tools` delta is exactly the
    /// F-2 site `tools/linux-guest/src/w25-sysvsem-init.c`;
    /// the frozen review pin file is byte-identical; every
    /// touched path is a declared record surface (impl +
    /// corr docs/sidecars, TRACK-U, lib.rs, the five
    /// F-4/F-8 stale-side sibling files, .gitignore).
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
        // The only code in scope: the F-2 emit reorder.
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            vec![INIT_C.to_string()],
            "tools delta must be exactly the F-2 site: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SYSV-SEM.md",
            "docs/tracku/CORR_W25_SYSV_SEM.md",
            "docs/tracku/W25_SYSV_SEM.md",
            "kernel/logs/solo-integration/corr-w25-sysv-sem.cmd.txt",
            "kernel/logs/solo-integration/w25-sysv-sem.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            AUDIT32,
            CORR_MQ,
            EVENTFD_PIN,
            REV_SIGFD,
            REV_SPLICE,
            SELF_RS,
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-sysv-sem/"),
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
            last_row.starts_with("| corr-w25-sysv-sem |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-sysv-sem |"));
        assert!(
            tracker_row(&ledger, "w25-sysv-sem").is_ascii()
                && tracker_row(&ledger, "corr-w25-sysv-sem").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_sysv_sem;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sysv_sem;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_sysv_sem\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-sysv-sem |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SE-REV-1",
            "F-W25SE-REV-2",
            "F-W25SE-REV-3",
            "F-W25SE-REV-4",
            "F-W25SE-REV-5",
            "F-W25SE-REV-6",
            "F-W25SE-REV-7",
            "F-W25SE-REV-8",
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
            INIT_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-sysv-sem/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sysv-sem/**/*.log",
            "!kernel/logs/corr-w25-sysv-sem/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
