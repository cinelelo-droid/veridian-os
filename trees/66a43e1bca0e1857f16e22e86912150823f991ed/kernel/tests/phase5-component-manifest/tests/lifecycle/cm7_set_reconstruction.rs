//! CM-7 set reconstruction symmetry campaign (50,000 manifest pairs).
//!
//! For every generated same-component canonical V3 pair this asserts
//! CM-INV-051 and delta completeness:
//!
//! - set reconstruction: `after == (before - removed) ∪ added` for provided
//!   services, required dependencies, and capability requests;
//! - added sets are disjoint from before; removed sets are subsets of before;
//! - reported counts equal iterator lengths and `is_empty` matches set
//!   equality;
//! - changed-kind completeness: the delta reports exactly the canonical
//!   dimensions that differ, in strict normative order;
//! - version and resource relations match independent oracles;
//! - revision-identity and fingerprint facts are mutually consistent.

mod common;

use common::cm6b_dynamic::dynamic_manifest;
use crate::component_manifest_canonical::CanonicalManifestV3;
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, ComponentVersionRelationV1, ResourceLimitRelationV1, RevisionChangeKindV1,
};
use crate::component_manifest_types::{CapabilityRequest, DependencyId, OptionalLimit, ServiceId};
use std::panic::AssertUnwindSafe;

/// Local deterministic SplitMix64 (this crate has no test-support dev-dep).
#[derive(Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn gen_range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }
}

const PAIRS: u64 = 50_000;
const SEED: u64 = 0x00C7_5E75_0000_0001;

fn kind_ord(kind: RevisionChangeKindV1) -> u8 {
    match kind {
        RevisionChangeKindV1::ComponentVersion => 0,
        RevisionChangeKindV1::DisplayName => 1,
        RevisionChangeKindV1::Architecture => 2,
        RevisionChangeKindV1::ExecutionBackend => 3,
        RevisionChangeKindV1::MemoryLimit => 4,
        RevisionChangeKindV1::CpuLimit => 5,
        RevisionChangeKindV1::StorageLimit => 6,
        RevisionChangeKindV1::Entrypoint => 7,
        RevisionChangeKindV1::ProvidedServices => 8,
        RevisionChangeKindV1::RequiredDependencies => 9,
        RevisionChangeKindV1::CapabilityRequests => 10,
    }
}

fn set_eq<T: PartialEq + Clone>(left: &[T], right: &[T]) -> bool {
    left.len() == right.len() && left.iter().all(|item| right.contains(item))
}

fn reconstruct<T: PartialEq + Clone>(before: &[T], removed: &[T], added: &[T]) -> Vec<T> {
    let mut out: Vec<T> = before
        .iter()
        .filter(|item| !removed.contains(item))
        .cloned()
        .collect();
    out.extend(added.iter().cloned());
    out
}

fn version_oracle(
    before: &CanonicalManifestV3,
    after: &CanonicalManifestV3,
) -> ComponentVersionRelationV1 {
    use std::cmp::Ordering;
    match before.component_version().cmp(&after.component_version()) {
        Ordering::Equal => ComponentVersionRelationV1::Equal,
        Ordering::Less => ComponentVersionRelationV1::Forward,
        Ordering::Greater => ComponentVersionRelationV1::Backward,
    }
}

fn resource_oracle<T: PartialEq + Copy + PartialOrd>(
    before: OptionalLimit<T>,
    after: OptionalLimit<T>,
) -> ResourceLimitRelationV1 {
    match (before, after) {
        (OptionalLimit::Unspecified, OptionalLimit::Unspecified) => {
            ResourceLimitRelationV1::Unchanged
        }
        (OptionalLimit::Unspecified, OptionalLimit::Limited(_)) => {
            ResourceLimitRelationV1::Introduced
        }
        (OptionalLimit::Limited(_), OptionalLimit::Unspecified) => ResourceLimitRelationV1::Removed,
        (OptionalLimit::Limited(x), OptionalLimit::Limited(y)) => {
            if x == y {
                ResourceLimitRelationV1::Unchanged
            } else if x < y {
                ResourceLimitRelationV1::Increased
            } else {
                ResourceLimitRelationV1::Decreased
            }
        }
    }
}

