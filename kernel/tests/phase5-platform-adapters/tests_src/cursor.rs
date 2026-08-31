//! ByteCursor contract tests — endian, bounds, atomicity.

use crate::platform::adapters::{AdapterError, ByteCursor};

#[test]
fn read_integers_le_and_be() {
    let bytes = [
        0x01, 0x02, // u16 LE = 0x0201, BE = 0x0102
        0x03, 0x04, 0x05, 0x06, // u32
        0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, // u64
    ];

    let mut c = ByteCursor::new(&bytes);
    assert_eq!(c.read_u16_le().unwrap(), 0x0201);
    assert_eq!(c.position(), 2);

    let mut c = ByteCursor::new(&bytes);
    assert_eq!(c.read_u16_be().unwrap(), 0x0102);

    let mut c = ByteCursor::new(&bytes[2..]);
    assert_eq!(c.read_u32_le().unwrap(), 0x0605_0403);
    let mut c = ByteCursor::new(&bytes[2..]);
    assert_eq!(c.read_u32_be().unwrap(), 0x0304_0506);

    let mut c = ByteCursor::new(&bytes[6..]);
    assert_eq!(c.read_u64_le().unwrap(), 0x0E0D_0C0B_0A09_0807);
    let mut c = ByteCursor::new(&bytes[6..]);
    assert_eq!(c.read_u64_be().unwrap(), 0x0708_090A_0B0C_0D0E);
}

#[test]
fn take_skip_position_remaining() {
    let bytes = [10, 20, 30, 40, 50];
    let mut c = ByteCursor::new(&bytes);
    assert_eq!(c.position(), 0);
    assert_eq!(c.remaining(), 5);
    assert!(!c.is_empty());

    let got = c.take(2).unwrap();
    assert_eq!(got, &[10, 20]);
    assert_eq!(c.position(), 2);
    assert_eq!(c.remaining(), 3);

    c.skip(1).unwrap();
    assert_eq!(c.position(), 3);
    assert_eq!(c.read_u8().unwrap(), 40);
    assert_eq!(c.remaining(), 1);
}

#[test]
fn empty_input() {
    let mut c = ByteCursor::new(&[]);
    assert!(c.is_empty());
    assert_eq!(c.remaining(), 0);
    assert_eq!(
        c.read_u8().unwrap_err(),
        AdapterError::TruncatedInput {
            offset: 0,
            needed: 1,
            remaining: 0,
        }
    );
}

#[test]
fn truncation_reports_offset_needed_remaining() {
    let bytes = [1, 2, 3];
    let mut c = ByteCursor::new(&bytes);
    c.skip(2).unwrap();
    let err = c.take(4).unwrap_err();
    assert_eq!(
        err,
        AdapterError::TruncatedInput {
            offset: 2,
            needed: 4,
            remaining: 1,
        }
    );
    assert_eq!(c.position(), 2);
}

#[test]
fn failure_does_not_advance_position() {
    let bytes = [0xAA, 0xBB];
    let mut c = ByteCursor::new(&bytes);
    c.read_u8().unwrap();
    assert_eq!(c.position(), 1);

    assert!(c.read_u32_le().is_err());
    assert_eq!(c.position(), 1);

    assert!(c.skip(10).is_err());
    assert_eq!(c.position(), 1);

    assert!(c.take(5).is_err());
    assert_eq!(c.position(), 1);
}

#[test]
fn align_forward_and_zero_alignment() {
    let bytes = [0u8; 16];
    let mut c = ByteCursor::new(&bytes);
    c.skip(1).unwrap();
    c.align_forward(4).unwrap();
    assert_eq!(c.position(), 4);

    c.align_forward(4).unwrap();
    assert_eq!(c.position(), 4);

    assert_eq!(c.align_forward(0).unwrap_err(), AdapterError::InvalidLength);
    assert_eq!(c.position(), 4);

    // Non-power-of-two alignment is allowed.
    c.skip(1).unwrap(); // pos 5
    c.align_forward(6).unwrap();
    assert_eq!(c.position(), 6);
}

#[test]
fn host_endian_independence() {
    // Explicit byte patterns must yield the same integers on any host endian.
    let le = [0x78, 0x56, 0x34, 0x12];
    let mut c = ByteCursor::new(&le);
    assert_eq!(c.read_u32_le().unwrap(), 0x1234_5678);

    let be = [0x12, 0x34, 0x56, 0x78];
    let mut c = ByteCursor::new(&be);
    assert_eq!(c.read_u32_be().unwrap(), 0x1234_5678);
}

#[test]
fn take_nul_terminated_success() {
    let bytes = b"hello\0world\0";
    let mut c = ByteCursor::new(bytes);
    assert_eq!(c.take_nul_terminated().unwrap(), b"hello");
    assert_eq!(c.position(), 6);
    assert_eq!(c.take_nul_terminated().unwrap(), b"world");
    assert_eq!(c.position(), 12);
    assert!(c.is_empty());
}

#[test]
fn take_nul_terminated_empty_string() {
    let bytes = b"\0x";
    let mut c = ByteCursor::new(bytes);
    assert_eq!(c.take_nul_terminated().unwrap(), b"");
    assert_eq!(c.position(), 1);
}

#[test]
fn take_nul_terminated_missing_nul_does_not_advance() {
    let bytes = b"abc";
    let mut c = ByteCursor::new(bytes);
    let err = c.take_nul_terminated().unwrap_err();
    assert_eq!(err, AdapterError::UnterminatedInputString { offset: 0 });
    assert_eq!(c.position(), 0);
}

#[test]
fn take_nul_terminated_from_mid_cursor() {
    let bytes = b"xx\0yy\0";
    let mut c = ByteCursor::new(bytes);
    c.skip(2).unwrap();
    // position at first NUL of empty string after "xx"
    assert_eq!(c.take_nul_terminated().unwrap(), b"");
    assert_eq!(c.take_nul_terminated().unwrap(), b"yy");
}

#[test]
fn large_offset_representable_in_u64() {
    // Simulate a cursor position beyond 4 GiB via a small slice that only
    // checks the public u64 surface; remaining/position are u64.
    let bytes = [0u8; 8];
    let c = ByteCursor::new(&bytes);
    assert_eq!(c.position(), 0u64);
    assert_eq!(c.remaining(), 8u64);

    // u64 can represent offsets above 4 GiB even when this slice is small.
    let above_4g: u64 = 5u64 * 1024 * 1024 * 1024;
    assert!(above_4g > u32::MAX as u64);
    // Truncation still reports u64 fields.
    let mut c = ByteCursor::new(&bytes);
    let err = c.take(above_4g).unwrap_err();
    match err {
        AdapterError::TruncatedInput {
            offset,
            needed,
            remaining,
        } => {
            assert_eq!(offset, 0);
            assert_eq!(needed, above_4g);
            assert_eq!(remaining, 8);
        }
        other => panic!("unexpected: {other:?}"),
    }
}
