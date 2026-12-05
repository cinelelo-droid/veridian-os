# CI boot gate — the native end-to-end PASS/FAIL entry point

`tools/ci-boot-smoke.ps1` is the **single reproducible entry point** for a
native end-to-end boot verdict on a Windows host. It answers exactly one
question with an exit code:

> boot → service domains alive → shell prompt → one command executed

```
0  PASS           every mode-appropriate marker observed, in order, no forbidden line
2  BOOT-FAIL      a marker missing or out of order, a forbidden line, QEMU died early
3  HARNESS-FAIL   build / tooling / environment error before any evidence
```

Those are the same three codes `tools/check-boot-smoke.sh` (the Linux TCG gate)
already uses, so a CI job can treat the two gates identically.

## One marker list, two gates

The gate does **not** carry its own copy of the expected markers. At runtime it
parses `tools/check-boot-smoke.sh` and reads:

| bash symbol | meaning |
|---|---|
| `SMOKE_SPINE` | the ordered pre-claim spine: PCI BDF, initramfs, registry, vblk, vfs, console |
| `SMOKE_SPINE_EXT` | the later manifest spawns + pm delegation (unclaimed profile) |
| `PM_CHAIN` | pack mapped → door armed → registered as pm |
| `SMOKE_PRESENCE` | racing-domain presence set (`[VFS] serving`, `[SHELL] prompt up`, …) |
| `UART_MARKERS` | post-claim console evidence: `U3WIRE`, `veridian> ` |
| `PROBE_LS_MARKERS` | the `ls` namespace header lines, anchored sole-line |
| `PROBE_PS_MARKER`, `PROBE_PS_ROWS` | the pm-door `LIST` header and one row per seeded domain |
| `PROBE_RUN_SPAWN_MARKER`, `PROBE_BOGUS_LINE`, `PROBE_RUN_CMD`, `PROBE_BOGUS_CMD` | the `run` legs |
| `FORBIDDEN_PATTERNS` | `FATAL`, `PANIC`, `panic`, `FAIL`, `unhandled`, `This is fatal`, `spawn denied`, `spawn deferred`, `claim failed` |

Editing the marker chain in one place edits it for both gates; the two cannot
drift. Extraction is **fail-closed**: an empty array is `HARNESS-FAIL`, never a
vacuous pass. (This is not theoretical — the first version of the parser let the
one-line `PROBE_LS_MARKERS=("vfs:" "tmpfs:")` form swallow the next array and
silently alias it to `PROBE_PS_ROWS`; the self-test caught it.)

Matching semantics are copied from the bash gate rather than reinvented:
`|`-joined markers are fragment-aware with **non-decreasing line numbers** (each
fragment is one atomic `print()`, so an interleaving domain write can land
between them but not reorder them), and console answers are matched on anchored
sole-line regexes so the refusal text `vfs: not registered` can never satisfy
the `vfs:` header leg.

## What already ran on this host, and what did not

Measured, not assumed:

| Piece | State on this host | Consequence |
|---|---|---|
| `tools/check-boot-smoke.sh` | **runs, but not here** | hardcodes `/usr/share/OVMF/OVMF_CODE_4M.fd`, requires `qemu-system-x86_64` on `PATH`, and uses `-chardev pipe` + `mkfifo` |
| `tools/run-userland-tcg.sh` | **not runnable here** | Linux paths (`/usr/share/OVMF`), `mkfifo`, `timeout`, PATH `qemu-system-x86_64` |
| `tools/run-qemu.ps1` | runs on Windows | but `-serial stdio` only, **no captured log and no probe injection** — cannot produce a machine-checkable verdict, and it *downloads* OVMF (`retrage.github.io`) |
| `qemu-system-x86_64.exe` | present at `C:\Program Files\qemu\` | **not on `PATH`** — the bash gates' `command -v` preflight fails |
| OVMF | `share\edk2-x86_64-code.fd` + `share\edk2-i386-vars.fd` | present, but not at any path the bash gates look at |
| `llvm-objcopy` | **not on `PATH`** | lives in the pinned toolchain: `%USERPROFILE%\.rustup\toolchains\nightly-2026-09-02-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\bin\llvm-objcopy.exe` |
| `python3` | present (3.12.9) | fine |
| `mkfifo` | exists in MSYS | but a **native Windows `qemu.exe` cannot open an MSYS FIFO**, so the pipe-chardev design is not portable |
| Rust targets | `x86_64-unknown-none`, `x86_64-unknown-uefi` installed | builds can proceed |

The gate closes every one of those gaps without a network fetch: it resolves
QEMU (PATH → `C:\Program Files\qemu`), finds OVMF next to that binary, finds
`llvm-objcopy` inside the pinned rustup toolchain, and replaces the pipe chardev
with a **localhost TCP chardev** (`-chardev socket,…,server=on,wait=on`). A
socket is bidirectional, so the serial stream drains byte-exactly into a log
file *and* probe commands inject back — the same evidence shape as the FIFO
pair, on a host that has no FIFOs. `wait=on` means QEMU blocks until the harness
connects, so no early boot bytes are lost.

## Gating another worktree (the interface other lanes use)

`-RepoRoot` points the gate at a tree other than its own. This is the
supported way to answer *"does MY branch boot and serve the chain?"* with the
gate from a reviewed branch — you do not copy this harness into your tree, and
you do not merge it first.

```powershell
powershell -ExecutionPolicy Bypass -File C:\wt\n9-ci\tools\ci-boot-smoke.ps1 `
  -RepoRoot C:\wt\your-lane `
  -Mode Boot
