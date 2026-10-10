# REV_CORR_VMX_RIP_ORDER -- hostile re-verification of corr-w25-vmx-rip-order (PR #817)

Lane: `rev-corr-vmx-rip-order` (record-only). Reviewed merge
`b61fea65e90f3f97842efaded8bc13659602da29` onto
`wave1/integration` (parents
`aa2e667dc58d90c185a9b1c699b0d925f86252dc` integration-side = the
corr-w25-vcpu-pending-relatch merge PR #815,
`6a782c8196a9d53167548f92939520027b93a94e` corr lane tip;
merge-base `48e7b79aca0dbeec3974978f5a13b2b393089f5e` -- the lane's
own fork point, two merges of divergence). Subject: the corr lane's
heal of F-VR-1 (M, `sync_regs_from_vmcs` consumed `regs.rip` BEFORE
`advance_guest_rip` wrote the post-retire `VMCS_GUEST_RIP`, so the
parked image latched the fault RIP and the next entry's
unconditional `apply_regs_to_vmcs` rewound the guest onto the
exited instruction -- every arm-advanced exit re-executed forever
and `VcpuReg::Nrip` reads lied). Reviewed at merged tip
`73d9245318d0f20ad079f3e5d1c11b7b641e1ec7` (= this lane's base;
`origin/wave1/integration` and `origin/wave1-integration` agree;
re-cut once for the corr-w25-lsr-rev1 merge PR #823). Subject
review doc `docs/tracku/AUDIT_VM_RUNLOOP.md`; corr doc
`docs/tracku/CORR_W25_VMX_RIP_ORDER.md`. Review pin
`r_rev_corr_vmx_rip_order`; sidecar
`kernel/logs/solo-integration/rev-corr-vmx-rip-order.cmd.txt`;
evidence `kernel/logs/rev-corr-vmx-rip-order/`.

## VERDICT: SOUND -- 0c/0M/0m/1n

The claimed F-VR-1 heal re-derives clean at the merged tip. The
merge is a real two-parent merge whose first-parent->merge
kernel/src delta is exactly `vmx.rs` +11/-0 + `vmxrun.rs` +22/-5
(net +28, the disclosed heal) and whose lane-tip->merge kernel/src
delta is exactly `vm.rs` -- the pending-relatch content unioned in
(byte-equal to the first parent's blob `79e0980acc`). The heal
blobs are byte-identical lane-tip == merge == tip. Every other
merge delta file is a records surface or a disclosed integrator
re-aim; the junctions are union byte-honest with only the four
disclosed finding-row re-resolutions in the ledger. The audit
pin's `defect_vr1_parked_rip_is_post_advance` assert stands
verbatim and flips green on the real `regs.rip` re-fold literal,
never an assert edit. The merge->tip kernel/src window is fully
attributable to subsequent documented merges. The heal machinery
survives the same hostile lens that minted the finding.

One finding minted -- F-U31-REV-1 (n): the `r_u31` census tuple's
loc cell is stale at the review tip (pinned `174_753`, live
174,804) -- the corr-w25-vcpu-lifecycle-order merge grew
kernel/src +51 and neither it nor its janitorial re-aim pass
re-aimed the tuple, the first miss in an unbroken five-merge
re-aim chain. `fix lane pending | OPEN |`.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`b61fea65e` is a two-parent merge: first parent `aa2e667dc` (the
pending-relatch merge), second `6a782c819` (the corr lane tip). The
merge-base resolves to `48e7b79ac` -- the lane forked off the
integration tip before the pending-relatch merge landed, so the
fork carries two merges of divergence. The production delta shape
is clean:

- The first-parent->merge `kernel/src` delta is exactly the heal:
  `vmx.rs` +11/-0 and `vmxrun.rs` +22/-5 (net +28, the disclosed
  figure).
- The lane-tip->merge `kernel/src` delta is exactly `vm.rs` --
  the pending-relatch heals unioned in from the first parent's
  tree (the lane forked before `aa2e667dc` merged); merge blob ==
  first-parent blob `79e0980acc`.
- The heal blobs are byte-identical lane-tip == merge == tip
  (`vmx.rs` `ff16a3f2`, `vmxrun.rs` `2b57a073`).
- Every other merge delta (48 files) is a records union surface:
  the junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `lib.rs`), docs (the audit doc's fused
  addendum, `R0_14_TCB_STATEMENT.md` fused cells), the sibling
  lane's evidence (`kernel/logs/corr-w25-vcpu-pending-relatch/`
  + sidecar unioned in from the first parent), and pin files (the
  disclosed re-aim classes only).

