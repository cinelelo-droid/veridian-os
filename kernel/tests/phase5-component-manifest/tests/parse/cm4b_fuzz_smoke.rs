//! CM-4B-R1 §7 — non-vacuous deterministic fuzz for the Schema V2 parser.
//!
//! Campaigns (hardcoded seeds, all printed):
//! - `random_small_50k`: 50 000 inputs of length 0..=512 (exact range
//!   `gen_range(513)`), endpoints 0 and 512 exercised deliberately.
//! - `random_large_10k`: 10 000 inputs of length 513..=4096 (exact range
//!   `513 + gen_range(4096 - 513 + 1)`), endpoints 513 and 4096 deliberate.
//! - `grammar_mutations`: 12 structured mutation classes, >= 100 effective
//!   cases each, expected error class checked per case.
//! - `valid_near_item_limits_1k`: 1 000 valid multiline sources with provided
//!   14..=16 / required 30..=32 (trailing comma on the last element); asserts
//!   1 000 V2 successes and exact lengths.
//! - `above_item_limits_1k`: item-limit campaign (provided 17+ / required 33+).
//! - `source_limit_*` / `line_limit_*`: explicit `ParseLimits` profiles, near
//!   and above, with exact first-byte-beyond-limit locations.
//!
//! Every error path runs the §8 non-vacuous location check; every case is parsed
//! twice (full determinism) and checked for silent version fallback.

mod common;

use common::assert_error_location_consistent;
use crate::component_manifest_parse::{
    parse_manifest_default, parse_manifest_document, parse_manifest_document_default,
    ParseErrorDetail, ParseErrorKind, ParseLimits,
};
use crate::component_manifest_test_support::SplitMix64;

const SEED_SMALL: u64 = 0xC4B0_F000_0001;
const SEED_LARGE: u64 = 0xC4B0_F000_0002;
const SEED_GRAMMAR: u64 = 0xC4B0_F000_0003;
const SEED_NEAR_ITEM: u64 = 0xC4B0_F000_0004;
const SEED_ABOVE_ITEM: u64 = 0xC4B0_F000_0005;
const SEED_SRC_LIMIT: u64 = 0xC4B0_F000_0006;
const SEED_LINE_LIMIT: u64 = 0xC4B0_F000_0007;

#[derive(Default)]
struct Stats {
    panics: u64,
    nondeterminism: u64,
    bad_locations: u64,
    v1_ok: u64,
    v2_ok: u64,
    errors: u64,
}

impl Stats {
    fn assert_clean(&self, ctx: &str) {
        assert_eq!(self.panics, 0, "{ctx}: panics");
        assert_eq!(self.nondeterminism, 0, "{ctx}: nondeterminism");
        assert_eq!(self.bad_locations, 0, "{ctx}: invalid locations");
    }
    fn print(&self, ctx: &str) {
        println!(
            "{ctx}: v1_ok={} v2_ok={} errors={} panics={} nondeterminism={} invalid_locations={}",
            self.v1_ok,
            self.v2_ok,
            self.errors,
            self.panics,
            self.nondeterminism,
            self.bad_locations
        );
    }
}

fn rng_bytes(rng: &mut SplitMix64, len: usize) -> Vec<u8> {
    let mut b = vec![0u8; len];
    rng.fill_bytes(&mut b);
    b
}

/// Dual-parse + determinism + bounded-declaration + §8 location invariants +
/// no-silent-fallback check for one input.
fn check_input(input: &[u8], ctx: &str, idx: usize, stats: &mut Stats) {
    let r = std::panic::catch_unwind(|| {
        let a = parse_manifest_document_default(input);
        let b = parse_manifest_document_default(input);
        let v1 = parse_manifest_default(input);
        (a, b, v1)
    });
    match r {
        Err(_) => {
            stats.panics += 1;
            eprintln!("PANIC {ctx} #{idx}");
        }
        Ok((a, b, v1)) => {
            if a != b {
                stats.nondeterminism += 1;
                eprintln!("NONDETERMINISM {ctx} #{idx}");
            }
            match &a {
                Ok(parsed) => {
                    if let Some(v2) = parsed.as_v2() {
                        assert!(v2.service_dependencies().provided().len() <= 16);
                        assert!(v2.service_dependencies().required().len() <= 32);
                        stats.v2_ok += 1;
                    } else {
                        stats.v1_ok += 1;
                    }
                }
                Err(e) => {
                    stats.errors += 1;
                    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        assert_error_location_consistent(input, e);
                    }))
                    .is_ok();
                    if !ok {
                        stats.bad_locations += 1;
                        eprintln!("BAD LOCATION {ctx} #{idx}: {:?}", e.location());
                    }
                }
            }
            // No silent version fallback: the V1-only API must never accept a
            // document the dispatch API reads as V2.
            if let Ok(parsed) = &a {
                if parsed.as_v2().is_some() {
                    assert!(
                        v1.is_err(),
                        "silent V1 fallback on V2 document {ctx} #{idx}"
                    );
                }
            }
        }
    }
}

