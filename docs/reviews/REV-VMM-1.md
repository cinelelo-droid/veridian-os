# REV-VMM-1 — review of a-vmm-corr (audit-vmm-1 corrective)

Lane: **vmm-rev-1** — adversarial + fidelity review of merged
**a-vmm-corr** (`corr/vmm-1`, merged `160df111`, reviewed at merge HEAD
`01c4ab26` — the `hoplite/parion-f1e092d0` tip carrying audit-tcb-1 +
audit-cnode-1 merges after the corrective) against
`docs/audits/AUDIT-REPORT-VMM-1.md`. Review lane: findings are reported,
never fixed — the only edits are this lane's own `r_vmm_rev1` pins, this
report, one `## U-ledger` row, and the sidecar. Branch `review/vmm-1`;
base `hoplite/parion-f1e092d0` @ `01c4ab26`.

Verdict: **SOUND** — every filed finding discharged or carry-named
verbatim, no evasion in the same structural class, pin needles guard the
fixes, constants match merged truth (mechanical recount: 248 files /
145,088 LoC / 564 unsafe / 133 `asm!` — identical to the corrective's
claim).

## F-VMM-1-1 bound census — every gpa-taking entry point

Write-side enumeration: every path a `gpa` reaches a PTE write passes a
bounded arm, and in every bounded arm the bound precedes both index
derivation and descent.

| entry | file:line | bound shape | refusal | bound precedes descent+write |
|-------|-----------|-------------|---------|------------------------------|
| `SYS_GMEM_MAP` door | `cap/space.rs:6044` | `vm::gpa_within_limit(gpa)?` | `InvalidGpa` | door is first code point of the chain |
| `SYS_GMEM_MAP_IOMEM` door | `cap/space.rs:6139` | `vm::gpa_within_limit(gpa)?` | `InvalidGpa` | point bound sufficient: leaf alignment (`gpa & (leaf_len-1) == 0`, `leaf_len | 2^48`) + record belt at `vm.rs:806` bound the whole extent |
| `SYS_GMEM_MAP_RANGE` door | `cap/space.rs:6248` | `vm::gpa_range_within_limit(gpa_base, run_pages*4096)?` | `InvalidGpa` | after the window walk, before `gmem.map_range` |
| `SYS_GMEM_UNMAP` door | `cap/space.rs:6276` | `vm::gpa_within_limit(gpa)?` | `InvalidGpa` | precedes `gmem.unmap_4k` |
| `map_range_typed` (record belt) | `vm.rs:806` | `gpa_base >= LIMIT \|\| gpa_base + len > LIMIT` (after `checked_add` overflow refuse :798-802) | `InvalidGpa` | before `backend_map_range` :870 and the interval commit :884+ — recorded gpa IS the bounded one (arm c closed: no `& (LIMIT-1)` normalization anywhere; pin-verified + grep) |
| `unmap_4k` (record belt) | `vm.rs:1122` | `gpa_within_limit(gpa)?` | `InvalidGpa` | before backend unmap |
| NPT `unmap_4k` | `svm.rs:501` | `gpa >= GUEST_PHYS_LIMIT` | `AddressOverflow` | :501 precedes indices :504-507 and walk :509+ |
| NPT `map_ps_leaf` | `svm.rs:565-570` | `gpa.checked_add(leaf_len).map_or(true, end > LIMIT)` | `AddressOverflow` | extent bound precedes `ensure_table` :588 and leaf writes :599/:613 |
| NPT `unmap_leaf` | `svm.rs:636` | `gpa >= GUEST_PHYS_LIMIT` | `AddressOverflow` | before indices/walk |
| NPT `map_range_4k` | `svm.rs:693-698` | `gpa_start.checked_add(len).map_or(true, end > LIMIT)` | `AddressOverflow` | precedes the per-page loop |
| NPT `map_4k_inner` | `svm.rs:739` | `gpa >= GUEST_PHYS_LIMIT` | `AddressOverflow` | :739 precedes indices :750-753, `ensure_table` :755-757, live refusal :764, write :767 |
| NPT `translate` | `svm.rs:786` | `gpa >= GUEST_PHYS_LIMIT` | `None` | before walk |
| NPT `ensure_table` | `svm.rs:843` | `entry & NPT_PS != 0` (PS-descent refusal) | `BadMapping` | a bounded gpa has a unique index path; any PS leaf on it refuses — no aliased descent |
| EPT `map_4k`/`map_ps_leaf`/`unmap_leaf`/`unmap_4k`/`map_range_4k`/`translate` | `vmx.rs:535/:608/:670/:721/:771/:798` | same shapes (`>= LIMIT` ×4, `map_or` extent ×2) | `GuestMemoryOutOfRange`/`BadEptMapping`/`None` | compile-verified twin, identical ordering |
| EPT `ensure_table` | `vmx.rs:851` | `entry & EPT_PS != 0` | `BadEptMapping` | twin refusal |
| `unmap_frame_translations` | `cap/space.rs:9380-9417` | gpa derived `iv.gpa_base + off` from committed intervals | — | every committed interval passed :806 at commit — bounded by construction |

