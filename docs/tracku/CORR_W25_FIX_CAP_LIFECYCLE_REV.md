# CORR-W25-FIX-CAP-LIFECYCLE-REV -- corrective leg for rev-w25-fix-cap-lifecycle

Lane `corr-w25-fix-cap-lifecycle-rev`, branch
`corr/w25-fix-cap-lifecycle-rev`, PR base `wave1/integration`.
Branched off the wave1/integration tip `d298fd295` (which already
carries the review merge -- `rev-w25-fix-cap-lifecycle`).

Review doc: `docs/tracku/reviews/w25-fix-cap-lifecycle.md` (verdict
REVISE -- 0c/0M/2m/1n). This lane heals F-CLR-REV-1, F-CLR-REV-2 and
F-CLR-REV-3 -- all three open production findings, all inside
`kernel/src/cap/space.rs`. Ledger rows in
`docs/tracku/AUDIT_FINDINGS.md` are updated in place (assignee
`corr-w25-fix-cap-lifecycle-rev`, status stays OPEN for the
integrator flip).

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs`
(9 tests). Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-cap-lifecycle-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-cap-lifecycle-rev/`.

## F-CLR-REV-1 (m) -- the CDT-revoke unwind was site-local

`insert_derived_cap` carries the F-CL-2 shape -- a refused
`insert_cap_slot` runs `CDT.lock().revoke(cdt_node)` before the
caller-visible Err -- but the five sibling doors that stamp a
derived edge onto a fresh cap and insert it never learned the
discipline:

- `vm_create` -- stamped `vm_cap.cdt_node = cdt_node;` then
  `insert_cap_slot(...).map_err(...)?` inside the creation closure;
  the outer `created.is_err()` rollback frees the registry OBJECTS
  (`gmems`/`vms` slots) but never the CDT edge.
- `dma_domain_create` -- the Err arm rolled back
  `dma_domains[..].object` without revoking the stamped edge.
- `vcpu_create` -- same shape: `vcpus[..].object = None` rollback,
  edge leaked.
- `vm_derive_gmem` -- tail-return `map_err`, node-only leak (the
  GuestMemory object is the Vm's own and stays live either way).
- `sharedframe_derive` -- tail-return `map_err`, and the worst of
  the five: the freshly allocated `SharedFrame` registry object was
  stranded too (the door had NO object rollback at all).

Heal: every site now runs the `insert_derived_cap` shape -- the
`insert_cap_slot` result is checked in an `if let Err(err)` arm that
first runs `CDT.lock().revoke(cdt_node)` and then performs the
registry rollback that door already had (or, for
`sharedframe_derive`, the `shared_frames[(handle.id - 1)].object =
None` rollback it was missing). The audit arm of the corr pin counts
ALL `derive_cdt_node` -> `insert_cap_slot` sequences in space.rs --
nine doors today (retype, both mint sites, `insert_derived_cap`,
plus these five) -- and proves each enclosing body revokes, so a
sixth sibling door cannot grow past the pin unhealed.

## F-CLR-REV-2 (m) -- the nested Tcb scan had no edge oracle

`caller_has_tcb_write_cap_for_vspace` replicates
`cspace_reaches_cnode`'s DFS predicate verbatim, but neither the
Tcb+WRITE match nor the CNode descent consulted the
`cap_edge_valid`/`cap_names_live_object` gates the top-level scan
and `ioport_ranges_for_root` carry -- a dead-edge Tcb+WRITE cap
parked in a child CNode still authorized the door's vspace decode
(the zombie-grant class F-CL-1 closed for IoPorts).

Heal: inside the slot loop, before the Tcb+WRITE match and before
any descent, each slot's cap is gated on
`!self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap)`
-> `continue`. A dead-edge cap can neither match the grant
predicate nor walk a subtree. `cap_edge_valid` takes and releases
its own `CDT.lock()` per cap, so the scan never holds CDT across
the `with_tcb_mut` latch -- preserving the ratified lock order
(CAP_SPACE -> CDT / CAP_SPACE -> latch, never CDT -> latch). The
DFS shape (visited bitmap, bounded stack, `MAX_CSPACE_WALK_DEPTH`,
`is_live_registered_root` descent oracle) and the function's
signature/contract are unchanged.

## F-CLR-REV-3 (n) -- the events journal dropped silently

`report.events` (`heapless::Vec<(CapType,u64,u8),256>`) was pushed at
8 sites via `let _ = report.events.push(...)` -- silent truncation
at the 256 bound, the same silent-drop class F-CL-6 healed in the
CNode drain.

Heal: the truncation is now named. `DestroyCspaceReport` carries a
new `pub events_dropped: usize` field (initialized `0` in
`empty()`), and every former `let _ =` site runs
`if report.events.push(...).is_err() { report.events_dropped += 1; }`
-- the journal still holds the first 256 frees in teardown-rank
order and the counter surfaces every drop beyond that bound. The
`(CapType::SharedFrame, obj_id, 5)` push literal sibling pins
needle is preserved verbatim.

## Records

- Corr pin `kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs`
  (9 tests: 3 healed-literal re-derivations + defect-pin verbatim +
  review-doc addendum + window scope + bookkeeping + live census +
  ASCII).
- lib.rs admits: `"r_corr_w25_fix_cap_lifecycle_rev"` in MODS
  (sorted), `"| corr-w25-fix-cap-lifecycle-rev |"` pair-adjacent
  after `"| rev-w25-fix-cap-lifecycle |"` in ROWS, and
  `pub mod r_corr_w25_fix_cap_lifecycle_rev;` at END with the
  successor_admits hatch.
- TRACK-U +1 END row `| corr-w25-fix-cap-lifecycle-rev |`.
- `.gitignore` negations:
  `!kernel/logs/corr-w25-fix-cap-lifecycle-rev/**/*.{log,txt}` plus
  the unbraced twins and
  `!kernel/logs/solo-integration/corr-w25-fix-cap-lifecycle-rev.cmd.txt`.
- Review doc append-only addendum
  `## Corrective addendum (corr-w25-fix-cap-lifecycle-rev)` closing
  F-CLR-REV-1..3 against their defect pins.
- Gate evidence in `kernel/logs/corr-w25-fix-cap-lifecycle-rev/`:
  suite.txt, rev-flip.txt, cargo-check.txt, abi-freeze.txt, fmt.txt.
