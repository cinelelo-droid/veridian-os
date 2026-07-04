use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const BZ_SETUP_SECTS_OFF: usize = 0x01f1;
const BZ_BOOT_FLAG_OFF: usize = 0x01fe;
const BZ_HEADER_MAGIC_OFF: usize = 0x0202;
const BZ_MIN_HEADER_SIZE: usize = 0x0218;
const BZ_DEFAULT_SETUP_SECTS: usize = 4;

fn main() {
    println!("cargo:rerun-if-env-changed=VERIDIAN_LINUX_BZIMAGE");
    println!("cargo:rerun-if-env-changed=VERIDIAN_LINUX_INITRAMFS");

    if env::var_os("CARGO_FEATURE_LINUX_GUEST_EMBEDDED_PAYLOAD").is_none() {
        return;
    }

    let bz_image = required_path("VERIDIAN_LINUX_BZIMAGE");
    let initramfs = required_path("VERIDIAN_LINUX_INITRAMFS");

    let bz_size = validate_bzimage(&bz_image);
    let initramfs_size = validate_nonempty_file(&initramfs, "initramfs");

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
        "cargo:warning=embedded Linux guest payload: bzImage={} bytes initramfs={} bytes",
        bz_size, initramfs_size
    );
}

fn required_path(var: &str) -> PathBuf {
    let Some(raw) = env::var_os(var) else {
        fail(&format!(
            "{} is required when feature linux-guest-embedded-payload is enabled",
            var
        ));
    };
    let path = PathBuf::from(raw);
    if !path.is_file() {
        fail(&format!(
            "{} does not point to a file: {}",
            var,
            path.display()
        ));
    }
    path
}

fn validate_nonempty_file(path: &Path, label: &str) -> u64 {
    let metadata = fs::metadata(path).unwrap_or_else(|err| {
        fail(&format!(
            "failed to stat {} {}: {}",
            label,
            path.display(),
            err
        ))
    });
    if metadata.len() == 0 {
        fail(&format!("{} is empty: {}", label, path.display()));
    }
    metadata.len()
}

fn validate_bzimage(path: &Path) -> u64 {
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
    bytes.len() as u64
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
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
