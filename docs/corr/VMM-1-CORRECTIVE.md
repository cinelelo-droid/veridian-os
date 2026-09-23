# A-VMM-1 Corrective — AUDIT-REPORT-VMM-1 findings

Lane: `a-vmm-corr` · branch `corr/vmm-1` · cut from `hoplite/parion-f1e092d0`
tip `71e2bc19` (the merge that landed the audit). Anchors re-derived at that
tip; the audit's own anchors were derived pre-merge, so every post anchor
below was re-derived by shape, not by line.

Convention: one commit `corr a-vmm-1: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every refusal
reuses an existing `VmmError` code; no new wire code needed); host pins
re-aimed at equal-or-greater strength in `r_vmm_audit1.rs` plus +10 new
post-fix pins in `r_vmm_corr.rs` (wired at the END of lib.rs). TCG-only
evidence; every VMX claim below is the compile-verified twin — nothing here
claims hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-VMM-1-1 (c) | **FIXED** | doors `space.rs` :6044/:6135/:6240/:6266; record `vm.rs` :763-774; walkers `svm.rs` :700-703/:775 + vmx twins | `vm.rs` :76-95 helpers + :782/:1045 record; `space.rs` :6044/:6139/:6248/:6276 doors; `svm.rs` :495/:551/:630/:677/:726/:783/:829 + vmx twins :528/:664/:715/:754/:795/:838 | Canonical bound `pub const GUEST_PHYS_LIMIT: u64 = 1u64 << 48` with `gpa_within_limit`/`gpa_range_within_limit` → typed `VmmError::InvalidGpa` at every gpa-taking door and the range door's full extent (`gpa + len - 1 < 2^48`). Belts at the walk: `map_range_typed` bounds base AND end; `map_4k_inner`/`map_ps_leaf`/`map_range_4k`/`unmap_4k`/`unmap_leaf`/`translate` bound gpa in both NPT and EPT. Arm (a): `map_4k_inner`'s leaf write is gated `*pte & NPT_PRESENT != 0 → BadMapping` (EPT twin `READ|WRITE|EXEC → BadEptMapping`). Arm (b): `ensure_table` refuses `entry & NPT_PS != 0 → BadMapping` (EPT `EPT_PS → BadEptMapping`) — a live PS leaf is never descended as a page table. Arm (c): no `gpa & ((1<<48)-1)` anywhere — high bits are caller hostility, typed refusal only. |
| F-VMM-1-2 (M) | **FIXED** | door `space.rs` :6272-6304 unlatched; run arm `vm.rs` :2406-2417 | `space.rs` :6286-6345; `vm.rs` :1260/:1270 doc contract | `vm_inject_interrupt` now locks EVERY populated vCPU latch into a `heapless::Vec` before the vm-level `pending_vector` write and all staged writes — the fields are never written latch-free. Deadlock-free: every other latch taker holds at most one latch (park gate drops each after `dying`; kick uses `try_lock`; run holds its own across one vmrun; doors serialize on the cap space). Lost-injection stays a typed `VmmError`, never Ok. |
| F-VMM-1-3 (m) | **FIXED** | `vm.rs` `let _ =` swallows in `unmap_range_reverse` | `vm.rs` :1045 + caller in `map_range_typed` | `unmap_range_reverse` returns `Result<(), VmmError>`: only the expected not-mapped refusal (`NptError::BadMapping`/`VmxError::BadEptMapping`) is tolerated; every other backend error is serial-logged per gpa as named residue and the fn returns `InvalidMapping("map_range unwind stranded backend leaves")`. The map caller logs the residue (`gmem unwind residue:`) and still propagates the primary error. |
| F-VMM-1-4 (m) | **FIXED** | `mod.rs` `as u8` cast + `1u64<<cpu` shifts; `resident_cpu: u8` | `mod.rs` :6221-6234; `vm.rs` :1687/:1965 | Run arm decodes `cpu_index = current_cpu_index()` and refuses `>= 64` typed (`UnsupportedBackendFeature`) ahead of the `as u8` — the codebase's own bound-check shape (same as `cpu_bit`), not a width lie. `record_run_cpu` carries the `debug_assert!(cpu < 64)` + `cpu >= 64 → return` belt so a mis-index cannot fabricate a wrong-cpu bit. `detach`'s quarantine compare is `usize`-vs-`usize` — no APIC-ID truncation. |
| F-VMM-1-5 (n) | **FIXED** (disposition: report-Pause-from-SVM-fold) | `svm_vcpu_run` HLT arm folded all exits | `vm.rs` :2517/:2569 | Chose the report-Pause arm: the SVM fold snapshots `pause_pending` at entry (`pause_consumed`); an HLT exit after a consumed pause reports `VmExit::Pause` — ModelOnly parity. The unconditional HLT arm stays by design (HLT interception is armed every entry). |
| F-VMM-1-6 (n) | **CARRIED** (verbatim) | ASID pool monotone, `VcpuTableFull` wedge | carry | Not trivially fixable: recycling needs generation-tagged ASIDs + TLB shootdown semantics across the pool. Carried verbatim per the notes rule — named, not fixed. |
| F-VMM-1-7 (n) | **FIXED** | `lapic_exit_vector` hardcoded `0xFEE0_0000` | `svm.rs` :1616 | Probes `IA32_APIC_BASE` via `read_msr`: refuses (returns 0) unless `APIC_BASE_EN` is set and `APIC_BASE_EXTD` is clear; derives `base = apic_base & 0x000f_ffff_ffff_f000`, refuses `base == 0`, and reads ISR/IRR through `base + DIRECT_MAP_OFFSET`. A remapped/LAPIC-less machine no longer reports a phantom vector. |
| F-VMM-1-8 (n) | **FIXED** | `npt_table_mut`/`table_mut` bare derefs; MISC wholesale writes | `svm.rs` :921/:1018/:1073; `vmx.rs` :1484 | `npt_table_mut` and `ept table_mut` carry SAFETY docs naming the deref contract (page-aligned, PMM-owned NPT/EPT frame; direct-map aliasing rules; caller obligation). `set_intercepts_basic`/`set_intr_intercepts` now read-modify-write: `MISC1 = (misc1 & !BASIC_MISC1_INTERCEPTS) | BASIC_MISC1_INTERCEPTS` (same for MISC2) — only the owned intercept bits are written; the twin `vmx.rs` carries the same shape. |

## F-VMM-1-1 door + walker bound census (post-fix)

| site | bound | refusal |
| --- | --- | --- |
| `space.rs` `gmem_map` :6044 | `gpa_within_limit(gpa)` | `InvalidGpa` |
| `space.rs` `gmem_map_iomem` :6139 | `gpa_within_limit(gpa)` | `InvalidGpa` |
| `space.rs` `gmem_map_range` :6248 | `gpa_range_within_limit(gpa_base, run_pages*4096)` (after window walk; `page_count==0` refuses `InvalidArgument` earlier) | `InvalidGpa` |
| `space.rs` `gmem_unmap` :6276 | `gpa_within_limit(gpa)` | `InvalidGpa` |
| `vm.rs` `map_range_typed` :782 | base + end vs `GUEST_PHYS_LIMIT` | `InvalidGpa` |
| `svm.rs` walk :495/:551/:677/:726 + `translate` :783 + `ensure_table` :829 | gpa/extent vs `GUEST_PHYS_LIMIT`; PS-descent refusal | `AddressOverflow`/`BadMapping`/`None` |
| `vmx.rs` twin :528/:664/:715/:754/:795/:838 | identical shape | `GuestMemoryOutOfRange`/`BadEptMapping`/`None` |

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (a-ipc-corr merged) | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 248 |
| LoC | 144,751 | **145,076** (+325) |
| lexical unsafe | 559 | 564 (+5) |
| `asm!` | 133 | 133 |

Delta: `vm.rs` +105/+1 (`GUEST_PHYS_LIMIT` helpers + record bound +
typed unwind residue + cpu belt + pause fold; +1 `unsafe` for the
`pause_consumed` snapshot); `cap/space.rs` +42/+3 (four door bounds +
all-latch inject; +3 `unsafe` for raw-ptr latch acquisition + held-guard
deref); `syscall/mod.rs` +13/+0 (cpu bound); `svm.rs` +102/+1 (walker
belts + PS-descent/live-slot refusals + lapic probe's `unsafe { read_msr }`
+ SAFETY docs + r-m-w); `vmx.rs` +63/+0 (twin).

Recount commands (verbatim): `find kernel/src -name '*.rs' -exec cat {} + |
wc -l` → 145,076; `grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src |
wc -l` → 564; `grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+ |
bc` → 133.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-vmm-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (3753-pass shape: prior suite + 10 `r_vmm_corr` pins + re-aimed recount cells).
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; every refusal reuses existing `VmmError`/`NptError`/`VmxError` codes — zero wire-shape changes).
- `cargo check -p veridian-kernel` — PASS.

## Pre-existing observations (not lane findings)

- The duplicate `**Drift explained verbatim:**` headline pair in
  `docs/ring0/R0_14_TCB_STATEMENT.md` §2 is a pre-existing merge artifact
  (the a-ipc-corr merge kept both the lane-cut and merged figures). This
  lane appends hop (xxv) and updates the pinned cells; it does not rewrite
  prior hop text.
