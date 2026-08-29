//! CM-2A-R3: exact diagnostic tuples (kind, field, detail, offset, line, column).

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_default, ParseError, ParseErrorDetail, ParseErrorKind,
    ParseLimits, SourceField,
};

fn assert_error(
    err: ParseError,
    kind: ParseErrorKind,
    field: Option<SourceField>,
    detail: ParseErrorDetail,
    offset: u32,
    line: u32,
    column: u16,
) {
    assert_eq!(err.kind(), kind, "kind");
    assert_eq!(err.field(), field, "field");
    assert_eq!(err.detail(), detail, "detail");
    assert_eq!(err.location().offset, offset, "offset");
    assert_eq!(err.location().line, line, "line");
    assert_eq!(err.location().column, column, "column");
}

// --- Original 19 (now full tuples) ---

#[test]
fn invalid_id_after_spaces() {
    // Line2: component_id =   "Org.x"
    // content 'O' at local index 18 → global 25+18=43
    let src = b"manifest_version = \"1.0\"\ncomponent_id =   \"Org.x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        43,
        2,
        19,
    );
}

#[test]
fn component_version_invalid_char() {
    // 'x' in 1.2.x at content index after quote
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.2.x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::ComponentVersion),
        ParseErrorDetail::None,
        81,
        3,
        26,
    );
}

#[test]
fn display_bidi_after_unicode() {
    // "café" + U+202E; bidi at content byte after multibyte é
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"caf\u{00e9}\u{202e}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::DisplayName),
        ParseErrorDetail::DisplayForbiddenCodePoint,
        77,
        3,
        22,
    );
}

#[test]
fn integer_underscore_field() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncpu_limit_millicores = 1_000\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidInteger,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::NonDecimalInteger,
        161,
        6,
        25,
    );
}

#[test]
fn integer_overflow_field() {
    // u64 overflow on digit that exceeds u64
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nmemory_limit_bytes = 18446744073709551616\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::MemoryLimitBytes),
        ParseErrorDetail::None,
        177,
        6,
        41,
    );
}

#[test]
fn string_escape_field() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.\\n\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::ComponentId),
        ParseErrorDetail::EscapeNotAllowed,
        53,
        2,
        29,
    );
}

#[test]
fn duplicate_key_second_location() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.one\"\ncomponent_id = \"org.example.two\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::DuplicateField,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        58,
        3,
        1,
    );
}

#[test]
fn table_redefined_second_header() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n[entrypoint]\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::TableRedefined,
        Some(SourceField::EntrypointTable),
        ParseErrorDetail::None,
        189,
        9,
        1,
    );
}

#[test]
fn bare_cr_location() {
    let src = b"manifest_version = \"1.0\"\rcomponent_id = \"org.example.a\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidLineEnding,
        None,
        ParseErrorDetail::None,
        24,
        1,
        25,
    );
}

#[test]
fn missing_field_eof_no_newline() {
    let src = b"manifest_version = \"1.0\"";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::MissingField,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        24,
        1,
        25,
    );
}

#[test]
fn missing_field_eof_with_newline() {
    let src = b"manifest_version = \"1.0\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::MissingField,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        25,
        2,
        1,
    );
}

#[test]
fn line_too_long_points_at_overflow_byte() {
    let limits = ParseLimits::new(4096, 20, 16).unwrap();
    let src = b"manifest_version = \"12345678901234567890\"\n";
    let err = parse_manifest(src, limits).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::LineTooLong,
        None,
        ParseErrorDetail::None,
        20,
        1,
        21,
    );
}

#[test]
fn too_many_statements_points_at_overflow_stmt() {
    let limits = ParseLimits::new(4096, 512, 2).unwrap();
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\n";
    let err = parse_manifest(src, limits).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::TooManyStatements,
        None,
        ParseErrorDetail::None,
        56,
        3,
        1,
    );
}

#[test]
fn backend_mismatch_on_kind_location() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/usr/bin/x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::BackendEntrypointMismatch,
        Some(SourceField::EntrypointKind),
        ParseErrorDetail::None,
        150,
        7,
        1,
    );
}

#[test]
fn empty_target_is_invalid_not_missing() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        183,
        8,
        11,
    );
}

