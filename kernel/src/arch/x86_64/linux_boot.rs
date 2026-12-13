//! Pure driver-domain Linux boot payload validation (Lane 4).
//!
//! Dependency-free bzImage/initramfs header checks shared by the VMX guest
//! path (`vmx.rs`) — reused verbatim by the SVM guest path (`svm.rs`) via
//! `prepare_real_linux_guest_for_backend`, with errors wrapped transparently
//! as `SvmError::LinuxPrep` — and the r01a-host harness (included by `#[path]`).
//! Also owns the single `InitReached` serial-marker vocabulary (see
//! `LINUX_INIT_MARKERS`): both backends classify a flushed UART line through
//! `linux_line_is_init_reached` instead of defining their own marker bytes.
//! Also owns the single embedded-payload selection (env names, default
//! repo paths, and the relocation-aware RAM-fit bound shared with
//! guest preparation; blockers B1/B3): `kernel/build.rs` includes this
//! module verbatim, so build-time selection and the runtime vocabulary
//! cannot drift. No hardware access: safe to unit-test on the host.

/// Validation failures. Mirrors the `VmxError::{InvalidBzImage,
/// InvalidLinuxPayload}` payloads used at the VMX boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxBootError {
    InvalidBzImage(&'static str),
    InvalidLinuxPayload(&'static str),
}

pub const BZ_SETUP_SECTS_OFF: usize = 0x01f1;
pub const BZ_BOOT_FLAG_OFF: usize = 0x01fe;
pub const BZ_HEADER_MAGIC_OFF: usize = 0x0202;
pub const BZ_VERSION_OFF: usize = 0x0206;
pub const BZ_LOADFLAGS_OFF: usize = 0x0211;
pub const BZ_CODE32_START_OFF: usize = 0x0214;
pub const BZ_KERNEL_ALIGNMENT_OFF: usize = 0x0230;
pub const BZ_PAYLOAD_OFFSET_OFF: usize = 0x0248;
pub const BZ_PAYLOAD_LENGTH_OFF: usize = 0x024c;
pub const BZ_PREF_ADDRESS_OFF: usize = 0x0258;
pub const BZ_INIT_SIZE_OFF: usize = 0x0260;
/// Zero-page setup-header offsets the boot-params writer populates
/// (boot protocol `struct setup_header`): the legacy initrd fields
/// and the command-line pointer exist since protocol 2.00 (the
/// `parse` floor), `cmdline_size` since 2.06 (see
/// [`BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE`]).
pub const BZ_RAMDISK_IMAGE_OFF: usize = 0x0218;
pub const BZ_RAMDISK_SIZE_OFF: usize = 0x021c;
pub const BZ_CMD_LINE_PTR_OFF: usize = 0x0228;
pub const BZ_CMDLINE_SIZE_OFF: usize = 0x0238;
pub const BZ_MIN_HEADER_SIZE: usize = 0x0218;
pub const BZ_DEFAULT_SETUP_SECTS: usize = 4;

/// Lowest boot protocol whose header carries the `kernel_alignment`
/// field at [`BZ_KERNEL_ALIGNMENT_OFF`]. Older protocols have no such
/// field; the parsed value is then reported as 0 (absent).
pub const BZ_MIN_PROTOCOL_WITH_KERNEL_ALIGNMENT: u16 = 0x0205;

/// Lowest boot protocol whose header carries the `payload_offset` /
/// `payload_length` fields (offsets above; boot protocol 2.08).
/// Older protocols have no such fields; the parsed values are then
/// reported as 0 (absent) and the payload range is not checked
/// (blocker B3).
pub const BZ_MIN_PROTOCOL_WITH_PAYLOAD: u16 = 0x0208;

/// Lowest boot protocol whose header carries the `pref_address` /
/// `init_size` fields (offsets above; boot protocol 2.10). Older
/// protocols report 0 for both (absent) (blocker B3).
pub const BZ_MIN_PROTOCOL_WITH_PREF_INIT: u16 = 0x020a;

/// Lowest boot protocol whose header carries the `cmdline_size`
/// field at [`BZ_CMDLINE_SIZE_OFF`] (boot protocol 2.06). The
/// boot-params writer presents a command line on every guest, so a
/// protocol below this cannot carry the size field the writer must
/// publish and is refused fail-closed instead of writing reserved
/// space (blocker B3).
pub const BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE: u16 = 0x0206;
pub const INITRAMFS_NEWC_MAGIC: &[u8] = b"070701";
pub const INITRAMFS_TRAILER: &[u8] = b"TRAILER!!!";
pub const MOCK_BZIMAGE_SETUP_SECTS: usize = 4;
pub const MOCK_BZIMAGE_PROTECTED_OFFSET: usize = (MOCK_BZIMAGE_SETUP_SECTS + 1) * 512;
/// The mock's `code32_start` names its first protected-mode byte, so
/// the header passes the same `code32_start` sanity as a real image
/// (the VMX path overwrites the boot-params field with the kernel GPA
/// regardless; see `vmx.rs` `write_linux_boot_params`).
pub const MOCK_BZIMAGE_CODE32_START: u32 = MOCK_BZIMAGE_PROTECTED_OFFSET as u32;
/// Power-of-two load alignment carried by the mock header (protocol
/// 0x020f, so the field is present and must validate).
pub const MOCK_BZIMAGE_KERNEL_ALIGNMENT: u32 = 0x1000;
/// In-range payload window carried by the mock header (protocol
/// 0x020f, so the fields are present and must validate): a 256-byte
/// stub prefix, then 1024 payload bytes, inside the mock's
/// 1536-byte protected area (blocker B3).
pub const MOCK_BZIMAGE_PAYLOAD_OFFSET: u32 = 256;
pub const MOCK_BZIMAGE_PAYLOAD_LENGTH: u32 = 1024;
/// Preferred load address / initial-memory footprint carried by the
/// mock header (protocol >= 0x020a): the fixed guest kernel GPA and
/// a one-page footprint. Fictional but in-range (blocker B3).
pub const MOCK_BZIMAGE_PREF_ADDRESS: u64 = 0x0100_0000;
pub const MOCK_BZIMAGE_INIT_SIZE: u32 = 0x1000;
pub const MOCK_BZIMAGE: [u8; 4096] = {
    let mut image = [0u8; 4096];
    image[BZ_SETUP_SECTS_OFF] = MOCK_BZIMAGE_SETUP_SECTS as u8;
    image[BZ_BOOT_FLAG_OFF] = 0x55;
    image[BZ_BOOT_FLAG_OFF + 1] = 0xaa;
    image[BZ_HEADER_MAGIC_OFF] = b'H';
    image[BZ_HEADER_MAGIC_OFF + 1] = b'd';
    image[BZ_HEADER_MAGIC_OFF + 2] = b'r';
    image[BZ_HEADER_MAGIC_OFF + 3] = b'S';
    image[BZ_VERSION_OFF] = 0x0f;
    image[BZ_VERSION_OFF + 1] = 0x02;
    image[BZ_LOADFLAGS_OFF] = 0x01;
    let code32 = MOCK_BZIMAGE_CODE32_START.to_le_bytes();
    image[BZ_CODE32_START_OFF] = code32[0];
    image[BZ_CODE32_START_OFF + 1] = code32[1];
    image[BZ_CODE32_START_OFF + 2] = code32[2];
    image[BZ_CODE32_START_OFF + 3] = code32[3];
    let alignment = MOCK_BZIMAGE_KERNEL_ALIGNMENT.to_le_bytes();
    image[BZ_KERNEL_ALIGNMENT_OFF] = alignment[0];
    image[BZ_KERNEL_ALIGNMENT_OFF + 1] = alignment[1];
    image[BZ_KERNEL_ALIGNMENT_OFF + 2] = alignment[2];
    image[BZ_KERNEL_ALIGNMENT_OFF + 3] = alignment[3];
    let payload_offset = MOCK_BZIMAGE_PAYLOAD_OFFSET.to_le_bytes();
    image[BZ_PAYLOAD_OFFSET_OFF] = payload_offset[0];
    image[BZ_PAYLOAD_OFFSET_OFF + 1] = payload_offset[1];
    image[BZ_PAYLOAD_OFFSET_OFF + 2] = payload_offset[2];
    image[BZ_PAYLOAD_OFFSET_OFF + 3] = payload_offset[3];
    let payload_length = MOCK_BZIMAGE_PAYLOAD_LENGTH.to_le_bytes();
    image[BZ_PAYLOAD_LENGTH_OFF] = payload_length[0];
    image[BZ_PAYLOAD_LENGTH_OFF + 1] = payload_length[1];
    image[BZ_PAYLOAD_LENGTH_OFF + 2] = payload_length[2];
    image[BZ_PAYLOAD_LENGTH_OFF + 3] = payload_length[3];
    let pref_address = MOCK_BZIMAGE_PREF_ADDRESS.to_le_bytes();
    image[BZ_PREF_ADDRESS_OFF] = pref_address[0];
    image[BZ_PREF_ADDRESS_OFF + 1] = pref_address[1];
    image[BZ_PREF_ADDRESS_OFF + 2] = pref_address[2];
    image[BZ_PREF_ADDRESS_OFF + 3] = pref_address[3];
    image[BZ_PREF_ADDRESS_OFF + 4] = pref_address[4];
    image[BZ_PREF_ADDRESS_OFF + 5] = pref_address[5];
    image[BZ_PREF_ADDRESS_OFF + 6] = pref_address[6];
    image[BZ_PREF_ADDRESS_OFF + 7] = pref_address[7];
    let init_size = MOCK_BZIMAGE_INIT_SIZE.to_le_bytes();
    image[BZ_INIT_SIZE_OFF] = init_size[0];
    image[BZ_INIT_SIZE_OFF + 1] = init_size[1];
    image[BZ_INIT_SIZE_OFF + 2] = init_size[2];
    image[BZ_INIT_SIZE_OFF + 3] = init_size[3];
    image[MOCK_BZIMAGE_PROTECTED_OFFSET] = 0xf4;
    image
};

/// Kernel-emitted marker: the Linux kernel prints this line immediately
/// before exec'ing `/init` as PID 1.
pub const LINUX_INIT_KERNEL_MARKER: &[u8] = b"Run /init as init process";

/// Guest-emitted marker: the payload contract
/// (`docs/phase-11_5-linux-guest-payload.md`) requires the initramfs
/// `/init` to echo this exact string to the serial console.
pub const LINUX_INIT_GUEST_MARKER: &[u8] = b"VeridianOS Linux guest init reached";

/// The complete `InitReached` serial-marker vocabulary — the single
/// definition both backends (VMX, SVM) and docs agree on (blocker B9).
/// Either marker on a flushed UART line sets `LinuxGuestResult::InitReached`.
pub const LINUX_INIT_MARKERS: &[&[u8]] = &[LINUX_INIT_KERNEL_MARKER, LINUX_INIT_GUEST_MARKER];

/// True when a flushed UART line contains any `InitReached` marker.
/// Line-based like the backend detectors: a marker split across flushes
/// or longer than the UART line buffer is still missed (blocker B6).
pub fn linux_line_is_init_reached(line: &[u8]) -> bool {
    LINUX_INIT_MARKERS
        .iter()
        .any(|marker| slice_contains(line, marker))
}

pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

#[derive(Debug, Clone, Copy)]
pub enum LinuxPayloadSource {
    Mock,
    Embedded,
}

#[derive(Debug, Clone, Copy)]
pub struct LinuxPayload {
    pub source: LinuxPayloadSource,
    pub bz_image: &'static [u8],
    pub initramfs: Option<&'static [u8]>,
}

impl LinuxPayload {
    pub fn mock() -> Self {
        Self {
            source: LinuxPayloadSource::Mock,
            bz_image: &MOCK_BZIMAGE,
            initramfs: None,
        }
    }

    #[allow(dead_code)]
    pub fn embedded(bz_image: &'static [u8], initramfs: Option<&'static [u8]>) -> Self {
        Self {
            source: LinuxPayloadSource::Embedded,
            bz_image,
            initramfs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BzImageHeader {
    pub setup_sects: usize,
    pub protocol_version: u16,
    pub loadflags: u8,
    pub code32_start: u32,
    /// `kernel_alignment` field value, or 0 when the boot protocol
    /// predates the field (< [`BZ_MIN_PROTOCOL_WITH_KERNEL_ALIGNMENT`]).
    pub kernel_alignment: u32,
    /// `payload_offset` field value (offset from the start of the
    /// protected-mode code to the compressed kernel payload), or 0
    /// when the boot protocol predates the field (< 0x0208).
    pub payload_offset: u32,
    /// `payload_length` field value (length of the compressed kernel
    /// payload), or 0 when the field is absent (< 0x0208).
    pub payload_length: u32,
    /// `pref_address` field value (preferred load address), or 0
    /// when the boot protocol predates the field (< 0x020a).
    pub pref_address: u64,
    /// `init_size` field value (contiguous memory the kernel needs
    /// from its runtime start address during initialization), or 0
    /// when the field is absent (< 0x020a). A present zero means
    /// "unspecified" and is accepted.
    pub init_size: u32,
    /// `cmd_line_ptr` field value (offset [`BZ_CMD_LINE_PTR_OFF`],
    /// present since boot protocol 2.00): a physical address in
    /// loaded memory naming an external command-line string a
    /// bootloader places there at load time — not a file offset
    /// into this image (see [`linux_payload_cmdline`]). Zero when
    /// the header slice does not contain the field (only reachable
    /// for pre-0x0205 protocols at the minimum header size, where
    /// `parse` reads no field past the alignment gate either).
    pub cmd_line_ptr: u32,
    /// `cmdline_size` field value (offset [`BZ_CMDLINE_SIZE_OFF`],
    /// present since boot protocol 2.06): the declared command-line
    /// buffer capacity, or 0 when the field is absent (< 2.06). A
    /// capacity is not a string carried in the image: the repo
    /// payload declares 2047 (`COMMAND_LINE_SIZE - 1`) with
    /// `cmd_line_ptr == 0` and no command-line bytes in the file.
    pub cmdline_size: u32,
    pub protected_mode_offset: usize,
    pub protected_mode_size: usize,
}

impl BzImageHeader {
    pub fn parse(image: &[u8]) -> Result<Self, LinuxBootError> {
        if image.len() < BZ_MIN_HEADER_SIZE {
            return Err(LinuxBootError::InvalidBzImage("header too small"));
        }
        if read_u16(image, BZ_BOOT_FLAG_OFF) != 0xaa55 {
            return Err(LinuxBootError::InvalidBzImage("missing boot flag"));
        }
        if &image[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4] != b"HdrS" {
            return Err(LinuxBootError::InvalidBzImage("missing setup header magic"));
        }

        let protocol_version = read_u16(image, BZ_VERSION_OFF);
        if protocol_version < 0x0200 {
            return Err(LinuxBootError::InvalidBzImage("unsupported boot protocol"));
        }

        // `kernel_alignment` exists only from protocol 0x0205 on. A
        // header claiming that protocol must actually contain the
        // field (bounds-checked, typed refusal, never a panic); when
        // present it must be a nonzero power of two. Older protocols
        // report 0 (absent) and skip both checks.
        let kernel_alignment = if protocol_version >= BZ_MIN_PROTOCOL_WITH_KERNEL_ALIGNMENT {
            if image.len() < BZ_KERNEL_ALIGNMENT_OFF + 4 {
                return Err(LinuxBootError::InvalidBzImage("header too small"));
            }
            let alignment = read_u32(image, BZ_KERNEL_ALIGNMENT_OFF);
            if alignment == 0 || !alignment.is_power_of_two() {
                return Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"));
            }
            alignment
        } else {
            0
        };

        // `cmdline_size` exists only from protocol 0x0206 on: a
        // header claiming that protocol must contain the field
        // (bounds-checked, typed refusal, never a panic); older
        // protocols report 0 (absent). `cmd_line_ptr` exists since
        // 2.00 (the parse floor): read it when the slice actually
        // contains it, and report 0 (absent) for a minimum-size
        // pre-0x0205 header that legitimately ends before it —
        // the same slice shape the alignment gate above skips.
        let cmdline_size = if protocol_version >= BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE {
            if image.len() < BZ_CMDLINE_SIZE_OFF + 4 {
                return Err(LinuxBootError::InvalidBzImage("header too small"));
            }
            read_u32(image, BZ_CMDLINE_SIZE_OFF)
        } else {
            0
        };
        let cmd_line_ptr = if image.len() >= BZ_CMD_LINE_PTR_OFF + 4 {
            read_u32(image, BZ_CMD_LINE_PTR_OFF)
        } else {
            0
        };

        // `payload_offset`/`payload_length` exist only from protocol
        // 0x0208 on, `pref_address`/`init_size` only from 0x020a on.
        // A header claiming those protocols must actually contain
        // the fields (bounds-checked here, typed refusal, never a
        // panic); older protocols report 0 (absent) and skip the
        // range checks below. The range arithmetic itself runs after
        // the protected-mode offset is known (blocker B3).
        let (payload_offset, payload_length) = if protocol_version >= BZ_MIN_PROTOCOL_WITH_PAYLOAD
        {
            if image.len() < BZ_PAYLOAD_LENGTH_OFF + 4 {
                return Err(LinuxBootError::InvalidBzImage("header too small"));
            }
            (
                read_u32(image, BZ_PAYLOAD_OFFSET_OFF),
                read_u32(image, BZ_PAYLOAD_LENGTH_OFF),
            )
        } else {
            (0, 0)
        };
        let (pref_address, init_size) = if protocol_version >= BZ_MIN_PROTOCOL_WITH_PREF_INIT {
            if image.len() < BZ_INIT_SIZE_OFF + 4 {
                return Err(LinuxBootError::InvalidBzImage("header too small"));
            }
            (
                read_u64(image, BZ_PREF_ADDRESS_OFF),
                read_u32(image, BZ_INIT_SIZE_OFF),
            )
        } else {
            (0, 0)
        };
        // A present nonzero `init_size` must not wrap the preferred
        // runtime span past the top of the address space. Zero means
        // "unspecified" and is accepted as-is.
        if init_size != 0 && pref_address.checked_add(u64::from(init_size)).is_none() {
            return Err(LinuxBootError::InvalidBzImage(
                "init_size overflows pref_address",
            ));
        }

        let setup_sects = match image[BZ_SETUP_SECTS_OFF] as usize {
            0 => BZ_DEFAULT_SETUP_SECTS,
            value => value,
        };
        let protected_mode_offset = (setup_sects + 1) * 512;
        if protected_mode_offset >= image.len() {
            return Err(LinuxBootError::InvalidBzImage(
                "missing protected-mode payload",
            ));
        }

        let code32_start = read_u32(image, BZ_CODE32_START_OFF);
        if code32_start == 0 {
            return Err(LinuxBootError::InvalidBzImage("code32_start is zero"));
        }
        // Fail-closed sanity against the payload actually supplied: a
        // `code32_start` at or beyond the end of the image cannot name
        // a byte of this payload. (Guest preparation enters at the
        // kernel GPA regardless; this guards the header vocabulary,
        // it does not select the entry point — blocker B3.)
        if u64::from(code32_start) >= image.len() as u64 {
            return Err(LinuxBootError::InvalidBzImage("code32_start beyond image"));
        }

        let protected_mode_size = image.len() - protected_mode_offset;

        // Payload range (blocker B3): when the protocol carries the
        // fields, the compressed payload must name a nonempty range
        // wholly inside the protected-mode payload actually
        // supplied. Checked u32 arithmetic: a wrapping end is refused
        // as an overflow, never silently truncated back into range.
        // A zero offset would place the payload where the entry stub
        // must live, and a zero length names no payload at all; both
        // are refused fail-closed. Pre-0x0208 protocols have no
        // fields to check (reported 0 above) and skip this gate.
        if protocol_version >= BZ_MIN_PROTOCOL_WITH_PAYLOAD {
            if payload_offset == 0 {
                return Err(LinuxBootError::InvalidBzImage("payload_offset is zero"));
            }
            if payload_length == 0 {
                return Err(LinuxBootError::InvalidBzImage("payload_length is zero"));
            }
            let payload_end = payload_offset.checked_add(payload_length).ok_or(
                LinuxBootError::InvalidBzImage("payload range overflows image"),
            )?;
            if u64::from(payload_end) > protected_mode_size as u64 {
                return Err(LinuxBootError::InvalidBzImage("payload beyond image"));
            }
        }

        Ok(Self {
            setup_sects,
            protocol_version,
            loadflags: image[BZ_LOADFLAGS_OFF],
            code32_start,
            kernel_alignment,
            payload_offset,
            payload_length,
            pref_address,
            init_size,
            cmd_line_ptr,
            cmdline_size,
            protected_mode_offset,
            protected_mode_size,
        })
    }
}

/// Load GPA honoring `kernel_alignment` by relocation (blocker B3).
///
/// Guest preparation loads the protected payload and enters at the
/// GPA this function chooses (`vmx.rs` `build_prepared_linux_guest`,
/// shared by the SVM path): the fixed base
/// [`LINUX_GUEST_KERNEL_GPA`] aligned up to the header's
/// `kernel_alignment`, i.e. `align_up(base, alignment)`. An absent
/// alignment (0, boot protocol < 0x0205) names nothing to honor, so
/// legacy protocols load at the base GPA unchanged. `parse` already
/// guarantees a present alignment is a nonzero power of two; a
/// non-power-of-two value handed in directly (bypassing `parse`) is
/// refused with the same typed error `parse` uses.
///
/// Relocation is refused — typed `InvalidBzImage`, before VM-entry
/// on both backends — only when the relocated load no longer fits
/// guest RAM: `aligned_gpa + span > LINUX_GUEST_RAM_END`, where the
/// span is the larger of the protected-mode bytes actually loaded
/// at the GPA and the header's `init_size` runtime footprint from
/// the load address (a zero `init_size` means unspecified, so the
/// loaded bytes alone bound the span). The RAM end is the bound the
/// VMX layout already enforces (`LINUX_GUEST_RAM_SIZE`: `GuestMemory`
/// `total_size`, `contains_range` end <= total). An end exactly at
/// the RAM end fits. A relocated kernel that would have overlapped
/// the fixed initramfs GPA is instead accommodated by placing the
/// initramfs after the kernel span (see
/// [`linux_guest_initramfs_load_gpa`]).
pub fn linux_guest_kernel_load_gpa(header: &BzImageHeader) -> Result<u64, LinuxBootError> {
    let alignment = header.kernel_alignment;
    if alignment != 0 && !alignment.is_power_of_two() {
        return Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"));
    }
    let aligned_gpa = if alignment == 0 {
        LINUX_GUEST_KERNEL_GPA
    } else {
        let mask = u64::from(alignment) - 1;
        LINUX_GUEST_KERNEL_GPA
            .checked_add(mask)
            .map(|value| value & !mask)
            .ok_or(LinuxBootError::InvalidBzImage(
                "kernel_alignment load address exceeds guest RAM",
            ))?
    };
    let span = linux_guest_kernel_span(header);
    let end = aligned_gpa.checked_add(span).ok_or(LinuxBootError::InvalidBzImage(
        "kernel_alignment load address exceeds guest RAM",
    ))?;
    if end > LINUX_GUEST_RAM_END {
        return Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM",
        ));
    }
    Ok(aligned_gpa)
}

/// Guest-entry relocation gate (blocker B3): the chosen load GPA
/// from [`linux_guest_kernel_load_gpa`] fits guest RAM. Kept under
/// the Wave-8 name so `kernel/build.rs` reuses the same shared gate
/// verbatim at build time (it validates the header only, and the
/// header carries everything this check needs).
pub fn validate_linux_guest_entry_alignment(
    header: &BzImageHeader,
) -> Result<(), LinuxBootError> {
    linux_guest_kernel_load_gpa(header)?;
    Ok(())
}

/// Kernel runtime span from its load GPA (blocker B3): the larger of
/// the protected-mode bytes actually loaded at the GPA and the
/// header's `init_size` runtime footprint (a zero `init_size` means
/// unspecified, so the loaded bytes alone bound the span). Shared by
/// the load-GPA RAM-end check and the initramfs placement below, so
/// both agree on where the kernel ends.
fn linux_guest_kernel_span(header: &BzImageHeader) -> u64 {
    core::cmp::max(
        header.protected_mode_size as u64,
        u64::from(header.init_size),
    )
}

/// Initramfs load GPA after the kernel span (blocker B3).
///
/// Guest preparation loads the initramfs at the GPA this function
/// chooses (`vmx.rs` `build_prepared_linux_guest`, shared by the SVM
/// path) and publishes it in the boot-params `ramdisk_image` field
/// through the layout: the end of the kernel runtime span
/// ([`linux_guest_kernel_span`] past `kernel_gpa`) aligned up to
/// [`LINUX_GUEST_INITRAMFS_ALIGN`], but never below the fixed base
/// [`LINUX_GUEST_INITRAMFS_GPA`] — so payloads whose kernel fits
/// under the base keep the historical fixed GPA, and only a kernel
/// relocated (by `kernel_alignment`) into or over the base moves
/// the initramfs up past it. Placement after the full runtime span
/// (not just the loaded protected bytes) keeps the initramfs clear
/// of the `init_size` footprint the kernel initializes into.
///
/// Refused — typed `InvalidLinuxPayload`, before VM-entry on both
/// backends — only when the chosen GPA plus `initramfs_len` exceeds
/// guest RAM end ([`LINUX_GUEST_RAM_END`]); an end exactly at RAM
/// end fits. Arithmetic overflow on the way there (a hand-built
/// `kernel_gpa` near the top of the address space) refuses with
/// the same typed error. An empty initramfs names nothing to place
/// and refuses as empty. The VMX layout check still refuses
/// overlap with the genuinely fixed ranges (boot params, cmdline,
/// stack) using this GPA.
pub fn linux_guest_initramfs_load_gpa(
    header: &BzImageHeader,
    kernel_gpa: u64,
    initramfs_len: u64,
) -> Result<u64, LinuxBootError> {
    if initramfs_len == 0 {
        return Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"));
    }
    let kernel_end = kernel_gpa
        .checked_add(linux_guest_kernel_span(header))
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM",
        ))?;
    let mask = LINUX_GUEST_INITRAMFS_ALIGN - 1;
    let after_kernel = kernel_end
        .checked_add(mask)
        .map(|value| value & !mask)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM",
        ))?;
    let gpa = core::cmp::max(after_kernel, LINUX_GUEST_INITRAMFS_GPA);
    let end = gpa
        .checked_add(initramfs_len)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM",
        ))?;
    if end > LINUX_GUEST_RAM_END {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM",
        ));
    }
    Ok(gpa)
}

