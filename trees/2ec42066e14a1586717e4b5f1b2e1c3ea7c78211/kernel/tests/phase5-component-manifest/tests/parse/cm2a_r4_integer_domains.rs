//! CM-2A-R4: destination-width integer domains and display detail classes.

use crate::component_manifest_parse::{
    parse_manifest_default, ParseError, ParseErrorDetail, ParseErrorKind, SourceField,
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

/// Shared prefix through native backend (5 statements, LF lines).
const PREFIX: &str = "manifest_version = \"1.0\"\n\
component_id = \"org.example.a\"\n\
component_version = \"1.0.0\"\n\
architecture = \"x86_64\"\n\
execution_backend = \"native\"\n";

const SUFFIX: &str = "[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";

fn with_cpu(digits: &str) -> String {
    format!("{PREFIX}cpu_limit_millicores = {digits}\n{SUFFIX}")
}

fn with_mem(digits: &str) -> String {
    format!("{PREFIX}memory_limit_bytes = {digits}\n{SUFFIX}")
}

fn with_stor(digits: &str) -> String {
    format!("{PREFIX}storage_limit_bytes = {digits}\n{SUFFIX}")
}

/// Local digit index → global location for PREFIX + `field = ` line.
fn cpu_digit_loc(local: u16) -> (u32, u32, u16) {
    // PREFIX is 5 lines; CPU line starts at offset len(PREFIX).
    // "cpu_limit_millicores = " is 23 bytes (0-based cols 0..22, digits at col 23).
    let line_start = PREFIX.len() as u32;
    let digit0_rel = 23u16;
    let col = digit0_rel + 1 + local; // 1-based column
    let off = line_start + digit0_rel as u32 + local as u32;
    (off, 6, col)
}

fn mem_digit_loc(local: u16) -> (u32, u32, u16) {
    // "memory_limit_bytes = " is 21 bytes
    let line_start = PREFIX.len() as u32;
    let digit0_rel = 21u16;
    let col = digit0_rel + 1 + local;
    let off = line_start + digit0_rel as u32 + local as u32;
    (off, 6, col)
}

fn stor_digit_loc(local: u16) -> (u32, u32, u16) {
    // "storage_limit_bytes = " is 22 bytes
    let line_start = PREFIX.len() as u32;
    let digit0_rel = 22u16;
    let col = digit0_rel + 1 + local;
    let off = line_start + digit0_rel as u32 + local as u32;
    (off, 6, col)
}

#[test]
fn cpu_u32_max_accepted() {
    let src = with_cpu("4294967295");
    parse_manifest_default(src.as_bytes()).expect("u32::MAX millicores");
}

#[test]
fn cpu_u32_max_plus_one_overflow_local_9() {
    let src = with_cpu("4294967296");
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    let (off, line, col) = cpu_digit_loc(9);
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::None,
        off,
        line,
        col,
    );
}

#[test]
fn cpu_u64_max_overflow_u32_local_10() {
    // 18446744073709551615 — first u32 overflow at local index 10
    let src = with_cpu("18446744073709551615");
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    let (off, line, col) = cpu_digit_loc(10);
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::None,
        off,
        line,
        col,
    );
}

#[test]
fn cpu_u64_max_plus_one_overflow_u32_local_10() {
    // Previously failed at u64 accumulate index 19; must be u32 index 10.
    let src = with_cpu("18446744073709551616");
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    let (off, line, col) = cpu_digit_loc(10);
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::None,
        off,
        line,
        col,
    );
}

#[test]
fn cpu_forty_nines_overflow_u32_local_9() {
    let nines = "9".repeat(40);
    let src = with_cpu(&nines);
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    let (off, line, col) = cpu_digit_loc(9);
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::CpuLimitMillicores),
        ParseErrorDetail::None,
        off,
        line,
        col,
    );
}

#[test]
fn memory_u64_max_accepted() {
    let src = with_mem("18446744073709551615");
    parse_manifest_default(src.as_bytes()).expect("u64::MAX memory");
}

#[test]
fn memory_u64_max_plus_one_local_19() {
    let src = with_mem("18446744073709551616");
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    let (off, line, col) = mem_digit_loc(19);
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::MemoryLimitBytes),
        ParseErrorDetail::None,
        off,
        line,
        col,
    );
}

#[test]
fn storage_u64_max_accepted() {
    let src = with_stor("18446744073709551615");
    parse_manifest_default(src.as_bytes()).expect("u64::MAX storage");
}

#[test]
fn storage_u64_max_plus_one_local_19() {
    let src = with_stor("18446744073709551616");
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    let (off, line, col) = stor_digit_loc(19);
    assert_error(
        err,
        ParseErrorKind::IntegerOverflow,
        Some(SourceField::StorageLimitBytes),
        ParseErrorDetail::None,
        off,
        line,
        col,
    );
}

#[test]
fn huge_integer_bounded_no_panic() {
    // 200 digits: well under line limit, well above u32/u64 width.
    let huge = "9".repeat(200);
    let src = with_cpu(&huge);
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::IntegerOverflow);
    assert_eq!(err.field(), Some(SourceField::CpuLimitMillicores));
    // Still reports local index 9 for u32 overflow among leading nines.
    let (off, line, col) = cpu_digit_loc(9);
    assert_eq!(err.location().offset, off);
    assert_eq!(err.location().line, line);
    assert_eq!(err.location().column, col);
}

#[test]
fn cpu_overflow_with_tabs_crlf_prior_lines() {
    // Relative digit index unchanged under tabs/CRLF/comments.
    let src = "manifest_version = \"1.0\"\r\n\
# pad\r\n\
component_id\t=\t\"org.example.a\"\r\n\
component_version = \"1.0.0\"\r\n\
architecture = \"x86_64\"\r\n\
execution_backend = \"native\"\r\n\
cpu_limit_millicores\t=\t4294967296\r\n\
[entrypoint]\r\n\
kind = \"native_symbol\"\r\n\
target = \"main\"\r\n";
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::IntegerOverflow);
    assert_eq!(err.field(), Some(SourceField::CpuLimitMillicores));
    assert_eq!(err.detail(), ParseErrorDetail::None);
    // Line with CPU is line 7 (1-based); digit local 9 after "cpu_limit_millicores\t=\t"
    // name 20 + tab 1 + = 1 + tab 1 = 23 same as spaces version.
    assert_eq!(err.location().line, 7);
    // column = 23 + 1 + 9 = 33
    assert_eq!(err.location().column, 33);
    // offset: compute from source
    let needle = b"4294967296";
    let pos = src
        .as_bytes()
        .windows(10)
        .position(|w| w == needle)
        .unwrap() as u32;
    assert_eq!(err.location().offset, pos + 9);
}

#[test]
fn zero_cpu_is_invalid_field_not_overflow() {
    let src = with_cpu("0");
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::InvalidFieldValue);
    assert_eq!(err.field(), Some(SourceField::CpuLimitMillicores));
}
