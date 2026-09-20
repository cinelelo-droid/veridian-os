# BLK-CONF v1

This standalone host crate is the Phase 29.2 oracle for the LDD `blk`
provider. It exercises the D3 block-provider wire contract. The core case
runner is `no_std`-compatible (the TCG client links it), while the host
leg uses the in-process loopback provider.

The contract is written against `shared/src/d3_contract.rs` (P28-R4 +
P29-R4: the contract wins over driver behavior), not against the driver
implementation.

Run the host leg with:

```text
# from outside the repo's .cargo/config.toml search path (build-std is
# kernel-only), as tools/validate_phase6.sh does for the other host crates:
(cd / && cargo test --manifest-path "$REPO/conformance/blk/Cargo.toml")
(cd / && cargo run  --manifest-path "$REPO/conformance/blk/Cargo.toml" --bin blk-conf)
```

## TCG leg

The TCG leg runs the same cases against the live Ring-3 `blk` provider:

```text
tools/run-blk-conf-tcg.sh --intremap 0 --repeat 3 \
  --run-root kernel/logs/r29-2/intremap-0
tools/run-blk-conf-tcg.sh --intremap 1 --repeat 3 \
  --run-root kernel/logs/r29-2/intremap-1
```

The wrapper is re-based on `tools/run-r28-svc-tcg.sh`. Under the conf
profile (init feature `blk-conf-profile`) the client ELF is staged as
`vfs_server.elf` — the claims-free DRIVER_DOMAINS spec mints the
DOMAIN_SERVICE_* band and suppresses the agent spawn (P26-R8), so zero
spec-table change is needed, and the real vfs is absent by design
(DQ-29-3). The vblk spec's revoke-under-service choreography is
suppressed: the provider door stays live on the fresh claim generation
for the whole run and the driver parks at wait-for-VFS_UP.

On the reply-bound door wire (28.x): every request is a deadline-armed
`SYS_CALL` whose single-word reply is the op's answer; a `D3_OP_CHUNK`
reply arms the per-word `D3_OP_NEXT` pull; `D3_OP_HELLO` deposits
`DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT`@99; `D3_OP_STORE_CHUNK` replies
`D3_OP_ACK` (the requester ignores it — P29-R4; the F-28-1 divergence is
absent on this tree). `fresh_provider: true` is honest — door_probe no
longer HELLOs (28.8 F-6), so `no-hello` runs live.

The wrapper extracts the `[BLK-CONF]` output to `blk-conf-table.txt` and
diffs it against `expected/native-tcg.txt` (pinned fresh on this tree).

The fixed case order is (v1's 10 rows are pinned verbatim; 30.5's
v2 rows append — P30-R7 strictly additive):

1. `no-hello`
2. `hello`
3. `load-single-sector`
4. `load-max-range`
5. `load-zero-count`
6. `load-oversized`
7. `store-readback`
8. `store-chunk-oversized`
9. `unknown-op`
10. `device-io`
11. `load-content-pinned`
12. `reconnect-re-hello`
13. `foreign-tid-hello`
14. `adv-next-idle`
15. `adv-ops-after-terminal`
16. `adv-hello-malformed`
17. `adv-interleave-restages`
18. `torn-store-partial`
19. `torn-store-commit-rejected`
20. `torn-store-failed-chunk`
21. `device-err-recovery`

Execution order differs from row order on two points: the five
NEXT-probe legs (12–16) run before the legs that leave a pull armed
(the provider's pull cursor survives interleaved ops — contract
silence, see Findings), and the two device-fault legs (`device-io`,
`device-err-recovery`) run last — a real device error can poison
provider state, so nothing after them can be smeared.

### v2 hardening (30.5 — P30-R7)

The added legs close four v1 gaps:

