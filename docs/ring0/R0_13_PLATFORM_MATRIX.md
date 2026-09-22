# VeridianOS — R0.13 multi-platform matrix

**Status:** PUBLISHED — Phase 41.5 (lane `p41/5-matrix`).

**Authority:** `PLAN-PHASE41.md` row 41.5 verbatim + rulings P41-R1..R8; venue per DQ-41-6(a) (the ABI-FREEZE-1.0.md authored-artifact precedent).

**Basis:** the 41.1 machine census `docs/audits/AUDIT-BRIEF-PHASE41-41.1.md` (the row set); the 41.2 decode contract `kernel/src/vm.rs` (`VM_VMX_EXIT_REASON_*` twins + `VmxExitRecord` + total `vmx_exit_reason_to_vmexit`) pinned by `r41_2`; the 41.3 live column `kernel/logs/r41-3/`; the 41.4 silicon record `kernel/logs/r41-k/NOTES.md`.

**The roadmap's exit, quoted verbatim:** *"matrix published; every cell either evidenced or named 'not run — gated on X'. No Tier 1 claim without both vendors on HW."* — the exit permits the one-live-column matrix the tree's reality produces; it forbids claiming past it.

## 1. What this matrix is

- A **mechanism-fidelity** record, never a parity claim (P41-R2): the phase authored zero ABI surface and zero amendments; the freeze guard's diff stayed silent (`tools/check-abi-freeze.sh` exit 0).
- **Class honesty per column** (P41-R3): a cell never promotes by adjacency, a parked leg never reads as evidence, and the Intel column's H placeholder never claims the column.
- **The H placeholder's bound, verbatim** (P41-R4): *decode-contract parity only — the model never proves VMX executes, never proves a vmlaunch, never substitutes for the K-Intel column.*
- **R0.13's own verdict is not this document's.** Per DQ-41-8(a) the roadmap row's disposition (CLOSED vs carried-into-42.1) is the architect's call at sign-off; this artifact publishes the matrix and names its gates, nothing more.

## 2. The column set — evidence classes + gates verbatim

