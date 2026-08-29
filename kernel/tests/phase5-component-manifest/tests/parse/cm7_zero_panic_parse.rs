//! CM-7 zero-panic fuzz campaign against the production parser (CM-INV-049).
//!
//! Three deterministic sub-campaigns, all seeded with explicit constants:
//!
//! 1. 50,000 pseudo-random byte vectors (including oversized inputs that
//!    exceed the default parse limits) through `parse_manifest_document_default`
//!    and `parse_manifest_default` under `catch_unwind`.
//! 2. 56,000 structured mutations (single-bit flips, truncations, insertions,
//!    swaps) of known-valid V1/V2/V3 sources through the parser.
//! 3. Exhaustive `ParseLimits` boundary combinations, then parses under each
//!    accepted limit profile.
//!
//! Every call must return `Ok` or `Err`; none may unwind.

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_default, parse_manifest_document_default, ParseLimits,
    DEFAULT_MAX_LINE_BYTES, DEFAULT_MAX_SOURCE_BYTES, DEFAULT_MAX_STATEMENTS, HARD_MAX_LINE_BYTES,
    HARD_MAX_SOURCE_BYTES, HARD_MAX_STATEMENTS,
};
use crate::component_manifest_test_support::SplitMix64;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;

const RANDOM_SEED: u64 = 0x00C7_F001_0000_0001;
const MUTATION_SEED: u64 = 0x00C7_F002_0000_0001;
const RANDOM_ITERATIONS: u64 = 50_000;
const MUTATIONS_PER_SOURCE: u64 = 700;

fn panics_as_errors<T>(result: Result<T, Box<dyn std::any::Any + Send>>) -> u64 {
    u64::from(result.is_err())
}

#[test]
fn cm7_random_bytes_never_panic_parser() {
    let mut rng = SplitMix64::new(RANDOM_SEED);
    let mut ok = 0u64;
    let mut err = 0u64;
    let mut panics = 0u64;
    let mut oversized = 0u64;
    let mut buf = vec![0u8; HARD_MAX_SOURCE_BYTES as usize + 64];
    for iteration in 0..RANDOM_ITERATIONS {
        // Most inputs are small; every tenth probes the limit machinery with
        // inputs around and above the default 16,384-byte source ceiling.
        let len = if iteration % 10 == 9 {
            oversized += 1;
            rng.gen_len(15_000, buf.len())
        } else {
            rng.gen_len(0, 4_096)
        };
        rng.fill_bytes(&mut buf[..len]);
        let input = &buf[..len];
        panics += panics_as_errors(std::panic::catch_unwind(AssertUnwindSafe(|| {
            match parse_manifest_document_default(input) {
                Ok(_) => ok += 1,
                Err(_) => err += 1,
            }
        })));
        panics += panics_as_errors(std::panic::catch_unwind(AssertUnwindSafe(|| {
            let _ = parse_manifest_default(input);
        })));
    }
    assert_eq!(panics, 0, "parser panicked on random bytes");
    println!(
        "CM-7 zero-panic random: iterations={RANDOM_ITERATIONS} oversized={oversized} ok={ok} err={err} panics=0"
    );
}

fn corpus_valid_sources() -> Vec<Vec<u8>> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("cm7")
        .join("valid");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| std::fs::read(dir.join(name)).unwrap())
        .collect()
}

fn inline_sources() -> Vec<Vec<u8>> {
    vec![
        // V1 minimal.
        b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.cm7.fuzz.v1\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"cm7\"\n".to_vec(),
        // V2 minimal with services.
        b"manifest_version = \"2.0\"\ncomponent_id = \"org.example.cm7.fuzz.v2\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = [\"org.example.cm7.fuzz.svc\"]\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"cm7\"\n".to_vec(),
        // V3 full.
        b"manifest_version = \"3.0\"\ncomponent_id = \"org.example.cm7.fuzz.v3\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = [\"org.example.cm7.fuzz.svc\"]\nrequired_dependencies = [\"service:org.example.cm7.fuzz.dep\"]\ncapability_requests = [\"compute:gpu:shared\"]\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"cm7\"\n".to_vec(),
    ]
}

