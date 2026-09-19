//! Phase 3 — Intel VT-d (DMAR) encoder/decoder golden vectors (bit-exact).
//!
//! Pins `kernel/src/iommu/intel_encoding.rs` against the exact encodings the
//! QEMU `intel-iommu` model consumes (layouts cross-checked against QEMU
//! `intel_iommu{,_internal}.h` and Linux `drivers/iommu/intel/iommu.h`). If
//! any bit drifts, DMAR unit bring-up on q35+`-device intel-iommu` breaks;
//! these vectors make that drift a test failure instead.

use crate::intel_encoding::*;

/// CAP as QEMU composes it for a 48-bit-MGAW unit:
/// ESRTPS|DRAIN(R+W)|MAMV=18|PSI|SSLPS(34:35)|FRO=0x22|MGAW=48|SAGAW 39+48|ND=6.
const QEMU_CAP: u64 = 0x80D2_008C_222F_0606;
/// ECAP default: QI | IRO=0xF0 | PT.
const QEMU_ECAP: u64 = 0xF42;
/// ECAP with interrupt remapping: + IR | MHMV=0xF.
const QEMU_ECAP_IR: u64 = 0xF00F4A;
/// ECAP with scalable-mode reporting: + SMTS|SRS|SSTS.
const QEMU_ECAP_SM: u64 = 0x0000_4800_8000_0F42;

// --- Register offsets + GCMD/GSTS --------------------------------------------

#[test]
fn register_offsets_pin_the_dmar_map() {
    assert_eq!(VT_D_CAP_REG, 0x08);
    assert_eq!(VT_D_ECAP_REG, 0x10);
    assert_eq!(VT_D_GCMD_REG, 0x18);
    assert_eq!(VT_D_GSTS_REG, 0x1c);
    assert_eq!(VT_D_RTADDR_REG, 0x20);
    assert_eq!(VT_D_CCMD_REG, 0x28);
    assert_eq!(VT_D_FSTS_REG, 0x34);
    assert_eq!(VT_D_FECTL_REG, 0x38);
    assert_eq!(VT_D_IQH_REG, 0x80);
    assert_eq!(VT_D_IQT_REG, 0x88);
    assert_eq!(VT_D_IQA_REG, 0x90);
    assert_eq!(VT_D_ICS_REG, 0x9c);
    assert_eq!(VT_D_IECTL_REG, 0xa0);
    assert_eq!(VT_D_IRTA_REG, 0xb8);
    assert_eq!(VT_D_PQH_REG, 0xc0);
    assert_eq!(VT_D_PRS_REG, 0xdc);
    assert_eq!(VT_D_MTRRCAP_REG, 0x100);
}

#[test]
fn gcmd_gsts_bit_pairs_match() {
    assert_eq!(GCMD_TE, 1 << 31);
    assert_eq!(GCMD_SRTP, 1 << 30);
    assert_eq!(GCMD_SFL, 1 << 29);
    assert_eq!(GCMD_EAFL, 1 << 28);
    assert_eq!(GCMD_WBF, 1 << 27);
    assert_eq!(GCMD_QIE, 1 << 26);
    assert_eq!(GCMD_IRE, 1 << 25);
    assert_eq!(GCMD_SIRTP, 1 << 24);
    assert_eq!(GCMD_CFI, 1 << 23);
    // Status bits occupy the same positions.
    assert_eq!(GSTS_TES, GCMD_TE);
    assert_eq!(GSTS_RTPS, GCMD_SRTP);
    assert_eq!(GSTS_IRES, GCMD_IRE);
    assert_eq!(GSTS_IRTPS, GCMD_SIRTP);
    assert_eq!(GSTS_CFIS, GCMD_CFI);
}

#[test]
fn rtaddr_encodes_table_and_scalable_mode_bit() {
    assert_eq!(encode_rtaddr(0x1234_5000, false), 0x1234_5000);
    assert_eq!(encode_rtaddr(0x1234_5000, true), 0x1234_5400);
    // Low-12 garbage is masked out.
    assert_eq!(encode_rtaddr(0x1234_5abc, false), 0x1234_5000);
    assert_eq!(RTADDR_SMT, 1 << 10);
}

// --- CAP / ECAP extraction ----------------------------------------------------

