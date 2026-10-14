//! Lane 12 (`syscall-e2e`) — dispatch-layer argument-narrowing audit pins.
//!
//! The R0.5 VM-family syscall arms previously narrowed raw `u64` register
//! arguments with `as`-casts: `SYS_VM_INJECT_INTERRUPT` took `rsi as u8`,
//! `SYS_VM_SET_MSR_INTERCEPT` took `rsi as u32`/`rdx as u8`, and
//! `SYS_VM_SET_IO_INTERCEPT` took `rsi as u16`/`rdx as u8`. An out-of-range
//! caller argument silently wrapped (vector `0x100` → vector `0`, port
//! `0x1_0000` → port `0`, flag byte `0x103` → `0x03`) — a fail-open
//! argument-confusion bug. Dispatch now narrows through the production
//! `helpers::narrow_arg` (`try_from`, reject-don't-truncate); these tests
//! pin that contract for every width the surface uses.

use super::helpers;

/// u8 width — covers `SYS_VM_INJECT_INTERRUPT` vector and the `flags`
/// byte of both intercept verbs.
#[test]
fn narrow_arg_u8_rejects_above_0xff() {
    // Positive controls: every architecturally valid vector / flag byte.
    assert_eq!(helpers::narrow_arg::<u8>(0), Some(0));
    assert_eq!(helpers::narrow_arg::<u8>(0xFF), Some(0xFF));
    assert_eq!(helpers::narrow_arg::<u8>(1), Some(1));

    // Negative: the fail-open case — 0x100 must not wrap to vector 0.
    assert_eq!(helpers::narrow_arg::<u8>(0x100), None);
    assert_eq!(helpers::narrow_arg::<u8>(0x103), None); // high bits dropped silently before
    assert_eq!(helpers::narrow_arg::<u8>(u64::MAX), None);
    assert_eq!(helpers::narrow_arg::<u8>(0xFFFF_FFFF), None);
}

/// u16 width — covers the `SYS_VM_SET_IO_INTERCEPT` port argument.
#[test]
fn narrow_arg_u16_rejects_above_0xffff() {
    assert_eq!(helpers::narrow_arg::<u16>(0), Some(0));
    assert_eq!(helpers::narrow_arg::<u16>(0xFFFF), Some(0xFFFF));

    // 0x1_0000 would have landed silently on port 0 under `as u16`.
    assert_eq!(helpers::narrow_arg::<u16>(0x1_0000), None);
    assert_eq!(helpers::narrow_arg::<u16>(0x1_FFFF), None);
    assert_eq!(helpers::narrow_arg::<u16>(u64::MAX), None);
}

/// u32 width — covers the `SYS_VM_SET_MSR_INTERCEPT` MSR index argument.
#[test]
fn narrow_arg_u32_rejects_above_0xffff_ffff() {
    assert_eq!(helpers::narrow_arg::<u32>(0), Some(0));
    assert_eq!(helpers::narrow_arg::<u32>(0xC000_0080), Some(0xC000_0080)); // e.g. MSR_EFER
    assert_eq!(helpers::narrow_arg::<u32>(0xFFFF_FFFF), Some(0xFFFF_FFFF));

    assert_eq!(helpers::narrow_arg::<u32>(0x1_0000_0000), None);
    assert_eq!(helpers::narrow_arg::<u32>(u64::MAX), None);
}

/// Boundary matrix: the exact values the three fixed arms consume, keyed
/// off the register they arrive in — a caller that accidentally passes a
/// 64-bit quantity into a narrowed field is refused, not reinterpreted.
#[test]
fn narrow_arg_boundary_matrix() {
    // SYS_VM_INJECT_INTERRUPT (RSI): legal vectors 0x00..=0xFF all pass.
    for v in 0..=0xFFu64 {
        assert_eq!(helpers::narrow_arg::<u8>(v), Some(v as u8));
    }
    // SYS_VM_SET_IO_INTERCEPT (RSI): full 16-bit port space is legal.
    assert_eq!(helpers::narrow_arg::<u16>(0xFFFF), Some(0xFFFF));
    // The smallest out-of-range value at each width.
    assert_eq!(helpers::narrow_arg::<u8>(0x100), None);
    assert_eq!(helpers::narrow_arg::<u16>(0x10000), None);
    assert_eq!(helpers::narrow_arg::<u32>(0x1_0000_0000), None);
}
