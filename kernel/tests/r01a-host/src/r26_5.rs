//! Phase 26.5 — pow2 multi-page IoMem residual (24.8a carry + adversarial
//! F-3), **updated by 33.3 (DQ-33-3)**: the restrict is LIFTED — a
//! multi-page `MmioWindow` now slices at mint into one
//! `size_bits == 12` IoMem cap per page, declared order, contiguous
//! slots. What refuses today is only the claim PAGE BUDGET
//! (`MAX_CLAIM_IOMEM_PAGES`), still `ClaimError::Failed` →
//! `SYS_ERR_DEVICE_FAILED`, still whole-claim atomic.
//!
//! Behavioral pins over the path-included `CapabilitySpace`:
//! - A multi-page declared window mints `len/4096` per-page IoMem caps
//!   — pow2 (`0x2000`, `0x4000`) and non-pow2 page multiples
//!   (`0x3000`) alike — each mappable by `SYS_VSPACE_MAP_FRAME`'s
//!   `size_bits == 12`-only gate (the F-3 dead-cap class is gone).
//! - A declared program exceeding the page budget (the framebuffer
//!   record's 4 MiB pow2-rounded extent is far past it) refuses the
//!   whole claim: DEVICE_FAILED, no ownership record, no installed
//!   caps — never a truncated window set.
//! - The error class stays `ClaimError::Failed` →
//!   `SYS_ERR_DEVICE_FAILED` — the terminally-unsatisfiable
//!   declare-time defect class — never conflated with
//!   `CLAIM_INVALID` (caller-encoding errors).
//! - Unaligned/sub-page shapes still cannot declare (`MmioWindow::new`)
//!   and the plan's belt re-checks them anyway.
//! - Existing valid claims are unaffected: a one-page window still
//!   mints a `size_bits == 12` IoMem cap in §2.2 order, bound to
//!   `(DeviceId, gen)`, sized exactly what the map arm accepts.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, MmioWindow, PlatformDevice,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership::{self, ClaimRecordState};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Mirror of the wiring.rs authored device (id 0): one aligned MMIO
    /// page at `0xFE80_0000`, one ISA singleton, no DMA scope.
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    /// Second declared device (id 1): one aligned MMIO page.
    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;
    /// Third declared device (id 2): two aligned one-page windows.
    const DEV2_MMIO_PHYS_A: u64 = 0xFE82_0000;
    const DEV2_MMIO_PHYS_B: u64 = 0xFE83_0000;
    /// The TCG-visible framebuffer record's shape (id 3): QEMU reports
    /// 1024x768x32 and the declaration carries `size.next_power_of_two()`
    /// — a 4 MiB window. A-38-1 mints chunks not pages: at a leaf-
    /// aligned base this window is 2 mints and claims (that IS the
    /// phase's intent — VRAM-class BARs claim at all); the refusal
    /// survives at a page-aligned base, where the same extent is 1024
    /// page mints — over the 192-mint bound.
    const DEV3_FB_PHYS: u64 = 0xC10A_0000;
    const DEV3_FB_LEN: u64 = 0x40_0000;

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

    /// Inventory: dev0 (one page + ISA line), dev1 (one page, no IRQ),
    /// dev2 (two one-page windows) — every window is the claimable shape.
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                device0(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: DEV0_IRQ },
            )
            .try_with_mmio_window(DEV0_MMIO_PHYS, 0x1000)
            .expect("mmio window")
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: DEV0_IRQ })
            .expect("irq source"),
        )
        .expect("dev0 registers");
        tree.register_device(
            PlatformDevice::new(
                device1(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x1000)
            .expect("mmio window"),
        )
        .expect("dev1 registers");
        tree.register_device(
            PlatformDevice::new(
                device2(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(DEV2_MMIO_PHYS_A, 0x1000)
            .expect("mmio window a")
            .try_with_mmio_window(DEV2_MMIO_PHYS_B, 0x1000)
            .expect("mmio window b"),
        )
        .expect("dev2 registers");
        Box::leak(Box::new(tree))
    }

    /// A tree variant where `device(id)`'s sole window is `len` bytes at
    /// `phys` — the shape under test. Caller chooses an unused
    /// `(namespace, id)` pair.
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

    /// Two windows — the first claimable, the second not — on one record.
    fn tree_with_mixed_windows(id: u64) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, id),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(0xFE90_0000, 0x1000)
            .expect("first window declares")
            .try_with_mmio_window(0xFEA0_0000, 0x2000)
            .expect("second window declares"),
        )
        .expect("device registers");
        Box::leak(Box::new(tree))
    }

    /// Resets the global claim tables and the test inventory when the
    /// test ends — claim-installed bindings and ownership records are
    /// residue no other test may observe.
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

    fn device0() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0)
    }

    fn device1() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1)
    }

    fn device2() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 2)
    }

    /// SystemManager caller root (self cap at slot 0) plus a reset
    /// ownership table and the given inventory installed.
    fn fresh_space_with(tree: &'static DeviceTree<512>) -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(tree);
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

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        fresh_space_with(authored_tree())
    }

    /// Claim `packed(1, id)` into the caller's own root (window at
    /// `base_slot`, anchor at slot 30) and assert the plan-time refusal
    /// left nothing behind: no ownership record, no caps, no bindings.
    fn assert_plan_refused(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        root: u64,
        id: u64,
        base_slot: u64,
    ) {
        assert_eq!(
            space.device_claim(caller_cap, packed(1, id), 0, base_slot, 0, 30),
            Err(ClaimError::Failed),
            "a declared program past the claim mint budget is terminally refused"
        );
        let dev = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, id);
        assert_eq!(
            ownership::claim_state(&dev),
            None,
            "a shape-failed claim records no lifecycle state"
        );
        for slot in base_slot..base_slot + 4 {
            assert!(
                space.test_slot_cap(root, slot as usize).is_none(),
                "refused claim installed nothing at slot {slot}"
            );
        }
        assert!(
            space.test_slot_cap(root, 30).is_none(),
            "no anchor cap was minted"
        );
    }

    // ── Multi-page windows: sliced at mint (33.3 / DQ-33-3) ─────────

    /// Assert a claim mints one `size_bits == 12` IoMem cap per page of
    /// each declared window — consecutive slots, ascending phys — with
    /// the device handle trailing.
    fn assert_minted_pages(
        space: &mut CapabilitySpace,
        root: u64,
        base_slot: u64,
        phys: u64,
        pages: u64,
    ) {
        for p in 0..pages {
            let cap = space
                .test_slot_cap(root, (base_slot + p) as usize)
                .expect("per-page IoMem cap installed");
            assert_eq!(cap.cap_type, CapType::IoMem);
            let frame = space
                .frame_object(cap.object_ref)
                .expect("claim-minted frame object");
            assert_eq!(
                frame.size_bits(),
                crate::syscall::FRAME_OBJECT_SIZE_BITS_4K,
                "page {p} is the map-servable shape"
            );
            assert_eq!(
                frame.phys_base().as_u64(),
                phys + p * 0x1000,
                "page {p} covers its slice of the declared window"
            );
        }
    }

    /// A declared 8 KiB window — the pre-33.3 refused shape — now mints
    /// two per-page IoMem caps, then the device handle.
    #[test]
    fn r26_5_pow2_two_page_window_mints_per_page_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(7, 0xFE90_0000, 0x2000));
        space
            .device_claim(&caller_cap, packed(1, 7), 0, 10, 0, 30)
            .expect("two-page window claims");
        assert_minted_pages(&mut space, root, 10, 0xFE90_0000, 2);
        assert_eq!(
            space.test_slot_cap(root, 12).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the handle trails the two-page window"
        );
        assert_eq!(
            ownership::claim_state(&DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 7)),
            Some(ClaimRecordState::Live)
        );
    }

    /// 16 KiB pow2 → 4 caps. 1 MiB pow2 = 256 pages exceeds the claim
    /// page budget — the bound refuses, whole-claim atomic.
    #[test]
    fn r26_5_pow2_larger_windows_mint_then_budget_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(8, 0xFE90_0000, 0x4000));
        space
            .device_claim(&caller_cap, packed(1, 8), 0, 10, 0, 30)
            .expect("four-page window claims");
        assert_minted_pages(&mut space, root, 10, 0xFE90_0000, 4);

        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(9, 0xFE00_0000, 0x10_0000));
        assert_plan_refused(&mut space, &caller_cap, root, 9, 10);
    }

    /// The framebuffer record's shape — `fb.size.next_power_of_two()`
    /// (4 MiB) at a page-aligned base — decomposes to 1024 page mints
    /// under A-38-1's chunk rule (the admitted set is {12,21,30} only),
    /// past the 192-mint bound: still DEVICE_FAILED, no partial
    /// install, and the refusal is the mint bound, not the 26.5 shape
    /// gate. (At a 2 MiB-aligned base the same 4 MiB extent mints two
    /// chunk caps and claims — the amended contract.)
    #[test]
    fn r26_5_framebuffer_sized_window_refused_at_plan() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(3, DEV3_FB_PHYS, DEV3_FB_LEN));
        assert_plan_refused(&mut space, &caller_cap, root, 3, 10);
    }

    /// A record mixing a one-page window with a two-page window mints
    /// both — 3 consecutive IoMem caps in declared-window order
    /// (§2.2), then the handle.
    #[test]
    fn r26_5_mixed_window_set_mints_all_pages() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space_with(tree_with_mixed_windows(10));
        space
            .device_claim(&caller_cap, packed(1, 10), 0, 10, 0, 30)
            .expect("mixed window set claims");
        assert_minted_pages(&mut space, root, 10, 0xFE90_0000, 1);
        assert_minted_pages(&mut space, root, 11, 0xFEA0_0000, 2);
        assert_eq!(
            space.test_slot_cap(root, 13).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the handle trails both windows' pages"
        );
    }

    // ── Non-pow2 / odd-size leftovers ───────────────────────────────

    /// A non-pow2 page-multiple (three pages) mints three per-page
    /// caps — the pow2 requirement died with the 26.5 restrict.
    #[test]
    fn r26_5_non_pow2_window_mints_per_page_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(11, 0xFE90_0000, 0x3000));
        space
            .device_claim(&caller_cap, packed(1, 11), 0, 10, 0, 30)
            .expect("three-page window claims");
        assert_minted_pages(&mut space, root, 10, 0xFE90_0000, 3);
    }

    /// Shapes the declare gate already stops — unaligned base, sub-page,
    /// non-multiple — never reach the plan; and the plan's belt re-checks
    /// the same invariants (`phys % 4096 != 0 || len != 4096`).
    #[test]
    fn r26_5_unaligned_or_subpage_shapes_stay_undeclarable() {
        assert_eq!(
            MmioWindow::new(0xFE90_0800, 0x1000).unwrap_err(),
            PlatformError::InvalidProperty,
            "unaligned base rejected at declare"
        );
        assert_eq!(
            MmioWindow::new(0xFE90_0000, 0x800).unwrap_err(),
            PlatformError::InvalidProperty,
            "sub-page length rejected at declare"
        );
        assert_eq!(
            MmioWindow::new(0xFE90_0000, 0x1800).unwrap_err(),
            PlatformError::InvalidProperty,
            "non-page-multiple length rejected at declare"
        );
        let plan = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
        assert!(
            (plan.contains("window.phys() % 4096 != 0 || len % 4096 != 0")
                || plan.contains("window_mintable(window.phys(), len)")), /* Re-aim (m38-2): the belt now routes through ddenv::window_mintable */
            "the claim plan belts the page-multiple shape (33.3)"
        );
        assert!(
            plan.contains("veridian_shared::ddenv::iomem_chunk_size_bits("),
            "every minted IoMem cap is one enumerator-picked chunk (38.1)"
        );
    }

    // ── Error class ─────────────────────────────────────────────────

    /// The refusal is `ClaimError::Failed` → `SYS_ERR_DEVICE_FAILED`:
    /// a declared record the claim can never serve (33.3: more pages
    /// than the claim budget) is the 24.8a terminally-unsatisfiable
    /// defect class — a permanent property of the record (recorded
    /// nowhere), distinct from `CLAIM_INVALID` which names malformed
    /// *caller* encodings.
    #[test]
    fn r26_5_refusal_error_class_is_device_failed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // 193-page window at a page-aligned base — 193 mints exceeds
        // MAX_CLAIM_IOMEM_MINTS = 192 → the bound refuses.
        let (mut space, _root, caller_cap) =
            fresh_space_with(tree_with_window(12, 0xFE90_0000, 0xC_1000));
        let err = space
            .device_claim(&caller_cap, packed(1, 12), 0, 10, 0, 30)
            .expect_err("over-budget window refuses");
        assert_eq!(err, ClaimError::Failed);
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_FAILED,
            "the claim ABI surfaces the typed terminal class"
        );
        assert_ne!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID,
            "not conflated with the caller-encoding class"
        );
        // Sanity: a caller-encoding defect still reports CLAIM_INVALID.
        let bad = space
            .device_claim(&caller_cap, packed(9, 12), 0, 10, 0, 30)
            .expect_err("unknown namespace is a caller-encoding defect");
        assert_eq!(bad.as_return_code(), crate::syscall::SYS_ERR_CLAIM_INVALID);
    }

    // ── Unaffected: the claimable shape ─────────────────────────────

    /// Exactly-4 KiB windows claim unchanged: `size_bits == 12` IoMem in
    /// §2.2 order (IoMem, Interrupt, DeviceHandle), each bound to the
    /// claim — and the minted frame's shape is the one the
    /// `SYS_VSPACE_MAP_FRAME` arm accepts.
    #[test]
    fn r26_5_one_page_window_claims_in_contract_shape() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 30)
            .expect("one-page window claims");
        let mmio = space.test_slot_cap(root, 10).expect("IoMem cap installed");
        assert_eq!(mmio.cap_type, CapType::IoMem);
        let frame = space
            .frame_object(mmio.object_ref)
            .expect("claim-minted frame object");
        assert_eq!(
            frame.size_bits(),
            crate::syscall::FRAME_OBJECT_SIZE_BITS_4K,
            "the installed cap is the map-servable shape"
        );
        assert_eq!(
            frame.phys_base().as_u64(),
            DEV0_MMIO_PHYS,
            "the cap covers the declared base exactly"
        );
        // §2.2 order: Interrupt singleton next, then the device handle.
        assert_eq!(
            space.test_slot_cap(root, 11).map(|c| c.cap_type),
            Some(CapType::Interrupt)
        );
        assert_eq!(
            space.test_slot_cap(root, 12).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
        assert_eq!(
            ownership::binding_of(mmio.cdt_node, mmio.cdt_gen),
            Some((device0(), claim_gen)),
            "the IoMem cap is bound to the live claim"
        );
        assert_eq!(
            ownership::claim_state(&device0()),
            Some(ClaimRecordState::Live)
        );
        // The map arm's own gate — the size_bits==12-only predicate the
        // claim now matches exactly (source pin: the arm rejects every
        // other size_bits before any page-table work).
        let dispatch = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
        assert!(
            dispatch.contains("frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K"),
            "MAP_FRAME serves size_bits==12 frames only — the claim's minted shape"
        );
    }

    /// Multi-window records still claim — each window is its own cap —
    /// and the neighbouring claimable device is unaffected by another
    /// record's refusal.
    #[test]
    fn r26_5_multi_page_record_claims_per_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 2), 0, 10, 0, 30)
            .expect("two-page record claims");
        for (slot, phys) in [(10usize, DEV2_MMIO_PHYS_A), (11, DEV2_MMIO_PHYS_B)] {
            let cap = space.test_slot_cap(root, slot).expect("IoMem cap installed");
            assert_eq!(cap.cap_type, CapType::IoMem);
            assert_eq!(
                space.frame_object(cap.object_ref).map(|f| f.size_bits()),
                Some(crate::syscall::FRAME_OBJECT_SIZE_BITS_4K)
            );
            assert_eq!(
                space
                    .frame_object(cap.object_ref)
                    .map(|f| f.phys_base().as_u64()),
                Some(phys),
                "window {slot} covers its declared page"
            );
        }
        // The device handle trails the two windows (no IRQ, no DMA).
        assert_eq!(
            space.test_slot_cap(root, 12).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
        assert_eq!(
            ownership::claim_state(&device2()),
            Some(ClaimRecordState::Live)
        );
        let _ = claim_gen;

        // A sibling record's refusal does not disturb a valid claim.
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 13),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(0xFE90_0000, 0x1000)
            .expect("window declares"),
        )
        .expect("dev13 registers");
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 14),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(0xFEA0_0000, 0x10_0000)
            .expect("window declares"),
        )
        .expect("dev14 registers");
        let (mut space2, root2, caller_cap2) =
            fresh_space_with(Box::leak(Box::new(tree)));
        assert_eq!(
            space2.device_claim(&caller_cap2, packed(1, 14), 0, 10, 0, 30),
            Err(ClaimError::Failed),
            "the over-budget sibling refuses (256 pages > the claim bound)"
        );
        space2
            .device_claim(&caller_cap2, packed(1, 13), 0, 10, 0, 30)
            .expect("the one-page sibling still claims");
        assert_eq!(
            space2.test_slot_cap(root2, 10).map(|c| c.cap_type),
            Some(CapType::IoMem),
            "its window installed"
        );
        assert_eq!(
            ownership::claim_state(&DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 13)),
            Some(ClaimRecordState::Live)
        );
    }

    /// dev1 (one page, no IRQ) claims with the same pre-26.5 window
    /// shape: IoMem then the device handle.
    #[test]
    fn r26_5_irqless_one_page_claim_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        space
            .device_claim(&caller_cap, packed(1, 1), 0, 10, 0, 30)
            .expect("dev1 claims");
        assert_eq!(
            space.test_slot_cap(root, 10).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        assert_eq!(
            space.test_slot_cap(root, 11).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Live)
        );
    }
}
