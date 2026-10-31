//! CM-7 cross-crate end-to-end pipeline campaign (25,000 iterations).
//!
//! Each iteration drives the complete workspace pipeline from raw TOML text:
//!
//! ```text
//! source -> parse -> validate -> canonical V3 -> canonical frame V3
//!        -> canonical fingerprint V3 -> revision delta -> update facts
//!        -> update assessment -> assessment frame V1 -> assessment fingerprint V1
//! ```
//!
//! The whole pipeline runs twice per iteration and MUST be byte-for-byte and
//! digest-for-digest deterministic. Per-iteration consistency checks bind the
//! facts to the delta and the inspector to the encoded frame.

mod common;

use common::inspector::inspect;
use crate::component_manifest_canonical::{
    canonicalize_v3, encode_v3_into, fingerprint_v3, MAX_CANONICAL_BINARY_V3_LEN,
};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::panic::AssertUnwindSafe;

const ITERATIONS: u64 = 25_000;

#[derive(Clone)]
struct Parts {
    id: String,
    version: (u32, u32, u32),
    display: Option<String>,
    arch: &'static str,
    backend: &'static str,
    kind: &'static str,
    target: String,
    mem: Option<u64>,
    caps: Vec<String>,
    provided: Vec<String>,
    required: Vec<String>,
}

fn parts_from_seed(seed: u64) -> Parts {
    let linux = seed % 2 == 1;
    let mut caps = Vec::new();
    if seed % 2 == 0 {
        caps.push("filesystem:temporary:read-only".to_string());
    }
    if seed % 3 == 0 {
        caps.push("compute:gpu:shared".to_string());
    }
    if seed % 5 == 0 {
        caps.push("network:loopback:udp:connect".to_string());
    }
    Parts {
        id: "org.example.cm7.pipeline".to_string(),
        version: (
            1 + (seed % 60) as u32,
            ((seed / 60) % 60) as u32,
            (seed / 3_600) as u32 % 60,
        ),
        display: if seed % 4 == 0 {
            None
        } else {
            Some(format!("CM7 Pipeline {seed:05}"))
        },
        arch: match seed % 3 {
            0 => "x86_64",
            1 => "aarch64",
            _ => "architecture_independent",
        },
        backend: if linux { "linux_guest" } else { "native" },
        kind: if linux {
            "linux_executable"
        } else {
            "native_symbol"
        },
        target: if linux {
            format!("/opt/cm7/pipe/bin{seed:05}")
        } else {
            format!("cm7_pipe_{seed:05}")
        },
        mem: if seed % 3 == 0 {
            Some(8_192 + seed % 500_000)
        } else {
            None
        },
        caps,
        provided: (0..(seed % 3) as u32)
            .map(|i| format!("org.example.cm7.pipe.svc{i}"))
            .collect(),
        required: (0..(seed % 3) as u32)
            .map(|i| format!("service:org.example.cm7.pipe.dep{i}"))
            .collect(),
    }
}

fn emit(parts: &Parts) -> String {
    let mut out = String::new();
    out.push_str("manifest_version = \"3.0\"\n");
    out.push_str(&format!("component_id = \"{}\"\n", parts.id));
    if let Some(display) = &parts.display {
        out.push_str(&format!("display_name = \"{display}\"\n"));
    }
    out.push_str(&format!(
        "component_version = \"{}.{}.{}\"\n",
        parts.version.0, parts.version.1, parts.version.2
    ));
    out.push_str(&format!("architecture = \"{}\"\n", parts.arch));
    out.push_str(&format!("execution_backend = \"{}\"\n", parts.backend));
    if let Some(mem) = parts.mem {
        out.push_str(&format!("memory_limit_bytes = {mem}\n"));
    }
    let array = |out: &mut String, key: &str, items: &[String]| {
        if items.is_empty() {
            out.push_str(&format!("{key} = []\n"));
            return;
        }
        out.push_str(&format!("{key} = [\n"));
        for item in items {
            out.push_str(&format!("    \"{item}\",\n"));
        }
        out.push_str("]\n");
    };
    array(&mut out, "provided_services", &parts.provided);
    array(&mut out, "required_dependencies", &parts.required);
    array(&mut out, "capability_requests", &parts.caps);
    out.push_str("[entrypoint]\n");
    out.push_str(&format!("kind = \"{}\"\n", parts.kind));
    out.push_str(&format!("target = \"{}\"\n", parts.target));
    out
}

/// The observable outputs of one complete pipeline run.
#[derive(Clone, PartialEq)]
struct PipelineRun {
    canonical_before_frame: Vec<u8>,
    canonical_after_frame: Vec<u8>,
    fingerprint_before: [u8; 32],
    fingerprint_after: [u8; 32],
    assessment_fingerprint: [u8; 32],
    changed_len: u8,
    inspected_changed_len: u8,
}

