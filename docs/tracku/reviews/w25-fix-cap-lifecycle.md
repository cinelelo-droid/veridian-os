# Hostile review -- w25-fix-cap-lifecycle (F-CL-1..6)

Independent re-verification of the merged fix-w25-cap-lifecycle
heals. Every claim below was re-derived from the merged tree at
`wave1/integration` tip `628049c2c` (PR #797 merge `220b4f1c7`;
parents `5c06a0f99` integration-side, `2452f0c4a` lane-side;
lane base == merge-base), not from the lane's own docs. Pin
module: `kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs`.
Evidence: `kernel/logs/rev-w25-fix-cap-lifecycle/`; sidecar
`kernel/logs/solo-integration/rev-w25-fix-cap-lifecycle.cmd.txt`;
TRACK-U row `| rev-w25-fix-cap-lifecycle |`.
Naming: the dispatch spelled the short stem `rev-fix-cap-lifecycle`;
authored artifacts follow the on-disk convention used by every
sibling rev lane -- the full lane name on log dirs/sidecars/rows and
`docs/tracku/reviews/<fix-lane>.md` for the verdict doc -- while the
pin module keeps the dispatch's exact name
`r_rev_fix_cap_lifecycle.rs` (the gate filter names it). The pin
asserts the paths as committed.

VERDICT: REVISE -- 0c/0M/2m/1n. All six heals verify REAL (each
one lands in the merged tree and does what the fix doc asserts),
and the merge is byte-honest. Three conditioned residuals below:
five sibling derive-then-insert doors still leak the stamped CDT
edge on insert refusal (F-CL-2's unwind was applied site-locally,
and `sharedframe_derive` also strands its registry object); the
new nested Tcb+WRITE scan keeps the reference DFS's missing
liveness oracle (dead-edge Tcb caps still authorize vspace decode
-- the zombie-grant class F-CL-1 just closed); and the
`report.events` journal still drops silently at its 256 bound.

## Merge identity

- tip = `628049c2c` (integration tip at review; the audited merge
  `220b4f1c7` sits at `220b4f1c7^1 = 5c06a0f99` integration /
  `220b4f1c7^2 = 2452f0c4a` lane tip; merge-base == lane base).
- Lane: `fix/w25-cap-lifecycle`, healed F-CL-1..6 of
  `docs/tracku/AUDIT_CAP_LIFECYCLE.md` per
  `docs/tracku/FIX_W25_CAP_LIFECYCLE.md`, pin
  `kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs`.
- Lane-tip->merge `kernel/src` delta is EMPTY: every heal byte
  grafted verbatim, zero integrator production edits.
- Declared records surfaces byte-identical tip->merge
  (`docs/tracku/FIX_W25_CAP_LIFECYCLE.md`,
  `docs/tracku/AUDIT_CAP_LIFECYCLE.md`, the fix sidecar); the only
  fix-pin-module diff is the declared integrator census re-aim
  (assert_eq integer literals 1_211->1_212 / 1_424->1_425 /
  1_398->1_404 -- pinned inside `merge_identity_and_window`).
- Union surfaces: TRACK-U / lib.rs / .gitignore lose ZERO
  first-parent lines; AUDIT_FINDINGS drops exactly the six
  `fix lane pending` stale-dup rows the merge message declares
  (the lane's own attributed rows are kept, stamped
  `MERGED @220b4f1c7` by ledger commit `343d318bf`).
- No conflict markers in any touched surface; the six
  `defect_clN` pins in `r_audit_cap_lifecycle.rs` read GREEN at
  tip via real literals (heal text, not pin-shaped).

## Per-finding healed-shape verification

- F-CL-1 (m, IoPort zombie grants): VERIFIED REAL.
  `ioport_ranges_for_root` (space.rs:12793) now takes one
  `CDT.lock()` and counts an IoPort cap only when
  `cap_names_live_object(&cap) && cap_edge_valid_with(&cap, &cdt)`
  both hold (space.rs:12804-12810). Both grant producers route
  through it: the IOPORT_ENABLE fused door calls
  `ioport_ranges_for_root(target_root.id)` under the same
  CAP_SPACE + THREADS[target] hold (syscall/mod.rs:4736), and
  `recompute_ioport_ranges` calls it on the thread's cspace root
  (syscall/mod.rs:8900). No other arm writes `allowed_io_ranges`
  (the remaining `CapType::IoPort` mentions are
  move/revoke/drain bookkeeping). Lock-order checked: the scan's
  CDT.lock() runs inside CAP_SPACE; every other CDT.lock() site
  is bounded or released before THREADS acquisitions -- no
  CDT->THREADS inversion introduced.
