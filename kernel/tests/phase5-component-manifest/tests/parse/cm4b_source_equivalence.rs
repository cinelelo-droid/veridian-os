//! CM-4B source-spelling V2 equivalence (>= 24 000 parses).
//!
//! For >= 2 000 bases, emit the same semantic V2 declarations in 12 formatting
//! variants and require all parses to produce an identical `SourceManifestV2`.

mod common;

use common::{emit_v2, variant_classes};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::ParsedSourceManifest;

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

fn gen_base(rng: &mut Rng) -> (Vec<String>, Vec<String>) {
    let np = rng.range(5);
    let provided: Vec<String> = (0..np)
        .map(|_| format!("\"org.example.svc{}\"", rng.range(1000)))
        .collect();
    let nr = rng.range(5);
    let required: Vec<String> = (0..nr)
        .map(|_| {
            if rng.range(2) == 0 {
                format!("\"service:org.example.dep{}\"", rng.range(1000))
            } else {
                format!("\"component:org.example.cmp{}\"", rng.range(1000))
            }
        })
        .collect();
    (provided, required)
}

#[test]
fn source_spelling_v2_equivalence_24k() {
    let mut rng = Rng::new(0xC4B0_E000_0001);
    let variants = variant_classes();
    let mut total = 0u64;
    let mut class_counts = [0u64; 12];

    for base_idx in 0..2_000usize {
        let (provided, required) = gen_base(&mut rng);
        let mut reference: Option<ParsedSourceManifest> = None;
        for (vi, v) in variants.iter().enumerate() {
            let src = emit_v2(&provided, &required, v);
            let parsed = parse_manifest_document_default(src.as_bytes())
                .unwrap_or_else(|e| panic!("base {base_idx} variant {vi}: {e:?}\n{src}"));
            assert!(
                parsed.as_v2().is_some(),
                "base {base_idx} variant {vi} not V2"
            );
            match &reference {
                None => reference = Some(parsed),
                Some(r) => assert_eq!(&parsed, r, "base {base_idx} variant {vi} mismatch"),
            }
            total += 1;
            class_counts[vi] += 1;
        }
    }

    for (vi, &c) in class_counts.iter().enumerate() {
        assert_eq!(c, 2_000, "variant class {vi} ignored");
    }
    assert!(total >= 24_000, "expected >= 24 000 parses, got {total}");
}
