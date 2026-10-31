//! CM-2B-R2: complete non-vacuous property / metamorphic / limit campaigns.

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_default, ParseErrorDetail, ParseErrorKind, ParseLimits,
    SourceField,
};
use crate::component_manifest_test_support::{
    assert_rejection, assert_rejection_at, assert_result_invariants, assert_same_result,
    emit_source_toml, fixed_reject_emit_options, generate_backend_parts,
    generate_valid_parts_with_category, generate_valid_source, parse_source_layout, CampaignCase,
    EmitOptions, GenCoverage, LineEnding, RootFieldOrder, SplitMix64,
};
use crate::component_manifest_types::{
    OptionalLimit, SourceEntrypoint, SourceManifest, SourceManifestParts,
};
use std::panic::{catch_unwind, AssertUnwindSafe};

const SEED_STRUCTURED: u64 = 0xC2B0_0001;
const SEED_DETERMINISM: u64 = 0xC2B0_0002;
const SEED_DEFAULT_EQ: u64 = 0xC2B0_0003;
const SEED_METAMORPHIC: u64 = 0xC2B0_0004;
const SEED_LIMITS: u64 = 0xC2B0_0005;
const SEED_REJECT: u64 = 0xC2B0_A201;

#[derive(Default)]
struct RejectCoverage {
    duplicate_root: u32,
    duplicate_kind: u32,
    duplicate_target: u32,
    duplicate_table: u32,
    unknown_root: u32,
    unknown_ep: u32,
    root_after: u32,
    quoted_key: u32,
    dotted_key: u32,
    escape: u32,
    trailing_garbage: u32,
    backend_mismatch: u32,
    linux_dot: u32,
    linux_dotdot: u32,
    zero_memory: u32,
    zero_cpu: u32,
    zero_storage: u32,
    unsupported_schema: u32,
}

impl RejectCoverage {
    fn assert_min_100(&self) {
        let fields = [
            ("duplicate_root", self.duplicate_root),
            ("duplicate_kind", self.duplicate_kind),
            ("duplicate_target", self.duplicate_target),
            ("duplicate_table", self.duplicate_table),
            ("unknown_root", self.unknown_root),
            ("unknown_ep", self.unknown_ep),
            ("root_after", self.root_after),
            ("quoted_key", self.quoted_key),
            ("dotted_key", self.dotted_key),
            ("escape", self.escape),
            ("trailing_garbage", self.trailing_garbage),
            ("backend_mismatch", self.backend_mismatch),
            ("linux_dot", self.linux_dot),
            ("linux_dotdot", self.linux_dotdot),
            ("zero_memory", self.zero_memory),
            ("zero_cpu", self.zero_cpu),
            ("zero_storage", self.zero_storage),
            ("unsupported_schema", self.unsupported_schema),
        ];
        for (name, n) in fields {
            assert!(n >= 100, "reject class {name} only got {n}");
            eprintln!("reject {name} = {n}");
        }
    }
}

fn case(
    campaign: &'static str,
    seed: u64,
    iteration: usize,
    mutation: Option<&'static str>,
    len: usize,
) -> CampaignCase<'static> {
    CampaignCase {
        campaign,
        seed,
        iteration,
        mutation,
        source_name: None,
        input_len: len,
    }
}

fn fixed_src(parts: SourceManifestParts) -> (SourceManifest, String) {
    let m = SourceManifest::try_from_parts(parts).expect("parts");
    let src = emit_source_toml(&m, &fixed_reject_emit_options());
    (m, src)
}

fn expected_loc(
    src: &str,
    prefix: &str,
    max_len: usize,
) -> crate::component_manifest_parse::SourceLocation {
    let content_start = src.find(prefix).unwrap() + prefix.len();
    let offset = content_start + max_len;
    let mut line = 1;
    let mut last_nl = 0;
    for (i, b) in src.as_bytes().iter().enumerate().take(offset) {
        if *b == b'\n' {
            line += 1;
            last_nl = i + 1;
        }
    }
    let column = (offset - last_nl + 1) as u16;
    crate::component_manifest_parse::SourceLocation::new(offset as u32, line, column)
}

