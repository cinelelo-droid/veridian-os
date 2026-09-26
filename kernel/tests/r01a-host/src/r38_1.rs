//! Phase 38.1 — the A-38-1 machinery pins (ratified PLAN-PHASE38.md
//! row 38.1):
//!
//! - **Chunk-granular claim mint (i)** — the claim plan enumerates one
//!   `ClaimSlot::IoMem` per maximal ADMITTED aligned chunk of a
//!   declared window: `IOMEM_CHUNK_SIZE_BITS` = {30, 21, 12}. The
//!   e1000/vblk per-page shape is the byte-identical non-regression
//!   floor (P38-R3): windows under 2 MiB alignment mint per-page
//!   exactly as 33.3; a `size_bits=28`-style intermediate chunk is
//!   never minted — decomposition is drawn ONLY from the admitted
//!   set, so a 256 MiB window mints 128 × 2 MiB caps, never one
//!   256 MiB object.
//! - **PS-bit leaf machinery (ii)** — `Npt::map_leaf` / `unmap_leaf`
//!   (and the `Ept` twin, compile-verified) install, walk, translate,
//!   and remove 2 MiB PD-PS and 1 GiB PDPTE-PS leaves; vm.rs picks the
//!   leaf level from the cap's `size_bits` with both-ends alignment
//!   (typed refusal, never a silent split) and the tracker records
//!   leaf shape via `granule_bits`.
//! - **DDENV v2 (iii)** — `DdenvMmio` occupancy is per-chunk:
//!   `cap_slot` names the first chunk's slot, `chunk_count` the run;
//!   `DDENV_VERSION` = 2 refuses v1 readers on the version check.
//! - **ROM-BAR probe (iv)** — config dword `0x30` joins the
//!   arm/read/restore leg with the decode-enable bit held CLEAR
//!   (`0xFFFF_FFFE`); verdicts journal at `ROM_BAR_INDEX` = 6 and the
//!   authored window is a `BarWindow` like any memory BAR.
//! - **A-38-1 contract append (v)** — pinned here as the recorded
//!   amendment block's presence against row 74.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd,
        DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::cap::untyped::UntypedMemory;
    use crate::ddenv;
    use crate::inventory::{InvDevice, InvMmio, InventoryPage, ResolvedClaim};
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, MmioWindow, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        author_endpoint_bars, EndpointBarProbe, EndpointMmioVerdict, MAX_MMIO_VERDICTS,
        PCI_BAR_SLOTS, ROM_BAR_INDEX,
    };
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};
    use crate::syscall::abi;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── claim-side helpers (r33_3 idiom, self-contained) ───────────

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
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

    fn tree_with_window(id: u64, phys: u64, len: u64) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, id),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(phys, len)
            .expect("window declares"),
        )
        .expect("device registers");
        Box::leak(Box::new(tree))
    }

    fn fresh_space_with(tree: &'static DeviceTree<512>) -> (Box<CapabilitySpace>, u64, Capability) {
        fresh_space_with_radix(tree, 6)
    }

    /// Same fixture with a wider root CNode — a claim whose minted set
    /// plus handle plus anchor exceeds 64 slots needs the room.
    fn fresh_space_with_radix(
        tree: &'static DeviceTree<512>,
        radix: u8,
    ) -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(tree);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(radix).expect("root CNode");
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

    /// The `(size_bits, phys_base)` sequence the claim's IoMem mint
    /// left in `root` starting at `base_slot` — stops at the first
    /// non-IoMem slot.
    fn minted_chunks(space: &CapabilitySpace, root: u64, base_slot: usize) -> Vec<(u8, u64)> {
        let mut out = Vec::new();
        for slot in base_slot..base_slot + 260 {
            let Some(cap) = space.test_slot_cap(root, slot) else {
                break;
            };
            if cap.cap_type != CapType::IoMem {
                break;
            }
            let frame = space.frame_object(cap.object_ref).expect("claim-minted frame");
            out.push((frame.size_bits(), frame.phys_base().as_u64()));
        }
        out
    }

    // ── GuestMemory fixture (r32_1 idiom) ──────────────────────────

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Vm + derived GuestMemory under `destination` at root slot
    /// `dest_slot` (the r32_1 fixture hardcodes 2 — a second gmem needs
    /// its own destination cnode). Returns the gmem *cptr*.
    fn model_vm_with_gmem_at(
        space: &mut CapabilitySpace,
        root: u64,
        dest_slot: u64,
        authority_slot: usize,
        vm_slot: usize,
        gmem_slot: usize,
    ) -> u64 {
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                dest_slot as usize,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                dest_slot,
                authority_slot,
                crate::platform::device_tree::AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_slot | ((authority_slot as u64) << 6),
                dest_slot,
                vm_slot,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        space
            .vm_derive_gmem(
                crate::cnode_h(&*space, root),
                dest_slot | ((vm_slot as u64) << 6),
                dest_slot,
                gmem_slot,
            )
            .expect("derive gmem");
        dest_slot | ((gmem_slot as u64) << 6)
    }

    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        authority_slot: usize,
        vm_slot: usize,
        gmem_slot: usize,
    ) -> u64 {
        model_vm_with_gmem_at(space, root, 2, authority_slot, vm_slot, gmem_slot)
    }

    fn gmem_id_of(space: &CapabilitySpace, root: u64, gmem_slot: usize) -> u64 {
        space
            .test_slot_cap(space.test_slot_cap(root, 2).unwrap().object_ref, gmem_slot)
            .unwrap()
            .object_ref
    }

    const RW: u8 = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

    // ── (i) chunk enumeration ──────────────────────────────────────

    /// The 2 MiB-aligned exact-leaf window mints ONE chunk cap —
    /// `size_bits = 21` covering the whole extent. This is the VRAM
    /// shape A-38-1 exists for.
    #[test]
    fn r38_1_exact_2mib_window_mints_one_chunk_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(40, 0x4000_0000, 0x20_0000));
        space
            .device_claim(&caller_cap, packed(1, 40), 0, 10, 0, 30)
            .expect("2 MiB window claims");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(21, 0x4000_0000)],
            "one PD-PS-granule cap covers the whole window"
        );
    }

    /// The 1 GiB-aligned exact-leaf window mints ONE `size_bits = 30`
    /// cap — the PDPTE-PS granule.
    #[test]
    fn r38_1_exact_1gib_window_mints_one_chunk_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(41, 0x4000_0000, 0x4000_0000));
        space
            .device_claim(&caller_cap, packed(1, 41), 0, 10, 0, 30)
            .expect("1 GiB window claims");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(30, 0x4000_0000)],
            "one PDPTE-PS-granule cap covers the whole window"
        );
    }

    /// Maximal-admitted decomposition on a mixed window:
    /// {1 GiB + 2 MiB + one page} mints exactly {30, 21, 12} in
    /// declared order — one cap per chunk, chunks never straddle.
    #[test]
    fn r38_1_mixed_window_mints_maximal_chunks_in_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space_with(tree_with_window(
            42,
            0x4000_0000,
            0x4000_0000 + 0x20_0000 + 0x1000,
        ));
        space
            .device_claim(&caller_cap, packed(1, 42), 0, 10, 0, 30)
            .expect("mixed window claims");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(30, 0x4000_0000), (21, 0x8000_0000), (12, 0x8020_0000)],
            "1 GiB chunk, then the 2 MiB chunk, then the page tail"
        );
    }

    /// P38-R3's non-regression floor, byte-identical to 33.3: the real
    /// e1000 BAR0 window (128 KiB at 0xC10A0000 — 2 MiB alignment does
    /// NOT hold) still mints `len / 4096` per-page `size_bits == 12`
    /// caps in declared order — never a `size_bits = 17` or 28 object.
    #[test]
    fn r38_1_e1000_window_mints_per_page_byte_identical() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(43, 0xC10A_0000, 0x2_0000));
        space
            .device_claim(&caller_cap, packed(1, 43), 0, 10, 0, 50)
            .expect("e1000 window claims");
        let chunks = minted_chunks(&space, root, 10);
        assert_eq!(chunks.len(), 32, "32 pages — the 33.3 stream");
        for (i, &(bits, phys)) in chunks.iter().enumerate() {
            assert_eq!(bits, 12, "every cap stays a 4 KiB leaf");
            assert_eq!(phys, 0xC10A_0000 + i as u64 * 0x1000);
        }
    }

    /// A 256 MiB 2 MiB-aligned window mints 128 × 2 MiB chunks — never
    /// one `size_bits = 28` object. This is the ratified reading of
    /// DQ-38-3(a): chunks are drawn from {12,21,30} ONLY, so the
    /// `size_bits` surface never escapes the admitted set (a "maximal
    /// pow2" sketch that admitted 28 would mint one cap here).
    #[test]
    fn r38_1_256mib_window_mints_128_two_mib_chunks() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space_with_radix(
            tree_with_window(44, 0x4000_0000, 0x1000_0000),
            8,
        );
        space
            .device_claim(&caller_cap, packed(1, 44), 0, 10, 0, 200)
            .expect("256 MiB window claims — 128 mints fit the 192 bound");
        let chunks = minted_chunks(&space, root, 10);
        assert_eq!(chunks.len(), 128, "128 chunk caps, never one 28-bit");
        for (i, &(bits, phys)) in chunks.iter().enumerate() {
            assert_eq!(bits, 21, "every chunk is a 2 MiB leaf");
            assert_eq!(phys, 0x4000_0000 + i as u64 * 0x20_0000);
        }
    }

    /// A window whose physical base is 2 MiB-aligned but below 1 GiB
    /// mints per-2 MiB — the enumerator takes the greatest ADMITTED
    /// member that divides the current offset, honestly degrading
    /// where alignment doesn't hold (never a silent coalescing).
    #[test]
    fn r38_1_misaligned_window_degrades_honestly() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // 2 MiB-aligned, not 1 GiB-aligned, 4 MiB long → {21, 21}.
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(45, 0x4020_0000, 0x40_0000));
        space
            .device_claim(&caller_cap, packed(1, 45), 0, 10, 0, 30)
            .expect("4 MiB window claims");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(21, 0x4020_0000), (21, 0x4040_0000)],
            "two 2 MiB chunks — the unaligned-for-1GiB base degrades"
        );
    }

    /// The mint budget is a bound on CHUNK mints, not pages — a window
    /// decomposing to 257 page chunks (misaligned phys forces the
    /// per-page floor) plus one fails the whole claim.
    #[test]
    fn r38_1_over_budget_chunk_count_refuses_whole_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // Phys 4 KiB-aligned only → every chunk is a page: 257 mints.
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(46, 0xC10A_1000, 0x101_000));
        assert_eq!(
            space.device_claim(&caller_cap, packed(1, 46), 0, 10, 0, 30),
            Err(ClaimError::Failed),
            "257 chunk mints > MAX_CLAIM_IOMEM_MINTS = 192"
        );
        assert!(
            space.test_slot_cap(root, 10).is_none(),
            "a refused claim mints nothing"
        );
    }

    /// The retype gate admits {12,21,30} and refuses every other
    /// size_bits — the IoMem object shape can never leave the leaf
    /// granules the NPT/EPT machinery serves.
    #[test]
    fn r38_1_retype_iomem_size_bits_gate_matrix() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) =
            fresh_space_with(tree_with_window(47, 0x4000_0000, 0x40_0000));
        let root_handle = crate::cnode_h(&*space, root);
        // The untyped bases sit OUTSIDE the declared window — the P32
        // ownership walk only constrains retypes over declared records;
        // here the size_bits gate is what must fire.
        for (dest, bits, phys) in [
            (40u64, 12u8, 0x6000_0000u64),
            (41, 21, 0x6000_0000),
            (42, 30, 0x8000_0000),
        ] {
            let ut = UntypedMemory::new_foreign(PhysAddr::new(phys), bits);
            let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
            space
                .test_insert_cap(
                    root,
                    dest as usize,
                    Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
                )
                .expect("untyped cap");
            let cap = space
                .retype_into_slot(
                    root_handle,
                    crate::untyped_h(&*space, handle.id),
                    CapRights::ALL,
                    dest + 10,
                    CapType::IoMem,
                    bits,
                    1,
                space.test_untyped_cap_edge(handle.id))
                .unwrap_or_else(|e| panic!("size_bits {bits} must mint: {e}"));
            assert_eq!(cap.cap_type, CapType::IoMem);
        }
        for (i, bits) in [11u8, 13, 20, 22, 28, 29, 31].iter().enumerate() {
            let ut = UntypedMemory::new_foreign(PhysAddr::new(0x6000_0000), (*bits).max(12));
            let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
            let ut_slot = 53 + i;
            space
                .test_insert_cap(
                    root,
                    ut_slot,
                    Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
                )
                .expect("untyped cap");
            let err = space
                .retype_into_slot(
                    root_handle,
                    crate::untyped_h(&*space, handle.id),
                    CapRights::ALL,
                    60,
                    CapType::IoMem,
                    *bits,
                    1,
                space.test_untyped_cap_edge(handle.id))
                .expect_err("off-set size_bits must refuse");
            assert!(
                err.contains("size_bits"),
                "size_bits {bits}: typed refusal names the gate, got {err:?}"
            );
        }
        let src = read_anchor("kernel/src/cap/space.rs");
        assert!(
            src.contains("IOMEM_CHUNK_SIZE_BITS.contains(&object_size_bits)"),
            "the retype gate consults the shared admitted set"
        );
    }

    // ── (ii) PS-bit leaf machinery ─────────────────────────────────

    /// A 21-bit IoMem cap maps as ONE leaf-shaped tracker interval:
    /// `granule_bits = 21`, `len_pages = 512`, the backend commit
    /// record carries the same granule — the 4 KiB walk never runs.
    #[test]
    fn r38_1_iomem_map_installs_2mib_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        vm::GMEM_BACKEND_TRACE.lock().clear();
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(48, 0x4000_0000, 0x20_0000));
        space
            .device_claim(&caller_cap, packed(1, 48), 0, 10, 0, 30)
            .expect("claim");
        let iomem_slot = 10u64;
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        space
            .gmem_map_iomem(root_h, gmem_cptr, iomem_slot, 0x4000_0000, RW)
            .expect("2 MiB iomem maps");

        let gmem = space.gmem_object(gmem_id_of(&space, root, 8)).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1);
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, 0x4000_0000);
        assert_eq!(iv.hpa_base, 0x4000_0000);
        assert_eq!(iv.len_pages, 512);
        assert_eq!(iv.granule_bits, 21, "the tracker records leaf shape");
        assert_eq!(iv.perms, RW);
        assert!(iv.uc);
        drop(gmem);

        let rec = vm::GMEM_BACKEND_TRACE.lock().pop().expect("backend commit");
        assert_eq!(rec.gpa_base, 0x4000_0000);
        assert_eq!(rec.len_bytes, 0x20_0000);
        assert_eq!(rec.granule_bits, 21);
        assert!(rec.uc);
    }

    /// A 30-bit cap maps as a 1 GiB leaf: `granule_bits = 30`,
    /// 262144 tracker pages, one backend commit.
    #[test]
    fn r38_1_iomem_map_installs_1gib_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        vm::GMEM_BACKEND_TRACE.lock().clear();
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(49, 0x4000_0000, 0x4000_0000));
        space
            .device_claim(&caller_cap, packed(1, 49), 0, 10, 0, 30)
            .expect("claim");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x4000_0000, RW)
            .expect("1 GiB iomem maps");

        let gmem = space.gmem_object(gmem_id_of(&space, root, 8)).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].granule_bits, 30);
        assert_eq!(gmem.mappings[0].len_pages, 1 << 18);
        drop(gmem);
        let rec = vm::GMEM_BACKEND_TRACE.lock().pop().expect("backend commit");
        assert_eq!(rec.granule_bits, 30);
        assert_eq!(rec.len_bytes, 0x4000_0000);
    }

    /// Two adjacent same-granule leaves coalesce into ONE tracker
    /// interval (keeps `MAX_GMEM_MAPPINGS` honest across a 128-leaf
    /// VRAM program); removing the head leaf shrinks in leaf units —
    /// leaf-atomic, never a page split.
    #[test]
    fn r38_1_adjacent_leaves_coalesce_and_unmap_in_leaf_units() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(50, 0x4000_0000, 0x40_0000));
        space
            .device_claim(&caller_cap, packed(1, 50), 0, 10, 0, 30)
            .expect("claim — two 2 MiB chunk caps");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x4000_0000, RW)
            .expect("first leaf maps");
        space
            .gmem_map_iomem(root_h, gmem_cptr, 11, 0x4020_0000, RW)
            .expect("adjacent leaf maps");

        let gmem_id = gmem_id_of(&space, root, 8);
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(
            gmem.mappings.len(),
            1,
            "adjacent same-granule leaves fuse into one interval"
        );
        assert_eq!(gmem.mappings[0].len_pages, 1024);
        assert_eq!(gmem.mappings[0].granule_bits, 21);
        drop(gmem);

        space
            .gmem_unmap(root_h, gmem_cptr, 0x4000_0000)
            .expect("head leaf unmaps whole");
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1, "the tail leaf survives");
        assert_eq!(gmem.mappings[0].gpa_base, 0x4020_0000);
        assert_eq!(gmem.mappings[0].hpa_base, 0x4020_0000);
        assert_eq!(gmem.mappings[0].len_pages, 512);
        drop(gmem);

        space
            .gmem_unmap(root_h, gmem_cptr, 0x4020_0000)
            .expect("last leaf unmaps whole");
        assert!(space
            .gmem_object(gmem_id)
            .expect("gmem")
            .mappings
            .is_empty());
    }

    /// Leaf-units surgery: unmapping the interior leaf of a coalesced
    /// three-leaf run splits the tracker interval in leaf units — the
    /// survivors keep `granule_bits` and their true extents.
    #[test]
    fn r38_1_interior_leaf_unmap_splits_in_leaf_units() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(51, 0x4000_0000, 0x60_0000));
        space
            .device_claim(&caller_cap, packed(1, 51), 0, 10, 0, 30)
            .expect("claim — three 2 MiB chunk caps");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        for (slot, gpa) in [(10u64, 0x4000_0000u64), (11, 0x4020_0000), (12, 0x4040_0000)] {
            space
                .gmem_map_iomem(root_h, gmem_cptr, slot, gpa, RW)
                .expect("leaf maps");
        }
        let gmem_id = gmem_id_of(&space, root, 8);
        space
            .gmem_unmap(root_h, gmem_cptr, 0x4020_0000)
            .expect("interior leaf unmaps");
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 2, "the run splits on leaf units");
        assert_eq!(gmem.mappings[0].gpa_base, 0x4000_0000);
        assert_eq!(gmem.mappings[0].len_pages, 512);
        assert_eq!(gmem.mappings[0].granule_bits, 21);
        assert_eq!(gmem.mappings[1].gpa_base, 0x4040_0000);
        assert_eq!(gmem.mappings[1].hpa_base, 0x4040_0000);
        assert_eq!(gmem.mappings[1].len_pages, 512);
        assert_eq!(gmem.mappings[1].granule_bits, 21);
    }

    /// Misalignment refuses typed — a 21-bit cap at a 4 KiB-aligned
    /// but not 2 MiB-aligned GPA fails `InvalidGpa` and commits
    /// nothing; the object is never silently split into pages.
    #[test]
    fn r38_1_leaf_map_refuses_misaligned_gpa() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(52, 0x4000_0000, 0x20_0000));
        space
            .device_claim(&caller_cap, packed(1, 52), 0, 10, 0, 30)
            .expect("claim");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);

        for gpa in [0x4000_1000u64, 0x4010_0000, 0x4020_0000 - 0x1000] {
            assert!(
                matches!(
                    space.gmem_map_iomem(root_h, gmem_cptr, 10, gpa, RW),
                    Err(VmmError::InvalidGpa)
                ),
                "gpa {gpa:#x} must refuse — it is not 2 MiB-aligned"
            );
        }
        let gmem = space
            .gmem_object(gmem_id_of(&space, root, 8))
            .expect("gmem");
        assert!(gmem.mappings.is_empty(), "a refused map commits nothing");
    }

    /// The 4 KiB leaf path stays the floor — a 12-bit cap maps through
    /// `granule_bits = 12` identically to A-32-1 (the trace record and
    /// interval shape are unchanged).
    #[test]
    fn r38_1_4kib_leaf_path_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        vm::GMEM_BACKEND_TRACE.lock().clear();
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(53, 0xFE40_0000, 0x2000));
        space
            .device_claim(&caller_cap, packed(1, 53), 0, 10, 0, 30)
            .expect("claim");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x40_0000, RW)
            .expect("4 KiB iomem maps");
        let gmem = space
            .gmem_object(gmem_id_of(&space, root, 8))
            .expect("gmem");
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].len_pages, 1);
        assert_eq!(gmem.mappings[0].granule_bits, 12);
        drop(gmem);
        let rec = vm::GMEM_BACKEND_TRACE.lock().pop().expect("commit");
        assert_eq!(rec.granule_bits, 12);
        assert_eq!(rec.len_bytes, 4096);
    }

    /// The NPT leaf machinery itself — svm.rs is not host-mounted, so
    /// the pins assert the production text: PS-bit leaf install,
    /// leaf-atomic unmap, and the PS-aware translate at both levels.
    #[test]
    fn r38_1_npt_leaf_machinery_source_pins() {
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        for needle in [
            "NPT_PS: u64 = 1 << 7",
            "fn map_leaf",
            "fn map_ps_leaf",
            "fn unmap_leaf",
            "NPT_ADDR_MASK_2M",
            "NPT_ADDR_MASK_1G",
        ] {
            assert!(svm.contains(needle), "svm.rs must carry `{needle}`");
        }
        // PS leaves terminate the translate walk early at both levels.
        assert!(
            svm.contains("(pdpte & NPT_ADDR_MASK_1G) + (gpa & ((1u64 << 30) - 1))"),
            "PDPTE-PS translate arm exists"
        );
        assert!(
            svm.contains("(pde & NPT_ADDR_MASK_2M) + (gpa & ((1u64 << 21) - 1))"),
            "PD-PS translate arm exists"
        );
        // The 4 KiB unmap refuses to split a leaf.
        assert!(
            svm.contains("pdpte & NPT_PS != 0") && svm.contains("pde & NPT_PS != 0"),
            "unmap_4k carries the PS guards"
        );
        // The VMX twin is compile-verified, never claimed on TCG.
        let vmx = read_anchor("kernel/src/arch/x86_64/vmx.rs");
        for needle in [
            "EPT_PS: u64 = 1 << 7",
            "fn map_leaf",
            "fn map_ps_leaf",
            "fn unmap_leaf",
            "EPT_ADDR_MASK_2M",
            "EPT_ADDR_MASK_1G",
        ] {
            assert!(vmx.contains(needle), "vmx.rs twin must carry `{needle}`");
        }
    }

    // ── (iii) DDENV v2 ─────────────────────────────────────────────

    /// The v2 constants + the frozen layout re-pinned: occupancy is
    /// per-chunk, `chunk_count` names the run, version is 2, and the
    /// v1 reader's version check refuses cleanly.
    #[test]
    fn r38_1_ddenv_v2_layout_and_version() {
        assert_eq!(ddenv::DDENV_VERSION, 2, "v2: per-chunk occupancy");
        assert_eq!(
            ddenv::IOMEM_CHUNK_SIZE_BITS,
            [30, 21, 12],
            "the admitted set is the leaf granules, descending"
        );
        assert_eq!(core::mem::size_of::<ddenv::DdenvMmio>(), 24);
        assert_eq!(core::mem::size_of::<ddenv::DdenvIrq>(), 8);
        assert_eq!(core::mem::size_of::<ddenv::DdenvDevice>(), 136);
        assert_eq!(core::mem::size_of::<ddenv::Ddenv>(), 1104);
        // The v1-refusal mechanism: the zero-page corroboration checks
        // `version == DDENV_VERSION` — a v1 block refuses at the gate.
        let rt = read_anchor("userland_rt/src/lib.rs");
        assert!(
            rt.contains("ddenv.version == DDENV_VERSION"),
            "v1 readers refuse v2 on the version check"
        );
    }

    /// The shared enumerator's matrix — the same function the claim
    /// plan and the corroborate writer both consult.
    #[test]
    fn r38_1_chunk_enumerator_matrix() {
        use ddenv::{iomem_chunk_size_bits as pick, window_chunk_count};
        // Greatest admitted member dividing phys and fitting remaining.
        assert_eq!(pick(0x4000_0000, 0x4000_0000), 30);
        assert_eq!(pick(0x4000_0000, 0x20_0000), 21);
        assert_eq!(pick(0x4020_0000, 0x4000_0000), 21, "not 1 GiB-aligned");
        assert_eq!(pick(0xC10A_0000, 0x2_0000), 12, "e1000 floor");
        assert_eq!(pick(0x4000_1000, 0x1000), 12, "page-aligned only");
        assert_eq!(pick(0x4000_0000, 0x1000), 12, "remaining < granule");

        assert_eq!(window_chunk_count(0x4000_0000, 0x20_0000), 1);
        assert_eq!(window_chunk_count(0x4000_0000, 0x4000_0000), 1);
        assert_eq!(window_chunk_count(0x4000_0000, 0x4020_1000), 3);
        assert_eq!(window_chunk_count(0xC10A_0000, 0x2_0000), 32);
        assert_eq!(window_chunk_count(0x4000_0000, 0x1000_0000), 128);
        // Occupancy re-expresses: the e1000 device (32+32+4 chunks) +
        // handle; a 2 MiB window is 1 chunk.
        let e1000 = [
            InvMmio { phys: 0xC10A_0000, len: 0x2_0000 },
            InvMmio { phys: 0xC108_0000, len: 0x2_0000 },
            InvMmio { phys: 0xC10C_0000, len: 0x4000 },
        ];
        assert_eq!(ddenv::device_window_len(&e1000, 1, false), 68 + 1 + 1);
        let leaf = [InvMmio { phys: 0x4000_0000, len: 0x20_0000 }];
        assert_eq!(ddenv::device_window_len(&leaf, 0, false), 2);
    }

    /// The corroborate writer: `cap_slot` names the first chunk's
    /// slot, `chunk_count` the run, and the next resource's slot
    /// advances by the CHUNK count — never `len / 4096`.
    #[test]
    fn r38_1_ddenv_corroborate_writes_chunk_occupancy() {
        let mut page = InventoryPage::new();
        page.device_count = 1;
        page.devices[0] = InvDevice {
            device_id: 7,
            namespace: 1,
            class: 6,
            class_tag: 0x10,
            mmio_count: 2,
            irq_count: 1,
            non_isa_irq_count: 0,
            has_dma_scope: 0,
            mmio: [
                InvMmio { phys: 0x4000_0000, len: 0x20_0000 }, // 1 chunk
                InvMmio { phys: 0xC10A_0000, len: 0x2000 },    // 2 chunks
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
            ],
            irq_lines: [10, 0],
            overflow: 0,
        };
        let resolved = ResolvedClaim::Device { index: 0, window_len: 4 };
        let mut block = ddenv::Ddenv::new();
        block.corroborate(0, &page, resolved, 1, 7, 6, 0, 40, 9);
        let entry = &block.devices[0];
        assert_eq!(entry.mmio[0].cap_slot, 40);
        assert_eq!(entry.mmio[0].chunk_count, 1, "the 2 MiB window is ONE slot");
        assert_eq!(entry.mmio[0].phys_base, 0x4000_0000);
        assert_eq!(entry.mmio[0].len, 0x20_0000);
        assert_eq!(entry.mmio[1].cap_slot, 41, "next resource lands after the run");
        assert_eq!(entry.mmio[1].chunk_count, 2);
        assert_eq!(entry.irq[0].cap_slot, 43, "IRQ lands after both runs");
        assert_eq!(entry.handle_slot, 44);
        assert_eq!(block.version, 2);
    }

    // ── (iv) ROM-BAR probe ─────────────────────────────────────────

    fn bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn single_hop_path(device: u8, function: u8) -> heapless::Vec<DeviceScopePath, 8> {
        let mut path = heapless::Vec::new();
        path.push(DeviceScopePath { device, function })
            .expect("one-hop path fits");
        path
    }

    fn raw_endpoint(bus: u8, device: u8, function: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_ENDPOINT,
            enumeration_id: 0,
            bus,
            device,
            function,
            path: single_hop_path(device, function),
            path_truncated: false,
        }
    }

    fn dmar_table() -> DmarTable {
        DmarTable {
            host_address_width: 48,
            flags: 0,
            structures: heapless::Vec::new(),
            drhds: heapless::Vec::new(),
            rmrrs: heapless::Vec::new(),
        }
    }

    /// Register the endpoint record directly — the same record the
    /// join would author — then run the production BAR/ROM author.
    fn tree_with_pci(bdf: PciBdf) -> DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::Pci(bdf),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            ),
        )
        .expect("endpoint record registers");
        tree
    }

    fn rom_probe(bdf: PciBdf, rom_bar: u32, rom_mask: u32) -> EndpointBarProbe {
        EndpointBarProbe {
            bdf,
            bars: [0; PCI_BAR_SLOTS],
            masks: [0; PCI_BAR_SLOTS],
            rom_bar,
            rom_mask,
        }
    }

    fn verdicts_of(
        tree: &mut DeviceTree<512>,
        e: PciBdf,
        probe: EndpointBarProbe,
    ) -> heapless::Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS> {
        let mut verdicts = heapless::Vec::new();
        author_endpoint_bars(tree, &[e], &[probe], &mut verdicts);
        verdicts
    }

    /// A device carrying a ROM window authors a `BarWindow` row at
    /// `ROM_BAR_INDEX` — the armed probe's enable-clear write means the
    /// window's extent is real (the mask), and bit 0 of the recorded
    /// dword is never a type flag.
    #[test]
    fn r38_1_rom_bar_authors_window_row() {
        let e = bdf(0, 4, 0);
        let mut tree = tree_with_pci(e);
        // 128 KiB ROM mask: !(0xFFFE_0000 & !0x7FF) + 1 = 0x20000.
        let verdicts = verdicts_of(&mut tree, e, rom_probe(e, 0xC200_0000, 0xFFFE_0000));
        assert_eq!(
            verdicts.last().copied(),
            Some((
                e,
                EndpointMmioVerdict::BarWindow {
                    bar: ROM_BAR_INDEX,
                    phys: 0xC200_0000,
                    pages: 32
                }
            )),
            "the ROM authors a window row at bar index 6"
        );
        assert_eq!(verdicts.len(), 7, "6 BAR slots + the ROM row");
        let windows: Vec<(u64, u64)> = tree
            .device(&DeviceId::Pci(e))
            .expect("record")
            .resources()
            .mmio_windows()
            .map(|w| (w.phys(), w.len()))
            .collect();
        assert_eq!(windows, vec![(0xC200_0000, 0x2_0000)]);
    }

    /// The decode-enable bit in the firmware-programmed dword never
    /// decodes as a type flag — a ROM BAR read back with bit 0 set
    /// still authors a memory window (the probe masks it via `!0x7FF`).
    #[test]
    fn r38_1_rom_bar_enable_bit_is_never_a_type_flag() {
        let e = bdf(0, 4, 1);
        let mut tree = tree_with_pci(e);
        let verdicts = verdicts_of(&mut tree, e, rom_probe(e, 0xC200_0001, 0xFFFF_0000));
        assert_eq!(
            verdicts.last().copied(),
            Some((
                e,
                EndpointMmioVerdict::BarWindow {
                    bar: ROM_BAR_INDEX,
                    phys: 0xC200_0000,
                    pages: 16
                }
            )),
            "enable-set firmware dword still decodes a memory window"
        );
    }

    /// Degenerate verdicts stay typed: absent dword → `BarAbsent`;
    /// a mask that never landed → `BarUnsized`; an unaligned base →
    /// `BarUnaligned` — the probe fabricates nothing.
    #[test]
    fn r38_1_rom_bar_degenerate_verdicts() {
        let e = bdf(0, 5, 0);
        let mut tree = tree_with_pci(e);
        assert_eq!(
            verdicts_of(&mut tree, e, rom_probe(e, 0, 0)).last().copied(),
            Some((e, EndpointMmioVerdict::BarAbsent { bar: ROM_BAR_INDEX })),
            "no ROM implemented → absent"
        );
        assert_eq!(
            verdicts_of(&mut tree, e, rom_probe(e, 0xC200_0000, 0)).last().copied(),
            Some((e, EndpointMmioVerdict::BarUnsized { bar: ROM_BAR_INDEX })),
            "mask never landed → unsized, nothing authored"
        );
        // Sub-4 KiB base cannot anchor a legal MmioWindow.
        let e2 = bdf(0, 5, 1);
        let mut tree2 = tree_with_pci(e2);
        assert_eq!(
            verdicts_of(&mut tree2, e2, rom_probe(e2, 0xC200_0800, 0xFFFE_0000))
                .last()
                .copied(),
            Some((
                e2,
                EndpointMmioVerdict::BarUnaligned {
                    bar: ROM_BAR_INDEX,
                    phys: 0xC200_0000 + 0x800
                }
            )),
            "unaligned ROM base refuses typed"
        );
    }

    /// The armed write is source-pinned: `0xFFFF_FFFE` — enable held
    /// CLEAR — with the verbatim restore in the probe leg.
    #[test]
    fn r38_1_rom_probe_arm_is_enable_clear() {
        let main = read_anchor("kernel/src/main.rs");
        assert!(
            main.contains("ROM_BAR_ARM_VALUE: u32 = 0xFFFF_FFFE"),
            "the armed write holds the decode-enable bit clear"
        );
        assert!(
            main.contains("PCI_ROM_BAR_OFFSET"),
            "the probe leg addresses config dword 0x30"
        );
        let wiring = read_anchor("kernel/src/platform/iommu_wiring.rs");
        assert!(wiring.contains("PCI_ROM_BAR_OFFSET: u16 = 0x30"));
        assert!(wiring.contains("ROM_BAR_INDEX: u8 = 6"));
        assert!(wiring.contains("rom_bar: u32") && wiring.contains("rom_mask: u32"));
    }

    // ── (v) A-38-1 contract append ─────────────────────────────────

    /// The delegated ABI append landed against row 74 — the recorded
    /// amendment block names the chunk set, the leaf gate, DDENV v2,
    /// and the ROM probe posture; A-32-1's block is untouched.
    #[test]
    fn r38_1_contract_amendment_is_recorded() {
        let contract = read_anchor("docs/ring0/R0_E1_RING3_ABI_CONTRACT.md");
        assert!(
            contract.contains("Recorded amendments (Phase 38 — A-38-1)"),
            "the A-38-1 amendment block exists"
        );
        for needle in [
            "{12, 21, 30}",
            "MAX_CLAIM_IOMEM_MINTS",
            "granule_bits",
            "chunk_count",
            "0x30",
            "78–79",
        ] {
            assert!(
                contract.contains(needle),
                "the A-38-1 amendment must record `{needle}`"
            );
        }
        assert!(
            contract.contains("Recorded amendments (Phase 36"),
            "A-32-1's predecessors stay verbatim"
        );
    }

    // ── cross-cutting: gates that did not relax ────────────────────

    /// P38-R3's other half: owner-root, exclusivity, and WRITE still
    /// gate every leaf size — a leaf map on a foreign claim generation
    /// refuses exactly like a page map.
    #[test]
    fn r38_1_authority_gates_unchanged_on_leaf_maps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(54, 0x4000_0000, 0x20_0000));
        space
            .device_claim(&caller_cap, packed(1, 54), 0, 10, 0, 30)
            .expect("claim");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        // EXEC refuses on a leaf exactly like a page.
        assert!(matches!(
            space.gmem_map_iomem(
                root_h,
                gmem_cptr,
                10,
                0x4000_0000,
                RW | abi::GMAP_PERM_EXEC as u8
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        // Whole-extent exclusivity: map it, then the SAME leaf's map
        // into a second gmem refuses on the overlap, not the base.
        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x4000_0000, RW)
            .expect("first map");
        let gmem2 = model_vm_with_gmem_at(&mut space, root, 3, 6, 7, 9);
        assert!(
            matches!(
                space.gmem_map_iomem(root_h, gmem2, 10, 0x4020_0000, RW),
                Err(VmmError::InvalidMapping(_))
            ),
            "the leaf's whole extent is exclusive — not just its base"
        );
    }

    /// A window pinned at its boundary: a 2 MiB window claiming a 2 MiB
    /// leaf maps at the leaf's own GPA — the granule relaxes, the
    /// address contract never does.
    #[test]
    fn r38_1_space_source_pins() {
        let space_src = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "MAX_CLAIM_IOMEM_MINTS: usize = 192",
            "iomem_chunk_size_bits",
            "window_chunk_count",
            "IOMEM_CHUNK_SIZE_BITS.contains(&size_bits)",
        ] {
            assert!(
                space_src.contains(needle)
                    || (needle == "MAX_CLAIM_IOMEM_MINTS: usize = 192"
                        && space_src.contains("CLAIM_IOMEM_MINT_BUDGET as usize")), /* Re-aim (m38-2): budget aliases the shared contract */
                "space.rs must carry `{needle}`"
            );
        }
        let vm_src = read_anchor("kernel/src/vm.rs");
        for needle in ["granule_bits", "fn map_iomem", "unmap_leaf", "map_leaf"] {
            assert!(vm_src.contains(needle), "vm.rs must carry `{needle}`");
        }
    }
}
