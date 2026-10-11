# AUDIT_INTX_LATEMASK -- post-reap caller-side INTx mask window (w25-intx-latemask-records)

**Status:** RECORDS-ONLY mint of an orchestrator-verified candidate. Zero
production edits. The candidate dossier (`INTX_LATE_MASK_REACH_DEDUP.md`,
source SHA `42d94b9db`) was NOT trusted: every mask surface, every guard
claim, and every dedup row was re-derived at the pin's fork.

**Source SHA (fork):** `df9d1096319cfc7ffc7aa3a05033d7133fa36784`
(`origin/wave1-integration` tip at lane start; the `42d94b9db` pin the
dossier froze is an ancestor -- all nine surfaces and all guard claims
re-verified byte-stable at the fork).
**Finding minted:** F-IRQ-11 (m) -- OPEN, fix lane pending.
**Model evidence:** `kernel/logs/w25-intx-latemask-records/intx_late_mask_model.rs`
-- MANUAL source-linked transcription of the leaf control flows (NOT
mechanically extracted, NOT native-executed source), `rustc -O` exit 0 ->
`model.log` (re-run verbatim at this fork).

## 1. The window

`reap_dead_bound_interrupts()` (abi.rs:1505) evicts dead-authority bindings
inside IRQ-atomic `BOUND_INTERRUPTS` holds and **returns the freed line
numbers to the caller**, whose mask loop runs **outside CAP and outside
BOUND**:

```
reap (evict A on line L, in-hold)  ->  caller mask leg (no hold)
        ^------- scheduling gap -------^
   rebind B on L (programmed masked)  ->  SYS_IRQ_ACK unmask(L)  ->  stale mask lands on B
```

Between `reap` returning and each `ioapic::mask(dead_irq)`, the caller holds
nothing. If a second actor rebinds the freed line
(`configure_irq_shaped(..., masked=true, ...)`, mod.rs:5134 inside the
SYS_INTERRUPT_BIND CAP+BOUND hold) and acks it (`ioapic::unmask`,
mod.rs:6837) before the stale mask arrives, the live re-minted binding's
line is masked -- **silent delivery loss until the next successful ACK**.
Without the ACK step the stray mask is benign (bind leaves the line masked
anyway); the harm requires the 4-step evict->rebind->ACK->mask order.

## 2. IF contract and CPU/context table (re-derived at fork)

**Doors run at IF=0.** `IA32_FMASK = 0x47700` masks IF at SYSCALL entry
(arch/x86_64/syscall.rs:130, bit 9), and the only `sti` in the kernel is
the `was_enabled`-guarded restore inside `without_interrupts`
(interrupts.rs:1062-1076) -- nothing re-enables interrupts inside a door
(F-22-12 invariant, syscall.rs:234 comment). So on the CPU executing a
door, the reap->mask gap **cannot be interrupted by IRQ or scheduler** --
the door's mask leg is atomic versus that CPU's own threads.

**AP boot is unconditional in the default build.** `init_interrupts()`
(arch/x86_64/mod.rs:296) calls `smp::boot_aps()` unconditionally, before
the BSP `sti`. Whenever a second core comes online, threads are
schedulable on it via the shared scheduler (`ap_idle_loop`,
sched/scheduler.rs:5821) -- no AP-userspace cfg is needed for cross-CPU
door execution.

**Preemptible IF=1 drain contexts (BSP-only reach, today):**
- `reclaim_thread_main` does `sti` (space.rs:1893) -- an ordinary
  `create_kernel_thread` (sched/scheduler.rs) on the BSP run queue,
  preempted by the timer: `timer_tick` -> `timer_tick_inner` -> reschedule
  -> `execute_switch`, with no CPL/ring gate on which threads may be
  switched out. The drain call sits at `reclaim_thread_round`
  space.rs:1829 (`crate::syscall::drain_pending_irq_deliveries()`).
- BSP idle loop drains then `hlt` at IF=1 (main.rs:2064-2068).
- AP idle loop drains at IF=1 (sched/scheduler.rs:5827).

