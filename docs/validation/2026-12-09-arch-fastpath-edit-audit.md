# Arch fastpath peer copy EDIT-hold audit (Lane 7, sec12)

Base: `e197965ca` (solo-integration, waves <=13 integrated). Branch:
`orch2/lane7-sec12`. Scope: the one remaining active-space
`copy_to_user` site not EDIT-held — the arch fastpath peer copy in
`kernel/src/arch/x86_64/syscall.rs:569` (`try_fastpath_lookup`,
SYS_REPLY_RECV branch, via `syscall::write_recv_output` at
`kernel/src/syscall/helpers.rs:301-328` into
`mm::usercopy::copy_to_user`, `kernel/src/mm/usercopy.rs:144`).
This wave audits whether the remaining site can be closed inside
`arch/x86_64/syscall.rs` alone. Method: full read of
`try_fastpath_lookup` (`syscall.rs:315-818`), the `copy_to_user` doc
precondition (`usercopy.rs:122-143`), the sec10 audit
(`2026-12-09-active-copy-usercopy-audit.md`, conditions 1-4), every
callee the fastpath reaches, and the existing EDIT edges elsewhere.
No production code changes.

## Verdict

**AUDIT-ONLY — do not implement in this wave.** Two options were
considered:

- **(b) Take EDIT at/inside the copy** (under the already-held
  `THREADS[current]` + `THREADS[peer]`): **provably deadlocks** —
  the sec7 B1 / sec10 inversion verbatim. Concrete interleaving in
  "Cycle analysis (b)" below. Never implement this shape, and never
  internalize EDIT in `copy_to_user` while this site exists.
- **(a) Take EDIT before `THREADS[current]`** (inserted after
  `syscall.rs:327`, held over the remainder): **no concrete
  inversion was found** — every downstream lock except the current
  slot and the `push_ready_checked_inner` re-locks is `try_lock` +
  bail-to-slowpath, and the blocking takes run in the sanctioned
  `EDIT -> THREADS` direction. But it is **not provably safe within
  the arch file alone**, for the three concrete reasons in "Why (a)
  is not provable here": blocking `THREADS` re-locks inside
  `push_ready_checked_inner` whose safety needs a kernel-wide
  no-`THREADS -> EDIT` proof; live serial prints that would run
  under EDIT (one in this file, six inside `lookup_slot_cap` in a
  file this wave does not own); and the closure-only EDIT API,
  which forces a whole-function hold (including the copy-less
  SYS_CALL branch and the switch publication) instead of the
  sec9-style copy-scoped hold the other nine sites use. Conditions
  2 of sec10 (quiet validator) is already done (sec11,
  `usercopy.rs:630-633`); conditions 1, 3, 4 remain for the
  implementing wave, whose precise steps are listed below.

Current state at base (all pinned, see "Pins added"): the six
`syscall/mod.rs` active sites are EDIT-wrapped (sec11; takes at
`mod.rs:529, 671, 2660, 3972, 4143, 4254`, plus 2 sec9 in-vspace
peer sites and 1 proc12 copy-in = 9 takes in that file); the arch
file contains **zero** EDIT takes; `copy_to_user`'s core still
takes no lock; the fastpath copy still runs under both THREADS
guards. The `copy_to_user` doc (`usercopy.rs:132-140`) already
names this site as the documented exception.

## Complete ordered lock inventory of `try_fastpath_lookup`

In source order at base. "Blocking" = `spin::Mutex::lock()`
(vmm.rs/scheduler statics are `spin::Mutex`, e.g. `SERIAL` at
`serial.rs:29`); "try" = `try_lock()` with bail `return 0` to the
slowpath dispatcher (asm fallthrough, `syscall.rs:105-111`).
Guards not explicitly dropped are held until the branch's return.

### Entry maintenance (before any fastpath guard)

| # | Site | Lock | Kind | Held until |
|---|---|---|---|---|
| 0a | `clear_last_switched_out()` `:316` → `complete_switch_out_record` `scheduler.rs:4358` | `THREADS[idx]` (`scheduler.rs:1518`, `:1553`); then `enqueue_ready_identity` → `CORE_QUEUES[cpu]` (`:1411`) + `push_ready_checked_inner` THREADS re-locks (`:1343` ff.) + possible `send_preemption_ipi` (`:1418`) | blocking, scoped | dropped inside callee |
| 0b | same → `PENDING_EXIT_VSPACES.lock()` `scheduler.rs:4363` | temporary table guard | blocking | `:4365` block end |
| 0c | same → `reap_exited_thread` per due identity (`:4375`) | `destroy_vspace_for_owner` → `CREATED_VSPACES` + THREADS scan (`vmm.rs:1080`) + `PMM` (`vmm.rs:1175`); `delete_thread_identified_after_vspace_destroy` THREADS scopes (`scheduler.rs:3692` ff.) | blocking, scoped | inside callee |
| 0d | `synchronize_current_vspace(cpu)` `:323` | none (CR3 read + atomic stores, `tlb.rs:252-262`) | — | — |
| 0e | `current_thread_idx()` `:324` | `CORE_QUEUES[cpu]` temporary (`scheduler.rs:2589`) | blocking | return at `:326` |

All of 0a-0e complete (guards dropped) before the first fastpath
guard. This ordering matters for any EDIT insertion (see (a)).

### Main body — common prefix

| # | Site | Lock | Kind | Held until |
|---|---|---|---|---|
| 1 | `:329` | `THREADS[current_idx]` (`current_thread_lock`) | **blocking** (the only blocking `.lock()` in the arch file) | branch return; explicit drops only at `:638` (err arm) and `:684` (no-next-client success, before `ep.push_recv`) |

### SYS_CALL branch (`frame.rax == 33`, `:339-496`) — registers only, no copy

| # | Site | Lock | Kind | Notes |
|---|---|---|---|---|
| 2 | `:350` | `CAP_SPACE` (`cap_space`) | try, bail `return 0` | held to `return 1` (`:496`) |
| 3 | `:374` | `THREADS[receiver_idx]` (`receiver_lock`) | try, bail | held to `:496` |
| 4 | `:417` | `CORE_QUEUES[cpu]` (`q`) | try, bail | held to `:496` |

Callees under 1-4: `lookup_slot_cap` (`:354`, serial prints on
error paths — §a blocker 2), `endpoint_mut` (plain field access,
`space.rs:266`), `claim_blocked_handoff` (pure checks,
`lifetime.rs:249`), `pop_recv_already_locked` (`:422` →
`THREADS[next].try_lock()?` at `endpoint.rs:241,255`, bail-None),
`begin_switch_out_locked` (`:436`, pure field writes,
`scheduler.rs:1279`), `set_rsp0` (plain store, `tss.rs:202`),
`publish_pending_vspace` (atomic store, `tlb.rs:224`),
`FASTPATH_SWITCH[cpu]` plain store (`:467`).

### SYS_REPLY_RECV branch (`frame.rax == 34`, `:497-814`)

| # | Site | Lock | Kind | Notes |
|---|---|---|---|---|
| 5 | `:509` | `THREADS[reply_idx]` (`client_lock`) | try, bail (restores reply target) | explicit drops on every bail (`:519,529,535,541,547,554,577,586,599,608,620,637,699,707,720,728,738,748,758`), `:683` (no-next success), `:773` (chained, before `push_ready`). **Held at the copy `:569`.** |
| 6 | `:569` | ★ `write_recv_output(tx_out_ptr, …)` → `copy_to_user` (`helpers.rs:328`, `usercopy.rs:144`) | **no lock taken; EDIT not held** | Locks held: #1 + #5. `tx_out_ptr = tx_frame.rsi` read at `:565` under #5; `tx_frame.rax != 33` guard `:563`. Validation runs on the active PML4 (`usercopy.rs:620`), quiet (`:630-633`). |
| 7 | `:583` | `CAP_SPACE` (`cap_space`) | try, bail | **after** the copy; held to branch return (`:692` / `:814`). `ep.push_recv` at `:686` runs under it after #1/#5 drop. |
| 8a | `:617` (no-next arm) | `CORE_QUEUES[cpu]` (`q`) | try, bail | `begin_switch_out_locked` `:629` pure; success drops #5/#1 (`:683-684`), `push_recv` `:686`, `publish` `:691`, `return 1` |
| 8b | `:696` (chained arm) | `THREADS[next_client_idx]` (`next_client_lock`) | try, bail | held to `return 1` (`:814`); never explicitly dropped on success |
| 9b | `:735` | `CORE_QUEUES[cpu]` (`q`) | try, bail | held to `:814` |
| 10b | `:745` | `pop_send_already_locked` → `THREADS[next].try_lock()?` (`endpoint.rs` chained pop) | try, bail-None | under #1+#5+#7+#8b+#9b |
| 11b | `:774` | `push_ready_checked_inner(&mut q, …)` → `THREADS[reply_idx].lock()` (`scheduler.rs:1343,1362`), `THREADS[tail_idx].lock()` (`:1385`), `THREADS[idx].lock()` (`:1388,1394`) | **blocking** | under #1+#7+#8b+#9b (#5 dropped at `:773`); failure serial at `:780` |

Post-return (outside `try_fastpath_lookup`): the asm success path
(`syscall.rs:134-180`) switches CR3/RSP and calls
`complete_fastpath_switch` (`:201-215`, no lock itself) →
`complete_switch_out_record` (`scheduler.rs:1514`: THREADS
blocking `:1518,1553`, `CORE_QUEUES` blocking + IPI via
`enqueue_ready_identity`). Any EDIT guard scoped to
`try_fastpath_lookup` drops when the function returns `1`, before
the asm switch — the implementing wave must keep it that way.

## Cycle analysis (b): EDIT at/inside the copy — provably deadlocks

Assume EDIT is taken around the `:569` copy (per-site wrap) or
inside `copy_to_user`/`write_recv_output`. At that point CPU0
holds #1 `THREADS[current]` (`syscall.rs:329`) and #5
`THREADS[peer]` (`syscall.rs:509`); every `drop(client_lock)`
between `:509` and `:569` is on a returning bail branch, and
`drop(current_thread_lock)` first occurs at `:638`, after the
copy (pinned by `arch_fastpath_holds_both_threads_across_active_copy_pin`).

Concrete interleaving against a funnel editor on CPU1
(`SYS_FRAME_UNMAP`: `with_frame_mut` holds `CAP_SPACE`,
`space.rs:1391`, across `vmm.unmap_page` at `mod.rs:909`;
`unmap_page` takes EDIT at `vmm.rs:566`):

1. CPU1: EDIT held (`vmm.rs:566`), PTE cleared, enters
   `flush_vspace_invalidations_batched`.
2. CPU1: shootdown IPI acks complete (handler is lock-free,
   pinned by `tlb_ipi_handler_takes_no_lock_pin`), coordinator
   dropped (`tlb.rs:387`), `mark_inactive_threads_stale(pml4)`
   called (`tlb.rs:390`) **while the EDIT guard is still live**.
3. CPU1: sweep `THREADS[idx].lock()` (`tlb.rs:495`) blocks at
   the current/peer slot held by CPU0. (The slot lock precedes
   the vspace check, so it blocks for every slot, matching or not.)
4. CPU0: reaches `:569`, spins on EDIT (`vmm.rs:230` shape).

