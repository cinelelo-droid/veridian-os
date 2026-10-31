//! CM-4A reduced-domain exhaustive campaign against an independent reference.
//!
//! Domain: 3 service ids, required symbols {Service(s0), Service(s1),
//! Component(c0)=self, Component(c1)}. Enumerate all provided lists (len 0..=4)
//! and required lists (len 0..=4) with repetition, and require the
//! implementation to match an independent reference validator exactly.

mod common;

use common::{cmp, dc, ds, svc};
use crate::component_manifest_types::{
    ComponentId, DependencyId, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId,
};
use crate::component_manifest_validate::{
    validate_service_dependencies, ServiceDependencyValidationError,
};

fn decl(provided: &[ServiceId], required: &[DependencyId]) -> ServiceDependencyDeclarations {
    ServiceDependencyDeclarations::new(
        ProvidedServiceDeclarations::try_from_slice(provided).unwrap(),
        RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
    )
}

/// Independent reference validator. Uses Vec + explicit loops; does NOT reuse
/// the crate's internal helpers.
#[allow(clippy::result_large_err)] // mirrors the production error type by design
fn reference_validate(
    self_id: ComponentId,
    provided: &[ServiceId],
    required: &[DependencyId],
) -> Result<(Vec<ServiceId>, Vec<DependencyId>), ServiceDependencyValidationError> {
    // 1. self-dependency
    for (idx, d) in required.iter().enumerate() {
        if let DependencyId::Component(c) = d {
            if *c == self_id {
                return Err(ServiceDependencyValidationError::SelfComponentDependency {
                    component_id: self_id,
                    index: idx as u8,
                });
            }
        }
    }
    // 2. duplicate provided (smallest duplicate_index, then first_index)
    for j in 0..provided.len() {
        for i in 0..j {
            if provided[i] == provided[j] {
                return Err(ServiceDependencyValidationError::DuplicateProvidedService {
                    service_id: provided[j],
                    first_index: i as u8,
                    duplicate_index: j as u8,
                });
            }
        }
    }
    // 3. duplicate required
    for j in 0..required.len() {
        for i in 0..j {
            if required[i] == required[j] {
                return Err(
                    ServiceDependencyValidationError::DuplicateRequiredDependency {
                        dependency_id: required[j],
                        first_index: i as u8,
                        duplicate_index: j as u8,
                    },
                );
            }
        }
    }
    // 4. sort (independent: Vec::sort_by keyed on the Ord of the values)
    let mut p: Vec<ServiceId> = provided.to_vec();
    p.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let mut r: Vec<DependencyId> = required.to_vec();
    r.sort(); // DependencyId: Ord (Service < Component, then inner)
    Ok((p, r))
}

/// Enumerate all lists of length 0..=max_len over `domain` (with repetition).
fn enumerate(domain: &[u64], max_len: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    // length 0
    out.push(Vec::new());
    for len in 1..=max_len {
        let total = domain.len().pow(len as u32);
        for n in 0..total {
            let mut list = Vec::with_capacity(len);
            let mut x = n;
            for _ in 0..len {
                list.push(x % domain.len());
                x /= domain.len();
            }
            out.push(list);
        }
    }
    out
}

#[test]
fn exhaustive_reference_campaign() {
    let self_id = cmp("org.example.c0");

    let service_domain = [
        svc("org.example.s0"),
        svc("org.example.s1"),
        svc("org.example.s2"),
    ];
    // required symbols: Service(s0), Service(s1), Component(c0)=self, Component(c1)
    let required_domain = [
        ds("org.example.s0"),
        ds("org.example.s1"),
        dc("org.example.c0"),
        dc("org.example.c1"),
    ];

    let provided_lists = enumerate(&[0, 1, 2], 4);
    let required_lists = enumerate(&[0, 1, 2, 3], 4);

    let mut cases = 0u64;
    let mut mismatches = 0u64;

    for pl in &provided_lists {
        let provided: Vec<ServiceId> = pl.iter().map(|&i| service_domain[i]).collect();
        for rl in &required_lists {
            let required: Vec<DependencyId> = rl.iter().map(|&i| required_domain[i]).collect();
            cases += 1;

            let impl_result = validate_service_dependencies(self_id, decl(&provided, &required));
            let ref_result = reference_validate(self_id, &provided, &required);

            let equal = match (&impl_result, &ref_result) {
                (Ok(v), Ok((rp, rr))) => {
                    let ip: Vec<ServiceId> = (0..v.provided_len())
                        .map(|i| v.provided_at(i).unwrap())
                        .collect();
                    let ir: Vec<DependencyId> = (0..v.required_len())
                        .map(|i| v.required_at(i).unwrap())
                        .collect();
                    &ip == rp && &ir == rr
                }
                (Err(e1), Err(e2)) => e1 == e2,
                _ => false,
            };

            if !equal {
                mismatches += 1;
                eprintln!(
                    "MISMATCH provided={provided:?} required={required:?}\n  impl={impl_result:?}\n  ref={ref_result:?}"
                );
            }
        }
    }

    // Document the exact case count in the assertion message.
    assert_eq!(
        cases,
        provided_lists.len() as u64 * required_lists.len() as u64
    );
    // provided_lists: lengths 0..=4 over 3 = 1+3+9+27+81 = 121
    // required_lists: lengths 0..=4 over 4 = 1+4+16+64+256 = 341
    // total = 121 * 341 = 41261
    assert_eq!(cases, 41261, "exhaustive case count");
    assert_eq!(mismatches, 0, "expected 0 mismatches, got {mismatches}");
}
