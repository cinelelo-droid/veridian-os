//! CM-7 binary frame mutation and fault-injection campaign (CM-INV-052).
//!
//! 64 base assessment frames (32 small seed-generated profiles + 32 large
//! near-maximum profiles) are corrupted into 50,000+ variants:
//!
//! 1. systematic single-bit flips over every bit of one small and one large
//!    frame;
//! 2. 20,000 random single-bit flips across all frames;
//! 3. every truncation prefix of eight frames;
//! 4. 2,000 garbage appends;
//! 5. 2,000 random two-position byte swaps.
//!
//! Every variant is handed to the independent test-only frame inspector under
//! `catch_unwind`. Requirements: zero panics; zero silent acceptance (a
//! byte-changed frame must either be rejected outright or decode to a
//! structurally different assessment). Production exposes no decoder at all
//! (CM-INV-047), so no production API ever consumes frame bytes.

mod common;

use common::dynamic::{base_owned, canonical_owned, dynamic_pair, vocab_capabilities, OwnedParts};
use common::inspector::inspect;
use crate::component_manifest_types::{
    ByteCount, ComponentId, DependencyId, LinuxGuestExecutable, MilliCores, OptionalLimit,
    ServiceId, SourceEntrypoint,
};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1, update_assessment_v1,
    MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN,
};
use std::panic::AssertUnwindSafe;

const RANDOM_MUTATIONS: u64 = 20_000;
const APPEND_MUTATIONS: u64 = 2_000;
const SWAP_MUTATIONS: u64 = 2_000;
const SEED: u64 = 0x00C7_F207_0000_0001;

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

/// Build a valid 128-byte identifier with a unique (tag, index) core.
///
/// Layout: `org` (3) + `.` + 60-byte segment + `.` + 63-byte segment = 128.
fn id_128(kind: &str, tag: &str, index: u32) -> String {
    let mut seg1 = format!("cm7mut-{kind}-{tag}{:04}", index % 10_000);
    while seg1.len() < 60 {
        seg1.push('m');
    }
    seg1.truncate(60);
    let mut seg2 = format!("s{index:08}");
    while seg2.len() < 63 {
        seg2.push('n');
    }
    seg2.truncate(63);
    let out = format!("org.{seg1}.{seg2}");
    assert_eq!(out.len(), 128);
    out
}

fn padded_path(index: u64) -> String {
    let mut p = format!("/opt/cm7/mutation/large{index:02}/bin/exec");
    while p.len() < 192 {
        p.push('x');
    }
    p.truncate(192);
    p
}

fn padded_symbol(index: u64) -> String {
    let mut s = format!("cm7_mutation_large_{index:02}_entry");
    while s.len() < 64 {
        s.push('s');
    }
    s.truncate(64);
    s
}

/// A large near-maximum assessment profile. Each side declares the maximum
/// set cardinalities (16 provided, 32 required, 32 capabilities) with
/// 128-byte identifiers, and the two sides are almost fully disjoint, so the
/// encoded assessment frame carries large added AND removed sections. The
/// backend differs (native 64-byte symbol vs Linux 192-byte path), forcing
/// all eleven change kinds.
fn large_owned(index: u64) -> (OwnedParts, OwnedParts) {
    fn side(
        tag: &str,
    ) -> (
        Vec<ServiceId>,
        Vec<DependencyId>,
        Vec<crate::component_manifest_types::CapabilityRequest>,
    ) {
        let provided = (0..16u32)
            .map(|i| ServiceId::new(&id_128("prov", tag, i)).unwrap())
            .collect();
        // 25 mixed-kind dependencies plus the 7 service dependencies required
        // by the 7 side-specific service capability requests (CM-5A rule).
        let mut required: Vec<DependencyId> = (0..25u32)
            .map(|i| {
                if i % 2 == 0 {
                    DependencyId::from_service(ServiceId::new(&id_128("req", tag, i)).unwrap())
                } else {
                    DependencyId::from_component(ComponentId::new(&id_128("cmp", tag, i)).unwrap())
                }
            })
            .collect();
        for i in 0..7u32 {
            required.push(DependencyId::from_service(
                ServiceId::new(&id_128("svc", tag, i)).unwrap(),
            ));
        }
        let mut caps = vocab_capabilities();
        for i in 0..7u32 {
            caps.push(crate::component_manifest_types::CapabilityRequest::Service(
                crate::component_manifest_types::ServiceCapabilityRequest::new(
                    ServiceId::new(&id_128("svc", tag, i)).unwrap(),
                    crate::component_manifest_types::ServiceOperation::Invoke,
                ),
            ));
        }
        (provided, required, caps)
    }

    let mut before = base_owned("org.example.cm7.mutation.large");
    let mut after = base_owned("org.example.cm7.mutation.large");
    after.version = (2, 0, 0, None);
    let (prov_b, req_b, caps_b) = side("b");
    let (prov_a, req_a, caps_a) = side("a");
    before.provided = prov_b;
    before.required = req_b;
    before.capabilities = caps_b;
    after.provided = prov_a;
    after.required = req_a;
    after.capabilities = caps_a;
    for parts in [&mut before, &mut after] {
        parts.memory = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
        parts.cpu = OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap());
        parts.storage = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    }
    before.display = Some(format!("CM7 Mutation Large Before {index:02}"));
    after.display = Some(format!("CM7 Mutation Large After {index:02}"));
    before.entrypoint = SourceEntrypoint::Native(
        crate::component_manifest_types::NativeSymbol::new(&padded_symbol(index)).unwrap(),
    );
    after.backend = crate::component_manifest_types::ExecutionBackend::LinuxGuest;
    after.entrypoint =
        SourceEntrypoint::Linux(LinuxGuestExecutable::new(&padded_path(index)).unwrap());
    (before, after)
}