Census cells: 4 door bounds + 2 record belts + 6 NPT sites (4 strict
`>=` + 2 extent `map_or`) + 6 EPT sites (same split) + 2 PS-descent
refusals + live-slot refusals (`svm.rs:596/:603/:610/:764`,
`vmx.rs:564/:640/:647/:652`) + hpa-side masks (`svm.rs:580/:746`, vmx
twins). **No PTE-write path a gpa can reach misses the bound.** The one
non-door gpa source (`unmap_frame_translations`) derives only from
intervals that passed the bound at commit.

## F-VMM-1-2 latch census — every consumer of the inject fields

| site | file:line | field | under latch? |
|------|-----------|-------|--------------|
| door `vm_inject_interrupt` acquire | `cap/space.rs:6318-6344` | `heapless::Vec<(*mut VcpuObject, MutexGuard), MAX_VCPUS_PER_VM>` — slot-order lock of EVERY populated vcpu, `dying` skipped | acquires the whole set before any write |
| door `pending_vector` write | `space.rs` (inside the held set) | `vm.irq_injection.pending_vector` | all populated latches held |
| door per-vcpu write | `space.rs` `for (vcpu_ptr,_latch) in latched.iter_mut()` | `inject_interrupt_vcpu` → `vmcb.set_int_vector`/`set_int_control` (SVM) or `staged_inject` (VMX/ModelOnly) | each under its own held guard |
| run entry | `vm.rs:1442` | `latch_ptr.lock()` | latch held :1442→:1575 across the whole arm; `dying` refused :1452 |
| ModelOnly consume | `vm.rs:1495-1531` | `staged_inject` + `pending_vector` raw-ptr read/write | inside the run latch closure |
| SVM consume | `vm.rs:2501-2512` (`pending_vector` read+clear), :2517-2518 (`pause_pending`), :2552-2556 (VINTR int-field clear) | all inside `svm_vcpu_run` — called :1547 inside the run latch | yes |
| VMX run arm | `vm.rs` `entered_backend` Vmx leg | — | refuses `UnsupportedBackendFeature` (host-gated vmlaunch) — never consumes |
| `take_staged_controls` | `vm.rs:1418` | `staged_inject.take()` | `#[allow(dead_code)]` — zero callers (grep-verified); inert |
| `dying` writers | `space.rs:4362/:8858/:8873/:9944/:10014/:10052/:10096` | `latch.dying = true/false` | every write under `vcpu.latch.lock()` AND under `CAP_SPACE` — the door's skip-read of `dying` cannot race a transition |