### 2. Union byte-honesty -- CLEAN

- `.gitignore`: two minus lines, a blank and the relocated
  `# solo-integration/` comment -- zero content-line drops.
- `TRACK-U-NATIVE-USERLAND.md`: zero minus lines (pure +1 row
  union).
- `lib.rs`: two minus lines -- the lane's own `| audit-vm-runloop |`
  + `| corr-w25-vmx-rip-order |` ROWS lines refactored into the
  fused rows carrying both sides' Re-aim comments (the union keeps
  the audit seat on both sides; the dup `| audit-vm-runloop |`
  seat is the disclosed union artifact).
- `AUDIT_FINDINGS.md`: exactly four minus lines -- the F-VR-1,
  F-VR-2, F-VR-3, F-VR-4 finding rows re-resolved by the union
  (each armed OPEN in the lane's copy).
- `R0_14_TCB_STATEMENT.md`: exactly four minus lines -- the arch
  cluster row, the top-level row, the total row, the section-3.1
  arch-total row (the disclosed fused cells).
- `AUDIT_VM_RUNLOOP.md`: exactly two minus lines -- the lane's own
  `## Corrective addendum (corr-w25-vmx-rip-order)` header and its
  `| F-VR-1 | CLOSED |` row refactored into the fused section.
- Pin removals are the disclosed classes only: audit pin 17
  (per-row `| OPEN |` want + the F-VR-2/3/4 defective-evidence
  needles swapped to healed literals + census literals + Re-aim
  comment/wrapper lines), lsr pin 12, corr pin 8, pairing pin 5,
  eleven live pins x4, three live pins x3, fourteen live pins x1,
  `r_u31` x2 (the `173_902`/`830` tuple cells), pending-relatch 0.

### 3. F-VR-1 heal -- REAL

The mechanism re-derives positionally on live code:

- `vmx::sync_regs_from_vmcs(regs, &frame)` keeps its pre-retire
  seat at vmxrun.rs:1367 (F-VXD-6 ordering intact -- the cr-access
  arms still consume its rsp/frame).
- `vmx::advance_guest_rip()` runs at :1506 for the advancing set;
  `advance_guest_rip_by` writes only `VMCS_GUEST_RIP` (vmx.rs:2089;
  no `VMCS_GUEST_RSP`/`VMCS_GUEST_RFLAGS` vmwrite in the fn body --
  rsp/rflags are never written by the retire).
- `regs.rip = vmx::read_guest_rip()` lands at :1519 -- AFTER the
  advance and BEFORE the HLT/`Pause` early return (:1521) and the
  record build (:1528); a vmread failure maps through
  `vmx_err_to_vmm` via `?` (no `let _ =` swallow).
- `vmx::read_guest_rip()` (vmx.rs:2109-2112) vmreads
  `VMCS_GUEST_RIP`.
- `exit_advances_rip`'s advancing set is exactly
  {CPUID, HLT, IO_INSTRUCTION, RDMSR, WRMSR, CR_ACCESS} -- a
  `matches!` over six `|` alternates, nothing else.
- `apply_regs_to_vmcs` writes `VMCS_GUEST_RIP <- regs.rip`
  unconditionally (vmx.rs:3171, no `if` guard above the write) at
  both vmxrun call sites (:273 first entry, :294 resume).
- `VcpuReg::Nrip => self.rip` (vm.rs:4147) now reads the
  post-advance truth.

New-defect sweep over the heal machinery: the re-fold is
unconditional on every exit that reaches it -- the region between
the trio sync and the re-fold carries no `return` legs (the only
escapes are `?` propagations), so every exit that ran the sync
also re-folds. For non-advancing exits the re-fold re-reads the
same fault RIP the sync latched (a no-op); for entry-failed /
efer-gp exits the advance is skipped and the re-fold re-reads the
un-advanced truth (consistent with the sync). The SVM arm is the
named boundary, not healed (its own `set_guest_rip` commits inside
its own exit fold).

### 4. Defect flips -- REAL

`defect_vr1_parked_rip_is_post_advance` asserts
`adv < sync || run[adv..].contains("regs.rip")` -- verbatim (the
merge's audit-pin minus-lines are the disclosed re-aim classes
only) and green via the real `regs.rip` re-fold literal at :1519,
never an assert edit beyond tagged Re-aim comments. The corr pin's
re-derivations stand verbatim
(`healed_literal_rederivation`/`healed_mechanism_rederivation`/
`heal_scope_diff`/`corr_defect_pins_verbatim`/`audit_doc_addendum`)
and green at tip. The sibling heals' literals ride in vm.rs at tip
(`vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;` for F-VR-2,
the `set_int_control` twin, `struct SvmEntryRelatch` for F-VR-3,
`static W17_MODEL_DROP` for F-VR-4; the F-VR-5/F-VR-6/F-VR-7
lifecycle heals landed via corr-w25-vcpu-lifecycle-order).

### 5. Integrator disclosures -- HONEST

- Ledger: `| F-VR-1 | ... | corr-w25-vmx-rip-order | MERGED |`
  (F-VR-2, F-VR-3, F-VR-4 stamped MERGED by
  corr-w25-vcpu-pending-relatch; F-VR-5, F-VR-6, F-VR-7 stamped
  MERGED by the later corr-w25-vcpu-lifecycle-order at tip).
- Audit doc: the `## Corrective addendum (corr-w25-vmx-rip-order)`
  section carries the `| F-VR-1 | CLOSED |` row.
- Stray remnants: exactly six `+`-prefixed diff lines were present
  in the doc AT the merge (the lane's own paste artifact at
  :202-207); the integrator's later janitorial pass stripped them
  -- zero remain at tip (`grep -n '^+'` empty).
- Census at merge `b61fea65e` re-measured exactly: TRACK-U rows
  1,229 / lib.rs decls 1,443 / defect sites 1,466 / kernel/src
  newline loc 174,034 / dir_loc 174,035 / u31 unsafe recipe 834 /
  lexical SCOPE 2,322 / R0_14 fused cells arch 21,661, top-level
  8,290, total 174,035.

### 6. Marker scan + merge-diff audit -- CLEAN

`^(<{7}|>{7}|\|{7})` across every file the merge touched: empty.
Every merge-delta file is a records surface or the disclosed vm.rs
union graft; no undisclosed production edit.

### 7. Merge->tip window -- DISCLOSED

`kernel/src` delta `b61fea65e..73d924531` == {cap/space.rs, vm.rs,
vm/guest_apic_runtime.rs}: the space-doors merge `8f4e9c906`
(P1->M = cap/space.rs only) + the lifecycle merge `0e082167d`
(P1->M = cap/space.rs + vm.rs + vm/guest_apic_runtime.rs). The
janitorial tip commit `775edf04b` and the lsr-rev1 merge
`73d924531` are records-only for kernel/src. `vmx.rs`/`vmxrun.rs`
are byte-identical merge->tip.

## Finding opened

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-U31-REV-1 | n | `r_u31::u31_lib_end_and_recount`'s tuple loc cell reads `174_753` but the live newline-byte recipe measures 174,804 -- the corr-w25-vcpu-lifecycle-order merge grew kernel/src +51 (cap/space.rs +19, vm.rs +26, guest_apic_runtime.rs +6) and neither it nor its janitorial re-aim pass touched `r_u31.rs` -- the first miss in an unbroken five-merge re-aim chain (space-doors/vmx-rip-order/ipc-pairing/pmm-freedoc/pending-relatch each re-aimed the cell). Form-vs-value defect: the cell is stale, the recipe live. | kernel/tests/r01a-host/src/r_u31.rs:580 | fix lane pending | OPEN |

## Residuals (not reported -- ambient classes)

- `defect_n_lsrrev1` was armed-red when this review began and is
  now healed by PR #823 (F-LSR-REV-1 MERGED; R0_14 cap/ cell
  20,658 bare-first).