#[test]
fn cm7_structured_mutations_never_panic_parser() {
    let mut rng = SplitMix64::new(MUTATION_SEED);
    let mut sources = corpus_valid_sources();
    sources.extend(inline_sources());
    assert!(sources.len() >= 78, "expected corpus + inline sources");

    let mut mutated = 0u64;
    let mut ok = 0u64;
    let mut err = 0u64;
    let mut panics = 0u64;
    for source in &sources {
        for _ in 0..MUTATIONS_PER_SOURCE {
            let mut bytes = source.clone();
            if bytes.is_empty() {
                bytes.push(0);
            }
            match rng.gen_range(4) {
                0 => {
                    // Single-bit flip at a random position.
                    let pos = rng.gen_range(bytes.len());
                    let bit = rng.gen_range(8);
                    bytes[pos] ^= 1 << bit;
                }
                1 => {
                    // Truncate to a random prefix.
                    let keep = rng.gen_range(bytes.len());
                    bytes.truncate(keep);
                }
                2 => {
                    // Insert one random byte at a random position.
                    let pos = rng.gen_range(bytes.len() + 1);
                    let byte = (rng.next_u64() & 0xFF) as u8;
                    bytes.insert(pos, byte);
                }
                _ => {
                    // Swap two positions.
                    let a = rng.gen_range(bytes.len());
                    let b = rng.gen_range(bytes.len());
                    bytes.swap(a, b);
                }
            }
            mutated += 1;
            panics += panics_as_errors(std::panic::catch_unwind(AssertUnwindSafe(|| {
                match parse_manifest_document_default(&bytes) {
                    Ok(_) => ok += 1,
                    Err(_) => err += 1,
                }
            })));
        }
    }
    assert_eq!(panics, 0, "parser panicked on structured mutations");
    println!(
        "CM-7 zero-panic mutations: sources={} per_source={MUTATIONS_PER_SOURCE} mutated={mutated} ok={ok} err={err} panics=0",
        sources.len()
    );
}

// Compile-time sanity: defaults never exceed the hard maxima.
const _: () = assert!(DEFAULT_MAX_SOURCE_BYTES <= HARD_MAX_SOURCE_BYTES);
const _: () = assert!(DEFAULT_MAX_LINE_BYTES <= HARD_MAX_LINE_BYTES);
const _: () = assert!(DEFAULT_MAX_STATEMENTS <= HARD_MAX_STATEMENTS);

#[test]
fn cm7_limits_boundaries_never_panic() {
    // `parse_manifest` is the Schema V1 entry point, so the probe source is
    // a minimal V1 manifest.
    let source = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.cm7.limits\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"cm7\"\n";

    let candidates: [u32; 7] = [
        0,
        1,
        2,
        DEFAULT_MAX_SOURCE_BYTES,
        HARD_MAX_SOURCE_BYTES - 1,
        HARD_MAX_SOURCE_BYTES,
        u32::MAX,
    ];
    let line_candidates: [u16; 6] = [
        0,
        1,
        DEFAULT_MAX_LINE_BYTES,
        HARD_MAX_LINE_BYTES - 1,
        HARD_MAX_LINE_BYTES,
        u16::MAX,
    ];
    let stmt_candidates: [u16; 6] = [
        0,
        1,
        DEFAULT_MAX_STATEMENTS,
        HARD_MAX_STATEMENTS - 1,
        HARD_MAX_STATEMENTS,
        u16::MAX,
    ];

    let mut accepted = 0u64;
    let mut rejected = 0u64;
    let mut parsed = 0u64;
    let mut panics = 0u64;
    for source_limit in candidates {
        for line_limit in line_candidates {
            for statements in stmt_candidates {
                let limits = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    ParseLimits::new(source_limit, line_limit, statements)
                }));
                let limits = match limits {
                    Ok(result) => result,
                    Err(_) => {
                        panics += 1;
                        continue;
                    }
                };
                match limits {
                    Ok(limits) => {
                        accepted += 1;
                        panics +=
                            panics_as_errors(std::panic::catch_unwind(AssertUnwindSafe(|| {
                                if parse_manifest(source, limits).is_ok() {
                                    parsed += 1;
                                }
                            })));
                    }
                    Err(_) => rejected += 1,
                }
            }
        }
    }
    assert_eq!(panics, 0, "limits construction or parse panicked");
    assert!(accepted > 0);
    assert!(rejected > 0);
    assert!(parsed > 0);
    println!(
        "CM-7 limits boundaries: accepted={accepted} rejected={rejected} parsed={parsed} panics=0"
    );
}