fn write_u32_le(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Guest addresses the boot-params writer publishes in the zero
/// page: the loaded command line and, when the payload carries
/// one, the loaded initramfs. `cmdline_len` includes the
/// terminating NUL the kernel command line requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinuxBootParamsFields {
    pub cmdline_gpa: u64,
    pub cmdline_len: u64,
    pub initramfs_gpa: Option<u64>,
    pub initramfs_len: u64,
}

/// Populate the boot-params fields guest preparation owns
/// (blocker B3): `ramdisk_image` / `ramdisk_size` from the actual
/// initramfs GPA + length (zeroed when the payload carries no
/// initramfs, so no stale image bytes survive as a phantom
/// initrd), `cmd_line_ptr` / `cmdline_size` consistent with the
/// loaded command line, and the header `init_size` copied from
/// the parsed bzImage header. The legacy ramdisk fields and
/// `cmd_line_ptr` exist since boot protocol 2.00 (the `parse`
/// floor); `cmdline_size` (2.06) and `init_size` (2.10) are
/// gated the same way `parse` gates reading them
/// ([`BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE`],
/// [`BZ_MIN_PROTOCOL_WITH_PREF_INIT`]): a protocol too old to
/// carry a field this writer publishes is refused fail-closed
/// with a typed error — checked before any byte is written, so
/// a refusal never leaves a half-populated page — instead of
/// writing into reserved space an older kernel does not have.
/// Values that do not fit the 32-bit protocol fields are refused
/// the same way. Only the five fields above are written; the
/// setup-header copy, loader/loadflags/code32_start/heap fields,
/// and the e820 table stay with the VMX writer.
pub fn populate_linux_boot_params_fields(
    page: &mut [u8],
    header: &BzImageHeader,
    fields: &LinuxBootParamsFields,
) -> Result<(), LinuxBootError> {
    if page.len() < BZ_INIT_SIZE_OFF + 4 {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "boot params page too small",
        ));
    }
    if header.protocol_version < BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE {
        return Err(LinuxBootError::InvalidBzImage(
            "boot protocol too old for cmdline_size",
        ));
    }
    if header.protocol_version < BZ_MIN_PROTOCOL_WITH_PREF_INIT {
        return Err(LinuxBootError::InvalidBzImage(
            "boot protocol too old for init_size",
        ));
    }
    if fields.cmdline_len == 0 {
        return Err(LinuxBootError::InvalidLinuxPayload("cmdline is empty"));
    }
    if fields.cmdline_gpa > u64::from(u32::MAX) {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "cmdline GPA exceeds boot protocol",
        ));
    }
    if fields.cmdline_len > u64::from(u32::MAX) {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "cmdline size exceeds boot protocol",
        ));
    }
    if let Some(initramfs_gpa) = fields.initramfs_gpa {
        if initramfs_gpa > u64::from(u32::MAX) {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs GPA exceeds boot protocol",
            ));
        }
        if fields.initramfs_len == 0 {
            return Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"));
        }
        if fields.initramfs_len > u64::from(u32::MAX) {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs size exceeds boot protocol",
            ));
        }
    }

    write_u32_le(
        page,
        BZ_RAMDISK_IMAGE_OFF,
        fields.initramfs_gpa.unwrap_or(0) as u32,
    );
    write_u32_le(
        page,
        BZ_RAMDISK_SIZE_OFF,
        if fields.initramfs_gpa.is_some() {
            fields.initramfs_len as u32
        } else {
            0
        },
    );
    write_u32_le(page, BZ_CMD_LINE_PTR_OFF, fields.cmdline_gpa as u32);
    write_u32_le(page, BZ_CMDLINE_SIZE_OFF, fields.cmdline_len as u32);
    write_u32_le(page, BZ_INIT_SIZE_OFF, header.init_size);
    Ok(())
}