- Old-literal/spine drift in `r_audit_vmx_worldswitch`,
  `r_audit_vspace_memory`, `r_audit_fault_entry`,
  `r_audit_irq_ipi`, `r_mm_audit1` (dispatch-named ambient).
- `r_rev_corr_ipc_pairing::census_cells_live` live cells stale
  (rows 1_232 vs live 1_237) -- the pre-existing drift class,
  skipped by three merges and tolerated by sibling revs.
- R0_14 `vmxrun.rs (1,627 lines)` parenthetical vs actual 1,644 --
  identical at base `aa2e667dc` and fork `48e7b79ac` (pre-existing
  stale doc cell, not merge-introduced).
- R0_14 total unsafe cell `830` vs u31 recipe 834 -- pre-existing
  drift carried untouched through the merge (u31's own cell was
  re-aimed correctly to 834).
- The u31 re-aim comment's "+4 unsafe in vmx/vmxrun heals" is
  arithmetically sloppy (830 -> 834 = +4 pinned-vs-pinned, but the
  real heal delta was +1 and +3 was stale-drift catch-up); the
  pinned value is live-true -- narrative imprecision, not a defect.
- `sync_regs_from_vmcs`'s own doc comment still says "run AFTER
  `advance_guest_rip`" while the call site is pre-advance -- the
  heal chose the post-advance re-fold instead of moving the sync;
  the stale doc text is cosmetic.
