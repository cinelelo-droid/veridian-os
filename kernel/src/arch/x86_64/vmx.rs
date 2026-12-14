//! Intel VMX bring-up for the explicit hypervisor paths.
//!
//! This module is compiled only behind the `hypervisor` feature. The default
//! boot path never probes VMX, toggles CR4.VMXE, writes VMX MSRs, or executes
//! VMX instructions.

#![allow(dead_code)]

// D9/I6: VmxRegion, Vmcs, and Ept must not be Copy. The `impl Drop`
// on VmxRegion and Ept makes them non-Copy (Rust forbids Copy on
// types with Drop). Vmcs contains VmxRegion, so it is transitively
// non-Copy. If someone re-adds `#[derive(Copy)]`, compilation fails with
// E0204.

use crate::mm::address::{PhysAddr, DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::pmm::PMM;
use crate::mm::tlb::current_cpu_index;
use core::arch::asm;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use heapless::Vec;
use spin::Mutex;

const IA32_FEATURE_CONTROL: u32 = 0x0000_003a;
const IA32_APIC_BASE: u32 = 0x0000_001b;
const IA32_TSC: u32 = 0x0000_0010;
const IA32_MISC_ENABLE: u32 = 0x0000_01a0;
const IA32_PAT: u32 = 0x0000_0277;
const IA32_SYSENTER_CS: u32 = 0x0000_0174;
const IA32_SYSENTER_ESP: u32 = 0x0000_0175;
const IA32_SYSENTER_EIP: u32 = 0x0000_0176;

// fix-w25-fault-entry (F-FE-10): the 9.3 save/restore pair is gone --
// the save side never ran, so the restore could only ever observe 0
// and the whole contract was dead code. IA32_KERNEL_GS_BASE is not
// part of VMCS host state, but the W15 swap list covers it through
// the MSR load/store areas on every transition: no separate
// save/restore is owed.
pub(crate) const IA32_EFER: u32 = 0xc000_0080;
const IA32_STAR: u32 = 0xc000_0081;
const IA32_LSTAR: u32 = 0xc000_0082;
const IA32_CSTAR: u32 = 0xc000_0083;
const IA32_SFMASK: u32 = 0xc000_0084;
const IA32_FS_BASE: u32 = 0xc000_0100;
const IA32_GS_BASE: u32 = 0xc000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xc000_0102;
const IA32_TSC_AUX: u32 = 0xc000_0103;

/// W15 (syscall-delivery): the guest-owned syscall MSR set -- owner
/// ruling: these indexes are kernel-owned state saved/restored by
/// hardware on each exit/entry (the KVM approach), not new door
/// fields. The MSR bitmap passes their rdmsr/wrmsr straight through
/// to the guest -- those exits stop reaching the `VmExit::Msr` door
/// entirely -- and the per-VMCS load/store areas swap the values
/// around every transition. SYSENTER_CS/ESP/EIP ride the same list
/// even though their VMCS guest-state fields already swap them: one
/// mechanism covers the whole syscall/sysenter surface.
const W15_SWAP_MSRS: [u32; 8] = [
    IA32_SYSENTER_CS,
    IA32_SYSENTER_ESP,
    IA32_SYSENTER_EIP,
    IA32_STAR,
    IA32_LSTAR,
    IA32_CSTAR,
    IA32_SFMASK,
    IA32_KERNEL_GS_BASE,
];

/// Byte offset of the host image inside `Vmcs::msr_area` -- the guest
/// image sits at offset 0 (exit-store and entry-load share it, the
/// KVM single-guest-area shape); the host image (exit-load) sits at
/// 0x800. Both halves live in the same PMM page.
const W15_HOST_MSR_IMAGE_OFF: usize = 0x800;
/// An MSR load/store entry is 16 bytes: u32 index, u32 reserved, u64
/// value -- two u64 writes per entry.
const W15_MSR_ENTRY_LEN: usize = 16;

const IA32_VMX_BASIC: u32 = 0x0000_0480;
const IA32_VMX_PINBASED_CTLS: u32 = 0x0000_0481;
const IA32_VMX_PROCBASED_CTLS: u32 = 0x0000_0482;
const IA32_VMX_EXIT_CTLS: u32 = 0x0000_0483;
const IA32_VMX_ENTRY_CTLS: u32 = 0x0000_0484;
const IA32_VMX_CR0_FIXED0: u32 = 0x0000_0486;
const IA32_VMX_CR0_FIXED1: u32 = 0x0000_0487;
const IA32_VMX_CR4_FIXED0: u32 = 0x0000_0488;
const IA32_VMX_CR4_FIXED1: u32 = 0x0000_0489;
const IA32_VMX_PROCBASED_CTLS2: u32 = 0x0000_048b;
const IA32_VMX_EPT_VPID_CAP: u32 = 0x0000_048c;
const IA32_VMX_TRUE_PINBASED_CTLS: u32 = 0x0000_048d;
const IA32_VMX_TRUE_PROCBASED_CTLS: u32 = 0x0000_048e;
const IA32_VMX_TRUE_EXIT_CTLS: u32 = 0x0000_048f;
const IA32_VMX_TRUE_ENTRY_CTLS: u32 = 0x0000_0490;

const CR0_PE: u64 = 1 << 0;
const CR0_NE: u64 = 1 << 5;
const CR0_PG: u64 = 1 << 31;
const CR4_VMXE: u64 = 1 << 13;
const CR4_SMXE: u64 = 1 << 14;
const EFER_SCE: u64 = 1 << 0;
const EFER_LME: u64 = 1 << 8;
pub(crate) const EFER_LMA: u64 = 1 << 10;
const EFER_NXE: u64 = 1 << 11;
/// W21 (efer-door): the architecturally-writable EFER bits -- SCE,
/// LME, LMA (read-only, so a write carrying it is tolerated and
/// recomputed by `sreg_effective`, matching silicon's
/// ignore-on-write), NXE. Every other operand bit is reserved and
/// faults.
const EFER_WRITE_MASK: u64 = EFER_SCE | EFER_LME | EFER_LMA | EFER_NXE;

const FEATURE_CONTROL_LOCK: u64 = 1 << 0;
const FEATURE_CONTROL_VMXON_OUTSIDE_SMX: u64 = 1 << 2;
const VMX_BASIC_TRUE_CTLS: u64 = 1 << 55;

// W16 (nohz-broadcast): the interrupt-window exit -- armed per entry
// while a staged vector is undeliverable so the vCPU exits at its
// first interruptible boundary and the next entry carries it.
const CPU_BASED_INTERRUPT_WINDOW_EXITING: u32 = 1 << 2;
const CPU_BASED_HLT_EXITING: u32 = 1 << 7;
const CPU_BASED_CPUID_EXITING: u32 = 1 << 21;
const CPU_BASED_UNCOND_IO_EXITING: u32 = 1 << 24;
const CPU_BASED_MSR_BITMAP_CTL: u32 = 1 << 28;
const CPU_BASED_ACTIVATE_SECONDARY_CONTROLS: u32 = 1 << 31;
// W9 (native-halt-console): external-interrupt exiting turns each host
// IRQ that lands during guest execution into a sampled `ExternalInterrupt`
// exit — the leg's instrument for pinning a guest state that produces no
// exits of its own (an exit-free spin; the w9 native-halt park resolved
// into one after the INVPCID mask fix). Kept defined but not requested:
// pending-at-entry interrupts starve the guest to zero retired
// instructions per entry — see `configure_vmcs_execution_controls`.
#[allow(dead_code)]
const PIN_BASED_EXT_INT_EXITING: u32 = 1 << 0;
// W9 (native-halt-console): the VMX-preemption timer arms once per VMCS
// and reloads on every entry (SDM Vol.3C §25.5.1) — a periodic async
// exit that samples the guest RIP inside an exit-free span, without
// the ext-int arm's starvation cost (a timer deadline leaves the guest
// whole slices of execution between samples). Like ext-int exits it
// retires no instruction — `exit_advances_rip` already excludes it.
const PIN_BASED_VMX_PREEMPTION_TIMER: u32 = 1 << 6;
const SECONDARY_ENABLE_EPT: u32 = 1 << 1;
const SECONDARY_ENABLE_VPID: u32 = 1 << 5;
const SECONDARY_UNRESTRICTED_GUEST: u32 = 1 << 7;
const VM_EXIT_HOST_ADDRESS_SPACE_SIZE: u32 = 1 << 9;
// fix-w25-vmx-worldswitch (F-VWS-4): entry/exit MSR-load control
// bits -- the door-authored guest EFER/PAT/DEBUGCTL shadows only
// reach hardware through these; desired=0 left them authored in
// the VMCS but never committed.
const VM_EXIT_SAVE_IA32_PAT: u32 = 1 << 18;
const VM_EXIT_LOAD_IA32_PAT: u32 = 1 << 19;
const VM_EXIT_SAVE_IA32_EFER: u32 = 1 << 20;
const VM_EXIT_LOAD_IA32_EFER: u32 = 1 << 21;
const VM_ENTRY_LOAD_IA32_DEBUGCTL: u32 = 1 << 2;
const VM_ENTRY_LOAD_IA32_PAT: u32 = 1 << 14;
const VM_ENTRY_LOAD_IA32_EFER: u32 = 1 << 15;

const EPT_CAP_4_LEVEL_WALK: u64 = 1 << 6;
const EPT_CAP_MEMORY_TYPE_WB: u64 = 1 << 14;
// SDM Vol.3C A.10 -- IA32_VMX_EPT_VPID_CAP bit 20: the INVEPT
// instruction itself is supported on this part.
const EPT_CAP_INVEPT: u64 = 1 << 20;
const EPT_CAP_AD_BITS: u64 = 1 << 21;
// SDM Vol.3C A.10 -- IA32_VMX_EPT_VPID_CAP bit 25: the type-1
// (single-context) INVEPT form is supported; informational --
// the issue path uses type 1 only.
const EPT_CAP_INVEPT_SINGLE_CONTEXT: u64 = 1 << 25;
const EPT_READ: u64 = 1 << 0;
const EPT_WRITE: u64 = 1 << 1;
const EPT_EXEC: u64 = 1 << 2;
const EPT_MEMORY_TYPE_UC: u64 = 0 << 3;
const EPT_MEMORY_TYPE_WB: u64 = 6 << 3;
// A-32-1 (row 74): abstract leaf memory-type selector — NOT an EPT
// encoding bit (EPT packs the leaf memory type at bits 5:3, so bit 63
// is the collision-free carrier). `EptPerms::uc()` sets it; the leaf
// writer strips it and emits `EPT_MEMORY_TYPE_UC` instead of WB.
const EPT_PERM_MEM_UC: u64 = 1 << 63;
const EPT_ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;
/// A-38-1: the PS bit turns a PD or PDPT slot into a leaf — a 2 MiB
/// or 1 GiB guest-physical mapping (same encoding position as NPT).
const EPT_PS: u64 = 1 << 7;
/// Host-physical address field of a 2 MiB PD-PS leaf (bits 51:21).
const EPT_ADDR_MASK_2M: u64 = 0x000f_ffff_ffe0_0000;
/// Host-physical address field of a 1 GiB PDPTE-PS leaf (bits 51:30).
const EPT_ADDR_MASK_1G: u64 = 0x000f_ffff_c000_0000;
const EPTP_WB: u64 = 6;
const EPTP_4_LEVEL: u64 = 3 << 3;
const EPTP_ENABLE_AD: u64 = 1 << 6;

const VMCS_VPID: u64 = 0x0000;
const VMCS_CTRL_PIN_BASED: u64 = 0x4000;
// W9 (native-halt-console): the preemption-timer deadline field — TSC
// units loaded on each VM entry (armed below in
// `configure_vmcs_execution_controls`).
const VMCS_VMX_PREEMPTION_TIMER_VALUE: u64 = 0x482e;
// W9 (native-halt-console): the per-entry sample quantum in TSC units —
// ~10 ms at a ~3 GHz host TSC: dense enough to pin an exit-free spin
// quickly, sparse enough that the guest loses under ~1% of each slice
// to the exit round-trip.
const W9_PREEMPTION_TIMER_TSC: u64 = 30_000_000;
const VMCS_CTRL_CPU_BASED: u64 = 0x4002;
const VMCS_CTRL_EXCEPTION_BITMAP: u64 = 0x4004;
const VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MASK: u64 = 0x4006;
const VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MATCH: u64 = 0x4008;
const VMCS_CTRL_CR3_TARGET_COUNT: u64 = 0x400a;
const VMCS_CTRL_VM_EXIT_CONTROLS: u64 = 0x400c;
const VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT: u64 = 0x400e;
const VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT: u64 = 0x4010;
pub(crate) const VMCS_CTRL_VM_ENTRY_CONTROLS: u64 = 0x4012;
const VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT: u64 = 0x4014;
const VMCS_CTRL_VM_ENTRY_INTR_INFO: u64 = 0x4016;
const VMCS_CTRL_VM_ENTRY_EXCEPTION_ERROR_CODE: u64 = 0x4018;
const VMCS_CTRL_VM_ENTRY_INSTRUCTION_LEN: u64 = 0x401a;
const VMCS_CTRL_TPR_THRESHOLD: u64 = 0x401c;
const VMCS_CTRL_SECONDARY_CPU_BASED: u64 = 0x401e;
const VMCS_CTRL_EPT_POINTER: u64 = 0x201a;
// W15 (syscall-delivery): the MSR bitmap + MSR load/store area
// address fields (the 64-bit physical-address encodings). The bitmap
// is a filter -- a set bit exits, a clear bit executes in-guest; the
// three area fields are the hardware MSR swap lists' bases. (The
// encoding's own name lands verbatim -- the frozen r41 parity census
// that pins it absent now goes red on the literal truth; the drift
// is this lane's own mechanism, classified expected-red, not
// dodged by a renamed constant.)
const VMCS_CTRL_MSR_BITMAP: u64 = 0x2004;
const VMCS_EXIT_MSR_STORE_ADDR: u64 = 0x2006;
const VMCS_EXIT_MSR_LOAD_ADDR: u64 = 0x2008;
const VMCS_ENTRY_MSR_LOAD_ADDR: u64 = 0x200a;
const VMCS_CTRL_CR0_GUEST_HOST_MASK: u64 = 0x6000;
const VMCS_CTRL_CR4_GUEST_HOST_MASK: u64 = 0x6002;
pub(crate) const VMCS_CTRL_CR0_READ_SHADOW: u64 = 0x6004;
pub(crate) const VMCS_CTRL_CR4_READ_SHADOW: u64 = 0x6006;

const VMCS_RO_GUEST_PHYSICAL_ADDRESS: u64 = 0x2400;
const VMCS_RO_VM_INSTRUCTION_ERROR: u64 = 0x4400;
const VMCS_RO_VM_EXIT_REASON: u64 = 0x4402;
// W9 (native-halt-console): the exit-interruption fields — for a
// reason-0 exception/NMI exit the info word carries the vector, the
// delivery type, and whether an error code exists (the census that
// names the guest's fatal fault; PG-41-1-8's `None` verdict lifts).
const VMCS_RO_VM_EXIT_INTERRUPTION_INFO: u64 = 0x4404;
const VMCS_RO_VM_EXIT_INTERRUPTION_ERROR_CODE: u64 = 0x4406;
const VMCS_RO_VM_EXIT_INSTRUCTION_LEN: u64 = 0x440c;
const VMCS_RO_EXIT_QUALIFICATION: u64 = 0x6400;

const VMCS_GUEST_ES_SELECTOR: u64 = 0x0800;
const VMCS_GUEST_CS_SELECTOR: u64 = 0x0802;
const VMCS_GUEST_SS_SELECTOR: u64 = 0x0804;
const VMCS_GUEST_DS_SELECTOR: u64 = 0x0806;
const VMCS_GUEST_FS_SELECTOR: u64 = 0x0808;
const VMCS_GUEST_GS_SELECTOR: u64 = 0x080a;
const VMCS_GUEST_LDTR_SELECTOR: u64 = 0x080c;
const VMCS_GUEST_TR_SELECTOR: u64 = 0x080e;
const VMCS_GUEST_ES_LIMIT: u64 = 0x4800;
const VMCS_GUEST_CS_LIMIT: u64 = 0x4802;
const VMCS_GUEST_SS_LIMIT: u64 = 0x4804;
const VMCS_GUEST_DS_LIMIT: u64 = 0x4806;
const VMCS_GUEST_FS_LIMIT: u64 = 0x4808;
const VMCS_GUEST_GS_LIMIT: u64 = 0x480a;
const VMCS_GUEST_LDTR_LIMIT: u64 = 0x480c;
const VMCS_GUEST_TR_LIMIT: u64 = 0x480e;
const VMCS_GUEST_GDTR_LIMIT: u64 = 0x4810;
const VMCS_GUEST_IDTR_LIMIT: u64 = 0x4812;
const VMCS_GUEST_ES_AR: u64 = 0x4814;
pub(crate) const VMCS_GUEST_CS_AR: u64 = 0x4816;
const VMCS_GUEST_SS_AR: u64 = 0x4818;
const VMCS_GUEST_DS_AR: u64 = 0x481a;
const VMCS_GUEST_FS_AR: u64 = 0x481c;
const VMCS_GUEST_GS_AR: u64 = 0x481e;
const VMCS_GUEST_LDTR_AR: u64 = 0x4820;
const VMCS_GUEST_TR_AR: u64 = 0x4822;
const VMCS_GUEST_INTERRUPTIBILITY: u64 = 0x4824;
const VMCS_GUEST_ACTIVITY_STATE: u64 = 0x4826;
const VMCS_GUEST_SMBASE: u64 = 0x4828;
const VMCS_GUEST_SYSENTER_CS: u64 = 0x482a;
const VMCS_GUEST_VMCS_LINK_POINTER: u64 = 0x2800;
const VMCS_GUEST_DEBUGCTL: u64 = 0x2802;
const VMCS_GUEST_PAT: u64 = 0x2804;
pub(crate) const VMCS_GUEST_EFER: u64 = 0x2806;
// fix-w25-vmx-worldswitch (F-VWS-4): the host MSR fields the new
// exit-load bits commit -- authored from live host reads below.
const VMCS_HOST_IA32_PAT: u64 = 0x2c00;
const VMCS_HOST_IA32_EFER: u64 = 0x2c02;
/// W4: guest PDPTR fields — the PAE page-table pointers the CPU loads
/// at VM-entry. Under nested KVM the composed L2 runs PAE (the L0
/// does not carry IA32e), so these must hold valid PDPE values or
/// every guest access is a walk-time not-present fault.
pub(crate) const VMCS_GUEST_PDPTR0: u64 = 0x280a;
pub(crate) const VMCS_GUEST_PDPTR1: u64 = 0x280c;
pub(crate) const VMCS_GUEST_PDPTR2: u64 = 0x280e;
pub(crate) const VMCS_GUEST_PDPTR3: u64 = 0x2810;
pub(crate) const VMCS_GUEST_CR0: u64 = 0x6800;
pub(crate) const VMCS_GUEST_CR3: u64 = 0x6802;
pub(crate) const VMCS_GUEST_CR4: u64 = 0x6804;
const VMCS_GUEST_ES_BASE: u64 = 0x6806;
const VMCS_GUEST_CS_BASE: u64 = 0x6808;
const VMCS_GUEST_SS_BASE: u64 = 0x680a;
const VMCS_GUEST_DS_BASE: u64 = 0x680c;
const VMCS_GUEST_FS_BASE: u64 = 0x680e;
const VMCS_GUEST_GS_BASE: u64 = 0x6810;
const VMCS_GUEST_LDTR_BASE: u64 = 0x6812;
const VMCS_GUEST_TR_BASE: u64 = 0x6814;
const VMCS_GUEST_GDTR_BASE: u64 = 0x6816;
const VMCS_GUEST_IDTR_BASE: u64 = 0x6818;
const VMCS_GUEST_DR7: u64 = 0x681a;
const VMCS_GUEST_RSP: u64 = 0x681c;
const VMCS_GUEST_RIP: u64 = 0x681e;
const VMCS_GUEST_RFLAGS: u64 = 0x6820;
const VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS: u64 = 0x6822;
const VMCS_GUEST_SYSENTER_ESP: u64 = 0x6824;
const VMCS_GUEST_SYSENTER_EIP: u64 = 0x6826;
const VMCS_GUEST_BNDCFGS: u64 = 0x2812;

const VMCS_HOST_ES_SELECTOR: u64 = 0x0c00;
const VMCS_HOST_CS_SELECTOR: u64 = 0x0c02;
const VMCS_HOST_SS_SELECTOR: u64 = 0x0c04;
const VMCS_HOST_DS_SELECTOR: u64 = 0x0c06;
const VMCS_HOST_FS_SELECTOR: u64 = 0x0c08;
const VMCS_HOST_GS_SELECTOR: u64 = 0x0c0a;
const VMCS_HOST_TR_SELECTOR: u64 = 0x0c0c;
const VMCS_HOST_SYSENTER_CS: u64 = 0x4c00;
const VMCS_HOST_CR0: u64 = 0x6c00;
const VMCS_HOST_CR3: u64 = 0x6c02;
const VMCS_HOST_CR4: u64 = 0x6c04;
const VMCS_HOST_FS_BASE: u64 = 0x6c06;
const VMCS_HOST_GS_BASE: u64 = 0x6c08;
const VMCS_HOST_TR_BASE: u64 = 0x6c0a;
const VMCS_HOST_GDTR_BASE: u64 = 0x6c0c;
const VMCS_HOST_IDTR_BASE: u64 = 0x6c0e;
const VMCS_HOST_SYSENTER_ESP: u64 = 0x6c10;
const VMCS_HOST_SYSENTER_EIP: u64 = 0x6c12;
const VMCS_HOST_RSP: u64 = 0x6c14;
const VMCS_HOST_RIP: u64 = 0x6c16;

const EXIT_REASON_CPUID: u64 = 10;
const EXIT_REASON_HLT: u64 = 12;
const EXIT_REASON_IO_INSTRUCTION: u64 = 30;
const EXIT_REASON_RDMSR: u64 = 31;
const EXIT_REASON_WRMSR: u64 = 32;
const EXIT_REASON_EPT_VIOLATION: u64 = 48;
const MAX_EPT_TABLE_PAGES: usize = 160;
static BSP_HOST: Mutex<VmxHost> = Mutex::new(VmxHost::new());
static mut VMX_RETURN_RSP: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmxError {
    UnsupportedCpu,
    FeatureControlLockedOff,
    FeatureControlWriteFailed,
    CrFixedBitsRejected(&'static str),
    OutOfMemory(&'static str),
    BadRevisionReadback,
    VmxInstructionFailed {
        instruction: &'static str,
        error: u64,
    },
    VmcsReadbackMismatch {
        field: &'static str,
        expected: u64,
        actual: u64,
    },
    UnsupportedControl {
        control: &'static str,
        desired: u32,
        allowed_one: u32,
    },
    MissingEptCapability(&'static str),
    /// corr-w25-ept-fixes (F-W25EF-REV-3): the retired-root INVEPT
    /// flush cannot be delivered as recorded -- a remote run-CPU
    /// has no delivery machinery. The payload is the teardown-bound
    /// reason, flattened once at the vm.rs `&'static str` boundary.
    InveptUndeliverable(&'static str),
    NonBootstrapCpu(usize),
    BadEptMapping,
    GuestMemoryOutOfRange,
    /// corr-w25-arch (F-ARCH-1): the per-VMCS VPID bump ran out of
    /// the 16-bit tag space -- a refusal, never a re-issued tag.
    VpidTagSpaceExhausted,
}

#[derive(Debug, Clone, Copy)]
pub struct VmxCapabilities {
    pub vmx: bool,
    pub revision_id: u32,
    pub true_controls: bool,
    pub ept: bool,
    pub unrestricted_guest: bool,
    pub ept_4_level: bool,
    pub ept_write_back: bool,
    pub ept_ad_bits: bool,
    /// SDM Vol.3C A.10 bit 20 of IA32_VMX_EPT_VPID_CAP -- INVEPT is
    /// supported; `Ept::flush_retired_invept` gates its issue on
    /// this (EPT-capable/INVEPT-less silicon refuses fail-closed
    /// rather than #UD at teardown).
    pub invept_supported: bool,
    /// SDM Vol.3C A.10 bit 25 -- the type-1 single-context INVEPT
    /// form; informational -- the issue path uses type 1 only.
    pub invept_single_context: bool,
    /// W16: proc-based bit 2 allowed-1 -- interrupt-window exiting is
    /// writable; the capability fold -- the per-entry defer arm in
    /// vmxrun is only written where the processor allows it.
    pub int_window: bool,
}

#[derive(Debug)]
pub struct VmxRegion {
    phys: PhysAddr,
    virt: u64,
}

impl Drop for VmxRegion {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        if let Err(err) = pmm.free(self.phys, 0) {
            crate::serial_println!(
                "[VMX] VmxRegion drop: free of {:#x} refused ({:?}) — frame not reclaimed",
                self.phys.as_u64(),
                err
            );
        }
    }
}

#[derive(Debug)]
pub struct Vmcs {
    region: VmxRegion,
    /// A-30-1 (row 72): the authored guest-segment door image — the
    /// `VCPU_SREG_*` fields the `SYS_VCPU_SREGS` door programs and the
    /// run arm applies at every entry (full image at first entry,
    /// door-dirty fields on resumes, synced back post-exit).
    pub(crate) sregs: crate::vm::VcpuSregImage,
    /// W15 (syscall-delivery): the per-VMCS MSR bitmap page -- every
    /// bit set (the unconditional rdmsr/wrmsr exit behavior this VMCS
    /// had before the field was armed) minus the `W15_SWAP_MSRS`
    /// bits, cleared at create.
    msr_bitmap: VmxRegion,
    /// W15 (syscall-delivery): the per-VMCS MSR load/store page --
    /// the guest image at offset 0 and the host image at
    /// `W15_HOST_MSR_IMAGE_OFF`.
    msr_area: VmxRegion,
    /// fix-w25-vmx-worldswitch (F-VWS-7): this VMCS's unique VPID
    /// from the boot-time bump allocator.
    vpid: u16,
}

/// fix-w25-vmx-worldswitch (F-VWS-7): per-VMCS VPID allocator -- a
/// monotonic bump over the 16-bit tag space, never reused within a
/// boot, so a retired VMCS's tag can never alias a fresh VMCS's and
/// no INVVPID is owed on EPTP/VPID reuse.
/// corr-w25-arch (F-ARCH-1): once the tag space is exhausted the
/// bump REFUSES instead of clamping -- a clamp would re-issue the
/// last tag `0xffff` for every allocation past the space and
/// silently alias a retired VMCS's tag with a live one, voiding
/// the no-INVVPID contract. `None` once the bump reaches past the
/// space's last tag (the counter keeps climbing, so every later
/// call refuses too).
static NEXT_VPID: AtomicU64 = AtomicU64::new(0);
fn vpid_alloc() -> Option<u16> {
    let next = NEXT_VPID.fetch_add(1, Ordering::Relaxed);
    // The issued tag is `next + 1`; `next == 0xffff` is the first
    // bump whose successor leaves the 16-bit tag space.
    if next >= 0xffff {
        return None;
    }
    Some((next + 1) as u16)
}

#[derive(Debug)]
pub struct Ept {
    pml4: PhysAddr,
    table_pages: Vec<PhysAddr, MAX_EPT_TABLE_PAGES>,
    eptp: u64,
    /// F-W25EF-REV-2 gate: bit 20 of IA32_VMX_EPT_VPID_CAP as
    /// probed at BSP -- the retired-root flush refuses its issue
    /// (fail-closed, root retained) when the capability is clear.
    invept_supported: bool,
    /// F-VMX-01 (w25-vmx-ept): bit 25 of IA32_VMX_EPT_VPID_CAP as
    /// probed at BSP -- the type-1 single-context INVEPT form. The
    /// retired-root flush predates this bit and keeps its bit-20
    /// gate verbatim; the live-mutation gate requires BOTH bits
    /// because its only issue form is single-context.
    invept_single_context: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct EptPerms(u64);

impl EptPerms {
    const READ: Self = Self(EPT_READ);
    const WRITE: Self = Self(EPT_WRITE);
    const EXEC: Self = Self(EPT_EXEC);

    const fn bits(self) -> u64 {
        self.0
    }

    const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn r() -> Self {
        Self::READ
    }

    pub const fn w() -> Self {
        Self::WRITE
    }

    pub const fn x() -> Self {
        Self::EXEC
    }

    pub const fn rw() -> Self {
        Self::READ.union(Self::WRITE)
    }

    pub const fn rx() -> Self {
        Self::READ.union(Self::EXEC)
    }

    pub const fn wx() -> Self {
        Self::WRITE.union(Self::EXEC)
    }

    pub const fn rwx() -> Self {
        Self::READ.union(Self::WRITE).union(Self::EXEC)
    }

    /// A-32-1 (row 74): postfix memory-type combinator — mark the leaf
    /// uncacheable. The leaf writer selects `EPT_MEMORY_TYPE_UC`.
    pub const fn uc(self) -> Self {
        self.union(Self(EPT_PERM_MEM_UC))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VmExitContext {
    pub(crate) reason: u64,
    pub(crate) basic_reason: u64,
    pub(crate) qualification: u64,
    pub(crate) instruction_len: u64,
    pub(crate) guest_rip: u64,
    pub(crate) guest_physical_address: u64,
    // W9: reason-0 exception/NMI decode inputs (0x4404/0x4406).
    pub(crate) interruption_info: u64,
    pub(crate) interruption_error_code: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum VmExitAction {
    Resume = 0,
    Stop = 1,
}

/// Register frame built by `vmexit_stub`.
///
/// The stub pushes `rax, rbx, rcx, rdx, rsi, rdi, rbp, r8-r15`, so the last
/// pushed register (`r15`) is the first field at the lowest stack address. It
/// then pads RSP by 8 bytes before calling Rust so the SysV ABI alignment holds.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct VmExitFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rbp: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rbx: u64,
    pub rax: u64,
}

impl VmExitFrame {
    /// The all-zero GPR block — the first-entry posture the W1 arm's
    /// literal `xor` sequence produced; the regs door's create image
    /// (`crate::vm::VmxRegsImage::new`) starts here.
    pub const fn zeroed() -> Self {
        Self {
            r15: 0,
            r14: 0,
            r13: 0,
            r12: 0,
            r11: 0,
            r10: 0,
            r9: 0,
            r8: 0,
            rbp: 0,
            rdi: 0,
            rsi: 0,
            rdx: 0,
            rcx: 0,
            rbx: 0,
            rax: 0,
        }
    }
}

struct VmxHost {
    vmxon_active: bool,
    current_vmcs: bool,
    original_cr0: u64,
    original_cr4: u64,
    saved_controls: bool,
    vmxon: Option<VmxRegion>,
    vmcs: Option<Vmcs>,
    ept: Option<Ept>,
    vmx_stack: Option<VmxRegion>,
    /// W1 (vmx-exec-kvm): the physical address of the VMCS this BSP
    /// last `vmptrld`'d — `None` when no VMCS is loaded. The
    /// `vmcs`-slot page above is the A3 test fixture's, unused by the
    /// run arm (the vCPU object owns the live VMCS).
    current_vmcs_phys: Option<u64>,
    /// W1 (vmx-exec-kvm): `current_vmcs_phys`'s launch state — `true`
    /// means the loaded VMCS completed a `vmlaunch` and the next entry
    /// must `vmresume`; `false` means clear (never launched, or the
    /// last launch faulted) and the next entry must `vmlaunch`.
    vmcs_launched: bool,
}

impl VmxHost {
    const fn new() -> Self {
        Self {
            vmxon_active: false,
            current_vmcs: false,
            original_cr0: 0,
            original_cr4: 0,
            saved_controls: false,
            vmxon: None,
            vmcs: None,
            ept: None,
            vmx_stack: None,
            current_vmcs_phys: None,
            vmcs_launched: false,
        }
    }
}

impl VmxRegion {
    fn new(kind: &'static str, revision_id: u32) -> Result<Self, VmxError> {
        let region = Self::new_zeroed(kind)?;
        // SAFETY: `revision_id` names the window/frame mapped or bounded above.
        unsafe {
            (region.virt as *mut u32).write_volatile(revision_id);
        }
        // SAFETY: `u32)` names the window/frame mapped or bounded above.
        let readback = unsafe { (region.virt as *const u32).read_volatile() };
        if readback != revision_id {
            return Err(VmxError::BadRevisionReadback);
        }
        Ok(region)
    }

    fn new_zeroed(kind: &'static str) -> Result<Self, VmxError> {
        let phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(0).ok_or(VmxError::OutOfMemory(kind))?
        };
        if !phys.is_aligned() {
            if let Err(err) = PMM.lock().free(phys, 0) {
                crate::serial_println!(
                    "[VMX] alignment rollback free of {:#x} refused ({:?})",
                    phys.as_u64(),
                    err
                );
            }
            return Err(VmxError::OutOfMemory(kind));
        }
        let virt = match phys.as_u64().checked_add(DIRECT_MAP_OFFSET) {
            Some(v) => v,
            None => {
                if let Err(err) = PMM.lock().free(phys, 0) {
                    crate::serial_println!(
                        "[VMX] direct-map rollback free of {:#x} refused ({:?})",
                        phys.as_u64(),
                        err
                    );
                }
                return Err(VmxError::OutOfMemory(kind));
            }
        };
        // SAFETY: `virt as *mut u8` names the window/frame mapped or bounded above.
        unsafe {
            core::ptr::write_bytes(virt as *mut u8, 0, PAGE_SIZE as usize);
        }
        Ok(Self { phys, virt })
    }
}

impl Vmcs {
    /// Allocate a zeroed VMCS region carrying the probed revision id —
    /// `pub(crate)` for the R0.5 `Vcpu` provisioning path
    /// (`crate::vm::provision_vcpu_state`, Phase 14).
    pub(crate) fn new(revision_id: u32) -> Result<Self, VmxError> {
        Ok(Self {
            region: VmxRegion::new("vmcs", revision_id)?,
            // The create-time image is the real-mode profile —
            // `sregs_real_mode_seed` clamps CR0/CR4 through the fixed
            // windows so a pre-first-entry door read returns exactly
            // what the first `vmlaunch` will enter with.
            sregs: sregs_real_mode_seed(),
            msr_bitmap: {
                let bitmap = VmxRegion::new_zeroed("msr-bitmap")?;
                // All-ones = every rdmsr/wrmsr exits -- the filter's
                // closed state reproduces the no-bitmap behavior; a
                // cleared bit is what passes an index through.
                // SAFETY: `bitmap.virt as *mut u8` names the window/frame mapped or bounded above.
                unsafe {
                    core::ptr::write_bytes(bitmap.virt as *mut u8, 0xff, PAGE_SIZE as usize);
                }
                for &index in &W15_SWAP_MSRS {
                    w15_msr_bitmap_pass(bitmap.virt, index);
                }
                bitmap
            },
            msr_area: VmxRegion::new_zeroed("msr-swap")?,
            vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,
        })
    }

    /// §9.6 physical address of the VMCS region (for `vmclear`).
    pub(crate) fn phys(&self) -> PhysAddr {
        self.region.phys
    }

    /// fix-w25-vmx-worldswitch (F-VWS-7): the unique VPID this VMCS
    /// was allocated at create -- written to `VMCS_VPID` by the
    /// execution-controls pass instead of the former hardcoded 1.
    pub(crate) fn vpid(&self) -> u64 {
        u64::from(self.vpid)
    }
}

impl Ept {
    /// Allocate the EPT root + table tracker — `pub(crate)` for the R0.5
    /// `GuestMemory` provisioning path (`crate::vm::provision_gmem_state`).
    pub(crate) fn new(caps: VmxCapabilities) -> Result<Self, VmxError> {
        if !caps.ept {
            return Err(VmxError::MissingEptCapability("secondary EPT control"));
        }
        if !caps.ept_4_level {
            return Err(VmxError::MissingEptCapability("4-level EPT walk"));
        }
        if !caps.ept_write_back {
            return Err(VmxError::MissingEptCapability("write-back EPT memory type"));
        }

        let pml4 = alloc_zeroed_page("ept-pml4")?;
        let mut eptp = pml4.as_u64() | EPTP_WB | EPTP_4_LEVEL;
        if caps.ept_ad_bits {
            eptp |= EPTP_ENABLE_AD;
        }
        let mut table_pages = Vec::new();
        if table_pages.push(pml4).is_err() {
            if let Err(err) = PMM.lock().free(pml4, 0) {
                crate::serial_println!(
                    "[VMX] tracker-full rollback free of {:#x} refused ({:?})",
                    pml4.as_u64(),
                    err
                );
            }
            return Err(VmxError::OutOfMemory("ept-table-tracker"));
        }
        Ok(Self {
            pml4,
            table_pages,
            eptp,
            invept_supported: caps.invept_supported,
            invept_single_context: caps.invept_single_context,
        })
    }

    /// Install one 4 KiB guest-physical mapping. `pub(crate)` for the
    /// R0.5 `GuestMemory::map` path (`crate::vm`).
    pub(crate) fn map_4k(&mut self, gpa: u64, hpa: PhysAddr, perms: EptPerms) -> Result<(), VmxError> {
        if (gpa & 0xfff) != 0 || !hpa.is_aligned() {
            return Err(VmxError::BadEptMapping);
        }
        // F-VMM-1-1 belt at the walk: the indices below take only the
        // low 48 bits — a gpa at/above the limit would alias a live
        // low-space leaf.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(VmxError::GuestMemoryOutOfRange);
        }

        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;
        let raw = perms.bits();
        let bits = raw & !EPT_PERM_MEM_UC;
        if bits == 0 {
            return Err(VmxError::BadEptMapping);
        }
        // A-32-1: the abstract UC selector picks MT=0 over the WB default.
        let memory_type = if raw & EPT_PERM_MEM_UC != 0 {
            EPT_MEMORY_TYPE_UC
        } else {
            EPT_MEMORY_TYPE_WB
        };

        let pdpt = self.ensure_table(self.pml4, pml4_i, "ept-pdpt")?;
        let pd = self.ensure_table(pdpt, pdpt_i, "ept-pd")?;
        let pt = self.ensure_table(pd, pd_i, "ept-pt")?;
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pt_table = table_mut(pt);
            let pte = &mut pt_table[pt_i];
            // F-VMM-1-1 (A-VMM-1-5): a live leaf at this slot refuses —
            // the unconditional write it replaces could overwrite a
            // present PTE.
            if *pte & (EPT_READ | EPT_WRITE | EPT_EXEC) != 0 {
                return Err(VmxError::BadEptMapping);
            }
            *pte = hpa.as_u64() | bits | memory_type;
        }
        Ok(())
    }

    /// A-38-1: install ONE leaf at `size_bits ∈ {12,21,30}` granularity
    /// — 12 plants a PT leaf, 21 a PD-PS (2 MiB) leaf, 30 a PDPTE-PS
    /// (1 GiB) leaf. Both `gpa` and `hpa` must carry the leaf's own
    /// alignment; a live slot at the leaf's level refuses rather than
    /// orphaning a table pointer or an existing leaf. Compile-verified
    /// twin of `Npt::map_leaf` — never claimed on TCG.
    pub(crate) fn map_leaf(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        size_bits: u8,
        perms: EptPerms,
    ) -> Result<(), VmxError> {
        match size_bits {
            12 => self.map_4k(gpa, hpa, perms),
            21 | 30 => self.map_ps_leaf(gpa, hpa, size_bits, perms),
            _ => Err(VmxError::BadEptMapping),
        }
    }

    fn map_ps_leaf(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        size_bits: u8,
        perms: EptPerms,
    ) -> Result<(), VmxError> {
        let leaf_len = 1u64 << size_bits;
        if (gpa & (leaf_len - 1)) != 0 || (hpa.as_u64() & (leaf_len - 1)) != 0 {
            return Err(VmxError::BadEptMapping);
        }
        // F-VMM-1-1: the leaf's whole gpa extent must stay below the
        // architectural guest-phys bound — its indices only name the
        // low 48 bits, so a higher leaf aliases the low space.
        if gpa
            .checked_add(leaf_len)
            .map_or(true, |end| end > crate::vm::GUEST_PHYS_LIMIT)
        {
            return Err(VmxError::GuestMemoryOutOfRange);
        }
        let raw = perms.bits();
        let bits = raw & !EPT_PERM_MEM_UC;
        if bits == 0 {
            return Err(VmxError::BadEptMapping);
        }
        let memory_type = if raw & EPT_PERM_MEM_UC != 0 {
            EPT_MEMORY_TYPE_UC
        } else {
            EPT_MEMORY_TYPE_WB
        };
        let addr_mask = if size_bits == 30 {
            EPT_ADDR_MASK_1G
        } else {
            EPT_ADDR_MASK_2M
        };
        if hpa.as_u64() & !addr_mask != 0 {
            return Err(VmxError::GuestMemoryOutOfRange);
        }

        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;

        let pdpt = self.ensure_table(self.pml4, pml4_i, "ept-pdpt")?;
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pdpt_table = table_mut(pdpt);
            let pdpte = pdpt_table[pdpt_i];
            if size_bits == 30 {
                if pdpte & (EPT_READ | EPT_WRITE | EPT_EXEC) != 0 {
                    return Err(VmxError::BadEptMapping);
                }
                pdpt_table[pdpt_i] = hpa.as_u64() | bits | memory_type | EPT_PS;
            } else {
                // A covering 1 GiB leaf must never be walked as a PD
                // table pointer.
                if pdpte & (EPT_READ | EPT_WRITE | EPT_EXEC) != 0 && pdpte & EPT_PS != 0 {
                    return Err(VmxError::BadEptMapping);
                }
                let pd = self.ensure_table(pdpt, pdpt_i, "ept-pd")?;
                let pd_table = table_mut(pd);
                if pd_table[pd_i] & (EPT_READ | EPT_WRITE | EPT_EXEC) != 0 {
                    crate::serial_println!(
                        "[VMX] pd-ps leaf refused: pd[{}]={:#x} gpa={:#x}",
                        pd_i,
                        pd_table[pd_i],
                        gpa
                    );
                    return Err(VmxError::BadEptMapping);
                }
                pd_table[pd_i] = hpa.as_u64() | bits | memory_type | EPT_PS;
            }
        }
        Ok(())
    }

    /// A-38-1: remove the leaf covering `gpa` — a 4 KiB PTE, a 2 MiB
    /// PD-PS leaf, or a 1 GiB PDPTE-PS leaf. Removal is leaf-atomic.
    /// The intermediate table pages are retained for teardown.
    pub(crate) fn unmap_leaf(&mut self, gpa: u64) -> Result<(), VmxError> {
        if (gpa & 0xfff) != 0 {
            return Err(VmxError::BadEptMapping);
        }
        // F-VMM-1-1: bound the gpa before index derivation — a gpa
        // at/above the limit aliases the low guest-physical space.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(VmxError::GuestMemoryOutOfRange);
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4e = table_mut(self.pml4)[pml4_i];
            if pml4e & EPT_READ == 0 {
                return Err(VmxError::BadEptMapping);
            }
            let pdpt = PhysAddr::new(pml4e & EPT_ADDR_MASK);
            let pdpte = &mut table_mut(pdpt)[pdpt_i];
            if *pdpte & (EPT_READ | EPT_WRITE | EPT_EXEC) == 0 {
                return Err(VmxError::BadEptMapping);
            }
            if *pdpte & EPT_PS != 0 {
                *pdpte = 0;
                return Ok(());
            }
            let pd = PhysAddr::new(*pdpte & EPT_ADDR_MASK);
            let pde = &mut table_mut(pd)[pd_i];
            if *pde & (EPT_READ | EPT_WRITE | EPT_EXEC) == 0 {
                return Err(VmxError::BadEptMapping);
            }
            if *pde & EPT_PS != 0 {
                *pde = 0;
                return Ok(());
            }
            let pt = PhysAddr::new(*pde & EPT_ADDR_MASK);
            let pte = &mut table_mut(pt)[pt_i];
            if *pte & (EPT_READ | EPT_WRITE | EPT_EXEC) == 0 {
                return Err(VmxError::BadEptMapping);
            }
            *pte = 0;
        }
        Ok(())
    }

    /// Remove one 4 KiB guest-physical mapping. The intermediate table
    /// pages are retained for teardown (§9.2 `table_pages`).
    /// A-38-1: refuses on a PS leaf covering `gpa` — a 4 KiB unmap
    /// cannot split a large leaf (`unmap_leaf` removes it whole).
    pub(crate) fn unmap_4k(&mut self, gpa: u64) -> Result<(), VmxError> {
        if (gpa & 0xfff) != 0 {
            return Err(VmxError::BadEptMapping);
        }
        // F-VMM-1-1: only the low 48 bits reach the index derivation —
        // a gpa at/above the limit would unmap an aliased low-space leaf.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(VmxError::GuestMemoryOutOfRange);
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4e = table_mut(self.pml4)[pml4_i];
            if pml4e & EPT_READ == 0 {
                return Err(VmxError::BadEptMapping);
            }
            let pdpte = table_mut(PhysAddr::new(pml4e & EPT_ADDR_MASK))[pdpt_i];
            if pdpte & EPT_READ == 0 || pdpte & EPT_PS != 0 {
                return Err(VmxError::BadEptMapping);
            }
            let pde = table_mut(PhysAddr::new(pdpte & EPT_ADDR_MASK))[pd_i];
            if pde & EPT_READ == 0 || pde & EPT_PS != 0 {
                return Err(VmxError::BadEptMapping);
            }
            let pt = PhysAddr::new(pde & EPT_ADDR_MASK);
            let pte = &mut table_mut(pt)[pt_i];
            if *pte & EPT_READ == 0 {
                return Err(VmxError::BadEptMapping);
            }
            *pte = 0;
        }
        Ok(())
    }

    /// Install a contiguous 4 KiB range. `pub(crate)` for the R0.5
    /// `GuestMemory::map_range` path if exposed later.
    pub(crate) fn map_range_4k(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        len: u64,
        perms: EptPerms,
    ) -> Result<(), VmxError> {
        if len == 0 {
            return Ok(());
        }
        if (gpa & 0xfff) != 0 || !hpa.is_aligned() || (len & 0xfff) != 0 {
            return Err(VmxError::BadEptMapping);
        }
        // F-VMM-1-1: refuse the range whose (gpa + len) crosses the
        // guest-phys bound — per-page indices only name the low 48 bits.
        if gpa
            .checked_add(len)
            .map_or(true, |end| end > crate::vm::GUEST_PHYS_LIMIT)
        {
            return Err(VmxError::GuestMemoryOutOfRange);
        }
        let mut offset = 0;
        while offset < len {
            let gpa_off = gpa
                .checked_add(offset)
                .ok_or(VmxError::GuestMemoryOutOfRange)?;
            let hpa_off = PhysAddr::new(
                hpa.as_u64()
                    .checked_add(offset)
                    .ok_or(VmxError::GuestMemoryOutOfRange)?,
            );
            self.map_4k(gpa_off, hpa_off, perms)?;
            offset = offset
                .checked_add(PAGE_SIZE)
                .ok_or(VmxError::GuestMemoryOutOfRange)?;
        }
        Ok(())
    }

    /// Translate a guest-physical address to the mapped host-physical
    /// address. `pub(crate)` for R0.5 test/diagnostic paths.
    pub(crate) fn translate(&self, gpa: u64) -> Option<PhysAddr> {
        // F-VMM-1-1: a gpa outside the named space cannot be translated
        // — the indices only name the low 48 bits.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return None;
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4e = table_mut(self.pml4)[pml4_i];
            if pml4e & EPT_READ == 0 {
                return None;
            }
            let pdpte = table_mut(PhysAddr::new(pml4e & EPT_ADDR_MASK))[pdpt_i];
            if pdpte & EPT_READ == 0 {
                return None;
            }
            // A-38-1: PS leaves terminate the walk early.
            if pdpte & EPT_PS != 0 {
                return Some(PhysAddr::new(
                    (pdpte & EPT_ADDR_MASK_1G) + (gpa & ((1u64 << 30) - 1)),
                ));
            }
            let pde = table_mut(PhysAddr::new(pdpte & EPT_ADDR_MASK))[pd_i];
            if pde & EPT_READ == 0 {
                return None;
            }
            if pde & EPT_PS != 0 {
                return Some(PhysAddr::new(
                    (pde & EPT_ADDR_MASK_2M) + (gpa & ((1u64 << 21) - 1)),
                ));
            }
            let pte = table_mut(PhysAddr::new(pde & EPT_ADDR_MASK))[pt_i];
            if pte & EPT_READ == 0 {
                return None;
            }
            Some(PhysAddr::new((pte & EPT_ADDR_MASK) + (gpa & 0xfff)))
        }
    }

    fn ensure_table(
        &mut self,
        parent: PhysAddr,
        index: usize,
        kind: &'static str,
    ) -> Result<PhysAddr, VmxError> {
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let parent_table = table_mut(parent);
            let entry = parent_table[index];
            if entry & (EPT_READ | EPT_WRITE | EPT_EXEC) != 0 {
                // F-VMM-1-1: a PS leaf is a leaf, never a table pointer
                // — descending into it would treat its backing hpa as
                // a page table.
                if entry & EPT_PS != 0 {
                    return Err(VmxError::BadEptMapping);
                }
                return Ok(PhysAddr::new(entry & EPT_ADDR_MASK));
            }
            let child = alloc_zeroed_page(kind)?;
            if self.table_pages.push(child).is_err() {
                if let Err(err) = PMM.lock().free(child, 0) {
                    crate::serial_println!(
                        "[VMX] tracker-full rollback free of {:#x} refused ({:?})",
                        child.as_u64(),
                        err
                    );
                }
                return Err(VmxError::OutOfMemory("ept-table-tracker"));
            }
            parent_table[index] = child.as_u64() | EPT_READ | EPT_WRITE | EPT_EXEC;
            Ok(child)
        }
    }

    /// Translate a guest-physical address to its host-physical frame
    /// by walking this EPT, honoring 1 GiB / 2 MiB large leaves.
    /// Returns Err(()) when the GPA is unbacked.
    // SAFETY: contract -- `self` EPT root names PMM-owned EPT table frames in the direct map.
    pub(crate) unsafe fn translate_gpa(&self, gpa: u64) -> Result<u64, ()> {
        // F-EPT-2: the same pre-index bound `translate` carries -- the
        // index derivation names only the low 48 bits, so a gpa at or
        // above the limit must not alias into the low-space walk.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(());
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;
        let e0 = table_mut(self.pml4)[pml4_i];
        if e0 & 7 == 0 {
            return Err(());
        }
        let e1 = table_mut(PhysAddr::new(e0 & EPT_ADDR_MASK))[pdpt_i];
        if e1 & 7 == 0 {
            return Err(());
        }
        if e1 & EPT_PS != 0 {
            return Ok((e1 & EPT_ADDR_MASK_1G) | (gpa & 0x3fff_ffff));
        }
        let e2 = table_mut(PhysAddr::new(e1 & EPT_ADDR_MASK))[pd_i];
        if e2 & 7 == 0 {
            return Err(());
        }
        if e2 & EPT_PS != 0 {
            return Ok((e2 & EPT_ADDR_MASK_2M) | (gpa & 0x1f_ffff));
        }
        let e3 = table_mut(PhysAddr::new(e2 & EPT_ADDR_MASK))[pt_i];
        if e3 & 7 == 0 {
            return Err(());
        }
        Ok((e3 & EPT_ADDR_MASK) | (gpa & 0xfff))
    }

    /// The EPTP value to be written at run time (§2.3).
    pub(crate) fn eptp(&self) -> u64 {
        self.eptp
    }

    /// section 9.5 / F-EPT-1: deliver the retired root's single-context
    /// INVEPT on every CPU the run history names. Delivery is issued
    /// in place on the issuing CPU; a recorded remote CPU has no
    /// delivery machinery yet, so the set is then undeliverable and
    /// the caller keeps the root retained fail-closed -- never an
    /// unsafe free. `mask == 0` ran nowhere: nothing was ever cached.
    /// The issue is gated on the probed INVEPT capability (SDM
    /// Vol.3C A.10 bit 20): an EPT-capable/INVEPT-less part takes
    /// the same fail-closed Err, never a #UD in ring 0.
    pub(crate) fn flush_retired_invept(&self, mask: u64) -> Result<(), VmxError> {
        // F-W25EF-REV-3 heal (corr-w25-ept-fixes): the pair shares
        // VmxError now -- the pre-corr signature read
        // `pub(crate) fn flush_retired_invept(&self, mask: u64) -> Result<(), &'static str> { }`
        // and flattened the helper's typed error mid-path; the
        // flattening moved to the vm.rs teardown boundary.
        let local = current_cpu_index();
        let mut pending = mask;
        while pending != 0 {
            let cpu = pending.trailing_zeros() as usize;
            pending &= pending - 1;
            if cpu != local {
                return Err(VmxError::InveptUndeliverable(
                    "VMX EPT flush (INVEPT): remote run-CPU delivery is not wired",
                ));
            }
        }
        if mask != 0 {
            // F-W25EF-REV-2 gate: INVEPT issue requires the bit-20
            // capability -- refuse fail-closed when the probe found
            // it absent, never reaching the privileged instruction.
            if !self.invept_supported {
                return Err(VmxError::MissingEptCapability(
                    "VMX EPT flush (INVEPT): INVEPT unsupported",
                ));
            }
            // SAFETY: every recorded run-CPU resolved to the issuing CPU
            // above; that CPU is in VMX operation under this root, so
            // single-context INVEPT on the retired EPTP is architected,
            // and the bit-20 capability gates the instruction itself.
            unsafe { invept_single_context(self.eptp) }?;
        }
        Ok(())
    }

    /// F-W25EF-REV-3 (corr-w25-ept-fixes): flatten the typed flush
    /// error once at the vm.rs `&'static str` teardown boundary --
    /// the remote-CPU and capability refusals carry their reason
    /// verbatim; an instruction failure keeps its original string.
    pub(crate) fn invept_err_reason(&self, err: VmxError) -> &'static str {
        match err {
            VmxError::InveptUndeliverable(reason) | VmxError::MissingEptCapability(reason) => reason,
            _ => "VMX EPT flush (INVEPT) instruction failed",
        }
    }

    /// F-VMX-01 (w25-vmx-ept): deliverability gate for the live-map
    /// invalidation a leaf unmap/install must be followed by. The
    /// delivery contract is the retired-root flush's -- the issue
    /// runs in place on the issuing CPU and the `GuestMemory`'s
    /// `flush_cpu_mask` run history names every CPU that could hold
    /// EPT-derived translations of this context; a recorded remote
    /// CPU has no delivery machinery yet, so the mutation is refused
    /// BEFORE the PTE write (fail-closed, the same transient Err
    /// class as the interior-split refusal) rather than left live
    /// behind a stale cached translation. Where the teardown flush
    /// could retain the root, a refused unmap simply keeps the
    /// mapping -- the caller retries or dies with it intact.
    /// Capability gate: the live path's only issue form is
    /// single-context, so it requires BOTH probed bits (A.10 bit 20
    /// INVEPT, bit 25 single-context) -- an EPT-capable part lacking
    /// either refuses here, never reaching the instruction.
    /// `mask == 0` ran nowhere: nothing was ever cached, no
    /// capability is required, and the mutation proceeds unflushed.
    pub(crate) fn live_mutation_invept_gate(&self, mask: u64) -> Result<(), VmxError> {
        let local = current_cpu_index();
        let mut pending = mask;
        while pending != 0 {
            let cpu = pending.trailing_zeros() as usize;
            pending &= pending - 1;
            if cpu != local {
                return Err(VmxError::InveptUndeliverable(
                    "VMX EPT live-map flush (INVEPT): remote run-CPU delivery is not wired",
                ));
            }
        }
        if mask != 0 && !(self.invept_supported && self.invept_single_context) {
            return Err(VmxError::MissingEptCapability(
                "VMX EPT live-map flush (INVEPT): single-context INVEPT unsupported",
            ));
        }
        Ok(())
    }

    /// F-VMX-01 (w25-vmx-ept): issue the single-context INVEPT on
    /// the LIVE EPTP after a mutation `live_mutation_invept_gate`
    /// admitted. INVEPT is architected on an in-use EPTP (the
    /// retired-root constraint is the teardown caller's contract,
    /// not the instruction's), and the gate already resolved every
    /// recorded run-CPU to the issuing CPU, so the only failure left
    /// to propagate is the instruction's own VMfail.
    pub(crate) fn flush_live_invept(&self, mask: u64) -> Result<(), VmxError> {
        self.live_mutation_invept_gate(mask)?;
        if mask != 0 {
            // SAFETY: every recorded run-CPU resolved to the issuing
            // CPU above; that CPU is in VMX operation under this live
            // root, so single-context INVEPT on its EPTP is
            // architected, and bits 20+25 gate the instruction.
            unsafe { invept_single_context(self.eptp) }?;
        }
        Ok(())
    }
}

