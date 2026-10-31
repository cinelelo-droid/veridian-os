//! S7 (Phase 6): consumer fuzz harness.
//!
//! `consume()` end-to-end on random manifests plus `walk_collection()` on
//! random collection containers and `resolve_binary_with_pins()` on random
//! initramfs/pin combinations. The consumer is fail-closed and TOTAL: every
//! input must produce `Ok` or a typed `Err` — any panic is a harness failure.
//!
//! Budget: default smoke = 30 s per phase; the full gate budget (300 s or
//! 1M iterations) runs with `CONSUMER_FUZZ_FULL=1` (the S7 gate run is
//! executed with the full budget and recorded in the evidence sidecar).

use crate::component::collection::walk_collection;
use crate::component::consumer::{consume, resolve_binary_with_pins, EmbeddedManifest};
use crate::test_support::{generate_valid_source, SplitMix64};
use std::time::{Duration, Instant};

const SMOKE_BUDGET: Duration = Duration::from_secs(30);
const FULL_BUDGET: Duration = Duration::from_secs(300);
const FULL_ITERATION_TARGET: u64 = 1_000_000;

fn budget() -> Duration {
    match std::env::var("CONSUMER_FUZZ_FULL") {
        Ok(v) if v == "1" => FULL_BUDGET,
        _ => SMOKE_BUDGET,
    }
}

/// Deterministic random bytes (bounded).
fn random_bytes(rng: &mut SplitMix64, max_len: usize) -> Vec<u8> {
    let len = rng.gen_range(max_len);
    let mut buf = vec![0u8; len];
    rng.fill_bytes(&mut buf);
    buf
}

/// Random VCMC collection container: structured header with random
/// count/offsets over random frame bytes, or fully random bytes.
fn random_collection_bytes(rng: &mut SplitMix64) -> Vec<u8> {
    let mode = rng.gen_range(4);
    let mut file: Vec<u8> = Vec::new();
    if mode < 2 {
        // Structured: header + offset table + random frames.
        let count = 1 + rng.gen_range(8);
        let table_end = (8 + 4 * count) as u64;
        file.extend_from_slice(b"VCMC");
        file.push(count as u8);
        file.push(1 + rng.gen_range(2) as u8); // ABI major (sometimes wrong)
        file.push(rng.gen_range(4) as u8); // ABI minor
        file.push(rng.gen_range(4) as u8); // root index (sometimes wrong)
        let mut offsets: Vec<u64> = Vec::new();
        let mut pos = table_end;
        for _ in 0..count {
            if rng.gen_range(4) == 0 {
                // Sometimes wild offsets: before the table, overlapping,
                // or far out of range.
                pos = rng.next_u64() % 4096;
            } else {
                pos += 1 + rng.gen_range(64) as u64;
            }
            offsets.push(pos);
        }
        for off in &offsets {
            file.extend_from_slice(&off.to_le_bytes());
        }
        file.extend(random_bytes(rng, 512));
        return file;
    }
    if mode == 2 {
        file.extend_from_slice(b"VCMC");
    }
    file.extend(random_bytes(rng, 1024));
    file
}

/// Random manifest document: valid generated source, or random bytes, or
/// mutated valid source (truncation / byte flips / magic injection).
fn random_manifest(rng: &mut SplitMix64) -> Vec<u8> {
    let mode = rng.gen_range(8);
    match mode {
        0 => {
            // Valid source document, no consumer magic — exercises the
            // magic gate.
            let (_, src) = generate_valid_source(rng);
            src.into_bytes()
        }
        1 => {
            // Valid document with the consumer magic prefix.
            let (_, src) = generate_valid_source(rng);
            let mut doc = Vec::with_capacity(src.len() + 5);
            doc.extend_from_slice(&crate::component::validator::MANIFEST_MAGIC);
            doc.push(b'\n');
            doc.extend_from_slice(src.as_bytes());
            doc
        }
        2 => {
            // Mutated valid document: truncation at a random point.
            let (_, src) = generate_valid_source(rng);
            let cut = rng.gen_range(src.len() + 1);
            src.as_bytes()[..cut].to_vec()
        }
        3 => {
            // Mutated valid document: random byte flips.
            let (_, src) = generate_valid_source(rng);
            let mut bytes = src.into_bytes();
            if !bytes.is_empty() {
                let flips = 1 + rng.gen_range(4);
                for _ in 0..flips {
                    let pos = rng.gen_range(bytes.len());
                    bytes[pos] ^= (rng.next_u64() & 0xFF) as u8;
                }
            }
            bytes
        }
        4 => {
            // Magic + random garbage tail.
            let mut doc = Vec::new();
            doc.extend_from_slice(&crate::component::validator::MANIFEST_MAGIC);
            doc.extend(random_bytes(rng, 256));
            doc
        }
        5 => random_collection_bytes(rng),
        _ => random_bytes(rng, 512),
    }
}

fn run_phase(seed: u64, mut f: impl FnMut(&mut SplitMix64)) -> u64 {
    let deadline = Instant::now() + budget();
    let full = budget() == FULL_BUDGET;
    let mut rng = SplitMix64::new(seed);
    let mut iterations: u64 = 0;
    loop {
        f(&mut rng);
        iterations += 1;
        if full && iterations >= FULL_ITERATION_TARGET {
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
    }
    iterations
}

#[test]
fn consumer_fuzz_consume_totality() {
    let n = run_phase(0xC0FF_EE00, |rng| {
        let doc = random_manifest(rng);
        // Totality: Ok or typed Err, never a panic.
        let _ = consume(EmbeddedManifest::new(&doc));
    });
    eprintln!("[consumer-fuzz] consume iterations={n}");
}

#[test]
fn consumer_fuzz_walk_collection_totality() {
    let n = run_phase(0xFACE_B00C, |rng| {
        let file = random_collection_bytes(rng);
        let _ = walk_collection(&file);
    });
    eprintln!("[consumer-fuzz] walk iterations={n}");
}

#[test]
fn consumer_fuzz_resolve_totality() {
    let n = run_phase(0x5EED_5EED, |rng| {
        // Random initramfs + random pins against a valid parsed manifest.
        let (_, src) = generate_valid_source(rng);
        if let Ok(parsed) =
            crate::component::parse::parse_manifest_document_default(src.as_bytes())
        {
            let tar = random_bytes(rng, 2048);
            let mut pins_owned: Vec<(String, [u8; 32])> = Vec::new();
            let pin_count = rng.gen_range(4);
            for _ in 0..pin_count {
                let name_len = 1 + rng.gen_range(16);
                let mut name = vec![0u8; name_len];
                rng.fill_bytes(&mut name);
                let name_str: String = name
                    .iter()
                    .map(|&b| (b'a' + (b % 26)) as char)
                    .collect();
                let mut hash = [0u8; 32];
                rng.fill_bytes(&mut hash);
                pins_owned.push((name_str, hash));
            }
            let pins: Vec<(&str, [u8; 32])> =
                pins_owned.iter().map(|(s, h)| (s.as_str(), *h)).collect();
            let _ = resolve_binary_with_pins(&parsed, &tar, &pins);
        }
    });
    eprintln!("[consumer-fuzz] resolve iterations={n}");
}
