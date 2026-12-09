//! Lane 7 Wave-8: syscall argument-validation matrix, host-testable only.
//!
//! One distinct [`SysArgError`] per fault class, each pinned fail-closed
//! (no partial copy, no rights granted, no allocation retained):
//! unmapped buffer, length overrunning the mapping (exact-end passes,
//! end+1 fails), zero-length null/non-null contract, invalid/dead slot,
//! insufficient rights, `ptr + len` overflow. Buffer legs exercise the
//! production matrix (`crate::sysarg`) over explicit mapped windows; cap
//! legs exercise the production CSpace resolve/deposit paths.

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::cdt::CDT;
use crate::cap::space::CapabilitySpace;
use crate::sysarg::{validate_buffer, validate_cap_slot, MappedWindow, SysArgError};
use crate::user_range::{validate_user_bounds, USER_CANONICAL_TOP};

static MATRIX_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const WIN_BASE: u64 = 0x4000;
const WIN_LEN: u64 = 0x1000;
const WIN: MappedWindow = MappedWindow::new(WIN_BASE, WIN_LEN);

fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
    CDT.lock().init(2048);
    // Same ~1.9 MiB stack-temporary avoidance as the sealed `fresh_cap_space`.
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

/// Host model of the kernel copy path: validate first, copy only on
/// success — mirrors `copy_from_user` ordering (validate-then-`rep movsb`).
fn model_copy(
    dst: &mut [u8],
    backing: &[u8],
    ptr: u64,
    len: usize,
    windows: &[MappedWindow],
) -> Result<(), SysArgError> {
    validate_buffer(ptr, len, windows)?;
    if len == 0 {
        return Ok(());
    }
    // Single-window backing for the model: every passing test range lies
    // inside `windows[0]`, so the offset is exact.
    let offset = (ptr - windows[0].base) as usize;
    dst[..len].copy_from_slice(&backing[offset..offset + len]);
    Ok(())
}

#[test]
fn unmapped_buffer_fails_closed_with_its_own_error() {
    let backing = [0x5Au8; WIN_LEN as usize];
    let mut dst = [0xA5u8; 16];
    // Head outside any window (includes the null pointer with length).
    for ptr in [0x3000u64, 0x0u64, 0x6000u64] {
        let before = dst;
        let err = model_copy(&mut dst, &backing, ptr, 8, &[WIN]).unwrap_err();
        assert_eq!(err, SysArgError::Unmapped);
        assert_eq!(dst, before, "rejected copy must not partially write");
    }
}

#[test]
fn overrun_boundary_exact_end_passes_end_plus_one_fails_closed() {
    let backing: Vec<u8> = (0..WIN_LEN).map(|i| (i & 0xFF) as u8).collect();
    // Exactly-at-end passes.
    let mut dst = [0u8; WIN_LEN as usize];
    model_copy(&mut dst, &backing, WIN_BASE, WIN_LEN as usize, &[WIN]).expect("exact end passes");
    assert_eq!(dst.as_slice(), backing.as_slice());
    // Last byte alone passes.
    let mut one = [0u8; 1];
    model_copy(&mut one, &backing, WIN_BASE + WIN_LEN - 1, 1, &[WIN]).expect("last byte passes");
    assert_eq!(one, [backing[backing.len() - 1]]);
    // End + 1 fails with the overrun error, not the unmapped error, and
    // leaves the destination untouched.
    let mut dst2 = [0xA5u8; WIN_LEN as usize + 1];
    let before = dst2;
    let err = model_copy(&mut dst2, &backing, WIN_BASE, WIN_LEN as usize + 1, &[WIN]).unwrap_err();
    assert_eq!(err, SysArgError::BufferOverrun);
    assert_ne!(err, SysArgError::Unmapped);
    assert_eq!(dst2, before, "overrun reject must not partially write");
}

#[test]
fn overrun_tail_inside_second_window_is_covered_by_the_union() {
    let w1 = MappedWindow::new(0x1000, 0x1000);
    let w2 = MappedWindow::new(0x2000, 0x1000);
    // Starts in w1, ends in w2: covered by the union, like the page walk.
    assert_eq!(validate_buffer(0x1800, 0x1000, &[w1, w2]), Ok(()));
    // Same range against w1 alone overruns.
    assert_eq!(
        validate_buffer(0x1800, 0x1000, &[w1]),
        Err(SysArgError::BufferOverrun)
    );
}

