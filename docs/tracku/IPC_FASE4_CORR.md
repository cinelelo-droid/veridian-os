# CORR lane: ipc-fase4 corrective (rev-ipc-fase4)

Lane `corr/ipc-fase4`, branched off `rev/ipc-fase4` head
`c01736686` fused with `origin/wave1/integration` (merge
`4c24e70b6`), PR into `wave1/integration`. Closes all six
findings of `docs/reviews/REVIEW_IPC_FASE4.md` (**REVISE --
0c/2M/2m/2n**; review PR #153 of impl lane PR #150
@`099e7e5a4`). The six `defect_*_ipc4_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_ipc_fase4.rs` assert the
fixed shapes and flip green with **zero edits** to the review
file or the review doc's findings (a corrective addendum marks
each CLOSED).

## What landed

- **F-IPC4-REV-1 (M)** -- *the bound-signal splice reaches
  waiters the consume never visits.* `SYS_REPLY_RECV` parks
  the exact shape `bound_endpoint_wait` consults
  (`BlockedOnReceive` + `blocked_on = Endpoint` +
  `reply_thread = None`) but resumed on `take_pending_ipc`
  only: a spliced server exited on garbage `words[0]`,
  `ipc_notified`/`notification_bits` leaked armed into its
  next wait (poisoning the cancel gate as fake commit
  evidence), and a second splice silently lost the first
  word. Fixed at all three points the review named:

  - *Park legs.* Both slowpath park sites (the reply-leg
    chained park and the empty-queue park) now consult
    `consume_bound_notification_word(server_idx)` at entry,
    inside the same CAP_SPACE hold that installs the waiter
    -- consult and park are atomic, so no bound word can
    land in the gap. A pending bound word skips the park
    entirely and returns the signal-class output
    (`write_notification_output_buffered_or`, RAX = word,
    `SYS_ERR_IPC_COPYOUT` on copyout failure) -- parity
    with `SYS_RECV`'s entry consume at mod.rs:1248.
  - *Resume legs.* After `take_pending_ipc`, both Blocked
    resume paths consume `scheduler::take_ipc_notified()`
    and deliver the signal-class output -- a
    signal-during-wait no longer surfaces as a phantom
    message.
  - *Fastpath.* The arch leg
    (`arch/x86_64/syscall.rs`, `push_recv`) parks the same
    shape with no Rust-side consume to resume it -- it now
    refuses bound servers outright
    (`bound_notification.is_some()` -> 0), so the only
    parking shape the splice could produce without a
    consume is gated out rather than wedged.

