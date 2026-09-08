# R0.5 Common Virtualization ABI — design document

Status: **UNRATIFIED**  
Scope: design only; no implementation, no feature gates, no code changes.

This document unifies the Intel VMX and AMD SVM backends around a single
object model and operation set for a future VMM Ring-3 consumer. It is the
design input for `R0.5` on the `RING0_ROADMAP`.

### Source anchors

The mappings below are grounded in the existing backend implementations:

- VMX: `kernel/src/arch/x86_64/vmx.rs`
  - `VmxRegion` at line 385, `Vmcs` at line 398, `VmExitFrame` at line 469.
  - EPTP constants at lines 88-90 (`EPTP_WB`, `EPTP_4_LEVEL`, `EPTP_ENABLE_AD`).
  - `VMCS_CTRL_EPT_POINTER` at line 108 (`0x201a`).
  - `VMCS_GUEST_RSP` at line 168 (`0x681c`), `VMCS_GUEST_RIP` at line 169 (`0x681e`).
  - EPTP construction at line 1001, `eptp()` accessor at line 1120.
  - `handle_vmexit` at line 2952, RIP advance at line 3479.
  - Linux guest EPT validation at line 1713, VMCS write at line 2938.
- SVM: `kernel/src/arch/x86_64/svm.rs`
  - `SvmPage` at line 402 (non-Copy, `impl Drop` at line 409), `VmcbPage` at line 928.
  - `SvmExitFrame` at line 331, `VmcbSegment` at line 323.
  - `VMCB_CONTROL_INT_CTL` at line 74 (`0x060`), `VMCB_CONTROL_EXITCODE` at line 75 (`0x070`).
  - `VMCB_CONTROL_N_CR3` at line 80 (`0x0b0`), `VMCB_SAVE_RIP` at line 103 (`0x578`), `VMCB_SAVE_RSP` at line 104 (`0x5d8`).
  - `ncr3()` accessor at line 645, `set_nested_paging` at line 1051.
  - HSAVE allocation at line 386 (`ensure_hsave`), `write_vm_hsave_pa` at line 3568.
  - IOPM/MSRPM allocation at lines 728-729, Linux guest at lines 2060-2063.
- Architecture decision: `kernel/docs/ARCH-DECISION-2.md` (INV-SYM provider symmetry).
- Existing ADRs: `docs/ring0/decisions/ADR-0001` through `ADR-0005`.

---

## 1. Object model

### 1.1 `Vm`

A `Vm` is a capability-mediated container that owns the hardware context
required to run vCPUs and guest memory. There is at most one `Vm` per VMM
component instance.

| Property | Responsibility |
|---|---|
| `backend: VmmBackend` | `Vmx` or `Svm`; selected at creation from CPUID, never switched. |
| `vcpu_table: [Option<Vcpu>; MAX_VCPUS]` | vCPU ownership table; insertion order is creation order. |
| `guest_memory: GuestMemory` | One guest-memory object per `Vm`; maps physical backing to guest-physical addresses. |
| `iopm / msrpm (SVM) or VMCS exec controls (VMX)` | I/O and MSR intercept policy. |
| `irq_injection_state` | Pending virtual interrupts, vectors, and delivery flags. |
| `cap` | A capability consumed from the VMM's `DmaDomain` / `Device` grant (ADR-0005 least-privilege). |

Lifecycle states:

```text
Created -> Configured -> Running -> Paused -> Running -> TearingDown -> Destroyed
```

### 1.2 `Vcpu`

A `Vcpu` is the unit of execution. It is **not** shareable across `Vm`s.

| Property | VMX mapping | SVM mapping |
|---|---|---|
| execution context | `Vmcs` (`region: VmxRegion`) | `VmcbPage` (`vmcb: SvmPage`) |
| host save area | implicit VMCS host state | `hsave: SvmPage` (MSR `IA32_VM_HSAVE_PA`) |
| register frame | `VmExitFrame` | `SvmExitFrame` |
| run state | `vmlaunch` / `vmresume` | `vmrun` |
| instruction pointer | `VMCS_GUEST_RIP` | `VMCB_SAVE_RIP` |
| stack pointer | `VMCS_GUEST_RSP` | `VMCB_SAVE_RSP` |
| RAX shadow | implicit in guest `rax` | `VMCB_SAVE_RAX` |
| flags | `VMCS_GUEST_RFLAGS` | `VMCB_SAVE_RFLAGS` |
| control intercepts | pin/proc/secondary/exit/entry controls | `VMCB_CONTROL_INTERCEPT_*` and `NP_ENABLE` |

A `Vcpu` holds a reference to its parent `Vm` but does not own it; the `Vm`
owns the `Vcpu` table entry.

### 1.3 `GuestMemory`

`GuestMemory` describes the physical backing of a guest address space. It is
owned by the `Vm`.

| Property | VMX | SVM |
|---|---|---|
| page-table root | `Ept` (`pml4: PhysAddr`, `eptp: u64`) | `Npt` (`pml4: PhysAddr`, `ncr3: u64`) |
| permissions | `EptPerms` (`R|W|X`) | `NptPerms` (`R|W|X`) |
| map granularity | 4 KiB page (4-level) | 4 KiB page (4-level) |
| table tracker | `Vec<PhysAddr, MAX_EPT_TABLE_PAGES>` | `Vec<PhysAddr, MAX_NPT_TABLE_PAGES>` |
| dirty/accessed bits | optional (`EPTP_ENABLE_AD`) | optional |

### 1.4 Capability mediation

All three objects are reached through capabilities in the VMM's CSpace. The
kernel mints access rights from an existing device/IOMMU capability (broker S6
path). The common ABI exposes:

* `Vm` creation right — derived from a device capability with `vmm` right.
* `Vcpu` creation right — derived from a `Vm` capability.
* `GuestMemory` map/unmap right — derived from a `Vm` capability.
* `Run` / `Pause` right — derived from `Vcpu` capability.

This mirrors `ADR-0005` least-privilege: the VMM receives only the rights it
declares, and the kernel never grants blanket hypervisor privileges.

### 1.5 Lifecycle and teardown ordering law

```text
vCPUs -> VM -> memory mappings
```

Meaning:

1. All `Vcpu` objects must be destroyed (or at least parked) before the `Vm`
   hardware context is torn down.
2. The `Vm` context (`vmcs`/`vmcb`, `VmxRegion`/`SvmPage`, host save area) is
   freed before the `GuestMemory` page tables are unmapped.
3. `GuestMemory` unmaps all guest-physical → host-physical entries and returns
   table pages to the PMM last.