#[test]
fn zero_length_contract_passes_for_any_pointer() {
    // Documented contract: a zero-length transfer touches no memory, so the
    // pointer (null, unmapped, even non-canonical) is never dereferenced.
    for ptr in [0u64, 0x5000u64, u64::MAX] {
        assert_eq!(validate_buffer(ptr, 0, &[WIN]), Ok(()), "ptr {ptr:#x}");
        assert_eq!(validate_buffer(ptr, 0, &[]), Ok(()), "ptr {ptr:#x}");
    }
    // Production twins pin the same contract.
    assert_eq!(validate_user_bounds(0, 0), Ok(()));
    assert_eq!(validate_user_bounds(u64::MAX, 0), Ok(()));
    // Zero-count cap transfer ignores the CPtr pointer the same way.
    let _guard = MATRIX_LOCK.lock().expect("matrix lock");
    let (mut space, root, _) = fresh_space();
    assert!(space
        .resolve_ipc_send_caps(root, &[])
        .unwrap()
        .iter()
        .all(|c| c.is_none()));
    assert_eq!(
        space.deposit_ipc_caps_transactional(0, &[None, None, None], 0),
        Ok(([0; 3], 0))
    );
}

#[test]
fn pointer_plus_length_overflow_is_its_own_error() {
    let err = validate_buffer(u64::MAX - 3, 8, &[WIN]).unwrap_err();
    assert_eq!(err, SysArgError::RangeOverflow);
    // No window can rescue an overflowed range, and a null window list
    // reports overflow (not unmapped) for the same input.
    assert_eq!(
        validate_buffer(u64::MAX - 3, 8, &[]),
        Err(SysArgError::RangeOverflow)
    );
    // Production twin pins the same fault class.
    assert_eq!(
        validate_user_bounds(u64::MAX - 3, 8),
        Err(crate::user_range::UserRangeError::RangeOverflow)
    );
    // Non-canonical (non-overflowing) ranges stay a different error.
    assert_eq!(
        validate_buffer(0xFFFF_8000_0000_0000, 8, &[WIN]),
        Err(SysArgError::NotUserRange)
    );
}

#[test]
fn errors_are_pairwise_distinct_per_fault_class() {
    let w = &[WIN];
    let unmapped = validate_buffer(0x3000, 8, w).unwrap_err();
    let overrun = validate_buffer(WIN_BASE, WIN_LEN as usize + 1, w).unwrap_err();
    let overflow = validate_buffer(u64::MAX - 3, 8, w).unwrap_err();
    let noncanonical = validate_buffer(0xFFFF_8000_0000_0000, 8, w).unwrap_err();
    let invalid_slot = validate_cap_slot(None, CapRights::READ).unwrap_err();
    let rights = validate_cap_slot(
        Some(&Capability::new(CapType::Endpoint, CapRights::READ, 0x1)),
        CapRights::WRITE,
    )
    .unwrap_err();
    let errs = [
        unmapped,
        overrun,
        overflow,
        noncanonical,
        invalid_slot,
        rights,
    ];
    for (i, a) in errs.iter().enumerate() {
        for b in &errs[i + 1..] {
            assert_ne!(a, b, "fault classes must stay distinct");
        }
    }
    assert_eq!(invalid_slot, SysArgError::InvalidSlot);
    assert_eq!(rights, SysArgError::InsufficientRights);
}

#[test]
fn invalid_slot_rejected_without_mutation() {
    let _guard = MATRIX_LOCK.lock().expect("matrix lock");
    let (mut space, root, _) = fresh_space();
    space
        .test_insert_cap(
            root,
            3,
            Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
        )
        .expect("grantable source");
    let cdt_before = CDT.lock().count();
    // Never-bound slot 63 rejects...
    assert!(space.resolve_ipc_send_caps(root, &[3, 63]).is_err());
    // ...and the valid sibling is untouched, with no CDT churn.
    assert_eq!(
        space.test_slot_cap(root, 3).expect("sibling").object_ref,
        0xA1
    );
    assert_eq!(CDT.lock().count(), cdt_before);
    // Pure leg pins the same class.
    assert_eq!(
        validate_cap_slot(None, CapRights::READ),
        Err(SysArgError::InvalidSlot)
    );
    assert_eq!(
        validate_cap_slot(Some(&Capability::null()), CapRights::READ),
        Err(SysArgError::InvalidSlot)
    );
}