- **Content beyond the v1 prefix.** 29.7b pins the LBA-0 superblock
  header on TCG; `load-content-pinned` extends that to more LBAs and
  more bytes — multisector.bin's body, the immutable file marker, and
  the zero-fill region — each byte-exact vs `build_d1_disk.py`. On the
  host leg the pins are whole sectors (the drain is cheap); on TCG
  they are 96 B / 48 B leading prefixes — a full-sector drain costs
  ~68 door calls and the carrier's ai_daemon residual fires near
  cs≈10000, so the prefix shape is what fits the run budget.
- **Session epoch.** `reconnect-re-hello` re-HELLOs on the same door
  (the wire has no close op — see Findings) and probes service;
  `foreign-tid-hello` sends a HELLO from a real second thread and
  pins the typed `busy` ERR plus bound-session survival.
- **Adversarial client legs.** `adv-next-idle` (NEXT with no armed
  stream → DONE, twice), `adv-ops-after-terminal` (a foreign-family
  op after terminal words → ERR, session still serves),
  `adv-hello-malformed` (payload-bearing HELLO — the observed ACK is
  pinned; the `StrictHello` loopback mutation proves the leg would
  fail under the strict reading), `adv-interleave-restages` (a
  mid-store LOAD restages the single shared stage — the commit then
  lands the *loaded* bytes, not the store prefix).
- **Torn-STORE.** `torn-store-partial` (one STORE_CHUNK then commit →
  [fill;48] ++ staged tail lands verbatim — partial-store visibility
  pinned to the contract's literal "commit whatever is staged"
  shape), `torn-store-commit-rejected` (oversized commit → ERR, stage
  survives, a valid commit elsewhere still lands it),
  `torn-store-failed-chunk` (mid-stream STORE_CHUNK → ERR, commit
  still lands the staged prefix), `device-err-recovery` (OOB
  STORE_RANGE → ERR, then a bounded single-probe LOAD checks the
  provider keeps serving).


### Observability (29.7b — 29-rev F-29-02)

Each transport declares which sub-assertions are observable on it
(`D3Link::observability`). On the reply-bound door wire
(`Observability::DOOR_WIRE`) the cells the client synthesizes —
chunk offsets, padding acceptance, the terminator's payload echo,
and post-terminal quiet — are unobservable and are reported on the
verdict line as `n/a-wire:<cells>` instead of asserting vacuously.
Where the wire can observe — the pulled payload — the cases check it:
`check_load_content` verifies the D1 image's deterministic LBA-0
header prefix plus a non-zero body on TCG, and every byte against
the loopback image on host. The door-wire-shaped host simulation
(`DoorWireSim` in `conformance/blk/src/tests.rs`) reproduces the
frame-pull shape and pins the same `n/a-wire` cells the TCG table
carries.

## Findings

- **F-30-05-1 — a device error leaves no recoverable read path, and
  the failure mode is nondeterministic.** On TCG,
  `device-err-recovery`'s bounded recovery LOAD after the OOB
  STORE_RANGE ERR observes either of two modes run to run: the probe
  lapses unanswered (provider wedged — consistent with the latent
  `used_idx` desync: the virtqueue error return path does not advance
  `used_idx` though the device already published the entry), or the
  provider stays alive and replies a typed `device-io` ERR to a
  *valid* LBA-0 load (device fault is sticky — every subsequent
  device request fails the same way). Both modes pin the same row,
  `FAIL: recovery load not served` — the contract guarantees no
  post-error read recovery and the merged tree provides none, the
  loopback model's eager answer aside (the host leg stays green; the
  divergence is real, not an artifact). Not fixed here —
  `crates/virtio-blk-driver` is outside this lane's ownership; named
  for the architect.
- **F-30-05-2 — pull-cursor lifetime is unspecified.**
  `d3_contract.rs` arms the NEXT pull on CHUNK and ends it on DONE
  but never says when the cursor lapses; the merged provider resets
  `STREAM_OFF`/`STREAM_LEN` only on a successful LOAD_RANGE, so an
  abandoned stream stays armed across unrelated ops until the next
  load. The v2 legs pin that reset — every arm-leaving leg is
  followed by another LOAD.
