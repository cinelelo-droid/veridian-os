/* w25-process-madvise-uart.h -- the process_madvise(2) door
 * over the w25-pt-uart.h mid-layer (mmap/munmap/mlock/sc6)
 * and the frozen shared w25-proc-uart.h: the pidfd-gated
 * "run madvise(2) advice on ANOTHER task's address space"
 * syscall plus the pidfd_open mint the door needs and the
 * kill/setuid/wait4 victim + priv-drop orchestration.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here (verified against
 * arch/x86/entry/syscalls/syscall_64.tbl -- the generic
 * table keeps the same numbers at these slots):
 *   sys_kill(pid, sig)                              nr 62
 *   sys_getuid                                      nr 102
 *   sys_setuid                                      nr 105
 *   sys_mlock/munlock(addr, len)                    nr 149/150
 *   sys_pidfd_open(pid, flags)                      nr 434
 *   sys_process_madvise(pidfd, vec, vlen, adv, fl)  nr 440
 * (fork 57 / pipe 22 / wait4 61 / getpid 39 / getppid 110 /
 * nanosleep 35 / exit_group 231 ride the shared header;
 * mmap 9 / munmap 11 / exit 60 ride pt-uart.)
 *
 * process_madvise(pidfd, vec, vlen, advice, flags) --
 * v5.10+ (mm/madvise.c). v6.8 gate order, verified against
 * upstream SYSCALL_DEFINE5(process_madvise):
 *
 *   flags != 0                      -> -EINVAL        (FIRST)
 *   iter = import_iovec(DEST, vec, vlen, UIO_FASTIOV)
 *                                   -> -EFAULT vec base unmapped
 *                                   -> -EINVAL vlen > UIO_MAXIOV
 *                                      (vlen=0 legal: total_len 0)
 *   task = pidfd_get_task(pidfd)    -> -EBADF bogus/closed fd,
 *                                      -EBADF valid non-pidfd fd
 *                                      (kernel/fork.c pidfd_pid:
 *                                      f_op != pidfd_fops),
 *                                      -ESRCH dead/reaped pid
 *   !process_madvise_behavior_valid -> -EINVAL
 *     (accepts ONLY {MADV_COLD 20, MADV_PAGEOUT 21,
 *      MADV_WILLNEED 3, MADV_COLLAPSE 25})
 *   mm = mm_access(task, PTRACE_MODE_READ_FSCREDS)
 *                                   -> -ESRCH NULL mm,
 *                                      -EACCES ptrace deny
 *                                      (mm/fork.c translates
 *                                      !ptrace_may_access to
 *                                      ERR_PTR(-EACCES) -- the
 *                                      dispatch sketch's "EPERM
 *                                      on ptrace deny" is wrong:
 *                                      EPERM is CAP_SYS_NICE only)
 *   !capable(CAP_SYS_NICE)          -> -EPERM        (init
 *                                      userns check -- a
 *                                      userns-root caller in
 *                                      -Urn STILL fails here)
 *   then the do_madvise walk:
 *     success returns BYTES ADVISED (not 0) --
 *     ret = total_len - iov_iter_count(&iter)
 *     unmapped target range         -> -ENOMEM
 *     VM_LOCKED vma + COLD/PAGEOUT  -> -EINVAL
 *     misaligned iov_base           -> -EINVAL
 *     MADV_COLLAPSE on ineligible   -> -EINVAL
 *
 * The persona measures that taxonomy honestly; the counted
 * marks carry the live verdicts.
 *
 * US-ASCII only.
 */
#ifndef W25_PROCESS_MADVISE_UART_H
#define W25_PROCESS_MADVISE_UART_H

#include "w25-pt-uart.h"

#define W25MV_SYS_kill              62
#define W25MV_SYS_getuid            102
#define W25MV_SYS_setuid            105
#define W25MV_SYS_mlock             149
#define W25MV_SYS_munlock           150
#define W25MV_SYS_sched_setaffinity 203
#define W25MV_SYS_pidfd_open        434
#define W25MV_SYS_process_madvise   440

#define W25MV_SIGKILL 9
#define W25MV_SIGCHLD 17

#define W25MV_EPERM   1
#define W25MV_ESRCH   3
#define W25MV_EINTR   4
#define W25MV_EBADF   9
#define W25MV_ENOMEM  12
#define W25MV_EACCES  13
#define W25MV_EFAULT  14
#define W25MV_EINVAL  22
#define W25MV_ENOSYS  38

/* madvise(2) advice values -- the only classes
 * process_madvise_behavior_valid accepts on v6.8. */
#define W25MV_MADV_WILLNEED 3
#define W25MV_MADV_DONTNEED 4
#define W25MV_MADV_COLD     20
#define W25MV_MADV_PAGEOUT  21
#define W25MV_MADV_COLLAPSE 25

/* iovec(2) scatter element -- process_madvise drives advice
 * on TARGET-mm ranges described by these. Lane-local: the
 * frozen headers carry no iovec. */
struct w25mv_iovec {
    void *iov_base;
    unsigned long iov_len;
};

static long w25mv_kill(long pid, long sig)
{
    return w25_sc2(W25MV_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

static long w25mv_getuid(void)
{
    return w25_sc0(W25MV_SYS_getuid);
}

static long w25mv_setuid(long uid)
{
    return w25_sc1(W25MV_SYS_setuid, (unsigned long)uid);
}

static long w25mv_mlock(void *addr, unsigned long len)
{
    return w25_sc2(W25MV_SYS_mlock, (unsigned long)addr, len);
}

static long w25mv_munlock(void *addr, unsigned long len)
{
    return w25_sc2(W25MV_SYS_munlock, (unsigned long)addr, len);
}

static long w25mv_setaffinity(long pid, unsigned long len,
                            const void *mask)
{
    return w25_sc3(W25MV_SYS_sched_setaffinity,
                   (unsigned long)pid, len, (unsigned long)mask);
}

static long w25mv_pidfd_open(long pid, long flags)
{
    return w25_sc2(W25MV_SYS_pidfd_open, (unsigned long)pid,
                   (unsigned long)flags);
}

static long w25mv_pmadvise(int pidfd,
                           const struct w25mv_iovec *vec,
                           unsigned long vlen, long advice,
                           unsigned long flags)
{
    return w25_sc5(W25MV_SYS_process_madvise,
                   (unsigned long)pidfd, (unsigned long)vec,
                   vlen, (unsigned long)advice, flags);
}

#endif /* W25_PROCESS_MADVISE_UART_H */
