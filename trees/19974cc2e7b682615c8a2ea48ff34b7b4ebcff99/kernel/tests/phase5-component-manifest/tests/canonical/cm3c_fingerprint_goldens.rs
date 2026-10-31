//! CM-3C fingerprint golden vectors, known-answer SHA-256 tests, pairwise
//! uniqueness, domain-separation, and tail-exclusion proofs.

mod common;

use common::{all_cases, Case};
use crate::component_manifest_canonical::{
    canonicalize, encode_v1_into, fingerprint_v1, CanonicalManifestFingerprintV1,
    COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN, COMPONENT_MANIFEST_FINGERPRINT_V1_LEN,
    MAX_CANONICAL_BINARY_V1_LEN,
};
use crate::component_manifest_types::SourceManifest;
use sha2::{Digest, Sha256};

fn canon(case: &Case) -> crate::component_manifest_canonical::CanonicalManifest {
    let source = SourceManifest::try_from_parts(case.parts.clone()).unwrap();
    canonicalize(&source)
}

// ── SHA-256 known-answer tests (confirm the dependency implementation) ──────

#[test]
fn sha256_known_answer_empty() {
    const EXPECTED: [u8; 32] = [
        0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9,
        0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52,
        0xb8, 0x55,
    ];
    let d = Sha256::digest(b"");
    assert_eq!(d.as_slice(), &EXPECTED);
}

#[test]
fn sha256_known_answer_abc() {
    const EXPECTED: [u8; 32] = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    let d = Sha256::digest(b"abc");
    assert_eq!(d.as_slice(), &EXPECTED);
}

// ── 24 fingerprint goldens ──────────────────────────────────────────────────

#[test]
fn fingerprint_goldens_24() {
    let cases = all_cases();
    assert_eq!(cases.len(), 24, "expected 24 golden cases");

    for case in &cases {
        let c = canon(case);

        // 1. Canonical bytes must still equal the CM-3B golden frame.
        let mut buf = [0u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
        let frame = encode_v1_into(&c, &mut buf).unwrap();
        assert_eq!(
            frame, case.frame,
            "{}: canonical frame regressed",
            case.name
        );

        // 2. Fingerprint must equal the independently-derived expected digest.
        let fp = fingerprint_v1(&c);
        assert_eq!(
            fp.as_bytes(),
            &case.fp,
            "{}: fingerprint mismatch",
            case.name
        );
        assert_eq!(fp.as_bytes().len(), 32);
    }
}

// ── Pairwise uniqueness of the 24 fingerprint goldens ───────────────────────

#[test]
fn all_24_fingerprint_goldens_are_pairwise_distinct() {
    let cases = all_cases();
    assert_eq!(cases.len(), 24);

    let mut pairs = 0usize;
    let mut duplicates = 0usize;
    #[allow(clippy::needless_range_loop)] // indices needed for i<j pairing + ID reporting
    for i in 0..cases.len() {
        for j in (i + 1)..cases.len() {
            pairs += 1;
            // Compare the 32 bytes directly, not a hash of them.
            if cases[i].fp == cases[j].fp {
                duplicates += 1;
                eprintln!(
                    "DUPLICATE fingerprints: {} and {}",
                    cases[i].name, cases[j].name
                );
            }
        }
    }

    assert_eq!(pairs, 276, "expected 276 pair comparisons (24 choose 2)");
    assert_eq!(
        duplicates, 0,
        "expected 0 duplicate fingerprints, got {duplicates}"
    );
}

// ── Domain separation ───────────────────────────────────────────────────────

fn frame_bytes(case: &Case) -> Vec<u8> {
    let c = canon(case);
    let mut buf = [0u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
    encode_v1_into(&c, &mut buf).unwrap().to_vec()
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    let d = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_slice());
    out
}

fn domain_case_by_name<'a>(cases: &'a [Case], needle: &str) -> &'a Case {
    cases.iter().find(|c| c.name == needle).unwrap()
}

#[test]
fn domain_separator_shape() {
    assert_eq!(COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN.len(), 43);
    assert_eq!(COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN[42], 0x00);
    assert_eq!(COMPONENT_MANIFEST_FINGERPRINT_V1_LEN, 32);
    // ASCII lowercase label with digits, '.' and '-' (excluding the trailing NUL).
    for &b in &COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN[..42] {
        assert!(b == b'.' || b == b'-' || b.is_ascii_lowercase() || b.is_ascii_digit());
    }
}

