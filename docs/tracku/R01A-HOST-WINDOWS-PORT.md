# r01a-host on Windows/MSVC — host port (lane L3)

`kernel/tests/r01a-host` is the gate every lane authors pins into. Until
this port it compiled only on a unix host: ten modules imported
`std::os::unix::fs::PermissionsExt`, and the verification generators
under `docs/verification/` wrote cp1252 bytes and Windows
backslash-escaped `#[path="..."]` attributes. Three lanes had pins they
could not execute.

The port is a **compatibility layer**: on unix every assertion is the
assertion it always was; on Windows an unverifiable host property is an
explicit, machine-greppable SKIP — never a silent pass and never a
weakened oracle.

## The layer

### 1. POSIX mode probes (`src/source_pins.rs`)

```rust
pub fn posix_mode(path: &Path) -> std::io::Result<Option<u32>>   // None on Windows
pub fn assert_exec_bit(path: &Path, what: &str)                  // 0o111
pub fn assert_posix_mode_eq(path: &Path, want: u32, what: &str)  // e.g. 0o755
pub fn skip_marker(what: &str, why: &str)                        // prints the marker
```

Ten call sites now use them (`r38_6`, `r40_4`, `r42_3`,
`r_corr_w25_userfaultfd`, `r_e2e_shell_lifecycle`, `r_evid_corr`,
`r_tcg_ci`, `r_w25_io_uring`, `r_w25_landlock`, `track_u10`). On unix the
mask and the message are unchanged. On Windows the check prints

```
[R01A-HOST-SKIP] tools/release.sh: posix exec bit not representable on this host
```

and the run wrapper counts those lines beside libtest's own tally.

The helpers live in the **already-published** `source_pins` module on
purpose: a new `pub mod` in `lib.rs` would shift the `pub mod` census
cell that ~28 pins assert, for no gain.

### 2. Repository root

`source_pins::repo_root()` resolves runtime `R01A_HOST_REPO_ROOT` →
build-time stamp → manifest-relative default, and now normalizes every
branch (`normalize_root`): Windows `canonicalize()` returns a verbatim
`\\?\C:\...` path, which breaks `strip_prefix`/format comparisons
against the plain form. `build.rs` strips the same prefix from the
stamp. No environment variable is required for an in-tree run; a copied
harness still points back with `R01A_HOST_REPO_ROOT`.

**The value must be a Windows-form path** (`C:/...`, as `cygpath -m`
produces) when the harness spawns native tools — 49 modules read the
variable and many hand it to `git`/`python3`. An MSYS `/c/...` value is
not a repository to a native `git`.

### 3. Verification generators (`docs/verification/`)

* `read_text`/`write_text` carry `encoding="utf-8"`. The generators
  slice UTF-8 kernel sources (box-drawing characters in comments) and
  emit them into generated Rust; the Windows default codec (cp1252) both
  mangled the slice and wrote `0xA7` bytes that `rustc` rejected
  (`couldn't read production-executed.rs: stream did not contain valid
  UTF-8`).
* `_wincompat.rust_paths()` rewrites `#[path="..."]` attributes to
  forward slashes in every generated file. On Windows the absolute path
  embedded backslashes, and rustc read `\U`, `\l` as invalid escapes
  (`error: unknown character escape: 'U'`). The output is byte-identical
  to the Linux emission.

### 4. Runner

```
# build once (needs the shared build mutex)
bash scratch/lane3-r01a.sh build

# full suite, honest tally
bash scratch/lane3-r01a-run.sh

# one pin / module, seconds, no rebuild, no lock
bash scratch/r01a-pin.sh r_bootcheck_iomem_gate
bash scratch/r01a-pin.sh r_sec_regress1
bash scratch/r01a-pin.sh row33_ipc_call
```

`cargo test` must be started **outside** the worktree (`cd /tmp`): the
repo `.cargo/config.toml` sets `[unstable] build-std` for the
freestanding workspace, and cargo discovers config from the CWD
ancestry. The wrapper already does this and pins
`CARGO_TARGET_DIR=/tmp/r01a-win-target`.

## Tally (this host, this tip)

See `kernel/logs/lane3/r01a-host-windows-run.log` — the run's own
summary lines:

```
TALLY_PLACEHOLDER
```

Skips are listed in `=== skip markers ===` of the same log; every one
names the property and the reason.

## What is *not* a porting failure

The suite has never run at this tip (the full host suite was recorded as
uncertified, and CI is Linux-only). Pins whose expected value is a
census cell (line counts, `TRACK-U` row counts, `lib.rs` decl counts,
stage-window geometry) are red because the baseline drifted after they
were re-aimed, on any host. They are reported honestly, module by
module, and are not silenced here.
