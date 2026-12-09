# Active-space `copy_to_user` EDIT-hold audit (Lane 7, Wave 12)

Base: `4315da3a5` (wave-11 integrated). Branch: `orch2/lane7-sec10`.
Scope: the active-space `copy_to_user` (`kernel/src/mm/usercopy.rs:121`),
its two wrappers in `kernel/src/syscall/helpers.rs`, and every caller of
those wrappers. The wave-9 audit
(`2026-12-09-page-table-edit-lock-audit.md`, scope limits) explicitly
did not audit these callers' lock sets. Method: exhaustive symbol
search for `copy_to_user(`, `write_recv_output`, and
`write_fault_snapshot_output` over `kernel/src`, then a full read of
every call site's enclosing context. No production code changes.

## Verdict

**DEFERRED — no sound whole-entry EDIT hold exists within the owned
scope.** One caller (the arch fastpath, below) holds
`THREADS[current]` and `THREADS[peer]` across the copy, so taking
EDIT inside `copy_to_user` there creates the same
`THREADS -> EDIT` vs `EDIT -> THREADS` AB-BA cycle as sec7 blocker
B1. The six `syscall/mod.rs` sites hold no lock at the copy and
could be wrapped per-site, but landing those wraps now would split
the posture (the sole peer-destination site stays open), would run
the validator's serial debug print under EDIT on the fault path,
and cannot be completed without restructuring the arch fastpath —
a file this wave does not own. The hold is therefore deferred
whole, with the exact conditions a future wave must meet (below).
Nothing here changes the wave-11 in-vspace hold.

## Mechanism being held

`copy_to_user` (`mm/usercopy.rs:121-177`) first runs
`validate_user_window` (`:502-543`), which walks every page of the
range through `PageTableManager::translate` on the **active** PML4
(`active_pml4()`, `:511`) — lock-free direct table reads
(`mm/vmm.rs:586` ff.) — and only then copies with a fault-recovering
`rep movsb`. The window this audit would close is the same class as
the pre-sec9 in-vspace residual: a funnel editor (unmap/remap/
protect, e.g. `SYS_FRAME_UNMAP`) landing between validation and the
copy can unmap the destination mid-window; the recovery arm then
returns `Unmapped` behind a possibly torn prefix. Holding EDIT
across validate+copy excludes funnel editors, because both funnels
take the same lock before touching any PTE (`mm/vmm.rs:506`, `:566`;
accessor `with_page_table_edit_locked` at `:229-232`).

Two facts shape every option below:

- The accessor must be taken **before** any `THREADS` slot lock:
  funnel shootdowns sweep every `THREADS` slot under the edit guard
  (`mm/tlb.rs:493-502`; the slot `.lock()` at `:495` precedes the
  vspace check, so it blocks even for unrelated vspaces). This is
  sec7 fix (a), already landed for both in-vspace sites in sec9.
- `validate_user_window` prints on translation failure
  (`mm/usercopy.rs:521-525`, `[DEBUG USERCOPY] ...`), taking the
  `SERIAL` mutex (`serial.rs:29`) via `serial_println!`. A naive
  hold would put serial output under EDIT on exactly the fault
  path, violating the sec9 discipline (no serial/sleep/alloc/IPI
  under EDIT; sec9 defers caller logging until after the guards
  drop). Removing or deferring that print is a precondition for
  any future hold; it also serves `copy_from_user`, so it is not a
  copy-site-local tweak.

## Caller inventory (complete)

`copy_to_user` has exactly two call sites in production code, both
wrappers in `syscall/helpers.rs`: `write_recv_output` (`:328`) and
`write_fault_snapshot_output` (`:386`). Their callers:

