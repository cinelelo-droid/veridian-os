//! AMD SVM bring-up for explicit hypervisor paths.
//!
//! The default boot path never probes SVM, writes SVM MSRs, allocates VMCBs, or
//! executes VMRUN. The public probe remains CPUID-only; the Ring-3 Vcpu run
//! arm (crate::vm) carries the entry path.

#![allow(dead_code)]

use core::arch::asm;

// D9/I6: SvmPage and VmcbPage must not be Copy. The `impl Drop` on SvmPage
// makes it non-Copy (Rust forbids Copy on types with Drop). VmcbPage
// contains SvmPage, so it is transitively non-Copy. If someone re-adds
// `#[derive(Copy)]`, compilation fails with E0204.

use heapless::Vec;
use spin::Mutex;

use crate::arch::x86_64::hypervisor::cpu::{
    CpuVendor, detect_cpu_vendor, detect_svm_support_probe_only, max_extended_leaf,
};
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use crate::mm::tlb::current_cpu_index;

const IA32_EFER: u32 = 0xc000_0080;
const IA32_PAT: u32 = 0x0000_0277;
const IA32_FS_BASE: u32 = 0xc000_0100;
const IA32_GS_BASE: u32 = 0xc000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xc000_0102;
const IA32_APIC_BASE: u32 = 0x0000_001b;
/// IA32_APIC_BASE bit 10 — x2APIC mode: no LAPIC MMIO window exists
/// (the registers are MSR-addressed).
const IA32_APIC_BASE_EXTD: u64 = 1 << 10;
/// IA32_APIC_BASE bit 11 — the APIC's global enable; clear decodes no
/// MMIO window at all.
const IA32_APIC_BASE_EN: u64 = 1 << 11;
const IA32_TSC: u32 = 0x0000_0010;
const IA32_MISC_ENABLE: u32 = 0x0000_01a0;
const IA32_TSC_AUX: u32 = 0xc000_0103;
const IA32_STAR: u32 = 0xc000_0081;
const IA32_LSTAR: u32 = 0xc000_0082;
const IA32_CSTAR: u32 = 0xc000_0083;
const IA32_SFMASK: u32 = 0xc000_0084;
const IA32_SYSENTER_CS: u32 = 0x0000_0174;
const IA32_SYSENTER_ESP: u32 = 0x0000_0175;
const IA32_SYSENTER_EIP: u32 = 0x0000_0176;
const EFER_SCE: u64 = 1 << 0;
const EFER_LME: u64 = 1 << 8;
const EFER_LMA: u64 = 1 << 10;
const EFER_NXE: u64 = 1 << 11;
const EFER_SVME: u64 = 1 << 12;
const MSR_VM_CR: u32 = 0xc001_0114;
const MSR_VM_HSAVE_PA: u32 = 0xc001_0117;

const VM_CR_SVM_LOCK: u64 = 1 << 3;
const VM_CR_SVMDIS: u64 = 1 << 4;

// AMD APM Vol. 2, SVM CPUID Fn8000_000A feature bits.
const SVM_FEATURE_NP: u32 = 1 << 0;
const SVM_FEATURE_NRIP: u32 = 1 << 3;
const SVM_FEATURE_VMCB_CLEAN: u32 = 1 << 5;
const SVM_FEATURE_FLUSH_BY_ASID: u32 = 1 << 6;
const SVM_FEATURE_DECODE_ASSIST: u32 = 1 << 7;

// AMD APM Vol. 2, VMCB control area offsets.
const VMCB_CONTROL_INTERCEPT_CR_READ: usize = 0x000;
const VMCB_CONTROL_INTERCEPT_CR_WRITE: usize = 0x002;
const VMCB_CONTROL_INTERCEPT_DR_READ: usize = 0x004;
const VMCB_CONTROL_INTERCEPT_DR_WRITE: usize = 0x006;
const VMCB_CONTROL_INTERCEPT_EXCEPTIONS: usize = 0x008;
const VMCB_CONTROL_INTERCEPT_MISC1: usize = 0x00c;
const VMCB_CONTROL_INTERCEPT_MISC2: usize = 0x010;
const VMCB_CONTROL_IOPM_BASE_PA: usize = 0x040;
const VMCB_CONTROL_MSRPM_BASE_PA: usize = 0x048;
const VMCB_CONTROL_TSC_OFFSET: usize = 0x050;
const VMCB_CONTROL_ASID: usize = 0x058;
const VMCB_CONTROL_TLB_CONTROL: usize = 0x05c;
const VMCB_CONTROL_INT_CTL: usize = 0x060;
const VMCB_CONTROL_EXITCODE: usize = 0x070;
const VMCB_CONTROL_EXITINFO1: usize = 0x078;
const VMCB_CONTROL_EXITINFO2: usize = 0x080;
const VMCB_CONTROL_EXITINTINFO: usize = 0x088;
const VMCB_CONTROL_NP_ENABLE: usize = 0x090;
const VMCB_CONTROL_N_CR3: usize = 0x0b0;
const VMCB_CONTROL_CLEAN_BITS: usize = 0x0c0;
const VMCB_CONTROL_NRIP: usize = 0x0c8;

// AMD APM Vol. 2, VMCB state-save area offsets.
const VMCB_SAVE_ES: usize = 0x400;
const VMCB_SAVE_CS: usize = 0x410;
const VMCB_SAVE_SS: usize = 0x420;
const VMCB_SAVE_DS: usize = 0x430;
const VMCB_SAVE_FS: usize = 0x440;
const VMCB_SAVE_GS: usize = 0x450;
const VMCB_SAVE_GDTR: usize = 0x460;
const VMCB_SAVE_LDTR: usize = 0x470;
const VMCB_SAVE_IDTR: usize = 0x480;
const VMCB_SAVE_TR: usize = 0x490;
const VMCB_SAVE_CPL: usize = 0x4cb;
const VMCB_SAVE_EFER: usize = 0x4d0;
const VMCB_SAVE_CR4: usize = 0x548;
const VMCB_SAVE_CR3: usize = 0x550;
const VMCB_SAVE_CR0: usize = 0x558;
const VMCB_SAVE_DR7: usize = 0x560;
const VMCB_SAVE_DR6: usize = 0x568;
const VMCB_SAVE_RFLAGS: usize = 0x570;
const VMCB_SAVE_RIP: usize = 0x578;
const VMCB_SAVE_RSP: usize = 0x5d8;
const VMCB_SAVE_RAX: usize = 0x5f8;
const VMCB_SAVE_CR2: usize = 0x640;
const VMCB_SAVE_G_PAT: usize = 0x648;
// fix-w25-vmx-worldswitch (F-VWS-1): the save-area G_* MSR block the
// host-save page carries (also the VMLOAD/VMSAVE subset).
const VMCB_G_STAR: usize = 0x600;
const VMCB_G_LSTAR: usize = 0x608;
const VMCB_G_CSTAR: usize = 0x610;
const VMCB_G_SFMASK: usize = 0x618;
const VMCB_G_KERNEL_GS_BASE: usize = 0x620;
const VMCB_G_SYSENTER_CS: usize = 0x628;
const VMCB_G_SYSENTER_ESP: usize = 0x630;
const VMCB_G_SYSENTER_EIP: usize = 0x638;
const VMCB_G_DEBUGCTL: usize = 0x650;
const IA32_DEBUGCTL: u32 = 0x0000_01d9;

const SVM_INTERCEPT_CPUID: u64 = 1 << 18;
const SVM_INTERCEPT_HLT: u64 = 1 << 24;
const SVM_INTERCEPT_IOIO: u64 = 1 << 27;
const SVM_INTERCEPT_MSR: u64 = 1 << 28;
const SVM_INTERCEPT_SHUTDOWN: u64 = 1 << 31;
const SVM_INTERCEPT_VMRUN: u64 = 1 << 32;
// APM Vol. 2: INTR/NMI are MISC1 bits 0/1 at offset 0x00c.
const SVM_INTERCEPT_INTR: u32 = 1 << 0;
const SVM_INTERCEPT_NMI: u32 = 1 << 1;
/// F-VMM-1-8: the MISC1 bits `set_intercepts_basic` owns — the word is
/// read-modify-written per entry so bits outside this set a door may
/// arm are never silently cleared.
const BASIC_MISC1_INTERCEPTS: u64 = SVM_INTERCEPT_CPUID
    | SVM_INTERCEPT_HLT
    | SVM_INTERCEPT_IOIO
    | SVM_INTERCEPT_MSR
    | SVM_INTERCEPT_SHUTDOWN
    | SVM_INTERCEPT_VMRUN;
/// Physical interrupt intercepts, separate from the MISC2 VMRUN bit.
const INTR_MISC1_INTERCEPTS: u32 = SVM_INTERCEPT_INTR | SVM_INTERCEPT_NMI;


const SVM_EXIT_CPUID: u64 = 0x072;
const SVM_EXIT_HLT: u64 = 0x078;
const SVM_EXIT_IOIO: u64 = 0x07b;
const SVM_EXIT_MSR: u64 = 0x07c;
const SVM_EXIT_SHUTDOWN: u64 = 0x07f;
const SVM_EXIT_NPF: u64 = 0x400;
const SVM_EXIT_INVALID: u64 = u64::MAX;

const CR0_PE: u64 = 1 << 0;
const CR0_ET: u64 = 1 << 4;
const CR0_NE: u64 = 1 << 5;
const CR0_PG: u64 = 1 << 31;
// APM Vol.2 EFER layout: the remaining guest-writable bits the legality
// fold admits (long-mode segment limit + fast fxsave + TCE).
const EFER_LMSLE: u64 = 1 << 13;
const EFER_FFXSR: u64 = 1 << 14;
const EFER_TCE: u64 = 1 << 15;
/// The EFER bits a guest `WRMSR` may carry -- everything else is a
/// reserved-bit `#GP(0)` at instruction time (F-VXD-7).
const EFER_GUEST_WRITE_MASK: u64 =
    EFER_SCE | EFER_LME | EFER_LMA | EFER_NXE | EFER_SVME | EFER_LMSLE | EFER_FFXSR | EFER_TCE;
const CR4_MCE: u64 = 1 << 6;
const DR6_RESET: u64 = 0xffff_0ff0;
const DR7_RESET: u64 = 0x400;
const GUEST_RFLAGS_RESERVED: u64 = 1 << 1;
const DEFAULT_PAT: u64 = 0x0007_0406_0007_0406;
const SVM_V_INTR_MASKING: u32 = 1 << 24;

const NPT_PRESENT: u64 = 1 << 0;
const NPT_WRITE: u64 = 1 << 1;
const NPT_USER: u64 = 1 << 2;
const NPT_PWT: u64 = 1 << 3;
const NPT_PCD: u64 = 1 << 4;
const NPT_NX: u64 = 1 << 63;
const NPT_ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;
const NPT_PERM_READ: u64 = 1 << 0;
const NPT_PERM_WRITE: u64 = 1 << 1;
const NPT_PERM_EXEC: u64 = 1 << 2;
// A-32-1 (row 74): abstract leaf memory-type selector — NOT an NPT
// encoding bit. `NptPerms::uc()` sets it and `pte_bits` emits the real
// PWT|PCD leaf bits (the guest then rides `DEFAULT_PAT` index-3 = UC).
const NPT_PERM_MEM_UC: u64 = 1 << 3;
/// A-38-1: the PS (page-size) bit turns a PD or PDPT slot into a leaf
/// — a 2 MiB or 1 GiB guest-physical mapping.
const NPT_PS: u64 = 1 << 7;
/// Host-physical address field of a 2 MiB PD-PS leaf (bits 51:21).
const NPT_ADDR_MASK_2M: u64 = 0x000f_ffff_ffe0_0000;
/// Host-physical address field of a 1 GiB PDPTE-PS leaf (bits 51:30).
const NPT_ADDR_MASK_1G: u64 = 0x000f_ffff_c000_0000;
const MAX_NPT_TABLE_PAGES: usize = 192;

