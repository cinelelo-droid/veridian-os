# Lane-05 r3 — GCP guest-channel boot evidence

## WSL2-KVM SVM Linux smoke — `wsl2-kvm-gcp-agent2.serial.txt` (READY)

- Same host/features as the r3 run below; guest `/init` is now the
  freestanding GCP agent (`kernel/payloads/linux/agent/vgcp_agent.c`,
  mode `noexec`).
- Result: **`state=Ready negotiated=0x1` — full HELLO round trip live.**

```
[SVM][GCP]  armed at init: HELLO 120B queued for guest RX        (L2605)
[SVM][UART] VeridianOS Linux guest init reached                  (L2628)
[SVM][UART] [GCP] agent up mode=noexec                           (L2630)
[SVM][UART] [GCP] supervisor HELLO: role=1 epoch=1
            features=0x1 max_msg=8192                            (L2636)
[SVM][UART] [GCP] guest HELLO sent: features=0x1 epoch=1         (L2743)
[SVM][UART] [GCP] EXEC_COMMAND sent: req=0x1eafc001
            token=0xa1e70001 bytes=104                           (L2831)
[SVM][UART] [GCP] no response frame (silent refusal /
            feature off)                                       (L3960)
[SVM][UART] lane04 deep-init sequence complete                   (L3962)
[SVM][GCP]  channel: state=Ready negotiated=0x1 frames=2
            hello_rx=1 commits=1 neg_err=0 stream_rej=0
            unsup=1 exec(disp=0 obs=0 err=0)
            tx(q=120 pop=120 drop=0) rx_bytes=13228              (L4971)
[HYP-LINUX] smoke complete: result=UserspaceReached
            userspace=true payload_done=true panic=false         (L4973)
```

What it proves live:

1. The agent decoded the supervisor HELLO (role=1, epoch=1,
   features=0x1=bidirectional_requests, max_msg=8192) — i.e. the guest
   tty received the 120 queued bytes intact through the emulated 16550.
2. The guest HELLO drove `HelloSent -> CapsExchanged -> Ready` on the
   host (`hello_rx=1 commits=1 negotiated=0x1`).
3. `frames=2`: the decoder also parsed our EXEC_COMMAND; on a
   `gcp-exec`-off host it is refused as unsupported (`unsup=1`), which
   is the documented noexec probe behavior — no error, no refusal
   counters, session stays `Ready`.
4. `payload_done=true` on the shared marker; the run stopped on the
   short drain bound.

### Bug found by this run, and the fix

The first agented boot (`wsl2-kvm-gcp-agent.serial.txt`) panicked:

```
traps: init[1] general protection fault ip:401446 ... in init[401000+1000]
Kernel panic - not syncing: Attempted to kill init! exitcode=0x0b
```

`ip:401446` was `movaps %xmm0,0x40(%rsp)` inside `_start`. GCC compiles
`_start` as an ordinary function assuming the post-`call` ABI
(`rsp == 8 mod 16` at entry), but the kernel enters an ELF entry point
with `rsp == 0 mod 16` — leaving every aligned SSE spill off by 8.
Fixed with a naked asm `_start` stub (`and $-16,%rsp; xor %ebp,%ebp;
call run`) in `vgcp_agent.c`; disassembly verified
(`and $0xfffffffffffffff0,%rsp` at `0x401000`).

Also observed in that log: `/dev/console`=ttyS0 is open for init with
the default n_tty `ECHO|ECHOCTL`, so the host's HELLO bytes were echoed
back in caret notation (`VGCP^A^@...` = host role=1 frame) — pure noise
to the decoder (`frames=0`, no rejects). Once the agent applies raw
termios the channel is clean; pre-raw echo bytes are tolerated by the
host resync.

Post-smoke note: after the GCP session completed, the L2 VeridianOS
host itself later panicked on an unrelated L13-7 scheduler assertion
(`kernel/src/sched/scheduler.rs:4041` corrupt resume frame) while
bringing up its own userspace — outside the GCP lane and after all
evidence lines above were emitted.

## WSL2-KVM SVM Linux smoke — `wsl2-kvm-gcp-channel.serial.txt` (r3, no agent)

- Host: Windows 11, AMD Ryzen 5 7500F (SVM). QEMU inside WSL2 Ubuntu
  (`/dev/kvm`, `kvm_amd nested=1`, guest flags `svm npt nrip_save`).
