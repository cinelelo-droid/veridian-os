# pm-failure-domain — who watches pm (Track U residual closure)

Closes the residual `PM-DOMAIN.md`'s failure-domain section names:
pm's entry thread IS the spawn door, so a panic post-registration
(`[PM] PANIC` → `halt()`) leaves an extant-but-unserved endpoint and
every `ipc_call` into the door wedges forever — with no reaper, no
watcher, and a registry lease that never falls. This lane lands the
smallest honest mechanism the existing primitives admit, and bounds
the rest.

## The option survey

- **A — a watchdog in init.** init already holds pm's bound-TCB cap
  (init-root slot 1060, the spawn-time resident) and its idle thread
  has nothing else to do. ADR-0013's `SYS_TCB_EXIT_STATUS` is a
  cap-gated, pop-on-read status record — init is the rightful
  consumer by construction. Detection needs no wire change.
- **B — a door supervisor inside pm** (marshal thread separated from
  state). Rejected: a panic in `no_std` is process-wide, not
  per-thread — `panic_handler` halts the domain regardless of which
  thread faulted, so splitting marshalling from state does not move
  the wedge. Making the door survive its own faults needs a second
  *domain* (separate vspace/cspace), i.e. a new spawn surface
  watching itself — strictly heavier than A and it just relocates
  the question to "who watches the supervisor".
- **C — document-and-bound.** Partially right: detection IS in-band
  (A's machinery), so "no mechanism" overstates. The true residual
  bound is narrower — see Residuals.

Landed: **A, bounded**. init watches; on a terminal pm record it
deletes pm's thread (the death-proof the registry's janitor arm
needs — retried once per yield while the refusal stays transient;
a presence-proven permanent refusal — pm already erased by a
foreign eraser or committed to the reaper — takes the same
already-deleted handling) and reports the tid via `OP_NOTIFY_EXIT`;
the `pm` row tombstones and every later LOOKUP answers NOT_FOUND.
No respawn — justified below.

## The mechanism

`init/src/pm_delegation.rs` gains the watch; `init/src/main.rs`'s
terminal loop calls `pm_delegation::watch_pm()` (the former bare
`loop { yield_now(); }` — same spin, one status poll per pass).

1. **DETECT.** `tcb_exit_status(PM_TCB_SLOT)` — MAX while pm lives.
   pm's panic path is covered end-to-end: `halt()`'s ring-3 `hlt`
   #GPs (user RFLAGS carry IOPL=0) into `park_faulted`, which parks
   the thread on `Faulted` and stamps `EXIT_CLASS_FAULTED<<32 |
   vector | err<<8`. Kernel kills and teardowns stamp `KILLED`; a
   `SYS_PROCESS_EXIT` stamps `EXITED`. The watch treats every
   terminal record alike.