const IOPM_ORDER: usize = 2; // 16 KiB covers the 12 KiB SVM I/O permission map.
const MSRPM_ORDER: usize = 1; // 8 KiB SVM MSR permission map.

static BSP_SVM: Mutex<SvmHost> = Mutex::new(SvmHost::new());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvmError {
    UnsupportedCpu,
    MissingCapability(&'static str),
    SvmDisabledByBios,
    NonBootstrapCpu(usize),
    OutOfMemory(&'static str),
    BadAlignment(&'static str),
    BadBitmap(&'static str),
    MsrReadbackFailed(&'static str),
    VmcbOffsetOutOfRange(usize),
    Npt(NptError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NptError {
    OutOfMemory(&'static str),
    BadAlignment,
    BadMapping,
    AddressOverflow,
    TableTrackerFull,
}

impl From<NptError> for SvmError {
    fn from(value: NptError) -> Self {
        Self::Npt(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SvmRevision {
    pub raw: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SvmFeatureFlags {
    pub nested_paging: bool,
    pub nrips: bool,
    pub decode_assists: bool,
    pub flush_by_asid: bool,
    pub vmcb_clean: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct SvmCapabilities {
    pub svm: bool,
    pub revision: SvmRevision,
    pub asid_count: u32,
    pub features: SvmFeatureFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvmInitState {
    ProbeOnly,
    Enabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmCr {
    pub raw: u64,
    pub locked: bool,
    pub svmdis: bool,
}


#[derive(Debug, Clone, Copy)]
pub struct VmcbSegment {
    pub selector: u16,
    pub attrib: u16,
    pub limit: u32,
    pub base: u64,
}

#[repr(C)]
#[derive(Debug)]
pub struct SvmExitFrame {
    pub rax: u64,
    pub rbx: u64,
    pub rcx: u64,
    pub rdx: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbp: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r11: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
}

impl SvmExitFrame {
    /// `pub(crate)` for the Phase-29 Ring-3 `SYS_VCPU_RUN` arm (P29-R6):
    /// the per-vcpu exit frame persists across `svm_vmrun_stub` entries so
    /// guest GPR state accumulates honestly between runs.
    pub(crate) const fn zeroed() -> Self {
        Self {
            rax: 0,
            rbx: 0,
            rcx: 0,
            rdx: 0,
            rsi: 0,
            rdi: 0,
            rbp: 0,
            r8: 0,
            r9: 0,
            r10: 0,
            r11: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
        }
    }
}

struct SvmHost {
    state: SvmInitState,
    hsave: Option<SvmPage>,
}

impl SvmHost {
    const fn new() -> Self {
        Self {
            state: SvmInitState::ProbeOnly,
            hsave: None,
        }
    }

    fn ensure_hsave(&mut self) -> Result<&mut SvmPage, SvmError> {
        if self.hsave.is_none() {
            self.hsave = Some(SvmPage::new_zeroed("svm-hsave")?);
        }
        Ok(self.hsave.as_mut().expect("HSAVE was allocated"))
    }
}

#[derive(Debug)]
struct SvmPage {
    phys: PhysAddr,
    virt: u64,
    bytes: usize,
    order: usize,
}

impl Drop for SvmPage {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        if let Err(err) = pmm.free(self.phys, self.order) {
            crate::serial_println!(
                "[SVM] SvmPage drop: free of {:#x} refused ({:?}) — frame not reclaimed",
                self.phys.as_u64(),
                err
            );
        }
    }
}

impl SvmPage {
    fn new_zeroed(kind: &'static str) -> Result<Self, SvmError> {
        Self::new_zeroed_order(kind, 0)
    }

    fn new_zeroed_order(kind: &'static str, order: usize) -> Result<Self, SvmError> {
        let phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(order).ok_or(SvmError::OutOfMemory(kind))?
        };
        if !phys.is_aligned() {
            if let Err(err) = PMM.lock().free(phys, order) {
                crate::serial_println!(
                    "[SVM] alignment rollback free of {:#x} refused ({:?})",
                    phys.as_u64(),
                    err
                );
            }
            return Err(SvmError::BadAlignment(kind));
        }

        let virt = match phys.as_u64().checked_add(DIRECT_MAP_OFFSET) {
            Some(v) => v,
            None => {
                if let Err(err) = PMM.lock().free(phys, order) {
                    crate::serial_println!(
                        "[SVM] direct-map rollback free of {:#x} refused ({:?})",
                        phys.as_u64(),
                        err
                    );
                }
                return Err(SvmError::BadAlignment(kind));
            }
        };
        let bytes = (PAGE_SIZE as usize)
            .checked_shl(order as u32)
            .ok_or(SvmError::OutOfMemory(kind))?;
        // SAFETY: `virt as *mut u8` names the window/frame mapped or bounded above.
        unsafe {
            core::ptr::write_bytes(virt as *mut u8, 0, bytes);
        }
        Ok(Self {
            phys,
            virt,
            bytes,
            order,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NptPerms(u64);

impl NptPerms {
    const READ: Self = Self(NPT_PERM_READ);
    const WRITE: Self = Self(NPT_PERM_WRITE);
    const EXEC: Self = Self(NPT_PERM_EXEC);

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
    /// uncacheable. `pte_bits` then emits PWT|PCD (guest PAT index 3,
    /// `DEFAULT_PAT` UC).
    pub const fn uc(self) -> Self {
        self.union(Self(NPT_PERM_MEM_UC))
    }

    const fn pte_bits(self) -> u64 {
        let mut bits = NPT_USER;
        if (self.bits() & NPT_PERM_READ) == 0 {
            bits = 0;
        }
        if bits != 0 {
            bits |= NPT_PRESENT;
        }
        if (self.bits() & NPT_PERM_WRITE) != 0 {
            bits |= NPT_WRITE;
        }
        if (self.bits() & NPT_PERM_MEM_UC) != 0 {
            bits |= NPT_PWT | NPT_PCD;
        }
        if (self.bits() & NPT_PERM_EXEC) == 0 {
            bits |= NPT_NX;
        }
        bits
    }
}

#[derive(Debug)]
pub struct Npt {
    pml4: PhysAddr,
    table_pages: Vec<PhysAddr, MAX_NPT_TABLE_PAGES>,
}

impl Npt {
    pub fn new() -> Result<Self, NptError> {
        let pml4 = npt_alloc_zeroed_page("npt-pml4")?;
        let mut table_pages = Vec::new();
        if table_pages.push(pml4).is_err() {
            if let Err(err) = PMM.lock().free(pml4, 0) {
                crate::serial_println!(
                    "[SVM] tracker-full rollback free of {:#x} refused ({:?})",
                    pml4.as_u64(),
                    err
                );
            }
            return Err(NptError::TableTrackerFull);
        }
        crate::serial_println!("[SVM] NPT root allocated pa={:#x}", pml4.as_u64());
        Ok(Self { pml4, table_pages })
    }

    pub fn map_4k(&mut self, gpa: u64, hpa: PhysAddr, perms: NptPerms) -> Result<(), NptError> {
        self.map_4k_inner(gpa, hpa, perms, true)
    }

    /// Remove one 4 KiB guest-physical mapping. The intermediate table
    /// pages are retained for teardown (§9.2 `table_pages`).
    /// A-38-1: refuses on a PS leaf covering `gpa` — a 4 KiB unmap
    /// cannot split a large leaf (`unmap_leaf` removes it whole).
    ///
    /// F-VMX-01 (w25-vmx-ept): removal issues no local invalidation
    /// here -- the NPT equivalent of EPT's post-mutation INVEPT is the
    /// per-VMRUN `TLB_CONTROL = 0x3` guest-ASID flush the run arm
    /// programs on EVERY entry (`vmcb.set_tlb_control(0x3)` in vm.rs),
    /// which drops this guest's cached NPT-derived translations before
    /// its next run. VMX has no entry-time flush control, which is why
    /// the EPT path needs the explicit live-mutation INVEPT. Residual:
    /// a vCPU mid-run on a remote CPU holds its cache until that CPU's
    /// next exit+entry -- the documented in-flight window (the same
    /// shape as the EPT mask's remote-CPU refusal).
    pub fn unmap_4k(&mut self, gpa: u64) -> Result<(), NptError> {
        if (gpa & (PAGE_SIZE - 1)) != 0 {
            return Err(NptError::BadAlignment);
        }
        // F-VMM-1-1: only the low 48 bits reach the index derivation —
        // a gpa at/above the limit would unmap an aliased low-space leaf.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(NptError::AddressOverflow);
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4e = npt_table_mut(self.pml4)[pml4_i];
            if pml4e & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            let pdpte = npt_table_mut(PhysAddr::new(pml4e & NPT_ADDR_MASK))[pdpt_i];
            if pdpte & NPT_PRESENT == 0 || pdpte & NPT_PS != 0 {
                return Err(NptError::BadMapping);
            }
            let pde = npt_table_mut(PhysAddr::new(pdpte & NPT_ADDR_MASK))[pd_i];
            if pde & NPT_PRESENT == 0 || pde & NPT_PS != 0 {
                return Err(NptError::BadMapping);
            }
            let pt = PhysAddr::new(pde & NPT_ADDR_MASK);
            let pte = &mut npt_table_mut(pt)[pt_i];
            if *pte & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            *pte = 0;
        }
        Ok(())
    }

    /// A-38-1: install ONE leaf at `size_bits ∈ {12,21,30}` granularity
    /// — 12 plants a PT leaf, 21 a PD-PS (2 MiB) leaf, 30 a PDPTE-PS
    /// (1 GiB) leaf. Both `gpa` and `hpa` must carry the leaf's own
    /// alignment; a live slot at the leaf's level refuses rather than
    /// orphaning a table pointer or an existing leaf.
    pub fn map_leaf(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        size_bits: u8,
        perms: NptPerms,
    ) -> Result<(), NptError> {
        match size_bits {
            12 => self.map_4k(gpa, hpa, perms),
            21 | 30 => self.map_ps_leaf(gpa, hpa, size_bits, perms),
            _ => Err(NptError::BadAlignment),
        }
    }

    fn map_ps_leaf(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        size_bits: u8,
        perms: NptPerms,
    ) -> Result<(), NptError> {
        let leaf_len = 1u64 << size_bits;
        if (gpa & (leaf_len - 1)) != 0 || (hpa.as_u64() & (leaf_len - 1)) != 0 {
            return Err(NptError::BadAlignment);
        }
        // F-VMM-1-1: the leaf's whole gpa extent must stay below the
        // architectural guest-phys bound — its indices only name the
        // low 48 bits, so a higher leaf aliases the low space.
        if gpa
            .checked_add(leaf_len)
            .map_or(true, |end| end > crate::vm::GUEST_PHYS_LIMIT)
        {
            return Err(NptError::AddressOverflow);
        }
        let bits = perms.pte_bits();
        if bits & NPT_PRESENT == 0 {
            return Err(NptError::BadMapping);
        }
        let addr_mask = if size_bits == 30 {
            NPT_ADDR_MASK_1G
        } else {
            NPT_ADDR_MASK_2M
        };
        if hpa.as_u64() & !addr_mask != 0 {
            return Err(NptError::AddressOverflow);
        }

        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;

        let pdpt = self.ensure_table(self.pml4, pml4_i, "npt-pdpt")?;
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pdpt_table = npt_table_mut(pdpt);
            let pdpte = pdpt_table[pdpt_i];
            if size_bits == 30 {
                // A live PDPTE — table pointer or covering 1 GiB leaf
                // — already names the region; refuse rather than
                // orphan it.
                if pdpte & NPT_PRESENT != 0 {
                    return Err(NptError::BadMapping);
                }
                pdpt_table[pdpt_i] = hpa.as_u64() | bits | NPT_PS;
            } else {
                // 2 MiB leaf: a covering 1 GiB leaf must never be
                // walked as a PD table pointer.
                if pdpte & NPT_PRESENT != 0 && pdpte & NPT_PS != 0 {
                    return Err(NptError::BadMapping);
                }
                let pd = self.ensure_table(pdpt, pdpt_i, "npt-pd")?;
                let pd_table = npt_table_mut(pd);
                // A live PDE — PT pointer or 2 MiB leaf — covers the
                // region already.
                if pd_table[pd_i] & NPT_PRESENT != 0 {
                    return Err(NptError::BadMapping);
                }
                pd_table[pd_i] = hpa.as_u64() | bits | NPT_PS;
            }
        }
        crate::serial_println!(
            "[SVM] NPT map leaf gpa={:#x} hpa={:#x} size_bits={} perms={:#x}",
            gpa,
            hpa.as_u64(),
            size_bits,
            bits
        );
        Ok(())
    }

    /// A-38-1: remove the leaf covering `gpa` — a 4 KiB PTE, a 2 MiB
    /// PD-PS leaf, or a 1 GiB PDPTE-PS leaf. Removal is leaf-atomic:
    /// there is no "4 KiB of a 2 MiB leaf". The intermediate table
    /// pages are retained for teardown (§9.2 `table_pages`).
    ///
    /// F-VMX-01 (w25-vmx-ept): as on `unmap_4k`, invalidation rides
    /// the per-VMRUN `TLB_CONTROL = 0x3` guest-ASID flush programmed
    /// on every entry -- the NPT equivalent of the EPT path's
    /// post-mutation single-context INVEPT.
    pub fn unmap_leaf(&mut self, gpa: u64) -> Result<(), NptError> {
        if (gpa & (PAGE_SIZE - 1)) != 0 {
            return Err(NptError::BadAlignment);
        }
        // F-VMM-1-1: bound the gpa before index derivation — a gpa
        // at/above the limit aliases the low guest-physical space.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(NptError::AddressOverflow);
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4e = npt_table_mut(self.pml4)[pml4_i];
            if pml4e & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            let pdpt = PhysAddr::new(pml4e & NPT_ADDR_MASK);
            let pdpte = &mut npt_table_mut(pdpt)[pdpt_i];
            if *pdpte & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            if *pdpte & NPT_PS != 0 {
                *pdpte = 0;
                return Ok(());
            }
            let pd = PhysAddr::new(*pdpte & NPT_ADDR_MASK);
            let pde = &mut npt_table_mut(pd)[pd_i];
            if *pde & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            if *pde & NPT_PS != 0 {
                *pde = 0;
                return Ok(());
            }
            let pt = PhysAddr::new(*pde & NPT_ADDR_MASK);
            let pte = &mut npt_table_mut(pt)[pt_i];
            if *pte & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            *pte = 0;
        }
        Ok(())
    }

    pub fn map_range_4k(
        &mut self,
        gpa_start: u64,
        hpa_start: PhysAddr,
        len: u64,
        perms: NptPerms,
    ) -> Result<(), NptError> {
        if len == 0
            || (gpa_start & (PAGE_SIZE - 1)) != 0
            || (len & (PAGE_SIZE - 1)) != 0
            || !hpa_start.is_aligned()
        {
            return Err(NptError::BadAlignment);
        }
        // F-VMM-1-1: refuse the range whose (gpa + len) crosses the
        // guest-phys bound — per-page indices only name the low 48 bits.
        if gpa_start
            .checked_add(len)
            .map_or(true, |end| end > crate::vm::GUEST_PHYS_LIMIT)
        {
            return Err(NptError::AddressOverflow);
        }

        let mut offset = 0;
        while offset < len {
            let gpa = gpa_start
                .checked_add(offset)
                .ok_or(NptError::AddressOverflow)?;
            let hpa = PhysAddr::new(
                hpa_start
                    .as_u64()
                    .checked_add(offset)
                    .ok_or(NptError::AddressOverflow)?,
            );
            self.map_4k_inner(gpa, hpa, perms, false)?;
            offset = offset
                .checked_add(PAGE_SIZE)
                .ok_or(NptError::AddressOverflow)?;
        }
        crate::serial_println!(
            "[SVM] NPT map range gpa={:#x} hpa={:#x} len={:#x} perms={:#x}",
            gpa_start,
            hpa_start.as_u64(),
            len,
            perms.pte_bits()
        );
        Ok(())
    }

    fn map_4k_inner(
        &mut self,
        gpa: u64,
        hpa: PhysAddr,
        perms: NptPerms,
        log_mapping: bool,
    ) -> Result<(), NptError> {
        if (gpa & (PAGE_SIZE - 1)) != 0 || !hpa.is_aligned() {
            return Err(NptError::BadAlignment);
        }
        // F-VMM-1-1 belt at the walk: the indices below take only the
        // low 48 bits — a gpa at/above the limit would alias a live
        // low-space leaf.
        if gpa >= crate::vm::GUEST_PHYS_LIMIT {
            return Err(NptError::AddressOverflow);
        }
        let bits = perms.pte_bits();
        if bits & NPT_PRESENT == 0 {
            return Err(NptError::BadMapping);
        }
        if hpa.as_u64() & !NPT_ADDR_MASK != 0 {
            return Err(NptError::AddressOverflow);
        }

        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        let pdpt = self.ensure_table(self.pml4, pml4_i, "npt-pdpt")?;
        let pd = self.ensure_table(pdpt, pdpt_i, "npt-pd")?;
        let pt = self.ensure_table(pd, pd_i, "npt-pt")?;
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pt_table = npt_table_mut(pt);
            let pte = &mut pt_table[pt_i];
            // F-VMM-1-1 (A-VMM-1-5): a live leaf at this slot refuses —
            // the unconditional write it replaces could overwrite a
            // present PTE (the aliased-write arm the gpa bound guards).
            if *pte & NPT_PRESENT != 0 {
                return Err(NptError::BadMapping);
            }
            *pte = hpa.as_u64() | bits;
        }
        if log_mapping {
            crate::serial_println!(
                "[SVM] NPT map gpa={:#x} hpa={:#x} perms={:#x}",
                gpa,
                hpa.as_u64(),
                bits
            );
        }
        Ok(())
    }

    /// Translate a guest-physical address — walks leaves at every
    /// level: a 1 GiB PDPTE-PS or 2 MiB PD-PS leaf terminates the walk
    /// early (A-38-1).
    pub fn translate(&self, gpa: u64) -> Option<PhysAddr> {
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
            let pml4e = npt_table_mut(self.pml4)[pml4_i];
            if pml4e & NPT_PRESENT == 0 {
                return None;
            }
            let pdpte = npt_table_mut(PhysAddr::new(pml4e & NPT_ADDR_MASK))[pdpt_i];
            if pdpte & NPT_PRESENT == 0 {
                return None;
            }
            if pdpte & NPT_PS != 0 {
                return Some(PhysAddr::new(
                    (pdpte & NPT_ADDR_MASK_1G) + (gpa & ((1u64 << 30) - 1)),
                ));
            }
            let pde = npt_table_mut(PhysAddr::new(pdpte & NPT_ADDR_MASK))[pd_i];
            if pde & NPT_PRESENT == 0 {
                return None;
            }
            if pde & NPT_PS != 0 {
                return Some(PhysAddr::new(
                    (pde & NPT_ADDR_MASK_2M) + (gpa & ((1u64 << 21) - 1)),
                ));
            }
            let pte = npt_table_mut(PhysAddr::new(pde & NPT_ADDR_MASK))[pt_i];
            if pte & NPT_PRESENT == 0 {
                return None;
            }
            Some(PhysAddr::new((pte & NPT_ADDR_MASK) + (gpa & 0xfff)))
        }
    }

    pub fn ncr3(&self) -> u64 {
        self.pml4.as_u64()
    }

    fn ensure_table(
        &mut self,
        parent: PhysAddr,
        index: usize,
        kind: &'static str,
    ) -> Result<PhysAddr, NptError> {
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let parent_table = npt_table_mut(parent);
            let entry = parent_table[index];
            if entry & NPT_PRESENT != 0 {
                // F-VMM-1-1: a PS leaf is a leaf, never a table pointer
                // — descending into it would treat its backing hpa as
                // a page table (attacker-influenced phys driving a
                // kernel PTE write).
                if entry & NPT_PS != 0 {
                    return Err(NptError::BadMapping);
                }
                return Ok(PhysAddr::new(entry & NPT_ADDR_MASK));
            }
            let child = npt_alloc_zeroed_page(kind)?;
            if self.table_pages.push(child).is_err() {
                if let Err(err) = PMM.lock().free(child, 0) {
                    crate::serial_println!(
                        "[SVM] tracker-full rollback free of {:#x} refused ({:?})",
                        child.as_u64(),
                        err
                    );
                }
                return Err(NptError::TableTrackerFull);
            }
            parent_table[index] = child.as_u64() | NPT_PRESENT | NPT_WRITE | NPT_USER;
            Ok(child)
        }
    }
}

impl Drop for Npt {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        for page in self.table_pages.iter().rev() {
            if let Err(err) = pmm.free(*page, 0) {
                crate::serial_println!(
                    "[SVM] Npt drop: free of {:#x} refused ({:?}) — frame not reclaimed",
                    page.as_u64(),
                    err
                );
            }
        }
    }
}

fn npt_alloc_zeroed_page(kind: &'static str) -> Result<PhysAddr, NptError> {
    let phys = {
        let mut pmm = PMM.lock();
        pmm.allocate(0).ok_or(NptError::OutOfMemory(kind))?
    };
    if !phys.is_aligned() {
        if let Err(err) = PMM.lock().free(phys, 0) {
            crate::serial_println!(
                "[SVM] alignment rollback free of {:#x} refused ({:?})",
                phys.as_u64(),
                err
            );
        }
        return Err(NptError::BadAlignment);
    }
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or(NptError::BadAlignment)?;
    // SAFETY: `virt as *mut u8` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write_bytes(
            virt as *mut u8,
            0,
            PAGE_SIZE as usize,
        );
    }
    Ok(phys)
}

/// Map a nested-page-table page through the kernel's direct physical
/// map.
///
/// SAFETY: `phys` must name a page-aligned, PMM-owned NPT frame that
/// stays live in the direct map for the whole `&'static mut` borrow —
/// every caller reaches one via `self.pml4`, `ensure_table` (freshly
/// PMM-allocated and `table_pages`-retained), or an entry's
/// `NPT_ADDR_MASK` payload of a table THIS walk validated. Holding the
/// borrow across any call that could free or repurpose the frame is
/// unsound; the checked add refuses a `phys` that would wrap the
/// offset. (F-VMM-1-1 arm 2's attacker-influenced phys lands here only
/// past the walk's own checks.)
unsafe fn npt_table_mut(phys: PhysAddr) -> &'static mut [u64; 512] {
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .expect("npt_table_mut: phys + DIRECT_MAP_OFFSET overflow");
    // SAFETY: `phys` names a PMM-owned, direct-mapped NPT table frame per the walk contract above; `virt` checked non-wrapping.
    unsafe { &mut *(virt as *mut [u64; 512]) }
}

#[derive(Debug)]
pub struct VmcbPage {
    page: SvmPage,
}

impl VmcbPage {
    /// Allocate a zeroed VMCB page — `pub(crate)` for the R0.5 `Vcpu`
    /// provisioning path (`crate::vm::provision_vcpu_state`, Phase 14).
    pub(crate) fn new_zeroed() -> Result<Self, SvmError> {
        let vmcb = Self {
            page: SvmPage::new_zeroed("svm-vmcb")?,
        };
        crate::serial_println!("[SVM] VMCB allocated pa={:#x}", vmcb.phys());
        crate::serial_println!("[SVM] VMCB zeroed");
        Ok(vmcb)
    }

    pub const fn phys(&self) -> u64 {
        self.page.phys.as_u64()
    }

    pub const fn virt(&self) -> u64 {
        self.page.virt
    }

    pub fn zero(&mut self) {
        // SAFETY: `self.virt() as *mut u8` names the window/frame mapped or bounded above.
        unsafe {
            core::ptr::write_bytes(self.virt() as *mut u8, 0, PAGE_SIZE as usize);
        }
    }

    pub fn write_u8(&mut self, offset: usize, value: u8) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u8>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *mut u8` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_unaligned(ptr as *mut u8, value) };
        Ok(())
    }

    pub fn write_u16(&mut self, offset: usize, value: u16) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u16>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *mut u16` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_unaligned(ptr as *mut u16, value) };
        Ok(())
    }

    pub fn write_u32(&mut self, offset: usize, value: u32) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u32>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *mut u32` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_unaligned(ptr as *mut u32, value) };
        Ok(())
    }

    pub fn write_u64(&mut self, offset: usize, value: u64) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u64>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *mut u64` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_unaligned(ptr as *mut u64, value) };
        Ok(())
    }

    pub fn read_u8(&self, offset: usize) -> Result<u8, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u8>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *const u8` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u8) })
    }

    pub fn read_u16(&self, offset: usize) -> Result<u16, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u16>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *const u16` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u16) })
    }

    pub fn read_u32(&self, offset: usize) -> Result<u32, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u32>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *const u32` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u32) })
    }

    pub fn read_u64(&self, offset: usize) -> Result<u64, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u64>())?;
        let ptr = self.field_ptr(offset)?;
        // SAFETY: `ptr as *const u64` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u64) })
    }

    fn field_ptr(&self, offset: usize) -> Result<u64, SvmError> {
        self.virt()
            .checked_add(offset as u64)
            .ok_or(SvmError::VmcbOffsetOutOfRange(offset))
    }

    pub fn set_intercepts_basic(&mut self) -> Result<(), SvmError> {
        // The CR/DR/exception words are whole-domain sets — every bit
        // belongs to this setter, so writing 0 is the intent.
        self.write_u16(VMCB_CONTROL_INTERCEPT_CR_READ, 0)?;
        self.write_u16(VMCB_CONTROL_INTERCEPT_CR_WRITE, 0)?;
        self.write_u16(VMCB_CONTROL_INTERCEPT_DR_READ, 0)?;
        self.write_u16(VMCB_CONTROL_INTERCEPT_DR_WRITE, 0)?;
        self.write_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS, 0)?;
        // F-VMM-1-8: read-modify-write the sparse MISC1 word — the
        // basic set owns exactly `BASIC_MISC1_INTERCEPTS`; bits outside
        // it a door may arm (today none — the IOPM/MSRPM doors program
        // the bitmap pages) must survive the per-entry rewrite rather
        // than being silently cleared.
        let misc1 = self.read_u64(VMCB_CONTROL_INTERCEPT_MISC1)?;
        self.write_u64(
            VMCB_CONTROL_INTERCEPT_MISC1,
            (misc1 & !BASIC_MISC1_INTERCEPTS) | BASIC_MISC1_INTERCEPTS,
        )
    }

    pub fn set_asid(&mut self, asid: u32) -> Result<(), SvmError> {
        self.write_u32(VMCB_CONTROL_ASID, asid)
    }

    pub fn set_iopm_base(&mut self, phys: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_CONTROL_IOPM_BASE_PA, phys)
    }

    pub fn set_msrpm_base(&mut self, phys: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_CONTROL_MSRPM_BASE_PA, phys)
    }

    pub fn set_tlb_control(&mut self, value: u8) -> Result<(), SvmError> {
        self.write_u8(VMCB_CONTROL_TLB_CONTROL, value)
    }

    pub fn set_int_control(&mut self, value: u32) -> Result<(), SvmError> {
        self.write_u32(VMCB_CONTROL_INT_CTL, value)
    }

    /// Read `INT_CTL` back -- V_IRQ (bit 8) still armed is the inject
    /// door's occupied slot (F-W16NB-REV-1).
    pub fn read_int_control(&self) -> Result<u32, SvmError> {
        self.read_u32(VMCB_CONTROL_INT_CTL)
    }

    /// `int_vector` at VMCB control offset `0x64` (R0.5 §2.4).
    pub fn set_int_vector(&mut self, vector: u32) -> Result<(), SvmError> {
        self.write_u32(0x64, vector)
    }

    /// Read `int_vector` back — the delivered virtual vector reported
    /// for a `VINTR` exit.
    pub fn read_int_vector(&self) -> Result<u32, SvmError> {
        self.read_u32(0x64)
    }

    pub(crate) fn reset_init_delivery(&mut self) -> Result<(), SvmError> {
        let control = self.read_int_control()?;
        self.set_int_control(control & !(1 << 8))?;
        self.set_int_vector(0)?;
            self.write_u64(0x68, 0)?;
            self.write_u64(0xa8, 0)
    }

    /// Phase 29 (DQ-29-8): arm the MISC1 INTR/NMI intercepts so a host
    /// tick during `VMRUN` produces `EXIT_INTR`/`EXIT_NMI` rather than
    /// being silently merged into the next unrelated exit. Kept out of
    /// `set_intercepts_basic` so the basic set stays narrow.
    pub(crate) fn set_intr_intercepts(&mut self) -> Result<(), SvmError> {
        // F-VMM-1-8: read-modify-write — only INTR/NMI are owned here;
        // Preserve every other MISC1 bit and the entire MISC2 word.
        let misc1 = self.read_u32(VMCB_CONTROL_INTERCEPT_MISC1)?;
        self.write_u32(
            VMCB_CONTROL_INTERCEPT_MISC1,
            (misc1 & !INTR_MISC1_INTERCEPTS) | INTR_MISC1_INTERCEPTS,
        )
    }

    /// §9.4 `Vcpu::pause` — arm or disarm the HLT intercept.
    pub(crate) fn set_hlt_intercept(&mut self, enable: bool) -> Result<(), SvmError> {
        let mut misc1 = self.read_u64(VMCB_CONTROL_INTERCEPT_MISC1)?;
        if enable {
            misc1 |= SVM_INTERCEPT_HLT;
        } else {
            misc1 &= !SVM_INTERCEPT_HLT;
        }
        self.write_u64(VMCB_CONTROL_INTERCEPT_MISC1, misc1)
    }

    pub fn set_nested_paging(&mut self, enabled: bool, ncr3: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_CONTROL_NP_ENABLE, enabled as u64)?;
        self.write_u64(VMCB_CONTROL_N_CR3, ncr3)
    }

    pub fn set_guest_cr0(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_CR0, value)
    }

    pub fn set_guest_cr3(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_CR3, value)
    }

    pub fn set_guest_cr4(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_CR4, value)
    }

    pub fn set_guest_dr6(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_DR6, value)
    }

    pub fn set_guest_dr7(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_DR7, value)
    }

    pub fn set_guest_cpl(&mut self, value: u8) -> Result<(), SvmError> {
        self.write_u8(VMCB_SAVE_CPL, value)
    }

    pub fn set_guest_efer(&mut self, value: u64) -> Result<(), SvmError> {
        // APM 15.5.1 requires guest SVME for a valid VMRUN image.
        self.write_u64(VMCB_SAVE_EFER, value | EFER_SVME)
    }

    /// w25-fix-vmexit-dispatch (F-VXD-7): legality of a guest `WRMSR`
    /// to EFER -- the SVM twin of the VMX arm's `efer_wrmsr_illegal`.
    /// A reserved-bit operand or an `LME` change under `CR0.PG` faults
    /// `#GP(0)`: the write does not retire (the run arm skips the NRIP
    /// fold) and the exit reports the exception the instruction
    /// architecturally raises. Fails closed: a VMCB read error cannot
    /// prove the write legal, so the caller's `unwrap_or(true)` refuses.
    pub fn efer_wrmsr_illegal(&self, value: u64) -> Result<bool, SvmError> {
        if value & !EFER_GUEST_WRITE_MASK != 0 {
            return Ok(true);
        }
        let cr0 = self.read_u64(VMCB_SAVE_CR0)?;
        let efer = self.read_u64(VMCB_SAVE_EFER)?;
        Ok(cr0 & CR0_PG != 0 && (efer ^ value) & EFER_LME != 0)
    }

    pub fn set_guest_rip(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_RIP, value)
    }

    pub fn set_guest_rsp(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_RSP, value)
    }

    pub fn set_guest_rflags(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_RFLAGS, value)
    }

    pub fn set_guest_rax(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_RAX, value)
    }

    /// Guest `RAX` from the save area — the value the #VMEXIT actually
    /// captured (the `SvmExitFrame`'s `rax` slot holds the host's
    /// VMSAVE'd value instead).
    pub fn read_guest_rax(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_SAVE_RAX)
    }

    /// Guest `RSP` from the save area (A-29-1 `SYS_VCPU_REGS` — RSP is
    /// VMCB-held; the `SvmExitFrame` carries only the other 15 GPRs).
    pub fn read_guest_rsp(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_SAVE_RSP)
    }

    /// Guest `RFLAGS` from the save area (A-29-1 `SYS_VCPU_REGS`).
    pub fn read_guest_rflags(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_SAVE_RFLAGS)
    }

    /// TSC offset at control `0x50` (Phase 29: pinned to 0 so guest time
    /// reads are unscaled — an honest absence of a TSC model).
    pub fn set_tsc_offset(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_CONTROL_TSC_OFFSET, value)
    }

    /// VMCB clean-bits mask (0 = every field rewritten each entry —
    /// conservative while the Ring-3 arm is young).
    pub fn set_clean_bits(&mut self, value: u32) -> Result<(), SvmError> {
        self.write_u32(VMCB_CONTROL_CLEAN_BITS, value)
    }

    /// Cold-boot state for a Ring-3-run vCPU (P29-R5/R6): real mode, all
    /// segments based at 0, `RIP=0` so the first guest fetch is `GPA 0`
    /// of the guest NPT — the bare-payload convention. Called once at
    /// vcpu-create (`provision_vcpu_state`, DQ-30-1(b)); `SYS_VCPU_RUN`
    /// never touches guest state, so `SYS_VCPU_REGS` door writes and
    /// accumulated guest state survive every entry.
    pub fn set_guest_boot_real_mode(&mut self) -> Result<(), SvmError> {
        self.set_guest_segments_real_mode()?;
        self.set_guest_cr0(CR0_ET | CR0_NE)?; // PE=0: real mode
        self.set_guest_cr3(0)?;
        self.set_guest_cr4(CR4_MCE)?;
        self.set_guest_dr6(DR6_RESET)?;
        self.set_guest_dr7(DR7_RESET)?;
        self.set_guest_cpl(0)?;
        // APM Vol 2 §15.5.1: VMRUN's guest-state consistency check
        // requires `EFER.SVME = 1` — every guest-state path in this
        // file keeps it armed; a VMCB with it clear exits
        // `VMEXIT_INVALID` before the first guest instruction.
        self.set_guest_efer(EFER_SVME)?;
        self.set_guest_rip(0)?;
        self.set_guest_rsp(0)?;
        self.set_guest_rflags(GUEST_RFLAGS_RESERVED)?;
        self.set_guest_rax(0)?;
        self.set_guest_cr2(0)?;
        self.set_guest_pat(DEFAULT_PAT)
    }

    pub fn set_guest_cr2(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_CR2, value)
    }

    pub fn set_guest_pat(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_G_PAT, value)
    }



    pub fn set_guest_segments_real_mode(&mut self) -> Result<(), SvmError> {
        let code = VmcbSegment {
            selector: 0,
            attrib: 0x009b,
            limit: 0xffff,
            base: 0,
        };
        let data = VmcbSegment {
            selector: 0,
            attrib: 0x0093,
            limit: 0xffff,
            base: 0,
        };
        let gdtr = VmcbSegment {
            selector: 0,
            attrib: 0,
            limit: 0xffff,
            base: 0,
        };
        let idtr = VmcbSegment {
            selector: 0,
            attrib: 0,
            limit: 0xffff,
            base: 0,
        };
        let ldtr = VmcbSegment {
            selector: 0,
            attrib: 0x0082,
            limit: 0xffff,
            base: 0,
        };
        let tss = VmcbSegment {
            selector: 0,
            attrib: 0x0083,
            limit: 0xffff,
            base: 0,
        };

        self.write_segment(VMCB_SAVE_ES, data)?;
        self.write_segment(VMCB_SAVE_CS, code)?;
        self.write_segment(VMCB_SAVE_SS, data)?;
        self.write_segment(VMCB_SAVE_DS, data)?;
        self.write_segment(VMCB_SAVE_FS, data)?;
        self.write_segment(VMCB_SAVE_GS, data)?;
        self.write_segment(VMCB_SAVE_GDTR, gdtr)?;
        self.write_segment(VMCB_SAVE_LDTR, ldtr)?;
        self.write_segment(VMCB_SAVE_IDTR, idtr)?;
        self.write_segment(VMCB_SAVE_TR, tss)
    }

    pub fn read_exitcode(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_CONTROL_EXITCODE)
    }

    pub fn read_exitinfo1(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_CONTROL_EXITINFO1)
    }

    pub fn read_exitinfo2(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_CONTROL_EXITINFO2)
    }

    pub fn read_exitintinfo(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_CONTROL_EXITINTINFO)
    }

    pub fn read_rip(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_SAVE_RIP)
    }

    pub fn read_nrip(&self) -> Result<u64, SvmError> {
        self.read_u64(VMCB_CONTROL_NRIP)
    }


    fn write_segment(&mut self, offset: usize, segment: VmcbSegment) -> Result<(), SvmError> {
        self.write_u16(offset, segment.selector)?;
        self.write_u16(offset + 0x2, segment.attrib)?;
        self.write_u32(offset + 0x4, segment.limit)?;
        self.write_u64(offset + 0x8, segment.base)
    }

    /// fix-w25-vmx-worldswitch (F-VWS-6): the SDM INIT architectural
    /// state -- the real-mode baseline plus the INIT deltas: CS at
    /// the reset vector (sel=0xf000, base=0xffff0000, RIP=0xfff0),
    /// CR0=0x60000010 (CD|NW|ET), CR4=0, EFER=SVME-only (`vmrun`
    /// requires the bit even though INIT proper clears EFER),
    /// RFLAGS=0x2, PAT default. A real SIPI's vector<<12 landing is
    /// not expressible in the door ABI -- the parked image is the
    /// INIT-delivery posture.
    pub fn set_guest_init_state(&mut self) -> Result<(), SvmError> {
        self.set_guest_boot_real_mode()?;
        self.set_guest_cr0(0x6000_0010)?;
        self.set_guest_cr4(0)?;
        self.set_guest_cr3(0)?;
        self.set_guest_efer(EFER_SVME)?;
        self.set_guest_dr6(DR6_RESET)?;
        self.set_guest_dr7(DR7_RESET)?;
        self.set_guest_rflags(0x2)?;
        self.set_guest_rip(0xfff0)?;
        self.set_guest_rsp(0)?;
        self.set_guest_rax(0)?;
        self.set_guest_cpl(0)?;
        self.write_segment(
            VMCB_SAVE_CS,
            VmcbSegment {
                selector: 0xf000,
                attrib: 0x009b,
                limit: 0xffff,
                base: 0xffff_0000,
            },
        )?;
        Ok(())
    }

    fn check_offset(&self, offset: usize, len: usize) -> Result<(), SvmError> {
        if offset
            .checked_add(len)
            .filter(|end| *end <= PAGE_SIZE as usize)
            .is_none()
        {
            return Err(SvmError::VmcbOffsetOutOfRange(offset));
        }
        Ok(())
    }

    /// A-30-1 (row 72): one `SYS_VCPU_SREGS` door read against the VMCB
    /// save area — the VMCB IS the guest state, so the door needs no
    /// staged image. `idx` is `sreg_id − VCPU_REG_END` (the
    /// `VcpuSreg::ALL` order): segment selector/base/limit/AR blocks,
    /// GDTR/IDTR base+limit, then CR0/CR3/CR4/EFER. ARs surface in the
    /// door's VMCS access-rights domain via `attrib_to_ar` (bit16
    /// unusable has no VMCB twin — it never surfaces).
    pub(crate) fn sreg_read(&self, idx: usize) -> Result<u64, SvmError> {
        match idx {
            0..=7 => Ok(self.read_u16(SREG_SEG_BLOCKS[idx])? as u64),
            8..=15 => self.read_u64(SREG_SEG_BLOCKS[idx - 8] + 8),
            16..=23 => Ok(self.read_u32(SREG_SEG_BLOCKS[idx - 16] + 4)? as u64),
            24..=31 => Ok(attrib_to_ar(
                self.read_u16(SREG_SEG_BLOCKS[idx - 24] + 2)?,
            )),
            32..=35 => {
                let block = SREG_SEG_BLOCKS[8 + (idx - 32) / 2];
                if idx % 2 == 0 {
                    self.read_u64(block + 8)
                } else {
                    Ok(self.read_u32(block + 4)? as u64)
                }
            }
            36..=39 => self.read_u64(SREG_CR_FIELDS[idx - 36]),
            _ => Err(SvmError::VmcbOffsetOutOfRange(idx)),
        }
    }

    /// The write twin of `sreg_read` — `ar_to_attrib` drops bit16
    /// (unusable) into the 16-bit VMCB `attrib` packing.
    pub(crate) fn sreg_write(&mut self, idx: usize, value: u64) -> Result<(), SvmError> {
        match idx {
            0..=7 => self.write_u16(SREG_SEG_BLOCKS[idx], value as u16),
            8..=15 => self.write_u64(SREG_SEG_BLOCKS[idx - 8] + 8, value),
            16..=23 => self.write_u32(SREG_SEG_BLOCKS[idx - 16] + 4, value as u32),
            24..=31 => self.write_u16(SREG_SEG_BLOCKS[idx - 24] + 2, ar_to_attrib(value)),
            32..=35 => {
                let block = SREG_SEG_BLOCKS[8 + (idx - 32) / 2];
                if idx % 2 == 0 {
                    self.write_u64(block + 8, value)
                } else {
                    self.write_u32(block + 4, value as u32)
                }
            }
            39 => self.set_guest_efer(value),
            36..=38 => self.write_u64(SREG_CR_FIELDS[idx - 36], value),
            _ => Err(SvmError::VmcbOffsetOutOfRange(idx)),
        }
    }
}