- **F-IPC4-REV-2 (M)** -- *kernel-internal signal paths never
  bound-consult.* `signal_and_consume` was queue-only,
  serving the IRQ drain and the P37 domain-fault leg: an IRQ
  on a bound notification could never wake the parked owner
  -- the feature's canonical wake source bypassed the
  pairing. `signal_and_consume` now returns `SignalConsume`
  (`BoundWaiter` / `QueueWaiter` / `Idle`) and runs
  `bound_endpoint_wait` inside the primitive, ahead of
  `pop_wait`; `signal_deliver_legs` (cap/space.rs) then
  carries the bound-first order for every signaler --
  consult, same-hold revalidation, `remove_thread` splice,
  `take_word`, `pop_wait` fallback -- under the caller's
  single CAP_SPACE hold. The syscall door calls the same
  legs via `signal_notification_deliver`; the IRQ drain
  delivers through `signal_notification_word_deliver`
  (kernel-authenticated word = the binding's `entry.badge`);
  the P37 leg through `signal_notification_word_deliver_id`.
  Same consult order, same hold -- no second semantics.

- **F-IPC4-REV-3 (m)** -- *`SYS_INTERRUPT_BIND` accepted
  badge = 0.* The arm installed `frame.rdx` ungated while
  contract sec.3.6 item 22, ADR rule 4 and the TRACK-U row
  all claimed the `SYS_ERR_IRQ_BADGE` refusal. The arm now
  refuses `badge == 0` with the typed error before the
  CDT-edge check and the `BOUND_INTERRUPTS` install leg --
  the same refusal class `SYS_IRQ_CONTROL` already carries
  (`IrqControlError::Badge`).

- **F-IPC4-REV-4 (m)** -- *the bind arm admitted Suspended
  targets.* Contract item 21, ADR B.6 and the model's
  `BindNotif` gate (`run == Ready`) all promise the refusal;
  production gated `dying`/`blocked_on`/cardinality only.
  The row-92 arm now returns the typed `Err` for
  `state == ThreadState::Suspended` between the dying and
  blocked_on gates -- the model explores only shapes
  production admits.

- **F-IPC4-REV-5 (n)** -- *"14 testes" miscount.*
  `docs/tracku/IPC_FASE4.md:29` re-aimed to "21 testes" (the
  pin file's real count, verbatim `21 testes`).

- **F-IPC4-REV-6 (n)** -- *pre-fuse census literals.* The
  TRACK-U `ipc-fase4-bound-notifications` row claimed
  160_789/16_562; merge `ac6e5e2ae` added +17/+1 before the
  review head. The row's literals are re-aimed verbatim to
  the review-head recount `160_806`/`16_563`; this lane's
  own `| ipc-fase4-corr |` END row records the post-corr
  recount (161_084 / 16_650).

## Model deltas (ipc-model)

The fix adds one honest state/event class the model lacked:
an internal signaler. `Action::KernelSignal{notif, word}` /
`Event::KernelSignal{notif, word}` model a word source that
needs no badge (the kernel authenticates it -- the IRQ
drain's `entry.badge`, the P37 leg's canned word) and runs
through the same `signal()` bound-first legs. `enabled()`
proposes `KernelSignal` with `word in {1, 2}` (distinguished
from `Signal`'s caller badge domain `{0, 1, 2}`); the
explorer samples the class at 1/4 weight. Loom legs:

- `loom_kernel_signal_shares_the_bound_consult` -- a
  `SYS_SIGNAL`-shaped bound consult and a kernel-signal
  bound consult race one pairing; asserts at most one
  splices the waiter (`!(door_hit && irq_hit)`).
- `loom_bound_splice_vs_reply_recv_resume_consume` -- two
  resume-consume sites race a bound splice against one
  `AtomicUsize` pending-word cell under
  `loom::sync::Mutex`; asserts
  `notified == pending.is_some()` at every join -- no
  stranded mark, no silent consume.

Consume coverage itself added no model shape: the consume is
door-agnostic (whoever wakes on `ipc_notified` consumes the
word) -- documented in the lane's corr pin.

## Lane-pin re-aims

No impl-lane pin asserted a defective shape, so
`r_ipc_fase4.rs` is untouched. Own-admit re-aims:
`docs/tracku/IPC_FASE4.md:29` (`14` -> `21` testes, F-5) and
the TRACK-U lane row's census literals
(`160_789`/`16_562` -> `160_806`/`16_563`, F-6) -- plus the
sorted MODS/ROWS admits and this lane's END decl in the host
harness's `lib.rs` carry the standard `Re-aim
(corr-ipc-fase4)` markers.

## Scope guard

`kernel/src/ipc/notification.rs` (`SignalConsume` + the
consulted primitive), `kernel/src/cap/space.rs`
(`SignalDelivery` + `signal_deliver_legs` + the two
word-deliver entry points + the P37 arm's bound wake),
`kernel/src/syscall/abi.rs` (drain bound-consult),
`kernel/src/syscall/mod.rs` (REPLY_RECV consume coverage +
the two refusals), `kernel/src/arch/x86_64/syscall.rs`
(fastpath bound gate), `kernel/tests/ipc-model/` (KernelSignal
class + two loom legs), the corr pin file, the lane doc +
TRACK-U re-aims, the review-doc addendum, TRACK-U +1 END
row, lib.rs admits -- the fase-4 machinery itself is
unchanged (same gen+ipc_block_seq splice, one queue per
waiter, no wait-sets, same-hold consult order). Zero edits
to `r_rev_ipc_fase4.rs` or the review doc's findings.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib --
  --test-threads=1` -- all six `defect_*_ipc4_rev*` pins
  green, the lane's own 10 corr pins green; remaining
  failures are sibling census literals (classified in the
  sidecar, not chased -- incl. the rev lane's own
  `rev_ipc4_bookkeeping_and_census` row count 564 -> 568,
  integrator-owned expected-red like every prior corr lane).
- `bash tools/check-abi-freeze.sh` -- PASS at this head.
- `cargo check -p veridian-kernel --target
  x86_64-unknown-none` -- clean (warnings pre-existing).
- ipc-model `cargo test` + `cd /tmp &&
  RUSTFLAGS="--cfg loom" cargo test --features loom` -- all
  legs green incl. the two new ones; verbatim tails in
  `kernel/logs/solo-integration/corr-ipc-fase4.cmd.txt`.
