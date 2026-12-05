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

    . = ALIGN(0x1000);
    .echo_srv.text : {
        __echo_srv_start = .;
        KEEP(*(.echo_srv.text.start))
        KEEP(*(.echo_srv.text .echo_srv.text.*))
        KEEP(*(.echo_srv.text.end))
        __echo_srv_end = .;
    } :text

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