/// A-30-1 (row 72): image index → `VMCB_SAVE_*` block offset in the
/// door's per-segment order (ES,CS,SS,DS,FS,GS,LDTR,TR), plus
/// GDTR/IDTR at slots 8/9 — the base+limit door fields land on their
/// shared block layout (their selector/attrib slots carry no door
/// fields).
const SREG_SEG_BLOCKS: [usize; 10] = [
    VMCB_SAVE_ES,
    VMCB_SAVE_CS,
    VMCB_SAVE_SS,
    VMCB_SAVE_DS,
    VMCB_SAVE_FS,
    VMCB_SAVE_GS,
    VMCB_SAVE_LDTR,
    VMCB_SAVE_TR,
    VMCB_SAVE_GDTR,
    VMCB_SAVE_IDTR,
];

/// A-30-1 (row 72): image index 36..39 → control-register offset in
/// `VCPU_SREG_*` order (CR0, CR3, CR4, EFER).
const SREG_CR_FIELDS: [usize; 4] =
    [VMCB_SAVE_CR0, VMCB_SAVE_CR3, VMCB_SAVE_CR4, VMCB_SAVE_EFER];

/// The door's access-rights word → VMCB `attrib` packing:
/// `(ar & 0xff) | ((ar >> 4) & 0xf00)` — the AVL/L/D-B/G nibble
/// shifts down from bits 12..15 to 8..11; bit16 (unusable) drops.
fn ar_to_attrib(ar: u64) -> u16 {
    ((ar & 0xff) | ((ar >> 4) & 0xf00)) as u16
}