| Column | Class | Posture | Source of record | Cell gate (verbatim) |
| --- | --- | --- | --- | --- |
| **TCG-SVM** | T (emulated) | **the one live column** — QEMU 6.2.0 TCG `-accel tcg -cpu qemu64,+svm,+npt` | `kernel/logs/r41-3/` + the host-pin series | cells cite logs/pins; guest-executing subjects read `not run — gated on nrip-save` (DQ-29-1's bound, §9) |
| **KVM-AMD** | K (nested-KVM box) | parked run-ready | `kernel/logs/r41-k/NOTES.md` — AMD column (42 legs: 36 active + 6 closed-as-moot) | `not run — gated on the K-AMD box` (the DQ-29-1 cpuinfo block; owner: the user, DQ-RM-6) |
| **KVM-Intel** | K-Intel | parked run-ready + the H placeholder | `kernel/logs/r41-k/NOTES.md` — Intel column (KI-1..KI-7) | `not run — gated on Intel silicon` (nested-VMX KVM or rented bare-metal; DQ-RM-6 owner: the user) — where the 41.2 decode contract covers the subject the cell prefixes `H-verified contract parity (r41_2)` per DQ-41-2(a) |
| **HW-AMD** | HW (bare metal) | parked run-ready | `kernel/logs/r41-k/NOTES.md` — HW-AMD column (38-HW-1..4; P38-R6 flag front and center) | `not run — gated on the RX-7600 campaign box` (P38-R6 provisioning; owner: the user) |
| **HW-Intel** | HW (bare metal) | named | `kernel/logs/r41-k/NOTES.md` — HW-Intel column (HWI-1/HWI-2) | `not run — gated on Intel silicon` (rented bare-metal; DQ-RM-6 owner: the user) |

## 3. Cell grammar

- **`T — <log>`** — executed under TCG; the log lives committed under `kernel/logs/r41-3/` (grid cells `pt|ptvblk|ptgpu-ir{0,1}`, vmentry cells `vmentry-r30-{1,2,6}`).
- **`H — <pin>`** — a host-executed structural/contract pin of the `r01a-host` suite (`r41_1`, `r41_2`, `r29_4`, `r38_*`, …) or an executed door surface the host suite drives.
- **`not run — gated on <gate>`** — the verbatim gate; no promotion by adjacency (P41-R3).
- **`no vendor twin — <reason>`** — P41-R5's verbatim single-vendor verdict.
- **`named — <verdict>`** — rows with no runnable subject on that column (dead surfaces, absent fields, vendor-structural classes): the cell carries the named verdict plus its asserting pin; it never reads as a run.

## 4. The mechanism-fidelity matrix — the 41.1 row set × the five columns

Rows are the census's own (`AUDIT-BRIEF-PHASE41-41.1.md` §4 (a)–(m)) — every `cfg`-split or vendor-specific decision point, cited file:line.

### (a) Backend selection + cfg twins

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Feature lattice (`kernel/Cargo.toml:96–99`) | `T — every r41-3 cell boots the svm lattice`; `H — r41_1::cfg_twin_state_enums_are_three_variant` | `not run — gated on the K-AMD box; every AMD leg rides the lattice's svm half` | `not run — gated on Intel silicon; every KI leg rides the vmx half` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `VmmBackend` (`vm.rs:74`) | `T — vm_create OK backend=SVM on every grid cell` | `not run — gated on the K-AMD box; K-1 expects backend=Svm on real flags` | `not run — gated on Intel silicon; KI-1 expects backend=Vmx` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `VmBackendState` (`vm.rs:288–306` → PG-4/14) | `H — r41_1::cfg_twin_state_enums_are_three_variant`; `T — Svm{caps,next_asid,maps} allocated at every vm create` | `not run — gated on the K-AMD box; K-2/K-4 exercise maps+asid live` | `not run — gated on Intel silicon; KI-1 — the Vmx{caps} arm is the only provision (PG-41-1-4)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `VcpuBackendState` (`vm.rs:312–331` → PG-3) | `H — r41_1`; `T — Svm{vmcb,asid,frame} triple authored at every vcpu create (vmentry legs)` | `not run — gated on the K-AMD box; K-2/K-4` | `not run — gated on Intel silicon; KI-1 — VMX keeps the vmcs pointer only (PG-41-1-3)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `GmemBackendState` (`vm.rs:337–344`) | `T — the Svm{npt} arm drives every gmem door in the grid` | `not run — gated on the K-AMD box; K-5/38-K-4` | `not run — gated on Intel silicon; KI-3's EPT arm` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `probe_backend` (`vm.rs:1659–1758`) | `T — the [SVM] CPUID 0x8000000A decoded banner every boot` | `not run — gated on the K-AMD box; every K leg's preamble` | `not run — gated on Intel silicon; the vmx probe block verbatim in r41-k` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `provision_vm_state` (`vm.rs:1765–1798` → PG-4) | `T — SvmInterceptBitmaps alloc + next_asid=1 at every vm create` | `not run — gated on the K-AMD box; K-1` | `not run — gated on Intel silicon; KI-1` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `provision_gmem_state` (`vm.rs:1801–1827`) | `T — Npt::new per gmem (the derive door exercised every cell)` | `not run — gated on the K-AMD box; K-5` | `not run — gated on Intel silicon; KI-3 — Ept::new(caps) gates ept/4-level/WB` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| `provision_vcpu_state` (`vm.rs:1830–1872` → PG-3) | `T — ASID alloc + VmcbPage::new_zeroed + real-mode guest authoring at every vcpu create` | `not run — gated on the K-AMD box; K-2/K-4` | `not run — gated on Intel silicon; KI-1/KI-4 — Vmcs::new only; no guest-state authoring exists (PG-41-1-3)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Boot dispatch (`hypervisor/mod.rs:12–96`, `cpu.rs:2–47`, `main.rs:1369`) | `T — probe_auto ran at every grid boot under #[cfg(hypervisor)]` | `not run — gated on the K-AMD box` | `not run — gated on Intel silicon; the probe_vmx_backend arm` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Legacy trait surface (`hypervisor/backend.rs:79–156`) | `named — dead-but-kept contract surface (r41_1): the 7-variant GuestExit has no consumer` | `named — dead-but-kept; no leg subject` | `named — dead-but-kept; no leg subject` | `named — no leg subject` | `named — no leg subject` |

### (b) Probes

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| CPUID support bit (`svm.rs:1176` / `vmx.rs:838`) | `T — the svm leaf decode ran each boot (asid_count=16, nrips=false verbatim)` | `not run — gated on the K-AMD box; K-1's preamble re-reads the leaf on silicon` | `not run — gated on Intel silicon; KI-1 — the VMX_BASIC/EPT_VPID probe (VPID bits read, never captured — PG-41-1-14)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Firmware lock gate (`svm.rs:1246` `validate_vm_cr` / `vmx.rs:940` `check_vmx_feature_control`) | `T — the VM_CR check passed at every probe` | `not run — gated on the K-AMD box` | `not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Deferred re-validate (`validate_vm_cr` inside `ensure_bsp_host_svm`) | `not run — gated on nrip-save (the refusal fires before the re-validate site — DQ-29-1); the site is pinned H — r41_1::probes_exist_and_vmx_enable_chain_is_uncalled` | `not run — gated on the K-AMD box` | `not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (c) Enable paths

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Enable sequence (EFER.SVME + HSAVE — `ensure_bsp_host_svm` `svm.rs:1320+` / VMXON chain `vmx.rs:960–1309`) | `not run — gated on nrip-save (TCG never reaches the enable site — the refusal fires first, gate order np<nrips pinned r41_3)` | `not run — gated on the K-AMD box; K-1's live vmrun reaches it` | `not run — gated on Intel silicon; KI-1 — the VMXON lifecycle chain` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Disable sequence (no `EFER.SVME` restore — single write site, set-only; `vmxoff_bsp` + `restore_bsp_controls_locked` provisioned-uncalled) | `named — the gap is structural (r41_1::teardown_asymmetry); TCG never reaches an enable to disable` | `not run — gated on the K-AMD box; the no-restore observation is recorded on silicon` | `not run — gated on Intel silicon; KI-4's teardown half` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (d) State objects — VMCB ↔ VMCS coverage

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| guest rip/rsp/rflags (`vmcb.rs` save area ↔ `VMCS_GUEST_*`) | `T — real-mode guest-state authored at every vcpu create (the VmcbPage write path)` | `not run — gated on the K-AMD box; K-2's exit matrix reads them live` | `not run — gated on Intel silicon; KI-6 — no guest-state authoring exists (PG-41-1-3)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| guest cr0/cr3/cr4 | `T — authored at vcpu create` | `not run — gated on the K-AMD box; K-2` | `not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| guest efer | `T — authored at vcpu create` | `not run — gated on the K-AMD box; K-2` | `not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| guest PAT | `T — authored at vcpu create` | `not run — gated on the K-AMD box; K-2` | `not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| guest dr6 | `named — field exists in the zeroed save area (r41_1); no authored write today` | `not run — gated on the K-AMD box` | `named — no VMCS DR6 field exists (vendor-structural; the census's named divergence)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| guest cr2 | `named — field exists in the zeroed save area (r41_1); no authored write today` | `not run — gated on the K-AMD box` | `named — no VMCS CR2 field exists (vendor-structural)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| guest CPL | `T — authored via the real-mode segment state at vcpu create` | `not run — gated on the K-AMD box` | `named — no direct CPL field (VMCS guest-selector attributes carry it; vendor-structural)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| intercepts (generic) | `T — the SvmInterceptBitmaps allocated at provision + door-armed (intercept_msr/io_range — vmentry-r30-1 'intercepts armed'); the MISC1/2 VMCB writes are entry-side → not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-1 arms the live intercept set` | `not run — gated on Intel silicon; KI-1 — the provisioned control surface` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| MISC1 intercepts (`VMCB_CONTROL_INTERCEPT_MISC1 :67` — `set_intercepts_basic :896`) | `not run — gated on nrip-save (the write is entry-side, vm.rs:2389 — refused before it)` | `not run — gated on the K-AMD box` | `not run — gated on Intel silicon; the CPU_BASED_* write path uncalled (PG-41-1-17)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| MISC2 intercepts — INTR/NMI (`:68` — `set_intr_intercepts :948`) | `H — r41_1::interrupt_window_is_svm_shaped; the write path is entry-gated → not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-3 (single-vendor arm)` | `no vendor twin — PG-41-1-10: no VMX external-interrupt exiting is armed` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| I/O bitmap base (`VMCB_CONTROL_IOPM_BASE_PA :69`) | `T — IOPM allocated at provision + door-armed (intercept_io_range — vmentry-r30-1 'io=0xe9/1b-out'); the VMCB base write is entry-side → not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — no VMCS_CTRL_IO_BITMAP_* field exists; UNCOND_IO only (PG-41-1-4)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| MSR bitmap base (`VMCB_CONTROL_MSRPM_BASE_PA :70`) | `T — MSRPM allocated at provision + door-armed (intercept_msr — vmentry-r30-1 'msr=0xc0010114/rw'); the VMCB base write is entry-side → not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — no VMCS_CTRL_MSR_BITMAP field exists (PG-41-1-4)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| TSC offset (`VMCB_CONTROL_TSC_OFFSET :71`) | `named — field exists, written 0 at entry (the write is entry-side → gated on nrip-save); parity of absence — no feature armed on either side (r41_1)` | `not run — gated on the K-AMD box` | `named — no VMCS_CTRL_TSC_OFFSET const exists (absent field, parity of absence)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| ASID (`VMCB_CONTROL_ASID :72`) | `T — allocated per-vcpu from the caps.asid_count pool at every create` | `not run — gated on the K-AMD box` | `named — no VPID anywhere: no VMCS_CTRL_VPID encoding, no cap field (PG-41-1-14)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| TLB flush control (`VMCB_CONTROL_TLB_CONTROL :73`) | `not run — gated on nrip-save (the 0x3 write is entry-side :2130 — refused before it); the field/cap pinned r41_1` | `not run — gated on the K-AMD box` | `named — no INVEPT instruction, no VMCS flush field (PG-41-1-11)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Interrupt injection (`VMCB_CONTROL_INT_CTL :74` V_IRQ bit8 + `set_int_vector`) | `T — the inject door's live V_IRQ+vector write exercised (vmentry-r30-6: vm_inject_interrupt accepted vector=0x40)` | `not run — gated on the K-AMD box` | `not run — gated on Intel silicon; the VM_ENTRY_INTR_INFO field written 0 in the provisioned controls; the staged_inject half has no consumer (PG-41-1-5)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Exit report (`EXITCODE/EXITINFO1/2/EXITINTINFO :75–78`) | `not run — gated on nrip-save (exit fields are hw-filled post-exit — never reached)` | `not run — gated on the K-AMD box; K-2's exit matrix reads them live` | `H-verified contract parity (r41_2 — the five read encodings pin the record's sources) — not run — gated on Intel silicon; KI-6; the absent RO encodings 0x4404/0x640a stay PG-41-1-8/9` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| VMCB clean bits (`VMCB_CONTROL_CLEAN_BITS :81`) | `T — the VMCB_CLEAN cap probed each boot (the write site is entry-side → the bit itself is gated on nrip-save)` | `not run — gated on the K-AMD box` | `named — no analog (Intel caches implicitly); vendor-structural` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Next-rip (`VMCB_CONTROL_NRIP :82`) | `not run — gated on nrip-save (write-on-entry; hw fills post-exit)` | `not run — gated on the K-AMD box` | `named — VMCS_RO_VM_EXIT_INSTRUCTION_LEN + advance_guest_rip arithmetic; vendor-structural (NRIP vs len)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| NP root (`VMCB_CONTROL_NP_ENABLE :79` + `N_CR3 :80`) | `T — the Npt machinery runs every map door in the grid (Npt::new at provision + map/leaf/translate live); the NP_ENABLE+N_CR3 VMCB write is entry-side → not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-5` | `not run — gated on Intel silicon; KI-3 — SECONDARY_ENABLE_EPT + VMCS_CTRL_EPT_POINTER` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Link pointer (`VMCS_GUEST_VMCS_LINK_POINTER :180`) | `named — VMCB has none (single-vendor field)` | `named — single-vendor field; no AMD analog exists` | `named — defined, never written (parked VMCS state)` | `named — no leg subject` | `named — no leg subject` |

