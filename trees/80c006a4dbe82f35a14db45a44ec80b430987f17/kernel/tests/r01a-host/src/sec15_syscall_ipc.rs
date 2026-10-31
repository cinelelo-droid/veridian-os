//! Lane 15 (`sec-syscall-ipc`) — negative / fuzz-style coverage of the
//! syscall & IPC input-validation surface.
//!
//! Every test below drives a production validation path (mounted by `#[path]`:
//! `syscall::helpers`, `mm::usercopy`, `mm::user_range`, `cap::space`) with
//! bounded malformed input and asserts a typed refusal — never a panic,
//! never a mutation. Positive controls sit next to the negatives so a test
//! cannot pass by "refusing everything".
//!
//! ASM SAFETY: `copy_from_user`/`copy_to_user` contain GS-relative
//! fault-recovery asm that must never execute on host. The tests only ever
//! reach the *validation* prologue of those functions — every call is
//! arranged to fail (or short-circuit) before the asm block.
//!
//! GLOBAL STATE: helpers under test lock the production `CAP_SPACE`, the
//! scheduler `THREADS` table and the vmm model — all tests serialise on
//! `TEST_LOCK` and reset shared state up front.

use super::helpers;
use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
use crate::cap::cdt::CDT;
use crate::cap::space::{CapabilitySpace, CAP_SPACE};
use crate::cap::untyped::UntypedMemory;
use crate::ipc::message::{MessageRegisters, MAX_EXTRA_CAPS};
use crate::mm::address::{PhysAddr, VirtAddr, DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::pmm::PMM;
use crate::mm::user_range::{validate_user_bounds, UserRangeError, USER_CANONICAL_TOP};
use crate::mm::usercopy::{self, UserCopyError};
use crate::mm::vmm::{self, PageTableManager};
use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
use crate::sched::tcb::FaultSnapshot;

use crate::test_sync::SHARED_STATE as TEST_LOCK;

// ─── Fixtures ────────────────────────────────────────────────────────────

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

/// Fresh boxed space: root CNode (radix 6) with self-cap at slot 0.
fn fresh_space() -> (Box<CapabilitySpace>, u64) {
    setup_usable_ram();
    CDT.lock().init(2048);
    PMM.lock().reset();
    const EMPTY: CapabilitySpace = CapabilitySpace::new();
    let mut space = Box::new(EMPTY);
    let root = space.test_create_cnode(6).expect("root CNode");
    space
        .test_insert_cap(
            root,
            0,
            Capability::new(CapType::CNode, CapRights::ALL, root),
        )
        .expect("root self cap");
    (space, root)
}

/// Reset the *global* `CAP_SPACE` and install a minimal root so that the
/// production helpers (which lock the global) resolve against known state.
/// Returns (root cnode id, root capability).
fn fresh_global_space() -> (u64, Capability) {
    setup_usable_ram();
    CDT.lock().init(2048);
    PMM.lock().reset();
    let mut space = CAP_SPACE.lock();
    const EMPTY: CapabilitySpace = CapabilitySpace::new();
    *space = EMPTY;
    let root = space.test_create_cnode(6).expect("root CNode");
    space
        .test_insert_cap(
            root,
            0,
            Capability::new(CapType::CNode, CapRights::ALL, root),
        )
        .expect("root self cap");
    let root_cap = space.test_slot_cap(root, 0).expect("root cap");
    drop(space);
    (root, root_cap)
}

fn install_thread(idx: usize) {
    *THREADS[idx].lock() = Some(ThreadEntry {
        tcb: TestTcb::new(),
    });
}

fn clear_thread(idx: usize) {
    *THREADS[idx].lock() = None;
}

fn set_current_thread(idx: usize) {
    *scheduler::CURRENT_THREAD_IDX.lock() = Some(idx);
}

/// Install an Untyped object + cap in `space` covering `base` for
/// `size_bits`.
fn install_untyped(
    space: &mut CapabilitySpace,
    root: u64,
    slot: usize,
    base: u64,
    size_bits: u8,
    order: u8,
) -> u64 {
    let ut = UntypedMemory::new_owned(PhysAddr::new(base), size_bits, order);
    let handle = space.alloc_untyped(ut).expect("alloc untyped");
    space
        .test_insert_cap(
            root,
            slot,
            Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
        )
        .expect("untyped cap");
    handle.id
}

// ════════════════════════════════════════════════════════════════════════
// A. User-pointer / range validation — `mm::user_range` + `mm::usercopy`.
// ════════════════════════════════════════════════════════════════════════

#[test]
fn user_bounds_reject_kernel_half_and_noncanonical() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // The direct-map base and every kernel-half address must refuse.
    assert_eq!(
        validate_user_bounds(DIRECT_MAP_OFFSET, PAGE_SIZE as usize),
        Err(UserRangeError::NotUserRange)
    );
    assert_eq!(
        validate_user_bounds(u64::MAX - 0x1000, 0x2000),
        Err(UserRangeError::RangeOverflow)
    );
    assert_eq!(
        validate_user_bounds(USER_CANONICAL_TOP, PAGE_SIZE as usize),
        Err(UserRangeError::NotUserRange)
    );
    // ptr + len - 1 straddling the canonical boundary refuses.
    assert_eq!(
        validate_user_bounds(USER_CANONICAL_TOP - 0xFFF, 0x2000),
        Err(UserRangeError::NotUserRange)
    );
}

#[test]
fn user_bounds_positive_control() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(
        validate_user_bounds(0x1000, PAGE_SIZE as usize),
        Ok(())
    );
    // Length 0 is a deliberate no-op for any pointer.
    assert_eq!(validate_user_bounds(u64::MAX, 0), Ok(()));
    // The last canonical user byte still fits.
    assert_eq!(
        validate_user_bounds(USER_CANONICAL_TOP - 0xFFF, 0x1000),
        Ok(())
    );
}

#[test]
fn user_window_rejects_unmapped_and_partially_mapped() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    let root = PhysAddr::new(0x5000);
    vmm::set_active_pml4_for_test(root);

    // Nothing mapped at all → Unmapped.
    assert_eq!(
        usercopy::validate_user_window(0x40_0000, 0x1000),
        Err(UserCopyError::Unmapped)
    );

    // First page mapped, second not → the walk must fail on page 2.
    let mut vmm = PageTableManager::new_for_process(root);
    vmm.map_page(VirtAddr::new(0x40_0000), PhysAddr::new(0xA0_0000));
    assert_eq!(
        usercopy::validate_user_window(0x40_0000, 0x2000),
        Err(UserCopyError::Unmapped)
    );

    // Fully mapped two-page window → Ok (positive control).
    vmm.map_page(VirtAddr::new(0x40_1000), PhysAddr::new(0xA0_1000));
    assert_eq!(usercopy::validate_user_window(0x40_0000, 0x2000), Ok(()));

    // A window that begins inside a mapped page but extends past the
    // last mapped page refuses.
    assert_eq!(
        usercopy::validate_user_window(0x40_0800, 0x2800),
        Err(UserCopyError::Unmapped)
    );
}

#[test]
fn user_window_rejects_kernel_and_wrapping_ranges() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    vmm::set_active_pml4_for_test(PhysAddr::new(0x5000));

    // Kernel-half pointer fails the bounds check before any walk.
    assert_eq!(
        usercopy::validate_user_window(DIRECT_MAP_OFFSET, 0x1000),
        Err(UserCopyError::NotUserRange)
    );
    // Wrap-around range.
    assert_eq!(
        usercopy::validate_user_window(u64::MAX - 0xFF, 0x200),
        Err(UserCopyError::RangeOverflow)
    );
    // Zero length is accepted for any pointer (no-op contract).
    assert_eq!(usercopy::validate_user_window(u64::MAX, 0), Ok(()));
}

#[test]
fn optional_output_zero_means_no_output() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    vmm::set_active_pml4_for_test(PhysAddr::new(0x5000));
    assert_eq!(usercopy::validate_optional_user_output(0, 0x1000), Ok(()));
    // A non-zero pointer is held to the full window contract.
    assert_eq!(
        usercopy::validate_optional_user_output(0x40_0000, 0x1000),
        Err(UserCopyError::Unmapped)
    );
    assert_eq!(
        usercopy::validate_optional_user_output(DIRECT_MAP_OFFSET, 0x1000),
        Err(UserCopyError::NotUserRange)
    );
}

#[test]
fn copy_to_user_in_vspace_rejects_before_touching_memory() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    let vroot = PhysAddr::new(0x6000);

    // Kernel-half destination → range error, no write.
    assert_eq!(
        usercopy::copy_to_user_in_vspace(vroot, DIRECT_MAP_OFFSET, &[0xAA; 8]),
        Err(UserCopyError::NotUserRange)
    );
    // Unmapped user page → Unmapped, still no write.
    assert_eq!(
        usercopy::copy_to_user_in_vspace(vroot, 0x50_0000, &[0xAA; 8]),
        Err(UserCopyError::Unmapped)
    );
    // Zero-length source is a no-op even against an unmapped address.
    assert_eq!(
        usercopy::copy_to_user_in_vspace(vroot, 0x50_0000, &[]),
        Ok(())
    );
}

// ════════════════════════════════════════════════════════════════════════
// B. Pure argument decoders in `syscall::helpers` (production, by path).
// ════════════════════════════════════════════════════════════════════════

#[test]
fn parse_cap_type_rejects_out_of_range_and_high_bits() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for raw in 0u64..=16 {
        assert!(helpers::parse_cap_type(raw).is_some(), "type {raw}");
    }
    assert_eq!(helpers::parse_cap_type(17), None);
    assert_eq!(helpers::parse_cap_type(255), None);
    assert_eq!(helpers::parse_cap_type(u64::MAX), None);
    // Lane 15: `raw as u8` used to truncate — 0x107 must NOT decode as
    // Frame (0x07).
    assert_eq!(helpers::parse_cap_type(0x107), None);
    assert_eq!(helpers::parse_cap_type(0x1_0000_0007), None);
}

#[test]
fn validate_user_page_vaddr_matrix() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(helpers::validate_user_page_vaddr(0).is_err(), "null");
    assert!(
        helpers::validate_user_page_vaddr(0x1234).is_err(),
        "unaligned"
    );
    assert!(
        helpers::validate_user_page_vaddr(USER_CANONICAL_TOP + 1).is_err(),
        "above canonical top"
    );
    assert!(
        helpers::validate_user_page_vaddr(DIRECT_MAP_OFFSET).is_err(),
        "direct map"
    );
    assert_eq!(
        helpers::validate_user_page_vaddr(0x4000).unwrap().as_u64(),
        0x4000
    );
}

