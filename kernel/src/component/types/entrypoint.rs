//! Entrypoint declarations (not execution authority).

use super::error::{saturating_observed_len, EnumError, IdError};
use super::ExecutionBackend;

/// Maximum native symbol length.
pub const MAX_NATIVE_SYMBOL_BYTES: u8 = 64;
/// Maximum Linux guest executable path length.
pub const MAX_LINUX_EXECUTABLE_BYTES: u8 = 192;

const SYM_BUF: usize = 64;
const PATH_BUF: usize = 192;

/// Closed entrypoint kinds for schema v1.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EntrypointKind {
    /// Native binary symbol.
    NativeSymbol = 1,
    /// Executable path inside a Linux guest filesystem.
    LinuxExecutable = 2,
}

impl EntrypointKind {
    /// Persistent discriminant.
    pub const fn discriminant(self) -> u8 {
        self as u8
    }

    /// Canonical name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NativeSymbol => "native_symbol",
            Self::LinuxExecutable => "linux_executable",
        }
    }

    /// Parse canonical name only.
    pub fn parse_name(name: &str) -> Result<Self, EnumError> {
        if name.is_empty() {
            return Err(EnumError::Empty);
        }
        match name {
            "native_symbol" => Ok(Self::NativeSymbol),
            "linux_executable" => Ok(Self::LinuxExecutable),
            _ => Err(EnumError::UnknownName),
        }
    }
}

/// Validated native entry symbol.
#[derive(Clone, Copy, Eq)]
pub struct NativeSymbol {
    bytes: [u8; SYM_BUF],
    len: u8,
}

impl PartialEq for NativeSymbol {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl core::fmt::Debug for NativeSymbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("NativeSymbol").field(&self.as_str()).finish()
    }
}

impl NativeSymbol {
    /// Validate a native symbol.
    pub fn new(input: &str) -> Result<Self, IdError> {
        let raw = input.as_bytes();
        if raw.is_empty() {
            return Err(IdError::Empty);
        }
        if raw.len() > MAX_NATIVE_SYMBOL_BYTES as usize {
            let (observed_len, length_saturated) = saturating_observed_len(raw.len());
            return Err(IdError::TotalTooLong {
                observed_len,
                length_saturated,
                max: u16::from(MAX_NATIVE_SYMBOL_BYTES),
            });
        }
        let first = raw[0];
        if !(first.is_ascii_alphabetic() || first == b'_') {
            return Err(IdError::InvalidCharacter {
                index: 0,
                byte: first,
            });
        }
        for (i, &b) in raw.iter().enumerate().skip(1) {
            if !(b.is_ascii_alphanumeric() || b == b'_') {
                return Err(IdError::InvalidCharacter {
                    index: i as u16,
                    byte: b,
                });
            }
        }
        let mut bytes = [0u8; SYM_BUF];
        bytes[..raw.len()].copy_from_slice(raw);
        Ok(Self {
            bytes,
            len: raw.len() as u8,
        })
    }

    /// Length in bytes.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// True if empty (never for validated values).
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// ASCII str.
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).expect("NativeSymbol invariant: ASCII UTF-8")
    }
}

/// Path inside a Linux guest filesystem (never a host path).
#[derive(Clone, Copy, Eq)]
pub struct LinuxGuestExecutable {
    bytes: [u8; PATH_BUF],
    len: u8,
}

impl PartialEq for LinuxGuestExecutable {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl core::fmt::Debug for LinuxGuestExecutable {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("LinuxGuestExecutable")
            .field(&self.as_str())
            .finish()
    }
}

impl LinuxGuestExecutable {
    /// Validate a guest absolute path.
    ///
    /// Segment indices are zero-based. An empty slot after N complete segments
    /// (including a trailing `/`) has `segment_index = N`. Byte `index` points at
    /// the `/` that opens the empty slot, or the start of `.` / `..`.
    pub fn new(input: &str) -> Result<Self, IdError> {
        let raw = input.as_bytes();
        // Empty input only — a lone `/` is an empty first segment (index 0).
        if raw.is_empty() {
            return Err(IdError::TotalTooShort { len: 0, min: 2 });
        }
        if raw.len() > MAX_LINUX_EXECUTABLE_BYTES as usize {
            let (observed_len, length_saturated) = saturating_observed_len(raw.len());
            return Err(IdError::TotalTooLong {
                observed_len,
                length_saturated,
                max: u16::from(MAX_LINUX_EXECUTABLE_BYTES),
            });
        }
        if raw[0] != b'/' {
            return Err(IdError::InvalidCharacter {
                index: 0,
                byte: raw[0],
            });
        }

        let mut i = 1usize;
        let mut segment_index: u8 = 0;
        let mut seg_start = 1usize;
        while i <= raw.len() {
            let at_end = i == raw.len();
            let is_slash = !at_end && raw[i] == b'/';
            if at_end || is_slash {
                if i == seg_start {
                    let idx = if at_end {
                        (raw.len() - 1) as u16
                    } else {
                        i as u16
                    };
                    return Err(IdError::EmptySegment {
                        segment_index,
                        index: idx,
                    });
                }
                let seg = &raw[seg_start..i];
                if seg == b"." || seg == b".." {
                    return Err(IdError::DotSegment {
                        segment_index,
                        index: seg_start as u16,
                    });
                }
                for (off, &b) in seg.iter().enumerate() {
                    if !is_path_segment_byte(b) {
                        return Err(IdError::InvalidCharacter {
                            index: (seg_start + off) as u16,
                            byte: b,
                        });
                    }
                }
                segment_index = segment_index.saturating_add(1);
                if is_slash {
                    i += 1;
                    seg_start = i;
                    continue;
                }
                break;
            }
            if raw[i] == b'\\' || raw[i] < 0x20 || raw[i] == 0x7f {
                return Err(IdError::InvalidCharacter {
                    index: i as u16,
                    byte: raw[i],
                });
            }
            i += 1;
        }

        let mut bytes = [0u8; PATH_BUF];
        bytes[..raw.len()].copy_from_slice(raw);
        Ok(Self {
            bytes,
            len: raw.len() as u8,
        })
    }