/// Byte length of the guest command-line window: the VMX layout
/// loads the selected command line at its fixed cmdline GPA inside
/// a single page (`vmx.rs` `LINUX_CMDLINE_GPA`), so the selected
/// bytes — terminating NUL included — must fit one page.
pub const LINUX_GUEST_CMDLINE_WINDOW_LEN: usize = 4096;

/// Command-line bytes carried by a bzImage header: none that a
/// loader can read out of the image file (Wave-13 investigation).
///
/// The setup header has no inline command-line string field: it
/// carries only `cmd_line_ptr` (since protocol 2.00) and
/// `cmdline_size` (since 2.06, a declared buffer capacity — the
/// repo payload's 2047 is `COMMAND_LINE_SIZE - 1`, not the length
/// of a string in the file). `cmd_line_ptr` is a physical address
/// in loaded memory at which a bootloader places the string at
/// load time, not a file offset, and `payload_offset` /
/// `payload_length` name the compressed kernel payload (a gzip
/// stream in the repo payload), not a command-line blob. So:
///
/// - `cmd_line_ptr == 0` (the repo payload and the mock): the
///   image carries no command-line bytes — `Ok(None)`, and the
///   caller falls back to its fixed command line.
/// - `cmd_line_ptr != 0` in an embedded file: a physical address
///   this loader never loads the setup segment at, so there are
///   no file bytes it could name without inventing a load-address
///   convention. Refused fail-closed with a typed error instead
///   of dereferencing the address against the image or silently
///   substituting a different command line.
pub fn linux_payload_cmdline<'a>(
    header: &BzImageHeader,
) -> Result<Option<&'a [u8]>, LinuxBootError> {
    if header.cmd_line_ptr == 0 {
        return Ok(None);
    }
    Err(LinuxBootError::InvalidBzImage(
        "payload cmd_line_ptr is not a file offset",
    ))
}

/// Select the command line guest preparation loads into guest RAM
/// (Wave-13): payload-carried bytes when the payload provides
/// them, otherwise the caller's fixed fallback. Payload bytes are
/// validated before the bounded copy into guest RAM the caller
/// performs: a present but empty string (`""` or a lone NUL)
/// counts as absent and selects the fallback, while a present
/// string that exceeds the cmdline window
/// ([`LINUX_GUEST_CMDLINE_WINDOW_LEN`], terminating NUL included),
/// is not NUL-terminated, carries an interior NUL, or is not
/// UTF-8 is refused typed — never silently replaced by the
/// fallback. The fallback itself is returned unvalidated; its
/// owner validates it (the VMX writer keeps its fixed-cmdline
/// shape check).
pub fn linux_guest_cmdline<'a>(
    payload_cmdline: Option<&'a [u8]>,
    fallback: &'a [u8],
) -> Result<&'a [u8], LinuxBootError> {
    let Some(bytes) = payload_cmdline else {
        return Ok(fallback);
    };
    if bytes.is_empty() || bytes == b"\0" {
        return Ok(fallback);
    }
    if bytes.len() > LINUX_GUEST_CMDLINE_WINDOW_LEN {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline exceeds cmdline window",
        ));
    }
    if bytes[bytes.len() - 1] != 0 {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline is not NUL terminated",
        ));
    }
    if bytes[..bytes.len() - 1].contains(&0) {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline has interior NUL",
        ));
    }
    if core::str::from_utf8(&bytes[..bytes.len() - 1]).is_err() {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline is not UTF-8",
        ));
    }
    Ok(bytes)
}

/// Start of the legacy BIOS ROM scan window a non-EFI kernel searches
/// for the ACPI RSDP (`0xE0000`–`0xFFFFF`, 16-byte steps). This VMX
/// boot path has no EFI firmware and the boot-params writer publishes
/// no RSDP pointer, so the BIOS-area scan is the only channel by
/// which the guest can consume an RSDP at all (blocker B3).
pub const LINUX_GUEST_BIOS_WINDOW_START: u64 = 0x000E_0000;
/// End (exclusive) of the BIOS ROM scan window; also the end of the
/// e820 reserved region the VMX writer publishes over the
/// boot-params/cmdline area (`vmx.rs` `write_linux_boot_params`).
pub const LINUX_GUEST_BIOS_WINDOW_END: u64 = 0x0010_0000;
/// GPA the guest RSDP is loaded at: the first 16-byte-aligned address
/// of the BIOS scan window. It sits above every fixed low range (the
/// boot-params page ends at `0x0009_1000`, a maximum-length cmdline
/// at `0x0009_8000` ends at `0x0009_9000`, the stack page ends at its
/// top `0x0008_0000`) and below the kernel load floor
/// [`LINUX_GUEST_KERNEL_GPA`] (16 MiB), with the initramfs floor
/// [`LINUX_GUEST_INITRAMFS_GPA`] (64 MiB) higher still — see
/// [`validate_linux_guest_rsdp_placement`].
pub const LINUX_GUEST_RSDP_GPA: u64 = LINUX_GUEST_BIOS_WINDOW_START;
/// Byte length of the revision-2 RSDP built by
/// [`build_linux_guest_rsdp`]: 20 bytes of ACPI 1.0 fields plus the
/// 2.0 extension (`Length`, XSDT address, extended checksum,
/// reserved), 36 bytes total.
pub const LINUX_GUEST_RSDP_LEN: usize = 36;
/// RSDP signature field: the 8 bytes `RSD PTR `, trailing space
/// included.
pub const LINUX_RSDP_SIGNATURE: &[u8; 8] = b"RSD PTR ";
/// Placeholder OEMID in the 6-byte RSDP field, naming this builder.
/// A machine-description identity only; no OEM tables exist behind
/// the RSDP (blocker B3).
pub const LINUX_RSDP_OEMID: &[u8; 6] = b"VERIDN";
/// RSDP revision: 2 (ACPI 2.0 layout, extended fields present).
pub const LINUX_RSDP_REVISION: u8 = 2;
/// GPA the guest RSDT is loaded at: the first 16-byte-aligned slot
/// after the RSDP (`0xE0000` + 36 rounded up to 16, i.e. `0xE0030`),
/// still inside the BIOS scan window. It sits above every fixed low
/// range and below the kernel load floor, exactly like the RSDP —
/// see [`validate_linux_guest_rsdt_placement`].
pub const LINUX_GUEST_RSDT_GPA: u64 = LINUX_GUEST_RSDP_GPA + 48;
/// Byte length of the RSDT built by [`build_linux_guest_rsdt`]: the
/// 36-byte ACPI table header plus two 4-byte entry addresses (the
/// FADT, entry[0], and the MADT, entry[1]).
pub const LINUX_GUEST_RSDT_LEN: usize = 44;
/// RSDT signature field: the 4 bytes `RSDT`.
pub const LINUX_RSDT_SIGNATURE: &[u8; 4] = b"RSDT";
/// RSDT header revision: 1 (the value the in-tree ACPI table
/// builders stamp; the in-tree SDT parser records it unchecked).
pub const LINUX_RSDT_REVISION: u8 = 1;
/// Placeholder OEM table ID in the 8-byte RSDT header field, naming
/// this builder. A placeholder only; no OEM tables exist in the RSDT.
pub const LINUX_RSDT_OEM_TABLE_ID: &[u8; 8] = b"VERIDN  ";
/// Creator ID stamped in the RSDT header, naming this builder.
pub const LINUX_RSDT_CREATOR_ID: &[u8; 4] = b"VERD";
/// Shared ACPI PM timer block base I/O port (blocker B3). Both guest
/// backends service this block: SVM initializes its PM stub base from
/// it, VMX admits the stamped timer register below, and the guest
/// FADT ([`build_linux_guest_fadt`]) stamps it. One source, so the
/// advertised address and the serviced ports cannot drift apart per
/// backend.
pub const LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT: u16 = 0xc100;
/// I/O port of the PM timer register itself: block base + 8, the
/// offset the SVM stub has always used for its increment-per-read
/// timer (`svm.rs` `handle_acpi_pm_io`, offsets 8..=11). The FADT
/// stamps this register port; both backends service the 4-byte
/// register at `TIMER_PORT..=TIMER_PORT + 3` with identical read
/// semantics (24-bit counter, incremented by one per read, byte,
/// word, and dword extracts).
pub const LINUX_GUEST_ACPI_PM_TIMER_PORT: u16 = LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT + 8;
/// Last port of the shared PM timer register (`TIMER_PORT + 3`), so
/// backend match arms can name the inclusive range without an
/// expression pattern bound.
pub const LINUX_GUEST_ACPI_PM_TIMER_PORT_LAST: u16 = LINUX_GUEST_ACPI_PM_TIMER_PORT + 3;
/// GPA the guest FADT is loaded at: the first 16-byte-aligned slot
/// after the RSDT (`0xE0030` + 40 rounded up to 16, i.e. `0xE0060`),
/// still inside the BIOS scan window — see
/// [`validate_linux_guest_fadt_placement`].
pub const LINUX_GUEST_FADT_GPA: u64 = LINUX_GUEST_RSDT_GPA + 48;
/// Byte length of the FADT built by [`build_linux_guest_fadt`]:
/// exactly the parser's `X_PM_TMR_BLK` floor (`fadt.rs`
/// `FADT_MIN_LEN_X_PM`, GAS at offset 208 + 12).
pub const LINUX_GUEST_FADT_LEN: usize = 220;
/// FADT signature field: the 4 bytes `FACP`.
pub const LINUX_FADT_SIGNATURE: &[u8; 4] = b"FACP";
/// FADT header revision stamped by [`build_linux_guest_fadt`]: 2
/// (the GAS extension fields are present). The in-tree parser
/// refuses only revision 0.
pub const LINUX_FADT_REVISION: u8 = 2;
/// GPA the guest MADT is loaded at: the first 16-byte-aligned slot
/// after the FADT (`0xE0060` + 220 rounded up to 16, i.e. `0xE0140`),
/// still inside the BIOS scan window — see
/// [`validate_linux_guest_madt_placement`].
pub const LINUX_GUEST_MADT_GPA: u64 = LINUX_GUEST_FADT_GPA + 224;
/// Byte length of the MADT built by [`build_linux_guest_madt`]: the
/// 44-byte MADT header the in-tree parser demands (`madt.rs`
/// `MADT_HEADER_LEN`: 36-byte ACPI header plus LAPIC address and
/// flags) plus one 8-byte processor local-APIC entry.
pub const LINUX_GUEST_MADT_LEN: usize = 52;
/// MADT signature field: the 4 bytes `APIC`.
pub const LINUX_MADT_SIGNATURE: &[u8; 4] = b"APIC";
/// MADT header revision stamped by [`build_linux_guest_madt`]: 1
/// (the value the in-tree SDT/catalogue builders stamp; the in-tree
/// MADT parser records it unchecked).
pub const LINUX_MADT_REVISION: u8 = 1;
/// Local APIC address stamped in the guest MADT header: the
/// architectural xAPIC default, the same address the host kernel
/// programs (`mm/tlb.rs` `LAPIC_BASE`).
pub const LINUX_MADT_LAPIC_ADDRESS: u32 = 0xFEE0_0000;
/// MADT header flags stamped by [`build_linux_guest_madt`]: bit 0
/// set (PCAT_COMPAT — a dual-8259 PIC is present). Both guest
/// backends stub the PIC ports, so the bit is truthful; the single
/// LAPIC entry below carries the Enabled flag (bit 0).
pub const LINUX_MADT_FLAGS: u32 = 1;
/// GPA the guest XSDT is loaded at: the first 16-byte-aligned slot
/// after the MADT (`0xE0140` + 52 rounded up to 16, i.e. `0xE0180`),
/// still inside the BIOS scan window — see
/// [`validate_linux_guest_xsdt_placement`].
pub const LINUX_GUEST_XSDT_GPA: u64 = LINUX_GUEST_MADT_GPA + 64;
/// Byte length of the XSDT built by [`build_linux_guest_xsdt`]: the
/// 36-byte ACPI table header plus two 8-byte entry addresses (the
/// FADT, entry[0], and the MADT, entry[1]).
pub const LINUX_GUEST_XSDT_LEN: usize = 52;
/// XSDT signature field: the 4 bytes `XSDT`.
pub const LINUX_XSDT_SIGNATURE: &[u8; 4] = b"XSDT";
/// XSDT header revision stamped by [`build_linux_guest_xsdt`]: 1
/// (the value the in-tree ACPI table builders stamp; the in-tree
/// SDT parser records it unchecked).
pub const LINUX_XSDT_REVISION: u8 = 1;
/// GPA the guest DSDT is loaded at: the first 16-byte-aligned slot
/// after the XSDT (`0xE0180` + 52 rounded up to 16, i.e. `0xE01C0`),
/// still inside the BIOS scan window — see
/// [`validate_linux_guest_dsdt_placement`]. The DSDT is not an
/// RSDT/XSDT entry: the guest FADT stamps this GPA in its DSDT
/// field (offset 40; see [`build_linux_guest_fadt`]), which is the
/// only channel by which a guest reaches it (blocker B3).
pub const LINUX_GUEST_DSDT_GPA: u64 = LINUX_GUEST_XSDT_GPA + 64;
/// Byte length of the DSDT built by [`build_linux_guest_dsdt`]: the
/// 36-byte ACPI table header plus a 29-byte AML `DefinitionBlock`
/// (`DefBlockOp` + one-byte `PkgLength` 26 + OEMID/TableID/
/// revisions, empty TermList).
pub const LINUX_GUEST_DSDT_LEN: usize = 65;
/// DSDT signature field: the 4 bytes `DSDT`.
pub const LINUX_DSDT_SIGNATURE: &[u8; 4] = b"DSDT";
/// DSDT header revision stamped by [`build_linux_guest_dsdt`]: 1
/// (the value the in-tree root-table builders stamp; the in-tree
/// SDT/catalogue parsers record it unchecked).
pub const LINUX_DSDT_REVISION: u8 = 1;
/// GPA the guest FACS is loaded at: the first 8-byte-aligned slot
/// after the DSDT range (`0xE01C0` + 65 = `0xE0201`, rounded up to
/// `0xE0208`, i.e. `LINUX_GUEST_DSDT_GPA` + 72), still inside the
/// BIOS scan window — see [`validate_linux_guest_facs_placement`].
/// The FACS is not an RSDT/XSDT entry: the guest FADT stamps this
/// GPA in its FIRMWARE_CTRL field (offset 36; see
/// [`build_linux_guest_fadt`]), the only channel by which a guest
/// reaches it (blocker B3).
pub const LINUX_GUEST_FACS_GPA: u64 = LINUX_GUEST_DSDT_GPA + 72;
/// Byte length of the FACS built by [`build_linux_guest_facs`]:
/// signature, length, Hardware Signature, firmware waking vector,
/// global lock / reserved / flags, and the 64-bit waking vector.
pub const LINUX_GUEST_FACS_LEN: usize = 36;
/// FACS signature field: the 4 bytes `FACS`.
pub const LINUX_FACS_SIGNATURE: &[u8; 4] = b"FACS";
/// Hardware Signature stamped in the guest FACS (offset 8): low
/// byte `0x56` (`'V'`, naming this builder), byte at offset 9
/// solved by [`build_linux_guest_facs`] as the checksum adjuster
/// (`0x69`), upper bytes zero. The FACS layout has no dedicated
/// checksum field (offset 9 is byte 1 of Hardware Signature), so
/// the adjuster lives inside the signature and the resulting
/// constant keeps the whole 36-byte sum at 0 mod 256.
pub const LINUX_FACS_HARDWARE_SIGNATURE: u32 = 0x0000_6956;

