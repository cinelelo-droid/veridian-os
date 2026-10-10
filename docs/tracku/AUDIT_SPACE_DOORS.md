# AUDIT_SPACE_DOORS -- record-only deep static audit of kernel/src/cap/space.rs door interiors

Lane `w25-audit-space-doors`, branch `lane/w25-audit-space-doors`, audited base
`d298fd2956fd2bb12763ed02c943ca9441116636` (the `origin/wave1/integration` tip the
lane rides on; the authored window above it is records-only).

* Scope: the `create_*`/`derive_*`/`grant_*`/mint/copy/move door-arm interiors of
  `kernel/src/cap/space.rs` (17,913 lines -- `vm_create`, `dma_domain_*`,
  `vcpu_create`, `vm_derive_gmem`, `sharedframe_*`, `ioport_*`, `irq_*`,
  endpoint/notification/cnode/tcb/frame provisioning arms), the cap
  lookup/decode/guard predicate chain feeding them
  (`lookup_slot_cap_coords`, `resolve_dest_cnode`, `cap_edge_valid*`,
  `cap_names_live_object`, `cspace_reaches_cnode` and its nested-DFS cousins,
  `caller_has_tcb_write_cap_for_vspace`), the registry object alloc/commit
  windows, `dma_ref_count` pairing inside them, and the error-unwind paths
  between preflight and commit. 1 file, 17,913 lines deep-walked;
  `kernel/src/syscall/mod.rs` door wrappers, `kernel/src/dma_domain.rs` and
  `kernel/src/virtio/handoff.rs` bound constants consulted for provenance.
* Verdicts: `0c / 0M / 3m / 3n` -- F-SD-1 (m) pre-insert refusal arms inside two
  derive-then-insert doors leak the stamped CDT node on `Err` paths that run
  *before* the named `insert_cap_slot` site is even reached (the
  F-CL-2/F-CLR-REV-1 mechanism on adjacent, unhealed arms); F-SD-2 (m)
  sharedframe_map's claim-commit unwind drains SLPT/FL hardware twins with
  `let _ =` discards -- a failed drain leaves a live DMA translation keyed to a
  tuple the ledger never recorded (the F-DMA-4 zombie-translation class on a
  different door); F-SD-3 (m) sharedframe_dma_widen +
  `narrow_shared_dma_claim` drain-then-replant legs discard drain failures and
  absorb every non-`PermissionDenied` replant error while `replanted += 1`
  counts the ledger hit, not the hardware result -- the door reports `Ok`
  while the SLPT/FL rows diverge from the restamped ledger (silent over-grant
  on the narrow arm); n-class F-SD-4..6 (device_claim's anchor re-read `ok_or`
  arm skips the anchor subtree rollback the door's own atomicity contract
  documents; `create_root_cspace`'s mid-door `?` orphans earlier
  untyped/PMM allocations; irq/msi/dma-attach unwind legs discard RTE-revert,
  route-release and deprogram results leaving armed hardware residue
  beside a removed/absent record).
* Findings F-SD-1..6 recorded Status OPEN in `docs/tracku/AUDIT_FINDINGS.md`
  `### w25-audit-space-doors`; `| audit-space-doors |` is the TRACK-U END row;
  the contract sidecar `kernel/logs/solo-integration/audit-space-doors.cmd.txt`
  rides the lane window.

## Findings

Confidence column: high = the mechanism was verified in source at the cited
lines (the defected text is reproduced); reachability conditioning is stated
per row.

### F-SD-1 (m) -- pre-insert refusal arms inside `vcpu_create`/`sharedframe_derive` leak the stamped CDT edge

Sites: `kernel/src/cap/space.rs:8064-8073` (`vcpu_create`) and
`kernel/src/cap/space.rs:8514-8521` (`sharedframe_derive`).

In `vcpu_create` the door derives the child edge first:

```rust
let (cdt_node, cdt_gen) = Self::derive_cdt_node(caller_root_edge, vcpuid)
    .map_err(VmmError::CapSpace)?;
// "Registry capacity first" -- the comment claims this ordering but the
// derive above already minted the CDT child.
if !self.vcpus.iter().any(|s| s.object.is_none()) {
    return Err(VmmError::RegistryFull("vcpu table"));   // :8069 -- edge leaks
}
let vm = self.vms[(vm_id - 1) as usize]
    .object
    .as_mut()
    .ok_or(VmmError::VmNotFound)?;
vm::provision_vcpu_state(vm)?;                           // :8073 -- edge leaks
let vcpu_handle = self.alloc_vcpu(VcpuObject { ... })?;  // :8095 -- edge leaks
```

`derive_cdt_node` allocates the CDT node up front; three `Err` arms between
it and the `insert_cap_slot` call at :8110 return with the node minted and
unreferenced -- the `F-CS-2` rollback inside `insert_cap_slot` only covers
edges minted *in that call*, so nothing reclaims it. Same story in
`sharedframe_derive`: `derive_cdt_node` at :8514, then
`self.alloc_sharedframe(SharedFrameObject::new(...)).map_err(VmmError::CapSpace)?`
at :8518-8521 propagates `RegistryFull`/`CapSpace` with the stamped edge live.

* Boundary: F-CLR-REV-1's five named sites are the *insert* arms of these
  same doors (`:5792/:5911/:8067/:8139/:8492`), healing on
  `corr-w25-fix-cap-lifecycle-rev`. These are distinct refusal arms in the
  same two doors -- a site-local heal at the `insert_cap_slot` call leaves
  them live; a "derive last" heal covers them. Named for the corr lane's
  verification.
* Impact: an orphaned, allocated CDT node per call -- MAX_CDT_NODES=6144
  exhaustion vector, identical mechanism to F-CL-2/F-CLR-REV-1. `RegistryFull`
  and `provision_vcpu_state` failures are reachable without kernel-bug
  preconditions (a full vcpu table / exhausted provisioner), closer to live
  than the named insert arm itself.
* Fix: move `derive_cdt_node` to immediately before `insert_cap_slot` (after
  every fallible check and allocation), matching the comment's own ordering
  claim; alternatively revoke `cdt_node` on every post-derive `Err` arm.
* Confidence: high -- the arm sequence is verbatim above.

### F-SD-2 (m) -- sharedframe_map claim-commit unwind discards iommu drain results

Sites: `kernel/src/cap/space.rs:9085, 9173, 9178, 9264, 9280`
(`sharedframe_map`).

The door plants the SLPT row (`map_domain_iova`) and, on `iommu-program`
builds, the FL twin (`map_domain_fl`) through the first still-assigned member
of the recorded device-set. Each fallible arm then drains best-effort:

```rust
// A half-planted range is drained best-effort -- nothing stays mapped
// unrecorded.
let _ = crate::iommu::unmap_domain_iova(did, crate::iommu::Iova(gpa), leaf_size);   // :9085
// A half-planted pair is drained best-effort -- nothing stays recorded
// without its twin.
let _ = crate::iommu::unmap_domain_fl(did, crate::iommu::Gpa(gpa), leaf_size);    // :9173
let _ = crate::iommu::unmap_domain_iova(did, crate::iommu::Iova(gpa), leaf_size); // :9178
// ... and in the `domain.mappings.push` full-Err arm:
let _ = crate::iommu::unmap_domain_iova(crate::iommu::DmaDomainId(did), ...);     // :9264
let _ = crate::iommu::unmap_domain_fl(crate::iommu::DmaDomainId(did), ...);       // :9280
return Err(VmmError::InvalidMapping("bound dma domain mapping table full"));
```

Every discard is unconditional. A failed drain (manager/backend error, not
`UnsupportedMapping`/`DomainNotFound`) leaves the hardware row planted while
the door returns `Err` *before* the claim ledger row commits -- the
docstring's "nothing stays mapped unrecorded" is the exact state the discard
can produce.

