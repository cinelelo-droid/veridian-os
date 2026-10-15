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

// ── Feature-build guards (lane-12 sweep follow-up) ──────────────────────
// Dispatch is not host-runnable, so these pin the production SOURCE the way
// sec15's source gates do. They guard two drift classes the default build
// can never see: feature-gated code compiles only under its feature.

/// `r01b-runtime-ipc` compile guard. `r01b3_trace::event` has taken
/// `&Capability` since REV-01 (a46d819), but every one of the 19 call sites
/// still passed an owned `endpoint_cap` — 19x E0308 that no default build
/// ever surfaced. Pin the borrow direction so the drift fails this suite
/// before a `--features r01b-runtime-ipc` check does; the real feature
/// compile is one command, `tools/check-r01b-runtime-ipc.sh`.
#[test]
fn r01b3_trace_event_sites_borrow_endpoint_cap() {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/syscall/mod.rs"
    ))
    .expect("read syscall/mod.rs")
    .replace("\r\n", "\n");

    let sites = src.matches("r01b3_trace::event(").count();
    assert!(
        sites > 0,
        "r01b3_trace must still be wired into the dispatch arms"
    );
    for seg in src.split("r01b3_trace::event(").skip(1) {
        let end = seg.find(");").expect("event call terminator");
        let args = &seg[..end];
        assert!(
            args.contains("&endpoint_cap"),
            "r01b3_trace::event takes &Capability — borrow, don't move: {args:?}"
        );
        // `&endpoint_cap,` cannot contain this pattern (the `&` sits
        // between the space and the name), so a hit means an owned arg.
        assert!(
            !args.contains(" endpoint_cap,"),
            "owned endpoint_cap arg is E0308 under r01b-runtime-ipc: {args:?}"
        );
    }
}

/// `SYS_VSPACE_MAP_ANON` unknown-flag hole. The arm honored WRITE/EXEC bits
/// inline but never masked the rest — unknown bits (and FRAME_MAP_WC, which
/// only the frame-map MMIO path programs via PAT) were silently dropped,
/// where SYS_FRAME_MAP rejects them through `FRAME_MAP_KNOWN_BITS`. Pin the
/// same fail-closed gate on the anon arm, ordered before the flag decode.
#[test]
fn map_anon_rejects_unhonored_flag_bits_by_source() {
    let mod_src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/syscall/mod.rs"
    ))
    .expect("read syscall/mod.rs")
    .replace("\r\n", "\n");
    let start = mod_src
        .find("SYS_VSPACE_MAP_ANON =>")
        .expect("MAP_ANON arm");
    let end = mod_src[start..]
        .find("SYS_VIRTIO_SETUP_QUEUE =>")
        .map(|i| start + i)
        .expect("next arm");
    let arm = &mod_src[start..end];

    let gate = arm
        .find("map_flags & !MAP_ANON_KNOWN_BITS")
        .expect("MAP_ANON must mask map_flags against MAP_ANON_KNOWN_BITS");
    let decode = arm
        .find("map_flags & FRAME_MAP_WRITE")
        .expect("WRITE flag decode");
    assert!(
        gate < decode,
        "the known-bits rejection must precede flag decode"
    );

    // The anon mask excludes WC — accepting a cache attribute the arm can
    // never program is the same silent-drop hole one bit narrower.
    let abi_src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/syscall/abi.rs"
    ))
    .expect("read syscall/abi.rs");
    assert!(
        abi_src.contains("MAP_ANON_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC"),
        "MAP_ANON_KNOWN_BITS must be exactly WRITE|EXEC (no WC)"
    );
}
