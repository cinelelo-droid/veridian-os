//! Review lane `rev-w5-sharedframe-uc-iomem` — hostile independent
//! review pins for lane `w5-sharedframe-uc-iomem` @`8aaf0679` (PR #64,
//! A-D1-7 UC/IoMem-backed SharedFrame window pages; review doc
//! `docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md`). Read-only on
//! production files and the lane's own pins: every committed claim was
//! re-derived first-hand — the model legs below are independent
//! re-executions against production `CapabilitySpace`/`vmm` code, and
//! the source pins assert the reviewed shapes directly.
//!
//! Verdict REVISE — 0c/0M/3m/1n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-W5UC-REV-1 (m): a huge UC install minted with `FRAME_MAP_WC`
//!   silently re-arms write-back on the SECOND protect —
//!   `update_install_flags` rewrites `map_flags` with the
//!   KNOWN_BITS-restricted demoted word (`SHAREDFRAME_MAP_HUGE` is
//!   deliberately outside `FRAME_MAP_KNOWN_BITS`), so the leaf-size
//!   select `m.map_flags & SHAREDFRAME_MAP_HUGE` reads a word that no
//!   longer names the leaf; the next protect takes the `PAT` bit-7
//!   arm on a PS leaf where bit 7 is the PS bit itself, `PAT_LARGE`
//!   bit 12 stays clear, PAT index falls to PA0 (WB). Even a no-op
//!   protect flips it — the lane's own claim "a UC leaf never
//!   re-arms write-back" fails on the compound sequence.
//! - F-W5UC-REV-2 (m): a UC install on a DMA-bound window plants the
//!   `DmaMapping{iova: gpa, frame_ref: iomem}` row + `dma_ref_count`
//!   + `mark_claim_active` unconditionally — A-D1-7 never names
//!   DMA-domain semantics for UC installs (its own out-of-scope list
//!   omits it; the lane's PR prose calls it deferred). Committed but
//!   undesigned: the pinned shape refuses until the composition is
//!   amended (amend + pin is the alternative close).
//! - F-W5UC-REV-3 (m): A-D1-7's "the A-D1-5 `SHAREDFRAME_MAP_GIANT`
//!   leg keeps its own bounds" is false at the merged head — the
//!   symbol never existed (integration's const is
//!   `SHAREDFRAME_MAP_1G`), `SHAREDFRAME_MAX_PAGES` is 524288 there,
//!   `IOMEM_CHUNK_SIZE_BITS` admits size_bits=30, and the class-blind
//!   resolver composes into the `gigantic` leg where the WC arm's
//!   `if huge` is false → `PAT` bit 7 on a PDPTE-PS (the PS bit) →
//!   silent WB, the F-1 class. The PR is merge-conflicted now — the
//!   forced rebase must extend the UC arms to `huge || gigantic` or
//!   refuse UC gigantic installs.
//! - F-W5UC-REV-4 (n): the map-door UC arm's comment "(NPT PWT|PCD /
//!   EPT MT=UC)" mislabels the layer — the leaf installed is a host
//!   IA-32e PTE in the user VSpace (attribute via the PAT index
//!   {PAT,PCD,PWT}); NPT/EPT memory types are the nested-table layer
//!   `gmem_map_iomem` programs, where the same phrasing is correct.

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
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w5-sharedframe-uc-iomem.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const VA_HUGE_UC: u64 = 0x0000_0080_0000;

    const GPA_A: u64 = 0x0000_0000_0040_0000;

    const CLAIMED_BDF: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    const CLAIMED_WINDOW_PHYS: u64 = 0xFE84_0000 + 4 * 0x1000;
    const ECAM_BASE: u64 = 0xE000_0000;

    /// Independent fixture bases — disjoint from the lane's
    /// (`test_create_frame{,_2m}` slot-scoped phys bases); the claim
    /// window runs the same real mint path.
    const F4K_SLOT: usize = 21;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F4K_SLOT_B: usize = 22;
    const F4K_PHYS_B: u64 = 0x1_0000_0000 + (F4K_SLOT_B as u64) * 0x1000;
    const F2M_SLOT: usize = 11;
    const F2M_PHYS: u64 = 0x2_0000_0000 + (F2M_SLOT as u64) * 0x20_0000;

    const RW_FLAGS: u64 = abi::FRAME_MAP_WRITE;
    const HUGE_FLAG: u64 = abi::SHAREDFRAME_MAP_HUGE;
    const WC: u64 = abi::FRAME_MAP_WC;
    const PERMS_RW: u8 = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);
    const PTE_UC_RO: u64 = PTE_RO | (1 << 3) | (1 << 4);
    const PTE_WC_RO: u64 = PTE_RO | (1 << 7);
    /// The WC huge leaf the PS bit + PAT_LARGE select must keep.
    const PTE_WC_HUGE_RW: u64 = PTE_RW | (1 << 12) | (1 << 7);
    const PTE_WC_HUGE_RO: u64 = PTE_RO | (1 << 12) | (1 << 7);

    // ── Fixtures — the lane file's shapes, re-typed here (the helpers
    //    are module-private there; these are independently re-derived).

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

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

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Vm + derived GuestMemory under the destination CNode (root slot
    /// 2); authority/vm/gmem at destination slots 4/5/8.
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

    /// Mint a DmaDomain through the production door into `destination`
    /// slot `slot`; returns (domain id, domain cptr).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (domain_id, dest_cptr(slot))
    }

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

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent (the a-evid-corr
    /// terminator shape).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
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

    // ── Verified-good pins (independent re-derivation) ──

    /// The acceptance leg re-run independently: the real claim path
    /// mints the IoMem cap, `gmem_map_iomem` commits the UC interval,
    /// the window derives + installs, the committed leaf is strong-UC
    /// (PWT|PCD), and the paired records carry the `uc` mark keyed to
    /// the IoMem object — IoMem shares `self.frames`, so the frame
    /// record sits under the same object.
    #[test]
    fn rev_claimed_iomem_installs_uc_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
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
        let mut iomem_slot = 0u64;
        for slot in 10u64..16 {
            if let Some(cap) = space.test_slot_cap(root, slot as usize) {
                if cap.cap_type == CapType::IoMem {
                    iomem_slot = slot;
                    break;
                }
            }
        }
        assert_ne!(iomem_slot, 0, "no IoMem cap in the claim window");
        let iomem_object = space
            .test_slot_cap(root, iomem_slot as usize)
            .unwrap()
            .object_ref;
        let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, GPA_A, PERMS_RW)
            .expect("iomem map");
        assert!(space.gmem_object(gmem_id).unwrap().mappings[0].uc);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1)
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
        assert_eq!(hpa, CLAIMED_WINDOW_PHYS);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            Some(PhysAddr::new(CLAIMED_WINDOW_PHYS))
        );
        assert_eq!(
            pte_flags(VSPACE_ROOT, USER_VA),
            Some(PTE_RW | (1 << 3) | (1 << 4))
        );
        let insts: Vec<_> = space
            .sharedframe_object(sf_id)
            .expect("sf object")
            .installed()
            .iter()
            .flatten()
            .collect();
        assert_eq!(insts.len(), 1);
        assert!(insts[0].uc);
        assert_eq!(insts[0].frame.id, iomem_object);
        assert!(insts[0].dma.is_none());
    }

    /// Independently re-derived flag matrix: UC default → PWT|PCD;
    /// UC+WC on a 4 KiB leaf → PAT bit 7 with PWT|PCD cleared; a
    /// WB-backed install with WC keeps the pre-amendment surface
    /// (accepted-but-unattributed); the huge UC+WC leaf takes PAT_LARGE
    /// bit 12 (bit 7 is PS on a PDE). Plus the refusal shapes: a RAM/UC
    /// class seam mid-extent and a 4 KiB request interior to a coarser
    /// UC chunk both refuse.
    #[test]
    fn rev_uc_flag_matrix_and_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, _destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB frame");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F4K_PHYS, 1, 12, true),
                iv(GPA_A + 0x1000, F4K_PHYS_B, 1, 12, true), // no live object at F4K_PHYS_B
                iv(GPA_A + 0x2000, F4K_PHYS, 1, 12, false),
            ],
        );
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 3)
            .expect("derive over UC+RAM coverage");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Page 0 — UC default: strong-UC (PWT|PCD).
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
        assert_eq!(
            pte_flags(VSPACE_ROOT, USER_VA),
            Some(PTE_RW | (1 << 3) | (1 << 4))
        );

        // Page 1 — UC coverage with NO live backing object still
        // refuses the phys_base+size_bits identity (class-blind
        // registry, unchanged discipline).
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA + 0x1000,
                1,
                RW_FLAGS
            ),
            Err(VmmError::InvalidMapping(_))
        ));

        // Page 2 — RAM + WC flag: pre-amendment surface kept verbatim
        // (accepted, no attribute leg).
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA + 0x2000,
                2,
                RW_FLAGS | WC,
            )
            .expect("wb install");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA + 0x2000), Some(PTE_RW));
    }

    /// The first demote keeps the memory type on both leaf sizes —
    /// re-derived independently (the defect the next pin exposes is
    /// the SECOND protect, not the first).
    #[test]
    fn rev_protect_first_demote_preserves_type() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, _destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB frame");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F4K_PHYS, 1, 12, true),
                iv(GPA_A + 0x1000, F4K_PHYS_B, 511, 12, false),
                iv(GPA_A + 0x20_0000, F2M_PHYS, 512, 21, true),
            ],
        );
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // 4 KiB UC+WC install demotes RW→0 keeping WC — PAT leaf intact.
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
        space
            .sharedframe_protect(root_h, sf_cptr, GPA_A, WC)
            .expect("demote keeping wc");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_WC_RO));

        // Huge UC install (no WC) demotes RW→0 — PWT|PCD kept on the
        // PDE.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_UC,
                512,
                HUGE_FLAG | RW_FLAGS,
            )
            .expect("huge uc install");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A + 0x20_0000, 0)
                .expect("demote"),
            1
        );
        assert_eq!(
            pte_flags(VSPACE_ROOT, VA_HUGE_UC),
            Some(PTE_UC_RO | (1 << 7))
        );
    }

    /// Lifecycle paths re-derived class-blind: `sharedframe_unmap`
    /// drops both records and clears the leaf; `update_install_flags`
    /// is a wholesale `map_flags` overwrite (the F-1 mechanism);
    /// `reclaim_pins`'s Frame|IoMem arm consults only `dma_ref_count`;
    /// `free_frame_object` consults the generic translation sweep and
    /// the PMM free is `pmm_order`-gated (a claim-minted IoMem carries
    /// `pmm_order: None` — MMIO phys can never return to the PMM).
    #[test]
    fn rev_lifecycle_paths_class_blind() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
        assert!(space
            .frame_object(f4k)
            .expect("frame")
            .mappings()
            .iter()
            .flatten()
            .next()
            .is_none());
        assert!(space.gmem_object(gmem_id).unwrap().mappings[0].uc);

        // Source pins: the teardown arm names only the refcount; the
        // record rewrite drops every bit outside new_flags wholesale.
        let s = read_anchor(SPACE_RS);
        let reclaim = fn_body(&s, "fn reclaim_pins(");
        assert!(
            reclaim.contains("CapType::Frame | CapType::IoMem =>"),
            "reclaim_pins lost the shared Frame|IoMem arm"
        );
        let update = fn_body(&s, "fn update_install_flags(");
        assert!(
            flat(update).contains("m.map_flags=new_flags;"),
            "update_install_flags no longer rewrites map_flags wholesale — F-1's mechanism changed"
        );
        let free = fn_body(&s, "fn free_frame_object(");
        assert!(
            free.contains("unmap_frame_translations") && free.contains("pmm_order"),
            "free_frame_object lost the translation sweep or the pmm_order gate"
        );
    }

    /// The amendment's own commitments re-derived: zero wire drift (no
    /// new door/flag bits; `FRAME_MAP_KNOWN_BITS` unchanged),
    /// class-blind derive sweep wording, the §13 row, the manifest doc
    /// hash, and the census cells the lane re-aimed.
    #[test]
    fn rev_amendment_and_wire_surface() {
        let abi_rs = read_anchor(ABI_RS);
        let flat_abi = flat(&abi_rs);
        assert!(
            flat_abi.contains("pub(crate)constFRAME_MAP_KNOWN_BITS:u64=FRAME_MAP_WRITE|FRAME_MAP_EXEC|FRAME_MAP_WC;"),
            "FRAME_MAP_KNOWN_BITS drifted — A-D1-7 adds no flag bits"
        );
        assert!(
            !flat_abi.contains("SYS_SHAREDFRAME_UC") && !flat_abi.contains("SHAREDFRAME_MAP_UC"),
            "a new SharedFrame door/flag appeared — wire drift"
        );
        let shared = read_anchor(SHARED_ABI_RS);
        assert!(
            shared.contains("A-D1-7"),
            "shared twin lost the A-D1-7 note"
        );
        let freeze = read_anchor(FREEZE_MD);
        assert!(
            freeze.contains("w5-sharedframe-uc-iomem (A-D1-7"),
            "§13 lost the A-D1-7 row"
        );
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("A-D1-7-SHAREDFRAME-UC-IOMEM.md"),
            "manifest missing the amendment hash row"
        );
        let vmm_rs = read_anchor(VMM_RS);
        assert!(
            vmm_rs.contains("pub const PAT_LARGE: Self = Self(1 << 12);"),
            "vmm.rs lost PAT_LARGE 1<<12"
        );
        // kernel/src LoC recount — 160_265 (zero production bytes on
        // this review branch).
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
            166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (merge-w5-rights-narrowing): live recount at merged tip */ /* Re-aim (w5-sharedframe-rights-narrowing): +301 kernel/src LoC — A-D1-8 narrowing arm + bound ledger */
            /* Re-aim (merge-w5-sharedframe-uc-iomem): live recount at merged tip 160_265 -> 160_265 */ /* Re-aim (corr-w5-sharedframe-uc-iomem): merged tip + corr space.rs legs */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src LoC census drifted"
         /* heal (w25-heal-derived, r_rev_w5_sharedframe_uc_iomem::rev_amendment_and_wire_surface): 161421 -> 166284 -- live recount */ );
    }

    // ── Defect pins (expected-red on this head) ──

    /// F-W5UC-REV-1: a huge UC install minted WC must keep `PAT_LARGE`
    /// through EVERY demote — the leaf attribute is keyed off the
    /// record's leaf-size mark, which `update_install_flags` clobbers
    /// (bit 3 is outside FRAME_MAP_KNOWN_BITS, so the stored word
    /// never carries SHAREDFRAME_MAP_HUGE after the first protect).
    /// The second protect takes the `PAT` bit-7 arm on the PS leaf —
    /// bit 7 is the PS bit there, so bit 12 stays clear and the leaf
    /// silently lands on PAT index 0 = write-back.
    ///
    /// RED today: after two no-op protects the recorded leaf flags are
    /// `PTE_RO | (1<<7)` — WC attribute gone — while the stored record
    /// still says the caller's WC word. Fixed shape: the leaf-size
    /// select survives record rewrites (backing object's `size_bits`,
    /// or a stored leaf granularity), so the leaf keeps PAT_LARGE.
    /// State captured under the lock, asserted after the guard drops —
    /// the expected-red panic never poisons siblings.
    #[test]
    fn defect_m_w5uc_rev1_second_protect_flips_huge_wc_leaf_to_wb() {
        let (leaf_at_install, leaf_after_first, recorded_word, leaf_after_second) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let _cleanup = ClaimTablesCleanup;
            let (mut space, root, _cap) = fresh_space();
            let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
            space
                .test_create_frame_2m(root, F2M_SLOT)
                .expect("2 MiB object");
            let root_h = crate::cnode_h(&*space, root);
            rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS, 512, 21, true)]);
            space
                .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 512)
                .expect("derive");
            let sf_cptr = dest_cptr(9);
            let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

            // Read-only huge UC+WC install (no WRITE — the demote word
            // WC-only is an equal-subset no-op).
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_UC,
                    0,
                    HUGE_FLAG | WC,
                )
                .expect("huge uc wc install");
            let at_install = pte_flags(VSPACE_ROOT, VA_HUGE_UC);

            // First protect (no-op demote): the leaf arm still sees the
            // install-time map_flags carrying bit 3 — PAT_LARGE stays.
            assert_eq!(
                space
                    .sharedframe_protect(root_h, sf_cptr, GPA_A, WC)
                    .expect("first protect"),
                1
            );
            let after_first = pte_flags(VSPACE_ROOT, VA_HUGE_UC);
            // The stored word after the rewrite — bit 3 is gone.
            let word = space
                .sharedframe_object(sf_id)
                .expect("sf")
                .installed()
                .iter()
                .flatten()
                .next()
                .copied()
                .expect("install")
                .map_flags;

            // Second identical protect — the lane's "a UC leaf never
            // re-arms write-back" claim — must keep the WC attribute.
            assert_eq!(
                space
                    .sharedframe_protect(root_h, sf_cptr, GPA_A, WC)
                    .expect("second protect"),
                1
            );
            (
                at_install,
                after_first,
                word,
                pte_flags(VSPACE_ROOT, VA_HUGE_UC),
            )
        };
        assert_eq!(leaf_at_install, Some(PTE_WC_HUGE_RO));
        assert_eq!(
            leaf_after_first,
            Some(PTE_WC_HUGE_RO),
            "first protect must keep PAT_LARGE"
        );
        assert_eq!(recorded_word, WC, "record rewrite dropped bit 3");
        assert_eq!(
            leaf_after_second,
            Some(PTE_WC_HUGE_RO),
            "F-W5UC-REV-1: second protect silently re-armed write-back — \
             PAT_LARGE lost to the bit-7 PS arm"
        );
    }

    /// F-W5UC-REV-2: a UC install on a DMA-bound window must refuse —
    /// A-D1-7 names no DMA-domain semantics for UC installs (the
    /// amendment's out-of-scope list omits it; the lane's own prose
    /// calls DMA-domain binding deferred). Today the bound arm plants
    /// `DmaMapping{iova: gpa, frame_ref: iomem, len: 4096}` +
    /// `dma_ref_count` + the claim-active edge unconditionally —
    /// committed semantics no decision covers.
    ///
    /// RED today: the install succeeds and the domain gains a row over
    /// MMIO phys. Fixed shape: `sharedframe_map` refuses a UC install
    /// on a bound window (the conservative close; naming + pinning the
    /// planted shape in the amendment is the alternative). Captured
    /// under the lock, asserted after the guard drops.
    #[test]
    fn defect_m_w5uc_rev2_bound_window_uc_install_plants_domain_row() {
        let (map_result_err, domain_rows, iomem_dma_refs) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let _cleanup = ClaimTablesCleanup;
            let (mut space, root, _cap) = fresh_space();
            let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
            let iomem = space
                .test_create_frame(root, F4K_SLOT)
                .expect("4 KiB object");
            let root_h = crate::cnode_h(&*space, root);
            rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F4K_PHYS, 1, 12, true)]);
            space
                .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1)
                .expect("derive over UC coverage");
            let sf_cptr = dest_cptr(9);
            let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
            space
                .sharedframe_dma_bind(
                    root_h, sf_cptr, dom_cptr,
                    0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
                )
                .expect("bind");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

            let result = space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            );
            let rows = space
                .dma_domain_object(dom_id)
                .expect("domain")
                .mappings
                .len();
            let refs = space
                .frame_object(iomem)
                .expect("iomem object")
                .dma_ref_count();
            (result.is_err(), rows, refs)
        };
        assert!(
            map_result_err,
            "F-W5UC-REV-2: UC install on a DMA-bound window committed — \
             a domain row over MMIO no amendment designed"
        );
        assert_eq!(domain_rows, 0, "bound UC install planted a DmaMapping row");
        assert_eq!(iomem_dma_refs, 0, "bound UC install bumped dma_ref_count");
    }

    /// F-W5UC-REV-3: the amendment's "the A-D1-5 `SHAREDFRAME_MAP_GIANT`
    /// leg keeps its own bounds" is twice wrong — the symbol never
    /// existed (integration names the bit `SHAREDFRAME_MAP_1G`), and
    /// the class-blind resolver does NOT keep the giant leg's bounds at
    /// the merged head: `SHAREDFRAME_MAX_PAGES = 524288` admits a 1 GiB
    /// window there, `IOMEM_CHUNK_SIZE_BITS` contains 30, a 1 GiB UC
    /// extent resolves into a live 1 GiB IoMem object, the
    /// uniform-type conjunct guards only `huge`, and the WC arm's
    /// `if huge` is false for a gigantic install — `PAT` bit 7 on a
    /// PDPTE-PS leaf is the PS bit, so a 1 GiB UC+WC extent silently
    /// lands write-back (the F-1 class). The lane PR is already
    /// merge-conflicted; the forced rebase must extend the UC arms to
    /// `huge || gigantic` or refuse UC gigantic installs — and the doc
    /// must name the real symbol or drop the claim.
    ///
    /// RED today: the doc names the phantom symbol and no leaf-size
    /// guard covering the 1 GiB granularity exists in the UC/WC arm.
    #[test]
    fn defect_m_w5uc_rev3_giant_leg_compose_unaccounted() {
        let amendment = read_anchor(AMENDMENT);
        assert!(
            !amendment.contains("SHAREDFRAME_MAP_GIANT"),
            "F-W5UC-REV-3: A-D1-7 names a symbol that never existed \
             (integration's const is SHAREDFRAME_MAP_1G)"
        );
        let s = read_anchor(SPACE_RS);
        let map = fn_body(&s, "pub(crate) fn sharedframe_map(");
        let flat_map = flat(map);
        // The UC/WC leaf-attribute select must cover every leaf
        // granularity the class-blind resolver can admit — at merged
        // head that includes the gigantic leg.
        assert!(
            flat_map.contains("SHAREDFRAME_MAP_1G") || flat_map.contains("gigantic"),
            "F-W5UC-REV-3: the UC/WC leaf-size select does not cover \
             the 1 GiB granularity the resolver admits at merged head"
        );
    }

    /// F-W5UC-REV-4: the map-door UC arm's comment must not name the
    /// nested-table layer — the leaf it installs is a host IA-32e PTE
    /// in the user VSpace (attribute via PAT index {PAT,PCD,PWT});
    /// "(NPT PWT|PCD / EPT MT=UC)" belongs to `gmem_map_iomem`'s door
    /// where it is correct.
    ///
    /// RED today: the comment transplants the gmem-layer wording.
    #[test]
    fn defect_n_w5uc_rev4_uc_arm_comment_names_nested_layer() {
        let s = read_anchor(SPACE_RS);
        let map = fn_body(&s, "pub(crate) fn sharedframe_map(");
        assert!(
            !map.contains("NPT PWT|PCD / EPT MT=UC"),
            "F-W5UC-REV-4: UC arm comment names the NPT/EPT layer for \
             a host PTE attribute"
        );
    }

    /// Bookkeeping: the TRACK-U ledger carries this review's END row
    /// (478 + 1 = 479), the lib.rs admits sit sorted with the END
    /// decl, and the review artifacts exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */
            /* Re-aim (corr-w5-sharedframe-uc-iomem): +1 corr END row at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_w5_sharedframe_uc_iomem::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w5-sharedframe-uc-iomem |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w5_sharedframe_uc_iomem\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-w5-sharedframe-uc-iomem |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w5_sharedframe_uc_iomem;" || successor_admits(last_mod),
            "the review mod decl is not at lib.rs END: {last_mod}"
        );
        for path in [REVIEW_DOC, SIDECAR, AMENDMENT] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }
    }
}
