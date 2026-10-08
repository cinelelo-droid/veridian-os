//! REV pins — `rev/w7-sf-dma-unbind`, the hostile review of
//! `feat/w7-sf-dma-unbind` @ 0a2c90aa (PR #88, A-D1-9
//! `SYS_SHAREDFRAME_DMA_UNBIND`). Verdict REVISE — 0c/0M/0m/2n;
//! `docs/reviews/REVIEW_W7_SF_DMA_UNBIND.md`. Every claim was
//! re-derived first-hand at source and re-executed on the host model —
//! the lane's own pins/doc/sidecar were treated as claims only.
//!
//! Expected-red `defect_*` pins name the fix contract — they fail at
//! this head and turn green on `corr/w7-sf-dma-unbind`:
//!
//! - `defect_n_w7du_rev1_rdx_reserved_in_unvalidated` — the dispatch
//!   arm never consults `frame.rdx` though the door's wire contract
//!   (arm comment, A-D1-9, freeze §13, lane doc) claims `RDX = 0
//!   reserved-in / installs-drained out`; RSI is validated, RDX is
//!   dropped. Row 84's arm passes `frame.rdx` through and its door
//!   refuses `!= 0` — the sibling shape this arm must carry.
//! - `defect_n_w7du_rev2_test_arm_counts_stale_claims` — the
//!   `cfg(test)` arm counts `install.dma.is_some()`; a stale claim
//!   tuple (domain-holder `SYS_DMA_UNMAP` retired the ledger row +
//!   twin — the window-side `install.dma` is unreachable from that
//!   path) counts under the model while production's `Ok(None)`-skip
//!   excludes it. The cap-side claim ledger is test-visible — count
//!   through it.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DMA_PERM_READ};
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
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const REVIEW: &str = "docs/reviews/REVIEW_W7_SF_DMA_UNBIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w7-sf-dma-unbind.cmd.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    /// The fixture device: segment 0, bus 0, device 6, fn 0 — packed
    /// `seg<<16 | bus<<8 | dev<<3 | fn` = 0x30.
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
        vmm::reset_vspaces();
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

    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
    ) -> (u64, u64) {
        derived_window_len(space, root, destination, gmem_cptr, slot, 1)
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

    /// The unbind door takes no device arg — the fixture only serves
    /// the program leg the drain is measured against.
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

    /// The DID stamp is the attach door's provenance — under
    /// `cfg(test)` pins stamp it directly.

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

    // ── verified-sound pins (re-derived, not trusted) ───────────────────

    /// (a) The door's cap-side refusal chain, re-executed —
    /// reserved-arg, missing/wrong-type/READ-only sf cap, unbound
    /// window, unstamped domain, quiescing + dead bound domain — every
    /// refuse precedes the first mutation (fail-closed ordering).
    #[test]
    fn verified_refusal_chain_fail_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);

        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 1, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h,
                dest_cptr(30),
                0,
                0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, gmem_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::CapSpace(_))
        ));
        // READ-only sf cap refuses — WRITE is the door's authority.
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
        // Unbound window.
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidState(_))
        ));
        // Bound but unstamped — attach is the only DID provenance.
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
        // Dead bound domain refuses — the freed slot no longer matches
        // the recorded generation-exact handle.
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Err(DmaDomainError::InvalidState(_))
        ));
    }

    /// (b) The drain + proof-clear + residual preservation, re-executed:
    /// unbind returns the live claim-rowed install count, clears
    /// `dma_programmed_device`, and leaves the binding, the domain
    /// ledger row, `dma_ref_count`, and `install.dma` standing. A
    /// second unbind is the honest idempotent `Ok(0)`.
    #[test]
    fn verified_drain_clears_proof_preserving_binding() {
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
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install before program");
        assert_eq!(hpa, FRAME_PHYS);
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

        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(1)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(sf.dma_programmed_device(), None);
        assert_eq!(sf.dma_binding().map(|h| h.id), Some(dom_id));
        // Claim-ledger side survives: domain row, ref count, install
        // tuple all stand — unbind is not unmap.
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == DMA_PERM_READ));
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        assert!(space
            .sharedframe_object(sf_id)
            .unwrap()
            .installed()
            .iter()
            .flatten()
            .all(|install| install.dma.is_some()));
        // Idempotent.
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(0)
        );
    }

    /// (c) The re-arm cycle, re-executed: stamped-unprogrammed window
    /// refuses installs with the verbatim "iommu-bound" verdict, a
    /// re-program re-plants from the surviving claims, the next
    /// install lands, and a second unbind drains both claim tuples.
    #[test]
    fn verified_rearm_cycle() {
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
            .expect("map after re-program");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);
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

    /// (d) Source anchors for the claims verified at source: the drain
    /// is record-keyed with NO assignment consult (`unmap_domain_iova`
    /// takes domain+iova+len — F-IOMMU-1-13), the drained-record counts
    /// / absent-record no-ops shape, `clear_dma_programmed` runs after
    /// the drain, the re-arm consult is the program door's verbatim
    /// stamped-domain refusal, the three cfg arms tile the build
    /// lattice, and the dispatch arm writes the count on the success
    /// leg only.
    #[test]
    fn verified_source_anchors() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        for needle in [
            "fnsharedframe_dma_unbind(",
            "fnclear_dma_programmed(",
            "self.dma_programmed_devices=[None;MAX_DMA_PROGRAMMED_DEVICES];" /* Re-aim (merge-w7-sf-dma-unbind): A-D1-11 array field */,
            "crate::iommu::unmap_domain_iova(",
            "Iova(dma.mapping.iova),dma.mapping.len",
            "Ok(Some(_))=>drained+=1",
            "Ok(None)=>{}",
            "Err(err)=>returnErr(map_iommu_error(err))",
            // The verbatim re-arm consult — lifted by program, re-armed
            // by unbind.
            "domain.iommu_domain.is_some()&&!dma_programmed" /* Re-aim (merge-w7-sf-dma-unbind): A-D1-11 set-aware consult */,
            // Parked arm is the exact negation of the production cfg.
            "not(all(feature=\"iommu-program\",feature=\"virtio\",feature=\"r02b-i1-logical-topology\"))",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }
        let iommu = flat(&read_anchor(IOMMU_RS));
        for needle in [
            // F-IOMMU-1-13: subtractive unmap carries no bdf consult —
            // the drain cannot wedge on a stale stamp.
            "pubfnunmap_domain_iova(domain:DmaDomainId,iova:Iova,len:u64,)",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing {needle}");
        }
        let disp = flat(&read_anchor(MOD_RS));
        for needle in ["abi::SYS_SHAREDFRAME_DMA_UNBIND=>{", "frame.rdx=drained;"] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
        for file in [ABI_RS, SHARED_ABI_RS] {
            let flat_abi = flat(&read_anchor(file));
            assert!(
                flat_abi.contains("SYS_SHAREDFRAME_DMA_UNBIND:u64=85"),
                "{file} missing the row-85 const twin"
            );
        }
    }

    /// (e) Census cells verified live: the manifest carries this
    /// lane's rows (`arms = 84`/`members = 86`, both const twins, the
    /// arm + body sha256 rows), and the claim-row shape the model and
    /// production share (`DmaMapping` records) is real.
    #[test]
    fn verified_census_cells() {
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "arms = 84",
            "members = 86",
            "SYS_SHAREDFRAME_DMA_UNBIND: u64 = 85",
            "arm SYS_SHAREDFRAME_DMA_UNBIND",
            "body SYS_SHAREDFRAME_DMA_UNBIND",
            "w7-sf-dma-unbind",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let dd = flat(&read_anchor("kernel/src/dma_domain.rs"));
        assert!(
            dd.contains("perms:u8"),
            "DmaMapping.perms field shape drifted"
        );
    }

    // ── expected-red defect pins ────────────────────────────────────────

    /// F-W7DU-REV-1 (n): row 85 documents `RDX = 0 reserved-in` (arm
    /// comment, A-D1-9 §Semantics, freeze §13 row, lane doc) but the
    /// dispatch arm drops `frame.rdx` entirely — the call is the bare
    /// `(caller_root, frame.rdi, frame.rsi)` shape, so a nonzero
    /// reserved-in word is silently accepted. Row 84's arm passes
    /// `frame.rdx` through to its door's `!= 0` refusal. Green when
    /// the call threads `frame.rdx` (sibling-arm shape) — or when the
    /// doc claim is honestly re-scoped.
    #[test]
    fn defect_n_w7du_rev1_rdx_reserved_in_unvalidated() {
        let disp = flat(&read_anchor(MOD_RS));
        assert!(
            !disp.contains("space.sharedframe_dma_unbind(caller_root,frame.rdi,frame.rsi,)"),
            "F-W7DU-REV-1: the dispatch arm still ignores frame.rdx — \
             RDX=0 reserved-in is documented (arm comment, A-D1-9, \
             freeze §13, lane doc) but never validated, unlike the \
             sibling row-84 arm (see REVIEW_W7_SF_DMA_UNBIND.md)"
        );
    }

    /// F-W7DU-REV-2 (n): the `cfg(test)` arm's blind claim-row count —
    /// `install.dma.is_some()` — counts a claim tuple whose SLPT record
    /// is already gone. Fixture: bound window -> install -> stamp ->
    /// program -> the domain holder's own `SYS_DMA_UNMAP` retires the
    /// ledger row + twin and frees the `dma_ref_count` pin, but cannot
    /// reach the window-side `install.dma` (stale `Some`) -> unbind
    /// must answer production's `Ok(None)`-skip count: 0, not 1.
    /// (Same `catch_unwind` guard-drop shape as rev-w6 — the expected
    /// panic cannot poison TEST_LOCK for the suite's later
    /// lock-holders.)
    #[test]
    fn defect_n_w7du_rev2_test_arm_counts_stale_claims() {
        let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            defect_n_w7du_rev2_test_arm_counts_stale_claims_body,
        ));
        drop(guard);
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    fn defect_n_w7du_rev2_test_arm_counts_stale_claims_body() {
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
            .expect("install");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        stamp_anchor_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        // The domain holder's own unmap releases the claim row AND its
        // manager record — the window-side `install.dma` tuple is out
        // of that door's reach, so the stale stand-in stays `Some`.
        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("domain unmap retires the claim row");
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        assert!(space
            .sharedframe_object(sf_id)
            .unwrap()
            .installed()
            .iter()
            .flatten()
            .any(|install| install.dma.is_some()));
        // Production: `unmap_domain_iova` hits `Ok(None)` — the absent
        // twin no-ops and is NOT counted; drained = 0.
        assert_eq!(
            space.sharedframe_dma_unbind(
                root_h, sf_cptr, 0, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */
            ),
            Ok(0),
            "F-W7DU-REV-2: the test arm counted a stale claim tuple — \
             production's drain-by-record skips it via Ok(None) \
             (see REVIEW_W7_SF_DMA_UNBIND.md)"
        );
    }

    // ── bookkeeping ─────────────────────────────────────────────────────

    /// (f) This review's own wiring: pin mod at lib.rs END, MODS/ROWS
    /// sorted admits, the review doc, the sidecar, and the TRACK-U END
    /// row — census 503 = 502 + this review's row.
    #[test]
    fn bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w7_sf_dma_unbind;" || successor_admits(last_mod),
            "rev pin mod must sit at lib.rs END (or a successor admitted)"
        );
        let flat_lib = flat(&lib);
        for needle in ["\"r_rev_w7_sf_dma_unbind\"", "\"|rev-w7-sf-dma-unbind|\""] {
            assert!(flat_lib.contains(needle), "lib.rs missing {needle}");
        }
        let review = read_anchor(REVIEW);
        for needle in ["REVISE", "F-W7DU-REV-1", "F-W7DU-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w7-sf-dma-unbind", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (corr-w7-sf-dma-unbind): +1 corr END row */ /* Re-aim (merge-corr-w7-sf-dma-unbind): +6 union END rows at corr tip */ /* Re-aim (rev-w7-sf-dma-unbind): +1 review END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this review's END row)"
         /* heal (w25-heal-derived, r_rev_w7_sf_dma_unbind::bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| rev-w7-sf-dma-unbind |") || successor_admits(last_row));
    }
}
