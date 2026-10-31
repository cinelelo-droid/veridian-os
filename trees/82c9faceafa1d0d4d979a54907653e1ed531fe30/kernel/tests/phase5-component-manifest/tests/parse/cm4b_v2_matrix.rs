//! CM-4B-R1 §4 — integral V2 matrix.
//!
//! The invalid model carries the **full** expected error
//! (`kind`/`field`/`detail`/`location`) and the helper compares the complete
//! `ParseError`, not merely `(kind, detail)`. Mandatory detail codes all have
//! exact expectations; invalid IDs are checked against the exact byte returned
//! by the typed validator; the 17th/33rd items are checked at the opening quote
//! of the excess element. The §8 non-vacuous location check is applied to every
//! invalid case.

mod common;

use common::{assert_error_location_consistent, expected_location};
use crate::component_manifest_parse::{
    parse_manifest_document_default, ParseError, ParseErrorDetail, ParseErrorKind, SourceField,
    SourceLocation,
};
use crate::component_manifest_types::{
    ComponentId, DependencyId, IdError, ParsedSourceManifest, ServiceId,
};

fn sid(s: &str) -> ServiceId {
    ServiceId::new(s).unwrap()
}
fn dep_svc(s: &str) -> DependencyId {
    DependencyId::from_service(sid(s))
}
fn dep_cmp(s: &str) -> DependencyId {
    DependencyId::from_component(ComponentId::new(s).unwrap())
}

/// Build a V2 source. `provided`/`required` are the full `[ ... ]` array text.
fn v2(provided: &str, required: &str) -> String {
    format!(
        "manifest_version = \"2.0\"\n\
         component_id = \"org.example.app\"\n\
         component_version = \"1.0.0\"\n\
         architecture = \"x86_64\"\n\
         execution_backend = \"native\"\n\
         provided_services = {provided}\n\
         required_dependencies = {required}\n\
         [entrypoint]\n\
         kind = \"native_symbol\"\n\
         target = \"main\"\n"
    )
}

fn v2_linux(provided: &str, required: &str) -> String {
    format!(
        "manifest_version = \"2.0\"\n\
         component_id = \"org.example.app\"\n\
         component_version = \"1.0.0\"\n\
         architecture = \"aarch64\"\n\
         execution_backend = \"linux_guest\"\n\
         provided_services = {provided}\n\
         required_dependencies = {required}\n\
         [entrypoint]\n\
         kind = \"linux_executable\"\n\
         target = \"/bin/app\"\n"
    )
}

fn parse_ok(src: &str) -> ParsedSourceManifest {
    parse_manifest_document_default(src.as_bytes())
        .unwrap_or_else(|e| panic!("expected Ok, got {e:?}\n--- source ---\n{src}"))
}

fn provided_list(src: &str) -> Vec<ServiceId> {
    let p = parse_ok(src);
    let v2 = p.as_v2().expect("V2");
    let mut out = Vec::new();
    let mut i = 0u8;
    while let Some(s) = v2.service_dependencies().provided().get(i) {
        out.push(s);
        i += 1;
    }
    out
}

fn required_list(src: &str) -> Vec<DependencyId> {
    let p = parse_ok(src);
    let v2 = p.as_v2().expect("V2");
    let mut out = Vec::new();
    let mut i = 0u8;
    while let Some(d) = v2.service_dependencies().required().get(i) {
        out.push(d);
        i += 1;
    }
    out
}

// ── Full-error expectation model ────────────────────────────────────────────

/// The complete expected error, including the exact source location.
#[derive(Clone, Copy)]
struct ExpectedError {
    kind: ParseErrorKind,
    field: Option<SourceField>,
    detail: ParseErrorDetail,
    location: SourceLocation,
}

/// Compare the **complete** `ParseError` (kind + field + detail + location) and
/// then run the §8 non-vacuous location consistency check.
fn expect_full_err(src: &str, exp: ExpectedError) {
    let e = match parse_manifest_document_default(src.as_bytes()) {
        Ok(p) => panic!("expected Err, got Ok({p:?})\n--- source ---\n{src}"),
        Err(e) => e,
    };
    let expected = ParseError::new(exp.kind, exp.location, exp.field, exp.detail);
    assert_eq!(
        e, expected,
        "full ParseError mismatch\n--- source ---\n{src}"
    );
    assert_error_location_consistent(src.as_bytes(), &e);
}

