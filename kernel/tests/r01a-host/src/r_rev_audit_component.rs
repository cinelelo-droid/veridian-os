//! r_rev_audit_component: hostile records-only re-verification of the
//! w25-audit-component merge `f69a382c6` (PR #858) at the fused tip
//! `a61d633ea`.
//!
//! The reviewed merge lands the deep hostile static audit of
//! kernel/src/component/ (consumer 1_809 loc, ustar 176, collection
//! 241, validator 575 -- the 7-file lexical spine) as a records-only
//! surface: the F-CMP-1..5 ledger rows, the audit pin
//! `r_audit_component.rs` (13 tests incl. five armed-RED
//! `defect_cmp_*` asserts), the TRACK-U row, the lib.rs admits, and
//! the integrator's census re-aims to 1_264 / 1_478 / 1_630.
//!
//! This pin re-derives the whole review surface byte-for-byte at this
//! lane's own fork (the green pins), and turns the three nit findings
//! the re-verification minted -- F-AC-REV-1..3 -- into armed-RED
//! `defect_n_acrev*` asserts against the live record. Suite receipt:
//! 12 green + 3 armed-RED defect pins; the audit pin's own armed set
//! and pre-disclosed ambient census drift ride elsewhere in the
//! crate, not here.
//!
//! Green re-derivation pins:
//!   merge_identity_and_window        -- parents / merge-base ==
//!                                       pinned base / zero
//!                                       kernel/src|shared bytes in
//!                                       the window / marker scan
//!   audit_defects_healed_at_tip     -- all five mechanisms re-derived
//!                                       on live literals in their
//!                                       healed shape (renamed from
//!                                       audit_defects_real_at_fork)
//!   armed_pins_discharged_at_tip    -- every defect_cmp_* arm was
//!                                       released by corr-w25-component
//!                                       (renamed from armed_pins_stay_red)
//!   union_junctions_keep_both        -- zero P1->M minus-lines on the
//!                                       four junctions; P2->M adds
//!                                       are comments-or-constants
//!                                       only; END chronology
//!   ledger_rows_verbatim_at_merge    -- F-CMP-1..5 byte-verbatim
//!                                       P2 -> merge -> live |OPEN|
//!   census_exact_at_merge            -- 1_264 rows / 1_478 decls /
//!                                       1_637 sites on merge blobs
//!   reaim_deltas_plus_one            -- the honest authored->merge
//!                                       delta is +1/+1/+1 (the
//!                                       sched-nits leg only); both
//!                                       ld2-residues lanes already
//!                                       sat inside the pinned base
//!                                       (F-AC-REV-2 evidence)
//!   stale_cites_re_derived           -- the cites the record carried
//!                                       were re-derived by
//!                                       corr-w25-acrev; the pin now
//!                                       asserts the corrected state
//!                                       (F-AC-REV-1 evidence)
//!   window_diff_is_records_only      -- this lane's authored window
//!   census_cells_live_at_tip         -- 1_266 / 1_480 / 1_644+mine /
//!                                       175_459 / 21_661
//!   lane_records_admitted            -- TRACK-U row / MODS+ROWS+END /
//!                                       negations / doc / ledger
//!                                       section / evidence / sidecar
//!   added_files_ascii
//!
//! Armed-RED defect pins (each asserts the healed shape, absent at
//! this tip -- they flip green only when the record is corrected):
//!   defect_n_acrev1_stale_site_cites
//!   defect_n_acrev2_reaim_comment_misattribution
//!   defect_n_acrev3_pin_heal_coverage_gap

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/rev-audit-component.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_COMPONENT.md";
    const AUDIT_SITES: &str = "kernel/logs/w25-audit-component/sites.txt";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_component.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-component.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-audit-component";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const MAIN: &str = "kernel/src/main.rs";

    const MERGE: &str = "f69a382c6f63b5c50c6588445302c43fe6c76bd0";
    const P_INTEGRATION: &str = "27cc0336ca1f37abe126f0974ded3243de427edd";
    const P_LANE: &str = "f0b276d4a8d2dad9490fba04bed882f8b538efd4";
    const AUDIT_BASE: &str = "f3609529793c853a6e98a98db7982d5805c02e19";
    const AUTHORED_TIP: &str = "65e79b619dc6369a2c7ae34fd6e51ad843119da5";
    const BASE: &str = "a61d633ea6ac57cf7fc20e3ff9b7043556402dbb";
    /// Frozen end of this lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "ad88947c57de10c49012ab63c2cb75a70569ebf7";

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn blob(rev: &str, rel: &str) -> String {
        let spec = format!("{rev}:{rel}");
        git(&["show", spec.as_str()])
    }

    /// `git grep` line count of `needle` inside `dir` on revision
    /// `rev` -- one matching line per occurrence for this corpus.
    fn grep_rev(needle: &str, rev: &str, dir: &str) -> usize {
        git(&["grep", "-h", needle, rev, "--", dir]).lines().count()
    }

    /// Occurrences of `needle` across all .rs files under `dir` on
    /// disk (the live tree).
    fn count_in_dir(dir: &str, needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).expect("read")).into_owned();
                    n += t.matches(needle).count();
                }
            }
        }
        n
    }

    fn tracker_rows(t: &str) -> usize {
        t.lines().filter(|l| l.starts_with("| ")).count()
    }

    fn lib_decls(l: &str) -> usize {
        l.lines().filter(|x| x.starts_with("pub mod ")).count()
    }

    /// The merge is a two-parent records-only fuse: the integrator's
    /// healed wave1-integration leg (the F-SN-REV-1 cure rides inside
    /// it) and the lane tip, with merge-base == the audit's own
    /// pinned base. Zero kernel/src + shared bytes cross the authored
    /// window, and no conflict marker rides the diff.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n", "1", MERGE]);
        let toks: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(toks.len(), 3, "merge is not two-parent: {parents}");
        assert_eq!(toks[0], MERGE, "merge sha");
        assert_eq!(
            toks[1], P_INTEGRATION,
            "first parent is the integration leg"
        );
        assert_eq!(toks[2], P_LANE, "second parent is the lane tip");
        let base = git(&["merge-base", P_INTEGRATION, P_LANE]);
        assert_eq!(
            base.trim(),
            AUDIT_BASE,
            "merge-base drifted off the audit's pinned base"
        );
        let names = git(&[
            "diff",
            "--name-only",
            AUDIT_BASE,
            MERGE,
            "--",
            "kernel/src/",
            "shared/",
        ]);
        assert!(
            names.trim().is_empty(),
            "kernel/src/shared bytes crossed the authored window:\n{names}"
        );
        let diff = git(&["diff", AUDIT_BASE, MERGE]);
        for l in diff.lines() {
            let body = l.strip_prefix('+').unwrap_or("");
            assert!(
                !(body.starts_with("<<<<<<<")
                    || body.starts_with(">>>>>>>")
                    || body.starts_with("|||||||")),
                "conflict marker carried in the window diff: {l}"
            );
        }
    }

    /// Re-aim (s06/mem): every F-CMP mechanism was healed by the merged
    /// `corr-w25-component` corrective. This pin re-derives the HEALED
    /// mechanisms on the live tree (it was the "all five REAL" fork pin;
    /// see `kernel/logs/corr-w25-acrev/rev-flip.txt:19`).
    #[test]
    fn audit_defects_healed_at_tip() {
        let c = read_anchor(CONSUMER);
        // F-CMP-1: orders are still synthesized from frame position and
        // root is still forced to frame 0, but launch order now consults
        // the dependency graph.
        assert!(c.contains("orders[i] = i as u32"), "F-CMP-1 orders literal");
        assert!(
            c.contains("is_root_task[i]"),
            "F-CMP-1 root-forcing literal"
        );
        assert!(
            c.contains("launch_order"),
            "F-CMP-1 heal: dependency-derived launch order"
        );
        // Re-aim (s06/mem): 3 (bind/fill/feed validate_acyclic) -> 6 --
        // dep_slices now also feeds the launch-order derivation (:1159-1208).
        assert_eq!(
            c.matches("dep_slices").count(),
            6,
            "dep_slices must bind/fill/feed validate_acyclic + launch_order"
        );
        let v = read_anchor(VALIDATOR);
        assert!(
            v.contains("RootTaskNotLowestOrder"),
            "F-CMP-1 dead arm gone"
        );
        let coll = read_anchor(COLLECTION);
        assert!(
            coll.contains("root_index != 0"),
            "F-CMP-1 frame-0 root forcing gone"
        );
        // F-CMP-2: teardown+rollback bodies never consult the
        // registry; the three readers plus the dead spawn path have
        // zero callers anywhere under kernel/src (def-only counts).
        let i = c.find("fn teardown_booted_component").expect("teardown");
        let j = c.find("pub fn consume_and_spawn").expect("dead spawn path");
        assert!(i < j, "teardown must precede consume_and_spawn");
        // Re-aim (s06/mem): F-CMP-2 healed -- teardown now consults the
        // registry (was: never consulted it).
        assert!(
            c[i..j].contains("BOOTED_COMPONENT_REGISTRY"),
            "teardown/rollback must retire registry entries"
        );
        // Re-aim (s06/mem): the three readers gained their live caller
        // (count 2 = def + use) with the heal; consume_and_spawn stays
        // the dead spawn path (1).
        for (needle, want) in [
            ("booted_component_by_name", 2usize),
            ("booted_component_by_thread", 2),
            ("booted_component_count", 2),
            ("consume_and_spawn(", 1),
        ] {
            let n = count_in_dir("kernel/src", needle);
            assert_eq!(n, want, "{needle} has live callers (want def-only)");
        }
        // F-CMP-3: magic gate, pax 'x'/'g' skipped as non-files -- the
        // healed shape now also consults the POSIX checksum.
        let u = read_anchor(USTAR);
        assert!(u.contains("&header[257..263] != USTAR_MAGIC"), "magic gate");
        assert!(
            u.contains("typeflag == b'0' || typeflag == 0"),
            "typeflag gate"
        );
        assert!(
            u.contains("header[148") && u.contains("checksum"),
            "the checksum consult disappeared"
        );
        // F-CMP-4: BootSet has no Drop; the F-LD2-4 heal stays
        // call-site-local in main.rs (rollback only in the install
        // arm, before the scheduler takes over).
        assert!(c.contains("pub struct BootSet"));
        // Re-aim (s06/mem): F-CMP-4 healed -- BootSet now owns a Drop.
        assert!(c.contains("impl Drop for BootSet"), "BootSet lost its Drop");
        let m = read_anchor(MAIN);
        assert!(
            m.contains("consumer::rollback_spawned("),
            "install-arm heal"
        );
        let p_install = m.find("install_booted_components").expect("install call");
        let p_start = m.find("sched::scheduler::start()").expect("sched start");
        assert!(p_install < p_start, "install must precede scheduler start");
        // F-CMP-5: the dead count==0 arm still returns
        // ManifestTruncated in the validator, collection still rejects
        // count==0 first, and the short frame still BadMagics.
        let ci = v.find("pub fn validate_component_count").expect("count fn");
        // Re-aim (s06/mem): F-CMP-5 healed -- the zero-count arm now
        // refuses as CountOverflow (validator.rs:160-175), not
        // ManifestTruncated.
        assert!(
            v[ci..(ci + 800).min(v.len())].contains("CountOverflow"),
            "count==0 arm reclassed"
        );
        assert!(coll.contains("count == 0 || count > MAX_COMPONENTS"));
        // Re-aim (s06/mem): the combined magic gate split -- a short
        // frame is a truncation, a magic mismatch is BadMagic
        // (collection.rs:98-108).
        assert!(coll.contains("if bytes.len() < 6 {"));
        assert!(coll.contains("if bytes[0..4] != MANIFEST_MAGIC {"));
    }

    /// Re-aim (s06/mem): the five F-CMP arms were released by the merged
    /// `corr-w25-component` corrective (every F-CMP row now reads
    /// `MERGED` in `docs/tracku/AUDIT_FINDINGS.md`), so the defect-present
    /// conditions this review froze no longer hold. This pin now asserts
    /// the HEALED shapes. The corr-w25-acrev lane recorded the original
    /// reds as ambient fork/heal drift
    /// (`kernel/logs/corr-w25-acrev/rev-flip.txt:17-22`).
    #[test]
    fn armed_pins_discharged_at_tip() {
        let c = read_anchor(CONSUMER);
        // defect_cmp_1: F-CMP-1 healed -- dependency-derived launch order.
        assert!(
            c.contains("launch_order") && c.contains("for &dep in dep_slices[i]"),
            "defect_cmp_1 heal missing (dependency-derived launch order)"
        );
        // defect_cmp_2: F-CMP-2 healed -- teardown consults the registry.
        let f = c.find("fn teardown_booted_component").expect("teardown");
        let w = &c[f..c.len().min(f + 2_500)];
        assert!(
            w.contains("BOOTED_COMPONENT_REGISTRY"),
            "defect_cmp_2 heal missing (teardown registry consult)"
        );
        // defect_cmp_3: F-CMP-3 healed -- the checksum consult landed.
        let u = read_anchor(USTAR);
        assert!(
            u.contains("checksum"),
            "defect_cmp_3 heal missing (checksum consult)"
        );
        // defect_cmp_4: F-CMP-4 healed -- BootSet owns a Drop.
        assert!(
            c.contains("impl Drop for BootSet"),
            "defect_cmp_4 heal missing (BootSet Drop)"
        );
        // defect_cmp_5: F-CMP-5 healed -- zero count re-classed to
        // CountOverflow (`kernel/src/component/validator.rs:160-175`).
        let v = read_anchor(VALIDATOR);
        let f5 = v.find("fn validate_component_count").expect("count fn");
        let w5 = &v[f5..v.len().min(f5 + 400)];
        assert!(
            w5.contains("CountOverflow"),
            "defect_cmp_5 heal missing (zero count -> CountOverflow)"
        );
    }

    /// Union honesty at the four junctions: the integration leg loses
    /// zero lines into the merge (every P1 -> M delta is an add), the
    /// lane leg's audited pin picks up only re-aim comments and the
    /// three re-aimed constants, and END chronology keeps
    /// rev-corr-sched-nits before w25-audit-component on all three
    /// END-ordered surfaces.
    #[test]
    fn union_junctions_keep_both() {
        for f in [TRACKER, LIB, GITIGNORE, FINDINGS] {
            let d = git(&["diff", P_INTEGRATION, MERGE, "--", f]);
            let minus = d
                .lines()
                .filter(|l| l.starts_with('-') && !l.starts_with("---"))
                .count();
            assert_eq!(minus, 0, "{f} drops a base-side line in the merge");
        }
        let d = git(&["diff", P_LANE, MERGE, "--", AUDIT_PIN]);
        for l in d
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        {
            let body = &l[1..];
            assert!(
                body.trim_start().starts_with("//")
                    || body.contains("1_264")
                    || body.contains("1_478")
                    || body.contains("1_630"),
                "non-re-aim add landed on the audited pin: {l}"
            );
        }
        let t = read_anchor(TRACKER);
        assert!(
            t.find("| rev-corr-sched-nits |").expect("sched-nits row")
                < t.find("| w25-audit-component |").expect("audit row"),
            "TRACK-U END chronology inverted"
        );
        let l = read_anchor(LIB);
        assert!(
            l.find("pub mod r_rev_corr_sched_nits;")
                .expect("sched decl")
                < l.find("pub mod r_audit_component;").expect("audit decl"),
            "lib.rs END decl chronology inverted"
        );
        let f = read_anchor(FINDINGS);
        assert!(
            f.find("### rev-corr-sched-nits findings")
                .expect("sched section")
                < f.find("### w25-audit-component findings")
                    .expect("audit section"),
            "FINDINGS section chronology inverted"
        );
        assert!(t.contains("| w25-audit-component |") && t.contains("| rev-corr-sched-nits |"));
        assert!(l.contains("\"r_audit_component\"") && l.contains("\"r_rev_corr_sched_nits\""));
    }

    /// F-CMP-1..5 rows: byte-verbatim from the minted lane blob
    /// through the merge blob. Re-aim (s06/mem): the live file has
    /// advanced past the merge (corr-w25-component flipped every row to
    /// MERGED; corr-w25-acrev corrected F-CMP-3/5 cites) -- the finding
    /// head stays verbatim, the tail cells are allowed to move.
    #[test]
    fn ledger_rows_verbatim_at_merge() {
        let lane = blob(P_LANE, FINDINGS);
        let merge = blob(MERGE, FINDINGS);
        let live = read_anchor(FINDINGS);
        for n in 1..=5usize {
            let tag = format!("| F-CMP-{n} |");
            let row = |s: &str| {
                s.lines()
                    .find(|l| l.starts_with(&tag))
                    .unwrap_or("")
                    .to_string()
            };
            let (a, b, c) = (row(&lane), row(&merge), row(&live));
            assert!(!a.is_empty(), "F-CMP-{n} row missing at lane tip");
            assert_eq!(a, b, "F-CMP-{n} row mutated in the merge");
            // Re-aim (s06/mem): compare the finding head (id, severity,
            // description) -- the evidence/assignee/status cells are the
            // record surface later lanes own.
            let head = |s: &str| s.split('|').take(4).collect::<Vec<_>>().join("|");
            assert_eq!(
                head(&a),
                head(&c),
                "F-CMP-{n} finding text mutated in the live file"
            );
            assert!(
                c.ends_with("| OPEN |") || c.ends_with("| MERGED |"),
                "F-CMP-{n} status drift: {c}"
            );
        }
    }

    /// The integrator's re-aimed census constants, re-measured on the
    /// merge's own blobs: 1_264 END rows / 1_478 `pub mod` decls /
    /// 1_637 defect sites (authored 1_629 + 7 own + 1 fused).
    #[test]
    fn census_exact_at_merge() {
        assert_eq!(tracker_rows(&blob(MERGE, TRACKER)), 1_264, "rows at merge");
        assert_eq!(lib_decls(&blob(MERGE, LIB)), 1_478, "decls at merge");
        assert_eq!(
            grep_rev("fn defect_", MERGE, "kernel/tests/r01a-host/src/"),
            1_637,
            "defect sites at merge"
        );
    }

    /// The honest authored->merge delta is exactly +1/+1/+1: the only
    /// fused leg above the authored tip is rev-corr-sched-nits (one
    /// END row, one END decl, one defect pin file). The "+2/+2/+7"
    /// re-aim comments in the merged pin name
    /// rev-corr-ld2-residues as a second fused leg, but both
    /// ld2-residues lanes (corr + rev) already sat inside the
    /// audit's pinned base -- rows AND the rev pin file are present
    /// at f36095297. corr-w25-sched-nits' base row is likewise
    /// present: its END rewrite was the net-0 F-SN-REV-1 cure inside
    /// the integration leg, not a fused add.
    #[test]
    fn reaim_deltas_plus_one() {
        let rows_a = tracker_rows(&blob(AUTHORED_TIP, TRACKER));
        let rows_m = tracker_rows(&blob(MERGE, TRACKER));
        assert_eq!(rows_a, 1_263, "authored-tip row census");
        assert_eq!(rows_m - rows_a, 1, "END rows fused != +1");
        let decls_a = lib_decls(&blob(AUTHORED_TIP, LIB));
        let decls_m = lib_decls(&blob(MERGE, LIB));
        assert_eq!(decls_a, 1_477, "authored-tip decl census");
        assert_eq!(decls_m - decls_a, 1, "END decls fused != +1");
        let sites_a = grep_rev("fn defect_", AUTHORED_TIP, "kernel/tests/r01a-host/src/");
        let sites_m = grep_rev("fn defect_", MERGE, "kernel/tests/r01a-host/src/");
        assert_eq!(sites_a, 1_636, "authored-tip site census");
        assert_eq!(sites_m - sites_a, 1, "defect sites fused != +1");
        let base_t = blob(AUDIT_BASE, TRACKER);
        assert!(
            base_t.contains("| corr-w25-ld2-residues |")
                && base_t.contains("| rev-corr-ld2-residues |"),
            "ld2-residues rows missing at the pinned base"
        );
        assert!(
            base_t.contains("| corr-w25-sched-nits |"),
            "corr-w25-sched-nits row missing at the pinned base"
        );
        let spec = format!("{AUDIT_BASE}:kernel/tests/r01a-host/src/r_rev_corr_ld2_residues.rs");
        git(&["cat-file", "-e", spec.as_str()]);
    }

    /// Re-aim (s06/mem): corr-w25-acrev corrected the cites this pin once
    /// froze as stale -- both ledger rows, the audit doc and the sites
    /// receipt carry Re-aim markers now. The pin re-derives the CORRECTED
    /// state: the mechanisms moved to ustar.rs:159 (typeflag gate) and
    /// collection.rs:106 (BadMagic arm), and the stale cites left the
    /// live record.
    #[test]
    fn stale_cites_re_derived() {
        let f = read_anchor(FINDINGS);
        let r3 = f
            .lines()
            .find(|l| l.starts_with("| F-CMP-3 |"))
            .expect("F-CMP-3 row");
        assert!(
            !r3.contains("ustar.rs:56-58,121-125"),
            "stale cite still in F-CMP-3"
        );
        let r5 = f
            .lines()
            .find(|l| l.starts_with("| F-CMP-5 |"))
            .expect("F-CMP-5 row");
        assert!(
            !r5.contains("collection.rs:96-97"),
            "stale cite still in F-CMP-5"
        );
        let u = read_anchor(USTAR);
        let ul: Vec<&str> = u.lines().collect();
        let gate = ul
            .iter()
            .position(|l| l.contains("typeflag == b'0'"))
            .expect("typeflag gate")
            + 1;
        assert_eq!(gate, 159, "typeflag gate drifted off :159");
        let tests = ul
            .iter()
            .position(|l| l.contains("mod tests"))
            .expect("mod tests")
            + 1;
        assert_eq!(tests, 198, "mod tests drifted off :198");
        for ln in 121..=125usize {
            assert!(
                !ul[ln - 1].contains("typeflag"),
                "cited line :{ln} carries the mechanism"
            );
        }
        let c = read_anchor(COLLECTION);
        let cl: Vec<&str> = c.lines().collect();
        let bad = cl
            .iter()
            .position(|l| l.contains("if bytes[0..4] != MANIFEST_MAGIC"))
            .expect("BadMagic arm")
            + 1;
        assert_eq!(bad, 106, "BadMagic arm drifted off :106");
        let d = read_anchor(AUDIT_DOC);
        assert!(
            !d.contains("121-125") && !d.contains("collection.rs:96-97"),
            "the audit doc still carries the corrected cites"
        );
        let s = read_anchor(AUDIT_SITES);
        assert!(
            s.contains("Re-aim (corr-w25-acrev)"),
            "sites receipt not re-aimed"
        );
        assert!(
            !s.contains(":121-125"),
            "sites receipt still cites :121-125"
        );
    }

    /// F-AC-REV-1 (n): F-CMP-3's ledger row + doc section + sites
    /// receipt cite `ustar.rs:56-58,121-125`, but the typeflag skip
    /// the row describes lives at ustar.rs:67-68 (the advance loop
    /// at :88-90); :121-125 sits inside `mod tests`. F-CMP-5's row +
    /// doc + sites cite `collection.rs:96-97` for the short-frame
    /// BadMagic arm; the arm is at :98-99. Armed-RED: flips green
    /// when the ledger row + doc cites point at the carrying lines
    /// (the frozen sites.txt receipt is not re-pinned).
    #[test]
    fn defect_n_acrev1_stale_site_cites() {
        let f = read_anchor(FINDINGS);
        let r3 = f
            .lines()
            .find(|l| l.starts_with("| F-CMP-3 |"))
            .unwrap_or("");
        let r5 = f
            .lines()
            .find(|l| l.starts_with("| F-CMP-5 |"))
            .unwrap_or("");
        let d = read_anchor(AUDIT_DOC);
        assert!(
            !r3.contains("121-125")
                && !r5.contains("collection.rs:96-97")
                && !d.contains("121-125")
                && !d.contains("collection.rs:96-97"),
            "F-CMP-3/F-CMP-5 records still cite stale lines \
             (want ustar.rs:67-68,:88-90 and collection.rs:98-99)"
        );
    }

    /// F-AC-REV-2 (n): the integrator's re-aim comments in the merged
    /// r_audit_component.rs attribute the fused growth to
    /// "rev-corr-ld2-residues + rev-corr-sched-nits" and attest
    /// "+2 live" twice plus "+7 defect sites fused" -- but the honest
    /// authored->merge delta is +1/+1/+1 via the sched-nits leg
    /// alone: rev-corr-ld2-residues (row + pin file) already sat
    /// inside the pinned base, and corr-w25-sched-nits' END rewrite
    /// was the net-0 F-SN-REV-1 cure. reaim_deltas_plus_one proves
    /// the delta; this pin asserts the comments were corrected.
    #[test]
    fn defect_n_acrev2_reaim_comment_misattribution() {
        let p = read_anchor(AUDIT_PIN);
        for bad in [
            "rev-corr-ld2-residues + rev-corr-sched-nits",
            "same two fused END decls",
            "+7 defect sites fused",
        ] {
            assert!(!p.contains(bad), "misattributed re-aim comment: {bad}");
        }
    }

    /// F-AC-REV-3 (n): two armed pins under-cover their declared
    /// heals. defect_cmp_3's arm still greens on a heal that keeps
    /// the literal typeflag gate but refuses pax members (the
    /// finding's own declared healed shape "pax members are refused
    /// explicitly" never flips it). defect_cmp_5 reads only
    /// VALIDATOR -- the collection.rs short-frame arm the finding
    /// spans is consulted by no pin. Armed-RED: flips green when
    /// cmp_3's arm covers the pax-refusal shape (e.g. an accepted
    /// `b'x'` literal) and cmp_5's assert consults COLLECTION.
    #[test]
    fn defect_n_acrev3_pin_heal_coverage_gap() {
        let p = read_anchor(AUDIT_PIN);
        let i = p
            .find("fn defect_cmp_3_ustar_checksum_pax")
            .expect("cmp_3 fn");
        let w3 = &p[i..p.len().min(i + 1_200)];
        assert!(
            w3.contains("b'x'"),
            "cmp_3 arm still blind to the literal-preserving pax refusal"
        );
        let j = p
            .find("fn defect_cmp_5_diagnostic_class_drift")
            .expect("cmp_5 fn");
        let w5 = &p[j..p.len().min(j + 1_200)];
        assert!(
            w5.contains("COLLECTION"),
            "cmp_5 assert never reads the collection.rs arm"
        );
    }

    /// This lane's authored window is records-only: doc + findings +
    /// TRACK-U + pin + lib.rs + .gitignore + evidence + sidecar.
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE, SIDECAR];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with(&format!("{EVIDENCE}/")),
                "non-records file in the lane window: {line}"
            );
        }
    }

    /// Live census cells at this lane's tip. Re-aim (s06/mem): re-derived
    /// at the S06 integration tip -- TRACK-U 1,307 rows, 1,529 decls,
    /// 1,729 defect sites (1,719 sibling + this file's 10), kernel/src
    /// 177,232 loc, arch 21,760 loc. The audit-tip cells were
    /// 1,266 / 1,480 / 1,644+mine / 175,459 / 21,725.
    #[test]
    fn census_cells_live_at_tip() {
        let t = read_anchor(TRACKER);
        assert_eq!(tracker_rows(&t), 1_307, "TRACK-U row census drifted");
        let l = read_anchor(LIB);
        assert_eq!(lib_decls(&l), 1_529, "pub mod decl census drifted");
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 10, "3 defect pins + 7 self-referential needles");
        let sites = count_in_dir("kernel/tests/r01a-host/src", "fn defect_");
        assert_eq!(sites, 1_719 + mine, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 177_232, "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 21_760, "kernel/src/arch loc");
        assert!(
            t.lines()
                .last()
                .map(|l| l.starts_with("| rev-audit-component |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            l.lines()
                .rev()
                .find(|x| x.starts_with("pub mod "))
                .map(|x| x.trim() == "pub mod r_rev_audit_component;" || crate::successor_admits(x))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
    }

    /// This lane's own records landed: TRACK-U row, the three lib.rs
    /// admits (sorted MODS seat, pair-adjacent ROWS seat, END decl),
    /// the .gitignore negations, the review doc, the ledger section +
    /// rows, the evidence dir, and the sidecar.
    #[test]
    fn lane_records_admitted() {
        let t = read_anchor(TRACKER);
        assert!(t.contains("| rev-audit-component |"), "TRACK-U row");
        let l = read_anchor(LIB);
        assert!(l.contains("\"r_rev_audit_component\""), "MODS seat");
        assert!(l.contains("\"| rev-audit-component |\""), "ROWS seat");
        assert!(l.contains("pub mod r_rev_audit_component;"), "END decl");
        let a = l
            .find("\"r_rev2_corr_echo_gate_defaults\"")
            .expect("MODS lb");
        let b = l.find("\"r_rev_audit_component\"").expect("MODS seat");
        let c = l.find("\"r_rev_audit_ipc_threads\"").expect("MODS ub");
        assert!(a < b && b < c, "MODS seat not sorted");
        let x = l.find("\"| w25-audit-component |\"").expect("ROWS lb");
        let y = l.find("\"| rev-audit-component |\"").expect("ROWS seat");
        let z = l.find("\"| audit-d3-1 |\"").expect("ROWS ub");
        assert!(x < y && y < z, "ROWS seat not pair-adjacent");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-component/**/*.log",
            "!kernel/logs/rev-audit-component/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-component.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let d = read_anchor(DOC);
        assert!(d.contains("VERDICT: SOUND") && d.contains("F-AC-REV-3"));
        let f = read_anchor(FINDINGS);
        assert!(f.contains("### rev-audit-component findings"));
        for n in 1..=3usize {
            let row = f
                .lines()
                .find(|l| l.starts_with(&format!("| F-AC-REV-{n} |")))
                .unwrap_or("");
            // Re-aim (s06/mem): corr-w25-acrev flipped all three rows to
            // MERGED; the pin froze the minted OPEN tail. Accept either
            // terminal disposition (the corr-acrev sidecar discloses the
            // mandated flip, kernel/logs/solo-integration/corr-acrev.cmd.txt:101-109).
            assert!(
                row.ends_with("| OPEN |") || row.ends_with("| MERGED |"),
                "F-AC-REV-{n} row: {row}"
            );
        }
        let ev = anchor_path(EVIDENCE);
        assert!(ev.is_dir(), "evidence dir exists");
        for name in [
            "union.txt",
            "census.txt",
            "suite.log",
            "audit-component.txt",
            "markers.txt",
            "us-ascii.txt",
            "abi-freeze.txt",
            "fmt.txt",
        ] {
            assert!(ev.join(name).exists(), "evidence missing: {name}");
        }
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("TIMESTAMP") && sc.contains("VERDICT: SOUND"));
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        let mut rels: Vec<String> = vec![DOC.into(), SELF_RS.into(), SIDECAR.into()];
        for name in [
            "union.txt",
            "census.txt",
            "suite.log",
            "audit-component.txt",
            "markers.txt",
            "us-ascii.txt",
            "abi-freeze.txt",
            "fmt.txt",
        ] {
            rels.push(format!("{EVIDENCE}/{name}"));
        }
        for rel in &rels {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