| # | Site | Destination ownership | Locks held at the copy |
|---|---|---|---|
| A1 | `syscall/mod.rs:528` (`SYS_RECV`, received arm) | Self: `out_ptr = frame.r14` (`:346`), receiver is current | **None.** The endpoint receive (`:390-394`), cap deposit (`:436`, its `CAP_SPACE` guard drops inside `try_deposit_received_caps`), and every `with_tcb_mut` (revalidate `:422`, deposit-error store `:443`, syscall checks `:467/:485/:497`) and `thread_tid` (`:515`) complete before the copy. Error serial + `return SYS_ERR_IPC_COPYOUT` follow the copy (`:530-535`). |
| A2 | `syscall/mod.rs:665` (`SYS_RECV`, blocked-resume arm) | Self: `out_ptr = frame.r14`, resumed thread is current | **None.** `take_pending_ipc` (`:580`) and all `with_tcb_mut` checks (`:595/:613/:625/:628`) and `thread_tid` (`:649`) complete before the copy. The `COPYOUT_BEGIN`/`COPYOUT_END` trace events bracket it outside any guard (`:656-684`); on error it logs and returns before `COPYOUT_END`. |
| A3 | `syscall/mod.rs:2539` (`SYS_TCB_FAULT_GET_SNAPSHOT`, via `write_fault_snapshot_output`) | Self (caller): `frame.rsi` | **None.** `lookup_typed_cptr`, `current_cspace_root`, `bound_tcb_identity`, `thread_cspace_root_id`, isolation check, and the snapshot read (`with_tcb_mut` at `:2517-2523`) all complete before the copy; the `match` logs only after it returns (`:2540-2545`). The wrapper's null-pointer guard (`helpers.rs:366-368`) runs before the copy core. |
| A4 | `syscall/mod.rs:3845` (`SYS_REPLY_RECV`, chained arm) | Self: `frame.r14` of the server (current) | **None.** Next-client snapshot (`with_tcb_mut :3796-3822`) and `try_deposit_received_caps` (`:3827`) complete before the copy; error serial follows it (`:3847-3852`). |
| A5 | `syscall/mod.rs:4010` (`SYS_REPLY_RECV`, blocked-resume arm) | Self: `frame.r14`, resumed thread is current | **None.** Pending take (`:3973`) and all `with_tcb_mut` checks complete before; `sender_tid`'s `with_tcb_mut` (`:4008`) completes immediately before the copy. Error serial follows it (`:4017-4021`). |
| A6 | `syscall/mod.rs:4115` (`SYS_REPLY_RECV`, received arm) | Self: `frame.r14` of the server (current) | **None.** Endpoint receive (`with_endpoint_mut :4050-4052`), deposit (`:4060`), and all `with_tcb_mut` checks (`:4074/:4091/:4103/:4114`) complete before the copy. Error serial follows it (`:4118-4122`). |
| A7 | `arch/x86_64/syscall.rs:569` (fastpath `SYS_REPLY_RECV`, via `write_recv_output`) | **Peer**: `tx_out_ptr` read from the client's syscall frame (`:558-565`) | **`THREADS[current]` + `THREADS[peer]`.** `current_thread_lock = THREADS[current_idx].lock()` (`:329`) guards the whole `try_fastpath_lookup`; no `drop(current_thread_lock)` occurs before `:638`. `client_lock = THREADS[reply_idx].try_lock()` (`:509`) is held at `:569`: every `drop(client_lock)` between `:509` and the copy (`:519/:529/:535/:541/:547/:554`) sits in a branch that returns immediately, so the fallthrough path keeps both guards. `CAP_SPACE` is **not** held here (its `try_lock` at `:583` comes after the copy). |

Contrast A7 with the held in-vspace sites: those copy to a peer
but take EDIT *before* the peer `THREADS` lock
(`syscall/mod.rs:3306`, `:3689`, sec9). A7 is the only
active-space copy whose destination is a peer, and it reaches the
copy already holding both slot locks.

## Why the hold is unsafe as a whole-entry change

**Internal hold (inside `copy_to_user`) inverts at A7.** With
`THREADS[peer]` (and `THREADS[current]`) held, taking EDIT adds
`THREADS -> EDIT`. A concurrent funnel editor on another CPU holds
EDIT, finishes its shootdown, then spins for `THREADS[peer]` in the
sweep (`mm/tlb.rs:495`) — the sec7 B1 cycle verbatim, now on the
fastpath. This is a hard SMP deadlock, not a convoy.

**Fix (a) cannot be applied at A7 within owned scope.** Taking
EDIT before `THREADS[current]` means taking it at
`try_fastpath_lookup` entry, before `:329`, and holding it across
the entire fastpath: both `CAP_SPACE` try-locks (`:350`, `:583`),
the receiver/client `try_lock`s, both `CORE_QUEUES` try-locks
(`:417`, `:617`), the blocked-handoff claim, and
`publish_pending_vspace`/switch completion. Those are new,
unaudited `EDIT -> {CAP_SPACE, CORE_QUEUES, THREADS}` edges held
across a context-switch publication — a redesign of a file this
wave does not own, not a wrapper.

**Dropping the locks around A7's copy is also a redesign.**
`client_lock` protects the client frame read (`tx_frame.rsi` at
`:565`), the generation/dying/state checks (`:525-550`), and the
reply-target bookkeeping woven through the branch. Releasing it
across the copy reopens peer mutation/reaping/reuse unless the
copy is revalidated under a re-acquired lock — the in-vspace
shape, which is a different entry point (A7's validation runs
against the *active* PML4, so even its semantics differ from
`copy_to_user_in_vspace`).

**Per-site wraps at A1–A6 are lock-sound but are not landed.**
Each of those sites holds nothing at the copy, so
`EDIT -> (copy)` with error capture and deferred logging (the
sec9 shape) closes its window without inverting anything. They are
deferred, whole-entry, because: (1) the validator's serial print
would run under EDIT on fault paths until the print is removed or
deferred (above); (2) a split posture — six self-copies held, the
one peer copy open, with pins asserting exactly that split —
would enshrine an accident of file ownership as the security
boundary; and (3) the A7 redesign will likely change which entry
point these sites should use. A future wave owning the arch file
should land A1–A7 together. This deferral is a scope decision,
not a claim that A1–A6 wraps are unsound.

