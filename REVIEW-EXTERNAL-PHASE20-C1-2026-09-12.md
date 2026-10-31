# EXTERNAL RE-REVIEW — PHASE 20 / R0.9 CORRECTIVE CYCLE C1

**Date:** 2026-09-12
**Reviewer:** external (GLM-5.3 role) — read-only re-review; no implementation changes
**Subject:** corrective cycle landing the F-20-1..F-20-10 dispositions from
`AUDIT-EXTERNAL-PHASE20-2026-09-12.md` (commit `c3a9189d`, verdict HOLD).
**Accepted commit range under review:** `2f83a9bf..9e3061e3`
(seven corrective commits `7ff785ea`→`c64b6ae2` + docs `9e3061e3`).

## 0. Commit / tree confirmation

- Branch `hoplite/parion-f1e092d0` pulled before re-review (origin in sync;
  the `backup` remote is stale and irrelevant).
- HEAD confirmed: `9e3061e31de9c2b6ffebf90e112bd2c2fcb946b8`
  ("docs: phase 20.6 dispositions in the invariant ledger").
- Worktree clean at re-review start; this report is the only file added.
  No source files modified by the reviewer.

Commit sequence verified against the workorder:

| Commit | Phase | Findings |
|---|---|---|
| `7ff785ea` | 20.6a | F-20-2 |
| `54d1073d` | 20.6b | F-20-1 |
| `31abd46d` | 20.6c | F-20-3 + F-20-10 |
| `ac5b8db0` | 20.6d | F-20-4 + F-20-9 |
| `2494b61f` | 20.6e | F-20-5 |
| `740b8f1d` | 20.6f | F-20-6 + F-20-7 + F-20-8 |
| `c64b6ae2` | 20.6g | harness hygiene (audit §5) |
| `9e3061e3` | docs | invariant-ledger dispositions |

## 1. Executive verdict

**CONFORMANT WITH REQUIRED FOLLOW-UPS.**

All ten findings' primary defect mechanisms are closed in source. All five
HIGH findings (F-20-1..F-20-5) are fully closed with regression tests that
fail under the pre-cycle code. The MEDIUM/LOW findings (F-20-6..F-20-10) are
closed, with F-20-8 carrying one unclosed slice (see §4 / NF-C1-1): the IPC
cap deposit runs before the commit recheck and is not rolled back when the
peer expires in the deposit→commit window. That slice is an unclosed part
of the *original* F-20-8 (the audit's required follow-up named
"set_pending_ipc/deposit commit" explicitly), not a new defect; the primary
ghost-`pending_ipc` mechanism IS closed. It is a required follow-up before
any Kernel-1.0 claim on IPC-003 cap-transfer authority.

No new defects were introduced by the cycle (§5). All gates are green (§2).
The R0.9 invariants are now evidence-backed with the F-20-8 cap-transfer
caveat (§6).

## 2. Gates run (re-verified by the reviewer)

Invocation: `RUST_MIN_STACK=8388608 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml …` from a neutral directory (the root
`.cargo/config.toml` build-std breaks host targets; the 8 MiB stack is
required for the ~1.9 MiB `CapabilitySpace` fixtures).

| Gate | Result | Notes |
|---|---|---|
| `r01a-host` suite, **serial** (`--test-threads=1`) | 1183 passed / 0 failed / 19 ignored | authoritative; +17 over the pre-cycle 1166 (the new F-20 tests) |
| `r01a-host` suite, **parallel** (default threads) | 1183 passed / 0 failed / 19 ignored | the 20.6g hygiene fix (single `HARNESS_TEST_LOCK` + phys-keyed `TABLE_POOL`) makes the parallel signal usable — the pre-cycle 13 r19_* failures are gone |
| doctests | 19 passed / 0 failed | authoritative |
| `abi_gates` | 5/5 pass | twin equality + typed-error uniqueness (covers A-20-1) |
| `r06_iommu_b1` | 19/19 pass | DMA-domain surface unchanged by the cycle |
| `r19_*` | 89/89 pass | cap/reclaim/untyped/identity/rights/vspace |
| `r20_*` | 21/21 pass | `r20_c2n1` + `r20_f20_2/4/5/6/7` |

