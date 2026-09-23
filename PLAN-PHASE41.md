# PLAN-PHASE41 — the R0.13 multiplatform matrix phase: the code-derived parity inventory over the surviving post-removal hypervisor mechanism, the host-side VMX static verifier (decode-contract parity against the shared `VmExit` taxonomy — the Intel column's named placeholder, never claimed green), the TCG SVM regression grid as the matrix's one live column, and the r41-k silicon record re-pointing the parked K/HW inventory at its named vendor columns with the Intel leg set authored run-ready (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `af0031c5` (the post-removal,
post-freeze head — 39.4's mechanism-shrink landed (`svm.rs`
4160→1604, `vmx.rs` 4096→1610), 40.4's freeze artifact +
amendment-gated CI guard landed (`docs/ring0/ABI-FREEZE-1.0.md` +
`tools/freeze_manifest.py` + `tools/check-abi-freeze.sh` +
`conformance/abi-freeze-1.0.manifest.txt` + the workflow), 39.6's
fault campaign merged with two live FINDINGS carried, 40.1's census
and 40.3's wrapper audit closed) — while **in flight at branch
time**: U12 (`shared/src/d3_contract.rs`, `shared/src/vfs_contract.rs`,
`vfs_server/`, `userland_rt/`, `shell/`, `tmpfs/`), G-corr-2
(`assistant/`, `shared/src/assist_contract.rs`, `conformance/assist/`,
`tools/run-g9-tcg.sh`), and 39.6-corr (`kernel/src/cap/space.rs`,
`kernel/tests/r01a-host/src/r39_6.rs`, `tools/run-r39-6-tcg.sh`) —
their sets are this phase's never-touch list verbatim (P41-R7).
Host suite at base: **2636/0/19 + 19 doctests** (verified this lane
— the count never decreases; P41-R6 carries the delta-table
convention).

