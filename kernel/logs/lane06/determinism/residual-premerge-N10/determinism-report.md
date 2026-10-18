# Lane-06 boot-determinism report

- generated: 2026-10-17 16:16:03 +01:00
- worktree: C:\Users\leo1l\Haze\repos\veridian-wt\lane06  git: 01238b7
- runs: 10  smp: 4  scripted: True  qemu bound/run: 120s
- verdict: **FLAKY**  (pass runs 9/10, flaky markers 1, inversions 0)

## Runs

| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |
|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|
| 1 | PASS | 0 | 13/13 | 12 | 32,5 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 2 | PASS | 0 | 13/13 | 12 | 24,9 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 3 | FAIL | 1 | 13/13 | 1 | 120,5 | 5 | 22 | BOOT_TIMEOUT: shell step 1/11 'help' response/new prompt missing in 120s |
| 4 | PASS | 0 | 13/13 | 12 | 26,2 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 5 | PASS | 0 | 13/13 | 12 | 26,3 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 6 | PASS | 0 | 13/13 | 12 | 27,0 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 7 | PASS | 0 | 13/13 | 12 | 28,3 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 8 | PASS | 0 | 13/13 | 12 | 24,7 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 9 | PASS | 0 | 13/13 | 12 | 24,2 | 5 | 20 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 10 | PASS | 0 | 13/13 | 12 | 25,3 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |

## Per-marker determinism (times = gate-observed seconds since QEMU launch)

| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |
|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|
| 1 | `[BOOT] VeridianOS Bootloader` | 10/10 | 2,1 | 2,2 | 2,3 | 0,1 | 408-408 | 3-3 | 1 | stable |
| 2 | `[KERN] VeridianOS boot` | 10/10 | 4,9 | 5,0 | 5,1 | 0,1 | 1501-1501 | 18-18 | 1 | stable |
| 3 | `[KERN] BootInfo validated` | 10/10 | 4,9 | 5,0 | 5,1 | 0,1 | 1558-1558 | 20-20 | 1 | stable |
| 4 | `[KERN] Memory management initialized` | 10/10 | 5,6 | 5,9 | 6,1 | 0,1 | 4238-4238 | 76-76 | 1 | stable |
| 5 | `VeridianOS Phase V: Userland Transition` | 10/10 | 5,7 | 5,9 | 6,1 | 0,1 | 5042-5042 | 93-93 | 1 | stable |
| 6 | `[KERN] Found initramfs` | 10/10 | 5,7 | 5,9 | 6,1 | 0,1 | 5261-5261 | 98-98 | 1 | stable |
| 7 | `[LOADER] Process spawned and scheduled` | 10/10 | 6,4 | 6,7 | 6,9 | 0,2 | 6156-6156 | 112-112 | 1 | stable |
| 8 | `[SCHED] Scheduler started` | 10/10 | 6,4 | 6,7 | 6,9 | 0,2 | 6197-6197 | 113-113 | 1 | stable |
| 9 | `[init] Initramfs loaded successfully at ring 3!` | 10/10 | 6,5 | 6,7 | 6,9 | 0,2 | 6414-6414 | 119-119 | 1 | stable |
| 10 | `[init] Found and spawning 'registry.elf'` | 10/10 | 6,5 | 6,7 | 7,0 | 0,2 | 6464-6505 | 120-121 | 1 | stable |
| 11 | `[init] Found and spawning 'llm_agent.elf'` | 10/10 | 7,4 | 7,8 | 8,1 | 0,2 | 7451-7451 | 138-138 | 1 | stable |
| 12 | `[llm_agent] Heap initialized` | 10/10 | 12,5 | 13,5 | 15,0 | 0,8 | 7868-7960 | 146-148 | 1 | stable |
| 13 | `[vision_agent] Booting` | 10/10 | 14,8 | 16,3 | 19,1 | 1,4 | 10324-10763 | 202-209 | 2 | CONTEXT-VARIANT x2 |

## Ordering

No ordering inversions: every observed marker sequence respects the expected chain order in all runs.

## Aux flake signatures (per run)

| Run | registry-UNKNOWN-reply | registry-IPC-recv | agent-skip-line | kernel-fault-line | llm-interleave | serial-lines |
|-----|---|---|---|---|---|---|
| 1 | 5 | 7 | 1 | 1 | 0 | 393 |
| 2 | 5 | 7 | 1 | 1 | 0 | 420 |
| 3 | 5 | 7 | 1 | 1 | 0 | 413 |
| 4 | 5 | 7 | 1 | 1 | 0 | 393 |
| 5 | 5 | 7 | 1 | 1 | 0 | 420 |
| 6 | 5 | 7 | 1 | 1 | 0 | 385 |
| 7 | 5 | 7 | 1 | 1 | 0 | 420 |
| 8 | 5 | 7 | 1 | 1 | 0 | 393 |
| 9 | 5 | 7 | 1 | 1 | 0 | 411 |
| 10 | 5 | 7 | 1 | 1 | 0 | 420 |

## Flaky markers

- `[vision_agent] Booting` - present 10/10, flags: CONTEXT-VARIANT x2
    - ctx: `[INIT] agent vision_agent[vision_agent] Booting...`
    - ctx: `[vision_agent] Booting...`

## Artifacts

- per-run gate logs: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\residual-premerge-N10\runNN\` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)
- machine-readable: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\residual-premerge-N10\determinism-summary.json`
