# Lane-06 determinism: lookup-storm fix verification

Proof run for `8bdc3c9` "kill registry lookup storm — llm registers early,
vision backs off" (merged as `c4389c9`). Same default profile as the
3/5-timeout baseline: `-smp 4`, `-ScriptedShell` (13 markers + 12 shell
checkpoints), 120s QEMU cap/run, harness `tools/ci-boot-determinism.ps1`.

## Verdict

**Fix PROVEN.** The registry-lookup storm is gone in every post-fix run
(UNKNOWN replies: up to 4637/run -> flat 4-5/run; serial volume: up to
442KB -> ~20KB), and storm-driven BOOT_TIMEOUTs went 3/5 -> 0/15 across
both post-fix batches. Two residual signatures were found, diagnosed,
and handled — neither is the storm:

| residual | mechanism | status |
|----------|-----------|--------|
| prompt bisection | racing kernel printk splits `veridian> ` on the wire; strict-IndexOf gate missed a real prompt -> false BOOT_TIMEOUT | **FIXED** gate-side `3a42bd3`; rescued live in postfix2 run09 |
| silent spawn crash | QEMU exits mid `spawn_agent()` (llm), between VSpace-create print and TCB-create print; zero fault output -> triple fault under `-no-reboot` | **PINNED** — pre-existing racy-spawn crash class (milestone D), ~1/15, unrelated to storm |

## N-run comparison

| Batch | Gate HEAD | N | PASS | BOOT_TIMEOUT | registry UNKNOWN per run | serial per run |
|-------|-----------|---|------|--------------|--------------------------|----------------|
| `baseline-7263d26` | 7263d26 | 5 | **2/5** | 3 (steps 7,2,2) | 92 / 466 / 1063 / 1887 / 4637 | 28-442 KB |
| `postfix-8bdc3c9`   | 8bdc3c9 | 5 | **4/5** | 1 (step 6 `mem` — bisected prompt, see below) | **5** flat | 20-24 KB |
| `postfix2-promptfix`| 3a42bd3 | 10 | **9/10** | **0** | **4-5** flat | 7-21 KB |

Baseline per-run: PASS 466UNK/63KB, FAIL 4637UNK/442KB (step7 `mem`),
FAIL 1887UNK/192KB (step2 `echo hi`), FAIL 1063UNK/117KB (step2 `echo hi`),
PASS 92UNK/28KB. Storm size tracks stall earliness — the flood starved/
drowned the shell round-trip.

Postfix-8bdc3c9 per-run: PASS x4 (152s incl. build / 363s incl. 336s
.lck-qemu wait / 27.8s / 29.1s), FAIL x1 = run05.

Postfix2-promptfix per-run: PASS x9 (26-58s), FAIL x1 = run03 @9.4s.

## Residual 1 — prompt bisection (FIXED, 3a42bd3)

postfix-8bdc3c9 run05: BOOT_TIMEOUT at shell step 6/11 `mem` — but the
serial shows the `mem` response completed (`System Telemetry Statistics:`
+ all 4 counters) and the shell DID re-prompt. The `veridian> ` bytes
were bisected by a racing kernel print:

    v[FAULT] unhandled ring-3 fault vector=6 rip=0x41b601 fault_addr=0x0 — thread 16 parked (Faulted)
    eridian> [SCHED] Created managed user thread "tcb-child" idx=16, ...

(`v` glued onto the `[FAULT]` line — init-tx's intentional park test —
`eridian> ` resumes on the next `[SCHED]` line. `run05/boot-smoke.serial.log`
lines ~319-341.) The strict contiguous `IndexOf('veridian> ')` could never
match -> 120s false timeout while the guest ran healthy (AI-DAEMON telemetry
still printing at kill).

Fix: `Test-ShellPrompt` in `tools/ci-boot-smoke.ps1` — contiguous fast path
plus single-insertion-tolerant match (prompt prefix + bounded <=1KiB gap +
suffix, any interior split). Suffix fragments only ever come from a prompt
emission, so the response+re-prompt contract is unchanged.