**Track:** R0.13 verbatim — `docs/ring0/RING0_ROADMAP.md` row :27
"| R0.13 | Matriz multiplataforma | Intel/AMD regressions | Kernel
1.0 |" — the fourteenth phase of the roadmap (row 41; the file is
absent at HEAD by construction — read verbatim from `487ce77`).
The roadmap's own Phase-41 track line reads "*R0.4 + R0.7 runtime
rows + R0.13*" — the phase also carries the R0.4 parity row
(":18 `Paridade Intel VMX/EPT | hardware Intel evidence | Claims de
paridade`") and the R0.7 row (":21 `Intel VT-d | mesmos gates +
hardware`") insofar as the matrix *records* their postures — it
discharges neither: both rows' gates are hardware evidence this
phase cannot produce.

**Why now.** The roadmap sequenced the matrix after the freeze on
purpose: with R0.12 landed, the wire surface the backends serve is
pinned verbatim (rows 50–59 VM + 71/73/74/76 + the
`VCPU_RUN_EXIT_*` alphabet frozen at `ABI-FREEZE-1.0.md`), so the
matrix's subject is *mechanism fidelity* — does the surviving
hypervisor mechanism hold on both vendors — never ABI drift.
The post-removal tree is the honest audit base the phase needs:
39.4 left only R0_5 mechanism (vmentry contract, VMCB/VMCS setup,
exit-dispatch skeleton, NPT/EPT leaves, intercept machinery, probe
surfaces) — there is no in-kernel guest model left to confuse the
parity question with. And every `HYPERVISOR_STATE` status note since
Phase 29 ends on the same sentence — "*VMX rows unchanged
(Phase-41 Intel matrix)*": the VMX column has been named this
phase's subject nine times verbatim; this is where it lands.

**The matrix's honesty boundary is the phase's first ruling
(P41-R2):** without an Intel host the matrix is a *mechanism-fidelity*
matrix, not a parity claim — its columns are evidence-classed
verbatim and never promoted by adjacency: **TCG-SVM** is the one
live column (emulated SVM evidence — the surviving pt grid plus the
vmentry-gate refusal surface); **H** is the Intel column's named
placeholder (the VMX static verifier — decode-contract parity
provable host-side); **KVM-AMD**/**HW-AMD**/**KVM-Intel**/**HW-Intel**
stay parked run-ready verbatim (the r39-k/r38-hw inventories
re-pointed, the Intel legs authored) — every unpromoted cell reads
"not run — gated on X" per the roadmap's exit verbatim. A static
verifier that *pretended* to be the column is exactly the dishonest
shape the phase exists to prevent (DQ-41-2).

**What Phase 41 produces** (the roadmap's five rows verbatim,
reconciled to the tree — the mapping is recorded per row so the
roadmap text is never laundered):

1. **41.1** — the parity inventory (doc+H): every `cfg`-split or
   vendor-specific decision point in the surviving mechanism
   enumerated from code, not docs — the matrix's row set. The
   roadmap's 41.1 (VMX runtime parity legs) re-points here: its
   legs become Intel-column entries in 41.4's record, their
   *subjects* enumerated in this census.
2. **41.2** — the host-side parity harness (H): the VMX static
   verification set — the `VmxExitRecord`/`vmx_exit_reason_to_vmexit`
   decode model + `VM_VMX_EXIT_REASON_*` twins in `vm.rs` (the
   `r29_4`/`VM_SVM_EXIT_*` shape verbatim), machine-checked against
   the shared `VmExit` contract; plus the descriptor/intercept/leaf
   parity pins. The Intel column's named placeholder (DQ-41-2).
3. **41.3** — the TCG SVM regression grid (T — the live column):
   the surviving pt*/ptvblk/ptgpu grid × `intremap`{0,1} re-run on
   the `hypervisor-svm` feature set + the vmentry-gate legs (the
   run arm's typed `nrips` refusal + the door surface). Every cell
   lands a log.
4. **41.4** — the silicon column (doc): `kernel/logs/r41-k/NOTES.md`
   authored as two named vendor columns — AMD = the r39-k inventory
   promoted verbatim (re-pointed at the surviving mechanism);
   Intel = the authored K-Intel set (the roadmap's verbatim legs +
   the mechanism-level twins the census maps). Gated on
   user-provisioned silicon, recorded run-ready — never claimed.
   The roadmap's 41.2 (`vmclear` doorbell) and 41.4 (I.3B) fold
   here.
5. **41.5** — the published matrix + dispositions + doc tails
   (doc+H): `docs/ring0/R0_13_PLATFORM_MATRIX.md` authored — every
   cell evidenced (log/pin cited) or named "not run — gated on X"
   verbatim; `HARDWARE_SUPPORT_POLICY` Tier rows written from the
   matrix only; `HYPERVISOR_STATE`/`IOMMU_STATE` status tails;
   m-38-2's disposition lands per DQ-41-3; the carries sweep.
   The roadmap's 41.3 (the regression matrix) + 41.5 (Tier rows)
   land here.
6. **41.6** — dispositions + hygiene (H+doc): minors absorbed;
   in-flight rows recorded verbatim; ledger completeness; `r41_6`
   pins.
7. **41-rev** — internal adversarial + fidelity review (the exit
   gate per P41-R8).

## Normative inputs (binding)

- **The roadmap's Phase-41 text verbatim** — file absent at HEAD
  by construction (`git show 487ce77:PLAN-ROADMAP-PHASES-28-42.md`,
  rows 552–573):

  > **Phase 41 — R0.13: multi-platform matrix (Intel VMX/EPT +
  > VT-d runtime)**
  >
  > **Track:** R0.4 + R0.7 runtime rows + R0.13. **Everything
  > Intel is gated on an Intel host** (none in the project today —
  > options: a rented bare-metal Intel machine, or nested-VMX KVM
  > in a cloud instance for the K class; both are logistics
  > decisions for the user).
  >
  > **Steps**
  >
  > - **41.1** VMX runtime parity for `vmm`: bare payload (Phase
  >   29) then Linux `/init` (Phase 30) under VMX; EPT identity
  >   DMA + VT-d attach (Phase 32) with `--intremap 1` on a newer
  >   QEMU and on hardware — **K-Intel/HW-Intel**
  > - **41.2** Cross-CPU `vmclear` doorbell (R0_5 §9 Intel
  >   deferral) — **K-Intel**
  > - **41.3** Regression matrix: {TCG, KVM-AMD, KVM-Intel,
  >   HW-AMD, HW-Intel} × {native blk, LDD blk, LDD net,
  >   lifecycle, IR posture} — a table with a log per cell or an
  >   explicit "not run" — **mixed**
  > - **41.4** I.3B multi-AP KVM evidence (the long-standing
  >   HOLD) re-attempted on both vendors — **K**
  > - **41.5** HARDWARE_SUPPORT_POLICY: Tier rows written from
  >   the matrix only — **doc**
  >
  > **Exit:** matrix published; every cell either evidenced or
  > named "not run — gated on X". No Tier 1 claim without both
  > vendors on HW.

  The milestone is the roadmap's exit verbatim: *"matrix
  published; every cell either evidenced or named 'not run —
  gated on X'. No Tier 1 claim without both vendors on HW."* —
  the exit **permits** the empty-column matrix the tree's reality
  produces; it forbids claiming past it.
- **The roadmap's Phase-42 text** — the boundary read so 41 never
  swallows it: 42 is Kernel-1.0 readiness (42.1 gate audit —
  this phase's matrix is *input* to it, never a substitute;
  42.5's note names SharedFrame/multi-vCPU/audio/second-LDD the
  1.x candidates). The R0.4/R0.7 rows' hardware gates are also
  this phase's recorded carries — the matrix records them, the
  phase does not close them.
- **`docs/ring0/RING0_ROADMAP.md`** — R0.13 row :27 verbatim +
  the R0.4 row :18 ("hardware Intel evidence | Claims de
  paridade" — the parity-claim blocker the placeholder must never
  fake) + R0.7 row :21 ("mesmos gates + hardware").
- **`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`** — the
  RATIFIED-AMENDED common contract the parity is measured
  against: the `Vm`/`Vcpu`/`GuestMemory` object model (§1), the
  per-backend teardown table (:149/:151 — `vmclear` per-VMCS vs
  VMCB-page free + ASID retire + the recorded "no `EFER.SVME`
  restore" gap), §9.6's per-VMCS `vmclear` + `last_cpu` currency
  (the doorbell deferral roadmap-41.2 names), the F-14-A/F-14-B
  currency corrections (:675), the IOMMU_STATE-named deferral
  set (real `vmlaunch`/`vmrun`, INVEPT/ASID flush, cross-CPU
  `vmclear`, multi-AP §9 teardown — `IOMMU_STATE.md`:107).
- **`docs/ring0/HYPERVISOR_STATE.md`** — the baseline parity
  matrix (:38–51, pre-removal vintage) whose refresh this phase
  owns as a status tail (the doc's own "Atualizar quando"
  convention), plus the Phase-39 note verbatim: svm.rs 4160→1604
  / vmx.rs 4096→1610, the kept-mechanism list, and the suite
  re-baseline 2536→2530→2559. The doc's E3 audit section carries
  the launch/configure divergences' dispositions (F-E3-3/4/5 —
  backend-private fields recorded in the R0_5 §4 table).
- **`kernel/src/arch/x86_64/svm.rs` at `af0031c5`** (1604 lines)
  — the surviving AMD mechanism verified: VMCB control offsets
  :62–82 + save offsets :85–107; intercept bits :109–118
  (`SVM_INTERCEPT_{CPUID,HLT,IOIO,MSR,SHUTDOWN,VMRUN}` +
  `SVM_INTERCEPT_{INTR,NMI}`); exit alphabet :121–127
  (`SVM_EXIT_{CPUID 0x072, HLT 0x078, IOIO 0x07b, MSR 0x07c,
  SHUTDOWN 0x07f, NPF 0x400, INVALID MAX}`); NPT leaf machinery
  :139–160 (P/W/U/PWT/PCD/NX/PS, the 4K/2M/1G addr masks,
  `MAX_NPT_TABLE_PAGES=192`) + `NptPerms` incl. `uc()` :359–405 +
  `Npt::{map_4k,map_leaf,unmap_leaf,map_range_4k,translate,ncr3}`
  :431–774; `VmcbPage` accessors + `set_intercepts_basic` +
  `set_guest_boot_real_mode`/`set_guest_segments_real_mode`
  :808–1174; `init_bsp_probe`/`validate_vm_cr`/`enable_svme`/
  `write_vm_hsave_pa`/`svm_vmrun_stub`/`lapic_exit_vector`
  :1176/:1246/:1318/:1335/:1359/:1483; `SvmInterceptBitmaps` +
  `MSRPM_RANGE_*` (3 ranges, 2 bits/MSR, `BadBitmap` on the
  reserved 4th; IOPM direction-blind) :1505–1604.
- **`kernel/src/arch/x86_64/vmx.rs` at `af0031c5`** (1610 lines)
  — the surviving Intel mechanism verified: capability MSRs
  :60–74 (VMX_BASIC/ctls/true-ctls/EPT_VPID_CAP); control bits
  :89–95 (CPUID/HLT/UNCOND_IO exiting, secondary EPT +
  unrestricted, host-address-space-size); EPT machinery :97–120
  (R/W/X + UC/WB memory-type, `EPT_PERM_MEM_UC` bit 63, PS + the
  2M/1G masks, EPTP WB/4-level/AD, `MAX_EPT_TABLE_PAGES=160` —
  the budget const diverges from NPT's 192, a census row); VMCS
  field encodings :122–224 (ctrl/guest/host/ro split);
  `EXIT_REASON_*` :226–231 (CPUID 10, HLT 12, IO 30, RDMSR 31,
  WRMSR 32, EPT_VIOLATION 48); `VmExitContext::read` :807–836
  (reason + basic_reason low-16 + qualification + instr_len +
  guest_rip + gpa — the decode inputs the VMX arm already
  captures, incl. the IO qualification decode `io_port`/
  `io_is_input`/`io_width`); `init_bsp_probe`/`init_bsp_vmxon`/
  `prepare_bsp_for_vmxon`/`configure_vmcs_{host_state,
  execution_controls}`/`vmxoff_bsp`/`restore_bsp_controls_locked`
  :838/:890/:950/:1013/:1078/:1279/:1299 — the VMXON lifecycle
  kept-mechanism, provisioned and uncalled post-removal;
  `handle_vmexit` :1151 reduced to the `vmexit_stub`→handler
  skeleton (context read + serial-print + `VmExitAction::Stop`)
  — **no VMX→`VmExit` decode exists** (41.2's subject);
  `vmexit_stub`/`vmlaunch_entry`/`vmresume_failed` :1163/:1231/
  :1269 (the entry-contract pair).
- **`kernel/src/vm.rs` at `af0031c5`** (2444 lines) — the shared
  contract layer, already host-mounted (`r01a-host` lib.rs:6623):
  the unified `VmExit` taxonomy :381–400 — 16 variants
  (Halt/Io/Msr/Cpuid/Exception/EptViolation/Npf/Shutdown/
  InvalidInstruction/ExternalInterrupt/Timer/
  NestedPagingFailure/Debug/Pause/Kick/Unknown) — + `MemAccess`
  + `encode()` :412–455 emitting the frozen `VCPU_RUN_EXIT_*`
  alphabet; the SVM decode surface verbatim —
  `VM_SVM_EXIT_*` twins :1900–1925, `SvmExitRecord` :1933,
  `svm_exitcode_to_vmexit` :1962 (total — unmapped →
  `Unknown{raw}`, never panic, never silent resume); the run
  arms — `svm_vcpu_run` :2077 (K-complete, NRIPS/NP gates
  fail-closed before any guest state) vs the VMX arm's
  `"VMX vmlaunch is host-gated in A3"` refusal :1457; the
  perms twins `ept_perms_for`/`npt_perms_for` :883–921; the
  intercept split — `Vm::{set_msr_intercept,set_io_intercept}`
  :1219/:1265 apply live into `SvmInterceptBitmaps` on SVM but
  stage `staged_msr_intercepts`/`staged_io_intercepts` :513/:515
  for VMX (`take_staged_controls` :1325 — "VMX keeps the staged
  model until its vmlaunch leg" :1237); the cfg-split state
  enums `VmBackendState`/`VcpuBackendState`/`GmemBackendState`
  :288–343; `provision_vcpu_state` :1830 (the DQ-30-1(b) boot
  call both backends serve).
- **The freeze guard's watch set** — `tools/freeze_manifest.py`
  verbatim: `shared/src/syscall_abi.rs` +
  `kernel/src/syscall/{abi.rs,mod.rs}` + `ABI-FREEZE-1.0.md` +
  `docs/ring0/decisions/`. `kernel/src/vm.rs` is **unwatched** —
  the 41.2 decode model lands amendment-free (P41-R2: it changes
  no frozen shape — it consumes the frozen alphabet, never adds
  to it).
- **`kernel/logs/r39-k/NOTES.md` + `kernel/logs/r38-hw/NOTES.md`**
  — the parked inventories verbatim: the promoted K set (K-1..K-5
  + the A-29-1 traversal + §9.5, **31-K1..6 closed-as-moot** per
  DQ-39-9(a), **32-K1..5/33-K1..3/34-K1/35-K1/36-K1/38-K-1
  re-pointed**, 38-K-2 + 36-K2..4 + 37-K1/2 + K-36-1/2 +
  38-K-3/4 unchanged, 39-K-1..5 the phase's own) — all AMD-box;
  the HW set 38-HW-1..4 (RX 7600; P38-R6 provisioning flag);
  DQ-29-1's bound verbatim (TCG `qemu64,+svm,+npt` advertises
  svm+npt, never nrip-save — every SVM runtime row stays
  host-gated K) — and the DQ-RM-6 carry (hardware campaign owner:
  the user; the roadmap parks, never skips).
- **The TCG live-column surface verified** — `tools/run-r30-1-tcg.sh`
  (+`-r30-2`/`-r30-6`): `hypervisor-svm` under TCG proves the run
  arm's typed refusal (`SYS_VCPU_RUN` → `MissingCapability("nrips")`
  → `SYS_ERR_VM_UNSUPPORTED`; `[VM] SYS_VCPU_RUN: nrips` +
  `[VMM] VCPU_RUN refused: nrips`) + the `SYS_VCPU_REGS` door
  chain on the created-but-refused vcpu; `tools/run-r39-6-tcg.sh`
  family: the 6-cell pt/ptvblk/ptgpu × `intremap`{0,1} grid — the
  39.4 non-regression shape (`marker_chains` byte-comparable
  against `kernel/logs/r38-2b/` baselines, `kernel/logs/
  r39-4-tcg/` the post-removal evidence). No VMX TCG leg can
  exist — QEMU TCG cannot emulate VT-x for a guest (the DQ-29-1
  bound's vendor twin — recorded verbatim, never probed-around).
- **m-38-2 verbatim** (the 38-rev ledger row, PLAN-PHASE38:554):
  DDENV corroborate keys `dma_authority_slot` on
  `rec.has_dma_scope != 0` (`shared/src/ddenv.rs`:351–355) +
  `device_window_len` keys the same bit (`shared/src/
  inventory.rs`:267–271) while the claim mints it on
  `dma_scope().is_some() && dma_covered` (`kernel/src/cap/
  space.rs`:~2909) — an uncovered-but-dma-scoped PCI record
  reports a one-slot occupancy swap; fail-closed downstream
  (`ddenv-window-incomplete`), unreachable on TCG, pre-existing
  v1 shape — "corrective row belongs to a future lane". This
  phase is that lane's first candidate — DQ-41-3 dispositions it.
- **The I.3B HOLD surface** — `docs/ring0/
  R0_10_CONCURRENCY_CONTRACT.md` (:207 the verified-edge table's
  KVM-gated row; :601 XCPU-7; :594 L-IRQ-1) + `IOMMU_STATE.md`
  :105–107 — the multi-AP evidence TCG cannot produce
  (`-smp` unreachable, MissingInvariantTsc); roadmap-41.4's
  re-attempt lands as a 41.4 leg on **both** vendor columns.
- **`PLAN-PHASE39.md`/`PLAN-PHASE40.md`** — the format + the
  ruling chain this phase carries (the park doctrine P39-R1/R4
  shape; the kept-mechanism verdict rows; the delta-table
  accounting; the in-flight-sets discipline).

## Matrix-column allocation

| Column | Evidence class | Cells this phase | Verdict |
|---|---|---|---|
| TCG-SVM (`hypervisor-svm` under QEMU TCG, `qemu64,+svm,+npt`) | T — emulated | The surviving pt/ptvblk/ptgpu × `intremap`{0,1} grid + the vmentry-gate family (run-refusal + door chain) | **Live** — 41.3 re-runs it; every cell a log |
| Host-parity (the VMX static verifier + parity pins) | H — host-testable | Decode-contract parity: every `VmExit` variant reachable from the VMX alphabet; descriptor/intercept/leaf parity | **Placeholder** — the Intel column's named stand-in; proves contract parity, proves nothing about execution (P41-R4) |
| KVM-AMD (the AMD nested-KVM box) | K | The r39-k inventory promoted verbatim — K-1..K-5 + A-29-1 + §9.5 + 32-K*/33-K*/34-K1/35-K1/36-K*/37-K*/38-K*/39-K* at their DQ-39-9 dispositions | **Parked run-ready** — user-provisioned (DQ-RM-6); recorded, never claimed |
| KVM-Intel (nested-VMX KVM or rented bare-metal) | K-Intel | The authored Intel set: the roadmap's 41.1 legs verbatim + `vmclear` doorbell + the mechanism-level Intel twins the census maps | **Parked run-ready, authored this phase** — "not run — gated on Intel silicon" verbatim |
| HW-AMD (bare metal, RX 7600 campaign) | HW | 38-HW-1..4 promoted verbatim | **Parked run-ready** — user-provisioned |
| HW-Intel | HW | The hardware halves of the roadmap's 41.1 legs (EPT identity DMA + VT-d attach `--intremap 1` on hardware) | **Parked run-ready** — "not run — gated on Intel silicon" verbatim |

## Rulings

| ID | Ruling (RATIFIED — architect, 2026-09-22) |
|---|---|
| **P41-R1** | **Enter on the post-removal/post-freeze base** (`af0031c5` or later — U12, G-corr-2, 39.6-corr in flight at branch time; the base advances to whatever `hoplite/parion-f1e092d0` carries at implementation time). The P27..P40 ruling chain carries verbatim: contracts normative — the doc wins over the code on conflict; contract files additive-only; no hardware claims (TCG proves the emulated path only; QEMU/TCG evidence never reads as hardware evidence); `docs/ring0/` normative text not edited (status tails excepted); benchmark wins recorded, never claimed; the park doctrine carries verbatim — every guest-executing or silicon leg is recorded run-ready in `kernel/logs/r41-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on a box. |
| **P41-R2** | **The matrix's subject is mechanism fidelity — zero ABI surface.** The freeze already pinned the wire the backends serve (rows 50–59 + 71/73/74/76 + the `VCPU_RUN_EXIT_*` alphabet); the phase authors **zero ABI changes, zero amendments** — the decode model consumes the frozen alphabet, never adds to it; `vm.rs` sits outside the freeze guard's watch set, so 41.2's additions are plain implementation code. If any leg's correct execution would touch a frozen shape (a wire field, a `VCPU_RUN_EXIT_*` encoding), the leg refuses and files the finding as a carry — the matrix measures mechanism, it never re-opens the freeze. |
| **P41-R3** | **Class honesty per column.** Every matrix cell carries its evidence class verbatim (T emulated / H host-pin / K / HW); a cell never promotes by adjacency, a parked leg never reads as evidence, and the Intel column's H placeholder **never claims the column** — the roadmap's exit text applies verbatim ("every cell either evidenced or named 'not run — gated on X'"). No Tier 1 claim without both vendors on HW — the HARDWARE_SUPPORT_POLICY rows are written from the matrix only. |
| **P41-R4** | **The static verifier's bound is named.** The 41.2 harness proves *decode-contract parity* — that the VMX mechanism's exit alphabet maps totally into the shared `VmExit` taxonomy with the same field semantics the SVM decode pins — plus descriptor/intercept/leaf coverage parity host-side. It is a compile-time-equivalent proof of the contract surface and **nothing more**: it never proves VMX executes, never proves a vmlaunch correct, never substitutes for the K-Intel column. The bound is written verbatim into the harness's own artifact so a reader cannot over-read it (DQ-41-2's named-placeholder rule). |
| **P41-R5** | **The silicon columns re-point, never re-park-silently.** 41.4's record assigns every parked leg to its named vendor column: the AMD column is the r39-k promotion verbatim (31-K1..6 stay recorded closed-as-moot — DQ-39-9 verdicts are never re-litigated); the Intel column is authored — the roadmap's verbatim legs plus the census-derived mechanism twins — each leg carrying trigger + carrier + verdict family + its provisioning gate. A leg whose subject genuinely has no Intel twin records "no vendor twin — <reason>" rather than inventing one; a leg that can only ever run on one vendor is named single-vendor, never silently dropped. |
| **P41-R6** | **Suite-floor + accounting honesty.** The "count never decreases" convention records — the phase adds `r41_*` pins (the census pins, the verifier's decode/parity pins, the grid/doc structural pins); the floor re-baselines upward through named rows only, the P39-R3/P40-R6 delta-table shape carried. Every pin is real exercised-or-structural coverage, never `assert!(true)` filler — 41-rev verifies. |
| **P41-R7** | **Lane discipline** (the P40-R7 shape carried): one commit per step `phase41 41.X:`; sidecar per step under `kernel/logs/solo-integration/` (`r41-*-*.cmd.txt`); ledger rows appended at this table's end only — never in other phases' plans; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push. Disjoint file ownership: 41.1 the census artifact + `r41_1` pins; 41.2 `kernel/src/vm.rs` (the decode model + twins) + `r41_2` pins — **never** `svm.rs`/`vmx.rs` bodies (the mechanism is the subject under measurement, never edited to fit it — drift is recorded, not fixed in passing); 41.3 `tools/` runner dispositions + `kernel/logs/r41-3/`; 41.4 `kernel/logs/r41-k/`; 41.5 the matrix doc + `docs/` status tails + `HARDWARE_SUPPORT_POLICY` rows + `r41_5`; 41.6 dispositions + `r41_6`. **Never touches the in-flight sets**: U12's (`shared/src/d3_contract.rs`/`vfs_contract.rs`, `vfs_server/`, `userland_rt/`, `shell/`, `tmpfs/`), G-corr-2's (`assistant/`, `shared/src/assist_contract.rs`, `conformance/assist/`, `tools/run-g9-tcg.sh`), 39.6-corr's (`kernel/src/cap/space.rs`, `kernel/tests/r01a-host/src/r39_6.rs`, `tools/run-r39-6-tcg.sh`) — the last is exactly why m-38-2's mint side is out of lane reach (DQ-41-3). |
| **P41-R8** | **Exit gate = 41-rev + the architect's sign-off** — the review signed and the H/T legs green; K/HW legs pending never block close (the matrix's unpromoted columns are its *content*, not its defect). `RING0_ROADMAP`'s R0.13 row's verdict (CLOSED vs carried-into-42.1) is the architect's call at sign-off — the phase publishes the matrix; the row names regressions the Intel column cannot yet evidence, so the honest record is the published matrix with its gates named, not a claimed parity (DQ-41-8). |

