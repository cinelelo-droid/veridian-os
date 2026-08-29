//! Test-only human source emitter (not canonical, not for hashing).

use crate::component_manifest_types::{
    Architecture, ExecutionBackend, OptionalLimit, SourceEntrypoint, SourceManifest,
};

/// Line ending for emitted source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    /// Unix LF.
    Lf,
    /// Windows CRLF.
    Crlf,
}

/// Field to append a trailing comment to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailingCommentField {
    None,
    ManifestVersion,
    ComponentId,
    MemoryLimit,
    CpuLimit,
    StorageLimit,
    EntrypointKind,
    EntrypointTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootCommentPlacement {
    None,
    AfterComponentId,
    AfterDisplayName,
    AfterComponentVersion,
    AfterArchitecture,
    AfterExecutionBackend,
    AfterMemoryLimit,
    AfterCpuLimit,
    AfterStorageLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmitError {
    RequestedFieldAbsent(TrailingCommentField),
    RootCommentAnchorAbsent(RootCommentPlacement),
}

/// Ordering of root fields after `manifest_version` (never canonical).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootFieldOrder {
    /// Fixed schema-friendly order.
    SchemaOrder,
    /// Reverse of schema order among present fields.
    Reverse,
    /// Rotate present fields left by `n` positions.
    Rotated(u8),
}

/// Options for readable test emission.
#[derive(Debug, Clone)]
pub struct EmitOptions {
    pub line_ending: LineEnding,
    /// Space around `=` when true; tabs when false.
    pub spaces_around_eq: bool,
    /// Insert blank line before `[entrypoint]`.
    pub blank_before_entrypoint: bool,
    /// Insert comment line before `[entrypoint]`.
    pub comment_before_entrypoint: bool,
    /// Trailing comment after a specific field's line.
    pub trailing_comment_on: TrailingCommentField,
    /// Header comment line.
    pub header_comment: bool,
    /// Final newline after last line.
    pub final_newline: bool,
    /// Root field order (after MV).
    pub root_order: RootFieldOrder,
    /// Extra blank lines after MV (neutral).
    pub blank_lines_after_mv: u8,
    /// Comment-only lines after MV.
    pub comment_lines_after_mv: u8,
    pub root_comment: RootCommentPlacement,
}

impl Default for EmitOptions {
    fn default() -> Self {
        Self {
            line_ending: LineEnding::Lf,
            spaces_around_eq: true,
            blank_before_entrypoint: false,
            comment_before_entrypoint: false,
            trailing_comment_on: TrailingCommentField::None,
            header_comment: false,
            final_newline: true,
            root_order: RootFieldOrder::SchemaOrder,
            blank_lines_after_mv: 0,
            comment_lines_after_mv: 0,
            root_comment: RootCommentPlacement::None,
        }
    }
}

pub fn emit_source_toml(m: &SourceManifest, opts: &EmitOptions) -> String {
    try_emit_source_toml(m, opts).expect("fallible emit failed")
}

