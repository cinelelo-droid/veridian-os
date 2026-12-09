# Lane 8 wave-28 verification — rollback completeness, covered-check identity, affinity refusal order, s10 recount, HELLO recount

Base: 694fe2c95 (solo-integration tip, wave-28 integrated).
Branch: orch2/lane8-verify28. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration line); no production
code changed. One reachable LOW escape was demonstrated by source
order in item 1 (create capacity check); this lane does not fix
production code, so the fix is recorded as a follow-up for the
owning lane. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: TESTED only.

## Verdict

PASS on the wave-28 flush-refusal contract for all seven mutating
driver ops, PASS on covered-check predicate identity, PASS on
set_affinity refusal order, PASS on the s10 independent run and
RED recount, PASS on the HELLO 12/15 recount. One LOW escape sits
outside the flush trigger (create capacity), plus LOW latent
escapes that are unreachable today.

| Item | Verdict |
|---|---|
| (1) Rollback completeness, seven MockFsDriver ops | PASS for flush refusal; LOW escape in create capacity leg |
| (2) Covered-check (proc27) vs untyped_has_mapped_frame (proc26) | PASS, identical form |
| (3) set_affinity missing-TCB (sec26) | PASS, both setters refuse before writes, Ready unchanged |
| (4) s10 fail-safe independent run | PASS, 5 passed 0 failed; 4 RED scenarios plus 1 GREEN control recounted |
| (5) HELLO grid recount | PASS, 12 accepted and 15 refused by fresh mirror |

## (1) Rollback completeness — PASS for flush refusal; LOW create escape

Snapshot shape (server.rs FlushSnapshot): exactly fs (InMemoryMockFs
clone), handles (whole Option array copy, so DriverHandleState
offsets are included), and next_handle. flush_or_rollback restores
all three on flush error and nothing else. Driver non-test fields
are only handles, next_handle, and block_backing. block_backing is
correctly unsnapshotted: D1 flush (block_transport.rs) collects and
validates the whole filesystem first, with four Unsupported returns
in the collection loop, and only then resizes and rewrites sectors;
no fallible call follows the resize. A refused flush therefore
leaves the sector view and the backing untouched, so restoring the
triple makes the fs view equal the sector view. cfg(test) counters
are the only other fields; write_count increments before the
snapshot in write and is never restored (test-only field, no
production state, negligible).

Per-op wiring, all pinned by source order in
lane8_wave28_rollback_flush_refusal_coverage_pin:

- open: capacity and zero-counter admission before the snapshot;
  snapshot before truncate and before create-as-open; handle
  installed, then flush-or-rollback. Truncate stays write-gated.
- write: bad-handle and is-directory refusals before the snapshot;
  snapshot before write_data; flush-or-rollback next; the handle
  offset advances only after a successful flush, so a refusal
  keeps the old offset even without the restore.
- create: snapshot at entry, before create_file; flush-or-rollback
  after handle install. Flush path complete. Escape below.
- mkdir, unlink, rmdir, rename: snapshot at entry, one fs mutation,
  then flush-or-rollback. Their fs ops validate before mutating.

Escapes graded (mutations that return Err via a post-mutation
question-mark before flush-or-rollback, so neither flush nor
restore runs):

- LOW, reachable: create() runs create_file first and only then
  checks for a free handle slot (position is_none). Open() checks
  admission before mutating; create() has no such pre-check, and
  the server CREATE handler calls driver.create directly. With
  all 128 driver handles open, create makes the file, refuses
  TooManyOpenFilesGlobal, and leaves a phantom file in the fs
  view with sectors untouched — the same phantom class wave-28
  closed for the flush trigger, via the capacity trigger instead.
  A later successful flush would persist the phantom. Follow-up
  for the owning lane: hoist the capacity admission above
  create_file in create(), mirroring open().
- LOW latent, unreachable today: open() admits any nonzero
  next_handle, so next_handle at u64::MAX passes admission,
  mutates the fs (truncate, create, open_node), then fails the
  checked_add with no restore. No production path sets the
  counter near MAX. The remaining open question-marks after
  mutation (open_node, lookup of the just-made node, append
  file_size) cannot fail on a node just created or looked up.
