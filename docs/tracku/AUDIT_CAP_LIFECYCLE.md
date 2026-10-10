# AUDIT_CAP_LIFECYCLE -- capability space lifecycle + object graph consistency

Lane: `w25-audit-cap-lifecycle` (record-only audit; zero kernel/src
production bytes landed).
Base: `8c70f7109c94e408bd2d8c2dcc48098ad8c35f59` (`wave1/integration` tip
at lane open).
Pinned by: `kernel/tests/r01a-host/src/r_audit_cap_lifecycle.rs`.
Method: full static read of `kernel/src/cap/**` (capability.rs, cnode.rs,
cdt.rs, untyped.rs, mod.rs, ipc_test.rs, transfer_policy.rs) plus the
lifecycle-relevant regions of `space.rs` (insert/lookup/mint/copy/move/
revoke/retype/destroy/reclaim/orphan/IPC-deposit/TCB-binding) and the
`SYS_RETYPE`, `SYS_CNODE_COPY|MINT|MOVE|REVOKE`, `SYS_SIGNAL` arms of
`kernel/src/syscall/mod.rs`.

**VERDICT: 0c / 0M / 2m / 4n -- the capability lifecycle core is heavily
hardened by prior lanes (generation-exact handles, CDT edge validity,
funnel-parity inserts, all-or-nothing IPC deposit, abortable retype,
ranked reclaim): no critical or major defects stand at the base. Two
m-grade latent gaps: (m) `ioport_ranges_for_root` counts `IoPort` caps
without `cap_edge_valid`, so dead-edge zombie caps in top-level slots
keep granting `allowed_io_ranges` past the delegation's death
(revocation-leak class); (m) `insert_derived_cap` leaks its freshly
derived CDT node when `insert_cap_slot` fails -- the only
derive-and-install site without edge-revoke on the error arm (masked
today by `device_claim`'s anchor-cascade unwind). Four n-grade recorded
bounds/gaps round out the set.**

## Census

`kernel/src/cap/` totals 19,661 lines across 8 files: space.rs 17,720,
capability.rs 685, cdt.rs 532, untyped.rs 255, cnode.rs 248, mod.rs 179,
ipc_test.rs 33, transfer_policy.rs 9. The audit read capability.rs,
cnode.rs, cdt.rs, and untyped.rs in full; in space.rs it covered the
RegistrySlot/generation machinery, `insert_cap_slot` funnel, cptr walk
(`lookup_slot_cap`), `retype_into_slot` + `abort_retype`,
`resolve_dest_cnode`/`resolve_source_grantable`, `dest_cnode_root_packed`
+ `delegation_binding_gate`, copy/mint/move/revoke slots, IPC deposit
plan + commit legs + window machinery, `destroy_cspace_with` Phases 1-4,
`free_residual_object`/`free_untyped_object`/`free_frame_object`/
`free_vcpu`/`free_vm`/`free_gmem`/`free_dma_domain`/`free_sharedframe`,
`reclaim_pins`/`object_referenced(*)`/`slot_matches_handle`/
`has_live_child_with_parent`, `orphan_sweep`, the pending-reclaim queue
and claim path, and the TCB/notification binding surface; in
`kernel/src/syscall/mod.rs` it covered the RETYPE and CNODE_* door arms
plus `recompute_ioport_ranges`.

## Prior-lane boundaries honored

F-UR-*/F-UR-REV-* (untyped retype carve/abort/quota) -- merged, not
re-reported. F-PC-1..5 (pmm detector coverage) -- fix lane in flight,
not re-reported. F-CNODE-1-* (pool allocator, CDT generation reuse,
registry-slot generation stamping, retype product parentage) -- merged.
F-CS-1..3 (CDT alloc parking, F-CS-2 insert-before-remove) -- merged.
F-CFX-REV-* (free-node accounting) -- merged. F-CAP-1-* (destroy-cspace
reachability, recorded bounds F-CAP-1-7/F-CAP-1-8, F-CAP-1-6 PMM-free
ordering) -- merged. F-EXP-REV-1 (phantom-collapse cascade) -- merged.
F-TCB-1-4 / F-SCH-1-* / F-MEM-REV-1-1 (incarnation-exact bindings,
generation-exact VSpace mapping records) -- merged. `w25-audit-pmm-cdt`
certified CDT machinery and registry generations as honest negatives;
the findings below are the surviving gaps on top of those merged
classes.

## Severity legend

- `c` critical: exploitable memory-safety or privilege violation on a
  production path today.
- `M` major: real defect with a production-visible effect, no fix in
  flight.
- `m` minor: verified defect whose current impact is bounded, masked,
  or latent -- fix in normal order.
- `n` note: recorded bound, contract asymmetry, or hygiene gap worth a
  ledger row but not a fix lane on its own.

## F-CL-1 -- m: `ioport_ranges_for_root` counts caps without `cap_edge_valid`

**Site:** `kernel/src/cap/space.rs:12716-12738` (the scan loop at
12722-12733); consumer `recompute_ioport_ranges` at
`kernel/src/syscall/mod.rs:8889-8901`; cached grant lives in
`tcb.allowed_io_ranges` (`kernel/src/sched/tcb.rs:630` region).

**Mechanism.** `ioport_ranges_for_root` walks the top-level slots of a
root CNode and counts every `cap.cap_type == CapType::IoPort` cap it
finds, decoding `(end << 16) | start` straight out of `object_ref`. It
performs no `cap_edge_valid` and no `cap_names_live_object` check. That
makes it the only cap-consuming scan that still counts a cap whose CDT
edge is dead -- a zombie.

**Failure sequence.** Zombies are produced whenever an edge dies outside
the two global sweeps (`revoke_cap_in_slot`, `destroy_cspace_with`
Phase 2b). The standing producer is the standalone `orphan_sweep`:
`free_residual_object`'s CNode arm (`space.rs:16135+`) drains the dead
CNode's contents and revokes each drained cap's edge (`mark_deleted` /
`revoke`), which kills the whole subtree -- including derived children
installed in *foreign* CNodes (e.g. an IoPort cap that was IPC-deposited
to another domain's top-level slot, anchored under an edge that lived in
the drained CNode). `orphan_sweep` runs on its own drain points
(`space.rs:1685`, `1846`, `6629`) with no cap sweep after it, so the
foreign child cap stays resident with a dead edge. Every door refuses
it (`lookup_slot_cap` gates on `cap_edge_valid`) -- but the next
`recompute_ioport_ranges` still counts it into `allowed_io_ranges`.

**Conditioned impact.** The killed delegation keeps authorizing port
I/O: `tcb.allowed_io_ranges` is the cached grant the I/O gate consults,
and every recompute re-derives it from the zombie verbatim -- the stale
grant is *sticky* until some unrelated revoke/destroy sweep happens to
clear the foreign slot. Bounded in the small: the zombie must sit in a
top-level slot, the scan is documented non-recursive (F-CAP-1-7), and
the grant only ever names ranges the cap legitimately carried -- a
dead-delegation leak, not an escalation. Still a true revocation-leak:
authority survives the revocation that killed it, and the fix is a
one-line predicate.

**Proposed correction.** In `ioport_ranges_for_root`, skip any cap for
which `cap_edge_valid`/`Self::cap_edge_valid_with(&cap, &cdt)` fails
(take `CDT.lock()` once outside the slot loop, same pattern
`object_referenced` uses at `space.rs:17056-17074`). Optionally also
sweep-and-remove the zombie slot so the slot itself is reclaimed.

**Confidence:** high -- the missing predicate is verbatim-verified in
source; the zombie-production path (orphan-sweep CNode drain -> foreign
subtree edges die, no sweep follows) is mechanism-verified.

## F-CL-2 -- m: `insert_derived_cap` leaks its derived CDT node on insert failure

**Site:** `kernel/src/cap/space.rs:4061-4074` (`insert_derived_cap`),
called by `install_claim_slot` (4080) under `device_claim` (4205+).

**Mechanism.** `insert_derived_cap` runs `Self::derive_cdt_node(
anchor_node, anchor_gen)` -- which allocates and validates a CDT node --
stamps it onto the cap, then calls `insert_cap_slot`. If
`insert_cap_slot` returns `Err`, the function propagates the error
*without revoking the node*. Every sibling site unwinds the edge it
derived: `retype_into_slot`'s covered arm revokes on insert failure
(`space.rs:3469-3477`), the plain arm revokes `new_cap.cdt_node`
(3500-3512), `mint_cap_to_cnode_slot`/`copy_cap_to_cnode_slot` revoke on
insert error (the F-CS-2 rollback), and `deposit_ipc_caps_plan_leg`
unwinds every `derived_nodes` entry on any failure (13294-13326).
`insert_derived_cap` is the lone outlier.

**Failure sequence.** `derive_cdt_node` succeeds; `insert_cap_slot`
fails (slot occupied, slot out of range, funnel tripwire); the derived
node stays `allocated + valid`, referenced by no cap, forever -- nothing
ever revokes it.

**Conditioned impact.** Today the defect is masked: the only caller is
the claim window install loop, and `device_claim` unwinds a failed
install by revoking the anchor slot (`space.rs:4508`), whose subtree
cascade collects the leaked node. The leak is real the moment any
caller uses `insert_derived_cap` without an anchor cascade, or a claim
failure path can't reach `revoke_cap_in_slot`. Each occurrence would be
a permanent CDT-node leak; `MAX_CDT_NODES` is 6144, so the exhaustion
vector is global delegation failure.

**Proposed correction.** Mirror the retype arm:
```rust
if let Err(err) = self.insert_cap_slot(cnode_id, slot, cap.clone()) {
    CDT.lock().revoke(node);
    return Err(err);
}
```

**Confidence:** high -- the missing revoke is verbatim-verified; impact
honestly conditioned latent today.

## F-CL-3 -- n: `insert_cap_slot` live-gen tripwire admits corpse caps on empty slots

**Site:** `kernel/src/cap/space.rs:2601+` (`insert_cap_slot`), the
`live_gen` check at ~2612-2632.

**Mechanism.** The stale-generation tripwire refuses insert only when
`registry_live_generation` returns `Some(gen)` and `gen !=
cap.object_gen`. When the named registry slot is *empty* (the object
died), `live_gen` is `None` and the check is skipped -- the cap installs
verbatim, gets a fresh CDT edge from `ensure_root_cdt_node`, and sits in
the slot as a corpse: `cap_names_live_object` fails it at every lookup,
but the slot reads occupied and `destination_slot_is_empty` refuses
re-use until the corpse is itself revoked.

**Conditioned impact.** Unreachable in production today: an object dies
only when every live-edge cap naming it is gone (`object_referenced`
requires a valid edge), so a production cap that names a dead instance
always carries a dead edge and would be removed by the sweeps before it
could be re-installed. Reachable via `#[cfg(test)]` surfaces
(`test_insert_cap`/`test_materialize_object`). The gap is a latent
funnel hole: any future door that hands an untrusted `object_gen`
(deserialization, cross-space import) mints a zombie slot resident that
blocks re-use. Recorded as a note since current production impact is
none.

**Proposed correction.** For registry-typed caps, refuse insert when
`live_gen != Some(cap.object_gen)` -- i.e. extend the tripwire to the
empty-slot arm (a cap naming a non-existent object has no business
occupying a slot).

**Confidence:** high on mechanism; production-unreachable today, hence n.

## F-CL-4 -- n: MOVE/REVOKE decode the cptr as a flat root slot index

**Site:** `kernel/src/cap/space.rs:12623` (`usize::try_from(
source_cptr)` in `move_cap_between_slots`) and `12749` (`target_cptr` in
`revoke_cap_in_slot`); the door arms pass the raw register
(`syscall/mod.rs:3756-3799`, `3801-3850`, comments "(root CNode slot)").

**Mechanism.** COPY, MINT, RETYPE, and the IPC window doors all resolve
full cptr paths through `lookup_slot_cap`/`resolve_dest_cnode` -- a cap
parked inside a child CNode is addressable. MOVE and REVOKE instead run
`usize::try_from` and index the *root* CNode directly: a nested cptr can
never name a MOVE source or a REVOKE target. With the global
`guard=0, radix=12` layout a top-level cptr equals its slot index, so
the flat decode is correct for top-level caps; a nested cptr decodes to
an out-of-range index and fails closed.

**Conditioned impact.** Contract asymmetry, not a confusion: deep cptrs
fail closed, never resolve to a wrong slot (a nested-path cptr value is
always >= 4096 for radix-12 roots, i.e. out of range). The real cost is
reachability -- a delegated subtree whose anchor sits inside a child
CNode cannot be revoked or moved by these verbs at all; the domain owner
must keep a top-level cap to the anchor to retain kill authority.
Recorded bound; n.

**Proposed correction.** If nested revocation is desired, resolve the
cptr through `lookup_slot_cap` and apply the revoke to the looked-up
cap's `cdt_node`/`cdt_gen` (the sweep machinery is already global); keep
the flat decode documented otherwise.

**Confidence:** high on mechanism; deliberately-contracted asymmetry, n
by calibration.

## F-CL-5 -- n: `caller_has_tcb_write_cap_for_vspace` scans top-level slots only

**Site:** `kernel/src/cap/space.rs:14365-14418` (the loop at
14376-14416 reads `root_cnode.get(slot_idx)` for
`0..root_cnode.num_slots()`).

**Mechanism.** The vspace-decode authorization looks for a `Tcb` cap
carrying `WRITE` whose bound thread still owns `target_vspace`
generation-exactly -- but only among the caller's *top-level* root
slots. A TCB+WRITE cap parked in a child CNode of the caller's own
cspace is invisible to the scan.

**Conditioned impact.** Fail-closed: a nested TCB+WRITE cap fails to
authorize an operation the caller legitimately holds -- the door
refuses, never grants. Functional bound only; n.

**Proposed correction.** If nested TCB caps are meant to authorize,
walk the reachable cnode tree (the bounded `cspace_reaches_cnode` DFS
shape) instead of indexing the root.

**Confidence:** high; conservative direction.

## F-CL-6 -- n: `free_residual_object` CNode drain truncates candidates at 512 silently

**Site:** `kernel/src/cap/space.rs:16144` (`drained` is
`heapless::Vec<(CapType, ObjectHandle), 512>`) and the push at 16200
(`let _ = drained.push(...)`).

**Mechanism.** Draining a freed CNode pushes each drained cap's
`(cap_type, object_handle)` into `drained` for reclaim-candidate
collection; the push discards overflow. A CNode holds up to
`1 << MAX_CNODE_RADIX_BITS` = 4096 caps, so a fat drained CNode silently
drops up to ~3584 candidates.

**Conditioned impact.** Not a silent loss of objects: `mark_orphan_work`
fires whenever `drained` is non-empty (`space.rs:16772-16774`), and the
orphan sweep's registry-wide scan refinds every object the dropped
candidates named (they are orphans -- their only references were the
drained caps). The cost is a deferred-reclaim bound plus a miscount in
the drain's own accounting; the report's candidate set is silently
smaller than reality. n.

**Proposed correction.** Size `drained` to `1 << MAX_CNODE_RADIX_BITS`
(4096) or count push failures into `DestroyCspaceReport` so the
truncation is visible.

**Confidence:** high; the sweep fallback makes it a bound, not a leak.

## Coverage / limitations

| Surface | Coverage | Result |
| --- | --- | --- |
| `capability.rs` (mint rights mask, badge sub-range, authored record) | full read | clean -- F-CL-2..4 verified sound; honest negatives 1-3 |
| `cnode.rs` (pool allocator, free/coalesce, Drop) | full read | clean -- prior-lane F-CNODE-1-10 guard holds |
| `cdt.rs` (revoke/mark_deleted/generations/alloc-free) | full read | clean -- F-CNODE-1-2/F-CS-1/F-CFX-REV-4 hold |
| `untyped.rs` (retype carve arithmetic) | full read | clean -- checked math, alignment gate |
| `space.rs` insert/lookup/mint/copy/move/revoke/retype | deep read | F-CL-3/F-CL-4 recorded; funnel verified |
| `space.rs` destroy/reclaim/orphan/pending-reclaim | deep read | F-CL-1/F-CL-6 recorded; machinery verified |
| `space.rs` IPC deposit + window + TCB/notification binding | deep read | clean -- all-or-nothing + in-hold revalidation |
| `syscall/mod.rs` cap doors (RETYPE, CNODE_*, SIGNAL, ioport recompute) | deep read | F-CL-1/F-CL-4 recorded |
| `space.rs` virtio/dma-domain door interiors, gmem/sharedframe map paths | sampled (window consult + free arms) | no defects surfaced in sampled arms |
| `space.rs` device-claim plumbing (`device_claim`/`install_claim_slot`) | deep read | F-CL-2 recorded (masked by anchor cascade) |
| Runtime/behavioral evidence | host-pin audit only | findings are source-mechanism verified, not executed |
| Sched/mm internals beyond the cap-binding surface | out of scope | bindings audited where they cross the cap graph |

## Recommended fix order

1. F-CL-1 -- add the edge-valid predicate to `ioport_ranges_for_root`
   (one-line class fix; kills the stale-grant channel).
2. F-CL-2 -- revoke the derived node on `insert_derived_cap` insert
   failure (one-line symmetry fix; kills the latent CDT leak).
3. F-CL-3 -- extend the `insert_cap_slot` tripwire to empty registry
   slots (defense-in-depth).
4. F-CL-4/F-CL-5 -- recorded bounds; fix only if nested-cap reachability
   becomes a requirement.
5. F-CL-6 -- bound the drain vec or count the truncation.

## Honest negatives (verified good)

1. **Generation-exact identity end-to-end.** `slot_matches_handle`
   (space.rs:17007), `cap_names_live_object`, `live_handle`, and
   `CDT::is_valid_at` (cdt.rs:352) gate every resolve, pin, and free on
   the full (table, index, generation) triple. A stale `object_ref` or
   recycled CDT node id can never resolve to the next occupant. Priority
   class (1) covered.
2. **Rights never widen.** `mint()` intersects `self.rights` with
   `new_rights` (capability.rs:524); `Authority` is unconditionally
   non-delegable (474-475); IoPort/Interrupt sub-range containment +
   inverted-range rejection + authored-record upper-dword preservation
   (483-519); `created_cap_rights` intersects R/W/G with the authorizing
   untyped cap and grants EXECUTE only per family mask (342-348);
   `insert_cap_slot` bans EXECUTE on Vm/DmaDomain/SharedFrame and
   constrains Authority to R|W. Class (3) covered.
3. **CDT revoke is total and generation-safe.** Iterative post-order
   with `[u16; MAX_CDT_NODES]` worklists (cdt.rs:206+), `mark_deleted`
   tombstone keeps the parent anchor for live children (327+), free
   bumps generation and parks retired heads (F-CS-1 documented). Class
   (2) covered at the tree level.
4. **IPC deposit is all-or-nothing.** Full per-cap validation before
   any slot write; CDT-prep rollback revokes every prepared node;
   commit-time revalidation is generation-exact under the same
   `CAP_SPACE -> THREADS` hold; `resolve_ipc_window` re-reads and
   re-validates `destination_slot_is_empty` per slot inside the commit
   hold (space.rs:13561-13579). `receiver.insert` bypasses
   `insert_cap_slot` by design -- the deposited cap is a verbatim clone
   of a funneled source under gen-exact revalidation, so funnel
   invariants hold by construction (F-CAP-1-12). Classes (5)/(6)
   covered.
5. **Retype is abortable end-to-end.** Quota + coverage + capacity all
   checked before the watermark moves; `pre_watermark` restored and the
   minted object cleared on every post-carve failure via `abort_retype`;
   the product edge derives under the authorizing untyped cap's own edge
   (F-CNODE-1-1), so `CNODE_REVOKE` on the untyped is total over its
   products (space.rs:3161-3514). `untyped.retype` uses checked
   arithmetic and a base-alignment gate. Classes (4)/(5) covered.
6. **MOVE is insert-before-remove** and confined:
   `destination_cnode_allows_insert` WRITE gate, `delegation_binding_gate`
   OwningRoot confinement, failure order leaves the source slot intact
   (F-CS-2).
7. **Revoke holds one CDT guard across revoke+sweep** and sweeps
   dead-edge caps globally; reclaim candidates are generation-exact and
   re-verified at free time (`slot_matches_handle`); retained objects
   flag orphan work rather than silently standing (REV-03/REV-09).
8. **TCB/notification bindings are incarnation-exact** -- bound pairings
   carry `(idx, generation)`; `clear_bound_notification_for_thread`,
   `clear_bound_pairing_of_notification`, `unbind_tcb_object_if_bound_to`,
   and the post-erase sweep all re-validate before clearing, and
   `CAP_SPACE` is taken with no scheduler locks held (documented at
   space.rs:14990+ and scheduler.rs:4991+).
9. **Destroy/teardown is ranked, gated, and fail-closed** -- TCB refuse,
   `dma_domain_teardown_preflight`, `park_preflight` latch discipline
   with `release_preflight_latches` rollback, `unmap_frame_translations`
   three-state VSpaceRegistration with fail-closed retain, PMM-free
   ordering (F-CAP-1-6, F-CAP-REV-1-2).
10. **Root-self revoke is authorized self-harm, not a leak** --
    `SYS_CNODE_REVOKE` on `ROOT_SELF_SLOT` kills the caller's own cspace
    edge (and the TCB's `cspace_root` shares it), matching seL4
    semantics: the caller used its own authority to kill its own tree.
11. **Pending-reclaim queue is generation-deduped and purge-on-free**
    (`enqueue_pending_reclaim`/`purge_pending_reclaim`/`unclaim_reclaim`,
    space.rs:1259-1368); stale work entries self-drop at revalidation.
12. **`dest_cnode_root_packed` foreign-containment** refuses delegation
    into a cnode reachable from more than one foreign root --
    conservative (recorded bound F-CAP-1-8 analog).

## Gates

- `cargo test --lib r_audit_cap_lifecycle` (host harness, expected-red
  `defect_*` pins asserting healed states).
- `bash tools/check-abi-freeze.sh` (record-only lane touches no ABI).
- `rustfmt` on the pin module; authored files US-ASCII.
- Verbatim gate tails in
  `kernel/logs/solo-integration/audit-cap-lifecycle.cmd.txt`.
