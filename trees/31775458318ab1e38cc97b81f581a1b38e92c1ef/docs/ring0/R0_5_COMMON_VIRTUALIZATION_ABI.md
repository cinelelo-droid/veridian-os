# R0.5 Common Virtualization ABI — design document

Status: **RATIFIED-AMENDED** (architect verdict §7.4, 2026-09-08)  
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

**Expressibility (Phase 13 amendment).** The law is realized by the teardown
protocol of §9:

1. "destroyed (or at least parked)" is made precise — a `Vcpu` is *parked*
   when its run-state is `Parked` under §9.4; teardown of a `Vm` requires every
   vCPU in its `vcpu_table` parked-or-freed, checked fail-closed at the destroy
   preflight.
2. The ordering is imposed by a typed teardown rank inside the single
   object-free pass (`vCPU → Vm → GuestMemory`, §9.3), not by a second
   traversal of the CSpace.
3. The guest-root liveness rule of §9.5 stands in for the reaper's CR3 test:
   a guest root may be freed only once no live vCPU control block can name it.
4. CPU root-mode state (VMXON / `EFER.SVME`) is session-scoped, not
   `Vm`-scoped (§9.6) — tearing down the last `Vm` does not restore it.
5. Delegated Vm-family objects follow the cross-CSpace rules of §9.8.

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
| MSR bitmap layout | 4 KiB per-CPU (SDM: two 1 KiB read + two 1 KiB write bitmaps); **allocated per-`Vm`** as `VmxInterceptBitmaps` and programmed by `set_msr_intercept` — the `VMCS_CTRL_MSR_BITMAP` (`0x2004`) field write + `use MSR bitmaps` proc-control arm happen in `configure_vmcs_execution_controls` at launch prep (both BSP launch paths arm `intercept_all`; the provisioned `VcpuObject::run` arm names the same `Vm` pages when vmlaunch lands — still host-gated in A3) | `MSRPM_BASE_PA` 8 KiB region (`MSRPM_ORDER=1`, svm.rs:317); allocated per-`Vm` as `SvmInterceptBitmaps` (svm.rs:567) and named by `VMCB_CONTROL_MSRPM_BASE_PA` at `Vcpu::create` |
| I/O permission bitmap layout | VMX I/O bitmaps A/B: two 4 KiB pages (SDM); **allocated per-`Vm`** in `VmxInterceptBitmaps` and rebuilt by `set_io_intercept` — `VMCS_CTRL_IO_BITMAP_{A,B}` (`0x2000`/`0x2002`) field writes + the swap off `CPU_BASED_UNCOND_IO_EXITING` (bit 24, `intercept_bitmaps::CPU_BASED_UNCOND_IO_EXITING`) are written by `configure_vmcs_execution_controls` at launch prep, fields-then-controls ordered; the pure mode-word policy is `intercept_bitmaps::vmx_bitmap_proc_bits` (`use I/O bitmaps` iff BOTH halves armed) | SVM IOPM is 12 KiB architecturally (APM); the kernel allocates a 16 KiB order-2 block (`IOPM_ORDER=2`, svm.rs:316); named by `VMCB_CONTROL_IOPM_BASE_PA` at `Vcpu::create` |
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
| Architect/owner review + approval | — | **MET** — satisfied by the architect's verdict: §7.2 UNRATIFIED-HOLD → §7.3 HOLD-continued (narrowed) → §7.4 **RATIFIED-AMENDED** (binding amendments A-13-1..3 applied in place). |
| VMX/SVM maintainers confirm mappings | §8.1 per-row audit vs `vmx.rs`/`svm.rs` + SDM/APM/KVM refs (12.2, `12.2-b1-*.cmd.txt`) | **EVIDENCE SUPPLIED** — every `?` resolved; owner confirmation pending. SVM rows are code-level verified only (host-gated, F-12-5). |
| Capability-mediated creation rights defined | `shared/src/r05_vm_policy.rs` (12.4) | **MET** — doc-level policy note over the existing `CapRights` vocabulary; no new cap types/syscalls. |
| Teardown ordering merged into A1/A2/A3 path | §8.4 composition audit (12.4) + §9 teardown protocol + §1.5 expressibility amendment (13.1/13.2) + §9 review amendments R-13-1..3 (13.5) + §7.4 binding amendments A-13-1..3 | **RESOLUTION DESIGNED — RATIFIED AS AMENDED** (§7.4) — all five gaps G-B3-1..G-B3-5 resolved at design level (§9.3 typed teardown rank incl. per-entry §9.6 detach + slot-clearing, §9.4 vCPU park gate incl. the `Entered{cpu,runner}`/`active_vcpu` runner-death transition, §9.5 guest-root liveness + atomic run-CPU-history flush set, §9.6 per-VMCS `vmclear` + `EFER.SVME`-set-for-lifetime, §9.8 delegation-scoped ordering). The merge itself is post-ratification implementation work under this contract. |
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

**Post-verdict note (Phase 13, implementer-recorded — not a re-verdict).**
The named path's design step has landed: §9 specifies all five named
mechanisms (the vCPU-active stop handshake §9.4, the guest-root liveness
gate §9.5, the per-Vm hardware teardown + SVME policy §9.6, the ordered
free pass §9.3, and the delegation-scoped ordering §9.8) and §1.5 carries
the expressibility amendment. The §7.1 teardown row now reads RESOLUTION
DESIGNED. The re-verdict on the amended document remains the architect's
— this document is still **UNRATIFIED**.

### 7.3 Architect re-verdict (2026-09-08, rendered on the amended document incl. §9)

**Verdict: UNRATIFIED — HOLD continues, narrowed.** The §9 teardown
protocol resolves the five named gaps G-B3-1..G-B3-5 at design level —
each mechanism was verified against the machinery it cites — but the
re-review surfaced three residual specification defects inside §9
itself, two of them blocking: an unspecified transition and an
under-specified set, the same class of defect the first HOLD named. A
short amendment step (Phase 13.5) lands the required clauses; the
verdict is then re-rendered. No other §7.1 row changes state.

What passed review (not expected to reopen):

- **§9.3 `teardown_rank`** — consistent with `destroy_cspace`'s real
  shape (phases 1-4, space.rs:1492-1669): the rank extends the existing
  untypeds-first pass into a static per-type order over the same
  `candidates` vector; "a started pass always completes in one sweep" is
  sound because `CAP_SPACE` freezes the reference set for the duration.