#[test]
fn decode_frame_page_flags_rights_matrix() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let frame = Capability::new(CapType::Frame, CapRights::READ, 5);
    // Unknown flag bits refuse.
    assert!(helpers::decode_frame_page_flags(&frame, 0x8).is_err());
    // W+X refuses (W^X) even with all rights present.
    let all = Capability::new(CapType::Frame, CapRights::ALL, 5);
    assert!(helpers::decode_frame_page_flags(
        &all,
        crate::syscall::FRAME_MAP_WRITE | crate::syscall::FRAME_MAP_EXEC
    )
    .is_err());
    // WRITE flag without WRITE right refuses; EXEC without EXECUTE right.
    assert!(
        helpers::decode_frame_page_flags(&frame, crate::syscall::FRAME_MAP_WRITE).is_err()
    );
    assert!(
        helpers::decode_frame_page_flags(&frame, crate::syscall::FRAME_MAP_EXEC).is_err()
    );
    // Missing READ refuses everything.
    let no_read = Capability::new(CapType::Frame, CapRights::WRITE, 5);
    assert!(helpers::decode_frame_page_flags(&no_read, 0).is_err());
    // Positive: R|W|X cap, write flags → PRESENT|USER|WRITABLE|NX.
    let flags =
        helpers::decode_frame_page_flags(&all, crate::syscall::FRAME_MAP_WRITE).unwrap();
    assert!(flags.contains(vmm::PageFlags::WRITABLE));
    assert!(flags.contains(vmm::PageFlags::NO_EXECUTE));
    // Positive: exec flags → executable (NO_EXECUTE cleared).
    let flags =
        helpers::decode_frame_page_flags(&all, crate::syscall::FRAME_MAP_EXEC).unwrap();
    assert!(!flags.contains(vmm::PageFlags::NO_EXECUTE));
    assert!(!flags.contains(vmm::PageFlags::WRITABLE));
}

#[test]
fn decode_priority_bounds() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(helpers::decode_priority(0), Ok(0));
    assert_eq!(helpers::decode_priority(255), Ok(255));
    assert!(helpers::decode_priority(256).is_err());
    assert!(helpers::decode_priority(u64::MAX).is_err());
}

#[test]
fn validate_user_entrypoints_matrix() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Entry point: nonzero + canonical user.
    assert!(helpers::validate_user_thread_entry(0).is_err());
    assert!(helpers::validate_user_thread_entry(DIRECT_MAP_OFFSET).is_err());
    assert!(helpers::validate_user_thread_entry(USER_CANONICAL_TOP + 1).is_err());
    assert_eq!(helpers::validate_user_thread_entry(0x401000), Ok(0x401000));

    // Stack top: 0 is the auto-provision sentinel, else 16-byte aligned.
    assert_eq!(helpers::validate_user_stack_top(0), Ok(0));
    assert!(helpers::validate_user_stack_top(0x7FFF_FFFF_FF08).is_err());
    assert!(helpers::validate_user_stack_top(DIRECT_MAP_OFFSET).is_err());
    assert_eq!(
        helpers::validate_user_stack_top(0x7FFF_FFFF_0000),
        Ok(0x7FFF_FFFF_0000)
    );

    // RFLAGS: bits outside the user-visible mask refuse; reserved bit-1 is
    // tolerated; IF is force-set on the accepted value. The mask permits
    // TF/OF/RF/AC/ID — they are user-manipulable anyway.
    assert!(
        helpers::validate_user_rflags(1 << 3).is_err(),
        "reserved bit3 must refuse"
    );
    assert!(
        helpers::validate_user_rflags(1 << 12).is_err(),
        "IOPL must refuse"
    );
    assert!(
        helpers::validate_user_rflags(1 << 14).is_err(),
        "NT must refuse"
    );
    assert!(
        helpers::validate_user_rflags(1 << 17).is_err(),
        "VM86 must refuse"
    );
    assert!(helpers::validate_user_rflags(1 << 11).is_ok(), "OF allowed");
    let ok = helpers::validate_user_rflags(0x2).unwrap();
    assert_eq!(ok & (1 << 9), 1 << 9, "IF forced on");
    assert_eq!(ok & 0x2, 0x2, "reserved bit1 set");
}

#[test]
fn parse_vspace_root_requires_aligned_nonzero() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(helpers::parse_vspace_root(0).is_err());
    assert!(helpers::parse_vspace_root(0x1001).is_err());
    assert_eq!(
        helpers::parse_vspace_root(0x2000).unwrap().as_u64(),
        0x2000
    );
}

// ════════════════════════════════════════════════════════════════════════
// C. IPC capability transfer validation — helpers + cap::space.
// ════════════════════════════════════════════════════════════════════════

#[test]
fn resolve_send_caps_rejects_oversize_and_null_before_any_copy() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_root, root_cap) = fresh_global_space();

    // num_caps > MAX_EXTRA_CAPS refuses before the user copy is armed.
    assert!(helpers::resolve_send_caps(&root_cap, MAX_EXTRA_CAPS + 1, 0x1000)
        .unwrap_err()
        .contains("too many"));
    // Non-zero count + null cptrs pointer refuses before the copy.
    assert!(helpers::resolve_send_caps(&root_cap, 1, 0).is_err());
    // Zero caps is a no-op.
    let caps = helpers::resolve_send_caps(&root_cap, 0, 0).unwrap();
    assert!(caps.iter().all(|c| c.is_none()));
}

#[test]
fn ipc_send_cap_resolution_rejects_bad_cptrs_and_rights() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    let root_cap = space.test_slot_cap(root, 0).expect("root cap");

    // Endpoint at slot 3 with GRANT (transferable), slot 4 without GRANT.
    space
        .test_insert_cap(root, 3, Capability::new(CapType::Endpoint, CapRights::ALL, 7))
        .expect("endpoint with grant");
    space
        .test_insert_cap(
            root,
            4,
            Capability::new(CapType::Endpoint, CapRights::READ | CapRights::WRITE, 8),
        )
        .expect("endpoint without grant");

    // Out-of-range slot cptr.
    assert!(space
        .resolve_ipc_send_caps(&root_cap, &[0xFFFF])
        .unwrap_err()
        .contains("invalid cap CPtr"));
    // Empty slot (not a live cap).
    assert!(space.resolve_ipc_send_caps(&root_cap, &[30]).is_err());
    // Cap without GRANT right.
    assert!(space
        .resolve_ipc_send_caps(&root_cap, &[4])
        .unwrap_err()
        .contains("GRANT"));
    // Positive control: the GRANT-bearing cap resolves.
    let caps = space.resolve_ipc_send_caps(&root_cap, &[3]).unwrap();
    assert!(caps[0].is_some());
    assert_eq!(caps[0].as_ref().unwrap().object_ref, 7);
}

#[test]
fn deposit_ipc_caps_rejects_bad_counts_and_rights() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    let receiver = space.test_create_cnode(6).expect("receiver cnode");
    // The receiver handle used by the production path is the CNode's own
    // object handle — derive it from a self-cap inserted into the receiver.
    space
        .test_insert_cap(
            receiver,
            0,
            Capability::new(CapType::CNode, CapRights::ALL, receiver),
        )
        .expect("receiver self cap");
    let receiver_root = space
        .test_slot_cap(receiver, 0)
        .expect("receiver root cap")
        .object_handle();

    // count > caps.len() refuses outright.
    assert!(space
        .deposit_ipc_caps_transactional(receiver_root, &[None, None, None], 4)
        .is_err());
    // count = 0 is a no-op.
    assert_eq!(
        space
            .deposit_ipc_caps_transactional(receiver_root, &[None, None, None], 0)
            .unwrap(),
        ([0; 3], 0)
    );
    // A null cap inside the transfer window refuses.
    let endpoint = Capability::new(CapType::Endpoint, CapRights::ALL, 7);
    assert!(space
        .deposit_ipc_caps_transactional(receiver_root, &[Some(endpoint.clone()), None, None], 2)
        .is_err());
    // GRANT-less cap refuses.
    let no_grant =
        Capability::new(CapType::Endpoint, CapRights::READ | CapRights::WRITE, 7);
    assert!(space
        .deposit_ipc_caps_transactional(receiver_root, &[Some(no_grant), None, None], 1)
        .is_err());
    // A dead receiver root refuses (generation-exact handle check).
    let dead = ObjectHandle {
        id: 0xBEEF,
        generation: 0,
    };
    assert!(space
        .deposit_ipc_caps_transactional(dead, &[Some(endpoint.clone()), None, None], 1)
        .is_err());
}

#[test]
fn deposit_ipc_caps_frame_requires_revoke_across_roots() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    let receiver = space.test_create_cnode(6).expect("receiver cnode");
    space
        .test_insert_cap(
            receiver,
            0,
            Capability::new(CapType::CNode, CapRights::ALL, receiver),
        )
        .expect("receiver self cap");
    let receiver_root = space
        .test_slot_cap(receiver, 0)
        .unwrap()
        .object_handle();

    // A frame whose owner_cspace_root (OWNER_ROOT_NONE, per
    // test_create_frame) differs from the receiver's root — a cross-root
    // transfer.
    let frame_id = space.test_create_frame(root, 5).expect("frame");
    let _ = frame_id;
    let frame_cap = space.test_slot_cap(root, 5).unwrap();

    // Frame cap *without* REVOKE transferring across roots refuses.
    // ALL minus REVOKE = R | W | X | G.
    let mut no_revoke = Capability::for_object(
        CapType::Frame,
        CapRights::RWG | CapRights::EXECUTE,
        frame_cap.object_handle(),
    );
    no_revoke.badge = 0;
    assert!(space
        .deposit_ipc_caps_transactional(receiver_root, &[Some(no_revoke), None, None], 1)
        .unwrap_err()
        .contains("REVOKE"));

    // With REVOKE the transfer is permitted (positive control).
    let mut with_revoke = Capability::for_object(
        CapType::Frame,
        CapRights::ALL,
        frame_cap.object_handle(),
    );
    with_revoke.badge = 0;
    let (slots, n) = space
        .deposit_ipc_caps_transactional(receiver_root, &[Some(with_revoke), None, None], 1)
        .expect("revoke-bearing frame deposits");
    assert_eq!(n, 1);
    assert!(slots[0] > 0);
}

// ════════════════════════════════════════════════════════════════════════
// D. Retype / mint / copy / move — destination-slot and rights bounds.
// ════════════════════════════════════════════════════════════════════════

#[test]
fn retype_rejects_out_of_range_and_occupied_slots() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    let ut = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);

    // Destination slot beyond the CNode radix (root has radix 6 → 64 slots).
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 64, CapType::Frame, 12, 1)
        .is_err());
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, u64::MAX, CapType::Frame, 12, 1)
        .is_err());
    // Occupied destination slot refuses (slot 0 holds the self cap).
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 0, CapType::Frame, 12, 1)
        .is_err());
    // count = 0 refuses (per-type count rules).
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 10, CapType::Frame, 12, 0)
        .is_err());
    // Wrong size_bits for the type refuses.
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 10, CapType::Frame, 13, 1)
        .is_err());
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 10, CapType::CNode, 3, 1)
        .is_err());
    // Untypeable object types refuse (Vm / DmaDomain / Untyped / Null).
    for ty in [CapType::Vm, CapType::DmaDomain, CapType::Untyped, CapType::Null] {
        assert!(
            space
                .retype_into_slot(root, ut, CapRights::ALL, 10, ty, 12, 1)
                .is_err(),
            "{ty} must be unretypeable"
        );
    }
    // A non-Untyped source refuses.
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 10, CapType::Frame, 12, 1)
        .is_ok());
    assert!(space
        .retype_into_slot(root, 0xDEAD, CapRights::ALL, 11, CapType::Frame, 12, 1)
        .is_err());
}

