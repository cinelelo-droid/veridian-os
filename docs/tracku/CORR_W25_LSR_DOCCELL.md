# CORR-W25-LSR-DOCCELL -- corrective leg for rev-w25-fix-loader-spawn

Lane `corr-w25-lsr-doccell`, branch `corr/w25-lsr-doccell`, PR base
`wave1/integration`. Branched off the wave1/integration tip `d298fd295`
(which already carries the review merge -- PR #779,
`rev-w25-fix-loader-spawn`).

Review doc: `docs/tracku/reviews/w25-fix-loader-spawn.md` (verdict
CLEAN -- 0c/0M/0m/1n). This lane heals F-LSR-1 -- a records-side
census-cell defect -- and sweeps the same miss class (cells presented
as live `kernel/src` measurements, stale vs their own claim) across
`docs/ring0/*.md`. The ledger row in `docs/tracku/AUDIT_FINDINGS.md`
is updated in place (assignee `corr-w25-lsr-doccell`, status stays
OPEN for the integrator flip). ZERO kernel/src production bytes --
records only.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs` (7 tests).
Sidecar: `kernel/logs/solo-integration/corr-w25-lsr-doccell.cmd.txt`;
gate logs `kernel/logs/corr-w25-lsr-doccell/`.

Recipes re-derived from the frozen review pin
(`r_rev_w25_fix_loader_spawn.rs::dir_loc`): `wc_loc(file)` = `'\n'`
count +1 iff the file is non-empty and lacks a trailing newline
(`test.rs` is non-UTF-8 AND unterminated -- counted via `fs::read` +
`from_utf8_lossy`); `dir_loc(dir)` = `wc_loc` summed over `.rs` files
walked recursively; `unsafe` cell = lines matching
`unsafe fn`|`unsafe {`|`unsafe impl`; `asm!` cell = lines containing
`asm!`; volatile sites = `read_volatile`/`write_volatile` occurrences;
MSR sites = `rdmsr`/`wrmsr`/`read_msr`/`write_msr` lines. Every healed
cell carries a `<!-- Re-aim (corr-w25-lsr-doccell): old -> new -->`
provenance comment inside its own cell (or the row's composition cell
where a frozen pin parses the LoC cell positionally) -- the healed
doc's live surface is what the pins now read.

## F-LSR-1 (n) -- the **total** LoC cell was stale

The cell read `**171,493**` while the live `dir_loc("kernel/src")`
recount at the corr tip is 173,581 (250 files). The defect pin's own
`dir_loc` assert is live-true, so the doc cell was the stale side --
the same unterminated-file-edge miss class the review named.

Heal (single cell, pin-asserted): `**171,493**` -> `**173,581**`
carrying a `<!-- Re-aim (corr-w25-lsr-doccell): 171,493 -> 173,581
-- F-LSR-1 heal ... -->` provenance comment inside the cell.
`fn defect_n_lsrev1_r014_total_cell_stale` computes `want` from a live
recount and asserts the `| **total**` line contains it -- green via
the real literal.

## Sweep heals -- the same miss class across R0_14's live cells

Every cell below is presented as a current/live kernel/src
measurement and was stale vs its own claim at `d298fd295`. All cells
re-derived per the recipes above.

### section 3 cluster table (14 rows + 1 adjoined row + total row)

| row | healed cells (old -> new) |
| --- | --- |
| `arch/` | LoC **20,754** -> **21,617**; unsafe **327** -> **436**; asm **94** -> **112** |
| `mm/` | LoC **7,781** -> **8,193**; unsafe **69** -> **80**; asm 20 -> 26; comp `vmm` 28/11 -> 31/11, `tlb` 15/4 -> 19/6, `pmm` 13/0 -> 17/0, `usercopy` 3/2 -> 8/6, `mod` 2/3 -> 3/3 |
| `syscall/` | LoC **12,142** -> 12,343 (bare numeric -- the row's positional LoC parse pin reads it); provenance chain relocated into the composition cell |
| `iommu/` | unsafe **48** -> **53**; comp `intel_vtd` 23 -> 28, `amd_vi` 19 -> 23 |
| `sched/` | LoC **8,886** -> **8,930**; unsafe 19 -> 21; comp `scheduler` 19/12 -> 20/12 |
| `loader/` | LoC 1,027 -> 1,190 (bare numeric) |
| `acpi/` | unsafe **12** -> **13**; comp `sdt` 3 -> 6 |
| `cap/` | LoC **19,661** -> 19,854 (bare numeric; chain relocated); comp `space` 16 -> 28 |
| `virtio/` | LoC 15,299 -> 15,354 |
| `pci/` | LoC 1,294 -> 1,342; unsafe 3 -> 4; comp `ecam.rs` 3/1 -> 4/1 |
| `ipc/` | LoC **2,170** -> **2,440** |
| `platform/` | LoC 42,671 -> 42,794 |
| `component/` | LoC 18,053 -> 18,495 (bare numeric) |
| `vm/` (adjoined) | new row: 1 file, 363 LoC, 15 unsafe, 0 asm -- `kernel/src/vm/guest_apic_runtime.rs` landed after the table's last census |
| top-level | LoC **7,984** -> **8,186**; unsafe 86 -> 107; comp `vm` 53/1 -> 70/1, `serial` 7/5 -> 9/5, `framebuffer` 7/3 -> 8/3 |
| **total** | LoC **171,493** -> **173,581** (F-LSR-1); unsafe **682** -> **830**; asm **153** -> **171** |

Healed table self-checks: files sum 250, LoC sum 173,581, unsafe sum
830, asm sum 171 -- every cell equal to its live recount.

### section 3.1 arch sub-splits

| row | healed cells (old -> new) |
| --- | --- |
| VMX | `vmx.rs` 2,996 -> 3,234 lines; `vmxrun.rs` 1,562 -> 1,627 lines; unsafe **150** -> **193**; asm **20** -> **27** |
| SVM | `svm.rs` 1,932 -> 2,349 lines; unsafe **35** -> **71**; asm **6** -> **14** |
| SMP/AP bootstrap | `smp.rs` 2,559 -> 2,633 and 50/10 -> 61/10; `bootstrap_slot.rs` 2/0 -> 4/0; unsafe 55 -> 68 |
| IDT/IRQ/PIC/GDT/TSS | `idt.rs` 9/5 -> 10/5; `interrupts.rs` 21/10 -> 20/13; asm 20 -> 23 (unsafe 39 honest) |
| context switch/FPU | unsafe 12 -> 20; asm 16 -> 19 |
| module roots | `x86_64/mod.rs` 12/5 -> 14/5; unsafe 13 -> 15 |
| **arch total** | 20,164 -> 21,617 LoC; unsafe **320** -> **436**; asm **91** -> **112** |

### section 4.1 whitelist member cells

| row | healed cells (old -> new) |
| --- | --- |
| PCI ECAM | file-set LoC 1,261 -> 1,342 |
| IOMMU | `iommu/` LoC 7,872 -> 9,326; `intel_vtd` volatile sites 36 -> 39; `amd_vi` 15 -> 16 |
| APIC/IOAPIC | `ioapic.rs` (201) -> (243); `smp.rs` (2,493) -> (2,633) |
| timers | `timer.rs` (109) -> (114); `pre_if_hpet.rs` (1,565) -> (1,568); `pre_if_pm_timer.rs` (678) -> (679) |
| serial debug | `serial.rs` 204 -> 435 |

### section 4.2 named-delta cells

| row | healed cells (old -> new) |
| --- | --- |
| (a) framebuffer | (359 lines) -> (366 lines) |
| (b) virtio/transport | (396 lines) -> (481 lines) |
| (c) pic | (27 lines) -> (30 lines) |
| (d) svm/vmx | file sizes 1,649 -> 2,349 / 1,656 -> 3,234; unsafe 40+82 -> 71+139; `asm!` 6+17 -> 14+27; MSR sites 21/61 -> 26/42 |
| (e) acpi/ | (9 files, 2,879 lines) -> (9 files, 3,154 lines) |

## Honest negatives -- verified live-true or honestly named-tip

- `docs/ring0/R0_14_TCB_STATEMENT.md` section 2 headline table + the section 2 drift
  hop ledger (i)-(xli): bound to the statement's own authored HEAD
  `b6dfa430` and named merge hops -- historical records, untouched.
- R0_14 section 1 convention prose: the lone `unsafe impl` at
  `kernel/src/framebuffer.rs:110` (`unsafe impl Send for
  FramebufferConsole`) verified live-true; the "total reads 555" bare
  `unsafe fn`/`{` figure is bound to the statement's authored HEAD.
- R0_14 section 3.1 timers row (`pre_if_hpet` 6/2, `pre_if_pm_timer` 3/2,
  `timer` 4/1, `hpet_temp_enable` 0/0, `tsc_hpet_calibration` 0/0;
  totals 13/5), IOAPIC row (5/0), syscall-entry row (12/8): every cell
  verified live-true.
- R0_14 section 3 composition splits verified live-true: `syscall/` mod 37 /
  telemetry 9 / helpers 5; `loader/` elf 5 / mod 4 / inventory 1;
  `sched/` `mod` 1/1; `iommu/` `mod` 2; `acpi/` rsdp 4 / mod 2 / madt 1;
  top-level `main` 17/5, `panic` 2/2, `dma_domain` 0/0, `guest_apic`
  0/0, `test` 0/0; `mm/` `frame` 0/0.
- R0_14 section 4.1 `(a)`: "(5 volatile sites + the tree's single `unsafe
  impl` at :110)" verified live-true; `(b)`: "all 7 virtio-cluster
  unsafe" verified live-true.
- R0_14 section 4.3/section 4.4/section 5/section 6/section 7: named-findings and gate records bound to
  their own authoring context (section 5's `svm.rs` 1,644/`vmx.rs` 1,656 "at
  this HEAD", section 6's "3348 passed" suite record, `guest_control/` 16,823
  "measured at the removal checkout", `main.rs` 1773->1716) --
  historical records, untouched.
- `docs/ring0/KERNEL_INVARIANTS.md`: every census row names its own
  tip ("re-derived post-<lane>" / "at HEAD `9495733d`") -- honest.
- `docs/ring0/RING0_COMPONENT_INVENTORY.md`: tail census rows name
  their lane cuts -- honest.
- `docs/ring0/UNSAFE_INVENTORY.md`: the 39.4-refresh tables name their
  refresh point -- honest.
- `docs/ring0/R0_14_GATE_AUDIT.md`: "1602/1608 at HEAD" claims name
  their head -- honest.
- `docs/ring0/R0_7_VTD_SURFACE_AUDIT.md`: file-size parentheticals
  (`amd_encoding.rs` 216, `intel_vtd.rs` 614, `dmar.rs` 272) are bound
  to the audit's named anchor `hoplite/parion-f1e092d0 @ 1d464b2b` --
  honest historical record (sizes have since grown; the anchor is
  explicit).
- `docs/ring0/RING0_ROADMAP.md`: census figures inside the "Phase 42
  CLOSED" narrative -- historical.
- `docs/ring0/R0_5`, `R0_10`, `R0_14_BOUNDARY_1.0`,
  `R0_14_DIRECTION_1.X`, `ABI-FREEZE-1.0`, `GUEST_APIC_BUS_CONTRACT`,
  `THREAT_MODEL`: no live-claim kernel/src census cells (contract
  surfaces and amendment ledgers only).

Not healed (dispatch's integrator-owned exclusion + unsure-rule):
`kernel/src` production bytes (none touched -- `dir_loc` pins assert
them); `r42_2.rs`'s frozen `EXPECT_*` census constants and its
vmx/svm live-source asserts (ambient red at tip -- kernel growth, an
integrator merge-window re-aim class, not a doc cell); the merge-hops'
historical provenance numbers inside every preserved comment chain.

## Defect pins flipped green via real literals (none edited)

- `defect_n_lsrev1_r014_total_cell_stale`
  (`kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs`) --
  asserts `| **total**` contains `**<live dir_loc>**`; green at
  `**173,581**`.
- `defect_n_ldrrev1_r014_cluster_cells_stale`
  (`kernel/tests/r01a-host/src/r_rev_w25_fix_loader.rs`) -- parses the
  `loader/` and `component/` LoC cells positionally and compares to
  live `dir_loc`; green at bare `1,190` / `18,495`.
- `defect_n_w5sn_rev1_r014_cluster_census`
  (`kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs`) --
  same positional parse on `cap/` and `syscall/`; green at bare
  `19,854` / `12,343`.

## Bookkeeping

TRACK-U +1 END row `| corr-w25-lsr-doccell |`; lib.rs x3 (sorted MODS
seat, sorted ROWS `"| corr-w25-lsr-doccell |"` pair-adjacent after
`"| w25-loader-spawn-rev |"`, END decl `pub mod
r_corr_w25_lsr_doccell;` + lane comment + `successor_admits` hatch);
`.gitignore` negations
`!kernel/logs/corr-w25-lsr-doccell/**/*.{log,txt}` + unbraced twins +
`!kernel/logs/solo-integration/corr-w25-lsr-doccell.cmd.txt`; ledger
F-LSR-1 assignee -> `corr-w25-lsr-doccell` (OPEN stays; integrator
flips); review doc `## Corrective addendum (corr-w25-lsr-doccell)`
appended at file end. US-ASCII on all authored files.