## What the next wave must do (conditions to unblock)

1. Own `arch/x86_64/syscall.rs`. Either restructure
   `try_fastpath_lookup` to take EDIT before
   `THREADS[current_idx]` (with a fresh audit of the fastpath's
   `CAP_SPACE`/`CORE_QUEUES` try-lock edges under EDIT), or move
   A7 to a revalidate-under-lock copy shape. Do not internalize
   EDIT in `copy_to_user` until A7's lock set changes.
2. Remove or defer the `[DEBUG USERCOPY]` print in
   `validate_user_window` (quiet internal validator, or print
   after the guard drops), so no serial runs under EDIT. Note the
   shared use by `copy_from_user`.
3. Wrap A1–A6 (and A7 per step 1) with
   `with_page_table_edit_locked`, capturing the result and
   logging/returning only after the guard drops — preserving
   A2's early-return-before-`COPYOUT_END` behavior and A1's
   `SYS_ERR_IPC_COPYOUT` return. All-or-nothing is preserved: the
   hold spans the existing validate-then-`rep movsb`, and the
   copy core itself still takes no lock.
4. Update the pins below (active-site EDIT count, internal-hold
   absence, serial-print presence) in the same change.

## Pins added with this audit

`kernel/tests/r01a-host/src/usercopy_plan_tests.rs` gains:

- `active_copy_to_user_has_no_internal_edit_hold_pin` — the
  `copy_to_user` body takes no EDIT/lock (deferred state), and the
  validator's serial debug print is still present (the
  serial-under-EDIT hazard a future hold must remove first).
- `arch_fastpath_holds_both_threads_across_active_copy_pin` — in
  `try_fastpath_lookup`, `THREADS[current_idx].lock()` and
  `THREADS[reply_idx].try_lock()` both precede the
  `write_recv_output` copy, with no drop of either guard between
  the final client-frame read and the copy (the B1 inversion
  site).
- `syscall_active_copy_sites_have_no_edit_wrap_yet_pin` — exactly
  five active `write_recv_output(` sites plus one
  `write_fault_snapshot_output(` site in `syscall/mod.rs`, none
  EDIT-wrapped yet, and neither helper re-takes EDIT.

## Scope limits

- Active-space `copy_from_user` was not audited: it shares
  `validate_user_window` and the same validate-then-copy shape,
  but its callers (`helpers.rs:416` `resolve_send_caps`;
  `syscall/mod.rs:144`, `:2186`, `:3122`, `:5445`) were not
  inventoried in this wave. Any wave removing the validator's
  serial print (condition 2) touches its observability too.
- `validate_optional_user_output` (e.g. the `SYS_RECV` pre-check
  at `syscall/mod.rs:349`) uses the same validator but performs
  no copy; it is not a hold site.
- Whether A7's active-PML4 validation of a peer pointer is
  correct when current and client have different vspaces was not
  assessed; only its lock set was. That question belongs to the
  fastpath redesign in condition 1.
- QEMU is absent in this environment; nothing here was booted.
  Lock-order claims rest on code inspection plus the source pins.

## sec29 (Lane 7 wave-31): mask-vs-assignment coherence

Base: 912014c44. Branch: orch2/lane7-sec29. Question from the
wave-30 residual: after migration, can a thread end up Ready and
assigned on a CPU its affinity_mask excludes, and does the enqueue
path honor the mask?

Serial trace at base: yes, through one door only.
migrate_thread_core_identity never reads affinity_mask;
begin_remote_migration validates CPU validity, Ready state, and
the migration flag only; drain_push_mailbox flips assigned_cpu to
the destination with no mask read; and the checked linker
(push_ready_checked_inner) validates generation, Ready, not
dying, no active CPU, and assigned equals the queue CPU, again
with no mask read. Resume, wake, and claim then follow the
assignment. So a Ready thread with a mask excluding the target
ends Ready and queued on the excluded CPU, mask unchanged, with
no concurrent setter involved. SYS_TCB_MIGRATE shows the
asymmetry inside one syscall: the self path refuses outside-mask
targets, the other-thread path did not.

Census: all five affinity_mask writes live in
set_affinity_identity, which moves the thread to a masked CPU
when the new mask excludes the current one; work stealing honors
the mask at selection; migration never writes the mask. Mask
ownership therefore sits with the setter, and the fix refuses
rather than rewriting. Assignment writers are three:
the drain flip, the setter move to a masked CPU, and the
running-affinity correction in the yield path. The enqueue path
ignores the mask by design: the linker validates placement,
migration requesters own mask coherence.

