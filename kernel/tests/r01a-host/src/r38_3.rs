//! Phase 38.3 — the A-38-1 host contract pins (ratified
//! PLAN-PHASE38.md row 38.3):
//!
//! - **Mint-chunk enumeration (i)** — `ddenv::iomem_chunk_size_bits`
//!   picks the GREATEST admitted member of {30,21,12} dividing the
//!   chunk's phys and fitting the remaining extent, re-picking at
//!   every offset (a window crossing a 1 GiB boundary mints a 30-bit
//!   chunk mid-window); non-admitted sizes are never returned and a
//!   phys misaligned to the chosen granule refuses typed at map —
//!   never silently clamped.
//! - **Size-bits gate matrix (ii)** — retype admits {12,21,30} and
//!   typed-refuses every other `size_bits` over the whole u8 domain
//!   (the verbatim gate string), the map-side twin gate shares the
//!   set, and `MAX_CLAIM_IOMEM_MINTS = 192` budgets CHUNK mints, not
//!   pages: 192 chunks claim at the bound, the 193rd refuses whole.
//! - **Leaf-level matrix (iii)** — install→translate→unmap
//!   round-trips at each leaf level (4 KiB / 2 MiB PD-PS / 1 GiB
//!   PDPTE-PS), leaf-atomic unmap at an interior gpa, mixed-granule
//!   neighbors never fusing, and `InvalidGpa`/`InvalidMapping` typed
//!   refusals on impossible addresses.
//! - **DDENV v2 (iv)** — `DDENV_VERSION = 2`, the frozen repr(C)
//!   offsets, `DdenvMmio.chunk_count` occupancy = chunk count on the
//!   still-24B wire, the v1-reader version refusal, and the
//!   per-mapping `granule_bits` record.
//! - **ROM shadow class (v)** — `ROM_BAR_INDEX = 6`, the `0x30`
//!   dword armed `0xFFFF_FFFE` with decode-enable held clear through
//!   the shadow cycle, and every reachable verdict arm exercised
//!   ({BarAbsent, BarUnsized, BarUnaligned, BarWindow, BarConflict,
//!   WindowBound}); the arms a `u32` dword can never reach are
//!   source-pinned with named-honest cover.
//! - **4 KiB-path non-regression (vi)** — page-granule mints/maps stay
//!   byte-identical; per-window decomposition is independent; the
//!   193rd page-mint refuses exactly like the 193rd chunk.
//!
//! **Dispositions (vii)** — pins that could not be written against a
//! public/test-visible surface, and the honest structural equivalent
//! used (each names the covering behavioral cell):
//!   1. `svm.rs`/`vmx.rs` walk machinery (translate PS arms, leaf
//!      clears, `map_leaf` dispatch) is feature-gated off the host
//!      build — pinned verbatim via `read_anchor`; the behavioral
//!      cover is the tracker/backend-trace record the host-visible
//!      map produces (`granule_bits` IS the leaf level the guest
//!      sees).
//!   2. `userland_rt::corroborate_ddenv_zero`'s v1 gate is ring-3 —
//!      source-pinned; the behavioral cover asserts the gate
//!      predicate fails on a `version = 1` block on the mounted
//!      `ddenv` struct.
//!   3. The retype belt's `AddressOverflow` arm is unreachable via
//!      caps: `is_address_in_usable_ram` evaluates `phys + size` ahead
//!      of `MmioWindow::new`, and a wrapping phys panics that add in a
//!      debug host build (on release it wraps → `in_usable = false` →
//!      the belt's `"invalid retype window"` fires). The belt's
//!      reachable arm (sub-page phys) is pinned behaviorally.
//!   4. `gmem_map_iomem`'s non-admitted-`size_bits` gate and `hpa_end`
//!      overflow arm are unreachable via caps (retype refuses those
//!      objects before they can exist — the refusals pinned
//!      behaviorally); both arms are source-pinned, and the twin
//!      object-level gates in `GuestMemoryObject::map_iomem` are
//!      exercised directly.
//!   5. `BarRangeOverflow`/`BarIo`/`BarReserved` at `bar = 6` are
//!      unreachable from a `u32` config dword (32-bit phys cannot
//!      wrap `u64`; the ROM decode is memory-only — no `decode_bar`
//!      arm runs): source-pinned on the shared `author_bar_window`
//!      arms, covered behaviorally by the reachable
//!      conflict/bound/unaligned cells.
//!   6. `MAX_CLAIM_IOMEM_MINTS` is module-private — source-pinned;
//!      the at-bound/over-bound claims are the behavioral evidence
//!      the bound is exactly 192.