2. **PROVE.** `tcb_delete(PM_TCB_SLOT)`. This is load-bearing, not
   cosmetic: a Faulted-parked thread stays *bound*, so the
   registry's janitor probe (`tcb_bind_thread` — fails iff the tid
   has no live thread) reads pm's tid as LIVE and refuses the
   tombstone `LEASE_OWNER_LIVE`. The leases are NOT self-cleaning on
   a faulted death — verified in `registry/src/main.rs`'s NOTIFY arm;
   erasing the thread is what makes the death provable. The delete
   also reclaims pm's vspace (a VSpace dies with its last bound
   thread — DQ-28-4) *best-effort*: `destroy_vspace` can refuse and
   retain (it logs "retained"); the call is correct because pm is
   verified single-threaded — its entry thread is the last binder.
   The delete itself is a failable door: `SYS_TCB_DELETE`
   fail-closes while the target holds a core switch slot, is mid
   switch-out, is migrating, is inside a vCPU run, or has a
   committed pending exit — and `park_faulted` stamps the record
   *before* the park's own switch completes, so under SMP a
   remote-core poll can reach the delete inside that transient
   window. The watch therefore re-polls the delete once per yield
   until it lands (the yield gives the parked thread's core the
   time to finish its save); a refusal prints distinctly and only a
   confirmed delete fires the notify and the handled marker.
   Refusals are classified, not retried blind (R-PFD-R1-1 fix): the
   wire carries only 0/MAX — the refusal reason survives only on
   the kernel-side `[SYSCALL]` line — so the watch re-asks the
   bound probe's question by TID instead. `spawn_pm` mints a
   scratch TCB at init-root slot 1063 (`PM_PROBE_TCB_SLOT`, the
   first free slot of the vacated door band past
   `PM_PACK_SCRATCH_SLOT`) and arms it by binding to the live
   `pm_tid`; on each refusal the watch calls
   `tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)`. A live pm binds —
   the refusal was a transient gate (the list above) and the delete
   is re-polled next yield. A refused probe means pm's tid is gone
   or reaper-bound. But a bare probe refusal cannot tell a
   committed teardown from a foreign deleter's `dying` mark
   mid-flight — the mark spans the deleter's lock-free
   mark→purge→capture→gate stretch, which no yield count can bound
   (R-PFD-R2-1: two refusals inside one mark→fail→restore window
   would false-latch PERMANENT on a live pm). So the refused probe
   is split on PRESENCE: `SYS_TCB_FAULT_GET_SNAPSHOT` on the
   slot-1060 cap resolves pm's recorded (idx, gen) only while that
   incarnation still occupies its slot. A resolve means the mark is
   in flight — TRANSIENT-MARK, re-poll (the window's own bound
   closes the classification: a restore rebinds the probe, a commit
   dead-binds the cap). A refuse means the erase already committed
   — the sweep dead-bound slot 1060 (`unbind_all_tcb_objects_bound_to`
   sweeps EVERY cap bound to pm's (idx, gen)) — or pm is present
   only as the snapshot-less committed EXITED record, the reaper's
   own irrevocable lifecycle. Either way PERMANENT, presence-proven:
   the watch takes the already-deleted path — the foreign teardown
   already did the death-proof the delete exists for: `PM_DELETED`,
   the notify, the handled marker. A never-armed probe keeps the bounded
   blind-retry posture. The oracle is presence∧snapshot-bearing, not
   pure presence: a hypothetical resident-but-snapshot-less record in
   a *revocable* class would refuse identically to an erased one —
   honest today because the only such class is irrevocable committed
   EXITED. Every refusal print carries its class and a monotonic
   count; printing stops at `PM_REFUSAL_PRINT_BUDGET` (8) — the
   shared `delete_refusals` counter makes the cut a single global
   first-crossing (stricter than per-class), with one suppression
   marker — no class can flood the UART. The truly
   clean mechanism — a refusal reason on the wire, or
   `SYS_TCB_DELETE` treating an already-erased bound thread
   (dead-breadcrumb) as idempotent success — is a §13-adjacent
   door-semantics amendment, documented here and deliberately not
   taken without orchestrator sign-off.
3. **UNWEDGE.** `OP_NOTIFY_EXIT` on init's own badge-0 registry
   endpoint cap (`CPTR_REGISTRY_ENDPOINT`), deadline-armed at the
   door's own bound — 400 ms per blocking leg (r15 is re-armed at
   each blocking point inside SYS_CALL, so a wedging registry costs
   ~800 ms worst per fire, not one 400 ms) — a dead registry must
   not wedge the watch. The registry re-proves death itself (the
   hint is never trusted) and tombstones every row owned by pm's
   tid — `pm` included. Subsequent LOOKUPs take the clean refusal
   pm's fail-fast posture always promised. The notify is
   belt-and-suspenders, not load-bearing: `lookup`'s per-hit consult
   re-probes the owner and tombstones a dead-owner row in place, so
   even a notify lost to its deadline leaves the next `pm` LOOKUP
   self-tombstoning — the notify's real value is prompt teardown
   (tombstone + deposit revoke of *all* pm-owned rows without
   consult traffic).
