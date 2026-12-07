//! 21.4c — source-anchor resolution for source-pinning tests.
//!
//! Pins historically read kernel sources via
//! `concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/...")`. That path is
//! correct only when this crate sits at `kernel/tests/r01a-host` inside
//! the real checkout; running a copied harness (the Phase-21 audit ran
//! one at /tmp/r01a-host-audit to escape the workspace `build-std`
//! config) produced 33 `os error 2` environment failures
//! indistinguishable from pin violations. A gate that fails on checkout
//! location eventually hides a real failure.
//!
//! Resolution order for every anchor (paths are repo-root-relative):
//!   1. `R01A_HOST_REPO_ROOT` (runtime env) — a copied harness points
//!      back at the real tree;
//!   2. `R01A_HOST_STAMPED_ROOT` stamped by build.rs when the real
//!      layout was present at compile time;
//!   3. `CARGO_MANIFEST_DIR/../../..` — the in-tree default.
//!
//! A missing anchor is reported as a wrong-invocation-root environment
//! error — never silently, and never as a pin violation.

use std::fmt;
use std::path::{Path, PathBuf};

/// Runtime override: a copied harness sets this to the real repo root.
/// Distinct from the build-time stamp name — cargo re-exports
/// rustc-env vars into the test process env, so a shared name would
/// let the stamp shadow the override under `cargo test`.
pub const REPO_ROOT_ENV: &str = "R01A_HOST_REPO_ROOT";

/// An anchor that could not be read at the resolved root. Distinct from
/// a pin violation: the source was never inspected.
#[derive(Debug)]
pub struct AnchorError {
    pub rel: String,
    pub path: PathBuf,
    pub root: PathBuf,
}

impl fmt::Display for AnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[R01A-HARNESS-ENV] wrong invocation root: source-pin anchor \
             '{}' is not readable at '{}' (root '{}'). The harness ran \
             from a copied checkout or wrong repository root — set \
             {}=/path/to/repo to point pins at the real tree. This is an \
             environment error, not a pin violation.",
            self.rel,
            self.path.display(),
            self.root.display(),
            REPO_ROOT_ENV
        )
    }
}

impl std::error::Error for AnchorError {}

/// Pure resolution order — runtime override, then the build-time stamp,
/// then the manifest-relative in-tree default.
fn resolve_root(
    runtime: Option<PathBuf>,
    stamped: Option<PathBuf>,
    manifest: &Path,
) -> PathBuf {
    runtime
        .or(stamped)
        .unwrap_or_else(|| manifest.join("../../.."))
}

/// Host-portability (Windows/MSVC): `std::fs::canonicalize` yields a
/// verbatim `\\?\C:\...` path on Windows, while the manifest-relative
/// default is a plain `C:\...`. Pins format, compare and `strip_prefix`
/// these roots, so the harness normalizes to the plain form on every
/// source (runtime override, stamp, default). On non-Windows hosts this
/// is the identity function.
pub fn normalize_root(root: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = root.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    root
}

/// The repository root anchors resolve against.
///
/// The runtime override (`R01A_HOST_REPO_ROOT`) wins; without it the
/// build-time stamp and then the manifest-relative in-tree default
/// answer, so a plain `cargo test` in the checkout needs no environment
/// at all. Every branch is normalized (see `normalize_root`).
pub fn repo_root() -> PathBuf {
    normalize_root(resolve_root(
        std::env::var_os(REPO_ROOT_ENV).map(PathBuf::from),
        option_env!("R01A_HOST_STAMPED_ROOT").map(PathBuf::from),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    ))
}

// ── host compatibility probes (Windows/MSVC port) ───────────────────
//
// Ten modules assert committed scripts ship executable (POSIX mode
// 100755 / the 0o111 bits). Windows has no POSIX mode on disk, so the
// property is UNVERIFIABLE there — it is neither true nor false. The
// probes below return `None` for that case and the callers emit one
// machine-greppable `[R01A-HOST-SKIP]` line; a skip is never a pass
// and never a panic, and the run wrapper counts the markers beside
// libtest's own tally. On unix the probes assert exactly what they
// asserted before (same masks, same messages).