#[test]
fn cm7_set_reconstruction_symmetry_50k() {
    let mut rng = SplitMix64::new(SEED);
    let mut pairs = 0u64;
    let mut reconstruction_checks = 0u64;
    let mut kind_checks = 0u64;
    let mut relation_checks = 0u64;
    let mut changed_pairs = 0u64;
    let mut identical_pairs = 0u64;
    let mut panicked = 0u64;

    for _ in 0..PAIRS {
        let seed_a = rng.next_u64() % 1_000_000;
        let seed_b = rng.next_u64() % 1_000_000;
        let same_a = rng.gen_range(2) == 1;
        let same_b = rng.gen_range(2) == 1;
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let before = dynamic_manifest(seed_a, same_a);
            let after = dynamic_manifest(seed_b, same_b);
            let delta = revision_delta_v1(&before, &after)
                .expect("same-component identity must always succeed");

            // --- Provided services ---
            let before_services: Vec<ServiceId> =
                before.service_dependencies().provided_iter().collect();
            let after_services: Vec<ServiceId> =
                after.service_dependencies().provided_iter().collect();
            let provided = delta.provided_services();
            let added: Vec<ServiceId> = provided.added_iter().collect();
            let removed: Vec<ServiceId> = provided.removed_iter().collect();
            assert_eq!(added.len(), provided.added_len() as usize);
            assert_eq!(removed.len(), provided.removed_len() as usize);
            assert!(added.iter().all(|item| !before_services.contains(item)));
            assert!(removed.iter().all(|item| before_services.contains(item)));
            let rebuilt = reconstruct(&before_services, &removed, &added);
            assert!(
                set_eq(&rebuilt, &after_services),
                "provided service set reconstruction failed"
            );
            assert_eq!(
                provided.is_empty(),
                set_eq(&before_services, &after_services)
            );

            // --- Required dependencies ---
            let before_deps: Vec<DependencyId> =
                before.service_dependencies().required_iter().collect();
            let after_deps: Vec<DependencyId> =
                after.service_dependencies().required_iter().collect();
            let required = delta.required_dependencies();
            let added_d: Vec<DependencyId> = required.added_iter().collect();
            let removed_d: Vec<DependencyId> = required.removed_iter().collect();
            assert_eq!(added_d.len(), required.added_len() as usize);
            assert_eq!(removed_d.len(), required.removed_len() as usize);
            assert!(added_d.iter().all(|item| !before_deps.contains(item)));
            assert!(removed_d.iter().all(|item| before_deps.contains(item)));
            let rebuilt_d = reconstruct(&before_deps, &removed_d, &added_d);
            assert!(
                set_eq(&rebuilt_d, &after_deps),
                "required dependency set reconstruction failed"
            );
            assert_eq!(required.is_empty(), set_eq(&before_deps, &after_deps));

            // --- Capability requests ---
            let before_caps: Vec<CapabilityRequest> = before.capability_requests().iter().collect();
            let after_caps: Vec<CapabilityRequest> = after.capability_requests().iter().collect();
            let caps = delta.capability_requests();
            let added_c: Vec<CapabilityRequest> = caps.added_iter().collect();
            let removed_c: Vec<CapabilityRequest> = caps.removed_iter().collect();
            assert_eq!(added_c.len(), caps.added_len() as usize);
            assert_eq!(removed_c.len(), caps.removed_len() as usize);
            assert!(added_c.iter().all(|item| !before_caps.contains(item)));
            assert!(removed_c.iter().all(|item| before_caps.contains(item)));
            let rebuilt_c = reconstruct(&before_caps, &removed_c, &added_c);
            assert!(
                set_eq(&rebuilt_c, &after_caps),
                "capability request set reconstruction failed"
            );
            assert_eq!(caps.is_empty(), set_eq(&before_caps, &after_caps));

            // --- Changed-kind completeness and normative order ---
            let mut expected: Vec<RevisionChangeKindV1> = Vec::new();
            if before.component_version() != after.component_version() {
                expected.push(RevisionChangeKindV1::ComponentVersion);
            }
            if before.display_name() != after.display_name() {
                expected.push(RevisionChangeKindV1::DisplayName);
            }
            if before.architecture() != after.architecture() {
                expected.push(RevisionChangeKindV1::Architecture);
            }
            if before.execution_backend() != after.execution_backend() {
                expected.push(RevisionChangeKindV1::ExecutionBackend);
            }
            if before.resource_limits().memory() != after.resource_limits().memory() {
                expected.push(RevisionChangeKindV1::MemoryLimit);
            }
            if before.resource_limits().cpu() != after.resource_limits().cpu() {
                expected.push(RevisionChangeKindV1::CpuLimit);
            }
            if before.resource_limits().storage() != after.resource_limits().storage() {
                expected.push(RevisionChangeKindV1::StorageLimit);
            }
            if before.entrypoint() != after.entrypoint() {
                expected.push(RevisionChangeKindV1::Entrypoint);
            }
            if !set_eq(&before_services, &after_services) {
                expected.push(RevisionChangeKindV1::ProvidedServices);
            }
            if !set_eq(&before_deps, &after_deps) {
                expected.push(RevisionChangeKindV1::RequiredDependencies);
            }
            if !set_eq(&before_caps, &after_caps) {
                expected.push(RevisionChangeKindV1::CapabilityRequests);
            }
            let reported: Vec<RevisionChangeKindV1> = delta.changed_iter().collect();
            assert_eq!(reported, expected, "changed-kind completeness mismatch");
            assert_eq!(delta.changed_len() as usize, reported.len());
            let ords: Vec<u8> = reported.iter().map(|kind| kind_ord(*kind)).collect();
            assert!(
                ords.windows(2).all(|w| w[0] < w[1]),
                "kinds not strictly normative"
            );
            assert_eq!(delta.is_empty(), expected.is_empty());

            // --- Relations vs independent oracles ---
            assert_eq!(delta.version_relation(), version_oracle(&before, &after));
            assert_eq!(
                delta.memory_limit_relation(),
                resource_oracle(
                    before.resource_limits().memory(),
                    after.resource_limits().memory()
                )
            );
            assert_eq!(
                delta.cpu_limit_relation(),
                resource_oracle(
                    before.resource_limits().cpu(),
                    after.resource_limits().cpu()
                )
            );
            assert_eq!(
                delta.storage_limit_relation(),
                resource_oracle(
                    before.resource_limits().storage(),
                    after.resource_limits().storage()
                )
            );

            // --- Revision identity and fingerprint consistency ---
            let identity_equal = before == after;
            assert_eq!(delta.same_revision_identity(), identity_equal);
            assert_eq!(delta.fingerprint_changed(), !identity_equal);
            let facts = crate::component_manifest_lifecycle_model::update_compatibility_facts_v1(&delta);
            assert_eq!(facts.provided_services_added(), provided.added_len());
            assert_eq!(facts.provided_services_removed(), provided.removed_len());
            assert_eq!(facts.required_dependencies_added(), required.added_len());
            assert_eq!(
                facts.required_dependencies_removed(),
                required.removed_len()
            );
            assert_eq!(facts.capability_requests_added(), caps.added_len());
            assert_eq!(facts.capability_requests_removed(), caps.removed_len());

            (expected.is_empty(),)
        }));
        match outcome {
            Ok((identical,)) => {
                if identical {
                    identical_pairs += 1;
                } else {
                    changed_pairs += 1;
                }
                reconstruction_checks += 3;
                kind_checks += 1;
                relation_checks += 4;
            }
            Err(_) => panicked += 1,
        }
        pairs += 1;
    }

    assert_eq!(panicked, 0, "set reconstruction campaign panicked");
    assert_eq!(pairs, PAIRS);
    assert!(changed_pairs > 0);
    println!(
        "CM-7 set reconstruction: pairs={pairs} reconstruction_checks={reconstruction_checks} \
         kind_checks={kind_checks} relation_checks={relation_checks} \
         changed={changed_pairs} identical={identical_pairs} panics=0"
    );
}