- F-CL-2 (m, derived-edge leak): VERIFIED REAL at the audited
  site. `insert_derived_cap` (space.rs:4109) runs
  `if let Err(err) = self.insert_cap_slot(...) { CDT.lock()
  .revoke(node); return Err(err); }` -- unconditional on Err, no
  `minted_edge` carve-out (the derived edge is always fresh).
  Double-revoke against device_claim's anchor cascade is safe:
  `cdt::revoke` early-returns unless the node is allocated
  (cdt.rs:206 region), a revoked node is unlinked from its
  parent's child chain during post-order traversal, and realloc
  bumps the generation so a stale (node, gen) pair never
  re-addresses a recycled slot. BUT site-local -- see
  F-CLR-REV-1 for the five unhealed siblings.
- F-CL-3 (n, corpse-cap install): VERIFIED REAL. The gate is a
  single uniform arm at the top of `insert_cap_slot`
  (space.rs:2640): `cap.cap_type.registry_table().is_some()
  && live_gen != Some(cap.object_gen)` refuses with
  "registry capability names no live object at the stamped
  generation". Admitted/unadmitted matrix probed honestly:
  registry-typed caps stamped with a live object's generation
  pass (every production install site uses
  `Capability::for_object`/`for_handle` on a freshly allocated or
  live-verified handle, and `test_insert_cap` re-stamps
  `object_gen` from `test_slot_generation`); a registry-typed cap
  naming a dead or absent object (`live_gen == None`) now
  refuses outright -- the audited hole. Non-registry caps
  (IoPort, Interrupt, Authority, VSpace, VirtioDevice, Null)
  return `None` from `registry_table()` (capability.rs:316 arm
  ends in `_ => None`) and are byte-identical to before.
