//! Lane `w5-sharedframe-uc-iomem` — A-D1-7 UC/IoMem-backed SharedFrame
//! window pages (amendment
//! `docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md`). Closes the
//! first out-of-scope residual A-D1-1 named ("UC/IoMem-backed pages —
//! map refuses today"): `sharedframe_derive`'s coverage sweep and
//! `sharedframe_map`'s resolution are class-blind — a committed UC
//! interval (the `SYS_GMEM_MAP_IOMEM` leaf over a claim-minted IoMem
//! object) backs a window page exactly like guest RAM, and the
//! committed PTE carries the device-memory cache attribute —
//! PWT|PCD, or the PAT select under the door's existing
//! `FRAME_MAP_WC` bit (the SYS_VSPACE_MAP_FRAME MMIO precedent;
//! `PAT_LARGE` at bit 12 for the huge PDE since bit 7 is PS there).
//! `sharedframe_protect` re-derives the memory type per install from
//! `SharedInstall.uc` + the demoted rights word — a UC install never
//! comes back write-back.
//!
//! Wire shape unchanged: same doors, same registers, same `map_flags`
//! alphabet (KNOWN_BITS|HUGE) — FRAME_MAP_WC gains a real effect only
//! where it had none (UC-backed installs); on RAM-backed installs it
//! stays accepted-but-unattributed, the pre-amendment surface kept
//! verbatim. No new cap type, no new door, no reserved row consumed.
//!
//! Refusal shapes preserved: a UC-covered page WITHOUT a live
//! frame-registry object at its leaf base still fails the
//! phys_base+size_bits identity (IoMem objects live in `self.frames`
//! so the discipline carries verbatim — the install granule is the
//! backing object's own `size_bits`, so a 4 KiB install inside a
//! coarser IoMem chunk refuses); a RAM/UC seam inside a huge extent
//! fails the uniform-type conjunct (one PDE carries ONE cache
//! attribute); a hole is still a hole.
//!
//! Software-model evidence only — no hardware claim. The acceptance
//! leg runs the REAL mint path: a claimed PCI endpoint mints the
//! IoMem cap, `gmem_map_iomem` commits the UC interval, the window
//! derives + installs over it. The unit legs hand-build `GmemMapping`
//! rows (the committed-interval shape `gmem_map_iomem` itself records,
//! `uc` flag set) over live `test_create_frame{,_2m}` objects — the
//! frame registry is class-blind so the phys_base+size_bits identity
//! is identical for a cap-minted IoMem object.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::mm::vmm;
    use crate::pci::ecam;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::platform::device_tree::{DeviceId, DeviceTree, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::syscall as abi;
    use crate::virtio::handoff::reset_devices;
    use crate::vm::{self, GmemBackendState, GmemMapping, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_UC_IOMEM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w5-sharedframe-uc-iomem.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const USER_VA2: u64 = 0x0000_0040_1000;
    const VA_HUGE_UC: u64 = 0x0000_0080_0000;

    /// Guest-physical bases under the model VM's gmem.
    const GPA_A: u64 = 0x0000_0000_0040_0000;
    /// The claim-path window's gpa — same as the committed UC leaf.
    const IOMEM_GPA: u64 = 0x40_0000;

    /// Backing phys bases — `test_create_frame`/`test_create_frame_2m`
    /// lay frames at 0x1_0000_0000+slot*4K / 0x2_0000_0000+slot*2M.
    const F4K_SLOT: usize = 7;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F4K_SLOT_B: usize = 8;
    const F4K_PHYS_B: u64 = 0x1_0000_0000 + (F4K_SLOT_B as u64) * 0x1000;
    const F2M_SLOT: usize = 5;
    const F2M_PHYS: u64 = 0x2_0000_0000 + (F2M_SLOT as u64) * 0x20_0000;
    const HUGE: u64 = 0x20_0000;

    /// The claimed endpoint + its minted IoMem window (the door's own
    /// declared-MCA fixture shape — BAR_PHYS + dev·4 KiB).
    const CLAIMED_BDF: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    const BAR_PHYS: u64 = 0xFE84_0000;
    const CLAIMED_WINDOW_PHYS: u64 = BAR_PHYS + 4 * 0x1000;
    const ECAM_BASE: u64 = 0xE000_0000;

    const RW_FLAGS: u64 = abi::FRAME_MAP_WRITE;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;
    const WC: u64 = abi::FRAME_MAP_WC;
    const PERMS_RW: u8 = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

    /// Model PTE flag words (`crate::mm::vmm::PageFlags`):
    /// PRESENT|USER|NO_EXECUTE(+WRITABLE), plus the A-D1-7 attribute
    /// legs — PWT(bit3)|PCD(bit4) for strong-UC, PAT(bit7) for WC on a
    /// 4 KiB leaf, PAT_LARGE(bit12) for WC on a PDE (bit 7 is PS
    /// there), and the model records `|1<<7` for any huge leaf.
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);
    const PTE_UC_RO: u64 = PTE_RO | (1 << 3) | (1 << 4);
    const PTE_UC_RW: u64 = PTE_RW | (1 << 3) | (1 << 4);
    const PTE_WC_RW: u64 = PTE_RW | (1 << 7);
    const PTE_UC_HUGE_RW: u64 = PTE_UC_RW | (1 << 7);
    const PTE_WC_HUGE_RW: u64 = PTE_RW | (1 << 12) | (1 << 7);

    // ── Space fixture — SystemManager root (the claim door's profile)
    //    so the acceptance leg can run the real IoMem mint path.

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

    /// The door MCFG the kernel installs from the boot table.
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

    /// One PCI endpoint declaring the one-page MMIO window this lane's
    /// acceptance leg claims — r32_1's inventory shape minus the
    /// devices nothing here consults.
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::Pci(CLAIMED_BDF),
                DeviceType::Generic(0x30),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: CLAIMED_BDF,
                    message: 0,
                },
            )
            .try_with_mmio_window(CLAIMED_WINDOW_PHYS, 0x1000)
            .expect("mmio window"),
        )
        .expect("endpoint registers");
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

    /// SystemManager caller root (self cap at slot 0); every shared
    /// table the doors consult reset; the model vspace registry
    /// flushed so committed installs don't leak across fixtures.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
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

    /// The claim-minted path: real `SYS_DEVICE_CLAIM` semantics on the
    /// model endpoint mint the IoMem cap into the caller's root window.
    /// Returns the space, root, and the IoMem cap's root slot.
    fn claimed_iomem() -> (Box<CapabilitySpace>, u64, u64) {
        let (mut space, root, caller_cap) = fresh_space();
        install_door_mcfg();
        space
            .device_claim(
                &caller_cap,
                packed(0, pci_claim_id(CLAIMED_BDF)),
                0,
                10,
                0,
                30,
            )
            .expect("claim succeeds");
        for slot in 10u64..16 {
            if let Some(cap) = space.test_slot_cap(root, slot as usize) {
                if cap.cap_type == CapType::IoMem {
                    return (space, root, slot);
                }
            }
        }
        panic!("no IoMem cap in the claim window");
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Vm + derived GuestMemory under the destination CNode (root slot
    /// 2); authority/vm/gmem at destination slots 4/5/8. Returns
    /// (gmem object id, gmem cptr, destination cnode id).
    fn model_vm_family(space: &mut CapabilitySpace, root: u64) -> (u64, u64, u64) {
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
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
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
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8), destination)
    }

    /// A `GmemMapping` row — the exact record shape `gmem_map` /
    /// `gmem_map_iomem` commit; `uc` marks the memory type,
    /// `granule_bits` the committing object's chunk size.
    fn iv(gpa_base: u64, hpa_base: u64, len_pages: u32, granule_bits: u8, uc: bool) -> GmemMapping {
        GmemMapping {
            gpa_base,
            hpa_base,
            len_pages,
            granule_bits,
            perms: PERMS_RW,
            uc,
        }
    }

    /// Replace a gmem's committed intervals wholesale — the map-time
    /// re-resolution consults the CURRENT table by design.
    fn rebuild_intervals(space: &mut CapabilitySpace, gmem_id: u64, ivs: &[GmemMapping]) {
        let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
        gmem.mappings.clear();
        for m in ivs {
            gmem.mappings
                .push(*m)
                .map_err(|_| "interval capacity")
                .unwrap();
        }
    }

    fn pte_flags(vspace_root: u64, va: u64) -> Option<u64> {
        vmm::TRANSLATION_FLAGS
            .lock()
            .get(&(vspace_root, va))
            .copied()
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    // ── (a) The acceptance leg — claim-minted IoMem backing installs
    //    a UC leaf on the window.

    /// End-to-end through the production arms: `device_claim` mints a
    /// real IoMem cap, `gmem_map_iomem` commits the UC interval, the
    /// window derives over it, and `sharedframe_map` installs — RDX
    /// returns the IoMem phys base, the leaf carries strong-UC
    /// (PWT|PCD, no PAT), and the paired records key the IoMem object
    /// + `uc` mark like any other install.
    #[test]
    fn claimed_iomem_backing_installs_a_real_uc_leaf() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, iomem_slot) = claimed_iomem();
        let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
        let root_h = crate::cnode_h(&*space, root);
        let iomem_object = space
            .test_slot_cap(root, iomem_slot as usize)
            .unwrap()
            .object_ref;

        // The claim-minted page commits as a UC interval.
        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, IOMEM_GPA, PERMS_RW)
            .expect("iomem map");
        assert!(space.gmem_object(gmem_id).unwrap().mappings[0].uc);

        // The window mints over UC coverage — the class-blind sweep.
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, IOMEM_GPA, 1)
            .expect("derive over UC coverage");
        let sf_cptr = dest_cptr(9);
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            )
            .expect("UC-backed install refused");
        assert_eq!(hpa, CLAIMED_WINDOW_PHYS, "RDX returned the wrong hpa");
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            Some(PhysAddr::new(CLAIMED_WINDOW_PHYS))
        );
        // Strong-UC leaf: PWT|PCD, no PAT select under default flags.
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_UC_RW));

        // Paired records key the IoMem object + the uc mark.
        let insts: Vec<_> = space
            .sharedframe_object(sf_id)
            .expect("sf object")
            .installed()
            .iter()
            .flatten()
            .collect();
        assert_eq!(insts.len(), 1);
        assert!(insts[0].uc, "UC install recorded without the uc mark");
        assert_eq!(insts[0].frame.id, iomem_object);
        assert_eq!(insts[0].gpa, IOMEM_GPA);
        assert_eq!(insts[0].map_flags, RW_FLAGS);
        let frame = space.frame_object(iomem_object).expect("iomem object");
        let recs: Vec<_> = frame.mappings().iter().flatten().collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].vspace_root, PhysAddr::new(VSPACE_ROOT));
        assert_eq!(recs[0].user_vaddr, USER_VA);
        assert_eq!(recs[0].map_flags, RW_FLAGS);
    }

    // ── (b) The flag matrix on hand-built UC coverage.

    /// Hand-built UC interval over a live 4 KiB object: default flags
    /// → PWT|PCD strong-UC; FRAME_MAP_WC → the PAT select with PWT|PCD
    /// cleared (the SYS_VSPACE_MAP_FRAME MMIO precedent). A WB-backed
    /// page mapped with FRAME_MAP_WC keeps the pre-amendment surface —
    /// accepted-but-unattributed, no cache bits touched.
    #[test]
    fn uc_install_flag_matrix() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
        let _f4k = space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        let _f4k_b = space
            .test_create_frame(root, F4K_SLOT_B)
            .expect("4 KiB frame B");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F4K_PHYS, 1, 12, true),
                iv(GPA_A + 0x1000, F4K_PHYS_B, 1, 12, false),
                iv(GPA_A + 0x2000, F4K_PHYS, 1, 12, true),
            ],
        );
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 3)
            .expect("derive over mixed coverage");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Page 0 — UC, strong-UC default.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            )
            .expect("uc install");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_UC_RW));

        // Page 1 — WB: flags word is the legacy rights-only word,
        // FRAME_MAP_WC consumed by the alphabet gate but applied to
        // nothing (unchanged surface — WC gains a real effect only on
        // UC-backed installs).
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                1,
                RW_FLAGS | WC,
            )
            .expect("wb install");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));

        // Page 2 — UC + WC: the PAT select, PWT|PCD cleared.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2 + 0x1000,
                2,
                RW_FLAGS | WC,
            )
            .expect("uc wc install");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2 + 0x1000), Some(PTE_WC_RW));

        // Records carry the per-install memory type.
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let insts: Vec<_> = space
            .sharedframe_object(sf_id)
            .expect("sf object")
            .installed()
            .iter()
            .flatten()
            .collect();
        assert_eq!(insts.len(), 3);
        assert!(insts[0].uc);
        assert!(!insts[1].uc);
        assert!(insts[2].uc);
    }

    // ── (c) Refusal shapes preserved on UC coverage.

    /// A UC-covered page with NO live frame-registry object at its
    /// leaf base still refuses (the phys_base+size_bits identity —
    /// class-blind because IoMem objects live in the same `frames`
    /// registry); a 4 KiB install inside a coarser 2 MiB IoMem chunk
    /// refuses the granularity discipline; the family's argument
    /// refusals are byte-identical on UC coverage.
    #[test]
    fn uc_installs_demand_live_backing_and_granularity() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, _destination) = model_vm_family(&mut space, root);
        let root_h = crate::cnode_h(&*space, root);

        // UC interval over two chunk-sized extents — no live object.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS, 1024, 21, true)]);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive over UC coverage");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // 4 KiB install: resolves UC but no 12-bit object at the leaf
        // base — the frame-identity refusal.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        // Huge install: resolves a uniform UC run but no 21-bit object
        // — same refusal class.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );

        // Mint the 2 MiB object the chunk names → the huge install
        // lands (granularity = the backing object's size_bits); a 4 KiB
        // install at an interior page still refuses — no 12-bit object.
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB object");
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                0,
                HUGE_FLAG | RW_FLAGS,
            )
            .expect("huge UC install with live backing refused");
        assert_eq!(hpa, F2M_PHYS);
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_UC), Some(PTE_UC_HUGE_RW));
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC + HUGE,
                512,
                RW_FLAGS
            ),
            Err(VmmError::InvalidMapping(_))
        ));

        // The family's argument refusals are unchanged on UC coverage:
        // EXEC, unknown flag bits, out-of-window page index, unaligned
        // vaddr — all refuse before resolution.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                abi::FRAME_MAP_EXEC
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                1 << 5
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                2000,
                RW_FLAGS
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        // The A-D1-2 alignment refusals land identically on UC backing:
        // unaligned window position, unaligned huge vaddr.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                1,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC + 4096,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidArgument(_))
        ));
    }

    /// A RAM/UC seam inside a huge extent refuses the uniform-type
    /// conjunct — one PDE carries ONE cache attribute; an all-UC
    /// extent with live backing installs.
    #[test]
    fn huge_extent_uniform_memory_type() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, _destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB object");
        let root_h = crate::cnode_h(&*space, root);
        // Half RAM, half UC — contiguous hpa run but the class flips
        // at page 256: the uniform-type conjunct refuses.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F2M_PHYS, 256, 12, false),
                iv(GPA_A + 256 * 4096, F2M_PHYS + 256 * 4096, 256, 12, true),
            ],
        );
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 512)
            .expect("derive over mixed coverage");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_UC)),
            None
        );

        // All-UC extent + live 2 MiB backing → installs; WC flag writes
        // the PAT_LARGE select (bit 12 — bit 7 is the PS bit on a PDE).
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS, 512, 21, true)]);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                0,
                HUGE_FLAG | WC | RW_FLAGS,
            )
            .expect("huge UC+WC install refused");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_UC), Some(PTE_WC_HUGE_RW));
    }

    // ── (d) Protect preserves the memory type on demote.

    /// `sharedframe_protect` re-derives the leaf's memory type per
    /// install from `SharedInstall.uc` + the demoted rights word: a UC
    /// install demotes WRITABLE and keeps PWT|PCD (never silently
    /// re-armed write-back); a UC install minted WC keeps WC when the
    /// demote word keeps FRAME_MAP_WC, and degrades to strong-UC when
    /// the word drops it (a real demotion of the attribute).
    #[test]
    fn protect_demotes_uc_install_preserving_memory_type() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        space
            .test_create_frame(root, F4K_SLOT_B)
            .expect("4 KiB frame B");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F4K_PHYS, 1, 12, true),
                iv(GPA_A + 0x1000, F4K_PHYS_B, 1, 12, true),
            ],
        );
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 2)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            )
            .expect("uc install");
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                1,
                RW_FLAGS | WC,
            )
            .expect("uc wc install");

        // Page 0 demotes RW→0: strong-UC kept.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A, 0)
                .expect("demote"),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_UC_RO));

        // Page 1 demotes to 0 — the WC attribute demotes with it, the
        // leaf degrades to strong-UC (PWT|PCD, no PAT).
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A + 0x1000, 0)
                .expect("demote wc"),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_UC_RO));

        // Records: map_flags rewritten, uc marks preserved.
        let insts: Vec<_> = space
            .sharedframe_object(sf_id)
            .expect("sf object")
            .installed()
            .iter()
            .flatten()
            .collect();
        assert_eq!(insts.len(), 2);
        for inst in insts {
            assert_eq!(inst.map_flags, 0);
            assert!(inst.uc);
        }
    }

    /// A UC install minted WC keeps WC when the demote word keeps
    /// FRAME_MAP_WC — the demote is rights-only, attribute intact.
    #[test]
    fn protect_keeps_wc_when_the_word_keeps_it() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, _destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F4K_PHYS, 1, 12, true)]);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS | WC,
            )
            .expect("uc wc install");
        // Demote RW→0 while keeping WC: PAT leaf stays WC.
        space
            .sharedframe_protect(root_h, sf_cptr, GPA_A, WC)
            .expect("demote keeping wc");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO | (1 << 7)));
    }

    /// The huge UC leaf demotes through the same per-install path —
    /// the PDE re-flags at leaf base (the model's A-D1-7 arm) and the
    /// attribute stays UC.
    #[test]
    fn protect_demotes_huge_uc_install() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, _destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB object");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS, 512, 21, true)]);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 512)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                0,
                HUGE_FLAG | RW_FLAGS,
            )
            .expect("huge uc install");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A, 0)
                .expect("demote"),
            1
        );
        // Recorded word = demoted UC flags + the huge-leaf mark.
        assert_eq!(
            pte_flags(VSPACE_ROOT, VA_HUGE_UC),
            Some(PTE_UC_RO | (1 << 7))
        );
    }

    // ── (e) Unmap sweeps UC installs identically.

    /// `sharedframe_unmap` sweeps UC installs through the same consult
    /// discipline — the leaf clears and both records drop; the IoMem
    /// object outlives its installs.
    #[test]
    fn unmap_sweeps_uc_install_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
        let f4k = space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F4K_PHYS, 1, 12, true)]);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            )
            .expect("uc install");

        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).expect("unmap"), 1);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );
        let frame = space.frame_object(f4k).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());
        // The UC interval (the committed coverage row) is untouched —
        // installs are delegated-window state, not coverage state.
        assert!(space.gmem_object(gmem_id).unwrap().mappings[0].uc);
    }

    // ── (f) Source-shape pins + bookkeeping.

    /// The UC leg's mechanism pins in space.rs: class-blind resolution
    /// carrying `(hpa, uc)`, the uniform-type huge conjunct, the
    /// PAT/PAT_LARGE select, the per-install protect re-derivation,
    /// the `uc` mark on the record — plus the consts and doc rows.
    #[test]
    fn mechanism_source_shapes() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "Some((iv.hpa_base+(gpa-iv.gpa_base),iv.uc))",
            "h==first+i*4096&&u==first_uc",
            "windowextentisnotcontiguouslybackedbycommittedcoverage",
            "windowpageisnotbackedbycommittedcoverage",
            "shared-framewindowisnotcoveredbycommittedguestmemory", /* Re-aim (merge-w5-sharedframe-uc-iomem): A-D1-7 class-blind message */
            "PageFlags::PAT_LARGE",
            "PageFlags::NO_CACHE",
            "PageFlags::WRITE_THROUGH",
            "pubuc:bool",
            // protect's per-install re-derivation keyed on the mark.
            "ifm.uc{",
            // Re-aim (corr-w5-sharedframe-uc-iomem): the leaf-size
            // select keys on the backing object's stored granularity
            // — `m.map_flags & SHAREDFRAME_MAP_HUGE` read a word
            // `update_install_flags` rewrites through KNOWN_BITS
            // (F-W5UC-REV-1), so the backing `size_bits` feeds it.
            "f.size_bits()",
            "FRAME_OBJECT_SIZE_BITS_4K",
        ] {
            assert!(flat_space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        // Ordering: the frame-identity consult still sits between
        // resolution and the record-capacity gates.
        let map = {
            let s = pos(&flat_space, "pub(crate)fnsharedframe_map(");
            let e = pos(&flat_space[s..], "pub(crate)fnsharedframe_unmap(") + s;
            &flat_space[s..e]
        };
        let resolve_at = pos(map, "resolve(gpa+i*4096)");
        let identity_at = pos(
            map,
            "f.phys_base().as_u64()==hpa&&f.size_bits()==wanted_size_bits",
        );
        let cap_at = pos(map, "has_install_capacity");
        assert!(resolve_at < identity_at && identity_at < cap_at);

        // The PAT_LARGE leaf flag const exists beside PAT in vmm.rs.
        let vmm_rs = read_anchor(VMM_RS);
        assert!(
            vmm_rs.contains("pub const PAT_LARGE: Self = Self(1 << 12);"),
            "vmm.rs lost the PAT_LARGE const"
        );

        // Both ABI twins document the UC leg on the MAP row.
        for (path, name) in [(ABI_RS, "kernel abi.rs"), (SHARED_ABI_RS, "shared abi")] {
            let text = read_anchor(path);
            assert!(
                text.contains("A-D1-7"),
                "{name} lost the A-D1-7 amendment note"
            );
        }
    }

    /// TRACK-U `| ` census on this branch: 478 rows (477 base + 1 END
    /// row appended by this lane); the END decl, MODS/ROWS admits, and
    /// every lane artifact exist.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (corr-w5-sharedframe-uc-iomem): +rev END row, +corr END row, +tip rows at merge */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted" /* heal (w25-heal-derived, r_w5_sharedframe_uc_iomem::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        );
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w5-sharedframe-uc-iomem |") || successor_admits(last_row));

        // kernel/src LoC census — +81 lines over the w4 tip (A-D1-7 UC
        // leg + protect per-install leaf flags + PAT_LARGE).
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(&dir).expect("kernel/src walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        assert_eq!(
            loc,
            177_231, /* Re-aim (s06/mem): live kernel/src newline census at the S06 integration tip (was 161_421 at sweep-w16); mechanically recounted by this same walk */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (merge-w5-rights-narrowing): live recount at merged tip */ /* Re-aim (w5-sharedframe-rights-narrowing): +301 kernel/src LoC — A-D1-8 narrowing arm + bound ledger */
            /* Re-aim (merge-w5-sharedframe-uc-iomem): live recount at merged tip 160_265 -> 160_265 */ /* Re-aim (corr-w5-sharedframe-uc-iomem): merged tip + corr space.rs legs */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */
            "kernel/src LoC census drifted"
        );

        // Lane artifacts on disk.
        for path in [AMENDMENT, LANE_DOC, SIDECAR] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }

        // lib.rs: MODS + ROWS admits + the END decl.
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_w5_sharedframe_uc_iomem\""),
            "MODS missing the lane mod admit"
        );
        assert!(
            lib.contains("\"| w5-sharedframe-uc-iomem |\""),
            "ROWS missing the lane ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w5_sharedframe_uc_iomem;" || successor_admits(last_mod),
            "the lane mod decl is not at lib.rs END: {last_mod}"
        );

        // The amendment record carries the frozen-surface claims.
        let amendment = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-7",
            "FRAME_MAP_WC",
            "PWT",
            "PCD",
            "PAT",
            "IoMem",
            "frame-registry",
        ] {
            assert!(amendment.contains(needle), "amendment lost `{needle}`");
        }

        // Freeze doc: the §13 row for this amendment; R0_E1 re-scoped.
        let freeze = read_anchor(FREEZE_MD);
        assert!(
            freeze.contains("w5-sharedframe-uc-iomem (A-D1-7"),
            "ABI-FREEZE §13 lost the A-D1-7 row"
        );
        let r0e1 = read_anchor(R0_E1_MD);
        assert!(
            r0e1.contains("UC/IoMem-backed pages landed at A-D1-7"),
            "R0_E1 deferred ledger not re-scoped"
        );
        assert!(
            r0e1.contains("guest-RAM or claim-minted UC/IoMem intervals alike"),
            "R0_E1 cap-type row 12 not re-scoped"
        );

        // The manifest rebake names the amendment doc.
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("A-D1-7-SHAREDFRAME-UC-IOMEM.md"),
            "manifest missing the A-D1-7 doc hash"
        );

        // Dispatch census unchanged — no new door, no consumed row.
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        assert!(
            !flat_mod.contains("SYS_SHAREDFRAME_MAP2") && !flat_mod.contains("SYS_SHAREDFRAME_UC"),
            "a new SharedFrame arm appeared — A-D1-7 keeps rows 78–83"
        );
    }
}
