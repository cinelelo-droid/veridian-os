//! # SMP Bootstrapping and Local APIC Timer Module
//!
//! Boots secondary cores (APs) sequentially using an atomic ready flag
//! and individual stack pointers to prevent race conditions and triple faults.
//! Calibrates the Local APIC Timer on each core using the PIT.

use crate::mm::address::DIRECT_MAP_OFFSET;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

unsafe extern "C" {
    fn ap_trampoline_start();
    fn ap_trampoline_end();
    static ap_kernel_pml4: u32;
    static ap_boot_stack_ptr: u64;
    static ap_rust_entry: u64;
}

core::arch::global_asm!(
    r#"
.global ap_trampoline_start
.global ap_trampoline_end

.code16
.set ap_gdt_ptr_offset, ap_gdt_ptr - ap_trampoline_start
.set ap_entry_32_ptr_offset, ap_entry_32_ptr - ap_trampoline_start
.set ap_gdt_offset, ap_gdt - ap_trampoline_start
.set ap_entry_32_offset, ap_entry_32 - ap_trampoline_start
.set ap_entry_64_offset, ap_entry_64 - ap_trampoline_start
.set ap_kernel_pml4_offset, ap_kernel_pml4 - ap_trampoline_start
.set ap_entry_64_ptr_offset, ap_entry_64_ptr - ap_trampoline_start

ap_trampoline_start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax

    // Diagnostic step 1: reached real mode trampoline
    mov byte ptr [0x7000], 1

    // Load the temporary 16-bit GDT
    lgdt [ap_gdt_ptr_offset + 0x8000]

    // Set Protection Enable (PE) in CR0
    mov eax, cr0
    or eax, 1
    mov cr0, eax

    // Far jump to 32-bit protected mode
    mov bx, offset ap_entry_32_ptr_offset + 0x8000
    ljmp [bx]

.align 4
ap_gdt:
    .quad 0x0000000000000000 // Null descriptor
    .quad 0x00cf9a000000ffff // 32-bit Code descriptor (0x08)
    .quad 0x00cf92000000ffff // 32-bit Data descriptor (0x10)
    .quad 0x00af9a000000ffff // 64-bit Code descriptor (0x18)
ap_gdt_end:

ap_gdt_ptr:
    .word ap_gdt_end - ap_gdt - 1
    .long ap_gdt_offset + 0x8000

ap_entry_32_ptr:
    .word ap_entry_32_offset + 0x8000
    .word 0x08

ap_entry_64_ptr:
    .long ap_entry_64_offset + 0x8000
    .word 0x18

.code32
ap_entry_32:
    // Set segment selectors
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax

    // Diagnostic step 2: entered 32-bit protected mode
    mov byte ptr [0x7000], 2

    // Enable PAE, OSFXSR, and OSXMMEXCPT in CR4
    mov eax, cr4
    or eax, (1 << 5) | (1 << 8) | (1 << 9)
    mov cr4, eax

    // Load CR3 with the PML4 address prepared by the BSP
    mov eax, [ap_kernel_pml4_offset + 0x8000]
    mov cr3, eax

    // Enable Long Mode and NXE in EFER MSR
    mov ecx, 0xc0000080
    rdmsr
    or eax, (1 << 8) | (1 << 11) // LME + NXE bits
    wrmsr

    // Enable paging and WP, clear CD and NW in CR0
    mov eax, cr0
    and eax, 0x9fffffff
    or eax, 0x80010001
    mov cr0, eax

    // Diagnostic step 3: paging enabled, transitioning to long mode
    mov byte ptr [0x7000], 3

    // Far jump to 64-bit long mode (Code segment 0x18)
    mov ebx, offset ap_entry_64_ptr_offset + 0x8000
    ljmp [ebx]

.code64
ap_entry_64:
    // Diagnostic step 4: entered 64-bit long mode
    mov rdi, 0x7000
    mov byte ptr [rdi], 4

    // Setup segment registers
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax

    // Load rsp from the stack pointer prepared by the BSP
    mov rsp, [rip + ap_boot_stack_ptr]

    // Jump to our Rust entry point
    mov rax, [rip + ap_rust_entry]
    jmp rax

.align 8
ap_kernel_pml4:
    .long 0
.align 8
ap_boot_stack_ptr:
    .quad 0
.align 8
ap_rust_entry:
    .quad 0

ap_trampoline_end:
"#
);

