/* w25-process-mrelease-uart.h -- the process_mrelease(2) door
 * over the w25-pt-uart.h mid-layer (mmap/munmap/yield/sc6)
 * and the frozen shared w25-proc-uart.h: the pidfd-gated
 * "release a dying task's mm right now" syscall plus the
 * pidfd_open mint the door needs and the kill/setuid/wait4
 * victim orchestration. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (verified against
 * arch/x86/entry/syscalls/syscall_64.tbl -- the generic
 * table keeps the same numbers at these slots):
 *   sys_kill(pid, sig)                              nr 62
 *   sys_getuid/getgid                               nr 102/104
 *   sys_setuid/setgid                               nr 105/107
 *   sys_pidfd_open(pid, flags)                      nr 434
 *   sys_process_mrelease(pidfd, flags)              nr 448
 * (fork 57 / pipe 22 / wait4 61 / getpid 39 /
 * nanosleep 35 / exit_group 231 ride the shared header;
 * mmap 9 / munmap 11 / sched_yield 24 ride pt-uart.)
 *
 * process_mrelease(pidfd, flags) -- v5.15+ (introduced in
 * mm/madvise.c, moved to mm/oom_kill.c for v6.1; the v5.15
 * oom_kill.c body is already the same shape):
 *
 *   if (flags)                    -> -EINVAL
 *   pid = pidfd_get_pid(pidfd)    -> -EBADF bogus fd,
 *                                  -EBADF valid non-pidfd fd
 *                                  (kernel/fork.c pidfd_pid:
 *                                  f_op != pidfd_fops)
 *   task = get_pid_task(pid)      -> -ESRCH dead/reaped pid
 *   p = find_lock_task_mm(task)   -> -ESRCH task group has no
 *                                  mm left (all threads exited)
 *   task_will_free_mem(p)         -> the DYING gate:
 *       sig->flags & SIGNAL_GROUP_EXIT   (set at fatal-signal
 *           SEND time -- kernel/signal.c complete_signal)
 *       or single-thread PF_EXITING
 *       (MMF_OOM_SKIP on the mm makes this false, which is
 *       how the already-released answer is produced)
 *   not dying && !MMF_OOM_SKIP    -> -EINVAL
 *   not dying && MMF_OOM_SKIP     -> 0 (already released --
 *                                  the "concurrent release"
 *                                  race answer is success, not
 *                                  an error)
 *   dying: mmap_read_lock_killable then __oom_reap_task_mm
 *                                  -> 0 / -EAGAIN / -EINTR
 *   CONFIG_MMU off                -> -ENOSYS
 *
 * *** There is NO credential check anywhere in the 5.15+
 * body: no ptrace_may_access, no mm_access, no uid compare.
 * A caller of ANY uid may release ANY dying task's private
 * anon + file pages -- the dying-or-already-released state
 * machine IS the whole permission model. The ptrace-access-
 * mode / CAP_SYS_PTRACE gate the older sketches quote never
 * shipped on this door: even the v5.15 original carries no
 * creds check (verified against v5.15 + v6.6 mm/oom_kill.c
 * and kernel/pid.c pidfd_get_task). ***
 *
 * The measured-victim consequence: a merely-sleeping or
 * SIGSTOP-frozen task is NOT releasable (-EINVAL). The
 * positive-measure sequence this lane drives is the real
 * one Android lmkd uses: the victim holds private anon
 * pages, frozen via SIGSTOP (mm held, cannot run);
 * kill(SIGKILL) sets SIGNAL_GROUP_EXIT at send time; while
 * the victim is still unreaped and still holds mm -- on the
 * guest's single vCPU it cannot be scheduled while init
 * runs -- the release frees every page; /proc/<pid>/status
 * VmRSS drops to ~0 BEFORE the reap; a second release on
 * the same still-dying pidfd short-circuits 0 via
 * MMF_OOM_SKIP; after wait4 reaps, the pinned pidfd
 * answers -ESRCH (the descriptor pins the pid object, not
 * the task).
 */
#ifndef W25_PROCESS_MRELEASE_UART_H
#define W25_PROCESS_MRELEASE_UART_H

#include "w25-pt-uart.h"

#define W25MRE_SYS_rt_sigprocmask    14
#define W25MRE_SYS_kill              62
#define W25MRE_SYS_getuid            102
#define W25MRE_SYS_getgid            104
#define W25MRE_SYS_setuid            105
#define W25MRE_SYS_setgid            107
#define W25MRE_SYS_pidfd_open        434
#define W25MRE_SYS_process_mrelease  448
#define W25MRE_SYS_sched_setaffinity 203
#define W25MRE_SYS_sched_getscheduler 145
#define W25MRE_SYS_sched_setscheduler 144

#define W25MRE_SCHED_FIFO 1

struct w25mre_sched_param {
    int priority;
};

#define W25MRE_SIGHUP 1
#define W25MRE_SIGKILL 9
#define W25MRE_SIGSTOP 19
#define W25MRE_SIGCHLD 17
#define W25MRE_SIG_BLOCK 0

#define W25MRE_WUNTRACED 0x2

#define W25MRE_EPERM   1
#define W25MRE_ESRCH   3
#define W25MRE_EINTR   4
#define W25MRE_EBADF   9
#define W25MRE_EAGAIN  11
#define W25MRE_EINVAL  22
#define W25MRE_ENOSYS  38

static long w25mre_sigprocmask(long how, const void *set,
                            unsigned long sigsetsize)
{
    return w25_sc4(W25MRE_SYS_rt_sigprocmask, (unsigned long)how,
                   (unsigned long)set, 0, sigsetsize);
}

static long w25mre_setaffinity(long pid, unsigned long len,
                            const void *mask)
{
    return w25_sc3(W25MRE_SYS_sched_setaffinity, (unsigned long)pid,
                   len, (unsigned long)mask);
}

static long w25mre_getscheduler(long pid)
{
    return w25_sc1(W25MRE_SYS_sched_getscheduler, (unsigned long)pid);
}

static long w25mre_setscheduler(long pid, long policy,
                               const struct w25mre_sched_param *p)
{
    return w25_sc3(W25MRE_SYS_sched_setscheduler,
                   (unsigned long)pid, (unsigned long)policy,
                   (unsigned long)p);
}

static long w25mre_kill(long pid, long sig)
{
    return w25_sc2(W25MRE_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

static long w25mre_getuid(void)
{
    return w25_sc0(W25MRE_SYS_getuid);
}

static long w25mre_getgid(void)
{
    return w25_sc0(W25MRE_SYS_getgid);
}

static long w25mre_setuid(long uid)
{
    return w25_sc1(W25MRE_SYS_setuid, (unsigned long)uid);
}

static long w25mre_setgid(long gid)
{
    return w25_sc1(W25MRE_SYS_setgid, (unsigned long)gid);
}

static long w25mre_pidfd_open(long pid, long flags)
{
    return w25_sc2(W25MRE_SYS_pidfd_open, (unsigned long)pid,
                   (unsigned long)flags);
}

static long w25mre_process_mrelease(int pidfd,
                                   unsigned long flags)
{
    return w25_sc2(W25MRE_SYS_process_mrelease,
                   (unsigned long)pidfd, flags);
}

#endif /* W25_PROCESS_MRELEASE_UART_H */
