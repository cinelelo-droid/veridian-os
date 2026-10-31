//! bzImage setup-header parser — the byte reader over the checked-in
//! Alpine `linux-virt` 6.6.14 image at `kernel/payloads/linux/bzImage`.
//!
//! Field offsets per `Documentation/arch/x86/boot.rst` (protocol 2.15
//! table) / `arch/x86/include/uapi/asm/bootparam.h` `struct
//! setup_header`. Total over `&[u8]`: every accessor is a bounds-safe
//! read, `parse` is the only validity check. No allocation, no IO —
//! callers stage the bytes (initramfs/ESP per BOOT-SPEC §3) and hand
//! the slice in.
//!
//! Verified against the merged payload (H-class `r30_3` pins):
//! `setup_sects=29`, `version=0x020f`, `code32_start=0x100000`,
//! `xloadflags=0x3b`, `loadflags=0x01` (LOADED_HIGH).

/// File offset of the setup header (`struct setup_header` start).
pub const HDR_START: usize = 0x01F1;

// ── setup-header field offsets (boot.rst field table) ────────────────
pub const SETUP_SECTS_OFF: usize = 0x01F1;
pub const ROOT_FLAGS_OFF: usize = 0x01F2;
pub const SYSSIZE_OFF: usize = 0x01F4;
pub const RAM_SIZE_OFF: usize = 0x01F8;
pub const VID_MODE_OFF: usize = 0x01FA;
pub const ROOT_DEV_OFF: usize = 0x01FC;
pub const BOOT_FLAG_OFF: usize = 0x01FE;
pub const JUMP_OFF: usize = 0x0200;
pub const HEADER_MAGIC_OFF: usize = 0x0202;
pub const VERSION_OFF: usize = 0x0206;
pub const REALMODE_SWTCH_OFF: usize = 0x0208;
pub const START_SYS_SEG_OFF: usize = 0x020C;
pub const KERNEL_VERSION_OFF: usize = 0x020E;
pub const TYPE_OF_LOADER_OFF: usize = 0x0210;
pub const LOADFLAGS_OFF: usize = 0x0211;
pub const SETUP_MOVE_SIZE_OFF: usize = 0x0212;
pub const CODE32_START_OFF: usize = 0x0214;
pub const RAMDISK_IMAGE_OFF: usize = 0x0218;
pub const RAMDISK_SIZE_OFF: usize = 0x021C;
pub const BOOTSECT_KLUDGE_OFF: usize = 0x0220;
pub const HEAP_END_PTR_OFF: usize = 0x0224;
pub const EXT_LOADER_VER_OFF: usize = 0x0226;
pub const EXT_LOADER_TYPE_OFF: usize = 0x0227;
pub const CMD_LINE_PTR_OFF: usize = 0x0228;
pub const INITRD_ADDR_MAX_OFF: usize = 0x022C;
pub const KERNEL_ALIGNMENT_OFF: usize = 0x0230;
pub const RELOCATABLE_KERNEL_OFF: usize = 0x0234;
pub const MIN_ALIGNMENT_OFF: usize = 0x0235;
pub const XLOADFLAGS_OFF: usize = 0x0236;
pub const CMDLINE_SIZE_OFF: usize = 0x0238;
pub const HARDWARE_SUBARCH_OFF: usize = 0x023C;
pub const HARDWARE_SUBARCH_DATA_OFF: usize = 0x0240;
pub const PAYLOAD_OFFSET_OFF: usize = 0x0248;
pub const PAYLOAD_LENGTH_OFF: usize = 0x024C;
pub const SETUP_DATA_OFF: usize = 0x0250;
pub const PREF_ADDRESS_OFF: usize = 0x0258;
pub const INIT_SIZE_OFF: usize = 0x0260;
pub const HANDOVER_OFFSET_OFF: usize = 0x0264;
pub const KERNEL_INFO_OFFSET_OFF: usize = 0x0268;
/// Last field of the 2.15 header — any image we accept carries it.
pub const HDR_MIN_END: usize = KERNEL_INFO_OFFSET_OFF + 4;

/// `boot_flag` value (0x1FE).
pub const BOOT_FLAG_MAGIC: u16 = 0xAA55;
/// `header` value "HdrS" (0x202), little-endian as stored.
pub const HDRS_MAGIC: u32 = 0x5372_6448;
/// Lowest protocol we will boot — the accessors read fixed 2.15
/// offsets, so an image below 2.15 is refused rather than read past
/// its own header extent (30-rev N7).
pub const PROTOCOL_MIN: u16 = 0x020F;

// ── loadflags bits (0x211) ───────────────────────────────────────────
pub const LOADED_HIGH: u8 = 1 << 0;
pub const QUIET_FLAG: u8 = 1 << 5;
pub const KEEP_SEGMENTS: u8 = 1 << 6;
pub const CAN_USE_HEAP: u8 = 1 << 7;

