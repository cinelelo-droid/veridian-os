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
pub const BZ_MIN_HEADER_SIZE: usize = 0x0218;
pub const BZ_DEFAULT_SETUP_SECTS: usize = 4;
pub const INITRAMFS_NEWC_MAGIC: &[u8] = b"070701";
pub const INITRAMFS_TRAILER: &[u8] = b"TRAILER!!!";
pub const MOCK_BZIMAGE_SETUP_SECTS: usize = 4;
pub const MOCK_BZIMAGE_PROTECTED_OFFSET: usize = (MOCK_BZIMAGE_SETUP_SECTS + 1) * 512;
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
    image[BZ_CODE32_START_OFF] = 0x00;
    image[BZ_CODE32_START_OFF + 1] = 0x00;
    image[BZ_CODE32_START_OFF + 2] = 0x00;
    image[BZ_CODE32_START_OFF + 3] = 0x01;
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

        Ok(Self {
            setup_sects,
            protocol_version,
            loadflags: image[BZ_LOADFLAGS_OFF],
            code32_start,
            protected_mode_offset,
            protected_mode_size: image.len() - protected_mode_offset,
        })
    }
}

pub fn validate_linux_payload(payload: LinuxPayload) -> Result<(), LinuxBootError> {
    if payload.bz_image.is_empty() {
        return Err(LinuxBootError::InvalidLinuxPayload("bzImage is empty"));
    }
    match payload.source {
        LinuxPayloadSource::Embedded => match payload.initramfs {
            Some(initramfs) => validate_linux_initramfs(initramfs)?,
            None => return Err(LinuxBootError::InvalidLinuxPayload("initramfs missing")),
        },
        LinuxPayloadSource::Mock => {}
    }
    Ok(())
}

pub fn validate_linux_initramfs(initramfs: &[u8]) -> Result<(), LinuxBootError> {
    if initramfs.is_empty() {
        return Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"));
    }
    if !initramfs.starts_with(INITRAMFS_NEWC_MAGIC) {
        return Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"));
    }
    if !slice_contains(initramfs, INITRAMFS_TRAILER) {
        return Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing TRAILER!!!",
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
