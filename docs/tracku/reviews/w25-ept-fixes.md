# REVIEW w25-ept-fixes (hostile review lane)

Scope: the merged `w25-ept-fixes` lane -- the kernel-src grant
implementing the two defects the ext-ept-correctness formal lane
proved with production-executed witnesses: F-EPT-1 (VMX INVEPT
unwired at `GuestMemoryObject::teardown`) and F-EPT-2
(`translate_gpa` aperture aliasing). Merge point: `8233b8031` on
`wave1/integration` (parents `8b6624299` integration side -- the
corr-w25-xattr merge -- and `3c6bb3418` the lane tip; lane base
`601faa43e`). Review tree: `8233b8031` itself (the tip at review
time IS the reviewed merge). Review-only: no `kernel/src`,
`vmm_smoke`, `init/src`, `tools`, or impl-pin edits were made by
this lane.

A note on finding ids: the dispatch assigns `F-W25EF-REV-k`, but
the `w25ef` tag family (F-W25EF-REV-1..6) is already committed by
`r_rev_w25_exit_freeze` / the w25-exit-freeze review. Per the
w25-eventfd precedent (which took `F-W25EFD-*` when `w25ef`
collided), this review keeps the doc-level ids `F-W25EF-REV-1..4`
per dispatch while the defect pin functions carry the distinct
in-code tag `w25ept` (`defect_*_w25ept_rev*`) so fn names never
collide.

VERDICT: **REVISE -- 0C/0M/2m/2nn**

