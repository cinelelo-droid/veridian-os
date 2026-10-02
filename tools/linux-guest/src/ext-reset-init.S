.section .text
.global _start
_start:
    mov $1, %eax
    mov $1, %edi
    lea request(%rip), %rsi
    mov $(request_end-request), %edx
    syscall
#if SYSRQ_AVAILABLE
    mov $165, %eax
    lea proc_name(%rip), %rdi
    lea proc_path(%rip), %rsi
    mov %rdi, %rdx
    xor %r10d, %r10d
    xor %r8d, %r8d
    syscall
    test %rax, %rax
    js failed
    mov $2, %eax
    lea panic_path(%rip), %rdi
    mov $1, %esi
    xor %edx, %edx
    syscall
    test %rax, %rax
    js failed
    mov %rax, %rdi
    mov $1, %eax
    lea timeout_value(%rip), %rsi
    mov $2, %edx
    syscall
    cmp $2, %rax
    jne failed
    mov $3, %eax
    syscall
    mov $2, %eax
    lea sysrq_path(%rip), %rdi
    mov $1, %esi
    xor %edx, %edx
    syscall
    test %rax, %rax
    js failed
    mov %rax, %rdi
    mov $1, %eax
    lea crash_value(%rip), %rsi
    mov $1, %edx
    syscall
#else
    mov $169, %eax
    mov $0xfee1dead, %edi
    mov $672274793, %esi
    mov $0x01234567, %edx
    xor %r10d, %r10d
    syscall
#endif
failed:
    mov $1, %eax
    mov $2, %edi
    lea failure(%rip), %rsi
    mov $(failure_end-failure), %edx
    syscall
    mov $60, %eax
    mov $1, %edi
    syscall
    ud2
.section .rodata
request:
#if SYSRQ_AVAILABLE
    .ascii "ext-reset: /init sysrq-c panic request\n"
#else
    .ascii "ext-reset: /init reboot(RESTART) request\n"
#endif
request_end:
failure:
    .ascii "ext-reset: restart trigger failed or returned\n"
failure_end:
proc_name: .asciz "proc"
proc_path: .asciz "/proc"
panic_path: .asciz "/proc/sys/kernel/panic"
sysrq_path: .asciz "/proc/sysrq-trigger"
timeout_value: .ascii "1\n"
crash_value: .ascii "c"
.section .note.GNU-stack,"",@progbits
