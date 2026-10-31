//! Independent location consistency checks (does not call parser internals).

use crate::component_manifest_parse::{ParseError, ParseErrorKind, SourceLocation};

/// `offset <= input.len()`, line ≥ 1, column ≥ 1.
pub fn location_in_bounds(loc: SourceLocation, input_len: usize) -> bool {
    (loc.offset as usize) <= input_len && loc.line >= 1 && loc.column >= 1
}

/// Whether full line/column consistency against `input` is contractually required.
///
/// Returns `false` only when the error is a size/limit diagnostic that intentionally
/// points at offset 0 without walking the input (so line/column are synthetic).
pub fn location_consistency_applicable(input: &[u8], error: &ParseError) -> bool {
    let _ = input;
    !matches!(
        error.kind(),
        ParseErrorKind::InputTooLarge | ParseErrorKind::InvalidLimits
    )
}

/// Verify declared line/column are consistent with scanning `input` under LF/CRLF only.
///
/// Bare CR does **not** advance the line (matches parser profile).
pub fn location_consistent_with_input(input: &[u8], loc: SourceLocation) -> bool {
    if !location_in_bounds(loc, input.len()) {
        return false;
    }
    if loc.offset as usize == input.len() {
        let (line, col) = eof_line_col(input);
        return loc.line == line && loc.column == col;
    }
    let mut line: u32 = 1;
    let mut line_start: usize = 0;
    let mut i = 0usize;
    let target = loc.offset as usize;
    while i < input.len() {
        if i == target {
            let col = (i - line_start) as u16 + 1;
            return loc.line == line && loc.column == col;
        }
        if input[i] == b'\n' {
            line = line.saturating_add(1);
            i += 1;
            line_start = i;
            continue;
        }
        if input[i] == b'\r' && i + 1 < input.len() && input[i + 1] == b'\n' {
            line = line.saturating_add(1);
            i += 2;
            line_start = i;
            continue;
        }
        i += 1;
    }
    false
}

fn eof_line_col(input: &[u8]) -> (u32, u16) {
    if input.is_empty() {
        return (1, 1);
    }
    let mut line: u32 = 1;
    let mut line_start: usize = 0;
    let mut i = 0usize;
    while i < input.len() {
        if input[i] == b'\n' {
            line = line.saturating_add(1);
            i += 1;
            line_start = i;
            continue;
        }
        if input[i] == b'\r' && i + 1 < input.len() && input[i + 1] == b'\n' {
            line = line.saturating_add(1);
            i += 2;
            line_start = i;
            continue;
        }
        i += 1;
    }
    let col = (input.len() - line_start) as u16 + 1;
    (line, col)
}

/// Field/kind invariants on parse errors.
pub fn error_field_invariants(error: &ParseError) -> bool {
    if error.kind() == ParseErrorKind::UnknownField && error.field().is_some() {
        return false;
    }
    if error.field().is_some() && error.kind() == ParseErrorKind::UnknownField {
        return false;
    }
    true
}

/// Campaign assertion helper for all error invariants.
pub fn assert_error_invariants(input: &[u8], error: &ParseError, ctx: &str) {
    assert!(
        location_in_bounds(error.location(), input.len()),
        "{ctx}: location out of bounds {:?}",
        error.location()
    );
    assert!(
        error_field_invariants(error),
        "{ctx}: field/kind invariant violated kind={:?} field={:?}",
        error.kind(),
        error.field()
    );
    if location_consistency_applicable(input, error) {
        assert!(
            location_consistent_with_input(input, error.location()),
            "{ctx}: location inconsistent with input loc={:?} kind={:?}",
            error.location(),
            error.kind()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component_manifest_parse::SourceLocation;

    #[test]
    fn mid_line_ok() {
        let input = b"abc\ndef";
        let loc = SourceLocation::new(5, 2, 2);
        assert!(location_consistent_with_input(input, loc));
    }

    #[test]
    fn input_too_large_skips_consistency() {
        let e = crate::component_manifest_parse::ParseError::simple(
            ParseErrorKind::InputTooLarge,
            SourceLocation::new(0, 1, 1),
            None,
        );
        assert!(!location_consistency_applicable(b"xxx", &e));
    }
}
