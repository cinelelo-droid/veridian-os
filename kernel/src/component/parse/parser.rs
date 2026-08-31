//! Bounded strict-profile TOML subset parser for schema v1.0.
//!
//! # Diagnostics
//!
//! - Global 0-based byte offsets; 1-based lines; 1-based **byte** columns.
//! - Value tokens carry exact `token_location` and optional string `content_location`.
//! - Field identity is set before value parsing and preserved on value errors.
//! - EOF location uses the real final line/column (not column 1 always).

use crate::component::types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, DisplayName, DisplayNameError,
    EntrypointKind, ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest,
    FilesystemScope, IdError, ManifestVersion, MilliCores, NetworkCapabilityRequest,
    NetworkOperation, NetworkProtocol, NetworkScope, OptionalLimit, ParsedSourceManifest,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
    ServiceDependencyDeclarations, ServiceId, ServiceOperation, SourceEntrypoint, SourceManifest,
    SourceManifestParts, SourceManifestV2, SourceManifestV2Parts, SourceManifestV3,
    SourceManifestV3Parts, VersionError, MAX_CAPABILITY_REQUESTS, MAX_LINUX_EXECUTABLE_BYTES,
    MAX_PROVIDED_SERVICES, MAX_REQUIRED_DEPENDENCIES,
};

use super::error::{ParseError, ParseErrorDetail, ParseErrorKind, SourceField, SourceLocation};
use super::limits::ParseLimits;

/// Parse with the default limit profile.
pub fn parse_manifest_default(input: &[u8]) -> Result<SourceManifest, ParseError> {
    parse_manifest(input, ParseLimits::default_profile())
}

/// Parse source bytes into a [`SourceManifest`].
///
/// **V1-only.** Source declaring `manifest_version = "2.0"` is rejected with
/// `UnsupportedManifestVersion`. Use [`parse_manifest_document`] for version
/// dispatch.
pub fn parse_manifest(input: &[u8], limits: ParseLimits) -> Result<SourceManifest, ParseError> {
    let text = precheck(input, limits)?;
    ParseCtx::new(limits, ParseMode::V1Only).run_v1(text)
}

/// Parse with the default limit profile, dispatching on `manifest_version`.
///
/// Returns the V1, V2, or V3 variant selected by the first version statement.
/// No silent fallback between versions.
pub fn parse_manifest_document_default(input: &[u8]) -> Result<ParsedSourceManifest, ParseError> {
    parse_manifest_document(input, ParseLimits::default_profile())
}

/// Parse source bytes, dispatching on the first statement (`manifest_version`).
///
/// Returns the V1, V2, or V3 variant selected by the first version statement;
/// any other version is `UnsupportedManifestVersion`. There is no silent
/// version fallback.
pub fn parse_manifest_document(
    input: &[u8],
    limits: ParseLimits,
) -> Result<ParsedSourceManifest, ParseError> {
    let text = precheck(input, limits)?;
    ParseCtx::new(limits, ParseMode::Document).run_document(text)
}

/// Shared input pre-check: source size bound + UTF-8 validation.
fn precheck(input: &[u8], limits: ParseLimits) -> Result<&str, ParseError> {
    if input.len() > limits.max_source_bytes() as usize {
        return Err(ParseError::simple(
            ParseErrorKind::InputTooLarge,
            SourceLocation::new(0, 1, 1),
            None,
        ));
    }
    debug_assert!(input.len() <= u32::MAX as usize);

    match core::str::from_utf8(input) {
        Ok(t) => Ok(t),
        Err(e) => {
            let off = e.valid_up_to();
            let loc = utf8_error_location(input, off);
            Err(ParseError::simple(ParseErrorKind::InvalidUtf8, loc, None))
        }
    }
}

/// UTF-8 invalid location: LF and CRLF advance lines; bare CR does **not**.
fn utf8_error_location(input: &[u8], offset: usize) -> SourceLocation {
    let mut line: u32 = 1;
    let mut line_start: usize = 0;
    let mut i = 0usize;
    let end = offset.min(input.len());
    while i < end {
        if input[i] == b'\n' {
            line = line.saturating_add(1);
            line_start = i + 1;
            i += 1;
        } else if input[i] == b'\r' && i + 1 < end && input[i + 1] == b'\n' {
            line = line.saturating_add(1);
            line_start = i + 2;
            i += 2;
        } else {
            // bare CR: stay on same line for location purposes
            i += 1;
        }
    }
    let rel = (offset.saturating_sub(line_start)) as u16;
    SourceLocation::at_line(line_start as u32, line, rel)
}

/// Value token with exact token and content locations for diagnostics.
struct ParsedValue<'a> {
    kind: ValueKind<'a>,
    /// First byte of the token (`"` or first digit).
    token_location: SourceLocation,
    /// First byte inside a string (after opening `"`); `None` for integers.
    content_location: Option<SourceLocation>,
}

enum ValueKind<'a> {
    String(&'a str),
    /// Width-neutral decimal digit token (overflow owned by destination binding).
    Integer {
        digits: &'a [u8],
    },
}

/// Which document versions the parser accepts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ParseMode {
    /// Schema V1 only (`manifest_version = "1.0"`); `2.0` is rejected.
    V1Only,
    /// Version dispatch: accept `1.0` (→ V1) or `2.0` (→ V2); others rejected.
    Document,
}

/// Which V2 array is currently open across lines (multiline form).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ArrayField {
    Provided,
    Required,
    Capability,
}

struct ParseCtx {
    limits: ParseLimits,
    mode: ParseMode,
    seen: u32,
    manifest_version: Option<ManifestVersion>,
    component_id: Option<ComponentId>,
    display_name: Option<DisplayName>,
    component_version: Option<ComponentVersion>,
    architecture: Option<Architecture>,
    execution_backend: Option<ExecutionBackend>,
    entrypoint_kind: Option<EntrypointKind>,
    /// `None` = never declared; `Some` = declared (possibly empty string).
    entrypoint_target: Option<[u8; 192]>,
    entrypoint_target_len: u8,
    backend_loc: SourceLocation,
    kind_loc: SourceLocation,
    target_loc: SourceLocation,
    memory_limit: OptionalLimit<ByteCount>,
    cpu_limit: OptionalLimit<MilliCores>,
    storage_limit: OptionalLimit<ByteCount>,
    in_entrypoint: bool,
    entrypoint_table_seen: bool,
    statements: u16,
    first_statement_done: bool,
    /// Exact EOF location after scan.
    eof: SourceLocation,
    /// V2: which multiline array is currently open (`None` = not in an array).
    array_field: Option<ArrayField>,
    /// V2: collected provided services (bounded, order/duplicates preserved).
    provided_buf: [Option<ServiceId>; MAX_PROVIDED_SERVICES as usize],
    provided_count: u8,
    /// V2: collected required dependencies (bounded, order/duplicates/kind preserved).
    required_buf: [Option<DependencyId>; MAX_REQUIRED_DEPENDENCIES as usize],
    required_count: u8,
    /// V3: collected capability requests (bounded, order/duplicates preserved).
    capability_buf: [Option<CapabilityRequest>; MAX_CAPABILITY_REQUESTS as usize],
    capability_count: u8,
}

const F_MV: u32 = 1 << 0;
const F_CID: u32 = 1 << 1;
const F_DN: u32 = 1 << 2;
const F_CV: u32 = 1 << 3;
const F_ARCH: u32 = 1 << 4;
const F_BE: u32 = 1 << 5;
const F_MEM: u32 = 1 << 6;
const F_CPU: u32 = 1 << 7;
const F_STOR: u32 = 1 << 8;
const F_EK: u32 = 1 << 9;
const F_ET: u32 = 1 << 10;
const F_PSVC: u32 = 1 << 11;
const F_RDEP: u32 = 1 << 12;
const F_CAP: u32 = 1 << 13;

/// Fields common to V1 and V2 source manifests, extracted at `finish`.
struct CommonParts {
    mv: ManifestVersion,
    cid: ComponentId,
    display_name: Option<DisplayName>,
    cv: ComponentVersion,
    arch: Architecture,
    be: ExecutionBackend,
    entry: SourceEntrypoint,
    memory_limit: OptionalLimit<ByteCount>,
    cpu_limit: OptionalLimit<MilliCores>,
    storage_limit: OptionalLimit<ByteCount>,
}

impl ParseCtx {
    fn new(limits: ParseLimits, mode: ParseMode) -> Self {
        let z = SourceLocation::new(0, 1, 1);
        Self {
            limits,
            mode,
            seen: 0,
            manifest_version: None,
            component_id: None,
            display_name: None,
            component_version: None,
            architecture: None,
            execution_backend: None,
            entrypoint_kind: None,
            entrypoint_target: None,
            entrypoint_target_len: 0,
            backend_loc: z,
            kind_loc: z,
            target_loc: z,
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
            in_entrypoint: false,
            entrypoint_table_seen: false,
            statements: 0,
            first_statement_done: false,
            eof: z,
            array_field: None,
            provided_buf: [None; MAX_PROVIDED_SERVICES as usize],
            provided_count: 0,
            required_buf: [None; MAX_REQUIRED_DEPENDENCIES as usize],
            required_count: 0,
            capability_buf: [None; MAX_CAPABILITY_REQUESTS as usize],
            capability_count: 0,
        }
    }

