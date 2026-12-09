# Lane 8 wave-32 verification — retained-task shape, wire ceiling recount, overflow order recount, attach counter spot recount, harness derivation recount

Base: 90f415121 (solo-integration tip, wave-32 integrated).
Branch: orch2/lane8-verify32. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1 to
5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. The retained shape recounts one store
into the static, spawn steps in retype, create, configure,
start order, and an entry recv loop with zero send sites. The
wire recount recomputes 130, 129, and 5 frames from codec
constants, matching the production pin literals exactly. The
overflow recount places TCB first, then the mapped refusal,
the range preflight, and clearing last. The attach recount
holds the minted id at 1 and the mirrored counter at 2
through cycles 0, 1, and 2. The harness recount derives 50
executions and the independent bash run prints 50 passed.

| Item | Verdict |
|---|---|
| (1) Retained-task shape | PASS, 1 store, spawn order pinned, entry sends 0, seam arm 1, shell doors 4 |
| (2) Wire ceiling recount | PASS, frames 130, 129, 5 recomputed from constants |
| (3) Overflow order recount | PASS, chain TCB, mapped, range, clearing by first indices |
| (4) Attach counter recount | PASS, id 1 and counter 2 stand through cycles 0 to 2 |
| (5) Harness derivation | PASS, independent run 50 passed; derivation 19 + 7 + 24 |

## (1) Retained-task shape — PASS

Recount in lane8_wave32_retained_shape_pin over init/src/main.rs.
The retained static is declared once. The name occurs three
times in the file: declaration, entry read, and store. The
store into the static occurs once in the file and once in the
boot window. The boot window declares the local retained slot
once, hands the constructed server to it once, and the spawn
step takes it once, before the store. Heap init precedes the
single construction.

Spawn arm order: retype, create, configure with the entry
pointer inside the configure call, then start. Each step
occurs once in the arm, the vfs TCB slot is named four times
(once per step), and the arm holds no SeamBlocked token. The
entry body is a never-returning function: retained read first,
then one loop holding one recv on the vfs endpoint and one
yield. Send sites in the entry window recount at zero:
send_word, SYS_SEND, any send call, and any shell door all
absent, as is any return. The grant and ready steps stay
behind exactly one StepOutcome::SeamBlocked token in the file,
on the single GrantShellCap-or-MarkReady arm in the boot
window.

HANDOFF recount: the shell section (shell_syscall wrapper
through shell_entry) still holds exactly four doors, one each
for SYS_PRINT, SYS_WAIT, SYS_SIGNAL, and SYS_YIELD in that
order, and zero SYS_SEND, SYS_CALL, SYS_RECV, or
SYS_REPLY_RECV tokens. So the retained spawn added no SYS_SEND
path in the shell section or the entry. SYS_SEND tokens
elsewhere in main.rs belong to sender paths outside both
windows and are not claimed here.

## (2) Wire ceiling recount — PASS

Recount in lane8_wave32_wire_ceiling_pin, recomputed from the
exported codec constants with plain padding arithmetic and
no production length functions. Constants: frame words 8,
frame bytes 64, path cap 4096, data cap 4096, chunk payload
64, reply payload cap 256.

Maximal two-path request: one path section is a header frame
plus the 4096-byte path padded to whole frames, 4160 bytes,
65 frames. Both paths at the cap give 8320 bytes, 130 frames,
1040 word sends, exactly the request buffer cap. Maximal
data: 4096 bytes in 64 chunks, one trailer frame plus header
and payload per chunk, 129 frames, 8256 bytes, 1032 word
sends, exactly the data buffer cap. Maximal reply: header
frame plus the padded 256-byte payload, 320 bytes, 5 frames,
40 word sends, exactly the reply buffer cap.

Production tie: wire_transport holds the ceiling pin once
with literals 130 (request), 129 (data), and 5 (reply), and
each buffer-cap literal once (8320, 8256, 320). Every frame
is one legal 8-word send, so the guest ceiling holds per
send and the maximal messages simply span many sends.

## (3) Overflow order recount — PASS

Recount in lane8_wave32_overflow_order_pin by independent
first-occurrence search over the destroy_cspace window in
kernel/src/cap/space.rs (no assertion copied from the lane 3
pin). Counts: TCB refusal string twice, candidate overflow
once, mapped refusal once, range refusal twice (preflight
plus Phase-3 defense), candidate collection once, Phase-2
comment once, slot clearing (.remove(i)) once.

First indices chain strictly: TCB preflight, candidate
collection, overflow inside collection, mapped refusal,
range preflight, Phase-2 clearing, slot removal. The tasked
chain TCB, mapped, range, clearing holds. The second TCB
occurrence sits after clearing: it is the post-clear recheck,
which is why first-index order is the right read.

## (4) Attach counter spot recount — PASS

Real sessions in lane8_wave32_attach_counter_pin through the
mounted vb_decide module. The mint counter has no public
accessor, so it is mirrored from the dispatch body rules and
asserted at every step beside the observable id and
sub-state literals. Cycle 0 entry: counter 1, held id 0,
sub-state EMPTY. A pre-export Attach refuses bad-state and
moves nothing. Export mints id 1 and advances the counter to
2; AttachAck stands attached and acked with exported true
and tagged false; Detach clears attached and acked, leaving
exported true, tagged false, id 1. Cycle 1: Attach sets
attached alone, AttachAck acks, FuncReq 7 tags the session,
and a re-Export on the standing export mints nothing (id 1,
counter 2, sub-state standing). Cycle 2: DetachAck forgets
func 7 and clears both attach flags with exported and tagged
standing; AttachAck first, no prior send, re-acks the same
export. Final literals: id 1, mirrored counter 2.

Body-rule census in the production region: the counter name
occurs six times (field, init at 1, Ready re-arm at 1, and
three in the mint arm). The mint arm is the sole writer:
guard on unexported, id assignment from the counter, then
the saturating advance, in that order. The Attach, AttachAck,
and Detach arms each name the counter zero times and write
neither the id nor the exported flag; Attach sets attached
once, AttachAck sets attached and acked once each, Detach
clears attached then acked then forgets func table then ping,
once each in that order.

## (5) Harness derivation recount — PASS

Independent run from the worktree root (bash
tools/test_first_boot_harness.sh) printed 50 OK lines, ending
with the summary "50 passed, 0 failed", exit 0. No real QEMU
is invoked by the fixture itself; the run is a host-side
script execution recorded as observed output.

Recount in lane8_wave32_harness_derivation_pin: 21 textual
ok sites (trimmed lines starting with ok and a quote). One
site is the rc-loop ok, one is the grid ok inside
check_backend, leaving 19 single-run sites. The rc loop list
parsed from the harness text is 0, 1, 77, 124, 126, 127, 2:
seven runs wired through STUB_RUNNER_RC. The grid holds 24
check_backend call sites feeding the one in-function ok site.
Derivation: 19 + 7 + 24 = 50, matching the independent run.
Helper definitions, the missing-runner guard, and the
summary line each census once.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml lane8_wave32

Result: 5 passed, 0 failed (2098 filtered out). The wider
lane8_ filter: 284 passed, 0 failed (1819 filtered out).
Harness spot-run: bash tools/test_first_boot_harness.sh
printed 50 passed, 0 failed, exit 0. QEMU absent: TESTED
only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave32_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave32-verify.md (this doc).
