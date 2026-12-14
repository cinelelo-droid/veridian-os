//! r_audit_pmm_cdt -- lane w25-audit-pmm-cdt
//! (lane/w25-audit-pmm-cdt): the record-only deep static audit of
//! physical-frame accounting + untyped retype + CDT/revocation,
//! pinned at the branch's own base
//! `991a48ce96780c3d9373b77f09bb03fe4ffc5b13` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA
//! is the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/mm/{pmm,frame}.rs`,
//!     `kernel/src/cap/{untyped,cdt,cnode,capability,space}.rs`
//!     end to end on the accounting/derive/revoke spine -- buddy
//!     allocator + allocated-frame detector, frame lifecycle
//!     single-ownership, untyped watermark carving, CDT
//!     derive/revoke/generation machinery, dma_ref_count pairing,
//!     destruction ordering, allocation-failure atomicity -- plus
//!     `kernel/src/platform/ownership.rs` (claim/binding leaf) and
//!     the syscall door arms. 9 files, 31,532 lines.
//!   * Verdicts: 0c/1M/2m/2n -- F-PC-1 (M) frees into managed-but-
//!     uncovered segments bypass every check on a partial carve
//!     (double-free accepted -> PMM double-issue); F-PC-2..3 (m)
//!     membership oracle wraps `addr + size`, buddy coalescing
//!     merges across segment boundaries into unfreeable
//!     straddlers; F-PC-4..5 (n) dma_ref_count decs saturate at 0
//!     and guards skip updates unlogged, unmanage_range overflow
//!     keeps detector-map pages inside the free oracle.
//!   * Findings F-PC-1..5 in `docs/tracku/AUDIT_PMM_CDT.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-pmm-cdt`;
//!     `| audit-pmm-cdt |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt`
//!     rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_PMM_CDT.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const CAP: &str = "kernel/src/cap/capability.rs";
    const OWNERSHIP: &str = "kernel/src/platform/ownership.rs";
    const BASE: &str = "991a48ce96780c3d9373b77f09bb03fe4ffc5b13";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "684fc9cd05bda58bd967b3ca2495ab2282975da7";

    /// The census set (9 files) -- the recount runs over exactly
    /// this list, so the doc's totals are re-derivable and the
    /// coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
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

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-pmm-cdt",
            "991a48ce9",
            "0c / 1M / 2m / 2n",
            "F-PC-1",
            "F-PC-5",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "31,532",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_PMM_CDT.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all five rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-pmm-cdt"),
            "AUDIT_FINDINGS missing ### w25-audit-pmm-cdt"
        );
        let sec = f.find("### w25-audit-pmm-cdt").expect("section");
        let tail = &f[sec..];
        for n in 1..=5 {
            let row = format!("| F-PC-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            // integrator heal: rows flipped OPEN -> MERGED (PR #791)
            // when the fix landed; either honest state is admitted.
            assert!(
                line.ends_with("| OPEN |") || line.contains("| MERGED "),
                "F-PC-{n} row neither OPEN nor MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 9-file census matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 9, "scope file count drifted");
        // integrator heal: 31_692 = 31_532 + fix-w25-pmm-cdt (PR #791)
        // heals inside this scope spine (pmm.rs + space.rs).
        assert_eq!(total, 33_685 /* Re-aim (orch4-smprace): 33_662 -> 33_685 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-nest): 33_650 -> 33_662 (nested Untyped refusal: +12 space.rs) */ /* Re-aim (orch4-pmut): 33_623 -> 33_650 (sub-Untyped retype arm: +27 space.rs) */ /* Re-aim (orch4-rewind): 33_561 -> 33_623 (Untyped rewind passo 1: +52 space.rs, +10 untyped.rs) */ /* Re-aim (orch4-l14): 33_536 -> 33_561 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 33_433 -> 33_536 */ /* Re-aim (lane8): 31_692 -> 33_433 */, "scope line census drifted");
    }

    /// F-PC-1 (M): frees into a managed-but-uncovered segment
    /// bypass every check when the detector is partially carved --
    /// the degraded free-list walk is gated on the GLOBAL
    /// `detector_disabled` flag, so `cover_index -> None` skips all
    /// oracles and a double-free is accepted. Healed shape: the
    /// uncovered arm runs the degraded check (or parks) without
    /// consulting only the global flag -- the
    /// `detector_disabled && free_list_contains` pair is gone from
    /// the free() gate chain.
    #[test]
    fn defect_pc1_uncovered_segment_free_bypassed() {
        let p = read_anchor(PMM);
        let f = p.find("pub fn free(").expect("free drifted");
        let w = &p[f..p.len().min(f + 3_000)];
        assert!(
            !w.contains("self.detector_disabled && self.free_list_contains"),
            "F-PC-1 healed: uncovered managed segments run the degraded check"
        );
    }

    /// F-PC-2 (m): `range_managed`/`cover_index` use unchecked
    /// `addr + size` -- a wrapped end admits a top-of-space free
    /// into the membership oracle -> OOB nibble read, conditional
    /// wild nibble write, wild free-list entry. Healed shape: the
    /// end is `checked_add` -- `addr + size <= e` is gone from the
    /// two oracle predicates.
    #[test]
    fn defect_pc2_membership_oracle_wraps() {
        let p = read_anchor(PMM);
        let f = p.find("fn range_managed").expect("range_managed drifted");
        let e = p.find("fn nibble_at").expect("nibble_at drifted");
        assert!(f < e, "oracle window drifted");
        let w = &p[f..e];
        assert!(
            !w.contains("addr + size <= e"),
            "F-PC-2 healed: the membership end is checked_add"
        );
    }

    /// F-PC-3 (m): buddy coalescing merges across managed-segment
    /// boundaries -- the merge loop consults only the free lists,
    /// manufacturing straddler blocks the detector can neither mark
    /// nor bound. Healed shape: a segment-containment gate
    /// (`range_managed`/`cover_index`/same-segment equality) lands
    /// inside the coalesce loop.
    #[test]
    fn defect_pc3_cross_segment_coalesce() {
        let p = read_anchor(PMM);
        let f = p
            .find("while current_order < MAX_ORDER - 1")
            .expect("coalesce loop drifted");
        let w = &p[f..p.len().min(f + 900)];
        assert!(
            w.contains("range_managed") || w.contains("cover_index"),
            "F-PC-3 healed: coalescing is segment-confined"
        );
    }

    /// F-PC-4 (n): `dma_ref_count` updates mask real imbalance --
    /// every dec is a bare `saturating_sub(1)` (over-dec clamps at
    /// 0 silently), and guarded sites skip the update unlogged.
    /// Healed shape: no bare `saturating_sub(1)` dec remains on
    /// dma_ref_count (a floor diagnostic or checked dec lands).
    #[test]
    fn defect_pc4_dma_ref_masked_imbalance() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);"),
            "F-PC-4 healed: decrements carry a floor diagnostic"
        );
    }

    /// F-PC-5 (n): `unmanage_range` overflow keeps the carved
    /// detector-map pages managed -- a stray free of map memory is
    /// accepted and self-corrupts the detector. Healed shape: the
    /// overflow arm refuses/parks the map pages (the
    /// "bitmap pages stay managed" acceptance is gone).
    #[test]
    fn defect_pc5_unmanage_overflow_keeps_map_managed() {
        let p = read_anchor(PMM);
        let f = p.find("fn unmanage_range").expect("unmanage_range drifted");
        let w = &p[f..p.len().min(f + 1_600)];
        assert!(
            !w.contains("bitmap pages stay managed"),
            "F-PC-5 healed: detector-map pages can never be freed"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let p = read_anchor(PMM);
        // integrator heal: the five defective literals are healed
        // away by PR #791 (fix-w25-pmm-cdt) -- absent, not verbatim.
        assert!(!p.contains(
            "self.detector_disabled && self.free_list_contains(addr.as_u64())"
        ));
        assert!(!p.contains(".any(|&(s, e)| addr >= s && addr + size <= e)"));
        assert!(!p.contains(".position(|&(s, e, _)| addr >= s && addr + size <= e)"));
        assert!(p.contains("if self.remove_free(current_order, buddy) {"));
        assert!(!p.contains("current_addr = current_addr.min(buddy);"));
        assert!(p.contains("let merged = current_addr.min(buddy);"));
        assert!(p.contains("// No room to split: keep the segment whole."));
        assert!(p.contains(
            "pub fn free(&mut self, addr: PhysAddr, order: usize) -> Result<(), PmmError> {"
        ));
        assert!(p.contains("fn finalize_detector(&mut self) {"));
        assert!(p.contains("fn unmanage_range(&mut self, base: u64, size: u64) {"));
        let s = read_anchor(SPACE);
        // integrator heal: bare saturating decs are gone -- decs
        // route through `dma_ref_dec` with a floor diagnostic (PR
        // #791, F-PC-4); the saturating add arms are unchanged.
        assert!(!s.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);"));
        assert!(s.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);"));
        assert!(s.contains("fn retype_into_slot("));
        assert!(s.contains("fn revoke_cap_in_slot("));
        let u = read_anchor(UNTYPED);
        assert!(u.contains("pub fn retype("));
        let c = read_anchor(CDT);
        assert!(c.contains("MAX_CDT_NODES"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let u = read_anchor(UNTYPED);
        assert!(
            u.contains("checked_mul"),
            "untyped total-size is checked_mul"
        );
        assert!(
            u.contains("checked_add(total_size)"),
            "untyped end is checked_add"
        );
        assert!(u.contains("checked_shl"), "untyped size() is checked_shl");
        let s = read_anchor(SPACE);
        assert!(
            s.contains("cspace still owns a TCB object (A3 ordering)"),
            "destroy TCB ordering refusal present"
        );
        assert!(s.contains("fn abort_retype"), "retype abort unwind present");
        assert!(
            s.contains("untyped registry-object quota exhausted"),
            "F-UR-2 registry quota present"
        );
        assert!(
            s.contains("IoMem retype window covers too many declared devices"),
            "covered-device overflow refusal present"
        );
        assert!(
            s.contains("let Some(window_end) = phys_addr.checked_add(size) else {"),
            "F-CLASS-2-3 checked window end present"
        );
        let c = read_anchor(CDT);
        assert!(
            c.contains("fn is_valid_at"),
            "gen-exact edge validity present"
        );
        let cap = read_anchor(CAP);
        assert!(
            cap.contains("object_gen: self.object_gen"),
            "mint preserves object_gen"
        );
        let cn = read_anchor(CNODE);
        assert!(cn.contains("fn remove(&mut self, index: usize) -> Option<Capability> {"));
        let p = read_anchor(PMM);
        assert!(
            p.contains("ORDER_UNKNOWN_NIBBLE"),
            "unknown-order posture present"
        );
        assert!(
            p.contains("PmmError::DetectorOffline"),
            "pre-finalize refusal present"
        );
        let o = read_anchor(OWNERSHIP);
        assert!(o.contains("CLAIM_TABLES"), "claim leaf lock present");
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_208 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_421 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 8, "5 defect pins + 3 self-referential needles");
        assert_eq!(sites, 1_465 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_460 -> 1_465 */ /* Re-aim (merge-corr-w25-space-doors): base 1_458 -> 1_460 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_454 -> 1_458 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_450 -> 1_454 */ /* Re-aim (merge-audit-vm-runloop): base 1_376 -> 1_450 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 172_843, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-pmm-cdt/")
                    || line == "kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-pmm-cdt |"),
            "TRACK-U missing | audit-pmm-cdt | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_pmm_cdt\""),
            "lib.rs MODS missing r_audit_pmm_cdt"
        );
        assert!(
            lib.contains("| audit-pmm-cdt |"),
            "lib.rs ROWS missing | audit-pmm-cdt |"
        );
        assert!(
            lib.contains("pub mod r_audit_pmm_cdt;"),
            "lib.rs missing END decl pub mod r_audit_pmm_cdt;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-pmm-cdt |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_pmm_cdt;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-pmm-cdt/**/*.log",
            "!kernel/logs/audit-pmm-cdt/**/*.txt",
            "!kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-pmm-cdt");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-pmm-cdt/sites.txt",
            "kernel/logs/audit-pmm-cdt/census.txt",
            "kernel/logs/audit-pmm-cdt/suite.log",
            "kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
