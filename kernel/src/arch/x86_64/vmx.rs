//! Intel VMX bring-up for the explicit hypervisor smoke path.
//!
//! This module is compiled only behind the `hypervisor` feature. The default
//! boot path never probes VMX, toggles CR4.VMXE, writes VMX MSRs, or executes
//! VMX instructions.

#![allow(dead_code)]

// D9/I6: VmxRegion, Vmcs, and GuestPage must not be Copy. The `impl Drop`
// on VmxRegion and GuestPage makes them non-Copy (Rust forbids Copy on
// types with Drop). Vmcs contains VmxRegion, so it is transitively
// non-Copy. If someone re-adds `#[derive(Copy)]`, compilation fails with
// E0204.

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use core::arch::asm;
use core::cmp::min;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use heapless::Vec;
use crate::irqmutex::IrqMutex as Mutex;

const IA32_FEATURE_CONTROL: u32 = 0x0000_003a;
const IA32_APIC_BASE: u32 = 0x0000_001b;
const IA32_TSC: u32 = 0x0000_0010;
const IA32_MISC_ENABLE: u32 = 0x0000_01a0;
const IA32_PAT: u32 = 0x0000_0277;
const IA32_MTRR_CAP: u32 = 0x0000_00fe;
const IA32_MTRR_DEF_TYPE: u32 = 0x0000_02ff;
const IA32_SYSENTER_CS: u32 = 0x0000_0174;
const IA32_SYSENTER_ESP: u32 = 0x0000_0175;
const IA32_SYSENTER_EIP: u32 = 0x0000_0176;

/// F-E3-2 (PLAN-PHASE9 9.3): IA32_KERNEL_GS_BASE is NOT part of VMCS host
/// state — VM-exit restores only IA32_GS_BASE. Saved before the guest cycle
/// and restored by `vmxoff_bsp`, which every launch path reaches. 0 = not
/// saved (the kernel never maps GS at physical zero).
static SAVED_KERNEL_GS_BASE: AtomicU64 = AtomicU64::new(0);

fn save_kernel_gs_base_for_launch() {
    let value = unsafe { read_msr(IA32_KERNEL_GS_BASE) };
    SAVED_KERNEL_GS_BASE.store(value, Ordering::Release);
}

fn restore_kernel_gs_base_after_launch() {
    let saved = SAVED_KERNEL_GS_BASE.swap(0, Ordering::AcqRel);
    if saved != 0 {
        unsafe { write_msr(IA32_KERNEL_GS_BASE, saved) };
    }
}
const IA32_EFER: u32 = 0xc000_0080;
const IA32_STAR: u32 = 0xc000_0081;
const IA32_LSTAR: u32 = 0xc000_0082;
const IA32_CSTAR: u32 = 0xc000_0083;
const IA32_SFMASK: u32 = 0xc000_0084;
const IA32_FS_BASE: u32 = 0xc000_0100;
const IA32_GS_BASE: u32 = 0xc000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xc000_0102;
const IA32_TSC_AUX: u32 = 0xc000_0103;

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
const EFER_SCE: u64 = 1 << 0;
const EFER_LME: u64 = 1 << 8;
const EFER_LMA: u64 = 1 << 10;
const EFER_NXE: u64 = 1 << 11;

const FEATURE_CONTROL_LOCK: u64 = 1 << 0;
const FEATURE_CONTROL_VMXON_OUTSIDE_SMX: u64 = 1 << 2;
const VMX_BASIC_TRUE_CTLS: u64 = 1 << 55;

const CPU_BASED_HLT_EXITING: u32 = 1 << 7;
const CPU_BASED_CPUID_EXITING: u32 = 1 << 21;
// `CPU_BASED_UNCOND_IO_EXITING` / `CPU_BASED_USE_IO_BITMAPS` /
// `CPU_BASED_USE_MSR_BITMAPS` live in
// `crate::arch::x86_64::intercept_bitmaps` — the shared pure policy
// (`vmx_bitmap_proc_bits`) resolves the either/or mode word so host
// tests pin it directly.
const CPU_BASED_ACTIVATE_SECONDARY_CONTROLS: u32 = 1 << 31;
const SECONDARY_ENABLE_EPT: u32 = 1 << 1;
const SECONDARY_UNRESTRICTED_GUEST: u32 = 1 << 7;
const VM_EXIT_HOST_ADDRESS_SPACE_SIZE: u32 = 1 << 9;

const EPT_CAP_4_LEVEL_WALK: u64 = 1 << 6;
const EPT_CAP_MEMORY_TYPE_WB: u64 = 1 << 14;
const EPT_CAP_AD_BITS: u64 = 1 << 21;
// IA32_VMX_EPT_VPID_CAP (0x48C) invalidation-capability bits (SDM A.10):
// bit 20 = INVEPT supported at all, bit 25 = single-context type,
// bit 26 = all-context type.
const EPT_CAP_INVEPT: u64 = 1 << 20;
const EPT_CAP_INVEPT_SINGLE: u64 = 1 << 25;
const EPT_CAP_INVEPT_ALL: u64 = 1 << 26;
const EPT_READ: u64 = 1 << 0;
const EPT_WRITE: u64 = 1 << 1;
const EPT_EXEC: u64 = 1 << 2;
const EPT_MEMORY_TYPE_WB: u64 = 6 << 3;
const EPT_ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;
const EPTP_WB: u64 = 6;
const EPTP_4_LEVEL: u64 = 3 << 3;
const EPTP_ENABLE_AD: u64 = 1 << 6;

const VMCS_CTRL_PIN_BASED: u64 = 0x4000;
const VMCS_CTRL_CPU_BASED: u64 = 0x4002;
const VMCS_CTRL_EXCEPTION_BITMAP: u64 = 0x4004;
const VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MASK: u64 = 0x4006;
const VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MATCH: u64 = 0x4008;
const VMCS_CTRL_CR3_TARGET_COUNT: u64 = 0x400a;
const VMCS_CTRL_VM_EXIT_CONTROLS: u64 = 0x400c;
const VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT: u64 = 0x400e;
const VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT: u64 = 0x4010;
const VMCS_CTRL_VM_ENTRY_CONTROLS: u64 = 0x4012;
const VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT: u64 = 0x4014;
const VMCS_CTRL_VM_ENTRY_INTR_INFO: u64 = 0x4016;
const VMCS_CTRL_VM_ENTRY_EXCEPTION_ERROR_CODE: u64 = 0x4018;
const VMCS_CTRL_VM_ENTRY_INSTRUCTION_LEN: u64 = 0x401a;
const VMCS_CTRL_TPR_THRESHOLD: u64 = 0x401c;
const VMCS_CTRL_SECONDARY_CPU_BASED: u64 = 0x401e;
// §24.6.4/§24.6.9 bitmap pointer fields — written at launch prep from a
// `VmxInterceptBitmaps`; the VMCS names pages, never their contents.
const VMCS_CTRL_IO_BITMAP_A: u64 = 0x2000;
const VMCS_CTRL_IO_BITMAP_B: u64 = 0x2002;
const VMCS_CTRL_MSR_BITMAP: u64 = 0x2004;
const VMCS_CTRL_EPT_POINTER: u64 = 0x201a;
const VMCS_CTRL_CR0_GUEST_HOST_MASK: u64 = 0x6000;
const VMCS_CTRL_CR4_GUEST_HOST_MASK: u64 = 0x6002;
const VMCS_CTRL_CR0_READ_SHADOW: u64 = 0x6004;
const VMCS_CTRL_CR4_READ_SHADOW: u64 = 0x6006;

const VMCS_RO_GUEST_PHYSICAL_ADDRESS: u64 = 0x2400;
const VMCS_RO_VM_INSTRUCTION_ERROR: u64 = 0x4400;
const VMCS_RO_VM_EXIT_REASON: u64 = 0x4402;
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
const VMCS_GUEST_CS_AR: u64 = 0x4816;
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
const VMCS_GUEST_EFER: u64 = 0x2806;
const VMCS_GUEST_CR0: u64 = 0x6800;
const VMCS_GUEST_CR3: u64 = 0x6802;
const VMCS_GUEST_CR4: u64 = 0x6804;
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
const SMOKE_GPA_CODE: u64 = 0x1000;
const SMOKE_GPA_UNMAPPED_READ: u64 = 0x2000;
const SMOKE_GUEST_RSP: u64 = 0x8000;
const SMOKE_IO_PORT: u16 = 0x00e9;
const UART_COM1_BASE: u16 = 0x03f8;
const UART_COM1_LAST: u16 = UART_COM1_BASE + 7;
/// COM2 — the lane04 interactive transport. Guest ttyS1 (0x2f8, IRQ3)
/// is emulated by `VmxLinuxUart2` and bridged byte-for-byte onto the
/// machine's physical COM2 (`crate::serial::SERIAL2`, QEMU's second
/// `-serial` backend). Transport-only; COM1 stays the lane05 channel.
/// Port window + device model shared with SVM via `uart16550_com2`.
const UART_COM2_BASE: u16 = super::uart16550_com2::UART_COM2_BASE;
const UART_COM2_LAST: u16 = super::uart16550_com2::UART_COM2_LAST;
const UART_RBR_THR_DLL: u16 = 0;
const UART_IER_DLM: u16 = 1;
const UART_IIR_FCR: u16 = 2;
const UART_LCR: u16 = 3;
const UART_MCR: u16 = 4;
const UART_LSR_OFFSET: u16 = 5;
const UART_MSR: u16 = 6;
const UART_SCR: u16 = 7;
const UART_LCR_DLAB: u8 = 1 << 7;
// Interrupt/line-status bit values share the single source of truth in
// `arch::x86_64::uart16550` with the SVM backend.
const UART_IIR_NO_INTERRUPT: u8 = super::uart16550::IIR_NO_INTERRUPT;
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
const PCI_CONFIG_ADDRESS: u16 = 0x0cf8;
/// SVM parity: the config-address latch is byte-accessible across the
/// whole 0xcf8-0xcfb window.
const PCI_CONFIG_ADDRESS_FIRST: u16 = PCI_CONFIG_ADDRESS;
const PCI_CONFIG_ADDRESS_LAST: u16 = 0x0cfb;
const PCI_CONFIG_DATA_FIRST: u16 = 0x0cfc;
const PCI_CONFIG_DATA_LAST: u16 = 0x0cff;
const SMOKE_FAIL_UNKNOWN_EXIT: u64 = 1;
const SMOKE_FAIL_BAD_EPT_LEN: u64 = 2;
const SMOKE_FAIL_BAD_IO: u64 = 3;
const SMOKE_FAIL_NOT_BSP: u64 = 4;
const LINUX_FAIL_UNKNOWN_EXIT: u64 = 0x100;
const LINUX_FAIL_BAD_IO: u64 = 0x101;
const LINUX_FAIL_BAD_EPT: u64 = 0x102;
const LINUX_FAIL_MSR: u64 = 0x103;
const LINUX_FAIL_EXIT_LIMIT: u64 = 0x104;
const LINUX_MAX_EXITS: u64 = 100_000;
const LINUX_GUEST_DEBUG: bool = cfg!(feature = "linux-guest-debug");
const LINUX_FIRST_UNSUPPORTED_NONE: u64 = 0;
const LINUX_INIT_MARKER: &[u8] = b"Run /init as init process";
const LINUX_VERSION_MARKER: &[u8] = b"Linux version";
const LINUX_USERSPACE_MARKER: &[u8] = b"VeridianOS Linux guest init reached";
const LINUX_PANIC_MARKER: &[u8] = b"Kernel panic";
const LINUX_OOPS_MARKER: &[u8] = b"Oops";
/// Lane04 deep-init payload terminal marker (kernel/payloads/
/// linux-lane04deep): emitted after the payload's mount/procfs/dev/exec
/// sequence completes. A payload that never prints it simply falls back
/// to the post-userspace grace bound.
const LINUX_PAYLOAD_DONE_MARKER: &[u8] = b"lane04 deep-init sequence complete";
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
// jiffies. Sized for the corrected timing regime (SVM parity).
const LINUX_POST_INIT_GRACE_EXITS: u64 = 96_000;
const LINUX_POST_USERSPACE_GRACE_EXITS: u64 = 120_000;
/// Post-completion drain: enough exits for the payload's trailing
/// poweroff attempt (printk bytes + the ACPI/reset port poke) to land
/// or fail before the VM stops.
const LINUX_PAYLOAD_DRAIN_EXITS: u64 = 2_048;
/// Lane04 interactive-session marker: the shell payload's /init writes
/// this line to the console (COM1) immediately before spawning the
/// shell on guest ttyS1. It opts the run into the interactive-session
/// budget — the post-init/post-userspace graces stop applying and the
/// run instead ends on the first of:
///   (a) the payload-done drain (shell exited → init emits DONE),
///   (b) COM2 quiet for `LINUX_SESSION_QUIET_EXITS` exits, or
///   (c) the absolute cap `LINUX_SESSION_MAX_EXITS` from the marker.
/// Same contract as the SVM model; identical marker, identical bounds.
const LINUX_SHELL_SESSION_MARKER: &[u8] = b"lane04 interactive shell up";
/// Quiet-exit bound for an armed interactive session: if neither the
/// guest nor the host has touched COM2 for this many exits the session
/// is declared idle and the run stops.
const LINUX_SESSION_QUIET_EXITS: u64 = 150_000;
/// Absolute session cap added to the marker's exit index — bounds a
/// session that never goes quiet (host keeps poking the socket).
const LINUX_SESSION_MAX_EXITS: u64 = 2_000_000;

const MAX_EPT_TABLE_PAGES: usize = 160;
// Phase-11.5 contract caps the guest window at 128 MiB
// (docs/phase-11_5-linux-guest-payload.md). `linux-guest-96m` opts into a
// 96 MiB window for hosts whose QEMU envelope is capped at 256 MiB (WSL2-KVM
// lane runs): a 256 MiB VM exposes only ~114 MiB of order-10-capable PMM
// frames after firmware/boot reservations, so the 128 MiB window cannot be
// allocated there. 96 MiB stays above the ~66 MiB floor implied by the fixed
// initramfs GPA (LINUX_INITRAMFS_GPA + payload size).
#[cfg(feature = "linux-guest-96m")]
const LINUX_GUEST_RAM_MIB: usize = 96;
#[cfg(not(feature = "linux-guest-96m"))]
const LINUX_GUEST_RAM_MIB: usize = 128;
const LINUX_GUEST_CHUNK_MIB: usize = 4;
const LINUX_GUEST_CHUNK_ORDER: usize = 10;
const LINUX_GUEST_RAM_REGIONS: usize = LINUX_GUEST_RAM_MIB / LINUX_GUEST_CHUNK_MIB;
const LINUX_GUEST_RAM_SIZE: u64 = (LINUX_GUEST_RAM_MIB as u64) * 1024 * 1024;
const LINUX_GUEST_CHUNK_SIZE: u64 = (LINUX_GUEST_CHUNK_MIB as u64) * 1024 * 1024;
const LINUX_BOOT_PARAMS_GPA: u64 = 0x0009_0000;
const LINUX_CMDLINE_GPA: u64 = 0x0009_8000;
const LINUX_KERNEL_GPA: u64 = 0x0100_0000;
const LINUX_INITRAMFS_GPA: u64 = 0x0400_0000;
const LINUX_STACK_TOP_GPA: u64 = 0x0008_0000;
const LINUX_CMDLINE: &[u8] =
    b"console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp initcall_blacklist=i8042_init\0";

const BZ_SETUP_SECTS_OFF: usize = 0x01f1;
const BZ_BOOT_FLAG_OFF: usize = 0x01fe;
const BZ_HEADER_MAGIC_OFF: usize = 0x0202;
const BZ_VERSION_OFF: usize = 0x0206;
const BZ_TYPE_OF_LOADER_OFF: usize = 0x0210;
const BZ_LOADFLAGS_OFF: usize = 0x0211;
const BZ_RAMDISK_IMAGE_OFF: usize = 0x0218;
const BZ_RAMDISK_SIZE_OFF: usize = 0x021c;
const BZ_HEAP_END_PTR_OFF: usize = 0x0224;
const BZ_CMD_LINE_PTR_OFF: usize = 0x0228;
const BZ_CODE32_START_OFF: usize = 0x0214;
const BZ_SETUP_HEADER_END: usize = 0x0290;
const BZ_MIN_HEADER_SIZE: usize = 0x0218;
const BZ_DEFAULT_SETUP_SECTS: usize = 4;
const BOOT_PARAMS_E820_ENTRIES_OFF: usize = 0x01e8;
const BOOT_PARAMS_E820_TABLE_OFF: usize = 0x02d0;
const BOOT_PARAMS_E820_ENTRY_SIZE: usize = 20;
const E820_TYPE_RAM: u32 = 1;
const E820_TYPE_RESERVED: u32 = 2;
const INITRAMFS_NEWC_MAGIC: &[u8] = b"070701";
const INITRAMFS_TRAILER: &[u8] = b"TRAILER!!!";
const MOCK_BZIMAGE_SETUP_SECTS: usize = 4;
const MOCK_BZIMAGE_PROTECTED_OFFSET: usize = (MOCK_BZIMAGE_SETUP_SECTS + 1) * 512;
const MOCK_BZIMAGE: [u8; 4096] = {
    let mut image = [0u8; 4096];
    image[BZ_SETUP_SECTS_OFF] = MOCK_BZIMAGE_SETUP_SECTS as u8;
    image[BZ_BOOT_FLAG_OFF] = 0x55;
    image[BZ_BOOT_FLAG_OFF + 1] = 0xaa;
    image[BZ_HEADER_MAGIC_OFF] = b'H';
    image[BZ_HEADER_MAGIC_OFF + 1] = b'd';
    image[BZ_HEADER_MAGIC_OFF + 2] = b'r';
    image[BZ_HEADER_MAGIC_OFF + 3] = b'S';
    image[BZ_VERSION_OFF] = 0x0f;
    image[BZ_VERSION_OFF + 1] = 0x02;
    image[BZ_LOADFLAGS_OFF] = 0x01;
    image[BZ_CODE32_START_OFF] = 0x00;
    image[BZ_CODE32_START_OFF + 1] = 0x00;
    image[BZ_CODE32_START_OFF + 2] = 0x00;
    image[BZ_CODE32_START_OFF + 3] = 0x01;
    image[MOCK_BZIMAGE_PROTECTED_OFFSET] = 0xf4;
    image
};

static BSP_HOST: Mutex<VmxHost> = Mutex::new(VmxHost::new());
static SMOKE_CPUID_SEEN: AtomicBool = AtomicBool::new(false);
static SMOKE_IO_SEEN: AtomicBool = AtomicBool::new(false);
static SMOKE_EPT_VIOLATION_SEEN: AtomicBool = AtomicBool::new(false);
static SMOKE_HLT_SEEN: AtomicBool = AtomicBool::new(false);
static SMOKE_FAILURE_REASON: AtomicU64 = AtomicU64::new(0);
static LINUX_UART_SEEN: AtomicBool = AtomicBool::new(false);
static LINUX_HLT_SEEN: AtomicBool = AtomicBool::new(false);
static LINUX_VMEXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_CPUID_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_IO_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_MSR_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_EPT_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_HLT_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_UNKNOWN_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_UART_BYTE_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_UART_LINE_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_VERSION_SEEN: AtomicBool = AtomicBool::new(false);
static LINUX_INIT_REACHED: AtomicBool = AtomicBool::new(false);
static LINUX_USERSPACE_SEEN: AtomicBool = AtomicBool::new(false);
static LINUX_INIT_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_USERSPACE_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_PAYLOAD_DONE_SEEN: AtomicBool = AtomicBool::new(false);
static LINUX_PAYLOAD_DONE_EXIT_COUNT: AtomicU64 = AtomicU64::new(0);
static LINUX_GUEST_PANIC_SEEN: AtomicBool = AtomicBool::new(false);
static LINUX_FIRST_UNSUPPORTED_PORT: AtomicU64 = AtomicU64::new(LINUX_FIRST_UNSUPPORTED_NONE);
static LINUX_FIRST_UNSUPPORTED_MSR: AtomicU64 = AtomicU64::new(LINUX_FIRST_UNSUPPORTED_NONE);
static LINUX_FIRST_UNKNOWN_EXIT: AtomicU64 = AtomicU64::new(LINUX_FIRST_UNSUPPORTED_NONE);
static LINUX_FAILURE_REASON: AtomicU64 = AtomicU64::new(0);
static LINUX_LAST_EXIT_REASON: AtomicU64 = AtomicU64::new(0);
/// Lane04 interactive-session state (COM2 shell): armed when the
/// payload's /init prints `LINUX_SHELL_SESSION_MARKER` on COM1. While
/// armed the init/userspace grace bounds are replaced by the quiet/max
/// session bounds below — the atomic mirror of SVM's `shell_session` /
/// `session_idle_deadline` / `session_max_exit` run-state fields.
static LINUX_SESSION_ARMED: AtomicBool = AtomicBool::new(false);
static LINUX_SESSION_IDLE_DEADLINE: AtomicU64 = AtomicU64::new(0);
static LINUX_SESSION_MAX_EXIT: AtomicU64 = AtomicU64::new(0);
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
    NonBootstrapCpu(usize),
    BadEptMapping,
    EptWalkFailed,
    EptUnexpectedMapping,
    GuestMemoryOutOfRange,
    InvalidBzImage(&'static str),
    InvalidLinuxPayload(&'static str),
    SmokeFailed(u64),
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
    /// IA32_VMX_EPT_VPID_CAP[20]: the INVEPT instruction exists.
    pub invept: bool,
    /// IA32_VMX_EPT_VPID_CAP[25]: INVEPT type 1 (single-context) works.
    pub invept_single: bool,
    /// IA32_VMX_EPT_VPID_CAP[26]: INVEPT type 2 (all-context) works.
    pub invept_all: bool,
}

/// §9.5/lane04: the INVEPT invalidation type a retired `Ept` root is
/// flushed with. **Single-context is the chosen form** (type 1): the
/// descriptor names exactly the retiring EPTP, so only translations
/// derived from that root die — the §9.5 "narrowest set" analogue of the
/// accumulated run-CPU mask. All-context (type 2) is the recorded
/// fallback for CPUs that implement INVEPT without the single-context
/// form (it is a superset: it invalidates every EPTP's translations, so
/// correctness holds, merely wider). Neither ⇒ the `Ept` records
/// `invept_ty: None` and the §9.5 teardown refuses (quarantine) rather
/// than freeing a root whose translations may still be live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InveptType {
    /// INVEPT type 1 — single-context, descriptor names the retired EPTP.
    SingleContext = 1,
    /// INVEPT type 2 — all-context, flushes every EPTP's translations.
    AllContext = 2,
}

impl InveptType {
    pub const fn as_u64(self) -> u64 {
        self as u64
    }

    /// Pick the preferred type from probed capabilities: single-context
    /// whenever present, else all-context, else none.
    pub const fn choose(caps: &VmxCapabilities) -> Option<Self> {
        if caps.invept && caps.invept_single {
            Some(Self::SingleContext)
        } else if caps.invept && caps.invept_all {
            Some(Self::AllContext)
        } else {
            None
        }
    }
}

