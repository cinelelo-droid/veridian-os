//! A-D1-8 — `SYS_SHAREDFRAME_DMA_PROGRAM` (row 84, the additive
//! allocation past the SharedFrame block; the A-D1-3 named
//! out-of-scope item verbatim: "a follow-on slice wires the
//! context-table programming door"). The door wires a dma-bound
//! window down onto hardware: the bound domain must be DID-stamped
//! (attach is the only provenance of a hardware domain), the named
//! VirtioDevice must carry that DID's live assignment, the domain's
//! bound authority extends by the window's span, every LIVE install
//! plants its `iova = gpa -> hpa` SLPT row at its effective perms,
//! and the device's context-table slot re-programs under the domain.
//! The window records the device — later `SYS_SHAREDFRAME_MAP`
//! installs plant their claim row's SLPT twin at commit, and the
//! unmap/destroy cascades drain it (`drop_shared_dma_record` /
//! `dma_domain_unmap`). F-IOMMU-1-3 narrows: a DID-stamped bound
//! domain refuses installs only while the window stays unprogrammed.
//!
//! Software-model evidence only — no hardware claim. On host the
//! `cfg(test)` arm runs the door's cap-side gates verbatim (cap
//! resolution, rights, CDT validity, binding/liveness/lifecycle,
//! DID stamp, VirtioDevice entry resolution); the authority-span
//! and SLPT/context legs have no host fixture (the singleton
//! manager's assignment table cannot be planted under `cfg(test)`),
//! so the model counts the live installs whose claim rows the SLPT
//! would mirror and stamps the window — the claim row standing in
//! for its hardware twin, the same convention `SYS_DMA_ATTACH_DEVICE`'s
//! test arm uses.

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
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-8-SHAREDFRAME-DMA-PROGRAM.md";
    const LANE_DOC: &str = "docs/tracku/W6_SF_DMA_PROGRAM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w6-sf-dma-program.cmd.txt";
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
    /// + READ -> active handoff entry -> bdf.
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
    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(3);
    }

    /// Re-aim (corr-w7-iommu-multi-device): entry-level member stamp —
    /// the F-3 anchor-membership consult reads the handoff entry's
    /// `iommu_domain`; plant the bound DID (3, matching `stamped`)
    /// the production attach path guarantees.
    fn stamped_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut stamped = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(3));
                stamped = true;
            }
        }
        assert!(stamped);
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
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (corr-w6-sf-dma-program): +1 corr END row */ /* Re-aim (merge-w6-sf-dma-program): +3 w5-rights-narrowing END rows */ /* Re-aim (rev-w6-sf-dma-program): +1 review END row */ /* Re-aim (w6-sf-dma-program): +1 lane END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_w6_sf_dma_program::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w6-sf-dma-program |") || successor_admits(last_row));
    }

    /// (b) The door's cap-side refusal shapes, verbatim from the
    /// `cfg(test)` arm: nonzero reserved arg, missing/wrong-type/READ-only
    /// sf cap, an unbound window, a dead bound domain, an unstamped
    /// domain (attach is the only DID provenance), and the device
    /// selector's wrong-type/missing-entry/inactive-entry refusals.
    #[test]
    fn program_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);

        // Reserved arg must be zero.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 1),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        // Missing sf cap.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, dest_cptr(30), dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        // Wrong-type sf cap (gmem cap at destination slot 8).
        assert!(matches!(
            space.sharedframe_dma_program(root_h, gmem_cptr, dev_cptr, 0),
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
            space.sharedframe_dma_program(root_h, dest_cptr(12), dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        // Unbound window refuses InvalidState.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));

        // Bound but unstamped -> UnsupportedBackend (attach precedes
        // program; a never-attached domain has no SLPT to program).
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::UnsupportedBackend(_))
        ));
        stamped(&mut space, dom_id);

        // Device selector refusals: missing cptr, wrong cap type
        // (frame cap at root slot FRAME_SLOT), a no-READ VirtioDevice
        // cap, and a handle with no table entry.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dest_cptr(31), 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, FRAME_SLOT as u64, 0),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        let dev_cap = space.test_slot_cap(destination, 11).unwrap();
        let mut no_read = dev_cap;
        no_read.rights = CapRights::WRITE;
        space
            .test_insert_cap(destination, 13, no_read)
            .expect("no-read device cap");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dest_cptr(13), 0),
            Err(DmaDomainError::NoAuthority)
        ));
        space
            .test_insert_cap(
                destination,
                14,
                Capability::new(CapType::VirtioDevice, CapRights::READ, 99),
            )
            .expect("dead-handle device cap");
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dest_cptr(14), 0),
            Err(DmaDomainError::InvalidState(_))
        ));

        // Quiescing bound domain refuses.
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Quiescing;
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        space.dma_domain_object_mut(dom_id).unwrap().lifecycle =
            crate::dma_domain::DmaDomainLifecycle::Created;
    }

    /// (c) The program itself: bind -> install -> stamp -> program
    /// returns the live-install count and stamps the window with the
    /// packed device; re-calling is idempotent.
    #[test]
    fn program_counts_installs_and_stamps_window() {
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
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install before program");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(sf.dma_programmed_device(), Some(DEV_PACKED));
        // Idempotent re-program — the same install count again.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        // A program with zero live installs is a legal first call —
        // the stamp is what later installs consult.
        let (sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 15);
        let (_d2, dom2_cptr, _dh2) = minted_domain(&mut space, root, destination, 16);
        space
            .sharedframe_dma_bind(
                root_h, sf2_cptr, dom2_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind2");
        let dom2_id = space.test_slot_cap(destination, 16).unwrap().object_ref;
        stamped(&mut space, dom2_id);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf2_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf2_id)
                .unwrap()
                .dma_programmed_device(),
            Some(DEV_PACKED)
        );
    }

    /// (d) F-IOMMU-1-3 lifts by the program: on a stamped bound domain
    /// an unprogrammed window's install still refuses (the A-D1-3
    /// discipline verbatim); once the door arms the window's device,
    /// the same install commits its claim row.
    #[test]
    fn programmed_window_install_plants_claim_row() {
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
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Stamped AND unprogrammed still refuses (F-IOMMU-1-3 verbatim).
        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);

        // Program the window (zero live installs), then map: the
        // consult passes on the recorded device and the claim row
        // commits — the model's twin stand-in.
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(hpa, FRAME_PHYS);
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == crate::dma_domain::DMA_PERM_READ));
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }

    /// (e) The unmap sweep drains the claim row on a programmed
    /// window — the same `drop_shared_dma_record` path that now also
    /// consults `unmap_domain_iova` for the hardware twin (absorbed
    /// dry-run under `cfg(test)`; no manager domain is planted).
    #[test]
    fn unmap_drains_claim_row_on_programmed_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (f) Re-bind after the bound domain dies clears the program
    /// proof with the stale binding — the new binding's window is
    /// unprogrammed again.
    #[test]
    fn rebind_clears_program_proof() {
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
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            Some(DEV_PACKED)
        );
        // The domain dies; the binding goes stale and a re-bind to a
        // live domain clears the program proof — the door must arm the
        // new domain before installs pass on it.
        space.test_free_dma_domain(dom_id);
        let (dom2_id, dom2_cptr, _dh2) = minted_domain(&mut space, root, destination, 16);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("re-bind after stale");
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            None
        );
        // The new domain is unstamped — program refuses until attach.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::UnsupportedBackend(_))
        ));
        stamped(&mut space, dom2_id);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
    }

    /// (g) Source-shape pins: the row-84 twin consts, the dispatch arm
    /// + out-count leg, the door/record plumbing in space.rs, the
    /// authority-span wrapper in iommu/mod.rs, and the libveridian
    /// wrapper.
    #[test]
    fn mechanism_source_shapes() {
        for file in [SHARED_ABI_RS, ABI_RS] {
            let src = read_anchor(file);
            let fl = flat(&src);
            for needle in ["SYS_SHAREDFRAME_DMA_PROGRAM:u64=84;"] {
                assert!(fl.contains(needle), "{file} missing {needle}");
            }
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "`SYS_SHAREDFRAME_DMA_PROGRAM` | sf_cptr | dev_cptr | 0",
            "A-D1-8:",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        let disp = flat(&read_anchor(MOD_RS));
        for needle in [
            "abi::SYS_SHAREDFRAME_DMA_PROGRAM=>{",
            "space.sharedframe_dma_program(caller_root,frame.rdi,frame.rsi,frame.rdx,)",
            "frame.rdx=programmed;",
            "abi::SYS_SHAREDFRAME_DMA_BIND=>{",
        ] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "pub(crate)fnsharedframe_dma_program(",
            "dma_programmed_devices:[Option<u32>;MAX_DMA_PROGRAMMED_DEVICES]", /* Re-aim (merge-w7-iommu-multi-device): singular field widened to device-set array (A-D1-11) */
            "fndma_programmed_device(",
            "fnmark_dma_programmed(",
            "crate::iommu::map_domain_iova(",
            "crate::iommu::unmap_domain_iova(",
            "crate::iommu::attach_and_program_device(iommu_did,bdf)", /* Re-aim (merge-w7-iommu-multi-device): arg renamed at A-D1-11 union */
            "crate::iommu::authorize_domain_iova_span(did,gpa_base,gpa_end-gpa_base)",
            "domain.iommu_domain.is_some()&&!dma_programmed", /* Re-aim (merge-w7-iommu-multi-device): has_dma_program() bool at A-D1-11 union */
            "shared-framewindowisnotdma-bound",
            "bounddmadomainisnotiommu-stamped",
            "deviceisnotattachedtothewindow",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }
        let iommu = flat(&read_anchor("kernel/src/iommu/mod.rs"));
        for needle in ["pubfnauthorize_domain_iova_span("] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing {needle}");
        }
        let lib = flat(&read_anchor(LIBVERIDIAN_RS));
        for needle in [
            "fnsharedframe_dma_program(",
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "inout(\"rdx\")0u64=>programmed",
        ] {
            assert!(lib.contains(needle), "libveridian missing {needle}");
        }
    }

    /// (h) Census cells + bookkeeping: the freeze doc re-aims, the §13
    /// row, the manifest rebake (arms 83 / members 85), the lib.rs
    /// wiring, the sidecar fields, and this lane's TRACK-U END row.
    #[test]
    fn census_cells_and_bookkeeping() {
        let freeze = read_anchor(FREEZE_MD);
        for needle in [
            "94 `pub const SYS_*` names over 85 rows",
            "85 dispatch arm-pattern members",
            "w6-sf-dma-program",
            "A-D1-8",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
        let decision = read_anchor(AMENDMENT);
        for needle in [
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "Surface touched",
            "row 84",
            "SYS_ERR_DMA_UNSUPPORTED",
            "context-table programming door",
        ] {
            assert!(decision.contains(needle), "amendment missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "arms = 84", /* Re-aim (merge-w7-sf-dma-unbind): dispatch census re-derived at merged tip *//* Re-aim (ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER arm */
            "members = 86", /* Re-aim (merge-w7-sf-dma-unbind): dispatch census re-derived at merged tip *//* Re-aim (ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER member */
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "w6-sf-dma-program",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w6_sf_dma_program;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w6-sf-dma-program", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "A-D1-8",
            "dma_programmed_device",
            "Out of scope",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