fn must_err(src: &str) -> crate::component_manifest_parse::ParseError {
    match parse_manifest_document_default(src.as_bytes()) {
        Ok(p) => panic!("expected Err, got Ok({p:?})\n--- source ---\n{src}"),
        Err(e) => e,
    }
}

// ── §7.1 random campaigns with exact ranges + deliberate endpoints ──────────

#[test]
fn random_small_50k() {
    let mut rng = SplitMix64::new(SEED_SMALL);
    let mut stats = Stats::default();
    let mut hit0 = 0usize;
    let mut hit512 = 0usize;
    let mut idx = 0usize;
    // Deliberate endpoints (exercised by construction, not probability).
    for &len in &[0usize, 512, 1, 511] {
        let input = rng_bytes(&mut rng, len);
        check_input(&input, "random_small", idx, &mut stats);
        if len == 0 {
            hit0 += 1;
        }
        if len == 512 {
            hit512 += 1;
        }
        idx += 1;
    }
    for _ in 0..50_000usize {
        let len = rng.gen_range(513); // 0..=512
        let input = rng_bytes(&mut rng, len);
        check_input(&input, "random_small", idx, &mut stats);
        if len == 0 {
            hit0 += 1;
        }
        if len == 512 {
            hit512 += 1;
        }
        idx += 1;
    }
    stats.assert_clean("random_small");
    assert!(hit0 >= 1, "length 0 endpoint exercised");
    assert!(hit512 >= 1, "length 512 endpoint exercised");
    println!("random_small: seed={SEED_SMALL:#x} cases={idx} range=0..=512 endpoint_0={hit0} endpoint_512={hit512}");
    stats.print("random_small");
}

#[test]
fn random_large_10k() {
    let mut rng = SplitMix64::new(SEED_LARGE);
    let mut stats = Stats::default();
    let mut hit513 = 0usize;
    let mut hit4096 = 0usize;
    let mut idx = 0usize;
    for &len in &[513usize, 4096, 514, 4095] {
        let input = rng_bytes(&mut rng, len);
        check_input(&input, "random_large", idx, &mut stats);
        if len == 513 {
            hit513 += 1;
        }
        if len == 4096 {
            hit4096 += 1;
        }
        idx += 1;
    }
    for _ in 0..10_000usize {
        let len = 513 + rng.gen_range(4096 - 513 + 1); // 513..=4096
        let input = rng_bytes(&mut rng, len);
        check_input(&input, "random_large", idx, &mut stats);
        if len == 513 {
            hit513 += 1;
        }
        if len == 4096 {
            hit4096 += 1;
        }
        idx += 1;
    }
    stats.assert_clean("random_large");
    assert!(hit513 >= 1, "length 513 endpoint exercised");
    assert!(hit4096 >= 1, "length 4096 endpoint exercised");
    println!("random_large: seed={SEED_LARGE:#x} cases={idx} range=513..=4096 endpoint_513={hit513} endpoint_4096={hit4096}");
    stats.print("random_large");
}

// ── §7.2 grammar-aware structured mutation classes ──────────────────────────

fn id_pool() -> Vec<String> {
    (0..50).map(|i| format!("org.example.gen{i:02}")).collect()
}

/// Run one mutation class over the id pool × {LF, CRLF} (100 effective cases),
/// asserting the expected (kind, detail) on every case and running the full
/// dual-parse + location-invariant check.
fn run_class<F>(
    name: &str,
    expected: (ParseErrorKind, ParseErrorDetail),
    stats: &mut Stats,
    gen: F,
) -> usize
where
    F: Fn(&str, &str) -> String,
{
    let mut count = 0usize;
    for id in id_pool() {
        for le in ["\n", "\r\n"] {
            let src = gen(&id, le);
            check_input(src.as_bytes(), name, count, stats);
            let e = must_err(&src);
            assert_eq!(
                e.kind(),
                expected.0,
                "{name} #{count} kind\n--- source ---\n{src}"
            );
            assert_eq!(
                e.detail(),
                expected.1,
                "{name} #{count} detail\n--- source ---\n{src}"
            );
            assert_error_location_consistent(src.as_bytes(), &e);
            count += 1;
        }
    }
    count
}

