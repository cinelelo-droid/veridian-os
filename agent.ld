ENTRY(_start)

PHDRS {
    text PT_LOAD FLAGS(5); /* R_E */
    rodata PT_LOAD FLAGS(4); /* R__ */
    data PT_LOAD FLAGS(6); /* RW_ */
    g3dma PT_LOAD FLAGS(6); /* RW_ — driver DMA window, own segment */
}

SECTIONS {
    . = 0x400000;
    __image_start = .;

    .text : ALIGN(4096) {
        KEEP(*(.text .text.*))
    } :text

    /* Track U wave-a-c3: the bootcheck domain carries the in-image twin
       payloads (init/linker.ld collects the same sections for init.elf);
       inert for every other agent — no input sections match. */
    . = ALIGN(0x1000);
    .echo_srv.text : {
        __echo_srv_start = .;
        KEEP(*(.echo_srv.text.start))
        KEEP(*(.echo_srv.text .echo_srv.text.*))
        KEEP(*(.echo_srv.text.end))
        __echo_srv_end = .;
    } :text

    /* wave-a-c5: the registry twin payload moved to bootcheck wholesale
       (the multi-process leg is now an unconditional bootcheck leg);
       inert for every other agent — no input sections match. */
    . = ALIGN(0x1000);
    .registry_srv.text : {
        __registry_srv_start = .;
        KEEP(*(.registry_srv.text.start))
        KEEP(*(.registry_srv.text .registry_srv.text.*))
        KEEP(*(.registry_srv.text.end))
        __registry_srv_end = .;
    } :text

    . = ALIGN(0x1000);
    .shmem_srv.text : {
        __shmem_srv_start = .;
        KEEP(*(.shmem_srv.text.start))
        KEEP(*(.shmem_srv.text .shmem_srv.text.*))
        KEEP(*(.shmem_srv.text.end))
        __shmem_srv_end = .;
    } :text

    . = ALIGN(0x1000);
    .console_srv.text : {
        __console_srv_start = .;
        KEEP(*(.console_srv.text.start))
        KEEP(*(.console_srv.text .console_srv.text.*))
        KEEP(*(.console_srv.text.end))
        __console_srv_end = .;
    } :text

    . = ALIGN(0x1000);
    .shell.text : {
        __shell_start = .;
        KEEP(*(.shell.text.start))
        KEEP(*(.shell.text .shell.text.*))
        KEEP(*(.shell.text.end))
        __shell_end = .;
    } :text

    .rodata : ALIGN(4096) {
        __rodata_start = .;
        KEEP(*(.rodata .rodata.*))
        __rodata_end = .;
    } :rodata

    .data : ALIGN(4096) {
        KEEP(*(.data .data.*))
        KEEP(*(.bss .bss.*))
    } :data

    /* wave-a-c3: end of the image pages the gauntlet stages into managed
       twin vspaces (excludes the NOLOAD .g3_dma window). */
    __init_image_end = .;

    /* G3 contract: driver DMA window pinned at shared::g3_contract::G3_DMA_VADDR_BASE. */
    .g3_dma 0x40020000 (NOLOAD) : ALIGN(4096) {
        KEEP(*(.g3_dma))
    } :g3dma

    /DISCARD/ : {
        *(.eh_frame*)
        *(.gcc_except_table*)
        *(.note*)
        *(.rel.eh_frame*)
    }
}