* Boundary: F-DMA-4/F-OWN-01 named `dma_domain_unmap`'s teardown drain, which
  was healed to drain-first-propagate (see `drop_shared_dma_record` :11429's
  `drained = false` arm keeping the row). These sites are different doors in
  the same file -- the propagated-drain contract never reached the map-door's
  refuse arms.
* Impact: a live second-level (and possibly first-level) DMA translation
  keyed by `(iova|gpa, len)` with no ledger row -- `dma_domain_unmap` can no
  longer reach it by tuple, and only the domain's free sweeps it. For the
  domain's remaining life, an assigned device can DMA into a frame the caller
  was told was never mapped -- fail-open. Conditioned on an actual
  `iommu-program` backend drain failure (unreachable in host builds).
* Fix: propagate the drain result (`map_iommu_error`-style) or keep the claim
  row and mark it drain-pending, mirroring `drop_shared_dma_record`'s healed
  shape.
* Confidence: high for the discard; conditioned on backend drain failure.

### F-SD-3 (m) -- `sharedframe_dma_widen`/`narrow_shared_dma_claim` drains and replants absorb failure while `replanted` counts the ledger hit

Sites: `kernel/src/cap/space.rs:10602` (`let _ = unmap_domain_iova`),
`kernel/src/cap/space.rs:10659` (`let _ = unmap_domain_fl`) inside
`sharedframe_dma_widen`, and `kernel/src/cap/space.rs:11705, 11751` inside
`narrow_shared_dma_claim`.

The ledger is restamped to the new perm word first (`update_install_dma_perms`
/ the `domain.mappings[idx].perms` rewrite), then each live install's
hardware twin is drained and replanted at the new word:

```rust
// Drain then replant at the widened word ...
let _ = crate::iommu::unmap_domain_iova(did, crate::iommu::Iova(old_row.iova), old_row.len);
// ... then for each recorded member:
match crate::iommu::map_domain_iova(...) {
    Ok(()) => break,
    Err(crate::iommu::IommuError::PermissionDenied) => continue,
    Err(_) => break,   // every other error silently abandons the replant
}
// ... counted regardless:
if row_found { replanted += 1; }
```

A drain failure leaves the OLD row planted; the replant then meets
`AlreadyMapped` (or any backend error) and `Err(_) => break` gives up
silently. `replanted += 1` keys on `row_found` -- a ledger hit -- not on any
member actually replanting, so `Ok(count)` is returned for rows whose
hardware state never moved.

* Impact: ledger/hardware divergence reported as success. On the narrow arm
  (`narrow_shared_dma_claim`, driven by `sharedframe_protect` demotion) a
  stale row keeps the OLD, wider perms -- a device retains DMA rights the
  ledger believes demoted (over-grant, the fail-open direction). On the widen
  arm the stale row is narrower than the ledger (fail-closed for security,
  silent availability loss). Either way the door lies about its effect.
  Conditioned on an iommu-program backend and a mid-door drain/replant
  failure.
* Fix: propagate drain errors; count `replanted` only on an observed
  successful replant (or return a partial-progress error); on a failed drain,
  keep the ledger's old word so record and hardware stay coherent.
* Confidence: high for the mechanism (verbatim `let _ =` and `break` arms);
  the over-grant leg additionally needs a failed narrow-drain.

### F-SD-4 (n) -- `device_claim`'s anchor re-read arm returns `Err` without revoking the installed anchor

Site: `kernel/src/cap/space.rs:4514-4519`.

```rust
if let Err(err) = self.insert_cap_slot(caller_root.object_ref, anchor_slot, anchor_cap) {
    return Err(ClaimError::CapPlumbing(err));   // insert failed -- nothing committed
}
let anchor = self
    .cnode(caller_root.object_ref)
    .and_then(|cnode| cnode.get(anchor_slot))
    .ok_or(ClaimError::CapPlumbing("claim anchor slot lost after install"))?;  // <- asymmetric
```