**Rescue proof:** postfix2-promptfix run09 — `v[init-mock-irq] Helper
thread started...` / `eridian> run hello` — bisected prompt, step 9/12
`run hello` matched, run PASSED. Under the old gate this was a guaranteed
BOOT_TIMEOUT (serial lines ~381-382).

## Residual 2 — silent spawn crash (PINNED, pre-existing)

postfix2-promptfix run03: QEMU exited early at ~9.4s, exit `code=unknown`,
11/13 markers (died during marker-12 window). Serial ends on a clean line
boundary at:

    [init] Found and spawning 'llm_agent.elf'...
    [registry] Received IPC! op=OP_LOOKUP          <- 4 total UNKNOWNs: storm already fixed
    [registry] Returning error status! Words: UNKNOWN
    [VMM] Created new VSpace: PML4 at 0xbbd000, kernel entries copied from 0x9d52000
    << QEMU gone — next line in healthy runs: [SCHED] Created managed user thread >>

Crash window: `init/src/loader.rs` `spawn_agent()` between
`vspace_create()` (~L532) and the TCB-create print — the TCB/CNode
retype + cap-mint + LLM-worker-provisioning + ELF-map span.

Signature analysis: every kernel exception path prints (`[#PF DEBUG]`
unconditional at handler top; `[FATAL]`/exception boxes for #DF/#GP/#TS).
Run03 shows **zero** fault output. Under `-no-reboot -no-shutdown` the
only guest path that exits QEMU silently is a **triple fault** (CPU reset
before any handler runs — e.g. exception-frame push onto a corrupt stack,
or an AP taking a fault on half-built state). This is the same failure
class as milestone finding D (`docs/milestone-cadence-20261015.md`: racy
kernel crash at `vision_agent` spawn, `-Profile storage`), seen here at
`llm_agent` spawn in the default profile at ~1/15 rate (0/5 in
postfix-8bdc3c9, 1/10 in postfix2-promptfix). Note: `59bc02a` (lane10
remote-first-dispatch reject) IS in this branch's ancestry, so this is a
distinct residual window — likely another spawn-time SMP race (kernel
object table / scheduler state mid-spawn), not that fixed path.
Alternative non-guest hypothesis (host-side QEMU kill) cannot be excluded
from serial alone but is disfavoured: death lands exactly in the
documented racy-spawn window at a clean line boundary.

Suggested follow-up for the owning lane: rerun with
`-chardev ... ,logfile=` already tee'd plus `-d int,cpu_reset`
(`-QemuDebug` exists) or a `-gdb` attach to catch the reset reason.

## Marker determinism (postfix2, 10 runs)

Markers 1-11 present 10/10, byte-offset-identical across runs (offsets
frozen: e.g. marker 2 @1501B, marker 6 @5261B, marker 11 @7451B in every
run). Markers 12-13 absent only in run03 (QEMU died before they printed —
not a reordering/marker defect). `vision_agent` CONTEXT-VARIANT x2 =
`[INIT] agent ` print interleaved with the vision banner — same cosmetic
serial-mux wart class as the bisected prompt (harmless to guest
correctness; gate tolerates it for shell steps; marker presence still
matched). Zero ordering inversions anywhere.

## Evidence paths

| Artifact | Path |
|----------|------|
| baseline batch | `kernel/logs/lane06/determinism/baseline-7263d26/` |
| postfix batch (strict gate) | `kernel/logs/lane06/determinism/postfix-8bdc3c9/` |
| postfix batch (bisect-tolerant gate) | `kernel/logs/lane06/determinism/postfix2-promptfix/` |
| run05 bisection serial | `.../postfix-8bdc3c9/run05/boot-smoke.serial.log` (~L319-341) |
| run09 rescue serial | `.../postfix2-promptfix/run09/boot-smoke.serial.log` (~L381-382) |
| run03 crash serial | `.../postfix2-promptfix/run03/boot-smoke.serial.log` (tail) |
| harness | `tools/ci-boot-determinism.ps1` (committed `5af0fb7`) |
| gate fix | `tools/ci-boot-smoke.ps1` `Test-ShellPrompt` (`3a42bd3`) |
| harness transcripts | `kernel/logs/lane06/determinism/harness-*.log` |
