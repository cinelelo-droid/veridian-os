//! # Global Descriptor Table (GDT)
//!
//! Implements the GDT as specified in the architecture document:
//!
//! | Index | Offset | Selector | Type              | DPL | L | D/B |
//! |-------|--------|----------|-------------------|-----|---|-----|
//! | 0     | 0x00   | 0x00     | Null Descriptor   | 0   | 0 | 0   |
//! | 1     | 0x08   | 0x08     | Kernel Code (64b) | 0   | 1 | 0   |
//! | 2     | 0x10   | 0x10     | Kernel Data       | 0   | 0 | 0   |
//! | 3     | 0x18   | 0x1B     | User Data         | 3   | 0 | 0   |
//! | 4     | 0x20   | 0x23     | User Code (64b)   | 3   | 1 | 0   |
//! | 5-6   | 0x28   | 0x28     | TSS (16 bytes)    | 0   | 0 | 0   |
//!
//! To support SMP, each core has its own GDT to reference its core-local TSS.

use super::tss;

/// Segment selector for kernel code segment.
pub const KERNEL_CS: u16 = 0x08;
/// Segment selector for kernel data segment.
pub const KERNEL_DS: u16 = 0x10;
/// Segment selector for user data segment (DPL 3).
#[allow(dead_code)]
pub const USER_DS: u16 = 0x1B; // GDT index 3 with RPL = 3
/// Segment selector for user code segment (DPL 3).
#[allow(dead_code)]
pub const USER_CS: u16 = 0x23; // GDT index 4 with RPL = 3
/// Segment selector for TSS.
pub const TSS_SEL: u16 = 0x28;

// ─── GDT Entry Bit Field Constants ──────────────────────────────────────

const ACCESS_PRESENT: u8 = 1 << 7; // Bit 7: Segment is present
const ACCESS_DPL_RING3: u8 = 3 << 5; // Bits 6:5: Descriptor Privilege Level
const ACCESS_SEGMENT: u8 = 1 << 4; // Bit 4: Descriptor type (1=code/data)
const ACCESS_EXECUTABLE: u8 = 1 << 3; // Bit 3: Executable (code segment)
const ACCESS_RW: u8 = 1 << 1; // Bit 1: Read (code) or Write (data)
const ACCESS_ACCESSED: u8 = 1 << 0; // Bit 0: Accessed

const FLAG_GRANULARITY: u8 = 1 << 7; // Bit 7 of byte: 4KiB granularity
const FLAG_SIZE_32: u8 = 1 << 6; // Bit 6: D/B flag (32-bit default size)
const FLAG_LONG_MODE: u8 = 1 << 5; // Bit 5: L flag (64-bit code segment)

const TSS_TYPE_AVAILABLE: u8 = 0x09; // Available 64-bit TSS

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
struct GdtEntry {
    limit_lo: u16,
    base_lo: u16,
    base_mid: u8,
    access: u8,
    limit_hi_flags: u8,
    base_hi: u8,
}

impl GdtEntry {
    const fn null() -> Self {
        Self {
            limit_lo: 0,
            base_lo: 0,
            base_mid: 0,
            access: 0,
            limit_hi_flags: 0,
            base_hi: 0,
        }
    }

    const fn kernel_code() -> Self {
        Self {
            limit_lo: 0xFFFF,
            base_lo: 0,
            base_mid: 0,
            access: ACCESS_PRESENT
                | ACCESS_SEGMENT
                | ACCESS_EXECUTABLE
                | ACCESS_RW
                | ACCESS_ACCESSED,
            limit_hi_flags: FLAG_GRANULARITY | FLAG_LONG_MODE | 0x0F,
            base_hi: 0,
        }
    }

    const fn kernel_data() -> Self {
        Self {
            limit_lo: 0xFFFF,
            base_lo: 0,
            base_mid: 0,
            access: ACCESS_PRESENT | ACCESS_SEGMENT | ACCESS_RW | ACCESS_ACCESSED,
            limit_hi_flags: FLAG_GRANULARITY | FLAG_SIZE_32 | 0x0F,
            base_hi: 0,
        }
    }

    const fn user_code() -> Self {
        Self {
            limit_lo: 0xFFFF,
            base_lo: 0,
            base_mid: 0,
            access: ACCESS_PRESENT
                | ACCESS_DPL_RING3
                | ACCESS_SEGMENT
                | ACCESS_EXECUTABLE
                | ACCESS_RW
                | ACCESS_ACCESSED,
            limit_hi_flags: FLAG_GRANULARITY | FLAG_LONG_MODE | 0x0F,
            base_hi: 0,
        }
    }