    /// Line-oriented scan; populates state and sets `eof`. Shared by V1 and
    /// document parsing.
    fn scan(mut self, text: &str) -> Result<Self, ParseError> {
        let bytes = text.as_bytes();
        let mut i = 0usize;
        let mut line: u32 = 1;
        let mut line_start = 0usize;

        while i <= bytes.len() {
            let at_end = i == bytes.len();
            if at_end {
                self.finish_line(bytes, line_start, i, line)?;
                // EOF after last line content (no trailing newline)
                self.eof =
                    SourceLocation::at_line(line_start as u32, line, (i - line_start) as u16);
                break;
            }
            if bytes[i] == b'\n' {
                self.finish_line(bytes, line_start, i, line)?;
                line = line.saturating_add(1);
                i += 1;
                line_start = i;
                // If this newline was the last byte, EOF is start of next empty line
                if i == bytes.len() {
                    self.eof = SourceLocation::at_line(line_start as u32, line, 0);
                    break;
                }
                continue;
            }
            if bytes[i] == b'\r' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    self.finish_line(bytes, line_start, i, line)?;
                    line = line.saturating_add(1);
                    i += 2;
                    line_start = i;
                    if i == bytes.len() {
                        self.eof = SourceLocation::at_line(line_start as u32, line, 0);
                        break;
                    }
                    continue;
                }
                return Err(ParseError::simple(
                    ParseErrorKind::InvalidLineEnding,
                    SourceLocation::at_line(line_start as u32, line, (i - line_start) as u16),
                    None,
                ));
            }
            i += 1;
        }

        if bytes.is_empty() {
            self.eof = SourceLocation::new(0, 1, 1);
        }

        Ok(self)
    }

    fn run_v1(self, text: &str) -> Result<SourceManifest, ParseError> {
        let ctx = self.scan(text)?;
        ctx.finish_v1()
    }

    fn run_document(self, text: &str) -> Result<ParsedSourceManifest, ParseError> {
        let ctx = self.scan(text)?;
        ctx.finish_document()
    }

    fn finish_line(
        &mut self,
        bytes: &[u8],
        line_start: usize,
        line_end: usize,
        line: u32,
    ) -> Result<(), ParseError> {
        let line_bytes = line_end.saturating_sub(line_start);
        let max = self.limits.max_line_bytes() as usize;
        if line_bytes > max {
            // Point at first byte that exceeds the limit.
            return Err(ParseError::simple(
                ParseErrorKind::LineTooLong,
                SourceLocation::at_line(line_start as u32, line, max as u16),
                None,
            ));
        }
        let line_str = core::str::from_utf8(&bytes[line_start..line_end]).map_err(|_| {
            ParseError::simple(
                ParseErrorKind::InvalidUtf8,
                SourceLocation::at_line(line_start as u32, line, 0),
                None,
            )
        })?;
        self.process_line(line_str, line_start as u32, line)
    }

    fn process_line(
        &mut self,
        line: &str,
        line_offset: u32,
        line_no: u32,
    ) -> Result<(), ParseError> {
        let trimmed_start = skip_ws_idx(line.as_bytes(), 0);
        if trimmed_start >= line.len() {
            return Ok(());
        }
        if line.as_bytes()[trimmed_start] == b'#' {
            return Ok(());
        }
        let content = &line[trimmed_start..];
        let content_rel = trimmed_start as u16;
        // Inside an open multiline V2 array: route to array element parsing.
        // (Blank and comment-only lines were already accepted above, which is
        // exactly the multiline-array rule.)
        if self.array_field.is_some() {
            return self.parse_array_element_line(content, line_offset, line_no, content_rel);
        }
        // A closing bracket with no array open is never valid here. It must be
        // reported as `ArrayUnexpectedClose` (dominant) rather than routed to
        // table/assignment parsing.
        if content.as_bytes()[0] == b']' {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line_no, content_rel),
                None,
                ParseErrorDetail::ArrayUnexpectedClose,
            ));
        }
        if content.as_bytes()[0] == b'[' {
            return self.parse_table_header(content, line_offset, line_no, content_rel);
        }
        self.parse_assignment(content, line_offset, line_no, content_rel)
    }

    fn parse_table_header(
        &mut self,
        content: &str,
        line_offset: u32,
        line: u32,
        content_rel: u16,
    ) -> Result<(), ParseError> {
        self.count_statement(line_offset, line, content_rel)?;
        if !self.first_statement_done {
            return Err(ParseError::simple(
                ParseErrorKind::ManifestVersionMustBeFirst,
                SourceLocation::at_line(line_offset, line, content_rel),
                Some(SourceField::ManifestVersion),
            ));
        }
        let bytes = content.as_bytes();
        if bytes.len() >= 2 && bytes[0] == b'[' && bytes[1] == b'[' {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, content_rel + 1),
                Some(SourceField::EntrypointTable),
                ParseErrorDetail::ArrayOfTables,
            ));
        }
        let mut j = 1usize;
        while j < bytes.len() && bytes[j] != b']' {
            if bytes[j] == b'.' {
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::at_line(line_offset, line, content_rel + j as u16),
                    Some(SourceField::EntrypointTable),
                    ParseErrorDetail::UnknownTable,
                ));
            }
            j += 1;
        }
        if j >= bytes.len() || j < 2 {
            return Err(ParseError::simple(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, content_rel),
                Some(SourceField::EntrypointTable),
            ));
        }
        let name = core::str::from_utf8(&bytes[1..j]).map_err(|_| {
            ParseError::simple(
                ParseErrorKind::InvalidUtf8,
                SourceLocation::at_line(line_offset, line, content_rel),
                Some(SourceField::EntrypointTable),
            )
        })?;
        if name != "entrypoint" {
            // First byte that diverges from "entrypoint", or `]` if a proper prefix.
            let expected = b"entrypoint";
            let name_b = name.as_bytes();
            let mut diverge = 0usize;
            while diverge < name_b.len()
                && diverge < expected.len()
                && name_b[diverge] == expected[diverge]
            {
                diverge += 1;
            }
            // If name is a strict prefix of "entrypoint", point at `]`.
            // If longer or mismatched earlier, point at first wrong name byte.
            // Always within the header content: name starts at content_rel+1.
            let rel = if diverge < name_b.len() {
                content_rel + 1 + diverge as u16
            } else {
                // name is prefix of expected → error at closing `]`
                content_rel + 1 + name_b.len() as u16
            };
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, rel),
                Some(SourceField::EntrypointTable),
                ParseErrorDetail::UnknownTable,
            ));
        }
        let rest = &bytes[j + 1..];
        let mut k = 0usize;
        while k < rest.len() && (rest[k] == b' ' || rest[k] == b'\t') {
            k += 1;
        }
        if k < rest.len() && rest[k] != b'#' {
            // Point at first garbage byte, not the byte after `]`.
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, content_rel + (j as u16) + 1 + k as u16),
                Some(SourceField::EntrypointTable),
                ParseErrorDetail::TrailingGarbage,
            ));
        }
        if self.entrypoint_table_seen {
            return Err(ParseError::simple(
                ParseErrorKind::TableRedefined,
                SourceLocation::at_line(line_offset, line, content_rel),
                Some(SourceField::EntrypointTable),
            ));
        }
        self.entrypoint_table_seen = true;
        self.in_entrypoint = true;
        Ok(())
    }

    fn parse_assignment(
        &mut self,
        content: &str,
        line_offset: u32,
        line: u32,
        content_rel: u16,
    ) -> Result<(), ParseError> {
        self.count_statement(line_offset, line, content_rel)?;
        let bytes = content.as_bytes();

        // Quoted keys dominate: if the first non-ws key byte is `"`, report QuotedKey
        // before any dotted-key scan (so `"component.id"` is QuotedKey, not DottedKey).
        let key_start_in_content = skip_ws_idx(bytes, 0) as u16;
        let key_loc =
            SourceLocation::at_line(line_offset, line, content_rel + key_start_in_content);
        if (key_start_in_content as usize) < bytes.len()
            && bytes[key_start_in_content as usize] == b'"'
        {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                key_loc,
                None,
                ParseErrorDetail::QuotedKey,
            ));
        }

        let mut eq = None;
        let mut i = key_start_in_content as usize;
        while i < bytes.len() {
            if bytes[i] == b'=' {
                eq = Some(i);
                break;
            }
            // Dotted-key detection only for bare-key candidates (not quoted).
            if bytes[i] == b'.' {
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::at_line(line_offset, line, content_rel + i as u16),
                    None,
                    ParseErrorDetail::DottedKey,
                ));
            }
            i += 1;
        }
        let eq_pos = match eq {
            Some(p) => p,
            None => {
                return Err(ParseError::simple(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::at_line(line_offset, line, content_rel),
                    None,
                ));
            }
        };

        let key = trim_ascii(&bytes[..eq_pos]);
        if key.is_empty() {
            return Err(ParseError::simple(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, content_rel),
                None,
            ));
        }
        if !is_bare_key(key) {
            let bad = key.iter().position(|&b| {
                !((b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                    && (key[0].is_ascii_lowercase()))
            });
            // more accurate: first invalid
            let mut bad_off = 0usize;
            if !key[0].is_ascii_lowercase() {
                bad_off = 0;
            } else {
                for (idx, &b) in key.iter().enumerate().skip(1) {
                    if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
                        bad_off = idx;
                        break;
                    }
                }
            }
            let _ = bad;
            return Err(ParseError::simple(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(
                    line_offset,
                    line,
                    content_rel + key_start_in_content + bad_off as u16,
                ),
                None,
            ));
        }
        let key_str = core::str::from_utf8(key).unwrap();

        if !self.first_statement_done {
            if key_str != "manifest_version" {
                return Err(ParseError::simple(
                    ParseErrorKind::ManifestVersionMustBeFirst,
                    key_loc,
                    Some(SourceField::ManifestVersion),
                ));
            }
            self.first_statement_done = true;
        }

        let region = &bytes[eq_pos + 1..];
        let region_rel = content_rel + eq_pos as u16 + 1;

        if self.in_entrypoint {
            match key_str {
                "kind" | "target" => {
                    return self.assign_entrypoint(
                        key_str,
                        key_loc,
                        region,
                        line_offset,
                        line,
                        region_rel,
                    );
                }
                _ => {
                    // Known root keys after `[entrypoint]` are RootAfterEntrypoint
                    // (value is not parsed). This includes the V2 array fields,
                    // which are root fields. Other keys are UnknownField.
                    let root_field = match key_str {
                        "provided_services" if self.is_v2() || self.is_v3() => {
                            Some(SourceField::ProvidedServices)
                        }
                        "required_dependencies" if self.is_v2() || self.is_v3() => {
                            Some(SourceField::RequiredDependencies)
                        }
                        "capability_requests" if self.is_v3() => {
                            Some(SourceField::CapabilityRequests)
                        }
                        _ => classify_root_key(key_str),
                    };
                    if let Some(f) = root_field {
                        return Err(ParseError::new(
                            ParseErrorKind::UnexpectedSyntax,
                            key_loc,
                            Some(f),
                            ParseErrorDetail::RootAfterEntrypoint,
                        ));
                    }
                    return Err(ParseError::simple(
                        ParseErrorKind::UnknownField,
                        key_loc,
                        None,
                    ));
                }
            }
        }

        // Schema V2 array fields. Recognized only under `manifest_version = "2.0"`;
        // under V1 they remain unknown fields.
        if key_str == "provided_services"
            || key_str == "required_dependencies"
            || key_str == "capability_requests"
        {
            let supported = (key_str == "capability_requests" && self.is_v3())
                || (key_str != "capability_requests" && (self.is_v2() || self.is_v3()));
            if !supported {
                return Err(ParseError::simple(
                    ParseErrorKind::UnknownField,
                    key_loc,
                    None,
                ));
            }
            let field = if key_str == "provided_services" {
                SourceField::ProvidedServices
            } else if key_str == "required_dependencies" {
                SourceField::RequiredDependencies
            } else {
                SourceField::CapabilityRequests
            };
            self.mark_dup(field_bit(field), key_loc, field)?;
            return self.parse_array_field(field, region, line_offset, line, region_rel);
        }

        let field = match classify_root_key(key_str) {
            Some(f) => f,
            None => {
                return Err(ParseError::simple(
                    ParseErrorKind::UnknownField,
                    key_loc,
                    None,
                ));
            }
        };
        self.mark_dup(field_bit(field), key_loc, field)?;
        let pv = parse_value(region, line_offset, line, region_rel, field)?;
        self.assign_root_value(field, key_loc, pv)
    }

    fn assign_entrypoint(
        &mut self,
        key: &str,
        key_loc: SourceLocation,
        region: &[u8],
        line_offset: u32,
        line: u32,
        region_rel: u16,
    ) -> Result<(), ParseError> {
        match key {
            "kind" => {
                self.mark_dup(F_EK, key_loc, SourceField::EntrypointKind)?;
                let pv = parse_value(
                    region,
                    line_offset,
                    line,
                    region_rel,
                    SourceField::EntrypointKind,
                )?;
                let s = expect_string(&pv, SourceField::EntrypointKind)?;
                self.entrypoint_kind = Some(EntrypointKind::parse_name(s).map_err(|_| {
                    ParseError::simple(
                        ParseErrorKind::InvalidFieldValue,
                        pv.content_or_token(),
                        Some(SourceField::EntrypointKind),
                    )
                })?);
                self.kind_loc = key_loc;
            }
            "target" => {
                self.mark_dup(F_ET, key_loc, SourceField::EntrypointTarget)?;
                let pv = parse_value(
                    region,
                    line_offset,
                    line,
                    region_rel,
                    SourceField::EntrypointTarget,
                )?;
                let s = expect_string(&pv, SourceField::EntrypointTarget)?;
                // Presence is recorded even for empty string.
                // Buffer max is Linux path max; native oversize is diagnosed later.
                let mut buf = [0u8; 192];
                if s.len() > MAX_LINUX_EXECUTABLE_BYTES as usize {
                    // First byte past the absolute buffer/path max (index 192).
                    return Err(ParseError::new(
                        ParseErrorKind::InvalidFieldValue,
                        loc_at_content(pv.content_or_token(), MAX_LINUX_EXECUTABLE_BYTES as u16),
                        Some(SourceField::EntrypointTarget),
                        ParseErrorDetail::ValueTooLong,
                    ));
                }
                buf[..s.len()].copy_from_slice(s.as_bytes());
                self.entrypoint_target = Some(buf);
                self.entrypoint_target_len = s.len() as u8;
                self.target_loc = pv.content_or_token();
            }
            _ => unreachable!("assign_entrypoint only called for kind|target"),
        }
        Ok(())
    }

    fn assign_root_value(
        &mut self,
        field: SourceField,
        key_loc: SourceLocation,
        pv: ParsedValue<'_>,
    ) -> Result<(), ParseError> {
        let content = pv.content_or_token();
        match field {
            SourceField::ManifestVersion => {
                let s = expect_string(&pv, field)?;
                let mv = ManifestVersion::parse(s).map_err(|e| map_version_err(e, &pv, field))?;
                let is_v1 = mv.major() == 1 && mv.minor() == 0;
                let is_v2 = mv.major() == 2 && mv.minor() == 0;
                let is_v3 = mv.major() == 3 && mv.minor() == 0;
                let accepted = match self.mode {
                    ParseMode::V1Only => is_v1,
                    ParseMode::Document => is_v1 || is_v2 || is_v3,
                };
                if !accepted {
                    return Err(ParseError::simple(
                        ParseErrorKind::UnsupportedManifestVersion,
                        content,
                        Some(field),
                    ));
                }
                self.manifest_version = Some(mv);
            }
            SourceField::ComponentId => {
                let s = expect_string(&pv, field)?;
                self.component_id =
                    Some(ComponentId::new(s).map_err(|e| map_id_err(e, &pv, field))?);
            }
            SourceField::DisplayName => {
                let s = expect_string(&pv, field)?;
                self.display_name =
                    Some(DisplayName::new(s).map_err(|e| map_display_err(e, &pv, field))?);
            }
            SourceField::ComponentVersion => {
                let s = expect_string(&pv, field)?;
                self.component_version =
                    Some(ComponentVersion::parse(s).map_err(|e| map_version_err(e, &pv, field))?);
            }
            SourceField::Architecture => {
                let s = expect_string(&pv, field)?;
                self.architecture = Some(Architecture::parse_name(s).map_err(|_| {
                    ParseError::simple(ParseErrorKind::InvalidFieldValue, content, Some(field))
                })?);
            }
            SourceField::ExecutionBackend => {
                let s = expect_string(&pv, field)?;
                self.execution_backend = Some(ExecutionBackend::parse_name(s).map_err(|_| {
                    ParseError::simple(ParseErrorKind::InvalidFieldValue, content, Some(field))
                })?);
                self.backend_loc = key_loc;
            }
            SourceField::MemoryLimitBytes => {
                let n = expect_u64(&pv, field)?;
                let bc = ByteCount::new(n).map_err(|_| {
                    ParseError::simple(ParseErrorKind::InvalidFieldValue, content, Some(field))
                })?;
                self.memory_limit = OptionalLimit::Limited(bc);
            }
            SourceField::CpuLimitMillicores => {
                let n = expect_u32_from_integer(&pv, field)?;
                let mc = MilliCores::new(n).map_err(|_| {
                    ParseError::simple(ParseErrorKind::InvalidFieldValue, content, Some(field))
                })?;
                self.cpu_limit = OptionalLimit::Limited(mc);
            }
            SourceField::StorageLimitBytes => {
                let n = expect_u64(&pv, field)?;
                let bc = ByteCount::new(n).map_err(|_| {
                    ParseError::simple(ParseErrorKind::InvalidFieldValue, content, Some(field))
                })?;
                self.storage_limit = OptionalLimit::Limited(bc);
            }
            _ => {
                return Err(ParseError::simple(
                    ParseErrorKind::UnknownField,
                    key_loc,
                    None,
                ));
            }
        }
        Ok(())
    }

    fn mark_dup(
        &mut self,
        bit: u32,
        loc: SourceLocation,
        field: SourceField,
    ) -> Result<(), ParseError> {
        if self.seen & bit != 0 {
            return Err(ParseError::simple(
                ParseErrorKind::DuplicateField,
                loc,
                Some(field),
            ));
        }
        self.seen |= bit;
        Ok(())
    }

    fn count_statement(&mut self, line_offset: u32, line: u32, rel: u16) -> Result<(), ParseError> {
        self.statements = self.statements.saturating_add(1);
        if self.statements > self.limits.max_statements() {
            return Err(ParseError::simple(
                ParseErrorKind::TooManyStatements,
                SourceLocation::at_line(line_offset, line, rel),
                None,
            ));
        }
        Ok(())
    }

    fn is_v2(&self) -> bool {
        matches!(self.manifest_version, Some(mv) if mv.major() == 2 && mv.minor() == 0)
    }

    fn is_v3(&self) -> bool {
        matches!(self.manifest_version, Some(mv) if mv.major() == 3 && mv.minor() == 0)
    }

    // ── Schema V2 array parsing ─────────────────────────────────────────────

    /// Begin parsing an array assignment line (`provided_services = ...` /
    /// `required_dependencies = ...`). `region` is the bytes after `=`.
    fn parse_array_field(
        &mut self,
        field: SourceField,
        region: &[u8],
        line_offset: u32,
        line: u32,
        region_rel: u16,
    ) -> Result<(), ParseError> {
        let af = match field {
            SourceField::ProvidedServices => ArrayField::Provided,
            SourceField::RequiredDependencies => ArrayField::Required,
            SourceField::CapabilityRequests => ArrayField::Capability,
            _ => {
                return Err(ParseError::simple(
                    ParseErrorKind::UnknownField,
                    SourceLocation::at_line(line_offset, line, region_rel),
                    Some(field),
                ))
            }
        };
        let open = skip_ws_idx(region, 0);
        if open >= region.len() || region[open] != b'[' {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, region_rel + open as u16),
                Some(field),
                ParseErrorDetail::ArrayExpected,
            ));
        }
        // Position after `[`, skipping horizontal whitespace.
        let mut p = open + 1;
        while p < region.len() && (region[p] == b' ' || region[p] == b'\t') {
            p += 1;
        }
        if p >= region.len() || region[p] == b'#' {
            // `[` is the last useful token on the line → multiline array.
            self.array_field = Some(af);
            return Ok(());
        }
        if region[p] == b']' {
            // Empty single-line array `[]`.
            self.check_close_trailing(region, p + 1, line_offset, line, region_rel, field)?;
            return Ok(());
        }
        if region[p] == b'"' {
            return self.parse_single_line_array(
                af,
                field,
                region,
                line_offset,
                line,
                region_rel,
                p,
            );
        }
        Err(ParseError::new(
            ParseErrorKind::UnexpectedSyntax,
            SourceLocation::at_line(line_offset, line, region_rel + p as u16),
            Some(field),
            ParseErrorDetail::ArrayElementExpected,
        ))
    }

    /// Parse a single-line array body starting at `start` (opening quote of the
    /// first element). Elements and the closing `]` are all on this line.
    #[allow(clippy::too_many_arguments)]
    fn parse_single_line_array(
        &mut self,
        af: ArrayField,
        field: SourceField,
        region: &[u8],
        line_offset: u32,
        line: u32,
        region_rel: u16,
        start: usize,
    ) -> Result<(), ParseError> {
        let len = region.len();
        let mut p = start;
        loop {
            while p < len && (region[p] == b' ' || region[p] == b'\t') {
                p += 1;
            }
            if p >= len {
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::at_line(line_offset, line, region_rel + len as u16),
                    Some(field),
                    ParseErrorDetail::ArrayClosingBracketExpected,
                ));
            }
            match region[p] {
                b'"' => {
                    let (s, after) =
                        Self::parse_array_string(region, p, line_offset, line, region_rel, field)?;
                    let token_loc =
                        SourceLocation::at_line(line_offset, line, region_rel + p as u16);
                    let content_loc =
                        SourceLocation::at_line(line_offset, line, region_rel + p as u16 + 1);
                    self.array_add(af, s, token_loc, content_loc, field)?;
                    p = after;
                    while p < len && (region[p] == b' ' || region[p] == b'\t') {
                        p += 1;
                    }
                    if p >= len {
                        return Err(ParseError::new(
                            ParseErrorKind::UnexpectedSyntax,
                            SourceLocation::at_line(line_offset, line, region_rel + len as u16),
                            Some(field),
                            ParseErrorDetail::ArrayClosingBracketExpected,
                        ));
                    }
                    match region[p] {
                        b',' => {
                            p += 1;
                            // loop continues; a `]` at the top now means trailing comma
                        }
                        b']' => {
                            self.check_close_trailing(
                                region,
                                p + 1,
                                line_offset,
                                line,
                                region_rel,
                                field,
                            )?;
                            return Ok(());
                        }
                        _ => {
                            return Err(ParseError::new(
                                ParseErrorKind::UnexpectedSyntax,
                                SourceLocation::at_line(line_offset, line, region_rel + p as u16),
                                Some(field),
                                ParseErrorDetail::ArrayCommaRequired,
                            ));
                        }
                    }
                }
                b']' => {
                    // `]` where an element was expected → trailing comma.
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedSyntax,
                        SourceLocation::at_line(line_offset, line, region_rel + p as u16),
                        Some(field),
                        ParseErrorDetail::ArrayTrailingCommaSingleLine,
                    ));
                }
                _ => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedSyntax,
                        SourceLocation::at_line(line_offset, line, region_rel + p as u16),
                        Some(field),
                        ParseErrorDetail::ArrayElementExpected,
                    ));
                }
            }
        }
    }

    /// Parse one line inside an open multiline array.
    fn parse_array_element_line(
        &mut self,
        content: &str,
        line_offset: u32,
        line: u32,
        content_rel: u16,
    ) -> Result<(), ParseError> {
        let af = self.array_field.unwrap();
        let field = array_field_source(af);
        let bytes = content.as_bytes();
        match bytes[0] {
            b']' => {
                self.check_close_trailing(bytes, 1, line_offset, line, content_rel, field)?;
                self.array_field = None;
                Ok(())
            }
            b'"' => {
                let (s, after) =
                    Self::parse_array_string(bytes, 0, line_offset, line, content_rel, field)?;
                let token_loc = SourceLocation::at_line(line_offset, line, content_rel);
                let content_loc = SourceLocation::at_line(line_offset, line, content_rel + 1);
                self.array_add(af, s, token_loc, content_loc, field)?;
                // After the element: require a comma, then only ws/comment.
                let mut p = after;
                while p < bytes.len() && (bytes[p] == b' ' || bytes[p] == b'\t') {
                    p += 1;
                }
                if p >= bytes.len() || bytes[p] != b',' {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedSyntax,
                        SourceLocation::at_line(line_offset, line, content_rel + p as u16),
                        Some(field),
                        ParseErrorDetail::ArrayCommaRequired,
                    ));
                }
                p += 1;
                while p < bytes.len() && (bytes[p] == b' ' || bytes[p] == b'\t') {
                    p += 1;
                }
                if p < bytes.len() && bytes[p] != b'#' {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedSyntax,
                        SourceLocation::at_line(line_offset, line, content_rel + p as u16),
                        Some(field),
                        ParseErrorDetail::TrailingGarbage,
                    ));
                }
                Ok(())
            }
            b'[' => Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, content_rel),
                Some(field),
                ParseErrorDetail::ArrayTableInside,
            )),
            _ => {
                // A root-style assignment (`bare_key = ...`) inside an open
                // array is reported as `ArrayAssignmentInside` (detected via
                // the bare-key + `=` grammar, not a loose `contains('=')`).
                if looks_like_bare_key_assignment(bytes) {
                    Err(ParseError::new(
                        ParseErrorKind::UnexpectedSyntax,
                        SourceLocation::at_line(line_offset, line, content_rel),
                        Some(field),
                        ParseErrorDetail::ArrayAssignmentInside,
                    ))
                } else {
                    Err(ParseError::new(
                        ParseErrorKind::UnexpectedSyntax,
                        SourceLocation::at_line(line_offset, line, content_rel),
                        Some(field),
                        ParseErrorDetail::ArrayElementExpected,
                    ))
                }
            }
        }
    }

    /// After a closing `]`, only horizontal whitespace and an optional trailing
    /// comment are permitted.
    fn check_close_trailing(
        &self,
        bytes: &[u8],
        after: usize,
        line_offset: u32,
        line: u32,
        rel: u16,
        field: SourceField,
    ) -> Result<(), ParseError> {
        let mut q = after;
        while q < bytes.len() && (bytes[q] == b' ' || bytes[q] == b'\t') {
            q += 1;
        }
        if q < bytes.len() && bytes[q] != b'#' {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, rel + q as u16),
                Some(field),
                ParseErrorDetail::TrailingGarbage,
            ));
        }
        Ok(())
    }

    /// Parse a basic-string array element starting at the opening quote `start`.
    /// Returns the string content and the index just after the closing quote.
    fn parse_array_string(
        region: &[u8],
        start: usize,
        line_offset: u32,
        line: u32,
        region_rel: u16,
        field: SourceField,
    ) -> Result<(&str, usize), ParseError> {
        let token_loc = SourceLocation::at_line(line_offset, line, region_rel + start as u16);
        let content_loc = SourceLocation::at_line(line_offset, line, region_rel + start as u16 + 1);
        if start + 2 < region.len() && region[start + 1] == b'"' && region[start + 2] == b'"' {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                token_loc,
                Some(field),
                ParseErrorDetail::MultilineString,
            ));
        }
        let mut i = start + 1;
        while i < region.len() {
            let c = region[i];
            if c == b'\\' {
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::at_line(line_offset, line, region_rel + i as u16),
                    Some(field),
                    ParseErrorDetail::EscapeNotAllowed,
                ));
            }
            if c == b'"' {
                let inner = core::str::from_utf8(&region[start + 1..i]).map_err(|_| {
                    ParseError::simple(ParseErrorKind::InvalidUtf8, content_loc, Some(field))
                })?;
                return Ok((inner, i + 1));
            }
            if c == b'\n' || c == b'\r' {
                return Err(ParseError::new(
                    ParseErrorKind::InvalidString,
                    SourceLocation::at_line(line_offset, line, region_rel + i as u16),
                    Some(field),
                    ParseErrorDetail::UnterminatedString,
                ));
            }
            i += 1;
        }
        Err(ParseError::new(
            ParseErrorKind::InvalidString,
            token_loc,
            Some(field),
            ParseErrorDetail::UnterminatedString,
        ))
    }

    /// Add a parsed array element to the appropriate bounded buffer.
    fn array_add(
        &mut self,
        af: ArrayField,
        s: &str,
        token_loc: SourceLocation,
        content_loc: SourceLocation,
        field: SourceField,
    ) -> Result<(), ParseError> {
        match af {
            ArrayField::Provided => {
                if self.provided_count >= MAX_PROVIDED_SERVICES {
                    return Err(ParseError::new(
                        ParseErrorKind::InvalidFieldValue,
                        token_loc,
                        Some(field),
                        ParseErrorDetail::TooManyArrayItems,
                    ));
                }
                let sid = ServiceId::new(s).map_err(|e| {
                    map_id_err(
                        e,
                        &ParsedValue {
                            kind: ValueKind::String(s),
                            token_location: token_loc,
                            content_location: Some(content_loc),
                        },
                        field,
                    )
                })?;
                self.provided_buf[self.provided_count as usize] = Some(sid);
                self.provided_count += 1;
            }
            ArrayField::Required => {
                if self.required_count >= MAX_REQUIRED_DEPENDENCIES {
                    return Err(ParseError::new(
                        ParseErrorKind::InvalidFieldValue,
                        token_loc,
                        Some(field),
                        ParseErrorDetail::TooManyArrayItems,
                    ));
                }
                let dep = parse_dependency(s, content_loc, field)?;
                self.required_buf[self.required_count as usize] = Some(dep);
                self.required_count += 1;
            }
            ArrayField::Capability => {
                if self.capability_count >= MAX_CAPABILITY_REQUESTS {
                    return Err(ParseError::new(
                        ParseErrorKind::InvalidFieldValue,
                        token_loc,
                        Some(field),
                        ParseErrorDetail::TooManyArrayItems,
                    ));
                }
                let request = parse_capability_request(s, content_loc, field)?;
                self.capability_buf[self.capability_count as usize] = Some(request);
                self.capability_count += 1;
            }
        }
        Ok(())
    }

    /// Validate required fields and assemble the parts common to V1 and V2.
    fn common_parts(&self) -> Result<CommonParts, ParseError> {
        let eoi = self.eof;
        let mv = self.manifest_version.ok_or_else(|| {
            ParseError::simple(
                ParseErrorKind::MissingManifestVersion,
                eoi,
                Some(SourceField::ManifestVersion),
            )
        })?;
        let cid = req(self.component_id, eoi, SourceField::ComponentId)?;
        let cv = req(self.component_version, eoi, SourceField::ComponentVersion)?;
        let arch = req(self.architecture, eoi, SourceField::Architecture)?;
        let be = req(self.execution_backend, eoi, SourceField::ExecutionBackend)?;
        if !self.entrypoint_table_seen {
            return Err(ParseError::simple(
                ParseErrorKind::MissingField,
                eoi,
                Some(SourceField::EntrypointTable),
            ));
        }
        let ek = req(self.entrypoint_kind, eoi, SourceField::EntrypointKind)?;
        let target_buf = match self.entrypoint_target {
            None => {
                return Err(ParseError::simple(
                    ParseErrorKind::MissingField,
                    eoi,
                    Some(SourceField::EntrypointTarget),
                ));
            }
            Some(b) => b,
        };
        let et = core::str::from_utf8(&target_buf[..self.entrypoint_target_len as usize]).map_err(
            |_| {
                ParseError::simple(
                    ParseErrorKind::InvalidFieldValue,
                    self.target_loc,
                    Some(SourceField::EntrypointTarget),
                )
            },
        )?;
        // Empty string is present but invalid.
        let entry = SourceEntrypoint::from_kind_target(ek, et).map_err(|e| {
            map_id_err(
                e,
                &ParsedValue {
                    kind: ValueKind::String(et),
                    token_location: self.target_loc,
                    content_location: Some(self.target_loc),
                },
                SourceField::EntrypointTarget,
            )
        })?;
        Ok(CommonParts {
            mv,
            cid,
            display_name: self.display_name,
            cv,
            arch,
            be,
            entry,
            memory_limit: self.memory_limit,
            cpu_limit: self.cpu_limit,
            storage_limit: self.storage_limit,
        })
    }

    /// Build the bounded V2 declarations from the collected array buffers.
    ///
    /// Returns a `Result`: no internal inconsistency is ever turned into an
    /// empty declaration (no silent fallback). The `[0..count]` slots are
    /// `Some` by construction (`array_add` stores then increments, and rejects
    /// the `MAX + 1`-th item), so the dense prefix is extracted in order
    /// without filtering. Any (unreachable) structural inconsistency surfaces
    /// as a deterministic `ParseError`, never as data loss.
    fn build_declarations(&self) -> Result<ServiceDependencyDeclarations, ParseError> {
        let provided = build_provided(&self.provided_buf, self.provided_count)
            .map_err(|e| decl_build_err(e, self.eof))?;
        let required = build_required(&self.required_buf, self.required_count)
            .map_err(|e| decl_build_err(e, self.eof))?;
        Ok(ServiceDependencyDeclarations::new(provided, required))
    }

    /// Build the bounded V3 capability-request declarations from the dense
    /// parser buffer without filtering or changing source order.
    fn build_capability_declarations(&self) -> Result<CapabilityRequestDeclarations, ParseError> {
        let count = self.capability_count as usize;
        if count > MAX_CAPABILITY_REQUESTS as usize {
            return Err(ParseError::new(
                ParseErrorKind::InvalidFieldValue,
                self.eof,
                Some(SourceField::CapabilityRequests),
                ParseErrorDetail::TooManyArrayItems,
            ));
        }
        if count == 0 {
            return CapabilityRequestDeclarations::try_from_slice(&[]).map_err(|_| {
                ParseError::new(
                    ParseErrorKind::InvalidFieldValue,
                    self.eof,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::TooManyArrayItems,
                )
            });
        }
        let first = self.capability_buf[0].ok_or_else(|| {
            ParseError::new(
                ParseErrorKind::InvalidFieldValue,
                self.eof,
                Some(SourceField::CapabilityRequests),
                ParseErrorDetail::TooManyArrayItems,
            )
        })?;
        let mut dense = [first; MAX_CAPABILITY_REQUESTS as usize];
        let mut i = 0usize;
        while i < count {
            dense[i] = self.capability_buf[i].ok_or_else(|| {
                ParseError::new(
                    ParseErrorKind::InvalidFieldValue,
                    self.eof,
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::TooManyArrayItems,
                )
            })?;
            i += 1;
        }
        CapabilityRequestDeclarations::try_from_slice(&dense[..count]).map_err(|_| {
            ParseError::new(
                ParseErrorKind::InvalidFieldValue,
                self.eof,
                Some(SourceField::CapabilityRequests),
                ParseErrorDetail::TooManyArrayItems,
            )
        })
    }

    fn finish_v1(self) -> Result<SourceManifest, ParseError> {
        let eoi = self.eof;
        if let Some(af) = self.array_field {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                eoi,
                Some(array_field_source(af)),
                ParseErrorDetail::ArrayUnterminated,
            ));
        }
        let cp = self.common_parts()?;
        let kind_loc = self.kind_loc;
        SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: cp.mv,
            component_id: cp.cid,
            display_name: cp.display_name,
            component_version: cp.cv,
            architecture: cp.arch,
            execution_backend: cp.be,
            entrypoint: cp.entry,
            memory_limit: cp.memory_limit,
            cpu_limit: cp.cpu_limit,
            storage_limit: cp.storage_limit,
        })
        .map_err(|e| map_source_err(e, eoi, kind_loc))
    }

    fn finish_document(self) -> Result<ParsedSourceManifest, ParseError> {
        let eoi = self.eof;
        if let Some(af) = self.array_field {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                eoi,
                Some(array_field_source(af)),
                ParseErrorDetail::ArrayUnterminated,
            ));
        }
        let cp = self.common_parts()?;
        let kind_loc = self.kind_loc;
        if cp.mv.major() == 1 && cp.mv.minor() == 0 {
            let m = SourceManifest::try_from_parts(SourceManifestParts {
                manifest_version: cp.mv,
                component_id: cp.cid,
                display_name: cp.display_name,
                component_version: cp.cv,
                architecture: cp.arch,
                execution_backend: cp.be,
                entrypoint: cp.entry,
                memory_limit: cp.memory_limit,
                cpu_limit: cp.cpu_limit,
                storage_limit: cp.storage_limit,
            })
            .map_err(|e| map_source_err(e, eoi, kind_loc))?;
            Ok(ParsedSourceManifest::V1(m))
        } else if cp.mv.major() == 2 && cp.mv.minor() == 0 {
            let service_dependencies = self.build_declarations()?;
            let m = SourceManifestV2::try_from_parts(SourceManifestV2Parts {
                manifest_version: cp.mv,
                component_id: cp.cid,
                display_name: cp.display_name,
                component_version: cp.cv,
                architecture: cp.arch,
                execution_backend: cp.be,
                entrypoint: cp.entry,
                memory_limit: cp.memory_limit,
                cpu_limit: cp.cpu_limit,
                storage_limit: cp.storage_limit,
                service_dependencies,
            })
            .map_err(|e| match e {
                crate::component::types::SourceManifestV2Error::UnsupportedManifestVersion => {
                    ParseError::simple(
                        ParseErrorKind::UnsupportedManifestVersion,
                        eoi,
                        Some(SourceField::ManifestVersion),
                    )
                }
                crate::component::types::SourceManifestV2Error::BackendEntrypointMismatch => {
                    ParseError::simple(
                        ParseErrorKind::BackendEntrypointMismatch,
                        kind_loc,
                        Some(SourceField::EntrypointKind),
                    )
                }
            })?;
            Ok(ParsedSourceManifest::V2(m))
        } else {
            let service_dependencies = self.build_declarations()?;
            let capability_requests = self.build_capability_declarations()?;
            let m = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
                manifest_version: cp.mv,
                component_id: cp.cid,
                display_name: cp.display_name,
                component_version: cp.cv,
                architecture: cp.arch,
                execution_backend: cp.be,
                entrypoint: cp.entry,
                memory_limit: cp.memory_limit,
                cpu_limit: cp.cpu_limit,
                storage_limit: cp.storage_limit,
                service_dependencies,
                capability_requests,
            })
            .map_err(|e| match e {
                crate::component::types::SourceManifestV3Error::UnsupportedManifestVersion => {
                    ParseError::simple(
                        ParseErrorKind::UnsupportedManifestVersion,
                        eoi,
                        Some(SourceField::ManifestVersion),
                    )
                }
                crate::component::types::SourceManifestV3Error::BackendEntrypointMismatch => {
                    ParseError::simple(
                        ParseErrorKind::BackendEntrypointMismatch,
                        kind_loc,
                        Some(SourceField::EntrypointKind),
                    )
                }
            })?;
            Ok(ParsedSourceManifest::V3(m))
        }
    }
}

