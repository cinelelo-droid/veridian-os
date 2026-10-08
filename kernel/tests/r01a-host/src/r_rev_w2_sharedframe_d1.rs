//! Independent review pins for `w2-sharedframe-d1` @bc0e1fab (PR #33)
//! — a hostile pass over the A-D1-1 SharedFrame delegated-window
//! slice: CapType::SharedFrame=12 activation, SYS_SHAREDFRAME_{DERIVE,
//! MAP,UNMAP} (81–83), GPA-scoped coverage, CDT ancestry, EXECUTE
//! funnel, the IPC REVOKE-lift, and the reclaim/sweep arms.
//! Verified-good pins re-derive each claim at source level (both ABI
//! twins, the dispatch arms, the registry plumbing, the in-code IPC
//! gate) plus the §8 amendment + manifest rebake. Three `defect_*`
//! pins assert the FIXED shapes of the residual findings —
//! F-W2-sharedframe-d1-1 (derive accepts a stale GuestMemory cap —
//! no `cap_names_live_object` gate where `sharedframe_map` has one),
//! F-W2-sharedframe-d1-2 (derive allocates the registry object BEFORE
//! the CDT edge derive — a derive failure strands the object until the
//! orphan sweep) and F-W2-sharedframe-d1-3 (`DestroyCspaceReport` has
//! no `shared_frames_freed` counter — frees are events-only) — and
//! stay red on this head until correctives land.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const ABI_KERNEL: &str = "kernel/src/syscall/abi.rs";
    const ABI_SHARED: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md";
    const LANE_DOC: &str = "docs/tracku/W2_SHAREDFRAME_D1.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w2-sharedframe-d1.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w2_sharedframe_d1.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W2_SHAREDFRAME_D1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w2-sharedframe-d1.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — the established
    /// a-evid-corr terminator (a bare next-line slicer over-runs
    /// `pub fn`/`pub(crate) fn` successors).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src
            .find(sig)
            .unwrap_or_else(|| panic!("{sig} missing from space.rs"));
        let tail = &src[start..];
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The claimed ABI rows exist on BOTH twins with the claimed
    /// discriminant values, and the dispatch arms + libveridian
    /// wrappers are real code (not just doc rows).
    #[test]
    fn abi_rows_dispatch_and_wrappers_verified() {
        let ka = read_anchor(ABI_KERNEL);
        let sa = read_anchor(ABI_SHARED);
        for needle in [
            "SYS_SHAREDFRAME_DERIVE: u64 = 81",
            "SYS_SHAREDFRAME_MAP: u64 = 82",
            "SYS_SHAREDFRAME_UNMAP: u64 = 83",
        ] {
            assert!(ka.contains(needle), "kernel abi lost {needle}");
            assert!(sa.contains(needle), "shared abi lost {needle}");
        }
        let m = read_anchor(SYSCALL_MOD);
        for needle in [
            "SYS_SHAREDFRAME_DERIVE",
            "SYS_SHAREDFRAME_MAP",
            "SYS_SHAREDFRAME_UNMAP",
            "space.sharedframe_derive(",
            "space.sharedframe_map(",
            "space.sharedframe_unmap(",
        ] {
            assert!(m.contains(needle), "dispatch lost {needle}");
        }
        let lv = read_anchor(LIBVERIDIAN);
        for needle in [
            "pub fn sharedframe_derive",
            "pub fn sharedframe_map",
            "pub fn sharedframe_unmap",
        ] {
            assert!(lv.contains(needle), "libveridian lost {needle}");
        }
    }

    /// CapType::SharedFrame = 12 is genuinely activated — registry-
    /// backed, family R|W|G|V, EXECUTE absent from the family (the
    /// insert funnel refuses it for every derived cap).
    #[test]
    fn cap_type_activation_and_family_verified() {
        let c = read_anchor(CAPABILITY);
        for needle in [
            "SharedFrame = 12",
            "SHARED_FRAME_FAMILY",
            "TableId::SharedFrame",
            "is_shared_frame",
        ] {
            assert!(c.contains(needle), "capability.rs lost {needle}");
        }
        // The family const's own definition names exactly R|W|G|V.
        let fam_line = c
            .lines()
            .find(|line| {
                line.contains("Self::READ.0 | Self::WRITE.0 | Self::GRANT.0 | Self::REVOKE.0")
            })
            .expect("SHARED_FRAME_FAMILY definition lost");
        assert!(
            !fam_line.contains("EXECUTE"),
            "SHARED_FRAME_FAMILY gained EXECUTE"
        );
        // Registry plumbing: alloc/map/unmap surfaces + census constants.
        let s = read_anchor(SPACE);
        for needle in [
            "MAX_REGISTRY_SHARED_FRAMES",
            "SHAREDFRAME_MAX_PAGES",
            "MAX_SHARED_INSTALLS",
            "fn alloc_sharedframe",
            "fn sharedframe_derive",
            "fn sharedframe_map",
            "fn sharedframe_unmap",
            "fn sweep_shared_installs",
            "fn free_sharedframe",
        ] {
            assert!(s.contains(needle), "space.rs lost {needle}");
        }
    }

    /// EXECUTE is refused at three independent layers — the family mask
    /// (insert_cap_slot funnel can never mint it), the map door refuses
    /// FRAME_MAP_EXEC outright, and every installed PTE carries
    /// NO_EXECUTE unconditionally.
    #[test]
    fn execute_funnel_is_layered_and_real() {
        let s = read_anchor(SPACE);
        let map = fn_body(&s, "fn sharedframe_map(");
        for needle in [
            "FRAME_MAP_EXEC",
            "shared-frame installs are never executable",
            "PageFlags::NO_EXECUTE",
        ] {
            assert!(map.contains(needle), "map door lost {needle}");
        }
        assert!(
            !read_anchor(CAPABILITY).contains("SHARED_FRAME_FAMILY = CapRights::EXECUTE"),
            "family gained EXECUTE"
        );
    }

    /// The IPC lift is ENFORCED code, not a comment: the foreign-owner
    /// delivery arm for SharedFrame sits inside `deposit_ipc_caps_leg`
    /// and refuses the deposit when the cap lacks REVOKE.
    #[test]
    fn ipc_revoke_lift_enforced_in_code() {
        let s = read_anchor(SPACE);
        let leg = fn_body(
            &s,
            /* Re-aim (ipc-fase1): leg split — FreeScan delegator + plan_leg holds all gates */
            "fn deposit_ipc_caps_plan_leg(",
        );
        assert!(
            leg.contains("CapType::SharedFrame")
                && leg.contains("SharedFrame IPC transfer across CSpaces requires REVOKE"),
            "IPC leg lost the enforced REVOKE gate"
        );
        // The gate must refuse on `!has_right(REVOKE)`, i.e. be a real
        // conditional Err arm — not an unconditional or dead line.
        assert!(
            leg.contains("!cap.has_right(CapRights::REVOKE)"),
            "IPC leg lost the REVOKE condition"
        );
    }

    /// Revocation/reclaim plumbing: CDT-scoped object arm, live-object
    /// arm, orphan-sweep arm, residual rank-5 destroy arm, vspace
    /// consult discipline inside the sweep.
    #[test]
    fn revocation_and_reclaim_arms_wired() {
        let s = read_anchor(SPACE);
        for needle in [
            "CapType::SharedFrame => self.free_sharedframe",
            "VSpaceRegistration::Registered",
            "VSpaceRegistration::Destroyed",
            "VSpaceRegistration::NeverRegistered",
        ] {
            assert!(s.contains(needle), "space.rs lost {needle}");
        }
        let is_cdt = fn_body(&s, "fn is_cdt_scoped_object");
        assert!(
            is_cdt.contains("CapType::SharedFrame"),
            "is_cdt_scoped_object missing SharedFrame arm"
        );
        let live = fn_body(&s, "fn cap_names_live_object");
        assert!(
            live.contains("TableId::SharedFrame"),
            "cap_names_live_object missing SharedFrame arm"
        );
    }

    /// GPA scoping holds at both doors: derive demands per-page
    /// committed non-UC coverage of the whole window; map re-resolves
    /// through the CURRENT interval table and demands the resolved HPA
    /// be the phys_base of a live 4KiB frame — a stale/dead backing
    /// can never produce an install.
    #[test]
    fn gpa_scoping_and_backing_resolution_verified() {
        let s = read_anchor(SPACE);
        let derive = fn_body(&s, "fn sharedframe_derive(");
        for needle in [
            "covers_gpa",
            "shared-frame window is not covered by committed guest memory", /* Re-aim (merge-w4-bzimage-consumer): wording at merged tip */
            "gpa_range_within_limit",
        ] {
            assert!(derive.contains(needle), "derive lost {needle}");
        }
        let map = fn_body(&s, "fn sharedframe_map(");
        for needle in [
            "slot_matches_handle(CapType::GuestMemory",
            "iv.uc",
            "phys_base()",
            "has_mapping_capacity",
            "has_install_capacity",
        ] {
            assert!(map.contains(needle), "map lost {needle}");
        }
        let unmap = fn_body(&s, "fn sharedframe_unmap(");
        for needle in [
            "CapRights::WRITE",
            "CapRights::REVOKE",
            "sweep_shared_installs",
        ] {
            assert!(unmap.contains(needle), "unmap lost {needle}");
        }
    }

    /// §8 amendment completeness: A-D1-1 record present with the
    /// semantics sections, manifest carries the rebaked rows +
    /// decisions hash, freeze doc + R0_E1 re-aimed.
    #[test]
    fn amendment_and_manifest_rebake_verified() {
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-1",
            "RECORDED",
            "SharedFrame",
            "freeze_manifest.py --amend",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let f = flat(&read_anchor(FREEZE_MD));
        for needle in ["w2-sharedframe-d1", "A-D1-1"] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        let m = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_DERIVE: u64 = 81",
            "SYS_SHAREDFRAME_MAP: u64 = 82",
            "SYS_SHAREDFRAME_UNMAP: u64 = 83",
            "A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md",
            "arms = 81", /* Re-aim (merge-w2-sharedframe-d1+sregs): sregs 78 + 3 sharedframe arms */
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-1"), "R0_E1 missing A-D1-1");
    }

    /// The lane landed every convention: pin file, lib.rs END decl,
    /// TRACK-U END row, sidecar fields, named lane doc — and the
    /// doc's evidence class stays host-model-only (no hardware claim).
    #[test]
    fn lane_conventions_landed() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w2_sharedframe_d1;"));
        read_anchor(LANE_PIN);
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w2-sharedframe-d1 |"))
            .expect("lane row missing");
        assert!(row.contains("`feat/w2-sharedframe-d1`"));
        assert!(row.contains("W2_SHAREDFRAME_D1.md"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-1", "SharedFrame", "host-model", "Out of scope"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w2-sharedframe-d1", "GATES:"] {
            assert!(sidecar.contains(needle), "lane sidecar lost {needle}");
        }
    }

    /// F-W2-sharedframe-d1-1 (m, expected-red): `sharedframe_derive`
    /// gates on `lookup_slot_cap` + `require_valid_cdt` but never
    /// `cap_names_live_object(&gmem_cap)` — a stale GuestMemory cap
    /// (slot recycled under it) slips the door: the coverage loop
    /// consults the NEW object's intervals while the window binds the
    /// cap's dead generation, minting a live cap on a permanently
    /// inert object (every map refuses at
    /// `slot_matches_handle(GuestMemory, …)`) that holds a registry
    /// slot until the cap is deleted. `sharedframe_map` carries the
    /// gate at its own door — the asymmetry is the defect. Fixed
    /// shape: `cap_names_live_object` invoked inside
    /// `sharedframe_derive`'s body.
    #[test]
    fn defect_m_w2sf1_derive_skips_live_object_gate() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_derive(");
        assert!(
            body.contains("cap_names_live_object"),
            "F-W2-sharedframe-d1-1: sharedframe_derive still accepts a \
             stale GuestMemory cap — no live-object gate"
        );
    }

    /// F-W2-sharedframe-d1-2 (m, expected-red): `sharedframe_derive`
    /// stamps the registry object (`alloc_sharedframe`) BEFORE deriving
    /// the CDT child edge (`derive_cdt_node`) — a derive failure (CDT
    /// capacity, or the parent revoked in the TOCTOU window that
    /// `derive_cdt_node` itself re-checks under the CDT lock) returns
    /// Err leaving an unreferenced SharedFrameObject the orphan sweep
    /// must collect — a needless bounded leak vs the door's own
    /// refuse-before-commit discipline. Fixed shape: the CDT edge is
    /// derived BEFORE the registry slot is stamped (derive textually
    /// precedes alloc inside the body).
    #[test]
    fn defect_m_w2sf2_derive_allocates_before_cdt_edge() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_derive(");
        let alloc = body.find("alloc_sharedframe").expect("alloc call missing");
        let edge = body
            .find("derive_cdt_node")
            .expect("cdt edge derive missing");
        assert!(
            edge < alloc,
            "F-W2-sharedframe-d1-2: registry object still allocated \
             before the CDT edge — derive failure leaks the object"
        );
    }

    /// F-W2-sharedframe-d1-3 (n, expected-red): `DestroyCspaceReport`
    /// carries typed counters for every registry family (cnodes,
    /// untypeds, endpoints, notifications, tcbs, frames, vcpus_freed,
    /// vms_freed, gmems_freed, dma_domains_freed, iomems) — every
    /// family EXCEPT SharedFrame, whose frees are visible only in
    /// `report.events`. Fixed shape: a `shared_frames_freed` field on
    /// the report and a bump inside `free_sharedframe`.
    #[test]
    fn defect_n_w2sf3_no_sharedframes_freed_counter() {
        let s = read_anchor(SPACE);
        assert!(
            s.contains("shared_frames_freed"),
            "F-W2-sharedframe-d1-3: DestroyCspaceReport still has no \
             shared_frames_freed counter — frees are events-only"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w2_sharedframe_d1;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w2-sharedframe-d1 |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w2-sharedframe-d1 |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W2-sharedframe-d1-1",
            "F-W2-sharedframe-d1-2",
            "F-W2-sharedframe-d1-3",
            "0c/0M/2m/1n",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w2-sharedframe-d1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): merged ledger */
            /* +1 END row over the lane head's 452 */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_rev_w2_sharedframe_d1::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let _ = repo_root();
    }
}
