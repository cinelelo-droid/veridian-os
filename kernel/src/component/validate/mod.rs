//! Semantic validation of component manifests.
//!
//! Validation produces well-formed declaration data only. It never authorizes
//! execution, resolves dependencies, selects providers, or materializes grants.
//!
//! # CM-4A — local service/dependency validation
//!
//! [`validate_service_dependencies`] turns bounded
//! [`ServiceDependencyDeclarations`](crate::component::types::ServiceDependencyDeclarations)
//! into a [`ValidatedServiceDependencies`]: deduplicated, canonically ordered,
//! and free of direct component self-dependencies. This is local semantic
//! validation; global resolution is a future resolver concern.
//!
//! A dependency declaration is not a resolved dependency. A provided service
//! declaration does not register or publish a service. `ValidatedServiceDependencies`
//! is not authorization.
//!
//! CM-4C adds [`validate_manifest_v2`], which copies the bounded Schema V2
//! fields and replaces raw service/dependency declarations with the validated
//! fixed-capacity form. It still performs no resolution or policy projection.
//!
//! CM-5A adds [`validate_capability_requests`], which consumes bounded typed
//! requests plus [`ValidatedServiceDependencies`]. It performs local checks
//! only and produces a policy input, not a grant or authorization decision.
//!
//! CM-5B adds [`validate_manifest_v3`], which validates service dependencies
//! first and then CM-5A capability requests. `ValidatedManifestV3` retains no
//! raw declarations and is still not authorization or a capability grant.

// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod capability_request;
mod manifest_v2;
mod manifest_v3;
mod service_dependency;
pub use capability_request::{
    validate_capability_requests, CapabilityRequestValidationError, ValidatedCapabilityRequests,
};
pub use manifest_v2::{validate_manifest_v2, ValidatedManifestV2};
pub use manifest_v3::{validate_manifest_v3, ManifestV3ValidationError, ValidatedManifestV3};
pub use service_dependency::{
    validate_service_dependencies, ServiceDependencyValidationError, ValidatedServiceDependencies,
};
