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
const VMCB_CONTROL_EVENTINJ: usize = 0x0A8;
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
const VMCB_SAVE_KERNEL_GS_BASE: usize = 0x508;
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
const LINUX_GUEST_PML4_TRACE: bool = false;
const LINUX_FAIL_UNKNOWN_EXIT: u64 = 0x100;
const LINUX_FAIL_BAD_IO: u64 = 0x101;
const LINUX_FAIL_BAD_NPT: u64 = 0x102;
const LINUX_FAIL_MSR: u64 = 0x103;
const LINUX_FAIL_EXIT_LIMIT: u64 = 0x104;
const LINUX_FAIL_UD_BEFORE_VERSION: u64 = 0x105;
const LINUX_FAIL_PRE_VMRUN_STEP: u64 = 0x1170_0000;
const LINUX_GUEST_CONTINUE_AFTER_HLT: bool = false;
const LINUX_FIRST_UNSUPPORTED_NONE: u64 = 0;
const LINUX_FIRST_MARKER_OVERFLOW: u64 = u64::MAX;

fn svm_encode_first_marker(value: u64) -> u64 {
    match value.checked_add(1) {
        Some(marker) => marker,
        None => LINUX_FIRST_MARKER_OVERFLOW,
    }
}
const SVM_LINUX_STEP_BASE_INIT_DONE: u8 = 1;
const SVM_LINUX_STEP_ENTER_PAYLOAD_PREP: u8 = 2;
const SVM_LINUX_STEP_ENTER_NPT_ALLOC: u8 = 8;
const SVM_LINUX_STEP_NPT_ROOT_ALLOCATED: u8 = 9;
const SVM_LINUX_STEP_ENTER_NPT_MAP: u8 = 10;
const SVM_LINUX_STEP_NPT_MAP_OK: u8 = 11;
const SVM_LINUX_STEP_ENTER_VMCB_CONFIG: u8 = 12;
const SVM_LINUX_STEP_VMCB_CONFIG_OK: u8 = 13;
const SVM_LINUX_STEP_ENTER_VMRUN: u8 = 14;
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
const SVM_EXIT_CR14_WRITE: u64 = 0x2e;
const SVM_EXIT_CR15_READ: u64 = 0x2f;
const SVM_EXIT_CR15_WRITE: u64 = 0x30;

const SVM_EXIT_EXCP_BASE: u64 = 0x40;
const SVM_EXIT_EXCP_DB: u64 = SVM_EXIT_EXCP_BASE + 1;
const SVM_EXIT_EXCP_UD: u64 = SVM_EXIT_EXCP_BASE + 6;
const SVM_EXIT_EXCP_DF: u64 = SVM_EXIT_EXCP_BASE + 8;
const SVM_EXIT_EXCP_GP: u64 = SVM_EXIT_EXCP_BASE + 13;
const SVM_EXIT_EXCP_PF: u64 = SVM_EXIT_EXCP_BASE + 14;

const SVM_EXIT_INTR: u64 = 0x60;
const SVM_EXIT_NMI: u64 = 0x61;
const SVM_EXIT_SMI: u64 = 0x62;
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
    BadHostSave,
    BadAsid,
    BadNptRoot,
    BadCr0,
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
    pub debug_loaded_gs_base_before_vmrun: u64,
    pub debug_host_save_pa_used: u64,
    pub debug_guest_vmload_pa_used: u64,
    pub debug_guest_vmrun_pa_used: u64,
    pub debug_guest_vmsave_pa_used: u64,
    pub debug_host_vmload_pa_used: u64,
    pub debug_loaded_fs_base_before_vmrun: u64,
    pub debug_loaded_kernel_gs_base_before_vmrun: u64,
    pub debug_forced_fs: u64,
    pub debug_forced_gs: u64,
    pub debug_forced_kernel_gs: u64,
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
            debug_loaded_gs_base_before_vmrun: 0,
            debug_host_save_pa_used: 0,
            debug_guest_vmload_pa_used: 0,
            debug_guest_vmrun_pa_used: 0,
            debug_guest_vmsave_pa_used: 0,
            debug_host_vmload_pa_used: 0,
            debug_loaded_fs_base_before_vmrun: 0,
            debug_loaded_kernel_gs_base_before_vmrun: 0,
            debug_forced_fs: 0,
            debug_forced_gs: 0,
            debug_forced_kernel_gs: 0,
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

    pub const fn ro() -> Self {
        Self::READ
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
        crate::serial_println!("[SVM] #VMEXIT exitcode={}", self.exitcode);
        crate::serial_println!("[SVM]  exitinfo1={}", self.exitinfo1);
        crate::serial_println!("[SVM]  exitinfo2={}", self.exitinfo2);
        crate::serial_println!("[SVM]  exitintinfo={}", self.exitintinfo);
        crate::serial_println!("[SVM]  rip={}", self.rip);
        crate::serial_println!("[SVM]  nrip={}", self.nrip);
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
        #[cfg(not(feature = "hypervisor-linux-smoke"))]
        {
            crate::serial_println!("[SVM] VMCB allocated pa={:#x}", vmcb.phys());
            crate::serial_println!("[SVM] VMCB zeroed");
        }
        #[cfg(feature = "hypervisor-linux-smoke")]
        {
            crate::serial_println!("[LSVM7]");
        }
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
        let exceptions = (1 << 6) | (1 << 8) | (1 << 13); // Removed (1 << 14) which is #PF
        self.write_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS, exceptions)?;
        crate::serial::serial_write_raw_lit(b"[TC0]\n");
        
        // INSTR1 at 0x00C
        // Bit 18 = CPUID, Bit 24 = HLT, Bit 27 = IOIO, Bit 28 = MSR, Bit 31 = SHUTDOWN
        let instr1 = (1 << 18) | (1 << 24) | (1 << 27) | (1 << 28) | (1 << 31);
        self.write_u32(0x00c, instr1)?;
        
        // INSTR2 at 0x010
        // Bit 0 = VMRUN, Bit 1 = VMMCALL
        self.write_u32(0x010, 1 | 2)?;
        
        // INSTR3 at 0x014
        self.write_u32(0x014, 0)?;
        
        Ok(())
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

    pub fn mark_all_clean_bits_dirty(&mut self) -> Result<(), SvmError> {
        self.write_u32(VMCB_CONTROL_CLEAN_BITS, 0)
    }

    fn log_smoke_entry_state(&self) -> Result<(), SvmError> {
        crate::serial_println!("[SVM] VMCB entry state:");
        crate::serial_println!("[SVM]  asid={}", self.read_u32(VMCB_CONTROL_ASID)?);
        crate::serial_println!("[SVM]  tlb_ctl={}", self.read_u8(VMCB_CONTROL_TLB_CONTROL)?);
        crate::serial_println!("[SVM]  int_ctl={}", self.read_u32(VMCB_CONTROL_INT_CTL)?);
        crate::serial_println!("[SVM]  nested_ctl={}", self.read_u64(VMCB_CONTROL_NP_ENABLE)?);
        crate::serial_println!("[SVM]  ncr3={}", self.read_u64(VMCB_CONTROL_N_CR3)?);
        crate::serial_println!("[SVM]  clean={}", self.read_u32(VMCB_CONTROL_CLEAN_BITS)?);
        crate::serial_println!("[SVM]  iopm={}", self.read_u64(VMCB_CONTROL_IOPM_BASE_PA)?);
        crate::serial_println!("[SVM]  msrpm={}", self.read_u64(VMCB_CONTROL_MSRPM_BASE_PA)?);
        crate::serial_println!("[SVM] VMCB guest state:");
        crate::serial_println!("[SVM]  rip={}", self.read_u64(VMCB_SAVE_RIP)?);
        crate::serial_println!("[SVM]  rsp={}", self.read_u64(VMCB_SAVE_RSP)?);
        crate::serial_println!("[SVM]  rflags={}", self.read_u64(VMCB_SAVE_RFLAGS)?);
        crate::serial_println!("[SVM]  cr0={}", self.read_u64(VMCB_SAVE_CR0)?);
        crate::serial_println!("[SVM]  cr3={}", self.read_u64(VMCB_SAVE_CR3)?);
        crate::serial_println!("[SVM]  cr4={}", self.read_u64(VMCB_SAVE_CR4)?);
        crate::serial_println!("[SVM]  efer={}", self.read_u64(VMCB_SAVE_EFER)?);
        crate::serial_println!("[SVM]  cpl={}", self.read_u8(VMCB_SAVE_CPL)?);
        crate::serial_println!("[SVM]  pat={}", self.read_u64(VMCB_SAVE_G_PAT)?);
        crate::serial_println!("[SVM] VMCB segments:");
        crate::serial_println!("[SVM]  cs={}/{}", self.read_u16(VMCB_SAVE_CS)?, self.read_u16(VMCB_SAVE_CS + 0x2)?);
        crate::serial_println!("[SVM]  ds={}/{}", self.read_u16(VMCB_SAVE_DS)?, self.read_u16(VMCB_SAVE_DS + 0x2)?);
        crate::serial_println!("[SVM]  ss={}/{}", self.read_u16(VMCB_SAVE_SS)?, self.read_u16(VMCB_SAVE_SS + 0x2)?);
        crate::serial_println!("[SVM]  tr={}/{}", self.read_u16(VMCB_SAVE_TR)?, self.read_u16(VMCB_SAVE_TR + 0x2)?);
        crate::serial_println!("[SVM]  ldtr={}/{}", self.read_u16(VMCB_SAVE_LDTR)?, self.read_u16(VMCB_SAVE_LDTR + 0x2)?);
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

    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    {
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
    }
    #[cfg(feature = "hypervisor-linux-smoke")]
    {
        crate::serial_println!("[LSVM0]");
    }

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

    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    {
        crate::serial_println!("[SVM] VM_CR={:#x}", vm_cr.raw);
        crate::serial_println!("[SVM] VM_CR lock={}", vm_cr.locked);
        crate::serial_println!("[SVM] VM_CR svmdis={}", vm_cr.svmdis);
    }

    if vm_cr.svmdis {
        crate::serial_println!("[SVM] disabled by firmware");
        return Err(SvmError::SvmDisabledByBios);
    }

    Ok(vm_cr)
}

pub fn init_bsp_svm() -> Result<SvmInitReport, SvmError> {
    init_bsp_svm_base(true)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn init_bsp_svm_for_linux() -> Result<SvmInitReport, SvmError> {
    init_bsp_svm_base(false)
}

fn init_bsp_svm_base(prepare_dry_run_vmcb: bool) -> Result<SvmInitReport, SvmError> {
    let caps = init_bsp_probe()?;
    let cpu_id = crate::mm::tlb::cpu_id();
    if cpu_id != 0 {
        return Err(SvmError::NonBootstrapCpu(cpu_id));
    }

    let vm_cr = validate_vm_cr()?;
    let (efer_before, efer_after) = enable_svme()?;

    let mut host = BSP_SVM.lock();
    let hsave = host.ensure_hsave()?;
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    crate::serial_println!("[SVM] HSAVE allocated pa={:#x}", hsave.phys.as_u64());
    #[cfg(feature = "hypervisor-linux-smoke")]
    crate::serial_println!("[LSVM2]");
    let vm_hsave_readback = write_vm_hsave_pa(hsave.phys.as_u64())?;

    let mut vmcb = host.ensure_vmcb()?;
    if prepare_dry_run_vmcb {
        prepare_vmcb_minimal_smoke(&mut vmcb, caps)?;
    } else {
        #[cfg(not(feature = "hypervisor-linux-smoke"))]
        crate::serial_println!(
            "[SVM][LINUX] SVM base initialized without dry-run VMCB; Linux path will configure NPT before VMRUN"
        );
        #[cfg(feature = "hypervisor-linux-smoke")]
        crate::serial_println!("[LSVM3]");
    }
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
        dry_run_asid: if prepare_dry_run_vmcb { DRY_RUN_ASID } else { 0 },
    })
}

