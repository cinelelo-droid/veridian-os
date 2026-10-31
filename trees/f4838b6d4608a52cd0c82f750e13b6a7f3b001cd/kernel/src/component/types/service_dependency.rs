//! Bounded local declarations of provided services and required dependencies
//! (CM-4A).
//!
//! These types capture what a component **declares** before any semantic
//! validation:
//!
//! - [`ProvidedServiceDeclarations`] — an ordered, bounded list of [`ServiceId`].
//! - [`RequiredDependencyDeclarations`] — an ordered, bounded list of
//!   [`DependencyId`] (service or component, kept distinct).
//! - [`ServiceDependencyDeclarations`] — the aggregate of the two.
//!
//! A declaration is **not** a resolved dependency, and a provided service
//! declaration does **not** register or publish a service. Resolution, provider
//! selection, and graph building are the responsibility of a future resolver /
//! component manager.
//!
//! The declaration model deliberately preserves source order and duplicates so
//! that the validation step (`component-manifest-validate`) can detect and
//! report them. Construction only enforces the structural size limits
//! ([`MAX_PROVIDED_SERVICES`], [`MAX_REQUIRED_DEPENDENCIES`]); it performs no
//! semantic checks.
//!
//! `no_std`, no heap, fixed-size storage.

use super::error::observed_len_u32;
use super::id::ServiceId;
use super::DependencyId;

/// Maximum number of provided services a component may declare.
///
/// Bounded to keep storage fixed-size and heap-free. Versionable if a future
/// schema revision requires a different limit.
pub const MAX_PROVIDED_SERVICES: u8 = 16;

/// Maximum number of required dependencies a component may declare.
///
/// Bounded to keep storage fixed-size and heap-free. Versionable if a future
/// schema revision requires a different limit.
pub const MAX_REQUIRED_DEPENDENCIES: u8 = 32;

/// Structural construction error for the declaration model.
///
/// Covers **only** size-limit violations. Duplicates and self-dependencies are
/// semantic concerns reported by the validation step, not here. There is no
/// generic `Invalid` variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceDependencyBuildError {
    /// More provided services than [`MAX_PROVIDED_SERVICES`].
    TooManyProvidedServices {
        /// Observed count, saturated at `u32::MAX`.
        observed: u32,
        /// True when the real count exceeded `u32::MAX` and was saturated.
        observed_saturated: bool,
        /// The maximum allowed.
        max: u8,
    },
    /// More required dependencies than [`MAX_REQUIRED_DEPENDENCIES`].
    TooManyRequiredDependencies {
        /// Observed count, saturated at `u32::MAX`.
        observed: u32,
        /// True when the real count exceeded `u32::MAX` and was saturated.
        observed_saturated: bool,
        /// The maximum allowed.
        max: u8,
    },
}

/// An ordered, bounded list of declared provided [`ServiceId`]s.
///
/// Preserves the order received and any duplicates; performs no ordering,
/// deduplication, or semantic validation. May be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvidedServiceDeclarations {
    entries: [Option<ServiceId>; MAX_PROVIDED_SERVICES as usize],
    len: u8,
}

impl ProvidedServiceDeclarations {
    /// Build from a slice, preserving order and duplicates.
    ///
    /// Errors only if `entries.len()` exceeds [`MAX_PROVIDED_SERVICES`]. The
    /// length is compared against the maximum before any cast, and nothing is
    /// copied once an excess is detected. Delegates to
    /// [`try_from_exact_iter`](Self::try_from_exact_iter).
    pub fn try_from_slice(entries: &[ServiceId]) -> Result<Self, ServiceDependencyBuildError> {
        Self::try_from_exact_iter(entries.iter().copied())
    }

    /// Build from an exact-size iterator, preserving order and duplicates.
    ///
    /// The exact length is checked against [`MAX_PROVIDED_SERVICES`] before any
    /// element is consumed; on excess nothing is copied. Immutable: there is no
    /// public push/setter afterwards. Single shared implementation used by
    /// [`try_from_slice`](Self::try_from_slice).
    pub fn try_from_exact_iter<I>(mut entries: I) -> Result<Self, ServiceDependencyBuildError>
    where
        I: ExactSizeIterator<Item = ServiceId>,
    {
        let len = entries.len();
        if len > MAX_PROVIDED_SERVICES as usize {
            let (observed, observed_saturated) = observed_len_u32(len);
            return Err(ServiceDependencyBuildError::TooManyProvidedServices {
                observed,
                observed_saturated,
                max: MAX_PROVIDED_SERVICES,
            });
        }
        let mut out = Self {
            entries: [None; MAX_PROVIDED_SERVICES as usize],
            len: 0,
        };
        let mut i = 0usize;
        while i < len {
            out.entries[i] = entries.next();
            i += 1;
        }
        out.len = len as u8;
        Ok(out)
    }

