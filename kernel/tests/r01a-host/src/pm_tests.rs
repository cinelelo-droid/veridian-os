//! Sandbox test suite of veridian-platform-model @ 9ebc6700944e100526195cfb71a94268105a908d,
//! mounted as host-test modules (imports rewritten veridian_platform_model:: -> crate::platform::).
//! Bodies unchanged (adapt-not-rewrite; per-file diffs in kernel/logs/phase2/adaptation-diffs/).
pub mod canonical_equivalence;
pub mod canonical_negative;
pub mod canonical_relations;
pub mod capacity_contract;
pub mod capacity_limits;
pub mod fixtures;
pub mod footprint;
pub mod graph_construction;
pub mod graph_validation;
pub mod hierarchy_cycles;
pub mod identity_and_duplicates;
pub mod local_property_validation;
pub mod malformed_inputs;
pub mod memory_overlap;
pub mod pm2_interrupt_routing;
pub mod pm3_device_tree;
pub mod portability_contract;
pub mod public_api;
pub mod query_api;
pub mod relation_cardinality;
pub mod relation_matrix;

// EXT-VIRTQ: production-executed finite products, shared exact-key BFS.
pub mod virtq_graph_products;
