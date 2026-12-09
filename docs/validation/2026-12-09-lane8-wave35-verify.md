# Lane 8 wave-35 verification — send-door census, recon full-width guards, harness mirror sync, steal trace, vb_decide recount

Base: df9e12a78 (solo-integration tip, wave-35 integrated).
Branch: orch2/lane8-verify35. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no
production code changed. No defect demonstrated in items 1 to
5. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on all five items. The shell holds one send door and no
reply door, with each file command attempting its send before
the conditional notice. The recon guards refuse hostile aux0
at full width in source, and the serve path refuses the same
hostile frames behaviorally. The harness and s10 patterns are
one identical string, and both refuse the FOO-KVM line. The
steal trace recounts one producer, one drain flip, and two
checked-linker requirements. The vb_decide census measures
127, not 130: the lane5 commit records baseline 124 plus its
3 new tests.

| Item | Verdict |
|---|---|
| (1) Send-door census | PASS, SYS_SEND once via shell_syscall7; legacy doors 4 in order; no reply token; transport flag false; send before notice twice |
| (2) Recon full-width guards | PASS, open and create guard above u32; unlink, rmdir, rename guard nonzero, all pre-cast; high-bit serve frames refuse InvalidFlags |
| (3) Harness mirror sync | PASS, patterns string-equal after tier interpolation; FOO-KVM rejected by both extracted patterns |
| (4) Steal trace | PASS, mailbox producer 1; drain flip 1 in window, 2 file-wide among 6 writes; linker requirement 2 |
| (5) vb_decide recount | PASS with correction, manifest list measures 127 tests (124 baseline plus 3 lane5), not 127 plus 3 |

## (1) Send-door census — PASS

Recount in lane8_wave35_send_door_census_pin over the shell
window from fn shell_syscall to fn shell_entry in
init/src/main.rs, plus the flag line in init/src/vfs_boot.rs.
The SYS_SEND token censuses once in the window, and the call
form shell_syscall7 with SYS_SEND censuses once; the
shell_syscall7 name censuses twice, definition plus call. No
read-side token appears: SYS_RECV, SYS_CALL, and
SYS_REPLY_RECV each census zero in the window.

The legacy six-argument door stays at four calls
(shell_syscall with SYS_ prefix), one each for PRINT, WAIT,
SIGNAL, and YIELD, in that first-occurrence order.
GUEST_TRANSPORT_PRESENT censuses zero times in the shell
window; in vfs_boot.rs the false declaration censuses once
and the true form zero times, so the guest transport stays
absent while the send door exists.

In the execute_command window, shell_vfs_try_send censuses
twice and the conditional notice twice. Index order is strict
across both commands: the ReadDir send attempt precedes the
ls notice, which precedes the Open send attempt, which
precedes the cat notice. So each Ok arm attempts its send
first and falls through to the identical notice, matching the
lane1 commit by independent recount.

## (2) Recon full-width guards — PASS

Source recount in lane8_wave35_recon_guard_census_pin over
crates/veridian-vfs-core/src/wire_transport.rs, each helper
windowed to the next recon helper. recon_open_typed and
recon_create_typed each hold the guard aux0 above the u32
range once, refuse InvalidFlags once, and place the guard
before the open_flags_from_wire cast of aux0. recon_unlink_typed,
recon_rmdir_typed, and recon_rename_typed each hold the guard
aux0 nonzero once, refuse InvalidFlags once, and place the
guard before the flags cast. The recon section totals are
two full-width guards, three nonzero guards, two flag-decode
casts, and three flags casts. File-wide the full-width guard
token censuses three times; the third site is the serve read
staging check outside the recon helpers, so the recon census
must stay window-scoped as pinned here.

