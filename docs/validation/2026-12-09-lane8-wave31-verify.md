# Lane 8 wave-31 verification — dedupe mirror and Phase-3 counting, mask precedence and switch-out fallback, seam census recount, harness ok recount, BYE erasure spot recount

Base: 1b2cc7566 (solo-integration tip, wave-31 integrated).
Branch: orch2/lane8-verify31. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no production
code changed. No defect demonstrated in items 1 to 5. Host-only:
QEMU is absent, nothing here was booted. Evidence grade: TESTED only.

## Verdict

PASS on all five items. The dedupe mirror recounts exact report
fields on alias grids and confirms the mapped verdict is unchanged
versus the pre-dedupe mirror, including on distinct sets. The mask
precedence mirror and source order agree cell for cell, and the
switch-out enqueue is reachable only through the Ok-return or the
guarded fallthrough. The seam census recounts exactly four shell
doors, one implicit server drop site, and one SeamBlocked arm. The
harness recount derives 24 executions from 18 textual ok sites and
the independent bash run prints 24 passed. The BYE recount shows
the same three-part erasure after Bye and after ByeAck on dirty
and clean origins, with mirrored counter literals 2 and 1.

| Item | Verdict |
|---|---|
| (1) Dedupe mirror vs Phase 3 | PASS, report exact on alias grids; mapped verdict unchanged; 500-scenario grid |
| (2) Mask precedence + fallback | PASS, 32-cell precedence counts; enqueue only via Ok-return or guarded fallthrough |
| (3) Seam census recount | PASS, 4 shell doors, 1 drop site, 1 SeamBlocked arm (3 steps) |
| (4) Harness rc spot-run | PASS, independent bash run 24 passed; recount 18 sites derives 24 |
| (5) BYE erasure recount | PASS, dirty and clean origins erased alike; counter literals 2 and 1 |

## (1) Dedupe mirror — PASS

Mirrors in lane8_wave31_dedupe_mirror_pin. Collection mirrors:
the old mirror pushes one candidate per nonzero slot, the new
mirror skips object_ref 0 and skips any (type, id) pair already
present, first occurrence wins. Phase-3 counting follows
space.rs: untyped and frame arms are extent-gated and add phys,
endpoint, notification and non-root cnode arms count per visit,
a root cnode candidate is skipped in the loop and counted once
by Phase 4, and tcbs always report 0.

Named alias grid (endpoint 10 in three slots, notification 20 in
two, cnode 40 in two, frame 50 in two, untyped 30 in two, endpoint
11 once): pre-dedupe reports cnodes 2, untypeds 1, endpoints 4,
notifications 2, frames 1, phys 8192. Post-dedupe reports cnodes
1, untypeds 1, endpoints 2, notifications 1, frames 1, phys 8192,
equal to an independently computed distinct-set expectation.
Cross-type same-id row (id 7 under all five types, endpoint
repeated): the five types stay distinct and count once each after
dedupe; pre-dedupe inflates only the duplicated endpoint.
Object_ref 0 row: id 0 is excluded under every type in both
mirrors, and 300 zero-id slots collect to nothing with no
overflow in either mirror. Missing-extent row (id 99 untyped and
frame, duplicated): both mirrors report all-zero fields. Root
row (root cnode and cnode 40 each in two slots): post-dedupe
cnodes 2 (non-root once plus Phase-4 root once), pre-dedupe 3.

Overflow boundary at the 256-pair candidate capacity: 256
distinct pairs fit in both mirrors; a 257th distinct pair
overflows in both. Aliases do not consume capacity after dedupe:
257 slots naming one endpoint collect to one candidate (the
pre-dedupe mirror overflows on that row, since it pushed per
slot), 256 distinct pairs plus 100 aliases still fit, and 256
distinct pairs plus 50 zero-id slots still fit. The overflow
verdict therefore differs from pre-dedupe only on sets whose slot
count passes 256 through aliases while distinct pairs stay within
capacity, which is the dedupe contract working as intended.

Generated grid: 500 fixed-seed scenarios of up to 40 slots over
types and ids {0, 7, 10, 20, 30, 50, 99}. On every scenario the
post-dedupe report equals the distinct-set expectation, phys,
untypeds and frames agree between the mirrors (extent-gated in
both), the three per-visit counters never undercount pre-dedupe,
and the mapped verdict (any frame candidate with id 50) is
identical in both mirrors. Category floors confirm the grid
reaches duplicate slots, zero-id slots and mapped-frame slots
materially. On the named distinct set, collection, report and
mapped verdict are identical in both mirrors.

Source census in destroy_cspace: the combined zero-and-dedupe
guard appears once, the 256-pair Vec type once, the candidate
overflow refusal once, the range overflow string twice (preflight
plus Phase-3 push), phys increments twice, cnode increments twice
(loop plus Phase-4 root), and untyped, endpoint, notification and
frame increments once each, with no tcbs increment anywhere.
Phase 2 walks the tree and clears every slot with remove, so
aliases beyond the deduped candidate still lose their slots and
CDT nodes. Order pinned: dedupe guard, then mapped refusal, then
Phase-2 clearing.

## (2) Mask precedence and switch-out fallback — PASS

Mirror in lane8_wave31_mask_precedence_pin over the snapshot
check order in migrate_thread_core_identity: generation, then
assigned-equals-target early Ok, then mask refusal, then
migrating-or-dying refusal, then Ready refusal. Multiple-failure
rows: generation mismatch wins over all later refusals;
assigned-equal wins over mask, migrating and not-ready together,
so a self-target migration returns Ok without evaluating the
mask; mask refusal wins over migrating-or-dying and over
not-ready; migrating-or-dying wins over not-ready. The 32-cell
sweep over all five booleans counts generation refusals 16,
assigned-equal early Ok 8, mask refusals 4, migrating refusals 2,
not-ready refusals 1, and all-pass Ok 1.