## Amendments named by this plan

**Zero consumed; zero drafted.** The phase allocates no ABI row,
no error code, no wire op, no cap type; the 41.2 decode model is
implementation code consuming the frozen `VCPU_RUN_EXIT_*`
alphabet — never a frozen-surface change. If an implementation
leg discovers a correct execution requires a frozen-surface
delta, it stops and files the carry — the freeze's amendment gate
(the 40.4 machinery) is the only path, and this phase never
drives it (P41-R2).

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| **41.1** | **The parity inventory (doc+H) — the matrix's row set derived from code.** A machine-derived census (the 40.1 shape) of every `cfg`-split or vendor-specific decision point in the surviving mechanism, each cited file:line: (a) backend selection + the cfg twins (`VmmBackend`, `VmBackendState`/`VcpuBackendState`/`GmemBackendState` :288–343, `provision_vcpu_state` :1830); (b) probes (`svm::init_bsp_probe`+`validate_vm_cr` vs `vmx::init_bsp_probe`+`check_vmx_feature_control` — asymmetric capability surfaces); (c) enable paths (EFER.SVME+HSAVE vs CR4.VMXE+VMXON lifecycle); (d) state objects (`VmcbPage` control/save offsets vs `Vmcs` field encodings — the VMCB↔VMCS coverage map); (e) entry contracts (`svm_vmrun_stub`+`SvmExitFrame`+VMSAVE/VMLOAD host state vs `vmlaunch_entry`+`vmexit_stub`+`VmExitFrame`+manual `IA32_KERNEL_GS_BASE` pair + the RFLAGS caller-clobbered caveat F-E3-2); (f) second-level tables (`Npt`/`NptPerms` PWT/PCD/NX/UC vs `Ept`/`EptPerms` MT/UC-bit63/AD — incl. `MAX_NPT_TABLE_PAGES=192` vs `MAX_EPT_TABLE_PAGES=160` and the flush-posture divergence: SVM `TLB_CONTROL`/`FLUSH_BY_ASID` decode kept vs INVEPT absent/host-gated-A4 verbatim); (g) intercept machinery (`SvmInterceptBitmaps` live IOPM/MSRPM + MISC1/2 bits vs the VMX staged lists + `configure_vmcs_execution_controls` surface — the IOPM direction-blind note carries verbatim); (h) the exit alphabets (SVM_EXIT_* 0x072/0x078/0x07b/0x07c/0x07f/0x400/0x40–0x5f/0x60/0x61/0x64/MAX vs EXIT_REASON_* 10/12/30/31/32/48 + basic_reason + the exception/NMI/external-interrupt reasons the bitmap surface implies) mapped into the 16-variant `VmExit` taxonomy — incl. where the taxonomy itself forks vendor-shaped (`EptViolation` vs `Npf`); (i) decode symmetry — `svm_exitcode_to_vmexit` total+host-pinned vs **absent** on VMX (`handle_vmexit` is the print+Stop skeleton — the asymmetry 41.2 closes); (j) run gates — `nrips`+NP fail-closed before state vs the VMX arm's "host-gated in A3" refusal; (k) injection (`INT_CTL`/V_IRQ window/`set_int_vector` vs `staged_inject`/`VM_ENTRY_INTR_INFO`); (l) host-state save/restore (HSA vs VMCS host fields + the manual GS pair); (m) teardown (the recorded "no `EFER.SVME` restore" gap vs `vmclear`/`vmxoff` — the R0_5 §9 deferral). Every row lands a verdict: parity-held / parity-gap-named / single-vendor / K-parked. | The census artifact (`docs/audits/` or the matrix doc's row section); `r41_1` structural pins (the alphabet sets, the cfg-twin census, the budget-const divergence recorded); sidecar `r41-1-*.cmd.txt` | — |
| **41.2** | **The host-side parity harness (H) — the VMX static verifier.** The `r29_4` shape verbatim on the other vendor: `VM_VMX_EXIT_REASON_*` twin consts + `VmxExitRecord` (the fields `VmExitContext::read` already captures — reason/basic_reason/qualification/instruction_len/guest_rip/gpa — plus the record fields the taxonomy's variants need, each named to its VMCS_RO/GUEST source) + `vmx_exit_reason_to_vmexit` — a **total** decode in `kernel/src/vm.rs`: every exit reason the VMX mechanism can raise maps to exactly one `VmExit` variant (CPUID 10→`Cpuid`, HLT 12→`Halt`, IO 30→`Io` via the pinned qualification layout, RDMSR 31/WRMSR 32→`Msr`, EPT_VIOLATION 48→`EptViolation` incl. access-bit decode → `MemAccess`, exception/NMI + external-interrupt + triple-fault reason families → `Exception`/`ExternalInterrupt`/`Shutdown` per the record's fields); unmapped/malformed → `Unknown{raw}` — never panic, never silent resume. **Not wired to `handle_vmexit`** — the model lands as the decode contract the K-Intel carrier plugs into (DQ-41-5). Plus the parity pins: perms-twin coverage (`ept_perms_for`/`npt_perms_for` symmetric over the GMAP_PERM_* alphabet + `uc()`), PS-leaf parity (map/translate/unmap on both), the staged-intercept surface ↔ `SvmInterceptBitmaps` coverage census, the VMCB↔VMCS field-coverage census vs the shared vcpu-state contract, the entry-contract pair pinned (frame field order, stub symbols). `r41_2` pins: twin-drift vs `vmx.rs` literals (the r29_4 pattern — `read_anchor` source pinning), decode totality + variant reachability (every `VmExit` variant reachable from ≥1 vendor's alphabet), qualification-layout vectors (incl. malformed → `Unknown`), the boundary pin — the model produces `VmExit`, never a `VCPU_RUN_EXIT_*` the freeze doesn't already pin. | `vm.rs` additions; `kernel/tests/r01a-host/src/r41_2.rs`; the harness bound written verbatim in the module header; sidecar | 41.1 |
| **41.3** | **The TCG SVM regression grid (T) — the live column.** The surviving grid re-run verbatim on `hypervisor-svm`: (a) the mechanism grid — `pt`/`ptvblk`/`ptgpu` × `intremap`{0,1} (the 39.4 non-regression shape — `marker_chains` byte-comparable against the r38-2b/r39-4-tcg baselines); (b) the vmentry-gate family — the run arm's typed refusal (`[VM] SYS_VCPU_RUN: nrips` / `[VMM] VCPU_RUN refused: nrips` → `SYS_ERR_VM_UNSUPPORTED`) + the `SYS_VCPU_REGS` door chain on the created-but-refused vcpu (the run-r30-1/2/6 legs' shape — re-run under their surviving carriers or the current equivalent, named verbatim); every cell lands its log under `kernel/logs/r41-3/` with `*.log` force-added per convention; every cell's bound recorded verbatim (TCG = emulated SVM-only; `nrip-save` absent — the refusal IS the cell's verdict; no guest executes — DQ-29-1's answer stands). | `kernel/logs/r41-3/` logs + marker tables; `r41_3` structural pins (the runner set armed, the cell roster); sidecar | 41.1 |
| **41.4** | **The silicon column (doc) — the run-ready record.** `kernel/logs/r41-k/NOTES.md` authored with **two named vendor columns** (DQ-41-4): **AMD** — the r39-k inventory promoted verbatim: K-1..K-5 (+ the A-29-1 traversal + §9.5), 32-K1..5/33-K1..3/34-K1/35-K1/36-K1/38-K-1 at their re-pointed shapes, 38-K-2/36-K2..4/37-K1/2/K-36-1/2/38-K-3/4 unchanged, 39-K-1..5, each leg's kernel prerequisite re-named at the surviving mechanism (the r39-k carrier notes carry); 31-K1..6 recorded **closed-as-moot** verbatim — never re-parked. **Intel** — the authored K-Intel set: the roadmap's 41.1 legs verbatim (VMX runtime parity for `vmm` — the bare-payload shape then the domain-side `tools/linux-guest` /init form under VMX, since the in-kernel linux-guest consumer is gone; EPT identity-DMA + VT-d attach with `intremap=1` on a newer QEMU and on hardware); the cross-CPU `vmclear` doorbell (R0_5 §9's Intel deferral verbatim — the `last_cpu` currency the contract already tracks); **I.3B re-attempted on both vendors** (roadmap-41.4 verbatim — the multi-AP KVM evidence, AMD column + Intel column separately named); the mechanism-level Intel twins the census maps where a semantic twin exists (the VMX run-gate typed refusal observed, the exit-matrix legs mirroring K-2's traversal where the 41.2 decode gives the expected table). Each Intel leg: trigger + carrier + verdict family + the provisioning gate verbatim ("not run — gated on Intel silicon"; nested-VMX KVM or rented bare-metal — the roadmap's logistics note, DQ-RM-6's owner answer: the user). The r38-hw campaign (38-HW-1..4) promotes verbatim into the HW-AMD column; the HW-Intel half named. | `kernel/logs/r41-k/NOTES.md`; `r41_4` structural pins (the two-column roster, every leg named, no leg silently dropped vs the r39-k set); sidecar | 41.1, 41.2 |
| **41.5** | **The published matrix + dispositions + doc tails (doc+H).** `docs/ring0/R0_13_PLATFORM_MATRIX.md` authored (the ABI-FREEZE-1.0.md authored-artifact precedent): the column set {TCG-SVM, KVM-AMD, KVM-Intel, HW-AMD, HW-Intel} × the 41.1 row set — every cell either evidenced (log/pin cited) or named "not run — gated on X" verbatim; the roadmap's exit text quoted in the header. `HARDWARE_SUPPORT_POLICY` Tier rows written **from the matrix only** (no Tier 1 claim without both vendors on HW — verbatim); `HYPERVISOR_STATE` + `IOMMU_STATE` status tails (the parity matrix's pre-removal rows re-stated honestly against the post-removal mechanism — the doc's "Atualizar quando" convention); m-38-2's disposition lands per DQ-41-3; every open carry re-dispositioned verbatim (the Carries table); `r41_5` structural pins. | The matrix artifact; status tails; the carries table updated; pins; ledger row | 41.2–41.4 |
| **41.6** | **Dispositions + hygiene (H+doc).** 41.1–41.5's minor findings absorbed; the in-flight rows (U12, G-corr-2, 39.6-corr) recorded verbatim at whatever state the branch carries — never pre-staged; ledger completeness sweep (every row closed or carry-named); `r41_6` pins. | Ledger tail; pins; sidecar | 41.1–41.5 |
| **41-rev** | **Internal adversarial + fidelity review (review — the exit gate).** Verifies per P41-R8: the census's completeness (every cfg-split/vendor decision point has a verdict row — nothing escaped the inventory); the verifier's honesty (the decode is total; every `VmExit` variant reachable; the placeholder never claims execution; the bound text is in the artifact); the live column's honesty (TCG cells are refusal/mechanism evidence, never guest claims); the silicon record's honesty (every promoted leg verbatim at its DQ-39-9 disposition, every Intel leg gated-named, no leg silently dropped — the 31-K* closed-moot rows stay closed); the matrix's honesty (every cell evidenced-or-named; no Tier claim the matrix doesn't carry); the carries' honesty (nothing laundered); the in-flight rows' state quoted verbatim. | Review artifact + verdict; ledger row | 41.1–41.6 |

