# Lane-06 boot-determinism report

- generated: 2026-10-17 15:31:19 +01:00
- worktree: C:\Users\leo1l\Haze\repos\veridian-wt\lane06  git: 3a42bd3
- runs: 10  smp: 4  scripted: True  qemu bound/run: 120s
- verdict: **FLAKY**  (pass runs 9/10, flaky markers 2, inversions 0)

## Runs

| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |
|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|
| 1 | PASS | 0 | 13/13 | 12 | 55,5 | 5 | 20 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 2 | PASS | 0 | 13/13 | 12 | 58,1 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 3 | FAIL | 1 | 11/13 | 0 | 9,9 | 4 | 7 | BOOT_FAIL: QEMU exited early (code=unknown); see C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix2-promptfix\run03\boot-smoke.qemu-err.log |
| 4 | PASS | 0 | 13/13 | 12 | 27,8 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 5 | PASS | 0 | 13/13 | 12 | 26,0 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 6 | PASS | 0 | 13/13 | 12 | 53,7 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 7 | PASS | 0 | 13/13 | 12 | 48,3 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 8 | PASS | 0 | 13/13 | 12 | 29,9 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 9 | PASS | 0 | 13/13 | 12 | 28,9 | 5 | 21 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |
| 10 | PASS | 0 | 13/13 | 12 | 26,7 | 5 | 19 | all 13 ordered markers observed; all 11 shell responses and fresh prompts observed |

## Per-marker determinism (times = gate-observed seconds since QEMU launch)

| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |
|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|
| 1 | `[BOOT] VeridianOS Bootloader` | 10/10 | 2,1 | 2,2 | 2,4 | 0,1 | 408-408 | 3-3 | 1 | stable |
| 2 | `[KERN] VeridianOS boot` | 10/10 | 5,0 | 5,1 | 5,2 | 0,1 | 1501-1501 | 18-18 | 1 | stable |
| 3 | `[KERN] BootInfo validated` | 10/10 | 5,0 | 5,1 | 5,3 | 0,1 | 1558-1558 | 20-20 | 1 | stable |
| 4 | `[KERN] Memory management initialized` | 10/10 | 5,8 | 6,0 | 6,2 | 0,1 | 4238-4238 | 76-76 | 1 | stable |
| 5 | `VeridianOS Phase V: Userland Transition` | 10/10 | 5,8 | 6,1 | 6,3 | 0,1 | 5042-5042 | 93-93 | 1 | stable |
| 6 | `[KERN] Found initramfs` | 10/10 | 5,8 | 6,1 | 6,3 | 0,1 | 5261-5261 | 98-98 | 1 | stable |
| 7 | `[LOADER] Process spawned and scheduled` | 10/10 | 6,6 | 6,9 | 7,2 | 0,2 | 6156-6156 | 112-112 | 1 | stable |
| 8 | `[SCHED] Scheduler started` | 10/10 | 6,6 | 6,9 | 7,2 | 0,2 | 6197-6197 | 113-113 | 1 | stable |
| 9 | `[init] Initramfs loaded successfully at ring 3!` | 10/10 | 6,7 | 6,9 | 7,3 | 0,2 | 6385-6414 | 118-119 | 1 | stable |
| 10 | `[init] Found and spawning 'registry.elf'` | 10/10 | 6,7 | 6,9 | 7,3 | 0,2 | 6464-6505 | 120-121 | 1 | stable |
| 11 | `[init] Found and spawning 'llm_agent.elf'` | 10/10 | 7,8 | 8,0 | 8,3 | 0,2 | 7451-7451 | 138-138 | 1 | stable |
| 12 | `[llm_agent] Heap initialized` | 9/10 | 13,5 | 14,0 | 14,9 | 0,5 | 7868-7868 | 146-146 | 1 | MISSING in 1/10 runs |
| 13 | `[vision_agent] Booting` | 9/10 | 16,1 | 17,0 | 18,2 | 0,7 | 10311-10595 | 202-207 | 2 | MISSING in 1/10 runs; CONTEXT-VARIANT x2 |

## Ordering

No ordering inversions: every observed marker sequence respects the expected chain order in all runs.

## Aux flake signatures (per run)

| Run | registry-UNKNOWN-reply | registry-IPC-recv | agent-skip-line | kernel-fault-line | llm-interleave | serial-lines |
|-----|---|---|---|---|---|---|
| 1 | 5 | 7 | 1 | 1 | 0 | 402 |
| 2 | 5 | 7 | 1 | 1 | 0 | 396 |
| 3 | 4 | 4 | 0 | 0 | 0 | 141 |
| 4 | 5 | 7 | 1 | 1 | 0 | 420 |
| 5 | 5 | 7 | 1 | 1 | 0 | 393 |
| 6 | 5 | 7 | 1 | 1 | 0 | 420 |
| 7 | 5 | 7 | 1 | 1 | 0 | 420 |
| 8 | 5 | 7 | 1 | 1 | 0 | 420 |
| 9 | 5 | 7 | 1 | 1 | 0 | 420 |
| 10 | 5 | 7 | 1 | 1 | 0 | 393 |

## Flaky markers

- `[llm_agent] Heap initialized` - present 9/10, flags: MISSING in 1/10 runs
- `[vision_agent] Booting` - present 9/10, flags: MISSING in 1/10 runs; CONTEXT-VARIANT x2
    - ctx: `[INIT] agent [vision_agent] Booting...`
    - ctx: `[vision_agent] Booting...`

## Artifacts

- per-run gate logs: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix2-promptfix\runNN\` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)
- machine-readable: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\postfix2-promptfix\determinism-summary.json`