#[derive(Debug)]
pub struct VmxRegion {
    phys: PhysAddr,
    virt: u64,
}

impl Drop for VmxRegion {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        let _ = pmm.free(self.phys, 0);
    }
}

#[derive(Debug)]
pub struct Vmcs {
    region: VmxRegion,
}

#[derive(Debug)]
pub struct GuestPage {
    phys: PhysAddr,
}

impl Drop for GuestPage {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        let _ = pmm.free(self.phys, 0);
    }
}

#[derive(Debug)]
pub struct Ept {
    pml4: PhysAddr,
    table_pages: Vec<PhysAddr, MAX_EPT_TABLE_PAGES>,
    eptp: u64,
    /// §9.5/lane04: the INVEPT type this root is flushed with at
    /// teardown — chosen once at allocation from the probed caps.
    /// `None` ⇒ the CPU has no INVEPT form; the §9.5 teardown refuses
    /// (quarantine) rather than freeing into unflushed reuse.
    invept_ty: Option<InveptType>,
    /// §9.5 ordering pin: set by `retire()` when the root's INVEPT
    /// obligation has been issued. `Drop` frees the backing pages — the
    /// R0.5 `GuestMemory` path must call `retire()` first so a PMM
    /// page reuse can never produce a live-EPTP alias. The standalone
    /// smoke/Linux paths drop without retiring (their EPT was never
    /// handed to the object model); this flag is an audit marker, not a
    /// Drop gate.
    retired: bool,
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
}

#[derive(Debug, Clone, Copy)]
pub struct VmExitContext {
    reason: u64,
    basic_reason: u64,
    qualification: u64,
    instruction_len: u64,
    guest_rip: u64,
    guest_physical_address: u64,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GuestKind {
    None,
    Smoke,
    Linux,
}

#[derive(Debug, Clone, Copy)]
pub enum LinuxGuestResult {
    PayloadMissing,
    VmEntryFailure,
    FirstUartByte,
    LinuxVersionSeen,
    InitReached,
    UserspaceReached,
    GuestPanic,
    Halted,
    UnknownExit,
    ExitLimitReached,
    EptViolation,
    UnsupportedMsr,
    UnsupportedPort,
    Stopped,
}

#[derive(Debug, Clone, Copy)]
pub struct LinuxGuestSmokeReport {
    pub result: LinuxGuestResult,
    pub payload_present: bool,
    pub vm_entry_attempted: bool,
    pub vm_entry_failed: bool,
    pub uart_output_seen: bool,
    pub linux_version_seen: bool,
    pub init_reached: bool,
    pub userspace_seen: bool,
    /// Lane04 deep-init payload terminal marker seen on the emulated
    /// UART (post-UserspaceReached milestone).
    pub payload_done_seen: bool,
    pub guest_panic_seen: bool,
    pub hlt_seen: bool,
    pub exit_count: u64,
    pub cpuid_exits: u64,
    pub io_exits: u64,
    pub msr_exits: u64,
    pub ept_violations: u64,
    pub hlt_exits: u64,
    pub unknown_exits: u64,
    pub uart_bytes: u64,
    pub uart_lines: u64,
    pub failure_reason: u64,
    pub last_exit_reason: u64,
    pub first_unsupported_port: u64,
    pub first_unsupported_msr: u64,
    pub first_unknown_exit: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct UartWriteEvent {
    byte_emitted: bool,
    line_flushed: bool,
    linux_version_seen: bool,
    init_reached: bool,
    userspace_seen: bool,
    payload_done_seen: bool,
    panic_seen: bool,
    /// Lane04 interactive-session marker seen on COM1 — arms the COM2
    /// session budget (SVM `shell_session_open` parity).
    shell_session_open: bool,
}

impl UartWriteEvent {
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

#[derive(Debug)]
struct VirtualUart16550 {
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
    /// Level-latch for the COM1 (IRQ4) injection edge, symmetric to the
    /// SVM model: asserted after a VM-entry injection while any UART
    /// interrupt source is pending, cleared when all sources drain — a
    /// level-triggered line reasserts only after the guest services the
    /// cause.
    irq_asserted: bool,
}

impl VirtualUart16550 {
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

    fn reset(&mut self) {
        *self = Self::new();
    }

    /// 16550 THRI interrupt condition: `IER.THRI` armed while THR is
    /// empty. Level-triggered on real hardware, and our transmit model
    /// empties THR instantly (`LSR.THRE` pinned set), so the condition
    /// reduces to "guest armed THRI" — computed, never latched. Shared
    /// pure logic with the SVM backend (`uart16550`).
    fn thri_pending(&self) -> bool {
        super::uart16550::thri_pending(self.ier, self.lsr)
    }

    /// Any UART interrupt source pending for IRQ4. Unlike the SVM model
    /// this backend has no host→guest RX producer (the GCP channel is
    /// bound in `SvmLinuxUart` only), so `rx_queued` is always false and
    /// only the THR-empty source is modelled.
    fn irq_pending(&self) -> bool {
        super::uart16550::irq_pending(self.ier, self.lsr, false)
    }

    /// IIR read: reports `IIR.THRI` (0x02) whenever the guest armed
    /// `IER.THRI` (the instant-transmit model keeps THR permanently
    /// empty); otherwise the register reads as before (no interrupt
    /// pending). Without THRI the guest 8250 driver's `__start_tx` sees
    /// `IIR=NO_INTERRUPT` right after arming and never kicks the xmit
    /// ring — the pre-parity gap this closes. Shared pure logic.
    fn read_iir(&self) -> u8 {
        super::uart16550::iir_readback(self.ier, self.lsr, false, self.iir)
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
            UART_IIR_FCR => self.read_iir(),
            UART_LCR => self.lcr,
            UART_MCR => self.mcr,
            UART_LSR_OFFSET => self.lsr | UART_LSR_THRE | UART_LSR_TEMT,
            UART_MSR => self.msr,
            UART_SCR => self.scr,
            _ => 0,
        }
    }

    fn write(&mut self, offset: u16, value: u8) -> UartWriteEvent {
        if self.dlab_enabled() {
            match offset {
                UART_RBR_THR_DLL => {
                    self.dll = value;
                    self.log_divisor();
                    return UartWriteEvent::default();
                }
                UART_IER_DLM => {
                    self.dlm = value;
                    self.log_divisor();
                    return UartWriteEvent::default();
                }
                _ => {}
            }
        }

        match offset {
            UART_RBR_THR_DLL => self.write_thr(value),
            UART_IER_DLM => {
                self.ier = value;
                UartWriteEvent::default()
            }
            UART_IIR_FCR => {
                self.fcr = value;
                UartWriteEvent::default()
            }
            UART_LCR => {
                self.lcr = value;
                UartWriteEvent::default()
            }
            UART_MCR => {
                self.mcr = value;
                UartWriteEvent::default()
            }
            UART_SCR => {
                self.scr = value;
                UartWriteEvent::default()
            }
            _ => UartWriteEvent::default(),
        }
    }

    fn dlab_enabled(&self) -> bool {
        (self.lcr & UART_LCR_DLAB) != 0
    }

    fn divisor(&self) -> u16 {
        ((self.dlm as u16) << 8) | self.dll as u16
    }

    fn log_divisor(&self) {
        let divisor = self.divisor();
        if divisor != 0 {
            crate::serial_println!(
                "[VM][UART] configured divisor {} baud {}",
                divisor,
                115_200u32 / divisor as u32
            );
        }
    }

    fn write_thr(&mut self, value: u8) -> UartWriteEvent {
        self.thr = value;
        self.lsr |= UART_LSR_THRE | UART_LSR_TEMT;
        self.saw_output = true;

        let mut event = UartWriteEvent {
            byte_emitted: true,
            ..UartWriteEvent::default()
        };
        match value {
            b'\n' => event.merge(self.flush_line()),
            b'\r' => {}
            b'\t' | 0x20..=0x7e => event.merge(self.push_printable(value)),
            _ => {
                event.merge(self.flush_line());
                crate::serial_println!("[VM][UART][byte] {:#04x}", value);
            }
        }
        event
    }

    fn push_printable(&mut self, value: u8) -> UartWriteEvent {
        // A full line buffer forces an early flush; that flush can carry a
        // marker (long printk records exceed 160 bytes), so the event must be
        // returned to the caller rather than dropped.
        let mut event = UartWriteEvent::default();
        if self.line_len == self.line_buffer.len() {
            event = self.flush_line();
        }
        self.line_buffer[self.line_len] = value;
        self.line_len += 1;
        event
    }

