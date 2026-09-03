//! Regression tests for `kernel/src/iommu/bounds.rs`.
//!
//! These tests exercise the pure arithmetic bounds validation used by
//! `IommuManager::map_iova`, `unmap_iova` and `allocate_table_block`. They must
//! fail if the production code skips overflow checks or accepts nonsensical
//! orders.

use crate::iommu_bounds::{
    allocate_table_byte_count, page_address, validate_map_range, validate_unmap_range,
    BoundsError, MAX_TABLE_ORDER,
};

const PAGE_SIZE: u64 = 4096;

#[test]
fn map_range_ok() {
    assert!(validate_map_range(0x1000, 0x2000, 0x1000, PAGE_SIZE).is_ok());
}

#[test]
fn map_range_zero_len_rejected() {
    assert_eq!(
        validate_map_range(0x1000, 0x2000, 0, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn map_range_misaligned_iova_rejected() {
    assert_eq!(
        validate_map_range(0x1001, 0x2000, 0x1000, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn map_range_misaligned_hpa_rejected() {
    assert_eq!(
        validate_map_range(0x1000, 0x2001, 0x1000, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn map_range_misaligned_len_rejected() {
    assert_eq!(
        validate_map_range(0x1000, 0x2000, 0x1001, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn map_range_iova_overflow_rejected() {
    let iova = u64::MAX - PAGE_SIZE + 1; // page-aligned wrap point
    let len = PAGE_SIZE * 2;
    assert_eq!(
        validate_map_range(iova, 0x1000, len, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn map_range_hpa_overflow_rejected() {
    let hpa = u64::MAX - PAGE_SIZE + 1;
    let len = PAGE_SIZE * 2;
    assert_eq!(
        validate_map_range(0x1000, hpa, len, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn unmap_range_iova_overflow_rejected() {
    let iova = u64::MAX - PAGE_SIZE + 1;
    let len = PAGE_SIZE * 2;
    assert_eq!(
        validate_unmap_range(iova, len, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn unmap_range_zero_len_rejected() {
    assert_eq!(
        validate_unmap_range(0x1000, 0, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}

#[test]
fn table_byte_count_small_orders_ok() {
    assert_eq!(allocate_table_byte_count(0, PAGE_SIZE), Ok(PAGE_SIZE as usize));
    assert_eq!(allocate_table_byte_count(1, PAGE_SIZE), Ok((2 * PAGE_SIZE) as usize));
    assert_eq!(allocate_table_byte_count(9, PAGE_SIZE), Ok((512 * PAGE_SIZE) as usize));
}

#[test]
fn table_byte_count_oversized_order_rejected() {
    assert_eq!(
        allocate_table_byte_count(MAX_TABLE_ORDER + 1, PAGE_SIZE),
        Err(BoundsError::AllocationTooLarge)
    );
}

#[test]
fn page_address_ok() {
    assert_eq!(page_address(0x1000, 0, PAGE_SIZE), Ok(0x1000));
    assert_eq!(page_address(0x1000, 3, PAGE_SIZE), Ok(0x1000 + 3 * PAGE_SIZE));
}

#[test]
fn page_address_wrap_rejected() {
    let base = u64::MAX - PAGE_SIZE + 1; // page-aligned, but base + PAGE_SIZE wraps
    assert_eq!(page_address(base, 1, PAGE_SIZE), Err(BoundsError::AddressOverflow));
}

#[test]
fn page_address_page_multiplication_overflow_rejected() {
    assert_eq!(
        page_address(0x1000, u64::MAX, PAGE_SIZE),
        Err(BoundsError::AddressOverflow)
    );
}