| Mask surface (fork-verified) | Call context | Guard | Reach verdict |
|---|---|---|---|
| `idt.rs:233` `ioapic::mask(irq)` | ISR mask-on-arrival (level lines) | hardirq, IF=0 | out of class -- ISR-side (F-IRQ-6 covered the edge-loss half) |
| `abi.rs:1413` drain dead-notif leg `ioapic::mask(entry.irq)`, called from `dispatch_inner` (mod.rs:62, every syscall) | inside a door | IF=0 | **SMP-only**: CPU1 door BINDs+ACKs while CPU0's drain sits between its `if evicted` test and the mask |
| `abi.rs:1413` same leg, called from `reclaim_thread_round` (space.rs:1829) | reclaim kernel thread on BSP | IF=1, preemptible | **BSP single-CPU reachable today**: timer tick -> switch -> door BIND+ACK runs to completion -> resume -> stale mask |
| `abi.rs:1413` same leg, called from BSP idle loop (main.rs:2064) | idle context | IF=1, preemptible | **BSP single-CPU reachable today** |
| `abi.rs:1413` same leg, called from `ap_idle_loop` (scheduler.rs:5827) | AP idle | IF=1 | **SMP reachable** when second core online (default boot) |
| `abi.rs:1477` `unbind_irq_lines_for_claim` evicted loop `ioapic::mask(bound.irq)` | outside BOUND, **inside** the caller's CAP hold (`kill_claim_edges` space.rs:14015 <- `resolve_swept_claims` space.rs:13977 <- `&mut self` revoke/sweep bodies :13875/:17181/:17282) | CAP | **excluded** -- a competing BIND must take CAP; CAP-serialized |
| `mod.rs:3997` SYS_CNODE_REVOKE post-revoke loop `ioapic::mask(dead_irq)` | inside a door, post-revoke | IF=0 | **SMP-only** (second core runs BIND+ACK; no BSP preemption) |
| `mod.rs:5024` SYS_INTERRUPT_BIND pre-CAP reap loop `ioapic::mask(dead_irq)` | inside a door, pre-CAP | IF=0 | **SMP-only** |
| `mod.rs:8543` SYS_INTERRUPT_MSI_BIND "Reap BEFORE the CAP_SPACE hold" loop | inside a door | IF=0 | **SMP-only** |
| `mod.rs:8952` SYS_IRQ_CONTROL same | inside a door | IF=0 | **SMP-only** |
| `space.rs:5083` / `:5228` `configure_irq_shaped(..., masked, ...)` | `&mut self` inside CAP + BOUND holds | CAP+BOUND | not stale-mask -- programs the *new* binding masked / unwind restore |

**Net:** 9 literal mask surfaces (7 `ioapic::mask(` call sites + 2
`configure_irq_shaped` masked-program legs) -> 5 unscoped sites (4
door-caller loops + 1 drain leg), 1 CAP-serialized exclusion, 1 ISR
out-of-class, 2 in-hold program legs. Reach: the drain leg has a **real
single-CPU BSP path today** (reclaim/idle preemption -- thread-vs-thread,
no SMP claim needed); the 4 door loops are **SMP-only windows**, reachable
in the default build once a second core boots (`boot_aps` unconditional).
No door-side BSP preemption claim is made -- doors are IF=0 throughout.

## 3. Contra-trace (source-derived; abstract IOAPIC -- see model.log)

```
T1 (reclaim thread, BSP, IF=1):  drain sweep evicts dead A on irq9; evicted=[9]
   [timer tick -> preempted between the `if evicted` test and mask]
T2 (user thread, BSP, IF=0 door):  SYS_INTERRUPT_BIND binds B on irq9 (masked)
                                   SYS_IRQ_ACK consult->gate->ioapic::unmask(9)
T1 resumes:                      ioapic::mask(9)  ->  B's live line masked
```

SMP variant for the door legs: CPU0 door (CNODE_REVOKE etc.) evicts A and
sits in its post-reap mask gap while a CPU1 door runs BIND+ACK.

Model run (MANUAL transcription; scenario letters from
`intx_late_mask_model.rs`):

- **A** post-reap caller leg: masked[9]=**true** -- harm demonstrated.
- **B** control (mask before rebind): unmasked -- benign order.
- **C** drain dead-notif leg (`if evicted` + node/gen/msi predicate):
  masked -- the class2-r3 `if evicted` guard closes "mask without my
  evict" but NOT "evict->rebind->ack->my-mask".
- **D** claim-unbind leg inside CAP: unmasked -- CAP lease serializes the
  bind.
- **E** proposed shape model-only check (mask-if-still-unbound under the
  same IRQ-atomic consult): closes the window -- *modeled, not source
  proof*.

## 4. Dedup matrix (re-verified vs every IRQ/INTx/interrupt ledger row + non-ledger records)