#[test]
fn retype_iomem_rejects_usable_ram_and_frames_reject_mmio() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    // Untyped over the Usable bootinfo region (0xA0_0000..0xC0_0000).
    let ut = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
    // IoMem over usable RAM refuses.
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 10, CapType::IoMem, 12, 1)
        .is_err());
    // Frame over it is accepted (positive control).
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 10, CapType::Frame, 12, 1)
        .is_ok());
    // Untyped outside every usable region → IoMem ok, Frame refuses.
    let io_ut = install_untyped(&mut space, root, 2, 0xFED0_0000, 20, 5);
    assert!(space
        .retype_into_slot(root, io_ut, CapRights::ALL, 11, CapType::IoMem, 12, 1)
        .is_ok());
    assert!(space
        .retype_into_slot(root, io_ut, CapRights::ALL, 12, CapType::Frame, 12, 1)
        .is_err());
}

#[test]
fn retype_exhausts_untyped_watermark_deterministically() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    // 16 KiB untyped → exactly four 4 KiB frames.
    let ut = install_untyped(&mut space, root, 1, 0xA0_0000, 14, 2);
    for i in 0..4 {
        assert!(
            space
                .retype_into_slot(root, ut, CapRights::ALL, 10 + i, CapType::Frame, 12, 1)
                .is_ok(),
            "frame {i} retype"
        );
    }
    // Fifth frame overflows the watermark — error, not panic.
    assert!(space
        .retype_into_slot(root, ut, CapRights::ALL, 20, CapType::Frame, 12, 1)
        .is_err());
}

#[test]
fn mint_and_copy_bound_destination_slots() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, root_cap) = fresh_global_space();
    {
        let mut space = CAP_SPACE.lock();
        let dest = space.test_create_cnode(6).expect("dest cnode");
        space
            .test_insert_cap(
                root,
                1,
                Capability::new(CapType::CNode, CapRights::ALL, dest),
            )
            .expect("dest cnode cap");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::Endpoint, CapRights::ALL, 9),
            )
            .expect("source endpoint");
    }
    use crate::cap::space::{
        copy_cap_to_cnode_slot, mint_cap_to_cnode_slot, move_cap_between_slots,
    };

    // Destination slot past the destination CNode radix (64 slots)
    // refuses on all verbs — no mutation, no panic.
    assert!(mint_cap_to_cnode_slot(&root_cap, 2, 1, 64, CapRights::ALL, 0).is_err());
    assert!(copy_cap_to_cnode_slot(&root_cap, 2, 1, usize::MAX).is_err());
    assert!(copy_cap_to_cnode_slot(&root_cap, 2, 1, 64).is_err());
    assert!(move_cap_between_slots(&root_cap, 2, 1, 64).is_err());
    // Positive control, then occupied destination slot refuses.
    assert!(
        copy_cap_to_cnode_slot(&root_cap, 2, 1, 0).is_ok(),
        "control"
    );
    assert!(
        copy_cap_to_cnode_slot(&root_cap, 2, 1, 0).is_err(),
        "occupied"
    );
    // Nonexistent source cptr refuses.
    assert!(copy_cap_to_cnode_slot(&root_cap, 0xDEAD, 1, 5).is_err());
}

#[test]
fn mint_interrupt_subrange_bounds() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    // Bootstrap-style Interrupt authority: range 0..=255 encoded
    // start | (end << 16) in object_ref.
    let irq_cap = Capability::new(CapType::Interrupt, CapRights::ALL, 0xFF0000);
    space
        .test_insert_cap(root, 3, irq_cap)
        .expect("interrupt authority");

    // Minting INTO the root itself: dest_cnode_cptr 0 resolves the root's
    // self-capability, so `dest_slot` indexes the root CNode.
    // Inverted sub-range refuses.
    assert!(
        space
            .mint_cap_to_cnode_slot(root, 3, 0, 20, CapRights::ALL, 0x0064_00C8)
            .is_err(),
        "start > end must refuse"
    );
    // Sub-range outside the parent refuses.
    assert!(
        space
            .mint_cap_to_cnode_slot(root, 3, 0, 21, CapRights::ALL, 0x0100_0100)
            .is_err(),
        "child > parent range must refuse"
    );
    // A legal single-IRQ mint succeeds and carries the range encoding.
    assert!(
        space
            .mint_cap_to_cnode_slot(root, 3, 0, 22, CapRights::ALL, 0x00C8_00C8)
            .is_ok(),
        "irq 200 mint must succeed"
    );
    let minted = space.test_slot_cap(root, 22).expect("minted irq cap");
    assert_eq!(minted.object_ref, 0x00C8_00C8);
}

#[test]
fn lookup_bounds_empty_slots_and_dead_roots() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    space
        .test_insert_cap(root, 7, Capability::new(CapType::Endpoint, CapRights::ALL, 3))
        .expect("endpoint");

    // Positive control: slot 7 resolves to the endpoint cap.
    assert_eq!(space.lookup_slot_cap(root, 7).unwrap().object_ref, 3);
    // Empty slot inside the radix → None.
    assert!(space.lookup_slot_cap(root, 63).is_none());
    // cptr bits above the radix descend through the CNode cap in slot 0 —
    // the second level lands on empty slot 1 → None, no panic, no alias.
    assert!(space.lookup_slot_cap(root, 64).is_none());
    assert!(space.lookup_slot_cap(root, u64::MAX).is_none());
    // A root id that is not a CNode → None.
    assert!(space.lookup_slot_cap(0xDEAD, 0).is_none());
    // A deep, fully-populated cptr that bottoms out on empty space → None.
    assert!(space.lookup_slot_cap(root, 0xDEAD_BEEF).is_none());
}

#[test]
fn usable_ram_rejects_wrapping_ranges() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    setup_usable_ram();
    use crate::cap::space::is_address_in_usable_ram;
    // Inside the Usable region → true.
    assert!(is_address_in_usable_ram(0xA0_0000, 0x1000));
    // Outside → false.
    assert!(!is_address_in_usable_ram(0xFED0_0000, 0x1000));
    // phys+size wrapping u64 must not alias back into the region —
    // checked arithmetic keeps it "not usable".
    assert!(!is_address_in_usable_ram(u64::MAX - 0x800, 0x2000));
    assert!(!is_address_in_usable_ram(u64::MAX, u64::MAX));
}

// ════════════════════════════════════════════════════════════════════════
// E. Thread / CSpace-root helpers against the scheduler facade.
// ════════════════════════════════════════════════════════════════════════

#[test]
fn bound_tcb_idx_refuses_dead_unbound_and_gone() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, _root_cap) = fresh_global_space();

    // A cap naming no live TCB object → "invalid TCB object".
    let dead = Capability::new(CapType::Tcb, CapRights::ALL, 0xDEAD);
    assert_eq!(
        helpers::bound_tcb_thread_idx(&dead).unwrap_err(),
        "invalid TCB object"
    );

    // A real, unbound TCB → "not bound".
    let ut = {
        let mut space = CAP_SPACE.lock();
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
        let handle = space.alloc_untyped(ut).expect("untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    };
    let tcb_cap = CAP_SPACE
        .lock()
        .retype_into_slot(root, ut, CapRights::ALL, 2, CapType::Tcb, 11, 1)
        .expect("tcb retype");
    assert_eq!(
        helpers::bound_tcb_thread_idx(&tcb_cap).unwrap_err(),
        "TCB object is not bound to any thread"
    );

    // Bound to a thread index that does not exist → "no longer exists".
    // The shared THREADS table may hold entries from earlier tests — clear
    // the index first so "no such thread" is a property of this fixture.
    clear_thread(7);
    crate::cap::space::with_tcb_object_mut(&tcb_cap, |o| o.bind_thread(7))
        .expect("tcb object is live");
    assert_eq!(
        helpers::bound_tcb_thread_idx(&tcb_cap).unwrap_err(),
        "TCB object bound thread no longer exists"
    );

    // Bound to a live thread → Ok (positive control).
    install_thread(7);
    assert_eq!(helpers::bound_tcb_thread_idx(&tcb_cap), Ok(7));
    clear_thread(7);
}

#[test]
fn thread_cspace_root_handle_liveness() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (root, root_cap) = fresh_global_space();

    // No thread → Err. The shared THREADS table may hold leftovers from
    // earlier tests, so clear the slot first.
    clear_thread(6);
    assert!(helpers::thread_cspace_root_handle(6).is_err());
    // Thread without a CSpace root → Err.
    install_thread(6);
    assert!(helpers::thread_cspace_root_handle(6).is_err());
    // Thread with the live root → Ok(handle) generation-exact.
    scheduler::with_tcb_mut(6, |tcb| tcb.cspace_root = Some(root_cap.clone()))
        .expect("thread 6 installed");
    let h = helpers::thread_cspace_root_handle(6).expect("root handle");
    assert_eq!(h.id, root);
    clear_thread(6);
}

#[test]
fn tcb_target_isolation_requires_same_root_or_revoke() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let caller = ObjectHandle {
        id: 1,
        generation: 7,
    };
    let other = ObjectHandle {
        id: 2,
        generation: 7,
    };
    let no_revoke = Capability::new(CapType::Tcb, CapRights::READ | CapRights::WRITE, 5);
    let with_revoke = Capability::new(CapType::Tcb, CapRights::ALL, 5);

    // Same root → always allowed.
    assert!(helpers::ensure_tcb_target_isolation(caller, caller, &no_revoke).is_ok());
    // Different root + REVOKE → allowed.
    assert!(helpers::ensure_tcb_target_isolation(caller, other, &with_revoke).is_ok());
    // Different root, no REVOKE → refused.
    assert!(helpers::ensure_tcb_target_isolation(caller, other, &no_revoke).is_err());
}

#[test]
fn register_created_vspace_reports_full() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    // Fill the 128-slot registry. L13-T3: one owner may hold at most
    // MAX_VSPACES_PER_OWNER (16) records, so spread the fill across 8
    // owners — 128 under a single owner now refuses at the quota.
    for i in 0..128u64 {
        // L13-6: the owner stamp is a generation-exact handle — the quota
        // compares full (id, generation) pairs, so synthetic handles
        // spread across distinct ids model distinct owners.
        let owner = ObjectHandle {
            id: 1 + (i / vmm::MAX_VSPACES_PER_OWNER as u64),
            generation: 1,
        };
        assert!(
            helpers::register_created_vspace(PhysAddr::new(0x1000 + i * 0x1000), owner),
            "slot {i} (owner {}) must register",
            owner.id
        );
    }
    // The 129th distinct root refuses — the caller is now required to roll
    // back the creation (Lane 15 fix). A fresh owner proves it is the
    // full registry refusing, not the per-owner quota.
    assert!(!helpers::register_created_vspace(
        PhysAddr::new(0xF0_0000),
        ObjectHandle {
            id: 200,
            generation: 1
        }
    ));
    // Re-registering an existing root is idempotent-Ok.
    assert!(helpers::register_created_vspace(
        PhysAddr::new(0x1000),
        ObjectHandle {
            id: 1,
            generation: 1
        }
    ));
    vmm::reset_vspaces();
}

