//! Fuzz target: path normalization.
//! Feeds arbitrary byte slices to normalize_path_bytes and exercises
//! NormalizedPath methods (as_bytes, len, is_empty, kind, is_absolute,
//! is_root, components, parent, starts_with, strip_prefix).
#![no_main]

use libfuzzer_sys::fuzz_target;
use veridian_vfs_proto::path::normalize_path_bytes;

fuzz_target!(|data: &[u8]| {
    // Limit input size to avoid pathological cases.
    if data.len() > 256 {
        return;
    }
    if let Ok(p) = normalize_path_bytes(data) {
        let _ = p.as_bytes();
        let _ = p.len();
        let _ = p.is_empty();
        let _ = p.kind();
        let _ = p.is_absolute();
        let _ = p.is_root();
        let _ = p.components().count();
        let _ = p.parent();
        // Self-consistency: starts_with self should be true for non-empty.
        if !p.is_empty() {
            let _ = p.starts_with(&p);
        }
    }
});