/// The POSIX mode word of `path`, `Ok(None)` when the host carries no
/// POSIX mode (Windows).
pub fn posix_mode(path: &Path) -> std::io::Result<Option<u32>> {
    let md = std::fs::metadata(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Ok(Some(md.permissions().mode()))
    }
    #[cfg(not(unix))]
    {
        let _ = md;
        Ok(None)
    }
}

/// One explicit skip marker. Printed, never silent: `--nocapture` (the
/// port's run recipe) puts it on the wire and the wrapper tallies it.
pub fn skip_marker(what: &str, why: &str) {
    println!("[R01A-HOST-SKIP] {what}: {why}");
}

/// Assert `path` carries an executable bit. Skips (with a marker) on a
/// host without POSIX modes; panics when unreadable on any host.
pub fn assert_exec_bit(path: &Path, what: &str) {
    match posix_mode(path) {
        Ok(Some(mode)) => assert!(
            mode & 0o111 != 0,
            "{what} is not executable (mode {mode:o}) at {}",
            path.display()
        ),
        Ok(None) => skip_marker(what, "posix exec bit not representable on this host"),
        Err(e) => panic!("{what} unreadable at {}: {e}", path.display()),
    }
}

/// Assert `path`'s exact POSIX mode (e.g. 0o755 — the `100755` git mode
/// the pack-script pins exist for). Same skip rule as `assert_exec_bit`.
pub fn assert_posix_mode_eq(path: &Path, want: u32, what: &str) {
    match posix_mode(path) {
        Ok(Some(mode)) => assert_eq!(
            mode & 0o777,
            want,
            "{what} must be {want:o} at {}",
            path.display()
        ),
        Ok(None) => skip_marker(what, "posix mode not representable on this host"),
        Err(e) => panic!("{what} unreadable at {}: {e}", path.display()),
    }
}

/// Resolve a repo-root-relative anchor to a concrete path.
pub fn anchor_path(rel: &str) -> PathBuf {
    repo_root().join(rel)
}

/// Read an anchor under an explicit root. `Err` carries the
/// wrong-invocation-root diagnostic.
pub fn read_anchor_at(root: &Path, rel: &str) -> Result<String, AnchorError> {
    let path = root.join(rel);
    std::fs::read_to_string(&path).map_err(|_| AnchorError {
        rel: rel.to_string(),
        path,
        root: root.to_path_buf(),
    })
}

/// Read an anchor at the resolved repo root. Panics with the
/// wrong-invocation-root diagnostic when the anchor is absent — an
/// environment error, not a pin violation.
pub fn read_anchor(rel: &str) -> String {
    read_anchor_at(&repo_root(), rel).unwrap_or_else(|e| panic!("{e}"))
}

// ── generator serialization (harness contention fix) ─────────────────
//
// Generator-backed tests compile the Rust they emit into
// `target/<family>/` and run the result. Two of those at once crawl:
// measured in isolation on this host, two concurrent
// `cfgspace_projection.py` runs into one output directory took ~400 s
// where one run takes ~20 s, because both are compiling and launching a
// binary in the same place. Inside a single test binary four libtest
// threads reach such a generator within seconds of each other, and the
// suite stops making progress without failing anything.
//
// `generator_turn()` is a process-wide turnstile around every generator
// invocation: one runs, the rest wait for their turn and then run at
// full speed. It is re-entrant on one thread (a helper called from
// another generator-holding helper must not self-deadlock) and
// poison-tolerant like `HARNESS_TEST_LOCK`.

static GENERATOR_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    static GENERATOR_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Holds the generator turn until it drops. Bind it, never discard it:
/// `let _generator_turn = source_pins::generator_turn();`
#[must_use = "the generator turn is released as soon as this drops"]
pub struct GeneratorTurn {
    held: Option<std::sync::MutexGuard<'static, ()>>,
    trace: bool,
    start: std::time::Instant,
}

impl Drop for GeneratorTurn {
    fn drop(&mut self) {
        if self.held.is_some() {
            GENERATOR_DEPTH.with(|depth| depth.set(0));
            if self.trace {
                eprintln!(
                    "[gen-turn] released {:?} after {:?}",
                    std::thread::current().id(),
                    self.start.elapsed()
                );
            }
        }
    }
}

