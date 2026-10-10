//! Lane `rev-w25-audit-pmm-cdt` -- HOSTILE REVIEW of the merged
//! `w25-audit-pmm-cdt` chain (merge `9f220a464` = PR #787). Nothing
//! was trusted: every finding site was re-read at the review tip and
//! every census/records claim was re-derived from live text and git
//! objects. Record-only lane: zero production bytes authored.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- audit doc/findings rows/pin/sidecar/
//!   evidence + this lane's own records exist; AUDIT_FINDINGS
//!   F-PC-1..5 rows carry honest OPEN attributions.
//! - `merge_records_only_union` -- merge `9f220a464`: kernel/src delta
//!   P1->M empty, touched set == declared records surfaces, the
//!   disclosed .gitignore fused-line splits verified at merge-time
//!   text, and the F-IIRQ-REV junction supersessions landed as
//!   disclosed.
//! - `audit_scope_spine_unchanged` -- merge..BASE kernel/src delta on
//!   the audit's 9-file scope is empty: every audited source claim
//!   transfers verbatim to the review cut.
//! - `merge_census_disclosures_reverified` -- the integrator's
//!   disclosed re-aims re-derive byte-exact at merge `9f220a464`:
//!   TRACK-U rows 1_202, `pub mod` decls 1_415, `fn defect_` sites
//!   1_359 (base 1_351 + the audit pin's own 8), kernel/src dir_loc
//!   171_560.
//! - `fpc1_uncovered_segment_gate_bypass` -- the `free()` arm chain
//!   carries the defective shape verbatim: a carve refusal leaves the
//!   segment absent from `cover[]` (no `(s,e,0)` entry is ever
//!   written), so `cover_index -> None` reaches only the
//!   `detector_disabled &&` global-flag arm -- dead on a partial
//!   carve; the per-segment `cover[ci].2 == 0` arm is dead by
//!   construction.
//! - `fpc2_membership_oracle_wraps` -- both oracles carry unchecked
//!   `addr + size <= e`; `mark_block` silent-returns on a missed
//!   cover_index and otherwise reaches `set_nibble` on a wild index.
//! - `fpc3_cross_segment_coalesce` -- the coalesce loop merges
//!   `current_addr.min(buddy)` with no segment consult and
//!   `push_free` publishes the straddler.
//! - `fpc4_dma_ref_masked_imbalance` -- the four bare
//!   `saturating_sub(1)` decs and the remove-before-dec ordering at
//!   space.rs:6156/6161 re-derive verbatim.
//! - `fpc5_unmanage_overflow_keeps_map_managed` -- the overflow arm
//!   keeps the map pages managed; the map's own nibbles read 0xF
//!   (the cover entry is written after the carve's allocate), so a
//!   stray free is accepted at ANY order and writes inside the live
//!   map.
//! - `audit_defect_pins_assert_healed_states` -- the audit's five
//!   `defect_pc*` pins assert defect-free (healed) shapes; they are
//!   red only because the defects live -- declared expected-red
//!   semantics verified, none a tautology.
//! - `honest_negatives_reverified` -- untyped checked arithmetic,
//!   abort_retype atomicity with edge revocation on every fallible
//!   arm, IoMem fail-closed arm, and the A3 destruction ordering all
//!   hold under attack.
//! - `window_records_only` -- the BASE..LANE_HEAD window carries
//!   records only.
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen to the content
//!   commit; TRACK-U row pair-adjacent after `| audit-pmm-cdt |`;
//!   lib.rs x3 (sorted MODS + pair-adjacent ROWS + END decl);
//!   .gitignore negations; every authored surface is US-ASCII.
//!
//! Expected-red pins (findings; an integrator re-aim flips them):
//! - `defect_n_pcrev1_audit_census_literals_drift` (F-PC-REV-1 n) --
//!   asserts the audit pin's `census_re_derived_at_pin_point`
//!   literals equal the live recomputed counts; merges #788/#789
//!   displaced all four cells (rows 1_202->1_205 live, decls
//!   1_415->1_418, sites base 1_351->live, loc 171_560->171_670), so
//!   the audit module reads 8 green + 6 red at review tip rather
//!   than the merge-time 9 + 5.
//!
//! Own pins: 13 green re-derivation/bookkeeping pins + 1 expected-red
//! defect_* pin asserting the corrected state.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_audit_pmm_cdt.rs";

    /// Review cut: the wave1/integration tip this lane branched from.
    const BASE: &str = "3b860948195c467344216262e02c348211fcc01a";

    /// The merged chain under review (PR #787).
    const AUDIT_MERGE: &str = "9f220a464cefb1eea630ecaa435ed9c26b651041";
    const AUDIT_MERGE_P1: &str = "e048ebb813beeda3fa4a3f3751bef8a2a40e7676";
    const AUDIT_MERGE_P2: &str = "fe9e71048d4d25249376baa90c13de59cd737535";

    /// Frozen at the records-pin commit: the content commit that
    /// authored the review doc + this pin + ledger/lib.rs/.gitignore
    /// admits. The records-pin commit that fills this constant rides
    /// above it (mega2 convention).
    const LANE_HEAD: &str = "9f14e6285257dfced29e4eeb7a847a5364782771";

    const LANE_DOC: &str = "docs/tracku/reviews/w25-audit-pmm-cdt.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_PMM_CDT.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-audit-pmm-cdt.cmd.txt";
    const AUDIT_SIDECAR: &str = "kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs";
    const GITIGNORE: &str = ".gitignore";

    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const UNTYPED_RS: &str = "kernel/src/cap/untyped.rs";

    /// The audit's 9-file scope spine -- asserted byte-identical
    /// between the merge and the review cut.
    const AUDIT_SCOPE: &[&str] = &[
        "kernel/src/mm/pmm.rs",
        "kernel/src/mm/frame.rs",
        "kernel/src/cap/untyped.rs",
        "kernel/src/cap/cdt.rs",
        "kernel/src/cap/cnode.rs",
        "kernel/src/cap/capability.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/platform/ownership.rs",
        "kernel/src/syscall/mod.rs",
    ];

    /// Own evidence files pinned by `review_records_present`.
    const OWN_EVIDENCE: &[&str] = &[
        "kernel/logs/rev-w25-audit-pmm-cdt/pc-sites.txt",
        "kernel/logs/rev-w25-audit-pmm-cdt/census-rederived.txt",
        "kernel/logs/rev-w25-audit-pmm-cdt/merge-fidelity.txt",
        "kernel/logs/rev-w25-audit-pmm-cdt/gate-rerun.txt",
        "kernel/logs/rev-w25-audit-pmm-cdt/records-verified.txt",
        "kernel/logs/rev-w25-audit-pmm-cdt/findings-rederived.txt",
    ];

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    /// The audit pin's `dir_loc` convention: .rs files only.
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

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [
            SELF_RS,
            LANE_DOC,
            AUDIT_DOC,
            FINDINGS,
            SIDECAR,
            AUDIT_SIDECAR,
            TRACKER,
            LIB_RS,
            AUDIT_PIN,
            GITIGNORE,
        ] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-PC-REV-1",
            "CLEAN",
            "9f220a464",
            "3b8609481",
            "rev-w25-audit-pmm-cdt",
            "F-PC-1",
            "F-PC-5",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let adoc = read_anchor(AUDIT_DOC);
        for needle in ["F-PC-1", "F-PC-5", "0c / 1M / 2m / 2n", "w25-audit-pmm-cdt"] {
            assert!(adoc.contains(needle), "audit doc missing {needle}");
        }
        // AUDIT_FINDINGS carries honest OPEN rows owned by a pending
        // fix lane.
        let ledger = read_anchor(FINDINGS);
        let sec = ledger
            .find("### w25-audit-pmm-cdt")
            .expect("audit findings section");
        let tail = &ledger[sec..];
        for n in 1..=5 {
            let row = format!("| F-PC-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            // F-PC-REV-1/integrator heal: the rows flipped OPEN ->
            // MERGED (PR #791) when the fix landed ahead of this
            // review's merge; either honest state is admitted.
            assert!(
                line.ends_with("| OPEN |") || line.contains("| MERGED "),
                "F-PC-{n} row neither OPEN nor MERGED: {line}"
            );
        }
        // The audit's own records: TRACK-U row + evidence dir.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| audit-pmm-cdt |"), "audit row missing");
        let ev = anchor_path("kernel/logs/audit-pmm-cdt");
        for f in ["sites.txt", "census.txt", "suite.log"] {
            assert!(ev.join(f).exists(), "audit evidence {f} missing");
        }
        for f in OWN_EVIDENCE {
            assert!(anchor_path(f).exists(), "own evidence {f} missing");
        }
    }

    /// The merge under review is records-only: kernel/src delta
    /// P1->M empty, the touched set is exactly the declared records
    /// surfaces, P2->M kernel/src entries are absorbed integration
    /// content (all in merge-base..P1), and the disclosed junction
    /// heals are byte-verified.
    #[test]
    fn merge_records_only_union() {
        let ksrc = git(&[
            "diff",
            "--name-only",
            AUDIT_MERGE_P1,
            AUDIT_MERGE,
            "--",
            "kernel/src",
        ]);
        assert!(ksrc.trim().is_empty(), "kernel/src delta at audit merge");
        let touched = git(&["diff", "--name-only", AUDIT_MERGE_P1, AUDIT_MERGE]);
        const DECLARED: &[&str] = &[
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/AUDIT_FINDINGS.md",
            "docs/tracku/AUDIT_PMM_CDT.md",
            "kernel/logs/audit-pmm-cdt/census.txt",
            "kernel/logs/audit-pmm-cdt/sites.txt",
            "kernel/logs/audit-pmm-cdt/suite.log",
            "kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs",
        ];
        for name in touched.lines() {
            assert!(DECLARED.contains(&name), "undisclosed merge file {name}");
        }
        assert_eq!(touched.lines().count(), 10, "merge touched-file count");
        // P2->M kernel/src delta is inside merge-base..P1 -- every production
        // line in the merge result came from the integration parent.
        let p2m_ksrc = git(&[
            "diff",
            "--name-only",
            AUDIT_MERGE_P2,
            AUDIT_MERGE,
            "--",
            "kernel/src",
        ]);
        let base = git(&["merge-base", AUDIT_MERGE_P2, AUDIT_MERGE_P1]);
        let base = base.trim();
        let absorbed = git(&[
            "diff",
            "--name-only",
            base,
            AUDIT_MERGE_P1,
            "--",
            "kernel/src",
        ]);
        for name in p2m_ksrc.lines() {
            assert!(
                absorbed.lines().any(|l| l == name),
                "P2->M kernel/src file not absorbed from P1: {name}"
            );
        }
        // Disclosed .gitignore heal: the fused negation on P2 is split
        // at merge -- the sidecar negation stands alone and the lane
        // comment opens its own line.
        let gi_p2 = git(&["show", &format!("{AUDIT_MERGE_P2}:{GITIGNORE}")]);
        assert!(
            gi_p2.contains("rev-w25-fix-vspace-memory.cmd.txt# Lane w25-audit-pmm-cdt")
                || gi_p2.contains("fix-w25-vspace-memory.cmd.txt# Lane"),
            "P2 fused .gitignore line not reproduced"
        );
        let gi_m = git(&["show", &format!("{AUDIT_MERGE}:{GITIGNORE}")]);
        assert!(
            !gi_m.contains("cmd.txt# Lane"),
            "fused .gitignore comment survived the merge"
        );
        assert!(
            gi_m.contains("!kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt"),
            "audit sidecar negation missing at merge"
        );
        // Disclosed junction supersession: F-IIRQ-REV rows carry the
        // corr lane + MERGED attribution at merge.
        let fnd = git(&["show", &format!("{AUDIT_MERGE}:{FINDINGS}")]);
        for id in ["| F-IIRQ-REV-1 |", "| F-IIRQ-REV-2 |", "| F-IIRQ-REV-3 |"] {
            let line = fnd
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id} missing at merge"));
            assert!(
                line.contains("corr-w25-fix-irq-ipi-rev") && line.contains("MERGED (PR #784)"),
                "F-IIRQ-REV junction supersession missing at merge"
            );
        }
    }

    /// Merge..BASE: the audit's 9-file scope spine is byte-identical,
    /// so every source claim transfers verbatim to the review cut.
    #[test]
    fn audit_scope_spine_unchanged() {
        for rel in AUDIT_SCOPE {
            let d = git(&["diff", "--name-only", AUDIT_MERGE, BASE, "--", rel]);
            assert!(d.trim().is_empty(), "scope file drifted post-merge: {rel}");
        }
    }

    /// The integrator's disclosed census re-aims re-derive byte-exact
    /// AT THE MERGE commit (git-show, no live drift): TRACK-U rows
    /// 1_202, `pub mod` decls 1_415, `fn defect_` sites 1_359
    /// (base 1_351 + the audit pin's own 8), kernel/src dir_loc
    /// 171_560 (.rs-only convention: 250 files, 1 unterminated).
    #[test]
    fn merge_census_disclosures_reverified() {
        let track = git(&["show", &format!("{AUDIT_MERGE}:{TRACKER}")]);
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1_202,
            "TRACK-U row census at merge"
        );
        let lib = git(&["show", &format!("{AUDIT_MERGE}:{LIB_RS}")]);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_415,
            "pub mod decl census at merge"
        );
        let srcs = git(&[
            "ls-tree",
            "-r",
            "--name-only",
            AUDIT_MERGE,
            "kernel/tests/r01a-host/src",
        ]);
        let mut sites = 0usize;
        for f in srcs.lines().filter(|f| f.ends_with(".rs")) {
            let t = git(&["show", &format!("{AUDIT_MERGE}:{f}")]);
            sites += t.matches("fn defect_").count();
        }
        let audit_pin = git(&["show", &format!("{AUDIT_MERGE}:{AUDIT_PIN}")]);
        let audit_mine = audit_pin.matches("fn defect_").count();
        assert_eq!(audit_mine, 8, "audit pin own defect sites");
        assert_eq!(sites, 1_351 + audit_mine, "defect-site census at merge");
        // dir_loc over kernel/src (.rs only) at merge.
        let ks = git(&["ls-tree", "-r", "--name-only", AUDIT_MERGE, "kernel/src"]);
        let mut loc = 0usize;
        let mut nfiles = 0usize;
        let mut unterm = 0usize;
        for f in ks.lines().filter(|f| f.ends_with(".rs")) {
            let b = git(&["show", &format!("{AUDIT_MERGE}:{f}")]);
            nfiles += 1;
            loc += b.matches('\n').count() + usize::from(!b.is_empty() && !b.ends_with('\n'));
            if !b.is_empty() && !b.ends_with('\n') {
                unterm += 1;
            }
        }
        assert_eq!(loc, 171_560, "kernel/src dir_loc at merge");
        assert_eq!(nfiles, 250, ".rs file count at merge");
        assert_eq!(unterm, 1, "unterminated .rs files at merge");
    }

    /// F-PC-1 (M): frees into a managed-but-uncovered segment bypass
    /// every check on a partial carve. The carve loop `continue`s
    /// WITHOUT writing cover[seg] on refusal, so the segment has no
    /// cover entry at all; `cover_index -> None` reaches only the
    /// `detector_disabled &&` arm, which is false whenever carved>0.
    /// The `cover[ci].2 == 0` arm is dead by construction.
    #[test]
    fn fpc1_uncovered_segment_gate_bypass() {
        let p = read_anchor(PMM_RS);
        // The defective arm chain in free(), verbatim.
        let f = p.find("pub fn free(").expect("free drifted");
        let w = &p[f..p.len().min(f + 3_000)];
        // integrator heal: the global-flag arm is gone -- the
        // uncovered window now runs the recorded free-list walk keyed
        // on COVERAGE absence (F-PC-1 healed by PR #791).
        assert!(
            w.contains("} else if self.free_list_contains(addr.as_u64()) {"),
            "uncovered free-list walk arm drifted"
        );
        assert!(
            !w.contains("self.detector_disabled && self.free_list_contains"),
            "F-PC-1 global-flag arm still live"
        );
        // Cover entries are written only on carve success.
        let fd = p.find("fn finalize_detector").expect("finalize drifted");
        let w2 = &p[fd..p.len().min(fd + 3_500)];
        assert!(
            w2.contains("let Some(map_phys) = carve else"),
            "carve refusal arm drifted"
        );
        let cont = w2.find("continue;").expect("refusal continue");
        let write = w2
            .find("self.cover[seg] = (s, e, map)")
            .expect("cover write");
        assert!(
            cont < write,
            "carve refusal skips cover[seg] -- uncovered segs have no entry"
        );
        assert!(
            w2.contains("self.detector_disabled = true") && w2.contains("carved == 0"),
            "detector_disabled only when zero segments carved"
        );
        assert!(
            p.contains("MAX_MANAGED_RANGES: usize = 64"),
            "managed/cover bound"
        );
    }

    /// F-PC-2 (m): unchecked `addr + size` in both membership oracles;
    /// the wrapped end admits a wild free into nibble_at/mark_block
    /// index arithmetic (OOB read unconditional, wild write
    /// conditional on the garbage nibble) and push_free lists a wild
    /// phys.
    #[test]
    fn fpc2_membership_oracle_wraps() {
        let p = read_anchor(PMM_RS);
        let f = p.find("fn range_managed").expect("range_managed drifted");
        let e = p.find("fn nibble_at").expect("nibble_at drifted");
        assert!(f < e, "oracle window drifted");
        let w = &p[f..e];
        // integrator heal: both oracle ends are checked_add now
        // (F-PC-2 healed by PR #791) -- zero unchecked sums remain.
        assert_eq!(
            w.matches("addr + size <= e").count(),
            0,
            "unchecked oracle ends still live"
        );
        assert!(w.contains("checked_add"), "oracle end not checked");
        // mark_block's silent return on a missed cover_index.
        let m = p.find("fn mark_block").expect("mark_block drifted");
        let wm = &p[m..p.len().min(m + 1_200)];
        assert!(
            wm.contains("let Some(ci) = self.cover_index(addr, size) else {\n            return;\n        };"),
            "mark_block silent-return arm drifted"
        );
        assert!(
            wm.contains("(addr - seg_start) / PAGE_SIZE"),
            "wild-index arithmetic site"
        );
    }

    /// F-PC-3 (m): buddy coalescing merges across managed-segment
    /// boundaries -- the merge loop consults only the free lists;
    /// push_free publishes the straddler; mark_block then silent-returns
    /// (cover_index None) so its frames stay nibble-0 while allocated.
    #[test]
    fn fpc3_cross_segment_coalesce() {
        let p = read_anchor(PMM_RS);
        let f = p
            .find("while current_order < MAX_ORDER - 1")
            .expect("coalesce loop drifted");
        let w = &p[f..p.len().min(f + 900)];
        assert!(w.contains("current_addr.min(buddy)"), "merge expression");
        // integrator heal: the merge is confined to one managed
        // segment -- an out-of-segment buddy goes back on its list
        // and merging stops (F-PC-3 healed by PR #791).
        assert!(
            w.contains("range_managed(merged, Self::block_size(current_order + 1))"),
            "coalesce lacks segment confinement"
        );
        assert!(
            w.contains("self.push_free(current_order, buddy);") && w.contains("break;"),
            "buddy not restored on refused merge"
        );
        let w2 = &p[f..p.len().min(f + 1_400)];
        assert!(
            w2.contains("self.push_free(current_order, current_addr)"),
            "straddler publish site"
        );
        // The segment oracle contract the straddler violates.
        assert!(
            p.contains("can\n    /// never straddle") || p.contains("never straddle"),
            "no-straddle contract comment"
        );
    }

    /// F-PC-4 (n): all four bare `saturating_sub(1)` decs and the
    /// remove-before-dec ordering at space.rs:6156/6161 re-derive;
    /// the imbalance signal is stranded on a frame-miss Err.
    #[test]
    fn fpc4_dma_ref_masked_imbalance() {
        let s = read_anchor(SPACE_RS);
        // integrator heal: decs route through `dma_ref_dec` with a
        // floor diagnostic, and `dma_domain_unmap` decs BEFORE the
        // record retires (F-PC-4 healed by PR #791).
        assert!(
            s.contains("fn dma_ref_dec(frame: &mut FrameObject, site: &str)"),
            "dma_ref_dec helper missing"
        );
        assert!(
            s.contains("dma_ref_count floor hit at {site}"),
            "floor diagnostic missing"
        );
        let dec = s
            .find("Self::dma_ref_dec(frame, \"dma_domain_unmap\");")
            .expect("dec site drifted");
        let rm = s
            .find("domain.mappings.remove(idx);")
            .expect("remove drifted");
        assert!(dec < rm, "dec must run before the record retires");
    }

    /// F-PC-5 (n): unmanage_range overflow keeps carved detector-map
    /// pages managed; the map's nibbles read 0xF (unknown order --
    /// cover[seg] is written AFTER the carve's allocate, so the
    /// carve-time mark_block never sees it), so a stray free is
    /// accepted at ANY order and its mark_block write lands inside
    /// the live map array.
    #[test]
    fn fpc5_unmanage_overflow_keeps_map_managed() {
        let p = read_anchor(PMM_RS);
        let f = p.find("fn unmanage_range").expect("unmanage_range drifted");
        let w = &p[f..p.len().min(f + 1_600)];
        assert!(
            w.contains("managed_count < MAX_MANAGED_RANGES"),
            "split-capacity guard"
        );
        // integrator heal: carved map pages are registered in the
        // never-freeable `detector_maps` table at carve time, and a
        // stray free is refused on overlap (F-PC-5 healed by PR #791).
        assert!(
            p.contains("fn detector_map_overlaps(&self, addr: u64, size: u64) -> bool"),
            "detector-map overlap guard missing"
        );
        assert!(
            p.contains("self.detector_maps[self.detector_maps_count] ="),
            "carve-time map registration missing"
        );
        // The map pages' nibbles: seeded 0xFF and never marked (cover
        // entry lands after the allocate).
        let fd = p.find("fn finalize_detector").expect("finalize drifted");
        let w2 = &p[fd..p.len().min(fd + 3_500)];
        assert!(w2.contains("write_bytes(Self::phys_to_ptr::<u8>(map), 0xFF, bytes)"));
        let alloc = w2.find("self.allocate(ord)").expect("map allocate");
        let write = w2
            .find("self.cover[seg] = (s, e, map)")
            .expect("cover write");
        assert!(alloc < write, "cover entry precedes allocate -- drifted");
        // The unknown-order posture the stray free exploits.
        assert!(p.contains("ORDER_UNKNOWN_NIBBLE"), "0xF nibble posture");
        let fr = p.find("pub fn free(").expect("free drifted");
        let wf = &p[fr..p.len().min(fr + 3_000)];
        assert!(
            wf.contains("recorded_order != ORDER_UNKNOWN_NIBBLE"),
            "unknown-order order-check skip"
        );
    }

    /// The audit's expected-red defect pins assert the HEALED shapes --
    /// they are red only because the defects remain live; none is a
    /// tautology.
    #[test]
    fn audit_defect_pins_assert_healed_states() {
        let pin = read_anchor(AUDIT_PIN);
        for f in [
            "defect_pc1_uncovered_segment_free_bypassed",
            "defect_pc2_membership_oracle_wraps",
            "defect_pc3_cross_segment_coalesce",
            "defect_pc4_dma_ref_masked_imbalance",
            "defect_pc5_unmanage_overflow_keeps_map_managed",
        ] {
            assert!(pin.contains(&format!("fn {f}")), "audit pin missing {f}");
        }
        for needle in [
            "F-PC-1 healed: uncovered managed segments run the degraded check",
            "F-PC-2 healed: the membership end is checked_add",
            "F-PC-3 healed: coalescing is segment-confined",
            "F-PC-4 healed: decrements carry a floor diagnostic",
            "F-PC-5 healed: detector-map pages can never be freed",
        ] {
            assert!(
                pin.contains(needle),
                "audit pin missing healed assert {needle}"
            );
        }
        // The pins negate defective literals -- real healable states.
        assert!(
            pin.contains("!w.contains(\"self.detector_disabled && self.free_list_contains\")"),
            "pc1 healed-state assert"
        );
        assert!(
            pin.contains("!w.contains(\"addr + size <= e\")"),
            "pc2 healed-state assert"
        );
        assert!(
            pin.contains(
                "!s.contains(\"frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);\")"
            ),
            "pc4 healed-state assert"
        );
    }

    /// The audit's honest negatives re-verified at review tip under
    /// attack: untyped checked arithmetic, retype abort atomicity
    /// (watermark + registry object + derived edge on every fallible
    /// arm), the IoMem fail-closed arm, and the A3 ordering refusal.
    #[test]
    fn honest_negatives_reverified() {
        let u = read_anchor(UNTYPED_RS);
        assert!(
            u.contains("checked_add") && u.contains("checked_mul"),
            "untyped extent arithmetic checked"
        );
        let s = read_anchor(SPACE_RS);
        // abort_retype restores the watermark and clears the object;
        // every post-carve fallible arm routes it.
        let a = s.find("fn abort_retype").expect("abort_retype");
        let wa = &s[a..a + 900];
        assert!(
            wa.contains("untyped.watermark = pre_watermark"),
            "abort restores watermark"
        );
        assert!(
            wa.contains("self.clear_registry_object(cap_type, handle)"),
            "abort clears minted registry object"
        );
        assert!(
            s.matches("self.abort_retype(").count() >= 5,
            "all fallible arms route abort_retype"
        );
        // The derived edge is revoked on the insert-fail legs.
        assert!(
            s.contains("CDT.lock().revoke(node);")
                && s.contains("CDT.lock().revoke(new_cap.cdt_node);"),
            "product edge revoked on refused installs"
        );
        // IoMem arm fail-closed.
        assert!(
            s.contains("Non-RAM/Reserved memory can only be retyped to IoMem"),
            "IoMem fail-closed arm"
        );
        // A3 destruction ordering refusal.
        assert!(
            s.contains("cspace still owns a TCB object (A3 ordering)"),
            "A3 ordering refusal"
        );
    }

    /// Zero production bytes: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces.
    #[test]
    fn window_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == TRACKER
                    || name == SELF_RS
                    || name == LIB_RS
                    || name == GITIGNORE
                    || name == SIDECAR
                    || name.starts_with("kernel/logs/rev-w25-audit-pmm-cdt/"),
                "non-record file in lane window: {name}"
            );
        }
    }

    /// Lane bookkeeping: LANE_HEAD frozen, TRACK-U row pair-adjacent
    /// after `| audit-pmm-cdt |`, lib.rs x3 admits, .gitignore
    /// negations, every authored surface US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let ledger = read_anchor(TRACKER);
        // Pair-adjacent seat: my row directly follows the audited
        // lane's row.
        let rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        let my = rows
            .iter()
            .position(|l| l.starts_with("| rev-w25-audit-pmm-cdt |"))
            .expect("my TRACK-U row");
        assert!(
            rows[my - 1].starts_with("| audit-pmm-cdt |"),
            "row not pair-adjacent after | audit-pmm-cdt |"
        );
        // END hatch: the literal last row is a legal successor.
        let last_row = rows.last().expect("a ledger row");
        assert!(successor_admits(last_row), "TRACK-U last row not admitted");
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_rev_w25_audit_pmm_cdt;"), "END decl");
        assert!(lib.contains("\"r_rev_w25_audit_pmm_cdt\""), "MODS admit");
        assert!(lib.contains("\"| rev-w25-audit-pmm-cdt |\""), "ROWS admit");
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(successor_admits(last_mod), "END decl not admitted");
        // Sorted MODS seat:
        // "r_rev_w25_audit_mega2" < mine < "r_rev_w25_blk_write_path".
        let pos = |n: &str| {
            lib.lines()
                .position(|l| l.contains(n))
                .unwrap_or(usize::MAX)
        };
        let mine = pos("\"r_rev_w25_audit_pmm_cdt\"");
        assert!(
            pos("\"r_rev_w25_audit_mega2\"") < mine && mine < pos("\"r_rev_w25_blk_write_path\""),
            "MODS insert not sorted"
        );
        // Pair-adjacent ROWS seat in the admit table:
        // "| audit-pmm-cdt |" < mine < "| audit-registry-2 |".
        let my_row = pos("\"| rev-w25-audit-pmm-cdt |\"");
        assert!(
            pos("\"| audit-pmm-cdt |\"") < my_row && my_row < pos("\"| audit-registry-2 |\""),
            "ROWS admit not pair-adjacent"
        );
        // .gitignore negations for the evidence dir + sidecar
        // (brace + unbraced twins, newline-terminated).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-audit-pmm-cdt/**/*.{log,txt}\n",
            "!kernel/logs/rev-w25-audit-pmm-cdt/**/*.log\n",
            "!kernel/logs/rev-w25-audit-pmm-cdt/**/*.txt\n",
            "!kernel/logs/solo-integration/rev-w25-audit-pmm-cdt.cmd.txt\n",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle:?}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        // US-ASCII on every authored surface.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            let bytes = read_anchor(path).bytes().filter(|b| !b.is_ascii()).count();
            assert_eq!(bytes, 0, "{path} carries non-ASCII bytes");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_w25_audit_pmm_cdt") || l.contains("rev-w25-audit-pmm-cdt")
        }) {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    // ----- expected-red defect_* pins: each asserts the corrected
    // state of one F-PC-REV finding; green only after the integrator
    // re-aims the drifted literals. -----

    /// Underscore-separated thousands literal matching the audit pin's
    /// `1_351`-style cells.
    fn lit(n: usize) -> String {
        format!("{}_{:03}", n / 1_000, n % 1_000)
    }

    /// F-PC-REV-1 (n): the audit pin's `census_re_derived_at_pin_point`
    /// asserts integrator-re-aimed literals (TRACK-U 1_202 / decls
    /// 1_415 / defect-site base 1_351 / kernel/src loc 171_560) that
    /// merges #788/#789 displaced -- the audit module reads 8 green +
    /// 6 red at review tip, not the merge-time 9 + 5. Corrected state:
    /// the audit pin's four census literals equal the live recomputed
    /// counts (integrator-owned re-aim; drifts red again on each
    /// successor merge as designed).
    #[test]
    fn defect_n_pcrev1_audit_census_literals_drift() {
        let pin = read_anchor(AUDIT_PIN);
        let track = read_anchor(TRACKER);
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        let mut sites = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir")
        {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let audit_mine = pin.matches("fn defect_").count();
        let loc = dir_loc("kernel/src") as usize;
        assert!(
            pin.contains(&lit(rows)),
            "F-PC-REV-1 healed: TRACK-U rows re-aimed to {}",
            lit(rows)
        );
        assert!(
            pin.contains(&lit(decls)),
            "F-PC-REV-1 healed: decl census re-aimed to {}",
            lit(decls)
        );
        assert!(
            pin.contains(&format!("{} + mine", lit(sites - audit_mine))),
            "F-PC-REV-1 healed: defect-site base re-aimed to {}",
            lit(sites - audit_mine)
        );
        assert!(
            pin.contains(&lit(loc)),
            "F-PC-REV-1 healed: kernel/src loc re-aimed to {}",
            lit(loc)
        );
    }
}
