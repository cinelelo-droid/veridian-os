use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const BZ_SETUP_SECTS_OFF: usize = 0x01f1;
const BZ_BOOT_FLAG_OFF: usize = 0x01fe;
const BZ_HEADER_MAGIC_OFF: usize = 0x0202;
const BZ_VERSION_OFF: usize = 0x0206;
const BZ_LOADFLAGS_OFF: usize = 0x0211;
const BZ_CODE32_START_OFF: usize = 0x0214;
const BZ_MIN_HEADER_SIZE: usize = 0x0218;
const BZ_DEFAULT_SETUP_SECTS: usize = 4;
const CPIO_NEWC_MAGIC: &[u8; 6] = b"070701";
const CPIO_CRC_MAGIC: &[u8; 6] = b"070702";
const CPIO_TRAILER: &[u8] = b"TRAILER!!!";
const DEFAULT_LINUX_BZIMAGE: &str = "target/linux-guest/bzImage";
const DEFAULT_LINUX_INITRAMFS: &str = "target/linux-guest/initramfs.cpio";

struct BzImageReport {
    size: u64,
    setup_sects: usize,
    protocol_version: u16,
    loadflags: u8,
    code32_start: u32,
    protected_offset: usize,
    protected_size: usize,
}

fn main() {
    println!("cargo:rerun-if-env-changed=VERIDIAN_LINUX_BZIMAGE");
    println!("cargo:rerun-if-env-changed=VERIDIAN_LINUX_INITRAMFS");

    if env::var_os("CARGO_FEATURE_LINUX_GUEST_EMBEDDED_PAYLOAD").is_none() {
        return;
    }

    let bz_image = payload_path("VERIDIAN_LINUX_BZIMAGE", DEFAULT_LINUX_BZIMAGE);
    let initramfs = payload_path("VERIDIAN_LINUX_INITRAMFS", DEFAULT_LINUX_INITRAMFS);

    let bz_report = validate_bzimage(&bz_image);
    let initramfs_size = validate_initramfs(&initramfs);

    println!("cargo:rerun-if-changed={}", bz_image.display());
    println!("cargo:rerun-if-changed={}", initramfs.display());

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let payload_dir = out_dir.join("linux_guest");
    fs::create_dir_all(&payload_dir).unwrap_or_else(|err| {
        fail(&format!(
            "failed to create embedded Linux payload directory {}: {}",
            payload_dir.display(),
            err
        ))
    });

    let bz_copy = payload_dir.join("bzImage");
    let initramfs_copy = payload_dir.join("initramfs.cpio");
    fs::copy(&bz_image, &bz_copy).unwrap_or_else(|err| {
        fail(&format!(
            "failed to copy VERIDIAN_LINUX_BZIMAGE from {} to {}: {}",
            bz_image.display(),
            bz_copy.display(),
            err
        ))
    });
    fs::copy(&initramfs, &initramfs_copy).unwrap_or_else(|err| {
        fail(&format!(
            "failed to copy VERIDIAN_LINUX_INITRAMFS from {} to {}: {}",
            initramfs.display(),
            initramfs_copy.display(),
            err
        ))
    });

    let generated = format!(
        "pub static BZ_IMAGE: &[u8] = include_bytes!(\"{}\");\n\
         pub static INITRAMFS: &[u8] = include_bytes!(\"{}\");\n",
        rust_string_path(&bz_copy),
        rust_string_path(&initramfs_copy)
    );
    fs::write(out_dir.join("linux_guest_payload.rs"), generated).unwrap_or_else(|err| {
        fail(&format!(
            "failed to generate embedded Linux payload Rust source: {}",
            err
        ))
    });

    println!(
        "cargo:warning=embedded Linux guest payload: bzImage={} bytes initramfs={} bytes protocol={:#x} setup_sects={} protected_offset={:#x} protected_size={} loadflags={:#x} code32_start={:#x}",
        bz_report.size,
        initramfs_size,
        bz_report.protocol_version,
        bz_report.setup_sects,
        bz_report.protected_offset,
        bz_report.protected_size,
        bz_report.loadflags,
        bz_report.code32_start
    );
}

fn payload_path(var: &str, default_workspace_relative: &str) -> PathBuf {
    let path = if let Some(raw) = env::var_os(var) {
        PathBuf::from(raw)
    } else {
        let manifest_dir =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"));
        let workspace_dir = manifest_dir.parent().unwrap_or(&manifest_dir);
        let default_path = workspace_dir.join(default_workspace_relative);
        println!(
            "cargo:warning={} not set; using default Linux payload {}",
            var,
            default_path.display()
        );
        default_path
    };

    if !path.is_file() {
        fail(&format!(
            "{} does not point to a file and no valid default payload was found: {}",
            var,
            path.display()
        ));
    }
    path
}

fn validate_initramfs(path: &Path) -> u64 {
    let bytes = fs::read(path).unwrap_or_else(|err| {
        fail(&format!(
            "failed to read initramfs {}: {}",
            path.display(),
            err
        ))
    });
    if bytes.is_empty() {
        fail(&format!("initramfs is empty: {}", path.display()));
    }
    if bytes.len() < CPIO_NEWC_MAGIC.len() {
        fail(&format!("initramfs header too small: {}", path.display()));
    }
    let magic = &bytes[..CPIO_NEWC_MAGIC.len()];
    if magic != CPIO_NEWC_MAGIC && magic != CPIO_CRC_MAGIC {
        fail(&format!(
            "initramfs is not an uncompressed newc/crc cpio archive: {}",
            path.display()
        ));
    }
    if !contains_subslice(&bytes, CPIO_TRAILER) {
        fail(&format!(
            "initramfs missing cpio TRAILER!!! record: {}",
            path.display()
        ));
    }
    bytes.len() as u64
}

fn validate_bzimage(path: &Path) -> BzImageReport {
    let bytes = fs::read(path).unwrap_or_else(|err| {
        fail(&format!(
            "failed to read bzImage {}: {}",
            path.display(),
            err
        ))
    });
    if bytes.len() < BZ_MIN_HEADER_SIZE {
        fail(&format!("bzImage header too small: {}", path.display()));
    }
    if read_u16(&bytes, BZ_BOOT_FLAG_OFF) != 0xaa55 {
        fail(&format!(
            "bzImage missing boot flag 0xaa55: {}",
            path.display()
        ));
    }
    if &bytes[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4] != b"HdrS" {
        fail(&format!(
            "bzImage missing HdrS setup header: {}",
            path.display()
        ));
    }
    let protocol_version = read_u16(&bytes, BZ_VERSION_OFF);
    if protocol_version < 0x0200 {
        fail(&format!(
            "bzImage boot protocol is too old ({:#x}): {}",
            protocol_version,
            path.display()
        ));
    }
    let setup_sects = match bytes[BZ_SETUP_SECTS_OFF] as usize {
        0 => BZ_DEFAULT_SETUP_SECTS,
        value => value,
    };
    let protected_offset = (setup_sects + 1) * 512;
    if protected_offset >= bytes.len() {
        fail(&format!(
            "bzImage protected-mode payload is missing: {}",
            path.display()
        ));
    }
    BzImageReport {
        size: bytes.len() as u64,
        setup_sects,
        protocol_version,
        loadflags: bytes[BZ_LOADFLAGS_OFF],
        code32_start: read_u32(&bytes, BZ_CODE32_START_OFF),
        protected_offset,
        protected_size: bytes.len() - protected_offset,
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|window| window == needle)
}

fn rust_string_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn fail(message: &str) -> ! {
    println!("cargo:error={}", message);
    panic!("{}", message);
}
