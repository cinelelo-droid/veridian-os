//! Structural source layout for spacing-independent mutations.

use std::ops::Range;

/// Byte ranges of key assignment lines (full line including newline if present).
#[derive(Debug, Clone)]
pub struct SourceLayout {
    pub manifest_version: Range<usize>,
    pub component_id: Range<usize>,
    pub display_name: Option<Range<usize>>,
    pub component_version: Range<usize>,
    pub architecture: Range<usize>,
    pub execution_backend: Option<Range<usize>>,
    pub memory_limit: Option<Range<usize>>,
    pub cpu_limit: Option<Range<usize>>,
    pub storage_limit: Option<Range<usize>>,
    pub entrypoint_header: Range<usize>,
    pub entrypoint_kind: Range<usize>,
    pub entrypoint_target: Range<usize>,
}

/// Locate assignments by bare key name, accepting spaces/tabs around `=` and LF/CRLF.
pub fn parse_source_layout(src: &str) -> Option<SourceLayout> {
    let bytes = src.as_bytes();
    let mut manifest_version = None;
    let mut component_id = None;
    let mut display_name = None;
    let mut component_version = None;
    let mut architecture = None;
    let mut execution_backend = None;
    let mut memory_limit = None;
    let mut cpu_limit = None;
    let mut storage_limit = None;
    let mut entrypoint_header = None;
    let mut entrypoint_kind = None;
    let mut entrypoint_target = None;

    let mut i = 0usize;
    while i < bytes.len() {
        let line_start = i;
        while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
            i += 1;
        }
        let content_end = i;
        // consume newline
        if i < bytes.len() && bytes[i] == b'\r' {
            i += 1;
            if i < bytes.len() && bytes[i] == b'\n' {
                i += 1;
            }
        } else if i < bytes.len() && bytes[i] == b'\n' {
            i += 1;
        }
        let line_end = i;
        let line = &src[line_start..content_end];
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            if trimmed.starts_with("[entrypoint]") {
                entrypoint_header = Some(line_start..line_end);
            }
            continue;
        }
        let key = assignment_key(trimmed)?;
        let range = line_start..line_end;
        match key {
            "manifest_version" => manifest_version = Some(range),
            "component_id" => component_id = Some(range),
            "display_name" => display_name = Some(range),
            "component_version" => component_version = Some(range),
            "architecture" => architecture = Some(range),
            "execution_backend" => execution_backend = Some(range),
            "memory_limit_bytes" => memory_limit = Some(range),
            "cpu_limit_millicores" => cpu_limit = Some(range),
            "storage_limit_bytes" => storage_limit = Some(range),
            "kind" => entrypoint_kind = Some(range),
            "target" => entrypoint_target = Some(range),
            _ => {}
        }
    }

    Some(SourceLayout {
        manifest_version: manifest_version?,
        component_id: component_id?,
        display_name,
        component_version: component_version?,
        architecture: architecture?,
        execution_backend,
        memory_limit,
        cpu_limit,
        storage_limit,
        entrypoint_header: entrypoint_header?,
        entrypoint_kind: entrypoint_kind?,
        entrypoint_target: entrypoint_target?,
    })
}

fn assignment_key(line: &str) -> Option<&str> {
    let eq = line.find('=')?;
    let key = line[..eq].trim();
    if key.is_empty() || key.starts_with('"') {
        return None;
    }
    Some(key)
}