Fix (kernel/src/sched/scheduler.rs only): migrate rejects a
target outside the mask under its snapshot lock, mirroring the
self-migration refusal. complete_switch_out_record falls through
to the source placement when the migration leg is refused,
guarded by identity and not-migrating, because a mask-only
setter can shrink the mask after a pending self-migration was
validated while the thread runs, and the FPU-busy refusal shares
the shape; without the fallthrough, refusal strands a Ready TCB
that that handoff never enqueued. The concurrent
setter-versus-drain shape is unchanged placement semantics and
stays out of scope, per the wave brief.

Pins: sec29_migration_mask_coherence_pin went in first and
failed at base on the missing refusal, then passed after the
fix. Gates, all host-side from /tmp with the shared target dir:
cargo check clean; sec29, sec28, sec27, sec26 each pass;
set_affinity 5 pass; migrat 8 pass; usercopy_plan 45 pass.
Nothing booted; QEMU absent. Ceiling: TESTED (host pins only).

## sec30 (Lane 7 wave-32): mask-only setter versus in-flight migration

Base: 1b2cc7566. Branch: orch2/lane7-sec30. Question from the
wave-31 residual: the concurrent setter-versus-drain shape
sec29 left as placement semantics. Serial trace at base: migrate
checks the target is in the mask (sec29), begin sets
is_migrating with the assignment still at the source and state
still Ready with no active CPU, and the drain later flips the
assignment with no mask read (sec29 pinned absence). Between
begin and drain, the current-CPU-valid branch of
set_affinity_identity (new mask keeps the snapshot current CPU)
re-locked the TCB, checked generation only, and wrote the mask:
narrowing to the source excluded the drain destination, and the
drain then placed the thread outside its mask.

Snapshot versus recheck: the snapshot reads assignment, state,
active, and affinity under the lock and never reads is_migrating
(sec28 pinned). The Ready-branch recheck refuses in-flight
migration under the held source queue (sec27). The mask-only
branch had no flag conjunct and no state guard covering it:
migrating implies Ready and inactive, so no Running or active
refusal can fire there. The non-Ready setter cannot pass either,
since in-flight implies Ready and its recheck pins the snapshot
state.

Fix (kernel/src/sched/scheduler.rs only): the mask-only branch
refuses while is_migrating, before the mask write, mirroring the
sec27 refusal string "thread state changed during affinity
migration". The branch writes no assignment, so mask and
assignment stay untouched and the drain still owns the flip. The
only caller, SYS_SET_AFFINITY, already maps Err to u64::MAX, so
the refusal needs no caller change. Residual, distinct from the
in-flight window: the branch still does not pin the snapshot
assignment after the flag clears; that stale-snapshot shape
stays open.

Pins: sec30_mask_only_setter_inflight_refusal_pin went in first
and failed at base on the missing flag read, then passed after
the fix. Gates, all host-side from /tmp with the shared target
dir: cargo check clean; sec30, sec29, sec28, sec27, sec26 each
pass; set_affinity 5 pass; usercopy_plan 46 pass. Nothing
booted; QEMU absent. Ceiling: TESTED (host pins only).

## sec31 (Lane 7 wave-33): mask-only setter stale snapshot

Base: 90f415121. Branch: orch2/lane7-sec31. Residual from
sec30: the mask-only branch rechecks generation and
is_migrating but reads no assignment, so a migration that
completes serially between the snapshot and the mask write
passes both gates and the caller mask lands while the
assignment has moved. Serial trace: the drain validates
the in-flight record, flips the assignment, and clears
is_migrating under the TCB lock with no mask read, so the
flag gate at the re-lock passes on the new placement.

Verdict: pins only, no fix. The written value is placement
independent: SYS_SET_AFFINITY passes the absolute frame
rsi mask verbatim, and the branch never writes the
assignment, so requested mask and assignment are the same
either way. The outcome can leave the assignment outside
the written mask, but it does not exclude the thread from
every CPU. Resume revalidates the assignment, loops while
it moves, and enqueues Ready on the assigned CPU; the
checked linker and lifetime claim_ready key on the
assignment and read no mask, so a Ready thread on its
assigned CPU still runs there. Census backs the design:
three scheduler mask consults total, all gating new
placement (other-thread migration, self migration, steal
thief), and a same-CPU migration request returns Ok
before its mask check, so even an excluded assignment is
an accepted placement. No scheduler change; refusing the
write or rechecking the snapshot assignment would add a
gate the runnable paths do not honor.

Pins: sec31_mask_only_setter_stale_snapshot_pin pins the
absolute caller mask, the assignment-free mask-only
window, the drain flip-then-clear order, the mask-free
resume, linker, and claim gates, and the three-consult
census. It passes at base by design (no fix to fail
first). Gates, all host-side from /tmp with the shared
target dir: cargo check clean (host harness); sec31,
sec30, sec29 each pass; set_affinity 5 pass;
usercopy_plan 47 pass. Nothing booted; QEMU absent.
Ceiling: TESTED (host pins only).