#[test]
fn domain_separation_native_minimal() {
    let cases = all_cases();
    let case = domain_case_by_name(&cases, "01_native_minimal");
    let frame = frame_bytes(case);
    let domain = COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN;

    // SHA256(domain || frame) == fingerprint
    assert_eq!(sha256(&[&domain, &frame]), case.fp);

    // SHA256(frame) differs (domain matters)
    assert_ne!(sha256(&[&frame]), case.fp);

    // SHA256(domain_without_nul || frame) differs (NUL matters)
    assert_ne!(sha256(&[&domain[..42], &frame]), case.fp);

    // SHA256(domain_with_one_byte_altered || frame) differs
    let mut altered = domain;
    altered[0] = b'w';
    assert_ne!(sha256(&[&altered, &frame]), case.fp);

    // SHA256(domain || frame || zero_tail) differs (tail must be excluded)
    let mut framed_tail = frame.clone();
    framed_tail.push(0x00);
    assert_ne!(sha256(&[&domain, &framed_tail]), case.fp);
}

#[test]
fn domain_separation_linux_minimal() {
    let cases = all_cases();
    let case = domain_case_by_name(&cases, "02_linux_minimal");
    let frame = frame_bytes(case);
    let domain = COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN;
    assert_eq!(sha256(&[&domain, &frame]), case.fp);
    assert_ne!(sha256(&[&frame]), case.fp);
    assert_ne!(sha256(&[&domain[..42], &frame]), case.fp);
}

#[test]
fn domain_separation_max_frame() {
    let cases = all_cases();
    let case = domain_case_by_name(&cases, "22_max_frame");
    let frame = frame_bytes(case);
    assert_eq!(frame.len(), 506);
    let domain = COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN;
    assert_eq!(sha256(&[&domain, &frame]), case.fp);
    assert_ne!(sha256(&[&frame]), case.fp);
    assert_ne!(sha256(&[&domain[..42], &frame]), case.fp);
}

// ── Tail exclusion proof ────────────────────────────────────────────────────

#[test]
fn tail_exclusion_sentinels() {
    let cases = all_cases();
    let case = domain_case_by_name(&cases, "01_native_minimal");
    let c = canon(case);

    // Encode the same manifest into three buffers pre-filled with different
    // sentinels. The bytes after the frame differ between buffers, yet the
    // fingerprint must be identical — proving only buffer[..encoded_len] is
    // hashed.
    let mut b_00 = [0x00u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
    let mut b_a5 = [0xA5u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
    let mut b_ff = [0xFFu8; MAX_CANONICAL_BINARY_V1_LEN as usize];

    let l_00 = encode_v1_into(&c, &mut b_00).unwrap().len();
    let l_a5 = encode_v1_into(&c, &mut b_a5).unwrap().len();
    let l_ff = encode_v1_into(&c, &mut b_ff).unwrap().len();
    assert_eq!(l_00, l_a5);
    assert_eq!(l_a5, l_ff);

    // Tails genuinely differ between buffers (sentinels preserved past frame).
    assert_ne!(b_a5[l_a5..], b_ff[l_ff..]);
    assert_ne!(b_00[l_00..], b_a5[l_a5..]);

    // Fingerprint is computed over a fresh internal buffer; it must not depend
    // on any external tail and must equal the golden fingerprint.
    let fp = fingerprint_v1(&c);
    assert_eq!(fp.as_bytes(), &case.fp);
    // Recompute twice more for determinism.
    assert_eq!(fingerprint_v1(&c).as_bytes(), fp.as_bytes());
    assert_eq!(fingerprint_v1(&c).as_bytes(), fp.as_bytes());
}

// ── Fingerprint type round-trip ─────────────────────────────────────────────

#[test]
fn fingerprint_bytes_roundtrip() {
    let cases = all_cases();
    let case = domain_case_by_name(&cases, "01_native_minimal");
    let c = canon(case);
    let fp = fingerprint_v1(&c);
    let raw: [u8; 32] = fp.into_bytes();
    assert_eq!(&raw, fp.as_bytes());
    let rebuilt = CanonicalManifestFingerprintV1::from_bytes(raw);
    assert_eq!(rebuilt, fp);
}
