//! CM-5B-R1 deterministic parsing over 25 000 unique V3 inputs.

mod common;

use common::assert_error_location_consistent;
use crate::component_manifest_parse::parse_manifest_document_default;
use std::collections::BTreeSet;

fn valid(case: usize, crlf: bool) -> String {
    let nl = if crlf { "\r\n" } else { "\n" };
    let request = match case % 5 {
        0 => "filesystem:temporary:read-only",
        1 => "network:internet:tcp:listen",
        2 => "device:camera:shared",
        3 => "compute:gpu:shared",
        _ => "service:org.example.logging:invoke",
    };
    let required = if case % 5 == 4 {
        "[\"service:org.example.logging\"]"
    } else {
        "[]"
    };
    format!(
        "manifest_version = \"3.0\"{nl}component_id = \"org.example.determinism.case{case}\"{nl}component_version = \"1.0.{case}\"{nl}architecture = \"x86_64\"{nl}execution_backend = \"native\"{nl}required_dependencies = {required}{nl}capability_requests = [\"{request}\"]{nl}[entrypoint]{nl}kind = \"native_symbol\"{nl}target = \"main_{case}\"{nl}"
    )
}

fn input(case: usize) -> Vec<u8> {
    match case % 16 {
        0..=5 => valid(case, case % 2 == 1).into_bytes(),
        6 => valid(case, false).replace("][", ",").into_bytes(),
        7 => valid(case, true)
            .replace("compute:gpu:shared", "bogus:case:x")
            .into_bytes(),
        8 => valid(case, false)
            .replace("capability_requests = [", "capability_requests = [\"")
            .into_bytes(),
        9 => valid(case, false)
            .replace(
                "capability_requests = [",
                "capability_requests = [\"filesystem:temporary",
            )
            .into_bytes(),
        10 => valid(case, true)
            .replace("][", ",")
            .replace(",\"", "\"")
            .into_bytes(),
        11 => {
            let length = 300 + case % 200;
            let mut bytes = vec![b'a'; length];
            bytes[..11].copy_from_slice(b"3.0-random-");
            bytes[length - 4..].copy_from_slice(&(case as u32).to_le_bytes());
            bytes
        }
        12 => {
            let length = 513 + case % 1024;
            let mut bytes = vec![b'R'; length];
            bytes[..8].copy_from_slice(b"random-v");
            bytes[length - 4..].copy_from_slice(&(case as u32).to_le_bytes());
            bytes
        }
        13 => {
            let mut bytes = vec![0u8; 9];
            bytes[0..4].copy_from_slice(&(case as u32).to_le_bytes());
            bytes[4..].copy_from_slice(b"\0\xff\x80\x01\x7f");
            bytes
        }
        14 => valid(case, false)
            .replace("[entrypoint]", "[entrypoint]\ncapability_requests = []")
            .into_bytes(),
        _ => valid(case, true)
            .replace("component_version", "component_version =  ")
            .into_bytes(),
    }
}

#[test]
fn v3_determinism_and_panic_freedom_has_25_000_unique_inputs() {
    let mut unique = BTreeSet::new();
    let mut panics = 0usize;
    let mut nondeterminism = 0usize;
    let mut invalid_locations = 0usize;
    for case in 0..25_000usize {
        let bytes = input(case);
        assert!(
            unique.insert(bytes.clone()),
            "duplicate determinism input {case}"
        );
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (
                parse_manifest_document_default(&bytes),
                parse_manifest_document_default(&bytes),
            )
        }));
        match result {
            Err(_) => panics += 1,
            Ok((left, right)) => {
                if left != right {
                    nondeterminism += 1;
                }
                if let Err(error) = left {
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        assert_error_location_consistent(&bytes, &error)
                    }))
                    .is_err()
                    {
                        invalid_locations += 1;
                    }
                }
            }
        }
    }
    assert_eq!(unique.len(), 25_000);
    assert_eq!(panics, 0);
    assert_eq!(nondeterminism, 0);
    assert_eq!(invalid_locations, 0);
    println!("v3_determinism: inputs=25000 unique_inputs={} panics={panics} parse_nondeterminism={nondeterminism} invalid_locations={invalid_locations}", unique.len());
}
