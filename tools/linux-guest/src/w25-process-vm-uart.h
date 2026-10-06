/* w25-process-vm-uart.h -- the cross-process-memory
 * (process_vm_readv/process_vm_writev) door over the shared
 * w25-proc-uart.h layer: the two syscalls the w25-process-vm
 * persona needs, the iovec uapi struct, the sc6 register door
 * the shared layer lacks (both calls carry six arguments), and
 * the errno values the honest-bound legs record verbatim.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical -- the shared door tops out at w25_sc5.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_process_vm_readv(pid, lvec, lcnt, rvec, rcnt, flags)
 *                                                    nr 310
 *   sys_process_vm_writev(pid, lvec, lcnt, rvec, rcnt, flags)
 *                                                    nr 311
 *
 * Both copy between the caller's own address space and another
 * process's WITHOUT stopping it -- the scatter/gather form of
 * ptrace's peek/poke with no TRACEME/ATTACH needed. The target
 * must pass the ptrace-mode access check (PTRACE_MODE_ATTACH_
 * REALCREDS): a parent on its own forked child always does.
 * rc is the number of bytes moved -- a partial count when the
 * remote walk hits an unreadable page mid-transfer, the full
 * iov_len total otherwise. flags must be 0.
 *
 * iovec (uapi linux/uio.h, 16 bytes): ptr iov_base + u64
 * iov_len. liovcnt/riovcnt are counts, not bytes; > IOV_MAX
 * (1024) is -EINVAL.
 *
 * Errno surfaces the legs record verbatim (asm-generic/
 * errno-base.h + errno.h): -ESRCH (3) no such process (a
 * reaped pid is a guaranteed dead target), -EFAULT (14) the
 * remote (or local) iovec points outside an accessible region,
 * -EINVAL (22) a zero-length transfer request or a bad count,
 * -EPERM (1) the access check refused. The persona never
 * asserts the kernel's choice -- every bound mark records the
 * verbatim return.
 */
#ifndef W25_PROCESS_VM_UART_H
#define W25_PROCESS_VM_UART_H

#include "w25-proc-uart.h"

#define W25PV_SYS_process_vm_readv  310
#define W25PV_SYS_process_vm_writev 311

#define W25PV_EPERM  1
#define W25PV_ESRCH  3
#define W25PV_EFAULT 14
#define W25PV_EINVAL 22

struct w25pv_iovec {
    void *iov_base;
    unsigned long iov_len;
};

/* The six-argument door -- pid + local vec + local count +
 * remote vec + remote count + flags all ride registers; r9 is
 * the x86_64 syscall ABI's sixth register; rcx/r11 are still
 * the clobbered pair. */
static inline long w25pv_sc6(long nr, unsigned long a1,
                             unsigned long a2, unsigned long a3,
                             unsigned long a4, unsigned long a5,
                             unsigned long a6)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    register unsigned long r6 __asm__("r9") = a6;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5),
                                       "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

static long w25pv_readv(long pid, const struct w25pv_iovec *liov,
                        unsigned long lcnt,
                        const struct w25pv_iovec *riov,
                        unsigned long rcnt)
{
    return w25pv_sc6(W25PV_SYS_process_vm_readv,
                     (unsigned long)pid, (unsigned long)liov,
                     lcnt, (unsigned long)riov, rcnt, 0);
}

static long w25pv_writev(long pid, const struct w25pv_iovec *liov,
                         unsigned long lcnt,
                         const struct w25pv_iovec *riov,
                         unsigned long rcnt)
{
    return w25pv_sc6(W25PV_SYS_process_vm_writev,
                     (unsigned long)pid, (unsigned long)liov,
                     lcnt, (unsigned long)riov, rcnt, 0);
}

#endif /* W25_PROCESS_VM_UART_H */