#[test]
fn vspace_caller_check_uses_current_vspace_or_owned_record() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_root, _cap) = fresh_global_space();
    vmm::reset_vspaces();
    install_thread(4);
    set_current_thread(4);
    let mine = PhysAddr::new(0x80_0000);
    scheduler::with_tcb_mut(4, |tcb| tcb.vspace_root = mine).expect("thread 4");

    // L13-6: the caller root is the live cap's generation-exact handle.
    let caller = _cap.object_handle();
    // Caller asks about its own VSpace → allowed.
    assert_eq!(helpers::caller_can_use_vspace(mine, caller), Ok(true));
    // A registered VSpace owned by this cspace root → allowed.
    let owned = PhysAddr::new(0x90_0000);
    assert!(helpers::register_created_vspace(owned, caller));
    assert_eq!(helpers::caller_can_use_vspace(owned, caller), Ok(true));
    // A registered VSpace owned by a *different* root → refused.
    let foreign = ObjectHandle {
        id: caller.id + 999,
        generation: caller.generation,
    };
    assert_eq!(helpers::caller_can_use_vspace(owned, foreign), Ok(false));
    // An unregistered VSpace → refused.
    assert_eq!(
        helpers::caller_can_use_vspace(PhysAddr::new(0xA0_0000), caller),
        Ok(false)
    );
    *scheduler::CURRENT_THREAD_IDX.lock() = None;
    clear_thread(4);
    vmm::reset_vspaces();
}

// ════════════════════════════════════════════════════════════════════════
// F. Syscall-side output writers — validation must precede any copy.
// ════════════════════════════════════════════════════════════════════════

#[test]
fn write_recv_output_validates_destination_first() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    vmm::set_active_pml4_for_test(PhysAddr::new(0x5000));
    let msg = MessageRegisters::one_word(1, 0xABCD);
    let slots = [0u64; 3];

    // Null destination = "no output requested" → Ok, nothing written.
    assert_eq!(
        helpers::write_recv_output(0, 42, &msg, &slots, 0),
        Ok(())
    );
    // Unmapped / kernel-half / wrapping destinations all refuse before
    // any bytes are produced.
    assert_eq!(
        helpers::write_recv_output(0x40_0000, 42, &msg, &slots, 0),
        Err(UserCopyError::Unmapped)
    );
    assert_eq!(
        helpers::write_recv_output(DIRECT_MAP_OFFSET, 42, &msg, &slots, 0),
        Err(UserCopyError::NotUserRange)
    );
    assert_eq!(
        helpers::write_recv_output(u64::MAX - 8, 42, &msg, &slots, 0),
        Err(UserCopyError::RangeOverflow)
    );
}

#[test]
fn fault_snapshot_output_rejects_null_and_kernel_ptrs() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    vmm::set_active_pml4_for_test(PhysAddr::new(0x5000));
    let snap = FaultSnapshot {
        vector: 14,
        fault_addr: 0x4000,
        error_code: 6,
        rax: 0,
        rip: 0x401000,
        rsp: 0x7FFF_0000,
        rflags: 0x202,
    };
    // Null out-ptr is an error here (a fault snapshot is mandatory output).
    assert_eq!(
        helpers::write_fault_snapshot_output(0, snap),
        Err(UserCopyError::NotUserRange)
    );
    assert_eq!(
        helpers::write_fault_snapshot_output(DIRECT_MAP_OFFSET, snap),
        Err(UserCopyError::NotUserRange)
    );
    assert_eq!(
        helpers::write_fault_snapshot_output(u64::MAX - 8, snap),
        Err(UserCopyError::RangeOverflow)
    );
}

// ════════════════════════════════════════════════════════════════════════
// G. Source gates — pin the syscall-side guards added in this lane.
//    (Dispatch itself is not host-mountable; these assert the validation
//    is present and ordered correctly in the production source.)
// ════════════════════════════════════════════════════════════════════════

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// Extract a `match` arm body: from `arm =>` to the closing `}` of the arm.
fn arm_body<'a>(src: &'a str, arm: &str) -> &'a str {
    let at = src.find(arm).unwrap_or_else(|| panic!("arm {arm}"));
    let rest = &src[at..];
    // Match arms in dispatch() close with "\n        }" (8-space indent).
    let end = rest
        .find("\n        }")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("arm {arm} end"));
    &src[at..end]
}

fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
    let rest = &src[at..];
    let end = rest
        .find("\n}")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("fn {name} end"));
    &src[at..end]
}

#[test]
fn gate_interrupt_syscalls_bound_irq_before_ioapic() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");

    // SYS_INTERRUPT_BIND must reject an irq outside the IOAPIC's table
    // before touching hardware or the bound-registry.
    let bind = arm_body(&src, "SYS_INTERRUPT_BIND =>");
    let guard = bind
        .find("irq_in_range(irq)")
        .expect("INTERRUPT_BIND must bound irq");
    let configure = bind
        .find("configure_irq(irq")
        .expect("INTERRUPT_BIND configures ioapic");
    assert!(
        guard < configure,
        "the irq_in_range rejection must precede configure_irq"
    );

    let ack = arm_body(&src, "SYS_IRQ_ACK =>");
    let guard = ack.find("irq_in_range(irq)").expect("IRQ_ACK bounds irq");
    let unmask = ack.find("unmask(irq)").expect("IRQ_ACK unmasks");
    assert!(guard < unmask, "the bound must precede unmask");
}

#[test]
fn gate_ioapic_fns_guard_register_arithmetic() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("arch/x86_64/ioapic.rs");
    // Every entry point that computes `2 * irq` must first apply the bound —
    // the register index arithmetic is u8 and overflows at irq >= 128.
    for f in ["fn configure_irq", "fn mask", "fn unmask"] {
        let body = fn_body(&src, f);
        let guard = body
            .find("irq_in_range(irq)")
            .unwrap_or_else(|| panic!("{f} must gate on irq_in_range"));
        let arith = body
            .find("2 * irq")
            .unwrap_or_else(|| panic!("{f} rte arithmetic"));
        assert!(guard < arith, "{f}: guard must precede register arithmetic");
    }
}

#[test]
fn gate_map_anon_bounds_size_within_user_range() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_VSPACE_MAP_ANON =>");
    // The per-page loop adds `i * PAGE_SIZE` in u64 — the request's end
    // must be checked *before* the loop.
    let check = arm
        .find("checked_add(size)")
        .expect("MAP_ANON must check vaddr+size");
    let walk = arm
        .find("for i in 0..num_pages")
        .expect("MAP_ANON page walk");
    assert!(check < walk, "the end bound must precede the page loop");
    assert!(
        arm.contains("USER_CANONICAL_TOP + 1"),
        "MAP_ANON must bound the end inside the canonical user half"
    );
}

#[test]
fn gate_retype_decodes_size_bits_strictly() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_RETYPE =>");
    assert!(
        arm.contains("u8::try_from(frame.r10)"),
        "SYS_RETYPE must reject size_bits that do not fit u8 (no `as u8` truncation)"
    );
    assert!(
        !arm.contains("frame.r10 as u8"),
        "no silent size_bits truncation"
    );
}

#[test]
fn gate_dma_window_bounds_user_range() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let body = fn_body(&src, "fn validate_dma_window");
    assert!(
        body.contains("checked_add(len)") && body.contains("USER_CANONICAL_TOP"),
        "validate_dma_window must bound vaddr+len inside the canonical user half"
    );
}

#[test]
fn gate_frame_unmap_protect_have_no_fixed_scratch_buffer() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    // The `selected[sel_count]` scratch array was sized by coincidence with
    // MAX_MAPPINGS — the snapshot-based walk must be used instead.
    let unmap = arm_body(&src, "SYS_FRAME_UNMAP =>");
    assert!(
        !unmap.contains("selected[sel_count]"),
        "FRAME_UNMAP must not index a fixed scratch array"
    );
    assert!(unmap.contains("let snapshot = *frame_obj.mappings()"));
    let protect = arm_body(&src, "SYS_FRAME_PROTECT =>");
    assert!(!protect.contains("selected[sel_count]"));
    assert!(protect.contains("let snapshot = *frame_obj.mappings()"));
}

#[test]
fn gate_usable_ram_uses_checked_add() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("cap/space.rs");
    let body = fn_body(&src, "pub fn is_address_in_usable_ram");
    assert!(
        body.contains("checked_add"),
        "region containment must use checked arithmetic"
    );
    assert!(
        !body.contains("phys_addr + size <="),
        "no unchecked phys_addr + size comparison"
    );
}

#[test]
fn gate_vspace_create_rolls_back_on_full_registry() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_VSPACE_CREATE =>");
    let reg = arm
        .find("register_created_vspace(pml4_phys")
        .expect("registers the new vspace");
    let rollback = arm
        .find("destroy_vspace(pml4_phys)")
        .expect("rolls back on registry-full");
    assert!(
        reg < rollback,
        "the rollback must be reachable after registration failure"
    );
}

// ════════════════════════════════════════════════════════════════════════
// H. Round-2: in-vspace copyout permission gate (translate_user)
//
// `copy_to_user_in_vspace` writes through the DIRECT MAP — the target
// PTE's U/S and R/W bits are NOT enforced by hardware on that path, so the
// software walk must reject a non-USER or non-WRITABLE leaf. These tests
// drive the production function through the model page tables; only error
// arms execute (a passing write would dereference a direct-map alias that
// does not exist on host).
// ════════════════════════════════════════════════════════════════════════

/// A pointer deep inside the canonical user half, page-aligned windows.
const ZC_VA: u64 = 0x0000_4000_0000;
const ZC_VSPACE: u64 = 0x0ABC_0000;

#[test]
fn zc_copyout_refuses_readonly_user_page() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    let mut mgr = PageTableManager::new_for_process(PhysAddr::new(ZC_VSPACE));
    // USER + PRESENT but NOT WRITABLE — a shared read-only frame mapping.
    mgr.map_page_with_flags(
        VirtAddr::new(ZC_VA),
        PhysAddr::new(0x30_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::USER.0,
    );
    let err = usercopy::copy_to_user_in_vspace(PhysAddr::new(ZC_VSPACE), ZC_VA, &[0xAA; 16])
        .expect_err("direct-map copy must refuse a read-only user page");
    assert_eq!(err, UserCopyError::Unmapped);
}

#[test]
fn zc_copyout_refuses_supervisor_only_page() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    let mut mgr = PageTableManager::new_for_process(PhysAddr::new(ZC_VSPACE));
    // Present + writable at the leaf but NO USER bit — supervisor page in
    // the user half must never receive a user-requested copyout.
    mgr.map_page_with_flags(
        VirtAddr::new(ZC_VA),
        PhysAddr::new(0x30_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::WRITABLE.0,
    );
    let err = usercopy::copy_to_user_in_vspace(PhysAddr::new(ZC_VSPACE), ZC_VA, &[0xAA; 16])
        .expect_err("direct-map copy must refuse a supervisor-only page");
    assert_eq!(err, UserCopyError::Unmapped);
}