- **§9.4 park gate, core mechanism** — the `dying` latch plus the
  CDT-revalidate-then-latch entry order is airtight under the
  `CAP_SPACE → vcpu-lock` order (§9.7); fail-closed refusal with caller
  retry is the standing precedent (the Running-sibling refusal and
  `delete_thread`'s undo-on-refuse).
- **§9.5 sole-carrier rule and preflight placement** — the claim that a
  parked vCPU leaves nothing loaded is correct: VMCS/VMCB currency is
  retired at the rank-1 free before the rank-3 guest-root free, so the
  VSpace-style deferred-activity window has no analogue.
- **§9.6 backend teardown** — per-VMCS `vmclear` on `last_cpu` iff
  ever-current, remote execution via the shootdown-doorbell discipline,
  no per-`Vm` `vmxoff`, and `EFER.SVME`-set-for-lifetime with its
  written consequence — accepted; the F-12-1 disposition stands.
- **§9.8 delegation-scoped ordering** — verified against
  `CDT::revoke`'s post-order subtree walk and `derive_cdt_node`
  (minted caps are children of the source node); the validity-aware
  `object_referenced` predicate scoped to Vm-family objects is the
  correct minimal refinement; ADR-0001/ADR-0002 consistency holds.

Review findings — residual specification defects in §9:

- **R-13-1 (blocking) — `Entered` has no runner-death transition.**
  §9.4 resets `Entered` only "when the run call returns to its
  invoker", but this kernel is preemptive at interrupt level (IPI 250 →
  `yield_now` → `reschedule_current_inner`; the `switch_out_pending`
  machinery exists precisely for mid-execution switch-outs) and
  `delete_thread` refuses only a `q.current`/`switch_out_pending`
  thread — a runner preempted inside `run()` is `Ready` and deletable
  (scheduler.rs:2981-2999). A deleted runner never returns from
  `run()`: the `Entered` latch is orphaned forever, the `Vm` can never
  pass the park gate, and no retry converges — `Vcpu::pause` cannot
  help because the holder is dead. The case is self-inflicting:
  `SYS_PROCESS_EXIT`'s sibling sweep (syscall/mod.rs:1062-1090) deletes
  same-VSpace threads, so a sibling preempted inside `run()` orphans
  the latch and the exiting process can never complete exit.
  *Required amendment:* `Entered` records its runner —
  `Entered { cpu, runner: thread_idx }` — and the runner's TCB carries
  `active_vcpu: Option<vcpu-ref>`, set at `run()` entry *before* the
  latch attempt (the field then covers the whole in-flight span) and
  cleared on `run()` return; `delete_thread` refuses — with the same
  refuse-and-undo-the-dying-mark discipline as the AUD-055 gate —
  while `active_vcpu.is_some()`. A mid-`run()` thread is then
  undeletable by construction (`Running`/`q.current` or the new gate),
  the orphaned-latch state is unreachable, and §9.8.4's drain claim
  ("the in-flight run returns on the guest's next exit") becomes true
  rather than assumed.
- **R-13-2 (required clarification) — the wholesale `vcpu_table` drop
  must detach per entry.** §9.3's rank-2 row frees a `Vm`'s
  `vcpu_table` wholesale, but §9.6's hardware detach is specified at
  "`Vcpu` free" — which on its face covers only rank-1 candidates. A
  vCPU whose caps were all foreign-revoked is never a candidate and
  dies inside the table drop; if that drop does not run the §9.6 detach
  per occupied entry, its VMCS page is freed while still current on
  `last_cpu` — a stale current-VMCS pointer into a reused page is a UAF
  shape, not a leak. *Required clause:* dropping a `vcpu_table` entry
  executes the §9.6 per-vCPU detach for every occupied slot,
  identically to a rank-1 free.
- **R-13-3 (blocking) — the §9.5 flush set misses migrated vCPUs.**
  "The union of the per-vCPU `last_cpu` records" names only each
  vCPU's most recent CPU. Tagged translations persist across exits on
  every CPU the vCPU ever entered on — today on SVM (ASIDs exist
  precisely to keep TLB state across `vmexit`s), and by the rule's own
  stated intent under a future VPID enablement on VMX. A vCPU that ran
  on CPU A then migrated leaves stale tags on A; a retired ASID or a
  reused EPTP-named page can then alias a later guest's translations on
  A. *Required amendment:* the flush set is the `Vm`'s accumulated
  run-CPU history — a per-`Vm` CPU mask updated at each successful
  `run()` entry, unioned across all of its vCPUs' whole history (or,
  equivalently and simpler, a broadcast to every virtualization-active
  CPU — the rule must name a set that covers every CPU that ever
  hosted a vCPU entry of this `Vm`; the union of current `last_cpu`
  values does not). `last_cpu` remains correct for §9.6 `vmclear`
  (currency, not history).

**Named path (unchanged shape):** a Phase-13.5 amendment step lands
R-13-1..R-13-3 into §9 — each is fully specified above, bounded to
clarifying text plus two named fields (`runner`, `active_vcpu`) and one
named set; no new caps, syscalls, or feature gates. The §7.1 teardown
row reads RESOLUTION DESIGNED — REVIEW AMENDMENTS PENDING until then.
The re-verdict follows the amendment landing. This verdict does not
reopen any Phase-12/13 evidence row; it binds only the three findings.

**Post-verdict note (Phase 13.5, implementer-recorded — not a
re-verdict).** The three required clauses have landed in §9: R-13-1 —
§9.4 specifies the `Entered { cpu, runner }` runner-death transition via
the runner TCB's `active_vcpu` field (set before the latch attempt,
cleared on every `run()` return) and the `delete_thread`
refuse-and-undo gate, with the rejected death-test-and-force-park
alternative recorded; R-13-2 — §9.3 rank 2 specifies that the wholesale
`vcpu_table` drop runs the §9.6 per-vCPU detach for every occupied
entry; R-13-3 — §9.5 names the flush set as the `Vm`'s accumulated
run-CPU history (broadcast to every virtualization-active CPU as the
legal simplification), with `last_cpu` kept for §9.6 `vmclear` currency.
The §7.1 teardown row reads RESOLUTION DESIGNED — amendments landed.
The re-verdict on the twice-amended document remains the architect's —
this document is still **UNRATIFIED**.

### 7.4 Architect final verdict (2026-09-08, rendered on the amended §9)

**Verdict: RATIFIED-AMENDED.** The R0.5 common virtualization ABI is
ratified **as amended by this verdict**. Re-review of the 13.5 landing
confirmed all three required clauses landed faithfully (§9.4
runner-death transition + delete-refusal, §9.3 per-entry detach in the
`vcpu_table` drop, §9.5 run-CPU-history flush set) and verified one
further composition property: a `Vcpu` skipped at rank 1 (still
referenced) implies a valid ancestor `Vm` cap — vCPU caps are minted
through a `Vm` cap, so CDT ancestry guarantees a live vCPU reference
implies a live `Vm` reference, which keeps the `vcpu_table` alive —
the rank order can never strand a table entry over a freed `Vm`.

The ratification carries three binding amendments, applied in place in
§9 and recorded here — all are write/hygiene-discipline clauses, none
changes a mechanism:

- **A-13-1 — `active_vcpu` write discipline.** The field lives inside
  the locked `THREADS[]` entry and is read by `delete_thread` under that
  lock, so "a self-write, no lock" reads literally as a data race. The
  field is specified as either an atomic cell (single writer, Release
  store on set / Acquire load on read — the intended form) or a plain
  field written under the runner's own `THREADS[runner]` lock. Both are
  legal: they add no lock-order edge (the forbidden direction is
  `THREADS → CAP_SPACE`, never the reverse). §9.4 mechanism bullet,
  entry contract, and §9.7 lock-order paragraph amended in place.
- **A-13-2 — the run-CPU history mask is an atomic bitmask** on the
  `Vm`, OR'd at each successful `run()` entry while the runner already
  holds the vCPU lock — no additional lock, no new edge. §9.5 amended
  in place.
- **A-13-3 — a `Vcpu` free clears its `vcpu_table` slot.** Any `Vcpu`
  free — rank-1 candidate or the rank-2 per-entry detach — clears its
  slot in the owning `Vm`'s `vcpu_table`, so a `Vm` that survives the
  pass never holds a stale entry and the rank-2 "occupied entry" set is
  exactly the still-live vCPUs. §9.3 rank-1 row amended in place.

