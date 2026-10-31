//! AMD SVM bring-up for explicit hypervisor paths.
//!
//! The default boot path never probes SVM, writes SVM MSRs, allocates VMCBs, or
//! executes VMRUN. The public probe remains CPUID-only. The explicit SVM smoke
//! path enables SVM, builds a tiny nested-paging guest, executes VMRUN once or
//! more, and stops cleanly on the bounded synthetic exit sequence.

#![allow(dead_code)]

use core::arch::asm;

use heapless::Vec;
use spin::Mutex;

use crate::arch::x86_64::hypervisor::cpu::{
    CpuVendor, detect_cpu_vendor, detect_svm_support_probe_only, max_extended_leaf,
};
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;

const IA32_EFER: u32 = 0xc000_0080;
const IA32_PAT: u32 = 0x0000_0277;
const IA32_FS_BASE: u32 = 0xc000_0100;
const IA32_GS_BASE: u32 = 0xc000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xc000_0102;
const IA32_APIC_BASE: u32 = 0x0000_001b;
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
const IA32_MTRR_CAP: u32 = 0x0000_00fe;
const IA32_MTRR_DEF_TYPE: u32 = 0x0000_02ff;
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

const SVM_INTERCEPT_CPUID: u64 = 1 << 18;
const SVM_INTERCEPT_HLT: u64 = 1 << 24;
const SVM_INTERCEPT_IOIO: u64 = 1 << 27;
const SVM_INTERCEPT_MSR: u64 = 1 << 28;
const SVM_INTERCEPT_SHUTDOWN: u64 = 1 << 31;
const SVM_INTERCEPT_VMRUN: u64 = 1 << 32;

const DRY_RUN_ASID: u32 = 1;
const DRY_RUN_GUEST_RIP: u64 = 0x1000;
const DRY_RUN_GUEST_RSP: u64 = 0x8000;
const DRY_RUN_GUEST_RFLAGS: u64 = 0x2;

const SMOKE_ASID: u32 = 1;
const SMOKE_MAX_EXITS: usize = 100;
const SMOKE_GPA_CODE: u64 = 0x1000;
const SMOKE_GPA_UNMAPPED_READ: u64 = 0x2000;
const SMOKE_GPA_STACK: u64 = 0x7000;
const SMOKE_GUEST_RSP: u64 = SMOKE_GPA_STACK + PAGE_SIZE;
const SMOKE_IO_PORT: u16 = 0x00e9;
const SMOKE_CPUID_RIP: u64 = SMOKE_GPA_CODE;
const SMOKE_CPUID_LEN: usize = 2;
const SMOKE_MOV_AL_IMM_RIP: u64 = SMOKE_GPA_CODE + 2;
const SMOKE_MOV_AL_IMM_LEN: usize = 2;
const SMOKE_IO_RIP: u64 = SMOKE_GPA_CODE + 4;
const SMOKE_IO_LEN: usize = 2;
const SMOKE_NPF_RIP: u64 = SMOKE_GPA_CODE + 6;
const SMOKE_NPF_LEN: usize = 5;
const SMOKE_HLT_RIP: u64 = SMOKE_GPA_CODE + 11;
const SMOKE_HLT_LEN: usize = 1;
const SMOKE_GUEST_CODE: [u8; 12] = [
    0x0f,
    0xa2, // cpuid
    0xb0,
    b'H', // mov al, 'H'
    0xe6,
    SMOKE_IO_PORT as u8, // out 0xe9, al
    0xa0,
    0x00,
    0x20,
    0x00,
    0x00, // mov al, byte ptr [0x2000]
    0xf4, // hlt
];

const LINUX_ASID: u32 = 2;
const LINUX_MAX_EXITS: u64 = 100_000;
const LINUX_GUEST_DEBUG: bool = cfg!(feature = "linux-guest-debug");
const LINUX_FAIL_UNKNOWN_EXIT: u64 = 0x100;
const LINUX_FAIL_BAD_IO: u64 = 0x101;
const LINUX_FAIL_BAD_NPT: u64 = 0x102;
const LINUX_FAIL_MSR: u64 = 0x103;
const LINUX_FAIL_EXIT_LIMIT: u64 = 0x104;
const LINUX_FIRST_UNSUPPORTED_NONE: u64 = 0;
const LINUX_VERSION_MARKER: &[u8] = b"Linux version";
const LINUX_INIT_MARKER: &[u8] = b"VeridianOS Linux guest init reached";
const LINUX_PANIC_MARKER: &[u8] = b"Kernel panic";
const LINUX_OOPS_MARKER: &[u8] = b"Oops";
const UART_COM1_BASE: u16 = 0x03f8;
const UART_COM1_LAST: u16 = UART_COM1_BASE + 7;
const UART_RBR_THR_DLL: u16 = 0;
const UART_IER_DLM: u16 = 1;
const UART_IIR_FCR: u16 = 2;
const UART_LCR: u16 = 3;
const UART_MCR: u16 = 4;
const UART_LSR_OFFSET: u16 = 5;
const UART_MSR: u16 = 6;
const UART_SCR: u16 = 7;
const UART_LCR_DLAB: u8 = 1 << 7;
const UART_IIR_NO_INTERRUPT: u8 = 1;
const UART_LSR_THRE: u8 = 1 << 5;
const UART_LSR_TEMT: u8 = 1 << 6;
const UART_LINE_BUFFER_SIZE: usize = 160;
const IO_PORT_POST_DELAY: u16 = 0x0080;
const PIC1_CMD: u16 = 0x0020;
const PIC1_DATA: u16 = 0x0021;
const PIC2_CMD: u16 = 0x00a0;
const PIC2_DATA: u16 = 0x00a1;
const PIT_CH0: u16 = 0x0040;
const PIT_CH1: u16 = 0x0041;
const PIT_CH2: u16 = 0x0042;
const PIT_CMD: u16 = 0x0043;
const CMOS_INDEX: u16 = 0x0070;
const CMOS_DATA: u16 = 0x0071;
const PS2_DATA: u16 = 0x0060;
const PS2_STATUS_CMD: u16 = 0x0064;
const PCI_CONFIG_ADDRESS: u16 = 0x0cf8;
const PCI_CONFIG_DATA_FIRST: u16 = 0x0cfc;
const PCI_CONFIG_DATA_LAST: u16 = 0x0cff;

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
const CR4_MCE: u64 = 1 << 6;
const DR6_RESET: u64 = 0xffff_0ff0;
const DR7_RESET: u64 = 0x400;
const GUEST_RFLAGS_RESERVED: u64 = 1 << 1;
const DEFAULT_PAT: u64 = 0x0007_0406_0007_0406;
const SVM_V_INTR_MASKING: u32 = 1 << 24;

