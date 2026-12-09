# Lane 8 wave-38 verification — recv-all census, frame-count source, serial suite, vb_decide, data-leg

Base: b63778288 (dashboard wave-38 tip).
Branch: orch2/lane8-verify38. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1
to 5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. The shell reply door drains the
whole multi-frame reply before decoding once, taking its
frame count from word 5 of the first frame against the
offset 44 encode in encode_reply. The serial suite runs
45 tests live, the shared vb_decide source holds 132 test
attributes, and the data-leg guest shape refuses Write
while staging zero bytes for Read.

| Item | Verdict |
|---|---|
| (1) Recv-all census | PASS, recv_frame def 1 and shell SYS_RECV asm shape 1 in its window; frame loop 1 and cap guards 1 each; decode_reply call 1; ls order send, gate, Decoded, recv, decode check, print |
| (2) Frame-count source | PASS, word5 derivation 1 in try_recv vs word7 request derivation 1; offset 44 encode 1 in encode_reply and decode check 1 in decode_reply |
| (3) Serial suite | PASS, live run Ran 45 tests OK; textual def test_ census 45 |
| (4) vb_decide recount | PASS, source census 132 test attributes |
| (5) Data-leg | PASS, serve_frame_only test name 1; Write refuse arm 1 and Read zero-stage min 1 in serve_wire_request |

## (1) Recv-all census — PASS

Recount in lane8_wave38_recv_all_census_pin over
init/src/main.rs. The definition fn shell_vfs_recv_frame
censuses once and the name three times (definition plus
the first-frame and loop calls). Its window to
shell_vfs_try_recv holds the SYS_RECV asm shape
inout rax SYS_RECV to word0 once, the reply-slot rdi
operand once, and the r14 out-pointer operand once;
window scoping matters because the same asm shape also
appears in an older wrapper file-wide. The cap constants
SHELL_VFS_REPLY_BUF_BYTES and SHELL_VFS_REPLY_MAX_FRAMES
each define once, the staging buffer declares once, the
count guard refuses zero or over-cap counts once, and
the try_recv window holds one while got frames loop with
one got step and one decode_reply call over the joined
frames, in first-recv, loop, decode, Decoded order. In
the ls arm of execute_command the order by index is try
send, Sent gate, Decoded pattern, try_recv call,
result_code decode check, sanitized display print, then
the conditional fallback.

## (2) Frame-count source — PASS

Recount in lane8_wave38_frame_count_source_pin. The
derivation site in shell_vfs_try_recv reads the count
from the high half of word 5 (first.words[5] shifted
right 32) once file-wide, before the cap guard and the
loop. The request side in vfs_server_serve_one reads
word 7 instead, also once, so the reply and request
sites stay distinct. The encode site in wire_transport
encode_reply writes the count at reply offset 44
(put_u32 out 44 total over frame bytes) once in the
body and once file-wide, and decode_reply checks the
same offset 44 once in its body.

## (3) Serial suite — PASS

The count 45 is fixture-side execution. Live recount on
this base ran python3 tools/test_serial_log_markers.py
to exit 0 with the unittest summary Ran 45 tests in
0.101s and OK, matching the lane6 growth from 42 to 45.
The pin lane8_wave38_serial_suite_recount_pin cross-
checks the suite textually: 45 test definitions by
independent matches() over def test_, including both
wave38 census tests once each. Textual and live counts
agree, so no test reaches the runner by a generated
alias.

## (4) vb_decide recount — PASS

Recount in lane8_wave38_vb_decide_recount_pin over
shared/src/vb_decide.rs by independent matches() over
the test attribute token: 132, matching the integrator
wave38 pin flip from 127 through the wave36, wave37,
and wave38 lane5 growth derived in the wave35 pin.

## (5) Data-leg — PASS

Recount in lane8_wave38_data_leg_pin over
crates/veridian-vfs-core/src/wire_transport.rs. The
test name serve_frame_only_guest_shape_write_refused_
read_zero_stage censuses once. In the production
serve_wire_request body the Read arm stages through
the minimum of the asked count, the caller buffer
length, and the data-plane maximum once, with the
staged handle_read over that effective length once, so
a zero-length caller buffer stages zero bytes. The
Write arm passes None data through only at zero count
once, takes Some data only at exact length once, and
otherwise refuses once with InvalidMessageSize. The
guest test tail asserts that refusal once and zero
data length three times.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered
runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave38

Result: 5 passed, 0 failed (2196 filtered out). The wider
lane8_ filter: 315 passed, 0 failed (1886 filtered out).
Fixture live run: Ran 45 tests in 0.101s, OK, at exit 0.
Independent grep corroboration printed the same counts
for items 1, 2, 4, and 5 before the pins were written.
QEMU absent: TESTED only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave38_pins.rs
(new), kernel/tests/r01a-host/src/lib.rs (registration
lines only), docs/validation/2026-12-09-lane8-wave38-verify.md
(this doc).