### (e) Entry contracts

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Entry stub (`svm_vmrun_stub svm.rs:1359` / `vmlaunch_entry vmx.rs:1231`) | `not run — gated on nrip-save (the stub is the run arm's body)` | `not run — gated on the K-AMD box; K-2's live vmrun` | `not run — gated on Intel silicon; KI-1's vmlaunch half — the stub pinned H — r41_2::entry_contract_pair_pinned` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Exit stub (the post-vmrun tail / `vmexit_stub vmx.rs:1163`) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-2` | `not run — gated on Intel silicon; KI-6 — pinned H — r41_2::entry_contract_pair_pinned` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Exit frame (`SvmExitFrame svm.rs:242` / `VmExitFrame vmx.rs:374`) | `H — r41_2::entry_contract_pair_pinned (r15-first identical layout asserted)` | `not run — gated on the K-AMD box; K-2` | `H-verified contract parity (r41_2) — not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Exit action (folded decode→`VmExit` / `VmExitAction{Resume,Stop}` + `handle_vmexit :1151`) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-2` | `named — handle_vmexit prints + always Stop (the unwired skeleton, PG-41-1-1); the decode model exists H — r41_2 — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Host-rip handoff (stub label / `VMCS_HOST_RIP=vmexit_stub` `configure_vmcs_host_state :1013`) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `H-verified contract parity (r41_2 — the host-state write is provisioned) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| KERNEL_GS_BASE (VMSAVE/VMLOAD auto area / manual `SAVED_KERNEL_GS_BASE` pair `vmx.rs:37–49`) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — the F-E3-2 manual pair is vendor-structural (swapgs entry/exit; IA32_KERNEL_GS_BASE never inside VMCS host state) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| RFLAGS caveat (frame restore covers flags / caller-clobbered across vmlaunch — F-E3-2) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — vendor-structural record (callers treat flags dead) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (f) Second-level tables — NPT ↔ EPT

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Perms type (`NptPerms :359–428` / `EptPerms :302–350`) | `H — r41_2::perms_twin_gmap_alphabet_coverage (identical 8+1 surface)` | `not run — gated on the K-AMD box` | `H-verified contract parity (r41_2) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Perm→bits (`pte_bits :409` / `pte_bits :329`) | `H — r41_2 (PWT|PCD on uc, NX on !exec vs MT field bit63)` | `not run — gated on the K-AMD box` | `H-verified contract parity (r41_2) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Door-side perm map (`npt_perms_for vm.rs:906` / `ept_perms_for vm.rs:884`) | `T — exercised every map door in the grid` | `not run — gated on the K-AMD box` | `H-verified contract parity (r41_2 — byte-identical 9-arm match shape) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Table cap (`MAX_NPT_TABLE_PAGES=192` / `MAX_EPT_TABLE_PAGES=160`) | `named — software budget, not silicon-shaped (PG-41-1-12; r41_1::second_level_table_divergences)` | `named — budget constant; no leg subject` | `named — budget constant; no leg subject` | `named — no leg subject` | `named — no leg subject` |
| 4 KiB map/unmap (`map_4k :448/:506`, `unmap_4k :456/:665`) | `T — exercised every claim/map door in the grid` | `not run — gated on the K-AMD box; K-5` | `H-verified contract parity (r41_2::second_level_leaf_parity) — not run — gated on Intel silicon; KI-3` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Leaf install incl. PS (`map_leaf :493` / `map_leaf :542`) | `T — exercised under the A-38-1 granule mint in the grid` | `not run — gated on the K-AMD box; 38-K-4's live-leaf half` | `H-verified contract parity (r41_2::second_level_leaf_parity) — not run — gated on Intel silicon; KI-3` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Leaf unmap (`unmap_leaf :577` / `unmap_leaf :619`) | `T — exercised in the grid's teardown/re-claim` | `not run — gated on the K-AMD box; 38-K-4` | `H-verified contract parity (r41_2) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Range walk (`map_range_4k :619` / `:699` — `len==0` divergent: `Err(BadAlignment)` vs `Ok(())`) | `T — exercised every map door; the divergence is named — software verdict, not silicon-shaped (PG-41-1-13; r41_1::map_range_zero_len_divergence)` | `not run — gated on the K-AMD box; K-5` | `named — the divergent same-door verdict is census-recorded — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Translate (`translate :703` / `:732`) | `T — exercised by the doors' translate paths in the grid` | `not run — gated on the K-AMD box` | `H-verified contract parity (r41_2) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Root (`ncr3 :740` / `eptp :793`) | `T — N_CR3 installed at gmem provision` | `not run — gated on the K-AMD box` | `H-verified contract parity (r41_2 — the EPT_POINTER write is provisioned) — not run — gated on Intel silicon; KI-3` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Flush primitive (`TLB_CONTROL` write / no INVEPT) | `not run — gated on nrip-save; the symmetric refusal text pinned ("SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4")` | `not run — gated on the K-AMD box` | `named — the refusal text is parity-held ("VMX EPT flush (INVEPT) is host-gated in A4" — INVEPT absent, PG-41-1-11) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (g) Intercept machinery

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Basic set (`set_intercepts_basic svm.rs:896` / `configure_vmcs_execution_controls vmx.rs:1078`) | `not run — gated on nrip-save (the six-bit program is entry-side, vm.rs:2389 — refused before it); the site pinned H — r41_1` | `not run — gated on the K-AMD box; K-1` | `H-verified contract parity (r41_2::intercept_surface_staged_vs_live_census) — not run — gated on Intel silicon; the write path uncalled (PG-41-1-17)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Exception bitmap (`INTERCEPT_EXCEPTIONS :66` / `EXCEPTION_BITMAP :124`) | `named — never armed on SVM either (both sides leave exceptions unintercepted today; parity of absence)` | `not run — gated on the K-AMD box` | `named — written 0 in the provisioned controls — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Interrupt window (MISC2 INTR\|NMI `set_intr_intercepts :948` / PIN_BASED written 0) | `H — r41_1::interrupt_window_is_svm_shaped; entry-gated → not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-3` | `no vendor twin — PG-41-1-10: no interrupt-window/NMI-window/exit-interrupt-info encodings exist` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Per-MSR table (`SvmInterceptBitmaps svm.rs:1514–1604` — MSRPM 8 KiB, 3 ranges, 4th→`BadBitmap`) | `T — allocated at provision + door-armed (intercept_msr — vmentry-r30-1); the VMCB base write is entry-side → not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — refused-not-staged: the door refuses "per-MSR bitmap indexing not implemented in A2"; the staged list has no producer (PG-41-1-4) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Per-port table (IOPM 16 KiB direction-blind / no IO bitmap fields) | `T — allocated at provision + door-armed (intercept_io_range — vmentry-r30-1); the VMCB base write is entry-side → not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — refused-not-staged: "per-I/O-port bitmap indexing not implemented in A2"; UNCOND_IO = all ports, both directions (structurally blinder — no selectivity; PG-41-1-4) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Staged buffer (`staged_{msr,io}_intercepts` + `staged_inject` vm.rs:513–521 + `take_staged_controls :1325`) | `named — dead on both sides: zero callers (r41_1::intercept_machinery_staged_vs_live)` | `named — dead machinery; no leg subject` | `named — dead machinery; never read staged state as progress (PG-41-1-4)` | `named — no leg subject` | `named — no leg subject` |