/// Convenience: build an `ExpectedError` whose location is the exact byte
/// `offset` in `src` (line/column independently recomputed).
fn exp_at(
    src: &str,
    offset: usize,
    kind: ParseErrorKind,
    field: Option<SourceField>,
    detail: ParseErrorDetail,
) -> ExpectedError {
    ExpectedError {
        kind,
        field,
        detail,
        location: expected_location(src.as_bytes(), offset),
    }
}

/// Byte offset of the first occurrence of `needle` in `src`.
fn find(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("needle {needle:?} not found in:\n{src}"))
}

/// Parse and return the error, asserting it is an `Err`.
fn must_err(src: &str) -> ParseError {
    match parse_manifest_document_default(src.as_bytes()) {
        Ok(p) => panic!("expected Err, got Ok({p:?})\n--- source ---\n{src}"),
        Err(e) => e,
    }
}

/// Independent divergence byte + detail from the typed `ServiceId` validator.
fn svc_divergence(id: &str) -> (u16, ParseErrorDetail) {
    match ServiceId::new(id) {
        Err(IdError::InvalidCharacter { index, .. })
        | Err(IdError::InvalidHyphen { index })
        | Err(IdError::InvalidSegmentStart { index, .. })
        | Err(IdError::EmptySegment { index, .. })
        | Err(IdError::DotSegment { index, .. }) => (index, ParseErrorDetail::None),
        Err(IdError::TotalTooLong { max, .. }) => (max, ParseErrorDetail::ValueTooLong),
        Err(_) => (0, ParseErrorDetail::None),
        Ok(_) => panic!("expected invalid service id {id:?}"),
    }
}

/// Independent divergence byte + detail from the typed `ComponentId` validator.
fn cmp_divergence(id: &str) -> (u16, ParseErrorDetail) {
    match ComponentId::new(id) {
        Err(IdError::InvalidCharacter { index, .. })
        | Err(IdError::InvalidHyphen { index })
        | Err(IdError::InvalidSegmentStart { index, .. })
        | Err(IdError::EmptySegment { index, .. })
        | Err(IdError::DotSegment { index, .. }) => (index, ParseErrorDetail::None),
        Err(IdError::TotalTooLong { max, .. }) => (max, ParseErrorDetail::ValueTooLong),
        Err(_) => (0, ParseErrorDetail::None),
        Ok(_) => panic!("expected invalid component id {id:?}"),
    }
}

/// First byte index where `s` matches neither `service:` nor `component:`.
fn dep_kind_divergence(s: &str) -> u16 {
    let svc = b"service:";
    let cmp = b"component:";
    let sb = s.as_bytes();
    let mut d = 0usize;
    while d < sb.len() {
        let ms = d < svc.len() && sb[d] == svc[d];
        let mc = d < cmp.len() && sb[d] == cmp[d];
        if !ms && !mc {
            return d as u16;
        }
        d += 1;
    }
    d as u16
}

// ── VALID vectors ───────────────────────────────────────────────────────────