impl ParsedValue<'_> {
    fn content_or_token(&self) -> SourceLocation {
        self.content_location.unwrap_or(self.token_location)
    }
}

fn req<T: Copy>(v: Option<T>, eoi: SourceLocation, field: SourceField) -> Result<T, ParseError> {
    v.ok_or_else(|| ParseError::simple(ParseErrorKind::MissingField, eoi, Some(field)))
}

/// Map a `SourceManifestError` (V1) to a `ParseError`.
fn map_source_err(
    e: crate::component::types::SourceManifestError,
    eoi: SourceLocation,
    kind_loc: SourceLocation,
) -> ParseError {
    match e {
        crate::component::types::SourceManifestError::UnsupportedManifestVersion => {
            ParseError::simple(
                ParseErrorKind::UnsupportedManifestVersion,
                eoi,
                Some(SourceField::ManifestVersion),
            )
        }
        crate::component::types::SourceManifestError::BackendEntrypointMismatch => {
            ParseError::simple(
                ParseErrorKind::BackendEntrypointMismatch,
                kind_loc,
                Some(SourceField::EntrypointKind),
            )
        }
    }
}

/// The source field for an open array.
fn array_field_source(af: ArrayField) -> SourceField {
    match af {
        ArrayField::Provided => SourceField::ProvidedServices,
        ArrayField::Required => SourceField::RequiredDependencies,
        ArrayField::Capability => SourceField::CapabilityRequests,
    }
}

