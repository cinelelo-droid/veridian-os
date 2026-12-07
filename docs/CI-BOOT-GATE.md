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


Lane 9 remeasure (2026-12-05): in this worktree only, same `target/` directory — `cargo clean -p bye` then `cargo build --release -p bye --target x86_64-unknown-none` (gate `AgentRustFlags`, nightly-2026-09-02) forced twice; both `bye` binaries matched sha256 `bcbc698a6b0eb6b13b0b8bda4607a52cbc08724508237502e93cfdda89f017af`. That repeatability does not close the worktree-vs-snapshot `bye` / `BOOTX64.EFI` split recorded in the table above, and the image remains non-reproducible across build roots.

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