    const fn user_data() -> Self {
        Self {
            limit_lo: 0xFFFF,
            base_lo: 0,
            base_mid: 0,
            access: ACCESS_PRESENT
                | ACCESS_DPL_RING3
                | ACCESS_SEGMENT
                | ACCESS_RW
                | ACCESS_ACCESSED,
            limit_hi_flags: FLAG_GRANULARITY | FLAG_SIZE_32 | 0x0F,
            base_hi: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
struct TssDescriptor {
    low: GdtEntry,
    base_upper: u32,
    _reserved: u32,
}

impl TssDescriptor {
    fn new(base: u64, limit: u32) -> Self {
        Self {
            low: GdtEntry {
                limit_lo: (limit & 0xFFFF) as u16,
                base_lo: (base & 0xFFFF) as u16,
                base_mid: ((base >> 16) & 0xFF) as u8,
                access: ACCESS_PRESENT | TSS_TYPE_AVAILABLE,
                limit_hi_flags: ((limit >> 16) & 0x0F) as u8,
                base_hi: ((base >> 24) & 0xFF) as u8,
            },
            base_upper: (base >> 32) as u32,
            _reserved: 0,
        }
    }
}

#[repr(C, packed)]
pub struct Gdt {
    null: GdtEntry,
    kernel_code: GdtEntry,
    kernel_data: GdtEntry,
    user_data: GdtEntry,
    user_code: GdtEntry,
    tss: TssDescriptor,
}

#[repr(C, packed)]
struct GdtPointer {
    limit: u16,
    base: u64,
}

/// Static per-core GDT tables.
pub static mut CORE_GDT: [Gdt; 4] = [
    Gdt {
        null: GdtEntry::null(),
        kernel_code: GdtEntry::kernel_code(),
        kernel_data: GdtEntry::kernel_data(),
        user_data: GdtEntry::user_data(),
        user_code: GdtEntry::user_code(),
        tss: TssDescriptor {
            low: GdtEntry::null(),
            base_upper: 0,
            _reserved: 0,
        },
    },
    Gdt {
        null: GdtEntry::null(),
        kernel_code: GdtEntry::kernel_code(),
        kernel_data: GdtEntry::kernel_data(),
        user_data: GdtEntry::user_data(),
        user_code: GdtEntry::user_code(),
        tss: TssDescriptor {
            low: GdtEntry::null(),
            base_upper: 0,
            _reserved: 0,
        },
    },
    Gdt {
        null: GdtEntry::null(),
        kernel_code: GdtEntry::kernel_code(),
        kernel_data: GdtEntry::kernel_data(),
        user_data: GdtEntry::user_data(),
        user_code: GdtEntry::user_code(),
        tss: TssDescriptor {
            low: GdtEntry::null(),
            base_upper: 0,
            _reserved: 0,
        },
    },
    Gdt {
        null: GdtEntry::null(),
        kernel_code: GdtEntry::kernel_code(),
        kernel_data: GdtEntry::kernel_data(),
        user_data: GdtEntry::user_data(),
        user_code: GdtEntry::user_code(),
        tss: TssDescriptor {
            low: GdtEntry::null(),
            base_upper: 0,
            _reserved: 0,
        },
    },
];

/// Initialize and load the GDT for core 0.
pub fn init() {
    init_core(0);
}

/// Initialize and load the GDT for a specific CPU core.
pub fn init_core(cpu_id: usize) {
    if cpu_id >= 4 {
        return;
    }
    let tss_ptr = tss::tss_ptr_core(cpu_id) as u64;
    let tss_size = core::mem::size_of::<tss::TaskStateSegment>() as u32 - 1;

    // SAFETY: `lgdt [{}]` -- privileged op; operands/options declare the effects.
    unsafe {
        // Update TSS descriptor in this core's GDT
        CORE_GDT[cpu_id].tss = TssDescriptor::new(tss_ptr, tss_size);

        // Create GDT pointer
        let gdt_ptr = GdtPointer {
            limit: (core::mem::size_of::<Gdt>() - 1) as u16,
            base: &raw const CORE_GDT[cpu_id] as u64,
        };

        // Load GDT
        core::arch::asm!(
            "lgdt [{}]",
            in(reg) &gdt_ptr,
            options(readonly, nostack, preserves_flags)
        );

        // Reload code segment register via far return
        core::arch::asm!(
            "push {cs}",
            "lea {tmp}, [rip + 2f]",
            "push {tmp}",
            "retfq",
            "2:",
            cs = in(reg) KERNEL_CS as u64,
            tmp = lateout(reg) _,
            options(preserves_flags),
        );

        // Reload data segment registers
        core::arch::asm!(
            "mov ds, {0:x}",
            "mov es, {0:x}",
            "mov fs, {0:x}",
            "mov gs, {0:x}",
            "mov ss, {0:x}",
            in(reg) KERNEL_DS as u64,
            options(nostack, preserves_flags),
        );

        // Load the Task State Segment
        core::arch::asm!(
            "ltr {0:x}",
            in(reg) TSS_SEL as u64,
            options(nostack, preserves_flags),
        );
    }
}