/// Global synchronization flag. Set by the newly booted AP when it is ready.
pub static AP_BOOT_READY: AtomicBool = AtomicBool::new(false);

/// Calibrated Local APIC ticks in 10ms.
static LAPIC_TICKS_10MS: AtomicU32 = AtomicU32::new(0);

#[inline]
unsafe fn outb(port: u16, val: u8) {
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
    }
}

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    unsafe {
        core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
    }
    val
}

/// Calibrate the Local APIC Timer using PIT Channel 2.
pub fn calibrate_lapic_timer() {
    unsafe {
        // Disable speaker audio, keep Gate 2 enabled
        let port_61 = inb(0x61);
        outb(0x61, (port_61 & 0xFC) | 0x01);

        // PIT Channel 2, LSB/MSB, Mode 0 (interrupt on terminal count)
        outb(0x43, 0xB0);
        let count = 11931u16; // 10ms interval
        outb(0x42, (count & 0xFF) as u8);
        outb(0x42, (count >> 8) as u8);

        // Start LAPIC timer counting down from 0xFFFFFFFF
        lapic_write(0x3E0, 0x03); // Divide by 16
        lapic_write(0x380, 0xFFFFFFFF); // Initial count

        // Poll PIT Channel 2 until OUT2 status (bit 5) goes high
        while (inb(0x61) & 0x20) == 0 {
            core::hint::spin_loop();
        }

        let current = lapic_read(0x390);
        let elapsed = 0xFFFFFFFF - current;

        LAPIC_TICKS_10MS.store(elapsed, Ordering::SeqCst);
        crate::serial_println!("[SMP] LAPIC Timer calibrated: {} ticks per 10ms", elapsed);
    }
}

/// Setup the Local APIC Timer on the current core.
pub fn setup_local_timer() {
    let ticks = LAPIC_TICKS_10MS.load(Ordering::SeqCst);
    if ticks == 0 {
        panic!("LAPIC timer not calibrated before setup!");
    }

    unsafe {
        lapic_write(0x3E0, 0x03); // Divide by 16
        // For Tickless Scheduler, we start the LAPIC Timer in One-Shot mode (bit 17 = 0)
        // with the LVT Masked initially (bit 16 = 1) or just wait for `set_oneshot`.
        // Vector = 32. One-Shot = 0. Masked = 1 << 16.
        lapic_write(0x320, 32 | (1 << 16));
        lapic_write(0x380, 0); // Initial count = 0 (timer stopped)
    }
}

/// Set the LAPIC Timer to fire a one-shot interrupt after `micros` microseconds.
/// If `micros` is 0, the timer is disabled (masked).
pub fn lapic_set_oneshot(micros: u64) {
    let ticks_per_10ms = LAPIC_TICKS_10MS.load(Ordering::SeqCst) as u64;

    if micros == 0 || ticks_per_10ms == 0 {
        unsafe {
            lapic_write(0x320, 32 | (1 << 16)); // Mask the timer
            lapic_write(0x380, 0); // Stop it
        }
        return;
    }

    // Ticks per microsecond = ticks_per_10ms / 10000
    // To avoid precision loss: initial_count = (micros * ticks_per_10ms) / 10000
    // Prevent overflow by doing it carefully if micros is huge, but typical timeouts are small.
    let initial_count = (micros * ticks_per_10ms) / 10000;

    unsafe {
        lapic_write(0x3E0, 0x03); // Divide by 16
        lapic_write(0x320, 32); // Unmasked, One-Shot mode (bit 17 = 0), Vector = 32

        // Ensure count doesn't exceed 32-bit APIC register limit
        let safe_count = if initial_count > 0xFFFFFFFF {
            0xFFFFFFFF
        } else {
            initial_count as u32
        };

        lapic_write(0x380, safe_count);
    }
}

