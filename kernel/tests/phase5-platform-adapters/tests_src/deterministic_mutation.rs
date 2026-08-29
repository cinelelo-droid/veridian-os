//! Deterministic mutation hardening (P2-R10C).
//!
//! 4096 × 4 families = 16384 real parser/adapter executions.

#![allow(clippy::err_expect)]

#[path = "host_mutation_campaign.rs"]
mod host_mutation_campaign;

use host_mutation_campaign::run_full_campaign;

#[test]
fn deterministic_mutation_four_families_16384() {
    let total = run_full_campaign();
    assert_eq!(total.attempted, 16384);
    assert_eq!(total.panics, 0);
    assert_eq!(total.nondeterministic, 0);
    assert_eq!(total.successes + total.rejections, 16384);
}
