//! Allocation-free decimal formatting for `no_std` userland paths that
//! must emit a number where no allocator is available — most importantly
//! the `#[alloc_error_handler]`, which runs *because* allocation failed.
//!
//! Kept in its own module (not inside `allocator.rs`) so the host-side
//! invariant harness can `#[path]`-mount this file directly: `allocator.rs`
//! carries `#[global_allocator]`/`#[alloc_error_handler]` attributes that
//! cannot be duplicated into a host test binary.

/// Write `value` as decimal ASCII into `buf` and return it as `&str`.
/// `buf` must be 20 bytes (`u64::MAX` needs exactly 20 digits); the
/// digits sit at the tail of the buffer so the returned slice is the
/// shortest correct representation (no leading zeros).
pub fn u64_to_dec(value: u64, buf: &mut [u8; 20]) -> &str {
    let mut v = value;
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    // The bytes written above are all `b'0'..=b'9'` — valid UTF-8.
    unsafe { core::str::from_utf8_unchecked(&buf[i..]) }
}
