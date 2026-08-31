//! Phase 5 / C4 — All integration tests (auto-generated).
//!
//! Includes all 141 sandbox test files via #[path] + mod declarations.
//! Each test file becomes a separate module to avoid name conflicts.

#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

// Re-export the lib crate's modules at the crate root so that test files
// (included via #[path] as submodules) can use `crate::component_manifest_types::Foo`
// to reference the kernel's component types module.
pub use phase5_component_manifest_host_tests::component_manifest_types;
pub use phase5_component_manifest_host_tests::component_manifest_parse;
pub use phase5_component_manifest_host_tests::component_manifest_validate;
pub use phase5_component_manifest_host_tests::component_manifest_canonical;
pub use phase5_component_manifest_host_tests::component_manifest_policy_model;
pub use phase5_component_manifest_host_tests::component_manifest_lifecycle_model;
pub use phase5_component_manifest_host_tests::component_manifest_update_assessment;
pub use phase5_component_manifest_host_tests::component_manifest_test_support;
// Also re-export the kernel's component module for direct access
pub use phase5_component_manifest_host_tests::component;
// And test_support for direct access
pub use phase5_component_manifest_host_tests::test_support;

// ─── types ───
#[path = "types/cm1r1_adversarial.rs"]
mod types_cm1r1_adversarial;

#[path = "types/cm1r3_domain.rs"]
mod types_cm1r3_domain;

#[path = "types/cm1_negative_matrix.rs"]
mod types_cm1_negative_matrix;

// ─── parse ───
#[path = "parse/cm2a_r1_boundedness.rs"]
mod parse_cm2a_r1_boundedness;

#[path = "parse/cm2a_r1_precedence.rs"]
mod parse_cm2a_r1_precedence;

#[path = "parse/cm2a_r1_public_domain.rs"]
mod parse_cm2a_r1_public_domain;

#[path = "parse/cm2a_r2_locations.rs"]
mod parse_cm2a_r2_locations;

#[path = "parse/cm2a_r4_integer_domains.rs"]
mod parse_cm2a_r4_integer_domains;

#[path = "parse/cm2b_fuzz_smoke.rs"]
mod parse_cm2b_fuzz_smoke;

#[path = "parse/cm2b_oversized_locations.rs"]
mod parse_cm2b_oversized_locations;

#[path = "parse/cm2b_properties.rs"]
mod parse_cm2b_properties;

#[path = "parse/cm2b_r3_string_boundaries.rs"]
mod parse_cm2b_r3_string_boundaries;

#[path = "parse/cm4b_determinism.rs"]
mod parse_cm4b_determinism;

#[path = "parse/cm4b_fuzz_smoke.rs"]
mod parse_cm4b_fuzz_smoke;

#[path = "parse/cm4b_r1_v1_export.rs"]
mod parse_cm4b_r1_v1_export;

#[path = "parse/cm4b_source_equivalence.rs"]
mod parse_cm4b_source_equivalence;

#[path = "parse/cm4b_structured_parity.rs"]
mod parse_cm4b_structured_parity;

#[path = "parse/cm4b_v1_non_regression.rs"]
mod parse_cm4b_v1_non_regression;

#[path = "parse/cm4b_v2_corpus.rs"]
mod parse_cm4b_v2_corpus;

#[path = "parse/cm4b_v2_matrix.rs"]
mod parse_cm4b_v2_matrix;

#[path = "parse/cm5b_r1_export.rs"]
mod parse_cm5b_r1_export;

#[path = "parse/cm5b_v1_v2_non_regression.rs"]
mod parse_cm5b_v1_v2_non_regression;

#[path = "parse/cm5b_v3_corpus.rs"]
mod parse_cm5b_v3_corpus;

#[path = "parse/cm5b_v3_determinism.rs"]
mod parse_cm5b_v3_determinism;

#[path = "parse/cm5b_v3_equivalence.rs"]
mod parse_cm5b_v3_equivalence;

#[path = "parse/cm5b_v3_exhaustive.rs"]
mod parse_cm5b_v3_exhaustive;