**Dispositions this round:** the §7.1 teardown row is accepted as
**RESOLUTION DESIGNED — ratified as amended** (the merge remains
post-ratification implementation work under this contract); the
*architect/owner approval* item is **satisfied by this verdict**. Every
other §7.1 row stands as previously disposed (MET / EVIDENCE SUPPLIED /
MET-with-named-note). The recorded host-gated limitations — SVM rows
verified code-level only (F-12-5), no VMX-launch runtime on real VT-x —
stand as named limitations of the design contract, not as gaps in it.

**What ratification does NOT cover (recorded, not hidden):** the named
deferred machinery remains deferred — the forced-exit doorbell for
never-exiting guests (§9.4 honest bound) and the per-CPU live-`Vm`
count for a future VMXOFF/SVME-restore path (§9.6 named extension). No
`Vm`/`Vcpu`/`GuestMemory` implementation, syscall, cap type, or feature
gate is created by this verdict; implementation phases must implement
§9 exactly as written — a discovered impossibility is a STOP-and-report
back to the architect, not license to improvise.

### 7.5 Architect post-implementation review (2026-09-09, rendered on
    Phase 14 commits `617132f`–`118710b`)

**Scope.** This review audits the Phase 14 implementation for
conformance with the contract as ratified at §7.4 — §9 verbatim,
amendments A-13-1..3, the pinned ABI surface, and the Phase 14
workorder's forbidden list. Ratification bound the *design*; this
verdict concerns the *code*.

**Verdict: IMPLEMENTATION CONFORMANT — AS FIXED at `118710b`
(Phase 14.4.1).** The review found four defects against the ratified
text; all are corrected and the suite re-verified. No contract clause
required amendment — the contract was right; the code was not.

**Findings and dispositions:**

| # | Clause | Finding | Disposition |
|---|---|---|---|
| F-14-A | §9.6/§9.7 failure rule | `free_vcpu`/`free_gmem` counted a quarantine on backend failure but freed the object anyway — the contract requires the registry entry to *stay* (a visible, bounded leak); freeing a vCPU whose VMCS may still be current on another CPU is the UAF shape §9.3 names | FIXED `118710b`: a failed detach/teardown keeps the object and the owner `vcpu_table` slot; a `Vm` whose entry survives detach is itself kept (its §9.6 obligation is incomplete while a live child remains) |
| F-14-B | §9.5/A-13-2 "each **successful** `run()` entry"; §9.6 "iff the VMCS was ever made current" | `VcpuObject::run` wrote `last_cpu`/`ever_entered`/the run-CPU mask at latch time — before entry was confirmed; on the host-gated `Err` arms this fabricated currency that `detach()` would later read as a live VMCS, driving a `vmclear` the contract declares *illegal* on a never-run vCPU | FIXED `118710b`: records write only on the confirmed-entry `Ok` path; the `Entered` latch still covers the whole in-flight span |
| F-14-C | §9.6 SVM row | The `Svm` detach arm returned `Err` unconditionally although a `Parked` vCPU's VMCB is not current after `vmexit` — the page is freeable directly (ASID translations retire via the §9.5 `GuestMemory` flush) | FIXED `118710b`: the arm returns `Ok(())` |
| F-14-D | §9.4 zero-mutation-on-refusal | `park_preflight`'s bounded-vector overflow exits returned `Err` without releasing the `dying` latches already taken | FIXED `118710b`: every post-latch `Err` path runs the rollback |

Ancillary correction in the same commit: a `Vcpu` candidate whose
owning `Vm` is also a teardown candidate is detached exactly once —
inside the rank-2 `vcpu_table` pass (the rank-1 pass owns standalone
vCPUs only); previously a failed detach was attempted and counted
twice. This is consistent with §7.4's composition property (a live
`Vcpu` cap implies a live `Vm` ancestor, so a skipped `Vm` cannot
strand a table entry) and with §9.3's rank-2 scope.

**Verified conformant clauses (no finding):** the §9.4 entry sequence
(CDT revalidation under `CAP_SPACE` before any latch; `active_vcpu`
under A-13-1 — an atomic cell written under the runner's own `THREADS`
lock, Release/Acquire; `CAP_SPACE → vcpu-latch` order held; `Entered`
reset on every return path; `delete_thread` refuse-and-undo at both the
preflight and the authoritative gate); the §9.3 rank order
(Untyped → Vcpu → Vm → GuestMemory → residual, root last) with the
park gate as the last fail-closed gate before commit; §9.8.3's
validity-aware `object_referenced` for Vm-family objects; the ABI
surface (CapTypes 14–16, syscalls 50–59, no destroy verbs, `EXECUTE`
rejected at the insert funnel, minted rights `VM_FAMILY`); and the
delegation-scoped ordering (children revoked in-scope, unswept foreign
slots do not pin).

**Named deviations accepted as environment-bound (recorded, not
hidden):** the §9.6 synchronous remote call now exists —
`vm_doorbell.rs` implements the request/ack discipline on its own
vector (249) and the cross-CPU detach uses it. The residual boundary is
narrower and explicit: a remote `vmclear` executes only on a CPU marked
in VMX operation (`VMX_OPERATION_CPUS` — BSP today; per-AP VMXON
bring-up is **not** a teardown step, recorded not hidden), and a remote
SVM ASID scrub runs on any AP after the handler's lazy
`EFER.SVME`/`VM_HSAVE_PA` programming. A doorbell that cannot execute —
unanswered, or a VMX op on a non-VMXON CPU — records the error and the
initiator quarantines, never frees (F-14-A semantics, kept). The named
deferrals of §7.4 stand unchanged: the forced-exit doorbell for a
*vCPU in flight* (§9.4 honest bound — the doorbell serves parked-vCPU
retirement only) and the per-CPU live-`Vm` count for a future
VMXOFF/SVME-restore path (§9.6 extension).

