/* w25-ppoll-uart.h -- the ppoll(2)/pselect6(2) door over the
 * shared w25-proc-uart.h + w25-sig-uart.h layers: the two
 * precise-timeout wait syscalls, the pollfd/fd_set ABI shapes
 * they consume, the socketpair + pipe + timerfd readiness
 * sources the fd sets are built from, the itimerval the
 * signal legs ride, and the CLOCK_MONOTONIC reader every
 * elapsed-window bound measures against. Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_pselect6(n, inp, outp, exp, tsp, sigpack)  nr 270
 *   sys_ppoll(fds, nfds, tmo_p, sigmask, sigsetsize) nr 271
 *   sys_socketpair(domain, type, protocol, sv)     nr 53
 *   sys_timerfd_create(clk, flags)                 nr 283
 *   sys_timerfd_settime(fd, flags, new, old)       nr 286
 *   sys_setitimer(which, new, old)                 nr 38
 *   sys_clock_gettime(clk, ts)                     nr 228
 *
 * ppoll(2) waits on struct pollfd { int fd; short events;
 * short revents } -- POLLIN=0x0001 (the timerfd expiry and the
 * datagram byte both land POLLIN). A NULL fds / nfds=0 call is
 * the pure-sleep form: the timespec is the whole wait. The 4th
 * argument is a sigset_t (one u64 word on x86_64, _NSIG_WORDS
 * is 1) + sigsetsize 8: the kernel installs it for the wait
 * window atomically and restores the caller's mask on return
 * -- a signal arriving while the mask blocks it stays pending
 * and delivers on the restore path (the poll's own verdict is
 * untouched, so the masked-window leg's rc stays its timeout).
 *
 * pselect6(2) waits on fd_sets of 1024 bits = 128 bytes /
 * 16 u64 words; its 6th argument is NOT a bare sigset: the
 * uapi carries a pointer to a two-word pack { const sigset_t
 * *sigmask; size_t sigsetsize; } -- the lane passes a real
 * pack on the masked leg and NULL elsewhere.
 *
 * Verified kernel-side verdicts the legs record verbatim:
 *   timespec invalid (tv_sec < 0 or tv_nsec outside
 *       [0, 999999999]) -> -EINVAL on either door
 *   pollfd / fd_set pointer unmapped -> -EFAULT on either
 *       door
 *   a caught signal interrupting the unmasked wait -> -EINTR
 *   timeout expiry with no event -> rc 0; readiness -> the
 *       ready count.
 */
#ifndef W25_PPOLL_UART_H
#define W25_PPOLL_UART_H

#include "w25-sig-uart.h"

#define W25PP_SYS_pselect6        270
#define W25PP_SYS_ppoll           271
#define W25PP_SYS_socketpair      53
#define W25PP_SYS_timerfd_create  283
#define W25PP_SYS_timerfd_settime 286
#define W25PP_SYS_setitimer       38
#define W25PP_SYS_clock_gettime   228

#define W25PP_POLLIN  0x0001
#define W25PP_POLLOUT 0x0004

#define W25PP_AF_UNIX    1
#define W25PP_SOCK_DGRAM 2

#define W25PP_CLOCK_MONOTONIC 1
#define W25PP_ITIMER_REAL     0
#define W25PP_SIGALRM         14

#define W25PP_SA_SIGINFO  0x00000004ul
#define W25PP_SA_RESTORER 0x04000000ul

#define W25PP_SI_KERNEL 0x80
#define W25PP_SI_TIMER  (-2)

#define W25PP_EINTR  4
#define W25PP_EINVAL 22
#define W25PP_EFAULT 14

struct w25pp_pollfd {
    int fd;
    short events;
    short revents;
};

/* setitimer's itimerval: { it_interval, it_value } of timeval
 * { tv_sec, tv_usec } -- MICROseconds, unlike the timespec
 * legs' nanoseconds. */
struct w25pp_timeval {
    long tv_sec;
    long tv_usec;
};

struct w25pp_itimerval {
    struct w25pp_timeval it_interval;
    struct w25pp_timeval it_value;
};

/* timerfd_settime's itimerspec: two timespecs. */
struct w25pp_itimerspec {
    struct w25_timespec it_interval;
    struct w25_timespec it_value;
};

/* pselect6's 6th-argument pack: a pointer to { sigset
 * pointer, size } -- NOT the bare sigset ppoll takes. */
struct w25pp_sigpack {
    unsigned long ss;
    unsigned long ss_len;
};

/* The sixth-argument syscall form pselect6 needs (same shape
 * as w25-mmap-uart.h / w25-mremap-uart.h carry). */
static inline long w25pp_sc6(long nr, unsigned long a1,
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

static long w25pp_ppoll(struct w25pp_pollfd *fds, unsigned long nfds,
                        const struct w25_timespec *tmo,
                        const unsigned long *sigmask)
{
    return w25_sc5(W25PP_SYS_ppoll, (unsigned long)fds, nfds,
                   (unsigned long)tmo, (unsigned long)sigmask, 8);
}

static long w25pp_pselect6(int n, unsigned long *inp,
                           unsigned long *outp, unsigned long *exp,
                           const struct w25_timespec *tmo,
                           const struct w25pp_sigpack *sigpack)
{
    return w25pp_sc6(W25PP_SYS_pselect6, (unsigned long)n,
                     (unsigned long)inp, (unsigned long)outp,
                     (unsigned long)exp, (unsigned long)tmo,
                     (unsigned long)sigpack);
}

static long w25pp_socketpair(int domain, int type, int protocol,
                             int *sv)
{
    return w25_sc4(W25PP_SYS_socketpair, (unsigned long)domain,
                   (unsigned long)type, (unsigned long)protocol,
                   (unsigned long)sv);
}

static long w25pp_timerfd_create(long clk, long flags)
{
    return w25_sc2(W25PP_SYS_timerfd_create, (unsigned long)clk,
                   (unsigned long)flags);
}

static long w25pp_timerfd_settime(int fd, long flags,
                                  const struct w25pp_itimerspec *nv,
                                  struct w25pp_itimerspec *ov)
{
    return w25_sc4(W25PP_SYS_timerfd_settime, (unsigned long)fd,
                   (unsigned long)flags, (unsigned long)nv,
                   (unsigned long)ov);
}

static long w25pp_setitimer(long which,
                            const struct w25pp_itimerval *nv,
                            struct w25pp_itimerval *ov)
{
    return w25_sc3(W25PP_SYS_setitimer, (unsigned long)which,
                   (unsigned long)nv, (unsigned long)ov);
}

static long w25pp_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25PP_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

/* fd_set bit helpers -- 1024-bit sets, word index fd>>6. */
static void w25pp_fd_zero(unsigned long *set)
{
    int i;
    for (i = 0; i < 16; i++)
        set[i] = 0;
}

static void w25pp_fd_set(int fd, unsigned long *set)
{
    set[(unsigned long)fd >> 6] |= 1ul << (fd & 63);
}

static int w25pp_fd_isset(int fd, const unsigned long *set)
{
    return (set[(unsigned long)fd >> 6] >> (fd & 63)) & 1ul;
}

/* Signed-decimal field printer -- the rc/errno fields carry
 * verbatim negatives (rc=-4 / rc=-14 / rc=-22). */
static void w25pp_ln_i64(struct w25_ln *l, long v)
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

#endif /* W25_PPOLL_UART_H */