// ── xloadflags bits (0x236, bootparam.h) ─────────────────────────────
pub const XLF_KERNEL_64: u16 = 1 << 0;
pub const XLF_CAN_BE_LOADED_ABOVE_4G: u16 = 1 << 1;
pub const XLF_EFI_HANDOVER_32: u16 = 1 << 2;
pub const XLF_EFI_HANDOVER_64: u16 = 1 << 3;
pub const XLF_EFI_KEXEC: u16 = 1 << 4;
pub const XLF_5LEVEL: u16 = 1 << 5;
pub const XLF_5LEVEL_ENABLED: u16 = 1 << 6;

/// Parse failure — every refusal is typed, never silent (EN-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BzError {
    /// File shorter than the smallest header we will read.
    Truncated { need: usize, len: usize },
    /// `boot_flag` != 0xAA55 — not a boot sector we recognise.
    BadBootFlag(u16),
    /// `header` != "HdrS" — not a protocol ≥ 2.00 image.
    BadHeaderMagic(u32),
    /// Protocol < 2.15 — unsupported (the accessors read fixed 2.15
    /// offsets).
    ProtocolTooOld(u16),
    /// `(setup_sects + 1) * 512` runs past EOF — the protected-mode
    /// kernel would be empty/absent.
    SetupOverrunsFile { setup_end: usize, len: usize },
}

fn r16(image: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([image[off], image[off + 1]])
}

fn r32(image: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([
        image[off],
        image[off + 1],
        image[off + 2],
        image[off + 3],
    ])
}

fn r64(image: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        image[off],
        image[off + 1],
        image[off + 2],
        image[off + 3],
        image[off + 4],
        image[off + 5],
        image[off + 6],
        image[off + 7],
    ])
}

/// A validated bzImage — `parse` guarantees the bounds, so accessors
/// never fail.
pub struct BzImage<'a> {
    image: &'a [u8],
    /// One-past-end of the setup header in `boot_params` coordinates:
    /// `0x0202 + image[0x0201]` (boot.rst — the jump displacement names
    /// the header end).
    hdr_end: usize,
    /// File offset where the protected-mode kernel starts:
    /// `(setup_sects + 1) * 512`.
    protected_off: usize,
}

impl<'a> BzImage<'a> {
    /// Validate the image: minimum length for the 2.15 header, the two
    /// magics, protocol ≥ 2.15, and the setup region inside the file.
    pub fn parse(image: &'a [u8]) -> Result<Self, BzError> {
        let len = image.len();
        if len < HDR_MIN_END {
            return Err(BzError::Truncated {
                need: HDR_MIN_END,
                len,
            });
        }
        let boot_flag = r16(image, BOOT_FLAG_OFF);
        if boot_flag != BOOT_FLAG_MAGIC {
            return Err(BzError::BadBootFlag(boot_flag));
        }
        let magic = r32(image, HEADER_MAGIC_OFF);
        if magic != HDRS_MAGIC {
            return Err(BzError::BadHeaderMagic(magic));
        }
        let version = r16(image, VERSION_OFF);
        if version < PROTOCOL_MIN {
            return Err(BzError::ProtocolTooOld(version));
        }
        // boot.rst: "the end of setup header can be calculated as
        // 0x0202 + byte value at offset 0x0201" — the second byte of
        // the `jump` instruction.
        let hdr_end = 0x0202 + image[JUMP_OFF + 1] as usize;
        if hdr_end > len {
            return Err(BzError::Truncated { need: hdr_end, len });
        }
        let setup_sects = image[SETUP_SECTS_OFF] as usize;
        // A zero setup_sects means 4 (back-compat note (1), boot.rst).
        let setup_end = (if setup_sects == 0 { 4 } else { setup_sects } + 1) * 512;
        if setup_end > len {
            return Err(BzError::SetupOverrunsFile {
                setup_end,
                len,
            });
        }
        Ok(BzImage {
            image,
            hdr_end,
            protected_off: setup_end,
        })
    }

    /// W4 (KI-2): validate the boot-protocol header from a *prefix* of
    /// the file — the consumer's contract hands it file page 0 (every
    /// header field lives in `[0x1F1, hdr_end)`, and `hdr_end < 4 KiB`
    /// on every image since protocol 2.15) plus the member's true
    /// length for the setup-overrun bound. `protected_kernel()` is a
    /// stub against a prefix shorter than `protected_off` — the staged
    /// member bytes carry that image instead.
    pub fn parse_prefix(prefix: &'a [u8], file_len: u64) -> Result<Self, BzError> {
        let len = prefix.len();
        if len < HDR_MIN_END {
            return Err(BzError::Truncated {
                need: HDR_MIN_END,
                len,
            });
        }
        let boot_flag = r16(prefix, BOOT_FLAG_OFF);
        if boot_flag != BOOT_FLAG_MAGIC {
            return Err(BzError::BadBootFlag(boot_flag));
        }
        let magic = r32(prefix, HEADER_MAGIC_OFF);
        if magic != HDRS_MAGIC {
            return Err(BzError::BadHeaderMagic(magic));
        }
        let version = r16(prefix, VERSION_OFF);
        if version < PROTOCOL_MIN {
            return Err(BzError::ProtocolTooOld(version));
        }
        let hdr_end = 0x0202 + prefix[JUMP_OFF + 1] as usize;
        if hdr_end > len {
            return Err(BzError::Truncated { need: hdr_end, len });
        }
        let setup_sects = prefix[SETUP_SECTS_OFF] as usize;
        let setup_end = (if setup_sects == 0 { 4 } else { setup_sects } + 1) * 512;
        if setup_end as u64 > file_len {
            return Err(BzError::SetupOverrunsFile {
                setup_end,
                len: file_len as usize,
            });
        }
        Ok(BzImage {
            image: prefix,
            hdr_end,
            protected_off: setup_end,
        })
    }

