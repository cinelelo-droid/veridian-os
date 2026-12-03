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

**Level 2 -- `-Mode Boot`, live.** Three real QEMU TCG boots of the image
built from `alpha/l9-ci` @ `284a637ee` (image hash
`08feded1dcbed714292c69b491f060905af398f59977c66b11f188e7647605b1`, 149 902
bytes of serial). All three exited `2` (BOOT-FAIL). What they established:

| phase | run `180906` | run `182808` | run `183743` |
|---|---|---|---|
| P1 boot | OK 3/3 | OK 3/3 | OK 3/3 |
| P2 service domains alive | OK 3/3 | OK 3/3 | OK 3/3 |
| P3 shell prompt | **FAIL** (`veridian> ` absent) | OK 2/2 | OK 2/2 |
| P4 one command executed | FAIL 0/13 | FAIL 0/13 | **OK 13/13** |
| P0 forbidden line | FAIL | FAIL | FAIL |

The gate drove the shell end-to-end in `183743`: `ls` namespace headers on
their own lines (`vfs:` `tmpfs:`), the pm-door `ps` header plus all seven live
seed rows, `spawned bye pid=… state=live` with its pid-bound
`wait pid=… exited code=7`, and the typed `run nosuchprobe: no-such-program`
refusal. Before this gate existed, none of that was checkable on this host.

One real regression is the single reason every run fails:

```
line 2226: [REG] reply-failure tolerated: FAIL
line 2224: [REG] diag probe=1 start=0 timed_out=0 spins=2000001 post=1
```

`SMOKE_PRESENCE` expects `[REG] reply-failure tolerated: PASS`, and `FAIL` is a
forbidden token in both gates -- so this is a genuine registry defect on the
tree, not a harness artefact. It is also why `[registry] Returning error
status! Words: UNKNOWN` recurs. That is a finding for the registry lane; this
lane's gate is the thing that surfaced it.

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
