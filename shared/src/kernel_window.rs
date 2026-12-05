//! Physical ownership and mapping bounds for the flat kernel image.

pub const PAGE_SIZE: u64 = 4096;
pub const HUGE_PAGE_SIZE: u64 = 2 * 1024 * 1024;
pub const KERNEL_BSS_BUDGET: u64 = 96 * 1024 * 1024;
pub const IDENTITY_END: u64 = 1 << 32;
const MAX_WINDOW: u64 = 512 * HUGE_PAGE_SIZE;

#[derive(Clone, Copy, Debug)]
pub struct KernelWindow {
    bytes: u64,
}

impl KernelWindow {
    pub fn for_image(file_bytes: u64) -> Option<Self> {
        if file_bytes == 0 {
            return None;
        }
        // The flat file excludes BSS; the linker enforces the same BSS budget.
        let bytes = file_bytes
            .checked_add(KERNEL_BSS_BUDGET)?
            .checked_add(HUGE_PAGE_SIZE)?
            .checked_add(HUGE_PAGE_SIZE - 1)?
            & !(HUGE_PAGE_SIZE - 1);
        (bytes <= MAX_WINDOW).then_some(Self { bytes })
    }

    pub fn byte_len(self) -> u64 {
        self.bytes
    }

    pub fn page_count(self) -> usize {
        (self.bytes / PAGE_SIZE) as usize
    }

    pub fn huge_page_count(self) -> usize {
        (self.bytes / HUGE_PAGE_SIZE) as usize
    }

    pub fn range_at(self, base: u64) -> Option<(u64, u64)> {
        let end = base.checked_add(self.bytes)?;
        (base >= HUGE_PAGE_SIZE && base % HUGE_PAGE_SIZE == 0 && end <= IDENTITY_END)
            .then_some((base, end))
    }

    pub fn candidate_in(self, start: u64, size: u64) -> Option<u64> {
        let end = start.checked_add(size)?;
        let base =
            start.max(HUGE_PAGE_SIZE).checked_add(HUGE_PAGE_SIZE - 1)? & !(HUGE_PAGE_SIZE - 1);
        let (_, window_end) = self.range_at(base)?;
        (window_end <= end).then_some(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_file_bss_and_alignment_tail() {
        for file_bytes in [1, PAGE_SIZE - 1, HUGE_PAGE_SIZE, 9_526_128] {
            let window = KernelWindow::for_image(file_bytes).unwrap();
            assert!(window.byte_len() >= file_bytes + KERNEL_BSS_BUDGET + HUGE_PAGE_SIZE);
            assert_eq!(window.byte_len() % HUGE_PAGE_SIZE, 0);
            assert_eq!(window.page_count() as u64 * PAGE_SIZE, window.byte_len());
            assert_eq!(
                window.huge_page_count() as u64 * HUGE_PAGE_SIZE,
                window.byte_len()
            );
        }
    }

    #[test]
    fn rejects_empty_overflow_and_silently_truncated_windows() {
        assert!(KernelWindow::for_image(0).is_none());
        assert!(KernelWindow::for_image(u64::MAX).is_none());
        let limit = MAX_WINDOW - KERNEL_BSS_BUDGET - HUGE_PAGE_SIZE;
        assert_eq!(
            KernelWindow::for_image(limit).unwrap().byte_len(),
            MAX_WINDOW
        );
        assert!(KernelWindow::for_image(limit + 1).is_none());
    }

    #[test]
    fn relocated_range_reserves_the_entire_mapping() {
        let window = KernelWindow::for_image(9_526_128).unwrap();
        let base = 0x1600000;
        assert_eq!(
            window.range_at(base),
            Some((base, base + window.byte_len()))
        );
        assert!(window.range_at(base + PAGE_SIZE).is_none());
        assert!(window.range_at(0).is_none());
        assert!(window.range_at(IDENTITY_END - HUGE_PAGE_SIZE).is_none());
        assert!(window.range_at(u64::MAX - HUGE_PAGE_SIZE + 1).is_none());
    }

    #[test]
    fn candidates_must_fit_without_crossing_firmware_regions() {
        let window = KernelWindow::for_image(1).unwrap();
        let start = HUGE_PAGE_SIZE + PAGE_SIZE;
        let base = 2 * HUGE_PAGE_SIZE;
        let size = window.byte_len() + base - start;
        assert_eq!(window.candidate_in(start, size), Some(base));
        assert!(window.candidate_in(start, size - 1).is_none());
        assert!(
            window
                .candidate_in(u64::MAX - PAGE_SIZE, 2 * PAGE_SIZE)
                .is_none()
        );
        assert_eq!(
            window.candidate_in(0, window.byte_len() + HUGE_PAGE_SIZE),
            Some(HUGE_PAGE_SIZE)
        );
    }
}
