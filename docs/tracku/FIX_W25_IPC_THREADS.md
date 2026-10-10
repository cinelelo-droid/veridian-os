# FIX-W25-IPC-THREADS -- heal leg for audit-ipc-threads

Lane `fix-w25-ipc-threads`, branch `fix/w25-ipc-threads`, PR base
`wave1/integration` tip `628049c2c` (the tip the audit merged into).

Audit doc: `docs/tracku/AUDIT_IPC_THREADS.md`. Ledger rows
F-IT-1..4 stay `OPEN` in `docs/tracku/AUDIT_FINDINGS.md` (reassigned
to this lane) -- the integrator flips them post-merge.

Heal pin module:
`kernel/tests/r01a-host/src/r_fix_w25_ipc_threads.rs`.
Sidecar: `kernel/logs/solo-integration/fix-w25-ipc-threads.cmd.txt`;
gate logs `kernel/logs/fix-w25-ipc-threads/`.

All heals are minimal and reuse the existing oracles: the reply leg's
Suspended discard-arm shape (`reply_thread` identity check +
`ipc_reply_lost` arm + `ipc_deadline` disarm) for the pairing tears,
the `for _ in 0..MAX_THREADS` bounded-walk discipline
`remove_thread`/`pop_send`/`pop_recv` already carry, and the
bound-gated `is_bound_here` neighbor consult. No new lock pairs are
introduced: displaced-debt resolution runs post-hold, never inside a
commit closure.

## F-IT-1 (M) -- `resume_thread_inner` consults the IPC pairing

A suspended reply-waiter resumed into its SYS_CALL consume chain with
no flag armed: the door returned the raw saved rax (the syscall
number) as a phantom success while `reply_thread` kept riding a
Running thread and `reply_owed` stranded on the server. The resume now
consults the pairing under the same hold that takes the Ready mark --
a standing `reply_thread` tears, `ipc_reply_lost` is armed, and
`ipc_deadline` is disarmed, mirroring the reply leg's discard arm
verbatim. A standing `pending_ipc` IS the delivered reply: the pairing
dies with it but no loss flag fires, so the consume still delivers.
The consult runs before `entry.tcb.state = ThreadState::Ready`, after
the switch-slot refusal.

## F-IT-2 (M) -- `reply_owed` arms through a busy-slot gate

`reply_owed` is a single-slot bare-index debt; every assign site was
unconditional, so a second call's pairing silently redirected the owed
reply -- payload + deposited caps landed on the wrong client and the
displaced caller waited forever. Every site now arms through
`gate_reply_owed` (or the identical inline arm where the audit pin's
verbatim literals live): a free slot takes the pairing, a busy slot
keeps the newest pairing and reports the displaced client. The
displaced client's pairing tears post-hold under the same identity
check the reply leg's discard arm carries (`reply_thread` still naming
THIS server), arming `ipc_reply_lost` only when no committed
`pending_ipc` stands to deliver -- the typed SYS_ERR_IPC_REPLY_LOST
replaces an indefinite wait. Sites inside the commit-hold closures
(`ipc_deposit_and_commit` effect arms) stash the displaced index in an
outer cell and resolve after the hold closes -- no nested THREADS
pair.

## F-IT-3 (m) -- the notified consult precedes the destructive take

The SYS_RECV resume took `pending_ipc` before consulting
`take_ipc_notified`: when both stood, a committed delivery was dropped
untaken. The notified consult now runs first in the RECV_RESUME
window; a standing pending survives for its own consume when the
signal class wins. The same reorder is applied to both SYS_REPLY_RECV
sibling arms, which carried the identical take-before-consult shape.

## F-IT-4 (m) -- pop-family erased-entry arm reclaims the tail

The erased-entry arm in `pop_send`/`pop_recv`/`pop_wait` wrote BOTH
head=None AND tail=None then `return None;` -- a mid-queue ThreadEntry
erasure orphaned every live node behind it (never popped, never
woken). The arm now bound-walks `prev_blocked` backward from the tail
cursor (bounded at MAX_THREADS, `is_bound_here`-gated like every
neighbor write): the deepest live bound node becomes the new head and
the tail cursor keeps naming the live tail. Only when nothing bound is
reachable do both cursors die -- honest truncation with no orphans.
The legit last-node empties (bound-shed arms that `continue` or fall
to a `Some` pop) are untouched.

## Expected-red audit-side pins (integrator re-aims)

These `r_audit_ipc_threads` pins are anchored at audit BASE bytes /
the pre-heal census and are expected-red at this tip by construction
-- the integrator re-aims them post-merge:

- `lexical_spine_recount` -- scope line census drifted (21,628 ->
  21,868 over the 15-file spine; `kernel/src` dir_loc 172,940 ->
  173,180) with the healed bodies.
- `census_re_derived_at_pin_point` -- TRACK-U rows re-derive 1,213 ->
  1,214 and `pub mod` decls 1,426 -> 1,427 at this tip (the fix pin
  asserts the live values).

`defective_sites_verbatim_at_pin` stays GREEN: every pinned literal
survives -- the `reply_owed = Some(...)` installs live inside the
gate's `is_none` arms, the head/tail=None writes remain on the legit
last-node empties (and the reclaim arm's own all-dead tail write), and
the suspend gate / `take_pending_ipc` / `take_ipc_notified` / rax
fallback literals are untouched.

The four `defect_itN_*` pins flip green on the healed literals, which
is the gate that matters for this leg.