#[test]
fn structured_to_source_roundtrip_10k() {
    let seed = SEED_STRUCTURED;
    let mut rng = SplitMix64::new(seed);
    let mut cov = GenCoverage::default();
    const N: usize = 10_000;
    for i in 0..N {
        let parts = generate_valid_parts_with_category(&mut rng, i);
        cov.observe(&parts);
        let structured = SourceManifest::try_from_parts(parts).expect("parts");
        let src = emit_source_toml(&structured, &EmitOptions::default());
        let c = case("structured_roundtrip", seed, i, None, src.len());
        let parsed = parse_manifest_default(src.as_bytes()).unwrap_or_else(|e| {
            panic!(
                "{} parse {e:?}",
                c.fail_ctx(src.as_bytes(), "Ok", &format!("{e:?}"))
            )
        });
        assert_eq!(structured, parsed, "{}", c.label());
    }
    cov.assert_minima("structured_roundtrip");
}

#[test]
fn parse_determinism_25k() {
    let seed = SEED_DETERMINISM;
    let mut rng = SplitMix64::new(seed);
    for i in 0..25_000 {
        let input = gen_hostile_input(&mut rng, i);
        let c = case("parse_determinism", seed, i, None, input.len());
        let r1 = parse_manifest(&input, ParseLimits::default_profile());
        let r2 = parse_manifest(&input, ParseLimits::default_profile());
        assert_same_result(&r1, &r2, &c.fail_ctx(&input, "same", "diff"));
        assert_result_invariants(&input, &r1, &c.label());
    }
}

#[test]
fn default_equivalence_10k() {
    let seed = SEED_DEFAULT_EQ;
    let mut rng = SplitMix64::new(seed);
    for i in 0..10_000 {
        let input = gen_hostile_input(&mut rng, i);
        let c = case("default_equivalence", seed, i, None, input.len());
        let a = parse_manifest_default(&input);
        let b = parse_manifest(&input, ParseLimits::default_profile());
        assert_same_result(&a, &b, &c.fail_ctx(&input, "same", "diff"));
        assert_result_invariants(&input, &a, &c.label());
    }
}