The standing verification set applies to every implementation
row, unchanged from the P27..P40 chain: `cargo check -p
veridian-kernel --target x86_64-unknown-none` (and the
multi-crate workspace check), the host suite from a neutral cwd
— `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml` — the
count never decreases (P41-R6); `*.log` files are gitignored and
force-added when they are evidence. Every row lands one commit +
one sidecar (P41-R7).

## Carries

| Deferral / finding | Origin | Disposition |
|---|---|---|
| The AMD K-leg inventory — K-1..K-5 (+ A-29-1 traversal + §9.5), 32-K1..5, 33-K1..3, 34-K1, 35-K1, 36-K1..4, K-36-1/2, 37-K1/2, 38-K-1..4, 39-K-1..5 | r38-k → r39-k promotion chain | **Re-pointed this phase** — 41.4 promotes them verbatim into the AMD column of `r41-k` (the matrix's owner is this phase; they are no longer just parked — they are the AMD column's named content). (Re-dispositioned at 41.5 — **matrix-consumed**: the AMD column is now the published matrix's parked content verbatim — `docs/ring0/R0_13_PLATFORM_MATRIX.md` §2/§7; every leg stays `not run — gated`, never evidence per P41-R1.) (Re-dispositioned at 41.6 — **carried verbatim, matrix-consumed**: unchanged — the AMD column stays the published matrix's parked content; every leg `not run — gated`, user-provisioned (DQ-RM-6).) |
| 31-K1..31-K6 | DQ-39-9(a) | **Closed-as-moot, recorded verbatim** — never re-parked, never re-litigated; the closure stands at 41.4. (Re-dispositioned at 41.5 — **still closed-as-moot**: recorded verbatim in the matrix's roster count only — never a cell, never re-parked.) (Re-dispositioned at 41.6 — **still closed-as-moot verbatim**: the roster's moot count only — never re-litigated.) |
| 38-HW-1..4 (RX 7600 bare-metal campaign; P38-R6 provisioning flag) | 38.5 / r38-hw | **Re-pointed** into the HW-AMD column — parked run-ready verbatim. (Re-dispositioned at 41.5 — **matrix-consumed**: the HW-AMD column's parked content; the P38-R6 provisioning flag stands front and center.) (Re-dispositioned at 41.6 — **carried verbatim, matrix-consumed**: the HW-AMD column's parked content; P38-R6 stands.) |
| The Intel silicon gate (nested-VMX KVM or rented bare-metal; DQ-RM-6 owner = user) | roadmap-41 block | **Named on every Intel-column cell** — the phase never holds open waiting on the box; the gate is the cell's own text. (Re-dispositioned at 41.5 — **landed**: `not run — gated on Intel silicon` is the verbatim cell text across the KVM-Intel and HW-Intel columns of the published matrix.) (Re-dispositioned at 41.6 — **landed verbatim**: the gate text stands as the columns' cell text; the gate itself stays user-owned (DQ-RM-6).) |
| The I.3B HOLD (multi-AP KVM evidence; TCG `-smp` unreachable, MissingInvariantTsc) | R0_10/R0_2B chain | **Re-attempt named on both vendors** at 41.4 (roadmap-41.4 verbatim); the HOLD stays a HOLD until evidence lands — never promoted by the re-attempt's existence. (Re-dispositioned at 41.5 — **held verbatim**: the matrix + the Tier rows carry the HOLD (Tier 3 — no multi-AP evidence exists); I.3B-AMD + KI-7 stay K-parked.) (Re-dispositioned at 41.6 — **held verbatim**: the HOLD stays a HOLD; I.3B-AMD + KI-7 stay K-parked.) |
| The VMX-run-arm deferral ("VMX vmlaunch is host-gated in A3", `vm.rs`:1457) + the R0_5 §9 deferral set (real `vmlaunch`/`vmrun`, INVEPT/ASID flush, cross-CPU `vmclear`, multi-AP §9 teardown) | `vm.rs` / `IOMMU_STATE.md`:107 | **Partially discharged statically, carried for execution** — 41.2 lands the decode contract host-side; the execution legs are the Intel column verbatim. The `EFER.SVME`-no-restore gap records verbatim. (Re-dispositioned at 41.5 — **carried for execution verbatim, column-named**: real `vmlaunch`/`vmrun` = KI-1/KI-6 + K-2; cross-CPU `vmclear` = KI-4 (R0_5 §9.6); INVEPT = named absent (PG-41-1-11); multi-AP §9 teardown = I.3B-AMD/KI-7; the `EFER.SVME`-no-restore gap is the matrix's §4(c) named divergence.) (Re-dispositioned at 41.6 — **carried for execution verbatim, column-named**: unchanged — every leg stays gated on its named column.) |
| **m-38-2** DDENV corroborate-vs-mint precondition divergence | 38-rev | **Disposition per DQ-41-3 — landed (a) verbatim: carried verbatim with the boundary recorded.** The carry names both directions + the gating condition verbatim: the mint-side alignment lives in `kernel/src/cap/space.rs` (39.6-corr's never-touch file — the claim mints on `dma_scope().is_some() && dma_covered`, ~:2909); the corroborate-side alignment needs the coverage verdict visible where `shared/src/ddenv.rs` (:351–355 `dma_authority_slot` keyed on `rec.has_dma_scope != 0`) + `shared/src/inventory.rs` (:267–271 `device_window_len` same bit) walk the record — and the record is a frozen DDENV-v2 wire, so surfacing the verdict is an **amendment-class** question this phase never drives (P41-R2). Neither direction is lane-clean → **re-offered to the next lane that touches either side — which IS the F-40-1-5 corrective (41.6-owned per P42-R4(b), resolved at `0131c321`) or a 42.x row**. (Re-dispositioned at 41.6 — **re-offer resolved to the named row**: the F-40-1-5 corrective's row id is named verbatim this lane — **`41-corr`** (scheduled — post-freeze §8-gated fix; subject: `entry.window` clear on UNMAP); m-38-2's re-offer target = `41-corr` or a 42.x row, verbatim.) |
| FINDING-39-6-1 (Quarantined-domain attach resurrects — `space.rs` lifecycle read) + FINDING-39-6-2 (refused quiesce strips `post_containment_confirmed`) | 39.6 | **Carried verbatim** — 39.6-corr's lane owns the corrective rows; this phase records, never touches. (Re-dispositioned at 41.5 — **carried verbatim**: the matrix records the fault2-carrying baseline honestly (r39-6-corr is the ptvblk byte-equivalence baseline, never r39-4-tcg); the corrective rows stay 39.6-corr's.) (Re-dispositioned at 41.6 — **landed**: the corrective merged at `0fb6ee84` (39.6-corr) — FINDING-39-6-1/2's corrective rows landed this phase; the fault2-carrying baseline record stays verbatim (r39-6-corr remains the ptvblk baseline cite).) |
| A-30-1 `SYS_VCPU_SREGS` row 72 named-parked (DQ-31-3 trigger — a K box serving sregs — still unmet; its trigger IS an Intel/AMD-column leg class) | Phase 30 | **Carried verbatim** — recorded named-parked; the matrix's K columns are the class of evidence its trigger needs, so the trigger is now column-named (KVM-AMD or KVM-Intel), still unmet. (Re-dispositioned at 41.5 — **carried verbatim, column-named**: the trigger stays unmet — both K columns are `not run — gated` today.) (Re-dispositioned at 41.6 — **carried verbatim, column-named**: the DQ-31-3 trigger stays unmet.) |
| Rows 67–69/78–79 reserved; `MAX-19`+ reserved; cap type 12 SharedFrame deferred (42.5's named 1.x venue) | DQ-37-2(a) / the table / §9 | **Stay verbatim** — zero allocation this phase (P41-R2). (Re-dispositioned at 41.5 — **verbatim**: zero allocated; the matrix consumes the frozen surface, never extends it.) (Re-dispositioned at 41.6 — **verbatim**: zero allocated; the freeze's reserved set untouched.) |
| The promoted freeze artifacts (ABI-FREEZE-1.0.md + manifest + guard) | 40.2/40.4 | **Carried verbatim** — the guard stays armed; this phase's diff must pass it unamended (zero ABI deltas authored). (Re-dispositioned at 41.5 — **carried verbatim**: the lane authored zero ABI surface; `tools/check-abi-freeze.sh` exits 0 on the lane diff.) (Re-dispositioned at 41.6 — **carried verbatim**: the guard stays armed; this lane authored zero ABI surface — `tools/check-abi-freeze.sh` exits 0.) |
| 39.2 external-audit HOLD cycle | Phase 39.2 | Outstanding — the cycle's verdict is its own; the matrix never fabricates CONFORMANT. (Re-dispositioned at 41.5 — **outstanding verbatim**: the matrix's counts are mechanism-honest; no review verdict is fabricated.) (Re-dispositioned at 41.6 — **outstanding verbatim**: the cycle's verdict is its own; the audit is 42.1's input.) |
| s5.1-ir interrupt-remap gate; MSI delivery on real silicon; F-15 AMD-Vi gap | earlier legs | **Carried verbatim / column-named** — MSI-on-silicon folds into the HW columns; the IR gate posture stays verbatim. (Re-dispositioned at 41.5 — **carried verbatim / column-named**: the r41-3 `ir0` cells honored the §5.1 IRTE refusal live; MSI-silicon is 36-K2/38-K-3/HWI-2 gated; F-15 stands verbatim.) (Re-dispositioned at 41.6 — **carried verbatim / column-named**: unchanged.) |
| G-track + U-track carries (ASSIST pull-generation tag — post-freeze amendment class; CDT ceiling; n-G-4; m-G-6/m-G-7; LDD-bridge oracle K-parked; `IPC_TIMEOUT_ARMED` throttle; n-U-2; vfs-v2 bulk-read note) | the G/U ledgers | **Carried verbatim** — recorded, never preempted (39.3-fuzz's zero findings; the G-corr-2/U12 lanes in flight). (Re-dispositioned at 41.5 — **carried verbatim**: recorded, never preempted; the ASSIST pull-generation tag stays a post-freeze amendment class — recorded, not authored.) (Re-dispositioned at 41.6 — **carried verbatim, Track-G owned**: the G8 flags' ownership stays Track-G's (the G11 corrective lane's live scope) — recorded, never this phase's.) |
| Navi33 policy surface (DQ-39-5) | 39.7 | Carried verbatim under its own venue. (Re-dispositioned at 41.5 — **carried verbatim** under its own venue; the r41-3 cells carry the `gpu_blocked=` token's removal honestly as named-drift.) (Re-dispositioned at 41.6 — **carried verbatim** under its own venue.) |
| vbridge daemon source absent (`VBRIDGE_ELF` staging) | vbridge record | Carried — rides to the first K-capable phase; the **wire** is frozen regardless. (Re-dispositioned at 41.5 — **carried**: unchanged; rides to the first K-capable phase.) (Re-dispositioned at 41.6 — **carried verbatim**: unchanged; rides to the first K-capable phase; the wire stays frozen regardless.) |
| n-34-2 in-flight-DMA residual; claim-window/claim-span contract class; n-32-1/n-32-2; fb+PS/2 fixture; F-13; 28.6 deferrals; F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK`; forced-exit doorbell honesty; the 25.12 HW run; the 24.7 external review | earlier legs | **Carried verbatim** — venue is each carry's own; the matrix records, never absorbs. (Re-dispositioned at 41.5 — **carried verbatim**: venue is each carry's own; the matrix records, never absorbs.) (Re-dispositioned at 41.6 — **carried verbatim**: venue is each carry's own.) |
| The in-flight lanes — U12, G-corr-2, 39.6-corr | this branch | Recorded verbatim at whatever state the branch carries — **this phase never touches their sets** (P41-R7). (Re-dispositioned at 41.5 — **recorded verbatim at branch state**: wfix-1 merged `d80b6d10`, p42-plan merged `536a7720` + ratified `0131c321`, G11 in flight; U12/G-corr-2/39.6-corr sets untouched this lane.) (Re-dispositioned at 41.6 — **recorded verbatim at branch state**: the plan's named set all merged this phase — U12 `f931022b`/`9927ce27`, G-corr-2 `75b88b83`, 39.6-corr `0fb6ee84` (the corrective for FINDING-39-6-1/2 landed — the attach-door lifecycle gate + the quiesce-door claim seeds `post_containment_confirmed`); wfix-1 merged `d80b6d10` (F-40-3-1/3 closed wrapper-only, zero §13 — incl. its disclosed **G11-scoped compat-`;` flag**: the `print`→u64 widen forced mechanical `{ print(...); }` arm wraps + `};` terminators ONLY, zero behavior change — vmm_smoke ×52, assistant ×2, console ×1, tcg_driver ×1, e1000_claim_stub ×1, user/ask + user/fetch ×1 each; compile-contract only, no G11 logic touched); **in flight at branch cut — landed upstream during this lane**: **G11** (assistant tool-use v1 — `assistant/`, `shared/src/assist_contract.rs`, `conformance/assist/`, `shell/`, `user/ask`, `tools/run-g*.sh`) merged `0097cdd7` (client-executed tool-use v1 — `[[tool:]]` convention, shared tool_loop client, shell tool/toolrep verbs, user/ask six legs, conf 40, g11_tooluse pins, run-g11-tcg.sh; + `b83572ce` evidence/ledger) and **inv-sweep** (`docs/ring0/RING0_COMPONENT_INVENTORY.md` re-derivation) merged `f7974055` (`ef2566d2` — the declared lexical recount; its `41-inv` ledger row lands upstream of this lane's) — never pre-staged; this lane touches none of their sets.) |
| **F-40-1-5** `entry.window` residual (`SYS_VIRTIO_DMA_UNMAP` unmaps + flushes but never clears `virtio/handoff.rs:362`'s `get_or_insert` record) | 40.1 census (M) / freeze §10 | **Carried-to-owner: 41.6** — the numbered row resolved at the ratified 42-plan (`0131c321`, **P42-R4(b) resolved**: the Phase-41 hygiene/dispositions row names the corrective-row id in its carries sweep; the fix itself remains a post-freeze change under the §8 gate). The fix surface (`virtio/handoff.rs` / `iommu/mod.rs` lifecycle) sits outside every 41.x lane's file set (P41-R7) — this lane names the owner, never the fix. (Re-dispositioned at 41.6 — **owner row id named verbatim**: **`41-corr`** (scheduled — post-freeze §8-gated fix; subject: `entry.window` clear on UNMAP) — the fix does NOT land in this lane; the architect schedules the lane. 41.6's assignment per P42-R4(b) is discharged verbatim.) |
| The 41.3 flag — ptvblk byte-equivalence claims must cite r39-6-corr, not r39-4-tcg | r41-3 sidecar | **Landed** — the matrix's §9 honesty register cites r39-6-corr as the ptvblk baseline verbatim. (Re-dispositioned at 41.6 — **landed verbatim**: the §9 register stands.) |
| The 41.4 flags — KI-5's floor records "typed refusal observed" pending silicon; KI-1/2/3/6 park behind the VMX run arm (PG-41-1-2); 31-K1..6 closed-as-moot, never re-park | r41-4 sidecar | **Landed** — all three carried verbatim into the matrix: KI-5's floor in §9, the PG-41-1-2 parks in the (j) cells, the moot set as roster count only. (Re-dispositioned at 41.6 — **landed verbatim**: the cells/§9 stand.) |
| 41-corr's TCG leg — zero in-tree `SYS_VIRTIO_DMA_UNMAP` consumers (grep-verified at its census: `libveridian::virtio_dma_unmap` wrapper uncalled; virtio-blk delegates unmap+IOTLB to the broker revoke) | r41-corr tcg_bound (`r41-corr.cmd.txt`) | **Discharged at 41-ev** — `vmm_smoke/src/pt_leg.rs`'s `vblk_ev_unmap_reclaim` arc is the first in-tree consumer: `virtio_dma_unmap(handle, PT_LIVE_VADDR, PT_LIVE_LEN)` → `Ok` → `virtio_dma_map` re-claim of the same range → `Ok`, plus the never-mapped (`Ok` — idempotent no-record, the kernel's actual answer) and zero-length (typed refusal) edge legs; verbatim TCG evidence `kernel/logs/r41-ev/ptvblk-ir1/` ×3 iterations (`exit_status=0`, marker chains in order). |
| 39.2-corr's retention-release bound — F-39-2-A's `dma_release_phys_range` inside `SYS_VIRTIO_DMA_UNMAP`'s single hold had no in-tree TCG visibility (no consumer ever reached the arm) | PLAN-PHASE39 39.2-corr row / `r39-2-corr.cmd.txt` | **Discharged at 41-ev** — the same `vblk_ev_unmap_reclaim` arc exercises the real kernel path under TCG: the UNMAP retires the SLPT record + releases the frame retention (`removed.hpa.0/.len`) + clears `entry.window` inside the arm's single `VIRTIO_DEVICES` hold; the re-claim's `get_or_insert` admits the fresh record — the retire ran live, not just host-pinned. Verbatim evidence `kernel/logs/r41-ev/ptvblk-ir1/`. |

## Design questions

- **DQ-41-1** What "multiplatform" honestly means without Intel
  silicon. **(a) Mechanism-fidelity matrix — recommended:** the
  phase produces a matrix whose columns are evidence-classed
  verbatim — TCG-SVM live (T), the VMX static verifier (H —
  named placeholder), the K/HW columns parked run-ready —
  because the freeze made the ABI stable; what remains to prove
  is that the *mechanism* holds on both vendors, and the honest
  present-tense answer is "SVM: emulated-mechanism + K-parked;
  VMX: contract-parity-proven + never-run". **(b) Defer the
  phase until Intel silicon exists** — rejected: the roadmap
  sequenced it now, the TCG/H columns are real work, and the
  parked columns are *more* honest as named cells than as an
  absent phase. **(c) Claim parity from the verifier** —
  rejected: class laundering; a contract-equality proof is not
  an execution claim.
- **DQ-41-2** Whether the VMX static verifier counts as the
  Intel column's honest placeholder. **(a) Yes — named as such,
  never claimed green — recommended (the architect's lean
  accepted):** the verifier proves decode-contract parity —
  every exit reason the VMX mechanism can raise lands in the
  shared `VmExit` taxonomy with pinned field semantics — which
  is exactly the divergence class that would otherwise rot
  silently while TCG exercises SVM only; the column's cells
  record "H-verified contract parity; not run — gated on Intel
  silicon" verbatim. **(b) Count the column green** — rejected:
  proven contract ≠ executed path. **(c) No VMX work until
  silicon** — rejected: the decode contract exists today in
  prose only (the skeleton's print+Stop); leaving it unpinned
  lets the two vendors' alphabets diverge unobserved — the
  matrix's whole point.
- **DQ-41-3** m-38-2's ownership (the DDENV corroborate-vs-mint
  precondition divergence). **(a) Carried verbatim with the
  boundary recorded — recommended:** the finding's own note says
  "corrective row belongs to a future lane" and 41 is the next
  lane, but the lane-clean check fails today on both plausible
  fix directions — the mint-side alignment lives in
  `kernel/src/cap/space.rs` (39.6-corr's never-touch file), and
  the corroborate-side alignment needs the coverage verdict
  visible where `shared/src/ddenv.rs`/`inventory.rs` walk the
  record (the record is a frozen DDENV-v2 wire — surfacing the
  verdict is an amendment-class question this phase never
  drives). The honest disposition: the carry row names both
  directions and the gating condition verbatim — re-offered to
  the architect if they rule a corroborate-side-only fix legal.
  **(b) Absorb in 41.5's dispositions** — rejected today for the
  boundary reasons above; never silently half-fixed.
- **DQ-41-4** The silicon record's shape. **(a) One
  `kernel/logs/r41-k/NOTES.md` with two named vendor columns —
  recommended:** AMD = the r39-k promotion verbatim (the
  single-file promotion convention carried), Intel = the
  authored leg set; the matrix reads the file's columns
  directly. **(b) Separate r41-k-amd / r41-k-intel files** —
  rejected: splits the two-column comparison the phase exists to
  publish; the single file's column split is the record.
- **DQ-41-5** The VMX decode model's landing shape. **(a) The
  `r29_4` shape verbatim in `vm.rs` — recommended:** twins +
  record + total decode in the host-mounted contract layer
  (where `svm_exitcode_to_vmexit` lives — parity of venue keeps
  the contract singular), pinned by `r41_2` source anchors +
  executed decode vectors; **never wired to `handle_vmexit`**
  this phase — the vmlaunch arm stays host-gated verbatim, the
  model is the contract the K-Intel carrier plugs into.
  **(b) Wire it into `handle_vmexit` now** — rejected: dispatch
  code no leg can exercise is the dead-code shape the removal
  just eliminated. **(c) Keep the decode in the test crate** —
  rejected: a test-local decode invites a second truth; the
  contract layer is the venue.
- **DQ-41-6** The published matrix's venue. **(a)
  `docs/ring0/R0_13_PLATFORM_MATRIX.md` authored artifact —
  recommended:** the ABI-FREEZE-1.0.md precedent — a named
  artifact the exit's "matrix published" can point at, with
  status tails citing it from `HYPERVISOR_STATE`/`IOMMU_STATE`/
  `HARDWARE_SUPPORT_POLICY`/`RING0_ROADMAP` where lane-clean.
  **(b) Plan-file only** — rejected: the roadmap's exit is a
  published matrix; a plan row isn't where a reader finds it.
  **(c) Rewrite `HYPERVISOR_STATE`'s parity matrix in place** —
  rejected: normative bodies untouched; status tails are the
  convention.
- **DQ-41-7** The TCG column's cell set. **(a) The surviving
  grid + the vmentry-gate family — recommended:** the
  pt/ptvblk/ptgpu × `intremap`{0,1} mechanism grid *plus* the
  run-gate/door-surface legs — the refusal path is the SVM
  column's only observable vmentry evidence and belongs on the
  matrix. **(b) Mechanism grid only** — rejected: a matrix
  column without its vmentry-gate cells under-reports the one
  hypervisor surface TCG actually exercises.
- **DQ-41-8** The R0.13 roadmap row's verdict at phase end.
  **(a) Recorded verbatim — the architect disposes at
  sign-off — recommended:** the phase delivers the published
  matrix; the row's own text names "Intel/AMD regressions" and
  the exit allows gated cells — whether that state is CLOSED or
  carried-into-42.1's gate audit is the architect's call, never
  the lane's. **(b) Lane self-closes the row** — rejected: the
  Intel column is parked; self-closing launders the gate.
- **DQ-41-9** Ordering vs the in-flight lanes. **(a) Nothing
  gates — recommended:** the phase's subject (hypervisor
  mechanism fidelity + the matrix record) is disjoint from
  U12's vfs/userland set, G-corr-2's assist set, and
  39.6-corr's cap-space set; the never-touch lists are verbatim
  in P41-R7; in-flight rows recorded at whatever state the
  branch carries (m-38-2's boundary depends on 39.6-corr's file
  — recorded, not waited on). Flagged for the architect's
  confirmation since the lanes overlap in calendar time (the
  DQ-40-8 shape).

## Out of scope

- Any guest execution — TCG cannot run a guest under either
  vendor's model (SVM: `nrip-save` absent, DQ-29-1 stands; VMX:
  TCG cannot emulate VT-x); every such leg is K/HW-named.
- Any hardware execution — the K/HW columns are authored and
  parked, never run (user-provisioned silicon, DQ-RM-6).
- Wiring the VMX run path — `handle_vmexit` stays the kept
  skeleton; the 41.2 decode is a contract model, never a
  dispatched path (DQ-41-5(b)).
- Any ABI change or amendment — zero rows, zero codes, zero wire
  edits; the frozen surface is consumed, never touched
  (P41-R2); the freeze guard's diff must stay silent.
- Editing `svm.rs`/`vmx.rs` to fit the matrix — the mechanism is
  the subject under measurement; divergence is recorded, never
  normalized in passing (P41-R7).
- Authoring N1, the ASSIST pull-generation tag's v2 fix,
  SharedFrame, multi-vCPU guests, audio, a second LDD — the
  frozen/deferred venues are verbatim elsewhere.
- m-38-2's *fix* — the disposition is the phase's, the
  corrective is DQ-41-3's boundary's.
- The never-touch sets — U12's, G-corr-2's, 39.6-corr's
  (P41-R7 verbatim).
- Tier claims the matrix doesn't carry — no Tier 1 without both
  vendors on HW (the roadmap exit verbatim).
- `cargo fmt --all`; `docs/ring0/` normative text (status tails
  excepted); ledger rows in other phases' plans; a PR (the lane
  branch is the deliverable; the architect ratifies at merge).

## Ledger

| Step | Outcome | Status | Commit |
|---|---|---|---|
| 41-plan | **Plan draft — the R0.13 multiplatform matrix phase.** Read order executed: the roadmap verbatim via `git show 487ce77:PLAN-ROADMAP-PHASES-28-42.md` (file absent at HEAD by construction) — Phase-41 rows 552–573 quoted verbatim in Normative inputs (41.1 VMX runtime parity bare-payload→/init→EPT-identity-DMA+VT-d-attach `intremap=1` K-Intel/HW-Intel; 41.2 cross-CPU `vmclear` doorbell R0_5 §9 deferral K-Intel; 41.3 regression matrix {TCG,KVM-AMD,KVM-Intel,HW-AMD,HW-Intel}×{native blk,LDD blk,LDD net,lifecycle,IR posture} log-per-cell-or-"not run"; 41.4 I.3B multi-AP both vendors; 41.5 HARDWARE_SUPPORT_POLICY Tier rows from the matrix only; exit "matrix published; every cell either evidenced or named 'not run — gated on X'. No Tier 1 claim without both vendors on HW") + the Intel-host logistics note verbatim (none in the project — rented bare-metal or nested-VMX KVM, user-owned) + Phase-42 read for the boundary (the matrix is 42.1's input, never its substitute); `docs/ring0/RING0_ROADMAP.md` (R0.13 :27 + R0.4 :18 parity-claims blocker + R0.7 :21); `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` (RATIFIED-AMENDED — the §1 object model, the per-backend teardown rows :149/:151, §9.6 `vmclear`+`last_cpu`, the F-14 corrections); `docs/ring0/HYPERVISOR_STATE.md` full (the pre-removal parity matrix :38–51, the E3 dispositions, the Phase-39 removal note verbatim — kept-mechanism list + 4160→1604/4096→1610 + the re-baseline) + `IOMMU_STATE.md`:105–107 (the deferral set I.3B names verbatim) + `HARDWARE_SUPPORT_POLICY.md` (the Tier table — Tier 1 = real hardware tested, the matrix's claim bound); `docs/ring0/ABI-FREEZE-1.0.md` + `tools/freeze_manifest.py` (the watch set — shared/syscall_abi + kernel/syscall/{abi,mod} + the freeze doc + decisions/; `vm.rs` unwatched → the decode model lands amendment-free); the surviving mechanism verified at `af0031c5`: **svm.rs** 1604 (VMCB offsets :62–107, intercept bits :109–118, SVM_EXIT_* :121–127, NPT consts/perms/leaves :139–774, VmcbPage :808–1174, probe/enable/stub :1176–1483, SvmInterceptBitmaps+MSRPM_RANGE_* :1505–1604 — IOPM direction-blind + 3-range MSRPM `BadBitmap`), **vmx.rs** 1610 (capability MSRs :60–74, control bits :89–95, EPT consts :97–120 incl. MAX_EPT_TABLE_PAGES=160, VMCS encodings :122–224, EXIT_REASON_* :226–231, VmExitContext::read+io_* decode :807–836, probe/VMXON/host-state/vmxoff :838–1309, `handle_vmexit` skeleton :1151 — **no VMX→VmExit decode exists**), **vm.rs** 2444 (the 16-variant `VmExit` :381–400 + `encode` :412–455, `VM_SVM_EXIT_*` twins :1900–1925 + `SvmExitRecord` :1933 + total `svm_exitcode_to_vmexit` :1962, `svm_vcpu_run` :2077 K-complete vs the VMX arm's "host-gated in A3" refusal :1457, `ept_perms_for`/`npt_perms_for` :883–921, staged VMX intercepts :513/:515 + `take_staged_controls` :1325, the cfg-twin state enums :288–343, `provision_vcpu_state` :1830, `set_*_intercept` live-SVM/staged-VMX split :1219–1314); `kernel/logs/r39-k/NOTES.md` + `r38-hw/NOTES.md` (the promoted K inventory + DQ-39-9(a) dispositions verbatim — 31-K* closed-as-moot, 32-K*/33-K*/34-K1/35-K1/36-K1/38-K-1 re-pointed, mechanism legs unchanged, 39-K-1..5; the RX-7600 HW set; DQ-29-1's bound: TCG `qemu64,+svm,+npt`, never nrip-save, never VT-x — all SVM runtime rows host-gated K) + the TCG surface (`run-r30-1/2/6-tcg.sh` the vmentry-gate refusal + door-chain shape; `run-r39-6-tcg.sh` the 6-cell grid — the 39.4 non-regression convention, `r39-4-tcg/` logs); m-38-2 re-verified verbatim (`ddenv.rs`:351–355 `has_dma_scope`-only + `inventory.rs`:267–271 vs `space.rs` ~:2909 `dma_scope && dma_covered` — the one-slot swap; `space.rs` is 39.6-corr's file — DQ-41-3); `PLAN-PHASE39/40` (the format + the park doctrine + the freeze precedent + the carries + the DQ-40-8 ordering shape). Host suite verified this lane **2636/0/19 + 19 doctests**; `cargo check -p veridian-kernel --target x86_64-unknown-none` clean + the 4-crate workspace check clean. Milestone + P41-R1..R8 + DQ-41-1..9 drafted PROPOSED. | done | `phase41 plan:` |
| 41.1 | **The parity inventory (doc+H).** The matrix's row set enumerated machine-checkably: `docs/audits/AUDIT-BRIEF-PHASE41-41.1.md` — the (a)–(m) tables with per-row file:line + verdict (55 hypervisor `#[cfg]` decision points in `vm.rs` / 61 total; 3 cfg-twin state enums; alphabets 7 SVM_EXIT_* + 12 VM_SVM_EXIT_* twins vs 6 EXIT_REASON_* → the frozen 16-variant `VmExit`↔`VCPU_RUN_EXIT_*`; VMCB 21+23 vs VMCS 21+5+54+20 surfaces) + the **18-row parity-gap census PG-41-1-1..18** (9 primary / 9 secondary — the 41.2 checklist verbatim; headline: **no VmExit producer exists on the VMX path**, every VMX primitive is provisioned-uncalled grep-verified, intercept doors refuse verbatim never-stage, 192-vs-160 budgets + len==0 divergent verdicts recorded, 11 vendor-structural classes named not-defects) + `r41_1` 18 structural pins asserting the census (twin counts, absence lists, divergence literals, decode symmetry — executed coverage on `VmExit::encode` + `svm_exitcode_to_vmexit`, source anchors elsewhere). Both `cargo check` gates clean; suite **2673/0/19 + 19 doctests** at the rebased base `75b88b83` (+18 r41_1 pins over the upstream-advanced tip; pre-rebase `a541909a` was 2659/1/19 — `r39_7`'s ledger-at-END pin red on `39.6-corr`'s later row, healed by the upstream merge). | done | `phase41 41.1:` |
| 41.2 | **The host-side parity harness (H) — the VMX → `VmExit` decode model + decode-contract parity pins.** `vm.rs` :2050+ grew the `r29_4` shape on the other vendor: the P41-R4 bound written verbatim in the block header (decode-contract parity only — never proves VMX executes, never proves a vmlaunch, never substitutes for the K-Intel column) + **14 `VM_VMX_EXIT_REASON_*` twins** (the 6 `vmx.rs::EXIT_REASON_*` literals source-pinned + the 8 census §4(h) expressible reasons — {0 EXCEPTION_OR_NMI, 1 EXTERNAL_INTERRUPT, 2 TRIPLE_FAULT, 28 CR_ACCESS, 33/34/41 ENTRY_FAILURE_*, 49 EPT_MISCONFIG}) + **`VmxExitRecord`** (`VmExitContext`'s six private fields verbatim + three `Option<u64>` "not decodable on VMX yet" verdict fields for the PG-41-1-8/9 absent encodings `0x4404`/`0x4406`/`0x640a` — `None`, never fabricated) + **total `vmx_exit_reason_to_vmexit`** on `basic_reason`: the §4(h) map verbatim (CPUID/HLT/IO/RDMSR/WRMSR/EPT_VIOLATION → the same variants + field semantics the SVM twins pin; reason 0 splits on the interruption-info word — absent → `Unknown{raw}`; TRIPLE_FAULT → `Shutdown`; EPT_MISCONFIG + entry-failures + every unmapped reason → `Unknown{raw}` carrying the full word — named parity rows, never invented variants). `handle_vmexit` stays the unwired skeleton (DQ-41-5(b)). `r41_2` **17 pins**: twin-drift vs `vmx.rs` literals, totality over the expressible set (basic_reason `0..=0xffff` swept), qualification-layout vectors incl. malformed → `Unknown{raw:qual}`, cross-vendor same-exit-same-variant legs + encode round-trip parity, output-alphabet bound (`VmExit` only — never an unpinned `VCPU_RUN_EXIT_*`), variant reachability (9 VMX / 9 SVM; EptViolation↔Npf the vendor-shaped split), absent-field `None` verdicts, perms/`GMAP_PERM_*+uc()`/second-level-leaf/intercept-surface/VMCB↔VMCS coverage parity, entry-contract pair (frame order + stub symbols), skeleton-unwired + bound-verbatim + census-§5-checklist + ledger/sidecar pins. **Zero new PG rows** — every expressible reason maps to an honest verdict; the absent encodings stay PG-41-1-8/9 as filed. Both `cargo check` gates clean; suite **2690/0/19 + 19 doctests** (+17 pins; floor 2673 → 2690). | done | `phase41 41.2:` |
| 41.3 | **The TCG SVM regression grid (T — the live column).** The surviving 38.2 grid re-run verbatim at `dd29b520`: `run-r38-2-tcg.sh --init-features {pt,ptvblk,ptgpu} --intremap {0,1} --repeat 3 --timeout 300`, private CARGO_TARGET_DIR per cell (34.3) — all six cells `iter{1,2,3}_marker_chains=present_in_order`, `exit_status=0` (124 designed), committed under `kernel/logs/r41-3/` (`*.log` force-added). Marker table in `r41-3/NOTES.md`: ptvblk-ir0 **byte-identical** vs r39-6-corr (0 diffed marker lines ×3 iterations); every other cell **named-drift**, all residuals in already-named classes — PA/HPA allocator layout, the 39.7 Navi33 `gpu_blocked=` token removal (`2b3631bc`), the 39.6 fault2 arc's additive ptvblk markers (`a85bdbbe`), serial-interleave splices (DQ-34-6(i)), settle-poll/cardinality nondeterminism; a line-shape audit confirms no baseline marker kind missing except the removed `gpu_blocked=` token. **Zero regressions.** (b) vmentry-gate family re-run under its 39.4-surviving carriers `run-r30-{1,2,6}-tcg.sh` — all PASS: `[VM] SYS_VCPU_RUN: nrips` / `[VMM] VCPU_RUN refused: nrips` → `SYS_ERR_VM_UNSUPPORTED` verbatim ×3 + the `SYS_VCPU_REGS` door chain on the created-but-refused vcpu; zero `guest exit matrix observed`. (c) The bound recorded verbatim in NOTES.md — DQ-29-1 quoted from `r29-dq/NOTES.md` (TCG `qemu64,+svm,+npt`, never nrip-save, the refusal IS the cell's verdict, no guest executes) + the vendor twin bound (no VMX TCG leg exists — TCG cannot emulate VT-x; asserted structurally). Runner dispositions: r38-2 + r30-{1,2,6} armed verbatim/re-run; run-r39-6-tcg.sh survives as the fault-campaign carrier (39.6-corr-owned, recorded not re-run); run-qemu-linux-kvm.sh KVM-parked untouched; no runner added/retired/edited. `r41_3` **9 pins** (runner armed, carriers armed, refusal mechanism executed + gate order np<nrips<err<intercepts, door surface, both rosters + bound text + no-vmx-tcg + ledger/sidecar). Gates: both `cargo check`s clean; suite **2718/0/19 + 19 doctests** (2709 base + 9; floor 2704); `check-abi-freeze.sh` exit 0. Flags for 41.4/41.5: TCG carries no multi-AP legs (41.4 unchanged); 41.5 byte-level ptvblk equivalence claims must cite r39-6-corr (the fault2-carrying baseline), not r39-4-tcg. | done | `phase41 41.3:` |
| 41.4 | **The silicon column (doc) — the two-vendor run-ready record.** `kernel/logs/r41-k/NOTES.md` authored per DQ-41-4(a) — one file, two named vendor columns: **AMD column** = the r39-k inventory spliced verbatim (diff-verified byte-identical — K-1..K-5 + A-29-1 + §9.5 + F-22-9, the re-pointed set 32-K1..5/33-K1..3/34-K1/35-K1/36-K1/38-K-1 at their 39.8 shapes, the unchanged mechanism legs 38-K-2/36-K2..4/37-K1/2/K-36-1/2/38-K-3/4, 39-K-1..5, the DQ-39-9(a) disposition table + the DQ-29-1 AMD gate + the runner shape + conventions/open-items/carries; 31-K1..6 recorded **closed-as-moot** verbatim — never re-parked per P41-R5) + the authored **I.3B-AMD** leg; **Intel column** = the authored **KI-1..KI-7** — the roadmap's 41.1 legs verbatim (KI-1 bare-payload, KI-2 domain-side `tools/linux-guest` `/init` under VMX, KI-3 EPT identity-DMA + VT-d attach `intremap=1` on a newer QEMU), KI-4 the cross-CPU `vmclear` doorbell + the §9 teardown arm per R0_5 §9.6 `last_cpu` (the §7.4 quarantine verdict named as today's floor), KI-5 the VMX run-gate typed refusal observed (PG-41-1-2's census-named floor), KI-6 the exit-matrix traversal keyed to the 41.2 decode table (the §4(h) map verbatim incl. the `None` verdicts for 0x4404/0x4406/0x640a), KI-7 the I.3B re-attempt's Intel half — every leg carrying **trigger + carrier + verdict family + the provisioning gate verbatim** ("not run — gated on Intel silicon"; nested-VMX KVM or rented bare-metal; DQ-RM-6 owner: the user). **HW columns** — 38-HW-1..4 promoted verbatim into HW-AMD; HWI-1/HWI-2 named for HW-Intel (the roadmap's 41.1 "on hardware" halves). The column roster names every leg + its post-removal kernel prerequisite + its twin disposition: `no vendor twin — <reason>` ×3 (K-3 → PG-41-1-10, K-36-1/K-36-2 → PG-41-1-15 — named **single-vendor**); vendor-neutral mechanism legs ride their named K-Intel carrier; zero silent drops (AMD 42 = 36 active + 6 moot / Intel 7 / HW-AMD 4 / HW-Intel 2). `r41_4` **37 structural pins** (the column banners + roster coverage + the verbatim splices line-probed against r39-k/r38-hw + the moot set verbatim + the quadruple-per-leg sweep + the named twin records + ledger/sidecar); sidecar `r41-4-silicon.cmd.txt`. Suite **2760/0/19 + 19 doctests** (+37 pins; floor 2723 → 2760). `tools/check-abi-freeze.sh` exit 0; `cargo check -p veridian-kernel --target x86_64-unknown-none` clean. | done | `phase41 41.4:` |
| 41.5 | **The published matrix + dispositions + doc tails (doc+H).** `docs/ring0/R0_13_PLATFORM_MATRIX.md` authored per the ABI-FREEZE-1.0.md authored-artifact precedent + DQ-41-6(a): the 41.1 row set verbatim (§4 (a)–(m) = **79 rows** — the census's complete enumeration) × the five evidence-classed columns {TCG-SVM, KVM-AMD, KVM-Intel, HW-AMD, HW-Intel} — **395 cells**, every cell evidenced (log/pin cited) or named `not run — gated on X` verbatim (first-token classification): T 38 / H 10 (all TCG-SVM) / H-verified-contract-parity 15 (all KVM-Intel, each also `not run — gated on Intel silicon`) / gated 267 (**282** incl. the HV cells) / `named —` 63 / `no vendor twin —` 2 → **evidenced 63 cells, TCG-SVM the only evidenced column** (P41-R3); §5 the 18-row PG register carried to column posture; §6 the roadmap's 5×5 grid re-stated (2 T / 23 gated); §7 machine-verified counts; §8 the Tier-row input verbatim; §9 the honesty register (DQ-29-1 cpuinfo bound verbatim, r39-6-corr the ptvblk baseline — the 41.3 flag honored, KI-5's floor, the moot set, zero Tier 1, zero amendments). **Tier rows** written into `HARDWARE_SUPPORT_POLICY.md`'s Phase-41 section *from the matrix only*: no Tier 1 row exists; SVM/NPT mechanism Tier-2 bounded (emulated TCG); VMX/EPT Tier-3 (the H placeholder is contract parity only, P41-R4); emulated VT-d Tier-2 bounded; AMD-Vi Tier-3 (F-15 stands); MSI Tier-2 bounded (emulated); SMP/multi-AP Tier-3 (I.3B HOLD); x2APIC Tier-3 unchanged — every silicon cell gated-named. **Doc tails**: `HYPERVISOR_STATE.md` Phase-41 status note (the pre-removal parity rows re-stated honestly per column; the Phase-39 removal mechanics unchanged) + `IOMMU_STATE.md` Atualização da Phase 41 (the :105–107 host-gated opens column-named verbatim — vmlaunch/vmrun=KI-1/6+K-2, INVEPT=PG-41-1-11 absent, cross-CPU vmclear=KI-4, multi-AP=I.3B-AMD/KI-7). **DQ-41-3 discharged verbatim (a)**: m-38-2 carried verbatim with the boundary recorded — mint side `space.rs` (`dma_scope().is_some() && dma_covered`, ~:2909, 39.6-corr's file) vs corroborate side `ddenv.rs`:351–355/`inventory.rs`:267–271 (`has_dma_scope`-only); the corroborate fix needs the coverage verdict on a frozen DDENV-v2 record — amendment-class; neither direction lane-clean → re-offered to the next lane touching either side (the F-40-1-5 corrective — **41.6-owned per P42-R4(b), resolved at `0131c321`** — or a 42.x row). **Carries sweep**: all 19 open rows re-dispositioned `(Re-dispositioned at 41.5 — …)` verbatim + 3 rows appended — F-40-1-5 → owner **41.6**; the 41.3 flag → **landed** (§9); the 41.4 flags → **landed** (matrix cells/§9). `r41_5` **18 structural pins** (doc presence/header exit-verbatim/cell grammar/count recount/T-only-TCG/column gate texts verbatim/PG-register/5×5 grid/nvt records/honesty register/Tier-row discipline/no-Tier-1/both tails/carries-all-marked/F-40-1-5 owner/DQ-41-3 verbatim/ledger+sidecar); sidecar `r41-5-matrix.cmd.txt`. Zero ABI surface authored — `tools/check-abi-freeze.sh` exit 0; both `cargo check` gates clean. Suite **2802/0/19 + 19 doctests** (+18 pins; floor 2776 → 2802; base 2784 incl. wfix-1's `r40_wfix` via `d80b6d10`). | done | `phase41 41.5:` |
| 41-inv | **The RING0_COMPONENT_INVENTORY sweep (doc-only).** Every numeric/mechanical cite in `docs/ring0/RING0_COMPONENT_INVENTORY.md` re-derived against the checkout under the project's declared lexical recount (`unsafe fn` + `unsafe {` per UNSAFE_INVENTORY:63; `asm!` via `grep -c 'asm!'`); per-cite command+value in `kernel/logs/solo-integration/r41-inv-sweep.cmd.txt`. Stale fixed with provenance: svm.rs/vmx.rs 1604/1611→1602/1608 (39-rev-corr `be0b2ed4` removed 2 dead MTRR consts per backend; the 1611 figure had read 1610 at its own commit); the baseline-era Unsafe column (approximate hand-counts — TLB 5, Cap 2, IPC 0, IOMMU 8, &c.) recounted to 27/62/35/18/9/47/10/11/12/6/41/17 under the stated method; Device-ownership 'ausente'→`platform/ownership.rs` + tests 'nenhum'→host (the Phase-24.1 machinery + `SYS_DEVICE_CLAIM` + host-model tests exist; class D/gate n/a/unsafe 0/next-gate stand); the malformed HPET-F.0E row (spliced across two source lines in `97028fb8`) rejoined; the ACTIVE_VSPACES cite re-anchored :27-37→:52-61 (`MAX_TRACKED_CPUS`=8 `mm/tlb_targets.rs:4`). Kept verbatim: 39.4 unsafe/asm figures 82/17 + 53→40/7→6, guest_control absence + its 84 tests + the 5 removed features, CORE_QUEUE_COUNT=4 / Q8, era counts (28/29/44/14), 'alto'/'1 store pair'/'2+', every feature gate in Cargo.toml, Navi33-in-`tools/navi33_candidates.py`. Recorded-not-fixed: platform/virtio/component/object/dma_domain/vm.rs rows absent from the census (adding rows would restructure); README:32's stale main.rs:297/svm.rs:1523 cites (outside lane file set). Gates: both `cargo check`s clean, `tools/check-abi-freeze.sh` exit 0; host suite **2802/4/19 + 19 doctests** — the 4 fails are exactly the `ledger_row_and_sidecar` pins of `r41_2`/`r41_3`/`r41_4`/`r41_5` flagging this new tail row (`unexpected ledger row after 41.X's: 41-inv` — their `matches!` whitelists predate this lane); the `8e48e997` re-aim convention would add `41-inv` to the four allowed sets, which sits outside this lane's file set — flagged for the architect. | done | `phase41 inv-sweep:` |
| 41.6 | **Dispositions + hygiene (H+doc).** **Minors dispositioned** — every minor finding 41.1–41.5 surfaced carries an explicit verdict (the sidecar's `dispositions_table`, 22 rows, all-marked): 41.1's flags → absorbed at 41.2/41.5 (PG-41-1-1 → the decode model `a6c90367`; PG-41-1-4 → the refusal cells, staged state never counted; PG-41-1-12 + the provisioned-uncalled set + the EFER.SVME gap → the matrix's named divergences; the r29_4 overlap → record-only); 41.2's flags → absorbed at 41.5 or owned (the dead-code decode + the absent-encoding rows PG-41-1-8/9 → KI-6's authored carrier; reason-0 → named `Unknown{raw}` verdict; the shared-9-variant reachability + the producerless door-fold set → recorded verbatim never-counted; the K-Intel gate → carried verbatim); 41.3's → record-only (zero regressions; no multi-AP legs) + the ptvblk-baseline flag → landed at 41.5 §9; 41.4's three flags → landed at 41.5; 41.5's → F-40-1-5's owner (carry — `41-corr` named), m-38-2's re-offer (carry — `41-corr` or a 42.x row), the matrix→42.1 input (owned — DQ-42-5(a)), the silicon gates + the Tier-1 bound (carried verbatim — DQ-RM-6 user-owned). **In-flight rows recorded verbatim** (branch state, never pre-staged): **G11** — in flight at branch cut (`assistant/`, `shared/src/assist_contract.rs`, `conformance/assist/`, `shell/`, `user/ask`, `tools/run-g*.sh`); **merged upstream during this lane** at `0097cdd7` (client-executed tool-use v1 — `[[tool:]]` convention, shared tool_loop client, shell tool/toolrep verbs, user/ask six legs, conf 40, g11_tooluse pins, run-g11-tcg.sh; + the evidence/ledger commit `b83572ce`); **inv-sweep** — in flight at branch cut (`docs/ring0/RING0_COMPONENT_INVENTORY.md` re-derivation); **merged upstream during this lane** at `f7974055` (`ef2566d2` — every numeric cite re-derived under the declared lexical recount; its own `41-inv` row lands above); **wfix-1** merged `d80b6d10` (F-40-3-1/3 closed wrapper-only, zero §13 — incl. its disclosed G11-scoped compat-`;` flag: mechanical `{ print(...); }`/`};` wraps only — assistant ×2, console ×1, vmm_smoke ×52, tcg_driver ×1, e1000_claim_stub ×1, user/ask + user/fetch ×1 each; compile-contract only, no G11 logic); **39.6-corr** merged `0fb6ee84` (the plan's named in-flight row — final state: FINDING-39-6-1/2's corrective landed — attach-door lifecycle gate + quiesce-door `post_containment_confirmed` seeding); U12 `f931022b`/`9927ce27` + G-corr-2 `75b88b83` merged earlier this phase; p42-plan merged `536a7720` + ratified `0131c321`. **F-40-1-5 owner record**: P42-R4(b)'s assignment discharged verbatim — the corrective row id is **`41-corr`**, recorded in the carries table as `41-corr (scheduled — post-freeze §8-gated fix; subject: entry.window clear on UNMAP)`; the fix does NOT land in this lane (naming, not fixing — the §8 amendment gate owns the change; `virtio/handoff.rs`/`iommu/mod.rs` sit outside every 41.x lane set). **Ledger completeness sweep** (machine-checked — every `| 41.` row + its status + its commit): 41-plan done (`d50067a3`/`a541909a`) | 41.1 done (`135c4544`+`2914335a`, merged `a49a1bd7`) | 41.2 done (`a6c90367`, merged `216e3298`) | 41.3 done (`0bed47bd`, merged `cf70cc10`) | 41.4 done (`0a7132ba`, merged `a5b10088`) | 41.5 done (`291c80ad`, merged `88dd6017`) | 41-inv done (`ef2566d2`, merged `f7974055`) | 41.6 this row | 41-rev pending — carry-named (the P41-R8 exit gate; architect-scheduled, never a lane row). **Carries sweep**: all 21 rows re-dispositioned `(Re-dispositioned at 41.6 — …)` verbatim — the matrix-consumed sets stay parked content, the silicon/K carries stay DQ-RM-6 user-owned (the Intel gate, I.3B, the VMX-run-arm + R0_5 §9 set, s5.1-ir/MSI/F-15, A-30-1's unmet trigger), vbridge rides to the first K-capable phase, the G8 flags stay Track-G-owned (G11's live scope — now landed at `0097cdd7`), the reserved set + freeze artifacts + the 39.2 HOLD stay verbatim, FINDING-39-6-1/2 recorded landed at `0fb6ee84`, the in-flight row updated. `r41_6` **structural pins**: the dispositions table all-marked, the carries sweep all-marked, the in-flight quotes verbatim, F-40-1-5's owner named (`41-corr`), ledger completeness asserted + this row at END, the sidecar present. Sidecar `kernel/logs/solo-integration/r41-6-hygiene.cmd.txt`. Zero ABI surface authored — `tools/check-abi-freeze.sh` exit 0; `cargo check -p veridian-kernel --target x86_64-unknown-none` + the workspace feature check clean. Suite **2821/0/19 + 19 doctests** (+11 `r41_6` pins; floor 2802). Flags for 41-rev in the sidecar verbatim: `41-corr` naming discharges P42-R4(b) — the fix stays §8-gated; m-38-2's re-offer resolves at `41-corr`/42.x; G11 + inv-sweep landed upstream mid-lane (`0097cdd7`/`f7974055`) — recorded final-state verbatim; R0.13's verdict (CLOSED vs carried-into-42.1) is the architect's call per DQ-41-8. | done | `phase41 41.6:` |
| 41-corr | **The F-40-1-5 `entry.window` corrective (code + TCG evidence).** The freeze §10 known-divergence closed: `SYS_VIRTIO_DMA_UNMAP`'s success path retires the recorded window via `VirtioDeviceEntry::clear_window_on_unmap(iova, len)` (handoff.rs — exact-match on `(iova,len)`, mirroring `unmap_iova`'s `domain.mappings` removal; disjoint/partial records stay — clearing a live record would manufacture the inverse bug), invoked inside the arm's existing `VIRTIO_DEVICES` hold after `unmap_domain_iova` + `flush_iotlb_domain` succeed; every failure arm (`return u64::MAX` ×5 incl. `None =>` domain-less) returns before the clear — a failed unmap keeps the window live, and the record with it. R0_8 lifecycle: the registering authority's record completing on unmap-success, not an authority grab; the wire unchanged — the row already reads "unmaps + flushes", the residual was never licensed. `r41_corr` **10 pins**: arm source-probes (unmap→flush→clear order, every failure return precedes the clear, `table[idx].as_mut()` same-hold), exercised claim→unmap→re-claim arc (re-claim reads the fresh window, never the stale one) + the pre-fix defect shape demonstrated, exact-match/disjoint/partial pins, lifecycle gates (inactive refuses record; empty-record clear is a no-op), manifest surface verbatim (`arm`/`cfg-block`/`tail SYS_VIRTIO_DMA_UNMAP` + row-46 text) + freeze §10 needles intact, TCG bound machine-checked (zero in-tree `virtio_dma_unmap` callers — libveridian wrapper only; virtio-blk teardown delegates unmap+IOTLB to the broker revoke: **TCG leg = named carry**, never fabricated), ledger+sidecar. Whitelist re-anchors per the `e5206a64` precedent: `"41-corr"` added to r41_2/3/4/5 tail sets. **Amendment: none** — the manifest derives from arm membership/cfg/tail, not bodies; `check-abi-freeze.sh` exit 0; §10 clause left verbatim (the finding's record — closing it is the schedule executing, not an edit). Gates: suite **2831/0/19 + 19 doctests** (+10 pins); both `cargo check`s clean; ptvblk non-reg `run-r38-2-tcg.sh --init-features ptvblk` one iteration PASS. | done | `phase41 41-corr:` |
| 41-rev | **The internal adversarial + fidelity review (review — the exit gate).** `REVIEW-INTERNAL-PHASE41-2026-09-22.md` authored: **Verdict: SOUND — 0c/0M/1m/3n.** All nine P41-R8 axes re-derived — every claim verified, zero fabricated evidence found; two ledger prose counts drifted from the code (m-41rev-1). **Census:** the 61-point figure reruns verbatim under its declared convention (55 vm.rs + 3 arch/mod.rs + 1 main.rs + 2 smp.rs dead_code); every cfg decision point sits inside a cited verdict row — row coverage complete (n-41rev-1: the composite understates `hypervisor/{mod,backend}.rs`'s 12 real cfg attrs inside cited rows — precision nit). **Decode:** total over the 14 expressible reasons + the reason-0 split + the `Unknown{raw}` arm; the P41-R4 bound verbatim at `vm.rs:2060–2062`; the three `Option<u64>` absent encodings `None`-never-fabricated. **TCG:** ptvblk-ir0 byte-identical vs r39-6-corr reproduced (223 marker lines × 3 iters, 0 diffs); every drift line in a named class; commands match claims. **Silicon:** ≥25 AMD legs byte-identical vs r39-k incl. the closed-moot set + the DQ-39-9(a) table; all KI/HWI legs gated-named verbatim; roster name-diff empty; no-vendor-twin records correct. **Matrix:** §7 machine-recomputed exactly (79 rows / 395 cells / T38 / H10 / HV15 / gated 267+15 / named 63 / nvt 2); ≥30 cites resolve; no flattening (79=79); Tier rows never stronger than the matrix — zero Tier 1. **41-corr:** exact-match `(iova,len)` retirement, same-hold UNMAP-success ordering, 5 in-hold failure arms precede the clear, `None`-domain fail-closed, manifest byte-identical, zero in-tree consumers (n-41rev-2: the ledger's `×5 incl. None` arm-count phrasing + a pre-existing dead `!entry.active` recheck — wording nit). **Carries:** 21 rows all re-dispositioned, nothing laundered; F-40-1-5's chain `0131c321`→41.6→`41-corr`→`1b71a17d` resolves; m-38-2 stays honestly open (n-41rev-3: "re-offer resolved to the named row" resolved the name, not the disposition — the carry records it verbatim re-offered, "or a 42.x row" stands); r41-inv derivations rerun ×10 identical. **Ledger/sidecars:** every row done+commit, all 8 sidecars present, suite 2636→2831 consistent in-chain (+17 r_g_rev3 via `0e171df2` between 41.6's run and now — cross-lane, recorded in the G ledger), doc tails' needles present, no fmt damage, no unauthorized `docs/ring0` text (m-41rev-1: `r41_1` "16 pins" + `r41_5` "20 pins" are stale — the code carries 18 tests each; the `+18 pins`/`135c4544`/`291c80ad` records agree — stale-prose drift, behavior unaffected). **Evasion:** no flattening, commands match, pins assert evidence not prose, SVM decode complete, `handle_vmexit` unwired verified. `r41_rev` **5 structural pins** (report/verdict/findings, row-at-END, row completeness, sidecar fields, tally consistency). Corrective-row recommendations: none — SOUND; a prose-precision hygiene row discharges all four (stale pin counts ×2, census composite declaration, 41-corr arm phrasing, m-38-2 "resolved"-to-name) if the architect wants them discharged. Sidecar `kernel/logs/solo-integration/r41-rev.cmd.txt`. Gates: suite **2853/0/19 + 19 doctests** (2848 base incl. `r_g_rev3` ×17 via `0e171df2` + 5 `r41_rev` pins — ≥2848 met); both `cargo check`s clean; `check-abi-freeze.sh` exit 0. | done | `phase41 41-rev:` |
| 41-ev | **The TCG unmap→re-claim consumer leg (evidence) — discharges TWO named bounds.** 41-corr's "zero in-tree `SYS_VIRTIO_DMA_UNMAP` consumers" (its census's `tcg_bound` — libveridian wrapper uncalled, virtio-blk delegates to the broker revoke) and 39.2-corr's "the retention release has no in-tree TCG visibility" both retire: `vmm_smoke/src/pt_leg.rs` gains `vblk_ev_unmap_reclaim` — the first in-tree consumer — issued inside `vblk_live` between the live map and the queue arm so the binding's downstream posture is unchanged. The arc verbatim: `virtio_dma_unmap(handle, PT_LIVE_VADDR, PT_LIVE_LEN)` → `Ok` (the SLPT record retires + the frame retention releases `removed.hpa.0/.len` + `clear_window_on_unmap` fires — all inside the arm's single `VIRTIO_DEVICES` hold) → `virtio_dma_map` re-claim of the same range → `Ok` (the `get_or_insert` admits the fresh record — the retire ran live, not host-pinned); edge legs record the kernel's actual answers, never fabricated — never-mapped valid IOVA `0x40021000` → `Ok` (`domain.mappings` exact-match removal finds no record — idempotent, NOT a refusal) and `len=0` → the typed `AddressOverflow` refusal. Marker lines `pt vblk ev unmap|remap|unmap-stale|unmap-zero` grep-ordered inside `kernel/logs/r41-ev/ptvblk-ir1/` ×3 iterations (`exit_status=0`). **Obstruction recorded verbatim + narrowest honest remedy**: the leg's ~656B .text grew the ELF 53→54 PT_LOAD pages — `stage_demand` 59 > the exact-fit `stage_span 832..890` (58) → `[loader] staging demand 59 exceeds declared span 832..890; denied`; the band is wedged (assistant stage tail `limit:832` below, console objects 890/891 above), the U.8-vacated 944..999 holds only 55 → `stage_span` relocated to the root map's free top `3888..3947` per the U.8-relocation precedent (whoever grows an ELF's demand re-declares its span); audit re-aims: `stage_span:SlotSpan{base:3888,limit:3947,}` needles (r26_2/r26_8/r29_5/r36_2), band tuples (r26_2/r26_8/r27_3/r28_1/r29_5/fx_provision), the r29_5 `stage_base` model list + comments. `r41_ev` **8 structural pins** (wrapper at :535, consumer-leg source shape + census re-aim 3, UNMAP-success ordering anchor — release inside the same hold as `clear_window_on_unmap`, all-iteration marker chains + `exit_status=0`, `stage_span` relocation probe, both carry dispositions verbatim, ledger row at END + sidecar fields); r41_corr's bound pin re-aimed 0→3 sites ("discharged at 41-ev"); six ledger-tail whitelists re-anchored per the `e5206a64` convention. Sidecar `kernel/logs/solo-integration/r41-ev.cmd.txt`. Zero ABI surface authored — `tools/check-abi-freeze.sh` exit 0; both `cargo check`s clean; suite **2912/0/19 + 19 doctests** (2888 at commit + 42.2's `r42_2` + 42.4's `r42_4` merged upstream mid-lane at `e0173081`/`bb45b734`). | done | `phase41 41-ev:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase41: PLAN-PHASE41 draft` |
| ARCHITECT (rulings P41-R1..R8, DQ-41-1..9 dispositions) | **SIGNED — R0.13 CLOSED-with-named-carry** (2026-09-22): 41-rev SOUND (0c/0M/1m/3n, merged `b786377`); m-41rev-1's two stale pin-count cells corrected (`r41_1`/`r41_5` → 18 each); n-41rev-{1,2,3} recorded verbatim (census composite declaration, arm phrasing, m-38-2 honestly open — carried to a 42.x row). The phase delivers the published matrix — `R0_13_PLATFORM_MATRIX.md` 79×5 = 395 cells, 63 evidenced (TCG-SVM only), 282 gated-named, zero Tier 1 — plus the decode model, the live TCG column, the silicon record, and 41-corr's frozen-surface fix. **The carry:** the four silicon columns (KVM-AMD/Intel, HW-AMD/Intel) stay `not run — gated on silicon` — user-owned logistics (DQ-RM-6 verbatim), never a defect; the gate audit 42.1 reads this verdict's form, not a claimed parity (DQ-41-8). |
| RE-REVIEWER | 41-rev `e7d80b04` → merged `b786377` — **SOUND** (0c/0M/1m/3n) |