#[path = "parse/cm5b_v3_matrix.rs"]
mod parse_cm5b_v3_matrix;

#[path = "parse/cm5b_v3_smoke.rs"]
mod parse_cm5b_v3_smoke;

#[path = "parse/cm7_corpus_expansion.rs"]
mod parse_cm7_corpus_expansion;

#[path = "parse/cm7_zero_panic_parse.rs"]
mod parse_cm7_zero_panic_parse;

#[path = "parse/corpus_runner.rs"]
mod parse_corpus_runner;

#[path = "parse/parse_basic.rs"]
mod parse_parse_basic;

// ─── canonical ───
#[path = "canonical/cm3a_determinism.rs"]
mod canonical_cm3a_determinism;

#[path = "canonical/cm3a_mapping_matrix.rs"]
mod canonical_cm3a_mapping_matrix;

#[path = "canonical/cm3a_semantic_distinction.rs"]
mod canonical_cm3a_semantic_distinction;

#[path = "canonical/cm3a_source_equivalence.rs"]
mod canonical_cm3a_source_equivalence;

#[path = "canonical/cm3a_structured_source_parity.rs"]
mod canonical_cm3a_structured_source_parity;

#[path = "canonical/cm3b_buffer_contract.rs"]
mod canonical_cm3b_buffer_contract;

#[path = "canonical/cm3b_byte_equivalence.rs"]
mod canonical_cm3b_byte_equivalence;

#[path = "canonical/cm3b_determinism.rs"]
mod canonical_cm3b_determinism;

#[path = "canonical/cm3b_golden_vectors.rs"]
mod canonical_cm3b_golden_vectors;

#[path = "canonical/cm3b_max_frame.rs"]
mod canonical_cm3b_max_frame;

#[path = "canonical/cm3b_semantic_distinction.rs"]
mod canonical_cm3b_semantic_distinction;

#[path = "canonical/cm3b_structured_parity.rs"]
mod canonical_cm3b_structured_parity;

#[path = "canonical/cm3c_fingerprint_determinism.rs"]
mod canonical_cm3c_fingerprint_determinism;

#[path = "canonical/cm3c_fingerprint_distinction.rs"]
mod canonical_cm3c_fingerprint_distinction;

#[path = "canonical/cm3c_fingerprint_equivalence.rs"]
mod canonical_cm3c_fingerprint_equivalence;

#[path = "canonical/cm3c_fingerprint_goldens.rs"]
mod canonical_cm3c_fingerprint_goldens;

#[path = "canonical/cm4c_v2_buffer_contract.rs"]
mod canonical_cm4c_v2_buffer_contract;

#[path = "canonical/cm4c_v2_campaigns.rs"]
mod canonical_cm4c_v2_campaigns;

#[path = "canonical/cm4c_v2_cross_version.rs"]
mod canonical_cm4c_v2_cross_version;

#[path = "canonical/cm4c_v2_frame_inspector.rs"]
mod canonical_cm4c_v2_frame_inspector;

#[path = "canonical/cm4c_v2_golden_vectors.rs"]
mod canonical_cm4c_v2_golden_vectors;

#[path = "canonical/cm4c_v2_mapping_matrix.rs"]
mod canonical_cm4c_v2_mapping_matrix;

#[path = "canonical/cm4c_v2_memory_complexity.rs"]
mod canonical_cm4c_v2_memory_complexity;

#[path = "canonical/cm4c_v2_rejection_campaign.rs"]
mod canonical_cm4c_v2_rejection_campaign;

#[path = "canonical/cm4c_v2_semantic_distinction.rs"]
mod canonical_cm4c_v2_semantic_distinction;

#[path = "canonical/cm5c_cross_version.rs"]
mod canonical_cm5c_cross_version;

#[path = "canonical/cm5c_memory_complexity.rs"]
mod canonical_cm5c_memory_complexity;

#[path = "canonical/cm5c_v3_binary_goldens.rs"]
mod canonical_cm5c_v3_binary_goldens;

#[path = "canonical/cm5c_v3_campaigns.rs"]
mod canonical_cm5c_v3_campaigns;