#[test]
fn metamorphic_neutral_transforms() {
    let seed = SEED_METAMORPHIC;
    let mut rng = SplitMix64::new(seed);
    const N: usize = 2_000;
    let mut per_class = [0u32; 17];
    let mut total = 0u64;
    let mut loop_counter = 0;

    while total < N as u64 * 17 {
        for (idx, class_count) in per_class.iter_mut().enumerate() {
            if *class_count >= N as u32 {
                continue;
            }
            let mut parts = generate_valid_parts_with_category(&mut rng, loop_counter * 17 + idx);
            // Instead of forcing the limits, we let the generator do it,
            // and if try_emit_source_toml fails because of a missing field, we skip.
            // But wait, if we don't force them, it might take a very long time to generate them randomly?
            // Actually, we can just use the natural random generation since we loop until we find one.
            // But it's safer to just inject them like before so it's fast.
            if idx == 9 {
                parts.memory_limit =
                    OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(1024).unwrap());
            } else if idx == 10 {
                parts.cpu_limit = OptionalLimit::Limited(
                    crate::component_manifest_types::MilliCores::new(1000).unwrap(),
                );
            } else if idx == 11 {
                parts.storage_limit =
                    OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(2048).unwrap());
            } else if idx == 16 {
                parts.display_name = Some(crate::component_manifest_types::DisplayName::new("a").unwrap());
            }

            let m0 = SourceManifest::try_from_parts(parts).unwrap();

            let opts = match idx {
                0 => EmitOptions {
                    line_ending: LineEnding::Lf,
                    ..Default::default()
                },
                1 => EmitOptions {
                    line_ending: LineEnding::Crlf,
                    ..Default::default()
                },
                2 => EmitOptions {
                    blank_lines_after_mv: 2,
                    ..Default::default()
                },
                3 => EmitOptions {
                    blank_before_entrypoint: true,
                    ..Default::default()
                },
                4 => EmitOptions {
                    header_comment: true,
                    ..Default::default()
                },
                5 => EmitOptions {
                    comment_lines_after_mv: 2,
                    ..Default::default()
                },
                6 => EmitOptions {
                    comment_before_entrypoint: true,
                    ..Default::default()
                },
                7 => EmitOptions {
                    trailing_comment_on:
                        crate::component_manifest_test_support::TrailingCommentField::ManifestVersion,
                    ..Default::default()
                },
                8 => EmitOptions {
                    trailing_comment_on:
                        crate::component_manifest_test_support::TrailingCommentField::ComponentId,
                    ..Default::default()
                },
                9 => EmitOptions {
                    trailing_comment_on:
                        crate::component_manifest_test_support::TrailingCommentField::MemoryLimit,
                    ..Default::default()
                },
                10 => EmitOptions {
                    trailing_comment_on:
                        crate::component_manifest_test_support::TrailingCommentField::CpuLimit,
                    ..Default::default()
                },
                11 => EmitOptions {
                    trailing_comment_on:
                        crate::component_manifest_test_support::TrailingCommentField::StorageLimit,
                    ..Default::default()
                },
                12 => EmitOptions {
                    spaces_around_eq: true,
                    ..Default::default()
                },
                13 => EmitOptions {
                    spaces_around_eq: false,
                    ..Default::default()
                },
                14 => EmitOptions {
                    root_order: RootFieldOrder::Reverse,
                    ..Default::default()
                },
                15 => EmitOptions {
                    root_order: RootFieldOrder::Rotated((loop_counter % 3) as u8),
                    final_newline: loop_counter % 2 == 0,
                    blank_before_entrypoint: true,
                    blank_lines_after_mv: 1,
                    comment_lines_after_mv: 1,
                    spaces_around_eq: loop_counter % 2 == 0,
                    line_ending: if loop_counter % 2 == 0 {
                        LineEnding::Lf
                    } else {
                        LineEnding::Crlf
                    },
                    trailing_comment_on:
                        crate::component_manifest_test_support::TrailingCommentField::ManifestVersion,
                    header_comment: true,
                    comment_before_entrypoint: true,
                    ..Default::default()
                },
                16 => EmitOptions {
                    root_comment:
                        crate::component_manifest_test_support::RootCommentPlacement::AfterDisplayName,
                    ..Default::default()
                },
                _ => unreachable!(),
            };

            let src = match crate::component_manifest_test_support::try_emit_source_toml(&m0, &opts) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let c = case(
                "metamorphic_neutral",
                seed,
                loop_counter * 17 + idx,
                Some("neutral"),
                src.len(),
            );

            let p1 = parse_manifest_default(src.as_bytes()).unwrap_or_else(|e| {
                panic!("{}", c.fail_ctx(src.as_bytes(), "Ok", &format!("{e:?}")))
            });
            let p2 = parse_manifest_default(src.as_bytes()).unwrap();

            assert_same_result(
                &Ok(p1.clone()),
                &Ok(p2),
                &c.fail_ctx(src.as_bytes(), "same", "diff"),
            );
            assert_result_invariants(src.as_bytes(), &Ok(p1.clone()), &c.label());
            assert_eq!(m0, p1, "{}", c.fail_ctx(src.as_bytes(), "m0", "p1"));

            *class_count += 1;
            total += 1;
        }
        loop_counter += 1;
    }
    for (i, n) in per_class.iter().enumerate() {
        assert!(*n >= 2_000, "neutral class {i} only {n}");
    }
    assert!(total >= 34_000, "total metamorphic {total}");
    eprintln!("metamorphic_neutral total_parses={total} per_class={per_class:?}");
}

