//! CM-4A permutation campaign (≥10 000 cases).
//!
//! Generate valid (unique) service/dependency sets, build at least two
//! permutations of each, validate both, and require equal validated output.

mod common;

use common::{cmp, dc, ds, svc, SplitMix64, COMPONENT_POOL, SERVICE_POOL};
use crate::component_manifest_types::{
    DependencyId, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId,
};
use crate::component_manifest_validate::validate_service_dependencies;

fn decl(provided: &[ServiceId], required: &[DependencyId]) -> ServiceDependencyDeclarations {
    ServiceDependencyDeclarations::new(
        ProvidedServiceDeclarations::try_from_slice(provided).unwrap(),
        RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
    )
}

/// Fisher-Yates shuffle (in place) using the PRNG.
fn shuffle<T>(rng: &mut SplitMix64, v: &mut [T]) {
    let n = v.len();
    let mut i = n;
    while i > 1 {
        let j = rng.gen_range(i);
        v.swap(i - 1, j);
        i -= 1;
    }
}

const CASES: usize = 10_000;
const SEED: u64 = 0xC4A0_B000_0001;

#[test]
fn permutation_equality_10k() {
    let mut rng = SplitMix64::new(SEED);
    let mut mismatches: u64 = 0;
    let mut panics: u64 = 0;

    for case in 0..CASES {
        // Unique provided services (subset of the pool, no duplicates).
        let mut provided_idx: Vec<usize> = (0..SERVICE_POOL.len()).collect();
        shuffle(&mut rng, &mut provided_idx);
        let pcount = rng.gen_range(SERVICE_POOL.len() + 1);
        let provided: Vec<ServiceId> = provided_idx[..pcount]
            .iter()
            .map(|&i| svc(SERVICE_POOL[i]))
            .collect();

        // Unique required dependencies (distinct DependencyIds across kinds).
        let mut required: Vec<DependencyId> = Vec::new();
        let mut used_service = [false; 8];
        let mut used_component = [false; 8];
        let rcount = rng.gen_range(9); // up to 8 unique
        let mut attempts = 0;
        while required.len() < rcount && attempts < 32 {
            attempts += 1;
            if rng.gen_range(2) == 0 {
                let i = rng.gen_range(SERVICE_POOL.len());
                if !used_service[i] {
                    used_service[i] = true;
                    required.push(ds(SERVICE_POOL[i]));
                }
            } else {
                let i = rng.gen_range(COMPONENT_POOL.len());
                // avoid a self-dependency: skip c0 which we use as self sometimes
                if !used_component[i] {
                    used_component[i] = true;
                    required.push(dc(COMPONENT_POOL[i]));
                }
            }
        }

        // Self component is outside the pools to avoid accidental self-dependency.
        let self_id = cmp("org.example.the-component");

        // Permutation A: original order.
        let pa = provided.clone();
        let ra = required.clone();
        // Permutation B: shuffled order.
        let mut pb = provided.clone();
        let mut rb = required.clone();
        shuffle(&mut rng, &mut pb);
        shuffle(&mut rng, &mut rb);

        let res = std::panic::catch_unwind(|| {
            let va = validate_service_dependencies(self_id, decl(&pa, &ra));
            let vb = validate_service_dependencies(self_id, decl(&pb, &rb));
            (va, vb)
        });

        match res {
            Err(_) => {
                panics += 1;
                eprintln!("PANIC at case {case}, seed {SEED:#x}");
            }
            Ok((va, vb)) => {
                let va = va.expect("permutation A should be valid");
                let vb = vb.expect("permutation B should be valid");
                if va != vb {
                    mismatches += 1;
                    eprintln!("MISMATCH at case {case}, seed {SEED:#x}");
                }
            }
        }
    }

    assert_eq!(panics, 0, "expected 0 panics, got {panics}");
    assert_eq!(mismatches, 0, "expected 0 mismatches, got {mismatches}");
}