### (h) Exit alphabets → the 16-variant `VmExit`

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| SVM alphabet (`SVM_EXIT_* ×7 svm.rs:121–127` + `VM_SVM_EXIT_* twins ×12 vm.rs:1900–1925`) | `H — r41_1::exit_alphabet_arities + r29_4 (total decode, host-exercised)` | `not run — gated on the K-AMD box; K-2/A-29-1's traversal` | `named — vendor alphabet; the twin table is the 41.2 key — not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| VMX alphabet (`EXIT_REASON_* ×6 vmx.rs:226–231` + the 8 census-named expressible reasons) | `named — TCG cannot emulate VT-x (no VMX TCG leg exists; r41_3::no_vmx_tcg_leg_exists)` | `named — the AMD column's subject is SVM's alphabet` | `H-verified contract parity (r41_2 — the 14 VM_VMX_EXIT_REASON_* twins + total decode over the expressible set) — not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Expected `VmExit` map (10→Cpuid, 12→Halt, 30→Io, 31/32→Msr, 48→EptViolation, 0→Exception/ExternalInterrupt, 1→ExternalInterrupt, 2→Shutdown, unmapped/malformed→`Unknown{raw}`) | `H — r41_2::cross_vendor_same_exit_same_variant + encode round-trip` | `not run — gated on the K-AMD box; K-2's table exercised live` | `H-verified contract parity (r41_2 — the expected table is the authored decode) — not run — gated on Intel silicon; KI-6 is keyed to it` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (i) Decode symmetry

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| SVM decode (`svm_exitcode_to_vmexit vm.rs:1962–2048` — total) | `H — r29_4 (0..=0x500 sweep) + r41_1::vmexit_encode_covers_frozen_alphabet_and_decode_symmetry` | `not run — gated on the K-AMD box; K-2` | `named — the other vendor's alphabet (census internal)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| VMX decode (`VmExitContext::read :807–818` + io_* decode :820–835; **no `VmExit` producer existed**) | `named — TCG cannot emulate VT-x` | `named — the AMD column's subject is SVM's decode` | `H-verified contract parity (r41_2 — the gap closed statically: total `vmx_exit_reason_to_vmexit` authored; PG-41-1-1's producer stays unwired by design DQ-41-5(b)) — not run — gated on Intel silicon; KI-6` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (j) Run gates

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Shared latch gates (`VcpuObject::run :1346–1493` — Dying refusal, Parked-vs-Entered latch, kick_pending→`Kick`, ModelOnly→`Halt`, currency records) | `T — the refused vcpu's latch/currency state exercised in the vmentry legs (r30-6: ever_entered=false, run_cpu_mask=0x0)` | `not run — gated on the K-AMD box; K-4/§9.5` | `not run — gated on Intel silicon; KI-4` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Capability gates (`MissingCapability("np")` :2097, `MissingCapability("nrips")` :2100 — before any VMCB write) | `T — the typed refusal IS the cell's verdict (vmentry-r30-1: `[VM] SYS_VCPU_RUN: nrips` → `SYS_ERR_VM_UNSUPPORTED`)` | `not run — gated on the K-AMD box; K-1 expects the gates NOT to fire on silicon` | `not run — gated on Intel silicon; KI-5 — the VMX arm's typed refusal is the floor verdict (PG-41-1-2)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| BSP-only gate (`cpu != 0` → `UnsupportedBackendFeature` :2109) | `named — single-vendor arm (the VMX arm never reaches guest mode)` | `not run — gated on the K-AMD box` | `named — single-vendor; no twin on the VMX arm` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Enable gate (`ensure_bsp_host_svm` :2111 — VM_CR re-validate + EFER.SVME + HSAVE, idempotent) | `not run — gated on nrip-save (fires after the capability gates)` | `not run — gated on the K-AMD box; K-1` | `named — no analog in the VMX arm (the VMXON chain is uncalled — PG-41-1-17) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| ASID gate (`next_asid < caps.asid_count` → `VcpuTableFull` :1839–1843) | `T — the pool bound exercised at vcpu create` | `not run — gated on the K-AMD box` | `named — no VPID machinery exists (PG-41-1-14) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Bitmap gate (`SvmInterceptBitmaps` alloc — OOM fail) | `T — the alloc exercised at every vm create` | `not run — gated on the K-AMD box` | `named — no bitmap machinery exists (single-vendor)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| The refusal (`svm_vcpu_run` :2077–2201 K-complete arm / `Err("VMX vmlaunch is host-gated in A3")` :1452–1458) | `T — the refusal IS the TCG column's run-arm verdict (vmentry-r30-1/2/6 — verbatim ×3)` | `not run — gated on the K-AMD box; K-1/K-2` | `named — fail-closed before any staged field is consumed (PG-41-1-2); the refusal text pinned r41_1::run_gate_asymmetry — not run — gated on Intel silicon; KI-5` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (k) Injection

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Inject door (`inject_interrupt :1178` → `inject_interrupt_vcpu :1185–1213`) | `T — the SVM arm's live V_IRQ+vector write accepted (vmentry-r30-6: vector=0x40; V_INTR_MASKING not armed — named)` | `not run — gated on the K-AMD box` | `named — the Vmx arm stages staged_inject; never consumed (run refuses first; VM_ENTRY_INTR_INFO written 0 — PG-41-1-5) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| At entry (per-entry `set_int_control(1<<8)` re-write :2143 + consume-after-exit :2189) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box` | `named — no producer for the VM_ENTRY_INTR_INFO write (PG-41-1-5) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (l) Host-state save/restore

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| Host save area (`MSR_VM_HSAVE_PA` + VMSAVE/VMLOAD / 20 `VMCS_HOST_*` fields `configure_vmcs_host_state :1013` + the manual GS pair) | `not run — gated on nrip-save (entry-side)` | `not run — gated on the K-AMD box` | `named — the 20-field write is provisioned-uncalled (F-E3-1 TR-base fix recorded) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

### (m) Teardown

| Row (file:line) | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| vcpu detach (`VcpuObject::detach :1577–1636` — Svm arm: the "no 'clear current VMCB' instruction" verdict :1624–1629 / Vmx arm: `vmclear_instruction` :1620 gated `ever_entered`) | `T — the never-entered detach exercised (vmentry-r30-6: vCPU 1 freed, ever_entered=false)` | `not run — gated on the K-AMD box; K-4` | `named — the vmclear path is unreachable today (ever_entered can never be true — PG-41-1-16) — not run — gated on Intel silicon; KI-4` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Cross-CPU detach (shared `"not implemented in A4"` refusal) | `named — refusal parity-held (both arms refuse verbatim)` | `not run — gated on the K-AMD box; K-4` | `named — same refusal; the doorbell path is KI-4's authored subject (R0_5 §9.6) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| Backend disable (no EFER.SVME restore / `vmxoff_bsp` provisioned-uncalled) | `named — the plan's named gap vs parked machinery (r41_1::teardown_asymmetry)` | `not run — gated on the K-AMD box` | `named — provisioned-uncalled (PG-41-1-17) — not run — gated on Intel silicon` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |

## 5. The parity-gap register — PG-41-1-1..18 carried to column posture

The census's §5 parity-gap rows, each carried to where it lives on the matrix. A PG row is a named divergence record, not a finding — the register keeps the census's verbatim verdicts.

| PG row | Census verdict | Column posture |
| --- | --- | --- |
| **PG-41-1-1** — no `VmExit` producer on the VMX path | parity-gap-named (the phase's central row) | TCG-SVM `named — TCG cannot emulate VT-x`; KVM-Intel `H-verified contract parity (r41_2 — the decode contract authored, the producer stays unwired DQ-41-5(b)) — not run — gated on Intel silicon; KI-6` |
| **PG-41-1-2** — the VMX run arm's refusal (`"host-gated in A3"` :1457) | parity-gap-named | TCG-SVM `T — the SVM refusal observed (vmentry-r30-1)`; KVM-Intel `not run — gated on Intel silicon; KI-5 records the refusal observed on silicon` |
| **PG-41-1-3** — no guest-state authoring on the VMX vcpu provision (`Vmcs::new` only) | parity-gap-named | TCG-SVM `T — the SVM triple authored every create`; KVM-Intel `not run — gated on Intel silicon; KI-1/KI-4` |
| **PG-41-1-4** — no MSR/IO bitmap fields; staged lists producerless; doors refuse verbatim | parity-gap-named — refused-not-staged | TCG-SVM `T — the live bitmaps armed at provision`; KVM-Intel `named — the refusals verbatim, never read staged state as progress — not run — gated on Intel silicon` |
| **PG-41-1-5** — interrupt injection staged, never consumed (`staged_inject`) | parity-gap-named | TCG-SVM `T — the live V_IRQ write accepted (vmentry-r30-6)`; KVM-Intel `named — staged machinery dead — not run — gated on Intel silicon` |
| **PG-41-1-6** — secondary census: staged-controls read path `take_staged_controls` zero-callers | named state | `named — dead machinery both sides; no leg subject` |
| **PG-41-1-7** — register door refusals on the VMX arm | parity-gap-named | TCG-SVM `T — the SYS_VCPU_REGS door chain on the refused vcpu (vmentry-r30-1)`; KVM-Intel `named — the doors refuse verbatim (r41_1::register_door_vmx_refusals) — not run — gated on Intel silicon` |
| **PG-41-1-8** — `VMCS_RO_VM_EXIT_INTERRUPTION_INFO` 0x4404 absent | parity-gap-named | TCG-SVM `named — no TCG VMX leg`; KVM-Intel `H-verified contract parity (r41_2 — the record's Option<u64> fields carry None, never fabricated) — not run — gated on Intel silicon; KI-6` |
| **PG-41-1-9** — `VMCS_RO_GUEST_LINEAR_ADDRESS` 0x640a absent | parity-gap-named | same posture as PG-41-1-8 |
| **PG-41-1-10** — no interrupt-window/NMI-window/exit-interrupt-info encodings | parity-gap-named | TCG-SVM `H — the SVM-side arm pinned r41_1`; KVM-Intel `no vendor twin — the named single-vendor verdict (K-3's row)` |
| **PG-41-1-11** — no INVEPT instruction/VMCS flush field | parity-gap-named | TCG-SVM `not run — gated on nrip-save`; KVM-Intel `named — refusal parity-held ("host-gated in A4") — not run — gated on Intel silicon` |
| **PG-41-1-12** — `MAX_NPT_TABLE_PAGES=192` vs `MAX_EPT_TABLE_PAGES=160` | divergent — software budget, not silicon-shaped | `named — budget constants; the census's honest record; no leg subject` |
| **PG-41-1-13** — `map_range_4k` `len==0` divergent verdict (`Err` vs `Ok`) | divergent same-door verdict | TCG-SVM `T — the Npt arm exercised; the verdict pinned r41_1`; KVM-Intel `named — recorded — not run — gated on Intel silicon` |
| **PG-41-1-14** — no VPID machinery (no encoding, no cap field — read-never-captured) | parity-gap-named | TCG-SVM `T — the ASID pool live every create`; KVM-Intel `named — absent machinery — not run — gated on Intel silicon` |
| **PG-41-1-15** — no VMX kick producer (`send_vcpu_kick_ipi` is SVM-shaped) | parity-gap-named | TCG-SVM `H — r41_1::kick_ipi_is_svm_only`; KVM-Intel `no vendor twin — the named single-vendor verdict (K-36-1/K-36-2's rows; an IPI can still fold any pending exit)` |
| **PG-41-1-16** — detach divergence (`vmclear` real-but-unreachable vs "no clear-VMCB instruction" verdict) | divergent semantics; both effectively no-op | TCG-SVM `T — the never-entered detach exercised (vmentry-r30-6)`; KVM-Intel `named — unreachable today — not run — gated on Intel silicon; KI-4` |
| **PG-41-1-17** — the provisioned-uncalled set (VMX enable/host-state/control writes + `vmxoff`/`restore` machinery) | parity-gap-named | TCG-SVM `named — TCG cannot emulate VT-x`; KVM-Intel `H — every member grep-verified uncalled (r41_1::probes_exist_and_vmx_enable_chain_is_uncalled) — not run — gated on Intel silicon` |
| **PG-41-1-18** — `init_bsp_probe` staging asymmetry (VMX reads/captures less; SVM defers re-validate into enable) | parity-held shape, asymmetric depth | TCG-SVM `T — the svm leaf decode ran each boot`; KVM-Intel `named — the probe block verbatim in r41-k — not run — gated on Intel silicon` |

## 6. The roadmap's 41.3 regression matrix — {native blk, LDD blk, LDD net, lifecycle, IR posture} × the five columns

The roadmap's own grid rows (PLAN-PHASE41's roadmap-read verbatim — "a table with a log per cell or an explicit 'not run'").

| Row | TCG-SVM | KVM-AMD | KVM-Intel | HW-AMD | HW-Intel |
| --- | --- | --- | --- | --- | --- |
| native blk (a bare-payload guest driving the native blk surface) | `not run — gated on nrip-save (no guest executes under TCG — DQ-29-1)` | `not run — gated on the K-AMD box; K-2/32-K1's bare-payload carrier` | `not run — gated on Intel silicon; KI-1` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| LDD blk (the domain-side blk provider chain under a guest) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box; 33-K2's provider chain` | `not run — gated on Intel silicon; KI-2` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| LDD net (the LDD `net` provider / N1 frame-service contract under a guest) | `not run — gated on nrip-save` | `not run — gated on the K-AMD box; 34-K1` | `not run — gated on Intel silicon; KI-2` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| lifecycle (create→run→pause→detach→teardown under a live Vm) | `T — the never-entered halves exercised (vmentry-r30-6: create, refuse, inject, pause-fold, detach, teardown — ever_entered=false); the ran-halves not run — gated on nrip-save` | `not run — gated on the K-AMD box; K-4/35-K1` | `not run — gated on Intel silicon; KI-4` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon` |
| IR posture (`intremap` {0,1} over the mechanism grid) | `T — r41-3/{pt,ptvblk,ptgpu}-ir{0,1} — six cells, marker chains in order, the §5.1 refusal honored under ir0` | `not run — gated on the K-AMD box; 36-K3's authored-IRTE half` | `not run — gated on Intel silicon; KI-3 (VT-d attach intremap=1)` | `not run — gated on the RX-7600 campaign box` | `not run — gated on Intel silicon; HWI-2` |

## 7. Count summary

First-token classification: a cell counts under its leading token (`T —` / `H —` / `H-verified contract parity` / `not run —` / `named —` / `no vendor twin —`); a cell that carries both a pin cite and a gate counts under its leading token only.

| Measure | Count |
| --- | --- |
| §4 matrix rows (the 41.1 row set, (a)–(m): 11+3+2+21+7+11+6+3+2+7+2+1+3) | **79** |
| Cells (79 × 5 columns) | **395** |
| `T —` cells (TCG log cited) | 38 — all in TCG-SVM |
| `H —` cells (host pin cited) | 10 — all in TCG-SVM |
| `H-verified contract parity` cells | 15 — all in KVM-Intel; every one also carries `— not run — gated on Intel silicon` verbatim |
| `not run — gated on …` cells | 267 (+ the 15 HV cells = **282 gated total**) |
| `named —` cells (vendor-structural / dead surfaces / absent fields / single-vendor) | 63 |
| `no vendor twin —` cells | 2 (MISC2/interrupt-window → PG-41-1-10; they plus §5's PG-15 record carry the roster's no-vendor-twin three: K-3, K-36-1, K-36-2) |
| Evidenced cells (T + H + HV) | **63** |
| §5 register rows | 18 (PG-41-1-1..18) |
| §6 roadmap grid cells | 25 (5 rows × 5 columns — 2 `T —` / 23 gated) |
| Per-column cell split | TCG-SVM: 38 T / 10 H / 17 gated / 14 named · KVM-AMD: 73 gated / 6 named · KVM-Intel: 27 gated / 15 HV / 35 named / 2 nvt · HW-AMD: 75 gated / 4 named · HW-Intel: 75 gated / 4 named |
| Parked leg roster (`kernel/logs/r41-k/NOTES.md`) | AMD 42 (36 active + 6 closed-as-moot) / K-Intel 7 / HW-AMD 4 / HW-Intel 2 — zero silent drops |

(The §7 counts are machine-recounted by the `r41_5` pin `matrix_count_summary_matches` — a stale number fails the suite.)

## 8. What the matrix supports — the Tier-row input (verbatim)

Written into `HARDWARE_SUPPORT_POLICY.md`'s Phase-41 section verbatim:

- **No Tier 1 row exists.** The roadmap's exit text applies: *no Tier 1 claim without both vendors on HW* — every silicon cell (KVM-AMD, KVM-Intel, HW-AMD, HW-Intel) reads `not run — gated on …` today.
- **AMD SVM/NPT mechanism — Tier 2 (bounded):** the TCG-SVM column is live — emulated mechanism evidence over the grid plus the run arm's typed refusal as the vmentry verdict; every silicon leg is parked run-ready, never evidence.
- **Intel VMX/EPT mechanism — Tier 3:** the H placeholder's decode-contract parity is contract-surface evidence only (P41-R4's bound); no VMX execution has ever run anywhere.
- **Emulated VT-d containment — Tier 2 (bounded):** the ir1 cells + the Phase-37 chain are emulated-backend evidence; silicon remapping stays gated.
- **AMD-Vi — Tier 3:** the F-15 gap stands verbatim (per-device DTE/event-log/`IntRemapEn` absent).
- **SMP/multi-AP — Tier 3:** the I.3B HOLD stands; re-attempted on both vendors at 41.4, K-parked.
- **x2APIC — Tier 3 / não suportado** (unchanged).

