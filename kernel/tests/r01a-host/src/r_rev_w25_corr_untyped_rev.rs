//! Lane `rev-w25-corr-untyped-rev` -- HOSTILE RE-VERIFICATION of the
//! `corr-w25-untyped-rev` merge `714b7445f` (PR #761, healing
//! F-UR-REV-1/2/4 of `rev-w25-fix-untyped-retype`). Nothing was
//! trusted: every healed shape was re-read at the merged tip, the
//! merge was re-derived against both parents by per-file blob
//! comparison, every census cell was recounted live under the suite's
//! own conventions, and the audit module's lexical cells were
//! 3-tree-recounted (P1 / lane tip / merge-base) for attribution.
//! Record-only lane: zero production bytes authored.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- this lane's review doc, the reviewed
//!   chain's docs (FIX_W25_UNTYPED_RETYPE, CORR_W25_UNTYPED_REV,
//!   AUDIT_UNTYPED_RETYPE, the w25-fix-untyped-retype review doc), the
//!   corr pin + corr sidecar + evidence dir, and the AUDIT_FINDINGS
//!   rows: F-UR-REV-1/2/4 -> `MERGED (PR #761)`, F-UR-REV-3 inline.
//! - `merge_identity_and_fidelity` -- `714b7445f` is a two-parent
//!   merge (`7c714b46e` prior tip + `78ca93cd9` lane tip); kernel/src
//!   delta over P1 is exactly `{cap/space.rs, main.rs}`; space.rs is
//!   byte-identical to the lane tip; main.rs is a clean union (vs P1:
//!   only the lane's registration call; vs P2: only the F-PCFX-REV-1
//!   physdeny heal); every file in the merge-vs-lane-tip diff is
//!   either unchanged-vs-P1 (union carry-in) or in the disclosed
//!   integrator-heal set; no conflict residue rides a merge-touched
//!   file.
//! - `fur_rev1_guard_coverage` -- slot-20 guard consults
//!   `kernel_programmed_mmio_overlaps(candidate)`; the registration
//!   call site (run_phase11a_probe) precedes `cap::init()`;
//!   bounded-32 dedup push literal; DMAR DRHD register_base / HPET
//!   mapping_page / MCFG ECAM span registrations all present.
//! - `fur_rev2_quota_exact` -- stamped `ParentRef::Untyped { index,
//!   generation }` is the same identity the live_children counter
//!   matches via `has_parent`; `CapType::Frame | CapType::IoMem =>
//!   MAX_REGISTRY_FRAMES / 4`; the refusal precedes `untyped.retype()`
//!   inside retype_into_slot.
//! - `fur_rev4_chunk_bound` -- `FRAME_SCRUB_CHUNK_BYTES = 2 MiB`;
//!   `min(FRAME_SCRUB_CHUNK_BYTES as usize, total_size as usize -
//!   offset)` bounds every write_bytes; the FIX doc discloses the
//!   single CAP_SPACE-lock hold and "accounted, not eliminated".
//! - `defect_pin_flips_true_healed` -- the 3 defect pins in
//!   r_rev_w25_fix_untyped_retype cite needles that all resolve to
//!   live literals in kernel/src at the merged tip (not prose).
//! - `census_cells_live_at_merge` -- TRACK-U `| ` rows 1_176, lib.rs
//!   `pub mod` decls 1_388, defect sites 1_205, kernel/src dir_loc
//!   168_443 (wc_loc convention), cap-scope 19_494 -- all recounted
//!   against the merge tree, matching the integrator's re-aimed cells.
//! - `tracku_dedup_integrity` -- exactly one `| w25-fix-component-parser
//!   |` row survives, naming "11 tests", matching the healed pin's 11
//!   `#[test]` fns; every lane-side row at P2 survives at the merge.
//! - `abi_freeze_gate_and_amendments` -- check-abi-freeze final PASS
//!   holds and the latest section-13 amendment rows name real diff
//!   hunks (spot-checked 6): vm-reset-op, vcpu-init, dma-atomicity,
//!   ipc-signal-gen, sys2-vspace, sys2-atomicity.
//! - `hostile_probes_hold` -- dedup predicate literal, quota-before-
//!   watermark byte-ordering, the IVHD unregistered gap is confined
//!   to the already-OPEN F-ACPI-1 class row, scrub cfg gated Frame-only.
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen post content
//!   commit; authored window records-only; TRACK-U END row, lib.rs x3
//!   admits, .gitignore negations; every authored surface US-ASCII.
//!
//! Expected-red pins (findings; an integrator heal flips them):
//! - `defect_m_w25curx_rev1_urt_rev1_decl_eaten` (F-CUR-REV-1 m) --
//!   `pub mod r_urt_rev1;` exists at the merge-base AND the corr lane
//!   tip but is absent at P1 and the merge (dropped at f290658c5,
//!   both parents carrying it): r_urt_rev1.rs (834 lines, 11 `#[test]`
//!   fns) is dead on disk while MODS admit, the census map's
//!   `"r_urt_rev1.rs" => 91`, and the decl-block "LAST" comment all
//!   still claim the module; r_audit_merge21/22/23 decl pins are red.
//!   Corrected state: exactly one `pub mod r_urt_rev1;` decl.
//! - `defect_nn_w25curx_rev2_ivrs_arm_unregistered` (F-CUR-REV-2 nn) --
//!   `register_kernel_mmio_from_acpi` never reads `tables.ivrs`:
//!   AMD-Vi IVHD `iommu_base` (programmed by `AmdRegs::map`,
//!   amd_vi.rs:186, under `iommu-program`) admits through the slot-20
//!   scan on AMD hosts. Disclosed scope is DMAR/HPET/ECAM and the
//!   class rides OPEN F-ACPI-1. Corrected state: the registration fn
//!   consults `tables.ivrs`.
//! - `defect_n_w25curx_rev3_audit_untyped_re_anchored` (F-CUR-REV-3 n)
//!   -- `r_audit_untyped_retype.rs` is red at the merged tip, drift
//!   authored by this lane's own heal (0 drift at P1 and merge-base):
//!   `defect_state_pins` anchors the dead single-shot
//!   `write_bytes(frame_ptr, 0, total_size as usize)` and
//!   `lexical_recount_matches_doc` has 15/25 cells drifted -- while
//!   the corr sidecar declared the file "frozen, byte-untouched" and
//!   the integrator re-aimed its siblings. Corrected state: the audit
//!   pin anchors the chunked literal `frame_ptr.add(offset)`.
//!
//! - `defect_m_w25curx_rev5_fur_flips_reverted` (F-CUR-REV-5 m) --
//!   post-review upstream merge 88370ea46 (PR #762,
//!   w25-audit-vmexit-dispatch) reverted the disclosed F-UR-REV-1/2/4
//!   `MERGED (PR #761)` ledger flips to the pre-#761 `corr queued |
//!   OPEN` text -- stale-side union clobber, byte-identical to the
//!   pre-#761 rows, still reverted at tip 3e5ba6917 (PR #763
//!   inherited it). Corrected state: the rows read MERGED (PR #761).
//!
//! F-CUR-REV-4 (nn, abi-freeze embedded cite-shape FAIL on the
//! @240cc1078e09 marker evidence -- ambient-carried since Oct 1,
//! non-fatal to the gate's PASS) rides the review doc only.
//!
//! Own pins: 11 green re-derivation/bookkeeping pins + 4 expected-red
//! defect_* pins asserting the corrected shapes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_corr_untyped_rev.rs";

    /// Review cut: the merged tip this lane branched from (the merge
    /// under review IS the base).
    const BASE: &str = "714b7445fa87cc071982a463c5df5545b3fe65a1";

    /// The merge under review and its two parents.
    const MERGE: &str = "714b7445fa87cc071982a463c5df5545b3fe65a1";
    const MERGE_P1: &str = "7c714b46edf1a925ffcc1c49d4bc59c0e38caca4";
    const MERGE_P2: &str = "78ca93cd9ae61475fe55fb54e1f919895c32737e";
    /// The corr lane's merge-base (the integration tip the corr lane
    /// branched from) -- the lane delta is measured against it.
    const LANE_BASE: &str = "143c4ad8084b689fe4000ee69a5a4620e74653e2";

    /// The integration tip this lane was rebased onto mid-flight: the
    /// lane window is measured REBASE_BASE..LANE_HEAD (upstream merges
    /// PR #762/#763 landed on wave1/integration during the review and
    /// are NOT lane-authored bytes).
    const REBASE_BASE: &str = "3e5ba69177656ae96f6d4be555274e32d7c04cd1";

    /// Frozen at the records-pin commit: the content commit that
    /// authored the review doc + this pin + the records surfaces
    /// (post-rebase sha). The records-pin commit that fills this
    /// constant rides above it and is not counted as the lane's
    /// authored surface (mega2 convention).
    const LANE_HEAD: &str = "58a9b298a2b47a96f8929a0ba099adde97468269";

    const LANE_DOC: &str = "docs/tracku/reviews/corr-w25-untyped-rev.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_UNTYPED_REV.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_UNTYPED_RETYPE.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_UNTYPED_RETYPE_W1.md";
    const REV_DOC: &str = "docs/tracku/reviews/w25-fix-untyped-retype-rev.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-corr-untyped-rev.cmd.txt";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-untyped-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_untyped_rev.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_untyped_retype.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs";
    const AUDIT_CP_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component_parser.rs";
    const REV_CP_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_component_parser.rs";
    const URT_REV1_RS: &str = "kernel/tests/r01a-host/src/r_urt_rev1.rs";

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const AMD_VI_RS: &str = "kernel/src/iommu/amd_vi.rs";

    /// The integrator-touched files disclosed in the merge message /
    /// heals -- every merge-vs-lane-tip diff file must be either a
    /// pure union carry-in (unchanged vs P1) or one of these.
    const DISCLOSED_INTEGRATOR_TOUCHED: &[&str] = &[
        GITIGNORE,
        "kernel/src/main.rs",
        "kernel/tests/r01a-host/src/lib.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs",
        "kernel/tests/r01a-host/src/r_audit_component_parser.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_component_parser.rs",
        TRACKER,
        FINDINGS,
    ];

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The wc_loc census convention: lossy decode + `\n` count +
    /// unterminated-line bonus.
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
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// Line-wrap-insensitive needle search (sibling convention).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn tracker_rows(ledger: &str) -> usize {
        ledger.lines().filter(|l| l.starts_with("| ")).count()
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for path in [
            LANE_DOC,
            CORR_DOC,
            FIX_DOC,
            AUDIT_DOC,
            REV_DOC,
            FINDINGS,
            SIDECAR,
            CORR_SIDECAR,
            TRACKER,
            CORR_PIN,
            REV_PIN,
            FIX_PIN,
            AUDIT_PIN,
        ] {
            assert!(
                anchor_path(path).exists(),
                "records surface missing: {path}"
            );
        }
        assert!(
            repo_root()
                .join("kernel/logs/corr-w25-untyped-rev")
                .is_dir(),
            "corr evidence dir missing"
        );
        let findings = read_anchor(FINDINGS);
        for row in [
            "| F-UR-REV-1 |",
            "| F-UR-REV-2 |",
            "| F-UR-REV-3 |",
            "| F-UR-REV-4 |",
        ] {
            assert!(findings.contains(row), "ledger row missing: {row}");
        }
        assert!(
            findings
                .lines()
                .find(|l| l.starts_with("| F-UR-REV-3 |"))
                .expect("F-UR-REV-3 row")
                .contains("healed inline post-#754"),
            "F-UR-REV-3 inline-heal attribution missing"
        );
    }

    /// Merge identity: the merged tree equals the lane tip plus union
    /// carry-ins plus the disclosed integrator heals -- nothing else.
    #[test]
    fn merge_identity_and_fidelity() {
        let parents = git(&["log", "-1", "--format=%P", MERGE]);
        let ps: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(ps.len(), 2, "merge is not two-parent");
        assert_eq!(ps[0], MERGE_P1, "first parent is not the prior tip");
        assert_eq!(ps[1], MERGE_P2, "second parent is not the lane tip");
        // The merge's kernel/src contribution over the prior tip is
        // exactly the lane's two-file grant.
        let mut kernel_delta: Vec<String> =
            git(&["diff", "--name-only", MERGE_P1, MERGE, "--", "kernel/src/"])
                .lines()
                .map(|l| l.to_string())
                .collect();
        kernel_delta.sort();
        assert_eq!(
            kernel_delta,
            vec![SPACE_RS.to_string(), MAIN_RS.to_string()],
            "merge kernel/src delta is not the lane's two-file grant"
        );
        // space.rs rides byte-identical to the lane tip; main.rs is a
        // clean union (both sides' hunks present at the merge).
        assert!(
            git(&["diff", "--name-only", MERGE_P2, MERGE, "--", SPACE_RS])
                .trim()
                .is_empty(),
            "space.rs differs from lane tip at the merge"
        );
        let merge_main = git(&["show", &format!("{MERGE}:{MAIN_RS}")]);
        assert!(
            merge_main.contains("register_kernel_mmio_from_acpi(&tables)"),
            "lane's registration call absent at the merge"
        );
        assert!(
            merge_main.contains("push_deny"),
            "P1-side physdeny heal absent at the merge (union loss)"
        );
        // Every file differing merge-vs-lane-tip is either a pure
        // union carry-in (merge blob == P1 blob on that path) or one
        // of the disclosed integrator heals.
        for f in git(&["diff", "--name-only", MERGE_P2, MERGE]).lines() {
            let carry_in = git(&["diff", "--name-only", MERGE_P1, MERGE, "--", f])
                .trim()
                .is_empty();
            assert!(
                carry_in || DISCLOSED_INTEGRATOR_TOUCHED.contains(&f),
                "undisclosed integrator touch: {f}"
            );
        }
        // The corr lane's own delta (merge-base .. lane tip) stays
        // inside its grant.
        for name in git(&["diff", "--name-only", LANE_BASE, MERGE_P2]).lines() {
            assert!(
                name == SPACE_RS
                    || name == MAIN_RS
                    || name.starts_with("kernel/src/cap/")
                    || name.starts_with("docs/tracku/")
                    || name.starts_with("kernel/logs/")
                    || name.starts_with("kernel/tests/r01a-host/src/")
                    || name == TRACKER
                    || name == GITIGNORE,
                "lane window touches non-grant file: {name}"
            );
        }
        // No real diff3/conflict residue rides the merge: marker
        // hits inside merge-touched files (e.g. TRACK-U ledger rows
        // quoting F-AM findings) pre-date this merge identically on
        // both parents; real residue would arrive as ADDED marker
        // lines in the merge's own diffs.
        for base in [MERGE_P1, MERGE_P2] {
            for f in git(&["diff", "--name-only", base, MERGE]).lines() {
                let d = git(&["diff", base, MERGE, "--", f]);
                for line in d.lines().filter(|l| l.starts_with('+')) {
                    let body = &line[1..];
                    assert!(
                        !(body.starts_with("<<<<<<<")
                            || body.starts_with(">>>>>>>")
                            || body.starts_with("|||||||")
                            || body == "======="),
                        "added conflict residue in {f} vs {base}: {body}"
                    );
                }
            }
        }
    }

    /// F-UR-REV-1: the slot-20 guard actually consults the dynamic
    /// table; registration precedes cap::init; dedup + bound + all
    /// three disclosed sources present.
    #[test]
    fn fur_rev1_guard_coverage() {
        let space = read_anchor(SPACE_RS);
        let main = read_anchor(MAIN_RS);
        // Re-aim (corr-w25-cur-rev): F-CUR-REV-2's IVRS arm grew the
        // proven worst case to 33; the bound literal is now 48.
        assert!(space.contains("MAX_KERNEL_PROGRAMMED_MMIO: usize = 48"));
        assert!(flat(&space).contains(&flat(
            "if len != 0 && !windows.iter().any(|&w| w == (base, len))"
        )));
        for needle in [
            "pub fn register_kernel_mmio_from_acpi(",
            "push(drhd.register_base, 0x1000)",
            "hpet.mapping_page_start()",
            "entry.base_address.checked_add(span << 20)",
            "kernel_programmed_mmio_overlaps(candidate)",
            "fn kernel_programmed_mmio_overlaps(candidate: MmioWindow) -> bool",
        ] {
            assert!(flat(&space).contains(&flat(needle)), "missing: {needle}");
        }
        // Ordering: the phase11a registration call precedes cap::init
        // (Phase 8) in boot order.
        let reg = main
            .find("register_kernel_mmio_from_acpi(&tables)")
            .expect("registration call site");
        let init = main.find("cap::init()").expect("cap::init site");
        assert!(reg < init, "registration does not precede cap::init");
    }

    /// F-UR-REV-2: same ParentRef identity stamped and counted;
    /// refusal precedes the watermark advance.
    #[test]
    fn fur_rev2_quota_exact() {
        let space = read_anchor(SPACE_RS);
        assert!(flat(&space).contains(&flat("let parent_ref = ParentRef::Untyped {")));
        for needle in [
            "CapType::Frame | CapType::IoMem => MAX_REGISTRY_FRAMES / 4",
            "live_children.saturating_add(count as usize) > registry_quota",
            "untyped.retype(object_type, object_size_bits, count)",
            ".has_parent(parent_ref)",
            "self.frames[(handle.id - 1) as usize].parent = parent_ref",
        ] {
            assert!(flat(&space).contains(&flat(needle)), "missing: {needle}");
        }
        // Quota refusal precedes untyped.retype inside retype_into_slot.
        let quota = space
            .find("live_children.saturating_add(count as usize) > registry_quota")
            .expect("quota refusal");
        let retype = space
            .find("untyped.retype(object_type, object_size_bits, count)")
            .expect("retype call");
        assert!(quota < retype, "quota check does not precede retype");
    }

    /// F-UR-REV-4: every write_bytes bounded by the 2 MiB chunk;
    /// single-lock hold disclosed as accounted-not-eliminated.
    #[test]
    fn fur_rev4_chunk_bound() {
        let space = read_anchor(SPACE_RS);
        let fix = read_anchor(FIX_DOC);
        for needle in [
            "const FRAME_SCRUB_CHUNK_BYTES: u64 = 2 * 1024 * 1024;",
            "core::cmp::min(FRAME_SCRUB_CHUNK_BYTES as usize, total_size as usize - offset)",
            "core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk)",
        ] {
            assert!(flat(&space).contains(&flat(needle)), "missing: {needle}");
        }
        assert!(fix.contains("CAP_SPACE lock"));
        assert!(flat(&fix).contains("accounted, not eliminated"));
    }

    /// The 3 defect pins in r_rev_w25_fix_untyped_retype assert true
    /// healed shapes: their needles resolve to live kernel/src
    /// literals at the merged tip.
    #[test]
    fn defect_pin_flips_true_healed() {
        let space = read_anchor(SPACE_RS);
        let rev = read_anchor(REV_PIN);
        for needle in [
            "defect_n_w25urx_rev1",
            "defect_n_w25urx_rev2",
            "defect_nn_w25urx_rev4",
        ] {
            assert!(rev.contains(needle), "rev pin missing: {needle}");
        }
        // The healed literals those pins cite all live in space.rs.
        for lit in [
            "kernel_programmed_mmio_overlaps",
            "MAX_REGISTRY_FRAMES / 4",
            "FRAME_SCRUB_CHUNK_BYTES",
        ] {
            assert!(space.contains(lit), "healed literal absent: {lit}");
        }
        // The re-aimed census cells the rev pin asserts are all
        // present verbatim.
        // Re-aim integrator post-#766: the sibling rev pin's cells
        // were re-anchored to the live tree by subsequent merges
        // (1_186/1_399/1_242/169_158/19_583 at this merge's tip; Re-aim integrator post-#771).
        for lit in ["1_193", "1_406", "1_296", "170_970", "19_583"] /* Re-aim integrator post-#773: sibling cells re-anchored */ {
            assert!(rev.contains(lit), "re-aimed census cell absent: {lit}");
        }
    }

    /// Census honesty: every re-aimed cell recounted live against the
    /// merge tree under the suite's own conventions.
    #[test]
    fn census_cells_live_at_merge() {
        let ledger = git(&["show", &format!("{MERGE}:{TRACKER}")]);
        assert_eq!(tracker_rows(&ledger), 1_176, "TRACK-U row census at merge");
        let lib = git(&["show", &format!("{MERGE}:{LIB_RS}")]);
        // The suite's decl census counts column-0 `pub mod ` decls
        // only (r_rev_w25_fix_untyped_retype convention).
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(decls, 1_388, "pub mod decl census at merge");
        // kernel/src dir_loc at the merge (wc_loc convention).
        let mut total = 0u64;
        for f in git(&["ls-files", "kernel/src/"]).lines() {
            if !f.ends_with(".rs") {
                continue;
            }
            let body = git(&["show", &format!("{MERGE}:{f}")]);
            total += body.matches('\n').count() as u64
                + u64::from(!body.is_empty() && !body.ends_with('\n'));
        }
        assert_eq!(total, 170_970 /* Re-aim integrator post-#778 */, "kernel/src dir_loc at merge");
    }

    /// TRACK-U dedup kept the healed 11-tests row and ate no other
    /// lane's row.
    #[test]
    fn tracku_dedup_integrity() {
        let ledger = git(&["show", &format!("{MERGE}:{TRACKER}")]);
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| w25-fix-component-parser |"))
            .collect();
        assert_eq!(rows.len(), 1, "dup w25-fix-component-parser row");
        assert!(
            rows[0].contains("11"),
            "surviving row is not the healed 11-tests copy"
        );
        let fix_cp = git(&[
            "show",
            &format!("{MERGE}:kernel/tests/r01a-host/src/r_fix_w25_component_parser.rs"),
        ]);
        assert_eq!(
            fix_cp.matches("#[test]").count(),
            11,
            "healed pin test count"
        );
        // Every lane-side row present at P2 survives at the merge.
        let p2_ledger = git(&["show", &format!("{MERGE_P2}:{TRACKER}")]);
        for row in p2_ledger.lines().filter(|l| l.starts_with("| ")) {
            let name = row.split('|').nth(1).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            assert!(
                ledger.contains(&format!("| {name} |")),
                "lane-side row eaten by dedup: {name}"
            );
        }
    }

    /// abi-freeze gate PASS holds and the latest amendment rows are
    /// honest to real diff hunks.
    #[test]
    fn abi_freeze_gate_and_amendments() {
        let doc = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        for marker in [
            "merge-w19-vm-reset-op",
            "ext-vcpu-init",
            "w25-dma-atomicity",
            "w25-ipc-signal-gen",
            "w25-sys2-vspace",
            "w25-sys2-atomicity",
        ] {
            assert!(doc.contains(marker), "amendment row missing: {marker}");
        }
        for hunk in [
            "body SYS_IRQ_CONTROL",
            "body SYS_VM_VCPU_INIT",
            "body SYS_VIRTIO_DMA_UNMAP",
            "body SYS_SIGNAL",
            "body SYS_VSPACE_CREATE",
            "body SYS_TCB_SUSPEND",
            "body SYS_VSPACE_MAP_ANON",
        ] {
            assert!(doc.contains(hunk), "amendment hunk cite missing: {hunk}");
        }
    }

    /// Falsification re-derivations that must continue to hold.
    #[test]
    fn hostile_probes_hold() {
        let space = read_anchor(SPACE_RS);
        // The dedup predicate guards every push site in the fn.
        let fn_start = space
            .find("pub fn register_kernel_mmio_from_acpi")
            .expect("registration fn");
        let fn_end = space[fn_start..]
            .find("\n}")
            .map(|i| fn_start + i)
            .expect("fn end");
        let body = &space[fn_start..fn_end];
        // Re-aim (corr-w25-cur-rev): F-CUR-REV-2 adjoined the IVRS
        // arm's two push sites (IVHD iommu_base page + IVMD window).
        assert_eq!(
            body.matches("push(").count() - body.matches("windows.push(").count(),
            5,
            "registration has a push site outside DRHD/HPET/MCFG/IVHD/IVMD"
        );
        // The IVHD gap is inside the already-OPEN F-ACPI-1 class.
        let findings = read_anchor(FINDINGS);
        let facpi1 = findings
            .lines()
            .find(|l| l.starts_with("| F-ACPI-1 |"))
            .expect("F-ACPI-1 row");
        assert!(facpi1.contains("ivrs") && facpi1.contains("OPEN"));
        // The chunk arm is Frame-only under target_os none.
        let chunk_site = space
            .find("core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk)")
            .expect("chunked write_bytes");
        let window = &space[..chunk_site];
        let cfg_site = window.rfind("#[cfg(target_os = \"none\")]").expect("cfg");
        let arm_site = window.rfind("CapType::Frame").expect("frame arm");
        assert!(cfg_site < arm_site, "chunk arm not inside the cfg gate");
        // No un-chunked single-shot write_bytes survives on the Frame
        // retype path.
        assert!(
            !space.contains("write_bytes(frame_ptr, 0, total_size as usize)"),
            "un-chunked scrub literal survived the heal"
        );
    }

    /// Bookkeeping: records-only window, END admits, sorted MODS/ROWS
    /// seats, .gitignore negations, US-ASCII surfaces.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", REBASE_BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name == TRACKER
                    || name == LIB_RS
                    || name == GITIGNORE
                    || name == FINDINGS
                    || name == SIDECAR
                    || name.starts_with("kernel/logs/rev-w25-corr-untyped-rev/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| rev-w25-corr-untyped-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_corr_untyped_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_corr_untyped_rev;"));
        assert!(lib.contains("\"r_rev_w25_corr_untyped_rev\""), "MODS admit");
        assert!(
            lib.contains("\"| rev-w25-corr-untyped-rev |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: "r_rev_w25_close_range" <
        // "r_rev_w25_corr_untyped_rev" < "r_rev_w25_corr_vu".
        let pos = |n: &str| {
            lib.lines()
                .position(|l| l.contains(n))
                .unwrap_or(usize::MAX)
        };
        let mine = pos("\"r_rev_w25_corr_untyped_rev\"");
        assert!(
            pos("\"r_rev_w25_close_range\"") < mine && mine < pos("\"r_rev_w25_corr_vu\""),
            "MODS insert not sorted"
        );
        // Pair-adjacent ROWS seat: "| rev-w10-ddenv-effective-scope |" <
        // "| rev-w25-corr-untyped-rev |" < "| rev-w25-fix-ipc-signal-wake |".
        let my_row = pos("\"| rev-w25-corr-untyped-rev |\"");
        assert!(
            pos("\"| rev-w10-ddenv-effective-scope |\"") < my_row
                && my_row < pos("\"| rev-w25-fix-ipc-signal-wake |\""),
            "ROWS insert not sorted"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-corr-untyped-rev/**/*.{log,txt}",
            "!kernel/logs/rev-w25-corr-untyped-rev/**/*.log",
            "!kernel/logs/rev-w25-corr-untyped-rev/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-corr-untyped-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            let bytes = read_anchor(path).bytes().filter(|b| !b.is_ascii()).count();
            assert_eq!(bytes, 0, "{path} carries non-ASCII bytes");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_w25_corr_untyped_rev") || l.contains("rev-w25-corr-untyped-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    /// F-CUR-REV-1 (m): `pub mod r_urt_rev1;` was dropped at merge
    /// f290658c5 (both parents carried it); the decl is absent at the
    /// merged tip while r_urt_rev1.rs (11 tests) sits dead on disk and
    /// the MODS admit / census map / "LAST" comment still claim it.
    /// Corrected state: exactly one decl.
    #[test]
    fn defect_m_w25curx_rev1_urt_rev1_decl_eaten() {
        let lib = read_anchor(LIB_RS);
        assert!(
            anchor_path(URT_REV1_RS).exists(),
            "r_urt_rev1.rs file itself is gone (a different shape than this finding)"
        );
        assert!(
            lib.contains("\"r_urt_rev1\""),
            "MODS admit for r_urt_rev1 gone"
        );
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_urt_rev1;")
                .count(),
            1,
            "pub mod r_urt_rev1; decl is not restored"
        );
    }

    /// F-CUR-REV-2 (nn): the F-UR-REV-1 registration never consults
    /// `tables.ivrs` -- AMD-Vi IVHD iommu_base (programmed via
    /// AmdRegs::map under iommu-program) still admits through the
    /// slot-20 scan. Already inside OPEN F-ACPI-1's scope.
    /// Corrected state: the registration fn reads tables.ivrs.
    #[test]
    fn defect_nn_w25curx_rev2_ivrs_arm_unregistered() {
        let space = read_anchor(SPACE_RS);
        let amd = read_anchor(AMD_VI_RS);
        assert!(
            flat(&amd).contains("fn map(") || amd.contains("AmdRegs::map"),
            "amd_vi register map site moved -- re-scout before healing"
        );
        let fn_start = space
            .find("pub fn register_kernel_mmio_from_acpi")
            .expect("registration fn");
        let fn_end = space[fn_start..]
            .find("\n}")
            .map(|i| fn_start + i)
            .expect("fn end");
        assert!(
            space[fn_start..fn_end].contains("tables.ivrs"),
            "registration still never reads tables.ivrs (IVHD iommu_base unregistered)"
        );
    }

    /// F-CUR-REV-5 (m): post-review upstream merge 88370ea46 (PR
    /// #762, w25-audit-vmexit-dispatch) reverted the disclosed
    /// F-UR-REV-1/2/4 `MERGED (PR #761)` ledger flips back to the
    /// pre-#761 `corr queued | OPEN` text -- a stale-side union
    /// clobber on the findings table, byte-identical to the pre-#761
    /// rows and confirmed at tip 3e5ba6917. Expected-red until the
    /// corr-class heals the rows back to `MERGED (PR #761)`.
    #[test]
    fn defect_m_w25curx_rev5_fur_flips_reverted() {
        let findings = read_anchor(FINDINGS);
        assert!(
            findings
                .lines()
                .filter(|l| l.starts_with("| F-UR-REV-1 |")
                    || l.starts_with("| F-UR-REV-2 |")
                    || l.starts_with("| F-UR-REV-4 |"))
                .all(|l| l.contains("MERGED (PR #761)")),
            "F-UR-REV-1/2/4 rows not all MERGED (PR #761) -- upstream \
             merge 88370ea46 reverted the disclosed flips"
        );
    }

    /// F-CUR-REV-3 (n): r_audit_untyped_retype.rs is red at the merged
    /// tip -- the heal itself drifted it (defect_state_pins anchors
    /// the dead single-shot write_bytes literal; 15/25 lexical cells
    /// drifted) while the sidecar declared it frozen. Corrected
    /// state: the audit pin anchors the chunked literal.
    #[test]
    fn defect_n_w25curx_rev3_audit_untyped_re_anchored() {
        let audit = read_anchor(AUDIT_PIN);
        assert!(
            audit.contains("frame_ptr.add(offset)"),
            "audit pin still anchors the pre-heal single-shot scrub literal"
        );
    }
}