- Command: `tools/run-qemu-wsl2-kvm.sh --timeout 300 --memory 256 --log
  kernel/logs/lane05/wsl2-kvm-gcp-channel.serial.txt`
- Kernel features: `hypervisor-linux-smoke,guest-control,
  linux-guest-embedded-payload,linux-guest-96m` (release build;
  `gcp-exec` deliberately OFF — extension feature stays default-off).
- Result: `InitReached` — Linux guest booted to `/init` in 39994 VM-exits.

### What the log proves live (serial lines 2607-2614)

```
[SVM][LINUX] /init marker reached via UART
[SVM][GCP] armed at init: HELLO 120B queued for guest RX
[SVM][GCP] inject COM1 RX irq4 vector=0x34
[SVM][GCP] channel: state=HelloSent negotiated=0x0 frames=0 hello_rx=0
  commits=0 neg_err=0 last_neg_err=None ... tx(q=120 pop=120 drop=0)
  rx_bytes=12557
```

1. `GuestChannel::arm` ran at the `/init` UART marker — the supervisor
   HELLO (`Init -> HelloSent`) was serialized into the channel TX queue.
2. The guest's real 16550 driver consumed the frame: `tx_popped=120`
   (all 120 HELLO bytes drained via RBR reads), with `LSR.DR`/`IIR.RDAI`
   reflecting occupancy and a level-triggered IRQ4 injected once
   (vector 0x34, guest IER.RDAI + PIC1 line 4 + IF gating all held).
3. `rx_bytes=12557`: every guest->host byte (printk text) passed
   `feed_rx`; `frames=0`/`hello_rx=0` shows the resyncing decoder never
   mistook console noise for a VGCP frame.
4. Terminal state `HelloSent` is correct: the initramfs `/init` prints
   the marker and exits — no guest-side GCP agent exists to answer the
   HELLO. The run stops `init_exit_count + 1000` exits later
   (svm.rs post-init budget), far short of the 60000-tick
   `GCP_HELLO_TIMEOUT_TICKS` deadline, so `Timeout -> Failed` was not
   reached in-guest; that edge is covered deterministically by host
   tests (`channel_deadline_timeout_fails_closed`,
   `channel_exec_after_failed_session_is_refused`).

### What is NOT proven live (honest limits)

- `CapsExchanged -> Ready` commit and post-Ready exec admission need a
  peer that speaks GCP inside the guest; none exists in
  `kernel/payloads/linux/initramfs.cpio` (single static `/init` that
  only prints the marker). Negotiation progression is proven by the 18
  host channel tests, not by this boot.
- Windows QEMU TCG cannot run this path at all: see
  `tcg-nrips-gate.serial.txt` — TCG exposes SVM+NP but not NRIPS
  (CPUID 0x8000000A edx=0x10010001), the kernel fails closed with
  `SvmError(MissingCapability("nrips"))` before VMRUN, matching
  run-qemu.ps1's hard refusal of the TCG fallback. WHPX also fails on
  this box (OVMF MMIO emulation error). WSL2-KVM is the only working
  nested-SVM route here.

## Host gate — negotiation edge coverage (r01a-host)

The live agent speaks one correct HELLO; the edges a hostile, buggy, or
late peer can put on the same wire are covered host-side in
`gcp_channel_tests.rs` ("Negotiation edges over transport bytes"), all
driven through `feed_rx`/`tick`/`arm` exactly as the SVM COM1 binding
calls them. New coverage:

- `channel_rearm_requeues_identical_hello_for_retry` — **retry**: a
  second `arm()` while `HelloSent` re-queues a byte-identical HELLO and
  leaves the committed deadline unmoved (it bounds the window, not one
  emit); the peer HELLO still commits `Ready`.
- `channel_peer_claiming_supervisor_role_fails_closed` — peer HELLO
  claiming the supervisor role on the wire → `Failed`,
  `last_negotiation_error = InvalidRole` (the value the
  `[SVM][GCP] channel:` marker prints), and the session cannot be
  resurrected by a later well-formed HELLO.
- `channel_stale_epoch_peer_hello_fails_closed` /
  `channel_future_epoch_peer_hello_fails_closed` — wire-driven epoch
  contradictions → `Failed` with `StaleEpoch`/`FutureEpoch` retained.
- `channel_tick_regression_is_counted_and_survivable` — logical-clock
  regression (the SVM binding feeds exit counts as ticks) is counted
  with `TickWentBackwards` retained, not fatal; session completes.
