# W25-VMX-EPT -- live-map invalidation + CR0/EFER legality

Lane `w25-vmx-ept` on branch `fix/w25-vmx-ept`, PR base `wave1/integration`.
Closes the two findings the static audit ledger
(`docs/tracku/AUDIT_FINDINGS.md`) assigned this lane
(`w25-vmx-ept | IN-LANE`), implemented in `kernel/src` under the
dispatch's fix-lane grant (the w25-sched-idle / w25-cap-destroy
precedent). Branched off `origin/wave1/integration` tip `21eaac25e`.

## F-VMX-01 (P1): live-map mutation issued no invalidation

`GuestMemoryObject::unmap_4k` (`kernel/src/vm.rs`) dispatched to
`ept.unmap_4k` / `ept.unmap_leaf` / `npt.unmap_4k` / `npt.unmap_leaf`
-- the PTE was cleared but NO context-scoped invalidation was issued
on any path. `flush_retired_invept` is retire-only (its body is
verbatim-pinned by the w25-ept-fixes family and is untouched). A CPU
that ever ran the guest kept the cached GPA->HPA translation, so the
"unmapped" frame stayed reachable until an unrelated invalidation.
The same class applies to MAP (install): a fresh mapping under a
stale cached translation resolves wrong for the same CPUs.

Fixed shape (VMX):

1. `Ept::live_mutation_invept_gate(mask)` -- a NEW `impl Ept`
   method (the retired-root flush keeps its pinned body) walks the
   recorded run-CPU mask `flush_cpu_mask` (the `record_run_cpu`
   history written at every `run()` entry -- the pre-existing
   vm.rs CPU-history mechanism, reused). Any bit naming a CPU other
   than the issuing CPU refuses `VmxError::InveptUndeliverable`
   (remote delivery is not wired -- fail-closed, never a fabricated
   broadcast); a nonzero mask on a part lacking BOTH parsed cap
   bits (`invept_supported` bit 20 AND `invept_single_context`
   bit 25 -- the field now rides `Ept` from `init_bsp_probe`)
   refuses `VmxError::MissingEptCapability`. `mask == 0` means the
   guest ran nowhere: nothing is cached, no capability is needed,
   Ok.
2. `Ept::flush_live_invept(mask)` re-gates (self-contained
   contract) and issues the single-context INVEPT on the LIVE
   `self.eptp` inside the `mask != 0` arm. INVEPT is architected on
   an in-use EPTP -- the retired-root constraint belongs to the
   teardown caller, not the instruction.
3. `unmap_4k`'s Vmx arm: load mask -> gate BEFORE the PTE write ->
   `ept.unmap_4k`/`unmap_leaf` -> `flush_live_invept`. A refused
   gate leaves the mapping intact -- the same transient Err class
   as the interior-split refusal (SYS_GMEM_UNMAP retries;
   `unmap_frame_translations` retains the frame). The typed
   VmxError flattens through `invept_err_reason` into the
   documented `InvalidMapping` string.
4. `backend_map_range`'s Vmx arm: gate BEFORE the walk (an
   undeliverable set refuses the install with no PTE written and
   nothing for the unwind to sweep), issue only when the walk
   committed -- `if installed.is_ok()`. The unwind's own removal
   legs need no flush: the leaves they clear were never
   guest-walked.
5. `unmap_range_reverse` (the map-failure unwind) is intentionally
   untouched -- its clears cover leaves the guest never resolved,
   and its internals are verbatim-pinned.

Fixed shape (SVM -- verified coverage, documented residual):

VMX lacks an entry-time flush control, which is why EPT needs the
explicit INVEPT. SVM's NPT equivalent already runs: vm.rs programs
`vmcb.set_tlb_control(0x3)` on EVERY `run()` entry -- the
guest-ASID TLB flush drops this guest's cached NPT-derived
translations before its next VMRUN, so a live unmap is covered for
any vCPU that exits and re-enters. The documented residual: a vCPU
mid-run on a remote CPU holds its cached translation until that
CPU's next exit+entry -- the same in-flight window shape as the
EPT mask's remote-CPU refusal. `Npt::unmap_4k` / `unmap_leaf`
carry the equivalence + residual doc comments.

## F-VMX-02 (P1): `emulate_cr0_write` composed LMA from PG alone

`emulate_cr0_write` (`kernel/src/arch/x86_64/vmx.rs`) ran
`if value & CR0_PG != 0 { efer |= EFER_LMA; } else { efer &= !EFER_LMA; }`
-- LMA derived from CR0.PG alone, no LME conjunct. A guest in
legacy mode (EFER.LME=0) writing CR0.PG got LMA=1 -- the
architecturally illegal LMA=1/LME=0 composition (silicon reads
LMA = LME && PG), which `sync_ia32e_entry_bit` then propagated
into the VMCS entry controls.

Fixed shape: `LMA = (CR0.PG && EFER.LME)` --

```rust
if value & CR0_PG != 0 && efer & EFER_LME != 0 {
    efer |= EFER_LMA;
} else {
    efer &= !EFER_LMA;
}
```

-- the same derivation `sreg_effective` runs at the EFER door.
Clearing PG still clears LMA (that leg was already right);
PG without LME now also clears LMA, and the full PE/LME/PG
legality question stays at the WRMSR door (`w21_efer_gp`,
unchanged). The `r_corr_w21_efer_door::corr_rev3_cr0_lma_residual_named`
tripwire (`!body.contains("EFER_LME")`) fired exactly as designed
-- its bound is re-aimed at the fixed conjunct.

## Scope

kernel/src bytes limited to the dispatch's grant:
`arch/x86_64/vmx.rs` (the Ept cap field, `live_mutation_invept_gate`
+ `flush_live_invept`, `emulate_cr0_write`) +
`arch/x86_64/svm.rs` (the NPT removal doc) + `vm.rs` (the two Vmx
arms). Everything else is records/test-domain: the pin file
`kernel/tests/r01a-host/src/r_fix_vmx_ept.rs`, the re-aimed
`r_corr_w21_efer_door.rs` bound, lib.rs x3 admits, the TRACK-U END
row, this doc, the sidecar, .gitignore negations, gate evidence
under `kernel/logs/w25-vmx-ept/`.

## Evidence

- Host pins `kernel/tests/r01a-host/src/r_fix_vmx_ept.rs` -- 8
  tests: unmap arm gate-before-write/issue-after ordering; install
  arm gate-before-walk/issue-on-commit ordering; the vmx.rs gate's
  remote-walk + both-bits refusal + mask==0 no-op and the live
  flush's re-gate -> mask-arm -> issue order; SVM TLB_CONTROL
  equivalence + residual doc presence; the LME && PG conjunct plus
  the corr-pin re-aim consistency; a ModelOnly behavioral funnel
  (map/unmap/remap stays coherent); scope guard; bookkeeping.
- Paired r01a-host suite base-vs-head comm diff + verbatim tails
  in `kernel/logs/solo-integration/w25-vmx-ept.cmd.txt`; per-gate
  logs under `kernel/logs/w25-vmx-ept/`.