Two minors (a committed diff3 base-marker orphan in TRACK-U
authored by the merge itself; an INVEPT capability gate never
decoded before the privileged instruction is issued), two nits
(an error-type split inside the F-EPT-1 path; a mixed-model merge
heal that fixed one stale premise and left its two lexical twins
red). Every other load-bearing claim re-derived clean: the merge
identity + scope, the production diff byte-exact, the
production-executed products re-executed on this tree verbatim,
the r_ext_ept_correctness re-anchor provenance, the in-merge
r41_1 heal's live-truth counts, the loader/lib.rs/.gitignore
unions, and all 15 impl+ext pins green at the merge tip.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents -n1
   8233b8031` = `8233b8031 8b6624299 3c6bb3418`; merge-base =
   `601faa43e` (matches the lane's claimed base). The feat window
   `git diff --name-only 601faa43e..3c6bb3418 -- kernel/src` is
   exactly `{kernel/src/arch/x86_64/vmx.rs, kernel/src/vm.rs}` --
   the two proven defect sites and nothing else; the merge-side
   window `8b6624299..8233b8031 -- kernel/src` adds no further
   kernel/src files.
2. **The aperture guard byte-exact.** `translate_gpa`
   (vmx.rs:1072) carries `if gpa >= crate::vm::GUEST_PHYS_LIMIT {`
   -> `return Err(())`, flat-identical to the bound `translate`
   (vmx.rs:988) carries, positioned BEFORE the same four
   `>> 39/30/21/12 & 0x1ff` index derivations -- an out-of-aperture
   gpa refuses rather than aliasing into the low-48 walk. The
   strict-bound census on vmx.rs went 4 -> 5 (the new guard is
   the fifth site).
3. **The INVEPT encoding.** `invept_single_context` (vmx.rs:2179)
   issues `invept {typ}, [{descriptor}]` with
   `typ = in(reg) INVEPT_SINGLE_CONTEXT` (const = 1, the
   single-context type per SDM Vol.3C 30.3.3) and a 128-bit
   descriptor `[eptp, 0]` (EPTP in bits 63:0, reserved-zero high
   qword), `setna` failure read via `lateout(reg_byte)`,
   `options(nostack)` -- the same asm idiom
   `vmclear_instruction`/`vmptrld_instruction` use, with the same
   `VmxError::VmxInstructionFailed` failure map.
4. **Remote-CPU fail-closed + mask==0 skip.** `flush_retired_
   invept` (vmx.rs:1115) walks `pending` bits via
   `trailing_zeros`/`pending &= pending - 1`; any `cpu != local`
   returns `Err("VMX EPT flush (INVEPT): remote run-CPU delivery
   is not wired")` BEFORE the issue site in source order (no
   instruction can emit before the remote check completes);
   `if mask != 0` gates the `invept_single_context` call, so
   mask==0 -> Ok with zero issue. The mask numbering domain is
   consistent: `SYS_VCPU_RUN` (syscall/mod.rs:7514) records
   `current_cpu_index()` and `record_run_cpu` (vm.rs:2673) refuses
   `cpu >= 64` rather than mis-shifting -- the same domain
   `local = current_cpu_index()` resolves in. There is no
   generic remote function-call delivery in tree
   (`send_ipi_to_logical` carries fixed vectors only), so the
   residual bound is honest, not a fabricated broadcast.
5. **teardown + free_gmem.** vm.rs:1423 `GmemBackendState::Vmx {
   ept } => ept.flush_retired_invept(mask),` while the SVM arm
   keeps `Err("SVM NPT flush (VMCB TLB_CONTROL) is host-gated in
   A4")` verbatim; `free_gmem` (space.rs ~:16730) quarantines on
   teardown Err (`[TEARDOWN] GuestMemory {} quarantined`,
   `report.quarantined += 1`, `return false`) -- fail-closed
   retain, no unsafe free.
6. **Production-executed products re-executed.** This review ran
   `python3 docs/verification/run-ept-products.py --repo . --out
   /tmp/rev-ept-products` on the reviewed tree (recorded in
   `kernel/logs/rev-w25-ept-fixes/products-rerun.log`): F-EPT-2
   software aperture aggregate **6/6/0** (aperture sizes
   12/21/30 each 2/2/0, with the
   `translate_gpa GPA=0x1000000003000 -> None; translate -> None`
   witness); F-EPT-1 invalidation prerequisite **12/24/2**
   with the verbatim witness
   `undelivered flush; root retained fail-closed` and mask
   outcomes `0x0 -> Ok issued=0`, `0x1 -> Ok issued=1`,
   `0x2 -> Err(...) issued=0`, `0x3 -> Err(...) issued=0`;
   software lifecycle aggregate **1728/6912/0**; exit decoder
   **9217/9216/0**; leaf-refusal + MMIO-exclusion auxiliaries
   clean; the closing line `F-EPT-1/F-EPT-2 production fixes
   landed in kernel/src (w25-ept-fixes); residual bound: remote
   run-CPU delivery unwired` verbatim. The fixture seam
   (`docs/verification/ept-products.rs`) stubs
   `current_cpu_index() -> 0`, records issued EPTPs in
   `INVEPT_LOG`, and models the Err arm as `s.3 & !1 == 0` (bit0
   the only local) -- an honest projection of the real code
   (emit-after-check holds: `record_outcome` is called on the
   computed result).
7. **The r_ext_ept_correctness re-anchor.** `bound_f_ept_1_
   preserves_missing_invept_not_a_cache_proof` ->
   `f_ept_1_fixed_invept_wired_remote_bound` and `bound_f_ept_2_
   preserves_unfixed_aperture_witness` -> `f_ept_2_fixed_
   aperture_guarded`, each carrying `Re-aim (w25-ept-fixes)`
   tags (module header + per-pin comments); the stale `fn
   bound_f_ept_*` names are not live. The new needle set asserts
   the post-fix wire (aperture `None`, the retained fail-closed
   witness, mask outcomes) rather than the pre-fix unfixed
   witness.
8. **The merge-resolution heal inside `8233b8031`.** r41_1's
   census was re-aimed to live truth -- this review counts
   vmx_pos 29 / svm_pos 30 / vmx_neg 3 / svm_neg 4 / common_neg 1
   = total 67 on the merged tree, matching the healed literals;
   `"invept"` left r41_1's absent set with a `heal (integrator)`
   tag; the twin-refusal assert became the
   `ept.flush_retired_invept(mask)` delegation + the retained SVM
   refusal (the pre-fix literal would have pinned a false claim);
   the impl pin `scope_kernel_src_limited_to_proven_sites` was
   re-aimed off the post-merge-dead `merge_base()` call onto the
   literal window `diff_names_at("601faa43e", "3c6bb3418")` --
   the correct literal BASE/LANE_HEAD window. The loader line
   adopted merge^1's healed `limit: 4064` verbatim (the feat
   branch never touched loader.rs; merge^1's own heal commit
   records `limit: 4063 literals -> 4064`). lib.rs carries all
   four decls once each (r_rev_w25_xattr, r_rev_w25_userfaultfd,
   r_corr_w25_xattr, r_w25_ept_fixes); .gitignore union is clean
   (the lane's +2 negations at EOF after the integration side's
   blocks).