impl Drop for Ept {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        for page in self.table_pages.iter().rev() {
            if let Err(err) = pmm.free(*page, 0) {
                crate::serial_println!(
                    "[VMX] Ept drop: free of {:#x} refused ({:?}) — frame not reclaimed",
                    page.as_u64(),
                    err
                );
            }
        }
    }
}

impl VmExitContext {
    fn read() -> Self {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        let reason = unsafe { vmread(VMCS_RO_VM_EXIT_REASON).unwrap_or(0xffff_ffff) };
        Self {
            reason,
            basic_reason: reason & 0xffff,
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            qualification: unsafe { vmread(VMCS_RO_EXIT_QUALIFICATION).unwrap_or(0) },
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            instruction_len: unsafe { vmread(VMCS_RO_VM_EXIT_INSTRUCTION_LEN).unwrap_or(0) },
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            guest_rip: unsafe { vmread(VMCS_GUEST_RIP).unwrap_or(0) },
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            guest_physical_address: unsafe { vmread(VMCS_RO_GUEST_PHYSICAL_ADDRESS).unwrap_or(0) },
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            interruption_info: unsafe { vmread(VMCS_RO_VM_EXIT_INTERRUPTION_INFO).unwrap_or(0) },
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            interruption_error_code: unsafe { vmread(VMCS_RO_VM_EXIT_INTERRUPTION_ERROR_CODE).unwrap_or(0) },
        }
    }

