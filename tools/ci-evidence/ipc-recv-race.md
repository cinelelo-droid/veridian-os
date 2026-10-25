# hark/ipc-recv-race — follow-ups of the IPC late-reply fix (762a24686)

Base: origin/integration/native-alpha 762a24686. Branch hark/ipc-recv-race (local: no push, no merge).
Host: 2 vCPU aarch64 sandbox, QEMU x86_64 TCG, release builds, boots strictly serial.
lane/01..09 and solo-integration untouched. All touched files keep their line endings
(kernel/src/arch/x86_64/interrupts.rs is CRLF and stays CRLF; the rest are LF).
Gate/soak numbers for the final SHA are in the worktree REPORT.md (not committed).

## (1) SYS_RECV with a deadline: delivery vs timeout was not atomic

**Root cause.** A sender that pops a receive waiter commits the message with
`set_pending_ipc` under the receiver's `THREADS` lock (gated on `!ipc_timed_out`), but left
the receiver's `ipc_deadline` armed. The expiry scan marks `ipc_timed_out` under that same
lock whenever the state is still blocked and the armed deadline is non-zero. If the deadline
fired between the store and the sender's wake, the receiver resumed through
`take_ipc_timeout` (timeout first), which drains `pending_ipc` as dead-wait residue: the
receiver returned `SYS_ERR_IPC_TIMEOUT` and the message was gone, while the sender had already
returned "delivered" (SYS_SEND 0; a SYS_CALL sender was even paired and then sat in a reply
wait the server never knew about until its own deadline). Same hole on the SYS_CALL ->
REPLY_RECV slowpath frame write (no disarm), on the arch fastpath CALL -> REPLY_RECV (no
`ipc_timed_out` check, no disarm), and on the fault-report store (no `!ipc_timed_out` gate).
A store into a still-running receiver (mid-park, before its `arm_ipc_timeout`) could also get
a deadline stamped AFTER the delivery.

**Fix (same commit rule as the reply side).**
- `Tcb::set_pending_ipc` is the commit point: it disarms `ipc_deadline` and stamps
  `ipc_wait_committed` (the IPC-LR `ipc_reply_committed`, renamed because it now marks any
  delivery committed into the current wait). Every caller already re-checks `!ipc_timed_out`
  in the same hold; the fault-report store in `interrupts.rs` now does too.
- The SYS_CALL -> REPLY_RECV slowpath frame write disarms + marks in its gate hold.
- Fastpath CALL: a timed-out receiver is refused before the pop (slowpath drops it, the purge
  completes the timeout); a delivered receiver's deadline is disarmed under its lock.
- A mid-park receiver's `arm_ipc_timeout` consumes the mark instead of arming
  (`arm_may_stamp_deadline`), and the timer-heap refusal path no longer turns a committed
  delivery into `SYS_ERR_TIMER_EXHAUSTED` (`arm_refusal_may_time_out`).

Result: exactly one of {message, timeout}. If the timeout wins, the store is refused and the
sender retries the next receiver / queues — it is never told it delivered.

## (2) Running plain SYS_SEND sender popped on SMP was never woken

**Root cause.** Plain SYS_SEND queues itself (`ep.send`, BlockedOnSend) and only then, outside
CAP_SPACE, writes `rax = 0`, arms its deadline and parks. A receiver on another core can pop it
inside that window. Every receiver-side release wake (SYS_RECV, the three SYS_REPLY_RECV
pop sites, the cap-deposit error wake) confirmed `active_on_cpu.is_none()` — a pin meant for
the fault arm's mid-park report — so the wake of the still-running sender was refused. It then
parked BlockedOnSend with no queue link and no wake edge: sleeps to its deadline and returns a
false `SYS_ERR_IPC_TIMEOUT` for a delivered message, or sleeps forever when unbounded. Also not
atomic: the deadline stayed armed between the pop gate and the wake.

**Fix (the IPC-LR marker technique).**
- `Tcb.ipc_send_queued`, stamped in the SAME CAP_SPACE hold as the SYS_SEND `ep.send` push
  (twin of `ipc_call_queued`), drained by `begin_ipc_wait`. Fault-report parks never carry it.