If the post-install re-read fails, the door returns `Err` with the installed
Authority anchor cap still in the caller's root slot and its root CDT edge
armed -- every *other* post-anchor arm unwinds the anchor subtree
(`revoke_cap_in_slot` at :4548/`bind_failed`/grant arm). The claim's
atomicity contract ("every fallible check runs before the first mutation; a
mid-install failure revokes the anchor subtree") is violated on exactly this
arm.

* Impact: latent. The arm is unreachable in practice -- `insert_cap_slot`
  just committed `anchor_slot` into the same `cnode` under the same
  `CAP_SPACE` hold, so the get cannot miss today. It matters if the cnode
  identity or aliasing model ever makes the re-read fallible (e.g. a cnode
  resolved by handle rather than id). Severity n, confidence high for the
  asymmetry.
* Fix: `revoke_cap_in_slot(caller_root.id, anchor_slot)` on this arm, or fold
  the re-read into `insert_cap_slot`'s returned value so the arm cannot
  exist.

### F-SD-5 (n) -- `create_root_cspace`'s mid-door `?` orphans earlier untyped/PMM allocations

Site: `kernel/src/cap/space.rs:2975-3052` (bootstrap arm).

The bootstrap door allocates a sequence of untyped objects and PMM pool
blocks and installs their caps with `insert_cap_slot(..)?` one at a time. A
mid-sequence `?` returns with the earlier registry objects still allocated
and no cap naming them -- the door has no rollback for its own earlier
commits. `alloc_object` bumps the slot generation at allocation, so the
stranded objects occupy their registry slots permanently (a boot retry would
allocate again rather than reusing).

* Impact: n. The insert arms are unreachable in practice today -- the
  destination is a fresh root CNode (slots provably empty), each cap is minted
  at live generation (the `F-CL-3` tripwire cannot fire) and the curated
  rights masks pass the funnel gates. The defect is the absent unwind
  contract, not a live path; it costs correctness margin in a door whose
  siblings have earned rollback.
* Fix: either collect the minted caps and install them in one terminal pass,
  or roll back allocated objects on the `Err` arms (the vcpu_create door
  shows the shape).
* Confidence: high for the absent-rollback mechanism; latent reachability.

### F-SD-6 (n) -- irq/msi unwind legs discard RTE-revert and route-release results

Sites: `kernel/src/cap/space.rs:5088`
(`unwind_irq_control_binding`'s `let _ = configure_irq_shaped` revert),
`kernel/src/cap/space.rs:5417, 5439, 5454` (`let _ = release_msi_route`
inside `interrupt_msi_bind`'s unwind arms), and
`kernel/src/cap/space.rs:7534, 7570` (`let _ =
detach_and_deprogram_device` inside `dma_domain_attach_device`'s
two post-commit unwind arms).

On a post-commit refusal (mint failure, claim-bind failure, RTE program
failure, domain-record commit failure) the door removes the
`BOUND_INTERRUPTS`/attachment ledger entry and then discards the
hardware revert result; in the attach door a failed deprogram leaves
the device programmed into the domain context with no ledger record. A failed revert leaves the vector's
RTE/MSI route armed toward a notification/claim the ledger no longer names
-- the same "armed hardware beside removed record" residue as F-SD-2, one
subsystem over. Bounded: the reverted shape is masked+fixed and the dedupe
key (line/claim) blocks re-acquisition until the residue is noticed.

* Impact: n -- needs a mid-door error AND a hardware revert failure; the
  surviving route delivers to a masked/fixed shape or a dead claim, not to
  an attacker-chosen target. Still a silent divergence a subsequent bind
  cannot see through the ledger.
* Fix: log the failed revert (`serial_println`, matching `drop_shared_dma_
  record`'s residue print) or record a retry marker; keep the registry entry
  drain-pending instead of dropping it.
* Confidence: high for the discard; latent on backend failure.

## Coverage / limitations

| Surface | Depth | Result |
|---|---|---|
| `lookup_slot_cap_coords`/`cptr_extract`/`cptr_has_remaining_bits` decode chain | full | clean (generation+edge gated, checked_add, depth-8 bound, CNode-only leftover descent) |
| `insert_cap_slot` funnel (tripwire, EXECUTE ban, Authority mask, F-CS-2 minted-edge rollback) | full | clean |
| `resolve_dest_cnode`/`resolve_source_grantable`/`lookup_slot_cap_gated` | full | clean (dead_cap gate applies to all door lookups) |
| `dest_cnode_root_packed`/`cspace_reaches_cnode` foreign-root scan | full | documented bound (no edge-liveness recheck; conservative direction) |
| `caller_has_tcb_write_cap_for_vspace` | boundary | EXCLUDED -- F-CLR-REV-2's named function |
| `copy_cap_to_cnode_slot`/`mint_cap_to_cnode_slot`/`move_cap_between_slots`/`revoke_cap_in_slot` | full | clean (insert-before-remove, unbind+revoke unwind) |
| `retype_into_slot` (covered-binding arm, product-edge unwind, flat dest decode) | full | clean per documented ABI ("root CNode slot index for now" at syscall/mod.rs:1980) |
| `create_root_cspace` | full | F-SD-5 |
| `bind_virtio_to_cnode_slot`/`device_cfg`/`install_claim_slot`/`claim_handle_installed` | full | clean (complete unwind, latch-after-install) |
| `device_claim` plan/install/bind legs | full | F-SD-4 (plus capacity-proof `let _ =` pushes, honest negative) |
| `irq_control` + `unwind_irq_control_binding` | full | F-SD-6 partial (revert discard); gate/dedupe/unwind chain clean |
| `interrupt_msi_bind` + `unwind_msi_route` | near-full | middle gates :5244-5390 read; unwind chain complete; F-SD-6 partial |
| `vm_create`/`dma_domain_create`/`vm_derive_gmem` insert arms | full | named F-CLR-REV-1 sites -- excluded |
| `vcpu_create`/`sharedframe_derive` full interiors | full | F-SD-1 (pre-insert arms); insert arms excluded (named) |
| `gmem_map`/`gmem_map_iomem`/`sharedframe_derive` nested leg | full | clean (owner/REVOKE share rule, live checks, span confinement) |
| `sharedframe_map` map/claim/install legs | full | F-SD-2 (drain discards in refuse arms); ordering/rollback otherwise clean |
| `sharedframe_unmap`/`sharedframe_dma_bind`/`sharedframe_dma_program`/`sharedframe_dma_unbind` | full | clean (unbind propagates drains via `map_iommu_error`) |
| `sharedframe_dma_widen`/`narrow_shared_dma_claim` | full | F-SD-3 |
| `sharedframe_protect`/`sharedframe_page_installs`/`sharedframe_descendants` | full | clean (demote-only gate; all pushes capacity-bounded) |
| `dma_domain_create/map/unmap` + retain/release legs | full | clean (F-PC-REV-2 two-phase; dec-then-remove; F-DMA-4 healed) |
| `dma_domain_attach_device`/`detach_device` + `unwind_issuance` | full | clean (complete unwind chain incl. IRTE backstop) |
| `drop_shared_dma_record`/`sweep_shared_installs` | full | clean (drain-first, dec-then-remove, error propagation) |
| `enqueue_pending_reclaim`/`drain_pending_reclaim`/`claim_reclaim_batch`/`complete_drain_entry` | full | clean (`let _ =` re-enqueues dedupe-safe; ORPHAN_STATE + mark_orphan_work backstops) |
| IPC deposit/consult legs (`deposit_ipc_caps_*`, `ipc_deposit_and_commit`, `resolve_ipc_send_caps`) | consult-only | boundary -- audit-ipc-threads owns the interiors; `resolve_ipc_send_caps` verified to gate GRANT through the same live lookup |
| destroy/free/sweep machinery (`free_*`, `resolve_swept_claims`, `kill_claim_edges`, `:15600+` region) | consult-only | boundary -- audit-cap-lifecycle owns destroy/graph internals |
| `test_*` cfg(test) seams (`test_create_*`, `test_install_authority_cap`, `test_untyped_cap_edge`) | enumerated | test-only; `test_untyped_cap_edge` consults `cap_names_live_object` but not edge-validity -- noted, not reported (not production) |
| `bind_notification_to_tcb`/`resolve_bound_notification`/`deposit` notification family | partial | object-level binding records, not cap-consult paths; no zombie-grant surface found in the read window |
| `unlatch_vm_vcpus`/`any_thread_active_vcpu_is`/`dma_domain_by_iommu_did`/`unlatch` | full | clean (object-level registry scans, no cap oracle needed) |

Coverage honest notes: ~92% of the 17,913-line file was read door-deep; the
skipped tails are the destroy/sweep machinery (audit-cap-lifecycle boundary)
and the IPC deposit interiors (audit-ipc-threads boundary). The
`iommu-program`-gated arms were audited by source; host builds compile most
of them out, so hardware-failure conditioning is stated per finding rather
than reproduced.

## Honest negatives (verified clean, pinned green)

1. `lookup_slot_cap_coords`'s `dead_cap` gate applies `cap_edge_valid` AND
   `cap_names_live_object` to every door lookup -- COPY/MINT/MOVE/REVOKE and
   the IRQ/MSI/sharedframe gates all inherit it; leftover-bits traversal is
   CNode-only (F-CNODE-1-12 shape).
2. `insert_cap_slot`'s `minted_edge` arm revokes an in-call minted edge on
   `cnode.insert` Err (F-CS-2 healed shape); callers that stamp before
   calling (the five named sites aside) all unwind it themselves.
3. `insert_derived_cap` revokes the derived node on insert Err (F-CL-2
   healed shape) -- used by `install_claim_slot`, `irq_control`,
   `interrupt_msi_bind`.
4. `install_claim_slot`'s IoMem arm frees the freshly-allocated frame object
   on insert Err (`frames[(handle.id - 1) as usize].object = None`).
5. `bind_virtio_to_cnode_slot`'s installed-Er unwind removes the slot,
   unbinds `cap.cdt_node`, revokes it, and releases ownership -- complete.
6. `device_claim`'s install/bind failure paths revoke the anchor subtree and
   release every bound claim; `installed`/`published` pushes are
   capacity-proof against `MAX_CLAIM_WINDOW`/`MAX_CLAIM_WINDOW+1` bounds, so
   the `let _ =` cannot drop.
7. `irq_control`/`interrupt_msi_bind`: registry dedupe, `handler: None`
   in-flight markers, and full unwind (registry remove + RTE revert +
   `unbind`/`revoke` + route/vector release) on every post-commit `Err` arm
   except the revert discards in F-SD-6.
8. `dma_domain_map`'s two-phase retain/commit with `dma_ref_dec` on every
   post-retain `Err` arm (F-PC-REV-2 healed); `dma_domain_unmap` drains
   hardware before record retire and propagates real errors (F-DMA-4 healed);
   `drop_shared_dma_record` does the same for shared claim rows.
9. `dma_retain_phys_range`/`dma_release_phys_range` pair per distinct frame
   id with `last_id` dedup; `dma_ref_dec` has a floor diagnostic (F-PC-4).
10. `dma_domain_attach_device`/`detach_device` unwind every post-gate `Err`
    through `unwind_issuance` + `unprogram_irte_for_attach` /
    `detach_and_deprogram_device`; the `let _ =` on `clear_dma_attachment`
    is the documented n-34-4 unfailable token-equality clear.
11. `sharedframe_dma_unbind` propagates `unmap_domain_iova`/`unmap_domain_fl`
    errors via `map_iommu_error` -- the propagated-drain contract F-SD-2's
    sites should have kept.
12. All `let _ =` vec pushes inside audited doors are capacity-proof by the
    bound constants: `packed_devices` (device_set pre-checked
    `> MAX_DMA_PROGRAMMED_DEVICES` + `MAX_VIRTIO_DEVICES <= 4` static
    assert), `installed`/`published`/`plan` (window bound), `targets`,
    `live`/`stale_*`/`pending`/`descendants`/`pending_shootdowns` vecs
    (`MAX_SHARED_INSTALLS`/`MAX_REGISTRY_SHARED_FRAMES` bounds matching
    their iteration sources), `fault_log` (first-fault-only by design).
13. `enqueue_pending_reclaim`'s `let _ =` re-enqueue sites are dedupe-safe
    (id-keyed position check + CLAIMED_RECLAIM check) and every drop marks
    `mark_orphan_work`/`ORPHAN_STATE` for the sweep.
14. `resolve_swept_claims`/`kill_claim_edges`/`complete_indeterminate_revoke`
    `let _ =` discards are inside the destroy sweep (audit-cap-lifecycle
    boundary) and idempotent by construction.
15. `report.events` pushes: the 8 F-CLR-REV-3 named sites excluded; no
    *other* unbounded `report.events` pushes exist inside the door arms.
16. `unwind_issuance`/`clear_iommu_domain_for_bdf` `let _ =` discards are
    documented token-equality/idempotent clears (n-34-4 precedent).
17. `retype_into_slot`'s dest is a flat root-slot index per the documented
    ABI comment (syscall/mod.rs:1980), not a cptr walk -- consistent with
    every sibling `dest_slot` usize decode; not a decode-layer defect.

## Recommended fix order

1. F-SD-3 -- the narrow arm's silent over-grant is the only finding that can
   keep hardware rights wider than the ledger reports.
2. F-SD-2 -- zombie SLPT/FL translations beside a refused claim; same
   drain-error discipline as F-DMA-4's heal.
3. F-SD-1 -- coordinate with `corr-w25-fix-cap-lifecycle-rev` so its heal
   covers the pre-insert arms (RegistryFull/provision/alloc), not only the
   named insert arms.
4. F-SD-4..6 -- latent/n-class asymmetries; cheap arm-level unwinds or a
   residue log.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_space_doors`
  (records pins green; `defect_sd*` expected-red until a fix lane flips them)
* `bash tools/check-abi-freeze.sh`
* `rustfmt --edition 2021 kernel/tests/r01a-host/src/r_audit_space_doors.rs`
  (never `cargo fmt`)
* US-ASCII check on all authored files
* Verbatim tails in `kernel/logs/solo-integration/audit-space-doors.cmd.txt`;
  evidence in `kernel/logs/audit-space-doors/`.

## Corrective addendum (corr-w25-space-doors)

All six findings healed on branch `corr/w25-space-doors` (PR to
`wave1/integration`; heals narrated in `docs/tracku/CORR_W25_SPACE_DOORS.md`).

| Finding | Status | Defect pin |
| --- | --- | --- |
| F-SD-1 | CLOSED | `defect_sd1_pre_insert_arms_leak_stamped_edge` |
| F-SD-2 | CLOSED | `defect_sd2_map_refuse_drains_discard` |
| F-SD-3 | CLOSED | `defect_sd3_widen_narrow_drains_absorb` |
| F-SD-4 | CLOSED | `defect_sd4_anchor_get_arm_skips_rollback` |
| F-SD-5 | CLOSED | `defect_sd5_root_cspace_orphans_earlier_allocs` |
| F-SD-6 | CLOSED | `defect_sd6_unwind_legs_discard_reverts` |

Expected-red pins at the corr merge: `defective_sites_verbatim_at_pin`
(the pin-time snapshot of the defective literals -- they no longer
exist), `lexical_spine_recount` and `census_re_derived_at_pin_point`
(live census cells -- the integrator re-aims them at the union head).
Frozen pin file untouched; see `docs/tracku/CORR_W25_SPACE_DOORS.md`.