The in-kernel bringup self-tests (`[F201]`, `[F208]`, `[F209]`) are TCG
`-smp 2` runtime evidence recorded by the implementer in
`kernel/logs/r20-6b`, `r20-6d`, `r20-6f`; the reviewer verified the
self-test bodies in source (`sched/mod.rs`, `mm/vmm.rs`) and the gate
commands in `kernel/logs/solo-integration/r20-6*.cmd.txt`. These
interleavings are not forceable in the host model (no real second CPU),
so the host tests + the self-tests are joint evidence.

## 3. Per-finding closure matrix

### F-20-1 — Stale `TimerEvent` ghost-enqueue (HIGH, SCHED-002) — CLOSED

- **Mechanism closed.** `drain_expired_timer_events` (extracted from
  `timer_tick`, `scheduler.rs`) now gates `push_ready_back_inner` on
  `is_ipc_timeout` — only an event that actually transitioned the thread
  `BlockedOnSend/BlockedOnReceive → Ready` re-arms the queue. A stale event
  (IPC delivered before deadline) names a Running/migrated/dead thread and
  is drained with no push.
- **Steal filter.** `handle_pull_task_ipi` candidate scan now requires
  `state == Ready && !is_migrating && affinity` (`scheduler.rs:3655+`) — a
  ghost entry can no longer be pulled across CPUs.
- **Test fails under old code.** `test_ipc_timeout_stale_event`
  (`sched/mod.rs`) asserts `ready_count` unchanged on a stale event
  (Scenario A) and `+1` on a real timeout (Scenario B). Pre-fix the
  unconditional push would raise `ready_count` in Scenario A → assertion
  failure. `[F201]` TCG `-smp 2` marker PASS.
- **Verdict: CLOSED.** SCHED-002 (and the SCHED-001-adjacent steal path)
  now evidence-backed.

### F-20-2 — Bare-`u64` cspace-root escape (HIGH, CAP-001/002/003) — CLOSED

- **Mechanism closed.** Every capability-bearing internal entry point
  (`retype_into_slot`, `bind_virtio_to_cnode_slot`,
  `bind_vm_authority_to_cnode_slot`, `vm_create`, `vcpu_create`,
  `vm_derive_gmem`, `gmem_map/unmap`, `vm_inject_interrupt`,
  `vm_set_msr/io_intercept`, `vcpu_run_prepare/pause`, `dma_domain_*`,
  `caller_has_tcb_write_cap_for_vspace`) now takes `ObjectHandle` and gates
  with `slot_matches_handle(CapType::CNode, root)` as the first statement
  inside the `CAP_SPACE` hold. `retype_into_slot` gates root AND source
  Untyped. The retained-cap IPC fastpaths use the new
  `lookup_slot_cap_gated` (gates then walks). Ownership stamps
  (`FrameObject.owner_cspace_root`, `FrameMapping.mapper_cspace_root`,
  `VSpaceRecord`) store `ObjectHandle`; `frame_owner_cspace_root` returns
  `ObjectHandle`; `caller_can_use_vspace`/`decode_vspace_root_for_caller`
  take `ObjectHandle`. The pub free wrappers (`lookup_cap`,
  `copy_cap_to_cnode_slot`, `mint_cap_to_cnode_slot`,
  `resolve_ipc_send_caps`) gate with `cap_usable(root)`.
- **Escape sweep (reviewer-performed).** `mod.rs` no longer passes a bare
  root id to any internal method — every `current_cspace_root()` site
  yields `root.object_handle()`. The remaining `root_cnode_id: u64`
  parameters in `space.rs` are internal helpers (`resolve_dest_cnode`,
  `copy_cap_to_cnode_slot`, `mint_cap_to_cnode_slot`, `insert_cap_slot`,
  `lookup_vm_authority`, …) reached ONLY from the gated entry points under
  the same `CAP_SPACE` hold; the top-of-hold gate proves the root live and
  the hold prevents concurrent teardown, so the downstream bare id is safe
  for the duration. No arm resolves a cspace root or source untyped by bare
  id under the hold without a prior gate.
