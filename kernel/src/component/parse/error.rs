//! Structured parse errors (owned, no_std, no input lifetimes).

/// Byte location in the source input.
///
/// - `offset`: global 0-based byte index
/// - `line`: 1-based line number
/// - `column`: 1-based **byte** column within the line
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceLocation {
    /// Global byte offset (0-based).
    pub offset: u32,
    /// 1-based line number.
    pub line: u32,
    /// 1-based byte column within the line.
    pub column: u16,
}

impl SourceLocation {
    /// Construct a location.
    pub const fn new(offset: u32, line: u32, column: u16) -> Self {
        Self {
            offset,
            line,
            column,
        }
    }

    /// Location from line start + relative byte offset within the line.
    ///
    /// `rel` is 0-based within the line; column becomes `rel + 1`.
    pub const fn at_line(line_start: u32, line: u32, rel: u16) -> Self {
        Self {
            offset: line_start.saturating_add(rel as u32),
            line,
            column: rel.saturating_add(1),
        }
    }
}

/// Logical field identity for errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceField {
    /// Schema version.
    ManifestVersion,
    /// Component identity.
    ComponentId,
    /// Display name.
    DisplayName,
    /// Component release version.
    ComponentVersion,
    /// Architecture.
    Architecture,
    /// Execution backend.
    ExecutionBackend,
    /// Memory limit bytes.
    MemoryLimitBytes,
    /// CPU millicores.
    CpuLimitMillicores,
    /// Storage limit bytes.
    StorageLimitBytes,
    /// Entrypoint table header.
    EntrypointTable,
    /// Entrypoint kind.
    EntrypointKind,
    /// Entrypoint target.
    EntrypointTarget,
    /// Schema V2: provided services array.
    ProvidedServices,
    /// Schema V2: required dependencies array.
    RequiredDependencies,
    /// Schema V3: typed capability requests array.
    CapabilityRequests,
}

/// Parse failure category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// Total input exceeds configured or hard maximum.
    InputTooLarge,
    /// A single line exceeds the line maximum.
    LineTooLong,
    /// Too many statements/assignments.
    TooManyStatements,
    /// Invalid UTF-8 in the input.
    InvalidUtf8,
    /// Bare CR (not part of CRLF).
    InvalidLineEnding,
    /// `manifest_version` missing.
    MissingManifestVersion,
    /// `manifest_version` is not the first statement.
    ManifestVersionMustBeFirst,
    /// Schema version string invalid.
    InvalidManifestVersion,
    /// Schema version not supported (only 1.0).
    UnsupportedManifestVersion,
    /// Unexpected syntax for the strict profile.
    UnexpectedSyntax,
    /// Unknown field name.
    UnknownField,
    /// Field already defined.
    DuplicateField,
    /// Table header redefined.
    TableRedefined,
    /// Required field missing after parse.
    MissingField,
    /// String value invalid.
    InvalidString,
    /// Integer value invalid.
    InvalidInteger,
    /// Integer does not fit target type.
    IntegerOverflow,
    /// Field value failed typed validation.
    InvalidFieldValue,
    /// Backend and entrypoint kind are incompatible.
    BackendEntrypointMismatch,
    /// Invalid parse limits configuration.
    InvalidLimits,
}