/// Private structural failure for V2 declaration construction.
///
/// Not a public diagnostic variant: these represent internal invariants that
/// the bounded parser upholds (count within bounds and the dense prefix fully
/// populated). They are surfaced deterministically rather than as silent data
/// loss; in practice every variant is unreachable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeclBuildFail {
    /// Provided count exceeded the bounded maximum.
    ProvidedOverflow,
    /// Required count exceeded the bounded maximum.
    RequiredOverflow,
    /// A `provided_services` slot inside the dense prefix was unexpectedly empty.
    ProvidedSlotEmpty,
    /// A `required_dependencies` slot inside the dense prefix was unexpectedly empty.
    RequiredSlotEmpty,
}

/// Map a private construction failure onto a deterministic `ParseError`.
fn decl_build_err(e: DeclBuildFail, eoi: SourceLocation) -> ParseError {
    let field = match e {
        DeclBuildFail::ProvidedOverflow | DeclBuildFail::ProvidedSlotEmpty => {
            SourceField::ProvidedServices
        }
        DeclBuildFail::RequiredOverflow | DeclBuildFail::RequiredSlotEmpty => {
            SourceField::RequiredDependencies
        }
    };
    ParseError::new(
        ParseErrorKind::InvalidFieldValue,
        eoi,
        Some(field),
        ParseErrorDetail::TooManyArrayItems,
    )
}