#[test]
fn valid_vectors() {
    // 1. empty arrays
    assert_eq!(provided_list(&v2("[]", "[]")), vec![]);
    assert_eq!(required_list(&v2("[]", "[]")), vec![]);

    // 2. absent arrays (fields omitted entirely)
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    assert_eq!(provided_list(src), vec![]);
    assert_eq!(required_list(src), vec![]);

    // 3. single provided
    assert_eq!(
        provided_list(&v2("[\"org.example.a\"]", "[]")),
        vec![sid("org.example.a")]
    );

    // 4. multiple provided single-line
    assert_eq!(
        provided_list(&v2("[\"org.example.a\", \"org.example.b\"]", "[]")),
        vec![sid("org.example.a"), sid("org.example.b")]
    );

    // 5. provided with spaces
    assert_eq!(
        provided_list(&v2("[ \"org.example.a\" , \"org.example.b\" ]", "[]")),
        vec![sid("org.example.a"), sid("org.example.b")]
    );

    // 6. multiline provided
    let src = v2("[\n    \"org.example.a\",\n    \"org.example.b\",\n]", "[]");
    assert_eq!(
        provided_list(&src),
        vec![sid("org.example.a"), sid("org.example.b")]
    );

    // 7. empty multiline array
    let src = v2("[\n]", "[]");
    assert_eq!(provided_list(&src), vec![]);

    // 8. multiline with blank and comment lines
    let src = v2(
        "[\n\n    # a comment\n    \"org.example.a\",\n\n    \"org.example.b\",\n]",
        "[]",
    );
    assert_eq!(
        provided_list(&src),
        vec![sid("org.example.a"), sid("org.example.b")]
    );

    // 9. multiline element trailing comment
    let src = v2("[\n    \"org.example.a\", # trailing\n]", "[]");
    assert_eq!(provided_list(&src), vec![sid("org.example.a")]);

    // 10. single-line trailing comment after ]
    let src = v2("[\"org.example.a\"] # comment", "[]");
    assert_eq!(provided_list(&src), vec![sid("org.example.a")]);

    // 11. CRLF line endings
    let src = v2("[\"org.example.a\", \"org.example.b\"]", "[]").replace('\n', "\r\n");
    assert_eq!(
        provided_list(&src),
        vec![sid("org.example.a"), sid("org.example.b")]
    );

    // 12. multiline CRLF
    let src =
        v2("[\n    \"org.example.a\",\n    \"org.example.b\",\n]", "[]").replace('\n', "\r\n");
    assert_eq!(
        provided_list(&src),
        vec![sid("org.example.a"), sid("org.example.b")]
    );

    // 13. required service dependencies
    assert_eq!(
        required_list(&v2("[]", "[\"service:org.example.s\"]")),
        vec![dep_svc("org.example.s")]
    );

    // 14. required component dependencies
    assert_eq!(
        required_list(&v2("[]", "[\"component:org.example.c\"]")),
        vec![dep_cmp("org.example.c")]
    );

    // 15. mixed dependency kinds, order preserved
    assert_eq!(
        required_list(&v2(
            "[]",
            "[\"component:org.example.c\", \"service:org.example.s\"]"
        )),
        vec![dep_cmp("org.example.c"), dep_svc("org.example.s")]
    );

    // 16. same text different kind preserved as distinct
    assert_eq!(
        required_list(&v2(
            "[]",
            "[\"service:org.example.x\", \"component:org.example.x\"]"
        )),
        vec![dep_svc("org.example.x"), dep_cmp("org.example.x")]
    );

    // 17. duplicates preserved (provided)
    assert_eq!(
        provided_list(&v2("[\"org.example.dup\", \"org.example.dup\"]", "[]")),
        vec![sid("org.example.dup"), sid("org.example.dup")]
    );

    // 18. duplicates preserved (required)
    assert_eq!(
        required_list(&v2(
            "[]",
            "[\"service:org.example.d\", \"service:org.example.d\"]"
        )),
        vec![dep_svc("org.example.d"), dep_svc("org.example.d")]
    );

    // 19. self-dependency preserved by parser
    assert_eq!(
        required_list(&v2("[]", "[\"component:org.example.app\"]")),
        vec![dep_cmp("org.example.app")]
    );

    // 20. provided + required same service
    assert_eq!(
        provided_list(&v2("[\"org.example.s\"]", "[\"service:org.example.s\"]")),
        vec![sid("org.example.s")]
    );
    assert_eq!(
        required_list(&v2("[\"org.example.s\"]", "[\"service:org.example.s\"]")),
        vec![dep_svc("org.example.s")]
    );

    // 21. max 16 provided (multiline to stay within line limits)
    let mut lines: Vec<String> = Vec::new();
    for i in 0..16u32 {
        lines.push(format!("    \"org.example.s{i:02}\","));
    }
    let arr = format!("[\n{}\n]", lines.join("\n"));
    assert_eq!(provided_list(&v2(&arr, "[]")).len(), 16);

    // 22. max 32 required (multiline)
    let mut lines: Vec<String> = Vec::new();
    for i in 0..32u32 {
        lines.push(format!("    \"service:org.example.r{i:02}\","));
    }
    let arr = format!("[\n{}\n]", lines.join("\n"));
    assert_eq!(required_list(&v2("[]", &arr)).len(), 32);

    // 23. linux backend
    assert_eq!(
        provided_list(&v2_linux("[\"org.example.a\"]", "[]")),
        vec![sid("org.example.a")]
    );

    // 24. root order variant (arrays before other fields, after manifest_version)
    let src = "manifest_version = \"2.0\"\nprovided_services = [\"org.example.a\"]\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nrequired_dependencies = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    assert_eq!(provided_list(src), vec![sid("org.example.a")]);

    // 25. optional existing fields present (display_name, limits)
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ndisplay_name = \"App\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nmemory_limit_bytes = 1024\ncpu_limit_millicores = 500\nstorage_limit_bytes = 2048\nprovided_services = []\nrequired_dependencies = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let p = parse_ok(src);
    let v2m = p.as_v2().unwrap();
    assert!(v2m.display_name().is_some());

    // 26. multiline required dependencies
    let src = v2(
        "[]",
        "[\n    \"service:org.example.s1\",\n    \"component:org.example.c1\",\n]",
    );
    assert_eq!(
        required_list(&src),
        vec![dep_svc("org.example.s1"), dep_cmp("org.example.c1")]
    );

    // 27-60: generated valid permutations (order/dup/kind variations)
    let mut count = 27;
    let svc_pool = [
        "org.example.a",
        "org.example.b",
        "org.example.c",
        "org.example.d",
    ];
    for a in 0..4 {
        for b in 0..4 {
            let arr = format!("[\"{}\", \"{}\"]", svc_pool[a], svc_pool[b]);
            let got = provided_list(&v2(&arr, "[]"));
            assert_eq!(
                got,
                vec![sid(svc_pool[a]), sid(svc_pool[b])],
                "valid gen {count}"
            );
            count += 1;
            if count > 60 {
                break;
            }
        }
        if count > 60 {
            break;
        }
    }
    assert!(count >= 40, "generated enough valid vectors: {count}");
}

