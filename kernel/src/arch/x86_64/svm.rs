//! AMD SVM bring-up for explicit hypervisor paths.
//!
//! The default boot path never probes SVM, writes SVM MSRs, allocates VMCBs, or
//! executes VMRUN. The public probe remains CPUID-only. The explicit SVM smoke
//! path enables SVM, builds a tiny nested-paging guest, executes VMRUN once or
//! more, and stops cleanly on the bounded synthetic exit sequence.

#![allow(dead_code)]

use core::arch::asm;

// D9/I6: SvmPage and VmcbPage must not be Copy. The `impl Drop` on SvmPage
// makes it non-Copy (Rust forbids Copy on types with Drop). VmcbPage
// contains SvmPage, so it is transitively non-Copy. If someone re-adds
// `#[derive(Copy)]`, compilation fails with E0204.

use heapless::Vec;
use crate::irqmutex::IrqMutex as Mutex;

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
// Syscall/swapgs MSR block in the VMCB save area (AMD APM Vol. 2, Table B-1).
// Guest WRMSRs to these registers must land in the VMCB: SYSCALL, SYSENTER,
// SYSRET and SWAPGS read the architectural state from the VMCB, not from the
// emulator's shadow copy of the MSR file.
const VMCB_SAVE_STAR: usize = 0x600;
const VMCB_SAVE_LSTAR: usize = 0x608;
const VMCB_SAVE_CSTAR: usize = 0x610;
const VMCB_SAVE_SFMASK: usize = 0x618;
const VMCB_SAVE_KERNEL_GS_BASE: usize = 0x620;
const VMCB_SAVE_SYSENTER_CS: usize = 0x628;
const VMCB_SAVE_SYSENTER_ESP: usize = 0x630;
const VMCB_SAVE_SYSENTER_EIP: usize = 0x638;
const VMCB_SAVE_CR2: usize = 0x640;
const VMCB_SAVE_G_PAT: usize = 0x648;

/// Intercept bit 0 (VMCB offset 0x00c, intercept_misc1): physical
/// maskable-interrupt interception. Set only under linux-guest-preempt —
/// a pending host interrupt during guest mode then yields #VMEXIT 0x60
/// instead of vectoring into the guest's IDT.
#[cfg(feature = "linux-guest-preempt")]
const SVM_INTERCEPT_INTR: u64 = 1 << 0;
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
const LINUX_INIT_MARKER: &[u8] = b"Run /init as init process";
const LINUX_USERSPACE_MARKER: &[u8] = b"VeridianOS Linux guest init reached";
const LINUX_PANIC_MARKER: &[u8] = b"Kernel panic";
const LINUX_OOPS_MARKER: &[u8] = b"Oops";
/// Lane04 deep-init payload terminal marker (kernel/payloads/
/// linux-lane04deep): emitted after the payload's mount/procfs/dev/exec
/// sequence completes. A payload that never prints it simply falls back
/// to the post-userspace grace bound.
const LINUX_PAYLOAD_DONE_MARKER: &[u8] = b"lane04 deep-init sequence complete";
/// Lane04 interactive-session marker: the shell payload's /init writes
/// this line to the console (COM1) immediately before spawning the
/// shell on guest ttyS1. It opts the run into the interactive-session
/// budget — the post-init/post-userspace graces stop applying and the
/// run instead ends on the first of:
///   (a) the payload-done drain (shell exited → init emits DONE),
///   (b) COM2 quiet for `LINUX_SESSION_QUIET_EXITS` exits, or
///   (c) the absolute cap `LINUX_SESSION_MAX_EXITS` from the marker.
/// Payloads that never emit the marker keep the original contract —
/// every bound stays exit-budgeted either way.
const LINUX_SHELL_SESSION_MARKER: &[u8] = b"lane04 interactive shell up";
/// Quiet-exit bound for an armed interactive session: if neither the
/// guest nor the host has touched COM2 for this many exits the session
/// is declared idle and the run stops. Sized generously — an hlt-idle
/// guest burns exits at the nested-virt round-trip rate (~tens of µs
/// each), so this is a few wall-clock seconds of silence.
const LINUX_SESSION_QUIET_EXITS: u64 = 150_000;
/// Absolute session cap added to the marker's exit index — bounds a
/// session that never goes quiet (host keeps poking the socket).
const LINUX_SESSION_MAX_EXITS: u64 = 2_000_000;
// Bounded post-/init grace: after the kernel-side "Run /init" printk, payload
// PID 1 still needs a bounded window of VM-exits to emit its userspace banner
// (docs/phase-11_5-linux-guest-payload.md). The post-userspace window is no
// longer a trailing drain: the deep-init payload emits the contract marker
// *first* and then mounts filesystems, reads /proc and fork+execs a helper —
// tens of thousands of exits of real work — while a payload that prints the
// completion marker ends the run after the short drain bound instead.
// Accumulator-PIT note (lane04): these graces are counted in VM-exits,
// and the exit count buys less guest progress now that the timer is
// real — delay/probe loops calibrated against a truthful wall clock
// (i8042 waits, udelay spin windows) take the exits their *measured*
// time requires rather than collapsing under the old exit-rate
// jiffies. Sized for the corrected timing regime.
const LINUX_POST_INIT_GRACE_EXITS: u64 = 96_000;
const LINUX_POST_USERSPACE_GRACE_EXITS: u64 = 120_000;
/// Post-completion drain: enough exits for the payload's trailing
/// poweroff attempt (printk bytes + the ACPI/reset port poke) to land
/// or fail before the VM stops.
const LINUX_PAYLOAD_DRAIN_EXITS: u64 = 2_048;
const UART_COM1_BASE: u16 = 0x03f8;
const UART_COM1_LAST: u16 = UART_COM1_BASE + 7;
/// COM2 — the lane04 interactive transport. Guest ttyS1 (0x2f8, IRQ3) is
/// emulated by `SvmLinuxUart2` and bridged byte-for-byte onto the
/// machine's physical COM2 (`crate::serial::SERIAL2`), which QEMU wires
/// to the second `-serial` backend (a unix socket under the WSL2-KVM
/// profile). Transport-only: no GCP framing lives here — COM1 remains
/// the lane05 protocol channel.
const UART_COM2_BASE: u16 = 0x02f8;
const UART_COM2_LAST: u16 = UART_COM2_BASE + 7;
const UART_RBR_THR_DLL: u16 = 0;
const UART_IER_DLM: u16 = 1;
const UART_IIR_FCR: u16 = 2;
const UART_LCR: u16 = 3;
const UART_MCR: u16 = 4;
const UART_LSR_OFFSET: u16 = 5;
const UART_MSR: u16 = 6;
const UART_SCR: u16 = 7;
const UART_LCR_DLAB: u8 = 1 << 7;
// Interrupt/line-status bit values are owned by the shared pure module
// `arch::x86_64::uart16550` (THRI/RDAI pending conditions and the IIR
// priority readback all live there now, shared with the VMX backend) —
// the aliases below keep the local names the register-file code was
// written against. Note on the THRI model: real 16550 semantics report
// `IIR.THRI` pending whenever IER.THRI is armed and THR is empty; the
// guest 8250 `__start_tx` reads IIR immediately after arming THRI and
// pushes the xmit ring synchronously when it sees that code — without
// it, guest tty writes sit in the xmit buffer forever waiting on a TX
// interrupt the model would never deliver.
const UART_IIR_NO_INTERRUPT: u8 = super::uart16550::IIR_NO_INTERRUPT;
/// FCR bit: reset/discard the receive FIFO.
#[cfg(feature = "guest-control")]
const UART_FCR_CLEAR_RX: u8 = 1 << 1;
const UART_LSR_DR: u8 = super::uart16550::LSR_DR;
const UART_LSR_THRE: u8 = super::uart16550::LSR_THRE;
const UART_LSR_TEMT: u8 = super::uart16550::LSR_TEMT;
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
const PC_SPEAKER: u16 = 0x0061;
const PS2_STATUS_CMD: u16 = 0x0064;
const PCI_CONFIG_ADDRESS_FIRST: u16 = 0x0cf8;
const PCI_CONFIG_ADDRESS_LAST: u16 = 0x0cfb;
const PCI_CONFIG_DATA_FIRST: u16 = 0x0cfc;
const PCI_CONFIG_DATA_LAST: u16 = 0x0cff;
const ACPI_PM_BASE: u16 = 0xc000;
const ACPI_PM_LAST: u16 = 0xc00b;

const SVM_EXIT_INTR: u64 = 0x060;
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

    fn ensure_hsave(&mut self) -> Result<&mut SvmPage, SvmError> {
        if self.hsave.is_none() {
            self.hsave = Some(SvmPage::new_zeroed("svm-hsave")?);
        }
        Ok(self.hsave.as_mut().expect("HSAVE was allocated"))
    }

    fn ensure_vmcb(&mut self) -> Result<&mut VmcbPage, SvmError> {
        if self.vmcb.is_none() {
            self.vmcb = Some(VmcbPage::new_zeroed()?);
        }
        Ok(self.vmcb.as_mut().expect("VMCB was allocated"))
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
        let _ = pmm.free(self.phys, self.order);
    }
}

impl SvmPage {
    fn new_zeroed(kind: &'static str) -> Result<Self, SvmError> {
        Self::new_zeroed_order(kind, 0)
    }

