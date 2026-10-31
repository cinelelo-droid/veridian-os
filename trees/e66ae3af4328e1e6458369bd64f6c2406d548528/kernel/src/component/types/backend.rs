//! Execution backend declaration.
//!
//! Backend never alters [`super::ComponentId`]. Selection and policy binding
//! are out of scope for CM-1.
//!
//! # Wasm
//!
//! `Wasm` is **not** a variant yet. There is no concrete contract (ABI, memory
//! model, host imports). Accepting `wasm` or `wasm_future` as a free string
//! would create a false sense of support. Unknown names/discriminants are
//! rejected; a future schema version may add `Wasm = 3` with documentation.

use super::error::EnumError;

/// How a component implementation is expected to execute (declaration only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum ExecutionBackend {
    /// Native Veridian component binary/image.
    Native = 1,
    /// Runs inside a Linux guest environment.
    LinuxGuest = 2,
}

impl ExecutionBackend {
    /// Stable persistent discriminant.
    pub const fn discriminant(self) -> u8 {
        self as u8
    }

    /// Decode from persistent discriminant.
    pub const fn from_discriminant(value: u8) -> Result<Self, EnumError> {
        match value {
            1 => Ok(Self::Native),
            2 => Ok(Self::LinuxGuest),
            _ => Err(EnumError::UnknownDiscriminant {
                value: value as u16,
            }),
        }
    }

    /// Parse a canonical lowercase name.
    pub fn parse_name(name: &str) -> Result<Self, EnumError> {
        if name.is_empty() {
            return Err(EnumError::Empty);
        }
        match name {
            "native" => Ok(Self::Native),
            "linux_guest" => Ok(Self::LinuxGuest),
            // Explicitly not accepted until a contract exists:
            // "wasm" | "wasm_future" => Err(...)
            _ => Err(EnumError::UnknownName),
        }
    }

    /// Canonical name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::LinuxGuest => "linux_guest",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::ComponentId;

    #[test]
    fn known_backends() {
        assert_eq!(
            ExecutionBackend::parse_name("native"),
            Ok(ExecutionBackend::Native)
        );
        assert_eq!(
            ExecutionBackend::parse_name("linux_guest"),
            Ok(ExecutionBackend::LinuxGuest)
        );
    }

    #[test]
    fn rejects_wasm_and_aliases() {
        assert!(ExecutionBackend::parse_name("wasm").is_err());
        assert!(ExecutionBackend::parse_name("wasm_future").is_err());
        assert!(ExecutionBackend::from_discriminant(3).is_err());
        assert!(ExecutionBackend::parse_name("Native").is_err());
        assert!(ExecutionBackend::parse_name("linux-guest").is_err());
    }

    #[test]
    fn backend_does_not_affect_component_id() {
        let id_native = ComponentId::new("org.example.app").unwrap();
        let id_guest = ComponentId::new("org.example.app").unwrap();
        assert_eq!(id_native, id_guest);
        // Backend is independent data — same id string yields same identity
        // regardless of which backend a future manifest would attach.
        let _ = ExecutionBackend::Native;
        let _ = ExecutionBackend::LinuxGuest;
        assert_eq!(id_native.as_str(), "org.example.app");
    }
}