9. **Impl-lane record.** `r_w25_ept_fixes` runs 5/5 green at the
   merge tip (both defect_f_ept_* fixed-state asserts, the fixture
   seam, the literal-window scope guard, bookkeeping) and
   `r_ext_ept_correctness` 10/10 green; the lane doc, sidecar, and
   `kernel/logs/w25-ept-fixes/` evidence dir are all present;
   `TRACK-U` carries the impl row verbatim; .gitignore negations
   present.

## Findings

- **F-W25EF-REV-1 (m): committed diff3 base-marker orphan.**
  `TRACK-U-NATIVE-USERLAND.md:1375` carries the literal line
  `||||||| 601faa43e` between the `| corr-w25-xattr |` row
  (:1374) and the `| w25-ept-fixes |` row (:1376) -- diff3
  conflict residue authored by the merge resolution itself:
  absent at base `601faa43e`, at both parents `8b6624299` /
  `3c6bb3418`, and at the lane tip `0aa8be9c6`; present only in
  `8233b8031`. Inert to every row reader (the line does not start
  with `| ` so no row census sees it) but committed merge
  residue -- the same class as the am33 orphans.
  **FIXED:** the orphan line deleted; the two adjacent ledger
  rows intact. Pin: `defect_m_w25ept_rev1_tracker_orphan_marker`.
- **F-W25EF-REV-2 (m): INVEPT issued without a capability gate.**
  `init_bsp_probe` reads `IA32_VMX_EPT_VPID_CAP` into `ept_vpid`
  but decodes only `EPT_CAP_4_LEVEL_WALK`, `EPT_CAP_MEMORY_TYPE_WB`,
  and `EPT_CAP_AD_BITS` into `VmxCapabilities` -- SDM bit 20
  (INVEPT supported) and bit 25 (INVEPT single-context supported)
  are never recorded, and `flush_retired_invept` executes
  `invept_single_context` unconditionally whenever `mask != 0`.
  Per SDM Vol.3C the instruction requires checking bit 20; on an
  EPT-capable/INVEPT-less part the teardown path takes #UD in
  ring 0 instead of the lane's own honest fail-closed Err.
  Unreachable on shipping silicon (EPT and INVEPT arrived
  together) but an unchecked architectural precondition -- and
  the file's own discipline decodes every other capability it
  relies on. **FIXED:** the capability is decoded at probe and
  the issue path is gated on it (refuse/handle when absent).
  Pin: `defect_m_w25ept_rev2_invept_capability_unchecked`.
- **F-W25EF-REV-3 (n): error-type split inside the F-EPT-1
  path.** `invept_single_context` returns
  `Result<(), VmxError>` -- the convention every sibling
  instruction helper honors -- while its only caller
  `flush_retired_invept` returns `Result<(), &'static str>` and
  string-maps the typed error (`map_err(|_| "VMX EPT flush
  (INVEPT) instruction failed")`). Cosmetic at the call site
  (teardown only distinguishes Ok/Err) but inconsistent with the
  file's own error typing. **FIXED:** one error type across the
  pair. Pin: `defect_n_w25ept_rev3_error_type_inconsistent`.
- **F-W25EF-REV-4 (n): mixed-model merge-resolution heal.** The
  merge healed `r41_1`'s `"invept"` absent-set member and its
  twin-refusal census in place (correctly -- the premise was
  falsified by the diff) but left the literally-identical
  `"invept"` absent row in
  `r41_2::vmcb_vmcs_vcpu_state_field_coverage` (:928) and the
  stale strict-bound literal `4` in
  `r_vmm_rev1::bound_census_counts_match_merged_source` (:90 --
  live count is now 5) red on the same touched bytes. Each is
  individually a sanctioned integrator-owned re-aim class, but
  the merge now self-publishes a mixed model: one stale premise
  healed, its two siblings left red. **FIXED:** the two siblings
  carry the same re-aim. Pin:
  `defect_n_w25ept_rev4_sibling_lexical_heal_incomplete`.

## Collateral / disclosed (not findings)

- The impl sidecar's collateral-expected-red record is accurate:
  `r_vmm_rev1::bound_census_counts_match_merged_source` and
  `r41_2::vmcb_vmcs_vcpu_state_field_coverage` are red at the
  merge tip on this lane's own touched bytes (lane-caused stale
  literals; covered by F-4's heal consistency point);
  `r_vmm_rev1::inject_latch_census_verified` is red at BOTH merge
  parents (base-carried space.rs drift, unrelated).
- `r41_1`'s census literals 27/28 were already stale at merge^1
  (live 29/30 there) -- the in-merge heal corrected them, no
  fabrication.
