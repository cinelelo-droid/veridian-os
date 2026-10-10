# REV_CORR_SPACE_DOORS -- hostile re-verification of corr-w25-space-doors (PR #816)

Lane: `rev-corr-space-doors` (record-only). Reviewed merge
`8f4e9c9069b1dc97174f155cc1b3d3e3cf652397` onto `wave1/integration`
(parents `b61fea65e90f3f97842efaded8bc13659602da29` integration-side
-- the corr-w25-vmx-rip-order merge PR #817 -- and
`792a32927deeadb36d75bbef22a55e2e7d03d795` corr lane tip; merge-base
`aa2e667dc58d90c185a9b1c699b0d925f86252dc` -- the
corr-w25-vcpu-pending-relatch merge PR #815, the integration tip the
lane branched off, two merges behind first parent). Subject: the
corr lane's heals of the six findings of
`docs/tracku/AUDIT_SPACE_DOORS.md`, all in
`kernel/src/cap/space.rs` (+719 net) -- F-SD-1 (m, pre-insert
refusal arms inside `vcpu_create` + `sharedframe_derive` leak the
stamped CDT node), F-SD-2 (m, `sharedframe_map`'s claim-commit
refuse arms drain the SLPT/FL hardware twins with `let _ =`
discards), F-SD-3 (m, `sharedframe_dma_widen` +
`narrow_shared_dma_claim` restamp the ledger to the new perm word
first and absorb the drain results -- the narrow arm can leave
hardware rights wider than the ledger reports),
F-SD-4 (n, `device_claim`'s post-install anchor re-read arm
skips the insert rollback), F-SD-5 (n, `create_root_cspace` installs
its bootstrap cap sequence with `insert_cap_slot(..)?` -- a
mid-sequence refuse orphans the earlier allocs), F-SD-6 (n,
irq/msi/dma-attach unwind legs discard hardware-revert results).
Reviewed at merged tip `73d9245318d0f20ad079f3e5d1c11b7b641e1ec7`
(= this lane's base; `origin/wave1-integration` agrees). Subject
review doc `docs/tracku/AUDIT_SPACE_DOORS.md`; corr doc
`docs/tracku/CORR_W25_SPACE_DOORS.md`. Review pin
`r_rev_corr_space_doors`; sidecar
`kernel/logs/solo-integration/rev-corr-space-doors.cmd.txt`;
evidence `kernel/logs/rev-corr-space-doors/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

All six claimed heals re-derive clean at the merged tip. The merge
is a real two-parent merge whose first-parent->merge kernel/src
delta is exactly `cap/space.rs` (+864/-145 = net +719, the
disclosed figure), and whose lane-tip->merge kernel/src delta is
confined to the disclosed union carry: `arch/x86_64/vmx.rs` +
`vmxrun.rs` resolve byte-identical to the first parent's (healed)
blobs -- a pure union take, zero grafts, while `cap/space.rs`
itself is byte-verbatim lane-tip -> merge (blob `9e0f4fec08`
at both). Every other merge delta file is a
records surface or a disclosed integrator re-aim; the junctions
are union byte-honest with only the seven disclosed finding-row
re-resolutions in the ledger (six F-SD rows plus F-VR-1 carried by
the vmx-rip-order union). The audit pin's six defect asserts stand
verbatim and flip green on real healed literals; the corr pin
stands 11/11 at tip. The merge->tip kernel/src window is fully
attributable to the subsequent documented merge
`0e082167d` (corr-w25-vcpu-lifecycle-order, PR #822 --
`cap/space.rs` +19/0, `vm.rs` +7/-1, `vm/guest_apic_runtime.rs`
+29/-3); PR #823 touched no kernel/src file. The heal
machinery survives the same hostile lens that minted the findings:
no new defects filed.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`8f4e9c906` is a two-parent merge: first parent `b61fea65e` (the
corr-w25-vmx-rip-order merge, PR #817), second `792a32927` (the corr
lane tip). The merge-base resolves to `aa2e667dc` -- the
vcpu-pending-relatch merge, i.e. the lane branched two integration
merges behind its first parent, so the union also carries PR #817's
records and healed vmx files forward. The production delta shape:

- The first-parent->merge `kernel/src` delta is exactly
  `kernel/src/cap/space.rs`: +864 insertions / -145 deletions = net
  +719, matching the disclosed "+719".
- The lane-tip->merge `kernel/src` delta is exactly
  `arch/x86_64/vmx.rs` + `arch/x86_64/vmxrun.rs`, and both merge
  blobs are byte-identical to the FIRST parent's blobs
  (`ff16a3f291` / `2b57a0735f`) -- the union took the newer healed
  versions wholesale. No line mixing, no grafts.
- `cap/space.rs` is byte-identical at lane tip and merge (blob
  `9e0f4fec08`); the post-merge drift belongs to PR #822 (see the
  merge->tip window).
- The merge->tip `kernel/src` delta is exactly `cap/space.rs`,
  `vm.rs`, `vm/guest_apic_runtime.rs` -- the same three files the
  corr-w25-vcpu-lifecycle-order merge `0e082167d` (PR #822)
  touched, and a subset of its first-parent->merge delta (no file
  outside that merge's disclosed heal set; PR #823
  `73d924531` is records-only).
- Every other lane-tip->merge delta file (47 records files) is a
  records union surface: junctions (`.gitignore`, `TRACK-U`,
  `lib.rs`, ledger, `R0_14`), docs (`AUDIT_VM_RUNLOOP.md`,
  `CORR_W25_VMX_RIP_ORDER.md` carried by the union), the
  vmx-rip-order corr lane's evidence dir + sidecar, and pin files
  in the disclosed re-aim classes only.

### 2. F-SD-1 -- REAL (derive-last ordering in both mint doors)

`kernel/src/cap/space.rs` `vcpu_create` (:8208): `table_slot`
consult :8240, registry-capacity refuse :8249,
`vm::provision_vcpu_state(vm)?` :8254, `self.alloc_vcpu(..)` :8256,
`Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen)` :8285,
`insert_cap_slot` :8304 -- derive sits last before insert, and its
refusal arm frees the minted object
(`self.vcpus[(vcpu_id - 1) as usize].object = None;` :8290) before
`return Err(err)`. The pre-insert arms the audit flagged
(RegistryFull, provision, alloc) cannot leak a stamped edge
because no edge exists before derive runs.

`sharedframe_derive` (:8597): the authority prologue is extracted
verbatim into `sharedframe_derive_check` (:8673) -- diffed against
the pre-heal body at `8f4e9c906^1:kernel/src/cap/space.rs`, every
check lands in the same order (slot_matches_handle -> src_cap
lookup -> type+GRANT -> require_valid_cdt -> cap_names_live_object
-> parent/span resolution -> gmem liveness -> F-VMM-1-1 gpa bound
-> A-D1-6 parent confinement -> per-page gmem coverage loop ->
resolve_dest_cnode + destination_slot_is_empty). The door tail then
runs `alloc_sharedframe` :8626 -> `Self::derive_cdt_node` :8636 ->
`insert_cap_slot` :8653 contiguous, with the derive refusal freeing
`self.shared_frames[(handle.id - 1) as usize].object = None;`
:8641. No authority check weakened; the heal is a reorder plus a
free, exactly as disclosed.

### 3. F-SD-2 -- REAL (drain results classified, residue printed)

`sharedframe_map` (:8836): the claim-commit refuse arm no longer
fires `let _ =` drains. All five drain sites
(`unmap_domain_iova` :9359 :9473 :9572, `unmap_domain_fl` :9459
:9597) are `match` statements whose arms absorb Ok /
UnsupportedMapping / DomainNotFound explicitly and print
`[CAP] sharedframe_map {slpt,fl} drain residue` on any other
residue -- the propagated-drain contract the audit's own
honest-negative #11 said these sites should have kept. Zero
`let _ =` on any unmap literal file-wide.

### 4. F-SD-3 -- REAL (restore_shared_dma_word rolls the word back)

`sharedframe_dma_widen` (:10749): the ledger row is found by
`(iova, len, frame_ref)` and restamped to the new perm word at
:10900 (`row_found`); SLPT-twin replants then run gated on
`row_found` (:11071 FL leg), with `moved` latching false if a
replant refuses; on failure `restore_shared_dma_word` (:12195)
restores `row.perms = old_row.perms` (keyed on the same tuple so
it lands whether or not the restamp already ran) and
`update_install_dma_perms` reverts the install mirror keyed on the
record's CURRENT `map_flags` word (`m.map_flags` mid-widen --
the caller re-keys the record first). `eff_perms` tracks the live
old word so the partial-failure replant re-plants the OLD word,
and `replanted += 1` counts only under `if row_found && moved`
:11230.

`narrow_shared_dma_claim` (:12217): same shape -- `moved` starts
true (the narrow claim already narrowed the ledger), the drain
legs set it false on residue, `restore_shared_dma_word` is keyed
on `new_flags` mid-narrow since the record's map_flags was already
re-keyed, and the old-word re-plant is best-effort with a residue
print. On success `replanted` counts honestly; on residue the
ledger word and the hardware twins agree again. The silent
over-grant the audit flagged (ledger narrowed, hardware still
wide) cannot survive: either the narrow replant lands (rights
match) or the restore puts the wide word back (the ledger reports
what hardware enforces).

### 5. F-SD-4 -- REAL (anchor miss revokes before Err)

`device_claim` (:4360): the post-install anchor re-read arm
`.and_then(|c| c.get(anchor_slot)).ok_or(Err)` now runs
`revoke_cap_in_slot` :4641 before returning the error -- the
just-installed cap's CDT edge dies with it instead of leaking a
stamped node. The arm's error text
`"claim anchor slot lost after install"` is verbatim.

### 6. F-SD-5 -- REAL (bootstrap all-or-nothing)

`create_root_cspace` (:2956): `armed`/`owned` bookkeeping vecs
track every armed slot and every minted untyped;
`rollback_bootstrap_chain` (:3277) revokes armed slots in reverse
(`revoke_cap_in_slot`, so the CDT edge dies with the cap), clears
each owned untyped's `.object`, returns its PMM block
(`pmm::PMM.lock().free` with a residue print on failure), and
clears the root CNode slot last. All twelve fallible bootstrap
legs (self/untyped/frame-untyped/arm the Minimal/MinimalIoPort
profile paths, agent-mem slots, ioport, interrupt, policy, plus
the profile/registration legs) roll back through it. Capacity:
worst-case `armed` pushes are 3 + 72 (`AGENT_MEM_UNTYPED_SLOTS`)
+ 3 = 78 <= 80 and `owned` 2 + 72 = 74 <= 80, so the
`let _ =` pushes are capacity-proof (the audit's own honest-
negative class). `revoke_cap_in_slot`'s two Err paths (cptr
miss / no-CDT-node / stale gen) are unreachable for just-armed
slots and are backstopped by the root-CNode clear anyway --
edge-less caps die with the slot table.

### 7. F-SD-6 -- REAL (unwind residue recorded, not swallowed)

`if let Err(err) = configure_irq_shaped` :5217 prints
`[CAP] irq unwind residue`; `if !release_msi_route(&route)`
:5554 / :5580 / :5599 prints `[CAP] msi unwind residue`;
`if let Err(detach_err) = detach_and_deprogram_device` :7698 /
:7744 prints `[CAP] dma attach residue`. The revert results are
recorded on the serial console instead of vanishing. Zero
`let _ =` on any revert/unmap/release/detach literal file-wide.

### 8. Defect flips -- HONEST (green on real healed literals)

The audit pin's `defect_sd1`..`defect_sd6` asserts stand verbatim
at tip and needle the healed literals: `match
crate::iommu::unmap_domain_iova(`, `match
crate::iommu::unmap_domain_fl(`, `if !release_msi_route(&route)
{`, `if let Err(err) = configure_irq_shaped(`, the re-pointed
detach needle, `replanted += 1;`, the anchor error text, the
derive/alloc order literals. The five defective `let _ =`
evidence needles were swapped to healed literals, each tagged
`/* Re-aim (merge-corr-w25-space-doors): ... */`; a file-wide
grep confirms zero `let _ = crate::iommu::` hardware-drain
discards survive. `defective_sites_verbatim_at_pin` is green.
The audit doc's `## Corrective addendum (corr-w25-space-doors)`
(:391) closes all six rows `| F-SD-N | CLOSED |`.

### 9. Union byte-honesty -- CLEAN (150 minus lines, all disclosed)

Junctions: `.gitignore` and `TRACK-U` drop ZERO content lines
lane-tip->merge; `lib.rs` drops exactly one content line -- the
`"| audit-vm-runloop |"` ROWS row whose Re-aim comment migrated
onto the inserted `"| corr-w25-vmx-rip-order |"` pair-adjacent
row (content preserved, not dropped). The ledger drops exactly 7
lines -- the six `| F-SD-* | ... | OPEN |` rows re-resolved to
MERGED by this merge plus the `| F-VR-1 | ... | OPEN |` row
re-resolved by the vmx-rip-order union carry. `R0_14` drops
exactly 4 lines -- the `arch/`, `cap/`, `**total**`, and
`**arch total**` rows, each re-stamped with tagged Re-aim
comments (`cap/` 19,920 -> 20,639 +719 by this merge; total
174,035 -> 174,754; `arch/` 21,633 -> 21,661 and the arch-total
cell by the vmx-rip-order carry).

Pin-file removals (150 minus lines total across the delta) are
confined to disclosed classes: the audit pin's 11 (per-row
`| OPEN |` want -> `| MERGED |`, spine literal 17_979 -> 18_698,
the five `let _ =` defective needles swapped to healed literals,
four census cells); the corr pin's 30 (the
frozen-audit-pin-untouched + doc-append-only asserts re-shaped to
the sanctioned-integrator-edits + live-addendum forms, four
census cells, the `| OPEN |` want); `r_corr_w25_lsr_doccell` 11
and `r_audit_vm_runloop` 6 and `r_corr_w25_vcpu_pending_relatch`
5 (want-list arms + census literals, all tagged); the remaining
pins' 1-4 lines each (census literals with Re-aim tags); `r_u31`
2 (dir_loc literals); `vmxrun.rs` 5 (stale comment lines
superseded by the first parent's healed version -- merge blob
byte-identical to P1). Every removal carries either a Re-aim tag,
a census literal, a disclosed want/needle class, or is a blank
line.

### 10. Census at merge sha 8f4e9c906 -- re-measured EXACT

Re-measured independently via `git show`/`git grep`/`ls-tree` at
the merge commit (never the lane's own text): TRACK-U `| ` rows
**1_230**; lib.rs `pub mod ` decls **1_444**; `fn defect_` sites
**1_468**; kernel/src dir_loc **174_754** (per-file wc
convention); `kernel/src/cap` dir_loc **20_639** (the disclosed
+719 heal); kernel/src top-level dir_loc **8_290**. The R0_14
cells at the merge carry `20,639` bare (cap/ -- the re-aim
writes the value after the Re-aim comment, the positional-cell
contract), `**21,661**` (arch/), `**174,754**` (**total**), and
`21,661 LoC` (**arch total**) -- every disclosed
integrator heal re-measures true.

### 11. Hostile sweeps -- CLEAN

- `corr_audit_pin_untouched` convention validated: the
  sanctioned-edits form diffs `UNION_BASE..HEAD` on the audit pin
  and requires every contiguous `+` run to carry a Re-aim tag;
  re-derived at tip -- zero untagged `+` runs.
- Bootstrap rollback completeness: all twelve fallible legs in
  `create_root_cspace` route through
  `rollback_bootstrap_chain`; the two best-effort legs (slot-20
  reserved / slot-21 framebuffer) are `.is_ok()`-gated and
  unreachable on a fresh root (matching the corr doc's own
  honest-negative). `armed`/`owned` capacities proven (78/74 of
  80). `revoke_cap_in_slot` failures are structurally impossible
  for just-armed caps and backstopped by the root-CNode clear.
- `restore_shared_dma_word` keying: restore finds the row by
  `(iova, len, frame_ref)` so it lands whether or not the
  restamp ran; `update_install_dma_perms` re-keys on the
  record's CURRENT map_flags (m.map_flags mid-widen, new_flags
  mid-narrow -- the caller re-keys first); `moved`/`eff_perms`
  keep a partial failure on the OLD word; `replanted` gated on
  `row_found && moved` counts honestly.
- `let _ =` residue sweep file-wide: the only surviving
  crate-call discards are `drain_faults_for_space` :1510 (an
  advisory post-commit FRCD consume whose result cannot affect
  the already-taken `match result` branch -- pre-existing,
  outside the six doors), the PMM frees inside the rollback
  helper (each followed by a residue print),
  `clear_iommu_domain_for_bdf` :7715 (disclosed n-34-4
  token-equality/idempotent clear, audit honest-negative #16),
  and the capacity-proof `armed`/`owned` pushes. None is a new
  defect.
- `sharedframe_derive_check` extraction is verbatim-faithful
  (prologue byte-compared against `8f4e9c906^1`).
- No new defects filed.

## Findings table

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| -- | --  | none minted -- clean-records lane | -- | -- | -- |

## Coverage

Merge identity, all six heals positionally at the merged tip,
defect flips on real literals, junction/ledger/R0_14 union
honesty, census re-measured at the merge sha, merge->tip window
attribution (PR #822's disclosed heal files only), sanctioned-edits convention,
bootstrap rollback completeness, and a full new-defect sweep over
the heal machinery. Review pin `r_rev_corr_space_doors` (15
tests); the corr pin stands 11/11 and the audit pin's six defect
asserts are green at tip.

## Honest negatives

- Slot-20 (reserved/MMIO) and slot-21 (framebuffer) bootstrap
  legs use `.is_ok()`-gated best-effort inserts: an
  `alloc_untyped` success + `insert_cap_slot` failure would
  orphan the foreign untyped, but on a fresh root CNode the
  insert cannot fail (empty slots by construction) -- the corr
  doc's own disclosed class.
- `armed`/`owned` `let _ =` pushes are capacity-proof: worst
  case 78/74 entries against the 80-deep vectors.
- `drain_faults_for_space` :1510 is an advisory post-commit FRCD
  consume; its result is irrelevant to the already-committed
  `match result` branch. Pre-existing, outside the six doors'
  scope, not a defect.
- `unwind_issuance`/`clear_iommu_domain_for_bdf` `let _ =`
  discards are the audit doc's own item-16 documented
  token-equality/idempotent clears (n-34-4 precedent).
- PMM `free` `let _ =` inside `rollback_bootstrap_chain` is
  followed by a residue print; a failed free there can leave no
  reachable reference (cap and registry object already gone).
- Ambient (not a defect): the corr pin's `census_cells_live_at_tip`
  frozen literals will drift red as later merges land (+1 row,
  +1 decl, +N sites per admitted pin -- this lane's own admits
  carry +1/+1/+5); the integrator's next merge re-aims absorb it,
  the same frozen-cell-drift class the sibling ledgers record.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<iso> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_rev_corr_space_doors` (own pins; records green)
* `bash tools/check-abi-freeze.sh`
* `rustfmt --edition 2021
  kernel/tests/r01a-host/src/r_rev_corr_space_doors.rs` (never
  `cargo fmt`)
* US-ASCII check on all authored files (whole-file on pin/doc/
  sidecar; line-level on lib.rs/TRACK-U/ledger)
* Verbatim tails in
  `kernel/logs/solo-integration/rev-corr-space-doors.cmd.txt`;
  evidence in `kernel/logs/rev-corr-space-doors/`.
