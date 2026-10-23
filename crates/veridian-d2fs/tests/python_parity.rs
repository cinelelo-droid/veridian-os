//! Cross-tool format parity: the deterministic image produced by
//! `tools/build_d2_disk.py` mounts on the production backend, and the
//! backend's own mkfs produces a byte-identical image (same geometry
//! and uuid). This pins the two builders to the same format forever —
//! a silent format fork between tool and kernel-side code fails here.

use veridian_d2fs::{mkfs, BlockStore, D2Error, D2Fs, MountOpts, SECTOR};

struct FileStore {
    blocks: Vec<[u8; SECTOR]>,
}

impl BlockStore for FileStore {
    fn read_block(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> Result<(), D2Error> {
        *out = self.blocks[lba as usize];
        Ok(())
    }
    fn write_block(&mut self, lba: u64, data: &[u8; SECTOR]) -> Result<(), D2Error> {
        self.blocks[lba as usize] = *data;
        Ok(())
    }
    fn flush(&mut self) -> Result<(), D2Error> {
        Ok(())
    }
    fn capacity_blocks(&self) -> u64 {
        self.blocks.len() as u64
    }
}

const REPO: &str = env!("CARGO_MANIFEST_DIR");
const DEFAULT_UUID: u64 = 0x325f_4e41_4952_4956;

#[test]
fn python_mkfs_image_mounts() {
    // Build the canonical empty image with the python tool.
    let out = std::env::temp_dir().join("d2-parity-test.img");
    let status = std::process::Command::new("python3")
        .arg(format!("{REPO}/../../tools/build_d2_disk.py"))
        .arg(&out)
        .arg("--size-mib")
        .arg("8")
        .output()
        .expect("python3 must be available (the tooling requirement is documented)");
    assert!(status.status.success(), "python tool failed: {:?}", status);
    let image = std::fs::read(&out).expect("image readable");
    assert_eq!(image.len(), 8 * 1024 * 1024);
    let mut blocks: Vec<[u8; SECTOR]> = Vec::with_capacity(image.len() / SECTOR);
    for chunk in image.chunks_exact(SECTOR) {
        blocks.push(chunk.try_into().unwrap());
    }
    let store = FileStore { blocks };
    let mut fs = D2Fs::mount(store, MountOpts { writable: true })
        .expect("the python-built image must mount on the production backend");
    assert_eq!(fs.geometry().fs_uuid, DEFAULT_UUID);
    // It is writable end to end: create + commit + remount.
    fs.mkdir(b"/parity").expect("mkdir on python image");
    let h = fs.create(b"/parity/py.bin").unwrap();
    fs.write(h.pack(), b"python-built image, rust-mounted").unwrap();
    fs.close(h.pack()).unwrap();
    let store = fs.into_store();
    let mut fs2 = D2Fs::mount(store, MountOpts { writable: false }).unwrap();
    let h2 = fs2.open(b"/parity/py.bin", false).unwrap();
    let mut buf = [0u8; 64];
    let n = fs2.read(h2.pack(), &mut buf).unwrap();
    assert_eq!(&buf[..n], b"python-built image, rust-mounted");
    fs2.close(h2.pack()).unwrap();
}

#[test]
fn rust_mkfs_matches_python_bytes() {
    // The Rust mkfs with the same parameters produces the identical
    // image bytes (determinism across both builders).
    let out = std::env::temp_dir().join("d2-parity-bytes.img");
    let status = std::process::Command::new("python3")
        .arg(format!("{REPO}/../../tools/build_d2_disk.py"))
        .arg(&out)
        .output()
        .expect("python3");
    assert!(status.status.success());
    let py_image = std::fs::read(&out).unwrap();
    let mut store = FileStore {
        blocks: vec![[0u8; SECTOR]; py_image.len() / SECTOR],
    };
    mkfs(&mut store, 16384, 256, 64, DEFAULT_UUID).unwrap();
    let mut fs = D2Fs::mount(store, MountOpts { writable: false }).unwrap();
    let store = fs.into_store();
    for (i, block) in store.blocks.iter().enumerate() {
        let py = &py_image[i * SECTOR..(i + 1) * SECTOR];
        assert_eq!(&block[..], py, "block {i} differs between builders");
    }
}
