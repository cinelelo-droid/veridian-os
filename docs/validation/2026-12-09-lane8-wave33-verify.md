# Lane 8 wave-33 verification — WordFrameQueue mirror, TCB precedence recount, ACPI checksum spot recount, export mint recount, harness derivation recount

Base: 75d735801 (solo-integration tip, wave-33 integrated).
Branch: orch2/lane8-verify33. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1 to
5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. The WordFrameQueue mirror holds over
360 generated steps: refused sends queue nothing and move no
counter, WouldBlock leaves counters and output untouched, and
round_trip restores the prior depth. The TCB recount places
TCB, overflow, mapped, range, and clearing in that order and
finds report.tcbs untouched file-wide. The ACPI recount
derives adjusters 217, 77, and 100 from literal templates and
matches both builders byte for byte. The export recount holds
id 1 and mirrored counter 2 through cycles 0 to 3. The harness
recount derives 62 and the independent bash run prints 62
passed.

| Item | Verdict |
|---|---|
| (1) WordFrameQueue mirror | PASS, generated mirror holds every step; host exact-8 guard 1, guest range guard 2 |
| (2) TCB precedence recount | PASS, chain TCB, overflow, mapped, range, clearing; report.tcbs touches 0 |
| (3) ACPI checksum recount | PASS, derived 217, 77, 100 from literals; templates equal builders |
| (4) Export mint recount | PASS, id 1 and counter 2 stand through cycles 0 to 3 |
| (5) Harness derivation | PASS, independent run 62 passed; derivation 21 + 7 + 24 + 10 |

## (1) WordFrameQueue mirror — PASS

Recount in lane8_wave33_word_queue_pin over the production
WordFrameQueue in crates/veridian-vfs-core/src/wire_transport.rs,
driven against an independent deque model in the pin. Fixed
sweeps: send_words accepts only length 8 out of 0 to 10, and
send_frame accepts only length 64 out of 0, 1, 63, 64, 65,
128. Every refusal queues nothing and leaves both counters at
zero. An undersized recv buffer (63 bytes) refuses before
dequeue with depth and counters standing, and the queued
frame still lands on a later full-size recv. Recv on an empty
queue is WouldBlock three times over with output untouched.
Three distinct frames leave in FIFO order.

Round trips: from an empty queue a 4-frame buffer returns
byte-identical with depth restored and counters advanced by
four each side. With one frame already queued, a 3-frame
round trip restores depth to one but shifts the buffer by one
frame (the older frame dequeues first, the last own frame
stays queued), exactly as the send-all-then-recv-all body
order implies; the pin asserts that shift, not identity.
Partial buffers (1, 63, 65, 127 bytes) refuse before anything
is sent. The generated run drives 360 LCG steps mixing word
sends, frame sends, both recv forms, round trips, and partial
round trips; depth and both counters match the model after
every step, every class tallies nonzero, and the final drain
matches model order.

Guard census: the production region of wire_transport holds
the exact-8 guard (words length not equal to
WIRE_FRAME_WORDS) once, and the send_words definition once.
The guest runtime in init/src/runtime.rs holds the range
guard (empty or over 8 words) twice, once per send door
(send_words and send_words_with_caps), both returning
u64::MAX. The host guard is stricter by design: it also
refuses partial sends of lengths 1 to 7, because the frame
door only ever emits whole frames. The shared literal
WIRE_FRAME_WORDS = 8 censuses once in wire_codec.rs, tying
both guards to the same ceiling.

## (2) TCB precedence recount — PASS

Recount in lane8_wave33_tcb_precedence_pin by independent
first-occurrence search over the destroy_cspace window in
kernel/src/cap/space.rs. Counts in the window: TCB refusal
string twice, candidate overflow once, mapped refusal once,
range refusal twice (preflight plus Phase-3 defense),
candidate collection once, Phase-2 comment once, slot
clearing once, Ok return once. First indices chain strictly:
TCB preflight, collection, overflow, mapped refusal, range
preflight, Phase-2 clearing. The tasked chain TCB, overflow,
mapped, range, clearing holds, and the second TCB occurrence
sits after clearing (the post-clear recheck).

File-wide report.tcbs census: the string report.tcbs occurs
zero times in space.rs; the zero init (tcbs: 0) occurs once
file-wide and once in destroy; destroy never reads
space.tcbs; the field declaration pub tcbs occurs twice
file-wide (RegistryCounts snapshot and DestroyCspaceReport,
once each in its own decl window); the snapshot tally line
occurs once. Both TCB refusals precede the zero init, the
Phase-3 frees, and the Ok return, and the Phase-3 Tcb arm
only continues, counting and clearing nothing. So every Ok
return carries tcbs 0, matching the lane 3 accounting pin by
independent recount.