pub fn try_emit_source_toml(m: &SourceManifest, opts: &EmitOptions) -> Result<String, EmitError> {
    let nl = match opts.line_ending {
        LineEnding::Lf => "\n",
        LineEnding::Crlf => "\r\n",
    };
    let eq = if opts.spaces_around_eq {
        " = "
    } else {
        "\t=\t"
    };
    let mut out = String::new();
    let mut trailing_seen = false;
    let mut root_comment_seen = false;

    if opts.header_comment {
        out.push_str("# generated test source");
        out.push_str(nl);
    }
    // manifest_version always first statement.
    out.push_str("manifest_version");
    out.push_str(eq);
    out.push('"');
    out.push_str(&format!(
        "{}.{}",
        m.manifest_version().major(),
        m.manifest_version().minor()
    ));
    out.push('"');
    if opts.trailing_comment_on == TrailingCommentField::ManifestVersion {
        out.push_str(" # schema");
        trailing_seen = true;
    }
    out.push_str(nl);
    for _ in 0..opts.blank_lines_after_mv {
        out.push_str(nl);
    }
    for i in 0..opts.comment_lines_after_mv {
        out.push_str(&format!("# pad {i}"));
        out.push_str(nl);
    }

    let mut fields: Vec<RootSlot> = Vec::new();
    fields.push(RootSlot::ComponentId);
    if m.display_name().is_some() {
        fields.push(RootSlot::DisplayName);
    }
    fields.push(RootSlot::ComponentVersion);
    fields.push(RootSlot::Architecture);
    fields.push(RootSlot::ExecutionBackend);
    if matches!(m.memory_limit(), OptionalLimit::Limited(_)) {
        fields.push(RootSlot::Memory);
    }
    if matches!(m.cpu_limit(), OptionalLimit::Limited(_)) {
        fields.push(RootSlot::Cpu);
    }
    if matches!(m.storage_limit(), OptionalLimit::Limited(_)) {
        fields.push(RootSlot::Storage);
    }
    apply_order(&mut fields, opts.root_order);

    for slot in fields {
        let (did_trail, did_root) = emit_slot(&mut out, m, slot, eq, nl, opts);
        if did_trail {
            trailing_seen = true;
        }
        if did_root {
            root_comment_seen = true;
        }
    }

    if opts.blank_before_entrypoint {
        out.push_str(nl);
    }
    if opts.comment_before_entrypoint {
        out.push_str("# entrypoint config");
        out.push_str(nl);
    }
    out.push_str("[entrypoint]");
    out.push_str(nl);

    let ep = m.entrypoint();
    let (kind, target) = match &ep {
        SourceEntrypoint::Native(s) => ("native_symbol", s.as_str()),
        SourceEntrypoint::Linux(p) => ("linux_executable", p.as_str()),
    };
    out.push_str("kind");
    out.push_str(eq);
    out.push('"');
    out.push_str(kind);
    out.push('"');
    if opts.trailing_comment_on == TrailingCommentField::EntrypointKind {
        out.push_str(" # ep kind");
        trailing_seen = true;
    }
    out.push_str(nl);
    out.push_str("target");
    out.push_str(eq);
    out.push('"');
    out.push_str(target);
    out.push('"');
    if opts.trailing_comment_on == TrailingCommentField::EntrypointTarget {
        out.push_str(" # ep target");
        trailing_seen = true;
    }
    if opts.final_newline {
        out.push_str(nl);
    }

    if opts.trailing_comment_on != TrailingCommentField::None && !trailing_seen {
        return Err(EmitError::RequestedFieldAbsent(opts.trailing_comment_on));
    }
    if opts.root_comment != RootCommentPlacement::None && !root_comment_seen {
        return Err(EmitError::RootCommentAnchorAbsent(opts.root_comment));
    }

    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RootSlot {
    ComponentId,
    DisplayName,
    ComponentVersion,
    Architecture,
    ExecutionBackend,
    Memory,
    Cpu,
    Storage,
}

fn apply_order(fields: &mut [RootSlot], order: RootFieldOrder) {
    match order {
        RootFieldOrder::SchemaOrder => {}
        RootFieldOrder::Reverse => fields.reverse(),
        RootFieldOrder::Rotated(n) => {
            if fields.is_empty() {
                return;
            }
            let n = (n as usize) % fields.len();
            fields.rotate_left(n);
        }
    }
}

fn emit_slot(
    out: &mut String,
    m: &SourceManifest,
    slot: RootSlot,
    eq: &str,
    nl: &str,
    opts: &EmitOptions,
) -> (bool, bool) {
    let mut trailing_seen = false;
    let mut root_seen = false;
    match slot {
        RootSlot::ComponentId => {
            out.push_str("component_id");
            out.push_str(eq);
            out.push('"');
            out.push_str(m.component_id().as_str());
            out.push('"');
            if opts.trailing_comment_on == TrailingCommentField::ComponentId {
                out.push_str(" # id comment");
                trailing_seen = true;
            }
            out.push_str(nl);
            if opts.root_comment == RootCommentPlacement::AfterComponentId {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
        RootSlot::DisplayName => {
            if let Some(d) = m.display_name() {
                out.push_str("display_name");
                out.push_str(eq);
                out.push('"');
                out.push_str(d.as_str());
                out.push('"');
                out.push_str(nl);
                if opts.root_comment == RootCommentPlacement::AfterDisplayName {
                    out.push_str("# intercalated root comment");
                    out.push_str(nl);
                    root_seen = true;
                }
            }
        }
        RootSlot::ComponentVersion => {
            out.push_str("component_version");
            out.push_str(eq);
            out.push('"');
            let cv = m.component_version();
            if cv.is_prerelease() {
                out.push_str(&format!(
                    "{}.{}.{}-{}",
                    cv.major(),
                    cv.minor(),
                    cv.patch(),
                    cv.prerelease_str()
                ));
            } else {
                out.push_str(&format!("{}.{}.{}", cv.major(), cv.minor(), cv.patch()));
            }
            out.push('"');
            out.push_str(nl);
            if opts.root_comment == RootCommentPlacement::AfterComponentVersion {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
        RootSlot::Architecture => {
            out.push_str("architecture");
            out.push_str(eq);
            out.push('"');
            out.push_str(arch_name(m.architecture()));
            out.push('"');
            out.push_str(nl);
            if opts.root_comment == RootCommentPlacement::AfterArchitecture {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
        RootSlot::ExecutionBackend => {
            out.push_str("execution_backend");
            out.push_str(eq);
            out.push('"');
            out.push_str(backend_name(m.execution_backend()));
            out.push('"');
            out.push_str(nl);
            if opts.root_comment == RootCommentPlacement::AfterExecutionBackend {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
        RootSlot::Memory => {
            if emit_opt_limit(
                out,
                "memory_limit_bytes",
                m.memory_limit(),
                eq,
                nl,
                opts.trailing_comment_on == TrailingCommentField::MemoryLimit,
            ) {
                trailing_seen = true;
            }
            if opts.root_comment == RootCommentPlacement::AfterMemoryLimit
                && matches!(m.memory_limit(), OptionalLimit::Limited(_))
            {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
        RootSlot::Cpu => {
            if emit_opt_limit(
                out,
                "cpu_limit_millicores",
                m.cpu_limit(),
                eq,
                nl,
                opts.trailing_comment_on == TrailingCommentField::CpuLimit,
            ) {
                trailing_seen = true;
            }
            if opts.root_comment == RootCommentPlacement::AfterCpuLimit
                && matches!(m.cpu_limit(), OptionalLimit::Limited(_))
            {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
        RootSlot::Storage => {
            if emit_opt_limit(
                out,
                "storage_limit_bytes",
                m.storage_limit(),
                eq,
                nl,
                opts.trailing_comment_on == TrailingCommentField::StorageLimit,
            ) {
                trailing_seen = true;
            }
            if opts.root_comment == RootCommentPlacement::AfterStorageLimit
                && matches!(m.storage_limit(), OptionalLimit::Limited(_))
            {
                out.push_str("# intercalated root comment");
                out.push_str(nl);
                root_seen = true;
            }
        }
    }
    (trailing_seen, root_seen)
}

fn emit_opt_limit(
    out: &mut String,
    key: &str,
    lim: OptionalLimit<impl LimitAsU64>,
    eq: &str,
    nl: &str,
    comment: bool,
) -> bool {
    let mut trailed = false;
    if let OptionalLimit::Limited(v) = lim {
        out.push_str(key);
        out.push_str(eq);
        out.push_str(&v.as_u64().to_string());
        if comment {
            out.push_str(" # limit comment");
            trailed = true;
        }
        out.push_str(nl);
    }
    trailed
}

trait LimitAsU64 {
    fn as_u64(&self) -> u64;
}

impl LimitAsU64 for crate::component_manifest_types::ByteCount {
    fn as_u64(&self) -> u64 {
        self.get()
    }
}

impl LimitAsU64 for crate::component_manifest_types::MilliCores {
    fn as_u64(&self) -> u64 {
        u64::from(self.get())
    }
}

fn arch_name(a: Architecture) -> &'static str {
    match a {
        Architecture::X86_64 => "x86_64",
        Architecture::Aarch64 => "aarch64",
        Architecture::ArchitectureIndependent => "architecture_independent",
    }
}

fn backend_name(b: ExecutionBackend) -> &'static str {
    match b {
        ExecutionBackend::Native => "native",
        ExecutionBackend::LinuxGuest => "linux_guest",
    }
}

/// Extract root field keys (excluding comments/blanks/MV) for unit tests.
pub fn root_keys_in_source(src: &str) -> Vec<&str> {
    let mut keys = Vec::new();
    for line in src.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with('[') {
            if t.starts_with('[') {
                break;
            }
            continue;
        }
        if let Some(eq) = t.find('=') {
            let k = t[..eq].trim();
            if k != "manifest_version" {
                keys.push(k);
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component_manifest_types::{
        Architecture, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
        ManifestVersion, NativeSymbol, OptionalLimit, SourceEntrypoint, SourceManifest,
        SourceManifestParts,
    };

    fn sample() -> SourceManifest {
        SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.app").unwrap(),
            display_name: Some(DisplayName::new("App").unwrap()),
            component_version: ComponentVersion::new(1, 2, 3).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
        })
        .unwrap()
    }

    #[test]
    fn schema_order() {
        let m = sample();
        let src = emit_source_toml(&m, &EmitOptions::default());
        assert!(src.starts_with("manifest_version"));
        let keys = root_keys_in_source(&src);
        assert_eq!(
            keys,
            vec![
                "component_id",
                "display_name",
                "component_version",
                "architecture",
                "execution_backend"
            ]
        );
    }

    #[test]
    fn reverse_order() {
        let m = sample();
        let opts = EmitOptions {
            root_order: RootFieldOrder::Reverse,
            ..EmitOptions::default()
        };
        let src = emit_source_toml(&m, &opts);
        let keys = root_keys_in_source(&src);
        assert_eq!(keys.first().copied(), Some("execution_backend"));
        assert_eq!(keys.last().copied(), Some("component_id"));
        assert_eq!(keys.len(), 5);
        // no dups
        let mut s = keys.clone();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), keys.len());
    }

    #[test]
    fn rotated_orders() {
        let m = sample();
        for n in 0..5u8 {
            let opts = EmitOptions {
                root_order: RootFieldOrder::Rotated(n),
                ..EmitOptions::default()
            };
            let src = emit_source_toml(&m, &opts);
            let keys = root_keys_in_source(&src);
            assert_eq!(keys.len(), 5);
            assert!(keys.contains(&"component_id"));
            assert!(keys.contains(&"display_name"));
        }
    }

    #[test]
    fn optional_absent_not_emitted() {
        let m = sample();
        let src = emit_source_toml(&m, &EmitOptions::default());
        assert!(!src.contains("memory_limit_bytes"));
        assert!(!src.contains("cpu_limit_millicores"));
    }

    #[test]
    fn trailing_comment_optional_absent_errors() {
        let m = sample(); // limits are Unspecified
        let opts_mem = EmitOptions {
            trailing_comment_on: TrailingCommentField::MemoryLimit,
            ..EmitOptions::default()
        };
        assert_eq!(
            try_emit_source_toml(&m, &opts_mem),
            Err(EmitError::RequestedFieldAbsent(
                TrailingCommentField::MemoryLimit
            ))
        );

        let opts_cpu = EmitOptions {
            trailing_comment_on: TrailingCommentField::CpuLimit,
            ..EmitOptions::default()
        };
        assert_eq!(
            try_emit_source_toml(&m, &opts_cpu),
            Err(EmitError::RequestedFieldAbsent(
                TrailingCommentField::CpuLimit
            ))
        );

        let opts_storage = EmitOptions {
            trailing_comment_on: TrailingCommentField::StorageLimit,
            ..EmitOptions::default()
        };
        assert_eq!(
            try_emit_source_toml(&m, &opts_storage),
            Err(EmitError::RequestedFieldAbsent(
                TrailingCommentField::StorageLimit
            ))
        );
    }

    #[test]
    fn trailing_comment_optional_present_ok() {
        let m = SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.app").unwrap(),
            display_name: Some(DisplayName::new("App").unwrap()),
            component_version: ComponentVersion::new(1, 2, 3).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Limited(
                crate::component_manifest_types::ByteCount::new(1024).unwrap(),
            ),
            cpu_limit: OptionalLimit::Limited(
                crate::component_manifest_types::MilliCores::new(1000).unwrap(),
            ),
            storage_limit: OptionalLimit::Limited(
                crate::component_manifest_types::ByteCount::new(2048).unwrap(),
            ),
        })
        .unwrap();

        for target in [
            TrailingCommentField::MemoryLimit,
            TrailingCommentField::CpuLimit,
            TrailingCommentField::StorageLimit,
        ] {
            let opts = EmitOptions {
                trailing_comment_on: target,
                ..EmitOptions::default()
            };
            let res = try_emit_source_toml(&m, &opts);
            assert!(res.is_ok());
            let src = res.unwrap();
            let key = match target {
                TrailingCommentField::MemoryLimit => "memory_limit_bytes",
                TrailingCommentField::CpuLimit => "cpu_limit_millicores",
                TrailingCommentField::StorageLimit => "storage_limit_bytes",
                _ => unreachable!(),
            };
            for line in src.lines() {
                if line.contains(key) {
                    assert!(line.contains("# limit comment"));
                } else if line.contains(" = ") {
                    assert!(!line.contains("# limit comment"));
                }
            }
            let parsed = crate::component_manifest_parse::parse_manifest_default(src.as_bytes()).unwrap();
            assert_eq!(parsed, m);
        }
    }

    #[test]
    fn root_comment_anchor_absent_and_present() {
        let m_dn = sample();
        // sample() has display_name: Some("App")
        // create a manifest without display_name
        let m_no_dn = SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.app").unwrap(),
            display_name: None,
            component_version: ComponentVersion::new(1, 2, 3).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
        })
        .unwrap();

        let opts = EmitOptions {
            root_comment: RootCommentPlacement::AfterDisplayName,
            ..EmitOptions::default()
        };
        assert_eq!(
            try_emit_source_toml(&m_no_dn, &opts),
            Err(EmitError::RootCommentAnchorAbsent(
                RootCommentPlacement::AfterDisplayName
            ))
        );

        // Present case
        let res = try_emit_source_toml(&m_dn, &opts);
        assert!(res.is_ok());
        let src = res.unwrap();

        // Verify comment is placed between display_name line and next root assignment
        let lines: Vec<&str> = src.lines().collect();
        let dn_idx = lines
            .iter()
            .position(|l| l.contains("display_name"))
            .expect("display_name line");
        assert_eq!(lines[dn_idx + 1].trim(), "# intercalated root comment");
        assert!(lines[dn_idx + 2].contains(" = "));
        let parsed = crate::component_manifest_parse::parse_manifest_default(src.as_bytes()).unwrap();
        assert_eq!(parsed, m_dn);
    }
}
