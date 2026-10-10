# REV_CORR_IO_IRTE -- hostile re-verification of corr-w25-io-irte (PR #835)

Lane: `rev-corr-io-irte` (record-only). Reviewed merge
`284215d31a55ea7090b9567ab5dc74281de64adc` onto
`wave1/integration` (parents
`3a11400e50c3f230cb0fd0c81769eb7773034727` integration-side = the
corr-w25-ld2-bootinfo merge, `e97de199b9d64d33a3fdea5ea75cbc0d7a215859`
corr lane tip; merge-base `c5fe9808c337bd91ebff2143c46a495c89c3c0b6`
-- the lane's own fork point). Subject: the corr lane's heal of
F-IO-1 (m, `enable_unit_ir` committed GCMD.SIRTP/IRE to hardware
BEFORE the ECAP.QI guard -- an IR-but-no-QI unit armed interrupt
remapping over an orphaned all-zero IRTE table whose IEC writes
could never be flushed), F-IO-2 (m, `release_msi_route` discarded
`unprogram_msi_irte` via `let _ =` -- the owner verdict carried
no hardware-revert verdict; a failed IEC freed the band slot +
vector beside a possibly-stale cached route), F-IO-3 (n,
attach-side IRTE teardown arms discarded `unprogram_device_irte`
via `let _ =` while sibling teardowns logged residue). Reviewed
at merged tip `2fcdfc2094a6be8e3670163d34f7918db88260ed` (= this
lane's base; `origin/wave1/integration` and
`origin/wave1-integration` agree). Subject review doc
`docs/tracku/AUDIT_IOMMU.md`; corr doc
`docs/tracku/CORR_W25_IO_IRTE.md`. Review pin
`r_rev_corr_io_irte`; sidecar
`kernel/logs/solo-integration/rev-corr-io-irte.cmd.txt`;
evidence `kernel/logs/rev-corr-io-irte/`.

## VERDICT: SOUND -- 0c/0M/0m/1n

The claimed F-IO-1/2/3 heals re-derive clean at the merged tip.
The merge is a real two-parent merge whose first-parent->merge
kernel/src delta is exactly `intel_vtd.rs` +19/-14 +
`iommu/mod.rs` +58/-5 (the disclosed heal, iommu/ +58 net) and
whose lane-tip->merge kernel/src delta is exactly `loader/mod.rs`
+ `main.rs` -- the ld2-bootinfo content unioned in (byte-equal to
the first parent's blobs `b0d0e8dac`/`1348ddf9e`). The heal blobs
are byte-identical lane-tip == merge; `intel_vtd.rs` rides
unchanged merge->tip (`mod.rs` gains the sibling io-amd F-IO-4/5
heal via merge `b24960be1`). Every other merge delta file is a
records surface or a disclosed integrator re-aim; the junctions
are union byte-honest with only the five disclosed finding-row
re-resolutions in the ledger. The audit pin's `defect_io1/2/3`
asserts stand verbatim and flip green on the real literals, never
an assert edit. The merge->tip kernel/src window is fully
attributable to subsequent documented merges. The heal machinery
survives the same hostile lens that minted the findings.

One finding minted -- F-U31-REV-2 (n): the `r_u31` census tuple
pins (250, 174_999, 836, 171) but the live recipe at review tip
measures (250, 175_269, 842, 171) -- the io-amd `b24960be1`
(+70 loc/+2 unsafe), sched-switch-reap `518bbb28e` (+94/+1) and
sched-affinity-wake `5dcf9b86f` (+106/+3) merges each ran their
own janitorial re-aim passes and none touched `r_u31.rs` -- the
same missed-cell class as F-U31-REV-1 (closed by
corr-w25-u31-rev1), three consecutive misses in the re-aim chain.
`fix lane pending | OPEN |`.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`284215d31` is a two-parent merge: first parent `3a11400e5` (the
corr-w25-ld2-bootinfo merge), second `e97de199b` (the corr lane
tip). The merge-base resolves to `c5fe9808c` -- the lane forked
off the integration tip before the ld2-bootinfo graft merge
`1615a85c6` merged. The production delta shape is clean:

- The first-parent->merge `kernel/src` delta is exactly the heal:
  `intel_vtd.rs` +19/-14 and `iommu/mod.rs` +58/-5 (iommu/ +58
  net, matching the fused-cell re-aim 9,326 -> 9,384).
- The lane-tip->merge `kernel/src` delta is exactly
  `loader/mod.rs` + `main.rs` -- the ld2-bootinfo content unioned
  in from the first parent's tree (merge blobs ==
  `b0d0e8dac`/`1348ddf9e` == first-parent blobs).
- The heal blobs are byte-identical lane-tip == merge
  (`intel_vtd` `3aa1124545cb`, `mod` `13076455c7f8`); `intel_vtd`
  stays byte-identical merge->tip, `mod.rs` gains the sibling
  io-amd heal (`b24960be1`) and now reads `b9e3024151d5`.
- Every other merge delta (60 files) is a records union surface:
  the junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `lib.rs`), docs (`AUDIT_IOMMU.md` addendum,
  `R0_14_TCB_STATEMENT.md` fused cells, `CORR_W25_IO_IRTE.md`),
  the lanes' evidence (`kernel/logs/corr-w25-io-irte/` +
  `kernel/logs/corr-w25-ld2-bootinfo/` + sidecars unioned in from
  both sides), and pin files (the disclosed re-aim classes only).