/// One complete pipeline run: returns canonical frames, digests, the
/// assessment fingerprint, and changed-kind counts (delta vs inspector).
fn run_pipeline(before_source: &str, after_source: &str) -> PipelineRun {
    let canonical = |source: &str| {
        let parsed = parse_manifest_document_default(source.as_bytes()).expect("parse");
        let v3 = parsed.as_v3().expect("v3 dispatch");
        canonicalize_v3(&validate_manifest_v3(v3).expect("validate"))
    };
    let before = canonical(before_source);
    let after = canonical(after_source);

    let mut frame_b = vec![0u8; MAX_CANONICAL_BINARY_V3_LEN as usize];
    let mut frame_a = vec![0u8; MAX_CANONICAL_BINARY_V3_LEN as usize];
    let written_b = encode_v3_into(&before, &mut frame_b).expect("canonical frame before");
    let written_a = encode_v3_into(&after, &mut frame_a).expect("canonical frame after");
    let fp_b = fingerprint_v3(&before);
    let fp_a = fingerprint_v3(&after);

    let assessment = update_assessment_v1(&before, &after).expect("assessment");
    let facts = assessment.facts();
    let delta = assessment.delta();
    assert_eq!(
        facts.provided_services_added(),
        delta.provided_services().added_len()
    );
    assert_eq!(
        facts.required_dependencies_added(),
        delta.required_dependencies().added_len()
    );
    assert_eq!(
        facts.capability_requests_added(),
        delta.capability_requests().added_len()
    );

    let required = encoded_len_update_assessment_v1(&assessment) as usize;
    let mut buffer = vec![0u8; MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN as usize];
    let frame =
        encode_update_assessment_v1_into(&assessment, &mut buffer).expect("assessment frame");
    assert_eq!(frame.len(), required);
    let afp = fingerprint_update_assessment_v1(&assessment);

    let inspected = inspect(frame).expect("inspector accepts the production frame");
    assert_eq!(inspected.total_len as usize, frame.len());

    PipelineRun {
        canonical_before_frame: written_b.to_vec(),
        canonical_after_frame: written_a.to_vec(),
        fingerprint_before: fp_b.into_bytes(),
        fingerprint_after: fp_a.into_bytes(),
        assessment_fingerprint: afp.into_bytes(),
        changed_len: delta.changed_len(),
        inspected_changed_len: inspected.changed_kinds.len() as u8,
    }
}

#[test]
fn cm7_end_to_end_pipeline_determinism_25k() {
    let mut iterations = 0u64;
    let mut determinism = 0u64;
    let mut fingerprint_changed = 0u64;
    let mut changed_dim_sum = 0u64;
    let mut panicked = 0u64;

    for seed in 0..ITERATIONS {
        let before = parts_from_seed(seed);
        let mut after = before.clone();
        after.version.0 += 1;
        if seed % 2 == 0 {
            after.display = Some(format!("CM7 Pipeline After {seed:05}"));
        }
        let before_source = emit(&before);
        let after_source = emit(&after);

        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let run1 = run_pipeline(&before_source, &after_source);
            let run2 = run_pipeline(&before_source, &after_source);
            assert_eq!(
                run1.canonical_before_frame, run2.canonical_before_frame,
                "canonical before-frame not deterministic"
            );
            assert_eq!(
                run1.canonical_after_frame, run2.canonical_after_frame,
                "canonical after-frame not deterministic"
            );
            assert_eq!(
                run1.fingerprint_before, run2.fingerprint_before,
                "before fingerprint not deterministic"
            );
            assert_eq!(
                run1.fingerprint_after, run2.fingerprint_after,
                "after fingerprint not deterministic"
            );
            assert_eq!(
                run1.assessment_fingerprint, run2.assessment_fingerprint,
                "assessment fingerprint not deterministic"
            );
            assert_eq!(
                run1.changed_len, run2.changed_len,
                "changed-kind count not deterministic"
            );
            assert_eq!(
                run1.inspected_changed_len, run1.changed_len,
                "inspector changed-kind count disagrees with delta"
            );
            assert_ne!(
                run1.fingerprint_before, run1.fingerprint_after,
                "version bump must change the canonical fingerprint"
            );
            run1.changed_len as u64
        }));
        match outcome {
            Ok(changed) => {
                determinism += 1;
                fingerprint_changed += 1;
                changed_dim_sum += changed;
            }
            Err(_) => panicked += 1,
        }
        iterations += 1;
    }

    assert_eq!(panicked, 0, "pipeline campaign panicked");
    assert_eq!(iterations, ITERATIONS);
    assert_eq!(determinism, ITERATIONS);
    assert_eq!(fingerprint_changed, ITERATIONS);
    assert!(changed_dim_sum > 0);
    println!(
        "CM-7 end-to-end pipeline: iterations={iterations} determinism={determinism} \
         fingerprint_changed={fingerprint_changed} changed_dim_sum={changed_dim_sum} panics=0"
    );
}
