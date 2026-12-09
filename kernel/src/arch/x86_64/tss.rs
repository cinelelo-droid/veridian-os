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

    /// Compatibility entry for the acknowledged refresh path.
    pub fn replace_ioport_ranges(&mut self, ranges: &[(u16, u16); 4]) {
        self.replace_io_ranges(ranges);
    }

    /// Whether this TSS currently grants the port in its I/O bitmap.
    pub fn io_port_is_enabled(&self, port: u16) -> bool {
        let byte = (port / 8) as usize;
        let bit = (port % 8) as u8;
        byte < self.iopb.len() && self.iopb[byte] & (1 << bit) == 0
    }

    /// Replace all cached permissions, including removal of old grants.
    pub fn replace_io_ranges(&mut self, ranges: &[(u16, u16); 4]) {
        super::io_bitmap::replace(&mut self.iopb, ranges);
        self.iopb_end = 0xff;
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

/// Use the canonical local renderer for acknowledged refreshes too.
pub fn set_current_ioport_ranges(ranges: &[(u16, u16); 4]) {
    replace_io_ports(ranges);
}

/// Replace only the current CPU's bitmap. Local scheduling is excluded for the
/// entire reset/rebuild; this function provides no remote-CPU synchronization.
pub fn replace_io_ports(ranges: &[(u16, u16); 4]) {
    super::interrupts::without_interrupts(|| {
        let cpu = crate::mm::tlb::current_cpu_index();
        assert!(cpu < 4, "IOPB update requires a supported local CPU");
        unsafe { CORE_TSS[cpu].replace_io_ranges(ranges) };
    });
}

/// Inspect the actual hardware-selected TSS in the native bringup test.
/// This verifies memory state and descriptor identity, not a Ring 3 IN/OUT.
#[cfg(feature = "bringup-self-tests")]
pub fn assert_active_io_bitmap(allowed: bool) {
    #[repr(C, packed)]
    struct Gdtr {
        limit: u16,
        base: u64,
    }
    let mut gdtr = Gdtr { limit: 0, base: 0 };
    let selector: u16;
    unsafe {
        core::arch::asm!("sgdt [{}]", in(reg) &mut gdtr, options(nostack, preserves_flags));
        core::arch::asm!("str {0:x}", out(reg) selector, options(nomem, nostack, preserves_flags));
        assert_eq!(selector, super::gdt::TSS_SEL);
        assert!(gdtr.limit as usize >= selector as usize + 15);
        let descriptor = gdtr.base + selector as u64;
        let low = core::ptr::read_unaligned(descriptor as *const u64);
        let high = core::ptr::read_unaligned((descriptor + 8) as *const u64);
        let base = ((low >> 16) & 0xffff)
            | (((low >> 32) & 0xff) << 16)
            | (((low >> 56) & 0xff) << 24)
            | ((high & 0xffff_ffff) << 32);
        let cpu = crate::mm::tlb::current_cpu_index();
        let tss = tss_ptr_core(cpu);
        assert_eq!(base, tss as u64, "TR must select the tested core TSS");
        let offset = core::mem::offset_of!(TaskStateSegment, iopb);
        let limit = (low & 0xffff) | (((low >> 48) & 0xf) << 16);
        assert_eq!((low >> 55) & 1, 0, "TSS limit must use byte granularity");
        assert!(
            limit as usize >= offset + 8192,
            "TSS limit must include the sentinel"
        );
        let iomap_base = core::ptr::read_unaligned(&raw const (*tss).iomap_base);
        assert_eq!(iomap_base as usize, offset);
        let bitmap = (&raw const (*tss).iopb).cast::<u8>();
        for byte in 0..8192 {
            assert_eq!(
                core::ptr::read_volatile(bitmap.add(byte)),
                if allowed { 0 } else { 0xff }
            );
        }
        assert_eq!(core::ptr::read_volatile(&raw const (*tss).iopb_end), 0xff);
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
