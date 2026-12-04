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

The whole suite runs to completion on Windows/MSVC. Wrapper output:

```
$ bash scratch/lane3-r01a.sh build          # once, under the shared build mutex
$ THREADS=4 bash scratch/lane3-r01a-run.sh
=== run rc=101 ===
=== tally ===
passed=14188
failed=1861
skipped=13
=== libtest summary ===
test result: FAILED. 14189 passed; 1861 failed; 19 ignored; 0 measured; 0 filtered out; finished in 2682.71s
threads=4
```

The wrapper's `passed` is one lower than libtest's own count because one
SKIP marker is emitted on the same line as that test's `ok`, so the
`^test .* \.\.\. ok$` grep misses exactly that one; libtest's line is
authoritative. `19 ignored` are pre-existing `#[ignore]`s.

Evidence files:

* `kernel/logs/lane3/r01a-host-windows-run.log` — full run, 2683 s.
* `kernel/logs/lane3/r01a-windows-tally.txt` — root-vs-cascade split.
* `kernel/logs/lane3/r01a-skip-markers.txt` — the 13 skip markers.

### The 13 skips (all POSIX-mode only)

`grep -c '\[R01A-HOST-SKIP\]'` = 13, and each marker names the script
and the reason: `tools/release.sh`, `tools/linux-guest/build.sh`,
`check-abi-freeze.sh`, `check-boot-smoke.sh`, `test-verify-r02bi3a*.sh`
(4), the e2e-shell-lifecycle runner, the `u10` runner, and the three
`*_pack` scripts (io_uring / landlock / userfaultfd). They report as
`ok` **with** the marker on stdout, never as a silent pass; the marker
is the audit trail a Linux run does not need.

### The 1861 reds are not the port

* 111 are `HARNESS_TEST_LOCK poisoned: PoisonError` cascades: one root
  panic poisons the module-wide mutex and every later test in that
  module fails on `.lock().unwrap()` before making an assertion.
* 1750 are root failures at 1618 distinct panic sites across 830 of the
  1560 declared modules.
* Decisive check that reads resolve to *this* worktree and count its
  bytes exactly: the suite's live `kernel/src` recount is `176342`
  (`left:` in `r_w4_bzimage_consumer`, `r_w5_sharedframe_uc_iomem`,
  `r_w8_dma_bind_widen`), and an independent recount over the same 251
  files — `sum(b.count(b'\n'))` — is also `176342`. The pins that fail
  want `163741` / `161421` / …: historical snapshots from lanes that
  never landed here. Same story for anchor pins (`anchor "...` not
  found`, `CHAIN_BC=(` missing) and generator pins
  (`text.index(needle)` drift in `interrupt_projection.py`).
* No host-class signature in the failure set: `core.autocrlf=false` and
  only 14 of 3324 tracked sources carry CRLF (deliberate `-text`
  evidence); no `PermissionDenied`/`os error 5` outside the 13 SKIPs;
  no path-separator failure once `normalize_root()` is applied.

### Previously-unexecuted lane pins that now execute

| pin | before the port | now |
| --- | --- | --- |
| `r40_3` (lane 3's IPC/lifecycle pin, 36 tests) | `PermissionsExt` + `asm!` path: module did not compile | `36 passed; 0 failed; 16033 filtered out` |
| `r42_3::release_script_exists_and_is_executable` | did not compile (`PermissionsExt::mode`) | runs, prints `[R01A-HOST-SKIP] tools/release.sh: …` |
| `r38_6::build_sh_executable_and_pins_the_buildroot_version` | did not compile | runs, prints `[R01A-HOST-SKIP] tools/linux-guest/build.sh: …` |
| `r40_4`, `track_u10`, `r_corr_w25_*`, `r_e2e_shell_lifecycle`, `r_tcg_ci`, `r_evid_corr` | did not compile | run, skip-or-pass honestly |

`r_bootcheck_iomem_gate` (lane 7) and `r_sec_regress1` (lane 8) are not
in this worktree — they live on their own branches. The port makes them
runnable as-is on Windows; those lanes only need to run, from the repo
root of *their* worktree:

```
bash scratch/r01a-pin.sh r_bootcheck_iomem_gate
bash scratch/r01a-pin.sh r_sec_regress1
```

## What is *not* a porting failure

The suite has never run at this tip (the full host suite was recorded as
uncertified, and CI is Linux-only). Pins whose expected value is a
census cell (line counts, `TRACK-U` row counts, `lib.rs` decl counts,
stage-window geometry) are red because the baseline drifted after they
were re-aimed, on any host. They are reported honestly, module by
module, and are not silenced here.

## Deliberately not done

* The 111 poison cascades are a harness-fragility defect, identical on
  Linux, not a host gap. Fixing them means giving `HARNESS_TEST_LOCK`
  a poison-tolerant `lock()` shim in `lib.rs`, and `lib.rs` is itself
  censused by many pins (1559 `pub mod` decls, a decl block that
  modules assert line-for-line); that is a cross-lane change, not a
  port, so it is left for its own task.
* Re-aiming the drifted pins is each authoring lane's decision; this
  port only proves their reads are host-correct.
