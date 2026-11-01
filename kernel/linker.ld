/* VeridianOS Kernel Linker Script
 * 
 * Higher Half Kernel Layout for x86_64
 * Kernel is mapped at virtual address 0xFFFFFFFF80000000 (-2GiB)
 * This allows using the kernel code model with signed 32-bit RIP-relative addressing.
 *
 * The bootloader loads the kernel at a physical address and sets up
 * page tables to map it at the virtual address specified here.
 */

ENTRY(_start)

/* Higher Half virtual base — top 2 GiB of canonical address space */
KERNEL_VMA = 0xFFFFFFFF80000000;

/* Physical load address — where the bootloader places the kernel binary */
KERNEL_LMA = 0x200000;  /* 2 MiB — above conventional memory, page-aligned */

SECTIONS
{
    /* Start at the virtual address */
    . = KERNEL_VMA;

    /* Executable code — Read + Execute, NO Write */
    .text ALIGN(4K) : AT(KERNEL_LMA)
    {
        __text_start = .;
        *(.text.entry)    /* Kernel entry point first */
        *(.text .text.*)
        __text_end = .;
    }

    /* Read-only data — Read only, NO Write, NO Execute */
    .rodata ALIGN(4K) : AT(KERNEL_LMA + (__rodata_start - KERNEL_VMA))
    {
        __rodata_start = .;
        *(.rodata .rodata.*)
        __rodata_end = .;
    }

    /* Initialized data — Read + Write, NO Execute */
    .data ALIGN(4K) : AT(KERNEL_LMA + (__data_start - KERNEL_VMA))
    {
        __data_start = .;
        *(.data .data.*)
        __data_end = .;
    }

    /* Uninitialized data (BSS) — Read + Write, NO Execute, zeroed */
    .bss ALIGN(4K) : AT(KERNEL_LMA + (__bss_start - KERNEL_VMA))
    {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        __bss_end = .;
    }

    /* Total kernel size calculation */
    __kernel_start = KERNEL_VMA;
    __kernel_end = .;
    __kernel_size = __kernel_end - __kernel_start;
    __kernel_phys_end = KERNEL_LMA + __kernel_size;

    /* Must match shared/src/kernel_memory.rs. The raw file omits BSS; the
     * loader owns this complete window before any kernel byte is written. */
    ASSERT(__kernel_size <= 64 * 1024 * 1024,
           "kernel exceeds owned 64 MiB boot window")

    /* Discard unnecessary sections */
    /DISCARD/ :
    {
        *(.comment)
        *(.eh_frame)
        *(.eh_frame_hdr)
        *(.note.GNU-stack)
        *(.note.gnu.build-id)
    }
}