#[test]
fn metamorphic_reject_mutations() {
    let seed = SEED_REJECT;
    let mut rng = SplitMix64::new(seed);
    let mut cov = RejectCoverage::default();
    const N: usize = 100;

    // 1. duplicate root
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        s.insert_str(
            lay.entrypoint_header.start,
            "component_id = \"org.dup.x\"\n",
        );
        let c = case("reject", seed, i, Some("duplicate_root"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::DuplicateField,
            Some(SourceField::ComponentId),
            ParseErrorDetail::None,
            c,
        );
        cov.duplicate_root += 1;
    }

    // 2. duplicate kind
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let line = src[lay.entrypoint_kind.clone()].to_string();
        let mut s = src.clone();
        s.insert_str(lay.entrypoint_kind.end, &line);
        let c = case("reject", seed, i, Some("duplicate_kind"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::DuplicateField,
            Some(SourceField::EntrypointKind),
            ParseErrorDetail::None,
            c,
        );
        cov.duplicate_kind += 1;
    }

    // 3. duplicate target
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let line = src[lay.entrypoint_target.clone()].to_string();
        let mut s = src.clone();
        s.insert_str(lay.entrypoint_target.end, &line);
        let c = case("reject", seed, i, Some("duplicate_target"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::DuplicateField,
            Some(SourceField::EntrypointTarget),
            ParseErrorDetail::None,
            c,
        );
        cov.duplicate_target += 1;
    }

    // 4. duplicate table
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let mut s = src;
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s.push_str("[entrypoint]\n");
        let c = case("reject", seed, i, Some("duplicate_table"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::TableRedefined,
            Some(SourceField::EntrypointTable),
            ParseErrorDetail::None,
            c,
        );
        cov.duplicate_table += 1;
    }

    // 5. unknown root
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        s.insert_str(lay.manifest_version.end, "metadata = \"x\"\n");
        let c = case("reject", seed, i, Some("unknown_root"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnknownField,
            None,
            ParseErrorDetail::None,
            c,
        );
        cov.unknown_root += 1;
    }

    // 6. unknown entrypoint field
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        s.insert_str(lay.entrypoint_header.end, "unknown = \"x\"\n");
        let c = case("reject", seed, i, Some("unknown_ep"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnknownField,
            None,
            ParseErrorDetail::None,
            c,
        );
        cov.unknown_ep += 1;
    }

    // 7. root after entrypoint
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let mut s = src;
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s.push_str("component_version = \"9.9.9\"\n");
        let c = case("reject", seed, i, Some("root_after"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnexpectedSyntax,
            Some(SourceField::ComponentVersion),
            ParseErrorDetail::RootAfterEntrypoint,
            c,
        );
        cov.root_after += 1;
    }

    // 8. quoted key
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        // replace component_id key with quoted form on that line
        let line = &src[lay.component_id.clone()];
        let new_line = line.replacen("component_id", "\"component_id\"", 1);
        s.replace_range(lay.component_id.clone(), &new_line);
        let c = case("reject", seed, i, Some("quoted_key"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnexpectedSyntax,
            None,
            ParseErrorDetail::QuotedKey,
            c,
        );
        cov.quoted_key += 1;
    }

    // 9. dotted key
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        let line = &src[lay.component_id.clone()];
        let new_line = line.replacen("component_id", "component.id", 1);
        s.replace_range(lay.component_id.clone(), &new_line);
        let c = case("reject", seed, i, Some("dotted_key"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnexpectedSyntax,
            None,
            ParseErrorDetail::DottedKey,
            c,
        );
        cov.dotted_key += 1;
    }

    // 10. escape
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        // insert \n after opening quote of target
        let line = &src[lay.entrypoint_target.clone()];
        let q = line.find('"').expect("quote") + 1;
        let abs = lay.entrypoint_target.start + q;
        s.insert_str(abs, "\\n");
        let c = case("reject", seed, i, Some("escape"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnexpectedSyntax,
            Some(SourceField::EntrypointTarget),
            ParseErrorDetail::EscapeNotAllowed,
            c,
        );
        cov.escape += 1;
    }

    // 11. trailing garbage after MV value
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src.clone();
        // before newline of MV line, insert garbage after closing quote
        let line = &src[lay.manifest_version.clone()];
        if let Some(q) = line.rfind('"') {
            let abs = lay.manifest_version.start + q + 1;
            s.insert_str(abs, " garbage");
            let c = case("reject", seed, i, Some("trailing_garbage"), s.len());
            assert_rejection(
                s.as_bytes(),
                ParseErrorKind::UnexpectedSyntax,
                Some(SourceField::ManifestVersion),
                ParseErrorDetail::TrailingGarbage,
                c,
            );
            cov.trailing_garbage += 1;
        }
    }

    // 12. backend mismatch both directions (50+50)
    for i in 0..N {
        let linux = i % 2 == 0;
        let mut parts = generate_backend_parts(&mut rng, linux);
        // flip backend only
        parts.execution_backend = if linux {
            crate::component_manifest_types::ExecutionBackend::Native
        } else {
            crate::component_manifest_types::ExecutionBackend::LinuxGuest
        };
        // try_from_parts will fail; emit from raw fields by temporarily fixing then editing source
        let correct_backend = if linux {
            crate::component_manifest_types::ExecutionBackend::LinuxGuest
        } else {
            crate::component_manifest_types::ExecutionBackend::Native
        };
        let entry = parts.entrypoint;
        parts.execution_backend = correct_backend;
        parts.entrypoint = entry;
        let (_, src) = fixed_src(parts);
        let flipped = if linux {
            src.replace(
                "execution_backend = \"linux_guest\"",
                "execution_backend = \"native\"",
            )
        } else {
            src.replace(
                "execution_backend = \"native\"",
                "execution_backend = \"linux_guest\"",
            )
        };
        let c = case("reject", seed, i, Some("backend_mismatch"), flipped.len());
        assert_rejection(
            flipped.as_bytes(),
            ParseErrorKind::BackendEntrypointMismatch,
            Some(SourceField::EntrypointKind),
            ParseErrorDetail::None,
            c,
        );
        cov.backend_mismatch += 1;
    }

    // 13-14 linux dot / dotdot — 100 each deliberate linux
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, true));
        let lay = parse_source_layout(&src).expect("layout");
        let line = &src[lay.entrypoint_target.clone()];
        // replace target value with /usr/./bin/x or /usr/../bin/x
        let new_line = "target = \"/usr/./bin/x\"\n";
        let mut s = src.clone();
        s.replace_range(lay.entrypoint_target.clone(), new_line);
        let c = case("reject", seed, i, Some("linux_dot"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::EntrypointTarget),
            ParseErrorDetail::None,
            c,
        );
        cov.linux_dot += 1;
        let _ = line;
    }
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, true));
        let lay = parse_source_layout(&src).expect("layout");
        let mut s = src;
        s.replace_range(lay.entrypoint_target, "target = \"/usr/../bin/x\"\n");
        let c = case("reject", seed, i, Some("linux_dotdot"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::EntrypointTarget),
            ParseErrorDetail::None,
            c,
        );
        cov.linux_dotdot += 1;
    }

    // 15-17 zero resources
    for i in 0..N {
        let mut parts = generate_backend_parts(&mut rng, false);
        parts.memory_limit = OptionalLimit::Unspecified;
        parts.cpu_limit = OptionalLimit::Unspecified;
        parts.storage_limit = OptionalLimit::Unspecified;
        let (_, src) = fixed_src(parts);
        let lay = parse_source_layout(&src).expect("layout");
        for (key, field, counter) in [
            (
                "memory_limit_bytes = 0\n",
                SourceField::MemoryLimitBytes,
                &mut cov.zero_memory,
            ),
            (
                "cpu_limit_millicores = 0\n",
                SourceField::CpuLimitMillicores,
                &mut cov.zero_cpu,
            ),
            (
                "storage_limit_bytes = 0\n",
                SourceField::StorageLimitBytes,
                &mut cov.zero_storage,
            ),
        ] {
            let mut s = src.clone();
            s.insert_str(lay.entrypoint_header.start, key);
            let c = case("reject", seed, i, Some("zero_resource"), s.len());
            assert_rejection(
                s.as_bytes(),
                ParseErrorKind::InvalidFieldValue,
                Some(field),
                ParseErrorDetail::None,
                c,
            );
            *counter += 1;
        }
    }

    // 18. unsupported schema
    for i in 0..N {
        let (_, src) = fixed_src(generate_backend_parts(&mut rng, false));
        let s = src.replace("manifest_version = \"1.0\"", "manifest_version = \"2.0\"");
        let c = case("reject", seed, i, Some("unsupported_schema"), s.len());
        assert_rejection(
            s.as_bytes(),
            ParseErrorKind::UnsupportedManifestVersion,
            Some(SourceField::ManifestVersion),
            ParseErrorDetail::None,
            c,
        );
        cov.unsupported_schema += 1;
    }

    cov.assert_min_100();
}

