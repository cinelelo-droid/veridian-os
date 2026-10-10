# FIX-W25-CAP-LIFECYCLE -- heal leg for audit-cap-lifecycle

Lane `fix-w25-cap-lifecycle`, branch `fix/w25-cap-lifecycle`, PR base
`wave1/integration` tip `5a0163443` (the tip the audit merged into).

Audit doc: `docs/tracku/AUDIT_CAP_LIFECYCLE.md`. Ledger rows
F-CL-1..6 stay `OPEN` in `docs/tracku/AUDIT_FINDINGS.md` (reassigned
to this lane) -- the integrator flips them post-merge.

Heal pin module:
`kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs`.
Sidecar: `kernel/logs/solo-integration/fix-w25-cap-lifecycle.cmd.txt`;
gate logs `kernel/logs/fix-w25-cap-lifecycle/`.

All heals are minimal and reuse the existing oracles:
`cap_names_live_object` + `cap_edge_valid`/`cap_edge_valid_with` (the
same pair `lookup_slot_cap`, `object_referenced`, and the revoke sweep
consult), `resolve_dest_cnode`/`lookup_slot_cap` (the full cptr walk
COPY/MINT/RETYPE already take), the `cspace_reaches_cnode` DFS
(visited bitmap + `is_live_registered_root` domain boundary), and the
revoke sweep's `omitted`-arm accounting (`retained` +
`mark_orphan_work`).

## F-CL-1 (m) -- `ioport_ranges_for_root` gates on a live edge

The scan counted every top-level IoPort cap with no
`cap_edge_valid`/`cap_names_live_object` check, so a killed
delegation's grant stayed sticky across every
`recompute_ioport_ranges`. The scan now takes `CDT.lock()` once and
admits a cap only when it names a live object AND its derivation edge
still validates -- the same oracle `object_referenced` applies. A
dead-edge zombie yields no grant; the next recompute clears it.

## F-CL-2 (m) -- `insert_derived_cap` unwinds its edge on refusal

`derive_cdt_node` stamped the cap, then `insert_cap_slot(...)?`
propagated any refusal and left the derived node dangling (only
`device_claim`'s anchor cascade ever collected it). The call now
takes an error arm that `CDT.lock().revoke(node)`s the fresh edge --
the same rollback arm shape the retype/mint/copy and IPC-deposit
unwind sites carry. `insert_cap_slot`'s own `minted_edge` arm never
reaches `node` because the cap arrives already stamped.

## F-CL-3 (n) -- the live-gen tripwire covers the empty-slot arm

`insert_cap_slot` admitted `live_gen == None` (empty slot / dead
object) with any `object_gen` -- a corpse-cap install that would
occupy the slot while resolving to nothing. The gate is now uniform:
a registry-typed cap may only carry the generation the live object
reports (`live_gen != Some(cap.object_gen)` refuses). Non-registry
caps carry no registry slot to name; their `GEN_NONE` stamp is
unchanged. Bootstrap (`create_root_cspace`) and the caller-visible
surfaces (`test_materialize_object`, mint/copy/retype) always stamp
against a live object, so the strict gate admits every honest
install.

## F-CL-4 (n) -- MOVE/REVOKE resolve full cptr paths

Both verbs decoded `frame.rdi` as a flat `usize` root-slot index, so
a cap parked in a child CNode was unreachable by MOVE/REVOKE while
COPY/MINT/RETYPE resolved the whole path. The walk is factored into
`lookup_slot_cap_coords` (the `lookup_slot_cap` body plus the
containing `(cnode_id, slot)` it previously discarded):

- MOVE resolves its source through `lookup_slot_cap_coords(.., true)`
  and removes at the returned coordinates; the live-object +
  live-edge gates it applies are exactly the F-CNODE-1-9 checks the
  flat path ran inline.
- REVOKE resolves through `lookup_slot_cap_coords(.., false)` -- the
  live-object arm is off because revocation is the cleanup path for
  a cap whose edge still lives whatever its object became; the edge
  gate still applies. The existing sweep already removes dead-edge
  caps wherever they sit, so nested targets clean up identically.

Guard=0 radix-12 decodes slot `0..4095` identically to the old flat
index, so every top-level cptr (and the internal callers
`sched/mod.rs`, the door self-test) resolves verbatim. The door ABI
is unchanged: same registers, same cptr in RDI -- the syscall arms
pass it through untouched.

## F-CL-5 (n) -- the TCB-write probe scans the reachable tree

`caller_has_tcb_write_cap_for_vspace` scanned only top-level root
slots, so a nested Tcb+WRITE cap conferred no authority. The probe
now walks the caller's reachable cnode tree with the
`cspace_reaches_cnode` DFS shape -- visited bitmap over the registry,
`is_live_registered_root` domain boundary so a foreign root's subtree
is never scanned -- depth-bounded at `MAX_CSPACE_WALK_DEPTH`, the
same reach a nested cptr has through `resolve_dest_cnode`. The
per-cap predicate (Tcb + WRITE, bound-thread incarnation
revalidation, generation-exact vspace check) is unchanged.

## F-CL-6 (n) -- the CNode drain counts what it drops

`free_residual_object` pushed reclaim candidates into the 512-slot
`drained` vec with `let _ =`, silently under-reporting past the
bound. A named `drain_dropped` counter now tallies every failed push;
the count folds into `report.retained` (the same accounting the
revoke sweep's `omitted` arm applies), `mark_orphan_work()` flags the
orphan sweep that refinds every dropped candidate, and one
`[RECLAIM]` diagnostic names the count.

## Expected-red audit-side pins (integrator re-aims)

These `r_audit_cap_lifecycle` pins are anchored at audit BASE bytes /
the pre-heal census and are expected-red at this tip by construction
-- the integrator re-aims them post-merge:

- `defective_sites_verbatim_at_pin` -- the defect literals (e.g.
  `let _ = drained.push`, the `if let Some(live_gen)` arm, the flat
  `usize::try_from` decodes) are gone, which is the heal itself.
- `lexical_spine_recount` -- `space.rs` and `syscall/mod.rs` line
  counts moved with the heals.
- `census_re_derived_at_pin_point` -- TRACK-U/pub-mod/census cells
  re-derive at this lane's tip (the fix pin asserts the live values).

The six `defect_clN_*` pins flip green on the healed literals, which
is the gate that matters for this leg.