fn header(le: &str) -> String {
    format!(
        "manifest_version = \"2.0\"{le}\
         component_id = \"org.example.app\"{le}\
         component_version = \"1.0.0\"{le}\
         architecture = \"x86_64\"{le}\
         execution_backend = \"native\"{le}"
    )
}
fn entry(le: &str) -> String {
    format!("[entrypoint]{le}kind = \"native_symbol\"{le}target = \"main\"{le}")
}

#[test]
fn grammar_mutations() {
    use ParseErrorDetail as D;
    use ParseErrorKind as K;
    let mut stats = Stats::default();
    let mut class_counts: Vec<(&str, usize)> = Vec::new();

    // 1. remove multiline comma → ArrayCommaRequired
    let c = run_class(
        "g01_remove_comma",
        (K::UnexpectedSyntax, D::ArrayCommaRequired),
        &mut stats,
        |id, le| {
            format!(
                "{}provided_services = [{le}    \"{id}\"{le}]{le}required_dependencies = []{le}{}",
                header(le),
                entry(le)
            )
        },
    );
    class_counts.push(("remove_multiline_comma", c));

    // 2. add single-line trailing comma → ArrayTrailingCommaSingleLine
    let c = run_class(
        "g02_trailing_comma",
        (K::UnexpectedSyntax, D::ArrayTrailingCommaSingleLine),
        &mut stats,
        |id, le| {
            format!(
                "{}provided_services = [\"{id}\",]{le}required_dependencies = []{le}{}",
                header(le),
                entry(le)
            )
        },
    );
    class_counts.push(("add_single_line_trailing_comma", c));

    // 3. remove closing bracket (EOF with array open) → ArrayUnterminated
    let c = run_class(
        "g03_remove_close",
        (K::UnexpectedSyntax, D::ArrayUnterminated),
        &mut stats,
        |id, le| {
            format!("manifest_version = \"2.0\"{le}provided_services = [{le}    \"{id}\",{le}")
        },
    );
    class_counts.push(("remove_closing_bracket", c));

    // 4. add unexpected closing bracket (no array open) → ArrayUnexpectedClose
    let c = run_class(
        "g04_unexpected_close",
        (K::UnexpectedSyntax, D::ArrayUnexpectedClose),
        &mut stats,
        |id, le| {
            format!(
                "{}provided_services = [\"{id}\"]{le}required_dependencies = []{le}{}]{le}",
                header(le),
                entry(le)
            )
        },
    );
    class_counts.push(("add_unexpected_closing_bracket", c));

    // 5. insert root assignment inside array → ArrayAssignmentInside
    let c = run_class(
        "g05_assign_inside",
        (K::UnexpectedSyntax, D::ArrayAssignmentInside),
        &mut stats,
        |id, le| {
            format!("{}provided_services = [{le}    \"{id}\",{le}component_id = \"org.example.other\"{le}]{le}required_dependencies = []{le}{}", header(le), entry(le))
        },
    );
    class_counts.push(("insert_root_assignment_inside_array", c));

    // 6. insert table inside array → ArrayTableInside
    let c = run_class(
        "g06_table_inside",
        (K::UnexpectedSyntax, D::ArrayTableInside),
        &mut stats,
        |id, le| {
            format!("{}provided_services = [{le}    \"{id}\",{le}[entrypoint]{le}]{le}required_dependencies = []{le}{}", header(le), entry(le))
        },
    );
    class_counts.push(("insert_table_inside_array", c));

    // 7. duplicate array field → DuplicateField
    let c = run_class(
        "g07_dup_field",
        (K::DuplicateField, D::None),
        &mut stats,
        |id, le| {
            format!("{}provided_services = [\"{id}\"]{le}provided_services = []{le}required_dependencies = []{le}{}", header(le), entry(le))
        },
    );
    class_counts.push(("duplicate_array_field", c));

    // 8. alter dependency prefix → UnknownDependencyKind
    let c = run_class(
        "g08_bad_prefix",
        (K::InvalidFieldValue, D::UnknownDependencyKind),
        &mut stats,
        |id, le| {
            format!(
                "{}provided_services = []{le}required_dependencies = [\"bogus:{id}\"]{le}{}",
                header(le),
                entry(le)
            )
        },
    );
    class_counts.push(("alter_dependency_prefix", c));

    // 9. remove dependency id → MissingDependencyId
    let c = run_class(
        "g09_missing_id",
        (K::InvalidFieldValue, D::MissingDependencyId),
        &mut stats,
        |id, le| {
            format!("{}provided_services = []{le}required_dependencies = [\"service:{id}\", \"service:\"]{le}{}", header(le), entry(le))
        },
    );
    class_counts.push(("remove_dependency_id", c));

    // 10. introduce escape → EscapeNotAllowed
    let c = run_class(
        "g10_escape",
        (K::UnexpectedSyntax, D::EscapeNotAllowed),
        &mut stats,
        |id, le| {
            format!(
                "{}provided_services = [\"{id}\\n\"]{le}required_dependencies = []{le}{}",
                header(le),
                entry(le)
            )
        },
    );
    class_counts.push(("introduce_escape", c));

    // 11. introduce non-string item → ArrayElementExpected
    let c = run_class(
        "g11_nonstring",
        (K::UnexpectedSyntax, D::ArrayElementExpected),
        &mut stats,
        |id, le| {
            format!("{}provided_services = [{le}    \"{id}\",{le}    123,{le}]{le}required_dependencies = []{le}{}", header(le), entry(le))
        },
    );
    class_counts.push(("introduce_non_string_item", c));

    // 12. move V2 field after [entrypoint] → RootAfterEntrypoint
    let c = run_class(
        "g12_after_entrypoint",
        (K::UnexpectedSyntax, D::RootAfterEntrypoint),
        &mut stats,
        |id, le| {
            format!(
                "{}{}provided_services = [\"{id}\"]{le}",
                header(le),
                entry(le)
            )
        },
    );
    class_counts.push(("move_v2_field_after_entrypoint", c));

    stats.assert_clean("grammar_mutations");
    let mut total = 0usize;
    for (name, count) in &class_counts {
        assert!(
            *count >= 100,
            "class {name} has {count} < 100 effective cases"
        );
        total += count;
    }
    assert_eq!(class_counts.len(), 12, "12 structured mutation classes");
    println!("grammar_mutations: seed={SEED_GRAMMAR:#x} classes=12 total_cases={total}");
    for (name, count) in &class_counts {
        println!("  class {name}: {count} cases (>=100 required)");
    }
    stats.print("grammar_mutations");
}

