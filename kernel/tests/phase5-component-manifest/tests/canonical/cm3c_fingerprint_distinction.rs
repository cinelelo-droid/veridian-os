//! CM-3C semantic fingerprint distinction: the 18 semantic field changes must
//! each produce distinct canonical manifests, distinct binary frames, and
//! distinct fingerprints.

use crate::component_manifest_canonical::{canonicalize, encode_v1_into, fingerprint_v1};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    SourceEntrypoint, SourceManifest, SourceManifestParts,
};

fn base() -> SourceManifestParts {
    SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: ComponentId::new("org.example.app").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
    }
}

fn linux_base() -> SourceManifestParts {
    SourceManifestParts {
        execution_backend: ExecutionBackend::LinuxGuest,
        entrypoint: SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/app").unwrap()),
        ..base()
    }
}

fn triple(p: SourceManifestParts) -> (Vec<u8>, [u8; 32]) {
    let source = SourceManifest::try_from_parts(p).unwrap();
    let canon = canonicalize(&source);
    let mut buf = [0u8; 506];
    let frame = encode_v1_into(&canon, &mut buf).unwrap().to_vec();
    let fp = fingerprint_v1(&canon).into_bytes();
    (frame, fp)
}

fn assert_all_differ(a: SourceManifestParts, b: SourceManifestParts, field: &str) {
    let (fa, fpa) = triple(a);
    let (fb, fpb) = triple(b);
    assert_ne!(fa, fb, "binary must differ for field: {field}");
    assert_ne!(fpa, fpb, "fingerprint must differ for field: {field}");
}

#[test]
fn component_id() {
    let mut b = base();
    b.component_id = ComponentId::new("org.other.app").unwrap();
    assert_all_differ(base(), b, "component_id");
}

#[test]
fn version_major() {
    let mut b = base();
    b.component_version = ComponentVersion::new(2, 0, 0).unwrap();
    assert_all_differ(base(), b, "version.major");
}

#[test]
fn version_minor() {
    let mut b = base();
    b.component_version = ComponentVersion::new(1, 1, 0).unwrap();
    assert_all_differ(base(), b, "version.minor");
}

#[test]
fn version_patch() {
    let mut b = base();
    b.component_version = ComponentVersion::new(1, 0, 1).unwrap();
    assert_all_differ(base(), b, "version.patch");
}

#[test]
fn prerelease_absent_vs_present() {
    let mut b = base();
    b.component_version = ComponentVersion::with_prerelease(1, 0, 0, Some("alpha")).unwrap();
    assert_all_differ(base(), b, "prerelease.absent_vs_present");
}

#[test]
fn prerelease_different() {
    let mut a = base();
    a.component_version = ComponentVersion::with_prerelease(1, 0, 0, Some("alpha")).unwrap();
    let mut b = base();
    b.component_version = ComponentVersion::with_prerelease(1, 0, 0, Some("beta")).unwrap();
    assert_all_differ(a, b, "prerelease.different");
}

#[test]
fn display_absent_vs_present() {
    let mut b = base();
    b.display_name = Some(DisplayName::new("App").unwrap());
    assert_all_differ(base(), b, "display.absent_vs_present");
}

#[test]
fn display_different() {
    let mut a = base();
    a.display_name = Some(DisplayName::new("App A").unwrap());
    let mut b = base();
    b.display_name = Some(DisplayName::new("App B").unwrap());
    assert_all_differ(a, b, "display.different");
}

#[test]
fn architecture() {
    let mut b = base();
    b.architecture = Architecture::Aarch64;
    assert_all_differ(base(), b, "architecture");
}

#[test]
fn backend_entrypoint_variant() {
    assert_all_differ(base(), linux_base(), "backend_entrypoint.variant");
}

#[test]
fn memory_absent_vs_present() {
    let mut b = base();
    b.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    assert_all_differ(base(), b, "memory.absent_vs_present");
}

#[test]
fn memory_value() {
    let mut a = base();
    a.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    let mut b = base();
    b.memory_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    assert_all_differ(a, b, "memory.value");
}

#[test]
fn cpu_absent_vs_present() {
    let mut b = base();
    b.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    assert_all_differ(base(), b, "cpu.absent_vs_present");
}

#[test]
fn cpu_value() {
    let mut a = base();
    a.cpu_limit = OptionalLimit::Limited(MilliCores::new(250).unwrap());
    let mut b = base();
    b.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    assert_all_differ(a, b, "cpu.value");
}

#[test]
fn storage_absent_vs_present() {
    let mut b = base();
    b.storage_limit = OptionalLimit::Limited(ByteCount::new(4096).unwrap());
    assert_all_differ(base(), b, "storage.absent_vs_present");
}

#[test]
fn storage_value() {
    let mut a = base();
    a.storage_limit = OptionalLimit::Limited(ByteCount::new(100).unwrap());
    let mut b = base();
    b.storage_limit = OptionalLimit::Limited(ByteCount::new(200).unwrap());
    assert_all_differ(a, b, "storage.value");
}

#[test]
fn native_symbol() {
    let mut b = base();
    b.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("start").unwrap());
    assert_all_differ(base(), b, "native_symbol");
}

#[test]
fn linux_path() {
    let mut b = linux_base();
    b.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/other").unwrap());
    assert_all_differ(linux_base(), b, "linux_path");
}