- **Residual (non-blocking, out of F-20-2 scope).**
  `process_exit_shared_sibling_gate` (`space.rs:5598`) compares
  `tcb.cspace_root.object_ref == own_cspace` by bare id. This is a
  fail-closed sibling-detection comparison (refuses exit on match), not a
  capability walk/install; a recycled-id mismatch can only refuse exit
  (safe) or let a sharing sibling's cspace be destroyed fail-closed for
  that sibling. It is not the capability-authority escape F-20-2 chartered.
  Noted for completeness; not a finding.
- **Test fails under old code.** `r20_f20_2` recycles a root CNode (free +
  re-alloc at the same index, generation bumped) and asserts every gated
  entry point refuses the stale handle, that a stale-root retype leaves
  the untyped watermark untouched and installs no cap, that a recycled
  source Untyped handle is refused, and that the live handle post-recycle
  still works. Pre-fix the bare-`u64` entry points would accept the stale
  id (it names the recycled occupant) and mutate — failing the refusal
  and zero-mutation assertions.
- **Verdict: CLOSED.** CAP-001/002/003 now evidence-backed (the
  `process_exit` comparison residual is fail-closed and outside the
  chartered surface).

### F-20-3 — `destroy_vspace` unsynchronized + PMM blind (HIGH, MM-001) — CLOSED

- **Mechanism closed.** `destroy_vspace` (`vmm.rs:1082+`) now acquires
  `CAP_SPACE` (outermost) then `PAGE_TABLE_EDIT_LOCK` across classify, the
  full table walk, every `pmm.lock().free(...)`, and the tombstone write,
  and re-checks `vspace_registration_state(root) == Destroyed` inside the
  hold so a serialized second reaper refuses before touching reclaimed
  tables. `cap_owns_phys` is queried on the held `cap_space` guard (not
  re-locked — the comment documents the deadlock avoidance).
- **Lock-ordering audit (reviewer-performed, no cycle).**
  `PAGE_TABLE_EDIT_LOCK` is taken only inside `vmm.rs` (`map_page:491`,
  `retry_vspace_shootdown:527`, `unmap_page:577`, `destroy_vspace:1158`);
  none of those acquire `CAP_SPACE` under the edit hold. Every caller of
  `map_page`/`unmap_page`/`retry_vspace_shootdown` (syscall arms, reclaim
  pass) holds `CAP_SPACE` first. `destroy_vspace` is `CAP_SPACE → EDIT →
  PMM` (PMM per-free, dropped between); `map_page` under a syscall arm is
  `CAP_SPACE → EDIT → PMM`. Both locks are single globals acquired in the
  consistent order `CAP_SPACE → EDIT → PMM`; no `EDIT → CAP_SPACE` path
  exists. No cycle, no deadlock.
- **PMM safety net.** F-20-10's bitmap detector (below) returns
  `NotOwned`/`DoubleFree` before any mutation, so a residual double-destroy
  is a loud error, not silent corruption.
- **Test fails under old code.** `pmm_reservation::f20_10_*` exercise the
  detector; the `[A1]` TCG destroy under the new serialization is recorded
  in `r20-6c`. Pre-fix `destroy_vspace` took no edit lock and the PMM was
  blind.
- **Verdict: CLOSED.** MM-001 (destroy-vs-map/unmap) now evidence-backed.

### F-20-4 — Retained-frame re-drive drops the record (HIGH, R0.1D) — CLOSED

