//! Producer ⇄ consumer binding for the D1 (`VRD1FS`) block image.
//!
//! The runtime `ls` / `cat` path has two halves that live apart:
//!
//! * the image *producer* — `tools/build_d1_disk.py`, the only thing the
//!   TCG runner stages behind `virtio-blk`, and
//! * the image *consumer* — [`BlockVfsTransport`], the superblock parser
//!   and read path `vfs_server` serves `D3_VFS_LS` / `D3_VFS_OPEN` from.
//!
//! Both sides were previously only exercised against *their own*
//! fixtures: `block_transport`'s unit tests hand-build sector arrays, and
//! the Python tool has host pins that read its source text.  Nothing fed
//! the tool's real bytes through the Rust parser, so a layout change on
//! one side (entry size, the `lba_start`/`byte_len` offsets, the ADR-0008
//! writable mask at offset 12, the zero-fill past the directory table)
//! could break `ls`/`cat` on the TCG leg while every host suite stayed
//! green.
//!
//! This test closes that seam on the host: it runs the real builder,
//! mounts the produced image through `BlockVfsTransport`, and asserts
//! what the shell's two verbs depend on — the directory rows `ls` prints
//! and the payload bytes `cat` streams.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, FileMode, OpenFlags, PathRef, ProcessId, VfsClient, VfsError,
    VfsResult,
};

/// `tools/build_d1_disk.py`'s fixed roster, in entry order.
const EXPECTED: &[(&str, u64)] = &[
    ("hello.txt", 49),
    ("about.txt", 57),
    ("multisector.bin", 768),
    ("scratch.bin", 513),
];

/// The content the tool writes for `hello.txt` — the exact bytes the
/// QUICKSTART's `cat hello.txt` row claims come back off the blk
/// provider.
const HELLO: &[u8] = b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n";

fn repo_root() -> PathBuf {
    // crates/veridian-vfs-core/tests/d1_image.rs → the workspace root.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("workspace root")
}

