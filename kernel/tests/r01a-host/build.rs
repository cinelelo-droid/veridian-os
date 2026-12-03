//! 21.4c — stamp the real repository root for source-pinning tests.
//!
//! Source pins resolve anchors against `R01A_HOST_REPO_ROOT` (see
//! `src/source_pins.rs`). When this crate is built in-tree we stamp the
//! discovered root at compile time; when built from a copied checkout
//! (the Phase-21 audit ran one at /tmp/r01a-host-audit) no stamp is
//! emitted and the runtime env var points pins back at the real tree.

use std::path::Path;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let root = Path::new(&manifest).join("../../..");
    // A probe anchor that only exists in the real VeridianOS checkout.
    let probe = root.join("kernel/src/sched/scheduler.rs");
    if probe.is_file() {
        let canon = root.canonicalize().expect("canonicalize repo root");
        // Windows: canonicalize() yields a verbatim `\\?\C:\...` path;
        // source_pins::repo_root normalizes that away (and re-normalizes
        // the runtime override and the default the same way), so the
        // harness always compares plain paths.
        let mut stamped = canon.display().to_string();
        if let Some(rest) = stamped.strip_prefix(r"\\?\") {
            stamped = rest.to_string();
        }
        // Stamped root — cargo re-exports rustc-env vars into the test
        // process env, so this MUST use a different name than the
        // runtime override or it would shadow it under `cargo test`.
        println!("cargo:rustc-env=R01A_HOST_STAMPED_ROOT={stamped}");
    } else {
        println!(
            "cargo::warning=r01a-host built outside the real checkout: \
             repo root probe {} not found — source-pin tests require \
             R01A_HOST_REPO_ROOT=/path/to/repo at run time",
            root.display()
        );
    }
    println!("cargo:rerun-if-env-changed=R01A_HOST_REPO_ROOT");
}