#[test]
fn zc_copyout_refuses_range_whose_first_page_is_ro() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    let mut mgr = PageTableManager::new_for_process(PhysAddr::new(ZC_VSPACE));
    // First page RO, second page RW — the per-page walk must refuse at the
    // FIRST page before any direct-map write executes. (A passing first
    // page would write through a direct-map alias that does not exist on
    // host, so the crossing-into-RO case is pinned by the source gate
    // below instead of executed here.)
    mgr.map_page_with_flags(
        VirtAddr::new(ZC_VA),
        PhysAddr::new(0x30_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::USER.0,
    );
    mgr.map_page_with_flags(
        VirtAddr::new(ZC_VA + PAGE_SIZE),
        PhysAddr::new(0x31_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::USER.0 | vmm::PageFlags::WRITABLE.0,
    );
    let err = usercopy::copy_to_user_in_vspace(
        PhysAddr::new(ZC_VSPACE),
        ZC_VA,
        &[0xAA; (PAGE_SIZE as usize) + 16],
    )
    .expect_err("range starting on a read-only page must fail");
    assert_eq!(err, UserCopyError::Unmapped);
}

#[test]
fn zc_copyout_bounds_before_permission_walk() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    // Canonical bound: ptr above the user top refuses before any walk.
    let err = usercopy::copy_to_user_in_vspace(
        PhysAddr::new(ZC_VSPACE),
        USER_CANONICAL_TOP + 1,
        &[0xAA; 8],
    )
    .expect_err("non-canonical out ptr must fail");
    assert_eq!(err, UserCopyError::NotUserRange);
    // Crossing the 47-bit boundary: start valid, end canonical-high.
    let err = usercopy::copy_to_user_in_vspace(
        PhysAddr::new(ZC_VSPACE),
        USER_CANONICAL_TOP - 3,
        &[0xAA; 8],
    )
    .expect_err("range crossing the canonical boundary must fail");
    assert_eq!(err, UserCopyError::NotUserRange);
    // ptr + len wrapping u64 refuses as overflow, not wrap.
    let err = usercopy::copy_to_user_in_vspace(PhysAddr::new(ZC_VSPACE), u64::MAX - 4, &[0xAA; 16])
        .expect_err("wrapping range must fail");
    assert_eq!(err, UserCopyError::RangeOverflow);
}

#[test]
fn zc_copyout_refuses_unmapped_writable_request() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    // No translation at all — refusal, never a fabricated write.
    let err = usercopy::copy_to_user_in_vspace(PhysAddr::new(ZC_VSPACE), ZC_VA, &[0xAA; 16])
        .expect_err("unmapped out ptr must fail");
    assert_eq!(err, UserCopyError::Unmapped);
}

// ════════════════════════════════════════════════════════════════════════
// I. Source gates — round-2 dispatch-side invariants.
// ════════════════════════════════════════════════════════════════════════

#[test]
fn gate_frame_unmap_protect_drop_dead_vspace_records() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    // Both walks must gate each snapshot record on VSpace liveness
    // (C2-N1) and translate-before-unmap (C2-N2): a record whose VSpace
    // died between map and apply must be dropped, never walked.
    for arm_name in ["SYS_FRAME_UNMAP =>", "SYS_FRAME_PROTECT =>"] {
        let arm = arm_body(&src, arm_name);
        let live = arm
            .find("vspace_is_registered(mapping.vspace_root)")
            .unwrap_or_else(|| panic!("{arm_name} must check VSpace liveness per record"));
        let unmap_call = arm
            .find("vmm.unmap_page(mapped_virt)")
            .unwrap_or_else(|| panic!("{arm_name} unmaps"));
        assert!(
            live < unmap_call,
            "{arm_name}: liveness gate must precede the unmap"
        );
        let translate = arm
            .find("vmm.translate(mapped_virt)")
            .unwrap_or_else(|| panic!("{arm_name} must translate before unmap"));
        assert!(
            translate < unmap_call,
            "{arm_name}: the translate check must precede unmap_page"
        );
        assert!(
            arm.contains("frame_obj.remove_mapping_exact(mapping)"),
            "{arm_name}: stale records are dropped, not walked"
        );
    }
}

#[test]
fn gate_reply_recv_validates_out_ptr_before_commit() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_REPLY_RECV =>");
    // The chained-receive copyout writes frame.r14 after the reply
    // commits — the out-pointer must be validated up front (SYS_RECV
    // parity) or a bad pointer delivers a success shape over an unwritten
    // buffer.
    let validate = arm
        .find("validate_optional_user_output")
        .expect("SYS_REPLY_RECV must validate the out pointer");
    let endpoint_touch = arm
        .find("with_endpoint_mut(&endpoint_cap")
        .expect("REPLY_RECV touches the endpoint");
    assert!(
        validate < endpoint_touch,
        "out-ptr validation must precede any endpoint state change"
    );
}

#[test]
fn gate_next_timer_clamps_delay_to_oneshot_hw_max() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    let body = fn_body(&src, "pub fn schedule_next_timer");
    // `set_oneshot` clamps its count at 32 bits; the recorded delay must
    // match the programmed one or `local_ticks` overshoots real time.
    let clamp = body
        .find("oneshot_max_micros()")
        .expect("schedule_next_timer must clamp delay to the HW max");
    let record = body
        .find("q.last_programmed_delay = delay")
        .expect("records the programmed delay");
    assert!(clamp < record, "the clamp must precede recording");
    let program = body
        .find("TimerImpl::set_oneshot(delay)")
        .expect("programs the timer");
    assert!(record < program, "record the clamped value, then program");
}

#[test]
fn gate_smp_exposes_oneshot_max_micros() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("arch/x86_64/smp.rs");
    let body = fn_body(&src, "pub fn lapic_oneshot_max_micros");
    assert!(
        body.contains("LAPIC_TICKS_10MS"),
        "the bound must derive from the calibrated tick rate"
    );
    assert!(
        body.contains("0xFFFF_FFFF"),
        "the 32-bit initial-count register is the ceiling"
    );
    // And the arch trait + x86 impl expose it to the scheduler.
    let arch = kernel_src("arch/mod.rs");
    assert!(
        arch.contains("fn oneshot_max_micros() -> u64"),
        "Timer trait must carry the bound"
    );
    let x86 = kernel_src("arch/x86_64/mod.rs");
    assert!(
        x86.contains("lapic_oneshot_max_micros()"),
        "X86Timer must delegate to the LAPIC bound"
    );
}

#[test]
fn gate_cnode_mint_rejects_unknown_rights_bits() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_CNODE_MINT =>");
    assert!(
        arm.contains("CapRights::ALL.bits()"),
        "MINT must reject rights bits outside the known mask"
    );
    assert!(
        !arm.contains("CapRights::from_bits(frame.r10 as u32)")
            || arm.contains("!(CapRights::ALL.bits() as u64)"),
        "the `as u32` cast must be guarded by the known-bits check"
    );
}

#[test]
fn gate_in_vspace_copyout_requires_writable_leaf_per_page() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("mm/usercopy.rs");
    let body = fn_body(&src, "pub fn copy_to_user_in_vspace");
    // The direct-map write bypasses the target PTE's permission bits —
    // every page of the range must resolve through the user+writable
    // walk before the copy touches it.
    let walk = body
        .find("translate_user(VirtAddr::new(vaddr), true)")
        .expect("copy_to_user_in_vspace must gate on translate_user(.., true)");
    let write = body
        .find("copy_nonoverlapping")
        .expect("copy_to_user_in_vspace writes via the direct map");
    assert!(
        walk < write,
        "the permission-checked translate must precede the write"
    );
    // Plain `translate` (PRESENT-only) must not remain on the write path.
    let segment = &body[walk..write];
    assert!(
        !segment.contains(".translate(VirtAddr::new(vaddr))"),
        "the write path must not fall back to the PRESENT-only translate"
    );
    // And production vmm.rs must carry the folded-levels walk.
    let vmm_src = kernel_src("mm/vmm.rs");
    let body = fn_body(&vmm_src, "pub fn translate_user");
    assert!(
        body.contains("PageFlags::USER") && body.contains("PageFlags::WRITABLE"),
        "translate_user must fold USER|WRITABLE across walked levels"
    );
    assert!(
        body.contains("pte_huge"),
        "translate_user must honour huge leaves"
    );
}

#[test]
fn gate_vm_intercept_args_decode_strictly() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    // Either strict-decode form satisfies the contract: `N::try_from(..)`
    // or the merged `narrow_arg::<N>(..)` — both reject out-of-range
    // values instead of `as`-truncating. The union merge kept whichever
    // spelling each arm already carried; the pin must accept both.
    let strict = |arm: &str, ty: &str, reg: &str| {
        arm.contains(&format!("{ty}::try_from({reg})"))
            || arm.contains(&format!("narrow_arg::<{ty}>({reg})"))
    };
    let inject = arm_body(&src, "SYS_VM_INJECT_INTERRUPT =>");
    assert!(
        strict(&inject, "u8", "frame.rsi"),
        "vector must reject values that do not fit u8"
    );
    assert!(
        !inject.contains("frame.rsi as u8"),
        "no silent vector truncation"
    );
    let msr = arm_body(&src, "SYS_VM_SET_MSR_INTERCEPT =>");
    assert!(
        strict(&msr, "u32", "frame.rsi") && strict(&msr, "u8", "frame.rdx"),
        "MSR index/flags must decode strictly"
    );
    let io = arm_body(&src, "SYS_VM_SET_IO_INTERCEPT =>");
    assert!(
        strict(&io, "u16", "frame.rsi") && strict(&io, "u8", "frame.rdx"),
        "port/flags must decode strictly"
    );
}

// ════════════════════════════════════════════════════════════════════════
// Lane-15 continuation — frame/IPC bounds residuals closed this pass:
//   * FrameObject::add_mapping silent drop on a full MAX_MAPPINGS table
//     (untracked PTE → stale translation surviving frame reclamation);
//   * GuestMemory GPA bound — the 4-level EPT/NPT walks decode bits
//     12..48 only, so gpa >= 2^48 aliases a lower GPA's leaf while the
//     tracker keys the raw value;
//   * SYS_REPLY_RECV copyout failures now return the typed
//     SYS_ERR_IPC_COPYOUT instead of a success shape;
//   * a dispatch-entry `current_idx.unwrap()` panic path removed.
// ════════════════════════════════════════════════════════════════════════

/// SEC-15: `add_mapping` must report failure once the fixed-size
/// `MAX_MAPPINGS` table is full — a record the table cannot hold would
/// leave a live PTE invisible to `SYS_FRAME_UNMAP`,
/// `unmap_frame_translations` and `drop_dead_vspace_records`.
#[test]
fn frame_mapping_table_full_refuses_fifth_record() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
    let frame_cap = space
        .retype_into_slot(root, ut_id, CapRights::ALL, 2, CapType::Frame, 12, 1)
        .expect("retype frame");
    let frame_id = frame_cap.object_ref;
    // L13-6: the mapper stamp resolves generation-exact inside the hold.
    let root_handle = space
        .test_handle_for(CapType::CNode, root)
        .expect("live root handle");
    let frame = space.frame_object_mut(frame_id).expect("frame object");

    assert!(!frame.mappings_table_full());
    let vspace = PhysAddr::new(0x500_000);
    for i in 0..4u64 {
        assert!(
            frame.add_mapping(vspace, 0x40_0000 + i * PAGE_SIZE, 0x1, root_handle),
            "record {i} must fit"
        );
    }
    assert!(frame.mappings_table_full());
    assert!(
        !frame.add_mapping(vspace, 0x50_0000, 0x1, root_handle),
        "the fifth record must refuse — a silent drop is the stale-PTE class"
    );
}