## sec32 (Lane 7 wave-34): placement census, begin-lock refusal

Base: 75d735801. Branch: orch2/lane7-sec32. Census of the
six scheduler assignment writes, each read whole-body:
the drain flip (sequence-gated, mask-free by sec29 design),
the idle init to its own CPU, both create inits to core
zero (the constructor pairs assignment zero with an
all-ones mask, so no narrowed mask is violated), the
Running handoff (writes the executing CPU itself and parks
the old assignment as the pending target; its divergence
is unreachable today because claim requires assignment
equals CPU, the setter refuses a running thread, and the
drain requires Ready), and the setter move (first set bit
of the mask written in the same window). Resume reads no
mask (sec31) but inherits coherence from those writers:
it revalidates the assignment in a loop and enqueues
through the checked linker. Steal still checks the thief
bit at selection (sec29).

Demonstrated incoherence: no door check is atomic with
begin. Migrate checks under its snapshot lock, steal
checks at selection, and the setter Ready path writes its
mask, all before begin takes the TCB lock; in each gap the
thread is Ready at the source with is_migrating still
false, so the mask-only setter can write a source-keeping
mask excluding the pending destination (sec30 freeze
attaches only after begin), and the drain then flips the
assignment outside the mask. Distinct from sec31, whose
stale shape writes no placement.

Fix (kernel/src/sched/scheduler.rs only): begin rechecks
the destination bit under the TCB lock before setting
is_migrating, refusing with a string distinct from the two
door strings. All three callers already handle the
refusal (setter restores and re-queues, migrate
propagates, steal re-queues at the source). The sec31
consult census is now three door consults plus this begin
consult; the sec31 pin text still passes on its ampersand
count.

Pins: sec32_placement_census_begin_refusal_pin went in
first and failed at base on the missing begin check, then
passed after the fix. Gates, all host-side from /tmp with
the shared target dir: cargo check clean (host harness);
sec32, sec31, sec30, sec29 each pass; set_affinity 5 pass;
migrat 8 pass; usercopy_plan 48 pass. Nothing booted;
QEMU absent. Ceiling: TESTED (host pins only).

## sec33 (Lane 7 wave-35): steal-to-claim assignment trace

Base: 1ecaa5a73. Branch: orch2/lane7-sec33. Whole-body
read of the pull handler, begin, the mailbox door, the
drain, the checked linker, and claim_next_inner with
lifetime claim_ready. Verdict: pins only, no scheduler
change demonstrated. Steal does not flip the assignment
itself: selection checks the thief bit under try_lock,
removes the candidate from the victim queue, saves FPU
state (which writes no assignment), and calls begin. Begin
writes no assignment either; it rechecks source ownership
and the thief bit under the TCB lock (sec32) before setting
the in-flight record, and the mask stays frozen in transit
because both setter branches refuse a migrating thread
(sec30/sec32). The sole mailbox producer enqueues the begun
message, and the thief drain performs the only assignment
write on this path, bound to its own destination and the
matching sequence under the TCB lock, then links the thread
onto the thief queue through the checked linker, which
requires assignment equals queue CPU at both checks. The
thief claim passes that maintained assignment to
claim_ready twice and writes only Running and active CPU:
no assignment write, no begin call, no mask read, matching
the sec31 assignment-honored design. Every pre-mailbox
failure (FPU save, begin refusal, mailbox full with
rollback) restores the thread on the victim queue through
the same checked linker, which requires the unchanged
victim assignment. Census unchanged at six writes (sec32);
handoff, setter move, and the three inits are not on the
steal path, and claim executes none of them.

Pins: sec33_steal_claim_assignment_pin passes at base by
design (no fix to fail first). Gates, all host-side from
/tmp with the shared target dir: cargo check clean (host
harness); sec33, sec32, sec31, sec30 each pass;
set_affinity 5 pass; steal 1 pass; claim 25 pass;
usercopy_plan 49 pass. Nothing booted; QEMU absent.
Ceiling: TESTED (host pins only).

## sec34 (Lane 7 wave-36): claim-release mask coherence