fn encode_frame(before: &OwnedParts, after: &OwnedParts) -> Vec<u8> {
    let before_canonical = canonical_owned(before);
    let after_canonical = canonical_owned(after);
    let assessment = update_assessment_v1(&before_canonical, &after_canonical)
        .expect("same-component pair must construct");
    let len = encoded_len_update_assessment_v1(&assessment) as usize;
    let mut buffer = vec![0u8; MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN as usize];
    let frame =
        encode_update_assessment_v1_into(&assessment, &mut buffer).expect("max buffer must accept");
    assert_eq!(frame.len(), len);
    frame.to_vec()
}

#[test]
fn cm7_frame_mutation_fault_injection_50k() {
    // Build the base frame corpus.
    let mut frames: Vec<Vec<u8>> = Vec::with_capacity(64);
    for index in 0..32u64 {
        let (before, after) = dynamic_pair(index.wrapping_mul(1_000_003) + 11);
        frames.push(encode_frame(&before, &after));
    }
    for index in 0..32u64 {
        let (before, after) = large_owned(index);
        frames.push(encode_frame(&before, &after));
    }
    let baselines: Vec<String> = frames
        .iter()
        .map(|frame| {
            format!(
                "{:?}",
                inspect(frame).expect("production frame must inspect cleanly")
            )
        })
        .collect();

    let mut total = 0u64;
    let mut hard_rejects = 0u64;
    let mut detected_diffs = 0u64;
    let mut silent = 0u64;
    let mut panicked = 0u64;

    let mut check = |variant: &[u8], baseline_index: usize| {
        total += 1;
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| inspect(variant)));
        match outcome {
            Err(_) => panicked += 1,
            Ok(Err(_)) => hard_rejects += 1,
            Ok(Ok(decoded)) => {
                let text = format!("{decoded:?}");
                if text == baselines[baseline_index] {
                    silent += 1;
                } else {
                    detected_diffs += 1;
                }
            }
        }
    };

    // 1. Systematic single-bit sweeps over one small and one large frame.
    for frame_index in [0usize, 40] {
        let frame = &frames[frame_index];
        let mut variant = frame.clone();
        for position in 0..frame.len() {
            for bit in 0..8u8 {
                variant[position] ^= 1 << bit;
                check(&variant, frame_index);
                variant[position] ^= 1 << bit;
            }
        }
    }

    let mut rng = SplitMix64::new(SEED);

    // 2. Random single-bit flips across all frames.
    for _ in 0..RANDOM_MUTATIONS {
        let frame_index = rng.gen_range(frames.len());
        let frame = &frames[frame_index];
        let mut variant = frame.clone();
        let position = rng.gen_range(variant.len());
        let bit = rng.gen_range(8) as u8;
        variant[position] ^= 1 << bit;
        check(&variant, frame_index);
    }

    // 3. Every truncation prefix of eight frames (small + large mix).
    for frame_index in [0usize, 4, 8, 16, 32, 40, 48, 56] {
        let frame = &frames[frame_index];
        for keep in 0..frame.len() {
            check(&frame[..keep], frame_index);
        }
    }

    // 4. Garbage appends.
    for _ in 0..APPEND_MUTATIONS {
        let frame_index = rng.gen_range(frames.len());
        let frame = &frames[frame_index];
        let extra = 1 + rng.gen_range(32);
        let mut variant = frame.clone();
        for _ in 0..extra {
            variant.push((rng.next_u64() & 0xFF) as u8);
        }
        check(&variant, frame_index);
    }

    // 5. Byte swaps (distinct positions with distinct values: a swap of two
    // equal-valued bytes changes nothing and is not a corruption).
    let mut no_change_skips = 0u64;
    for _ in 0..SWAP_MUTATIONS {
        let frame_index = rng.gen_range(frames.len());
        let frame = &frames[frame_index];
        let mut variant = frame.clone();
        let a = rng.gen_range(variant.len());
        let mut b = rng.gen_range(variant.len());
        if b == a {
            b = (a + 1) % variant.len();
        }
        if variant[a] == variant[b] {
            no_change_skips += 1;
            continue;
        }
        variant.swap(a, b);
        check(&variant, frame_index);
    }

    assert_eq!(panicked, 0, "frame inspection panicked on corrupted input");
    assert_eq!(
        silent, 0,
        "corrupted frame decoded identically to its original"
    );
    assert!(total >= 50_000, "mutation count below the campaign minimum");
    assert_eq!(total, hard_rejects + detected_diffs + silent);
    println!(
        "CM-7 frame mutation: variants={total} hard_rejects={hard_rejects} \
         detected_diffs={detected_diffs} silent={silent} no_change_swaps_skipped={no_change_skips} panics=0"
    );
}