/// Build the bounded `provided_services` declarations from the dense buffer
/// prefix.
///
/// Invariants enforced without `unwrap`/`expect`/`panic!`/`unreachable!`:
/// * `count` never exceeds [`MAX_PROVIDED_SERVICES`] (`array_add` guard);
/// * every slot in `[0..count]` is `Some` (store-then-increment).
///
/// The dense prefix is copied in order into a fixed array and handed to
/// `try_from_exact_iter` with an exact length of `count`; nothing is filtered
/// and order/duplicates are preserved. A violated invariant yields
/// [`DeclBuildFail`], never an empty declaration.
fn build_provided(
    buf: &[Option<ServiceId>; MAX_PROVIDED_SERVICES as usize],
    count: u8,
) -> Result<ProvidedServiceDeclarations, DeclBuildFail> {
    let c = count as usize;
    if c > MAX_PROVIDED_SERVICES as usize {
        return Err(DeclBuildFail::ProvidedOverflow);
    }
    if c == 0 {
        // Empty declaration; cannot fail (0 <= MAX), but no `unwrap`.
        return ProvidedServiceDeclarations::try_from_exact_iter(core::iter::empty())
            .map_err(|_| DeclBuildFail::ProvidedOverflow);
    }
    let first = match buf[0] {
        Some(v) => v,
        None => return Err(DeclBuildFail::ProvidedSlotEmpty),
    };
    let mut dense = [first; MAX_PROVIDED_SERVICES as usize];
    let mut i = 0usize;
    while i < c {
        dense[i] = match buf[i] {
            Some(v) => v,
            None => return Err(DeclBuildFail::ProvidedSlotEmpty),
        };
        i += 1;
    }
    ProvidedServiceDeclarations::try_from_exact_iter(dense[..c].iter().copied())
        .map_err(|_| DeclBuildFail::ProvidedOverflow)
}