/// Stable structured detail for tooling (no magic bare integers in call sites).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum ParseErrorDetail {
    /// No additional detail.
    None = 0,
    /// Dotted key syntax.
    DottedKey = 10,
    /// Quoted key syntax.
    QuotedKey = 11,
    /// Root field after entrypoint table.
    RootAfterEntrypoint = 12,
    /// Inline table `{ ... }`.
    InlineTable = 20,
    /// Array value `[ ... ]`.
    Array = 21,
    /// Literal string `'...'`.
    LiteralString = 22,
    /// Multiline basic string `"""`.
    MultilineString = 23,
    /// Escape sequence in string.
    EscapeNotAllowed = 24,
    /// Trailing tokens after a value.
    TrailingGarbage = 25,
    /// Trailing tokens after integer.
    TrailingAfterInteger = 26,
    /// Unterminated string.
    UnterminatedString = 1,
    /// Sign on integer.
    IntegerSign = 2,
    /// Alternative base (hex/oct/bin).
    AlternativeBase = 3,
    /// Leading zero multi-digit integer.
    LeadingZero = 4,
    /// Underscore / float / exponent in number.
    NonDecimalInteger = 5,
    /// Empty integer token.
    EmptyInteger = 6,
    /// Unknown table name.
    UnknownTable = 7,
    /// Array-of-tables `[[`.
    ArrayOfTables = 8,
    /// Display name: forbidden ASCII control / DEL.
    DisplayAsciiControl = 30,
    /// Display name: forbidden Unicode code point (e.g. bidi).
    DisplayForbiddenCodePoint = 31,
    /// Display name: forbidden Unicode line break (U+0085/U+2028/U+2029).
    DisplayLineBreak = 32,
    /// Typed value exceeds its maximum byte length (first byte past the max).
    ValueTooLong = 33,
    /// Schema V2 array: expected `[` to open the array.
    ArrayExpected = 40,
    /// Schema V2 array: EOF reached with the array still open.
    ArrayUnterminated = 41,
    /// Schema V2 array: expected a basic-string element.
    ArrayElementExpected = 42,
    /// Schema V2 array: missing comma after an element.
    ArrayCommaRequired = 43,
    /// Schema V2 array: expected closing `]`.
    ArrayClosingBracketExpected = 44,
    /// Schema V2 array: trailing comma in single-line form.
    ArrayTrailingCommaSingleLine = 45,
    /// Schema V2 required dependency: unknown kind prefix (not `service:`/`component:`).
    UnknownDependencyKind = 46,
    /// Schema V2 required dependency: empty id after the kind prefix.
    MissingDependencyId = 47,
    /// Schema V2 array: too many items (past the bounded maximum).
    TooManyArrayItems = 48,
    /// Schema V2 array: a table header appeared inside an open array.
    ArrayTableInside = 49,
    /// Schema V2 array: a root assignment appeared inside an open array.
    ArrayAssignmentInside = 50,
    /// Schema V2 array: closing `]` with no array open.
    ArrayUnexpectedClose = 51,
    /// Schema V3: unknown capability class token.
    UnknownCapabilityClass = 52,
    /// Schema V3: capability element has the wrong segment count.
    CapabilitySegmentCountMismatch = 53,
    /// Schema V3: unknown filesystem scope token.
    UnknownFilesystemScope = 54,
    /// Schema V3: unknown filesystem access token.
    UnknownFilesystemAccess = 55,
    /// Schema V3: unknown network scope token.
    UnknownNetworkScope = 56,
    /// Schema V3: unknown network protocol token.
    UnknownNetworkProtocol = 57,
    /// Schema V3: unknown network operation token.
    UnknownNetworkOperation = 58,
    /// Schema V3: unknown device class token.
    UnknownDeviceClass = 59,
    /// Schema V3: unknown device access token.
    UnknownDeviceAccess = 60,
    /// Schema V3: service identifier failed typed validation.
    InvalidCapabilityServiceId = 61,
    /// Schema V3: unknown service operation token.
    UnknownServiceOperation = 62,
    /// Schema V3: unknown accelerator class token.
    UnknownAcceleratorClass = 63,
    /// Schema V3: unknown compute access token.
    UnknownComputeAccess = 64,
}

impl ParseErrorDetail {
    /// Stable numeric code for wire/logging.
    pub const fn code(self) -> u16 {
        self as u16
    }
}

/// Owned parse error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    kind: ParseErrorKind,
    location: SourceLocation,
    field: Option<SourceField>,
    detail: ParseErrorDetail,
}

impl ParseError {
    /// Construct an error with structured detail.
    pub const fn new(
        kind: ParseErrorKind,
        location: SourceLocation,
        field: Option<SourceField>,
        detail: ParseErrorDetail,
    ) -> Self {
        Self {
            kind,
            location,
            field,
            detail,
        }
    }

    /// Construct without detail.
    pub const fn simple(
        kind: ParseErrorKind,
        location: SourceLocation,
        field: Option<SourceField>,
    ) -> Self {
        Self::new(kind, location, field, ParseErrorDetail::None)
    }

    /// Error kind.
    pub const fn kind(&self) -> ParseErrorKind {
        self.kind
    }

    /// Source location.
    pub const fn location(&self) -> SourceLocation {
        self.location
    }

    /// Related field, if any.
    pub const fn field(&self) -> Option<SourceField> {
        self.field
    }

    /// Structured detail.
    pub const fn detail(&self) -> ParseErrorDetail {
        self.detail
    }

    /// Stable detail code (`u16`).
    pub const fn detail_code(&self) -> u16 {
        self.detail.code()
    }
}
