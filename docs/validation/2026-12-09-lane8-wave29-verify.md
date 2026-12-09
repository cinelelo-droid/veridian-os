# Lane 8 wave-29 verification — saturating overlap, admission ordering, is_migrating census, s10 sealed census, dispatch recount

Base: dc9482e2b (solo-integration tip, wave-29 integrated).
Branch: orch2/lane8-verify29. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration line); no production
code changed. No defect demonstrated in items 1 to 5; the notes
in items 2, 3, and 4 are graded observations, not fixes. Host-only:
QEMU is absent, nothing here was booted. Evidence grade: TESTED only.

## Verdict

PASS on all five items. Saturating ends match exact math below
MAX and diverge only at a MAX start against a past-MAX end;
slot and counter admission precedes snapshot and every fs
mutation in both driver bodies; the three named is_migrating
refusals hold and no fourth unguarded assignment writer exists;
all sealed recorded_at values match the new range regex; the
dispatch FuncReq recount agrees with production on every cell.

| Item | Verdict |
|---|---|
| (1) Saturating overlap ends (proc28) | PASS, divergence only at start == MAX against a past-MAX end |
| (2) MockFsDriver admission ordering (vfs27) | PASS, admission precedes snapshot and every mutation |
| (3) is_migrating census (sec27 Ready recheck) | PASS, three refusals pinned; no fourth unguarded setter |
| (4) s10 recorded_at range regex (lane6) | PASS, 13 of 13 sealed (23 of 23 in tree) match |
| (5) Dispatch FuncReq recount (lane5 grid) | PASS, 1 accepted and 13 refused by fresh mirror |

## (1) Saturating overlap — PASS

Fresh mirror in lane8_wave29_saturating_overlap_max_start_pin:
exact math in u128 against the production saturating predicate
over 900 cells (starts 0, 0x1000, MAX-0x200000, MAX-0x1000,
MAX-1, MAX crossed with lens 0, 1, 0x1000, 0x200000, 0x400000,
the MAX-start row the lane-3 grid omitted). Per-conjunct
divergence is exact: the phys conjunct diverges if and only if
phys == MAX and base+len exceeds MAX; the base conjunct diverges
if and only if base == MAX and phys+flen exceeds MAX. Overall
hits agree whenever both starts sit below MAX (0 divergences),
and every overall divergence carries a start at MAX: 76 in all
(30 phys-only, 30 base-only, 16 both). A MAX start alone does
not diverge: an end exactly at MAX, or a zero guarded end,
still agrees, so the documented single divergence — a start
exactly at MAX against an end past MAX — is precisely the
conjunct condition above. Named rows confirm both orientations
diverge and the at-or-below cases agree.

Production census in kernel/src/cap/space.rs: exactly four
saturating_add occurrences in the file, two at each site (the
destroy Phase-3 covered-check and untyped_has_mapped_frame),
each overlap conjunct exactly once, no plain-add end left at
either site, and the wave-29 proc28 note at both sites.
Reachable starts are page bases far below MAX, so verdicts on
reachable ranges are unchanged, as lane 3 pinned.

## (2) Admission ordering — PASS

Source order in both MockFsDriver bodies (server.rs), pinned in
lane8_wave29_open_create_admission_order_pin. Open: zero-counter
refusal, free-slot position, checked counter into
next_handle_after; then the snapshot; then the exists selector,
the write-gated truncate leg, the create-as-open create_file
leg, and open_node; then the precomputed counter assignment,
the handle install, and flush-or-rollback. Create: the same
admission block; then the snapshot; then create_file; then the
counter assignment, the handle install, and flush-or-rollback.
Each body snapshots and flushes exactly once, uses
next_handle_after exactly twice (precompute and assignment),
and carries no fs mutation needle (truncate, create_file,
open_node, write_data, create_dir, unlink, rmdir, rename) in
the pre-snapshot segment. No mutation before admission exists
on any leg; a typed admission refusal now leaves no fs trace,
closing the wave-28 create-capacity escape on both paths.

Graded note (INFO, outside the admission contract): in open,
fallible reads after the mutations (open_node, get_node,
file_size) return via ? without invoking the snapshot rollback,
which runs only on the flush leg. Those ids were just resolved
or created under the same &mut borrow, so the failure legs are
unreachable against a live fs view; no partial-mutation path
was demonstrated.

## (3) is_migrating census — PASS

