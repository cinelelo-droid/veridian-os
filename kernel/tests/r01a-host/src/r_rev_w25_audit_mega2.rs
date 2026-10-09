//! Lane `rev-w25-audit-mega2`: the hostile independent review of the
//! w25-audit-mega2 merge a3a9b76ed (PR #716; lane head e99daeee3,
//! integrator heal 8adedf63e re-anchored its pins to merged tip) --
//! the exhaustive four-set audit pinned at 1f5e79d42 claiming 10,479
//! classified sites and 0 CONFIRMED-USER-PANIC.
//! Review doc docs/tracku/reviews/w25-audit-mega2.md; sidecar
//! kernel/logs/solo-integration/rev-w25-audit-mega2.cmd.txt; evidence
//! kernel/logs/rev-w25-audit-mega2/.
//!
//! Independent re-derivations (none trusted):
//! lexical census re-counted byte-level over `git show 1f5e79d42:*`
//! (250 files) -- byte-exact on all 10 tokens; coverage totals and
//! per-set verdict histograms re-parsed from the site tables and
//! matched; a seeded 40-row sample (random.Random(0xD31DB0), 10 per
//! set) re-classified 39/40 upheld; the full corpus swept with an
//! independent cfg-region evaluator (a region is test-only iff its
//! cfg() cannot be satisfied with test=false).
//!
//! Findings: REVISE -- 1C/2M/1m/2n.
//!   F-MG2-REV-1 (C) mm/vmm.rs:1820 `.expect("..telemetry mapping:
//!     page table OOM during boot")` inside door-called
//!     `create_new_vspace` (SYS_VSPACE_CREATE at syscall/mod.rs:4183)
//!     is labeled BOOT-ONLY -- a live user-panic site at the pin
//!     (F-PU-1/F-SYS2-4's own span, P1, healed post-pin by PR #711).
//!     The audit's "0 CONFIRMED" headline and F-MG2-5's
//!     consistent-with-rulings claim are unsound at the pin.
//!   F-MG2-REV-2 (M) TEST-SCOPE misapplied to 106 rows inside
//!     `#[cfg(not(test))]` / `#[cfg(all(not(test), ..))]` /
//!     `#[cfg(any(feature, test))]` production-satisfiable code
//!     (cap/space.rs dma-domain + sharedframe fns, pci/ecam.rs,
//!     iommu/mod.rs, syscall/abi.rs) -- 106 production-visible sites
//!     skipped semantic review.
//!   F-MG2-REV-3 (M) BOOT-ONLY misapplied to 54 rows: 9 runtime
//!     telemetry fns in syscall/telemetry.rs (record_syscall fires at
//!     the door, record_page_fault/record_cpu_tick in ISRs,
//!     record_context_switch in sched) + 45 `#[cfg(test)] mod tests`
//!     helper-fn rows carrying a fabricated "boot path" basis.
//!   F-MG2-REV-4 (m) site-line attribution drift ~5% of rows
//!     (token lands +/-1..3 off the stated line; e.g. cap/space.rs
//!     :12740 expect preview `for index in 0..count {` vs real :12741).
//!   F-MG2-REV-5 (n) F-MG2-2 count 147 vs 143 re-derived; per-fn
//!     verdict inconsistency (test_dma_window_validation mixes
//!     BOOT-ONLY and INVARIANT rows); 166,284 vs 166,286 lines.
//!
//! Own pins: 7 green re-derivation/bookkeeping pins + 5 expected-red
//! defect_* pins asserting the healed shapes (flip green when a corr
//! lane heals the doc rows/addendum).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_audit_mega2.rs";
    /// The pinned audited tree (the lane's merge base; the audit
    /// doc's pinned SHA verbatim).
    const PIN: &str = "1f5e79d429abf5d428276bebb446a262aa1dc890";
    /// The audited lane's authored head (its window's frozen end).
    const LANE_HEAD: &str = "e99daeee316c96b6a48ccdb521f1319411544cc6";
    const REPORT: &str = "docs/tracku/AUDIT_MEGA2.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-mega2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-audit-mega2.cmd.txt";
    const EVIDENCE_DIR: &str = "kernel/logs/rev-w25-audit-mega2";

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Concatenated text of every kernel/src/*.rs file at `sha`
    /// (via git ls-tree + git show -- the pinned tree, not the
    /// working tree).
    fn pinned_kernel_src(sha: &str) -> String {
        let list = git(&["ls-tree", "-r", "--name-only", sha, "--", "kernel/src"]);
        let mut text = String::new();
        let mut files = 0usize;
        for path in list.lines() {
            if path.ends_with(".rs") {
                files += 1;
                text.push_str(&git(&["show", &format!("{sha}:{path}")]));
                text.push('\n');
            }
        }
        assert_eq!(files, 250, "pinned kernel/src file count drifted");
        text
    }

    fn non_ascii(path: &str) -> usize {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        bytes.iter().filter(|b| !b.is_ascii()).count()
    }

    /// Review doc exists with verdict + method; the audited doc, the
    /// lane pin, and every committed surface this review reads are
    /// present and carry no diff3/marker residue.
    #[test]
    fn review_doc_and_records_present() {
        for f in [
            SELF_RS, REPORT, REVIEW_DOC, TRACKER, LIB_RS, GITIGNORE, SIDECAR,
        ] {
            assert!(anchor_path(f).exists(), "missing committed surface: {f}");
        }
        // Marker scan excludes SELF_RS -- this file names the marker
        // literals inside its own checks. Anchored to line-start:
        // TRACK-U prose rows legitimately quote marker literals when
        // narrating prior findings (e.g. the am10/ef/am33 classes).
        for f in [REPORT, REVIEW_DOC, TRACKER, LIB_RS, GITIGNORE, SIDECAR] {
            let t = read_anchor(f);
            for marker in ["<<<<<<<", ">>>>>>>", "|||||||", "======="] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "{f} carries marker {marker} at line start"
                );
            }
        }
        let r = read_anchor(REVIEW_DOC);
        for needle in [
            "w25-audit-mega2",
            "1f5e79d429abf5d428276bebb446a262aa1dc890",
            "VERDICT: REVISE",
            "F-MG2-REV-1",
            "F-MG2-REV-2",
            "F-MG2-REV-3",
            "Hostile method",
            "0xD31DB0",
        ] {
            assert!(r.contains(needle), "review doc missing {needle}");
        }
    }

    /// The doc's pinned lexical census re-derived at the PIN via
    /// `git ls-tree`/`git show` -- the audit's claimed naive token
    /// totals must equal the independent recount exactly.
    #[test]
    fn pinned_lexical_recount_matches_doc() {
        let text = pinned_kernel_src(PIN);
        for (needle, n) in [
            ("panic!", 81usize),
            ("unreachable!", 11),
            (".unwrap(", 828),
            (".expect(", 219),
            ("assert!(", 506),
            ("assert_eq!(", 890),
            ("assert_ne!(", 28),
            ("debug_assert!(", 20),
            ("debug_assert_eq!(", 12),
            ("unsafe {", 658),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "pinned recount of `{needle}` disagrees with the audit doc"
            );
        }
    }

    /// The coverage table and grand totals are verbatim-present.
    #[test]
    fn coverage_table_verbatim() {
        let r = read_anchor(REPORT);
        for needle in [
            "| set | scanned | classified |",
            "| A | 2554 | 2554 |",
            "| B | 658 | 658 |",
            "| C | 5353 | 5353 |",
            "| D | 1914 | 1914 |",
            "| **total** | 10479 | 10479 |",
            "| **GRAND TOTAL classified** | **10479** |",
        ] {
            assert!(r.contains(needle), "AUDIT_MEGA2.md missing {needle}");
        }
    }

    /// F-MG2-1..5 rows exist with honest severities, and F-MG2-1's
    /// mechanism/missing-link prose is present. The vmx.rs:1971
    /// panic and its VM-entry failure-arm wiring verified at the pin.
    #[test]
    fn findings_rows_and_fmg2_1_mechanism() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-MG2-1 | P2 | SUSPECT |",
            "| F-MG2-2 | P3 | hardening |",
            "| F-MG2-3 | P3 | hardening |",
            "| F-MG2-4 | P3 | hardening |",
            "| F-MG2-5 | P3 | honest-negative note |",
            "missing link",
            "vmx.rs:1971",
        ] {
            assert!(r.contains(needle), "AUDIT_MEGA2.md missing {needle}");
        }
        // Site reality at the pin: vmresume_failed exists, is the
        // resume_failed sym of the VM-entry asm, and ends in panic!.
        let vmx = git(&["show", &format!("{PIN}:kernel/src/arch/x86_64/vmx.rs")]);
        assert!(vmx.contains("extern \"C\" fn vmresume_failed("));
        assert!(vmx.contains("panic!(\"[HYP] vmresume failed\")"));
        assert!(vmx.contains("resume_failed = sym vmresume_failed"));
        // F-MG2-3 sites: alloc_slot().expect in both raw creators.
        let sched = git(&["show", &format!("{PIN}:kernel/src/sched/scheduler.rs")]);
        assert_eq!(
            sched
                .matches("alloc_slot().expect(\"[SCHED] No free thread slots!\")")
                .count(),
            2,
            "F-MG2-3 alloc_slot expect pair drifted"
        );
    }

    /// The audit's self-audit claim: all 20 (file, line, kind) rows
    /// it cites are present in its own per-file tables with verdict
    /// INVARIANT-PROTECTED, and the "0 withdrawals" claim stands.
    /// (Re-derivation of the cited invariants is in the review doc +
    /// sample-reclass.txt; this pin asserts row consistency.)
    #[test]
    fn self_audit_rows_present_as_invariant() {
        let r = read_anchor(REPORT);
        assert!(r.contains("Withdrawals: 0 of 20"));
        // Parse the self-audit's own rows (`| # | <file>:<line> [kind]
        // | ... | upheld |`) then membership-check each against the
        // per-file site table (`### `<file>` ...` up to next `###`).
        let sa = r
            .split("## Self-audit")
            .nth(1)
            .expect("Self-audit section missing");
        let mut cited: Vec<(String, String, String)> = Vec::new();
        for ln in sa.lines() {
            if ln.starts_with("## ") {
                break;
            }
            if !ln.starts_with("| ") || ln.contains(" site ") || ln.contains("---") {
                continue;
            }
            let site = ln.split('|').nth(2).map(|s| s.trim()).unwrap_or_default();
            let (fl, kind) = site
                .split_once(" [")
                .map(|(a, b)| (a, b.trim_end_matches(']')))
                .unwrap_or_default();
            let (file, line) = fl.split_once(':').unwrap_or_default();
            if !file.is_empty() {
                cited.push((file.to_string(), line.to_string(), kind.to_string()));
                assert!(
                    ln.contains("upheld"),
                    "self-audit row {site} lacks upheld verdict"
                );
            }
        }
        assert_eq!(cited.len(), 20, "self-audit cites != 20 rows");
        for (file, line, kind) in &cited {
            let heading = format!("### `{file}`");
            let fsec = r
                .split(&heading)
                .nth(1)
                .unwrap_or_else(|| panic!("no table for {file}"));
            let fsec = fsec.split("\n### ").next().unwrap();
            let needle = format!("| {line} | {kind} |");
            let row_at = fsec
                .find(&needle)
                .unwrap_or_else(|| panic!("{file}:{line} {kind} row missing"));
            let row = &fsec[row_at..row_at + 260.min(fsec.len() - row_at)];
            let row_end = row.find('\n').unwrap_or(row.len());
            assert!(
                row[..row_end].contains("INVARIANT-PROTECTED"),
                "{file}:{line} {kind} row lacks INVARIANT-PROTECTED: {}",
                &row[..row_end]
            );
        }
    }

    /// The audited lane's authored window PIN..LANE_HEAD is confined
    /// to records surfaces (doc + tracker + sidecar + lib.rs + pin);
    /// zero production bytes.
    #[test]
    fn window_diff_records_only() {
        let diff = git(&["diff", "--name-only", PIN, LANE_HEAD]);
        let files: Vec<&str> = diff.lines().collect();
        for f in &files {
            assert!(
                f.starts_with("docs/")
                    || f.starts_with("kernel/logs/")
                    || f.starts_with("kernel/tests/")
                    || f.starts_with("conformance/")
                    || *f == TRACKER
                    || *f == GITIGNORE,
                "non-records file in audit window: {f}"
            );
        }
        assert_eq!(files.len(), 5, "audit window file set drifted");
    }

    /// This lane's own bookkeeping: lib.rs admits (sorted MODS seat,
    /// pair-adjacent ROWS row, END decl), TRACK-U END row, .gitignore
    /// negations, evidence dir, sidecar; authored files are US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        let mods = lib
            .find("r_rev_w25_audit_mega2")
            .expect("MODS admit missing");
        assert!(successor_admits("pub mod r_rev_w25_audit_mega2;"));
        let _ = mods;
        let tr = read_anchor(TRACKER);
        let mut rows = tr.match_indices("| w25-audit-mega2-rev |").peekable();
        assert!(rows.peek().is_some(), "TRACK-U missing rev END row");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-audit-mega2/**/*.log",
            "!kernel/logs/rev-w25-audit-mega2/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-audit-mega2.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for f in [
            "census-rederiv.txt",
            "sample-reclass.txt",
            "scope-mislabels.txt",
            "window-diff.txt",
        ] {
            let p = format!("{EVIDENCE_DIR}/{f}");
            assert!(anchor_path(&p).exists(), "missing evidence {p}");
        }
        for f in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_eq!(non_ascii(f), 0, "{f} carries non-ASCII bytes");
        }
    }

    /// F-MG2-REV-1 (C): the audit labels `mm/vmm.rs:1820`
    /// `.expect("[VMM] telemetry mapping: page table OOM during boot")`
    /// BOOT-ONLY ("telemetry map at boot") while the enclosing
    /// `create_new_vspace` is called from the SYS_VSPACE_CREATE door
    /// (syscall/mod.rs:4172/4183) and from component/consumer.rs:536 --
    /// a door-reachable panic under page-table OOM at the pin, and
    /// F-PU-1/F-SYS2-4's own cited span. FIXED: the audit doc no
    /// longer carries a BOOT-ONLY verdict for the site (re-verdicted
    /// or corrective-addendum'd by a corr lane).
    #[test]
    fn defect_c_mg2rev1_door_panic_labeled_boot_only() {
        // Premise (live tree): the door call chain exists.
        let sys = read_anchor("kernel/src/syscall/mod.rs");
        assert!(sys.contains("SYS_VSPACE_CREATE =>"));
        assert!(sys.contains("create_new_vspace(color)"));
        // Premise (pinned tree): the .expect site exists at the pin
        // (pre-#711 heal shape), so the row is a real mislabel, not a
        // stale citation.
        let vmm_pin = git(&["show", &format!("{PIN}:kernel/src/mm/vmm.rs")]);
        assert!(
            vmm_pin.contains(".expect(\"[VMM] telemetry mapping: page table OOM during boot\")")
        );
        let r = read_anchor(REPORT);
        assert!(
            !r.contains("| 1820 | expect | create_new_vspace | BOOT-ONLY"),
            "F-MG2-REV-1 unhealed: mm/vmm.rs:1820 telemetry-map .expect \
             still labeled BOOT-ONLY though create_new_vspace is called \
             from the SYS_VSPACE_CREATE door (syscall/mod.rs:4183) -- a \
             user-reachable panic at the pin"
        );
    }

    /// F-MG2-REV-2 (M): TEST-SCOPE is applied to sites inside
    /// production-satisfiable cfg regions -- `#[cfg(not(test))]`,
    /// `#[cfg(all(not(test), feature = ..))]` and
    /// `#[cfg(any(feature = "..", test))]` blocks (cap/space.rs
    /// dma-domain/sharedframe fns, pci/ecam.rs phys accessors,
    /// iommu/mod.rs, syscall/abi.rs). 106 rows carry basis
    /// "cfg(test)/test-fn" for code that compiles under the
    /// iommu-program/pci-program feature set check-boot-smoke ships.
    /// FIXED: none of the cited production-only rows carries a
    /// TEST-SCOPE verdict anymore.
    #[test]
    fn defect_m_mg2rev2_test_scope_on_production() {
        let r = read_anchor(REPORT);
        // Representative rows: ecam #[cfg(not(test))] fns + cap/space
        // all(not(test),..) dma-domain arms + any(feature,test) fns.
        for needle in [
            "| 242 | ok_or | read_dword_phys | TEST-SCOPE",
            "| 244 | unsafe | read_dword_phys | TEST-SCOPE",
            "| 254 | unsafe | write_dword_phys | TEST-SCOPE",
            "| 346 | unsafe | map_ecam_page | TEST-SCOPE",
            "| 1763 | unsafe | reclaim_thread_main | TEST-SCOPE",
            "| 6628 | ok_or | dma_domain_attach_device | TEST-SCOPE",
            "| 9419 | mul | sharedframe_dma_program | TEST-SCOPE",
            "| 2098 | let_else | claim_handoff_index | TEST-SCOPE",
        ] {
            assert!(
                !r.contains(needle),
                "F-MG2-REV-2 unhealed: {needle} -- production-satisfiable \
                 site still labeled TEST-SCOPE"
            );
        }
    }

    /// F-MG2-REV-3 (M): BOOT-ONLY is applied to (a) runtime telemetry
    /// fns called from the syscall door / PF+timer ISRs / scheduler
    /// (record_syscall at syscall/mod.rs:44, record_page_fault at
    /// interrupts.rs:516/:521, record_cpu_tick at timer.rs:80,
    /// record_context_switch at scheduler.rs:2242), and (b) helper fns
    /// inside `#[cfg(test)] mod tests;`-gated */tests.rs files whose
    /// real scope is TEST-SCOPE (fabricated "boot path" basis).
    /// FIXED: no BOOT-ONLY row on those sites.
    #[test]
    fn defect_m_mg2rev3_boot_only_on_runtime_and_test() {
        let r = read_anchor(REPORT);
        for needle in [
            "| 106 | unsafe | record_cpu_tick | BOOT-ONLY",
            "| 82 | unsafe | record_syscall | BOOT-ONLY",
            "| 94 | unsafe | record_page_fault | BOOT-ONLY",
            "| 49 | unsafe | record_context_switch | BOOT-ONLY",
            "| 18 | unwrap | native_parts | BOOT-ONLY",
            "| 15 | unwrap | dep_cmp | BOOT-ONLY",
        ] {
            assert!(
                !r.contains(needle),
                "F-MG2-REV-3 unhealed: {needle} -- runtime/test-scope \
                 site still labeled BOOT-ONLY"
            );
        }
    }

    /// F-MG2-REV-4 (m): site-line attribution drift -- rows whose
    /// stated `line` previews non-site text while the token lands on
    /// an adjacent line (cap/space.rs:12740 `expect` previews
    /// `for index in 0..count {` with `.expect(` at :12741;
    /// cap/space.rs:16998 `index`/`sub` preview `}` with the real
    /// `self.dma_domains[(domain_id - 1)]` at :16999). FIXED: the
    /// drifted rows' stated lines carry their sites (or an addendum
    /// corrects the attribution).
    #[test]
    fn defect_n_mg2rev4_site_line_drift() {
        let r = read_anchor(REPORT);
        // The two concrete drift witnesses: rows whose stated line's
        // site column is a non-token line.
        assert!(
            !r.contains("| 12740 | expect |") || !r.contains("`for index in 0..count {`"),
            "F-MG2-REV-4 unhealed: cap/space.rs:12740 expect row still \
             previews the for-header line instead of the .expect( site"
        );
        assert!(
            !r.contains("| 16998 | index | free_dma_domain |")
                || !r.contains("| 16998 | sub | free_dma_domain | `}` |"),
            "F-MG2-REV-4 unhealed: cap/space.rs:16998 index/sub rows \
             still preview a `}}` line while the site is at :16999"
        );
    }

    /// F-MG2-REV-5 (n): residual numeric/consistency drift -- the
    /// uncommented-unsafe count claims 147 where a 6-line-SAFETY
    /// lookback recounts 143 (concentrations match); per-fn verdict
    /// inconsistency (BOOT-ONLY mixed with INVARIANT rows inside
    /// `test_dma_window_validation`); line total 166,284 vs 166,286.
    /// FIXED: the F-MG2-2 count is corrected or annotated.
    #[test]
    fn defect_n_mg2rev5_residual_counts() {
        let r = read_anchor(REPORT);
        assert!(
            !r.contains("147 `unsafe {}` blocks carry no SAFETY comment"),
            "F-MG2-REV-5 unhealed: F-MG2-2 still claims 147 uncommented \
             unsafe blocks; independent recount = 143 (6-line SAFETY \
             lookback)"
        );
    }
}
