//! REV pins — `rev/w6-sf-dma-program`, the hostile review of
//! `feat/w6-sf-dma-program` @ 7d0fbf31 (PR #77, A-D1-8
//! `SYS_SHAREDFRAME_DMA_PROGRAM`). Verdict REVISE — 0c/2M/0m/2n;
//! `docs/reviews/REVIEW_W6_SF_DMA_PROGRAM.md`. Every claim was
//! re-derived first-hand at source and re-executed on the host model —
//! the lane's own pins/doc/sidecar were treated as claims only.
//!
//! Expected-red `defect_*` pins name the fix contract — they fail at
//! this head and turn green on `corr/w6-sf-dma-program`:
//!
//! - `defect_M_w6dp_rev1_sweep_generation_blind` — the production
//!   sweep's `self.frame_object(install.frame.id)` id-only consult must
//!   go: `SharedInstall.frame` is a generation-exact handle (recorded
//!   contract at space.rs) and every sibling consult classifies through
//!   `slot_matches_handle` first. A recycled backing slot plants the
//!   NEW frame's hpa under the stale install's iova — wrong-hpa grant
//!   whose target holds no `dma_ref_count`.
//! - `defect_M_w6dp_rev2_protect_skips_dma_perms` — `SYS_SHAREDFRAME_PROTECT`
//!   rewrites only the PTE + the two cap-side records; the paired
//!   `DmaMapping.perms` (and its SLPT twin) keep the planted word. A
//!   demoted-to-RO page keeps the device write grant. Honest fix: the
//!   demote propagates to the claim row + twin, or refuses on a
//!   dma-bound window's installs.
//! - `defect_n_w6dp_rev3_domain_free_overclaim` — `drop_shared_dma_record`'s
//!   A-D1-8 comment claims domain free "dropped the hardware domain
//!   whole"; `free_dma_domain` drops only cap-side rows — the manager
//!   domain + SLPT rows persist dormant on the dead DID.
//! - `defect_n_w6dp_rev4_test_arm_blind_count` — the `cfg(test)` arm's
//!   blind `installed().iter().flatten().count()` counts installs whose
//!   backing died (production skips them) — out-count divergence.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DMA_PERM_READ, DMA_PERM_WRITE};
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
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const REVIEW: &str = "docs/reviews/REVIEW_W6_SF_DMA_PROGRAM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w6-sf-dma-program.cmd.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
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

    // ── verified-sound pins (re-derived, not trusted) ───────────────────

    /// (a) The door's cap-side refusal chain, re-executed — reserved-arg,
    /// missing/wrong-type/READ-only sf cap, unbound window, dead bound
    /// domain, unstamped domain, device-selector misses — every refuse
    /// precedes the first mutation (fail-closed gate ordering).
    #[test]
    fn verified_refusal_chain_fail_closed() {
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

        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 1),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, dest_cptr(30), dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        assert!(matches!(
            space.sharedframe_dma_program(root_h, gmem_cptr, dev_cptr, 0),
            Err(DmaDomainError::CapSpace(_))
        ));
        // Unbound window.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        // Bound but unstamped — attach is the only DID provenance.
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
        // Dead bound domain.
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        // Generation-exact rebind: the recycled domain slot's new
        // object programs only after its own stamp.
        let (dom2_id, dom2_cptr, _dh2) = minted_domain(&mut space, root, destination, 12);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("rebind to live domain");
        stamped(&mut space, dom2_id);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
    }

    /// (b) Program count + window stamp + idempotent re-run, then the
    /// map-commit claim row on the programmed window and its in-hold
    /// drain on unmap — the twin-discipline halves the model can show.
    #[test]
    fn verified_program_stamp_commit_drain() {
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
        // Idempotent.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        // Map on the programmed window commits the claim row at the
        // install's effective perms (RO install -> READ only).
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(hpa, FRAME_PHYS);
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == DMA_PERM_READ));
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // The door recounts the now-live install.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        // Unmap sweeps the install AND the claim row in-hold.
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (c) Source anchors for the claims verified at source: the
    /// subtractive drain is record-keyed with NO assignment consult
    /// (`unmap_domain_iova` takes domain+iova+len — F-IOMMU-1-13), the
    /// map side re-checks the assignment in-hold (m-35-2), the family's
    /// generation-exact backing consult exists on the sibling doors,
    /// the three cfg arms tile the build lattice, and the dispatch arm
    /// writes the count on the success leg only.
    #[test]
    fn verified_source_anchors() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "fnsharedframe_dma_program(",
            "dma_programmed_devices:[Option<u32>;MAX_DMA_PROGRAMMED_DEVICES]" /* Re-aim (merge-w7-iommu-multi-device): singular field widened to device-set array (A-D1-11) */,
            "crate::iommu::authorize_domain_iova_span(did,gpa_base,gpa_end-gpa_base)",
            "crate::iommu::map_domain_iova(",
            "crate::iommu::unmap_domain_iova(",
            "crate::iommu::attach_and_program_device(iommu_did,bdf)" /* Re-aim (merge-w7-iommu-multi-device): arg renamed at A-D1-11 union */,
            "domain.iommu_domain.is_some()&&!dma_programmed" /* Re-aim (merge-w7-iommu-multi-device): has_dma_program() bool at A-D1-11 union */,
            "install.leaf_pagesasu64*4096",
            "(install.map_flags&crate::syscall::FRAME_MAP_WRITE)!=0" /* Re-aim (merge-w7-dma-bind-perms): consult-first fallback leg */,
            // The sibling doors' generation-exact backing consult —
            // the convention F-1 names as the fix shape.
            "slot_matches_handle(CapType::Frame,m.frame)",
            // Parked arm is the exact negation of the production cfg.
            "not(all(feature=\"iommu-program\",feature=\"virtio\",feature=\"r02b-i1-logical-topology\"))",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }
        let iommu = flat(&read_anchor(IOMMU_RS));
        for needle in [
            "pubfnauthorize_domain_iova_span(",
            // m-35-2: the in-hold assignment re-check on the map leg.
            "ifmanager.assignment_domain(bdf)!=Some(domain)",
            // F-IOMMU-1-13: subtractive unmap carries no bdf consult —
            // the drain legs cannot wedge on a stale stamp.
            "pubfnunmap_domain_iova(domain:DmaDomainId,iova:Iova,len:u64,)",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing {needle}");
        }
        let disp = flat(&read_anchor(MOD_RS));
        for needle in [
            "abi::SYS_SHAREDFRAME_DMA_PROGRAM=>{",
            "space.sharedframe_dma_program(caller_root,frame.rdi,frame.rsi,frame.rdx,)",
            "frame.rdx=programmed;",
        ] {
            assert!(disp.contains(needle), "dispatch missing {needle}");
        }
    }

    /// (d) Census cells verified live: the manifest reproduces
    /// byte-identical (`arms = 83`/`members = 85` —
    /// `tools/freeze_manifest.py` re-emit matched at this head), and
    /// the claim-row shape `DmaMapping{perms}` exists for F-2's pin.
    #[test]
    fn verified_census_cells() {
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "arms = 84", /* Re-aim (merge-w7-sf-dma-unbind): dispatch census re-derived at merged tip *//* Re-aim (ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER arm */
            "members = 86", /* Re-aim (merge-w7-sf-dma-unbind): dispatch census re-derived at merged tip *//* Re-aim (ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER member */
            "SYS_SHAREDFRAME_DMA_PROGRAM",
        ] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let dd = flat(&read_anchor("kernel/src/dma_domain.rs"));
        assert!(
            dd.contains("pubperms:u8") || dd.contains("perms:u8"),
            "DmaMapping.perms field shape drifted"
        );
    }

    // ── expected-red defect pins ────────────────────────────────────────

    /// F-W6DP-REV-1 (M): the production sweep consults the install's
    /// backing by bare id — `self.frame_object(install.frame.id)` —
    /// against `SharedInstall.frame`'s generation-exact contract and
    /// the family convention (`slot_matches_handle(CapType::Frame,
    /// m.frame)` at protect/sweep). A recycled slot mis-programs the
    /// new frame's hpa. Green when the consult is generation-exact.
    #[test]
    fn defect_M_w6dp_rev1_sweep_generation_blind() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        assert!(
            !flat_space.contains("self.frame_object(install.frame.id)"),
            "F-W6DP-REV-1: the door's install sweep still resolves the \
             backing generation-blind — a recycled frame slot plants the \
             wrong hpa (see REVIEW_W6_SF_DMA_PROGRAM.md)"
        );
    }

    /// F-W6DP-REV-2 (M): `SYS_SHAREDFRAME_PROTECT` never narrows the
    /// paired `DmaMapping.perms` — the claim ledger's record of the
    /// install's rights (the model's SLPT-twin stand-in) keeps the
    /// planted R|W word across a demote. The fix contract: either the
    /// demote propagates to the claim row (and corr re-programs/drains
    /// the hardware twin), or protect refuses on a dma-bound window's
    /// installs — a refusal is honest, a silent wider grant is not.
    ///
    /// Expected-red pins run the body under `catch_unwind` and drop the
    /// model lock normally, so the expected panic cannot poison
    /// TEST_LOCK for the suite's later lock-holders.
    #[test]
    fn defect_M_w6dp_rev2_protect_skips_dma_perms() {
        let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            defect_M_w6dp_rev2_protect_skips_dma_perms_body,
        ));
        drop(guard);
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    fn defect_M_w6dp_rev2_protect_skips_dma_perms_body() {
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("RW install");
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
        let row_perms = |space: &CapabilitySpace| {
            space
                .dma_domain_object(dom_id)
                .unwrap()
                .mappings
                .iter()
                .find(|m| m.iova == GPA_BASE)
                .map(|m| m.perms)
        };
        assert_eq!(row_perms(&space), Some(DMA_PERM_READ | DMA_PERM_WRITE));
        // The demote: write -> read. Today it commits and the claim row
        // (the twin's model stand-in) keeps R|W.
        match space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0) {
            Ok(_) => assert_eq!(
                row_perms(&space),
                Some(DMA_PERM_READ),
                "F-W6DP-REV-2: demote committed but the domain claim row \
                 kept DMA_PERM_WRITE — the SLPT twin keeps the device's \
                 write grant on a guest-read-only page"
            ),
            Err(_) => {
                // Refusing the demote on a dma-bound window's installs
                // is an honest fix too — nothing silently diverges.
            }
        }
    }

    /// F-W6DP-REV-3 (n): `drop_shared_dma_record`'s comment claims
    /// domain free "dropped the hardware domain whole" —
    /// `free_dma_domain` drops the cap-side object and claim rows only;
    /// the manager domain + SLPT rows persist dormant (DID never
    /// reissued). Green when the comment names the dormant residue
    /// honestly.
    #[test]
    fn defect_n_w6dp_rev3_domain_free_overclaim() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        assert!(
            !flat_space.contains("domain'sownfreedroppedthehardwaredomainwhole"),
            "F-W6DP-REV-3: free_dma_domain does not drop the hardware \
             domain — twins persist dormant on the dead DID"
        );
    }

    /// F-W6DP-REV-4 (n): the `cfg(test)` arm's blind install count —
    /// `installed().iter().flatten().count()` — counts an install whose
    /// backing died, which production's sweep skips. Fixture: bound
    /// window -> map -> `SYS_DMA_UNMAP` the claim row (frees the
    /// `dma_ref_count` pin) -> destroy the vspace (records become
    /// dead-owner bookkeeping) -> remove the frame cap -> orphan sweep
    /// frees the frame -> the install record still lives on the window
    /// -> program must count 0, not 1. (Same `catch_unwind` guard-drop
    /// shape as rev2 — the expected panic cannot poison TEST_LOCK.)
    #[test]
    fn defect_n_w6dp_rev4_test_arm_blind_count() {
        let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            defect_n_w6dp_rev4_test_arm_blind_count_body,
        ));
        drop(guard);
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    fn defect_n_w6dp_rev4_test_arm_blind_count_body() {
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
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        // The domain holder's own unmap releases the claim row — the
        // window's install record is untouched (stale `m.dma` stays).
        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("domain unmap releases the claim row");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        // Kill the backing frame: vspace death makes the paired records
        // dead-owner bookkeeping, then the cap lift + orphan sweep frees
        // the frame object — the install record persists on the window.
        let vsp_gen = vmm::vspace_generation_of(PhysAddr::new(VSPACE_ROOT));
        vmm::destroy_vspace(PhysAddr::new(VSPACE_ROOT), vsp_gen, &space).expect("destroy vspace");
        space.test_remove_cap(root, FRAME_SLOT);
        CapabilitySpace::test_set_orphan_work_pending(true);
        let mut freed = false;
        for _ in 0..8 {
            space.drain_pending_reclaim_for();
            if space.frame_object(frame_id).is_none() {
                freed = true;
                break;
            }
        }
        assert!(freed, "the unclaimed backing frame must die in-model");
        assert_eq!(
            space.test_sharedframe_install_count(sf_id),
            1,
            "the stale install record still occupies the window"
        );
        // Production skips a dead-backed install; the model must not
        // count what the real door would refuse to program.
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamped_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0),
            "F-W6DP-REV-4: the test arm counted an install whose backing \
             frame is dead — production's sweep skips it"
        );
    }

    // ── bookkeeping ─────────────────────────────────────────────────────

    /// (e) This review's own wiring: pin mod at lib.rs END, MODS/ROWS
    /// sorted admits, the review doc, the sidecar, and the TRACK-U END
    /// row — census 494 = 493 + this review's row.
    #[test]
    fn bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w6_sf_dma_program;" || successor_admits(last_mod),
            "rev pin mod must sit at lib.rs END (or a successor admitted)"
        );
        let flat_lib = flat(&lib);
        for needle in ["\"r_rev_w6_sf_dma_program\"", "\"|rev-w6-sf-dma-program|\""] {
            assert!(flat_lib.contains(needle), "lib.rs missing {needle}");
        }
        let review = read_anchor(REVIEW);
        for needle in [
            "REVISE",
            "F-W6DP-REV-1",
            "F-W6DP-REV-2",
            "F-W6DP-REV-3",
            "F-W6DP-REV-4",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w6-sf-dma-program", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (corr-w6-sf-dma-program): +1 corr END row */ /* Re-aim (merge-w6-sf-dma-program): +3 w5-rights-narrowing END rows */ /* Re-aim (rev-w6-sf-dma-program): +1 review END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this review's END row)"
         /* heal (w25-heal-derived, r_rev_w6_sf_dma_program::bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| rev-w6-sf-dma-program |") || successor_admits(last_row));
    }
}