- **F-30-05-3 — LBA5 (scratch.bin) is unpinnable on TCG.** The
  provider's own svc write leg rewrites it to
  "VERIDIAN-P27-SVC-WRITE" before the client runs; `D1_PINS`
  excludes it by design (the loopback model has no such leg, so the
  host pins stay whole-sector).
- **F-30-05-4 — no close op.** The contract defines no session-close
  primitive: "close → re-HELLO" reduces to same-sender idempotent
  re-HELLO. Epoch teardown per se is untestable at the wire level.
- **F-30-05-5 — loopback stage-source blindness.** The loopback
  `image_byte` has period 256, so staging the wrong LBA is invisible
  on host — the first TCG run caught exactly that (the torn legs
  staged from a scratch sector an earlier leg had committed over).
  Recorded so the next lane knows host-only iteration is not
  sufficient for stage-dependent cases.

The preexisting roadmap-branch findings (F-28-1 store-ack divergence,
F-28-2 agent-band spawn overflow) do not apply to the merged
domain-spawn path: the provider ACKs per the contract, and the
claims-free spec spawns the client off the agent index band entirely.

## BLK-CONF v3 — scoped at 31.6, ordered after ratification

The v1.1 amendment (A-31-BLK — the `shared/src/d3_contract.rs` module
doc, PROPOSED at 31.6 and architect-ratified at merge) appends
`D3_OP_CLOSE`, makes the pull-cursor lifetime normative, and names the
device fault per-op rather than session-poisoning. The suite's additive
pattern (P30-R7) carries: v3 rows append after the 21, no v1/v2 row is
re-speced, and `expected/` gains the new lines only when they actually
run — the rows below are a scope draft until the merged provider
implements the op (they ride 31.7's TCG evidence, per the plan's
ordering).

Draft row list (the v3 author refines against the ratified text):

22. `close-epoch-teardown` — on the bound session `D3_OP_CLOSE` →
    `D3_OP_ACK`; a post-close op (the NEXT probe) answers the typed
    `no-hello` `D3_OP_ERR` — the epoch is dead.
23. `close-idempotent` — CLOSE with no open epoch → `D3_OP_ACK` (the
    post-state already holds; resend-safe teardown). On a fresh
    provider the leg doubles as close-before-HELLO.
24. `close-lapses-armed-pull` — arm a pull (partially drained LOAD),
    CLOSE → ACK, re-HELLO → ACK, NEXT → `D3_OP_DONE`: no stale stream
    words cross the epoch boundary.
25. `close-clears-tid-binding` — after CLOSE, a foreign-tid HELLO ACKs
    (the binding is cleared, not just the open flag) and the old
    sender's ops take `no-hello`.
26. `foreign-tid-close-busy` — a foreign-tid CLOSE on an open epoch →
    `D3_OP_ERR` (`busy`); the bound session keeps serving.
27. `non-next-op-lapses-pull` — arm a pull, issue a valid non-NEXT op
    (`STORE_CHUNK`, or a same-sender re-HELLO), then NEXT →
    `D3_OP_DONE`. The interleave lapse is contract now, not provider
    accident — this row FAILS against the un-corrected provider, which
    is exactly why v3 is ordered after ratification + 31.7.
28. `err-reply-lapses-pull` — arm a pull, an oversized `LOAD_RANGE` →
    `D3_OP_ERR`, then NEXT → `D3_OP_DONE`.

Companion changes at v3 time (31.7's file ownership): the loopback
model gains `D3_OP_CLOSE` plus the lapse discipline so host and TCG
run the same table; `device-err-recovery` (row 21) re-pins its verdict
from the recorded `FAIL: recovery load not served` to the corrected
observed verdict under the per-op fault semantics — the pinned-FAIL
record stays in the log history; and F-30-05-5's wider `image_byte`
alphabet lands with the loopback extension (a period > 256 generator
covers the stage-source bug class TCG caught).
