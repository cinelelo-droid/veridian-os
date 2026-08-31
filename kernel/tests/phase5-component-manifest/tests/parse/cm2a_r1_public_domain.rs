//! CM-2A-R1: public construction cannot yield invalid SourceManifest.

use crate::component_manifest_parse::parse_manifest_default;
use crate::component_manifest_types::{
    Architecture, ComponentId, ComponentVersion, ExecutionBackend, LinuxGuestExecutable,
    ManifestVersion, NativeSymbol, OptionalLimit, SourceEntrypoint, SourceManifest,
    SourceManifestError, SourceManifestParts,
};

fn base_parts() -> SourceManifestParts {
    SourceManifestParts {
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
    }
}

#[test]
fn rejects_schema_2_publicly() {
    let mut p = base_parts();
    p.manifest_version = ManifestVersion::new(2, 0).unwrap();
    assert_eq!(
        SourceManifest::try_from_parts(p),
        Err(SourceManifestError::UnsupportedManifestVersion)
    );
}

#[test]
fn rejects_both_mismatches_publicly() {
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/x").unwrap());
    assert_eq!(
        SourceManifest::try_from_parts(p),
        Err(SourceManifestError::BackendEntrypointMismatch)
    );
    let mut p = base_parts();
    p.execution_backend = ExecutionBackend::LinuxGuest;
    assert_eq!(
        SourceManifest::try_from_parts(p),
        Err(SourceManifestError::BackendEntrypointMismatch)
    );
}

#[test]
fn structured_equals_parser() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.app"
component_version = "1.2.3"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let parsed = parse_manifest_default(src.as_bytes()).unwrap();
    let structured = SourceManifest::try_from_parts(base_parts()).unwrap();
    assert_eq!(parsed, structured);
}
