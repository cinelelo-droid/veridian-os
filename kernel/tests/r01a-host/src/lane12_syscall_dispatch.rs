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
//!
//! Second sweep (all 70 slots): the same fail-open class was fixed in the
//! `SYS_SEND` R0.1B.3 fault-arm hook (`rsi as u8`) and in three
//! `pci-program` virtio arms (`SYS_VIRTIO_SETUP_QUEUE` rsi/rdx `as u16`,
//! `SYS_VIRTIO_NOTIFY` rsi `as u16`, `SYS_VIRTIO_SET_STATUS` rsi `as u8`).
//! Bitmask operands (`SYS_CNODE_MINT` rights via `CapRights::from_bits`)
//! and cap-internal `object_ref` range fields (IoPort start/end,
//! Interrupt irq) are legitimately masked — documented at the sites.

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

// ── Second sweep (d3345a1 follow-up): one boundary pin per arm fixed in
// the full-surface pass. Dispatch itself is not host-runnable, so each
// test pins the `narrow_arg` contract at the width that arm's operand
// uses — the same helper the arm now calls inline.

/// SYS_SEND fault-injection hook (`r01b-runtime-ipc`, `ipc_test::arm`,
/// RSI → u8 fault point). `arm()` range-checks 1..=7, but `as u8`
/// truncated BEFORE that check — rsi=0x101 armed valid point 1.
#[test]
fn send_fault_arm_point_boundary() {
    // Max-OK for the u8 operand width the arm narrows to.
    assert_eq!(helpers::narrow_arg::<u8>(0xFF), Some(0xFF));
    // 0x100 must not truncate to point 0; 0x101 must not reach point 1.
    assert_eq!(helpers::narrow_arg::<u8>(0x100), None);
    assert_eq!(helpers::narrow_arg::<u8>(0x101), None);
}

/// SYS_VIRTIO_SETUP_QUEUE (`virtio`+`pci-program`, RSI → u16 queue_idx,
/// RDX → u16 queue_size) — written verbatim to the device's queue_sel /
/// queue_size registers.
#[test]
fn virtio_setup_queue_args_boundary() {
    // Max-OK for both u16 operands.
    assert_eq!(helpers::narrow_arg::<u16>(0xFFFF), Some(0xFFFF));
    // 0x1_0000 must not wrap to queue 0 / size 0.
    assert_eq!(helpers::narrow_arg::<u16>(0x1_0000), None);
}

/// SYS_VIRTIO_NOTIFY (`virtio`+`pci-program`, RSI → u16 queue_idx) —
/// the doorbell write would hit queue 0 for rsi=0x1_0000 under `as u16`.
#[test]
fn virtio_notify_queue_idx_boundary() {
    assert_eq!(helpers::narrow_arg::<u16>(0xFFFF), Some(0xFFFF));
    assert_eq!(helpers::narrow_arg::<u16>(0x1_0000), None);
}

/// SYS_VIRTIO_SET_STATUS (`virtio`+`pci-program`, RSI → u8 device status).
/// Worst observed case: rsi=0x104 `as u8` → 0x04 (DRIVER_OK) — the kernel
/// would then run feature negotiation the caller never requested.
#[test]
fn virtio_set_status_byte_boundary() {
    assert_eq!(helpers::narrow_arg::<u8>(0xFF), Some(0xFF));
    assert_eq!(helpers::narrow_arg::<u8>(0x100), None);
    assert_eq!(helpers::narrow_arg::<u8>(0x104), None); // DRIVER_OK confusion
}
