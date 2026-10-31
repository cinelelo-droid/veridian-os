# L17 — merged-gate verification on integration tip 6a7d42c

Scope: validate the MERGED pre-merge surface end-to-end in this worktree —
ci-boot-smoke.ps1 (profile matrix + advisory rows + FATAL reject marker),
ci-profile-gate.ps1 (`-Profile all` wrapper), ci-merge-gate.ps1 (lane18
repro+boot+check legs). Tip under test: `6a7d42c` ("diag: print stale-field
reason on first SYS_CALL receiver pop per call"), which contains the lane17
advisory-row/preset merge (a2d9f0f) and lane18's multi-leg gate.

## Merge

`lane/17-ci-e2e` fast-forwarded `ffdbd12 -> 6a7d42c` (37 commits, zero
conflicts — my HEAD was already the merge base). Integration versions kept
for all three gate scripts. Scratch sibling `veridian-wt/l17x-verify` created
at the same SHA for the cross-path repro leg.

## Parse check (all 21 tools/*.ps1)

Engine-level `Parser.ParseFile` on every script: **0 parse errors** after
one fix. Found and fixed a pre-existing latent parse bug (NOT a merge
artifact — blame e34950b, 2026-09-05):

- `tools/validate_phase6.ps1:111` — a UTF-8 em-dash inside a double-quoted
  string. The file has no BOM, so PS 5.1 `-File` decodes it as ANSI:
  `—` -> `â€` + U+201D, and PowerShell treats U+201D as a string
  terminator -> string ends early -> 4 parse errors, script unrunnable.
  Replaced with ASCII `-`. Verified 0 errors after.

Second fix (small hardening, my own file): the `-TargetRoot` gate-script
probe used `PSParser::Tokenize(ReadAllText(...))` — ReadAllText decodes
strict UTF-8, so the probe could NOT catch the no-BOM ANSI-decode hazard
class above in a target tree's copy. Swapped to
`[System.Management.Automation.Language.Parser]::ParseFile` (decodes
exactly like `powershell -File`: BOM-aware, ANSI otherwise). Comment notes
the hazard class. Probe semantics unchanged otherwise.

## Profile-matrix runs (ci-profile-gate / ci-boot-smoke -Profile)

Run A — `-Profile all` (canonical preset; BuildTimeout 600, QemuTimeout 100):

| row             | advisory | verdict | exit | markers | detail |
|-----------------|----------|---------|------|---------|--------|
| default         | no       | PASS    | 0    | 11/11   | all markers |
| default-shell   | no       | FAIL    | 3    | 11/11   | reject marker `[FATAL] unhandled page fault` |
| storage         | yes      | PASS    | 0    | 16/16   | all markers (D1 chain incl. broker grant) |
| storage-d2      | yes      | FAIL    | 3    | 17/26   | same FATAL #PF |
| linux-guest-96m | yes      | FAIL    | 1    | 5/15    | BOOT_TIMEOUT — `-cpu max`+TCG reaches `[HYP] selected backend=SVM` then `payload missing` (honest fail-closed) |
| r01b            | yes      | FAIL    | 1    | 10/12   | BOOT_TIMEOUT — `[R01B3] echo CSpace setup failed` (fixture collision variant) |

`worst row exit: 3` / `worst row exit incl. advisory: 3` / process exit **3**
— the blocking `default-shell` FATAL correctly gates.

Kernel findings from serials (not gate bugs — lane13/lane02 domain):
- `default-shell` run A: `[#PF DEBUG] addr=0x0 RIP=0x0 CS=0x8 err=0x10`
  right after the 11 markers (llm_agent spawned + heap init printed; fault
  during vision_agent bring-up, before `Interactive shell is live`).
- `storage-d2` run A AND run B: same signature `addr=0x0 RIP=0x0 err=0x10`,
  both times immediately after `'vision_agent.elf'` spawn — i.e. at the
  virtio_blk_driver spawn boundary. Matches L13's ~36% null-RIP `ret`/`iretq`
  race family (L13-final-report.md): still live on tip.
- `default-shell` retry (separate run): NO #PF — instead a ~50K-line storm
  of `[SYSCALL] SYS_CALL: stale receiver slot 6 was a live wait — link
  restored (pop #N)` (the new tip's own diag prints). Shell reached
  `Interactive shell is live` (line 33891) under the flood, then the storm
  resumed (`stale-pop retry bound exceeded`, `[L02-DIAG] recv-stale idx=6
  REASON=frame-decode rax=0 st=BlockedOnReceive`); `veridian> ` never
  printed -> `BOOT_TIMEOUT: shell step 0/15` in 100s. So default-shell on
  tip has TWO racy failure modes: fatal #PF (exit 3) and stale-pop storm
  starvation (exit 1). `default`, `storage`, `storage-d2` serials contain
  zero stale-pop lines — the storm is itself racy.
- Positive note: agents spawn cleanly on this tip — no lane06-agentskip
  regression (`[INIT] agent registry/llm_agent/vision_agent spawned`).
  `vfs_server skipped: absent from initramfs` appears only in the
  non-StorageD1 shell row, as designed.

## Advisory isolation / exit-code semantics (the contract test)

Four runs bracket the matrix:

| run | rows | blocking worst | advisory worst | `worst row exit` | `incl. advisory` | proc exit |
|-----|------|----------------|----------------|------------------|------------------|-----------|
| A   | all 6      | 3 (default-shell FATAL) | 3 (d2 FATAL) | 3 | 3 | **3** |
| B   | default,storage-d2 | 2 (LOCK_TIMEOUT, foreign .lck-qemu) | 3 (d2 FATAL) | **2** | 3 | **2** |
| C   | default,linux-guest-96m | 2 (LOCK_TIMEOUT) | 1 | **2** | 2 | **2** |
| D   | linux-guest-96m only | — (none) | 1 | **0** | 1 | **0** |

Run B is the key datapoint: advisory exit **3** > blocking exit **2**, yet
`worst row exit` printed 2 — advisory is provably excluded from the merge-bar
rollup. Run D proves a red advisory row alone cannot fail the gate (exit 0).
`PROFILE <name> <verdict> markers=n/m advisory=<0|1>` prints on every row;
both rollup lines print unconditionally; `profile-matrix.result.json` is
written per run with per-row advisory flags (archived).

## Merge-gate end-to-end (tools/ci-merge-gate.ps1)

`ci-merge-gate.ps1 -CrossPathRoot <wt>\l17x-verify -CargoCheck`:

```
MERGE-GATE-ROW leg=repro row=build-crosspath verdict=pass exit=0
    detail="status=REPRODUCIBLE artifacts=18 diffs=0 missing=0 fail_on_diff=1"
MERGE-GATE-ROW leg=boot  row=default          verdict=pass exit=0
MERGE-GATE-ROW leg=boot  row=storage          verdict=pass exit=0
MERGE-GATE-ROW leg=check row=default          verdict=pass exit=0
MERGE-GATE-ROW leg=check row=storage-d1       verdict=pass exit=0
MERGE-GATE PASS repro=REPRODUCIBLE boot=pass check=pass repro_mode=crosspath
```

Process exit **0**. Repro leg = true cross-path: run1 built lane17 (118s,
18 artifacts), run2 built l17x-verify (105s, same HEAD 6a7d42c), canonical
`-RemapPathPrefix veridian` — **0 diffs** across bootloader/kernel/init/
agents/initramfs/esp/disk.img.

## Environment/contention notes

- QEMU = `C:\Program Files\qemu\qemu-system-x86_64.exe` (PATH fallback).
- `.lck-qemu` contention is real on this host: foreign holders included a
  bare-pid orphan (`5934`, dead; reclaimed correctly once >600s stale by a
  later waiter) and a live `lane04-run-work-wsl2` lock. Two of my blocking
  `default` rows honestly LOCK_TIMEOUT'd (exit 2, markers=0/11) — the gate
  classifies contention correctly and reports `lock waits:` separately.
  Note: non-scripted rows reclaim stale locks >LockStaleSec with no live
  qemu; ScriptedShell rows never reclaim (deliberate).
- repro-check's `Invoke-Clean` wipes `target/*` except repro+ovmf — it
  deletes `target/ci` mid-run, so ALWAYS aim merge-gate console output and
  `-LogDir` evidence outside `target/` if you need it to survive (this run's
  console transcript was lost to the clean; per-leg transcripts + summary
  survived and are archived).

## Known cosmetic/semantic notes (not fixed; documented)

- `default-shell` row forwards literal `-Markers` to the child, which
  replaces `$OrderedMarkers` AFTER the ScriptedShell bonus markers are
  appended — so the two agent-banner bonus markers (`[llm_agent] Heap
  initialized`, `[vision_agent] Booting`) are not in the child's chain.
  Row contract still holds (11 boot markers + 16-step shell probe = the
  real liveness gate); PROFILE line honestly reports 11/11.
- merge-gate recomputes boot-row verdicts from `ROW ... verdict:` lines and
  ignores boot-smoke's `advisory=` flag by design — canonical
  `-BootProfile default,storage` both passed here, so no conflict; a future
  advisory-row regression inside the boot profile would correctly fail the
  merge bar unless listed in `-ExpectedFailRows`.

## Verdict

Gate machinery: **honest and correct** — merge cleanly landed, zero parse
errors, advisory/blocking exit split verified on both sides, merge-gate PASS
with all three legs (cross-path repro, boot, cargo check). Kernel side: the
null-RIP #PF race and the SYS_CALL stale-pop storm are still live on
6a7d42c and are what turn the otherwise-GREEN `default-shell` blocking row
red — evidence above for lane13/lane02.

## Evidence index (kernel/logs/milestone/)

- `l17-gate-verify-profile-all-6a7d42c.console.txt` — full 6-row transcript
- `l17-gate-verify-advisory-{isolation,exit0,only}-6a7d42c.console.txt`
- `l17-gate-verify-profile-matrix-6a7d42c.result.json` (+ advisory-only json)
- `l17-verify-profile-{default,default-shell,storage,storage-d2}-6a7d42c.serial.log`
- `l17-verify-storage-d2-run2-6a7d42c.serial.log` (second FATAL capture)
- `l17-verify-profile-{r01b,linux-guest-96m}-6a7d42c.serial-excerpt.txt`
  (full 19MB/14MB serials remain under `target/ci/l17-gate-verify/` locally)
- `l17-verify-default-shell-6a7d42c.commands.txt`,
  `l17-verify-shell-retry-6a7d42c.{serial-excerpt.txt,commands.txt}`
- `l17-merge-gate-summary-6a7d42c.txt`
- Full leg transcripts (uncommitted, regenerated): `target/ci/l17-merge-gate/`