## 9. The honesty register

- **DQ-29-1's bound, verbatim:** QEMU TCG on this box (6.2.0) advertises `svm`+`npt` but **not** `nrip-save` on `qemu64,+svm,+npt`; the kernel refuses SVM guests without NRIPS (`MissingCapability("nrips")`, no byte-advance/shadow-paging fallback — P29-R5). TCG = emulated SVM-only; the run arm's typed refusal IS the TCG column's vmentry verdict; **no guest executes** and **no VMX TCG leg exists** (TCG cannot emulate VT-x).
- **Baseline discipline (the 41.3 flag honored):** `ptvblk-{ir0,ir1}` byte-equivalence claims cite **`r39-6-corr`** — the fault2-carrying baseline — never `r39-4-tcg`; every other cell's drift stays inside the already-named classes recorded in `kernel/logs/r41-3/NOTES.md`.
- **KI-5's floor, verbatim:** the VMX run-gate leg records *"typed refusal observed"* pending silicon — the mechanism twin of PG-41-1-2; KI-1/2/3/6 park behind the same run arm's unwiring.
- **Park doctrine (P41-R1):** every leg in `kernel/logs/r41-k/NOTES.md` is run-ready, **never evidence** — a gated cell is the matrix's content, not its defect (P41-R8).
- **31-K1..31-K6 stay closed-as-moot** — recorded verbatim at 41.4, never re-parked, never re-litigated; they appear in this matrix only as the roster's moot count.
- **Zero Tier 1 rows anywhere** — the policy table's new rows cite this matrix only.
- **Amendments consumed:** zero. This document is a status/mechanism artifact; normative `docs/ring0/` bodies are untouched (status tails excepted per convention).