```

Concretely, with this lane's absolute paths as they exist on this host:

```powershell
$GATE = 'C:\Users\leo1l\Haze\repos\veridian-wt\n9-ci\tools\ci-boot-smoke.ps1'
powershell -ExecutionPolicy Bypass -File $GATE -RepoRoot 'C:\Users\leo1l\Haze\repos\veridian-wt\<your-worktree>' -Mode Boot -TimeoutSec 1500
```

### What `-RepoRoot` actually retargets

| read from the target tree | why |
|---|---|
| `cargo` workspace + `Cargo.lock` | the gate builds *that* tree, at that tree's root — `-Tagent.ld` / `-Tinit/linker.ld` resolve there |
| `manifest/userland.toml` via its `tools/manifest.py` | the roster is the target's declaration, not a stale copy |
| `tools/build_d1_disk.py` | the D1 image is produced by the target's writer |
| `tools/check-boot-smoke.sh` | by default the marker chain is the *target's* declared expectation |
| `target/` | build artifacts and the run dir (`<RepoRoot>/target/runs/ci-boot-<stamp>`) |

**Writes:** cargo's `target/` and the run dir under the target tree, plus QEMU's
throwaway `OVMF_VARS.fd` copy. No source file is touched.

**Requirements in your tree** (all of these are baseline files): `manifest/userland.toml`,
`tools/manifest.py`, `tools/build_d1_disk.py`, `tools/check-boot-smoke.sh`.
If you are reviewing somebody else's tree, pin the marker chain so their edit to
`check-boot-smoke.sh` cannot weaken the review:

```powershell
powershell -ExecutionPolicy Bypass -File $GATE -RepoRoot <their-worktree> -Mode Boot `
  -MarkerSource 'C:@@Users@@leo1l@@Haze@@repos@@veridian-wt@@n9-ci@@tools@@check-boot-smoke.sh'
```

`-SkipBuild` on someone else's tree means "their artifacts are current, do not
rebuild" — only valid if that tree was just built. Without it the gate builds
the target tree itself.

### The three failures that usually block a lane here

These are the exact symptoms lanes have hit, and the gate already absorbs all
three — none of them need a workaround in your branch:

- **`objcopy` not found.** The gate resolves `llvm-objcopy` (or `rust-objcopy`)
  from the pinned rustup toolchain (`llvm-tools-preview`), not from `PATH`.
  Nothing to install or export.
- **OVMF not found / wants a download.** The gate takes the pflash pair from
  the QEMU binary's own `share\` (`edk2-x86_64-code.fd` + `edk2-i386-vars.fd`).
  It never fetches anything; a missing pair is `HARNESS-FAIL` 3, not a download.
- **0-byte serial log.** Nearly always the transport, not the guest. Run
  `tools/ci-boot-transport-probe.ps1` first: in ~15 s it proves QEMU+OVMF
  launch, the socket accepts, and bytes land in a file, without touching your
  build. The gate uses a `server=on,wait=on` socket chardev precisely so no
  early boot bytes are lost; a `-serial file:` design could not inject probes
  at all.

### Boot a pinned snapshot, never a moving worktree

Every harness defect this project has paid for came from booting a tree that was
being edited underneath the gate. Pin the commit first; `git archive` produces a
tree with no `.git`, so nothing can move while QEMU runs:

```bash
SNAP="/c/.../veridian-wt/n9-ci/target/snapshots/$(git -C /c/.../n9-ci rev-parse HEAD)"
mkdir -p "$SNAP" && git -C /c/.../n9-ci archive HEAD | tar -x -C "$SNAP"
```

```powershell
powershell -ExecutionPolicy Bypass -File tools/ci-boot-smoke.ps1 `
  -RepoRoot "target/snapshots/<sha>" -Mode Boot -TimeoutSec 1200 -SilenceTimeoutSec 180
```

**Trap: a snapshot nested inside a worktree doubles the kernel linker script.**
cargo merges the `.cargo/config.toml` of *every ancestor directory* and
**concatenates** `rustflags` arrays instead of overriding them. Under
`<worktree>/target/snapshots/<sha>` cargo therefore sees the snapshot's config
*and* the enclosing worktree's identical config, so the kernel links with
`-Tkernel/linker.ld` twice; rust-lld runs `SECTIONS` twice and lays
`.text`/`.rodata`/`.data` all down at `0x200000`:

```
rust-lld: error: section .rodata load address range overlaps with .data
  >>> .rodata range is [0x200000, 0x21CDE7]
  >>> .data  range is [0x200000, 0xA3C2E7]
```

That is `HARNESS-FAIL` 3 at BUILD and it reads like a kernel-source regression
when it is not. See it without building anything:

```bash
cd <snapshot> && cargo -Z unstable-options config get target.x86_64-unknown-none.rustflags
# -> [..., "-C", "link-arg=-Tkernel/linker.ld", ..., "-C", "link-arg=-Tkernel/linker.ld", ...]   # twice
```

`014181681` fixed the gate rather than the snapshot layout: `Invoke-Cargo`
derives `RUSTFLAGS` from the target tree's own config, with every `-T<script>`
rewritten to an absolute path inside that tree, so the flags are single-copy
and a snapshot never links with the worktree's `linker.ld`. Note what does
*not* work: setting `RUSTFLAGS=''`. PowerShell 5.1 turns `$null` into `''`, and
a present-but-empty `RUSTFLAGS` makes cargo ignore config rustflags entirely —
so the kernel links with the default layout and fails the same way, for a
different reason.

### If your change straddles the UART claim

The gate detects `[uart] claimed by` on the wire and switches to the console
domain's own UART-direct evidence (`U3WIRE`, `veridian> `, and the injected
`ls`/`ps`/`run` answers). After the claim, later `SYS_PRINT` markers are held in
the kernel's 8192-byte ring and never reach the log. That is the one limit you
cannot engineer around from the host side: if your marker is genuinely
ring-held, it cannot be asserted from the serial capture, and asserting it
would be a false pass. Use `-Mode Assert -Log <capture>` to re-judge any log
you already have without rebuilding.

## How to run it on this host

From the worktree root, in PowerShell:

```powershell
# 0. Does this host's boot transport work at all? (no build, ~15 s)
powershell -ExecutionPolicy Bypass -File tools\ci-boot-transport-probe.ps1

# 1. Cheapest: prove the gate itself is trustworthy (offline, ~2 s).
powershell -ExecutionPolicy Bypass -File tools\test-ci-boot-smoke.ps1

# 2. Build + assemble the image, then check reproducibility. No boot.
powershell -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Mode Reproducibility

# 3. The real thing: build -> image -> headless QEMU -> ordered-chain verdict.
powershell -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Mode Boot -TimeoutSec 1500

