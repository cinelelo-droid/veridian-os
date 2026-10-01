# REVIEW-IPC-FASE4 — hostile independent review of lane `ipc-fase4-bound-notifications`

Date: 2026-09-30. Branch `rev/ipc-fase4` at the PR head `099e7e5a4`
(`feat/ipc-fase4` → `wave1/integration`, PR #150; merge-base
`fc9d5cbb5` — the wave1 fuse `ac6e5e2ae` is already on the head).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only). Read-only on production files and on the
lane's own files. Every committed claim re-derived first-hand at the
review head.

Lane under review: `feat/ipc-fase4` — IPC Fase 4 (BOUND
NOTIFICATIONS + BITS AUTENTICADOS): `SYS_TCB_BIND_NOTIFICATION` at
row 92 installs the gen-exact 1:1 `Notification.bound_tcb` ↔
`Tcb.bound_notification` pairing; `SYS_SIGNAL` drops the caller-bits
argument (RSI ignored) and ORs the used cap's own badge, refusing
`badge == 0` with the new typed `SYS_ERR_NOTIFICATION_UNBADGED =
u64::MAX-27` (the new `LAPSE_BAND_FLOOR`); the bound consult runs
first inside the same `CAP_SPACE` hold and splices a
`BlockedOnReceive` owner via the standing `remove_thread`
identity machinery; `SYS_RECV` consumes a pending bound word at
entry; unbind/delete/destroy tear both halves generation-exact;
suspend preserves the pairing. ADR `docs/adr/IPC-FASE4.md`; lane doc
`docs/tracku/IPC_FASE4.md`; pin `kernel/tests/r01a-host/src/
r_ipc_fase4.rs`; model legs in `kernel/tests/ipc-model`; sidecar
`kernel/logs/solo-integration/ipc-fase4.cmd.txt`.