#[test]
fn dead_slot_rejected_without_mutation() {
    let _guard = MATRIX_LOCK.lock().expect("matrix lock");
    let (mut space, root, receiver) = fresh_space();
    space
        .test_insert_cap(
            root,
            3,
            Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0xA1),
        )
        .expect("grantable source");
    assert!(space.resolve_ipc_send_caps(root, &[3]).is_ok());
    space
        .test_revoke_cap(root, 3)
        .expect("revoke kills the slot");
    assert!(
        space.test_slot_cap(root, 3).is_none(),
        "revoke removes the slot"
    );
    let cdt_before = CDT.lock().count();
    assert!(
        space.resolve_ipc_send_caps(root, &[3]).is_err(),
        "dead slot rejects"
    );
    assert_eq!(CDT.lock().count(), cdt_before);
    // Nothing was deposited anywhere observable.
    for slot in 16..19 {
        assert!(space.test_slot_cap(receiver, slot).is_none());
    }
}

#[test]
fn insufficient_rights_rejected_without_mutation() {
    let _guard = MATRIX_LOCK.lock().expect("matrix lock");
    let (mut space, root, receiver) = fresh_space();
    // Present and live, but no GRANT right: resolve rejects.
    space
        .test_insert_cap(
            root,
            6,
            Capability::new(CapType::Endpoint, CapRights::READ, 0xB0),
        )
        .expect("non-grantable source");
    let cdt_before = CDT.lock().count();
    assert!(space.resolve_ipc_send_caps(root, &[6]).is_err());
    assert_eq!(CDT.lock().count(), cdt_before);
    // Deposit leg rejects a non-grantable cap before any slot or CDT node
    // is committed: receiver stays empty, CDT count unchanged.
    let bad = [
        Some(Capability::new(CapType::Endpoint, CapRights::READ, 0xB1)),
        None,
        None,
    ];
    assert!(space
        .deposit_ipc_caps_transactional(receiver, &bad, 1)
        .is_err());
    assert_eq!(CDT.lock().count(), cdt_before);
    for slot in 16..19 {
        assert!(
            space.test_slot_cap(receiver, slot).is_none(),
            "no partial deposit"
        );
    }
    // Pure leg mirrors `lookup_typed_cptr` (READ-only cap, WRITE operation).
    assert_eq!(
        validate_cap_slot(
            Some(&Capability::new(CapType::Endpoint, CapRights::READ, 0x1)),
            CapRights::WRITE
        ),
        Err(SysArgError::InsufficientRights)
    );
}

#[test]
fn valid_window_and_slot_still_pass_and_commit() {
    let backing: Vec<u8> = (0..WIN_LEN).map(|i| (i & 0xFF) as u8).collect();
    let mut dst = [0u8; 8];
    model_copy(&mut dst, &backing, WIN_BASE + 0x10, 8, &[WIN]).expect("covered range passes");
    assert_eq!(dst.as_slice(), &backing[0x10..0x18]);

    let _guard = MATRIX_LOCK.lock().expect("matrix lock");
    let (mut space, root, receiver) = fresh_space();
    for slot in [3u64, 4] {
        space
            .test_insert_cap(
                root,
                slot as usize,
                Capability::new(
                    CapType::Endpoint,
                    CapRights::READ | CapRights::GRANT,
                    0xC0 + slot,
                ),
            )
            .expect("grantable source");
    }
    let caps = space
        .resolve_ipc_send_caps(root, &[3, 4])
        .expect("grantable pair resolves");
    assert_eq!(caps[0].as_ref().expect("cap 0").object_ref, 0xC3);
    assert_eq!(caps[1].as_ref().expect("cap 1").object_ref, 0xC4);
    let (slots, count) = space
        .deposit_ipc_caps_transactional(receiver, &caps, 2)
        .expect("deposit commits");
    assert_eq!(count, 2);
    assert_eq!(
        space
            .test_slot_cap(receiver, slots[0] as usize)
            .expect("slot 0")
            .object_ref,
        0xC3
    );
    assert_eq!(
        space
            .test_slot_cap(receiver, slots[1] as usize)
            .expect("slot 1")
            .object_ref,
        0xC4
    );
}

#[test]
fn matrix_constants_track_the_abi_sources_of_truth() {
    assert_eq!(crate::sysarg::USER_CANONICAL_TOP, USER_CANONICAL_TOP);
    // Display round-trips the canonical strings (log parity).
    assert_eq!(
        format!("{}", SysArgError::InsufficientRights),
        "capability rights check failed"
    );
    assert_eq!(
        format!("{}", SysArgError::BufferOverrun),
        "syscall argument length extends past the mapped window"
    );
}