/// Both map verbs must gate on table capacity BEFORE creating a PTE and
/// must consume the `add_mapping` verdict — an ignored return is the bug.
#[test]
fn gate_frame_map_arms_reject_full_mappings_table() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    for arm_name in ["SYS_FRAME_MAP =>", "SYS_VSPACE_MAP_FRAME =>"] {
        let arm = arm_body(&src, arm_name);
        let gate = arm
            .find("mappings_table_full()")
            .unwrap_or_else(|| panic!("{arm_name} must gate on a full mappings table"));
        let map = arm
            .find("map_page(")
            .unwrap_or_else(|| panic!("{arm_name} maps a page"));
        assert!(
            gate < map,
            "{arm_name}: the capacity gate must precede the PTE write"
        );
        assert!(
            arm.contains("!frame_obj.add_mapping"),
            "{arm_name}: the add_mapping verdict must be consumed, not ignored"
        );
        assert!(
            arm.contains("unmap_page("),
            "{arm_name}: a rejected record must roll the PTE back"
        );
    }
    let space_src = kernel_src("cap/space.rs");
    // `fn_body` would over-capture: `add_mapping` lives inside
    // `impl FrameObject`, whose members close at 4-space indent.
    // Its own closing brace is the first newline-then-4-spaces
    // brace, not a top-level brace.
    let at = space_src
        .find("pub(crate) fn add_mapping")
        .expect("add_mapping fn");
    let nl4 = String::from("\n    ");
    let end = space_src[at..]
        .find(&format!("{nl4}}}"))
        .map(|i| at + i)
        .expect("add_mapping end");
    let body = &space_src[at..end];
    assert!(
        body.contains("-> bool") && body.trim_end().ends_with("false"),
        "add_mapping must report whether the record was written"
    );
}

/// SEC-15: `GuestMemory::{map,unmap}_4k` must reject `gpa >= 2^48`. The
/// backends extract page-table indices only from bits 12..48, so a
/// higher gpa would alias a low GPA's leaf in hardware while the tracked
/// mappings key the raw value — record/translation divergence.
#[test]
fn gmem_map_rejects_out_of_range_gpa() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut gmem = crate::vm::GuestMemoryObject {
        vm_id: 0,
        mappings: heapless::Vec::new(),
        flush_cpu_mask: core::sync::atomic::AtomicU64::new(0),
        retired_asids: heapless::Vec::new(),
        flush_committed: core::sync::atomic::AtomicBool::new(false),
        backend_state: crate::vm::GmemBackendState::ModelOnly,
    };
    // 2^48 aliases GPA 0 in the 4-level walk — refuse, don't alias.
    assert!(gmem
        .map_4k(crate::vm::GUEST_GPA_LIMIT, PhysAddr::new(0xA0_0000), 1, 0x1)
        .is_err());
    assert!(gmem
        .map_4k(
            crate::vm::GUEST_GPA_LIMIT + 0x1000,
            PhysAddr::new(0xA0_0000),
            1,
            0x1
        )
        .is_err());
    assert!(gmem.unmap_4k(crate::vm::GUEST_GPA_LIMIT).is_err());
    // Controls: misaligned refuses; in-range accepts; the last valid
    // page is the boundary.
    assert!(gmem
        .map_4k(0x123, PhysAddr::new(0xA0_0000), 1, 0x1)
        .is_err());
    assert!(gmem
        .map_4k(0x40_0000, PhysAddr::new(0xA0_0000), 1, 0x1)
        .is_ok());
    assert!(gmem
        .map_4k(
            crate::vm::GUEST_GPA_LIMIT - 0x1000,
            PhysAddr::new(0xB0_0000),
            2,
            0x1
        )
        .is_ok());
    assert!(gmem.unmap_4k(crate::vm::GUEST_GPA_LIMIT - 0x1000).is_ok());
}

/// Source pin: both gmem verbs must carry the 48-bit bound.
#[test]
fn gate_gmem_map_bounds_gpa_48bit() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let vm = kernel_src("vm.rs");
    for f in ["pub fn map_4k", "pub fn unmap_4k"] {
        let body = fn_body(&vm, f);
        assert!(
            body.contains("GUEST_GPA_LIMIT"),
            "{f} must reject gpa >= 2^48 — the walks decode bits 12..48 only"
        );
    }
}

/// SEC-15: every SYS_REPLY_RECV copyout failure must return the typed
/// `SYS_ERR_IPC_COPYOUT` — a logged failure that still delivers the
/// success registers + word0 is the ambiguous-success class the C3
/// contract forbids (SYS_RECV and the SYS_CALL cross-frame site already
/// enforce it). And the deposit path must never `unwrap()` the
/// dispatch-entry Option — a panic is not a typed error.
#[test]
fn gate_reply_recv_copyout_returns_typed_error() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_REPLY_RECV =>");
    assert!(
        arm.contains("SYS_ERR_IPC_COPYOUT"),
        "copyout failures must produce the typed error, not just a log line"
    );
    assert!(
        arm.contains("copyout_failed"),
        "the failure must gate the success-register writes"
    );
    assert!(
        !arm.contains("current_idx.unwrap()"),
        "no panic path on the deposit call"
    );
}

/// SEC-15 (zc-ptr residual, this pass): the active-VSpace output window
/// must require USER+WRITABLE leaves — `validate_optional_user_output`
/// feeds every IPC out-buffer write, so a read-only or supervisor-only
/// page must refuse before any copy.
#[test]
fn validate_optional_output_requires_writable_user_page() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    vmm::reset_vspaces();
    let root = PhysAddr::new(0x5000);
    vmm::set_active_pml4_for_test(root);

    let mut vmm = PageTableManager::new_for_process(root);
    // Read-only USER page → refuse (a shared-RO frame must never receive
    // a kernel-driven copyout).
    vmm.map_page_with_flags(
        VirtAddr::new(0x60_0000),
        PhysAddr::new(0xA0_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::USER.0,
    );
    assert_eq!(
        usercopy::validate_optional_user_output(0x60_0000, 16),
        Err(UserCopyError::Unmapped)
    );
    // Supervisor-only leaf → refuse.
    vmm.map_page_with_flags(
        VirtAddr::new(0x70_0000),
        PhysAddr::new(0xA1_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::WRITABLE.0,
    );
    assert_eq!(
        usercopy::validate_optional_user_output(0x70_0000, 16),
        Err(UserCopyError::Unmapped)
    );
    // RW user page → accept. Null out-ptr → accept (no output requested).
    vmm.map_page_with_flags(
        VirtAddr::new(0x80_0000),
        PhysAddr::new(0xA2_0000),
        vmm::PageFlags::PRESENT.0 | vmm::PageFlags::USER.0 | vmm::PageFlags::WRITABLE.0,
    );
    assert_eq!(usercopy::validate_optional_user_output(0x80_0000, 16), Ok(()));
    assert_eq!(usercopy::validate_optional_user_output(0, 16), Ok(()));
}

/// Source pin: the optional-output validator must route through the
/// write-permission variant - the read variant would pass a read-only
/// output page.
#[test]
fn gate_optional_output_uses_write_window() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("mm/usercopy.rs");
    let body = fn_body(&src, "pub fn validate_optional_user_output");
    assert!(
        body.contains("validate_user_window_write"),
        "the output validator must require the writable window"
    );
    let copy = fn_body(&src, "pub fn copy_to_user");
    assert!(
        copy.contains("validate_user_window_write"),
        "copy_to_user must require the writable window"
    );
}

/// SEC-15 (IRQ residual, this pass): the Interrupt cap's packed range
/// start must be *narrowed*, not `as u8`-truncated - a start above 0xFF
/// would silently wrap onto an IRQ line the cap does not authorize
/// (e.g. 0x100 → IRQ 0). Lossless under the mint-containment invariant,
/// but the check is what makes the invariant load-bearing rather than
/// assumed.
#[test]
fn gate_irq_syscalls_narrow_range_start() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    for arm in ["SYS_INTERRUPT_BIND =>", "SYS_IRQ_ACK =>"] {
        let body = arm_body(&src, arm);
        assert!(
            body.contains("u8::try_from(interrupt_cap.object_ref & 0xFFFF)"),
            "{arm} must narrow the packed IRQ range start, not truncate it"
        );
        assert!(
            !body.contains("(interrupt_cap.object_ref & 0xFFFF) as u8"),
            "{arm} must not silently wrap the IRQ start"
        );
    }
}

/// SEC-15 (move residual, this pass): `move_cap_between_slots` resolves
/// its source with a raw `cnode.get` — it never passed through
/// `lookup_slot_cap`, so the liveness gate (live registry instance +
/// valid CDT edge) must be applied inline. A stale cap must refuse the
/// move, mutate nothing, and a live control must still succeed.
#[test]
fn move_refuses_stale_source_cap() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut space, root) = fresh_space();
    let notif_id = space.test_create_notification(root, 5).expect("notif");
    space.test_create_notification(root, 6).expect("live control");

    space.test_free_notification(notif_id);
    assert!(
        space.test_move_cap(root, 5, 0, 9).is_err(),
        "a cap whose object died must not be movable"
    );
    assert!(
        space.test_slot_cap(root, 5).is_some(),
        "refusal must not consume the stale source slot"
    );
    assert!(
        space.test_slot_cap(root, 9).is_none(),
        "refusal must not deposit the stale cap"
    );

    // Positive control: a live cap still moves, same destination slot.
    space
        .test_move_cap(root, 6, 0, 9)
        .expect("live source still moves");
    assert!(space.test_slot_cap(root, 6).is_none());
    assert!(space.test_slot_cap(root, 9).is_some());
}

/// Source pin: the MOVE fast path must carry the same liveness+edge gate
/// `lookup_slot_cap` applies to the COPY/MINT sources. Bounded to the
/// method's own span so a gate elsewhere in the file cannot satisfy it.
#[test]
fn gate_move_checks_source_liveness() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("cap/space.rs");
    let at = src
        .find("fn move_cap_between_slots")
        .expect("fn move_cap_between_slots");
    let rest = &src[at + "fn move_cap_between_slots".len()..];
    let end = rest
        .find("
    fn ")
        .map(|i| at + "fn move_cap_between_slots".len() + i)
        .unwrap_or(src.len());
    let body = &src[at..end];
    assert!(
        body.contains("cap_names_live_object") && body.contains("cap_edge_valid"),
        "MOVE must apply the same liveness+edge gate as the COPY/MINT source resolve"
    );
}

// ════════════════════════════════════════════════════════════════════════
// I. Round-3: TCB/Policy/VSpace closeout pins (SYS_TCB_* surface audit)
//
// Every TCB-targeted verb resolves through a WRITE TCB cap's bound
// thread index plus the same-root-or-REVOKE isolation rule; the pins
// below record that shape AND the two state-machine bounds this pass
// closed — a foreign-core `Running` suspend target can no longer drive
// a local `execute_switch`, and every syscall-reachable scheduler verb
// bounds `thread_idx` before indexing `THREADS`.
// ════════════════════════════════════════════════════════════════════════

/// SEC-15 (this pass): `suspend_thread` previously took the local
/// switch-out path for ANY `Running` target — including one executing
/// on a DIFFERENT core, where `execute_switch` would save THIS cpu's
/// registers into the foreign thread's `switch_ctx` and resume a
/// thread pinned elsewhere while the real target kept running marked
/// `Suspended`. The `Running` arm must refuse
/// `cpu != current_cpu_index()` BEFORE the Suspended write and before
/// any `pick_next_inner`/`do_switch_inner` machinery.
#[test]
fn gate_suspend_running_target_must_be_local() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    let body = fn_body(&src, "pub fn suspend_thread");
    let arm_at = body.find("ThreadState::Running => {").expect("Running arm");
    let arm = &body[arm_at..];
    let refusal = arm
        .find("current_cpu_index()")
        .expect("foreign-core locality check");
    let write = arm
        .find("entry.tcb.state = ThreadState::Suspended")
        .expect("suspend write");
    assert!(
        refusal < write,
        "the cross-core refusal must precede the Suspended write"
    );
    assert!(
        arm[..write].contains("another core"),
        "the refusal must name the other-core case"
    );
    // And the switch machinery may only run after the write.
    assert!(
        arm[..write].find("do_switch_inner").is_none(),
        "no switch work before the locality-gated write"
    );
}

