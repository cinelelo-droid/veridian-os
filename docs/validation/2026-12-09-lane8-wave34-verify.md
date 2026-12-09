# Lane 8 wave-34 verification — serve seek parity, B4 retention census, s10 regex census, begin mask order, FUNC cap recount

Base: 1ecaa5a73 (solo-integration tip, wave-34 integrated).
Branch: orch2/lane8-verify34. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1 to
5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. The seek spot-check holds byte for
byte on twin servers and the dispatch census closes at 18
opcodes end to end. The retention census finds the success
tail retaining every shell argument while all 48 con_fail
paths still clean up in full. The tightened env pattern
accepts all 23 sealed sidecars under both a mirror matcher
and real grep, and rejects the FOO-KVM mutant family. The
begin order recount places the is_migrating check, the
destination bit, and the set-true write in that order. The
FUNC recount fills the table to cap 8 and lands the ninth
fresh id on InflightFull code 10.

| Item | Verdict |
|---|---|
| (1) Serve seek parity | PASS, raw reply bytes equal on both seek legs; census 18 opcodes, 18 arms, 18 handlers |
| (2) B4 retention census | PASS, tail false and 0 retained; macro full cleanup on 48 paths |
| (3) s10 regex census | PASS, sealed 23/23 match; FOO-KVM mutants rejected; fixture derives 29 |
| (4) Begin mask order | PASS, is_migrating, destination bit, set-true in order; refusals once each |
| (5) FUNC cap recount | PASS, cap 8 filled; ninth refuses code 10; duplicate and reserved refuse code 5 |

## (1) Serve seek parity — PASS

Reachability first: serve_wire_request is a pub fn in the pub
module wire_transport, so the path
veridian_vfs_proto::wire_transport::serve_wire_request
reaches it from the r01a harness (the same module-path style
the wave-33 pin used for WordFrameQueue). The crate-root
re-export list in lib.rs does not name it, but the module
path needs no re-export. The pin therefore drives the real
serve entry, and no source-order-only fallback was needed
for the parity leg; the census below still runs as an
independent completeness check.

Recount in lane8_wave34_serve_seek_parity_pin on twin
servers built through the public server API (namespace, pid
binding, mock driver mount, credentials). The serve twin is
driven with frames encoded client-side in the pin through
the public encode_request; the loopback twin is driven
through typed send_open, send_write, and send_seek calls.
Setup legs agree across twins: open with CREATE returns
success with payload size 8 and equal live handles, and the
5-byte write returns count 5 on both surfaces. The tasked
seek legs then run twice: Set at offset 0 lands at 0, and
End at offset minus 1 lands at 4 in a 5-byte file. Each leg
asserts loopback payload size 8, zero staged data bytes,
and decoded serve fields (opcode, request id, pid, result,
payload size 8, offset payload) equal to the loopback
response. Raw bytes: the loopback raw reply buffer is
crate-private, so the byte compare re-encodes the loopback
reply from its typed fields (result, payload size, offset
payload) through the public encode_reply and requires the
serve frame to equal those bytes exactly, length included.
Both legs pass.

Dispatch census: raw round trips hold for opcodes 1 to 18
and refuse 0 and 19. Each enum literal (name equals number)
censuses once in ipc.rs and each from_raw arm censuses
once, 18 in all. The serve_wire_request window holds 18
server.handle calls, each handler name once, and each
opcode match arm once. The serve_error_payload window names
each opcode once under a boundary-aware count (the Read
needle is a prefix of ReadDir, so a plain substring count
overcounts by one). server.rs holds 18 pub fn handle
definitions, each handler name once.

## (2) B4 retention census — PASS

Recount in lane8_wave34_b4_retention_census_pin over
init/src/main.rs. The cleanup helper definition censuses
once, with twelve parameters in order (six console, then
six shell), and each shell guard once (four if guards, two
frame loops). The textual call census is three file-wide:
the definition, the con_fail macro body, and the success
tail.

The macro passes the live shell variables in order (shell
tcb, cspace, notification, shmem, code, rodata), each once,
then returns false; it retains nothing. The con_fail
invocation census is 48 in the validate window and 48
file-wide, so every failure path runs the full cleanup.
The success tail, taken from its opening comment, passes
the six console variables in order, then false with a
retained comment four times (tcb, cspace, notification,
shmem) and 0 with a retained comment twice (code, rodata),
in that order; no live shell variable argument appears.
Each retained comment censuses once file-wide. The two kb
clears stand in the tail before the call, the call precedes
the true return, and the function ends on true after the
tail. So the shell task survives exactly on the success
path, matching the lane 1 commit by independent recount.