/// VMCB `attrib` → the door's access-rights word — the inverse of
/// `ar_to_attrib` (bit16 never surfaces; an unusable-marked field
/// reads 0 on AMD hardware since attrib 0 carries nothing).
fn attrib_to_ar(attrib: u16) -> u64 {
    (attrib as u64 & 0xff) | ((attrib as u64 & 0xf00) << 4)
}

pub fn init_bsp_probe() -> Result<SvmCapabilities, SvmError> {
    if detect_cpu_vendor() != CpuVendor::Amd {
        crate::serial_println!("[SVM] CPU vendor is not AuthenticAMD");
        return Err(SvmError::UnsupportedCpu);
    }

    let svm = detect_svm_support_probe_only();
    crate::serial_println!(
        "[SVM] CPUID SVM: {}",
        if svm { "supported" } else { "unsupported" }
    );
    if !svm {
        return Err(SvmError::MissingCapability("svm"));
    }
    if max_extended_leaf() < 0x8000_000a {
        return Err(SvmError::MissingCapability("svm capability leaf"));
    }

    let svm_leaf = core::arch::x86_64::__cpuid(0x8000_000a);
    let revision = SvmRevision {
        raw: svm_leaf.eax & 0xff,
    };
    let asid_count = svm_leaf.ebx;
    let features_raw = svm_leaf.edx;
    let features = SvmFeatureFlags {
        nested_paging: (features_raw & SVM_FEATURE_NP) != 0,
        nrips: (features_raw & SVM_FEATURE_NRIP) != 0,
        decode_assists: (features_raw & SVM_FEATURE_DECODE_ASSIST) != 0,
        flush_by_asid: (features_raw & SVM_FEATURE_FLUSH_BY_ASID) != 0,
        vmcb_clean: (features_raw & SVM_FEATURE_VMCB_CLEAN) != 0,
    };

    if revision.raw == 0 {
        return Err(SvmError::MissingCapability("svm revision"));
    }
    if asid_count == 0 {
        return Err(SvmError::MissingCapability("svm asid"));
    }

    crate::serial_println!(
        "[SVM] CPUID 0x8000000A: eax={:#x} ebx={:#x} ecx={:#x} edx={:#x}",
        svm_leaf.eax,
        svm_leaf.ebx,
        svm_leaf.ecx,
        svm_leaf.edx
    );
    crate::serial_println!(
        "[SVM] CPUID 0x8000000A decoded: revision={:#x} asid_count={} np={} nrips={} decode_assist={}",
        revision.raw,
        asid_count,
        features.nested_paging,
        features.nrips,
        features.decode_assists
    );
    crate::serial_println!("[SVM] revision={:#x}", revision.raw);
    crate::serial_println!("[SVM] asids={}", asid_count);
    crate::serial_println!("[SVM] feature np={}", features.nested_paging);
    crate::serial_println!("[SVM] feature nrips={}", features.nrips);
    crate::serial_println!("[SVM] feature decode_assist={}", features.decode_assists);
    crate::serial_println!("[SVM] feature flush_by_asid={}", features.flush_by_asid);
    crate::serial_println!("[SVM] feature vmcb_clean={}", features.vmcb_clean);

    Ok(SvmCapabilities {
        svm,
        revision,
        asid_count,
        features,
    })
}

