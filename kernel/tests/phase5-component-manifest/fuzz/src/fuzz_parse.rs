//! libfuzzer harness: parser panic-freedom and fail-closed semantics.
//!
//! Feeds arbitrary byte slices to `parse_manifest_document_default` and
//! asserts the parser never panics. Successful parses are forwarded to
//! the V2/V3 validators to exercise the full parse→validate pipeline.

#![no_main]

use libfuzzer_sys::fuzz_target;
use phase5_component_manifest_host_tests::component_manifest_parse::parse_manifest_document_default;
use phase5_component_manifest_host_tests::component_manifest_validate::{
    validate_manifest_v2, validate_manifest_v3,
};
use phase5_component_manifest_host_tests::component_manifest_types::ParsedSourceManifest;

fuzz_target!(|data: &[u8]| {
    // Parser must never panic on arbitrary input.
    let parsed = match parse_manifest_document_default(data) {
        Ok(m) => m,
        Err(_) => return,
    };

    // Forward successful parses to the appropriate validator.
    // Validators must also never panic.
    match parsed {
        ParsedSourceManifest::V1(_) => {
            // V1 has no separate validator; parse success is the gate.
        }
        ParsedSourceManifest::V2(v2) => {
            let _ = validate_manifest_v2(&v2);
        }
        ParsedSourceManifest::V3(v3) => {
            let _ = validate_manifest_v3(&v3);
        }
    }
});
