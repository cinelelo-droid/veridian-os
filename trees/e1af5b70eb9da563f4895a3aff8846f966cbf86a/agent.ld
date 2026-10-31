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

    .rodata : ALIGN(4096) {
        KEEP(*(.rodata .rodata.*))
    } :rodata

    .data : ALIGN(4096) {
        KEEP(*(.data .data.*))
        KEEP(*(.bss .bss.*))
    } :data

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