## (3) s10 regex census — PASS

Recount in lane8_wave34_s10_regex_census_pin. The anchored
env_string pattern is extracted from tools/s10_matrix.sh at
pin time (first quoted string on the grep line that carries
the WS4-CANON-1 marker; that line censuses once, the file
holds six grep -qE sites, and the canonical backend
alternation censuses twice, standalone plus env field).

The mirror matcher covers exactly the token shapes the
pattern uses: head and tail anchors, literal characters,
bracket-bar literals, non-bar runs, digit runs, alternation
groups of literals, and the tier substitution token. All
23 sealed sidecars under kernel/logs/ws4/matrix (smp1 runs
1 to 3, smp2 runs 1 to 10, smp4 runs 1 to 10) match at
their own tier, each with exactly one env line, a tier
field agreeing with its directory, and a canonical
accel and backend pair. Mutants derived from the sealed
smp2 line reject: FOO-KVM, FOO-TCG, the empty-prefix -KVM,
a suffixed WSL2-KVMX, a prefixed XWSL2-KVM, and uppercase
KVM accel. The sealed line also rejects at the wrong tier.

Independent corroboration in this session: real grep with
the pattern extracted from the s10 body by sed matched
23/23 sealed sidecars, accepted the sealed smp2 line, and
rejected its FOO-KVM mutant. The fixture derivation counts
23 expect_red scenarios plus 6 direct ok sites deriving
29, with a seventh textual ok site inside the expect_red
helper; the sealed-shape control censuses once. The
fixture itself ran green in this session (see Evidence).

## (4) Begin mask order — PASS

Recount in lane8_wave34_begin_mask_order_pin by
first-occurrence search over the begin_remote_migration
window in kernel/src/sched/scheduler.rs. The chain runs:
invalid CPU refusal, same-cpu refusal, thread-not-found,
candidate refusal, is_migrating check, destination-bit
check, generation bump, set-true write. The tasked order
holds strictly: is_migrating check before destination bit
before set-true, with the generation bump between the bit
check and the write, so a refused destination never marks
the thread migrating. The bit reads target_cpu once and
source_cpu zero times.

Refusal census in the window: each of the six refusal
strings exactly once, five typed Err sites plus one ok_or
site. File-wide, the destination refusal censuses once and
the set-true write censuses once. The already-migrating
refusal needs the quoted form file-wide: the bare substring
also appears inside the distinct sibling refusal ending in
"or dying", which censuses once under its full quoted form.

## (5) FUNC cap recount — PASS

Recount in lane8_wave34_func_cap_pin on a real vb_decide
session. Literals from the bodies: cap 8, InflightFull code
10, BadState code 5, reserved tag 0. The session accepts
hello into Ready, mints export id 1 (mirrored counter 2)
on Export, and opens the ack gate on AttachAck, with the
FUNC table empty at entry.

The mirror fills with ids 201 to 208; depth matches the
mirror and the cap bound after every step, each id is
outstanding, and export id 1 stands throughout. The ninth
fresh id, 209, refuses InflightFull with code 10, queues
nothing, and leaves every held id standing. A duplicate id
(204) on the full table refuses DuplicateRequest code 5,
and the reserved tag refuses InvalidRequestId code 5, both
before the full check per the dispatch body order. The arm
census agrees: ack gate, reserved test, duplicate test,
full test, insert, in that order; code 5 sites three (ack
gate, reserved, duplicate), code 10 sites one, refusal
sites four. The cap literal censuses once in vb_decide.rs.

Completion after the refusals lands (FuncRespCompleted for
201), frees exactly one slot, and the previously refused
id 209 then issues fresh; the next fresh id, 210, refuses
InflightFull code 10 again. Export id 1 and the mirrored
counter 2 stand at close, so no FUNC dispatch touched the
mint state.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave34

Result: 5 passed, 0 failed (2130 filtered out). The wider
lane8_ filter: 294 passed, 0 failed (1841 filtered out).
Independent spot-runs: bash tools/test_s10_matrix.sh
printed "s10 matrix self-tests: 29 passed, 0 failed"; real
grep with the s10-body pattern printed sealed-match=23/23
and MUTANT-REJECTED for the FOO-KVM mutant with
SEALED-ACCEPTED for the control. QEMU absent: TESTED only,
no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave34_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave34-verify.md (this doc).
