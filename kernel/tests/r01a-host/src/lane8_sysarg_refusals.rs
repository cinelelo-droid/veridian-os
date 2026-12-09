//! Lane 8 (wave-3 verify): independent pins for the syscall-argument
//! refusal contract that the incoming Lane 7 sysarg merge (`86b85108b`,
//! `kernel/src/syscall/sysarg.rs`) builds on.
//!
//! The sysarg matrix copies the substrate contract below into its pure
//! validators (`validate_buffer` mirrors `validate_user_bounds`;
//! `validate_cap_slot` mirrors the `lookup_typed_cptr` rights leg over
//! `Capability::has_right`). These pins hold on the pre-merge baseline
//! and must keep holding after the merge, so they guard the merge
//! against silently redefining a refusal. Test names are
//! `lane8_sysarg_*`-prefixed and collide with none of the Lane 7 matrix
//! test names (`sysarg_matrix_tests`, 11 tests).
//!
//! Deliberately NOT pinned here: `UserCopyError::BufferOverrun` and the
//! per-variant `resolve_send_caps` strings. `usercopy.rs` is not mounted
//! by this harness, and those legs are new with the merge; Lane 7 pins
//! them through its matrix model. Extending this file to mount
//! `crate::sysarg` by path belongs to the merge itself.

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::user_range::{validate_user_bounds, UserRangeError, USER_CANONICAL_TOP};

/// The zero-length contract: `len == 0` passes for ANY pointer, null,
/// kernel-half, or overflow-adjacent included, because a zero-length
/// transfer touches no memory. `validate_buffer` (incoming) must keep
/// this exact early-return; a future bounds check that runs before it
/// would turn `ptr = u64::MAX, len = 0` into a spurious refusal.
#[test]
fn lane8_sysarg_zero_length_passes_for_any_pointer() {
    for ptr in [
        0u64,
        1,
        0x1000,
        USER_CANONICAL_TOP,
        0xFFFF_8000_0000_0000,
        u64::MAX - 3,
        u64::MAX,
    ] {
        assert_eq!(
            validate_user_bounds(ptr, 0),
            Ok(()),
            "len == 0 must pass for ptr {ptr:#x}"
        );
    }
}

/// Each range fault class keeps its own error, and the exact-end
/// boundary passes: a range ending ON `USER_CANONICAL_TOP` is covered,
/// one byte past it is `NotUserRange`, and an overflowing end is
/// `RangeOverflow` (checked before the canonical range, so the two
/// never share a refusal). Complements the inline
/// `user_range_rejects_noncanonical_crossing_and_overflow_windows` pin
/// with the len-0 and exact-end edges it does not cover.
#[test]
fn lane8_sysarg_range_faults_are_distinct_and_exact_end_passes() {
    // Exact end: last byte lands on the canonical top.
    assert_eq!(validate_user_bounds(USER_CANONICAL_TOP - 7, 8), Ok(()));
    assert_eq!(validate_user_bounds(USER_CANONICAL_TOP, 1), Ok(()));
    // One byte past the top crosses out of the canonical user range.
    assert_eq!(
        validate_user_bounds(USER_CANONICAL_TOP - 6, 8),
        Err(UserRangeError::NotUserRange)
    );
    // Overflow is its own class, distinct from NotUserRange.
    assert_eq!(
        validate_user_bounds(u64::MAX - 3, 8),
        Err(UserRangeError::RangeOverflow)
    );
    assert_ne!(UserRangeError::RangeOverflow, UserRangeError::NotUserRange);
}

/// The canonical top is the pinned 48-bit literal. The incoming merge
/// adds a third copy of this constant (`sysarg::USER_CANONICAL_TOP`)
/// with const asserts tying it to `abi` and `user_range`; any drift in
/// this source of truth breaks here first.
#[test]
fn lane8_sysarg_canonical_top_is_the_pinned_literal() {
    assert_eq!(USER_CANONICAL_TOP, 0x0000_7FFF_FFFF_FFFF);
}

/// Missing-right refusal is pure: checking rights never mutates the
/// capability (rights, type, object ref all unchanged), so a refused
/// call leaves no partial state — the fail-closed property the
/// incoming `validate_cap_slot` / `lookup_typed_cptr` path relies on.
#[test]
fn lane8_sysarg_missing_right_refused_without_mutation() {
    let cap = Capability::new(CapType::Endpoint, CapRights::READ, 0x10);
    assert!(cap.has_right(CapRights::READ));
    assert!(!cap.has_right(CapRights::WRITE));
    assert!(!cap.has_right(CapRights::GRANT));
    // The refusal checks above changed nothing.
    assert_eq!(cap.cap_type, CapType::Endpoint);
    assert_eq!(cap.rights, CapRights::READ);
    assert_eq!(cap.object_ref, 0x10);
    assert!(!cap.is_null());
}

/// A Null-typed capability can carry right bits, so the rights leg
/// alone would PASS it: the explicit Null → invalid-slot leg in the
/// incoming `validate_cap_slot` is load-bearing and must not be dropped
/// as redundant with the rights check. (`Capability::null()` itself
/// carries no rights.)
#[test]
fn lane8_sysarg_null_cap_rights_leg_is_not_sufficient() {
    let null_with_rights = Capability::new(CapType::Null, CapRights::ALL, 0);
    assert!(null_with_rights.is_null());
    assert!(null_with_rights.has_right(CapRights::READ));
    assert!(null_with_rights.has_right(CapRights::WRITE));
    let canon_null = Capability::null();
    assert!(canon_null.is_null());
    assert!(!canon_null.has_right(CapRights::READ));
}