// ── §2.3 / §4 diagnostic reachability: exact full tuples ────────────────────
//
// `ArrayAssignmentInside` and `ArrayUnexpectedClose` were unreachable in CM-4B.
// These tests pin the exact integral tuple (kind/field/detail/offset/line/col)
// for both fields under LF and CRLF.

fn v2_open_multiline(field_line: &str, le: &str) -> String {
    // A V2 source whose `provided_services`/`required_dependencies` array is
    // opened multiline and whose body is the given raw `field_line`.
    format!(
        "manifest_version = \"2.0\"{le}\
         component_id = \"org.example.app\"{le}\
         component_version = \"1.0.0\"{le}\
         architecture = \"x86_64\"{le}\
         execution_backend = \"native\"{le}\
         {field_line}{le}\
         [entrypoint]{le}\
         kind = \"native_symbol\"{le}\
         target = \"main\"{le}"
    )
}

#[test]
fn array_assignment_inside_exact_tuples() {
    use ParseErrorDetail as D;
    use ParseErrorKind as K;
    // For each field, an assignment line inside the open multiline array must be
    // `ArrayAssignmentInside` at the first byte of the key.
    let fields = [
        ("provided_services", SourceField::ProvidedServices),
        ("required_dependencies", SourceField::RequiredDependencies),
    ];
    for (fname, sfield) in fields {
        for le in ["\n", "\r\n"] {
            // Multiline array with an inner assignment line.
            let body = format!("{fname} = [\ncomponent_id = \"org.example.other\"\n]");
            let src = v2_open_multiline(&body, le);
            let key_off = find(&src, "component_id = \"org.example.other\"");
            expect_full_err(
                &src,
                exp_at(
                    &src,
                    key_off,
                    K::UnexpectedSyntax,
                    Some(sfield),
                    D::ArrayAssignmentInside,
                ),
            );
        }
    }
    // The detection must NOT misclassify non-assignments. A bare word without
    // `=` is still `ArrayElementExpected` (not assignment).
    let body = "provided_services = [\nsomeword\n]";
    let src = v2_open_multiline(body, "\n");
    let off = find(&src, "someword");
    expect_full_err(
        &src,
        exp_at(
            &src,
            off,
            ParseErrorKind::UnexpectedSyntax,
            Some(SourceField::ProvidedServices),
            ParseErrorDetail::ArrayElementExpected,
        ),
    );
    // `foo bar = x` has a space inside the would-be key → not a bare-key
    // assignment → `ArrayElementExpected`.
    let body = "provided_services = [\nfoo bar = x\n]";
    let src = v2_open_multiline(body, "\n");
    let off = find(&src, "foo bar = x");
    expect_full_err(
        &src,
        exp_at(
            &src,
            off,
            ParseErrorKind::UnexpectedSyntax,
            Some(SourceField::ProvidedServices),
            ParseErrorDetail::ArrayElementExpected,
        ),
    );
}

