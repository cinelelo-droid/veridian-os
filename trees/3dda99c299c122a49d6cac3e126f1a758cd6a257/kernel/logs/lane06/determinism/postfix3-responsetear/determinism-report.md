# Lane-06 boot-determinism report

- generated: 2026-10-17 17:21:56 +01:00
- worktree: C:\Users\leo1l\Haze\repos\veridian-wt\lane06  git: 3faed03
- runs: 3  smp: 4  scripted: True  qemu bound/run: 120s
- verdict: **DETERMINISTIC**  (pass runs 3/3, flaky markers 0, inversions 0)

## Runs

| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |
|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|
| 1 | PASS | 0 | 13/13 | 12 | 88,0 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 2 | PASS | 0 | 13/13 | 12 | 446,8 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 3 | PASS | 0 | 13/13 | 12 | 26,2 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |

## Per-marker determinism (times = gate-observed seconds since QEMU launch)

| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |
|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|
| 1 | `[BOOT] VeridianOS Bootloader` | 3/3 | 2,2 | 2,2 | 2,3 | 0,0 | 408-408 | 3-3 | 1 | stable |
| 2 | `[KERN] VeridianOS boot` | 3/3 | 5,0 | 5,1 | 5,2 | 0,1 | 1501-1501 | 18-18 | 1 | stable |
| 3 | `[KERN] BootInfo validated` | 3/3 | 5,0 | 5,1 | 5,2 | 0,1 | 1558-1558 | 20-20 | 1 | stable |
| 4 | `[KERN] Memory management initialized` | 3/3 | 5,9 | 6,0 | 6,1 | 0,1 | 4238-4238 | 76-76 | 1 | stable |
| 5 | `VeridianOS Phase V: Userland Transition` | 3/3 | 5,9 | 6,0 | 6,1 | 0,1 | 5042-5042 | 93-93 | 1 | stable |
| 6 | `[KERN] Found initramfs` | 3/3 | 5,9 | 6,1 | 6,2 | 0,1 | 5261-5261 | 98-98 | 1 | stable |
| 7 | `[LOADER] Process spawned and scheduled` | 3/3 | 6,6 | 6,8 | 6,9 | 0,1 | 6156-6156 | 112-112 | 1 | stable |
| 8 | `[SCHED] Scheduler started` | 3/3 | 6,6 | 6,8 | 6,9 | 0,1 | 6197-6197 | 113-113 | 1 | stable |
| 9 | `[init] Initramfs loaded successfully at ring 3!` | 3/3 | 6,7 | 6,9 | 7,0 | 0,1 | 6414-6414 | 119-119 | 1 | stable |
| 10 | `[init] Found and spawning 'registry.elf'` | 3/3 | 6,7 | 6,9 | 7,0 | 0,1 | 6464-6505 | 120-121 | 1 | stable |
| 11 | `[init] Found and spawning 'llm_agent.elf'` | 3/3 | 7,6 | 7,7 | 7,8 | 0,1 | 7451-7451 | 138-138 | 1 | stable |
| 12 | `[llm_agent] Heap initialized` | 3/3 | 13,5 | 13,7 | 13,8 | 0,1 | 7868-7960 | 146-148 | 1 | stable |
| 13 | `[vision_agent] Booting` | 3/3 | 16,2 | 16,4 | 16,5 | 0,1 | 10390-10763 | 204-209 | 1 | stable |

## Ordering

No ordering inversions: every observed marker sequence respects the expected chain order in all runs.

## Aux flake signatures (per run)

| Run | registry-UNKNOWN-reply | registry-IPC-recv | agent-skip-line | kernel-fault-line | llm-interleave | serial-lines |
|-----|---|---|---|---|---|---|
| 1 | 5 | 7 | 1 | 1 | 0 | 420 |
| 2 | 5 | 7 | 1 | 1 | 0 | 420 |
| 3 | 5 | 7 | 1 | 1 | 0 | 420 |

## Flaky markers

None - all 13 markers present and stably ordered in all 3 runs.

## Artifacts

- per-run gate logs: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix3-responsetear\runNN\` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)
- machine-readable: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix3-responsetear\determinism-summary.json`
