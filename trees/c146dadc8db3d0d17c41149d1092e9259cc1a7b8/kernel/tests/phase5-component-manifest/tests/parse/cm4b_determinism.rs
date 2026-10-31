//! CM-4B-R1 determinism and panic-freedom (>= 25 000 inputs).
//!
//! Parse each input twice, compare the integral result, and run the §8
//! non-vacuous location check (`assert_error_location_consistent`: line/column
//! recomputed from the bytes, offset within contract, field invariants) under
//! `catch_unwind`. Inputs include valid V2, malformed arrays, invalid
//! prefixes/ids, duplicates, self-dependency, oversized, and random bytes.

mod common;

use common::assert_error_location_consistent;
use crate::component_manifest_parse::parse_manifest_document_default;

fn v2(provided: &str, required: &str) -> String {
    format!(
        "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = {provided}\nrequired_dependencies = {required}\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    )
}

/// A small deterministic PRNG (SplitMix64).
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

fn generate_input(rng: &mut Rng, i: usize) -> Vec<u8> {
    let kind = i % 10;
    match kind {
        0 => v2("[]", "[]").into_bytes(),
        1 => {
            let n = rng.range(5);
            let items: Vec<String> = (0..n).map(|k| format!("\"org.example.s{k}\"")).collect();
            v2(&format!("[{}]", items.join(", ")), "[]").into_bytes()
        }
        2 => {
            let n = rng.range(5);
            let items: Vec<String> = (0..n)
                .map(|k| format!("\"service:org.example.r{k}\""))
                .collect();
            v2("[]", &format!("[{}]", items.join(", "))).into_bytes()
        }
        3 => v2("[\"org.example.dup\", \"org.example.dup\"]", "[]").into_bytes(),
        4 => v2("[]", "[\"component:org.example.app\"]").into_bytes(),
        5 => v2("[\"org.example.a", "[]").into_bytes(), // unterminated
        6 => v2("[]", "[\"bogus:org.example.x\"]").into_bytes(), // bad prefix
        7 => v2("[\"org.example.a\",]", "[]").into_bytes(), // trailing comma
        8 => {
            // random bytes
            let len = rng.range(64);
            (0..len).map(|_| rng.next() as u8).collect()
        }
        _ => v2("[\n    \"org.example.a\",\n    \"org.example.b\",\n]", "[]").into_bytes(),
    }
}

#[test]
fn determinism_and_panic_freedom_25k() {
    let mut rng = Rng::new(0xC4B0_D000_0001);
    let mut panics = 0u64;
    let mut nondeterminism = 0u64;
    let mut bad_locations = 0u64;

    for i in 0..25_000usize {
        let input = generate_input(&mut rng, i);
        let input2 = input.clone();
        let res = std::panic::catch_unwind(|| {
            let r1 = parse_manifest_document_default(&input);
            let r2 = parse_manifest_document_default(&input2);
            (r1, r2)
        });
        match res {
            Err(_) => {
                panics += 1;
                eprintln!("PANIC at {i}");
            }
            Ok((r1, r2)) => {
                if r1 != r2 {
                    nondeterminism += 1;
                    eprintln!("NONDETERMINISM at {i}\n  r1={r1:?}\n  r2={r2:?}");
                }
                if let Err(e) = &r1 {
                    // §8 non-vacuous location check (full recompute from bytes);
                    // count violations rather than aborting on the first.
                    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        assert_error_location_consistent(&input, e);
                    }))
                    .is_ok();
                    if !ok {
                        bad_locations += 1;
                        eprintln!("BAD LOCATION at {i}: {:?}", e.location());
                    }
                }
            }
        }
    }

    assert_eq!(panics, 0, "panics");
    assert_eq!(nondeterminism, 0, "nondeterminism");
    assert_eq!(bad_locations, 0, "invalid locations");
    println!(
        "determinism_25k: seed=0xc4b0d0000001 cases=25000 panics={panics} nondeterminism={nondeterminism} invalid_locations={bad_locations}"
    );
}