#[test]
fn absent_target_is_missing() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::MissingField,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        173,
        8,
        1,
    );
}

#[test]
fn linux_double_slash_byte() {
    // content `/usr//bin/x` — empty segment at second `/` (index 5 in path)
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/usr//bin/x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        196,
        8,
        16,
    );
}

#[test]
fn invalid_utf8_after_crlf() {
    let mut v = b"manifest_version = \"1.0\"\r\n".to_vec();
    v.push(0xff);
    let err = parse_manifest_default(&v).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidUtf8,
        None,
        ParseErrorDetail::None,
        26,
        2,
        1,
    );
}

#[test]
fn array_value_has_field() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = [\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::ComponentId),
        ParseErrorDetail::Array,
        40,
        2,
        16,
    );
}

// --- R3 additions (≥20) ---

#[test]
fn native_symbol_invalid_char() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"bad!\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        186,
        8,
        14,
    );
}

#[test]
fn native_symbol_oversized() {
    let mut s = String::from(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"",
    );
    s.push_str(&"a".repeat(65));
    s.push_str("\"\n");
    let err = parse_manifest_default(s.as_bytes()).unwrap_err();
    // First byte past max 64 is local index 64 → content start 183 + 64 = 247
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::ValueTooLong,
        183 + 64,
        8,
        11 + 64,
    );
}

#[test]
fn linux_relative_path() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"usr/bin/x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        191,
        8,
        11,
    );
}

#[test]
fn linux_backslash_escape() {
    // Profile forbids escapes; `\` is EscapeNotAllowed before path validation.
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/usr\\bin/x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::EscapeNotAllowed,
        195,
        8,
        15,
    );
}

#[test]
fn linux_trailing_slash() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/usr/bin/\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        199,
        8,
        19,
    );
}

#[test]
fn linux_dot_segment() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/usr/./bin\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        196,
        8,
        16,
    );
}

#[test]
fn linux_dotdot_segment() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/usr/../bin\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::EntrypointTarget),
        ParseErrorDetail::None,
        196,
        8,
        16,
    );
}

#[test]
fn display_u0085() {
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"x\u{0085}y\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::DisplayName),
        ParseErrorDetail::DisplayLineBreak,
        73,
        3,
        18,
    );
}

#[test]
fn display_u2028() {
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"x\u{2028}y\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::DisplayName),
        ParseErrorDetail::DisplayLineBreak,
        73,
        3,
        18,
    );
}

#[test]
fn display_u2029() {
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"x\u{2029}y\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::DisplayName),
        ParseErrorDetail::DisplayLineBreak,
        73,
        3,
        18,
    );
}

#[test]
fn display_nul_ascii_control_detail() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"a\x00b\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::InvalidFieldValue);
    assert_eq!(err.field(), Some(SourceField::DisplayName));
    assert_eq!(err.detail(), ParseErrorDetail::DisplayAsciiControl);
    assert_eq!(err.location().line, 3);
}

#[test]
fn display_del_ascii_control_detail() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"a\x7fb\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::InvalidFieldValue);
    assert_eq!(err.field(), Some(SourceField::DisplayName));
    assert_eq!(err.detail(), ParseErrorDetail::DisplayAsciiControl);
    assert_eq!(err.location().line, 3);
}

#[test]
fn display_u2066_bidi_detail() {
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"x\u{2066}y\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::DisplayName),
        ParseErrorDetail::DisplayForbiddenCodePoint,
        73,
        3,
        18,
    );
}

#[test]
fn unknown_root_field() {
    let src = b"manifest_version = \"1.0\"\nunknown = \"x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnknownField,
        None,
        ParseErrorDetail::None,
        25,
        2,
        1,
    );
}

#[test]
fn unknown_entrypoint_field() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nunknown = \"x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnknownField,
        None,
        ParseErrorDetail::None,
        150,
        7,
        1,
    );
}

#[test]
fn unknown_entrypoint_array_precedence() {
    // Unknown field before value parse → not Array.
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nunknown = [\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnknownField,
        None,
        ParseErrorDetail::None,
        150,
        7,
        1,
    );
}

