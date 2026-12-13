# Wave 47 Lane 6 task 4 — vision flood + cross-root stale receiver

Tip `cfda3f752` on `orch47/lane6`, no merge/push.

## Vision lookup flood (out6: 34,735 lines, 17,219 OP_LOOKUP)

Root causes: llm_agent registered only after validation +
bench_256 (outlives the TCG window), vision polled with a
single yield, and the registry printed two serial lines per
NOT_FOUND lookup.

Fixes (`fd7a2a89e`): llm registers and serves the vision
transaction before validation/bench; vision exponential yield
backoff 1..=1024; registry silent on OP_LOOKUP/NOT_FOUND,
still logs OP_REGISTER, lookup-found, and other errors.
Registry also logs the registered cap slot (`cfda3f752`).

## Cross-root stale receiver (diagnosed, fixed)

`frame cross-root share test` failed at map-share with
`SYS_SEND: receiver slot 4 reused before delivery`.
Caller-traced unblocks (out10) proved the primary defect:
SYS_RECV resumed-pending unblocked `pending.sender`
unconditionally. For a rendezvous SYS_SEND the sender had
already returned and was BlockedOnReceive awaiting the
reply; waking it was spurious (SYS_RECV returned frame.rax,
no pending IPC) and left its endpoint queue entry stale,
which the worker's reply then popped.

Fix (`c333bdb4a`): plain-sender wakes in SYS_RECV
(immediate + resumed) and SYS_REPLY_RECV (chained +
immediate) only while the sender is still BlockedOnSend
(generation/dying checked). Init cross-root mismatch now
prints cmd/ret/label/len/words.

Related hardening (`e83f4f27b`): every libveridian syscall
wrapper pins R15=0 (kernel IPC timeout us; unset R15 armed
garbage deadlines), and `block_current` timeout-won purges
the queued waiter from IPC queues like `timer_tick`.
r01a-host BootInfo stub gained production reserved/kernel
fields so the suite compiles again.

## Evidence

Tests: r01a `wave47_` 9 passed / 0 failed (2361 filtered);
kernel bare-metal check rc=0.

TCG smp=1, exit 124 = timeout in all runs:

- out7 (300s, flood fix only): 302 lines, sha256
  `8fa0ca85…a233`; OP_REGISTER, Registered, OP_LOOKUP found,
  Found llm_agent, `Recebido: Matriz de Visao Pronta`,
  bench_64 done, bench_256 start at timeout. Cross-root
  still failed map-share.
- out11 (300s, + cross-root fix): 276 lines, sha256
  `7faee947…de53`; `frame cross-root share test OK`,
  OP_REGISTER/lookup found, but registry reply cap transfer
  failed GRANT once (`server loop ending`) — timing variant,
  not reproduced in out12/out13; next blocker to watch.
- out13 (300s, final tip): 283 lines, sha256
  `242ba46d…ee0`; bootstrap IPC ready, cross-root share OK,
  register cap slot=16, Registered, OP_LOOKUP found, Found
  llm_agent, Recebido, KV/microtensor smoke passed, in
  microtensor validation at timeout. No panic, no shell
  interaction: BOOTED only, not interactively validated.

Next blockers: intermittent registry reply-cap GRANT
failure (out11 only), affinity errors on smp=1 (benign),
bench_256/validation still outlives TCG window after the
vision transaction.
