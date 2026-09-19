ENTRY(_start)

PHDRS {
    text PT_LOAD FLAGS(5);
    rodata PT_LOAD FLAGS(4);
    data PT_LOAD FLAGS(6);
    g3dma PT_LOAD FLAGS(6);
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