### 2. Union byte-honesty -- CLEAN

- `.gitignore`: two minus lines -- the `corr-w25-ptrace/**/*.txt`
  and `w25-fspick.cmd.txt` negations relocated by the union; both
  still present at merge (zero content-line drops).
- `TRACK-U-NATIVE-USERLAND.md`: zero minus lines (pure +1 row
  union).
- `lib.rs`: zero minus lines (the lane's MODS/ROWS admits land
  cleanly in the union).
- `AUDIT_FINDINGS.md`: exactly five minus lines -- the F-LD2-1,
  F-LD2-3, F-IO-1, F-IO-2, F-IO-3 finding rows re-resolved by the
  union (each armed OPEN in the lane's copy).
- `R0_14_TCB_STATEMENT.md`: exactly five minus lines -- the
  `iommu/` cluster row, `loader/` cluster row, top-level row,
  `**total**` row, `**IOMMU**` section row (the disclosed fused
  cells on both sides of the union).
- `AUDIT_IOMMU.md`: zero minus lines -- the corrective addendum
  appended cleanly.
- Pin removals lane-tip->merge are the disclosed classes only:
  audit pin 9 (`| OPEN |`->OPEN-or-MERGED wants + discard needles
  re-aimed + census literals + Re-aim wrappers), corr pin 5 (the
  OPEN-only want + census cells + the healed `let_=` needle),
  `r_u31` 2 (loc + unsafe tuple cells), ld2 pin 0, plus the
  per-file census table asserted verbatim in the review pin
  (lsr_doccell 16 / r34_6 14 / u31_rev1 10 / lifecycle 9 /
  lsr_rev1(rev) 9 / vmx_rip(corr) 7 / lsr_rev1(corr) 7 /
  rev_u31_rev1 6 / audit_loader2 6 / five files x5 / four files x4
  / four files x3 / pending_relatch(rev) 2 / fourteen files x1).

### 3. F-IO-1/2/3 heals -- REAL

The mechanisms re-derive positionally on live code:

- F-IO-1: `enable_unit_ir` keeps the `interrupt_remap` early
  `Ok(None)` arm ahead of the gate (IR-absent units don't need
  QI); `if !ecap_qi(caps.ecap)` at intel_vtd.rs:1206 serial-logs
  `ECAP.QI=0 ... IR stays absent` and returns
  `Err(IommuError::UnsafeToEnable)` BEFORE
  `ir_table_size_sel` (:1214), `allocate_table_block` (:1215),
  `IrEnable::begin` (:1222) and `machine.run(regs)` (:1223) -- the
  IRTE table is never allocated, the unit never arms, its pages
  are never minted. No commit verb precedes the gate inside the
  body; the only pre-gate `return` is the `Ok(None)` arm.
- F-IO-2: `release_msi_route`'s `if let Err(err) =
  intel_vtd::unprogram_msi_irte(..)` arm frees the band slot
  (`irte_band.free`, for the self-healing re-mint), serial-logs
  `route release residue`, then `return false` so the caller
  refuses the vector free (fail closed). The owner check still
  precedes the revert arm; the happy-path free is verbatim; zero
  `let _ = intel_vtd::unprogram_msi_irte` remains.
- F-IO-3: all three `unprogram_device_irte(` call sites in
  mod.rs (:2648, :2801, :2840) ride `if let Err(err) =` on the
  same statement; the residue literals `gate refusal residue`
  (:2804) and `attach unwind residue` (:2650/:2692/:2707/:2842)
  each sit inside an if-let-Err arm; zero
  `let _ = intel_vtd::unprogram_device_irte` remains
  kernel/src-wide.

New-defect sweep over the heal machinery: the QI gate fails
closed (serial + Err before any register commit); the release
err-arm order is free-band -> residue-log -> return-false;
every `unprogram_device_irte`/`unprogram_msi_irte` call site in
kernel/src is `if let Err(err) =` guarded (file-wide `let _ =`
census = 0). The `Ok(None)` IR-absent arm is the only pre-gate
escape -- consistent with the gate's own scope.

### 4. Defect flips -- REAL

`defect_io1_qi_gate_after_ire_commit` asserts `qi < run` (the
healed order) -- verbatim and green via the real :1206-gate
literal. `defect_io2_release_discards_revert` needles
`let _ = intel_vtd::unprogram_msi_irte` inside its bounded
window (zero, green). `defect_io3_attach_teardown_discards`
needles `let _ = intel_vtd::unprogram_device_irte` file-wide
(zero, green). All three asserts stand verbatim (the merge's
audit-pin minus-lines are the disclosed re-aim classes only --
ledger-want flips, healed-literal swaps, census literals). The
corr pin's re-derivations stand verbatim
(`healed_shapes_rederived`/`sweep_same_class_discards`/
`corr_window_scope`/`audit_doc_addendum`) and green at tip. The
sibling heals' literals ride at tip (F-IO-4 `parent_slot` journal
stamp in amd_vi.rs, F-IO-5 `revoke_domain_mappings` empty-arm in
mod.rs via `b24960be1`).

### 5. Integrator disclosures -- HONEST

- Ledger: `| F-IO-1/2/3 | ... | corr-w25-io-irte | MERGED |`
  (F-IO-4/F-IO-5 stamped MERGED by the sibling corr-w25-io-amd
  at tip).
- Audit doc: the `## Corrective addendum (corr-w25-io-irte)`
  section carries the `| F-IO-1 | CLOSED |`,
  `| F-IO-2 | CLOSED |`, `| F-IO-3 | CLOSED |` rows; the
  `## Corrective addendum (reserved)` placeholder rides
  verbatim above it.
- Stray remnants: zero `+`-prefixed diff lines in the doc at
  merge and at tip (`grep -n '^+'` empty both ways).
- Census at merge `284215d31` re-measured exactly: TRACK-U rows
  1,249 / lib.rs decls 1,463 / defect sites 1,569 / kernel/src
  newline loc 174,999 / dir_loc 175,000 / u31 unsafe recipe 836 /
  asm 171 / R0_14 fused iommu/ cell **9,384**.

### 6. Marker scan + merge-diff audit -- CLEAN

`^(<{7}|>{7}|\|{7})` across every file the merge touched: empty.
Every merge-delta file is a records surface or the disclosed
loader+main union graft; no undisclosed production edit.

### 7. Merge->tip window -- DISCLOSED

`kernel/src` delta `284215d31..2fcdfc209` == {iommu/amd_vi.rs,
iommu/mod.rs, sched/sc.rs, sched/scheduler.rs}: the io-amd merge
`b24960be1` (P1->M = amd_vi.rs + mod.rs) + the sched-switch-reap
merge `518bbb28e` (P1->M = scheduler.rs) + the
sched-affinity-wake merge `5dcf9b86f` (P1->M = sc.rs +
scheduler.rs). The integrator commits `2b5683557` and
`2fcdfc209` are records-only for kernel/src. `intel_vtd.rs` is
byte-identical merge->tip.

## Finding opened

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-U31-REV-2 | n | `r_u31::u31_lib_end_and_recount`'s tuple pins (250, 174_999, 836, 171) but the live recipe at review tip `2fcdfc209` measures (250, 175_269, 842, 171) -- the corr-w25-io-amd merge `b24960be1` grew kernel/src +70 loc/+2 unsafe, sched-switch-reap `518bbb28e` +94/+1, sched-affinity-wake `5dcf9b86f` +106/+3, and none of the three merges' janitorial re-aim passes touched `r_u31.rs` -- the same missed-cell class as F-U31-REV-1 (closed by corr-w25-u31-rev1), three consecutive misses in the re-aim chain. Form-vs-value defect: the cells are stale, the recipes live. | kernel/tests/r01a-host/src/r_u31.rs:575-593 | fix lane pending | OPEN |

## Residuals (not reported -- ambient classes)

- `r_corr_w25_io_irte`'s own live-census cells pin its merge-time
  values (rows 1_249 / decls 1_463 / dir_loc 175_000) vs live tip
  (1_252 / 1_466 / 175_270) -- the every-pin-freezes-at-its-merge
  drift class; sibling reviews tolerate it.
- `r_corr_w25_io_amd`'s live-census cells similarly pin
  (1_249 / 1_463 / 175_012); `r_corr_w25_sched_switch_reap`
  (1_248 / 1_462 / 174_899) and `r_corr_w25_sched_affinity_wake`
  (1_250 / 1_464 / 175_106) pin theirs -- same class.
- R0_14 total unsafe cell (838) vs live u31 recipe (842) -- the
  R0_14 cell was re-aimed at the latest merged tip before the
  last sched leg; the u31 tuple cell is the finding above, the
  R0_14 cell is the same ambient census class (per-merge fused
  cells drift behind live by convention).
- The R0_14 iommu/ cell trajectory is honest (9,326 -> 9,384 ->
  9,454, all re-derived live-true at the tips they pin); the
  `sched/` cell likewise.
- `docs/tracku/reviews/w25-fchmodat2.md` quotes `<<<<<<< HEAD` /
  `>>>>>>>` inside a fenced block (a verbatim finding quote,
  outside the merge window) -- not a real marker.

## Evidence + gates

- `kernel/logs/rev-corr-io-irte/`:
  `merge-identity.txt`, `union-census.txt`,
  `heal-rederivations.txt`, `paired-attribution.txt`,
  `own-pins.txt`.
- Sidecar: `kernel/logs/solo-integration/rev-corr-io-irte.cmd.txt`.
- Gates: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=/home/ubuntu/repos/veridian-os cargo test
  --manifest-path
  /home/ubuntu/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_io_irte` + `bash tools/check-abi-freeze.sh`
  + `rustfmt --edition 2021` on the pin file only + US-ASCII --
  verbatim tails in the sidecar.

## Corrective addendum (reserved)

Reserved for the corrective lane that flips
`defect_n_u31rev2_u31_cells_stale` green.
