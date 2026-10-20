ENTRY(_start)

PHDRS {
    text PT_LOAD FLAGS(5);   /* R_E */
    rodata PT_LOAD FLAGS(4); /* R__ */
    data PT_LOAD FLAGS(6);   /* RW_ */
    netdma PT_LOAD FLAGS(6); /* RW_ — DMA window, own segment */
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

    /* netd contract: the DMA window is pinned at the kernel net domain's
       authorized IOVA base (shared::netd_contract::NETD_DMA_IOVA_BASE).
       NOLOAD — the loader zero-maps these pages, SYS_VIRTIO_DMA_MAP maps
       them 1:1 IOVA->HPA, and the device owns the bytes. */
    .netd_dma 0x60000000 (NOLOAD) : ALIGN(4096) {
        KEEP(*(.netd_dma))
    } :netdma

    /DISCARD/ : {
        *(.eh_frame*)
        *(.gcc_except_table*)
        *(.note*)
        *(.rel.eh_frame*)
    }
}
