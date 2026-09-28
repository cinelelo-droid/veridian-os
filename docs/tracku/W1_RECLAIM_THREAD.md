# W1-RECLAIM-THREAD — G-19-1 / R-20-1

The deferred kernel-mechanism leg of the Phase-19 external audit:
`AUDIT-REPORT-ARCH-1` named reclaim of hardware-bodied objects running
on syscall paths with IF=1 a context violation; `KERNEL_INVARIANTS.md`
CAP-002's lacuna row deferred it; `RING0_ROADMAP.md` Phase-19/20 ruled
it R-20-1, owner `iommu-program`:

> "Drain points in caller context keep claim + enqueue only; the
> reclaim thread performs the unlocked body and the later revalidation
> pass re-observes completion generation-exactly." (R-20-1)

This lane implements exactly that ruling over the existing
slot-keyed deferred-reclaim machinery — extended, not replaced.

## The mechanism

**New scheduled context.** `spawn_reclaim_thread` runs in `kmain`
immediately before `sched::scheduler::start()` (kernel/src/main.rs) —
no door can fire before the publish, because the first syscall exists
only after scheduling starts. `create_kernel_thread`
(kernel/src/sched/scheduler.rs) mints an ordinary TCB: own 128 KiB
kernel stack, `Context::new_kernel_thread` first frame `ret`s into
`reclaim_thread_main`, kernel PML4 + generation like the idle threads
(the A3 note: a kernel-context switch must reload CR3 to the kernel
root, never inherit a user VSpace), pinned to the BSP queue,
priority 128.

**`BlockedOnReclaim` (ThreadState = 9)** — kernel-internal parked
state, published nowhere outside `unblock_thread`. It joins the wake
group in `unblock_thread` (→ Ready + replenish + push), the
pre-block-window refusal arm in `suspend`, the proceed arm in
`delete`, and the no-migration arm in `migrate` — exhaustiveness
verified across every `ThreadState` match in scheduler.rs.

**Lost-wakeup-free park.** `block_current_unless(&RECLAIM_WAKEUP,
BlockedOnReclaim)` consults the flag inside the same
`CORE_QUEUES`+`THREADS` hold that publishes the blocked mark
(`block_current` refactored to `block_current_inner(state, flag)` — the
existing entry point is unchanged behavior). The producer stores the
flag then calls `unblock_thread`; a signal landing between the
thread's last round and its park can never be lost. The thread loop
clears the flag at round top — an over-signalled round is a bounded
re-scan, never a wedge.

**First-entry duties** in `reclaim_thread_main`
(kernel/src/cap/space.rs): `clear_last_switched_out()` (trampoline
parity — a thread parked at first switch needs the post-save
bookkeeping done), then `sti`: `switch_to` inherits the switcher's
RFLAGS (F-22-12) and every syscall context runs IF=0, so the thread
drops to IF=1 itself. Serial markers: `[RECLAIM] spawned kernel
reclaim thread idx=N` (spawn) and `[RECLAIM] thread online (IF=1,
non-IRQ)` (first schedule).

## The split (the audit's fix)

```
door (syscall ctx)                    reclaim thread (IF=1, non-IRQ)
─────────────────                     ─────────────────────────────
drain_pending_reclaim_via_thread
 ├─ !spawned → drain_pending_reclaim   loop:
 │   (legacy inline — R-20-1           │  RECLAIM_WAKEUP.clear
 │   carve-out; host path)             │  reclaim_thread_round:
 ├─ CAP_SPACE.claim_reclaim_batch()    │   pop RECLAIM_WORK
 │   batch pop under queue hold        │   (b) quiesce UNLOCKED
 │   per-entry claim_drain_entry       │       (milestone verdict
 │   stale→Drop / retain→re-enqueue    │        consumed, else the
 │   in-hold (E9 verbatim)             │        pure software body)
 └─ hand_claims_to_thread (bare)       │   (c) complete_drain_entry
     push (handle, claim)              │       under CAP_SPACE —
     flag + unblock                    │       revalidate generation-
                                        │       exactly, free
                                        │   bounded REV-03 orphan
                                        │   tail (NEW-3 epoch CAS)
                                        └  block_current_unless(...)
```

Claim → release → quiesce → revalidate → free is preserved verbatim:
the claim is the caller half (ruling text); the body and the
revalidation pass are the thread half.

## What did NOT move (pin-locked)

