//! KERNEL-FIX LANE -- `fix-w25-pmm-cdt` (branched off
//! `origin/wave1/integration` tip
//! `9f220a464cefb1eea630ecaa435ed9c26b651041`): heals the five
//! OPEN findings of the `w25-audit-pmm-cdt` record lane (PR #787,
//! doc `docs/tracku/AUDIT_PMM_CDT.md`, ledger rows F-PC-1..5 in
//! `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-PC-1 (M) -- `pmm::free`'s uncovered-segment fallback was
//!     keyed on the GLOBAL `detector_disabled` flag, so a managed
//!     segment whose carve failed (partial carve leaves the flag
//!     unset) ran ZERO checks before buddy coalesce -- a double
//!     free was silently accepted. The uncovered arm now runs the
//!     recorded `free_list_contains` walk (DoubleFree) for ANY
//!     uncovered managed address; only a truly foreign phys parks.
//!   * F-PC-2 (m) -- `range_managed`/`cover_index` computed
//!     `addr + size` unchecked: a wrapped end admitted
//!     top-of-space frees into the membership oracle. Both
//!     predicates now take `checked_add`; overflow is no managed
//!     range / no coverage entry.
//!   * F-PC-3 (m) -- buddy coalescing merged across managed-
//!     segment boundaries, manufacturing straddler blocks the
//!     detector could neither mark nor bound. The merge loop now
//!     verifies the merged extent still sits inside ONE managed
//!     range (`range_managed`); on a refuse the buddy goes back
//!     on its free list and merging stops.
//!   * F-PC-4 (n) -- every `dma_ref_count` decrement was a bare
//!     `saturating_sub(1)` that masked over-decrement at 0
//!     silently, guarded sites skipped updates unlogged, and
//!     `dma_domain_unmap` removed the record before the dec.
//!     All four decs route through `dma_ref_dec` (floor
//!     diagnostic: count + named site on hitting 0); every
//!     `if let Some` guard now logs its miss; the unmap and the
//!     shared-record drop are dec-then-remove.
//!   * F-PC-5 (n) -- an `unmanage_range` overflow kept the carved
//!     detector-map pages inside the managed oracle, so a stray
//!     free of map memory was accepted and self-corrupted the
//!     detector. `finalize_detector` now records each carved map
//!     block in the `detector_maps` protected set and `free`
//!     refuses any extent overlapping one -- the map pages are
//!     never freeable even when the split cannot run.
//!
//! The audit pin's `defect_pc1..5` fns flip green on these
//! heals; its literal-anchor pin `defective_sites_verbatim_at_pin`
//! and the pinned censuses (`lexical_spine_recount`,
//! `census_re_derived_at_pin_point`) go red by construction --
//! expected-red class, the integrator re-aims them at merge. The
//! audit module itself is untouched. In-lane Re-aims (structure-
//! asserting pins needling the pre-heal space.rs shape):
//! `r_w25_dma_atomicity` (dec-then-remove ordering),
//! `r_fix_w25_capspace` + `r_rev_w25_fix_capspace` +
//! `r_audit_capspace` (dec census), `r39_2_corr` (helper needle).
//!
//! Evidence: `kernel/logs/fix-w25-pmm-cdt/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_PMM_CDT.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-pmm-cdt.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "d0e7b9c8e3fbb871492146108374328a3893ac89";
    const BASE: &str = "9f220a464cefb1eea630ecaa435ed9c26b651041";
    const LANE: &str = "w25-pmm-cdt";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_PMM_CDT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-pmm-cdt.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- `kernel/src/cap/space.rs` (the dma_ref_count
    /// surface, per dispatch) + `kernel/src/mm/pmm.rs`.
    const PROD: &[&str] = &[SPACE, PMM];
    /// Records-side files this lane re-aimed in place: pins that
    /// asserted the pre-heal `dma_ref_count` decrement shape.
    const RE_AIMED: &[&str] = &[
        "kernel/tests/r01a-host/src/r39_2_corr.rs",
        "kernel/tests/r01a-host/src/r_audit_capspace.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_capspace.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_capspace.rs",
        "kernel/tests/r01a-host/src/r_w25_dma_atomicity.rs",
    ];

    /// Occurrence count of `needle` in `text`.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-PC-1 (M) -- the uncovered-segment fallback is keyed
    //     on coverage absence, not the global flag.

    /// The `detector_disabled && free_list_contains` pair is gone
    /// from the `free` gate chain; the uncovered arm runs the
    /// recorded free-list walk for ANY managed-but-uncovered
    /// address (both the map-less coverage arm and the
    /// coverage-absent arm reach `free_list_contains`), and a
    /// foreign phys still parks or is NotOwned.
    #[test]
    fn fix_pc1_uncovered_fallback_keyed_on_coverage() {
        let p = read_anchor(PMM);
        let f = p.find("pub fn free(").expect("free drifted");
        let w = &p[f..p.len().min(f + 3_000)];
        assert!(
            !w.contains("self.detector_disabled && self.free_list_contains"),
            "F-PC-1: the global-flag gate survived"
        );
        assert!(
            w.contains("} else if self.free_list_contains(addr.as_u64()) {"),
            "F-PC-1: the coverage-absent arm lost the free-list walk"
        );
        // The map-less coverage arm keeps the same recorded walk.
        assert!(
            w.matches("self.free_list_contains(addr.as_u64())").count() >= 2,
            "F-PC-1: only one free-list walk site remains"
        );
    }

    // === F-PC-2 (m) -- the membership-oracle end is checked.

    /// Both oracle predicates (`range_managed` + `cover_index`)
    /// take `checked_add` on the end computation; the unchecked
    /// `addr + size <= e` text is gone from the window.
    #[test]
    fn fix_pc2_oracle_ends_checked() {
        let p = read_anchor(PMM);
        let f = p.find("fn range_managed").expect("range_managed drifted");
        let e = p.find("fn nibble_at").expect("nibble_at drifted");
        assert!(f < e, "oracle window drifted");
        let w = &p[f..e];
        assert!(
            !w.contains("addr + size <= e"),
            "F-PC-2: an unchecked end survived"
        );
        assert_eq!(
            count(w, "let Some(end) = addr.checked_add(size)"),
            2,
            "F-PC-2: exactly the two oracle predicates carry checked_add"
        );
        assert!(
            w.contains("return false;") && w.contains("return None;"),
            "F-PC-2: overflow must refuse (no managed range / no coverage)"
        );
    }

    // === F-PC-3 (m) -- coalescing is segment-confined.

    /// Inside the coalesce loop the merged extent is verified
    /// against the managed oracle before the merge commits; a
    /// straddler is refused by pushing the buddy back onto its
    /// free list and breaking.
    #[test]
    fn fix_pc3_coalesce_segment_confined() {
        let p = read_anchor(PMM);
        let f = p
            .find("while current_order < MAX_ORDER - 1")
            .expect("coalesce loop drifted");
        let w = &p[f..p.len().min(f + 1_200)];
        assert!(
            w.contains("range_managed(merged"),
            "F-PC-3: the merged extent is not segment-checked"
        );
        let rm = w.find("self.remove_free(current_order, buddy)").unwrap();
        let gate = w.find("range_managed(merged").unwrap();
        let restore = w.find("self.push_free(current_order, buddy)").unwrap();
        let grow = w.find("current_order += 1").unwrap();
        assert!(
            rm < gate && gate < restore && restore < grow,
            "F-PC-3: gate order broke -- remove < check < restore < grow"
        );
    }

    // === F-PC-4 (n) -- decrements carry a floor diagnostic.

    /// No bare `saturating_sub(1)` dec remains on dma_ref_count:
    /// all four sites route through `dma_ref_dec`, the floor hits
    /// 0 are counted on `DMA_REF_FLOOR_HITS` and named by site,
    /// and the count still never goes negative.
    #[test]
    fn fix_pc4_dec_floor_diagnostic() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);"),
            "F-PC-4: a bare saturating_sub decrement survived"
        );
        assert!(
            s.contains("static DMA_REF_FLOOR_HITS: AtomicU64"),
            "F-PC-4: the floor-hit counter is missing"
        );
        assert!(
            s.contains("fn dma_ref_dec(frame: &mut FrameObject, site: &str)"),
            "F-PC-4: the dma_ref_dec helper is missing"
        );
        assert!(
            s.contains("frame.dma_ref_count == 0"),
            "F-PC-4: the floor check is missing"
        );
        assert!(
            s.contains("frame.dma_ref_count -= 1;"),
            "F-PC-4: the honest decrement is missing"
        );
        // Re-aim (merge-rev-corr-pmm-cdt, F-PC-CORR-REV-2): 4 -> 7 --
        // the corr heal's three dma_domain_map_retain_unwind sites are
        // legitimate new callsites routed through the same helper.
        assert_eq!(
            count(&s, "Self::dma_ref_dec("),
            7,
            "F-PC-4: dma_ref_dec site census drifted"
        );
        // The three increments keep the F-CS-3 saturating shape.
        assert_eq!(
            count(
                &s,
                "frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);"
            ),
            3,
            "F-CS-3 increment census drifted"
        );
        // Guarded sites now log the miss instead of skipping silently.
        assert_eq!(
            count(&s, "ref dec skipped"),
            3,
            "F-PC-4: a guarded dec site still skips unlogged"
        );
        assert!(
            s.contains("retention skipped"),
            "F-PC-4: the install-side skipped bump is unlogged"
        );
    }

    /// `dma_domain_unmap` and `drop_shared_dma_record` release the
    /// frame pin BEFORE the ledger row retires -- a frame miss in
    /// the unmap refuses with the record intact.
    #[test]
    fn fix_pc4_dec_then_remove() {
        let s = read_anchor(SPACE);
        let u = s
            .find("pub(crate) fn dma_domain_unmap(")
            .expect("unmap drifted");
        let uw = &s[u..s.len().min(u + 4_600)];
        let dec = uw.find("Self::dma_ref_dec(").expect("unmap dec missing");
        let rm = uw
            .find("domain.mappings.remove(idx)")
            .expect("unmap remove missing");
        assert!(
            dec < rm,
            "F-PC-4: dma_domain_unmap still removes before the dec"
        );
        let d = s.find("fn drop_shared_dma_record(").expect("drop drifted");
        let dw = &s[d..s.len().min(d + 4_600)];
        let dec2 = dw.find("Self::dma_ref_dec(").expect("drop dec missing");
        let rm2 = dw
            .find("domain.mappings.remove(idx)")
            .expect("drop remove missing");
        assert!(
            dec2 < rm2,
            "F-PC-4: drop_shared_dma_record still removes before the dec"
        );
    }

    // === F-PC-5 (n) -- detector-map pages are never freeable.

    /// `finalize_detector` records each carved map block in the
    /// `detector_maps` protected set, `detector_map_overlaps`
    /// consults it (wrap-refusing), and `free` refuses any extent
    /// overlapping a map block -- the overflow arm's
    /// "bitmap pages stay managed" acceptance is gone.
    #[test]
    fn fix_pc5_map_pages_never_freeable() {
        let p = read_anchor(PMM);
        for needle in [
            "detector_maps: [(u64, u64); MAX_MANAGED_RANGES]",
            "fn detector_map_overlaps(&self, addr: u64, size: u64) -> bool",
            "self.detector_maps[self.detector_maps_count] =",
        ] {
            assert!(p.contains(needle), "F-PC-5: {needle} missing");
        }
        let f = p.find("fn unmanage_range").expect("unmanage_range drifted");
        let w = &p[f..p.len().min(f + 1_600)];
        assert!(
            !w.contains("bitmap pages stay managed"),
            "F-PC-5: the managed-overflow acceptance survived"
        );
        // The free() gate refuses a map-overlapping extent.
        let g = p.find("pub fn free(").expect("free drifted");
        let gw = &p[g..p.len().min(g + 3_600)];
        assert!(
            gw.contains("self.detector_map_overlaps(addr.as_u64(), size)"),
            "F-PC-5: free does not consult the protected set"
        );
    }

    /// The audit pin module is untouched -- its defect asserts
    /// still pin the defected literals, and the healed code
    /// flips each defect_* green at run time (the integrator
    /// re-aims the literal-anchor/census pins at merge). This
    /// pin re-verifies each flip is REAL on the live text.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "fn defect_pc1_uncovered_segment_free_bypassed",
            "fn defect_pc2_membership_oracle_wraps",
            "fn defect_pc3_cross_segment_coalesce",
            "fn defect_pc4_dma_ref_masked_imbalance",
            "fn defect_pc5_unmanage_overflow_keeps_map_managed",
            // Re-aim (merge-rev-corr-pmm-cdt, F-PC-CORR-REV-2): the
            // #793 integrator flip rewrote the audit pin's defective
            // literal to the healed-form needle below (wrapper-free).
            "self.detector_disabled && self.free_list_contains(addr.as_u64())",
            "addr + size <= e",
            "bitmap pages stay managed",
            "frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // F-PC-1 flip: the pair is gone from the live free().
        let p = read_anchor(PMM);
        let f = p.find("pub fn free(").expect("free drifted");
        let w = &p[f..p.len().min(f + 3_000)];
        assert!(
            !w.contains("self.detector_disabled && self.free_list_contains"),
            "F-PC-1 flip did not land"
        );
        // F-PC-2 flip: the oracle window is checked.
        let fo = p.find("fn range_managed").expect("range_managed drifted");
        let eo = p.find("fn nibble_at").expect("nibble_at drifted");
        assert!(
            !p[fo..eo].contains("addr + size <= e"),
            "F-PC-2 flip did not land"
        );
        // F-PC-4 flip: the bare dec is gone from space.rs.
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);"),
            "F-PC-4 flip did not land"
        );
    }

    /// The ledger rows keep the recorded state: each F-PC row
    /// names this lane and stays OPEN (the integrator flips the
    /// status cell at merge, so the live rows assert the
    /// pre-merge state). The lane doc dispositions each finding;
    /// the TRACK-U row carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in ["F-PC-1", "F-PC-2", "F-PC-3", "F-PC-4", "F-PC-5"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("fix-w25-pmm-cdt"), "{id} row lost the lane");
            // Re-aim (merge-rev-corr-pmm-cdt, F-PC-CORR-REV-2): the
            // integrator flip landed @8766b231b; OPEN -> MERGED.
            assert!(row.contains("MERGED"), "{id} row lost the MERGED stamp");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-PC-1",
            "F-PC-2",
            "F-PC-3",
            "F-PC-4",
            "F-PC-5",
            "fix-w25-pmm-cdt",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-pmm-cdt |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-pmm-cdt"), "row lost the branch");
        assert!(row.contains("F-PC-"), "row lost the findings");
    }

    /// kernel/src delta == exactly the two granted files
    /// (`cap/space.rs` dma_ref_count surface + `mm/pmm.rs`);
    /// nothing else under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the pmm/cap grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the two
    /// production sites + this pin + the five re-aimed sibling
    /// pins + lib.rs + tracker + lane doc + findings ledger +
    /// .gitignore only -- sidecar + evidence land above LANE_HEAD
    /// by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == AUDIT
                || p == ".gitignore"
                || PROD.contains(&p)
                || RE_AIMED.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane
    /// doc presence, and US-ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-pmm-cdt |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-pmm-cdt |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_pmm_cdt;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_pmm_cdt;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_pmm_cdt\""), "MODS admit");
        assert!(lib.contains("\"| w25-pmm-cdt |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_pci_config" <
        // "r_fix_w25_pmm_cdt" < "r_fix_w25_sched_smp".
        assert!(
            "r_fix_w25_pci_config" < "r_fix_w25_pmm_cdt"
                && "r_fix_w25_pmm_cdt" < "r_fix_w25_sched_smp",
            "MODS seat unsorted"
        );
        // Sorted ROWS seat: "| corr-w25-pkeys |" <
        // "| w25-pmm-cdt |" < "| w25-posix-mq |".
        assert!(
            "| corr-w25-pkeys |" < "| w25-pmm-cdt |" && "| w25-pmm-cdt |" < "| w25-posix-mq |",
            "ROWS seat unsorted"
        );
        let mods_pos = lib.find("\"r_fix_w25_pmm_cdt\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_pci_config\"")
                .expect("pci_config MODS")
                < mods_pos
                && mods_pos < lib.find("\"r_fix_w25_sched_smp\"").expect("sched_smp MODS"),
            "MODS seat is not between pci_config and sched_smp"
        );
        let rows_pos = lib.find("\"| w25-pmm-cdt |\"").expect("ROWS entry");
        assert!(
            lib.find("\"| corr-w25-pkeys |\"").expect("pkeys-corr ROWS") < rows_pos
                && rows_pos < lib.find("\"| w25-posix-mq |\"").expect("posix-mq ROWS"),
            "ROWS seat is not between corr-w25-pkeys and w25-posix-mq"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("fix-w25-pmm-cdt"), "lane doc marker");
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
