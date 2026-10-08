# W25-CAP-DESTROY -- kernel-fix leg closing F-CAP-1 + F-CAP-2

Kernel-fix lane closing the wave-1 audit's Capability/CNode
findings F-CAP-1 + F-CAP-2 (with the F-CAP-3 disposition
recorded) in `destroy_cspace_with` at
`kernel/src/cap/space.rs`. Branched off
`origin/wave1/integration` tip `698d7e72f`; branch
`fix/w25-cap-destroy`; ledger `docs/tracku/AUDIT_FINDINGS.md`;
fix pin `kernel/tests/r01a-host/src/r_fix_cap_destroy.rs`;
evidence `kernel/logs/w25-cap-destroy/`; sidecar
`kernel/logs/solo-integration/w25-cap-destroy.cmd.txt`.

The grant is `kernel/src` for this class only
(`cap/space.rs` + directly-required helpers in `cap/*`), and
the edit is confined to the cited function
`destroy_cspace_with` -- enforced at hunk level by the fix
pin.

## F-CAP-1 (P1) -- destroy traversal crosses the registered-root boundary -- CLOSED

Pre-fix, the Phase-1 CNode-tree walk pushed `cap.object_ref`
for ANY `CapType::CNode` cap found inside the tree, gated
only by dup/self-ref checks. The kernel already models the
domain boundary elsewhere: `cspace_reaches_cnode` treats a
cap naming a live registered root other than the target as a
boundary (`child != root_id && is_live_registered_root(child)`
-> skip). Destroy had no such rule.

Kill chain (verified at `698d7e72f`): a cap inside the dying
tree naming ANOTHER domain's live registered root enqueues
that root into `tree`; Phase 2b wipes every enqueued cnode's
slots -- including the foreign root's `ROOT_SELF_SLOT`
self-cap (the invariant every registered root carries from
`create_root_cspace`); with the self-cap dead
`object_referenced(CNode, foreign_root)` returns false; Phase
3 frees a still-registered root object. One naming cap ->
the foreign domain's root dies with this teardown, its
`root_profiles` record dangling over a freed slot.

Fix: the enqueue condition now carries the boundary verbatim
-- `cap.object_ref == root_cnode_id || !space
.is_live_registered_root(cap.object_ref)` -- a cap naming a
live registered root other than the teardown target is a
domain boundary, never a branch. The target itself stays
exempt, matching `child != root_id`, so a registered root
still destroys the tree it owns (pinned by
`fix_registered_target_still_destroys_own_tree`).

## F-CAP-2 (P1) -- traversal follows caps without generation/edge liveness -- CLOSED

Same site: Phase-1 trusted `cap.object_ref` directly while
the normal cptr resolver (`lookup_slot_cap`) gates every cap
on `cap_usable` -- generation-exact `object_gen` against the
registry record plus a live CDT edge (`cap_edge_valid`,
REV-01). A cap whose target slot recycled, or whose edge was
revoked, still steered the walk: the stale id can name a
live occupant (a recycled slot is reused in place), so
destroy descended into -- and wiped -- an object the cap no
longer names. A dead-edge name could reach an entirely
different domain's interior.

Fix: `space.cap_usable(&cap)` -- the resolver's own check,
verbatim -- gates the enqueue. A stale-generation or
edge-dead cap names nothing for traversal purposes; Phase 2b
still sweeps the corpse out of the dying tree's slots, and
Phase 3 re-derives every named object's real liveness through
the free-time generation predicates, so nothing stale is
trusted and nothing live is orphaned by the skip.

## F-CAP-3 (P2) -- cspace_reaches_cnode traverses stale edges -- DISPOSITION: conservative stands

`cspace_reaches_cnode` deliberately traverses stale edges
(documented in-source): its contract is containment
*attribution* -- it answers "can a cap inside this space name
that cnode", feeding delegation/refusal policy where a
pessimistic over-reach is the safe side (a stale edge still
attributes the name; refusing to count it could admit a
delegation that should have been refused).

The fix does NOT route through it. Destroy asks a different
question -- "which *live* object does this cap name" -- so
the boundary predicate is applied inline at the Phase-1
enqueue, paired with `cap_usable`. Making `cspace_reaches_cnode`
generation-aware would weaken the containment contract it
was built for; keeping it conservative costs nothing here.
Zero bytes inside the function -- pinned by
`fix_reaches_stays_conservative`.

## Scope + gates

kernel/src delta: `cap/space.rs` only, every changed line
inside `destroy_cspace_with` (hunk-level confinement pinned
by `fix_scope_cited_functions_only`). The ledger status flip
(IN-LANE -> MERGED) is the integrator's -- not edited here.

Pins: `fix_phase1_guards_present` (both needles inside the fn
window), `fix_boundary_parity_with_reaches`, three behavioral
destroy fixtures (`fix_foreign_registered_root_survives_destroy`,
`fix_stale_gen_cap_not_followed`,
`fix_dead_edge_cap_not_followed`) driven through the host
harness (`test_create_cnode` / `test_insert_cap` /
`register_root_profile` / `test_free_cnode` recycle /
`CDT.lock().revoke`), `fix_registered_target_still_destroys_own_tree`
(the target-side exemption), `fix_reaches_stays_conservative`
(F-CAP-3), `fix_findings_verbatim`, `fix_declared_files_only`,
`fix_bookkeeping`.

Gates (verbatim tails in the sidecar): `cargo check -p
veridian-kernel`; paired r01a-host suite -- base `698d7e72f`
(detached worktree) vs head -- isolated CARGO_TARGET_DIRs;
`bash tools/check-abi-freeze.sh`; `rustfmt --edition 2021` on
authored files; US-ASCII everywhere.