/// Fixed emission options for deterministic rejection bases (spaces + LF + final NL).
pub fn fixed_reject_emit_options() -> crate::test_support::emit::EmitOptions {
    use crate::test_support::emit::{EmitOptions, LineEnding, RootFieldOrder};
    EmitOptions {
        line_ending: LineEnding::Lf,
        spaces_around_eq: true,
        blank_before_entrypoint: false,
        comment_before_entrypoint: false,
        trailing_comment_on: crate::test_support::emit::TrailingCommentField::None,
        header_comment: false,
        final_newline: true,
        root_order: RootFieldOrder::SchemaOrder,
        blank_lines_after_mv: 0,
        comment_lines_after_mv: 0,
        root_comment: crate::test_support::emit::RootCommentPlacement::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::emit::emit_source_toml;
    use crate::component_manifest_types::{
        Architecture, ComponentId, ComponentVersion, ExecutionBackend, ManifestVersion,
        NativeSymbol, OptionalLimit, SourceEntrypoint, SourceManifest, SourceManifestParts,
    };

    #[test]
    fn layout_finds_keys_with_spaces() {
        let m = SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.a").unwrap(),
            display_name: None,
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
        })
        .unwrap();
        let src = emit_source_toml(&m, &fixed_reject_emit_options());
        let lay = parse_source_layout(&src).expect("layout");
        assert!(src[lay.component_id.clone()].contains("component_id"));
        assert!(src[lay.entrypoint_kind.clone()].contains("kind"));
        assert!(src[lay.entrypoint_target.clone()].contains("target"));
    }

    #[test]
    fn layout_resilient_to_formatting() {
        let m = SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.a").unwrap(),
            display_name: Some(crate::component_manifest_types::DisplayName::new("a").unwrap()),
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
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

        let opts = crate::test_support::emit::EmitOptions {
            line_ending: crate::test_support::emit::LineEnding::Crlf,
            spaces_around_eq: false, // tabs
            blank_before_entrypoint: true,
            comment_before_entrypoint: true,
            trailing_comment_on: crate::test_support::emit::TrailingCommentField::ComponentId,
            header_comment: true,
            final_newline: true,
            root_order: crate::test_support::emit::RootFieldOrder::Reverse,
            blank_lines_after_mv: 2,
            comment_lines_after_mv: 2,
            root_comment: crate::test_support::emit::RootCommentPlacement::None,
        };

        let src = emit_source_toml(&m, &opts);
        let lay = parse_source_layout(&src).expect("layout");

        // Assert exact strings are in the right lines
        assert!(src[lay.manifest_version.clone()].contains("manifest_version"));
        assert!(src[lay.component_id.clone()].contains("component_id"));
        assert!(src[lay.component_id.clone()].contains("# id comment")); // trailing comment
        assert!(src[lay.execution_backend.clone().unwrap()].contains("execution_backend"));
        assert!(src[lay.memory_limit.clone().unwrap()].contains("memory_limit"));
        assert!(src[lay.cpu_limit.clone().unwrap()].contains("cpu_limit"));
        assert!(src[lay.storage_limit.clone().unwrap()].contains("storage_limit"));
        assert!(src[lay.entrypoint_header.clone()].contains("[entrypoint]"));
        assert!(src[lay.entrypoint_kind.clone()].contains("kind"));
        assert!(src[lay.entrypoint_target.clone()].contains("target"));

        // Ensure the parsed line ends exactly at the line ending
        assert!(src[lay.component_id.clone()].ends_with("\r\n"));
    }

    fn verify_single_line_range(
        src: &str,
        range: &Range<usize>,
        expected_key: &str,
        line_ending: crate::test_support::emit::LineEnding,
    ) {
        assert!(range.start < range.end);
        assert!(range.end <= src.len());
        let slice = &src[range.clone()];
        assert!(
            slice.contains(expected_key),
            "slice {slice:?} should contain {expected_key}"
        );
        let trimmed = slice.trim_start();
        assert!(trimmed.starts_with(expected_key) || trimmed.starts_with('['));

        let nl_count = slice.bytes().filter(|&b| b == b'\n').count();
        if slice.ends_with('\n') {
            assert_eq!(
                nl_count, 1,
                "range for {expected_key} spans multiple lines: {slice:?}"
            );
            if line_ending == crate::test_support::emit::LineEnding::Crlf {
                assert!(slice.ends_with("\r\n"));
            } else {
                assert!(!slice.ends_with("\r\n"));
            }
        } else {
            assert_eq!(
                nl_count, 0,
                "range for {expected_key} without newline spans multiple lines: {slice:?}"
            );
        }
    }

    #[test]
    fn layout_matrix() {
        let m_present = SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.a").unwrap(),
            display_name: Some(crate::component_manifest_types::DisplayName::new("a").unwrap()),
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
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

        let m_absent = SourceManifest::try_from_parts(SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.a").unwrap(),
            display_name: None,
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
        })
        .unwrap();

        let configs = vec![
            // 1. LF + spaces + schema (present)
            (
                &m_present,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Lf,
                    spaces_around_eq: true,
                    root_order: crate::test_support::emit::RootFieldOrder::SchemaOrder,
                    ..Default::default()
                },
            ),
            // 2. CRLF + tabs + reverse (present)
            (
                &m_present,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Crlf,
                    spaces_around_eq: false,
                    root_order: crate::test_support::emit::RootFieldOrder::Reverse,
                    trailing_comment_on: crate::test_support::emit::TrailingCommentField::ComponentId,
                    ..Default::default()
                },
            ),
            // 3. LF + tabs + rotated 1 (present)
            (
                &m_present,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Lf,
                    spaces_around_eq: false,
                    root_order: crate::test_support::emit::RootFieldOrder::Rotated(1),
                    root_comment: crate::test_support::emit::RootCommentPlacement::AfterArchitecture,
                    ..Default::default()
                },
            ),
            // 4. CRLF + spaces + rotated 2 (present)
            (
                &m_present,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Crlf,
                    spaces_around_eq: true,
                    root_order: crate::test_support::emit::RootFieldOrder::Rotated(2),
                    header_comment: true,
                    blank_before_entrypoint: true,
                    ..Default::default()
                },
            ),
            // 5. Rotated 5 (present)
            (
                &m_present,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Lf,
                    spaces_around_eq: true,
                    root_order: crate::test_support::emit::RootFieldOrder::Rotated(5),
                    comment_before_entrypoint: true,
                    trailing_comment_on: crate::test_support::emit::TrailingCommentField::MemoryLimit,
                    ..Default::default()
                },
            ),
            // 6. CRLF + tabs + rotated 1 (absent)
            (
                &m_absent,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Crlf,
                    spaces_around_eq: false,
                    root_order: crate::test_support::emit::RootFieldOrder::Rotated(1),
                    trailing_comment_on: crate::test_support::emit::TrailingCommentField::ManifestVersion,
                    root_comment: crate::test_support::emit::RootCommentPlacement::AfterComponentId,
                    ..Default::default()
                },
            ),
            // 7. LF + spaces + rotated 2 (absent)
            (
                &m_absent,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Lf,
                    spaces_around_eq: true,
                    root_order: crate::test_support::emit::RootFieldOrder::Rotated(2),
                    header_comment: true,
                    blank_lines_after_mv: 2,
                    comment_lines_after_mv: 2,
                    ..Default::default()
                },
            ),
            // 8. CRLF + spaces + schema (present, final_newline false)
            (
                &m_present,
                crate::test_support::emit::EmitOptions {
                    line_ending: crate::test_support::emit::LineEnding::Crlf,
                    spaces_around_eq: true,
                    final_newline: false,
                    root_order: crate::test_support::emit::RootFieldOrder::SchemaOrder,
                    ..Default::default()
                },
            ),
        ];

        for (m, opts) in configs {
            let src = crate::test_support::emit::try_emit_source_toml(m, &opts)
                .expect("all test configurations in layout_matrix must succeed without error");
            let lay = parse_source_layout(&src).expect("layout must parse");

            verify_single_line_range(
                &src,
                &lay.manifest_version,
                "manifest_version",
                opts.line_ending,
            );
            verify_single_line_range(&src, &lay.component_id, "component_id", opts.line_ending);
            verify_single_line_range(
                &src,
                &lay.component_version,
                "component_version",
                opts.line_ending,
            );
            verify_single_line_range(&src, &lay.architecture, "architecture", opts.line_ending);
            verify_single_line_range(
                &src,
                &lay.entrypoint_header,
                "[entrypoint]",
                opts.line_ending,
            );
            verify_single_line_range(&src, &lay.entrypoint_kind, "kind", opts.line_ending);
            verify_single_line_range(&src, &lay.entrypoint_target, "target", opts.line_ending);

            if let Some(ref r) = lay.display_name {
                assert!(m.display_name().is_some());
                verify_single_line_range(&src, r, "display_name", opts.line_ending);
            } else {
                assert!(m.display_name().is_none());
            }

            if let Some(ref r) = lay.execution_backend {
                verify_single_line_range(&src, r, "execution_backend", opts.line_ending);
            }

            if matches!(m.memory_limit(), OptionalLimit::Limited(_)) {
                assert!(lay.memory_limit.is_some());
                verify_single_line_range(
                    &src,
                    lay.memory_limit.as_ref().unwrap(),
                    "memory_limit_bytes",
                    opts.line_ending,
                );
            } else {
                assert!(lay.memory_limit.is_none());
            }

            if matches!(m.cpu_limit(), OptionalLimit::Limited(_)) {
                assert!(lay.cpu_limit.is_some());
                verify_single_line_range(
                    &src,
                    lay.cpu_limit.as_ref().unwrap(),
                    "cpu_limit_millicores",
                    opts.line_ending,
                );
            } else {
                assert!(lay.cpu_limit.is_none());
            }

            if matches!(m.storage_limit(), OptionalLimit::Limited(_)) {
                assert!(lay.storage_limit.is_some());
                verify_single_line_range(
                    &src,
                    lay.storage_limit.as_ref().unwrap(),
                    "storage_limit_bytes",
                    opts.line_ending,
                );
            } else {
                assert!(lay.storage_limit.is_none());
            }

            // Verify order of present root fields matches root_keys_in_source
            let expected_keys = crate::test_support::emit::root_keys_in_source(&src);
            let mut ranges_with_keys: Vec<(usize, &str)> = Vec::new();
            ranges_with_keys.push((lay.component_id.start, "component_id"));
            if let Some(ref r) = lay.display_name {
                ranges_with_keys.push((r.start, "display_name"));
            }
            ranges_with_keys.push((lay.component_version.start, "component_version"));
            ranges_with_keys.push((lay.architecture.start, "architecture"));
            if let Some(ref r) = lay.execution_backend {
                ranges_with_keys.push((r.start, "execution_backend"));
            }
            if let Some(ref r) = lay.memory_limit {
                ranges_with_keys.push((r.start, "memory_limit_bytes"));
            }
            if let Some(ref r) = lay.cpu_limit {
                ranges_with_keys.push((r.start, "cpu_limit_millicores"));
            }
            if let Some(ref r) = lay.storage_limit {
                ranges_with_keys.push((r.start, "storage_limit_bytes"));
            }

            ranges_with_keys.sort_by_key(|(start, _)| *start);
            let observed_keys: Vec<&str> = ranges_with_keys.into_iter().map(|(_, k)| k).collect();
            assert_eq!(
                observed_keys, expected_keys,
                "root field order in layout ranges must match expected order"
            );
        }
    }
}
