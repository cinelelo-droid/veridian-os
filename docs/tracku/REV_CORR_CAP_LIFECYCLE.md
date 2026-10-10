# REV_CORR_CAP_LIFECYCLE -- hostile re-verification of corr-w25-fix-cap-lifecycle-rev (PR #807)

Lane: `rev-corr-cap-lifecycle-rev` (record-only). Reviewed merge
`49c272388db032b5f108b2544e3280c9d91bf128` onto `wave1/integration`
(parents `7024cf1320005bf01d45285a47223c60089341d4` integration-side,
`79965b45557a9c1cd2550ae87dd4fe833f8a8676` corr lane tip; merge-base
`d298fd2956fd2bb12763ed02c943ca9441116636` = the
rev-w25-fix-cap-lifecycle merge, PR #802). Subject: the corr lane's
heals of the three rev-fix-cap-lifecycle findings -- F-CLR-REV-1 (m,
five sibling derive-then-insert doors leaked the stamped CDT edge on
`insert_cap_slot` refusal), F-CLR-REV-2 (m, the nested Tcb+WRITE DFS
consulted no liveness/edge-validity oracle on match or descent),
F-CLR-REV-3 (n, the 256-bound events journal truncated silently).
Reviewed at merged tip `48e7b79aca0dbeec3974978f5a13b2b393089f5e` (=
this lane's base; the window was re-cut once when PR #813
corr-w25-pmm-freedoc landed mid-lane -- records plus six pmm.rs doc
lines only; space.rs byte-identical through it). Subject review doc:
`docs/tracku/reviews/w25-fix-cap-lifecycle.md` (verdict REVISE --
0c/0M/2m/1n); corr doc `docs/tracku/CORR_W25_FIX_CAP_LIFECYCLE_REV.md`.
Review pin `r_rev_corr_cap_lifecycle_rev`; sidecar
`kernel/logs/solo-integration/rev-corr-cap-lifecycle-rev.cmd.txt`;
evidence `kernel/logs/rev-corr-cap-lifecycle-rev/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

All three claimed heals re-derive clean at the merged tip. The merge
is a real two-parent merge whose production delta is EMPTY -- the
entire space.rs heal lands byte-verbatim; every other tip->merge
delta is a records union surface or a disclosed integrator re-aim;
the junctions are union byte-honest with only the eight disclosed
finding-row re-resolutions in the ledger. The rev pin's three defect
asserts are verbatim and green on real healed literals (15/15 at
tip); the corr pin stands 9/9 at tip. The merge->tip kernel/src
window is fully attributable to the disclosed heals of PRs
#809/#810/#813. The heal machinery itself survives the same hostile
lens that minted the findings: no new defects filed. The adjacent
pre-insert refusal-arm class inside `vcpu_create` /
`sharedframe_derive` was already caught by the audit-space-doors
lane and sits ledgered OPEN as F-SD-1 (`fix lane pending`) -- a
coverage boundary, not a defect of this merge.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`49c272388` is a two-parent merge: first parent `7024cf132` (the
integration tip), second `79965b455` (the corr lane tip). The
merge-base resolves to `d298fd295` = the rev-w25-fix-cap-lifecycle
merge, so the lane's frozen window endpoints are consistent. The
production delta is the cleanest possible shape:

- The tip->merge `kernel/src` delta is EMPTY -- `space.rs` lands
  byte-verbatim (merge blob == lane-tip blob). Zero kernel/src graft
  of any kind.
- Every other tip->merge delta (34 files) is a records surface:
  the four junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `lib.rs`), docs (`CORR doc` + the review-doc
  addendum byte-verbatim; three int-side REV docs the lane never
  carried), int-side lane evidence under `kernel/logs/`, and pin
  files (the disclosed re-aims on the corr/rev cap-lifecycle pins,
  int-side pin landings, two pmm-cdt pins taken int-side).
- The merge->tip kernel/src delta is exactly the disclosed set:
  `arch/x86_64/syscall.rs`, `ipc/endpoint.rs`,
  `ipc/notification.rs`, `sched/{mod,scheduler,tcb}.rs`,
  `syscall/mod.rs` (PRs #809/#810 ipc heals) plus `mm/pmm.rs` (PR
  #813 doc heal). `space.rs` is byte-identical merge->tip -- the
  heal under review is untouched by everything that landed after.

### 2. F-CLR-REV-1 -- REAL (all nine doors, rollback ordering correct)

The hostile re-derivation walks EVERY `Self::derive_cdt_node(` site
in space.rs and asserts the revoke lives inside the refusal arm of
each derive -> stamp -> `insert_cap_slot` sequence: nine doors, not
the five the review named. The four pre-existing idiom doors
(`retype_into_slot` :3467, `copy_cap_to_cnode_slot` :3905,
`mint_cap_to_cnode_slot` :3950, `insert_derived_cap` :4101) still
carry `CDT.lock().revoke(node|cdt_node)`; the five healed doors
(`vm_create` :5780, `dma_domain_create` :5896, `vcpu_create` :8076,
`vm_derive_gmem` :8179, `sharedframe_derive` :8536) each stamp
`{var}.cdt_node = cdt_node;` and revoke `CDT.lock().revoke(cdt_node)`
inside the insert-cap_slot Err arm. Ordering verified per door:

- `vm_create`: the Err arm sits inside the `created` closure --
  `CDT.lock().revoke(cdt_node); return Err(err);` exits the closure,
  so the stamped edge dies BEFORE the outer registry rollback frees
  `vms`/`gmems` objects. Correct layering, no double-free surface.
- `dma_domain_create` / `vcpu_create`: revoke precedes the
  `...object = None` registry rollback in the same arm.
- `sharedframe_derive`: the heal also added the registry rollback
  the review flagged missing -- `self.shared_frames[(handle.id - 1)
  as usize].object = None` rides between the revoke and the
  `return Err(err);` (ordering verified positionally).
- `vm_derive_gmem`: tail-return map_err converted to the if-let
  shape; only the fresh edge unwinds (the GuestMemory object is the
  Vm's own, correctly not rolled back -- the heal comment says so).

No door creates an ownership binding between stamp and insert, so
no `unbind_cap` is owed in these arms (the copy/mint doors'
`unbind_cap` before revoke is their own binding's, unchanged).

### 3. F-CLR-REV-2 -- REAL (gate placement + oracle + lock posture)

`caller_has_tcb_write_cap_for_vspace` (:14527+) now runs
`if !self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap)
{ continue; }` inside the slot loop, positionally after
`cnode.get(slot_idx)` and before BOTH predicates -- the Tcb+WRITE
match and the CNode descent (so a dead-edge CNode cap's subtree is
never walked, and a dead-edge Tcb+WRITE cap authorizes nothing --
the zombie-grant class F-CL-1 closed for IoPorts). Verifications:

- `cap_edge_valid` (:2581) takes `CDT.lock().is_valid_at(...)` per
  cap and releases it; the scan never holds CDT across the
  `with_tcb_mut` latch consult inside the match arm (CAP_SPACE ->
  CDT / latch, never CDT -> latch -- the ratified order).
- `cap_names_live_object` requires the registry object live AT the
  stamped generation; a non-registry cap passes iff
  `object_gen == GEN_NONE`, and an edge-less cap passes
  `cap_edge_valid` iff `cdt_gen == GEN_NONE` -- the same oracle
  shape `ioport_ranges_for_root` applies (`cap_names_live_object`
  + `cap_edge_valid_with` under one hold).
- No spurious denial: only Tcb (match arm) and CNode (descent arm)
  caps reach the predicates anyway, and both are registry-typed, so
  gating non-registry caps changes nothing semantically.
- DFS contract intact: visited bitmap, bounded stack, depth cap,
  `is_live_registered_root` domain boundary, signature
  `(&self, caller_root, target_vspace) -> bool`; the reference DFS
  `cspace_reaches_cnode` untouched; the scan has exactly one caller
  (syscall/helpers.rs:217 -- the vspace-decode door).
- Perf posture: a per-cap `CDT.lock()` inside the slot loop --
  bounded by registry size, same shape as `ioport_ranges_for_root`.

### 4. F-CLR-REV-3 -- REAL (named truncation, all eight sites)

`DestroyCspaceReport.events_dropped: usize` (:15534) names the
journal truncation; `empty()` inits `events_dropped: 0` (:15566);
zero `let _ = report.events.push` remain anywhere in kernel/src;
all eight former sites now run `if report.events.push(...)
.is_err() { report.events_dropped += 1; }` (:11837, :16509,
:16571, :16654, :17600, :17676, :17734, :17816). The SharedFrame
push literal the sibling pin needles is preserved verbatim.
`usize` matches the `drain_dropped` convention the corr doc cites.

### 5. Defect flips -- REAL LITERALS

`r_rev_fix_cap_lifecycle`'s three defect asserts are verbatim (names
and needles unchanged since the review lane) and green at the merged
tip via real code state: `defect_m_clr_rev1_sibling_insert_leak`
asserts the five doors' stamp+revoke literals (present);
`defect_m_clr_rev2_tcb_scan_no_edge_oracle` asserts an oracle name
in the scan body (both present); `defect_n_clr_rev3_events_journal_
silent` asserts zero `let _ = report.events.push` (zero). Suite
state at tip: rev pin 15/15, corr pin 9/9 -- verbatim tails in
`kernel/logs/rev-corr-cap-lifecycle-rev/`.

### 6. Union byte-honesty -- CLEAN

Line-exact: `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, and `lib.rs`
drop ZERO content lines tip->merge (70 pure-add union lines on
lib.rs: the int-side MODS/ROWS/decls the lane never carried). The
ledger's only removals are eight `| F-` finding rows re-resolved by
the union -- the three F-CLR-REV OPEN rows stamped MERGED
@49c272388 with the corr assignee; the F-IT-1..4 stale-dup OPEN
rows superseded by their MERGED twins; the F-ISWR-2 OPEN row
superseded by the int-side `MERGED @44415e001` stamp (the
corr-w25-timer-genkey merge). Both pin files' only removals are
their disclosed stale-literal re-aims (corr pin: the OPEN assert +
three census literals; rev pin: four census literals). The review
doc's Corrective addendum landed byte-verbatim. No diff3/conflict
markers in any touched file. The disclosed assignee corrections
(F-ITA-REV-1 -> corr-w25-ipc-pairing, F-ITA-REV-2 ->
corr-w25-ipc-doors) stand at merge exactly as the merge message
declared.

### 7. Census arithmetic -- HONEST

Re-measured independently AT the merge commit `49c272388`:
TRACK-U `| ` rows = 1,221; lib.rs `pub mod ` decls = 1,435;
`fn defect_` text sites under `kernel/tests/r01a-host/src` = 1,438
(`git grep -c`); `dir_loc("kernel/src")` = 173,647 (per-file
`git show` walk, wc-style `\n`+1 edge for test.rs's unterminated
tail, lossy decode). All four cells match the stamped literals
exactly. Live tip cells: 1,227 rows / 1,441 decls / 1,462 defect
sites / 173,903 loc -- the disclosed re-aims of PRs #808-#813 each
re-measure exact as well.

## Collateral reds at the merge (disclosed, not defects of the heal)

Measured by full-suite runs at the merge commit and at current tip
(verbatim tails in `kernel/logs/rev-corr-cap-lifecycle-rev/`):

- `r_corr_w25_fix_cap_lifecycle_rev`: 9/9 green at merge and at tip
  -- the integrator's OPEN->MERGED re-aim landed AT the merge, so
  unlike PR #800 there is no merge-caused corr-pin red.
- `r_rev_fix_cap_lifecycle`: 15/15 green at tip -- all three defect
  pins flipped by the healed literals.
- `r05_vm_a1`: `vm_create_rejects_every_non_authority_shape` fails
  identically at the merge AND at its first parent
  (`7024cf132`) -- "registry capability names no live object at the
  stamped generation" plus PoisonError cascades. Ambient
  (pre-existing harness strictness), NOT merge-caused: the heal
  touched no authority-preflight path.
- Ambient/base-carried reds unrelated to this merge: the standing
  live-census drift class (`*_census_cells_live*` pins re-measure
  rows/decls/sites/loc on every merge -- integrator re-aims follow
  on subsequent merges, the disclosed posture), armed `defect_*`
  pins for in-flight corr lanes (F-IT-REV-*/F-ITA-REV-* ->
  corr-w25-ipc-*; F-PC-CORR-REV-1 -> corr-w25-pmm-freedoc, healed at
  PR #813), and the `r_ext_*` model-suite failures present at the
  first parent identically.

## Findings

None. The re-verification found no defect in the merge, the heal
machinery, or the records -- the ledger section
`### rev-corr-cap-lifecycle-rev findings` records a clean-records
note instead of new finding rows.

## Honest negatives / residuals

- **Coverage boundary (already ledgered, not a new finding).** The
  heal's Err-arm coverage is insert-refusal-only by design: in
  `vcpu_create` the pre-insert arms (`RegistryFull` :8080,
  `provision_vcpu_state` :8084, `alloc_vcpu` :8104) still return
  with the stamped node live, and in `sharedframe_derive` the
  `alloc_sharedframe` :8541 arm is the same shape. That adjacent
  mechanism is exactly F-SD-1 (audit-space-doors, OPEN, `fix lane
  pending`) -- verified still-present at tip, correctly outside
  this merge's scope.
- **Err-arm order.** In every healed door the edge revoke runs
  inside/before the registry rollback; in `vm_create` the `return`
  inside the `created` closure exits the closure (not the fn), so
  the outer rollback still runs after the revoke -- the correct
  unwind order, verified positionally.
- **`insert_cap_slot` internal-failure shape.** The revoke fires on
  refusal; a partially-installed slot cannot occur (install-or-
  refuse), so no double-revoke/partial-rollback surface exists.
- **Residual `let _ =` pushes elsewhere** (`stale_pairs`,
  `stale_installs`, `pending_shootdowns`, `live`, `pending`,
  `refused`, `enqueue_pending_reclaim`) are pre-existing lane-base
  bytes on different bounded worklists (with documented retry or
  tolerate paths), not surfaces the heal touched -- outside the
  F-CLR-REV-3 class (a report journal, not scratch vecs).
- **`events_dropped` has no consumer today** -- same posture the
  review accepted: the journal itself is diagnostic-only; the
  counter names the loss honestly. Type matches `drain_dropped`.
- **Lock ordering.** The gate's per-cap `CDT.lock()` inside the DFS
  runs under the CAP_SPACE hold, and `with_tcb_mut` is only reached
  after the gate passes -- CDT is never held across the latch
  (CAP_SPACE -> CDT / latch, never CDT -> latch).