Behavioral mirror in lane8_wave35_recon_highbit_behavior_pin:
the serve entry is reachable from this harness at
veridian_vfs_proto::wire_transport::serve_wire_request, the
same module path used in wave34, so no source-order fallback
was needed. On a bare server built through the public server
API, a valid open with RDWR and CREATE succeeds with payload
8 as the control. The same flag word with bit 32 set refuses
InvalidFlags with payload 0, and a follow-up read-only open
shows the refused frame created nothing. An unlink frame
whose aux0 is only bit 32 also refuses InvalidFlags with
payload 0, and the file still opens afterward. A truncating
cast before the check would have accepted both hostile
frames, so the refusal pins exist at full width.

## (3) Harness mirror sync — PASS

Recount in lane8_wave35_harness_mirror_sync_pin. The full
anchored env pattern (double-quoted, head anchor at the env
marker, tail anchor after the host run) extracts once from
tools/s10_matrix.sh in the run_tier body, and twice from
tools/test_first_boot_harness.sh: the loop checker carrying
the tier token, and the negated literal tier-2 pattern guarding
the FOO-KVM case below it.

String equality: the raw s10 pattern and the raw harness loop
pattern are identical strings, so they stay equal after tier
interpolation at tiers 1, 2, and 4 alike; and the s10 pattern
interpolated at tier 2 equals the harness literal pattern
exactly, token for digit. The mirror matcher (head and tail
anchors, literals, bracket-bar literals, non-bar runs, and
alternation groups, with the tier token substituted) runs over
the harness FOO-KVM literal env line, extracted from its
grep -qxF site, and over the canonical control derived from
that line by substituting the WSL2-KVM backend. Both the s10
pattern and the harness loop pattern accept the control at
tier 2, refuse FOO-KVM, and refuse the control at tier 4; the
harness literal pattern does the same at its fixed tier.
Independent corroboration: real grep with the extracted s10
pattern interpolated at tier 2 printed CONTROL-ACCEPTED for
the control line and FOO-REJECTED for the FOO-KVM line.

## (4) Steal trace — PASS

Recount in lane8_wave35_steal_trace_recount_pin over
kernel/src/sched/scheduler.rs, independent of the lane7 sec33
pin in usercopy_plan_tests.rs. The mailbox producer token
PUSH_MAILBOXES at target_cpu with the message enqueue
censuses once file-wide, so a drain flip stays reachable only
through the begun migration that enqueues that message.

The drain window (fn drain_push_mailbox to the ready-queue
removal helper) holds the assignment flip to the drain cpu
once, after the destination binding check, and reads no
affinity mask. File-wide the same cpu flip censuses twice
(drain plus handoff) among six assignment writes in all, so
the steal path executes the drain flip and no other write.

The checked linker window (push_ready_checked_inner to
enqueue_ready_identity) holds the requirement that the entry
assignment equals the queue cpu twice, and holds zero
assignment writes and zero mask reads. A steal restore or a
thief insert is therefore bound to an unchanged assignment.
The third file-wide occurrence of the requirement token sits
outside the linker window and is not counted here.

## (5) vb_decide recount — PASS with correction

Recount in lane8_wave35_vb_decide_recount_pin over
shared/src/vb_decide.rs: the test attribute censuses 127
times file-wide, and each of the three lane5 wave35 tests
(the pong mismatch cells, the ping-while-single-FUNC case,
and the ping-across-BYE tag edges) censuses once by name.
The derived pre-wave35 baseline is 124.

Correction to the task shorthand: the census is 127 in
total, not 127 plus 3. The lane5 commit message records a
filtered gate of 127 passed at baseline 124 plus 3, which
matches this recount exactly. Independent measurement on
this base: cargo test with the shared manifest and the
vb_decide filter in list mode printed 127 tests and 0
benchmarks, with the three wave35 names at the tail of the
list. Pinning 130 would fail against both the source census
and the manifest list, so the pin asserts the measured 127.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave35

Result: 6 passed, 0 failed (2149 filtered out). The wider
lane8_ filter: 300 passed, 0 failed (1855 filtered out).
Manifest list on the shared crate (vb_decide filter, list
mode): 127 tests, 0 benchmarks. Real-grep corroboration for
item 3 printed CONTROL-ACCEPTED and FOO-REJECTED. QEMU
absent: TESTED only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave35_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave35-verify.md (this doc).
