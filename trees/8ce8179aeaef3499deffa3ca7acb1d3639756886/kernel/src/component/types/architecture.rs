//! Target architecture with a concrete contract only.
//!
//! Unknown values are rejected. Future architectures require a schema-aware
//! extension (new discriminant + documentation), not free strings after parse.

use super::error::EnumError;

/// Architectures with an initial concrete contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Architecture {
    /// x86-64 (amd64).
    X86_64 = 1,
    /// AArch64 (ARM 64-bit).
    Aarch64 = 2,
    /// No native ISA dependency (e.g. pure logic / portable bytecode later).
    ArchitectureIndependent = 3,
}

impl Architecture {
    /// Stable persistent discriminant (`u8`, never `usize`).
    pub const fn discriminant(self) -> u8 {
        self as u8
    }

    /// Decode from persistent discriminant.
    pub const fn from_discriminant(value: u8) -> Result<Self, EnumError> {
        match value {
            1 => Ok(Self::X86_64),
            2 => Ok(Self::Aarch64),
            3 => Ok(Self::ArchitectureIndependent),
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
            "x86_64" => Ok(Self::X86_64),
            "aarch64" => Ok(Self::Aarch64),
            "architecture_independent" => Ok(Self::ArchitectureIndependent),
            _ => Err(EnumError::UnknownName),
        }
    }

    /// Canonical name for this architecture.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::ArchitectureIndependent => "architecture_independent",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_disc_and_name() {
        for a in [
            Architecture::X86_64,
            Architecture::Aarch64,
            Architecture::ArchitectureIndependent,
        ] {
            assert_eq!(Architecture::from_discriminant(a.discriminant()), Ok(a));
            assert_eq!(Architecture::parse_name(a.as_str()), Ok(a));
        }
    }

    #[test]
    fn rejects_unknown_and_aliases() {
        assert!(Architecture::from_discriminant(0).is_err());
        assert!(Architecture::from_discriminant(99).is_err());
        assert!(Architecture::parse_name("riscv64").is_err());
        assert!(Architecture::parse_name("X86_64").is_err());
        assert!(Architecture::parse_name("").is_err());
        assert!(Architecture::parse_name("any").is_err());
        assert!(Architecture::parse_name("amd64").is_err());
        assert!(Architecture::parse_name("x64").is_err());
    }
}
