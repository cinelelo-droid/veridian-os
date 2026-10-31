//! # Task State Segment (TSS)
//!
//! The TSS is critical in x86_64 for two purposes:
//! 1. **RSP0**: The stack pointer loaded when transitioning from Ring 3 → Ring 0.
//! 2. **IST (Interrupt Stack Table)**: Up to 7 dedicated stacks for specific interrupt handlers.
//!
//! To prevent stack sharing and corruption between multiple cores, TSS and IST stacks are allocated per-core.

/// USABLE size of each IST/kernel transition stack: 16 KiB (4 pages).
///
/// Every stack lives in a `GuardedStack` slot whose first 4 KiB is
/// unmapped by `mm::stack_guard::install` — an IST underflow (the classic
/// DF-handler + nested-NMI overflow case) now faults on its own guard
/// instead of silently corrupting the neighbouring IST stack's frame.
/// With APs online this matters on EVERY core: the DF/NMI stacks are
/// live per-CPU, and an AP-side IST underflow previously had no tripwire
/// at all. 16 KiB usable is ~4x the measured handler chain (ISR stub
/// pushes ~120 B + handler + serial banner ≈ 1–2 KiB), and NMI/DF/MC each
/// own a separate stack, so the worst case is one handler frame per stack
/// (an NMI inside the DF handler runs on the NMI stack, not the DF stack;
/// a nested NMI is hardware-blocked until IRET).
const IST_STACK_SIZE: usize = 4096 * 4;

/// Slot layout for every per-core transition stack: `[4 KiB guard][16 KiB
/// usable]`. `align(4096)` keeps each band page-aligned so the installer
/// can unmap it with one PTE clear; the band is at offset 0 — exactly
/// where a downward underflow lands first.
#[derive(Clone, Copy)]
#[repr(C, align(4096))]
struct GuardedStack {
    _guard: [u8; 4096],
    bytes: [u8; IST_STACK_SIZE],
}

const _: () = assert!(core::mem::align_of::<GuardedStack>() == 4096);
const _: () = assert!(core::mem::offset_of!(GuardedStack, _guard) == 0);
const _: () = assert!(core::mem::offset_of!(GuardedStack, bytes) == 4096);
const _: () = assert!(core::mem::size_of::<GuardedStack>() % 4096 == 0);

/// IST index used for the Double Fault handler.
pub const DOUBLE_FAULT_IST_INDEX: u16 = 0;

/// IST index used for Non-Maskable Interrupt handler.
pub const NMI_IST_INDEX: u16 = 1;

/// IST index used for Machine Check handler.
pub const MACHINE_CHECK_IST_INDEX: u16 = 2;

// LANE-06 round-2 (ADR-0011): IST indices 3-6 stay FREE on purpose.
// Hardware IRQ vectors (32-47) and the IPIs (250-252) run on the
// interrupted stack — measured appetite 8656 B vs >= 117 KiB worst-case
// residual on the 256 KiB KERNEL_STACKS slots (lane06-irq-stack-probe,
// -smp 4). A dedicated 16 KiB IST stack would SHRINK handler headroom,
// not grow it, and would re-add a stack switch to every IRQ for no
// measured need. Revisit only if a future handler chain measurably
// approaches the reserve pinned by R01E_INTERRUPT_RESERVE_BYTES.

/// Per-core dedicated stacks for IST entries.
static mut CORE_IST_STACKS: [[GuardedStack; 3]; 4] = {
    const S: GuardedStack = GuardedStack {
        _guard: [0; 4096],
        bytes: [0; IST_STACK_SIZE],
    };
    [[S; 3]; 4]
};

/// Per-core kernel stack for RSP0 (Ring 3 → Ring 0 transitions).
static mut CORE_KERNEL_STACKS: [GuardedStack; 4] = {
    const S: GuardedStack = GuardedStack {
        _guard: [0; 4096],
        bytes: [0; IST_STACK_SIZE],
    };
    [S; 4]
};

/// Guard-band geometry of the per-core IST stacks — flattened across the
/// `[4][3]` array (consecutive `GuardedStack` slots), consumed once by
/// `mm::stack_guard::install` during `mm::init`.
pub fn ist_stack_guard_table() -> crate::mm::stack_guard::GuardTable {
    crate::mm::stack_guard::GuardTable {
        base: &raw const CORE_IST_STACKS as u64,
        stride: core::mem::size_of::<GuardedStack>() as u64,
        count: 12,
        name: "CORE_IST_STACKS",
    }
}

