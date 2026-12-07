//! A-D1-6 — SharedFrame nested window delegation (the second named
//! out-of-scope item of A-D1-1): `SYS_SHAREDFRAME_DERIVE`'s source
//! cptr admits a GRANT-held `SharedFrame` cap beside `GuestMemory` —
//! a window delegates a sub-window to its own delegatee. The child
//! span is confined inside the parent's `[gpa_base, gpa_end)`,
//! re-binds the parent's bound gmem verbatim (generation-exact — a
//! recycled bound gmem refuses even while the parent window stays
//! live), re-checks that gmem's CURRENT committed guest-RAM coverage,
//! and hangs its CDT edge off the parent window cap: revocation
//! cascades gmem → window → nested window, and the child's rights are
//! the same A-19-4 child mask over the parent's rights — a non-GRANT
//! window cannot delegate. Wire shape unchanged: same registers, same
//! RAX = 0 / MAX; a GuestMemory source ⇒ A-D1-1 semantics verbatim.
//! True L2-guest gmem (a window over memory owned by a nested VM) and
//! EPT/NPT-side shadow sharing stay deferred — named honestly in the
//! lane doc + amendment.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; CDT edges live in the
//! model `CDT` the same way production walks them.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, GmemMapping, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_NESTED.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w5-sharedframe-nested.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    /// One 4 KiB-aligned gmem span: pages 0..8 committed at GPA_BASE
    /// with hpa_base on a live 4 KiB frame — page 0 resolves to a
    /// live frame base so a window page is installable.
    const GPA_BASE: u64 = 0x4000_0000;
    const F4K_SLOT: usize = 1;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const VA_CHILD: u64 = 0x0000_0100_0000;
    const VA_PARENT: u64 = 0x0000_0200_0000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        // The model TRANSLATIONS/vspace registry is kernel-global —
        // flush it so a sibling test's committed installs don't leak
        // across fixtures.
        vmm::reset_vspaces();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// A cap installed in a root slot is named `slot << 6` — the same
    /// encoding the domain/door tests use for root-resident caps.
    const fn root_cptr(slot: u64) -> u64 {
        slot << 6
    }

    /// Vm + vCPU + derived GuestMemory through the production cap path
    /// (r30_6 layout): authority 4, vm 5, vcpu 7, gmem 8.
    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    /// Commit the fixture's 8-page interval: page 0's hpa is a live
    /// 4 KiB frame's base so the map leg installs through it; pages
    /// 1..8 run past any frame (derive-side coverage only needs the
    /// non-UC interval).
    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_id: u64) -> u64 {
        let f = space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB backing frame");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_BASE, PhysAddr::new(F4K_PHYS), 8, PERMS_RW)
            .expect("8-page commit");
        f
    }

    /// Replace a gmem's committed intervals wholesale — models a
    /// post-derive interval-table mutation (the window re-resolves
    /// against the CURRENT table by design).
    fn rebuild_intervals(space: &mut CapabilitySpace, gmem_id: u64, ivs: &[GmemMapping]) {
        let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
        gmem.mappings.clear();
        for iv in ivs {
            gmem.mappings
                .push(*iv)
                .map_err(|_| "interval capacity")
                .unwrap();
        }
    }

    fn iv(gpa_base: u64, hpa_base: u64, len_pages: u32, uc: bool) -> GmemMapping {
        GmemMapping {
            gpa_base,
            hpa_base,
            len_pages,
            granule_bits: 12,
            perms: PERMS_RW,
            uc,
        }
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// (a) TRACK-U `| ` census. Re-aim (s06/mem): the historical prose
    /// said 483 rows while the pin already asserted `>= 625` -- the
    /// tracker is at 1,307 rows at the S06 tip. The assertion is a
    /// lower bound by convention (rows-through-lane; later END rows
    /// append), so it stays green without re-pinning a moving count.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-sharedframe-nested): +1 corr END row */ /* Re-aim (rev-w5-sharedframe-nested): +1 END row */ /* Re-aim (w5-sharedframe-nested): +1 END row over the 480-row base */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
        /* heal (w25-heal-derived, r_w5_sharedframe_nested::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w5-sharedframe-nested |") || successor_admits(last_row));
    }

    /// (b) A GRANT-held window is a legal derive source: the child
    /// cap is a SharedFrame bound to the PARENT's gmem verbatim —
    /// same `(id, generation)` handle — and its span lies inside the
    /// parent's. A window chain three deep keeps the same binding.
    #[test]
    fn nested_derive_mints_subwindow_rebound_to_parent_gmem() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        let gmem_handle = space
            .test_handle_for(CapType::GuestMemory, gmem_id)
            .expect("live gmem handle");

        // W1: the A-D1-1 gmem-source window over the full span.
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive parent window");
        let w1_cap = space.test_slot_cap(root, 9).expect("W1 cap");
        let w1_id = w1_cap.object_ref;
        let w1 = space.sharedframe_object(w1_id).expect("W1 object");
        assert_eq!(w1.gmem_handle().id, gmem_handle.id);
        assert_eq!(w1.gmem_handle().generation, gmem_handle.generation);
        assert_eq!(w1.gpa_base(), GPA_BASE);
        assert_eq!(w1.len_pages(), 8);

        // W2: nested derive — window as source. Interior sub-window.
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE + 2 * 4096, 4)
            .expect("derive nested window");
        let w2_cap = space.test_slot_cap(root, 10).expect("W2 cap");
        assert_eq!(w2_cap.cap_type, CapType::SharedFrame);
        let w2_id = w2_cap.object_ref;
        let w2 = space.sharedframe_object(w2_id).expect("W2 object");
        assert_eq!(w2.gmem_handle().id, gmem_handle.id);
        assert_eq!(w2.gmem_handle().generation, gmem_handle.generation);
        assert_eq!(w2.gpa_base(), GPA_BASE + 2 * 4096);
        assert_eq!(w2.len_pages(), 4);
        assert_eq!(w2.gpa_end(), GPA_BASE + 6 * 4096);

        // The child inherits the A-19-4 child mask over the parent's
        // rights — a GRANT-held parent keeps delegation authority.
        assert!(w2_cap.has_right(CapRights::GRANT));
        assert!(w2_cap.has_right(CapRights::READ));
        assert!(w2_cap.has_right(CapRights::WRITE));

        // W3: one more hop — the chain stays confined and re-bound.
        space
            .sharedframe_derive(root_h, root_cptr(10), 0, 11, GPA_BASE + 3 * 4096, 2)
            .expect("derive grandchild window");
        let w3_id = space.test_slot_cap(root, 11).expect("W3 cap").object_ref;
        let w3 = space.sharedframe_object(w3_id).expect("W3 object");
        assert_eq!(w3.gmem_handle().id, gmem_handle.id);
        assert_eq!(w3.gpa_base(), GPA_BASE + 3 * 4096);
        assert_eq!(w3.gpa_end(), GPA_BASE + 5 * 4096);
    }

    /// (b) Delegation narrows, never widens: a child window escaping
    /// its parent's span refuses either side; the full parent span and
    /// an interior span both admit.
    #[test]
    fn nested_derive_confines_child_inside_parent_span() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE + 4096, 6)
            .expect("derive parent window");

        // Below the parent's base.
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1),
            Err(VmmError::InvalidMapping(_))
        ));
        // Past the parent's end — tail crosses gpa_end.
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE + 5 * 4096, 3),
            Err(VmmError::InvalidMapping(_))
        ));
        // Boundary-equal: the whole parent span re-delegated.
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE + 4096, 6)
            .expect("full-span child");
        // Interior child inside that child.
        space
            .sharedframe_derive(root_h, root_cptr(10), 0, 11, GPA_BASE + 2 * 4096, 2)
            .expect("interior grandchild");

        // The parent's own bounds still apply to a GuestMemory source:
        // len 0 refuses on either leg.
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(9), 0, 12, GPA_BASE + 4096, 0),
            Err(VmmError::InvalidArgument(_))
        ));
    }

    /// (b) A window cap WITHOUT GRANT cannot delegate — the source
    /// gate is the same authority shape A-D1-1 put on the gmem leg.
    /// A SharedFrame cap naming a freed window is stale and refuses.
    #[test]
    fn nested_derive_gates_source_rights_and_liveness() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive parent window");
        let w1_cap = space.test_slot_cap(root, 9).expect("W1 cap");
        let w1_handle = space
            .test_handle_for(CapType::SharedFrame, w1_cap.object_ref)
            .expect("W1 handle");

        // Mint a READ-only copy of the window — no GRANT, so it is not
        // a derive source.
        space
            .test_mint_cap(root, root_cptr(9), 0, 14, CapRights::READ, 0)
            .expect("mint reduced window cap");
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(14), 0, 15, GPA_BASE, 1),
            Err(VmmError::CapSpace(_))
        ));

        // Free the window object — the destroy cascade sweeps its
        // caps, so the slot dies with it and nested derive refuses
        // the dead source with its own typed verdict (a source miss
        // is a cap-space miss, not a gmem miss).
        assert!(space.test_free_sharedframe(w1_handle));
        let stale = space.sharedframe_derive(root_h, root_cptr(9), 0, 15, GPA_BASE, 1);
        assert!(
            matches!(stale, Err(VmmError::CapSpace(_))),
            "dead-source derive returned {stale:?}"
        );
    }

    /// (b) The child re-checks the bound gmem's CURRENT committed
    /// coverage — a post-derive hole inside the parent's span refuses
    /// the nested window even though the confinement gate passes.
    #[test]
    fn nested_derive_rechecks_current_gmem_coverage() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive parent window");

        // Punch a hole at page 4: committed [0..4) and [5..8).
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_BASE, F4K_PHYS, 4, false),
                iv(GPA_BASE + 5 * 4096, F4K_PHYS + 5 * 4096, 3, false),
            ],
        );
        assert!(matches!(
            space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE + 4 * 4096, 1),
            Err(VmmError::InvalidMapping(_))
        ));
        // A committed sub-range still admits.
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 2)
            .expect("covered child");
    }

    /// (b) The bound-gmem re-check is load-bearing on BOTH arms: the
    /// parent window outlives its bound gmem when the Vm/gmem/vCPU
    /// caps are lifted (without revoke) and the orphan sweep frees
    /// the unreferenced object — derive then refuses `GmemNotFound`;
    /// a slot-recycling second `vm_create` bumps the generation and
    /// the generation-mismatched arm refuses the same way.
    #[test]
    fn bound_gmem_death_under_live_parent_refuses_derive() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        space
            .vm_derive_gmem(root_h, dest_cptr(5), 0, 7)
            .expect("root-resident gmem");
        let gmem_id = space.test_slot_cap(root, 7).unwrap().object_ref;
        let gmem_handle = space
            .test_handle_for(CapType::GuestMemory, gmem_id)
            .expect("live gmem handle");
        backed_gmem(&mut space, root, gmem_id);
        space
            .sharedframe_derive(root_h, root_cptr(7), 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        let w1_id = space.test_slot_cap(root, 9).expect("W1 cap").object_ref;

        // `cnode.remove` lifts the caps without a revoke — the removed
        // caps' CDT nodes stay valid, so W1's edge (child of the gmem
        // cap's node) keeps the window usable while the gmem becomes
        // unreferenced orphan work.
        space.test_remove_cap(root, 7);
        space.test_remove_cap(destination, 8);
        space.test_remove_cap(destination, 5);
        space.test_remove_cap(destination, 7);
        CapabilitySpace::test_set_orphan_work_pending(true);
        let mut freed = false;
        for _ in 0..8 {
            space.drain_pending_reclaim_for();
            if space.gmem_object(gmem_id).is_none() {
                freed = true;
                break;
            }
        }
        assert!(freed, "orphan sweep must free the unreferenced gmem");

        // The parent window is still a live cap naming a live object —
        // only its bound gmem died under it.
        assert!(space.test_slot_cap(root, 9).is_some(), "W1 cap died");
        assert!(space.sharedframe_object(w1_id).is_some(), "W1 object died");
        assert!(
            matches!(
                space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1),
                Err(VmmError::GmemNotFound)
            ),
            "derive off a window whose bound gmem is dead must refuse GmemNotFound"
        );

        // Recycle the slot: a second vm family re-derives gmem into the
        // same registry slot with a bumped generation — the window's
        // verbatim handle now mismatches generation and still refuses.
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("second vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("second gmem");
        let gmem_id2 = space.test_slot_cap(destination, 8).unwrap().object_ref;
        assert_eq!(gmem_id2, gmem_id, "registry slot must recycle");
        let handle2 = space
            .test_handle_for(CapType::GuestMemory, gmem_id2)
            .expect("second gmem handle");
        assert_ne!(
            handle2.generation, gmem_handle.generation,
            "recycled occupant must carry a bumped generation"
        );
        assert!(
            matches!(
                space.sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1),
                Err(VmmError::GmemNotFound)
            ),
            "generation-mismatched bound gmem must refuse GmemNotFound"
        );
    }

    /// (b) The child's CDT edge hangs off the parent window cap —
    /// revoking the parent sweeps the whole nested chain while the
    /// bound gmem cap stays live; revoking the gmem cap sweeps the
    /// entire gmem → window → nested chain.
    #[test]
    fn revocation_cascades_window_to_nested_windows() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);

        // W1 root 9 → W2 root 10 → W3 root 11.
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 6)
            .expect("derive W2");
        space
            .sharedframe_derive(root_h, root_cptr(10), 0, 11, GPA_BASE, 4)
            .expect("derive W3");

        // Revoke the parent window cap — the whole descendant chain
        // is swept; the gmem cap is untouched.
        space.test_revoke_cap(root, 9).expect("revoke W1");
        assert!(
            space.test_slot_cap(root, 10).is_none(),
            "W2 survived W1's revoke"
        );
        assert!(
            space.test_slot_cap(root, 11).is_none(),
            "W3 survived W1's revoke"
        );
        let gmem_cap = space
            .test_slot_cap(destination, 8)
            .expect("gmem cap must stay live");
        assert!(CapabilitySpace::test_cap_edge_valid(&gmem_cap));
        // Any cap minted off the revoked window is unusable as a source.
        assert!(space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 1)
            .is_err());
    }

    /// (b) Bound-gmem revocation sweeps window AND nested window —
    /// the honest cascade the interval model gives without new doors.
    #[test]
    fn bound_gmem_revocation_sweeps_whole_window_chain() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);

        // Derive a second gmem cap straight into a root slot so the
        // real revoke path applies, back it, then derive W1 → W2 off it.
        space
            .vm_derive_gmem(root_h, dest_cptr(5), 0, 7)
            .expect("root-resident gmem");
        let root_gmem = space.test_slot_cap(root, 7).unwrap().object_ref;
        backed_gmem(&mut space, root, root_gmem);
        space
            .sharedframe_derive(root_h, root_cptr(7), 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 4)
            .expect("derive W2");

        space.test_revoke_cap(root, 7).expect("revoke gmem cap");
        assert!(
            space.test_slot_cap(root, 9).is_none(),
            "W1 survived gmem revoke"
        );
        assert!(
            space.test_slot_cap(root, 10).is_none(),
            "W2 survived gmem revoke"
        );
    }

    /// (b) A nested window drives the ordinary map/unmap doors against
    /// the re-bound gmem — the install lands the PTE + paired records
    /// exactly like a first-level window.
    #[test]
    fn nested_window_installs_through_bound_gmem() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 0, 9, GPA_BASE, 8)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, root_cptr(9), 0, 10, GPA_BASE, 4)
            .expect("derive W2");
        let w2_id = space.test_slot_cap(root, 10).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Child window page 0 resolves GPA_BASE → the live frame base.
        let hpa = space
            .sharedframe_map(
                root_h,
                root_cptr(10),
                PhysAddr::new(VSPACE_ROOT),
                VA_CHILD,
                0,
                0,
            )
            .expect("nested window install");
        assert_eq!(hpa, F4K_PHYS);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_CHILD)),
            Some(PhysAddr::new(F4K_PHYS))
        );
        assert_eq!(space.test_sharedframe_install_count(w2_id), 1);

        // The parent window installs the same page at its own vaddr —
        // sibling windows over one gmem coexist.
        let hpa = space
            .sharedframe_map(
                root_h,
                root_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_PARENT,
                0,
                0,
            )
            .expect("parent window install");
        assert_eq!(hpa, F4K_PHYS);

        // Unmap sweeps the child's install.
        space
            .sharedframe_unmap(root_h, root_cptr(10))
            .expect("nested unmap");
        assert_eq!(space.test_sharedframe_install_count(w2_id), 0);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_CHILD)),
            None
        );
    }

    /// (c) Source-shape pins: the dual-admit source gate, the parent
    /// re-binding + confinement consult, the uniform bound-gmem
    /// liveness consult, the CDT edge off the source cap, the child
    /// rights mask, both ABI twins, the dispatch arm's unchanged wire
    /// shape, and the libveridian wrapper rename.
    #[test]
    fn mechanism_source_shapes() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "matches!(src_cap.cap_type,CapType::GuestMemory|CapType::SharedFrame)",
            "shared-framederiverequiresaGuestMemoryorSharedFramecapwithGRANT",
            "cap_names_live_object(&src_cap)",
            "parent.gmem_handle()",
            "Some((parent.gpa_base(),parent.gpa_end()))",
            "nestedshared-framewindowescapestheparentwindow'sspan",
            "derive_cdt_node(src_cap.cdt_node,src_cap.cdt_gen)",
            "created_cap_rights(CapType::SharedFrame,src_cap.rights)",
        ] {
            assert!(flat_space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        // The confinement gate precedes the committed-coverage loop.
        let confine = pos(
            &flat_space,
            "nestedshared-framewindowescapestheparentwindow'sspan",
        );
        let coverage = pos(
            &flat_space,
            "shared-framewindowisnotcoveredbycommittedguestmemory", /* Re-aim (merge-w5-sharedframe-uc-iomem): A-D1-7 class-blind message */
        );
        assert!(
            confine < coverage,
            "confinement must gate before coverage (out-of-span is a \
             delegation violation, not a hole)"
        );
        let abi = read_anchor(ABI_RS);
        for needle in ["pub const SYS_SHAREDFRAME_DERIVE: u64 = 81;", "A-D1-6"] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_DERIVE: u64 = 81;",
            "gmem/sf_cptr",
            "A-D1-6",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        // The dispatch arm keeps its wire shape — same six args to
        // sharedframe_derive; no DERIVE2 arm appeared.
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        assert!(
            flat_mod.contains(
                "space.sharedframe_derive(caller_root,frame.rdi,frame.rsi,frame.rdxasusize,frame.r10,frame.r9,)"
            ),
            "the DERIVE arm's wire shape drifted"
        );
        assert!(
            !flat_mod.contains("SYS_SHAREDFRAME_DERIVE2"),
            "a DERIVE2 arm appeared — the extension kept row 81"
        );
        let lv = read_anchor(LIBVERIDIAN_RS);
        for needle in ["pub fn sharedframe_derive(", "src_cptr"] {
            assert!(lv.contains(needle), "libveridian lost `{needle}`");
        }
    }

    /// (c) A-D1-6 amendment record + manifest drift coverage + the
    /// freeze doc's §13 row. Arms/members census is unchanged — the
    /// field-value extension on served row 81 is not a new dispatch
    /// member.
    #[test]
    fn amendment_record_and_manifest() {
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-6",
            "RECORDED",
            "## Surface touched",
            "## Referenced rows",
            "SYS_SHAREDFRAME_DERIVE",
            "## Out of scope",
            "ADR-0002",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let freeze = read_anchor(FREEZE_MD);
        let f = flat(&freeze);
        for needle in ["w5-sharedframe-nested(A-D1-6", "feat/w5-sharedframe-nested"] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        let m = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_DERIVE: u64 = 81",
            "A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md",
            "arms = 82",
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        // R0_E1's deferred ledger re-scoped: nested-window delegation
        // landed; EPT/NPT-side shadow sharing + L2 gmem stay deferred.
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-6"), "R0_E1 missing A-D1-6");
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, sidecar
    /// fields, lane doc.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w5-sharedframe-nested |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w5_sharedframe_nested;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w5-sharedframe-nested", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-6", "SharedFrame", "Out of scope", "host-model"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
