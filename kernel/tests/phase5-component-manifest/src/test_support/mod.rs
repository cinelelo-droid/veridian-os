//! Shared **test-only** helpers for component-manifest crates.
//!
//! - Uses `std` (not on the production `no_std` path).
//! - Source emitter is **not** canonical encoding and must not be used for
//!   hashing or signatures.

#![forbid(unsafe_code)]
#![allow(missing_docs)]

mod campaign;
mod corpus_inv;
mod emit;
mod gen;
mod layout;
mod location_check;
mod prng;

pub use campaign::{
    assert_ok_manifest_invariants, assert_rejection, assert_rejection_at, assert_result_invariants,
    assert_same_result, manifests_eq, CampaignCase,
};
pub use corpus_inv::{
    compare_inventory, InventoryDiff, InventoryExpectation, ALLOWED_CORPUS_EXTRAS,
};
pub use emit::{
    emit_source_toml, root_keys_in_source, try_emit_source_toml, EmitError, EmitOptions,
    LineEnding, RootCommentPlacement, RootFieldOrder, TrailingCommentField,
};
pub use gen::{
    generate_backend_parts, generate_valid_parts, generate_valid_parts_with_category,
    generate_valid_source, GenCoverage,
};
pub use layout::{fixed_reject_emit_options, parse_source_layout, SourceLayout};
pub use location_check::{
    assert_error_invariants, error_field_invariants, location_consistency_applicable,
    location_consistent_with_input, location_in_bounds,
};
pub use prng::{SplitMix64, XorShift64, SPLITMIX64_SEED1_GOLDEN};

use crate::component_manifest_types::{
    Architecture, CapabilityClass, ComponentId, ComponentVersion, ExecutionBackend,
    ManifestVersion, ServiceId,
};

/// Sample valid component id for tests.
pub fn sample_component_id() -> ComponentId {
    ComponentId::new("org.veridian.browser").expect("sample component id")
}

/// Sample valid service id for tests.
pub fn sample_service_id() -> ServiceId {
    ServiceId::new("org.veridian.service.audio-output").expect("sample service id")
}

/// Sample component version `1.2.3`.
pub fn sample_component_version() -> ComponentVersion {
    ComponentVersion::new(1, 2, 3).expect("sample version")
}

/// Sample manifest schema version `1.0`.
pub fn sample_manifest_version() -> ManifestVersion {
    ManifestVersion::new(1, 0).expect("sample manifest version")
}

/// Fixed sample of known closed enums.
pub fn sample_enums() -> (Architecture, ExecutionBackend, CapabilityClass) {
    (
        Architecture::X86_64,
        ExecutionBackend::Native,
        CapabilityClass::Filesystem,
    )
}