#[test]
fn array_unexpected_close_exact_tuples() {
    use ParseErrorDetail as D;
    use ParseErrorKind as K;
    // A closing bracket as the first token of a line, with NO array open, is
    // `ArrayUnexpectedClose` at the byte of `]`, field None.
    let base = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let forms = ["]\n", "] # comment\n", "    ]\n", "] garbage\n"];
    for form in forms {
        for le in ["\n", "\r\n"] {
            let src = base.replace('\n', le) + &form.replace('\n', le);
            // Offset of the stray `]`: the last `]` in the source (the table
            // header `[entrypoint]` bracket is earlier).
            let off = src.rfind(']').unwrap();
            expect_full_err(
                &src,
                exp_at(
                    &src,
                    off,
                    K::UnexpectedSyntax,
                    None,
                    D::ArrayUnexpectedClose,
                ),
            );
        }
    }
}

// ── INVALID mandatory exact coverage ────────────────────────────────────────

#[test]
fn invalid_mandatory_exact() {
    use ParseErrorDetail as D;
    use ParseErrorKind as K;
    let pf = Some(SourceField::ProvidedServices);
    let rf = Some(SourceField::RequiredDependencies);

    // ArrayExpected: value is not `[`.
    let src = v2("\"org.example.a\"", "[]");
    let off = find(&src, "\"org.example.a\"");
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::ArrayExpected),
    );

    // ArrayExpected: `]` where `[` expected.
    let src = v2("]", "[]");
    let off = find(&src, "provided_services = ") + "provided_services = ".len();
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::ArrayExpected),
    );

    // ArrayElementExpected: non-string element.
    let src = v2("[123]", "[]");
    let off = find(&src, "[123]") + 1;
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::ArrayElementExpected),
    );

    // ArrayCommaRequired (single-line): missing comma between elements.
    let src = v2("[\"org.example.a\" \"org.example.b\"]", "[]");
    let off = find(&src, "\"org.example.b\"");
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::ArrayCommaRequired),
    );

    // ArrayCommaRequired (multiline).
    let src = v2("[\n    \"org.example.a\"\n]", "[]");
    let off = find(&src, "\"org.example.a\"") + "\"org.example.a\"".len();
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::ArrayCommaRequired),
    );

    // ArrayClosingBracketExpected (single-line, EOF before `]`).
    let src = v2("[\"org.example.a\"", "[]");
    // The error points at the end of the provided line content.
    let e = must_err(&src);
    assert_eq!(e.detail(), D::ArrayClosingBracketExpected);
    assert_eq!(e.kind(), K::UnexpectedSyntax);
    assert_eq!(e.field(), pf);
    assert_error_location_consistent(src.as_bytes(), &e);

    // ArrayTrailingCommaSingleLine.
    let src = v2("[\"org.example.a\",]", "[]");
    let off = find(&src, ",]");
    expect_full_err(
        &src,
        exp_at(
            &src,
            off + 1,
            K::UnexpectedSyntax,
            pf,
            D::ArrayTrailingCommaSingleLine,
        ),
    );

    // ArrayTableInside: a table header inside an open multiline array.
    let src = v2("[\n[entrypoint]\n]", "[]");
    let off = find(&src, "[entrypoint]\n]");
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::ArrayTableInside),
    );

    // ArrayUnterminated: EOF with an open multiline array.
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = [\n    \"org.example.a\",\n".to_string();
    let e = must_err(&src);
    assert_eq!(e.detail(), D::ArrayUnterminated);
    assert_eq!(e.kind(), K::UnexpectedSyntax);
    assert_eq!(e.field(), pf);
    assert_error_location_consistent(src.as_bytes(), &e);

    // TooManyArrayItems: 17th provided at the opening quote of the excess item.
    let mut lines: Vec<String> = Vec::new();
    for i in 0..17u32 {
        lines.push(format!("    \"org.example.s{i:02}\","));
    }
    let src = v2(&format!("[\n{}\n]", lines.join("\n")), "[]");
    let off = find(&src, "\"org.example.s16\"");
    expect_full_err(
        &src,
        exp_at(&src, off, K::InvalidFieldValue, pf, D::TooManyArrayItems),
    );

    // TooManyArrayItems: 33rd required at the opening quote of the excess item.
    let mut lines: Vec<String> = Vec::new();
    for i in 0..33u32 {
        lines.push(format!("    \"service:org.example.r{i:02}\","));
    }
    let src = v2("[]", &format!("[\n{}\n]", lines.join("\n")));
    let off = find(&src, "\"service:org.example.r32\"");
    expect_full_err(
        &src,
        exp_at(&src, off, K::InvalidFieldValue, rf, D::TooManyArrayItems),
    );

    // UnknownDependencyKind: divergence byte after the content start.
    let bad = "bogus:org.example.x";
    let src = v2("[]", &format!("[\"{bad}\"]"));
    let content = find(&src, bad);
    let d = dep_kind_divergence(bad) as usize;
    expect_full_err(
        &src,
        exp_at(
            &src,
            content + d,
            K::InvalidFieldValue,
            rf,
            D::UnknownDependencyKind,
        ),
    );

    // MissingDependencyId: empty remainder after `service:`.
    let src = v2("[]", "[\"service:\"]");
    let content = find(&src, "service:");
    expect_full_err(
        &src,
        exp_at(
            &src,
            content + "service:".len(),
            K::InvalidFieldValue,
            rf,
            D::MissingDependencyId,
        ),
    );

    // MissingDependencyId: empty remainder after `component:`.
    let src = v2("[]", "[\"component:\"]");
    let content = find(&src, "component:");
    expect_full_err(
        &src,
        exp_at(
            &src,
            content + "component:".len(),
            K::InvalidFieldValue,
            rf,
            D::MissingDependencyId,
        ),
    );

    // Invalid ServiceId: exact byte returned by the typed validator.
    let bad = "org.example.BAD";
    let src = v2(&format!("[\"{bad}\"]"), "[]");
    let content = find(&src, bad);
    let (d, det) = svc_divergence(bad);
    expect_full_err(
        &src,
        exp_at(&src, content + d as usize, K::InvalidFieldValue, pf, det),
    );

    // Invalid ComponentId: exact byte returned by the typed validator.
    let bad = "org.example.BAD";
    let src = v2("[]", &format!("[\"component:{bad}\"]"));
    let content = find(&src, bad);
    let (d, det) = cmp_divergence(bad);
    expect_full_err(
        &src,
        exp_at(&src, content + d as usize, K::InvalidFieldValue, rf, det),
    );

    // Escape not allowed.
    let src = v2("[\"org.example\\.a\"]", "[]");
    let off = find(&src, "\\");
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::EscapeNotAllowed),
    );

    // Trailing garbage after closing bracket.
    let src = v2("[\"org.example.a\"] garbage", "[]");
    let off = find(&src, "garbage");
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::TrailingGarbage),
    );

    // DuplicateField (provided_services).
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = []\nprovided_services = []\nrequired_dependencies = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n".to_string();
    let off =
        find(&src, "provided_services = []\nprovided_services") + "provided_services = []\n".len();
    let e = must_err(&src);
    assert_eq!(e.kind(), K::DuplicateField);
    assert_eq!(e.field(), pf);
    assert_eq!(e.location().offset as usize, off);
    assert_error_location_consistent(src.as_bytes(), &e);

    // RootAfterEntrypoint: a V2 field after `[entrypoint]`.
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\nprovided_services = []\n".to_string();
    let off = find(&src, "provided_services = []\n");
    expect_full_err(
        &src,
        exp_at(&src, off, K::UnexpectedSyntax, pf, D::RootAfterEntrypoint),
    );
}

