# Lane-06 residual-flake signature table (post lookup-storm-fix)

**Tree under test:** lane06 worktree, HEAD `01238b7` (kernel ≡ `3a42bd3`,
lookup-storm fix `8bdc3c9` + prompt-bisection gate fix `3a42bd3` in ancestry).
Host: Windows QEMU 10.2 TCG.

## Provenance caveat — runs predate the L04-DIAG merge

`[L04-DIAG]` (`3054016` on `integration/native-alpha`) is **not** in this
branch and cannot be cherry-picked: it is diffed onto the L15
`requeue_ipc_receiver` repair region that lane06's `kernel/src/syscall/mod.rs`
does not have (no `recv_wait_frame_live`, no `stale_pops` counter — the
stale-pop region was reshaped upstream). Rebasing lane/06 onto integration
would pull **162 commits** and invalidate the proven baseline. So these
batches ran **as-is on lane06's kernel**; the pre-merge analogue of the
`[L04-DIAG] r=3` (frame-decode) record is lane06's own
`[SYSCALL] SYS_CALL: stale receiver frame rx=N rax=… rip=… rsp=…`
(`kernel/src/syscall/mod.rs:3285`, plus `receiver frame stale before write`
:3265, `has no saved syscall frame` :3298, `reused before …` :3056/:3277).

---

## Batch A — default profile, `-Smp 4 -ScriptedShell`, N=10

`kernel/logs/lane06/determinism/residual-premerge-N10/` (harness log:
`harness-residual-premerge-N10.log`). **9/10 PASS**, 0 inversions,
UNKNOWN-reply count flat 5/run, serial 7–21 KB/run.

| run | verdict | exit | signature class | first anomaly marker |
|-----|---------|------|-----------------|----------------------|
| 01  | PASS | 0 | none | — (baseline noise only: `[reg-doomed] call timed out` L130 + `reply target 7 not waiting` L133 = intentional selftest, present in every run) |
| 02  | PASS | 0 | none | — |
| **03** | **FAIL** | 1 | **response-literal bisection (gate-observability, serial-mux wart)** — guest healthy | torn `Available comma`+`nds:` at serial L256/L271 (see below) |
| 04–10 | PASS | 0 | none | — |

**run03 forensics.** `BOOT_TIMEOUT: shell step 1/11 'help'`. Serial proves
the shell answered: gate injected `help` @18.092s
(`run03/boot-smoke.commands.txt`), guest echoed `veridian> help` and printed
the full help body plus a fresh prompt — but the expected literal
`Available commands:` was torn into `Available comma` (L256) / `nds:` (L271)
by racing kernel prints (`[init] WARNING: Shell output consumed…`, the
init-tx cap-stress spew, `[SCHED]` spawns). Only ONE untorn occurrence
exists in the log, at byte 12365 — *before* the injection offset, so the
gate's post-offset `IndexOf` could never match. The fresh prompt did land
(`initramfsveridian> ` @14387, contiguous substring). Guest alive at kill
(AI-DAEMON telemetry cs=20007 @120s). Same mux-wart family as the prompt
bisection fixed gate-side in `3a42bd3` — one layer deeper (the
expected-response literal rather than the prompt). **Zero** recv-stale
analogue lines, zero faults in run03 — this is NOT the recv-residue class.
Residual default-profile flake budget after both fixes: ~1/20
gate-observability + ~1/20 silent spawn-exit (postfix2 run03, still
unreproduced this batch — 0/10 here).

## Batch B — storage row (lane06 `storage` = storage-d1), `-Smp 1 -ScriptedShell`, N=10