Source order in the migrate body confirms the mirror:
stale-identity refusal, assigned-equal check with its immediate
Ok return, mask test with the outside-mask refusal string,
is_migrating-or-dying refusal, Ready refusal, and only then the
begin_remote_migration handoff. The migrate body contains no
mask write, and the outside-mask refusal string appears twice in
scheduler.rs (this door and the self-migration door).

Fallback mirror over complete_switch_out_record: no migration
target enqueues at the source; target equal to assigned enqueues
at the source; a successful migration returns with no source
enqueue; a refused migration with the source still valid and not
migrating falls through to the source enqueue; a refused
migration without that guard returns without enqueueing.

Source census: the migrate name appears 3 times in scheduler.rs
(one definition and two call sites, the wrapper tail call and the
completion call gated on is_ok). The enqueue_ready_identity name
appears 3 times (one definition and two call sites). Inside
complete_switch_out_record there is exactly one migrate call and
exactly one enqueue call. Order pinned: the is_ok block returns
before the still_source guard, the guard slice holds one identity
match, one not-migrating test and one missing-entry map_or(false),
and the single enqueue sits after the guard, so in this function
the enqueue is reachable only by falling through with no target
or an equal target, or by the guarded fallthrough after a refusal.
It is never reached past a successful migration.

## (3) Seam census recount — PASS

Recount in lane8_wave31_seam_census_pin over the shell section of
init/src/main.rs (shell_syscall wrapper through shell_entry):
exactly 4 shell_syscall door sites, one each for SYS_PRINT,
SYS_WAIT, SYS_SIGNAL and SYS_YIELD, in that order, and zero
SYS_SEND, SYS_CALL, SYS_RECV or SYS_REPLY_RECV tokens in the
section. The wrapper body holds one asm syscall string.

Drop site: boot_vfs_server contains exactly one VfsServer::new()
call, and the whole main.rs contains exactly one. Heap init
precedes construction. The server is declared with let inside
the ConstructServer arm, the arm returns no server value, and no
explicit drop(server call exists anywhere in main.rs, so the drop
is the implicit end-of-arm scope exit the arm comment records.
The boot window names no CPTR_VFS_TCB slot.

SeamBlocked sites: exactly one StepOutcome::SeamBlocked token in
main.rs, on the single arm covering SpawnTask, GrantShellCap and
MarkReady inside boot_vfs_server. init/src/vfs_boot.rs holds
exactly one SeamBlocked token, the enum variant definition. The
advance machine holds no seam literal and stops any non-Ok
outcome generically. The PLAN array order retype, construct,
spawn, grant, ready is pinned in source order.

## (4) Harness spot-run — PASS

Independent run from the worktree root (bash
tools/test_first_boot_harness.sh) printed OK lines for every
check, ending with the summary "24 passed, 0 failed" and exit 0.
No real QEMU is invoked by the fixture itself; the run is a
host-side script execution recorded as observed output.

Recount in lane8_wave31_harness_recount_pin: the harness text
holds 18 textual ok call sites (lines whose trimmed form starts
with ok and a quote), one ok helper definition and one bad
helper. Seventeen sites run once. The remaining site is the sole
ok line inside the runner-rc loop, and the loop list parsed out
of the harness text is 0, 1, 77, 124, 126, 127, 2, seven values,
each wired through STUB_RUNNER_RC. Executions derive as
18 minus 1 plus 7 equals 24, matching the independent run. The
missing-runner guard line and the summary line each appear once.

## (5) BYE erasure recount — PASS

Real sessions through the mounted vb_decide module in
lane8_wave31_bye_erasure_pin. Dirty origin: hello, Export (the
one mint, held export_id 1), AttachAck, FuncReq 7, Ping tag 3
nonce 9, giving the pre-Bye sub-state literal with attached,
attach_acknowledged, exported and tagged true and export_id 1,
one outstanding func id and one outstanding ping. Clean origin:
hello only, sub-state EMPTY and export_id 0 throughout.

After Bye, both origins read identically: state AwaitingByeAck
with the negotiation still held, sub-state EMPTY, held export_id
0, func table EMPTY with id 7 forgotten, and ping None. After
the ByeAck confirm, both origins are Closed with the same
erasure and no held negotiation. The erasure set in both arms
is exactly sub_state, func_correlation and ping_outstanding,
each written once, in that source order after the state write.

Counter literals: the mint counter has no public accessor, so it
is mirrored with its observable grounding. Entering Ready arms
it at 1; the dirty origin holds minted id 1 before Bye, proving
exactly one mint consumed the counter, so the mirrored counter
stands at 2 at Closed; the clean origin never minted, so its
mirrored counter stands at 1. Neither the Bye arm nor the ByeAck
arm writes next_export_id at all (zero occurrences in each arm
window), which is what makes those literals follow. Production
census beside them: one counter init in new, one re-arm assignment
on Ready entry, and one saturating mint advance, all in
shared/src/vb_decide.rs before the test region.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
    RUST_MIN_STACK=67108864 cargo test \
      --manifest-path kernel/tests/r01a-host/Cargo.toml lane8_wave31

Result: 5 passed, 0 failed (2082 filtered out). The wider
lane8_ filter: 279 passed, 0 failed. Harness spot-run: bash
tools/test_first_boot_harness.sh printed 24 passed, 0 failed,
exit 0. QEMU absent: TESTED only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave31_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave31-verify.md (this doc).