`drain_pending_reclaim`, `claim_drain_entry`, `complete_drain_entry`,
`kernel_quiesce_dma_domain_unlocked`, `quiesce_attached_hardware_leg`
are byte-identical — the r19_*/r21_2/r35_2/r35_5/r36_6/p37_rev pin
surfaces (structural drain-order pins, the DQ-35-2(a) claim-side
hardware leg, the no-CAP_SPACE body pin, the door-order pins) stay
green unchanged. The milestone arm's hardware leg remains at claim
under CAP_SPACE — its pinned, ratified placement (CAP_SPACE →
SMOKE_MANAGER order); this lane's violation class is the body +
revalidate + free + sweep running on the door path, and that is what
moved to the thread.

## Lock-order closure (R0.10)

`RECLAIM_WORK` is a `Mutex<heapless::Vec<(ObjectHandle, DmaDomainClaim),
MAX_DMA_DOMAINS>>` acquired ONLY with an empty hold-stack (the hand-off
runs after the claim pass's CAP_SPACE drop; the round pops bare). It
is therefore never an acquired side of any edge — zero additions to
the 61-verified-edge order. `purge_pending_reclaim` deliberately does
NOT scrub it: that purge runs under CAP_SPACE on the free paths, so
touching the work queue there would mint a CAP_SPACE → RECLAIM_WORK
edge — and it is unnecessary, since the body's quiesce mutates only
the snapshot and `complete_drain_entry` re-checks `slot_matches_handle`
generation-exactly before freeing, so a freed or recycled slot's work
entry drops harmlessly when the thread pops it.
Host proof: `no_new_lock_edge_and_no_rank_violation` arms the order
monitor across a real door+round and asserts zero rank violations and
zero `* -> RECLAIM_WORK` edges.

Bound: queue capacity == `MAX_DMA_DOMAINS` == claim capacity — every
queued entry still holds its `CLAIMED_RECLAIM` slot, so the work queue
can never be full while a fresh claim arrives and neither push can
fail. The defensive arm on a violated bound releases the claim instead:
`unclaim_reclaim` drops the claimed-set entry and arms the orphan
sweep, which re-drives the slot generically. It does not re-enqueue —
an in-place re-enqueue of a claimed handle would hit the claimed-set
dedup (`AlreadyQueued`) and strand.

## Bounded-poll semantics

Unchanged by construction: the batch pop bounds each claim pass to
work already enqueued; a complete's re-enqueue returns to
PENDING_RECLAIM and waits for the NEXT door — the thread never spins
on retained work; the orphan tail keeps the invocation-bounded
`REGISTRY_SLOTS_TOTAL` cap and NEW-3's epoch-conditional clear.

## Evidence

host-model (the floor — `kernel/tests/r01a-host/src/r_w1_reclaim_thread.rs`,
8 pins):

- `door_enqueues_not_executes_thread_drains` — the core proof: door
  returns with the domain still live, `RECLAIM_WORK`=1, wakeup flag +
  signal count raised; `reclaim_thread_round_for_test` then frees it.
- `retained_entries_reenqueue_at_claim_and_skip_the_thread` —
  Quarantined-unconfirmed re-enqueues in-hold; empty hand-off never
  signals.
- `failed_body_reenqueues_outside_the_thread_round` — attached-device
  body fails fail-closed; complete re-enqueues to PENDING for the next
  door, no in-thread spin.
- `stale_generation_drops_at_claim_not_on_the_thread` — §3.11/7 drop
  happens on the caller side.
- `pre_spawn_doors_drain_inline` — the R-20-1 carve-out keeps the
  byte-identical inline drain pre-spawn.
- `no_new_lock_edge_and_no_rank_violation` — armed order monitor over
  the door+round path.
- `door_and_thread_split_on_source` — source-shape pins: door order
  spawned?→claim→hand, claim pass contains no body/complete, round
  order pop→verdict→quiesce→complete→tail, thread entry duties, both
  doors on `drain_pending_reclaim_via_thread`, spawn before
  `sched::scheduler::start()`, `BlockedOnReclaim=9`.
- `evidence_and_bookkeeping` — ledger/lib.rs/sidecar/doc grammar.

Gates: host suite, `tools/check-abi-freeze.sh`, `cargo check
-p veridian-kernel --target x86_64-unknown-none` under `""` / `virtio`
/ `bringup-self-tests` / `iommu-program`. Verbatim commands + tails:
`kernel/logs/solo-integration/w1-reclaim-thread.cmd.txt`.

TCG leg: the spawn/online markers print on the boot serial —
`tools/check-boot-smoke.sh` class evidence if the runner can be
executed in-environment; otherwise authored run-ready, parked.