- LOW latent, unreachable today: mkdir and rename fall through to
  a post-insert add_child question-mark inside fs_mock after
  check_dir_has_room already proved a free slot in the same call,
  so the fallback cannot fire barring children_len drift. The
  unlink and rmdir post-removal lookups read the still-live node
  slot and reclaim_node is infallible. write_data error legs all
  precede the copy or follow a slot allocation that cannot then
  fail, so write has no live escape.
- Out of wave-28 scope, noted once: duplicate_handle mutates
  handles, next_handle, and fs open_count with no flush at all;
  open_count is not persisted by D1 flush, so no sector-view
  divergence follows.

## (2) Covered-check identity — PASS

Census over kernel/src/cap/space.rs: the proc27 covered conjuncts
(phys.as_u64() below base+ulen; base below phys.as_u64()+len) and
the proc26 helper conjuncts (phys below base+len; base below
phys+flen) each occur exactly once. Normalizing the accessor and
variable names makes the covered pair byte-identical to the helper
pair. No strict-containment leg survives at either site. The only
difference is outside the overlap form: the helper adds a mapped
third conjunct, while the covered site decides on frame extent
alone. Mirror rows confirm the verdict change versus the old
containment form is confined to edge straddlers (engulfing frame,
right-edge straddler); contained, exact-fit, disjoint, and
adjacent verdicts are unchanged.

## (3) set_affinity missing-TCB — PASS

Both direct setters in set_affinity_identity now refuse a missing
TCB before any write, pinned by source order:

- Non-Ready setter: let-else unwrap of the locked slot, stale
  refusal, generation-plus-dying recheck, then affinity_mask and
  assigned_cpu writes. The running-thread refusal still precedes
  the setter lock.
- Conformant setter (current CPU already in the caller mask):
  let-else unwrap, stale refusal, generation recheck, then the
  mask write. No assignment write exists on this leg.
- Census: five stale-identity returns in the function (snapshot
  generation recheck, two setter refusals, two setter generation
  rechecks).
- Ready path unchanged by sec26: identity still read via ok_or
  thread-not-found, the three if-let mask writes (apply plus two
  rollbacks) keep their form, and the Ready arm contains neither
  let-else setter form nor a stale-identity refusal. The wave-28
  diff touched only the two direct-setter hunks.

## (4) s10 fail-safe — PASS (independent run)

Ran bash tools/test_s10_matrix.sh independently in this worktree.
Output: OK on finalize RED abort, missing ws4 keys RED, accel
uppercase drift RED, iter1 drift RED, all-good GREEN 23/23; summary
line "s10 matrix self-tests: 5 passed, 0 failed", exit 0. Source
recount agrees: five ok sites, five bad sites, five scenarios run
once each, four RED-expected checks (finred, nows4, badaccel,
baditer) plus one GREEN control. The matrix script itself captures
the wrapper verdict on both legs (two WRC captures), propagates
the finalize exit instead of discarding it, aborts stop-on-red,
and checks the iter1_exit_status 124 invariant per run.

## (5) HELLO recount — PASS, 12/15

Fresh mirror written from the vb_decide body (inverted window
first, our-inverted second, peer-below third, peer-above fourth,
else greatest common version with features masked by the v1 set),
run over (peer_min, peer_max, offered) in {0,1,2} cubed against
production negotiate_hello: agreement on all 27 cells. Recount:
12 accepted, 15 refused; refusal breakdown 3 PeerBelowMin
(window (0,0)), 9 InvertedWindow ((1,0), (2,0), (2,1)), 3
PeerAboveMax ((2,2)), 0 NoOverlap (frozen window never inverted).
Accepting windows (0,1), (0,2), (1,1), (1,2); every accepted cell
grants version 1 with features 0. Session spot rows: (1,1,u32max)
accepts into Ready{1,0}; (2,2,0) refuses PeerAboveMax with code 2
into Closed.

## Gates

- lane8_wave28: 5 passed, 0 failed.
- lane8_: 264 passed, 0 failed.
- tools/test_s10_matrix.sh run independently: 5 passed, 0 failed.

Ceiling: TESTED only (host pins, source census, shell suite; no
QEMU boot evidence claimed).
