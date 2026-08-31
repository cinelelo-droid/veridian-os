//! Unit tests for the canonical model (CM-3A).

use super::*;
use crate::component::types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    SourceEntrypoint, SourceManifest, SourceManifestParts,
};

fn native_parts() -> SourceManifestParts {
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

fn linux_parts() -> SourceManifestParts {
    SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: ComponentId::new("org.example.svc").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(2, 1, 3).unwrap(),
        architecture: Architecture::Aarch64,
        execution_backend: ExecutionBackend::LinuxGuest,
        entrypoint: SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/svc").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
    }
}

fn src(parts: SourceManifestParts) -> SourceManifest {
    SourceManifest::try_from_parts(parts).unwrap()
}

// ── native minimal ──────────────────────────────────────────────────────────

#[test]
fn native_minimal() {
    let s = src(native_parts());
    let c = canonicalize(&s);
    assert_eq!(c.manifest_version().major(), 1);
    assert_eq!(c.manifest_version().minor(), 0);
    assert_eq!(c.component_id().as_str(), "org.example.app");
    assert_eq!(c.component_version().major(), 1);
    assert_eq!(c.display_name(), None);
    assert_eq!(c.architecture(), Architecture::X86_64);
    assert_eq!(c.execution_backend(), ExecutionBackend::Native);
    assert!(matches!(c.entrypoint(), CanonicalEntrypoint::Native(_)));
    assert_eq!(c.resource_limits().memory(), OptionalLimit::Unspecified);
    assert_eq!(c.resource_limits().cpu(), OptionalLimit::Unspecified);
    assert_eq!(c.resource_limits().storage(), OptionalLimit::Unspecified);
}

// ── Linux minimal ───────────────────────────────────────────────────────────

#[test]
fn linux_minimal() {
    let s = src(linux_parts());
    let c = canonicalize(&s);
    assert_eq!(c.component_id().as_str(), "org.example.svc");
    assert_eq!(c.architecture(), Architecture::Aarch64);
    assert_eq!(c.execution_backend(), ExecutionBackend::LinuxGuest);
    assert!(matches!(c.entrypoint(), CanonicalEntrypoint::LinuxGuest(_)));
    if let CanonicalEntrypoint::LinuxGuest(p) = c.entrypoint() {
        assert_eq!(p.as_str(), "/usr/bin/svc");
    }
}

// ── each architecture ───────────────────────────────────────────────────────

#[test]
fn architecture_x86_64() {
    let s = src(native_parts());
    assert_eq!(canonicalize(&s).architecture(), Architecture::X86_64);
}

#[test]
fn architecture_aarch64() {
    let mut p = native_parts();
    p.architecture = Architecture::Aarch64;
    let s = src(p);
    assert_eq!(canonicalize(&s).architecture(), Architecture::Aarch64);
}

#[test]
fn architecture_independent() {
    let mut p = native_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    let s = src(p);
    assert_eq!(
        canonicalize(&s).architecture(),
        Architecture::ArchitectureIndependent
    );
}

// ── display name ────────────────────────────────────────────────────────────

#[test]
fn display_absent() {
    let s = src(native_parts());
    assert_eq!(canonicalize(&s).display_name(), None);
}

