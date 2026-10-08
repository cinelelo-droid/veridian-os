/* w25-epoll-pwait2-uart.h -- the epoll_pwait2(2) door over the
 * shared w25-proc-uart.h + w25-sig-uart.h layers: the
 * 64-bit-timespec wait door (x86_64 nr 441), the epoll trio
 * the interest set is built from (create1/ctl/wait for the
 * parity leg), the pipe + eventfd2 + timerfd readiness
 * sources, and the CLOCK_MONOTONIC reader every elapsed
 * bound measures against. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_epoll_pwait2(epfd, events, maxevents,
 *                    const struct timespec *tmo,
 *                    const sigset_t *sigmask,
 *                    size_t sigsetsize)          nr 441
 *   sys_epoll_wait(epfd, events, max, timeout_ms) nr 232
 *   sys_epoll_ctl(epfd, op, fd, event)            nr 233
 *   sys_epoll_create1(flags)                      nr 291
 *   sys_timerfd_create(clk, flags)                nr 283
 *   sys_timerfd_settime(fd, flags, new, old)      nr 286
 *   sys_eventfd2(count, flags)                    nr 290
 *   sys_clock_gettime(clk, ts)                    nr 228
 *
 * epoll_pwait2(2) is epoll_wait(2) re-armed with the
 * poll-family precise wait grammar: timeout_ms:int is
 * replaced by `const struct timespec *` (nanosecond
 * precision -- NULL means infinite), and a non-NULL sigmask
 * installs for the wait window atomically then restores on
 * return (a signal the mask blocks stays pending and
 * delivers on the restore path; a caught signal on the
 * unmasked wait answers -EINTR). nr 441 landed in 5.11.
 *
 * Verified kernel-side verdicts the legs record verbatim
 * (host-probed on 6.8.0-1061-aws):
 *   sigsetsize must be sizeof(sigset_t)/8 == 8 on this ABI
 *       -- every wrong size (0..17 != 8, 128) -> -EINVAL,
 *       but ONLY when sigmask is non-NULL (NULL mask skips
 *       the check entirely)
 *   timespec invalid (tv_sec < 0 or tv_nsec outside
 *       [0, 999999999]) -> -EINVAL
 *   maxevents <= 0 -> -EINVAL
 *   events/timespec/sigset pointer unmapped -> -EFAULT;
 *       the events leg only faults when an event is READY
 *       to copy out (a bare timeout never touches it)
 *   {tv_sec=0, tv_nsec=1} minimum-sleep -> rc=0 after the
 *       kernel's real granularity (recorded verbatim)
 */
#ifndef W25_EPOLL_PWAIT2_UART_H
#define W25_EPOLL_PWAIT2_UART_H

#include "w25-sig-uart.h"

#define W25PW_SYS_epoll_pwait2    441
#define W25PW_SYS_epoll_wait      232
#define W25PW_SYS_epoll_ctl       233
#define W25PW_SYS_epoll_create1   291
#define W25PW_SYS_timerfd_create  283
#define W25PW_SYS_timerfd_settime 286
#define W25PW_SYS_eventfd2        290
#define W25PW_SYS_clock_gettime   228

#define W25PW_CLOCK_MONOTONIC 1

#define W25PW_EPOLLIN   0x00000001u
#define W25PW_EPOLL_CTL_ADD 1
#define W25PW_EPOLL_CTL_DEL 2
#define W25PW_EPOLL_CTL_MOD 3
#define W25PW_EPOLL_CLOEXEC 0x80000

#define W25PW_TFD_NONBLOCK 0x800
#define W25PW_TFD_CLOEXEC  0x80000
#define W25PW_EFD_NONBLOCK 0x800
#define W25PW_EFD_CLOEXEC  0x80000

/* W25_SIGUSR1 / W25_SA_SIGINFO / W25_SA_RESTORER / W25_SIGBIT
 * ride in from w25-sig-uart.h; SI_USER is the si_code a
 * kill(2)-origin delivery latches. */
#define W25PW_SI_USER 0

#define W25PW_EINTR  4
#define W25PW_EINVAL 22
#define W25PW_EFAULT 14
#define W25PW_EAGAIN 11

/* The kernel's packed 12-byte epoll_event: u32 events @0,
 * u64 data @4 (the parity leg compares the data cookie
 * verbatim across both wait doors). */
struct w25pw_epoll_event {
    unsigned int events;
    unsigned long long data;
} __attribute__((packed));

/* timerfd_settime's itimerspec: two timespecs. */
struct w25pw_itimerspec {
    struct w25_timespec it_interval;
    struct w25_timespec it_value;
};

/* The sixth-argument syscall form epoll_pwait2 needs (same
 * shape as w25-ppoll-uart.h / w25-mmap-uart.h carry; the
 * frozen proc-uart.h tops out at w25_sc5). */
static inline long w25pw_sc6(long nr, unsigned long a1,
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

static long w25pw_pwait2(int epfd, struct w25pw_epoll_event *evs,
                         long max, const struct w25_timespec *tmo,
                         const unsigned long *sigmask,
                         unsigned long sigsetsize)
{
    return w25pw_sc6(W25PW_SYS_epoll_pwait2, (unsigned long)epfd,
                     (unsigned long)evs, (unsigned long)max,
                     (unsigned long)tmo, (unsigned long)sigmask,
                     sigsetsize);
}

static long w25pw_epoll_wait(int epfd, struct w25pw_epoll_event *evs,
                             long max, long timeout_ms)
{
    return w25_sc4(W25PW_SYS_epoll_wait, (unsigned long)epfd,
                   (unsigned long)evs, (unsigned long)max,
                   (unsigned long)timeout_ms);
}

static long w25pw_epoll_ctl(int epfd, long op, int fd,
                            struct w25pw_epoll_event *ev)
{
    return w25_sc4(W25PW_SYS_epoll_ctl, (unsigned long)epfd,
                   (unsigned long)op, (unsigned long)fd,
                   (unsigned long)ev);
}

static long w25pw_epoll_create1(long flags)
{
    return w25_sc1(W25PW_SYS_epoll_create1, (unsigned long)flags);
}

static long w25pw_timerfd_create(long clk, long flags)
{
    return w25_sc2(W25PW_SYS_timerfd_create, (unsigned long)clk,
                   (unsigned long)flags);
}

static long w25pw_timerfd_settime(int fd, long flags,
                                  const struct w25pw_itimerspec *nv,
                                  struct w25pw_itimerspec *ov)
{
    return w25_sc4(W25PW_SYS_timerfd_settime, (unsigned long)fd,
                   (unsigned long)flags, (unsigned long)nv,
                   (unsigned long)ov);
}

static long w25pw_eventfd2(unsigned long count, long flags)
{
    return w25_sc2(W25PW_SYS_eventfd2, count, (unsigned long)flags);
}

static long w25pw_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25PW_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

/* Signed-decimal field printer -- the rc/errno fields carry
 * verbatim negatives (rc=-4 / rc=-14 / rc=-22). */
static void w25pw_ln_i64(struct w25_ln *l, long v)
{
    unsigned long u;
    if (v < 0) {
        if (l->n < W25_LN_MAX - 2)
            l->b[l->n++] = '-';
        u = (unsigned long)(-v);
    } else {
        u = (unsigned long)v;
    }
    w25_ln_u32(l, u);
}

#endif /* W25_EPOLL_PWAIT2_UART_H */
