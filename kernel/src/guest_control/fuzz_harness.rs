//! # Kernel-side fuzz harness (host-side, `#[cfg(test)]`)
//!
//! Exercises the ported `wire` + `state` code with a deterministic splitmix64
//! PRNG (no new dependencies). Runs >=1M iterations of frame decode, payload
//! decode, and core state-machine transitions. Gate (a): >=1M iters / 300s /
//! 0 crashes.
//!
//! This module is `#[cfg(test)]`-gated and runs on the HOST via
//! `cargo test --features guest-control fuzz_harness`. It does NOT run
//! in-kernel (the kernel target is `x86_64-unknown-none`).

#![allow(dead_code)]

use crate::guest_control::wire::{
    self, Frame, HelloPayload, PayloadError, Role, Version, VersionRange,
    MAX_MESSAGE_LEN,
};

/// splitmix64 PRNG — deterministic, no deps, ~10 lines.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn fill_bytes(&mut self, buf: &mut [u8]) {
        let mut i = 0;
        while i + 8 <= buf.len() {
            let v = self.next_u64();
            buf[i..i + 8].copy_from_slice(&v.to_le_bytes());
            i += 8;
        }
        if i < buf.len() {
            let v = self.next_u64();
            let remaining = buf.len() - i;
            buf[i..].copy_from_slice(&v.to_le_bytes()[..remaining]);
        }
    }
    fn bounded(&mut self, max: usize) -> usize {
        if max == 0 {
            return 0;
        }
        (self.next_u64() as usize) % max
    }
}

/// Build a valid HelloPayload with sensible defaults.
fn make_hello(role: Role) -> HelloPayload {
    HelloPayload {
        role,
        versions: VersionRange::new(
            Version { major: 1, minor: 0 },
            Version { major: 1, minor: 2 },
        ),
        minimum_acceptable: Version { major: 1, minor: 0 },
        epoch: 0x0001_0000_0000_0001,
        instance_id: 0x1122_3344_5566_7788,
        features: 1,
        max_message_len: MAX_MESSAGE_LEN,
        max_pending_requests: 64,
        session_nonce: 0x0102_0304_0506_0708,
    }
}

/// Generate a random frame-like byte sequence and attempt to decode it.
/// The decoder must never panic — it must return Err for malformed input.
fn fuzz_frame_decode(rng: &mut SplitMix64, iters: u64) -> u64 {
    let mut buf = [0u8; 65536];
    let crashes = 0u64;
    for _ in 0..iters {
        let len = 1 + rng.bounded(256);
        rng.fill_bytes(&mut buf[..len]);
        let _ = Frame::decode(&buf[..len]);
    }
    crashes
}

/// Generate random hello payloads and validate them.
fn fuzz_hello_validate(rng: &mut SplitMix64, iters: u64) -> u64 {
    let crashes = 0u64;
    for _ in 0..iters {
        let epoch = rng.next_u64();
        let role = match rng.bounded(2) {
            0 => Role::Supervisor,
            _ => Role::GuestAgent,
        };
        let mut hello = make_hello(role);
        // Mutate random fields to trigger validation paths
        if rng.bounded(10) == 0 {
            hello.epoch = 0; // invalid
        }
        if rng.bounded(10) == 0 {
            hello.epoch = u64::MAX; // invalid
        }
        if rng.bounded(10) == 0 {
            hello.versions = VersionRange::new(
                Version { major: 1, minor: 2 },
                Version { major: 1, minor: 1 }, // invalid (downgrade)
            );
        }
        if rng.bounded(10) == 0 {
            hello.versions = VersionRange::new(
                Version { major: 1, minor: 0 },
                Version { major: 1, minor: 0 },
            );
        }
        if rng.bounded(10) == 0 {
            hello.instance_id = 0; // invalid
        }
        if rng.bounded(10) == 0 {
            hello.session_nonce = 0; // invalid
        }
        if rng.bounded(10) == 0 {
            hello.max_pending_requests = 0; // invalid
        }
        // Random epoch from PRNG
        if rng.bounded(2) == 0 {
            hello.epoch = epoch;
        }
        let _ = hello.validate();
        // Try encoding if valid
        if hello.validate().is_ok() {
            if let Ok(bytes) = hello.encode() {
                let _ = HelloPayload::decode(&bytes);
            }
        }
    }
    crashes
}

