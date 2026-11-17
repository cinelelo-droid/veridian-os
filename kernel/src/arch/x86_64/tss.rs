//! # Task State Segment (TSS)
//!
//! The TSS is critical in x86_64 for two purposes:
//! 1. **RSP0**: The stack pointer loaded when transitioning from Ring 3 → Ring 0.
//! 2. **IST (Interrupt Stack Table)**: Up to 7 dedicated stacks for specific interrupt handlers.
//!
//! To prevent stack sharing and corruption between multiple cores, TSS and IST stacks are allocated per-core.

/// Size of each IST/kernel transition stack: 16 KiB (4 pages).
const IST_STACK_SIZE: usize = 4096 * 4;

/// IST index used for the Double Fault handler.
pub const DOUBLE_FAULT_IST_INDEX: u16 = 0;

/// IST index used for Non-Maskable Interrupt handler.
pub const NMI_IST_INDEX: u16 = 1;

/// IST index used for Machine Check handler.
pub const MACHINE_CHECK_IST_INDEX: u16 = 2;

/// Per-core dedicated stacks for IST entries.
static mut CORE_IST_STACKS: [[[u8; IST_STACK_SIZE]; 3]; 4] = [[[0; IST_STACK_SIZE]; 3]; 4];

/// Per-core kernel stack for RSP0 (Ring 3 → Ring 0 transitions).
static mut CORE_KERNEL_STACKS: [[u8; IST_STACK_SIZE]; 4] = [[0; IST_STACK_SIZE]; 4];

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

    pub fn replace_ioport_ranges(&mut self, ranges: &[Option<(u16, u16)>]) {
        self.reset_iopb();
        self.iopb_end = 0xFF;
        for &(start, end) in ranges.iter().flatten() {
            if start <= end {
                for port in start..=end {
                    self.enable_port(port);
                }
            }
        }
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
    // SAFETY: `CORE_TSS` is the per-CPU static table; the `cpu_id` bound above keeps the index in range.
    unsafe {
        let tss = &mut CORE_TSS[cpu_id];

        // Set RSP0: stack used when entering Ring 0 from Ring 3
        let kernel_stack_ptr = CORE_KERNEL_STACKS[cpu_id].as_ptr() as u64;
        tss.rsp[0] = (kernel_stack_ptr + IST_STACK_SIZE as u64) & !0xF;

        // Set IST entries for critical interrupt handlers
        // IST index 0 -> Double Fault
        let df_stack_ptr = CORE_IST_STACKS[cpu_id][DOUBLE_FAULT_IST_INDEX as usize].as_ptr() as u64;
        tss.ist[DOUBLE_FAULT_IST_INDEX as usize] = (df_stack_ptr + IST_STACK_SIZE as u64) & !0xF;

        // IST index 1 -> NMI
        let nmi_stack_ptr = CORE_IST_STACKS[cpu_id][NMI_IST_INDEX as usize].as_ptr() as u64;
        tss.ist[NMI_IST_INDEX as usize] = (nmi_stack_ptr + IST_STACK_SIZE as u64) & !0xF;

        // IST index 2 -> Machine Check
        let mc_stack_ptr =
            CORE_IST_STACKS[cpu_id][MACHINE_CHECK_IST_INDEX as usize].as_ptr() as u64;
        tss.ist[MACHINE_CHECK_IST_INDEX as usize] = (mc_stack_ptr + IST_STACK_SIZE as u64) & !0xF;
    }
}

/// Get the address of the TSS for a specific CPU core.
pub fn tss_ptr_core(cpu_id: usize) -> *const TaskStateSegment {
    // SAFETY: `CORE_TSS` indexes the per-CPU static table; bounds on this path keep the index in range.
    unsafe { &CORE_TSS[cpu_id.min(3)] as *const TaskStateSegment }
}

// Callers pass their local CPU with IRQs masked, avoiding topology locks under THREADS.
pub(crate) fn replace_local_ioport_ranges(cpu: usize, ranges: &[Option<(u16, u16)>]) {
    unsafe {
        CORE_TSS[cpu].replace_ioport_ranges(ranges);
    }
}

/// Enable a specific I/O port on the current core.
pub fn enable_io_port(port: u16) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu < 4 {
        // SAFETY: `CORE_TSS` is the per-CPU static table; the `cpu` bound above keeps the index in range.
        unsafe {
            CORE_TSS[cpu].enable_port(port);
        }
    }
}

/// Reset I/O ports (blocking all) on the current core.
pub fn reset_io_ports() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu < 4 {
        // SAFETY: `CORE_TSS` is the per-CPU static table; the `cpu` bound above keeps the index in range.
        unsafe {
            CORE_TSS[cpu].reset_iopb();
        }
    }
}

/// Update RSP0 in the TSS for the current thread's kernel stack on the current core.
pub fn set_rsp0(rsp: u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu < 4 {
        // SAFETY: `CORE_TSS` is the per-CPU static table; the `cpu` bound above keeps the index in range.
        unsafe {
            CORE_TSS[cpu].rsp[0] = rsp;
        }
    }
}