    /// Number of declared provided services.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// True when no provided services are declared.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Entry at `index`, or `None` if `index >= len`.
    pub const fn get(&self, index: u8) -> Option<ServiceId> {
        if (index as usize) < (self.len as usize) {
            self.entries[index as usize]
        } else {
            None
        }
    }

    /// Read-only iterator over the declared provided services, in order.
    pub fn iter(&self) -> impl Iterator<Item = ServiceId> + '_ {
        self.entries[..self.len as usize].iter().filter_map(|o| *o)
    }
}

/// An ordered, bounded list of declared required [`DependencyId`]s.
///
/// Service and component dependencies are preserved as distinct kinds: equal
/// text with a different kind remains a different dependency. Preserves order
/// and duplicates; performs no ordering, deduplication, or semantic validation.
/// May be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredDependencyDeclarations {
    entries: [Option<DependencyId>; MAX_REQUIRED_DEPENDENCIES as usize],
    len: u8,
}

impl RequiredDependencyDeclarations {
    /// Build from a slice, preserving order, duplicates, and kind.
    ///
    /// Errors only if `entries.len()` exceeds [`MAX_REQUIRED_DEPENDENCIES`].
    /// Delegates to [`try_from_exact_iter`](Self::try_from_exact_iter).
    pub fn try_from_slice(entries: &[DependencyId]) -> Result<Self, ServiceDependencyBuildError> {
        Self::try_from_exact_iter(entries.iter().copied())
    }

    /// Build from an exact-size iterator, preserving order, duplicates, and kind.
    ///
    /// The exact length is checked against [`MAX_REQUIRED_DEPENDENCIES`] before
    /// any element is consumed; on excess nothing is copied. Immutable: no public
    /// push/setter afterwards. Single shared implementation used by
    /// [`try_from_slice`](Self::try_from_slice).
    pub fn try_from_exact_iter<I>(mut entries: I) -> Result<Self, ServiceDependencyBuildError>
    where
        I: ExactSizeIterator<Item = DependencyId>,
    {
        let len = entries.len();
        if len > MAX_REQUIRED_DEPENDENCIES as usize {
            let (observed, observed_saturated) = observed_len_u32(len);
            return Err(ServiceDependencyBuildError::TooManyRequiredDependencies {
                observed,
                observed_saturated,
                max: MAX_REQUIRED_DEPENDENCIES,
            });
        }
        let mut out = Self {
            entries: [None; MAX_REQUIRED_DEPENDENCIES as usize],
            len: 0,
        };
        let mut i = 0usize;
        while i < len {
            out.entries[i] = entries.next();
            i += 1;
        }
        out.len = len as u8;
        Ok(out)
    }

    /// Number of declared required dependencies.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// True when no required dependencies are declared.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Entry at `index`, or `None` if `index >= len`.
    pub const fn get(&self, index: u8) -> Option<DependencyId> {
        if (index as usize) < (self.len as usize) {
            self.entries[index as usize]
        } else {
            None
        }
    }

    /// Read-only iterator over the declared required dependencies, in order.
    pub fn iter(&self) -> impl Iterator<Item = DependencyId> + '_ {
        self.entries[..self.len as usize].iter().filter_map(|o| *o)
    }
}

/// Aggregate of provided-service and required-dependency declarations.
///
/// Private fields; construct via [`ServiceDependencyDeclarations::new`] from the
/// two bounded declaration lists. No setters or post-construction mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDependencyDeclarations {
    provided: ProvidedServiceDeclarations,
    required: RequiredDependencyDeclarations,
}

impl ServiceDependencyDeclarations {
    /// Combine the two declaration lists.
    pub const fn new(
        provided: ProvidedServiceDeclarations,
        required: RequiredDependencyDeclarations,
    ) -> Self {
        Self { provided, required }
    }

    /// The provided-service declarations.
    pub const fn provided(&self) -> &ProvidedServiceDeclarations {
        &self.provided
    }

    /// The required-dependency declarations.
    pub const fn required(&self) -> &RequiredDependencyDeclarations {
        &self.required
    }

    /// Consume the aggregate into its two declaration lists.
    pub const fn into_parts(self) -> (ProvidedServiceDeclarations, RequiredDependencyDeclarations) {
        (self.provided, self.required)
    }
}

#[cfg(test)]
mod tests;