Base: df9e12a78. Branch: orch2/lane7-sec34. Whole-body
read of do_switch_inner, release_unentered_claim_locked,
unclaim_to_ready, and push_ready_checked_inner, plus
every do_switch_inner caller. Verdict: pins only, no
scheduler change demonstrated. Census of locked release
sites in kernel/src/sched/scheduler.rs: definition at
line 1325, and three call sites inside do_switch_inner
at lines 2052 (arm A revalidation failure), 2093 (old
thread not SwitchingOut), and 2098 (old switch_out
absent). No locked site exists outside do_switch_inner,
and no unlocked release remains under it (sec24).
Lock order: do_switch_inner takes the caller-held queue
parameter at line 2013, and all five call sites run
under CORE_QUEUES for the same cpu: reschedule sites at
lines 1974 and 2010 inherit the timer try-lock at line
2145 through timer_tick_inner (line 2259) or the yield
lock at line 2331; the block site at line 2402 inherits
the lock at line 2346; the suspend site at line 2855
inherits the lock at line 2808; and the fastpath site
at line 3939 inherits the lock at line 3923, behind its
claim_blocked_handoff gate. Unentered only: the shared
guard at line 1335 returns a thread to Ready only when
it is still Running on cpu with no switch-out fence
(lines 1338-1345), and the linker at line 1361
revalidates identity, Ready, not dying, inactive, and
assignment equals cpu at both checks (lines 1371-1375
and 1390-1394) before linking. Mask safety at release
is exactly that assignment guard, with no affinity bit
read in the locked variant, the guard, the switch body,
or the linker: one cpu value binds the active cpu, both
assignment checks, and the held queue, so a release
restores the claimed placement and never enqueues to a
non-assigned cpu, and an assignment mismatch refuses
instead of linking elsewhere. That is the sec31 to
sec33 assignment-keyed design restated for the release
path: claim passes the maintained assignment to its
gate at both doors and writes only Running and the
active cpu, so a pre-existing assignment outside its
mask (the sec31 stale shape) is restored to its
assigned queue exactly as resume enqueues it, while no
release site picks a destination. Arms B and C stay as
sec24 left them (the fence is installed by the same
caller just before the call and cancel needs the same
queue lock), so no site demonstrably releases without
the lock or onto a wrong queue.

Pins: sec34_do_switch_release_mask_coherence_pin
passes at base by design (no fix to fail first). Gates,
all host-side from /tmp with the shared target dir:
cargo check clean (host harness); sec34, sec33, sec32
each 1 pass; claim 25 pass; switch 9 pass;
usercopy_plan 50 pass. Nothing booted; QEMU absent.
Ceiling: TESTED (host pins only).

## sec35 (Lane 7 wave-37): REPLY_RECV new-write validation audit

Base: 9f2fa3c3f. Branch: orch2/lane7-sec35. Whole-body
read of the wave-36 SYS_REPLY_RECV badge-unification writes
(the no-tx-frame immediate completion and the no-reply-target
pending resume completion in kernel/src/syscall/mod.rs),
their sibling completion writes (chained, pending under a
reply target, immediate under no reply target, and the peer
frame writes), write_recv_output in helpers.rs, and the
usercopy validation core (copy_to_user,
validate_user_window, validate_user_bounds). Verdict: pins
only, no kernel change demonstrated; neither new write skips
a validation its REPLY_RECV siblings perform. The r14 out
pointer shape is identical on all five frame writes: taken
from the frame register, zero skips the copy, non-zero goes
through write_recv_output, which re-guards zero and calls
copy_to_user, whose validate_user_window runs bounds plus a
mapped-page walk before any byte moves. No path checks
alignment: validate_user_bounds rejects only addition
overflow and addresses above USER_CANONICAL_TOP, and the
byte copy needs no alignment; SYS_RECV shares that core and
also has no alignment leg. EDIT hold spans match: the new
writes use the closure accessor and the three older siblings
use the guard variable, both spanning the copy alone with
the failure serial after the hold drops and the sender tid
read before it. Failure behavior matches every REPLY_RECV
sibling: serial log only, result registers still set, word0
still returned, and no typed copyout error; only SYS_RECV
returns SYS_ERR_IPC_COPYOUT, and only SYS_RECV validates its
output pointer upfront before dequeue. That upfront call is
the single arm-level difference and it predates the new
writes: no REPLY_RECV completion performs it, so the new
writes are at parity with their siblings and the difference
is pinned as-is rather than fixed here. Sender unblock
precedes the copy in both new writes, as in the immediate
and pending siblings; only the chained sibling copies first
and unblocks its next client after, a partition difference
the new writes do not introduce.

Pins: sec35_reply_recv_new_writes_validation_parity_pin
passes at base by design (no fix to fail first). Gates, all
host-side from /tmp with the shared target dir: cargo check
clean (host harness); sec35, sec34, sec33 each pass;
reply_recv and usercopy filtered suites pass. Nothing
booted; QEMU absent. Ceiling: TESTED (host pins only).

## sec36 (Lane 7 wave-38): serve_one refusal census and buffer bounds