/// Build the bounded `required_dependencies` declarations from the dense buffer
/// prefix. See [`build_provided`] for the invariant contract.
fn build_required(
    buf: &[Option<DependencyId>; MAX_REQUIRED_DEPENDENCIES as usize],
    count: u8,
) -> Result<RequiredDependencyDeclarations, DeclBuildFail> {
    let c = count as usize;
    if c > MAX_REQUIRED_DEPENDENCIES as usize {
        return Err(DeclBuildFail::RequiredOverflow);
    }
    if c == 0 {
        return RequiredDependencyDeclarations::try_from_exact_iter(core::iter::empty())
            .map_err(|_| DeclBuildFail::RequiredOverflow);
    }
    let first = match buf[0] {
        Some(v) => v,
        None => return Err(DeclBuildFail::RequiredSlotEmpty),
    };
    let mut dense = [first; MAX_REQUIRED_DEPENDENCIES as usize];
    let mut i = 0usize;
    while i < c {
        dense[i] = match buf[i] {
            Some(v) => v,
            None => return Err(DeclBuildFail::RequiredSlotEmpty),
        };
        i += 1;
    }
    RequiredDependencyDeclarations::try_from_exact_iter(dense[..c].iter().copied())
        .map_err(|_| DeclBuildFail::RequiredOverflow)
}

/// Parse a required-dependency element string of the form
/// `service:<ServiceId>` or `component:<ComponentId>`.
fn parse_dependency(
    s: &str,
    content_loc: SourceLocation,
    field: SourceField,
) -> Result<DependencyId, ParseError> {
    const SVC: &str = "service:";
    const CMP: &str = "component:";
    if let Some(rest) = s.strip_prefix(SVC) {
        if rest.is_empty() {
            return Err(ParseError::new(
                ParseErrorKind::InvalidFieldValue,
                loc_at_content(content_loc, SVC.len() as u16),
                Some(field),
                ParseErrorDetail::MissingDependencyId,
            ));
        }
        let base = loc_at_content(content_loc, SVC.len() as u16);
        let sid = ServiceId::new(rest).map_err(|e| {
            map_id_err(
                e,
                &ParsedValue {
                    kind: ValueKind::String(rest),
                    token_location: base,
                    content_location: Some(base),
                },
                field,
            )
        })?;
        Ok(DependencyId::from_service(sid))
    } else if let Some(rest) = s.strip_prefix(CMP) {
        if rest.is_empty() {
            return Err(ParseError::new(
                ParseErrorKind::InvalidFieldValue,
                loc_at_content(content_loc, CMP.len() as u16),
                Some(field),
                ParseErrorDetail::MissingDependencyId,
            ));
        }
        let base = loc_at_content(content_loc, CMP.len() as u16);
        let cid = ComponentId::new(rest).map_err(|e| {
            map_id_err(
                e,
                &ParsedValue {
                    kind: ValueKind::String(rest),
                    token_location: base,
                    content_location: Some(base),
                },
                field,
            )
        })?;
        Ok(DependencyId::from_component(cid))
    } else {
        let d = dependency_diverge(s);
        Err(ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(content_loc, d as u16),
            Some(field),
            ParseErrorDetail::UnknownDependencyKind,
        ))
    }
}

/// First byte index where `s` matches neither `service:` nor `component:`.
fn dependency_diverge(s: &str) -> usize {
    let svc = b"service:";
    let cmp = b"component:";
    let sb = s.as_bytes();
    let mut d = 0usize;
    while d < sb.len() {
        let ms = d < svc.len() && sb[d] == svc[d];
        let mc = d < cmp.len() && sb[d] == cmp[d];
        if !ms && !mc {
            return d;
        }
        d += 1;
    }
    d
}

/// Split one capability request into bounded colon-delimited byte spans.
/// The parser never allocates or accepts more than the fixed span table.
fn capability_segments(s: &str) -> ([(usize, usize); 5], u8) {
    let bytes = s.as_bytes();
    let mut spans = [(0usize, 0usize); 5];
    let mut start = 0usize;
    let mut count = 1u8;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b':' {
            if count <= 5 {
                spans[(count - 1) as usize] = (start, i);
            }
            count = count.saturating_add(1);
            start = i + 1;
        }
        i += 1;
    }
    if count <= 5 {
        spans[(count - 1) as usize] = (start, bytes.len());
    }
    (spans, count)
}

fn capability_segment<'a>(s: &'a str, spans: &[(usize, usize); 5], index: usize) -> &'a str {
    let (start, end) = spans[index];
    &s[start..end]
}

fn capability_segment_start(s: &str, index: usize) -> usize {
    let bytes = s.as_bytes();
    let mut segment = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if segment == index {
            return i;
        }
        if bytes[i] == b':' {
            segment += 1;
        }
        i += 1;
    }
    bytes.len()
}

fn capability_error(
    content_loc: SourceLocation,
    byte_offset: usize,
    field: SourceField,
    detail: ParseErrorDetail,
) -> ParseError {
    ParseError::new(
        ParseErrorKind::InvalidFieldValue,
        loc_at_content(content_loc, byte_offset as u16),
        Some(field),
        detail,
    )
}

/// Parse one exact, lowercase ASCII capability request element.
fn parse_capability_request(
    s: &str,
    content_loc: SourceLocation,
    field: SourceField,
) -> Result<CapabilityRequest, ParseError> {
    let (spans, count) = capability_segments(s);
    let class = capability_segment(s, &spans, 0);
    let expected = match class {
        "filesystem" => 3,
        "network" => 4,
        "device" => 3,
        "service" => 3,
        "compute" => 3,
        _ => {
            return Err(capability_error(
                content_loc,
                0,
                field,
                ParseErrorDetail::UnknownCapabilityClass,
            ))
        }
    };
    if count != expected {
        let offset = if count < expected {
            s.len()
        } else {
            capability_segment_start(s, expected as usize)
        };
        return Err(capability_error(
            content_loc,
            offset,
            field,
            ParseErrorDetail::CapabilitySegmentCountMismatch,
        ));
    }

    match class {
        "filesystem" => {
            let scope_start = spans[1].0;
            let scope = match capability_segment(s, &spans, 1) {
                "component-data" => FilesystemScope::ComponentData,
                "component-cache" => FilesystemScope::ComponentCache,
                "temporary" => FilesystemScope::Temporary,
                "shared-data" => FilesystemScope::SharedData,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        scope_start,
                        field,
                        ParseErrorDetail::UnknownFilesystemScope,
                    ))
                }
            };
            let access = match capability_segment(s, &spans, 2) {
                "read-only" => FilesystemAccess::ReadOnly,
                "read-write" => FilesystemAccess::ReadWrite,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[2].0,
                        field,
                        ParseErrorDetail::UnknownFilesystemAccess,
                    ))
                }
            };
            Ok(CapabilityRequest::Filesystem(
                FilesystemCapabilityRequest::new(scope, access),
            ))
        }
        "network" => {
            let scope = match capability_segment(s, &spans, 1) {
                "loopback" => NetworkScope::Loopback,
                "local-network" => NetworkScope::LocalNetwork,
                "internet" => NetworkScope::Internet,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[1].0,
                        field,
                        ParseErrorDetail::UnknownNetworkScope,
                    ))
                }
            };
            let protocol = match capability_segment(s, &spans, 2) {
                "tcp" => NetworkProtocol::Tcp,
                "udp" => NetworkProtocol::Udp,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[2].0,
                        field,
                        ParseErrorDetail::UnknownNetworkProtocol,
                    ))
                }
            };
            let operation = match capability_segment(s, &spans, 3) {
                "connect" => NetworkOperation::Connect,
                "listen" => NetworkOperation::Listen,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[3].0,
                        field,
                        ParseErrorDetail::UnknownNetworkOperation,
                    ))
                }
            };
            Ok(CapabilityRequest::Network(NetworkCapabilityRequest::new(
                scope, protocol, operation,
            )))
        }
        "device" => {
            let device_class = match capability_segment(s, &spans, 1) {
                "display" => DeviceClass::Display,
                "human-input" => DeviceClass::HumanInput,
                "audio-input" => DeviceClass::AudioInput,
                "audio-output" => DeviceClass::AudioOutput,
                "camera" => DeviceClass::Camera,
                "removable-storage" => DeviceClass::RemovableStorage,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[1].0,
                        field,
                        ParseErrorDetail::UnknownDeviceClass,
                    ))
                }
            };
            let access = match capability_segment(s, &spans, 2) {
                "shared" => DeviceAccess::Shared,
                "exclusive" => DeviceAccess::Exclusive,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[2].0,
                        field,
                        ParseErrorDetail::UnknownDeviceAccess,
                    ))
                }
            };
            Ok(CapabilityRequest::Device(DeviceCapabilityRequest::new(
                device_class,
                access,
            )))
        }
        "service" => {
            let service_start = spans[1].0;
            let service_text = capability_segment(s, &spans, 1);
            let service_base = loc_at_content(content_loc, service_start as u16);
            let service_id = ServiceId::new(service_text).map_err(|e| {
                let mapped = map_id_err(
                    e,
                    &ParsedValue {
                        kind: ValueKind::String(service_text),
                        token_location: service_base,
                        content_location: Some(service_base),
                    },
                    field,
                );
                ParseError::new(
                    ParseErrorKind::InvalidFieldValue,
                    mapped.location(),
                    Some(field),
                    ParseErrorDetail::InvalidCapabilityServiceId,
                )
            })?;
            let operation = match capability_segment(s, &spans, 2) {
                "invoke" => ServiceOperation::Invoke,
                "subscribe" => ServiceOperation::Subscribe,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[2].0,
                        field,
                        ParseErrorDetail::UnknownServiceOperation,
                    ))
                }
            };
            Ok(CapabilityRequest::Service(ServiceCapabilityRequest::new(
                service_id, operation,
            )))
        }
        "compute" => {
            let accelerator = match capability_segment(s, &spans, 1) {
                "gpu" => AcceleratorClass::Gpu,
                "npu" => AcceleratorClass::Npu,
                "dsp" => AcceleratorClass::Dsp,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[1].0,
                        field,
                        ParseErrorDetail::UnknownAcceleratorClass,
                    ))
                }
            };
            let access = match capability_segment(s, &spans, 2) {
                "shared" => ComputeAccess::Shared,
                "exclusive" => ComputeAccess::Exclusive,
                _ => {
                    return Err(capability_error(
                        content_loc,
                        spans[2].0,
                        field,
                        ParseErrorDetail::UnknownComputeAccess,
                    ))
                }
            };
            Ok(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                accelerator,
                access,
            )))
        }
        _ => Err(capability_error(
            content_loc,
            0,
            field,
            ParseErrorDetail::UnknownCapabilityClass,
        )),
    }
}