- **Mechanism closed.** `FrameMapping` carries `shootdown_pending: bool`.
  The `ShootdownFailed` arm of `unmap_frame_translations` (and both syscall
  failure arms) sets it via `mark_mapping_pending`. The next reclaim pass
  checks `m.shootdown_pending` BEFORE the `translate` arm and re-runs
  `retry_vspace_shootdown(vspace_root, user_vaddr)` (takes the edit lock,
  no PTE touch): **ACK ⇒** the stale entry is proven gone →
  `remove_mapping_exact` drops the record → frame reclaimable; **timeout ⇒**
  `return false` retains (bounded retry across passes; a permanently
  wedged CPU keeps the frame — bounded leak, fail-closed); **Destroyed
  owner ⇒** the `Destroyed` arm drops the record without a flush (tables
  already reclaimed).
- **Re-drive cannot drop a pending record.** The `shootdown_pending`
  branch precedes `translate`; a pending record never reaches the
  `translate → None` stale-bookkeeping drop. Verified in
  `space.rs:5214-5260`.
- **Recovered CPU path frees correctly.** `r20_f20_4::
  shootdown_pending_redrive_retains_then_reclaims` sets
  `SHOOTDOWN_WEDGED=true`, revokes (timed-out unmap → pending → retained),
  drains still-wedged (retains again — not dropped), then clears the wedge
  and drains (ACK → record drops → frame reclaimed). Pre-fix the second
  pass would resolve `translate → None` and free the frame under a possible
  stale TLB → the line-142 retain assertion would fail.
- **Verdict: CLOSED.** R0.1D bounded contract now evidence-backed on the
  re-drive edge.

### F-20-5 — `add_mapping` silent drop at capacity (HIGH, MM-001) — CLOSED

- **Mechanism closed.** `add_mapping` returns `Result`; both map arms
  (`SYS_FRAME_MAP`, `SYS_VSPACE_MAP_FRAME`) pre-check
  `has_mapping_capacity` BEFORE `map_page` (same hold) and, defensively,
  unmap the just-committed PTE on `Err` (unreachable after the pre-check
  but never leaves a committed PTE without a record).
- **Test fails under old code.** `r20_f20_5::fifth_mapping_refused_records_unchanged`
  fills 4 slots then asserts the 5th `add_mapping` returns
  `Err("frame mapping record capacity reached")` and the record set is
  unchanged. Pre-fix `add_mapping` returned `()` and silently dropped the
  5th — the `Err` assertion cannot hold (and the API would not compile).
- **Verdict: CLOSED.** MM-001 (unrecorded committed PTE) now
  evidence-backed.

### F-20-6 — Endpoint/notification destroy lost wakeup (MEDIUM, IPC-001) — CLOSED

- **Mechanism closed.** `free_residual_object` (`space.rs:5014+`) drains
  endpoint send/recv queues and the notification wait queue on free,
  popping each waiter and calling `wake_with_object_destroyed` (sets
  `ipc_object_destroyed` BEFORE `unblock_thread`). The resumed handler
  consumes the flag via `take_ipc_object_destroyed` and returns
  `SYS_ERR_OBJECT_DESTROYED`. Lock order `CAP_SPACE → THREADS/CORE_QUEUES`
  is the established order (no reverse nesting found).
- **Test fails under old code.** `r20_f20_6` asserts both queued waiters
  carry the destroyed flag and transition `Blocked → Ready`. Pre-fix
  `free_residual_object` cleared the slot with no drain → waiters stayed
  Blocked with no flag → assertions fail.
- **Verdict: CLOSED.** IPC-001 (permanent lost wakeup on destroy) now
  evidence-backed.

### F-20-7 — Notification two-hold signal race + missing dying filters (MEDIUM, IPC-003) — CLOSED

- **Mechanism closed.** `signal_and_consume` ORs the word, pops the head
  waiter, and hands it the accumulated word in ONE `with_notification_mut`
  hold — the second signaler can no longer interleave between pop and
  consume to re-enqueue a popped waiter with a 0-bit wake.
  `push_wait`/`pop_wait` carry the T2 dying filters (refuse enqueue; skip
  dying head on pop). The DMA-fault owner notification now unblocks its
  popped waiter (the old `let _ = notif.signal(word)` lost wakeup is
  fixed).