**Evidence:** r01a host suite 2092/0/19 + 19 doctests (neutral CWD,
serial, `RUST_MIN_STACK=16777216`); kernel `cargo check` 0 errors on
default, hypervisor-svm, hypervisor-vmx, hypervisor, and the
linux-guest image set (`hypervisor-linux-smoke,linux-guest-96m,
guest-control`). Sidecars: `14.4.1-a4-conformance-fix.cmd.txt` and the
per-step Phase 14 sidecars. Host-gated claims remain host-gated:
`vmlaunch`/`vmrun` of object-model vCPUs is still host-gated (A3), so
`ever_entered` cannot become true for a real backend vCPU in this
environment — the INVEPT/ASID-scrub/cross-CPU doorbell mechanisms are
real code paths exercised end-to-end only by the `ModelOnly`/doorbell
test seams, not by live guest state.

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
| §2.1 `set_msr_intercept` | PROGRAMMED (both) | `VmObject::set_msr_intercept` now programs the per-`Vm` maps (vm.rs:~880): VMX natural-width 4 KiB page (`VmxInterceptBitmaps::program_msr`, vmx.rs:1371), SVM MSRPM two-bit pairs (`SvmInterceptBitmaps::program_msr`, svm.rs:602). SVM VMCB wiring is complete: `MSRPM_BASE_PA`=`0x048` written at `Vcpu::create` + `SVM_INTERCEPT_MSR`=misc1 bit 28 armed via `set_io_msr_bitmap_intercepts` (svm.rs:1286). VMX residual: `VMCS_CTRL_MSR_BITMAP`=`0x2004` + `CPU_BASED_MSR_EXITING` proc-control write at vmlaunch prep (host-gated). |
| §2.1 `set_io_intercept` | PROGRAMMED (both) | `VmObject::set_io_intercept` rebuilds the per-`Vm` port maps from the recorded tracker (vm.rs:~975): VMX A/B pages (`rebuild_io`, vmx.rs:1387), SVM IOPM (`rebuild_io`, svm.rs:618). SVM VMCB wiring complete: `IOPM_BASE_PA`=`0x040` at `Vcpu::create` + `SVM_INTERCEPT_IOIO`=misc1 bit 27. VMX residual: `VMCS_CTRL_IO_BITMAP_{A,B}`=`0x2000/0x2002` + swap off `CPU_BASED_UNCOND_IO_EXITING` at vmlaunch prep (host-gated). |
| §2.4 vector / pending / prio rows | CORRECTED | VMCB `int_ctl` layout per APM/KVM: `V_TPR`[7:0], `V_IRQ` bit 8, `V_INTR_PRIO`[19:16], `V_IGN_TPR` bit 20, `V_INTR_MASKING` bit 24, `AVIC_ENABLE` bit 31; the vector lives in the `int_vector` field (offset `0x64`). Rows updated in place. |
| §3.1 `Halt` | CORRECTED | `0x0001`→`0x000c` (HLT=12, `EXIT_REASON_HLT`, vmx.rs:215). |
| §3.1 `Io` | VERIFIED | `0x001e` = reason 30 (`EXIT_REASON_IO_INSTRUCTION`, vmx.rs:216); the self-answering note removed. |
| §3.1 `Exception` | CORRECTED | SVM range `0x060–0x06f`→`0x040–0x05f` (APM: exitcode = `0x40`+vector; `0x60` is INTR). |
| §3.1 `Shutdown` | CORRECTED | VMX `0x0004`→`0x0002` triple fault (SDM reason 2; `0x0004` is SIPI). |
| §3.1 `InvalidInstruction` | CORRECTED | VMX `0x0006`→`0x0000` via exception bitmap (reason 6 = "other SMI"); SVM `0x006`→`0x046` (`0x40`+6). |
| §3.1 `ExternalInterrupt` | VERIFIED | VMX `0x0001`, SVM `0x060` (INTR) — both correct per SDM/APM; `?` resolved. Not intercepted today. |
| §3.1 `Pause` | CORRECTED | VMX `0x0040`→`0x0028` PAUSE / `0x0025` MTF; SVM exitcode `0x077` added. |
| §3.1 `Unknown` | CORRECTED | `0xFFFFFFFF`→`0xFFFFFFFFFFFFFFFF` (`SVM_EXIT_INVALID = u64::MAX`, svm.rs:208). |
| §4 MSR bitmap | CORRECTED, now allocated | `1 KiB`→4 KiB (SDM: two read + two write 1 KiB bitmaps); allocated per-`Vm` and programmed via `set_msr_intercept` (vmx.rs:1327); VMCS field/control wiring is launch-time residual. SVM MSRPM 8 KiB VERIFIED + per-`Vm` allocated (svm.rs:317,567). |
| §4 IOPM layout | CORRECTED, now allocated | Architectural IOPM is 12 KiB (APM); kernel allocates 16 KiB order-2 per-`Vm` (svm.rs:316,578). VMX A/B bitmaps are two 4 KiB pages (SDM); allocated per-`Vm` and rebuilt via `set_io_intercept` (vmx.rs:1327). |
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
  **Partly resolved (lane04 round-2):** the VMX MSR/I-O and SVM IOPM/MSRPM
  bitmaps are now allocated per-`Vm` and programmed by the §2.1 verbs —
  `unmap` remains design-level, and the VMX VMCS pointer fields
  (`0x2000/0x2002/0x2004`) + proc-control swaps stay launch-time
  host-gated wiring.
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

---

## 9. Teardown protocol (Phase 13, design-level)

This section resolves the §8.4 gap set G-B3-1..G-B3-5 at design level so the
§1.5 ordering law becomes expressible in the existing teardown machinery. It
adds no capability types, no syscalls, no mint paths, and no new rights —
every mechanism below composes inside the existing object model. The document
remains **UNRATIFIED**; this is the design the architect's re-verdict is
rendered on.

### 9.1 Where teardown can act (composition points)

Object reclamation has exactly one choke point today, and the protocol hangs
every rule on it:

* **`destroy_cspace`** (`cap/space.rs:1492`) is the only path that frees typed
  objects: phase 2 revokes CDT nodes and clears slots, the phase-2.5 preflight
  refuses on a TCB-bearing CSpace (space.rs:1550-1555), phase 3 frees
  unreferenced candidates untypeds-first (space.rs:1570-1657), phase 4 frees
  the root CNode last (space.rs:1660-1666). `SYS_CNODE_REVOKE`
  (`revoke_cap_in_slot`, space.rs:1396 / syscall/mod.rs:1831) revokes a CDT
  subtree and sweeps invalidated slots registry-wide but **never frees the
  underlying object** — an object dies only when a CSpace teardown finds it
  unreferenced. Therefore all Vm-family liveness and ordering rules attach at
  the preflight and the phase-3 pass, and nowhere else.
* **`SYS_PROCESS_EXIT`** (syscall/mod.rs:1044-1114) sequences the caller-side
  part: sibling deletion with the Running-refusal (syscall/mod.rs:1062-1090),
  pending-exit recorded before destruction (syscall/mod.rs:1094),
  `destroy_cspace`, then permanent `Inactive` block. A refusal inside
  `destroy_cspace` propagates as the syscall's error return with the process
  intact — the established retry contract.
* **The post-switch reaper** (`reap_exited_thread`, scheduler.rs:3238-3315;
  `PENDING_EXIT_VSPACES`, scheduler.rs:3205) defers VSpace destruction past
  the context switch. The teardown protocol adds **no** pending-record kind
  for Vm-family objects: unlike a VSpace, a guest root is never "the active
  thing" on a CPU once its vCPUs are parked (§9.5), so no deferred-activity
  window exists to reap across.

### 9.2 Backing-page rule (precondition for ordering)

All Vm-family backing pages — the VMXON region, each VMCS, each VMCB, the
per-CPU host-save area, all EPT/NPT table pages, and any I/O- or
MSR-permission bitmaps — are **kernel-provisioned**: allocated directly from
the PMM by the backend (the `VmxRegion::new` / `SvmPage::new_zeroed` /
`npt_alloc_zeroed_page` discipline), never retyped children of a user
`Untyped` cap.

Consequence: the untypeds-first free — which reclaims an untyped's whole
range *including retyped children still holding caps* — can never reclaim a
live Vm-family page from under its object. The use-after-free shape the
ordering law exists to prevent is excluded structurally for kernel context
pages, not merely ordered around. Guest *data* frames are ordinary `Frame`
objects and follow the existing frame rules (coverage check against freed
untyped ranges, space.rs:1628-1651); this rule covers only kernel-owned
context and table pages.

### 9.3 G-B3-1 — the ordered free pass: typed teardown rank

**Mechanism — `teardown_rank`.** The phase-3 candidates pass already is a
rank scheme with one rank: untypeds first, then everything else in slot
order. The resolution extends it to a per-type rank iterated in ascending
order — the same code shape (a sequence of passes over `candidates`), not a
second traversal of the CSpace tree:

| Rank | Object class | Reason |
|---|---|---|
| 0 | `Untyped` | Unchanged: range-coverage accounting must be populated before `Frame` frees test against it (space.rs:1568-1598). |
| 1 | `Vcpu` | Execution contexts die first. Each free runs the per-VMCS `vmclear` / VMCB-page + ASID retirement of §9.6 before the object is dropped, **and clears the vCPU's slot in its owning `Vm`'s `vcpu_table`** (§7.4 A-13-3) — a `Vm` that survives the pass (skipped, still referenced) never holds a stale entry, and the rank-2 drop's "occupied entry" set is exactly the still-live vCPUs. |
| 2 | `Vm` | Container context second: irq-injection state, intercept-policy objects, backend handle. A `Vm` free drops its `vcpu_table` wholesale — which is exactly why the §9.4 gate is per-`Vm` — **but the drop is not a blind page free: it iterates the table and runs the §9.6 per-vCPU hardware detach for every occupied entry**, identically to a rank-1 candidate free (R-13-2). A vCPU whose caps were all foreign-revoked is never a candidate yet still dies inside the table drop; its VMCS/VMCB page must not be freed while still current on its `last_cpu` — a stale current-VMCS pointer into a reused page is a UAF shape, not a leak. |
| 3 | `GuestMemory` | Guest root and table pages last — by this point no live vCPU control block in this teardown can name the EPTP/NCR3 (§9.5). |
| 4 | Residual (`CNode`, `Endpoint`, `Notification`, `Frame`, …) | Unchanged final pass (space.rs:1600-1657). |
| last | root CNode | Unchanged (space.rs:1660-1666). |

**State transition.** None observable: the order is a static function of
`CapType`. Each candidate resolves independently to *skip* (still
`object_referenced`, space.rs:1577/1601 — it retains its foreign references
and its fate is the delegation rule of §9.8; a skipped Vm-family candidate
releases any §9.4 latch it took) or *free* (registry entry cleared + backend
teardown of §9.6, in rank order).

**Failure rule — the pass cannot fail ordering-wise.** Because the rank is
static and `CAP_SPACE` is held across phases 1-4, the reference set is
frozen for the duration of the pass: nothing can re-reference or
un-reference an object mid-sweep. Every dynamic precondition (a vCPU in
flight, a live reference to a guest root) is evaluated at the preflight of
§9.4 *before* phase 3 is entered. A pass that starts therefore always
completes in one sweep; "the order can't complete" is a preflight refusal,
not a mid-pass abort. The phase-2 bounded-vector overflow partial state
("slots cleared, no object freed, root remains", space.rs:1545-1549) and its
retry contract are unchanged. A backend-operation failure inside the pass
follows §9.6's quarantine rule — it never aborts the sweep and never
panics.

### 9.4 G-B3-2 — the vCPU park gate (vCPU-active stop handshake)

**Why cap-reachability cannot see a live vCPU.** `run()` holds a *resolved*
capability plus live CPU state — not a slot. A foreign runner (a thread in
another component holding a delegated `Vcpu` cap) can be inside guest mode
at the instant the gate runs; `object_referenced` counts only caps still
installed in cnodes and says nothing about a CPU mid-`vmrun`. Worse, the
reference check can go either way: a revoked-but-unswept foreign slot still
counts as a reference (conservative — the object survives), while a
just-swept slot makes the object look freeable while a resolved-cap runner
still exists. Only the object's own run-state is authoritative. This is the
gap the gate closes.

**Mechanism — vCPU run-state plus a dying latch, and the runner's
self-record.** Each `Vcpu` object (an entry of its `Vm`'s `vcpu_table`,
§1.1) carries the first two fields; the third is carried by the runner's
TCB:

* `run_state: Parked | Entered { cpu: u8, runner: usize }` — set to
  `Entered` under the vCPU's own object lock at `Vcpu::run()` entry,
  before hardware entry; reset to `Parked` when the run call returns to
  its invoker (after exit handling completes). `cpu` is the CPU the entry
  executes on; `runner` is the entering thread's index — object-level
  identity, never a CPtr (ADR-0001). `run()` on a non-`Parked` vCPU is
  refused fail-closed: a vCPU is entered by at most one host thread at a
  time (single-entry exclusion — the vCPU is not a scheduler `Tcb`, so
  this replaces any scheduler-state read).
* `dying: bool` — the teardown latch, the exact analogue of
  `delete_thread`'s T2 dying mark (scheduler.rs:2940-2947). `run()`
  refuses a `dying` vCPU, checked under the same object lock that gates
  the `Parked`→`Entered` transition.
* `active_vcpu: Option<vcpu-object-ref>` on the runner's TCB — the
  runner-death half of the latch (the transition below). The field is
  written only by the runner about itself while it is on-CPU executing
  `run()`, so there is no window where a thread holds or is about to
  hold `Entered` with the field unset. **Write discipline (amended at
  ratification, §7.4 A-13-1):** the TCB lives inside the locked
  `THREADS[]` entry, so a plain unlocked write would race
  `delete_thread`'s locked read — the field is either an atomic cell
  (single writer, Release store / Acquire load, no lock) or written
  under the runner's own `THREADS[runner]` lock; both forms add no
  lock-order edge.