#[test]
fn cap_extraction_matches_qemu_capability_word() {
    assert_eq!(cap_nd(QEMU_CAP), 6);
    assert_eq!(cap_did_width(QEMU_CAP), 16);
    assert_eq!(cap_did_max(QEMU_CAP), 0xffff);
    assert_eq!(cap_sagaw(QEMU_CAP), 0b00110);
    // QEMU claims 39-bit (3-level) and 48-bit (4-level) AGAW.
    assert!(!cap_sagaw_supports(QEMU_CAP, VTD_AW_30BIT));
    assert!(cap_sagaw_supports(QEMU_CAP, VTD_AW_39BIT));
    assert!(cap_sagaw_supports(QEMU_CAP, VTD_AW_48BIT));
    assert!(!cap_sagaw_supports(QEMU_CAP, VTD_AW_57BIT));
    assert!(!cap_sagaw_supports(QEMU_CAP, VTD_AW_64BIT));
    assert_eq!(cap_mgaw(QEMU_CAP), 48);
    assert!(!cap_zlr(QEMU_CAP));
    assert_eq!(cap_fro(QEMU_CAP), 0x22);
    assert_eq!(cap_frcd_offset(QEMU_CAP), 0x220);
    assert_eq!(frcd_reg_offset(QEMU_CAP, 0), 0x220);
    assert_eq!(cap_sps(QEMU_CAP), 3);
    assert!(cap_psi(QEMU_CAP));
    assert_eq!(cap_nfr(QEMU_CAP), 1);
    assert_eq!(cap_mamv(QEMU_CAP), 18);
    assert!(cap_dwd(QEMU_CAP));
    assert!(cap_drd(QEMU_CAP));
    assert!(!cap_fl1gp(QEMU_CAP));
    assert!(cap_esrtps(QEMU_CAP));
    assert!(!cap_cm(QEMU_CAP));
    // ND=0 unit -> 4-bit domain ids (16 domains).
    assert_eq!(cap_did_width(0), 4);
    assert_eq!(cap_did_max(0), 0xf);
}

#[test]
fn ecap_extraction_matches_qemu_capability_word() {
    assert!(ecap_qi(QEMU_ECAP));
    assert!(!ecap_dt(QEMU_ECAP));
    assert!(!ecap_ir(QEMU_ECAP));
    assert!(ecap_pt(QEMU_ECAP));
    assert!(!ecap_coherent(QEMU_ECAP));
    assert_eq!(ecap_iro(QEMU_ECAP), 0xF);
    // IRO=0xF -> IVA at 0xF0, IOTLB at 0xF8.
    assert_eq!(ecap_iva_reg_offset(QEMU_ECAP), 0xF0);
    assert_eq!(ecap_iotlb_reg_offset(QEMU_ECAP), 0xF8);

    assert!(ecap_ir(QEMU_ECAP_IR));
    assert_eq!(ecap_mhmv(QEMU_ECAP_IR), 0xF);
    assert!(!ecap_eim(QEMU_ECAP_IR));

    assert!(ecap_smts(QEMU_ECAP_SM));
    assert!(ecap_srs(QEMU_ECAP_SM));
    assert!(ecap_ssts(QEMU_ECAP_SM));
    assert!(!ecap_smts(QEMU_ECAP));
}

#[test]
fn decode_caps_bundles_per_unit_snapshot() {
    let caps = decode_caps(QEMU_CAP, QEMU_ECAP);
    assert_eq!(caps.did_width, 16);
    assert_eq!(caps.did_max, 0xffff);
    assert_eq!(caps.sagaw, 0b00110);
    assert_eq!(caps.mgaw, 48);
    assert!(caps.psi);
    assert_eq!(caps.fault_regs, 1);
    assert_eq!(caps.frcd_offset, 0x220);
    assert_eq!(caps.iva_offset, 0xF0);
    assert_eq!(caps.iotlb_offset, 0xF8);
    assert!(!caps.interrupt_remap);
    assert!(!caps.scalable);
    assert!(caps.passthrough);
    assert!(!caps.caching_mode);
    assert!(caps.drain_read && caps.drain_write);
}

// --- Source-id + table indexing ------------------------------------------------