- **Test fails under old code.** `r20_f20_7` asserts atomic pop+word
  (no 0-bit wake, no re-enqueue), `signal_and_consume` never delivers 0,
  and dying waiters are filtered on push and pop. Pre-fix the two-hold
  `signal()`+`wait()` could re-enqueue with a 0-bit wake, and the queues
  had no dying filters → the dying-filter assertions fail.
- **Verdict: CLOSED.** IPC-003 (notification semantics) now evidence-backed.

### F-20-8 — IPC commit-window vs timeout (MEDIUM, IPC-001/003) — CONFORMANT WITH REQUIRED FOLLOW-UP

- **Primary mechanism closed.** `commit_pending_ipc` and
  `commit_reply_link` (`scheduler.rs`) revalidate `generation`,
  `expected_state`, and `!ipc_timed_out` under the SAME `THREADS` hold
  that stores `pending_ipc`/`reply_thread`. A peer that expires in the
  revalidate→commit window is refused — no ghost `pending_ipc` is
  installed for its next recv to consume, no dangling `reply_thread`.
  `take_ipc_timeout` and `take_ipc_object_destroyed` consume-and-clear
  `pending_ipc`/`reply_thread`/`pending_send_error` on the timeout/destroy
  resume. `SYS_SEND`, `SYS_RECV`, `SYS_CALL`, `SYS_REPLY_RECV` and the
  fastpath arms all route through the commit recheck and the
  `ipc_object_destroyed()` resume check.
- **Test fails under old code.** `test_ipc_commit_window_recheck`
  (`sched/mod.rs`, `[F208]`) asserts a live blocked waiter commits, an
  expired (Ready + timed-out) waiter refuses both `commit_pending_ipc`
  and `commit_reply_link`, a wrong-generation commit refuses, and
  `take_ipc_timeout` clears the leftovers. Pre-fix `set_pending_ipc`
  always succeeded → the expired-refused assertions fail.
- **Unclosed slice — NF-C1-1 (REQUIRED FOLLOW-UP).**
  `try_deposit_received_caps` (`helpers.rs:435`) calls
  `deposit_ipc_caps_transactional`, which performs a REAL
  `receiver.insert(slot, derived)` (`space.rs:3684`) — caps are installed
  into the receiver's CSpace BEFORE `commit_pending_ipc` runs. In both
  `SYS_SEND` (`mod.rs:223→255`) and `SYS_CALL` (`mod.rs:2752→2768`), a
  receiver that expires in the deposit→commit window causes
  `commit_pending_ipc` to return false; the code clears `reply_thread`
  and returns `u64::MAX` but does NOT roll back the already-installed
  caps. The receiver, now timed out, holds orphaned capabilities (cloned
  from the sender, at slots ≥16) with no associated `pending_ipc` — a
  cap-injection/cap-leak. This is the "silent cap injection into its
  cspace" slice the original F-20-8 named; the audit's required follow-up
  explicitly said "set_pending_ipc/**deposit commit**". The fix rechecked
  `set_pending_ipc` but not the deposit. It is an unclosed slice of the
  original F-20-8, NOT a new defect introduced by the cycle. Severity
  MEDIUM; narrow window (synchronous deposit→commit, no sleep; the peer
  must time out on another CPU exactly in that window); no memory
  unsafety or SCHED corruption. **Required follow-up:** defer the cap
  deposit to after a successful `commit_pending_ipc`, or roll back the
  deposited caps (revoke the derived CDT nodes + remove the receiver
  slots) on commit failure, or make deposit+commit atomic under one
  hold. Until then IPC-003 cap-transfer authority is evidence-backed
  WITH this caveat.
- **Verdict: CONFORMANT WITH REQUIRED FOLLOW-UP (NF-C1-1).**

### F-20-9 — `map_page` panics on shootdown timeout (MEDIUM, availability) — CLOSED

- **Mechanism closed.** `map_page` (`vmm.rs:490`) propagates a timed-out
  install-shootdown: rolls back the just-installed PTE
  (`unmap_page_no_flush` + local `invlpg`) and returns `Err("map shootdown
  failed; mapping rolled back")` instead of `panic!`. The page is new (no
  remote CPU can hold a prior translation requiring preservation), so the
  rollback is safe; the frame stays owned.
