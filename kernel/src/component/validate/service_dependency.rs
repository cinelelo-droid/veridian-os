//! Local semantic validation of service/dependency declarations (CM-4A).
//!
//! ```text
//! ServiceDependencyDeclarations
//!         ↓ validate_service_dependencies
//! ValidatedServiceDependencies
//! ```
//!
//! This step is **local** and **semantic**:
//!
//! - rejects a direct dependency on the component itself;
//! - rejects duplicate provided services and duplicate required dependencies;
//! - produces uniquely-valued, canonically ordered sets.
//!
//! It does **not** resolve dependencies, choose providers, build a graph, or
//! grant anything. A `ValidatedServiceDependencies` is well-formed local
//! declaration data, **not** authorization.
//!
//! `no_std`, no heap, bounded fixed-size storage, deterministic, panic-free.

use crate::component::types::{
    ComponentId, DependencyId, ServiceDependencyDeclarations, ServiceId, MAX_PROVIDED_SERVICES,
    MAX_REQUIRED_DEPENDENCIES,
};

/// Local semantic validation error.
///
/// Precedence (deterministic):
/// 1. [`SelfComponentDependency`](ServiceDependencyValidationError::SelfComponentDependency)
/// 2. [`DuplicateProvidedService`](ServiceDependencyValidationError::DuplicateProvidedService)
/// 3. [`DuplicateRequiredDependency`](ServiceDependencyValidationError::DuplicateRequiredDependency)
///
/// Within a category the smallest violating index is reported; duplicates carry
/// both `first_index` and `duplicate_index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceDependencyValidationError {
    /// A required dependency targets the component's own `ComponentId`.
    SelfComponentDependency {
        /// The component's own id that was depended upon.
        component_id: ComponentId,
        /// Index in the required-dependency list.
        index: u8,
    },
    /// A provided service is declared more than once.
    DuplicateProvidedService {
        /// The duplicated service id.
        service_id: ServiceId,
        /// Index of the first occurrence.
        first_index: u8,
        /// Index of the duplicate occurrence.
        duplicate_index: u8,
    },
    /// A required dependency is declared more than once.
    DuplicateRequiredDependency {
        /// The duplicated dependency id (kind significant).
        dependency_id: DependencyId,
        /// Index of the first occurrence.
        first_index: u8,
        /// Index of the duplicate occurrence.
        duplicate_index: u8,
    },
}

/// Well-formed, deduplicated, canonically ordered service/dependency sets.
///
/// Private fields; produced only by [`validate_service_dependencies`]. No public
/// constructor, no setters, no post-validation mutation.
///
/// Canonical order:
/// - provided services: lexicographic by `ServiceId::as_bytes()`;
/// - required dependencies: the derived total order of `DependencyId`
///   (`Service(..)` before `Component(..)`, then lexicographic by inner id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedServiceDependencies {
    provided: [Option<ServiceId>; MAX_PROVIDED_SERVICES as usize],
    provided_len: u8,
    required: [Option<DependencyId>; MAX_REQUIRED_DEPENDENCIES as usize],
    required_len: u8,
}

impl ValidatedServiceDependencies {
    /// Number of unique provided services.
    pub const fn provided_len(&self) -> u8 {
        self.provided_len
    }

    /// Provided service at `index`, or `None` if `index >= provided_len`.
    pub const fn provided_at(&self, index: u8) -> Option<ServiceId> {
        if (index as usize) < (self.provided_len as usize) {
            self.provided[index as usize]
        } else {
            None
        }
    }

    /// Number of unique required dependencies.
    pub const fn required_len(&self) -> u8 {
        self.required_len
    }

    /// Required dependency at `index`, or `None` if `index >= required_len`.
    pub const fn required_at(&self, index: u8) -> Option<DependencyId> {
        if (index as usize) < (self.required_len as usize) {
            self.required[index as usize]
        } else {
            None
        }
    }

    /// Read-only iterator over the provided services, in canonical order.
    pub fn provided_iter(&self) -> impl Iterator<Item = ServiceId> + '_ {
        self.provided[..self.provided_len as usize]
            .iter()
            .filter_map(|o| *o)
    }

    /// Read-only iterator over the required dependencies, in canonical order.
    pub fn required_iter(&self) -> impl Iterator<Item = DependencyId> + '_ {
        self.required[..self.required_len as usize]
            .iter()
            .filter_map(|o| *o)
    }
}

