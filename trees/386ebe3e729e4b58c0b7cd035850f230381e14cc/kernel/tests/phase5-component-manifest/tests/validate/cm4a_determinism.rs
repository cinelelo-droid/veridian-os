//! CM-4A determinism and panic-freedom (≥25 000 cases).
//!
//! Validate equivalent inputs twice (including valid, duplicate, self-dependency,
//! multiple-error, and maximum-size inputs), compare the integral result, under
//! catch_unwind.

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

const CASES: usize = 25_000;
const SEED: u64 = 0xC4A0_D000_0001;

#[test]
fn determinism_and_panic_freedom_25k() {
    let mut rng = SplitMix64::new(SEED);
    let mut panics: u64 = 0;
    let mut nondeterminism: u64 = 0;

    let self_id = cmp("org.example.the-component");

    for case in 0..CASES {
        // Build a provided list; sometimes inject a duplicate.
        let pcount = rng.gen_range(SERVICE_POOL.len() + 1);
        let mut provided: Vec<ServiceId> = (0..pcount)
            .map(|_| svc(SERVICE_POOL[rng.gen_range(SERVICE_POOL.len())]))
            .collect();
        if rng.gen_range(4) == 0 && !provided.is_empty() {
            // inject a duplicate of the first entry
            provided.push(provided[0]);
        }

        // Build a required list; sometimes inject self-dep or duplicate.
        let rcount = rng.gen_range(COMPONENT_POOL.len() + 1);
        let mut required: Vec<DependencyId> = (0..rcount)
            .map(|_| {
                if rng.gen_range(2) == 0 {
                    ds(SERVICE_POOL[rng.gen_range(SERVICE_POOL.len())])
                } else {
                    dc(COMPONENT_POOL[rng.gen_range(COMPONENT_POOL.len())])
                }
            })
            .collect();
        let inject = rng.gen_range(4);
        if inject == 0 && !required.is_empty() {
            required.push(required[0]); // duplicate
        } else if inject == 1 {
            required.push(dc("org.example.the-component")); // self-dependency
        }

        let d1 = decl(&provided, &required);
        let d2 = decl(&provided, &required);

        let res = std::panic::catch_unwind(|| {
            let r1 = validate_service_dependencies(self_id, d1);
            let r2 = validate_service_dependencies(self_id, d2);
            (r1, r2)
        });

        match res {
            Err(_) => {
                panics += 1;
                eprintln!("PANIC at case {case}, seed {SEED:#x}");
            }
            Ok((r1, r2)) => {
                if r1 != r2 {
                    nondeterminism += 1;
                    eprintln!(
                        "NONDETERMINISM at case {case}, seed {SEED:#x}\n  provided={provided:?}\n  required={required:?}\n  r1={r1:?}\n  r2={r2:?}"
                    );
                }
            }
        }
    }

    assert_eq!(panics, 0, "expected 0 panics, got {panics}");
    assert_eq!(
        nondeterminism, 0,
        "expected 0 nondeterminism, got {nondeterminism}"
    );
}

#[test]
fn max_size_lists_valid_deterministic() {
    // 16 unique provided + 32 unique required, validated twice → equal.
    let self_id = cmp("org.example.max");
    let mut provided: Vec<ServiceId> = Vec::new();
    for i in 0..16u8 {
        provided.push(svc(&std::format!("org.example.svc{i:02}")));
    }
    let mut required: Vec<DependencyId> = Vec::new();
    for i in 0..16u8 {
        required.push(ds(&std::format!("org.example.dep{i:02}")));
    }
    for i in 0..16u8 {
        required.push(dc(&std::format!("org.example.cmp{i:02}")));
    }
    let r1 = validate_service_dependencies(self_id, decl(&provided, &required)).unwrap();
    let r2 = validate_service_dependencies(self_id, decl(&provided, &required)).unwrap();
    assert_eq!(r1, r2);
    assert_eq!(r1.provided_len(), 16);
    assert_eq!(r1.required_len(), 32);
}