#[test]
fn source_id_and_entry_offsets_are_bit_exact() {
    assert_eq!(vtd_source_id(0x08, 3, 5), 0x081D);
    assert_eq!(vtd_source_id(0xFF, 0x1F, 7), 0xFFFF);
    assert_eq!(root_entry_offset(0x81), 0x810);
    assert_eq!(context_entry_offset(3, 5), 0x1D0);
    assert_eq!(sm_context_entry_offset(3, 5), 0x3A0);
    assert_eq!(VTD_ROOT_ENTRIES, 256);
    assert_eq!(VTD_CONTEXT_ENTRY_SIZE, 16);
    assert_eq!(VTD_SM_CONTEXT_ENTRY_SIZE, 32);
}

// --- Root entries (legacy + scalable) -------------------------------------------

#[test]
fn legacy_root_entry_is_ctp_or_present() {
    let re = encode_root_entry(0x1234_5000);
    assert_eq!(re, [0x1234_5001, 0]);
    // Misaligned pointer bits are dropped.
    assert_eq!(encode_root_entry(0x1234_5abc), [0x1234_5001, 0]);
    assert!(root_entry_present(re[0]));
    assert_eq!(root_entry_ctp(re[0]), 0x1234_5000);
    assert!(!root_entry_present(0));
}

#[test]
fn scalable_root_entry_uses_both_qwords() {
    // lo covers devfn 0-127 (LP), hi covers 128-255 (UP).
    let re = encode_scalable_root_entry(Some(0xABCD_0000), Some(0x8765_4000));
    assert_eq!(re, [0xABCD_0001, 0x8765_4001]);
    assert_eq!(encode_scalable_root_entry(Some(0x1000), None), [0x1001, 0]);
    assert_eq!(encode_scalable_root_entry(None, Some(0x2000)), [0, 0x2001]);
    assert_eq!(encode_scalable_root_entry(None, None), [0, 0]);
}

// --- Context entries (legacy + scalable) -----------------------------------------

#[test]
fn legacy_context_entry_matches_production_shape() {
    // The exact shape intel_vtd.rs writes today: lo = slpt|1, hi = did<<8|aw.
    let ce = encode_context_entry(0x00AB_CDE0_0000, 0xBEEF, VTD_AW_48BIT);
    assert_eq!(ce, [0x00AB_CDE0_0001, 0x00BE_EF02]);
    // For aligned inputs this is identical to the historical literal form.
    let slpt = 0x00AB_CDE0_0000u64;
    let did = 0xBEEFu16;
    assert_eq!(ce, [slpt | 1, ((did as u64) << 8) | 2]);
    assert_eq!(context_entry_did(ce[1]), 0xBEEF);
    assert_eq!(context_entry_aw(ce[1]), 2);
    assert_eq!(context_entry_slptptr(ce[0]), 0x00AB_CDE0_0000);
}

#[test]
fn legacy_context_entry_full_form_packs_fpd_and_tt() {
    let ce = encode_context_entry_full(
        0x1000_0000,
        0x7,
        VTD_AW_39BIT,
        true,
        VTD_CE_TT_PASS_THROUGH,
    );
    // lo = slpt | P | FPD | TT(2<<2); hi = did<<8 | aw.
    assert_eq!(ce, [0x1000_000B, 0x0000_0701]);
    let ce = encode_context_entry_full(0x2000, 0x1, VTD_AW_48BIT, false, VTD_CE_TT_MULTI_LEVEL);
    assert_eq!(ce, [0x2001, 0x0000_0102]);
}

#[test]
fn aw_encodings_track_level_and_width() {
    assert_eq!(agaw_width(VTD_AW_30BIT), 30);
    assert_eq!(agaw_width(VTD_AW_48BIT), 48);
    assert_eq!(aw_to_level(VTD_AW_48BIT), 4);
    assert_eq!(level_to_aw(4), 2);
    assert_eq!(level_to_aw(1), 0); // saturates, never wraps
}

#[test]
fn scalable_context_entry_is_256_bit() {
    // val0 = PASIDDIRPTR | PDTS<<9 | flags | P; val1 = RID_PASID; val2/3 = 0.
    let ce = encode_scalable_context_entry(
        0x9ABC_0000,
        5,
        0x12345,
        VTD_SMCE_DTE | VTD_SMCE_PASIDE,
    );
    assert_eq!(ce, [0x9ABC_0A0D, 0x1_2345, 0, 0]);
    // Reserved val0 bits [8:5] and rid_pasid above 20 bits are dropped.
    let ce = encode_scalable_context_entry(0x1000, 0, 0xFF_FFFF, 0x20);
    assert_eq!(ce, [0x1001, 0xF_FFFF, 0, 0]);
}

