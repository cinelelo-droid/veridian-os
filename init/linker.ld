ENTRY(_start)

PHDRS {
    text PT_LOAD FLAGS(5); /* R_E */
    rodata PT_LOAD FLAGS(4); /* R__ */
    data PT_LOAD FLAGS(6); /* RW_ */
}

SECTIONS {
    . = 0x400000;
    __init_image_start = .;

    .text : {
        KEEP(*(.text .text.*))
    } :text

    /* wave-a-c5: init no longer carries twin payloads — the
       .echo_srv/.registry_srv/.shmem_srv/.console_srv/.shell sections
       live in agent.ld (bootcheck.elf) now. */

    . = ALIGN(0x1000);
    .rodata : {
        . = ALIGN(0x1000);
        __rodata_start = .;
        *(.rodata .rodata.*)
        __rodata_end = .;
    } :rodata


    .data : {
        *(.data .data.*)
        *(.got .got.*)
    } :data

    .bss : {
        *(.bss .bss.*)
    } :data

    __init_image_end = .;

    /DISCARD/ : {
        *(.eh_frame)
        *(.comment)
    }
}