## (3) ACPI checksum spot recount — PASS

Recount in lane8_wave33_acpi_checksum_pin from literal byte
templates built in the pin, independent of the lane 4 mirror
values. Literals: RSDP signature and OEMID byte strings,
revision 2, the GPA chain from 0xE0000 by +48, +48, +224,
+64, +64, +72 (giving RSDT 0xE0030, FADT 0xE0060, MADT
0xE0140, XSDT 0xE0180, DSDT 0xE01C0, FACS 0xE0208), FADT
length 220, RSDP length 36, PM timer port 0xc100 + 8
(0xc108). Each production constant is asserted equal to its
literal, so drift in either direction fails.

Derived sums (wrapping, mod 256): the zeroed RSDP legacy
cover sums to 39, solving offset 8 to 217; with that solved,
the zeroed extended cover sums to 179, solving offset 0x20
to 77; the full 36 bytes and the first 20 bytes then each sum
to zero. The zeroed FADT cover solves to 124 (unpatched,
FIRMWARE_CTRL zero, DSDT stamp present); the FACS GPA bytes
08, 02, 0E, 00 sum to 24; patching them in without re-solving
breaks the sum by exactly 24; re-solving lands on 100 and the
patched sum to zero (equivalently 124 minus 24). Both solved
templates equal the production builder outputs byte for byte
(build_linux_guest_rsdp and build_linux_guest_fadt from the
mounted linux_boot module), with builder anchors 217, 77,
and 100 read back from the built bytes. Builder-body census:
each adjuster site once, each FADT stamp site once, both
stamps before the FADT solve, length literals once each.

## (4) Export mint recount — PASS

Real sessions in lane8_wave33_export_mint_pin through the
mounted vb_decide module. The mint counter has no public
accessor, so it is mirrored from the dispatch body rules and
asserted at every step beside the observable id and sub-state
literals. Entry: counter 1, held id 0, sub-state EMPTY; a
pre-export Attach refuses bad-state and mints nothing.
Cycle 0: Export mints id 1 and advances the counter to 2;
AttachAck, FuncReq 7, and Ping stand (acked, tagged, func
and ping outstanding); ExportAck and Export repeats leave
id 1, counter 2, and the full sub-state standing. Detach
clears both attach flags and forgets func and ping, leaving
exported, tagged, and id 1 standing at counter 2. Cycle 1:
Attach, standing ExportAck, AttachAck, fresh FuncReq 7, all
at id 1 and counter 2. Cycle 2: DetachAck, standing Export,
AttachAck first, same literals. Cycle 3: Detach, standing
ExportAck, AttachAck, same literals. Final: id 1, mirrored
counter 2, the counter having advanced exactly once, at the
cycle 0 mint. An ExportAck-alone session mints id 1 the same
way, and a fresh session re-arms at 1 and mints id 1 again.

Body-rule census in the production region: the counter name
occurs six times (field, init at 1, Ready re-arm at 1, and
three in the mint arm), and the mint arm is the sole writer
(guard on unexported, id assignment from the counter, then
the saturating advance, in that order). The detach arm names
the counter zero times and writes neither the id nor the
exported flag; it clears attached, then the ack, then forgets
the func table, then the ping, once each in that order.

## (5) Harness derivation recount — PASS

Independent run from the worktree root (bash
tools/test_first_boot_harness.sh) printed 62 OK lines, ending
with the summary "62 passed, 0 failed", exit 0. No real QEMU
is invoked by the fixture itself; the run is a host-side
script execution recorded as observed output.

Recount in lane8_wave33_harness_derivation_pin: 24 textual
ok sites (trimmed lines starting with ok and a quote). One
site is the rc-loop ok, one is the grid ok inside
check_backend, and one is the sidecar loop ok, leaving 21
single-run sites. The rc loop list parsed from the harness
text is 0, 1, 77, 124, 126, 127, 2: seven runs wired through
STUB_RUNNER_RC. The grid holds 24 check_backend call sites
feeding the one in-function ok site. The sidecar writer holds
10 append_sidecar cases feeding the one loop ok site.
Derivation: 21 + 7 + 24 + 10 = 62, matching the independent
run. Helper definitions (ok, bad, check_backend,
check_sidecar_case), the missing-runner guard, and the
summary line each census once.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave33

Result: 5 passed, 0 failed (2116 filtered out). The wider
lane8_ filter: 289 passed, 0 failed (1832 filtered out).
Harness spot-run: bash tools/test_first_boot_harness.sh
printed 62 passed, 0 failed, exit 0. QEMU absent: TESTED
only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave33_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave33-verify.md (this doc).