#[path = "canonical/cm5c_v3_contracts.rs"]
mod canonical_cm5c_v3_contracts;

#[path = "canonical/cm5c_v3_fingerprint_goldens.rs"]
mod canonical_cm5c_v3_fingerprint_goldens;

#[path = "canonical/cm5c_v3_mapping_matrix.rs"]
mod canonical_cm5c_v3_mapping_matrix;

#[path = "canonical/cm5c_v3_semantic_distinction.rs"]
mod canonical_cm5c_v3_semantic_distinction;

#[path = "canonical/cm7_canonical_injectivity.rs"]
mod canonical_cm7_canonical_injectivity;

// ─── validate ───
#[path = "validate/cm4a_determinism.rs"]
mod validate_cm4a_determinism;

#[path = "validate/cm4a_exhaustive_reference.rs"]
mod validate_cm4a_exhaustive_reference;

#[path = "validate/cm4a_permutation_campaign.rs"]
mod validate_cm4a_permutation_campaign;

#[path = "validate/cm4a_validation_matrix.rs"]
mod validate_cm4a_validation_matrix;

#[path = "validate/cm4b_validation_separation.rs"]
mod validate_cm4b_validation_separation;

#[path = "validate/cm5a_capability_validation_matrix.rs"]
mod validate_cm5a_capability_validation_matrix;

#[path = "validate/cm5a_determinism.rs"]
mod validate_cm5a_determinism;

#[path = "validate/cm5a_error_campaigns.rs"]
mod validate_cm5a_error_campaigns;

#[path = "validate/cm5a_exhaustive_reference.rs"]
mod validate_cm5a_exhaustive_reference;

#[path = "validate/cm5a_memory_complexity.rs"]
mod validate_cm5a_memory_complexity;

#[path = "validate/cm5a_permutation_campaign.rs"]
mod validate_cm5a_permutation_campaign;

#[path = "validate/cm5b_separation.rs"]
mod validate_cm5b_separation;

#[path = "validate/cm5b_v3_determinism.rs"]
mod validate_cm5b_v3_determinism;

#[path = "validate/cm5b_v3_fuzz_smoke.rs"]
mod validate_cm5b_v3_fuzz_smoke;

#[path = "validate/cm5b_validated_permutation.rs"]
mod validate_cm5b_validated_permutation;

#[path = "validate/cm5c_v3_rejection_boundary.rs"]
mod validate_cm5c_v3_rejection_boundary;

#[path = "validate/cm7_corpus_semantic.rs"]
mod validate_cm7_corpus_semantic;

// ─── policy ───
#[path = "policy/cm5c_memory_complexity.rs"]
mod policy_cm5c_memory_complexity;

#[path = "policy/cm5c_policy_projection.rs"]
mod policy_cm5c_policy_projection;

// ─── lifecycle ───
#[path = "lifecycle/cm6a_determinism.rs"]
mod lifecycle_cm6a_determinism;

#[path = "lifecycle/cm6a_memory_complexity.rs"]
mod lifecycle_cm6a_memory_complexity;

#[path = "lifecycle/cm6a_rejection_transactionality.rs"]
mod lifecycle_cm6a_rejection_transactionality;

#[path = "lifecycle/cm6a_revision_identity.rs"]
mod lifecycle_cm6a_revision_identity;

#[path = "lifecycle/cm6a_sequence_campaign.rs"]
mod lifecycle_cm6a_sequence_campaign;

#[path = "lifecycle/cm6a_transition_matrix.rs"]
mod lifecycle_cm6a_transition_matrix;

#[path = "lifecycle/cm6b_changed_kind_integrity.rs"]
mod lifecycle_cm6b_changed_kind_integrity;

#[path = "lifecycle/cm6b_compatibility_facts.rs"]
mod lifecycle_cm6b_compatibility_facts;

#[path = "lifecycle/cm6b_determinism.rs"]
mod lifecycle_cm6b_determinism;

#[path = "lifecycle/cm6b_display_policy_boundary.rs"]
mod lifecycle_cm6b_display_policy_boundary;

