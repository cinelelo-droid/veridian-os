# Lane 8 wave-36 verification — REPLY_RECV badges, accessor census, shell recv door, closed terminal, derivation recount

Base: 9f2fa3c3f (solo-integration tip, wave-36 integrated).
Branch: orch2/lane8-verify36. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1
to 5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. Every REPLY_RECV completion writes
the sender badge and never the receiver-cap badge. The
accessor census stands at seven takes, zero guard namings,
and four guard takes. The shell holds one recv asm door
behind the Sent gate in both arms, on reply slot 13. A real
dirty session stays Closed and pure under later HELLOs,
with the mint counter derived at literal 2. The phase4-esp
recount is fixture execution at 76 passes, and the harness
textual derivation still cross-checks at 62.

| Item | Verdict |
|---|---|
| (1) REPLY_RECV badge census | PASS, 5 rdi writers all sender-badge forms (msg 1, message 2, pending 2); receiver-cap token 0 in window |
| (2) Accessor census | PASS, accessor 7; guard type named 0; guard takes 4 |
| (3) Shell recv door | PASS, asm shape 1 (raw token 3); slot 13 defined once, used once; send, gate, recv, notice order twice |
| (4) Closed terminal | PASS, HELLO from Closed pure three times; counter derived 2 after dirty cycle |
| (5) Derivation recount | PASS, fixture live run pass 76 fail 0; harness derivation still 62 |

## (1) REPLY_RECV badge census — PASS

Recount in lane8_wave36_reply_recv_badge_census_pin over the
arm window from SYS_REPLY_RECV to SYS_POLICY_INJECT in
kernel/src/syscall/mod.rs. The window holds exactly five
frame.rdi writers: the chained completion writes msg.badge
once, the two immediate completions write message.badge
twice, and the two pending-resume completions write
pending.message.badge twice. Each form names the deposited
message badge, which send stamps from the sender endpoint
cap, so every completion returns the sender badge.

The receiver-cap form frame.rdi from endpoint_cap.badge
censuses zero times in the window, and the bare token
endpoint_cap.badge also censuses zero times there. Window
scoping is load-bearing: the SYS_CALL fastpath delivery
writes the waiting frame badge from its own endpoint cap
once file-wide, outside this arm, and that site already
equals the sender badge because its cap is the sender cap.
A file-wide pin would conflate the two arms; the window pin
keeps the wave-36 fix exact.

## (2) Accessor census — PASS

Recount in lane8_wave36_accessor_census_pin, file-wide over
kernel/src/syscall/mod.rs by independent matches(). The
closure accessor with_page_table_edit_locked takes seven
times: the fault, chained, pending, and received sites plus
the two wave-36 REPLY_RECV completion writes. The guard
type PageTableEditGuard is named zero times. The blocking
guard lock_page_table_edit() is taken four times, each
spelled as a let _edit take four times. Independent grep
corroboration on this base printed the same 7, 0, and 4.

## (3) Shell recv door — PASS

Recount in lane8_wave36_shell_recv_door_pin over the shell
window from shell_syscall to shell_entry in init/src/main.rs,
plus the slot definition in init/src/vfs_boot.rs. The raw
SYS_RECV token censuses three times in the window (one asm
use plus two doc mentions), while the asm shape in
shell_vfs_try_recv censuses exactly once; the try_recv
definition censuses once and its reply-slot operand once.
So the reply door is one typed attempt, not three.

The reply slot constant SHELL_VFS_REPLY_SLOT is defined
once at literal 13 in vfs_boot.rs (the next free shell slot
after endpoint slot 12) and used once in main.rs, in that
asm operand. No second definition or hard-coded twin
exists on this base. In the execute_command window each
attempt censuses twice: shell_vfs_try_send, the Sent gate
matches on ShellVfsSendOutcome::Sent, shell_vfs_try_recv,
and the conditional notice. Index order is strict in both
arms: the ReadDir send precedes its Sent gate, which
precedes the recv attempt, which precedes the ls notice;
the Open arm repeats send, gate, recv, notice for cat. A
non-Sent send therefore never reaches the recv door, and
the notice still falls through identically.

## (4) Closed terminal — PASS

Recount in lane8_wave36_closed_terminal_pin on a real
session driven through the public vb_decide API with own
ids (FUNC 41 and 42, ping tag 9 nonce 10), independent of
the lane5 wave-36 test ids and helpers. HELLO accepts at
version 1 features 0. Export mints id 1, AttachAck opens
the FUNC gate, both FuncReqs record, and the Ping records.
BYE moves to AwaitingByeAck with every beside-state erased,
and the confirm closes the session with negotiated None.

From Closed, a good HELLO answers Closed and leaves the
full observable tuple (state, sub-state, FUNC table, ping,
held id, negotiated) unchanged. A wrong-version HELLO and
a repeated good HELLO answer Closed the same pure way, and
a Closed Export dispatch refuses TerminalClosed at code 5
pure. The mint counter field is module-private, so its
literal is derived: new() inits it at 1, the single
saturating mint in dispatch is observed through held id 1,
the BYE arm and the confirm arm hold zero counter writes,
and the on_hello window names the counter once, the
Ready-entry re-arm that Closed cannot reach. One mint from
init 1 with zero rewrites stands at literal 2, matching the
lane5 claim by independent derivation.

## (5) Derivation recount — PASS

The phase4-esp count is fixture-side execution, not a
textual derivation: the script counts its own ok calls.
Live recount on this base ran bash
tools/test_run_phase4_esp.sh to exit 0 with the RESULT line
pass 76 fail 0 and 76 OK lines, matching the lane6 growth
from 62 to 76. The pin lane8_wave36_derivation_recount_pin
anchors the fixture textually (one RESULT echo, one ok
helper, one pass init) and records the live run here.

Cross-check: the harness textual derivation still derives
62. The harness holds 25 ok sites; the rc-loop site runs
7 iterations, the grid site runs once per check_backend
call (24), and the sidecar site runs once per writer case
(9), leaving 22 singles. 22 plus 7 plus 24 plus 9 is 62,
agreeing with the carried wave31, wave32, and wave33
derivation pins on this base. The two numbers
measure different scripts and must not be summed or
compared as one census.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered
runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave36

Result: 5 passed, 0 failed (2167 filtered out). The wider
lane8_ filter: 305 passed, 0 failed (1867 filtered out).
Fixture live run: RESULT pass=76 fail=0 at exit 0.
Independent grep corroboration for item 2 printed 7, 0, 4.
QEMU absent: TESTED only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave36_pins.rs
(new), kernel/tests/r01a-host/src/lib.rs (registration
lines only), docs/validation/2026-12-09-lane8-wave36-verify.md
(this doc).