This ordering is required because a running vCPU may hold host-physical
references inside the nested-paging/second-level page tables; tearing down memory
while a vCPU can still generate an EPT/NPF exit is unsound. It composes with the
A1/A2/A3 teardown path already established in Phase 7.

---

## 2. Common operation set and backend mapping

### 2.1 Operation table

| Operation | Abstract contract | VMX concrete mechanism | SVM concrete mechanism |
|---|---|---|---|
| `Vm::create(backend_hint)` | Allocate VM context, probe capabilities (`vmx`/`svm`), fail if locked/disabled. | `vmxon` region with revision ID from `IA32_VMX_BASIC`; `VmxRegion`/`Vmcs` non-Copy. | Enable `EFER.SVME`; `MSR_VM_CR` check; allocate `SvmPage` for `VMCB` and `hsave`. |
| `Vm::destroy()` | Teardown in order: vCPUs, VM, memory. | `vmclear` (per-vCPU VMCS), `vmxoff`, free `Vmcs`/`VmxRegion`/`Ept` via `Drop` (vmx.rs:2456,3470). | `VMRUN` not repeated; free `VmcbPage`/`SvmPage`/`Npt`; **no `EFER.SVME` restore exists** — `enable_svme` (svm.rs:3551) sets it once for the session; teardown is `Drop` only. Recorded gap, see §8. |
| `Vcpu::create(vm, id)` | Allocate vCPU context and register frame. | `Vmcs::new(revision_id)`; configure host/guest state. | `VmcbPage::new_zeroed()`; set ASID, intercepts, host save. |
| `Vcpu::destroy(vcpu)` | Stop vCPU, free execution context. | `vmclear` on this vCPU's VMCS. | Free VMCB page; ASID retired. |
| `Vcpu::run()` | Enter guest until exit. | `vmlaunch` (first) / `vmresume`; `vmexit_stub` builds `VmExitFrame`. | `vmrun` with `vmcb_pa` and `host_save_pa`; `SvmExitFrame` populated. |
| `Vcpu::pause()` | Cause a controlled exit or prevent re-entry. | Inject `MTF` or set `ActivityState` to `HLT`; return `Pause` exit. | Set `VMCB_CONTROL_INTERCEPT_MISC1` to intercept `HLT`; return. |
| `GuestMemory::map(gpa, hpa, perms)` | Install one 4 KiB guest-physical mapping. | `Ept::map_4k(gpa, hpa, EptPerms)`; `eptp = pml4 | EPTP_WB | EPTP_4_LEVEL` with optional AD bits. | `Npt::map_4k(gpa, hpa, NptPerms)`; `ncr3()` written to `VMCB_CONTROL_N_CR3`. |
| `GuestMemory::unmap(gpa)` | Remove mapping. | Walk PML4/PDPT/PD/PT and zero leaf. | Walk PML4/PDPT/PD/PT and zero leaf. |
| `GuestMemory::map_range(gpa, hpa, len, perms)` | Install contiguous 4 KiB range. | `Ept::map_range_4k`. | `Npt::map_range_4k`. |
| `Vm::inject_interrupt(vector, level)` | Deliver a virtual interrupt to a vCPU. | `VMCS_CTRL_VM_ENTRY_INTR_INFO` with valid bit + vector; `TPR_THRESHOLD` for PPR. | `VMCB_CONTROL_INT_CTL` with `V_INTR` and vector; `V_IGN_TPR` / `V_INTR_PRIO` as needed. |
| `Vm::set_msr_intercept(msr, read, write)` | Intercept RDMSR/WRMSR for one MSR. | `MSR bitmap` in VMCS (1 KiB per CPU); `CPU_BASED_MSR_EXITING`. | `MSRPM_BASE_PA` + offset bit; `SVM_INTERCEPT_MSR` in `VMCB_CONTROL_INTERCEPT_MISC1`. |
| `Vm::set_io_intercept(port, size, in, out)` | Intercept IN/OUT. | `I/O bitmap A/B` in VMCS; `CPU_BASED_UNCOND_IO_EXITING`. | `IOPM_BASE_PA` bit + `SVM_INTERCEPT_IOIO` in `VMCB_CONTROL_INTERCEPT_MISC1`. |

### 2.2 Create/destroy/run/pause mapping

```text
VMX:
  create:  IA32_VMX_BASIC -> VmxRegion::new("vmxon", rev) -> vmxon
           VmxRegion::new("vmcs", rev) -> Vmcs
           Ept::new(caps) -> PML4 page
  destroy: vmclear (per vcpu) -> vmxoff -> drop VmxRegion -> drop Ept pages
  run:     vmlaunch/vmresume (guest CR3/EFER/segments set in VMCS)
  pause:   set VMCS_GUEST_ACTIVITY_STATE to HLT or inject MTF

SVM:
  create:  CPUID Fn8000_000A -> init_bsp_svm -> hsave SvmPage, VmcbPage
           Npt::new() -> PML4 page
  destroy: no explicit disable; drop VmcbPage -> drop hsave -> drop Npt pages
  run:     vmrun(vmcb_pa, host_save_pa, frame)
  pause:   set VMCB_CONTROL_INTERCEPT_MISC1.Hlt = 1
```

### 2.3 Memory map/unmap mapping

Both backends use a 4-level x86-64 page walk. The abstract layer stores:

* `pml4: PhysAddr` — root table.
* `table_pages: Vec<PhysAddr, MAX_*>` — intermediate and leaf tables for teardown.
* `perms: {R,W,X}` — mapped to `EptPerms` or `NptPerms`.

The root pointer is written to the hardware context at run time:

* VMX: `VMCS_CTRL_EPT_POINTER` (`0x201a`) = `eptp`.
* SVM: `VMCB_CONTROL_N_CR3` (`0x0b0`) = `ncr3`.

`EPTP_WB` (memory type 6) and `EPTP_4_LEVEL` (bits [5:3] = 3) correspond to the
SVM `Npt` default of WB and 4-level walk.

### 2.4 Interrupt injection mapping

