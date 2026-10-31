# Lane-06 boot-determinism report

- generated: 2026-10-17 14:30:22 +01:00
- worktree: C:\Users\leo1l\Haze\repos\veridian-wt\lane06  git: 7263d26
- runs: 5  smp: 4  scripted: True  qemu bound/run: 120s
- verdict: **FLAKY**  (pass runs 2/5, flaky markers 0, inversions 0)

## Runs

| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |
|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|
| 1 | PASS | 0 | 13/13 | 12 | 158,6 | 466 | 63 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 2 | FAIL | 1 | 13/13 | 7 | 120,3 | 4637 | 442 | BOOT_TIMEOUT: shell step 7/11 'mem' response/new prompt missing in 120s |
| 3 | FAIL | 1 | 13/13 | 2 | 120,3 | 1887 | 192 | BOOT_TIMEOUT: shell step 2/11 'echo hi' response/new prompt missing in 120s |
| 4 | FAIL | 1 | 13/13 | 2 | 240,3 | 1063 | 117 | BOOT_TIMEOUT: shell step 2/11 'echo hi' response/new prompt missing in 120s |
| 5 | PASS | 0 | 13/13 | 12 | 27,2 | 92 | 28 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |

## Per-marker determinism (times = gate-observed seconds since QEMU launch)

| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |
|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|
| 1 | `[BOOT] VeridianOS Bootloader` | 5/5 | 2,2 | 2,2 | 2,3 | 0,0 | 408-408 | 3-3 | 1 | stable |
| 2 | `[KERN] VeridianOS boot` | 5/5 | 5,0 | 5,0 | 5,1 | 0,0 | 1501-1501 | 18-18 | 1 | stable |
| 3 | `[KERN] BootInfo validated` | 5/5 | 5,0 | 5,0 | 5,1 | 0,0 | 1558-1558 | 20-20 | 1 | stable |
| 4 | `[KERN] Memory management initialized` | 5/5 | 5,6 | 5,8 | 6,1 | 0,2 | 4238-4238 | 76-76 | 1 | stable |
| 5 | `VeridianOS Phase V: Userland Transition` | 5/5 | 5,7 | 5,9 | 6,1 | 0,2 | 5042-5042 | 93-93 | 1 | stable |
| 6 | `[KERN] Found initramfs` | 5/5 | 5,7 | 5,9 | 6,2 | 0,2 | 5261-5261 | 98-98 | 1 | stable |
| 7 | `[LOADER] Process spawned and scheduled` | 5/5 | 6,3 | 6,5 | 6,8 | 0,2 | 6156-6156 | 112-112 | 1 | stable |
| 8 | `[SCHED] Scheduler started` | 5/5 | 6,3 | 6,5 | 6,8 | 0,2 | 6197-6197 | 113-113 | 1 | stable |
| 9 | `[init] Initramfs loaded successfully at ring 3!` | 5/5 | 6,3 | 6,6 | 6,9 | 0,2 | 6385-6414 | 118-119 | 1 | stable |
| 10 | `[init] Found and spawning 'registry.elf'` | 5/5 | 6,3 | 6,6 | 6,9 | 0,2 | 6464-6505 | 120-121 | 1 | stable |
| 11 | `[init] Found and spawning 'llm_agent.elf'` | 5/5 | 6,7 | 7,2 | 8,0 | 0,6 | 7451-7451 | 138-138 | 1 | stable |
| 12 | `[llm_agent] Heap initialized` | 5/5 | 11,6 | 12,5 | 14,0 | 0,9 | 7868-7960 | 146-148 | 1 | stable |
| 13 | `[vision_agent] Booting` | 5/5 | 14,4 | 15,4 | 16,9 | 1,0 | 10288-10663 | 202-207 | 1 | stable |

## Ordering

No ordering inversions: every observed marker sequence respects the expected chain order in all runs.

## Aux flake signatures (per run)

| Run | registry-UNKNOWN-reply | registry-IPC-recv | agent-skip-line | kernel-fault-line | llm-interleave | serial-lines |
|-----|---|---|---|---|---|---|
| 1 | 466 | 468 | 1 | 1 | 0 | 1347 |
| 2 | 4637 | 4638 | 1 | 1 | 0 | 9752 |
| 3 | 1887 | 1887 | 1 | 1 | 0 | 4187 |
| 4 | 1063 | 1063 | 1 | 1 | 0 | 2527 |
| 5 | 92 | 92 | 1 | 1 | 0 | 590 |

## Flaky markers

None - all 13 markers present and stably ordered in all 5 runs.

## Artifacts

- per-run gate logs: `kernel\logs\lane06\determinism\baseline-7263d26\runNN\` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)
- machine-readable: `kernel\logs\lane06\determinism\baseline-7263d26\determinism-summary.json`
