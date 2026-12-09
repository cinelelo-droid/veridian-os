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
//! repo paths, size caps; blocker B1): `kernel/build.rs` includes this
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
pub const BZ_MIN_HEADER_SIZE: usize = 0x0218;
pub const BZ_DEFAULT_SETUP_SECTS: usize = 4;

/// Lowest boot protocol whose header carries the `kernel_alignment`
/// field at [`BZ_KERNEL_ALIGNMENT_OFF`]. Older protocols have no such
/// field; the parsed value is then reported as 0 (absent).
pub const BZ_MIN_PROTOCOL_WITH_KERNEL_ALIGNMENT: u16 = 0x0205;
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

        Ok(Self {
            setup_sects,
            protocol_version,
            loadflags: image[BZ_LOADFLAGS_OFF],
            code32_start,
            kernel_alignment,
            protected_mode_offset,
            protected_mode_size: image.len() - protected_mode_offset,
        })
    }
}

/// Full payload validation (blocker B2): the bzImage boot header is
/// parsed here — bounds-checked, with typed `InvalidBzImage` refusals
/// for truncated headers, boot protocol below 0x0200, a missing
/// protected-mode payload, a zero or beyond-image `code32_start`, and
/// a missing/invalid `kernel_alignment` when the protocol carries the
/// field — and the Embedded source additionally requires a strict
/// uncompressed-newc initramfs (see [`validate_linux_initramfs`]). The
/// Mock source still skips only the initramfs check; its header is
/// parsed like any other. Guest preparation may re-parse to recover
/// the header values, but validation no longer depends on it to catch
/// a corrupt header.
pub fn validate_linux_payload(payload: LinuxPayload) -> Result<(), LinuxBootError> {
    if payload.bz_image.is_empty() {
        return Err(LinuxBootError::InvalidLinuxPayload("bzImage is empty"));
    }
    BzImageHeader::parse(payload.bz_image)?;
    match payload.source {
        LinuxPayloadSource::Embedded => match payload.initramfs {
            Some(initramfs) => validate_linux_initramfs(initramfs)?,
            None => return Err(LinuxBootError::InvalidLinuxPayload("initramfs missing")),
        },
        LinuxPayloadSource::Mock => {}
    }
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

/// Guest RAM layout the payload sizes must fit (blocker B1 oversize
/// refusal, derived ahead of guest preparation). The VMX layout owns
/// the authoritative GPAs (`vmx.rs` `LINUX_KERNEL_GPA`,
/// `LINUX_INITRAMFS_GPA`, `LINUX_GUEST_RAM_MIB`); these mirrors exist so
/// the build script can refuse an oversize payload before copying it,
/// and a host source-pin test fails if the two definitions drift.
pub const LINUX_GUEST_KERNEL_GPA: u64 = 0x0100_0000;
pub const LINUX_GUEST_INITRAMFS_GPA: u64 = 0x0400_0000;
pub const LINUX_GUEST_RAM_SIZE: u64 = 128 * 1024 * 1024;

/// Largest protected-mode payload that fits between the kernel GPA and
/// the initramfs GPA (48 MiB on the current layout).
pub const LINUX_PAYLOAD_MAX_PROTECTED_BYTES: u64 =
    LINUX_GUEST_INITRAMFS_GPA - LINUX_GUEST_KERNEL_GPA;

/// Largest initramfs that fits inside the guest RAM window after its
/// GPA (64 MiB on the current layout).
pub const LINUX_PAYLOAD_MAX_INITRAMFS_BYTES: u64 = LINUX_GUEST_RAM_SIZE - LINUX_GUEST_INITRAMFS_GPA;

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
    /// Protected-mode payload exceeds the space before the initramfs GPA.
    OversizeBzImage { protected_bytes: u64 },
    /// Initramfs exceeds the guest RAM window after its GPA.
    OversizeInitramfs { initramfs_bytes: u64 },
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

/// Refuse payloads that cannot fit the fixed guest layout, before they
/// are copied into the kernel image. `protected_bytes` is the bzImage
/// size minus its protected-mode offset (the header fields are already
/// validated by the caller). Guest preparation re-checks the same
/// ranges against the authoritative layout (blocker B3).
pub fn validate_linux_payload_sizes(
    protected_bytes: u64,
    initramfs_bytes: u64,
) -> Result<(), LinuxPayloadSelectionError<'static>> {
    if protected_bytes > LINUX_PAYLOAD_MAX_PROTECTED_BYTES {
        return Err(LinuxPayloadSelectionError::OversizeBzImage { protected_bytes });
    }
    if initramfs_bytes > LINUX_PAYLOAD_MAX_INITRAMFS_BYTES {
        return Err(LinuxPayloadSelectionError::OversizeInitramfs { initramfs_bytes });
    }
    Ok(())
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
