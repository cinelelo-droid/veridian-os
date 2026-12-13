# Wave 47 Lane 6 — registry reply blocker fixed, TCG boot evidence

## Diagnosis (boot47-out4)

- `[registry] Returning error status! Words: UNKNOWN` was status 1
  (NOT_FOUND) with no debug label: vision looked up `llm_agent`
  before the LLM agent registers (it registers only after its
  validation/bench sequence). Expected, not the defect.
- The defect: `[SYSCALL] SYS_REPLY_RECV: reply target 8 not
  waiting for server` ended the naming-server loop on its first
  reply. Slowpath SYS_CALL delivery in `kernel/src/syscall/mod.rs`
  recorded only server -> client (`set_reply_target` on the
  receiver), while SYS_REPLY_RECV revalidation requires the
  client to name the server (`reply_target_is(server_identity)`).
  The arch fastpath already sets both directions; every slowpath
  delivery site (SYS_RECV popped/pending, SYS_CALL rendezvous
  both receiver shapes, SYS_REPLY_RECV chained/immediate/pending)
  now sets the reciprocal half. A rendezvous caller already
  `BlockedOnReceive` naming the receiver is treated as awaiting
  reply, never woken as a plain send.
- Affinity errors are benign on this profile: llm workers request
  AP mask `0b1110`, smp=1 has only CPU0 online, the error is
  ignored (`let _ =`), workers run on CPU0 and SMP validations
  pass.
- Cross-root worker call still fails intermittently (out4 at
  unmap, receiver slot 9; out5/out6 at map-share, receiver
  slot 4, `SYS_SEND: receiver slot N reused before delivery`):
  a popped receiver is not `BlockedOnReceive`, i.e. stale/
  duplicate endpoint-queue state or a duplicate wake. Not fixed
  here; it is the next IPC blocker after the registry.

## Fix commits (orch47/lane6, no merge/push)

- `4988a0da5` reciprocal reply target on slowpath SYS_CALL
  delivery + registry NOT_FOUND label + host pin.
- `e73863d0f` Lane 7 SYS_RETYPE review changes, separate commit:
  slot-20 authority delta named (phys `0x0` -> `0x800000` when
  reclaimable RAM stopped backing it), selection restricted to
  `Mmio|Reserved` with region kind logged — which changed the
  identity again in out6 to phys `0x1800000 kind=Reserved`, so
  the `0x800000` page was not Mmio/Reserved — pure classification
  helpers with negative rows N7/N9/N12/N13/N14, construction-site
  census pin (fails on unclassified sites), N17/N19 shape pins,
  inverted retype error string fixed with fixtures flipped.

Host evidence: `wave47_` r01a filter 6 passed / 0 failed
(2361 filtered); flipped pins `lane8_wave25_iomem` 1/1 and
`arg_block_provisioned_dest` 3/3; kernel bare-metal check rc=0.

## Boot runs (TCG, smp=1, timeout 300, exit 124 = timeout)

- boot47-out5 (registry fix only): 25,543 lines, sha256
  `fab91a6712a0dff70e90825c7280c33f830b4935b883882a5a9719a45eaffc08`.
  Registry stays alive answering NOT_FOUND (12,623 OP_LOOKUPs);
  no `reply target not waiting`, no `ipc_reply_recv failed`.
- boot47-out6 (final tip incl. Lane 7 changes): 34,735 lines,
  sha256 `67f24081c938c14d5b2757dda9463631a3ffbba68317c827bb388aba993efdc4`.
  Slot 20 line: `phys 0x1800000 kind=Reserved`. Same registry
  behaviour (17,219 OP_LOOKUPs).

Furthest markers both runs: bootstrap IPC ready, registry/llm/
vision spawned, Vision Matrix Ready, SMP workers online 3,
KV/microtensor/f32/INT4/SMP validations OK, `bench_256 matmul
start` — still running at timeout. No OP_REGISTER, no
"Registered with Naming Server", no "Found llm_agent", no panic.

## Next blockers

1. Vision lookup busy-loop: yield-retry with two registry serial
   prints per lookup floods serial (tens of thousands of lines)
   and starves the LLM bench that precedes registration on
   TCG/smp=1. Needs backoff and/or register-before-bench and/or
   registry print removal before registration can be observed
   within 300 s.
2. Cross-root worker IPC stale-receiver failure (above).
3. Affinity mask vs online CPUs: cosmetic on smp=1.

Classification: BOOTED past bootstrap with a live naming
server; NOT interactively validated; registration/lookup
success not yet observed.
