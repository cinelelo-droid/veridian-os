//! Abstract capability **classes** for declarations.
//!
//! These are not grants, handles, scopes, or operations. CM-5 will add request
//! shapes. Free strings are not accepted after parse.

use super::error::EnumError;

/// Closed set of capability classes a manifest may request (declaration only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum CapabilityClass {
    /// Filesystem-related access requests.
    Filesystem = 1,
    /// Network-related access requests.
    Network = 2,
    /// Device access requests.
    Device = 3,
    /// Service invocation / service-bus style requests.
    Service = 4,
    /// Compute resource / accelerator style requests.
    Compute = 5,
}

impl CapabilityClass {
    /// Stable persistent discriminant.
    pub const fn discriminant(self) -> u8 {
        self as u8
    }

    /// Decode from persistent discriminant.
    pub const fn from_discriminant(value: u8) -> Result<Self, EnumError> {
        match value {
            1 => Ok(Self::Filesystem),
            2 => Ok(Self::Network),
            3 => Ok(Self::Device),
            4 => Ok(Self::Service),
            5 => Ok(Self::Compute),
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
            "filesystem" => Ok(Self::Filesystem),
            "network" => Ok(Self::Network),
            "device" => Ok(Self::Device),
            "service" => Ok(Self::Service),
            "compute" => Ok(Self::Compute),
            _ => Err(EnumError::UnknownName),
        }
    }

    /// Canonical name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Filesystem => "filesystem",
            Self::Network => "network",
            Self::Device => "device",
            Self::Service => "service",
            Self::Compute => "compute",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_classes_roundtrip() {
        for c in [
            CapabilityClass::Filesystem,
            CapabilityClass::Network,
            CapabilityClass::Device,
            CapabilityClass::Service,
            CapabilityClass::Compute,
        ] {
            assert_eq!(CapabilityClass::from_discriminant(c.discriminant()), Ok(c));
            assert_eq!(CapabilityClass::parse_name(c.as_str()), Ok(c));
        }
    }

    #[test]
    fn rejects_free_strings_and_aliases() {
        assert!(CapabilityClass::parse_name("admin").is_err());
        assert!(CapabilityClass::parse_name("Filesystem").is_err());
        assert!(CapabilityClass::parse_name("file_system").is_err());
        assert!(CapabilityClass::from_discriminant(0).is_err());
        assert!(CapabilityClass::from_discriminant(255).is_err());
    }
}
