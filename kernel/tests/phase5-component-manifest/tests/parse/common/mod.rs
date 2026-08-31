//! Shared test-only helpers for CM-4B parse integration tests.
//!
//! Lives under `tests/common/` so Cargo does NOT compile it as a test binary.
//! Provides a configurable V2 source emitter for equivalence/parity campaigns.

#![allow(dead_code)]

/// Line ending style for emission.
#[derive(Clone, Copy)]
pub enum LE {
    Lf,
    Crlf,
}

/// Array layout style.
#[derive(Clone, Copy)]
pub enum ArrayStyle {
    /// `[]`
    Empty,
    /// `["a", "b"]`
    SingleLine,
    /// one element per line, comma-terminated, `]` alone
    MultiLine,
}

/// Formatting variant selector for V2 emission.
#[derive(Clone, Copy)]
pub struct V2Variant {
    pub le: LE,
    pub array_style: ArrayStyle,
    pub header_comment: bool,
    pub blank_lines: bool,
    pub comment_lines: bool,
    pub element_trailing_comment: bool,
    pub array_trailing_comment: bool,
    pub spaces_around: bool,
    pub reverse_root: bool,
    pub final_newline: bool,
}

impl V2Variant {
    pub fn nl(&self) -> &'static str {
        match self.le {
            LE::Lf => "\n",
            LE::Crlf => "\r\n",
        }
    }
}

/// The 12 transformation classes used by the source-spelling campaign.
pub fn variant_classes() -> [V2Variant; 12] {
    let base = V2Variant {
        le: LE::Lf,
        array_style: ArrayStyle::SingleLine,
        header_comment: false,
        blank_lines: false,
        comment_lines: false,
        element_trailing_comment: false,
        array_trailing_comment: false,
        spaces_around: true,
        reverse_root: false,
        final_newline: true,
    };
    [
        base,
        V2Variant {
            le: LE::Crlf,
            ..base
        },
        V2Variant {
            spaces_around: false,
            ..base
        },
        V2Variant {
            header_comment: true,
            ..base
        },
        V2Variant {
            blank_lines: true,
            ..base
        },
        V2Variant {
            comment_lines: true,
            ..base
        },
        V2Variant {
            reverse_root: true,
            ..base
        },
        V2Variant {
            array_style: ArrayStyle::MultiLine,
            ..base
        },
        V2Variant {
            final_newline: false,
            ..base
        },
        V2Variant {
            element_trailing_comment: true,
            array_style: ArrayStyle::MultiLine,
            ..base
        },
        V2Variant {
            array_trailing_comment: true,
            ..base
        },
        V2Variant {
            le: LE::Crlf,
            array_style: ArrayStyle::MultiLine,
            comment_lines: true,
            blank_lines: true,
            ..base
        },
    ]
}

fn render_array(items: &[String], v: &V2Variant) -> String {
    let nl = v.nl();
    if items.is_empty() {
        return match v.array_style {
            ArrayStyle::MultiLine => format!("[{nl}]"),
            _ => "[]".to_string(),
        };
    }
    match v.array_style {
        ArrayStyle::Empty => "[]".to_string(),
        ArrayStyle::SingleLine => {
            let sep = if v.spaces_around { ", " } else { "," };
            let inner = items.join(sep);
            let mut s = if v.spaces_around {
                format!("[ {inner} ]")
            } else {
                format!("[{inner}]")
            };
            if v.array_trailing_comment {
                s.push_str(" # trailing");
            }
            s
        }
        ArrayStyle::MultiLine => {
            let mut s = String::from("[");
            s.push_str(nl);
            if v.comment_lines {
                s.push_str("    # a comment line");
                s.push_str(nl);
            }
            if v.blank_lines {
                s.push_str(nl);
            }
            for it in items {
                s.push_str("    ");
                s.push_str(it);
                s.push(',');
                if v.element_trailing_comment {
                    s.push_str(" # trailing");
                }
                s.push_str(nl);
                if v.blank_lines {
                    s.push_str(nl);
                }
            }
            s.push(']');
            s
        }
    }
}

