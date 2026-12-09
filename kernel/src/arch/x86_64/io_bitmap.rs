//! Cached TCB I/O ranges rendered into the x86 TSS deny bitmap.
//!
//! A set bit denies access. Replacements start by denying every port so a
//! removed range cannot survive in the live bitmap. `(0, 0)` remains the
//! existing empty-slot sentinel; a range starting at zero with a nonzero end
//! can still authorize port zero.

pub const BITMAP_BYTES: usize = 8192;
pub const RANGE_SLOTS: usize = 4;

pub fn replace(bitmap: &mut [u8; BITMAP_BYTES], ranges: &[(u16, u16); RANGE_SLOTS]) {
    bitmap.fill(0xff);
    for &(start, end) in ranges {
        if start > end || end == 0 {
            continue;
        }
        let first = start as usize / 8;
        let last = end as usize / 8;
        for (byte, value) in bitmap.iter_mut().enumerate().take(last + 1).skip(first) {
            let low = if byte == first { start as usize % 8 } else { 0 };
            let high = if byte == last { end as usize % 8 } else { 7 };
            let mask = (((1u16 << (high - low + 1)) - 1) << low) as u8;
            *value &= !mask;
        }
    }
}