/// Build the minimal guest RSDP (blocker B3): signature, checksum,
/// OEMID, revision 2, RSDT address pointing at the RSDT from
/// [`build_linux_guest_rsdt`], XSDT address pointing at the XSDT
/// from [`build_linux_guest_xsdt`], `Length` 36, extended checksum,
/// zero reserved tail. Both checksums are computed so the first 20
/// bytes and the full 36 bytes each sum to 0 mod 256.
///
/// The XSDT address (offset 0x18, 8 bytes) is stamped before both
/// checksums are solved: it lies outside the first 20 bytes, so the
/// legacy checksum is unchanged, and the extended checksum covers
/// the stamp. A revision-2 guest prefers the XSDT — the platform
/// catalogue (`kernel/src/platform/adapters/acpi.rs`
/// `selected_root`) and the SDT enumerator (`kernel/src/acpi/sdt.rs`
/// `discover_tables`) both select a nonzero XSDT address first and
/// fall back to the RSDT — and the XSDT carries the identical entry
/// set (FADT, MADT) as 64-bit pointers, so either root enumerates
/// the same tables.
pub fn build_linux_guest_rsdp() -> [u8; LINUX_GUEST_RSDP_LEN] {
    let mut rsdp = [0u8; LINUX_GUEST_RSDP_LEN];
    rsdp[0..8].copy_from_slice(LINUX_RSDP_SIGNATURE);
    rsdp[9..15].copy_from_slice(LINUX_RSDP_OEMID);
    rsdp[15] = LINUX_RSDP_REVISION;
    // RSDT address (offset 0x10, 4 bytes): the RSDT below.
    rsdp[0x10..0x14].copy_from_slice(&(LINUX_GUEST_RSDT_GPA as u32).to_le_bytes());
    rsdp[0x14..0x18].copy_from_slice(&(LINUX_GUEST_RSDP_LEN as u32).to_le_bytes());
    // XSDT address (offset 0x18, 8 bytes): the XSDT below.
    rsdp[0x18..0x20].copy_from_slice(&LINUX_GUEST_XSDT_GPA.to_le_bytes());
    // Reserved bytes (offset 0x21..0x24) stay 0.
    let first20 = rsdp[..20]
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    rsdp[8] = 0u8.wrapping_sub(first20);
    let extended = rsdp
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    rsdp[0x20] = 0u8.wrapping_sub(extended);
    rsdp
}

/// Build the guest RSDT (blocker B3): the 36-byte ACPI table
/// header — signature `RSDT`, `Length` 44, revision 1, checksum,
/// placeholder OEM/creator fields naming this builder — plus two
/// entry addresses: the guest FADT at offset 36
/// ([`LINUX_GUEST_FADT_GPA`], entry[0]) and the guest MADT at
/// offset 40 ([`LINUX_GUEST_MADT_GPA`], entry[1]). The header
/// layout and the whole-table checksum (all bytes sum to 0 mod
/// 256, checksum byte at offset 9) mirror the in-tree ACPI
/// builders and parser (`kernel/src/acpi/sdt.rs`: a 44-byte root
/// table has an 8-byte payload, `% 4 == 0`, two entries). The
/// platform catalogue (`kernel/src/platform/adapters/acpi.rs`)
/// requires a FADT as entry[0], which this satisfies, and
/// catalogues later entries by signature and checksum, which the
/// MADT entry satisfies; no other table entry is fabricated
/// behind it. The XSDT ([`build_linux_guest_xsdt`]) is a sibling
/// root behind the same RSDP carrying the identical entry set as
/// 64-bit pointers, not an entry behind this RSDT.
pub fn build_linux_guest_rsdt() -> [u8; LINUX_GUEST_RSDT_LEN] {
    let mut rsdt = [0u8; LINUX_GUEST_RSDT_LEN];
    rsdt[0..4].copy_from_slice(LINUX_RSDT_SIGNATURE);
    rsdt[4..8].copy_from_slice(&(LINUX_GUEST_RSDT_LEN as u32).to_le_bytes());
    rsdt[8] = LINUX_RSDT_REVISION;
    rsdt[10..16].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    rsdt[16..24].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    rsdt[24..28].copy_from_slice(&1u32.to_le_bytes());
    rsdt[28..32].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    rsdt[32..36].copy_from_slice(&1u32.to_le_bytes());
    // Entry[0] (offset 36, 4 bytes): the FADT, per the catalogue's
    // FADT-first rule.
    rsdt[36..40].copy_from_slice(&(LINUX_GUEST_FADT_GPA as u32).to_le_bytes());
    // Entry[1] (offset 40, 4 bytes): the MADT.
    rsdt[40..44].copy_from_slice(&(LINUX_GUEST_MADT_GPA as u32).to_le_bytes());
    let sum = rsdt
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    rsdt[9] = 0u8.wrapping_sub(sum);
    rsdt
}

/// Build the guest FADT (blocker B3): a 220-byte `FACP` table whose
/// only stamped hardware block is the shared ACPI PM timer both
/// backends service (see [`LINUX_GUEST_ACPI_PM_TIMER_PORT`]). Field
/// offsets and floors are the in-tree parser's
/// (`kernel/src/acpi/fadt.rs` `parse_fadt_pm_timer`): declared
/// length equals the slice length, whole-table checksum valid,
/// nonzero revision, `PM_TMR_LEN` (offset 91) 4, `Flags` (offset
/// 112) zero so the timer width is 24-bit — matching both backends'
/// `& 0x00ffffff` counter mask — legacy `PM_TMR_BLK` (offset 76)
/// and the `X_PM_TMR_BLK` GAS (offset 208: System I/O, 32-bit
/// access, zero bit offset, dword access size, timer register
/// port) stamped with the same port, so the parser's legacy/extended
/// compatibility check passes and it reports the extended block.
/// The FIRMWARE_CTRL field (offset 36) stamps
/// [`LINUX_GUEST_FACS_GPA`] and the DSDT field (offset 40) stamps
/// [`LINUX_GUEST_DSDT_GPA`] — the GPAs [`build_linux_guest_facs`]
/// and [`build_linux_guest_dsdt`] are loaded at — before the
/// checksum is solved, so the whole-table checksum still
/// validates; the PM-timer parser never reads offsets 36/40, so
/// its checks are unaffected (blocker B3). Every other
/// hardware-address field (PM1/GPE blocks) stays zero — "not
/// implemented", never a fabricated pointer. The catalogue does
/// not follow FADT-internal pointers; the stamps are for the guest.
pub fn build_linux_guest_fadt() -> [u8; LINUX_GUEST_FADT_LEN] {
    let mut fadt = [0u8; LINUX_GUEST_FADT_LEN];
    fadt[0..4].copy_from_slice(LINUX_FADT_SIGNATURE);
    fadt[4..8].copy_from_slice(&(LINUX_GUEST_FADT_LEN as u32).to_le_bytes());
    fadt[8] = LINUX_FADT_REVISION;
    fadt[10..16].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    fadt[16..24].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    fadt[24..28].copy_from_slice(&1u32.to_le_bytes());
    fadt[28..32].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    fadt[32..36].copy_from_slice(&1u32.to_le_bytes());
    // FIRMWARE_CTRL/FACS address (offset 36) then DSDT address
    // (offset 40), the ACPI FADT field order: the FACS and DSDT
    // GPAs below. Stamped before the checksum solve so the
    // whole-table checksum still validates.
    fadt[36..40].copy_from_slice(&(LINUX_GUEST_FACS_GPA as u32).to_le_bytes());
    fadt[40..44].copy_from_slice(&(LINUX_GUEST_DSDT_GPA as u32).to_le_bytes());
    // Legacy PM_TMR_BLK (offset 76): the timer register port.
    fadt[76..80].copy_from_slice(&(LINUX_GUEST_ACPI_PM_TIMER_PORT as u32).to_le_bytes());
    // PM_TMR_LEN (offset 91): the architectural 4-byte block.
    fadt[91] = 4;
    // Flags (offset 112) stays zero: TMR_VAL_EXT clear, 24-bit timer.
    // X_PM_TMR_BLK GAS (offset 208): System I/O (1), 32-bit access,
    // zero bit offset, dword access size (3), register port address.
    fadt[208] = 1;
    fadt[209] = 32;
    fadt[210] = 0;
    fadt[211] = 3;
    fadt[212..220].copy_from_slice(&(LINUX_GUEST_ACPI_PM_TIMER_PORT as u64).to_le_bytes());
    let sum = fadt
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    fadt[9] = 0u8.wrapping_sub(sum);
    fadt
}

