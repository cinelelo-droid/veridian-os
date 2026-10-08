/* w25-restart-syscall-uart.h -- the restart_syscall door over the
 * shared w25-proc-uart.h layer: syscall nr 219 (the kernel-internal
 * resume door -- replays task->restart_block.fn for a syscall that
 * returned -ERESTART_RESTARTBLOCK), plus the signal/timer staging
 * doors the persona needs to build and interrupt a real restartable
 * sleep, and the verdict constants. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)           nr 13
 *   sys_nanosleep(rqtp, rmtp)                              nr 35
 *   sys_kill(pid, sig)                                     nr 62
 *   sys_restart_syscall()                                  nr 219
 *   sys_clock_gettime(clk, ts)                             nr 228
 *   sys_clock_nanosleep(clk, flags, rqtp, rmtp)            nr 230
 *
 * The restart_syscall contract (kernel/time/hrtimer.c +
 * arch/x86/kernel/signal.c, all verdicts MEASURED on the host's
 * 6.8.0-1061-aws BEFORE the guest run -- kernel/logs/
 * w25-restart-syscall/host-probe.log): sys_restart_syscall takes
 * NO arguments and runs current->restart_block.fn() -- a fresh task
 * carries do_no_restart_syscall, so a raw call answers -EINTR.
 * The ax=__NR_restart_syscall rewind that performs the real replay
 * lives in arch_do_signal_or_restart's no-signal-to-deliver
 * branch -- and the no-deliverable condition is user-stageable:
 * a SIG_BLOCK-masked kill landing mid-nanosleep drives the same
 * internal rewind (strace: restart_syscall(...) = 0, the sleep
 * completes rc=0; corr host re-probe). When a handler IS
 * delivered, handle_signal converts BOTH
 * -ERESTART_RESTARTBLOCK and -ERESTARTNOHAND to a user-visible
 * -EINTR regardless of SA_RESTART. Measured truth: a nanosleep
 * interrupted by a handled signal arms the block internally
 * (rmtp copyout proves the RESTARTBLOCK path) and the follow-on
 * POST-handler direct nr-219 call answers -EINTR -- yet inside
 * the delivered handler itself (pre-rt_sigreturn) a raw nr-219
 * DOES replay the armed block (~1920ms -> 0, corr re-probe).
 * fork gives the
 * child a fresh block (copy_process re-inits it): a child of an
 * armed parent still answers -EINTR. Absolute clock_nanosleep arms
 * no restart at all (mode==ABS -> -ERESTARTNOHAND, no
 * set_restart_fn). Every nanosleep-family entry also resets
 * restart_block.fn = do_no_restart_syscall at syscall entry.
 * Guest kernel (Alpine 6.6.14-0-virt) kallsyms carries
 * __do_sys_restart_syscall + sys_restart_syscall +
 * do_no_restart_syscall + hrtimer_nanosleep_restart -- the door is
 * LIVE (the __x64_sys_ naming variant is absent on this tree; the
 * sys_/__do_sys_ forms are the committed names).
 *
 * Errno surfaces the legs record verbatim: -EINTR (4) the universal
 * no-block/disarmed verdict, -ENOSYS (38) only on a kernel that
 * never registered nr 219 (the honesty fork), plus the staging
 * doors' own verdicts (sigaction/kill 0, nanosleep -EINTR).
 *
 */
#ifndef W25_RESTART_SYSCALL_UART_H
#define W25_RESTART_SYSCALL_UART_H

#include "w25-proc-uart.h"

/* mmap-style sixth-arg door -- needed only for the register-junk
 * insensitivity leg (nr 219 takes no args; stuffing all six
 * argument registers proves the kernel reads none of them). */
static inline long w25_sc6(long nr, unsigned long a1,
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

#define W25RS_SYS_rt_sigaction    13
#define W25RS_SYS_nanosleep       35
#define W25RS_SYS_kill            62
#define W25RS_SYS_restart_syscall 219
#define W25RS_SYS_clock_gettime   228
#define W25RS_SYS_clock_nanosleep 230
#define W25RS_SYS_rt_sigreturn    15

#define W25RS_SIGALRM 14

#define W25RS_TIMER_ABSTIME 1
#define W25RS_CLOCK_REALTIME  0
#define W25RS_CLOCK_MONOTONIC 1

#define W25RS_SA_RESTORER 0x04000000ul
#define W25RS_SA_RESTART  0x10000000ul

#define W25RS_EINTR    4
#define W25RS_EBADF    9
#define W25RS_EFAULT  14
#define W25RS_EINVAL  22
#define W25RS_ENOSYS  38

/* kernel sigaction for x86_64 rt_sigaction: handler, flags,
 * restorer, mask -- 32 bytes (the w25fv shape). */
struct w25rs_ksa {
    void (*handler)(int);
    unsigned long flags;
    void (*restorer)(void);
    unsigned long mask;
};

static long w25rs_restart(void)
{
    return w25_sc0(W25RS_SYS_restart_syscall);
}

/* Junk-register door: six nonzero argument registers on the
 * zero-arg nr 219 -- the kernel must answer identically. */
static long w25rs_restart_junk(void)
{
    return w25_sc6(W25RS_SYS_restart_syscall, 0x11UL, 0x22UL,
                   0x33UL, 0x44UL, 0x55UL, 0x66UL);
}

static long w25rs_nanosleep(long sec, long nsec,
                            struct w25_timespec *rm)
{
    struct w25_timespec ts;
    ts.tv_sec = sec;
    ts.tv_nsec = nsec;
    return w25_sc2(W25RS_SYS_nanosleep, (unsigned long)&ts,
                   (unsigned long)rm);
}

static long w25rs_clock_nanosleep(long clk, long flags,
                                  const struct w25_timespec *rq,
                                  struct w25_timespec *rm)
{
    return w25_sc4(W25RS_SYS_clock_nanosleep, (unsigned long)clk,
                   (unsigned long)flags, (unsigned long)rq,
                   (unsigned long)rm);
}

static long w25rs_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25RS_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

static long w25rs_kill(long pid, long sig)
{
    return w25_sc2(W25RS_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

static long w25rs_sigaction(long sig, const struct w25rs_ksa *act,
                            struct w25rs_ksa *oact)
{
    /* kernel x86_64 requires sigsetsize == sizeof(sigset_t) = 8 */
    return w25_sc4(W25RS_SYS_rt_sigaction, (unsigned long)sig,
                   (unsigned long)act, (unsigned long)oact, 8);
}

/* x86-64 requires SA_RESTORER: without it __setup_rt_frame fails
 * outright (there is no vDSO fallback restorer on this ISA) and
 * the pending signal kills the task with an SI_KERNEL SIGSEGV.
 * The trampoline issues rt_sigreturn (15); a plain handler `ret`
 * lands here, so it must be real code (the w25fv shape). */
static void w25rs_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

/* Signed decimal for negative-rc fields. */
static void w25rs_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_RESTART_SYSCALL_UART_H */
