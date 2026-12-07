//! A-D1-3 — `SYS_SHAREDFRAME_DMA_BIND` (row 79, armed off the kept
//! `SYS_DEVICE_RESERVED_79` alias). A SharedFrame window bound into a
//! `DmaDomain` makes every `SYS_SHAREDFRAME_MAP` commit also plant a
//! domain-side `DmaMapping` (iova = the installed page's GPA, R|W)
//! plus the paired `dma_ref_count` bump — the window's installs become
//! DMA-visible under the domain's claim ledger. The window's unmap /
//! destroy cascades release exactly the rows they planted
//! (`drop_shared_dma_record`), generation-exact.
//!
//! Door discipline: the caller must hold the SharedFrame cap with
//! WRITE AND the DmaDomain cap with WRITE (A16-D-5 — GRANT alone is
//! never sufficient to mutate a domain). Binding precedes installation
//! (a window with live installs refuses). The binding is sticky on the
//! object — same-domain re-bind is idempotent, a different LIVE domain
//! refuses, and a dead/recycled domain leaves a stale binding a later
//! bind may replace.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records translations without PTE flag bits.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-3-SHAREDFRAME-DMA-BIND.md";
    const LANE_DOC: &str = "docs/tracku/W3_SHAREDFRAME_DMA_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w3-sharedframe-dma-bind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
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

    /// Vm + vCPU + derived GuestMemory through the production cap path
    /// (r30_6 layout): authority 4, vm 5, vcpu 7, gmem 8. The VmHosting
    /// authority cap doubles as the `SYS_DMA_DOMAIN_CREATE` source.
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

    /// A backed gmem: one 4 KiB frame in `root` slot `FRAME_SLOT`,
    /// committed at `GPA_BASE` — the SharedFrame window's coverage.
    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let frame_id = space
            .test_create_frame(root, FRAME_SLOT)
            .expect("backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                FRAME_SLOT as u64,
                GPA_BASE,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit");
        frame_id
    }

    /// Derive a 1-page window over the backed gmem into `destination`
    /// slot `slot`; returns (window id, window cptr).
    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, GPA_BASE, 1)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    /// Mint a DmaDomain through the production door into `destination`
    /// slot `slot`; returns (domain id, domain cptr, generation-exact
    /// handle).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64, ObjectHandle) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (
            domain_id,
            dest_cptr(slot),
            ObjectHandle {
                id: cap.object_ref,
                generation: cap.object_gen,
            },
        )
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// (a) TRACK-U `| ` census on this branch: 468 rows (459 base +
    /// this lane's END row -> 460; the review lane's END row -> 461).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-dma-bind): +1 corr END row */
            /* Re-aim (rev-w3-sharedframe-dma-bind): +1 END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)" /* heal (w25-heal-derived, r_w3_sharedframe_dma_bind::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        );
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w3-sharedframe-dma-bind |") || successor_admits(last_row));
    }

    /// (b) The bind door records the binding generation-exact and the
    /// refusal shapes hold — READ-only caps on either leg, wrong-type
    /// caps, unresolvable cptrs. Re-bind discipline: same domain is
    /// idempotent, a different LIVE domain refuses, a dead/recycled
    /// domain leaves a stale binding the next bind replaces.
    #[test]
    fn bind_records_binding_and_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, dom_handle) = minted_domain(&mut space, root, destination, 10);

        // The door records the binding on the object, generation-exact.
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(sf.dma_binding(), Some(dom_handle));
        let _ = dom_id;

        // Same-domain re-bind is idempotent.
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("idempotent re-bind");

        // A different LIVE domain refuses.
        let (_dom2_id, dom2_cptr, dom2_handle) = minted_domain(&mut space, root, destination, 11);
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::InvalidMapping(_))
        ));

        // Refusal shapes — rights and types.
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let mut ro_sf = sf_cap;
        ro_sf.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 12, ro_sf)
            .expect("read-only sf cap");
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h,
                dest_cptr(12),
                dom_cptr,
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::CapSpace(_))
        ));
        let dom_cap = space.test_slot_cap(destination, 10).unwrap();
        let mut ro_dom = dom_cap;
        ro_dom.rights = CapRights::GRANT;
        space
            .test_insert_cap(destination, 13, ro_dom)
            .expect("grant-only domain cap");
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h,
                sf_cptr,
                dest_cptr(13),
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::CapSpace(_))
        ));
        // A non-domain cap refuses (frame cap at root slot FRAME_SLOT).
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h,
                sf_cptr,
                FRAME_SLOT as u64,
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::CapSpace(_))
        ));
        // A non-sharedframe cap refuses (gmem at destination slot 8).
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h, gmem_cptr, dom_cptr,
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::CapSpace(_))
        ));
        // Unresolvable cptrs refuse.
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h,
                dest_cptr(20),
                dom_cptr,
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h,
                sf_cptr,
                dest_cptr(21),
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::CapSpace(_))
        ));

        // Dead/recycled domain → the binding goes stale; a later bind
        // to a live domain replaces it.
        space.test_free_dma_domain(dom_id);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("re-bind onto live domain after stale");
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(sf.dma_binding(), Some(dom2_handle));
    }

    /// (b) Binding precedes installation: a window carrying live
    /// installs refuses to bind (the domain-table capacity/overlap
    /// checks live at map time; retroactive planting is not offered).
    #[test]
    fn bind_refuses_while_installs_live() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_d, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install before bind");
        assert!(matches!(
            space.sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0 /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            ),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// (c) A bound window's install plants the domain-side record —
    /// `DmaMapping{iova=gpa, frame_ref, len=4096, R|W}` on the domain's
    /// ledger plus the frame's `dma_ref_count` bump and the install's
    /// paired `SharedDmaInstall` — inside the same commit.
    #[test]
    fn bound_install_plants_domain_record() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, dom_handle) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("bound map");
        assert_eq!(hpa, FRAME_PHYS);

        let domain = space.dma_domain_object(dom_id).expect("domain");
        // Re-aim (corr-w3-sharedframe-dma-bind): F-W3SFDB-1 — the
        // planted row's perms translate the install's effective
        // rights; this install is `map_flags = 0` (non-writable), so
        // the claim row is READ-only. A writable install's R|W row is
        // pinned in r_corr_w3_sharedframe_dma_bind.
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == crate::dma_domain::DMA_PERM_READ));
        let frame = space.frame_object(frame_id).expect("frame");
        assert_eq!(frame.dma_ref_count(), 1);
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let install = sf.installed().iter().flatten().next().expect("install");
        let dma = install.dma.expect("install's dma record");
        assert_eq!(dma.domain, dom_handle);
        assert_eq!(dma.mapping.iova, GPA_BASE);
        assert_eq!(dma.mapping.len, 4096);
    }

    /// (c) An UNBOUND window's install plants no domain-side record —
    /// installs are not DMA pins until the window binds.
    #[test]
    fn unbound_install_plants_no_domain_record() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, _dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("unbound map");
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        let sf = space.sharedframe_object(sf_id).unwrap();
        assert!(sf
            .installed()
            .iter()
            .flatten()
            .next()
            .unwrap()
            .dma
            .is_none());
    }

    /// (d) The unmap sweep releases the domain row and the refcount —
    /// exactly the record the install planted, generation-exact — and
    /// stays idempotent.
    #[test]
    fn unmap_sweep_releases_domain_record() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        let removed = space.sharedframe_unmap(root_h, sf_cptr).expect("unmap");
        assert_eq!(removed, 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 0);
    }

    /// (d) The destroy cascade runs the same release: `free_sharedframe`'s
    /// install sweep drops each install's domain row before the object
    /// dies — a dead window leaves nothing in the ledger.
    #[test]
    fn destroy_cascade_releases_domain_record() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        let sf_handle = ObjectHandle {
            id: sf_id,
            generation: space.test_slot_cap(destination, 9).unwrap().object_gen,
        };
        assert!(space.test_free_sharedframe(sf_handle));
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );
    }

    /// (e) Bound-window map-time refusals: a full domain ledger, an
    /// overlapping iova, a quiescing/faulted lifecycle, an IOMMU-bound
    /// domain (F-IOMMU-1-3), and a dead bound domain each refuse BEFORE
    /// the PTE commits.
    #[test]
    fn bound_map_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = || {
            vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT))
                .translate(crate::mm::address::VirtAddr::new(USER_VA))
        };

        // Overlapping iova already claimed in the ledger refuses.
        space
            .dma_domain_object_mut(dom_id)
            .unwrap()
            .mappings
            .push(crate::dma_domain::DmaMapping {
                iova: GPA_BASE + 0x800,
                frame_ref: 0,
                len: 0x2000,
                perms: crate::dma_domain::DMA_PERM_READ,
            })
            .unwrap();
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(pt(), None);
        space
            .dma_domain_object_mut(dom_id)
            .unwrap()
            .mappings
            .clear();

        // Quiescing domain refuses.
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Quiescing;
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Created;

        // IOMMU-bound domain refuses (F-IOMMU-1-3 — a DID-stamped
        // domain diverges claim ledger from hardware tables).
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(3);
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = None;

        // A dead bound domain refuses.
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(pt(), None);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (e) The ledger's independent `SYS_DMA_UNMAP` may pull a domain
    /// row out from under a live install — the install's own release
    /// path then finds no row and does not double-release.
    #[test]
    fn domain_side_unmap_drops_record_cleanly() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");

        // Pull the domain row directly — the PTE stays (the install is
        // still live); the refcount was already released domain-side.
        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("domain-side unmap");
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);

        // The window's sweep then releases the install without touching
        // the already-absent row (exact-tuple position, not a blind
        // decrement).
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (f) Source-shape pins: the row-79 twin consts, the dispatch arm,
    /// the door + record plumbing in space.rs, the libveridian wrapper,
    /// and the re-aimed reserved arm (78 alone — 79 left it).
    #[test]
    fn mechanism_source_shapes() {
        for file in [SHARED_ABI_RS, ABI_RS] {
            let src = read_anchor(file);
            let fl = flat(&src);
            for needle in [
                "SYS_SHAREDFRAME_DMA_BIND:u64=79;",
                "SYS_DEVICE_RESERVED_79:u64=79;",
            ] {
                assert!(fl.contains(needle), "{file} missing {needle}");
            }
        }
        let disp = flat(&read_anchor(MOD_RS));
        for needle in [
            "abi::SYS_SHAREDFRAME_DMA_BIND=>{",
            "space.sharedframe_dma_bind(caller_root,frame.rdi,frame.rsi,frame.rdx)",
            "abi::SYS_SHAREDFRAME_PROTECT=>{",
        ] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
        // The 78|79 alternation is gone — both armed.
        assert!(!disp.contains(
            "crate::syscall::abi::SYS_DEVICE_RESERVED_78=>{"
        ) && !disp.contains(
            "crate::syscall::abi::SYS_DEVICE_RESERVED_78|crate::syscall::abi::SYS_DEVICE_RESERVED_79=>{"
        ));
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "pub(crate)fnsharedframe_dma_bind(",
            "pub(crate)structSharedDmaInstall{",
            "pubdma:Option<SharedDmaInstall>",
            "dma_binding:Option<ObjectHandle>",
            "fndrop_shared_dma_record(",
            "domain.mappings.push(mapping)",
            // Re-aim (s06/mem): the bump moved from checked_add to
            // saturating_add (kernel/src/cap/space.rs:6540,6763,9898);
            // the decrement keeps its floor check (:6596), so the
            // refcount can neither wrap nor underflow.
            "frame.dma_ref_count=frame.dma_ref_count.saturating_add(1)",
            "shared-framealreadyboundtoalivedmadomain",
            "shared-framehasliveinstalls",
            "bounddmadomainisdead",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }
        let lib = flat(&read_anchor(LIBVERIDIAN_RS));
        for needle in [
            "fnsharedframe_dma_bind(",
            "SYS_SHAREDFRAME_DMA_BIND",
            "inout(\"rdi\")",
            "inout(\"rsi\")",
        ] {
            assert!(lib.contains(needle), "libveridian missing {needle}");
        }
    }

    /// (g) Census cells + bookkeeping: the freeze doc re-aims, the §13
    /// row, the manifest rebake (arms 82 / members 84 / reserved 4),
    /// the lib.rs wiring, the sidecar fields, and this lane's TRACK-U
    /// END row.
    #[test]
    fn census_cells_and_bookkeeping() {
        let freeze = read_anchor(FREEZE_MD);
        for needle in [
            "94 `pub const SYS_*` names over 85 rows", /* Re-aim (merge-w3-sharedframe-protect): A-D1-4 */
            "3 reserved-typed rows", /* Re-aim (merge-w3-sharedframe-protect): 78 armed by A-D1-4 */
            "w3-sharedframe-dma-bind",
            "A-D1-3",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
        // Row 79 left the §4 reserved table; the dual-name alias stays
        // (armed name off the kept reserved alias — the A-30-1 shape).
        let decision = read_anchor(AMENDMENT);
        for needle in [
            "SYS_SHAREDFRAME_DMA_BIND",
            "Surface touched",
            "row 79",
            "SYS_ERR_DMA_UNSUPPORTED",
        ] {
            assert!(decision.contains(needle), "amendment missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in ["arms = 82", "members = 84", "SYS_SHAREDFRAME_DMA_BIND"] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w3_sharedframe_dma_bind;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w3-sharedframe-dma-bind", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["SYS_SHAREDFRAME_DMA_BIND", "A-D1-3", "dma_binding"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