/// Send Init and Startup IPIs to boot secondary cores sequentially.
pub fn boot_aps() {
    // 1. Copy the 16-bit trampoline to physical 0x8000
    let trampoline_start = ap_trampoline_start as *const ();
    let trampoline_end = ap_trampoline_end as *const ();
    let trampoline_src = unsafe {
        core::slice::from_raw_parts(
            trampoline_start.cast::<u8>(),
            trampoline_end as usize - trampoline_start as usize,
        )
    };

    let trampoline_dest = (0x8000 + DIRECT_MAP_OFFSET) as *mut u8;
    unsafe {
        core::ptr::copy_nonoverlapping(
            trampoline_src.as_ptr(),
            trampoline_dest,
            trampoline_src.len(),
        );
    }

    // Resolve target pointers relative to 0x8000
    let kernel_pml4_offset = (&raw const ap_kernel_pml4) as usize - trampoline_start as usize;
    let boot_stack_offset = (&raw const ap_boot_stack_ptr) as usize - trampoline_start as usize;
    let rust_entry_offset = (&raw const ap_rust_entry) as usize - trampoline_start as usize;

    // Get current PML4 (CR3)
    let pml4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) pml4, options(nomem, nostack));
    }

    // Boot APs 1, 2, and 3 sequentially
    for cpu_id in 1..4 {
        crate::serial_println!("[SMP] Booting AP Core {}...", cpu_id);
        AP_BOOT_READY.store(false, Ordering::SeqCst);

        unsafe {
            // Initialize diagnostic flag to 0
            ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(0);

            // Write targets to 0x8000 trampoline
            core::ptr::write_volatile(
                (0x8000 + kernel_pml4_offset + DIRECT_MAP_OFFSET as usize) as *mut u32,
                pml4 as u32,
            );

            // Allocate separate kernel stack top for this AP
            // Stack slot cpu_id maps to this core's idle stack
            let stack_top = get_ap_idle_stack_top(cpu_id);
            core::ptr::write_volatile(
                (0x8000 + boot_stack_offset + DIRECT_MAP_OFFSET as usize) as *mut u64,
                stack_top,
            );

            // Rust entry point
            core::ptr::write_volatile(
                (0x8000 + rust_entry_offset + DIRECT_MAP_OFFSET as usize) as *mut u64,
                ap_start_64_rust as *const () as u64,
            );

            // Send INIT IPI
            lapic_write(0x310, (cpu_id as u32) << 24); // ICR High: Destination CPU
            lapic_write(0x300, 0x00004500); // ICR Low: INIT, Level Assert

            delay_us(10000); // Wait 10ms

            // Send first Startup IPI (SIPI)
            lapic_write(0x310, (cpu_id as u32) << 24);
            lapic_write(0x300, 0x00004600 | 0x08); // ICR Low: STARTUP, Vector 0x08 (0x8000)

            delay_us(200); // Wait 200us

            // Send second Startup IPI (SIPI)
            lapic_write(0x310, (cpu_id as u32) << 24);
            lapic_write(0x300, 0x00004600 | 0x08);

            delay_us(1000); // Wait 1ms
        }

        // Wait with a timeout for the AP to boot
        let mut timeout = 100_000u64;
        while !AP_BOOT_READY.load(Ordering::SeqCst) && timeout > 0 {
            core::hint::spin_loop();
            timeout -= 1;
        }

        if timeout == 0 {
            let diag = unsafe { ((0x7000 + DIRECT_MAP_OFFSET) as *const u8).read_volatile() };
            crate::serial_println!(
                "[SMP] ERROR: Timeout booting AP Core {}! Diagnostic flag: {}",
                cpu_id,
                diag
            );
        } else {
            crate::serial_println!("[SMP] AP Core {} booted successfully.", cpu_id);
        }
    }
}