| Mechanism | VMX field | SVM field |
|---|---|---|
| virtual interrupt vector | `VMCS_CTRL_VM_ENTRY_INTR_INFO[7:0]` | VMCB `int_vector` field (offset `0x64`, bits [7:0]); note `INT_CTL[7:0]` is `V_TPR` |
| valid/pending | `VMCS_CTRL_VM_ENTRY_INTR_INFO[31]` | `VMCB_CONTROL_INT_CTL[8]` (`V_IRQ`); `INT_CTL[31]` is `AVIC_ENABLE`, not a pending bit |
| type | fixed/external/etc. in bits [10:8] | `V_IGN_TPR` (bit 20) / `V_INTR_PRIO` (bits [19:16]); event injection also possible via `EVENTINJ` (offset `0xa8`) |
| task priority threshold | `VMCS_CTRL_TPR_THRESHOLD` (`0x401c`) | `VMCB_CONTROL_INT_CTL[7:0]` (`V_TPR`) — guest TPR shadow; `[19:16]` is the pending interrupt's priority |

The common layer passes `(vector, delivery, level)` and backend converts to the
encoding above.

---

## 3. Exit taxonomy

A unified exit is reported to the VMM component handler as:

```rust
pub enum VmExit {
    Halt,
    Io { port: u16, size: u8, write: bool, value: u64 },
    Msr { index: u32, write: bool, value: u64 },
    Cpuid { leaf: u32, subleaf: u32 },
    Exception { vector: u8, error_code: Option<u64> },
    EptViolation { gpa: u64, gva: Option<u64>, access: MemAccess },
    Npf { gpa: u64, access: MemAccess },
    Shutdown,
    InvalidInstruction,
    ExternalInterrupt { vector: u8 },
    Timer,
    NestedPagingFailure,
    Debug,
    Pause,
    Unknown { raw: u64 },
}
```

### 3.1 VMX-to-SVM exit mapping

