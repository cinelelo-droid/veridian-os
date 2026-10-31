//! CM-3B maximum-frame proof, exact-length properties, and an independent
//! test-only reference inspector.
//!
//! The inspector reads a frame WITHOUT reusing the encoder's write cursor: it
//! walks the normative layout field by field and confirms it terminates exactly
//! at the declared frame end. It is test-only and not exported by the crate.

use crate::component_manifest_canonical::{
    canonicalize, encode_v1_into, encoded_len_v1, CANONICAL_BINARY_V1_MAGIC,
    CANONICAL_BINARY_V1_MAJOR, CANONICAL_BINARY_V1_MINOR, MAX_CANONICAL_BINARY_V1_LEN,
};
use crate::component_manifest_test_support::{generate_valid_parts, SplitMix64};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, OptionalLimit, SourceEntrypoint,
    SourceManifest, SourceManifestParts,
};

const ID128: &str = concat!(
    "org.",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ".",
    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
);

/// Test-only reference inspector. Independent of the encoder write path.
#[derive(Debug, PartialEq, Eq)]
struct InspectedFrame {
    total_len: u16,
    mv_major: u16,
    mv_minor: u16,
    component_id: Vec<u8>,
    ver_major: u32,
    ver_minor: u32,
    ver_patch: u32,
    prerelease: Vec<u8>,
    display: Option<Vec<u8>>,
    arch: u8,
    backend: u8,
    memory: Option<u64>,
    cpu: Option<u32>,
    storage: Option<u64>,
    ep_variant: u8,
    ep_target: Vec<u8>,
}

fn rd_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
fn rd_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn rd_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

/// Walk the frame independently; panic with context on any structural violation.
fn inspect(frame: &[u8]) -> InspectedFrame {
    assert!(frame.len() >= 8, "frame shorter than header");
    assert_eq!(&frame[0..4], &CANONICAL_BINARY_V1_MAGIC, "magic");
    assert_eq!(frame[4], CANONICAL_BINARY_V1_MAJOR, "major");
    assert_eq!(frame[5], CANONICAL_BINARY_V1_MINOR, "minor");
    let total_len = rd_u16(frame, 6);
    assert_eq!(
        total_len as usize,
        frame.len(),
        "declared total length must equal frame length"
    );

    let mut off = 8usize;

    // manifest version
    let mv_major = rd_u16(frame, off);
    let mv_minor = rd_u16(frame, off + 2);
    off += 4;

    // component id
    let id_len = rd_u16(frame, off) as usize;
    off += 2;
    let component_id = frame[off..off + id_len].to_vec();
    off += id_len;

    // component version
    let ver_major = rd_u32(frame, off);
    let ver_minor = rd_u32(frame, off + 4);
    let ver_patch = rd_u32(frame, off + 8);
    off += 12;
    let pre_len = frame[off] as usize;
    off += 1;
    let prerelease = frame[off..off + pre_len].to_vec();
    off += pre_len;

    // display
    let dpres = frame[off];
    off += 1;
    assert!(dpres <= 1, "display presence must be 0 or 1");
    let display = if dpres == 1 {
        let dlen = rd_u16(frame, off) as usize;
        off += 2;
        let d = frame[off..off + dlen].to_vec();
        off += dlen;
        Some(d)
    } else {
        None
    };

    // arch + backend
    let arch = frame[off];
    off += 1;
    let backend = frame[off];
    off += 1;

    // memory
    let mpres = frame[off];
    off += 1;
    assert!(mpres <= 1, "memory presence must be 0 or 1");
    let memory = if mpres == 1 {
        let v = rd_u64(frame, off);
        off += 8;
        Some(v)
    } else {
        None
    };

    // cpu
    let cpres = frame[off];
    off += 1;
    assert!(cpres <= 1, "cpu presence must be 0 or 1");
    let cpu = if cpres == 1 {
        let v = rd_u32(frame, off);
        off += 4;
        Some(v)
    } else {
        None
    };

    // storage
    let spres = frame[off];
    off += 1;
    assert!(spres <= 1, "storage presence must be 0 or 1");
    let storage = if spres == 1 {
        let v = rd_u64(frame, off);
        off += 8;
        Some(v)
    } else {
        None
    };

    // entrypoint
    let ep_variant = frame[off];
    off += 1;
    assert!(ep_variant == 1 || ep_variant == 2, "entrypoint variant tag");
    let tlen = rd_u16(frame, off) as usize;
    off += 2;
    let ep_target = frame[off..off + tlen].to_vec();
    off += tlen;

    // Must terminate exactly at frame end — no trailing bytes.
    assert_eq!(off, frame.len(), "inspector must consume exactly the frame");

    InspectedFrame {
        total_len,
        mv_major,
        mv_minor,
        component_id,
        ver_major,
        ver_minor,
        ver_patch,
        prerelease,
        display,
        arch,
        backend,
        memory,
        cpu,
        storage,
        ep_variant,
        ep_target,
    }
}

fn encode_vec(source: &SourceManifest) -> Vec<u8> {
    let canon = canonicalize(source);
    let mut buf = [0u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
    encode_v1_into(&canon, &mut buf).unwrap().to_vec()
}

fn maximum_source() -> SourceManifest {
    let path = "/a".repeat(96);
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

#[test]
fn max_frame_is_exactly_506() {
    assert_eq!(MAX_CANONICAL_BINARY_V1_LEN, 506);
    let source = maximum_source();
    let canon = canonicalize(&source);
    assert_eq!(encoded_len_v1(&canon), 506);

    let frame = encode_vec(&source);
    assert_eq!(frame.len(), 506);

    let ins = inspect(&frame);
    assert_eq!(ins.total_len, 506);

    // Verify every field via the independent inspector.
    assert_eq!(ins.mv_major, 1);
    assert_eq!(ins.mv_minor, 0);
    assert_eq!(ins.component_id, ID128.as_bytes());
    assert_eq!(ins.component_id.len(), 128);
    assert_eq!(ins.ver_major, 1);
    assert_eq!(ins.ver_minor, 0);
    assert_eq!(ins.ver_patch, 0);
    assert_eq!(ins.prerelease, "p".repeat(32).as_bytes());
    assert_eq!(ins.display.as_deref(), Some("d".repeat(96).as_bytes()));
    assert_eq!(ins.arch, 2); // Aarch64
    assert_eq!(ins.backend, 2); // LinuxGuest
    assert_eq!(ins.memory, Some(u64::MAX));
    assert_eq!(ins.cpu, Some(u32::MAX));
    assert_eq!(ins.storage, Some(u64::MAX));
    assert_eq!(ins.ep_variant, 2); // LinuxGuestExecutable
    assert_eq!(ins.ep_target, "/a".repeat(96).as_bytes());
    assert_eq!(ins.ep_target.len(), 192);
}

#[test]
fn exact_length_property_10k() {
    let mut rng = SplitMix64::new(0xC3B0_1000_0001);
    for i in 0..10_000usize {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();
        let canon = canonicalize(&source);

        let predicted = encoded_len_v1(&canon) as usize;
        let mut buf = vec![0u8; predicted];
        let written = encode_v1_into(&canon, &mut buf).unwrap();

        assert_eq!(written.len(), predicted, "case {i}: returned len");
        assert!(predicted <= 506, "case {i}: exceeds max");

        // Header total length must equal returned length.
        let total = u16::from_le_bytes([written[6], written[7]]) as usize;
        assert_eq!(total, written.len(), "case {i}: header total length");

        // Inspector consumes exactly the frame.
        inspect(written);
    }
}