// --- Second-level page-table entries ---------------------------------------------

#[test]
fn slpt_dir_entry_is_rw_pointer() {
    // Non-leaf entries always carry R|W so leaves decide permissions.
    assert_eq!(encode_slpt_dir_entry(0x5678_9000), 0x5678_9003);
}

#[test]
fn slpt_leaf_entry_packs_hpa_and_perms() {
    assert_eq!(encode_slpt_leaf_entry(0x1234_5000, true, true), 0x1234_5003);
    assert_eq!(encode_slpt_leaf_entry(0x1234_5000, true, false), 0x1234_5001);
    // No perms: R/W/X all clear — an invalid leaf; the address field still
    // encodes (hardware faults on the reserved/perms pattern, not on decode).
    assert_eq!(encode_slpt_leaf_entry(0x1234_5000, false, false), 0x1234_5000);
    assert_eq!(slpt_addr(0x1234_5003), 0x1234_5000);
    // Large-page leaf sets PS.
    assert_eq!(encode_slpt_large_leaf_entry(0x4000_0000, true, true), 0x4000_0083);
}

#[test]
fn slpt_index_decomposes_iova_per_level() {
    // iova with distinct 9-bit fields: PML4=0x81, PDPT=0x55, PD=0xAA, PT=0x123.
    let iova = 0x0000_4095_5552_3ABC;
    assert_eq!(slpt_index(iova, 3), 0x81);
    assert_eq!(slpt_index(iova, 2), 0x55);
    assert_eq!(slpt_index(iova, 1), 0xAA);
    assert_eq!(slpt_index(iova, 0), 0x123);
    // iova = 0 -> all indices 0.
    assert_eq!(slpt_index(0, 3), 0);
}

// --- CCMD / IOTLB / IVA invalidation ----------------------------------------------

#[test]
fn ccmd_encodings_match_granularity_encoding() {
    assert_eq!(encode_ccmd_global(), 0xA000_0000_0000_0000);
    // Domain-scoped: CIRG=2<<61 | DID[15:0].
    assert_eq!(encode_ccmd_domain(0x1234), 0xC000_0000_0000_1234);
    // Device-selective: CIRG=3<<61 | FM<<32 | SID<<16 | DID.
    assert_eq!(
        encode_ccmd_device(0x7F, 0x0829, 2),
        0xE000_0002_0829_007F
    );
    // fm and did are masked to their fields.
    assert_eq!(encode_ccmd_device(0xFFFF, 0, 0xF), 0xE000_0003_0000_FFFF);
    // CAIG decode on a readback (IAIG reported at [60:59]).
    assert_eq!(ccmd_caig(3u64 << 59), 3);
    // Match the production literals (ICC | 1<<61).
    assert_eq!(encode_ccmd_global(), CCMD_ICC | CCMD_GLOBAL);
}

#[test]
fn iotlb_encodings_match_granularity_encoding() {
    assert_eq!(encode_iotlb_global(), 0x9000_0000_0000_0000);
    // Domain-scoped with CAP-required drains: IVT|2<<60|DR(49)|DW(48)|DID<<32.
    assert_eq!(
        encode_iotlb_domain(0x1234, true, true),
        0xA003_1234_0000_0000
    );
    assert_eq!(
        encode_iotlb_domain(0x1234, false, false),
        0xA000_1234_0000_0000
    );
    // Page-selective (PSI): IVT|3<<60|DID<<32; IVA register is written first.
    assert_eq!(
        encode_iotlb_page(0x1234, false, false),
        0xB000_1234_0000_0000
    );
    assert_eq!(
        encode_iotlb_page(0x1234, true, true),
        0xB003_1234_0000_0000
    );
    assert_eq!(iotlb_iaig(3u64 << 56), 3);
    assert_eq!(encode_iotlb_global(), IOTLB_IVT | IOTLB_GLOBAL);
}

#[test]
fn iva_register_packs_addr_am_ih() {
    assert_eq!(encode_iva(0xCAFE_B000, 0, false), 0xCAFE_B000);
    assert_eq!(encode_iva(0xCAFE_B000, 7, true), 0xCAFE_B047);
    // Sub-page bits dropped; AM masked to 6 bits.
    assert_eq!(encode_iva(0xCAFE_BFFF, 0xFF, false), 0xCAFE_B03F);
}