- **Test fails under old code.** `[F209]` (`mm/vmm.rs` self-test) forces
  `TLB_TEST_FORCE_TIMEOUT=true`, asserts `map_page` is `Err`, the PTE is
  not committed (`translate → None`), then recovers and remaps. Pre-fix
  the `unwrap_or_else(|e| panic!(...))` would halt the kernel.
- **Verdict: CLOSED.** Availability + the syscall-path contract now
  evidence-backed.

### F-20-10 — PMM double-free/ownership blindness (LOW, MM-002) — CLOSED

- **Mechanism closed.** `PMM::free` returns `NotOwned` (misaligned or
  outside every managed segment) or `DoubleFree` (frames already read
  free) BEFORE any mutation, once `finalize_detector` has brought the
  allocated-frame bitmap online. The bitmap is carved via the ordinary
  `allocate` path (reachable via `phys_to_ptr` once the Direct Physical
  Map is ready on target — `set_direct_map_ready` calls
  `finalize_detector`; host tests call it explicitly), seeded all-`0xFF`
  then cleared by the free-list walk (early-boot allocations correctly
  read allocated), and the bitmap's own pages are `unmanage_range`d so a
  stray free of detector memory is `NotOwned`. `allocate` marks the
  returned block allocated; `free` marks the freed block free.
- **Documented residuals (acceptable).** (a) A free with the right base
  but the WRONG order is not order-verified (the bitmap tracks
  allocation, not order) — caller contract. (b) `detector_disabled`
  fail-open (managed-list overflow or carve failure) falls back to the
  blind free; the memory is still managed, only detection is off. Both
  are documented in `pmm.rs` and consistent with F-20-10's LOW severity
  (detection before Kernel-1.0; not a correctness regression).
- **Test fails under old code.** `pmm_reservation::f20_10_double_free_is_observable_and_does_not_inflate_pool`
  and `f20_10_foreign_and_misaligned_frees_are_not_owned` assert
  `Err(DoubleFree)` (without `free_frames` inflation) and
  `Err(NotOwned)`. Pre-fix `free` returned only
  `NotInitialised`/`OrderOutOfRange` → the `Err(DoubleFree/NotOwned)`
  assertions fail.
- **Verdict: CLOSED.** MM-002 (allocator integrity) now evidence-backed
  with the documented residuals.

## 4. New findings introduced by the cycle

### NF-C1-1 — IPC cap deposit not rolled back on commit-window refusal (MEDIUM, unclosed slice of F-20-8)

- **Site.** `kernel/src/syscall/mod.rs` `SYS_SEND:223→255`,
  `SYS_CALL:2752→2768` (and the `SYS_REPLY_RECV` fastpath arms that
  follow the same `try_deposit_received_caps` → `commit_pending_ipc`
  order). `kernel/src/syscall/helpers.rs:435` (`try_deposit_received_caps`)
  → `space.rs:3684` (`deposit_ipc_caps_transactional` … `receiver.insert`).
- **Mechanism.** Caps are installed into the receiver CSpace before the
  `commit_pending_ipc` recheck. If the receiver expires in the window,
  the commit refuses but the installed caps remain — orphaned authority
  the receiver never agreed to receive in this exchange.
- **Classification.** Unclosed slice of the original F-20-8 (the audit's
  required follow-up named "deposit commit"), not a defect introduced by
  the cycle. The primary ghost-`pending_ipc` mechanism IS closed.
- **Required follow-up.** Defer the deposit to after a successful
  commit, or roll back deposited caps (revoke derived CDT nodes + remove
  receiver slots) on commit failure, or make deposit+commit atomic under
  one hold.

No other new defects were found. The reclaim-path changes
(`shootdown_pending` ordering, `Destroyed`/`NeverRegistered` arms) are
sound; the PMM bitmap's documented residuals are not defects; the
notification-drain lock order is consistent; the `map_page` rollback path
is correct (the page is new, local `invlpg` suffices).