/// SEC-15 (this pass): every syscall-reachable scheduler verb bounds
/// `thread_idx` before indexing `THREADS` — an out-of-table index is a
/// typed refusal, never a panic.
#[test]
fn gate_scheduler_verbs_bound_thread_index() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    for f in [
        "pub fn suspend_thread",
        "pub fn resume_thread",
        "pub fn set_thread_priority",
        "pub fn configure_user_thread",
        "pub fn start_thread",
        "pub fn fault_reply_thread",
        "pub fn delete_thread",
        "pub fn migrate_thread_core",
        "pub fn set_affinity",
        "pub fn request_current_thread_migration",
    ] {
        let body = fn_body(&src, f);
        assert!(
            body.contains("thread_idx >= MAX_THREADS"),
            "{f}: must bound thread_idx before indexing THREADS"
        );
    }
}

/// Lane-14 (`sec-capiso`): every syscall-reachable scheduler verb refuses
/// an idle-reserved `thread_idx` (0..4) BEFORE touching scheduler state.
///
/// Lane-10 closed the *migration* funnel (`migration_candidate_is_legal`)
/// but left the non-migration verbs on the documented residual "the states
/// they require make them unreachable for idles today". Adversarial review
/// disproved that for five of seven: a preempted idle sits in its core's
/// ready list with state `Ready`, so `suspend_thread`'s Ready arm,
/// `set_thread_priority`'s unconditional write, `delete_thread`'s
/// not-current gate set, and `configure_user_thread`'s `!= Running` check
/// all ADMIT an idle-reserved index — and `resume_thread`/`start_thread`
/// admit one transitively (a `Suspended` idle is only a suspend away).
/// Only `fault_reply_thread` is genuinely state-proofed (`Faulted` /
/// `BlockedOnException` entry is ring-3-gated; idles never run ring 3) —
/// it is gated anyway so the exclusion no longer rides on fault routing.
#[test]
fn gate_scheduler_verbs_refuse_idle_reserved_index() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    for f in [
        "pub fn suspend_thread",
        "pub fn resume_thread",
        "pub fn set_thread_priority",
        "pub fn configure_user_thread",
        "pub fn start_thread",
        "pub fn fault_reply_thread",
        "pub fn delete_thread",
    ] {
        let body = fn_body(&src, f);
        let gate = body
            .find("is_idle_thread_index(thread_idx)")
            .unwrap_or_else(|| panic!("{f}: idle-reserved index gate missing"));
        let touch = body
            .find("THREADS[thread_idx].lock()")
            .unwrap_or_else(|| panic!("{f}: THREADS access"));
        assert!(
            gate < touch,
            "{f}: the idle-reserved refusal must precede any THREADS access"
        );
        assert!(
            body.contains("idle-reserved thread"),
            "{f}: the refusal must be the typed idle-reserved error"
        );
    }

    // The wake primitive is not a capability verb, but an idle index is
    // never a legitimate wake target — same fail-closed discipline.
    let body = fn_body(&src, "pub(crate) fn unblock_thread_at<");
    let gate = body
        .find("is_idle_thread_index(thread_idx)")
        .expect("unblock_thread_at: idle-reserved gate");
    let touch = body
        .find("THREADS[thread_idx].lock()")
        .expect("unblock_thread_at: THREADS access");
    assert!(
        gate < touch,
        "unblock_thread_at: the refusal must precede any THREADS access"
    );

    // The raw-TID target oracle is the namespace hole: SYS_TCB_BIND_THREAD,
    // SYS_TCB_MIGRATE and SYS_POLICY_INJECT all resolve through it. An idle
    // must never resolve — upstream of the CSpace-root gate that only
    // incidentally refused it (idles carry no CSpace root).
    let body = fn_body(&src, "pub fn thread_idx_by_tid");
    assert!(
        body.contains("is_idle_thread_index(idx)"),
        "thread_idx_by_tid must skip the idle-reserved band"
    );
}

/// Every TCB-targeted dispatch arm resolves a WRITE TCB cap (the one
/// read-only exception is FAULT_GET_SNAPSHOT) and applies the
/// same-root-or-REVOKE isolation rule BEFORE touching scheduler state.
/// The raw-TID arm (BIND_THREAD) resolves through
/// `thread_idx_by_tid` first — the cap-family equivalent of the
/// L14 POLICY/MIGRATE raw-namespace fix.
#[test]
fn gate_tcb_targeted_arms_write_then_isolate() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    // (arm, mutating call that must follow the isolation gate)
    let cases: &[(&str, &str)] = &[
        ("SYS_TCB_DELETE =>", "scheduler::delete_thread("),
        ("SYS_TCB_BIND_THREAD =>", "bind_thread(target_idx)"),
        ("SYS_TCB_SET_PRIORITY =>", "scheduler::set_thread_priority("),
        ("SYS_TCB_SUSPEND =>", "scheduler::suspend_thread("),
        ("SYS_TCB_RESUME =>", "scheduler::resume_thread("),
        ("SYS_TCB_CONFIGURE =>", "scheduler::configure_user_thread("),
        ("SYS_TCB_START =>", "scheduler::start_thread("),
        ("SYS_TCB_SET_FAULT_HANDLER =>", "set_fault_handler("),
        ("SYS_TCB_FAULT_REPLY =>", "scheduler::fault_reply_thread("),
        ("SYS_SET_AFFINITY =>", "scheduler::set_affinity("),
        ("SYS_IOPORT_ENABLE =>", "allowed_io_ranges"),
    ];
    for (arm_name, mutation) in cases {
        let arm = arm_body(&src, arm_name);
        let write = arm
            .find("CapType::Tcb, CapRights::WRITE")
            .unwrap_or_else(|| panic!("{arm_name}: WRITE TCB lookup"));
        let gate = arm
            .find("ensure_tcb_target_isolation(")
            .unwrap_or_else(|| panic!("{arm_name}: isolation gate"));
        let effect = arm
            .find(mutation)
            .unwrap_or_else(|| panic!("{arm_name}: mutating call"));
        assert!(write < gate, "{arm_name}: WRITE lookup precedes isolation");
        assert!(gate < effect, "{arm_name}: isolation precedes the mutation");
    }
    // The read-only exception: FAULT_GET_SNAPSHOT needs READ only.
    let snap = arm_body(&src, "SYS_TCB_FAULT_GET_SNAPSHOT =>");
    let read = snap
        .find("CapType::Tcb, CapRights::READ")
        .expect("READ TCB lookup");
    let gate = snap
        .find("ensure_tcb_target_isolation(")
        .expect("isolation gate");
    let out = snap
        .find("write_fault_snapshot_output(")
        .expect("snapshot copyout");
    assert!(read < gate && gate < out);
    // BIND_CURRENT needs no isolation gate (target is always the caller)
    // but must still hold WRITE and demand REVOKE to rebind a foreign idx.
    let bind_cur = arm_body(&src, "SYS_TCB_BIND_CURRENT =>");
    assert!(bind_cur.contains("CapType::Tcb, CapRights::WRITE"));
    assert!(bind_cur.contains("CapRights::REVOKE"));
}

/// SYS_TCB_CREATE adopts only the CALLER's CSpace/VSpace roots (never
/// user-supplied handles), refuses a TCB object already bound, and
/// rolls the new thread back if the bind fails.
#[test]
fn gate_tcb_create_scopes_to_caller_spaces() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_TCB_CREATE =>");
    assert!(arm.contains("CapType::Tcb, CapRights::WRITE"));
    // L03 argv handoff: RDX is now a packed argv descriptor —
    // (len << 48) | page_va, 0 = no args. The pinned gate is the
    // strict unpack + refuse-malformed check (the old
    // reserved-argument-must-be-zero contract, upgraded).
    assert!(arm.contains("unpack_user_argv(user_argv).is_none()"));
    assert!(arm.contains("current_cspace_root()"));
    assert!(arm.contains("current_vspace_root()"));
    // L13-5 renamed the check: a stale (dead/recycled) binding tombstones
    // and counts as unbound — the generation-stamped live variant is the
    // strictly stronger gate.
    assert!(arm.contains("bound_thread_live_idx().is_some()"));
    // Rollback: a bind failure must delete the created thread.
    assert!(arm.contains("scheduler::delete_thread(thread_idx)"));
}

/// LANE-09 thread naming: SYS_TCB_CREATE's R10/R8 debug-name copyin —
/// the arm forwards the raw register pair into
/// `create_managed_user_thread`, which bounds the copyin at
/// `USER_TCB_NAME_MAX_LEN`, pulls the bytes out of the CALLER's VSpace
/// via `copy_from_user` (never a blind deref), requires UTF-8, decodes
/// BEFORE `alloc_slot` (a refused name cannot consume a thread slot),
/// and keeps "tcb-child" on the legacy `len == 0` form. The
/// `tcb_create_named` wrappers on both userland sides clamp to the
/// same bound.
#[test]
fn gate_tcb_create_name_copyin_is_bounded() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let arm = arm_body(&src, "SYS_TCB_CREATE =>");
    // The arm forwards the wire pair unchanged — R10 = caller-VSpace
    // name ptr, R8 = name byte len.
    let ptr = arm.find("frame.r10").expect("name ptr forwarded");
    let len = arm.find("frame.r8").expect("name len forwarded");
    let create = arm
        .find("create_managed_user_thread")
        .expect("managed create call");
    assert!(
        create < ptr && ptr < len,
        "R10/R8 must ride into create_managed_user_thread"
    );

    let sched = kernel_src("sched/scheduler.rs");
    let body = fn_body(&sched, "fn create_managed_user_thread");
    // Bound + copyin + UTF-8 + placeholder + decode-before-alloc.
    assert!(body.contains("USER_TCB_NAME_MAX_LEN"), "wire bound");
    assert!(body.contains("copy_from_user(name_ptr"), "bounded copyin");
    assert!(body.contains("from_utf8"), "UTF-8 requirement");
    assert!(body.contains("\"tcb-child\""), "len==0 placeholder");
    let decode = body.find("copy_from_user").expect("decode site");
    let alloc = body.find("alloc_slot").expect("slot alloc");
    assert!(
        decode < alloc,
        "name decode must precede alloc_slot — a refused name consumes no slot"
    );

    // Both userland wrappers clamp to the same wire bound.
    for path in ["../../../init/src/runtime.rs", "../../../libveridian/src/syscalls.rs"] {
        let src = std::fs::read_to_string(format!(
            "{}/{path}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap_or_else(|e| panic!("read {path}: {e}"));
        let body = fn_body(&src, "fn tcb_create_named");
        assert!(
            body.contains("USER_TCB_NAME_MAX_LEN"),
            "{path}: tcb_create_named must clamp to the wire bound"
        );
    }
}

/// SYS_POLICY_INJECT: WRITE Policy cap → fixed-size rules copyin →
/// field validation (period != 0, budget <= period) → raw-TID target
/// resolve → cross-root scope → apply. The priority field can only
/// de-amplify (`min`), never raise above the current priority.
#[test]
fn gate_policy_inject_validates_fields_then_scopes() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    let body = fn_body(&src, "fn sys_policy_inject");
    let write = body
        .find("CapType::Policy, CapRights::WRITE")
        .expect("WRITE Policy cap");
    let copyin = body.find("copy_from_user").expect("rules copyin");
    let period = body.find("rules.new_period == 0").expect("period bound");
    let budget = body
        .find("rules.new_budget > rules.new_period")
        .expect("budget bound");
    let target = body.find("thread_idx_by_tid").expect("target resolve");
    let scope = body
        .find("ensure_policy_target_isolation(")
        .expect("cross-root scope");
    let apply = body
        .find("scheduler::set_thread_priority")
        .expect("apply step");
    assert!(
        write < copyin && copyin < period && period < budget,
        "cap + copyin + field validation precede the target lookup"
    );
    assert!(
        budget < target && target < scope && scope < apply,
        "field checks then target resolve then isolation then apply"
    );
    assert!(
        body.contains("old_pri.min(rules.priority_cap)"),
        "priority_cap may only de-amplify (never raise above current)"
    );
}

