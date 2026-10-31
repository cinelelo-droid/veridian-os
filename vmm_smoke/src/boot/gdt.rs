//! Flat GDT image for the 32-bit protected-mode entry (boot.rst
//! "32-bit Boot Protocol": "a GDT must be loaded with the descriptors
//! for selectors `__BOOT_CS(0x10)` and `__BOOT_DS(0x18)`; both
//! descriptors must be 4G flat").
//!
//! Emitted image (5 descriptors × 8 B = 40 B):
//!
//! | index | selector | descriptor                                  |
//! |-------|----------|---------------------------------------------|
//! | 0     | 0x00     | null                                        |
//! | 1     | 0x08     | null (unused slot — keeps the ABI indices)  |
//! | 2     | 0x10     | code32 flat  — exec/read, DPL 0, 4 GiB       |
//! | 3     | 0x18     | data32 flat  — read/write, DPL 0, 4 GiB      |
//! | 4     | 0x20     | 32-bit TSS — decompressor `ltr 0x20` slot |

/// Segment-descriptor byte length (an entry is one `u64`).
pub const DESC_LEN: usize = 8;
/// Entries in the emitted image — null + pad + code + data + TSS.
pub const BOOT_GDT_ENTRIES: usize = 5;
/// Emitted image size in bytes.
pub const BOOT_GDT_LEN: usize = BOOT_GDT_ENTRIES * DESC_LEN;
/// Descriptor limit (bytes the GDT covers minus one).
pub const BOOT_GDT_LIMIT: u16 = (BOOT_GDT_LEN - 1) as u16;

/// Selector the kernel enters on (`__BOOT_CS`) — GDT index 2.
pub const BOOT_CS: u16 = 0x10;
/// Selector for DS/ES/SS (`__BOOT_DS`) — GDT index 3.
pub const BOOT_DS: u16 = 0x18;

// Access-byte pieces (the descriptor's byte 5).
const ACCESS_PRESENT: u8 = 1 << 7;
const ACCESS_DPL0: u8 = 0;
const ACCESS_SEGMENT: u8 = 1 << 4; // S=1: code/data (not system)
const ACCESS_CODE: u8 = 0xA; // execute/read
const ACCESS_DATA: u8 = 0x2; // read/write

// Flags nibble (descriptor byte 6, high nibble): G=1 (4 KiB
// granularity), D/B=1 (32-bit default), L=0, AVL=0.
const FLAGS_GRAN_4K_32BIT: u8 = 0xC;

/// Encode one flat-style descriptor word: `base`, `limit` (raw
/// 20-bit field after granularity), access byte, and the flags nibble.
/// The `r30_3` pins decode the emitted words field-by-field — this is
/// the encode half of that codec.
pub const fn encode_descriptor(base: u32, limit: u32, access: u8, flags: u8) -> u64 {
    let limit = limit & 0xF_FFFF;
    (limit as u64 & 0xFFFF)
        | ((base as u64 & 0xFF_FFFF) << 16)
        | ((access as u64) << 40)
        | (((flags as u64) << 4 | (limit as u64 >> 16)) << 48)
        | ((base as u64 & 0xFF00_0000) << 32)
}

/// The code descriptor: base 0, 4 GiB (limit 0xFFFFF × 4 KiB), DPL0,
/// execute/read, 32-bit default operand, 4 KiB granularity.
pub const CODE32_FLAT: u64 = encode_descriptor(
    0,
    0xF_FFFF,
    ACCESS_PRESENT | ACCESS_DPL0 | ACCESS_SEGMENT | ACCESS_CODE,
    FLAGS_GRAN_4K_32BIT,
);

/// The data descriptor: same flat shape, read/write.
pub const DATA32_FLAT: u64 = encode_descriptor(
    0,
    0xF_FFFF,
    ACCESS_PRESENT | ACCESS_DPL0 | ACCESS_SEGMENT | ACCESS_DATA,
    FLAGS_GRAN_4K_32BIT,
);

/// The TSS slot the decompressor's `ltr 0x20` loads: a byte-granular
/// 32-bit available-TSS descriptor over the in-page TSS image at
/// `boot::consumer::TSS_GPA` (`0x9800`, the GDT frame's tail half).
/// `ltr` flips the descriptor's busy bit itself — the frame maps RW.
pub const fn tss32_descriptor(base: u32, limit: u32) -> u64 {
    encode_descriptor(base, limit, 0x89, 0)
}

/// Emit the 40-byte GDT image into `out`.
pub fn build(out: &mut [u8; BOOT_GDT_LEN]) {
    out.fill(0);
    out[2 * DESC_LEN..3 * DESC_LEN].copy_from_slice(&CODE32_FLAT.to_le_bytes());
    out[3 * DESC_LEN..4 * DESC_LEN].copy_from_slice(&DATA32_FLAT.to_le_bytes());
    out[4 * DESC_LEN..5 * DESC_LEN]
        .copy_from_slice(&tss32_descriptor(0x9800, 0x67).to_le_bytes());
}

/// The 6-byte `lgdt` pseudo-descriptor for the 32-bit entry
/// (`{u16 limit, u32 base}`) — `base` is the GDT's guest-physical
/// address (`boot::GDT_GPA` in the spec layout).
pub fn gdtr32(gdt_gpa: u32) -> [u8; 6] {
    let mut out = [0u8; 6];
    out[0..2].copy_from_slice(&BOOT_GDT_LIMIT.to_le_bytes());
    out[2..6].copy_from_slice(&gdt_gpa.to_le_bytes());
    out
}