    /// Length in bytes.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// True if empty (never for validated values).
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// ASCII str.
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).expect("LinuxGuestExecutable invariant: ASCII UTF-8")
    }
}

fn is_path_segment_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-')
}

/// Source entrypoint declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceEntrypoint {
    /// Native symbol entry.
    Native(NativeSymbol),
    /// Linux guest executable path.
    Linux(LinuxGuestExecutable),
}

impl SourceEntrypoint {
    /// Kind of this entrypoint.
    pub const fn kind(self) -> EntrypointKind {
        match self {
            Self::Native(_) => EntrypointKind::NativeSymbol,
            Self::Linux(_) => EntrypointKind::LinuxExecutable,
        }
    }

    /// Target string (symbol or guest path).
    pub fn target_str(&self) -> &str {
        match self {
            Self::Native(s) => s.as_str(),
            Self::Linux(p) => p.as_str(),
        }
    }

    /// Structural compatibility with an execution backend.
    pub fn compatible_with(self, backend: ExecutionBackend) -> bool {
        matches!(
            (backend, self),
            (ExecutionBackend::Native, Self::Native(_))
                | (ExecutionBackend::LinuxGuest, Self::Linux(_))
        )
    }

    /// Construct from kind + target string with validation.
    pub fn from_kind_target(kind: EntrypointKind, target: &str) -> Result<Self, IdError> {
        match kind {
            EntrypointKind::NativeSymbol => Ok(Self::Native(NativeSymbol::new(target)?)),
            EntrypointKind::LinuxExecutable => Ok(Self::Linux(LinuxGuestExecutable::new(target)?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_and_linux_ok() {
        assert!(NativeSymbol::new("main").is_ok());
        assert!(NativeSymbol::new("_start").is_ok());
        assert!(NativeSymbol::new("AudioServiceMain").is_ok());
        assert!(LinuxGuestExecutable::new("/usr/bin/example").is_ok());
        assert!(LinuxGuestExecutable::new("/opt/veridian/example-app").is_ok());
    }

    #[test]
    fn linux_rejects_traversal() {
        assert!(LinuxGuestExecutable::new("example").is_err());
        assert!(LinuxGuestExecutable::new("/").is_err());
        assert!(LinuxGuestExecutable::new("/usr/bin/").is_err());
        assert!(LinuxGuestExecutable::new("/usr//bin/example").is_err());
        assert!(LinuxGuestExecutable::new("/usr/../bin/example").is_err());
        assert!(LinuxGuestExecutable::new("/usr/./bin/example").is_err());
        assert!(LinuxGuestExecutable::new(r"C:\example.exe").is_err());
    }

    #[test]
    fn trailing_slash_segment_index() {
        // Zero-based segments; empty slot after N complete segments has index N.
        match LinuxGuestExecutable::new("/") {
            Err(IdError::EmptySegment {
                segment_index: 0,
                index: 0,
            }) => {}
            other => panic!("/ expected EmptySegment 0@0, got {other:?}"),
        }
        match LinuxGuestExecutable::new("/usr/") {
            Err(IdError::EmptySegment {
                segment_index: 1,
                index: 4,
            }) => {}
            other => panic!("/usr/ expected EmptySegment 1@4, got {other:?}"),
        }
        match LinuxGuestExecutable::new("/usr/bin/") {
            Err(IdError::EmptySegment {
                segment_index: 2,
                index: 8,
            }) => {}
            other => panic!("/usr/bin/ expected EmptySegment 2@8, got {other:?}"),
        }
        match LinuxGuestExecutable::new("/usr//bin") {
            Err(IdError::EmptySegment {
                segment_index: 1,
                index: 5,
            }) => {}
            other => panic!("/usr//bin expected EmptySegment 1@5, got {other:?}"),
        }
        match LinuxGuestExecutable::new("//usr") {
            Err(IdError::EmptySegment {
                segment_index: 0,
                index: 1,
            }) => {}
            other => panic!("//usr expected EmptySegment 0@1, got {other:?}"),
        }
        match LinuxGuestExecutable::new("/usr/./bin") {
            Err(IdError::DotSegment {
                segment_index: 1,
                index: 5,
            }) => {}
            other => panic!("/usr/./bin expected DotSegment 1@5, got {other:?}"),
        }
        match LinuxGuestExecutable::new("/usr/../bin") {
            Err(IdError::DotSegment {
                segment_index: 1,
                index: 5,
            }) => {}
            other => panic!("/usr/../bin expected DotSegment 1@5, got {other:?}"),
        }
    }

    #[test]
    fn backend_matrix() {
        let n = SourceEntrypoint::Native(NativeSymbol::new("main").unwrap());
        let l = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/x").unwrap());
        assert!(n.compatible_with(ExecutionBackend::Native));
        assert!(!n.compatible_with(ExecutionBackend::LinuxGuest));
        assert!(l.compatible_with(ExecutionBackend::LinuxGuest));
        assert!(!l.compatible_with(ExecutionBackend::Native));
    }
}