/// SYS_TCB_FAULT_REPLY: the action word is dispatched strictly -- the
/// scheduler rejects any unlisted action (the `_` arm is fail-closed,
/// never a default-to-restart), and the dispatcher's per-action arms
/// require every unused argument register to be zero.
#[test]
fn gate_fault_reply_unknown_action_fails_closed() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    let body = fn_body(&src, "pub fn fault_reply_thread");
    assert!(body.contains("match action"));
    assert!(
        body.contains("_ => return Err(\"invalid fault reply action\")"),
        "an unlisted action must refuse, not default"
    );
    let dispatch = kernel_src("syscall/mod.rs");
    let arm = arm_body(&dispatch, "SYS_TCB_FAULT_REPLY =>");
    assert!(arm.contains("reserved arguments must be zero for restart-at"));
    assert!(arm.contains("reserved arguments must be zero for this action"));
}

/// Switch semantics: the CR3 a context switch loads comes only from the
/// INCOMING thread's stored `vspace_root` -- configured at TCB_CONFIGURE
/// under a liveness pin -- never from a switch-time argument. A live
/// thread's reference also keeps the record out of the orphan sweep
/// (`vspace_referenced`), so the loaded PML4 cannot dangle.
#[test]
fn gate_switch_vspace_comes_from_target_tcb() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    let body = fn_body(&src, "fn do_switch_inner");
    assert!(
        body.contains("new_vspace = entry.tcb.vspace_root"),
        "switch vspace must come from the incoming TCB, not an argument"
    );
    let exec = fn_body(&src, "fn execute_switch");
    assert!(exec.contains("pending.new_vspace"));
    // A zero (kernel/idle) root is never installed into CR3.
    assert!(
        exec.contains("pending.new_vspace.as_u64() != 0"),
        "zero vspace must skip the CR3 write"
    );
}


// ─── L15 closeout pins: the `as`-truncation class stays closed ──────────
//
// The truncation class kept recurring across sweeps (IRQ `as u8`, queue
// `as u16`, MSR `as u32`, DMA perms, `frame.<reg> as usize`). Dispatch is
// not host-runnable, so these are SOURCE gates: they scan the production
// dispatcher and fail the suite the moment a raw narrowing returns — the
// class cannot regress without tripping a pin.

/// Strip `//` line comments so the pattern gates never match prose.
/// (Audited: no string literal in syscall/** contains "//".)
fn strip_line_comments(src: &str) -> String {
    src.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whole-word occurrences of `receiver.field` followed (after whitespace)
/// by the `as` keyword — i.e. a raw `as` cast on that field.
fn field_cast_hits(src: &str, receiver: &str, field: &str) -> Vec<String> {
    let needle = format!("{receiver}.{field}");
    let mut hits = Vec::new();
    let mut from = 0;
    while let Some(off) = src[from..].find(&needle) {
        let start = from + off;
        // Word boundary on the receiver: `tcb.syscall_frame` must not
        // match a `frame.` needle.
        if start > 0 {
            let prev = src.as_bytes()[start - 1] as char;
            if prev.is_ascii_alphanumeric() || prev == '_' {
                from = start + needle.len();
                continue;
            }
        }
        let mut j = start + needle.len();
        while j < src.len() && (src.as_bytes()[j] as char).is_whitespace() {
            j += 1;
        }
        if src[j..].starts_with("as")
            && src[j + 2..]
                .chars()
                .next()
                .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(false)
        {
            hits.push(format!("{needle} as ... byte {start}"));
        }
        from = start + needle.len();
    }
    hits
}

/// Strip `#[cfg(feature = "<feat>")] { ... }` regions (brace-balanced) so
/// the remainder is what compiles when the feature is OFF.
fn strip_cfg_blocks(src: &str, feat: &str) -> String {
    let marker = format!("#[cfg(feature = \"{feat}\")]");
    let mut out = String::new();
    let mut rest = src;
    while let Some(at) = rest.find(&marker) {
        out.push_str(&rest[..at]);
        let after = &rest[at + marker.len()..];
        let brace = after.find('{').unwrap_or_else(|| panic!("cfg block for {feat}"));
        let mut depth = 0usize;
        let mut end = None;
        for (i, c) in after[brace..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(brace + i + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &after[end.unwrap_or_else(|| panic!("unbalanced cfg block for {feat}"))..];
    }
    out.push_str(rest);
    out
}

/// Every SyscallFrame register field: any `as` on these is a raw boundary
/// cast and is banned — narrowing must go through `try_from`/`narrow_arg`.
const FRAME_FIELDS: &[&str] = &[
    "rax", "rbx", "rbp", "rdi", "rsi", "rdx", "r8", "r9", "r10", "r12", "r13",
    "r14", "r15", "user_rsp", "user_rflags", "user_rip",
];

/// Source-pin: zero raw `as` casts on any `frame.<reg>` anywhere in
/// `kernel/src/syscall/`, and zero direct `as` casts on `object_ref`
/// (masked field extraction like `(x.object_ref & 0xFFFF)` stays legal —
/// the mask token sits between the field and any conversion).
#[test]
fn frame_registers_and_object_ref_never_raw_cast() {
    for file in ["mod.rs", "helpers.rs", "abi.rs", "telemetry.rs", "r01b3_trace.rs"] {
        let src = strip_line_comments(&kernel_src(&format!("syscall/{file}")));
        for field in FRAME_FIELDS {
            let hits = field_cast_hits(&src, "frame", field);
            assert!(
                hits.is_empty(),
                "kernel/src/syscall/{file}: raw `frame.{field} as` casts {hits:?} —                  use narrow_arg/try_from (fail-closed), never `as`"
            );
        }
        // `object_ref as` — only the masked `( … & 0xFFFF) as` shapes pass,
        // because `&`/`>>` separate the field from the conversion.
        let mut hits = Vec::new();
        let mut from = 0;
        while let Some(off) = src[from..].find("object_ref") {
            let start = from + off;
            let mut j = start + "object_ref".len();
            while j < src.len() && (src.as_bytes()[j] as char).is_whitespace() {
                j += 1;
            }
            if src[j..].starts_with("as")
                && src[j + 2..]
                    .chars()
                    .next()
                    .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(false)
            {
                hits.push(format!("object_ref as ... byte {start}"));
            }
            from = start + "object_ref".len();
        }
        assert!(
            hits.is_empty(),
            "kernel/src/syscall/{file}: raw `object_ref as` casts {hits:?} —              registry handles convert via usize::try_from (fail-closed)"
        );
    }
}

/// Source-pin: inside `kernel/src/syscall/` no `as` cast may target a
/// primitive integer that narrows a u64 datum — u8/u16/u32/usize and the
/// signed family. Widenings to u64/u128 and pointer casts stay legal.
/// This is the blanket rule that keeps `frame.<reg>` (the per-field pin
/// above) honest even when a register is first bound to a local.
#[test]
fn no_narrowing_as_casts_anywhere_in_syscall_dir() {
    const BANNED: &[&str] = &[
        "as u8", "as u16", "as u32", "as usize", "as i8", "as i16", "as i32",
        "as i64", "as isize",
    ];
    for file in ["mod.rs", "helpers.rs", "abi.rs", "telemetry.rs", "r01b3_trace.rs"] {
        let src = strip_line_comments(&kernel_src(&format!("syscall/{file}")));
        for pat in BANNED {
            for (idx, _) in src.match_indices(pat) {
                // `as` must be token-delimited on both sides.
                let before = src[..idx].chars().next_back().unwrap_or(' ');
                let after = src[idx + pat.len()..].chars().next().unwrap_or(' ');
                let bounded = !(before.is_ascii_alphanumeric() || before == '_')
                    && !(after.is_ascii_alphanumeric() || after == '_');
                assert!(
                    !bounded,
                    "kernel/src/syscall/{file}: raw `{pat}` narrowing at byte {idx} —                      use try_from/narrow_arg or a widened compare"
                );
            }
        }
    }
}

/// lane-08 residual closed: `SYS_VIRTIO_{SETUP_QUEUE,NOTIFY,READ_ISR,
/// GET_STATUS,SET_STATUS}` (ABI rows 40–44) are MMIO verbs. With
/// `pci-program` compiled out none of them can run — they must fail
/// closed (`u64::MAX`), never return `0` for work not performed. This pin
/// strips the `#[cfg(feature = "pci-program")]` regions and asserts no
/// `0`-valued success survives outside them. The single allowed `0` is
/// READ_ISR's `isr_cfg: None` arm — a device fact, not a missing verb.
#[test]
fn virtio_mmio_verbs_fail_closed_without_pci_program() {
    let src = kernel_src("syscall/mod.rs");
    for arm_name in [
        "SYS_VIRTIO_SETUP_QUEUE =>",
        "SYS_VIRTIO_NOTIFY =>",
        "SYS_VIRTIO_READ_ISR =>",
        "SYS_VIRTIO_GET_STATUS =>",
        "SYS_VIRTIO_SET_STATUS =>",
    ] {
        let arm = arm_body(&src, arm_name);
        assert!(
            arm.contains("#[cfg(feature = \"pci-program\")]"),
            "{arm_name}: the MMIO path must stay gated behind pci-program"
        );
        let mut off = strip_cfg_blocks(&strip_line_comments(arm), "pci-program");
        if arm_name == "SYS_VIRTIO_READ_ISR =>" {
            // The `isr_cfg: None` arm is the documented device-fact `0`.
            let n = off.matches("_ => return 0,").count();
            assert!(
                n == 1,
                "READ_ISR: exactly one isr_cfg-absent `0` arm is allowed, found {n}"
            );
            off = off.replacen("_ => return 0,", "_ => return u64::MAX,", 1);
        }
        assert!(
            !off.contains("return 0"),
            "{arm_name}: a `return 0` outside the pci-program gate reports              success for an MMIO verb that cannot run"
        );
        assert!(
            !off.lines().any(|l| l.trim() == "0"),
            "{arm_name}: a bare `0` tail outside the pci-program gate is a              silent success for an unimplemented verb — must be u64::MAX"
        );
        assert!(
            off.contains("u64::MAX"),
            "{arm_name}: without pci-program the verb must fail closed"
        );
    }
}