- `docs/tracku/reviews/w25-fchmodat2.md` quotes `<<<<<<< HEAD` /
  `>>>>>>>` inside a fenced block (a verbatim finding quote,
  outside the merge window) -- not a real marker.

## Evidence + gates

- `kernel/logs/rev-corr-vmx-rip-order/`:
  `merge-identity.txt`, `union-census.txt`, `heal-rederivations.txt`,
  `paired-attribution.txt`, `own-pins.txt`.
- Sidecar: `kernel/logs/solo-integration/rev-corr-vmx-rip-order.cmd.txt`.
- Gates: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=/home/ubuntu/repos/veridian-os cargo test
  --manifest-path /home/ubuntu/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_vmx_rip_order` + `bash tools/check-abi-freeze.sh`
  + `rustfmt --edition 2021` on the pin file only -- verbatim tails
  in the sidecar.

## Corrective addendum (corr-w25-u31-rev1)

Corrective leg at `wave1/integration` tip `f2f7bed5a` closing the
one OPEN finding. Heal shape: the literal re-aim -- the tuple
loc cell in `r_u31.rs` restored to the live newline-byte recipe
value so the cell reads the same truth the recipe measures; the
frozen pin's asserts were never edited -- the armed defect pin
flips green via the real literal.

| id | status | closure |
|----|--------|---------|
| F-U31-REV-1 | CLOSED | `r_u31::u31_lib_end_and_recount`'s tuple loc cell re-aimed `174_753` -> `174_804` (live newline-byte recipe `nl_loc` = 174,804 at the lane head; the +51 `0e082167d` lifecycle-merge debt cap/space.rs +19 / vm.rs +6 / vm/guest_apic_runtime.rs +26 that the five-merge re-aim chain missed on this one file), `Re-aim (corr-w25-u31-rev1)` provenance prepended in the cell's comment chain; files/unsafe/asm cells (250/834/171) re-derived live-true honest negatives, verbatim. `defect_n_u31rev1_u31_loc_cell_stale` + `u31_lib_end_and_recount` green at lane head. Corr doc `docs/tracku/CORR_W25_U31_REV1.md`; pin `r_corr_w25_u31_rev1`. |

The frozen findings table, verdict, coverage and every byte above
this heading are verbatim -- this addendum is append-only.