/// Build the guest MADT (blocker B3): a 52-byte `APIC` table — the
/// 36-byte ACPI header (revision 1, checksum valid) plus the MADT
/// body the in-tree parser reads (`kernel/src/acpi/madt.rs`
/// `parse`/`normalize`): LAPIC address (offset 36) stamped with
/// [`LINUX_MADT_LAPIC_ADDRESS`], flags (offset 40) stamped with
/// [`LINUX_MADT_FLAGS`] (PCAT_COMPAT), and one processor local-APIC
/// entry (offset 44, type 0, length 8: processor UID 0, APIC ID 0,
/// flags 1 = Enabled). Exactly one entry is truthful: guest
/// preparation launches exactly one vCPU on both backends — VMX
/// programs a single VMCS and executes one `vmlaunch` on the BSP
/// with CPUID leaf 1 reporting APIC ID 0 and one logical CPU, SVM
/// programs a single VMCB and runs one guest with CPUID leaf 1
/// masking the APIC-ID and logical-ID fields to zero — and both
/// backends reuse this shared preparation unchanged. No I/O APIC,
/// interrupt override, or NMI entry is fabricated. The platform
/// catalogue (`kernel/src/platform/adapters/acpi.rs`) catalogues
/// this table by its `APIC` signature and checksum as RSDT
/// entry[1]; the SDT enumerator (`kernel/src/acpi/sdt.rs`)
/// likewise lists it.
pub fn build_linux_guest_madt() -> [u8; LINUX_GUEST_MADT_LEN] {
    let mut madt = [0u8; LINUX_GUEST_MADT_LEN];
    madt[0..4].copy_from_slice(LINUX_MADT_SIGNATURE);
    madt[4..8].copy_from_slice(&(LINUX_GUEST_MADT_LEN as u32).to_le_bytes());
    madt[8] = LINUX_MADT_REVISION;
    madt[10..16].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    madt[16..24].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    madt[24..28].copy_from_slice(&1u32.to_le_bytes());
    madt[28..32].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    madt[32..36].copy_from_slice(&1u32.to_le_bytes());
    // Body header (offsets 36/40): LAPIC address and PCAT_COMPAT.
    madt[36..40].copy_from_slice(&LINUX_MADT_LAPIC_ADDRESS.to_le_bytes());
    madt[40..44].copy_from_slice(&LINUX_MADT_FLAGS.to_le_bytes());
    // Sole entry (offset 44): processor local APIC, UID/APIC ID 0,
    // Enabled.
    madt[44] = 0;
    madt[45] = 8;
    madt[46] = 0;
    madt[47] = 0;
    madt[48..52].copy_from_slice(&1u32.to_le_bytes());
    let sum = madt
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    madt[9] = 0u8.wrapping_sub(sum);
    madt
}

/// Build the guest XSDT (blocker B3): the 36-byte ACPI table
/// header — signature `XSDT`, `Length` 52, revision 1, checksum,
/// placeholder OEM/creator fields naming this builder — plus two
/// 8-byte entry addresses: the guest FADT at offset 36
/// ([`LINUX_GUEST_FADT_GPA`], entry[0]) and the guest MADT at
/// offset 44 ([`LINUX_GUEST_MADT_GPA`], entry[1]). The header
/// layout and the whole-table checksum (all bytes sum to 0 mod
/// 256, checksum byte at offset 9) mirror the in-tree ACPI
/// builders and parser (`kernel/src/acpi/sdt.rs`: a 52-byte XSDT
/// has a 16-byte payload, `% 8 == 0`, two 64-bit entries). The
/// entry set is identical to the RSDT's ([`build_linux_guest_rsdt`])
/// with 64-bit pointers: the platform catalogue
/// (`kernel/src/platform/adapters/acpi.rs`) selects this root
/// first for a revision-2 RSDP with a nonzero XSDT address
/// (`selected_root`), reads 8-byte entries, and applies the same
/// FADT-first rule; the SDT enumerator (`kernel/src/acpi/sdt.rs`
/// `discover_tables`/`enumerate_root`) likewise prefers the XSDT
/// with 8-byte entries and falls back to the RSDT only on error.
/// No other table entry is fabricated behind it.
pub fn build_linux_guest_xsdt() -> [u8; LINUX_GUEST_XSDT_LEN] {
    let mut xsdt = [0u8; LINUX_GUEST_XSDT_LEN];
    xsdt[0..4].copy_from_slice(LINUX_XSDT_SIGNATURE);
    xsdt[4..8].copy_from_slice(&(LINUX_GUEST_XSDT_LEN as u32).to_le_bytes());
    xsdt[8] = LINUX_XSDT_REVISION;
    xsdt[10..16].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    xsdt[16..24].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    xsdt[24..28].copy_from_slice(&1u32.to_le_bytes());
    xsdt[28..32].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    xsdt[32..36].copy_from_slice(&1u32.to_le_bytes());
    // Entry[0] (offset 36, 8 bytes): the FADT, per the catalogue's
    // FADT-first rule.
    xsdt[36..44].copy_from_slice(&LINUX_GUEST_FADT_GPA.to_le_bytes());
    // Entry[1] (offset 44, 8 bytes): the MADT.
    xsdt[44..52].copy_from_slice(&LINUX_GUEST_MADT_GPA.to_le_bytes());
    let sum = xsdt
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    xsdt[9] = 0u8.wrapping_sub(sum);
    xsdt
}

/// Build the guest DSDT (blocker B3): the 36-byte ACPI table
/// header — signature `DSDT`, `Length` 65, revision 1, checksum,
/// placeholder OEM/creator fields naming this builder — plus the
/// AML body: one `DefinitionBlock` (`DefBlockOp` 0x5B 0x41,
/// one-byte `PkgLength` 26 covering the bytes that follow it,
/// OEMID, TableID, OEM revision, creator ID/revision) enclosing
/// an empty TermList. No namespace object is defined: the guest
/// launches exactly one vCPU with no firmware devices to describe,
/// so no `_STA`/`_CRS` device tree is fabricated. Truthfulness
/// boundary, pinned by the host tests: the in-tree SDT parser
/// (`kernel/src/acpi/sdt.rs` `read_descriptor`) accepts any
/// signature with a declared length of at least 36 and a valid
/// whole-table checksum, and the platform catalogue
/// (`kernel/src/platform/adapters/acpi.rs`) accepts unknown
/// signatures by header and checksum while explicitly not decoding
/// AML and not following FADT-internal pointers — so no in-tree
/// body demands AML content beyond this shape, and none demands
/// a FACS table beside the DSDT (the FADT FIRMWARE_CTRL field
/// stamps the FACS GPA since Wave-23; see
/// [`build_linux_guest_facs`]). The DSDT is
/// reached only through that FADT field, never as an RSDT/XSDT
/// entry. Guest AML consumption stays unobserved (B10).
pub fn build_linux_guest_dsdt() -> [u8; LINUX_GUEST_DSDT_LEN] {
    let mut dsdt = [0u8; LINUX_GUEST_DSDT_LEN];
    dsdt[0..4].copy_from_slice(LINUX_DSDT_SIGNATURE);
    dsdt[4..8].copy_from_slice(&(LINUX_GUEST_DSDT_LEN as u32).to_le_bytes());
    dsdt[8] = LINUX_DSDT_REVISION;
    dsdt[10..16].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    dsdt[16..24].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    dsdt[24..28].copy_from_slice(&1u32.to_le_bytes());
    dsdt[28..32].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    dsdt[32..36].copy_from_slice(&1u32.to_le_bytes());
    // AML DefinitionBlock (offset 36): DefBlockOp, PkgLength 26
    // (the 6+8+4+4+4 identity bytes that follow; empty TermList).
    dsdt[36] = 0x5B;
    dsdt[37] = 0x41;
    dsdt[38] = 26;
    dsdt[39..45].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    dsdt[45..53].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    dsdt[53..57].copy_from_slice(&1u32.to_le_bytes());
    dsdt[57..61].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    dsdt[61..65].copy_from_slice(&1u32.to_le_bytes());
    let sum = dsdt
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    dsdt[9] = 0u8.wrapping_sub(sum);
    dsdt
}

/// Build the guest FACS (blocker B3): a 36-byte `FACS` table —
/// signature, `Length` 36, Hardware Signature (offset 8; see
/// [`LINUX_FACS_HARDWARE_SIGNATURE`]), and every platform field
/// zero: firmware waking vector (offset 12) and its 64-bit form
/// (offset 28), global lock (offset 16), reserved (offset 17),
/// flags (offset 20). No wake is advertised and no S3 resume path
/// exists in either backend (single-vCPU launch, no suspend), so
/// zero waking vectors fabricate no machine behaviour; no in-tree
/// body consumes a FACS at all (repo search: only comments/docs
/// named FACS before this slice). The FACS layout has no dedicated
/// checksum field — offset 9 is byte 1 of Hardware Signature — so
/// the builder stamps the signature low byte and solves offset 9
/// as the checksum adjuster, keeping the whole 36-byte sum at
/// 0 mod 256 exactly like the sibling builders. The FACS is
/// reached only through the FADT FIRMWARE_CTRL field (offset 36;
/// see [`build_linux_guest_fadt`]), never as an RSDT/XSDT entry.
/// Guest firmware-waking consumption stays unobserved (B10).
pub fn build_linux_guest_facs() -> [u8; LINUX_GUEST_FACS_LEN] {
    let mut facs = [0u8; LINUX_GUEST_FACS_LEN];
    facs[0..4].copy_from_slice(LINUX_FACS_SIGNATURE);
    facs[4..8].copy_from_slice(&(LINUX_GUEST_FACS_LEN as u32).to_le_bytes());
    // Hardware Signature (offset 8): low byte from the documented
    // constant; the byte at offset 9 is solved below as the
    // checksum adjuster (result `0x69`, completing
    // `LINUX_FACS_HARDWARE_SIGNATURE`); upper bytes stay zero.
    facs[8] = LINUX_FACS_HARDWARE_SIGNATURE as u8;
    // Everything else stays zero: firmware waking vector (offset
    // 12), global lock (16), reserved (17), flags (20), and the
    // 64-bit waking vector (28) — no wake advertised.
    let sum = facs
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_add(byte));
    facs[9] = 0u8.wrapping_sub(sum);
    facs
}

fn guest_range_overlaps(
    start: u64,
    end: u64,
    other_start: u64,
    other_len: u64,
    exceeds_msg: &'static str,
) -> Result<bool, LinuxBootError> {
    let other_end = other_start
        .checked_add(other_len)
        .ok_or(LinuxBootError::InvalidLinuxPayload(exceeds_msg))?;
    Ok(other_len != 0 && start < other_end && other_start < end)
}

/// Refuse an RSDP placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the RSDP at [`LINUX_GUEST_RSDP_GPA`] inside
/// the BIOS scan window; this gate proves that range clear of the
/// kernel range ([`linux_guest_kernel_load_gpa`] plus the runtime
/// span) and the initramfs range ([`linux_guest_initramfs_load_gpa`])
/// the same preparation composes, so neither payload can drift onto
/// it: the kernel GPA only relocates upward from
/// [`LINUX_GUEST_KERNEL_GPA`] and the initramfs GPA only upward from
/// [`LINUX_GUEST_INITRAMFS_GPA`], both already above the window end,
/// and their spans extend upward away from it. The fixed low ranges
/// (boot params, cmdline, stack) are checked by the VMX layout gate,
/// which carries the RSDP range alongside them. A colliding or
/// overflowing range refuses typed (`InvalidLinuxPayload`) before
/// VM-entry on both backends, instead of loading the RSDP over (or
/// under) payload bytes.
pub fn validate_linux_guest_rsdp_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let rsdp_start = LINUX_GUEST_RSDP_GPA;
    let rsdp_end = rsdp_start
        .checked_add(LINUX_GUEST_RSDP_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDP placement exceeds guest RAM",
        ))?;
    if rsdp_start < LINUX_GUEST_BIOS_WINDOW_START
        || rsdp_end > LINUX_GUEST_BIOS_WINDOW_END
        || rsdp_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDP placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        rsdp_start,
        rsdp_end,
        kernel_gpa,
        kernel_span,
        "acpi RSDP placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDP placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            rsdp_start,
            rsdp_end,
            initramfs_gpa,
            initramfs_len,
            "acpi RSDP placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi RSDP placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Refuse an RSDT placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the RSDT at [`LINUX_GUEST_RSDT_GPA`]