#[test]
fn limits_monotonicity_all_categories() {
    let seed = SEED_LIMITS;
    let mut rng = SplitMix64::new(seed);
    let mut source_cases = 0u32;
    let mut line_cases = 0u32;
    let mut statement_cases = 0u32;
    let hard_cap = 50_000usize;

    // Source: generate until 1000 executed
    for i in 0..hard_cap {
        if source_cases >= 1_000 {
            break;
        }
        let (_m, src) = generate_valid_source(&mut rng);
        let n = src.len() as u32;
        if !(64..=8_000).contains(&n) {
            continue;
        }
        let ok = ParseLimits::new(n + 64, 512, 16).unwrap();
        let r_ok = parse_manifest(src.as_bytes(), ok);
        assert!(r_ok.is_ok(), "roomy source i={i}");
        assert_result_invariants(src.as_bytes(), &r_ok, "limits_source_ok");
        let tight = ParseLimits::new(n.saturating_sub(1).max(1), 512, 16).unwrap();
        let r1 = parse_manifest(src.as_bytes(), tight);
        let r2 = parse_manifest(src.as_bytes(), tight);
        let c = case("limits_source", seed, i, None, src.len());
        assert_same_result(&r1, &r2, &c.label());
        assert_result_invariants(src.as_bytes(), &r1, &c.label());
        let e = r1.unwrap_err();
        assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
        assert_eq!(e.field(), None);
        assert_eq!(e.detail(), ParseErrorDetail::None);
        source_cases += 1;
    }
    assert!(source_cases >= 1_000, "source_cases={source_cases}");

    // Line
    for i in 0..hard_cap {
        if line_cases >= 1_000 {
            break;
        }
        let (_m, src) = generate_valid_source(&mut rng);
        let max_line = src.lines().map(|l| l.len()).max().unwrap_or(1);
        if !(8..=400).contains(&max_line) {
            continue;
        }
        let ok = ParseLimits::new(16_384, (max_line + 8) as u16, 16).unwrap();
        parse_manifest(src.as_bytes(), ok).expect("roomy line");
        let tight =
            ParseLimits::new(16_384, (max_line as u16).saturating_sub(1).max(1), 16).unwrap();
        let r1 = parse_manifest(src.as_bytes(), tight);
        let r2 = parse_manifest(src.as_bytes(), tight);
        let c = case("limits_line", seed, i, None, src.len());
        assert_same_result(&r1, &r2, &c.label());
        assert_result_invariants(src.as_bytes(), &r1, &c.label());
        let e = r1.unwrap_err();
        assert_eq!(e.kind(), ParseErrorKind::LineTooLong);
        assert_eq!(
            e.location().column,
            tight.max_line_bytes().saturating_add(1)
        );
        line_cases += 1;
    }
    assert!(line_cases >= 1_000, "line_cases={line_cases}");

    // Statements
    for i in 0..hard_cap {
        if statement_cases >= 1_000 {
            break;
        }
        let (_m, src) = generate_valid_source(&mut rng);
        let stmts = src
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('#')
            })
            .count();
        if !(3..=14).contains(&stmts) {
            continue;
        }
        let ok = ParseLimits::new(16_384, 512, (stmts + 2) as u16).unwrap();
        parse_manifest(src.as_bytes(), ok).expect("roomy stmts");
        let tight = ParseLimits::new(16_384, 512, (stmts as u16).saturating_sub(1).max(1)).unwrap();
        let r1 = parse_manifest(src.as_bytes(), tight);
        let r2 = parse_manifest(src.as_bytes(), tight);
        let c = case("limits_stmts", seed, i, None, src.len());
        assert_same_result(&r1, &r2, &c.label());
        assert_result_invariants(src.as_bytes(), &r1, &c.label());
        assert_eq!(r1.unwrap_err().kind(), ParseErrorKind::TooManyStatements);
        statement_cases += 1;
    }
    assert!(
        statement_cases >= 1_000,
        "statement_cases={statement_cases}"
    );
    eprintln!("limits source={source_cases} line={line_cases} stmts={statement_cases}");
}

