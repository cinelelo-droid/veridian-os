# REV_CORR_VCPU_LIFECYCLE_ORDER -- hostile re-verification of corr-w25-vcpu-lifecycle-order (PR #822)

Lane: `rev-corr-vcpu-lifecycle-order` (record-only). Reviewed merge
`0e082167d3fafa787d073ba956d3eec671afcdca` onto `wave1-integration`
(parents `84e66d4dd0f0aba501c6c28d92471d198d90b828` integration-side,
`8d5534900e99944aed03bb7c619d8c0784f857b0` corr lane tip; merge-base
`48e7b79aca0dbeec3974978f5a13b2b393089f5e`). Subject: the corr lane's
heals of three findings of `docs/tracku/AUDIT_VM_RUNLOOP.md` --
F-VR-5 (m, `free_vcpu` left a dead vcpu's irq_injection designation
in the shared cells), F-VR-6 (m,
`guest_apic_runtime::observe` committed shadow side-effects after
`drop(bus)` while the fallible RIP write still ran), F-VR-7 (n,
`provision_vcpu_state` bumped `*next_asid` before the fallible VMCB
legs). Reviewed at merged tip `775edf04b78c68a908dbebf28ae054a6f951f91a`
(= this lane's base; the merge-to-tip delta is the janitorial re-aim
commit only). Subject review doc `docs/tracku/AUDIT_VM_RUNLOOP.md`;
corr doc `docs/tracku/CORR_W25_VCPU_LIFECYCLE_ORDER.md`. Review pin
`r_rev_corr_vcpu_lifecycle_order`; sidecar
`kernel/logs/solo-integration/rev-corr-vcpu-lifecycle-order.cmd.txt`;
evidence `kernel/logs/rev-corr-vcpu-lifecycle-order/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

All three claimed heals re-derive clean at the merged tip. The merge
is a real two-parent merge whose merge-to-tip kernel/src delta is
EMPTY -- `space.rs`, `vm.rs`, and `guest_apic_runtime.rs` land
byte-verbatim (merge blob == tip blob); the first-parent->merge
kernel/src delta is exactly the three disclosed heal files (+19/-0,
+29/-3, +7/-1 = net +51). The lane-tip->merge kernel/src delta is
confined to four files whose differences are wholly attributable to
the three disclosed ambient merges in the window (PR #815 vm.rs, PR
#816 space.rs, PR #817 vmx/vmxrun). Every other merge-delta file is
a records surface; the junctions are union byte-honest with only the
fourteen disclosed finding-row re-resolutions in the ledger. The
audit pin's three defect asserts stand verbatim and flip green on
real healed literals; the corr pin stands at tip with its ledger
rows flipped MERGED by the integrator. The janitorial re-aims are
confined to the four disclosed pin files and every hunk carries
`Re-aim (merge-corr-w25-vcpu-lifecycle-order)` provenance. The
marker scan across both windows is empty. The heal machinery
survives the hostile lens: no new defects filed.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`0e082167d` is a two-parent merge: first parent `84e66d4dd`
(integration tip), second `8d5534900` (corr lane tip), merge-base
`48e7b79aca`. The production delta shape is clean:

- The first-parent->merge `kernel/src` delta is exactly the three
  disclosed heal files: `cap/space.rs` +19/-0,
  `vm/guest_apic_runtime.rs` +29/-3, `vm.rs` +7/-1 = net +51,
  matching the disclosed "+51 lifecycle heals".
- The merge->tip `kernel/src` delta is EMPTY -- the janitorial
  commit `775edf04b` touched zero production bytes (the three heal
  blobs are identical at merge and tip).
- The lane-tip->merge `kernel/src` delta is confined to
  `arch/x86_64/{vmx,vmxrun}.rs`, `cap/space.rs`, `vm.rs` -- each
  difference attributable to an ambient merge already documented
  (`b61fea65e` PR #817 vmx-rip-order, `8f4e9c906` PR #816
  space-doors, `aa2e667dc` PR #815 pending-relatch).
- Every other delta file is a records surface: junctions
  (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`), docs,
  kernel/tests pins, kernel/logs evidence. Zero surfaces outside
  those families.

### 2. F-VR-5 -- REAL (teardown scrubs the inject designation)

`kernel/src/cap/space.rs` `fn free_vcpu` carries, inside the
`if let Some(vm) = self.vm_object_mut(vm_id)` arm and before the
`self.vcpus` registry drop: `inject_dest.compare_exchange` to
`INJECT_DEST_NONE` scoped by expected value `table_slot as u8`, then
`if pending_dest == Some(table_slot)` drain of
`pending_dest`/`pending_vector`. The scrub is slot-scoped -- a
live vcpu's designation is never touched.