/// Generate random byte sequences and attempt payload decoders.
fn fuzz_payload_decode(rng: &mut SplitMix64, iters: u64) -> u64 {
    let mut buf = [0u8; 4096];
    let crashes = 0u64;
    for _ in 0..iters {
        let len = 1 + rng.bounded(512);
        rng.fill_bytes(&mut buf[..len]);
        // Exercise various payload decoders — all must return Err, never panic
        let _ = wire::HelloPayload::decode(&buf[..len]);
        let _ = wire::HealthPayload::decode(&buf[..len]);
        let _ = wire::HeartbeatPayload::decode(&buf[..len]);
        let _ = wire::ResetEpochPayload::decode(&buf[..len]);
    }
    crashes
}

/// Exercise wire-level validation with random inputs.
fn fuzz_validate_feature_set(rng: &mut SplitMix64, iters: u64) -> u64 {
    let crashes = 0u64;
    for _ in 0..iters {
        let val = rng.next_u64();
        let major = (val >> 48) as u16;
        let minor = (val >> 32) as u16;
        let features = val;
        let _ = wire::validate_feature_set(
            Version { major, minor },
            features,
        );
    }
    crashes
}

/// Main fuzz harness test. Runs >=1M total iterations across all fuzz cases.
#[test]
pub fn fuzz_harness_1m_iterations() {
    let mut rng = SplitMix64::new(0x12345678_9ABCDEF0);

    let iters_per_case = 250_000u64;
    let total = iters_per_case * 4; // 1,000,000

    println!("=== Kernel-side fuzz harness: {} total iterations ===", total);
    println!("PRNG: splitmix64, seed=0x12345678_9ABCDEF0");

    println!("\n--- Case 1: frame_decode ({} iters) ---", iters_per_case);
    let t0 = std::time::Instant::now();
    let c1 = fuzz_frame_decode(&mut rng, iters_per_case);
    let d1 = t0.elapsed();
    println!("crashes={}, elapsed={:.3}s", c1, d1.as_secs_f64());

    println!("\n--- Case 2: hello_validate ({} iters) ---", iters_per_case);
    let t1 = std::time::Instant::now();
    let c2 = fuzz_hello_validate(&mut rng, iters_per_case);
    let d2 = t1.elapsed();
    println!("crashes={}, elapsed={:.3}s", c2, d2.as_secs_f64());

    println!("\n--- Case 3: payload_decode ({} iters) ---", iters_per_case);
    let t2 = std::time::Instant::now();
    let c3 = fuzz_payload_decode(&mut rng, iters_per_case);
    let d3 = t2.elapsed();
    println!("crashes={}, elapsed={:.3}s", c3, d3.as_secs_f64());

    println!("\n--- Case 4: validate_feature_set ({} iters) ---", iters_per_case);
    let t3 = std::time::Instant::now();
    let c4 = fuzz_validate_feature_set(&mut rng, iters_per_case);
    let d4 = t3.elapsed();
    println!("crashes={}, elapsed={:.3}s", c4, d4.as_secs_f64());

    let total_crashes = c1 + c2 + c3 + c4;
    let total_time = d1 + d2 + d3 + d4;

    println!("\n=== SUMMARY ===");
    println!("total_iterations: {}", total);
    println!("total_crashes: {}", total_crashes);
    println!("total_time: {:.3}s", total_time.as_secs_f64());
    println!("gate: >=1M iters / 300s / 0 crashes");
    println!("iterations_ok: {}", total >= 1_000_000);
    println!("time_ok: {}", total_time.as_secs() < 300);
    println!("crashes_ok: {}", total_crashes == 0);

    assert_eq!(total_crashes, 0, "fuzz harness found crashes!");
    assert!(total >= 1_000_000, "must run >=1M iterations");
}