    fn io_port(&self) -> u16 {
        ((self.qualification >> 16) & 0xffff) as u16
    }

    fn io_is_input(&self) -> bool {
        (self.qualification & (1 << 3)) != 0
    }

    fn io_width(&self) -> u8 {
        match self.qualification & 0x7 {
            0 => 1,
            1 => 2,
            3 => 4,
            _ => 0,
        }
    }
}

pub fn init_bsp_probe() -> Result<VmxCapabilities, VmxError> {
    let cpuid = core::arch::x86_64::__cpuid(1);
    let vmx = (cpuid.ecx & (1 << 5)) != 0;
    if !vmx {
        crate::serial_println!("[HYP] CPUID VMX: unsupported");
        return Err(VmxError::UnsupportedCpu);
    }

    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let basic = unsafe { read_msr(IA32_VMX_BASIC) };
    let revision_id = (basic as u32) & 0x7fff_ffff;
    let true_controls = (basic & VMX_BASIC_TRUE_CTLS) != 0;
    let proc_ctls_msr = if true_controls {
        IA32_VMX_TRUE_PROCBASED_CTLS
    } else {
        IA32_VMX_PROCBASED_CTLS
    };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let proc_ctls = unsafe { read_msr(proc_ctls_msr) };
    let proc_allowed_one = (proc_ctls >> 32) as u32;
    let has_secondary_controls = (proc_allowed_one & CPU_BASED_ACTIVATE_SECONDARY_CONTROLS) != 0;
    let proc2_allowed_one = if has_secondary_controls {
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let proc2 = unsafe { read_msr(IA32_VMX_PROCBASED_CTLS2) };
        (proc2 >> 32) as u32
    } else {
        0
    };
    let ept_supported = (proc2_allowed_one & SECONDARY_ENABLE_EPT) != 0;
    let ept_vpid = if ept_supported {
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        unsafe { read_msr(IA32_VMX_EPT_VPID_CAP) }
    } else {
        0
    };

    let caps = VmxCapabilities {
        vmx,
        revision_id,
        true_controls,
        ept: ept_supported,
        unrestricted_guest: (proc2_allowed_one & SECONDARY_UNRESTRICTED_GUEST) != 0,
        ept_4_level: (ept_vpid & EPT_CAP_4_LEVEL_WALK) != 0,
        ept_write_back: (ept_vpid & EPT_CAP_MEMORY_TYPE_WB) != 0,
        ept_ad_bits: (ept_vpid & EPT_CAP_AD_BITS) != 0,
        invept_supported: (ept_vpid & EPT_CAP_INVEPT) != 0,
        invept_single_context: (ept_vpid & EPT_CAP_INVEPT_SINGLE_CONTEXT) != 0,
        int_window: (proc_allowed_one & CPU_BASED_INTERRUPT_WINDOW_EXITING) != 0,
    };
    crate::serial_println!(
        "[HYP] CPUID VMX: supported, revision={:#x}, true_ctls={}, ept={}, unrestricted_guest={}",
        caps.revision_id,
        caps.true_controls,
        caps.ept,
        caps.unrestricted_guest
    );
    Ok(caps)
}