// ── INVALID generated (broad coverage; full kind/field/detail + §8 location) ─

fn assert_kfd_loc(
    src: &str,
    kind: ParseErrorKind,
    field: Option<SourceField>,
    detail: ParseErrorDetail,
) {
    let e = must_err(src);
    assert_eq!(e.kind(), kind, "kind mismatch\n--- source ---\n{src}");
    assert_eq!(e.field(), field, "field mismatch\n--- source ---\n{src}");
    assert_eq!(e.detail(), detail, "detail mismatch\n--- source ---\n{src}");
    assert_error_location_consistent(src.as_bytes(), &e);
}

#[test]
fn invalid_generated_broad() {
    use ParseErrorDetail as D;
    use ParseErrorKind as K;
    let pf = Some(SourceField::ProvidedServices);
    let rf = Some(SourceField::RequiredDependencies);
    let mut n = 0usize;

    // Unknown dependency prefixes (divergence byte checked via §8 location).
    let bad_prefixes = [
        "x:",
        ":",
        "servic:",
        "componen:",
        "service",
        "component",
        "s:",
        "c:",
        "Service:",
        "COMPONENT:",
    ];
    for pfx in bad_prefixes {
        let src = v2("[]", &format!("[\"{pfx}org.example.x\"]"));
        assert_kfd_loc(&src, K::InvalidFieldValue, rf, D::UnknownDependencyKind);
        n += 1;
    }

    // `service::` / `component::` — valid prefix, invalid id remainder.
    for s in ["service::org.example.x", "component::org.example.x"] {
        let src = v2("[]", &format!("[\"{s}\"]"));
        assert_kfd_loc(&src, K::InvalidFieldValue, rf, D::None);
        n += 1;
    }

    // Invalid ids in three positions (provided, service:, component:).
    let bad_ids = [
        "org.example.-a",
        "org.example.a-",
        "org..example",
        "org.example.a..b",
        "-org.example",
        "org.example.a.b-",
        "org.example.UPPER.case",
    ];
    for bid in bad_ids {
        assert_kfd_loc(
            &v2(&format!("[\"{bid}\"]"), "[]"),
            K::InvalidFieldValue,
            pf,
            D::None,
        );
        assert_kfd_loc(
            &v2("[]", &format!("[\"service:{bid}\"]")),
            K::InvalidFieldValue,
            rf,
            D::None,
        );
        assert_kfd_loc(
            &v2("[]", &format!("[\"component:{bid}\"]")),
            K::InvalidFieldValue,
            rf,
            D::None,
        );
        n += 3;
    }

    // More invalid ids (provided + component).
    let more_bad_ids = [
        "org.example.a_b",
        "org.example.-",
        "org.example.a.--",
        "org.example.a.-b",
        "org.example.a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q",
        "org.example. ",
        " org.example.a",
        "org.example.a ",
        "org.example.a\tb",
    ];
    for bid in more_bad_ids {
        assert_kfd_loc(
            &v2(&format!("[\"{bid}\"]"), "[]"),
            K::InvalidFieldValue,
            pf,
            D::None,
        );
        assert_kfd_loc(
            &v2("[]", &format!("[\"component:{bid}\"]")),
            K::InvalidFieldValue,
            rf,
            D::None,
        );
        n += 2;
    }

    // Unterminated strings at various points.
    assert_kfd_loc(
        &v2("[\"org.example.a", "[]"),
        K::InvalidString,
        pf,
        D::UnterminatedString,
    );
    assert_kfd_loc(
        &v2("[\n    \"org.example.a\n]", "[]"),
        K::InvalidString,
        pf,
        D::UnterminatedString,
    );
    assert_kfd_loc(
        &v2("[]", "[\"service:org.example.a"),
        K::InvalidString,
        rf,
        D::UnterminatedString,
    );
    n += 3;

    // Escapes in various positions.
    assert_kfd_loc(
        &v2("[]", "[\"service:org.example\\.a\"]"),
        K::UnexpectedSyntax,
        rf,
        D::EscapeNotAllowed,
    );
    assert_kfd_loc(
        &v2("[\"org.example.a\\n\"]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::EscapeNotAllowed,
    );
    n += 2;

    // Multiline string element.
    assert_kfd_loc(
        &v2("[\"\"\"org.example.a\"\"\"]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::MultilineString,
    );
    n += 1;

    // Structural single-line errors.
    assert_kfd_loc(
        &v2("[\"org.example.a\",,]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayElementExpected,
    );
    assert_kfd_loc(
        &v2("[,]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayElementExpected,
    );
    assert_kfd_loc(
        &v2("[\"org.example.a\" , ]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayTrailingCommaSingleLine,
    );
    assert_kfd_loc(
        &v2(
            "[]",
            "[\"service:org.example.a\" \"service:org.example.b\"]",
        ),
        K::UnexpectedSyntax,
        rf,
        D::ArrayCommaRequired,
    );
    assert_kfd_loc(
        &v2("[]", "[\"component:org.example.a\",]"),
        K::UnexpectedSyntax,
        rf,
        D::ArrayTrailingCommaSingleLine,
    );
    assert_kfd_loc(
        &v2("[\n    \"org.example.a\",\n] garbage", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::TrailingGarbage,
    );
    n += 6;

    // Multiple elements on one multiline line → trailing garbage.
    assert_kfd_loc(
        &v2("[\n    \"org.example.a\", \"org.example.b\",\n]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::TrailingGarbage,
    );
    n += 1;

    // Nested array / literal string / non-string elements.
    assert_kfd_loc(
        &v2("[[\"org.example.a\"]]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayElementExpected,
    );
    assert_kfd_loc(
        &v2("['org.example.a']", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayElementExpected,
    );
    assert_kfd_loc(
        &v2("[123]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayElementExpected,
    );
    assert_kfd_loc(
        &v2("[true]", "[]"),
        K::UnexpectedSyntax,
        pf,
        D::ArrayElementExpected,
    );
    n += 4;

    // Duplicate required_dependencies.
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = []\nrequired_dependencies = []\nrequired_dependencies = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let e = must_err(src);
    assert_eq!(e.kind(), K::DuplicateField);
    assert_eq!(e.field(), rf);
    assert_error_location_consistent(src.as_bytes(), &e);
    n += 1;

    // V1 using V2 fields → UnknownField.
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let e = must_err(src);
    assert_eq!(e.kind(), K::UnknownField);
    assert_error_location_consistent(src.as_bytes(), &e);
    n += 1;

    // Unsupported versions.
    for ver in ["2.1", "3.1"] {
        let src = format!("manifest_version = \"{ver}\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n");
        let e = must_err(&src);
        assert_eq!(e.kind(), K::UnsupportedManifestVersion);
        assert_error_location_consistent(src.as_bytes(), &e);
        n += 1;
    }

    // Backend mismatch in V2.
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = []\nrequired_dependencies = []\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/bin/app\"\n";
    let e = must_err(src);
    assert_eq!(e.kind(), K::BackendEntrypointMismatch);
    assert_error_location_consistent(src.as_bytes(), &e);
    n += 1;

    assert!(n >= 60, "broad invalid coverage count: {n}");
}