| Record | Mechanism | Verdict vs this candidate |
|---|---|---|
| **F-IRQ-1** (MERGED) | `BOUND_INTERRUPTS` blocking take in hardirq vs IF=1 holds -> wedge | **distinct** -- lock discipline; this window exists *because* the heal's caller mask sits outside the IRQ-atomic hold |
| **F-IRQ-6** (MERGED) | ISR mask-on-arrival drops edges; singleton dedupe + ack-pending masks sharers | **closest neighbor, distinct**: ISR-side mask timing vs caller-side post-reap stale mask on a re-minted incarnation |
| F-IRQ-2/3/4/5/7/8/9/10 (MERGED) + F-IIRQ-REV-1/2/3 (MERGED) | IPI atomicity/quarantine, line-0/vector gates, serial-lock, level-shape store order | unrelated sites/effects |
| **F-EXPIRQ-REV-2/3/5** (code-tag family; not ledger rows) | dead `handler` edge evicts binding; drain-first reap ordering; RTE revert | the reap's own scope -- this candidate is what the *caller* does with the returned lines, not the reap's correctness |
| **F-EXP-REV-3 / EXP-REVOKE-CDT** (code tag at mod.rs:3997 caller) | post-revoke dead-binding reap | introduces the reap; the window is caller-side, not in the CDT sweep |
| **CLASS2 / class2-r3 (R-CLASS2-R2-1-1)** (`docs/reviews/REVIEW-CLASS2-R2.md` + abi.rs:1107+ comment family) | MSI sweep entries stale at evict time (pre-release `irte_owner_tag` still matching a re-minted route) -> `msi` added to the evict predicate + `if evicted` gate | **adjacent, different window**: class2 closes stale *entry identity at evict* (predicate evaluated inside the sweep hold) and the owner tag protects MSI deferred release *after* evict naturally. This candidate is the opposite side: a *correct* evict whose **post-return caller mask** lands on a later re-mint. The `if evicted` gate proves provenance of the evict, not freshness of the line at mask time -- the residual the class2 heal did not address |
| ORPHANED_MSI_ROUTES / drain_orphaned_msi_routes | deferred release of ISR-orphaned routes | MSI-only machinery; INTx unaffected |
| **F-IE-1** (MERGED) | idx-only unblock + `alloc_slot` not CAP-serialized -> stamp+wake on recycled incarnation | same *shape* (incarnation gap on a stale effect) but IPC-path, unrelated site |
| **F-CL-1** (MERGED) / zombie-cap records | dead-edge caps granting sticky authority | different (authority lifetime vs line mask) |
| **F-SD-6** (MERGED) | unwind `let _` discards on irq/msi revert legs | different (discard detection, not a TOCTOU window) |
| **F-SB2-2** (ACK consult-act; read-only plan phase -- NOT present in this tree: zero `F-SB2`/`SB2` hits repo-wide) | consult outside BOUND + act later -> ack on dead authority | **distinct** per the dossier's own description -- consult/act gap on the ACK side vs caller-side post-reap mask. The v3 lease (CAP->BOUND consult+act) does not cover the mask effect. Recorded honestly as a non-ledger row. |
| F-PCI-6 / F-SCHED-11 / F-TLB-* (MERGED) | out-of-table bind, reap-channel lock discipline, shootdown cells | unrelated |

**Net:** no existing row names the caller-side post-reap mask window on
INTx. Minted **F-IRQ-11** -- next free ID in the `F-IRQ-*` family
(F-IRQ-1..10 all MERGED; `F-IIRQ-REV-*` is the review-side family).

## 5. Closure shapes (recorded for evaluation, not decided/implemented)

- mask-if-still-unbound under the same IRQ-atomic `BOUND_INTERRUPTS`
  consult (re-check slot empty before masking; cheap, the hold is already
  IRQ-atomic-shaped);
- or move the mask inside the reap's own evict hold (registry+IOAPIC edge
  is already sanctioned at bind; would put `crate::arch` into abi's hot
  path -- the callers' comments cite host-harness mounting as the reason
  masking is caller-side);
- MSI unaffected by construction (no RTE; route release stays in-sweep).

## 6. Constraints and reachability honesty

- No syscall dispatch, SMP execution, TCG, or hardware exercised; the
  trace is a source-derived interleave of documented door bodies with
  IOAPIC substituted as state. The model is a MANUAL transcription of
  leaf control flow, not executed source. **ModelOnly** applies to the
  interleavings, not to the surface census or guard claims (both
  source-verified at the fork).
- BSP-only reach is asserted ONLY for the drain leg via
  reclaim-thread/BSP-idle IF=1 preemption (tick->reschedule->
  execute_switch, no CPL gate; the reclaim thread is an ordinary
  schedulable kernel thread). The 4 door-caller legs are asserted as
  **SMP-only windows** -- reachable in the default build once `boot_aps`
  onlines a second core, since the shared scheduler runs threads on APs;
  not claimed BSP-preemptible (doors are IF=0). **feature-real**: the
  door bodies, mask calls, and guard scopes are compiled code on every
  build; **hardware-unproven**: no MMIO/IOAPIC measurement was taken.
- Host pin passes are compile/source-truth evidence, not SMP or hardware
  proof.
- The proposed heal shape is modeled only; no claim it is sufficient or
  final.

## 7. Ledger row minted

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-IRQ-11 | m | post-reap caller-side `ioapic::mask` legs run OUTSIDE `CAP_SPACE` and OUTSIDE `BOUND_INTERRUPTS` on 5 unscoped sites (drain dead-notif leg abi.rs:1413 + door caller loops mod.rs:3997/:5024/:8543/:8952): evict->rebind->ACK-unmask lets the stale mask land on a live re-minted binding -- silent delivery loss until the next ACK; drain leg BSP-reachable today via IF=1 reclaim/idle preemption, the 4 door legs SMP-only | kernel/src/syscall/abi.rs:1413 + kernel/src/syscall/mod.rs:3997,5024,8543,8952 | fix lane pending | OPEN |