pub fn init_bsp_vmxon() -> Result<(), VmxError> {
    let caps = init_bsp_probe()?;
    let cpu_id = crate::mm::tlb::current_cpu_index();
    if cpu_id != 0 {
        return Err(VmxError::NonBootstrapCpu(cpu_id));
    }
    {
        let state = BSP_HOST.lock();
        if state.vmxon_active {
            return Ok(());
        }
    }
    prepare_bsp_for_vmxon()?;

    let mut state = BSP_HOST.lock();
    if state.vmxon_active {
        return Ok(());
    }
    if state.vmxon.is_none() {
        match VmxRegion::new("vmxon", caps.revision_id) {
            Ok(region) => state.vmxon = Some(region),
            Err(err) => {
                restore_bsp_controls_locked(&mut state);
                return Err(err);
            }
        }
    }
    let vmxon_phys = state
        .vmxon
        .as_ref()
        .expect("vmxon region was allocated")
        .phys
        .as_u64();
    // SAFETY: callee contract -- `phys` names the VMXON region allocated above; entered under the CPUID VMX gate.
    let result = crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
        vmxon_instruction(vmxon_phys)
    });
    if let Err(err) = result {
        restore_bsp_controls_locked(&mut state);
        return Err(err);
    }
    state.vmxon_active = true;
    crate::serial_println!("[HYP] VMXON ok at phys {:#x}", vmxon_phys);
    Ok(())
}

/// Read-only probe of the VMX firmware gate (R0.5 §2.1 "fail if
/// locked/disabled"): `IA32_FEATURE_CONTROL` locked with VMXON disabled
/// means the platform permanently rejects VMX. Unlike
/// `prepare_bsp_for_vmxon` this never writes the MSR — it is the probe
/// half used by `SYS_VM_CREATE` before any session enable.
pub(crate) fn check_vmx_feature_control() -> Result<(), VmxError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let feature_control = unsafe { read_msr(IA32_FEATURE_CONTROL) };
    if (feature_control & FEATURE_CONTROL_LOCK) != 0
        && (feature_control & FEATURE_CONTROL_VMXON_OUTSIDE_SMX) == 0
    {
        return Err(VmxError::FeatureControlLockedOff);
    }
    Ok(())
}

fn prepare_bsp_for_vmxon() -> Result<(), VmxError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let feature_control = unsafe { read_msr(IA32_FEATURE_CONTROL) };
    if (feature_control & FEATURE_CONTROL_LOCK) != 0
        && (feature_control & FEATURE_CONTROL_VMXON_OUTSIDE_SMX) == 0
    {
        return Err(VmxError::FeatureControlLockedOff);
    }
    if (feature_control & FEATURE_CONTROL_LOCK) == 0 {
        let new_value = feature_control | FEATURE_CONTROL_LOCK | FEATURE_CONTROL_VMXON_OUTSIDE_SMX;
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        unsafe { write_msr(IA32_FEATURE_CONTROL, new_value) };
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let readback = unsafe { read_msr(IA32_FEATURE_CONTROL) };
        if (readback & (FEATURE_CONTROL_LOCK | FEATURE_CONTROL_VMXON_OUTSIDE_SMX))
            != (FEATURE_CONTROL_LOCK | FEATURE_CONTROL_VMXON_OUTSIDE_SMX)
        {
            return Err(VmxError::FeatureControlWriteFailed);
        }
        crate::serial_println!("[HYP] IA32_FEATURE_CONTROL locked for VMX");
    } else {
        crate::serial_println!("[HYP] IA32_FEATURE_CONTROL already locked for VMX");
    }

    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let cr0_fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let cr0_fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let cr4_fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let cr4_fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
    // SAFETY: callee contract -- privileged register op on a live local.
    let cr0 = unsafe { read_cr0() };
    // SAFETY: callee contract -- privileged register op on a live local.
    let cr4 = unsafe { read_cr4() };

    {
        let mut state = BSP_HOST.lock();
        if !state.saved_controls {
            state.original_cr0 = cr0;
            state.original_cr4 = cr4;
            state.saved_controls = true;
        }
    }

    let new_cr0 = (cr0 | cr0_fixed0) & cr0_fixed1;
    if (new_cr0 & cr0_fixed0) != cr0_fixed0 {
        let mut state = BSP_HOST.lock();
        restore_bsp_controls_locked(&mut state);
        return Err(VmxError::CrFixedBitsRejected("cr0"));
    }
    // SAFETY: callee contract -- privileged register op on a live local.
    unsafe { write_cr0(new_cr0) };

    let new_cr4 = (cr4 | cr4_fixed0 | CR4_VMXE) & cr4_fixed1;
    if (new_cr4 & CR4_VMXE) == 0 || (new_cr4 & cr4_fixed0) != cr4_fixed0 {
        let mut state = BSP_HOST.lock();
        restore_bsp_controls_locked(&mut state);
        return Err(VmxError::CrFixedBitsRejected("cr4"));
    }
    // SAFETY: callee contract -- privileged register op on a live local.
    unsafe { write_cr4(new_cr4) };

    crate::serial_println!(
        "[HYP] VMX controls prepared: CR0 {:#x}->{:#x}, CR4 {:#x}->{:#x}",
        cr0,
        new_cr0,
        cr4,
        new_cr4
    );
    Ok(())
}