struct StringBoundaryCoverage {
    display_max: u32,
    display_over: u32,
    native_max: u32,
    native_over: u32,
    linux_max: u32,
    linux_over: u32,
    component_id_max: u32,
    component_id_over: u32,
    component_version_max: u32,
    component_version_over: u32,
}

#[test]
fn grammar_aware_string_mutations() {
    let seed = 0xC2B0_57A1;
    let mut rng = SplitMix64::new(seed);
    let mut cov = StringBoundaryCoverage {
        display_max: 0,
        display_over: 0,
        native_max: 0,
        native_over: 0,
        linux_max: 0,
        linux_over: 0,
        component_id_max: 0,
        component_id_over: 0,
        component_version_max: 0,
        component_version_over: 0,
    };

    // 1. DisplayName
    for i in 0..100 {
        let mut parts = generate_backend_parts(&mut rng, false);
        parts.display_name = Some(crate::component_manifest_types::DisplayName::new("a").unwrap());
        let (_, src) = fixed_src(parts);
        let lay = parse_source_layout(&src).unwrap();

        // max
        let mut s_max = src.clone();
        let max_val = "A".repeat(96);
        let replace_max = format!("display_name = \"{}\"\n", max_val);
        s_max.replace_range(lay.display_name.clone().unwrap(), &replace_max);

        let c_max = case(
            "grammar_aware",
            seed,
            i,
            Some("display_grow_max"),
            s_max.len(),
        );
        let r1_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(s_max.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(s_max.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        assert_eq!(r1_max.display_name().unwrap().as_str(), max_val);
        cov.display_max += 1;

        // over
        let mut s_over = src.clone();
        let over_val = "B".repeat(97);
        let replace_over = format!("display_name = \"{}\"\n", over_val);
        s_over.replace_range(lay.display_name.unwrap(), &replace_over);
        let c_over = case(
            "grammar_aware",
            seed,
            i,
            Some("display_grow_over"),
            s_over.len(),
        );
        assert_rejection_at(
            s_over.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::DisplayName),
            ParseErrorDetail::ValueTooLong,
            expected_loc(&s_over, "display_name = \"", 96),
            c_over,
        );
        cov.display_over += 1;
    }

    // 2. NativeSymbol
    for i in 0..100 {
        let mut parts = generate_backend_parts(&mut rng, false);
        parts.entrypoint =
            SourceEntrypoint::Native(crate::component_manifest_types::NativeSymbol::new("a").unwrap());
        let (_, src) = fixed_src(parts);
        let lay = parse_source_layout(&src).unwrap();

        // max
        let mut s_max = src.clone();
        let max_val = "n".repeat(64);
        let replace_max = format!("target = \"{}\"\n", max_val);
        s_max.replace_range(lay.entrypoint_target.clone(), &replace_max);

        let c_max = case(
            "grammar_aware",
            seed,
            i,
            Some("native_grow_max"),
            s_max.len(),
        );
        let r1_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(s_max.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(s_max.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        cov.native_max += 1;

        // over
        let mut s_over = src.clone();
        let over_val = "n".repeat(65);
        let replace_over = format!("target = \"{}\"\n", over_val);
        s_over.replace_range(lay.entrypoint_target, &replace_over);
        let c_over = case(
            "grammar_aware",
            seed,
            i,
            Some("native_grow_over"),
            s_over.len(),
        );
        assert_rejection_at(
            s_over.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::EntrypointTarget),
            ParseErrorDetail::ValueTooLong,
            expected_loc(&s_over, "target = \"", 64),
            c_over,
        );
        cov.native_over += 1;
    }

    // 3. LinuxGuestExecutable
    for i in 0..100 {
        let mut parts = generate_backend_parts(&mut rng, true);
        parts.entrypoint = SourceEntrypoint::Linux(
            crate::component_manifest_types::LinuxGuestExecutable::new("/a").unwrap(),
        );
        let (_, src) = fixed_src(parts);
        let lay = parse_source_layout(&src).unwrap();

        // max
        let mut s_max = src.clone();
        let max_val = format!("/{}", "l".repeat(191));
        let replace_max = format!("target = \"{}\"\n", max_val);
        s_max.replace_range(lay.entrypoint_target.clone(), &replace_max);

        let c_max = case(
            "grammar_aware",
            seed,
            i,
            Some("linux_grow_max"),
            s_max.len(),
        );
        let r1_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(s_max.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(s_max.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        cov.linux_max += 1;

        // over
        let mut s_over = src.clone();
        let over_val = format!("/{}", "l".repeat(192));
        let replace_over = format!("target = \"{}\"\n", over_val);
        s_over.replace_range(lay.entrypoint_target, &replace_over);
        let c_over = case(
            "grammar_aware",
            seed,
            i,
            Some("linux_grow_over"),
            s_over.len(),
        );
        assert_rejection_at(
            s_over.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::EntrypointTarget),
            ParseErrorDetail::ValueTooLong,
            expected_loc(&s_over, "target = \"", 192),
            c_over,
        );
        cov.linux_over += 1;
    }

    // 4. ComponentId
    for i in 0..100 {
        let mut parts = generate_backend_parts(&mut rng, false);
        parts.component_id = crate::component_manifest_types::ComponentId::new("a.b").unwrap();
        let (_, src) = fixed_src(parts);
        let lay = parse_source_layout(&src).unwrap();

        // max
        let mut s_max = src.clone();
        // 128 bytes, max 63 per segment
        let max_val = format!("{}.{}.{}", "a".repeat(60), "b".repeat(60), "c".repeat(6));
        let replace_max = format!("component_id = \"{}\"\n", max_val);
        s_max.replace_range(lay.component_id.clone(), &replace_max);

        let c_max = case(
            "grammar_aware",
            seed,
            i,
            Some("component_id_grow_max"),
            s_max.len(),
        );
        let r1_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(s_max.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(s_max.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        cov.component_id_max += 1;

        // over
        let mut s_over = src.clone();
        let over_val = format!("{}.{}.{}", "a".repeat(60), "b".repeat(60), "c".repeat(7));
        let replace_over = format!("component_id = \"{}\"\n", over_val);
        s_over.replace_range(lay.component_id, &replace_over);
        let c_over = case(
            "grammar_aware",
            seed,
            i,
            Some("component_id_grow_over"),
            s_over.len(),
        );
        assert_rejection_at(
            s_over.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::ComponentId),
            ParseErrorDetail::ValueTooLong,
            expected_loc(&s_over, "component_id = \"", 128),
            c_over,
        );
        cov.component_id_over += 1;
    }

    // 5. ComponentVersion
    for i in 0..100 {
        let mut parts = generate_backend_parts(&mut rng, false);
        parts.component_version = crate::component_manifest_types::ComponentVersion::new(1, 0, 0).unwrap();
        let (_, src) = fixed_src(parts);
        let lay = parse_source_layout(&src).unwrap();

        // max
        let mut s_max = src.clone();
        // max length is 64 bytes.
        let cv_major = 1000000000u32;
        let cv_minor = 1000000000u32;
        let cv_patch = 100000000u32;
        let max_val = format!("{}.{}.{}-{}", cv_major, cv_minor, cv_patch, "v".repeat(32));
        let replace_max = format!("component_version = \"{}\"\n", max_val);
        s_max.replace_range(lay.component_version.clone(), &replace_max);

        let c_max = case(
            "grammar_aware",
            seed,
            i,
            Some("component_version_grow_max"),
            s_max.len(),
        );
        let r1_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(s_max.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(s_max.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(s_max.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        cov.component_version_max += 1;

        // over
        let mut s_over = src.clone();
        let over_val = format!("{}.{}.{}-{}", cv_major, cv_minor, cv_patch, "v".repeat(33));
        let replace_over = format!("component_version = \"{}\"\n", over_val);
        s_over.replace_range(lay.component_version, &replace_over);
        let c_over = case(
            "grammar_aware",
            seed,
            i,
            Some("component_version_grow_over"),
            s_over.len(),
        );
        assert_rejection_at(
            s_over.as_bytes(),
            ParseErrorKind::InvalidFieldValue,
            Some(SourceField::ComponentVersion),
            ParseErrorDetail::ValueTooLong,
            expected_loc(&s_over, "component_version = \"", 64),
            c_over,
        );
        cov.component_version_over += 1;
    }

    assert!(cov.display_max >= 100);
    assert!(cov.display_over >= 100);
    assert!(cov.native_max >= 100);
    assert!(cov.native_over >= 100);
    assert!(cov.linux_max >= 100);
    assert!(cov.linux_over >= 100);
    assert!(cov.component_id_max >= 100);
    assert!(cov.component_id_over >= 100);
    assert!(cov.component_version_max >= 100);
    assert!(cov.component_version_over >= 100);
}

#[test]
fn catch_unwind_random_smoke() {
    let seed = 0xC2B0_CA41;
    let mut rng = SplitMix64::new(seed);
    for i in 0..5_000 {
        let input = gen_hostile_input(&mut rng, i);
        let result = catch_unwind(AssertUnwindSafe(|| parse_manifest_default(&input)));
        assert!(result.is_ok(), "panic seed={seed:#x} i={i}");
        if let Ok(r) = result {
            assert_result_invariants(
                &input,
                &r,
                &case("catch_unwind", seed, i, None, input.len()).label(),
            );
        }
    }
}

fn gen_hostile_input(rng: &mut SplitMix64, i: usize) -> Vec<u8> {
    match i % 6 {
        0 => {
            let n = rng.gen_len(0, 64);
            let mut b = vec![0u8; n];
            rng.fill_bytes(&mut b);
            b
        }
        1 => {
            const ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789[]=\"# \n\r.";
            let n = rng.gen_len(0, 128);
            (0..n).map(|_| ALPHA[rng.gen_range(ALPHA.len())]).collect()
        }
        2 => {
            let (_, s) = generate_valid_source(rng);
            let mut b = s.into_bytes();
            if !b.is_empty() {
                let idx = rng.gen_range(b.len());
                b[idx] = rng.next_u64() as u8;
            }
            b
        }
        3 => {
            let mut b = b"manifest_version = \"1.0\"\n".to_vec();
            b.push(0xff);
            b.push(0xfe);
            b
        }
        4 => {
            let n = rng.gen_len(65, 256);
            let mut b = vec![0u8; n];
            rng.fill_bytes(&mut b);
            b
        }
        _ => vec![b'#', b'\n'],
    }
}