fn classify_root_key(key: &str) -> Option<SourceField> {
    Some(match key {
        "manifest_version" => SourceField::ManifestVersion,
        "component_id" => SourceField::ComponentId,
        "display_name" => SourceField::DisplayName,
        "component_version" => SourceField::ComponentVersion,
        "architecture" => SourceField::Architecture,
        "execution_backend" => SourceField::ExecutionBackend,
        "memory_limit_bytes" => SourceField::MemoryLimitBytes,
        "cpu_limit_millicores" => SourceField::CpuLimitMillicores,
        "storage_limit_bytes" => SourceField::StorageLimitBytes,
        _ => return None,
    })
}

fn field_bit(f: SourceField) -> u32 {
    match f {
        SourceField::ManifestVersion => F_MV,
        SourceField::ComponentId => F_CID,
        SourceField::DisplayName => F_DN,
        SourceField::ComponentVersion => F_CV,
        SourceField::Architecture => F_ARCH,
        SourceField::ExecutionBackend => F_BE,
        SourceField::MemoryLimitBytes => F_MEM,
        SourceField::CpuLimitMillicores => F_CPU,
        SourceField::StorageLimitBytes => F_STOR,
        SourceField::EntrypointKind => F_EK,
        SourceField::EntrypointTarget => F_ET,
        SourceField::ProvidedServices => F_PSVC,
        SourceField::RequiredDependencies => F_RDEP,
        SourceField::CapabilityRequests => F_CAP,
        SourceField::EntrypointTable => 0,
    }
}

fn expect_string<'a>(pv: &ParsedValue<'a>, field: SourceField) -> Result<&'a str, ParseError> {
    match pv.kind {
        ValueKind::String(s) => Ok(s),
        ValueKind::Integer { .. } => Err(ParseError::simple(
            ParseErrorKind::InvalidString,
            pv.token_location,
            Some(field),
        )),
    }
}

fn integer_digits<'a>(pv: &ParsedValue<'a>, field: SourceField) -> Result<&'a [u8], ParseError> {
    match pv.kind {
        ValueKind::Integer { digits } => Ok(digits),
        ValueKind::String(_) => Err(ParseError::simple(
            ParseErrorKind::InvalidInteger,
            pv.token_location,
            Some(field),
        )),
    }
}

fn expect_u64(pv: &ParsedValue<'_>, field: SourceField) -> Result<u64, ParseError> {
    let digits = integer_digits(pv, field)?;
    parse_digits_u64(digits, pv.token_location, field)
}

fn expect_u32_from_integer(pv: &ParsedValue<'_>, field: SourceField) -> Result<u32, ParseError> {
    let digits = integer_digits(pv, field)?;
    parse_digits_u32(digits, pv.token_location, field)
}

/// Convert a validated digit slice to `u32`, locating the first overflowing digit.
fn parse_digits_u32(
    digits: &[u8],
    token_location: SourceLocation,
    field: SourceField,
) -> Result<u32, ParseError> {
    let mut val: u32 = 0;
    for (i, &c) in digits.iter().enumerate() {
        let d = (c - b'0') as u32;
        match val.checked_mul(10).and_then(|x| x.checked_add(d)) {
            Some(v) => val = v,
            None => {
                return Err(ParseError::simple(
                    ParseErrorKind::IntegerOverflow,
                    SourceLocation::new(
                        token_location.offset.saturating_add(i as u32),
                        token_location.line,
                        token_location.column.saturating_add(i as u16),
                    ),
                    Some(field),
                ));
            }
        }
    }
    Ok(val)
}

/// Convert a validated digit slice to `u64`, locating the first overflowing digit.
fn parse_digits_u64(
    digits: &[u8],
    token_location: SourceLocation,
    field: SourceField,
) -> Result<u64, ParseError> {
    let mut val: u64 = 0;
    for (i, &c) in digits.iter().enumerate() {
        let d = (c - b'0') as u64;
        match val.checked_mul(10).and_then(|x| x.checked_add(d)) {
            Some(v) => val = v,
            None => {
                return Err(ParseError::simple(
                    ParseErrorKind::IntegerOverflow,
                    SourceLocation::new(
                        token_location.offset.saturating_add(i as u32),
                        token_location.line,
                        token_location.column.saturating_add(i as u16),
                    ),
                    Some(field),
                ));
            }
        }
    }
    Ok(val)
}

fn loc_at_content(base: SourceLocation, local: u16) -> SourceLocation {
    SourceLocation::new(
        base.offset.saturating_add(local as u32),
        base.line,
        base.column.saturating_add(local),
    )
}

fn map_id_err(e: IdError, pv: &ParsedValue<'_>, field: SourceField) -> ParseError {
    let base = pv.content_or_token();
    match e {
        IdError::InvalidCharacter { index, .. }
        | IdError::InvalidHyphen { index }
        | IdError::InvalidSegmentStart { index, .. }
        | IdError::EmptySegment { index, .. }
        | IdError::DotSegment { index, .. } => ParseError::simple(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(base, index),
            Some(field),
        ),
        IdError::TotalTooLong { max, .. } => ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(base, max),
            Some(field),
            ParseErrorDetail::ValueTooLong,
        ),
        _ => ParseError::simple(ParseErrorKind::InvalidFieldValue, base, Some(field)),
    }
}

fn map_version_err(e: VersionError, pv: &ParsedValue<'_>, field: SourceField) -> ParseError {
    let base = pv.content_or_token();
    let kind = match field {
        SourceField::ManifestVersion => ParseErrorKind::InvalidManifestVersion,
        _ => ParseErrorKind::InvalidFieldValue,
    };
    match e {
        VersionError::InvalidCharacter { index, .. } => {
            ParseError::simple(kind, loc_at_content(base, index), Some(field))
        }
        VersionError::TooLong { max, .. } => ParseError::new(
            kind,
            loc_at_content(base, max),
            Some(field),
            ParseErrorDetail::ValueTooLong,
        ),
        _ => ParseError::simple(kind, base, Some(field)),
    }
}

fn map_display_err(e: DisplayNameError, pv: &ParsedValue<'_>, field: SourceField) -> ParseError {
    let base = pv.content_or_token();
    match e {
        DisplayNameError::ForbiddenAsciiControl { index, .. } => ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(base, index),
            Some(field),
            ParseErrorDetail::DisplayAsciiControl,
        ),
        DisplayNameError::ForbiddenCodePoint { index, .. } => ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(base, index),
            Some(field),
            ParseErrorDetail::DisplayForbiddenCodePoint,
        ),
        DisplayNameError::ForbiddenLineBreak { index, .. } => ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(base, index),
            Some(field),
            ParseErrorDetail::DisplayLineBreak,
        ),
        DisplayNameError::TooLong { max, .. } => ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            loc_at_content(base, max),
            Some(field),
            ParseErrorDetail::ValueTooLong,
        ),
        _ => ParseError::simple(ParseErrorKind::InvalidFieldValue, base, Some(field)),
    }
}

fn parse_value<'a>(
    region: &'a [u8],
    line_offset: u32,
    line: u32,
    region_rel: u16,
    field: SourceField,
) -> Result<ParsedValue<'a>, ParseError> {
    let start = skip_ws_idx(region, 0);
    if start >= region.len() {
        return Err(ParseError::simple(
            ParseErrorKind::UnexpectedSyntax,
            SourceLocation::at_line(line_offset, line, region_rel),
            Some(field),
        ));
    }
    let token_rel = region_rel.saturating_add(start as u16);
    let token_loc = SourceLocation::at_line(line_offset, line, token_rel);
    let b = region[start];
    if b == b'{' {
        return Err(ParseError::new(
            ParseErrorKind::UnexpectedSyntax,
            token_loc,
            Some(field),
            ParseErrorDetail::InlineTable,
        ));
    }
    if b == b'[' {
        return Err(ParseError::new(
            ParseErrorKind::UnexpectedSyntax,
            token_loc,
            Some(field),
            ParseErrorDetail::Array,
        ));
    }
    if b == b'\'' {
        return Err(ParseError::new(
            ParseErrorKind::UnexpectedSyntax,
            token_loc,
            Some(field),
            ParseErrorDetail::LiteralString,
        ));
    }
    if b == b'"' {
        return parse_basic_string(region, start, line_offset, line, region_rel, field);
    }
    parse_integer(region, start, line_offset, line, region_rel, field)
}

fn parse_basic_string<'a>(
    region: &'a [u8],
    start: usize,
    line_offset: u32,
    line: u32,
    region_rel: u16,
    field: SourceField,
) -> Result<ParsedValue<'a>, ParseError> {
    let token_loc = SourceLocation::at_line(line_offset, line, region_rel + start as u16);
    let content_loc = SourceLocation::at_line(line_offset, line, region_rel + start as u16 + 1);
    if start + 2 < region.len() && region[start + 1] == b'"' && region[start + 2] == b'"' {
        return Err(ParseError::new(
            ParseErrorKind::UnexpectedSyntax,
            token_loc,
            Some(field),
            ParseErrorDetail::MultilineString,
        ));
    }
    let mut i = start + 1;
    while i < region.len() {
        let c = region[i];
        if c == b'\\' {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedSyntax,
                SourceLocation::at_line(line_offset, line, region_rel + i as u16),
                Some(field),
                ParseErrorDetail::EscapeNotAllowed,
            ));
        }
        if c == b'"' {
            let inner = core::str::from_utf8(&region[start + 1..i]).map_err(|_| {
                ParseError::simple(ParseErrorKind::InvalidUtf8, content_loc, Some(field))
            })?;
            let mut j = i + 1;
            while j < region.len() && (region[j] == b' ' || region[j] == b'\t') {
                j += 1;
            }
            if j < region.len() && region[j] != b'#' {
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::at_line(line_offset, line, region_rel + j as u16),
                    Some(field),
                    ParseErrorDetail::TrailingGarbage,
                ));
            }
            return Ok(ParsedValue {
                kind: ValueKind::String(inner),
                token_location: token_loc,
                content_location: Some(content_loc),
            });
        }
        if c == b'\n' || c == b'\r' {
            return Err(ParseError::new(
                ParseErrorKind::InvalidString,
                SourceLocation::at_line(line_offset, line, region_rel + i as u16),
                Some(field),
                ParseErrorDetail::UnterminatedString,
            ));
        }
        i += 1;
    }
    Err(ParseError::new(
        ParseErrorKind::InvalidString,
        token_loc,
        Some(field),
        ParseErrorDetail::UnterminatedString,
    ))
}