4. **Twice-latched.** `PM_LOST` latches the death report;
   `PM_DELETED` latches only after the delete lands or a permanent
   refusal is presence-proven, and only then do the notify and the
   handled marker fire. Afterwards the loop idles exactly as
   before. `PM_TID == 0` (pm never spawned) keeps the watch inert.
   Boundary: a terminal record is not irrevocable —
   `SYS_TCB_FAULT_REPLY` can take a `Faulted` thread back to
   `Ready`, so the latch assumes death-is-permanent; unreachable
   today because init holds pm's only TCB cap (slot 1060) and never
   fault-replies.

Ordering note: the watch runs only after `signal_bootcheck_ready()`
— the boot ordering (spawn → provision → sentinel → gauntlet) is
unchanged.

## Why no respawn (the honest bound)

- pm's live state — the proc census, pool bands, bound client
  epochs, in-flight ARG stages — is in pm's address space and dies
  with it. A fresh pm's delegation pack carries only boot seeds;
  it would serve a census for a fleet it never spawned.
- Making that census honest would require deleting pm's root CNode
  (init's cap at 1059), which cascade-deletes every door-spawned
  program's band TCB/CNode caps held inside — a silent fleet kill,
  worse than the wedge it replaces.
- Who watches the respawner resolves trivially: init is the
  bootstrap authority; its own death is silent and unrecoverable —
  a faulted init thread parks `Faulted` like any domain thread, the
  machine keeps running, and nothing reports it (the kernel spawns
  no init-reaper). One watch rung, no tower.

So the failure is made *loud* (`[init] PM LOST class=… code=0x…`
on the serial log) and the name made *honest* (NOT_FOUND), while
everything pm already spawned keeps running — its caps are in its
own roots, not pm's.

## Residuals (documented, not fixed)

- **In-flight callers stay blocked.** A client already parked in a
  rendezvous send toward pm's door endpoint never wakes — the
  endpoint object lives while client-held mints of it exist, and no
  in-band retract exists. Mitigation is caller-side (deadline-armed
  calls); shell-side changes are out of scope.
- **A live-locked pm is invisible.** The status channel records only
  terminal transitions; a pm spinning forever without faulting is
  indistinguishable from a live one. A heartbeat or deadline'd door
  probe would detect it — that is a wire change (§13 amendment),
  reported here and deliberately not taken.
- **pm's orphaned objects.** pm's root CNode (door endpoint, pack
  frames, pool band caps) is intentionally retained — deleting it
  kills the fleet — so those objects sit unreachable-but-alive until
  reboot. Same class as the pack's documented retention (N-PM-6).
- **The panic-string audit is unchanged**: pm's `[PM] PANIC` marker
  still prints before the watch's `[init] PM LOST` — serial evidence
  carries both.

## Failure-domain census (what the pins bind)

| pm terminal state | watch sees | watch does |
|---|---|---|
| panic / ring-3 fault | FAULTED record | marker → TCB_DELETE (retried per yield while the refusal stays a transient gate — the only refusal class FAULTED can raise today) → NOTIFY_EXIT → tombstone |
| kernel teardown / kill | KILLED record | marker → TCB_DELETE refuses permanently (the erase already ran in-stamp; the binding sweep dead-bound slot 1060) → presence-proven already-deleted path → NOTIFY_EXIT → tombstone (the foreign eraser owns the death-proof) |
| clean exit | EXITED record | marker → TCB_DELETE refuses permanently (the committed exit is the reaper's own lifecycle; its exempt erase dead-binds the cap — and even pre-erase the snapshot-less record is presence-proven permanent) → presence-proven already-deleted path → NOTIFY_EXIT → tombstone (unreachable today — no pm-side `process_exit` call site) |
| parked pre-serve (`park()`) | none — thread live | nothing (never registered; lookups already clean) |
| live-lock in `serve` | none — undetectable | nothing (§13-class residual) |
| never spawned | n/a | watch inert (`PM_TID == 0`) |
