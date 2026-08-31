//! CM-5B-R1 reduced-domain exhaustive grammar enumeration.
//!
//! The recognizer below is deliberately test-only and independently written;
//! it does not call the production capability parser or its segment helpers.

use crate::component_manifest_parse::{parse_manifest_document_default, ParseErrorDetail};
use std::collections::BTreeSet;

const CLASSES: [&str; 5] = ["filesystem", "network", "device", "service", "compute"];

fn independent_recognizer(text: &str) -> Result<(), ParseErrorDetail> {
    let segments = text.split(':').collect::<Vec<_>>();
    match segments.first().copied().unwrap_or("") {
        "filesystem" => {
            if segments.len() != 3 {
                return Err(ParseErrorDetail::CapabilitySegmentCountMismatch);
            }
            if ![
                "component-data",
                "component-cache",
                "temporary",
                "shared-data",
            ]
            .contains(&segments[1])
            {
                return Err(ParseErrorDetail::UnknownFilesystemScope);
            }
            if !["read-only", "read-write"].contains(&segments[2]) {
                return Err(ParseErrorDetail::UnknownFilesystemAccess);
            }
        }
        "network" => {
            if segments.len() != 4 {
                return Err(ParseErrorDetail::CapabilitySegmentCountMismatch);
            }
            if !["loopback", "local-network", "internet"].contains(&segments[1]) {
                return Err(ParseErrorDetail::UnknownNetworkScope);
            }
            if !["tcp", "udp"].contains(&segments[2]) {
                return Err(ParseErrorDetail::UnknownNetworkProtocol);
            }
            if !["connect", "listen"].contains(&segments[3]) {
                return Err(ParseErrorDetail::UnknownNetworkOperation);
            }
        }
        "device" => {
            if segments.len() != 3 {
                return Err(ParseErrorDetail::CapabilitySegmentCountMismatch);
            }
            if ![
                "display",
                "human-input",
                "audio-input",
                "audio-output",
                "camera",
                "removable-storage",
            ]
            .contains(&segments[1])
            {
                return Err(ParseErrorDetail::UnknownDeviceClass);
            }
            if !["shared", "exclusive"].contains(&segments[2]) {
                return Err(ParseErrorDetail::UnknownDeviceAccess);
            }
        }
        "service" => {
            if segments.len() != 3 {
                return Err(ParseErrorDetail::CapabilitySegmentCountMismatch);
            }
            let id = segments[1];
            if id.len() < 3
                || id.split('.').count() < 2
                || id.split('.').any(|part| {
                    part.is_empty()
                        || !part.bytes().all(|byte| {
                            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                        })
                })
                || !id
                    .bytes()
                    .next()
                    .is_some_and(|byte| byte.is_ascii_lowercase())
            {
                return Err(ParseErrorDetail::InvalidCapabilityServiceId);
            }
            if !["invoke", "subscribe"].contains(&segments[2]) {
                return Err(ParseErrorDetail::UnknownServiceOperation);
            }
        }
        "compute" => {
            if segments.len() != 3 {
                return Err(ParseErrorDetail::CapabilitySegmentCountMismatch);
            }
            if !["gpu", "npu", "dsp"].contains(&segments[1]) {
                return Err(ParseErrorDetail::UnknownAcceleratorClass);
            }
            if !["shared", "exclusive"].contains(&segments[2]) {
                return Err(ParseErrorDetail::UnknownComputeAccess);
            }
        }
        _ => return Err(ParseErrorDetail::UnknownCapabilityClass),
    }
    Ok(())
}