pub fn prepare_vmcb_minimal_smoke(
    vmcb: &mut VmcbPage,
    caps: SvmCapabilities,
) -> Result<(), SvmError> {
    vmcb.zero();
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    crate::serial_println!("[SVM] VMCB zeroed");
    #[cfg(feature = "hypervisor-linux-smoke")]
    crate::serial_println!("[LSVM4]");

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

    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    {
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
    }
    #[cfg(feature = "hypervisor-linux-smoke")]
    {
        crate::serial_println!("[LSVM8]");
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

    let report = init_bsp_svm_for_linux()?;
    svm_linux_step(SVM_LINUX_STEP_BASE_INIT_DONE, "base init done");
    let mut vmcb = match VmcbPage::new_zeroed() {
        Ok(vmcb) => vmcb,
        Err(e) => {
            let failure = svm_linux_pre_vmrun_error(
                SVM_LINUX_STEP_ENTER_VMCB_CONFIG,
                "VMCB allocation",
                e,
            );
            return Ok(svm_linux_pre_vmrun_failure_report(failure));
        }
    };
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    crate::serial_println!(
        "[SVM][LINUX] entering real SVM Linux path: vmcb={:#x} hsave={:#x}",
        vmcb.phys(),
        report.hsave_pa
    );
    #[cfg(feature = "hypervisor-linux-smoke")]
    crate::serial_println!("[LSVM6]");
    svm_linux_step(
        SVM_LINUX_STEP_ENTER_PAYLOAD_PREP,
        "entering payload preparation",
    );
    let mut guest = match SvmLinuxGuest::new(report.capabilities) {
        Ok(guest) => guest,
        Err(failure) => return Ok(svm_linux_pre_vmrun_failure_report(failure)),
    };
    svm_linux_step(
        SVM_LINUX_STEP_ENTER_VMCB_CONFIG,
        "entering VMCB Linux config",
    );
    if let Err(err) = prepare_vmcb_linux_guest(&mut vmcb, report.capabilities, &guest) {
        let failure =
            svm_linux_pre_vmrun_error(SVM_LINUX_STEP_ENTER_VMCB_CONFIG, "VMCB Linux config", err);
        return Ok(svm_linux_pre_vmrun_failure_report(failure));
    }
    svm_linux_step(SVM_LINUX_STEP_VMCB_CONFIG_OK, "VMCB Linux config OK");
    run_svm_linux_guest(&mut vmcb, report.capabilities, report.hsave_pa, &mut guest)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn log_linux_svm_capability_gate(caps: SvmCapabilities) {
    // Suppress CPUID formatting overhead to prevent QEMU timeout
    crate::serial_println!("[LSVM9]");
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
        ud_exits: 0,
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

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy)]
struct SvmLinuxPreVmrunError {
    step: u8,
    err: SvmError,
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_step(step: u8, message: &'static str) {
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    crate::serial_println!("[SVM][LINUX][step {}] {}", step, message);
    #[cfg(feature = "hypervisor-linux-smoke")]
    {
        if step == 1 { crate::serial_println!("[L1]"); }
        else if step == 2 { crate::serial_println!("[L2]"); }
        else { crate::serial_println!("[LSVM_STEP]"); }
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_pre_vmrun_error(
    step: u8,
    name: &'static str,
    err: SvmError,
) -> SvmLinuxPreVmrunError {
    crate::serial_println!(
        "[SVM][LINUX][step {}] {} failed before VMRUN: {:?}",
        step,
        name,
        err
    );
    SvmLinuxPreVmrunError { step, err }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_error_marker(err: SvmError) -> u64 {
    match err {
        SvmError::UnsupportedCpu => 0x01,
        SvmError::MissingCapability(_) => 0x02,
        SvmError::SvmDisabledByBios => 0x03,
        SvmError::NonBootstrapCpu(_) => 0x04,
        SvmError::OutOfMemory(_) => 0x05,
        SvmError::BadAlignment(_) => 0x06,
        SvmError::BadBitmap(_) => 0x07,
        SvmError::GuestCodeTooLarge => 0x08,
        SvmError::MsrReadbackFailed(_) => 0x09,
        SvmError::VmcbOffsetOutOfRange(_) => 0x0a,
        SvmError::Npt(_) => 0x0b,
        SvmError::UnexpectedNptTranslation => 0x0c,
        SvmError::UnexpectedSmokeInstruction(_) => 0x0d,
        SvmError::ExitLimitExceeded => 0x0e,
        SvmError::VmrunInvalid => 0x0f,
        SvmError::UnknownExit(_) => 0x10,
        SvmError::ShutdownExit => 0x11,
        SvmError::VmrunNotImplemented => 0x12,
        SvmError::NotImplemented(_) => 0x13,
        SvmError::LinuxPrep(_) => 0x14,
        SvmError::BadHostSave => 0x15,
        SvmError::BadAsid => 0x16,
        SvmError::BadNptRoot => 0x17,
        SvmError::BadCr0 => 0x18,
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_pre_vmrun_failure_report(
    failure: SvmLinuxPreVmrunError,
) -> crate::arch::x86_64::vmx::LinuxGuestSmokeReport {
    crate::serial_println!(
        "[SVM][LINUX] pre-VMRUN failure report: step={} failure_reason={:#x} error_marker={:#x} attempted=false",
        failure.step,
        LINUX_FAIL_PRE_VMRUN_STEP | failure.step as u64,
        svm_linux_error_marker(failure.err)
    );
    crate::arch::x86_64::vmx::LinuxGuestSmokeReport {
        result: crate::arch::x86_64::vmx::LinuxGuestResult::Stopped,
        payload_present: true,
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
        ud_exits: 0,
        unknown_exits: 0,
        uart_bytes: 0,
        uart_lines: 0,
        failure_reason: LINUX_FAIL_PRE_VMRUN_STEP | failure.step as u64,
        last_exit_reason: svm_linux_error_marker(failure.err),
        first_unsupported_port: 0,
        first_unsupported_msr: 0,
        first_unknown_exit: 0,
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy, Default)]
struct SvmLinuxUartEvent {
    byte_emitted: bool,
    line_flushed: bool,
    linux_version_seen: bool,
    init_reached: bool,
    panic_seen: bool,
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug)]
struct SvmLinuxUart {
    rbr: u8,
    thr: u8,
    ier: u8,
    iir: u8,
    fcr: u8,
    lcr: u8,
    mcr: u8,
    lsr: u8,
    msr: u8,
    scr: u8,
    dll: u8,
    dlm: u8,
    line_buffer: [u8; UART_LINE_BUFFER_SIZE],
    line_len: usize,
    saw_output: bool,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxUart {
    const fn new() -> Self {
        Self {
            rbr: 0,
            thr: 0,
            ier: 0,
            iir: UART_IIR_NO_INTERRUPT,
            fcr: 0,
            lcr: 0,
            mcr: 0,
            lsr: UART_LSR_THRE | UART_LSR_TEMT,
            msr: 0,
            scr: 0,
            dll: 0,
            dlm: 0,
            line_buffer: [0; UART_LINE_BUFFER_SIZE],
            line_len: 0,
            saw_output: false,
        }
    }

    fn has_output(&self) -> bool {
        self.saw_output
    }

    fn read(&mut self, offset: u16) -> u8 {
        if self.dlab_enabled() {
            match offset {
                UART_RBR_THR_DLL => return self.dll,
                UART_IER_DLM => return self.dlm,
                _ => {}
            }
        }

        match offset {
            UART_RBR_THR_DLL => self.rbr,
            UART_IER_DLM => self.ier,
            UART_IIR_FCR => self.iir | UART_IIR_NO_INTERRUPT,
            UART_LCR => self.lcr,
            UART_MCR => self.mcr,
            UART_LSR_OFFSET => self.lsr | UART_LSR_THRE | UART_LSR_TEMT,
            UART_MSR => self.msr,
            UART_SCR => self.scr,
            _ => 0,
        }
    }

    fn write(&mut self, offset: u16, value: u8) -> SvmLinuxUartEvent {
        if self.dlab_enabled() {
            match offset {
                UART_RBR_THR_DLL => {
                    self.dll = value;
                    self.log_divisor();
                    return SvmLinuxUartEvent::default();
                }
                UART_IER_DLM => {
                    self.dlm = value;
                    self.log_divisor();
                    return SvmLinuxUartEvent::default();
                }
                _ => {}
            }
        }

        match offset {
            UART_RBR_THR_DLL => self.write_thr(value),
            UART_IER_DLM => {
                self.ier = value;
                SvmLinuxUartEvent::default()
            }
            UART_IIR_FCR => {
                self.fcr = value;
                SvmLinuxUartEvent::default()
            }
            UART_LCR => {
                self.lcr = value;
                SvmLinuxUartEvent::default()
            }
            UART_MCR => {
                self.mcr = value;
                SvmLinuxUartEvent::default()
            }
            UART_SCR => {
                self.scr = value;
                SvmLinuxUartEvent::default()
            }
            _ => SvmLinuxUartEvent::default(),
        }
    }

    fn dlab_enabled(&self) -> bool {
        (self.lcr & UART_LCR_DLAB) != 0
    }

    fn log_divisor(&self) {
        let divisor = ((self.dlm as u16) << 8) | self.dll as u16;
        if divisor != 0 {
            crate::serial_println!(
                "[SVM][UART] configured divisor {} baud {}",
                divisor,
                115_200u32 / divisor as u32
            );
        }
    }

    fn write_thr(&mut self, value: u8) -> SvmLinuxUartEvent {
        self.thr = value;
        self.lsr |= UART_LSR_THRE | UART_LSR_TEMT;
        self.saw_output = true;

        let mut event = SvmLinuxUartEvent {
            byte_emitted: true,
            ..SvmLinuxUartEvent::default()
        };
        match value {
            b'\n' => event.merge(self.flush_line()),
            b'\r' => {}
            b'\t' | 0x20..=0x7e => self.push_printable(value),
            _ => {
                event.merge(self.flush_line());
                crate::serial_println!("[SVM][UART][byte] {:#04x}", value);
            }
        }
        event
    }

    fn push_printable(&mut self, value: u8) {
        if self.line_len == self.line_buffer.len() {
            self.flush_line();
        }
        self.line_buffer[self.line_len] = value;
        self.line_len += 1;
    }

    fn flush_line(&mut self) -> SvmLinuxUartEvent {
        if self.line_len == 0 {
            return SvmLinuxUartEvent::default();
        }
        let event = SvmLinuxUartEvent {
            byte_emitted: false,
            line_flushed: true,
            linux_version_seen: self.line_contains(LINUX_VERSION_MARKER),
            init_reached: self.line_contains(LINUX_INIT_MARKER),
            panic_seen: self.line_contains(LINUX_PANIC_MARKER)
                || self.line_contains(LINUX_OOPS_MARKER),
        };
        {
            let serial = &mut *crate::serial::SERIAL.lock();
            serial.write_string("[SVM][UART] ");
            for byte in &self.line_buffer[..self.line_len] {
                serial.write_byte(*byte);
            }
            serial.write_byte(b'\n');
        }
        self.line_len = 0;
        event
    }

    fn line_contains(&self, needle: &[u8]) -> bool {
        if needle.is_empty() || self.line_len < needle.len() {
            return false;
        }
        let max_start = self.line_len - needle.len();
        let mut start = 0;
        while start <= max_start {
            if &self.line_buffer[start..start + needle.len()] == needle {
                return true;
            }
            start += 1;
        }
        false
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxUartEvent {
    fn merge(&mut self, other: Self) {
        self.byte_emitted |= other.byte_emitted;
        self.line_flushed |= other.line_flushed;
        self.linux_version_seen |= other.linux_version_seen;
        self.init_reached |= other.init_reached;
        self.panic_seen |= other.panic_seen;
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy)]
struct SvmLinuxPioState {
    pic1_mask: u8,
    pic2_mask: u8,
    pit_command: u8,
    pit_channel: [u8; 3],
    cmos_index: u8,
    pci_config_address: u32,
    ps2_command: u8,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxPioState {
    const fn new() -> Self {
        Self {
            pic1_mask: 0xff,
            pic2_mask: 0xff,
            pit_command: 0,
            pit_channel: [0; 3],
            cmos_index: 0,
            pci_config_address: 0,
            ps2_command: 0,
        }
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy)]
struct SvmLinuxMsrState {
    efer: u64,
    fs_base: u64,
    gs_base: u64,
    kernel_gs_base: u64,
    apic_base: u64,
    pat: u64,
    misc_enable: u64,
    tsc_aux: u64,
    star: u64,
    lstar: u64,
    cstar: u64,
    sfmask: u64,
    sysenter_cs: u64,
    sysenter_esp: u64,
    sysenter_eip: u64,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxMsrState {
    const fn new() -> Self {
        Self {
            efer: 0,
            fs_base: 0,
            gs_base: 0,
            kernel_gs_base: 0,
            apic_base: 0,
            pat: DEFAULT_PAT,
            misc_enable: 0,
            tsc_aux: 0,
            star: 0,
            lstar: 0,
            cstar: 0,
            sfmask: 0,
            sysenter_cs: 0,
            sysenter_esp: 0,
            sysenter_eip: 0,
        }
    }

    fn sync_to_vmcb(&self, vmcb: &mut VmcbPage) {
        let _ = vmcb.write_u64(VMCB_SAVE_FS + 0x8, self.fs_base);
        let _ = vmcb.write_u64(VMCB_SAVE_GS + 0x8, self.gs_base);
        let _ = vmcb.write_u64(VMCB_SAVE_KERNEL_GS_BASE, self.kernel_gs_base);
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug)]
struct SvmLinuxGuest {
    prepared: crate::arch::x86_64::vmx::PreparedLinuxGuest,
    iopm: SvmPage,
    msrpm: SvmPage,
    npt: Npt,
    uart: SvmLinuxUart,
    pio: SvmLinuxPioState,
    msrs: SvmLinuxMsrState,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxGuest {
    fn new(caps: SvmCapabilities) -> Result<Self, SvmLinuxPreVmrunError> {
        if !caps.features.nested_paging {
            return Err(svm_linux_pre_vmrun_error(
                SVM_LINUX_STEP_ENTER_PAYLOAD_PREP,
                "Nested Paging capability check",
                SvmError::MissingCapability("np"),
            ));
        }
        if caps.asid_count < LINUX_ASID {
            return Err(svm_linux_pre_vmrun_error(
                SVM_LINUX_STEP_ENTER_PAYLOAD_PREP,
                "SVM ASID capability check",
                SvmError::MissingCapability("svm linux asid"),
            ));
        }

        let iopm = match SvmPage::new_zeroed_order("svm-linux-iopm", IOPM_ORDER) {
            Ok(iopm) => iopm,
            Err(err) => {
                return Err(svm_linux_pre_vmrun_error(
                    SVM_LINUX_STEP_ENTER_PAYLOAD_PREP,
                    "SVM Linux IOPM allocation",
                    err,
                ));
            }
        };
        iopm.fill(0xff);
        let msrpm = match SvmPage::new_zeroed_order("svm-linux-msrpm", MSRPM_ORDER) {
            Ok(msrpm) => msrpm,
            Err(err) => {
                return Err(svm_linux_pre_vmrun_error(
                    SVM_LINUX_STEP_ENTER_PAYLOAD_PREP,
                    "SVM Linux MSRPM allocation",
                    err,
                ));
            }
        };
        msrpm.fill(0xff);

        #[cfg(not(feature = "hypervisor-linux-smoke"))]
        crate::serial_println!("[SVM][LINUX][step 2] entering PreparedLinuxGuest build via vmx backend");
        #[cfg(feature = "hypervisor-linux-smoke")]
        crate::serial_println!("[L2B]");
        
        let prepared = match crate::arch::x86_64::vmx::prepare_real_linux_guest_for_svm_backend() {
            Ok(prepared) => {
                #[cfg(not(feature = "hypervisor-linux-smoke"))]
                crate::serial_println!("[SVM][LINUX][step 2] PreparedLinuxGuest build OK");
                #[cfg(feature = "hypervisor-linux-smoke")]
                crate::serial_println!("[L2C]");
                
                prepared
            }
            Err(err) => {
                return Err(svm_linux_pre_vmrun_error(
                    SVM_LINUX_STEP_ENTER_PAYLOAD_PREP,
                    "PreparedLinuxGuest creation",
                    SvmError::LinuxPrep(err),
                ));
            }
        };
        let layout = prepared.layout();
        svm_linux_step(SVM_LINUX_STEP_ENTER_NPT_ALLOC, "entering NPT allocation");
        let mut npt = match Npt::new() {
            Ok(npt) => npt,
            Err(err) => {
                return Err(svm_linux_pre_vmrun_error(
                    SVM_LINUX_STEP_ENTER_NPT_ALLOC,
                    "NPT root allocation",
                    SvmError::Npt(err),
                ));
            }
        };
        crate::serial_println!("[SVM][LINUX][step 9] NPT root allocated");
        crate::serial_println!("[SVM][LINUX] nCR3={}", npt.ncr3());
        svm_linux_step(SVM_LINUX_STEP_ENTER_NPT_MAP, "entering NPT map GuestMemory");
        if let Err(err) = prepared.map_all_svm_npt(&mut npt) {
            return Err(svm_linux_pre_vmrun_error(
                SVM_LINUX_STEP_ENTER_NPT_MAP,
                "NPT map GuestMemory",
                SvmError::Npt(err),
            ));
        }
        crate::serial_println!("[SVM][LINUX][step 11] NPT map OK");
        if npt.translate(0).is_none()
            || npt.translate(layout.ram_bytes - PAGE_SIZE).is_none()
            || npt.translate(layout.ram_bytes).is_some()
        {
            return Err(svm_linux_pre_vmrun_error(
                SVM_LINUX_STEP_NPT_MAP_OK,
                "NPT translation validation",
                SvmError::UnexpectedNptTranslation,
            ));
        }

        crate::serial_println!("[SVM][LINUX] NPT validated OK");
        crate::serial_println!("[SVM][LINUX] payload ready");
        crate::serial_println!("[SVM][LINUX] boot_params={}", layout.boot_params_gpa);
        crate::serial_println!("[SVM][LINUX] kernel_gpa={}", layout.kernel_gpa);
        crate::serial_println!("[SVM][LINUX] kernel_size={}", layout.kernel_size);
        crate::serial_println!("[SVM][LINUX] initramfs_size={}", layout.initramfs_size);

        Ok(Self {
            prepared,
            iopm,
            msrpm,
            npt,
            uart: SvmLinuxUart::new(),
            pio: SvmLinuxPioState::new(),
            msrs: SvmLinuxMsrState::new(),
        })
    }

    fn layout(&self) -> crate::arch::x86_64::vmx::LinuxGuestLayout {
        self.prepared.layout()
    }

    fn emulate_pio(&mut self, io: SvmIoioExit, frame: &mut SvmExitFrame) -> bool {
        match io.port {
            PIC1_CMD | PIC2_CMD if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, 0);
                }
                true
            }
            PIC1_DATA if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pic1_mask as u32);
                } else {
                    self.pio.pic1_mask = io.value_from_rax(frame.rax) as u8;
                }
                true
            }
            PIC2_DATA if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pic2_mask as u32);
                } else {
                    self.pio.pic2_mask = io.value_from_rax(frame.rax) as u8;
                }
                true
            }
            PIT_CH0..=PIT_CH2 if io.size == 1 => {
                let channel = (io.port - PIT_CH0) as usize;
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pit_channel[channel] as u32);
                } else {
                    self.pio.pit_channel[channel] = io.value_from_rax(frame.rax) as u8;
                }
                true
            }
            PIT_CMD if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pit_command as u32);
                } else {
                    self.pio.pit_command = io.value_from_rax(frame.rax) as u8;
                }
                true
            }
            CMOS_INDEX if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.cmos_index as u32);
                } else {
                    self.pio.cmos_index = io.value_from_rax(frame.rax) as u8 & 0x7f;
                }
                true
            }
            CMOS_DATA if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, svm_cmos_value(self.pio.cmos_index) as u32);
                }
                true
            }
            PS2_DATA if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, 0);
                }
                true
            }
            PS2_STATUS_CMD if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, 0);
                } else {
                    self.pio.ps2_command = io.value_from_rax(frame.rax) as u8;
                }
                true
            }
            PCI_CONFIG_ADDRESS if io.size == 4 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pci_config_address);
                } else {
                    self.pio.pci_config_address = io.value_from_rax(frame.rax);
                }
                true
            }
            PCI_CONFIG_DATA_FIRST..=PCI_CONFIG_DATA_LAST
                if io.size == 1 || io.size == 2 || io.size == 4 =>
            {
                if io.is_input {
                    io.write_rax(&mut frame.rax, svm_pci_config_absent_value(io.size));
                }
                true
            }
            _ => false,
        }
    }

    fn read_msr(&self, msr: u32) -> Option<u64> {
        if svm_is_mtrr_msr(msr) {
            return Some(0);
        }
        match msr {
            IA32_EFER => Some(self.msrs.efer),
            IA32_FS_BASE => Some(self.msrs.fs_base),
            IA32_GS_BASE => Some(self.msrs.gs_base),
            IA32_KERNEL_GS_BASE => Some(self.msrs.kernel_gs_base),
            IA32_APIC_BASE => Some(self.msrs.apic_base),
            IA32_PAT => Some(self.msrs.pat),
            IA32_TSC => Some(unsafe { read_tsc() }),
            IA32_MISC_ENABLE => Some(self.msrs.misc_enable),
            IA32_TSC_AUX => Some(self.msrs.tsc_aux),
            IA32_STAR => Some(self.msrs.star),
            IA32_LSTAR => Some(self.msrs.lstar),
            IA32_CSTAR => Some(self.msrs.cstar),
            IA32_SFMASK => Some(self.msrs.sfmask),
            IA32_SYSENTER_CS => Some(self.msrs.sysenter_cs),
            IA32_SYSENTER_ESP => Some(self.msrs.sysenter_esp),
            IA32_SYSENTER_EIP => Some(self.msrs.sysenter_eip),
            _ => None,
        }
    }

    fn write_msr(&mut self, vmcb: &mut VmcbPage, msr: u32, value: u64) -> bool {
        if svm_is_mtrr_msr(msr) {
            return true;
        }
        match msr {
            IA32_EFER => {
                crate::serial::serial_write_raw_lit(b"[TF2]\n");
                let allowed = EFER_SCE | EFER_LME | EFER_NXE;
                if (value & !(allowed | EFER_LMA)) != 0 || (value & EFER_LMA) != 0 {
                    return false;
                }
                self.msrs.efer = value & allowed;
                let current_efer = vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0);
                let runtime_lma = current_efer & EFER_LMA;
                let desired = self.msrs.efer | EFER_SVME | runtime_lma;
                vmcb.write_u64(VMCB_SAVE_EFER, desired).is_ok()
            }
            IA32_FS_BASE => {
                crate::serial::serial_write_raw_lit(b"[TE1]\n");
                self.msrs.fs_base = value;
                vmcb.write_u64(VMCB_SAVE_FS + 0x8, value).is_ok()
            }
            IA32_GS_BASE => {
                crate::serial::serial_write_raw_lit(b"[TE2]\n");
                let gs_before = vmcb.read_u64(VMCB_SAVE_GS + 0x8).unwrap_or(0);
                self.msrs.gs_base = value;
                let res = vmcb.write_u64(VMCB_SAVE_GS + 0x8, value).is_ok();
                let gs_after = vmcb.read_u64(VMCB_SAVE_GS + 0x8).unwrap_or(0);
                crate::serial_println!("[TE2R] value={:#x} before={:#x} after={:#x} offset={:#x}", value, gs_before, gs_after, VMCB_SAVE_GS + 0x8);
                res
            }
            IA32_KERNEL_GS_BASE => {
                crate::serial::serial_write_raw_lit(b"[TE3]\n");
                self.msrs.kernel_gs_base = value;
                vmcb.write_u64(VMCB_SAVE_KERNEL_GS_BASE, value).is_ok()
            }
            IA32_APIC_BASE => {
                if (value & (1 << 11)) != 0 {
                    return false;
                }
                self.msrs.apic_base = value;
                true
            }
            IA32_PAT => {
                self.msrs.pat = value;
                vmcb.set_guest_pat(value).is_ok()
            }
            IA32_TSC => true,
            IA32_MISC_ENABLE => {
                self.msrs.misc_enable = value;
                true
            }
            IA32_TSC_AUX => {
                self.msrs.tsc_aux = value;
                true
            }
            IA32_STAR => {
                self.msrs.star = value;
                true
            }
            IA32_LSTAR => {
                self.msrs.lstar = value;
                true
            }
            IA32_CSTAR => {
                self.msrs.cstar = value;
                true
            }
            IA32_SFMASK => {
                self.msrs.sfmask = value;
                true
            }
            IA32_SYSENTER_CS => {
                self.msrs.sysenter_cs = value;
                true
            }
            IA32_SYSENTER_ESP => {
                self.msrs.sysenter_esp = value;
                true
            }
            IA32_SYSENTER_EIP => {
                self.msrs.sysenter_eip = value;
                true
            }
            _ => false,
        }
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Copy, Clone, Debug, Default)]
struct ExitEvent {
    kind: u8, // 1=CPUID, 2=IO, 3=MSR, 4=EXIT
    info1: u64,
    info2: u64,
    rip: u64,
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug)]
struct SvmLinuxRunState {
    payload_present: bool,
    vm_entry_attempted: bool,
    vm_entry_failed: bool,
    uart_output_seen: bool,
    linux_version_seen: bool,
    init_reached: bool,
    guest_panic_seen: bool,
    hlt_seen: bool,
    exit_count: u64,
    cpuid_exits: u64,
    io_exits: u64,
    msr_exits: u64,
    ept_violations: u64,
    hlt_exits: u64,
    ud_exits: u64,
    unknown_exits: u64,
    uart_bytes: u64,
    uart_lines: u64,
    failure_reason: u64,
    last_exit_reason: u64,
    first_unsupported_port: u64,
    first_unsupported_msr: u64,
    first_unknown_exit: u64,
    pml4_watch_armed: bool,
    pml4_watch_single_step_pending: bool,
    pml4_watch_original_tf: bool,
    pml4_watch_hit_count: u32,
    pci_cfg_addr: u32,
    pci_cfg_addr_valid: bool,
    pci_cfg_read_count: u64,
    pci_cfg_write_count: u64,
    pml4_diff_single_step_active: bool,
    pml4_diff_step_count: u32,
    pml4_diff_max_steps: u32,
    pml4_diff_ring_pre_rip: [u64; 16],
    pml4_diff_ring_post_rip: [u64; 16],
    pml4_diff_ring_pre_bytes: [[u8; 16]; 16],
    pml4_diff_ring_pre_gprs: [[u64; 5]; 16], // rax, rcx, rdi, rsi, rsp
    pml4_diff_ring_post_gprs: [[u64; 5]; 16], // rax, rcx, rdi, rsi, rsp
    pml4_diff_ring_idx: usize,
    pml4_diff_last_rip: u64,
    pml4_diff_last_bytes: [u8; 16],
    pml4_diff_last_gprs: [u64; 5],
    targeted_pml4_write_armed: bool,
    last_pml4_0: u64,
    last_pml4_1: u64,
    last_pml4_273: u64,
    last_pml4_511: u64,
    legacy_port61_state: u8,
    legacy_port61_read_count: u64,
    legacy_port61_write_count: u64,
    legacy_port61_toggle: bool,
    // PIT Channel 2 (0x42/0x43) stateful emulator
    pit2_reload: u16,
    pit2_counter: u16,
    pit2_mode: u8,
    pit2_access_mode: u8,   // 1=lo, 2=hi, 3=lo/hi
    pit2_write_phase: u8,   // 0=lo next, 1=hi next (for access_mode=3)
    pit2_read_phase: u8,    // 0=lo next, 1=hi next
    pit2_latched_counter: u16,
    pit2_latched_valid: bool,
    pit2_gate: bool,
    pit2_out: bool,
    pit2_read_count: u64,
    pit2_write_count: u64,
    pit_cmd_count: u64,
    exit_history: [ExitEvent; 32],
    exit_history_idx: usize,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxRunState {
    const fn new(payload_present: bool, vm_entry_attempted: bool) -> Self {
        Self {
            payload_present,
            vm_entry_attempted,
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
            ud_exits: 0,
            unknown_exits: 0,
            uart_bytes: 0,
            uart_lines: 0,
            failure_reason: 0,
            last_exit_reason: 0,
            first_unsupported_port: LINUX_FIRST_UNSUPPORTED_NONE,
            first_unsupported_msr: LINUX_FIRST_UNSUPPORTED_NONE,
            first_unknown_exit: LINUX_FIRST_UNSUPPORTED_NONE,
            pml4_watch_armed: false,
            pml4_watch_single_step_pending: false,
            pml4_watch_original_tf: false,
            pml4_watch_hit_count: 0,
            pci_cfg_addr: 0,
            pci_cfg_addr_valid: false,
            pci_cfg_read_count: 0,
            pci_cfg_write_count: 0,
            pml4_diff_single_step_active: false,
            pml4_diff_step_count: 0,
            pml4_diff_max_steps: 1024,
            pml4_diff_ring_pre_rip: [0; 16],
            pml4_diff_ring_post_rip: [0; 16],
            pml4_diff_ring_pre_bytes: [[0; 16]; 16],
            pml4_diff_ring_pre_gprs: [[0; 5]; 16],
            pml4_diff_ring_post_gprs: [[0; 5]; 16],
            pml4_diff_ring_idx: 0,
            pml4_diff_last_rip: 0,
            pml4_diff_last_bytes: [0; 16],
            pml4_diff_last_gprs: [0; 5],
            targeted_pml4_write_armed: false,
            last_pml4_0: 0,
            last_pml4_1: 0,
            last_pml4_273: 0,
            last_pml4_511: 0,
            legacy_port61_state: 0,
            legacy_port61_read_count: 0,
            legacy_port61_write_count: 0,
            legacy_port61_toggle: false,
            pit2_reload: 0,
            pit2_counter: 0xffff,
            pit2_mode: 0,
            pit2_access_mode: 3,
            pit2_write_phase: 0,
            pit2_read_phase: 0,
            pit2_latched_counter: 0,
            pit2_latched_valid: false,
            pit2_gate: false,
            pit2_out: false,
            pit2_read_count: 0,
            pit2_write_count: 0,
            pit_cmd_count: 0,
            exit_history: [ExitEvent { kind: 0, info1: 0, info2: 0, rip: 0 }; 32],
            exit_history_idx: 0,
        }
    }

    fn record_exit(&mut self, exitcode: u64) {
        self.exit_count += 1;
        self.last_exit_reason = exitcode;
        match exitcode {
            SVM_EXIT_CPUID => self.cpuid_exits += 1,
            SVM_EXIT_IOIO => self.io_exits += 1,
            SVM_EXIT_MSR => self.msr_exits += 1,
            SVM_EXIT_NPF => self.ept_violations += 1,
            SVM_EXIT_HLT => self.hlt_exits += 1,
            _ => {
                self.unknown_exits += 1;
                self.record_first_unknown_exit(exitcode);
            }
        }
    }
    
    fn record_exit_event(&mut self, kind: u8, info1: u64, info2: u64, rip: u64) {
        self.exit_history[self.exit_history_idx] = ExitEvent { kind, info1, info2, rip };
        self.exit_history_idx = (self.exit_history_idx + 1) % 32;
    }

    fn record_uart_event(&mut self, had_output: bool, has_output: bool, event: SvmLinuxUartEvent) {
        if event.byte_emitted {
            self.uart_bytes += 1;
        }
        if event.line_flushed {
            self.uart_lines += 1;
        }
        self.linux_version_seen |= event.linux_version_seen;
        self.init_reached |= event.init_reached;
        self.guest_panic_seen |= event.panic_seen;
        if !had_output && has_output {
            self.uart_output_seen = true;
        }
    }

    fn fail(&mut self, reason: u64) {
        if self.failure_reason == 0 {
            self.failure_reason = reason;
        }
    }

    fn record_first_unsupported_port(&mut self, port: u16) {
        if self.first_unsupported_port == LINUX_FIRST_UNSUPPORTED_NONE {
            self.first_unsupported_port = svm_encode_first_marker(port as u64);
        }
    }

    fn record_first_unsupported_msr(&mut self, msr: u32) {
        if self.first_unsupported_msr == LINUX_FIRST_UNSUPPORTED_NONE {
            self.first_unsupported_msr = svm_encode_first_marker(msr as u64);
        }
    }

    fn record_first_unknown_exit(&mut self, exitcode: u64) {
        crate::serial::serial_write_raw_lit(b"[AA4]\n");
        if self.first_unknown_exit == LINUX_FIRST_UNSUPPORTED_NONE {
            self.first_unknown_exit = svm_encode_first_marker(exitcode);
        }
        crate::serial::serial_write_raw_lit(b"[AA5]\n");
    }

    fn report(&self) -> crate::arch::x86_64::vmx::LinuxGuestSmokeReport {
        crate::arch::x86_64::vmx::LinuxGuestSmokeReport {
            result: self.result(),
            payload_present: self.payload_present,
            vm_entry_attempted: self.vm_entry_attempted,
            vm_entry_failed: self.vm_entry_failed,
            uart_output_seen: self.uart_output_seen,
            linux_version_seen: self.linux_version_seen,
            init_reached: self.init_reached,
            guest_panic_seen: self.guest_panic_seen,
            hlt_seen: self.hlt_seen,
            exit_count: self.exit_count,
            cpuid_exits: self.cpuid_exits,
            io_exits: self.io_exits,
            msr_exits: self.msr_exits,
            ept_violations: self.ept_violations,
            hlt_exits: self.hlt_exits,
            ud_exits: self.ud_exits,
            unknown_exits: self.unknown_exits,
            uart_bytes: self.uart_bytes,
            uart_lines: self.uart_lines,
            failure_reason: self.failure_reason,
            last_exit_reason: self.last_exit_reason,
            first_unsupported_port: svm_decode_first_marker(self.first_unsupported_port),
            first_unsupported_msr: svm_decode_first_marker(self.first_unsupported_msr),
            first_unknown_exit: svm_decode_first_marker(self.first_unknown_exit),
        }
    }

    fn result(&self) -> crate::arch::x86_64::vmx::LinuxGuestResult {
        use crate::arch::x86_64::vmx::LinuxGuestResult;

        if !self.payload_present {
            return LinuxGuestResult::PayloadMissing;
        }
        if self.vm_entry_failed {
            return LinuxGuestResult::VmEntryFailure;
        }
        if self.init_reached {
            return LinuxGuestResult::InitReached;
        }
        if self.guest_panic_seen {
            return LinuxGuestResult::GuestPanic;
        }
        match self.failure_reason {
            LINUX_FAIL_EXIT_LIMIT => LinuxGuestResult::ExitLimitReached,
            LINUX_FAIL_BAD_NPT => LinuxGuestResult::EptViolation,
            LINUX_FAIL_MSR => LinuxGuestResult::UnsupportedMsr,
            LINUX_FAIL_BAD_IO => LinuxGuestResult::UnsupportedPort,
            LINUX_FAIL_UD_BEFORE_VERSION => LinuxGuestResult::UdBeforeLinuxVersion,
            LINUX_FAIL_UNKNOWN_EXIT => LinuxGuestResult::UnknownExit,
            _ if self.hlt_seen => LinuxGuestResult::Halted,
            _ if self.linux_version_seen => LinuxGuestResult::LinuxVersionSeen,
            _ if self.uart_output_seen => LinuxGuestResult::FirstUartByte,
            _ => LinuxGuestResult::Stopped,
        }
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy)]
struct SvmCpuidResult {
    eax: u32,
    ebx: u32,
    ecx: u32,
    edx: u32,
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn prepare_vmcb_linux_guest(
    vmcb: &mut VmcbPage,
    caps: SvmCapabilities,
    guest: &SvmLinuxGuest,
) -> Result<(), SvmError> {
    if !caps.features.nested_paging {
        return Err(SvmError::MissingCapability("np"));
    }
    if guest.iopm.bytes < 3 * PAGE_SIZE as usize {
        return Err(SvmError::BadBitmap("svm-linux-iopm"));
    }
    if guest.msrpm.bytes < 2 * PAGE_SIZE as usize {
        return Err(SvmError::BadBitmap("svm-linux-msrpm"));
    }

    let layout = guest.layout();
    vmcb.zero();
    crate::serial_println!("[SVM][LINUX] VMCB zeroed for Linux guest");

    vmcb.set_intercepts_basic()?;
    vmcb.set_asid(LINUX_ASID)?;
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
    vmcb.set_guest_cr4(0)?;
    vmcb.set_guest_dr6(DR6_RESET)?;
    vmcb.set_guest_dr7(DR7_RESET)?;
    vmcb.set_guest_cpl(0)?;
    vmcb.set_guest_efer(EFER_SVME)?;
    vmcb.set_guest_rip(layout.code32_entry)?;
    vmcb.set_guest_rsp(layout.stack_top_gpa)?;
    vmcb.set_guest_rflags(GUEST_RFLAGS_RESERVED)?;
    vmcb.set_guest_rax(0)?;
    vmcb.set_guest_cr2(0)?;
    vmcb.set_guest_pat(DEFAULT_PAT)?;
    vmcb.set_guest_segments_protected_flat32()?;

    crate::serial_println!("[SVM][LINUX] VMCB prepared: mode=protected32 npt=true");
    crate::serial_println!("[SVM][LINUX]  asid={}", LINUX_ASID);
    crate::serial_println!("[SVM][LINUX]  rip={}", layout.code32_entry);
    crate::serial_println!("[SVM][LINUX]  rsp={}", layout.stack_top_gpa);
    crate::serial_println!("[SVM][LINUX]  boot_params={}", layout.boot_params_gpa);
    crate::serial_println!("[SVM][LINUX]  ncr3={}", guest.npt.ncr3());
    vmcb.log_smoke_entry_state()?;
    Ok(())
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn validate_linux_svm_vmcb_preflight(
    vmcb: &VmcbPage,
    caps: &SvmCapabilities,
    host_save_pa: u64,
    guest: &SvmLinuxGuest,
) -> Result<(), SvmError> {
    crate::serial::serial_write_raw_lit(b"[VA0]\n");
    if host_save_pa == 0 || host_save_pa & 0xFFF != 0 {
        return Err(SvmError::BadHostSave);
    }
    crate::serial::serial_write_raw_lit(b"[VA1]\n");

    let asid = vmcb.read_u32(VMCB_CONTROL_ASID)?;
    if asid == 0 {
        return Err(SvmError::BadAsid);
    }
    crate::serial::serial_write_raw_lit(b"[VA2]\n");

    if vmcb.read_u64(VMCB_CONTROL_NP_ENABLE)? != 0 {
        let ncr3 = vmcb.read_u64(VMCB_CONTROL_N_CR3)?;
        if ncr3 == 0 || ncr3 & 0xFFF != 0 {
            crate::serial::serial_write_raw_lit(b"[VAE]\n");
            return Err(SvmError::BadNptRoot);
        }
    }
    crate::serial::serial_write_raw_lit(b"[VA3]\n");

    let cr0 = vmcb.read_u64(VMCB_SAVE_CR0)?;
    if (cr0 & CR0_PE) == 0 {
        crate::serial::serial_write_raw_lit(b"[VAE]\n");
        return Err(SvmError::BadCr0);
    }
    crate::serial::serial_write_raw_lit(b"[VA4]\n");

    crate::serial::serial_write_raw_lit(b"[VA5]\n");
    crate::serial::serial_write_raw_lit(b"[VA6]\n");
    crate::serial::serial_write_raw_lit(b"[VA7]\n");
    crate::serial::serial_write_raw_lit(b"[VA8]\n");
    Ok(())
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Default, Clone, Copy)]
struct LinuxExitTraceEntry {
    index: u64,
    exitcode: u64,
    exitinfo1: u64,
    exitinfo2: u64,
    exitintinfo: u64,
    rip: u64,
    rsp: u64,
    cr0: u64,
    cr2: u64,
    cr3: u64,
    cr4: u64,
    efer: u64,
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn dump_linux_exit_trace(trace: &[LinuxExitTraceEntry; 32], current_idx: usize) {
    crate::serial_println!("[SVM][LINUX] === Exit Trace Dump ===");
    for i in 0..32 {
        let idx = (current_idx + i) % 32;
        let entry = &trace[idx];
        if entry.index == 0 && entry.exitcode == 0 && entry.rip == 0 {
            continue;
        }
        let is_df = entry.exitcode == 127 || (entry.exitintinfo & 0x80000000 != 0 && (entry.exitintinfo & 0xFF) == 8);
        crate::serial_println!(
            "[{:02}] idx={} code={} info1={:#x} info2={:#x} intinfo={:#x} rip={:#x} rsp={:#x} cr0={:#x} cr2={:#x} cr3={:#x} cr4={:#x} efer={:#x}{}",
            i, entry.index, entry.exitcode, entry.exitinfo1, entry.exitinfo2, entry.exitintinfo, entry.rip, entry.rsp, entry.cr0, entry.cr2, entry.cr3, entry.cr4, entry.efer,
            if is_df { " <--- #DF" } else { "" }
        );
        if entry.exitintinfo & 0x80000000 != 0 {
            let valid = true;
            let vec = entry.exitintinfo & 0xFF;
            let typ = (entry.exitintinfo >> 8) & 7;
            let ev = (entry.exitintinfo & (1 << 11)) != 0;
            let err = if ev { entry.exitinfo1 } else { 0 };
            crate::serial_println!("      INTINFO DECODE: valid={} vector={} type={} err_valid={} err={:#x}", valid, vec, typ, ev, err);
        }
    }
    crate::serial_println!("[SVM][LINUX] ==========================");
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn translate_guest_va(cr3: u64, va: u64, guest: &SvmLinuxGuest) -> Result<(u64, u64), &'static str> {
    let pml4_gpa = cr3 & !0xFFF;
    let pml4_hpa = guest.prepared.translate_gpa(pml4_gpa).ok_or("PML4 unmapped in NPT")?;
    let pml4_virt = (pml4_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pml4_idx = ((va >> 39) & 0x1FF) as usize;
    let pml4_entry = unsafe { pml4_virt.add(pml4_idx).read_unaligned() };
    if (pml4_entry & 1) == 0 { return Err("PML4 entry not present"); }
    
    let pdpt_gpa = pml4_entry & 0x000FFFFF_FFFFF000;
    let pdpt_hpa = guest.prepared.translate_gpa(pdpt_gpa).ok_or("PDPT unmapped in NPT")?;
    let pdpt_virt = (pdpt_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pdpt_idx = ((va >> 30) & 0x1FF) as usize;
    let pdpt_entry = unsafe { pdpt_virt.add(pdpt_idx).read_unaligned() };
    if (pdpt_entry & 1) == 0 { return Err("PDPT entry not present"); }
    if (pdpt_entry & 0x80) != 0 {
        let gpa = (pdpt_entry & 0x000FFFFF_C0000000) | (va & 0x3FFFFFFF);
        let hpa = guest.prepared.translate_gpa(gpa).ok_or("1G Page unmapped in NPT")?.as_u64();
        if va == 0xffffffff829741a0 || va == 0xffffffff82973b00 || va == 0xffffffff82973b37 || va == 0xffffffff82973bf6 {
            crate::serial_println!("[TU1] codewalk va={:#x} cr3={:#x} pml4_idx={} pml4e={:#x} pdpt_idx={} pdpte={:#x} pde=none huge=true gpa={:#x} hpa={:#x}",
                va, cr3, pml4_idx, pml4_entry, pdpt_idx, pdpt_entry, gpa, hpa);
        }
        return Ok((gpa, hpa));
    }
    
    let pd_gpa = pdpt_entry & 0x000FFFFF_FFFFF000;
    let pd_hpa = guest.prepared.translate_gpa(pd_gpa).ok_or("PD unmapped in NPT")?;
    let pd_virt = (pd_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pd_idx = ((va >> 21) & 0x1FF) as usize;
    let pd_entry = unsafe { pd_virt.add(pd_idx).read_unaligned() };
    if (pd_entry & 1) == 0 { return Err("PD entry not present"); }
    if (pd_entry & 0x80) != 0 {
        let gpa = (pd_entry & 0x000FFFFF_FFE00000) | (va & 0x1FFFFF);
        let hpa = guest.prepared.translate_gpa(gpa).ok_or("2M Page unmapped in NPT")?.as_u64();
        if va == 0xffffffff829741a0 || va == 0xffffffff82973b00 || va == 0xffffffff82973b37 || va == 0xffffffff82973bf6 {
            crate::serial_println!("[TU1] codewalk va={:#x} cr3={:#x} pml4_idx={} pml4e={:#x} pdpt_idx={} pdpte={:#x} pd_idx={} pde={:#x} huge=true gpa={:#x} hpa={:#x}",
                va, cr3, pml4_idx, pml4_entry, pdpt_idx, pdpt_entry, pd_idx, pd_entry, gpa, hpa);
        }
        return Ok((gpa, hpa));
    }
    
    let pt_gpa = pd_entry & 0x000FFFFF_FFFFF000;
    let pt_hpa = guest.prepared.translate_gpa(pt_gpa).ok_or("PT unmapped in NPT")?;
    let pt_virt = (pt_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pt_idx = ((va >> 12) & 0x1FF) as usize;
    let pt_entry = unsafe { pt_virt.add(pt_idx).read_unaligned() };
    if (pt_entry & 1) == 0 { return Err("PT entry not present"); }
    
    let gpa = (pt_entry & 0x000FFFFF_FFFFF000) | (va & 0xFFF);
    let hpa = guest.prepared.translate_gpa(gpa).ok_or("4K Page unmapped in NPT")?.as_u64();
    if va == 0xffffffff829741a0 || va == 0xffffffff82973b00 || va == 0xffffffff82973b37 || va == 0xffffffff82973bf6 {
        crate::serial_println!("[TU1] codewalk va={:#x} cr3={:#x} pml4_idx={} pml4e={:#x} pdpt_idx={} pdpte={:#x} pd_idx={} pde={:#x} pt_idx={} pte={:#x} huge=false gpa={:#x} hpa={:#x}",
            va, cr3, pml4_idx, pml4_entry, pdpt_idx, pdpt_entry, pd_idx, pd_entry, pt_idx, pt_entry, gpa, hpa);
    }
    Ok((gpa, hpa))
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn walk_guest_va(cr3: u64, va: u64, guest: &SvmLinuxGuest, label: &str) -> Option<u64> {
    crate::serial_println!("[SVM][LINUX] --- Guest Page Walk: {} va={:#x} cr3={:#x} ---", label, va, cr3);
    
    let pml4_gpa = cr3 & !0xFFF;
    let pml4_hpa = match guest.prepared.translate_gpa(pml4_gpa) {
        Some(hpa) => hpa,
        None => {
            crate::serial_println!("  -> FAILED at PML4 (GPA {:#x} unmapped in NPT)", pml4_gpa);
            return None;
        }
    };
    let pml4_virt = (pml4_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pml4_idx = ((va >> 39) & 0x1FF) as usize;
    let pml4_entry = unsafe { pml4_virt.add(pml4_idx).read_unaligned() };
    crate::serial_println!("  PML4[{}] = {:#x} (P={})", pml4_idx, pml4_entry, (pml4_entry & 1) != 0);
    
    if (pml4_entry & 1) == 0 {
        crate::serial_println!("  -> FAILED at PML4 (Not Present)");
        return None;
    }
    
    let pdpt_gpa = pml4_entry & 0x000FFFFF_FFFFF000;
    let pdpt_hpa = match guest.prepared.translate_gpa(pdpt_gpa) {
        Some(hpa) => hpa,
        None => {
            crate::serial_println!("  -> FAILED at PDPT (GPA {:#x} unmapped in NPT)", pdpt_gpa);
            return None;
        }
    };
    let pdpt_virt = (pdpt_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pdpt_idx = ((va >> 30) & 0x1FF) as usize;
    let pdpt_entry = unsafe { pdpt_virt.add(pdpt_idx).read_unaligned() };
    crate::serial_println!("  PDPT[{}] = {:#x} (P={}, Huge={})", pdpt_idx, pdpt_entry, (pdpt_entry & 1) != 0, (pdpt_entry & 0x80) != 0);
    
    if (pdpt_entry & 1) == 0 {
        crate::serial_println!("  -> FAILED at PDPT (Not Present)");
        return None;
    }
    
    if (pdpt_entry & 0x80) != 0 {
        let gpa = (pdpt_entry & 0x000FFFFF_C0000000) | (va & 0x3FFFFFFF);
        crate::serial_println!("  -> 1GB Huge Page GPA = {:#x}", gpa);
        return Some(gpa);
    }
    
    let pd_gpa = pdpt_entry & 0x000FFFFF_FFFFF000;
    let pd_hpa = match guest.prepared.translate_gpa(pd_gpa) {
        Some(hpa) => hpa,
        None => {
            crate::serial_println!("  -> FAILED at PD (GPA {:#x} unmapped in NPT)", pd_gpa);
            return None;
        }
    };
    let pd_virt = (pd_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pd_idx = ((va >> 21) & 0x1FF) as usize;
    let pd_entry = unsafe { pd_virt.add(pd_idx).read_unaligned() };
    crate::serial_println!("  PD[{}] = {:#x} (P={}, Huge={})", pd_idx, pd_entry, (pd_entry & 1) != 0, (pd_entry & 0x80) != 0);
    
    if (pd_entry & 1) == 0 {
        crate::serial_println!("  -> FAILED at PD (Not Present)");
        return None;
    }
    
    if (pd_entry & 0x80) != 0 {
        let gpa = (pd_entry & 0x000FFFFF_FFE00000) | (va & 0x1FFFFF);
        crate::serial_println!("  -> 2MB Huge Page GPA = {:#x}", gpa);
        return Some(gpa);
    }
    
    let pt_gpa = pd_entry & 0x000FFFFF_FFFFF000;
    let pt_hpa = match guest.prepared.translate_gpa(pt_gpa) {
        Some(hpa) => hpa,
        None => {
            crate::serial_println!("  -> FAILED at PT (GPA {:#x} unmapped in NPT)", pt_gpa);
            return None;
        }
    };
    let pt_virt = (pt_hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
    let pt_idx = ((va >> 12) & 0x1FF) as usize;
    let pt_entry = unsafe { pt_virt.add(pt_idx).read_unaligned() };
    crate::serial_println!("  PT[{}] = {:#x} (P={})", pt_idx, pt_entry, (pt_entry & 1) != 0);
    
    if (pt_entry & 1) == 0 {
        crate::serial_println!("  -> FAILED at PT (Not Present)");
        return None;
    }
    
    let gpa = (pt_entry & 0x000FFFFF_FFFFF000) | (va & 0xFFF);
    crate::serial_println!("  -> 4KB Page GPA = {:#x}", gpa);
    Some(gpa)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn run_svm_linux_guest(
    vmcb: &mut VmcbPage,
    caps: SvmCapabilities,
    host_save_pa: u64,
    guest: &mut SvmLinuxGuest,
) -> Result<crate::arch::x86_64::vmx::LinuxGuestSmokeReport, SvmError> {
    if let Err(e) = validate_linux_svm_vmcb_preflight(vmcb, &caps, host_save_pa, guest) {
        crate::serial_println!("[SVM][LINUX] Preflight failed: {:?}", e);
        return Err(e);
    }

    let layout = guest.layout();
    let mut frame = SvmExitFrame::zeroed();
    frame.rsi = layout.boot_params_gpa;
    frame.rdi = layout.boot_params_gpa;

    let mut state = SvmLinuxRunState::new(true, false);
    crate::serial::serial_write_raw_lit(b"[TB0]\n");
    let mut exit_trace = [LinuxExitTraceEntry::default(); 32];
    let mut trace_idx = 0;

    for exit_index in 0..LINUX_MAX_EXITS {
        if let Err(err) = vmcb.set_guest_rax(frame.rax) {
            if !state.vm_entry_attempted {
                let failure =
                    svm_linux_pre_vmrun_error(SVM_LINUX_STEP_ENTER_VMRUN, "set guest RAX", err);
                return Ok(svm_linux_pre_vmrun_failure_report(failure));
            }
            crate::serial_println!(
                "[SVM][LINUX] set guest RAX failed after a VMRUN attempt: {:?}",
                err
            );
            return Err(err);
        }
        if exit_index == 0 {
            svm_linux_step(SVM_LINUX_STEP_ENTER_VMRUN, "entering VMRUN");
            crate::serial_println!("[SVM][LINUX] entering VMRUN");
            
            let mask = vmcb.read_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS).unwrap_or(0);
            crate::serial_println!("[TV0] exception_intercepts mask={:#x} pf_intercept={} db_intercept={}",
                mask,
                (mask & (1 << 14)) != 0,
                (mask & (1 << 1)) != 0);
        }
        let host_vmcb_pa = {
            let mut host = BSP_SVM.lock();
            let host_vmcb = host.ensure_vmcb()?;
            host_vmcb.phys()
        };

        let efer_before = vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0);
        guest.msrs.sync_to_vmcb(vmcb);
        let clean_before = vmcb.read_u32(VMCB_CONTROL_CLEAN_BITS).unwrap_or(0);
        let _ = vmcb.mark_all_clean_bits_dirty();
        let clean_after = vmcb.read_u32(VMCB_CONTROL_CLEAN_BITS).unwrap_or(0);
        let efer_after = vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0);

        if exit_index >= 7 && exit_index <= 17 {
            crate::serial_println!("[TFB] index={} efer_before={:#x} efer_after={:#x}", exit_index, efer_before, efer_after);
        }

        let vmcb_gs_base = vmcb.read_u64(VMCB_SAVE_GS + 0x8).unwrap_or(0);
        if exit_index >= 13 && exit_index <= 17 {
            crate::serial_println!("[TG0] index={} clean_before={:#x} clean_after={:#x} gs={:#x} efer={:#x}", exit_index, clean_before, clean_after, vmcb_gs_base, efer_after);
            crate::serial_println!("[TE2B] index={} vmcb_gs_base={:#x}", exit_index, vmcb_gs_base);
        }

        if exit_index == 0 || LINUX_GUEST_DEBUG {
            crate::serial_println!("[SVM][LINUX] VMRUN enter index={}", exit_index);
        }
        
        if state.pml4_diff_single_step_active {
            let rflags = vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0);
            let rip = vmcb.read_u64(VMCB_SAVE_RIP).unwrap_or(0);
            if state.pml4_diff_step_count < 16 {
                crate::serial_println!("[TQF] before_vmrun step={} rip={:#x} rflags={:#x} tf={}", state.pml4_diff_step_count, rip, rflags, (rflags >> 8) & 1);
            }
            if (rflags & (1 << 8)) == 0 {
                crate::serial_println!("[TQF] tf_rearmed step={} rip={:#x} old_rflags={:#x} new_rflags={:#x}", state.pml4_diff_step_count, rip, rflags, rflags | (1 << 8));
                let _ = vmcb.write_u64(VMCB_SAVE_RFLAGS, rflags | (1 << 8));
            }
        }
        
        crate::serial::serial_write_raw_lit(b"[TB1]\n");
        state.vm_entry_attempted = true;
        crate::serial::serial_write_raw_lit(b"[AA0]\n");
        
        frame.debug_forced_fs = guest.msrs.fs_base;
        frame.debug_forced_gs = guest.msrs.gs_base;
        frame.debug_forced_kernel_gs = guest.msrs.kernel_gs_base;

        let _status = unsafe { svm_vmrun_stub(vmcb.phys(), host_vmcb_pa, &mut frame) };
        crate::serial::serial_write_raw_lit(b"[AA1]\n");
        
        if exit_index >= 13 && exit_index <= 17 {
            crate::serial_println!("[TH0] index={} host_save_pa={:#x} guest_vmload_pa={:#x} guest_vmrun_pa={:#x} guest_vmsave_pa={:#x} host_vmload_pa={:#x}",
                exit_index, frame.debug_host_save_pa_used, frame.debug_guest_vmload_pa_used, frame.debug_guest_vmrun_pa_used, frame.debug_guest_vmsave_pa_used, frame.debug_host_vmload_pa_used);
            crate::serial_println!("[TH1] index={} loaded_fs={:#x} loaded_gs={:#x} loaded_kernel_gs={:#x}",
                exit_index, frame.debug_loaded_fs_base_before_vmrun, frame.debug_loaded_gs_base_before_vmrun, frame.debug_loaded_kernel_gs_base_before_vmrun);
            crate::serial_println!("[TH2] force_load_disabled=true");
        }

        frame.rax = vmcb.read_u64(VMCB_SAVE_RAX)?;

        crate::serial::serial_write_raw_lit(b"[AA2]\n");
        let snapshot = match SvmExitSnapshot::read(vmcb) {
            Ok(s) => s,
            Err(e) => {
                crate::serial::serial_write_raw_lit(b"[AAE]\n");
                return Err(e);
            }
        };
        crate::serial::serial_write_raw_lit(b"[TB2]\n");
        let cr0 = vmcb.read_u64(VMCB_SAVE_CR0).unwrap_or(0);
        let cr2 = vmcb.read_u64(VMCB_SAVE_CR2).unwrap_or(0);
        let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
        let cr4 = vmcb.read_u64(VMCB_SAVE_CR4).unwrap_or(0);
        let efer = vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0);
        let rsp = vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0);
        
        exit_trace[trace_idx % 32] = LinuxExitTraceEntry {
            index: state.exit_count,
            exitcode: snapshot.exitcode,
            exitinfo1: snapshot.exitinfo1,
            exitinfo2: snapshot.exitinfo2,
            exitintinfo: snapshot.exitintinfo,
            rip: snapshot.rip,
            rsp,
            cr0,
            cr2,
            cr3,
            cr4,
            efer,
        };
        
        let mut pml4_0 = 0;
        let mut pml4_273 = 0;
        let mut pml4_511 = 0;
        if let Some(hpa) = guest.prepared.translate_gpa(cr3) {
            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
            let pml4 = unsafe { core::slice::from_raw_parts(virt, 512) };
            pml4_0 = pml4[0];
            pml4_273 = pml4[273];
            pml4_511 = pml4[511];
        }
        
        if exit_index >= 12 && exit_index <= 17 {
            crate::serial_println!("[TL1] exit_idx={} rip={:#x} cr3={:#x} cr4={:#x} efer={:#x} pml4[0]={:#x} pml4[273]={:#x} pml4[511]={:#x}", 
                exit_index, snapshot.rip, cr3, cr4, efer, pml4_0, pml4_273, pml4_511);
        }

        if LINUX_GUEST_PML4_TRACE && exit_index == 16 && cr3 == 0x2a46000 && pml4_0 == 0x2a48063 && pml4_273 == 0 && pml4_511 == 0x2432067 {
            crate::serial_println!("[TP0] arm_pml4_write_watch index=17 gpa=0x2a46000 cr3=0x2a46000 pml4_0=0x2a48063 pml4_273=0x0 pml4_511=0x2432067");
            if let Some(hpa) = guest.prepared.translate_gpa(0x2a46000) {
                if let Err(e) = guest.npt.map_4k(0x2a46000, hpa, NptPerms::rx()) {
                    crate::serial_println!("[TP0] arm_failed reason=npt_map_failed error={:?}", e);
                } else {
                    state.pml4_watch_armed = true;
                }
            } else {
                crate::serial_println!("[TP0] arm_failed reason=translate_failed");
            }
        }

        trace_idx += 1;
        crate::serial::serial_write_raw_lit(b"[TB3]\n");

        state.record_exit(snapshot.exitcode);
        let kind = match snapshot.exitcode {
            crate::arch::x86_64::svm::SVM_EXIT_CPUID => 1,
            crate::arch::x86_64::svm::SVM_EXIT_IOIO => 2,
            crate::arch::x86_64::svm::SVM_EXIT_MSR => 3,
            _ => 4,
        };
        state.record_exit_event(kind, snapshot.exitinfo1, snapshot.exitinfo2, snapshot.rip);
        if LINUX_GUEST_DEBUG && snapshot.exitcode != SVM_EXIT_SHUTDOWN {
            snapshot.log();
        }

        let resume = match snapshot.exitcode {
            SVM_EXIT_CPUID => handle_svm_linux_cpuid_exit(vmcb, &mut frame, snapshot)?,
            SVM_EXIT_IOIO => {
                handle_svm_linux_ioio_exit(vmcb, guest, &mut frame, snapshot, &mut state)?
            }
            SVM_EXIT_MSR => {
                handle_svm_linux_msr_exit(vmcb, guest, &mut frame, snapshot, &mut state)?
            }
            SVM_EXIT_NPF => {
                handle_svm_linux_npf_exit(guest, snapshot, &mut state, vmcb, &frame)
            }
            SVM_EXIT_HLT => {
                state.hlt_seen = true;
                crate::serial_println!("[SVM][LINUX] HLT exit rip={:#x}", snapshot.rip);
                false
            }
            SVM_EXIT_SHUTDOWN => {
                crate::serial::serial_write_raw_lit(b"[TB5]\n");
                crate::serial_println!(
                    "[SVM][LINUX] shutdown exit: exitinfo1={:#x} exitinfo2={:#x} intinfo={:#x} rip={:#x} nrip={:#x}",
                    snapshot.exitinfo1,
                    snapshot.exitinfo2,
                    snapshot.exitintinfo,
                    snapshot.rip,
                    snapshot.nrip
                );
                dump_linux_exit_trace(&exit_trace, trace_idx);
                state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                false
            }
            SVM_EXIT_EXCP_DB => {
                if state.pml4_diff_single_step_active {
                    handle_svm_linux_db_exit(guest, snapshot, &mut state, vmcb, &frame)
                } else {
                    state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                    false
                }
            }
            SVM_EXIT_EXCP_PF | SVM_EXIT_EXCP_GP | SVM_EXIT_EXCP_DF => {
                let vec = snapshot.exitcode - SVM_EXIT_EXCP_BASE;
                crate::serial::serial_write_raw_lit(b"[TC1]\n");
                if snapshot.exitcode == SVM_EXIT_EXCP_PF {
                    crate::serial_println!("[TV1] unexpected_pf_exit mask={:#x} rip={:#x} fault_va={:#x} cr3={:#x}",
                        vmcb.read_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS).unwrap_or(0),
                        snapshot.rip,
                        snapshot.exitinfo2,
                        vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0));
                        
                    let vmcb_gs_base_at_pf = vmcb.read_u64(VMCB_SAVE_GS + 0x8).unwrap_or(0);
                    let vmcb_fs_base_at_pf = vmcb.read_u64(VMCB_SAVE_FS + 0x8).unwrap_or(0);
                    
                    let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
                    if state.pml4_diff_single_step_active {
                        let mut pml4_0 = 0;
                        let mut pml4_273 = 0;
                        let mut pml4_511 = 0;
                        if let Some(hpa) = guest.prepared.translate_gpa(cr3 & !0xFFF) {
                            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
                            let pml4 = unsafe { core::slice::from_raw_parts(virt, 512) };
                            pml4_0 = pml4[0];
                            pml4_273 = pml4[273];
                            pml4_511 = pml4[511];
                        }
                        crate::serial_println!("[TQ8] pf_during_diff fault_va={:#x} rip={:#x} step={} pml4[0]={:#x} pml4[273]={:#x} pml4[511]={:#x}", 
                            snapshot.exitinfo2, snapshot.rip, state.pml4_diff_step_count, pml4_0, pml4_273, pml4_511);
                        
                        if pml4_0 != state.last_pml4_0 {
                            crate::serial_println!("[TQ9] missed_change_on_pf entry=0 old={:#x} new={:#x} step={} rip={:#x}", state.last_pml4_0, pml4_0, state.pml4_diff_step_count, snapshot.rip);
                            match translate_guest_va(cr3, snapshot.rip, guest) {
                                Ok((_, rip_hpa)) => {
                                    let virt = (rip_hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                                    let bytes = unsafe { core::slice::from_raw_parts(virt, 16) };
                                    crate::serial_print!("[TQ4] instruction_bytes=[");
                                    for b in bytes { crate::serial_print!("{:02x} ", b); }
                                    crate::serial_println!("]");
                                }
                                Err(reason) => {
                                    crate::serial_println!("[TQ4] instruction_bytes_unavailable reason={} rip={:#x} cr3={:#x}", reason, snapshot.rip, cr3);
                                }
                            }
                        }
                        if pml4_273 != state.last_pml4_273 {
                            crate::serial_println!("[TQ9] missed_change_on_pf entry=273 old={:#x} new={:#x} step={} rip={:#x}", state.last_pml4_273, pml4_273, state.pml4_diff_step_count, snapshot.rip);
                            match translate_guest_va(cr3, snapshot.rip, guest) {
                                Ok((_, rip_hpa)) => {
                                    let virt = (rip_hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                                    let bytes = unsafe { core::slice::from_raw_parts(virt, 16) };
                                    crate::serial_print!("[TQ4] instruction_bytes=[");
                                    for b in bytes { crate::serial_print!("{:02x} ", b); }
                                    crate::serial_println!("]");
                                }
                                Err(reason) => {
                                    crate::serial_println!("[TQ4] instruction_bytes_unavailable reason={} rip={:#x} cr3={:#x}", reason, snapshot.rip, cr3);
                                }
                            }
                        }
                    }
                    let vmcb_kernel_gs_base_at_pf = vmcb.read_u64(VMCB_SAVE_KERNEL_GS_BASE).unwrap_or(0);
                    crate::serial_println!("vmcb_gs_base_at_pf={:#x}", vmcb_gs_base_at_pf);
                    crate::serial_println!("vmcb_fs_base_at_pf={:#x}", vmcb_fs_base_at_pf);
                    crate::serial_println!("vmcb_kernel_gs_base_at_pf={:#x}", vmcb_kernel_gs_base_at_pf);

                    crate::serial::serial_write_raw_lit(b"[TC2]\n");
                    crate::serial::serial_write_raw_lit(b"[TD0]\n");
                    let p = (snapshot.exitinfo1 & 1) != 0;
                    let rw = (snapshot.exitinfo1 & 2) != 0;
                    let us = (snapshot.exitinfo1 & 4) != 0;
                    let rsvd = (snapshot.exitinfo1 & 8) != 0;
                    let id = (snapshot.exitinfo1 & 16) != 0;
                    
                    crate::serial::serial_write_raw_lit(b"[TD1]\n");
                    crate::serial_println!("[SVM][LINUX] GPR Snapshot:");
                    crate::serial_println!("  RAX={:#018x} RBX={:#018x} RCX={:#018x} RDX={:#018x}", frame.rax, frame.rbx, frame.rcx, frame.rdx);
                    crate::serial_println!("  RSI={:#018x} RDI={:#018x} RBP={:#018x} RSP={:#018x}", frame.rsi, frame.rdi, frame.rbp, vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0));
                    crate::serial_println!("  R8 ={:#018x} R9 ={:#018x} R10={:#018x} R11={:#018x}", frame.r8, frame.r9, frame.r10, frame.r11);
                    crate::serial_println!("  R12={:#018x} R13={:#018x} R14={:#018x} R15={:#018x}", frame.r12, frame.r13, frame.r14, frame.r15);

                    let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
                    crate::serial::serial_write_raw_lit(b"[TD2]\n");
                    let rip_gpa = walk_guest_va(cr3, snapshot.rip, guest, "RIP");
                    crate::serial::serial_write_raw_lit(b"[TD3]\n");

                    crate::serial::serial_write_raw_lit(b"[TD4]\n");
                    let _fault_gpa = walk_guest_va(cr3, snapshot.exitinfo2, guest, "Fault VA");
                    crate::serial::serial_write_raw_lit(b"[TD5]\n");
                    
                    let fault_va = snapshot.exitinfo2;
                    let rip = snapshot.rip;
                    if fault_va == 0xffff888000090000 {
                        let rsp = vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0);
                        let cr0 = vmcb.read_u64(VMCB_SAVE_CR0).unwrap_or(0);
                        let cr4 = vmcb.read_u64(VMCB_SAVE_CR4).unwrap_or(0);
                        let efer = vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0);

                        crate::serial_println!("[TI0] fault_va={:#x} rip={:#x} cr3={:#x} rdi={:#x} rsi={:#x} rsp={:#x} efer={:#x} cr0={:#x} cr4={:#x}",
                            fault_va, rip, cr3, frame.rdi, frame.rsi, rsp, efer, cr0, cr4);
                        
                        let pml4_idx = (fault_va >> 39) & 0x1ff;
                        let pdpt_idx = (fault_va >> 30) & 0x1ff;
                        let pd_idx = (fault_va >> 21) & 0x1ff;
                        let pt_idx = (fault_va >> 12) & 0x1ff;
                        let offset = fault_va & 0xfff;
                        crate::serial_println!("[TI1] pml4_idx={} pdpt_idx={} pd_idx={} pt_idx={} offset={:#x}", pml4_idx, pdpt_idx, pd_idx, pt_idx, offset);

                        if let Some(hpa) = guest.prepared.translate_gpa(cr3) {
                            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
                            let pml4 = unsafe { core::slice::from_raw_parts(virt, 512) };
                            
                            for (idx, &entry) in pml4.iter().enumerate() {
                                if entry != 0 {
                                    crate::serial_println!("[TI2] pml4_nonzero idx={} entry={:#x}", idx, entry);
                                }
                            }
                            
                            crate::serial_println!("[TI3] pml4[272]={:#x} pml4[273]={:#x} pml4[274]={:#x} pml4[511]={:#x} pml4[0]={:#x}",
                                pml4[272], pml4[273], pml4[274], pml4[511], pml4[0]);
                        } else {
                            crate::serial_println!("[TI2] cr3 {:#x} unmapped in NPT", cr3);
                        }

                        let bp_gpa = 0x90000;
                        if let Some(hpa) = guest.prepared.translate_gpa(bp_gpa) {
                            crate::serial_println!("[TJ1] npt_walk_gpa_0x90000=ok hpa={:#x}", hpa.as_u64());
                            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                            let bp = unsafe { core::slice::from_raw_parts(virt, 4096) };
                            
                            let setup_sects = bp[0x1f1];
                            let root_flags = u16::from_le_bytes([bp[0x1f2], bp[0x1f3]]);
                            let header = u32::from_le_bytes([bp[0x202], bp[0x203], bp[0x204], bp[0x205]]);
                            let version = u16::from_le_bytes([bp[0x206], bp[0x207]]);
                            let loadflags = bp[0x211];
                            let code32_start = u32::from_le_bytes([bp[0x214], bp[0x215], bp[0x216], bp[0x217]]);
                            let ramdisk_image = u32::from_le_bytes([bp[0x218], bp[0x219], bp[0x21a], bp[0x21b]]);
                            let ramdisk_size = u32::from_le_bytes([bp[0x21c], bp[0x21d], bp[0x21e], bp[0x21f]]);
                            let cmdline_ptr = u32::from_le_bytes([bp[0x228], bp[0x229], bp[0x22a], bp[0x22b]]);
                            
                            let hdr_magic = if header == 0x53726448 { "HdrS" } else { "none" };
                            
                            crate::serial_println!("[TJ0] boot_params_gpa={:#x} hdr_magic={} setup_sects={} root_flags={:#x} version={:#x} loadflags={:#x} code32_start={:#x} cmdline_ptr={:#x} ramdisk_image={:#x} ramdisk_size={:#x}",
                                bp_gpa, hdr_magic, setup_sects, root_flags, version, loadflags, code32_start, cmdline_ptr, ramdisk_image, ramdisk_size);
                        } else {
                            crate::serial_println!("[TJ1] npt_walk_gpa_0x90000=fail");
                        }

                        let l = guest.prepared.layout();
                        let e820 = [
                            (0x0000_0000u64, 0x000a_0000u64, 1),
                            (0x000a_0000u64, 0x0010_0000u64 - 0x000a_0000u64, 2),
                            (0x0010_0000u64, l.ram_bytes - 0x0010_0000u64, 1),
                        ];
                        for (index, (addr, len, kind)) in e820.iter().enumerate() {
                            crate::serial_println!("[TJ2] e820 idx={} addr={:#x} size={:#x} type={}", index, addr, len, kind);
                        }

                        crate::serial_println!("[TK0] suspected_physmap_base=0xffff888000000000 fault_phys_candidate=0x90000");
                        
                        if let Some(gpa) = rip_gpa {
                            if let Some(hpa) = guest.prepared.translate_gpa(gpa) {
                                let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                                let bytes = unsafe { core::slice::from_raw_parts(virt, 3) };
                                if bytes[0] == 0x48 && bytes[1] == 0x8b && bytes[2] == 0x07 {
                                    crate::serial_println!("[TK1] fault_instruction=mov_rax_ptr_rdi candidate_boot_params_directmap=true");
                                }
                            }
                        }

                        crate::serial_println!("[TN3] missing_vmlinux_or_system_map=true");
                        crate::serial_println!("[TO0] linux_symbols available=false vmlinux=none system_map=none");

                        crate::serial_println!("[TL4] boot_params_region_type=RAM boot_params_gpa=0x90000");
                        crate::serial_println!("[TM0] e820_lowmem_experiment=A ram0_size=0xa0000 reserved_base=0xa0000 boot_params_gpa=0x90000 cmdline_gpa=0x98000");
                        crate::serial_println!("[TM1] boot_params_region_type=RAM cmdline_region_type=RAM");

                        let mut candidates_found = 0;
                        let mut scan_ram = |start_gpa: u64, end_gpa: u64| {
                            let mut gpa = start_gpa;
                            while gpa < end_gpa && candidates_found < 16 {
                                if let Some(hpa) = guest.prepared.translate_gpa(gpa) {
                                    let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
                                    let page = unsafe { core::slice::from_raw_parts(virt, 512) };
                                    
                                    let mut nonzero = 0;
                                    for &entry in page.iter() {
                                        if entry != 0 { nonzero += 1; }
                                    }
                                    
                                    if nonzero > 0 && nonzero < 64 {
                                        let has_511 = (page[511] & 1) != 0;
                                        let has_273 = (page[273] & 1) != 0;
                                        let has_0 = (page[0] & 1) != 0;
                                        
                                        if has_511 || has_273 || has_0 {
                                            crate::serial_println!("[TL0] pml4_candidate pa={:#x} nonzero={} pml4[0]={:#x} pml4[272]={:#x} pml4[273]={:#x} pml4[274]={:#x} pml4[511]={:#x}",
                                                gpa, nonzero, page[0], page[272], page[273], page[274], page[511]);
                                            candidates_found += 1;
                                        }
                                    }
                                }
                                gpa += 4096;
                            }
                        };
                        
                        scan_ram(0, 0x90000);
                        scan_ram(0x100000, l.ram_bytes);
                    }
                    
                    if let Some(gpa) = rip_gpa {
                        if let Some(hpa) = guest.prepared.translate_gpa(gpa) {
                            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                            let bytes = unsafe { core::slice::from_raw_parts(virt, 16) };
                            crate::serial_println!("[SVM][LINUX] Instruction bytes at RIP: {:02x?}", bytes);
                            crate::serial::serial_write_raw_lit(b"[TD6]\n");
                        } else {
                            crate::serial_println!("[SVM][LINUX] RIP GPA {:#x} unmapped in NPT", gpa);
                        }
                    }

                    crate::serial_println!("[SVM][LINUX] #PF intercept: cr2={:#x} error={:#x} P={} W={} U={} RSVD={} ID={} rip={:#x} rsp={:#x} cr3={:#x} cr4={:#x} efer={:#x}",
                        snapshot.exitinfo2, snapshot.exitinfo1, p, rw, us, rsvd, id,
                        snapshot.rip,
                        vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0),
                        cr3,
                        vmcb.read_u64(VMCB_SAVE_CR4).unwrap_or(0),
                        vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0)
                    );
                    crate::serial::serial_write_raw_lit(b"[TC3]\n");
                    crate::serial::serial_write_raw_lit(b"[TDE]\n");
                } else {
                    crate::serial_println!("[SVM][LINUX] Exception intercept vector {} rip={:#x}", vec, snapshot.rip);
                }
                crate::serial::serial_write_raw_lit(b"[TC4]\n");
                crate::serial::serial_write_raw_lit(b"[TCE]\n");
                dump_linux_exit_trace(&exit_trace, trace_idx);
                state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                false
            }
            SVM_EXIT_EXCP_UD => {
                state.ud_exits += 1;
                let cr0 = vmcb.read_u64(VMCB_SAVE_CR0).unwrap_or(0);
                let cr2 = vmcb.read_u64(VMCB_SAVE_CR2).unwrap_or(0);
                let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
                let cr4 = vmcb.read_u64(VMCB_SAVE_CR4).unwrap_or(0);
                let efer = vmcb.read_u64(VMCB_SAVE_EFER).unwrap_or(0);
                let rflags = vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0);
                let rsp = vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0);
                let cs = vmcb.read_u16(VMCB_SAVE_CS).unwrap_or(0);
                let ss = vmcb.read_u16(VMCB_SAVE_SS).unwrap_or(0);
                let if_flag = (rflags & 0x200) != 0;

                crate::serial_println!("[UB0] ud_gpr rip={:#x} rax={:#x} rbx={:#x} rcx={:#x} rdx={:#x} rsi={:#x} rdi={:#x} rbp={:#x} rsp={:#x} r8={:#x} r9={:#x} r10={:#x} r11={:#x} r12={:#x} r13={:#x} r14={:#x} r15={:#x}",
                    snapshot.rip, frame.rax, frame.rbx, frame.rcx, frame.rdx, frame.rsi, frame.rdi, frame.rbp, rsp, frame.r8, frame.r9, frame.r10, frame.r11, frame.r12, frame.r13, frame.r14, frame.r15);
                crate::serial_println!("[UB1] ud_ctrl cr0={:#x} cr2={:#x} cr3={:#x} cr4={:#x} efer={:#x} rflags={:#x} cs={:#x} ss={:#x}",
                    cr0, cr2, cr3, cr4, efer, rflags, cs, ss);

                crate::serial_println!("[TY0] hlt_exit count={} rip={:#x} nrip={:#x} rflags={:#x} if={} cr0={:#x} cr3={:#x} cr4={:#x} efer={:#x} rsp={:#x}",
                    state.hlt_exits, snapshot.rip, snapshot.nrip, rflags, if_flag, cr0, cr3, cr4, efer, rsp);

                match translate_guest_va(cr3, snapshot.rip.wrapping_sub(128), guest) {
                    Ok((gpa, hpa)) => {
                        let virt = (hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                        let bytes = unsafe { core::slice::from_raw_parts(virt, 128) };
                        crate::serial_println!("[UA2] ud_codewalk va={:#x} cr3={:#x} gpa={:#x} hpa={:#x}", snapshot.rip.wrapping_sub(128), cr3, gpa, hpa);
                        crate::serial_print!("[UA3] ud_bytes_before rip={:#x} bytes=[", snapshot.rip.wrapping_sub(128));
                        for b in bytes { crate::serial_print!("{:02x} ", b); }
                        crate::serial_println!("]");
                    }
                    Err(_) => {}
                }

                let mut instruction_bytes = [0u8; 16];
                let mut bytes_read = false;
                crate::serial_println!("[TY2] hlt_codewalk:");
                match translate_guest_va(cr3, snapshot.rip, guest) {
                    Ok((gpa, rip_hpa)) => {
                        let virt = (rip_hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                        let bytes = unsafe { core::slice::from_raw_parts(virt, 64) };
                        instruction_bytes.copy_from_slice(&bytes[..16]);
                        bytes_read = true;
                        crate::serial_println!("[UA2] ud_codewalk va={:#x} cr3={:#x} gpa={:#x} hpa={:#x}", snapshot.rip, cr3, gpa, rip_hpa);
                        crate::serial_print!("[UA4] ud_bytes_after rip={:#x} bytes=[", snapshot.rip);
                        for b in bytes { crate::serial_print!("{:02x} ", b); }
                        crate::serial_println!("]");

                        crate::serial_print!("[TY1] hlt_bytes rip={:#x} bytes=[", snapshot.rip);
                        for b in &bytes[..16] { crate::serial_print!("{:02x} ", b); }
                        crate::serial_println!("]");
                        crate::serial_println!("[TY5] excp_ud rip={:#x} bytes=[{:02x} {:02x}] semantic=ud2_or_invalid_opcode", snapshot.rip, instruction_bytes[0], instruction_bytes[1]);
                    }
                    Err(reason) => {
                        crate::serial_println!("[TY1] hlt_bytes_unavailable rip={:#x} reason={}", snapshot.rip, reason);
                        crate::serial_println!("[TY5] excp_ud rip={:#x} bytes=unavailable semantic=ud2_or_invalid_opcode", snapshot.rip);
                    }
                }

                match translate_guest_va(cr3, rsp, guest) {
                    Ok((_, rsp_hpa)) => {
                        let virt = (rsp_hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
                        let qwords = unsafe { core::slice::from_raw_parts(virt, 16) };
                        crate::serial_print!("[UB2] ud_stack rsp={:#x} qwords=[", rsp);
                        for q in qwords { crate::serial_print!("{:#x} ", q); }
                        crate::serial_println!("]");
                        for (i, &q) in qwords.iter().enumerate() {
                            if q >= 0xffffffff81000000 && q < 0xffffffff83000000 {
                                crate::serial_println!("[UB3] ud_stack_candidate idx={} value={:#x} symbol=unknown", i, q);
                            }
                        }
                    }
                    Err(e) => {
                        crate::serial_println!("[UB2] ud_stack_unavailable rsp={:#x} reason={}", rsp, e);
                    }
                }

                crate::serial_println!("[UC0] pre_ud_exit_history begin");
                for i in 0..32 {
                    let idx = (state.exit_history_idx + i) % 32;
                    let ev = &state.exit_history[idx];
                    if ev.kind != 0 {
                        let kind_str = match ev.kind {
                            1 => "cpuid",
                            2 => "io",
                            3 => "msr",
                            4 => "exit",
                            _ => "unknown"
                        };
                        crate::serial_println!("[UC1] idx={} kind={} info1={:#x} info2={:#x} rip={:#x}", i, kind_str, ev.info1, ev.info2, ev.rip);
                    }
                }
                crate::serial_println!("[UC2] pre_ud_exit_history end");

                let likely = if if_flag {
                    "idle_wait_irq"
                } else {
                    "halt_loop_or_failure"
                };

                crate::serial_println!("[TY4] hlt_interpretation if={} linux_version={} uart={} likely={}",
                    if_flag, state.linux_version_seen, state.uart_output_seen, likely);

                const LINUX_GUEST_DELIVER_UD_TO_GUEST: bool = false;
                if LINUX_GUEST_DELIVER_UD_TO_GUEST {
                    crate::serial_println!("[UD0] deliver_ud_to_guest rip={:#x}", snapshot.rip);
                    let _ = vmcb.write_u32(crate::arch::x86_64::svm::VMCB_CONTROL_EVENTINJ, 0x80000006);
                    true
                } else {
                    state.fail(LINUX_FAIL_UD_BEFORE_VERSION);
                    false
                }
            }
            SVM_EXIT_INVALID => {
                crate::serial_println!(
                    "[SVM][LINUX] VMRUN invalid: exitinfo1={:#x} exitinfo2={:#x} rip={:#x} nrip={:#x}",
                    snapshot.exitinfo1,
                    snapshot.exitinfo2,
                    snapshot.rip,
                    snapshot.nrip
                );
                state.vm_entry_failed = true;
                state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                false
            }
            exitcode => {
                crate::serial_println!(
                    "[SVM][LINUX] unknown exit: exitcode={:#x} exitinfo1={:#x} exitinfo2={:#x} rip={:#x} nrip={:#x}",
                    exitcode,
                    snapshot.exitinfo1,
                    snapshot.exitinfo2,
                    snapshot.rip,
                    snapshot.nrip
                );
                state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                false
            }
        };

        if !resume || state.init_reached || state.guest_panic_seen {
            crate::serial::serial_write_raw_lit(b"[TBE]\n");
            break;
        }
        crate::serial::serial_write_raw_lit(b"[TB4]\n");

        if state.exit_count >= LINUX_MAX_EXITS {
            state.fail(LINUX_FAIL_EXIT_LIMIT);
            break;
        }
    }

    if state.exit_count >= LINUX_MAX_EXITS && state.failure_reason == 0 {
        state.fail(LINUX_FAIL_EXIT_LIMIT);
    }

    let report = state.report();
    crate::serial_println!("[SVM][LINUX] stopped");
    crate::serial_println!("[SVM][LINUX]  exits={}", report.exit_count);
    crate::serial_println!("[SVM][LINUX]  cpuid={}", report.cpuid_exits);
    crate::serial_println!("[SVM][LINUX]  io={}", report.io_exits);
    crate::serial_println!("[SVM][LINUX]  msr={}", report.msr_exits);
    crate::serial_println!("[SVM][LINUX]  npf={}", report.ept_violations);
    crate::serial_println!("[SVM][LINUX]  ud={}", report.ud_exits);
    crate::serial_println!("[SVM][LINUX]  hlt={}", report.hlt_exits);
    crate::serial_println!("[SVM][LINUX]  unknown={}", report.unknown_exits);
    crate::serial_println!("[SVM][LINUX]  uart_bytes={}", report.uart_bytes);
    crate::serial_println!("[SVM][LINUX]  uart_lines={}", report.uart_lines);
    crate::serial_println!("[SVM][LINUX]  failure={}", report.failure_reason);
    crate::serial_println!("[SVM][LINUX]  last_exit={}", report.last_exit_reason);
    let _ = caps;
    Ok(report)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn handle_svm_linux_cpuid_exit(
    vmcb: &mut VmcbPage,
    frame: &mut SvmExitFrame,
    snapshot: SvmExitSnapshot,
) -> Result<bool, SvmError> {
    let leaf = frame.rax as u32;
    let subleaf = frame.rcx as u32;
    let result = svm_emulate_linux_cpuid(leaf, subleaf);
    frame.rax = result.eax as u64;
    frame.rbx = result.ebx as u64;
    frame.rcx = result.ecx as u64;
    frame.rdx = result.edx as u64;
    if LINUX_GUEST_DEBUG {
        crate::serial_println!(
            "[SVM][LINUX][DBG] CPUID leaf={:#x} subleaf={:#x} -> eax={:#x} ebx={:#x} ecx={:#x} edx={:#x}",
            leaf,
            subleaf,
            result.eax,
            result.ebx,
            result.ecx,
            result.edx
        );
    }
    advance_svm_linux_guest_rip(vmcb, snapshot, "cpuid")?;
    Ok(true)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn handle_svm_linux_ioio_exit(
    vmcb: &mut VmcbPage,
    guest: &mut SvmLinuxGuest,
    frame: &mut SvmExitFrame,
    snapshot: SvmExitSnapshot,
    state: &mut SvmLinuxRunState,
) -> Result<bool, SvmError> {
    let Ok(io) = SvmIoioExit::decode(snapshot.exitinfo1) else {
        state.fail(LINUX_FAIL_BAD_IO);
        crate::serial_println!(
            "[SVM][LINUX] bad IOIO decode exitinfo1={:#x} rip={:#x}",
            snapshot.exitinfo1,
            snapshot.rip
        );
        return Ok(false);
    };

    if io.is_string || io.is_rep {
        state.fail(LINUX_FAIL_BAD_IO);
        state.record_first_unsupported_port(io.port);
        crate::serial_println!(
            "[SVM][LINUX] unsupported string/rep IO port={:#x} in={} size={} rip={:#x}",
            io.port,
            io.is_input,
            io.size,
            snapshot.rip
        );
        return Ok(false);
    }

    if LINUX_GUEST_DEBUG {
        crate::serial_println!(
            "[SVM][LINUX][DBG] IO {} port={:#x} size={} value={:#x} rip={:#x}",
            if io.is_input { "in" } else { "out" },
            io.port,
            io.size,
            io.value_from_rax(frame.rax),
            snapshot.rip
        );
    }

    let mut stop_after_emulation = false;
    match io.port {
        UART_COM1_BASE..=UART_COM1_LAST if io.size == 1 => {
            let offset = io.port - UART_COM1_BASE;
            if io.is_input {
                let value = guest.uart.read(offset);
                io.write_rax(&mut frame.rax, value as u32);
            } else {
                let value = io.value_from_rax(frame.rax) as u8;
                let had_output = guest.uart.has_output();
                let event = guest.uart.write(offset, value);
                state.record_uart_event(had_output, guest.uart.has_output(), event);
                if !had_output && guest.uart.has_output() {
                    crate::serial_println!("[SVM][UART][first-byte] {:#04x}", value);
                }
                if event.init_reached {
                    crate::serial_println!("[SVM][LINUX] /init marker reached via UART");
                    stop_after_emulation = true;
                }
                if event.panic_seen {
                    crate::serial_println!("[SVM][LINUX] panic/oops marker seen via UART");
                    stop_after_emulation = true;
                }
            }
        }
        0x61 if io.size == 1 => {
            if io.is_input {
                let mut value = state.legacy_port61_state & 0x03;
                state.legacy_port61_toggle = !state.legacy_port61_toggle;
                if state.legacy_port61_toggle {
                    value |= 0x20;
                }
                // Reflect pit2_out into bit 5 (speaker output) if gate is enabled
                if state.pit2_gate && state.pit2_out {
                    value |= 0x20;
                }
                io.write_rax(&mut frame.rax, value as u32);
                state.legacy_port61_read_count += 1;
                if state.legacy_port61_read_count <= 3 || state.legacy_port61_read_count % 1000 == 0 {
                    crate::serial_println!("[TW0] port61_in count={} value={:#x} rip={:#x} nrip={:#x}", state.legacy_port61_read_count, value, snapshot.rip, snapshot.nrip);
                }
            } else {
                let value = io.value_from_rax(frame.rax) as u8;
                let new_gate = (value & 0x01) != 0;
                let gate_changed = new_gate != state.pit2_gate;
                state.legacy_port61_state = value & 0x03;
                state.pit2_gate = new_gate;
                state.legacy_port61_write_count += 1;
                if state.legacy_port61_write_count <= 3 || state.legacy_port61_write_count % 100 == 0 || gate_changed {
                    crate::serial_println!("[TW1] port61_out count={} value={:#x} rip={:#x} nrip={:#x}", state.legacy_port61_write_count, value, snapshot.rip, snapshot.nrip);
                }
                if gate_changed {
                    crate::serial_println!("[TW2] port61_gate pit2_gate={} port61_state={:#x}", state.pit2_gate, state.legacy_port61_state);
                }
            }
        }
        // PIT command port 0x43
        0x43 if io.size == 1 => {
            if !io.is_input {
                let cmd = io.value_from_rax(frame.rax) as u8;
                let channel = (cmd >> 6) & 0x03;
                let access = (cmd >> 4) & 0x03;
                let mode = (cmd >> 1) & 0x07;
                let bcd = cmd & 0x01;
                state.pit_cmd_count += 1;
                if state.pit_cmd_count <= 8 {
                    crate::serial_println!("[TX0] pit_cmd count={} value={:#x} channel={} access={} mode={} bcd={} rip={:#x} nrip={:#x}",
                        state.pit_cmd_count, cmd, channel, access, mode, bcd, snapshot.rip, snapshot.nrip);
                }
                if channel == 2 {
                    if access == 0 {
                        // Latch command: freeze current counter for reading
                        state.pit2_latched_counter = state.pit2_counter;
                        state.pit2_latched_valid = true;
                    } else {
                        state.pit2_access_mode = access;
                        state.pit2_mode = mode;
                        state.pit2_write_phase = 0;
                        state.pit2_read_phase = 0;
                        state.pit2_latched_valid = false;
                    }
                } else if channel == 3 {
                    // Read-back command: latch channel 2 if bit 3 set
                    if (cmd & 0x08) != 0 {
                        state.pit2_latched_counter = state.pit2_counter;
                        state.pit2_latched_valid = true;
                    }
                }
                // Channels 0 and 1: just absorb silently (handled by emulate_pio path or ignored)
            }
            // IN on 0x43 is undefined/ignored in real hardware
        }
        // PIT channel 2 data port 0x42
        0x42 if io.size == 1 => {
            if io.is_input {
                // Advance the counter monotonically on each read to avoid infinite loops
                // Delta: 0x80 per read produces ~256 reads per full cycle, matching
                // Linux's calibration loop expectations.
                if state.pit2_gate {
                    state.pit2_counter = state.pit2_counter.wrapping_sub(0x80);
                    if state.pit2_counter == 0 {
                        state.pit2_counter = if state.pit2_reload != 0 { state.pit2_reload } else { 0xffff };
                        state.pit2_out = true;
                    }
                }

                let read_value: u8 = if state.pit2_latched_valid {
                    let byte = match state.pit2_read_phase {
                        0 if state.pit2_access_mode != 2 => {
                            let b = (state.pit2_latched_counter & 0xff) as u8;
                            if state.pit2_access_mode == 3 {
                                state.pit2_read_phase = 1;
                            } else {
                                state.pit2_latched_valid = false;
                            }
                            b
                        }
                        1 | _ => {
                            let b = ((state.pit2_latched_counter >> 8) & 0xff) as u8;
                            state.pit2_latched_valid = false;
                            state.pit2_read_phase = 0;
                            b
                        }
                    };
                    byte
                } else {
                    match state.pit2_read_phase {
                        0 if state.pit2_access_mode != 2 => {
                            let b = (state.pit2_counter & 0xff) as u8;
                            if state.pit2_access_mode == 3 {
                                state.pit2_read_phase = 1;
                            }
                            b
                        }
                        _ => {
                            let b = ((state.pit2_counter >> 8) & 0xff) as u8;
                            state.pit2_read_phase = 0;
                            b
                        }
                    }
                };

                io.write_rax(&mut frame.rax, read_value as u32);
                state.pit2_read_count += 1;
                if state.pit2_read_count <= 32 || state.pit2_read_count % 1024 == 0 {
                    crate::serial_println!("[TX2] pit2_in count={} value={:#x} counter={:#x} read_phase={} gate={} out={} rip={:#x} nrip={:#x}",
                        state.pit2_read_count, read_value, state.pit2_counter,
                        state.pit2_read_phase, state.pit2_gate, state.pit2_out,
                        snapshot.rip, snapshot.nrip);
                }
            } else {
                // Write: program the reload value
                let byte = io.value_from_rax(frame.rax) as u8;
                state.pit2_write_count += 1;
                match state.pit2_write_phase {
                    0 if state.pit2_access_mode == 1 => {
                        // lo-byte only
                        let reload = byte as u16;
                        state.pit2_reload = reload;
                        state.pit2_counter = if reload == 0 { 0xffff } else { reload };
                        state.pit2_read_phase = 0;
                        if state.pit2_write_count <= 8 {
                            crate::serial_println!("[TX1] pit2_out count={} value={:#x} access=lo reload={:#x} counter={:#x} rip={:#x} nrip={:#x}",
                                state.pit2_write_count, byte, state.pit2_reload, state.pit2_counter, snapshot.rip, snapshot.nrip);
                        }
                    }
                    0 if state.pit2_access_mode == 2 => {
                        // hi-byte only
                        let reload = (byte as u16) << 8;
                        state.pit2_reload = reload;
                        state.pit2_counter = if reload == 0 { 0xffff } else { reload };
                        state.pit2_read_phase = 0;
                        if state.pit2_write_count <= 8 {
                            crate::serial_println!("[TX1] pit2_out count={} value={:#x} access=hi reload={:#x} counter={:#x} rip={:#x} nrip={:#x}",
                                state.pit2_write_count, byte, state.pit2_reload, state.pit2_counter, snapshot.rip, snapshot.nrip);
                        }
                    }
                    0 => {
                        // lo/hi: first byte is low
                        state.pit2_reload = byte as u16;
                        state.pit2_write_phase = 1;
                        if state.pit2_write_count <= 8 {
                            crate::serial_println!("[TX1] pit2_out count={} value={:#x} access=lo/hi phase=0(lo) partial_reload={:#x} rip={:#x} nrip={:#x}",
                                state.pit2_write_count, byte, state.pit2_reload, snapshot.rip, snapshot.nrip);
                        }
                    }
                    _ => {
                        // lo/hi: second byte is high
                        state.pit2_reload |= (byte as u16) << 8;
                        let reload = state.pit2_reload;
                        state.pit2_counter = if reload == 0 { 0xffff } else { reload };
                        state.pit2_read_phase = 0;
                        state.pit2_write_phase = 0;
                        if state.pit2_write_count <= 8 {
                            crate::serial_println!("[TX1] pit2_out count={} value={:#x} access=lo/hi phase=1(hi) reload={:#x} counter={:#x} rip={:#x} nrip={:#x}",
                                state.pit2_write_count, byte, state.pit2_reload, state.pit2_counter, snapshot.rip, snapshot.nrip);
                        }
                    }
                }
            }
        }
        0xcf8 if io.size == 4 => {
            if !io.is_input {
                let value = io.value_from_rax(frame.rax) as u32;
                state.pci_cfg_addr = value;
                state.pci_cfg_addr_valid = (value & 0x80000000) != 0;
                
                let bus = (value >> 16) & 0xff;
                let dev = (value >> 11) & 0x1f;
                let func = (value >> 8) & 0x7;
                let reg = (value & 0xfc);
                
                if state.pci_cfg_write_count < 10 {
                    crate::serial_println!("[TZ0] pci_cfg_addr value={:#x} enabled={} bus={} dev={} func={} reg={:#x} rip={:#x} nrip={:#x}",
                        value, state.pci_cfg_addr_valid, bus, dev, func, reg, snapshot.rip, snapshot.nrip);
                }
            } else {
                io.write_rax(&mut frame.rax, state.pci_cfg_addr);
            }
        }
        0xcfc..=0xcff => {
            if io.is_input {
                let offset = io.port - 0xcfc;
                let bus = (state.pci_cfg_addr >> 16) & 0xff;
                let dev = (state.pci_cfg_addr >> 11) & 0x1f;
                let func = (state.pci_cfg_addr >> 8) & 0x7;
                let reg = (state.pci_cfg_addr & 0xfc) | (offset as u32);
                
                let value: u32 = match io.size {
                    1 => 0xff,
                    2 => 0xffff,
                    4 => 0xffffffff,
                    _ => 0,
                };
                
                state.pci_cfg_read_count += 1;
                crate::serial_println!("[TZ1] pci_cfg_read count={} port={:#x} size={} bus={} dev={} func={} reg={:#x} offset={} value={:#x} absent=true rip={:#x} nrip={:#x}",
                    state.pci_cfg_read_count, io.port, io.size, bus, dev, func, reg, offset, value, snapshot.rip, snapshot.nrip);
                
                io.write_rax(&mut frame.rax, value as u32);
            } else {
                state.pci_cfg_write_count += 1;
                let value = io.value_from_rax(frame.rax);
                let bus = (state.pci_cfg_addr >> 16) & 0xff;
                let dev = (state.pci_cfg_addr >> 11) & 0x1f;
                let func = (state.pci_cfg_addr >> 8) & 0x7;
                let offset = io.port - 0xcfc;
                let reg = (state.pci_cfg_addr & 0xfc) | (offset as u32);
                
                crate::serial_println!("[TZ2] pci_cfg_write_ignored count={} port={:#x} size={} value={:#x} bus={} dev={} func={} reg={:#x} absent=true rip={:#x} nrip={:#x}",
                    state.pci_cfg_write_count, io.port, io.size, value, bus, dev, func, reg, snapshot.rip, snapshot.nrip);
            }
        }
        IO_PORT_POST_DELAY => {
            if io.is_input {
                io.write_rax(&mut frame.rax, 0);
            }
        }
        _ if guest.emulate_pio(io, frame) => {}
        _ => {
            state.fail(LINUX_FAIL_BAD_IO);
            state.record_first_unsupported_port(io.port);
            crate::serial_println!(
                "[SVM][LINUX] unsupported IO port={:#x} in={} size={} rip={:#x} nrip={:#x}",
                io.port,
                io.is_input,
                io.size,
                snapshot.rip,
                snapshot.nrip
            );
            return Ok(false);
        }
    }

    advance_svm_linux_guest_rip(vmcb, snapshot, "ioio")?;
    Ok(!stop_after_emulation)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn handle_svm_linux_msr_exit(
    vmcb: &mut VmcbPage,
    guest: &mut SvmLinuxGuest,
    frame: &mut SvmExitFrame,
    snapshot: SvmExitSnapshot,
    state: &mut SvmLinuxRunState,
) -> Result<bool, SvmError> {
    let msr = frame.rcx as u32;
    let is_write = (snapshot.exitinfo1 & 1) != 0;
    let ok = if is_write {
        let value = ((frame.rdx & 0xffff_ffff) << 32) | (frame.rax & 0xffff_ffff);
        let emulated = guest.write_msr(vmcb, msr, value);
        if LINUX_GUEST_DEBUG {
            crate::serial_println!(
                "[SVM][LINUX][DBG] WRMSR msr={:#x} value={:#x} emulated={} rip={:#x}",
                msr,
                value,
                emulated,
                snapshot.rip
            );
        }
        emulated
    } else {
        match guest.read_msr(msr) {
            Some(value) => {
                frame.rax = (frame.rax & !0xffff_ffff) | (value & 0xffff_ffff);
                frame.rdx = (frame.rdx & !0xffff_ffff) | ((value >> 32) & 0xffff_ffff);
                if LINUX_GUEST_DEBUG {
                    crate::serial_println!(
                        "[SVM][LINUX][DBG] RDMSR msr={:#x} value={:#x} rip={:#x}",
                        msr,
                        value,
                        snapshot.rip
                    );
                }
                true
            }
            None => false,
        }
    };

    if !ok {
        state.fail(LINUX_FAIL_MSR);
        state.record_first_unsupported_msr(msr);
        crate::serial_println!(
            "[SVM][LINUX] unsupported {}MSR msr={:#x} exitinfo1={:#x} rip={:#x} nrip={:#x}",
            if is_write { "WR" } else { "RD" },
            msr,
            snapshot.exitinfo1,
            snapshot.rip,
            snapshot.nrip
        );
        return Ok(false);
    }

    advance_svm_linux_guest_rip(vmcb, snapshot, "msr")?;
    Ok(true)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn handle_svm_linux_npf_exit(
    guest: &SvmLinuxGuest,
    snapshot: SvmExitSnapshot,
    state: &mut SvmLinuxRunState,
    vmcb: &mut VmcbPage,
    frame: &SvmExitFrame,
) -> bool {
    let gpa = snapshot.exitinfo2;
    let is_write = (snapshot.exitinfo1 & (1 << 1)) != 0;
    
    if LINUX_GUEST_PML4_TRACE && gpa >= 0x2a46000 && gpa < 0x2a47000 && is_write {
        if state.targeted_pml4_write_armed {
            let offset = gpa - 0x2a46000;
            let entry_index = offset / 8;
            if entry_index == 0 {
                crate::serial_println!("[TU2] targeted_pml4_write rip={:#x} gpa={:#x} offset={:#x} entry_index=0 access=write", snapshot.rip, gpa, offset);
            } else {
                crate::serial_println!("[TU2] targeted_pml4_write_noise offset={:#x} entry_index={}", offset, entry_index);
            }
        }
        
        state.pml4_watch_hit_count += 1;
        crate::serial_println!("[TP1] pml4_write_watch_hit hit={} gpa={:#x} hpa={:#x} rip={:#x} nrip={:#x} access=write exitinfo1={:#x} exitinfo2={:#x}",
            state.pml4_watch_hit_count, gpa, guest.prepared.translate_gpa(gpa).map_or(0, |a| a.as_u64()), snapshot.rip, snapshot.nrip, snapshot.exitinfo1, snapshot.exitinfo2);
        
        let mut pml4_0 = 0;
        let mut pml4_1 = 0;
        let mut pml4_2 = 0;
        let mut pml4_273 = 0;
        let mut pml4_510 = 0;
        let mut pml4_511 = 0;
        if let Some(hpa) = guest.prepared.translate_gpa(0x2a46000) {
            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
            let pml4 = unsafe { core::slice::from_raw_parts(virt, 512) };
            pml4_0 = pml4[0];
            pml4_1 = pml4[1];
            pml4_2 = pml4[2];
            pml4_273 = pml4[273];
            pml4_510 = pml4[510];
            pml4_511 = pml4[511];
        }
        crate::serial_println!("[TP2] pml4_before pml4[0]={:#x} pml4[1]={:#x} pml4[2]={:#x} pml4[273]={:#x} pml4[510]={:#x} pml4[511]={:#x}",
            pml4_0, pml4_1, pml4_2, pml4_273, pml4_510, pml4_511);
            
        crate::serial_println!("[TP3] gpr rax={:#x} rbx={:#x} rcx={:#x} rdx={:#x} rdi={:#x} rsi={:#x} rsp={:#x} rbp={:#x}",
            frame.rax,
            frame.rbx, frame.rcx, frame.rdx, frame.rdi, frame.rsi,
            vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0),
            frame.rbp);
            
        let offset = gpa - 0x2a46000;
        crate::serial_println!("[TP5] likely_write_target_offset={:#x} likely_entry_index={}", offset, offset / 8);
        
        let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
        let mut initial_bytes = [0u8; 16];
        match translate_guest_va(cr3, snapshot.rip, guest) {
            Ok((_, rip_hpa)) => {
                let virt = (rip_hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
                let bytes = unsafe { core::slice::from_raw_parts(virt, 16) };
                initial_bytes.copy_from_slice(bytes);
                crate::serial_print!("[TU0] code_bytes_ok rip={:#x} cr3={:#x} gpa={:#x} hpa={:#x} bytes=[", snapshot.rip, cr3, rip_hpa, rip_hpa);
                for b in bytes { crate::serial_print!("{:02x} ", b); }
                crate::serial_println!("]");
                crate::serial_print!("[TP4] instruction_bytes=[");
                for b in bytes { crate::serial_print!("{:02x} ", b); }
                crate::serial_println!("]");
            }
            Err(reason) => {
                crate::serial_println!("[TU0] code_bytes_unavailable rip={:#x} cr3={:#x} reason={}", snapshot.rip, cr3, reason);
                crate::serial_println!("[TP4] instruction_bytes_unavailable reason={} rip={:#x} cr3={:#x}", reason, snapshot.rip, cr3);
            }
        }
        
        // Enter diff mode
        if let Some(hpa) = guest.prepared.translate_gpa(0x2a46000) {
            let _ = vmcb.write_u8(VMCB_CONTROL_TLB_CONTROL, 1);
            let clean = vmcb.read_u32(VMCB_CONTROL_CLEAN_BITS).unwrap_or(0);
            let _ = vmcb.write_u32(VMCB_CONTROL_CLEAN_BITS, clean & !0x10);
            
            unsafe {
                let npt_ptr = &guest.npt as *const Npt as *mut Npt;
                let _ = (*npt_ptr).map_4k(0x2a46000, hpa, NptPerms::rwx());
            }
            
            state.pml4_watch_armed = false;
            state.pml4_diff_single_step_active = true;
            state.pml4_diff_last_rip = snapshot.rip;
            state.pml4_diff_last_bytes = initial_bytes;
            state.last_pml4_0 = pml4_0;
            state.last_pml4_1 = pml4_1;
            state.last_pml4_273 = pml4_273;
            state.last_pml4_511 = pml4_511;
            
            // Set TF
            let rflags = vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0);
            state.pml4_watch_original_tf = (rflags & (1 << 8)) != 0;
            let _ = vmcb.write_u64(VMCB_SAVE_RFLAGS, rflags | (1 << 8));
            
            // Intercept #DB
            let intercepts = vmcb.read_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS).unwrap_or(0);
            let _ = vmcb.write_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS, intercepts | (1 << 1));
            
            crate::serial_println!("[TQ0] pml4_diff_mode_enter rip={:#x} pml4[0]={:#x} pml4[1]={:#x} pml4[273]={:#x} pml4[511]={:#x}", 
                snapshot.rip, pml4_0, pml4_1, pml4_273, pml4_511);
                
            return true;
        } else {
            crate::serial_println!("[TP7] watch_terminal reason=single_step_not_supported");
            state.fail(LINUX_FAIL_BAD_NPT);
            return false;
        }
    }

    let layout = guest.layout();
    state.fail(LINUX_FAIL_BAD_NPT);
    crate::serial_println!(
        "[SVM][LINUX] nested page fault gpa={:#x} error={:#x} rip={:#x} nrip={:#x}",
        gpa,
        snapshot.exitinfo1,
        snapshot.rip,
        snapshot.nrip
    );
    if gpa < layout.ram_bytes && guest.npt.translate(gpa).is_some() {
        crate::serial_println!(
            "[SVM][LINUX] NPF inside mapped guest RAM; stopping for investigation"
        );
    } else if gpa >= layout.ram_bytes {
        crate::serial_println!(
            "[SVM][LINUX] NPF outside delegated RAM: gpa={:#x} ram_bytes={:#x}",
            gpa,
            layout.ram_bytes
        );
    }
    false
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn handle_svm_linux_db_exit(
    guest: &SvmLinuxGuest,
    snapshot: SvmExitSnapshot,
    state: &mut SvmLinuxRunState,
    vmcb: &mut VmcbPage,
    frame: &SvmExitFrame,
) -> bool {
    if !LINUX_GUEST_PML4_TRACE { return true; }
    
    let mut pml4_0 = 0;
    let mut pml4_1 = 0;
    let mut _pml4_2 = 0;
    let mut pml4_273 = 0;
    let mut _pml4_510 = 0;
    let mut pml4_511 = 0;
    if let Some(hpa) = guest.prepared.translate_gpa(0x2a46000) {
        let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u64;
        let pml4 = unsafe { core::slice::from_raw_parts(virt, 512) };
        pml4_0 = pml4[0];
        pml4_1 = pml4[1];
        _pml4_2 = pml4[2];
        pml4_273 = pml4[273];
        _pml4_510 = pml4[510];
        pml4_511 = pml4[511];
    }
    
    state.pml4_diff_step_count += 1;
    
    let pre_rip = state.pml4_diff_last_rip;
    let pre_bytes = state.pml4_diff_last_bytes;
    let pre_gprs = state.pml4_diff_last_gprs;
    let post_rip = snapshot.rip;
    let post_gprs = [
        frame.rax,
        frame.rcx,
        frame.rdi,
        frame.rsi,
        vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0),
    ];
    
    let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
    let mut current_bytes = [0u8; 16];
    
    // Direct physical read for the instruction
    if post_rip == 0xffffffff82973b37 || post_rip == 0xffffffff82973bf6 {
        // We know from page walk that 0xffffffff82973b37 maps to GPA 0x2973b37
        // Let's calculate the GPA dynamically based on the 2MB page mapping
        let gpa = (post_rip & 0x1FFFFF) | 0x2800000;
        if let Some(hpa) = guest.prepared.translate_gpa(gpa) {
            let virt = (hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
            let bytes = unsafe { core::slice::from_raw_parts(virt, 16) };
            current_bytes.copy_from_slice(bytes);
            crate::serial_print!("[TU3] direct_phys_read rip={:#x} gpa={:#x} hpa={:#x} bytes=[", post_rip, gpa, hpa.as_u64());
            for b in bytes { crate::serial_print!("{:02x} ", b); }
            crate::serial_println!("]");
        }
    }
    match translate_guest_va(cr3, post_rip, guest) {
        Ok((_, rip_hpa)) => {
            let virt = (rip_hpa + crate::mm::address::DIRECT_MAP_OFFSET) as *const u8;
            let bytes = unsafe { core::slice::from_raw_parts(virt, 16) };
            current_bytes.copy_from_slice(bytes);
            crate::serial_print!("[TU0] code_bytes_ok rip={:#x} cr3={:#x} gpa={:#x} hpa={:#x} bytes=[", post_rip, cr3, rip_hpa, rip_hpa);
            for b in bytes { crate::serial_print!("{:02x} ", b); }
            crate::serial_println!("]");
        }
        Err(reason) => {
            crate::serial_println!("[TU0] code_bytes_unavailable rip={:#x} cr3={:#x} reason={}", post_rip, cr3, reason);
        }
    }
    
    let ring_idx = state.pml4_diff_ring_idx % 16;
    state.pml4_diff_ring_pre_rip[ring_idx] = pre_rip;
    state.pml4_diff_ring_post_rip[ring_idx] = post_rip;
    state.pml4_diff_ring_pre_bytes[ring_idx] = pre_bytes;
    state.pml4_diff_ring_pre_gprs[ring_idx] = pre_gprs;
    state.pml4_diff_ring_post_gprs[ring_idx] = post_gprs;
    state.pml4_diff_ring_idx += 1;
    
    state.pml4_diff_last_rip = post_rip;
    state.pml4_diff_last_bytes = current_bytes;
    state.pml4_diff_last_gprs = post_gprs;
    
    let old0 = state.last_pml4_0;
    let old1 = state.last_pml4_1;
    let old273 = state.last_pml4_273;
    let old511 = state.last_pml4_511;
    
    let changed = pml4_0 != old0 || pml4_1 != old1 || pml4_273 != old273 || pml4_511 != old511;
    
    if !changed {
        if state.pml4_diff_step_count <= 16 || state.pml4_diff_step_count % 32 == 0 {
            let rflags = vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0);
            crate::serial_println!("[TQ1] step={} pre_rip={:#x} post_rip={:#x} rflags={:#x} pml4[0]={:#x} pml4[1]={:#x} pml4[273]={:#x} pml4[511]={:#x}", 
                state.pml4_diff_step_count, pre_rip, post_rip, rflags, pml4_0, pml4_1, pml4_273, pml4_511);
        }
    } else {
        crate::serial_println!("[TQ2] pml4_changed step={} pre_rip={:#x} post_rip={:#x} old0={:#x} new0={:#x} old273={:#x} new273={:#x} old511={:#x} new511={:#x}",
            state.pml4_diff_step_count, pre_rip, post_rip, old0, pml4_0, old273, pml4_273, old511, pml4_511);
        crate::serial_println!("[TQ3] gpr rax={:#x} rbx={:#x} rcx={:#x} rdx={:#x} rdi={:#x} rsi={:#x} rsp={:#x} rbp={:#x}",
            frame.rax,
            frame.rbx, frame.rcx, frame.rdx, frame.rdi, frame.rsi,
            vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0),
            frame.rbp);
            
        crate::serial_print!("[TQ4] pre_instruction_bytes=[");
        for b in pre_bytes { crate::serial_print!("{:02x} ", b); }
        crate::serial_println!("]");
        
        crate::serial_println!("--- Ring buffer of last 16 steps ---");
        let total_recorded = if state.pml4_diff_ring_idx < 16 { state.pml4_diff_ring_idx } else { 16 };
        for i in 0..total_recorded {
            let idx = if state.pml4_diff_ring_idx < 16 { i } else { (state.pml4_diff_ring_idx - 16 + i) % 16 };
            let r_pre_rip = state.pml4_diff_ring_pre_rip[idx];
            let r_post_rip = state.pml4_diff_ring_post_rip[idx];
            let r_pre_bytes = state.pml4_diff_ring_pre_bytes[idx];
            
            let logical_step = if state.pml4_diff_ring_idx < 16 { i + 1 } else { state.pml4_diff_step_count as usize - 16 + i + 1 };
            
            crate::serial_print!("[TQ6] ring_step={} pre_rip={:#x} post_rip={:#x} pre_bytes=[", logical_step, r_pre_rip, r_post_rip);
            for b in r_pre_bytes { crate::serial_print!("{:02x} ", b); }
            crate::serial_println!("]");
        }
        crate::serial_println!("------------------------------------");
    }
    
    // REP STOS check
    if pre_rip == post_rip {
        if pre_bytes[0] == 0xf3 && pre_bytes[1] == 0x48 && pre_bytes[2] == 0xab {
            crate::serial_println!("[TU3] rep_stos_suspect rip={:#x} pre_rax={:#x} pre_rcx={:#x} pre_rdi={:#x} post_rcx={:#x} post_rdi={:#x}",
                pre_rip, pre_gprs[0], pre_gprs[1], pre_gprs[2], post_gprs[1], post_gprs[2]);
        } else {
            crate::serial_print!("[TU3] rep_stos_rejected rip={:#x} bytes=[", pre_rip);
            for b in pre_bytes { crate::serial_print!("{:02x} ", b); }
            crate::serial_println!("]");
        }
    }
    
    // Targeted NPT trap
    if LINUX_GUEST_PML4_TRACE && snapshot.rip == 0xffffffff82973b37 && !state.targeted_pml4_write_armed {
        if let Some(hpa) = guest.prepared.translate_gpa(0x2a46000) {
            unsafe {
                let npt_ptr = &guest.npt as *const Npt as *mut Npt;
                let _ = (*npt_ptr).map_4k(0x2a46000, hpa, NptPerms::ro());
            }
            let _ = vmcb.write_u8(VMCB_CONTROL_TLB_CONTROL, 1);
            let clean = vmcb.read_u32(VMCB_CONTROL_CLEAN_BITS).unwrap_or(0);
            let _ = vmcb.write_u32(VMCB_CONTROL_CLEAN_BITS, clean & !0x10);
            state.targeted_pml4_write_armed = true;
            crate::serial_println!("[TU2] targeted_pml4_write_armed for rip={:#x}", snapshot.rip);
        }
    }
    
    // Stop condition: Target entries hit
    if pml4_0 != old0 {
        crate::serial_println!("[TQ7] terminal reason=pml4_0_changed step={} old={:#x} new={:#x} rip={:#x}", state.pml4_diff_step_count, old0, pml4_0, snapshot.rip);
        state.fail(LINUX_FAIL_BAD_NPT);
        return false;
    }
    if pml4_273 != old273 {
        crate::serial_println!("[TQ7] terminal reason=pml4_273_changed step={} old={:#x} new={:#x} rip={:#x}", state.pml4_diff_step_count, old273, pml4_273, snapshot.rip);
        state.fail(LINUX_FAIL_BAD_NPT);
        return false;
    }
    
    // Stop condition: Max steps
    if state.pml4_diff_step_count >= state.pml4_diff_max_steps {
        crate::serial_println!("[TQ7] terminal reason=max_steps step={} pml4[0]={:#x} pml4[273]={:#x} pml4[511]={:#x}", state.pml4_diff_step_count, pml4_0, pml4_273, pml4_511);
        state.fail(LINUX_FAIL_BAD_NPT);
        return false;
    }
    
    state.last_pml4_0 = pml4_0;
    state.last_pml4_1 = pml4_1;
    state.last_pml4_273 = pml4_273;
    state.last_pml4_511 = pml4_511;
    
    true
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn advance_svm_linux_guest_rip(
    vmcb: &mut VmcbPage,
    snapshot: SvmExitSnapshot,
    label: &'static str,
) -> Result<(), SvmError> {
    if snapshot.nrip == 0 || snapshot.nrip == snapshot.rip {
        crate::serial_println!(
            "[SVM][LINUX] invalid nRIP for {}: rip={:#x} nrip={:#x}; no Linux byte-advance fallback",
            label,
            snapshot.rip,
            snapshot.nrip
        );
        return Err(SvmError::MissingCapability("nrips"));
    }
    vmcb.set_guest_rip(snapshot.nrip)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_emulate_linux_cpuid(leaf: u32, subleaf: u32) -> SvmCpuidResult {
    match leaf {
        0x0000_0000 => {
            let vendor = b"VeridianVM  ";
            SvmCpuidResult {
                eax: 0x0000_0007,
                ebx: u32::from_le_bytes([vendor[0], vendor[1], vendor[2], vendor[3]]),
                edx: u32::from_le_bytes([vendor[4], vendor[5], vendor[6], vendor[7]]),
                ecx: u32::from_le_bytes([vendor[8], vendor[9], vendor[10], vendor[11]]),
            }
        }
        0x0000_0001 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let edx_allowed = (1 << 0)
                | (1 << 3)
                | (1 << 4)
                | (1 << 5)
                | (1 << 6)
                | (1 << 8)
                | (1 << 13)
                | (1 << 15)
                | (1 << 16)
                | (1 << 19)
                | (1 << 23)
                | (1 << 24)
                | (1 << 25)
                | (1 << 26);
            let ecx_allowed = (1 << 0) | (1 << 13);
            SvmCpuidResult {
                eax: host.eax,
                ebx: 0,
                ecx: (host.ecx & ecx_allowed) | (1 << 31),
                edx: host.edx & edx_allowed,
            }
        }
        0x0000_0007 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let la57_bit = 1 << 16;
            let ecx_has_la57 = (host.ecx & la57_bit) != 0;
            let ecx = host.ecx & !la57_bit;
            crate::serial_println!("[TO4] cpuid_7_ecx={:#x} la57={} masked_la57={}", host.ecx, ecx_has_la57, true);
            SvmCpuidResult {
                eax: host.eax,
                ebx: host.ebx,
                ecx,
                edx: host.edx,
            }
        }
        0x8000_0000 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let max_ext = core::cmp::max(host.eax, 0x8000_0008);
            let supported = host.eax >= 0x8000_0008;
            crate::serial_println!("[TO2] cpuid_ext_max_before={:#x}", host.eax);
            crate::serial_println!("[TO2] cpuid_80000008_supported={}", supported);
            crate::serial_println!("[TO3] cpuid_80000000 eax={:#x}", max_ext);
            SvmCpuidResult {
                eax: max_ext,
                ebx: host.ebx,
                ecx: host.ecx,
                edx: host.edx,
            }
        }
        0x8000_0001 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let edx_allowed = (1 << 11) | (1 << 20) | (1 << 29);
            SvmCpuidResult {
                eax: 0,
                ebx: 0,
                ecx: host.ecx & 1,
                edx: (host.edx & edx_allowed) | (1 << 29),
            }
        }
        0x8000_0002 => svm_cpuid_brand_chunk(b"VeridianOS Linux"),
        0x8000_0003 => svm_cpuid_brand_chunk(b" Guest CPU      "),
        0x8000_0004 => svm_cpuid_brand_chunk(b"                "),
        0x8000_0008 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let eax = 40 | (48 << 8);
            crate::serial_println!("[TO3] cpuid_80000008 eax={:#x} phys_bits=40 virt_bits=48", eax);
            SvmCpuidResult {
                eax,
                ebx: host.ebx,
                ecx: host.ecx,
                edx: host.edx,
            }
        }
        _ => SvmCpuidResult {
            eax: 0,
            ebx: 0,
            ecx: 0,
            edx: 0,
        },
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_cpuid_brand_chunk(bytes: &[u8; 16]) -> SvmCpuidResult {
    SvmCpuidResult {
        eax: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        ebx: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        ecx: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        edx: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_cmos_value(index: u8) -> u8 {
    match index {
        0x00 => 0,
        0x02 => 0,
        0x04 => 0,
        0x06 => 4,
        0x07 => 1,
        0x08 => 7,
        0x09 => 26,
        0x0a => 0x20,
        0x0b => 0x06,
        0x0c => 0,
        0x0d => 0x80,
        0x32 => 20,
        _ => 0,
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_pci_config_absent_value(size: u8) -> u32 {
    match size {
        1 => 0xff,
        2 => 0xffff,
        4 => 0xffff_ffff,
        _ => 0,
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_is_mtrr_msr(msr: u32) -> bool {
    msr == IA32_MTRR_CAP
        || msr == IA32_MTRR_DEF_TYPE
        || (0x0000_0200..=0x0000_020f).contains(&msr)
        || (0x0000_0250..=0x0000_026f).contains(&msr)
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_decode_first_marker(value: u64) -> u64 {
    if value == LINUX_FIRST_UNSUPPORTED_NONE {
        0
    } else if value == LINUX_FIRST_MARKER_OVERFLOW {
        u64::MAX
    } else {
        value - 1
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

#[cfg(feature = "hypervisor-linux-smoke")]
unsafe fn read_tsc() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        asm!(
            "rdtsc",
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
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    {
        crate::serial_println!("[SVM] EFER before={:#x}", before);
        if (before & EFER_SVME) == 0 {
            crate::serial_println!("[SVM] enabling EFER.SVME");
            unsafe { write_msr(IA32_EFER, before | EFER_SVME) };
        } else {
            crate::serial_println!("[SVM] EFER.SVME already enabled");
        }
    }
    #[cfg(feature = "hypervisor-linux-smoke")]
    {
        if (before & EFER_SVME) == 0 {
            unsafe { write_msr(IA32_EFER, before | EFER_SVME) };
        }
    }
    
    let after = unsafe { read_msr(IA32_EFER) };
    if (after & EFER_SVME) == 0 {
        return Err(SvmError::MsrReadbackFailed("EFER.SVME"));
    }
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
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
    #[cfg(not(feature = "hypervisor-linux-smoke"))]
    crate::serial_println!("[SVM] VM_HSAVE_PA written");
    Ok(readback)
}

/// Execute VMRUN and snapshot guest GPRs after #VMEXIT.
/// AMD SVM takes the physical VMCB address in RAX. RAX itself is loaded from the
/// VMCB guest state on entry, while the other general registers are caller
/// supplied. VMLOAD/VMSAVE cover the SVM state that VMRUN does not switch
/// automatically.
/// 
/// Note: VM_HSAVE_PA is used by the hardware to save host state during VMRUN.
/// The `host_save_pa` passed to this stub is a software-managed VMCB page 
/// used for explicit VMLOAD/VMSAVE instructions, and should not be confused 
/// with VM_HSAVE_PA.
unsafe fn svm_vmrun_stub(vmcb_pa: u64, host_save_pa: u64, frame: *mut SvmExitFrame) -> u64 {
    let status: u64;
    unsafe {
        asm!(
            // 1. Save host callee-saved registers
            "push rbx",
            "push rbp",
            "push r12",
            "push r13",
            "push r14",
            "push r15",

            // 2. It is absolutely inevitable to use the stack [rsp + N] to store our 
            // pointers (vmcb_pa, host_save_pa, frame) because the guest execution 
            // will clobber ALL general-purpose registers (including r12-r15).
            // We push them so they are safely preserved across VMRUN.
            "push rdi", // [rsp + 16] = vmcb_pa
            "push rsi", // [rsp + 8]  = host_save_pa
            "push rdx", // [rsp + 0]  = frame

            // 3. VMSAVE host state
            "mov rax, [rsp + 8]",     // rax = host_save_pa
            "mov rcx, [rsp + 0]",
            "mov [rcx + 128], rax",
            ".byte 0x0f, 0x01, 0xdb", // VMSAVE

            // 4. VMLOAD guest state
            "mov rax, [rsp + 16]",    // rax = vmcb_pa
            "mov rcx, [rsp + 0]",
            "mov [rcx + 136], rax",
            ".byte 0x0f, 0x01, 0xda", // VMLOAD

            // FORCE-LOAD GS BASE DISABLED (11.8E-clean)
            "mov rcx, [rsp + 0]",

            // "mov eax, [rcx + 184]",
            // "mov edx, [rcx + 188]",
            // "push rcx",
            // "mov ecx, 0xc0000100", // IA32_FS_BASE
            // "wrmsr",
            // "pop rcx",

            // "mov eax, [rcx + 192]",
            // "mov edx, [rcx + 196]",
            // "push rcx",
            // "mov ecx, 0xc0000101", // IA32_GS_BASE
            // "wrmsr",
            // "pop rcx",

            // "mov eax, [rcx + 200]",
            // "mov edx, [rcx + 204]",
            // "push rcx",
            // "mov ecx, 0xc0000102", // IA32_KERNEL_GS_BASE
            // "wrmsr",
            // "pop rcx",

            // READ BACK TO VERIFY
            "mov ecx, 0xc0000100",
            "rdmsr",
            "mov rcx, [rsp + 0]",
            "mov [rcx + 168], eax",
            "mov [rcx + 172], edx",

            "mov ecx, 0xc0000101",
            "rdmsr",
            "mov rcx, [rsp + 0]",
            "mov [rcx + 120], eax",
            "mov [rcx + 124], edx",
            
            "mov ecx, 0xc0000102",
            "rdmsr",
            "mov rcx, [rsp + 0]",
            "mov [rcx + 176], eax",
            "mov [rcx + 180], edx",

            // 5. Load guest GPRs
            // Use RCX as a temporary pointer to the frame
            "mov rcx, [rsp + 0]",
            "mov rax, [rcx + 0]",
            "mov rbx, [rcx + 8]",
            "mov rdx, [rcx + 24]",
            "mov rsi, [rcx + 32]",
            "mov rdi, [rcx + 40]",
            "mov rbp, [rcx + 48]",
            "mov r8,  [rcx + 56]",
            "mov r9,  [rcx + 64]",
            "mov r10, [rcx + 72]",
            "mov r11, [rcx + 80]",
            "mov r12, [rcx + 88]",
            "mov r13, [rcx + 96]",
            "mov r14, [rcx + 104]",
            "mov r15, [rcx + 112]",
            // Finally load guest rcx
            "mov rcx, [rcx + 16]",

            // 6. VMRUN
            // We can safely read from [rsp + 16] because rsp is preserved 
            // by the host environment before VMRUN, and restored by hardware on #VMEXIT.
            "mov rax, [rsp + 16]",    // rax = vmcb_pa
            "push rcx",
            "mov rcx, [rsp + 8]",     // rcx = frame (shifted)
            "mov [rcx + 144], rax",
            "pop rcx",
            ".byte 0x0f, 0x01, 0xd8", // VMRUN

            // 7. #VMEXIT has occurred. Hardware restored host RSP.
            // Save guest GPRs back to frame.
            // We need a scratch register to hold the frame pointer. We'll use the stack 
            // temporarily to save the guest's RCX, then use RCX for the frame pointer.
            "push rcx",
            "mov rcx, [rsp + 8]",     // [rsp + 8] is frame (shifted by 1 push)
            "mov [rcx + 0], rax",
            "mov [rcx + 8], rbx",
            "mov [rcx + 24], rdx",
            "mov [rcx + 32], rsi",
            "mov [rcx + 40], rdi",
            "mov [rcx + 48], rbp",
            "mov [rcx + 56], r8",
            "mov [rcx + 64], r9",
            "mov [rcx + 72], r10",
            "mov [rcx + 80], r11",
            "mov [rcx + 88], r12",
            "mov [rcx + 96], r13",
            "mov [rcx + 104], r14",
            "mov [rcx + 112], r15",
            // Pop the guest's rcx and save it
            "pop rax",
            "mov [rcx + 16], rax",

            // 8. VMSAVE guest state
            "mov rax, [rsp + 16]",    // rax = vmcb_pa
            "mov rcx, [rsp + 0]",
            "mov [rcx + 152], rax",
            ".byte 0x0f, 0x01, 0xdb", // VMSAVE

            // 9. VMLOAD host state
            "mov rax, [rsp + 8]",     // rax = host_save_pa
            "mov rcx, [rsp + 0]",
            "mov [rcx + 160], rax",
            ".byte 0x0f, 0x01, 0xda", // VMLOAD

            // 10. Clean up our argument pushes
            "add rsp, 24",

            // 11. Return status = 0
            "xor eax, eax",

            // 12. Restore host callee-saved registers
            "pop r15",
            "pop r14",
            "pop r13",
            "pop r12",
            "pop rbp",
            "pop rbx",
            
            inlateout("rdi") vmcb_pa => _,
            inlateout("rsi") host_save_pa => _,
            inlateout("rdx") frame => _,
            lateout("rax") status,
            lateout("rcx") _,
            lateout("r8") _,
            lateout("r9") _,
            lateout("r10") _,
            lateout("r11") _,
        );
    }
    status
}
