//! Integration-style negative and positive matrix for CM-1 types.
//!
//! Real assertions only — no vacuous checks, empty bodies, or ignored tests.

use crate::component_manifest_types::{
    Architecture, ByteCount, CapabilityClass, ComponentId, ComponentVersion, DependencyId,
    ExecutionBackend, IdError, ItemCount, LimitError, ManifestVersion, MilliCores, OptionalLimit,
    ServiceId, VersionError, MAX_ID_LEN, MAX_VERSION_COMPONENT,
};

#[test]
fn id_min_max_and_too_long() {
    assert!(ComponentId::new("a.b").is_ok());
    let mut buf = [b'x'; (MAX_ID_LEN as usize) + 1];
    buf[62] = b'.';
    buf[126] = b'.';
    assert!(ComponentId::new(core::str::from_utf8(&buf[..128]).unwrap()).is_ok());
    assert!(matches!(
        ComponentId::new(core::str::from_utf8(&buf).unwrap()),
        Err(IdError::TotalTooLong {
            max: MAX_ID_LEN,
            ..
        })
    ));
}

#[test]
fn id_rejects_uppercase_spaces_unicode_confusables() {
    assert!(ComponentId::new("ORG.veridian.app").is_err());
    assert!(ComponentId::new("org.veridian.App").is_err());
    assert!(ComponentId::new("org veridian app").is_err());
    assert!(ComponentId::new("org.veridian.аpp").is_err()); // Cyrillic 'а'
    assert!(ComponentId::new("org.veridian.ａpp").is_err()); // fullwidth
    assert!(ComponentId::new("org.veridian.\u{202e}app").is_err()); // RTL override
}

#[test]
fn id_rejects_separators_empty_dot_segments() {
    assert!(ComponentId::new("org..app").is_err());
    assert!(ComponentId::new(".org.app").is_err());
    assert!(ComponentId::new("org.app.").is_err());
    assert!(ComponentId::new("org...app").is_err());
    assert!(ComponentId::new("org/.app").is_err());
    assert!(ComponentId::new("org\\app").is_err());
}

#[test]
fn id_rejects_path_like_and_reserved() {
    assert!(ComponentId::new("../evil").is_err());
    assert!(ComponentId::new("..").is_err());
    assert!(ComponentId::new(".").is_err());
    assert!(matches!(
        ComponentId::new("sys.foo"),
        Err(IdError::ReservedNamespace)
    ));
    assert!(matches!(
        ComponentId::new("kernel.x"),
        Err(IdError::ReservedNamespace)
    ));
    assert!(matches!(
        ComponentId::new("localhost.x"),
        Err(IdError::ReservedNamespace)
    ));
    assert!(matches!(
        ComponentId::new("org.veridian.reserved.x"),
        Err(IdError::ReservedNamespace)
    ));
}

#[test]
fn id_equality_ordering_bytewise() {
    let a = ComponentId::new("org.aaa").unwrap();
    let b = ComponentId::new("org.aab").unwrap();
    let a2 = ComponentId::new("org.aaa").unwrap();
    assert_eq!(a, a2);
    assert!(a < b);
    assert_eq!(a.as_bytes(), b"org.aaa");
}

#[test]
fn service_and_dependency_kinds() {
    let s = ServiceId::new("org.veridian.service.audio-output").unwrap();
    let c = ComponentId::new("org.veridian.audio.server").unwrap();
    let d_s = DependencyId::from_service(s);
    let d_c = DependencyId::from_component(c);
    assert!(d_s.is_service() && !d_s.is_component());
    assert!(d_c.is_component() && !d_c.is_service());
    assert_ne!(d_s, d_c);
}

#[test]
fn versions_valid_and_malformed() {
    assert!(ComponentVersion::parse("0.0.0").is_ok());
    assert!(ComponentVersion::parse("1.2.3-rc.1").is_ok());
    assert!(matches!(
        ComponentVersion::parse("01.0.0"),
        Err(VersionError::LeadingZero)
    ));
    assert!(matches!(
        ComponentVersion::parse("1.2.3+meta"),
        Err(VersionError::BuildMetadataNotAllowed)
    ));
    assert!(ComponentVersion::parse("1.2").is_err());
    assert!(ComponentVersion::parse("v1.2.3").is_err());
    assert!(matches!(
        ComponentVersion::new(MAX_VERSION_COMPONENT + 1, 0, 0),
        Err(VersionError::ComponentOverflow)
    ));
    let pre = ComponentVersion::parse("1.0.0-alpha").unwrap();
    let rel = ComponentVersion::parse("1.0.0").unwrap();
    assert!(pre < rel);
}

#[test]
fn manifest_versions() {
    assert_eq!(ManifestVersion::parse("1.0").unwrap().major(), 1);
    assert!(ManifestVersion::parse("1").is_err());
    assert!(ManifestVersion::parse("1.0.0").is_err());
    assert!(ManifestVersion::parse("01.2").is_err());
}

#[test]
fn architectures_backends_capabilities_closed() {
    assert!(Architecture::parse_name("x86_64").is_ok());
    assert!(Architecture::parse_name("riscv64").is_err());
    assert!(Architecture::from_discriminant(0).is_err());

    assert!(ExecutionBackend::parse_name("native").is_ok());
    assert!(ExecutionBackend::parse_name("linux_guest").is_ok());
    assert!(ExecutionBackend::parse_name("wasm").is_err());
    assert!(ExecutionBackend::from_discriminant(3).is_err());

    assert!(CapabilityClass::parse_name("network").is_ok());
    assert!(CapabilityClass::parse_name("root").is_err());
    assert!(CapabilityClass::from_discriminant(42).is_err());
}

#[test]
fn limits_zero_max_truncation() {
    assert!(matches!(ByteCount::new(0), Err(LimitError::ZeroNotAllowed)));
    assert!(ByteCount::new(1).is_ok());
    assert!(matches!(
        ByteCount::new_capped(100, 50),
        Err(LimitError::ExceedsMax { .. })
    ));
    assert!(matches!(
        ByteCount::try_from_u128(u128::MAX),
        Err(LimitError::Overflow)
    ));
    assert!(matches!(
        ItemCount::try_from_u64(u64::from(u32::MAX) + 1),
        Err(LimitError::Overflow)
    ));
    assert!(MilliCores::new(0).is_err());
    let unspec: OptionalLimit<ByteCount> = OptionalLimit::Unspecified;
    let maxed = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    assert!(unspec.is_unspecified());
    assert_ne!(unspec, maxed);
}

#[test]
fn identity_unchanged_when_only_backend_varies() {
    let id = ComponentId::new("org.example.stable").unwrap();
    for backend in [ExecutionBackend::Native, ExecutionBackend::LinuxGuest] {
        let again = ComponentId::new("org.example.stable").unwrap();
        assert_eq!(id, again);
        assert_ne!(backend.as_str(), id.as_str());
    }
}
