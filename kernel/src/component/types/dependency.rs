//! Dependency identifiers.
//!
//! A dependency may target a **logical service interface** or an **explicit
//! component**. These are distinct: depending on
//! `org.veridian.service.audio-output` is not the same as depending on a
//! particular audio server component implementation.
//!
//! This module does **not** resolve dependencies.

use super::id::{ComponentId, ServiceId};

/// Identity of something a component may depend on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DependencyId {
    /// Depend on any provider of this service interface.
    Service(ServiceId),
    /// Depend on a specific component identity.
    Component(ComponentId),
}

impl DependencyId {
    /// Construct a service dependency.
    pub const fn from_service(id: ServiceId) -> Self {
        Self::Service(id)
    }

    /// Construct an explicit component dependency.
    pub const fn from_component(id: ComponentId) -> Self {
        Self::Component(id)
    }

    /// Returns true if this is a service-interface dependency.
    pub const fn is_service(&self) -> bool {
        matches!(self, Self::Service(_))
    }

    /// Returns true if this is an explicit component dependency.
    pub const fn is_component(&self) -> bool {
        matches!(self, Self::Component(_))
    }

    /// Service id when `is_service`, else `None`.
    pub const fn as_service(&self) -> Option<&ServiceId> {
        match self {
            Self::Service(s) => Some(s),
            Self::Component(_) => None,
        }
    }

    /// Component id when `is_component`, else `None`.
    pub const fn as_component(&self) -> Option<&ComponentId> {
        match self {
            Self::Component(c) => Some(c),
            Self::Service(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_service_and_component() {
        let svc = ServiceId::new("org.veridian.service.audio-output").unwrap();
        let cmp = ComponentId::new("org.veridian.audio.server").unwrap();
        let d1 = DependencyId::from_service(svc);
        let d2 = DependencyId::from_component(cmp);
        assert!(d1.is_service());
        assert!(d2.is_component());
        assert_ne!(d1, d2);
        // Same logical string shape does not unify kinds:
        let as_component = ComponentId::new("org.veridian.service.audio-output").unwrap();
        let d3 = DependencyId::from_component(as_component);
        assert_ne!(d1, d3);
    }
}
