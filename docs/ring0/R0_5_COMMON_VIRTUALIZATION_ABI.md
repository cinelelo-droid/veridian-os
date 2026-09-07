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
| `Vm::destroy()` | Teardown in order: vCPUs, VM, memory. | `vmptrld` clear, `vmclear`, `vmxoff`, free `Vmcs`/`VmxRegion`/`Ept`. | `VMRUN` not repeated; free `VmcbPage`/`SvmPage`/`Npt`; restore `EFER.SVME`? |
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
| virtual interrupt vector | `VMCS_CTRL_VM_ENTRY_INTR_INFO[7:0]` | `VMCB_CONTROL_INT_CTL[7:0]` |
| valid/pending | `VMCS_CTRL_VM_ENTRY_INTR_INFO[31]` | `VMCB_CONTROL_INT_CTL[31]` (`V_INTR_V`) |
| type | fixed/external/etc. in bits [10:8] | `V_IGN_TPR` / `V_INTR_PRIO` |
| task priority threshold | `VMCS_CTRL_TPR_THRESHOLD` | `VMCB_CONTROL_INT_CTL[19:16]` |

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
| `Halt` | `0x0001` HLT | `0x078` SVM_EXIT_HLT |
| `Io` | `0x001e` VMCALL? no — `0x001e` IO_INSTRUCTION (reason 30) | `0x07b` SVM_EXIT_IOIO |
| `Msr` | `0x001f` MSR_READ / `0x0020` MSR_WRITE | `0x07c` SVM_EXIT_MSR |
| `Cpuid` | `0x000a` CPUID | `0x072` SVM_EXIT_CPUID |
| `Exception` | `0x0000` EXCEPTION_NMI | `0x060`–`0x06f` exception range |
| `EptViolation` | `0x0030` EPT_VIOLATION / `0x0031` EPT_MISCONFIG | `0x400` SVM_EXIT_NPF |
| `Shutdown` | `0x0004` SHUTDOWN | `0x07f` SVM_EXIT_SHUTDOWN |
| `InvalidInstruction` | `0x0006` UD | `0x006` #UD |
| `ExternalInterrupt` | `0x0001`? external interrupt | `0x060`? external int |
| `Pause` | `0x0040` PAUSE-loop exit or MTF | intercepted via `VMCB_CONTROL_INTERCEPT_MISC1` |
| `Unknown` | any unhandled basic reason | `0xFFFFFFFF` or unhandled |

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
| MSR bitmap layout | 1 KiB per-CPU bitmap | `MSRPM_BASE_PA` 8 KiB region |
| I/O permission bitmap layout | `IOPM_BASE_PA` (SVM) is 16 KiB; VMX uses `I/O bitmap A/B` | same 16 KiB region |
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
| DR6 | `VMCS_GUEST_DR7`? guest DR7 only | `VMCB_SAVE_DR6` (`0x568`) |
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
| Exception / NMI | `0x0000` | `0x060`–`0x06f` |
| External interrupt | `0x0001` | `0x061`? |
| Triple fault | `0x0002` | `0x07f` |
| INIT signal | `0x0003` | N/A |
| SIPI | `0x0004`? | N/A |
| IO SMI | `0x005b` | `0x07e`? |
| Other SMI | `0x005c` | N/A |
| HLT | `0x000c` | `0x078` |
| INVD | `0x000d` | N/A |
| INVLPG | `0x000e` | N/A |
| RDPMC | `0x000f` | N/A |
| RDTSC | `0x0010` | `0x073` / `0x074` |
| RSM | `0x0011` | N/A |
| VMCALL / VMMCALL | `0x0012` | `0x076` / `0x077` |
| VMCLEAR / VMLOAD | `0x0013` / `0x0014` | `0x081`–`0x08f` |
| CPUID | `0x000a` | `0x072` |
| MSR | `0x001f` / `0x0020` | `0x07c` |
| IO | `0x001e` | `0x07b` |
| MWAIT | `0x0036` | `0x08a` |
| MONITOR | `0x0039` | `0x08c` |
| PAUSE | `0x0040` | `0x085`? |
| EPT violation | `0x0030` | `0x400` (NPF) |
| EPT misconfig | `0x0031` | N/A |
| VMX-preemption timer | `0x0032` | N/A |
| WBINVD | `0x0054` | N/A |
| XSETBV | `0x0055` | N/A |
| Nested page fault | N/A (handled as EPT) | `0x400` |
| Shutdown | `0x0007` | `0x07f` |
| Invalid | any unhandled | `0xFFFFFFFFFFFFFFFF` |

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