`kernel/logs/lane06/determinism/residual-storage-N10/` (driver:
`tools/ci-boot-determinism-storage.ps1`; log:
`harness-residual-storage-N10.log`).
**storage-d2 does not exist on this branch** (`kernel/Cargo.toml` exposes
`storage-d1` only; the d2/d3 vfs_server chain is integration-side) — this is
the lane06-tree analogue. Scratch VRD1FS image built by
`tools/build_d1_disk.py` (sha256 `5863086a…`, matching lane08's recipe).

**0/10 PASS — but two distinct signature classes, cleanly separated:**

| run | verdict | exit | signature class | first anomaly marker |
|-----|---------|------|-----------------|----------------------|
| 01 | FAIL | 3 | **spawn-window #PF RIP=0 (deterministic)** | `[#PF DEBUG] addr=0x0 RIP=0x0 CS=0x8 err=0x10 RSP=0xffffffff8098af80` L225, right after `tcb-child idx=8` (vision_agent) |
| 02 | FAIL | 3 | same — near-byte-identical serial (± LAPIC tick count, timer interleave) | identical L225/L268 |
| 03 | FAIL | 3 | same | identical L225/L268 |
| **04** | **FAIL** | 1 | **recv-stale residue at registry rx=6 (DURABLE, zeroed frame)** → vision skipped → shell OK → response tear at step 2 | `SYS_CALL: stale receiver frame rx=6 rax=0x0 rip=0x0 rsp=0x0` L225 (×5: L225,226,230,231,245) |
| 05 | FAIL | 3 | spawn-window #PF RIP=0 (identical L225) | as run01 |
| **06** | **FAIL** | 3 | **recv-stale residue rx=6 ×5** (L225,226,227,231,245) → vision skipped → **later** #PF RIP=0 at the `run hello` exec-spawn/ioport window (L442, RSP=0xffffffff80a0af80 — different stack) | `stale receiver frame rx=6 rax=0x0…` L225 |
| 07–10 | FAIL | 3 | spawn-window #PF RIP=0 (identical L225) | as run01 |

### The two classes, pinned

**Class S1 — spawn-window null-RIP kernel #PF (8/10).**
`[SCHED] Created managed user thread "tcb-child" idx=8` (vision_agent) →
`[#PF] addr=0x0 RIP=0x0 err=0x10 (I-FETCH, supervisor)` → `[FATAL]` → exit 3.
Identical RSP `0xffffffff8098af80` and serial line numbers across all 8
runs (crashes are byte-near-identical; only LAPIC calibration + dump word
differ). Ring-0 I-fetch at 0 = thread dispatched with a zeroed entry frame
— milestone Finding-1, confirmed **still live on lane06's tree** and now
measured at ~8/10 on this row (not a flake — near-deterministic).

**Class S2 — recv-queue stale-pop residue, durable zeroed frame (2/10).**
`[SYSCALL] SYS_CALL: stale receiver frame rx=6 rax=0x0 rip=0x0 rsp=0x0`
— five pops of the SAME slot (idx 6 = registry's BlockedOnReceive waiter),
frame reads **rax=rip=rsp=0**. In L04-DIAG terms this is exactly
`r=3` (frame-decode) on a repeated same-idx pop → **durable residue**, not
transient. User-visible consequence: `[INIT] agent vision_agent skipped:
registry lookup failed` — init's OP_LOOKUP never got a reply because the
popped registry waiter's resume frame was dead. Registry recovered later
(`[registry-srv] online`, `[init-tx] Registry lookup OK` ~L384-389).

**run04** then survived to the interactive shell (vision spawn skipped →
the S1 crash window never ran) and failed only on the same
gate-observability tear as default run03 (`veridian> ech`/`o hi`/`hi`
fragments all present — response torn by `[init-tx]` spew; guest alive at
120s, telemetry cs=30017).

**run06** is the money run for the orchestrator: residue popped (vision
skipped), guest ran on — then the S1-class #PF fired **anyway** at the
next spawn window (`[exec] run 'hello': spawned tid=41` + init-ioport's
second GP test, idx≈18 region, different RSP `…a0af80`). The residue is
not a precursor of the crash; the crash follows the *spawn/dispatch*
boundary, and skipping vision just moves the window to the next spawn.

### Cross-class reading (for lane04 RCA)

The lane06-tree evidence is consistent with **one defect, two victims**:
a thread's saved/dispatch frame is read as zeros. When the victim is a
BlockedOnReceive waiter that SYS_CALL revalidates, we see the caught
`stale receiver frame … rax=0 rip=0 rsp=0` (S2 — lane04's recv-queue
residue). When the victim is a thread at its first dispatch after spawn,
the same zeroed frame is *executed* → RIP=0 I-fetch #PF (S1). Whether
lane04's fix lands the residual rate is directly measurable here: if the
fix is right, expect **(a)** rx=6 stale pops → 0 on this row and
**(b)** the 8/10 vision-spawn #PF to collapse — run it against this same
N=10 storage batch (the row reproduces S1 in ~10 s/run, far cheaper than
the default row's ~1/15).

### Correlation with L04-DIAG (what integration runs should see)

- lane06 pre-merge analogue verified present and same-shaped:
  `stale receiver frame rx=6 rax=0x0 rip=0x0 rsp=0x0` ≡
  `[L04-DIAG] … r=3 … fr(rax=0 rsi=0 rip=0)` on repeated same-idx pops.
- Prediction for post-merge integration runs: failed boots should show
  `[L04-DIAG] pop#k … idx=<registry> r=3 fr(rax=0 rsi=0 rip=0)` clusters;
  pops repeating at the same idx with the same zeroed frame = durable
  residue (lane04's bug), a single pop then live frame = transient.
- The spawn-window #PF RIP=0 has **no** L04-DIAG line (victim isn't a
  popped receiver) — correlation signal is co-occurrence, not shared print.

## Artifacts

| artifact | path |
|---|---|
| default batch | `kernel/logs/lane06/determinism/residual-premerge-N10/` (runNN\ + determinism-report.md + determinism-summary.json) |
| storage batch | `kernel/logs/lane06/determinism/residual-storage-N10/` (runNN\ + storage-d1.scratch.img) |
| run03 tear serial | `residual-premerge-N10/run03/boot-smoke.serial.log` (torn response ~L255-281) |
| residue serial | `residual-storage-N10/run04/boot-smoke.serial.log` (L225-245); `run06` same + later #PF L442 |
| deterministic #PF serial | `residual-storage-N10/run01/boot-smoke.serial.log` L218-268 |
| storage batch driver | `tools/ci-boot-determinism-storage.ps1` (new; stock harness unchanged — see note) |
| harness transcripts | `harness-residual-premerge-N10.log`, `harness-residual-storage-N10.log` |

**Tooling note:** the stock `ci-boot-determinism.ps1` -GateProfile patch was
reverted by an external sync mid-session (file tools and spawned processes
see different views of the file); the storage batch therefore runs through
`ci-boot-determinism-storage.ps1`, which reuses the identical per-run
discipline and emits the same runNN layout. `tools/ci-boot-determinism.ps1`
is byte-identical to HEAD — no gate-script changes are left pending.