#[cfg(test)]
mod tests {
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
        DeviceId, DeviceTree, DeviceType, PlatformDevice, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        author_endpoint_bars, EndpointBarProbe, EndpointMmioVerdict, MAX_MMIO_VERDICTS,
        PCI_BAR_SLOTS, ROM_BAR_INDEX,
    };
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::syscall::abi;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── claim-side helpers (r38_1 idiom, self-contained) ───────────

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

    fn platform_device(id: u64) -> PlatformDevice {
        PlatformDevice::new(
            DeviceId::platform(DECLARED_DEVICE_NAMESPACE, id),
            DeviceType::Generic(0x10),
            DeviceCapabilities::from_bits(0),
            InterruptSource::LegacyIsaLine { line: 0 },
        )
    }

    fn tree_with_window(id: u64, phys: u64, len: u64) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            platform_device(id)
                .try_with_mmio_window(phys, len)
                .expect("window declares"),
        )
        .expect("device registers");
        Box::leak(Box::new(tree))
    }

    /// A record declaring several disjoint windows — decomposition is
    /// per window, never across them.
    fn tree_with_windows(id: u64, windows: &[(u64, u64)]) -> &'static DeviceTree<512> {
        let mut device = platform_device(id);
        for &(phys, len) in windows {
            device = device.try_with_mmio_window(phys, len).expect("window declares");
        }
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(device).expect("device registers");
        Box::leak(Box::new(tree))
    }

    fn fresh_space_with(tree: &'static DeviceTree<512>) -> (Box<CapabilitySpace>, u64, Capability) {
        fresh_space_with_radix(tree, 6)
    }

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

    /// The chunk sequence the shared enumerator derives for a window —
    /// the oracle `minted_chunks` must equal, byte-for-byte.
    fn enumerated_chunks(phys: u64, len: u64) -> Vec<(u8, u64)> {
        let mut out = Vec::new();
        let mut cursor = 0u64;
        while cursor < len {
            let chunk_phys = phys + cursor;
            let bits = ddenv::iomem_chunk_size_bits(chunk_phys, len - cursor);
            out.push((bits, chunk_phys));
            cursor += 1u64 << bits;
        }
        out
    }

    /// Insert a foreign untyped cap at `untyped_slot` and retype one
    /// IoMem object out of it into `dest_slot` — the only route that
    /// fabricates an IoMem object whose phys the declare-time window
    /// gates never normalized.
    fn fabricate_iomem(
        space: &mut CapabilitySpace,
        root: u64,
        untyped_slot: usize,
        dest_slot: u64,
        untyped_phys: u64,
        untyped_bits: u8,
        obj_bits: u8,
    ) -> Result<Capability, &'static str> {
        let ut = UntypedMemory::new_foreign(PhysAddr::new(untyped_phys), untyped_bits);
        let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                untyped_slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        space.retype_into_slot(
            crate::cnode_h(&*space, root),
            crate::untyped_h(&*space, handle.id),
            CapRights::ALL,
            dest_slot,
            CapType::IoMem,
            obj_bits,
            1,
                space.test_untyped_cap_edge(handle.id))
    }

    // ── GuestMemory fixture (r32_1 idiom) ──────────────────────────

    /// Vm + derived GuestMemory under `destination` at root slot 2
    /// (r32_1 idiom). `root_radix` is the fixture root's radix bits —
    /// the second-level cptr field starts at that bit.
    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        root_radix: u8,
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
                2 | ((authority_slot as u64) << root_radix),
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
                2 | ((vm_slot as u64) << root_radix),
                2,
                gmem_slot,
            )
            .expect("derive gmem");
        2 | ((gmem_slot as u64) << root_radix)
    }

    fn gmem_id_of(space: &CapabilitySpace, root: u64, gmem_slot: usize) -> u64 {
        space
            .test_slot_cap(space.test_slot_cap(root, 2).unwrap().object_ref, gmem_slot)
            .unwrap()
            .object_ref
    }

    const RW: u8 = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;
    const EXEC_RW: u8 = (abi::GMAP_PERM_EXEC | abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

    // ── (i) mint-chunk enumeration ─────────────────────────────────

    /// The pinned `iomem_chunk_size_bits` table: the pick is the
    /// GREATEST admitted member dividing `phys` AND fitting
    /// `remaining` — a 256 MiB extent never picks 30 however aligned
    /// the phys is, and a phys aligned only to a non-admitted size
    /// (256 MiB: a maximal-pow2 sketch would pick 28) degrades to the
    /// largest admitted divisor, never a size outside {12,21,30}.
    #[test]
    fn r38_3_pick_greatest_admitted_member_table() {
        use ddenv::iomem_chunk_size_bits as pick;
        // Full-alignment cells.
        assert_eq!(pick(0x4000_0000, 0x4000_0000), 30, "1 GiB-aligned, 1 GiB left");
        assert_eq!(pick(0x8000_0000, 0x4000_0000), 30, "2 GiB is 1 GiB-aligned");
        assert_eq!(pick(0, 0x4000_0000), 30, "phys 0 divides every granule");
        // The pinned cell: a 256 MiB extent at a 1 GiB-aligned phys —
        // remaining < 1 GiB means 30 is NEVER the pick.
        assert_eq!(
            pick(0x4000_0000, 0x1000_0000),
            21,
            "256 MiB extent at full alignment still picks 21"
        );
        // 256 MiB-aligned phys with a 2 GiB window behind it: the true
        // maximal pow2 divisor is 28 — non-admitted, so the pick is 21.
        assert_eq!(
            pick(0x1000_0000, 0x8000_0000),
            21,
            "256 MiB-aligned phys degrades to 21, never 28"
        );
        assert_eq!(pick(0x3000_0000, 0x4000_0000), 21, "768 MiB-aligned");
        assert_eq!(pick(0x4020_0000, 0x20_0000), 21, "2 MiB-aligned");
        assert_eq!(pick(0x4000_2000, 0x1FFE_0000), 12, "sub-2MiB phys");
        assert_eq!(pick(0x4000_1000, 0x20_0000), 12, "page-aligned only");
        // A sub-page phys still returns 12 — the floor never refuses;
        // alignment is the declare-time gate's problem, not the
        // enumerator's.
        assert_eq!(pick(0x4000_0800, 0x1000), 12, "the floor never errors");
        assert_eq!(pick(0x4000_0000, 0x1000), 12, "remaining < granule");
        // Exhaustive sweep: over a (phys-alignment × remaining) grid the
        // result is ALWAYS in the admitted set — a size_bits outside
        // {12,21,30} is never returned.
        for phys_step in [0x1000u64, 0x10_0000, 0x20_0000, 0x1000_0000] {
            for remaining in [0x1000u64, 0x20_0000, 0x1000_0000, 0x4000_0000, 0x8000_0000] {
                for k in 0..4u64 {
                    let bits = pick(0x4000_0000 + k * phys_step, remaining);
                    assert!(
                        ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&bits),
                        "phys={:#x} remaining={remaining:#x} picked non-admitted {bits}",
                        0x4000_0000 + k * phys_step
                    );
                }
            }
        }
    }

    /// `window_chunk_count` — the SAME enumerator the claim budget and
    /// the DDENV occupancy share — over the boundary cells: mid-window
    /// re-picks at a 1 GiB boundary, the 192/193 mint bound in chunk
    /// terms, and the per-page floor at bound.
    #[test]
    fn r38_3_window_chunk_count_boundary_cells() {
        use ddenv::window_chunk_count;
        // A window starting 2 MiB below a 1 GiB boundary re-picks mid
        // window: one 2 MiB head chunk then a whole 1 GiB leaf.
        assert_eq!(window_chunk_count(0x3FE0_0000, 0x4020_0000), 2);
        // The bound in chunk terms: 384 MiB at 2 MiB granularity is
        // exactly MAX_CLAIM_IOMEM_MINTS; one more chunk crosses it.
        assert_eq!(window_chunk_count(0x4000_0000, 0x1800_0000), 192);
        assert_eq!(window_chunk_count(0x4000_0000, 0x1820_0000), 193);
        // Page-granule windows count pages: the same bound applies.
        assert_eq!(window_chunk_count(0xC10A_1000, 0xC_0000), 192);
        assert_eq!(window_chunk_count(0xC10A_1000, 0xC_1000), 193);
        // Sub-page tail and leaf+page shapes.
        assert_eq!(window_chunk_count(0x4000_0000, 0x20_1000), 2);
        assert_eq!(window_chunk_count(0x4000_0000, 0x1000), 1);
        assert_eq!(window_chunk_count(0xFE40_0000, 0x2000), 2);
        // The ratified 256 MiB occupancy: 128 chunks, never 65536 pages.
        assert_eq!(window_chunk_count(0x4000_0000, 0x1000_0000), 128);
    }

    /// The claim plan's mint stream IS the shared enumerator's cursor
    /// walk — for every window shape the `(size_bits, phys)` cap
    /// sequence is byte-identical to `iomem_chunk_size_bits` re-driven
    /// in-test. Occupancy can never diverge from the plan.
    #[test]
    fn r38_3_claim_mints_match_shared_enumerator() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        for (id, phys, len) in [
            (60u64, 0x4000_0000u64, 0x4020_1000u64), // 1 GiB + 2 MiB + page tail
            (61, 0x3FE0_0000, 0x4020_0000),          // boundary re-pick mid-window
            (62, 0xC10A_0000, 0x2_0000),             // e1000 page floor
            (63, 0x4020_0000, 0x40_0000),            // degraded per-2MiB
            (64, 0x4000_0000, 0x4000_0000),          // one 1 GiB leaf
        ] {
            let (mut space, root, caller_cap) =
                fresh_space_with_radix(tree_with_window(id, phys, len), 8);
            space
                .device_claim(&caller_cap, packed(1, id), 0, 10, 0, 240)
                .expect("window claims");
            assert_eq!(
                minted_chunks(&space, root, 10),
                enumerated_chunks(phys, len),
                "claim mints MUST equal the shared enumerator's walk \
                 for window ({phys:#x}, {len:#x})"
            );
        }
    }

    /// The boundary-crossing window mints `[(21), (30)]` in order —
    /// the mid-window re-pick is observable in the installed cap
    /// stream, not just the pure count.
    #[test]
    fn r38_3_mid_window_boundary_repicks_granule() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(65, 0x3FE0_0000, 0x4020_0000));
        space
            .device_claim(&caller_cap, packed(1, 65), 0, 10, 0, 30)
            .expect("crossing window claims");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(21, 0x3FE0_0000), (30, 0x4000_0000)],
            "2 MiB head chunk, then the 1 GiB leaf once aligned"
        );
    }

    /// A phys misaligned to the chosen granule refuses typed — never
    /// silently clamped. Three reachable layers pinned behaviorally:
    /// declare-time `MmioWindow` gates, the retype window belt (a
    /// phys+len that cannot exist refuses before minting), and the
    /// map-time `InvalidGpa` on a fabricated misaligned-for-its-granule
    /// object.
    #[test]
    fn r38_3_misaligned_phys_refused_typed_never_clamped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // Declare-time: the window contract refuses every misshapen
        // interval before a claim can see it.
        for (phys, len, err) in [
            (0xC10A_0800u64, 0x1000u64, PlatformError::InvalidProperty), // sub-page phys
            (0xC10A_0000, 0x1800, PlatformError::InvalidProperty),       // sub-page len
            (0xFFFF_FFFF_FFFF_F000, 0x2000, PlatformError::AddressOverflow), // wraps u64
            (0xC10A_0000, 0, PlatformError::EmptyInterval),              // empty
        ] {
            assert_eq!(
                platform_device(66).try_with_mmio_window(phys, len).unwrap_err(),
                err,
                "declare-time gate refuses ({phys:#x}, {len:#x}) typed"
            );
        }

        let (mut space, root, _caller_cap) =
            fresh_space_with(tree_with_window(67, 0xC10A_0000, 0x2_0000));
        // Retype belt: an IoMem object whose phys is not page-shaped
        // refuses "invalid retype window" before the untyped consumes.
        // (The belt's AddressOverflow arm is unreachable via caps —
        // `is_address_in_usable_ram` evaluates `phys + size` first;
        // since 39.8's minor-absorption the end is `checked_add` — a
        // wrap is not-usable, never the panic edge; disposition 3.)
        let err = fabricate_iomem(&mut space, root, 40, 50, 0xD000_0800, 12, 12)
            .expect_err("a sub-page retype window refuses typed");
        assert_eq!(err, "invalid retype window");

        // Map-time: a `size_bits = 21` object fabricated at a
        // 4 KiB-aligned-but-not-2 MiB phys — the map must refuse
        // InvalidGpa, never split it into pages or clamp the hpa.
        let cap = fabricate_iomem(&mut space, root, 41, 51, 0x4020_1000, 21, 21)
            .expect("misaligned-for-granule object mints — refusal is the MAP's job");
        assert_eq!(cap.cap_type, CapType::IoMem);
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 6, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        assert_eq!(
            space.gmem_map_iomem(root_h, gmem_cptr, 51, 0x4000_0000, RW),
            Err(VmmError::InvalidGpa),
            "phys misaligned to the chosen granule → InvalidGpa, never clamped"
        );
        let gmem = space
            .gmem_object(gmem_id_of(&space, root, 8))
            .expect("gmem");
        assert!(gmem.mappings.is_empty(), "a refused map commits nothing");
    }

    // ── (ii) size-bits gate matrix + budget semantics ──────────────

    /// The retype gate admits EXACTLY {12,21,30} — every other
    /// `size_bits` over the whole u8 domain refuses with the verbatim
    /// gate string (the gate runs before any shift that could panic,
    /// so {31..=255} cells are safe), and `count > 1` is refused
    /// verbatim even on an admitted size.
    #[test]
    fn r38_3_retype_gate_admits_exactly_admitted_set() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) =
            fresh_space_with_radix(tree_with_window(68, 0x4000_0000, 0x40_0000), 8);
        // One shared untyped covers every refused cell — the gate runs
        // before the untyped's watermark moves.
        let ut = UntypedMemory::new_foreign(PhysAddr::new(0x6000_0000), 12);
        let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                40,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        let root_handle = crate::cnode_h(&*space, root);
        let ut_h = crate::untyped_h(&*space, handle.id);
        for bits in 0u8..=255 {
            if ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&bits) {
                continue;
            }
            let err = space
                .retype_into_slot(root_handle, ut_h, CapRights::ALL, 60, CapType::IoMem, bits, 1,
                space.test_untyped_cap_edge(ut_h.id))
                .expect_err("non-admitted size_bits must refuse");
            assert_eq!(
                err, "IoMem retype expects size_bits in {12,21,30}",
                "size_bits {bits}: the gate names the admitted set verbatim"
            );
            assert!(
                space.test_slot_cap(root, 60).is_none(),
                "size_bits {bits}: a refused retype mints nothing"
            );
        }
        // count ≠ 1 refuses verbatim on an admitted size.
        let err = space
            .retype_into_slot(root_handle, ut_h, CapRights::ALL, 60, CapType::IoMem, 12, 2,
                space.test_untyped_cap_edge(ut_h.id))
            .expect_err("count=2 must refuse");
        assert_eq!(err, "IoMem retype supports count=1 only");
        // The admitted cells mint, each carrying its own granule.
        for (i, bits) in [12u8, 21, 30].iter().enumerate() {
            let cap = fabricate_iomem(
                &mut space,
                root,
                41 + i,
                70 + i as u64,
                [0x6000_0000u64, 0x6000_0000, 0x8000_0000][i],
                *bits,
                *bits,
            )
            .unwrap_or_else(|e| panic!("size_bits {bits} must mint: {e}"));
            let frame = space.frame_object(cap.object_ref).expect("minted frame");
            assert_eq!(frame.size_bits(), *bits, "the minted object keeps the granule");
        }
    }

    /// The map-side gate matrix at the object level: `map_iomem`
    /// admits {12,21,30} (three intervals, each recording its own
    /// `granule_bits`) and refuses every other `size_bits` with the
    /// verbatim granule string — committing nothing. Refusal ORDER is
    /// contract: the EXEC refusal fires before the granule gate, and
    /// the perms gate inside `map_range_typed` names its own reason.
    #[test]
    fn r38_3_map_iomem_gate_matrix_object_level() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        vm::GMEM_BACKEND_TRACE.lock().clear();
        let (mut space, root, _caller_cap) =
            fresh_space_with(tree_with_window(69, 0xC10A_0000, 0x2_0000));
        let _gmem_cptr = model_vm_with_gmem(&mut space, root, 6, 4, 5, 8);
        let gmem_id = gmem_id_of(&space, root, 8);

        // Every non-admitted size_bits refuses verbatim, committing
        // nothing — covers the whole u8 field, not a sample.
        for bits in 0u8..=255 {
            if ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&bits) {
                continue;
            }
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem");
            let err = gmem
                .map_iomem(0x4000_0000, PhysAddr::new(0xC10A_0000), bits, RW)
                .expect_err("non-admitted size_bits refuses");
            assert_eq!(
                err,
                VmmError::InvalidArgument("iomem map serves leaf granules {12,21,30} only"),
                "size_bits {bits}: the map gate names the admitted set verbatim"
            );
            assert!(gmem.mappings.is_empty(), "size_bits {bits}: nothing commits");
        }
        assert!(vm::GMEM_BACKEND_TRACE.lock().is_empty(), "no backend commit ran");

        // Refusal order: EXEC fires before the granule gate — a
        // non-admitted size under EXEC still names the EXEC reason.
        let gmem = space.gmem_object_mut(gmem_id).expect("gmem");
        assert_eq!(
            gmem.map_iomem(0x4000_0000, PhysAddr::new(0xC10A_0000), 28, EXEC_RW),
            Err(VmmError::InvalidArgument("iomem map refuses EXEC")),
            "EXEC refusal precedes the granule gate"
        );
        // Perms gates on an admitted granule, verbatim.
        assert_eq!(
            gmem.map_iomem(0x4000_0000, PhysAddr::new(0xC10A_0000), 12, 0),
            Err(VmmError::InvalidArgument("map perms must be non-zero"))
        );
        assert_eq!(
            gmem.map_iomem(0x4000_0000, PhysAddr::new(0xC10A_0000), 12, 0x8),
            Err(VmmError::InvalidArgument("reserved map perms bits"))
        );
        drop(gmem);

        // Admitted cells: three granules, three intervals, three
        // backend commits each recording the leaf's own granule_bits.
        for (i, bits) in [12u8, 21, 30].iter().enumerate() {
            let gpa = [0x4000_0000u64, 0x4020_0000, 0x8000_0000][i];
            let hpa = [0xC10A_0000u64, 0xC120_0000, 0x8000_0000][i];
            space
                .gmem_object_mut(gmem_id)
                .expect("gmem")
                .map_iomem(gpa, PhysAddr::new(hpa), *bits, RW)
                .unwrap_or_else(|e| panic!("size_bits {bits} maps: {e:?}"));
        }
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 3, "one interval per leaf");
        for (i, bits) in [12u8, 21, 30].iter().enumerate() {
            assert_eq!(gmem.mappings[i].granule_bits, *bits, "granule_bits records the leaf level");
            assert_eq!(
                gmem.mappings[i].len_pages,
                1u32 << (*bits - 12),
                "the interval's page count IS the leaf's page count"
            );
        }
        drop(gmem);
        let trace = vm::GMEM_BACKEND_TRACE.lock();
        assert_eq!(trace.len(), 3, "one backend commit per leaf");
        for (i, bits) in [12u8, 21, 30].iter().enumerate() {
            assert_eq!(trace[i].granule_bits, *bits);
            assert!(trace[i].uc, "claim-side iomem leaves commit UC");
        }
    }

    /// `MAX_CLAIM_IOMEM_MINTS = 192` budgets CHUNK mints, not pages —
    /// the at-bound 192-chunk claim succeeds, the 193rd chunk refuses
    /// the whole claim, and a page-granule window hits the same bound
    /// per page (the 4 KiB floor is a chunk of size_bits=12, not a
    /// second accounting).
    #[test]
    fn r38_3_budget_counts_chunks_not_pages() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        assert_eq!(ownership::MAX_DEVICE_BINDINGS, 256);
        assert_eq!(
            ownership::claim_capacity_free(),
            (64, 256),
            "fresh tables: every record and binding free"
        );

        // Occupancy in bindings: a 256 MiB claim (128 × 2 MiB chunks)
        // consumes exactly chunk-count bindings + handle + anchor —
        // never its 65536 pages.
        let (mut space, root, caller_cap) = fresh_space_with_radix(
            tree_with_window(70, 0x4000_0000, 0x1000_0000),
            8,
        );
        let (_, bindings_before) = ownership::claim_capacity_free();
        space
            .device_claim(&caller_cap, packed(1, 70), 0, 10, 0, 200)
            .expect("256 MiB window claims — 128 mints fit the bound");
        let (_, bindings_after) = ownership::claim_capacity_free();
        assert_eq!(minted_chunks(&space, root, 10).len(), 128);
        assert_eq!(
            bindings_before - bindings_after,
            128 + 2,
            "one binding per installed chunk cap + handle + anchor — chunk occupancy"
        );

        // At bound: 384 MiB at 2 MiB granularity = exactly 192 chunks.
        let (mut space, root, caller_cap) = fresh_space_with_radix(
            tree_with_window(71, 0x4000_0000, 0x1800_0000),
            8,
        );
        space
            .device_claim(&caller_cap, packed(1, 71), 0, 10, 0, 220)
            .expect("192 chunks is exactly MAX_CLAIM_IOMEM_MINTS");
        assert_eq!(minted_chunks(&space, root, 10).len(), 192);

        // One chunk over: the plan refuses before anything installs —
        // ClaimError::Failed verbatim, nothing minted, no bindings
        // consumed.
        let (mut space, root, caller_cap) = fresh_space_with_radix(
            tree_with_window(72, 0x4000_0000, 0x1820_0000),
            8,
        );
        let (_, bindings_before) = ownership::claim_capacity_free();
        assert_eq!(
            space.device_claim(&caller_cap, packed(1, 72), 0, 10, 0, 220),
            Err(ClaimError::Failed),
            "193 chunks > 192 — DEVICE_FAILED, never a truncated install"
        );
        assert!(space.test_slot_cap(root, 10).is_none(), "zero minted");
        let (_, bindings_after) = ownership::claim_capacity_free();
        assert_eq!(bindings_before, bindings_after, "a refused claim consumes nothing");

        // Page-granule at/over bound: occupancy counts page chunks
        // identically — 192 pages succeed, the 193rd page refuses.
        let (mut space, root, caller_cap) = fresh_space_with_radix(
            tree_with_window(73, 0xC10A_1000, 0xC_0000),
            8,
        );
        space
            .device_claim(&caller_cap, packed(1, 73), 0, 10, 0, 220)
            .expect("192 page chunks fit the same bound");
        assert_eq!(minted_chunks(&space, root, 10).len(), 192);
        let (mut space, _root, caller_cap) = fresh_space_with_radix(
            tree_with_window(74, 0xC10A_1000, 0xC_1000),
            8,
        );
        assert_eq!(
            space.device_claim(&caller_cap, packed(1, 74), 0, 10, 0, 220),
            Err(ClaimError::Failed),
            "193 page chunks > 192 — the bound is chunk-shaped, not byte-shaped"
        );

        // The verbatim refusal surface: Failed → SYS_ERR_DEVICE_FAILED,
        // distinct from the plumbing channel.
        assert_eq!(
            ClaimError::Failed.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_FAILED
        );
        let src = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "MAX_CLAIM_IOMEM_MINTS: usize = 192",
            "mmio_mints > MAX_CLAIM_IOMEM_MINTS",
            "window_chunk_count(w.phys(), w.len())",
        ] {
            assert!(
                src.contains(needle)
                    || (needle == "MAX_CLAIM_IOMEM_MINTS: usize = 192"
                        && src.contains("CLAIM_IOMEM_MINT_BUDGET as usize")), /* Re-aim (m38-2): budget aliases the shared contract */
                "space.rs must carry `{needle}`"
            );
        }
    }

    // ── (iii) leaf-level matrix ────────────────────────────────────

    /// Install→translate→unmap round-trips at every leaf level: the
    /// tracker interval IS the contract-visible translation product —
    /// `granule_bits` names the level, `covers_gpa` the translate
    /// domain, `hpa_base + offset` the mapping; unmap at ANY gpa the
    /// leaf covers removes it whole (leaf-atomic — there is no "4 KiB
    /// of a 2 MiB leaf").
    #[test]
    fn r38_3_leaf_round_trip_install_translate_unmap_all_levels() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // (window phys/len, claim id, gpa, unmap gpa, expected granule_bits, expected len_pages)
        for (phys, len, id, gpa, unmap_gpa, bits, pages) in [
            // 12-level: a page-floor window's leaf.
            (0xFE40_0000u64, 0x1000u64, 75u64, 0x4000_0000u64, 0x4000_0000u64, 12u8, 1u32),
            // 21-level: unmap at an INTERIOR gpa — the whole PD leaf goes.
            (0x4000_0000, 0x20_0000, 76, 0x4000_0000, 0x4000_0000 + 100 * 0x1000, 21, 512),
            // 30-level: unmap deep inside the 1 GiB leaf.
            (
                0x4000_0000,
                0x4000_0000,
                77,
                0x8000_0000,
                0x8000_0000 + 0x3FFF_F000,
                30,
                1 << 18,
            ),
        ] {
            vm::GMEM_BACKEND_TRACE.lock().clear();
            let (mut space, root, caller_cap) =
                fresh_space_with_radix(tree_with_window(id, phys, len), 8);
            space
                .device_claim(&caller_cap, packed(1, id), 0, 10, 0, 220)
                .expect("claim");
            let gmem_cptr = model_vm_with_gmem(&mut space, root, 8, 4, 5, 8);
            let root_h = crate::cnode_h(&*space, root);
            let gmem_id = gmem_id_of(&space, root, 8);

            // Install: the leaf lands as ONE interval of its own granule.
            space
                .gmem_map_iomem(root_h, gmem_cptr, 10, gpa, RW)
                .expect("leaf maps");
            let gmem = space.gmem_object(gmem_id).expect("gmem");
            assert_eq!(gmem.mappings.len(), 1);
            let iv = gmem.mappings[0];
            assert_eq!(iv.granule_bits, bits, "the interval records the leaf level");
            assert_eq!(iv.len_pages, pages);
            assert_eq!(iv.gpa_base, gpa);
            assert_eq!(iv.hpa_base, phys);
            // Translate semantics on the tracker record: every gpa the
            // leaf covers maps linearly onto the leaf's hpa run.
            let leaf_len = iv.len_pages as u64 * 4096;
            for off in [0u64, leaf_len / 2, leaf_len - 1] {
                let probe = iv.gpa_base + off;
                assert!(iv.covers_gpa(probe), "leaf covers gpa {probe:#x}");
                assert_eq!(
                    iv.hpa_base + (probe - iv.gpa_base),
                    phys + off,
                    "the leaf's translation is linear across its extent"
                );
            }
            assert!(!iv.covers_gpa(iv.gpa_end()), "half-open: end not covered");
            drop(gmem);
            let rec = vm::GMEM_BACKEND_TRACE.lock().pop().expect("backend commit");
            assert_eq!(rec.granule_bits, bits, "the backend commit carries the leaf level");
            assert_eq!(rec.len_bytes, len);

            // Unmap at any covered gpa removes the WHOLE leaf —
            // leaf-atomic, never a page slice.
            space
                .gmem_unmap(root_h, gmem_cptr, unmap_gpa)
                .expect("the leaf unmaps");
            let gmem = space.gmem_object(gmem_id).expect("gmem");
            assert!(
                gmem.mappings.is_empty(),
                "unmap at an interior gpa removes the whole {bits}-bit leaf"
            );
            drop(gmem);
        }
    }

    /// Mixed-granule neighbors NEVER fuse — the coalesce predicate
    /// requires equal `granule_bits`, so a 2 MiB leaf abutting a 1 GiB
    /// leaf on both axes stays two intervals, and unmapping the small
    /// one leaves the big one byte-identical.
    #[test]
    fn r38_3_mixed_granule_neighbors_never_fuse() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // One window crossing a 1 GiB boundary mints [(21),(30)] — two
        // abutting caps of different granules, hpa-contiguous.
        let (mut space, root, caller_cap) =
            fresh_space_with_radix(tree_with_window(78, 0x3FE0_0000, 0x4020_0000), 8);
        space
            .device_claim(&caller_cap, packed(1, 78), 0, 10, 0, 30)
            .expect("claim");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 8, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        let gmem_id = gmem_id_of(&space, root, 8);
        // gpa-adjacent AND hpa-adjacent, same perms+uc, different granule.
        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x3FE0_0000, RW)
            .expect("2 MiB leaf maps");
        space
            .gmem_map_iomem(root_h, gmem_cptr, 11, 0x4000_0000, RW)
            .expect("1 GiB leaf maps");
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(
            gmem.mappings.len(),
            2,
            "leaves of different granule_bits never fuse"
        );
        assert_eq!(gmem.mappings[0].granule_bits, 21);
        assert_eq!(gmem.mappings[0].gpa_end(), 0x4000_0000);
        assert_eq!(gmem.mappings[1].granule_bits, 30);
        assert_eq!(gmem.mappings[1].gpa_base, 0x4000_0000);
        drop(gmem);
        // Removing the 21-bit leaf leaves the 30-bit one untouched.
        space
            .gmem_unmap(root_h, gmem_cptr, 0x3FE0_0000)
            .expect("small leaf unmaps");
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].granule_bits, 30);
        assert_eq!(gmem.mappings[0].hpa_base, 0x4000_0000);
        assert_eq!(gmem.mappings[0].len_pages, 1 << 18);
    }

    /// Impossible addresses refuse typed — `InvalidGpa` on gpa/hpa
    /// that cannot host the leaf (misaligned to the level, or
    /// `gpa + leaf` / `hpa + leaf` wrapping u64), `InvalidMapping` on
    /// an unmap that names no mapping, `InvalidGpa` on an unaligned
    /// unmap address.
    #[test]
    fn r38_3_impossible_addresses_refuse_typed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with_radix(tree_with_window(79, 0x4000_0000, 0x4000_0000), 8);
        space
            .device_claim(&caller_cap, packed(1, 79), 0, 10, 0, 30)
            .expect("claim — one 30-bit cap");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 8, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        let gmem_id = gmem_id_of(&space, root, 8);

        // The 30-bit cap at gpas not 1 GiB-aligned → InvalidGpa.
        for gpa in [0x4020_0000u64, 0x4000_1000, 0x7F00_0000] {
            assert_eq!(
                space.gmem_map_iomem(root_h, gmem_cptr, 10, gpa, RW),
                Err(VmmError::InvalidGpa),
                "gpa {gpa:#x} is not 1 GiB-aligned"
            );
        }
        // gpa aligned to 1 GiB but `gpa + 1 GiB` wraps u64 → InvalidGpa.
        assert_eq!(
            space.gmem_map_iomem(root_h, gmem_cptr, 10, 0xFFFF_FFFF_C000_0000, RW),
            Err(VmmError::InvalidGpa),
            "a leaf end past the address space refuses typed"
        );
        // An hpa whose leaf end wraps: only reachable at the object
        // level (retype refuses the window upstream — see the
        // disposition note); the map still refuses typed.
        assert_eq!(
            space
                .gmem_object_mut(gmem_id)
                .expect("gmem")
                .map_iomem(0x4000_0000, PhysAddr::new(0xFFFF_FFFF_FFE0_0000), 21, RW),
            Err(VmmError::InvalidGpa),
            "hpa + leaf end wrapping u64 → InvalidGpa"
        );
        assert!(space
            .gmem_object(gmem_id)
            .expect("gmem")
            .mappings
            .is_empty());

        // Unmap-side: unaligned gpa → InvalidGpa; aligned but
        // never-mapped gpa → InvalidMapping("no mapping for gpa").
        assert_eq!(
            space.gmem_unmap(root_h, gmem_cptr, 0x4000_0800),
            Err(VmmError::InvalidGpa),
            "unaligned unmap address refuses typed"
        );
        assert_eq!(
            space.gmem_unmap(root_h, gmem_cptr, 0x1000_0000),
            Err(VmmError::InvalidMapping("no mapping for gpa")),
            "a gpa no leaf covers refuses typed — never a silent no-op"
        );
    }

    /// The walk-level dispatch, source-pinned verbatim: `map_leaf`
    /// routes 12→PT / 21|30→`map_ps_leaf`, the unmap clears PS leaves
    /// at their own level, translate terminates at the PS arm with the
    /// level's mask — NPT and the EPT twin alike — and vm.rs dispatches
    /// map AND unmap on the interval's recorded granule.
    #[test]
    fn r38_3_walk_level_dispatch_source_pins() {
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        for needle in [
            "12 => self.map_4k(gpa, hpa, perms)",
            "21 | 30 => self.map_ps_leaf(gpa, hpa, size_bits, perms)",
            "_ => Err(NptError::BadAlignment)",
            "pdpt_table[pdpt_i] = hpa.as_u64() | bits | NPT_PS",
            "pd_table[pd_i] = hpa.as_u64() | bits | NPT_PS",
            "(pdpte & NPT_ADDR_MASK_1G) + (gpa & ((1u64 << 30) - 1))",
            "(pde & NPT_ADDR_MASK_2M) + (gpa & ((1u64 << 21) - 1))",
            "(pte & NPT_ADDR_MASK) + (gpa & 0xfff)",
        ] {
            assert!(svm.contains(needle), "svm.rs must carry `{needle}`");
        }
        // Leaf-atomic unmap at the leaf's own level: a PS PDPTE clears
        // in place, a PS PDE clears in place, the 4 KiB path refuses
        // on either.
        for needle in [
            "*pdpte & NPT_PS != 0", // unmap_leaf: PDPTE-level leaf clear
            "*pde & NPT_PS != 0",   // unmap_leaf: PD-level leaf clear
            "pdpte & NPT_PRESENT == 0 || pdpte & NPT_PS != 0", // unmap_4k guard
            "pde & NPT_PRESENT == 0 || pde & NPT_PS != 0",     // unmap_4k guard
        ] {
            assert!(svm.contains(needle), "svm.rs must carry `{needle}`");
        }
        let vmx = read_anchor("kernel/src/arch/x86_64/vmx.rs");
        for needle in [
            "pdpt_table[pdpt_i] = hpa.as_u64() | bits | memory_type | EPT_PS",
            "pd_table[pd_i] = hpa.as_u64() | bits | memory_type | EPT_PS",
            "(pdpte & EPT_ADDR_MASK_1G) + (gpa & ((1u64 << 30) - 1))",
            "(pde & EPT_ADDR_MASK_2M) + (gpa & ((1u64 << 21) - 1))",
        ] {
            assert!(vmx.contains(needle), "vmx.rs twin must carry `{needle}`");
        }
        // The dispatch on the recorded granule is shared by map AND
        // unmap — a leaf installed at 21 unmaps via unmap_leaf, never
        // unmap_4k.
        let vm_src = read_anchor("kernel/src/vm.rs");
        for needle in [
            "if granule_bits == 12 {",               // map dispatch: leaf vs page walk
            "iv.granule_bits == Self::GRANULE_4K",   // unmap dispatch on the recorded granule
            "let leaf_base = gpa & !(leaf_len - 1)",
            "let leaf_len = 1u64 << iv.granule_bits",
        ] {
            assert!(vm_src.contains(needle), "vm.rs must carry `{needle}`");
        }
    }

    // ── (iv) DDENV v2 ──────────────────────────────────────────────

    /// The frozen v2 wire — field OFFSETS, not just sizes: `chunk_count`
    /// sits at its contracted offset inside the 24 B `DdenvMmio`, the
    /// block header stamps magic+version, and every array lands where
    /// the ring-3 decode assumes.
    #[test]
    fn r38_3_ddenv_v2_offsets_frozen() {
        use core::mem::offset_of;
        assert_eq!(ddenv::DDENV_VERSION, 2);
        assert_eq!(ddenv::DDENV_MAGIC, u32::from_le_bytes(*b"DDEV"));
        // DdenvMmio — the v2 record: chunk_count at 18, still 24 B.
        assert_eq!(offset_of!(ddenv::DdenvMmio, phys_base), 0);
        assert_eq!(offset_of!(ddenv::DdenvMmio, len), 8);
        assert_eq!(offset_of!(ddenv::DdenvMmio, cap_slot), 16);
        assert_eq!(offset_of!(ddenv::DdenvMmio, chunk_count), 18);
        assert_eq!(core::mem::size_of::<ddenv::DdenvMmio>(), 24);
        // DdenvIrq.
        assert_eq!(offset_of!(ddenv::DdenvIrq, line), 0);
        assert_eq!(offset_of!(ddenv::DdenvIrq, cap_slot), 2);
        assert_eq!(core::mem::size_of::<ddenv::DdenvIrq>(), 8);
        // DdenvDevice.
        assert_eq!(offset_of!(ddenv::DdenvDevice, device_id), 0);
        assert_eq!(offset_of!(ddenv::DdenvDevice, claim_generation), 8);
        assert_eq!(offset_of!(ddenv::DdenvDevice, namespace), 12);
        assert_eq!(offset_of!(ddenv::DdenvDevice, class), 13);
        assert_eq!(offset_of!(ddenv::DdenvDevice, access), 14);
        assert_eq!(offset_of!(ddenv::DdenvDevice, grant_class), 15);
        assert_eq!(offset_of!(ddenv::DdenvDevice, mmio_count), 16);
        assert_eq!(offset_of!(ddenv::DdenvDevice, irq_count), 17);
        assert_eq!(offset_of!(ddenv::DdenvDevice, class_tag), 18);
        assert_eq!(offset_of!(ddenv::DdenvDevice, dma_authority_slot), 20);
        assert_eq!(offset_of!(ddenv::DdenvDevice, handle_slot), 22);
        assert_eq!(offset_of!(ddenv::DdenvDevice, mmio), 24);
        assert_eq!(offset_of!(ddenv::DdenvDevice, irq), 120);
        assert_eq!(core::mem::size_of::<ddenv::DdenvDevice>(), 136);
        // The page.
        assert_eq!(offset_of!(ddenv::Ddenv, magic), 0);
        assert_eq!(offset_of!(ddenv::Ddenv, version), 4);
        assert_eq!(offset_of!(ddenv::Ddenv, device_count), 8);
        assert_eq!(offset_of!(ddenv::Ddenv, devices), 16);
        assert_eq!(core::mem::size_of::<ddenv::Ddenv>(), 1104);
        assert_eq!(core::mem::align_of::<ddenv::Ddenv>(), 8);
        // Constants the readers share.
        assert_eq!(ddenv::DDENV_SLOT_NONE, 0xFFFF);
        assert_eq!(ddenv::DDENV_MAP_VADDR & 0xFFF, 0);
    }

    /// A v1 block fails the v2 handshake typed — the version field is
    /// what refuses, never a misread: a `version = 1` struct carries
    /// the SAME magic (magic alone never authenticates the layout) and
    /// the corroborate gate's predicate rejects it. The consumer-side
    /// check is source-pinned.
    #[test]
    fn r38_3_ddenv_v1_block_fails_version_handshake() {
        let mut v1 = ddenv::Ddenv::new();
        v1.version = 1;
        // The gate predicate the corroboration path runs: a v1 block
        // can never satisfy it.
        assert_ne!(v1.version, ddenv::DDENV_VERSION);
        assert_eq!(
            v1.magic,
            ddenv::DDENV_MAGIC,
            "a v1 block shares the magic — VERSION is the refusing field"
        );
        // And the mounted corroborate writer always stamps v2 — the
        // wire can never carry a v1 claim occupancy.
        let block = ddenv::Ddenv::new();
        assert_eq!(block.version, ddenv::DDENV_VERSION);
        let rt = read_anchor("userland_rt/src/lib.rs");
        assert!(
            rt.contains("ddenv.version == DDENV_VERSION"),
            "the reader-side refusal compares version, verbatim"
        );
    }

    /// `chunk_count` occupancy across the matrix: `cap_slot` advances
    /// by the chunk run — never `len / 4096` — `_reserved` writes
    /// zeroed, the IRQ/DMA/handle resources land after the whole run,
    /// and an over-u16 chunk count saturates rather than aliasing a
    /// small claim.
    #[test]
    fn r38_3_ddenv_corroborate_chunk_semantics_matrix() {
        // A device whose windows decompose {30-leaf, boundary re-pick,
        // page-floor} — one corroborate, every chunk-count cell read
        // off the wire.
        let mut page = InventoryPage::new();
        page.device_count = 1;
        page.devices[0] = InvDevice {
            device_id: 0xA38,
            namespace: 1,
            class: 6,
            class_tag: 0x10,
            mmio_count: 4,
            irq_count: 1,
            non_isa_irq_count: 0,
            has_dma_scope: 1,
            mmio: [
                InvMmio { phys: 0x4000_0000, len: 0x4000_0000 }, // 1 chunk (30)
                InvMmio { phys: 0x4000_0000, len: 0x1000_0000 }, // 128 chunks (21)
                InvMmio { phys: 0x3FE0_0000, len: 0x4020_0000 }, // 2 chunks (21+30)
                InvMmio { phys: 0xC10A_0000, len: 0x2000 },      // 2 chunks (12)
            ],
            irq_lines: [9, 0],
            overflow: 0,
        };
        let resolved = ResolvedClaim::Device { index: 0, window_len: 134 };
        let mut block = ddenv::Ddenv::new();
        block.corroborate(0, &page, resolved, 1, 0xA38, 6, 0, 40, 9);
        let entry = &block.devices[0];
        // Occupancy = chunk count; slots advance by the run.
        assert_eq!(entry.mmio[0].cap_slot, 40);
        assert_eq!(entry.mmio[0].chunk_count, 1, "the 1 GiB window is ONE slot");
        assert_eq!(entry.mmio[1].cap_slot, 41);
        assert_eq!(entry.mmio[1].chunk_count, 128, "256 MiB is 128 chunks, never 65536");
        assert_eq!(entry.mmio[2].cap_slot, 169, "the next window lands after the run");
        assert_eq!(entry.mmio[2].chunk_count, 2);
        assert_eq!(entry.mmio[3].cap_slot, 171);
        assert_eq!(entry.mmio[3].chunk_count, 2, "the page floor still counts chunks");
        for row in &entry.mmio[..4] {
            assert_eq!(row._reserved, [0; 4], "reserved wire bytes write zero");
        }
        // IRQ, DMA authority, handle land after the whole chunk run.
        assert_eq!(entry.irq[0].cap_slot, 173);
        assert_eq!(entry.irq[0].line, 9);
        assert_eq!(entry.dma_authority_slot, 174);
        assert_eq!(entry.handle_slot, 175);
        assert_eq!(block.version, 2);

        // `device_window_len` is the same enumerator's count +
        // irq + dma + handle — and saturates rather than wrapping.
        let mmio = [
            InvMmio { phys: 0x4000_0000, len: 0x4000_0000 },
            InvMmio { phys: 0x4000_0000, len: 0x1000_0000 },
            InvMmio { phys: 0x3FE0_0000, len: 0x4020_0000 },
            InvMmio { phys: 0xC10A_0000, len: 0x2000 },
        ];
        assert_eq!(ddenv::device_window_len(&mmio, 1, true), 133 + 1 + 1 + 1);
        // Saturation: an aggregate past u16::MAX saturates — a wrapped
        // small count would alias a small claim. (The per-window
        // `chunks > u16::MAX` clamp needs a ~64 TiB window through the
        // greedy enumerator — source-pinned, see the dispositions.)
        assert_eq!(
            ddenv::window_chunk_count(0x1000, 0x1_0000_0000),
            1026,
            "the 4 GiB window decomposes greedily — mid-run hits every level"
        );
        let huge = [InvMmio { phys: 0x1000, len: 0x1_0000_0000 }; 64];
        assert_eq!(
            ddenv::device_window_len(&huge, 0, false),
            u16::MAX,
            "the slot count saturates, never wraps"
        );
    }

    /// `granule_bits` is recorded per mapping — the tracker interval
    /// carries the leaf's level for every granule, and it is part of
    /// the coalesce predicate (different levels never fuse — covered
    /// behaviorally in the leaf matrix).
    #[test]
    fn r38_3_granule_bits_recorded_per_mapping() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with_radix(tree_with_window(80, 0x3FE0_0000, 0x4020_0000), 8);
        space
            .device_claim(&caller_cap, packed(1, 80), 0, 10, 0, 30)
            .expect("claim — [(21),(30)]");
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 8, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x3FE0_0000, RW)
            .expect("21 leaf");
        space
            .gmem_map_iomem(root_h, gmem_cptr, 11, 0x4000_0000, RW)
            .expect("30 leaf");
        let gmem = space
            .gmem_object(gmem_id_of(&space, root, 8))
            .expect("gmem");
        assert_eq!(
            gmem.mappings.iter().map(|iv| iv.granule_bits).collect::<Vec<_>>(),
            vec![21u8, 30],
            "each interval names its own leaf level"
        );
    }

    // ── (v) ROM shadow class ───────────────────────────────────────

    fn bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn pci_device(bdf: PciBdf) -> PlatformDevice {
        PlatformDevice::new(
            DeviceId::Pci(bdf),
            DeviceType::Generic(0x10),
            DeviceCapabilities::from_bits(0),
            InterruptSource::LegacyIsaLine { line: 0 },
        )
    }

    fn tree_with_pci(bdf: PciBdf) -> DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(pci_device(bdf))
            .expect("endpoint record registers");
        tree
    }

    /// A record already declaring `windows` — the BarConflict /
    /// WindowBound cells' setup.
    fn tree_with_pci_windows(bdf: PciBdf, windows: &[(u64, u64)]) -> DeviceTree<512> {
        let mut device = pci_device(bdf);
        for &(phys, len) in windows {
            device = device.try_with_mmio_window(phys, len).expect("window declares");
        }
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(device).expect("endpoint record registers");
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

    /// The `(rom_bar, rom_mask) → verdict` truth table — every
    /// reachable ROM-row arm exercised. `ROM_BAR_INDEX` = 6 journals
    /// the row last (after the six type-0 BAR slots); `BarWindow`
    /// rows land the authored `MmioWindow` on the record.
    #[test]
    fn r38_3_rom_probe_verdict_truth_table() {
        use EndpointMmioVerdict::*;
        // (bus-dev-fn discriminator, rom_bar, rom_mask, expected last verdict)
        let cases: [(u8, u8, u32, u32, EndpointMmioVerdict); 8] = [
            // Absent: zero dword AND nonzero-mask-but-zero-base.
            (0, 10, 0, 0, BarAbsent { bar: ROM_BAR_INDEX }),
            (0, 11, 0, 0xFFFE_0000, BarAbsent { bar: ROM_BAR_INDEX }),
            // Unsized: a real base whose mask never landed.
            (0, 12, 0xC200_0000, 0, BarUnsized { bar: ROM_BAR_INDEX }),
            // Window: the canonical cell.
            (
                0,
                13,
                0xC200_0000,
                0xFFFE_0000,
                BarWindow { bar: ROM_BAR_INDEX, phys: 0xC200_0000, pages: 32 },
            ),
            // Unaligned: a base bit-11-aligned but not 4 KiB.
            (
                0,
                14,
                0xC200_0800,
                0xFFFE_0000,
                BarUnaligned { bar: ROM_BAR_INDEX, phys: 0xC200_0800 },
            ),
            // Reserved bits 10:1 never reach the authored window.
            (
                0,
                15,
                0xC200_0000 | 0x7FE,
                0xFFFE_0000,
                BarWindow { bar: ROM_BAR_INDEX, phys: 0xC200_0000, pages: 32 },
            ),
            // The enable bit read back set is still a memory window —
            // never a type flag.
            (
                0,
                16,
                0xC200_0001,
                0xFFFF_0000,
                BarWindow { bar: ROM_BAR_INDEX, phys: 0xC200_0000, pages: 16 },
            ),
            // A sub-page mask rounds UP to one claimable page.
            (
                0,
                17,
                0xC200_0000,
                0xFFFF_F800,
                BarWindow { bar: ROM_BAR_INDEX, phys: 0xC200_0000, pages: 1 },
            ),
        ];
        for (bus, dev, rom_bar, rom_mask, expected) in cases {
            let e = bdf(bus, dev, 0);
            let mut tree = tree_with_pci(e);
            let verdicts = verdicts_of(&mut tree, e, rom_probe(e, rom_bar, rom_mask));
            assert_eq!(
                verdicts.len(),
                7,
                "six BAR slots then the ROM row — always journaled last"
            );
            assert_eq!(
                verdicts.last().copied(),
                Some((e, expected)),
                "rom_bar={rom_bar:#010x} rom_mask={rom_mask:#010x}"
            );
        }
        // The authored window lands on the record — the shadow row
        // 38.2 consumes consumes the same record shape.
        let e = bdf(0, 18, 0);
        let mut tree = tree_with_pci(e);
        verdicts_of(&mut tree, e, rom_probe(e, 0xC200_0000, 0xFFFE_0000));
        let windows: Vec<(u64, u64)> = tree
            .device(&DeviceId::Pci(e))
            .expect("record")
            .resources()
            .mmio_windows()
            .map(|w| (w.phys(), w.len()))
            .collect();
        assert_eq!(windows, vec![(0xC200_0000, 0x2_0000)]);
    }

    /// The remaining reachable verdict arms: `BarConflict` when the
    /// authored window collides with an already-declared record window
    /// (identical re-authoring stays `BarWindow` — the idempotent
    /// read), `WindowBound` at the record's `MAX_MMIO_WINDOWS` cap.
    /// Nothing partial is declared on either refusal.
    #[test]
    fn r38_3_rom_verdicts_conflict_bound_and_idempotent() {
        use EndpointMmioVerdict::*;
        // Conflict: declared window 0xC200_0000..0xC200_2000; the ROM
        // decodes a 4 KiB window at 0xC200_1000 — inside it.
        let e = bdf(0, 20, 0);
        let mut tree = tree_with_pci_windows(e, &[(0xC200_0000, 0x2000)]);
        let verdicts = verdicts_of(&mut tree, e, rom_probe(e, 0xC200_1000, 0xFFFF_F800));
        assert_eq!(
            verdicts.last().copied(),
            Some((e, BarConflict { bar: ROM_BAR_INDEX, phys: 0xC200_1000 })),
            "the refused window's base is journaled verbatim"
        );
        let count = tree
            .device(&DeviceId::Pci(e))
            .expect("record")
            .resources()
            .mmio_windows()
            .count();
        assert_eq!(count, 1, "a conflicted ROM authors nothing partial");

        // Idempotent: re-authoring the IDENTICAL window re-journals
        // BarWindow and occupies no new slot.
        let e = bdf(0, 21, 0);
        let mut tree = tree_with_pci_windows(e, &[(0xC200_0000, 0x2000)]);
        let verdicts = verdicts_of(&mut tree, e, rom_probe(e, 0xC200_0000, 0xFFFF_E000));
        assert_eq!(
            verdicts.last().copied(),
            Some((e, BarWindow { bar: ROM_BAR_INDEX, phys: 0xC200_0000, pages: 2 })),
            "identical re-author re-journals the window verdict"
        );
        let count = tree
            .device(&DeviceId::Pci(e))
            .expect("record")
            .resources()
            .mmio_windows()
            .count();
        assert_eq!(count, 1, "no duplicate window consumed a slot");

        // Bound: the record's four slots are already declared — the
        // ROM row journals WindowBound and authors nothing.
        let e = bdf(0, 22, 0);
        let mut tree = tree_with_pci_windows(
            e,
            &[
                (0xD000_0000, 0x2000),
                (0xD000_2000, 0x2000),
                (0xD000_4000, 0x2000),
                (0xD000_6000, 0x2000),
            ],
        );
        let verdicts = verdicts_of(&mut tree, e, rom_probe(e, 0xC200_0000, 0xFFFE_0000));
        assert_eq!(
            verdicts.last().copied(),
            Some((e, WindowBound { bar: ROM_BAR_INDEX })),
            "a full record journals WindowBound, never overwrites"
        );
    }

    /// The shadow cycle, source-pinned: the arm value holds
    /// decode-enable CLEAR (`0xFFFF_FFFE`), the probe masks
    /// COMMAND.MSE|BME BEFORE arming, the ROM dword restores before the
    /// BAR originals and before COMMAND — and the verdict-layer decode
    /// is memory-only (`rom_bar & !0x7FF`, no `decode_bar` arm), which
    /// is exactly why `BarIo`/`BarReserved`/`BarRangeOverflow` can
    /// never journal at `bar = 6` (their shared-path arms are pinned
    /// below — the named-honest cover for the unreachable runtime
    /// arms).
    #[test]
    fn r38_3_rom_arm_shadow_cycle_source_pins() {
        let main = read_anchor("kernel/src/main.rs");
        assert!(main.contains("ROM_BAR_ARM_VALUE: u32 = 0xFFFF_FFFE"));
        // Order inside the probe leg: mask COMMAND → arm (incl. ROM)
        // → read masks → restore ROM dword → restore BARs → restore
        // COMMAND.
        let leg_start = main
            .find("fn collect_endpoint_bar_probes")
            .expect("the probe leg exists");
        let leg = &main[leg_start..leg_start + 12_000.min(main.len() - leg_start)];
        let i_mask = leg.find("command & !COMMAND_MSE_BME").expect("command masked first");
        // `ROM_BAR_ARM_VALUE` is named in the cycle's doc comment
        // BEFORE the arm write — pin the write itself by its comma.
        let i_arm = leg.find("ROM_BAR_ARM_VALUE,").expect("the rom arm write");
        let i_read = leg.find("rom_mask = mask").expect("the rom mask read-back");
        let i_rom_restore = leg[i_read..]
            .find("rom_bar,")
            .map(|i| i + i_read)
            .expect("the rom dword restores");
        let i_bar_restore = leg[i_rom_restore..]
            .find("bars[index]")
            .map(|i| i + i_rom_restore)
            .expect("the BAR originals restore");
        let i_cmd_restore = leg[i_bar_restore..]
            .find("command,")
            .map(|i| i + i_bar_restore)
            .expect("COMMAND restores last");
        assert!(
            i_mask < i_arm && i_arm < i_read && i_read < i_rom_restore
                && i_rom_restore < i_bar_restore && i_bar_restore < i_cmd_restore,
            "the shadow cycle holds decode-enable masked until every dword restores"
        );

        let wiring = read_anchor("kernel/src/platform/iommu_wiring.rs");
        for needle in [
            "PCI_ROM_BAR_OFFSET: u16 = 0x30",
            "ROM_BAR_INDEX: u8 = 6",
            "u64::from(probe.rom_bar & !0x7FF)",              // memory-only decode
            "(!(rom_mask & !0x7FF)).wrapping_add(1)",         // the size field
            "EndpointMmioVerdict::BarAbsent {",               // authored at bar 6
            "EndpointMmioVerdict::BarUnsized { bar }",        // mask never landed
            "EndpointMmioVerdict::BarUnaligned { bar, phys }",
            "EndpointMmioVerdict::BarConflict { bar, phys }",
            "EndpointMmioVerdict::WindowBound { bar }",
            // The arms unreachable at bar=6 — shared-path text:
            "EndpointMmioVerdict::BarRangeOverflow { bar, phys }",
            "EndpointMmioVerdict::BarIo { bar, port }",
            "EndpointMmioVerdict::BarReserved { bar }",
        ] {
            assert!(wiring.contains(needle), "iommu_wiring.rs must carry `{needle}`");
        }
    }

    // ── (vi) 4 KiB-path non-regression ─────────────────────────────

    /// Decomposition is PER WINDOW — a record declaring a
    /// page-floor window AND a leaf-aligned window mints each window's
    /// own stream in declared order: per-page for the first, one
    /// 21-bit cap for the second, never a cross-window coalescing.
    #[test]
    fn r38_3_page_floor_per_window_independence() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space_with(tree_with_windows(
            90,
            &[(0xC10A_0000, 0x2000), (0x4000_0000, 0x20_0000)],
        ));
        space
            .device_claim(&caller_cap, packed(1, 90), 0, 10, 0, 30)
            .expect("two-window claim");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(12, 0xC10A_0000), (12, 0xC10A_1000), (21, 0x4000_0000)],
            "per-window decomposition — the page floor and the leaf never mix"
        );
    }

    /// The single-page floor cells: a one-page window mints one
    /// 12-bit cap; a two-page window mints the sequential 0x1000-step
    /// stream — the 33.3 shape, unchanged by the chunk machinery.
    #[test]
    fn r38_3_4kib_floor_cells_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(91, 0xFE40_0000, 0x1000));
        space
            .device_claim(&caller_cap, packed(1, 91), 0, 10, 0, 30)
            .expect("one-page claim");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(12, 0xFE40_0000)],
            "a one-page window mints exactly one page cap"
        );
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(92, 0xFE40_0000, 0x2000));
        space
            .device_claim(&caller_cap, packed(1, 92), 0, 10, 0, 30)
            .expect("two-page claim");
        assert_eq!(
            minted_chunks(&space, root, 10),
            vec![(12, 0xFE40_0000), (12, 0xFE40_1000)],
            "the sequential page stream, byte-identical to 33.3"
        );
        // And the 12-bit cap still maps as a 4 KiB leaf, unchanged.
        vm::GMEM_BACKEND_TRACE.lock().clear();
        let gmem_cptr = model_vm_with_gmem(&mut space, root, 6, 4, 5, 8);
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_iomem(root_h, gmem_cptr, 10, 0x40_0000, RW)
            .expect("page maps");
        let gmem = space
            .gmem_object(gmem_id_of(&space, root, 8))
            .expect("gmem");
        assert_eq!(gmem.mappings.len(), 1);
        assert_eq!(gmem.mappings[0].granule_bits, 12);
        assert_eq!(gmem.mappings[0].len_pages, 1);
        drop(gmem);
        let rec = vm::GMEM_BACKEND_TRACE.lock().pop().expect("commit");
        assert_eq!(rec.granule_bits, 12);
        assert_eq!(rec.len_bytes, 4096);
    }

    // ── (vii) disposition pins ─────────────────────────────────────

    /// The unreachable-via-caps arms, source-pinned with their
    /// behavioral cover named: the claim-side window belt (declare-time
    /// `MmioWindow::new` is the reachable gate — pinned in
    /// `r38_3_misaligned_phys_refused_typed_never_clamped`), the
    /// cap-space granule gate and `hpa_end` overflow arm (retype
    /// refuses those objects first — same test; the object-level twin
    /// is exercised in `r38_3_map_iomem_gate_matrix_object_level` /
    /// `r38_3_impossible_addresses_refuse_typed`).
    #[test]
    fn r38_3_unreachable_arms_source_pins() {
        let src = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            // The claim-plan belt: unreachable via a frozen tree
            // (MmioWindow::new refuses first) — structural pin.
            "window.phys() % 4096 != 0 || len % 4096 != 0",
            // The cap-space granule gate: unreachable via caps (retype
            // refuses non-admitted size_bits) — the object-level twin
            // is the behavioral cover.
            "veridian_shared::ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&size_bits)",
            // The hpa_end overflow arm: unreachable via caps (the
            // retype window belt refuses end-overflowing objects) —
            // the object-level checked_add is the behavioral cover.
            "VmmError::InvalidMapping(\"iomem extent overflows address space\")",
            // The retype-side window belt itself — the arm that makes
            // hpa_end unreachable.
            "MmioWindow::new(target_phys, total_size)",
        ] {
            assert!(
                src.contains(needle)
                    || (needle == "window.phys() % 4096 != 0 || len % 4096 != 0"
                        && src.contains("window_mintable(window.phys(), len)")), /* Re-aim (m38-2): the belt routes through ddenv::window_mintable */
                "space.rs must carry `{needle}`"
            );
        }
        // The exclusive-map belt: the whole-extent exclusivity check is
        // what keeps one hpa extent single-guest — pinned verbatim.
        assert!(
            src.contains("VmmError::InvalidMapping(\"iomem extent already guest-mapped\")"),
            "the whole-extent exclusivity arm exists"
        );
        // The plan-consistency arm: the frame-capacity preflight
        // consults the SAME enumerator — the count can never diverge.
        assert!(
            src.contains("veridian_shared::ddenv::iomem_chunk_size_bits("),
            "the claim plan drives the shared enumerator"
        );
    }
}