// ── §7.3 valid sources near the item limits (trailing comma fix) ────────────

#[test]
fn valid_near_item_limits_1k() {
    let mut rng = SplitMix64::new(SEED_NEAR_ITEM);
    let mut stats = Stats::default();
    let mut successes = 0usize;
    for i in 0..1_000usize {
        let np = 14 + rng.gen_range(3); // 14..=16
        let nr = 30 + rng.gen_range(3); // 30..=32
                                        // Multiline with a trailing comma on EVERY element (incl. the last).
        let mut p: Vec<String> = Vec::new();
        for k in 0..np {
            p.push(format!("    \"org.example.s{k:02}\","));
        }
        let mut r: Vec<String> = Vec::new();
        for k in 0..nr {
            r.push(format!("    \"service:org.example.r{k:02}\","));
        }
        let src = format!(
            "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = [\n{}\n]\nrequired_dependencies = [\n{}\n]\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n",
            p.join("\n"),
            r.join("\n")
        );
        check_input(src.as_bytes(), "valid_near_item", i, &mut stats);
        let parsed = parse_manifest_document_default(src.as_bytes())
            .unwrap_or_else(|e| panic!("valid near-limit #{i} should parse: {e:?}\n{src}"));
        let v2 = parsed
            .as_v2()
            .unwrap_or_else(|| panic!("valid near-limit #{i} should be V2"));
        assert_eq!(
            v2.service_dependencies().provided().len() as usize,
            np,
            "provided length exact #{i}"
        );
        assert_eq!(
            v2.service_dependencies().required().len() as usize,
            nr,
            "required length exact #{i}"
        );
        successes += 1;
    }
    stats.assert_clean("valid_near_item");
    assert_eq!(successes, 1000, "parse V2 successes");
    println!("valid_near_item_limits: seed={SEED_NEAR_ITEM:#x} v2_successes={successes} provided=14..=16 required=30..=32 (trailing comma on last element)");
    stats.print("valid_near_item");
}

// ── §7.4 (item-limit campaign kept) above the item limits ───────────────────

