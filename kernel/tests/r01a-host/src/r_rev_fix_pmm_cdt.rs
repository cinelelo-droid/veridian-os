//! r_rev_fix_pmm_cdt -- record pins for lane `rev-w25-fix-pmm-cdt`:
//! the hostile independent review of the fix-w25-pmm-cdt merge
//! `886bf0321` onto `wave1/integration` (parents `8c70f7109`
//! integration-side, `240fd3b03` lane tip; fix lane base
//! `9f220a464`; audit base `991a48ce9`), reviewed at merged tip
//! `886bf0321` (= this lane's base; the lane head below freezes
//! after the content commit). Review doc
//! docs/tracku/AUDIT_FIX_PMM_CDT_REV.md; sidecar
//! kernel/logs/solo-integration/rev-fix-pmm-cdt.cmd.txt;
//! evidence kernel/logs/rev-fix-pmm-cdt/.
//!
//! Re-derivations (all green): merge identity (two-parent shape;
//! every tip->merge kernel/src delta is present in the
//! merge-base..first-parent integration set; every tip->merge
//! delta confined to records unions or integration-side absorbed
//! content -- the two corrective legs and the audit pin landed
//! intact with F-VSM-REV-*/F-FER-* attribution); all five healed
//! shapes verified verbatim (F-PC-1 coverage-keyed real walk,
//! F-PC-2 checked_add ends on both oracles plus the map oracle,
//! F-PC-3 confined merge with buddy restore, F-PC-4 dec-before-
//! remove + counted floor + honest install arm, F-PC-5 bounded
//! never-freeable table consulted pre-coalesce); abi-freeze
//! observed green; census cells re-derived live (1,207 rows /
//! 1,420 decls / 1,379 defect sites / 172,035 kernel/src loc --
//! the numbers below carry this pin's own two literal sites).
//!
//! VERDICT: REVISE -- 0c/0M/1m/1n. Findings:
//!   F-PC-REV-1 (m): the F-PC-1 fallback oracle is a point query
//!     on the freed block's BASE page -- `free_list_contains(addr)`
//!     can refuse only what the free list disproves (base inside a
//!     free block). Interior-page frees of live allocations,
//!     wrong-order frees at a live base, and coverage-boundary
//!     straddlers inside one managed segment all fall to the
//!     base-only arm, are accepted, and push overlapping extents
//!     that allocate() reissues -- the F-PC-1 aliasing class
//!     surviving behind the weaker degraded oracle.
//!   F-PC-REV-2 (n): `dma_domain_map` commits the mapping row
//!     (mappings.push) BEFORE the fallible frame retain
//!     (frame_object_mut ok_or ?) -- a frame-miss Err leaves a
//!     phantom row: the domain's IOVA wedges and a later unmap or
//!     teardown decs a never-retained frame, firing a spurious
//!     floor diagnostic. Defensive arm only under CAP_SPACE hold.
//!
//! Lane contract: RECORD-ONLY. One expected-red `defect_*` pin
//! per finding asserts the FIXED state (red until a
//! `corr-w25-fix-pmm-cdt-rev` leg heals it); the rest re-pin the
//! verified evidence. Zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const UCP_RS: &str = "kernel/src/mm/usercopy.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const REVIEW_DOC: &str = "docs/tracku/AUDIT_FIX_PMM_CDT_REV.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_PMM_CDT.md";
    const FIX_MOD: &str = "kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-fix-pmm-cdt.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-fix-pmm-cdt/";

    const MERGE: &str = "886bf0321";
    const LANE_TIP: &str = "240fd3b03";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled
    /// after the content commit (records surfaces land first).
    const BASE: &str = "886bf0321";
    const LANE_HEAD: &str = "c6da90e640a47cc6925af5e64bc1b69f92c37c12";

    /// wc-style line count under the merge26 convention: lossy decode,
    /// '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// The fn body enclosing byte offset `at` (or starting at `at`
    /// when `at` is the `fn ` keyword itself): from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`. The
    /// anchor passed in must already sit at the `fn ` token.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let start = text[..at + 3]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0))
            .unwrap_or(0);
        let end = text[at..]
            .find("\n}\n")
            .map(|i| at + i + 2)
            .unwrap_or(text.len());
        &text[start..end]
    }

    /// Merge identity: `886bf0321` is a two-parent merge whose second
    /// parent is the fix lane tip, and every tip->merge kernel/src
    /// delta is attributable to the integration side
    /// (merge-base..first-parent); the lane's own declared surfaces
    /// are identical tip-vs-merge, and every other delta is a
    /// records union surface.
    #[test]
    fn merge_identity_and_window() {
        let out = Command::new("git")
            .args(["rev-list", "--parents", "-n1", MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git rev-list");
        let parents = String::from_utf8_lossy(&out.stdout);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {MERGE} is not a two-parent merge");
        assert!(
            cols[1].starts_with("8c70f7109"),
            "first parent {} is not the integration tip",
            cols[1]
        );
        assert!(
            cols[2].starts_with(LANE_TIP),
            "second parent {} is not the lane tip {LANE_TIP}",
            cols[2]
        );

        let first_parent = cols[1];
        let mb = Command::new("git")
            .args(["merge-base", LANE_TIP, first_parent])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        assert!(
            mb.starts_with("9f220a464"),
            "merge-base {mb} is not the fix lane base 9f220a464"
        );
        let int_side = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &mb,
                first_parent,
                "--",
                "kernel/src/",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff int-side");
        let int_side: Vec<String> = String::from_utf8_lossy(&int_side.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect();

        for f in [PMM_RS, SPACE_RS, FIX_DOC, FIX_MOD] {
            let out = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff");
            assert!(
                out.status.success(),
                "lane surface {f} drifted tip->merge (no integration-side attribution exists for it)"
            );
        }

        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            assert!(
                int_side.iter().any(|s| s == f),
                "merge grafts production change {f} not present integration-side"
            );
        }
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            let ok = f == ".gitignore"
                || f == TRACKER
                || f == "conformance/abi-freeze-1.0.manifest.txt"
                || f == "docs/ring0/ABI-FREEZE-1.0.md"
                || f == "docs/ring0/R0_14_TCB_STATEMENT.md"
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || int_side.iter().any(|s| s == f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-PC-1: the managed-but-uncovered free path is keyed on
    /// COVERAGE absence (cover_index None arm, and the carved-but-
    /// unmapped cover[ci].2 == 0 arm), not on the global
    /// `detector_disabled` flag; the fallback is a real bounded
    /// free-list walk that refuses a base already inside a free
    /// block with DoubleFree.
    #[test]
    fn healed_pc1_uncovered_fallback_is_a_real_walk() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "if let Some(ci) = self.cover_index(addr.as_u64(), size)",
            "self.cover[ci].2 != 0",
            "return Err(PmmError::DoubleFree);",
        ] {
            assert!(body.contains(needle), "free() missing {needle}");
        }
        // Both degraded arms consult the walk; neither consults
        // `detector_disabled` as the gate (the F-PC-1 defect shape).
        let walk_uses = body
            .matches("self.free_list_contains(addr.as_u64())")
            .count();
        assert_eq!(
            walk_uses, 2,
            "free() must run the free-list walk in BOTH the degraded-cover and cover-None arms"
        );
        let di = body
            .find("if let Some(ci) = self.cover_index")
            .expect("cover arm");
        assert!(
            !body[di..].contains("if self.detector_disabled"),
            "degraded arms still gate on the global flag instead of coverage"
        );
        // The walk is real: hop-bounded, walks next pointers, tests
        // base-page containment against every listed free block.
        let w = pmm.find("fn free_list_contains(").expect("walk");
        let wb = fn_body_at(&pmm, w);
        for needle in [
            "hops > self.free_frames + 1",
            "phys >= head && phys < head + size",
            "phys_to_ptr::<FreeBlock>(head)",
        ] {
            assert!(wb.contains(needle), "free_list_contains missing {needle}");
        }
    }

    /// F-PC-2: both membership oracles refuse wrapped ends; the
    /// detector-map oracle fails closed on wrap too.
    #[test]
    fn healed_pc2_membership_ends_checked() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn range_managed(").expect("range_managed");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "let Some(end) = addr.checked_add(size) else",
            "return false",
            "end <= e",
        ] {
            assert!(body.contains(needle), "range_managed missing {needle}");
        }
        let i = pmm.find("fn cover_index(").expect("cover_index");
        let body = fn_body_at(&pmm, i);
        for needle in ["let Some(end) = addr.checked_add(size) else", "return None"] {
            assert!(body.contains(needle), "cover_index missing {needle}");
        }
        let i = pmm
            .find("fn detector_map_overlaps(")
            .expect("detector_map_overlaps");
        let body = fn_body_at(&pmm, i);
        for needle in ["let Some(end) = addr.checked_add(size) else", "return true"] {
            assert!(
                body.contains(needle),
                "detector_map_overlaps missing {needle}"
            );
        }
    }

    /// F-PC-3: buddy coalescing is confined to one managed segment --
    /// a cross-boundary merge restores the popped buddy and stops.
    #[test]
    fn healed_pc3_merge_confined_with_restore() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "while current_order < MAX_ORDER - 1",
            "if !self.range_managed(merged, Self::block_size(current_order + 1))",
            "self.push_free(current_order, buddy);",
            "break;",
        ] {
            assert!(body.contains(needle), "free() coalesce missing {needle}");
        }
        // The restore is inside the refusal arm, before the break:
        // merged -> check -> push buddy back -> break, so no
        // straddler can be produced even transiently.
        let gate = body
            .find("if !self.range_managed(merged, Self::block_size(current_order + 1))")
            .expect("confine gate");
        let tail = &body[gate..];
        let restore = tail
            .find("self.push_free(current_order, buddy)")
            .expect("restore");
        let brk = tail.find("break;").expect("break");
        assert!(
            restore < brk,
            "F-PC-3: buddy restore must precede the break inside the refusal arm"
        );
    }

    /// F-PC-4: dma_ref_dec runs before record removal on the unmap
    /// door, the floor arm counts + names every over-dec, and the
    /// install arm retains-or-names.
    #[test]
    fn healed_pc4_dec_before_remove_floor_named() {
        let space = read_anchor(SPACE_RS);
        let i = space.find("fn dma_ref_dec(").expect("dma_ref_dec");
        let body = fn_body_at(&space, i);
        for needle in [
            "if frame.dma_ref_count == 0",
            "DMA_REF_FLOOR_HITS",
            "fetch_add",
            "return",
            "frame.dma_ref_count -= 1",
        ] {
            assert!(body.contains(needle), "dma_ref_dec missing {needle}");
        }
        // Floor arm before the decrement.
        let floor = body.find("if frame.dma_ref_count == 0").unwrap();
        let dec = body.find("frame.dma_ref_count -= 1").unwrap();
        assert!(floor < dec, "floor guard must precede the decrement");

        let i = space
            .find("fn dma_domain_unmap(")
            .expect("dma_domain_unmap");
        let body = fn_body_at(&space, i);
        let dec_i = body
            .find("Self::dma_ref_dec(frame, \"dma_domain_unmap\")")
            .expect("dec site");
        let rm_i = body
            .find("domain.mappings.remove(idx)")
            .expect("record removal");
        assert!(
            dec_i < rm_i,
            "F-PC-4: dma_domain_unmap must dec before removing the record"
        );

        // Every dec site routes through the one helper and names its
        // site for the floor diagnostic.
        for site in ["\"dma_domain_unmap\"", "\"dma_release_phys_range\""] {
            assert!(space.contains(site), "space.rs missing dec site {site}");
        }
        // The install arm retains via saturating_add or names the
        // skip -- never a silent commit without retention.
        assert!(
            space.contains("saturating_add(1)"),
            "space.rs missing saturating inc arm"
        );
        assert!(
            space.contains("retention skipped"),
            "space.rs missing named retention-skip arm"
        );
        // drop_shared_dma_record decs through the helper before remove.
        let i = space
            .find("fn drop_shared_dma_record(")
            .expect("drop_shared_dma_record");
        let body = fn_body_at(&space, i);
        let dec_i = body.find("Self::dma_ref_dec").expect("dec");
        let rm_i = body.find("domain.mappings.remove(idx)").expect("remove");
        assert!(
            dec_i < rm_i,
            "F-PC-4: drop_shared_dma_record must dec before removing"
        );
    }

    /// F-PC-5: carve() registers detector-map extents under a
    /// capacity bound, free() refuses any extent overlapping a
    /// registered map, and the overflow arm keeps maps protected.
    #[test]
    fn healed_pc5_detector_maps_never_freeable() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm
            .find("fn finalize_detector(")
            .expect("finalize_detector");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "if self.detector_maps_count < MAX_MANAGED_RANGES",
            "self.detector_maps[self.detector_maps_count] = (map, map + Self::block_size(ord))",
            "self.detector_maps_count += 1",
        ] {
            assert!(body.contains(needle), "finalize_detector missing {needle}");
        }
        let i = pmm
            .find("fn detector_map_overlaps(")
            .expect("detector_map_overlaps");
        let body = fn_body_at(&pmm, i);
        for needle in [
            "self.detector_maps[..self.detector_maps_count.min(MAX_MANAGED_RANGES)]",
            "addr < e && end > s",
        ] {
            assert!(
                body.contains(needle),
                "detector_map_overlaps missing {needle}"
            );
        }
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        let gate = body
            .find("if self.detector_map_overlaps(addr.as_u64(), size)")
            .expect("map gate");
        assert!(
            body[gate..].contains("return Err(PmmError::NotOwned);"),
            "free() must refuse a free overlapping a detector map"
        );
        // The gate runs before the coalesce loop.
        let coalesce = body
            .find("while current_order < MAX_ORDER - 1")
            .expect("coalesce");
        assert!(
            gate < coalesce,
            "F-PC-5: detector-map gate must precede coalescing"
        );
        // unmanage_range's full-table arm keeps maps protected.
        let i = pmm.find("fn unmanage_range(").expect("unmanage_range");
        let body = fn_body_at(&pmm, i);
        assert!(
            body.contains("detector-map pages stay protected"),
            "unmanage_range overflow arm must keep map pages protected"
        );
    }

    /// The integration-side legs absorbed by the merge carry their
    /// attribution: the two corr lanes' heals on usercopy/vmm.
    #[test]
    fn integrator_heals_honest() {
        let ucp = read_anchor(UCP_RS);
        let vmm = read_anchor(VMM_RS);
        for (text, needle) in [
            (&ucp, "F-VSM-REV-1 (corr-w25-fix-vspace-memory-rev)"),
            (&ucp, "F-FER-1"),
            (&vmm, "F-VSM-REV-3"),
        ] {
            assert!(text.contains(needle), "attribution missing: {needle}");
        }
    }

    /// The abi-freeze gate as observed at the reviewed tip: either
    /// green (amendment-backed/no surface drift) or the
    /// stale-manifest class with every printed diff line confined
    /// to record shapes.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            assert!(
                txt.contains("amendment-backed") || txt.contains("no surface drift"),
                "abi-freeze output shape: {txt}"
            );
            return;
        }
        assert!(
            txt.contains("FAIL: committed manifest is stale"),
            "abi-freeze failed for a non-staleness reason:\n{txt}"
        );
        for l in txt.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = l[1..].trim();
                assert!(
                    body.is_empty()
                        || body.matches('|').count() >= 3
                        || body.starts_with('[')
                        || body.starts_with("sha256:"),
                    "abi-freeze red diff carries a non-record line: {l}"
                );
            }
        }
    }

    /// Census cells are LIVE tip values, measured at this lane's
    /// head: TRACK-U `| ` rows, lib.rs `pub mod ` decls, `fn defect_`
    /// text sites under kernel/tests/r01a-host/src (this pin's own
    /// two defect pins included), and dir_loc(kernel/src) over .rs
    /// files (unchanged -- record-only lane).
    #[test]
    fn census_cells_live_at_merge() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */ /* Provenance restored by corr-w25-pmm-freedoc: 1_215 -> 1_223 (merge-corr-w25-lsr-doccell), dropped by the audit merge */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census drifted -- Re-aim (corr-w25-fix-pmm-cdt-rev): +1 corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */ /* Provenance restored by corr-w25-pmm-freedoc: 1_428 -> 1_437 (merge-corr-w25-lsr-doccell), dropped by the audit merge */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "lib.rs decl census drifted -- Re-aim (corr-w25-fix-pmm-cdt-rev): +1 corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 5,
            "2 defect pins + 3 self-referential needles/comments in this file"
        );
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_409 -> 1_437 (in-window pin landings)
        assert_eq!(sites, 1_492 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_487 -> 1_492 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_482 -> 1_487 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_474 -> 1_482 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_468 -> 1_474 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_463 -> 1_468 */ /* Re-aim (merge-corr-w25-space-doors): base 1_461 -> 1_463 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_457 -> 1_461 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_453 -> 1_457 */ /* Re-aim (merge-audit-vm-runloop): base 1_445 -> 1_453 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_437 -> 1_445 */
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc,
            174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, /* Re-aim (merge-corr-w25-lsr-doccell): 173_341 -> 173_804 *//* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
            "kernel/src loc census drifted -- Re-aim (corr-w25-fix-pmm-cdt-rev): +243 heal text"
        );
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// findings ledger + pin + tracker + lib.rs + .gitignore +
    /// evidence + sidecar).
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
        for line in names.lines() {
            assert!(
                line == REVIEW_DOC
                    || line == FINDINGS
                    || line == TRACKER
                    || line == SELF_RS
                    || line == LIB_RS
                    || line == GITIGNORE
                    || line.starts_with(EVID_DIR)
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: sorted MODS + pair-adjacent ROWS + END decl with
    /// the successor_admits hatch + TRACK-U END row + .gitignore
    /// negations + evidence/sidecar/doc surfaces exist.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_fix_pmm_cdt;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-fix-pmm-cdt |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| rev-fix-pmm-cdt |\""),
            idx("\"| w25-pmm-cdt |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_fix_pmm_cdt;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_fix_pmm_cdt;" || crate::successor_admits(last_decl),
            "rev decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| rev-fix-pmm-cdt |"),
            "TRACK-U rev row missing"
        );
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-fix-pmm-cdt |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-fix-pmm-cdt/**/*.{log,txt}",
            "!kernel/logs/rev-fix-pmm-cdt/**/*.log",
            "!kernel/logs/rev-fix-pmm-cdt/**/*.txt",
            "!kernel/logs/solo-integration/rev-fix-pmm-cdt.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(FINDINGS);
        for needle in ["F-PC-REV-1", "F-PC-REV-2", "rev-fix-pmm-cdt"] {
            assert!(
                findings.contains(needle),
                "findings ledger missing {needle}"
            );
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVID_DIR).is_dir(),
            "evidence dir missing: {EVID_DIR}"
        );
    }

    /// F-PC-REV-1 (m): both uncovered arms run the point query
    /// `free_list_contains(addr)` -- only the freed block's BASE
    /// page is tested against the free lists, so an interior-page
    /// free of a live allocation, a wrong-order free at a live
    /// base, or a coverage-boundary straddler (cover_index -> None)
    /// is accepted and pushed: allocate() then reissues an
    /// overlapping extent -- the F-PC-1 aliasing class surviving
    /// behind the weaker degraded oracle.
    /// FIXED: the arms refuse unless an extent-wide oracle
    /// `free_list_contains_extent(addr, size)` (or equivalent
    /// per-page walk) proves every freed page free at the extent's
    /// own order.
    #[test]
    fn defect_m_pc_rev1_uncovered_walk_is_base_only() {
        let pmm = read_anchor(PMM_RS);
        let i = pmm.find("fn free(").expect("free");
        let body = fn_body_at(&pmm, i);
        assert!(
            body.contains("self.free_list_contains_extent(addr.as_u64(), size)"),
            "F-PC-REV-1 unhealed: uncovered/degraded free() arms still \
             key on the freed block's base page -- interior-page, \
             wrong-order, and coverage-straddler frees are accepted \
             and push overlapping extents that allocate() reissues"
        );
    }

    /// F-PC-REV-2 (n): `dma_domain_map` commits the mapping row
    /// before the fallible retain -- a frame-miss leaves a phantom
    /// row (wedged IOVA + spurious floor hit on teardown).
    /// FIXED: resolve + retain the frame before `mappings.push`
    /// (or roll the row back on the Err arm).
    #[test]
    fn defect_n_pc_rev2_map_row_before_retain() {
        let space = read_anchor(SPACE_RS);
        let i = space.find("fn dma_domain_map(").expect("dma_domain_map");
        let body = fn_body_at(&space, i);
        let push = body.find(".push(mapping)").expect("push");
        let retain = body.find("frame_object_mut(").expect("retain");
        assert!(
            retain < push,
            "F-PC-REV-2 unhealed: dma_domain_map still pushes the \
             mapping row before the fallible frame retain -- a \
             frame-miss Err strands a committed row with no \
             retention (wedged IOVA + spurious floor diagnostic)"
        );
    }

    /// Every authored surface is US-ASCII.
    #[test]
    fn added_files_ascii() {
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let body =
                fs::read(repo_root().join(path)).unwrap_or_else(|_| panic!("missing {path}"));
            assert!(
                body.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
    }
}