#[test]
fn display_ascii() {
    let mut p = native_parts();
    p.display_name = Some(DisplayName::new("My App").unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    assert_eq!(c.display_name().unwrap().as_str(), "My App");
}

#[test]
fn display_utf8() {
    let mut p = native_parts();
    p.display_name = Some(DisplayName::new("Aplicação — 日本語 🚀").unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    assert_eq!(c.display_name().unwrap().as_str(), "Aplicação — 日本語 🚀");
}

#[test]
fn display_absent_differs_from_present() {
    let c_absent = canonicalize(&src(native_parts()));
    let mut p = native_parts();
    p.display_name = Some(DisplayName::new("X").unwrap());
    let c_present = canonicalize(&src(p));
    assert_ne!(c_absent, c_present);
}

// ── component version ───────────────────────────────────────────────────────

#[test]
fn release_version() {
    let s = src(native_parts());
    let c = canonicalize(&s);
    assert_eq!(c.component_version().major(), 1);
    assert_eq!(c.component_version().minor(), 0);
    assert_eq!(c.component_version().patch(), 0);
    assert!(!c.component_version().is_prerelease());
}

#[test]
fn prerelease_version() {
    let mut p = native_parts();
    p.component_version = ComponentVersion::with_prerelease(1, 0, 0, Some("alpha.1")).unwrap();
    let s = src(p);
    let c = canonicalize(&s);
    assert!(c.component_version().is_prerelease());
    assert_eq!(c.component_version().prerelease_str(), "alpha.1");
}

// ── resource limits ─────────────────────────────────────────────────────────

#[test]
fn memory_absent() {
    let s = src(native_parts());
    assert_eq!(
        canonicalize(&s).resource_limits().memory(),
        OptionalLimit::Unspecified
    );
}

#[test]
fn memory_present() {
    let mut p = native_parts();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(1024 * 1024).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    assert_eq!(
        c.resource_limits().memory(),
        OptionalLimit::Limited(ByteCount::new(1024 * 1024).unwrap())
    );
}

#[test]
fn cpu_absent() {
    let s = src(native_parts());
    assert_eq!(
        canonicalize(&s).resource_limits().cpu(),
        OptionalLimit::Unspecified
    );
}

#[test]
fn cpu_present() {
    let mut p = native_parts();
    p.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    assert_eq!(
        c.resource_limits().cpu(),
        OptionalLimit::Limited(MilliCores::new(500).unwrap())
    );
}

#[test]
fn storage_absent() {
    let s = src(native_parts());
    assert_eq!(
        canonicalize(&s).resource_limits().storage(),
        OptionalLimit::Unspecified
    );
}

#[test]
fn storage_present() {
    let mut p = native_parts();
    p.storage_limit = OptionalLimit::Limited(ByteCount::new(10 * 1024 * 1024).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    assert_eq!(
        c.resource_limits().storage(),
        OptionalLimit::Limited(ByteCount::new(10 * 1024 * 1024).unwrap())
    );
}

#[test]
fn memory_unspecified_differs_from_limited() {
    let c_abs = canonicalize(&src(native_parts()));
    let mut p = native_parts();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(1).unwrap());
    let c_lim = canonicalize(&src(p));
    assert_ne!(c_abs, c_lim);
}

// ── maximum limits ──────────────────────────────────────────────────────────

#[test]
fn max_memory() {
    let mut p = native_parts();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    if let OptionalLimit::Limited(b) = c.resource_limits().memory() {
        assert_eq!(b.get(), u64::MAX);
    } else {
        panic!("expected Limited");
    }
}

#[test]
fn max_cpu() {
    let mut p = native_parts();
    p.cpu_limit = OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    if let OptionalLimit::Limited(m) = c.resource_limits().cpu() {
        assert_eq!(m.get(), u32::MAX);
    } else {
        panic!("expected Limited");
    }
}

#[test]
fn max_storage() {
    let mut p = native_parts();
    p.storage_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    if let OptionalLimit::Limited(b) = c.resource_limits().storage() {
        assert_eq!(b.get(), u64::MAX);
    } else {
        panic!("expected Limited");
    }
}

// ── near-max entrypoint targets ─────────────────────────────────────────────

#[test]
fn native_symbol_near_max() {
    let sym = "a".repeat(64); // MAX_NATIVE_SYMBOL_BYTES = 64
    let mut p = native_parts();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new(&sym).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    if let CanonicalEntrypoint::Native(n) = c.entrypoint() {
        assert_eq!(n.len(), 64);
        assert_eq!(n.as_str(), &sym);
    } else {
        panic!("expected Native");
    }
}

#[test]
fn linux_path_near_max() {
    // Build a path with segments totalling 192 bytes (MAX_LINUX_EXECUTABLE_BYTES = 192)
    // "/a" repeated 96 times = 192 bytes
    let path = "/a".repeat(96);
    assert_eq!(path.len(), 192);
    let mut p = linux_parts();
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new(&path).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    if let CanonicalEntrypoint::LinuxGuest(l) = c.entrypoint() {
        assert_eq!(l.len(), 192);
        assert_eq!(l.as_str(), &path);
    } else {
        panic!("expected LinuxGuest");
    }
}

// ── equality / inequality ───────────────────────────────────────────────────

#[test]
fn equality_same_source() {
    let s = src(native_parts());
    assert_eq!(canonicalize(&s), canonicalize(&s));
}

#[test]
fn equality_semantically_equal_sources() {
    // Two SourceManifestParts with identical semantic content
    let s1 = src(native_parts());
    let s2 = src(native_parts());
    assert_eq!(canonicalize(&s1), canonicalize(&s2));
}

#[test]
fn inequality_different_id() {
    let mut p = native_parts();
    p.component_id = ComponentId::new("org.other.app").unwrap();
    assert_ne!(canonicalize(&src(native_parts())), canonicalize(&src(p)));
}

// ── clone stability ─────────────────────────────────────────────────────────

#[test]
fn clone_preserves_equality() {
    let c = canonicalize(&src(native_parts()));
    let c2 = c.clone();
    assert_eq!(c, c2);
}

#[test]
fn clone_preserves_all_getters() {
    let mut p = native_parts();
    p.display_name = Some(DisplayName::new("Test").unwrap());
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(4096).unwrap());
    let c = canonicalize(&src(p));
    let c2 = c.clone();
    assert_eq!(c.manifest_version(), c2.manifest_version());
    assert_eq!(c.component_id(), c2.component_id());
    assert_eq!(c.component_version(), c2.component_version());
    assert_eq!(c.display_name(), c2.display_name());
    assert_eq!(c.architecture(), c2.architecture());
    assert_eq!(c.execution_backend(), c2.execution_backend());
    assert_eq!(c.resource_limits(), c2.resource_limits());
    assert_eq!(c.entrypoint(), c2.entrypoint());
}

// ── getter parity ───────────────────────────────────────────────────────────

#[test]
fn getter_parity_native() {
    let mut p = native_parts();
    p.display_name = Some(DisplayName::new("App").unwrap());
    p.component_version = ComponentVersion::with_prerelease(3, 2, 1, Some("rc.1")).unwrap();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    p.cpu_limit = OptionalLimit::Limited(MilliCores::new(250).unwrap());
    p.storage_limit = OptionalLimit::Limited(ByteCount::new(999).unwrap());
    let s = src(p);
    let c = canonicalize(&s);
    assert_eq!(c.manifest_version(), s.manifest_version());
    assert_eq!(c.component_id(), s.component_id());
    assert_eq!(c.component_version(), s.component_version());
    assert_eq!(c.display_name(), s.display_name());
    assert_eq!(c.architecture(), s.architecture());
    assert_eq!(c.execution_backend(), s.execution_backend());
    assert_eq!(c.resource_limits().memory(), s.memory_limit());
    assert_eq!(c.resource_limits().cpu(), s.cpu_limit());
    assert_eq!(c.resource_limits().storage(), s.storage_limit());
}

// ── backend-entrypoint parity ───────────────────────────────────────────────

#[test]
fn native_backend_native_entrypoint() {
    let s = src(native_parts());
    let c = canonicalize(&s);
    assert_eq!(c.execution_backend(), ExecutionBackend::Native);
    assert!(matches!(c.entrypoint(), CanonicalEntrypoint::Native(_)));
}

#[test]
fn linux_backend_linux_entrypoint() {
    let s = src(linux_parts());
    let c = canonicalize(&s);
    assert_eq!(c.execution_backend(), ExecutionBackend::LinuxGuest);
    assert!(matches!(c.entrypoint(), CanonicalEntrypoint::LinuxGuest(_)));
}

// ── determinism ─────────────────────────────────────────────────────────────

#[test]
fn deterministic_repeated() {
    let s = src(native_parts());
    let c1 = canonicalize(&s);
    let c2 = canonicalize(&s);
    assert_eq!(c1, c2);
}

// ── schema version invariant ────────────────────────────────────────────────

#[test]
fn schema_version_is_1_0() {
    let s = src(native_parts());
    let c = canonicalize(&s);
    assert_eq!(c.manifest_version().major(), 1);
    assert_eq!(c.manifest_version().minor(), 0);
}