# 4. Re-judge a capture someone else produced (no build, no QEMU, no network).
powershell -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Mode Assert -Log path\to\serial.log
```

Useful flags: `-SkipBuild` (reuse `target/` artifacts), `-WithAssistant` (stage
the optional assistant member), `-Memory`, `-TimeoutSec`, `-ProbeTimeoutSec`,
`-Qemu`, `-OvmfCode`, `-OvmfVars`, `-RunRoot`, `-ShowCommand`, `-NoLock`.

Every run writes a sidecar `<run-dir>\boot-gate.cmd.txt` recording the branch,
base commit, dirty-tree state, effective flags, the resolved QEMU command line,
`QEMU_PID`, `stop_reason`, per-marker `marker_ok=` / `marker_missing=` rows, the
image inventory hashes and `VERDICT: PASS|BOOT-FAIL|HARNESS-FAIL`. A run that
skipped the build or ran from a dirty tree says so, so it cannot overclaim.

The gate honours the shared-resource protocol: it takes `.lck-build` around
cargo and `.lck-qemu` around QEMU, and releases both in a `finally` path
(including on failure). It never reclaims `.lck-qemu-manual`.

### The transport probe

`tools/ci-boot-transport-probe.ps1` isolates the one thing `-Mode Assert` cannot
test: whether this host actually launches QEMU + OVMF, exposes COM1 on a
bidirectional chardev, and drains it byte-exactly into a file. It boots OVMF
alone -- no cargo, no VeridianOS image -- for a few seconds and reports the
resolved binaries, whether the socket accepted a connection, how many bytes
arrived, and the first bytes on the wire.

Observed on this host:

```
[transport-probe] qemu: C:\Program Files\qemu\qemu-system-x86_64.exe
[transport-probe] ovmf: C:\Program Files\qemu\share\edk2-x86_64-code.fd
[transport-probe] qemu lock acquired after 0s
[transport-probe] qemu pid 7840, serial socket 127.0.0.1:63432 (server=on,wait=on)
[transport-probe] TCP serial connect OK
[transport-probe] captured 111 bytes to ...\target\runs\transport-probe\ovmf-serial.log
[transport-probe] first bytes on the wire:
    [=3h[=3h[=3h  >>Start PXE over IPv4.
[transport-probe] PASS: QEMU + OVMF launch, COM1 is bidirectional, and the stream drains byte-exactly to a file.
```

The leading ANSI escapes are OVMF's own; that they arrived at all proves
`server=on,wait=on` loses no early bytes. This is transport evidence only -- it
makes no claim about the OS.

## Validated so far (and what that does and does not prove)

Two levels were exercised, and they prove different things.

**Level 1 -- `-Mode Assert`, offline.** This proves the assertion engine:
marker extraction, ordering, anchored matching, forbidden scan, exit-code
contract. It does **not** prove a boot.

`tools/test-ci-boot-smoke.ps1` runs five cases and requires the exact code:

| case | expected | why |
|---|---|---|
| `pass-claimed-console.log` | 0 | full ordered chain, claimed mode (boot → services → prompt → 4 command legs) |
| `fail-missing-exit-verdict.log` | 2 | the pid-bound `wait pid=N exited code=7` leg deleted |
| `fail-spine-out-of-order.log` | 2 | every marker present, two spine entries swapped → proves *order*, not presence |
| `kernel/logs/g8/timeout-bound/serial.log` | 2 | a **real** 6.6 MB early-boot capture with no userland and no prompt — an honest FAIL on real wire data |
| nonexistent log | 3 | unreadable input must be HARNESS-FAIL, not a boot verdict |

Fixtures live in `tools/testdata/ci-boot-smoke/` and are **shape-faithful
synthetic transcripts**, labelled as such in the file: every line form is taken
verbatim from `docs/QUICKSTART.md`'s table and the bash marker arrays. They
exist to test the gate. They are not boot evidence, and nothing in this
directory should ever be cited as such.

**Level 2 -- `-Mode Boot`, live.** Four real QEMU TCG boots of the image
`08feded1dcbed714292c69b491f060905af398f59977c66b11f188e7647605b1` (built from
`alpha/l9-ci`, first at `284a637ee`). All four exited `2` (BOOT-FAIL):

| phase | `180906` | `182808` | `183743` | `082922` |
|---|---|---|---|---|
| P1 boot | OK 3/3 | OK 3/3 | OK 3/3 | OK 3/3 |
| P2 service domains alive | OK 3/3 | OK 3/3 | OK 3/3 | OK 3/3 |
| P3 shell prompt | **FAIL** (no `veridian> `) | OK 2/2 | OK 2/2 | OK 2/2 |
| P4 one command executed | FAIL 0/13 | FAIL 0/13 | **OK 13/13** | **OK 13/13** |
| P0 forbidden line | `[REG] ... FAIL` | `[REG] ... FAIL` | `[REG] ... FAIL` | **`[D3] FAIL reason=vfs-read-range`** |

Run `082922` came out of the CI wrapper. It is the most informative of the
four, because it falsified two claims this document previously made:

- **`[REG] reply-failure tolerated: PASS`** -- the registry defect did **not**
  reproduce. It is intermittent (3 of 4 boots), not deterministic. It is
  tracked as a known-red on that basis, not because it fires every time.
- The forbidden hit was a **different** line, `[D3] FAIL reason=vfs-read-range`
  (line 2171). The gate refused to classify it as `REG-REPLY-FAILURE` and
  reported an unclassified failure -- which is exactly the guarantee the
  narrow matching exists for, demonstrated on real wire data rather than on a
  fixture.

`[D3] FAIL reason=vfs-read-range` is **not** in the known-red table. It was
observed once, it is a new failure mode, and adding it without the owning
lane's diagnosis would be the widening this document warns against. It is
recorded here as an open, unclassified finding for the vfs/blk lane.

Run `183743` first proved the end-to-end path: `ls` namespace headers on their
own lines (`vfs:` `tmpfs:`), the pm-door `ps` header plus all seven live seed
rows, `spawned bye pid=... state=live` with its pid-bound
`wait pid=... exited code=7`, and the typed `run nosuchprobe: no-such-program`
refusal. `082922` reproduced all of it independently.

Two distinct forbidden defects have now been observed (the tracked one is
described in the KNOWN-RED section):

```
# 3 of 4 boots -- tracked as KNOWN-RED REG-REPLY-FAILURE
line 2226: [REG] reply-failure tolerated: FAIL
line 2225: [REG] diag probe=1 start=0 timed_out=0 spins=2000001 post=1

# 1 of 4 boots -- UNCLASSIFIED, open finding
line 2171: [D3] FAIL reason=vfs-read-range
```

`SMOKE_PRESENCE` expects `[REG] reply-failure tolerated: PASS`, and `FAIL` is a
forbidden token in both gates -- so these are genuine defects on the tree, not
harness artefacts. The registry one is also why `[registry] Returning error
status! Words: UNKNOWN` recurs. This lane's gate is what surfaced both; fixing
them belongs to the registry and vfs/blk lanes.

**Two honest caveats.**

1. Run `180906` missed the prompt where the two later runs caught it. That is
   TCG timing, not a gate change -- P3 is a live-prompt assertion and the
   prompt arrives on a domain schedule. It is recorded here rather than
   smoothed over: P3 has been observed both ways.
2. The forbidden scan originally aborted the boot loop on the first hit, which
   is why run `182808` shows P4 as 0/13: the loop stopped before the probes
   could answer. The gate now records the forbidden line, keeps collecting for
   `-ProbeTimeoutSec` so the command legs still report, and only then judges.
   The verdict is unchanged (a forbidden line always fails); what changed is
   that run `183743` could show P4 at 13/13 and isolate the failure to exactly
   one line.

## KNOWN-RED: tracked defects, never tolerations

The gate carries a small table of defects it *expects* to observe on the
current tree. An entry **classifies** a failure; it never excuses one:

- verdict stays `BOOT-FAIL`, exit code stays `2`;
- the sidecar records `known_red=<id>|owner=<lane>|tolerated=false`;
- the report prints a `[KNOWN-RED]` phase line and a dedicated block with the
  expected marker, the observed marker and the owner.

The point is triage. A reviewer reading a CI failure must be able to tell
"the registry regression we already know about" apart from "the tree or the
harness broke in a new way". A red you can name beats a red you must
re-diagnose every run.

### Current entry

```
REG-REPLY-FAILURE                       owner: registry   added 2026-12-03
  forbidden line : [REG] reply-failure tolerated: FAIL
  requires (same line): [REG] diag probe=1 start=0 timed_out=0 spins=2000001 post=1
  expected by    : SMOKE_PRESENCE -> [REG] reply-failure tolerated: PASS
  observed       : 3/3 TCG boots; run 20261203-183743 serial.log line 2226, diag line 2225
  effect         : registry lookups then answer "Returning error status! Words: UNKNOWN";
                   service registration still completes, so P1-P4 can pass behind it
```

### Matching is deliberately narrow

The forbidden line must match **and** its diagnostic companion must be present
on one line. That is what stops the entry from becoming a blanket excuse:

- `[REG] reply-failure tolerated: FAIL` **without** the `diag probe=1 … post=1`
  line is **not** known-red — it reports as an unclassified `MISSING` failure;
- a different forbidden token (`FATAL`, `PANIC`, `spawn denied`, …) is never
  known-red;
- a new failure mode in the registry that produces a different diagnostic also
  fails unclassified.

All three of those are asserted by self-test cases, not just documented.

**Retiring an entry:** delete it from `$KnownRedTable` once the owning lane
lands the fix. Do not widen it, do not add a second line to `Expect`. When the
registry fix lands, `REG-REPLY-FAILURE` should be removed in the same MR that
proves `reply-failure tolerated: PASS` on the wire.

## Booting through the CI wrapper

`tools/ci-run-boot-gate.ps1` is the job a pipeline runs. It refuses to emit a
boot verdict from a harness that cannot classify its own cases:

```
step 1/2  tools/test-ci-boot-smoke.ps1        -> must pass (7 cases)
step 2/2  tools/ci-boot-smoke.ps1 -Mode Boot  -> the verdict
step 3    publish                             -> artifacts + summary.txt
```

```powershell
# boot-only (artifacts assumed current), the CI default
powershell -ExecutionPolicy Bypass -File tools\ci-run-boot-gate.ps1

# build first, then boot
powershell -ExecutionPolicy Bypass -File tools\ci-run-boot-gate.ps1 -Build

# gate another worktree and publish under it
powershell -ExecutionPolicy Bypass -File tools\ci-run-boot-gate.ps1 `
  -RepoRoot C:\Users\leo1l\Haze\repos\veridian-wt\<lane> -Build
```

Exit codes are the gate's own — `0` PASS, `2` BOOT-FAIL, `3` HARNESS-FAIL — so a
pipeline can branch on them without knowing which script said what. A step-1
failure is reported as `3`, never as `2`: "the ruler is broken" and "the tree is
broken" must not collapse into one answer.

### What gets published

`target/ci-artifacts/boot-gate-<stamp>/` (override with `-ArtifactDir`):

| file | contents |
|---|---|
| `summary.txt` | verdict, exit code, known_red, branch, base, tree, image hash, serial sha256, mode |
| `boot-gate.cmd.txt` | the gate's sidecar: resolved QEMU command, `QEMU_PID`, `stop_reason`, per-marker `marker_ok=`/`marker_missing=` rows, image inventory |
| `serial.log` | the raw COM1 capture the verdict was computed from |
| `build.log` | present only when the run built |
| `gate.log` / `selftest.log` | the child outputs, verbatim |

`serial.log` is the important one: anyone can re-run the verdict on it offline
with `-Mode Assert -Log <file>` without a build, a boot, or network.

## Artifact freshness: FRESH / STALE / UNKNOWN

`-SkipBuild` reuses `target/` verbatim. Without a freshness check, a verdict
from yesterday's binaries is indistinguishable from one describing today's
sources -- the gate would attesting a tree it never built. Every run now
computes a class and every published `summary.txt` carries it:

| class | meaning |
|---|---|
| `FRESH` | a build fingerprint exists, every artifact hash matches it, and no build input is newer than the recorded build |
| `STALE` | an artifact hash differs from the fingerprint, or a build input is newer than the oldest artifact / the recorded build |
| `UNKNOWN` | no fingerprint (the tree was never built by this gate) and the mtimes do not prove staleness either. Never reported as `FRESH` |

Two independent signals, because each alone is weak:

- **mtime ordering.** Every artifact must be newer than the newest build input
  (`.rs`, `.toml`, `.ld`, `.lock` outside `target/` and `.git`). Cheap, and it
  works on a tree that has never run this gate, but a clock skew or a fresh
  checkout can mislead it.
- **build fingerprint.** `target/ci-build-fingerprint.json` records each
  artifact's sha256, the image hash and the build time. It is written **only
  by a real build** -- a `-SkipBuild` run can never launder a stale set into
  `FRESH` for the next run. A hash mismatch is proof of staleness that no
  timestamp can fake.

### A STALE set fails the run

In `-Mode Boot`, `STALE` exits **3 (HARNESS-FAIL)**, not 2: the gate cannot
attest the tree, so it has no business emitting a boot verdict. The message
names the exact input and artifact:

```
[ci-boot-smoke] artifact freshness: STALE
[ci-boot-smoke] HARNESS-FAIL: refusing to boot a STALE artifact set: newest input
  2026-12-04T09:48:23Z (...\kernel\src\main.rs) is newer than the oldest artifact
  2026-12-03T18:07:05Z (veridian-bootloader.efi).
  Rebuild (drop -SkipBuild) or pass -AllowStale to record the staleness and proceed anyway.
```

`-AllowStale` proceeds for forensics and records `stale_allowed=true` plus the
reason in the sidecar and the summary, so a stale verdict can never be mistaken
for a current one. `-Mode Image` / `Reproducibility` report the class without
failing (they make no boot claim).

### Observed on this host

```
$ touch kernel/src/main.rs          # mtime only, content unchanged
$ ... -Mode Boot -SkipBuild
artifact freshness: STALE          -> HARNESS-FAIL, exit 3, refused before QEMU
$ ... -Mode Boot -SkipBuild        # after `touch -t` restored the mtime
artifact freshness: UNKNOWN        (no fingerprint yet)
$ ... -Mode Image                  # real build -> fingerprint written
artifact freshness: UNKNOWN -> fingerprint written
$ ... -Mode Image -SkipBuild
artifact freshness: FRESH
```

Hash mismatch, with mtimes deliberately unchanged:

```
$ cp bye bye.bak; printf 'x' >> bye     # bytes differ, timestamp identical
$ ... -Mode Image -SkipBuild
artifact freshness: STALE               # caught by the fingerprint, not by time
$ mv bye.bak bye
artifact freshness: FRESH
```

## Spec decisions (2026-12-04)

Lane 6 produced the evidence that the gate's SPEC, not the tree, was wrong: a
healthy boot failed P0 by construction. Two decisions, both written down here
because a gate's expectations are part of the specification.

### D1 -- `FAIL` is a severity VALUE, not a wedge token

`FORBIDDEN_PATTERNS` contains the bare token `FAIL`, while S10 is
`[REG] reply-failure tolerated: <PASS|FAIL|SKIP>`. Requiring that line and
forbidding its token at the same time cannot both be true: any image that
reports `FAIL` as a diagnostic value fails P0 no matter how healthy it is.

Rejected:

- **drop `FAIL` outright** -- loses detection of every undeclared failure line;
- **scope the scan to post-prompt lines** -- worst of both, because wedges
  almost always happen *before* the prompt.

Chosen: `FAIL` stays parsed from `check-boot-smoke.sh` (still one source of
truth) but is split out as a *severity token*, and S10 becomes a **value cell**
with an enumerated value set:

| value | meaning | verdict |
|---|---|---|
| `PASS` | reply-failure tolerance holds | healthy |
| `FAIL` | the tracked registry regression | fails, classified `KNOWN-RED` **only if** its `diag probe=1 ... post=1` companion is on the wire |
| `SKIP` | the probe did not run | fails (not healthy, not silent) |
| absent | the line is gone | fails as a missing marker |
| any other | not a legal value | fails as malformed |

A line carrying `FAIL` that is **not** owned by a declared value cell remains a
hard failure, reported as `FAIL (undeclared severity line)`. That is what keeps
`[D3] FAIL reason=vfs-read-range` refused: it is Lane 2's, it is not declared
here, and it must not be absorbed by this gate.

Verified on the real capture (`20261204-102935`, 147 846 bytes):

```
  [KNOWN-RED] P6 declared diagnostics        0/1  S10-REG-REPLY-FAILURE-TOLERANCE: FAIL (value=FAIL at line 2175)
  [FAIL] P0 forbidden-line scan              0/1  forbidden 'FAIL (undeclared severity line)'
                                                  ([D3] FAIL reason=vfs-read-range, line 2329)
```

### D2 -- the optional assistant's absence is tolerated; its denial is not

`manifest/userland.toml` declares `optional = "yes"` for `assistant`, and the
canonical run does not stage it. A loader line reporting that member's denial
therefore cannot be unconditionally forbidden -- that is the same contradiction
as D1 in a different costume.

Decision:

| profile | a denial naming an optional member | a denial naming anything else |
|---|---|---|
| canonical (no `-WithAssistant`) | **tolerated**, recorded in the sidecar | hard failure |
| `-WithAssistant` | **hard failure** (the member was requested) | hard failure |

Scoping is by *subject*, not just by profile, so a genuine `spawn denied` for a
required service stays a wedge on every profile. The optional set is read from
the manifest (`Get-OptionalMemberNames`), not hard-coded, so adding an optional
member does not silently widen the tolerance.

**Evidence limit, stated plainly:** on this tree the line
`memory grant provisioning failed; spawn denied` does **not** appear in any of
the six prompt-reaching captures (`grep -c` = 0 in all six), so D2's tolerated
branch is exercised only by fixtures here. Lane 6/8 see it on the integration
tip; if the real line does not name the member, the gate will report it as a
hard failure rather than silently tolerating it -- fail loud, then refine.

### D3 -- SEC-02 is now a gate, not a classification

`-RequireSec02Signature` is **ON by default** for the canonical profile, now
that Lane 8's classifying boot exists. Two legs are required, both taken from
the observed wire:

```
[CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000
[SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem retype over a
    declared device window refused
[init] ✓ declared-device retype refused without ownership
```

- **armed** -- a line carrying the token and `armed`;
- **refusal** -- a `[SYSCALL] SYS_RETYPE` carrying the token, immediately
  preceding a check-mark verdict line.

The previous detector required the verdict line to contain `declared-window`;
the wire says `declared-device`. It would have missed the real signature --
which is why the detector is now written against the observed lines and the
fixtures carry them verbatim.

Opt out with `-SkipSec02Signature` (CLI) or `-RequireSec02Signature $false`
(programmatic). `[bool]` parameters cannot be set through `powershell -File`
(`:$false` arrives as a string and fails binding), which is why the CLI form is
a switch.

### Class table (what a run reports)

| class | source | exit |
|---|---|---|
| `P1 boot` / `P2 services` / `P3 prompt` / `P4 command` | ordered chain | 0 / 2 |
| `P6 declared diagnostics` | value cells (S10) | 2 when not healthy |
| `P5 SEC-02 signature` | refused retype over a declared window | 2 when required and absent |
| `P0 forbidden-line scan` | wedge tokens + undeclared severity lines | 2 |
| `KNOWN-RED` | tracked defect, classified, still failing | 2 |
| `TRANSPORT-*` / `SILENT-UNCLASSIFIED` | transport, not the tree | 3 |
| `GUEST-SILENT` / `QEMU-EARLY-EXIT` | the boot itself | 2 |

## Silence: telling a dead guest from a dead transport

A run that produces no serial output used to be indistinguishable from a broken
transport, and worse, it produced **no artifact at all** -- so a 25-minute hang
left nothing to diagnose. Three changes close that.

### Artifact first

`serial.log` is created and flushed to disk **before QEMU is started**, not
after the socket connects. A run that delivers nothing now leaves:

| file | why |
|---|---|
| `serial.log` | exists from t0; 0 bytes is itself the evidence |
| `qemu.stderr.log` | QEMU's own stderr, drained asynchronously |
| `qemu.stdout.log` | same, for stdout |
| `boot-gate.cmd.txt` | `verdict_class=`, `serial_bytes=`, `stop_reason=`, `transport_selfcheck=` |

QEMU's stdout and stderr are drained by `ReadToEndAsync` from the first instant.
They used to be redirected to pipes with **no reader**: once the ~4 KiB pipe
buffer filled, QEMU blocked inside `write()`, the process stayed alive, the
locks stayed held, and the gate sat until `-TimeoutSec` looking exactly like a
silent guest. That was a gate defect, not a guest fault.

### Bounded silence, classified

`-SilenceTimeoutSec` (default **120 s**) bounds "connected but not one byte
ever arrived". On expiry the gate stops, kills QEMU, and runs the OVMF-only
transport self-check (`ci-boot-transport-probe.ps1 -NoLock`, so it cannot
deadlock against the lock the gate already holds) to decide which side is dead:

| class | meaning | exit |
|---|---|---|
| `GUEST-SILENT` | transport delivered bytes in the self-check, so the silence is the guest's | **2** BOOT-FAIL |
| `QEMU-EARLY-EXIT` | QEMU exited before one serial byte; stderr excerpt recorded | **2** BOOT-FAIL |
| `TRANSPORT-SILENT` | silence **and** the transport self-check also delivered nothing | **3** HARNESS-FAIL |
| `TRANSPORT-FAIL` | the chardev socket never accepted a connection | **3** HARNESS-FAIL |
| `SILENT-UNCLASSIFIED` | silence and the self-check could not run | **3** HARNESS-FAIL |
| `OK` | bytes arrived; the normal marker chain decides | 0 / 2 |

The split matters: a dead transport says nothing about the tree, so it must not
be reported as a boot failure. A silent guest or an early QEMU exit **is** the
boot evidence a regression bisect needs.

Observed, with the window forced to 1 s to prove the path is bounded:

```
[ci-boot-smoke] QEMU stop reason: silent (0 bytes)
[ci-boot-smoke] no serial bytes in 1s with QEMU alive -- distinguishing a silent guest from a broken transport
[ci-boot-smoke] verdict class: GUEST-SILENT
exit 2                          # 21 s total, not -TimeoutSec
```

with `serial.log` (0 bytes), `qemu.stderr.log` (199 bytes: QEMU's own
`info: QEMU waiting for connection on: disconnected:tcp:127.0.0.1:...`),
`qemu.stdout.log`, and:

```
serial_file=created(0 bytes)
stop_reason=silent
serial_bytes=0
silence_window_s=1
transport_selfcheck=True
verdict_class=GUEST-SILENT
```

## SEC-02 signature check (on by default)

Lane 8 booted the integration tip and produced the classified wire this check
describes, so it is no longer provisional and it is no longer opt-in:

```
  1399 [CAP] SEC-02: declared reserved page 0x9f000 is not eligible -- re-anchoring the carve to the eligible page
  1400 [CAP] refusal-gate F-L7-SEC02-1 armed window=0x800000 len=0x8000
  1401 [CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000
  2173 [SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem retype over a declared device window refused
  2174 [init] ✓ declared-device retype refused without ownership
```

P5 asserts **two** things about that shape, and order counts as much as
presence:

1. some line carries `refusal-gate F-L7-SEC02-1` **and** the token `armed`
   (the refusal gate was armed at all), and
2. a `[SYSCALL] SYS_RETYPE` line carrying the token appears **immediately
   before** a check-mark verdict line — i.e. the refusal is what the ✓ is
   reporting, not an unrelated retype that happened nearby.

Turned off with `-SkipSec02Signature`, or programmatically with
`-RequireSec02Signature $false`. The switch exists because `powershell -File`
cannot bind `:$false` to a `[bool]` parameter, which is how every lane invokes
the gate.

Its **state is always reported**, so an artifact can never imply the signature
was checked when it was not:

```
  [OK  ] P5 SEC-02 signature            1/1  line 2173 -> line 2174
  [FAIL] P5 SEC-02 signature            0/1  <- nearest preceding SYS_RETYPE (line 2172) lacks 'refusal-gate F-L7-SEC02-1'
  [SKIP] P5 SEC-02 signature            not asserted (-SkipSec02Signature); observed on this wire: present (armed line 1400, refusal line 2173)
```

The detector was written against Lane 8's **reported** lines, not against a
local boot of this tree: this branch predates the change, so a real capture here
reports `absent` and P5 fails. That is the honest reading — the gate is
asserting a signature this tree does not emit. Fixtures
(`tools/testdata/ci-boot-smoke/`) carry the verbatim lines so the detector is
exercised offline.

The log is decoded Latin-1, so a UTF-8 `✓` arrives as three characters
(`E2 9C 93`); both spellings are accepted rather than assuming which one Lane 8
writes.

## Image reproducibility

`-Mode Image` prints a sha256 per artifact plus a combined inventory hash;
`-Mode Reproducibility` assembles twice from the same inputs and compares.

**Deterministic by construction**

- `initramfs.tar` is written with `--format=ustar --mtime=@0 --owner=0 --group=0
  --numeric-owner --sort=name`, so member order, timestamps and ownership do not
  inherit the build clock or the filesystem. This is a real change from
  `check-boot-smoke.sh`, which tars with current mtimes. If the host `tar`
  rejects those flags the gate falls back to plain ustar and records
  `initramfs_tar=plain-ustar` in the sidecar rather than failing the boot.
- The OVMF vars fd is a fresh copy of the read-only template every run.
- `kernel.bin` is `objcopy -O binary` of a fixed ELF.

**Known non-determinism sources — stated, not hidden**

1. `d1.img` comes from `tools/build_d1_disk.py`. Its hash is **reported**, not
   asserted. If that writer stamps real timestamps or free space, the disk and
   therefore the combined hash differ run to run.
2. Cargo release builds are not bit-reproducible across differing absolute
   source paths (not across repeat builds of the same tree): rustc embeds paths
   and debug metadata. Same tree, same toolchain, same hash is the realistic
   expectation; a different checkout path is not guaranteed to match.
3. QEMU's `fat:rw:` ESP is a **synthesised** FAT view over a directory, so there
   is no ESP image to hash — the gate hashes the ESP *inputs* instead.

So the honest claim the gate can make is: *"identical inputs → identical image
hash, and where it is not, the gate says which artifact moved."* It prints the
diff (`repro_diff=<artifact> : <a> != <b>`) instead of a bare pass/fail.

**Measured here.** `-Mode Reproducibility -SkipBuild` assembled the image twice
and both assemblies produced
`08feded1dcbed714292c69b491f060905af398f59977c66b11f188e7647605b1` -- and the
same hash as the earlier separate build in run `180906`, so the property holds
across separate gate invocations, not just within one. That is expected for
`-SkipBuild` (identical inputs). It does **not** establish that two independent
clean release builds from scratch agree; `d1.img` in particular is only
reported, never asserted.

### BOOTX64.EFI: what those 14 bytes are, and the fix (2026-12-04)

Two builds of `veridian-bootloader.efi` from unchanged sources differ in **14
bytes in 3 runs**, out of 48,128 -- same size, sections byte-identical. Decoded:

| offset | where | n | what it is |
|---|---|---|---|
| `0x080..0x082` | headers | 3 | PE `TimeDateStamp` |
| `0x3f8..0x3fa` | `.rdata+0x21f8` | 3 | the same stamp, inside the debug-directory entry |
| `0x414..0x41b` | `.rdata+0x2214` | 8 | first half of the RSDS GUID (`RSDS` + `LLD PDB.` follow) |

So it is **not path embedding** (13 `C:\Users\...\.cargo\registry\...` dependency
paths are embedded, and identical in both builds -- no build-root path appears in
either file), **not the PE checksum** (`CheckSum` is 0 in both), **not section
padding**. One root cause: rust-lld's COFF driver stamps the link time and derives
the RSDS GUID from a hash that includes it.

Causality, measured with forced relinks (a plain `cargo clean -p
veridian-bootloader` followed by a build finished in 0.36 s with no recompile, so
each build touches the crate source and the log is asserted to contain
`Compiling veridian-bootloader`):

```
no flag : link 20:32:05Z -> bede3bc6...   link 20:32:12Z -> 2cb060e8...   DIFFER
/Brepro : link 20:32:05Z -> b8d1f599...   link 20:32:12Z -> b8d1f599...   IDENTICAL
```

`/Brepro` replaces the stamp with lld's sentinel `0x32c1007f` (1996-12-25, the
"reproducible" placeholder) and makes the GUID content-derived. It is declared in
`.cargo/config.toml` under `[target.x86_64-unknown-uefi]` -- in a **file**, not on
a command line, because MSYS rewrites `/Brepro` into `C:/Program Files/Git/Brepro`
even with `MSYS2_ARG_CONV_EXCL='*'` exported; the first two attempts of this
experiment measured that instead of the flag. The gate reads the same config, so
`-Mode Image`/`Boot`/`Reproducibility` inherit the flag without any code path of
its own.

**Boot-verified.** The `/Brepro` bootloader was booted, not just built: run
`ci-boot-20261205-111009`, commit `5b1643db7`, image
`ad6b00d89b18bc8f…`, `freshness=FRESH`, `-Mode Boot -SkipBuild`:

```
  [OK  ] P1 boot                        3/3
  [OK  ] P2 service domains alive       3/3
  [OK  ] P3 shell prompt                2/2
  [OK  ] P4 one command executed        13/13
  [KNOWN-RED] P6 declared diagnostics   0/1  <- S10-REG-REPLY-FAILURE-TOLERANCE: FAIL (line 2313)
  [FAIL] P0 forbidden-line scan         0/1  <- [D3] FAIL reason=vfs-read-range (line 2465)
  [FAIL] P5 SEC-02 signature            0/1  <- absent on this branch
```

The PE loads, the kernel boots, both service domains come up, the shell reaches
its prompt and all four injected probes and 13 command legs report, so the fix
changes the debug metadata and nothing that runs. The verdict is still
`BOOT-FAIL` (exit 2) for the two tracked defects and the missing SEC-02
signature -- none of which this change touches.

**What remains unclaimed.** That two links in two *different* build roots agree:
they do not, and the residual is the path-tracking value above. That is a link-time
path remap's job, and it is not done.

### Which artifact moves: revised after two cold builds (2026-12-04)

The first version of this section compared a **worktree** artifact with a
**snapshot** artifact and concluded that `bye` and `BOOTX64.EFI` were the two
non-deterministic members. Cold builds of one commit say something different,
and the earlier reading was wrong in one of its two halves. Measurements, all on
commit `d44f47f1eca5`, `-Mode Image`, 24 members:

| check | result |
|---|---|
| two cold builds, one wiped target path | **24/24 identical**, combined `dd29dd98d0f3df96…`, `REPRODUCED`, exit 0 |
| two cold builds, one target dir per run (`-PathVariance`) | `EFI/BOOT/BOOTX64.EFI` differs, other 23 identical, `ARTIFACTS-DIFFER`, exit 4 |
| `user-bye.elf` | identical across cold builds (`a4bde34438b8…`) |

So the earlier `bye` difference (`6514ffe8e69d` in the worktree) was a **stale
artifact**, not non-determinism: the worktree's `target/` predated a source
state, and comparing it with a fresh build measured staleness. That correction is
recorded here rather than removed, because the same mistake is easy to make
again.

The honest statement now is:

- **Staging and compilation are reproducible on this host.** A cold rebuild of
  the same commit at the same path reproduces all 24 artifacts, twice, from an
  empty `CARGO_TARGET_DIR`.
- **The bootloader PE is path-dependent**, and now for a named reason: `/Brepro`
  replaces the link-time clock with a value lld computes, and that value changes
  when the build path changes -- it is the only variable between those two runs,
  and every section byte is identical. Measured stamps: same path twice ->
  identical; `target-1` -> `0x20b061d5`, `target-2` -> `0x228fbe33`. It lands in
  three places (PE header, debug-directory entry, RSDS GUID), 20 bytes in 4 runs.
  Removing it needs a path remap at link time, which the gate does not have;
  until then the claim is "reproducible at a fixed path", and `-PathVariance` is
  the flag that measures the gap instead of hiding it.

Other non-determinism sources, unchanged and still unclaimed: `d1.img` is
reported, never asserted (its writer may stamp free space); QEMU's `fat:rw:` ESP
is synthesised, so the gate hashes ESP inputs; a different host, toolchain or
checkout path is not covered by anything above.

## Clean-room reproducibility job (criterion 9)

`tools/ci-cleanroom-repro.ps1` is Lane 5's clean-room experiment
(`kernel/logs/l5-cleanroom.sh`, commit `57cd1b586`) made runnable on this host.
Same assertion, same two runs; the harness is the gate rather than a second
implementation.

It cannot be their script verbatim: that one hard-codes `/mnt/c/...` paths, needs
`mkfifo` (its own `GAP FOUND` note records that drvfs cannot create FIFOs), and
drives `tools/run-userland-tcg.sh`, which wants a Linux filesystem. Here the
equivalent is one empty `CARGO_TARGET_DIR` per run.

```powershell
# two cold builds, no boot (~2 min/run on this host)
powershell -ExecutionPolicy Bypass -File tools/ci-cleanroom-repro.ps1

# the full Lane 5 shape: cold build AND the documented boot chain, twice
powershell -ExecutionPolicy Bypass -File tools/ci-cleanroom-repro.ps1 -Boot

# a specific tree / commit, longer builds
powershell -ExecutionPolicy Bypass -File tools/ci-cleanroom-repro.ps1 -RepoRoot <worktree> -TimeoutSec 2400
```

Mechanics, so the verdict can be audited rather than trusted:

1. `git archive HEAD | tar -x` into `target/cleanroom/<sha12>/tree` — a tree with
   no `.git` and no working-tree edits, so nothing can move during the build.
   **A dirty worktree is refused** (`HARNESS-FAIL` 3) unless `-AllowDirty`: the
   snapshot is HEAD, so uncommitted edits would be silently absent from the
   claim. That is Lane 8's class of harness defect and it is not repeated here.
2. Run *i* gets `target/cleanroom/<sha12>/target-<i>`, emptied first, exported as
   `CARGO_TARGET_DIR`, and `-Mode Image` (or `-Mode Boot`) is invoked with its own
   `-RunRoot`. Every crate is recompiled from source; the registry cache and the
   toolchain are shared because they are inputs, not outputs.
3. The two inventories are compared artifact by artifact, not just by combined
   hash, and the members that moved are listed.

| exit | verdict | meaning |
|---|---|---|
| 0 | `REPRODUCED` | every artifact identical across cold runs |
| 4 | `ARTIFACTS-DIFFER` | the list of moved members is the finding |
| 3 | `HARNESS-FAIL` | a run did not complete; nothing is claimed |

Published to `target/ci-artifacts/cleanroom-<stamp>/`: `cleanroom-summary.txt`
plus one `run-<i>.log` per run. The summary records the commit, the tree state,
the snapshot path, each run's rc and hashes, and the claim itself, in the form
"two cold builds on THIS host, same commit, same toolchain; no claim about other
hosts, toolchains or checkout paths".

**Observed, commit `d44f47f1eca5`, 2 runs each:**

```
# default: one target path, wiped between runs
run 1  rc=0  combined=dd29dd98d0f3df961778dec1a3d805475926dac2cd6530bd96c987c672e7d641
run 2  rc=0  combined=dd29dd98d0f3df961778dec1a3d805475926dac2cd6530bd96c987c672e7d641
verdict REPRODUCED                                   exit 0

# -PathVariance: one target dir per run
run 1  rc=0  combined=8405c5c7d4def2ad23bc768cf363cc7c7fc65c9c78426e0c051e561701ffa6d2
run 2  rc=0  combined=c6e62fe2ade281fc4bcd187cf5df80ba2544864c0b19ac219015ba4128147abc
verdict ARTIFACTS-DIFFER  detail 1 of 24 artifacts moved
moved  EFI/BOOT/BOOTX64.EFI : b8196b8335a4 != 6a883125c92c   exit 4
```

`-PathVariance` is therefore not a failure of the job: it is the measurement that
localises the remaining dependency to the linker's input-path hash, and it keeps
naming it until a remap exists.


## Honest boundaries

- **TCG only** — `-accel tcg -cpu max -smp 1`. No KVM, no hardware claims.
- **The guest never halts** — `quit` parks the console epoch, it does not power
  off. `-TimeoutSec` is the designed outer bound.
- **Scripted, not typed** — commands are injected bytes. What is proven is that
  the declared userland answers real wire traffic end-to-end.
- **Claimed vs unclaimed** — once the console domain holds the COM1 ioport
  range, later `SYS_PRINT` markers are held in the kernel's 8192-byte ring and
  never reach the wire. The gate auto-detects this on `[uart] claimed by` and
  switches to the console's own UART evidence, exactly like the bash gate. A
  marker that is genuinely held in the ring cannot be asserted from the log;
  that limitation is inherited, not introduced here.