/// immediately after the RSDP inside the BIOS scan window; this gate
/// proves that range clear of the kernel range
/// ([`linux_guest_kernel_load_gpa`] plus the runtime span) and the
/// initramfs range ([`linux_guest_initramfs_load_gpa`]) the same
/// preparation composes, so neither payload can drift onto it in
/// either direction: the kernel GPA only relocates upward from
/// [`LINUX_GUEST_KERNEL_GPA`] and the initramfs GPA only upward from
/// [`LINUX_GUEST_INITRAMFS_GPA`], both already above the window end,
/// and their spans extend upward away from it. The fixed low ranges
/// (boot params, cmdline, stack) are checked by the VMX layout gate,
/// which carries the RSDT range alongside them. A colliding or
/// overflowing range refuses typed (`InvalidLinuxPayload`) before
/// VM-entry on both backends, instead of loading the RSDT over (or
/// under) payload bytes.
pub fn validate_linux_guest_rsdt_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let rsdt_start = LINUX_GUEST_RSDT_GPA;
    let rsdt_end = rsdt_start
        .checked_add(LINUX_GUEST_RSDT_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDT placement exceeds guest RAM",
        ))?;
    if rsdt_start < LINUX_GUEST_BIOS_WINDOW_START
        || rsdt_end > LINUX_GUEST_BIOS_WINDOW_END
        || rsdt_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDT placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        rsdt_start,
        rsdt_end,
        kernel_gpa,
        kernel_span,
        "acpi RSDT placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDT placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            rsdt_start,
            rsdt_end,
            initramfs_gpa,
            initramfs_len,
            "acpi RSDT placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi RSDT placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Refuse a FADT placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the FADT at [`LINUX_GUEST_FADT_GPA`]
/// immediately after the RSDT inside the BIOS scan window; this gate
/// proves that range clear of the kernel range
/// ([`linux_guest_kernel_load_gpa`] plus the runtime span) and the
/// initramfs range ([`linux_guest_initramfs_load_gpa`]) the same
/// preparation composes, exactly like
/// [`validate_linux_guest_rsdt_placement`]: the kernel GPA only
/// relocates upward from [`LINUX_GUEST_KERNEL_GPA`] and the
/// initramfs GPA only upward from [`LINUX_GUEST_INITRAMFS_GPA`],
/// both already above the window end, and their spans extend upward
/// away from it. The fixed low ranges (boot params, cmdline, stack)
/// are checked by the VMX layout gate, which carries the FADT range
/// alongside them. A colliding or overflowing range refuses typed
/// (`InvalidLinuxPayload`) before VM-entry on both backends, instead
/// of loading the FADT over (or under) payload bytes.
pub fn validate_linux_guest_fadt_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let fadt_start = LINUX_GUEST_FADT_GPA;
    let fadt_end = fadt_start
        .checked_add(LINUX_GUEST_FADT_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi FADT placement exceeds guest RAM",
        ))?;
    if fadt_start < LINUX_GUEST_BIOS_WINDOW_START
        || fadt_end > LINUX_GUEST_BIOS_WINDOW_END
        || fadt_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi FADT placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        fadt_start,
        fadt_end,
        kernel_gpa,
        kernel_span,
        "acpi FADT placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi FADT placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            fadt_start,
            fadt_end,
            initramfs_gpa,
            initramfs_len,
            "acpi FADT placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi FADT placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Refuse a MADT placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the MADT at [`LINUX_GUEST_MADT_GPA`]
/// immediately after the FADT inside the BIOS scan window; this
/// gate proves that range clear of the kernel range
/// ([`linux_guest_kernel_load_gpa`] plus the runtime span) and the
/// initramfs range ([`linux_guest_initramfs_load_gpa`]) the same
/// preparation composes, exactly like
/// [`validate_linux_guest_fadt_placement`]: the kernel GPA only
/// relocates upward from [`LINUX_GUEST_KERNEL_GPA`] and the
/// initramfs GPA only upward from [`LINUX_GUEST_INITRAMFS_GPA`],
/// both already above the window end, and their spans extend
/// upward away from it. The fixed low ranges (boot params,
/// cmdline, stack) are checked by the VMX layout gate, which
/// carries the MADT range alongside them. A colliding or
/// overflowing range refuses typed (`InvalidLinuxPayload`) before
/// VM-entry on both backends, instead of loading the MADT over
/// (or under) payload bytes.
pub fn validate_linux_guest_madt_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let madt_start = LINUX_GUEST_MADT_GPA;
    let madt_end = madt_start
        .checked_add(LINUX_GUEST_MADT_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi MADT placement exceeds guest RAM",
        ))?;
    if madt_start < LINUX_GUEST_BIOS_WINDOW_START
        || madt_end > LINUX_GUEST_BIOS_WINDOW_END
        || madt_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi MADT placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        madt_start,
        madt_end,
        kernel_gpa,
        kernel_span,
        "acpi MADT placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi MADT placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            madt_start,
            madt_end,
            initramfs_gpa,
            initramfs_len,
            "acpi MADT placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi MADT placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Refuse an XSDT placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the XSDT at [`LINUX_GUEST_XSDT_GPA`]
/// immediately after the MADT inside the BIOS scan window; this
/// gate proves that range clear of the kernel range
/// ([`linux_guest_kernel_load_gpa`] plus the runtime span) and the
/// initramfs range ([`linux_guest_initramfs_load_gpa`]) the same
/// preparation composes, exactly like
/// [`validate_linux_guest_madt_placement`]: the kernel GPA only
/// relocates upward from [`LINUX_GUEST_KERNEL_GPA`] and the
/// initramfs GPA only upward from [`LINUX_GUEST_INITRAMFS_GPA`],
/// both already above the window end, and their spans extend
/// upward away from it. The fixed low ranges (boot params,
/// cmdline, stack) are checked by the VMX layout gate, which
/// carries the XSDT range alongside them. A colliding or
/// overflowing range refuses typed (`InvalidLinuxPayload`) before
/// VM-entry on both backends, instead of loading the XSDT over
/// (or under) payload bytes.
pub fn validate_linux_guest_xsdt_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let xsdt_start = LINUX_GUEST_XSDT_GPA;
    let xsdt_end = xsdt_start
        .checked_add(LINUX_GUEST_XSDT_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi XSDT placement exceeds guest RAM",
        ))?;
    if xsdt_start < LINUX_GUEST_BIOS_WINDOW_START
        || xsdt_end > LINUX_GUEST_BIOS_WINDOW_END
        || xsdt_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi XSDT placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        xsdt_start,
        xsdt_end,
        kernel_gpa,
        kernel_span,
        "acpi XSDT placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi XSDT placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            xsdt_start,
            xsdt_end,
            initramfs_gpa,
            initramfs_len,
            "acpi XSDT placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi XSDT placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Refuse a DSDT placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the DSDT at [`LINUX_GUEST_DSDT_GPA`]
/// immediately after the XSDT inside the BIOS scan window; this
/// gate proves that range clear of the kernel range
/// ([`linux_guest_kernel_load_gpa`] plus the runtime span) and the
/// initramfs range ([`linux_guest_initramfs_load_gpa`]) the same
/// preparation composes, exactly like
/// [`validate_linux_guest_xsdt_placement`]: the kernel GPA only
/// relocates upward from [`LINUX_GUEST_KERNEL_GPA`] and the
/// initramfs GPA only upward from [`LINUX_GUEST_INITRAMFS_GPA`],
/// both already above the window end, and their spans extend
/// upward away from it. The fixed low ranges (boot params,
/// cmdline, stack) are checked by the VMX layout gate, which
/// carries the DSDT range alongside them. A colliding or
/// overflowing range refuses typed (`InvalidLinuxPayload`) before
/// VM-entry on both backends, instead of loading the DSDT over
/// (or under) payload bytes.
pub fn validate_linux_guest_dsdt_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let dsdt_start = LINUX_GUEST_DSDT_GPA;
    let dsdt_end = dsdt_start
        .checked_add(LINUX_GUEST_DSDT_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi DSDT placement exceeds guest RAM",
        ))?;
    if dsdt_start < LINUX_GUEST_BIOS_WINDOW_START
        || dsdt_end > LINUX_GUEST_BIOS_WINDOW_END
        || dsdt_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi DSDT placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        dsdt_start,
        dsdt_end,
        kernel_gpa,
        kernel_span,
        "acpi DSDT placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi DSDT placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            dsdt_start,
            dsdt_end,
            initramfs_gpa,
            initramfs_len,
            "acpi DSDT placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi DSDT placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Refuse a FACS placement colliding with the composed payload
/// ranges (blocker B3).
///
/// Guest preparation loads the FACS at [`LINUX_GUEST_FACS_GPA`]
/// immediately after the DSDT inside the BIOS scan window; this
/// gate proves that range clear of the kernel range
/// ([`linux_guest_kernel_load_gpa`] plus the runtime span) and the
/// initramfs range ([`linux_guest_initramfs_load_gpa`]) the same
/// preparation composes, exactly like
/// [`validate_linux_guest_dsdt_placement`]: the kernel GPA only
/// relocates upward from [`LINUX_GUEST_KERNEL_GPA`] and the
/// initramfs GPA only upward from [`LINUX_GUEST_INITRAMFS_GPA`],
/// both already above the window end, and their spans extend
/// upward away from it. The fixed low ranges (boot params,
/// cmdline, stack) are checked by the VMX layout gate, which
/// carries the FACS range alongside them. A colliding or
/// overflowing range refuses typed (`InvalidLinuxPayload`) before
/// VM-entry on both backends, instead of loading the FACS over
/// (or under) payload bytes.
pub fn validate_linux_guest_facs_placement(
    kernel_gpa: u64,
    kernel_span: u64,
    initramfs: Option<(u64, u64)>,
) -> Result<(), LinuxBootError> {
    let facs_start = LINUX_GUEST_FACS_GPA;
    let facs_end = facs_start
        .checked_add(LINUX_GUEST_FACS_LEN as u64)
        .ok_or(LinuxBootError::InvalidLinuxPayload(
            "acpi FACS placement exceeds guest RAM",
        ))?;
    if facs_start < LINUX_GUEST_BIOS_WINDOW_START
        || facs_end > LINUX_GUEST_BIOS_WINDOW_END
        || facs_end > LINUX_GUEST_RAM_END
    {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi FACS placement exceeds guest RAM",
        ));
    }
    if guest_range_overlaps(
        facs_start,
        facs_end,
        kernel_gpa,
        kernel_span,
        "acpi FACS placement exceeds guest RAM",
    )? {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "acpi FACS placement collides with guest payload",
        ));
    }
    if let Some((initramfs_gpa, initramfs_len)) = initramfs {
        if guest_range_overlaps(
            facs_start,
            facs_end,
            initramfs_gpa,
            initramfs_len,
            "acpi FACS placement exceeds guest RAM",
        )? {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "acpi FACS placement collides with guest payload",
            ));
        }
    }
    Ok(())
}

/// Full payload validation (blockers B2/B3): the bzImage boot header is
/// parsed here — bounds-checked, with typed `InvalidBzImage` refusals
/// for truncated headers, boot protocol below 0x0200, a missing
/// protected-mode payload, a zero or beyond-image `code32_start`, a
/// missing/invalid `kernel_alignment` when the protocol carries the
/// field, a zero/overflowing/out-of-image payload range when the
/// protocol carries `payload_offset`/`payload_length`, an
/// overflowing `pref_address` + `init_size` span, a relocated
/// kernel load address past the end of guest RAM
/// (see [`linux_guest_kernel_load_gpa`]), and an initramfs that
/// would not fit guest RAM at the load GPA computed after the
/// kernel span (see [`linux_guest_initramfs_load_gpa`]), and
/// composed payload ranges colliding with the guest RSDP placement
/// (see [`validate_linux_guest_rsdp_placement`]), the guest RSDT
/// placement (see [`validate_linux_guest_rsdt_placement`]), the
/// guest FADT placement (see [`validate_linux_guest_fadt_placement`]),
/// the guest MADT placement (see
/// [`validate_linux_guest_madt_placement`]), the guest XSDT
/// placement (see [`validate_linux_guest_xsdt_placement`]), the
/// guest DSDT placement (see
/// [`validate_linux_guest_dsdt_placement`]), and the guest FACS
/// placement (see [`validate_linux_guest_facs_placement`]) — and the
/// Embedded source additionally requires a strict
/// uncompressed-newc initramfs (see [`validate_linux_initramfs`]). The
/// Mock source still skips only the initramfs check; its header is
/// parsed like any other. Guest preparation may re-parse to recover
/// the header values, but validation no longer depends on it to catch
/// a corrupt header.
pub fn validate_linux_payload(payload: LinuxPayload) -> Result<(), LinuxBootError> {
    if payload.bz_image.is_empty() {
        return Err(LinuxBootError::InvalidLinuxPayload("bzImage is empty"));
    }
    let header = BzImageHeader::parse(payload.bz_image)?;
    validate_linux_guest_entry_alignment(&header)?;
    match payload.source {
        LinuxPayloadSource::Embedded => match payload.initramfs {
            Some(initramfs) => validate_linux_initramfs(initramfs)?,
            None => return Err(LinuxBootError::InvalidLinuxPayload("initramfs missing")),
        },
        LinuxPayloadSource::Mock => {}
    }
    // Placement fit (blocker B3): whenever the payload carries an
    // initramfs, it must fit guest RAM at the GPA computed after
    // the kernel span, so a kernel relocated into the fixed
    // initramfs GPA validates here and guest preparation loads the
    // initramfs past the kernel (or refuses typed past RAM end).
    // The bound is the single shared expression
    // [`linux_guest_payload_load_gpas`] that the build-time caps
    // also compose, so build and preparation cannot drift apart.
    // The composed ranges must also clear the guest RSDP, RSDT,
    // FADT, MADT, XSDT, DSDT, and FACS load ranges in the BIOS scan
    // window (see [`validate_linux_guest_rsdp_placement`],
    // [`validate_linux_guest_rsdt_placement`],
    // [`validate_linux_guest_fadt_placement`],
    // [`validate_linux_guest_madt_placement`],
    // [`validate_linux_guest_xsdt_placement`],
    // [`validate_linux_guest_dsdt_placement`], and
    // [`validate_linux_guest_facs_placement`]).
    let (kernel_gpa, initramfs_range) = match payload.initramfs {
        Some(initramfs) => {
            let (kernel_gpa, initramfs_gpa) =
                linux_guest_payload_load_gpas(&header, initramfs.len() as u64)?;
            (kernel_gpa, Some((initramfs_gpa, initramfs.len() as u64)))
        }
        None => (linux_guest_kernel_load_gpa(&header)?, None),
    };
    validate_linux_guest_rsdp_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    validate_linux_guest_rsdt_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    validate_linux_guest_fadt_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    validate_linux_guest_madt_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    validate_linux_guest_xsdt_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    validate_linux_guest_dsdt_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    validate_linux_guest_facs_placement(
        kernel_gpa,
        linux_guest_kernel_span(&header),
        initramfs_range,
    )?;
    Ok(())
}

