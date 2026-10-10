# REV-CORR-VMX-WORLDSWITCH -- hostile re-verification of the corr merge

Lane `rev-corr-vmx-ws` (dispatch `rev-w25-corr-vmx-worldswitch-rev`),
branch `rev/w25-corr-vmx-worldswitch-rev`, PR base `wave1/integration`.

Hostile independent re-verification of merge `51848a8ff` (PR #799,
corr-w25-fix-vmx-worldswitch-rev) onto `wave1/integration`. Verified
via `git show 51848a8ff`: FIRST parent `628049c2c` = pre-merge
integration tip; SECOND parent `aede3a654` = corr lane tip.
Merge-base `343d318bf`; corr lane records/head commit `a65e4f4dc61e`
(frozen as `LANE_HEAD` in the corr pin) is an ancestor of the merge.
Reviewed at merged tip `de7ecec04` -- the later PR #800 merge
`8766b231b` (corr-w25-fix-pmm-cdt-rev, record-only on disjoint
surfaces) sits between the merge under review and this tip.

The corr lane claimed to heal F-VWS-REV-1..3 from
rev-w25-fix-vmx-worldswitch (PR #796, merge `5c06a0f99`). Every claim
below was re-derived from the merged bytes, not the lane's own docs.

Pin module: `kernel/tests/r01a-host/src/r_rev_corr_vmx_ws.rs`.
Evidence: `kernel/logs/rev-corr-vmx-ws/`; sidecar
`kernel/logs/solo-integration/rev-corr-vmx-ws.cmd.txt`; TRACK-U END
row `| rev-corr-vmx-ws |`; ledger section
`### rev-corr-vmx-ws findings` in `docs/tracku/AUDIT_FINDINGS.md`.
Naming: dispatch spelled `rev-w25-corr-vmx-worldswitch-rev`;
committed artifacts use the short stem `rev-corr-vmx-ws` per the
sibling stem convention, except the pin module which keeps the gate
filter's name `r_rev_corr_vmx_ws.rs`.

VERDICT: SOUND -- 0c/0M/0m/3n/1nn. All three heals verify REAL on
the merged bytes; the merge is byte-honest; the integrator's
disclosed touches (ledger MERGED flips + both pins' census re-aims)
are exactly what the merge message says. Four record-only
observations (n/nn) ride the ledger; none need a corr lane.

## Merge identity

- tip = `51848a8ff` = merge of PR #799 into wave1/integration.
- Parents: `628049c2c` (integration) + `aede3a654` (lane). Verified:
  `git rev-list --parents -n1` returns exactly three columns.
- `git diff --name-only aede3a654..51848a8ff` = 12 files, all
  records/junction surfaces: `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `docs/tracku/AUDIT_FINDINGS.md`, `docs/tracku/AUDIT_IPC_THREADS.md`,
  `kernel/logs/audit-ipc-threads/{census,sites}.txt`,
  `kernel/logs/audit-ipc-threads/suite.log`,
  `kernel/logs/solo-integration/audit-ipc-threads.cmd.txt`,
  `kernel/tests/r01a-host/src/{lib.rs,r_audit_ipc_threads.rs,
  r_corr_w25_fix_vmx_worldswitch_rev.rs,r_rev_fix_vmx_worldswitch.rs}`.
  ZERO kernel/src bytes -- no graft edits anywhere (the empty
  kernel/src delta is trivially a subset of the empty
  merge-base..first-parent set).
- Every lane-declared surface is byte-identical tip-vs-merge
  (`git diff --quiet` clean): svm.rs, vmx.rs, vmxrun.rs, vm.rs,
  context.rs, `docs/tracku/CORR_W25_FIX_VMX_WORLDSWITCH_REV.md`,
  `docs/tracku/reviews/w25-fix-vmx-worldswitch.md` (addendum),
  the corr pin file, the corr sidecar, and all five corr evidence
  files.
- Both reviewed pin files (`r_rev_fix_vmx_worldswitch`,
  `r_corr_w25_fix_vmx_worldswitch_rev`) carry ONLY the disclosed
  integrator census re-aim: every `+`/`-` line in their
  LANE_TIP->MERGE diffs is a census literal (`1_212`->`1_214`,
  `1_425`->`1_427`, defect-site base `1_401/1_404`->`1_408/1_411`,
  `173_001`->`173_098`) or its assert message. Verified line-by-line.

## Per-finding verdict table

| Finding | Claimed heal | Verdict | Evidence |
|---------|--------------|---------|----------|
| F-VWS-REV-1 (m) | per-run `vmwrite VMCS_HOST_CR3 = read_cr3()` in `configure_vmcs_execution_controls` (every entry, both backends); SVM side gets VMSA.CR3 0x550 stub write | TRUE -- healed | vmx.rs:1758-1766 `vmwrite_checked(VMCS_HOST_CR3, read_cr3(), "host_cr3")` inside the unconditionally-called exec-controls author (call site vmxrun.rs:235, `first_entry` computed :249); svm.rs stub `mov rcx, cr3` -> `mov [rax + 0x550], rcx` per entry between RIP write (:0x578) and host-VMSAVE (`.byte 0x0f,0x01,0xdb`) |
| F-VWS-REV-2 (m) | gated context.rs xcr0/pkru helpers; capture pre-entry, restore FIRST post-exit inside vmlaunch + vmresume closures and svm_vcpu_run's without_interrupts window | TRUE -- healed | context.rs `pub unsafe fn xcr0()`/`xcr0_write`/`pkru()`/`pkru_write` (CPUID.7:ECX[3] + CR4.PKE and XSAVE gates; `None` round-trips to no-op); vmxrun.rs captures `let host_xcr0 = context::xcr0()`/`host_pkru` x2, restores via `xcr0_write(mask)`/`pkru_write(value)` >=4 each; vm.rs svm_vcpu_run window orders capture < stub < restore < guest `_fxsave64` |
| F-VWS-REV-3 (n) | `pushfq`/`pop rcx`/`and ecx, 0xfffffdff` -> VMSA 0x570 per entry, IF masked | TRUE -- healed | svm.rs stub per-entry chain `pushfq` < `pop rcx` < `and ecx, 0xfffffdff` < `mov [rax + 0x570], rcx` < host-VMSAVE; exactly one `mov [rax + 0x570], rcx` site in the file; the populate-time `vmsa_write_u64(virt, VMCB_SAVE_RFLAGS, svm_read_rflags())` seed stays but is superseded before the first vmrun |

## Attack-by-attack results

1. **Merge identity** -- PASS. Two-parent shape, parents verified,
   merge-base `343d318bf`, `LANE_HEAD a65e4f4dc61e` is an ancestor.
   Tip->merge kernel/src delta: EMPTY (zero graft). Lane-declared
   surfaces byte-identical. Remaining 12-file delta is
   records/junction only.
2. **VMX host CR3 on every entry** -- PASS. The vmwrite lives in
   `configure_vmcs_execution_controls`, which `vmm_vcpu_run`'s VMX
   arm calls at vmxrun.rs:235 -- before `first_entry` is computed at
   :249, so BOTH the vmlaunch closure (:1041) and the vmresume
   closure (:1084) ride the refresh. No early return inside the
   author can run the guest on a stale field (a `?` arm returns
   before any entry; an entry never happens without a successful
   return). The read happens at arm time per call -- the entering
   thread's own CR3, which is exactly what the door ran under and
   what the scheduler restores to this CPU on resume.
3. **SVM VMSA.CR3 per run entry** -- PASS. `mov rcx, cr3` /
   `mov [rax + 0x550], rcx` execute inside `svm_vmrun_stub` on every
   call (rax = direct-map alias of host_save_pa), ordered after the
   RIP write and before the host-VMSAVE. Verified ordering pin.
4. **XCR0/PKRU window integrity** -- PASS. Helpers are correctly
   gated (`xcr0` via `xsave_enabled_mask` CPUID+CR4.OSXSAVE; `pkru`
   via CPUID.7:ECX[3] + CR4.PKE; writes no-op on `None`; `pkru_write`
   re-probes). On all three windows the captures run pre-entry and
   the restores run immediately after the entry call returns --
   textually FIRST post-exit, before the guest fxsave mirror, and
   the slice between `let status = <entry>` and the guest fxsave
   contains no `return`, `?`, `panic`, `unwrap(`, or `expect(`. No
   error path can strand a guest-clobbered XCR0/PKRU: the stub/entry
   asm itself is the only step between the capture and the restore.
   (VMX `vmlaunch`/`vmresume` entry-status paths land in `status`
   and still flow through the restores.)
5. **RFLAGS per entry with IF masked** -- PASS. `and ecx, 0xfffffdff`
   clears IF (bit 9) while preserving every other captured flag;
   `and` on ecx also zero-extends rcx so VMSA.RFLAGS upper bits land
   MBZ-clean. Exactly one `mov [rax + 0x570], rcx` site exists; the
   only other RFLAGS write is the populate seed (recorded as
   F-VWS-CORR-REV-2, superseded before any exit).
6. **Union byte-honesty** -- PASS. TRACK-U at merge carries both the
   lane row `| corr-w25-fix-vmx-worldswitch-rev |` and the
   integration row `| audit-ipc-threads |` plus the still-present
   `| rev-w25-fix-vmx-worldswitch |` (dedup kept the healed row, no
   row eaten -- one of each). lib.rs at merge carries
   `r_corr_w25_fix_vmx_worldswitch_rev` + `r_audit_ipc_threads` +
   `r_rev_fix_vmx_worldswitch` decls. Ledger carries the three
   `| corr-w25-fix-vmx-worldswitch-rev | MERGED @PENDING |` flips
   (integrator's disclosed action; follow-up commit `e1f8a980d`
   stamps the sha -> `MERGED @51848a8ff`, verified live). The review
   doc's append-only `## Corrective addendum` section is present at
   merge.
7. **Defect flips are real literals** -- PASS. The rev pin's three
   `defect_*` fns still exist verbatim; their green at merge is from
   the healed literals on kernel/src bytes (asserted by the heal
   re-derivation pins), not edited asserts. Both pins' tip->merge
   diffs are confined to census literal lines (pin
   `rev_defect_flips_real_and_reaim_only`).
8. **Census arithmetic honesty** -- PASS. At merge `51848a8ff`:
   TRACK-U `| ` rows 1,214; `pub mod ` decls 1,427; `fn defect_`
   text sites 1,414 (= rev pin's 1,408+mine(6) = corr pin's
   1,411+mine(3)); kernel/src dir_loc 173,098 -- all re-derived
   independently and matching both pins' re-aimed literals exactly.

## New findings (record-only; ledger rows under `### rev-corr-vmx-ws findings`)

| ID | Sev | Site | Note |
|----|-----|------|------|
| F-VWS-CORR-REV-1 | nn | kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs + r_rev_fix_vmx_worldswitch.rs | Ambient lifecycle reds at tip: the corr pin's `corr_defect_pins_verbatim` asserts `| OPEN |` tails the integrator flips at merge (designed lifecycle -- the flip is the point), and `corr_census_cells_live` asserts merge-tip literals since drifted by PR #800's TRACK-U row (+1). Identical class on sibling `r_corr_w25_fix_pmm_cdt_rev` and the rev pin's own census. Universal post-merge drift, not a heal defect. |
| F-VWS-CORR-REV-2 | n | kernel/src/arch/x86_64/svm.rs:2127 (seed) + svm.rs:1758-1764 (per-entry write) | `populate_hsave` still seeds `VMCB_SAVE_RFLAGS` from unclamped `svm_read_rflags()` -- the defect pin's `clamped` arm stays open while the `stub_writes` arm healed it. Exposure zero: the stub write always lands before the first vmrun. |
| F-VWS-CORR-REV-3 | n | kernel/src/arch/x86_64/vmx.rs:1578 (seed) + vmx.rs:1758-1766 | The first_entry-gated `configure_vmcs_host_state` keeps a now-shadowed `VMCS_HOST_CR3` seed write -- same value, same thread, earlier-in-time author unconditionally rewrites it. Redundant, harmless. |
| F-VWS-CORR-REV-4 | n | kernel/src/arch/x86_64/vmxrun.rs:1050-1055,1091-1096 + kernel/src/vm.rs:3686-3693 | The pre-entry `xcr0_write(mask)`/`pkru_write(value)` re-asserts the just-captured live pair -- semantically inert; the real pin is the post-exit restore. A stale-at-capture value would be re-asserted as "host provision", but unreachable: every window restores before leaving, so window entry always observes the provisioning value. Documented honestly as the host-provisioned bound. |

## Honest negatives (checked, verified not-a-defect)

- The vmwrite ordering inside `configure_vmcs_execution_controls`
  sits after the per-entry VPID write; a `?` on any earlier vmwrite
  fails `vcpu_run` BEFORE any entry -- no stale-field exposure.
- The `first_entry` `configure_vmcs_host_state` seed at vmx.rs:1578
  rewrites `VMCS_HOST_CR3` with `read_cr3()` on the same thread later
  in the same call -- consistent, redundant only (recorded).
- `pkru_write` re-probes `pkru()` before `wrpkru`; a mid-window
  CR4.PKE flip would skip the restore, but host CR4 cannot flip
  inside the window (guest programs guest CR4; host CR4 is
  VMSA/VMCS-resident), so the re-check is defensive only.
- `xcr0_write` carries no internal gate (raw `_xsetbv(0, mask)`) --
  every caller passes a mask captured under `xcr0()` (the live mask),
  so the write is lawful; contract documented on the helper.
- `pushfq`/`pop rcx` inside the stub is balanced before the
  `[rsp]`/`[rsp+16]` slot reads -- the 9-push slot arithmetic is
  undisturbed.
- Merge-message claim "Rev pin 19/19 + corr pin 8/8 green" holds at
  the frozen lane head; at the merged tip the corr pin's verbatim
  pin reads red by its own OPEN-assert design (see F-VWS-CORR-REV-1).

## Census re-derivation (live at this lane's tip `de7ecec04`+lane)

- TRACK-U `| ` rows: 1,216 (1,215 ambient + this row).
- lib.rs `pub mod ` decls: 1,429 (1,428 ambient + this decl).
- `fn defect_` text sites under kernel/tests/r01a-host/src: 1,414
  (this pin carries zero defect pins -- the census needle rides a
  concat, leaving no literal site; base == total).
- kernel/src wc-metric loc: 173,341 (unchanged -- record-only lane).

## Evidence

- `kernel/logs/rev-corr-vmx-ws/merge-evidence.txt` -- rev-list
  parents, merge-base, is-ancestor, name-only diffs, per-surface
  `git diff --quiet` results, pin-file re-aim diff dump,
  census-at-merge recomputation.
- `kernel/logs/rev-corr-vmx-ws/heal-evidence.txt` -- verbatim source
  excerpts of every healed literal with file:line.
- `kernel/logs/rev-corr-vmx-ws/suite.txt` -- this pin's gate run.
- `kernel/logs/rev-corr-vmx-ws/abi-freeze.txt` -- gate tail.
- `kernel/logs/rev-corr-vmx-ws/fmt.txt` -- rustfmt on own file.
- `kernel/logs/solo-integration/rev-corr-vmx-ws.cmd.txt` -- sidecar.
