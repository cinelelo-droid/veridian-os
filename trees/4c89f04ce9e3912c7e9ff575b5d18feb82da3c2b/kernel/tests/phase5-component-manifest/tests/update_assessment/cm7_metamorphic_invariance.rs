//! CM-7 metamorphic invariance campaign (CM-INV-050).
//!
//! 2,500 generated base manifests × 8 emission variants = 20,000 transformed
//! sources. The eight variants apply semantic-preserving presentation
//! transforms:
//!
//! 0. baseline LF emission;
//! 1. CRLF line endings;
//! 2. reversed root-field order (after `manifest_version`);
//! 3. rotated root-field order;
//! 4. shuffled declaration arrays (reverse source order of provided,
//!    required, and capability declarations);
//! 5. inserted comments (header and per-section);
//! 6. padded whitespace (tabs around `=`, blank lines);
//! 7. no final newline.
//!
//! Every transformed source MUST produce an identical `CanonicalManifestV3`
//! and an identical `CanonicalManifestFingerprintV3`, and every transformed
//! before/after pair MUST produce an identical `UpdateAssessmentFingerprintV1`.

mod common;

use crate::component_manifest_canonical::{canonicalize_v3, fingerprint_v3, CanonicalManifestV3};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_update_assessment::{
    fingerprint_update_assessment_v1, update_assessment_v1,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::panic::AssertUnwindSafe;

const BASE_MANIFESTS: u64 = 2_500;
const TRANSFORMS: usize = 8;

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
    cpu: Option<u32>,
    storage: Option<u64>,
    provided: Vec<String>,
    required: Vec<String>,
    caps: Vec<String>,
}

fn base_parts(seed: u64) -> Parts {
    let linux = seed % 2 == 1;
    Parts {
        id: "org.example.cm7.metamorphic".to_string(),
        version: (
            1 + (seed % 40) as u32,
            ((seed / 40) % 40) as u32,
            ((seed / 1600) % 40) as u32,
        ),
        display: if seed % 3 == 0 {
            None
        } else {
            Some(format!("CM7 Metamorphic {seed:05}"))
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
            format!("/opt/cm7/meta/bin{seed:05}")
        } else {
            format!("cm7_meta_{seed:05}")
        },
        mem: match seed % 3 {
            0 => None,
            1 => Some(4096 + seed % 900_000),
            _ => Some(u64::MAX),
        },
        cpu: if seed % 4 == 0 {
            Some(1 + (seed % 3000) as u32)
        } else {
            None
        },
        storage: if seed % 5 == 0 { Some(u64::MAX) } else { None },
        provided: (0..(seed % 3) as u32)
            .map(|i| format!("org.example.cm7.meta.svc{i}"))
            .collect(),
        required: (0..(seed % 4) as u32)
            .map(|i| {
                if i % 2 == 0 {
                    format!("service:org.example.cm7.meta.dep{i}")
                } else {
                    format!("component:org.example.cm7.meta.cmp{i}")
                }
            })
            .collect(),
        caps: {
            let mut caps = Vec::new();
            if seed % 2 == 0 {
                caps.push("filesystem:component-data:read-only".to_string());
            }
            if seed % 3 == 0 {
                caps.push("network:loopback:tcp:listen".to_string());
            }
            if seed % 4 == 0 {
                caps.push("compute:gpu:shared".to_string());
            }
            caps
        },
    }
}

struct EmitOptions {
    crlf: bool,
    root_order: u8, // 0 schema, 1 reverse, 2 rotate
    shuffle_arrays: bool,
    comments: bool,
    tabs: bool,
    final_newline: bool,
}