### 3. F-VR-6 -- REAL (fallible write precedes shadow commits)

`kernel/src/vm/guest_apic_runtime.rs` `pub fn observe` orders
`let retires = match offset` < `v.reg_write(VcpuReg::Rip, next)?;` <
`let complete = match offset` < `drop(bus);`. The defective literal
(`drop(bus);` then `if complete { ... reg_write }`) has zero hits
file-wide. Between the `retires` computation and the fallible write
no shadow state mutates -- the `targets` consult is read-only, so a
refused `reg_write` propagates with every LAPIC state untouched.

### 4. F-VR-7 -- REAL (ASID commits after provision)

`kernel/src/vm.rs` `fn provision_vcpu_state` orders the
`*next_asid >= caps.asid_count` preflight < `VmcbPage::new_zeroed()`
< `set_asid` < `set_guest_boot_real_mode` < `*next_asid += 1`. Both
fallible legs propagate with `?` before the bump -- a refused create
cannot drain the bounded ASID pool.

### 5. Union byte-honesty -- CLEAN

- `.gitignore` / `TRACK-U-NATIVE-USERLAND.md` / `lib.rs`: zero
  content-line removals across the window.
- `AUDIT_FINDINGS.md`: removals confined to the fourteen
  re-resolved `| F-` rows (F-SD-1..6 + F-VR-1..7) plus one blank
  separator -- each superseded by its own lane's MERGED stamp.
- `R0_14_TCB_STATEMENT.md`: removals confined to the fused
  census-cell rows (arch/, cap/, vm/, top-level, total, arch total)
  -- all carrying digit cells.
- Audit pin: removals confined to the OPEN want line, the `2_305`
  lexical census, the F-VR-2/3/4 defective-evidence needles, and the
  four census cells (1_227/1_441/1_458/173_903).
- Corr pin: removals confined to its four live census cells
  (1_228/1_442/1_462/173_954).
- lsr pin + every other touched pin: removals confined to census
  cells and Re-aim-tagged literals.

### 6. Census honesty -- EXACT

Re-measured AT THE MERGE (`0e082167d`): TRACK-U `| ` rows **1,236**,
lib.rs `pub mod ` decls **1,450**, `fn defect_` sites **1,497**,
kernel/src dir_loc **174,805** (wc -l convention over .rs). R0_14
cells recount true at the merge: cap/ **20,658**, vm/ **389**,
top-level **8,296** (wc 8,295 + 1 for `test.rs`, the sole
unterminated .rs), total **174,805**.

### 7. Janitorial window -- DISCLOSED

The merge->tip delta is exactly the four disclosed pin files
(audit / corr / relatch / lsr); every diff hunk carries
`Re-aim (merge-corr-w25-vcpu-lifecycle-order)` provenance. Classes:
the audit pin's ledger-want map now includes F-VR-5/6/7 and its
lexical census re-aimed 2_322 -> 2_348; the verbatim-at-pin
evidence block's F-VR-5/6/7 needles swapped to healed literals under
tagged comments; the lsr pin's doc total cell `**174,754**` ->
`**174,805**`; the corr pin's want flipped `| OPEN |` ->
`| MERGED |` and its pair-adjacent ROWS assert relaxed to the
dup-seat window (`skip(ri+1).take(4)` -- the duplicated
`| audit-vm-runloop |` seat at lib.rs ~13177/13179 is ambient);
the relatch pin's F-VR-5/6/7 armed-state asserts re-aimed to the
MERGED stamp. Marker scan `^(<{7}|>{7}|\|{7})` over both windows:
empty.

## Collateral reds at the merge (disclosed, not defects of the heal)

- `defect_n_lsrrev1` remains armed until corr-w25-lsr-rev1 lands.
- Old-literal / spine drift in `r_audit_vmx_worldswitch`,
  `r_audit_vspace_memory`, `r_audit_fault_entry`, `r_audit_irq_ipi`,
  `r_mm_audit1` -- ambient, pre-existing.
- The duplicated `| audit-vm-runloop |` ROWS seat at lib.rs ~13179
  -- ambient, disclosed.

## Findings

None minted. Clean-records note appended to
`docs/tracku/AUDIT_FINDINGS.md`.

## Honest negatives / residuals

- The pin asserts on git/text surfaces; it does not boot the
  kernel. The heal re-derivations are lexical-ordering checks, the
  same class as the corr pin they verify.
- The ambient-heal attribution for the four kernel/src files is by
  name-set union over the three disclosed ambient merges; each of
  those merges is itself documented in the ledger.

## Limitations

Scope: merge `0e082167d` + janitorial `775edf04b` only. Ambient reds
listed above are explicitly out of scope per dispatch.