Three refusal sites pinned by source order in
lane8_wave29_is_migrating_setter_census_pin. Begin
(begin_remote_migration): Ready requirement, then the
already-migrating refusal, then the sole is_migrating = true in
the file. Migrate (migrate_thread_core_identity):
already-migrating-or-dying refusal before its single begin
call; the body writes no assignment. Ready recheck
(set_affinity_identity): the is_migrating conjunct precedes its
refusal, the queue removal, and the mask write; the Ready arm
writes no assignment directly. A fourth refusal exists at
request_current_thread_migration (already-migrating-or-pending),
but it writes only a pending target under a Running gate and
never an assignment, so it is not a fourth setter.

Whole-file census of scheduler.rs: six assigned_cpu writes —
three fresh-TCB inits (init_ap_idle, create_user_thread,
create_managed_user_thread; no migration state), the drain
accept (gated on positive is_migrating under the same lock),
the Running handoff consume (Running-gated), and exactly one
inside the set_affinity family, the non-Ready setter. That
setter carries no is_migrating conjunct; it rechecks the
snapshot state unchanged before its mask and assignment
writes, and migrating implies Ready by the sole setter in
begin, so the recheck excludes an in-flight migration. Graded
INFO: an explicit conjunct would be defense in depth only; no
unguarded assignment path was demonstrated. Counts: one
is_migrating = true, three = false (both rollbacks and the
drain accept).

## (4) s10 recorded_at sealed census — PASS

The matrix check in tools/s10_matrix.sh is now a range regex
(month 01-12, day 01-31, hour 00-23, minute and second 00-59);
the digits-only form is retired, pinned in
lane8_wave29_s10_recorded_at_range_pin. A hand mirror of the
regex field ranges (fixed YYYY-MM-DDTHH:MM:SSZ shape plus range
membership) was run against every sealed sidecar: smp1 (3 runs)
plus smp2 (10 runs) is the 13-value sealed set, and smp4 (10
runs) in the same tree brings the census to 23 — all 23 values
match, one recorded_at per file. Independent grep census with
the production regex agrees: smp1 3 of 3, smp2 10 of 10, smp4
10 of 10. Mirror controls pin the boundary behaviour: each
out-of-range field refuses (2026-13-45T99:99:99Z included,
matching the suite mutation), shape drift refuses, and
2026-02-31 passes because the regex checks ranges, not the
calendar (INFO: by design; sealed values are real clock times).

Independent suite run this lane: tools/test_s10_matrix.sh
reports 26 passed, 0 failed, including the sealed-shape GREEN
control cloned from the sealed smp2 sidecar and both
recorded_at RED mutations.

## (5) Dispatch FuncReq recount — PASS

Fresh state-first mirror in
lane8_wave29_dispatch_funcreq_recount_pin, read from the
dispatch body: state before op kind (AwaitingHello and
AwaitingByeAck refuse BadState, Closed refuses TerminalClosed,
payload irrelevant); inside Ready the FuncReq precedence is
attach-ack gate, reserved tag, duplicate id, table full. Four
origins (the four session states) crossed with FuncReq
payloads, plus the Ready substate legs (unacked, reserved and
duplicate against a seeded id, full at the cap of 8 with a
duplicate-on-full probe): 14 cells. Production agrees with the
mirror on every cell: 1 accepted (Ready acked, fresh id 7),
13 refused — BadState 6, TerminalClosed 2, InvalidRequestId 2,
DuplicateRequest 2, InflightFull 1 — with refusal codes 5
twelve times and 10 once (VB_ERR_BAD_STATE 5,
VB_ERR_INFLIGHT_FULL 10, VB_TAG_NONE 0, cap 8 asserted). Every
refusal leaves the session state unchanged. Precedence probes
confirm state beats payload (reserved id 0 still refuses on
state alone pre-HELLO, unacked, in AwaitingByeAck, and Closed),
the ack gate beats the reserved tag, and duplicate beats full.

## Evidence

Host gate (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
    RUST_MIN_STACK=67108864 cargo test \
      --manifest-path kernel/tests/r01a-host/Cargo.toml lane8_wave29

Result: 5 passed, 0 failed (2043 filtered out). The wider
lane8_ filter: 269 passed, 0 failed. s10 suite: 26 passed,
0 failed. Independent probes this lane (u128 grid enumeration,
admission offset order, setter census counts, sealed grep
census) agree with the pins cell for cell. QEMU absent: TESTED
only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave29_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave29-verify.md (this doc).