- F-CL-4 (n, flat-cptr MOVE/REVOKE): VERIFIED REAL.
  `move_cap_between_slots` (space.rs:12704) resolves the source
  via `lookup_slot_cap_coords(root_cnode_id, source_cptr, true)`
  and the destination via `resolve_dest_cnode`; the door decodes
  `frame.rsi` as a full cptr (syscall/mod.rs:3756 comment "a full
  cptr path since F-CL-4"). `revoke_cap_in_slot`
  (space.rs:12824) resolves via
  `lookup_slot_cap_coords(.., target_cptr, false)` -- the
  `require_live_object = false` arm is the right choice for
  revocation (the edge is what dies, whatever the object became)
  and is documented in the fn's own comment. Deep cptrs still
  fail closed: the coords walk is `for _ in 0..
  MAX_CSPACE_WALK_DEPTH` (depth 8) with `checked_add` bit-offset
  overflow returning None, guard mismatch returning None, and
  `cptr_extract` bounds refusing >64-bit paths.
- F-CL-5 (n, top-level-only Tcb scan): VERIFIED REAL, bounded
  and cycle-safe. `caller_has_tcb_write_cap_for_vspace`
  (space.rs:14453) replicates `cspace_reaches_cnode`'s DFS shape
  verbatim: `[u64; MAX_REGISTRY_CNODES / 64]` visited bitmap
  seeded on the caller root, a `heapless` `(cnode_id, depth)`
  stack, `is_live_registered_root` domain boundary, descent only
  through CNode caps, depth capped at `MAX_CSPACE_WALK_DEPTH as
  u8` (the same reach `resolve_dest_cnode` has), and a failed
  stack push fails CLOSED (`return false` -- the right direction
  for a grant predicate). Cycle safety: the visited bitmap marks
  each cnode id once, so rings terminate. The granted predicate
  is byte-identical to the old top-level scan:
  `cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE)`
  plus the target-vspace name check -- the same authority set,
  now over the whole reachable tree. Residual: no liveness
  oracle on the match -- see F-CLR-REV-2.
- F-CL-6 (n, silent 512 truncation): VERIFIED REAL. The CNode
  drain arm in `free_residual_object` (space.rs:16301+) pushes
  candidates into the 512-bound `drained` vec but now counts
  every spill into `drain_dropped`, folds the count into
  `report.retained`, calls `mark_orphan_work()`, and prints a
  `[RECLAIM] CNode drain truncated` line -- deferred work, never
  silent. The post-cascade merge (space.rs:16202-16221) re-counts
  pushes into `more` and bounds the loop at
  `REVOKE_CASCADE_ROUNDS` (=8, space.rs:1180), marking orphan
  work for whatever the bound sheds. Residual: `report.events`
  keeps the same silent-drop shape -- see F-CLR-REV-3.

## New findings (F-CLR-REV-k)

- F-CLR-REV-1 (m): the F-CL-2 unwind is site-local. Five sibling
  derive-then-insert doors still stamp `cdt_node`/`cdt_gen` and
  call `insert_cap_slot` with NO `CDT.lock().revoke(cdt_node)` on
  the Err path:
  - `vm_create` (space.rs:5792): `.map_err(VmmError::CapSpace)?`
    -- the outer `created.is_err()` rollback frees the gmem/vm
    registry objects but never the derived edge.
  - `dma_domain_create` (:5911): Err arm frees
    `dma_domains[..].object` but not the node.
  - `vcpu_create` (:8067): Err arm frees `vcpus[..].object` but
    not the node.
  - `vm_derive_gmem` (:8139): tail-return `.map_err(..)` -- the
    node leaks (the gmem object is the Vm's, so node-only).
  - `sharedframe_derive` (:8492): tail-return `.map_err(..)` --
    the node leaks AND the freshly `alloc_sharedframe`'d registry
    object strands (no `shared_frames[..].object = None`
    rollback at all -- heavier than F-CL-2's original shape).
  Every site preflights `destination_slot_is_empty`, so today the
  Err arm is unreachable-ish (remaining refusals are
  kernel-bug-shaped: the new F-CL-3 gen gate, EXECUTE ban,
  Authority mask, cnode.insert under the same hold) -- latent,
  same conditioning as F-CL-2 pre-heal (which the audit itself
  graded m). Note the fix just added a new refusal arm to this
  very function, making the omission one arm away from live.
  MAX_CDT_NODES=6144 exhaustion vector, identical mechanism.
  FIXED: `CDT.lock().revoke(cdt_node)` in each Err arm (and a
  registry-object rollback in `sharedframe_derive`).
- F-CLR-REV-2 (m): the nested Tcb+WRITE scan replicates
  `cspace_reaches_cnode`'s predicate -- which consults NO
  liveness oracle. Neither the Tcb+WRITE match nor the descent
  into CNode caps checks `cap_edge_valid`/`cap_names_live_object`,
  so a dead-edge Tcb+WRITE cap parked in a nested CNode still
  authorizes the door's vspace decode -- the same zombie-grant
  class F-CL-1 just closed for IoPorts (there the identical two
  predicates now gate the grant). Honest accounting: this is a
  residual, not a regression -- the pre-merge top-level scan
  carried the same predicate; the heal widened scope while
  preserving the predicate (its mandate: grant EXACTLY the same
  authority set). Graded m on the F-CL-1 precedent -- a dead-edge
  cap retaining cross-domain vspace-write authority is a sticky
  delegation surviving revocation.
- F-CLR-REV-3 (n): `report.events` (`heapless::Vec<(CapType,u64,
  u8),256>` at space.rs:15443) is pushed at 8 sites with
  `let _ = report.events.push(...)` (:11765, :16417, :16477,
  :16558, :17502, :17576, :17632, :17712) -- silent truncation at
  the 256 bound, the same silent-drop class F-CL-6 healed in the
  drain. No kernel consumer reads the journal today, so the loss
  is diagnostic-only -- n-grade, not m.

## Honest negatives (checked, not findings)

- `enqueue_pending_reclaim` returns `EnqueueOutcome` and its
  `CapacityRefused` arm calls `mark_orphan_work()` internally --
  the `let _ =` at its call sites is honest (returns-reported,
  not dropped).
- The audit module's `defect_cl1..6` pins are GREEN at tip via
  real heal literals; its four red pins (`findings_rows_present`,
  `lexical_spine_recount`, `census_re_derived_at_pin_point`,
  `defective_sites_verbatim_at_pin`) are pin-point/census drift
  owned by the audit lane's conventions -- ambient red wall, not
  graft loss.
- The fix module reads 9 green + 2 red at tip; the reds are its
  own `fix_census_re_derived` / `fix_witness_surfaces` pins
  drifted by the merge itself (rows 1212->1213, ledger
  OPEN->MERGED) -- integrator-owned re-aim class, same as the
  pmm-cdt rev lane recorded.
- `insert_cap_slot`'s Err arm still carries `minted_edge`
  correctly: funnel-stamped edges (Authority mints, claim
  anchors, test inserts) revoke only when the funnel itself
  stamped the node in this call; pre-stamped caps never get a
  borrowed edge revoked.
- Lock order: the new `CDT.lock()` inside
  `ioport_ranges_for_root` runs under CAP_SPACE (and at the
  enable door additionally under THREADS[target]); every other
  CDT acquisition is bounded and released before THREADS locks --
  no CDT->THREADS inversion introduced by the heal.

## Lane records

- Reviewed tree: `628049c2c` (integration tip = merge `220b4f1c7`
  plus post-merge records/ledger commits, incl. the audit-ipc-
  threads merge -- none touch kernel/src heal surfaces).
- Pin module: `kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs`
  (merge identity + 6 healed re-derivations + integrator honesty +
  abi-freeze observed + live census cells + bookkeeping + 3
  expected-red `defect_*` pins + US-ASCII gate).
- Ledger: `docs/tracku/AUDIT_FINDINGS.md` +3 rows F-CLR-REV-1..3
  (assignee `corr pending`, status OPEN).
- TRACK-U: +1 END row `| rev-w25-fix-cap-lifecycle |`; lib.rs:
  sorted MODS seat + pair-adjacent ROWS seat after
  `| fix-cap-lifecycle |` + END decl with the successor_admits
  hatch; .gitignore: brace negation + unbraced twins + sidecar
  negation; evidence `kernel/logs/rev-w25-fix-cap-lifecycle/`;
  sidecar `kernel/logs/solo-integration/rev-w25-fix-cap-lifecycle
  .cmd.txt`. Zero kernel/src production bytes.

## Corrective addendum (corr-w25-fix-cap-lifecycle-rev)

Lane `corr-w25-fix-cap-lifecycle-rev` (branch
`corr/w25-fix-cap-lifecycle-rev`, off `wave1/integration` tip
`d298fd295`) closed all three findings. The defect asserts
`defect_m_clr_rev1_sibling_insert_leak`,
`defect_m_clr_rev2_tcb_scan_no_edge_oracle` and
`defect_n_clr_rev3_events_journal_silent` read green at the lane
head -- every assert verbatim, flipped on real literals.

| Finding | Status | Heal |
| --- | --- | --- |
| F-CLR-REV-1 | CLOSED | every stamp+insert door now revokes the derived edge on `insert_cap_slot` refusal (`CDT.lock().revoke(cdt_node)` inside the Err arm): `vm_create`, `dma_domain_create`, `vcpu_create`, `vm_derive_gmem`, `sharedframe_derive` -- the last also rolls back the `SharedFrame` registry object it allocates (`self.shared_frames[(handle.id - 1) as usize].object = None`). The corr pin audits ALL nine `derive_cdt_node` -> `insert_cap_slot` sequences in space.rs, not just the five named. Defect pin: `defect_m_clr_rev1_sibling_insert_leak`. |
| F-CLR-REV-2 | CLOSED | the nested DFS gates both the Tcb+WRITE match AND the CNode descent on `cap_names_live_object` + `cap_edge_valid` (`continue` on a dead edge); each gate takes its own `CDT.lock()`, preserving the CAP_SPACE -> CDT / never-CDT -> latch order. DFS shape, descent oracle and the function's contract unchanged. Defect pin: `defect_m_clr_rev2_tcb_scan_no_edge_oracle`. |
| F-CLR-REV-3 | CLOSED | `DestroyCspaceReport.events_dropped: usize` names the truncation: all 8 `let _ = report.events.push` sites now count refused pushes (`report.events_dropped += 1`); zero `let _ =` sites remain. Defect pin: `defect_n_clr_rev3_events_journal_silent`. |

Pin: `kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs`;
sidecar
`kernel/logs/solo-integration/corr-w25-fix-cap-lifecycle-rev.cmd.txt`;
evidence `kernel/logs/corr-w25-fix-cap-lifecycle-rev/`; corr doc
`docs/tracku/CORR_W25_FIX_CAP_LIFECYCLE_REV.md`.
