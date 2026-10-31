//! Versioned native-component ABI metadata shared by boot tooling, user space,
//! and the kernel manifest consumer.
//! Freeze status: frozen at v1.0 — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ComponentAbiVersion {
    major: u8,
    minor: u8,
}

impl ComponentAbiVersion {
    #[must_use]
    pub const fn new(major: u8, minor: u8) -> Self {
        Self { major, minor }
    }

    #[must_use]
    pub const fn major(self) -> u8 {
        self.major
    }

    #[must_use]
    pub const fn minor(self) -> u8 {
        self.minor
    }
}

pub const COMPONENT_ABI_V1: ComponentAbiVersion = ComponentAbiVersion::new(1, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ComponentRole {
    RootTask = 1,
    Service = 2,
    Driver = 3,
    Application = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentAbi {
    version: ComponentAbiVersion,
    role: ComponentRole,
}

impl ComponentAbi {
    #[must_use]
    pub const fn new(version: ComponentAbiVersion, role: ComponentRole) -> Self {
        Self { version, role }
    }

    #[must_use]
    pub const fn version(self) -> ComponentAbiVersion {
        self.version
    }

    #[must_use]
    pub const fn role(self) -> ComponentRole {
        self.role
    }
}

impl Default for ComponentAbi {
    fn default() -> Self {
        Self::new(COMPONENT_ABI_V1, ComponentRole::Service)
    }
}