## 5. ABI amendment A-20-1 — CONFORMANT

- **Exactly one new discriminant:** `SYS_ERR_OBJECT_DESTROYED = u64::MAX - 10`.
- **Both ABI twins:** `kernel/src/syscall/abi.rs:521` and
  `shared/src/syscall_abi.rs:268`, identical value, each with a
  documenting comment block (distinct from `SYS_ERR_IPC_TIMEOUT`: the
  deadline did not fire, the peer is gone).
- **Gated.** `abi_gates::typed_error_values_are_equal_and_unique_in_both_twins`
  parses both twins, asserts value equality between twins and uniqueness
  across the `SYS_ERR_*` sequence (sort + dedup). Adding or aliasing a
  code fails the gate. The gate passed (5/5).
- **No wire-format change.** The amendment adds a new `u64` return
  discriminant in the existing typed-error return convention; no struct
  layout, register mapping, or syscall-number change. The
  `sys_dma_map_argument_order_is_pinned` and
  `syscall_abi_contract_and_dispatch_do_not_drift` gates still pass.
- **Architect approval.** The commit message and invariant ledger record
  A-20-1 as architect-approved. Consistent with the workorder.

## 6. R0.9 gate re-verdict

### Now evidence-backed (source + tests + gates)

- **CAP-001/002/003** — F-20-2 closed the root-identity escape at every
  capability-bearing entry; the `process_exit` comparison residual is
  fail-closed and outside the chartered surface.
- **SCHED-002 (and SCHED-001 margin)** — F-20-1 closed ghost-enqueue and
  the unfiltered steal scan.
- **MM-001 conservation** — F-20-3 (serialized destroy), F-20-4 (re-drive),
  F-20-5 (fallible `add_mapping`).
- **MM-002 allocator integrity** — F-20-10 bitmap detector (with
  documented order-mismatch and fail-open residuals).
- **R0.1D bounded contract** — F-20-4 (re-drive cannot drop a pending
  record; recovered CPU frees correctly), F-20-9 (no-panic map).
- **IPC-001 liveness** — F-20-6 (drain-and-fail), F-20-8 (commit recheck +
  timeout/destroy consume-and-clear).
- **IPC-003 delivery** — F-20-7 (atomic signal+consume, dying filters);
  IPC-003 **cap-transfer authority** is evidence-backed WITH the NF-C1-1
  caveat (cap-deposit rollback).

### Carried forward (required follow-ups before Kernel-1.0)

- **NF-C1-1** — roll back / defer the IPC cap deposit on a commit-window
  refusal (unclosed slice of F-20-8).
- **F-20-10 residuals** — order-mismatch verification and the
  `detector_disabled` fail-open path (documented; LOW).
- **`process_exit_shared_sibling_gate`** — bare-id sibling comparison
  (fail-closed; non-blocking; out of F-20-2 scope).

## 7. Accepted commit range

`2f83a9bf..9e3061e3` — the seven corrective commits `7ff785ea` (20.6a)
through `c64b6ae2` (20.6g) plus the docs commit `9e3061e3`. The prior
audit `c3a9189d` and the acceptance commit `1436360e` are context, not
part of the corrected surface.

## 8. Determination

The corrective cycle closes the HOLD issued in
`AUDIT-EXTERNAL-PHASE20-2026-09-12.md`. All five HIGH findings are fully
closed with regression evidence; F-20-6/7/9/10 are closed; F-20-8 is
conformant with one required follow-up (NF-C1-1, an unclosed slice of the
original finding, not a new defect). No new defects were introduced. All
gates are green (serial 1183/0/19, parallel 1183/0/19, doctests 19/0,
abi_gates 5/5, r06_iommu_b1 19/19, r19 89/89, r20 21/21).

**Verdict: CONFORMANT WITH REQUIRED FOLLOW-UPS.**

Phase 20 may close as the R0.9 convergence gate with NF-C1-1 tracked as a
pre-Kernel-1.0 follow-up. The R0.9 invariants are evidence-backed subject
to the IPC-003 cap-transfer caveat in §6.