- `channel_disjoint_version_offers_still_commit_features` — **version
  mismatch layering**: peers with disjoint minor ranges, a floor above
  our ceiling, or a disjoint major still reach `Ready` at this seam —
  it commits *capability bits* only. Each pairing is cross-checked
  against `select_version` (the exact function
  `Handshake::begin_negotiation` calls at state.rs:7427), which returns
  `NoCommonVersion`/`MinimumNotMet` — so no operational session can ever
  bind to a feature set the two sides cannot speak.
- `channel_hello_with_wrong_flags_is_stream_noise` — a HELLO without
  exactly `EVENT` flags fails `validate_message_flags` at
  `Frame::decode`: `stream_rejected`, zero frames, zero negotiation
  errors; a clean HELLO still negotiates.
- `channel_two_frames_in_one_feed_are_both_consumed` — HELLO+Heartbeat
  back-to-back in one `feed_rx` are both consumed by the poll loop.

Reproduce (r01a-host mounts production `guest_control/{wire,state,
adapter,channel,exec}.rs` by path):

```
cd <neutral dir>   # NOT inside the worktree — see note below
RUST_MIN_STACK=16777216 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml gcp_channel_tests::
#   default (gcp-exec OFF):  33 passed — r01a-host-gcp-channel-default.txt
RUST_MIN_STACK=16777216 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml \
    --features gcp-exec gcp_channel_tests::
#   gcp-exec ON:             43 passed — r01a-host-gcp-channel-exec.txt
#   full crate, both states: 1672 / 1703 passed, 0 failed
```

Gate quirk (pinned in the evidence file headers): running cargo with a
cwd inside the worktree picks up the repo-root `.cargo/config.toml`
`build-std` stanza, which injects a second `core` into the host build
(`error[E0152]: duplicate lang item 'sized'`). The harness isolates its
*workspace* via `[workspace]` in its own Cargo.toml, but `.cargo/config`
discovery is cwd-relative — so the gate must run from a neutral dir.

## Host gate — data-plane boundary post-`Ready` (r01a-host)

The negotiated session advertises `FEATURE_BIDIRECTIONAL_REQUESTS` (and
`FEATURE_GUEST_EXEC` under `gcp-exec`), so the next question is what a
`Ready` channel can *do* with a data frame. The precise answer — this is
a documented gap, pinned rather than papered over:

**No data plane is bound to the channel seam.** `channel.rs::route_frame`
maps every non-HELLO ratified frame through `classify_inbound` into the
`registry_requests`/`registry_responses`/`registry_events` audit
counters and stops. What does not exist at this seam:

- **No admission verdicts** — `InboundRequestLedger`
  (state.rs:1798, `admit_request` at 2268), `OutboundRequestTracker`
  (state.rs:840, `apply_response` at 1556), and the telemetry monitor
  own `DuplicateRequest`/`OrphanResponse`/`FeatureNotNegotiated`/
  `WrongDirection`/`InvalidEpoch`/sequencing verdicts; none is bound.
- **No payload-schema consumer for ratified kinds** — VGCP v1 carries
  no frame CRC; `Frame::decode` is structural only (header lengths,
  flag rules, reserved-zero fields). Payload decode is the consumer's
  job, and no consumer is bound. A bit-flipped payload that is
  schema-invalid for any real consumer is still a counted frame.
- **No host→guest data emit** — `GuestChannel`'s public surface is
  `arm`/`feed_rx`/`tick`/`pop_tx`/`fail`/`clear_tx`; TX carries HELLOs,
  exec refusals, and (under `gcp-exec`) exec stub results only. There
  is no request/response send API to round-trip against.
- **No request→response round trip for ratified kinds** — the only
  seam that turns an inbound request into an outbound frame is the
  `gcp-exec` ENOSYS stub (`EXEC_COMMAND` → `ExecResultPayload::
  not_implemented`), already pinned by
  `channel_post_ready_exec_admitted_and_stub_answers` and extended here
  for ordering/duplicates.

New coverage, all driven through `feed_rx`/`tick`/`arm` over transport
bytes (frames built by the production `encode_request_frame` /
`encode_response_frame` / `encode_event_frame` with real schema-encoded
payloads — `UnregisterServicePayload`, `ShutdownGuestResponsePayload`,
`HeartbeatPayload`, `ShutdownGuestPayload`):

