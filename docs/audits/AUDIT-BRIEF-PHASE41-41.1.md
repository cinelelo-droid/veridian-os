# AUDIT BRIEF — Phase 41.1: the hypervisor parity inventory (the matrix's row set)

| | |
|---|---|
| **Auditor** | Devin (lane `p41/1-inventory`) |
| **Repo** | `~/repos/veridian-os` |
| **Pinned HEAD** | `a541909a` (hoplite/parion-f1e092d0 at lane start — the 41-ratify commit) |
| **Date** | 2026-09-22 |
| **Cycle state** | Phase 41 (R0.13) — the multiplatform matrix phase. Row 41.1 is the machine-derived census that feeds 41.2's parity harness; TCG-SVM is the only live column (the Intel column runs host-test pins under the H placeholder). |
| **Normative anchors** | `PLAN-PHASE41.md` (rulings P41-R1..R8, row 41.1 verbatim), `docs/ring0/HYPERVISOR_STATE.md` (pre-removal matrix :38–51, F-E3 dispositions, 39.4 removal record), `tools/freeze_manifest.py` (the freeze watch set — `vm.rs` is outside it, amendment-free per the plan) |

---

## 1. Mission

Enumerate — exhaustively and machine-derived — every cfg-split /
vendor-specific decision point in the surviving post-removal hypervisor
mechanism. The census is the parity matrix's **row set**: each row names
a site where the mechanism reads `cfg(hypervisor-svm)` differently from
`cfg(hypervisor-vmx)`, or where a vendor semantic exists on one side
with no twin. Every row carries file:line and a twin status. The
parity-gap census (§5) is 41.2's checklist verbatim. The audit does not
fix the mechanism, does not author the VMX decode model (DQ-41-5 — that
is 41.2's surface), and does not touch ABI rows: `vm.rs` is outside the
freeze watch set, and the frozen `VCPU_RUN_EXIT_*` alphabet is only
*read* here.

## 2. The review (verbatim scope — PLAN-PHASE41.md row 41.1)

> (a) backend selection + cfg twins (`VmmBackend`,
> `VmBackendState`/`VcpuBackendState`/`GmemBackendState` :288–343,
> `provision_vcpu_state` :1830); (b) probes (`svm::init_bsp_probe` +
> `validate_vm_cr` vs `vmx::init_bsp_probe` + `check_vmx_feature_control`);
> (c) enable paths (EFER.SVME+HSAVE vs CR4.VMXE+VMXON); (d) state objects
> (`VmcbPage` offsets vs `Vmcs` encodings — VMCB↔VMCS coverage map);
> (e) entry contracts (`svm_vmrun_stub` + `SvmExitFrame` + VMSAVE/VMLOAD
> vs `vmlaunch_entry` + `vmexit_stub` + `VmExitFrame` + manual
> `IA32_KERNEL_GS_BASE` pair + F-E3-2 RFLAGS caveat); (f) second-level
> tables (`Npt`/`NptPerms` vs `Ept`/`EptPerms` incl.
> `MAX_NPT_TABLE_PAGES=192` vs `MAX_EPT_TABLE_PAGES=160`, flush-posture
> divergence SVM `TLB_CONTROL`/`FLUSH_BY_ASID` kept vs INVEPT
> absent/host-gated-A4); (g) intercept machinery (`SvmInterceptBitmaps`
> live IOPM/MSRPM + MISC1/2 vs VMX staged lists +
> `configure_vmcs_execution_controls`); (h) exit alphabets → 16-variant
> `VmExit` taxonomy (incl. vendor-shaped `EptViolation` vs `Npf`); (i)
> decode symmetry — `svm_exitcode_to_vmexit` total vs absent VMX decode;
> (j) run gates — nrips+NP fail-closed vs "host-gated in A3" refusal;
> (k) injection (`INT_CTL`/V_IRQ/`set_int_vector` vs
> `staged_inject`/`VM_ENTRY_INTR_INFO`); (l) host-state save/restore (HSA
> vs VMCS host fields + manual GS pair); (m) teardown ("no `EFER.SVME`
> restore" gap vs `vmclear`/`vmxoff`).

## 3. Orientation — where the mechanism actually lives

The prompt's `kernel/src/hypervisor/{svm,vmx,vm}.rs` path does not exist
— the mechanism lives in the arch layer plus one door-side object model,
the same file set the plan cites:

| File | Lines | Role |
|---|---|---|
| `kernel/src/vm.rs` | 2444 | the door-side object model: `VmmBackend`, the three cfg-twin state enums, `VmExit`, `svm_exitcode_to_vmexit`, `VcpuObject::run`, provisioning, staged machinery — **the single file carrying every door-level cfg split (55 hypervisor attrs)** |
| `kernel/src/arch/x86_64/svm.rs` | 1604 | the SVM backend: VMCB layout consts (21 control + 23 save offsets), `VmcbPage`, `Npt`, probe/enable/stub, `SvmInterceptBitmaps` (IOPM+MSRPM) |
| `kernel/src/arch/x86_64/vmx.rs` | 1610 | the VMX backend: VMCS field encodings (21 ctrl + 5 RO + 54 guest + 20 host), `Vmcs`/`Ept`, probe + provisioned-uncalled VMXON/vmlaunch/vmxoff machinery, `VmExitContext` |
| `kernel/src/arch/x86_64/hypervisor/{mod,cpu,backend}.rs` | 96+47+156 | boot dispatch surface: `select_backend`/`probe_auto`/`CpuVendor` + the legacy `Vcpu` trait + 7-variant `GuestExit` |
| `kernel/src/main.rs` | :1367–1378 | `#[cfg(feature = "hypervisor")]` boot `probe_auto` — banner-or-panic |
| `kernel/src/arch/x86_64/mod.rs` | :12/:25/:32 | module gates: `hypervisor-common`→`hypervisor/`, `svm`→`svm.rs`, `vmx`→`vmx.rs` |
| `kernel/src/arch/x86_64/smp.rs` | :2355–2373 | `VCPU_KICK_IPI_VECTOR`=254 + `send_vcpu_kick_ipi` — `#[allow(dead_code)]`, sole caller the `hypervisor-svm` kick door |
| `kernel/src/cap/space.rs` | :5739–5741, :6179–6256 | vcpu object init (staged fields empty) + `vcpu_run_prepare` door plumbing |

**Feature lattice** (`kernel/Cargo.toml:96–99`): `hypervisor-common = []`,
`hypervisor-vmx = ["hypervisor-common"]`,
`hypervisor-svm = ["hypervisor-common"]`,
`hypervisor = ["hypervisor-vmx", "hypervisor-svm"]`. The kernel builds
with *both* backends under the `hypervisor` umbrella; `VmmBackend` is
chosen at **runtime** (`probe_backend` vendor dispatch), not cfg. The
TCG line builds `hypervisor-svm` only (r29_6/r32_5 pin the feature
list).

**Freeze coverage**: `vm.rs`, `svm.rs`, `vmx.rs` are all outside
`tools/freeze_manifest.py`'s watch set (`shared/src/syscall_abi.rs`,
`kernel/src/syscall/{abi.rs,mod.rs}`, `ABI-FREEZE-1.0.md`,
`docs/ring0/decisions/`) — amendment-free territory per P41-R2. One
edge of the mechanism IS frozen: the `VCPU_RUN_EXIT_*` alphabet in
`kernel/src/syscall/abi.rs:377–407` (16 codes, 1..=16 contiguous) — the
16-variant map's *output*, not its internals.

## 4. The inventory tables

Verdicts: **parity-held** / **parity-gap-named** / **single-vendor** /
**K-parked** / **vendor-structural** (a twin that silicon design makes
impossible — a divergence class, never a defect).

### (a) Backend selection + cfg twins

| Site | file:line | Split semantics | Verdict |
|---|---|---|---|
| Feature lattice | `kernel/Cargo.toml:96–99` | `hypervisor` = vmx+svm; each backend builds under its own feature | parity-held (lattice shape) |
| `VmmBackend` | `vm.rs:74` | `Vmx=1`/`Svm=2`, `repr(u64)`, **unconditional** | parity-held (the runtime enum — never cfg'd) |
| `VmBackendState` | `vm.rs:288–306` | `ModelOnly` always; `#[cfg(vmx)] Vmx{caps}` :291; `#[cfg(svm)] Svm{caps,next_asid,maps}` :295 — **asymmetric payloads** (SVM carries ASID pool + intercept bitmaps; VMX caps only) | parity-gap-named (→PG-4/14) |
| `VcpuBackendState` | `vm.rs:312–331` | `ModelOnly{regs}`; `#[cfg(vmx)] Vmx{vmcs}` :318; `#[cfg(svm)] Svm{vmcb,asid,frame}` :322 — SVM keeps 3 objects (state block + ASID + entry frame); VMX keeps the VMCS pointer only | parity-gap-named (→PG-3) |
| `GmemBackendState` | `vm.rs:337–344` | `ModelOnly`; `#[cfg(vmx)] Vmx{ept}` :340; `#[cfg(svm)] Svm{npt}` :342 — identical shape | parity-held |
| `probe_backend` | `vm.rs:1659–1758` | `CpuVendor::Intel`→vmx probe + `check_vmx_feature_control` (:1674–1695); `CpuVendor::Amd`→svm probe + `validate_vm_cr` (:1699–1720); `BackendProbe{vmx_caps|svm_caps}` cfg'd fields :1645–1647 | parity-held (twin probe+lock check each side) |
| `provision_vm_state` | `vm.rs:1765–1798` | SVM allocates `SvmInterceptBitmaps` (OOM gate) + `next_asid=1`; VMX stores caps only | parity-gap-named (→PG-4) |
| `provision_gmem_state` | `vm.rs:1801–1827` | SVM `Npt::new` (12-const budget); VMX `Ept::new(caps)` (caps-gated: ept/4-level/WB → `MissingEptSupport`-class refusal at `Ept::new` `vmx.rs:476`) | parity-held shape, divergent gates (→PG-14 note) |
| `provision_vcpu_state` | `vm.rs:1830–1872` | SVM: ASID alloc (`next_asid < caps.asid_count` else `VcpuTableFull`) + `VmcbPage::new_zeroed` + `set_guest_boot_real_mode` + zeroed frame; **VMX: `Vmcs::new(revision_id)` only — no guest-state authoring exists** | parity-gap-named (→PG-3) |
| Boot dispatch | `hypervisor/mod.rs:12–96`, `cpu.rs:2–47` | `select_backend`/`probe_auto` over `CpuVendor`; cfg-twinned `probe_vmx_backend`/`probe_svm_backend`; called once at `main.rs:1369` under `#[cfg(hypervisor)]` — serial banner or panic | parity-held (detection layer; not consumed by doors) |
| Legacy trait surface | `hypervisor/backend.rs:79–156` | `Vcpu` trait + 7-variant `GuestExit` (Halt/Io/Msr/Cpuid/Exception/EptViolation/Npf-era) — a pre-`VmExit` alphabet kept verbatim post-removal | single-vendor n/a — dead-but-kept contract surface (named, not a gap: no door consumes it) |

**cfg-split site census (the row-set size):** `vm.rs` carries **55
hypervisor `#[cfg]` decision points**: 22 `#[cfg(feature =
"hypervisor-vmx")]`, 25 `#[cfg(feature = "hypervisor-svm")]`, 3
`#[cfg(not(feature = "hypervisor-vmx"))]`, 4 `#[cfg(not(feature =
"hypervisor-svm"))]`, 1 `#[cfg(not(feature = "hypervisor-common"))]`
(:1751 — `probe_backend` stub when neither backend builds). Outside
`vm.rs`: 3 module gates (`arch/mod.rs`), 1 boot gate (`main.rs:1367`),
2 `dead_code`-allowed IPI items (`smp.rs`). Total machine-counted
decision points: **61**.

### (b) Probes

| Step | SVM | VMX | Verdict |
|---|---|---|---|
| CPUID support bit | `svm.rs:1176` `init_bsp_probe` (vendor + CPUID.80000001 svm + 0x8000000A leaf: `nflaves`, `revision`, `asid_count`, 5 feature bits NP/NRIP/VMCB_CLEAN/FLUSH_BY_ASID/DECODE_ASSIST :55–59) | `vmx.rs:838` `init_bsp_probe` (CPUID.1 ecx[5] + `IA32_VMX_BASIC` revision/true-ctls + allowed-1 secondary + `IA32_VMX_EPT_VPID_CAP` → ept/4-level/WB/AD — **VPID bits read but never captured**) | parity-held shape; VMX captures less (→PG-14) |
| Firmware lock gate | `svm.rs:1246` `validate_vm_cr` (`VM_CR.SVMDIS`/`LOCK` — fail `[SVM] disabled by firmware`) | `vmx.rs:940` `check_vmx_feature_control` (`IA32_FEATURE_CONTROL` lock+VMXON-outside-SMX) | parity-held (twin firmware-lock probes; both called at `probe_backend`) |
| Deferred re-validate | `validate_vm_cr` re-run inside `ensure_bsp_host_svm` `svm.rs:1458` at first run — **double-gated** | FEATURE_CONTROL re-checked inside `prepare_bsp_for_vmxon` `vmx.rs:950` — but that fn is uncalled (→PG-17) | divergent staging (→PG-18) |

### (c) Enable paths

| Step | SVM | VMX | Verdict |
|---|---|---|---|
| Enable sequence | `ensure_bsp_host_svm` `svm.rs:1458` (idempotent via `BSP_HOST`): `validate_vm_cr` → `enable_svme` :1318 (`IA32_EFER |= EFER_SVME`, wrmsr + readback) → alloc `SvmPage` → `MSR_VM_HSAVE_PA` wrmsr + readback :1335–1356 → `Enabled` | `prepare_bsp_for_vmxon` `vmx.rs:950` (`IA32_FEATURE_CONTROL` lock+VMXON if unlocked; `IA32_VMX_CR{0,4}_FIXED{0,1}` mask+adjust; save orig cr0/cr4; `CR4.VMXE`) → `init_bsp_vmxon` :890 (`VmxRegion` page, revision stamp, `vmxon_instruction`) | **parity-gap-named — reachability**: SVM's chain is call-reachable (via `svm_vcpu_run` :2111); the whole VMX chain is provisioned-uncalled (→PG-17) |
| Disable sequence | **none exists** — no EFER.SVME clear anywhere (the recorded gap) | `vmxoff_bsp` `vmx.rs:1279` (vmxoff + `restore_bsp_controls_locked` :1299 CR0/CR4/KERNEL_GS restore) — provisioned-uncalled | parity-gap-named (→PG-17); SVM gap is the plan's named m-row |

### (d) State objects — VMCB ↔ VMCS coverage

Surface counts: **VMCB** — 21 `VMCB_CONTROL_*` offsets (`svm.rs:62–82`)
+ 23 `VMCB_SAVE_*` offsets (`svm.rs:85–107`) + 8 `SVM_INTERCEPT_*` bits
(`svm.rs:109–118`), packed interleaved 4 KiB page with typed
`read_*/write_*` + ~30 `set_*` conveniences (`VmcbPage` :808–1174).
**VMCS** — 21 `VMCS_CTRL_*` + 5 `VMCS_RO_*` + 54 `VMCS_GUEST_*` + 20
`VMCS_HOST_*` encodings (`vmx.rs:122–224`) + instruction wrappers
(`vmwrite_checked`/`vmread`/`vmwrite`/`vmclear`/`vmptrld`/`vmxon`/`vmxoff`
:1468–1606). Layout shape differs by silicon: VMCB is offset-packed;
VMCS is sparse-encoded — **vendor-structural**.

| Contract field | VMCB side | VMCS side | Verdict |
|---|---|---|---|
| guest rip/rsp/rflags | `VMCB_SAVE_RIP/RSP/RFLAGS` :102–104 | `VMCS_GUEST_RIP/RSP/RFLAGS` :199–201 | parity-held |
| guest cr0/cr3/cr4 | `VMCB_SAVE_CR4/CR3/CR0` :97–99 | `VMCS_GUEST_CR0/CR3/CR4` :185–187 | parity-held |
| guest efer | `VMCB_SAVE_EFER` :96 | `VMCS_GUEST_EFER` :184 | parity-held |
| guest PAT | `VMCB_SAVE_G_PAT` :107 (`DEFAULT_PAT` written by `set_guest_boot_real_mode` :1051) | `VMCS_GUEST_PAT` :182 | parity-held |
| guest dr6 | `VMCB_SAVE_DR6` :101 | **no VMCS field** (Intel: DR6 not in VMCS guest state) | vendor-structural |
| guest cr2 | `VMCB_SAVE_CR2` :106 | **no VMCS field** (CR2 not in VMCS) | vendor-structural |
| guest CPL | `VMCB_SAVE_CPL` :95 | derived from `VMCS_GUEST_CS_ACCESS_RIGHTS` (no CPL field) | vendor-structural |
| intercepts (generic) | `VMCB_CONTROL_INTERCEPT_CR/DR/EXCP` :62–66 | `VMCS_CTRL_CR0/CR4_GUEST_HOST_MASK` + `READ_SHADOW` + `EXCEPTION_BITMAP` :127,:132,:124 | partial — different granularity, neither side arms CR/DR today |
| MISC1 intercepts | `VMCB_CONTROL_INTERCEPT_MISC1` :67 (CPUID/HLT/IOIO/MSR/SHUTDOWN/VMRUN via `set_intercepts_basic` :896) | proc-based bits `CPU_BASED_*` :89–92 (armed in `configure_vmcs_execution_controls` :1078) | parity-held concept; VMX arm never executes (→PG-17) |
| MISC2 intercepts (INTR/NMI) | `VMCB_CONTROL_INTERCEPT_MISC2` :68 (`set_intr_intercepts` :948) | `VMCS_CTRL_PIN_BASED` :122 written 0 (:1109); **no interrupt-window/NMI-window/exit-interrupt-info encodings exist** | parity-gap-named (→PG-10) |
| I/O bitmap base | `VMCB_CONTROL_IOPM_BASE_PA` :69 | **no `VMCS_CTRL_IO_BITMAP_*` field exists**; `UNCOND_IO` only | parity-gap-named (→PG-4) |
| MSR bitmap base | `VMCB_CONTROL_MSRPM_BASE_PA` :70 | **no `VMCS_CTRL_MSR_BITMAP` field exists** | parity-gap-named (→PG-4) |
| TSC offset | `VMCB_CONTROL_TSC_OFFSET` :71 | `VMCS_CTRL_TSC_OFFSET` (`vmx.rs` const absent — not defined) | parity-gap-named (absent field, not armed on SVM either) |
| ASID | `VMCB_CONTROL_ASID` :72 (allocated per-vcpu from `caps.asid_count` pool) | **no VPID anywhere** — no `VMCS_CTRL_VPID` encoding, no cap field | parity-gap-named (→PG-14) |
| TLB flush control | `VMCB_CONTROL_TLB_CONTROL` :73 (`set_tlb_control`, written 0x3 every entry :2130; `FLUSH_BY_ASID` cap read, never used) | **no INVEPT instruction, no VMCS flush field** | parity-gap-named (→PG-11) |
| Interrupt injection | `VMCB_CONTROL_INT_CTL` :74 (`V_IRQ` bit8) + `set_int_vector` 0x64 :934 | `VMCS_CTRL_VM_ENTRY_INTR_INFO` :133 (written 0 :1121) + `staged_inject` | parity-gap-named (→PG-5) |
| Exit report | `EXITCODE/EXITINFO1/2/EXITINTINFO` :75–78 | `VMCS_RO_VM_EXIT_REASON/INSTRUCTION_LEN/QUALIFICATION/GUEST_PHYSICAL_ADDRESS/VM_INSTRUCTION_ERROR` :145–148 | vendor-structural (different report shape); **`VMCS_RO_VM_EXIT_INTERRUPTION_INFO` 0x4404 + `VMCS_RO_GUEST_LINEAR_ADDRESS` 0x640a absent** (→PG-8/9) |
| VMCB clean bits | `VMCB_CONTROL_CLEAN_BITS` :81 (`SVM_FEATURE_VMCB_CLEAN` probed) | no analog (Intel caches implicitly) | vendor-structural |
| Next-rip | `VMCB_CONTROL_NRIP` :82 (write-on-entry; hw fills post-exit) | `VMCS_RO_VM_EXIT_INSTRUCTION_LEN` :147 (post-exit length; `advance_guest_rip` computes rip+len :1309) | vendor-structural (NRIP vs len arithmetic) |
| NP root | `VMCB_CONTROL_NP_ENABLE` :79 + `N_CR3` :80 | `SECONDARY_ENABLE_EPT` :93 + `VMCS_CTRL_EPT_POINTER` :140 | parity-held concept |
| Link pointer | n/a (VMCB has none) | `VMCS_GUEST_VMCS_LINK_POINTER` :180 defined, **never written** | named — parked VMCS state (single-vendor) |

### (e) Entry contracts

| Element | SVM | VMX | Verdict |
|---|---|---|---|
| Entry stub | `svm_vmrun_stub` `svm.rs:1359` (naked: save 15 GPRs → VMSAVE gs:0 → load vmcb eax → `vmrun` → VMLOAD → restore + `SvmExitFrame` out) | `vmlaunch_entry` `vmx.rs:1231` (naked: save 15 GPRs → `vmlaunch` → `VMX_RETURN_RSP` save rsp → `vmresume_failed` path) | parity-held shape; VMX uncalled (→PG-17) |
| Exit stub | shared re-entry inside `svm_vmrun_stub` (post-vmrun tail → handler → `SvmExitFrame`) | `vmexit_stub` `vmx.rs:1163` (save `VmExitFrame` → `handle_vmexit` → restore or stop) | parity-held shape |
| Exit frame | `SvmExitFrame` `svm.rs:242` (15 GPRs) | `VmExitFrame` `vmx.rs:374` (15 GPRs, r15-first identical layout) | parity-held |
| Exit action | folded in `svm_vcpu_run` (decode→`VmExit`) | `VmExitAction` {Resume=0,Stop=1} `vmx.rs:364`; `handle_vmexit` :1151 reads context, serial-prints, **always Stop** | parity-gap-named (→PG-1) |
| Host-rip handoff | stub label address | `VMCS_HOST_RIP` = `vmexit_stub` (`configure_vmcs_host_state` :1013) | parity-held |
| KERNEL_GS_BASE | VMSAVE/VMLOAD area (auto: gs:0 save area) | **manual pair** `SAVED_KERNEL_GS_BASE` `vmx.rs:37–49` — F-E3-2: swapgs entry/exit + `IA32_KERNEL_GS_BASE` never inside VMCS host state | vendor-structural (carried disposition) |
| RFLAGS caveat | frame restore covers flags | **RFLAGS caller-clobbered across vmlaunch** (F-E3-2 record — callers must treat flags dead) | vendor-structural (named disposition) |

### (f) Second-level tables — NPT ↔ EPT

| Element | NPT (svm.rs) | EPT (vmx.rs) | Verdict |
|---|---|---|---|
| Perms type | `NptPerms` :359–428 — 8 `pub const fn` (r/w/x/rw/rx/wx/rwx) + `uc()` | `EptPerms` :302–350 — **identical 8+1 surface** | parity-held |
| Perm→bits | `pte_bits` :409 — USER gated on READ, `PWT|PCD` on uc, NX on !exec | `pte_bits` :329 — R/W/X + `MT` field on uc via `EPT_PERM_MEM_UC` bit63 abstract (:109) | parity-held contract; vendor-structural encoding (NX vs X-bit; UC via 2 leaf bits vs MT field) |
| Door-side perm map | `npt_perms_for` `vm.rs:906–924` | `ept_perms_for` `vm.rs:884–902` — **byte-identical match shape** (9 arms) | parity-held |
| Table cap | `MAX_NPT_TABLE_PAGES=192` :160 | `MAX_EPT_TABLE_PAGES=160` :232 | **divergent** — software budget, not silicon-shaped (→PG-12) |
| 4 KiB map/unmap | `map_4k` :448 / `unmap_4k` :456 | `map_4k` :506 / `unmap_4k` :665 | parity-held |
| Leaf install (incl. PS) | `map_leaf` :493 (PD-PS 2 MiB/PDPTE-PS 1 GiB via `NPT_PS`) | `map_leaf` :542 (`EPT_PS` :113) | parity-held (38-38.1 twin landed) |
| Leaf unmap | `unmap_leaf` :577 | `unmap_leaf` :619 | parity-held |
| Range walk | `map_range_4k` :619 — **`len==0` → `Err(NptError::BadAlignment)`** | `map_range_4k` :699 — **`len==0` → `Ok(())`** early | **divergent same-door verdict** (→PG-13) |
| Translate | `translate` :703 (PS early-exit) | `translate` :732 (PS early-exit) | parity-held |
| Root | `ncr3` :740 → `N_CR3` | `eptp` :793 → `EPT_POINTER` | parity-held |
| Flush primitive | `TLB_CONTROL` write (0x3 per entry :2130); `SVM_FEATURE_FLUSH_BY_ASID` probed-never-used | **none exists** — no `invept` instruction, no VMCS field; teardown refuses `"VMX EPT flush (INVEPT) is host-gated in A4"` `vm.rs:1149` vs SVM `"SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4"` :1155 | refusal **parity-held**; mechanism parity-gap (→PG-11) |

### (g) Intercept machinery

| Element | SVM | VMX | Verdict |
|---|---|---|---|
| Basic set | `set_intercepts_basic` `svm.rs:896` — MISC1 six bits (CPUID/HLT/IOIO/MSR/SHUTDOWN/VMRUN) | `configure_vmcs_execution_controls` `vmx.rs:1078` — pin=0, proc=HLT\|CPUID\|UNCOND_IO\|SECONDARY, sec=EPT\|UNRESTRICTED, exit=`HOST_ADDR_SPACE_SIZE`, entry=0, `EXCEPTION_BITMAP=0` :1114 | parity-held concept (both arm the same semantic set: hlt/cpuid/io/msr-eqv); VMX write path uncalled (→PG-17) |
| Exception bitmap | `VMCB_CONTROL_INTERCEPT_EXCEPTIONS` :66 (never armed) | `VMCS_CTRL_EXCEPTION_BITMAP` :124 (written 0 :1114 — **no exception exits**) | parity-held (both leave exceptions unintercepted today) |
| Interrupt window | MISC2 INTR\|NMI via `set_intr_intercepts` :948 (armed so host ticks exit → `ExternalInterrupt{vector}`); `SVM_V_INTR_MASKING` :137 **defined-never-used** (AVIC-class) | `VMCS_CTRL_PIN_BASED` written **0** (:1109) — no NMI/external-interrupt exiting; no interrupt-window reason encodings exist | parity-gap-named (→PG-10) |
| Per-MSR table | `SvmInterceptBitmaps` `svm.rs:1514–1604` — MSRPM 8 KiB order-1, 3 ranges × 0x2000 MSRs, 2 bits/MSR (`MSRPM_RANGE_BASES` [0,0xc0000000,0xc0010000] :1522); 4th range → `BadBitmap` refusal | **no MSR bitmap field**; door arm refuses `"per-MSR bitmap indexing not implemented in A2"` `vm.rs:1239`; staged list exists but **has no producer** (`staged_msr_intercepts` is only ever `Vec::new()`/`take`) | parity-gap-named — refused-not-staged (→PG-4) |
| Per-port table | IOPM 16 KiB order-2, **direction-blind** (`intercept_io_range` :1556–1567 — IN\|OUT share the bit) | **no IO bitmap fields**; `UNCOND_IO_EXITING` = all ports, both directions; door refuses `"per-I/O-port bitmap indexing not implemented in A2"` `vm.rs:1297`; `staged_io_intercepts` producer-less | parity-gap-named (→PG-4); both direction-blind (VMX structurally blinder — no selectivity) |
| Staged buffer | `VcpuObject::staged_{msr,io}_intercepts` `vm.rs:513–521` + `staged_inject` :521 + `take_staged_controls` :1325 (`#[allow(dead_code)]`, **zero callers**; run's ModelOnly arm reads fields raw :1410) | — | staged machinery dead on both sides (named state, →PG-4) |

### (h) Exit alphabets → the 16-variant `VmExit`

`VmExit` `vm.rs:381–400` — 16 variants, byte-frozen output
`VCPU_RUN_EXIT_*` = 1..=16 (`kernel/src/syscall/abi.rs:377–407` — the
freeze-watched edge). Vendor-shaped pair already in the alphabet:
`EptViolation{gpa,gva,access}` (Intel-shaped) vs `Npf{gpa,access}`
(AMD-shaped) — parity held by the taxonomy itself.

| Alphabet | Content | Verdict |
|---|---|---|
| SVM | `svm.rs` carries **7** `SVM_EXIT_*` consts :121–127 (CPUID 0x72/HLT 0x78/IOIO 0x7b/MSR 0x7c/SHUTDOWN 0x7f/NPF 0x400/INVALID=u64::MAX); `vm.rs` carries **12** `VM_SVM_EXIT_*` twins :1900–1925 (the 7 + EXCP window 0x40–0x5f + INTR 0x60/NMI 0x61/VINTR 0x64 — APM codes *not* const'd in svm.rs) | parity-held on SVM side; decode total |
| VMX | `vmx.rs` carries **6** `EXIT_REASON_*` consts :226–231 (CPUID 10/HLT 12/IO 30/RDMSR 31/WRMSR 32/EPT_VIOLATION 48) — the provisioned control surface can also raise un-named reasons: **0** (exception/NMI), **1** (external interrupt), **2** (triple fault), **28** (CR access — masked 0 today), **33/34/41** (entry failures/machine-check), **49** (EPT misconfig) | parity-gap-named (→PG-1/8/10) |
| Expected VmExit map (41.2's table) | 10→`Cpuid`, 12→`Halt`, 30→`Io` (qualification layout pinned :820–835), 31/32→`Msr`, 48→`EptViolation` (qual bits + gpa), 0→`Exception`/`ExternalInterrupt` split via `VM_EXIT_INTR_INFO`, 1→`ExternalInterrupt`, 2→`Shutdown`, unmapped/malformed→`Unknown{raw}` | authored in 41.2 — this census only names the reasons |

### (i) Decode symmetry

| Side | Surface | Verdict |
|---|---|---|
| SVM | `svm_exitcode_to_vmexit` `vm.rs:1962–2048` — **total** (host-exercised: 0..=0x500 sweep r29_4); IOIO malformed→`Unknown{raw}`; NPF access via exitinfo1[4,1]; excp vectors {8,10,11,12,13,14,17,21} carry error codes; INTR\|VINTR→`ExternalInterrupt{vector}`, NMI→vector 2 | total decode exists |
| VMX | `VmExitContext::read` `vmx.rs:807–818` (reason/qualification/instr_len/guest_rip/gpa) + `io_port`/`io_is_input`/`io_width` :820–835 — **no `VmExit` producer exists**; `handle_vmexit` :1151 prints + `Stop`; `vmx.rs` contains zero `VmExit::` references | **parity-gap-named — absent decode** (→PG-1, the phase's central row) |

### (j) Run gates

| Gate | SVM | VMX | Verdict |
|---|---|---|---|
| Shared latch gates (both) | `VcpuObject::run` :1346–1493 — `Dying` refusal, `Parked`-vs-`Entered` latch, `kick_pending`-at-entry→`VmExit::Kick`, `ModelOnly`→`Halt` scaffold, `resident_cpu`/`last_cpu`/`ever_entered` writes, currency records `result.is_ok()`-gated :1475 | (same arm) | parity-held |
| Capability gates | `MissingCapability("np")` :2097, `MissingCapability("nrips")` :2100 — **before any VMCB write** (ordering pinned r29_4) | none (refuses first) | parity-gap-named (→PG-2) |
| BSP-only gate | `cpu != 0` → `UnsupportedBackendFeature` :2109 | n/a | single-vendor (BSP-only run gate; VMX arm never reaches guest mode) |
| Enable gate | `ensure_bsp_host_svm` :2111 (VM_CR re-validate + EFER.SVME + HSAVE, idempotent) | none in arm (VMXON chain uncalled) | divergent reachability (→PG-17) |
| ASID gate | `provision_vcpu_state` pool bound `next_asid < caps.asid_count` → `VcpuTableFull` :1839–1843 | no analog (no VPID machinery) | parity-gap-named (→PG-14) |
| Bitmap gate | `provision_vm_state` `SvmInterceptBitmaps` alloc — OOM fail | no bitmaps exist | single-vendor |
| The refusal | `svm_vcpu_run` :2077–2201 — K-complete arm | **`Err("VMX vmlaunch is host-gated in A3")` :1452–1458** — fail-closed before any staged field is consumed | parity-gap-named (→PG-2) |

### (k) Injection

| Element | SVM | VMX | Verdict |
|---|---|---|---|
| Inject door | `inject_interrupt` :1178 → `inject_interrupt_vcpu` :1185–1213 — SVM arm writes `V_IRQ`+vector **live** into `INT_CTL` (:1191–1202; `V_INTR_MASKING` not armed — named) | Vmx arm sets `vcpu.staged_inject = Some(vector)` :1203–1207 — staged, **never consumed** (run refuses first; `VM_ENTRY_INTR_INFO` written 0 in provisioned controls :1121) | parity-gap-named (→PG-5) |
| At entry | per-entry `set_int_control(1<<8)` re-write :2143 + consume-after-exit :2189 | would-be `VM_ENTRY_INTR_INFO` write (no producer) | parity-gap-named |

### (l) Host-state save/restore

| Element | SVM | VMX | Verdict |
|---|---|---|---|
| Host save area | `MSR_VM_HSAVE_PA` (HSA) + VMSAVE/VMLOAD in the entry stub (auto-saves host KERNEL_GS_BASE/segments/EFER into gs:0 region) | 20 `VMCS_HOST_*` fields written by `configure_vmcs_host_state` :1013 (incl. F-E3-1 per-core TR-base fix) + **manual `IA32_KERNEL_GS_BASE` pair** :37–49 | parity-held concept; vendor-structural shape (HSA auto-save vs field-write + manual GS) |

### (m) Teardown

| Element | SVM | VMX | Verdict |
|---|---|---|---|
| vcpu detach | `VcpuObject::detach` :1577–1636 — Svm arm → `Ok(())` with the recorded **"there is no 'clear current VMCB' instruction"** comment :1624–1629 (never-ran fast path; ASID retired via §9.5 gmem flush — host-gated A4) | Vmx arm → `vmclear_instruction` :1620 (real instruction, `pub(crate)` `vmx.rs:1508`) — **unreachable today**: gated `ever_entered`, and VMX can never enter (run refuses) | divergent semantics; both effectively no-op (→PG-16) |
| Cross-CPU detach | shared `"not implemented in A4"` refusal | same | parity-held |
| Backend disable | **no `EFER.SVME` restore exists** — `enable_svme` is the only `write_msr(IA32_EFER` site (`svm.rs:1323`, `before \| EFER_SVME`) | `vmxoff_bsp` + `restore_bsp_controls_locked` exist — provisioned-uncalled | the plan's named gap vs parked machinery (→PG-17) |

## 5. The parity-gap census — 41.2's checklist (verbatim rows)

Every row where a side is absent, staged, or divergent. Severity
**P** = primary matrix subject (a cell 41.2 must produce evidence for),
**S** = secondary (recorded state; verify-by-source pin is enough).

| # | Sev | Gap | file:line | 41.2 action |
|---|---|---|---|---|
| PG-41-1-1 | P | **VMX decode absent** — no `VmExit` producer on the Intel path; `VmExitContext`+qualification decode exist but nothing maps reasons | `vmx.rs:807–835,1151`; cf. `vm.rs:1962` | author `vmx_reason→VmExit` model; extend record to cover reason-0 split |
| PG-41-1-2 | P | **VMX run arm is a refusal** — `"VMX vmlaunch is host-gated in A3"` vs K-complete `svm_vcpu_run` (np/nrips gates, per-entry VMCB writes, INTR-armed kick fold, BSP-only) | `vm.rs:1452–1458` vs `2077–2201` | matrix cell stays "not run — gated on silicon"; H pins assert the refusal text verbatim |
| PG-41-1-3 | P | **VMX guest-state authoring absent** — `Vmcs::new(revision_id)` only vs `VmcbPage::new_zeroed`+`set_guest_boot_real_mode`+ASID | `vm.rs:1830–1872`, `vmx.rs:461` | 41.2 names the `VMCS_GUEST_*` set the entry contract needs (the 54 defined fields); guest-state authoring remains 41.4/HW subject |
| PG-41-1-4 | P | **VMX intercept machinery absent** — no MSR/IO bitmap fields; intercept doors refuse `"…not implemented in A2"`; `staged_{msr,io}` producer-less; `take_staged_controls` dead | `vmx.rs:122–142` (field set), `vm.rs:1239,1297,1325` | pin the refusal texts; decode/map must not pretend staged exists |
| PG-41-1-5 | P | **VMX inject staged-only** — `staged_inject` produced, never consumed; `VM_ENTRY_INTR_INFO` zeroed | `vm.rs:1185–1213`; `vmx.rs:1121` | staged-vs-live verdict cell |
| PG-41-1-6 | S | **VMX pause staged-only** — `pause_pending` set; no live HLT-intercept path | `vm.rs:1502–1521` | verdict cell |
| PG-41-1-7 | P | **VMX register door refused** — `"vmx register door is host-gated"` on `reg_read`/`reg_write`; no VMCS field-name table for the 19-register set | `vm.rs:2378,2436` | 41.2 may need a VMCS-field map for the reg door — named, still out of mechanism |
| PG-41-1-8 | P | **`VMCS_RO_VM_EXIT_INTERRUPTION_INFO` 0x4404 absent** — reason-0 exception/NMI split + entry-failure error codes need it | `vmx.rs:144–148` (the RO set) | 41.2 must extend the record/encoding set — the map can't split reason 0 without it |
| PG-41-1-9 | S | **`VMCS_RO_GUEST_LINEAR_ADDRESS` 0x640a absent** — `EptViolation.gva` source (qual bit 7 validity) | `vmx.rs:144–148` | extend record if `gva` is to be populated (else `gva:None`) |
| PG-41-1-10 | P | **VMX interrupt-window absent** — `VMCS_CTRL_PIN_BASED` written 0, no NMI/ext-int exiting, no window fields; `ExternalInterrupt` variant has no VMX producer | `vmx.rs:1109`; cf. `svm.rs:948`, `vm.rs:2025–2028` | the vendor-shaped verdict row — `ExternalInterrupt` cell stays SVM-only |
| PG-41-1-11 | S | **INVEPT absent** — no flush primitive; teardown refuses verbatim (parity-held refusal) | `vm.rs:1130–1160` | K-parked cell; pin the identical refusal strings |
| PG-41-1-12 | P | **Budget divergence** — `MAX_NPT_TABLE_PAGES=192` vs `MAX_EPT_TABLE_PAGES=160`: same door, different capacity ceiling | `svm.rs:160`, `vmx.rs:232` | not vendor-structural — a software choice; matrix records the row honestly (a guest mapping shape legal on SVM can `TableFull` on EPT) |
| PG-41-1-13 | S | **`map_range_4k` len==0 divergent** — NPT `Err(BadAlignment)` vs EPT `Ok(())` | `svm.rs:619`, `vmx.rs:699` | verdict cell; door-level map_range callers pass len>0 always — low blast radius |
| PG-41-1-14 | P | **VPID never captured** — `IA32_VMX_EPT_VPID_CAP` read, only EPT bits consumed; no `VMCS_CTRL_VPID` encoding; SVM allocates ASIDs (`VcpuTableFull` bound) | `vmx.rs:864–879`; `vm.rs:1839` | matrix names the absent twin (VMX has no per-vcpu ID machinery — K/HW cell) |
| PG-41-1-15 | S | **VMX kick has no producer** — kick IPI leg is `hypervisor-svm`-only (`send_vcpu_kick_ipi`, vector 254); `kick_pending` fold exists in both arms but only SVM exits consume it | `vm.rs:1558–1565`, `smp.rs:2355–2373` | single-vendor row — the resident-kick mechanism is SVM-shaped (INTR intercept forces exit); VMX would need MTF/external exits |
| PG-41-1-16 | S | **Detach semantics diverge** — VMX arm runs real `vmclear` (unreachable while ever_entered=false); SVM arm = documented no-op | `vm.rs:1613–1631` | verdict cell |
| PG-41-1-17 | P | **VMX enable/disable provisioned-uncalled** — `init_bsp_vmxon`/`vmxoff_bsp`/`prepare_bsp_for_vmxon`/`configure_vmcs_{host,exec}`/`vmlaunch_entry`/`advance_guest_rip`/`take_staged_controls` all have **zero callers**; SVM's `ensure_bsp_host_svm` IS reachable | `vmx.rs:890–1330` | the named reachability state of every VMX primitive |
| PG-41-1-18 | S | **Probe staging diverges** — SVM double-validates (`validate_vm_cr` at probe AND first run); VMX's FEATURE_CONTROL re-check lives inside uncalled `prepare_bsp_for_vmxon` | `vm.rs:1674–1720`, `svm.rs:1458`, `vmx.rs:950` | verdict cell |

Vendor-structural divergences (named, **never defects**): VMCB
offset-packed ↔ VMCS sparse-encoded; HSA auto-save ↔ VMCS host fields +
manual `IA32_KERNEL_GS_BASE` (F-E3-2: RFLAGS caller-clobbered across
vmlaunch); `EXITCODE/EXITINFO{1,2}/EXITINTINFO` ↔ `VMCS_RO_*` shape;
`NRIP` ↔ `EXIT_INSTRUCTION_LEN` arithmetic; `TLB_CONTROL`/`FLUSH_BY_ASID`
↔ INVEPT (both host-gated anyway); `VMCB_CLEAN_BITS` ↔ no analog;
`VINTR`/`INT_CTL` ↔ `VM_ENTRY_INTR_INFO`; `NPT_PWT|PCD` UC leaf ↔
`EPT_PERM_MEM_UC` abstract bit; `Npf` ↔ `EptViolation` alphabet shape;
no VMCS CPL/DR6/CR2 fields ↔ VMCB offsets present.

## 6. Verdict summary (census counts)

| Metric | Count |
|---|---|
| Hypervisor `#[cfg]` decision points in `vm.rs` | **55** (22 vmx / 25 svm / 3 not-vmx / 4 not-svm / 1 not-common) |
| Total machine-counted decision points (incl. module/boot/IPI gates) | **61** |
| cfg-twin state enums | 3 (`VmBackendState`/`VcpuBackendState`/`GmemBackendState`) — each 3-variant {ModelOnly, Vmx, Svm} |
| `VmExit` variants / frozen `VCPU_RUN_EXIT_*` codes | 16 / 16 (contiguous 1..=16) |
| SVM exit consts (svm.rs) / twins (vm.rs) | 7 / 12 |
| VMX `EXIT_REASON_*` consts | 6 |
| VMCB control+save offsets | 21 + 23 |
| VMCS field encodings (ctrl/ro/guest/host) | 21 + 5 + 54 + 20 |
| Decode maps | 1 (SVM, total) + **0 (VMX — absent)** |
| Provisioned-uncalled VMX primitives | 7 (`init_bsp_vmxon`, `vmxoff_bsp`, `prepare_bsp_for_vmxon`, `configure_vmcs_host_state`, `configure_vmcs_execution_controls`, `vmlaunch_entry`, `advance_guest_rip`) + `take_staged_controls` |
| Parity-gap rows for 41.2 | **18** (9 primary / 9 secondary) |
| Vendor-structural divergences named | 11 classes |

## 7. Named gaps (for the record, not findings)

- **G-41-2 — `SVM_V_INTR_MASKING` dead**: defined `svm.rs:137`, never
  armed — the AVIC-class masking feature is named-absent, not a gap
  (matches `V_INTR_MASKING` never in `int_control` writes).
- **G-41-3 — hypervisor-only `probe_auto` is banner-grade**: `main.rs`
  :1369 panics on probe failure — a boot surface, not a door; the
  matrix's probes row means `probe_backend`, not this path.
- **G-41-4 — `hypervisor/backend.rs` `GuestExit`** (7-variant) is the
  pre-`VmExit` contract kept verbatim post-39.4; no door consumes it —
  recorded so 41.2 doesn't mistake it for a second alphabet.
- **G-41-5 — r29_4 already pins** the SVM-decode totality + ordering
  inside `svm_vcpu_run`; r41_1's pins assert the *census* (counts,
  absences, divergences), re-asserting the map's existence only where
  the census needs it.

## 8. Method

1. `grep -n '#\[cfg('` over `vm.rs`/`arch/`/`main.rs`/`smp.rs` — the
   61-point cfg decision census (counts re-pinned in `r41_1`).
2. Per-area source walk for each scope item (a)–(m): constants, enum
   variants, fn presence/absence, call-site census (`grep -rn` per fn —
   the provisioned-uncalled list is grep-verified, not assumed).
3. Diff-style twin checks: `ept_perms_for`/`npt_perms_for` arm shape,
   `NptPerms`/`EptPerms` method surface, `VmExit`↔`VCPU_RUN_EXIT_*`
   code map (executed in `r41_1`).
4. Absence claims are negative-greps with the affirmative remaining set
   named (`VMCS_RO_*`, `VMCS_CTRL_*` full lists checked for
   IO/MSR-bitmap/VPID/INTERRUPTION_INFO/LINEAR_ADDRESS members).
5. Zero mechanism edits — the mechanism is the subject under
   measurement, never touched (P41-R4).

## 9. Output

This brief (§4 tables + §5 checklist); `r41_1` structural+executed pins
asserting the census (cfg counts, enum arities, alphabet sizes, absence
claims, divergence literals); sidecar
`kernel/logs/solo-integration/r41-1-inventory.cmd.txt`; one ledger row
at END of `## Ledger` in `PLAN-PHASE41.md`.

## 10. Rules honored

- P41-R1 — census is grep-derived; every row carries file:line.
- P41-R2 — no freeze-watched file touched; `vm.rs` is amendment-free.
- P41-R4 — the mechanism was read, never edited.
- P41-R5 — doc+H lane: no silicon claims; K/HW cells stay parked.
- P41-R6 — pins are real exercised-or-structural, never `assert!(true)`.
- P41-R7 — branch `p41/1-inventory`, `phase41 41.1:` commits (≤2),
  sidecar convention, ledger append-at-END, no `cargo fmt --all`, no PR.
- Lane isolation — no touches to U12 / G-corr-2 / 39.6-corr / 39.8 sets
  (the sidecar is this lane's one `kernel/logs/` file per P41-R7).