/// Bounded insertion sort over the populated `[0, len)` region.
///
/// All populated slots are `Some`, and `Option<T>` inherits `T`'s total order
/// (`Some(a) < Some(b)` iff `a < b`), so sorting the `Option`s yields the order
/// of the inner values. No heap, no recursion, O(len²) bounded by the maxima.
fn insertion_sort<T: Ord + Copy>(arr: &mut [Option<T>], len: u8) {
    let n = len as usize;
    let mut i = 1usize;
    while i < n {
        let key = arr[i];
        let mut j = i;
        while j > 0 && arr[j - 1] > key {
            arr[j] = arr[j - 1];
            j -= 1;
        }
        arr[j] = key;
        i += 1;
    }
}

/// Validate local service/dependency declarations for `component_id`.
///
/// Consumes the declarations and either returns the deduplicated, canonically
/// ordered [`ValidatedServiceDependencies`] or the highest-precedence local
/// error. Deterministic and panic-free.
///
/// Rules:
/// - reject a required `Component(component_id)` self-dependency;
/// - reject duplicate provided services;
/// - reject duplicate required dependencies (kind significant);
/// - allow empty lists, same text as both service and component, and a service
///   that is both provided and required (not a provable local cycle).
// The error deliberately carries full ids for precise diagnostics; heap/Box is
// forbidden by the no_std/no-alloc contract, so a large Err is intentional.
#[allow(clippy::result_large_err)]
pub fn validate_service_dependencies(
    component_id: ComponentId,
    declarations: ServiceDependencyDeclarations,
) -> Result<ValidatedServiceDependencies, ServiceDependencyValidationError> {
    let (provided_decl, required_decl) = declarations.into_parts();

    // Materialize bounded working arrays from the declaration getters.
    let mut provided = [None; MAX_PROVIDED_SERVICES as usize];
    let provided_len = provided_decl.len();
    let mut i = 0u8;
    while i < provided_len {
        provided[i as usize] = provided_decl.get(i);
        i += 1;
    }

    let mut required = [None; MAX_REQUIRED_DEPENDENCIES as usize];
    let required_len = required_decl.len();
    let mut j = 0u8;
    while j < required_len {
        required[j as usize] = required_decl.get(j);
        j += 1;
    }

    // 1. Self-component dependency (highest precedence).
    let mut k = 0u8;
    while k < required_len {
        if let Some(DependencyId::Component(c)) = required[k as usize] {
            if c == component_id {
                return Err(ServiceDependencyValidationError::SelfComponentDependency {
                    component_id,
                    index: k,
                });
            }
        }
        k += 1;
    }

    // 2. Duplicate provided services (smallest duplicate_index, then first_index).
    let mut dj = 1u8;
    while dj < provided_len {
        let mut di = 0u8;
        while di < dj {
            if provided[di as usize] == provided[dj as usize] {
                if let Some(s) = provided[dj as usize] {
                    return Err(ServiceDependencyValidationError::DuplicateProvidedService {
                        service_id: s,
                        first_index: di,
                        duplicate_index: dj,
                    });
                }
            }
            di += 1;
        }
        dj += 1;
    }

    // 3. Duplicate required dependencies (kind significant via DependencyId Eq).
    let mut rj = 1u8;
    while rj < required_len {
        let mut ri = 0u8;
        while ri < rj {
            if required[ri as usize] == required[rj as usize] {
                if let Some(d) = required[rj as usize] {
                    return Err(
                        ServiceDependencyValidationError::DuplicateRequiredDependency {
                            dependency_id: d,
                            first_index: ri,
                            duplicate_index: rj,
                        },
                    );
                }
            }
            ri += 1;
        }
        rj += 1;
    }

    // Canonical ordering.
    insertion_sort(&mut provided, provided_len);
    insertion_sort(&mut required, required_len);

    Ok(ValidatedServiceDependencies {
        provided,
        provided_len,
        required,
        required_len,
    })
}

#[cfg(test)]
mod tests;