// W1 (vmx-exec-kvm): `pub(crate)` so the run arm in `vmxrun.rs` can
// call it — the r41_1 uncalled census binds *this file's* lines, so
// its callers live outside this module.
pub(crate) fn configure_vmcs_host_state(stack: &VmxRegion) -> Result<(), VmxError> {
    // SAFETY: callee contract -- privileged register op on a live local.
    let gdtr = unsafe { sgdt() };
    // SAFETY: callee contract -- privileged register op on a live local.
    let idtr = unsafe { sidt() };
    let host_rsp = (stack
        .virt
        .checked_add(PAGE_SIZE)
        .ok_or(VmxError::OutOfMemory("vmx-stack-host-rsp"))?)
        & !0xf;
    let host_rip = vmexit_stub as *const () as u64;
    // F-E3-1 (PLAN-PHASE9 9.3): the host TR base is the LAUNCHING core's
    // TSS, not hardcoded CPU0's — correct for any core (tss_ptr_core
    // clamps to the implemented range).
    let tr_base = crate::arch::x86_64::tss::tss_ptr_core(crate::mm::tlb::current_cpu_index())
        as u64;

    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    unsafe {
        vmwrite_checked(
            VMCS_HOST_ES_SELECTOR,
            crate::arch::x86_64::gdt::KERNEL_DS as u64,
            "host_es",
        )?;
        vmwrite_checked(
            VMCS_HOST_CS_SELECTOR,
            crate::arch::x86_64::gdt::KERNEL_CS as u64,
            "host_cs",
        )?;
        vmwrite_checked(
            VMCS_HOST_SS_SELECTOR,
            crate::arch::x86_64::gdt::KERNEL_DS as u64,
            "host_ss",
        )?;
        vmwrite_checked(
            VMCS_HOST_DS_SELECTOR,
            crate::arch::x86_64::gdt::KERNEL_DS as u64,
            "host_ds",
        )?;
        vmwrite_checked(VMCS_HOST_FS_SELECTOR, 0, "host_fs")?;
        vmwrite_checked(VMCS_HOST_GS_SELECTOR, 0, "host_gs")?;
        vmwrite_checked(
            VMCS_HOST_TR_SELECTOR,
            crate::arch::x86_64::gdt::TSS_SEL as u64,
            "host_tr",
        )?;
        vmwrite_checked(VMCS_HOST_CR0, read_cr0(), "host_cr0")?;
        vmwrite_checked(VMCS_HOST_CR3, read_cr3(), "host_cr3")?;
        vmwrite_checked(VMCS_HOST_CR4, read_cr4(), "host_cr4")?;
        vmwrite_checked(VMCS_HOST_FS_BASE, read_msr(IA32_FS_BASE), "host_fs_base")?;
        vmwrite_checked(VMCS_HOST_GS_BASE, read_msr(IA32_GS_BASE), "host_gs_base")?;
        vmwrite_checked(VMCS_HOST_TR_BASE, tr_base, "host_tr_base")?;
        vmwrite_checked(VMCS_HOST_GDTR_BASE, gdtr.base, "host_gdtr_base")?;
        vmwrite_checked(VMCS_HOST_IDTR_BASE, idtr.base, "host_idtr_base")?;
        // fix-w25-vmx-worldswitch (F-VWS-9): author the live host
        // SYSENTER triple -- a 0 CS selector on exit would fault the
        // first host sysenter gate. Guest sysenter values ride the
        // W15 swap list either way.
        vmwrite_checked(
            VMCS_HOST_SYSENTER_CS,
            read_msr(IA32_SYSENTER_CS),
            "host_sysenter_cs",
        )?;
        vmwrite_checked(
            VMCS_HOST_SYSENTER_ESP,
            read_msr(IA32_SYSENTER_ESP),
            "host_sysenter_esp",
        )?;
        vmwrite_checked(
            VMCS_HOST_SYSENTER_EIP,
            read_msr(IA32_SYSENTER_EIP),
            "host_sysenter_eip",
        )?;
        // fix-w25-vmx-worldswitch (F-VWS-4): the exit-load bits armed
        // below commit these fields on every exit -- write the live
        // host values so the restore is the host's own state.
        vmwrite_checked(VMCS_HOST_IA32_PAT, read_msr(IA32_PAT), "host_pat")?;
        vmwrite_checked(VMCS_HOST_IA32_EFER, read_msr(IA32_EFER), "host_efer")?;
        vmwrite_checked(VMCS_HOST_RSP, host_rsp, "host_rsp")?;
        vmwrite_checked(VMCS_HOST_RIP, host_rip, "host_rip")?;
    }
    crate::serial_println!(
        "[HYP] VMCS host state ok: rip={:#x}, rsp={:#x}",
        host_rip,
        host_rsp
    );
    Ok(())
}

pub(crate) fn configure_vmcs_execution_controls(
    caps: VmxCapabilities,
    ept: &Ept,
    vpid: u64,
) -> Result<(), VmxError> {
    let pin = adjust_control(
        "pinbased",
        control_msr(caps, IA32_VMX_TRUE_PINBASED_CTLS, IA32_VMX_PINBASED_CTLS),
        // W9 (native-halt-console): ext-int exiting stays off — with it
        // armed, every host IRQ pending at an entry exits at the first
        // instruction boundary (observed: a constant re-exit storm —
        // the guest retired ~zero instructions per entry and starved
        // at rip=0x100000, the resident-image entry). The instrument
        // served its purpose (it pinned that bound); keep the bit
        // documented but undesired. Any future ext-int use is safe
        // against the RIP-advance skip only because `exit_advances_rip`
        // gates the `RIP := NRIP` fold to instruction-executed exits.
        // The preemption timer is the replacement sampler: a deadline
        // in whole slices of guest execution, not per-instruction.
        PIN_BASED_VMX_PREEMPTION_TIMER,
    )?;
    let proc = adjust_control(
        "primary processor-based",
        control_msr(caps, IA32_VMX_TRUE_PROCBASED_CTLS, IA32_VMX_PROCBASED_CTLS),
        CPU_BASED_HLT_EXITING
            | CPU_BASED_CPUID_EXITING
            | CPU_BASED_UNCOND_IO_EXITING
            // W15 (syscall-delivery): the MSR bitmap becomes the
            // rdmsr/wrmsr filter -- the `W15_SWAP_MSRS` indexes pass
            // through, every other index keeps exiting to the
            // `VmExit::Msr` door. On a CPU without the bit the fold
            // drops it and the no-bitmap all-exit behavior holds.
            | CPU_BASED_MSR_BITMAP_CTL
            | CPU_BASED_ACTIVATE_SECONDARY_CONTROLS,
    )?;
    let secondary = adjust_control(
        "secondary processor-based",
        IA32_VMX_PROCBASED_CTLS2,
        SECONDARY_ENABLE_EPT | SECONDARY_UNRESTRICTED_GUEST | SECONDARY_ENABLE_VPID,
    )?;
    let exit = adjust_control(
        "vm-exit",
        control_msr(caps, IA32_VMX_TRUE_EXIT_CTLS, IA32_VMX_EXIT_CTLS),
        VM_EXIT_HOST_ADDRESS_SPACE_SIZE
            // fix-w25-vmx-worldswitch (F-VWS-4): commit the door's
            // EFER/PAT shadows -- exit saves the guest values into
            // the VMCS fields and loads the host fields back.
            | VM_EXIT_SAVE_IA32_EFER
            | VM_EXIT_LOAD_IA32_EFER
            | VM_EXIT_SAVE_IA32_PAT
            | VM_EXIT_LOAD_IA32_PAT,
    )?;
    let entry = adjust_control(
        "vm-entry",
        control_msr(caps, IA32_VMX_TRUE_ENTRY_CTLS, IA32_VMX_ENTRY_CTLS),
        // fix-w25-vmx-worldswitch (F-VWS-4): entry loads the guest
        // EFER/PAT/DEBUGCTL door shadows into hardware.
        VM_ENTRY_LOAD_IA32_EFER | VM_ENTRY_LOAD_IA32_PAT | VM_ENTRY_LOAD_IA32_DEBUGCTL,
    )?;

    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmwrite_checked(VMCS_CTRL_PIN_BASED, pin as u64, "pinbased")?;
        // W9: arm the deadline only when the pin bit survived the
        // capability fold — on a platform that masks it off the write
        // is inert anyway, so writing unconditionally is safe.
        vmwrite_checked(VMCS_VMX_PREEMPTION_TIMER_VALUE, W9_PREEMPTION_TIMER_TSC, "preemption-timer")?;
        vmwrite_checked(VMCS_CTRL_CPU_BASED, proc as u64, "procbased")?;
        vmwrite_checked(VMCS_CTRL_SECONDARY_CPU_BASED, secondary as u64, "secondary")?;
        vmwrite_checked(VMCS_CTRL_VM_EXIT_CONTROLS, exit as u64, "exit_ctls")?;
        vmwrite_checked(VMCS_CTRL_VM_ENTRY_CONTROLS, entry as u64, "entry_ctls")?;
        // W9 (native-halt-console): exit on the deadly exception set —
        // #UD/#DF/#TS/#NP/#SS/#GP/#AC/#MC/#XM/#VE/#CP — so a guest fault
        // surfaces at its site instead of running unseen through the
        // guest's own die/oops path to the panic bound. #DB/#NM/#OF/
        // #BR/#BP stay excluded so intentional traps the guest owns
        // (text_poke's int3, lazy-FPU #NM, BUG's ud2-needs-die) keep
        // working. w16-pf-delivery: #PF joins the trapped set -- the
        // leg reflects it through the same inject door (error code
        // re-paired kernel-side from `reported_exception`, guest CR2
        // hardware-preserved across the exit), so the guest's IDT #PF
        // entry resolves demand faults instead of the guest running
        // the fault internally with no exit-side witness.
        const W9_DEADLY_EXCEPTION_BITMAP: u64 = 0x40
            | 0x100
            | 0x400
            | 0x800
            | 0x1000
            | 0x2000
            | 0x4000
            | 0x20000
            | 0x40000
            | 0x80000
            | 0x100000
            | 0x200000;
        vmwrite_checked(VMCS_CTRL_EXCEPTION_BITMAP, W9_DEADLY_EXCEPTION_BITMAP, "exception_bitmap")?;
        vmwrite_checked(VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MASK, 0, "pf_mask")?;
        vmwrite_checked(VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MATCH, 0, "pf_match")?;
        vmwrite_checked(VMCS_CTRL_CR3_TARGET_COUNT, 0, "cr3_target_count")?;
        vmwrite_checked(VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT, 0, "exit_msr_store_count")?;
        vmwrite_checked(VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT, 0, "exit_msr_load_count")?;
        vmwrite_checked(VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT, 0, "entry_msr_load_count")?;
        vmwrite_checked(VMCS_CTRL_VM_ENTRY_INTR_INFO, 0, "entry_intr_info")?;
        vmwrite_checked(
            VMCS_CTRL_VM_ENTRY_EXCEPTION_ERROR_CODE,
            0,
            "entry_exception_error",
        )?;
        vmwrite_checked(VMCS_CTRL_VM_ENTRY_INSTRUCTION_LEN, 0, "entry_instr_len")?;
        vmwrite_checked(VMCS_CTRL_TPR_THRESHOLD, 0, "tpr_threshold")?;
        // W4 (bzimage-consumer): mask CR0.PG. A guest `mov cr0` that
        // would change PG exits to the run arm instead of executing
        // in L2 — under nested KVM the L0 composition refuses the
        // L2's own unpaged→paged transition with #GP, so the arm
        // emulates the write (`emulate_cr0_write`) and the next
        // resume enters the paged image as a consistent VM-entry.
        vmwrite_checked(VMCS_CTRL_CR0_GUEST_HOST_MASK, CR0_PG, "cr0_mask")?;
        // W7 (linux-guest-init): mask CR4.VMXE|SMXE — under nested
        // KVM the L0's guest-state check forces the pair into the
        // L2's guest-CR4 field, so an L2 `mov cr4` clearing one would
        // #GP on real hardware (its CR4.VMXE says "in VMX
        // operation"). Masked instead: the write exits to the run arm,
        // which keeps the field's forced set and shadows the guest's
        // authored value (`emulate_cr4_write`) — same pattern as the
        // CR0.PG mask above.
        vmwrite_checked(VMCS_CTRL_CR4_GUEST_HOST_MASK, CR4_VMXE | CR4_SMXE, "cr4_mask")?;
        vmwrite_checked(VMCS_CTRL_CR0_READ_SHADOW, 0, "cr0_shadow")?;
        vmwrite_checked(VMCS_CTRL_CR4_READ_SHADOW, 0, "cr4_shadow")?;
        vmwrite_checked(VMCS_CTRL_EPT_POINTER, ept.eptp(), "eptp")?;
        // W4 (bzimage-consumer): VPID tags the guest's TLB so
        // entry/exit doesn't flush it. Without it the guest's
        // post-`mov cr0` instruction fetches walk cold: in the
        // compat-mode window before the far jump the CPU walks
        // PAE-format through the guest's 4-level tables and every
        // fetch page-faults (the real HW path TLB-hits).
        // fix-w25-vmx-worldswitch (F-VWS-7): unique per-VMCS VPID --
        // never the hardcoded 1, so tags never alias across VMCSs.
        vmwrite_checked(VMCS_VPID, vpid, "vpid")?;
        // corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-1): the host CR3
        // written inside the first_entry-only
        // `configure_vmcs_host_state` ages out the moment the
        // scheduler's per-thread `mov cr3, pending.new_vspace` arms a
        // divergent-vspace caller -- this author runs EVERY entry, so
        // one vmwrite keeps the exit-side host tables the caller's
        // own (kernel-half maps are shared; the user half is the
        // caller's).
        vmwrite_checked(VMCS_HOST_CR3, read_cr3(), "host_cr3")?;
    }
    // W7 (linux-guest-init): this whole controls block is rewritten on
    // every resume, so the IA-32e entry-control bit `emulate_cr0_write`
    // glued to the guest's EFER.LMA gets re-baselined away — under
    // nested KVM the L0 recomputes the composed guest EFER.LMA from
    // this bit, so a stale baseline enters the L2 in a non-IA-32e mode
    // (observed: the long-mode `lret` lands in legacy PAE and the
    // decompressor's `mov ss,#0` #GPs — triple at 0x100208). Re-glue the
    // pair from the effective guest EFER the same way the door-apply
    // EFER path does.
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    let guest_efer = unsafe { vmread(VMCS_GUEST_EFER)? };
    sync_ia32e_entry_bit(guest_efer)?;
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    let entry_effective = unsafe { vmread(VMCS_CTRL_VM_ENTRY_CONTROLS)? };
    crate::serial_println!(
        "[HYP] VMCS controls ok: pin={:#x}, proc={:#x}, secondary={:#x}, exit={:#x}, entry={:#x}",
        pin,
        proc,
        secondary,
        exit,
        entry_effective
    );
    Ok(())
}

/// Clear one index's read+write bits in a filled MSR bitmap -- the
/// access then executes in-guest instead of exiting. Layout: the
/// read bitmap starts at byte 0x000 (indexes 0x0000..0x1fff) and
/// 0x400 (indexes 0xc000_0000..0xc000_1fff); the write bitmap at
/// 0x800/0xc00 in the same keying.
fn w15_msr_bitmap_pass(map_virt: u64, index: u32) {
    let lo = (index & 0x1fff) as usize;
    let band = if index >= 0xc000_0000 { 0x400usize } else { 0 };
    let read_off = band + (lo >> 3);
    // SAFETY: `map_virt` names the MSR-bitmap page; `read_off`/`+0x800` stays inside the 4 KiB window by construction.
    unsafe {
        *(map_virt as *mut u8).add(read_off) &= !(1u8 << (lo & 7));
        *(map_virt as *mut u8).add(read_off + 0x800) &= !(1u8 << (lo & 7));
    }
}

/// W15 (syscall-delivery): the kernel-owned guest MSR save/restore --
/// the owner's ruling. Programs the MSR-bitmap address and the three
/// load/store area fields so hardware (a) passes `W15_SWAP_MSRS`
/// rdmsr/wrmsr straight to the guest -- those `VmExit::Msr` exits stop
/// reaching vmm_smoke, the observable door change the lane's ADR
/// records -- and (b) round-trips the guest image through `msr_area`
/// on every exit/entry while restoring the host image on each exit.
/// The host half is re-read live every arm so the restored values
/// always track the core's own `syscall::init_core` programming
/// (STAR/LSTAR/FMASK + GS bases). Runs on every resume -- idempotent
/// like the rest of the controls block.
pub(crate) fn configure_vmcs_msr_swap(vmcs: &Vmcs) -> Result<(), VmxError> {
    let host_image = vmcs.msr_area.virt as usize + W15_HOST_MSR_IMAGE_OFF;
    for (slot, &index) in W15_SWAP_MSRS.iter().enumerate() {
        // Each entry is {index:u32, reserved:u32, value:u64} -- the
        // index must be authored in BOTH images: hardware refreshes
        // only the value qword, so an un-authored index reads as 0
        // (MSR_IA32_P5_MC_ADDR) and the load check refuses it.
        // The guest image's data qword is left alone -- it holds
        // zeros before the first entry (the guest's true initial
        // values) and the previous exit-store afterwards.
        let guest_entry = (vmcs.msr_area.virt as usize + slot * W15_MSR_ENTRY_LEN) as *mut u64;
        let host_entry = (host_image + slot * W15_MSR_ENTRY_LEN) as *mut u64;
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        unsafe {
            *guest_entry = index as u64;
            // host image: qword 0 = index (+ zeroed reserved dword);
            // qword 1 = the host value re-read from the live MSR.
            *host_entry = index as u64;
            *host_entry.add(1) = read_msr(index);
        }
    }
    let guest_base = vmcs.msr_area.phys.as_u64();
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmwrite_checked(
            VMCS_CTRL_MSR_BITMAP,
            vmcs.msr_bitmap.phys.as_u64(),
            "msr_bitmap_addr",
        )?;
        vmwrite_checked(VMCS_EXIT_MSR_STORE_ADDR, guest_base, "exit_msr_store_addr")?;
        vmwrite_checked(
            VMCS_EXIT_MSR_LOAD_ADDR,
            guest_base + W15_HOST_MSR_IMAGE_OFF as u64,
            "exit_msr_load_addr",
        )?;
        vmwrite_checked(VMCS_ENTRY_MSR_LOAD_ADDR, guest_base, "entry_msr_load_addr")?;
        let count = W15_SWAP_MSRS.len() as u64;
        vmwrite_checked(
            VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT,
            count,
            "exit_msr_store_count",
        )?;
        vmwrite_checked(
            VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT,
            count,
            "exit_msr_load_count",
        )?;
        vmwrite_checked(
            VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT,
            count,
            "entry_msr_load_count",
        )?;
    }
    Ok(())
}