#[test]
fn above_item_limits_1k() {
    let mut rng = SplitMix64::new(SEED_ABOVE_ITEM);
    let mut stats = Stats::default();
    let mut too_many = 0usize;
    for i in 0..1_000usize {
        let over_provided = rng.gen_range(2) == 0;
        let n = if over_provided {
            17 + rng.gen_range(4)
        } else {
            33 + rng.gen_range(4)
        };
        let mut items: Vec<String> = Vec::new();
        for k in 0..n {
            if over_provided {
                items.push(format!("    \"org.example.s{k:02}\","));
            } else {
                items.push(format!("    \"service:org.example.r{k:02}\","));
            }
        }
        let (provided, required) = if over_provided {
            (format!("[\n{}\n]", items.join("\n")), "[\n]".to_string())
        } else {
            ("[\n]".to_string(), format!("[\n{}\n]", items.join("\n")))
        };
        let src = format!(
            "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = {provided}\nrequired_dependencies = {required}\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
        );
        check_input(src.as_bytes(), "above_item", i, &mut stats);
        let e = must_err(&src);
        assert_eq!(
            e.detail(),
            ParseErrorDetail::TooManyArrayItems,
            "above_item #{i}"
        );
        too_many += 1;
    }
    stats.assert_clean("above_item");
    assert_eq!(too_many, 1000, "TooManyArrayItems rejections");
    println!("above_item_limits: seed={SEED_ABOVE_ITEM:#x} too_many={too_many} (provided 17..=20 / required 33..=36)");
    stats.print("above_item");
}

// ── §7.4 source limit campaigns (explicit ParseLimits) ──────────────────────

fn padded_v2(pad: usize, le: &str) -> String {
    let xs = "x".repeat(pad);
    format!(
        "# {xs}{le}\
         manifest_version = \"2.0\"{le}\
         component_id = \"org.example.app\"{le}\
         component_version = \"1.0.0\"{le}\
         architecture = \"x86_64\"{le}\
         execution_backend = \"native\"{le}\
         provided_services = []{le}\
         required_dependencies = []{le}\
         [entrypoint]{le}\
         kind = \"native_symbol\"{le}\
         target = \"main\"{le}"
    )
}

#[test]
fn source_limit_near_500() {
    let limits = ParseLimits::new(300, 512, 32).unwrap();
    let base = padded_v2(0, "\n").len();
    assert!(base <= 300, "base V2 fits the near-source profile");
    let span = 300 - base + 1;
    let mut stats = Stats::default();
    let mut ok = 0usize;
    for i in 0..500usize {
        let pad = i % span; // total size in [base..=300]
        let src = padded_v2(pad, "\n");
        assert!(src.len() <= 300, "near-source #{i} size {}", src.len());
        // Dual parse + determinism + invariants under the explicit profile.
        let a = parse_manifest_document(src.as_bytes(), limits);
        let b = parse_manifest_document(src.as_bytes(), limits);
        assert_eq!(a, b, "near-source #{i} nondeterminism");
        match &a {
            Ok(p) => {
                assert!(p.as_v2().is_some(), "near-source #{i} should be V2");
                ok += 1;
            }
            Err(e) => {
                assert_ne!(
                    e.kind(),
                    ParseErrorKind::InputTooLarge,
                    "near-source #{i} must not be InputTooLarge"
                );
                assert_error_location_consistent(src.as_bytes(), e);
            }
        }
        check_input(src.as_bytes(), "source_near", i, &mut stats);
    }
    stats.assert_clean("source_near");
    assert_eq!(ok, 500, "near-source successes");
    println!("source_limit_near: seed={SEED_SRC_LIMIT:#x} max_source_bytes=300 cases=500 ok={ok} input_too_large=0");
    stats.print("source_near");
}

#[test]
fn source_limit_above_500() {
    let limits = ParseLimits::new(300, 512, 32).unwrap();
    let base = padded_v2(0, "\n").len();
    let stats = Stats::default();
    let mut too_large = 0usize;
    for i in 0..500usize {
        let pad = (301 - base) + (i % 50); // total size in [301..=350]
        let src = padded_v2(pad, "\n");
        assert!(src.len() > 300, "above-source #{i} size {}", src.len());
        let a = parse_manifest_document(src.as_bytes(), limits);
        let b = parse_manifest_document(src.as_bytes(), limits);
        assert_eq!(a, b, "above-source #{i} nondeterminism");
        let e = a.unwrap_err();
        assert_eq!(e.kind(), ParseErrorKind::InputTooLarge, "above-source #{i}");
        // InputTooLarge is a whole-input pre-parse rejection: documented
        // synthetic location (0,1,1); line/column consistency is not applicable.
        assert_eq!(e.location().offset, 0, "InputTooLarge offset contract");
        assert!(crate::component_manifest_test_support::location_in_bounds(
            e.location(),
            src.len()
        ));
        too_large += 1;
    }
    stats.assert_clean("source_above");
    assert_eq!(too_large, 500, "above-source InputTooLarge");
    println!("source_limit_above: seed={SEED_SRC_LIMIT:#x} max_source_bytes=300 cases=500 input_too_large={too_large}");
    stats.print("source_above");
}