/// Build the image with the shipped tool.  `None` means "no host python3
/// — the seam cannot be checked here", which the tests report as a skip
/// rather than a pass (a silent pass would be exactly the blindness this
/// file exists to remove).
fn build_image(tag: &str) -> Option<Vec<u8>> {
    let root = repo_root();
    let out = std::env::temp_dir().join(format!("vfs-d1-image-{tag}.img"));
    let _ = std::fs::remove_file(&out);
    let status = Command::new("python3")
        .arg(root.join("tools/build_d1_disk.py"))
        .arg(&out)
        .current_dir(&root)
        .output();
    let output = match status {
        Ok(output) => output,
        Err(err) => {
            eprintln!("SKIP: python3 unavailable ({err}); D1 producer seam unverified");
            return None;
        }
    };
    assert!(
        output.status.success(),
        "build_d1_disk.py failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = std::fs::read(&out).expect("read built image");
    assert_eq!(bytes.len(), 8 * 1024 * 1024, "default image stays 8 MiB");
    Some(bytes)
}

/// A sector source over the built image — `(lba, count, buf)`, the shape
/// `virtio-blk` feeds the transport.
fn mount(image: Vec<u8>) -> BlockVfsTransport<impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>, impl FnMut(u64, &[u8]) -> VfsResult<()>> {
    let image = Rc::new(RefCell::new(image));
    let read_image = Rc::clone(&image);
    let read = move |lba: u64, count: u64, buf: &mut [u8]| -> VfsResult<()> {
        let image = read_image.borrow();
        let start = (lba as usize) * 512;
        let len = (count as usize) * 512;
        if len > buf.len() || start.saturating_add(len) > image.len() {
            return Err(VfsError::InvalidInput);
        }
        buf[..len].copy_from_slice(&image[start..start + len]);
        Ok(())
    };
    let write = move |_lba: u64, _buf: &[u8]| -> VfsResult<()> { Err(VfsError::ReadOnly) };
    BlockVfsTransport::new(read, write).expect("the shipped image must mount")
}

fn read_all(transport: BlockVfsTransport<impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>, impl FnMut(u64, &[u8]) -> VfsResult<()>>, name: &[u8], len: usize) -> Vec<u8> {
    let mut client = VfsClient::new(ProcessId::new(1), transport);
    let fd = client
        .open(
            PathRef::new(name.as_ptr() as u64, name.len() as u32),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap_or_else(|err| panic!("open {} failed: {err:?}", String::from_utf8_lossy(name)));
    let mut out = vec![0u8; len];
    let mut got = 0usize;
    while got < len {
        let n = client
            .read(
                fd,
                BufferRef::new(out[got..].as_mut_ptr() as u64, (len - got) as u32),
            )
            .expect("read") as usize;
        if n == 0 {
            break;
        }
        got += n;
    }
    client.close(fd).expect("close");
    out.truncate(got);
    out
}

/// `ls` (the `D3_VFS_LS` rows): the mounted directory is exactly the
/// tool's roster, with the tool's byte lengths, in the tool's order.
#[test]
fn built_image_enumerates_the_tool_roster() {
    let Some(image) = build_image("ls") else { return };
    let transport = mount(image);

    assert_eq!(
        transport.entry_count(),
        EXPECTED.len(),
        "entry count must match the builder's roster"
    );
    let mut seen = BTreeMap::new();
    for index in 0..transport.entry_count() {
        let (name, size, writable) = transport.entry_at(index).expect("entry in range");
        let name = std::str::from_utf8(name).expect("ascii name").to_string();
        let expected = EXPECTED
            .iter()
            .find(|(want, _)| *want == name)
            .unwrap_or_else(|| panic!("unexpected entry {name:?}"));
        assert_eq!(size, expected.1, "{name}: byte_len must match the builder");
        seen.insert(name, writable);
    }
    for (name, _) in EXPECTED {
        assert!(seen.contains_key(*name), "{name} missing from the mounted root");
    }
    // ADR-0008: entry 3 (`scratch.bin`) is the only masked-writable row.
    assert_eq!(seen["scratch.bin"], true, "scratch.bin carries write-in-place");
    for (name, _) in EXPECTED.iter().filter(|(n, _)| *n != "scratch.bin") {
        assert_eq!(seen[*name], false, "{name} must stay fail-closed read-only");
    }
}

/// `cat hello.txt` (the `D3_VFS_OPEN` + read legs): the payload off the
/// block image is byte-identical to the tool's `FILES` entry — the exact
/// line the QUICKSTART claims lands on COM1 verbatim.
#[test]
fn built_image_serves_hello_txt_verbatim() {
    let Some(image) = build_image("cat") else { return };
    let transport = mount(image);

    assert_eq!(
        transport.entry_by_name(b"hello.txt"),
        Some((HELLO.len() as u64, false)),
        "STAT path must report the tool's byte_len"
    );
    assert_eq!(transport.entry_by_name(b"nosuch.txt"), None);

    let got = read_all(transport, b"hello.txt", HELLO.len());
    assert_eq!(
        got,
        HELLO,
        "cat hello.txt payload diverged from tools/build_d1_disk.py"
    );
}

/// The 1.5-sector entry — the sector-spanning batch read the D3a
/// streaming contract (768 B == 1.5 × 512) exists for.  A one-sector
/// read would silently truncate it, which is what a batch/`last_sector`
/// arithmetic regression looks like from `cat`'s side.
#[test]
fn built_image_serves_a_non_sector_multiple_file() {
    let Some(image) = build_image("multi") else { return };
    let transport = mount(image);

    // `tools/build_d1_disk.py`'s third entry:
    // `(b"VERIDIAN-D1-FILE-CONTENT-2 " + bytes(range(256)) * 3)[:768]`.
    let mut expected = b"VERIDIAN-D1-FILE-CONTENT-2 ".to_vec();
    for _ in 0..3 {
        expected.extend((0u16..256).map(|byte| byte as u8));
    }
    expected.truncate(768);
    assert_eq!(expected.len(), 768);

    let got = read_all(transport, b"multisector.bin", 768);
    assert_eq!(got.len(), 768, "768-byte entry truncated at a sector edge");
    assert_eq!(got, expected, "multisector.bin payload diverged");
}