fn transform_options(transform: usize) -> EmitOptions {
    match transform {
        0 => EmitOptions {
            crlf: false,
            root_order: 0,
            shuffle_arrays: false,
            comments: false,
            tabs: false,
            final_newline: true,
        },
        1 => EmitOptions {
            crlf: true,
            root_order: 0,
            shuffle_arrays: false,
            comments: false,
            tabs: false,
            final_newline: true,
        },
        2 => EmitOptions {
            crlf: false,
            root_order: 1,
            shuffle_arrays: false,
            comments: false,
            tabs: false,
            final_newline: true,
        },
        3 => EmitOptions {
            crlf: false,
            root_order: 2,
            shuffle_arrays: false,
            comments: false,
            tabs: false,
            final_newline: true,
        },
        4 => EmitOptions {
            crlf: false,
            root_order: 0,
            shuffle_arrays: true,
            comments: false,
            tabs: false,
            final_newline: true,
        },
        5 => EmitOptions {
            crlf: false,
            root_order: 0,
            shuffle_arrays: false,
            comments: true,
            tabs: false,
            final_newline: true,
        },
        6 => EmitOptions {
            crlf: false,
            root_order: 0,
            shuffle_arrays: false,
            comments: false,
            tabs: true,
            final_newline: true,
        },
        _ => EmitOptions {
            crlf: false,
            root_order: 0,
            shuffle_arrays: false,
            comments: false,
            tabs: false,
            final_newline: false,
        },
    }
}

fn emit(parts: &Parts, opts: &EmitOptions) -> String {
    let nl = if opts.crlf { "\r\n" } else { "\n" };
    let eq = if opts.tabs { "\t=\t" } else { " = " };
    let mut fields: Vec<String> = Vec::new();
    fields.push(format!("component_id{eq}\"{}\"", parts.id));
    if let Some(display) = &parts.display {
        fields.push(format!("display_name{eq}\"{display}\""));
    }
    fields.push(format!(
        "component_version{eq}\"{}.{}.{}\"",
        parts.version.0, parts.version.1, parts.version.2
    ));
    fields.push(format!("architecture{eq}\"{}\"", parts.arch));
    fields.push(format!("execution_backend{eq}\"{}\"", parts.backend));
    if let Some(mem) = parts.mem {
        fields.push(format!("memory_limit_bytes{eq}{mem}"));
    }
    if let Some(cpu) = parts.cpu {
        fields.push(format!("cpu_limit_millicores{eq}{cpu}"));
    }
    if let Some(storage) = parts.storage {
        fields.push(format!("storage_limit_bytes{eq}{storage}"));
    }
    let array_lines = |key: &str, items: &[String]| -> Vec<String> {
        if items.is_empty() {
            return vec![format!("{key}{eq}[]")];
        }
        let ordered: Vec<&String> = if opts.shuffle_arrays {
            items.iter().rev().collect()
        } else {
            items.iter().collect()
        };
        let mut lines = vec![format!("{key}{eq}[")];
        for item in ordered {
            lines.push(format!("    \"{item}\","));
        }
        lines.push("]".to_string());
        lines
    };
    let mut declarations: Vec<Vec<String>> = vec![
        array_lines("provided_services", &parts.provided),
        array_lines("required_dependencies", &parts.required),
        array_lines("capability_requests", &parts.caps),
    ];
    match opts.root_order {
        1 => {
            fields.reverse();
            declarations.reverse();
        }
        2 => {
            let pivot = 2.min(fields.len());
            fields.rotate_left(pivot);
            declarations.rotate_left(1);
        }
        _ => {}
    }

    let mut out = String::new();
    if opts.comments {
        out.push_str("# CM-7 metamorphic emission: comments carry no semantics.");
        out.push_str(nl);
    }
    out.push_str(&format!("manifest_version{eq}\"3.0\""));
    out.push_str(nl);
    for line in &fields {
        out.push_str(line);
        out.push_str(nl);
        if opts.comments && line.starts_with("component_id") {
            out.push_str("# identity anchor comment");
            out.push_str(nl);
        }
    }
    if opts.tabs {
        out.push_str(nl);
    }
    if opts.comments {
        out.push_str("# declaration arrays follow");
        out.push_str(nl);
    }
    for declaration in &declarations {
        for line in declaration {
            out.push_str(line);
            out.push_str(nl);
        }
    }
    out.push_str("[entrypoint]");
    out.push_str(nl);
    out.push_str(&format!("kind{eq}\"{}\"", parts.kind));
    out.push_str(nl);
    out.push_str(&format!("target{eq}\"{}\"", parts.target));
    if opts.final_newline {
        out.push_str(nl);
    }
    out
}

