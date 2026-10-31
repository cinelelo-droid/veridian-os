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
#   default (gcp-exec OFF):  36 passed — r01a-host-gcp-channel-default.txt
RUST_MIN_STACK=16777216 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml \
    --features gcp-exec gcp_channel_tests::
#   gcp-exec ON:             46 passed — r01a-host-gcp-channel-exec.txt
#   full crate, both states: 1675 / 1706 passed, 0 failed
```

Gate quirk (pinned in the evidence file headers): running cargo with a
cwd inside the worktree picks up the repo-root `.cargo/config.toml`
`build-std` stanza, which injects a second `core` into the host build
(`error[E0152]: duplicate lang item 'sized'`). The harness isolates its
*workspace* via `[workspace]` in its own Cargo.toml, but `.cargo/config`
discovery is cwd-relative — so the gate must run from a neutral dir.

## Host gate — admission binding post-`Ready` (r01a-host)

The boundary audit above (committed `fca94ef`) proved the gap:
`route_frame` classified ratified frames into counters but nothing
*admitted* them. This lane bound that seam: after the capability
`Ready` commit, every classified frame now meets the real machines.

**The binding (channel.rs `Admission`):** one GCP-2 `Handshake`
carried to `Operational` alongside the adapter `Negotiation` — the
same two HELLOs feed both (`arm` → `transport_ready` +
`local_hello_to_send`; accepted peer HELLO → `receive_hello`; the
`Ready` commit → `begin_negotiation(VERSION_SELECT_ID)` +
`confirm_negotiation`, which runs the *exact* `select_version`
computation a wire `NEGOTIATE_VERSION` exchange would commit —
derived, not exchanged, since HELLOs already carry the version
ranges and feature words). `bind` then starts
`InboundRequestLedger`, `OutboundRequestTracker`, and
`TelemetryMonitor` on the resulting operational binding
(`start_initial_epoch` × 3). `feed_rx` routes classified frames:
requests → `inbound.admit_request`, responses →
`outbound.apply_response`, events → `telemetry.accept_*` (payloads
decoded at the boundary: `HeartbeatPayload`/`HealthPayload`/
`CrashReport`). `tick` feeds the monitor's liveness clock; `fail()`
runs `handshake.disconnect` + `on_disconnect` on all three machines.

**Fail-closed surface:** any session that cannot produce the
selection — a guest-local role (the guest-side `NEGOTIATE_VERSION`
receive path is deliberately not wired here) or disjoint version
offers — leaves `bound=false` and every classified frame is refused
`AdmissionError::Inactive`. Pre-`Ready` frames and post-`fail()`
frames get the same verdict. Refusals are silent on the wire; the
reason is retained in `stats.last_admission_error`, matching the
negotiation seam's `last_negotiation_error` discipline.

**What changed vs the pinned unbound baseline:**

- Classification counters (`registry_requests`/`registry_responses`/
  `registry_events`) are **kept verbatim as the audit trail** — every
  structurally-classified frame still counts; the verdict underneath
  is new (`admitted_*`, `duplicate_*`, `stale_events`,
  `admission_refused` + `last_admission_error`).
- Duplicate request ids are **refused, not silently recounted**:
  byte-identical retransmission → `DuplicateIdentical` (counted,
  retained response replayed on TX when one exists); same id,
  different content → `RequestConflict` refused.
- Orphan responses are **refused** — a response whose id
  `send_request` never allocated has no retained record, so it is
  `OrphanResponse` (the emit seam below now produces real records;
  the orphan verdict still owns every unregistered id).
- Feature/direction/epoch/version gates are **real**: unnegotiated
  kind → `FeatureNotNegotiated`; supervisor→guest kind arriving
  guest→supervisor → `WrongDirection`; foreign epoch → `InvalidEpoch`;
  version ≠ selected → `InvalidHeader` (requests) /
  `TelemetryError::InvalidVersion` (events); schema-corrupt payload →
  `InvalidPayload(InvalidRegistrationKey)` — the "no CRC" gap now has
  a verdict owner.
- Telemetry sequencing is **the monitor's**: lower-than-floor →
  `Stale` (safely ignored, not a refusal), identical seq+content →
  `DuplicateIdentical`, same seq different content →
  `ConflictingDuplicate` refused.
- First ratified **request→response round trip**: `CANCEL_REQUEST`
  against a parked record yields a ledger-produced
  `CancelResponsePayload{result: Accepted}` on TX at the selected
  version — and a byte-identical cancel retransmission replays the
  retained response (idempotent delivery). This is the only new
  byte-producing path; refusals fabricate nothing.

**Still absent (honest limits):** admitted requests park in the
ledger (`Validated`) with no operation dispatcher above them —
admission is not execution; a guest-local channel can never bind
(`NEGOTIATE_VERSION` receive is not wired — the SVM channel is
always supervisor-local); `NegotiateVersion`, `ResetEpoch` and
`ReportHealth`/`ReportCrash` have no inbound channel tests yet
(they route through the same `admit_*` paths); `send_request`
accepts only schema-encoded ratified kinds — extension-frame emits
are out of scope at this seam.

**Tests flipped** (pin the new verdicts, audit counters unchanged):

- `channel_classification_is_structural_not_semantic` →
  `channel_classification_is_structural_but_admission_is_semantic` —
  `FeatureNotNegotiated`, `InvalidEpoch`, `WrongDirection` now
  asserted with counter parity + a feature-negotiated twin admitted.
- `channel_duplicate_and_out_of_order_ids_are_counted_not_admitted` →
  `channel_duplicate_orphan_and_stale_frames_meet_their_verdicts` —
  `DuplicateIdentical`, `RequestConflict`, `OrphanResponse`, `Stale`,
  `DuplicateIdentical`-heartbeat all asserted.
- `channel_registry_payload_content_is_not_validated_at_this_seam` →
  `channel_registry_payload_schema_is_an_admission_verdict` —
  zeroed-key payload → `InvalidPayload(InvalidRegistrationKey)`.
- `channel_shutdown_request_does_not_close_the_channel` →
  `channel_shutdown_request_is_refused_and_never_closes_the_channel`
  — `WrongDirection` retained; channel stays `Ready`.
- `channel_frames_after_fail_are_counted_never_admitted` →
  `channel_frames_after_fail_are_counted_and_refused_inactive` —
  post-`fail()` frames refused `Inactive`, handshake `Reconnecting`.
- `channel_pre_ready_request_is_classified_never_admitted` →
  `channel_pre_ready_request_is_classified_and_refused_inactive` —
  `Init`/`HelloSent` frames refused `Inactive`; `Ready` then binds.
- `channel_heartbeat_is_classified_not_negotiated` →
  `channel_heartbeat_is_admitted_by_the_monitor` — V10-stamped
  heartbeat → `Telemetry(InvalidVersion)`; V11 → admitted.
- `channel_post_ready_frames_are_classified_and_accounted`,
  `channel_two_frames_in_one_feed_are_both_consumed`,
  `channel_hello_exchange_over_byte_stream`,
  `channel_disjoint_version_offers_still_commit_features`,
  `channel_fail_closes_ready_session_retroactively`,
  `channel_corrupt_frame_is_stream_rejected_and_session_survives`,
  `channel_peer_claiming_supervisor_role_fails_closed` — kept their
  audit assertions, extended with `admission_bound()` /
  `handshake().state()` / verdict asserts (disjoint versions: `Ready`
  commits, `bound` stays false → `Inactive` — the fail-closed pin).

**Tests added:**

- `channel_cancel_request_gets_a_ledger_response_on_the_wire` —
  full ledger round trip: cancel → `Accepted` response on TX at
  selected version; identical retransmit replays it.
- `channel_telemetry_conflicting_duplicate_is_refused` — same seq,
  different content → `ConflictingDuplicate`.
- `channel_guest_side_role_stays_unbound_and_refuses` — guest-local
  `Ready` session cannot self-select → every frame `Inactive`.

**Tests kept verbatim** (the classify/stream seam is unchanged):
`channel_oversized_and_giant_declared_lengths_are_skipped`,
`channel_corrupt_frame_is_stream_rejected_and_session_survives`,
`channel_hello_with_wrong_flags_is_stream_noise`,
`channel_exec_frame_is_unknown_kind_without_feature`,
`channel_guest_exec_bit_is_unknown_without_feature`, all
negotiation-edge tests (`StaleEpoch`/`FutureEpoch`/`InvalidRole`/
`ConflictingHello`/`Timeout`/`TickWentBackwards`/rearm/duplicate-
hello), TX queue tests, and every `gcp-exec` dispatch test —
extension classification/dispatch is untouched by the binding.

Test counts: **36 passed (default) / 46 passed (`gcp-exec`)**; full
crate **1675 / 1706, 0 failed** both ways (one unrelated flake:
`sec13_virtio_owner::destroy_cspace_handle_drain_point_sweeps_
dead_owner` failed once under parallel load, passes in isolation and
on re-run — the shared-statics race class documented in
`lib.rs::test_sync`; no channel test touches shared statics).

## Host gate — host→guest emit seam (`send_request`)

The admission binding above left the outbound tracker with no way to
hold records — every response was `OrphanResponse` by construction.
This round added the emit half: `GuestChannel::send_request(kind,
payload, deadline)` prepares a retained `OutboundRequest` through the
tracker's new generic entry (`prepare_request` → the same
`prepare_record` checks the typed `prepare_*` paths run: direction,
feature gating, kind, payload schema, deadline sanity), serializes it
with the production `encode_request` at the session's selected
version, queues the frame on TX, and drives the record
`Prepared → SendAttempted → SendAccepted → Pending` — the exact
adapter send contract `phase5-gcp-adapter` models (the complete
enqueue IS the send: attempted, accepted into the transport queue,
now awaiting the response). From there a peer response carrying the
returned request id meets the tracker's own verdicts:
`Accepted`/`DuplicateIdentical`/`LateResponse`, while an id never
sent stays `OrphanResponse`.

**Fail-closed details:**

- Pre-binding sends (pre-`Ready`, unbindable session, post-`fail()`)
  are refused `ChannelError::Admission(Inactive)` — nothing queued,
  nothing retained, `send_refused` counted, `last_admission_error`
  retains the reason exactly like an inbound refusal.
- Tracker verdicts pass through unchanged — `WrongDirection`,
  `FeatureNotNegotiated`, `InvalidPayload`, `InvalidDeadline`,
  `ResourceExhausted` — no parallel emit-side logic.
- A TX queue that cannot hold the whole frame truncates it; a
  fragment is wire garbage the peer resyncs past, so the record is
  terminalized `NotSent` and the send refused `TransportLost` — no
  live record may correlate a response to bytes never delivered.
- `tick` now also pumps `outbound.expire(now)` inside the bound
  guard: a sent request's deadline rides the same caller clock as the
  negotiation deadline — `Pending → OutcomeUnknown` (etc.) at the
  boundary, and a late answer is the tracker's `LateResponse`,
  recorded on the record, never reopening it.
- Response dispositions are counted distinctly now:
  `admitted_responses` (`Accepted` on a live record),
  `duplicate_responses` (`DuplicateIdentical` replay — idempotent),
  `late_responses` (first answer after a terminal-unknown outcome).
  `sent_requests`/`send_refused` audit the emit side.
- `send_request` syncs the tracker clock (`expire(last_tick)`) before
  preparing, so an already-elapsed deadline is refused
  `InvalidDeadline` at send time rather than expiring on the next
  pump.

**Tests added** (`gcp_channel_tests.rs` — "Host → guest emit seam"):

- `channel_send_request_emits_wire_frame_and_response_admits` — the
  first host-originated round trip: emitted frame decoded off TX
  (kind/id/epoch/flags/version/payload all asserted), record
  `Pending`, guest response → `Accepted` → `Completed(OK)`.
- `channel_response_for_never_sent_id_is_still_orphan` — adjacent id
  with a live outstanding record → `OrphanResponse`.
- `channel_send_request_before_ready_is_refused_inactive` —
  `Init`/`HelloSent`/post-`fail()` sends → `Inactive`; nothing queued
  or retained.
- `channel_send_request_passes_through_the_trackers_verdicts` —
  guest-originated kind → `WrongDirection`; short payload →
  `InvalidPayload`; TX untouched.
- `channel_send_duplicate_payloads_allocate_distinct_outstanding` —
  byte-identical sends → distinct live ids; out-of-order responses
  admit per id; replay → `DuplicateIdentical`; conflicting replay →
  `ConflictingResponse`.
- `channel_send_request_deadline_expires_on_tick` — `Pending` at
  t=59, `OutcomeUnknown` at t=60; late response → `LateResponse`
  recorded, not re-admitted; elapsed-deadline send →
  `InvalidDeadline` at send time.
- `channel_send_request_truncated_by_tx_queue_is_not_sent` — 100 B TX
  cap, full queue → `TransportLost`, record `NotSent`, response →
  `InvalidTransition` refused.

Test counts: **43 passed (default) / 53 passed (`gcp-exec`)**; full
crate **1682 / 1713, 0 failed** both ways (`phase5-gcp-adapter` 19/19
green — `prepare_request` is additive). Same unrelated flake class as
above (`r19_untyped_a3::dma_pinned_frame_pins_its_parent_untyped`
failed once under parallel load this round — passes in isolation and
on re-run; no channel test touches the untyped/DMA path).