fn valid_requests() -> Vec<String> {
    let mut out = Vec::new();
    for scope in [
        "component-data",
        "component-cache",
        "temporary",
        "shared-data",
    ] {
        for access in ["read-only", "read-write"] {
            out.push(format!("filesystem:{scope}:{access}"));
        }
    }
    for scope in ["loopback", "local-network", "internet"] {
        for protocol in ["tcp", "udp"] {
            for operation in ["connect", "listen"] {
                out.push(format!("network:{scope}:{protocol}:{operation}"));
            }
        }
    }
    for class in [
        "display",
        "human-input",
        "audio-input",
        "audio-output",
        "camera",
        "removable-storage",
    ] {
        for access in ["shared", "exclusive"] {
            out.push(format!("device:{class}:{access}"));
        }
    }
    for id in ["org.example.a", "org.example.b"] {
        for operation in ["invoke", "subscribe"] {
            out.push(format!("service:{id}:{operation}"));
        }
    }
    for class in ["gpu", "npu", "dsp"] {
        for access in ["shared", "exclusive"] {
            out.push(format!("compute:{class}:{access}"));
        }
    }
    out
}

fn reduced_domain_cases() -> BTreeSet<String> {
    let mut cases = BTreeSet::new();
    let alphabet = ["x", "unknown", "UNKNOWN", "", "component-data"];
    for valid in valid_requests() {
        cases.insert(valid.clone());
        let segments = valid.split(':').collect::<Vec<_>>();
        for index in 1..segments.len() {
            let mut mutation = segments.clone();
            mutation[index] = match index % 3 {
                0 => "unknown",
                1 => "UNKNOWN",
                _ => "unknown-token",
            };
            cases.insert(mutation.join(":"));
        }
        for missing in 0..segments.len() {
            cases.insert(segments[..missing].join(":"));
            cases.insert(segments[..segments.len() - missing - 1].join(":"));
        }
        cases.insert(format!("{valid}:extra"));
    }
    for class in CLASSES {
        cases.insert(format!("{class}:x"));
        cases.insert(format!("{class}:x:y:z:extra"));
        for first in alphabet {
            for second in alphabet {
                cases.insert(format!("{class}:{first}:{second}"));
                if class == "network" {
                    for third in alphabet {
                        cases.insert(format!("{class}:{first}:{second}:{third}"));
                    }
                }
            }
        }
    }
    cases
}

fn source(request: &str) -> String {
    format!("manifest_version = \"3.0\"\ncomponent_id = \"org.example.exhaustive.case\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncapability_requests = [\"{request}\"]\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n")
}

#[test]
fn independent_reduced_domain_enumeration_has_exact_coverage() {
    let cases = reduced_domain_cases();
    let mut mismatches = 0usize;
    for text in &cases {
        let expected = independent_recognizer(text);
        let observed = parse_manifest_document_default(source(text).as_bytes());
        match (expected, observed) {
            (Ok(()), Ok(_)) => {}
            (Err(detail), Err(error)) if error.detail() == detail => {}
            (expected, observed) => {
                mismatches += 1;
                eprintln!("independent/production mismatch text={text:?} expected={expected:?} observed={observed:?}");
            }
        }
    }
    assert_eq!(mismatches, 0);
    println!(
        "v3_exhaustive: enumerated_cases={} independent_reference=true mismatches=0",
        cases.len()
    );
    assert!(
        cases.len() >= 300,
        "reduced domain enumeration is too small: {}",
        cases.len()
    );
}

#[test]
fn reduced_domain_array_punctuation_is_exercised() {
    for (index, suffix) in [
        "missing-comma",
        "trailing-comma",
        "missing-bracket",
        "extra-bracket",
        "comment-marker",
        "tab-spacing",
    ]
    .iter()
    .enumerate()
    {
        let request = "filesystem:temporary:read-only";
        let body = match index {
            0 => format!("[\"{request}\" \"{suffix}\"]"),
            1 => format!("[\"{request}\",]"),
            2 => format!("[\"{request}\""),
            3 => format!("[\"{request}\"]]"),
            4 => format!("[\"{request}\" # {suffix}\n]"),
            _ => format!("[\t\"{request}\"\t]"),
        };
        let observed = parse_manifest_document_default(source(&body).as_bytes());
        assert!(
            observed.is_err(),
            "array mutation {suffix} unexpectedly parsed"
        );
    }
}
