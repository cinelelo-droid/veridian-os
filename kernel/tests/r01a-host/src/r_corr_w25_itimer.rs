//! CORRECTIVE leg -- lane `corr-w25-itimer` closing the
//! six findings of the hostile review `rev-w25-itimer`
//! (verdict REVISE -- 0C/0M/1m/5nn, report
//! `docs/tracku/reviews/w25-itimer.md`; this lane branched
//! off `origin/wave1/integration` tip `e5c6ca834` -- the
//! tip carrying the review merge at `3979ed0d1` plus the
//! w25-scm-rights union supersession + integrator heal
//! that moved the armed literal to `limit: 4067`). The
//! `defect_*_w25it_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_itimer.rs`
//! assert the corrected states on record surfaces; this
//! module re-derives the healed states host-side. Zero
//! edits to the review pin file, the review doc, the impl
//! pin, and every production surface -- the whole lane is
//! record-surface edits.
//!
//! Findings + closures:
//!  F-W25IT-REV-1 (minor) -- the pre-fuse SECOND PASS
//!      record claimed 39 head-only lines in the
//!      sanctioned classes with none own-module, while the
//!      committed comm-prefuse-head-only.txt carries five
//!      `r_w25_itimer::tests::*` lines (:33-37). CLOSED:
//!      the sidecar gloss now records the true 34 + 5
//!      split verbatim, naming the five own-module tests
//!      as the sanctioned mid-flight states the post-fuse
//!      pass discloses.
//!  F-W25IT-REV-2 (nn) -- the cnt-ledger gloss fabricated
//!      the door maps (the sigaction installs and a
//!      passive wait listed among the setitimer doors, a
//!      getitimer door invented on `fro`, the three
//!      -EINVAL doors omitted, dl arithmetic invented).
//!      CLOSED: the gloss now records the real door map
//!      re-derived source-side -- st=10 (arm, rm2, dsr,
//!      the old leg's arm+set+disarm trio, vt, prf, ebv,
//!      etv), gt=4 (gta, gtz, vgz, egl), dl=259 = 1
//!      route-1 + 256 route-2 + 1 virtual + 1 profiling +
//!      0 on the old-leg sink.
//!  F-W25IT-REV-3 (nn) -- the read-out mislabeled wire
//!      fields: mwt's w= is elapsed guest-ms of the 100ms
//!      masked wait, rep's n= is the cumulative route-2
//!      hit count with a=/b= the first/last-hit ms stamps,
//!      fro's n= is the frozen hit count. CLOSED: the
//!      sidecar + the TRACK-U impl row now label each
//!      field for what the wire carries, and the rev
//!      row's mislabel quote is rephrased so the ledger
//!      no longer re-utters the bad unit.
//!  F-W25IT-REV-4 (nn) -- the stage_span clause records
//!      the lane-frame transition where the merged
//!      transition off the healed uf baseline was armed
//!      4064 -> 4066 / +2 pages (159 -> 161). The defect
//!      pin's FIXED state reads `init/src/loader.rs`,
//!      which the records-only contract forbids touching
//!      (and the armed literal has since moved to
//!      `limit: 4067` under the w25-scm-rights union
//!      anyway): unsatisfiable-by-construction, so CLOSED
//!      via the sanctioned re-anchor -- the impl doc,
//!      impl sidecar, and TRACK-U impl row annotate the
//!      merged-frame provenance and
//!      `corr_rev4_merged_frame_provenance` re-derives
//!      the true current state. The defect pin stays red
//!      at both ends by design (integrator-owned).
//!  F-W25IT-REV-5 (nn) -- the all-zero sibling-census
//!      claim is falsified by the carrier's `w25rtc done:`
//!      (nonzero probe counters) and `w25mf done:`
//!      (u64::MAX never-ran sentinels). CLOSED: the claim
//!      now scopes to the stages this persona never
//!      exercised and names both exceptions verbatim.
//!  F-W25IT-REV-6 (nn) -- the SI_TIMER gloss misprinted
//!      the uapi literal; SI_TIMER is -2 = 0xFFFFFFFE.
//!      CLOSED: the sidecar carries the honest literal.
//!
//! Corr doc `docs/tracku/CORR_W25_ITIMER.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-itimer.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-itimer/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_itimer.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_itimer.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_itimer.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-itimer.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_ITIMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-itimer.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-itimer.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_ITIMER.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-itimer/carrier-release.host-smp1-m768.cmd.txt";
    const COMM_PREFUSE: &str = "kernel/logs/w25-itimer/comm-prefuse-head-only.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-itimer-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const DIFF: &str = "kernel/logs/corr-w25-itimer/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-itimer/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-itimer/head-failed.txt";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`e5c6ca834` -- the review's own merge); head = this
    /// lane's last content commit `LANE_HEAD`. The anchor
    /// commit above `LANE_HEAD` touches only this pin
    /// file's window literals, so the window still covers
    /// every authored byte outside that anchor.
    const LANE_HEAD: &str = "2f2abcab42f48b6768491a06c099e4a42fabbfe0";
    fn merge_base() -> String {
        "e5c6ca8340eb482ebe24c6f42d262486c4ce5161".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    // === F-W25IT-REV-1 (minor): the pre-fuse comm record
    //        names the own-module reds it carried.

    /// Re-derived from the committed comm file: 39 non-blank
    /// head-only lines, five of them `r_w25_itimer::tests::*`
    /// (:33-37 verbatim). The sidecar's pre-fuse section now
    /// records the true 34 + 5 split and can no longer claim
    /// the list was clean of own-module reds.
    #[test]
    fn corr_rev1_prefuse_comm_split() {
        let pre = read_anchor(COMM_PREFUSE);
        let names: Vec<&str> = pre.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(names.len(), 39, "pre-fuse head-only list moved");
        for t in [
            "carrier_log_itimer_proof",
            "docs_hold_mechanism",
            "lane_bookkeeping",
            "sidecar_holds_invocation",
            "stage_span_reaimed",
        ] {
            assert!(
                pre.contains(&format!("r_w25_itimer::tests::{t}")),
                "F-1 premise moved: {t} no longer in the pre-fuse list"
            );
        }
        let own = names
            .iter()
            .filter(|l| l.contains("r_w25_itimer::tests::"))
            .count();
        assert_eq!(own, 5, "own-module count in the comm moved");
        let sidecar = read_anchor(LANE_SIDECAR);
        let pref = &sidecar[..sidecar.find("POST-FUSE").unwrap_or(sidecar.len())];
        assert!(
            !pref.contains("zero own-module"),
            "the unqualified clean claim survives"
        );
        assert!(
            pref.contains("r_w25_itimer") && pref.contains("own-module"),
            "the pre-fuse classification does not name the own-module reds"
        );
        assert!(
            pref.contains("34") && pref.contains("5 own-module"),
            "the 34 + 5 split is not recorded"
        );
    }

    // === F-W25IT-REV-2 (nn): the cnt ledger glosses the
    //        real door map.

    /// The fabricated enumerations are gone and the true
    /// door map stands: the persona's own `n_st++`/`n_gt++`
    /// sites are re-counted source-side (10 setitimer doors
    /// -- arm, rm2, dsr, the old leg's arm+set+disarm trio,
    /// vt, prf, ebv, etv; 4 getitimer doors -- gta, gtz,
    /// vgz, egl), and the wire ledger `st=10 gt=4 dl=259`
    /// re-derives from the route tallies (1 route-1
    /// one-shot + 256 route-2 periodic hits + 1 virtual +
    /// 1 profiling + 0 on the old-leg sink).
    #[test]
    fn corr_rev2_cnt_door_map() {
        let c = read_anchor(INIT_C);
        assert_eq!(c.matches("n_st++").count(), 10, "st sites moved");
        assert_eq!(c.matches("n_gt++").count(), 4, "gt sites moved");
        let log = read_anchor(LOG);
        let cnt = log
            .lines()
            .find(|l| l.contains("w25it cnt st="))
            .expect("cnt mark moved");
        assert!(
            cnt.contains("st=10") && cnt.contains("gt=4") && cnt.contains("dl=259"),
            "cnt wire moved: {cnt:?}"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        for fab in [
            "ins/inv/inp zero-touches",
            "fro's last",
            "six one-shot",
            "1ms interval",
            "253ms",
        ] {
            assert!(!sidecar.contains(fab), "fabricated gloss survives: {fab}");
        }
        for needle in ["arm, rm2, dsr", "gtz, vgz, egl", "ebv, etv", "route-2"] {
            assert!(sidecar.contains(needle), "true door map missing: {needle}");
        }
    }

    // === F-W25IT-REV-3 (nn): the wire fields carry their
    //        real units.

    /// The emit sites are re-read source-side: mwt's w= is
    /// `(w25it_mono_ns() - w0) / 1000000` elapsed guest-ms
    /// across `w25_wait_ms(100)`; rep's n= is the
    /// cumulative `w25it_hit[2]` count with a=/b= the
    /// first/last-hit ms stamps `w25it_t0/1e6`,
    /// `w25it_tn/1e6`; fro's n= is the hit count frozen at
    /// drain time. The sidecar + TRACK-U no longer carry
    /// the mislabeled units.
    #[test]
    fn corr_rev3_field_labels() {
        let log = read_anchor(LOG);
        for m in ["w25it mwt w=106", "w25it rep n=128", "w25it fro n=256"] {
            assert!(log.contains(m), "wire moved: {m}");
        }
        let c = read_anchor(INIT_C);
        for needle in [
            "w25_wait_ms(100)",
            "veridian-ldd guest: w25it mwt w=",
            "veridian-ldd guest: w25it rep n=",
            "veridian-ldd guest: w25it fro n=",
        ] {
            assert!(c.contains(needle), "emit site moved: {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for fab in ["106 polls", "128x1000us", "256 polls", "nanosecond"] {
            assert!(!sidecar.contains(fab), "mislabel survives: {fab}");
        }
        for needle in ["w=106 elapsed guest-ms", "n=128 cumulative", "n=256 fz=1"] {
            assert!(sidecar.contains(needle), "honest label missing: {needle}");
        }
        let ledger = read_anchor(TRACKER);
        assert!(
            !ledger.contains("106-poll") && !ledger.contains("106 poll"),
            "the masked-window mislabel survives in TRACK-U"
        );
        let row = tracker_row(&ledger, "w25-itimer");
        assert!(
            row.contains("~106 guest-ms"),
            "impl row does not record the guest-ms unit"
        );
    }

    // === F-W25IT-REV-4 (nn): the defect pin's FIXED state
    //        reads `init/src/loader.rs` -- a forbidden
    //        production surface under this lane's
    //        records-only contract, so the pin is
    //        unsatisfiable-by-construction and stays
    //        expected-red at both ends. Sanctioned
    //        re-anchor: this test re-derives the true
    //        current state and the record surfaces carry
    //        the merged-frame provenance.

    /// The loader mega-line still carries the itimer clause
    /// verbatim (161 PT_LOAD (134+16+11) = demand 178, band
    /// 3888..4066, the lane-frame `limit 4063 -> 4066`
    /// record) plus the integrator heal that established
    /// the healed uf baseline (`limit 4063 -> 4064`, 159
    /// PT_LOAD (133+15+11) = demand 176, sha 57ea3bd0..)
    /// and the w25-scm-rights union supersession (`limit
    /// 4066 -> 4067`, 162 PT_LOAD (135+16+11) = demand 179,
    /// band 3888..4067, sha 4a9e7c6a..) -- armed `limit:
    /// 4067`. Off the healed baseline the itimer union's
    /// merged-frame transition was armed 4064 -> 4066 /
    /// +2 pages (159 -> 161, demand 176 -> 178) -- the
    /// provenance the impl doc, impl sidecar, and TRACK-U
    /// impl row now annotate.
    #[test]
    fn corr_rev4_merged_frame_provenance() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "heal (integrator, rev-w25-userfaultfd F-W25UF-REV-1)",
            "159 PT_LOAD pages (133+15+11) = demand 176",
            "57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c",
            "Re-aim (w25-itimer union",
            "161 PT_LOAD pages (134+16+11) = demand 178",
            "limit 4063 -> 4066",
            "limit 4063 -> 4064",
            "limit 4066 -> 4067",
            "162 PT_LOAD pages (135+16+11) = demand 179",
            // heal (integrator): armed literal superseded by the
            // w25-mremap union re-aim (4067 -> 4068), then the
            // w25-futex/w25-vfs-links union re-aims -> 4076.
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
        ] {
            assert!(loader.contains(needle), "loader premise moved: {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L952): limit: 4088->limit: 4096, limit: 4067->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The clause the defect pin wants corrected is
        // frozen; the merged-frame provenance rides the
        // record surfaces instead.
        for surface in [LANE_DOC, LANE_SIDECAR] {
            let s = read_anchor(surface);
            assert!(
                s.contains("4064 -> 4066"),
                "merged-frame transition not annotated on {surface}"
            );
            assert!(
                s.contains("159 -> 161"),
                "+2-page merged transition not annotated on {surface}"
            );
            assert!(
                s.contains("limit: 4096"),
                "current armed literal not recorded on {surface}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-itimer");
        assert!(
            row.contains("4064 -> 4066") && row.contains("159 -> 161"),
            "impl row merged-frame annotation missing"
        );
    }

    // === F-W25IT-REV-5 (nn): the census claim names its
    //        exceptions.

    /// The carrier's `w25rtc done:` line carries the rtc
    /// leg's nonzero probe counters (idx=32 drd=30 dwr=2
    /// uip=6 bcd=19 sts=5) and `w25mf done:` carries
    /// u64::MAX never-ran sentinels -- the sidecar claim is
    /// now scoped to the stages this persona never
    /// exercised and names both exceptions verbatim.
    #[test]
    fn corr_rev5_census_exceptions() {
        let log = read_anchor(LOG);
        let rtc = log
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .expect("w25rtc line moved");
        assert!(
            rtc.contains("drd=30") && rtc.contains("uip=6"),
            "w25rtc counters moved: {rtc:?}"
        );
        let mf = log
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .expect("w25mf line moved");
        assert!(
            mf.contains("18446744073709551615"),
            "w25mf sentinels moved: {mf:?}"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("print all-zero"),
            "the unqualified all-zero claim survives"
        );
        assert!(
            sidecar.contains("w25rtc") && sidecar.contains("w25mf"),
            "the exceptions are not named"
        );
    }

    // === F-W25IT-REV-6 (nn): the SI_TIMER gloss carries
    //        the honest literal.

    /// uapi SI_TIMER is -2 = 0xFFFFFFFE (the POSIX-timer
    /// delivery code; itimer deliveries carry SI_KERNEL
    /// 128) -- the sidecar gloss now prints the honest
    /// literal and the misprint is gone.
    #[test]
    fn corr_rev6_si_timer_literal() {
        const SI_TIMER: i32 = -2;
        assert_eq!(SI_TIMER as u32, 0xFFFF_FFFE);
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("SI_TIMER"), "SI_TIMER gloss gone");
        assert!(
            sidecar.contains("0xFFFFFFFE"),
            "the honest literal is missing"
        );
        assert!(!sidecar.contains("0x7ffffffe"), "the misprint survives");
    }

    // === Defect pins + finding ids verbatim: the review's
    //        own surfaces are frozen this lane.

    /// The six `defect_*_w25it_rev*` pins and the six
    /// finding ids stand verbatim in the frozen review pin
    /// file + review doc (zero diff over the merge base);
    /// the corr doc closes exactly the six findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25it_rev1_prefuse_zero_own_module",
            "defect_n_w25it_rev2_cnt_door_maps",
            "defect_n_w25it_rev3_field_misreads",
            "defect_n_w25it_rev4_stage_span_provenance",
            "defect_n_w25it_rev5_zeroed_census",
            "defect_n_w25it_rev6_si_timer_literal",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25IT-REV-1",
            "F-W25IT-REV-2",
            "F-W25IT-REV-3",
            "F-W25IT-REV-4",
            "F-W25IT-REV-5",
            "F-W25IT-REV-6",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        // The review surfaces are frozen this lane.
        let base = merge_base();
        for p in [REV_PIN, REVIEW_DOC] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen review surface edited: {p}"
            );
        }
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25IT-REV-1",
            "F-W25IT-REV-2",
            "F-W25IT-REV-3",
            "F-W25IT-REV-4",
            "F-W25IT-REV-5",
            "F-W25IT-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The finding->fix map closes exactly the six.
        let map = corr
            .split("## Finding -> fix map")
            .nth(1)
            .expect("fix map missing")
            .split("## Closure table")
            .next()
            .unwrap();
        assert_eq!(
            map.matches("CLOSED").count(),
            6,
            "the fix map must close exactly the six findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins + review
    //        doc + carrier + evidence untouched; the impl
    //        doc append-only; the impl sidecar delta
    //        confined to the six fix sites; the TRACKER
    //        delta row-confined; lib.rs/.gitignore
    //        add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, `pm`, or `tools` bytes; the
    /// frozen review pin, impl pin, review doc, carrier
    /// pair, comm evidence, and both
    /// `kernel/logs/{w25,rev-w25}-itimer/` dirs are
    /// byte-identical; the impl doc delta is append-only;
    /// the impl sidecar delta's removed lines are confined
    /// to the six fix sites; the TRACKER delta touches only
    /// the `| w25-itimer |` impl row, the `| w25-itimer-rev
    /// |` row's rephrased mislabel quote, and the new
    /// `| w25-itimer-corr |` END row; the lib.rs and
    /// .gitignore deltas are add-only; everything else sits
    /// on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            REVIEW_DOC,
            LOG,
            LOG_CMD,
            "kernel/logs/w25-itimer",
            "kernel/logs/rev-w25-itimer",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The impl doc delta is append-only.
        for l in diff_text(&base, LANE_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("impl doc append-only violated, deleted line {l:?}");
            }
        }
        // The impl sidecar delta's removed lines are
        // confined to the six fix sites: each carries a
        // needle of the removed mislabel or its re-flowed
        // gloss context.
        let fix_sites = [
            "0x7ffffffe",
            "POSIX timers carry",
            "SI_TIMER, itimers carry",
            "106 polls",
            "10ms horizon",
            "BOTH reads",
            "pending on the mask",
            "128x1000us",
            "(b>a,",
            "nanosecond",
            "256 polls",
            "every poll",
            "at disarm",
            "persona's own ledger",
            "ins/inv/inp",
            "gt=4",
            "fro's last",
            "periodic arm at 1ms",
            "253ms",
            "tick-quantized",
            "count verbatim)",
            "print all-zero",
            "lines zeroed",
            "w25xa",
            "their marks",
            "convention's meaning",
            "sanctioned classes",
            "zero own-module",
            "r_w25_itimer tests green",
            "pre-fuse sorted lists",
            "39 x foreign",
        ];
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    fix_sites.iter().any(|n| b.contains(n)),
                    "impl sidecar delta exceeded the fix sites: {b:?}"
                );
            }
        }
        // The TRACKER delta is confined to the three
        // w25-itimer rows (impl row correction, rev row
        // mislabel-quote rephrase, new corr END row).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-itimer |")
                    || body.starts_with("| w25-itimer-rev |")
                    || body.starts_with("| w25-itimer-corr |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // lib.rs and .gitignore deltas are add-only.
        for path in [LIB_RS, GITIGNORE] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-itimer/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, and the
    /// `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-itimer-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "w25-itimer-corr");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-itimer").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_itimer;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_itimer;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_itimer\""), "MODS admit");
        assert!(lib.contains("\"| w25-itimer-corr |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_ipv6 <
        // r_corr_w25_itimer < r_corr_w25_keyctl.
        let mine = line_idx(&lib, "\"r_corr_w25_itimer\"");
        let prev = line_idx(&lib, "\"r_corr_w25_ipv6\"");
        let next = line_idx(&lib, "\"r_corr_w25_keyctl\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // healed by w25-heal-ambient20 (ledger-count): the
        // pair-adjacency census moved -- the union seated the
        // | w25-itimer-rev | row between the impl and corr
        // rows; at merged tip the corr row is pair-adjacent
        // to the REV row (impl < rev < corr), re-derived.
        let impl_row = line_idx(&lib, "\"| w25-itimer |\"");
        let rev_row = line_idx(&lib, "\"| w25-itimer-rev |\"");
        let my_row = line_idx(&lib, "\"| w25-itimer-corr |\"");
        assert_eq!(
            rev_row,
            impl_row + 1,
            "rev row not pair-adjacent to the impl row"
        );
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the rev row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25IT-REV-1",
            "F-W25IT-REV-2",
            "F-W25IT-REV-3",
            "F-W25IT-REV-4",
            "F-W25IT-REV-5",
            "F-W25IT-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or edited (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, SIDECAR, LANE_DOC, LANE_SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_itimer") || l.contains("w25-itimer-corr"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.starts_with("| w25-itimer-corr |") || l.starts_with("| w25-itimer |"))
        {
            assert!(line.is_ascii(), "non-ASCII ledger line: {line:?}");
        }
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-itimer/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-itimer/**/*.log",
            "!kernel/logs/corr-w25-itimer/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
