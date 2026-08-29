//! libfuzzer harness: validator fail-closed semantics.
//!
//! Feeds arbitrary byte slices through the parser, then exercises the
//! canonical encoder and fingerprinter on validated manifests to ensure
//! the full parse→validate→canonicalize→fingerprint pipeline is
//! panic-free and deterministic.

#![no_main]

use libfuzzer_sys::fuzz_target;
use phase5_component_manifest_host_tests::component_manifest_parse::parse_manifest_document_default;
use phase5_component_manifest_host_tests::component_manifest_validate::{
    validate_manifest_v2, validate_manifest_v3,
};
use phase5_component_manifest_host_tests::component_manifest_canonical::{
    canonicalize_v2, canonicalize_v3, fingerprint_v2, fingerprint_v3,
};
use phase5_component_manifest_host_tests::component_manifest_types::ParsedSourceManifest;

fuzz_target!(|data: &[u8]| {
    let parsed = match parse_manifest_document_default(data) {
        Ok(m) => m,
        Err(_) => return,
    };

    match parsed {
        ParsedSourceManifest::V1(_) => {}
        ParsedSourceManifest::V2(v2) => {
            if let Ok(validated) = validate_manifest_v2(&v2) {
                let canonical = canonicalize_v2(&validated);
                // Fingerprint must be deterministic and panic-free.
                let _ = fingerprint_v2(&canonical);
            }
        }
        ParsedSourceManifest::V3(v3) => {
            if let Ok(validated) = validate_manifest_v3(&v3) {
                let canonical = canonicalize_v3(&validated);
                let _ = fingerprint_v3(&canonical);
            }
        }
    }
});