fn parse_integer(
    region: &[u8],
    start: usize,
    line_offset: u32,
    line: u32,
    region_rel: u16,
    field: SourceField,
) -> Result<ParsedValue<'_>, ParseError> {
    let token_loc = SourceLocation::at_line(line_offset, line, region_rel + start as u16);
    let b0 = region[start];
    if b0 == b'-' || b0 == b'+' {
        return Err(ParseError::new(
            ParseErrorKind::InvalidInteger,
            token_loc,
            Some(field),
            ParseErrorDetail::IntegerSign,
        ));
    }
    if b0 == b'0' && start + 1 < region.len() {
        let n = region[start + 1];
        if matches!(n, b'x' | b'X' | b'o' | b'O' | b'b' | b'B') {
            return Err(ParseError::new(
                ParseErrorKind::InvalidInteger,
                token_loc,
                Some(field),
                ParseErrorDetail::AlternativeBase,
            ));
        }
        if n.is_ascii_digit() {
            return Err(ParseError::new(
                ParseErrorKind::InvalidInteger,
                token_loc,
                Some(field),
                ParseErrorDetail::LeadingZero,
            ));
        }
    }
    // Lexical scan only: do not accumulate into a fixed-width integer domain.
    // Destination-width conversion (u32/u64) owns overflow semantics.
    let mut i = start;
    let mut digit_count = 0u32;
    while i < region.len() {
        let c = region[i];
        if c.is_ascii_digit() {
            digit_count = digit_count.saturating_add(1);
            i += 1;
            continue;
        }
        if matches!(c, b'_' | b'.' | b'e' | b'E') {
            return Err(ParseError::new(
                ParseErrorKind::InvalidInteger,
                SourceLocation::at_line(line_offset, line, region_rel + i as u16),
                Some(field),
                ParseErrorDetail::NonDecimalInteger,
            ));
        }
        break;
    }
    if digit_count == 0 {
        return Err(ParseError::new(
            ParseErrorKind::InvalidInteger,
            token_loc,
            Some(field),
            ParseErrorDetail::EmptyInteger,
        ));
    }
    let mut j = i;
    while j < region.len() && (region[j] == b' ' || region[j] == b'\t') {
        j += 1;
    }
    if j < region.len() && region[j] != b'#' {
        return Err(ParseError::new(
            ParseErrorKind::UnexpectedSyntax,
            SourceLocation::at_line(line_offset, line, region_rel + j as u16),
            Some(field),
            ParseErrorDetail::TrailingAfterInteger,
        ));
    }
    Ok(ParsedValue {
        kind: ValueKind::Integer {
            digits: &region[start..i],
        },
        token_location: token_loc,
        content_location: None,
    })
}

fn skip_ws_idx(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    i
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let mut s = 0usize;
    let mut e = bytes.len();
    while s < e && (bytes[s] == b' ' || bytes[s] == b'\t') {
        s += 1;
    }
    while e > s && (bytes[e - 1] == b' ' || bytes[e - 1] == b'\t') {
        e -= 1;
    }
    &bytes[s..e]
}

/// True when `bytes` (a trimmed line inside an open array) begins with a valid
/// bare key followed by optional horizontal whitespace and `=` — i.e. the shape
/// of a root assignment. Detected through the bare-key + `=` grammar, not a
/// loose `contains('=')`, so random text containing `=`, quoted keys, comments
/// and closing brackets are not misclassified.
fn looks_like_bare_key_assignment(bytes: &[u8]) -> bool {
    let mut k = 0usize;
    while k < bytes.len()
        && (bytes[k].is_ascii_lowercase() || bytes[k].is_ascii_digit() || bytes[k] == b'_')
    {
        k += 1;
    }
    if k == 0 || !is_bare_key(&bytes[..k]) {
        return false;
    }
    let mut w = k;
    while w < bytes.len() && (bytes[w] == b' ' || bytes[w] == b'\t') {
        w += 1;
    }
    w < bytes.len() && bytes[w] == b'='
}

fn is_bare_key(key: &[u8]) -> bool {
    if key.is_empty() || !key[0].is_ascii_lowercase() {
        return false;
    }
    for &b in &key[1..] {
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod declaration_builder_tests {
    //! Test-only exercises of the internal declaration builders
    //! (`build_provided` / `build_required`): zero, one, maximum, duplicates,
    //! and mixed dependency kinds. Also pins that structural inconsistencies
    //! surface as `DeclBuildFail` errors — never as a silent empty declaration.
    //!
    //! The crate is `no_std`/no-alloc, so these tests use fixed arrays and
    //! index access only (no `Vec`/`format!`).

    use super::*;

    fn sid(s: &str) -> ServiceId {
        ServiceId::new(s).unwrap()
    }
    fn dep_svc(s: &str) -> DependencyId {
        DependencyId::from_service(sid(s))
    }
    fn dep_cmp(s: &str) -> DependencyId {
        DependencyId::from_component(ComponentId::new(s).unwrap())
    }

    #[test]
    fn provided_zero() {
        let buf = [None; MAX_PROVIDED_SERVICES as usize];
        let d = build_provided(&buf, 0).unwrap();
        assert_eq!(d.len(), 0);
        assert!(d.is_empty());
    }

    #[test]
    fn provided_one() {
        let a = sid("org.example.a");
        let mut buf = [None; MAX_PROVIDED_SERVICES as usize];
        buf[0] = Some(a);
        let d = build_provided(&buf, 1).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d.get(0), Some(a));
        assert_eq!(d.get(1), None);
    }

    #[test]
    fn provided_max() {
        let s = sid("org.example.fill");
        let buf = [Some(s); MAX_PROVIDED_SERVICES as usize];
        let d = build_provided(&buf, MAX_PROVIDED_SERVICES).unwrap();
        assert_eq!(d.len(), MAX_PROVIDED_SERVICES);
        let mut i = 0u8;
        while i < MAX_PROVIDED_SERVICES {
            assert_eq!(d.get(i), Some(s));
            i += 1;
        }
        assert_eq!(d.get(MAX_PROVIDED_SERVICES), None);
    }

    #[test]
    fn provided_duplicates_and_order_preserved() {
        let a = sid("org.example.dup");
        let b = sid("org.example.a");
        let mut buf = [None; MAX_PROVIDED_SERVICES as usize];
        buf[0] = Some(a);
        buf[1] = Some(b);
        buf[2] = Some(a);
        let d = build_provided(&buf, 3).unwrap();
        assert_eq!(d.len(), 3);
        assert_eq!(d.get(0), Some(a));
        assert_eq!(d.get(1), Some(b));
        assert_eq!(d.get(2), Some(a));
    }

    #[test]
    fn required_zero() {
        let buf = [None; MAX_REQUIRED_DEPENDENCIES as usize];
        let d = build_required(&buf, 0).unwrap();
        assert_eq!(d.len(), 0);
        assert!(d.is_empty());
    }

    #[test]
    fn required_one() {
        let s = dep_svc("org.example.s");
        let mut buf = [None; MAX_REQUIRED_DEPENDENCIES as usize];
        buf[0] = Some(s);
        let d = build_required(&buf, 1).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d.get(0), Some(s));
    }

    #[test]
    fn required_max() {
        let s = dep_svc("org.example.fill");
        let buf = [Some(s); MAX_REQUIRED_DEPENDENCIES as usize];
        let d = build_required(&buf, MAX_REQUIRED_DEPENDENCIES).unwrap();
        assert_eq!(d.len(), MAX_REQUIRED_DEPENDENCIES);
        let mut i = 0u8;
        while i < MAX_REQUIRED_DEPENDENCIES {
            assert_eq!(d.get(i), Some(s));
            i += 1;
        }
        assert_eq!(d.get(MAX_REQUIRED_DEPENDENCIES), None);
    }

    #[test]
    fn required_mixed_kinds_and_duplicates_preserved() {
        let s = dep_svc("org.example.s");
        let c = dep_cmp("org.example.c");
        let mut buf = [None; MAX_REQUIRED_DEPENDENCIES as usize];
        buf[0] = Some(s);
        buf[1] = Some(c);
        buf[2] = Some(s);
        let d = build_required(&buf, 3).unwrap();
        assert_eq!(d.len(), 3);
        assert_eq!(d.get(0), Some(s));
        assert_eq!(d.get(1), Some(c));
        assert_eq!(d.get(2), Some(s));
    }

    #[test]
    fn provided_overflow_is_error_not_empty() {
        let buf = [None; MAX_PROVIDED_SERVICES as usize];
        // count above the maximum must fail, not silently produce empty.
        let r = build_provided(&buf, MAX_PROVIDED_SERVICES + 1);
        assert_eq!(r, Err(DeclBuildFail::ProvidedOverflow));
    }

    #[test]
    fn required_overflow_is_error_not_empty() {
        let buf = [None; MAX_REQUIRED_DEPENDENCIES as usize];
        let r = build_required(&buf, MAX_REQUIRED_DEPENDENCIES + 1);
        assert_eq!(r, Err(DeclBuildFail::RequiredOverflow));
    }

    #[test]
    fn provided_slot_empty_is_error_not_filtered() {
        // count says one item but slot 0 is empty: must be an error, never a
        // silently filtered (empty) declaration.
        let buf = [None; MAX_PROVIDED_SERVICES as usize];
        let r = build_provided(&buf, 1);
        assert_eq!(r, Err(DeclBuildFail::ProvidedSlotEmpty));
    }

    #[test]
    fn required_slot_empty_is_error_not_filtered() {
        let buf = [None; MAX_REQUIRED_DEPENDENCIES as usize];
        let r = build_required(&buf, 1);
        assert_eq!(r, Err(DeclBuildFail::RequiredSlotEmpty));
    }
}