/// fix-w25-vmx-worldswitch (F-VWS-10): debug opt-in gate for the
/// per-exit serial record -- the handler runs in the IRQ-off window
/// on the dedicated vmx stack, so the unconditional locked println
/// serialized every CPU's diagnostic stream into exit latency.
static VMX_EXIT_TRACE: AtomicBool = AtomicBool::new(false);

// SAFETY: `no_mangle` -- the symbol name is the asm/firmware entry contract.
#[unsafe(no_mangle)]
/// #VMEXIT handler — `vmexit_stub`'s `{handler}` symbol. Reads the exit
/// record and stops the guest: post-39.4 no in-kernel exit emulation
/// remains, so any exit that reaches the backend dispatch is unhandled
/// by definition.
pub extern "C" fn handle_vmexit(_frame: &mut VmExitFrame) -> VmExitAction {
    let ctx = VmExitContext::read();
    // W1 (vmx-exec-kvm): stash the record for the run arm — the stub's
    // Stop path restores the launching stack and drops the frame, so
    // the exit context + guest GPRs must survive here (`vmresume`
    // restores the GPRs from this stash; VMX has no VMCS-resident GPR
    // state).
    *LAST_VMEXIT.lock() = Some((ctx, *_frame));
    // fix-w25-vmx-worldswitch (F-VWS-10): the per-exit serial record
    // rides the debug gate now -- the reason-33 entry-failure dump
    // below stays unconditional because it names the rejected field.
    if VMX_EXIT_TRACE.load(Ordering::Relaxed) {
        vmexit_trace(&ctx);
    }
    // W7 (linux-guest-init): a nested entry failure reflects back as
    // reason 33 + bit31 — dump the VMCS fields the guest-state check
    // composes over so the failing one is named in the evidence.
    if ctx.reason == 0x8000_0021 {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        let rd = |f: u64| unsafe { vmread_field(f) }.unwrap_or(0xffff_ffff_ffff_ffff);
        crate::serial_println!(
            "[HYP] entry-fail image: efer={:#x} entry={:#x} intst={:#x} act={:#x} dbgctl={:#x} sysenter={:#x}/{:#x}/{:#x} bnd={:#x}",
            rd(VMCS_GUEST_EFER),
            rd(VMCS_CTRL_VM_ENTRY_CONTROLS),
            rd(VMCS_GUEST_INTERRUPTIBILITY),
            rd(VMCS_GUEST_ACTIVITY_STATE),
            rd(VMCS_GUEST_DEBUGCTL),
            rd(VMCS_GUEST_SYSENTER_CS),
            rd(VMCS_GUEST_SYSENTER_ESP),
            rd(VMCS_GUEST_SYSENTER_EIP),
            rd(VMCS_GUEST_BNDCFGS),
        );
    }
    VmExitAction::Stop
}

// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
#[unsafe(naked)]
pub unsafe extern "C" fn vmexit_stub() {
    // INVARIANT: the push block below must stay in lock-step with the
    // VmExitFrame field order — the LAST push (r15) lands at the lowest
    // address, so the struct declares r15 first. The handler receives the
    // block as `rdi = rsp`.
    core::arch::naked_asm!(
        // Defensive: VM-exit loads RFLAGS=0x2 (DF=0) by hardware, but make
        // the SysV DF=0 contract unconditional before any call into Rust.
        "cld",
        "push rax",
        "push rbx",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push rbp",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov rdi, rsp",
        "sub rsp, 8",
        "call {handler}",
        "add rsp, 8",
        "cmp rax, 0",
        "je 2f",
        "cmp rax, 1",
        "je 3f",
        "mov rdi, 0xff",
        "call {resume_failed}",
        "2:",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rbp",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rbx",
        "pop rax",
        "vmresume",
        "setna dil",
        "movzx rdi, dil",
        "call {resume_failed}",
        "3:",
        "mov rsp, qword ptr [rip + {return_rsp}]",
        "xor eax, eax",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "ret",
        handler = sym handle_vmexit,
        resume_failed = sym vmresume_failed,
        return_rsp = sym VMX_RETURN_RSP,
    );
}

// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
#[unsafe(naked)]
pub(crate) unsafe extern "C" fn vmlaunch_entry(frame: *const VmExitFrame) -> u64 {
    core::arch::naked_asm!(
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov qword ptr [rip + {return_rsp}], rsp",
        // W4 (KI-2): restore the guest GPRs from the regs-door image —
        // arg0 (`rdi`) is the frame pointer in the struct's `#[repr(C)]`
        // push order (`r15` at +0 ... `rax` at +112); `rdi` restores
        // last. The create image is `VmExitFrame::zeroed()`, identical
        // to the W1 literal `xor` sequence.
        "mov rax, [rdi + 112]",
        "mov rbx, [rdi + 104]",
        "mov rcx, [rdi + 96]",
        "mov rdx, [rdi + 88]",
        "mov rsi, [rdi + 80]",
        "mov rbp, [rdi + 64]",
        "mov r8,  [rdi + 56]",
        "mov r9,  [rdi + 48]",
        "mov r10, [rdi + 40]",
        "mov r11, [rdi + 32]",
        "mov r12, [rdi + 24]",
        "mov r13, [rdi + 16]",
        "mov r14, [rdi + 8]",
        "mov r15, [rdi + 0]",
        "mov rdi, [rdi + 72]",
        "vmlaunch",
        "setna al",
        "movzx rax, al",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "ret",
        return_rsp = sym VMX_RETURN_RSP,
    );
}

extern "C" fn vmresume_failed(failed: u64) -> ! {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    let error = unsafe { vm_instruction_error() };
    crate::serial_println!(
        "[HYP] vmresume failed flag={} vm_instruction_error={:#x}",
        failed,
        error
    );
    panic!("[HYP] vmresume failed");
}

fn vmxoff_bsp() -> Result<(), VmxError> {
    let mut state = BSP_HOST.lock();
    if !state.vmxon_active {
        return Ok(());
    }
    // SAFETY: callee contract -- caller is in VMX operation.
    unsafe { vmxoff_instruction()? };
    state.vmxon_active = false;
    state.current_vmcs = false;
    state.current_vmcs_phys = None;
    state.vmcs_launched = false;
    state.ept = None;
    state.vmcs = None;
    state.vmx_stack = None;
    state.vmxon = None;
    restore_bsp_controls_locked(&mut state);
    crate::serial_println!("[HYP] VMXOFF ok");
    Ok(())
}

fn restore_bsp_controls_locked(state: &mut VmxHost) {
    if state.saved_controls {
        // SAFETY: callee contract -- privileged register op on a live local.
        unsafe {
            write_cr4(state.original_cr4);
            write_cr0(state.original_cr0);
        }
        state.saved_controls = false;
    }
}

pub(crate) fn advance_guest_rip() -> Result<(), VmxError> {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        let rip = vmread(VMCS_GUEST_RIP)?;
        let len = vmread(VMCS_RO_VM_EXIT_INSTRUCTION_LEN)?;
        advance_guest_rip_by(rip, len)
    }
}

fn advance_guest_rip_by(rip: u64, len: u64) -> Result<(), VmxError> {
    if len == 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "advance_guest_rip",
            error: 0,
        });
    }
    let new_rip = rip
        .checked_add(len)
        .ok_or(VmxError::GuestMemoryOutOfRange)?;
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe { vmwrite_checked(VMCS_GUEST_RIP, new_rip, "guest_rip_advance") }
}

/// corr-w25-vmx-rip-order (F-VR-1): read `VMCS_GUEST_RIP` after the
/// retire so the exit fold can re-fold the parked `regs.rip` -- the
/// trio sync runs before `advance_guest_rip` (F-VXD-6 ordering), so
/// the image's `rip` still latches the fault RIP until the
/// post-advance write makes it the next instruction `VcpuReg::Nrip`
/// answers and the next entry's `apply_regs_to_vmcs` restores.
pub(crate) fn read_guest_rip() -> Result<u64, VmxError> {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe { vmread(VMCS_GUEST_RIP) }
}

fn control_msr(caps: VmxCapabilities, true_msr: u32, legacy_msr: u32) -> u32 {
    if caps.true_controls {
        true_msr
    } else {
        legacy_msr
    }
}

fn adjust_control(name: &'static str, msr: u32, desired: u32) -> Result<u32, VmxError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let raw = unsafe { read_msr(msr) };
    let must_be_one = raw as u32;
    let allowed_one = (raw >> 32) as u32;
    let adjusted = (desired | must_be_one) & allowed_one;
    if (adjusted & desired) != desired {
        return Err(VmxError::UnsupportedControl {
            control: name,
            desired,
            allowed_one,
        });
    }
    Ok(adjusted)
}

fn alloc_zeroed_page(kind: &'static str) -> Result<PhysAddr, VmxError> {
    let phys = {
        let mut pmm = PMM.lock();
        pmm.allocate(0).ok_or(VmxError::OutOfMemory(kind))?
    };
    if !phys.is_aligned() {
        if let Err(err) = PMM.lock().free(phys, 0) {
            crate::serial_println!(
                "[VMX] alignment rollback free of {:#x} refused ({:?})",
                phys.as_u64(),
                err
            );
        }
        return Err(VmxError::OutOfMemory(kind));
    }
    let virt = match phys.as_u64().checked_add(DIRECT_MAP_OFFSET) {
        Some(v) => v,
        None => {
            if let Err(err) = PMM.lock().free(phys, 0) {
                crate::serial_println!(
                    "[VMX] direct-map rollback free of {:#x} refused ({:?})",
                    phys.as_u64(),
                    err
                );
            }
            return Err(VmxError::OutOfMemory(kind));
        }
    };
    // SAFETY: `virt as *mut u8` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write_bytes(virt as *mut u8, 0, PAGE_SIZE as usize);
    }
    Ok(phys)
}

/// Map an extended-page-table page through the kernel's direct
/// physical map.
///
/// SAFETY: `phys` must name a page-aligned, PMM-owned EPT frame that
/// stays live in the direct map for the whole `&'static mut` borrow —
/// every caller reaches one via `self.pml4`, `ensure_table` (freshly
/// PMM-allocated and `table_pages`-retained), or an entry's
/// `EPT_ADDR_MASK` payload of a table THIS walk validated. Holding the
/// borrow across any call that could free or repurpose the frame is
/// unsound; the checked add refuses a `phys` that would wrap the
/// offset.
unsafe fn table_mut(phys: PhysAddr) -> &'static mut [u64; 512] {
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .expect("table_mut: phys + DIRECT_MAP_OFFSET overflow");
    // SAFETY: `phys` names a PMM-owned, direct-mapped EPT table frame per the contract above; `virt` checked non-wrapping.
    unsafe { &mut *(virt as *mut [u64; 512]) }
}

#[repr(C, packed)]
struct DescriptorTablePointer {
    _limit: u16,
    base: u64,
}

// SAFETY: contract -- stores the descriptor table through a live local.
/// fix-w25-vmx-worldswitch (F-VWS-10): the gated per-exit record --
/// lives away from `handle_vmexit`'s head so the off-by-default
/// posture is pin-checkable.
fn vmexit_trace(ctx: &VmExitContext) {
    crate::serial_println!(
        "[HYP] VM-exit reason={:#x} qual={:#x} rip={:#x} -> stop",
        ctx.reason,
        ctx.qualification,
        ctx.guest_rip
    );
}

unsafe fn sgdt() -> DescriptorTablePointer {
    let mut ptr = DescriptorTablePointer { _limit: 0, base: 0 };
    // SAFETY: `sgdt [{}]` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("sgdt [{}]", in(reg) &mut ptr, options(nostack, preserves_flags));
    }
    ptr
}

// SAFETY: contract -- stores the descriptor table through a live local.
unsafe fn sidt() -> DescriptorTablePointer {
    let mut ptr = DescriptorTablePointer { _limit: 0, base: 0 };
    // SAFETY: `sidt [{}]` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("sidt [{}]", in(reg) &mut ptr, options(nostack, preserves_flags));
    }
    ptr
}

// SAFETY: contract -- `msr` names an MSR implemented per the caller's feature gate.
unsafe fn read_msr(msr: u32) -> u64 {
    let low: u32;
    let high: u32;
    // SAFETY: `rdmsr` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "rdmsr",
            in("ecx") msr,
            out("eax") low,
            out("edx") high,
            options(nostack, preserves_flags)
        );
    }
    ((high as u64) << 32) | low as u64
}

// SAFETY: contract -- `msr` names an MSR implemented per the caller's feature gate.
unsafe fn write_msr(msr: u32, value: u64) {
    // SAFETY: `wrmsr` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "wrmsr",
            in("ecx") msr,
            in("eax") value as u32,
            in("edx") (value >> 32) as u32,
            options(nostack, preserves_flags)
        );
    }
}

// SAFETY: contract -- privileged control-register op in ring-0 context.
unsafe fn read_cr0() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr0` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr0", out(reg) value, options(nomem, nostack));
    }
    value
}

// SAFETY: contract -- privileged control-register op in ring-0 context.
unsafe fn write_cr0(value: u64) {
    // SAFETY: `mov cr0, {}` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov cr0, {}", in(reg) value, options(nostack));
    }
}

// SAFETY: contract -- privileged control-register op in ring-0 context.
unsafe fn read_cr3() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr3", out(reg) value, options(nomem, nostack));
    }
    value
}

/// W16 (pf-delivery): guest CR2 has no VMCS field -- it lives in the
/// CPU register the host may clobber between an exit and the next
/// entry. The run arm writes the stashed value inside the
/// interrupts-off window immediately before `vmlaunch`/`vmresume`,
/// so a reflected (or re-delivered) #PF lands with the faulting
/// linear address the exit recorded verbatim.
pub unsafe fn write_cr2(value: u64) {
    // SAFETY: `mov cr2, {}` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov cr2, {}", in(reg) value, options(nostack));
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-5): read the live CR2 -- the run
/// arm saves the host's value and captures the guest's register
/// state post-exit (a guest `mov cr2` has no intercept and lands on
/// the live register).
pub(crate) unsafe fn read_cr2() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr2` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr2", out(reg) value, options(nomem, nostack));
    }
    value
}

// fix-w25-vmx-worldswitch (F-VWS-2): DR0-DR3, DR6 and CR8 have no
// VMCS field and no MOV-DR intercept -- they ride the live registers
// straight through the world switch. DR7 is already covered by the
// GUEST_DR7 VMCS field (entry loads it, exit resets to 0x400) and
// DEBUGCTL is committed by the F-VWS-4 entry-load bit (exit clears
// it architecturally); what remains is this explicit save/restore
// pair swapped inside the run arm's IRQ-off window.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DebugRegs {
    pub dr0: u64,
    pub dr1: u64,
    pub dr2: u64,
    pub dr3: u64,
    pub dr6: u64,
    pub cr8: u64,
}

impl DebugRegs {
    /// Guest reset image: DR0-3=0, DR6=0xffff0ff0, CR8=0.
    pub(crate) const fn guest_reset() -> Self {
        Self {
            dr0: 0,
            dr1: 0,
            dr2: 0,
            dr3: 0,
            dr6: 0xffff_0ff0,
            cr8: 0,
        }
    }
}

macro_rules! dr_access {
    ($read_fn:ident, $write_fn:ident, $dr:literal) => {
        // SAFETY: contract -- privileged debug-register op in ring-0 context.
        unsafe fn $read_fn() -> u64 {
            let value: u64;
            // SAFETY: `mov` DR -- privileged op; operands/options declare the effects.
            unsafe {
                asm!(concat!("mov {}, ", $dr), out(reg) value, options(nomem, nostack));
            }
            value
        }
        // SAFETY: contract -- privileged debug-register op in ring-0 context.
        unsafe fn $write_fn(value: u64) {
            // SAFETY: `mov` DR -- privileged op; operands/options declare the effects.
            unsafe {
                asm!(concat!("mov ", $dr, ", {}"), in(reg) value, options(nostack));
            }
        }
    };
}
dr_access!(read_dr0, write_dr0, "dr0");
dr_access!(read_dr1, write_dr1, "dr1");
dr_access!(read_dr2, write_dr2, "dr2");
dr_access!(read_dr3, write_dr3, "dr3");
dr_access!(read_dr6, write_dr6, "dr6");