// --- IRTA / IRTE / remappable MSI ---------------------------------------------------

#[test]
fn irta_packs_table_size_and_eime() {
    assert_eq!(encode_irta(0x1234_5000, 9, false), 0x1234_5009);
    assert_eq!(encode_irta(0x1234_5000, 9, true), 0x1234_5809);
    // S encodes 2^(S+1) entries.
    assert_eq!(irta_entry_count(0), 2);
    assert_eq!(irta_entry_count(9), 1024);
    assert_eq!(irta_entry_count(10), 2048);
    assert_eq!(irta_size_field(2), 0);
    assert_eq!(irta_size_field(1024), 9);
}

#[test]
fn irte_fixed_form_is_bit_exact() {
    // P | vec<<16 | dest<<32 ; hi = SID | SVT(ALL)<<18 | SQ(FULL)<<16.
    let irte = encode_irte_fixed(0x0810, 0x40, 0xFF);
    assert_eq!(irte, [0x0000_00FF_0040_0001, 0x0000_0000_0004_0810]);
}

#[test]
fn irte_full_form_packs_every_field() {
    let irte = encode_irte(
        0x99,
        0xDEAD_BEEF,
        IRTE_DLM_NMI,
        true,  // level-triggered
        true,  // logical destination
        true,  // redirection hint
        true,  // posted
        0xABCD,
        IRTE_SVT_BUS,
        IRTE_SQ_IGN_2_3,
    );
    assert_eq!(irte, [0xDEAD_BEEF_0099_809D, 0x0000_0000_000A_ABCD]);
    // Reserved lo bits [14:12] and [31:24] stay clear.
    assert_eq!(irte[0] & 0xFF00_7000, 0);
    // Reserved hi bits [63:20] stay clear.
    assert_eq!(irte[1] & !0xF_FFFF, 0);
}

#[test]
fn remappable_msi_address_uses_fee_head_and_split_index() {
    // 0xFEE head | int_mode=remap | index_l = index[14:0]<<5.
    assert_eq!(encode_remappable_msi_address(0x1234, false), 0xFEE2_4690);
    // index bit 15 -> index_h (bit2); SHV bit3.
    assert_eq!(encode_remappable_msi_address(0x8000, true), 0xFEE0_001C);
    assert_eq!(VTD_IR_MSI_DATA, 0);
}

// --- FRCD fault-record decode + FSTS ------------------------------------------------

#[test]
fn frcd_decode_extracts_every_field() {
    // Record: F|T|AT=1|PV=0x12345|FR=6(read)|PP|SID=0x0803; FI=0xCAFE_B000.
    let lo = 0x0000_0000_CAFE_B000;
    let hi = 0xD123_4506_8000_0803;
    let rec = decode_frcd(lo, hi);
    assert!(rec.present);
    assert!(rec.read_type);
    assert_eq!(rec.address_type, 1);
    assert_eq!(rec.reason, VTD_FR_READ);
    assert!(rec.pasid_present);
    assert_eq!(rec.pasid, 0x12345);
    assert_eq!(rec.source_id, 0x0803);
    assert_eq!(rec.fault_iova, 0xCAFE_B000);
    // Not an IR fault: IR index field is part of the IOVA and reads 0.
    assert_eq!(rec.ir_index, 0);
}

#[test]
fn frcd_decode_ir_fault_carries_index_in_lo() {
    let lo = 0x1234_0000_0000_0000; // IR_IDX=0x1234
    let hi = FRCD_F | ((VTD_FR_IR_ENTRY_P as u64) << 32);
    let rec = decode_frcd(lo, hi);
    assert!(rec.present);
    assert_eq!(rec.reason, VTD_FR_IR_ENTRY_P);
    assert_eq!(rec.ir_index, 0x1234);
    // FI overlaps the IR-IDX field for IR faults; callers ignore FI there.
    assert_eq!(rec.fault_iova, lo & !0xFFF);
}

#[test]
fn frcd_clear_and_fsts_index() {
    assert_eq!(encode_frcd_release(), 1 << 63);
    // FSTS: PFO|PPF set, FRI=0x1A.
    assert_eq!(fsts_fri(FSTS_PFO | FSTS_PPF | (0x1A << 8)), 0x1A);
    assert_eq!(fsts_fri(0), 0);
    // A zeroed record decodes as not-present.
    assert!(!decode_frcd(0, 0).present);
}