pub fn validate_vm_cr() -> Result<VmCr, SvmError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let raw = unsafe { read_msr(MSR_VM_CR) };
    let vm_cr = VmCr {
        raw,
        locked: (raw & VM_CR_SVM_LOCK) != 0,
        svmdis: (raw & VM_CR_SVMDIS) != 0,
    };

    crate::serial_println!("[SVM] VM_CR={:#x}", vm_cr.raw);
    crate::serial_println!("[SVM] VM_CR lock={}", vm_cr.locked);
    crate::serial_println!("[SVM] VM_CR svmdis={}", vm_cr.svmdis);

    if vm_cr.svmdis {
        crate::serial_println!("[SVM] disabled by firmware");
        return Err(SvmError::SvmDisabledByBios);
    }

    Ok(vm_cr)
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
        asm!("mov {}, cr0", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

// SAFETY: contract -- privileged control-register op in ring-0 context.
unsafe fn read_cr3() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr3", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

// SAFETY: contract -- privileged control-register op in ring-0 context.
unsafe fn read_cr4() -> u64 {
    let value: u64;
    // SAFETY: `mov {}, cr4` -- privileged op; operands/options declare the effects.
    unsafe {
        asm!("mov {}, cr4", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

fn enable_svme() -> Result<(u64, u64), SvmError> {
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let before = unsafe { read_msr(IA32_EFER) };
    crate::serial_println!("[SVM] EFER before={:#x}", before);
    if (before & EFER_SVME) == 0 {
        crate::serial_println!("[SVM] enabling EFER.SVME");
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        unsafe { write_msr(IA32_EFER, before | EFER_SVME) };
    } else {
        crate::serial_println!("[SVM] EFER.SVME already enabled");
    }
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let after = unsafe { read_msr(IA32_EFER) };
    if (after & EFER_SVME) == 0 {
        return Err(SvmError::MsrReadbackFailed("EFER.SVME"));
    }
    crate::serial_println!("[SVM] EFER.SVME enabled");
    Ok((before, after))
}

fn write_vm_hsave_pa(phys: u64) -> Result<u64, SvmError> {
    if (phys & (PAGE_SIZE - 1)) != 0 {
        return Err(SvmError::BadAlignment("svm-hsave"));
    }
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    unsafe { write_msr(MSR_VM_HSAVE_PA, phys) };
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let readback = unsafe { read_msr(MSR_VM_HSAVE_PA) };
    if readback != phys {
        return Err(SvmError::MsrReadbackFailed("VM_HSAVE_PA"));
    }
    crate::serial_println!("[SVM] VM_HSAVE_PA written");
    Ok(readback)
}

/// Execute VMRUN and snapshot guest GPRs after #VMEXIT.
///
/// AMD SVM takes the physical VMCB address in RAX. RAX itself is loaded from the
/// VMCB guest state on entry, while the other general registers are caller
/// supplied. VMLOAD/VMSAVE cover the SVM state that VMRUN does not switch
/// automatically; the host save page is the same page programmed into
/// VM_HSAVE_PA during explicit SVM init.
///
/// `pub(crate)` for the Phase-29 Ring-3 `SYS_VCPU_RUN` arm (P29-R6): the
/// R0.5 `Vcpu` path reuses exactly this entry — one vmrun implementation,
/// no second path.
// SAFETY: contract -- asm entry point; VMCB/frame state per the vmrun call convention.
pub(crate) unsafe fn svm_vmrun_stub(
    vmcb_pa: u64,
    host_save_pa: u64,
    frame: *mut SvmExitFrame,
) -> u64 {
    let status: u64;
    // INVARIANT: the manual slot arithmetic below reads the 9-push block
    // as [rsp]=rdx(host_save_pa), [rsp+8]=rsi(frame), [rsp+16]=rdi(vmcb_pa)
    // — VMSAVE host from [rsp], VMLOAD/VMRUN/VMSAVE guest with [rsp+16],
    // VMLOAD host from [rsp] again after the exit. Keep the push order and
    // the post-exit `push rdi` rebase in sync with these offsets.
    // SAFETY: privileged asm sequence; operands/options declare the effects.
    unsafe {
        asm!(
            // F-ARCH-1-9 (a-arch-corr): CLGI (0x0f 0x01 0xdd) — clear the
            // Global Interrupt Flag FIRST so the whole host-VMSAVE /
            // guest-VMLOAD / VMRUN transition is atomic against NMI/#MC,
            // matching the STGI (0x0f 0x01 0xdc) after the host VMLOAD.
            ".byte 0x0f, 0x01, 0xdd",
            "push rbx",
            "push rbp",
            "push r12",
            "push r13",
            "push r14",
            "push r15",
            "push rdi",
            "push rsi",
            "push rdx",
            // fix-w25-vmx-worldswitch (F-VWS-1): the only dynamic VMSA
            // fields -- RSP is this exact stack slot (the post-exit
            // `[rsp]`/`[rsp+16]` reads below depend on it), RIP the
            // post-`vmrun` continuation at label 4. Rewritten every
            // entry so a stale pair can never drop a #VMEXIT into
            // dead state. rdx still holds `host_save_pa`; the direct
            // map gives the page's virtual address.
            "mov rax, {dm}",
            "add rax, rdx",
            "mov [rax + 0x5d8], rsp",
            "lea rcx, [rip + 4f]",
            "mov [rax + 0x578], rcx",
            // corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-1/3): two
            // more per-entry fields join the dynamic set -- VMSA.CR3
            // (0x550) tracks the caller's vspace (the scheduler's
            // per-thread `mov cr3` makes the populate-time snapshot
            // stale on a divergent SYS_VCPU_RUN) and VMSA.RFLAGS
            // (0x570) takes live flags with IF masked, so a #VMEXIT
            // can never unmask the post-STGI closure tail even if a
            // future entry posture runs IF=1.
            "mov rcx, cr3",
            "mov [rax + 0x550], rcx",
            "pushfq",
            "pop rcx",
            "and ecx, 0xfffffdff",
            "mov [rax + 0x570], rcx",
            "mov rax, [rsp]",
            ".byte 0x0f, 0x01, 0xdb",
            "mov rax, [rsp + 16]",
            ".byte 0x0f, 0x01, 0xda",
            "mov rbx, [rsi + 8]",
            "mov rcx, [rsi + 16]",
            "mov rdx, [rsi + 24]",
            "mov rbp, [rsi + 48]",
            "mov r8,  [rsi + 56]",
            "mov r9,  [rsi + 64]",
            "mov r10, [rsi + 72]",
            "mov r11, [rsi + 80]",
            "mov r12, [rsi + 88]",
            "mov r13, [rsi + 96]",
            "mov r14, [rsi + 104]",
            "mov r15, [rsi + 112]",
            "mov rdi, [rsi + 40]",
            "mov rsi, [rsi + 32]",
            "mov rax, [rsp + 16]",
            // CLGI still fences the host; VMRUN sets GIF for the guest.
            // With V_INTR_MASKING, host IF=1 permits physical tick exits
            // even while the guest's IF is zero. VMEXIT clears GIF, so
            // CLI below executes before any host interrupt can dispatch.
            ".if {preemptible}",
            "sti",
            ".endif",
            ".byte 0x0f, 0x01, 0xd8",
            // F-VWS-1: #VMEXIT lands here -- VMSA.RIP names label 4
            // and VMSA.RSP the saved slot, so the guest-rdi push
            // rebases onto the host frame correctly.
            "4:",
            ".if {preemptible}",
            "cli",
            ".endif",
            "push rdi",
            "mov rdi, [rsp + 16]",
            "mov [rdi + 0], rax",
            "mov [rdi + 8], rbx",
            "mov [rdi + 16], rcx",
            "mov [rdi + 24], rdx",
            "mov [rdi + 32], rsi",
            "mov [rdi + 48], rbp",
            "mov [rdi + 56], r8",
            "mov [rdi + 64], r9",
            "mov [rdi + 72], r10",
            "mov [rdi + 80], r11",
            "mov [rdi + 88], r12",
            "mov [rdi + 96], r13",
            "mov [rdi + 104], r14",
            "mov [rdi + 112], r15",
            "pop rax",
            "mov [rdi + 40], rax",
            "mov rax, [rsp + 16]",
            ".byte 0x0f, 0x01, 0xdb",
            "mov rax, [rsp]",
            ".byte 0x0f, 0x01, 0xda",
            ".byte 0x0f, 0x01, 0xdc",
            "add rsp, 24",
            "xor eax, eax",
            "pop r15",
            "pop r14",
            "pop r13",
            "pop r12",
            "pop rbp",
            "pop rbx",
            lateout("rax") status,
            inlateout("rdi") vmcb_pa => _,
            inlateout("rsi") frame => _,
            inlateout("rdx") host_save_pa => _,
            lateout("rcx") _,
            lateout("r8") _,
            lateout("r9") _,
            lateout("r10") _,
            lateout("r11") _,
            preemptible = const cfg!(feature = "guest-apic-bus") as u32,
            dm = const DIRECT_MAP_OFFSET,
        );
    }
    status
}

// ─── Phase 29 (P29-R5/R6): Ring-3 SYS_VCPU_RUN plumbing ─────────────────
//
// The Ring-3 Vcpu run arm (crate::vm) reuses exactly this plumbing — one
// vmrun implementation, no second entry path.

/// Idempotent host-SVM enablement for the Ring-3 `SYS_VCPU_RUN` arm:
/// `VM_CR` lock gate, `EFER.SVME`, the BSP host-save page, and
/// `VM_HSAVE_PA` (each Ring-3 vcpu carries its own VMCB). Returns the
/// host-save
/// physical address `svm_vmrun_stub` needs. BSP-only in this phase:
/// the host-save page is a per-CPU resource and only BSP's is
/// provisioned — the vm.rs arm refuses other CPUs first.
pub(crate) fn ensure_bsp_host_svm() -> Result<u64, SvmError> {
    let mut host = BSP_SVM.lock();
    if host.state == SvmInitState::Enabled {
        return match host.hsave.as_ref() {
            Some(hsave) => Ok(hsave.phys.as_u64()),
            // An Enabled host with no host-save page is contradictory
            // state — fail closed rather than guess.
            None => Err(SvmError::MissingCapability("svm host save state")),
        };
    }
    validate_vm_cr()?;
    enable_svme()?;
    let hsave = host.ensure_hsave()?;
    let hsave_pa = hsave.phys.as_u64();
    // fix-w25-vmx-worldswitch (F-VWS-1): the page came back zeroed
    // and only `VM_HSAVE_PA` was written -- the first #VMEXIT would
    // have restored a zeroed machine (RIP=0, GDTR/IDTR empty ->
    // triple fault). Populate the host-state area before arming it.
    populate_hsave(hsave)?;
    write_vm_hsave_pa(hsave_pa)?;
    host.state = SvmInitState::Enabled;
    Ok(hsave_pa)
}

// fix-w25-vmx-worldswitch (F-VWS-1/2): VMSA host-state authoring
// and the live debug/TPR pair.

/// fix-w25-vmx-worldswitch (F-VWS-2): DR0-DR3 and CR8 carry no VMCB
/// save-area field and ride the live registers through the world
/// switch; DR6/DR7 are VMCB-resident and swap with `vmrun`/`#VMEXIT`
/// on their own. The vm.rs arm swaps this image inside the IRQ-off
/// window.
#[derive(Debug, Clone, Copy)]
pub struct SvmDebugRegs {
    pub dr0: u64,
    pub dr1: u64,
    pub dr2: u64,
    pub dr3: u64,
    pub cr8: u64,
}

impl SvmDebugRegs {
    /// Guest reset image: DR0-3=0, CR8=0.
    pub const fn guest_reset() -> Self {
        Self {
            dr0: 0,
            dr1: 0,
            dr2: 0,
            dr3: 0,
            cr8: 0,
        }
    }
}

macro_rules! svm_dr_access {
    ($read_fn:ident, $write_fn:ident, $dr:literal) => {
        // SAFETY: contract -- privileged debug-register op in ring-0 context.
        unsafe fn $read_fn() -> u64 {
            let value: u64;
            unsafe {
                asm!(concat!("mov {}, ", $dr), out(reg) value, options(nomem, nostack));
            }
            value
        }
        // SAFETY: contract -- privileged debug-register op in ring-0 context.
        unsafe fn $write_fn(value: u64) {
            unsafe {
                asm!(concat!("mov ", $dr, ", {}"), in(reg) value, options(nostack));
            }
        }
    };
}
svm_dr_access!(svm_read_dr0, svm_write_dr0, "dr0");
svm_dr_access!(svm_read_dr1, svm_write_dr1, "dr1");
svm_dr_access!(svm_read_dr2, svm_write_dr2, "dr2");
svm_dr_access!(svm_read_dr3, svm_write_dr3, "dr3");

// SAFETY: contract -- privileged task-priority-register op in ring-0 context.
unsafe fn svm_read_cr8() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr8", out(reg) value, options(nomem, nostack));
    }
    value
}

// SAFETY: contract -- privileged task-priority-register op in ring-0 context.
unsafe fn svm_write_cr8(value: u64) {
    unsafe {
        asm!("mov cr8, {}", in(reg) value, options(nostack));
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-2): capture the live DR0-3/CR8 set
/// -- the host's pre-entry, the guest's post-exit.
pub(crate) unsafe fn svm_save_debug_regs() -> SvmDebugRegs {
    // SAFETY: callee contract -- privileged ops inside the run arm's IRQ-off window.
    unsafe {
        SvmDebugRegs {
            dr0: svm_read_dr0(),
            dr1: svm_read_dr1(),
            dr2: svm_read_dr2(),
            dr3: svm_read_dr3(),
            cr8: svm_read_cr8(),
        }
    }
}

/// fix-w25-vmx-worldswitch (F-VWS-2): install a DR0-3/CR8 image --
/// the guest's pre-entry, the host's post-exit.
pub(crate) unsafe fn svm_restore_debug_regs(regs: &SvmDebugRegs) {
    // SAFETY: callee contract -- privileged ops inside the run arm's IRQ-off window.
    unsafe {
        svm_write_dr0(regs.dr0);
        svm_write_dr1(regs.dr1);
        svm_write_dr2(regs.dr2);
        svm_write_dr3(regs.dr3);
        svm_write_cr8(regs.cr8);
    }
}

/// Table-pointer pair `sgdt`/`sidt` produce (u16 limit + u64 base).
#[repr(C, packed)]
struct SvmTablePointer {
    limit: u16,
    base: u64,
}

// SAFETY: contract -- `sgdt`/`sidt` are unprivileged table reads.
unsafe fn svm_sgdt() -> SvmTablePointer {
    let mut ptr = SvmTablePointer { limit: 0, base: 0 };
    unsafe {
        asm!("sgdt [{}]", in(reg) &mut ptr, options(nostack, preserves_flags));
    }
    ptr
}

// SAFETY: contract -- `sidt` is an unprivileged table read.
unsafe fn svm_sidt() -> SvmTablePointer {
    let mut ptr = SvmTablePointer { limit: 0, base: 0 };
    unsafe {
        asm!("sidt [{}]", in(reg) &mut ptr, options(nostack, preserves_flags));
    }
    ptr
}

macro_rules! svm_sreg_read {
    ($fn_name:ident, $instr:literal) => {
        // SAFETY: contract -- privileged/unprivileged selector reads in ring-0 context.
        unsafe fn $fn_name() -> u16 {
            let value: u16;
            unsafe {
                asm!($instr, out(reg) value, options(nostack, preserves_flags));
            }
            value
        }
    };
}
svm_sreg_read!(svm_read_str, "str {0:x}");
svm_sreg_read!(svm_read_sldt, "sldt {0:x}");
svm_sreg_read!(svm_read_cs, "mov {0:x}, cs");
svm_sreg_read!(svm_read_ds, "mov {0:x}, ds");
svm_sreg_read!(svm_read_es, "mov {0:x}, es");
svm_sreg_read!(svm_read_ss, "mov {0:x}, ss");
svm_sreg_read!(svm_read_fs, "mov {0:x}, fs");
svm_sreg_read!(svm_read_gs, "mov {0:x}, gs");

// SAFETY: contract -- `pushfq; pop` reads the live RFLAGS in ring-0 context.
unsafe fn svm_read_rflags() -> u64 {
    let value: u64;
    unsafe {
        asm!("pushfq", "pop {}", out(reg) value, options(nostack));
    }
    value
}

/// Decode a host GDT descriptor into the VMCB segment record the
/// VMSA wants: the access byte lands in attrib[7:0] and G/D|B/L/AVL
/// in attrib[11:8]; system descriptors (TSS/LDT) carry a 16-byte
/// base, so the second qword supplies base[63:32]. A null selector
/// decodes to an all-zero record (the null descriptor's own posture).
unsafe fn svm_gdt_seg_record(gdt_base: u64, selector: u16) -> VmcbSegment {
    if selector == 0 {
        return VmcbSegment {
            selector: 0,
            attrib: 0,
            limit: 0,
            base: 0,
        };
    }
    // SAFETY: `gdt_base + (selector & !7)` names a live GDT descriptor.
    let desc = unsafe { ((gdt_base + u64::from(selector & 0xfff8)) as *const u64).read_volatile() };
    let attrib = (((desc >> 40) & 0xff) | (((desc >> 52) & 0xf) << 8)) as u16;
    let mut limit = ((desc & 0xffff) | ((desc >> 32) & 0xf0000)) as u32;
    if attrib & 0x800 != 0 {
        limit = (limit << 12) | 0xfff;
    }
    let mut base = ((desc >> 16) & 0x00ff_ffff) | ((desc >> 56) << 24);
    if attrib & 0x10 == 0 {
        // SAFETY: `gdt_base + sel + 8` names the descriptor's high qword.
        let hi = unsafe { ((gdt_base + u64::from(selector & 0xfff8) + 8) as *const u64).read_volatile() };
        base |= hi << 32;
    }
    VmcbSegment {
        selector,
        attrib,
        limit,
        base,
    }
}

fn vmsa_write_u16(virt: u64, offset: usize, value: u16) {
    // SAFETY: `virt + offset` names a field inside the provisioned host-save page.
    unsafe { ((virt + offset as u64) as *mut u16).write_unaligned(value) }
}
fn vmsa_write_u32(virt: u64, offset: usize, value: u32) {
    // SAFETY: `virt + offset` names a field inside the provisioned host-save page.
    unsafe { ((virt + offset as u64) as *mut u32).write_unaligned(value) }
}
fn vmsa_write_u64(virt: u64, offset: usize, value: u64) {
    // SAFETY: `virt + offset` names a field inside the provisioned host-save page.
    unsafe { ((virt + offset as u64) as *mut u64).write_unaligned(value) }
}
fn vmsa_write_seg(virt: u64, offset: usize, segment: VmcbSegment) {
    vmsa_write_u16(virt, offset, segment.selector);
    vmsa_write_u16(virt, offset + 2, segment.attrib);
    vmsa_write_u32(virt, offset + 4, segment.limit);
    vmsa_write_u64(virt, offset + 8, segment.base);
}

/// fix-w25-vmx-worldswitch (F-VWS-1): populate the host-save VMSA.
/// AMD restores the COMPLETE host state from this page on every
/// #VMEXIT, and the stub's `vmsave` covers only the
/// FS/GS/TR/LDTR/STAR set -- a zeroed page restored a zeroed machine
/// (RIP=0, CR0=0, GDTR/IDTR empty -> triple fault on the first exit).
/// Everything `vmsave` does not refresh is authored once here;
/// VMSA.RIP/RSP stay dynamic -- `svm_vmrun_stub` rewrites them on
/// every entry (the post-`vmrun` continuation and the stack it lands
/// on), and corr-w25-fix-vmx-worldswitch-rev adds VMSA.CR3/RFLAGS to
/// the same per-entry set (caller-vspace tables + IF-masked flags).
fn populate_hsave(hsave: &SvmPage) -> Result<(), SvmError> {
    let virt = hsave.virt;
    let gdtr = unsafe { svm_sgdt() };
    let idtr = unsafe { svm_sidt() };
    // SAFETY: callee contract -- SVM armed (SVME set), live register
    // and descriptor reads under the BSP provisioning context.
    unsafe {
        let tr_sel = svm_read_str();
        let ldtr_sel = svm_read_sldt();
        let mut tr = svm_gdt_seg_record(gdtr.base, tr_sel);
        // The launching core's TSS is the live TR base (the descriptor
        // base names the authoring core's TSS for per-CPU tables).
        tr.base = crate::arch::x86_64::tss::tss_ptr_core(current_cpu_index()) as u64;
        vmsa_write_seg(virt, VMCB_SAVE_ES, svm_gdt_seg_record(gdtr.base, svm_read_es()));
        vmsa_write_seg(virt, VMCB_SAVE_CS, svm_gdt_seg_record(gdtr.base, svm_read_cs()));
        vmsa_write_seg(virt, VMCB_SAVE_SS, svm_gdt_seg_record(gdtr.base, svm_read_ss()));
        vmsa_write_seg(virt, VMCB_SAVE_DS, svm_gdt_seg_record(gdtr.base, svm_read_ds()));
        vmsa_write_seg(virt, VMCB_SAVE_FS, svm_gdt_seg_record(gdtr.base, svm_read_fs()));
        vmsa_write_seg(virt, VMCB_SAVE_GS, svm_gdt_seg_record(gdtr.base, svm_read_gs()));
        vmsa_write_seg(
            virt,
            VMCB_SAVE_GDTR,
            VmcbSegment {
                selector: 0,
                attrib: 0,
                limit: u32::from(gdtr.limit),
                base: gdtr.base,
            },
        );
        vmsa_write_seg(
            virt,
            VMCB_SAVE_IDTR,
            VmcbSegment {
                selector: 0,
                attrib: 0,
                limit: u32::from(idtr.limit),
                base: idtr.base,
            },
        );
        vmsa_write_seg(virt, VMCB_SAVE_TR, tr);
        vmsa_write_seg(virt, VMCB_SAVE_LDTR, svm_gdt_seg_record(gdtr.base, ldtr_sel));
        vmsa_write_u64(virt, VMCB_SAVE_CR0, read_cr0());
        vmsa_write_u64(virt, VMCB_SAVE_CR3, read_cr3());
        vmsa_write_u64(virt, VMCB_SAVE_CR4, read_cr4());
        vmsa_write_u64(virt, VMCB_SAVE_EFER, read_msr(IA32_EFER));
        vmsa_write_u64(virt, VMCB_SAVE_RFLAGS, svm_read_rflags());
        vmsa_write_u64(virt, VMCB_SAVE_DR6, DR6_RESET);
        vmsa_write_u64(virt, VMCB_SAVE_DR7, DR7_RESET);
        vmsa_write_u64(virt, VMCB_SAVE_G_PAT, read_msr(IA32_PAT));
        vmsa_write_u64(virt, VMCB_G_DEBUGCTL, read_msr(IA32_DEBUGCTL));
        vmsa_write_u64(virt, VMCB_G_STAR, read_msr(IA32_STAR));
        vmsa_write_u64(virt, VMCB_G_LSTAR, read_msr(IA32_LSTAR));
        vmsa_write_u64(virt, VMCB_G_CSTAR, read_msr(IA32_CSTAR));
        vmsa_write_u64(virt, VMCB_G_SFMASK, read_msr(IA32_SFMASK));
        vmsa_write_u64(virt, VMCB_G_KERNEL_GS_BASE, read_msr(IA32_KERNEL_GS_BASE));
        vmsa_write_u64(virt, VMCB_G_SYSENTER_CS, read_msr(IA32_SYSENTER_CS));
        vmsa_write_u64(virt, VMCB_G_SYSENTER_ESP, read_msr(IA32_SYSENTER_ESP));
        vmsa_write_u64(virt, VMCB_G_SYSENTER_EIP, read_msr(IA32_SYSENTER_EIP));
    }
    // What stays zeroed and why: VMSA.RIP/RSP (and CR3/RFLAGS since
    // corr-w25-fix-vmx-worldswitch-rev) are rewritten inside
    // `svm_vmrun_stub` every entry; VMSA.RAX is host-side scratch the
    // frame already records; CPL=0 (kernel host) is what the zeroed
    // byte already says; and DR0-3 ride the explicit pair the vm.rs
    // arm added around the stub (F-VWS-2). XCR0 carries no
    // architected VMSA slot in this codebase's APM revision -- the
    // FXSAVE pair covers the xstate surface it supports, and the
    // vm.rs window pins host XCR0/PKRU around the guest slice
    // (F-VWS-REV-2).
    Ok(())
}

/// Highest-priority host LAPIC vector that is in-service (ISR) or
/// pending (IRR) — a best-effort diagnostic for `EXIT_INTR` records
/// (DQ-29-8). The vm.rs arm calls this inside `without_interrupts` so a
/// tick that preempted the guest is still parked in the IRR. `0` when
/// the line already drained through the host IDT or no LAPIC line is
/// raised; the VMM-side `ExternalInterrupt` then carries vector 0.
pub(crate) fn lapic_exit_vector() -> u8 {
    // F-VMM-1-7: consult the LAPIC base register before the MMIO read
    // — an x2APIC-mode machine has no LAPIC MMIO window (registers are
    // MSR-addressed) and a software-disabled LAPIC decodes none either;
    // a read there fabricates a phantom vector. Report 0 (unknown) on
    // either, and otherwise read the PROBED base rather than the
    // architectural default.
    // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
    let apic_base = unsafe { read_msr(IA32_APIC_BASE) };
    if apic_base & (IA32_APIC_BASE_EN | IA32_APIC_BASE_EXTD) != IA32_APIC_BASE_EN {
        return 0;
    }
    let base = apic_base & 0x000f_ffff_ffff_f000;
    if base == 0 {
        return 0;
    }
    // SAFETY: `base` is the nonzero page-aligned LAPIC base probed just above (xAPIC MMIO enabled), direct-mapped; the `0x100..0x270` ISR/IRR register offsets are constants inside its 4KiB window.
    unsafe {
        let lapic = (base + DIRECT_MAP_OFFSET) as *const u32;
        // ISR 0x100..=0x170 then IRR 0x200..=0x270: 8 registers of 32
        // bits each, 16-byte stride — bit i of window w is vector
        // w * 32 + i (highest window first = highest vector).
        for window in (0..8usize).rev() {
            let isr = lapic.add((0x100 + window * 0x10) / 4).read_volatile();
            if isr != 0 {
                return (window * 32 + 31 - isr.leading_zeros() as usize) as u8;
            }
        }
        for window in (0..8usize).rev() {
            let irr = lapic.add((0x200 + window * 0x10) / 4).read_volatile();
            if irr != 0 {
                return (window * 32 + 31 - irr.leading_zeros() as usize) as u8;
            }
        }
        0
    }
}

/// Vm-owned SVM permission bitmaps for the Ring-3 `SYS_VCPU_RUN` arm
/// (P29-R6, R0.5 §2.1). The IOPM is one bit per 16-bit port (the
/// architectural 12 KiB map inside a 16 KiB allocation); the MSRPM is
/// two bits per MSR over three architectural 8K-MSR ranges — read bit at
/// position `2*(msr & 3)`, write at `+1` (APM 24593 §15.11). Zeroed at
/// provisioning = intercept nothing; `SYS_VM_SET_*_INTERCEPT` programs
/// bits at control-plane time so the run arm only points the VMCB at the
/// pages.
#[derive(Debug)]
pub struct SvmInterceptBitmaps {
    iopm: SvmPage,
    msrpm: SvmPage,
}

/// MSRPM range bases — each range covers `MSRPM_RANGE_MSRS` MSRs in
/// 2048 bytes (2 bits per MSR). The fourth architectural range
/// (`0xC001_4000+`) is reserved in AMD's layout and stays unprogrammable.
const MSRPM_RANGE_BASES: [u32; 3] = [0x0, 0xc000_0000, 0xc001_0000];
const MSRPM_RANGE_MSRS: u32 = 0x2000;
const MSRPM_RANGE_BYTES: usize = 2048;

impl SvmInterceptBitmaps {
    /// Allocate both bitmaps born all-intercepted -- the default-deny
    /// posture the VMX arm already holds (unconditional-IO +
    /// all-MSR-bitmap exits). Called from `crate::vm::provision_vm_state`
    /// when the Vm selects the SVM backend. w25-fix-vmexit-dispatch
    /// (F-VXD-2): the zeroed maps let every unlisted guest port/MSR
    /// access run on real hardware -- a `hypervisor-svm` build without
    /// `guest-apic-bus` confined nothing. The maps are now filled `0xff`
    /// at construction on EVERY build; doors open exactly the bits the
    /// VMM asks for and feature arms carve their native set out of the
    /// deny base, never the other way around.
    pub fn new() -> Result<Self, SvmError> {
        let mut maps = Self {
            iopm: SvmPage::new_zeroed_order("vm-iopm", IOPM_ORDER)?,
            msrpm: SvmPage::new_zeroed_order("vm-msrpm", MSRPM_ORDER)?,
        };
        // Default-deny base on both maps, unconditional. The IOPM's
        // set bit exits the port to the leg; the MSRPM's set bits exit
        // the MSR's read and write.
        // SAFETY: `maps.iopm.virt`/`maps.msrpm.virt` name the just-allocated spans (IOPM_ORDER=2 -> 16 KiB covers the 12 KiB map; MSRPM_ORDER=1 -> the 8 KiB map) before any alias exists.
        unsafe {
            core::ptr::write_bytes(maps.iopm.virt as *mut u8, 0xff, 12 * 1024);
            core::ptr::write_bytes(maps.msrpm.virt as *mut u8, 0xff, 8 * 1024);
        }
        #[cfg(feature = "guest-apic-bus")]
        {
            // The Linux device model's surface on top of the deny base:
            // The security-relevant MSR intercepts stay named over the
            // deny base (idempotent -- they document the set), and the
            // VMCB VMLOAD/VMSAVE-owned vCPU-context MSRs carve OUT of
            // the base so the device model keeps its native surface:
            // hardware swaps STAR/LSTAR/CSTAR/SFMASK/KERNEL_GS_BASE and
            // the SYSENTER window across every vmrun, so a guest write
            // there touches only its own context.
            for msr in [0x1b, 0x6e0, 0xc0000080, 0xc0000100, 0xc0000101] {
                maps.intercept_msr(msr, true, true, true)?;
            }
            for msr in 0x800..=0x8ff { maps.intercept_msr(msr, true, true, true)?; }
            for msr in [0xc0000081, 0xc0000082, 0xc0000083, 0xc0000084, 0xc0000102, 0x174, 0x175, 0x176] {
                maps.intercept_msr(msr, true, true, false)?;
            }
        }
        Ok(maps)
    }

    pub fn iopm_phys(&self) -> u64 {
        self.iopm.phys.as_u64()
    }

    pub fn msrpm_phys(&self) -> u64 {
        self.msrpm.phys.as_u64()
    }

    fn set_iopm_bit(&mut self, port: u16, intercept: bool) {
        // SAFETY: `iopm/msrpm.virt` names the PMM bitmap page; the bit index is bounded above.
        unsafe {
            let byte = (self.iopm.virt as *mut u8).add((port >> 3) as usize);
            if intercept {
                *byte |= 1 << (port & 7);
            } else {
                *byte &= !(1 << (port & 7));
            }
        }
    }

    /// Arm (or disarm) the IOPM bits covering `port..port + len` (the
    /// range saturates at the architecturally last port). The IOPM is
    /// per-port and direction-blind — `SYS_VM_SET_IO_INTERCEPT`'s
    /// IN/OUT flag narrows *reported* exits but the hardware map still
    /// traps both directions (APM 24593 §15.10); that is an honest
    /// contract-side restriction recorded in the method contract.
    pub fn intercept_io_range(&mut self, port: u16, len: u16, intercept: bool) {
        let end = (port as u32).saturating_add(len as u32).min(0x1_0000);
        for p in port as u32..end {
            self.set_iopm_bit(p as u16, intercept);
        }
    }

    /// Arm (or disarm) the MSRPM pair for `msr`. `Err(BadBitmap)` when
    /// the index falls outside the three programmable ranges — the
    /// control plane reports the typed refusal rather than silently
    /// skipping the intercept.
    pub fn intercept_msr(
        &mut self,
        msr: u32,
        read: bool,
        write: bool,
        intercept: bool,
    ) -> Result<(), SvmError> {
        let (range, base) = MSRPM_RANGE_BASES
            .iter()
            .enumerate()
            .find(|(_, base)| msr >= **base && msr < **base + MSRPM_RANGE_MSRS)
            .map(|(i, b)| (i, *b))
            .ok_or(SvmError::BadBitmap("svm-msrpm range"))?;
        let byte_off =
            range * MSRPM_RANGE_BYTES + ((msr - base) / 4) as usize;
        let bit = 2 * ((msr & 3) as u8);
        // SAFETY: `iopm/msrpm.virt` names the PMM bitmap page; the bit index is bounded above.
        unsafe {
            let byte = (self.msrpm.virt as *mut u8).add(byte_off);
            if intercept && read {
                *byte |= 1 << bit;
            } else if !intercept {
                *byte &= !(1 << bit);
            }
            if intercept && write {
                *byte |= 1 << (bit + 1);
            } else if !intercept {
                *byte &= !(1 << (bit + 1));
            }
        }
        Ok(())
    }
}