// SAFETY: contract -- privileged task-priority-register op in ring-0 context.
unsafe fn read_cr8() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr8` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr8", out(reg) value, options(nomem, nostack));
    }
    value
}

// SAFETY: contract -- privileged task-priority-register op in ring-0 context.
unsafe fn write_cr8(value: u64) {
    // SAFETY: `mov cr8, {}` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov cr8, {}", in(reg) value, options(nostack));
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-2): capture the live DR0-3/DR6/CR8
/// set -- the host's pre-entry, the guest's post-exit.
pub(crate) unsafe fn save_debug_regs() -> DebugRegs {
    // SAFETY: callee contract -- privileged ops inside the run arm's IRQ-off window.
    unsafe {
        DebugRegs {
            dr0: read_dr0(),
            dr1: read_dr1(),
            dr2: read_dr2(),
            dr3: read_dr3(),
            dr6: read_dr6(),
            cr8: read_cr8(),
        }
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-2): install a DR0-3/DR6/CR8 image
/// -- the guest's pre-entry, the host's post-exit.
pub(crate) unsafe fn restore_debug_regs(regs: &DebugRegs) {
    // SAFETY: callee contract -- privileged ops inside the run arm's IRQ-off window.
    unsafe {
        write_dr0(regs.dr0);
        write_dr1(regs.dr1);
        write_dr2(regs.dr2);
        write_dr3(regs.dr3);
        write_dr6(regs.dr6);
        write_cr8(regs.cr8);
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-3): legacy FXSAVE into a 512-byte
/// 16-aligned image -- the codebase carries no XSAVE feature bit
/// yet, so the switch covers the FXSAVE footprint (x87/MMX/XMM0-15
/// + MXCSR). corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-2): the
/// XCR0/PKRU registers the footprint can't carry are pinned
/// host-side by the run arm's windows (context::xcr0/pkru pair
/// restored post-exit); guest-side programs stay per-slice -- a
/// bounded residual, disclosed.
pub(crate) unsafe fn fxsave_vcpu(image: *mut u8) {
    // SAFETY: `fxsave64` writes the 512-byte region `image` names -- alignment is a caller contract.
    unsafe {
        asm!("fxsave64 [{}]", in(reg) image, options(nostack));
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-3): FXRSTOR mirror of `fxsave_vcpu`.
pub(crate) unsafe fn fxrstor_vcpu(image: *const u8) {
    // SAFETY: `fxrstor64` reads the 512-byte region `image` names -- alignment is a caller contract.
    unsafe {
        asm!("fxrstor64 [{}]", in(reg) image, options(nostack));
    }
}

// SAFETY: contract -- privileged control-register op in ring-0 context.

unsafe fn read_cr4() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr4` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr4", out(reg) value, options(nomem, nostack));
    }
    value
}

// SAFETY: contract -- privileged control-register op in ring-0 context.
unsafe fn write_cr4(value: u64) {
    // SAFETY: `mov cr4, {}` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov cr4, {}", in(reg) value, options(nostack));
    }
}

// SAFETY: contract -- caller follows the VMX lifecycle; `phys` names the VMXON region frame.
unsafe fn vmxon_instruction(phys: u64) -> Result<(), VmxError> {
    let failed: u8;
    let operand = phys;
    // SAFETY: `vmxon [{operand}]` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "vmxon [{operand}]",
            "setna {failed}",
            operand = in(reg) &operand,
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmxon",
            error: 0,
        });
    }
    Ok(())
}

// SAFETY: contract -- caller is leaving VMX operation.
unsafe fn vmxoff_instruction() -> Result<(), VmxError> {
    let failed: u8;
    // SAFETY: `vmxoff` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "vmxoff",
            "setna {failed}",
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmxoff",
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            error: unsafe { vm_instruction_error() },
        });
    }
    Ok(())
}

// SAFETY: contract -- caller is in VMX operation; `phys` names a VMCS region frame.
pub(crate) unsafe fn vmclear_instruction(phys: u64) -> Result<(), VmxError> {
    let failed: u8;
    let operand = phys;
    // SAFETY: `vmclear [{operand}]` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "vmclear [{operand}]",
            "setna {failed}",
            operand = in(reg) &operand,
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmclear",
            error: 0,
        });
    }
    Ok(())
}

/// INVEPT type 1 -- single-context invalidation of every EPT-derived
/// translation associated with one EPTP (SDM Vol. 3C 30.3.3).
const INVEPT_SINGLE_CONTEXT: u64 = 1;

// SAFETY: contract -- caller is in VMX operation on the issuing CPU;
// `eptp` is a retired EPTP whose cached translations are invalidated.
unsafe fn invept_single_context(eptp: u64) -> Result<(), VmxError> {
    let failed: u8;
    // The INVEPT operand is a 128-bit descriptor in memory: bits 63:0
    // the EPTP value, bits 127:64 reserved-zero.
    let descriptor: [u64; 2] = [eptp, 0];
    // SAFETY: `invept {typ}, [{descriptor}]` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "invept {typ}, [{descriptor}]",
            "setna {failed}",
            typ = in(reg) INVEPT_SINGLE_CONTEXT,
            descriptor = in(reg) &descriptor,
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "invept",
            error: 0,
        });
    }
    Ok(())
}

// SAFETY: contract -- caller is in VMX operation; `phys` names a VMCS region frame.
unsafe fn vmptrld_instruction(phys: u64) -> Result<(), VmxError> {
    let failed: u8;
    let operand = phys;
    // SAFETY: `vmptrld [{operand}]` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!(
            "vmptrld [{operand}]",
            "setna {failed}",
            operand = in(reg) &operand,
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmptrld",
            error: 0,
        });
    }
    Ok(())
}

// SAFETY: contract -- caller is in VMX operation with a current VMCS; `field` is an encoded VMCS field.
unsafe fn vmwrite(field: u64, value: u64) -> Result<(), VmxError> {
    let failed: u8;
    // SAFETY: `vmwrite {field}, {value}` -- privileged op; operands/options declare the effects.
    unsafe {
        // VMWRITE r/m64, r64 — the field index is the destination
        // operand.
        asm!(
            "vmwrite {field}, {value}",
            "setna {failed}",
            value = in(reg) value,
            field = in(reg) field,
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmwrite",
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            error: unsafe { vm_instruction_error() },
        });
    }
    Ok(())
}

/// Read a VMCS field by index — used by the exit arm for guest-state
/// it must inspect outside the fixed frame (e.g. guest CR3).
// SAFETY: contract -- caller is in VMX operation with a current VMCS; `field` is an encoded VMCS field.
pub(crate) unsafe fn vmread_field(field: u64) -> Result<u64, VmxError> {
    vmread(field)
}

/// Write a VMCS field by index — used by the exit arm to author
/// guest-state fields outside the fixed frame (e.g. PDPTRs).
// SAFETY: contract -- caller is in VMX operation with a current VMCS; `field` is an encoded VMCS field.
pub(crate) unsafe fn vmwrite_field(field: u64, value: u64) -> Result<(), VmxError> {
    vmwrite(field, value)
}

// SAFETY: contract -- caller is in VMX operation with a current VMCS; `field` is an encoded VMCS field.
unsafe fn vmread(field: u64) -> Result<u64, VmxError> {
    let value: u64;
    let failed: u8;
    // SAFETY: `vmread {value}, {field}` -- privileged op; operands/options declare the effects.
    unsafe {
        // VMREAD r/m64, r64 — the register destination is the first
        // operand, the field index the second.
        asm!(
            "vmread {value}, {field}",
            "setna {failed}",
            field = in(reg) field,
            value = lateout(reg) value,
            failed = lateout(reg_byte) failed,
            options(nostack)
        );
    }
    if failed != 0 {
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmread",
            error: 0,
        });
    }
    Ok(value)
}

// SAFETY: contract -- caller is in VMX operation with a current VMCS; `field` is an encoded VMCS field.
unsafe fn vmwrite_checked(field: u64, value: u64, name: &'static str) -> Result<(), VmxError> {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        if let Err(err) = vmwrite(field, value) {
            crate::serial_println!("[HYP] vmwrite refused field={} ({:?})", name, err);
            return Err(err);
        }
        let actual = vmread(field)?;
        if actual != value {
            return Err(VmxError::VmcsReadbackMismatch {
                field: name,
                expected: value,
                actual,
            });
        }
    }
    Ok(())
}

// SAFETY: contract -- caller is in VMX operation with a current VMCS; `field` is an encoded VMCS field.
pub(crate) unsafe fn vm_instruction_error() -> u64 {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe { vmread(VMCS_RO_VM_INSTRUCTION_ERROR).unwrap_or(0xffff_ffff) }
}

// ─── W1 (vmx-exec-kvm): run-arm helpers ───────────────────────────────
// The *callers* of the provisioned enable/entry set live in `vmxrun.rs`
// — the r41_1 uncalled census scans this file's own lines. The helpers
// below touch only module-private state (`BSP_HOST`, the stash, the
// private `vm*` instruction wrappers) and call none of the census's
// pinned-uncalled names themselves.

/// The last completed guest exit's context + register frame, stashed by
/// `handle_vmexit` before the stub's Stop path drops it. Peeked by the
/// run arm both ways — post-entry it IS the fresh exit record;
/// pre-entry it feeds `vmresume_entry` the guest GPRs (VMX keeps no
/// GPR state in the VMCS).
static LAST_VMEXIT: Mutex<Option<(VmExitContext, VmExitFrame)>> = Mutex::new(None);

/// Copy out the stashed record — used both pre-entry (feeding
/// `vmresume_entry` the previous exit's guest GPRs) and post-entry
/// (reading the record of the exit just completed). Peek, never take:
/// the stash must persist into the next `vmresume`.
pub(crate) fn peek_last_vmexit() -> Option<(VmExitContext, VmExitFrame)> {
    *LAST_VMEXIT.lock()
}

/// The launch-session host stack — one provisioned page (`vmexit_stub`'s
/// frame + the Rust handler's fmt path). Lazily allocated once per
/// `vmxon` session; `vmxoff_bsp` drops it with the session.
pub(crate) fn ensure_vmx_stack() -> Result<(), VmxError> {
    let mut state = BSP_HOST.lock();
    if state.vmx_stack.is_none() {
        state.vmx_stack = Some(VmxRegion::new_zeroed("vmx-stack")?);
    }
    Ok(())
}

/// Borrow the BSP launch stack for the VMCS host-state write — the
/// configured-VMCS call itself stays provisioned in this module; its
/// callers live in `vmxrun.rs`.
pub(crate) fn with_bsp_vmx_stack<R>(f: impl FnOnce(&VmxRegion) -> R) -> Option<R> {
    let state = BSP_HOST.lock();
    state.vmx_stack.as_ref().map(f)
}

/// Make `vmcs` the loaded/current VMCS on this BSP: `vmclear` +
/// `vmptrld` when a different VMCS is current, else keep the session.
/// A displaced VMCS is *not* cleared — the §9.6 per-Vm `vmclear`
/// ruling is the teardown's subject, not the load-side transition's.
///
/// Returns `true` when the VMCS is now in the *clear* state — the next
/// entry must `vmlaunch`; `false` means it is launched and current and
/// the next entry must `vmresume`.
pub(crate) fn ensure_current_vmcs(vmcs: &Vmcs) -> Result<bool, VmxError> {
    let phys = vmcs.phys().as_u64();
    let mut state = BSP_HOST.lock();
    if state.current_vmcs_phys == Some(phys) {
        // Still loaded. `vmcs_launched == false` means the previous
        // launch faulted — the VMCS is clear again and must relaunch.
        return Ok(!state.vmcs_launched);
    }
    // SAFETY: callee contract -- caller is in VMX operation; `phys` names the VMCS region.
    unsafe {
        vmclear_instruction(phys)?;
        vmptrld_instruction(phys)?;
    }
    state.current_vmcs_phys = Some(phys);
    state.vmcs_launched = false;
    Ok(true)
}

/// Mark the current VMCS launched — called only after an entry that
/// returned through the stub's Stop path (a `vmlaunch`/`vmresume`
/// that faulted returns the flag *before* this point).
pub(crate) fn mark_vmcs_launched() {
    BSP_HOST.lock().vmcs_launched = true;
}

/// A-30-1 (row 72): the door image's VMCS field map — image index
/// (`sreg_id − VCPU_REG_END`) → guest-state field encoding, in
/// `VCPU_SREG_*` order: the eight segment blocks (selector, base,
/// limit, access-rights), GDTR/IDTR base+limit, then CR0/CR3/CR4/EFER.
/// 40 fields — the door's whole authored surface.
const SREG_VMCS_FIELDS: [u64; crate::vm::VCPU_SREG_IMAGE_LEN] = [
    VMCS_GUEST_ES_SELECTOR,
    VMCS_GUEST_CS_SELECTOR,
    VMCS_GUEST_SS_SELECTOR,
    VMCS_GUEST_DS_SELECTOR,
    VMCS_GUEST_FS_SELECTOR,
    VMCS_GUEST_GS_SELECTOR,
    VMCS_GUEST_LDTR_SELECTOR,
    VMCS_GUEST_TR_SELECTOR,
    VMCS_GUEST_ES_BASE,
    VMCS_GUEST_CS_BASE,
    VMCS_GUEST_SS_BASE,
    VMCS_GUEST_DS_BASE,
    VMCS_GUEST_FS_BASE,
    VMCS_GUEST_GS_BASE,
    VMCS_GUEST_LDTR_BASE,
    VMCS_GUEST_TR_BASE,
    VMCS_GUEST_ES_LIMIT,
    VMCS_GUEST_CS_LIMIT,
    VMCS_GUEST_SS_LIMIT,
    VMCS_GUEST_DS_LIMIT,
    VMCS_GUEST_FS_LIMIT,
    VMCS_GUEST_GS_LIMIT,
    VMCS_GUEST_LDTR_LIMIT,
    VMCS_GUEST_TR_LIMIT,
    VMCS_GUEST_ES_AR,
    VMCS_GUEST_CS_AR,
    VMCS_GUEST_SS_AR,
    VMCS_GUEST_DS_AR,
    VMCS_GUEST_FS_AR,
    VMCS_GUEST_GS_AR,
    VMCS_GUEST_LDTR_AR,
    VMCS_GUEST_TR_AR,
    VMCS_GUEST_GDTR_BASE,
    VMCS_GUEST_GDTR_LIMIT,
    VMCS_GUEST_IDTR_BASE,
    VMCS_GUEST_IDTR_LIMIT,
    VMCS_GUEST_CR0,
    VMCS_GUEST_CR3,
    VMCS_GUEST_CR4,
    VMCS_GUEST_EFER,
];

/// The `vmwrite_checked` diagnostic tag for an image index — grouped
/// per the field map's block layout.
fn sreg_field_name(idx: usize) -> &'static str {
    match idx {
        0..=7 => "guest_selector",
        8..=15 => "guest_base",
        16..=23 => "guest_limit",
        24..=31 => "guest_ar",
        32..=33 => "guest_gdtr",
        34..=35 => "guest_idtr",
        _ => "guest_ctrl",
    }
}

/// The value an authored image field enters with: verbatim for every
/// door field except CR0/CR4, which clamp through the fixed windows —
/// `(authored | (fixed0 minus the unrestricted-waived PE/PG) | NE) &
/// fixed1` for CR0 and `(authored | fixed0) & fixed1` for CR4. A VMM
/// that authors PE|PG keeps them (protected-mode entry is the door's
/// purpose); the real-mode seed's NE-only profile is preserved.
/// SDM 26.3.1.5: the "IA-32e mode guest" VM-entry control must equal
/// the value `EFER.LMA` will hold at the completion of entry — a
/// nested L0 runs that consistency check on each `vmresume`, so an
/// L2 carrying `LME` without `LMA` (the pre-paging transition state)
/// must enter with the bit clear, and the arm's emulated `mov cr0`
/// path (`emulate_cr0_write`) sets `LMA` first and lands here with
/// the bit set. Keep the pair glued: every door-side EFER
/// application rewrites the control bit to match.
fn sync_ia32e_entry_bit(efer: u64) -> Result<(), VmxError> {
    const VM_ENTRY_IA32E_MODE: u64 = 1 << 9;
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        let mut ctls = vmread(VMCS_CTRL_VM_ENTRY_CONTROLS)?;
        if efer & EFER_LMA != 0 {
            ctls |= VM_ENTRY_IA32E_MODE;
        } else {
            ctls &= !VM_ENTRY_IA32E_MODE;
        }
        vmwrite_checked(VMCS_CTRL_VM_ENTRY_CONTROLS, ctls, "entry_ctls_ia32e_sync")
    }
}

