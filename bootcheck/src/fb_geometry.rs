//! Framebuffer geometry -> retype page count (SEC02-NARROW-1 step 1a).
//!
//! Pure arithmetic only: this file is compiled into the `.console_srv.text`
//! payload and is also included verbatim by the standalone host test
//! (`kernel/tests/payload-console-host`), so it must not reference any
//! bootcheck or kernel type.

/// Every pixel format the console accepts is a 32-bit word
/// (`console_to_pixel` returns `u32`): BGRX or XRGB.
pub const BYTES_PER_PIXEL: u64 = 4;
/// One retypeable IoMem object / one mapped page.
pub const PAGE_SIZE: u64 = 4096;

/// Number of 4 KiB pages the console must retype to cover the pixels it
/// addresses: `stride * height` pixels at 4 bytes each, rounded up.
///
/// `None` is a malformed geometry (zero width/height/stride, a stride
/// narrower than the visible width, or an overflow) -- the caller must
/// stop, never retype a guessed count.
#[must_use]
#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
pub fn framebuffer_pages(width: u32, height: u32, stride: u32) -> Option<usize> {
    if width == 0 || height == 0 || stride < width {
        return None;
    }
    let bytes = (stride as u64)
        .checked_mul(height as u64)?
        .checked_mul(BYTES_PER_PIXEL)?;
    let pages = bytes.checked_add(PAGE_SIZE - 1)? / PAGE_SIZE;
    if pages > usize::MAX as u64 {
        return None;
    }
    Some(pages as usize)
}

/// Number of text rows that can be drawn inside `mapped_pages` mapped
/// 4 KiB pages: a row is `stride * 4` bytes, and only whole rows are
/// drawable. Returns `0` for a malformed geometry or no mapped pages.
#[must_use]
#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
pub fn drawable_rows(height: u32, stride: u32, mapped_pages: usize) -> u32 {
    if height == 0 || stride == 0 {
        return 0;
    }
    let row_bytes = (stride as u64) * BYTES_PER_PIXEL;
    let mapped_bytes = (mapped_pages as u64).saturating_mul(PAGE_SIZE);
    let rows = mapped_bytes / row_bytes;
    if rows >= height as u64 {
        height
    } else {
        rows as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_1280x800_is_1000_pages() {
        // 1280 * 800 * 4 = 4_096_000 B = 1000 * 4096 exactly.
        assert_eq!(framebuffer_pages(1280, 800, 1280), Some(1000));
    }

    #[test]
    fn hd_1080p_is_2025_pages() {
        // 1920 * 1080 * 4 = 8_294_400 B = 2025 * 4096 exactly.
        assert_eq!(framebuffer_pages(1920, 1080, 1920), Some(2025));
    }

    #[test]
    fn padded_stride_counts_the_pitch_not_the_width() {
        // 1408 * 768 * 4 = 4_325_376 B = 1056 * 4096 exactly.
        assert_eq!(framebuffer_pages(1366, 768, 1408), Some(1056));
        assert!(framebuffer_pages(1366, 768, 1408) > framebuffer_pages(1366, 768, 1366));
    }

    #[test]
    fn rounds_up_to_whole_pages() {
        assert_eq!(framebuffer_pages(1, 1, 1), Some(1)); // 4 B
        assert_eq!(framebuffer_pages(1024, 1, 1024), Some(1)); // exactly 4096 B
        assert_eq!(framebuffer_pages(1025, 1, 1025), Some(2)); // 4100 B
    }

    #[test]
    fn two_mib_is_512_pages() {
        // The slot-21 carve observed in the field: size_bits = 21.
        assert_eq!(framebuffer_pages(512, 1024, 512), Some(512));
    }

    #[test]
    fn malformed_geometry_is_none() {
        assert_eq!(framebuffer_pages(0, 800, 1280), None);
        assert_eq!(framebuffer_pages(1280, 0, 1280), None);
        assert_eq!(framebuffer_pages(1280, 800, 0), None);
        assert_eq!(framebuffer_pages(1280, 800, 1279), None); // stride < width
    }

    #[test]
    fn overflow_is_none() {
        assert_eq!(framebuffer_pages(u32::MAX, u32::MAX, u32::MAX), None);
    }

    #[test]
    fn drawable_rows_clamps_to_the_mapped_prefix() {
        // Fully mapped 1280x800: 1000 pages hold exactly 800 rows.
        assert_eq!(drawable_rows(800, 1280, 1000), 800);
        // The observed 2 MiB carve: 512 * 4096 = 2_097_152 B / 5120 B per
        // row = 409 whole rows of the 800-row screen.
        assert_eq!(drawable_rows(800, 1280, 512), 409);
        // Never more rows than the screen.
        assert_eq!(drawable_rows(800, 1280, 4096), 800);
        // Less than one row maps to zero drawable rows, not a partial row.
        assert_eq!(drawable_rows(800, 1280, 1), 0);
        assert_eq!(drawable_rows(800, 1280, 0), 0);
        // Malformed geometry.
        assert_eq!(drawable_rows(0, 1280, 512), 0);
        assert_eq!(drawable_rows(800, 0, 512), 0);
    }
}
