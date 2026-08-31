//! CM-5B-R1 parse/validation determinism over the same 25 000 distinct inputs.

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_validate::validate_manifest_v3;
use std::collections::BTreeSet;

fn source(case: usize) -> String {
    let nl = if case % 2 == 0 { "\n" } else { "\r\n" };
    let (requests, required) = match case % 6 {
        0 => ("[\"filesystem:temporary:read-only\"]", "[]"),
        1 => ("[\"network:internet:tcp:listen\"]", "[]"),
        2 => ("[\"device:camera:shared\", \"device:camera:shared\"]", "[]"),
        3 => ("[\"compute:gpu:shared\", \"compute:gpu:exclusive\"]", "[]"),
        4 => (
            "[\"filesystem:temporary:read-only\", \"filesystem:temporary:read-write\"]",
            "[]",
        ),
        _ => (
            "[\"service:org.example.logging:invoke\"]",
            "[\"service:org.example.logging\"]",
        ),
    };
    format!(
        "manifest_version = \"3.0\"{nl}component_id = \"org.example.validation.case{case}\"{nl}component_version = \"1.0.{case}\"{nl}architecture = \"x86_64\"{nl}execution_backend = \"native\"{nl}required_dependencies = {required}{nl}capability_requests = {requests}{nl}[entrypoint]{nl}kind = \"native_symbol\"{nl}target = \"main\"{nl}"
    )
}

#[test]
fn parse_and_validation_determinism_has_25_000_unique_inputs() {
    let mut unique = BTreeSet::new();
    let mut panics = 0usize;
    let mut parse_nondeterminism = 0usize;
    let mut validation_nondeterminism = 0usize;
    for case in 0..25_000usize {
        let bytes = source(case).into_bytes();
        assert!(
            unique.insert(bytes.clone()),
            "duplicate validation input {case}"
        );
        let observed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let left = parse_manifest_document_default(&bytes);
            let right = parse_manifest_document_default(&bytes);
            if left != right {
                return (true, true);
            }
            match left {
                Ok(document) => {
                    let v3 = document.as_v3().expect("V3 input must dispatch to V3");
                    let first = validate_manifest_v3(v3);
                    let second = validate_manifest_v3(v3);
                    (false, first != second)
                }
                Err(_) => (false, false),
            }
        }));
        match observed {
            Err(_) => panics += 1,
            Ok((parse_diff, validation_diff)) => {
                if parse_diff {
                    parse_nondeterminism += 1;
                }
                if validation_diff {
                    validation_nondeterminism += 1;
                }
            }
        }
    }
    assert_eq!(unique.len(), 25_000);
    assert_eq!(panics, 0);
    assert_eq!(parse_nondeterminism, 0);
    assert_eq!(validation_nondeterminism, 0);
    println!("parse_validation_determinism: inputs=25000 unique_inputs={} panics={panics} parse_nondeterminism={parse_nondeterminism} validation_nondeterminism={validation_nondeterminism}", unique.len());
}