    /// The setup-header bytes to copy into `boot_params.hdr` — the file
    /// region `[0x1F1, hdr_end)` lands verbatim at zero-page `0x1F1`.
    pub fn setup_header_bytes(&self) -> &'a [u8] {
        &self.image[HDR_START..self.hdr_end]
    }

    /// The protected-mode kernel image — the bytes the loader places at
    /// `code32_start` (0x100000 on a bzImage). Empty when `self` was
    /// built by `parse_prefix` on a prefix shorter than `protected_off`.
    pub fn protected_kernel(&self) -> &'a [u8] {
        if self.image.len() <= self.protected_off {
            return &[];
        }
        &self.image[self.protected_off..]
    }

    /// File offset of the protected-mode kernel (`(setup_sects+1)*512`).
    pub fn protected_offset(&self) -> usize {
        self.protected_off
    }

    // ── field accessors (boot.rst offsets) ───────────────────────────
    pub fn setup_sects(&self) -> u8 {
        self.image[SETUP_SECTS_OFF]
    }
    pub fn root_flags(&self) -> u16 {
        r16(self.image, ROOT_FLAGS_OFF)
    }
    pub fn syssize(&self) -> u32 {
        r32(self.image, SYSSIZE_OFF)
    }
    pub fn vid_mode(&self) -> u16 {
        r16(self.image, VID_MODE_OFF)
    }
    pub fn root_dev(&self) -> u16 {
        r16(self.image, ROOT_DEV_OFF)
    }
    pub fn version(&self) -> u16 {
        r16(self.image, VERSION_OFF)
    }
    pub fn kernel_version(&self) -> u16 {
        r16(self.image, KERNEL_VERSION_OFF)
    }
    pub fn type_of_loader(&self) -> u8 {
        self.image[TYPE_OF_LOADER_OFF]
    }
    pub fn loadflags(&self) -> u8 {
        self.image[LOADFLAGS_OFF]
    }
    pub fn setup_move_size(&self) -> u16 {
        r16(self.image, SETUP_MOVE_SIZE_OFF)
    }
    pub fn code32_start(&self) -> u32 {
        r32(self.image, CODE32_START_OFF)
    }
    pub fn ramdisk_image(&self) -> u32 {
        r32(self.image, RAMDISK_IMAGE_OFF)
    }
    pub fn ramdisk_size(&self) -> u32 {
        r32(self.image, RAMDISK_SIZE_OFF)
    }
    pub fn heap_end_ptr(&self) -> u16 {
        r16(self.image, HEAP_END_PTR_OFF)
    }
    pub fn cmd_line_ptr(&self) -> u32 {
        r32(self.image, CMD_LINE_PTR_OFF)
    }
    pub fn initrd_addr_max(&self) -> u32 {
        r32(self.image, INITRD_ADDR_MAX_OFF)
    }
    pub fn kernel_alignment(&self) -> u32 {
        r32(self.image, KERNEL_ALIGNMENT_OFF)
    }
    pub fn relocatable_kernel(&self) -> u8 {
        self.image[RELOCATABLE_KERNEL_OFF]
    }
    pub fn min_alignment(&self) -> u8 {
        self.image[MIN_ALIGNMENT_OFF]
    }
    pub fn xloadflags(&self) -> u16 {
        r16(self.image, XLOADFLAGS_OFF)
    }
    pub fn cmdline_size(&self) -> u32 {
        r32(self.image, CMDLINE_SIZE_OFF)
    }
    pub fn hardware_subarch(&self) -> u32 {
        r32(self.image, HARDWARE_SUBARCH_OFF)
    }
    pub fn hardware_subarch_data(&self) -> u64 {
        r64(self.image, HARDWARE_SUBARCH_DATA_OFF)
    }
    pub fn payload_offset(&self) -> u32 {
        r32(self.image, PAYLOAD_OFFSET_OFF)
    }
    pub fn payload_length(&self) -> u32 {
        r32(self.image, PAYLOAD_LENGTH_OFF)
    }
    pub fn setup_data(&self) -> u64 {
        r64(self.image, SETUP_DATA_OFF)
    }
    pub fn pref_address(&self) -> u64 {
        r64(self.image, PREF_ADDRESS_OFF)
    }
    pub fn init_size(&self) -> u32 {
        r32(self.image, INIT_SIZE_OFF)
    }
    pub fn handover_offset(&self) -> u32 {
        r32(self.image, HANDOVER_OFFSET_OFF)
    }
    pub fn kernel_info_offset(&self) -> u32 {
        r32(self.image, KERNEL_INFO_OFFSET_OFF)
    }
}