Base: 6931e434b. Branch: orch2/lane7-sec36. Whole-body read
of vfs_server_serve_one in init/src/main.rs (the wave-37
server task body), its two static buffers and frame cap, the
RecvOutput word array in libveridian, and the serve-side
reply encode path in wire_transport.rs. Verdict: pins only,
no main.rs change demonstrated; no unchecked slice or panic
path exists in the window. The refusal census holds at ten:
first recv failure or short length, frame count zero or
above the cap, first words_to_frame error, loop recv
failure, loop words_to_frame error, decode error, retained
server absent, serve error, reply frame_to_words error, and
reply send failure each yield and return with no dispatch
and no mutation before the refusal; the window holds no
panic, unwrap, expect, unreachable, or todo token. The sole
raw index is words[7] into the fixed eight-word array, read
only after the length check passes. Buffer arithmetic holds
on both sides: the frame cap is the 8320-byte request buffer
in whole 64-byte frames (130) and its zero-or-above check
precedes every request slice, so the loop offset plus one
frame and the decode slice stay inside the buffer and the
count multiplication cannot overflow after the cap; an Ok
reply length comes from encode_reply, which errors unless
the 320-byte reply buffer holds the whole reply, so the
send loop offset plus one frame stays within that length.
The data shape is frame-only: a zero-length staging array
with None write data, so Read stages zero bytes through the
data_out length minimum and Write shapes carrying data are
refused before dispatch by serve.

Pins: sec36_serve_one_refusal_census_buffer_bounds_pin
passes at base by design (no fix to fail first). Gates, all
host-side from /tmp with the shared target dir: cargo check
init clean; sec36 and sec35 each 1 pass; shell_filecmd
59 pass. Nothing booted; QEMU absent. Ceiling: TESTED
(host pins only).

## sec37 (Lane 7 wave-39): ALL-rights blast radius in boot shapes

Base: b63778288. Branch: orch2/lane7-sec37. Whole-body read of
init/src/vfs_boot.rs, the boot_vfs_server and vfs_server_serve_one
bodies and the shell validation shape in init/src/main.rs, the
retype and mint helpers in init/src/runtime.rs, the kernel retype
and mint rules in kernel cap space and capability code, and the
TCB configure zero-root rule in the kernel syscall arm. Verdict:
pins only, no vfs_boot const fix demonstrated; main.rs and
vfs_boot.rs untouched (Lane 1 owns).

Census of ALL-rights parents init holds in these shapes. Every
kernel retype assigns CapRights::ALL, so each parent below is
full-rights in init hands: the bootstrap untyped cap at root slot
1 that sources every retype, the VFS endpoint retyped at root
slot 2101, the VFS server TCB retyped at root slot 2100, and the
shell cspace root cap retyped at root slot 2001 with radix 6,
which is the mint destination parent the future grant writes
through. The reply endpoint parent at root slot 2102 is reserved
but not yet retyped, because the grant step stays seam-blocked.
Mint in the kernel is an intersection of parent and requested
rights gated on the parent GRANT right, while copy preserves the
full source rights; both rules are pinned.

Who else reaches the init cspace. The server task is configured
with entry plus three zero arguments, and the kernel reads a zero
vspace root and a zero cspace root as keep the target current
roots, so the server runs on the init vspace and cspace
(keyboard-driver pattern) and reaches every init root cap,
bootstrap untyped included, directly by root slot: its serve loop
receives on slot 2101 and sends toward slot 2102. That scope is
full-trust and far wider than VFS serving needs. Flag F1: a
future own-cspace server spawn would shrink this; the change
belongs in main.rs, not in any vfs_boot constant. The shell holds
the contrast shape: it runs on its own cspace root with only
slot 0 (self copy), slot 10, and slot 11 written today. Flag F2:
those copies preserve full parent rights (the self copy carries
ALL on the shell root cnode, and the notification copies carry
ALL on their notifications), so least-privilege tightening there
is also a main.rs decision; shell escalation stays bounded
because no untyped cap sits in the shell cspace and slots 12 and
13 will carry no GRANT.

Exact child rights at slots 12 and 13 (wave37/38 mint rules).
Children receive nothing yet: GrantShellCap and MarkReady are
SeamBlocked, the boot body holds no cnode_mint, and no shell slot
write for 12 or 13 exists in guest boot. The reserved plan is
narrow by construction: slot 12 takes write-only rights (value
1 shifted by 1, mirroring CAP_RIGHT_WRITE) and slot 13 takes
read-only rights (value 1 shifted by 0, mirroring CAP_RIGHT_READ),
both strict subsets of ALL (0x1F) with no GRANT and no REVOKE, so
the mints can only attenuate and neither child cap can re-mint
or revoke its parent. No ALL cap is reachable from shell scope
beyond the flagged F2 copies, and the only beyond-need ALL scope
is the F1 server inheritance. No demonstrated over-grant exists
in the vfs_boot constants, so no fix was made.

Pins: sec37_all_rights_blast_radius_census_pin passes at base by
design (no fix to fail first). Gates, all host-side from /tmp
with the shared target dir: cargo check init clean; sec37 and
sec36 each pass. Nothing booted; QEMU absent. Ceiling: TESTED
(host pins only).