const NPT_PRESENT: u64 = 1 << 0;
const NPT_WRITE: u64 = 1 << 1;
const NPT_USER: u64 = 1 << 2;
const NPT_NX: u64 = 1 << 63;
const NPT_ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;
const NPT_PERM_READ: u64 = 1 << 0;
const NPT_PERM_WRITE: u64 = 1 << 1;
const NPT_PERM_EXEC: u64 = 1 << 2;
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
    GuestCodeTooLarge,
    MsrReadbackFailed(&'static str),
    VmcbOffsetOutOfRange(usize),
    Npt(NptError),
    UnexpectedNptTranslation,
    UnexpectedSmokeInstruction(&'static str),
    ExitLimitExceeded,
    VmrunInvalid,
    UnknownExit(u64),
    ShutdownExit,
    VmrunNotImplemented,
    NotImplemented(&'static str),
    #[cfg(feature = "hypervisor-linux-smoke")]
    LinuxPrep(crate::arch::x86_64::vmx::VmxError),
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
pub struct SvmInitReport {
    pub capabilities: SvmCapabilities,
    pub vm_cr: VmCr,
    pub efer_before: u64,
    pub efer_after: u64,
    pub hsave_pa: u64,
    pub vm_hsave_readback: u64,
    pub vmcb_pa: u64,
    pub dry_run_asid: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct VmcbSegment {
    pub selector: u16,
    pub attrib: u16,
    pub limit: u32,
    pub base: u64,
}

#[repr(C)]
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
    const fn zeroed() -> Self {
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
    vmcb: Option<VmcbPage>,
}

impl SvmHost {
    const fn new() -> Self {
        Self {
            state: SvmInitState::ProbeOnly,
            hsave: None,
            vmcb: None,
        }
    }

    fn ensure_hsave(&mut self) -> Result<SvmPage, SvmError> {
        if self.hsave.is_none() {
            self.hsave = Some(SvmPage::new_zeroed("svm-hsave")?);
        }
        Ok(self.hsave.expect("HSAVE was allocated"))
    }

    fn ensure_vmcb(&mut self) -> Result<VmcbPage, SvmError> {
        if self.vmcb.is_none() {
            self.vmcb = Some(VmcbPage::new_zeroed()?);
        }
        Ok(self.vmcb.expect("VMCB was allocated"))
    }
}

#[derive(Debug, Clone, Copy)]
struct SvmPage {
    phys: PhysAddr,
    virt: u64,
    bytes: usize,
    order: usize,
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
            return Err(SvmError::BadAlignment(kind));
        }

        let virt = phys.as_u64() + DIRECT_MAP_OFFSET;
        let bytes = (PAGE_SIZE as usize)
            .checked_shl(order as u32)
            .ok_or(SvmError::OutOfMemory(kind))?;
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

    fn fill(&self, value: u8) {
        unsafe {
            core::ptr::write_bytes(self.virt as *mut u8, value, self.bytes);
        }
    }

    fn copy_from(&self, bytes: &[u8]) -> Result<(), SvmError> {
        if bytes.len() > self.bytes {
            return Err(SvmError::GuestCodeTooLarge);
        }
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), self.virt as *mut u8, bytes.len());
        }
        Ok(())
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

    pub const fn rx() -> Self {
        Self::READ.union(Self::EXEC)
    }

    pub const fn rw() -> Self {
        Self::READ.union(Self::WRITE)
    }

    pub const fn rwx() -> Self {
        Self::READ.union(Self::WRITE).union(Self::EXEC)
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
            PMM.lock().free(pml4, 0);
            return Err(NptError::TableTrackerFull);
        }
        crate::serial_println!("[SVM] NPT root allocated pa={:#x}", pml4.as_u64());
        Ok(Self { pml4, table_pages })
    }

    pub fn map_4k(&mut self, gpa: u64, hpa: PhysAddr, perms: NptPerms) -> Result<(), NptError> {
        self.map_4k_inner(gpa, hpa, perms, true)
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
            offset += PAGE_SIZE;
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
        unsafe {
            npt_table_mut(pt)[pt_i] = hpa.as_u64() | bits;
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

    pub fn translate(&self, gpa: u64) -> Option<PhysAddr> {
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        unsafe {
            let pml4e = npt_table_mut(self.pml4)[pml4_i];
            if pml4e & NPT_PRESENT == 0 {
                return None;
            }
            let pdpte = npt_table_mut(PhysAddr::new(pml4e & NPT_ADDR_MASK))[pdpt_i];
            if pdpte & NPT_PRESENT == 0 {
                return None;
            }
            let pde = npt_table_mut(PhysAddr::new(pdpte & NPT_ADDR_MASK))[pd_i];
            if pde & NPT_PRESENT == 0 {
                return None;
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
        unsafe {
            let parent_table = npt_table_mut(parent);
            let entry = parent_table[index];
            if entry & NPT_PRESENT != 0 {
                return Ok(PhysAddr::new(entry & NPT_ADDR_MASK));
            }
            let child = npt_alloc_zeroed_page(kind)?;
            if self.table_pages.push(child).is_err() {
                PMM.lock().free(child, 0);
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
            pmm.free(*page, 0);
        }
    }
}

fn npt_alloc_zeroed_page(kind: &'static str) -> Result<PhysAddr, NptError> {
    let phys = {
        let mut pmm = PMM.lock();
        pmm.allocate(0).ok_or(NptError::OutOfMemory(kind))?
    };
    if !phys.is_aligned() {
        PMM.lock().free(phys, 0);
        return Err(NptError::BadAlignment);
    }
    unsafe {
        core::ptr::write_bytes(
            (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8,
            0,
            PAGE_SIZE as usize,
        );
    }
    Ok(phys)
}

unsafe fn npt_table_mut(phys: PhysAddr) -> &'static mut [u64; 512] {
    unsafe { &mut *((phys.as_u64() + DIRECT_MAP_OFFSET) as *mut [u64; 512]) }
}

struct SvmSmokeGuest {
    code: SvmPage,
    stack: SvmPage,
    iopm: SvmPage,
    msrpm: SvmPage,
    npt: Npt,
}

impl SvmSmokeGuest {
    fn new(caps: SvmCapabilities) -> Result<Self, SvmError> {
        if !caps.features.nested_paging {
            return Err(SvmError::MissingCapability("nested-paging"));
        }

        let code = SvmPage::new_zeroed("svm-smoke-code")?;
        let stack = SvmPage::new_zeroed("svm-smoke-stack")?;
        let iopm = SvmPage::new_zeroed_order("svm-iopm", IOPM_ORDER)?;
        let msrpm = SvmPage::new_zeroed_order("svm-msrpm", MSRPM_ORDER)?;

        // Intercept all port and MSR accesses. The synthetic guest only uses
        // OUT 0xe9, and the handler validates that exact exit.
        iopm.fill(0xff);
        msrpm.fill(0xff);

        code.copy_from(&SMOKE_GUEST_CODE)?;

        let mut npt = Npt::new()?;
        npt.map_4k(SMOKE_GPA_CODE, code.phys, NptPerms::rx())?;
        npt.map_4k(SMOKE_GPA_STACK, stack.phys, NptPerms::rwx())?;

        if npt.translate(SMOKE_GPA_CODE) != Some(code.phys) {
            return Err(SvmError::UnexpectedNptTranslation);
        }
        if npt.translate(SMOKE_GPA_UNMAPPED_READ).is_some() {
            return Err(SvmError::UnexpectedNptTranslation);
        }

        crate::serial_println!(
            "[SVM] smoke guest code gpa={:#x} hpa={:#x}",
            SMOKE_GPA_CODE,
            code.phys.as_u64()
        );
        crate::serial_println!(
            "[SVM] smoke guest stack gpa={:#x} hpa={:#x}",
            SMOKE_GPA_STACK,
            stack.phys.as_u64()
        );
        crate::serial_println!(
            "[SVM] smoke guest NPF target gpa={:#x} unmapped",
            SMOKE_GPA_UNMAPPED_READ
        );
        crate::serial_println!(
            "[SVM] IOPM pa={:#x} bytes={} MSRPM pa={:#x} bytes={}",
            iopm.phys.as_u64(),
            iopm.bytes,
            msrpm.phys.as_u64(),
            msrpm.bytes
        );

        Ok(Self {
            code,
            stack,
            iopm,
            msrpm,
            npt,
        })
    }

    fn verify_smoke_instruction(
        &self,
        rip: u64,
        expected_rip: u64,
        len: usize,
        label: &'static str,
    ) -> Result<(), SvmError> {
        if rip != expected_rip {
            crate::serial_println!(
                "[SVM] unexpected smoke RIP for {}: got={:#x} expected={:#x}",
                label,
                rip,
                expected_rip
            );
            return Err(SvmError::UnexpectedSmokeInstruction(label));
        }

        let offset = rip
            .checked_sub(SMOKE_GPA_CODE)
            .ok_or(SvmError::UnexpectedSmokeInstruction(label))? as usize;
        let end = offset
            .checked_add(len)
            .ok_or(SvmError::UnexpectedSmokeInstruction(label))?;
        if end > SMOKE_GUEST_CODE.len() || end > self.code.bytes {
            crate::serial_println!(
                "[SVM] smoke instruction out of range for {}: offset={} len={}",
                label,
                offset,
                len
            );
            return Err(SvmError::UnexpectedSmokeInstruction(label));
        }

        for i in 0..len {
            let actual =
                unsafe { core::ptr::read((self.code.virt + (offset + i) as u64) as *const u8) };
            let expected = SMOKE_GUEST_CODE[offset + i];
            if actual != expected {
                crate::serial_println!(
                    "[SVM] smoke instruction byte mismatch for {} at +{}: got={:#x} expected={:#x}",
                    label,
                    i,
                    actual,
                    expected
                );
                return Err(SvmError::UnexpectedSmokeInstruction(label));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct SvmExitSnapshot {
    exitcode: u64,
    exitinfo1: u64,
    exitinfo2: u64,
    exitintinfo: u64,
    rip: u64,
    nrip: u64,
}

impl SvmExitSnapshot {
    fn read(vmcb: &VmcbPage) -> Result<Self, SvmError> {
        Ok(Self {
            exitcode: vmcb.read_exitcode()?,
            exitinfo1: vmcb.read_exitinfo1()?,
            exitinfo2: vmcb.read_exitinfo2()?,
            exitintinfo: vmcb.read_exitintinfo()?,
            rip: vmcb.read_rip()?,
            nrip: vmcb.read_nrip()?,
        })
    }

    fn log(self) {
        crate::serial_println!(
            "[SVM] #VMEXIT exitcode={:#x} exitinfo1={:#x} exitinfo2={:#x} exitintinfo={:#x} rip={:#x} nrip={:#x}",
            self.exitcode,
            self.exitinfo1,
            self.exitinfo2,
            self.exitintinfo,
            self.rip,
            self.nrip
        );
    }
}

#[derive(Default)]
struct SvmSmokeObserved {
    cpuid: bool,
    ioio: bool,
    npf: bool,
    hlt: bool,
}

#[derive(Debug, Clone, Copy)]
struct SvmIoioExit {
    port: u16,
    is_input: bool,
    size: u8,
    is_string: bool,
    is_rep: bool,
}

impl SvmIoioExit {
    fn decode(exitinfo1: u64) -> Result<Self, SvmError> {
        let size_code = ((exitinfo1 >> 4) & 0x7) as u8;
        let size = match size_code {
            1 => 1,
            2 => 2,
            4 => 4,
            _ => return Err(SvmError::BadBitmap("svm-ioio-size")),
        };
        Ok(Self {
            port: ((exitinfo1 >> 16) & 0xffff) as u16,
            is_input: (exitinfo1 & 1) != 0,
            is_string: (exitinfo1 & (1 << 2)) != 0,
            is_rep: (exitinfo1 & (1 << 3)) != 0,
            size,
        })
    }

    fn value_from_rax(self, rax: u64) -> u32 {
        match self.size {
            1 => (rax & 0xff) as u32,
            2 => (rax & 0xffff) as u32,
            4 => (rax & 0xffff_ffff) as u32,
            _ => 0,
        }
    }

    fn write_rax(self, rax: &mut u64, value: u32) {
        let mask = match self.size {
            1 => 0xff,
            2 => 0xffff,
            4 => 0xffff_ffff,
            _ => 0,
        };
        *rax = (*rax & !mask) | ((value as u64) & mask);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VmcbPage {
    page: SvmPage,
}

impl VmcbPage {
    fn new_zeroed() -> Result<Self, SvmError> {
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
        unsafe {
            core::ptr::write_bytes(self.virt() as *mut u8, 0, PAGE_SIZE as usize);
        }
    }

    pub fn write_u8(&mut self, offset: usize, value: u8) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u8>())?;
        unsafe { core::ptr::write_unaligned((self.virt() + offset as u64) as *mut u8, value) };
        Ok(())
    }

    pub fn write_u16(&mut self, offset: usize, value: u16) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u16>())?;
        unsafe { core::ptr::write_unaligned((self.virt() + offset as u64) as *mut u16, value) };
        Ok(())
    }

    pub fn write_u32(&mut self, offset: usize, value: u32) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u32>())?;
        unsafe { core::ptr::write_unaligned((self.virt() + offset as u64) as *mut u32, value) };
        Ok(())
    }

    pub fn write_u64(&mut self, offset: usize, value: u64) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u64>())?;
        unsafe { core::ptr::write_unaligned((self.virt() + offset as u64) as *mut u64, value) };
        Ok(())
    }

    pub fn read_u8(&self, offset: usize) -> Result<u8, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u8>())?;
        Ok(unsafe { core::ptr::read_unaligned((self.virt() + offset as u64) as *const u8) })
    }

    pub fn read_u16(&self, offset: usize) -> Result<u16, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u16>())?;
        Ok(unsafe { core::ptr::read_unaligned((self.virt() + offset as u64) as *const u16) })
    }

    pub fn read_u32(&self, offset: usize) -> Result<u32, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u32>())?;
        Ok(unsafe { core::ptr::read_unaligned((self.virt() + offset as u64) as *const u32) })
    }

    pub fn read_u64(&self, offset: usize) -> Result<u64, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u64>())?;
        Ok(unsafe { core::ptr::read_unaligned((self.virt() + offset as u64) as *const u64) })
    }

    pub fn set_intercepts_basic(&mut self) -> Result<(), SvmError> {
        self.write_u16(VMCB_CONTROL_INTERCEPT_CR_READ, 0)?;
        self.write_u16(VMCB_CONTROL_INTERCEPT_CR_WRITE, 0)?;
        self.write_u16(VMCB_CONTROL_INTERCEPT_DR_READ, 0)?;
        self.write_u16(VMCB_CONTROL_INTERCEPT_DR_WRITE, 0)?;
        self.write_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS, 0)?;
        self.write_u64(
            VMCB_CONTROL_INTERCEPT_MISC1,
            SVM_INTERCEPT_CPUID
                | SVM_INTERCEPT_HLT
                | SVM_INTERCEPT_IOIO
                | SVM_INTERCEPT_MSR
                | SVM_INTERCEPT_SHUTDOWN
                | SVM_INTERCEPT_VMRUN,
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
        self.write_u64(VMCB_SAVE_EFER, value)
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

    pub fn set_guest_cr2(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_CR2, value)
    }

    pub fn set_guest_pat(&mut self, value: u64) -> Result<(), SvmError> {
        self.write_u64(VMCB_SAVE_G_PAT, value)
    }

    pub fn set_guest_segments_minimal_flat(&mut self) -> Result<(), SvmError> {
        let code = VmcbSegment {
            selector: 0x08,
            attrib: 0x0a9b,
            limit: 0xffff_ffff,
            base: 0,
        };
        let data = VmcbSegment {
            selector: 0x10,
            attrib: 0x0c93,
            limit: 0xffff_ffff,
            base: 0,
        };
        let null = VmcbSegment {
            selector: 0,
            attrib: 0,
            limit: 0,
            base: 0,
        };
        let tss = VmcbSegment {
            selector: 0x18,
            attrib: 0x008b,
            limit: 0x67,
            base: 0,
        };

        self.write_segment(VMCB_SAVE_ES, data)?;
        self.write_segment(VMCB_SAVE_CS, code)?;
        self.write_segment(VMCB_SAVE_SS, data)?;
        self.write_segment(VMCB_SAVE_DS, data)?;
        self.write_segment(VMCB_SAVE_FS, null)?;
        self.write_segment(VMCB_SAVE_GS, null)?;
        self.write_segment(VMCB_SAVE_GDTR, null)?;
        self.write_segment(VMCB_SAVE_LDTR, null)?;
        self.write_segment(VMCB_SAVE_IDTR, null)?;
        self.write_segment(VMCB_SAVE_TR, tss)
    }

    pub fn set_guest_segments_protected_flat32(&mut self) -> Result<(), SvmError> {
        let code = VmcbSegment {
            selector: 0x08,
            attrib: 0x0c9b,
            limit: 0xffff_ffff,
            base: 0,
        };
        let data = VmcbSegment {
            selector: 0x10,
            attrib: 0x0c93,
            limit: 0xffff_ffff,
            base: 0,
        };
        let system_null = VmcbSegment {
            selector: 0,
            attrib: 0,
            limit: 0,
            base: 0,
        };
        let idtr = VmcbSegment {
            selector: 0,
            attrib: 0,
            limit: 0x03ff,
            base: 0,
        };
        let tss = VmcbSegment {
            selector: 0x18,
            attrib: 0x008b,
            limit: 0x67,
            base: 0,
        };

        self.write_segment(VMCB_SAVE_ES, data)?;
        self.write_segment(VMCB_SAVE_CS, code)?;
        self.write_segment(VMCB_SAVE_SS, data)?;
        self.write_segment(VMCB_SAVE_DS, data)?;
        self.write_segment(VMCB_SAVE_FS, data)?;
        self.write_segment(VMCB_SAVE_GS, data)?;
        self.write_segment(VMCB_SAVE_GDTR, system_null)?;
        self.write_segment(VMCB_SAVE_LDTR, system_null)?;
        self.write_segment(VMCB_SAVE_IDTR, idtr)?;
        self.write_segment(VMCB_SAVE_TR, tss)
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

    fn log_smoke_entry_state(&self) -> Result<(), SvmError> {
        crate::serial_println!(
            "[SVM] VMCB entry state: asid={} tlb_ctl={:#x} int_ctl={:#x} nested_ctl={:#x} ncr3={:#x} clean={:#x} iopm={:#x} msrpm={:#x}",
            self.read_u32(VMCB_CONTROL_ASID)?,
            self.read_u8(VMCB_CONTROL_TLB_CONTROL)?,
            self.read_u32(VMCB_CONTROL_INT_CTL)?,
            self.read_u64(VMCB_CONTROL_NP_ENABLE)?,
            self.read_u64(VMCB_CONTROL_N_CR3)?,
            self.read_u32(VMCB_CONTROL_CLEAN_BITS)?,
            self.read_u64(VMCB_CONTROL_IOPM_BASE_PA)?,
            self.read_u64(VMCB_CONTROL_MSRPM_BASE_PA)?
        );
        crate::serial_println!(
            "[SVM] VMCB guest state: rip={:#x} rsp={:#x} rflags={:#x} cr0={:#x} cr3={:#x} cr4={:#x} efer={:#x} cpl={} pat={:#x}",
            self.read_u64(VMCB_SAVE_RIP)?,
            self.read_u64(VMCB_SAVE_RSP)?,
            self.read_u64(VMCB_SAVE_RFLAGS)?,
            self.read_u64(VMCB_SAVE_CR0)?,
            self.read_u64(VMCB_SAVE_CR3)?,
            self.read_u64(VMCB_SAVE_CR4)?,
            self.read_u64(VMCB_SAVE_EFER)?,
            self.read_u8(VMCB_SAVE_CPL)?,
            self.read_u64(VMCB_SAVE_G_PAT)?
        );
        crate::serial_println!(
            "[SVM] VMCB segments: cs={:#x}/{:#x} ds={:#x}/{:#x} ss={:#x}/{:#x} tr={:#x}/{:#x} ldtr={:#x}/{:#x}",
            self.read_u16(VMCB_SAVE_CS)?,
            self.read_u16(VMCB_SAVE_CS + 0x2)?,
            self.read_u16(VMCB_SAVE_DS)?,
            self.read_u16(VMCB_SAVE_DS + 0x2)?,
            self.read_u16(VMCB_SAVE_SS)?,
            self.read_u16(VMCB_SAVE_SS + 0x2)?,
            self.read_u16(VMCB_SAVE_TR)?,
            self.read_u16(VMCB_SAVE_TR + 0x2)?,
            self.read_u16(VMCB_SAVE_LDTR)?,
            self.read_u16(VMCB_SAVE_LDTR + 0x2)?
        );
        Ok(())
    }

    fn write_segment(&mut self, offset: usize, segment: VmcbSegment) -> Result<(), SvmError> {
        self.write_u16(offset, segment.selector)?;
        self.write_u16(offset + 0x2, segment.attrib)?;
        self.write_u32(offset + 0x4, segment.limit)?;
        self.write_u64(offset + 0x8, segment.base)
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

pub fn init_bsp_svm() -> Result<SvmInitReport, SvmError> {
    let caps = init_bsp_probe()?;
    let cpu_id = crate::mm::tlb::cpu_id();
    if cpu_id != 0 {
        return Err(SvmError::NonBootstrapCpu(cpu_id));
    }

    let vm_cr = validate_vm_cr()?;
    let (efer_before, efer_after) = enable_svme()?;

    let mut host = BSP_SVM.lock();
    let hsave = host.ensure_hsave()?;
    crate::serial_println!("[SVM] HSAVE allocated pa={:#x}", hsave.phys.as_u64());
    let vm_hsave_readback = write_vm_hsave_pa(hsave.phys.as_u64())?;

    let mut vmcb = host.ensure_vmcb()?;
    prepare_vmcb_minimal_smoke(&mut vmcb, caps)?;
    host.vmcb = Some(vmcb);
    host.state = SvmInitState::Enabled;

    Ok(SvmInitReport {
        capabilities: caps,
        vm_cr,
        efer_before,
        efer_after,
        hsave_pa: hsave.phys.as_u64(),
        vm_hsave_readback,
        vmcb_pa: vmcb.phys(),
        dry_run_asid: DRY_RUN_ASID,
    })
}

pub fn prepare_vmcb_minimal_smoke(
    vmcb: &mut VmcbPage,
    caps: SvmCapabilities,
) -> Result<(), SvmError> {
    vmcb.zero();
    crate::serial_println!("[SVM] VMCB zeroed");

    vmcb.set_intercepts_basic()?;
    vmcb.set_asid(DRY_RUN_ASID)?;
    vmcb.write_u64(VMCB_CONTROL_IOPM_BASE_PA, 0)?;
    vmcb.write_u64(VMCB_CONTROL_MSRPM_BASE_PA, 0)?;
    vmcb.write_u64(VMCB_CONTROL_TSC_OFFSET, 0)?;
    vmcb.write_u8(VMCB_CONTROL_TLB_CONTROL, 0)?;
    vmcb.set_int_control(SVM_V_INTR_MASKING)?;
    vmcb.write_u64(VMCB_CONTROL_NP_ENABLE, 0)?;
    vmcb.write_u64(VMCB_CONTROL_N_CR3, 0)?;
    if caps.features.vmcb_clean {
        vmcb.write_u32(VMCB_CONTROL_CLEAN_BITS, 0)?;
    }

    let guest_efer = unsafe { read_msr(IA32_EFER) };
    vmcb.set_guest_cr0(unsafe { read_cr0() })?;
    vmcb.set_guest_cr3(unsafe { read_cr3() })?;
    vmcb.set_guest_cr4(unsafe { read_cr4() })?;
    vmcb.set_guest_cpl(0)?;
    vmcb.set_guest_efer(guest_efer)?;
    vmcb.set_guest_rip(DRY_RUN_GUEST_RIP)?;
    vmcb.set_guest_rsp(DRY_RUN_GUEST_RSP)?;
    vmcb.set_guest_rflags(DRY_RUN_GUEST_RFLAGS)?;
    vmcb.set_guest_rax(0)?;
    vmcb.set_guest_cr2(0)?;
    vmcb.set_guest_pat(unsafe { read_msr(IA32_PAT) })?;
    vmcb.set_guest_segments_minimal_flat()?;

    crate::serial_println!("[SVM] VMCB allocated pa={:#x}", vmcb.phys());
    crate::serial_println!("[SVM] VMCB accessors ready");
    crate::serial_println!(
        "[SVM] VMCB dry-run prepared: asid={} rip={:#x} rsp={:#x} npt=false",
        DRY_RUN_ASID,
        DRY_RUN_GUEST_RIP,
        DRY_RUN_GUEST_RSP
    );
    if caps.features.nested_paging {
        crate::serial_println!("[SVM] NPT supported but disabled until 11.6E");
    }
    Ok(())
}

fn prepare_vmcb_synthetic_smoke(
    vmcb: &mut VmcbPage,
    caps: SvmCapabilities,
    guest: &SvmSmokeGuest,
) -> Result<(), SvmError> {
    if !caps.features.nested_paging {
        return Err(SvmError::MissingCapability("nested-paging"));
    }
    if guest.iopm.bytes < 3 * PAGE_SIZE as usize {
        return Err(SvmError::BadBitmap("svm-iopm"));
    }
    if guest.msrpm.bytes < 2 * PAGE_SIZE as usize {
        return Err(SvmError::BadBitmap("svm-msrpm"));
    }

    vmcb.zero();
    crate::serial_println!("[SVM] VMCB zeroed for synthetic smoke");

    vmcb.set_intercepts_basic()?;
    vmcb.set_asid(SMOKE_ASID)?;
    vmcb.set_iopm_base(guest.iopm.phys.as_u64())?;
    vmcb.set_msrpm_base(guest.msrpm.phys.as_u64())?;
    vmcb.write_u64(VMCB_CONTROL_TSC_OFFSET, 0)?;
    vmcb.set_tlb_control(0)?;
    vmcb.set_int_control(0)?;
    vmcb.set_nested_paging(true, guest.npt.ncr3())?;
    if caps.features.vmcb_clean {
        vmcb.write_u32(VMCB_CONTROL_CLEAN_BITS, 0)?;
    }

    vmcb.set_guest_cr0(CR0_PE | CR0_ET | CR0_NE)?;
    vmcb.set_guest_cr3(0)?;
    vmcb.set_guest_cr4(CR4_MCE)?;
    vmcb.set_guest_dr6(DR6_RESET)?;
    vmcb.set_guest_dr7(DR7_RESET)?;
    vmcb.set_guest_cpl(0)?;
    vmcb.set_guest_efer(EFER_SVME)?;
    vmcb.set_guest_rip(SMOKE_GPA_CODE)?;
    vmcb.set_guest_rsp(SMOKE_GUEST_RSP)?;
    vmcb.set_guest_rflags(GUEST_RFLAGS_RESERVED)?;
    vmcb.set_guest_rax(0)?;
    vmcb.set_guest_cr2(0)?;
    vmcb.set_guest_pat(DEFAULT_PAT)?;
    vmcb.set_guest_segments_protected_flat32()?;

    crate::serial_println!(
        "[SVM] VMCB synthetic smoke prepared: asid={} rip={:#x} rsp={:#x} mode=protected32 npt=true ncr3={:#x}",
        SMOKE_ASID,
        SMOKE_GPA_CODE,
        SMOKE_GUEST_RSP,
        guest.npt.ncr3()
    );
    vmcb.log_smoke_entry_state()?;
    Ok(())
}

#[cfg(feature = "hypervisor-smoke")]
pub fn launch_smoke_guest() -> Result<(), SvmError> {
    let report = init_bsp_svm()?;
    crate::serial_println!(
        "[SVM] explicit init complete: efer_before={:#x} efer_after={:#x} hsave={:#x} vmcb={:#x}",
        report.efer_before,
        report.efer_after,
        report.hsave_pa,
        report.vmcb_pa
    );

    let guest = SvmSmokeGuest::new(report.capabilities)?;
    let mut vmcb = {
        let host = BSP_SVM.lock();
        host.vmcb.ok_or(SvmError::MissingCapability("svm-vmcb"))?
    };
    prepare_vmcb_synthetic_smoke(&mut vmcb, report.capabilities, &guest)?;
    run_svm_smoke_guest(&mut vmcb, report.capabilities, report.hsave_pa, &guest)
}

#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_smoke()
-> Result<crate::arch::x86_64::vmx::LinuxGuestSmokeReport, SvmError> {
    let caps = init_bsp_probe()?;
    log_linux_svm_capability_gate(caps);

    if !crate::arch::x86_64::vmx::linux_guest_payload_present() {
        crate::serial_println!(
            "[SVM][LINUX] payload missing: no real bzImage/initramfs linked; VMRUN Linux is not attempted"
        );
        return Ok(svm_linux_payload_missing_report());
    }

    if !caps.features.nested_paging {
        crate::serial_println!("[SVM][LINUX] missing Nested Paging; VMRUN Linux is not attempted");
        return Err(SvmError::MissingCapability("np"));
    }
    if !caps.features.nrips {
        crate::serial_println!("[SVM][LINUX] missing NRIPS; VMRUN Linux is not attempted");
        crate::serial_println!(
            "[SVM][LINUX] run with KVM/nested SVM exposing NRIPS; no TCG byte-advance fallback is allowed for Linux"
        );
        return Err(SvmError::MissingCapability("nrips"));
    }

    let report = init_bsp_svm()?;
    let mut guest = SvmLinuxGuest::new(report.capabilities)?;
    let mut vmcb = {
        let host = BSP_SVM.lock();
        host.vmcb.ok_or(SvmError::MissingCapability("svm-vmcb"))?
    };
    prepare_vmcb_linux_guest(&mut vmcb, report.capabilities, &guest)?;
    run_svm_linux_guest(&mut vmcb, report.capabilities, report.hsave_pa, &mut guest)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn log_linux_svm_capability_gate(caps: SvmCapabilities) {
    crate::serial_println!(
        "[SVM][LINUX] CPUID 0x8000000A gate: np={} nrips={} decode_assist={} asid_count={}",
        caps.features.nested_paging,
        caps.features.nrips,
        caps.features.decode_assists,
        caps.asid_count
    );
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_payload_missing_report() -> crate::arch::x86_64::vmx::LinuxGuestSmokeReport {
    crate::arch::x86_64::vmx::LinuxGuestSmokeReport {
        result: crate::arch::x86_64::vmx::LinuxGuestResult::PayloadMissing,
        payload_present: false,
        vm_entry_attempted: false,
        vm_entry_failed: false,
        uart_output_seen: false,
        linux_version_seen: false,
        init_reached: false,
        guest_panic_seen: false,
        hlt_seen: false,
        exit_count: 0,
        cpuid_exits: 0,
        io_exits: 0,
        msr_exits: 0,
        ept_violations: 0,
        hlt_exits: 0,
        unknown_exits: 0,
        uart_bytes: 0,
        uart_lines: 0,
        failure_reason: 0,
        last_exit_reason: 0,
        first_unsupported_port: 0,
        first_unsupported_msr: 0,
        first_unknown_exit: 0,
    }
}

fn run_svm_smoke_guest(
    vmcb: &mut VmcbPage,
    caps: SvmCapabilities,
    host_save_pa: u64,
    guest: &SvmSmokeGuest,
) -> Result<(), SvmError> {
    let mut frame = SvmExitFrame::zeroed();
    let mut observed = SvmSmokeObserved::default();

    for exit_index in 0..SMOKE_MAX_EXITS {
        vmcb.set_guest_rax(frame.rax)?;
        crate::serial_println!(
            "[SVM] VMRUN enter index={} vmcb={:#x} host_save={:#x}",
            exit_index,
            vmcb.phys(),
            host_save_pa
        );
        let _status = unsafe { svm_vmrun_stub(vmcb.phys(), host_save_pa, &mut frame) };
        frame.rax = vmcb.read_u64(VMCB_SAVE_RAX)?;
        let snapshot = SvmExitSnapshot::read(vmcb)?;
        snapshot.log();

        match snapshot.exitcode {
            SVM_EXIT_CPUID => {
                observed.cpuid = true;
                handle_svm_cpuid_exit(vmcb, guest, &mut frame, snapshot, caps)?;
            }
            SVM_EXIT_IOIO => {
                observed.ioio = true;
                handle_svm_ioio_exit(vmcb, guest, &frame, snapshot, caps)?;
            }
            SVM_EXIT_NPF => {
                observed.npf = true;
                handle_svm_npf_exit(vmcb, guest, snapshot, caps)?;
            }
            SVM_EXIT_HLT => {
                observed.hlt = true;
                guest.verify_smoke_instruction(
                    snapshot.rip,
                    SMOKE_HLT_RIP,
                    SMOKE_HLT_LEN,
                    "hlt",
                )?;
                crate::serial_println!("[SVM] exit HLT rip={:#x}", snapshot.rip);
                if observed.cpuid && observed.ioio && observed.npf {
                    crate::serial_println!("[SVM] VMRUN done");
                    crate::serial_println!(
                        "[SVM] Smoke guest exits observed: CPUID, IOIO, NPF, HLT"
                    );
                    return Ok(());
                }
                crate::serial_println!(
                    "[SVM] HLT before full smoke sequence: cpuid={} ioio={} npf={}",
                    observed.cpuid,
                    observed.ioio,
                    observed.npf
                );
                return Err(SvmError::UnknownExit(snapshot.exitcode));
            }
            SVM_EXIT_SHUTDOWN => {
                crate::serial_println!("[SVM] shutdown exit");
                return Err(SvmError::ShutdownExit);
            }
            SVM_EXIT_INVALID => {
                crate::serial_println!(
                    "[SVM] VMRUN invalid: exitinfo1={:#x} exitinfo2={:#x} rip={:#x} nrip={:#x}",
                    snapshot.exitinfo1,
                    snapshot.exitinfo2,
                    snapshot.rip,
                    snapshot.nrip
                );
                return Err(SvmError::VmrunInvalid);
            }
            exitcode => {
                crate::serial_println!(
                    "[SVM] unknown exit: exitcode={:#x} exitinfo1={:#x} exitinfo2={:#x} rip={:#x} nrip={:#x}",
                    exitcode,
                    snapshot.exitinfo1,
                    snapshot.exitinfo2,
                    snapshot.rip,
                    snapshot.nrip
                );
                return Err(SvmError::UnknownExit(exitcode));
            }
        }
    }

    Err(SvmError::ExitLimitExceeded)
}

fn handle_svm_cpuid_exit(
    vmcb: &mut VmcbPage,
    guest: &SvmSmokeGuest,
    frame: &mut SvmExitFrame,
    snapshot: SvmExitSnapshot,
    caps: SvmCapabilities,
) -> Result<(), SvmError> {
    let leaf = frame.rax as u32;
    let subleaf = frame.rcx as u32;
    let result = core::arch::x86_64::__cpuid_count(leaf, subleaf);
    frame.rax = result.eax as u64;
    frame.rbx = result.ebx as u64;
    frame.rcx = result.ecx as u64;
    frame.rdx = result.edx as u64;
    crate::serial_println!(
        "[SVM] exit CPUID rip={:#x} leaf={:#x} subleaf={:#x} -> eax={:#x} ebx={:#x} ecx={:#x} edx={:#x}",
        snapshot.rip,
        leaf,
        subleaf,
        result.eax,
        result.ebx,
        result.ecx,
        result.edx
    );
    advance_svm_guest_rip_verified(
        vmcb,
        guest,
        snapshot,
        caps,
        SMOKE_CPUID_RIP,
        SMOKE_CPUID_LEN,
        SMOKE_MOV_AL_IMM_RIP,
        "cpuid",
    )
}

fn handle_svm_ioio_exit(
    vmcb: &mut VmcbPage,
    guest: &SvmSmokeGuest,
    frame: &SvmExitFrame,
    snapshot: SvmExitSnapshot,
    caps: SvmCapabilities,
) -> Result<(), SvmError> {
    let io = SvmIoioExit::decode(snapshot.exitinfo1)?;
    let value = io.value_from_rax(frame.rax);
    let printable = if (0x20..=0x7e).contains(&value) {
        value as u8 as char
    } else {
        '.'
    };
    crate::serial_println!(
        "[SVM] exit IOIO port={:#x} input={} size={} string={} rep={} value={:#x} char={}",
        io.port,
        io.is_input,
        io.size,
        io.is_string,
        io.is_rep,
        value,
        printable
    );
    if io.port != SMOKE_IO_PORT || io.is_input || io.is_string || io.is_rep || io.size != 1 {
        return Err(SvmError::UnknownExit(snapshot.exitcode));
    }
    advance_svm_guest_rip_verified(
        vmcb,
        guest,
        snapshot,
        caps,
        SMOKE_IO_RIP,
        SMOKE_IO_LEN,
        SMOKE_NPF_RIP,
        "ioio",
    )
}

fn handle_svm_npf_exit(
    vmcb: &mut VmcbPage,
    guest: &SvmSmokeGuest,
    snapshot: SvmExitSnapshot,
    caps: SvmCapabilities,
) -> Result<(), SvmError> {
    let gpa = snapshot.exitinfo2;
    crate::serial_println!(
        "[SVM] nested page fault gpa={:#x} error={:#x}",
        gpa,
        snapshot.exitinfo1
    );
    if gpa != SMOKE_GPA_UNMAPPED_READ {
        return Err(SvmError::UnknownExit(snapshot.exitcode));
    }
    advance_svm_guest_rip_verified(
        vmcb,
        guest,
        snapshot,
        caps,
        SMOKE_NPF_RIP,
        SMOKE_NPF_LEN,
        SMOKE_HLT_RIP,
        "npf",
    )
}

fn advance_svm_guest_rip_verified(
    vmcb: &mut VmcbPage,
    guest: &SvmSmokeGuest,
    snapshot: SvmExitSnapshot,
    caps: SvmCapabilities,
    expected_rip: u64,
    instr_len: usize,
    fallback_next_rip: u64,
    label: &'static str,
) -> Result<(), SvmError> {
    guest.verify_smoke_instruction(snapshot.rip, expected_rip, instr_len, label)?;

    if caps.features.nrips {
        if snapshot.nrip == 0 || snapshot.nrip == snapshot.rip {
            crate::serial_println!(
                "[SVM] invalid nRIP: rip={:#x} nrip={:#x}",
                snapshot.rip,
                snapshot.nrip
            );
            return Err(SvmError::MissingCapability("nrips"));
        }
        return vmcb.set_guest_rip(snapshot.nrip);
    }

    if snapshot.nrip != 0 && snapshot.nrip != fallback_next_rip {
        crate::serial_println!(
            "[SVM] unexpected nRIP without NRIPS for {}: rip={:#x} nrip={:#x} fallback={:#x}",
            label,
            snapshot.rip,
            snapshot.nrip,
            fallback_next_rip
        );
        return Err(SvmError::MissingCapability("nrips"));
    }

    crate::serial_println!(
        "[SVM] NRIPS unavailable; byte-verified smoke advance {}: rip={:#x} next={:#x}",
        label,
        snapshot.rip,
        fallback_next_rip
    );
    vmcb.set_guest_rip(fallback_next_rip)
}

unsafe fn read_msr(msr: u32) -> u64 {
    let low: u32;
    let high: u32;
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

unsafe fn write_msr(msr: u32, value: u64) {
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

unsafe fn read_cr0() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr0", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

unsafe fn read_cr3() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr3", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

unsafe fn read_cr4() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr4", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

fn enable_svme() -> Result<(u64, u64), SvmError> {
    let before = unsafe { read_msr(IA32_EFER) };
    crate::serial_println!("[SVM] EFER before={:#x}", before);
    if (before & EFER_SVME) == 0 {
        crate::serial_println!("[SVM] enabling EFER.SVME");
        unsafe { write_msr(IA32_EFER, before | EFER_SVME) };
    } else {
        crate::serial_println!("[SVM] EFER.SVME already enabled");
    }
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
    unsafe { write_msr(MSR_VM_HSAVE_PA, phys) };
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
unsafe fn svm_vmrun_stub(vmcb_pa: u64, host_save_pa: u64, frame: *mut SvmExitFrame) -> u64 {
    let status: u64;
    unsafe {
        asm!(
            "push rbx",
            "push rbp",
            "push r12",
            "push r13",
            "push r14",
            "push r15",
            "push rdi",
            "push rsi",
            "push rdx",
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
            ".byte 0x0f, 0x01, 0xd8",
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
        );
    }
    status
}
