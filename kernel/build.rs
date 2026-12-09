//! Embedded Linux guest payload selection (blocker B1): the single
//! definition lives in `src/arch/x86_64/linux_boot.rs` and is included
//! verbatim below, so the env names, default repo paths, bzImage field
//! offsets and RAM-fit bound used here cannot drift from the
//! kernel/host vocabulary. This script only supplies the real env
//! values and a filesystem existence probe to
//! `resolve_linux_payload_selection`.
//! BzImage header validation (blockers B2/B3) likewise reuses the
//! shared `BzImageHeader::parse` below — protocol floor, in-image
//! `code32_start`, `kernel_alignment` when the protocol carries it,
//! the payload range, and the preferred-address span — plus the
//! shared guest-entry alignment refusal and the shared relocation
//! fit bound, so a payload that would fail guest preparation fails
//! this build instead of being embedded (and one preparation
//! accepts is not refused here).

#[allow(dead_code)]
#[path = "src/arch/x86_64/linux_boot.rs"]
mod linux_boot;

use linux_boot::*;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed={}", LINUX_PAYLOAD_BZIMAGE_ENV);
    println!("cargo:rerun-if-env-changed={}", LINUX_PAYLOAD_INITRAMFS_ENV);

    if env::var_os("CARGO_FEATURE_LINUX_GUEST_EMBEDDED_PAYLOAD").is_none() {
        return;
    }

    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR")
        .expect("CARGO_MANIFEST_DIR is set by Cargo")
        .to_string_lossy()
        .into_owned();
    let default_bzimage = format!(
        "{}/{}",
        manifest_dir.trim_end_matches('/'),
        LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL
    );
    let default_initramfs = format!(
        "{}/{}",
        manifest_dir.trim_end_matches('/'),
        LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL
    );

    let env_bzimage = env_value(LINUX_PAYLOAD_BZIMAGE_ENV);
    let env_initramfs = env_value(LINUX_PAYLOAD_INITRAMFS_ENV);

    let selection = resolve_linux_payload_selection(
        env_bzimage.as_deref(),
        env_initramfs.as_deref(),
        &default_bzimage,
        &default_initramfs,
        |path| Path::new(path).is_file(),
    )
    .unwrap_or_else(|error| {
        fail(&selection_error_message(
            &error,
            &default_bzimage,
            &default_initramfs,
        ))
    });

    let bz_image = PathBuf::from(selection.bzimage());
    let initramfs = PathBuf::from(selection.initramfs());

    let (bz_size, header) = validate_bzimage(&bz_image);
    let initramfs_size = validate_nonempty_file(&initramfs, "initramfs");
    // Relocation-aware fit (blockers B1/B3): the shared bound places
    // the kernel span at its `kernel_alignment`-relocated GPA and
    // the initramfs after that span, exactly as guest preparation
    // does, so the build accepts precisely the payloads preparation
    // accepts.
    validate_linux_payload_sizes(&header, initramfs_size).unwrap_or_else(|error| {
        fail(&selection_error_message(
            &error,
            &default_bzimage,
            &default_initramfs,
        ))
    });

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
            "failed to copy bzImage from {} to {}: {}",
            bz_image.display(),
            bz_copy.display(),
            err
        ))
    });
    fs::copy(&initramfs, &initramfs_copy).unwrap_or_else(|err| {
        fail(&format!(
            "failed to copy initramfs from {} to {}: {}",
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
        "cargo:warning=embedded Linux guest payload ({}): bzImage={} bytes initramfs={} bytes",
        if selection.from_env() {
            "env"
        } else {
            "default"
        },
        bz_size,
        initramfs_size
    );
}

fn env_value(var: &str) -> Option<String> {
    let raw = env::var_os(var)?;
    raw.to_str().map(str::to_owned).or_else(|| {
        fail(&format!(
            "{} is not valid UTF-8: {}",
            var,
            raw.to_string_lossy()
        ))
    })
}

fn selection_error_message(
    error: &LinuxPayloadSelectionError<'_>,
    default_bzimage: &str,
    default_initramfs: &str,
) -> String {
    match *error {
        LinuxPayloadSelectionError::IncompleteEnv { missing_env_var } => format!(
            "{} must be set together with the other Linux payload env var; \
             set both {} and {} or unset both to use the default payload at {} and {} \
             (feature linux-guest-embedded-payload)",
            missing_env_var,
            LINUX_PAYLOAD_BZIMAGE_ENV,
            LINUX_PAYLOAD_INITRAMFS_ENV,
            default_bzimage,
            default_initramfs
        ),
        LinuxPayloadSelectionError::EnvPathMissing { env_var, path } => {
            format!("{} does not point to a file: {}", env_var, path)
        }
        LinuxPayloadSelectionError::NoPayload => format!(
            "no Linux guest payload found: set {} and {} or place the payload at {} and {} \
             (feature linux-guest-embedded-payload)",
            LINUX_PAYLOAD_BZIMAGE_ENV,
            LINUX_PAYLOAD_INITRAMFS_ENV,
            default_bzimage,
            default_initramfs
        ),
        LinuxPayloadSelectionError::OversizeBzImage {
            protected_bytes,
            span_bytes,
        } => format!(
            "bzImage protected-mode payload is {} bytes (kernel span {} bytes \
             including init_size at its relocated load GPA), exceeding the \
             {}-byte guest RAM end",
            protected_bytes, span_bytes, LINUX_GUEST_RAM_END
        ),
        LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes,
            max_initramfs_bytes,
        } => format!(
            "initramfs is {} bytes, exceeding the {}-byte maximum that fits \
             at its load GPA after the relocated kernel span inside the \
             {}-byte guest RAM",
            initramfs_bytes, max_initramfs_bytes, LINUX_GUEST_RAM_END
        ),
    }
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

fn validate_bzimage(path: &Path) -> (u64, BzImageHeader) {
    let bytes = fs::read(path).unwrap_or_else(|err| {
        fail(&format!(
            "failed to read bzImage {}: {}",
            path.display(),
            err
        ))
    });
    // Build-time parity with the runtime validator (blocker B2): reuse
    // the shared header parse verbatim instead of re-checking a subset
    // of its fields here. The typed reason from `linux_boot.rs` is
    // carried into the build failure unchanged.
    let header = BzImageHeader::parse(&bytes).unwrap_or_else(|error| {
        let reason = match error {
            LinuxBootError::InvalidBzImage(reason)
            | LinuxBootError::InvalidLinuxPayload(reason) => reason,
        };
        fail(&format!("bzImage {}: {}", path.display(), reason))
    });
    // Build-time parity with the guest-entry gate (blocker B3): a
    // payload whose alignment the fixed guest load address cannot
    // honor would be refused before VM-entry, so refuse it here
    // with the same typed reason instead of embedding it.
    validate_linux_guest_entry_alignment(&header).unwrap_or_else(|error| {
        let reason = match error {
            LinuxBootError::InvalidBzImage(reason)
            | LinuxBootError::InvalidLinuxPayload(reason) => reason,
        };
        fail(&format!("bzImage {}: {}", path.display(), reason))
    });
    (bytes.len() as u64, header)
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
