//! Phase 3 — AMD-Vi DTE/PTE/command golden encoding vectors (bit-exact).
//!
//! These pin the pure encoders in `kernel/src/iommu/amd_encoding.rs` against
//! the exact encodings the QEMU `amd-iommu` model consumes. If any bit drifts,
//! the hardware round-trip on q35+`-device amd-iommu` would silently break;
//! these vectors make that drift a compile/test failure instead.

use crate::amd_encoding::{
    dte_for_domain, encode_blocked_dte, encode_completion_wait, encode_control_enable,
    encode_invalidate_iommu_pages, encode_page_dir_entry, encode_page_leaf_entry,
    encode_translating_dte, DteDomainState,
    AMD_DTE_TRANSLATION_VALID, AMD_DTE_VALID, AMD_PT_PRESENT,
};

// --- DTE (256-bit) ----------------------------------------------------------

#[test]
fn blocked_dte_is_valid_only_and_never_passthrough() {
    // V=1, TV=0: a device faults on DMA (fail-closed), never passes through
    // (a zeroed table with V=0 would mean passthrough).
    assert_eq!(encode_blocked_dte(), [0x1, 0, 0, 0]);
    assert_eq!(encode_blocked_dte()[0] & AMD_DTE_VALID, AMD_DTE_VALID);
    assert_eq!(encode_blocked_dte()[0] & AMD_DTE_TRANSLATION_VALID, 0);
}

#[test]
fn translating_dte_quad0_is_bit_exact() {
    // V=1 | TV=1 | Mode=4<<9 | root | PermRead(bit61) | PermWrite(bit62).
    let dte = encode_translating_dte(0x00FE5_7000, 7, true, true);
    assert_eq!(dte[0], 0x6000_0000_0FE5_7803);
    assert_eq!(dte[1], 7); // DomainID
    assert_eq!(dte[2], 0);
    assert_eq!(dte[3], 0);
}

#[test]
fn translating_dte_read_only_sets_only_read_perm() {
    let dte = encode_translating_dte(0x00FE5_7000, 1, true, false);
    assert_eq!(dte[0], 0x2000_0000_0FE5_7803);
    assert_eq!(dte[1], 1);
}

#[test]
fn translating_dte_masks_root_to_51_12() {
    // A root with low-12 garbage must be masked before encoding.
    let dte = encode_translating_dte(0x00FE5_7ABC, 3, true, true);
    assert_eq!(dte[0] & 0xFFF, 0x803); // V|TV|Mode(4<<9) with low bits cleared
    assert_eq!(dte[0] & 0x000F_FFFF_FFFF_F000, 0x00FE5_7000);
}

// --- Page-table entries -----------------------------------------------------

#[test]
fn page_dir_entry_is_bit_exact_with_next_level_field() {
    // Present | NextLevel=3<<9 | next | PermRead | PermWrite.
    let entry = encode_page_dir_entry(0x00FE5_8000, 3);
    assert_eq!(entry, 0x6000_0000_0FE5_8601);
    assert_eq!(entry & AMD_PT_PRESENT, AMD_PT_PRESENT);
    assert_eq!((entry >> 9) & 0x7, 3);
}

#[test]
fn page_leaf_entry_rw_is_bit_exact() {
    // Present | NextLevel=0 | hpa | PermRead | PermWrite.
    let entry = encode_page_leaf_entry(0x00FE5_6000, true, true);
    assert_eq!(entry, 0x6000_0000_0FE5_6001);
    assert_eq!((entry >> 9) & 0x7, 0); // leaf
}

#[test]
fn page_leaf_entry_read_only_omits_write_perm() {
    let entry = encode_page_leaf_entry(0x00FE5_6000, true, false);
    assert_eq!(entry, 0x2000_0000_0FE5_6001);
}

#[test]
fn page_leaf_entry_no_perms_stays_present_but_unmappable() {
    let entry = encode_page_leaf_entry(0x00FE5_6000, false, false);
    assert_eq!(entry, 0x00FE5_6001);
}

// --- Command-buffer commands -------------------------------------------------

#[test]
fn completion_wait_command_is_bit_exact() {
    // opcode=0x01<<60 | store_addr(bits[51:3]) | S=1 ; data word.
    let cmd = encode_completion_wait(0x00FE5_8FF8, 0x5A5A_0000);
    assert_eq!(cmd, [0x1000_0000_0FE5_8FF9, 0x5A5A_0000]);
    assert_eq!((cmd[0] >> 60) & 0xF, 0x01);
    assert_eq!(cmd[0] & 1, 1); // S=1
}

#[test]
fn invalidate_iommu_pages_command_is_bit_exact() {
    // opcode=0x03<<60 | domain_id<<32 ; addr=all-pages | S=1.
    let cmd = encode_invalidate_iommu_pages(0);
    assert_eq!(cmd, [0x3000_0000_0000_0000, 0x000F_FFFF_FFFF_F001]);
    assert_eq!((cmd[0] >> 60) & 0xF, 0x03);
}

// --- Control register + fail-closed DTE selection ---------------------------

#[test]
fn control_enable_is_iommu_eventlog_cmdbuf() {
    // IommuEn(bit0) | EvtLogEn(bit2) | CmdBufEn(bit12).
    assert_eq!(encode_control_enable(), 0x1005);
}

#[test]
fn dte_selection_is_fail_closed_without_authority() {
    let blocked = encode_blocked_dte();
    // Blocked / ReadOnlyProbe / authority-less GuestCandidate => blocked.
    assert_eq!(
        dte_for_domain(DteDomainState::Blocked, true, 0x1000, 1),
        blocked
    );
    assert_eq!(
        dte_for_domain(DteDomainState::ReadOnlyProbe, true, 0x1000, 1),
        blocked
    );
    assert_eq!(
        dte_for_domain(DteDomainState::GuestCandidate, false, 0x1000, 1),
        blocked
    );
    // Only an authority-bound GuestCandidate may obtain a translating DTE.
    let translating = dte_for_domain(DteDomainState::GuestCandidate, true, 0x1000, 1);
    assert_ne!(translating, blocked);
    assert_eq!(translating, encode_translating_dte(0x1000, 1, true, true));
    assert_eq!(translating[0] & AMD_DTE_TRANSLATION_VALID, AMD_DTE_TRANSLATION_VALID);
}