- `claim_popped_sender` replaces the four send-queue pop gates: same predicate, and in the same
  `THREADS` hold commits a marked plain-SEND wait (`reply_wait::send_delivery_commits`:
  deadline disarmed, `ipc_wait_committed` stamped; a not-yet-run arm consumes it).
- `queued_sender_wakeable` (= `reply_wait::queued_wait_wakeable`) replaces the bare
  `active_on_cpu.is_none()` in all 10 release / error-wake confirms: a running waiter is
  woken iff it carries `ipc_send_queued` or `ipc_call_queued`; the unmarked fault-arm mid-park
  stays refused. Waking a running thread is the same edge the reply path already uses for a
  mid-park CALL (it turns `Ready`, its own `block_current` becomes a no-op).
- `requeue_or_fail_popped_sender`: a claimed plain-SEND waiter whose caps the server refuses
  is failed with the typed error wake (`pending_send_error = u64::MAX`, as SYS_RECV already
  does) instead of being re-linked without its deadline; unclaimed waiters (CALL, fault) keep
  the old requeue.

## (3) Caps transferred before a refused reply — assessed, NOT rolled back (documented)

> **Superseded by hark/ipc-cap-commit (IPC-CC):** the deposit now happens inside the commit
> (prepare under CAP_SPACE, publish iff committed, else abort) for the reply and the three
> SYS_SEND/SYS_CALL store sites — see tools/ci-evidence/ipc-cap-commit.md. The text below is the
> original IPC-RR assessment.

`SYS_REPLY_RECV` deposits the reply caps into the client CSpace before the frame-write commit
gate; if the gate then refuses (timed out / slot turned over) the caps stay. Not rolled back:
- They are GRANT-right copies (CDT-derived, holder-pays, charged to the client) that the
  server chose to give this client — no authority escalation, no confidentiality leak.
- The client is already running (timed out) and may have used, derived from or moved them;
  revoking across its CSpace + CDT from the server's syscall would race its own cap ops, needs
  a CAP_SPACE -> CDT revoke of nodes that may have children, and silently mutates a CSpace the
  owner did not touch — not "safe and simple".
- Same contract as C3 copyout-after-commit (caps REMAIN), already documented in the code.
Residual: the client may hold up to 3 orphan slots it was never told about (it can find and
revoke them). The same class exists on SYS_SEND/SYS_CALL -> receiver when the store gate refuses
after the deposit (stale-pop retry). A clean fix would move the deposit inside the commit (lock
order CAP_SPACE -> THREADS -> CDT needs review) — left as a follow-up. Comment at the
dead-pairing arm in `SYS_REPLY_RECV`.

## Evidence
- Host models in `kernel/src/ipc/reply_wait.rs` (mounted twice by r01a-host):
  `recv_deadline_race_resolves_exactly_one_way_in_every_interleaving` (60 orders of
  arm/park/pop/store/wake/timer: message <=> sender delivered, timeout => sender not told,
  never spurious/stuck) + `pre_fix_recv_model_loses_a_delivered_message_to_the_timer`;
  `mid_park_plain_send_resolves_exactly_one_way_in_every_interleaving` (30 orders x
  bounded/unbounded) + `pre_fix_send_model_sleeps_past_a_delivery` (false timeout AND stuck
  forever reproduced); `plain_send_delivery_commit_and_mid_park_wake_rules`.
- Source pins: `lane07_reply_pin_split.rs::kernel_recv_race_wiring`.
- Temporary probe (0551eb63a, removed in the next commit): 2 ms TSC spin after every plain
  SEND queue + prints for every queued plain SEND, mid-park pops and stores into an armed
  receive deadline. Base 762a24686 + spin/mid-park print (log preb-1): PASS 13/13 6/6, 0
  mid-park pops. Fixed + full probe (probe-1): PASS 13/13 6/6 91.3 s, **0 `[IPCRR]` lines**:
  in the default boot profile no plain SYS_SEND ever queues and no message is stored into a
  receive wait with an armed deadline. Both races are therefore latent in the gate profile
  (no boot reproduction possible without a new fixture); the host models are the proof.