    fn new_zeroed_order(kind: &'static str, order: usize) -> Result<Self, SvmError> {
        let phys = {
            let mut pmm = PMM.lock();
            // LANE-09 r2: under one PMM hold the feasibility check is
            // EXACT — `allocate(order)` can only fail when no free block
            // of order >= `order` exists, i.e. `largest_free_order() <
            // order`. Refuse early with the contiguity ceiling logged so
            // a fragmented pool (largest < order at high free_frames)
            // is distinguishable from a drained one in the boot log;
            // the `ok_or` arm stays as the unreachable-in-principle
            // backstop.
            match pmm.largest_free_order() {
                Some(largest) if largest >= order => {}
                largest => {
                    crate::serial_println!(
                        "[MM] svm page kind={} order={} refused: largest-free-order={:?} free-frames={}",
                        kind,
                        order,
                        largest,
                        pmm.free_frames()
                    );
                    return Err(SvmError::OutOfMemory(kind));
                }
            }
            pmm.allocate(order).ok_or(SvmError::OutOfMemory(kind))?
        };
        if !phys.is_aligned() {
            let _ = PMM.lock().free(phys, order);
            return Err(SvmError::BadAlignment(kind));
        }

        let virt = match phys.as_u64().checked_add(DIRECT_MAP_OFFSET) {
            Some(v) => v,
            None => {
                let _ = PMM.lock().free(phys, order);
                return Err(SvmError::BadAlignment(kind));
            }
        };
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

/// §2.1 SVM intercept bitmaps — the `Vm`-owned IOPM (order-2, ≥ the
/// 12 KiB APM table) and MSRPM (order-1, 8 KiB) pages shared by every
/// vCPU of the `Vm` (`crate::vm::VmBackendState::Svm`). Each vCPU's
/// VMCB names the same bases via `VmcbPage::set_iopm_base` /
/// `set_msrpm_base` at provision time, and
/// `VmcbPage::set_io_msr_bitmap_intercepts` arms the misc1
/// `SVM_INTERCEPT_IOIO`/`SVM_INTERCEPT_MSR` consult bits.
///
/// Zeroed pages = "nothing intercepted" — the bitmap is exactly the
/// recorded §2.1 policy (the `Vm`'s intercept tracker), never the
/// built-in stub guest tables' intercept-everything posture.
#[derive(Debug)]
pub struct SvmInterceptBitmaps {
    iopm: SvmPage,
    msrpm: SvmPage,
}

impl SvmInterceptBitmaps {
    /// Allocate the IOPM/MSRPM blocks — `pub(crate)` for
    /// `crate::vm::provision_vm_state`. Same orders as the smoke/Linux
    /// guests (`IOPM_ORDER`, `MSRPM_ORDER`).
    pub(crate) fn new() -> Result<Self, SvmError> {
        Ok(Self {
            iopm: SvmPage::new_zeroed_order("svm-vm-iopm", IOPM_ORDER)?,
            msrpm: SvmPage::new_zeroed_order("svm-vm-msrpm", MSRPM_ORDER)?,
        })
    }

    /// Physical base for `VMCB_CONTROL_IOPM_BASE_PA`.
    pub(crate) fn iopm_phys(&self) -> u64 {
        self.iopm.phys.as_u64()
    }

    /// Physical base for `VMCB_CONTROL_MSRPM_BASE_PA`.
    pub(crate) fn msrpm_phys(&self) -> u64 {
        self.msrpm.phys.as_u64()
    }

    fn bytes_of(page: &mut SvmPage) -> &'static mut [u8] {
        // SAFETY: `virt` is `phys + DIRECT_MAP_OFFSET` for a live PMM
        // block owned by the bitmap set; `&mut SvmPage` keeps the
        // borrow exclusive for the caller's `&mut self` span.
        unsafe { core::slice::from_raw_parts_mut(page.virt as *mut u8, page.bytes) }
    }

    /// Program one MSR record into the MSRPM (per-direction set/clear —
    /// [`intercept_bitmaps::svm_msrpm_program`]).
    pub(crate) fn program_msr(
        &mut self,
        msr: u32,
        read: bool,
        write: bool,
    ) -> Result<(), crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError> {
        crate::arch::x86_64::intercept_bitmaps::svm_msrpm_program(
            Self::bytes_of(&mut self.msrpm),
            msr,
            read,
            write,
        )
    }

    /// Rebuild the IOPM window from the `Vm`'s recorded `(port, size)`
    /// policy ([`intercept_bitmaps::svm_iopm_rebuild`]).
    pub(crate) fn rebuild_io(
        &mut self,
        records: &[(u16, u8)],
    ) -> Result<(), crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError> {
        crate::arch::x86_64::intercept_bitmaps::svm_iopm_rebuild(
            Self::bytes_of(&mut self.iopm),
            records,
        )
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
    /// §9.5/lane04 ordering pin: set by `retire()` when the root's
    /// ASID-scoped flush obligation has been issued on the whole run-CPU
    /// mask. `Drop` frees the table pages — the R0.5 `GuestMemory` path
    /// must call `retire()` first so a PMM page reuse can never produce
    /// a still-translated NPT root. (The standalone smoke/Linux paths
    /// drop without retiring — audit marker, not a Drop gate.)
    retired: bool,
}

impl Npt {
    pub fn new() -> Result<Self, NptError> {
        let pml4 = npt_alloc_zeroed_page("npt-pml4")?;
        let mut table_pages = Vec::new();
        if table_pages.push(pml4).is_err() {
            let _ = PMM.lock().free(pml4, 0);
            return Err(NptError::TableTrackerFull);
        }
        crate::serial_println!("[SVM] NPT root allocated pa={:#x}", pml4.as_u64());
        Ok(Self {
            pml4,
            table_pages,
            retired: false,
        })
    }

    pub fn map_4k(&mut self, gpa: u64, hpa: PhysAddr, perms: NptPerms) -> Result<(), NptError> {
        self.map_4k_inner(gpa, hpa, perms, true)
    }

    /// Remove one 4 KiB guest-physical mapping. The intermediate table
    /// pages are retained for teardown (§9.2 `table_pages`).
    pub fn unmap_4k(&mut self, gpa: u64) -> Result<(), NptError> {
        if (gpa & (PAGE_SIZE - 1)) != 0 {
            return Err(NptError::BadAlignment);
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        unsafe {
            let pml4e = npt_table_mut(self.pml4)[pml4_i];
            if pml4e & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            let pdpte = npt_table_mut(PhysAddr::new(pml4e & NPT_ADDR_MASK))[pdpt_i];
            if pdpte & NPT_PRESENT == 0 {
                return Err(NptError::BadMapping);
            }
            let pde = npt_table_mut(PhysAddr::new(pdpte & NPT_ADDR_MASK))[pd_i];
            if pde & NPT_PRESENT == 0 {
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

    /// §9.5 ordering pin — mark the root retired (its ASID-scoped flush
    /// obligation issued) and hand back the `n_cr3` value the retired
    /// guest translations were tagged by.  Called by the `GuestMemory`
    /// teardown before `Drop` frees the table pages.
    pub fn retire(&mut self) -> u64 {
        self.retired = true;
        self.pml4.as_u64()
    }

    /// Whether `retire()` has run (audit/debug pin).
    #[allow(dead_code)]
    pub fn is_retired(&self) -> bool {
        self.retired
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
                let _ = PMM.lock().free(child, 0);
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
            let _ = pmm.free(*page, 0);
        }
    }
}

fn npt_alloc_zeroed_page(kind: &'static str) -> Result<PhysAddr, NptError> {
    let phys = {
        let mut pmm = PMM.lock();
        pmm.allocate(0).ok_or(NptError::OutOfMemory(kind))?
    };
    if !phys.is_aligned() {
        let _ = PMM.lock().free(phys, 0);
        return Err(NptError::BadAlignment);
    }
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or(NptError::BadAlignment)?;
    unsafe {
        core::ptr::write_bytes(
            virt as *mut u8,
            0,
            PAGE_SIZE as usize,
        );
    }
    Ok(phys)
}

unsafe fn npt_table_mut(phys: PhysAddr) -> &'static mut [u64; 512] {
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .expect("npt_table_mut: phys + DIRECT_MAP_OFFSET overflow");
    unsafe { &mut *(virt as *mut [u64; 512]) }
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
            let addr = self
                .code
                .virt
                .checked_add((offset + i) as u64)
                .ok_or(SvmError::UnexpectedSmokeInstruction(label))?;
            let actual = unsafe { core::ptr::read(addr as *const u8) };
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
    cpl: u8,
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
            cpl: vmcb.read_u8(VMCB_SAVE_CPL)?,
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
        unsafe {
            core::ptr::write_bytes(self.virt() as *mut u8, 0, PAGE_SIZE as usize);
        }
    }

    pub fn write_u8(&mut self, offset: usize, value: u8) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u8>())?;
        let ptr = self.field_ptr(offset)?;
        unsafe { core::ptr::write_unaligned(ptr as *mut u8, value) };
        Ok(())
    }

    pub fn write_u16(&mut self, offset: usize, value: u16) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u16>())?;
        let ptr = self.field_ptr(offset)?;
        unsafe { core::ptr::write_unaligned(ptr as *mut u16, value) };
        Ok(())
    }

    pub fn write_u32(&mut self, offset: usize, value: u32) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u32>())?;
        let ptr = self.field_ptr(offset)?;
        unsafe { core::ptr::write_unaligned(ptr as *mut u32, value) };
        Ok(())
    }

    pub fn write_u64(&mut self, offset: usize, value: u64) -> Result<(), SvmError> {
        self.check_offset(offset, core::mem::size_of::<u64>())?;
        let ptr = self.field_ptr(offset)?;
        unsafe { core::ptr::write_unaligned(ptr as *mut u64, value) };
        Ok(())
    }

    pub fn read_u8(&self, offset: usize) -> Result<u8, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u8>())?;
        let ptr = self.field_ptr(offset)?;
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u8) })
    }

    pub fn read_u16(&self, offset: usize) -> Result<u16, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u16>())?;
        let ptr = self.field_ptr(offset)?;
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u16) })
    }

    pub fn read_u32(&self, offset: usize) -> Result<u32, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u32>())?;
        let ptr = self.field_ptr(offset)?;
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u32) })
    }

    pub fn read_u64(&self, offset: usize) -> Result<u64, SvmError> {
        self.check_offset(offset, core::mem::size_of::<u64>())?;
        let ptr = self.field_ptr(offset)?;
        Ok(unsafe { core::ptr::read_unaligned(ptr as *const u64) })
    }

    fn field_ptr(&self, offset: usize) -> Result<u64, SvmError> {
        self.virt()
            .checked_add(offset as u64)
            .ok_or(SvmError::VmcbOffsetOutOfRange(offset))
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

    /// `int_vector` at VMCB control offset `0x64` (R0.5 §2.4).
    pub fn set_int_vector(&mut self, vector: u32) -> Result<(), SvmError> {
        self.write_u32(0x64, vector)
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

    /// §2.1: arm or disarm the IOPM/MSRPM consult bits
    /// (`SVM_INTERCEPT_IOIO` misc1 bit 27, `SVM_INTERCEPT_MSR` bit 28) —
    /// the VMCB-side switch that makes the `Vm`-owned bitmap pages
    /// authoritative for I/O and MSR exits. Without these bits the
    /// guest's port/MSR accesses never consult the maps at all.
    pub(crate) fn set_io_msr_bitmap_intercepts(&mut self, enable: bool) -> Result<(), SvmError> {
        let mut misc1 = self.read_u64(VMCB_CONTROL_INTERCEPT_MISC1)?;
        if enable {
            misc1 |= SVM_INTERCEPT_IOIO | SVM_INTERCEPT_MSR;
        } else {
            misc1 &= !(SVM_INTERCEPT_IOIO | SVM_INTERCEPT_MSR);
        }
        self.write_u64(VMCB_CONTROL_INTERCEPT_MISC1, misc1)
    }

    /// Lane04 linux-guest-preempt: arm or disarm the physical-INTR
    /// intercept — a pending host interrupt (the 10 ms LAPIC periodic
    /// source armed for the run) then pulls a #VMEXIT out of the guest
    /// instead of vectoring into the guest's IDT, so the exit loop gets
    /// a bounded-cadence boundary to inject accrued IRQ0 ticks even
    /// while the guest never halts.
    #[cfg(feature = "linux-guest-preempt")]
    pub(crate) fn set_intr_intercept(&mut self, enable: bool) -> Result<(), SvmError> {
        let mut misc1 = self.read_u64(VMCB_CONTROL_INTERCEPT_MISC1)?;
        if enable {
            misc1 |= SVM_INTERCEPT_INTR;
        } else {
            misc1 &= !SVM_INTERCEPT_INTR;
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
    let cpu_id = crate::mm::tlb::current_cpu_index();
    if cpu_id != 0 {
        return Err(SvmError::NonBootstrapCpu(cpu_id));
    }

    let vm_cr = validate_vm_cr()?;
    let (efer_before, efer_after) = enable_svme()?;

    let mut host = BSP_SVM.lock();
    let hsave = host.ensure_hsave()?;
    let hsave_pa = hsave.phys.as_u64();
    crate::serial_println!("[SVM] HSAVE allocated pa={:#x}", hsave_pa);
    let vm_hsave_readback = write_vm_hsave_pa(hsave_pa)?;

    let vmcb = host.ensure_vmcb()?;
    prepare_vmcb_minimal_smoke(vmcb, caps)?;
    let vmcb_pa = vmcb.phys();
    host.state = SvmInitState::Enabled;

    Ok(SvmInitReport {
        capabilities: caps,
        vm_cr,
        efer_before,
        efer_after,
        hsave_pa,
        vm_hsave_readback,
        vmcb_pa,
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
        let mut host = BSP_SVM.lock();
        host.vmcb
            .take()
            .ok_or(SvmError::MissingCapability("svm-vmcb"))?
    };
    let result =
        prepare_vmcb_synthetic_smoke(&mut vmcb, report.capabilities, &guest).and_then(|()| {
            run_svm_smoke_guest(&mut vmcb, report.capabilities, report.hsave_pa, &guest)
        });
    {
        let mut host = BSP_SVM.lock();
        host.vmcb = Some(vmcb);
    }
    result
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
    // The smoke runs the same session shape as the console path — a
    // session-owned VMCB + cumulative run state — with console_mode
    // off. It can never detach (`drain_console_com1` no-ops), so every
    // end takes the §9.5 teardown: ASID flush on the run-CPU history,
    // then free. No park possible.
    let mut session = SvmGuestSession::new_fresh(report.capabilities, false)?;
    let result = prepare_vmcb_linux_guest(&mut session.vmcb, report.capabilities, &session.guest)
        .and_then(|()| {
            run_svm_linux_guest(&mut session, report.hsave_pa)
                .map(|(report, _outcome)| report)
        });
    teardown_svm_guest_session(session);
    result
}

/// The `SYS_GUEST_RUN` entry — the console-mode sibling of
/// `launch_linux_guest_smoke`. Same capability gates; the difference is
/// the session lifecycle:
///
/// * A `~.` detach ends the run at a boundary with
///   `GUEST_RUN_END_DETACH` and the whole `SvmGuestSession` PARKS —
///   session-owned VMCB (frozen vCPU), guest RAM, NPT, COM2 transport
///   ring, cumulative run state. The parked guest executes nothing
///   while detached (no CPU — there is no background vCPU driver) but
///   stays fully resident.
/// * The next `GUEST_RUN_OP_ATTACH` RESUMES that park: same NPT, same
///   ASID, same COM2 ring, same `~ #` context — `prepare_resume`
///   clears the detach latch, resets the line-start escape parser,
///   and rebases the tick accumulator so the detached interval is not
///   charged as owed ticks. `init_bsp_svm` still runs first — it is
///   what restores `EFER.SVME`/`VM_HSAVE_PA` after a kill's scrub.
/// * Any non-detach end (poweroff/quiet/cap/fault) or `op=KILL`/`FRESH`
///   takes `teardown_svm_guest_session`: the merged §9.5 doorbell
///   issues `SvmAsidFlush` on the recorded run-CPU history, then the
///   guest frees.
#[cfg(feature = "hypervisor-linux-smoke")]
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_console(
    force_fresh: bool,
) -> Result<crate::guest_console::GuestConsoleOutcome, SvmError> {
    launch_linux_guest_console_impl(force_fresh, None)
}

/// `GUEST_RUN_OP_EXEC` entry (`guest exec <cmd>`): the console
/// launcher's scripted-exec sibling. `cmd` is the validated command
/// line staged by `sys_guest_run` (non-empty, <= `GUEST_EXEC_CMD_MAX`,
/// no CR/LF) — the run arms `state.exec` with it so the bounded loop
/// types `<cmd>` + `echo __VGX_$?__` into the guest's ttyS1 and ends
/// when the `__VGX_<status>__` marker lands. Same resume-or-fresh
/// lifecycle as attach: a parked session resumes for the exec and
/// re-parks at its end.
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn launch_linux_guest_exec(
    force_fresh: bool,
    cmd: &[u8],
) -> Result<crate::guest_console::GuestConsoleOutcome, SvmError> {
    launch_linux_guest_console_impl(force_fresh, Some(cmd))
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn launch_linux_guest_console_impl(
    force_fresh: bool,
    exec_cmd: Option<&[u8]>,
) -> Result<crate::guest_console::GuestConsoleOutcome, SvmError> {
    let caps = init_bsp_probe()?;
    log_linux_svm_capability_gate(caps);

    if !crate::arch::x86_64::vmx::linux_guest_payload_present() {
        return Err(SvmError::MissingCapability("linux-payload"));
    }
    if !caps.features.nested_paging {
        return Err(SvmError::MissingCapability("np"));
    }
    if !caps.features.nrips {
        return Err(SvmError::MissingCapability("nrips"));
    }

    let report = init_bsp_svm()?;

    // One lock for the whole lifecycle: the session lives INSIDE
    // `PARKED_GUEST_SESSION` from construction through run and park —
    // never moved by value. The previous take/`match`/re-store flow
    // materialized the ~49 KiB `SvmGuestSession` on the stack three to
    // five times per launch (`Option::take`, the match-arm move, the
    // `session` local, the re-park write, the teardown argument); under
    // debug codegen those frames pushed the private launch stack past
    // its 2 MiB band on 2026-10-23 and the underflow zeroed
    // `DIRECT_MAP_READY` (~3 KiB below the guard base) — every
    // subsequent `phys_to_ptr` fell back to identity and the next PMM
    // block deref faulted on the raw phys address. Construction,
    // resume-prep, run, park, and §9.5 teardown all happen in place
    // now; the only by-value session frame left is `new_fresh`'s
    // single sret destination.
    let mut parked = PARKED_GUEST_SESSION.lock();

    // `guest new` (op=FRESH): a parked session is retired through the
    // §9.5 teardown before this boot — a forced-fresh attach can never
    // alias a live session.
    if force_fresh && parked.is_some() {
        teardown_svm_guest_session(&mut parked);
    }

    let resumed = parked.is_some();
    if resumed {
        let session = parked.as_mut().unwrap();
        session.prepare_resume();
        crate::serial_println!(
            "[GCONS] resumed session #{} — vCPU parked at rip={:#x}",
            session.session_id,
            session.vmcb.read_u64(VMCB_SAVE_RIP).unwrap_or(0)
        );
    } else {
        // `*parked = Some(_)` writes the session straight into the
        // static slot — no take, no re-park move.
        *parked = Some(SvmGuestSession::new_fresh(report.capabilities, true)?);
        let prep = {
            let session = parked.as_mut().unwrap();
            session.session_id = crate::guest_console::next_guest_session_id();
            prepare_vmcb_linux_guest(&mut session.vmcb, report.capabilities, &session.guest)
        };
        if let Err(err) = prep {
            // A session that never ran a VMRUN has no ASID residency —
            // the plain in-place drop frees RAM/NPT honestly (retire()
            // is required only for a root that guest code translated
            // through).
            *parked = None;
            return Err(err);
        }
        crate::serial_println!(
            "[GCONS] new session #{} — fresh lane-04 guest boot",
            parked.as_ref().unwrap().session_id
        );
    }

    // Console mode: guest COM2 TX mirrors verbatim onto COM1 (the
    // operator's wire) alongside the physical COM2 socket transport.
    parked.as_mut().unwrap().guest.uart2.console_mirror = true;

    // `guest exec`: arm the scripted-session driver on the run state.
    // The prompt gate (`need_prompt`) stays on unless the cumulative
    // state PROVES the shell was already armed when this session last
    // ran — a resumed post-shell park types immediately (type-ahead
    // into the shell's blocked read), while a fresh boot or a pre-shell
    // park waits for the `~ # `+ESC prompt signature so the line can
    // never be FCR-dropped before the guest opens ttyS1. `arm` failing
    // after the syscall-layer validation is a kernel bug; it is
    // reported (never silently dropped) and the session tears down.
    if let Some(cmd) = exec_cmd {
        let need_prompt = !parked.as_ref().unwrap().state.shell_session;
        if !parked.as_mut().unwrap().state.exec.arm(cmd, need_prompt) {
            crate::serial_println!(
                "[GCONS] exec arm failed post-validation (len={}) — refusing",
                cmd.len()
            );
            return Err(SvmError::MissingCapability("exec-cmd"));
        }
        crate::serial_println!(
            "[GCONS] exec armed: {}B command, prompt_gate={}",
            cmd.len(),
            need_prompt
        );
    }

    let result = run_svm_linux_guest(parked.as_mut().unwrap(), report.hsave_pa);

    match result {
        Ok((_report, mut outcome)) => {
            outcome.resumed = resumed;
            outcome.session_id = parked.as_ref().unwrap().session_id;
            // Exec-aware disposition: with an exec armed the park rule
            // widens — the marker-completed EXEC end, a `~.` abort, and
            // a quiet/cap bound hit while the shell session was armed
            // all leave a live resumable guest, so the session parks
            // rather than tearing down (the exec's marker may still
            // land on the next attach). POWEROFF/FAULT still tear down.
            match crate::guest_console::session_disposition_exec(
                exec_cmd.is_some(),
                outcome.detached,
                outcome.end_reason,
                parked.as_ref().map(|s| s.state.shell_session).unwrap_or(false),
            ) {
                crate::guest_console::SessionDisposition::Park => {
                    crate::serial_println!(
                        "[GCONS] session #{} parked — 'guest' resumes, 'guest kill' tears down",
                        outcome.session_id
                    );
                    outcome.parked = true;
                    // Already resident in the static — park is a no-op.
                }
                crate::guest_console::SessionDisposition::Teardown => {
                    teardown_svm_guest_session(&mut parked);
                }
            }
            Ok(outcome)
        }
        Err(err) => {
            // A failed run retires the session through the same §9.5
            // path — a half-launched guest never parks.
            teardown_svm_guest_session(&mut parked);
            Err(err)
        }
    }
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
        userspace_seen: false,
        payload_done_seen: false,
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

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy, Default)]
struct SvmLinuxUartEvent {
    byte_emitted: bool,
    line_flushed: bool,
    linux_version_seen: bool,
    init_reached: bool,
    userspace_seen: bool,
    payload_done_seen: bool,
    panic_seen: bool,
    /// The lane04 shell payload announced an interactive COM2 session —
    /// arms the session budget in `SvmLinuxRunState`.
    shell_session_open: bool,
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
    /// GCP session bound to this UART's byte stream (lane05 r3): guest
    /// THR writes feed the protocol decoder, RBR reads drain the
    /// channel's TX queue, LSR.DR / IIR.RDAI reflect queue occupancy.
    /// Present only when `guest-control` is compiled in.
    #[cfg(feature = "guest-control")]
    channel: crate::guest_control::channel::GuestChannel,
    /// Level-latch for the COM1 (IRQ4) injection edge: asserted after an
    /// EVENTINJ while any UART interrupt source (RX data under the
    /// channel, or the THR-empty condition) is pending, cleared when all
    /// sources drain — a level-triggered line reasserts only after the
    /// guest services the cause.
    irq_asserted: bool,
}

/// Local supervisor HELLO for the GCP channel on COM1 (lane05 r3). The
/// offer is the ratified request-direction root plus whatever extension
/// drafts are compiled (`EXTENSION_FEATURES` folds to
/// `FEATURE_GUEST_EXEC` under `gcp-exec`, else 0 — the feature tables
/// enforce that mask either way). Identity fields are per-launch
/// constants: opaque instance tags, not authentication material. The
/// version span is 1.0..=1.1 so a non-zero feature word is legal, and
/// `max_message_len` advertises the channel's real RX bound — a peer
/// sending a bigger frame is honestly told its size limit up front.
#[cfg(feature = "guest-control")]
fn svm_linux_supervisor_hello() -> crate::guest_control::wire::HelloPayload {
    use crate::guest_control::channel::CHANNEL_RX_CAPACITY;
    use crate::guest_control::wire::{
        HelloPayload, Role, Version, VersionRange, EXTENSION_FEATURES,
        FEATURE_BIDIRECTIONAL_REQUESTS, MAX_SUPPORTED_MINOR, MIN_SUPPORTED_MINOR, SUPPORTED_MAJOR,
    };
    HelloPayload {
        role: Role::Supervisor,
        versions: VersionRange::new(
            Version {
                major: SUPPORTED_MAJOR,
                minor: MIN_SUPPORTED_MINOR,
            },
            Version {
                major: SUPPORTED_MAJOR,
                minor: MAX_SUPPORTED_MINOR,
            },
        ),
        minimum_acceptable: Version {
            major: SUPPORTED_MAJOR,
            minor: MIN_SUPPORTED_MINOR,
        },
        epoch: GCP_SESSION_EPOCH,
        instance_id: GCP_SUPERVISOR_INSTANCE,
        features: FEATURE_BIDIRECTIONAL_REQUESTS | EXTENSION_FEATURES,
        max_message_len: CHANNEL_RX_CAPACITY as u32,
        max_pending_requests: 16,
        session_nonce: GCP_SUPERVISOR_NONCE,
    }
}

/// Session constants for the COM1 GCP channel (lane05 r3). The timeout is
/// in *exit counts* — the SVM exit handler is the only logical clock this
/// binding has; a production binding would pass timer ticks.
#[cfg(feature = "guest-control")]
const GCP_SESSION_EPOCH: u64 = 1;
/// Opaque supervisor instance tag for this launch.
#[cfg(feature = "guest-control")]
const GCP_SUPERVISOR_INSTANCE: u64 = 0x5645_5249_4449_4101;
/// Opaque per-session nonce for this launch (not a cryptographic token).
#[cfg(feature = "guest-control")]
const GCP_SUPERVISOR_NONCE: u64 = 0x4756_4d5f_4e4f_4e43;
/// Peer-HELLO window in VM-exit ticks (covers the whole smoke budget).
#[cfg(feature = "guest-control")]
const GCP_HELLO_TIMEOUT_TICKS: u64 = 60_000;

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxUart {
    #[cfg(feature = "guest-control")]
    fn new() -> Self {
        let channel: crate::guest_control::channel::GuestChannel =
            crate::guest_control::channel::GuestChannel::new(
                svm_linux_supervisor_hello(),
                GCP_HELLO_TIMEOUT_TICKS,
            )
            .expect("statically-valid supervisor HELLO and non-zero timeout");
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
            channel,
            irq_asserted: false,
        }
    }

    #[cfg(not(feature = "guest-control"))]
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
            irq_asserted: false,
        }
    }

    /// Whether host→guest bytes are waiting for the guest to read — the
    /// wire-level `LSR.DR` source. Always false without the GCP channel:
    /// no host→guest producer exists in that build.
    fn rx_pending(&self) -> bool {
        #[cfg(feature = "guest-control")]
        {
            self.channel.tx_pending() != 0
        }
        #[cfg(not(feature = "guest-control"))]
        {
            false
        }
    }

    /// RBR data path. With the channel bound, a read pops the next queued
    /// host→guest byte; an empty queue returns the register's latched
    /// value, matching real 16550 behavior of reading RBR with DR clear.
    fn read_rbr(&mut self) -> u8 {
        #[cfg(feature = "guest-control")]
        {
            match self.channel.pop_tx() {
                Some(byte) => {
                    self.rbr = byte;
                    byte
                }
                None => self.rbr,
            }
        }
        #[cfg(not(feature = "guest-control"))]
        {
            self.rbr
        }
    }

    /// 16550 THRI interrupt condition: IER.THRI armed while THR is empty.
    /// Level-triggered on real hardware, and our transmit model empties
    /// THR instantly (LSR.THRE pinned set), so the condition reduces to
    /// "guest armed THRI" — computed, never latched. Shared pure logic
    /// with the VMX backend (`uart16550`).
    fn thri_pending(&self) -> bool {
        super::uart16550::thri_pending(self.ier, self.lsr)
    }

    /// Any UART interrupt source pending for IRQ4: queued host→guest RX
    /// bytes with IER.RDAI armed (channel builds only — `rx_pending()`
    /// is false without `guest-control`), or the THR-empty condition
    /// with IER.THRI armed.
    fn irq_pending(&self) -> bool {
        super::uart16550::irq_pending(self.ier, self.lsr, self.rx_pending())
    }

    /// IIR read: interrupt-priority order is RDAI (0x04) before THRI
    /// (0x02) — `uart16550::iir_readback` encodes the shared ordering.
    /// RDAI reports when bytes are queued *and* the guest armed
    /// IER.RDAI; THRI reports whenever the guest armed IER.THRI (the
    /// instant-transmit model keeps THR permanently empty). Otherwise
    /// the register reads as before (no interrupt pending).
    fn read_iir(&self) -> u8 {
        super::uart16550::iir_readback(self.ier, self.lsr, self.rx_pending(), self.iir)
    }

    /// LSR read: THRE/TEMT always set (the transmit model completes
    /// instantly); DR is overlaid from the channel queue when bound.
    fn read_lsr(&self) -> u8 {
        let mut value = self.lsr | UART_LSR_THRE | UART_LSR_TEMT;
        if self.rx_pending() {
            value |= UART_LSR_DR;
        }
        value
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
            UART_RBR_THR_DLL => self.read_rbr(),
            UART_IER_DLM => self.ier,
            UART_IIR_FCR => self.read_iir(),
            UART_LCR => self.lcr,
            UART_MCR => self.mcr,
            UART_LSR_OFFSET => self.read_lsr(),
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
                // Hardware FIFO-reset semantics: a guest writing
                // FCR_RCVR_RESET discards pending RX bytes — with the
                // channel bound that discards the queued host→guest data
                // (counted in `tx_dropped`). Without it there is nothing
                // to clear.
                #[cfg(feature = "guest-control")]
                if value & UART_FCR_CLEAR_RX != 0 {
                    self.channel.clear_tx();
                    // The RX source just drained, but THRI may still be
                    // armed — recompute rather than unconditionally
                    // clearing so a still-asserted level doesn't earn a
                    // spurious second injection on the next boundary.
                    self.irq_asserted = self.irq_pending();
                }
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

        // GCP feed point (lane05 r3): every guest→host data byte enters
        // the channel decoder alongside the console line discipline —
        // protocol frames and printk text share this wire, so the
        // decoder resyncs on the VGCP marker and drops text bytes.
        #[cfg(feature = "guest-control")]
        self.channel.feed_rx(&[value]);

        let mut event = SvmLinuxUartEvent {
            byte_emitted: true,
            ..SvmLinuxUartEvent::default()
        };
        match value {
            b'\n' => event.merge(self.flush_line()),
            b'\r' => {}
            b'\t' | 0x20..=0x7e => event.merge(self.push_printable(value)),
            _ => {
                event.merge(self.flush_line());
                crate::serial_println!("[SVM][UART][byte] {:#04x}", value);
            }
        }
        event
    }

    fn push_printable(&mut self, value: u8) -> SvmLinuxUartEvent {
        // A full line buffer forces an early flush; that flush can carry a
        // marker (long printk records exceed 160 bytes), so the event must be
        // returned to the caller rather than dropped.
        let mut event = SvmLinuxUartEvent::default();
        if self.line_len == self.line_buffer.len() {
            event = self.flush_line();
        }
        self.line_buffer[self.line_len] = value;
        self.line_len += 1;
        event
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
            userspace_seen: self.line_contains(LINUX_USERSPACE_MARKER),
            payload_done_seen: self.line_contains(LINUX_PAYLOAD_DONE_MARKER),
            panic_seen: self.line_contains(LINUX_PANIC_MARKER)
                || self.line_contains(LINUX_OOPS_MARKER),
            shell_session_open: self.line_contains(LINUX_SHELL_SESSION_MARKER),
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
        self.userspace_seen |= other.userspace_seen;
        self.payload_done_seen |= other.payload_done_seen;
        self.panic_seen |= other.panic_seen;
        self.shell_session_open |= other.shell_session_open;
    }
}

/// Second emulated UART: guest COM2 (0x2F8, IRQ3), the lane04
/// interactive transport. The register file, transport ring and
/// interrupt semantics live in the shared `uart16550_com2::Com2Uart`
/// model (single source of truth with the VMX backend); this wrapper
/// carries only the host-visible halves — the physical COM2 forward
/// and the diagnostic line mirror.
///
/// Unlike COM1 this port is deliberately protocol-free — guest THR
/// writes are forwarded byte-for-byte to the machine's physical COM2
/// (QEMU's second `-serial` backend) *and* line-mirrored to the
/// diagnostic log; bytes received on the physical port queue for the
/// guest's RBR with RDAI/LSR.DR semantics from the shared `uart16550`
/// model.
///
/// Stricter than COM1 where the guest 8250 driver needs it: ttyS1 has no
/// earlyprintk/console= shortcut, so `autoconfig` probes it from
/// scratch — IIR carries the FIFO-enable bits the probe reads, SCR is a
/// real scratch register (the 8250-vs-16550 discriminator), and the IRQ
/// line is gated by MCR.OUT2 like the real bus connection.
#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug)]
struct SvmLinuxUart2 {
    /// Shared COM2 device model — registers, RX ring, counters, latch.
    inner: super::uart16550_com2::Com2Uart,
    /// Whether the machine's physical COM2 probed present at guest
    /// launch; absent → TX bytes log-only, RX queue never fed.
    host_present: bool,
    /// Lane-04 console mode (`SYS_GUEST_RUN`): guest THR bytes also
    /// mirror verbatim onto COM1 — the wire the operator is attached to
    /// — and the prefixed `[SVM][UART2]` diagnostic mirror is suppressed
    /// so the transcript isn't doubled on that wire.
    console_mirror: bool,
    /// Line mirror buffer for the diagnostic log (evidence when the
    /// socket backend isn't captured, plus COM1-log parity with UART).
    line_buffer: [u8; UART_LINE_BUFFER_SIZE],
    line_len: usize,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxUart2 {
    fn new() -> Self {
        // Probe + init the machine's second 16550 (QEMU's second
        // -serial backend). Absent port ⇒ transport-less COM2: the
        // emulated port still works for the guest, it just has no peer.
        let host_present = {
            let transport = crate::serial::SERIAL2.lock();
            let present = transport.probe();
            if present {
                transport.init_transport();
            }
            present
        };
        crate::serial_println!("[SVM][UART2] host COM2 transport present={}", host_present);
        Self {
            inner: super::uart16550_com2::Com2Uart::new(),
            host_present,
            console_mirror: false,
            line_buffer: [0; UART_LINE_BUFFER_SIZE],
            line_len: 0,
        }
    }

    fn irq_pending(&self) -> bool {
        self.inner.irq_pending()
    }

    /// Enqueue a host→guest byte from the physical COM2 drain.
    fn push_rx(&mut self, byte: u8) -> bool {
        self.inner.push_rx(byte)
    }

    fn read(&mut self, offset: u16) -> u8 {
        self.inner.read(offset)
    }

    /// Guest register write: shared register-file effects first, then
    /// the host-visible halves — THR bytes forward to the physical COM2
    /// backend and mirror into the diagnostic log. Returns the guest
    /// TX byte when a THR write landed so the run state can feed the
    /// `guest exec` marker scanner (`GUEST_RUN_OP_EXEC`).
    fn write(&mut self, offset: u16, value: u8) -> Option<u8> {
        let effect = self.inner.write(offset, value);
        if effect.divisor_written {
            self.log_divisor();
        }
        if let Some(byte) = effect.tx_byte {
            self.forward_thr(byte);
        }
        effect.tx_byte
    }

    /// Guest→host byte: forward to the physical COM2 backend when wired
    /// and mirror into the diagnostic log (line discipline matches
    /// COM1's — printable buffered, '\n' flushes, control bytes noted).
    /// Console mode additionally mirrors the byte verbatim onto COM1 —
    /// the operator's wire — and suppresses the prefixed diagnostic
    /// mirror so the transcript isn't doubled there. `tx_bytes` still
    /// counts and the COM1 klog mirror keeps the raw transcript.
    fn forward_thr(&mut self, value: u8) {
        if self.console_mirror {
            crate::serial::SERIAL.lock().write_byte_raw(value);
        }
        if self.host_present {
            crate::serial::SERIAL2.lock().write_byte(value);
        }
        if self.console_mirror {
            return;
        }
        match value {
            b'\n' => self.flush_line(),
            b'\r' => {}
            b'\t' | 0x20..=0x7e => self.push_printable(value),
            _ => {
                self.flush_line();
                crate::serial_println!("[SVM][UART2][byte] {:#04x}", value);
            }
        }
    }

    fn push_printable(&mut self, value: u8) {
        if self.line_len == self.line_buffer.len() {
            self.flush_line();
        }
        self.line_buffer[self.line_len] = value;
        self.line_len += 1;
    }

    fn flush_line(&mut self) {
        if self.line_len == 0 {
            return;
        }
        {
            let serial = &mut *crate::serial::SERIAL.lock();
            serial.write_string("[SVM][UART2] ");
            for byte in &self.line_buffer[..self.line_len] {
                serial.write_byte(*byte);
            }
            serial.write_byte(b'\n');
        }
        self.line_len = 0;
    }

    fn log_divisor(&self) {
        let divisor = self.inner.divisor();
        if divisor != 0 {
            crate::serial_println!(
                "[SVM][UART2] configured divisor {} baud {}",
                divisor,
                115_200u32 / divisor as u32
            );
        }
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
#[derive(Debug, Clone, Copy)]
struct SvmLinuxPioState {
    pic1_mask: u8,
    pic1_base: u8,
    pic2_mask: u8,
    pit_command: u8,
    pit_channel: [u8; 3],
    pit_ch0_latch: u16,
    pit_ch0_reload: u16,
    pit_ch0_latch_write: bool,
    pit_ch0_programmed: bool,
    cmos_index: u8,
    pci_config_address: u32,
    ps2_command: u8,
    pc_speaker: u8,
    acpi_pm_timer: u32,
    acpi_pm_base: u16,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxPioState {
    const fn new() -> Self {
        Self {
            pic1_mask: 0xff,
            pic1_base: 0x08,
            pic2_mask: 0xff,
            pit_command: 0,
            pit_channel: [0; 3],
            pit_ch0_latch: 0,
            pit_ch0_reload: 0,
            pit_ch0_latch_write: false,
            pit_ch0_programmed: false,
            cmos_index: 0,
            pci_config_address: 0,
            ps2_command: 0,
            pc_speaker: 0x20,
            acpi_pm_timer: 0,
            acpi_pm_base: 0xc100,
        }
    }

    fn is_acpi_pm_port(&self, port: u16) -> Option<(u16, u16)> {
        let base = self.acpi_pm_base as u32;
        let end = base.checked_add(0x0b)?;
        if (port as u32) >= base && (port as u32) <= end {
            return Some((self.acpi_pm_base, port - self.acpi_pm_base));
        }
        let base = port & 0xff00;
        let offset = port & 0x00ff;
        if base >= 0xc000 && base <= 0xcf00 && offset <= 0x0b {
            return Some((base, offset));
        }
        None
    }

    fn handle_acpi_pm_io(
        &mut self,
        base: u16,
        offset: u16,
        io: SvmIoioExit,
        frame: &mut SvmExitFrame,
    ) {
        if offset >= 0x08 && offset <= 0x0b {
            if io.is_input {
                self.acpi_pm_timer = self.acpi_pm_timer.wrapping_add(1) & 0x00ffffff;
                let val_shift = (offset - 0x08) * 8;
                let mask = if io.size == 4 {
                    0xffffffffu32
                } else {
                    (1u32 << (io.size * 8)) - 1
                };
                let val = (self.acpi_pm_timer >> val_shift) & mask;
                io.write_rax(&mut frame.rax, val);
                crate::serial_println!(
                    "[ACPI-PM] base={:#x} timer read port={:#x} size={} offset={:#x} value={:#x}",
                    base,
                    io.port,
                    io.size,
                    offset,
                    val
                );
            } else {
                crate::serial_println!(
                    "[ACPI-PM] base={:#x} ignored write port={:#x} size={} value={:#x}",
                    base,
                    io.port,
                    io.size,
                    io.value_from_rax(frame.rax)
                );
            }
        } else {
            if io.is_input {
                io.write_rax(&mut frame.rax, 0);
                crate::serial_println!(
                    "[ACPI-PM] base={:#x} status read port={:#x} size={} offset={:#x} value=0",
                    base,
                    io.port,
                    io.size,
                    offset
                );
            } else {
                crate::serial_println!(
                    "[ACPI-PM] base={:#x} ignored write port={:#x} size={} value={:#x}",
                    base,
                    io.port,
                    io.size,
                    io.value_from_rax(frame.rax)
                );
            }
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
    k8_syscfg: u64,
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
            k8_syscfg: 0,
        }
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
    /// Guest COM2 (0x2F8/IRQ3) — lane04 interactive transport UART.
    uart2: SvmLinuxUart2,
    pio: SvmLinuxPioState,
    /// Lane04 accumulator-PIT (docs/lane04-guest-timer-jitter-audit.md):
    /// wall-clock tick bookkeeping + IRQ0 in-service latch, the device
    /// model shared with the VMX backend via `super::pit_accum`. The
    /// host TSC rate is calibrated once here at guest construction —
    /// CPUID 0x15/0x16 first, host PIT channel-2 one-shot fallback on
    /// hosts (like this AMD lane) that expose neither leaf.
    pit: super::pit_accum::PitAccum,
    msrs: SvmLinuxMsrState,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxGuest {
    fn new(caps: SvmCapabilities) -> Result<Self, SvmError> {
        if !caps.features.nested_paging {
            return Err(SvmError::MissingCapability("np"));
        }
        if caps.asid_count < LINUX_ASID {
            return Err(SvmError::MissingCapability("svm linux asid"));
        }

        let iopm = SvmPage::new_zeroed_order("svm-linux-iopm", IOPM_ORDER)?;
        crate::serial_println!("[SVM DEBUG] iopm allocated");
        iopm.fill(0xff);
        let msrpm = SvmPage::new_zeroed_order("svm-linux-msrpm", MSRPM_ORDER)?;
        crate::serial_println!("[SVM DEBUG] msrpm allocated");
        msrpm.fill(0xff);

        let prepared = crate::arch::x86_64::vmx::prepare_real_linux_guest_for_backend()
            .map_err(SvmError::LinuxPrep)?;
        crate::serial_println!("[SVM DEBUG] prepared guest");
        let layout = prepared.layout();
        let mut npt = Npt::new()?;
        crate::serial_println!("[SVM DEBUG] Npt::new() ok");
        prepared.map_all_svm_npt(&mut npt)?;
        crate::serial_println!("[SVM DEBUG] map_all_svm_npt ok");
        if npt.translate(0).is_none()
            || npt.translate(layout.ram_bytes - PAGE_SIZE).is_none()
            || npt.translate(layout.ram_bytes).is_some()
        {
            return Err(SvmError::UnexpectedNptTranslation);
        }

        crate::serial_println!(
            "[SVM][LINUX] NPT validated: GPA [0,{:#x}) mapped, GPA {:#x} denied, nCR3={:#x}",
            layout.ram_bytes,
            layout.ram_bytes,
            npt.ncr3()
        );
        crate::serial_println!(
            "[SVM][LINUX] payload ready: boot_params={:#x} cmdline={:#x}+{} kernel={:#x}+{} initramfs={:?}+{}",
            layout.boot_params_gpa,
            layout.cmdline_gpa,
            layout.cmdline_len,
            layout.kernel_gpa,
            layout.kernel_size,
            layout.initramfs_gpa,
            layout.initramfs_size
        );

        // Lane04 guest-timer fix: calibrate the host TSC for the PIT
        // accumulator before the guest can arm channel 0. A `None`
        // leaves the accumulator uncalibrated — the run keeps the
        // audited legacy one-tick-per-hlt semantics (degraded mode).
        let mut pit = super::pit_accum::PitAccum::new();
        if let Some(hz) = super::pit_accum::detect_or_calibrate_tsc_hz() {
            pit.set_tsc_hz(hz);
        }

        Ok(Self {
            prepared,
            iopm,
            msrpm,
            npt,
            uart: SvmLinuxUart::new(),
            uart2: SvmLinuxUart2::new(),
            pio: SvmLinuxPioState::new(),
            pit,
            msrs: SvmLinuxMsrState::new(),
        })
    }

    fn layout(&self) -> crate::arch::x86_64::vmx::LinuxGuestLayout {
        self.prepared.layout()
    }

    fn emulate_pio(&mut self, io: SvmIoioExit, frame: &mut SvmExitFrame) -> bool {
        if let Some((base, offset)) = self.pio.is_acpi_pm_port(io.port) {
            if io.size == 1 || io.size == 2 || io.size == 4 {
                self.pio.handle_acpi_pm_io(base, offset, io, frame);
                return true;
            }
        }

        match io.port {
            PIC1_CMD if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, 0);
                } else {
                    let val = io.value_from_rax(frame.rax) as u8;
                    // OCW2 EOI — bit5 covers both encodings (non-specific
                    // 0x20, specific 0x60|irq; ICW1 0x11 / OCW3 0x08-0x0b
                    // have it clear): an EOI releases the UART IRQ4
                    // injection latch so a still-asserted level line
                    // re-injects at the next entry boundary. That mirrors
                    // a real level-triggered 8259A re-raising IRR once the
                    // in-service bit clears — a guest ISR that EOI's
                    // without fully draining the UART source (e.g. a
                    // partial RBR read) gets re-interrupted instead of
                    // wedging with the queue permanently non-empty.
                    if val & 0x20 != 0 {
                        self.uart.irq_asserted = false;
                        // Same release for COM2's IRQ3 latch: a
                        // still-asserted level line re-injects at the
                        // next entry boundary once the guest EOI's
                        // without draining the source.
                        self.uart2.inner.irq_asserted = false;
                        // IRQ0's in-service latch (accumulator-PIT):
                        // releases the level line so the next owed tick
                        // injects at the next entry boundary.
                        self.pit.note_eoi();
                    }
                }
                true
            }
            PIC2_CMD if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, 0);
                }
                true
            }
            PIC1_DATA if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pic1_mask as u32);
                } else {
                    let val = io.value_from_rax(frame.rax) as u8;
                    // Heuristic: If it's a vector base (e.g. 0x20 or 0x30), it's ICW2.
                    // Mask is usually written later. We'll just track if it's typical vector base or mask.
                    if (val & 7) == 0 && val >= 0x20 {
                        self.pio.pic1_base = val;
                        crate::serial_println!("[PIC] remap base={:#x}", val);
                    } else {
                        self.pio.pic1_mask = val;
                        crate::serial_println!("[PIC] mask={:#x}", val);
                    }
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
            PIT_CH0 if io.size == 1 => {
                let channel = 0;
                if io.is_input {
                    self.pio.pit_channel[channel] = self.pio.pit_channel[channel].wrapping_sub(1);
                    io.write_rax(&mut frame.rax, self.pio.pit_channel[channel] as u32);
                } else {
                    let val = io.value_from_rax(frame.rax) as u8;
                    self.pio.pit_channel[channel] = val;
                    if !self.pio.pit_ch0_latch_write {
                        self.pio.pit_ch0_latch = val as u16;
                        self.pio.pit_ch0_latch_write = true;
                    } else {
                        self.pio.pit_ch0_reload = self.pio.pit_ch0_latch | ((val as u16) << 8);
                        self.pio.pit_ch0_programmed = true;
                        self.pio.pit_ch0_latch_write = false;
                        // Accumulator-PIT: a completed reload write
                        // (re)starts channel 0 — reset the tick epoch
                        // so pre-arm elapsed time never becomes a
                        // backlog burst.
                        self.pit.arm_reload(
                            self.pio.pit_ch0_reload,
                            crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc(),
                        );
                        crate::serial_println!(
                            "[PIT] ch0 programmed reload={:#x}",
                            self.pio.pit_ch0_reload
                        );
                    }
                }
                true
            }
            PIT_CH1..=PIT_CH2 if io.size == 1 => {
                let channel = (io.port - PIT_CH0) as usize;
                if io.is_input {
                    self.pio.pit_channel[channel] = self.pio.pit_channel[channel].wrapping_sub(1);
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
                    let val = io.value_from_rax(frame.rax) as u8;
                    self.pio.pit_command = val;
                    let channel = (val >> 6) & 3;
                    let access_mode = (val >> 4) & 3;
                    if channel == 0 && access_mode == 3 {
                        self.pio.pit_ch0_latch_write = false;
                    }
                }
                true
            }
            PC_SPEAKER if io.size == 1 => {
                if io.is_input {
                    io.write_rax(&mut frame.rax, self.pio.pc_speaker as u32);
                } else {
                    self.pio.pc_speaker = io.value_from_rax(frame.rax) as u8;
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
            PCI_CONFIG_ADDRESS_FIRST..=PCI_CONFIG_ADDRESS_LAST
                if io.size == 1 || io.size == 2 || io.size == 4 =>
            {
                let shift = (io.port - PCI_CONFIG_ADDRESS_FIRST) * 8;
                let mask = if io.size == 4 {
                    0xffffffffu32
                } else {
                    (1u32 << (io.size * 8)) - 1
                };
                if io.is_input {
                    let val = (self.pio.pci_config_address >> shift) & mask;
                    io.write_rax(&mut frame.rax, val);
                    crate::serial_println!(
                        "[PCI] cfg_addr read port={:#x} size={} value={:#x}",
                        io.port,
                        io.size,
                        val
                    );
                } else {
                    let val = io.value_from_rax(frame.rax) & mask;
                    self.pio.pci_config_address = (self.pio.pci_config_address
                        & !mask.wrapping_shl(shift as u32))
                        | (val << shift);
                    crate::serial_println!(
                        "[PCI] cfg_addr write port={:#x} size={} value={:#x}",
                        io.port,
                        io.size,
                        val
                    );
                }
                true
            }
            PCI_CONFIG_DATA_FIRST..=PCI_CONFIG_DATA_LAST
                if io.size == 1 || io.size == 2 || io.size == 4 =>
            {
                let enable = (self.pio.pci_config_address & 0x8000_0000) != 0;
                let bus = (self.pio.pci_config_address >> 16) & 0xff;
                let dev = (self.pio.pci_config_address >> 11) & 0x1f;
                let func = (self.pio.pci_config_address >> 8) & 0x07;
                let reg_offset =
                    (self.pio.pci_config_address & 0xfc) + (io.port - PCI_CONFIG_DATA_FIRST) as u32;

                if !enable {
                    if io.is_input {
                        io.write_rax(&mut frame.rax, svm_pci_config_absent_value(io.size));
                    }
                    return true;
                }

                if io.is_input {
                    let val = if reg_offset >= 0x40 && reg_offset <= 0x43 {
                        let base32 = self.pio.acpi_pm_base as u32 | 1;
                        let shift = (reg_offset - 0x40) * 8;
                        let mask = if io.size == 4 {
                            0xffffffffu32
                        } else {
                            (1u32 << (io.size * 8)) - 1
                        };
                        (base32 >> shift) & mask
                    } else {
                        svm_pci_config_absent_value(io.size)
                    };
                    io.write_rax(&mut frame.rax, val);
                    crate::serial_println!(
                        "[PCI] cfg_data read bus={} dev={} func={} offset={:#x} size={} value={:#x}",
                        bus,
                        dev,
                        func,
                        reg_offset,
                        io.size,
                        val
                    );
                } else {
                    let val = io.value_from_rax(frame.rax);
                    if reg_offset >= 0x40 && reg_offset <= 0x43 {
                        let shift = (reg_offset - 0x40) * 8;
                        let mask = if io.size == 4 {
                            0xffffffffu32
                        } else {
                            (1u32 << (io.size * 8)) - 1
                        };
                        let mut base32 = self.pio.acpi_pm_base as u32 | 1;
                        base32 = (base32 & !(mask << shift)) | ((val & mask) << shift);
                        let new_base = (base32 & 0xfff8) as u16;
                        if new_base != 0 && new_base != self.pio.acpi_pm_base {
                            self.pio.acpi_pm_base = new_base;
                            crate::serial_println!(
                                "[PCI] ACPI PMBASE advertised/updated value={:#x}",
                                new_base
                            );
                        }
                    }
                    crate::serial_println!(
                        "[PCI] cfg_data write bus={} dev={} func={} offset={:#x} size={} value={:#x}",
                        bus,
                        dev,
                        func,
                        reg_offset,
                        io.size,
                        val
                    );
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
            0xc0011029 => {
                crate::serial_println!("[MSR] K8_SYSCFG read value={:#x}", self.msrs.k8_syscfg);
                Some(self.msrs.k8_syscfg)
            }
            0x8b => Some(0),  // IA32_BIOS_SIGN_ID
            0x10a => Some(0), // IA32_ARCH_CAPABILITIES
            0x3a => Some(0),  // IA32_FEATURE_CONTROL
            0xce => Some(0),  // MSR_PLATFORM_INFO
            0x1a0 => Some(0), // MSR_IA32_MISC_ENABLE
            0x11e => Some(0), // MSR_IA32_BBL_CR_CTL3
            0x140 => Some(0), // MSR_MISC_FEATURES_ENABLES
            _ => None,
        }
    }

    fn write_msr(&mut self, vmcb: &mut VmcbPage, msr: u32, value: u64) -> bool {
        if svm_is_mtrr_msr(msr) {
            return true;
        }
        match msr {
            IA32_EFER => {
                let allowed = EFER_SCE | EFER_LME | EFER_NXE;
                if (value & !(allowed | EFER_LMA)) != 0 || (value & EFER_LMA) != 0 {
                    return false;
                }
                self.msrs.efer = value & allowed;
                vmcb.set_guest_efer(self.msrs.efer | EFER_SVME).is_ok()
            }
            IA32_FS_BASE => {
                self.msrs.fs_base = value;
                vmcb.write_u64(VMCB_SAVE_FS + 0x8, value).is_ok()
            }
            IA32_GS_BASE => {
                self.msrs.gs_base = value;
                vmcb.write_u64(VMCB_SAVE_GS + 0x8, value).is_ok()
            }
            IA32_KERNEL_GS_BASE => {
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
                vmcb.write_u64(VMCB_SAVE_STAR, value).is_ok()
            }
            IA32_LSTAR => {
                self.msrs.lstar = value;
                vmcb.write_u64(VMCB_SAVE_LSTAR, value).is_ok()
            }
            IA32_CSTAR => {
                self.msrs.cstar = value;
                vmcb.write_u64(VMCB_SAVE_CSTAR, value).is_ok()
            }
            IA32_SFMASK => {
                self.msrs.sfmask = value;
                vmcb.write_u64(VMCB_SAVE_SFMASK, value).is_ok()
            }
            IA32_SYSENTER_CS => {
                self.msrs.sysenter_cs = value;
                vmcb.write_u64(VMCB_SAVE_SYSENTER_CS, value).is_ok()
            }
            IA32_SYSENTER_ESP => {
                self.msrs.sysenter_esp = value;
                vmcb.write_u64(VMCB_SAVE_SYSENTER_ESP, value).is_ok()
            }
            IA32_SYSENTER_EIP => {
                self.msrs.sysenter_eip = value;
                vmcb.write_u64(VMCB_SAVE_SYSENTER_EIP, value).is_ok()
            }
            0xc0011029 => {
                self.msrs.k8_syscfg = value;
                crate::serial_println!("[MSR] K8_SYSCFG write value={:#x}", value);
                true
            }
            0x8b | 0x3a | 0xce | 0x1a0 | 0x11e | 0x140 => true, // Ignore Intel MSR writes
            _ => false,
        }
    }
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
    init_exit_count: u64,
    userspace_seen: bool,
    userspace_exit_count: u64,
    /// Lane04 deep-init payload terminal marker seen on the emulated
    /// UART; once set the run stops after `LINUX_PAYLOAD_DRAIN_EXITS`
    /// instead of riding the whole post-userspace grace.
    payload_done_seen: bool,
    payload_done_exit_count: u64,
    /// Interactive-session state (lane04 COM2 shell): armed when the
    /// payload's /init prints `LINUX_SHELL_SESSION_MARKER` on COM1.
    /// While armed, the init/userspace grace bounds are replaced by the
    /// quiet/max session bounds below.
    shell_session: bool,
    /// Session ends when COM2 has been quiet since this exit index —
    /// refreshed by `touch_com2_activity` on every guest access to
    /// 0x2f8-0x2ff and every host→guest byte enqueued.
    session_idle_deadline: u64,
    /// Absolute exit-index cap for the session — the run's effective
    /// `LINUX_MAX_EXITS` replacement while `shell_session` holds.
    session_max_exit: u64,
    /// IRQ0 starve-break flag (accumulator-PIT): set when a UART
    /// injection won a boundary while a tick was injectable — the next
    /// boundary gives the tick the EVENTINJ slot first. Bounds UART
    /// priority to one boundary instead of letting a
    /// continuously-asserted line (IER.THRI) freeze guest time.
    pit_deferred: bool,
    /// Evidence-only: last emulated PIO port (exitinfo1[31:16]) — the
    /// 8192-exit PIT-DBG sampler prints it so a silent spin window
    /// names the port the guest is polling.
    last_io_port: u16,
    post_init_msr_exits: u64,
    post_init_cpl3_exits: u64,
    post_init_uart_io: u64,
    init_cr3: u64,
    stdout_dump_done: bool,
    /// Lane-04 console mode (`SYS_GUEST_RUN`): the run's host→guest
    /// path is the operator's own COM1 wire drained through the `~.`
    /// escape parser, and COM2 TX mirrors verbatim back onto COM1.
    /// When false the run is the scripted boot-time smoke — unchanged.
    console_mode: bool,
    /// Set when the `~.` escape completed on the COM1 drain — the run
    /// ends at the next boundary with `GUEST_RUN_END_DETACH`.
    console_detach: bool,
    /// BOL-tracked `~.` parser for the console-mode COM1 drain.
    escape: super::uart16550_com2::GuestEscape,
    /// `GUEST_RUN_OP_EXEC` scripted-session driver (`guest exec`): the
    /// injected command line + marker scan. Inert (`armed == false`)
    /// on every non-exec launch — the launcher arms it per run, so a
    /// parked session never carries a stale exec across attaches.
    exec: super::uart16550_com2::GuestExec,
    guest_panic_seen: bool,
    hlt_seen: bool,
    exit_count: u64,
    cpuid_exits: u64,
    io_exits: u64,
    msr_exits: u64,
    ept_violations: u64,
    hlt_exits: u64,
    /// Physical-INTR intercept exits (0x60): only nonzero when the
    /// lane04 linux-guest-preempt feature arms the LAPIC periodic
    /// source — each one is a preemption boundary that fired while a
    /// CPU-spinning guest would otherwise run uninterrupted.
    intr_exits: u64,
    unknown_exits: u64,
    uart_bytes: u64,
    uart_lines: u64,
    failure_reason: u64,
    last_exit_reason: u64,
    first_unsupported_port: u64,
    first_unsupported_msr: u64,
    first_unknown_exit: u64,
    /// Whether the COM1 GCP channel has been armed (local HELLO queued)
    /// — the lane05 feed point arms once, at the `/init` marker.
    #[cfg(feature = "guest-control")]
    gcp_armed: bool,
    /// Set once the GCP session's terminal `Failed` state has been
    /// logged with its retained reason — bounded logging: one serial
    /// line per failed session, never per offending byte.
    #[cfg(feature = "guest-control")]
    gcp_failure_logged: bool,
}

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmLinuxRunState {
    const fn new(payload_present: bool, vm_entry_attempted: bool, console_mode: bool) -> Self {
        Self {
            payload_present,
            vm_entry_attempted,
            vm_entry_failed: false,
            uart_output_seen: false,
            linux_version_seen: false,
            init_reached: false,
            init_exit_count: 0,
            userspace_seen: false,
            userspace_exit_count: 0,
            payload_done_seen: false,
            payload_done_exit_count: 0,
            shell_session: false,
            session_idle_deadline: 0,
            session_max_exit: 0,
            console_mode,
            console_detach: false,
            escape: super::uart16550_com2::GuestEscape::new(),
            exec: super::uart16550_com2::GuestExec::new(),
            pit_deferred: false,
            last_io_port: 0,
            post_init_msr_exits: 0,
            post_init_cpl3_exits: 0,
            post_init_uart_io: 0,
            init_cr3: 0,
            stdout_dump_done: false,
            #[cfg(feature = "guest-control")]
            gcp_armed: false,
            #[cfg(feature = "guest-control")]
            gcp_failure_logged: false,
            guest_panic_seen: false,
            hlt_seen: false,
            exit_count: 0,
            cpuid_exits: 0,
            io_exits: 0,
            msr_exits: 0,
            ept_violations: 0,
            hlt_exits: 0,
            intr_exits: 0,
            unknown_exits: 0,
            uart_bytes: 0,
            uart_lines: 0,
            failure_reason: 0,
            last_exit_reason: 0,
            first_unsupported_port: LINUX_FIRST_UNSUPPORTED_NONE,
            first_unsupported_msr: LINUX_FIRST_UNSUPPORTED_NONE,
            first_unknown_exit: LINUX_FIRST_UNSUPPORTED_NONE,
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
            SVM_EXIT_INTR => self.intr_exits += 1,
            _ => {
                self.unknown_exits += 1;
                self.record_first_unknown_exit(exitcode);
            }
        }
    }

    fn record_uart_event(&mut self, had_output: bool, has_output: bool, event: SvmLinuxUartEvent) {
        if event.byte_emitted {
            self.uart_bytes += 1;
        }
        if event.line_flushed {
            self.uart_lines += 1;
        }
        self.linux_version_seen |= event.linux_version_seen;
        if event.init_reached && !self.init_reached {
            self.init_reached = true;
            self.init_exit_count = self.exit_count;
        }
        if event.userspace_seen && !self.userspace_seen {
            self.userspace_seen = true;
            self.userspace_exit_count = self.exit_count;
        }
        if event.payload_done_seen && !self.payload_done_seen {
            self.payload_done_seen = true;
            self.payload_done_exit_count = self.exit_count;
        }
        if event.shell_session_open && !self.shell_session {
            self.shell_session = true;
            self.session_idle_deadline = self.exit_count + LINUX_SESSION_QUIET_EXITS;
            self.session_max_exit = self.exit_count + LINUX_SESSION_MAX_EXITS;
        }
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

    /// COM2 liveness heartbeat for the interactive session: guest port
    /// access or an enqueued host→guest byte pushes the quiet deadline
    /// forward. No-op before the session marker — pre-session COM2
    /// touches (the 8250 boot-time autoconfig probes every legacy port)
    /// must not imply a session exists.
    fn touch_com2_activity(&mut self) {
        if self.shell_session {
            self.session_idle_deadline = self.exit_count + LINUX_SESSION_QUIET_EXITS;
        }
    }

    /// `guest exec` script injection — pushes the pending script bytes
    /// into the COM2 transport ring (bounded per call), gated by the
    /// exec driver's shell/prompt rules. Each pushed byte counts as
    /// COM2 activity: the line the kernel typed is session traffic the
    /// same as an operator's.
    fn exec_pump(&mut self, uart2: &mut SvmLinuxUart2) {
        if !self.exec.armed() {
            return;
        }
        let shell_session = self.shell_session;
        let pushed = self.exec.pump(shell_session, |byte| uart2.push_rx(byte));
        if pushed > 0 {
            self.touch_com2_activity();
        }
    }

    /// The run's effective exit budget: `LINUX_MAX_EXITS` until the
    /// interactive-session marker arms the larger session cap.
    fn exit_budget(&self) -> u64 {
        if self.shell_session {
            self.session_max_exit
        } else {
            LINUX_MAX_EXITS
        }
    }

    fn record_first_unsupported_port(&mut self, port: u16) {
        if self.first_unsupported_port == LINUX_FIRST_UNSUPPORTED_NONE {
            self.first_unsupported_port = port as u64 + 1;
        }
    }

    fn record_first_unsupported_msr(&mut self, msr: u32) {
        if self.first_unsupported_msr == LINUX_FIRST_UNSUPPORTED_NONE {
            self.first_unsupported_msr = msr as u64 + 1;
        }
    }

    fn record_first_unknown_exit(&mut self, exitcode: u64) {
        if self.first_unknown_exit == LINUX_FIRST_UNSUPPORTED_NONE {
            self.first_unknown_exit = exitcode.wrapping_add(1);
        }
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
            userspace_seen: self.userspace_seen,
            payload_done_seen: self.payload_done_seen,
            guest_panic_seen: self.guest_panic_seen,
            hlt_seen: self.hlt_seen,
            exit_count: self.exit_count,
            cpuid_exits: self.cpuid_exits,
            io_exits: self.io_exits,
            msr_exits: self.msr_exits,
            ept_violations: self.ept_violations,
            hlt_exits: self.hlt_exits,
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
        if self.userspace_seen {
            return LinuxGuestResult::UserspaceReached;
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

// ─── Lane-04 parked guest session (detach → park → reattach) ─────────
//
// A `~.` detach used to end the whole guest: `SvmLinuxGuest` was a
// launch-local — its Drop freed 32 order-10 RAM chunks, the NPT, the
// IOPM/MSRPM — and the shared `BSP_SVM` VMCB's guest state went stale
// (the next `init_bsp_svm` re-prepares that page as the dry-run scratch
// anyway). Every `guest` verb therefore booted a FRESH guest; the
// shell session, scrollback, and process state all died at detach.
//
// `SvmGuestSession` is the full resumable object. Crucially the VMCB is
// *session-owned*: it cannot live in `BSP_SVM.vmcb` because every
// `init_bsp_svm()` call re-programs that shared slot via
// `prepare_vmcb_minimal_smoke` (a wholesale `vmcb.zero()`), which would
// destroy the frozen vCPU state the park exists to preserve.
//
// What carries across a park, and why each piece is required:
//   * `vmcb`   — the frozen vCPU: RIP/RSP/RFLAGS, segment/CR state,
//                EVENTINJ pendings, ASID (`LINUX_ASID`) + N_CR3 binding.
//                AMD saves all of this on every #VMEXIT, so the state
//                at the detach boundary is exactly what VMRUN resumes.
//   * `frame`  — the GPRs the VMCB save area does NOT cover
//                (rbx/rcx/rdx/rsi/rdi/rbp/r8-r15): `svm_vmrun_stub`
//                loads them from the frame each entry and snapshots
//                them back each exit.
//   * `guest`  — `SvmLinuxGuest`: the 96/128 MiB guest RAM (where the
//                shell session, its `~ #` context, and every process
//                lives), the NPT root the ASID tags point at, the COM1/
//                COM2 device models (transport RX ring, IER latch,
//                `irq_asserted`), the PIC/PIT/PIT-accumulator and the
//                MSR bookkeeping — all of it must survive verbatim.
//   * `state`  — `SvmLinuxRunState`: the session's exit budget and
//                marker flags are CUMULATIVE across attaches — an
//                attach/detach/attach cycle cannot buy fresh budget,
//                which is the lifecycle bound on a parked guest's total
//                work (a parked vCPU burns no exits: only resumed
//                sessions advance the count).
//   * `run_cpu_mask` — CPUs the VMCB ever VMRUN'd on. The §9.5
//                teardown flushes `LINUX_ASID` on exactly this set via
//                the `vm_doorbell` coordinator (today's console session
//                is CPU0-pinned inside `without_interrupts`, so the
//                mask is always bit0 — recorded honestly anyway).
//
// Resource ownership, honestly: a parked session holds the guest RAM
// (96 MiB in the `linux-guest-96m` profile, 128 MiB otherwise), the
// NPT/IOPM/MSRPM pages, one VMCB page, and ASID `LINUX_ASID`'s TLB
// residency. It holds NO CPU — the vCPU is frozen mid-#VMEXIT, not
// running in the background; there is no host thread that could drive
// VMRUN outside `SYS_GUEST_RUN` (the scheduler exposes no kernel-thread
// spawn API, and the session's whole safety argument is
// caller-parks-in-kernel on CPU0). "The guest keeps running" therefore
// means *the session stays alive and resumable* — not that guest code
// executes while detached. The bound is `guest kill` (or any non-detach
// run end): teardown flushes the ASID and frees everything.
#[cfg(feature = "hypervisor-linux-smoke")]
struct SvmGuestSession {
    /// Session-owned VMCB page — see the block comment above.
    vmcb: VmcbPage,
    guest: SvmLinuxGuest,
    /// GPRs outside the VMCB save area, loaded/saved by the vmrun stub.
    frame: SvmExitFrame,
    /// Cumulative run state — survives attach/detach/attach.
    state: SvmLinuxRunState,
    /// Doorbell teardown target set — CPUs the VMCB ever ran on.
    run_cpu_mask: u64,
    /// Fresh-boot ordinal (`GUEST_SESSION_SEQ`) — `[GCONS] new session N`.
    session_id: u64,
    /// `caps.features.vmcb_clean` at launch — the scrub VMCB's
    /// CLEAN_BITS policy on teardown (a kill can run when the caller
    /// no longer has the launch-time caps handy).
    vmcb_clean: bool,
}

/// The single parked console session — `None` means the next attach
/// boots fresh. The session object lives INSIDE this slot for its
/// whole life (construct → run → park → teardown in place): the ~49
/// KiB struct is never moved by value, which is what keeps the launch
/// stack appetite bounded. The Mutex is held across an entire
/// interactive session — safe because the only other lockers are the
/// launch/kill paths themselves, and `GUEST_CONSOLE_ARMED` in
/// `guest_console.rs` already serializes `SYS_GUEST_RUN` to one caller
/// at a time.
#[cfg(feature = "hypervisor-linux-smoke")]
static PARKED_GUEST_SESSION: Mutex<Option<SvmGuestSession>> = Mutex::new(None);

/// Fresh-boot ordinals come from `guest_console::next_guest_session_id`
/// (shared with the VMX backend): counts new guests, NOT resumes —
/// `[GCONS] new session N` and the report's `session_id` field share
/// it. A resumed session keeps the id it was booted under.

/// Teardown flushes that failed — the fail-closed quarantine counter
/// (sessions retained forever rather than freeing a still-translated
/// root into PMM reuse).
#[cfg(feature = "hypervisor-linux-smoke")]
static GUEST_QUARANTINED: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

#[cfg(feature = "hypervisor-linux-smoke")]
impl SvmGuestSession {
    /// A fresh-boot session: new guest RAM/NPT/bitmaps, new session-
    /// owned VMCB, boot-entry exit frame (`rsi`/`rdi` = boot params,
    /// the linux boot-protocol register contract the launch path
    /// already uses), and a fresh cumulative run state.
    fn new_fresh(caps: SvmCapabilities, console_mode: bool) -> Result<Self, SvmError> {
        let guest = SvmLinuxGuest::new(caps)?;
        let vmcb = VmcbPage::new_zeroed()?;
        let mut frame = SvmExitFrame::zeroed();
        let layout = guest.layout();
        frame.rsi = layout.boot_params_gpa;
        frame.rdi = layout.boot_params_gpa;
        Ok(Self {
            vmcb,
            guest,
            frame,
            state: SvmLinuxRunState::new(true, true, console_mode),
            run_cpu_mask: 0,
            session_id: 0,
            vmcb_clean: caps.features.vmcb_clean,
        })
    }

    /// Reattach prep — the exact inverse of what the detach boundary
    /// left behind: the `~.` latch clears, the BOL escape parser resets
    /// (the operator starts at a fresh line start), the PIT
    /// accumulator's epoch rebases so the detached wall-clock interval
    /// is never charged as owed guest ticks, and the COM1 mirror flag
    /// is re-armed (idempotent — it survives in the park anyway).
    fn prepare_resume(&mut self) {
        self.state.console_detach = false;
        self.state.escape = super::uart16550_com2::GuestEscape::new();
        self.guest
            .pit
            .rebase(crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc());
        self.guest.uart2.console_mirror = true;
    }
}

/// §9.5 teardown for a dead or retired session — the merged machinery
/// end-to-end: `ensure_asid_scrub_resources` provisions the one-
/// instruction scrub guest (caller context — never in IPI/doorbell
/// context), then the `vm_doorbell` coordinator issues `SvmAsidFlush`
/// on every CPU the session's VMCB ever ran on, evicting `LINUX_ASID`'s
/// stale guest translations before the NPT root's pages return to PMM.
/// Only then does the `Drop` chain free the guest.
///
/// Fail-closed: a doorbell error (never-acknowledged CPU, scrub VMRUN
/// failure) QUARANTINES the session — retained via `mem::forget`,
/// never freed — exactly the rule `vm::GuestMemory::teardown` encodes:
/// a still-translated root must never reach PMM reuse.
///
/// The session is reached through its `Option` slot so teardown frees
/// it IN PLACE — `*slot = None` runs the whole Drop chain against the
/// static's bytes and never materializes the ~49 KiB struct on the
/// stack. (The by-value version of this function was one of the frames
/// that pushed the launch stack through its guard into the low-BSS
/// statics on 2026-10-23.)
///
/// Returns true when the flush committed and the session was freed.
#[cfg(feature = "hypervisor-linux-smoke")]
fn teardown_svm_guest_session(slot: &mut Option<SvmGuestSession>) -> bool {
    let Some(session) = slot.as_mut() else {
        return true;
    };
    let mask = session.run_cpu_mask | 1; // lane04 is CPU0-pinned; bit0 belt-and-braces
    let flushed = ensure_asid_scrub_resources(session.vmcb_clean).is_ok()
        && crate::vm_doorbell::execute_on_cpus(
            crate::vm_doorbell::DoorbellOp::SvmAsidFlush,
            LINUX_ASID as u64,
            0,
            mask,
        )
        .is_ok();
    if flushed {
        let _ = session.guest.npt.retire(); // §9.5 audit marker before Drop
        crate::serial_println!(
            "[GCONS] session #{} torn down: asid={} flush mask={:#x} — guest RAM/NPT/VMCB freed",
            session.session_id,
            LINUX_ASID,
            mask
        );
        *slot = None; // in-place drop — no stack copy
        true
    } else {
        let quarantined = GUEST_QUARANTINED
            .fetch_add(1, core::sync::atomic::Ordering::Relaxed)
            + 1;
        crate::serial_println!(
            "[GCONS][WARN] session #{} QUARANTINED: asid={} flush failed on mask={:#x} — guest retained, never freed (quarantine #{})",
            session.session_id,
            LINUX_ASID,
            mask,
            quarantined
        );
        // Fail-closed: a still-translated guest must never reach PMM
        // reuse. `take` is the only by-value move left anywhere — and
        // only on this rare failure path, where the ~49 KiB temp costs
        // nothing the launch stack can't spare.
        core::mem::forget(slot.take());
        false
    }
}

/// `SYS_GUEST_RUN` op=KILL — the parked session's bounded lifecycle end:
/// the same §9.5 teardown a non-detach run end takes. Any-CPU safe — the
/// doorbell owns cross-CPU delivery; the parked VMCB is never run again,
/// so this needs no CPU0 pin. The *stack* is another matter: the session
/// moves through this path by value (~49 KiB of `Option`/arg frames in
/// debug codegen), so `guest_console::sys_guest_run` runs this body on
/// the private 1 MiB launch stack — measured live, the caller's 256 KiB
/// managed stack double-faulted under exactly this frame shape
/// (2026-10-23, `take`'s stack probe into a `KERNEL_STACKS` guard band).
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn kill_parked_linux_guest_console() -> crate::guest_console::GuestKillOutcome {
    let mut parked = PARKED_GUEST_SESSION.lock();
    if parked.is_none() {
        return crate::guest_console::GuestKillOutcome::NoParked;
    }
    if teardown_svm_guest_session(&mut parked) {
        crate::guest_console::GuestKillOutcome::TornDown
    } else {
        crate::guest_console::GuestKillOutcome::Quarantined
    }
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
    #[cfg(feature = "linux-guest-preempt")]
    {
        vmcb.set_intr_intercept(true)?;
        crate::serial_println!("[SVM][LINUX] preempt: INTR intercept armed on VMCB");
    }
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
    vmcb.set_guest_cr4(CR4_MCE)?;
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

    crate::serial_println!(
        "[SVM][LINUX] VMCB prepared: asid={} rip={:#x} rsp={:#x} boot_params={:#x} mode=protected32 npt=true ncr3={:#x}",
        LINUX_ASID,
        layout.code32_entry,
        layout.stack_top_gpa,
        layout.boot_params_gpa,
        guest.npt.ncr3()
    );
    vmcb.log_smoke_entry_state()?;
    Ok(())
}

/// Delivers queued host→guest COM1 bytes as a level-triggered IRQ4 when
/// the guest can take it: guest `RFLAGS.IF` set, PIC1 line 4 unmasked,
/// and the UART's `IER.RDAI` armed. Injection is latched while the line
/// stays asserted and re-arms only after the queue drains to empty — a
/// guest ISR that reads until `IIR` reports no-interrupt drains the whole
/// queue, so one injection per empty→non-empty edge is faithful for a
/// level-triggered line (no IRQ storms from byte-granularity arrivals).
/// This runs at the VMRUN boundary, on the same `EVENTINJ` mechanism the
/// PIT-IRQ0 wake uses.
/// Delivers a pending COM1 interrupt to the guest as a level-triggered
/// IRQ4 when the guest is able to take it (IF=1, PIC1 line 4 unmasked).
/// Sources: queued host→guest RX bytes under the GCP channel (IER.RDAI
/// armed), and the THR-empty (TX) condition while the guest arms
/// IER.THRI — real 16550 semantics, needed so the guest 8250 driver's
/// interrupt-driven TX path actually drains the xmit ring instead of
/// stalling on an interrupt this model would otherwise never deliver.
/// This runs at the VMRUN boundary, on the same `EVENTINJ` mechanism the
/// PIT-IRQ0 wake uses.
#[cfg(feature = "hypervisor-linux-smoke")]
fn maybe_inject_com1_irq(vmcb: &mut VmcbPage, guest: &mut SvmLinuxGuest) -> bool {
    if !guest.uart.irq_pending() {
        guest.uart.irq_asserted = false;
        return false;
    }
    if guest.uart.irq_asserted {
        return false;
    }
    let interrupts_enabled = (vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0) & (1 << 9)) != 0;
    let irq4_unmasked = (guest.pio.pic1_mask & (1 << 4)) == 0;
    if !(interrupts_enabled && irq4_unmasked) {
        return false;
    }
    let vector = u64::from(guest.pio.pic1_base.wrapping_add(4));
    let eventinj = vector | (1 << 31); // type 0 = external interrupt, valid=1
    if vmcb.write_u64(0x0a8, eventinj).is_ok() {
        guest.uart.irq_asserted = true;
        crate::serial_println!("[SVM][UART] inject COM1 irq4 vector={:#x}", vector);
        return true;
    }
    false
}

/// Delivers a pending COM2 interrupt to the guest as a level-triggered
/// IRQ3 when the guest is able to take it — identical discipline to
/// `maybe_inject_com1_irq` (guest RFLAGS.IF set, PIC1 line 3 unmasked),
/// one PIC line lower (COM2 = IRQ3). Sources: host→guest transport
/// bytes queued while IER.RDAI is armed, and the THR-empty condition
/// while IER.THRI is armed — the shell's tty TX drain depends on the
/// THRI source exactly like the console's does.
#[cfg(feature = "hypervisor-linux-smoke")]
fn maybe_inject_com2_irq(vmcb: &mut VmcbPage, guest: &mut SvmLinuxGuest) -> bool {
    if !guest.uart2.irq_pending() {
        guest.uart2.inner.irq_asserted = false;
        return false;
    }
    if guest.uart2.inner.irq_asserted {
        return false;
    }
    let interrupts_enabled = (vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0) & (1 << 9)) != 0;
    let irq3_unmasked = (guest.pio.pic1_mask & (1 << 3)) == 0;
    if !(interrupts_enabled && irq3_unmasked) {
        return false;
    }
    let vector = u64::from(guest.pio.pic1_base.wrapping_add(3));
    let eventinj = vector | (1 << 31); // type 0 = external interrupt, valid=1
    if vmcb.write_u64(0x0a8, eventinj).is_ok() {
        guest.uart2.inner.irq_asserted = true;
        crate::serial_println!("[SVM][UART2] inject COM2 irq3 vector={:#x}", vector);
        return true;
    }
    false
}

/// Delivers an owed guest-timer tick as a level-triggered IRQ0 — the
/// lane04 accumulator-PIT's injection half, the wall-clock replacement
/// for the audited one-tick-per-hlt wake. Runs at the VMRUN boundary
/// *after* the UART injectors and only when neither fired this
/// boundary: SVM's last-EVENTINJ-wins ordering makes IRQ0 strictly
/// lowest priority, exactly the precedence the audit documented
/// (interactive traffic beats the tick). Level semantics come from the
/// accumulator: `injectable` is false while a previous IRQ0 awaits the
/// guest's PIC EOI, so a blocked or busy guest accumulates owed ticks
/// instead of dropping or queue-bombing them. Undeliverable now
/// (IF=0 / masked) leaves the tick owed for the next boundary.
#[cfg(feature = "hypervisor-linux-smoke")]
fn maybe_inject_pit_irq(vmcb: &mut VmcbPage, guest: &mut SvmLinuxGuest, exit_index: u64) {
    // Evidence-only diagnostics (lane04 timer work): once every 8192
    // boundaries, report why an armed accumulator is not injecting —
    // pending=0 (no ticks), in_service (EOI never released), IF=0, or
    // PIC-masked. Lets a silent run state be attributed to exactly one
    // gate from the serial log.
    if exit_index & 0x1fff == 0 && guest.pit.armed() && !guest.pit.injectable() {
        crate::serial_println!(
            "[SVM][PIT-DBG] hold: pending={} in_service={} lost={} injected={}",
            guest.pit.pending(),
            guest.pit.in_service(),
            guest.pit.lost_overflow,
            guest.pit.injected
        );
    }
    if !guest.pit.injectable() {
        return;
    }
    let interrupts_enabled = (vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0) & (1 << 9)) != 0;
    let irq0_unmasked = (guest.pio.pic1_mask & 1) == 0;
    if !(interrupts_enabled && irq0_unmasked) {
        if exit_index & 0x1fff == 0 {
            crate::serial_println!(
                "[SVM][PIT-DBG] gate: pending={} IF={} irq0_unmasked={} mask={:#x}",
                guest.pit.pending(),
                interrupts_enabled,
                irq0_unmasked,
                guest.pio.pic1_mask
            );
        }
        return;
    }
    let vector = u64::from(guest.pio.pic1_base);
    let eventinj = vector | (1 << 31); // type 0 = external interrupt, valid=1
    if vmcb.write_u64(0x0a8, eventinj).is_ok() {
        guest.pit.note_inject();
        crate::serial_println!(
            "[SVM][PIT] inject irq0 vector={:#x} pending={} injected={}",
            vector,
            guest.pit.pending(),
            guest.pit.injected
        );
    }
}

/// Drains the machine's physical COM2 (QEMU's second `-serial` backend)
/// into the emulated COM2's transport ring. Polled once per VM-exit —
/// cheap `inb` on LSR.DR — and skipped entirely when the port probe at
/// guest launch found no second backend. Bounded per tick so a flooded
/// socket can't starve the exit loop.
#[cfg(feature = "hypervisor-linux-smoke")]
fn drain_host_com2(guest: &mut SvmLinuxGuest, state: &mut SvmLinuxRunState) {
    if !guest.uart2.host_present {
        return;
    }
    let transport = crate::serial::SERIAL2.lock();
    let mut drained = 0u32;
    while drained < 64 {
        match transport.try_read() {
            Some(byte) => {
                if guest.uart2.push_rx(byte) {
                    state.touch_com2_activity();
                }
                drained += 1;
            }
            None => break,
        }
    }
}

/// Lane-04 console-mode host→guest path (`SYS_GUEST_RUN` armed):
/// drains the operator's own COM1 wire — the same UART the shell types
/// on — through the BOL-tracked `~.` escape parser into the emulated
/// COM2's transport ring. Same 64-byte per-poll bound as the COM2 drain;
/// while armed the telemetry flag keeps init's polled COM1 input driver
/// from splitting the stream. A completed `~.` sets `console_detach` —
/// the caller ends the run at this boundary (nothing more is forwarded).
#[cfg(feature = "hypervisor-linux-smoke")]
fn drain_console_com1(guest: &mut SvmLinuxGuest, state: &mut SvmLinuxRunState) {
    if !state.console_mode {
        return;
    }
    let mut detach = false;
    {
        let serial = crate::serial::SERIAL.lock();
        let mut drained = 0u32;
        while drained < 64 && !detach {
            match serial.try_read() {
                Some(byte) => {
                    let decision = state.escape.feed(byte);
                    let mut i = 0usize;
                    while i < decision.emit_len {
                        if guest.uart2.push_rx(decision.emit[i]) {
                            state.touch_com2_activity();
                        }
                        i += 1;
                    }
                    if decision.detach {
                        detach = true;
                    }
                    drained += 1;
                }
                None => break,
            }
        }
    }
    if detach {
        state.console_detach = true;
    }
}

/// Handles a guest HLT exit — the lane04 accumulator-PIT wake policy.
///
/// Calibrated (normal) path: the hlt is a real sleep-until-IRQ, so the
/// host parks the vCPU in a bounded wait — polling the COM2 transport
/// and the tick accumulator until a PIC wake condition exists
/// (`hlt_wake_decision`, shared with VMX). The timer IRQ0 itself is
/// injected by the entry-boundary `maybe_inject_pit_irq`, not here;
/// COM2 keeps its direct EVENTINJ wake (interactive traffic beats the
/// tick). A deadline expiry with no wakeable PIC source keeps the
/// audited halt-forever contract: the run stops.
///
/// Uncalibrated path (no TSC reference): the verbatim pre-fix
/// semantics — one injected tick per hlt while armed.
#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_hlt_exit(
    vmcb: &mut VmcbPage,
    guest: &mut SvmLinuxGuest,
    state: &mut SvmLinuxRunState,
    snapshot: &SvmExitSnapshot,
) -> bool {
    use crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc;
    use crate::arch::x86_64::pit_accum::{HltWake, hlt_wake_decision};

    let interrupts_enabled = (vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0) & (1 << 9)) != 0;
    let irq0_unmasked = (guest.pio.pic1_mask & 1) == 0;
    let irq3_unmasked = (guest.pio.pic1_mask & (1 << 3)) == 0;

    if !guest.pit.calibrated() {
        // Legacy semantics: a halted guest with a wake source resumes
        // past the instruction — COM2 first (interactive traffic beats
        // the timer), then one injected tick per hlt while the PIT is
        // armed. Anything else stops the run.
        if guest.uart2.irq_pending() && interrupts_enabled && irq3_unmasked {
            let vector = guest.pio.pic1_base.wrapping_add(3);
            let eventinj = (vector as u64) | (1 << 31); // type 0=intr, valid=1
            if vmcb.write_u64(0x0a8, eventinj).is_ok() {
                guest.uart2.inner.irq_asserted = true;
                crate::serial_println!(
                    "[SVM][LINUX][HLT] wake by COM2 irq3 vector={:#x}",
                    vector
                );
            }
            vmcb.set_guest_rip(snapshot.nrip).unwrap();
            return true;
        }
        if interrupts_enabled && irq0_unmasked && guest.pio.pit_ch0_programmed {
            let vector = guest.pio.pic1_base;
            crate::serial_println!("[IRQ] inject irq=0 vector={:#x}", vector);
            crate::serial_println!("[HLT] wake by timer irq");

            let eventinj = (vector as u64) | (0 << 8) | (1 << 31); // type 0=intr, valid=1
            vmcb.write_u64(0x0a8, eventinj).unwrap(); // VMCB_CONTROL_EVENTINJ
            vmcb.set_guest_rip(snapshot.nrip).unwrap();
            return true;
        }
        crate::serial_println!("[SVM][LINUX] HLT exit rip={:#x}", snapshot.rip);
        return false;
    }

    // Bounded host wait: the hlt sleeps until the next real wake — an
    // owed PIT tick (wall-clock) or a COM2 transport byte. The window
    // is the accumulator's exact next-tick deadline (+ slack) while
    // armed, a fixed ~25 ms probe otherwise; a never-wakeable halt
    // resolves on expiry. Mask/IF can't change while the guest is
    // halted — only the pending sources refresh inside the loop.
    let wait_end = read_ordered_tsc()
        .saturating_add(guest.pit.hlt_wait_cycles().unwrap_or(0));
    loop {
        drain_host_com2(guest, state);
        // Console mode: the operator's COM1 wire feeds the ring while
        // the guest is parked too — `~.` ends the session here without
        // waking the guest into an extra boundary.
        drain_console_com1(guest, state);
        if state.console_detach {
            crate::serial_println!(
                "[GCONS] '~.' detach inside hlt wait at exit#{}",
                state.exit_count
            );
            return false;
        }
        // `guest exec`: a halted guest still needs its injected bytes —
        // pushing them while parked here makes the COM2 wake fire this
        // same wait (irq_pending → Com2Byte), so a shell blocked in
        // read() wakes to the command line instead of timing out.
        state.exec_pump(&mut guest.uart2);
        if state.exec.is_done() {
            crate::serial_println!(
                "[GCONS] exec marker complete (hlt wait) rc={} at exit#{}",
                state.exec.exit_code(),
                state.exit_count
            );
            return false;
        }
        guest.pit.advance(read_ordered_tsc());
        match hlt_wake_decision(
            interrupts_enabled,
            irq0_unmasked,
            irq3_unmasked,
            guest.uart2.irq_pending(),
            guest.pit.pending() > 0,
            guest.pit.armed(),
            read_ordered_tsc() >= wait_end,
        ) {
            HltWake::Wait => {
                core::hint::spin_loop();
            }
            HltWake::Com2Byte => {
                // COM2 wake — unchanged: the transport's level line
                // also earns a direct EVENTINJ at this boundary.
                let vector = guest.pio.pic1_base.wrapping_add(3);
                let eventinj = (vector as u64) | (1 << 31); // type 0=intr, valid=1
                if vmcb.write_u64(0x0a8, eventinj).is_ok() {
                    guest.uart2.inner.irq_asserted = true;
                    crate::serial_println!(
                        "[SVM][LINUX][HLT] wake by COM2 irq3 vector={:#x}",
                        vector
                    );
                }
                vmcb.set_guest_rip(snapshot.nrip).unwrap();
                return true;
            }
            HltWake::TimerTick => {
                // Owed tick — resume past the hlt; the entry-boundary
                // injector delivers the actual IRQ0 next VMRUN.
                crate::serial_println!(
                    "[SVM][LINUX][HLT] wake by timer irq pending={}",
                    guest.pit.pending()
                );
                vmcb.set_guest_rip(snapshot.nrip).unwrap();
                return true;
            }
            HltWake::DeadlineResume => {
                // Armed line stalled past its own deadline — wake the
                // guest anyway so it re-halts into a fresh wait rather
                // than hanging here.
                crate::serial_println!(
                    "[SVM][LINUX][HLT] wait deadline passed armed; resume rip={:#x}",
                    snapshot.rip
                );
                vmcb.set_guest_rip(snapshot.nrip).unwrap();
                return true;
            }
            HltWake::DeadlineStop => {
                crate::serial_println!(
                    "[SVM][LINUX] HLT exit rip={:#x} (no wake source)",
                    snapshot.rip
                );
                return false;
            }
        }
    }
}

#[cfg(feature = "hypervisor-linux-smoke")]
/// Disarm-on-drop guard for the lane04 linux-guest-preempt host state:
/// stops the LAPIC periodic source and restores host IF on every path
/// out of `run_svm_linux_guest`, including early `?` returns — a live
/// periodic tick must never outlive the run it was armed for.
#[cfg(feature = "linux-guest-preempt")]
struct SvmPreemptGuard {
    restore_cli: bool,
}

#[cfg(feature = "linux-guest-preempt")]
impl Drop for SvmPreemptGuard {
    fn drop(&mut self) {
        // Mask the timer before restoring IF so no tick is pending when
        // interrupts are masked again; leave the LAPIC enabled and the
        // legacy PIC masked — `init_interrupts` reconfigures both right
        // after the smoke.
        crate::arch::x86_64::smp::lapic_stop_periodic();
        if self.restore_cli {
            unsafe {
                core::arch::asm!("cli", options(nomem, nostack));
            }
        }
        crate::serial_println!(
            "[SVM][LINUX] preempt: LAPIC periodic stopped, host IF restored"
        );
    }
}

/// The bounded VMRUN loop — shared verbatim by a fresh boot and a
/// resumed park: `session` owns the VMCB (frozen or freshly prepared),
/// the exit frame (guest GPRs at the last boundary), and the cumulative
/// run state (exit budget + marker flags — a resumed session keeps the
/// budget it was booted under; attach/detach cycles buy no new exits).
/// A `~.` detach breaks the loop BEFORE the next VMRUN at a clean
/// #VMEXIT boundary — the whole session is then resumable as-is.
#[cfg(feature = "hypervisor-linux-smoke")]
fn run_svm_linux_guest(
    session: &mut SvmGuestSession,
    host_save_pa: u64,
) -> Result<
    (
        crate::arch::x86_64::vmx::LinuxGuestSmokeReport,
        crate::guest_console::GuestConsoleOutcome,
    ),
    SvmError,
> {
    let layout = session.guest.layout();
    session.run_cpu_mask |= 1u64 << crate::mm::tlb::current_cpu_index();
    #[cfg(feature = "linux-guest-preempt")]
    let console_mode = session.state.console_mode;
    let SvmGuestSession {
        vmcb,
        guest,
        frame,
        state,
        ..
    } = session;

    // Lane04 preempt plumbing (feature linux-guest-preempt): give a
    // CPU-spinning guest periodic #VMEXITs. This runs before
    // `init_interrupts` — host IF is down, the LAPIC timer is
    // uncalibrated and the 8259 PIC is still firmware-programmed — so
    // the arm sequence is self-contained: mask the PIC (no stray 8259
    // vector can hit the pre-init IDT), mask+stop any firmware LVT
    // timer remnants, enable the BSP LAPIC, calibrate against real
    // PIT ch2 if needed, arm a 10 ms periodic tick at vector 32, then
    // raise host IF. Each LAPIC tick then becomes a pending physical
    // INTR during guest mode → INTR-intercept #VMEXIT (0x60) → the
    // host takes the tick on resume (its ISR early-returns while
    // SCHEDULER_ACTIVE is clear, only ticking bookkeeping + EOI) and
    // the next loop top injects accrued guest IRQ0. Preemption stops
    // depending on the guest halting.
    #[cfg(feature = "linux-guest-preempt")]
    let _preempt_guard = if console_mode {
        // Console mode runs the whole session inside `SYS_GUEST_RUN`'s
        // `without_interrupts` critical section — host IF stays down so
        // the VMCB-holding thread can never be preempted off this CPU.
        // Arming the LAPIC + `sti` here would break that invariant.
        crate::serial_println!(
            "[SVM][LINUX] console mode: preempt surface skipped (run owns the CPU)"
        );
        None
    } else {
        use crate::arch::x86_64::smp;
        crate::arch::x86_64::pic::disable();
        unsafe {
            smp::lapic_write(0x320, 32 | (1 << 16)); // LVT timer masked
            smp::lapic_write(0x380, 0); // initial count 0 (stopped)
            let svr = smp::lapic_read(0xF0);
            smp::lapic_write(0xF0, svr | (1 << 8) | 0xFF); // LAPIC enable
        }
        if smp::lapic_ticks_per_10ms() == 0 {
            smp::calibrate_lapic_timer();
        }
        smp::lapic_set_periodic(10_000);
        let was_enabled = crate::arch::x86_64::interrupts::interrupts_enabled();
        if !was_enabled {
            unsafe {
                core::arch::asm!("sti", options(nomem, nostack));
            }
        }
        crate::serial_println!(
            "[SVM][LINUX] preempt: LAPIC periodic 10ms armed, INTR intercept on (host_if_was={})",
            was_enabled
        );
        Some(SvmPreemptGuard {
            restore_cli: !was_enabled,
        })
    };
    // The loop bound is `state.exit_budget()` — `LINUX_MAX_EXITS` until a
    // payload's shell-session marker arms the interactive-session cap.
    for exit_index in 0..u64::MAX {
        vmcb.set_guest_rax(frame.rax)?;
        if exit_index == 0 || LINUX_GUEST_DEBUG {
            crate::serial_println!(
                "[SVM][LINUX] VMRUN enter index={} vmcb={:#x} host_save={:#x} boot_params={:#x}",
                exit_index,
                vmcb.phys(),
                host_save_pa,
                layout.boot_params_gpa
            );
        }
        // COM2 transport: pull host bytes into the emulated UART before
        // interrupt delivery so a fresh byte earns an IRQ3 this entry.
        drain_host_com2(guest, state);
        // Console mode (SYS_GUEST_RUN): the operator's COM1 wire is the
        // second host→guest path — escape-parsed (`~.` detaches), same
        // IRQ3 delivery. The scripted COM2 transport keeps working in
        // parallel — guest mode adds, it never displaces.
        drain_console_com1(guest, state);
        if state.console_detach {
            crate::serial_println!(
                "[GCONS] '~.' detach at exit#{} — returning to host shell",
                state.exit_count
            );
            break;
        }
        // `guest exec`: feed the pending script bytes into the COM2
        // transport ring (no-op when unarmed / gated / fully sent), and
        // end the run once the `__VGX_<status>__` marker completed.
        state.exec_pump(&mut guest.uart2);
        if state.exec.is_done() {
            crate::serial_println!(
                "[GCONS] exec marker complete rc={} at exit#{}",
                state.exec.exit_code(),
                state.exit_count
            );
            break;
        }
        // Accumulator-PIT: fold host-TSC elapsed since the last entry
        // into owed guest ticks — jiffies now track wall clock, not
        // exit count (docs/lane04-guest-timer-jitter-audit.md).
        guest
            .pit
            .advance(crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc());
        // Evidence-only diagnostics (lane04 timer work): once every
        // 8192 exits, dump the accumulator + gate state so a silent
        // run attributes to exactly one condition — pending=0 (no
        // ticks), in_service (EOI never released), IF=0, or PIC-masked.
        if state.exit_count & 0x1fff == 0 {
            crate::serial_println!(
                "[SVM][PIT-DBG] x={} armed={} pending={} in_service={} lost={} injected={} mask={:#x} if={} deferred={} last_port={:#x}",
                state.exit_count,
                guest.pit.armed(),
                guest.pit.pending(),
                guest.pit.in_service(),
                guest.pit.lost_overflow,
                guest.pit.injected,
                guest.pio.pic1_mask,
                (vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0) & (1 << 9)) != 0,
                state.pit_deferred,
                state.last_io_port
            );
        }
        // Deliver a pending COM1 interrupt as a level-triggered IRQ4 when
        // the guest is able to take it (IF=1, PIC1 line 4 unmasked).
        // Sources: host→guest RX bytes under the GCP channel (IER.RDAI
        // armed) and the THR-empty condition (IER.THRI armed) — without
        // the THRI source the guest tty TX path never drains.
        if state.pit_deferred {
            // Starve-break: an owed tick that lost the previous
            // boundary's UART collision gets the EVENTINJ slot first
            // this boundary. Without it a continuously-asserted UART
            // source (IER.THRI level-pending while THR is empty —
            // normal once the guest's tty driver arms TX interrupts)
            // claims every boundary and jiffies freeze: the guest's
            // first post-init sleep never completes. One deferred
            // boundary keeps "UART beats tick" true for a genuine
            // same-boundary collision while bounding the loss.
            state.pit_deferred = false;
            maybe_inject_pit_irq(vmcb, guest, exit_index);
            if !guest.pit.in_service() {
                // Tick couldn't go this boundary either (armed race or
                // a deny gate) — the slot falls back to the UARTs.
                let com1_injected = maybe_inject_com1_irq(vmcb, guest);
                let com2_injected = maybe_inject_com2_irq(vmcb, guest);
                if com1_injected || com2_injected {
                    state.pit_deferred = guest.pit.injectable();
                }
            }
        } else {
            let com1_injected = maybe_inject_com1_irq(vmcb, guest);
            // Same discipline for COM2 (IRQ3) — the interactive ttyS1
            // transport's RX and TX paths both ride this line.
            let com2_injected = maybe_inject_com2_irq(vmcb, guest);
            // IRQ0 is strictly lowest priority: it only injects when no
            // UART injection claimed this boundary's EVENTINJ (last write
            // wins — an overwritten tick would be consumed-but-undelivered,
            // so the accumulator is only charged on a real injection).
            if !(com1_injected || com2_injected) {
                maybe_inject_pit_irq(vmcb, guest, exit_index);
            } else {
                // An owed tick lost this collision — it takes priority
                // at the next boundary rather than starving behind a
                // continuously-asserted UART line.
                state.pit_deferred = guest.pit.injectable();
            }
        }
        let _status = unsafe { svm_vmrun_stub(vmcb.phys(), host_save_pa, frame) };
        frame.rax = vmcb.read_u64(VMCB_SAVE_RAX)?;

        let snapshot = SvmExitSnapshot::read(vmcb)?;
        state.record_exit(snapshot.exitcode);
        // The channel's logical clock is the VM-exit count: pump the
        // negotiation deadline once per exit, then log a terminal
        // `Failed` transition exactly once — the retained reason (bad
        // caps, wrong version, contradictory HELLO, deadline) is what a
        // bring-up log needs, and bounded logging survives a peer that
        // spams offending bytes.
        #[cfg(feature = "guest-control")]
        {
            guest.uart.channel.tick(state.exit_count);
            if !state.gcp_failure_logged
                && matches!(
                    guest.uart.channel.negotiation().state(),
                    crate::guest_control::state::NegotiationState::Failed
                )
            {
                state.gcp_failure_logged = true;
                crate::serial_println!(
                    "[SVM][GCP] negotiation FAILED: reason={:?} stats={:?}",
                    guest.uart.channel.stats().last_negotiation_error,
                    guest.uart.channel.stats()
                );
            }
        }
        if LINUX_GUEST_DEBUG || state.exit_count <= 8 {
            snapshot.log();
        }

        // CPL observer: any intercepted exit taken at guest CPL3 after the
        // /init printk proves the guest ran ring-3 code (exec'd /init or its
        // children) even if its stdout never reaches the UART. Bounded log.
        if state.init_reached && !state.userspace_seen && snapshot.cpl == 3 {
            state.post_init_cpl3_exits += 1;
            // First CPL3 exit is guaranteed to be inside the guest /init
            // process context (PID 1 is the only ring-3 task): pin its mm CR3
            // so post-init forensics can translate user VAs later, when the
            // CPU may be idle on a borrowed/swapper page table.
            if state.init_cr3 == 0 {
                state.init_cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
                crate::serial_println!(
                    "[SVM][LINUX] init cr3 pinned: {:#x}",
                    state.init_cr3
                );
            }
            if state.post_init_cpl3_exits <= 8 || state.post_init_cpl3_exits % 4096 == 0 {
                crate::serial_println!(
                    "[SVM][LINUX] post-init CPL3 exit: exitcode={:#x} rip={:#x} rsp={:#x} (#{})",
                    snapshot.exitcode,
                    snapshot.rip,
                    vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0),
                    state.post_init_cpl3_exits
                );
            }
        }

        if state.payload_done_seen
            && state.exit_count
                > state.payload_done_exit_count + LINUX_PAYLOAD_DRAIN_EXITS
        {
            // Payload declared itself done — the trailing drain covers
            // the poweroff attempt's printk/ACPI poke; stop the VM.
            crate::serial_println!(
                "[SVM][LINUX] payload-done drain complete at exit#{}",
                state.exit_count
            );
            break;
        }
        if state.shell_session {
            // Interactive-session bounds: absolute cap, or COM2 quiet
            // for the whole quiet window — whichever comes first.
            if state.exit_count > state.session_max_exit {
                crate::serial_println!(
                    "[SVM][LINUX] interactive session cap reached at exit#{}",
                    state.exit_count
                );
                break;
            }
            if state.exit_count > state.session_idle_deadline {
                crate::serial_println!(
                    "[SVM][LINUX] interactive session idle — COM2 quiet {} exits, stopping at exit#{}",
                    LINUX_SESSION_QUIET_EXITS,
                    state.exit_count
                );
                break;
            }
        } else {
            if state.userspace_seen
                && state.exit_count
                    > state.userspace_exit_count + LINUX_POST_USERSPACE_GRACE_EXITS
            {
                break;
            }
            if state.init_reached
                && state.exit_count > state.init_exit_count + LINUX_POST_INIT_GRACE_EXITS
            {
                svm_linux_dump_stdout_buffer(guest, state);
                break;
            }
        }

        let resume = match snapshot.exitcode {
            SVM_EXIT_CPUID => {
                handle_svm_linux_cpuid_exit(vmcb, frame, snapshot, guest.pit.tsc_hz())?
            }
            SVM_EXIT_IOIO => {
                // Evidence-only: remember the last PIO port so the
                // 8192-exit PIT-DBG sampler can name what the guest
                // is spinning on during a silent window.
                state.last_io_port = (snapshot.exitinfo1 >> 16) as u16;
                handle_svm_linux_ioio_exit(vmcb, guest, frame, snapshot, state)?
            }
            SVM_EXIT_MSR => {
                handle_svm_linux_msr_exit(vmcb, guest, frame, snapshot, state)?
            }
            SVM_EXIT_NPF => {
                handle_svm_linux_npf_exit(guest, snapshot, state);
                false
            }
            SVM_EXIT_HLT => {
                state.hlt_seen = true;
                svm_linux_hlt_exit(vmcb, guest, state, &snapshot)
            }
            // Physical-interrupt pending while the guest ran — the INTR
            // intercept pulled us out so the pending LAPIC tick delivers
            // to the host IDT on resume (host IF=1) and the next loop
            // top injects accrued guest IRQ0. Not a guest event — a
            // preemption boundary. Only reachable when the
            // linux-guest-preempt feature armed the intercept.
            #[cfg(feature = "linux-guest-preempt")]
            SVM_EXIT_INTR => {
                if state.intr_exits <= 8 || state.intr_exits % 500 == 0 {
                    crate::serial_println!(
                        "[SVM][LINUX] preempt tick exit #{} rip={:#x} pending={}",
                        state.intr_exits,
                        snapshot.rip,
                        guest.pit.pending()
                    );
                }
                true
            }
            #[cfg(not(feature = "linux-guest-preempt"))]
            SVM_EXIT_INTR => {
                crate::serial_println!(
                    "[SVM][LINUX] INTR intercept exit without linux-guest-preempt armed — unknown exit"
                );
                state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                false
            }
            SVM_EXIT_SHUTDOWN => {
                crate::serial_println!(
                    "[SVM][LINUX] shutdown exit: exitinfo1={:#x} exitinfo2={:#x} rip={:#x} nrip={:#x}",
                    snapshot.exitinfo1,
                    snapshot.exitinfo2,
                    snapshot.rip,
                    snapshot.nrip
                );
                state.fail(LINUX_FAIL_UNKNOWN_EXIT);
                false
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

        if !resume {
            break;
        }

        if state.exit_count >= state.exit_budget() {
            state.fail(LINUX_FAIL_EXIT_LIMIT);
            break;
        }
    }

    if state.exit_count >= state.exit_budget() && state.failure_reason == 0 {
        state.fail(LINUX_FAIL_EXIT_LIMIT);
    }

    #[cfg(feature = "guest-control")]
    {
        let gcp = guest.uart.channel.stats();
        let neg = guest.uart.channel.negotiation();
        crate::serial_println!(
            "[SVM][GCP] channel: state={:?} negotiated={:#x} frames={} hello_rx={} commits={} neg_err={} last_neg_err={:?} stream_rej={} registry(req/rsp/ev)={}/{}/{} unsup={} refused(silent={} invalid_state={}) exec(disp={} obs={} err={}) tx(q={} pop={} drop={}) rx_bytes={}",
            neg.state(),
            neg.negotiated_features(),
            gcp.frames,
            gcp.hello_accepted,
            gcp.ready_commits,
            gcp.negotiation_errors,
            gcp.last_negotiation_error,
            gcp.stream_rejected,
            gcp.registry_requests,
            gcp.registry_responses,
            gcp.registry_events,
            gcp.unsupported_kinds,
            gcp.refused_silent,
            gcp.refusal_frames_sent,
            gcp.exec_dispatched,
            gcp.exec_observed,
            gcp.exec_errors,
            gcp.tx_queued,
            gcp.tx_popped,
            gcp.tx_dropped,
            gcp.rx_bytes,
        );
    }

    let report = state.report();
    crate::serial_println!(
        "[SVM][LINUX] stopped: result={:?} exits={} cpuid={} io={} msr={} npf={} hlt={} intr={} unknown={} cpl3={} payload_done={} uart_bytes={} uart_lines={} session={} com2(tx={} rx={} drop={} host={}) failure={:#x} last_exit={:#x}",
        report.result,
        report.exit_count,
        report.cpuid_exits,
        report.io_exits,
        report.msr_exits,
        report.ept_violations,
        report.hlt_exits,
        state.intr_exits,
        report.unknown_exits,
        state.post_init_cpl3_exits,
        report.payload_done_seen,
        report.uart_bytes,
        report.uart_lines,
        state.shell_session,
        guest.uart2.inner.tx_bytes,
        guest.uart2.inner.rx_bytes_guest,
        guest.uart2.inner.rx_dropped,
        guest.uart2.host_present,
        report.failure_reason,
        report.last_exit_reason
    );
    // The console outcome is populated for every run — the scripted
    // smoke ignores it; `SYS_GUEST_RUN` packs it into its return word.
    let mut outcome = crate::guest_console::GuestConsoleOutcome {
        end_reason: crate::guest_console::classify_end_reason(
            state.console_detach,
            state.payload_done_seen,
            state.shell_session,
            state.shell_session && state.exit_count > state.session_idle_deadline,
            state.exit_count >= state.exit_budget()
                || state.failure_reason == LINUX_FAIL_EXIT_LIMIT,
        ),
        detached: state.console_detach,
        // `resumed`/`session_id`/`parked` are stamped by the launcher —
        // it owns the attach-kind and post-run disposition truth (this
        // loop only knows the run).
        resumed: false,
        parked: false,
        session_id: 0,
        com2_tx: guest.uart2.inner.tx_bytes,
        com2_rx_guest: guest.uart2.inner.rx_bytes_guest,
        com2_dropped: guest.uart2.inner.rx_dropped,
        exec_exit_code: 0,
    };
    // `guest exec`: the completed `__VGX_<status>__` marker claims the
    // end reason — it wins over quiet/cap because the run finished its
    // job exactly when the marker decoded. The parsed `$?` rides the
    // report's repurposed TX field via `exec_exit_code`.
    if state.exec.is_done() {
        outcome.end_reason = crate::syscall::abi::GUEST_RUN_END_EXEC;
        outcome.exec_exit_code = state.exec.exit_code();
    }
    // An armed exec never survives its run: a non-EXEC ending (detach,
    // poweroff, cap…) leaves the script parked mid-stream, and letting
    // it resume on a later attach would splice a stale command into a
    // live console line.
    state.exec.disarm();
    Ok((report, outcome))
}

#[cfg(feature = "hypervisor-linux-smoke")]
fn handle_svm_linux_cpuid_exit(
    vmcb: &mut VmcbPage,
    frame: &mut SvmExitFrame,
    snapshot: SvmExitSnapshot,
    tsc_hz: u64,
) -> Result<bool, SvmError> {
    let leaf = frame.rax as u32;
    let subleaf = frame.rcx as u32;
    let result = svm_emulate_linux_cpuid(leaf, subleaf, tsc_hz);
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

    // `guest-control` builds never set this (init marker arms the channel
    // and the run continues on budget); the flag survives for the
    // channel-free smoke path.
    #[cfg_attr(feature = "guest-control", allow(unused_mut))]
    let mut stop_after_emulation = false;
    match io.port {
        UART_COM1_BASE..=UART_COM1_LAST if io.size == 1 => {
            // Post-/init UART traffic counter: any access here (LSR polls,
            // THR writes, IER re-arms) proves the guest's tty/8250 path ran.
            if state.init_reached && !state.userspace_seen {
                state.post_init_uart_io += 1;
                if state.post_init_uart_io <= 16 {
                    crate::serial_println!(
                        "[SVM][LINUX] post-init UART {} port={:#x} val={:#x} rip={:#x} (#{})",
                        if io.is_input { "in" } else { "out" },
                        io.port,
                        io.value_from_rax(frame.rax),
                        snapshot.rip,
                        state.post_init_uart_io
                    );
                }
            }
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
                    // With the GCP channel bound, reaching /init is where
                    // the supervisor-side session starts, not where the
                    // run ends: arm the negotiation (HELLO queued for
                    // guest RX) and keep running on the existing exit
                    // budget so a payload-side agent can answer. Without
                    // `guest-control` the smoke's success condition is
                    // unchanged — stop at the marker.
                    #[cfg(feature = "guest-control")]
                    if !state.gcp_armed {
                        state.gcp_armed = true;
                        match guest.uart.channel.arm(state.exit_count) {
                            Ok(len) => crate::serial_println!(
                                "[SVM][GCP] armed at init: HELLO {len}B queued for guest RX"
                            ),
                            Err(err) => crate::serial_println!(
                                "[SVM][GCP] arm failed: {err:?}"
                            ),
                        }
                    }
                    #[cfg(not(feature = "guest-control"))]
                    {
                        stop_after_emulation = true;
                    }
                }
                if event.userspace_seen {
                    crate::serial_println!(
                        "[SVM][LINUX] userspace marker reached via UART"
                    );
                }
                if event.payload_done_seen {
                    crate::serial_println!(
                        "[SVM][LINUX] payload sequence marker reached via UART"
                    );
                }
                if event.shell_session_open {
                    crate::serial_println!(
                        "[SVM][LINUX] interactive session marker — COM2 session budget armed (max+{} quiet={})",
                        LINUX_SESSION_MAX_EXITS,
                        LINUX_SESSION_QUIET_EXITS
                    );
                }
                if event.panic_seen {
                    crate::serial_println!(
                        "[SVM][LINUX] panic/oops marker seen via UART (letting it print stack trace)"
                    );
                }
            }
        }
        UART_COM2_BASE..=UART_COM2_LAST if io.size == 1 => {
            // COM2 — the lane04 interactive transport. Any guest access
            // (autoconfig probe, termios setup, shell I/O) counts as
            // session liveness once the session marker has armed.
            state.touch_com2_activity();
            let offset = io.port - UART_COM2_BASE;
            if io.is_input {
                let value = guest.uart2.read(offset);
                io.write_rax(&mut frame.rax, value as u32);
            } else {
                let value = io.value_from_rax(frame.rax) as u8;
                if let Some(tx_byte) = guest.uart2.write(offset, value) {
                    // `guest exec`: every guest TX byte drives the
                    // prompt gate + `__VGX_<status>__` marker scan.
                    state.exec.feed_tx(tx_byte);
                }
            }
        }
        0x3e8..=0x3ef | 0x2e8..=0x2ef if io.size == 1 => {
            let base = io.port & 0xfff8;
            let offset = io.port & 0x0007;
            if io.is_input {
                let val = match offset {
                    UART_IIR_FCR => UART_IIR_NO_INTERRUPT, // No interrupt pending
                    UART_LSR_OFFSET => 0,                  // LSR = 0, no data, not ready
                    _ => 0,
                };
                io.write_rax(&mut frame.rax, val as u32);
                crate::serial_println!(
                    "[UART] dummy read base={:#x} port={:#x} offset={:#x} size={} value={:#x}",
                    base,
                    io.port,
                    offset,
                    io.size,
                    val
                );
            } else {
                crate::serial_println!(
                    "[UART] dummy ignored write base={:#x} port={:#x} offset={:#x} size={} value={:#x}",
                    base,
                    io.port,
                    offset,
                    io.size,
                    io.value_from_rax(frame.rax)
                );
            }
        }
        IO_PORT_POST_DELAY | 0x81..=0x8f => {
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

    // Channel-free builds honour the original smoke contract: the run
    // stops once the /init marker lands on the wire (the marker bytes
    // were already emitted by the UART write above, so the evidence is
    // captured; the RIP doesn't need advancing for a stop).
    if stop_after_emulation {
        return Ok(false);
    }

    advance_svm_linux_guest_rip(vmcb, snapshot, "ioio")?;
    Ok(true)
}

/// Read one qword of guest memory by guest-physical address, through the
/// NPT translation and the kernel direct map. Diagnostic-only helper for the
/// post-/init forensic dump.
#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_guest_read_u64(guest: &SvmLinuxGuest, gpa: u64) -> Option<u64> {
    if gpa & 0x7 != 0 {
        return None;
    }
    let hpa = guest.npt.translate(gpa)?;
    let virt = hpa.as_u64().checked_add(DIRECT_MAP_OFFSET)?;
    Some(unsafe { core::ptr::read_volatile(virt as *const u64) })
}

/// Walk the guest's own 4-level page tables (`cr3`, a GPA) to translate `gva`
/// into a GPA. Handles 4 KiB, 2 MiB and 1 GiB mappings. Diagnostic-only.
#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_guest_walk(guest: &SvmLinuxGuest, cr3: u64, gva: u64) -> Option<u64> {
    const PTE_ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;
    let mut table = cr3 & PTE_ADDR_MASK;
    for level in [3u32, 2, 1] {
        let shift = 12 + 9 * level;
        let idx = (gva >> shift) & 0x1ff;
        let entry = svm_linux_guest_read_u64(guest, table + idx * 8)?;
        if entry & 0x1 == 0 {
            return None;
        }
        if level != 1 && entry & 0x80 != 0 {
            // Large page: mask off the offset bits of this level.
            let mask = (1u64 << shift) - 1;
            return Some((entry & !mask) | (gva & mask));
        }
        table = entry & PTE_ADDR_MASK;
    }
    let idx = (gva >> 12) & 0x1ff;
    let entry = svm_linux_guest_read_u64(guest, table + idx * 8)?;
    if entry & 0x1 == 0 {
        return None;
    }
    Some((entry & PTE_ADDR_MASK) | (gva & 0xfff))
}

/// One-shot forensic at post-/init grace expiry: the payload /init is a
/// static glibc binary (`_IO_2_1_stdout_` at VA 0x4b0320 in the embedded
/// payload) that puts()s the banner then loops on sleep(10). If stdout ended
/// up fully buffered (isatty() false), the banner sits unflushed in the
/// stdio buffer and no write() syscall ever reaches the serial driver.
/// Dump the FILE's write/buf pointers and the buffer bytes through the
/// pinned init CR3 so the caller can tell buffered-vs-blocked apart.
#[cfg(feature = "hypervisor-linux-smoke")]
fn svm_linux_dump_stdout_buffer(guest: &SvmLinuxGuest, state: &mut SvmLinuxRunState) {
    if state.stdout_dump_done {
        return;
    }
    state.stdout_dump_done = true;
    // Candidate _IO_2_1_stdout_ VAs: 0x4b0320 = stock phase-11.5 payload
    // /init; 0x4b1320 = lane04 diagnostic payload. Both static glibc
    // binaries; dump whichever maps (identical FILE layout).
    const STDOUT_FILE_VADDRS: [u64; 2] = [0x4b0320, 0x4b1320];
    let read_gva = |gva: u64| -> Option<u64> {
        svm_linux_guest_walk(guest, state.init_cr3, gva)
            .and_then(|gpa| svm_linux_guest_read_u64(guest, gpa))
    };
    crate::serial_println!(
        "[SVM][LINUX] stdout forensic: cr3={:#x} uart_io={}",
        state.init_cr3,
        state.post_init_uart_io
    );
    if state.init_cr3 == 0 {
        crate::serial_println!("[SVM][LINUX] stdout forensic: no init cr3 (guest never ran CPL3)");
        return;
    }
    for file_va in STDOUT_FILE_VADDRS {
        let fileno = read_gva(file_va + 0x68).unwrap_or(u64::MAX);
        crate::serial_println!(
            "[SVM][LINUX] FILE candidate {:#x}: fileno={:#x}",
            file_va,
            fileno
        );
        if fileno == u64::MAX {
            continue;
        }
        for i in 0..14u64 {
            let gva = file_va + i * 8;
            crate::serial_println!(
                "[SVM][LINUX]   _IO_2_1_stdout_+{:#03x} = {:#x}",
                i * 8,
                read_gva(gva).unwrap_or(u64::MAX)
            );
        }
        let write_base = read_gva(file_va + 0x20).unwrap_or(0);
        let write_ptr = read_gva(file_va + 0x28).unwrap_or(0);
        let buf_base = read_gva(file_va + 0x38).unwrap_or(0);
        let pending = write_ptr.saturating_sub(write_base);
        crate::serial_println!(
            "[SVM][LINUX] stdout buf: base={:#x} write_base={:#x} write_ptr={:#x} pending={}",
            buf_base,
            write_base,
            write_ptr,
            pending
        );
        // Dump the stdio buffer head: unflushed bytes live at
        // [buf_base, write_ptr); a stream that already issued write() shows
        // write_ptr == write_base.
        for i in 0..16u64 {
            let gva = buf_base.wrapping_add(i * 8);
            crate::serial_println!(
                "[SVM][LINUX]   [stdout_buf+{:#03x}] = {:#x}",
                i * 8,
                read_gva(gva).unwrap_or(u64::MAX)
            );
        }
    }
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
    // Scoped diagnostic for the post-/init window: when the guest burns MSR
    // exits without reaching userspace, sample which MSR/RIP it spins on.
    // Bounded to ~24 lines regardless of storm size.
    if state.init_reached && !state.userspace_seen {
        state.post_init_msr_exits += 1;
        if state.post_init_msr_exits <= 16 || state.post_init_msr_exits % 2048 == 0 {
            crate::serial_println!(
                "[SVM][LINUX] post-init {}MSR msr={:#x} rip={:#x} (#{})",
                if is_write { "WR" } else { "RD" },
                msr,
                snapshot.rip,
                state.post_init_msr_exits
            );
        }
        // One-shot forensic: the spinning RDMSR is paranoid_entry's GS_BASE
        // probe, so the guest is in an exception/interrupt storm. Dump the
        // pushed pt_regs on its kernel stack: [rsp+0x78]=vector pushed by the
        // IDT stub, [rsp+0x80]=interrupted rip, [rsp+0x88]=cs,
        // [rsp+0x90]=rflags. DR6/DR7 discriminate debug traps from NMI.
        // Also dump the guest's syscall/swapgs MSR state from the VMCB save
        // area and the guest IDT vector->stub map.
        if state.post_init_msr_exits == 1 {
            let rsp = vmcb.read_u64(VMCB_SAVE_RSP).unwrap_or(0);
            let cr3 = vmcb.read_u64(VMCB_SAVE_CR3).unwrap_or(0);
            let dr6 = vmcb.read_u64(VMCB_SAVE_DR6).unwrap_or(0);
            let dr7 = vmcb.read_u64(VMCB_SAVE_DR7).unwrap_or(0);
            let rflags = vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0);
            let idtr_base = vmcb.read_u64(VMCB_SAVE_IDTR + 8).unwrap_or(0);
            let idtr_limit = vmcb.read_u64(VMCB_SAVE_IDTR + 4).unwrap_or(0) & 0xffff_ffff;
            // VMCB save-area syscall/GS state (AMD APM Vol.2 layout).
            let gs_base = vmcb.read_u64(VMCB_SAVE_GS + 8).unwrap_or(0);
            let star = vmcb.read_u64(0x600).unwrap_or(0);
            let lstar = vmcb.read_u64(0x608).unwrap_or(0);
            let cstar = vmcb.read_u64(0x610).unwrap_or(0);
            let sfmask = vmcb.read_u64(0x618).unwrap_or(0);
            let kgs = vmcb.read_u64(0x620).unwrap_or(0);
            let se_cs = vmcb.read_u64(0x628).unwrap_or(0);
            crate::serial_println!(
                "[SVM][LINUX] post-init forensics: rsp={:#x} cr3={:#x} dr6={:#x} dr7={:#x} rflags={:#x} idtr={:#x}+{:#x} exitint={:#x}",
                rsp,
                cr3,
                dr6,
                dr7,
                rflags,
                idtr_base,
                idtr_limit,
                snapshot.exitintinfo
            );
            crate::serial_println!(
                "[SVM][LINUX] forensics msr-state: gs.base={:#x} kgs={:#x} star={:#x} lstar={:#x} cstar={:#x} sfmask={:#x} sysenter_cs={:#x}",
                gs_base,
                kgs,
                star,
                lstar,
                cstar,
                sfmask,
                se_cs
            );
            // Guest IDT vector->stub map (16-byte gates, present bit 15 of type).
            for v in 0..32u64 {
                let gate_lo = svm_linux_guest_walk(guest, cr3, idtr_base + v * 16)
                    .and_then(|gpa| svm_linux_guest_read_u64(guest, gpa))
                    .unwrap_or(0);
                let gate_hi = svm_linux_guest_walk(guest, cr3, idtr_base + v * 16 + 8)
                    .and_then(|gpa| svm_linux_guest_read_u64(guest, gpa))
                    .unwrap_or(0);
                let stub = (gate_lo & 0xffff)
                    | ((gate_lo >> 48 & 0xffff) << 16)
                    | ((gate_hi & 0xffff_ffff) << 32);
                crate::serial_println!(
                    "[SVM][LINUX]   idt[{}] = {:#x} (lo={:#x} hi={:#x})",
                    v,
                    stub,
                    gate_lo,
                    gate_hi
                );
            }
            for i in 0..24u64 {
                let gva = rsp.wrapping_add(i * 8);
                let val = svm_linux_guest_walk(guest, cr3, gva)
                    .and_then(|gpa| svm_linux_guest_read_u64(guest, gpa));
                crate::serial_println!(
                    "[SVM][LINUX]   [rsp+{:#03x}] = {:#x}",
                    i * 8,
                    val.unwrap_or(0xffff_ffff_ffff_ffff)
                );
            }
            // Second frame: [rsp+0x30] held rbx = a regs pointer at a user-VA.
            // Its pt_regs hw-frame (+0x80..+0xa8) reveals the inner exception's
            // rip/cs/rflags/rsp/ss.
            let rbx_ptr = svm_linux_guest_walk(guest, cr3, rsp.wrapping_add(0x30))
                .and_then(|gpa| svm_linux_guest_read_u64(guest, gpa))
                .unwrap_or(0);
            for i in 0..28u64 {
                let gva = rbx_ptr.wrapping_add(i * 8);
                let val = svm_linux_guest_walk(guest, cr3, gva)
                    .and_then(|gpa| svm_linux_guest_read_u64(guest, gpa));
                crate::serial_println!(
                    "[SVM][LINUX]   [rbx+{:#03x}] = {:#x}",
                    i * 8,
                    val.unwrap_or(0xffff_ffff_ffff_ffff)
                );
            }
        }
    }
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
        // GS.base and KernelGsBase are exchanged by every guest SWAPGS, so the
        // architectural value lives in the VMCB save area and the software
        // shadow is stale. Answer those RDMSRs from the VMCB; paranoid_entry
        // decides whether to swapgs from this read, so a stale value sends
        // Linux down the wrong branch and breaks per-cpu accesses.
        let live = match msr {
            IA32_GS_BASE => vmcb.read_u64(VMCB_SAVE_GS + 8).ok(),
            IA32_KERNEL_GS_BASE => vmcb.read_u64(VMCB_SAVE_KERNEL_GS_BASE).ok(),
            _ => None,
        };
        match live.or_else(|| guest.read_msr(msr)) {
            Some(value) => {
                match msr {
                    IA32_GS_BASE => guest.msrs.gs_base = value,
                    IA32_KERNEL_GS_BASE => guest.msrs.kernel_gs_base = value,
                    _ => {}
                }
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
) {
    let gpa = snapshot.exitinfo2;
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
fn svm_emulate_linux_cpuid(leaf: u32, subleaf: u32, tsc_hz: u64) -> SvmCpuidResult {
    match leaf {
        0x0000_0000 => {
            let vendor = b"GenuineIntel";
            SvmCpuidResult {
                eax: 0x0000_0016, // Max leaf (enough to cover 0x15 and 0x16)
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
                ebx: host.ebx & 0x0000_FF00, // CLFLUSH line size
                ecx: (host.ecx & ecx_allowed) | (1 << 31),
                edx: host.edx & edx_allowed,
            }
        }
        0x0000_0007 => SvmCpuidResult {
            eax: 0,
            ebx: 0,
            ecx: 0,
            edx: 0,
        },
        0x0000_0015 => {
            // Time Stamp Counter and Core Crystal Clock Information.
            // Report the real calibrated TSC rate so the guest's fast
            // calibration lands — the lane04 fake-1GHz stub made guest
            // time run ~(real/1GHz)x fast whenever RDTSC was readable.
            // TSC freq = crystal_hz * numerator / denominator; keep the
            // crystal field within u32 by reporting kHz units when the
            // calibrated rate exceeds 4.29 GHz.
            if tsc_hz == 0 {
                // Uncalibrated launch fallback: keep the old 1GHz story
                // rather than zeroing the leaf (a zero crystal makes
                // Linux skip the leaf entirely and PIT-calibrate).
                SvmCpuidResult {
                    eax: 1,
                    ebx: 1,
                    ecx: 1_000_000_000,
                    edx: 0,
                }
            } else if tsc_hz <= u32::MAX as u64 {
                SvmCpuidResult {
                    eax: 1,                 // denominator
                    ebx: 1,                 // numerator
                    ecx: tsc_hz as u32,     // crystal = TSC rate exactly
                    edx: 0,
                }
            } else {
                SvmCpuidResult {
                    eax: 1,
                    ebx: 1000,
                    ecx: (tsc_hz / 1000) as u32,
                    edx: 0,
                }
            }
        }
        0x0000_0016 => {
            // Processor Frequency Information: base/max MHz. Zero while
            // uncalibrated so Linux ignores the leaf.
            let mhz = if tsc_hz == 0 {
                0
            } else {
                (tsc_hz / 1_000_000) as u32
            };
            SvmCpuidResult {
                eax: mhz,
                ebx: mhz,
                ecx: 0,
                edx: 0,
            }
        }
        0x8000_0000 => SvmCpuidResult {
            eax: 0x8000_0004,
            ebx: 0,
            ecx: 0,
            edx: 0,
        },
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
    // INVARIANT: the manual slot arithmetic below reads the 9-push block
    // as [rsp]=rdx(host_save_pa), [rsp+8]=rsi(frame), [rsp+16]=rdi(vmcb_pa)
    // — VMSAVE host from [rsp], VMLOAD/VMRUN/VMSAVE guest with [rsp+16],
    // VMLOAD host from [rsp] again after the exit. Keep the push order and
    // the post-exit `push rdi` rebase in sync with these offsets.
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
        );
    }
    status
}

// ─── §9.5/lane04: ASID-scoped teardown flush (the AMD-feasible INVEPT
// analogue) ────────────────────────────────────────────────────────────
//
// AMD SVM has no standalone "invalidate this ASID" instruction
// (INVLPGA invalidates only one guest *linear* page per call — it
// cannot enumerate a dead guest's VA space).  The architected whole-ASID
// invalidation is a `VMRUN` whose VMCB carries `TLB_CONTROL != 0`
// (APM Vol. 2 §15.16): the processor performs the flush *during* VMRUN
// before the guest's first instruction.  With the `FlushByASID`
// CPUID feature `TLB_CONTROL=1` flushes only the entries tagged with the
// VMCB's `ASID`; without it the same encoding flushes the entire local
// TLB — always a superset of the entries being retired, so
// `SVM_TLB_FLUSH` is the single encoding both cases need.
//
// The teardown never re-enters the real guest: it runs a dedicated
// *scrub* VMCB (allocated once, globally) whose only guest instruction
// is `HLT` under the HLT intercept — the VMRUN performs the
// `TLB_CONTROL` flush, the first guest opcode immediately #VMEXITs, and
// control returns to the host having touched nothing else.  The scrub
// VMCB's `ASID` field names the retiring ASID, so with FlushByASID the
// flush is exactly ASID-scoped.
//
// One scrub must run **on each CPU of the `Vm`'s run-CPU history**
// because ASID-tagged TLB entries are per-logical-processor — that is
// what the `vm_doorbell` IPI coordinator issues `SvmAsidFlush` for.

/// VMCB `TLB_CONTROL` encoding used for teardown: `0x1` = "flush entire
/// TLB" — narrowed to exactly the VMCB's ASID when `FlushByASID` is
/// present (the §9.5 "narrowest available set" selection).
pub(crate) const SVM_TLB_FLUSH: u8 = 0x1;

/// Guest-physical GPA of the one-byte scrub code page (mirrors the
/// smoke shape: protected32 flat segments + NPT + RIP at the mapped
/// page so the VMCB passes the APM 15.5.1 VMRUN consistency checks).
const SCRUB_GPA_CODE: u64 = 0x1000;

/// Pages the teardown scrub needs — allocated once, lazily, and only
/// from non-IPI context (`ensure_asid_scrub_resources`).  One shared
/// set is correct because the `vm_doorbell` coordinator serializes
/// requests: at most one CPU ever executes the scrub VMRUN at a time,
/// and each run re-programs the VMCB wholesale.
struct SvmAsidScrub {
    hsave: Option<SvmPage>,
    vmcb: Option<VmcbPage>,
    npt: Option<Npt>,
    code: Option<SvmPage>,
    /// Probed once at provision time (caller context — never IPI) so the
    /// handler-side VMCB program writes `CLEAN_BITS` correctly without
    /// re-running the CPUID/MSR probe in interrupt context.
    vmcb_clean: bool,
}

impl SvmAsidScrub {
    const fn new() -> Self {
        Self {
            hsave: None,
            vmcb: None,
            npt: None,
            code: None,
            vmcb_clean: false,
        }
    }
}

static ASID_SCRUB: Mutex<SvmAsidScrub> = Mutex::new(SvmAsidScrub::new());

/// Per-CPU readiness for `scrub_asid_on_current_cpu`: bit `cpu` is set
/// after that CPU has `EFER.SVME=1` and `VM_HSAVE_PA` programmed to the
/// scrub hsave page.  Both are MSR writes — the IPI handler performs
/// them lazily, so NO allocation ever happens in doorbell context.
static ASID_SCRUB_READY_CPUS: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Allocate the scrub resources once.  Called by the §9.5 initiator
/// BEFORE publishing a `SvmAsidFlush` doorbell request — the IPI
/// handler path (`scrub_asid_on_current_cpu`) only performs MSR writes
/// and the VMRUN, never a PMM allocation (an IPI-context `PMM.lock()`
/// could deadlock against an interrupted holder).
pub(crate) fn ensure_asid_scrub_resources(vmcb_clean: bool) -> Result<(), SvmError> {
    let mut scrub = ASID_SCRUB.lock();
    scrub.vmcb_clean = vmcb_clean;
    if scrub.hsave.is_none() {
        scrub.hsave = Some(SvmPage::new_zeroed("svm-asid-scrub-hsave")?);
    }
    if scrub.vmcb.is_none() {
        scrub.vmcb = Some(VmcbPage::new_zeroed()?);
    }
    if scrub.npt.is_none() {
        let mut npt = Npt::new()?;
        let code = SvmPage::new_zeroed("svm-asid-scrub-code")?;
        // The scrub guest executes exactly one opcode: HLT, which is
        // intercepted (set_intercepts_basic arms SVM_INTERCEPT_HLT), so
        // the VMRUN exits immediately after the TLB_CONTROL flush.
        unsafe {
            *(code.virt as *mut u8) = 0xF4; // hlt
        }
        npt.map_4k(SCRUB_GPA_CODE, code.phys, NptPerms::rx())?;
        scrub.npt = Some(npt);
        scrub.code = Some(code);
    }
    Ok(())
}

/// Program the shared scrub VMCB for `asid`: the synthetic-smoke guest
/// shape (protected32 flat segments, NPT -> the one-page scrub mapping,
/// `RIP = SCRUB_GPA_CODE`) plus `TLB_CONTROL = SVM_TLB_FLUSH`.  Called
/// under the `ASID_SCRUB` lock; the caller (doorbell serialization)
/// guarantees a single in-flight scrub.
fn prepare_asid_scrub_vmcb(
    vmcb: &mut VmcbPage,
    ncr3: u64,
    asid: u32,
    vmcb_clean: bool,
) -> Result<(), SvmError> {
    vmcb.zero();
    vmcb.set_intercepts_basic()?;
    vmcb.set_asid(asid)?;
    vmcb.set_iopm_base(0)?;
    vmcb.set_msrpm_base(0)?;
    vmcb.write_u64(VMCB_CONTROL_TSC_OFFSET, 0)?;
    vmcb.set_tlb_control(SVM_TLB_FLUSH)?;
    vmcb.set_int_control(SVM_V_INTR_MASKING)?;
    vmcb.set_nested_paging(true, ncr3)?;
    if vmcb_clean {
        vmcb.write_u32(VMCB_CONTROL_CLEAN_BITS, 0)?;
    }

    vmcb.set_guest_cr0(CR0_PE | CR0_ET | CR0_NE)?;
    vmcb.set_guest_cr3(0)?;
    vmcb.set_guest_cr4(CR4_MCE)?;
    vmcb.set_guest_dr6(DR6_RESET)?;
    vmcb.set_guest_dr7(DR7_RESET)?;
    vmcb.set_guest_cpl(0)?;
    vmcb.set_guest_efer(EFER_SVME)?;
    vmcb.set_guest_rip(SCRUB_GPA_CODE)?;
    vmcb.set_guest_rsp(0x8000)?;
    vmcb.set_guest_rflags(GUEST_RFLAGS_RESERVED)?;
    vmcb.set_guest_rax(0)?;
    vmcb.set_guest_cr2(0)?;
    vmcb.set_guest_pat(DEFAULT_PAT)?;
    vmcb.set_guest_segments_protected_flat32()?;
    Ok(())
}

/// §9.5 ASID-scoped flush on the CURRENT CPU — the doorbell handler
/// body.  `asid` is the retiring VCPU ASID; the scrub VMRUN flushes it
/// on this logical processor.  Returns `Err` when the CPU cannot be
/// made SVM-ready (the doorbell records the error bit and the initiator
/// quarantines — never frees — the GuestMemory).
///
/// Runs in IPI context: no allocation, no serial logging, only the
/// lazily-one-time-per-CPU SVME/VM_HSAVE_PA MSR writes and one
/// scrub-guest VMRUN round-trip.
pub(crate) fn scrub_asid_on_current_cpu(asid: u32) -> Result<(), SvmError> {
    let cpu = crate::mm::tlb::current_cpu_index();
    let ready = ASID_SCRUB_READY_CPUS
        .load(core::sync::atomic::Ordering::Acquire);
    let (hsave_pa, vmcb_pa, ncr3, vmcb_clean);
    {
        let scrub = ASID_SCRUB.lock();
        let (Some(hsave), Some(vmcb), Some(npt)) =
            (scrub.hsave.as_ref(), scrub.vmcb.as_ref(), scrub.npt.as_ref())
        else {
            return Err(SvmError::MissingCapability("asid-scrub not provisioned"));
        };
        hsave_pa = hsave.phys.as_u64();
        vmcb_pa = vmcb.phys();
        ncr3 = npt.ncr3();
        vmcb_clean = scrub.vmcb_clean;
    }

    if ready & (1u64 << cpu) == 0 {
        // IPI context: quiet MSR-only variants — `enable_svme` /
        // `write_vm_hsave_pa` serial-log (a lock the interrupted context
        // may hold), so they must not run from the doorbell handler.
        let efer = unsafe { read_msr(IA32_EFER) };
        if (efer & EFER_SVME) == 0 {
            unsafe { write_msr(IA32_EFER, efer | EFER_SVME) };
        }
        if (unsafe { read_msr(IA32_EFER) } & EFER_SVME) == 0 {
            return Err(SvmError::MsrReadbackFailed("EFER.SVME"));
        }
        unsafe { write_msr(MSR_VM_HSAVE_PA, hsave_pa) };
        if unsafe { read_msr(MSR_VM_HSAVE_PA) } != hsave_pa {
            return Err(SvmError::MsrReadbackFailed("VM_HSAVE_PA"));
        }
        ASID_SCRUB_READY_CPUS
            .fetch_or(1u64 << cpu, core::sync::atomic::Ordering::AcqRel);
    }

    {
        let mut scrub = ASID_SCRUB.lock();
        let vmcb = scrub
            .vmcb
            .as_mut()
            .ok_or(SvmError::MissingCapability("asid-scrub vmcb"))?;
        prepare_asid_scrub_vmcb(vmcb, ncr3, asid, vmcb_clean)?;
    }

    let mut frame = SvmExitFrame::zeroed();
    let status = unsafe { svm_vmrun_stub(vmcb_pa, hsave_pa, &mut frame) };
    if status != 0 {
        return Err(SvmError::VmrunInvalid);
    }

    let scrub = ASID_SCRUB.lock();
    let vmcb = scrub
        .vmcb
        .as_ref()
        .ok_or(SvmError::MissingCapability("asid-scrub vmcb"))?;
    match vmcb.read_exitcode()? {
        SVM_EXIT_HLT => Ok(()),
        other => Err(SvmError::UnknownExit(other)),
    }
}