#[test]
fn root_field_after_entrypoint() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ncomponent_id = [\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::ComponentId),
        ParseErrorDetail::RootAfterEntrypoint,
        173,
        8,
        1,
    );
}

#[test]
fn quoted_key_with_dot() {
    let src = b"manifest_version = \"1.0\"\n\"component.id\" = \"x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        None,
        ParseErrorDetail::QuotedKey,
        25,
        2,
        1,
    );
}

#[test]
fn bare_dotted_key() {
    let src = b"manifest_version = \"1.0\"\ncomponent.id = \"x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        None,
        ParseErrorDetail::DottedKey,
        34,
        2,
        10,
    );
}

#[test]
fn unknown_table_foo() {
    let src = b"manifest_version = \"1.0\"\n[foo]\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::EntrypointTable),
        ParseErrorDetail::UnknownTable,
        26,
        2,
        2,
    );
}

#[test]
fn unknown_table_entrypoinx() {
    let src = b"manifest_version = \"1.0\"\n[entrypoinx]\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::EntrypointTable),
        ParseErrorDetail::UnknownTable,
        35,
        2,
        11,
    );
}

#[test]
fn unknown_table_entrypointx() {
    let src = b"manifest_version = \"1.0\"\n[entrypointx]\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::EntrypointTable),
        ParseErrorDetail::UnknownTable,
        36,
        2,
        12,
    );
}

#[test]
fn unknown_table_entrypoint_extra() {
    let src = b"manifest_version = \"1.0\"\n[entrypoint.extra]\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::EntrypointTable),
        ParseErrorDetail::UnknownTable,
        36,
        2,
        12,
    );
}

#[test]
fn unknown_table_entrypoin_prefix() {
    // Prefix of "entrypoint" → point at `]`
    let src = b"manifest_version = \"1.0\"\n[entrypoin]\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::UnexpectedSyntax,
        Some(SourceField::EntrypointTable),
        ParseErrorDetail::UnknownTable,
        35,
        2,
        11,
    );
}

#[test]
fn cpu_u32_overflow_last_digit() {
    // 4294967296 — first u32 overflow digit is index 9 (final '6')
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncpu_limit_millicores = 4294967296\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::None,
        169,
        6,
        33,
    );
}

#[test]
fn cpu_u32_max_accepted() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncpu_limit_millicores = 4294967295\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    parse_manifest_default(src).expect("u32::MAX millicores accepted");
}

#[test]
fn cpu_u32_overflow_nines() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncpu_limit_millicores = 9999999999\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::None,
        169,
        6,
        33,
    );
}

#[test]
fn source_oversized() {
    let limits = ParseLimits::new(64, 512, 16).unwrap();
    let src = vec![b'x'; 65];
    let err = parse_manifest(&src, limits).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InputTooLarge,
        None,
        ParseErrorDetail::None,
        0,
        1,
        1,
    );
}

#[test]
fn invalid_utf8_after_unicode() {
    let mut u = b"manifest_version = \"1.0\"\n".to_vec();
    u.extend_from_slice(b"component_id = \"caf");
    u.push(0xc3);
    u.push(0xa9); // é
    u.push(0xff);
    let err = parse_manifest_default(&u).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidUtf8,
        None,
        ParseErrorDetail::None,
        46,
        2,
        22,
    );
}

#[test]
fn missing_field_eof_crlf() {
    let src = b"manifest_version = \"1.0\"\r\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::MissingField,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        26,
        2,
        1,
    );
}

#[test]
fn invalid_id_with_tabs() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id\t=\t\"Org.x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        41,
        2,
        17,
    );
}

#[test]
fn invalid_id_with_indent() {
    let src = b"manifest_version = \"1.0\"\n  component_id = \"Org.x\"\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        43,
        2,
        19,
    );
}

#[test]
fn invalid_id_after_comment_crlf() {
    let src = b"manifest_version = \"1.0\"\r\n# c\r\ncomponent_id =   \"Org.x\"\r\n";
    let err = parse_manifest_default(src).unwrap_err();
    assert_error(
        err,
        ParseErrorKind::InvalidFieldValue,
        Some(SourceField::ComponentId),
        ParseErrorDetail::None,
        49,
        3,
        19,
    );
}