/// Emit a full V2 source for the given provided/required item lists (already
/// quoted/prefixed strings) under a formatting variant.
pub fn emit_v2(provided: &[String], required: &[String], v: &V2Variant) -> String {
    let nl = v.nl();
    let mut root: Vec<String> = Vec::new();
    if v.header_comment {
        root.push("# header comment".to_string());
    }
    root.push("manifest_version = \"2.0\"".to_string());
    if v.comment_lines {
        root.push("# comment after mv".to_string());
    }
    if v.blank_lines {
        root.push(String::new());
    }
    let parr = render_array(provided, v);
    let rarr = render_array(required, v);
    let mut fields: Vec<String> = vec![
        "component_id = \"org.example.app\"".to_string(),
        "component_version = \"1.0.0\"".to_string(),
        "architecture = \"x86_64\"".to_string(),
        "execution_backend = \"native\"".to_string(),
        format!("provided_services = {parr}"),
        format!("required_dependencies = {rarr}"),
    ];
    if v.reverse_root {
        fields.reverse();
    }
    root.extend(fields);
    root.push("[entrypoint]".to_string());
    root.push("kind = \"native_symbol\"".to_string());
    root.push("target = \"main\"".to_string());
    let mut s = root.join(nl);
    if v.final_newline {
        s.push_str(nl);
    }
    s
}

// ── CM-4B-R1 §8: non-vacuous location invariants ────────────────────────────

use crate::component_manifest_parse::{ParseError, ParseErrorDetail, SourceField, SourceLocation};

/// Recompute `(line, column)` for an absolute byte `offset`, independently of
/// the parser. Lines split on `\n`; a `\r` is an ordinary in-line byte (byte
/// column counts it), which matches the parser for both LF and CRLF input.
/// `offset == input.len()` is the EOF contract.
pub fn recompute_line_col(input: &[u8], offset: usize) -> (u32, u16) {
    let off = offset.min(input.len());
    let mut line = 1u32;
    let mut line_start = 0usize;
    let mut i = 0usize;
    while i < off {
        if input[i] == b'\n' {
            line += 1;
            line_start = i + 1;
        }
        i += 1;
    }
    let column = (off - line_start) as u16 + 1;
    (line, column)
}

/// Build the exact [`SourceLocation`] expected for a byte `offset` in `input`.
pub fn expected_location(input: &[u8], offset: usize) -> SourceLocation {
    let off = offset.min(input.len());
    let (line, column) = recompute_line_col(input, off);
    SourceLocation::new(off as u32, line, column)
}

/// Assert that a parse error's location is fully consistent with `input` —
/// not merely `line >= 1 && column >= 1`.
///
/// Delegates the established bounds + field/kind + line/column-recompute
/// invariants to the shared `component-manifest-test-support` checker, which is
/// LF/CRLF/EOF aware, verifies the first-byte-beyond-limit location for line
/// errors, and correctly exempts the whole-input `InputTooLarge`/`InvalidLimits`
/// diagnostics whose offset-0 location is synthetic by contract. On top of that
/// it enforces the CM-4B V2 array field/detail invariants.
pub fn assert_error_location_consistent(input: &[u8], error: &ParseError) {
    // Positive line/column, offset within the input contract, and line/column
    // recomputed from the bytes (LF/CRLF/EOF + first-byte-beyond-limit aware).
    crate::component_manifest_test_support::assert_error_invariants(input, error, "cm4b_r1_location");

    // Independent recompute cross-check (defence in depth).
    let loc = error.location();
    if crate::component_manifest_test_support::location_consistency_applicable(input, error) {
        let (line, column) = recompute_line_col(input, loc.offset as usize);
        assert_eq!(
            loc.line, line,
            "line not recomputed-consistent at offset {}",
            loc.offset
        );
        assert_eq!(
            loc.column, column,
            "column not recomputed-consistent at offset {}",
            loc.offset
        );
    }

    // CM-4B V2 / CM-5B V3 array field/detail invariants.
    use ParseErrorDetail as D;
    let array_internal = matches!(
        error.detail(),
        D::ArrayExpected
            | D::ArrayUnterminated
            | D::ArrayElementExpected
            | D::ArrayCommaRequired
            | D::ArrayClosingBracketExpected
            | D::ArrayTrailingCommaSingleLine
            | D::ArrayTableInside
            | D::ArrayAssignmentInside
    );
    if array_internal {
        assert!(
            matches!(
                error.field(),
                Some(SourceField::ProvidedServices)
                    | Some(SourceField::RequiredDependencies)
                    | Some(SourceField::CapabilityRequests)
            ),
            "array-internal detail {:?} must carry an array field, got {:?}",
            error.detail(),
            error.field()
        );
    }
    if error.detail() == D::ArrayUnexpectedClose {
        assert_eq!(
            error.field(),
            None,
            "ArrayUnexpectedClose must carry no field, got {:?}",
            error.field()
        );
    }
}
