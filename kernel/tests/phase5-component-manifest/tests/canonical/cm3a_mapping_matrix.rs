//! CM-3A explicit mapping matrix: every field exercised with concrete vectors.
//!
//! Each vector: construct SourceManifest → canonicalize → verify all getters
//! → confirm second canonicalization is equal.

use crate::component_manifest_canonical::{canonicalize, CanonicalEntrypoint};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    SourceEntrypoint, SourceManifest, SourceManifestParts,
};

fn parts_base() -> SourceManifestParts {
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
        ..parts_base()
    }
}

fn src(p: SourceManifestParts) -> SourceManifest {
    SourceManifest::try_from_parts(p).unwrap()
}

/// Verify all getters match the source parts and second canonicalization is equal.
fn check(p: SourceManifestParts) {
    let s = src(p.clone());
    let c = canonicalize(&s);
    let c2 = canonicalize(&s);
    assert_eq!(c, c2, "determinism");

    assert_eq!(c.manifest_version(), s.manifest_version());
    assert_eq!(c.component_id(), s.component_id());
    assert_eq!(c.component_version(), s.component_version());
    assert_eq!(c.display_name(), s.display_name());
    assert_eq!(c.architecture(), s.architecture());
    assert_eq!(c.execution_backend(), s.execution_backend());
    assert_eq!(c.resource_limits().memory(), s.memory_limit());
    assert_eq!(c.resource_limits().cpu(), s.cpu_limit());
    assert_eq!(c.resource_limits().storage(), s.storage_limit());

    // Backend-entrypoint parity
    match c.entrypoint() {
        CanonicalEntrypoint::Native(_) => {
            assert_eq!(c.execution_backend(), ExecutionBackend::Native)
        }
        CanonicalEntrypoint::LinuxGuest(_) => {
            assert_eq!(c.execution_backend(), ExecutionBackend::LinuxGuest)
        }
    }
}

// ── backends ────────────────────────────────────────────────────────────────

#[test]
fn backend_native() {
    check(parts_base());
}

#[test]
fn backend_linux() {
    check(linux_base());
}

// ── architectures ───────────────────────────────────────────────────────────

#[test]
fn arch_x86_64() {
    let mut p = parts_base();
    p.architecture = Architecture::X86_64;
    check(p);
}

#[test]
fn arch_aarch64() {
    let mut p = parts_base();
    p.architecture = Architecture::Aarch64;
    check(p);
}

#[test]
fn arch_independent() {
    let mut p = parts_base();
    p.architecture = Architecture::ArchitectureIndependent;
    check(p);
}

// ── display ─────────────────────────────────────────────────────────────────

#[test]
fn display_absent() {
    check(parts_base());
}

#[test]
fn display_present_ascii() {
    let mut p = parts_base();
    p.display_name = Some(DisplayName::new("Hello World").unwrap());
    check(p);
}

#[test]
fn display_present_utf8() {
    let mut p = parts_base();
    p.display_name = Some(DisplayName::new("Ünïcodé — 中文 🎉").unwrap());
    check(p);
}

// ── versions ────────────────────────────────────────────────────────────────

#[test]
fn version_release() {
    let mut p = parts_base();
    p.component_version = ComponentVersion::new(10, 20, 30).unwrap();
    check(p);
}

#[test]
fn version_prerelease() {
    let mut p = parts_base();
    p.component_version = ComponentVersion::with_prerelease(1, 0, 0, Some("beta.2")).unwrap();
    check(p);
}

#[test]
fn version_max_components() {
    let mut p = parts_base();
    p.component_version =
        ComponentVersion::new(1_000_000_000, 1_000_000_000, 1_000_000_000).unwrap();
    check(p);
}

// ── optional limits: absent/present/max ────────────────────────────────────

#[test]
fn limits_all_absent() {
    check(parts_base());
}

#[test]
fn memory_present_small() {
    let mut p = parts_base();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(1).unwrap());
    check(p);
}

#[test]
fn memory_present_max() {
    let mut p = parts_base();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    check(p);
}

#[test]
fn cpu_present_small() {
    let mut p = parts_base();
    p.cpu_limit = OptionalLimit::Limited(MilliCores::new(1).unwrap());
    check(p);
}

#[test]
fn cpu_present_max() {
    let mut p = parts_base();
    p.cpu_limit = OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap());
    check(p);
}

#[test]
fn storage_present_small() {
    let mut p = parts_base();
    p.storage_limit = OptionalLimit::Limited(ByteCount::new(1).unwrap());
    check(p);
}

#[test]
fn storage_present_max() {
    let mut p = parts_base();
    p.storage_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    check(p);
}

#[test]
fn limits_all_present() {
    let mut p = parts_base();
    p.memory_limit = OptionalLimit::Limited(ByteCount::new(4096).unwrap());
    p.cpu_limit = OptionalLimit::Limited(MilliCores::new(1000).unwrap());
    p.storage_limit = OptionalLimit::Limited(ByteCount::new(1 << 20).unwrap());
    check(p);
}

// ── entrypoint targets ──────────────────────────────────────────────────────

#[test]
fn native_minimal_symbol() {
    let mut p = parts_base();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("a").unwrap());
    check(p);
}

#[test]
fn native_near_max_symbol() {
    let sym = "x".repeat(64);
    let mut p = parts_base();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new(&sym).unwrap());
    check(p);
}

#[test]
fn linux_minimal_path() {
    let mut p = linux_base();
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/x").unwrap());
    check(p);
}

#[test]
fn linux_multi_segment() {
    let mut p = linux_base();
    p.entrypoint =
        SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/local/bin/my-app").unwrap());
    check(p);
}

#[test]
fn linux_near_max_path() {
    // 192 bytes: "/a" * 96
    let path = "/a".repeat(96);
    assert_eq!(path.len(), 192);
    let mut p = linux_base();
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new(&path).unwrap());
    check(p);
}

// ── full cross-product sample ───────────────────────────────────────────────

#[test]
fn full_cross_product() {
    let archs = [
        Architecture::X86_64,
        Architecture::Aarch64,
        Architecture::ArchitectureIndependent,
    ];
    let displays: [Option<&str>; 3] = [None, Some("App"), Some("Ütf8 — 🚀")];
    let mems = [
        OptionalLimit::Unspecified,
        OptionalLimit::Limited(ByteCount::new(1024).unwrap()),
    ];
    let cpus = [
        OptionalLimit::Unspecified,
        OptionalLimit::Limited(MilliCores::new(500).unwrap()),
    ];
    let stores = [
        OptionalLimit::Unspecified,
        OptionalLimit::Limited(ByteCount::new(2048).unwrap()),
    ];

    let mut count = 0u32;
    for &arch in &archs {
        for &disp in &displays {
            for &mem in &mems {
                for &cpu in &cpus {
                    for &sto in &stores {
                        // Native backend
                        let mut p = parts_base();
                        p.architecture = arch;
                        p.display_name = disp.map(|d| DisplayName::new(d).unwrap());
                        p.memory_limit = mem;
                        p.cpu_limit = cpu;
                        p.storage_limit = sto;
                        check(p);
                        count += 1;

                        // Linux backend
                        let mut p2 = linux_base();
                        p2.architecture = arch;
                        p2.display_name = disp.map(|d| DisplayName::new(d).unwrap());
                        p2.memory_limit = mem;
                        p2.cpu_limit = cpu;
                        p2.storage_limit = sto;
                        check(p2);
                        count += 1;
                    }
                }
            }
        }
    }
    // 3 archs × 3 displays × 2 mem × 2 cpu × 2 sto × 2 backends = 144
    assert_eq!(count, 144);
}