- `run_cpu_history` stays `#[allow(dead_code)]` (its comment says
  "wired by the 14.4 teardown pass"; `free_gmem` reads
  `gmem.flush_cpu_mask` directly) -- pre-existing, untouched by
  this lane.
- The `vmxrun.rs` "No INVEPT" census comment (:37) is scoped to
  the guest-decode census -- accurate in context, not a defect.

## Pairing / expected-red accounting

`defect_m_w25ept_rev1_tracker_orphan_marker`,
`defect_m_w25ept_rev2_invept_capability_unchecked`,
`defect_n_w25ept_rev3_error_type_inconsistent`, and
`defect_n_w25ept_rev4_sibling_lexical_heal_incomplete` assert the
FIXED states and are expected-red on this branch until the
corrective lane (`corr-w25-ept-fixes`) flips them. Paired
base-vs-head r01a-host comm attribution is recorded in
`kernel/logs/rev-w25-ept-fixes/suite-comm.txt` and the sidecar
`kernel/logs/solo-integration/rev-w25-ept-fixes.cmd.txt`.

## Corrective addendum (corr-w25-ept-fixes)

Corrective lane `corr/w25-ept-fixes` closing the four
findings, branched off `origin/wave1/integration` tip
`b0484eaf2` -- this review's own merge. F-W25EF-REV-1 and
F-W25EF-REV-4 were healed by the integrator on that merge
and are verified green at this base (not re-edited);
F-W25EF-REV-2 and F-W25EF-REV-3 closed by real fixes on
this lane's two sanctioned defect sites (kernel/src
grant: vmx.rs probe decode + gate, and the error-type
chain into the vm.rs teardown arm; zero other production
bytes). Zero edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25EF-REV-1 (m) | CLOSED | Integrator-healed on the review merge: the committed diff3 base-marker residue no longer stands in TRACK-U (no `|||||||`-leading line anywhere in the document); verified green at base -- `defect_m_w25ept_rev1_tracker_orphan_marker` ok. |
| F-W25EF-REV-2 (m) | CLOSED | `init_bsp_probe` (kernel/src/arch/x86_64/vmx.rs) now decodes `IA32_VMX_EPT_VPID_CAP` bit 20 (INVEPT supported) and bit 25 (type-1 single-context, informational) into `VmxCapabilities::{invept_supported, invept_single_context}`, recorded next to the existing 4-level/WB/AD decodes; `Ept` carries `invept_supported` from the probe and `flush_retired_invept` gates the `invept_single_context` issue site on it -- unsupported takes `Err(VmxError::MissingEptCapability)` on the existing fail-closed path (root retained), never the privileged instruction; an EPT-capable/INVEPT-less part refuses rather than #UD at teardown. `defect_m_w25ept_rev2_invept_capability_unchecked` flipped green by the real fix. |
| F-W25EF-REV-3 (n) | CLOSED | The F-EPT-1 path carries one error type: `flush_retired_invept` now returns `Result<(), VmxError>` and propagates `invept_single_context`'s typed error via `?` (remote-CPU refusals carry `VmxError::InveptUndeliverable`, the capability refusal `VmxError::MissingEptCapability`); the typed error flattens once at the vm.rs teardown `&'static str` boundary via `invept_err_reason`, so teardown's signature, the SVM arm, and every quarantine/fail-closed reason string stand verbatim. `defect_n_w25ept_rev3_error_type_inconsistent` flipped green by the real fix. |
| F-W25EF-REV-4 (n) | CLOSED | Integrator-healed on the review merge: r41_2:928 carries the `heal (integrator, rev-w25-ept-fixes F-W25EF-REV-4)` comment with `invept` removed from the absent set, and r_vmm_rev1's bound census was re-aimed to the merged truth (`bound_census_counts_match_merged_source` asserts `5usize`); verified green at base -- `defect_n_w25ept_rev4_sibling_lexical_heal_incomplete` ok. |

Defect pins: `defect_m_w25ept_rev2_invept_capability_unchecked`,
`defect_n_w25ept_rev3_error_type_inconsistent` (both
flipped green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_ept_fixes.rs`; the
integrator-healed `defect_m_w25ept_rev1_tracker_orphan_marker`
and `defect_n_w25ept_rev4_sibling_lexical_heal_incomplete`
are green at this base untouched. The corr module
`kernel/tests/r01a-host/src/r_corr_w25_ept_fixes.rs`
re-derives the healed states host-side.