Verdict: **REVISE** — `0c/2M/2m/2n` (0 critical / 2 major / 2 minor /
2 notes). The mechanism core re-derives sound — the door-side
ordering (bound consult first under the same hold), the
identity-gated splice, the single-consume word handoff, the
gen-exact teardown sweeps, the suspend/cancel commit-evidence
interlock, and the no-lost-wakeup window all hold under scrutiny.
What the lane did not cover is the *other* park sites and the
*other* signal sources: the splice reaches waiters the consume never
visits (`SYS_REPLY_RECV` — the canonical server wait — and the
fastpath-parked leg), and the kernel-internal signal paths (IRQ
drain, P37 domain fault) never bound-consult at all — the bound
notification's headline wake semantics are dead on exactly the
sources that motivated it. Plus a badge-0 `SYS_INTERRUPT_BIND` that
three documents claim refuses typed, a Suspended-target bind the
contract/ADR/model all promise refused but the code installs, and
two bookkeeping drifts.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-IPC4-REV-1 | major | `kernel/src/ipc/notification.rs:68-91` (consult gates), `kernel/src/syscall/mod.rs:5398-6014` (REPLY_RECV arm — parks `ep.push_recv` ~:5685/:5923, resume consumes `take_pending_ipc` only), `kernel/src/syscall/mod.rs:1248` (the only `take_ipc_notified`), `kernel/src/syscall/mod.rs:3728-3745` (BoundWaiter arm — `notification_bits = word` :3738), `kernel/src/arch/x86_64/syscall.rs:943` (fastpath `push_recv`), `kernel/src/sched/scheduler.rs:2948-2953` (cancel commit-evidence), `kernel/src/sched/scheduler.rs:3030-3043` (`take_ipc_notified`) | The bound consult splices **any** `BlockedOnReceive` + `blocked_on == Endpoint` + `reply_thread.is_none()` waiter — and `SYS_REPLY_RECV` parks exactly that shape (slowpath legs :5685/:5923 via `ep.push_recv`; the fastpath parks the same shape at `arch:943`). The consult hits, `remove_thread` splices the server, the arm stamps `ipc_notified`/`notification_bits`/`ipc_deadline=0` and unblocks. But the REPLY_RECV resume path consumes `take_pending_ipc` only — `take_ipc_notified` exists at exactly one site (:1248, inside SYS_RECV). Consequences, each re-derived: (a) the woken server exits on the raw `message.words[0]`/`frame.r12`-cleared fallback — garbage word0 instead of the signal-class output (`out_sender_tid=u64::MAX` contract); its `reply_owed` was already consumed at the door, so the server reads a phantom "next client". (b) `ipc_notified`/`notification_bits` stay armed — the flag outlives the wait. (c) The consult does not gate on `ipc_notified`: a second bound-signal splice re-arms `notification_bits = word2` — **the first word is silently lost** (notification-word loss, the class this fase exists to prevent). (d) A stale armed flag makes `take_ipc_wait_cancelled` refuse a legitimate suspend-cancel as "commit evidence" (:2948-2953). (e) The deferred leak: on some later SYS_RECV the stale flag resolves through :1248 as an out-of-order phantom signal — *after* a `take_pending_ipc` message consume (:1233) may already have delivered a real message ahead of it. The arm also lacks the entry `consume_bound_notification_word` (:959 analog) — a pending bound word at REPLY_RECV entry parks the server anyway (deferred, not lost — the entry consume is the weaker half of the finding). The fastpath-parked server is the same waiter — the consult cannot distinguish park sites, and the fastpath resume path has no consume at all. | Consume `take_ipc_notified` in the REPLY_RECV resume legs (after the wake-flag checks; pending-first ordering stays consistent with SYS_RECV's :1233→:1248 order) and add the entry `consume_bound_notification_word` consult at the arm's head under the same hold; the fastpath leg needs its signal-class resolution (or the consult/`-park` must refuse the fastpath-parked shape). Expected-red pin `defect_m_ipc4_rev1_reply_recv_must_consume_bound_signal`. |
| F-IPC4-REV-2 | major | `kernel/src/ipc/notification.rs:395-404` (`signal_and_consume` — queue-only), `kernel/src/syscall/abi.rs:1264-1284` (`drain_pending_irq_deliveries` → `notif.signal_and_consume(entry.badge)`), `kernel/src/cap/space.rs:6425` (P37 domain-fault `notif.signal_and_consume(word)`), `kernel/src/cap/space.rs:~13560-13640` (`signal_notification_deliver` — bound consult lives only here, reached only from `SYS_SIGNAL`) | The bound consult is attached to the `SYS_SIGNAL` door only. Every kernel-internal signal path — the IRQ drain (all IOAPIC + MSI/MSI-X deliveries funnel through `trigger_hardware_interrupt` → `drain_pending_irq_deliveries`) and the P37 domain-fault exception leg — calls `signal_and_consume`, which ORs the bits and pops the *notification* wait queue, never consulting `bound_tcb`. A bound TCB parked in `BlockedOnReceive` on an endpoint is therefore never spliced or woken by an IRQ or a domain fault — the word accrues on the object and stays there (the `SYS_RECV` entry consume can only take it if the waiter is woken by something else first — for a server parked awaiting clients that is precisely the IRQ it is waiting on). This defeats the feature's headline purpose on its canonical source: bound notifications exist so a parked driver wakes on async events, and the dominant async source is the IRQ path. `signal_and_consume` on a bound notification does still pop a `BlockedOnNotification` waiter correctly — only the bound-pairing consult is missing. | Route internal signal deliveries through a bound-consult-aware path — e.g. lift the bound leg into `signal_and_consume`'s shared shape (or give the drain/P37 legs the same `signal_notification_deliver` consult under their `CAP_SPACE` hold), so the pairing is honored wherever a signal lands. Expected-red pin `defect_m_ipc4_rev2_internal_signal_paths_must_bound_consult`. |
| F-IPC4-REV-3 | minor | `kernel/src/syscall/mod.rs:4533-4756` (arm — `let badge = frame.rdx` :4584, no `badge == 0` gate), `kernel/src/cap/space.rs:4457` (`SYS_IRQ_CONTROL`'s `IrqControlError::Badge` gate for contrast), `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` §3.6 item 22 tail, `docs/adr/IPC-FASE4.md` rule-4 text, TRACK-U row 934 | Three surfaces assert both IRQ bind doors refuse badge=0 via `SYS_ERR_IRQ_BADGE` — "the IRQ path already ORs the bind-time badge — `SYS_IRQ_CONTROL`/`SYS_INTERRUPT_BIND` recusam badge=0" — but `SYS_INTERRUPT_BIND` (row 32) reads `frame.rdx` and installs it ungated. `SYS_IRQ_CONTROL` does gate (:4457) — the claim is true for one door and false for the other. The door shape is pre-existing (absent on base `fc9d5cbb5`), but the lane re-asserted the false invariant as "rule 4 structurally satisfied" on all three surfaces. Runtime consequence is benign-but-wrong: a badge-0 binding installs silently and is dead by semantics (`signal_and_consume` no-ops at word 0) — the caller gets `0` (success) and a binding that can never fire, where the contract promises a typed refusal. | Add the `badge == 0 → SYS_ERR_IRQ_BADGE` gate to the arm (the error and the sibling-door precedent already exist), or re-aim the docs to scope the refusal to `SYS_IRQ_CONTROL` alone. Expected-red pin `defect_m_ipc4_rev3_interrupt_bind_must_refuse_zero_badge`. |
| F-IPC4-REV-4 | minor | `kernel/src/syscall/mod.rs:2951-3047` (arm gates: `dying`, `blocked_on.is_some()`, both-halves cardinality — no `Suspended`), `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` §3.6 item 21 (:367 — "is `dying`/`Suspended`"), `docs/adr/IPC-FASE4.md:107` (B.6 refusal list), `kernel/tests/ipc-model/src/model.rs:926` (`BindNotif` requires `th.run == RunState::Ready`) | The documented refusal set includes a `Suspended` target — contract item 21, ADR B.6 and the model's `BindNotif` enable-gate (`run == Ready`) all say refused — but the arm (and the `SYS_TCB_SET_IPC_BUFFER` template it mirrors) gates only `blocked_on`/`dying`/cardinality: a `Suspended` TCB binds fine. Three-way drift — contract, ADR and model each describe a refusal the code does not perform — and a fidelity hole: the model can never explore a shape production admits (a Suspended-bound TCB resumed mid-wait is unexplorable in the model). Runtime impact is inert (the pairing just sits on a suspended TCB), so the finding is contract/fidelity class — same class as F-IPC3-REV-1 (m). | Gate `state == ThreadState::Suspended` in the arm (matching the written contract), or re-aim contract+ADR+model to drop the claim. Expected-red pin `defect_m_ipc4_rev4_bind_must_refuse_suspended_target`. |
| F-IPC4-REV-5 | note | `docs/tracku/IPC_FASE4.md:29` | The harness cell says "14 testes" — `r_ipc_fase4.rs` carries 21 `#[test]`s (the cell's own parenthetical adds to 21: 10 functional + 10 anchors + bookkeeping). Stale count from an earlier draft; identical class to F-IPC3-REV-3. | Re-aim the cell to 21. Expected-red pin `defect_n_ipc4_rev5_lane_doc_test_count_drift`. |
| F-IPC4-REV-6 | note | TRACK-U row 934 (`160_789` LoC / `16_562` space.rs literals) | The row's kernel/src census is the *pre-fuse* recount — the merge `ac6e5e2ae` (w10-guest-tick + w12-virtio-net chains fused mid-lane) added +17 kernel/src LoC and +1 `space.rs` line, and the post-merge sidecar (`099e7e5a4`, "post-merge gate re-derivation at fused tip") re-ran the gates without re-aiming the literals. Review-head recount: `kernel/src` **160_806** LoC / **248** files / `cap/space.rs` **16_563** / `unsafe{` blocks **567** / `asm!` sites **141** / `SYS_*` consts **129** — only the two LoC literals drifted; the rest re-derive verbatim. | Re-aim the two literals to the fused-tip recount. Expected-red pin `defect_n_ipc4_rev6_census_literals_must_match_fused_tip`. |

## Axis dispositions (verified, not findings)

1. **Row 92 + MAX-27 honest on both twins.**
   `SYS_TCB_BIND_NOTIFICATION: u64 = 92` adjoins the armed set
   (87 IPC-buffer / 88 IRQ / 89-90 NB / 91 REPLY — no collision, the
   first free row); `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX-27`
   adjoins the `SYS_ERR_*` tail band; `LAPSE_BAND_FLOOR` re-points
   `SYS_ERR_IPC_REPLY_LOST → SYS_ERR_NOTIFICATION_UNBADGED` on both
   `shared/src/syscall_abi.rs` (:1098) and `kernel/src/syscall/abi.rs`
   twins — `is_lapse_word` covers the band automatically
   (`w >= LAPSE_BAND_FLOOR`, shared:1106). No MAX-26-anchored
   stragglers: the floor name is the only site that mattered and it
   re-points verbatim; census/manifest entries rebaked.
2. **Rule 1 verified at the door.** `notif_cap.badge == 0 → return
   SYS_ERR_NOTIFICATION_UNBADGED` (mod.rs:3683-3685) runs *before*
   `signal_notification_deliver` — no state moves on refusal. The
   kernel-internal paths (IRQ drain, P37) carry no badge-0 risk —
   their badge is the bind-time record (see disposition 5) and
   `signal_and_consume` no-ops on a zero word regardless.
3. **Rules 2/3 verified — no collateral refusal.** `SYS_WAIT` on an
   unbadged cap carries no badge gate (arm :3748+ — Notification+READ
   only); `SYS_CNODE_MINT` has no `badge != 0` refusal (badge 0 stays
   a legal "no badge" mint — `signal()` treats it as unbadged);
   `SYS_TCB_BIND_NOTIFICATION` resolves the target's cap via
   `resolve_bound_notification` = Notification+READ+live, no badge
   requirement (space.rs:13487+); `SYS_IRQ_CONTROL` takes the notif
   on WRITE, no badge requirement. The unbadged cap is load-bearing
   as the wait-side cap (LLM done doorbell at 288 waits on the
   unbadged original while 289..291 carry the badged signal copies).
4. **Rule 4 verified at the source — with a caveat (F-IPC4-REV-3).**
   The IRQ delivery ORs `entry.badge` — the value stamped at bind —
   never caller or delivery-time bits (abi.rs:1280;
   `SYS_IRQ_CONTROL` gates `badge == 0` at space.rs:4457). No kernel
   site ORs arbitrary caller/hardcoded bits: `SYS_SIGNAL` reads only
   `cap.badge` (`let bits = frame.rsi` is gone — RSI dead on the
   wire), the IRQ path uses the bind record, P37's word is the
   structured `reason | domain_id<<32`. The only false note is the
   claimed `SYS_INTERRUPT_BIND` badge gate.
5. **Rule 5 verified.** ADR documents the badge-1 mint for simple
   use (`badge = 1 instalada pelo provisionador`, IPC-FASE4.md:85-89)
   and the loader actually mints it — VFS READY/MBX_REQ @badge 1,
   MBX_REQ_ACK copy @badge 2 slot 11, LLM done `1 << w` @289-291,
   per-domain `1 << i` windows (tcg 43-46, svc 74-77, pt/vmm
   133-135) — all verified against `init/src/loader.rs` and the
   callers' signal sites (every `signal(...)` in the tree is one-arg;
   the two-arg survivors are bootcheck's `sys_signal` scratch-mint
   wrapper — mint-signal-revoke at slot 2040 under
   `SIGNAL_SCRATCH_LOCK`, init's at slot 55 — which mints a
   `bits`-badged copy, signals it, revokes it).
6. **Bound-consult-first is real.** Inside
   `signal_notification_deliver` the consult order under the single
   `CAP_SPACE` hold is: `word |= cap.badge` → `bound_endpoint_wait()`
   → `remove_thread(idx)` + `take_word()` → `BoundWaiter`; else
   `pop_wait()` → `QueueWaiter`; else `Idle`. The consult's gate list
   is complete and correct: generation-exact on the pairing,
   `state == BlockedOnReceive`, `!dying`, `reply_thread.is_none()`,
   all four wake flags clear, and TCB-half symmetry
   (`t.bound_notification == Some(self_handle)`) before
   `blocked_on == Endpoint` resolves the queue handle. The splice
   reuses `remove_thread` — the standing generation +
   `ipc_block_seq` identity machinery — and `remove_from_queue`
   clears `prev_blocked`/`next_blocked`/`blocked_on` so the one-
   queue-per-waiter invariant is preserved (no wait-set, never both
   queued and delivered).
7. **No lost wakeup on the park-vs-signal race.**
   `ipc_endpoint_recv_window_checked` stamps `BlockedOnReceive` +
   the queue link under `CAP_SPACE` before the hold releases, so a
   racing signal's consult either runs entirely before the park
   (word accrues → the entry consume takes it at :959) or entirely
   after (splice + `unblock_thread` → Ready →
   `block_current_inner`'s Ready-refusal means the resumed syscall
   never parks). The timer leg is stale-proofed: the consult refuses
   `ipc_timed_out`, the splice's `ipc_deadline = 0` stales any queued
   TimerEvent through `timer_event_live`'s (deadline, wait_seq)
   identity, and the deferred purge is `blocked_on`+seq gated.
8. **Consume discipline is correct where it exists.** The RECV-entry
   consume is generation-exact (`slot_matches_handle` — a
   destroyed-and-recycled notification's word never feeds a stale
   pairing) and never phantoms (`take_word` returns `None` at 0). It
   runs before the endpoint window consult under the same hold and
   returns `write_notification_output_buffered_or` — the
   signal-class output (`sender_tid = u64::MAX`, `label = 0`,
   `length = 1`, `badge = words[0] = word`, `extra_caps_count = 0`;
   the MAX sender-tid is the receiver's signal-vs-message
   discriminator). `take_ipc_notified` consumes the mark once
   (clears flag + bits); every error consume clears the pair (≥4
   sites); `take_ipc_wait_cancelled` treats an armed `ipc_notified`
   as commit evidence — the suspend-vs-signal race resolves to
   "delivered" correctly in both orders.
9. **Pairing lifecycle is gen-exact and symmetric.** Bind resolves
   the notification in the *target's* root (Notification+READ+live),
   enforces 1:1 in both directions (`bound_tcb` vacant ∧
   `bound_notification` vacant), installs both halves under one
   `CAP_SPACE → THREADS[target]` hold, and refuses on
   `dying`/`blocked_on` — a `blocked_on` target can't take a pairing
   mid-wait (the bind-vs-block race is serialized by the hold: park
   stamps `blocked_on` inside it, so either bind wins or the blocked
   gate refuses). Unbind clears both halves when the pairing still
   matches; `delete_thread` sweeps via
   `clear_bound_notification_for_thread` with the dead generation;
   the Notification-destroy arm clears the TCB half gen-exactly — a
   recycled slot's fresh incarnation is never confused for the dead
   pairing. Suspend preserves the pairing (the cancel arm refuses on
   commit evidence; the pairing re-arms the wait on the next RECV).
10. **Model + loom coverage is real.** `Thread.{bound_notif,
    notified}`, `Notif.bound_tcb`, `Action::{BindNotif,UnbindNotif,
    Signal{notif,badge}}`, `Event::{BindNotif,UnbindNotif,SignalRefused,
    BoundSignal,ConsumeBoundWord}`, and I9 (both symmetry directions
    + "notified implies pending-with-word") all mirror the production
    gates — including the RECV-entry consume as a synthetic
    `Delivered` wait and `SignalRefused` on badge 0. 10 directed
    tests cover splice/accrual/stale-gen/unbind-then-signal/
    suspended-keeps-pairing/recycle/destroy; the two new loom legs
    race the bound signal against queue-pop + timeout + suspend +
    consume (`loom_bound_signal_vs_queue_interleavings_hold`) and
    against unbind (`loom_unbind_never_leaves_a_delivery_to_nowhere`)
    — signal-vs-pop and signal-vs-timeout are genuinely exercised;
    bind-vs-block needs no loom leg (it is a same-hold ordering,
    serialized by `CAP_SPACE`, covered at model level by the
    `BindNotif` enable-gate). The model's one fidelity gap is
    F-IPC4-REV-4's `run == Ready` gate.
11. **ABI freeze discipline complete.** §13 record row lands
    ("ipc-fase4"), the manifest rebakes with row 92 + `MAX-27` +
    `arm`/`body`/`tail SYS_TCB_BIND_NOTIFICATION` entries + the
    `cfg-block SYS_SIGNAL` + the two slot consts + `arms 91 /
    members 93`, and the contract doc carries row 92 (§3 table), the
    `MAX-27` error row, the rewritten `SYS_SIGNAL`/`§7` notification
    model, and the two new §3.6 register-deviation items (21/22) —
    `bash tools/check-abi-freeze.sh` re-run green at this head.
12. **Pin census is honest except where noted.** `r_ipc_fase4.rs`
    carries exactly 21 `#[test]`s — the 10 functional legs drive the
    real `cap/space.rs` machinery (`receive` to park,
    `bind_notification_to_tcb`, `signal_notification_deliver`,
    `take_ipc_notified` clears) — no vacuous anchors; the ordering
    pin asserts `bound_pos < pop_pos` inside the deliver arm. The
    count claim in the lane doc is the only drift (F-IPC4-REV-5).
13. **Suite greens reproduce.** The lane's own module runs 21/21
    green at this head (see Gates); the expected-red classification
    in its sidecar (census drift, revoked-shape pins — the two-arg
    `signal(cptr,bits)` anchors — TEST_LOCK poison cascade) matches
    this review's independent classification; the reds named in the
    sidecar (`f_ipc_1_8_cancel_consume_lacks_unlink` revoked-shape by
    the `|| ipc_notified` extension, `ipc_doors_and_deposit_gates`
    pre-existing, `rev1_f_ipc_1_10_1_11` census drift) all classify
    as described — no semantic reds hiding.

## Observations (non-findings)

- **`consume_bound_notification_word` before the window consult**
  means a pending bound word beats a queued sender — consistent with
  the door's "signal outranks the wait" contract (the sender stays
  parked for the next wait; no loss).
- **The consult deliberately ignores `ipc_notified`** — correct for
  the covered paths (a notified waiter was spliced and unblocked, so
  it is never on the queue to be re-hit) — the reachable case is
  F-IPC4-REV-1's leak, not the consult's gate.
- **`write_notification_output_buffered_or` drops the word on a
  failed copyout** (`SYS_ERR_IPC_COPYOUT` after `take_word`) — same
  loss class as message copyout failure, pre-existing contract shape.
- **`SYS_TCB_SET_IPC_BUFFER` also lacks a `Suspended` gate** — the
  row-92 arm mirrors its template faithfully; the drift is in what
  the new door's contract *claims* over the template, not the
  template itself.
- **`badge == 0` `SYS_INTERRUPT_BIND` is silently dead rather than a
  phantom wake** — `signal_and_consume` no-ops on word 0, so the
  wrongness is the missing typed refusal (claimed), not a 0-word
  delivery.
- **Unused-but-armed `SIGNAL_SCRATCH_LOCK`/slot constants** — the
  scratch slots (init 55, bootcheck 2040) sit inside each domain's
  free window and the lock serializes bootcheck's multi-thread
  callers; init documents single-consumer ordering. Consistent.
- **Model consult adds `pending.is_none()`/`pending_err.is_none()`
  conjuncts** production lacks — unreachable either way (pending
  installs only on popped/unlinked waits, so a queue-linked waiter
  never carries one); over-modeling on an unreachable shape, no
  fidelity consequence.

## Gates re-run (this review, verbatim)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  → this lane's own `rev_*` pins green; `defect_*_ipc4_rev*` red by
  exact count (see sidecar).
- `bash tools/check-abi-freeze.sh` → PASS at this head (the lane's
  §13 amendment + manifest rebake cover the drift).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` →
  clean (warnings pre-existing).
- ipc-model `cargo test` / `RUSTFLAGS="--cfg loom" cargo test
  --features loom` → re-run at this head (model untouched —
  read-only); verbatim tails in the sidecar.

## Corrective addendum (corr-ipc-fase4)

Corrective lane `corr/ipc-fase4` (branched off this review's
head `c01736686`, fused with `wave1/integration` at `4c24e70b6`)
closed all six findings in the kernel + ipc-model + docs/pins --
zero edits to `r_rev_ipc_fase4.rs`, zero edits to the findings
above. Each defect pin now passes:

| id | status | fix (evidence) |
|----|--------|----------------|
| F-IPC4-REV-1 | CLOSED | `SYS_REPLY_RECV` consults `consume_bound_notification_word` at entry inside the park's own CAP_SPACE hold on both park legs (the reply-leg chained park and the empty-queue park) -- the consult+park is atomic, so no bound word can land between them; both Blocked resume paths consume `scheduler::take_ipc_notified()` after `take_pending_ipc` and deliver the signal-class output via `write_notification_output_buffered_or` (RAX=word verbatim, `SYS_ERR_IPC_COPYOUT` on failure); the arch fastpath (`arch/x86_64/syscall.rs`) refuses the bound-server park shape outright (`bound_notification.is_some()` -> 0) -- the only parking shape the splice could produce without a consume is gated out. A spliced server now resolves the signal class; `ipc_notified`/`notification_bits` cannot leak armed into its next wait, and a second splice finds an unblocked owner (the mark rides the word). |
| F-IPC4-REV-2 | CLOSED | `signal_and_consume` returns `SignalConsume` and runs `bound_endpoint_wait` inside the primitive (notification.rs); `signal_deliver_legs` (cap/space.rs) carries the bound-first order for every signaler -- consult, same-hold revalidation, `remove_thread` splice, `take_word`, `pop_wait` fallback -- under the caller's single CAP_SPACE hold. The IRQ drain delivers through `signal_notification_word_deliver` (abi.rs) and the P37 domain-fault leg through `signal_notification_word_deliver_id` -- the same legs, no second semantics. A bound TCB parked `BlockedOnReceive` on an endpoint is spliced and woken by the feature's canonical IRQ source. ipc-model gained `Action::KernelSignal`/`Event::KernelSignal` for the internal-source class and loom legs `loom_kernel_signal_shares_the_bound_consult` + `loom_bound_splice_vs_reply_recv_resume_consume`. |
| F-IPC4-REV-3 | CLOSED | `SYS_INTERRUPT_BIND` reads `badge = frame.rdx` then refuses `badge == 0` with the typed `SYS_ERR_IRQ_BADGE` before the CDT-edge check and the BOUND_INTERRUPTS install leg -- the same refusal class `SYS_IRQ_CONTROL` carries (`IrqControlError::Badge`). The claimed contract item-22/ADR rule-4/TRACK-U text is now true. |
| F-IPC4-REV-4 | CLOSED | the row-92 arm refuses `tcb.state == ThreadState::Suspended` (typed `Err`, between the `dying` and `blocked_on` gates) -- matching contract item 21, ADR B.6 and the model's `run == RunState::Ready` BindNotif gate; the model explores only shapes production admits. |
| F-IPC4-REV-5 | CLOSED | `docs/tracku/IPC_FASE4.md:29` re-aimed to "21 testes" -- the pin file's real count. |
| F-IPC4-REV-6 | CLOSED | the TRACK-U `ipc-fase4-bound-notifications` row's census literals re-aimed verbatim to the review-head recount (`160_806` kernel/src LoC, `16_563` cap/space.rs). This lane's own `| ipc-fase4-corr |` END row carries the post-corr recount (161_084 / 16_650). |

Corr pins `kernel/tests/r01a-host/src/r_corr_ipc_fase4.rs`
behaviorally re-derive each fix on the real mounted
`cap/space.rs`; corr doc `docs/tracku/IPC_FASE4_CORR.md`
carries the per-finding closure table; gate tails in
`kernel/logs/solo-integration/corr-ipc-fase4.cmd.txt`.