fn canonical_of(source: &str) -> CanonicalManifestV3 {
    let bytes = source.as_bytes();
    let parsed = parse_manifest_document_default(bytes).unwrap_or_else(|error| {
        panic!("transformed source must parse: {error:?}\n---\n{source}\n---")
    });
    let v3 = parsed
        .as_v3()
        .expect("transformed source must dispatch to V3");
    canonicalize_v3(&validate_manifest_v3(v3).expect("transformed source must validate"))
}

#[test]
fn cm7_metamorphic_canonical_and_fingerprint_invariance_20k() {
    let mut transformed = 0u64;
    let mut canonical_matches = 0u64;
    let mut fingerprint_matches = 0u64;
    let mut panicked = 0u64;

    for seed in 0..BASE_MANIFESTS {
        let parts = base_parts(seed);
        let baseline = emit(&parts, &transform_options(0));
        let canon0 = canonical_of(&baseline);
        let fp0 = fingerprint_v3(&canon0);
        for transform in 0..TRANSFORMS {
            let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let source = emit(&parts, &transform_options(transform));
                let canon = canonical_of(&source);
                assert_eq!(
                    canon, canon0,
                    "transform {transform} changed the canonical model (seed {seed})"
                );
                let fp = fingerprint_v3(&canon);
                assert_eq!(
                    fp, fp0,
                    "transform {transform} changed the fingerprint (seed {seed})"
                );
            }));
            if outcome.is_err() {
                panicked += 1;
            } else {
                canonical_matches += 1;
                fingerprint_matches += 1;
            }
            transformed += 1;
        }
    }

    assert_eq!(panicked, 0, "metamorphic campaign panicked");
    assert_eq!(transformed, BASE_MANIFESTS * TRANSFORMS as u64);
    assert_eq!(transformed, 20_000);
    assert_eq!(canonical_matches, transformed);
    assert_eq!(fingerprint_matches, transformed);
    println!(
        "CM-7 metamorphic invariance: bases={BASE_MANIFESTS} transforms={TRANSFORMS} \
         transformed={transformed} canonical_matches={canonical_matches} \
         fingerprint_matches={fingerprint_matches} panics=0"
    );
}

#[test]
fn cm7_metamorphic_assessment_fingerprint_invariance() {
    let mut pairs = 0u64;
    let mut matches = 0u64;
    let mut panicked = 0u64;

    for seed in 0..BASE_MANIFESTS {
        let before = base_parts(seed);
        let mut after = before.clone();
        after.version.0 += 1;
        after.display = Some(format!("CM7 Metamorphic After {seed:05}"));

        let baseline_fp = {
            let b = canonical_of(&emit(&before, &transform_options(0)));
            let a = canonical_of(&emit(&after, &transform_options(0)));
            let assessment = update_assessment_v1(&b, &a).expect("same-component pair");
            fingerprint_update_assessment_v1(&assessment)
        };
        for transform in 0..TRANSFORMS {
            let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let b = canonical_of(&emit(&before, &transform_options(transform)));
                let a = canonical_of(&emit(&after, &transform_options(transform)));
                let assessment = update_assessment_v1(&b, &a).expect("same-component pair");
                let fp = fingerprint_update_assessment_v1(&assessment);
                assert_eq!(
                    fp, baseline_fp,
                    "transform {transform} changed the assessment fingerprint (seed {seed})"
                );
            }));
            if outcome.is_err() {
                panicked += 1;
            } else {
                matches += 1;
            }
        }
        pairs += 1;
    }

    assert_eq!(panicked, 0, "assessment metamorphic campaign panicked");
    assert_eq!(pairs, BASE_MANIFESTS);
    assert_eq!(matches, BASE_MANIFESTS * TRANSFORMS as u64);
    println!("CM-7 metamorphic assessment invariance: pairs={pairs} compared={matches} panics=0");
}