/// Retrieve the stack top for the AP idle threads.
fn get_ap_idle_stack_top(cpu_id: usize) -> u64 {
    // Each core gets a unique stack from KERNEL_STACKS in scheduler.rs
    // Stack sizes are STACK_SIZE (16 KiB)
    unsafe {
        let stack_ptr = crate::sched::scheduler::get_kernel_stack_ptr(cpu_id);
        stack_ptr + crate::sched::scheduler::STACK_SIZE as u64
    }
}

/// Assembly-called Rust entry point for APs.
#[unsafe(no_mangle)]
pub extern "C" fn ap_start_64_rust() -> ! {
    // Set diagnostic flag to 5 (reached Rust entry point)
    unsafe {
        ((0x7000 + DIRECT_MAP_OFFSET) as *mut u8).write_volatile(5);
    }

    let cpu_id = crate::mm::tlb::cpu_id();
    crate::mm::tlb::register_online_cpu(cpu_id, crate::mm::vmm::active_pml4())
        .expect("AP ID exceeds the fixed four-CPU TLB topology");

    // Initialize PAT (Page Attribute Table) for this core
    crate::arch::x86_64::init_pat();

    // Initialize FPU for this core
    unsafe {
        crate::arch::x86_64::context::init_fpu();
    }

    // Initialize system call MSRs (EFER, STAR, LSTAR, FMASK) and GS bases for this core
    crate::arch::x86_64::syscall::init_core(cpu_id);

    // Initialize TSS for this core
    crate::arch::x86_64::tss::init_core(cpu_id);

    // Initialize GDT for this core
    crate::arch::x86_64::gdt::init_core(cpu_id);

    // Load IDT for this core (reloads already populated IDT)
    crate::arch::x86_64::idt::load();

    // Enable Local APIC
    unsafe {
        // Set Spurious Interrupt Vector Register (0xF0) to enable LAPIC (bit 8)
        let spurious = lapic_read(0xF0);
        lapic_write(0xF0, spurious | (1 << 8) | 0xFF);
    }

    // Configure core local APIC Timer using calibrated count
    setup_local_timer();

    // Initialize the core-local idle thread structure before enabling interrupts
    crate::sched::scheduler::init_ap_idle(cpu_id);

    // Enable hardware interrupts locally
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }

    // Signal BSP that we are successfully initialized
    AP_BOOT_READY.store(true, Ordering::SeqCst);

    // Enter core scheduler loop
    crate::sched::scheduler::ap_idle_loop(cpu_id);
}

#[inline]
pub unsafe fn send_preemption_ipi(cpu_id: usize) {
    unsafe {
        while (lapic_read(0x300) & (1 << 12)) != 0 {
            core::hint::spin_loop();
        }
        lapic_write(0x310, (cpu_id as u32) << 24);
        lapic_write(0x300, 0x000040FA); // Fixed, Assert, Vector 250 (0xFA)
    }
}

#[inline]
pub unsafe fn send_pull_task_ipi(cpu_id: usize) {
    unsafe {
        while (lapic_read(0x300) & (1 << 12)) != 0 {
            core::hint::spin_loop();
        }
        lapic_write(0x310, (cpu_id as u32) << 24);
        lapic_write(0x300, 0x000040FC); // Fixed, Assert, Vector 252 (0xFC)
    }
}

#[inline]
pub unsafe fn lapic_write(reg: u32, value: u32) {
    let lapic = (0xFEE00000 + DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        lapic.add(reg as usize / 4).write_volatile(value);
    }
}

#[inline]
pub unsafe fn lapic_read(reg: u32) -> u32 {
    let lapic = (0xFEE00000 + DIRECT_MAP_OFFSET) as *const u32;
    unsafe { lapic.add(reg as usize / 4).read_volatile() }
}

fn delay_us(us: u64) {
    for _ in 0..us {
        unsafe {
            core::arch::asm!("out 0x80, al", in("al") 0u8, options(nomem, nostack, preserves_flags));
        }
    }
}
