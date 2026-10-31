# Milestone regression cadence — 2026-10-15 (lane06)

**Integration tip tested:** `9b845b8` (`_integration` worktree, clean)
— apex wave-2 merged + StorageD1 wiring (`ff5dfe7`) + `storage-d2` profile row
(`9b845b8` itself).
**Runner:** Windows QEMU 10.2 TCG, `tools/ci-boot-smoke.ps1` in
`_integration`; own PIDs only, `.lck-{build,qemu}` mutexes honored.
Two foreign `qemu-system-x86_64` PIDs (37564, 35632) + `.lck-qemu-manual`
(holder `bisect-clean`) were live throughout — untouched; no contention hit.

## Per-profile verdicts

| Run | Command | Verdict | Detail |
|-----|---------|---------|--------|
| 1 | `-Profile default -ScriptedShell` | **PASS** exit 0 | 13/13 markers (last @21.0s) + 12/12 shell steps (11 responses); boot 32.0s, gate 37.3s |
| 2 | `-Profile storage` (no shell) | **PASS** exit 0 | 16/16 markers @3.6s; gate exits before vfs spawn, as designed |
| 3 | `-Profile storage -ScriptedShell` (run A) | **FAIL** exit 3 | 16/16 markers @4.5s, then `[FATAL]` reject — kernel #PF RIP=0 at vision_agent spawn |
| 4 | `-Profile storage -ScriptedShell` (run B) | **PASS** exit 0 | 16/16 + 11/11 shell; no crash — run A's FATAL is a **race** |
| 5 | `-Profile storage-d2 -ScriptedShell` (run A) | **FAIL** exit 3 | 17/26; marker 17 (`vision_agent.elf` spawn line) @10.8s, then #PF RIP=0 before marker 18 |
| 6 | `-Profile storage-d2 -ScriptedShell` (run B) | **FAIL** exit 1 | 19/26 BOOT_TIMEOUT at `[VFS] alive` — see second failure mode below |
| 7 | `-Markers lane06-agentskip -ScriptedShell` | **FAIL** exit 1 (honest) | 10/15 then timeout on `'[INIT] agent registry skipped: failed to inject scratch frame'` — absent because registry spawns on this tip |

## Crash signature (runs 3, 5 — identical)

```
[SCHED] Created managed user thread "tcb-child" idx=8, stack_top=0xffffffff809d5000
[#PF DEBUG] addr=0x0 RIP=0x0 CS=0x8 err=0x10 RSP=0xffffffff80994cd0
PAGE FAULT  Address: 0x0  RIP: 0x0  CR3: 0xa07e000
Error: not-present read supervisor [I-FETCH]
[FATAL] unhandled page fault origin=kernel — halting CPU
```

Fires immediately after `[init] Found and spawning 'vision_agent.elf'...`
while init creates managed thread idx=8 (vision_agent's TCB). Same RSP
(`0xffffffff80994cd0`) across runs.

## Findings

1. **Default milestone gate is GREEN on `9b845b8`** — no agent skips, no
   receiver-slot spam, no FATAL on the default profile. Merge-blocking
   signals: none on default.

2. **The rip=0 bug is a race, not deterministic** — and **not vfs/d2
   specific**. It hits the plain `storage` row (run 3) after all 16 gated
   markers, at vision_agent spawn, under the `storage-d1` feature build.
   lane13's blocker therefore reproduces outside storage-d2 entirely; the
   crash precedes any vfs_server activity. On run 4 the same row passed
   the full scripted shell.

3. **storage-d2 has a second, distinct failure mode** (run 6): with no
   crash, `virtio_blk_driver` and `vfs_server` both report
   `skipped: registry lookup timed out` (serial lines 283, 288) → chain
   stalls at 19/26 on `[VFS] alive`. The same registry-timeout skips
   appear in the PASSING storage-scripted run (harmless there — gated
   markers stop at the llm_agent spawn line). d2 therefore needs both the
   spawn race and the registry-lookup timeout resolved to reach the
   VFS/D3 markers.

4. **`lane06-agentskip` marker group verified honest** — expands to 15
   markers, matches 10 (through `registry.elf` spawn line), then fails
   closed at 120s on the first verbatim skip marker. On this healed tip
   agents spawn (`[INIT] agent registry/llm_agent/vision_agent spawned`
   all present), so the group correctly does NOT pass.

## Evidence

| File | Content |
|------|---------|
| `kernel/logs/milestone/native-alpha-13of13-9b845b8.serial.log` (+ `.commands.txt`) | run 1, default PASS |
| `kernel/logs/milestone/storage-16of16-9b845b8.serial.log` | run 2, storage PASS |
| `kernel/logs/milestone/storage-scripted-pass-9b845b8.serial.log` | run 4, scripted storage PASS (driver/vfs skips visible) |
| `kernel/logs/milestone/storage-d2-17of26-fatal-9b845b8.serial.log` (+ `.commands.txt`) | run 5, d2 crash at vision spawn |
| `kernel/logs/milestone/storage-d2-19of26-timeout-9b845b8.serial.log` (+ `.commands.txt`) | run 6, d2 registry-timeout skips |
| `kernel/logs/milestone/agentskip-10of15-9b845b8.serial.log` (+ `.commands.txt`) | run 7, agentskip honest fail |

Copies also left uncommitted in `_integration/kernel/logs/milestone/`
(serial logs are gitignored there; `.commands.txt` added as log files per
lane06's allowed-write scope). Row transcripts:
`_integration/target/ci/lane06-{default,storage,storage-noshell,storaged2}-run.txt`
(under `target/`, gitignored).

## Relation to prior cadence (a5c4597, kernel/logs/lane06/MILESTONE.md)

At `a5c4597` the storage-scripted crash had moved *past* vision spawn to
the `run hello` exec-spawn (8/12 shell steps). At `9b845b8` — which adds
`-StorageD1` to the `storage` row (staging virtio_blk_driver + vfs_server
ELFs into the initramfs) — the crash site is back at vision_agent thread
creation, and intermittent. Consistent with a spawn-path race whose
window shifts with initramfs layout / registry load rather than a fixed
bug at one site.
