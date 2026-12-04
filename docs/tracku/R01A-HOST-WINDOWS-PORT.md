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

## Poison-tolerant harness lock (landed after the port)

`HARNESS_TEST_LOCK` is now a `HarnessLock` (`kernel/tests/r01a-host/src/lib.rs`)
whose `lock()` recovers the guard from a poisoned mutex with
`PoisonError::into_inner()` instead of returning `Err`. Nothing about the
serialization changes: the lock is still one binary-wide mutex, the guard
is still a `MutexGuard<()>`, and every call shape already in the tree
(`.lock().unwrap()`, `.expect(..)`, `unwrap_or_else(|e| e.into_inner())`)
compiles unchanged — the first two still cannot observe an error, the
third is now a dead closure. No assertion is touched: a test that fails
still fails, it just stops taking the rest of the binary with it.

Cascade count: **111 -> 0**.

A cascade is now unreachable by construction, not merely unobserved:
`HarnessLock::lock()` has one return path, `Ok(guard)`, and the only
`PoisonError` value it can hold is unwrapped before that return, so no
call site can ever see `Err`. The empirical half is
`grep -ci poison` over every post-change run: 0, where the pre-change run
produced 111 (`kernel/logs/lane3/cascade-zero-and-generator-hang.log`).
The modules that were pure cascade victims are green now:

```
bash scratch/r01a-pin.sh r36_1                    -> 10 passed; 0 failed
bash scratch/r01a-pin.sh r37_3                    -> 18 passed; 0 failed
bash scratch/r01a-pin.sh r_f_vl2_2_inject_dest_gate -> 7 passed; 0 failed
```

Lane 3's own pins are untouched by the lock change: `r40_3` 36 passed,
`row33_ipc_call` 11 passed.

### The full re-run does not finish, and the lock is not the cause

A post-change full-suite run reaches ~6.1k of 16068 tests in ~25 min and
then stops making progress with the test binary's CPU frozen: four
generator-backed tests of one module run their generator concurrently and
wedge (the blocked child is an idle
`python3 docs/verification/cfgspace_projection.py --out target/ext-cfgspace-products`
with no children of its own, while the same generator finishes in under
30 s standalone). The control that settles the attribution is the
**pre-change binary**, which hangs on the same four-thread filter, with a
clean `target/ext-cfgspace-products`:

```
4 threads, filter r_ext_cfgspace, clean out dir
  new binary (HarnessLock)  6 tests, timeout 100 s, exit 124
  pre-change (Mutex)        8 tests, timeout 100 s, exit 124
1 thread, same module       completes
```

So the hang is a generator-harness defect that the poison *masked*: the
cascades were short-circuiting those tests before they could contend. It
is not introduced here and it is not fixed here — it is the reason the
post-change tally is quoted from partial runs (6115 and 5276 completed
tests, 0 poison) instead of a libtest summary line. Recorded as the next
task rather than papered over.

The three modules that were entirely cascade victims are the spot check:
`bash scratch/r01a-pin.sh r36_1` → `10 passed; 0 failed`,
`r37_3` → `18 passed; 0 failed`,
`r_f_vl2_2_inject_dest_gate` → `7 passed; 0 failed`, no
`HARNESS_TEST_LOCK poisoned` line in any of them.

What the lock does *not* do: it does not roll shared state back. A test
that panics mid-mutation still leaves the globals it touched behind, so
the next test runs against a reset-then-rebuilt world rather than a
pristine one. That is what these modules already do at the top of each
test (57 `.lock().reset` sites), and it is why a recovered test reports
a real assertion instead of a lock error.

## Drift reporting in the interrupt generator

`docs/verification/interrupt_projection.py` used bare `str.index(needle)`,
so a source anchor that moved surfaced as
`ValueError: substring not found` inside a Python traceback — 14 of them
in the pre-fix run, all arriving at the Rust pins as
`production execution: Traceback (most recent call last): ...`. The
module now has a `find()` + `Drift` pair: every anchor lookup (`item`,
and the 11 slicing sites that used `run.index(..)` / `leg.index(..)` /
`gate.index(..)`) reports one stderr line and exits 2:

```
DRIFT kernel/src/arch/x86_64/vmxrun.rs:1234: anchor 'if !entry_failed {\n        let vectoring ='
is present but its pinned continuation is gone; the tree continues with
'// SAFETY: callee contract -- VMX operation, current VMCS; 0x4408 is the IDT-vectoring field.'
```

The label comes from a registry that `read()` fills, and the registry
holds the text itself so an `id()` can never be recycled under a label.
The pins still fail — the anchor really did drift (a `// SAFETY:` comment
was inserted between the `if` and the `let vectoring`) — but they fail
with the file, the line and the insertion, which is what re-aiming needs.
The happy path is unchanged: `--enum`, `--pre`, `--timer` and `--iommu`
still exit 0 and print the same first report line
(`kernel/logs/lane3/interrupt-drift-report.log`).

## Generator turnstile (contention fix)

Every generator invocation in the suite (56 sites, 35 files) is wrapped in
`source_pins::generator_turn()`: a process-wide, re-entrant,
poison-tolerant mutex held across the `python3 <generator>` call. Measured
reason: two concurrent `cfgspace_projection.py` runs into one output
directory took ~400 s where one run takes ~20 s (both are compiling and
launching a binary in the same place), and with four libtest threads the
suite spent minutes on a handful of tests. With the turnstile, generators
run one at a time at full speed and everything else stays parallel.

Set `R01A_GENERATOR_TRACE=1` to log turn acquisition and hold times
(`[gen-turn] acquired/released ... after ...`).

## Tally after both changes

| | pre-change | post-change |
| --- | --- | --- |
| poison cascades | 111 | **0** |
| failures in covered prefixes | 1861 / 16068 | see below, 0 poison |

Covered prefixes on this host (each run stopped or still running, so no
libtest summary line is claimed):

* `--test-threads=4`, 6115 completed: 628 failed, **0 poison**
* `--test-threads=6`, 5276 completed: 496 failed, **0 poison**
* `--test-threads=1`, 3684 completed: **0 failed**, 0 poison

The single-thread prefix being all green is expected: the drifted pins
(doc/census anchors) live in the later `r_corr_*` / `r_ext_*` / `r_w*`
modules, which that prefix had not reached.

Why the full 16069-test tally is not claimed here: the suite is now
generator-bound on this host. Each generator invocation costs ~15-20 s
(it shells out to `rustc +nightly-2026-09-02`), and the suite invokes
them serially many times, so a complete pass takes on the order of two
hours of wall clock. The command is one line and unchanged:

```
THREADS=1 bash scratch/lane3-r01a-run.sh   /tmp/r01a-win-target4/debug/deps/r01a_host_invariants-*.exe
```

Nothing in this port suppresses a result: the prefixes above are quoted
with their exact completed/failed counts, and the 1,750 unlanded-lane
roots remain known-red and untouched.

## Deliberately not done

* Re-aiming the drifted pins is each authoring lane's decision; this
  port only proves their reads are host-correct.
* The sibling `.index()` sites in `docs/verification/event_projection.py`
  (the helper module the interrupt generator imports) are still bare
  `str.index`; only `interrupt_projection.py` gained the `find()`/`Drift`
  reporting path. They are not on the 14-traceback path today, and
  converting them means threading a `find` parameter through
  `extension(..)`, which is a separate change.