Writer census: exactly ONE `irq_injection.pending_vector = Some(vector)`
site in the crate (the door's). Deadlock freedom verified, not merely
claimed: latch-acquiring paths are (a) doors serialized on `CAP_SPACE`
(inject, park_preflight, free_vcpu, unlatch arms — mutual exclusion by
the umbrella), (b) `VcpuObject::run` — the sole latch holder outside
`CAP_SPACE` — holding at most ITS OWN latch and acquiring no second
latch inside, (c) `kick` — `try_lock` only. No latch→latch edge exists;
inject's spin on an in-flight vcpu's latch resolves when `vmrun`
completes. The `dying` skip loses an injection only to a vcpu whose run
arm would refuse anyway (`VcpuDying`).

## Evasion census — every `gpa:`/`hpa:`/`guest_phys` parameter in the same class

| surface | raw u64? | verdict |
|---------|----------|---------|
| `SYS_GMEM_MAP` (54) / `SYS_GMEM_UNMAP` (55) / `SYS_GMEM_MAP_RANGE` (73) / `SYS_GMEM_MAP_IOMEM` (74) | gpa | the only raw-gpa doors — all bounded; no fifth door exists (ABI census) |
| hpa on every door | never raw | `hpa` is always object-derived (`frame.phys_base()` — `space.rs:6116/:6236`); the walker's `hpa & !NPT_ADDR_MASK → AddressOverflow` belt bounds the host side |
| VMCS/VMCB gpa-ish field writers | no | `set_iopm_base`/`set_msrpm_base`/`set_nested_paging(ncr3)` take internal allocations; no door input reaches them |
| `SYS_VCPU_REGS` | no | `VcpuReg` is a closed enum — GPRs + `Rsp`/`Rip`/`Rflags`/`Nrip`; no `Cr3`/CR-field can smuggle a guest-phys page-table root |
| `VmExit::{EptViolation,Npf}.gpa` / `VmExitContext.guest_physical_address` | n/a | hardware-reported exit data, not door input |
| `hypervisor/backend.rs` `GuestMemoryMapping{guest_phys,…}` | yes, dead | trait surface with zero implementors/callers |
| `unmap_frame_translations` | derived | interval-derived, bounded at commit (table above) |
| virtio `DmaWindow{iova,hpa}` + `iommu/*` `validate_map_range` | different space | device IOVA/DMA surface, own bound machinery — not guest-phys; out of audit-vmm-1's class |

**No evasion:** no door, walker arm, or field writer takes a raw
`gpa`/`hpa`/`guest_phys` u64 outside the bounded census.

## Per-finding verdicts

| audit finding | verdict | evidence |
|---------------|---------|----------|
| F-VMM-1-1 (c) — unbounded gpa + PS-leaf descent + unconditional write | **FIXED** | census table above; every arm verified in source, not doc: bound precedes index derivation on all 6 NPT + 6 EPT sites; `ensure_table` PS refusal both twins; record bound precedes commit; zero `& (1<<48)-1` masking; host behavioral pin exercises `gpa == 2^48` / `2^48|0x1000` / end-crossing / end==limit-commit through the production doors on the ModelOnly seam |
| F-VMM-1-2 (M) — inject races the run arm's non-atomic consume | **FIXED** | latch census table above; ordering acquire<vm-write<vcpu-write pinned; writer census = 1; `dying` census: all 7 write sites under the latch itself, so the skip-read is race-free; VMX arm never consumes; no unlatched consumer exists |
| F-VMM-1-3 (m) — `unmap_range_reverse` swallows backend errors | **FIXED** | `vm.rs:1045-1090` returns `Result<(),VmmError>`; tolerates only `BadMapping`/`BadEptMapping`; residue serial-logged per gpa + typed `InvalidMapping("map_range unwind stranded backend leaves")`; caller :876 logs + propagates primary error; both `let _ =` swallows gone |
| F-VMM-1-4 (m) — `cpu as u8` truncation ≥64 | **FIXED** | `syscall/mod.rs:6228-6234` refuses `cpu_index >= 64` typed before the cast; `record_run_cpu` `vm.rs:1970-1972` carries `debug_assert!` + refuse-to-fabricate belt; `detach` :1688 compares `usize`-vs-`usize` |
| F-VMM-1-5 (n) — pause vacuous on SVM | **FIXED** (report-Pause disposition, the audit's own offered option) | `vm.rs:2517-2518` consumes `pause_pending` pre-vmrun; :2569 `EXIT_HLT && pause_consumed → VmExit::Pause`; ordering consume<vmrun<fold pinned. Honest residual (observed, disposition-authorized): a consumed pause whose guest exits non-HLT drops `pause_consumed` — the marker is consumed-once per run entry; the fold reports only on the HLT arm, which is the pause's semantic delivery point |
| F-VMM-1-6 (n) — ASID pool monotone-never-recycled | **carry-named** | corrective :25 names it verbatim ("CARRIED … named, not fixed"); code still monotone (`vm.rs:1926-1930` `next_asid >= caps.asid_count → VcpuTableFull`, `+= 1`, no handback) — the carry is real, not a silent drop |
| F-VMM-1-7 (n) — `lapic_exit_vector` hardcodes 0xFEE0_0000 | **FIXED** | `svm.rs:1623-1630` probes `IA32_APIC_BASE`; `EXTD`-set or `EN`-clear → 0; `base==0` → 0; reads `base + DIRECT_MAP_OFFSET` (probed base, mask `0x000f_ffff_ffff_f000` keeps bits 51:12 — correct) |
| F-VMM-1-8 (n) — bare direct-map derefs + wholesale intercept writes | **FIXED** | SAFETY docs `svm.rs:912-920` + `vmx.rs:1476+` name the aligned/PMM-owned/direct-map-live invariants; MISC1 `svm.rs:1031-1035` and MISC2 `svm.rs:1076-1080` r-m-w against `BASIC_MISC1_INTERCEPTS`/`INTR_MISC2_INTERCEPTS` owned-bits consts |

## Fidelity

`r_vmm_corr.rs` (10 pins) verified to guard the fixes, not just assert
constants: the InvalidGpa pins are **behavioral** — they drive the
production `cap/space.rs` door bodies through the `ModelOnly` backend
seam (gpa=2^48, 2^48|0x1000, end-crossing refuse `InvalidGpa` with zero
recorded intervals; end==limit commits `Ok(2)` and records the exact
interval). Source needles assert the census counts (3 point bounds + 1
range bound in `space.rs`), the walker refusal/error shapes, the
no-mask absence, the latch ordering inside the door body, exactly-one
`.lock()`/`inject_interrupt_vcpu(` per body, the unwind typed residue,
the cpu bound before cast, the pause-fold ordering, the lapic probe, and
the r-m-w shapes. The re-aimed `r_vmm_audit1.rs` pins assert the FIXED
truth (bound present, PS refusal present, live refusals present, no
mask) at equal-or-greater strength — verified line by line. Merged-truth
constants recount identically at this tree: **248 / 145,088 / 564 /
133** (commands verbatim in the sidecar).

## Whitelist fallout (expected)

`| vmm-rev-1 |` matches no successor-family prefix in any prior
lane's U-ledger END/whitelist pin (`| virt-` admitted `virt-rev-1`; no
`| vmm-` prefix exists — `vmm-` is the first family prefix the whitelist
never needed). All 38 prior-lane END/whitelist pins fail after this row
lands — the same expected-fallout class virt-rev-1/sch-rev-1/mem-rev-1
recorded. Prior lanes' pins are untouched per the review-lane
convention — the failures are recorded verbatim in the sidecar; the
next corrective re-aims the whitelists.
