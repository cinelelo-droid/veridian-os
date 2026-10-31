//! Shared non-vacuous campaign helpers for CM-2B harnesses.

use crate::component_manifest_parse::{
    parse_manifest_default, ParseError, ParseErrorDetail, ParseErrorKind, SourceField,
    SourceManifest,
};

use crate::test_support::location_check::assert_error_invariants;

/// Context printed on campaign assertion failures.
#[derive(Debug, Clone, Copy)]
pub struct CampaignCase<'a> {
    pub campaign: &'static str,
    pub seed: u64,
    pub iteration: usize,
    pub mutation: Option<&'static str>,
    pub source_name: Option<&'a str>,
    pub input_len: usize,
}

impl CampaignCase<'_> {
    pub fn label(self) -> String {
        format!(
            "campaign={} seed={:#x} iter={} mut={:?} source={:?} len={}",
            self.campaign,
            self.seed,
            self.iteration,
            self.mutation,
            self.source_name,
            self.input_len
        )
    }

    /// Full failure context with hex + escaped preview of input (first 256 bytes).
    pub fn fail_ctx(self, input: &[u8], expected: &str, observed: &str) -> String {
        let take = input.len().min(256);
        let slice = &input[..take];
        let hex: String = slice
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        let text = String::from_utf8_lossy(slice);
        let escaped = text
            .chars()
            .flat_map(|c| c.escape_default())
            .collect::<String>();
        format!(
            "{}\nexpected={expected}\nobserved={observed}\nhex[0..{take}]={hex}\ntext[0..{take}]={escaped}",
            self.label()
        )
    }
}

/// Full structural equality for `SourceManifest`.
pub fn manifests_eq(a: &SourceManifest, b: &SourceManifest) -> bool {
    a == b
}

/// Compare full parse results (Ok full manifest / Err kind+field+detail+location).
pub fn assert_same_result(
    first: &Result<SourceManifest, ParseError>,
    second: &Result<SourceManifest, ParseError>,
    ctx: &str,
) {
    match (first, second) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a, b, "{ctx}: Ok manifests differ");
        }
        (Err(e1), Err(e2)) => {
            assert_eq!(e1.kind(), e2.kind(), "{ctx}: kind");
            assert_eq!(e1.field(), e2.field(), "{ctx}: field");
            assert_eq!(e1.detail(), e2.detail(), "{ctx}: detail");
            assert_eq!(e1.location(), e2.location(), "{ctx}: location");
        }
        (Ok(_), Err(e)) => panic!("{ctx}: first Ok second Err {e:?}"),
        (Err(e), Ok(_)) => panic!("{ctx}: first Err {e:?} second Ok"),
    }
}

/// Validate error invariants when result is Err; Ok checks structural invariants.
pub fn assert_result_invariants(
    input: &[u8],
    result: &Result<SourceManifest, ParseError>,
    ctx: &str,
) {
    if let Err(e) = result {
        assert_error_invariants(input, e, ctx);
    } else if let Ok(m) = result {
        assert_ok_manifest_invariants(m, ctx);
    }
}

/// Structural checks for a successfully parsed manifest.
pub fn assert_ok_manifest_invariants(m: &SourceManifest, ctx: &str) {
    let mv = m.manifest_version();
    assert_eq!(mv.major(), 1, "{ctx}: schema major");
    assert_eq!(mv.minor(), 0, "{ctx}: schema minor");
    assert!(
        m.entrypoint().compatible_with(m.execution_backend()),
        "{ctx}: backend/entrypoint mismatch slipped through"
    );
    if let crate::component_manifest_types::OptionalLimit::Limited(bc) = m.memory_limit() {
        assert!(bc.get() > 0, "{ctx}: zero memory");
    }
    if let crate::component_manifest_types::OptionalLimit::Limited(c) = m.cpu_limit() {
        assert!(c.get() > 0, "{ctx}: zero cpu");
    }
    if let crate::component_manifest_types::OptionalLimit::Limited(bc) = m.storage_limit() {
        assert!(bc.get() > 0, "{ctx}: zero storage");
    }
    let _ = m.component_id();
    let _ = m.component_version();
    let _ = m.architecture();
    let _ = m.display_name();
}

/// Dual-parse rejection assertion with full tuple + invariants.
pub fn assert_rejection(
    source: &[u8],
    expected_kind: ParseErrorKind,
    expected_field: Option<SourceField>,
    expected_detail: ParseErrorDetail,
    case: CampaignCase<'_>,
) {
    let r1 = parse_manifest_default(source);
    let r2 = parse_manifest_default(source);
    let ctx = case.fail_ctx(
        source,
        &format!("{expected_kind:?}/{expected_field:?}/{expected_detail:?}"),
        &format!("{r1:?}"),
    );
    assert_same_result(&r1, &r2, &ctx);
    let err = r1
        .as_ref()
        .err()
        .unwrap_or_else(|| panic!("{ctx}: expected Err"));
    assert_eq!(err.kind(), expected_kind, "{ctx}: kind");
    assert_eq!(err.field(), expected_field, "{ctx}: field");
    assert_eq!(err.detail(), expected_detail, "{ctx}: detail");
    assert_error_invariants(source, err, &ctx);
}

/// Dual-parse rejection assertion with exact expected location check.
pub fn assert_rejection_at(
    source: &[u8],
    expected_kind: ParseErrorKind,
    expected_field: Option<SourceField>,
    expected_detail: ParseErrorDetail,
    expected_location: crate::component_manifest_parse::SourceLocation,
    case: CampaignCase<'_>,
) {
    let r1 = parse_manifest_default(source);
    let r2 = parse_manifest_default(source);
    let ctx = case.fail_ctx(
        source,
        &format!("{expected_kind:?}/{expected_field:?}/{expected_detail:?}/{expected_location:?}"),
        &format!("{r1:?}"),
    );
    assert_same_result(&r1, &r2, &ctx);
    let err = r1
        .as_ref()
        .err()
        .unwrap_or_else(|| panic!("{ctx}: expected Err"));
    assert_eq!(err.kind(), expected_kind, "{ctx}: kind");
    assert_eq!(err.field(), expected_field, "{ctx}: field");
    assert_eq!(err.detail(), expected_detail, "{ctx}: detail");
    assert_eq!(
        err.location().offset,
        expected_location.offset,
        "{ctx}: offset"
    );
    assert_eq!(err.location().line, expected_location.line, "{ctx}: line");
    assert_eq!(
        err.location().column,
        expected_location.column,
        "{ctx}: column"
    );
    assert_error_invariants(source, err, &ctx);
}
