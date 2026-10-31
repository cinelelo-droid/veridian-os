# Lane-06 boot-determinism report

- generated: 2026-10-17 17:59:32 +01:00
- worktree: C:\Users\leo1l\Haze\repos\veridian-wt\lane06  git: 830ccd3
- runs: 8  smp: 4  scripted: True  qemu bound/run: 120s
- verdict: **FLAKY**  (pass runs 7/8, flaky markers 13, inversions 0)

## Runs

| Run | Verdict | Exit | Markers | Shell steps | Wall s | registry UNKNOWN | serial KB | Detail |
|-----|---------|------|---------|-------------|--------|------------------|-----------|--------|
| 1 | PASS | 0 | 13/13 | 12 | 268,7 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |
| 2 | PASS | 0 | 13/13 | 12 | 81,7 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |
| 3 | PASS | 0 | 13/13 | 12 | 28,2 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |
| 4 | FAIL | 2 | 0/13 | 0 | 601,2 | 0 | 0 | LOCK_TIMEOUT: Timed out (600s) waiting for lane mutex .lck-qemu at C:\Users\leo1l\Haze\repos\veridian-wt\.lck-qemu |
| 5 | PASS | 0 | 13/13 | 12 | 32,3 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |
| 6 | PASS | 0 | 13/13 | 12 | 27,8 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |
| 7 | PASS | 0 | 13/13 | 12 | 203,2 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |
| 8 | PASS | 0 | 13/13 | 12 | 33,0 | 5 | 21 | all 13 ordered markers observed; all 12 shell responses and fresh prompts observed |

## Per-marker determinism (times = gate-observed seconds since QEMU launch)

| # | Marker | Present | t min | t mean | t max | t sd | byte off min-max | line min-max | ctx | Flags |
|---|--------|---------|-------|--------|-------|------|------------------|--------------|-----|-------|
| 1 | `[BOOT] VeridianOS Bootloader` | 7/8 | 2,2 | 2,4 | 2,7 | 0,2 | 408-408 | 3-3 | 1 | MISSING in 1/8 runs |
| 2 | `[KERN] VeridianOS boot` | 7/8 | 5,0 | 5,3 | 5,6 | 0,2 | 1501-1501 | 18-18 | 1 | MISSING in 1/8 runs |
| 3 | `[KERN] BootInfo validated` | 7/8 | 5,0 | 5,3 | 5,6 | 0,2 | 1558-1558 | 20-20 | 1 | MISSING in 1/8 runs |
| 4 | `[KERN] Memory management initialized` | 7/8 | 5,9 | 6,2 | 6,5 | 0,2 | 4238-4238 | 76-76 | 1 | MISSING in 1/8 runs |
| 5 | `VeridianOS Phase V: Userland Transition` | 7/8 | 5,9 | 6,2 | 6,5 | 0,2 | 5042-5042 | 93-93 | 1 | MISSING in 1/8 runs |
| 6 | `[KERN] Found initramfs` | 7/8 | 5,9 | 6,3 | 6,6 | 0,2 | 5261-5261 | 98-98 | 1 | MISSING in 1/8 runs |
| 7 | `[LOADER] Process spawned and scheduled` | 7/8 | 6,7 | 7,0 | 7,4 | 0,2 | 6156-6156 | 112-112 | 1 | MISSING in 1/8 runs |
| 8 | `[SCHED] Scheduler started` | 7/8 | 6,7 | 7,0 | 7,4 | 0,2 | 6197-6197 | 113-113 | 1 | MISSING in 1/8 runs |
| 9 | `[init] Initramfs loaded successfully at ring 3!` | 7/8 | 6,7 | 7,1 | 7,4 | 0,2 | 6414-6414 | 119-119 | 1 | MISSING in 1/8 runs |
| 10 | `[init] Found and spawning 'registry.elf'` | 7/8 | 6,7 | 7,1 | 7,4 | 0,2 | 6464-6464 | 120-120 | 1 | MISSING in 1/8 runs |
| 11 | `[init] Found and spawning 'llm_agent.elf'` | 7/8 | 7,4 | 8,0 | 8,3 | 0,3 | 7451-7451 | 138-138 | 1 | MISSING in 1/8 runs |
| 12 | `[llm_agent] Heap initialized` | 7/8 | 13,4 | 14,1 | 14,8 | 0,4 | 7868-7960 | 146-148 | 1 | MISSING in 1/8 runs |
| 13 | `[vision_agent] Booting` | 7/8 | 16,6 | 17,2 | 18,7 | 0,7 | 10446-10679 | 205-208 | 1 | MISSING in 1/8 runs |

## Ordering

No ordering inversions: every observed marker sequence respects the expected chain order in all runs.

## Aux flake signatures (per run)

| Run | registry-UNKNOWN-reply | registry-IPC-recv | agent-skip-line | kernel-fault-line | llm-interleave | serial-lines |
|-----|---|---|---|---|---|---|
| 1 | 5 | 7 | 1 | 1 | 0 | 420 |
| 2 | 5 | 7 | 1 | 1 | 0 | 420 |
| 3 | 5 | 7 | 1 | 1 | 0 | 420 |
| 4 | 0 | 0 | 0 | 0 | 0 | 0 |
| 5 | 5 | 7 | 1 | 1 | 0 | 420 |
| 6 | 5 | 7 | 1 | 1 | 0 | 420 |
| 7 | 5 | 7 | 1 | 1 | 0 | 420 |
| 8 | 5 | 7 | 1 | 1 | 0 | 420 |

## Flaky markers

- `[BOOT] VeridianOS Bootloader` - present 7/8, flags: MISSING in 1/8 runs
- `[KERN] VeridianOS boot` - present 7/8, flags: MISSING in 1/8 runs
- `[KERN] BootInfo validated` - present 7/8, flags: MISSING in 1/8 runs
- `[KERN] Memory management initialized` - present 7/8, flags: MISSING in 1/8 runs
- `VeridianOS Phase V: Userland Transition` - present 7/8, flags: MISSING in 1/8 runs
- `[KERN] Found initramfs` - present 7/8, flags: MISSING in 1/8 runs
- `[LOADER] Process spawned and scheduled` - present 7/8, flags: MISSING in 1/8 runs
- `[SCHED] Scheduler started` - present 7/8, flags: MISSING in 1/8 runs
- `[init] Initramfs loaded successfully at ring 3!` - present 7/8, flags: MISSING in 1/8 runs
- `[init] Found and spawning 'registry.elf'` - present 7/8, flags: MISSING in 1/8 runs
- `[init] Found and spawning 'llm_agent.elf'` - present 7/8, flags: MISSING in 1/8 runs
- `[llm_agent] Heap initialized` - present 7/8, flags: MISSING in 1/8 runs
- `[vision_agent] Booting` - present 7/8, flags: MISSING in 1/8 runs

## Artifacts

- per-run gate logs: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\wedge-N8\runNN\` (boot-smoke.serial.log, run.stdout.txt, boot-smoke.commands.txt)
- machine-readable: `C:\Users\leo1l\Haze\repos\veridian-wt\lane06\kernel\logs\lane06\determinism\wedge-N8\determinism-summary.json`
