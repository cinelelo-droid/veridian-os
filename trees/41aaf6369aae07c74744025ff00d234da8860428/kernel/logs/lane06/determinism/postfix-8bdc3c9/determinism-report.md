# Lane-06 boot-determinism report

- generated: 2026-10-17 14:43:50 +01:00
- worktree: C:\Users\leo1l\Haze\repos\veridian-wt\lane06  git: 8bdc3c9
- runs: 5  smp: 4  scripted: True  qemu bound/run: 120s
- verdict: **FLAKY**  (pass runs 4/5, flaky markers 1, inversions 0)

## Runs

| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |
|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|
| 1 | PASS | 0 | 13/13 | 12 | 152,4 | 5 | 20 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 2 | PASS | 0 | 13/13 | 12 | 363,2 | 5 | 20 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 3 | PASS | 0 | 13/13 | 12 | 27,8 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 4 | PASS | 0 | 13/13 | 12 | 29,1 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 5 | FAIL | 1 | 13/13 | 6 | 120,6 | 5 | 23 | BOOT_TIMEOUT: shell step 6/11 'mem' response/new prompt missing in 120s |

## Per-marker determinism (times = gate-observed seconds since QEMU launch)

| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |
|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|
| 1 | `[BOOT] VeridianOS Bootloader` | 5/5 | 2,2 | 2,3 | 2,4 | 0,1 | 408-408 | 3-3 | 1 | stable |
| 2 | `[KERN] VeridianOS boot` | 5/5 | 5,1 | 5,2 | 5,4 | 0,1 | 1501-1501 | 18-18 | 1 | stable |
| 3 | `[KERN] BootInfo validated` | 5/5 | 5,1 | 5,2 | 5,4 | 0,1 | 1558-1558 | 20-20 | 1 | stable |
| 4 | `[KERN] Memory management initialized` | 5/5 | 5,9 | 6,1 | 6,4 | 0,2 | 4238-4238 | 76-76 | 1 | stable |
| 5 | `VeridianOS Phase V: Userland Transition` | 5/5 | 6,0 | 6,2 | 6,5 | 0,2 | 5042-5042 | 93-93 | 1 | stable |
| 6 | `[KERN] Found initramfs` | 5/5 | 6,1 | 6,2 | 6,5 | 0,2 | 5261-5261 | 98-98 | 1 | stable |
| 7 | `[LOADER] Process spawned and scheduled` | 5/5 | 6,8 | 6,9 | 7,3 | 0,2 | 6156-6156 | 112-112 | 1 | stable |
| 8 | `[SCHED] Scheduler started` | 5/5 | 6,8 | 6,9 | 7,3 | 0,2 | 6197-6197 | 113-113 | 1 | stable |
| 9 | `[init] Initramfs loaded successfully at ring 3!` | 5/5 | 6,9 | 7,0 | 7,4 | 0,2 | 6414-6455 | 119-120 | 1 | stable |
| 10 | `[init] Found and spawning 'registry.elf'` | 5/5 | 6,9 | 7,0 | 7,4 | 0,2 | 6464-6505 | 120-121 | 1 | stable |
| 11 | `[init] Found and spawning 'llm_agent.elf'` | 5/5 | 8,0 | 8,1 | 8,5 | 0,2 | 7451-7451 | 138-138 | 1 | stable |
| 12 | `[llm_agent] Heap initialized` | 5/5 | 13,4 | 14,1 | 14,9 | 0,5 | 7807-7960 | 144-148 | 1 | stable |
| 13 | `[vision_agent] Booting` | 5/5 | 16,3 | 17,2 | 18,0 | 0,6 | 10312-10762 | 202-209 | 2 | CONTEXT-VARIANT x2 |

## Ordering

No ordering inversions: every observed marker sequence respects the expected chain order in all runs.

## Aux flake signatures (per run)

| Run | registry-UNKNOWN-reply | registry-IPC-recv | agent-skip-line | kernel-fault-line | llm-interleave | serial-lines |
|-----|---|---|---|---|---|---|
| 1 | 5 | 7 | 1 | 1 | 1 | 401 |
| 2 | 5 | 7 | 1 | 1 | 0 | 411 |
| 3 | 5 | 7 | 1 | 1 | 0 | 420 |
| 4 | 5 | 7 | 1 | 1 | 0 | 420 |
| 5 | 5 | 7 | 1 | 1 | 1 | 445 |

## Flaky markers

- `[vision_agent] Booting` - present 5/5, flags: CONTEXT-VARIANT x2
    - ctx: `[INIT] agent [vision_agent] Booting...`
    - ctx: `[vision_agent] Booting...`

## Artifacts

- per-run gate logs: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix-8bdc3c9\runNN\` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)
- machine-readable: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix-8bdc3c9\determinism-summary.json`