    fn flush_line(&mut self) -> UartWriteEvent {
        if self.line_len == 0 {
            return UartWriteEvent::default();
        }
        let event = UartWriteEvent {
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
            serial.write_string("[VM][UART] ");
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

/// Second emulated UART: guest COM2 (0x2F8, IRQ3), the lane04
/// interactive transport — the VMX mirror of `SvmLinuxUart2`. The
/// register file, transport ring and interrupt semantics live in the
/// shared `uart16550_com2::Com2Uart` model (one source of truth with
/// the SVM backend); this wrapper carries only the host-visible halves
/// — the physical COM2 probe/forward and the `[VM][UART2]` diagnostic
/// line mirror, same contract as `[SVM][UART2]`.
#[derive(Debug)]
struct VmxLinuxUart2 {
    /// Shared COM2 device model — registers, RX ring, counters, latch.
    inner: super::uart16550_com2::Com2Uart,
    /// Whether the machine's physical COM2 probed present at guest
    /// launch; absent → TX bytes log-only, RX queue never fed.
    host_present: bool,
    /// Lane-04 console mode (`SYS_GUEST_RUN`): guest THR bytes also
    /// mirror verbatim onto COM1 — the operator's wire — and the
    /// prefixed `[VM][UART2]` diagnostic mirror is suppressed so the
    /// transcript isn't doubled there. SVM `console_mirror` parity.
    console_mirror: bool,
    /// Line mirror buffer for the diagnostic log.
    line_buffer: [u8; UART_LINE_BUFFER_SIZE],
    line_len: usize,
}

impl VmxLinuxUart2 {
    const fn new() -> Self {
        Self {
            inner: super::uart16550_com2::Com2Uart::new(),
            host_present: false,
            console_mirror: false,
            line_buffer: [0; UART_LINE_BUFFER_SIZE],
            line_len: 0,
        }
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.host_present = false;
        self.console_mirror = false;
        self.line_len = 0;
    }

    /// Probe + init the machine's second 16550 (QEMU's second -serial
    /// backend) — the SVM `SvmLinuxUart2::new` probe moved out of the
    /// constructor because `VmxHost::new` is const. Called once per
    /// Linux-guest launch. Absent port ⇒ transport-less COM2: the
    /// emulated port still works for the guest, it just has no peer.
    fn arm_host_transport(&mut self) {
        let present = {
            let transport = crate::serial::SERIAL2.lock();
            let present = transport.probe();
            if present {
                transport.init_transport();
            }
            present
        };
        self.host_present = present;
        crate::serial_println!("[VM][UART2] host COM2 transport present={}", present);
    }

    fn read(&mut self, offset: u16) -> u8 {
        self.inner.read(offset)
    }

    /// Guest register write: shared register-file effects first, then
    /// the host-visible halves — THR bytes forward to the physical COM2
    /// backend and mirror into the diagnostic log.
    fn write(&mut self, offset: u16, value: u8) {
        let effect = self.inner.write(offset, value);
        if effect.divisor_written {
            self.log_divisor();
        }
        if let Some(byte) = effect.tx_byte {
            self.forward_thr(byte);
        }
    }

    /// Guest→host byte: forward to the physical COM2 backend when wired
    /// and mirror into the diagnostic log (line discipline matches
    /// COM1's — printable buffered, '\n' flushes, control bytes noted).
    /// Console mode mirrors the byte verbatim onto COM1 and suppresses
    /// the prefixed diagnostic mirror — SVM `forward_thr` parity.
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
                crate::serial_println!("[VM][UART2][byte] {:#04x}", value);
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
            serial.write_string("[VM][UART2] ");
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
                "[VM][UART2] configured divisor {} baud {}",
                divisor,
                115_200u32 / divisor as u32
            );
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PortIoExit {
    port: u16,
    is_input: bool,
    size: u8,
    is_string: bool,
    is_rep: bool,
}

impl PortIoExit {
    fn decode(ctx: &VmExitContext) -> Result<Self, VmxError> {
        let size = match ctx.qualification & 0x7 {
            0 => 1,
            1 => 2,
            3 => 4,
            _ => return Err(VmxError::SmokeFailed(SMOKE_FAIL_BAD_IO)),
        };
        Ok(Self {
            port: ((ctx.qualification >> 16) & 0xffff) as u16,
            is_input: (ctx.qualification & (1 << 3)) != 0,
            is_string: (ctx.qualification & (1 << 4)) != 0,
            is_rep: (ctx.qualification & (1 << 5)) != 0,
            size,
        })
    }

    fn value_from_rax(&self, rax: u64) -> u32 {
        match self.size {
            1 => (rax & 0xff) as u32,
            2 => (rax & 0xffff) as u32,
            4 => (rax & 0xffff_ffff) as u32,
            _ => 0,
        }
    }

    fn write_rax(&self, rax: &mut u64, value: u32) {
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
struct LinuxMsrState {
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

impl LinuxMsrState {
    const fn new() -> Self {
        Self {
            efer: 0,
            fs_base: 0,
            gs_base: 0,
            kernel_gs_base: 0,
            apic_base: 0,
            pat: 0x0007_0406_0007_0406,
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

    fn reset(&mut self) {
        *self = Self::new();
    }
}

#[derive(Debug, Clone, Copy)]
struct LinuxPioState {
    pic1_mask: u8,
    /// PIC1 interrupt-vector base (ICW2), tracked with the same heuristic
    /// as the SVM model: PIC1_DATA writes that look like a vector base
    /// (8-aligned, >= 0x20) are ICW2; anything else is the OCW1 mask.
    /// IRQ4's delivered vector is `pic1_base + 4`.
    pic1_base: u8,
    pic2_mask: u8,
    pit_command: u8,
    pit_channel: [u8; 3],
    /// PIT channel-0 latch state for the hlt timer-wake, tracked with
    /// the same two-phase low/high write model as the SVM backend:
    /// `pit_ch0_programmed` gates whether a halted guest may be woken
    /// by an injected IRQ0 (the guest's tick).
    pit_ch0_latch: u16,
    pit_ch0_reload: u16,
    pit_ch0_latch_write: bool,
    pit_ch0_programmed: bool,
    cmos_index: u8,
    pci_config_address: u32,
    ps2_command: u8,
    pc_speaker: u8,
}

impl LinuxPioState {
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
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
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
    guest_code: Option<GuestPage>,
    linux_guest: Option<PreparedLinuxGuest>,
    vmx_stack: Option<VmxRegion>,
    /// §2.1 launch-path intercept bitmaps (MSR page + I/O A/B) — the
    /// VMCS pointer fields name these pages for the entire loaded span,
    /// so the set lives here and is dropped by `vmxoff_bsp`, never
    /// while a VMCS could still consult it.
    intercepts: Option<VmxInterceptBitmaps>,
    active_guest: GuestKind,
    uart: VirtualUart16550,
    /// Guest COM2 (0x2F8/IRQ3) — lane04 interactive transport UART,
    /// same shared device model as SVM's `SvmLinuxUart2`.
    uart2: VmxLinuxUart2,
    /// One-shot flag set by the Linux HLT handler when it chooses the
    /// timer-wake path: the next Resume boundary's injector offers
    /// IRQ0 (guest tick) as the lowest-priority candidate — the VMX
    /// counterpart of the SVM hlt path's direct EVENTINJ write, which
    /// likewise loses to a UART injection landing at the same entry.
    /// Only used on the legacy (uncalibrated) path — the calibrated
    /// accumulator-PIT supersedes it.
    timer_wake_pending: bool,
    /// Lane04 accumulator-PIT (docs/lane04-guest-timer-jitter-audit.md):
    /// wall-clock tick bookkeeping + IRQ0 in-service latch — the same
    /// `super::pit_accum` device model the SVM backend drives. The
    /// Resume-boundary injector offers IRQ0 below both UARTs; the HLT
    /// arm parks the vCPU until an owed tick or transport byte exists.
    pit: super::pit_accum::PitAccum,
    /// IRQ0 starve-break flag (accumulator-PIT): set when a UART
    /// injection won a boundary while a tick was deliverable — the
    /// next boundary gives the tick the slot first. Bounds UART
    /// priority to one boundary instead of letting a
    /// continuously-asserted line (IER.THRI) freeze guest time.
    pit_deferred: bool,
    linux_msrs: LinuxMsrState,
    linux_pio: LinuxPioState,
    /// Lane-04 console mode (`SYS_GUEST_RUN`): the run's host→guest path
    /// is the operator's own COM1 wire drained through the `~.` escape
    /// parser — the VMX mirror of `SvmLinuxRunState::console_mode`.
    console_mode: bool,
    /// BOL-tracked `~.` parser for the console-mode COM1 drain.
    console_escape: super::uart16550_com2::GuestEscape,
    /// Set when the `~.` escape completed on the COM1 drain — the next
    /// Resume boundary returns `VmExitAction::Stop` and the launch
    /// reports `GUEST_RUN_END_DETACH`.
    console_detach: bool,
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
            guest_code: None,
            linux_guest: None,
            vmx_stack: None,
            intercepts: None,
            active_guest: GuestKind::None,
            uart: VirtualUart16550::new(),
            uart2: VmxLinuxUart2::new(),
            timer_wake_pending: false,
            pit: super::pit_accum::PitAccum::new(),
            pit_deferred: false,
            linux_msrs: LinuxMsrState::new(),
            linux_pio: LinuxPioState::new(),
            console_mode: false,
            console_escape: super::uart16550_com2::GuestEscape::new(),
            console_detach: false,
        }
    }
}

impl VmxRegion {
    fn new(kind: &'static str, revision_id: u32) -> Result<Self, VmxError> {
        let region = Self::new_zeroed(kind)?;
        unsafe {
            (region.virt as *mut u32).write_volatile(revision_id);
        }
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
            let _ = PMM.lock().free(phys, 0);
            return Err(VmxError::OutOfMemory(kind));
        }
        let virt = match phys.as_u64().checked_add(DIRECT_MAP_OFFSET) {
            Some(v) => v,
            None => {
                let _ = PMM.lock().free(phys, 0);
                return Err(VmxError::OutOfMemory(kind));
            }
        };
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
        })
    }

    /// §9.6 physical address of the VMCS region (for `vmclear`).
    pub(crate) fn phys(&self) -> PhysAddr {
        self.region.phys
    }
}

/// §2.1 VMX intercept bitmaps — one zeroed `VmxRegion` each for the
/// MSR bitmap (SDM §24.6.9) and the I/O bitmaps A/B (§24.6.4). Owned by
/// the `Vm` (`crate::vm::VmBackendState::Vmx`) so the policy survives
/// `Vcpu` create/destroy; every vCPU's VMCS points at the same pages.
///
/// The bitmap *contents* are programmed now by the R0.5 control plane
/// (`VmObject::set_msr_intercept`/`set_io_intercept` →
/// [`crate::arch::x86_64::intercept_bitmaps`]). The pointer fields
/// (`VMCS_CTRL_IO_BITMAP_A` `0x2000`, `…_B` `0x2002`,
/// `VMCS_CTRL_MSR_BITMAP` `0x2004`) and the proc-control swap off
/// `CPU_BASED_UNCOND_IO_EXITING` onto `use I/O bitmaps`/`use MSR
/// bitmaps` are written by `configure_vmcs_execution_controls` at
/// launch prep — the only point a VMCS is loaded. The provisioned-vCPU
/// `VcpuObject::run` arm is still host-gated in A3; when it lands it
/// names the `Vm`-owned pages the same way, and the shared-page model
/// means `set_*_intercept` updates reach hardware with no field
/// re-write.
#[derive(Debug)]
pub struct VmxInterceptBitmaps {
    msr: VmxRegion,
    io_a: VmxRegion,
    io_b: VmxRegion,
}

impl VmxInterceptBitmaps {
    /// Allocate the three bitmap pages, zeroed — a bit clears to
    /// "not intercepted", so the fresh maps match an empty record set.
    /// `pub(crate)` for `crate::vm::provision_vm_state`.
    pub(crate) fn new() -> Result<Self, VmxError> {
        Ok(Self {
            msr: VmxRegion::new_zeroed("vmx-msr-bitmap")?,
            io_a: VmxRegion::new_zeroed("vmx-io-bitmap-a")?,
            io_b: VmxRegion::new_zeroed("vmx-io-bitmap-b")?,
        })
    }

    /// Launch-path policy for the BSP smoke/Linux guests: intercept
    /// every port and every covered MSR — the exact coverage the legacy
    /// unconditional-I/O + always-exit-MSR mode delivered, carried now
    /// by the bitmap mechanism itself so `use I/O bitmaps` /
    /// `use MSR bitmaps` can stand in place of
    /// `CPU_BASED_UNCOND_IO_EXITING` with no observable change.
    pub(crate) fn intercept_all() -> Result<Self, VmxError> {
        let mut bitmaps = Self::new()?;
        Self::bytes_of(&mut bitmaps.msr).fill(0xff);
        Self::bytes_of(&mut bitmaps.io_a).fill(0xff);
        Self::bytes_of(&mut bitmaps.io_b).fill(0xff);
        Ok(bitmaps)
    }

    /// Physical addresses for the staged VMCS pointer writes
    /// (`VMCS_CTRL_MSR_BITMAP`, `VMCS_CTRL_IO_BITMAP_A/B`).
    pub(crate) fn msr_bitmap_phys(&self) -> PhysAddr {
        self.msr.phys
    }
    pub(crate) fn io_bitmap_a_phys(&self) -> PhysAddr {
        self.io_a.phys
    }
    pub(crate) fn io_bitmap_b_phys(&self) -> PhysAddr {
        self.io_b.phys
    }

    fn bytes_of(region: &mut VmxRegion) -> &'static mut [u8] {
        // SAFETY: `virt` is `phys + DIRECT_MAP_OFFSET` for a live
        // order-0 PMM page owned by `self`; the region outlives the
        // borrow (the bitmap set owns the page).
        unsafe {
            core::slice::from_raw_parts_mut(
                region.virt as *mut u8,
                crate::mm::address::PAGE_SIZE as usize,
            )
        }
    }

    /// Program one MSR intercept record (per-direction set/clear —
    /// see [`intercept_bitmaps::vmx_msr_program`]).
    pub(crate) fn program_msr(
        &mut self,
        msr: u32,
        read: bool,
        write: bool,
    ) -> Result<(), crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError> {
        crate::arch::x86_64::intercept_bitmaps::vmx_msr_program(
            Self::bytes_of(&mut self.msr),
            msr,
            read,
            write,
        )
    }

    /// Rebuild the I/O bitmaps so they equal the union of `records`
    /// (`(port, size)` — see [`intercept_bitmaps::vmx_io_rebuild`]).
    pub(crate) fn rebuild_io(
        &mut self,
        records: &[(u16, u8)],
    ) -> Result<(), crate::arch::x86_64::intercept_bitmaps::InterceptBitmapError> {
        crate::arch::x86_64::intercept_bitmaps::vmx_io_rebuild(
            Self::bytes_of(&mut self.io_a),
            Self::bytes_of(&mut self.io_b),
            records,
        )
    }
}

impl GuestPage {
    fn new_smoke_code() -> Result<Self, VmxError> {
        let region = VmxRegion::new_zeroed("guest-code")?;
        let code = [
            0x0f,
            0xa2, // cpuid
            0xb0,
            0x48, // mov al, 'H'
            0xe6,
            SMOKE_IO_PORT as u8, // out 0xe9, al
            0xa0,
            0x00,
            0x20, // mov al, byte ptr [0x2000]
            0xf4, // hlt
        ];
        unsafe {
            core::ptr::copy_nonoverlapping(code.as_ptr(), region.virt as *mut u8, code.len());
        }
        // Transfer ownership of the physical page to GuestPage without
        // running VmxRegion's Drop (which would free the page).
        let phys = region.phys;
        core::mem::forget(region);
        Ok(Self { phys })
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
            let _ = PMM.lock().free(pml4, 0);
            return Err(VmxError::OutOfMemory("ept-table-tracker"));
        }
        Ok(Self {
            pml4,
            table_pages,
            eptp,
            invept_ty: InveptType::choose(&caps),
            retired: false,
        })
    }

    /// Install one 4 KiB guest-physical mapping. `pub(crate)` for the
    /// R0.5 `GuestMemory::map` path (`crate::vm`).
    pub(crate) fn map_4k(&mut self, gpa: u64, hpa: PhysAddr, perms: EptPerms) -> Result<(), VmxError> {
        if (gpa & 0xfff) != 0 || !hpa.is_aligned() {
            return Err(VmxError::BadEptMapping);
        }

        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;
        let bits = perms.bits();
        if bits == 0 {
            return Err(VmxError::BadEptMapping);
        }

        let pdpt = self.ensure_table(self.pml4, pml4_i, "ept-pdpt")?;
        let pd = self.ensure_table(pdpt, pdpt_i, "ept-pd")?;
        let pt = self.ensure_table(pd, pd_i, "ept-pt")?;
        unsafe {
            table_mut(pt)[pt_i] = hpa.as_u64() | bits | EPT_MEMORY_TYPE_WB;
        }
        Ok(())
    }

    /// Remove one 4 KiB guest-physical mapping. The intermediate table
    /// pages are retained for teardown (§9.2 `table_pages`).
    pub(crate) fn unmap_4k(&mut self, gpa: u64) -> Result<(), VmxError> {
        if (gpa & 0xfff) != 0 {
            return Err(VmxError::BadEptMapping);
        }
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        unsafe {
            let pml4e = table_mut(self.pml4)[pml4_i];
            if pml4e & EPT_READ == 0 {
                return Err(VmxError::BadEptMapping);
            }
            let pdpte = table_mut(PhysAddr::new(pml4e & EPT_ADDR_MASK))[pdpt_i];
            if pdpte & EPT_READ == 0 {
                return Err(VmxError::BadEptMapping);
            }
            let pde = table_mut(PhysAddr::new(pdpte & EPT_ADDR_MASK))[pd_i];
            if pde & EPT_READ == 0 {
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
        let pml4_i = ((gpa >> 39) & 0x1ff) as usize;
        let pdpt_i = ((gpa >> 30) & 0x1ff) as usize;
        let pd_i = ((gpa >> 21) & 0x1ff) as usize;
        let pt_i = ((gpa >> 12) & 0x1ff) as usize;

        unsafe {
            let pml4e = table_mut(self.pml4)[pml4_i];
            if pml4e & EPT_READ == 0 {
                return None;
            }
            let pdpte = table_mut(PhysAddr::new(pml4e & EPT_ADDR_MASK))[pdpt_i];
            if pdpte & EPT_READ == 0 {
                return None;
            }
            let pde = table_mut(PhysAddr::new(pdpte & EPT_ADDR_MASK))[pd_i];
            if pde & EPT_READ == 0 {
                return None;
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
        unsafe {
            let parent_table = table_mut(parent);
            let entry = parent_table[index];
            if entry & (EPT_READ | EPT_WRITE | EPT_EXEC) != 0 {
                return Ok(PhysAddr::new(entry & EPT_ADDR_MASK));
            }
            let child = alloc_zeroed_page(kind)?;
            if self.table_pages.push(child).is_err() {
                let _ = PMM.lock().free(child, 0);
                return Err(VmxError::OutOfMemory("ept-table-tracker"));
            }
            parent_table[index] = child.as_u64() | EPT_READ | EPT_WRITE | EPT_EXEC;
            Ok(child)
        }
    }

    /// The EPTP value to be written at run time (§2.3).
    pub(crate) fn eptp(&self) -> u64 {
        self.eptp
    }

    /// §9.5: the INVEPT type chosen for this root at allocation.
    pub(crate) fn invept_ty(&self) -> Option<InveptType> {
        self.invept_ty
    }

    /// §9.5 ordering pin — mark the root retired (its INVEPT obligation
    /// issued) and hand back the EPTP the flush named. Called by the
    /// `GuestMemory` teardown before `Drop` frees the table pages; the
    /// marker makes the flush-before-free ordering inspectable.
    pub(crate) fn retire(&mut self) -> u64 {
        self.retired = true;
        self.eptp
    }

    /// Whether `retire()` has run (audit/debug pin).
    #[allow(dead_code)]
    pub(crate) fn is_retired(&self) -> bool {
        self.retired
    }
}

impl Drop for Ept {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        for page in self.table_pages.iter().rev() {
            let _ = pmm.free(*page, 0);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct GuestRamRegion {
    gpa_start: u64,
    hpa_start: PhysAddr,
    len: u64,
}

#[derive(Debug)]
struct GuestMemory {
    regions: Vec<GuestRamRegion, LINUX_GUEST_RAM_REGIONS>,
    total_size: u64,
}

impl GuestMemory {
    fn new_linux_128m() -> Result<Self, VmxError> {
        // LANE-09 round-2 feasibility preflight: the guest needs
        // LINUX_GUEST_RAM_REGIONS order-10 (4 MiB) contiguous chunks.
        // Order 10 is the buddy maximum, so `allocatable_count(10)` is
        // the EXACT number of chunks the pool can grant right now — a
        // `largest_free_order()` bound could only prove that >= 1 chunk
        // is servable. Refusing here keeps every chunk unallocated. The
        // count can still go stale between lock releases (a racing
        // order-0 alloc splits an order-10 block downward), so the loop
        // keeps a per-chunk feasibility check and the `Drop` rollback
        // stays as backstop.
        {
            let pmm = PMM.lock();
            let allocatable = pmm.allocatable_count(LINUX_GUEST_CHUNK_ORDER);
            if allocatable < LINUX_GUEST_RAM_REGIONS {
                crate::serial_println!(
                    "[VM][LINUX] guest RAM refused at preflight: need {} order-{} chunks, {} allocatable (fragmented pool)",
                    LINUX_GUEST_RAM_REGIONS,
                    LINUX_GUEST_CHUNK_ORDER,
                    allocatable
                );
                return Err(VmxError::OutOfMemory("linux-guest-ram-fragmented"));
            }
        }

        let mut memory = Self {
            regions: Vec::new(),
            total_size: LINUX_GUEST_RAM_SIZE,
        };

        for index in 0..LINUX_GUEST_RAM_REGIONS {
            crate::serial_println!("[SVM DEBUG] allocating chunk {}", index);
            let hpa = {
                let mut pmm = PMM.lock();
                // Per-chunk feasibility under the same hold: order 10 is
                // the buddy maximum, so `allocate(10)` succeeds iff an
                // order-10 block exists — exactly what
                // `largest_free_order()` reports. Checking first turns a
                // mid-sequence stall into the distinct 'fragmented'
                // diagnosis while the pool can provably no longer serve;
                // `GuestMemory::drop` frees the chunks already granted.
                match pmm.largest_free_order() {
                    Some(largest) if largest >= LINUX_GUEST_CHUNK_ORDER => {}
                    largest => {
                        crate::serial_println!(
                            "[VM][LINUX] chunk {} refused: largest-free-order={:?} free-frames={}",
                            index,
                            largest,
                            pmm.free_frames()
                        );
                        return Err(VmxError::OutOfMemory("linux-guest-ram-fragmented"));
                    }
                }
                pmm.allocate(LINUX_GUEST_CHUNK_ORDER)
                    .ok_or(VmxError::OutOfMemory("linux-guest-ram"))?
            };
            crate::serial_println!("[SVM DEBUG] chunk {} hpa = {:#x}", index, hpa.as_u64());
            let virt = hpa
                .as_u64()
                .checked_add(DIRECT_MAP_OFFSET)
                .ok_or(VmxError::OutOfMemory("linux-guest-ram"))?;
            unsafe {
                core::ptr::write_bytes(
                    virt as *mut u8,
                    0,
                    LINUX_GUEST_CHUNK_SIZE as usize,
                );
            }

            let region = GuestRamRegion {
                gpa_start: (index as u64) * LINUX_GUEST_CHUNK_SIZE,
                hpa_start: hpa,
                len: LINUX_GUEST_CHUNK_SIZE,
            };
            if memory.regions.push(region).is_err() {
                let _ = PMM.lock().free(hpa, LINUX_GUEST_CHUNK_ORDER);
                return Err(VmxError::OutOfMemory("linux-guest-region-tracker"));
            }
        }

        Ok(memory)
    }

    fn contains_range(&self, gpa: u64, len: usize) -> bool {
        let Some(end) = gpa.checked_add(len as u64) else {
            return false;
        };
        end <= self.total_size
    }

    fn load_at_gpa(&self, gpa: u64, bytes: &[u8]) -> Result<(), VmxError> {
        if !self.contains_range(gpa, bytes.len()) {
            return Err(VmxError::GuestMemoryOutOfRange);
        }

        let mut copied = 0;
        while copied < bytes.len() {
            let cursor = gpa + copied as u64;
            let dst = self
                .direct_ptr_for_gpa(cursor)
                .ok_or(VmxError::GuestMemoryOutOfRange)?;
            let page_remaining = PAGE_SIZE as usize - ((cursor as usize) & 0xfff);
            let chunk = min(page_remaining, bytes.len() - copied);
            unsafe {
                core::ptr::copy_nonoverlapping(bytes[copied..].as_ptr(), dst, chunk);
            }
            copied += chunk;
        }
        Ok(())
    }

    fn map_all_ept(&self, ept: &mut Ept, perms: EptPerms) -> Result<(), VmxError> {
        for region in self.regions.iter() {
            ept.map_range_4k(region.gpa_start, region.hpa_start, region.len, perms)?;
        }
        Ok(())
    }

    fn direct_ptr_for_gpa(&self, gpa: u64) -> Option<*mut u8> {
        for region in self.regions.iter() {
            let end = region.gpa_start.checked_add(region.len)?;
            if gpa >= region.gpa_start && gpa < end {
                let offset = gpa - region.gpa_start;
                let virt = region
                    .hpa_start
                    .as_u64()
                    .checked_add(offset)?
                    .checked_add(DIRECT_MAP_OFFSET)?;
                return Some(virt as *mut u8);
            }
        }
        None
    }
}

impl Drop for GuestMemory {
    fn drop(&mut self) {
        let mut pmm = PMM.lock();
        for region in self.regions.iter() {
            let _ = pmm.free(region.hpa_start, LINUX_GUEST_CHUNK_ORDER);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LinuxPayloadSource {
    Mock,
    Embedded,
}

#[derive(Debug, Clone, Copy)]
struct LinuxPayload {
    source: LinuxPayloadSource,
    bz_image: &'static [u8],
    initramfs: Option<&'static [u8]>,
}

#[cfg(feature = "linux-guest-embedded-payload")]
mod embedded_linux_payload {
    include!(concat!(env!("OUT_DIR"), "/linux_guest_payload.rs"));
}

impl LinuxPayload {
    fn real() -> Option<Self> {
        #[cfg(feature = "linux-guest-embedded-payload")]
        {
            Some(Self::embedded(
                embedded_linux_payload::BZ_IMAGE,
                Some(embedded_linux_payload::INITRAMFS),
            ))
        }
        #[cfg(not(feature = "linux-guest-embedded-payload"))]
        {
            None
        }
    }

    fn mock() -> Self {
        Self {
            source: LinuxPayloadSource::Mock,
            bz_image: &MOCK_BZIMAGE,
            initramfs: None,
        }
    }

    #[allow(dead_code)]
    fn embedded(bz_image: &'static [u8], initramfs: Option<&'static [u8]>) -> Self {
        Self {
            source: LinuxPayloadSource::Embedded,
            bz_image,
            initramfs,
        }
    }
}

pub fn linux_guest_payload_present() -> bool {
    LinuxPayload::real().is_some()
}

#[derive(Debug, Clone, Copy)]
struct BzImageHeader {
    setup_sects: usize,
    protocol_version: u16,
    loadflags: u8,
    code32_start: u32,
    protected_mode_offset: usize,
    protected_mode_size: usize,
}

impl BzImageHeader {
    fn parse(image: &[u8]) -> Result<Self, VmxError> {
        if image.len() < BZ_MIN_HEADER_SIZE {
            return Err(VmxError::InvalidBzImage("header too small"));
        }
        if read_u16(image, BZ_BOOT_FLAG_OFF) != 0xaa55 {
            return Err(VmxError::InvalidBzImage("missing boot flag"));
        }
        if &image[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4] != b"HdrS" {
            return Err(VmxError::InvalidBzImage("missing setup header magic"));
        }

        let protocol_version = read_u16(image, BZ_VERSION_OFF);
        if protocol_version < 0x0200 {
            return Err(VmxError::InvalidBzImage("unsupported boot protocol"));
        }

        let setup_sects = match image[BZ_SETUP_SECTS_OFF] as usize {
            0 => BZ_DEFAULT_SETUP_SECTS,
            value => value,
        };
        let protected_mode_offset = (setup_sects + 1) * 512;
        if protected_mode_offset >= image.len() {
            return Err(VmxError::InvalidBzImage("missing protected-mode payload"));
        }

        let code32_start = read_u32(image, BZ_CODE32_START_OFF);
        if code32_start == 0 {
            return Err(VmxError::InvalidBzImage("code32_start is zero"));
        }

        Ok(Self {
            setup_sects,
            protocol_version,
            loadflags: image[BZ_LOADFLAGS_OFF],
            code32_start,
            protected_mode_offset,
            protected_mode_size: image.len() - protected_mode_offset,
        })
    }
}

fn write_linux_boot_params(
    memory: &GuestMemory,
    image: &[u8],
    _header: &BzImageHeader,
    layout: &LinuxGuestLayout,
) -> Result<(), VmxError> {
    let mut page = [0u8; PAGE_SIZE as usize];
    let setup_end = min(BZ_SETUP_HEADER_END, image.len());
    if setup_end > BZ_SETUP_SECTS_OFF {
        let len = setup_end - BZ_SETUP_SECTS_OFF;
        page[BZ_SETUP_SECTS_OFF..BZ_SETUP_SECTS_OFF + len]
            .copy_from_slice(&image[BZ_SETUP_SECTS_OFF..setup_end]);
    }

    page[BZ_BOOT_FLAG_OFF] = 0x55;
    page[BZ_BOOT_FLAG_OFF + 1] = 0xaa;
    page[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4].copy_from_slice(b"HdrS");
    page[BZ_TYPE_OF_LOADER_OFF] = 0xff;
    page[BZ_LOADFLAGS_OFF] |= 0x80;
    write_u32(&mut page, BZ_CODE32_START_OFF, layout.code32_entry as u32);
    write_u16(&mut page, BZ_HEAP_END_PTR_OFF, 0xe000);
    write_u32(&mut page, BZ_CMD_LINE_PTR_OFF, layout.cmdline_gpa as u32);
    if let Some(initramfs_gpa) = layout.initramfs_gpa {
        write_u32(&mut page, BZ_RAMDISK_IMAGE_OFF, initramfs_gpa as u32);
        write_u32(&mut page, BZ_RAMDISK_SIZE_OFF, layout.initramfs_size as u32);
    }

    let e820 = [
        (0x0000_0000u64, LINUX_BOOT_PARAMS_GPA, E820_TYPE_RAM),
        (
            LINUX_BOOT_PARAMS_GPA,
            0x0010_0000u64 - LINUX_BOOT_PARAMS_GPA,
            E820_TYPE_RESERVED,
        ),
        (
            0x0010_0000u64,
            LINUX_GUEST_RAM_SIZE - 0x0010_0000u64,
            E820_TYPE_RAM,
        ),
    ];
    page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;
    for (index, (addr, len, kind)) in e820.iter().enumerate() {
        let off = BOOT_PARAMS_E820_TABLE_OFF + index * BOOT_PARAMS_E820_ENTRY_SIZE;
        write_u64(&mut page, off, *addr);
        write_u64(&mut page, off + 8, *len);
        write_u32(&mut page, off + 16, *kind);
    }

    memory.load_at_gpa(LINUX_BOOT_PARAMS_GPA, &page)?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct LinuxPayloadRange {
    label: &'static str,
    start: u64,
    len: usize,
}

impl LinuxPayloadRange {
    const fn new(label: &'static str, start: u64, len: usize) -> Self {
        Self { label, start, len }
    }

    fn end(self) -> Result<u64, VmxError> {
        self.start
            .checked_add(self.len as u64)
            .ok_or(VmxError::InvalidLinuxPayload(self.label))
    }
}

fn validate_linux_payload(payload: LinuxPayload) -> Result<(), VmxError> {
    if payload.bz_image.is_empty() {
        return Err(VmxError::InvalidLinuxPayload("bzImage is empty"));
    }
    match payload.source {
        LinuxPayloadSource::Embedded => match payload.initramfs {
            Some(initramfs) => validate_linux_initramfs(initramfs)?,
            None => return Err(VmxError::InvalidLinuxPayload("initramfs missing")),
        },
        LinuxPayloadSource::Mock => {}
    }
    Ok(())
}

fn validate_linux_initramfs(initramfs: &[u8]) -> Result<(), VmxError> {
    if initramfs.is_empty() {
        return Err(VmxError::InvalidLinuxPayload("initramfs is empty"));
    }
    if !initramfs.starts_with(INITRAMFS_NEWC_MAGIC) {
        return Err(VmxError::InvalidLinuxPayload("initramfs is not newc"));
    }
    if !slice_contains(initramfs, INITRAMFS_TRAILER) {
        return Err(VmxError::InvalidLinuxPayload(
            "initramfs missing TRAILER!!!",
        ));
    }
    Ok(())
}

fn slice_contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.len() < needle.len() {
        return false;
    }
    let last = haystack.len() - needle.len();
    let mut index = 0;
    while index <= last {
        if &haystack[index..index + needle.len()] == needle {
            return true;
        }
        index += 1;
    }
    false
}

fn validate_linux_cmdline() -> Result<(), VmxError> {
    if LINUX_CMDLINE.is_empty() {
        return Err(VmxError::InvalidLinuxPayload("cmdline is empty"));
    }
    if LINUX_CMDLINE[LINUX_CMDLINE.len() - 1] != 0 {
        return Err(VmxError::InvalidLinuxPayload(
            "cmdline is not NUL terminated",
        ));
    }
    if LINUX_CMDLINE.len() > PAGE_SIZE as usize {
        return Err(VmxError::InvalidLinuxPayload("cmdline exceeds one page"));
    }
    if core::str::from_utf8(&LINUX_CMDLINE[..LINUX_CMDLINE.len() - 1]).is_err() {
        return Err(VmxError::InvalidLinuxPayload("cmdline is not UTF-8"));
    }
    Ok(())
}

fn validate_guest_range(memory: &GuestMemory, range: LinuxPayloadRange) -> Result<(), VmxError> {
    if range.len == 0 {
        return Err(VmxError::InvalidLinuxPayload(range.label));
    }
    range.end()?;
    if !memory.contains_range(range.start, range.len) {
        return Err(VmxError::GuestMemoryOutOfRange);
    }
    Ok(())
}

fn validate_no_overlap(a: LinuxPayloadRange, b: LinuxPayloadRange) -> Result<(), VmxError> {
    let a_end = a.end()?;
    let b_end = b.end()?;
    if a.start < b_end && b.start < a_end {
        return Err(VmxError::InvalidLinuxPayload(
            "guest payload ranges overlap",
        ));
    }
    Ok(())
}

fn validate_linux_layout(
    memory: &GuestMemory,
    protected_payload_len: usize,
    initramfs: Option<&[u8]>,
) -> Result<(), VmxError> {
    validate_linux_cmdline()?;
    if protected_payload_len == 0 {
        return Err(VmxError::InvalidLinuxPayload("protected payload is empty"));
    }
    if LINUX_KERNEL_GPA > u32::MAX as u64 {
        return Err(VmxError::InvalidLinuxPayload(
            "kernel GPA exceeds boot protocol",
        ));
    }
    if LINUX_CMDLINE_GPA > u32::MAX as u64 {
        return Err(VmxError::InvalidLinuxPayload(
            "cmdline GPA exceeds boot protocol",
        ));
    }
    if LINUX_INITRAMFS_GPA > u32::MAX as u64 {
        return Err(VmxError::InvalidLinuxPayload(
            "initramfs GPA exceeds boot protocol",
        ));
    }

    let stack_base = LINUX_STACK_TOP_GPA
        .checked_sub(PAGE_SIZE)
        .ok_or(VmxError::InvalidLinuxPayload("stack GPA underflow"))?;
    let fixed = [
        LinuxPayloadRange::new("boot params", LINUX_BOOT_PARAMS_GPA, PAGE_SIZE as usize),
        LinuxPayloadRange::new("cmdline", LINUX_CMDLINE_GPA, LINUX_CMDLINE.len()),
        LinuxPayloadRange::new("kernel", LINUX_KERNEL_GPA, protected_payload_len),
        LinuxPayloadRange::new("stack", stack_base, PAGE_SIZE as usize),
    ];

    for range in fixed {
        validate_guest_range(memory, range)?;
    }
    for i in 0..fixed.len() {
        for j in (i + 1)..fixed.len() {
            validate_no_overlap(fixed[i], fixed[j])?;
        }
    }

    if let Some(initramfs) = initramfs {
        let initramfs_range =
            LinuxPayloadRange::new("initramfs", LINUX_INITRAMFS_GPA, initramfs.len());
        validate_guest_range(memory, initramfs_range)?;
        for range in fixed {
            validate_no_overlap(range, initramfs_range)?;
        }
    }

    Ok(())
}

fn linux_cmdline_text() -> &'static str {
    core::str::from_utf8(&LINUX_CMDLINE[..LINUX_CMDLINE.len() - 1]).unwrap_or("<invalid cmdline>")
}

#[derive(Debug, Clone, Copy)]
pub struct LinuxGuestLayout {
    pub ram_bytes: u64,
    pub boot_params_gpa: u64,
    pub cmdline_gpa: u64,
    pub cmdline_len: u64,
    pub kernel_gpa: u64,
    pub kernel_size: u64,
    pub initramfs_gpa: Option<u64>,
    pub initramfs_size: u64,
    pub code32_entry: u64,
    pub stack_top_gpa: u64,
    pub validated_eptp: u64,
    pub payload_source: LinuxPayloadSource,
}

#[derive(Debug)]
pub struct PreparedLinuxGuest {
    layout: LinuxGuestLayout,
    memory: GuestMemory,
    ept: Ept,
}

impl PreparedLinuxGuest {
    pub fn layout(&self) -> LinuxGuestLayout {
        self.layout
    }

    #[cfg(feature = "hypervisor-linux-smoke")]
    pub fn map_all_svm_npt(
        &self,
        npt: &mut crate::arch::x86_64::svm::Npt,
    ) -> Result<(), crate::arch::x86_64::svm::NptError> {
        for region in self.memory.regions.iter() {
            npt.map_range_4k(
                region.gpa_start,
                region.hpa_start,
                region.len,
                crate::arch::x86_64::svm::NptPerms::rwx(),
            )?;
        }
        Ok(())
    }
}

pub fn prepare_linux_guest() -> Result<PreparedLinuxGuest, VmxError> {
    let caps = match init_bsp_probe() {
        Ok(caps) => caps,
        Err(VmxError::UnsupportedCpu) => {
            crate::serial_println!(
                "[HYP-LINUX] VMX unavailable; using prepare-only EPT layout validation"
            );
            VmxCapabilities {
                vmx: false,
                revision_id: 0,
                true_controls: false,
                ept: true,
                unrestricted_guest: false,
                ept_4_level: true,
                ept_write_back: true,
                ept_ad_bits: false,
                invept: false,
                invept_single: false,
                invept_all: false,
            }
        }
        Err(err) => return Err(err),
    };
    build_prepared_linux_guest(caps, LinuxPayload::mock())
}

#[cfg(feature = "hypervisor-linux-smoke")]
pub fn prepare_real_linux_guest_for_backend() -> Result<PreparedLinuxGuest, VmxError> {
    let caps = VmxCapabilities {
        vmx: false,
        revision_id: 0,
        true_controls: false,
        ept: true,
        unrestricted_guest: false,
        ept_4_level: true,
        ept_write_back: true,
        ept_ad_bits: false,
        invept: false,
        invept_single: false,
        invept_all: false,
    };
    let payload = LinuxPayload::real().ok_or(VmxError::InvalidLinuxPayload("payload missing"))?;
    build_prepared_linux_guest(caps, payload)
}

fn build_prepared_linux_guest(
    caps: VmxCapabilities,
    payload: LinuxPayload,
) -> Result<PreparedLinuxGuest, VmxError> {
    crate::serial_println!("[SVM DEBUG] build_prepared_linux_guest entry");
    crate::serial_println!(
        "[SIZE] GuestMemory: {}",
        core::mem::size_of::<GuestMemory>()
    );
    crate::serial_println!("[SIZE] Ept: {}", core::mem::size_of::<Ept>());
    crate::serial_println!(
        "[SIZE] PreparedLinuxGuest: {}",
        core::mem::size_of::<PreparedLinuxGuest>()
    );

    let memory = GuestMemory::new_linux_128m()?;
    crate::serial_println!("[SVM DEBUG] GuestMemory::new_linux_128m done");
    let mut ept = Ept::new(caps)?;
    crate::serial_println!("[SVM DEBUG] Ept::new done");
    memory.map_all_ept(&mut ept, EptPerms::rwx())?;
    crate::serial_println!("[SVM DEBUG] memory.map_all_ept done");
    if ept.translate(0).is_none()
        || ept.translate(LINUX_GUEST_RAM_SIZE - PAGE_SIZE).is_none()
        || ept.translate(LINUX_GUEST_RAM_SIZE).is_some()
    {
        return Err(VmxError::EptWalkFailed);
    }

    validate_linux_payload(payload)?;
    let header = BzImageHeader::parse(payload.bz_image)?;
    let protected_payload = &payload.bz_image[header.protected_mode_offset..];
    validate_linux_layout(&memory, protected_payload.len(), payload.initramfs)?;

    let code32_entry = LINUX_KERNEL_GPA;
    memory.load_at_gpa(LINUX_KERNEL_GPA, protected_payload)?;
    memory.load_at_gpa(LINUX_CMDLINE_GPA, LINUX_CMDLINE)?;

    let (initramfs_gpa, initramfs_size) = if let Some(initramfs) = payload.initramfs {
        memory.load_at_gpa(LINUX_INITRAMFS_GPA, initramfs)?;
        (Some(LINUX_INITRAMFS_GPA), initramfs.len() as u64)
    } else {
        (None, 0)
    };

    let layout = LinuxGuestLayout {
        ram_bytes: LINUX_GUEST_RAM_SIZE,
        boot_params_gpa: LINUX_BOOT_PARAMS_GPA,
        cmdline_gpa: LINUX_CMDLINE_GPA,
        cmdline_len: LINUX_CMDLINE.len() as u64,
        kernel_gpa: LINUX_KERNEL_GPA,
        kernel_size: protected_payload.len() as u64,
        initramfs_gpa,
        initramfs_size,
        code32_entry,
        stack_top_gpa: LINUX_STACK_TOP_GPA,
        validated_eptp: ept.eptp(),
        payload_source: payload.source,
    };
    write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;

    crate::serial_println!(
        "[HYP-LINUX] prepared guest RAM: {} MiB, regions={}, chunk={} MiB",
        LINUX_GUEST_RAM_MIB,
        memory.regions.len(),
        LINUX_GUEST_CHUNK_MIB
    );
    crate::serial_println!(
        "[HYP-LINUX] EPT validated: GPA [0,{:#x}) mapped, GPA {:#x} denied, EPTP={:#x}",
        LINUX_GUEST_RAM_SIZE,
        LINUX_GUEST_RAM_SIZE,
        layout.validated_eptp
    );
    crate::serial_println!(
        "[HYP-LINUX] bzImage source={:?} protocol={:#x} setup_sects={} loadflags={:#x} protected_size={} entry={:#x}",
        layout.payload_source,
        header.protocol_version,
        header.setup_sects,
        header.loadflags,
        header.protected_mode_size,
        layout.code32_entry
    );
    crate::serial_println!(
        "[HYP-LINUX] payload validated before VM-entry: cmdline=\"{}\"",
        linux_cmdline_text()
    );
    crate::serial_println!(
        "[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{} kernel={:#x}+{} initramfs={:?}+{}",
        layout.boot_params_gpa,
        layout.cmdline_gpa,
        layout.cmdline_len,
        layout.kernel_gpa,
        layout.kernel_size,
        layout.initramfs_gpa,
        layout.initramfs_size
    );

    Ok(PreparedLinuxGuest {
        layout,
        memory,
        ept,
    })
}

fn reset_linux_progress() {
    LINUX_UART_SEEN.store(false, Ordering::Release);
    LINUX_HLT_SEEN.store(false, Ordering::Release);
    LINUX_VMEXIT_COUNT.store(0, Ordering::Release);
    LINUX_CPUID_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_IO_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_MSR_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_EPT_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_HLT_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_UNKNOWN_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_UART_BYTE_COUNT.store(0, Ordering::Release);
    LINUX_UART_LINE_COUNT.store(0, Ordering::Release);
    LINUX_VERSION_SEEN.store(false, Ordering::Release);
    LINUX_INIT_REACHED.store(false, Ordering::Release);
    LINUX_USERSPACE_SEEN.store(false, Ordering::Release);
    LINUX_INIT_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_USERSPACE_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_PAYLOAD_DONE_SEEN.store(false, Ordering::Release);
    LINUX_PAYLOAD_DONE_EXIT_COUNT.store(0, Ordering::Release);
    LINUX_GUEST_PANIC_SEEN.store(false, Ordering::Release);
    LINUX_FIRST_UNSUPPORTED_PORT.store(LINUX_FIRST_UNSUPPORTED_NONE, Ordering::Release);
    LINUX_FIRST_UNSUPPORTED_MSR.store(LINUX_FIRST_UNSUPPORTED_NONE, Ordering::Release);
    LINUX_FIRST_UNKNOWN_EXIT.store(LINUX_FIRST_UNSUPPORTED_NONE, Ordering::Release);
    LINUX_FAILURE_REASON.store(0, Ordering::Release);
    LINUX_LAST_EXIT_REASON.store(0, Ordering::Release);
    LINUX_SESSION_ARMED.store(false, Ordering::Release);
    LINUX_SESSION_IDLE_DEADLINE.store(0, Ordering::Release);
    LINUX_SESSION_MAX_EXIT.store(0, Ordering::Release);
}

fn linux_report(
    payload_present: bool,
    vm_entry_attempted: bool,
    vm_entry_failed: bool,
    entry_failure_reason: u64,
) -> LinuxGuestSmokeReport {
    let failure_reason = if entry_failure_reason != 0 {
        entry_failure_reason
    } else {
        LINUX_FAILURE_REASON.load(Ordering::Acquire)
    };
    LinuxGuestSmokeReport {
        result: linux_result(payload_present, vm_entry_failed, failure_reason),
        payload_present,
        vm_entry_attempted,
        vm_entry_failed,
        uart_output_seen: LINUX_UART_SEEN.load(Ordering::Acquire),
        linux_version_seen: LINUX_VERSION_SEEN.load(Ordering::Acquire),
        init_reached: LINUX_INIT_REACHED.load(Ordering::Acquire),
        userspace_seen: LINUX_USERSPACE_SEEN.load(Ordering::Acquire),
        payload_done_seen: LINUX_PAYLOAD_DONE_SEEN.load(Ordering::Acquire),
        guest_panic_seen: LINUX_GUEST_PANIC_SEEN.load(Ordering::Acquire),
        hlt_seen: LINUX_HLT_SEEN.load(Ordering::Acquire),
        exit_count: LINUX_VMEXIT_COUNT.load(Ordering::Acquire),
        cpuid_exits: LINUX_CPUID_EXIT_COUNT.load(Ordering::Acquire),
        io_exits: LINUX_IO_EXIT_COUNT.load(Ordering::Acquire),
        msr_exits: LINUX_MSR_EXIT_COUNT.load(Ordering::Acquire),
        ept_violations: LINUX_EPT_EXIT_COUNT.load(Ordering::Acquire),
        hlt_exits: LINUX_HLT_EXIT_COUNT.load(Ordering::Acquire),
        unknown_exits: LINUX_UNKNOWN_EXIT_COUNT.load(Ordering::Acquire),
        uart_bytes: LINUX_UART_BYTE_COUNT.load(Ordering::Acquire),
        uart_lines: LINUX_UART_LINE_COUNT.load(Ordering::Acquire),
        failure_reason,
        last_exit_reason: LINUX_LAST_EXIT_REASON.load(Ordering::Acquire),
        first_unsupported_port: decode_first_marker(
            LINUX_FIRST_UNSUPPORTED_PORT.load(Ordering::Acquire),
        ),
        first_unsupported_msr: decode_first_marker(
            LINUX_FIRST_UNSUPPORTED_MSR.load(Ordering::Acquire),
        ),
        first_unknown_exit: decode_first_marker(LINUX_FIRST_UNKNOWN_EXIT.load(Ordering::Acquire)),
    }
}

fn linux_result(
    payload_present: bool,
    vm_entry_failed: bool,
    failure_reason: u64,
) -> LinuxGuestResult {
    if !payload_present {
        return LinuxGuestResult::PayloadMissing;
    }
    if vm_entry_failed {
        return LinuxGuestResult::VmEntryFailure;
    }
    if LINUX_USERSPACE_SEEN.load(Ordering::Acquire) {
        return LinuxGuestResult::UserspaceReached;
    }
    if LINUX_INIT_REACHED.load(Ordering::Acquire) {
        return LinuxGuestResult::InitReached;
    }
    if LINUX_GUEST_PANIC_SEEN.load(Ordering::Acquire) {
        return LinuxGuestResult::GuestPanic;
    }
    match failure_reason {
        LINUX_FAIL_EXIT_LIMIT => LinuxGuestResult::ExitLimitReached,
        LINUX_FAIL_BAD_EPT => LinuxGuestResult::EptViolation,
        LINUX_FAIL_MSR => LinuxGuestResult::UnsupportedMsr,
        LINUX_FAIL_BAD_IO => LinuxGuestResult::UnsupportedPort,
        LINUX_FAIL_UNKNOWN_EXIT => LinuxGuestResult::UnknownExit,
        _ if LINUX_HLT_SEEN.load(Ordering::Acquire) => LinuxGuestResult::Halted,
        _ if LINUX_VERSION_SEEN.load(Ordering::Acquire) => LinuxGuestResult::LinuxVersionSeen,
        _ if LINUX_UART_SEEN.load(Ordering::Acquire) => LinuxGuestResult::FirstUartByte,
        _ => LinuxGuestResult::Stopped,
    }
}

fn decode_first_marker(value: u64) -> u64 {
    if value == LINUX_FIRST_UNSUPPORTED_NONE {
        0
    } else {
        value - 1
    }
}

fn record_first_marker(marker: &AtomicU64, value: u64) {
    if marker.load(Ordering::Acquire) == LINUX_FIRST_UNSUPPORTED_NONE {
        if let Some(encoded) = value.checked_add(1) {
            marker.store(encoded, Ordering::Release);
        }
    }
}

fn record_linux_exit_kind(reason: u64) {
    match reason {
        EXIT_REASON_CPUID => {
            LINUX_CPUID_EXIT_COUNT.fetch_add(1, Ordering::AcqRel);
        }
        EXIT_REASON_IO_INSTRUCTION => {
            LINUX_IO_EXIT_COUNT.fetch_add(1, Ordering::AcqRel);
        }
        EXIT_REASON_RDMSR | EXIT_REASON_WRMSR => {
            LINUX_MSR_EXIT_COUNT.fetch_add(1, Ordering::AcqRel);
        }
        EXIT_REASON_EPT_VIOLATION => {
            LINUX_EPT_EXIT_COUNT.fetch_add(1, Ordering::AcqRel);
        }
        EXIT_REASON_HLT => {
            LINUX_HLT_EXIT_COUNT.fetch_add(1, Ordering::AcqRel);
        }
        _ => {
            LINUX_UNKNOWN_EXIT_COUNT.fetch_add(1, Ordering::AcqRel);
            record_first_marker(&LINUX_FIRST_UNKNOWN_EXIT, reason);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CpuidResult {
    eax: u32,
    ebx: u32,
    ecx: u32,
    edx: u32,
}

fn emulate_linux_cpuid(leaf: u32, subleaf: u32, tsc_hz: u64) -> CpuidResult {
    match leaf {
        0x0000_0000 => {
            let vendor = b"VeridianVM  ";
            CpuidResult {
                eax: 0x0000_0016,
                ebx: u32::from_le_bytes([vendor[0], vendor[1], vendor[2], vendor[3]]),
                edx: u32::from_le_bytes([vendor[4], vendor[5], vendor[6], vendor[7]]),
                ecx: u32::from_le_bytes([vendor[8], vendor[9], vendor[10], vendor[11]]),
            }
        }
        0x0000_0001 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let edx_allowed = (1 << 0)  // FPU
                | (1 << 3)  // PSE
                | (1 << 4)  // TSC
                | (1 << 5)  // MSR
                | (1 << 6)  // PAE
                | (1 << 8)  // CX8
                | (1 << 13) // PGE
                | (1 << 15) // CMOV
                | (1 << 16) // PAT
                | (1 << 19) // CLFSH
                | (1 << 23) // MMX
                | (1 << 24) // FXSR
                | (1 << 25) // SSE
                | (1 << 26); // SSE2
            let ecx_allowed = (1 << 0)  // SSE3
                | (1 << 13); // CMPXCHG16B
            CpuidResult {
                eax: host.eax,
                ebx: 0,
                ecx: (host.ecx & ecx_allowed) | (1 << 31),
                edx: host.edx & edx_allowed,
            }
        }
        0x0000_0007 => CpuidResult {
            eax: 0,
            ebx: 0,
            ecx: 0,
            edx: 0,
        },
        0x0000_0015 => {
            // TSC and Core Crystal Clock Information — same contract as
            // the SVM backend: report the calibrated host TSC rate so
            // guest fast-calibration agrees with real RDTSC progress.
            // Fall back to the historical fake 1GHz only while the
            // accumulator is uncalibrated.
            if tsc_hz == 0 {
                CpuidResult {
                    eax: 1,
                    ebx: 1,
                    ecx: 1_000_000_000,
                    edx: 0,
                }
            } else if tsc_hz <= u32::MAX as u64 {
                CpuidResult {
                    eax: 1,
                    ebx: 1,
                    ecx: tsc_hz as u32,
                    edx: 0,
                }
            } else {
                CpuidResult {
                    eax: 1,
                    ebx: 1000,
                    ecx: (tsc_hz / 1000) as u32,
                    edx: 0,
                }
            }
        }
        0x0000_0016 => {
            let mhz = if tsc_hz == 0 {
                0
            } else {
                (tsc_hz / 1_000_000) as u32
            };
            CpuidResult {
                eax: mhz,
                ebx: mhz,
                ecx: 0,
                edx: 0,
            }
        }
        0x8000_0000 => CpuidResult {
            eax: 0x8000_0004,
            ebx: 0,
            ecx: 0,
            edx: 0,
        },
        0x8000_0001 => {
            let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
            let edx_allowed = (1 << 11) | (1 << 20) | (1 << 29);
            CpuidResult {
                eax: 0,
                ebx: 0,
                ecx: host.ecx & 1,
                edx: (host.edx & edx_allowed) | (1 << 29),
            }
        }
        0x8000_0002 => cpuid_brand_chunk(b"VeridianOS Linux"),
        0x8000_0003 => cpuid_brand_chunk(b" Guest CPU      "),
        0x8000_0004 => cpuid_brand_chunk(b"                "),
        _ => CpuidResult {
            eax: 0,
            ebx: 0,
            ecx: 0,
            edx: 0,
        },
    }
}

fn cpuid_brand_chunk(bytes: &[u8; 16]) -> CpuidResult {
    CpuidResult {
        eax: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        ebx: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        ecx: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        edx: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
    }
}

fn handle_linux_msr_exit(frame: &mut VmExitFrame, ctx: &VmExitContext) -> VmExitAction {
    let msr = frame.rcx as u32;
    let is_write = ctx.basic_reason == EXIT_REASON_WRMSR;
    if ctx.instruction_len == 0 {
        crate::serial_println!(
            "[VM][LINUX] bad MSR exit len=0 msr={:#x} rip={:#x}",
            msr,
            ctx.guest_rip
        );
        LINUX_FAILURE_REASON.store(LINUX_FAIL_MSR, Ordering::Release);
        record_first_marker(&LINUX_FIRST_UNSUPPORTED_MSR, msr as u64);
        return VmExitAction::Stop;
    }

    let ok = if is_write {
        let value = ((frame.rdx & 0xffff_ffff) << 32) | (frame.rax & 0xffff_ffff);
        let emulated = write_linux_msr(msr, value);
        if LINUX_GUEST_DEBUG {
            crate::serial_println!(
                "[VM][LINUX][DBG] WRMSR msr={:#x} value={:#x} emulated={} rip={:#x}",
                msr,
                value,
                emulated,
                ctx.guest_rip
            );
        }
        emulated
    } else {
        match read_linux_msr(msr) {
            Some(value) => {
                frame.rax = (frame.rax & !0xffff_ffff) | (value & 0xffff_ffff);
                frame.rdx = (frame.rdx & !0xffff_ffff) | ((value >> 32) & 0xffff_ffff);
                if LINUX_GUEST_DEBUG {
                    crate::serial_println!(
                        "[VM][LINUX][DBG] RDMSR msr={:#x} value={:#x} rip={:#x}",
                        msr,
                        value,
                        ctx.guest_rip
                    );
                }
                true
            }
            None => false,
        }
    };

    if !ok {
        crate::serial_println!(
            "[VM][LINUX] unsupported {}MSR msr={:#x} rip={:#x}",
            if is_write { "WR" } else { "RD" },
            msr,
            ctx.guest_rip
        );
        LINUX_FAILURE_REASON.store(LINUX_FAIL_MSR, Ordering::Release);
        record_first_marker(&LINUX_FIRST_UNSUPPORTED_MSR, msr as u64);
        return VmExitAction::Stop;
    }

    if advance_guest_rip_by(ctx.guest_rip, ctx.instruction_len).is_err() {
        record_exit_advance_failure(GuestKind::Linux);
        return VmExitAction::Stop;
    }
    VmExitAction::Resume
}

fn read_linux_msr(msr: u32) -> Option<u64> {
    if is_mtrr_msr(msr) {
        return Some(0);
    }
    let state = BSP_HOST.lock();
    match msr {
        IA32_EFER => Some(state.linux_msrs.efer),
        IA32_FS_BASE => Some(state.linux_msrs.fs_base),
        IA32_GS_BASE => Some(state.linux_msrs.gs_base),
        IA32_KERNEL_GS_BASE => Some(state.linux_msrs.kernel_gs_base),
        IA32_APIC_BASE => Some(state.linux_msrs.apic_base),
        IA32_PAT => Some(state.linux_msrs.pat),
        IA32_TSC => Some(unsafe { read_tsc() }),
        IA32_MISC_ENABLE => Some(state.linux_msrs.misc_enable),
        IA32_TSC_AUX => Some(state.linux_msrs.tsc_aux),
        IA32_STAR => Some(state.linux_msrs.star),
        IA32_LSTAR => Some(state.linux_msrs.lstar),
        IA32_CSTAR => Some(state.linux_msrs.cstar),
        IA32_SFMASK => Some(state.linux_msrs.sfmask),
        IA32_SYSENTER_CS => Some(state.linux_msrs.sysenter_cs),
        IA32_SYSENTER_ESP => Some(state.linux_msrs.sysenter_esp),
        IA32_SYSENTER_EIP => Some(state.linux_msrs.sysenter_eip),
        _ => None,
    }
}

fn write_linux_msr(msr: u32, value: u64) -> bool {
    if is_mtrr_msr(msr) {
        return true;
    }
    let mut state = BSP_HOST.lock();
    match msr {
        IA32_EFER => {
            let allowed = EFER_SCE | EFER_LME | EFER_NXE;
            if (value & !(allowed | EFER_LMA)) != 0 || (value & EFER_LMA) != 0 {
                return false;
            }
            state.linux_msrs.efer = value & allowed;
            unsafe { vmwrite_checked(VMCS_GUEST_EFER, state.linux_msrs.efer, "linux_msr_efer") }
                .is_ok()
        }
        IA32_FS_BASE => {
            state.linux_msrs.fs_base = value;
            unsafe { vmwrite_checked(VMCS_GUEST_FS_BASE, value, "linux_msr_fs_base") }.is_ok()
        }
        IA32_GS_BASE => {
            state.linux_msrs.gs_base = value;
            unsafe { vmwrite_checked(VMCS_GUEST_GS_BASE, value, "linux_msr_gs_base") }.is_ok()
        }
        IA32_KERNEL_GS_BASE => {
            state.linux_msrs.kernel_gs_base = value;
            true
        }
        IA32_APIC_BASE => {
            if (value & (1 << 11)) != 0 {
                return false;
            }
            state.linux_msrs.apic_base = value;
            true
        }
        IA32_PAT => {
            state.linux_msrs.pat = value;
            unsafe { vmwrite_checked(VMCS_GUEST_PAT, value, "linux_msr_pat") }.is_ok()
        }
        IA32_TSC => true,
        IA32_MISC_ENABLE => {
            state.linux_msrs.misc_enable = value;
            true
        }
        IA32_TSC_AUX => {
            state.linux_msrs.tsc_aux = value;
            true
        }
        IA32_STAR => {
            state.linux_msrs.star = value;
            true
        }
        IA32_LSTAR => {
            state.linux_msrs.lstar = value;
            true
        }
        IA32_CSTAR => {
            state.linux_msrs.cstar = value;
            true
        }
        IA32_SFMASK => {
            state.linux_msrs.sfmask = value;
            true
        }
        IA32_SYSENTER_CS => {
            state.linux_msrs.sysenter_cs = value;
            true
        }
        IA32_SYSENTER_ESP => {
            state.linux_msrs.sysenter_esp = value;
            true
        }
        IA32_SYSENTER_EIP => {
            state.linux_msrs.sysenter_eip = value;
            true
        }
        _ => false,
    }
}

fn is_mtrr_msr(msr: u32) -> bool {
    msr == IA32_MTRR_CAP
        || msr == IA32_MTRR_DEF_TYPE
        || (0x0000_0200..=0x0000_020f).contains(&msr)
        || (0x0000_0250..=0x0000_026f).contains(&msr)
}

fn emulate_linux_pio(io: &PortIoExit, frame: &mut VmExitFrame) -> bool {
    let mut state = BSP_HOST.lock();
    match io.port {
        PIC1_CMD | PIC2_CMD if io.size == 1 => {
            if io.is_input {
                io.write_rax(&mut frame.rax, 0);
            } else if io.port == PIC1_CMD && (io.value_from_rax(frame.rax) as u8) & 0x20 != 0 {
                // OCW2 EOI — bit5 covers both encodings (non-specific
                // 0x20, specific 0x60|irq; ICW1 0x11 / OCW3 0x08-0x0b
                // have it clear). Same release as the SVM model: an EOI
                // drops the UART IRQ4 injection latch so a still-asserted
                // level line re-injects at the next entry boundary —
                // mirrors a real level-triggered 8259A re-raising IRR
                // once the in-service bit clears (a guest ISR that EOI's
                // without fully draining the UART source gets
                // re-interrupted instead of wedging).
                state.uart.irq_asserted = false;
                // Same release for COM2's IRQ3 latch — the SVM model
                // clears both on any PIC1 EOI (non-specific EOI can't
                // distinguish the line), so a partially-drained COM2
                // source re-injects too.
                state.uart2.inner.irq_asserted = false;
                // IRQ0's in-service latch (accumulator-PIT): releases
                // the level line so the next owed tick injects at the
                // next entry boundary — same scope as the UART latches.
                state.pit.note_eoi();
            }
            true
        }
        PIC1_DATA if io.size == 1 => {
            if io.is_input {
                io.write_rax(&mut frame.rax, state.linux_pio.pic1_mask as u32);
            } else {
                let val = io.value_from_rax(frame.rax) as u8;
                // Same heuristic as the SVM model: an 8-aligned value
                // >= 0x20 is an ICW2 vector base (Linux remaps the PICs);
                // anything else is the OCW1 interrupt mask.
                if (val & 7) == 0 && val >= 0x20 {
                    state.linux_pio.pic1_base = val;
                    crate::serial_println!("[PIC] remap base={:#x}", val);
                } else {
                    state.linux_pio.pic1_mask = val;
                    crate::serial_println!("[PIC] mask={:#x}", val);
                }
            }
            true
        }
        PIC2_DATA if io.size == 1 => {
            if io.is_input {
                io.write_rax(&mut frame.rax, state.linux_pio.pic2_mask as u32);
            } else {
                state.linux_pio.pic2_mask = io.value_from_rax(frame.rax) as u8;
            }
            true
        }
        PIT_CH0 if io.size == 1 => {
            // Channel-0 latch tracking from the SVM model: reads return
            // a fake decrementing counter, and the two-phase low/high
            // reload write arms `pit_ch0_programmed` — the gate for the
            // hlt timer-wake (guest tick).
            if io.is_input {
                state.linux_pio.pit_channel[0] =
                    state.linux_pio.pit_channel[0].wrapping_sub(1);
                io.write_rax(&mut frame.rax, state.linux_pio.pit_channel[0] as u32);
            } else {
                let val = io.value_from_rax(frame.rax) as u8;
                state.linux_pio.pit_channel[0] = val;
                if !state.linux_pio.pit_ch0_latch_write {
                    state.linux_pio.pit_ch0_latch = val as u16;
                    state.linux_pio.pit_ch0_latch_write = true;
                } else {
                    state.linux_pio.pit_ch0_reload =
                        state.linux_pio.pit_ch0_latch | ((val as u16) << 8);
                    state.linux_pio.pit_ch0_programmed = true;
                    state.linux_pio.pit_ch0_latch_write = false;
                    // Accumulator-PIT: a completed reload write
                    // (re)starts channel 0 — reset the tick epoch so
                    // pre-arm elapsed time never becomes a backlog
                    // burst. SVM `emulate_pio` parity.
                    let ch0_reload = state.linux_pio.pit_ch0_reload;
                    state.pit.arm_reload(
                        ch0_reload,
                        crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc(),
                    );
                    crate::serial_println!(
                        "[PIT] ch0 programmed reload={:#x}",
                        state.linux_pio.pit_ch0_reload
                    );
                }
            }
            true
        }
        PIT_CH1..=PIT_CH2 if io.size == 1 => {
            let channel = (io.port - PIT_CH0) as usize;
            if io.is_input {
                io.write_rax(&mut frame.rax, state.linux_pio.pit_channel[channel] as u32);
            } else {
                state.linux_pio.pit_channel[channel] = io.value_from_rax(frame.rax) as u8;
            }
            true
        }
        PIT_CMD if io.size == 1 => {
            if io.is_input {
                io.write_rax(&mut frame.rax, state.linux_pio.pit_command as u32);
            } else {
                let val = io.value_from_rax(frame.rax) as u8;
                state.linux_pio.pit_command = val;
                // SVM model: a channel-0 lo/hi-mode command re-arms the
                // two-phase latch sequence.
                let channel = (val >> 6) & 3;
                let access_mode = (val >> 4) & 3;
                if channel == 0 && access_mode == 3 {
                    state.linux_pio.pit_ch0_latch_write = false;
                }
            }
            true
        }
        CMOS_INDEX if io.size == 1 => {
            if io.is_input {
                io.write_rax(&mut frame.rax, state.linux_pio.cmos_index as u32);
            } else {
                state.linux_pio.cmos_index = io.value_from_rax(frame.rax) as u8 & 0x7f;
            }
            true
        }
        CMOS_DATA if io.size == 1 => {
            if io.is_input {
                io.write_rax(
                    &mut frame.rax,
                    cmos_value(state.linux_pio.cmos_index) as u32,
                );
            }
            true
        }
        PC_SPEAKER if io.size == 1 => {
            if io.is_input {
                io.write_rax(&mut frame.rax, state.linux_pio.pc_speaker as u32);
            } else {
                state.linux_pio.pc_speaker = io.value_from_rax(frame.rax) as u8;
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
                state.linux_pio.ps2_command = io.value_from_rax(frame.rax) as u8;
            }
            true
        }
        PCI_CONFIG_ADDRESS_FIRST..=PCI_CONFIG_ADDRESS_LAST
            if io.size == 1 || io.size == 2 || io.size == 4 =>
        {
            // Byte-granular config-address latch — the SVM model's
            // port-range arm (0xcf9-0xcfb partial writes merge into the
            // latch instead of dying as unsupported).
            let shift = (io.port - PCI_CONFIG_ADDRESS_FIRST) * 8;
            let mask = if io.size == 4 {
                0xffff_ffffu32
            } else {
                (1u32 << (io.size * 8)) - 1
            };
            if io.is_input {
                let val = (state.linux_pio.pci_config_address >> shift) & mask;
                io.write_rax(&mut frame.rax, val);
            } else {
                let val = io.value_from_rax(frame.rax) & mask;
                state.linux_pio.pci_config_address = (state
                    .linux_pio
                    .pci_config_address
                    & !mask.wrapping_shl(shift as u32))
                    | (val << shift);
            }
            true
        }
        PCI_CONFIG_DATA_FIRST..=PCI_CONFIG_DATA_LAST
            if io.size == 1 || io.size == 2 || io.size == 4 =>
        {
            if io.is_input {
                io.write_rax(&mut frame.rax, pci_config_absent_value(io.size));
            }
            true
        }
        _ => false,
    }
}

fn cmos_value(index: u8) -> u8 {
    match index {
        0x00 => 0,    // seconds
        0x02 => 0,    // minutes
        0x04 => 0,    // hours, 24h mode
        0x06 => 4,    // Wednesday
        0x07 => 1,    // day
        0x08 => 7,    // month
        0x09 => 26,   // year
        0x0a => 0x20, // update-ended, 32768 Hz divider
        0x0b => 0x06, // binary data, 24h
        0x0c => 0,
        0x0d => 0x80, // RTC valid
        0x32 => 20,   // century
        _ => 0,
    }
}

fn pci_config_absent_value(size: u8) -> u32 {
    match size {
        1 => 0xff,
        2 => 0xffff,
        4 => 0xffff_ffff,
        _ => 0,
    }
}

impl VmExitContext {
    fn read() -> Self {
        let reason = unsafe { vmread(VMCS_RO_VM_EXIT_REASON).unwrap_or(0xffff_ffff) };
        Self {
            reason,
            basic_reason: reason & 0xffff,
            qualification: unsafe { vmread(VMCS_RO_EXIT_QUALIFICATION).unwrap_or(0) },
            instruction_len: unsafe { vmread(VMCS_RO_VM_EXIT_INSTRUCTION_LEN).unwrap_or(0) },
            guest_rip: unsafe { vmread(VMCS_GUEST_RIP).unwrap_or(0) },
            guest_physical_address: unsafe { vmread(VMCS_RO_GUEST_PHYSICAL_ADDRESS).unwrap_or(0) },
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

    let basic = unsafe { read_msr(IA32_VMX_BASIC) };
    let revision_id = (basic as u32) & 0x7fff_ffff;
    let true_controls = (basic & VMX_BASIC_TRUE_CTLS) != 0;
    let proc_ctls_msr = if true_controls {
        IA32_VMX_TRUE_PROCBASED_CTLS
    } else {
        IA32_VMX_PROCBASED_CTLS
    };
    let proc_ctls = unsafe { read_msr(proc_ctls_msr) };
    let proc_allowed_one = (proc_ctls >> 32) as u32;
    let has_secondary_controls = (proc_allowed_one & CPU_BASED_ACTIVATE_SECONDARY_CONTROLS) != 0;
    let proc2_allowed_one = if has_secondary_controls {
        let proc2 = unsafe { read_msr(IA32_VMX_PROCBASED_CTLS2) };
        (proc2 >> 32) as u32
    } else {
        0
    };
    let ept_supported = (proc2_allowed_one & SECONDARY_ENABLE_EPT) != 0;
    let ept_vpid = if ept_supported {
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
        invept: (ept_vpid & EPT_CAP_INVEPT) != 0,
        invept_single: (ept_vpid & EPT_CAP_INVEPT_SINGLE) != 0,
        invept_all: (ept_vpid & EPT_CAP_INVEPT_ALL) != 0,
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

/// Lane04 §9.6: CPUs known to be in VMX operation — the doorbell's
/// remote-`vmclear` readiness gate.  `VMCLEAR` (and every other VMX
/// instruction except `VMXON`) #UDs outside VMX operation, so the
/// doorbell handler must refuse on a CPU that never executed VMXON —
/// the initiator then quarantines the vCPU rather than freeing a VMCS
/// that may still be current there.  Only BSP sets a bit today; per-AP
/// VMXON is the documented boundary (`R0_5_COMMON_VIRTUALIZATION_ABI`
/// §9.6 note).
static VMX_OPERATION_CPUS: AtomicU64 = AtomicU64::new(0);

/// Record that `cpu` has entered VMX operation (called by
/// `init_bsp_vmxon` on success — and by any future per-AP VMXON path).
pub(crate) fn note_vmx_operation(cpu: usize) {
    if cpu < 64 {
        VMX_OPERATION_CPUS.fetch_or(1u64 << cpu, Ordering::AcqRel);
    }
}

/// Whether `cpu` is known to be in VMX operation — the doorbell
/// `Vmclear` dispatch gate.
pub(crate) fn vmx_operation_on(cpu: usize) -> bool {
    cpu < 64 && (VMX_OPERATION_CPUS.load(Ordering::Acquire) & (1u64 << cpu)) != 0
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
    let result = crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
        vmxon_instruction(vmxon_phys)
    });
    if let Err(err) = result {
        restore_bsp_controls_locked(&mut state);
        return Err(err);
    }
    state.vmxon_active = true;
    note_vmx_operation(cpu_id);
    crate::serial_println!("[HYP] VMXON ok at phys {:#x}", vmxon_phys);
    Ok(())
}

pub fn launch_smoke_guest() -> Result<(), VmxError> {
    // F-E3-2 (PLAN-PHASE9 9.3): a guest cycle must never run with host
    // interrupts enabled — VM-exit leaves host RFLAGS at the fixed 0x2
    // (IF=0) and nothing else restores it. `without_interrupts` re-arms IF
    // from its own saved state on return, for every caller (bringup today;
    // any launch from a running system under the R0.5 ABI later). RFLAGS
    // beyond IF are caller-clobbered by the cycle — documented in the E3
    // section of docs/ring0/HYPERVISOR_STATE.md.
    crate::arch::x86_64::interrupts::without_interrupts(launch_smoke_guest_pinned)
}

fn launch_smoke_guest_pinned() -> Result<(), VmxError> {
    let caps = init_bsp_probe()?;
    if !caps.ept {
        return Err(VmxError::MissingEptCapability("EPT"));
    }
    if !caps.unrestricted_guest {
        return Err(VmxError::MissingEptCapability("unrestricted guest"));
    }

    init_bsp_vmxon()?;
    SMOKE_CPUID_SEEN.store(false, Ordering::Release);
    SMOKE_IO_SEEN.store(false, Ordering::Release);
    SMOKE_EPT_VIOLATION_SEEN.store(false, Ordering::Release);
    SMOKE_HLT_SEEN.store(false, Ordering::Release);
    SMOKE_FAILURE_REASON.store(0, Ordering::Release);

    let setup_result = (|| -> Result<(), VmxError> {
        let mut state = BSP_HOST.lock();
        let vmcs = Vmcs::new(caps.revision_id)?;
        unsafe {
            vmclear_instruction(vmcs.region.phys.as_u64())?;
            vmptrld_instruction(vmcs.region.phys.as_u64())?;
        }
        state.vmcs = Some(vmcs);
        state.current_vmcs = true;

        let guest_code = GuestPage::new_smoke_code()?;
        let mut ept = Ept::new(caps)?;
        ept.map_4k(SMOKE_GPA_CODE, guest_code.phys, EptPerms::rx())?;
        if ept.translate(SMOKE_GPA_CODE) != Some(guest_code.phys) {
            return Err(VmxError::EptWalkFailed);
        }
        if ept.translate(SMOKE_GPA_UNMAPPED_READ).is_some() {
            return Err(VmxError::EptUnexpectedMapping);
        }
        let stack = VmxRegion::new_zeroed("vmx-stack")?;
        state.vmx_stack = Some(stack);
        state.active_guest = GuestKind::Smoke;
        state.uart.reset();
        state.linux_guest = None;
        // §2.1: the smoke guest's policy is intercept-everything — the
        // bitmaps carry the same coverage `unconditional I/O` +
        // always-exit MSR delivered before, so the proc swap is a pure
        // transport change. Contents are programmed (0xff fill) BEFORE
        // the control word makes the maps authoritative — the ordering
        // contract of `configure_vmcs_execution_controls`.
        state.intercepts = Some(VmxInterceptBitmaps::intercept_all()?);

        configure_vmcs_host_state(
            state
                .vmx_stack
                .as_ref()
                .expect("vmx_stack was just set"),
        )?;
        configure_vmcs_guest_state()?;
        configure_vmcs_execution_controls(caps, &ept, state.intercepts.as_ref())?;
        crate::serial_println!("[HYP] VMCS current on BSP, EPTP={:#x}", ept.eptp());
        state.guest_code = Some(guest_code);
        state.ept = Some(ept);
        Ok(())
    })();

    if let Err(err) = setup_result {
        let _ = vmxoff_bsp();
        return Err(err);
    }

    // F-E3-2: capture the kernel GS base before the cycle; vmxoff restores it.
    save_kernel_gs_base_for_launch();
    let launch_failed = unsafe { vmlaunch_entry() };
    if launch_failed != 0 {
        let error = unsafe { vm_instruction_error() };
        let _ = vmxoff_bsp();
        return Err(VmxError::VmxInstructionFailed {
            instruction: "vmlaunch",
            error,
        });
    }

    let failure = SMOKE_FAILURE_REASON.load(Ordering::Acquire);
    let cpuid = SMOKE_CPUID_SEEN.load(Ordering::Acquire);
    let io = SMOKE_IO_SEEN.load(Ordering::Acquire);
    let ept = SMOKE_EPT_VIOLATION_SEEN.load(Ordering::Acquire);
    let hlt = SMOKE_HLT_SEEN.load(Ordering::Acquire);
    vmxoff_bsp()?;

    if failure != 0 {
        return Err(VmxError::SmokeFailed(failure));
    }
    if !cpuid {
        return Err(VmxError::SmokeFailed(EXIT_REASON_CPUID));
    }
    if !io {
        return Err(VmxError::SmokeFailed(EXIT_REASON_IO_INSTRUCTION));
    }
    if !ept {
        return Err(VmxError::SmokeFailed(EXIT_REASON_EPT_VIOLATION));
    }
    if !hlt {
        return Err(VmxError::SmokeFailed(EXIT_REASON_HLT));
    }
    crate::serial_println!("[HYP] Smoke guest exits observed: CPUID, IO, EPT violation, HLT");
    Ok(())
}

pub fn launch_linux_guest_smoke() -> Result<LinuxGuestSmokeReport, VmxError> {
    // F-E3-2 (PLAN-PHASE9 9.3): same interrupt pinning as the smoke launch.
    crate::arch::x86_64::interrupts::without_interrupts(|| launch_linux_guest_pinned(false))
        .map(|(report, _outcome)| report)
}

/// Lane-04 console-mode sibling of `launch_linux_guest_smoke` —
/// `SYS_GUEST_RUN`'s backend. Same payload gate, same VMCS/EPT
/// lifecycle, same pinned run loop; the transport differs: the
/// operator's own COM1 wire drains through the BOL `~.` escape parser
/// into COM2 RX (`drain_console_com1`), guest COM2 TX mirrors verbatim
/// back onto COM1 (`console_mirror`), and a completed `~.` ends the
/// run with `GUEST_RUN_END_DETACH`.
///
/// Park boundary (see `hypervisor::kill_parked_guest_console`): this
/// backend does NOT park — every attach is a fresh boot, `~.` teardown
/// runs inside `vmxoff_bsp`, and the report's `parked`/`resumed` bits
/// stay clear so the ABI never promises a resume the backend cannot
/// honour. `force_fresh` is therefore a no-op here (there is never a
/// park to retire); it is kept in the signature so the dispatch layer
/// speaks one contract to both backends.
pub fn launch_linux_guest_console(
    _force_fresh: bool,
) -> Result<crate::guest_console::GuestConsoleOutcome, VmxError> {
    crate::arch::x86_64::interrupts::without_interrupts(|| launch_linux_guest_pinned(true))
        .map(|(_report, outcome)| outcome)
}

fn launch_linux_guest_pinned(
    console_mode: bool,
) -> Result<(LinuxGuestSmokeReport, crate::guest_console::GuestConsoleOutcome), VmxError> {
    reset_linux_progress();
    let Some(payload) = LinuxPayload::real() else {
        crate::serial_println!(
            "[VM][LINUX] payload missing: no real bzImage/initramfs linked; VM-entry not attempted"
        );
        return Ok((
            linux_report(false, false, false, 0),
            crate::guest_console::GuestConsoleOutcome::default(),
        ));
    };

    let caps = init_bsp_probe()?;
    if !caps.ept {
        return Err(VmxError::MissingEptCapability("EPT"));
    }
    if !caps.unrestricted_guest {
        return Err(VmxError::MissingEptCapability("unrestricted guest"));
    }

    init_bsp_vmxon()?;

    let setup_result = (|| -> Result<LinuxGuestLayout, VmxError> {
        let mut state = BSP_HOST.lock();
        let vmcs = Vmcs::new(caps.revision_id)?;
        unsafe {
            vmclear_instruction(vmcs.region.phys.as_u64())?;
            vmptrld_instruction(vmcs.region.phys.as_u64())?;
        }
        state.vmcs = Some(vmcs);
        state.current_vmcs = true;

        let guest = build_prepared_linux_guest(caps, payload)?;
        let layout = guest.layout();
        let stack = VmxRegion::new_zeroed("vmx-linux-stack")?;
        state.vmx_stack = Some(stack);
        // §2.1: same intercept-everything policy as the smoke launch —
        // the device model (UART/PIT/PIC/PCI/PS2/CMOS/ACPI-PM +
        // `linux_msrs`) consumes every port/MSR exit, so 0xff maps
        // reproduce the legacy coverage through the bitmap mechanism.
        state.intercepts = Some(VmxInterceptBitmaps::intercept_all()?);

        configure_vmcs_host_state(
            state
                .vmx_stack
                .as_ref()
                .expect("vmx_stack was just set"),
        )?;
        configure_vmcs_linux_guest_state(&layout)?;
        configure_vmcs_execution_controls(caps, &guest.ept, state.intercepts.as_ref())?;
        state.uart.reset();
        state.uart2.reset();
        // Probe + init the machine's second 16550 for the COM2
        // transport — the SVM `SvmLinuxUart2::new` equivalent.
        state.uart2.arm_host_transport();
        // Console mode (`SYS_GUEST_RUN`): mirror COM2 TX verbatim onto
        // the operator's COM1 wire and arm the `~.` escape drain that
        // turns the same wire into the host→guest path.
        state.uart2.console_mirror = console_mode;
        state.console_mode = console_mode;
        state.console_escape = super::uart16550_com2::GuestEscape::new();
        state.console_detach = false;
        state.timer_wake_pending = false;
        // Lane04 guest-timer fix: calibrate the host TSC once for the
        // accumulator-PIT before the guest can arm channel 0 — CPUID
        // 0x15/0x16 first, host PIT channel-2 fallback on hosts (like
        // this AMD lane) that expose neither leaf. A `None` leaves the
        // legacy one-tick-per-hlt wake (the audit's degraded mode).
        state.pit.reset();
        state.pit_deferred = false;
        if let Some(hz) = super::pit_accum::detect_or_calibrate_tsc_hz() {
            state.pit.set_tsc_hz(hz);
        }
        state.linux_msrs.reset();
        state.linux_pio.reset();
        state.active_guest = GuestKind::Linux;
        state.guest_code = None;
        state.ept = None;
        state.linux_guest = Some(guest);
        crate::serial_println!(
            "[VM][LINUX] VMCS ready: entry={:#x} boot_params={:#x} EPTP={:#x}",
            layout.code32_entry,
            layout.boot_params_gpa,
            layout.validated_eptp
        );
        Ok(layout)
    })();

    let layout = match setup_result {
        Ok(layout) => layout,
        Err(err) => {
            let _ = vmxoff_bsp();
            return Err(err);
        }
    };

    crate::serial_println!(
        "[VM][LINUX] vmlaunch attempt: entry={:#x} esi={:#x}",
        layout.code32_entry,
        layout.boot_params_gpa
    );
    // F-E3-2: capture the kernel GS base before the cycle; vmxoff restores it.
    save_kernel_gs_base_for_launch();
    let launch_failed = unsafe { vmlaunch_linux_entry(layout.boot_params_gpa) };
    if launch_failed != 0 {
        let error = unsafe { vm_instruction_error() };
        crate::serial_println!("[VM][LINUX] VM-entry failure: vmlaunch_error={:#x}", error);
        let _ = vmxoff_bsp();
        return Ok((
            linux_report(true, true, true, error),
            crate::guest_console::GuestConsoleOutcome::default(),
        ));
    }

    let report = linux_report(true, true, false, 0);
    let (com2_tx, com2_rx, com2_drop, com2_host, console_detach) = {
        let state = BSP_HOST.lock();
        (
            state.uart2.inner.tx_bytes,
            state.uart2.inner.rx_bytes_guest,
            state.uart2.inner.rx_dropped,
            state.uart2.host_present,
            state.console_detach,
        )
    };
    crate::serial_println!(
        "[VM][LINUX] stopped: result={:?} exits={} cpuid={} io={} msr={} ept={} hlt={} unknown={} uart_bytes={} uart_lines={} session={} com2(tx={} rx={} drop={} host={}) failure={:#x} last_exit={:#x}",
        report.result,
        report.exit_count,
        report.cpuid_exits,
        report.io_exits,
        report.msr_exits,
        report.ept_violations,
        report.hlt_exits,
        report.unknown_exits,
        report.uart_bytes,
        report.uart_lines,
        LINUX_SESSION_ARMED.load(Ordering::Acquire),
        com2_tx,
        com2_rx,
        com2_drop,
        com2_host,
        report.failure_reason,
        report.last_exit_reason
    );
    vmxoff_bsp()?;
    // Console outcome for `SYS_GUEST_RUN` — mirrors the SVM pack: the
    // shared classifier maps detach/payload-done/quiet/cap/fault onto
    // the same `GUEST_RUN_END_*` set from this backend's own state
    // (VMX records session-bound stops cleanly, no failure reason).
    // The smoke run ignores the outcome.
    let session_armed = LINUX_SESSION_ARMED.load(Ordering::Acquire);
    let outcome = crate::guest_console::GuestConsoleOutcome {
        end_reason: crate::guest_console::classify_end_reason(
            console_detach,
            report.payload_done_seen,
            session_armed,
            session_armed && report.exit_count > LINUX_SESSION_IDLE_DEADLINE.load(Ordering::Acquire),
            (session_armed
                && report.exit_count > LINUX_SESSION_MAX_EXIT.load(Ordering::Acquire))
                || (!session_armed && report.failure_reason == LINUX_FAIL_EXIT_LIMIT),
        ),
        detached: console_detach,
        // VMX never parks and never resumes (see the park boundary on
        // `launch_linux_guest_console`): `resumed`/`parked` stay false,
        // and every attach IS a fresh boot — take the shared ordinal so
        // `session #N` increments honestly per boot. The early-return
        // `..Default` outcomes above (payload missing / vm-entry fail)
        // keep `session_id: 0` = "no boot happened".
        resumed: false,
        parked: false,
        session_id: if console_mode {
            crate::guest_console::next_guest_session_id()
        } else {
            0 // boot-time smoke: no console session, no ordinal
        },
        com2_tx,
        com2_rx_guest: com2_rx,
        com2_dropped: com2_drop,
    };
    Ok((report, outcome))
}

/// Read-only probe of the VMX firmware gate (R0.5 §2.1 "fail if
/// locked/disabled"): `IA32_FEATURE_CONTROL` locked with VMXON disabled
/// means the platform permanently rejects VMX. Unlike
/// `prepare_bsp_for_vmxon` this never writes the MSR — it is the probe
/// half used by `SYS_VM_CREATE` before any session enable.
pub(crate) fn check_vmx_feature_control() -> Result<(), VmxError> {
    let feature_control = unsafe { read_msr(IA32_FEATURE_CONTROL) };
    if (feature_control & FEATURE_CONTROL_LOCK) != 0
        && (feature_control & FEATURE_CONTROL_VMXON_OUTSIDE_SMX) == 0
    {
        return Err(VmxError::FeatureControlLockedOff);
    }
    Ok(())
}

fn prepare_bsp_for_vmxon() -> Result<(), VmxError> {
    let feature_control = unsafe { read_msr(IA32_FEATURE_CONTROL) };
    if (feature_control & FEATURE_CONTROL_LOCK) != 0
        && (feature_control & FEATURE_CONTROL_VMXON_OUTSIDE_SMX) == 0
    {
        return Err(VmxError::FeatureControlLockedOff);
    }
    if (feature_control & FEATURE_CONTROL_LOCK) == 0 {
        let new_value = feature_control | FEATURE_CONTROL_LOCK | FEATURE_CONTROL_VMXON_OUTSIDE_SMX;
        unsafe { write_msr(IA32_FEATURE_CONTROL, new_value) };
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

    let cr0_fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
    let cr0_fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
    let cr4_fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
    let cr4_fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
    let cr0 = unsafe { read_cr0() };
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
    unsafe { write_cr0(new_cr0) };

    let new_cr4 = (cr4 | cr4_fixed0 | CR4_VMXE) & cr4_fixed1;
    if (new_cr4 & CR4_VMXE) == 0 || (new_cr4 & cr4_fixed0) != cr4_fixed0 {
        let mut state = BSP_HOST.lock();
        restore_bsp_controls_locked(&mut state);
        return Err(VmxError::CrFixedBitsRejected("cr4"));
    }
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

fn configure_vmcs_host_state(stack: &VmxRegion) -> Result<(), VmxError> {
    let gdtr = unsafe { sgdt() };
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
        vmwrite_checked(VMCS_HOST_SYSENTER_CS, 0, "host_sysenter_cs")?;
        vmwrite_checked(VMCS_HOST_SYSENTER_ESP, 0, "host_sysenter_esp")?;
        vmwrite_checked(VMCS_HOST_SYSENTER_EIP, 0, "host_sysenter_eip")?;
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

fn configure_vmcs_guest_state() -> Result<(), VmxError> {
    let cr0_fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
    let cr0_fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
    let cr4_fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
    let cr4_fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
    let guest_cr0 = ((cr0_fixed0 | CR0_NE) & cr0_fixed1) & !(CR0_PE | CR0_PG);
    let guest_cr4 = (cr4_fixed0 & cr4_fixed1) & !CR4_VMXE;

    unsafe {
        vmwrite_checked(VMCS_GUEST_ES_SELECTOR, 0, "guest_es_sel")?;
        vmwrite_checked(VMCS_GUEST_CS_SELECTOR, 0, "guest_cs_sel")?;
        vmwrite_checked(VMCS_GUEST_SS_SELECTOR, 0, "guest_ss_sel")?;
        vmwrite_checked(VMCS_GUEST_DS_SELECTOR, 0, "guest_ds_sel")?;
        vmwrite_checked(VMCS_GUEST_FS_SELECTOR, 0, "guest_fs_sel")?;
        vmwrite_checked(VMCS_GUEST_GS_SELECTOR, 0, "guest_gs_sel")?;
        vmwrite_checked(VMCS_GUEST_LDTR_SELECTOR, 0, "guest_ldtr_sel")?;
        vmwrite_checked(VMCS_GUEST_TR_SELECTOR, 0, "guest_tr_sel")?;
        vmwrite_checked(VMCS_GUEST_ES_LIMIT, 0xffff, "guest_es_limit")?;
        vmwrite_checked(VMCS_GUEST_CS_LIMIT, 0xffff, "guest_cs_limit")?;
        vmwrite_checked(VMCS_GUEST_SS_LIMIT, 0xffff, "guest_ss_limit")?;
        vmwrite_checked(VMCS_GUEST_DS_LIMIT, 0xffff, "guest_ds_limit")?;
        vmwrite_checked(VMCS_GUEST_FS_LIMIT, 0xffff, "guest_fs_limit")?;
        vmwrite_checked(VMCS_GUEST_GS_LIMIT, 0xffff, "guest_gs_limit")?;
        vmwrite_checked(VMCS_GUEST_LDTR_LIMIT, 0, "guest_ldtr_limit")?;
        vmwrite_checked(VMCS_GUEST_TR_LIMIT, 0x67, "guest_tr_limit")?;
        vmwrite_checked(VMCS_GUEST_GDTR_LIMIT, 0xffff, "guest_gdtr_limit")?;
        vmwrite_checked(VMCS_GUEST_IDTR_LIMIT, 0xffff, "guest_idtr_limit")?;
        vmwrite_checked(VMCS_GUEST_ES_AR, 0x93, "guest_es_ar")?;
        vmwrite_checked(VMCS_GUEST_CS_AR, 0x9b, "guest_cs_ar")?;
        vmwrite_checked(VMCS_GUEST_SS_AR, 0x93, "guest_ss_ar")?;
        vmwrite_checked(VMCS_GUEST_DS_AR, 0x93, "guest_ds_ar")?;
        vmwrite_checked(VMCS_GUEST_FS_AR, 0x93, "guest_fs_ar")?;
        vmwrite_checked(VMCS_GUEST_GS_AR, 0x93, "guest_gs_ar")?;
        vmwrite_checked(VMCS_GUEST_LDTR_AR, 1 << 16, "guest_ldtr_ar")?;
        vmwrite_checked(VMCS_GUEST_TR_AR, 0x8b, "guest_tr_ar")?;
        vmwrite_checked(VMCS_GUEST_INTERRUPTIBILITY, 0, "guest_interruptibility")?;
        vmwrite_checked(VMCS_GUEST_ACTIVITY_STATE, 0, "guest_activity")?;
        vmwrite_checked(VMCS_GUEST_SMBASE, 0, "guest_smbase")?;
        vmwrite_checked(VMCS_GUEST_SYSENTER_CS, 0, "guest_sysenter_cs")?;
        vmwrite_checked(VMCS_GUEST_VMCS_LINK_POINTER, !0u64, "guest_vmcs_link")?;
        vmwrite_checked(VMCS_GUEST_DEBUGCTL, 0, "guest_debugctl")?;
        vmwrite_checked(VMCS_GUEST_PAT, 0x0007_0406_0007_0406, "guest_pat")?;
        vmwrite_checked(VMCS_GUEST_EFER, 0, "guest_efer")?;
        vmwrite_checked(VMCS_GUEST_CR0, guest_cr0, "guest_cr0")?;
        vmwrite_checked(VMCS_GUEST_CR3, 0, "guest_cr3")?;
        vmwrite_checked(VMCS_GUEST_CR4, guest_cr4, "guest_cr4")?;
        vmwrite_checked(VMCS_GUEST_ES_BASE, 0, "guest_es_base")?;
        vmwrite_checked(VMCS_GUEST_CS_BASE, 0, "guest_cs_base")?;
        vmwrite_checked(VMCS_GUEST_SS_BASE, 0, "guest_ss_base")?;
        vmwrite_checked(VMCS_GUEST_DS_BASE, 0, "guest_ds_base")?;
        vmwrite_checked(VMCS_GUEST_FS_BASE, 0, "guest_fs_base")?;
        vmwrite_checked(VMCS_GUEST_GS_BASE, 0, "guest_gs_base")?;
        vmwrite_checked(VMCS_GUEST_LDTR_BASE, 0, "guest_ldtr_base")?;
        vmwrite_checked(VMCS_GUEST_TR_BASE, 0, "guest_tr_base")?;
        vmwrite_checked(VMCS_GUEST_GDTR_BASE, 0, "guest_gdtr_base")?;
        vmwrite_checked(VMCS_GUEST_IDTR_BASE, 0, "guest_idtr_base")?;
        vmwrite_checked(VMCS_GUEST_DR7, 0x400, "guest_dr7")?;
        vmwrite_checked(VMCS_GUEST_RSP, SMOKE_GUEST_RSP, "guest_rsp")?;
        vmwrite_checked(VMCS_GUEST_RIP, SMOKE_GPA_CODE, "guest_rip")?;
        vmwrite_checked(VMCS_GUEST_RFLAGS, 0x2, "guest_rflags")?;
        vmwrite_checked(VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS, 0, "guest_pending_dbg")?;
        vmwrite_checked(VMCS_GUEST_SYSENTER_ESP, 0, "guest_sysenter_esp")?;
        vmwrite_checked(VMCS_GUEST_SYSENTER_EIP, 0, "guest_sysenter_eip")?;
    }
    crate::serial_println!(
        "[HYP] VMCS guest state ok: real-mode rip={:#x}, cr0={:#x}, cr4={:#x}",
        SMOKE_GPA_CODE,
        guest_cr0,
        guest_cr4
    );
    Ok(())
}

fn configure_vmcs_linux_guest_state(layout: &LinuxGuestLayout) -> Result<(), VmxError> {
    const GUEST_CS_SEL: u64 = 0x08;
    const GUEST_DS_SEL: u64 = 0x10;
    const GUEST_TR_SEL: u64 = 0x18;
    const FLAT_LIMIT: u64 = 0xffff_ffff;
    const FLAT_CODE_AR: u64 = 0x00c0_9b;
    const FLAT_DATA_AR: u64 = 0x00c0_93;
    const TR_AR: u64 = 0x008b;
    const UNUSABLE_AR: u64 = 1 << 16;

    let cr0_fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
    let cr0_fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
    let cr4_fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
    let cr4_fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
    let guest_cr0 = ((cr0_fixed0 | CR0_PE | CR0_NE) & cr0_fixed1) & !CR0_PG;
    let guest_cr4 = (cr4_fixed0 & cr4_fixed1) & !CR4_VMXE;

    unsafe {
        vmwrite_checked(VMCS_GUEST_ES_SELECTOR, GUEST_DS_SEL, "linux_es_sel")?;
        vmwrite_checked(VMCS_GUEST_CS_SELECTOR, GUEST_CS_SEL, "linux_cs_sel")?;
        vmwrite_checked(VMCS_GUEST_SS_SELECTOR, GUEST_DS_SEL, "linux_ss_sel")?;
        vmwrite_checked(VMCS_GUEST_DS_SELECTOR, GUEST_DS_SEL, "linux_ds_sel")?;
        vmwrite_checked(VMCS_GUEST_FS_SELECTOR, GUEST_DS_SEL, "linux_fs_sel")?;
        vmwrite_checked(VMCS_GUEST_GS_SELECTOR, GUEST_DS_SEL, "linux_gs_sel")?;
        vmwrite_checked(VMCS_GUEST_LDTR_SELECTOR, 0, "linux_ldtr_sel")?;
        vmwrite_checked(VMCS_GUEST_TR_SELECTOR, GUEST_TR_SEL, "linux_tr_sel")?;
        vmwrite_checked(VMCS_GUEST_ES_LIMIT, FLAT_LIMIT, "linux_es_limit")?;
        vmwrite_checked(VMCS_GUEST_CS_LIMIT, FLAT_LIMIT, "linux_cs_limit")?;
        vmwrite_checked(VMCS_GUEST_SS_LIMIT, FLAT_LIMIT, "linux_ss_limit")?;
        vmwrite_checked(VMCS_GUEST_DS_LIMIT, FLAT_LIMIT, "linux_ds_limit")?;
        vmwrite_checked(VMCS_GUEST_FS_LIMIT, FLAT_LIMIT, "linux_fs_limit")?;
        vmwrite_checked(VMCS_GUEST_GS_LIMIT, FLAT_LIMIT, "linux_gs_limit")?;
        vmwrite_checked(VMCS_GUEST_LDTR_LIMIT, 0, "linux_ldtr_limit")?;
        vmwrite_checked(VMCS_GUEST_TR_LIMIT, 0x67, "linux_tr_limit")?;
        vmwrite_checked(VMCS_GUEST_GDTR_LIMIT, 0, "linux_gdtr_limit")?;
        vmwrite_checked(VMCS_GUEST_IDTR_LIMIT, 0, "linux_idtr_limit")?;
        vmwrite_checked(VMCS_GUEST_ES_AR, FLAT_DATA_AR, "linux_es_ar")?;
        vmwrite_checked(VMCS_GUEST_CS_AR, FLAT_CODE_AR, "linux_cs_ar")?;
        vmwrite_checked(VMCS_GUEST_SS_AR, FLAT_DATA_AR, "linux_ss_ar")?;
        vmwrite_checked(VMCS_GUEST_DS_AR, FLAT_DATA_AR, "linux_ds_ar")?;
        vmwrite_checked(VMCS_GUEST_FS_AR, FLAT_DATA_AR, "linux_fs_ar")?;
        vmwrite_checked(VMCS_GUEST_GS_AR, FLAT_DATA_AR, "linux_gs_ar")?;
        vmwrite_checked(VMCS_GUEST_LDTR_AR, UNUSABLE_AR, "linux_ldtr_ar")?;
        vmwrite_checked(VMCS_GUEST_TR_AR, TR_AR, "linux_tr_ar")?;
        vmwrite_checked(VMCS_GUEST_INTERRUPTIBILITY, 0, "linux_interruptibility")?;
        vmwrite_checked(VMCS_GUEST_ACTIVITY_STATE, 0, "linux_activity")?;
        vmwrite_checked(VMCS_GUEST_SMBASE, 0, "linux_smbase")?;
        vmwrite_checked(VMCS_GUEST_SYSENTER_CS, 0, "linux_sysenter_cs")?;
        vmwrite_checked(VMCS_GUEST_VMCS_LINK_POINTER, !0u64, "linux_vmcs_link")?;
        vmwrite_checked(VMCS_GUEST_DEBUGCTL, 0, "linux_debugctl")?;
        vmwrite_checked(VMCS_GUEST_PAT, 0x0007_0406_0007_0406, "linux_pat")?;
        vmwrite_checked(VMCS_GUEST_EFER, 0, "linux_efer")?;
        vmwrite_checked(VMCS_GUEST_CR0, guest_cr0, "linux_cr0")?;
        vmwrite_checked(VMCS_GUEST_CR3, 0, "linux_cr3")?;
        vmwrite_checked(VMCS_GUEST_CR4, guest_cr4, "linux_cr4")?;
        vmwrite_checked(VMCS_GUEST_ES_BASE, 0, "linux_es_base")?;
        vmwrite_checked(VMCS_GUEST_CS_BASE, 0, "linux_cs_base")?;
        vmwrite_checked(VMCS_GUEST_SS_BASE, 0, "linux_ss_base")?;
        vmwrite_checked(VMCS_GUEST_DS_BASE, 0, "linux_ds_base")?;
        vmwrite_checked(VMCS_GUEST_FS_BASE, 0, "linux_fs_base")?;
        vmwrite_checked(VMCS_GUEST_GS_BASE, 0, "linux_gs_base")?;
        vmwrite_checked(VMCS_GUEST_LDTR_BASE, 0, "linux_ldtr_base")?;
        vmwrite_checked(VMCS_GUEST_TR_BASE, 0, "linux_tr_base")?;
        vmwrite_checked(VMCS_GUEST_GDTR_BASE, 0, "linux_gdtr_base")?;
        vmwrite_checked(VMCS_GUEST_IDTR_BASE, 0, "linux_idtr_base")?;
        vmwrite_checked(VMCS_GUEST_DR7, 0x400, "linux_dr7")?;
        vmwrite_checked(VMCS_GUEST_RSP, layout.stack_top_gpa, "linux_rsp")?;
        vmwrite_checked(VMCS_GUEST_RIP, layout.code32_entry, "linux_rip")?;
        vmwrite_checked(VMCS_GUEST_RFLAGS, 0x2, "linux_rflags")?;
        vmwrite_checked(VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS, 0, "linux_pending_dbg")?;
        vmwrite_checked(VMCS_GUEST_SYSENTER_ESP, 0, "linux_sysenter_esp")?;
        vmwrite_checked(VMCS_GUEST_SYSENTER_EIP, 0, "linux_sysenter_eip")?;
    }
    crate::serial_println!(
        "[VM][LINUX] VMCS guest state ok: rip={:#x} rsp={:#x} boot_params={:#x} cr0={:#x} cr4={:#x}",
        layout.code32_entry,
        layout.stack_top_gpa,
        layout.boot_params_gpa,
        guest_cr0,
        guest_cr4
    );
    Ok(())
}

/// §2.1 launch-prep control writer. `intercepts` names the bitmap
/// pointer set the VMCS fields receive: `Some` arms
/// `VMCS_CTRL_IO_BITMAP_A`/`_B`/`VMCS_CTRL_MSR_BITMAP` and swaps the
/// primary proc word off `CPU_BASED_UNCOND_IO_EXITING` onto
/// `use I/O bitmaps`/`use MSR bitmaps`
/// (`intercept_bitmaps::vmx_bitmap_proc_bits` resolves the either/or);
/// `None` keeps the legacy unconditional-I/O + always-exit-MSR word.
///
/// ORDERING: the pointer fields are written BEFORE the control word
/// that makes them authoritative — a VMCS that consulted a still-zero
/// field while bitmap mode stood would silently drop the exit coverage
/// the maps carry. Both land in this same pre-`vmlaunch` write
/// sequence, so no guest window can observe either half alone; the
/// order is pinned so a later resume/reload path keeps the same
/// fields-then-controls discipline.
fn configure_vmcs_execution_controls(
    caps: VmxCapabilities,
    ept: &Ept,
    intercepts: Option<&VmxInterceptBitmaps>,
) -> Result<(), VmxError> {
    let pin = adjust_control(
        "pinbased",
        control_msr(caps, IA32_VMX_TRUE_PINBASED_CTLS, IA32_VMX_PINBASED_CTLS),
        0,
    )?;
    // The armed pointer set: `intercepts` is the whole Vm/launch policy
    // object — all three pages armed together or not at all — and the
    // pure policy keeps `unconditional I/O` standing on any partial
    // (0-address) pair rather than dropping coverage.
    let (io_a, io_b, msr) = match intercepts {
        Some(set) => (
            set.io_bitmap_a_phys().as_u64(),
            set.io_bitmap_b_phys().as_u64(),
            set.msr_bitmap_phys().as_u64(),
        ),
        None => (0, 0, 0),
    };
    let proc = adjust_control(
        "primary processor-based",
        control_msr(caps, IA32_VMX_TRUE_PROCBASED_CTLS, IA32_VMX_PROCBASED_CTLS),
        CPU_BASED_HLT_EXITING
            | CPU_BASED_CPUID_EXITING
            | CPU_BASED_ACTIVATE_SECONDARY_CONTROLS
            | crate::arch::x86_64::intercept_bitmaps::vmx_bitmap_proc_bits(
                io_a, io_b, msr,
            ),
    )?;
    let secondary = adjust_control(
        "secondary processor-based",
        IA32_VMX_PROCBASED_CTLS2,
        SECONDARY_ENABLE_EPT | SECONDARY_UNRESTRICTED_GUEST,
    )?;
    let exit = adjust_control(
        "vm-exit",
        control_msr(caps, IA32_VMX_TRUE_EXIT_CTLS, IA32_VMX_EXIT_CTLS),
        VM_EXIT_HOST_ADDRESS_SPACE_SIZE,
    )?;
    let entry = adjust_control(
        "vm-entry",
        control_msr(caps, IA32_VMX_TRUE_ENTRY_CTLS, IA32_VMX_ENTRY_CTLS),
        0,
    )?;

    unsafe {
        // Fields-then-controls (the ordering contract in the doc
        // above): each pointer write is guarded by its own armed check
        // so a `None`/`0` field is never named, and the proc word is
        // the first write that can make the maps authoritative.
        if io_a != 0 {
            vmwrite_checked(VMCS_CTRL_IO_BITMAP_A, io_a, "io_bitmap_a")?;
        }
        if io_b != 0 {
            vmwrite_checked(VMCS_CTRL_IO_BITMAP_B, io_b, "io_bitmap_b")?;
        }
        if msr != 0 {
            vmwrite_checked(VMCS_CTRL_MSR_BITMAP, msr, "msr_bitmap")?;
        }
        vmwrite_checked(VMCS_CTRL_PIN_BASED, pin as u64, "pinbased")?;
        vmwrite_checked(VMCS_CTRL_CPU_BASED, proc as u64, "procbased")?;
        vmwrite_checked(VMCS_CTRL_SECONDARY_CPU_BASED, secondary as u64, "secondary")?;
        vmwrite_checked(VMCS_CTRL_VM_EXIT_CONTROLS, exit as u64, "exit_ctls")?;
        vmwrite_checked(VMCS_CTRL_VM_ENTRY_CONTROLS, entry as u64, "entry_ctls")?;
        vmwrite_checked(VMCS_CTRL_EXCEPTION_BITMAP, 0, "exception_bitmap")?;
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
        vmwrite_checked(VMCS_CTRL_CR0_GUEST_HOST_MASK, 0, "cr0_mask")?;
        vmwrite_checked(VMCS_CTRL_CR4_GUEST_HOST_MASK, 0, "cr4_mask")?;
        vmwrite_checked(VMCS_CTRL_CR0_READ_SHADOW, 0, "cr0_shadow")?;
        vmwrite_checked(VMCS_CTRL_CR4_READ_SHADOW, 0, "cr4_shadow")?;
        vmwrite_checked(VMCS_CTRL_EPT_POINTER, ept.eptp(), "eptp")?;
    }
    crate::serial_println!(
        "[HYP] VMCS controls ok: pin={:#x}, proc={:#x}, secondary={:#x}, exit={:#x}, entry={:#x}",
        pin,
        proc,
        secondary,
        exit,
        entry
    );
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn handle_vmexit(frame: &mut VmExitFrame) -> VmExitAction {
    let ctx = VmExitContext::read();
    let active_guest = { BSP_HOST.lock().active_guest };
    if active_guest == GuestKind::Linux {
        let exit_count = LINUX_VMEXIT_COUNT
            .fetch_add(1, Ordering::AcqRel)
            .checked_add(1)
            .unwrap_or(u64::MAX);
        LINUX_LAST_EXIT_REASON.store(ctx.basic_reason, Ordering::Release);
        record_linux_exit_kind(ctx.basic_reason);
        if LINUX_GUEST_DEBUG {
            crate::serial_println!(
                "[VM][LINUX][DBG] exit#{} reason={:#x} qual={:#x} rip={:#x} len={}",
                exit_count,
                ctx.basic_reason,
                ctx.qualification,
                ctx.guest_rip,
                ctx.instruction_len
            );
        }
        let session_armed = LINUX_SESSION_ARMED.load(Ordering::Acquire);
        if session_armed {
            // Interactive-session bounds (SVM `shell_session` parity):
            // absolute cap, or COM2 quiet for the whole quiet window —
            // whichever first. Neither records a failure reason, matching
            // the SVM run loop's clean session breaks.
            if exit_count > LINUX_SESSION_MAX_EXIT.load(Ordering::Acquire) {
                crate::serial_println!(
                    "[VM][LINUX] interactive session cap reached at exit#{}",
                    exit_count
                );
                return VmExitAction::Stop;
            }
            if exit_count > LINUX_SESSION_IDLE_DEADLINE.load(Ordering::Acquire) {
                crate::serial_println!(
                    "[VM][LINUX] interactive session idle — COM2 quiet {} exits, stopping at exit#{}",
                    LINUX_SESSION_QUIET_EXITS,
                    exit_count
                );
                return VmExitAction::Stop;
            }
        } else if exit_count > LINUX_MAX_EXITS {
            crate::serial_println!(
                "[VM][LINUX] VM-exit limit reached: count={} rip={:#x}",
                exit_count,
                ctx.guest_rip
            );
            LINUX_FAILURE_REASON.store(LINUX_FAIL_EXIT_LIMIT, Ordering::Release);
            return VmExitAction::Stop;
        }
        if LINUX_PAYLOAD_DONE_SEEN.load(Ordering::Acquire)
            && exit_count
                > LINUX_PAYLOAD_DONE_EXIT_COUNT.load(Ordering::Acquire)
                    + LINUX_PAYLOAD_DRAIN_EXITS
        {
            // Payload declared itself done — drain the trailing bytes
            // (including the poweroff attempt's printk) and stop.
            crate::serial_println!(
                "[VM][LINUX] payload-done drain complete at exit#{}",
                exit_count
            );
            return VmExitAction::Stop;
        }
        if !session_armed {
            if LINUX_USERSPACE_SEEN.load(Ordering::Acquire)
                && exit_count
                    > LINUX_USERSPACE_EXIT_COUNT.load(Ordering::Acquire)
                        + LINUX_POST_USERSPACE_GRACE_EXITS
            {
                return VmExitAction::Stop;
            }
            if LINUX_INIT_REACHED.load(Ordering::Acquire)
                && exit_count
                    > LINUX_INIT_EXIT_COUNT.load(Ordering::Acquire) + LINUX_POST_INIT_GRACE_EXITS
            {
                return VmExitAction::Stop;
            }
        }
    }

    let action = match ctx.basic_reason {
        EXIT_REASON_CPUID => {
            let leaf = frame.rax as u32;
            let subleaf = frame.rcx as u32;
            let result = if active_guest == GuestKind::Linux {
                let tsc_hz = BSP_HOST.lock().pit.tsc_hz();
                emulate_linux_cpuid(leaf, subleaf, tsc_hz)
            } else {
                let host = core::arch::x86_64::__cpuid_count(leaf, subleaf);
                CpuidResult {
                    eax: host.eax,
                    ebx: host.ebx,
                    ecx: host.ecx,
                    edx: host.edx,
                }
            };
            frame.rax = result.eax as u64;
            frame.rbx = result.ebx as u64;
            frame.rcx = result.ecx as u64;
            frame.rdx = result.edx as u64;
            if active_guest == GuestKind::Smoke {
                SMOKE_CPUID_SEEN.store(true, Ordering::Release);
            }
            if advance_guest_rip_by(ctx.guest_rip, ctx.instruction_len).is_err() {
                record_exit_advance_failure(active_guest);
                return VmExitAction::Stop;
            }
            if active_guest != GuestKind::Linux || LINUX_GUEST_DEBUG {
                crate::serial_println!(
                    "[HYP] VM-exit CPUID guest={:?} rip={:#x} leaf={:#x} subleaf={:#x} -> eax={:#x} ebx={:#x} ecx={:#x} edx={:#x}",
                    active_guest,
                    ctx.guest_rip,
                    leaf,
                    subleaf,
                    result.eax,
                    result.ebx,
                    result.ecx,
                    result.edx
                );
            }
            VmExitAction::Resume
        }
        EXIT_REASON_IO_INSTRUCTION => handle_port_io_exit(frame, &ctx, active_guest),
        EXIT_REASON_EPT_VIOLATION => {
            crate::serial_println!(
                "[HYP] VM-exit EPT violation guest={:?} rip={:#x} gpa={:#x} qual={:#x} len={}",
                active_guest,
                ctx.guest_rip,
                ctx.guest_physical_address,
                ctx.qualification,
                ctx.instruction_len
            );
            match active_guest {
                GuestKind::Smoke => {
                    SMOKE_EPT_VIOLATION_SEEN.store(true, Ordering::Release);
                    if ctx.instruction_len == 0
                        || ctx.guest_physical_address != SMOKE_GPA_UNMAPPED_READ
                    {
                        SMOKE_FAILURE_REASON.store(SMOKE_FAIL_BAD_EPT_LEN, Ordering::Release);
                        return VmExitAction::Stop;
                    }
                    frame.rax &= !0xff;
                    if advance_guest_rip_by(ctx.guest_rip, ctx.instruction_len).is_err() {
                        SMOKE_FAILURE_REASON.store(SMOKE_FAIL_UNKNOWN_EXIT, Ordering::Release);
                        return VmExitAction::Stop;
                    }
                    VmExitAction::Resume
                }
                GuestKind::Linux => {
                    let ram_bytes = {
                        let state = BSP_HOST.lock();
                        state
                            .linux_guest
                            .as_ref()
                            .map(|guest| guest.layout.ram_bytes)
                            .unwrap_or(0)
                    };
                    if ctx.guest_physical_address >= ram_bytes {
                        crate::serial_println!(
                            "[VM][LINUX] EPT denied outside GuestMemory: gpa={:#x} ram={:#x}",
                            ctx.guest_physical_address,
                            ram_bytes
                        );
                    } else {
                        crate::serial_println!(
                            "[VM][LINUX] unexpected EPT violation inside GuestMemory: gpa={:#x}",
                            ctx.guest_physical_address
                        );
                    }
                    LINUX_FAILURE_REASON.store(LINUX_FAIL_BAD_EPT, Ordering::Release);
                    VmExitAction::Stop
                }
                GuestKind::None => {
                    SMOKE_FAILURE_REASON.store(SMOKE_FAIL_BAD_EPT_LEN, Ordering::Release);
                    VmExitAction::Stop
                }
            }
        }
        EXIT_REASON_HLT => {
            if active_guest == GuestKind::Smoke {
                SMOKE_HLT_SEEN.store(true, Ordering::Release);
                crate::serial_println!(
                    "[HYP] VM-exit HLT guest={:?} rip={:#x}",
                    active_guest,
                    ctx.guest_rip
                );
                VmExitAction::Stop
            } else if active_guest == GuestKind::Linux {
                LINUX_HLT_SEEN.store(true, Ordering::Release);
                // Lane04 accumulator-PIT: the hlt arm now parks the vCPU
                // in a bounded host wait until a real PIC wake exists —
                // `vmx_linux_hlt_exit` shares `hlt_wake_decision` with
                // the SVM backend (IRQ0 = owed wall-clock ticks, injected
                // at the Resume boundary; COM2 = transport bytes).
                vmx_linux_hlt_exit(&ctx)
            } else {
                crate::serial_println!(
                    "[HYP] VM-exit HLT guest={:?} rip={:#x}",
                    active_guest,
                    ctx.guest_rip
                );
                VmExitAction::Stop
            }
        }
        EXIT_REASON_RDMSR | EXIT_REASON_WRMSR => {
            if active_guest == GuestKind::Linux {
                // Return as a tail value (not `return`) so the
                // Resume-boundary IRQ4 injection below still sees it.
                handle_linux_msr_exit(frame, &ctx)
            } else {
                crate::serial_println!(
                    "[HYP] VM-exit MSR guest={:?} reason={} rcx={:#x} rip={:#x}",
                    active_guest,
                    ctx.basic_reason,
                    frame.rcx,
                    ctx.guest_rip
                );
                SMOKE_FAILURE_REASON.store(SMOKE_FAIL_UNKNOWN_EXIT, Ordering::Release);
                VmExitAction::Stop
            }
        }
        _ => {
            crate::serial_println!(
                "[HYP] VM-exit unknown guest={:?} reason={:#x} qual={:#x} rip={:#x}",
                active_guest,
                ctx.reason,
                ctx.qualification,
                ctx.guest_rip
            );
            if active_guest == GuestKind::Linux {
                LINUX_FAILURE_REASON.store(LINUX_FAIL_UNKNOWN_EXIT, Ordering::Release);
            } else {
                SMOKE_FAILURE_REASON.store(SMOKE_FAIL_UNKNOWN_EXIT, Ordering::Release);
            }
            VmExitAction::Stop
        }
    };

    // Lane04: on every Resume boundary — the VM-entry counterpart of
    // the SVM per-VMRUN sequence — first drain the machine's physical
    // COM2 into the emulated transport ring (so a fresh byte earns an
    // IRQ3 this entry), then deliver pending PIC interrupts as
    // level-triggered injections (COM1 IRQ4 / COM2 IRQ3 / the hlt
    // timer-wake's IRQ0). Unlike the VMCB's EVENTINJ, the VM-entry
    // interruption-information field persists in the VMCS, so the
    // injector clears it explicitly whenever nothing is being injected.
    if action == VmExitAction::Resume && active_guest == GuestKind::Linux {
        drain_host_com2_vmx();
        drain_console_com1_vmx();
        if BSP_HOST.lock().console_detach {
            return VmExitAction::Stop;
        }
        maybe_inject_uart_irqs_vmx();
    }
    action
}

/// Handles a Linux-guest HLT exit — the VMX half of the lane04
/// accumulator-PIT wake policy, sharing `hlt_wake_decision` with the
/// SVM backend's `svm_linux_hlt_exit`.
///
/// Calibrated (normal) path: the hlt is a real sleep-until-IRQ, so the
/// host parks the vCPU in a bounded wait — draining the COM2 transport
/// and advancing the tick accumulator until a PIC wake condition
/// exists. No injection happens here either: the Resume-boundary
/// injector delivers IRQ3/IRQ0 from the same pending predicates. A
/// deadline expiry with no wakeable PIC source keeps the audited
/// halt-forever contract: the run stops.
///
/// Uncalibrated path: the verbatim pre-fix semantics — COM2 wake, then
/// `timer_wake_pending` for the boundary injector's legacy IRQ0
/// candidate.
fn vmx_linux_hlt_exit(ctx: &VmExitContext) -> VmExitAction {
    use super::pit_accum::{HltWake, hlt_wake_decision};
    use crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc;

    let interrupts_enabled = {
        let rflags = unsafe { vmread(VMCS_GUEST_RFLAGS) }.unwrap_or(0);
        (rflags & (1 << 9)) != 0
    };

    if !BSP_HOST.lock().pit.calibrated() {
        // Legacy semantics (SVM parity): a halted guest resumes past
        // the instruction when a wake source exists — the COM2
        // transport first, then `timer_wake_pending` for the boundary
        // injector's lowest-priority IRQ0 candidate.
        let mut state = BSP_HOST.lock();
        let irq3_unmasked = (state.linux_pio.pic1_mask & (1 << 3)) == 0;
        let irq0_unmasked = (state.linux_pio.pic1_mask & 1) == 0;
        let com2_wake =
            state.uart2.inner.irq_pending() && interrupts_enabled && irq3_unmasked;
        let timer_wake = interrupts_enabled
            && irq0_unmasked
            && state.linux_pio.pit_ch0_programmed;
        if com2_wake {
            let vector = state.linux_pio.pic1_base.wrapping_add(3);
            crate::serial_println!(
                "[VM][LINUX][HLT] wake by COM2 irq3 vector={:#x}",
                vector
            );
        } else if timer_wake {
            let vector = state.linux_pio.pic1_base;
            crate::serial_println!("[IRQ] inject irq=0 vector={:#x}", vector);
            crate::serial_println!("[HLT] wake by timer irq");
            state.timer_wake_pending = true;
        }
        if com2_wake || timer_wake {
            if ctx.instruction_len == 0
                || advance_guest_rip_by(ctx.guest_rip, ctx.instruction_len).is_err()
            {
                record_exit_advance_failure(GuestKind::Linux);
                return VmExitAction::Stop;
            }
            return VmExitAction::Resume;
        }
        crate::serial_println!(
            "[HYP] VM-exit HLT guest={:?} rip={:#x} (no wake source)",
            GuestKind::Linux,
            ctx.guest_rip
        );
        return VmExitAction::Stop;
    }

    // Bounded host wait: the hlt sleeps until the next real wake — an
    // owed PIT tick (wall-clock) or a COM2 transport byte. The window
    // is the accumulator's exact next-tick deadline (+ slack) while
    // armed, a fixed ~25 ms probe otherwise; a never-wakeable halt
    // resolves on expiry. Mask/IF can't change while the guest is
    // halted — only the pending sources refresh inside the loop, so
    // they are read under a fresh BSP_HOST acquisition each pass.
    let wait_end = {
        let state = BSP_HOST.lock();
        read_ordered_tsc().saturating_add(state.pit.hlt_wait_cycles().unwrap_or(0))
    };
    let wake = loop {
        let decision = {
            let mut state = BSP_HOST.lock();
            drain_host_com2_locked(&mut state);
            drain_console_com1_locked(&mut state);
            if state.console_detach {
                crate::serial_println!("[VM][LINUX][HLT] console detach (~.) — run ends");
                return VmExitAction::Stop;
            }
            state.pit.advance(read_ordered_tsc());
            hlt_wake_decision(
                interrupts_enabled,
                (state.linux_pio.pic1_mask & 1) == 0,
                (state.linux_pio.pic1_mask & (1 << 3)) == 0,
                state.uart2.inner.irq_pending(),
                state.pit.pending() > 0,
                state.pit.armed(),
                read_ordered_tsc() >= wait_end,
            )
        };
        match decision {
            HltWake::Wait => {
                core::hint::spin_loop();
            }
            other => break other,
        }
    };

    match wake {
        HltWake::Com2Byte => {
            let vector = {
                let state = BSP_HOST.lock();
                state.linux_pio.pic1_base.wrapping_add(3)
            };
            crate::serial_println!(
                "[VM][LINUX][HLT] wake by COM2 irq3 vector={:#x}",
                vector
            );
        }
        HltWake::TimerTick => {
            crate::serial_println!("[VM][LINUX][HLT] wake by timer irq");
        }
        HltWake::DeadlineResume => {
            crate::serial_println!(
                "[VM][LINUX][HLT] wait deadline passed armed; resume rip={:#x}",
                ctx.guest_rip
            );
        }
        HltWake::DeadlineStop => {
            crate::serial_println!(
                "[HYP] VM-exit HLT guest={:?} rip={:#x} (no wake source)",
                GuestKind::Linux,
                ctx.guest_rip
            );
            return VmExitAction::Stop;
        }
        HltWake::Wait => unreachable!("wait loop only exits on a terminal decision"),
    }
    if ctx.instruction_len == 0
        || advance_guest_rip_by(ctx.guest_rip, ctx.instruction_len).is_err()
    {
        record_exit_advance_failure(GuestKind::Linux);
        return VmExitAction::Stop;
    }
    VmExitAction::Resume
}

/// Drains the machine's physical COM2 (QEMU's second `-serial` backend)
/// into the emulated COM2's transport ring. Polled once per Resume
/// boundary — cheap `inb` on LSR.DR — and skipped entirely when the
/// port probe at guest launch found no second backend. Bounded per
/// boundary so a flooded socket can't starve the exit loop. Each
/// enqueued byte counts as session liveness, same as SVM's drain.
fn drain_host_com2_vmx() {
    let mut state = BSP_HOST.lock();
    drain_host_com2_locked(&mut state);
}

/// The drain body for callers already holding `BSP_HOST` — used by the
/// HLT arm's bounded wait loop, which refreshes the transport ring
/// while parking the vCPU. Same bounded 64-byte budget per poll.
fn drain_host_com2_locked(state: &mut VmxHost) {
    if !state.uart2.host_present {
        return;
    }
    let transport = crate::serial::SERIAL2.lock();
    let mut drained = 0u32;
    while drained < 64 {
        match transport.try_read() {
            Some(byte) => {
                if state.uart2.inner.push_rx(byte) {
                    touch_com2_activity_vmx();
                }
                drained += 1;
            }
            None => break,
        }
    }
}

/// Lane-04 console-mode host→guest path (`SYS_GUEST_RUN` armed):
/// drains the operator's own COM1 wire through the BOL-tracked `~.`
/// escape parser into the emulated COM2's transport ring — the VMX
/// mirror of SVM's `drain_console_com1`. Same 64-byte bound; while
/// armed the telemetry flag keeps init's polled COM1 input driver from
/// splitting the stream. A completed `~.` sets `console_detach` — the
/// caller ends the run at this boundary.
fn drain_console_com1_locked(state: &mut VmxHost) {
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
                    let decision = state.console_escape.feed(byte);
                    let mut i = 0usize;
                    while i < decision.emit_len {
                        if state.uart2.inner.push_rx(decision.emit[i]) {
                            touch_com2_activity_vmx();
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

/// The boundary-callable half: acquires `BSP_HOST` for the Resume-path
/// drain, mirroring `drain_host_com2_vmx`.
fn drain_console_com1_vmx() {
    let mut state = BSP_HOST.lock();
    drain_console_com1_locked(&mut state);
}

/// COM2 liveness heartbeat for the interactive session: guest port
/// access or an enqueued host→guest byte pushes the quiet deadline
/// forward. No-op before the session marker — pre-session COM2 touches
/// (the 8250 boot-time autoconfig probes every legacy port) must not
/// imply a session exists. SVM `touch_com2_activity` parity.
fn touch_com2_activity_vmx() {
    if LINUX_SESSION_ARMED.load(Ordering::Acquire) {
        LINUX_SESSION_IDLE_DEADLINE.store(
            LINUX_VMEXIT_COUNT
                .load(Ordering::Acquire)
                .saturating_add(LINUX_SESSION_QUIET_EXITS),
            Ordering::Release,
        );
    }
}

/// Delivers pending PIC interrupts to the Linux guest as level-triggered
/// injections at a Resume boundary — the combined COM1 (IRQ4) / COM2
/// (IRQ3) / hlt-timer (IRQ0) injector, the VMX counterpart of SVM's
/// `maybe_inject_com1_irq` + `maybe_inject_com2_irq` + the hlt path's
/// direct EVENTINJ write.
///
/// Candidate order mirrors the SVM write order exactly: COM1 evaluates
/// first, COM2 second and wins a same-entry collision (SVM's second
/// EVENTINJ write lands last), and the timer IRQ0 — offered only right
/// after a halted guest chose the timer-wake path — loses to both,
/// exactly as SVM's next-boundary UART writes overwrite the hlt
/// injection. Deliverability gates: `RFLAGS.IF` set, no interruptibility
/// blocking (STI/MOV-SS shadow — an injected external interrupt is not
/// deliverable there and can fault the entry on real silicon), and the
/// PIC1 line unmasked. The pure decision lives in
/// `uart16550_com2` where host tests exercise it.
///
/// `VM_ENTRY_INTR_INFO` is written on every Resume boundary (inject
/// value or 0): the field persists in the VMCS, so a stale valid bit
/// must never be left behind.
fn maybe_inject_uart_irqs_vmx() {
    let mut state = BSP_HOST.lock();
    // Accumulator-PIT: fold host-TSC elapsed since the last entry into
    // owed guest ticks — jiffies track wall clock, not exit count
    // (docs/lane04-guest-timer-jitter-audit.md). Runs at every Resume
    // boundary so a busy (never-hlt) guest accrues time too.
    state
        .pit
        .advance(crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc());
    let interrupts_enabled = {
        let rflags = unsafe { vmread(VMCS_GUEST_RFLAGS) }.unwrap_or(0);
        (rflags & (1 << 9)) != 0
    };
    let blocking = {
        let intr_state = unsafe { vmread(VMCS_GUEST_INTERRUPTIBILITY) }.unwrap_or(0);
        (intr_state & 0x3) != 0
    };
    let deliverable = interrupts_enabled && !blocking;

    let com1 = super::uart16550_com2::vmx_level_irq_entry(
        state.uart.irq_pending(),
        state.uart.irq_asserted,
        deliverable && (state.linux_pio.pic1_mask & (1 << 4)) == 0,
        state.linux_pio.pic1_base.wrapping_add(4),
    );
    let com2 = super::uart16550_com2::vmx_level_irq_entry(
        state.uart2.inner.irq_pending(),
        state.uart2.inner.irq_asserted,
        deliverable && (state.linux_pio.pic1_mask & (1 << 3)) == 0,
        state.linux_pio.pic1_base.wrapping_add(3),
    );
    // Accumulator-PIT IRQ0 rides below both UARTs — the same "loses a
    // same-entry collision" precedence SVM's write order produces —
    // but the loss is bounded to one boundary: `pit_deferred` arms when
    // a UART injection wins while a tick is deliverable, and the next
    // boundary gives the tick the slot first. Without the bound a
    // continuously-asserted UART source (IER.THRI level-pending while
    // THR is empty — normal once the guest's tty driver arms TX
    // interrupts) claims every boundary and jiffies freeze.
    //
    // Level semantics live in the accumulator: `injectable` is false
    // while a previous IRQ0 awaits the guest's PIC EOI, so a blocked or
    // busy guest accumulates owed ticks instead of dropping or
    // queue-bombing them. Undeliverable now (IF=0, masked,
    // interruptibility shadow) leaves the tick owed for the next
    // boundary.
    let pit_candidate = state.pit.injectable()
        && deliverable
        && (state.linux_pio.pic1_mask & 1) == 0;
    let mut intr_info = if state.pit_deferred && pit_candidate {
        // Starve-break boundary: tick first, UARTs only if it can't go.
        0
    } else {
        super::uart16550_com2::vmx_uart_irq_entry(com1, com2)
    };
    state.pit_deferred = false;
    if intr_info == 0 && pit_candidate {
        intr_info = super::uart16550_com2::vmx_external_irq_info(state.linux_pio.pic1_base);
        state.pit.note_inject();
        crate::serial_println!(
            "[VM][PIT] inject irq0 vector={:#x} pending={} injected={}",
            state.linux_pio.pic1_base,
            state.pit.pending(),
            state.pit.injected
        );
    } else if intr_info != 0 && pit_candidate {
        // An owed tick lost this collision — it takes priority at the
        // next boundary rather than starving behind a
        // continuously-asserted UART line.
        state.pit_deferred = true;
    }
    // The deferred-tick path skipped the UART candidates: if the tick
    // didn't land either (the interrupt window can close between
    // candidate evaluation and the write), fall back to them.
    if intr_info == 0 {
        intr_info = super::uart16550_com2::vmx_uart_irq_entry(com1, com2);
    }

    // Legacy (uncalibrated) one-tick-per-hlt wake: only reached when the
    // accumulator found no TSC reference at launch.
    if intr_info == 0 && state.timer_wake_pending && deliverable {
        intr_info = super::uart16550_com2::vmx_external_irq_info(state.linux_pio.pic1_base);
    }
    state.timer_wake_pending = false;

    if unsafe { vmwrite(VMCS_CTRL_VM_ENTRY_INTR_INFO, intr_info) }.is_err() {
        return;
    }
    state.uart.irq_asserted = com1.1;
    state.uart2.inner.irq_asserted = com2.1;
    if com2.0 != 0 {
        crate::serial_println!(
            "[VM][UART2] inject COM2 irq3 vector={:#x}",
            com2.0 & 0xff
        );
    } else if com1.0 != 0 {
        crate::serial_println!(
            "[VM][UART] inject COM1 irq4 vector={:#x}",
            com1.0 & 0xff
        );
    }
}

fn handle_port_io_exit(
    frame: &mut VmExitFrame,
    ctx: &VmExitContext,
    active_guest: GuestKind,
) -> VmExitAction {
    let Ok(io) = PortIoExit::decode(ctx) else {
        crate::serial_println!(
            "[HYP] VM-exit bad IO qualification guest={:?} rip={:#x} qual={:#x}",
            active_guest,
            ctx.guest_rip,
            ctx.qualification
        );
        record_bad_io(active_guest);
        return VmExitAction::Stop;
    };

    if ctx.instruction_len == 0 || io.is_string || io.is_rep {
        crate::serial_println!(
            "[HYP] VM-exit unsupported IO guest={:?} rip={:#x} port={:#x} size={} string={} rep={} qual={:#x}",
            active_guest,
            ctx.guest_rip,
            io.port,
            io.size,
            io.is_string,
            io.is_rep,
            ctx.qualification
        );
        record_bad_io(active_guest);
        return VmExitAction::Stop;
    }

    if active_guest == GuestKind::Linux && LINUX_GUEST_DEBUG {
        crate::serial_println!(
            "[VM][LINUX][DBG] IO {} port={:#x} size={} value={:#x} rip={:#x}",
            if io.is_input { "in" } else { "out" },
            io.port,
            io.size,
            io.value_from_rax(frame.rax),
            ctx.guest_rip
        );
    }

    let mut stop_after_emulation = false;
    match io.port {
        SMOKE_IO_PORT if !io.is_input && io.size == 1 => {
            if active_guest == GuestKind::Smoke {
                SMOKE_IO_SEEN.store(true, Ordering::Release);
            }
            crate::serial_println!(
                "[HYP] VM-exit IO debugcon out value={:#x}",
                io.value_from_rax(frame.rax)
            );
        }
        UART_COM1_BASE..=UART_COM1_LAST if io.size == 1 => {
            let offset = io.port - UART_COM1_BASE;
            let mut state = BSP_HOST.lock();
            if io.is_input {
                let value = state.uart.read(offset);
                io.write_rax(&mut frame.rax, value as u32);
            } else {
                let value = io.value_from_rax(frame.rax) as u8;
                let had_output = state.uart.has_output();
                let event = state.uart.write(offset, value);
                if active_guest == GuestKind::Linux {
                    if event.byte_emitted {
                        LINUX_UART_BYTE_COUNT.fetch_add(1, Ordering::AcqRel);
                    }
                    if event.line_flushed {
                        LINUX_UART_LINE_COUNT.fetch_add(1, Ordering::AcqRel);
                    }
                    if event.linux_version_seen {
                        LINUX_VERSION_SEEN.store(true, Ordering::Release);
                    }
                    if event.init_reached {
                        LINUX_INIT_REACHED.store(true, Ordering::Release);
                        LINUX_INIT_EXIT_COUNT
                            .store(LINUX_VMEXIT_COUNT.load(Ordering::Acquire), Ordering::Release);
                        crate::serial_println!("[VM][LINUX] /init marker reached via UART");
                    }
                    if event.userspace_seen {
                        LINUX_USERSPACE_SEEN.store(true, Ordering::Release);
                        LINUX_USERSPACE_EXIT_COUNT
                            .store(LINUX_VMEXIT_COUNT.load(Ordering::Acquire), Ordering::Release);
                        crate::serial_println!(
                            "[VM][LINUX] userspace marker reached via UART"
                        );
                    }
                    if event.payload_done_seen {
                        LINUX_PAYLOAD_DONE_SEEN.store(true, Ordering::Release);
                        LINUX_PAYLOAD_DONE_EXIT_COUNT
                            .store(LINUX_VMEXIT_COUNT.load(Ordering::Acquire), Ordering::Release);
                        crate::serial_println!(
                            "[VM][LINUX] payload sequence marker reached via UART"
                        );
                    }
                    if event.panic_seen {
                        LINUX_GUEST_PANIC_SEEN.store(true, Ordering::Release);
                        crate::serial_println!("[VM][LINUX] panic/oops marker seen via UART");
                        stop_after_emulation = true;
                    }
                    if event.shell_session_open
                        && !LINUX_SESSION_ARMED.swap(true, Ordering::AcqRel)
                    {
                        let count = LINUX_VMEXIT_COUNT.load(Ordering::Acquire);
                        LINUX_SESSION_IDLE_DEADLINE.store(
                            count.saturating_add(LINUX_SESSION_QUIET_EXITS),
                            Ordering::Release,
                        );
                        LINUX_SESSION_MAX_EXIT.store(
                            count.saturating_add(LINUX_SESSION_MAX_EXITS),
                            Ordering::Release,
                        );
                        crate::serial_println!(
                            "[VM][LINUX] interactive session marker — COM2 session budget armed (max+{} quiet={})",
                            LINUX_SESSION_MAX_EXITS,
                            LINUX_SESSION_QUIET_EXITS
                        );
                    }
                }
                if active_guest == GuestKind::Linux && !had_output && state.uart.has_output() {
                    LINUX_UART_SEEN.store(true, Ordering::Release);
                    crate::serial_println!("[VM][UART][first-byte] {:#04x}", value);
                }
            }
        }
        UART_COM2_BASE..=UART_COM2_LAST if io.size == 1 => {
            // COM2 — the lane04 interactive transport. Any guest access
            // (autoconfig probe, termios setup, shell I/O) counts as
            // session liveness once the session marker has armed —
            // SVM dispatch parity.
            if active_guest == GuestKind::Linux {
                touch_com2_activity_vmx();
            }
            let offset = io.port - UART_COM2_BASE;
            let mut state = BSP_HOST.lock();
            if io.is_input {
                let value = state.uart2.read(offset);
                io.write_rax(&mut frame.rax, value as u32);
            } else {
                let value = io.value_from_rax(frame.rax) as u8;
                state.uart2.write(offset, value);
            }
        }
        0x3e8..=0x3ef | 0x2e8..=0x2ef if io.size == 1 => {
            // COM3/COM4-ish probe window — same dummy as the SVM model:
            // the 8250 autoconfig scans every legacy port, so reads get
            // "no interrupt, no data" and writes are dropped. Without
            // this stub the probe would kill the run before ttyS1 opens.
            let base = io.port & 0xfff8;
            let offset = io.port & 0x0007;
            if io.is_input {
                let val = match offset {
                    UART_IIR_FCR => UART_IIR_NO_INTERRUPT,
                    UART_LSR_OFFSET => 0,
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
            // POST-delay + DMA page-register window — same stub as the
            // SVM model: reads return 0, writes dropped.
            if io.is_input {
                io.write_rax(&mut frame.rax, 0);
            }
        }
        _ if active_guest == GuestKind::Linux && emulate_linux_pio(&io, frame) => {
            // Minimal early-boot PIO stub; this never touches host hardware.
        }
        _ => {
            crate::serial_println!(
                "[HYP] VM-exit unknown IO guest={:?} rip={:#x} port={:#x} in={} size={} qual={:#x}",
                active_guest,
                ctx.guest_rip,
                io.port,
                io.is_input,
                io.size,
                ctx.qualification
            );
            if active_guest == GuestKind::Linux {
                record_first_marker(&LINUX_FIRST_UNSUPPORTED_PORT, io.port as u64);
            }
            record_bad_io(active_guest);
            return VmExitAction::Stop;
        }
    }

    if advance_guest_rip_by(ctx.guest_rip, ctx.instruction_len).is_err() {
        record_exit_advance_failure(active_guest);
        return VmExitAction::Stop;
    }
    if stop_after_emulation {
        VmExitAction::Stop
    } else {
        VmExitAction::Resume
    }
}

fn record_bad_io(active_guest: GuestKind) {
    if active_guest == GuestKind::Linux {
        LINUX_FAILURE_REASON.store(LINUX_FAIL_BAD_IO, Ordering::Release);
    } else {
        SMOKE_FAILURE_REASON.store(SMOKE_FAIL_BAD_IO, Ordering::Release);
    }
}

fn record_exit_advance_failure(active_guest: GuestKind) {
    if active_guest == GuestKind::Linux {
        LINUX_FAILURE_REASON.store(LINUX_FAIL_UNKNOWN_EXIT, Ordering::Release);
    } else {
        SMOKE_FAILURE_REASON.store(SMOKE_FAIL_UNKNOWN_EXIT, Ordering::Release);
    }
}

#[unsafe(naked)]
pub unsafe extern "C" fn vmexit_stub() {
    // INVARIANT: the push block below must stay in lock-step with the
    // VmExitFrame field order — the LAST push (r15) lands at the lowest
    // address, so the struct declares r15 first. The handler receives the
    // block as `rdi = rsp`.
    core::arch::naked_asm!(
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

#[unsafe(naked)]
unsafe extern "C" fn vmlaunch_entry() -> u64 {
    core::arch::naked_asm!(
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov qword ptr [rip + {return_rsp}], rsp",
        "xor eax, eax",
        "xor ebx, ebx",
        "xor ecx, ecx",
        "xor edx, edx",
        "xor esi, esi",
        "xor edi, edi",
        "xor ebp, ebp",
        "xor r8d, r8d",
        "xor r9d, r9d",
        "xor r10d, r10d",
        "xor r11d, r11d",
        "xor r12d, r12d",
        "xor r13d, r13d",
        "xor r14d, r14d",
        "xor r15d, r15d",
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

#[unsafe(naked)]
unsafe extern "C" fn vmlaunch_linux_entry(_boot_params_gpa: u64) -> u64 {
    core::arch::naked_asm!(
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov qword ptr [rip + {return_rsp}], rsp",
        "mov r12, rdi",
        "xor eax, eax",
        "xor ebx, ebx",
        "xor ecx, ecx",
        "xor edx, edx",
        "xor ebp, ebp",
        "xor r8d, r8d",
        "xor r9d, r9d",
        "xor r10d, r10d",
        "xor r11d, r11d",
        "xor r13d, r13d",
        "xor r14d, r14d",
        "xor r15d, r15d",
        "mov esi, r12d",
        "mov edi, r12d",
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
    let error = unsafe { vm_instruction_error() };
    crate::serial_println!(
        "[HYP] vmresume failed flag={} vm_instruction_error={:#x}",
        failed,
        error
    );
    panic!("[HYP] vmresume failed");
}

fn vmxoff_bsp() -> Result<(), VmxError> {
    // F-E3-2 (PLAN-PHASE9 9.3): every launch path reaches this teardown —
    // restore the kernel GS base the cycle saved (no-op when unsaved).
    restore_kernel_gs_base_after_launch();
    let mut state = BSP_HOST.lock();
    if !state.vmxon_active {
        return Ok(());
    }
    unsafe { vmxoff_instruction()? };
    state.vmxon_active = false;
    state.current_vmcs = false;
    state.active_guest = GuestKind::None;
    state.linux_guest = None;
    state.ept = None;
    state.guest_code = None;
    state.vmcs = None;
    state.vmx_stack = None;
    // §2.1: the bitmap pages die with the loaded VMCS that named them —
    // freed only after `vmxoff` (no session can consult them now).
    state.intercepts = None;
    state.vmxon = None;
    state.uart.reset();
    state.uart2.reset();
    // Console-mode teardown: disarm the COM1 drain + `~.` parser so a
    // stale flag can't leak into the next launch (uart2.reset already
    // cleared the mirror).
    state.console_mode = false;
    state.console_detach = false;
    state.console_escape = super::uart16550_com2::GuestEscape::new();
    state.timer_wake_pending = false;
    state.pit.reset();
    state.pit_deferred = false;
    state.linux_msrs.reset();
    state.linux_pio.reset();
    restore_bsp_controls_locked(&mut state);
    crate::serial_println!("[HYP] VMXOFF ok");
    Ok(())
}

fn restore_bsp_controls_locked(state: &mut VmxHost) {
    if state.saved_controls {
        unsafe {
            write_cr4(state.original_cr4);
            write_cr0(state.original_cr0);
        }
        state.saved_controls = false;
    }
}

fn advance_guest_rip() -> Result<(), VmxError> {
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
    unsafe { vmwrite_checked(VMCS_GUEST_RIP, new_rip, "guest_rip_advance") }
}

fn control_msr(caps: VmxCapabilities, true_msr: u32, legacy_msr: u32) -> u32 {
    if caps.true_controls {
        true_msr
    } else {
        legacy_msr
    }
}

fn adjust_control(name: &'static str, msr: u32, desired: u32) -> Result<u32, VmxError> {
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
        let _ = PMM.lock().free(phys, 0);
        return Err(VmxError::OutOfMemory(kind));
    }
    let virt = match phys.as_u64().checked_add(DIRECT_MAP_OFFSET) {
        Some(v) => v,
        None => {
            let _ = PMM.lock().free(phys, 0);
            return Err(VmxError::OutOfMemory(kind));
        }
    };
    unsafe {
        core::ptr::write_bytes(virt as *mut u8, 0, PAGE_SIZE as usize);
    }
    Ok(phys)
}

unsafe fn table_mut(phys: PhysAddr) -> &'static mut [u64; 512] {
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .expect("table_mut: phys + DIRECT_MAP_OFFSET overflow");
    unsafe { &mut *(virt as *mut [u64; 512]) }
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

#[repr(C, packed)]
struct DescriptorTablePointer {
    _limit: u16,
    base: u64,
}

unsafe fn sgdt() -> DescriptorTablePointer {
    let mut ptr = DescriptorTablePointer { _limit: 0, base: 0 };
    unsafe {
        asm!("sgdt [{}]", in(reg) &mut ptr, options(nostack, preserves_flags));
    }
    ptr
}

unsafe fn sidt() -> DescriptorTablePointer {
    let mut ptr = DescriptorTablePointer { _limit: 0, base: 0 };
    unsafe {
        asm!("sidt [{}]", in(reg) &mut ptr, options(nostack, preserves_flags));
    }
    ptr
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

unsafe fn read_cr0() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr0", out(reg) value, options(nomem, nostack));
    }
    value
}

unsafe fn write_cr0(value: u64) {
    unsafe {
        asm!("mov cr0, {}", in(reg) value, options(nostack));
    }
}

unsafe fn read_cr3() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr3", out(reg) value, options(nomem, nostack));
    }
    value
}

unsafe fn read_cr4() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr4", out(reg) value, options(nomem, nostack));
    }
    value
}

unsafe fn write_cr4(value: u64) {
    unsafe {
        asm!("mov cr4, {}", in(reg) value, options(nostack));
    }
}

unsafe fn vmxon_instruction(phys: u64) -> Result<(), VmxError> {
    let failed: u8;
    let operand = phys;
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

unsafe fn vmxoff_instruction() -> Result<(), VmxError> {
    let failed: u8;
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
            error: unsafe { vm_instruction_error() },
        });
    }
    Ok(())
}

pub(crate) unsafe fn vmclear_instruction(phys: u64) -> Result<(), VmxError> {
    let failed: u8;
    let operand = phys;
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

/// §9.5/lane04: execute `INVEPT` for a retired EPTP.
///
/// `ty` is the [`InveptType`] encoding (1 = single-context — the chosen
/// form, the descriptor names exactly the retiring EPTP; 2 = all-context
/// — the recorded fallback). The descriptor is the architected 128-bit
/// operand `{EPTP, reserved=0}` (SDM Vol. 3C §28.3.3.1 / INVEPT): the
/// high qword must be zero.
///
/// Unlike `vmclear`, INVEPT does **not** require the executing CPU to be
/// in VMX operation — it is legal in VMX root operation and outside VMX
/// operation entirely (only VMX non-root execution VM-fails). That is
/// what makes the §9.5 doorbell safe: a remote CPU in the flush set
/// executes this in its IPI handler without any VMXON bookkeeping on the
/// teardown side. Executed on each CPU of the run-history mask because
/// EPT-derived translations are cached per logical processor.
///
/// # Safety
/// `eptp` must be the EPTP value the retiring `Ept` carried (the same
/// `ept.eptp()` the VMCS field was written with); the instruction is
/// privileged and faults outside the kernel's CPL-0/VMX context.
pub(crate) unsafe fn invept_instruction(ty: InveptType, eptp: u64) -> Result<(), VmxError> {
    let failed: u8;
    #[repr(align(16))]
    struct InveptDescriptor {
        eptp: u64,
        reserved: u64,
    }
    let descriptor = InveptDescriptor { eptp, reserved: 0 };
    unsafe {
        asm!(
            "invept {ty}, [{descriptor}]",
            "setna {failed}",
            ty = in(reg) ty.as_u64(),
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

unsafe fn vmptrld_instruction(phys: u64) -> Result<(), VmxError> {
    let failed: u8;
    let operand = phys;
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

unsafe fn vmwrite(field: u64, value: u64) -> Result<(), VmxError> {
    let failed: u8;
    unsafe {
        asm!(
            "vmwrite {value}, {field}",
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
            error: unsafe { vm_instruction_error() },
        });
    }
    Ok(())
}

unsafe fn vmread(field: u64) -> Result<u64, VmxError> {
    let value: u64;
    let failed: u8;
    unsafe {
        asm!(
            "vmread {field}, {value}",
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

unsafe fn vmwrite_checked(field: u64, value: u64, name: &'static str) -> Result<(), VmxError> {
    unsafe {
        vmwrite(field, value)?;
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

unsafe fn vm_instruction_error() -> u64 {
    unsafe { vmread(VMCS_RO_VM_INSTRUCTION_ERROR).unwrap_or(0xffff_ffff) }
}
