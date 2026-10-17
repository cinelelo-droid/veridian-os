/* Native console owns no embedded bootcheck payloads or driver DMA section.
 * Keep only reachable code/data, preserving the established virtual base and
 * RX/R/RW separation. agent.ld remains the common service/payload linker. */
ENTRY(_start)
PHDRS {
    text PT_LOAD FLAGS(5);
    rodata PT_LOAD FLAGS(4);
    data PT_LOAD FLAGS(6);
}
SECTIONS {
    . = 0x400000;
    __image_start = .;
    .text : ALIGN(4096) { *(.text .text.*) } :text
    .rodata : ALIGN(4096) { __rodata_start = .; *(.rodata .rodata.*) __rodata_end = .; } :rodata
    .data : ALIGN(4096) { *(.data .data.*) *(.bss .bss.*) } :data
    __init_image_end = .;
    /DISCARD/ : { *(.eh_frame*) *(.gcc_except_table*) *(.note*) *(.rel.eh_frame*) }
}