**The `run()` entry contract (closes the resolved-cap race).** `run()`
resolves its `Vcpu` cap and revalidates the resolved capability's CDT
node (`CDT::is_valid`, cdt.rs:193-199 — the same check the IPC commit
applies and the revocation sweep uses; `lookup_slot_cap` itself does not
check validity, so this revalidation is a *specified requirement* of
Vm-family ops, not an assumption about today's lookup). Before the latch
attempt the runner sets `active_vcpu` on its own TCB — a self-write by
the on-CPU thread under the §7.4 A-13-1 discipline (atomic cell or the
runner's own `THREADS` lock) — and the field then covers the
whole in-flight span, *including a refused entry* (a conservative
refusal window is harmless: `delete_thread` merely refuses a little
longer); it is cleared on every `run()` return path — success, refusal,
or error. With the field set, `run()` drops `CAP_SPACE`, then takes the
vCPU object lock and requires `!dying && run_state == Parked` before
latching `Entered { cpu, runner }`. Order is fixed: CDT revalidation
first, latch second — a thread holding a snapshot from before
revocation cannot enter a vCPU whose teardown is in flight.

**The runner-death transition (R-13-1 — the orphaned-`Entered` state is
made unreachable, not repaired).** `Entered` resets when `run()` returns
to its invoker — but this kernel is preemptive at interrupt level, and
`delete_thread`'s existing gates refuse only a `q.current`/
`switch_out_pending` thread (scheduler.rs:2981-2999): without further
machinery a runner preempted inside `run()` would be `Ready` and
deletable, and a deleted runner never returns from `run()`, orphaning
the latch forever — the `Vm` could never pass the park gate, no retry
would converge, and `SYS_PROCESS_EXIT`'s sibling sweep would make the
case self-inflicting. The amendment closes the state rather than
recovering from it: `delete_thread` refuses — with the same
refuse-and-undo-the-dying-mark discipline as the AUD-055 gate
(scheduler.rs:2981-2986) — while `entry.tcb.active_vcpu.is_some()`. A
mid-`run()` thread is then undeletable by construction: on-CPU it is
`q.current` (the existing gate); preempted to `Ready` it trips the new
gate. The orphaned-`Entered` state is unreachable, and §9.8.4's drain
claim ("the in-flight run returns on the guest's next exit") is
guaranteed rather than assumed.

**Rejected alternative — death-test-and-force-park at the gate.** With
`runner` recorded, the park gate could instead test whether the recorded
runner is dead and force-`Parked` the vCPU. Rejected: it leaves the
CPU-side state question — whether a dead thread was switched out with
guest state still loaded — to teardown time instead of making the orphan
state unreachable, and it weakens the §9.8.4 drain guarantee into a
teardown-time cleanup. Prevention at the delete path is the standing
precedent — the TCB-still-inside preflight and the AUD-055 gate refuse
rather than repair.

**The gate.** The phase-2.5 preflight (space.rs:1550, next to the TCB
check) walks the candidate set: for every `Vm` candidate, every occupied
entry of its `vcpu_table` is visited; every standalone `Vcpu` candidate
(a vCPU whose `Vm` is not in this teardown) is visited directly. For each
visited vCPU, under its object lock: if `run_state` is `Entered` → the
visit fails; otherwise `dying` is latched. If any visit fails, every latch
set so far is released and the destroy returns
`Err("Vm-family teardown refused: vCPU still in flight (park it first)")`
— undo-on-refuse per the scheduler.rs:2982 precedent, leaving live vCPUs
fully functional. Symmetrically, in the phase-3 pass a Vm-family candidate
that is *skipped* (still referenced — §9.8) releases the latches it took:
a surviving `Vm`'s vCPUs remain runnable under their surviving caps.

**Who initiates the stop: the capability holder.** `WRITE` on a `Vcpu`
cap is the run/pause right (§1.4); the kernel never force-stops a vCPU.
The stop path is `Vcpu::pause` (§2.1: VMX MTF-injection /
`VMCS_GUEST_ACTIVITY_STATE` HLT, SVM `SVM_INTERCEPT_HLT`), which forces a
controlled exit at the next interceptable event and prevents re-entry
while the pause latch holds; when the in-flight `run()` returns, the vCPU
is `Parked` and the destroy retry succeeds.

**No bounded wait — fail-closed refusal, and why.** Waiting inside
`destroy_cspace` would block while `CAP_SPACE` is held (space.rs:1493,
held across phases 1-4); a runner's exit path can itself need `CAP_SPACE`
(cap-mediated exit handling / IPC), so the wait can deadlock the very
progress it waits for. Fail-closed refusal with caller retry is also the
exact standing precedent — the Running-sibling refusal
(syscall/mod.rs:1062-1090) and `delete_thread`'s refuse-and-undo
(scheduler.rs:2981-2986). There is no PENDING-style deferred record for
Vm teardown (§9.1): the condition is liveness, not post-switch activity,
and the retryer is the caller.

**What the caller observes.** `Err` from `destroy_cspace`, propagated by
`SYS_PROCESS_EXIT` as its error return with the process intact —
identical in shape to today's sibling-Running refusal, retryable at will.
Zero mutation of Vm-family objects; the CSpace slots are already cleared,
the standing preflight contract (space.rs:1545-1549).

**Same-VSpace in-flight coverage.** A `run()` in flight means a host
thread's TCB holds `active_vcpu`; for a sibling thread on the exiting
VSpace the sibling deletion (syscall/mod.rs:1062-1090) refuses whether
that sibling is on-CPU (`q.current`, the existing gate) or preempted to
`Ready` (the `active_vcpu` gate) — before `destroy_cspace` is reached.
The park gate exists for the case that path cannot see: a vCPU entered
by a thread outside the dying process — a delegated run-right, whose
ownership rules are §9.8's.

**Honest bound (named, not hidden).** Cooperative pause guarantees
`Parked` at the next interceptable event; a guest that spins without ever
reaching an interceptable point cannot be force-exited in this design — a
forced exit would need a per-VM doorbell (cross-CPU interrupt into guest
mode), which is new internal machinery and is explicitly **deferred to
the implementation phase** as post-ratification work. It is not required
to express the law: refusal + caller retry is complete and fail-closed
without it.

### 9.5 G-B3-3 — the guest-root liveness gate

**Mechanism.** The analogue of the reaper's active-CR3 test
(scheduler.rs:3255-3262) is the conjunction of two rules:

1. **Sole-carrier rule.** A guest root (EPTP / `VMCB_CONTROL_N_CR3`) is
   referenced *only* through a vCPU control block of the owning `Vm` —
   the kernel keeps no other carrier: no global active-EPT table, no
   per-CPU loaded-root cache. A future per-CPU root cache would count as
   a reference and must be invalidated by the same rule.
2. **Liveness is the park gate.** "No live vCPU references this guest
   root" is precisely "every vCPU of the owning `Vm` is `Parked` or
   freed" — evaluated once at the §9.4 preflight and enforced inside the
   pass by rank order: all `Vcpu` objects (rank 1) are freed — each
   executing its §9.6 hardware detach — before `GuestMemory` (rank 3) is
   reached. A `GuestMemory` candidate still `object_referenced` from
   another CSpace is skipped, not freed; its fate is §9.8's.

**Second-level TLB rule (the shootdown analogue).** Freeing a
`GuestMemory` root issues a guest-TLB invalidation for the retired root
on every CPU that ever ran a vCPU of this `Vm`. **The flush set this
rule names is the `Vm`'s accumulated run-CPU history**: a per-`Vm` CPU
mask — an atomic bitmask on the `Vm`, OR'd at each successful `run()`
entry while the runner already holds the vCPU lock (§7.4 A-13-2 — the
same single/delimited-writer discipline as `active_vcpu`; no additional
lock is needed) — unioned across all of its
vCPUs' whole history — all `Parked` at this point (§9.6). A broadcast
to every virtualization-active CPU is the equivalent, simpler form and
is a legal implementation of this rule; the accumulated mask is the
named, narrowest set.

The union of the *current* `last_cpu` values is **wrong** as the flush
set (R-13-3): it names only each vCPU's most recent CPU, while
ASID-tagged translations (SVM, today — ASIDs exist precisely to keep
TLB state across `vmexit`s) and future VPID-tagged translations (VMX)
persist on every CPU the vCPU ever entered on. A vCPU that ran on CPU
A then migrated leaves stale tags on A; a retired ASID or a reused
EPTP-named page can then alias a later guest's translations there.
`last_cpu` stays correct for the §9.6 `vmclear` target — it records
*currency* (where the VMCS is current now), not *history* — which is
why the two rules name two different sets:

* **VMX:** `INVEPT`, **type 1 single-context** naming the retired EPTP
  (`InveptType::SingleContext`, `invept_instruction`, vmx.rs) — the
  type is chosen because the retirement targets exactly one EPT root;
  the hardware-fallback ladder is single-context → all-context
  (`InveptType::AllContext`, bit 26 of `IA32_VMX_EPT_VPID_CAP`) → **no
  `INVEPT` at all (bit 20 clear) = the retirement fails and the
  `GuestMemory` quarantines** — silently dropping the flush while
  freeing the tables is the alias-a-future-guest shape this rule
  exists to prevent, so unsupported `INVEPT` is fail-closed. With
  VPID not enabled (today: only the `IA32_VMX_EPT_VPID_CAP` probe
  exists, vmx.rs:71,2354-2368) each VM exit already invalidates
  EPT-derived translations, so the `INVEPT` is belt-and-braces — it is
  still specified so the rule survives a future VPID enablement.
* **SVM:** the narrowest available ASID-scoped flush —
  flush-by-ASID where `SVM_FEATURE_FLUSH_BY_ASID` is present
  (`svm_asid_flush`, `VMEXIT_FLUSH_BY_ASID`), else the flush-entire-TLB
  scrub (`VMEXIT_FLUSH_ALL`) — issued for **each** ASID of the retiring
  `Vm` on each CPU of the named flush set (the `Svm` teardown arm issues
  them directly on the current CPU; remote flush-set CPUs go through
  the `vm_doorbell` `SvmAsidFlush` op, whose handler lazily programs
  `EFER.SVME`/`VM_HSAVE_PA` before `VMEXIT` — legal on any 64-bit CPU,
  no `VMXON`-style gate). `Npt::retire` runs before the table pages
  free; `Ept::retire` marks the EPTP invalid on drop.
* **Identity non-reuse (the allocator side of the flush rule).** ASIDs
  come from the global `ASID_ALLOCATOR` (vm.rs): monotonic `alloc`, and
  `retire` puts the identity on a retired list that `alloc` **never**
  issues — reissue requires an explicit `commit` naming the exact
  retired set, which is called only after every flush-set CPU has
  scrubbed the retired values. Exhaustion (ASID space `0..asid_count`
  with none retired) is `Err` at `Vcpu::create` — fail-closed, never a
  silent wrap. The §9.3 rank order makes this safe: vCPU frees (rank 1)
  retire the ASIDs, the `GuestMemory` flush (rank 3) commits them.

**When evaluated: preflight, not the reaper.** A parked vCPU's guest root
is memory, not load state — no CPU holds it active, so the
deferred-activity window that forces VSpaces into `PENDING_EXIT_VSPACES`
has no analogue here. That is a design claim with its justification
recorded: `destroy_vspace` retries because a just-switched-out CR3 is
still loaded on the old CPU; a `Parked` vCPU has already returned through
its exit path, so nothing is loaded. If a future vCPU parking transition
were ever made asynchronous, the guest-root gate would have to move to a
reaper sweep — recorded as the trigger that would reopen this decision.

### 9.6 G-B3-4 — per-Vm hardware teardown + the SVME policy decision

**VMX, per-vCPU.** A `Vcpu` free — a rank-1 candidate free *or* the
per-entry detach a `Vm` free runs inside its `vcpu_table` drop (§9.3
rank 2, R-13-2) — executes `vmclear` on its VMCS's
physical address **iff the VMCS was ever made current** (vmptrld'd —
i.e., the vCPU ran at least once). A never-run vCPU's VMCS has no launch
state anywhere; its page is freed directly and no `vmclear` is needed —
nor would one be legal, since `vmclear` requires the executing CPU to be
in VMX operation and a CPU that ran nothing may never have executed
`vmxon`.

For a run vCPU the `vmclear` executes on the CPU recorded as the vCPU's
`last_cpu` (the CPU its most recent `run()` entered on):

* `last_cpu == current` — direct `vmclear` (the `vmclear_instruction`
  wrapper, vmx.rs:2456 precedent).
* `last_cpu` is another CPU — a synchronous remote call through the
  **`vm_doorbell` coordinator** (vm_doorbell.rs — vector 249, the same
  serialized publish/serve/ack pattern as the TLB-shootdown
  coordinator, on a separate request word so a VMCS/EPTP request can
  never alias a CR3 shootdown): the request is posted, the remote CPU's
  vector-249 handler executes the op and acknowledges, the teardown
  waits for the completion ack — including its error mask — before
  freeing. Bounded: the vCPU is `Parked`, so the remote CPU is not
  inside its guest and services the call normally; the remote handler
  touches no `CAP_SPACE` and takes no lock, so the `CAP_SPACE`-held
  teardown cannot deadlock it. **Readiness gate (the honest residual
  boundary):** `vmclear` needs the remote CPU in VMX operation — the
  handler checks `vmx_operation_on(cpu)` (recorded by `init_bsp_vmxon`;
  only BSP is marked today). A remote CPU outside VMX operation records
  an error bit; the initiator quarantines the vCPU rather than freeing
  a VMCS that may still be current there. The §9.6 claim "the remote
  CPU is necessarily in VMX operation — it ran a vCPU" holds *once a
  vCPU has actually run there*; it does not license per-AP VMXON
  bring-up as a teardown step — recorded, not hidden. SVM has no such
  gate: a `Parked` VMCB is not current on any CPU, so no remote call is
  needed at all (F-14-C); the per-ASID translation retirement is the
  §9.5 `GuestMemory` flush below.

Then the `Vmcs`/`VmxRegion` page is freed (the `Drop` precedent).

**VMX, per-Vm: no `vmxoff`.** `vmxoff` exits VMX operation on the whole
CPU — it is session-scoped, not `Vm`-scoped. Today's only caller is the
BSP-global smoke path (`vmxoff_bsp`, vmx.rs:3470-3494). Per-`Vm`
teardown therefore does **not** execute `vmxoff`: the CPU remains in VMX
root operation with zero live VMCSs, which is inert — root mode is the
kernel's own mode. The VMXON region is likewise a per-CPU session object
(today `BSP_HOST.vmxon`), allocated at first use on a CPU and released
only by a full hypervisor-shutdown path (none exists today; recorded,
not hidden).

**SVM — the F-12-1 decision: `EFER.SVME`-set-for-lifetime is ratified at
design level.** No `svm_disable` path is specified. Justification:

1. *Symmetry.* The VMX side has no per-`Vm` `vmxoff` either; CPU
   root-mode state is session-scoped on both backends. A one-sided SVME
   restore would encode an asymmetry the object model does not have.
2. *No exposure.* `EFER.SVME` merely permits the SVM instructions; with
   no live VMCB there is no guest-reachable consequence, and the kernel
   holds the only code paths that issue `VMRUN`.
3. *Cost asymmetry.* A safe restore needs a per-CPU live-`Vm` count plus
   shutdown ordering (clearing SVME while another `Vm`'s vCPU could
   still run is unsound) — machinery that buys nothing under the
   ratified object model, since no consumer requires virtualization to
   be turned *off*.
4. *Continuity.* F-12-1 already recorded this posture as acceptable for
   smoke scope; this clause makes it the stated contract rather than an
   accident.

**Written consequence.** Once `enable_svme` (svm.rs:3551) runs on a CPU,
`EFER.SVME` stays set for the remainder of the boot on that CPU;
equivalently, a CPU that has entered VMX operation stays in root mode
until a future BSP-global shutdown path invokes `vmxoff`. The per-CPU
host-save area (`MSR_VM_HSAVE_PA`, svm.rs:3568; `ensure_hsave`,
svm.rs:386) is a session object of the same lifetime — the §1.2 row
reading "`hsave: SvmPage`" per `Vcpu` is clarified: the page is
**per-CPU session state** referenced by each `vmrun` (`svm_vmrun_stub`'s
`host_save_pa` parameter, svm.rs:3588), not a per-`Vcpu` owned page, and
is not freed at `Vm` teardown. If a later phase ever requires VMX/SVM to
be switched *off* (e.g. a kexec-style handoff), the mechanism is a
per-CPU live-`Vm` count with `vmxoff`/SVME-restore on the last destroy —
a named possible extension, not part of this contract.

**Failure rule — quarantine, never panic, never wedge.** A `vmclear` on
a `Parked` vCPU's VMCS can only fail on a kernel-invariant violation
(invalid VMCS operand, or the CPU not in VMX operation — excluded
because the vCPU having run on that CPU implies its session entered
VMXON, and no per-`Vm` `vmxoff` exists to have left it). On such a
failure the teardown logs a `[TEARDOWN]` line naming the object, leaves
the object entry in the registry (its slot is already cleared — a
visible, bounded leak), counts it in the teardown report, and continues
the pass — the reaper's "leak visibly rather than wedge" discipline
(scheduler.rs:3273-3279), and fail-closed over panic on a
syscall-reachable path.

### 9.7 Failure surface and retry contract (summary)

| Condition | Where checked | Result | Caller contract |
|---|---|---|---|
| `Tcb` cap inside | phase-2.5 preflight (existing, space.rs:1550) | `Err`, no object freed | release TCB caps, retry |
| runner `delete_thread` while its vCPU is `Entered` (`active_vcpu.is_some()`), incl. the `SYS_PROCESS_EXIT` sibling sweep | `delete_thread`'s `active_vcpu` gate (§9.4, AUD-055 refuse-and-undo discipline) | `Err`, dying mark undone, thread left alive | retry after `run()` returns — the vCPU is then `Parked` and `active_vcpu` cleared |
| vCPU `Entered` / `Vm` has in-flight vCPU | §9.4 park gate | `Err`, zero Vm-family mutation (latches released), slots already cleared | `Vcpu::pause` the in-flight vCPUs, retry |
| unknown root / tree overflow / candidates overflow | phases 1-2 (existing) | `Err`, standing partial-state contract | retry per existing semantics |
| backend op failure in the pass | in-pass, §9.6 | quarantine + log + continue | surfaced in report; not caller-retryable |
| `GuestMemory` still referenced elsewhere | `object_referenced` skip (existing) | skipped, not freed | §9.8 delegation rules |
| pending-exit table full | `record_pending_exit` (existing, syscall/mod.rs:1094) | `Err`, process intact | retry |

**Lock-order rule.** The park gate takes each vCPU's object lock while
`CAP_SPACE` is held; the order is fixed `CAP_SPACE → vcpu-object-lock`
and never the reverse — `run()` resolves and revalidates its cap (under
`CAP_SPACE`) and drops it *before* taking the vCPU lock to latch
`Entered`. The remote-`vmclear` handler takes neither lock. The
`active_vcpu` field adds no edge: it is a self-write by the on-CPU
runner under the §7.4 A-13-1 discipline (atomic cell, or the runner's
own `THREADS` lock — legal under `CAP_SPACE` since the forbidden
direction is `THREADS → CAP_SPACE`, never the reverse) and a read inside
`delete_thread`'s existing TCB access discipline.

### 9.8 Delegation-scoped ordering (cross-CSpace) — G-B3-5

The cross-CSpace half of the ordering law: what happens when a
Vm-family cap is minted into a sub-component's CSpace and the
delegating CSpace is later torn down.

**Decision — delegation never pins; delegated authority is revoked
in-scope, and object reclamation is last-*valid*-reference, not
last-slot.** No delegated cap extends the life of a Vm-family object
past its delegator's teardown, and no delegate's unswept slot delays
the ordered pass.

1. **Mint-scope = revocation-scope.** A delegated cap is created only
   by mint/grant, which derives a CDT *child* of the source cap's node
   (`derive_cdt_node`, space.rs:868,889). `CDT::revoke`
   (cdt.rs:125-190) walks post-order — children before parents — so
   phase-2 revocation of any cap inside the dying CSpace invalidates
   its entire subtree, *including descendants installed in foreign
   cnodes*. Every cap the dying CSpace delegated dies in the same
   phase, with no foreign cooperation and no negotiation protocol.

2. **Two orders, both specified.** Authority ordering across CSpaces
   follows CDT depth: a delegate can never outlive the authority it
   was derived from (children die first — free-first-forbidden is
   CDT-structural). Object ordering within the freed set follows
   `teardown_rank` (§9.3). The two cannot conflict: the CDT decides
   which objects *become* freeable; the rank orders the frees of
   whatever the pass collects.

3. **Reference test is validity-aware — the one refinement the gap
   needs.** `object_referenced` (space.rs:1674-1686) counts any
   installed slot, including a revoked-but-unswept foreign one: stale
   slots are removed only by the global sweep in
   `revoke_cap_in_slot` (space.rs:1022-1036) or the holding CSpace's
   own teardown, and `lookup_slot_cap` (space.rs:391-460) does not
   check validity. Counting a dead slot as a reference is
   conservative — it biases toward leak, never UAF — but it would let
   a dead delegate's unswept slot defer a `GuestMemory` free past its
   `Vm`'s teardown, breaking the rank contract's completeness. So for
   **Vm-family objects the reference predicate counts only caps whose
   CDT node is still valid at check time** (`CDT::is_valid`,
   cdt.rs:193-199). For non-Vm-family objects the existing
   conservative predicate is unchanged — widening it is outside this
   design's authority and is recorded as a scoped decision.

4. **In-flight runner drain.** A delegate thread mid-`run()` holds a
   resolved cap plus live CPU state; revocation kills re-entry (the
   §9.4 entry contract revalidates the CDT node) but not the in-flight
   cycle. The `run()` returns on the guest's next exit — a guarantee,
   not an assumption: the runner is undeletable for the whole in-flight
   span (its TCB's `active_vcpu` trips the §9.4 delete-refusal whether
   the thread is on-CPU or preempted to `Ready`), so no runner-death
   can orphan the `Entered` latch. The vCPU then sits `Parked` under a
   dead cap, and the delegating teardown's park-gate refusal (§9.4)
   succeeds on retry. No force-stop is needed for correctness — the
   §9.4 never-exiting-guest bound stands as stated.

5. **What the delegate observes.** Its delegated cap dies with the
   delegator: the stale slot may still resolve by lookup, but every
   Vm-family op revalidates the CDT node at entry, so all delegated
   operations fail exactly as if the slot were empty. There is no
   delegation-death notification; a component that must learn of
   teardown runs its own lifecycle protocol above CPtr semantics —
   the ADR-0001 position applied verbatim.

6. **Consistency vs ADR-0001 (cptr identity / slot reuse).** The
   protocol never tracks an object by CPtr: teardown candidates are
   `(CapType, object_ref)` pairs; `run_state` (including the `runner`
   thread index inside `Entered`)/`dying`/`last_cpu` live on the vCPU
   object reached via `object_ref`, and `active_vcpu` on the runner's
   TCB is likewise an object reference, not a cap. ADR-0001's
   internal-reference rule — persistent identity uses
   index-plus-generation, never CPtr re-resolution — is honored by
   construction. A delegate reusing its revoked slot afterwards is
   ordinary ADR-0001 namespace semantics: the stale cap cannot alias
   a future object.

7. **Consistency vs ADR-0002 (SharedFrame lifecycle).** ADR-0002's
   revocation boundary carries over verbatim: revoking a delegated
   `GuestMemory` cap prevents future operations through it; it does
   not by itself remove mappings already installed. The divergence
   from SharedFrame's open lifecycle question is structural and must
   be stated: guest-physical mappings are properties of the
   `GuestMemory` object in kernel-owned EPT/NPT tables (§9.2), never
   materialized into the delegate's VSpace — so there is no
   per-mapping unwind on the delegate side to protocol over.
   Reclamation is wholesale at `GuestMemory` free, which cannot run
   while any *valid* delegated cap references the object. The
   ADR-0002 rule that an IPC transfer must not create or alter
   mappings is untouched: delegation moves capabilities, never
   mappings.

8. **Net law (the §1.5 extension across delegation boundaries).**
   Within one teardown, `vCPU → Vm → memory` is `teardown_rank`
   (§9.3). Across CSpaces: delegated authority dies at the
   delegator's phase-2 revocation (CDT depth order), a Vm-family
   object becomes freeable when its last *valid* cap is gone, and
   rank order then applies to whatever the freeing pass collects.
   Composition consequence: a `Vm` can never be freed while any of
   its vCPUs is `Entered` (the §9.4 gate is the one liveness check
   that survives delegation, because it lives on the object, not in
   a cap), and a `GuestMemory` can never be freed while a live
   delegate could still name it — the two halves close the §8.4
   G-B3-5 gap.
