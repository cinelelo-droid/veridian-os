//! CM-3B buffer contract: exact, oversized, and every undersized buffer.
//!
//! Proves:
//! - exact buffer → success;
//! - oversized buffer → prefix is the frame, tail (0xA5) intact;
//! - every size 0..required → BufferTooSmall with correct fields and the
//!   buffer left completely unchanged (atomicity).

use crate::component_manifest_canonical::{encode_v1_into, encoded_len_v1, EncodeError};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    SourceEntrypoint, SourceManifest, SourceManifestParts,
};

const ID128: &str = concat!(
    "org.",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ".",
    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
);

fn minimal_native() -> SourceManifest {
    SourceManifest::try_from_parts(SourceManifestParts {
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
    })
    .unwrap()
}

fn minimal_linux() -> SourceManifest {
    SourceManifest::try_from_parts(SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: ComponentId::new("org.example.svc").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::Aarch64,
        execution_backend: ExecutionBackend::LinuxGuest,
        entrypoint: SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/app").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
    })
    .unwrap()
}

fn full_optional() -> SourceManifest {
    SourceManifest::try_from_parts(SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: ComponentId::new("com.acme.widget").unwrap(),
        display_name: Some(DisplayName::new("Acme Widget").unwrap()),
        component_version: ComponentVersion::with_prerelease(3, 2, 1, Some("rc.1")).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("_start").unwrap()),
        memory_limit: OptionalLimit::Limited(ByteCount::new(2048).unwrap()),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(250).unwrap()),
        storage_limit: OptionalLimit::Limited(ByteCount::new(999).unwrap()),
    })
    .unwrap()
}

fn maximum() -> SourceManifest {
    let path = "/a".repeat(96); // 192 bytes
    SourceManifest::try_from_parts(SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: ComponentId::new(ID128).unwrap(),
        display_name: Some(DisplayName::new(&"d".repeat(96)).unwrap()),
        component_version: ComponentVersion::with_prerelease(1, 0, 0, Some(&"p".repeat(32)))
            .unwrap(),
        architecture: Architecture::Aarch64,
        execution_backend: ExecutionBackend::LinuxGuest,
        entrypoint: SourceEntrypoint::Linux(LinuxGuestExecutable::new(&path).unwrap()),
        memory_limit: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
        storage_limit: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
    })
    .unwrap()
}

fn buffer_matrix(source: &SourceManifest, name: &str) {
    let canon = crate::component_manifest_canonical::canonicalize(source);
    let required = encoded_len_v1(&canon) as usize;

    // Reference frame from an exact buffer.
    let mut exact = vec![0u8; required];
    let frame = encode_v1_into(&canon, &mut exact).unwrap().to_vec();
    assert_eq!(frame.len(), required, "{name}: exact length");

    // 1. Exact buffer succeeds.
    let mut buf = vec![0u8; required];
    let out = encode_v1_into(&canon, &mut buf).unwrap();
    assert_eq!(out, frame.as_slice(), "{name}: exact buffer content");

    // 2. Oversized buffer: prefix is frame, tail (0xA5) intact.
    let oversized = required + 17;
    let mut big = vec![0xA5u8; oversized];
    {
        let out = encode_v1_into(&canon, &mut big).unwrap();
        assert_eq!(out, frame.as_slice(), "{name}: oversized prefix");
    }
    for (i, &b) in big[required..].iter().enumerate() {
        assert_eq!(b, 0xA5, "{name}: tail byte {i} was clobbered");
    }

    // 3. Every undersized size: BufferTooSmall, buffer unchanged.
    for size in 0..required {
        let mut small = vec![0x5Au8; size];
        let snapshot = small.clone();
        let err = encode_v1_into(&canon, &mut small).unwrap_err();
        assert_eq!(
            err,
            EncodeError::BufferTooSmall {
                required: required as u16,
                available: size as u32,
                available_saturated: false,
            },
            "{name}: wrong error at size {size}"
        );
        assert_eq!(small, snapshot, "{name}: buffer modified at size {size}");
    }
}

#[test]
fn buffer_contract_minimal_native() {
    buffer_matrix(&minimal_native(), "minimal_native");
}

#[test]
fn buffer_contract_minimal_linux() {
    buffer_matrix(&minimal_linux(), "minimal_linux");
}

#[test]
fn buffer_contract_full_optional() {
    buffer_matrix(&full_optional(), "full_optional");
}

#[test]
fn buffer_contract_maximum() {
    let m = maximum();
    let canon = crate::component_manifest_canonical::canonicalize(&m);
    assert_eq!(encoded_len_v1(&canon), 506, "maximum must be 506");
    buffer_matrix(&m, "maximum");
}

#[test]
fn empty_buffer_rejected() {
    let canon = crate::component_manifest_canonical::canonicalize(&minimal_native());
    let required = encoded_len_v1(&canon);
    let mut empty: [u8; 0] = [];
    let err = encode_v1_into(&canon, &mut empty).unwrap_err();
    assert_eq!(
        err,
        EncodeError::BufferTooSmall {
            required,
            available: 0,
            available_saturated: false,
        }
    );
}
