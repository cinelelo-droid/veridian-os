//! Shared test helpers for CM-4A validate integration tests.
//!
//! Lives under `tests/common/` so Cargo does NOT compile it as a test binary.
//! Provides a deterministic PRNG and valid ID pools. No dependency on
//! component-manifest-test-support is added, keeping Cargo.lock unchanged.

#![allow(dead_code)]

use crate::component_manifest_types::{ComponentId, DependencyId, ServiceId};

/// SplitMix64 PRNG (deterministic, test-only).
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn gen_range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() % (bound as u64)) as usize
        }
    }
}

/// A pool of valid service id strings.
pub const SERVICE_POOL: &[&str] = &[
    "org.example.s0",
    "org.example.s1",
    "org.example.s2",
    "org.example.s3",
    "org.example.s4",
    "org.example.s5",
    "org.example.s6",
    "org.example.s7",
];

/// A pool of valid component id strings.
pub const COMPONENT_POOL: &[&str] = &[
    "org.example.c0",
    "org.example.c1",
    "org.example.c2",
    "org.example.c3",
    "org.example.c4",
    "org.example.c5",
    "org.example.c6",
    "org.example.c7",
];

pub fn svc(s: &str) -> ServiceId {
    ServiceId::new(s).unwrap()
}
pub fn cmp(s: &str) -> ComponentId {
    ComponentId::new(s).unwrap()
}
pub fn ds(s: &str) -> DependencyId {
    DependencyId::from_service(svc(s))
}
pub fn dc(s: &str) -> DependencyId {
    DependencyId::from_component(cmp(s))
}
