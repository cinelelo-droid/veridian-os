//! Lane `rev-w25-fix-untyped-retype`: the hostile
//! re-verification of the merged `w25-fix-untyped-retype`
//! lane (PR #748, merge `38b56c569`; parents `37ee7aaec`
//! integration / `9dc435c56` lane) plus the integrator heal
//! `2c74ef36f`, reviewed at merged tip `2c74ef36f` on
//! `wave1-integration`. The lane claimed to close F-UR-1..7
//! of the `w25-audit-untyped-retype` record lane
//! (`docs/tracku/reviews/w25-untyped-retype.md`).
//!
//! Review doc `docs/tracku/reviews/
//! w25-fix-untyped-retype-rev.md`; sidecar
//! `kernel/logs/solo-integration/
//! rev-w25-fix-untyped-retype.cmd.txt`; evidence
//! `kernel/logs/rev-w25-fix-untyped-retype/`.
//!
//! VERDICT: REVISE -- 0C/0M/0m/2n/2nn (F-UR-REV-1..4).
//! All seven heals verified correct as designed; the
//! findings are one incomplete kernel-MMIO guard set, one
//! residual registry-exhaustion lane on the shared frames
//! table, one stale-witness audit anchor pair, and one
//! under-the-global-lock scrub bound. Records-only lane:
//! zero `kernel/src` bytes.
//!
//! Green re-derivation pins verify from git objects + live
//! sources: merge identity and delta confinement, the
//! F-UR-1 scrub arm's shape + ordering + Frame-mint
//! coverage census, the retry-carve / watermark-rewind
//! design ruling, the F-UR-2 quota arm's shape + ordering
//! + decrement honesty, the F-UR-3 honest refusal, the
//! F-UR-4/6 slot-20 guard set + fallback absence, the
//! F-UR-5 `new()` deletion + caller migration, the F-UR-7
//! comment correction, the re-anchored census cells, and
//! this lane's own bookkeeping.
//!
//! Four `defect_*` pins assert the FIXED states and stay
//! expected-red until a corr leg / integrator heal lands:
//!
//! - `defect_n_w25urx_rev1_kernel_mmio_set_incomplete`
//!   (F-UR-REV-1, n): `KERNEL_OWNED_MMIO` covers only the
//!   two hardcoded IOAPIC/LAPIC windows -- the kernel
//!   programs three further MMIO windows at dynamic bases
//!   the slot-20 guard never consults: the VT-d DMAR
//!   `register_base` per DRHD (VtdRegs::map -> volatile
//!   writes incl. iommu/mod.rs:2892), the HPET
//!   `physical_address` (ACPI GAS), and the PCI ECAM
//!   pages (map_ecam_page WRITABLE|NO_CACHE +
//!   write_volatile). A non-Usable descriptor whose START
//!   page is one of those windows still mints a
//!   retypeable foreign untyped over registers the kernel
//!   writes -- F-UR-6's mechanism, conditional on map
//!   layout. FIXED: the guard set covers the dynamic
//!   windows or discloses the excluded classes.
//! - `defect_n_w25urx_rev2_frames_table_unquota`
//!   (F-UR-REV-2, n): the F-UR-2 quota binds only the
//!   four 256-entry object tables; Frame/IoMem retypes
//!   consume the shared 12,288-entry `frames` registry
//!   with only the byte bound (`_ => 0` /
//!   `_ => usize::MAX` wildcards) -- the F-UR-2
//!   exhaustion class persists for phys-bearing types
//!   (fb-untyped IoMem spam; a >=48 MiB untyped can
//!   carve the whole table). FIXED: Frame/IoMem under a
//!   quota arm (`MAX_REGISTRY_FRAMES / 4`) or the
//!   residual bound disclosed.
//! - `defect_nn_w25urx_rev3_audit_anchor_stale`
//!   (F-UR-REV-3, nn): `r_audit_untyped_retype::
//!   defect_state_pins` F-UR-1/F-UR-2 anchors stay green
//!   post-heal (the scrub sits ~200 lines upstream of the
//!   anchored mint window; the quota adds lines without
//!   deleting pinned consts) -- the defective-state
//!   witness no longer witnesses a defect and carries no
//!   Re-aim tag. FIXED: the audit pin binds the healed
//!   shapes or carries a `Re-aim` disclosure.
//! - `defect_nn_w25urx_rev4_scrub_under_global_lock`
//!   (F-UR-REV-4, nn): the F-UR-1 scrub memsets up to
//!   1 GiB (`total_size` = `1 << object_size_bits`,
//!   validator cap 30) inside `retype_into_slot` -- the
//!   whole funnel runs under the single CAP_SPACE lock,
//!   so one Frame retype stalls every cap operation for
//!   the memset duration; neither the comment nor the
//!   fix doc accounts for that bound. FIXED: the scrub
//!   is chunked/yielded or the bound is disclosed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const UNTYPED_RS: &str = "kernel/src/cap/untyped.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const CAP_MOD_RS: &str = "kernel/src/cap/mod.rs";
    const R20_CALLER: &str = "kernel/tests/r01a-host/src/r20_f20_2.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_untyped_retype.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_untyped_retype.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-untyped-retype.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_UNTYPED_RETYPE.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-untyped-retype-rev.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-untyped-retype.cmd.txt";
    const SRC_DIR: &str = "kernel/tests/r01a-host/src";

    /// Reviewed merge + parents + the integrator heal on top.
    const MERGE: &str = "38b56c5696f9a2bba1ace815cee688559d18994c";
    const MERGE_P1: &str = "37ee7aaec525d986cdef04ded1e328aec30d5f92";
    const MERGE_P2: &str = "9dc435c56085ab50ebd0cd9234e7ed44e1faed46";
    const HEAL: &str = "2c74ef36f766235b34cd8f3beeee5a564c62fabf";
    /// The reviewed lane's own frozen window (its pin's
    /// `BASE`/`LANE_HEAD`).
    const FIX_BASE: &str = "2addd4545";
    const FIX_LANE_HEAD: &str = "7704f946c4513df3f3189059a8cf13dac5b14138";
    /// THIS lane's frozen fork point (`wave1-integration`
    /// tip at dispatch = the reviewed merged tip).
    const FORK: &str = "2c74ef36f766235b34cd8f3beeee5a564c62fabf";
    /// THIS lane's last records commit; sentinel until the
    /// freeze commit rides.
    const LANE_HEAD: &str = "eb0bdd30997b50877aa16b4ef2ebf057124634f1";

    /// Declared record surfaces this lane may touch inside
    /// `FORK..LANE_HEAD` (evidence dir members ride the
    /// `kernel/logs/rev-w25-fix-untyped-retype/` prefix).
    const DECLARED: &[&str] = &[
        ".gitignore",
        "TRACK-U-NATIVE-USERLAND.md",
        "docs/tracku/reviews/w25-fix-untyped-retype-rev.md",
        "kernel/logs/solo-integration/rev-w25-fix-untyped-retype.cmd.txt",
        "kernel/tests/r01a-host/src/lib.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs",
    ];

    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git invocation");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    fn revparse(expr: &str) -> String {
        let (ok, s) = git_out(&["rev-parse", expr]);
        assert!(ok, "rev-parse {expr} failed");
        s.trim().to_string()
    }

    /// `git diff --name-only a..b` in git order.
    fn diff_names(a: &str, b: &str) -> Vec<String> {
        let (ok, s) = git_out(&["diff", "--name-only", &format!("{a}..{b}")]);
        assert!(ok, "diff {a}..{b} failed");
        s.lines().map(|l| l.to_string()).collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to `next` (or end-of-text when
    /// `next` is empty) -- callers pass a stable marker to
    /// bound the slice; never an anonymous `\n    fn ` seam
    /// (r_evid_corr counts those).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = if next.is_empty() {
            src.len()
        } else {
            match src[a..].find(next) {
                Some(x) => a + x,
                None => src.len(),
            }
        };
        &src[a..b]
    }

    /// wc-style line count: '\n' count + 1 for an
    /// unterminated tail (empty file = 0).
    fn loc_wc(rel: &str) -> usize {
        let t = read_anchor(rel);
        let mut n = t.matches('\n').count();
        if !t.is_empty() && !t.ends_with('\n') {
            n += 1;
        }
        n
    }

    /// Merge identity + delta confinement, re-derived.
    #[test]
    fn rev_merge_identity_and_delta_scope() {
        assert_eq!(revparse(&format!("{MERGE}^1")), MERGE_P1);
        assert_eq!(revparse(&format!("{MERGE}^2")), MERGE_P2);
        // The integrator heal is a single non-merge commit
        // directly on the merge.
        assert_eq!(revparse(&format!("{HEAL}~1")), revparse(MERGE));
        let heal_files = diff_names(&format!("{HEAL}~1"), HEAL);
        let mut expect_heal: Vec<String> = [
            "docs/ring0/R0_14_TCB_STATEMENT.md",
            "docs/tracku/AUDIT_FINDINGS.md",
            "kernel/tests/r01a-host/src/r_audit_merge26_w1.rs",
            "kernel/tests/r01a-host/src/r_audit_merge27_w1.rs",
            "kernel/tests/r01a-host/src/r_audit_merge28_w1.rs",
            "kernel/tests/r01a-host/src/r_audit_merge29_w1.rs",
            "kernel/tests/r01a-host/src/r_audit_pci_config.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fix_capspace.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fix_loader.rs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mut got_heal = heal_files.clone();
        got_heal.sort();
        expect_heal.sort();
        assert_eq!(got_heal, expect_heal, "heal delta drifted");
        // The reviewed lane's own frozen window: heal commit
        // + records commit; kernel/src delta is exactly the
        // three granted cap files.
        let lane = diff_names(FIX_BASE, MERGE_P2);
        let prod: Vec<&String> = lane
            .iter()
            .filter(|f| f.starts_with("kernel/src/"))
            .collect();
        assert_eq!(
            prod,
            [
                "kernel/src/cap/mod.rs",
                "kernel/src/cap/space.rs",
                "kernel/src/cap/untyped.rs"
            ],
            "production grant drifted"
        );
        // Post-LANE_HEAD is records only.
        let post = diff_names(FIX_LANE_HEAD, MERGE_P2);
        assert!(
            post.iter().all(|f| !f.starts_with("kernel/src/")),
            "post-LANE_HEAD touched production: {post:?}"
        );
    }

    /// F-UR-1: the scrub arm's shape -- cfg-gated,
    /// extent == carve extent, watermark < scrub < mint.
    #[test]
    fn rev_fur1_scrub_arm_shape() {
        let space = read_anchor(SPACE_RS);
        let funnel = window(&space, "pub(crate) fn retype_into_slot", "fn abort_retype");
        // Ordering: watermark advance, then the gated
        // write_bytes, then the registry mint.
        let carve = pos(
            funnel,
            "untyped.retype(object_type, object_size_bits, count)",
        );
        let gate = pos(funnel, "#[cfg(target_os = \"none\")]");
        // Re-aim (corr-w25-untyped-rev): the F-UR-REV-4 heal
        // chunks the scrub into FRAME_SCRUB_CHUNK_BYTES bursts.
        let scrub = pos(
            funnel,
            "core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk)",
        );
        let mint = pos(funnel, "self.retype_alloc(");
        assert!(
            carve < gate && gate < scrub && scrub < mint,
            "F-UR-1 ordering drifted: carve {carve} gate {gate} scrub {scrub} mint {mint}"
        );
        // The gate guards Frame only, and the scrub extent
        // derives from the same phys_base/total_size the
        // mint consumes (validator enforces count == 1 ->
        // total_size == 1 << object_size_bits).
        let arm = window(funnel, "#[cfg(target_os = \"none\")]", "created_cap_rights");
        for needle in [
            "if object_type == CapType::Frame {",
            "let frame_ptr = retyped",
            "crate::mm::address::DIRECT_MAP_OFFSET",
            "expect(\"phys + direct-map offset overflows\")",
        ] {
            assert!(arm.contains(needle), "F-UR-1 scrub arm missing {needle}");
        }
        // untyped.rs stays pure accounting.
        let untyped = read_anchor(UNTYPED_RS);
        assert!(
            !untyped.contains("write_bytes"),
            "untyped.rs grew a scrub (the lane promised pure accounting)"
        );
        // The map door still installs the raw phys -- the
        // zero is upstream at carve, not at map.
        let syscall = read_anchor(SYSCALL_RS);
        let map_arm = pos(&syscall, "SYS_FRAME_MAP => {");
        assert_ne!(map_arm, usize::MAX, "SYS_FRAME_MAP arm absent");
        let map = &syscall[map_arm..map_arm + 6_000];
        assert!(
            map.contains("frame_obj.phys_base()"),
            "SYS_FRAME_MAP arm drifted"
        );
        let pmm = read_anchor(PMM_RS);
        assert_eq!(
            pmm.matches("write_bytes").count(),
            1,
            "PMM write_bytes site count drifted"
        );
    }

    /// F-UR-1 coverage census: every production FrameObject
    /// mint is downstream of the scrubbed carve or is the
    /// declared-device IoMem class that must never write.
    #[test]
    fn rev_fur1_frame_mint_sites_census() {
        let space = read_anchor(SPACE_RS);
        assert_eq!(
            space.matches("alloc_frame(FrameObject {").count(),
            3,
            "FrameObject mint census drifted"
        );
        // The three sites: Frame arm + IoMem arm (both inside
        // retype_alloc, downstream of the carve) and the
        // declared-device claim door (IoMem class).
        let alloc = window(&space, "fn retype_alloc(", "fn resolve_dest_cnode");
        assert_eq!(
            alloc.matches("alloc_frame(FrameObject {").count(),
            2,
            "retype_alloc no longer holds both phys-bearing arms"
        );
        // Frame arm mints the carved phys verbatim.
        let frame_arm = window(alloc, "CapType::Frame => {", "CapType::IoMem => {");
        assert!(
            frame_arm.contains("phys_base,") && frame_arm.contains("pmm_order: None,"),
            "Frame arm no longer mints the bare carved phys"
        );
    }

    /// F-UR-1 design ruling (attack surface 8): a retry
    /// after abort re-carves through the same gated scrub,
    /// and the untyped watermark never rewinds, so
    /// revoke-returned phys is dead capacity, not a
    /// scrub-free re-carve lane.
    #[test]
    fn rev_fur1_retry_carve_and_rewind_shape() {
        let space = read_anchor(SPACE_RS);
        let abort = window(&space, "fn abort_retype", "fn clear_registry_object");
        assert!(
            abort.contains("untyped.watermark = pre_watermark"),
            "abort_retype no longer restores the watermark"
        );
        // Retry re-enters retype_into_slot -> the gated
        // scrub runs again on the re-carved range (no
        // second, unscrubbed carve path exists).
        let untyped = read_anchor(UNTYPED_RS);
        assert!(
            untyped.contains("self.watermark = aligned_watermark + total_size"),
            "untyped.rs retype is no longer a pure bump advance"
        );
        assert!(
            !untyped.contains("watermark -= ") && !untyped.contains("watermark = self.watermark -"),
            "untyped watermark grew a rewind"
        );
    }

    /// F-UR-2: the quota arm's shape -- generation-exact
    /// parent hoisted above the carve, per-table
    /// live-children count, MAX_*/4 refusal before the
    /// watermark moves.
    #[test]
    fn rev_fur2_quota_arm_shape() {
        let space = read_anchor(SPACE_RS);
        let funnel = window(&space, "pub(crate) fn retype_into_slot", "fn abort_retype");
        let hoist = pos(funnel, "let parent_ref = ParentRef::Untyped {");
        let count_pos = pos(funnel, "let live_children = match object_type {");
        let quota_pos = pos(funnel, "let registry_quota = match object_type {");
        let refuse = pos(
            funnel,
            "live_children.saturating_add(count as usize) > registry_quota",
        );
        let watermark = pos(funnel, "pre_watermark = untyped.watermark;");
        assert!(
            hoist < count_pos && count_pos < quota_pos && quota_pos < refuse && refuse < watermark,
            "F-UR-2 quota ordering drifted"
        );
        assert!(
            funnel.contains("return Err(\"untyped registry-object quota exhausted\");"),
            "quota refusal text drifted"
        );
        // The four 256-entry tables are the quota'd set.
        let live = window(
            funnel,
            "let live_children = match object_type {",
            "let registry_quota",
        );
        for table in ["endpoints", "notifications", "cnodes", "tcbs"] {
            assert!(
                live.contains(&format!("self\n                .{table}\n")),
                "live_children misses the {table} table"
            );
            assert!(
                live.contains("slot.has_parent(parent_ref)"),
                "live_children no longer counts generation-exact children"
            );
        }
        for bound in [
            "MAX_REGISTRY_ENDPOINTS / 4",
            "MAX_REGISTRY_NOTIFICATIONS / 4",
            "MAX_REGISTRY_CNODES / 4",
            "MAX_REGISTRY_TCBS / 4",
        ] {
            assert!(funnel.contains(bound), "registry_quota missing {bound}");
        }
        // Decrement honesty: dead slots self-decrement since
        // has_parent requires a live object, and frees clear
        // slot.object.
        assert!(
            space.contains("fn has_parent(&self, parent: ParentRef) -> bool {"),
            "has_parent helper drifted"
        );
        let hp = window(&space, "fn has_parent(&self, parent: ParentRef)", "");
        assert!(
            hp.contains("self.object.is_some()") && hp.contains("self.parent == parent"),
            "has_parent no longer generation-exact/live-only"
        );
    }

    /// F-UR-3: the refusal names IoMem honestly.
    #[test]
    fn rev_fur3_honest_refusal() {
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("Non-RAM/Reserved memory can only be retyped to IoMem"),
            "F-UR-3 honest refusal text drifted"
        );
        assert!(
            !space.contains("Non-RAM/Reserved memory can only be retyped to normal kernel objects"),
            "F-UR-3 inverted wording returned"
        );
        // And the refusal sits on the non-IoMem arm only.
        let funnel = window(&space, "pub(crate) fn retype_into_slot", "fn abort_retype");
        let iomem_arm = pos(funnel, "if object_type == CapType::IoMem {");
        let refuse = pos(
            funnel,
            "Non-RAM/Reserved memory can only be retyped to IoMem",
        );
        let quota = pos(funnel, "let registry_quota = match object_type {");
        assert!(
            iomem_arm < refuse && refuse < quota,
            "F-UR-3 refusal arm drifted"
        );
    }

    /// F-UR-4/F-UR-6: the slot-20 guard set and the deleted
    /// fallback.
    #[test]
    fn rev_fur4_6_slot20_guard_set() {
        let space = read_anchor(SPACE_RS);
        let scan = window(
            &space,
            "let mut found_reserved = false;",
            "Expose the UEFI Framebuffer",
        );
        for needle in [
            "let fb_range = boot_info",
            "MmioWindow::new(base, 1u64 << size_bits)",
            "KERNEL_OWNED_MMIO.iter().any(|&(kbase, klen)| {",
            "kwin.overlaps(candidate)",
            "reserved_blocked",
            "base < fe && fs < cand_end",
            "an inexpressible window can never retype",
            "blocked || region.size < (1u64 << size_bits)",
            "UntypedMemory::new_foreign(",
        ] {
            assert!(scan.contains(needle), "slot-20 guard missing {needle}");
        }
        // Kernel-owned set shape: exactly the two hardcoded
        // 4 KiB windows (F-UR-REV-1 records the exclusion).
        let set = window(&space, "const KERNEL_OWNED_MMIO: &[(u64, u64)] = &[", "];");
        assert!(
            set.contains("(0xFEC0_0000, 0x1000)") && set.contains("(0xFEE0_0000, 0x1000)"),
            "KERNEL_OWNED_MMIO entries drifted"
        );
        // Fallback deleted + honest absence line.
        assert!(
            !space.contains("let base = 0xFEC00000u64;"),
            "0xFEC00000 fallback mint returned"
        );
        assert!(
            space.contains("No eligible Reserved/MMIO region for slot 20"),
            "honest absent-slot-20 line missing"
        );
    }

    /// F-UR-5: `new()` deleted; callers migrated to
    /// new_owned / new_foreign.
    #[test]
    fn rev_fur5_new_deleted() {
        let untyped = read_anchor(UNTYPED_RS);
        assert!(
            !untyped.contains("pub fn new("),
            "UntypedMemory::new() returned"
        );
        for needle in [
            "pub fn new_owned(base: PhysAddr, size_bits: u8, order: u8) -> Self",
            "pub fn new_foreign(base: PhysAddr, size_bits: u8) -> Self",
            "provenance: UntypedProvenance::PmmOwned { order }",
            "provenance: UntypedProvenance::Foreign",
        ] {
            assert!(untyped.contains(needle), "untyped.rs missing {needle}");
        }
        // Callers: the compile-forced test caller + the cap
        // self-test take new_owned; no bare new() anywhere.
        let caller = read_anchor(R20_CALLER);
        assert!(
            !caller.contains("UntypedMemory::new("),
            "r20_f20_2 still calls UntypedMemory::new("
        );
        let cap_mod = read_anchor(CAP_MOD_RS);
        assert!(
            !cap_mod.contains("UntypedMemory::new("),
            "cap/mod.rs still calls UntypedMemory::new("
        );
    }

    /// F-UR-7: the covered-devices comment matches the
    /// validator's {12,21,30} x count==1 ladder.
    #[test]
    fn rev_fur7_comment_corrected() {
        let space = read_anchor(SPACE_RS);
        let comment = window(
            &space,
            "F-24.8a-1 + F-UR-7",
            "const MAX_RETYPE_COVERED_DEVICES",
        );
        assert!(
            comment.contains("{12,21,30}") && comment.contains("count=1"),
            "F-UR-7 comment no longer matches the validator"
        );
    }

    /// TRACK-U rows, pub mod decls, defect-pin sites,
    /// cap-scope lines, kernel/src loc census.
    #[test]
    fn rev_census_cells_rederived() {
        let tr = read_anchor(TRACKER);
        // Verbatim-admit-drift: 1,170 live at the integrator
        // tip + this lane's own END row.
        // Re-aim (corr-w25-untyped-rev): +1 corr END row.
        // Re-aim (integrator post-#761): live 1,176 incl.
        // dedup of the stale fix-comp-parser row.
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_193 /* Re-aim integrator post-#771 */,
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        // Verbatim-admit-drift: 1,382 live at the integrator
        // tip + this lane's own END decl.
        // Re-aim (corr-w25-untyped-rev): +1 corr END decl.
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_406 /* Re-aim integrator post-#771 */,
            "pub mod decl census drifted"
        );
        let mut sites = 0usize;
        for e in fs::read_dir(anchor_path(SRC_DIR)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = fs::read_to_string(&p).unwrap();
                sites += t.matches("fn defect_").count();
            }
        }
        // Verbatim-admit-drift: 1,161 live at the integrator
        // tip + this lane's 5 own sites (4 authored defect
        // pins + 1 self-referential census-code mention).
        assert_eq!(sites, 1_296 /* Re-aim integrator post-#776 */, "defect-site census drifted");
        // Cap-scope 8-file census (the audit's set).
        let scope: usize = [
            "kernel/src/cap/capability.rs",
            "kernel/src/cap/cdt.rs",
            "kernel/src/cap/cnode.rs",
            "kernel/src/cap/ipc_test.rs",
            "kernel/src/cap/mod.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/cap/transfer_policy.rs",
            "kernel/src/cap/untyped.rs",
        ]
        .iter()
        .map(|f| loc_wc(f))
        .sum();
        // Re-aim (integrator 2c74ef36f): 19,320 live post
        // F-UR heals (untyped.rs +20 net, space.rs +171-42,
        // mod.rs +3).
        // Re-aim (corr-w25-untyped-rev): 19,361 at this lane's
        // fork (predecessor merges) + 133 lane delta on
        // space.rs (F-UR-REV-1 dynamic window table +
        // F-UR-REV-2 quota arms + F-UR-REV-4 chunked scrub).
        assert_eq!(scope, 19_583 /* Re-aim integrator post-#769: IVRS heal +27 in space.rs */, "cap-scope line census drifted");
    }

    /// kernel/src wc-loc census: total / arch / mm plus the
    /// `.expect(` and `unsafe {` lexical censuses.
    #[test]
    fn rev_kernel_loc_and_lexical_census() {
        let root = repo_root();
        let src = root.join("kernel/src");
        let mut total_loc = 0u64;
        let mut arch_loc = 0u64;
        let mut mm_loc = 0u64;
        let mut text = String::new();
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for e in fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let bytes = fs::read(&p).unwrap();
                    let t = String::from_utf8_lossy(&bytes);
                    let loc = t.matches('\n').count() as u64
                        + u64::from(!t.is_empty() && !t.ends_with('\n'));
                    total_loc += loc;
                    let s = p.to_string_lossy();
                    if s.contains("/arch/") {
                        arch_loc += loc;
                    }
                    if s.contains("/mm/") {
                        mm_loc += loc;
                    }
                    text.push_str(&t);
                    text.push('\n');
                }
            }
        }
        // Verbatim-admit-drift literals at the integrator tip
        // (this lane adds zero kernel/src bytes).
        assert_eq!(text.matches(".expect(").count(), 214 /* Re-aim integrator post-#778 */, ".expect( census");
        assert_eq!(text.matches("unsafe {").count(), 677 /* Re-aim integrator post-#778 */, "unsafe{{ census");
        // Re-aim (corr-w25-untyped-rev): 167,893 at this lane's
        // fork (predecessor merges) + 143 lane loc (space.rs
        // +133 net, main.rs +10) -- live recount.
        assert_eq!(total_loc, 170_131 /* Re-aim integrator post-#778 */, "kernel/src total loc");
        assert_eq!(arch_loc, 20_576 /* Re-aim integrator post-#778 */, "kernel/src/arch loc");
        assert_eq!(mm_loc, 7_274 /* Re-aim integrator post-#771: ftlb heals in mm/ */, "kernel/src/mm loc");
    }

    /// This lane's own bookkeeping: doc shape + ids + ASCII,
    /// END row, lib admits, gitignore negations, and the
    /// records-only own window.
    #[test]
    fn rev_bookkeeping_records_and_scope() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc not US-ASCII");
        assert!(doc.contains("VERDICT:") && doc.contains("REVISE"));
        for id in ["F-UR-REV-1", "F-UR-REV-2", "F-UR-REV-3", "F-UR-REV-4"] {
            assert!(doc.contains(id), "doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        let last = tracker.lines().rfind(|l| l.starts_with("| ")).unwrap_or("");
        assert!(
            last.starts_with("| rev-w25-fix-untyped-retype |") || successor_admits(last),
            "END row does not admit this review lane"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_rev_w25_fix_untyped_retype\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| rev-w25-fix-untyped-retype |\""),
            "ROWS admit absent"
        );
        let last_mod = lib.trim_end().lines().last().unwrap_or("").trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_untyped_retype;" || successor_admits(last_mod),
            "END decl missing"
        );
        // Sorted seats: MODS between fix_loader and
        // fix_vspace_ucv; ROWS between rev-w10-ddenv and
        // rev-w9-native (the rev-* cluster).
        let mods: Vec<&str> = lib
            .lines()
            .filter_map(|l| {
                let t = l.trim();
                t.strip_prefix('"').and_then(|r| r.split('"').next())
            })
            .collect();
        let mi = mods
            .iter()
            .position(|m| *m == "r_rev_w25_fix_untyped_retype")
            .expect("MODS seat");
        // Re-aim (post-#753): r_rev_w25_fix_pci_config sorts in.
        // Re-aim (integrator post-#769): fix_tlb_liveness sorted in between.
        assert_eq!(mods[mi - 1], "r_rev_w25_fix_tlb_liveness");
        assert_eq!(mods[mi + 1], "r_rev_w25_fix_vspace_ucv");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-untyped-retype/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-untyped-retype/**/*.log",
            "!kernel/logs/rev-w25-fix-untyped-retype/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-untyped-retype.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing: {needle}");
        }
        let _ = read_anchor(SIDECAR);
        let _ = read_anchor(AUDIT_DOC);
        let _ = read_anchor(FIX_DOC);
        assert!(read_anchor(SELF_RS).is_ascii(), "pin not US-ASCII");
        // Own frozen window: records only, zero kernel/src.
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        if LANE_HEAD != "PENDING_UNTIL_CONTENT_COMMIT" {
            let own = diff_names(FORK, LANE_HEAD);
            for f in &own {
                let ok = DECLARED.contains(&f.as_str())
                    || f.starts_with("kernel/logs/rev-w25-fix-untyped-retype/");
                assert!(ok, "undeclared surface in lane window: {f}");
            }
            assert!(
                own.iter().all(|f| !f.starts_with("kernel/src/")),
                "lane window touched production: {own:?}"
            );
        }
    }

    // ---- defect_* pins: assert FIXED states, expected-red
    // until a corr leg / integrator heal lands ----

    /// F-UR-REV-1 (n): `KERNEL_OWNED_MMIO` covers only the
    /// two hardcoded IOAPIC/LAPIC windows while the kernel
    /// programs DMAR register bases, the HPET physical
    /// address, and PCI ECAM windows through the direct map
    /// -- a slot-20 foreign untyped over one of those
    /// descriptor-start pages still mints retypeable caps
    /// over kernel-local registers. FIXED: the guard set
    /// covers the dynamic windows or the const/comment
    /// discloses the excluded classes.
    #[test]
    fn defect_n_w25urx_rev1_kernel_mmio_set_incomplete() {
        let space = read_anchor(SPACE_RS);
        let set = window(
            &space,
            "F-UR-6 (w25-fix-untyped-retype): physical windows",
            "];\n",
        );
        let guard = window(
            &space,
            "KERNEL_OWNED_MMIO.iter().any",
            "UntypedMemory::new_foreign(",
        );
        let disclosed_or_covered = [
            "DMAR",
            "ECAM",
            "HPET",
            "dmar",
            "ecam",
            "hpet",
            "DRHD",
            "register_base",
            "physical_address",
            "map_ecam",
            "dynamic",
            "MCFG",
        ]
        .iter()
        .any(|w| set.contains(w) || guard.contains(w));
        assert!(
            disclosed_or_covered,
            "slot-20 guard still covers only IOAPIC/LAPIC with no DMAR/HPET/ECAM coverage or disclosure"
        );
    }

    /// F-UR-REV-2 (n): the F-UR-2 quota binds only the four
    /// 256-entry object tables; Frame/IoMem retypes consume
    /// the shared 12,288-entry `frames` registry under
    /// `_ => 0` / `_ => usize::MAX` wildcards, so the
    /// registry-exhaustion class persists for phys-bearing
    /// types. FIXED: Frame/IoMem land under a quota arm or
    /// the residual bound is disclosed.
    #[test]
    fn defect_n_w25urx_rev2_frames_table_unquota() {
        let space = read_anchor(SPACE_RS);
        let funnel = window(&space, "pub(crate) fn retype_into_slot", "fn abort_retype");
        let live = window(
            funnel,
            "let live_children = match object_type {",
            "let registry_quota",
        );
        let quota = window(
            funnel,
            "let registry_quota = match object_type {",
            "saturating_add",
        );
        let covered = live.contains("CapType::Frame")
            || live.contains("CapType::IoMem")
            || quota.contains("CapType::Frame")
            || quota.contains("CapType::IoMem")
            || quota.contains("MAX_REGISTRY_FRAMES / 4")
            || !quota.contains("_ => usize::MAX");
        assert!(
            covered,
            "Frame/IoMem still bypass the per-untyped registry quota (frames table 12288)"
        );
    }

    /// F-UR-REV-3 (nn): `r_audit_untyped_retype::
    /// defect_state_pins` F-UR-1/F-UR-2 anchors still pin
    /// the pre-heal defective shapes (the scrub sits
    /// upstream of the anchored mint window; the quota adds
    /// lines without deleting pinned consts), so the pins
    /// stay green post-heal and no longer witness a defect.
    /// FIXED: the audit pin carries a `Re-aim` tag naming
    /// this merge or anchors the healed shapes.
    #[test]
    fn defect_nn_w25urx_rev3_audit_anchor_stale() {
        let audit = read_anchor(AUDIT_PIN);
        let reaimed = audit.contains("Re-aim (w25-fix-untyped-retype")
            || audit.contains("Re-aim (merge-fix-w25-untyped-retype")
            || audit.contains("Re-aim (integrator")
            || audit.contains("write_bytes(frame_ptr, 0, total_size")
            || audit.contains("untyped registry-object quota");
        assert!(
            reaimed,
            "audit pin F-UR-1/2 anchors still witness pre-heal shapes, un-aimed"
        );
    }

    /// F-UR-REV-4 (nn): the F-UR-1 scrub memsets up to
    /// 1 GiB inside `retype_into_slot` under the single
    /// CAP_SPACE lock -- one Frame retype stalls every cap
    /// operation for the memset duration, and neither the
    /// comment nor the fix doc accounts for that bound.
    /// FIXED: the scrub is chunked/yielded, or the
    /// under-lock bound is disclosed.
    #[test]
    fn defect_nn_w25urx_rev4_scrub_under_global_lock() {
        let space = read_anchor(SPACE_RS);
        let arm = window(
            &space,
            "F-UR-1 (w25-fix-untyped-retype): a Frame cap hands",
            "created_cap_rights",
        );
        let fix = read_anchor(FIX_DOC);
        let accounted = arm.contains("chunk")
            || arm.contains("yield")
            || arm.contains("CAP_SPACE")
            || fix.contains("CAP_SPACE lock")
            || fix.contains("under the global lock")
            || fix.contains("memset bound");
        assert!(
            accounted,
            "the F-UR-1 scrub's under-CAP_SPACE-lock bound (up to 1 GiB memset) is unaccounted"
        );
    }
}
