#![allow(missing_docs)]

use crate::component_manifest_parse::{
    parse_manifest_default, ParseErrorDetail, ParseErrorKind, SourceField,
};
use crate::component_manifest_test_support::{
    assert_rejection_at, assert_result_invariants, assert_same_result, emit_source_toml,
    fixed_reject_emit_options, generate_backend_parts, parse_source_layout, CampaignCase,
    SplitMix64,
};
use crate::component_manifest_types::{
    ComponentId, ComponentVersion, DisplayName, LinuxGuestExecutable, NativeSymbol,
    SourceEntrypoint, SourceManifest,
};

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

fn fixed_src(parts: crate::component_manifest_types::SourceManifestParts) -> (SourceManifest, String) {
    let m = SourceManifest::try_from_parts(parts).expect("parts");
    let src = emit_source_toml(&m, &fixed_reject_emit_options());
    (m, src)
}

#[test]
fn string_boundary_matrix() {
    let seed = 0xC2B0_57A2;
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
        // ASCII or UTF-8 multibyte, exactly 96 bytes
        let display_val = if i % 2 == 0 {
            "A".repeat(96)
        } else {
            // multibyte: 'á' is 2 bytes. 48 * 2 = 96 bytes.
            "á".repeat(48)
        };
        parts.display_name = Some(DisplayName::new(&display_val).unwrap());
        let (m_struct, src) = fixed_src(parts);

        let c_max = case("boundary_matrix", seed, i, Some("display_max"), src.len());
        let r1_max = parse_manifest_default(src.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(src.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(src.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(src.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        assert_eq!(r1_max.display_name().unwrap().as_str(), display_val);
        assert_eq!(
            m_struct,
            r1_max,
            "{}",
            c_max.fail_ctx(src.as_bytes(), "m_struct", "r1_max")
        );
        cov.display_max += 1;

        // max + 1
        let lay = parse_source_layout(&src).unwrap();
        let mut s_over = src.clone();
        let over_val = "B".repeat(97);
        let replace_over = format!("display_name = \"{}\"\n", over_val);
        s_over.replace_range(lay.display_name.unwrap(), &replace_over);
        let c_over = case(
            "boundary_matrix",
            seed,
            i,
            Some("display_over"),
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
        // exactly 64 bytes. first byte valid, rest [A-Za-z0-9_]
        let native_val = format!("A{}", "1".repeat(63));
        parts.entrypoint = SourceEntrypoint::Native(NativeSymbol::new(&native_val).unwrap());
        let (m_struct, src) = fixed_src(parts);

        let c_max = case("boundary_matrix", seed, i, Some("native_max"), src.len());
        let r1_max = parse_manifest_default(src.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(src.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(src.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(src.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        match r1_max.entrypoint() {
            SourceEntrypoint::Native(symbol) => {
                assert_eq!(symbol.as_str(), native_val);
            }
            _ => panic!("{}", c_max.fail_ctx(src.as_bytes(), "native", "non-native")),
        }
        assert_eq!(
            m_struct,
            r1_max,
            "{}",
            c_max.fail_ctx(src.as_bytes(), "m_struct", "r1_max")
        );
        cov.native_max += 1;

        let lay = parse_source_layout(&src).unwrap();
        let mut s_over = src.clone();
        let over_val = format!("A{}", "1".repeat(64));
        let replace_over = format!("target = \"{}\"\n", over_val);
        s_over.replace_range(lay.entrypoint_target, &replace_over);
        let c_over = case(
            "boundary_matrix",
            seed,
            i,
            Some("native_over"),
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
        // exactly 192 bytes, starts with /, multiple segments, valid
        let linux_val = format!("/a/{}", "b".repeat(189)); // 3 + 189 = 192
        parts.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new(&linux_val).unwrap());
        let (m_struct, src) = fixed_src(parts);

        let c_max = case("boundary_matrix", seed, i, Some("linux_max"), src.len());
        let r1_max = parse_manifest_default(src.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(src.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(src.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(src.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        match r1_max.entrypoint() {
            SourceEntrypoint::Linux(exec) => {
                assert_eq!(exec.as_str(), linux_val);
            }
            _ => panic!("{}", c_max.fail_ctx(src.as_bytes(), "linux", "non-linux")),
        }
        assert_eq!(
            m_struct,
            r1_max,
            "{}",
            c_max.fail_ctx(src.as_bytes(), "m_struct", "r1_max")
        );
        cov.linux_max += 1;

        let lay = parse_source_layout(&src).unwrap();
        let mut s_over = src.clone();
        let over_val = format!("/a/{}", "b".repeat(190));
        let replace_over = format!("target = \"{}\"\n", over_val);
        s_over.replace_range(lay.entrypoint_target, &replace_over);
        let c_over = case("boundary_matrix", seed, i, Some("linux_over"), s_over.len());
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
        // exactly 128 bytes, reverse-DNS, segments <= 63, 2-16 segments
        // 63 + 1 + 64 (wait 64 is invalid, max 63 per segment).
        // 63 + 1 + 63 + 1 = 128? "a(63).b(63)" -> 63 + 1 + 63 = 127.
        // Let's do 3 segments: 60 + 1 + 60 + 1 + 6 = 128
        let comp_id_val = format!("{}.{}.{}", "a".repeat(60), "b".repeat(60), "c".repeat(6));
        parts.component_id = ComponentId::new(&comp_id_val).unwrap();
        let (m_struct, src) = fixed_src(parts);

        let c_max = case(
            "boundary_matrix",
            seed,
            i,
            Some("component_id_max"),
            src.len(),
        );
        let r1_max = parse_manifest_default(src.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(src.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(src.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(src.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        assert_eq!(r1_max.component_id().as_str(), comp_id_val);
        assert_eq!(
            m_struct,
            r1_max,
            "{}",
            c_max.fail_ctx(src.as_bytes(), "m_struct", "r1_max")
        );
        cov.component_id_max += 1;

        let lay = parse_source_layout(&src).unwrap();
        let mut s_over = src.clone();
        let over_val = format!("{}.{}.{}", "a".repeat(60), "b".repeat(60), "c".repeat(7)); // 129
        let replace_over = format!("component_id = \"{}\"\n", over_val);
        s_over.replace_range(lay.component_id, &replace_over);
        let c_over = case(
            "boundary_matrix",
            seed,
            i,
            Some("component_id_over"),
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
        let cv_major = 1000000000u32;
        let cv_minor = 1000000000u32;
        let cv_patch = 100000000u32;

        parts.component_version =
            ComponentVersion::with_prerelease(cv_major, cv_minor, cv_patch, Some(&"v".repeat(32)))
                .unwrap();
        let (m_struct, src) = fixed_src(parts);

        let c_max = case(
            "boundary_matrix",
            seed,
            i,
            Some("component_version_max"),
            src.len(),
        );
        let r1_max = parse_manifest_default(src.as_bytes()).unwrap();
        let r2_max = parse_manifest_default(src.as_bytes()).unwrap();
        assert_same_result(
            &Ok(r1_max.clone()),
            &Ok(r2_max),
            &c_max.fail_ctx(src.as_bytes(), "same", "diff"),
        );
        assert_result_invariants(src.as_bytes(), &Ok(r1_max.clone()), &c_max.label());
        let cv = r1_max.component_version();
        assert_eq!(cv.major(), cv_major);
        assert_eq!(cv.minor(), cv_minor);
        assert_eq!(cv.patch(), cv_patch);
        assert_eq!(cv.prerelease_str(), "v".repeat(32));
        let cv_text = format!(
            "{}.{}.{}-{}",
            cv.major(),
            cv.minor(),
            cv.patch(),
            cv.prerelease_str()
        );
        assert_eq!(cv_text.len(), 64);
        assert_eq!(
            m_struct,
            r1_max,
            "{}",
            c_max.fail_ctx(src.as_bytes(), "m_struct", "r1_max")
        );
        cov.component_version_max += 1;

        let lay = parse_source_layout(&src).unwrap();
        let mut s_over = src.clone();
        // over
        // exactly 65 bytes
        let over_val = format!("{}.{}.{}-{}", cv_major, cv_minor, cv_patch, "v".repeat(33));
        let replace_over = format!("component_version = \"{}\"\n", over_val);
        s_over.replace_range(lay.component_version, &replace_over);
        let c_over = case(
            "boundary_matrix",
            seed,
            i,
            Some("component_version_over"),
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