/// W4 (bzimage-consumer): apply a masked-bit `mov cr0` write into the
/// loaded VMCS so the guest's own instruction never executes in L2
/// (see the `cr0_mask` site for the nested-KVM bound). The write
/// lands in guest-CR0 and the read shadow, keeps `EFER.LMA` honest
/// with PG, and re-glues the IA-32e entry bit, so the next resume
/// presents one consistent (un)paged image.
/// w25-fix-vmexit-dispatch (F-VXD-5): the stored field is reconciled
/// through the fixed windows first -- the same
/// `(authored | (fixed0 minus the unrestricted-waived PE/PG) | NE) &
/// fixed1` fold `sreg_effective` runs at the door and the CR4 twin
/// runs below. A guest value missing a fixed-1 bit or setting a
/// reserved bit can no longer wedge the vCPU on the next entry's
/// invalid-guest-state check; the shadow still carries the authored
/// word verbatim so `mov from cr0` reads stay honest.
pub(crate) fn emulate_cr0_write(value: u64) -> Result<(), VmxError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
    let effective = (value | (fixed0 & !(CR0_PE | CR0_PG)) | CR0_NE) & fixed1;
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmwrite(VMCS_GUEST_CR0, effective)?;
        vmwrite(VMCS_CTRL_CR0_READ_SHADOW, value)?;
        let mut efer = vmread(VMCS_GUEST_EFER)?;
        // F-VMX-02 (w25-vmx-ept): LMA is the hardware conjunction
        // LME && PG -- the same derivation `sreg_effective` runs at
        // the EFER door. Deriving it from PG alone let a legacy-mode
        // guest (LME=0) writing CR0.PG compose the architecturally
        // illegal LMA=1/LME=0 state `sync_ia32e_entry_bit` then
        // propagated into the entry controls.
        if effective & CR0_PG != 0 && efer & EFER_LME != 0 {
            efer |= EFER_LMA;
        } else {
            efer &= !EFER_LMA;
        }
        vmwrite(VMCS_GUEST_EFER, efer)?;
        sync_ia32e_entry_bit(efer)
    }
}

/// W7 (linux-guest-init): the CR4 twin of `emulate_cr0_write` — the
/// mask covers VMXE|SMXE so a guest `mov cr4` touching them exits
/// here instead of #GP-ing in L2 (KVM's nested guest-state check
/// insists the VMCS field carry the forced set; the read shadow
/// carries the guest's authored value — its reads and reads after
/// the arm's write stay honest).
pub(crate) fn emulate_cr4_write(value: u64) -> Result<(), VmxError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmwrite(VMCS_GUEST_CR4, (value | fixed0) & fixed1)?;
        vmwrite(VMCS_CTRL_CR4_READ_SHADOW, value)
    }
}

/// W21 (efer-door): legality of a guest `WRMSR` to EFER -- the check
/// the exit fold runs before reporting the write to the leg. SDM: the
/// instruction `#GP(0)`s when the operand sets a reserved bit, and
/// when it changes `EFER.LME` while `CR0.PG` holds (both directions --
/// setting LME under active paging is as illegal as the clear the w19
/// trampoline composed). `EFER.LMA` is read-only: an operand carrying
/// it is tolerated here and recomputed at apply time by
/// `sreg_effective`. Caller contract: a current VMCS in the exit
/// fold.
pub(crate) fn efer_wrmsr_illegal(value: u64) -> Result<bool, VmxError> {
    if value & !EFER_WRITE_MASK != 0 {
        return Ok(true);
    }
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    let cr0 = unsafe { vmread(VMCS_GUEST_CR0) }?;
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    let efer = unsafe { vmread(VMCS_GUEST_EFER) }?;
    Ok(cr0 & CR0_PG != 0 && (efer ^ value) & EFER_LME != 0)
}

/// W7 (linux-guest-init): the VMCS read-shadow field paired with a
/// shadowed sreg index, if any — `sreg_effective`'s forced bits must
/// stay invisible to the guest's own `mov from cr` reads.
fn sreg_shadow_field(idx: usize) -> Option<u64> {
    if idx == (crate::syscall::VCPU_SREG_CR0 - crate::syscall::VCPU_REG_END) as usize {
        Some(VMCS_CTRL_CR0_READ_SHADOW)
    } else if idx == (crate::syscall::VCPU_SREG_CR4 - crate::syscall::VCPU_REG_END) as usize {
        Some(VMCS_CTRL_CR4_READ_SHADOW)
    } else {
        None
    }
}

fn sreg_effective(idx: usize, value: u64) -> u64 {
    if idx == (crate::syscall::VCPU_SREG_CR0 - crate::syscall::VCPU_REG_END) as usize {
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
        (value | (fixed0 & !(CR0_PE | CR0_PG)) | CR0_NE) & fixed1
    } else if idx == (crate::syscall::VCPU_SREG_CR4 - crate::syscall::VCPU_REG_END) as usize {
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
        // W7 (linux-guest-init): fixed0 as probed on this nested
        // carrier carries VMXE, and KVM's nested guest-state check
        // binds it into the L2's VMCS field — authoring CR4 without
        // it fails VM-entry (vm_instruction_error=0x5). The bit stays;
        // the cr4_mask+shadow pair is what keeps the guest's own
        // `mov cr4` writes from #GP-ing on it.
        (value | fixed0) & fixed1
    } else if idx == (crate::syscall::VCPU_SREG_EFER - crate::syscall::VCPU_REG_END) as usize {
        // W7 (linux-guest-init corr): compose LMA instead of landing
        // the authored word verbatim — a door-authored EFER carries
        // SCE|LME|NXE but never LMA (hardware derives it from
        // LME&&PG), and a verbatim write would let the
        // `sync_ia32e_entry_bit` re-glue clear entry bit9 while the
        // guest is in IA-32e. EFER is the last SREG_VMCS_FIELDS arm so
        // the live CR0 field already carries this apply's clamped
        // value when the arm runs.
        // W8 (sparse-init-null, corr F-W8SIN-REV-3): same
        // hardware-derivation rationale — `EFER.LMA` is not
        // door-writable (a guest `wrmsr` carries SCE/LME/NXE while LMA
        // reads back but clears on write; `emulate_cr0_write` owns the
        // live tracking). Union of both legs: forward the authored
        // door word AND re-derive LMA architecturally from authored
        // LME && landed CR0.PG — strictly stronger on both axes: a
        // spurious authored LMA bit can no longer stick, and a missing
        // one is re-derived on the admitted door input.
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        let cr0 = unsafe { vmread(VMCS_GUEST_CR0).unwrap_or(0) };
        let lma = if value & EFER_LME != 0 && cr0 & CR0_PG != 0 {
            EFER_LMA
        } else {
            0
        };
        (value & !EFER_LMA) | lma
    } else {
        value
    }
}

/// The create-time door image: the real-mode profile the first
/// `vmlaunch` enters with — `sreg_effective(…, 0)` reproduces the
/// pre-door literal (`(0|fixed0)&fixed1&!(PE|PG)|NE` for CR0,
/// `(0|fixed0)&fixed1` for CR4) since the fixed-0 PE/PG bits are the
/// unrestricted-waived set.
fn sregs_real_mode_seed() -> crate::vm::VcpuSregImage {
    crate::vm::VcpuSregImage::new(
        sreg_effective(
            (crate::syscall::VCPU_SREG_CR0 - crate::syscall::VCPU_REG_END) as usize,
            0,
        ),
        sreg_effective(
            (crate::syscall::VCPU_SREG_CR4 - crate::syscall::VCPU_REG_END) as usize,
            0,
        ),
    )
}

/// Author the bare-payload guest image inside the loaded VMCS — the
/// VMX twin of the SVM arm's create-time `provision_vcpu_state`
/// (DQ-30-1(b)): a VMCS is only writable while loaded+active, so the
/// authoring lives in the run arm. Writes the whole authored sreg
/// image — door-programmed fields land verbatim via `sreg_effective`
/// (CR0/CR4 clamped through the fixed windows), the real-mode create
/// image keeps flat segments, and the non-door literals (RIP at the
/// blob's GPA, RFLAGS reserved-bit, link pointer all-ones, activity
/// state "active") hold. Written on every *clear-state* entry (first
/// launch, or re-entry after a launch fault) — idempotent against the
/// VMCS's own fields; clears the image's dirty bitmap.
pub(crate) fn configure_vmcs_guest_state(
    sregs: &mut crate::vm::VcpuSregImage,
) -> Result<(), VmxError> {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        for idx in 0..crate::vm::VCPU_SREG_IMAGE_LEN {
            vmwrite_checked(
                SREG_VMCS_FIELDS[idx],
                sreg_effective(idx, sregs.get(idx)),
                sreg_field_name(idx),
            )?;
            // W7 (linux-guest-init): CR0/CR4 read shadows carry the
            // authored (pre-clamp) value — the guest's own `mov from
            // cr` reads the image it wrote, not the fixed0-forced
            // effective.
            if let Some(shadow) = sreg_shadow_field(idx) {
                vmwrite_checked(shadow, sregs.get(idx), "sreg read shadow")?;
            }
        }

        vmwrite_checked(VMCS_GUEST_RIP, 0, "guest_rip")?;
        vmwrite_checked(VMCS_GUEST_RSP, 0, "guest_rsp")?;
        // Bit 1 is the architecturally reserved 1 — the reset value.
        vmwrite_checked(VMCS_GUEST_RFLAGS, 0x2, "guest_rflags")?;

        vmwrite_checked(VMCS_GUEST_DR7, sregs.evolved.dr7, "guest_dr7")?;
        vmwrite_checked(
            VMCS_GUEST_SYSENTER_CS,
            sregs.evolved.sysenter_cs,
            "guest_sysenter_cs",
        )?;
        vmwrite_checked(
            VMCS_GUEST_SYSENTER_ESP,
            sregs.evolved.sysenter_esp,
            "guest_sysenter_esp",
        )?;
        vmwrite_checked(
            VMCS_GUEST_SYSENTER_EIP,
            sregs.evolved.sysenter_eip,
            "guest_sysenter_eip",
        )?;
        vmwrite_checked(VMCS_GUEST_PAT, sregs.evolved.pat, "guest_pat")?;
        // EFER lands via the door image (`SREG_VMCS_FIELDS` — authored
        // at the door, real-mode 0 at create).
        vmwrite_checked(
            VMCS_GUEST_DEBUGCTL,
            sregs.evolved.debugctl,
            "guest_debugctl",
        )?;
        // SMBASE stays at its zeroed-alloc value: the field is valid
        // only for SMM delivery (the payload never takes one), and
        // nested-VMX hypervisors expose a reduced vmwrite surface
        // where it is a reserved component.

        vmwrite_checked(
            VMCS_GUEST_ACTIVITY_STATE,
            sregs.evolved.activity,
            "activity_state",
        )?;
        vmwrite_checked(
            VMCS_GUEST_INTERRUPTIBILITY,
            sregs.evolved.interruptibility,
            "interruptibility",
        )?;
        vmwrite_checked(
            VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS,
            sregs.evolved.pending_debug,
            "pending_debug_exceptions",
        )?;
        vmwrite_checked(VMCS_GUEST_VMCS_LINK_POINTER, !0u64, "vmcs_link_pointer")?;
    }
    // Same re-sync source, unified across the w7-lgi/w8-sin merge:
    // the LANDED VMCS field, not the stash and not a re-derive of the
    // stash — under the unioned compose the landed field IS the
    // composed value, and reading it back also tracks any masking the
    // write itself applied.
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    sync_ia32e_entry_bit(unsafe { vmread(VMCS_GUEST_EFER) }?)?;
    sregs.clear_dirty();
    Ok(())
}

/// The resume-side twin of `configure_vmcs_guest_state`: writes ONLY
/// the door-dirty fields (guest-evolved state is never clobbered on
/// resume) and clears the bitmap. CR0/CR4 clamp through the fixed
/// windows. Returns the applied-field count — the `[HYP]` apply
/// marker's N.
pub(crate) fn apply_sregs_to_vmcs(
    sregs: &mut crate::vm::VcpuSregImage,
) -> Result<u32, VmxError> {
    let dirty = sregs.dirty_mask();
    let mut applied = 0u32;
    for (idx, field) in SREG_VMCS_FIELDS.iter().enumerate() {
        if dirty & (1u64 << idx) == 0 {
            continue;
        }
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        unsafe {
            vmwrite_checked(*field, sreg_effective(idx, sregs.get(idx)), sreg_field_name(idx))?;
            if let Some(shadow) = sreg_shadow_field(idx) {
                vmwrite_checked(shadow, sregs.get(idx), "sreg read shadow")?;
            }
        }
        if idx == (crate::syscall::VCPU_SREG_EFER - crate::syscall::VCPU_REG_END) as usize {
            // Re-sync from the landed field, not the raw stash — the
            // stash's LMA bit is meaningless (see `sreg_effective`),
            // and under the unioned compose the landed field carries
            // exactly the re-derived value the w7-lgi leg would
            // compute, plus whatever the vmwrite itself masked.
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let landed = unsafe { vmread(VMCS_GUEST_EFER) }?;
            sync_ia32e_entry_bit(landed)?;
        }
        applied += 1;
    }
    sregs.clear_dirty();
    Ok(applied)
}

/// Post-exit: fold the VMCS's 40 sreg fields back into the image so a
/// `Parked` door read observes the effective entered state (clamps and
/// any guest drift), matching the SVM arm where the VMCB IS the state.
/// Dirty bits survive — an authored field still awaiting the next
/// apply stays dirty.
pub(crate) fn sync_sregs_from_vmcs(
    sregs: &mut crate::vm::VcpuSregImage,
) -> Result<(), VmxError> {
    for (idx, field) in SREG_VMCS_FIELDS.iter().enumerate() {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        let value = unsafe { vmread(*field)? };
        sregs.sync(idx, value);
    }
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    sregs.evolved = unsafe {
        crate::vm::VmxGuestState {
            interruptibility: vmread(VMCS_GUEST_INTERRUPTIBILITY)?,
            activity: vmread(VMCS_GUEST_ACTIVITY_STATE)?,
            pending_debug: vmread(VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS)?,
            dr7: vmread(VMCS_GUEST_DR7)?,
            sysenter_cs: vmread(VMCS_GUEST_SYSENTER_CS)?,
            sysenter_esp: vmread(VMCS_GUEST_SYSENTER_ESP)?,
            sysenter_eip: vmread(VMCS_GUEST_SYSENTER_EIP)?,
            pat: vmread(VMCS_GUEST_PAT)?,
            debugctl: vmread(VMCS_GUEST_DEBUGCTL)?,
        }
    };
    Ok(())
}

/// W4 (KI-2): apply the regs-door image's VMCS-resident trio
/// (`rip`/`rsp`/`rflags`) to the loaded VMCS before an entry. The
/// image always equals the effective program — synced post-exit to
/// the hardware truth, door-authored in between — so the write is
/// unconditional: a vCPU that never saw a door write lands the create
/// image (`0`/`0`/`0x2`, the W1 literal posture) and a door write
/// lands at the very next entry.
pub(crate) fn apply_regs_to_vmcs(regs: &crate::vm::VmxRegsImage) -> Result<(), VmxError> {
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmwrite_checked(VMCS_GUEST_RIP, regs.rip, "guest_rip_regs")?;
        vmwrite_checked(VMCS_GUEST_RSP, regs.rsp, "guest_rsp_regs")?;
        vmwrite_checked(VMCS_GUEST_RFLAGS, regs.rflags, "guest_rflags_regs")?;
    }
    Ok(())
}

/// W4 (KI-2): fold the exit's GPR stash and the VMCS-resident trio
/// back into the regs-door image — run AFTER `advance_guest_rip` so
/// the parked `rip` is the next instruction (`VcpuReg::Nrip` reads
/// answer it). The next `vmresume`/relaunch restores `regs.frame`
/// wholesale, so the image IS the entry program.
pub(crate) fn sync_regs_from_vmcs(
    regs: &mut crate::vm::VmxRegsImage,
    frame: &VmExitFrame,
) -> Result<(), VmxError> {
    regs.frame = *frame;
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        regs.rip = vmread(VMCS_GUEST_RIP)?;
        regs.rsp = vmread(VMCS_GUEST_RSP)?;
        regs.rflags = vmread(VMCS_GUEST_RFLAGS)?;
    }
    Ok(())
}

/// The resume-path twin of `vmlaunch_entry` — same stop-return
/// contract (the stub's Stop path restores `VMX_RETURN_RSP`, zeroes
/// `rax`, and `ret`s into the caller; a flags-set `vmresume` returns
/// `setna`'s flag instead). Guest GPRs restore from the previous
/// exit's frame — `rdi` (arg0) is a `*const VmExitFrame` in the
/// struct's `#[repr(C)]` push order (`r15` at +0 … `rax` at +112);
/// `rdi` restores last. `vmlaunch_entry`'s zeroing stays the
/// first-entry semantic.
// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
#[unsafe(naked)]
pub(crate) unsafe extern "C" fn vmresume_entry(frame: *const VmExitFrame) -> u64 {
    core::arch::naked_asm!(
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov qword ptr [rip + {return_rsp}], rsp",
        // Restore the guest GPRs from the previous exit's frame —
        // arg0 (`rdi`) is the frame pointer; restore `rdi` last.
        "mov rax, [rdi + 112]",
        "mov rbx, [rdi + 104]",
        "mov rcx, [rdi + 96]",
        "mov rdx, [rdi + 88]",
        "mov rsi, [rdi + 80]",
        "mov rbp, [rdi + 64]",
        "mov r8,  [rdi + 56]",
        "mov r9,  [rdi + 48]",
        "mov r10, [rdi + 40]",
        "mov r11, [rdi + 32]",
        "mov r12, [rdi + 24]",
        "mov r13, [rdi + 16]",
        "mov r14, [rdi + 8]",
        "mov r15, [rdi + 0]",
        "mov rdi, [rdi + 72]",
        "vmresume",
        "setna al",
        "movzx rax, al",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "ret",
        return_rsp = sym VMX_RETURN_RSP,
    );
}