## sec38 (Lane 7 wave-40): F1 follow-through, server cspace inheritance

Base: 9d8933df8. Branch: orch2/lane7-sec38. Whole-body read of
the SYS_TCB_CREATE arm and the managed-thread creator, the
SYS_TCB_CONFIGURE zero-root resolution and the identity funnel
commit, the current-root helpers, the boot spawn and serve
bodies in init/src/main.rs, and the slot constants in
init/src/vfs_boot.rs and init/src/runtime.rs. Verdict: pins
only, no code change this wave; main.rs and vfs_boot.rs
untouched (Lane 1 owns). This section follows through on the
sec37 flag F1 and pins the exact mechanism, the reachable slot
census, and the mitigation options.

Zero-root semantics, both legs. Leg one is CREATE, which sec37
left implicit: the SYS_TCB_CREATE arm reads the caller current
cspace root (kernel/src/syscall/mod.rs:1068) and vspace root
(line 1075) and passes both to the managed-thread creator
(line 1118), which installs them on the fresh TCB
(kernel/src/sched/scheduler.rs:1889-1890). Leg two is
CONFIGURE keep: the arm header states the rule at lines
1758-1759, a zero vspace root (R10) at line 1812 re-reads the
target TCB current vspace_root and refuses when it is zero,
and a zero cspace root (R8) at line 2004 becomes a None
override while a nonzero argument must pass a READ-checked
CNode lookup. The funnel commit mirrors the split: vspace is
assigned unconditionally and cspace only inside the Some
guard (scheduler.rs:3362-3364), so None leaves the
CREATE-installed cspace untouched. Every later syscall from
the thread resolves CPtrs against that stored root
(kernel/src/syscall/helpers.rs:13-22), which is what makes
keep equal to inherit in practice.

Slot census on the shared init root. The spawn runs retype,
create, configure with the entry plus three zero arguments,
then start (init/src/main.rs:2351-2360, pattern named at line
2342; wrapper in init/src/runtime.rs:529-553), so the server
first runs on the init vspace and cspace and reaches the
whole init root by slot: slot 1, the bootstrap untyped cap
with ALL rights (init/src/runtime.rs:5), slot 2100, the
server TCB cap with ALL rights, slot 2101, the request
endpoint with ALL rights, and slot 2102, the reply endpoint
with ALL rights once the grant step retypes it
(init/src/vfs_boot.rs:90, 93, 102; ALL assignment pinned in
sec37). Used versus reachable: the serve loop receives on
slot 2101 twice and sends on slot 2102 once
(init/src/main.rs:2167, 2187, 2250) and touches neither slot
1 nor slot 2100, but both stay addressable from server scope,
slot 1 with full retype authority over the bootstrap untyped
and slot 2100 with WRITE over its own TCB. Plan order matters
for any fix: spawn precedes the grant-step retype of slot
2102 (Step order in vfs_boot.rs PLAN, executor at
main.rs:2392), so today the reply slot binds late through the
shared root.

Mitigation options (documented only; the change, if taken,
belongs in main.rs as a Lane 1 decision). Option A, dedicated
server cspace: retype a small CNode in the init root as the
server root before spawn, mint a READ-only copy of the slot
2101 parent and a WRITE-only copy of the slot 2102 parent
into it (receive is READ-checked and send is WRITE-checked
in the kernel arms, so those two rights suffice; mint
attenuates and needs GRANT on the ALL parents init holds),
then pass the server root cap as the nonzero cspace argument
at configure so the funnel replaces the CREATE-installed init
root before start. The slot 2102 mint must sequence after its
retype, either by retyping before spawn or by minting during
the grant step into the already-running server cspace. This
closes slots 1, 2100, and every other init root slot to the
server while leaving the inherited vspace, and therefore
init memory including the server statics, shared; a dedicated
vspace would additionally need code and data mapping work.
Option B, slot scoping inside the shared cspace: not an
isolation mechanism, because lookup resolves any slot of the
one root object and discipline alone cannot hide slot 1 or
2100. Partial variants only shrink the worst cap: deleting
or moving the bootstrap untyped slot after the last boot
retype removes retype authority but breaks any later init
retype that still sources it, and rights cannot be attenuated
in place on an existing cap. Option C, keep the documented
full-trust inheritance (keyboard-driver precedent): defensible
only while the server task is trusted exactly as init, which
is the sec37 F1 flag restated. No server cspace root exists
in main.rs today (no SERVER_CSPACE token), so option A is a
new root slot plus two mints plus one nonzero configure
argument, all inside the Lane 1 boot body.

Pins: sec38_server_task_inherited_cspace_slot_census_pin
passes at base by design (no fix to fail first). Gates, all
host-side from /tmp with the shared target dir: cargo check
init clean; sec38 and sec37 each 1 pass. Nothing booted;
QEMU absent. Ceiling: TESTED (host pins only).
