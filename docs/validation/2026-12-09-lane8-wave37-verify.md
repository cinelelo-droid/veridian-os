# Lane 8 wave-37 verification — entry loop, frame-only contract, reply endpoint, serial suite, grantpath37

Base: 6931e434b (solo-integration tip, wave-37 integrated).
Branch: orch2/lane8-verify37. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1
to 5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. The entry is a thin never-return
loop delegating to serve_one, which owns two request recvs,
one dispatch, one reply send, and ten refusal yields. The
serve call is frame-only: None data over a zero-length
buffer, with GrantShellCap still SeamBlocked and the guest
transport still absent. The reply endpoint const is defined
once at 2102 and used once in main. The serial suite runs
42 tests live. The three grantpath37 names census once each.

| Item | Verdict |
|---|---|
| (1) Entry-loop census | PASS, serve window recv 2, dispatch 1, send 1, yield 10; entry delegation 1, loop 1, yield 1, return 0 |
| (2) Frame-only contract | PASS, None data 1 and zero-length slice 1 in the serve call; SeamBlocked arm 1 in main; guest transport false 1, true 0 |
| (3) Reply endpoint const | PASS, definition at 2102 once in vfs_boot (4 namings there); main uses 1 |
| (4) Serial suite | PASS, live run Ran 42 tests OK; textual def test_ census 42 |
| (5) Grantpath37 recount | PASS, three names once each in lib.rs; prefix census 3 |

## (1) Entry-loop census — PASS

Recount in lane8_wave37_entry_loop_census_pin over two
windows in init/src/main.rs. The serve window runs from
vfs_server_serve_one to vfs_server_thread_entry. It holds
two recv_word sites on CPTR_VFS_ENDPOINT (first frame plus
batch frames), one serve_wire_request dispatch, one
send_words site on CPTR_VFS_REPLY_ENDPOINT, ten yield_now
refusals, and one retained-server read. The entry window
runs from vfs_server_thread_entry to boot_vfs_server. It
holds one loop, one vfs_server_serve_one delegation, and
one yield_now, with zero return tokens, in strict loop,
delegation, yield order. The entry therefore never returns
and holds no recv, send, or retained read of its own.

## (2) Frame-only contract — PASS

Recount in lane8_wave37_frame_only_contract_pin. The serve
window declares the data buffer once as a zero-length array
(no_data) and the serve_wire_request call takes the literal
None for data plus the no_data slice, in that order, before
the reply buffer argument. Data-carrying shapes therefore
have no buffer to land in at this call site. The seam arm
Step GrantShellCap or MarkReady mapping to
StepOutcome SeamBlocked censuses once in main, and that
outcome form censuses once file-wide in main, so the grant
still stops at the seam. In vfs_boot.rs the const
GUEST_TRANSPORT_PRESENT is declared false once and true
zero times; the name censuses three times in that file
(one doc mention, the declaration, and the route use).

## (3) Reply endpoint const — PASS

Recount in lane8_wave37_reply_endpoint_const_pin. In
vfs_boot.rs the definition pub const
CPTR_VFS_REPLY_ENDPOINT at u64 literal 2102 censuses once,
and the name censuses four times there (three doc links
plus the definition). In main.rs the name censuses once,
in the serve_one send_words reply send, which is the single
use inside the serve window. No second definition and no
hard-coded twin use exists on this base.

## (4) Serial suite — PASS

The count 42 is fixture-side execution. Live recount on
this base ran python3 tools/test_serial_log_markers.py to
exit 0 with the unittest summary Ran 42 tests in 0.096s
and OK, matching the lane6 growth from 33 to 42. The pin
lane8_wave37_serial_suite_recount_pin cross-checks the
suite textually: 42 test definitions by independent
matches() over def test_, including the wave37 VFS and
shell literals test once. Textual and live counts agree,
so no test reaches the runner by a generated alias.

## (5) Grantpath37 recount — PASS

Recount in lane8_wave37_grantpath37_recount_pin over
kernel/tests/r01a-host/src/lib.rs. Each lane3 wave37 name
censuses once as a fn definition: the foreign-cspace dest
validation and badges test, the boot rights intersection
shapes test, and the reply grant-holder semantics test.
The grantpath37_ prefix censuses exactly three times in
the file, so no twin, alias, or duplicate definition
exists on this base.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered
runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave37

Result: 5 passed, 0 failed (2184 filtered out). The wider
lane8_ filter: 310 passed, 0 failed (1879 filtered out).
Fixture live run: Ran 42 tests, OK, at exit 0.
Independent grep corroboration printed the same counts
for items 1 to 3 and 5 before the pins were written.
QEMU absent: TESTED only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave37_pins.rs
(new), kernel/tests/r01a-host/src/lib.rs (registration
lines only), docs/validation/2026-12-09-lane8-wave37-verify.md
(this doc).