Neither CPU can progress: hard SMP deadlock, not a convoy. This
is sec7 blocker B1 verbatim, already stated in the
`copy_to_user` doc (`usercopy.rs:132-140`: "an EDIT take would
invert against the shootdown sweep"). The same cycle closes via
the CAP_SPACE-holding frame editor variant. **(b) is unsafe in
all forms** — per-site wrap, helper wrap (`helpers.rs:301-328`
takes no lock today), or internalizing EDIT in the copy core.

## Cycle analysis (a): EDIT before `THREADS[current]`

Insertion point is load-bearing: **after `syscall.rs:327`**
(`current_thread_idx` returned, its `CORE_QUEUES` temporary at
`scheduler.rs:2589` dropped) and **before `:329`**. Taking EDIT
at function entry (before `:316`) would nest it over the entry
maintenance — `complete_switch_out_record` (`scheduler.rs:4358`),
`PENDING_EXIT_VSPACES` (`:4363`), and `reap_exited_thread`
(`:4375`, whose delete path funnels through `unmap_page` →
EDIT at `scheduler.rs:3837`, a self-deadlock on the
non-re-entrant spin mutex if the reap runs under a held EDIT,
in addition to its THREADS-blocking scans and serials). Taking
it before `:324` would additionally make the
`current_thread_idx` queue lock a blocking `EDIT ->
CORE_QUEUES` edge instead of a plain temporary.

With that insertion, the new edges are:

| Edge via | Kind | Reverse edge elsewhere | Verdict |
|---|---|---|---|
| EDIT → `THREADS[current]` `:329` | blocking | sweep `EDIT -> THREADS[*]` (`tlb.rs:495` under funnel EDIT `vmm.rs:506,566`) — **same direction** | consistent with sec7 fix (a); progress argued below |
| EDIT → `CAP_SPACE` `:350, :583` | try + bail | `CAP_SPACE -> EDIT` via `with_frame_mut` (`space.rs:1391` across `map_page`/`unmap_page` at `mod.rs:845,909,1002` → `vmm.rs:506,566`) | cycle broken by try+bail: EDIT-holder fails try, drops EDIT, frame editor proceeds |
| EDIT → `THREADS[receiver/peer/next]` `:374,509,696` (+ pop-next tries, `endpoint.rs:241,255`) | try + bail | sweep `EDIT -> THREADS` (same dir.); plain `with_tcb_mut` holders (`scheduler.rs:1880`) | try fails → bail releases EDIT → holder/sweep progresses |
| EDIT → `CORE_QUEUES[cpu]` `:417,617,735` | try + bail | `CORE_QUEUES -> THREADS` blocking (`push_ready_checked_inner` under `q`, `scheduler.rs:1343` ff.) | try fails → bail drops `THREADS[current]` → queue holder progresses |
| pre-existing `THREADS[current] -> CAP_SPACE` `:350` (try) | try + bail | `CAP_SPACE -> THREADS` blocking (`space.rs:1252` `with_tcb_mut` inside a CAP_SPACE-held method) | unchanged by EDIT; already try-broken today |
| EDIT → `THREADS[reply/tail/idx]` via `push_ready_checked_inner` `:774` (`scheduler.rs:1343,1362,1385,1388,1394`) | **blocking** | would need a `THREADS -> EDIT` blocking holder of those slots | **not exhibited, but not excluded arch-locally — blocker 1** |

Progress for the blocking `THREADS[current]` take: while CPU0
spins on EDIT at entry it holds nothing, so a funnel editor's
sweep (which must hold EDIT first) can lock every slot including
current and finish; while CPU0 holds EDIT and spins on
`THREADS[current]`, the slot holder is a plain `with_tcb_mut`/
scheduler user that — if it never waits on EDIT — finishes and
releases. Both directions are deadlock-free **iff** no
`THREADS -> EDIT` blocking edge exists anywhere. Spot inventory
of funnel callers found none: frame funnels hold `CAP_SPACE`,
not THREADS (`mod.rs:845,909,1002` inside `with_frame_mut`);
`delete_thread_identified_inner` closes both THREADS scopes
(`scheduler.rs:3692` ff. phase 1; provisioned-stack scope ending
`:3814`) before `unbind_tcb_objects_for` and the funnel
`unmap_page` at `:3837`; `destroy_vspace_inner` (`vmm.rs:1137`
ff.) takes `CREATED_VSPACES`/`PMM` and a THREADS scan
(`vmm.rs:1080`) but never EDIT (the only three
`PAGE_TABLE_EDIT_LOCK.lock()` sites in `vmm.rs` are `:230,506,566`);
`release_provisioned_user_stack` callers (`mod.rs:2153,2188,2221`)
run sequentially after their `with_tcb_mut` closures. That is
an inventory, not a proof over every `with_tcb_mut` closure in
the kernel.

### Why (a) is not provable inside the arch file alone

1. **Blocking THREADS re-locks at `:774`.** `push_ready_checked_inner`
   (`scheduler.rs:1336`) blocking-locks `THREADS[reply_idx]`,
   `THREADS[tail_idx]`, `THREADS[idx]` (`:1343,1362,1385,1388,1394`)
   while the fastpath holds EDIT (hypothetical) + `CAP_SPACE` +
   `CORE_QUEUES` + `THREADS[current]` + `THREADS[next_client]`.
   Safety needs the kernel-wide invariant above **plus** that no
   holder of those slots blocks on `CAP_SPACE`/`CORE_QUEUES`
   while this CPU blocks on the slot. The arch file cannot prove
   either; both need scheduler/cap-file ownership.
2. **Serial under EDIT.** The live `serial_println!` at
   `syscall.rs:780` (push-ready failure) and the six inside
   `lookup_slot_cap` (`space.rs:395,406,415,427,434,455`, reached
   at `syscall.rs:354,591`) would run under EDIT. No
   `SERIAL -> EDIT` edge exists (`SERIAL` is a plain spin mutex,
   `serial.rs:29`; the writer takes no other lock), so this is
   not a cycle — but it violates the accessor contract
   (`vmm.rs:229-232`: hold "only across lock-free walks and plain
   field writes") and the sec9 discipline every other site pins
   (no serial between EDIT take and copy/return). Fixing the
   `:780` print is arch-local; the `lookup_slot_cap` prints are
   in `cap/space.rs`, outside this wave's owned files.
3. **Closure-only API forces a whole-function hold.** The edit
   lock is a private static (`vmm.rs:217`) exposed only as
   `with_page_table_edit_locked` (`vmm.rs:229-232`); there is no
   guard-returning take, and the arch file has zero EDIT takes
   today. The only arch-local shape is wrapping `:328-818` in one
   closure (all `return 0/1` become closure returns): EDIT then
   spans the copy-less SYS_CALL branch, both switch publications
   (`FASTPATH_SWITCH` `:467,657`, `publish_pending_vspace`
   `:495,691,813`), the chained branch's blocking re-locks and
   serial — far broader than the nine sec9/sec11 holds, which
   span only their copy sections. A copy-scoped hold (take at
   `:328`, drop after `:569`, before `CAP_SPACE` at `:583`)
   needs either a new guard API in `vmm.rs` (not owned here) or
   staging the REPLY_RECV branch across closure boundaries while
   carrying borrowed guards (`ep` into `cap_space`, `tx_frame`
   raw pointer, three THREADS guards) — a restructure whose
   asm-coupled return contract (`syscall.rs:105` `cmp rax,1`)
   cannot be boot-validated in this environment (no QEMU).

Either (a) shape also leaves the sec10 semantic question open:
`:569` validates/writes through the **active** PML4 for a peer
pointer. Holding EDIT closes the funnel-editor window for that
copy either way; switching the site to `copy_to_user_in_vspace`
(peer root snapshot under `client_lock`) would change semantics
and is a separate decision for the implementing wave, not a
lock-order fix.

## Precise restructure steps for the implementing wave

1. Own `arch/x86_64/syscall.rs` **plus** `mm/vmm.rs` (guard API)
   and `cap/space.rs` (`lookup_slot_cap` serials). Preferred
   shape: add a crate-private guard-returning take in `vmm.rs`
   (e.g. `fn page_table_edit_guard() -> MutexGuard<'_, ()>`)
   beside `with_page_table_edit_locked`; in `try_fastpath_lookup`
   take it after `:327`, drop it immediately after the `:569`
   copy in the REPLY_RECV branch (capture the result first;
   today's `let _ =` discard becomes a captured value, still
   ignored) and at the SYS_CALL branch's `return 1`/`return 0`
   exits. Every bail path must drop the guard before returning
   (RAII does this) and must keep today's reply-target restore
   (`:512` pattern) unchanged.
2. Keep entry maintenance outside the hold: `clear_last_switched_out`
   (`:316`) and `synchronize_current_vspace` (`:323`) stay before
   the take; `complete_fastpath_switch` (`:201`) stays outside
   (guard already dropped at `return 1`). Pin the insertion
   point (sec12 pin already asserts `clear_last < current_idx <
   THREADS[current].lock()` source order).
3. Remove or defer every serial under the hold: capture the
   `:780` failure as a bool and print after the guard drops
   (or drop the print — `STALE_TCB_EVENTS` already counts it,
   `scheduler.rs:1355`); quiet the six `lookup_slot_cap` prints
   (`space.rs:395,406,415,427,434,455`) or add a quiet lookup
   variant for the fastpath callers at `:354,591`.
4. Discharge blocker 1 with scheduler ownership: prove no
   `THREADS -> EDIT` blocking edge kernel-wide (all funnel
   callers + all `with_tcb_mut` closures), or convert
   `push_ready_checked_inner`'s locks at the `:774` call to
   try+bail-to-slowpath (its caller already restores reply
   state on the `false` arm — but the state mutation at
   `:770-771` precedes the call, so a bail shape needs its own
   audit). Do not land step 1 before this step is settled.
5. Update the docs that state the exception in the same change:
   `usercopy.rs:122-143` (copy_to_user precondition paragraph),
   sec10 audit conditions, and this audit's verdict.
6. Update pins in the same change: arch EDIT take count 0→1
   (sec12 pins below), `syscall/mod.rs` EDIT count stays 9,
   copy-core lock-free pin flips only if the core changes
   (it should not).
7. Boot-validate (QEMU, absent here): SYS_CALL handoff, both
   SYS_REPLY_RECV arms (no-next `:614-693`, chained `:696-814`),
   and a funnel unmap racing the fastpath copy; confirm
   `complete_fastpath_switch` still runs exactly once per
   successful switch (`syscall.rs:201-215`).

## Pins added with this audit

`kernel/tests/r01a-host/src/usercopy_plan_tests.rs` gains:

- `sec12_arch_fastpath_no_edit_and_copy_threads_held_pin` — zero
  EDIT takes in the arch file; `THREADS[current].lock()` <
  `THREADS[reply_idx].try_lock()` < copy; no guard drop between
  the client-frame read and the copy; the two `CAP_SPACE.try_lock()`
  sites bracket the copy (not held at it); exactly three
  `CORE_QUEUES` try-locks.
- `sec12_fastpath_entry_maintenance_precedes_threads_lock_pin` —
  `clear_last_switched_out()` and `current_thread_idx()` precede
  the sole blocking `.lock()` (`:329`) in the arch file (the
  only future EDIT insertion point, after `:327`); the live
  `[FASTPATH] reply chain` serial is still present; the
  `copy_to_user` core still takes no lock.

## Scope limits

- Active-space `copy_from_user` was not audited (sec10 scope
  limit stands; it shares the now-quiet validator).
- Whether active-PML4 validation of the peer pointer at `:569`
  is correct when current and client vspaces differ was not
  assessed (sec10 scope limit stands); only lock order was.
- QEMU is absent in this environment; nothing here was booted.
  Lock-order claims rest on code inspection plus source pins.
  Evidence grade: TESTED (host pins + kernel check), never booted.

## Wave-15 append (Lane 7 sec13): condition 2 progress — quiet serials

Branch `orch2/lane7-sec13` from `2b097304f`. This wave does **not**
take EDIT and does **not** restructure `try_fastpath_lookup`; it
closes only the serial-under-prospective-EDIT sub-condition
(`sec12` blocker 2, step 3 in part). Arch EDIT takes remain 0.

- The six `lookup_slot_cap` debug prints in
  `kernel/src/cap/space.rs` (former `:395,406,415,427,434,455`)
  are removed outright. The walk is now completely quiet, with
  unchanged return values and unchanged callers
  (`resolve_ipc_send_caps`, cap insert paths, the `CAP_SPACE`
  wrapper, and the fastpath callers at arch `syscall.rs:354,591`).
  A doc note on the function records the sec13 rationale.
- The former arch `syscall.rs:780` reply-chain serial is removed
  outright. Resolved shape: the
  `push_ready_checked_inner` call remains in place and its bool
  result is discarded via `let _ =`. The callee's stale-event
  accounting (`STALE_TCB_EVENTS`, `scheduler.rs:1355` ff.) is
  unchanged; only logging was removed.
- Shape choice: plain removal, matching the sec11 (`wave-13`
  validator-print) precedent. There is no live gated-print
  mechanism in-tree to hide behind — the only
  `cfg!(debug_assertions)` prints are commented out in
  `scheduler.rs:4462,4519` — and even a debug-gated print could
  run under EDIT in a debug build. Defer-to-caller capture was
  out of scope as invasive for this unblock step.

Disposition of the sec12 conditions after sec13:

- Condition 2 (quiet under EDIT): **done for the seven named
  sites** — `lookup_slot_cap` prints and the `:780` print are
  gone. The commented-out fastpath prints elsewhere in the arch
  file were already inert and were not touched.
- Edits-at-copy (option b): still provably deadlocks; unchanged.
- EDIT-after-`:327` (option a) implementation: still **not
  taken**. Remaining blockers from the sec12 audit stand:
  blocker 1 (blocking `THREADS` re-locks inside
  `push_ready_checked_inner` need the kernel-wide
  no-`THREADS -> EDIT` proof or a try+bail conversion, scheduler
  ownership) and blocker 3 (closure-only EDIT API / guard shape
  and the whole-function restructure, plus boot validation).
  Steps 2, 5, 6 (in part: the sec12 print-presence assertion
  flipped to absence), and 7 of "Precise restructure steps"
  remain for the implementing wave.

Pins: `sec13_fastpath_and_lookup_slot_cap_quiet_no_edit_pin`
(zero `serial_println` in the `lookup_slot_cap` body window;
`:780` site quiet in discard-result shape; arch EDIT takes 0;
sec12 fastpath shape legs re-asserted) plus the flipped
reply-chain absence assertion in
`sec12_fastpath_entry_maintenance_precedes_threads_lock_pin`.
Evidence grade unchanged: TESTED (host pins + kernel check),
never booted; QEMU absent.

## Wave-16 append (Lane 7 sec14): blocker 3 progress — guard API

Branch `orch2/lane7-sec14` from `760849380`. This wave lands
only the guard-returning EDIT API in `mm/vmm.rs`; it takes no
new EDIT hold anywhere and does not touch the arch fastpath
file. Step 1 of "Precise restructure steps" is done in its API
half; the fastpath restructure itself is not taken.

- `PageTableEditGuard` (crate-private) holds the `'static`
  `spin::MutexGuard<'static, ()>` for the private edit static
  in a private field. The `'static` lifetime is sound without
  a lifetime parameter because the mutex is a static; the
  holder is neither `Copy` nor `Clone`, and the only
  constructors are the two crate-private takes, so the hold
  cannot be forged or duplicated.
- `lock_page_table_edit()` is the blocking take (the option-(a)
  insertion shape: take before the first THREADS slot lock,
  hold across the prospective copy section).
  `try_page_table_edit_locked()` is the non-blocking try-take
  for bail paths (`None` without spinning, so a caller can
  drop what it holds and retry from the slow path). It is
  `#[allow(dead_code)]` until the implementing wave lands its
  first site.
- `with_page_table_edit_locked` is reimplemented on top of the
  blocking ctor (`let _page_table_edit = lock_page_table_edit();`
  then the closure call). Same lock, same hold span (the guard
  local lives across the closure call exactly as the direct
  guard did), so the nine `syscall/mod.rs` takes and two
  scheduler takes keep byte-identical lock semantics. Zero new
  take sites: neither file names the guard or its constructors.
- Honest `vmm.rs` census after the change: three blocking
  takes (guard ctor, `map_page`, `unmap_page` — the accessor
  no longer takes directly) and one try-take (the try ctor).

Disposition of the sec12 conditions after sec14:

- Blocker 3 (closure-only API): **API half done** — a
  copy-scoped guard hold is now expressible without wrapping
  the whole fastpath body in a closure. The restructure half
  (staging the REPLY_RECV branch across the take/copy/drop,
  boot validation) remains for the implementing wave.
- Blocker 1 (blocking THREADS re-locks in
  `push_ready_checked_inner` need the kernel-wide
  no-`THREADS -> EDIT` proof or a try+bail conversion):
  unchanged; still open, scheduler ownership.
- Blocker 2 (quiet under EDIT): done in sec13; unchanged.
- Options (a)/(b) verdicts unchanged: (b) still provably
  deadlocks; (a) still not taken.

Pins: `sec14_page_table_edit_guard_api_and_unchanged_takes_pin`
(guard type and field, both ctor signatures with their single
`.lock()` / `.try_lock()` needles in their own windows,
accessor delegation with no direct take, 3-blocking/1-try
census, 9+2 accessor takes unchanged, guard-free syscall and
scheduler files), plus the `try_lock` leg of
`edit_lock_taken_exactly_twice_inside_both_funnels_pin` flipped
from absent to exactly-one (the try ctor). Three pre-existing
pins outside this wave's owned files encode the old
audit-only posture and need the integrator's usual pin-fix
pass: `lane8_wave9_edit_lock_private_accessor_three_takes_pin`
(no-try-lock leg) and `lane8_wave10_edit_accessor_only_new_take_pin`
(accessor exact-body and no-try-lock legs), and
`lane8_wave14_fastpath_serial_and_closure_accessor_pin`
(no-guard legs). Their three-blocking-take censuses and
funnel-order legs still hold unchanged.
Evidence grade unchanged: TESTED (host pins + kernel check),
never booted; QEMU absent.

## Wave-17 append (Lane 7 sec15): first guard-held EDIT use site

Branch `orch2/lane7-sec15` from `3565bb746`. This wave migrates
exactly one existing closure take in `kernel/src/syscall/mod.rs`
— the fault-snapshot active copy (`SYS_TCB_FAULT_GET_SNAPSHOT`,
formerly the `with_page_table_edit_locked` wrap around
`write_fault_snapshot_output(frame.rsi, snapshot)`) — to the
guard-held form landed in sec14, with an identical hold span:
take, copy, explicit drop, then the result match. The result is
still captured and matched only after the drop, so no serial
runs under EDIT; no other take site (scheduler or arch) is
touched, and the arch fastpath restructure is still not taken.
The fault-snapshot site was chosen over the SYS_RECV
blocked-resume site because its span is a single copy call with
no early return, trace event, or second lock between take and
drop, so the guard form expresses the former span byte-for-byte
in structure.

Census after the change: `with_page_table_edit_locked` in
`syscall/mod.rs` drops 9 -> 8 (2 sec9 in-vspace + 1 proc12
copy-in + 5 sec11 active), and guard blocking takes
(`crate::mm::vmm::lock_page_table_edit()`) in `syscall/mod.rs`
are exactly 1 (the fault-snapshot site). The `vmm.rs` census is
unchanged (3 blocking takes: guard ctor, `map_page`,
`unmap_page`; 1 try-take: try ctor), and `scheduler.rs` keeps
its two accessor takes and names no guard.

Disposition of the sec12 conditions after sec15:

- Blocker 3 (closure-only API): **first use landed** — one
  syscall site now holds the guard directly, proving the
  take/copy/drop shape the fastpath restructure needs. The
  restructure half (staging the REPLY_RECV fastpath branch
  across the take/copy/drop, boot validation) remains for the
  implementing wave.
- Blocker 1 (blocking THREADS re-locks in
  `push_ready_checked_inner`): unchanged; still open,
  scheduler ownership.
- Blocker 2 (quiet under EDIT): done in sec13; unchanged.
- Options (a)/(b) verdicts unchanged: (b) still provably
  deadlocks; (a) still not taken in the arch fastpath.

Pins: the sec15 legs live in the owned
`usercopy_plan_tests.rs` — the four EDIT-count legs drop 9 -> 8
with a one-guard-take census added, the sec11 six-site pin
accepts either take nearest each copy, and
`sec14_page_table_edit_guard_api_and_unchanged_takes_pin` now
asserts the 8+1 syscall census, the fault-snapshot
take/copy/drop order with no serial between take and drop and
logging after the drop, and a still guard-free scheduler file.
Two pre-existing pins outside this wave's owned files encode
the nine-accessor-take posture and need the integrator's usual
pin-fix pass: `lane8_wave11_usercopy_edit_span_both_sites_pin`
(exactly-nine count leg) and
`lane8_wave13_sec11_six_edit_wrapped_sites_pin` (expects a
`with_page_table_edit_locked(|| {` wrap at every `Lane 7 sec11:`
site; the fault-snapshot site is now guard-held). Their
peer-copy span and funnel-order legs still hold unchanged.
Evidence grade unchanged: TESTED (host pins + kernel check),
never booted; QEMU absent.

## Lane 7 sec16 append: second guard-held EDIT use site

Branch `orch2/lane7-sec16` from `4654a6f7f`. This wave migrates
exactly one more existing closure take in
`kernel/src/syscall/mod.rs` — the chained SYS_REPLY_RECV active
copy (formerly the `with_page_table_edit_locked` wrap around
`write_recv_output(rx_out_ptr, next_tid, &msg, &cap_slots,
cap_count)`) — to the guard-held form landed in sec14, with an
identical hold span: take, copy, explicit drop, then the result
match. The result is still captured and matched only after the
drop, so no serial runs under EDIT; no other take site
(scheduler or arch) is touched, and the arch fastpath
restructure is still not taken.

Inventory of the eight remaining accessor sites at the base
(one qualifier required per site: single copy call, result
captured, no early return, no serial/trace, and no second lock
acquisition between take and drop):

- `SYS_RECV` fastpath copy: single captured copy with no second
  lock or serial in the span, but the post-drop error arm
  returns early (`SYS_ERR_IPC_COPYOUT`); not the cleanest pick.
- `SYS_RECV` blocked-resume copy: same early return after the
  drop, which also skips the `COPYOUT_END` trace event;
  disqualified for this wave.
- `SYS_TCB_CONFIGURE` copy-in: disqualified — the closure takes
  the caller THREADS lock (`with_tcb_mut(caller_idx, ...)`)
  inside the EDIT span, and the result is captured through
  out-vars, not a single `copy_result`.
- `SYS_CALL` peer copy: disqualified — the closure takes the
  peer THREADS lock inside the EDIT span, writes the whole
  reply frame, and copies only conditionally.
- `SYS_REPLY_RECV` peer copy: disqualified — same nested peer
  THREADS lock, frame writes, and conditional copy.
- `SYS_REPLY_RECV` chained copy (chosen): single copy call,
  result captured in `copy_result`, no early return (the error
  arm only logs), no serial/trace in the span, and no second
  lock (`next_tid` is already a parameter; nothing is looked
  up between take and drop).
- `SYS_REPLY_RECV` pending copy: also span-clean (the
  `sender_tid` lookup completes before the take), left for a
  future wave — this wave migrates exactly one site.
- `SYS_REPLY_RECV` received copy: also span-clean (same
  pre-take lookup shape), left for a future wave for the same
  one-site reason.

Census after the change: `with_page_table_edit_locked` in
`syscall/mod.rs` drops 8 -> 7 (2 sec9 in-vspace + 1 proc12
copy-in + 4 sec11 active), and guard blocking takes
(`crate::mm::vmm::lock_page_table_edit()`) in `syscall/mod.rs`
are exactly 2 (the sec15 fault-snapshot site + this chained
site). The `vmm.rs` census is unchanged (3 blocking takes:
guard ctor, `map_page`, `unmap_page`; 1 try-take: try ctor),
and `scheduler.rs` keeps its two accessor takes and names no
guard.

Disposition of the sec12 conditions after sec16:

- Blocker 3 (closure-only API): **second use landed** — two
  syscall sites now hold the guard directly, proving the
  take/copy/drop shape the fastpath restructure needs. The
  restructure half (staging the REPLY_RECV fastpath branch
  across the take/copy/drop, boot validation) remains for the
  implementing wave.
- Blocker 1 (blocking THREADS re-locks in
  `push_ready_checked_inner`): unchanged; still open,
  scheduler ownership.
- Blocker 2 (quiet under EDIT): done in sec13; unchanged.
- Options (a)/(b) verdicts unchanged: (b) still provably
  deadlocks; (a) still not taken in the arch fastpath.

Pins: the sec16 legs live in the owned `usercopy_plan_tests.rs`
— the four EDIT-count legs drop 8 -> 7 with a two-guard-take
census, the sec11 six-site pin accepts either take nearest
each copy, and `sec14_page_table_edit_guard_api_and_unchanged_takes_pin`
now asserts the 7+2 syscall census plus the chained site's
take/copy/drop order with no serial and no second lock between
take and drop and logging after the drop. Two pre-existing
pins outside this wave's owned files encode the eight-accessor
posture and need the integrator's usual pin-fix pass:
`lane8_wave11_usercopy_edit_span_both_sites_pin` (exactly-eight
count leg) and `lane8_wave16` guard-census legs (8 accessor +
1 guard). The wave-13 sec11 pin already accepts either the
closure wrap or the guard take/drop per site, so its legs are
expected to hold unchanged; that, and the two count legs
above, were not run under this wave's filtered gate.
Evidence grade unchanged: TESTED (host pins + kernel check),
never booted; QEMU absent.

## Lane 7 sec17 append: third guard-held EDIT use site

Branch `orch2/lane7-sec17` from `5cfb4d1f3`. This wave migrates
exactly one more existing closure take in
`kernel/src/syscall/mod.rs` — the SYS_REPLY_RECV pending copy
(Blocked-arm resume copy, formerly the
`with_page_table_edit_locked` wrap around
`write_recv_output(rx_out_ptr, sender_tid, &pending.message,
&cap_slots, cap_count)`) — to the guard-held form landed in
sec14, with an identical hold span: take, copy, explicit drop,
then the existing result match. The result is still captured
and matched only after the drop, so no serial runs under EDIT;
no other take site (scheduler or arch) is touched, and the
arch fastpath restructure is still not taken.

Qualification of the two span-clean candidates left by the
sec16 inventory, re-read at the base (single copy call, result
captured, no early return, no serial/trace in the span, no
second lock between take and drop):

- `SYS_REPLY_RECV` pending copy (**chosen**): the
  `sender_tid` lookup (`with_tcb_mut(pending.sender_idx, ...)`)
  completes before the take; the closure held exactly one
  `write_recv_output` call with the result captured in
  `copy_result`; the post-drop arm only logs
  (`SYS_REPLY_RECV copy_to_user failed`) and falls through to
  the register writes — no early return, no trace event, no
  second lock in the span.
- `SYS_REPLY_RECV` received copy: also qualifies under the
  same five criteria (pre-take `sender_tid` lookup, single
  captured copy, log-only post-drop arm), verified at the
  base; left as a closure take for a future wave — this wave
  migrates exactly one site.

Census after the change: `with_page_table_edit_locked` in
`syscall/mod.rs` drops 7 -> 6 (2 sec9 in-vspace + 1 proc12
copy-in + 3 sec11 active), and guard blocking takes
(`crate::mm::vmm::lock_page_table_edit()`) in `syscall/mod.rs`
are exactly 3 (sec15 fault-snapshot + sec16 chained + this
pending site). The `vmm.rs` census is unchanged (3 blocking
takes: guard ctor, `map_page`, `unmap_page`; 1 try-take: try
ctor), and `scheduler.rs` keeps its two accessor takes and
names no guard.

Disposition of the sec12 conditions after sec17:

- Blocker 3 (closure-only API): **third use landed** — three
  syscall sites now hold the guard directly, proving the
  take/copy/drop shape the fastpath restructure needs. The
  restructure half (staging the REPLY_RECV fastpath branch
  across the take/copy/drop, boot validation) remains for the
  implementing wave.
- Blocker 1 (blocking THREADS re-locks in
  `push_ready_checked_inner`): unchanged; still open,
  scheduler ownership.
- Blocker 2 (quiet under EDIT): done in sec13; unchanged.
- Options (a)/(b) verdicts unchanged: (b) still provably
  deadlocks; (a) still not taken in the arch fastpath.

Pins: the sec17 legs live in the owned `usercopy_plan_tests.rs`
— the four EDIT-count legs drop 7 -> 6 with a three-guard-take
census, the sec11 six-site pin accepts either take nearest
each copy, and `sec14_page_table_edit_guard_api_and_unchanged_takes_pin`
now asserts the 6+3 syscall census plus the pending site's
take/copy/drop order with no serial and no second lock between
take and drop and logging after the drop. Pre-existing pins
outside this wave's owned files encode the seven-accessor
posture and need the integrator's usual pin-fix pass:
`lane8_wave11_usercopy_edit_span_both_sites_pin` (exactly-seven
count leg) and the `lane8_wave16` guard-census legs (7 accessor
+ 2 guard); the wave-13 sec11 pin already accepts either the
closure wrap or the guard take/drop per site. Those legs were
not run under this wave's filtered gate.
Evidence grade unchanged: TESTED (host pins + kernel check),
never booted; QEMU absent.

## Lane 7 sec18 append: fourth guard-held EDIT use site

Branch `orch2/lane7-sec18` from `ce8c81aed`. This wave migrates
exactly one more existing closure take in
`kernel/src/syscall/mod.rs` — the SYS_REPLY_RECV received copy
(Received-arm copy, formerly the
`with_page_table_edit_locked` wrap around
`write_recv_output(rx_out_ptr, sender_tid, &message,
&cap_slots, cap_count)`) — to the guard-held form landed in
sec14, with an identical hold span: take, copy, explicit drop,
then the existing result match. The result is still captured
and matched only after the drop, so no serial runs under EDIT;
no other take site (scheduler or arch) is touched, and the
arch fastpath restructure is still not taken.

Qualification of the span-clean candidate left by the sec17
inventory, re-read at the base (single copy call, result
captured, no early return, no serial/trace in the span, no
second lock between take and drop):

- `SYS_REPLY_RECV` received copy (**chosen**): the
  `sender_tid` lookup (`with_tcb_mut(sender_idx, ...)`)
  completes before the take; the closure held exactly one
  `write_recv_output` call with the result captured in
  `copy_result`; the post-drop arm only logs
  (`SYS_REPLY_RECV copy_to_user failed`) and falls through to
  the register writes — no early return, no trace event, no
  second lock in the span.
- No other span-clean sec11 candidate remains: the pending
  copy migrated in sec17 and this received copy were the two
  candidates left by the sec16 inventory; both are now
  guard-held. The two remaining sec11 closure takes and the
  sec9 peer-copy takes keep their closure form (their spans
  take the peer THREADS lock inside the EDIT hold and do not
  match the single-copy shape).

Census after the change: `with_page_table_edit_locked` in
`syscall/mod.rs` drops 6 -> 5 (2 sec9 in-vspace + 1 proc12
copy-in + 2 sec11 active), and guard blocking takes
(`crate::mm::vmm::lock_page_table_edit()`) in `syscall/mod.rs`
are exactly 4 (sec15 fault-snapshot + sec16 chained + sec17
pending + this received site). The `vmm.rs` census is
unchanged (3 blocking takes: guard ctor, `map_page`,
`unmap_page`; 1 try-take: try ctor), and `scheduler.rs` keeps
its two accessor takes and names no guard.

Disposition of the sec12 conditions after sec18:

- Blocker 3 (closure-only API): **fourth use landed** — four
  syscall sites now hold the guard directly, proving the
  take/copy/drop shape the fastpath restructure needs. The
  restructure half (staging the REPLY_RECV fastpath branch
  across the take/copy/drop, boot validation) remains for the
  implementing wave.
- Blocker 1 (blocking THREADS re-locks in
  `push_ready_checked_inner`): unchanged; still open,
  scheduler ownership.
- Blocker 2 (quiet under EDIT): done in sec13; unchanged.
- Options (a)/(b) verdicts unchanged: (b) still provably
  deadlocks; (a) still not taken in the arch fastpath.

Pins: the sec18 legs live in the owned `usercopy_plan_tests.rs`
— the four EDIT-count legs drop 6 -> 5 with a four-guard-take
census, the sec11 six-site pin accepts either take nearest
each copy, and `sec14_page_table_edit_guard_api_and_unchanged_takes_pin`
now asserts the 5+4 syscall census plus the received site's
take/copy/drop order with no serial and no second lock between
take and drop and logging after the drop. Pre-existing pins
outside this wave's owned files encode the six-accessor /
three-guard posture and need the integrator's usual pin-fix
pass: `lane8_wave11_usercopy_edit_span_both_sites_pin`
(six-accessor count leg), `lane8_wave17_pins` and
`lane8_wave18_pins` guard-census legs (three guard takes); the
wave-13 sec11 pin already accepts either the closure wrap or
the guard take/drop per site. Those legs were not run under
this wave's filtered gate.
Evidence grade unchanged: TESTED (host pins + kernel check),
never booted; QEMU absent.

## Lane 7 sec19 append: arch fastpath try-acquire EDIT step (outcome A)

Branch `orch2/lane7-sec19` from `3d7840357`. This wave lands
the sec12 option-(a) step in try+bail form in
`kernel/src/arch/x86_64/syscall.rs` only (plus pins and this
append): `try_fastpath_lookup` try-takes EDIT via the sec14
try ctor at the sec12 insertion point (`:334`, after
`current_thread_idx()` returned and before the sole blocking
`THREADS[current_idx].lock()` at `:339`), bails `return 0` to
the slowpath holding nothing on contention, and drops the
guard immediately after the REPLY_RECV peer copy (`:584`,
copy at `:579`) — before the REPLY_RECV `CAP_SPACE` try-lock
(`:596`) and before `push_ready_checked_inner` (`:795`). All
other exits drop by RAII. `syscall/mod.rs` is untouched.

Why this shape is provable from bodies (fresh sec19 attempt):

- No lock is held across the try: `current_thread_idx`
  (`scheduler.rs:2589`) drops its `CORE_QUEUES` temporary at
  statement end, entry maintenance is scoped and dropped
  (sec12 rows 0a-0e), and the try is the first lock action.
  Contention therefore restores nothing — there is nothing
  to restore — and the slowpath re-dispatches from the
  original frame.
- Blocker 1 (`push_ready_checked_inner` blocking `THREADS`
  re-locks at `scheduler.rs:1343,1362,1385,1388,1394`) is
  bypassed by scope, not by proof: the guard drops at `:584`,
  strictly before the `:795` call, so no blocking lock runs
  under EDIT on the chained arm. The post-copy bails after
  the drop (reply-target restore, `return 0`) are the
  pre-existing fastpath semantics, unchanged.
- The only blocking take under the guard is
  `THREADS[current]` at `:339` (arch `.lock()` census: this
  one blocking site; all other arch takes are `try_lock`).
  Its holder-progress argument needs the kernel-wide
  no-`THREADS -> EDIT` blocking edge, re-attempted fresh
  here by exhaustive take-site census. Every blocking EDIT
  acquisition in `kernel/src` is one of: the three
  `PAGE_TABLE_EDIT_LOCK.lock()` sites in `vmm.rs` (guard ctor
  `:244`, `map_page` `:550`, `unmap_page` `:610`; the only
  `try_lock` is the try ctor `:257`), the five
  `syscall/mod.rs` accessor sites (`:529,671,1960,3432,3815`
  — EDIT taken outside `with_tcb_mut`, or with no lock held),
  the four `syscall/mod.rs` guard sites (`:2662,3976,4149,
  4262` — lookups completed before the take), and the two
  scheduler accessor sites (`scheduler.rs:3227,3437` — EDIT
  outside the inside `THREADS` lock; the `:3436` pre-read
  scope closes first). Funnel callers were re-read at every
  production site: frame arms inside `with_frame_mut`
  (`mod.rs:845,909,1002,1019,3005`; `CAP_SPACE`, not
  `THREADS`), `mod.rs:2041,4510` (no `THREADS` guard in
  window), `release_provisioned_user_stack`
  (`helpers.rs:251-258`; callers `mod.rs:2153,2188,2221`
  sequential after their `with_tcb_mut` calls), delete path
  (`scheduler.rs:3837` after both `THREADS` scopes close —
  phase-1 block and provisioned-stack block ending `};`
  before `unbind_tcb_objects_for`), `consumer.rs:541`
  (resolve fn; the file's only `with_tcb_mut` is `:758` in a
  later boot fn), `loader/elf.rs`, `loader/mod.rs`,
  `mm/mod.rs` (zero `THREADS` mentions in file), `vmm.rs:851`
  (boot create fn; `vmm.rs` `THREADS` scan is `:1123` in
  `destroy_vspace_inner` only). Two textual scans back the
  census: a `with_tcb_mut` closure-body scan (only false
  positives on single-expression closures, each verified by
  eye) and a per-function co-occurrence scan (six flags, all
  verified scope-separated or doc-comment-only). Residual:
  this is a textual inventory of every EDIT acquisition
  path, the same standard the shipped sec9/sec11/sec15-18
  EDIT-before-THREADS sites already rely on — not a
  type-level proof; SMP boot validation (sec12 step 7) is
  still owed and was not run (QEMU absent).
- Under-guard progress otherwise: every other take in the
  span holds-or-bails (`CAP_SPACE`, peer `THREADS`,
  `CORE_QUEUES` — arch census above; the one SYS_CALL
  Err-arm exception is fixed in sec21: the receiver guard
  drops before the blocking `push_recv` requeue), every
  bail restores
  the reply target by the pre-existing patterns and drops
  the guard by RAII, and the copy span is lock-free and
  quiet (`MessageRegisters::one_word` pure field writes;
  `write_recv_output` -> `copy_to_user` takes no lock;
  validator print-free since sec11). No live serial sits
  between take and drop (sec13; pinned in sec19).

Census after the change: arch EDIT takes 0 -> 1 (try ctor,
first caller); `syscall/mod.rs` unchanged at 5 accessor + 4
guard; `scheduler.rs` unchanged at 2 accessor, guard-free;
`vmm.rs` unchanged at 3 blocking + 1 try; `copy_to_user`
core still lock-free, no internal EDIT.

Disposition of the sec12 conditions after sec19:

- Blocker 1: bypassed by scope (drop before `:795`); the
  kernel-wide inventory above covers the remaining `:339`
  blocking take.
- Blocker 2 (quiet under EDIT): done in sec13; unchanged.
- Blocker 3 (guard API + restructure): API done in sec14;
  restructure-half landed here in try+bail form (no
  whole-function closure wrap needed; entry maintenance
  and `complete_fastpath_switch` stay outside the hold).
- Options (a)/(b) verdicts unchanged: (b) still provably
  deadlocks; (a) now taken in try+bail form. The
  active-vs-peer vspace semantic question at the copy is
  unchanged (sec12 scope limit stands).

Out-of-owned follow-ups for the integrator: the
`copy_to_user` doc exception paragraph (`usercopy.rs:122-143`)
is now stale (this wave does not own `usercopy.rs`), and
lane8 pins encoding the arch-zero-EDIT posture need the
usual pin-fix pass; neither was run under this wave's
filtered gate. Boot validation (sec12 step 7: both
SYS_REPLY_RECV arms, SYS_CALL handoff, funnel race) remains
owed.

Pins: `sec19_fastpath_try_edit_bail_and_copy_scoped_drop_pin`
new (one try-take between lookup and blocking lock with
nothing held across the try, `None => return 0` bail, drop
after copy and before `CAP_SPACE`/`push_ready`, no live
serial and no lock in the copy span, 5+4 / 3+1 censuses
unchanged); sec12/sec13/sec14 pins updated from arch-zero
to exactly-one-try. Gates observed: kernel check from repo
root exit 0; filtered `usercopy_plan` host tests 35/35 pass
(run from `/tmp` via `--manifest-path`). Evidence grade:
TESTED (host pins + kernel check), never booted; QEMU
absent.

## Lane 7 sec20 append: accessor peer-site hoist feasibility (audit-only)

Branch `orch2/lane7-sec20` from `320fff5a0`. This wave
re-reads the five remaining `with_page_table_edit_locked`
sites in `kernel/src/syscall/mod.rs` in full and tests each
against the hoist bar: guard-shaped **only** if the peer
lookup can complete (THREADS released) before the EDIT take
with the same snapshot used, a single copy, the result
captured, and no early return in the span (sec17 pending
template: `sender_tid` lookup at `mod.rs:4141-4143`
completes before the take at `:4149`, single
`write_recv_output` at `:4150-4156`, `drop(_edit)` at
`:4157`, log-only arm after). **Verdict (corrected wave-23 per Lane 8
verify22): S1/S2 qualify formally but are not migrated — the
guard swap is behavior-identical with zero benefit; S3/S4/S5
do not qualify. No migration was attempted;
`syscall/mod.rs` is untouched.**
The only production-adjacent change is the stale
`copy_to_user` doc paragraph in `kernel/src/mm/usercopy.rs`
(comment-only, wave-21 fix, below). Census unchanged:
5 accessor + 4 guard in `syscall/mod.rs`.

Fresh per-site disqualifiers, quoted from the bodies at
this base (line numbers at `320fff5a0`):

- **S1 `SYS_RECV` fastpath (`:529`) — post-drop early
  return.** The take..drop window itself is already
  sec17-shaped: `thread_tid` (`helpers.rs:9-11`, a scoped
  `with_tcb_mut`) completes at `:515` before the take, the
  closure holds exactly one self-copy
  (`write_recv_output(out_ptr, sender_tid, &message,
  &cap_slots, cap_count)`, `out_ptr = frame.r14` at
  `:346`), and the result is captured. The disqualifier is
  the post-drop arm, fresh quote: `if let Err(err) =
  copy_result { serial_println!(...); return
  SYS_ERR_IPC_COPYOUT; }` (`:532-538`, return at `:537`).
  Hoisting cannot cure a control-flow qualifier (there is
  no lookup left to hoist), so the site fails the stated
  no-early-return bar. Honest scope note: the take..drop
  window is single-copy clean; this is the sec16
  inventory's qualifier applied as written, not a claim
  that a guard swap would change behavior.
- **S2 `SYS_RECV` blocked-resume (`:671`) — same early
  return, plus trace coupling.** `sender_tid` lookup
  completes at `:652` before the take; the closure is one
  captured self-copy (`:671-679`). The error arm returns
  before `COPYOUT_END`: quote `:680-686` (`return
  SYS_ERR_IPC_COPYOUT;` at `:685`), with `COPYOUT_BEGIN`
  at `:660-665` and `COPYOUT_END` only on the success path
  at `:688-693`; the site comment states the coupling
  (`:668-670`: "the early return still precedes
  `COPYOUT_END`"). Fails the same bar as S1.
- **S3 `SYS_TCB_CONFIGURE` copy-in (`:1960`) — lookup
  inside, conditional copy, out-var result, triple
  post-drop returns.** Fresh quotes: the EDIT closure
  opens `scheduler::with_tcb_mut(caller_idx, |tcb| {`
  (`:1961`); inside it the root is read (`let
  caller_vspace = tcb.vspace_root;` `:1963`), the copy is
  conditional (`if caller_vspace == PhysAddr::ZERO {
  caller_no_vspace = true; return; }` `:1964-1967`, copy
  at `:1968-1974`); the result is three out-vars
  (`copy_err` / `caller_no_vspace` /
  `caller_thread_found`, `:1957-1959`), not one captured
  `copy_result`; after the drop, three serial+return arms
  follow (`:1977-1992`). The proc12 design comment
  (`:1940-1945`) pins this exact EDIT->caller-THREADS span.
  A pre-take root snapshot would change that pinned span
  and still leave conditionality, out-vars, and the early
  returns — fails "single copy; result captured; no early
  return" on three counts.
- **S4 `SYS_CALL` peer copy (`:3432`) — peer THREADS lock,
  frame writes, and Ready publish inside the span;
  conditional copy.** Fresh quotes: the closure opens
  `scheduler::with_tcb_mut(rx_idx, |tcb| {` (`:3433`)
  after generation/frame/`rax` checks that bail **before
  any copy** (`return None` `:3435`, `return Some(false)`
  `:3439`, `:3445`); the copy runs only under
  `if rx_out_ptr != 0 { if rx_vspace != PhysAddr::ZERO {
  ... write_recv_output_to_vspace(...` (`:3449-3464`);
  the same lock then writes the whole reply frame
  (`rx_frame.rdx = frame.rdx;` … `:3466-3480`) and
  publishes (`tcb.state = ThreadState::Ready;` `:3486`).
  The T5 comment (`:3421-3428`, `:3400-3401`) requires the
  frame write and Ready publish to commit atomically
  under the peer lock. Hoisting a snapshot (generation,
  frame address, root, `r14`) before the taker and
  releasing `THREADS[rx_idx]` across the copy breaks all
  three: stale-peer arms could no longer skip the copy
  (copy-first/decide-later delivers on a stale frame),
  atomic publish becomes two-phase, and EDIT alone does
  not exclude `destroy_vspace` (the sec7 bypass editor
  that takes no EDIT; the THREADS-held-across-copy hold
  is what blocks its scan/reuse — `copy_to_user_in_vspace`
  doc). Lock semantics changed; fails the bar.
- **S5 `SYS_REPLY_RECV` peer copy (`:3815`) — same shape.**
  Fresh quotes: `scheduler::with_tcb_mut(tx_idx, |tcb| {`
  (`:3816`) with pre-copy bails (`return None` `:3821`,
  `return Some(false)` `:3824`); the copy exists only in
  the `tx_frame.rax != SYS_CALL` sub-branch under
  `if tx_out_ptr != 0` (`:3829-3846`, copy at `:3833`);
  frame writes follow in both sub-branches (`:3847-3863`)
  and the publish commits under the same lock
  (`tcb.state = ThreadState::Ready;` `:3867`), per the T5
  comment at `:3802-3811`. Post-drop, a failed
  `frame_result` restores the reply target and returns
  `u64::MAX` (`:3885-3894`). Same hoist objections as S4,
  plus the copy is conditional on a frame field read
  under the peer lock. Fails the bar.

Why sec17 hoisted cleanly but these do not: the sec17
pending copy writes to **self** (`rx_out_ptr = frame.r14`
of the current server, `:4139`, active-space
`write_recv_output`), so the pre-take lookup snapshots
only a `tid` integer and no THREADS guard is needed
across the copy. S4/S5 copy into **peer** address spaces
and interleave peer-frame mutation + publication in the
same critical section; S3 copies conditionally through
out-vars; S1/S2 are self-copies whose only blocker is the
early-return qualifier hoisting cannot address.

`copy_to_user` doc fix (comment-only, flagged wave-21):
the exception paragraph at `mm/usercopy.rs:132-140` still
described the arch fastpath as open. It now states the
fastpath EDIT-holds-or-bails since sec19 (try-take at
`arch/x86_64/syscall.rs:334-337`, `None => return 0`
slowpath bail holding nothing, peer copy at `:579`, drop
at `:584`) and keeps the no-internal-EDIT prohibition for
any THREADS-holding caller. No code changed.

Out-of-owned follow-ups for the integrator: lane8 pins
encoding the open-exception posture now need their usual
fix pass (`lane8_wave13_pins`
`lane8_wave13_sec11_arch_fastpath_open_documented_pin`
legs "stays open" / "documented exception", and
`lane8_wave14_pins` "documented exception" leg). They
were not run under this wave's filtered gate.

Pins: `sec20_accessor_sites_unhoistable_and_doc_holds_or_bails_pin`
new (doc holds-or-bails wording with stale phrases absent;
5+4 census unchanged; CONFIGURE caller lock and both peer
locks inside their EDIT spans; exactly two
`return SYS_ERR_IPC_COPYOUT;` arms). Gates observed:
kernel check from repo root (`cargo check -p
veridian-kernel`) exit 0; filtered `usercopy_plan` host
tests 36/36 pass (run from `/tmp` via `--manifest-path`).
Evidence grade: TESTED (host pins + kernel check), never
booted; QEMU absent.

## Lane 7 sec22 append: push_recv guard census completeness (pins only)

Branch `orch2/lane7-sec22` from `c80d67fe9` (includes the sec21
merge `d4e208c30`). This wave re-enumerates every
`ep.push_recv` call site in `kernel/src/arch/x86_64/syscall.rs`
(census was 3, still 3) and tables the guards held at each call
against the blocking `THREADS` locks inside
`Endpoint::push_recv` (`kernel/src/ipc/endpoint.rs:138-171`:
four sequential scoped `.lock()` takes at `:142` pushed slot,
`:155` tail slot, `:158`/`:164` pushed slot; no nesting, no
`try_lock`). `THREADS` is `[spin::Mutex<Option<ThreadEntry>>]`
(`sched/scheduler.rs:10,202`), non-reentrant, so a caller
holding the pushed slot (or the tail slot) across the call
self-deadlocks. **Verdict: no further self-deadlock or
inversion shape is demonstrated at `syscall.rs` sites;
`syscall.rs` is untouched. Pins only** (`sec22` pin below;
the sec21 pin and the lane8 wave21
`lane8_wave21_fastpath_push_recv_blocking_exception_pin`
already freeze census 3, the site-A drop, and the endpoint
four-lock window).

| Site | Pushed | EDIT | CAP_SPACE | CORE_QUEUES | THREADS[current] | THREADS[receiver] | THREADS[client] |
|---|---|---|---|---|---|---|---|
| A `syscall.rs:458` SYS_CALL Err arm | `receiver_idx` | held (`:334-337`, no drop in arm) | held (`:360`) | held `q` (`:427`) | held (`:339`) | **dropped `:457` (sec21)** | n/a |
| B `syscall.rs:656` REPLY_RECV Err arm | `current_idx` | dropped (`:588`) | held (`:600`) | held `q` (`:634`) | **dropped `:655`** | n/a | **dropped `:654`** |
| C `syscall.rs:703` REPLY_RECV no-next success | `current_idx` | dropped (`:588`) | held (`:600`) | held `q` (`:634`) | **dropped `:701`** | n/a | **dropped `:700`** |

Per-site reading, quoted from the bodies at this base:

- **Site A** (`:453-459`): the Err arm now reads
  `drop(receiver_lock); ep.push_recv(receiver_idx);` — the
  pushed slot's first blocking take (`endpoint.rs:142`) is
  free. The remaining holds create only documented-direction
  edges: `EDIT -> THREADS[receiver/tail]` (blocking here) is
  the sanctioned sec7/sec12 direction (sweep
  `EDIT -> THREADS[*]`, cycle table `:177`; no
  `THREADS -> EDIT` blocking edge in the fresh sec19
  inventory `:790-829`, unchanged by this wave);
  `CAP_SPACE -> THREADS` blocking is pre-existing sanctioned
  (`space.rs:1252` `with_tcb_mut`, cycle table `:181`, reverse
  try-broken); `CORE_QUEUES -> THREADS` blocking is sanctioned
  (`push_ready_checked_inner`, cycle table `:180`);
  `THREADS[current] -> THREADS[receiver/tail]` blocking is
  the one new edge type. Its reverse would need a holder of
  `THREADS[receiver/tail]` blocking-waiting on
  `THREADS[current]` (or on EDIT/CAP_SPACE/CORE_QUEUES):
  peer fastpath takes are try+bail, `with_tcb_mut`
  (`scheduler.rs:1875-1882`) is single-slot, `pop_recv`/
  `pop_send`/`pop_*_already_locked` are sequential-scoped,
  and the one genuinely nested multi-slot locker
  (`push_ready_back_inner`, `scheduler.rs:1019-1026`, tail
  guard alive across the second `.lock()`) can only cycle
  against site A if the running current thread were
  simultaneously a queued receiver/ready target — excluded
  by the queued-implies-blocked scheduler invariant. The
  same invariant excludes site A's abstract tail shape
  (`THREADS[tail]` take at `endpoint.rs:155` with
  `THREADS[current]` held): after
  `pop_recv_already_locked` (`:432`, body
  `endpoint.rs:228-269`) the tail is a `BlockedOnReceive`
  peer, never the executing sender that passed `:345`.
  Not demonstrated; same textual-inventory standard and
  SMP-boot residual as `:824-829`.
- **Sites B/C**: the pushed slot is `current_idx`, whose
  guard drops immediately before each call (`:654-656`,
  `:700-703`); EDIT already dropped at `:588` ("drop it
  before CAP_SPACE / push_ready below"). Held set is only
  `CAP_SPACE` + `CORE_QUEUES`, both sanctioned
  `-> THREADS` directions above with try-broken reverses.
  No self-conflict shape remains.
- **Endpoint-internal site** (`endpoint.rs:482`, via
  `receive()`): the `THREADS[receiver_idx]` take at `:479`
  is an `if let` temporary that closes before
  `self.push_recv(receiver_idx)` at `:482`; slowpath callers
  reach it under `with_endpoint_mut` (`CAP_SPACE`) only
  (`syscall/mod.rs:390-394,4038-4040,4192-4194`), with
  `with_tcb_mut` calls sequential and closed. The eight
  direct slowpath `ep.push_recv` sites (`mod.rs:253,3314,3348,3415,3516,3583,3611,4029`)
  spot-checked this wave share that shape (inside
  `with_endpoint_mut`, preceding `with_tcb_mut` closed);
  they are outside Lane 7 owned files and no exception was
  exhibited there either. Census note only; no change.

Pins: `sec22_push_recv_census_guard_table_pin` new
(census 3 = 1 receiver + 2 current; site-A receiver drop
with EDIT still held and the sole EDIT drop after it;
sites B/C client+current drops inside their windows;
single EDIT try-take; endpoint four blocking sequential
takes thread/tail/thread, zero `try_lock`, one internal
`receive()` requeue after its scoped lock). Gates observed:
kernel check from repo root (`cargo check -p
veridian-kernel`) exit 0; filtered `push_recv` +
`usercopy_plan` + `lane8_wave21` host tests pass (run from
`/tmp` via `--manifest-path`). Evidence grade: TESTED
(host pins + kernel check), never booted; QEMU absent.
SMP boot validation (sec12 step 7) remains owed.

## Lane 7 sec23 append: queued-implies-not-running invariant audit (pins only)

Branch `orch2/lane7-sec23` from `e64619a43` (wave-24 tip). This
wave audits the scheduler invariant sec22 site-A safety rests
on: while the SYS_CALL Err arm (`arch/x86_64/syscall.rs:458`)
holds `THREADS[current]` + `CAP_SPACE` + EDIT +
`CORE_QUEUES[cpu]` across `ep.push_recv(receiver_idx)`, no live
enqueue path can cycle back onto a THREADS lock already held.
Every queue/push_ready/block/enqueue body in
`sched/scheduler.rs` was read whole at this base, plus
`lifetime.rs` claim/switch-out transitions, the endpoint
primitives, and the arch fastpath bodies. **Verdict: no
counterexample is demonstrated; `syscall.rs` and
`scheduler.rs` are untouched. Pins only**, with the invariant
stated at textual-inventory grade (same standard as sec22).

**Invariant (refined).** A thread linked in a `CORE_QUEUES`
ready queue always has `active_on_cpu.is_none()` and a state
outside `{Running, Blocked*}`. The stricter "linked implies
Ready" is false in two named windows: delete phase 1
publishes Inactive+dying (`scheduler.rs:3719-3722`) before
phase 3 unlinks (`:3781`), and `configure_user_thread` sets
Inactive (`:3312`) under a `!is_active()` gate (`:3235`) that
admits a Ready thread, leaving it linked until a claim purge
(`:1483`) or START re-enqueue. Neither window links a Running
or Blocked thread, so the load-bearing half stands. One
further transient: `claim_next_inner` publishes Running
(`:1470`) before unlinking (`:1479`) — both under the
caller-held queue lock, so no same-queue enqueuer can observe
the overlap, and every non-queue THREADS taker that can see
Running refuses to enqueue it (checked gate; unblock/timer
state arms).

**Enqueue census.** Direct `ready[pri]` writes exist only in
the two linkers and the unlinker (5 touches incl. 2 head
reads). All 18 live insertions funnel through
`push_ready_checked_inner` (def `:1336` + 17 calls) or
`enqueue_ready_identity` (def `:1406`; calls at release
`:1321`, completion `:1568`). The checked linker validates
`Ready && active_none && !dying && assigned==cpu` twice
(`:1347-1350`, `:1366-1369`), dedup-removes first (`:1360`),
refuses `tail==idx` (`:1382`), and takes tail then idx as
sequential scoped if-lets (`:1385`, `:1388`) — never nested.
`push_ready_back_inner` (`:1014`, unchecked, tail guard held
across the idx take) has a definition and **zero callers**;
its nested shape is dead code, excluded by census pin, not
by a state gate. Per-site pre-states, each re-validated
inside the checked linker under the destination queue lock:
rollback-migration Ready+is_migrating (`:1169-1176`); mailbox
drain Ready+active_none+is_migrating with assigned switched
under the TCB lock (`:1604-1622`); fresh create Ready
(`:1784`); timer Blocked->Ready only when active_none, else
deferred, SwitchingOut pending-wake, Running untouched
(`:2145-2213`); unblock Blocked->Ready only when active_none
else deferred (`:2483-2497`), Ready-arm re-enqueue deferred
when active (`:2524-2532`), SwitchingOut deferred
(`:2511-2522`); priority was_ready (`:2728-2734`); resume
Suspended->Ready (`:2870-2876`); affinity/migrate rollbacks
on Ready+active_none (`:2960`, `:3070`, `:3081-3089`);
start Inactive/Suspended->Ready (`:3369-3377`); fault-reply
Faulted/BlockedOnException->Ready (`:3529-3638`); steal
candidate Ready+active_none under try_lock + source queue,
removed under the same queue (`:4584-4613`), failures
re-enqueued checked (`:4623-4637`); arch chained client
BlockedOnReceive+active_none validated (`syscall.rs:541,560`),
Ready published under `client_lock` (`:787-788`), dropped,
then checked (`:790-804`). Non-enqueue Running publishes
never link: claim unlinks under the queue lock, blocked
handoff and fastpath direct Running (`syscall.rs:471,666`)
take peers that were Blocked and endpoint-popped, idle is
born Running and never queued (`:1733`), cancel-switch-out
restores Running from SwitchingOut (never linked).

**Counterexamples attempted.** (1) Enqueue of the running
current thread: the executing thread is Running+active until
its switch-out completes; the checked gate refuses it, and
same-cpu enqueuers additionally need the `CORE_QUEUES[cpu]`
site A already holds (try_lock at `syscall.rs:427` — a
concurrent timer/claim/unblock on this cpu cannot proceed;
unblock takes the queue before the TCB slot, `:2464-2465`).
(2) Wake-during-switch: SwitchingOut wakes defer via
`note_pending_wake` in unblock (`:2511`), timer (`:2182`),
and block_current's own fence (`:2348`); completion clears
`active_on_cpu` (`:1538`) and publishes via `lifetime::
complete_switch_out` (`lifetime.rs:209-215`) before any
enqueue (`:1568`), and a racing delete in that gap is
refused by the checked gate (`:1348`). (3) Double-enqueue:
checked dedup-removal (`:1360`) plus unlink-before-mailbox
in migrate/steal paths. (4) Site-A cycle via ready tail/idx
equal to current or receiver: current is Running (never
linked), receiver is BlockedOnReceive+active_none on the
same cpu (`syscall.rs:393-397`) and already endpoint-popped
(`:432`); holders of receiver/tail THREADS slots are
queue-first, single-slot (`with_tcb_mut`, delete phase 1),
try-only (fastpath peers), or EDIT-first (CONFIGURE/delivery
funnels) — none blocks THREADS[receiver/tail] -> THREADS
[current]/CORE_QUEUES/EDIT/CAP_SPACE. No shape closes.

**Residual (not demonstrated, no fix).**
`release_unentered_claim` (`:1307-1322`) re-enqueues via
`enqueue_ready_identity`, which locks `CORE_QUEUES[cpu]`;
three of its four call sites sit in `do_switch_inner`
(`:2013,2054,2059`) under a caller-held queue lock — a latent
self-relock if reached. The arms appear unreachable by the
same inventory (claim+validate are queue-serialized; no
other-cpu path mutates a Running+active TCB's state or
assignment — suspend/delete/migrate/fault-reply all refuse
active targets), and a textual pin cannot demonstrate
reachability; QEMU is absent. Recorded for the integrator;
failing-pin-first would need a reachable interleaving.

Pins: `sec23_queued_implies_not_running_enqueue_census_pin`
new (census 18+1 checked, back-linker definition-only,
enqueue_ready_identity 3, ready[] touches 5; checked-gate
twice-validated needles; dedup-before-link; scoped
tail-before-idx takes; claim_ready gates + Running-before-
unlink order; unblock/timer deferral order + 3 deferral
publishes; completion clear-before-enqueue; site-A receiver
and chained-client fastpath legs; release census 3+1). Gates
observed: kernel check from repo root (`cargo check -p
veridian-kernel`) exit 0; filtered `push_recv` 5/5,
`usercopy_plan` 39/39, `sec23` 1/1 host tests pass (run from
`/tmp` via `--manifest-path`, `RUST_MIN_STACK=67108864`).
Evidence grade: TESTED (host pins + kernel check), never
booted; QEMU absent. SMP boot validation (sec12 step 7)
remains owed.

## Lane 7 sec24 append: release_unentered_claim self-relock reachable (arm A), locked variant landed

Branch `orch2/lane7-sec24` from `8d7163eff` (wave-25 tip).
Resolves the sec23 residual above. Line numbers are post-fix
at this base unless marked pre-fix. **Verdict: reachable for
arm A; fixed minimally in `scheduler.rs` only.**

**Lock-state table.** `CORE_QUEUES` is
`[spin::Mutex<CoreQueue>; 4]` (`scheduler.rs:178`, pre-fix):
non-reentrant, so any re-lock by the holder deadlocks that
CPU. Every `do_switch_inner` caller holds
`CORE_QUEUES[cpu]` across the call: `yield_now` (`:2314`
post-fix, via `reschedule_current_inner`), `timer_tick`
try_lock (`:2128` pre-fix) via `timer_tick_inner` ->
`reschedule_current_inner`, `block_current` (`:2329`),
`suspend_thread_identity` Running arm (`:2791`, same-cpu
guarded), `fastpath_switch` (`:3891`). The unlocked
`release_unentered_claim` requeued via
`enqueue_ready_identity`, which locks `CORE_QUEUES[cpu]`
(`:1433` post-fix): any firing do_switch arm self-relocks.
The fourth site, `execute_switch` `:4417` post-fix (defensive
cpu>=4 arm), runs after every caller has dropped the queue
lock (`yield_now`/`block_current`/`fastpath_switch` scoped
blocks, `suspend_thread_identity` loop exit, `timer_tick`
scope end) and stays unlocked-correct.

**Arm A (destination revalidation, sites pre-fix
`:2013,2054,2059`; post-fix `:2035,2076,2081`) — REACHABLE.**
The release guard (shared `unclaim_to_ready`, `:1332`)
proceeds only for Running + active-on-this-cpu +
switch_out-none, so a firing arm A reaches the re-lock only
when the failing conjunct is `assigned_cpu` or `!dying`
(`:2027`). Dying is excluded: the only setter is delete
phase 1 (`:3741`, pre-fix `:3719`), gated by
`delete_admissible` refusing Running/active targets, and it
publishes Inactive in the same critical section, which the
release guard would refuse anyway. Assignment is not
excluded: `set_affinity_identity` (`:2914`) snapshots
state/is_active/assigned under the TCB lock (`:2943`),
drops it, and its non-Ready branch guards only on the
snapshot (`:3021`) before writing `assigned_cpu` (`:3030`)
under a generation+dying recheck only. A Suspended thread
(snapshot passes: not Ready/Blocked/Running/active) can be
resumed (`:2895` post-fix Ready publish under the queue
lock) and claimed (`state=Running`, `active=Some(cpu)`,
assigned==cpu) by a queue-lock holder on cpuA between the
snapshot and the setter; the setter on cpuB then moves the
assignment under the claim, arm A fires, the guard passes,
and the old code re-locked the held spin mutex. Other
arm-A mutators were excluded by census: wake arms refuse
Running (timer/unblock state matches), remote
`begin_switch_out` needs `active==its cpu` plus that cpu's
queue lock, mailbox drain (`:1639` post-fix) needs
Ready+migrating, and entry deletion needs the phase-1
Inactive publish first.

**Arms B/C (old fence broken) — not demonstrated reachable.**
Non-idle callers install the fence via
`begin_switch_out_locked` (`switch_out=Some` +
`state=SwitchingOut` atomically, pre-fix `:1298-1299`) in
the same queue-lock hold just before claiming. Between
install and check, the only fence removers are
`cancel_switch_out_locked` callers (same-cpu do_switch arms
and the fastpath else-arm, all queue-lock serialized;
`execute_switch` cpu>=4 cancel needs a published
PendingSwitch for the current epoch, which cannot exist
yet) and `complete_switch_out_record`, which restores the
fence on epoch mismatch. Idle-old calls skip B/C entirely.
The locked variant covers these sites regardless.

**Fix.** `release_unentered_claim` (unlocked, `:1309`) and
new `release_unentered_claim_locked` (`:1322`) share
`unclaim_to_ready` (`:1332`); all three do_switch sites use
the locked variant, which requeues via
`push_ready_checked_inner(q, ...)` on the already-held
queue (no IPI is lost: every do_switch caller's cpu is its
current cpu, suspend's Running arm included). Mirrors the
resume/migrate already-locked checked-linker pattern.
Failing-pin-first: the sec24 pin failed pre-fix (0 locked
sites), passes post-fix; the sec23 census pin was updated
for the one new checked-linker call and the release census
(3+1 unlocked becomes 0+1, locked 3).

**Residual (documented, not fixed here).** The affinity
snapshot-to-setter gap itself remains: after the fix, the
raced interleaving above leaves the thread Ready with the
new assignment but queued nowhere (the checked linker
refuses the assignment mismatch), instead of deadlocking
the CPU. Closing it needs a state/active recheck under the
TCB lock at the setter (`:3024` post-fix region); recorded
for the integrator as a separate lane item.

Pins: `sec24_release_unentered_claim_locked_variant_pin`
new (locked census 3+0 in do_switch, unlocked census 1 in
execute_switch, locked body checked-linker-only, shared
guard needles, affinity snapshot<guard<setter order, fence
install + epoch-guard anchors). Gates observed: kernel
check from `/tmp` (`cargo check -p veridian-kernel` via
`--manifest-path`) exit 0; filtered `sec24` 1/1, `sec23`
1/1, `push_recv` 6/6, `usercopy_plan` 40/40 host tests pass
(`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`RUST_MIN_STACK=67108864`). Evidence grade: TESTED only;
no QEMU on host, never booted.

## Lane 7 sec25 append: set_affinity snapshot-to-setter recheck (sec24 residual closed)

Branch `orch2/lane7-sec25` from `08077b1f6` (wave-26 tip).
Closes the sec24 residual above. Line numbers are post-fix
at this base unless marked pre-fix. **Verdict: reachable;
fixed minimally in `scheduler.rs` only.**

**Trace.** `set_affinity_identity` (`scheduler.rs:2914`)
snapshots `assigned_cpu`/`state`/`active_on_cpu`/`affinity`
under the TCB lock (`:2942-2945` pre-fix numbering), drops
the lock, and in the current-CPU-invalid non-Ready branch
guards only on that snapshot (blocked `:3012`, Running/active
`:3021`) before writing `affinity_mask` + `assigned_cpu`
under a generation+dying-only recheck (pre-fix `:3026-3030`).
A Suspended snapshot passes every guard; a concurrent
`resume_thread_identity` publishes Ready (`:2895`) and enqueues
on the old CPU between snapshot and setter, and a claim there
publishes Running+active (`claim_next_inner` `:1492-1493`).
The setter then moves `assigned_cpu` under the claim. Post-
sec24 the locked release requeues through the checked linker,
which refuses the assignment mismatch, so the thread ends
Ready+assigned-elsewhere queued nowhere: a lost wakeup
instead of the pre-sec24 self-relock deadlock. The Ready
branch already rechecks state under the queue lock (`:2970`),
and the current-CPU-valid branch writes only the mask (no
assignment move), so only the non-Ready setter needed the
recheck.

**Fix.** Under the same TCB lock at the setter
(`scheduler.rs:3029-3031` post-fix), refuse with
"thread state changed during affinity migration" when
`entry.tcb.state != state` (the snapshotted non-Ready shape)
or `entry.tcb.active_on_cpu.is_some()`, before either write;
the refusal leaves mask and assignment unchanged and the
caller (SYS_SET_AFFINITY, `syscall/mod.rs:4447`) surfaces the
error for retry with a fresh snapshot. The post-write IPI
arm (`:3034`) is now unreachable in this branch and is kept
as defense in depth. Failing-pin-first: the sec25 pin failed
pre-fix ("setter rechecks snapshotted state (sec25)"), passes
post-fix.

**Residual (documented, not fixed here).** Two concurrent
non-Ready setters can still interleave: both snapshots see
the same unqueued state, so state+active still match and the
later writer overwrites the earlier `valid_cpu` (each in its
own mask; the thread is unqueued, so no lost wakeup, only
last-writer-wins placement). A missing TCB at the setter
still falls through to `Ok(())` with no write. Neither is the
sec24 interleaving; recorded here for the integrator.

Pins: `sec25_set_affinity_setter_state_recheck_pin` new
(setter window from last THREADS lock to the assignment
write carries both rechecks and the refusal string before
the mask write). Gates observed: kernel check from `/tmp`
(`cargo check -p veridian-kernel` via `--manifest-path`)
exit 0; filtered `sec25` 1/1, `sec24` 1/1, `sec23` 1/1,
`push_recv` 6/6, `usercopy_plan` 41/41, `set_affinity` 1/1
host tests pass
(`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`RUST_MIN_STACK=67108864`). Evidence grade: TESTED only;
no QEMU on host, never booted.

## Lane 7 sec26 append: set_affinity missing-TCB setter fallthrough (sec25 residual closed)

Branch "orch2/lane7-sec26" from "c45dcbd61". Closes the
sec25 residual above. Line numbers are post-fix at this
base unless marked pre-fix. **Verdict: reachable in code
shape; fixed minimally in "scheduler.rs" only (plus pin).**

**Trace.** "set_affinity_identity" ("scheduler.rs:2914")
snapshots the entry under the TCB lock (":2938-2945"),
drops the lock, and in the current-CPU-invalid non-Ready
branch re-locked the slot with an if-let-Some setter
(pre-fix ":3024-3046") guarding only generation+dying and
(sec25) state+active rechecks inside the Some arm. A
missing entry then wrote nothing and fell through to the
trailing Ok: success without effect, which the sole
caller SYS_SET_AFFINITY ("syscall/mod.rs:4447") surfaces
as return 0. Reachable when the thread is deleted between
the snapshot lock drop and the setter lock (slot now
None), or for a forged absent entry at the setter; by
construction a missing entry at the setter is always a
post-snapshot deletion, since the snapshot itself refuses
missing ("thread not found", ":2938") and stale
generation (":2940"). Contrast the Ready migration
branch, whose identity recheck already refuses a missing
entry via ok_or ("thread not found", ":2967") before any
write, and the generation/dying rechecks, which refuse
with "stale thread identity".

**Fix.** The non-Ready setter now binds the entry with a
let-else ("scheduler.rs:3025-3027" post-fix) that returns
Err("stale thread identity") before either write (mask
":3034", assignment ":3035"), consistent with the
generation/dying refusal in the same block; on refusal
mask and assignment are untouched (nothing to touch,
the entry is absent). The current-CPU-valid mask-only
setter carried the same fallthrough (pre-fix an
else-if-let-Some at ":3052" falling to Ok); it now binds
with a let-else Err("stale thread identity")
(":3055-3057") before its mask write (":3061"). No
legitimate caller depends on Ok-on-missing: grep shows
the only caller is SYS_SET_AFFINITY ("syscall/mod.rs:4447",
Err maps to u64::MAX for retry with a fresh snapshot) plus
the uncalled "set_affinity" wrapper (":2906").
Failing-pin-first: the sec26 pin failed pre-fix
("non-Ready setter no longer falls through on a missing
entry (sec26)"), passes post-fix.

**Residual (documented, not fixed here).** The Ready
migration internal mask writes (":2979-2981" and rollback
writes ":2985-2987", ":3004-3006") remain if-let-Some; a
missing entry there does not fall through to a plain Ok
(the migration proceeds through "begin_remote_migration"
or refuses there), so it is outside the sec26 setter
fallthrough. The sec25 two-concurrent-non-Ready-setters
last-writer-wins placement also remains.

Pins: "sec26_set_affinity_missing_tcb_setter_pin" new
(non-Ready setter window carries the let-else missing
refusal before the mask write and no if-let-Some
fallthrough; mask-only setter likewise; Ready ok_or
contrast anchor kept). Gates observed: kernel check from
"/tmp" ("cargo check -p veridian-kernel" via
"--manifest-path") exit 0; filtered "sec26" 1/1, "sec25"
1/1, "sec24" 1/1, "set_affinity" 2/2, "usercopy_plan"
42/42 host tests pass
("CARGO_TARGET_DIR=/home/leonardo/veridian-os/target",
"RUST_MIN_STACK=67108864"). Evidence grade: TESTED only;
no QEMU on host, never booted.

## Lane 7 sec27 append: Ready-migration internal write atomicity (sec26 residual)

Branch "orch2/lane7-sec27" from "694fe2c95" (wave-28 tip).
Closes the sec26 residual above. Line numbers are post-fix
at this base unless marked pre-fix. **Verdict: the named
vanish/recycle race is not reachable; an adjacent
in-flight-migration gap in the same recheck is reachable
in code shape and fixed minimally in "scheduler.rs" only
(plus pin).**

**Lock discipline trace.** The Ready branch of
"set_affinity_identity" ("scheduler.rs:2914") holds the
source core queue lock ("CORE_QUEUES[current_cpu].lock()",
":2964") across the whole migration, but the per-slot
THREADS lock (spin mutex, ":10", ":202") is dropped and
reacquired at every internal step: identity recheck
(":2966-2976", dropped at scope end), queue removal
("remove_from_ready_queues_inner" re-locks per neighbor),
the mask write (":2980", a temporary guard), begin
("begin_remote_migration" ":1087"), both rollbacks, and
the checked requeue. Holding THREADS across the branch
instead would self-deadlock those helpers, so the queue
lock plus per-step revalidation is the discipline to pin.

**Vanish/recycle: not reachable.** The only slot erase is
delete phase 3 ("*thread = None", ":3842"), which runs
under the assigned CPU queue lock after an identity match
(":3810-3818"); the Ready branch never changes the
assignment (still source until the destination drain
flips it), so a concurrent deleter blocks on the held
source queue until both rollbacks finish. Recycling
needs a None slot ("alloc_slot" ":889") and installs a
fresh monotonic generation ("tcb.rs:336"; the reserved
placeholder is Inactive generation 0), so no mask write
or rollback can land on a recycled occupant: the occupant
is frozen while the queue is held. A delete phase-1 flip
to Inactive+dying ("delete_thread_identified_inner"
":3724", admissible for Ready with no users and no active
CPU, "lifetime.rs:268-285") uses only the THREADS lock
and can land in a dropped window, but begin revalidates
dying/state/assigned/active under the THREADS lock
(":1089-1096") and refuses, the rollback requeue
revalidates generation/Ready/dying/assigned in the
checked linker (":1368-1372") and refuses, and the
destination drain revalidates generation/state/dying/
migrating/sequence before flipping the assignment
(":1626-1644"). The flip costs a refused migration on a
dying entry that the deleter then erases; no lost wakeup
and no recycled-slot write.

**Demonstrated gap and fix.** The Ready identity recheck
(pre-fix ":2968-2971") pinned generation, assignment,
Ready, and dying, but not "is_migrating". A second setter
(or a TCB-migrate caller) queued behind an in-flight
migration on the source queue sees assignment still
source and state still Ready, passes the recheck, removes
(nothing queued), writes its mask with no assignment
following, fails begin at the "is_migrating" refusal
(":1096"), and its rollback restores its own snapshot
mask (clobbering the first setter mask when the snapshot
predates that write) and requeues the in-transit thread
on the source queue: double placement, source queue plus
target mailbox, with the drain later accepting it onto
the target. The fix adds "entry.tcb.is_migrating" to the
recheck ("scheduler.rs:2972" post-fix), mirroring the
"migrate_thread_core_identity" snapshot (":3097") and
begin; refusal returns before removal and before the
mask write, leaving the in-flight migration untouched
for the caller to retry after the drain. Failing-pin-
first: the sec27 pin failed pre-fix ("Ready recheck
refuses an in-flight migration (sec27)"), passes
post-fix.

**Residual (documented, not fixed here).** The Ready
internal mask writes stay if-let-Some without a
generation recheck, safe under the frozen-occupant
invariant pinned above (queue held, assignment still
source, erase needs the queue lock). The sec25
two-concurrent-non-Ready-setters last-writer-wins
placement also remains.

Pins: "sec27_set_affinity_ready_migration_atomicity_pin"
new (recheck window carries generation/dying/is_migrating
under the held queue before removal; step order queue,
removal, mask, begin, enqueue with both rollbacks
restoring the snapshot mask on the held queue; erase
under queue lock after identity match; alloc requires
None; begin and drain revalidation predicates before any
assignment flip). Gates observed: kernel check from
"/tmp" ("cargo check -p veridian-kernel" via
"--manifest-path") exit 0; filtered "sec27" 1/1, "sec26"
1/1 (pin unchanged), "sec25" 1/1, "sec24" 1/1,
"set_affinity" 4/4, "usercopy_plan" 43/43 host tests pass
("CARGO_TARGET_DIR=/home/leonardo/veridian-os/target",
"RUST_MIN_STACK=67108864"). Evidence grade: TESTED only;
no QEMU on host, never booted.

## Lane 7 sec28 append: is_migrating write order vs the set_affinity snapshot (sec27 residual)

Branch "orch2/lane7-sec28" from "dc9482e2b" (wave-29 tip,
which already carries the sec27 fix as "c1e5c5d3f"). Line
numbers at this base. **Verdict: the write order is safe
at all three sites; no source fix. Pins and this append
only, "scheduler.rs" untouched, sec27 pin unchanged and
passing.**

**Flag write census.** "scheduler.rs" carries exactly one
"is_migrating = true" (begin, ":1108") and three
"is_migrating = false" writes (both rollbacks and the
drain). Every write runs under the "THREADS[thread_idx]"
lock, so no lock-obeying reader can observe a torn
assignment/flag pair.

**Site 1, begin sets.** "begin_remote_migration"
(":1076") locks the slot (":1087"), refuses an in-flight
migration (":1096-1098"), then sets the flag (":1108").
It never writes "assigned_cpu", so flag-true always pairs
with the source assignment.

**Site 2, drain clears.** "drain_push_mailbox" (":1598")
revalidates generation, source assignment, Ready, not
dying, inactive, migrating, sequence, and destination
under one lock hold (":1624-1633"), then writes the
target assignment (":1639") BEFORE clearing the flag
(":1640"); the two writes are adjacent under the same
hold. The reverse-window premise (clear before flip)
does not occur. The rollback clears never flip either:
"rollback_remote_migration" (":1141-1144") is guarded to
source assignment and migrating, and
"rollback_timed_out_migration" (":1169-1177") adds Ready
and sequence equality, assignment still source, so
not-migrating at the source after a rollback is truthful
(the checked linker requeues it there, ":1368-1372").

**Site 3, setter recheck.** The snapshot in
"set_affinity_identity" (":2936-2946") reads assignment,
state, active, and affinity but never reads
"is_migrating": the Ready recheck is the only flag gate.
Forward interleaving (snapshot Ready, begin sets the
flag, recheck runs) is refused: the recheck
(":2966-2972"), under the held source queue lock
(":2964"), pins snapshot assignment (":2969") then
not-migrating (":2972") before refusing. Flag set
refuses; drain completed refuses on assignment; drain in
progress blocks the recheck on the slot lock, then
refuses on assignment. This is the sec27 wording and it
holds.

**No stale-assignment write on any setter branch.**
Ready writes mask only (":2981"), then its own begin
revalidates (":2983") and failure restores the snapshot
mask (":2987"); assignment moves only through
begin-mailbox-drain revalidation. The non-Ready setter
writes mask and "valid_cpu" (":3035-3036") under the slot
lock after generation, dying, state-equality, and
inactive rechecks (":3029-3034"); "valid_cpu" is a set
bit of the new mask and the branch condition excludes
the snapshot current, so it never writes the snapshot
source back, and migrating implies Ready (begin gate
":1091"; "lifetime.rs:237" refuses migrating claims), so
an in-flight migration cannot pass the state-equality
recheck. The mask-only branch (":3055-3062") writes no
assignment at all.

**Residual (documented, not fixed).** A mask-only setter
racing a drain can leave the new mask excluding the
drain target: the mask write serializes either side of
the drain lock, and the assignment ends at the target
either way. That end state is reachable without any race
("migrate_thread_core_identity" checks no mask,
":3077-3105"), so it is placement semantics, not the
flag-order window named here; changing it would alter
the sec25-27 contracts. The pull-task begin after queue
release (":4657") was also traced: its requeue is fenced
by the checked linker's assignment equality and claims
by the not-migrating fence, so no setter window depends
on it.

Pins: "sec28_is_migrating_write_order_pin" new (flag
write census 1 set / 3 clears; begin lock-refuse-set with
no assignment write; drain predicate-flip-clear adjacency;
both rollback guards before their clears with no
assignment write; snapshot reads no flag; recheck orders
assignment, flag, refusal; migrate snapshot refusal
before begin). Gates observed: kernel check from "/tmp"
("cargo check -p veridian-kernel" via "--manifest-path")
exit 0; filtered "sec28" 1/1, "sec27" 1/1 (pin unchanged),
"sec26" 1/1, "sec25" 1/1, "set_affinity" 5/5,
"usercopy_plan" 44/44 host tests pass
("CARGO_TARGET_DIR=/home/leonardo/veridian-os/target",
"RUST_MIN_STACK=67108864"). Evidence grade: TESTED only;
no QEMU on host, never booted.