/// Guard-band geometry of the per-core RSP0 transition stacks.
pub fn transition_stack_guard_table() -> crate::mm::stack_guard::GuardTable {
    crate::mm::stack_guard::GuardTable {
        base: &raw const CORE_KERNEL_STACKS as u64,
        stride: core::mem::size_of::<GuardedStack>() as u64,
        count: 4,
        name: "CORE_KERNEL_STACKS",
    }
}

/// The x86_64 Task State Segment structure.
#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub struct TaskStateSegment {
    _reserved_0: u32,
    /// Stack pointers for privilege-level transitions (Ring 3→0, 3→1, 3→2).
    pub rsp: [u64; 3],
    _reserved_1: u64,
    /// Interrupt Stack Table entries (IST1-IST7).
    pub ist: [u64; 7],
    _reserved_2: u64,
    _reserved_3: u16,
    /// I/O Map Base Address (offset from TSS base to I/O permission bitmap).
    pub iomap_base: u16,
    /// I/O Permission Bitmap (8192 bytes = 65536 ports)
    pub iopb: [u8; 8192],
    /// Sentinel byte (must be 0xFF)
    pub iopb_end: u8,
}

impl TaskStateSegment {
    /// Create a zeroed TSS.
    pub const fn new() -> Self {
        Self {
            _reserved_0: 0,
            rsp: [0; 3],
            _reserved_1: 0,
            ist: [0; 7],
            _reserved_2: 0,
            _reserved_3: 0,
            iomap_base: 104,
            iopb: [0xFF; 8192], // Block all ports initially
            iopb_end: 0xFF,
        }
    }

    /// Enable access to a specific I/O port by clearing its bit in the IOPB.
    pub fn enable_port(&mut self, port: u16) {
        let byte = (port / 8) as usize;
        let bit = (port % 8) as u8;
        if byte < 8192 {
            self.iopb[byte] &= !(1 << bit);
        }
    }

    /// Reset IOPB: block all ports.
    pub fn reset_iopb(&mut self) {
        self.iopb = [0xFF; 8192];
    }
}

/// Per-core TSS array.
pub static mut CORE_TSS: [TaskStateSegment; 4] = [const { TaskStateSegment::new() }; 4];

/// Initialize the TSS for the bootstrap core (core 0).
pub fn init() {
    init_core(0);
}

/// Initialize the TSS for a specific CPU core.
pub fn init_core(cpu_id: usize) {
    if cpu_id >= 4 {
        return;
    }
    unsafe {
        let tss = &mut CORE_TSS[cpu_id];

        // Set RSP0: stack used when entering Ring 0 from Ring 3
        let kernel_stack_ptr = CORE_KERNEL_STACKS[cpu_id].bytes.as_ptr() as u64;
        tss.rsp[0] = (kernel_stack_ptr + IST_STACK_SIZE as u64) & !0xF;

        // Set IST entries for critical interrupt handlers
        // IST index 0 -> Double Fault
        let df_stack_ptr =
            CORE_IST_STACKS[cpu_id][DOUBLE_FAULT_IST_INDEX as usize].bytes.as_ptr() as u64;
        tss.ist[DOUBLE_FAULT_IST_INDEX as usize] = (df_stack_ptr + IST_STACK_SIZE as u64) & !0xF;

        // IST index 1 -> NMI
        let nmi_stack_ptr =
            CORE_IST_STACKS[cpu_id][NMI_IST_INDEX as usize].bytes.as_ptr() as u64;
        tss.ist[NMI_IST_INDEX as usize] = (nmi_stack_ptr + IST_STACK_SIZE as u64) & !0xF;

        // IST index 2 -> Machine Check
        let mc_stack_ptr =
            CORE_IST_STACKS[cpu_id][MACHINE_CHECK_IST_INDEX as usize]
                .bytes
                .as_ptr() as u64;
        tss.ist[MACHINE_CHECK_IST_INDEX as usize] = (mc_stack_ptr + IST_STACK_SIZE as u64) & !0xF;
    }
}

/// Get the address of the TSS for a specific CPU core.
pub fn tss_ptr_core(cpu_id: usize) -> *const TaskStateSegment {
    unsafe { &CORE_TSS[cpu_id.min(3)] as *const TaskStateSegment }
}

/// Enable a specific I/O port on the current core.
pub fn enable_io_port(port: u16) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu < 4 {
        unsafe {
            CORE_TSS[cpu].enable_port(port);
        }
    }
}

/// Reset I/O ports (blocking all) on the current core.
pub fn reset_io_ports() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu < 4 {
        unsafe {
            CORE_TSS[cpu].reset_iopb();
        }
    }
}

/// Update RSP0 in the TSS for the current thread's kernel stack on the current core.
pub fn set_rsp0(rsp: u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu < 4 {
        unsafe {
            CORE_TSS[cpu].rsp[0] = rsp;
        }
    }
}