#[path = "lifecycle/cm6b_exact_one_dimension.rs"]
mod lifecycle_cm6b_exact_one_dimension;

#[path = "lifecycle/cm6b_identity_mismatch.rs"]
mod lifecycle_cm6b_identity_mismatch;

#[path = "lifecycle/cm6b_inverse_metamorphic.rs"]
mod lifecycle_cm6b_inverse_metamorphic;

#[path = "lifecycle/cm6b_mapping_matrix.rs"]
mod lifecycle_cm6b_mapping_matrix;

#[path = "lifecycle/cm6b_maximum_capabilities.rs"]
mod lifecycle_cm6b_maximum_capabilities;

#[path = "lifecycle/cm6b_memory_complexity.rs"]
mod lifecycle_cm6b_memory_complexity;

#[path = "lifecycle/cm6b_resource_relations.rs"]
mod lifecycle_cm6b_resource_relations;

#[path = "lifecycle/cm6b_same_version_drift.rs"]
mod lifecycle_cm6b_same_version_drift;

#[path = "lifecycle/cm6b_set_delta_properties.rs"]
mod lifecycle_cm6b_set_delta_properties;

#[path = "lifecycle/cm6b_source_equivalence.rs"]
mod lifecycle_cm6b_source_equivalence;

#[path = "lifecycle/cm6b_version_relations.rs"]
mod lifecycle_cm6b_version_relations;

#[path = "lifecycle/cm7_lifecycle_sequences.rs"]
mod lifecycle_cm7_lifecycle_sequences;

#[path = "lifecycle/cm7_set_reconstruction.rs"]
mod lifecycle_cm7_set_reconstruction;

// ─── update_assessment ───
#[path = "update_assessment/cm6c_buffer_profiles.rs"]
mod update_assessment_cm6c_buffer_profiles;

#[path = "update_assessment/cm6c_cross_layer_consistency.rs"]
mod update_assessment_cm6c_cross_layer_consistency;

#[path = "update_assessment/cm6c_determinism.rs"]
mod update_assessment_cm6c_determinism;

#[path = "update_assessment/cm6c_directionality.rs"]
mod update_assessment_cm6c_directionality;

#[path = "update_assessment/cm6c_fact_frame_consistency.rs"]
mod update_assessment_cm6c_fact_frame_consistency;

#[path = "update_assessment/cm6c_fingerprint_properties.rs"]
mod update_assessment_cm6c_fingerprint_properties;

#[path = "update_assessment/cm6c_frame_injectivity.rs"]
mod update_assessment_cm6c_frame_injectivity;

#[path = "update_assessment/cm6c_golden_vectors.rs"]
mod update_assessment_cm6c_golden_vectors;

#[path = "update_assessment/cm6c_identity_mismatch.rs"]
mod update_assessment_cm6c_identity_mismatch;

#[path = "update_assessment/cm6c_inspector_rejections.rs"]
mod update_assessment_cm6c_inspector_rejections;

#[path = "update_assessment/cm6c_mapping_matrix.rs"]
mod update_assessment_cm6c_mapping_matrix;

#[path = "update_assessment/cm6c_maximum_frame.rs"]
mod update_assessment_cm6c_maximum_frame;

#[path = "update_assessment/cm6c_memory_complexity.rs"]
mod update_assessment_cm6c_memory_complexity;

#[path = "update_assessment/cm6c_source_equivalence.rs"]
mod update_assessment_cm6c_source_equivalence;

#[path = "update_assessment/cm7_corpus_pipeline.rs"]
mod update_assessment_cm7_corpus_pipeline;

#[path = "update_assessment/cm7_end_to_end_pipeline.rs"]
mod update_assessment_cm7_end_to_end_pipeline;

#[path = "update_assessment/cm7_frame_mutation.rs"]
mod update_assessment_cm7_frame_mutation;

#[path = "update_assessment/cm7_metamorphic_invariance.rs"]
mod update_assessment_cm7_metamorphic_invariance;

#[path = "update_assessment/cm7_preflight_capacity.rs"]
mod update_assessment_cm7_preflight_capacity;