- `channel_post_ready_frames_are_classified_and_accounted` — a
  direction-correct `UNREGISTER_SERVICE` request, a `SHUTDOWN_GUEST`
  response, and a `HEARTBEAT` event post-`Ready` each land in the right
  audit counter (cross-checked against `classify_inbound` on the same
  wire bytes); TX still holds only the HELLO — nothing is admitted,
  answered, or consumed.
- `channel_classification_is_structural_not_semantic` — feature
  dependencies are not gated here: `UNREGISTER_SERVICE` counts on a
  session that never negotiated `service_registry`, and a frame stamped
  on a foreign epoch counts too (both are ledger verdicts).
- `channel_corrupt_frame_is_stream_rejected_and_session_survives` —
  reserved-field and `total_len`-mismatch tampering → `stream_rejected`,
  `frames` untouched, `Ready` survives, a clean frame still classifies.
- `channel_oversized_and_giant_declared_lengths_are_skipped` —
  `total_len` 9000 (> `CHANNEL_RX_CAPACITY`, < `MAX_MESSAGE_LEN`) is
  skipped as `oversized`; `total_len` 200000 (> `MAX_MESSAGE_LEN`) is
  insane → resync only. Neither reaches `Frame::decode`.
- `channel_duplicate_and_out_of_order_ids_are_counted_not_admitted` —
  byte-identical request retransmission counts twice; an orphan
  `RESPONSE|ACK` counts once; reordered heartbeat sequences count
  twice. Dedup/orphan/ordering are the unbound ledger's verdicts.
- `channel_registry_payload_content_is_not_validated_at_this_seam` —
  **the "CRC" gap, pinned honestly**: zeroing the registration key
  inside the payload (schema-invalid: `UnregisterServicePayload::decode`
  → `InvalidRegistrationKey`) still yields a counted frame. There is no
  CRC to catch it; payload verdicts belong to the unbound consumer.
- `channel_ready_session_ignores_negotiation_deadline` — ticks far past
  the armed deadline are inert post-`Ready` (the deadline bounds the
  HELLO window only; session lifetime is the transport's).
- `channel_shutdown_request_does_not_close_the_channel` — a
  `SHUTDOWN_GUEST` *request* on the wire (even direction-backwards)
  cannot tear the channel down; only `fail()` can, and no answer is
  fabricated.
- `channel_frames_after_fail_are_counted_never_admitted` — post-
  `fail()` frames are still decoded and counted (audit records what
  the wire did) but nothing can admit them; HELLO/arm are refused and
  the machine stays `Failed`.
- `channel_pre_ready_request_is_classified_never_admitted` — the
  requested "pre-negotiation data frame" case, pinned at the seam's
  actual boundary: a request in `Init` or `HelloSent` is decoded and
  counted but **cannot be admitted** (nothing here admits anything) —
  it neither advances nor poisons the negotiation, which then commits
  `Ready` normally. The sequencing verdict belongs to the Handshake/
  ledger seam. For extension kinds the pre-`Ready` refusal IS
  implemented: `channel_pre_ready_exec_request_gets_invalid_state_on_wire`
  and `channel_exec_before_any_hello_is_refused` put `INVALID_STATE` on
  the wire.
- `channel_exec_round_trips_answer_in_request_order` (`gcp-exec`) —
  the seam's one real request/response path: two `EXEC_COMMAND`s queue
  two ENOSYS results on TX in request order, request ids echoed.
- `channel_exec_duplicate_request_id_is_answered_again` (`gcp-exec`) —
  byte-identical retransmission is answered again: the stub does no
  `DuplicateRequest` dedup (the ledger's verdict, unbound).
- `channel_exec_payload_corruption_is_an_exec_error` (`gcp-exec`) —
  contrast with ratified kinds: extension classification DOES decode
  payloads — a zeroed `exec_token` is `exec_errors`, never dispatched.
- `channel_registry_frame_on_exec_session_still_classifies`
  (`gcp-exec`) — ratified kinds still classify normally on an
  exec-negotiated session; the surfaces coexist.

Test counts: 33 passed (default) / 43 passed (`gcp-exec`); full crate
1672 / 1703, 0 failed both ways. One unrelated flake observed:
`sec13_virtio_owner::tests::dead_owner_presweep_latch_still_refuses_
until_swept` failed once under parallel load (the cross-module shared-
statics race class documented in `lib.rs::test_sync`), passes in
isolation and on re-run — no channel test touches shared statics.
