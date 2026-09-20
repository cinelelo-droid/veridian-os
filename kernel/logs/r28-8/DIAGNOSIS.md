# R-28-8 — 28-rev closeout notes

Documentation dispositions for the 28-rev findings that are doc-only
(F-5/F-6/F-7/F-8). F-1/F-3/F-4 are code changes; see the `phase28 28.8:`
commit and `kernel/logs/solo-integration/r28-8-*.cmd.txt` for evidence.

## F-3 — saturation accounting: refuse only genuinely-live full queues

`arm_ipc_timeout`'s loud refusal is required by the ruling, but the TCG
sanity run showed the queue saturates *routinely* without reclamation:
every armed wait resolved by delivery leaves a `TimerEvent` that can
never fire (the drain's deadline+`wait_seq` gate rejects it) yet holds a
slot until its deadline lapses — a busy reply-bound loop fills all
MAX_TIMERS slots mid-run. Refusing there aborts calls that used to
resolve by delivery, breaking the milestone chain. `push_timer_event`
now evicts stale occupants (`timer_event_live` = IPC-blocked AND
deadline+wait_seq still stamped) and retries once before reporting
full — `IPC_TIMEOUT_REFUSED` therefore means >MAX_TIMERS *live* armed
waits on the core, which is the regime the ruling targets.

## F-5 — deferral (a) mechanism correction (r28-6 DIAGNOSIS.md)

The "send-queue stale entries survive TCB teardown" deferral is a
**check-then-link TOCTOU**, not a missing back-reference:
`push_send`/`push_recv` (`kernel/src/ipc/endpoint.rs:79–89`) check
`entry.tcb.dying` under a THREADS lock, drop it, then write
`tail.next_blocked` / `*_tail` at `:91–107` under fresh locks. A
`SYS_TCB_DELETE` can mark dying, sweep every IPC queue
(`cap/space.rs:6180–6191`), and free the slot in the window — the link
writes then land *after* the sweep. The fix sketch in
`kernel/logs/r28-6/DIAGNOSIS.md` is corrected: when (a) is scheduled the
link must be taken under the same THREADS hold as the dying check, or a
post-link dying recheck must unlink — a TCB→queues back-reference alone
lets delete re-sweep but leaves the guard→link window open.

## F-6 — blk door is single-opener with ride-along ops

`crates/virtio-blk-driver/src/main.rs` door loop: the session binds
`session_tid` only in the HELLO arm (`out[0] != session_tid` → busy). Ops
from other tids on an open session are dispatched — `door_probe` is the
deliberate ride-along (the broker's liveness probe sends NEXT-word ops on
the VFS-opened session). Contract: **the session tid names who opened the
door epoch, not who may issue ops inside it.** Per-op tid checks would
break door_probe by design — documented at the door loop and pinned in
`r28_8.rs` (`dq28_9`-adjacent structural pin). No enforcement change.

## F-7 — vfs NEXT-stream sentinel aliasing is a wire restriction

`vfs_server/src/main.rs:domain_read_range` terminates a D3 NEXT pull on a
**value** test: `w == D3_OP_DONE (0x35) || w == D3_OP_ERR (0x37) ||
w == u64::MAX || w == u64::MAX - 1`. Payload data words that equal any
sentinel terminate the stream early and force a whole-range retry — the
terminator alphabet aliases payload. Consequence: on the D3 NEXT-stream,
data words in the sentinel set are *unrepresentable*; a provider that
emitted one would wedge the range in retry until `PROVIDER_RETRIES`
exhausts. In practice the virtio-blk provider streams raw sector bytes —
the aliasing is live for any payload containing those u64 values. No
protocol change this phase: the restriction is documented at the check
and here; a tagged-word framing is a deliberate contract change, not a
silent fix.

## F-8 — TCB_DELETE scan→destroy residual

One-line comment added at the `SYS_TCB_DELETE` last-binder hook
(`kernel/src/syscall/mod.rs`): the bound-TCB scan and the vspace destroy
are not atomic — a TCB bound into the same vspace *between* the scan and
`destroy_vspace` leaves a dangling bound reference for the sweeper to
encounter (the revalidation paths already tolerate it). Documented
residual; no enforcement change.
