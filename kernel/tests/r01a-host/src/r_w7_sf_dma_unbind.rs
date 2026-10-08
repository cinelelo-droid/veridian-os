//! A-D1-9 — `SYS_SHAREDFRAME_DMA_UNBIND` (row 85, the additive
//! allocation past `SYS_SHAREDFRAME_DMA_PROGRAM`@84; the lifecycle
//! counterpart to the program door). The door retracts a dma-bound
//! window's hardware footprint without tearing the window or its
//! claim-ledger binding down: under one `CAP_SPACE` hold it unmaps
//! every live install's SLPT twin off the bound domain
//! (`unmap_domain_iova`'s drain-by-record — the recorded claim tuple
//! is the removal key; an absent twin is a no-op), then clears the
//! window's recorded `dma_programmed_device` LAST so a mid-door
//! refusal leaves the proof armed and a re-run completes the drain.
//! F-IOMMU-1-3 re-arms verbatim: a stamped, unprogrammed window's
//! installs refuse again. The claim-ledger rows, the authorized iova
//! span (append-only — no deauthorize exists), and the
//! device<->domain attachment stay — the binding's, the domain's,
//! and the attach/detach pair's lifecycles, not this door's.
//! Idempotent — an unprogrammed window returns 0.
//!
//! Software-model evidence only — no hardware claim. On host the
//! `cfg(test)` arm runs the door's cap-side gates verbatim (cap
//! resolution, rights, CDT validity, binding/liveness/lifecycle,
//! DID stamp, the program-proof check); the SLPT drain has no host
//! fixture (the singleton manager's records cannot be planted under
//! `cfg(test)`), so the model counts the live installs whose
//! recorded claim tuple still stands in the bound domain's
//! `mappings` ledger — the cap-side stand-in for the manager
//! record `unmap_domain_iova` finds (Re-aim
//! (corr-w7-sf-dma-unbind): F-W7DU-REV-2 — a domain-holder
//! `SYS_DMA_UNMAP` retirement no-ops like production's
//! `Ok(None)` skip; the window-side `install.dma` stand-in is
//! unreachable from that door and counts nothing on its own).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-9-SHAREDFRAME-DMA-UNBIND.md";
    const LANE_DOC: &str = "docs/tracku/W7_SF_DMA_UNBIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w7-sf-dma-unbind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    /// The pinned door's device: segment 0, bus 0, device 6, fn 0 —
    /// packed `seg<<16 | bus<<8 | dev<<3 | fn` = 0x30.
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const DEV_PACKED: u32 = 0x30;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        // The model TRANSLATIONS/vspace registry is kernel-global —
        // flush it so a sibling test's committed installs don't leak
        // across fixtures.
        vmm::reset_vspaces();
        // The VIRTIO_DEVICES table is likewise global and bounded —
        // clear it so device registrations never exhaust the slots.
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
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

    /// A two-page backed gmem: `FRAME_SLOT` at `GPA_BASE` and a second
    /// frame at root slot 3 committed at `GPA_BASE + 0x1000` — the
    /// two-install fixtures' coverage.
    fn backed_gmem_two_pages(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> (u64, u64) {
        let f0 = backed_gmem(space, root, gmem_cptr);
        let f1 = space.test_create_frame(root, 3).expect("backing frame 2");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                3,
                GPA_BASE + 0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit 2");
        (f0, f1)
    }

    /// Derive a `len_pages` window over the backed gmem into
    /// `destination` slot `slot`; returns (window id, window cptr).
    fn derived_window_len(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
        len_pages: usize,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(
                root_h,
                gmem_cptr,
                2,
                slot as usize,
                GPA_BASE,
                len_pages as u64,
            )
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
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

    /// Register the pinned VirtioDevice and install its READ cap into
    /// `destination` slot `slot`; returns the device cptr. The
    /// `SYS_DMA_ATTACH_DEVICE`@64 selector convention: VirtioDevice cap
    /// + READ -> active handoff entry -> bdf. The unbind door itself
    /// takes no device arg — the fixture only serves the program leg
    /// the drain is measured against.
    fn device_cap(space: &mut CapabilitySpace, destination: u64, slot: u64) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = DEV_BDF;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            DEV_BDF,
        )
        .expect("register virtio device");
        space
            .test_insert_cap(
                destination,
                slot as usize,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");
        dest_cptr(slot)
    }

    /// The stamped-domain fixture: the DID stamp is the attach door's
    /// provenance — under `cfg(test)` pins stamp it directly (the
    /// attach test-arm models the broker chain but never writes one).

    /// Re-aim (merge-corr-w7-iommu-multi-device): the cfg(test)
    /// program arm now consults the anchor member's own handoff
    /// `iommu_domain` stamp — plant DID 3 on the fixture device like
    /// the attach path guarantees.
    fn stamp_anchor_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(3));
            }
        }
    }

    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(3);
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// (a) TRACK-U `| ` census on this branch: this lane's END row.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (corr-w7-sf-dma-unbind): +1 corr END row */ /* Re-aim (merge-corr-w7-sf-dma-unbind): +6 union END rows at corr tip */ /* Re-aim (rev-w7-sf-dma-unbind): +1 review END row */ /* Re-aim (w7-sf-dma-unbind): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_w7_sf_dma_unbind::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w7-sf-dma-unbind |") || successor_admits(last_row));
    }

    /// (b) The door's cap-side refusal shapes, verbatim from the
    /// `cfg(test)` arm: nonzero reserved arg, missing/wrong-type/
    /// READ-only sf cap, an unbound window, a dead bound domain, an
    /// unstamped domain (attach is the only DID provenance — there is
    /// no second-level page table to drain), and a quiescing bound
    /// domain.
    #[test]
    fn unbind_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);

        // Reserved arg must be zero.
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 1, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        // Missing sf cap.
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h,
                dest_cptr(30),
                0,
                0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::CapSpace(_))
        ));
        // Wrong-type sf cap (gmem cap at destination slot 8).
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, gmem_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::CapSpace(_))
        ));
        // READ-only sf cap refuses.
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let mut ro_sf = sf_cap;
        ro_sf.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 12, ro_sf)
            .expect("read-only sf cap");
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h,
                dest_cptr(12),
                0,
                0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::CapSpace(_))
        ));
        // Unbound window refuses InvalidState.
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidState(_))
        ));

        // Bound but unstamped -> UnsupportedBackend (attach precedes
        // unbind; a never-attached domain has no SLPT to drain).
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::UnsupportedBackend(_))
        ));
        stamped(&mut space, dom_id);

        // Quiescing bound domain refuses.
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Quiescing;
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidState(_))
        ));
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Created;

        // Dead bound domain refuses InvalidState — the freed object's
        // slot no longer matches the recorded handle.
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidState(_))
        ));
    }

    /// (c) The unbind itself: bind -> install -> stamp -> program ->
    /// unbind returns the live claim-rowed install count and clears
    /// the window's program proof — while the claim-ledger row, the
    /// `dma_ref_count`, and the binding survive (unbind is not
    /// unmap). A second unbind is the honest idempotent arm: nothing
    /// is programmed, so it returns 0.
    #[test]
    fn unbind_drains_and_clears_proof_preserving_binding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
            .expect("install before program");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        stamp_anchor_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            Some(DEV_PACKED)
        );

        // The unbind drains the twin stand-in and clears the proof.
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(1)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(sf.dma_programmed_device(), None);
        assert_eq!(sf.dma_binding().map(|h| h.id), Some(dom_id));

        // The claim-ledger side survives — the domain still carries
        // the row, the frame still carries the ref count, and the
        // install still records its claim tuple.
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == crate::dma_domain::DMA_PERM_READ));
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert!(sf
            .installed()
            .iter()
            .flatten()
            .all(|install| install.dma.is_some()));

        // Idempotent: the unprogrammed window drains nothing.
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(0)
        );
    }

    /// (d) F-IOMMU-1-3 re-arms by the unbind: a stamped bound domain
    /// refuses installs again once the program proof clears — the
    /// same verdict the window reported before the program ran. A
    /// re-program re-arms the window and the next install commits its
    /// claim row.
    #[test]
    fn unbind_rearms_stamped_install_refusal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let _frames = backed_gmem_two_pages(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window_len(&mut space, root, destination, gmem_cptr, 9, 2);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        stamp_anchor_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);

        // Unbind: the proof clears, the stamped-domain refusal
        // re-arms — a second install refuses InvalidMapping with the
        // A-D1-3 consult's verbatim "iommu-bound" verdict (the claim
        // row spans the leaf's whole DMA-visible span, so the
        // downstream overlap probe is the discriminant: it only
        // answers once the consult is satisfied again).
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(1)
        );
        match space.sharedframe_map(
            root_h,
            sf_cptr,
            PhysAddr::new(VSPACE_ROOT),
            USER_VA + 0x1000,
            1,
            0,
        ) {
            Err(VmmError::InvalidMapping(m)) => {
                assert!(m.contains("iommu-bound"), "map while unprogrammed: {m}")
            }
            other => panic!("map while unprogrammed must refuse: {other:?}"),
        }
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);

        // A re-program re-arms the window — the still-live install's
        // claim row re-counts — and the consult is satisfied again:
        // the same install attempt now lands a second install (claim
        // rows span the installed leaf's span, not the whole window —
        // the page-1 leaf does not overlap page 0's row).
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA + 0x1000,
                1,
                0,
            )
            .expect("map after re-program lands the page-1 leaf");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);

        // The unbind/program cycle is repeatable — a second unbind
        // drains both surviving claim tuples and clears the proof.
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(2)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            None
        );
    }

    /// (e) An unprogrammed window is the idempotent arm's honest
    /// zero: bound and stamped but never programmed, the door drains
    /// nothing and returns 0 — and on a bound window with installs
    /// but no program proof the same verdict holds (the claim rows
    /// have no twins to drain in the model either way).
    #[test]
    fn unbind_unprogrammed_window_returns_zero() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        // Never programmed: Ok(0), nothing cleared (the proof was
        // never armed), the window stays bound.
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_binding()
                .map(|h| h.id),
            Some(dom_id)
        );
    }

    /// (f) Source-shape pins: the row-85 twin consts, the dispatch arm
    /// + out-count leg, the door/record plumbing in space.rs, and the
    /// libveridian wrapper.
    #[test]
    fn mechanism_source_shapes() {
        for file in [SHARED_ABI_RS, ABI_RS] {
            let src = read_anchor(file);
            let fl = flat(&src);
            for needle in ["SYS_SHAREDFRAME_DMA_UNBIND:u64=85;"] {
                assert!(fl.contains(needle), "{file} missing {needle}");
            }
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in ["`SYS_SHAREDFRAME_DMA_UNBIND` | sf_cptr | 0", "A-D1-9:"] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        let disp = flat(&read_anchor(MOD_RS));
        for needle in [
            "abi::SYS_SHAREDFRAME_DMA_UNBIND=>{",
            /* Re-aim (corr-w7-sf-dma-unbind): F-W7DU-REV-1 — the
             * dispatch arm threads frame.rdx (sibling row-84 arm
             * shape); RDX=0 reserved-in is validated by the door */
            "space.sharedframe_dma_unbind(caller_root,frame.rdi,frame.rsi,frame.rdx,)",
            "frame.rdx=drained;",
            "abi::SYS_SHAREDFRAME_DMA_PROGRAM=>{",
        ] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "pub(crate)fnsharedframe_dma_unbind(",
            "dma_programmed_devices:[Option<u32>;", /* Re-aim (merge-w7-sf-dma-unbind): A-D1-11 array field */
            "fndma_programmed_device(",
            "fnmark_dma_programmed(",
            "fnclear_dma_programmed(",
            "crate::iommu::unmap_domain_iova(",
            "shared-framewindowisnotdma-bound",
            "attachprecedesunbind",
            "shared-framedmaunbindrequiresWRITEonthecap",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }
        let lib = flat(&read_anchor(LIBVERIDIAN_RS));
        for needle in [
            "fnsharedframe_dma_unbind(",
            "SYS_SHAREDFRAME_DMA_UNBIND",
            "inout(\"rdx\")0u64=>drained",
        ] {
            assert!(lib.contains(needle), "libveridian missing {needle}");
        }
    }

    /// (g) Census cells + bookkeeping: the freeze doc re-aims, the §13
    /// row, the manifest rebake (arms 84 / members 86), the lib.rs
    /// wiring, the sidecar fields, and this lane's TRACK-U END row.
    #[test]
    fn census_cells_and_bookkeeping() {
        let freeze = read_anchor(FREEZE_MD);
        for needle in [
            "95 `pub const SYS_*` names over 86 rows",
            "86 dispatch arm-pattern members",
            "w7-sf-dma-unbind",
            "A-D1-9",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
        let decision = read_anchor(AMENDMENT);
        for needle in [
            "SYS_SHAREDFRAME_DMA_UNBIND",
            "Surface touched",
            "row 85",
            "SYS_ERR_DMA_UNSUPPORTED",
            "lifecycle counterpart",
        ] {
            assert!(decision.contains(needle), "amendment missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "arms = 85",    /* Re-aim (merge-corr-w8-dma-bind-widen): +1 widen arm */
            "members = 87", /* Re-aim (merge-corr-w8-dma-bind-widen): +1 widen member */
            "SYS_SHAREDFRAME_DMA_UNBIND",
            "w7-sf-dma-unbind",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w7_sf_dma_unbind;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w7-sf-dma-unbind", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYS_SHAREDFRAME_DMA_UNBIND",
            "A-D1-9",
            "dma_programmed_device",
            "Out of scope",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