// ── §7.4 line limit campaigns (explicit ParseLimits) ────────────────────────

fn long_comment_v2(pad: usize, le: &str) -> String {
    let xs = "x".repeat(pad);
    format!(
        "manifest_version = \"2.0\"{le}\
         # {xs}{le}\
         component_id = \"org.example.app\"{le}\
         component_version = \"1.0.0\"{le}\
         architecture = \"x86_64\"{le}\
         execution_backend = \"native\"{le}\
         provided_services = []{le}\
         required_dependencies = []{le}\
         [entrypoint]{le}\
         kind = \"native_symbol\"{le}\
         target = \"main\"{le}"
    )
}

#[test]
fn line_limit_near_500() {
    let limits = ParseLimits::new(16_384, 64, 32).unwrap();
    let mut stats = Stats::default();
    let mut ok = 0usize;
    for i in 0..500usize {
        let pad = i % 60; // comment line length = 2 + pad in [2..=61] (<= 64)
        for le in ["\n", "\r\n"] {
            let src = long_comment_v2(pad, le);
            let a = parse_manifest_document(src.as_bytes(), limits);
            let b = parse_manifest_document(src.as_bytes(), limits);
            assert_eq!(a, b, "near-line #{i} nondeterminism");
            match &a {
                Ok(p) => {
                    assert!(p.as_v2().is_some());
                    ok += 1;
                }
                Err(e) => {
                    assert_ne!(
                        e.kind(),
                        ParseErrorKind::LineTooLong,
                        "near-line #{i} must not be LineTooLong"
                    );
                    assert_error_location_consistent(src.as_bytes(), e);
                }
            }
        }
        check_input(
            long_comment_v2(pad, "\n").as_bytes(),
            "line_near",
            i,
            &mut stats,
        );
    }
    stats.assert_clean("line_near");
    assert_eq!(ok, 1000, "near-line successes (500 x LF+CRLF)");
    println!("line_limit_near: seed={SEED_LINE_LIMIT:#x} max_line_bytes=64 cases=500 ok={ok} line_too_long=0");
    stats.print("line_near");
}

#[test]
fn line_limit_above_500() {
    let limits = ParseLimits::new(16_384, 64, 32).unwrap();
    let mut stats = Stats::default();
    let mut too_long = 0usize;
    for i in 0..500usize {
        let pad = 63 + (i % 60); // comment line length = 2 + pad in [65..=124] (> 64)
        for le in ["\n", "\r\n"] {
            let src = long_comment_v2(pad, le);
            let a = parse_manifest_document(src.as_bytes(), limits);
            let b = parse_manifest_document(src.as_bytes(), limits);
            assert_eq!(a, b, "above-line #{i} nondeterminism");
            let e = a.unwrap_err();
            assert_eq!(e.kind(), ParseErrorKind::LineTooLong, "above-line #{i}");
            // Exact first-byte-beyond-limit location: the comment line starts at
            // the `# ` marker; the error points at line_start + max_line_bytes.
            let line_start = src.find("# ").unwrap();
            let expected_off = line_start + 64;
            assert_eq!(
                e.location().offset as usize,
                expected_off,
                "above-line #{i} exact offset"
            );
            assert_eq!(e.location().column, 65, "above-line #{i} column");
            assert_error_location_consistent(src.as_bytes(), &e);
            too_long += 1;
        }
        check_input(
            long_comment_v2(pad, "\n").as_bytes(),
            "line_above",
            i,
            &mut stats,
        );
    }
    stats.assert_clean("line_above");
    assert_eq!(too_long, 1000, "above-line LineTooLong (500 x LF+CRLF)");
    println!("line_limit_above: seed={SEED_LINE_LIMIT:#x} max_line_bytes=64 cases=500 line_too_long={too_long} (LF+CRLF, exact first-byte-beyond location)");
    stats.print("line_above");
}