/// Gzip magic: a gzip-compressed cpio (the common distro form) is
/// refused explicitly rather than as a generic bad-magic failure; only
/// uncompressed newc is accepted (blocker B2).
const INITRAMFS_GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// Byte length of a newc ("070701") header: the 6-byte magic plus
/// thirteen 8-digit hex fields.
const NEWC_HEADER_SIZE: usize = 110;

/// `mode` file-type mask and regular-file value (`S_IFMT`/`S_IFREG`).
const NEWC_MODE_FILE_TYPE_MASK: u32 = 0o170_000;
const NEWC_MODE_REGULAR_FILE: u32 = 0o100_000;

/// Parse one 8-digit ASCII hex newc header field. Returns `None` on any
/// non-hex digit (the caller maps that to a malformed-archive refusal).
fn parse_newc_hex_field(field: &[u8]) -> Option<u32> {
    if field.len() != 8 {
        return None;
    }
    let mut value: u32 = 0;
    for &digit in field {
        let nibble = match digit {
            b'0'..=b'9' => u32::from(digit - b'0'),
            b'a'..=b'f' => u32::from(digit - b'a') + 10,
            b'A'..=b'F' => u32::from(digit - b'A') + 10,
            _ => return None,
        };
        value = (value << 4) | nibble;
    }
    Some(value)
}

fn align4(value: usize) -> Option<usize> {
    value.checked_add(3).map(|value| value & !3)
}

/// True for the two `/init` name forms the kernel unpacks to the same
/// rootfs path: `init` (the repo payload form, verified against
/// `kernel/payloads/linux/initramfs.cpio`, whose first and only entry
/// is `init`) and `./init` (the form `find . | cpio` produces).
fn newc_name_is_init(name: &[u8]) -> bool {
    name == b"init" || name == b"./init"
}

/// Strict uncompressed-newc initramfs validation (blocker B2; replaces
/// the old leading-magic-plus-`TRAILER!!!`-anywhere shallow check).
///
/// Parses every entry header bounds-checked (no panics on truncated or
/// hostile input): `070701` magic, thirteen hex fields, a
/// NUL-terminated name, and 4-byte alignment of header+name and of the
/// file data. Refusals, all fail-closed:
///
/// - empty input, or a gzip-magic prefix (explicit gzip refusal);
/// - bad magic at any entry offset ("not newc");
/// - truncated header, name, data, or alignment padding;
/// - malformed header (non-hex field, zero `namesize`, empty or
///   non-NUL-terminated or interior-NUL name);
/// - a clean end of buffer before any `TRAILER!!!` entry;
/// - nonzero bytes after the trailer entry (trailing garbage; the
///   zero block padding cpio writers emit after the trailer, as in
///   the repo payload, is accepted);
/// - no regular-file entry named `init` or `./init` (a directory or
///   symlink of that name does not count).
///
/// Executable-bit checks on `/init` are deliberately not made here;
/// the kernel's own exec of PID 1 remains the authority on that.
pub fn validate_linux_initramfs(initramfs: &[u8]) -> Result<(), LinuxBootError> {
    if initramfs.is_empty() {
        return Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"));
    }
    if initramfs.starts_with(&INITRAMFS_GZIP_MAGIC) {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs is gzip-compressed, expected uncompressed newc",
        ));
    }

    let mut offset: usize = 0;
    let mut found_init = false;
    loop {
        if offset == initramfs.len() {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs missing TRAILER!!!",
            ));
        }
        let remaining = initramfs.len() - offset;
        // Magic first (when 6 bytes are available) so a short non-newc
        // buffer is refused as "not newc", not merely truncated.
        if remaining >= INITRAMFS_NEWC_MAGIC.len()
            && &initramfs[offset..offset + INITRAMFS_NEWC_MAGIC.len()] != INITRAMFS_NEWC_MAGIC
        {
            return Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"));
        }
        if remaining < NEWC_HEADER_SIZE {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is truncated",
            ));
        }
        let header = &initramfs[offset..offset + NEWC_HEADER_SIZE];
        // Validate all thirteen hex fields; keep mode/filesize/namesize.
        let mut fields = [0u32; 13];
        for (index, slot) in fields.iter_mut().enumerate() {
            let field = &header[6 + index * 8..6 + (index + 1) * 8];
            *slot = parse_newc_hex_field(field).ok_or(LinuxBootError::InvalidLinuxPayload(
                "initramfs is malformed",
            ))?;
        }
        let mode = fields[1];
        let filesize = fields[6] as usize;
        let namesize = fields[11] as usize;
        if namesize == 0 {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is malformed",
            ));
        }
        let name_start = offset + NEWC_HEADER_SIZE;
        let name_end =
            name_start
                .checked_add(namesize)
                .ok_or(LinuxBootError::InvalidLinuxPayload(
                    "initramfs is truncated",
                ))?;
        if name_end > initramfs.len() {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is truncated",
            ));
        }
        let name_with_nul = &initramfs[name_start..name_end];
        if name_with_nul[name_with_nul.len() - 1] != 0 {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is malformed",
            ));
        }
        let name = &name_with_nul[..name_with_nul.len() - 1];
        if name.is_empty() || name.contains(&0) {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is malformed",
            ));
        }

        let header_and_name = NEWC_HEADER_SIZE
            .checked_add(namesize)
            .and_then(align4)
            .ok_or(LinuxBootError::InvalidLinuxPayload(
                "initramfs is truncated",
            ))?;
        let data_start =
            offset
                .checked_add(header_and_name)
                .ok_or(LinuxBootError::InvalidLinuxPayload(
                    "initramfs is truncated",
                ))?;
        let data_end =
            data_start
                .checked_add(filesize)
                .ok_or(LinuxBootError::InvalidLinuxPayload(
                    "initramfs is truncated",
                ))?;
        if data_end > initramfs.len() {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is truncated",
            ));
        }
        let data_padded = align4(filesize).ok_or(LinuxBootError::InvalidLinuxPayload(
            "initramfs is truncated",
        ))?;
        let next_offset =
            data_start
                .checked_add(data_padded)
                .ok_or(LinuxBootError::InvalidLinuxPayload(
                    "initramfs is truncated",
                ))?;
        if next_offset > initramfs.len() {
            return Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs is truncated",
            ));
        }

        if name == INITRAMFS_TRAILER {
            if initramfs[next_offset..].iter().any(|&byte| byte != 0) {
                return Err(LinuxBootError::InvalidLinuxPayload(
                    "initramfs has trailing garbage after TRAILER!!!",
                ));
            }
            break;
        }
        if newc_name_is_init(name) && mode & NEWC_MODE_FILE_TYPE_MASK == NEWC_MODE_REGULAR_FILE {
            found_init = true;
        }
        offset = next_offset;
    }

    if !found_init {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing /init entry",
        ));
    }
    Ok(())
}

/// Env var naming the bzImage to embed when the
/// `linux-guest-embedded-payload` feature is enabled. Single definition,
/// shared by the build script (`kernel/build.rs` includes this module)
/// and the launch scripts' exported variables (blocker B1).
pub const LINUX_PAYLOAD_BZIMAGE_ENV: &str = "VERIDIAN_LINUX_BZIMAGE";

/// Env var naming the initramfs to embed; see
/// [`LINUX_PAYLOAD_BZIMAGE_ENV`].
pub const LINUX_PAYLOAD_INITRAMFS_ENV: &str = "VERIDIAN_LINUX_INITRAMFS";

/// Default repo payload paths, relative to the kernel crate directory
/// (`kernel/`). The build script joins them onto `CARGO_MANIFEST_DIR`;
/// the KVM launch script (which runs from the workspace root) defaults
/// to `kernel/` + these paths, so build and runtime agree on one
/// default payload (blocker B1).
pub const LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL: &str = "payloads/linux/bzImage";
pub const LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL: &str = "payloads/linux/initramfs.cpio";

/// Guest RAM layout the payload must fit (blockers B1/B3). The VMX
/// layout owns the authoritative GPAs (`vmx.rs` `LINUX_KERNEL_GPA`,
/// `LINUX_INITRAMFS_GPA`, `LINUX_GUEST_RAM_MIB`); these mirrors exist so
/// the relocation-aware fit bound below (and the build script, which
/// includes this module verbatim) can refuse a payload before it is
/// copied into the kernel image, and a host source-pin test fails if
/// the two definitions drift. There are deliberately no standalone
/// per-payload size-cap constants: with `kernel_alignment`
/// relocation and the `init_size` runtime span, the largest fitting
/// protected payload or initramfs depends on the header, so any
/// fixed window (the pre-Wave-12 48 MiB / 64 MiB base-window caps)
/// accepts some payloads preparation refuses and refuses some it
/// accepts. The one shared bound is
/// [`linux_guest_payload_load_gpas`].
pub const LINUX_GUEST_KERNEL_GPA: u64 = 0x0100_0000;
/// Base (floor) initramfs GPA: the load GPA
/// [`linux_guest_initramfs_load_gpa`] chooses is this value or the
/// next [`LINUX_GUEST_INITRAMFS_ALIGN`] boundary past the kernel
/// runtime span, whichever is higher, so payloads whose kernel fits
/// under the base keep this historical fixed GPA.
pub const LINUX_GUEST_INITRAMFS_GPA: u64 = 0x0400_0000;
/// Alignment of a relocated initramfs GPA: 1 MiB, matching the
/// existing 1 MiB-aligned kernel/initramfs layout GPAs above
/// (`0x0100_0000`, `0x0400_0000`, and the 128 MiB RAM end).
pub const LINUX_GUEST_INITRAMFS_ALIGN: u64 = 1024 * 1024;
pub const LINUX_GUEST_RAM_SIZE: u64 = 128 * 1024 * 1024;

/// End of guest RAM (GPAs are RAM-contiguous from 0): the bound the
/// relocated kernel load must fit (`vmx.rs` `GuestMemory`
/// `total_size` / `contains_range`).
pub const LINUX_GUEST_RAM_END: u64 = LINUX_GUEST_RAM_SIZE;

/// The single shared RAM-fit bound for a kernel + initramfs pair
/// (blockers B1/B3): the relocated kernel load GPA
/// ([`linux_guest_kernel_load_gpa`]) and the initramfs GPA chosen
/// after the kernel runtime span
/// ([`linux_guest_initramfs_load_gpa`]), accepting exactly the
/// payload shapes whose kernel span at the relocated GPA and whose
/// initramfs after that span both end at or before
/// [`LINUX_GUEST_RAM_END`]. Guest preparation
/// (`validate_linux_payload`, and the VMX/SVM load path through the
/// same two helpers) and the build-time caps
/// ([`validate_linux_payload_sizes`]) compose this one expression,
/// so a payload the build accepts is exactly a payload preparation
/// accepts — in neither direction can they disagree.
pub fn linux_guest_payload_load_gpas(
    header: &BzImageHeader,
    initramfs_bytes: u64,
) -> Result<(u64, u64), LinuxBootError> {
    let kernel_gpa = linux_guest_kernel_load_gpa(header)?;
    let initramfs_gpa = linux_guest_initramfs_load_gpa(header, kernel_gpa, initramfs_bytes)?;
    Ok((kernel_gpa, initramfs_gpa))
}

/// How the embedded payload paths were selected (blocker B1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxPayloadSelection<'a> {
    /// Both env vars were set and name existing files.
    Env {
        bzimage: &'a str,
        initramfs: &'a str,
    },
    /// Both env vars were unset and the default repo payload exists.
    Default {
        bzimage: &'a str,
        initramfs: &'a str,
    },
}

impl<'a> LinuxPayloadSelection<'a> {
    pub fn bzimage(&self) -> &'a str {
        match *self {
            Self::Env { bzimage, .. } | Self::Default { bzimage, .. } => bzimage,
        }
    }

    pub fn initramfs(&self) -> &'a str {
        match *self {
            Self::Env { initramfs, .. } | Self::Default { initramfs, .. } => initramfs,
        }
    }

    pub fn from_env(&self) -> bool {
        matches!(self, Self::Env { .. })
    }
}

/// Payload-selection failures. Data only; the build script formats the
/// actionable message (it owns the default-path strings it passed in).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxPayloadSelectionError<'a> {
    /// Exactly one env var is set; env and default paths are never mixed.
    IncompleteEnv { missing_env_var: &'static str },
    /// An env var names a path that is not an existing file.
    EnvPathMissing {
        env_var: &'static str,
        path: &'a str,
    },
    /// Env vars unset and the default payload is not (fully) present.
    NoPayload,
    /// The kernel runtime span at its relocated load GPA ends past
    /// guest RAM end. `span_bytes` is `max(protected_bytes,
    /// init_size)`, the span the shared fit bound placed at the
    /// relocated GPA.
    OversizeBzImage {
        protected_bytes: u64,
        span_bytes: u64,
    },
    /// The initramfs does not fit at the GPA chosen after the
    /// relocated kernel span: `max_initramfs_bytes` is the largest
    /// initramfs that fits at that GPA inside guest RAM.
    OversizeInitramfs {
        initramfs_bytes: u64,
        max_initramfs_bytes: u64,
    },
}