| Unified exit | VMX `VMCS_RO_VM_EXIT_REASON` | SVM `VMCB_CONTROL_EXITCODE` |
|---|---|---|
| `Halt` | `0x000c` HLT (`EXIT_REASON_HLT`, vmx.rs:215) | `0x078` SVM_EXIT_HLT (svm.rs:203) |
| `Io` | `0x001e` IO_INSTRUCTION (`EXIT_REASON_IO_INSTRUCTION`, vmx.rs:216) | `0x07b` SVM_EXIT_IOIO (svm.rs:204) |
| `Msr` | `0x001f` RDMSR / `0x0020` WRMSR (vmx.rs:217-218) | `0x07c` SVM_EXIT_MSR (svm.rs:205) |
| `Cpuid` | `0x000a` CPUID (vmx.rs:214) | `0x072` SVM_EXIT_CPUID (svm.rs:202) |
| `Exception` | `0x0000` EXCEPTION_NMI (per SDM; kernel does not intercept today) | `0x040`–`0x05f` (exitcode = `0x40` + vector, AMD APM Vol.2 App.C) |
| `EptViolation` | `0x0030` EPT_VIOLATION / `0x0031` EPT_MISCONFIG (vmx.rs:219; misconfig not decoded today) | `0x400` SVM_EXIT_NPF (svm.rs:207) |
| `Shutdown` | `0x0002` TRIPLE_FAULT (no dedicated shutdown reason; SDM reason 2) | `0x07f` SVM_EXIT_SHUTDOWN (svm.rs:206) |
| `InvalidInstruction` | `0x0000` EXCEPTION_NMI with `#UD` set in the exception bitmap (reason `0x0006` is "other SMI", not #UD) | `0x046` (`0x40` + 6) |
| `ExternalInterrupt` | `0x0001` external interrupt (SDM; not intercepted today) | `0x060` SVM_EXIT_INTR (`0x061` is NMI) |
| `Pause` | `0x0028` PAUSE or `0x0025` MTF (SDM; not intercepted today) | `0x077` SVM_EXIT_PAUSE via `VMCB_CONTROL_INTERCEPT_MISC1` bit 23 (`SVM_INTERCEPT_PAUSE`, not defined in kernel today) |
| `Unknown` | any unhandled basic reason (vmx.rs `_` arm → `VmExitAction::Stop`) | `0xFFFFFFFFFFFFFFFF` (`SVM_EXIT_INVALID = u64::MAX`, svm.rs:208) |

The abstract handler does not interpret backend-private exit info fields
directly. It calls backend accessors:

* `exit.guest_rip()` -> `VMCS_GUEST_RIP` / `VMCB_SAVE_RIP`
* `exit.guest_gpa()` -> `VMCS_RO_GUEST_PHYSICAL_ADDRESS` / `VMCB_CONTROL_EXITINFO2` (NPF)
* `exit.qualification()` -> `VMCS_RO_EXIT_QUALIFICATION` / `VMCB_CONTROL_EXITINFO1`

### 3.2 Routing to component handler

```text
Vcpu::run()
   -> backend enters guest
   -> backend returns VmExitContext { reason, qualification, ... }
   -> decode() -> unified VmExit
   -> component handler(vcpu, vm, exit) -> VmExitAction::Resume / Stop / Inject
   -> backend applies injection/advance-rip if Resume
```

The VMM component is the consumer; the kernel backend is the provider. This
is consistent with `ARCH-DECISION-2` INV-SYM: the provider is swappable, the
consumer model is the same for VMX and SVM.

---

## 4. Backend-private boundary

The following remain internal to each backend and are **not** exposed in the
common ABI:

| Backend-private | VMX | SVM |
|---|---|---|
| Revision / version ID | `IA32_VMX_BASIC` bits [30:0] | `SvmRevision` from `CPUID Fn8000_000A EDX` |
| Feature control lock | `IA32_FEATURE_CONTROL` | `MSR_VM_CR` (`SVM_LOCK`, `SVMDIS`) |
| True controls | `IA32_VMX_TRUE_*_CTLS` | not applicable |
| Pin/proc/secondary/exit/entry control words | `VMCS_CTRL_PIN_BASED` etc. | `VMCB_CONTROL_INTERCEPT_*` |
| Host segment descriptor table images | `VMCS_HOST_*` | implicit in host `vmrun`/`vmsave` area |
| MSR bitmap layout | 4 KiB per-CPU (SDM: two 1 KiB read + two 1 KiB write bitmaps); **not allocated today** — RDMSR/WRMSR exit unconditionally (kernel defines no `CPU_BASED_MSR_EXITING` or bitmap fields) | `MSRPM_BASE_PA` 8 KiB region (`MSRPM_ORDER=1`, svm.rs:231) |
| I/O permission bitmap layout | VMX I/O bitmaps A/B: two 4 KiB pages (SDM); **not allocated today** — `CPU_BASED_UNCOND_IO_EXITING` (bit 24, vmx.rs:92) is used instead | SVM IOPM is 12 KiB architecturally (APM); the kernel allocates a 16 KiB order-2 block (`IOPM_ORDER=2`, svm.rs:230) |
| VM-exit instruction length | `VMCS_RO_VM_EXIT_INSTRUCTION_LEN` | `VMCB_CONTROL_NRIP` (next RIP) |
| VM-entry error | `VMCS_RO_VM_INSTRUCTION_ERROR` | `VMCB_CONTROL_EXITINFO1` / `EXITINFO2` |
| TSC offset / scaling | `VMCS_CTRL_TSC_OFFSET` | `VMCB_CONTROL_TSC_OFFSET` |
| ASID management | not applicable | `VMCB_CONTROL_ASID`, `VMCB_CONTROL_TLB_CONTROL` |
| VMCB clean bits | not applicable | `VMCB_CONTROL_CLEAN_BITS` |
| Guest PAT / EFER | `VMCS_GUEST_PAT`, `VMCS_GUEST_EFER` | `VMCB_SAVE_G_PAT`, `VMCB_SAVE_EFER` |
| VMCS link pointer | `VMCS_GUEST_VMCS_LINK_POINTER` | not applicable |
| Guest entry-state GDTR/IDTR limits (F-E3-3) | `VMCS_GUEST_GDTR_LIMIT`/`VMCS_GUEST_IDTR_LIMIT` = 0 at Linux entry | `VMCB_SAVE_GDTR.limit` = 0 / `VMCB_SAVE_IDTR.limit` = 0x3ff (`protected_flat32`) |
| Guest real-mode LDTR/TR attribute sets (F-E3-4) | LDTR marked unusable (AR bit 16) | LDTR present (`0x0082`), TR 16-bit busy (`0x0083`) |
| Host-state capture timing (F-E3-5) | VMCS host CR3/GDTR/IDTR written at configure today — see the revalidation contract below | implicit in the host `vmrun`/`vmsave` area |

**Entry-state harmonization note (F-E3-3/4, E3 audit 2026-09-06):** the
guest entry-state GDTR/IDTR limits and the real-mode LDTR/TR attribute
sets are **backend-private**, not harmonized. A Linux-compatible guest
loads its own descriptor tables and segment attributes at entry, so the
common ABI harmonizes only the architectural invariants (PE/PG state,
flat segments, CPL, entry RIP/RSP) — never these fields.

**Launch-time host-state revalidation contract (F-E3-5):** `Vcpu::run()`
must not rely on host state captured at `Vcpu::create`/configure time
unless configure→run is provably atomic. When the two are decoupled — a
launch issued from a running system — the backend re-captures or
revalidates the host CR3, GDTR/IDTR base+limit, and the host
interruptibility state at run time. Today's implementation is valid only
because configure→launch is immediate; the contract above is what a
non-atomic R0.5 caller must hold the backend to.

The common ABI exposes only enough state for a VMM to run a Linux-compatible
guest and handle device-model exits. Anything else is backend-private.

---

## 5. VMX-to-SVM state-save mapping table

| Abstract register | VMCS field encoding | VMCB save-area offset |
|---|---|---|
| RIP | `VMCS_GUEST_RIP` (`0x681e`) | `VMCB_SAVE_RIP` (`0x578`) |
| RSP | `VMCS_GUEST_RSP` (`0x681c`) | `VMCB_SAVE_RSP` (`0x5d8`) |
| RAX | implicit in `VmExitFrame.rax` | `VMCB_SAVE_RAX` (`0x5f8`) |
| RFLAGS | `VMCS_GUEST_RFLAGS` (`0x6820`) | `VMCB_SAVE_RFLAGS` (`0x570`) |
| CR0 | `VMCS_GUEST_CR0` (`0x6800`) | `VMCB_SAVE_CR0` (`0x558`) |
| CR3 | `VMCS_GUEST_CR3` (`0x6802`) | `VMCB_SAVE_CR3` (`0x550`) |
| CR4 | `VMCS_GUEST_CR4` (`0x6804`) | `VMCB_SAVE_CR4` (`0x548`) |
| EFER | `VMCS_GUEST_EFER` (`0x2806`) | `VMCB_SAVE_EFER` (`0x4d0`) |
| CS selector/limit/base/AR | `VMCS_GUEST_CS_*` (`0x0802/0x4802/0x6808/0x4816`) | `VMCB_SAVE_CS` (`0x410`) |
| DS, ES, FS, GS, SS, TR, LDTR | analogous `VMCS_GUEST_*` fields | `VMCB_SAVE_DS` etc. |
| GDTR base/limit | `VMCS_GUEST_GDTR_BASE/LIMIT` | `VMCB_SAVE_GDTR` (`0x460`) |
| IDTR base/limit | `VMCS_GUEST_IDTR_BASE/LIMIT` | `VMCB_SAVE_IDTR` (`0x480`) |
| DR6 | **no guest-DR6 VMCS field exists** (SDM); exit-time debug state via `VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS` (`0x6822`) | `VMCB_SAVE_DR6` (`0x568`) |
| DR7 | `VMCS_GUEST_DR7` (`0x681a`) | `VMCB_SAVE_DR7` (`0x560`) |
| CPL | implicit in `CS AR` | `VMCB_SAVE_CPL` (`0x4cb`) |

### 5.1 EPTP vs NCR3

| Property | VMX `VMCS_CTRL_EPT_POINTER` | SVM `VMCB_CONTROL_N_CR3` |
|---|---|---|
| location | `0x201a` | `0x0b0` |
| format | `[51:12]` PML4 PFN, bit 6 AD, bits [5:3] 4-level, bits [2:0] WB | `[51:12]` PML4 PFN, lower bits reserved |
| cacheability | `EPTP_WB` = 6 | default WB (guest PAT controls) |

### 5.2 VMX exit reason vs SVM exit code

| Unified class | VMX basic reason | SVM exit code (hex) |
|---|---|---|
| Exception / NMI | `0x0000` | `0x040`–`0x05f` (`0x40` + vector) |
| External interrupt | `0x0001` | `0x060` (INTR; `0x061` = NMI) |
| Triple fault | `0x0002` | `0x07f` (SHUTDOWN covers triple fault) |
| INIT signal | `0x0003` | `0x063` exists per APM (unmapped by design) |
| SIPI | `0x0004` | N/A (no SVM SIPI exit) |
| IO SMI | `0x0005` | `0x062` (SMI; `0x07e` is FERR_FREEZE) |
| Other SMI | `0x0006` | `0x062` (same SMI code) |
| HLT | `0x000c` | `0x078` |
| INVD | `0x000d` | `0x076` (unmapped by design) |
| INVLPG | `0x000e` | `0x079` (INVLPGA `0x07a`; unmapped by design) |
| RDPMC | `0x000f` | `0x06f` (unmapped by design) |
| RDTSC | `0x0010` | `0x06e` (RDTSC) / `0x087` (RDTSCP); `0x073`/`0x074` are RSM/IRET |
| RSM | `0x0011` | `0x073` (unmapped by design) |
| VMCALL / VMMCALL | `0x0012` | `0x081` (VMMCALL; `0x076`/`0x077` are INVD/PAUSE) |
| VMCLEAR / VMLOAD | `0x0013` / `0x0014` | VMCLEAR is VMX-only; SVM analogues: VMRUN `0x080`, VMLOAD `0x082`, VMSAVE `0x083` |
| CPUID | `0x000a` | `0x072` |
| MSR | `0x001f` / `0x0020` | `0x07c` |
| IO | `0x001e` | `0x07b` |
| MWAIT | `0x0024` | `0x08b` (MWAIT) / `0x08c` (MWAIT_COND); `0x08a` is MONITOR |
| MONITOR | `0x0027` | `0x08a` |
| PAUSE | `0x0028` | `0x077` |
| EPT violation | `0x0030` | `0x400` (NPF) |
| EPT misconfig | `0x0031` | N/A |
| VMX-preemption timer | `0x0034` | N/A |
| WBINVD | `0x0036` | `0x0089` |
| XSETBV | `0x0037` | `0x008d` |
| Nested page fault | N/A (handled as EPT) | `0x400` |
| Shutdown | `0x0002` (triple fault; `0x0007` is interrupt-window) | `0x07f` |
| Invalid | any unhandled | `0xFFFFFFFFFFFFFFFF` (`SVM_EXIT_INVALID = u64::MAX`, svm.rs:208) |

---

## 6. Out of scope

The following are explicitly out of scope for R0.5 and are deferred to later
phases:

* **Implementation.** This is a design document; no `Vm`, `Vcpu`, or
  `GuestMemory` Rust structs are created or modified by this phase.
* **Migration.** Live migration, save/restore, and checkpoint formats are not
  defined.
* **Device models.** VirtIO, UART, PCI, and IOMMU device emulations remain
  backend-private or driver-domain concerns.
* **Nested virtualization.** VMX unrestricted guest and SVM nested paging are the
  only supported modes; nested VT-x/SVM is excluded.
* **Hotplug.** vCPU and memory hot-add/remove are excluded.
* **SMP guest scheduling.** The ABI is per-vCPU; scheduling policy lives in the
  VMM component.
* **Security claims.** No Tier-1 isolation proof is asserted; R0.11 handles
  security hardening.

---

## 7. Ratification checklist

R0.5 is ratified when:

- [ ] Architect/owner reviews and approves this document.
- [ ] VMX and SVM maintainers confirm the field/offset mappings are accurate.
- [ ] Capability-mediated `Vm`/`Vcpu`/`GuestMemory` creation rights are defined
      in `veridian-shared` or a policy note.
- [ ] Teardown ordering law is merged into the A1/A2/A3 destruction path.
- [ ] A minimal host test or type skeleton proves the abstract `VmExit` enum can
      be decoded from both backends without changing kernel code.
- [ ] The `VmExit` taxonomy covers all exits required by the Linux boot smoke.
- [ ] No new syscalls, capability types, feature gates, or implementation code
      are added before ratification.

Until all items are checked, this document remains **UNRATIFIED**.

### 7.1 Checklist disposition table (Phase 12 step 12.7)

Implementer-supplied evidence per item — the implementer supplies the
disposition, **the architect renders the verdict** and checks the boxes.

| Checklist item | Phase-12 evidence | Disposition |
|---|---|---|
| Architect/owner review + approval | — | **UNMET** — the architect's action; no implementer evidence can satisfy it. |
| VMX/SVM maintainers confirm mappings | §8.1 per-row audit vs `vmx.rs`/`svm.rs` + SDM/APM/KVM refs (12.2, `12.2-b1-*.cmd.txt`) | **EVIDENCE SUPPLIED** — every `?` resolved; owner confirmation pending. SVM rows are code-level verified only (host-gated, F-12-5). |
| Capability-mediated creation rights defined | `shared/src/r05_vm_policy.rs` (12.4) | **MET** — doc-level policy note over the existing `CapRights` vocabulary; no new cap types/syscalls. |
| Teardown ordering merged into A1/A2/A3 path | §8.4 composition audit (12.4) | **UNMET** — merging is implementation (forbidden pre-ratification); the audit names exactly where it composes and the five gaps G-B3-1..G-B3-5. |
| Host test/skeleton: `VmExit` decodes from both backends without kernel change | `r05_vmexit_decode.rs` — pure decode-model (backend types not host-reachable; honest form), 6 tests green (12.3) | **MET** |
| Taxonomy covers all Linux-smoke exits | §8.3 coverage table (12.3) | **MET with named note** — every emitted exit maps; `SVM_EXIT_INVALID` is a `run()` error outside the taxonomy (recorded, not a coverage hole); 7 never-emitted variants enumerated. |
| No new syscalls/cap types/feature gates/implementation code | Phase-12 diff audit | **MET** — the only code change was `init/src/loader.rs` (12.1, userland retry-cursor; not virtualization code). Zero kernel virtualization implementation added. |

### 7.2 Architect verdict (2026-09-08, rendered on the §7.1 evidence)

**Verdict: UNRATIFIED — HOLD, with a named path.** The document is not
ratified at this review.

Dispositions taken on the evidence:

- Items *capability-rights policy note*, *VmExit decode skeleton*,
  *taxonomy coverage*, and *no pre-ratification implementation* are
  **accepted as MET**.
- Item *mapping confirmation* is **accepted as EVIDENCE SUPPLIED**: the
  §8.1 per-row audit resolved every uncertainty mark against
  `vmx.rs`/`svm.rs` plus the SDM/APM/KVM references, with corrections
  applied in place. The SVM rows are code-level verified only (F-12-5 —
  host-gated AMD runtime); that limitation is recorded, not waived.
- Item *teardown ordering merged into the A1/A2/A3 path* is **UNMET —
  and is the blocking item**. The §8.4 audit shows this is not merely
  implementation pending: gaps G-B3-2 (no running-vCPU analogue to the
  TCB-still-inside preflight — a vCPU-active check or stop handshake is
  an *unspecified mechanism*), G-B3-3 (no guest-root liveness gate
  equivalent to the CR3 activity test), G-B3-4 (per-Vm hardware teardown
  and an SVME restoration policy are undecided), and G-B3-5 (delegated
  `GuestMemory` outliving parent teardown — the cross-CSpace ordering
  semantics are undefined) are **design-level gaps in §1.5 itself**, not
  missing code. Ratifying an ABI whose lifecycle ordering law cannot yet
  be expressed in the kernel's teardown model would bless a contract the
  current machinery cannot honor.
- Item *architect/owner approval* is **declined this round** — approval
  follows the §1.5 resolution below.

**Named path to ratification:** a Phase-13 design step resolves the G-B3
gaps at design level — amending §1.5 or adding a teardown-protocol
section that specifies the vCPU-active stop handshake, the guest-root
liveness gate, the per-Vm hardware teardown + SVME policy, and the
delegation-scoped ordering semantics. Once that design lands, the
verdict is re-rendered on the amended document. No other checklist item
is expected to change state.

This verdict does not reopen any Phase-12 evidence row; it binds only
the two open items above.

---

## 8. Backend mapping audit (Phase 12 step 12.2, 2026-09-08)

Method: every `?`-marked and uncertain row of §2, §3.1, §4, §5, and §5.2 was
checked against the kernel backends (`kernel/src/arch/x86_64/vmx.rs`,
`kernel/src/arch/x86_64/svm.rs`) and, where the kernel does not implement a
mechanism, against Intel SDM Vol. 3C Appendix C (basic VM-exit reasons) and
AMD APM Vol. 2 Appendix B/C (VMCB layout, SVM exitcodes). Verdicts: VERIFIED
(matches kernel and/or architecture reference), CORRECTED (row updated in
place), RECORDED (design-level claim the kernel does not implement yet —
mechanism verified against the architecture reference). **No row is
audit-blocking.**

### 8.1 Row verdicts

| Doc row | Verdict | Resolution / anchor |
|---|---|---|
| §2.1 `Vm::create` | VERIFIED | `IA32_VMX_BASIC`=0x480 read → `revision_id` (vmx.rs:61,2336); `VmxRegion`/`Vmcs` write revision + readback (vmx.rs:403,416,937-944); SVM `MSR_VM_CR`/`VM_CR_SVM_LOCK`/`SVMDIS` + `EFER_SVME` (svm.rs:49,52-53,3551). |
| §2.1 `Vm::destroy` VMX | VERIFIED w/ note | `vmclear` + `vmxoff` + region `Drop` confirmed (vmx.rs:2456,3470,3744); `vmptrld` is used to *load* the VMCS (vmx.rs:2457,3765), not as a teardown step — the cell's "vmptrld clear" is a sequence label, not a separate call. |
| §2.1 `Vm::destroy` SVM | CORRECTED | `restore EFER.SVME?` resolved: **no** — there is no `svm_disable` path; `Drop` frees pages only (svm.rs:410,673). Gap recorded in §2.1 cell. |
| §2.1 `Vcpu::create` | VERIFIED | `Vmcs::new(revision_id)` (vmx.rs:973); `VmcbPage` zeroed + intercepts + ASID (svm.rs:928,1021-1025). |
| §2.1 `Vcpu::destroy` | VERIFIED | `vmclear` per-VMCS (vmx.rs:2456,2562); VMCB page freed via `Drop` (svm.rs:410). |
| §2.1 `Vcpu::run` | VERIFIED | `vmlaunch`/`vmresume` stubs + `VmExitFrame` (vmx.rs:3383,3422,3362,487); `vmrun` + `SvmExitFrame` (svm.rs:3588,331). |
| §2.1 `Vcpu::pause` | RECORDED | Mechanisms verified vs references — VMX `VMCS_GUEST_ACTIVITY_STATE` (`0x4826`, vmx.rs:165) and MTF/PAUSE exits (SDM reasons 37/40); SVM `SVM_INTERCEPT_HLT` (misc1 bit 24, svm.rs:110). No pause path implemented today. |
| §2.1 `GuestMemory::map`/`map_range` | VERIFIED | `Ept::map_4k`/`map_range_4k`/`eptp` (vmx.rs:1035,1058,1138); `Npt::map_4k`/`map_range_4k`/`ncr3` (svm.rs:533,537,645); `VMCS_CTRL_EPT_POINTER` write (vmx.rs:2980); `set_nested_paging` → `VMCB_CONTROL_N_CR3` (svm.rs:1051). |
| §2.1 `GuestMemory::unmap` | RECORDED | No unmap function exists in either backend today — design-level claim only. |
| §2.1 `inject_interrupt` | RECORDED | `VMCS_CTRL_VM_ENTRY_INTR_INFO` (`0x4016`, vmx.rs:121,2968) and `VMCB_CONTROL_INT_CTL`/`SVM_V_INTR_MASKING` (svm.rs:74,218,1047,1459) exist; no generic injection API — the SVM Linux path does inject the timer IRQ via `VMCB_CONTROL_EVENTINJ` (`0xa8`) on HLT wake (svm.rs:2776-2777). |
| §2.1 `set_msr_intercept` | RECORDED | SVM: `MSRPM_BASE_PA`=`0x048` + `SVM_INTERCEPT_MSR`=misc1 bit 28 (svm.rs:70,112) — VERIFIED. VMX: no MSR bitmap allocated; RDMSR/WRMSR exit unconditionally (no `CPU_BASED_MSR_EXITING` in kernel). |
| §2.1 `set_io_intercept` | VERIFIED (SVM) / RECORDED (VMX) | SVM `IOPM_BASE_PA`=`0x040` + `SVM_INTERCEPT_IOIO`=misc1 bit 27 (svm.rs:69,111). VMX uses `CPU_BASED_UNCOND_IO_EXITING`=bit 24 (vmx.rs:92) — unconditional, no A/B bitmaps allocated. |
| §2.4 vector / pending / prio rows | CORRECTED | VMCB `int_ctl` layout per APM/KVM: `V_TPR`[7:0], `V_IRQ` bit 8, `V_INTR_PRIO`[19:16], `V_IGN_TPR` bit 20, `V_INTR_MASKING` bit 24, `AVIC_ENABLE` bit 31; the vector lives in the `int_vector` field (offset `0x64`). Rows updated in place. |
| §3.1 `Halt` | CORRECTED | `0x0001`→`0x000c` (HLT=12, `EXIT_REASON_HLT`, vmx.rs:215). |
| §3.1 `Io` | VERIFIED | `0x001e` = reason 30 (`EXIT_REASON_IO_INSTRUCTION`, vmx.rs:216); the self-answering note removed. |
| §3.1 `Exception` | CORRECTED | SVM range `0x060–0x06f`→`0x040–0x05f` (APM: exitcode = `0x40`+vector; `0x60` is INTR). |
| §3.1 `Shutdown` | CORRECTED | VMX `0x0004`→`0x0002` triple fault (SDM reason 2; `0x0004` is SIPI). |
| §3.1 `InvalidInstruction` | CORRECTED | VMX `0x0006`→`0x0000` via exception bitmap (reason 6 = "other SMI"); SVM `0x006`→`0x046` (`0x40`+6). |
| §3.1 `ExternalInterrupt` | VERIFIED | VMX `0x0001`, SVM `0x060` (INTR) — both correct per SDM/APM; `?` resolved. Not intercepted today. |
| §3.1 `Pause` | CORRECTED | VMX `0x0040`→`0x0028` PAUSE / `0x0025` MTF; SVM exitcode `0x077` added. |
| §3.1 `Unknown` | CORRECTED | `0xFFFFFFFF`→`0xFFFFFFFFFFFFFFFF` (`SVM_EXIT_INVALID = u64::MAX`, svm.rs:208). |
| §4 MSR bitmap | CORRECTED | `1 KiB`→4 KiB (SDM: two read + two write 1 KiB bitmaps); kernel allocates none (unconditional MSR exiting). SVM MSRPM 8 KiB VERIFIED (svm.rs:231). |
| §4 IOPM layout | CORRECTED | Architectural IOPM is 12 KiB (APM); kernel allocates 16 KiB order-2 (svm.rs:230,728). VMX A/B bitmaps are two 4 KiB pages (SDM); not allocated today. |
| §5 register rows (RIP/RSP/RFLAGS/CR0/CR3/CR4/EFER/CS/GDTR/IDTR/DR7/CPL/RAX) | VERIFIED | All encodings match kernel constants: VMX `0x681e/0x681c/0x6820/0x6800/0x6802/0x6804/0x2806/0x0802+0x4802+0x6808+0x4816/…/0x681a`; SVM `0x578/0x5d8/0x570/0x558/0x550/0x548/0x4d0/0x410/0x460/0x480/0x560/0x4cb/0x5f8` (vmx.rs:138-191, svm.rs:85-107). |
| §5 DR6 | CORRECTED | No guest-DR6 VMCS field exists (SDM); kernel defines `VMCS_GUEST_DR7`=`0x681a` only (vmx.rs:185); exit-time debug state via `VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS` (`0x6822`, vmx.rs:189). `?` resolved. |
| §5.1 EPTP/NCR3 | VERIFIED | `0x201a`/`0x0b0` (vmx.rs:126, svm.rs:80); `EPTP_WB=6`, `EPTP_4_LEVEL=3<<3`, `EPTP_ENABLE_AD=1<<6` (vmx.rs:106-108). |
| §5.2 implemented exits (CPUID/HLT/IO/MSR/EPT-viol/EPT-miscfg/triple-fault/invalid) | VERIFIED | Kernel constants: VMX 10/12/30/31/32/48 (vmx.rs:214-219); SVM `0x072/0x078/0x07b/0x07c/0x07f/0x400/u64::MAX` (svm.rs:202-208). `0x0031` misconfig per SDM (not decoded today). |
| §5.2 unused VMX reasons ≥33 | CORRECTED | Systematic decimal-written-as-hex error: MWAIT `0x0036`→`0x0024`, MONITOR `0x0039`→`0x0027`, PAUSE `0x0040`→`0x0028`, preempt-timer `0x0032`→`0x0034`, WBINVD `0x0054`→`0x0036`, XSETBV `0x0055`→`0x0037`; IO-SMI `0x005b`→`0x0005`, other-SMI `0x005c`→`0x0006`, shutdown `0x0007`→`0x0002` (`0x0007` is interrupt-window). |
| §5.2 SVM codes (INTR/INIT/INVD/INVLPG/RDPMC/RDTSC/RSM/VMMCALL/VMLOAD/MWAIT/MONITOR/PAUSE/WBINVD/XSETBV/SMI) | CORRECTED | Re-derived from APM App.C: INTR `0x060` (not `0x061`), SMI `0x062` (not `0x07e`=FERR_FREEZE), RDTSC `0x06e`/RDTSCP `0x087` (not `0x073/0x074`=RSM/IRET), VMMCALL `0x081` (not `0x076/0x077`=INVD/PAUSE), VMLOAD `0x082`/VMSAVE `0x083`/VMRUN `0x080`, MWAIT `0x08b`/MWAIT_COND `0x08c` (not `0x08a`=MONITOR), PAUSE `0x077` (not `0x085`=CLGI), WBINVD `0x089` (not `0x00ff`), XSETBV `0x08d` (not `0x0087`=RDTSCP); INIT `0x063`, INVD `0x076`, INVLPG `0x079`, RDPMC `0x06f`, RSM `0x073` exist and are unmapped by design. |

### 8.2 Audit findings (recorded, not fixed)

* **F-12-1** — SVM teardown leaves `EFER.SVME` set (no `svm_disable` path;
  svm.rs:3551 enable only). Once any SVM guest session runs, SVME remains
  enabled for the rest of the boot. Acceptable for today's smoke scope; a
  `Vm::destroy` implementation must decide whether SVME restore is required.
* **F-12-2** — kernel SVM intercept bit positions VERIFIED against APM word-3
  numbering (CPUID=18, HLT=24, IOIO=27, MSR=28, SHUTDOWN=31 in `misc1`;
  VMRUN=bit 0 of `misc2`, written as bit 32 of the u64 at offset `0x00C`).
  The audit initially suspected a +4 shift; the flat intercept index (96+bits)
  in the authoritative layout resolves to the kernel's values — no defect.
* **F-12-3** — anchor drift: `handle_vmexit` is at vmx.rs:2994 (doc cited
  ~2952); `VmExitContext::read` at 2298; `VmxRegion`/`Vmcs`/`VmExitFrame` at
  403/416/487; `eptp()` at 1138; `SvmExitSnapshot`/`record_exit` at
  svm.rs:~839/2533. Section-§1 anchors were written against an earlier
  revision; symbol names remain accurate.
* **F-12-4** — no `unmap` in either backend and no VMX MSR/I-O bitmap
  allocations: the §2.1 unmap/intercept-granularity rows are design-level.
* **F-12-5** — all SVM-side verification is code-level only: no AMD host
  evidence exists in this environment (TCG-only). Hardware behaviour of the
  SVM paths stays host-gated, as recorded in the Phase-11.5 contract.

### 8.3 `VmExit` coverage on the Linux-smoke path (Phase 12 step 12.3)

Every exit each backend can emit on the Linux-smoke paths and its unified
mapping (dispatch anchors: `handle_vmexit` vmx.rs:2994-3168; SVM run loop
svm.rs:2753-2820):

| Backend emit | Backend constant | Unified `VmExit` |
|---|---|---|
| VMX `0x000a` CPUID | `EXIT_REASON_CPUID` (vmx.rs:214) | `Cpuid { leaf, subleaf }` |
| VMX `0x000c` HLT | `EXIT_REASON_HLT` (vmx.rs:215) | `Halt` (kernel stops) |
| VMX `0x001e` IO | `EXIT_REASON_IO_INSTRUCTION` (vmx.rs:216) | `Io { port, size, write, value }` via `PortIoExit::decode` |
| VMX `0x001f`/`0x0020` MSR | `EXIT_REASON_RDMSR`/`WRMSR` (vmx.rs:217-218) | `Msr { index, write, value }` |
| VMX `0x0030` EPT violation | `EXIT_REASON_EPT_VIOLATION` (vmx.rs:219) | `EptViolation { gpa, access }` |
| VMX any other reason | `_` arm (vmx.rs:3153) | `Unknown { raw }` (log + Stop) |
| SVM `0x072` CPUID | `SVM_EXIT_CPUID` (svm.rs:202) | `Cpuid` |
| SVM `0x078` HLT | `SVM_EXIT_HLT` (svm.rs:203) | `Halt` (+ timer-IRQ wake via `EVENTINJ`, svm.rs:2776) |
| SVM `0x07b` IOIO | `SVM_EXIT_IOIO` (svm.rs:204) | `Io` via `SvmIoioExit::decode` (svm.rs:890) |
| SVM `0x07c` MSR | `SVM_EXIT_MSR` (svm.rs:205) | `Msr` |
| SVM `0x400` NPF | `SVM_EXIT_NPF` (svm.rs:207) | `Npf { gpa, access }` (`gpa` = EXITINFO2) |
| SVM `0x07f` SHUTDOWN | `SVM_EXIT_SHUTDOWN` (svm.rs:206) | `Shutdown` |
| SVM `u64::MAX` INVALID | `SVM_EXIT_INVALID` (svm.rs:208) | **not a guest exit** — VMRUN entry failure; surfaces as a `run()` error to the VMM (named gap: the taxonomy has no `EntryFailed` variant) |
| SVM any other exitcode | `_` arm (svm.rs:2808) | `Unknown { raw }` |

Taxonomy variants **not emitted** on the smoke path today (named, not
hidden): `Exception`, `InvalidInstruction`, `ExternalInterrupt`, `Timer`,
`NestedPagingFailure` (distinct from `EptViolation`), `Debug`, `Pause` —
no exception/interrupt/debug intercepts are configured, the periodic tick
piggybacks on `Halt` (SVM) or would need the preemption-timer exit
(`0x0034`) on VMX, and no pause path exists. These are ABI surface for a
future implementation phase, not decode gaps.

Decode proof: `kernel/tests/r01a-host/src/r05_vmexit_decode.rs` — pure
decode-model over the captured field layout (backend record types are not
host-reachable; the honest form). 6 host tests green: per-backend smoke
coverage, cross-backend parity, I/O golden vectors, unknown classification,
audited-constants guard.

### 8.4 Teardown-ordering composition audit (Phase 12 step 12.4)

The §1.5 ordering law — **vCPUs → VM → memory** — audited against the
existing A1/A2/A3 teardown machinery.

**Existing path.** `SYS_PROCESS_EXIT` (syscall/mod.rs:1044) deletes every
sibling thread on the VSpace first (a `Running` sibling refuses fail-closed,
zero mutation), records the pending exit **before** any destruction, then
`destroy_cspace` (cap/space.rs:1492) revokes CDT nodes, clears slots, refuses
if a `Tcb` cap remains inside, and frees unreferenced objects **untypeds
first** (their ranges cover retyped children — free-before-parent is
structurally impossible). The thread then blocks `Inactive` forever; the
post-switch reaper (`PENDING_EXIT_VSPACES`, scheduler.rs:3205,3238) destroys
the recorded VSpace only once it is no longer the active CR3 (retry
discipline), then frees the TCB.

**Where the law composes.** The cap-mediated model already routes every
Vm-family cap through CDT revocation in `destroy_cspace` phase 2, and the
phase-3 candidates loop is a single point where object-type ordering can be
imposed — the untypeds-first pass is the precedent for an ordered
vCPU→VM→memory pass. Revocation-before-free and unreferenced-only-free
(space.rs:1577,1601) are already the law.

**Where it cannot express the ordering today (named gaps for the R0.5
implementation phase — not in-scope fixes):**

* **G-B3-1** — `destroy_cspace` frees candidates in slot order with only
  untypeds ordered first. There is no per-type ordering hook where
  vCPU→VM→memory could be expressed; the implementation phase needs an
  ordered free pass for the new object kinds.
* **G-B3-2** — the "TCB still inside" preflight (space.rs:1550) has no
  running-vCPU analogue: a `Vcpu` is not a scheduler `Tcb`, so nothing
  prevents `Vm` teardown while a vCPU is runnable on another pCPU. The
  sibling-Running refusal (syscall/mod.rs:1062-1090) is the precedent; the
  vCPU version needs a vCPU-active check or stop handshake.
* **G-B3-3** — the reaper's activity test is a CR3 test
  (`destroy_vspace` refuses while the root is the active CR3,
  scheduler.rs:3255-3262). Guest EPT/NPT roots are not VSpaces and are
  referenced by VMCS/VMCB, not CR3 — freeing `GuestMemory` has no
  equivalent "no live vCPU references this guest root" gate.
* **G-B3-4** — hardware teardown asymmetry: VMX has `vmclear`/`vmxoff`
  (vmx.rs:2456,3470) but they are BSP-global bringup machinery, not per-Vm;
  SVM has no disable path and `EFER.SVME` is never restored (F-12-1).
  Per-Vm teardown needs per-VMCS `vmclear` plus an SVME policy decision.
* **G-B3-5** — cross-CSpace ordering: `destroy_cspace` only frees
  unreferenced objects, so a `GuestMemory` frame minted into a
  sub-component's CSpace outlives the parent `Vm`'s teardown. Consistent
  with free-first-forbidden, but the ordering law across delegation
  boundaries follows the mint-scope rules of the policy note
  (`shared/src/r05_vm_policy.rs`) rather than the exit path alone.
