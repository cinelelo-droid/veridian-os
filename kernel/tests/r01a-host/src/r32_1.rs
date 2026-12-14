//! Phase 32.1 — A-32-1 `SYS_GMEM_MAP_IOMEM` (row 74) + A-32-4
//! `SYS_DEVICE_CFG` (row 75) host pins: the claim-minted passthrough
//! doors, exercised end-to-end through the PRODUCTION `cap::space`
//! arms — real claim mints (IoMem page, VirtioDevice handle) against
//! the `GmemBackendState::ModelOnly` leaf seam and the `ECAM_TEST_SHADOW`
//! config-space backing.
//!
//! Pinned contract surface (PLAN-PHASE32 §Amendments verbatim):
//! - A-32-1: one claim-minted `size_bits==12` IoMem page → a UC leaf
//!   (the model backend's committed record carries `uc`); perms are
//!   READ|WRITE only (EXEC refused); gates = IoMem cap + WRITE + valid
//!   CDT + `owner_cspace_root == caller root`; P32-R7 exclusivity
//!   across ALL GuestMemory trackers (same-gmem alias refused too);
//!   `GMEM_UNMAP(gpa)` removes the leaf and releases exclusivity.
//! - A-32-4: dual handle resolution (working `VIRTIO_DEVICES` index →
//!   entry BDF; tagged-inert → packed-target PCI decode, non-PCI
//!   refused); reads reach any dword <0x1000; writes reach PCI_COMMAND
//!   masked to IO|MEM|BME|INTX_DISABLE (upper status half never sees
//!   RW1C bits); ownership = live claim generation + owner match.
//! - UC/WB tracker rules: an IoMem leaf never coalesces with a
//!   write-back neighbour; gpa overlap with EITHER class refuses.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::pci::ecam;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::syscall as abi;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};
    use crate::virtio::handoff::{self, register_device, reset_devices};
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const CLAIM_HANDLE_TAG: u64 = 1 << 48;
    /// The door's installed ECAM window: segment 0, every bus, at
    /// `ECAM_BASE` — the shadow's phys key derives from it.
    const ECAM_BASE: u64 = 0xE000_0000;
    /// The claimed PCI endpoint (working-handle pin).
    const CLAIMED_BDF: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    /// Second endpoint — registered but never claimed (the bound-gate
    /// lookalike pin).
    const UNCLAIMED_BDF: PciBdf = match PciBdf::new(0, 0, 5, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    /// Endpoint claimed with NO handoff entry (tagged-inert pin).
    const INERT_BDF: PciBdf = match PciBdf::new(0, 0, 6, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    /// The PCI records' declared MMIO base — each endpoint's window
    /// sits at `BAR_PHYS + device*0x1000` (dev 4 ⇒ 0xFE844000).
    const BAR_PHYS: u64 = 0xFE84_0000;
    /// The CLAIMED endpoint's actual window phys (the minted IoMem
    /// frame's `phys_base`).
    const CLAIMED_WINDOW_PHYS: u64 = BAR_PHYS + 4 * 0x1000;
    /// The platform record's declared MMIO page.
    const PLAT_PHYS: u64 = 0xFE85_0000;
    const PLAT_DEV_ID: u64 = 0;
    /// Guest-physical bases the pins map at (kept disjoint from the
    /// WB window pages at 0x2_0000).
    const IOMEM_GPA: u64 = 0x40_0000;
    const IOMEM_GPA_B: u64 = 0x40_1000;

    fn dev_bdf(b: PciBdf) -> Bdf {
        Bdf {
            segment: b.segment(),
            bus: b.bus(),
            device: b.device(),
            function: b.function(),
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

    /// The door MCFG the kernel installs from the boot table — host
    /// installs it directly on the door static.
    fn install_door_mcfg() {
        let mut entries = heapless::Vec::new();
        entries
            .push(crate::acpi::mcfg::McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("one mcfg entry");
        ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// The ECAM dword phys key for `bdf`/`offset` under `ECAM_BASE`
    /// (bus 0 of the segment's range ⇒ no bus offset term).
    fn ecam_phys(bdf: PciBdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.device() as u64) << 15)
            + ((bdf.function() as u64) << 12)
            + offset as u64
    }

    fn seed_shadow(phys: u64, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn shadow_get(phys: u64) -> Option<u32> {
        ecam::ECAM_TEST_SHADOW
            .lock()
            .iter()
            .find(|e| e.0 == phys)
            .map(|e| e.1)
    }

    /// Inventory: three PCI endpoints (claimed/inert + lookalike), each
    /// with the one-page claimable MMIO window; one platform record
    /// (the non-PCI handle pin).
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for bdf in [CLAIMED_BDF, UNCLAIMED_BDF, INERT_BDF] {
            tree.register_device(
                PlatformDevice::new(
                    DeviceId::Pci(bdf),
                    DeviceType::Generic(0x30),
                    DeviceCapabilities::from_bits(0),
                    InterruptSource::PciMsi { bdf, message: 0 },
                )
                .try_with_mmio_window(BAR_PHYS + (bdf.device() as u64) * 0x1000, 0x1000)
                .expect("mmio window"),
            )
            .expect("endpoint registers");
        }
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, PLAT_DEV_ID),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(PLAT_PHYS, 0x1000)
            .expect("platform mmio window"),
        )
        .expect("platform device registers");
        Box::leak(Box::new(tree))
    }

    /// Resets every shared table the doors consult when the test ends.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            reset_devices();
            ecam::ECAM_TEST_SHADOW.lock().clear();
            ecam::reset_door_mcfg();
            vm::GMEM_BACKEND_TRACE.lock().clear();
        }
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// SystemManager caller root (self cap at slot 0), reset claim
    /// tables, installed inventory + door MCFG.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        ecam::reset_door_mcfg();
        vm::GMEM_BACKEND_TRACE.lock().clear();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(authored_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    fn register_virtio(pci: PciBdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = dev_bdf(pci);
        register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            dev_bdf(pci),
        )
        .expect("virtio entry registers")
    }

    /// Claim `target` (packed ns|id) into the caller's own root, window
    /// at `base_slot`, anchor at slot 30. Returns the claim generation.
    fn claim_into_root(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        target: u64,
        base_slot: u64,
    ) -> u32 {
        space
            .device_claim(caller_cap, target, 0, base_slot, 0, 30)
            .expect("claim succeeds")
    }

    /// Find the first cap of `cap_type` in the claim window.
    fn window_cap(
        space: &CapabilitySpace,
        cnode: u64,
        base: u64,
        cap_type: CapType,
    ) -> (u64, Capability) {
        for slot in base..base + 6 {
            if let Some(cap) = space.test_slot_cap(cnode, slot as usize) {
                if cap.cap_type == cap_type {
                    return (slot, cap);
                }
            }
        }
        panic!("no {:?} cap in the claim window", cap_type);
    }

    /// A claimed PCI endpoint + its minted caps. `register` installs a
    /// live VIRTIO_DEVICES entry first ⇒ the working handle; `false`
    /// keeps the tagged-inert encoding.
    fn claimed_device(register: bool) -> (Box<CapabilitySpace>, u64, Capability, u64, u64) {
        let (mut space, root, caller_cap) = fresh_space();
        install_door_mcfg();
        if register {
            register_virtio(CLAIMED_BDF);
        }
        claim_into_root(&mut space, &caller_cap, packed(0, pci_claim_id(CLAIMED_BDF)), 10);
        let (iomem_slot, _) = window_cap(&space, root, 10, CapType::IoMem);
        let (handle_slot, _) = window_cap(&space, root, 10, CapType::VirtioDevice);
        (space, root, caller_cap, iomem_slot, handle_slot)
    }

    // ── GuestMemory fixture (r30_2 shape) ───────────────────────────

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Vm + derived GuestMemory under `destination` (root slot 2).
    /// `authority_slot`/`vm_slot`/`gmem_slot` are slots inside
    /// `destination`. Returns the gmem *cptr* (root-addressed).
    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        authority_slot: usize,
        vm_slot: usize,
        gmem_slot: usize,
    ) -> u64 {
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                authority_slot,
                crate::platform::device_tree::AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(authority_slot as u64),
                2,
                vm_slot,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        space
            .vm_derive_gmem(
                crate::cnode_h(&*space, root),
                dest_cptr(vm_slot as u64),
                2,
                gmem_slot,
            )
            .expect("derive gmem");
        dest_cptr(gmem_slot as u64)
    }

    const RW: u8 = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

    // ── A-32-1 pins ─────────────────────────────────────────────────

    /// The door commits the claim-minted IoMem page as a UC leaf: one
    /// tracker interval marked `uc`, and the model backend's commit
    /// record carries the uncacheable flag + the requested perms.
    #[test]
    fn iomem_map_commits_a_uc_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, iomem_slot, _h) = claimed_device(true);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA, RW)
            .expect("iomem page maps");

        let gmem_id = space
            .test_slot_cap(
                space.test_slot_cap(root, 2).unwrap().object_ref,
                8,
            )
            .unwrap()
            .object_ref;
        let gmem = space.gmem_object(gmem_id).expect("gmem object");
        assert_eq!(gmem.mappings.len(), 1);
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, IOMEM_GPA);
        assert_eq!(iv.hpa_base, CLAIMED_WINDOW_PHYS);
        assert_eq!(iv.len_pages, 1);
        assert_eq!(iv.perms, RW);
        assert!(iv.uc, "the interval is marked UC — a UC leaf, not WB");

        let trace = vm::GMEM_BACKEND_TRACE.lock();
        let rec = trace.iter().last().expect("backend commit record");
        assert_eq!(rec.gpa_base, IOMEM_GPA);
        assert_eq!(rec.hpa_base, CLAIMED_WINDOW_PHYS);
        assert_eq!(rec.len_bytes, 4096);
        assert_eq!(rec.perms, RW);
        assert!(rec.uc, "the backend leaf carries the UC memory type");
        drop(trace);

        // The production NPT leaf-writer must emit PWT|PCD for the UC
        // combinator — the K-class read-back is later; the H pin holds
        // the emission on the source.
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        assert!(
            svm.contains("bits |= NPT_PWT | NPT_PCD"),
            "pte_bits emits PWT|PCD for the UC leaf"
        );
        assert!(
            svm.contains("NPT_PERM_MEM_UC"),
            "the abstract UC selector exists on NptPerms"
        );
    }

    /// EXEC is refused on the door; the tracker commits nothing.
    #[test]
    fn iomem_map_refuses_exec_and_reserved_perms() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, iomem_slot, _h) = claimed_device(true);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        for perms in [
            RW | abi::GMAP_PERM_EXEC as u8,
            abi::GMAP_PERM_EXEC as u8,
            abi::GMAP_PERM_READ as u8 | abi::GMAP_PERM_EXEC as u8,
        ] {
            assert!(
                matches!(
                    space.gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA, perms),
                    Err(VmmError::InvalidArgument(_))
                ),
                "perms {perms:#x} with EXEC must refuse"
            );
        }
        assert!(
            matches!(
                space.gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA, 0),
                Err(VmmError::InvalidArgument(_))
            ),
            "zero perms refuse"
        );
        let gmem_id = space
            .test_slot_cap(space.test_slot_cap(root, 2).unwrap().object_ref, 8)
            .unwrap()
            .object_ref;
        assert!(space.gmem_object(gmem_id).unwrap().mappings.is_empty());
    }

    /// Ownership gate: the IoMem page's `owner_cspace_root` must BE the
    /// caller's root. A foreign root holding copies of BOTH caps
    /// refuses; a dead claim generation refuses at the CDT liveness
    /// gate.
    #[test]
    fn iomem_map_refuses_foreign_root_and_dead_generation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, iomem_slot, _h) = claimed_device(true);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        // Foreign root `other` holds a copy of the gmem cap AND of the
        // IoMem cap — the copies resolve under it; the owner gate must
        // still refuse (owner = root).
        let other = space.test_create_cnode(6).expect("other CNode");
        let other_h = space
            .test_handle_for(CapType::CNode, other)
            .expect("other handle");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, other),
            )
            .expect("other cnode cap");
        space
            .test_copy_cap(root, gmem_cptr, 3, 5)
            .expect("gmem cap copy into other");
        space
            .test_copy_cap(root, iomem_slot, 3, 6)
            .expect("iomem cap copy into other");
        assert!(
            matches!(
                space.gmem_map_iomem(other_h, 5, 6, IOMEM_GPA, RW),
                Err(VmmError::CapSpace(_))
            ),
            "a foreign root must not map the claim's IoMem page"
        );
        // And under the true root the same call succeeds — the refusal
        // was ownership, not shape.
        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA, RW)
            .expect("owner maps");

        // Dead generation: anchor revoke kills every claim cap's CDT
        // edge — the door fails closed on the stale cap (a dead-edge
        // cap resolves as no cap at the slot lookup).
        space.revoke_cap_in_slot(root, 30).expect("anchor revoke");
        assert!(
            matches!(
                space.gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA_B, RW),
                Err(VmmError::CapSpace(_))
            ),
            "a dead claim generation refuses"
        );
    }

    /// P32-R7 exclusivity: one IoMem page ↔ at most ONE GuestMemory —
    /// a second gmem's map and a same-gmem second gpa both refuse, and
    /// `GMEM_UNMAP` releases the page.
    #[test]
    fn iomem_map_is_exclusive_across_gmems_and_releases_on_unmap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, iomem_slot, _h) = claimed_device(true);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        // A second Vm + GuestMemory — authority cap in its own slot.
        let destination = space.test_slot_cap(root, 2).unwrap().object_ref;
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                12,
                crate::platform::device_tree::AuthorityGrantClass::VmHosting,
            )
            .expect("second authority");
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(12),
                2,
                13,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("second vm");
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(13), 2, 14)
            .expect("second gmem");
        let gmem2_cptr = dest_cptr(14);
        let _ = destination;
        let root_h = crate::cnode_h(&*space, root);

        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA, RW)
            .expect("first map commits");

        // Same gmem, different gpa — the hpa is already mapped.
        assert!(
            matches!(
                space.gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA_B, RW),
                Err(VmmError::InvalidMapping(_))
            ),
            "a same-gmem alias refuses (P32-R7)"
        );
        // The second GuestMemory refuses the same page.
        assert!(
            matches!(
                space.gmem_map_iomem(root_h, gmem2_cptr, iomem_slot, IOMEM_GPA_B, RW),
                Err(VmmError::InvalidMapping(_))
            ),
            "a second GuestMemory refuses the mapped page"
        );

        // Row-55 GPA-keyed unmap removes the UC leaf uniformly and
        // releases exclusivity — the second gmem may then map it.
        space
            .gmem_unmap(root_h, gmem_cptr, IOMEM_GPA)
            .expect("unmap the leaf");
        space
            .gmem_map_iomem(root_h, gmem2_cptr, iomem_slot, IOMEM_GPA_B, RW)
            .expect("post-unmap map commits under the other gmem");
        let gmem_id = space
            .test_slot_cap(destination, 14)
            .unwrap()
            .object_ref;
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert_eq!(gmem.mappings.len(), 1);
        assert!(gmem.mappings[0].uc);
        assert_eq!(gmem.mappings[0].gpa_base, IOMEM_GPA_B);
    }

    /// GMAP-vs-IOMEM interval rules: a UC leaf refuses a gpa already
    /// covered by a WB interval (interior and boundary), a WB commit
    /// refuses a gpa covered by the UC leaf, and adjacency never
    /// coalesces across the memory-type boundary.
    #[test]
    fn iomem_and_wb_intervals_respect_overlap_and_never_coalesce() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, iomem_slot, _h) = claimed_device(true);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        let gmem_id = space
            .test_slot_cap(space.test_slot_cap(root, 2).unwrap().object_ref, 8)
            .unwrap()
            .object_ref;

        // A 2-page WB interval at 0x2_0000 (frames at root slots 20/21
        // give a contiguous hpa run).
        for i in 0..2usize {
            space.test_create_frame(root, 20 + i).expect("wb frame");
        }
        space
            .gmem_map(root_h, gmem_cptr, 20, 0x2_0000, 1)
            .expect("wb page 0");
        space
            .gmem_map(root_h, gmem_cptr, 21, 0x2_1000, 1)
            .expect("wb page 1 (coalesces)");
        assert_eq!(space.gmem_object(gmem_id).unwrap().mappings.len(), 1);

        // Interior hit.
        assert!(matches!(
            space.gmem_map_iomem(root_h, gmem_cptr, iomem_slot, 0x2_1000, RW),
            Err(VmmError::InvalidMapping(_))
        ));
        // Boundary hit (the interval's first gpa).
        assert!(matches!(
            space.gmem_map_iomem(root_h, gmem_cptr, iomem_slot, 0x2_0000, RW),
            Err(VmmError::InvalidMapping(_))
        ));

        // Adjacent AFTER the WB interval commits — and stays a SECOND
        // interval: UC never coalesces with WB.
        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, 0x2_2000, RW)
            .expect("adjacent iomem commits");
        {
            let gmem = space.gmem_object(gmem_id).unwrap();
            assert_eq!(gmem.mappings.len(), 2, "no UC/WB coalescing");
            assert!(!gmem.mappings[0].uc);
            assert!(gmem.mappings[1].uc);
            assert_eq!(gmem.mappings[1].gpa_base, 0x2_2000);
            assert_eq!(gmem.mappings[1].hpa_base, CLAIMED_WINDOW_PHYS);
        }
        // Symmetric: a WB map onto the UC leaf's gpa refuses.
        space.test_create_frame(root, 40).expect("extra wb frame");
        assert!(matches!(
            space.gmem_map(root_h, gmem_cptr, 40, 0x2_2000, 1),
            Err(VmmError::InvalidMapping(_))
        ));

        // Unmap the leaf; the WB interval is untouched.
        space
            .gmem_unmap(root_h, gmem_cptr, 0x2_2000)
            .expect("unmap leaf");
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].gpa_base, 0x2_0000);
        assert!(!gmem.mappings[0].uc);
    }

    /// Shape refusals: a non-IoMem cap in the IoMem slot and a
    /// non-GuestMemory cap in the gmem slot refuse before any tracker
    /// work; the door's `size_bits == 12` gate is source-pinned.
    #[test]
    fn iomem_map_refuses_wrong_cap_types_and_the_shape_gate_is_pinned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, iomem_slot, handle_slot) = claimed_device(true);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        // A VirtioDevice handle is not an IoMem cap.
        assert!(matches!(
            space.gmem_map_iomem(root_h, gmem_cptr, handle_slot, IOMEM_GPA, RW),
            Err(VmmError::CapSpace(_))
        ));
        // An ordinary Frame cap is not an IoMem cap.
        space.test_create_frame(root, 40).expect("frame");
        assert!(matches!(
            space.gmem_map_iomem(root_h, gmem_cptr, 40, IOMEM_GPA, RW),
            Err(VmmError::CapSpace(_))
        ));
        // The IoMem cap is not a GuestMemory cap.
        assert!(matches!(
            space.gmem_map_iomem(root_h, iomem_slot, iomem_slot, IOMEM_GPA, RW),
            Err(VmmError::CapSpace(_))
        ));
        assert!(
            space
                .gmem_map_iomem(root_h, 0x7777, iomem_slot, IOMEM_GPA, RW)
                .is_err(),
            "an unresolvable gmem cptr refuses"
        );

        let arm = read_anchor("kernel/src/cap/space.rs");
        assert!(
            arm.contains("frame.size_bits() != crate::syscall::FRAME_OBJECT_SIZE_BITS_4K"),
            "the door belts the one-page claimable shape"
        );
    }

    // ── A-32-4 pins ─────────────────────────────────────────────────

    /// Working-handle read: the minted `VIRTIO_DEVICES` index resolves
    /// the entry's BDF and reads any dword through the door MCFG.
    #[test]
    fn device_cfg_reads_through_the_working_handle() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, handle_slot) = claimed_device(true);
        let root_h = crate::cnode_h(&*space, root);

        // Seed two dwords of the endpoint's config space.
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x00), 0x1234_1043); // vendor/device
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x3c), 0x0000_020b); // intx pin/line

        assert_eq!(
            space.device_cfg(root_h, handle_slot, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
            Ok(0x1234_1043),
            "read dword 0 returns the seeded vendor/device"
        );
        assert_eq!(
            space.device_cfg(root_h, handle_slot, 0x3c, abi::DEVICE_CFG_DIR_READ, 0),
            Ok(0x0000_020b),
            "any dword offset below 0x1000 is readable"
        );
        // An unseeded (absent) dword reads back all-ones — the ECAM
        // no-device convention.
        assert_eq!(
            space.device_cfg(root_h, handle_slot, 0x80, abi::DEVICE_CFG_DIR_READ, 0),
            Ok(u32::MAX as u64)
        );
    }

    /// Tagged-inert handle: the packed-target decode resolves the PCI
    /// namespace — reads work without any VIRTIO_DEVICES entry.
    #[test]
    fn device_cfg_reads_through_the_tagged_inert_handle() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, _h) = claimed_device(false);
        let root_h = crate::cnode_h(&*space, root);
        let handle = space.test_slot_cap(root, 11).expect("handle cap");
        assert_eq!(handle.cap_type, CapType::VirtioDevice);
        assert_eq!(
            handle.object_ref,
            packed(0, pci_claim_id(CLAIMED_BDF)) | CLAIM_HANDLE_TAG,
            "precondition: the tagged-inert encoding is preserved"
        );

        seed_shadow(ecam_phys(CLAIMED_BDF, 0x08), 0xDEAD_BEEF);
        assert_eq!(
            space.device_cfg(root_h, 11, 0x08, abi::DEVICE_CFG_DIR_READ, 0),
            Ok(0xDEAD_BEEF),
            "the packed-target decode reaches the claimed BDF"
        );
    }

    /// The write leg is the PCI_COMMAND mask only — RMW preserves
    /// off-mask command bits and never writes the RW1C status half.
    #[test]
    fn device_cfg_write_is_masked_rmw_on_pci_command() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, handle_slot) = claimed_device(true);
        let root_h = crate::cnode_h(&*space, root);

        // Status bits asserted + an off-mask command bit (bit 6).
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x04), 0xDEAD_0040);
        assert_eq!(
            space.device_cfg(
                root_h,
                handle_slot,
                abi::PCI_COMMAND_CFG_OFFSET,
                abi::DEVICE_CFG_DIR_WRITE,
                abi::PCI_COMMAND_DOOR_MASK,
            ),
            Ok(0)
        );
        let phys = ecam_phys(CLAIMED_BDF, 0x04);
        let committed = shadow_get(phys).expect("shadow write");
        assert_eq!(
            committed, 0x447,
            "door write = (cmd & !mask) | (value & mask), status half = 0 \
             (RW1C bits never cleared); off-mask bit 6 preserved"
        );

        // Clearing bits works the same way: value=0 ⇒ cmd := 0x40.
        assert_eq!(
            space.device_cfg(
                root_h,
                handle_slot,
                abi::PCI_COMMAND_CFG_OFFSET,
                abi::DEVICE_CFG_DIR_WRITE,
                0,
            ),
            Ok(0)
        );
        assert_eq!(shadow_get(phys), Some(0x40));
    }

    /// Write-mask refusals: a non-COMMAND offset, an off-mask bit, a
    /// BAR write, a non-dword-aligned offset, an out-of-space offset,
    /// and an out-of-contract direction each refuse with no write.
    #[test]
    fn device_cfg_write_refusals_are_typed_and_write_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, handle_slot) = claimed_device(true);
        let root_h = crate::cnode_h(&*space, root);
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x04), 0x0000_0000);

        for (offset, dir, value, why) in [
            (0x10u64, abi::DEVICE_CFG_DIR_WRITE, 0x7u64, "a BAR offset refuses"),
            (0x04, abi::DEVICE_CFG_DIR_WRITE, 0x8, "off-mask command bit"),
            (0x04, abi::DEVICE_CFG_DIR_WRITE, 0xFFFF, "status-half bits set"),
            (0x04, abi::DEVICE_CFG_DIR_WRITE, 1u64 << 32, "value exceeds a dword"),
            (0x06, abi::DEVICE_CFG_DIR_WRITE, 0x7, "unaligned offset"),
            (0x1000, abi::DEVICE_CFG_DIR_READ, 0, "offset out of config space"),
            (0x04, 2, 0, "direction out of contract"),
        ] {
            assert!(
                matches!(
                    space.device_cfg(root_h, handle_slot, offset, dir, value),
                    Err(ClaimError::Invalid(_))
                ),
                "{why} must refuse Invalid"
            );
        }
        assert_eq!(
            shadow_get(ecam_phys(CLAIMED_BDF, 0x04)),
            Some(0),
            "no refused call wrote the shadow"
        );
    }

    /// Ownership: a foreign root holding copies of the handle refuses;
    /// a bound-handle lookalike (a minted VIRTIO_BIND handle with no
    /// claim binding) refuses at the binding gate; a dead generation
    /// refuses at CDT liveness.
    #[test]
    fn device_cfg_refuses_foreign_root_unbound_and_dead_handles() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, handle_slot) = claimed_device(true);
        let root_h = crate::cnode_h(&*space, root);

        // Foreign root with a copy of the handle.
        let other = space.test_create_cnode(6).expect("other CNode");
        let other_h = space
            .test_handle_for(CapType::CNode, other)
            .expect("other handle");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, other),
            )
            .expect("other cnode cap");
        space
            .test_copy_cap(root, handle_slot, 3, 6)
            .expect("handle copy into other");
        assert!(
            matches!(
                space.device_cfg(other_h, 6, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
                Err(ClaimError::CapPlumbing(_))
            ),
            "a foreign root's copied handle refuses"
        );

        // A bound-handle lookalike: mint the UNCLAIMED entry's device
        // cap — a real VirtioDevice handle with no claim binding.
        let index = register_virtio(UNCLAIMED_BDF);
        let forged = handoff::mint_device_capability(index, CapRights::RW)
            .expect("mint lookalike");
        space
            .test_insert_cap(root, 20, forged)
            .expect("lookalike installs");
        assert!(
            matches!(
                space.device_cfg(root_h, 20, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
                Err(ClaimError::CapPlumbing(_))
            ),
            "an unbound VIRTIO_BIND-style handle refuses at the binding gate"
        );

        // Dead generation: anchor revoke → the handle's edge is dead.
        space.revoke_cap_in_slot(root, 30).expect("anchor revoke");
        assert!(
            matches!(
                space.device_cfg(root_h, handle_slot, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
                Err(ClaimError::CapPlumbing(_))
            ),
            "a dead claim generation refuses"
        );
    }

    /// A tagged-inert handle decoding to a NON-PCI target refuses
    /// Invalid — platform-namespace claims mint handles whose packed
    /// target is not `DeviceId::Pci`.
    #[test]
    fn device_cfg_refuses_the_non_pci_tagged_target() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        install_door_mcfg();
        claim_into_root(
            &mut space,
            &caller_cap,
            packed(1, PLAT_DEV_ID),
            10,
        );
        let (handle_slot, handle) = window_cap(&space, root, 10, CapType::VirtioDevice);
        let root_h = crate::cnode_h(&*space, root);
        assert_eq!(handle.cap_type, CapType::VirtioDevice);
        assert_ne!(handle.object_ref & CLAIM_HANDLE_TAG, 0);
        assert!(
            matches!(
                space.device_cfg(root_h, handle_slot, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
                Err(ClaimError::Invalid(_))
            ),
            "a non-PCI packed target refuses at decode"
        );
    }

    /// Missing door MCFG ⇒ the ECAM leg can't resolve ⇒ the typed
    /// device-unknown band.
    #[test]
    fn device_cfg_without_door_mcfg_reports_device_unknown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // claimed_device(false) skips install — do it manually.
        let (mut space, root, caller_cap) = fresh_space();
        claim_into_root(&mut space, &caller_cap, packed(0, pci_claim_id(INERT_BDF)), 10);
        let (handle_slot, _h) = window_cap(&space, root, 10, CapType::VirtioDevice);
        let root_h = crate::cnode_h(&*space, root);
        let err = space
            .device_cfg(root_h, handle_slot, 0x00, abi::DEVICE_CFG_DIR_READ, 0)
            .expect_err("no door MCFG installed");
        assert_eq!(err, ClaimError::Unknown);
        assert_eq!(err.as_return_code(), abi::SYS_ERR_DEVICE_UNKNOWN);
    }

    /// An inactive entry behind a working handle refuses — the claim
    /// minted while the entry was live, the entry was revoked under it.
    #[test]
    fn device_cfg_refuses_an_inactive_working_entry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, handle_slot) = claimed_device(true);
        let root_h = crate::cnode_h(&*space, root);
        let handle = space.test_slot_cap(root, handle_slot as usize).unwrap();
        handoff::revoke_device(handle.object_ref).expect("entry revokes");
        assert_eq!(
            space.device_cfg(root_h, handle_slot, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
            // Re-aim (orch4-triage): a23a635b2 (corr-w25-virtio F-VIO-1) frees the
            // table slot on revoke, so the handle now names no entry at all
            // (CapPlumbing) instead of an inactive one (Unknown); both refuse.
            // Re-aim (orch4-dev): the devhandle lane's resolver refuses a vacant
            // slot before the BDF lookup -- the typed stale-handle refusal.
            Err(ClaimError::CapPlumbing("device cfg handle is stale (slot reused)")),
            "a revoked entry's working handle resolves no live BDF"
        );
    }
    /// F-VIO-1 residue (lane devhandle): a revoked entry's slot is reused
    /// by a DIFFERENT device; the stale working handle (CDT edge, claim
    /// binding and owner all still live -- teardown never walks the CDT)
    /// must NOT resolve to the new device. Pre-fix `device_cfg` read the
    /// new entry's BDF through the old claim's authority.
    #[test]
    fn device_cfg_stale_handle_never_resolves_a_reused_slot() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap, _i, handle_slot) = claimed_device(true);
        let root_h = crate::cnode_h(&*space, root);
        let handle = space.test_slot_cap(root, handle_slot as usize).unwrap();
        let old_idx = handle.object_ref;
        handoff::revoke_device(old_idx).expect("entry revokes");
        // A different function re-registers into the freed slot.
        register_virtio(UNCLAIMED_BDF);
        assert_eq!(
            handoff::entry_index_for_bdf(dev_bdf(UNCLAIMED_BDF)),
            Some(old_idx as usize),
            "the freed slot is reused by the new device"
        );
        seed_shadow(ecam_phys(UNCLAIMED_BDF, 0x00), 0xBEEF_1AF4);
        assert_eq!(
            space.device_cfg(root_h, handle_slot, 0x00, abi::DEVICE_CFG_DIR_READ, 0),
            Err(ClaimError::CapPlumbing("device cfg handle is stale (slot reused)")),
            "a stale handle never reads the new tenant's config space"
        );
        assert_eq!(
            space.device_cfg(
                root_h,
                handle_slot,
                abi::PCI_COMMAND_CFG_OFFSET,
                abi::DEVICE_CFG_DIR_WRITE,
                abi::PCI_COMMAND_DOOR_MASK,
            ),
            Err(ClaimError::CapPlumbing("device cfg handle is stale (slot reused)")),
            "nor writes it"
        );
        assert!(
            !crate::cap::space::virtio_handle_names_live_entry(&handle),
            "the shared resolver (syscall lookup + DMA doors) refuses it too"
        );
    }
}