fn payload_env_value(value: Option<&str>) -> Option<&str> {
    // An empty env value counts as unset, so `VAR=` in a shell profile
    // or CI template falls back to the default payload instead of
    // naming the empty path.
    value.filter(|value| !value.is_empty())
}

/// Resolve the embedded-payload paths: the single selection definition
/// shared by `kernel/build.rs` (which passes the real env values and a
/// filesystem `exists` probe) and the host tests (which pass fakes).
///
/// Precedence: both env vars set (and naming existing files) wins;
/// exactly one set is an error rather than a silent mix with the
/// defaults; both unset falls back to the default repo payload.
pub fn resolve_linux_payload_selection<'a>(
    env_bzimage: Option<&'a str>,
    env_initramfs: Option<&'a str>,
    default_bzimage: &'a str,
    default_initramfs: &'a str,
    exists: impl Fn(&str) -> bool,
) -> Result<LinuxPayloadSelection<'a>, LinuxPayloadSelectionError<'a>> {
    let env_bzimage = payload_env_value(env_bzimage);
    let env_initramfs = payload_env_value(env_initramfs);
    match (env_bzimage, env_initramfs) {
        (Some(bzimage), Some(initramfs)) => {
            if !exists(bzimage) {
                return Err(LinuxPayloadSelectionError::EnvPathMissing {
                    env_var: LINUX_PAYLOAD_BZIMAGE_ENV,
                    path: bzimage,
                });
            }
            if !exists(initramfs) {
                return Err(LinuxPayloadSelectionError::EnvPathMissing {
                    env_var: LINUX_PAYLOAD_INITRAMFS_ENV,
                    path: initramfs,
                });
            }
            Ok(LinuxPayloadSelection::Env { bzimage, initramfs })
        }
        (Some(_), None) => Err(LinuxPayloadSelectionError::IncompleteEnv {
            missing_env_var: LINUX_PAYLOAD_INITRAMFS_ENV,
        }),
        (None, Some(_)) => Err(LinuxPayloadSelectionError::IncompleteEnv {
            missing_env_var: LINUX_PAYLOAD_BZIMAGE_ENV,
        }),
        (None, None) => {
            if exists(default_bzimage) && exists(default_initramfs) {
                Ok(LinuxPayloadSelection::Default {
                    bzimage: default_bzimage,
                    initramfs: default_initramfs,
                })
            } else {
                Err(LinuxPayloadSelectionError::NoPayload)
            }
        }
    }
}

/// Refuse payloads that cannot fit guest RAM, before they are
/// copied into the kernel image. The header (already validated by
/// the caller, normally through [`BzImageHeader::parse`]) carries
/// everything the bound needs — protected-mode size, `init_size`
/// runtime span, and `kernel_alignment` — and the fit itself is the
/// single shared expression [`linux_guest_payload_load_gpas`] that
/// guest preparation composes, so this build-time check accepts
/// exactly the payloads preparation accepts (blockers B1/B3). The
/// kernel-stage refusal maps to [`LinuxPayloadSelectionError::OversizeBzImage`]
/// carrying the protected bytes and the full runtime span; the
/// initramfs-stage refusal maps to
/// [`LinuxPayloadSelectionError::OversizeInitramfs`] carrying the
/// largest initramfs that fits at the GPA chosen after the
/// relocated kernel span. An empty initramfs is refused through the
/// same placement helper preparation uses (the build script refuses
/// empty files earlier with its own message).
pub fn validate_linux_payload_sizes(
    header: &BzImageHeader,
    initramfs_bytes: u64,
) -> Result<(), LinuxPayloadSelectionError<'static>> {
    match linux_guest_payload_load_gpas(header, initramfs_bytes) {
        Ok(_) => Ok(()),
        Err(LinuxBootError::InvalidBzImage(_)) => {
            Err(LinuxPayloadSelectionError::OversizeBzImage {
                protected_bytes: header.protected_mode_size as u64,
                span_bytes: linux_guest_kernel_span(header),
            })
        }
        Err(LinuxBootError::InvalidLinuxPayload(_)) => {
            // The kernel stage already fit, so the chosen initramfs
            // GPA is the one a 1-byte probe of the same helper
            // returns — unless even 1 byte overflows RAM end, in
            // which case the GPA is RAM end itself and the maximum
            // fitting initramfs is 0.
            let max_initramfs_bytes = linux_guest_kernel_load_gpa(header)
                .ok()
                .and_then(|kernel_gpa| linux_guest_initramfs_load_gpa(header, kernel_gpa, 1).ok())
                .map(|initramfs_gpa| LINUX_GUEST_RAM_END.saturating_sub(initramfs_gpa))
                .unwrap_or(0);
            Err(LinuxPayloadSelectionError::OversizeInitramfs {
                initramfs_bytes,
                max_initramfs_bytes,
            })
        }
    }
}

fn slice_contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.len() < needle.len() {
        return false;
    }
    let last = haystack.len() - needle.len();
    let mut index = 0;
    while index <= last {
        if &haystack[index..index + needle.len()] == needle {
            return true;
        }
        index += 1;
    }
    false
}

/// Legacy PIC1 vector base before any ICW2 remap (IRQ0 = 0x08).
pub const LINUX_PIC1_DEFAULT_BASE: u8 = 0x08;
/// RFLAGS.IF bit: the guest can take a maskable interrupt.
pub const LINUX_RFLAGS_IF: u64 = 1 << 9;

/// Shared PIC1/PIT-channel-0 state for the Linux guest timer
/// wake path (wave47 lane4).
///
/// Why this exists: the SVM backend already wakes a halted
/// Linux guest by injecting IRQ0 when interrupts are enabled,
/// IRQ0 is unmasked in PIC1, and PIT channel 0 was programmed
/// (`svm.rs` HLT exit). The VMX backend instead stopped the
/// guest on every HLT exit and tracked neither the PIC1
/// vector base nor PIT programming, so an Intel host could
/// never deliver the timer interrupt Linux idle/delay paths
/// wait for — a concrete pre-`/init` blocker asymmetry. This
/// type is the single host-testable definition of that state
/// and decision; backends only feed it port writes and act
/// on `timer_wake_vector`.
///
/// PIC1 init tracking is a real ICW sequence, not a value
/// heuristic (the SVM backend's former heuristic
/// misclassified mask writes such as 0xf8/0x20 as a vector
/// base; both backends now feed this state): an ICW1
/// command write (bit 4 set) starts the init sequence —
/// ICW2 (vector base) next, then ICW3 when cascaded
/// (ICW1 SNGL clear), then ICW4 when ICW1 IC4 is set, as
/// Linux `init_8259A` writes them — and only after the
/// sequence completes do data writes set the interrupt
/// mask, until the next ICW1. EOI and other command
/// writes do not disturb the sequence. PIT channel 0
/// counts as programmed after the second data write (the
/// lo/hi reload pair Linux writes), mirroring SVM.
/// What a PIC1 data-port write was consumed as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxPic1DataWrite {
    /// ICW2: vector base updated.
    VectorBase,
    /// ICW3/ICW4 init byte: neither base nor mask.
    InitByte,
    /// Interrupt mask updated.
    Mask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinuxPicPitState {
    pub pic1_mask: u8,
    pub pic1_base: u8,
    /// Init-sequence stage: 0 = data writes are the mask,
    /// 1 = expecting ICW2, 2 = expecting ICW3, 3 = ICW4.
    icw_stage: u8,
    icw_need_icw3: bool,
    icw_need_icw4: bool,
    pit_ch0_latch_write: bool,
    pub pit_ch0_programmed: bool,
}

impl LinuxPicPitState {
    pub const fn new() -> Self {
        Self {
            pic1_mask: 0xff,
            pic1_base: LINUX_PIC1_DEFAULT_BASE,
            icw_stage: 0,
            icw_need_icw3: false,
            icw_need_icw4: false,
            pit_ch0_latch_write: false,
            pit_ch0_programmed: false,
        }
    }

    /// PIC1 command-port write (0x20). Only ICW1 (bit 4 set)
    /// changes state: it starts an init sequence (ICW2 next,
    /// ICW3 unless SNGL, ICW4 if IC4) and resets the mask.
    /// Deliberate divergence from the Intel 8259 datasheet,
    /// which clears the IMR (0x00) on ICW1: we reset to
    /// all-masked (0xff), fail-closed. The only consumer of
    /// this mask is the synthetic HLT timer wake, which must
    /// never fire before the guest has finished PIC init and
    /// written its real mask — Linux `init_8259A` writes the
    /// cached mask right after ICW4, so 0xff costs nothing
    /// and a guest that halts mid-init stays stopped.
    pub fn pic1_cmd_write(&mut self, value: u8) {
        if value & 0x10 != 0 {
            self.icw_stage = 1;
            self.icw_need_icw3 = value & 0x02 == 0;
            self.icw_need_icw4 = value & 0x01 != 0;
            self.pic1_mask = 0xff;
        }
    }

    /// PIC1 data-port write (0x21): ICW2 when an init
    /// sequence is armed, otherwise the interrupt mask.
    /// Reports what the write was consumed as — callers
    /// use this only for logging.
    pub fn pic1_data_write(&mut self, value: u8) -> LinuxPic1DataWrite {
        match self.icw_stage {
            1 => {
                self.pic1_base = value & 0xf8;
                self.icw_stage = if self.icw_need_icw3 {
                    2
                } else if self.icw_need_icw4 {
                    3
                } else {
                    0
                };
                LinuxPic1DataWrite::VectorBase
            }
            2 => {
                // ICW3 cascade wiring: not the mask.
                self.icw_stage = if self.icw_need_icw4 { 3 } else { 0 };
                LinuxPic1DataWrite::InitByte
            }
            3 => {
                // ICW4 mode byte: not the mask.
                self.icw_stage = 0;
                LinuxPic1DataWrite::InitByte
            }
            _ => {
                self.pic1_mask = value;
                LinuxPic1DataWrite::Mask
            }
        }
    }

    /// PIT channel-0 data write (0x40): the second write
    /// completes the reload pair and marks the timer
    /// programmed. Returns true when this write completed
    /// the pair (callers logging the reload value).
    pub fn pit_ch0_write(&mut self) -> bool {
        if self.pit_ch0_latch_write {
            self.pit_ch0_programmed = true;
            self.pit_ch0_latch_write = false;
            true
        } else {
            self.pit_ch0_latch_write = true;
            false
        }
    }

    /// PIT command write selecting channel 0 lo/hi access:
    /// the next data write starts a fresh reload pair.
    /// Does not clear `pit_ch0_programmed` (a programmed
    /// timer stays programmed across reprogramming).
    pub fn pit_ch0_reset_latch(&mut self) {
        self.pit_ch0_latch_write = false;
    }

    /// Vector to inject to wake a halted guest, or `None`
    /// when the guest must stay stopped: interrupts disabled
    /// in guest RFLAGS, IRQ0 masked in PIC1, or PIT channel
    /// 0 never programmed. Same three gates as SVM.
    pub fn timer_wake_vector(&self, guest_rflags: u64) -> Option<u8> {
        if guest_rflags & LINUX_RFLAGS_IF == 0 {
            return None;
        }
        if self.pic1_mask & 1 != 0 {
            return None;
        }
        if !self.pit_ch0_programmed {
            return None;
        }
        Some(self.pic1_base)
    }
}

impl Default for LinuxPicPitState {
    fn default() -> Self {
        Self::new()
    }
}

/// VMCS VM-entry interruption-information field encoding for
/// a maskable external interrupt: valid (bit 31), type 0
/// (external interrupt, bits 10:8), vector in bits 7:0, no
/// error code (bit 11 clear). The caller must clear the
/// field before the next VM entry that should not inject,
/// or the same vector would be delivered again.
pub fn linux_vmx_entry_intr_info(vector: u8) -> u32 {
    (1 << 31) | u32::from(vector)
}

/// Guest-progress bits for the Linux smoke stop/budget log
/// lines, shared by both backends so a serial capture alone
/// distinguishes host exit-budget exhaustion (guest still
/// making progress, no failure) from a guest failure or
/// panic. Bit meanings are stable: append only.
pub const LINUX_PROGRESS_UART: u32 = 1 << 0;
pub const LINUX_PROGRESS_VERSION: u32 = 1 << 1;
pub const LINUX_PROGRESS_INIT: u32 = 1 << 2;
pub const LINUX_PROGRESS_PANIC: u32 = 1 << 3;
pub const LINUX_PROGRESS_HLT: u32 = 1 << 4;

pub const fn linux_progress_bits(
    uart_output_seen: bool,
    linux_version_seen: bool,
    init_reached: bool,
    guest_panic_seen: bool,
    hlt_seen: bool,
) -> u32 {
    (if uart_output_seen {
        LINUX_PROGRESS_UART
    } else {
        0
    }) | (if linux_version_seen {
        LINUX_PROGRESS_VERSION
    } else {
        0
    }) | (if init_reached {
        LINUX_PROGRESS_INIT
    } else {
        0
    }) | (if guest_panic_seen {
        LINUX_PROGRESS_PANIC
    } else {
        0
    }) | (if hlt_seen { LINUX_PROGRESS_HLT } else { 0 })
}