pub fn generator_turn() -> GeneratorTurn {
    if GENERATOR_DEPTH.with(|depth| depth.get()) > 0 {
        return GeneratorTurn {
            held: None,
            trace: false,
            start: std::time::Instant::now(),
        };
    }
    let trace = std::env::var_os("R01A_GENERATOR_TRACE").is_some();
    let start = std::time::Instant::now();
    if trace {
        eprintln!("[gen-turn] wait {:?}", std::thread::current().id());
    }
    let guard = GENERATOR_TURN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    GENERATOR_DEPTH.with(|depth| depth.set(1));
    if trace {
        eprintln!(
            "[gen-turn] acquired {:?} after {:?}",
            std::thread::current().id(),
            start.elapsed()
        );
    }
    GeneratorTurn {
        held: Some(guard),
        trace,
        start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In-tree invocation: the default resolution finds the real
    /// kernel source anchor.
    #[test]
    fn in_tree_root_resolves_kernel_anchor() {
        let src = read_anchor("kernel/src/sched/scheduler.rs");
        assert!(src.contains("fn begin_remote_migration"));
    }

    /// The shared tree resolves too (abi_gates reads shared/src).
    #[test]
    fn in_tree_root_resolves_shared_anchor() {
        let src = read_anchor("shared/src/syscall_abi.rs");
        assert!(src.contains("SYS_"));
    }

    /// Resolution order: a runtime override wins over the stamp, which
    /// wins over the manifest-relative default.
    #[test]
    fn resolution_order_runtime_stamp_manifest() {
        let manifest = Path::new("/any/manifest");
        let runtime = PathBuf::from("/runtime/root");
        let stamped = PathBuf::from("/stamped/root");
        assert_eq!(
            resolve_root(Some(runtime.clone()), Some(stamped.clone()), manifest),
            runtime
        );
        assert_eq!(
            resolve_root(None, Some(stamped.clone()), manifest),
            stamped
        );
        assert_eq!(
            resolve_root(None, None, manifest),
            manifest.join("../../..")
        );
    }

    /// Copied-checkout simulation: a fake repo tree under a tempdir
    /// serves anchors through `read_anchor_at`, exactly what a copied
    /// harness does once R01A_HOST_REPO_ROOT points at the real tree.
    #[test]
    fn copied_checkout_reads_through_explicit_root() {
        let dir = std::env::temp_dir().join(format!("r21-4c-fake-repo-{}", std::process::id()));
        let anchor = dir.join("kernel/src/sched");
        std::fs::create_dir_all(&anchor).unwrap();
        std::fs::write(anchor.join("scheduler.rs"), "// fake source\n").unwrap();

        let src = read_anchor_at(&dir, "kernel/src/sched/scheduler.rs").unwrap();
        assert_eq!(src, "// fake source\n");

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Missing anchor: a clear wrong-invocation-root error that names
    /// the override — distinguishable from any pin violation.
    #[test]
    fn missing_anchor_reports_wrong_invocation_root() {
        let root = Path::new("/definitely/not/a/repo");
        let err = read_anchor_at(root, "kernel/src/sched/scheduler.rs")
            .expect_err("missing anchor must error");
        let msg = err.to_string();
        assert!(msg.contains("wrong invocation root"));
        assert!(msg.contains(REPO_ROOT_ENV));
        assert!(msg.contains("environment error"));
        assert!(msg.contains("not a pin violation"));
    }

    /// Genuine mismatches still fail: the resolver faithfully returns
    /// the (wrong) content it finds, so a pin predicate applied to a
    /// corrupted tree fails as before — the gate still bites.
    #[test]
    fn genuine_source_mismatch_still_fails() {
        let dir = std::env::temp_dir().join(format!("r21-4c-corrupt-repo-{}", std::process::id()));
        let anchor = dir.join("kernel/src/sched");
        std::fs::create_dir_all(&anchor).unwrap();
        // A "corrupted" source: the pinned item is absent.
        std::fs::write(anchor.join("scheduler.rs"), "// corrupted\n").unwrap();

        let src = read_anchor_at(&dir, "kernel/src/sched/scheduler.rs").unwrap();
        let pin = || assert!(src.contains("fn begin_remote_migration"));
        let verdict = std::panic::catch_unwind(std::panic::AssertUnwindSafe(pin));
        assert!(verdict.is_err(), "pin must still fail on real mismatch");

        std::fs::remove_dir_all(&dir).ok();
    }
}
