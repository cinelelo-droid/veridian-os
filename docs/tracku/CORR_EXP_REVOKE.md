# CORR-EXP-REVOKE — corrective addendum (Phase 4)

Companion to `docs/reviews/REVIEW_EXP_REVOKE.md`. Every finding written
there is fixed on this branch; gates re-run after the fixes.

| Finding | Fix |
|---|---|
| F-EXP-REV-4 (M) stale-edge path into `revoke` | `free_residual_object`'s CNode arm handles edges only under `cap_edge_valid_with(&cap, &cdt)` — a cap whose edge is already tombstoned skips edge work entirely (its anchor is already dead). |
| F-EXP-REV-5 (m) phantom-collapse over-walk | `cdt.revoke` captures the chain head BEFORE the free loop; collapse stops on allocated-and-valid or allocated-and-childed ancestors — never walks past a reused slot. Exact-delta assert added to `phantom_parent_edge_keeps_foreign_mint_valid`. |
| F-EXP-REV-6 (m) `drained` re-enqueues sweep-exempt root | merge filters `CNode` entries matching `scope.sweep_exempt_root`; `free_orphan` uses a scratch `drained` and calls `mark_orphan_work()` when non-empty. |
| F-EXP-REV-7 (n) census drift | R0_14 cells + pin constants re-aimed to live recount (kernel/src 156,698; cap/ 17,149; syscall/ 10,027; unsafe 626; asm 141); Re-aim comments amended to the final numbers. |

Also corrected mid-lane (first-run pin reds): needle whitespace against
`flat()`-ed sources (11 sites), ROWS admit literal (`"| exp-revoke |"`),
trailing-comma needle on the `wake_with_object_destroyed` callsite, and
the sidecar/`TRACK-U` row landed before `evidence_and_bookkeeping` ran.

## §8 amendment

`docs/ring0/decisions/A-23-1-CNODE-REVOKE-DEEP-CDT.md` + §13 record row
`exp-revoke (A-23-1 …)` + manifest rebake via
`python3 tools/freeze_manifest.py --amend -o conformance/abi-freeze-1.0.manifest.txt`.
The `check-abi-freeze.sh` gate is green after the bake.
