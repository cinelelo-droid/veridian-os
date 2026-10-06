/* w25-itimer-uart.h -- the setitimer(2) layer over the shared
 * w25-proc-uart.h door + the w25-sig-uart.h signal layer: the
 * getitimer/setitimer syscalls, the uapi itimerval/timeval
 * layouts, the ITIMER_REAL/VIRTUAL/PROF which-constants and the
 * SIGALRM/SIGVTALRM/SIGPROF signo constants, and the signed
 * decimal printer the errno fields carry. Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers:
 *   sys_getitimer(which, itimerval*)                 nr 36
 *   sys_setitimer(which, itimerval* new, itimerval* old) nr 38
 *   sys_clock_gettime(clockid, timespec*)            nr 228
 *
 * The uapi itimerval is { it_interval, it_value } of timeval
 * { tv_sec, tv_usec } (two longs each, 32 bytes total).
 * which: ITIMER_REAL 0 (CLOCK_REALTIME hrtimer -> SIGALRM 14,
 * group-directed), ITIMER_VIRTUAL 1 (process utime cpu-timer ->
 * SIGVTALRM 26), ITIMER_PROF 2 (utime+stime -> SIGPROF 27);
 * a which > 2 earns -EINVAL. Kernel-side validation runs
 * timeval_valid on BOTH it_interval and it_value: tv_sec >= 0
 * and 0 <= tv_usec < 1,000,000, else -EINVAL. it_value zero
 * disarms; it_interval zero makes the arm a one-shot. The
 * expiry signal is a privileged kernel send (SEND_SIG_PRIV),
 * so the delivery's siginfo carries si_code == SI_KERNEL
 * (0x80) and no si_value payload -- standard non-realtime
 * signals: repeats while blocked coalesce onto the one
 * pending instance (no queue count to read back).
 */
#ifndef W25_ITIMER_UART_H
#define W25_ITIMER_UART_H

#include "w25-sig-uart.h"

#define W25IT_SYS_getitimer 36
#define W25IT_SYS_setitimer 38
#define W25IT_SYS_clock_gettime 228

#define W25IT_ITIMER_REAL    0
#define W25IT_ITIMER_VIRTUAL 1
#define W25IT_ITIMER_PROF    2

#define W25IT_SIGALRM   14
#define W25IT_SIGVTALRM 26
#define W25IT_SIGPROF   27

#define W25IT_SIG_BLOCK   0
#define W25IT_SIG_UNBLOCK 1

#define W25IT_SA_SIGINFO  0x00000004ul
#define W25IT_SA_RESTORER 0x04000000ul

#define W25IT_CLOCK_MONOTONIC 1
#define W25IT_SI_KERNEL 0x80
#define W25IT_EINVAL    22

struct w25it_timeval {
    long tv_sec;
    long tv_usec;
};

struct w25it_itimerval {
    struct w25it_timeval it_interval;
    struct w25it_timeval it_value;
};

static long w25it_getitimer(long which, struct w25it_itimerval *cur)
{
    return w25_sc2(W25IT_SYS_getitimer, (unsigned long)which,
                   (unsigned long)cur);
}

static long w25it_setitimer(long which,
                            const struct w25it_itimerval *newv,
                            struct w25it_itimerval *oldv)
{
    return w25_sc3(W25IT_SYS_setitimer, (unsigned long)which,
                   (unsigned long)newv, (unsigned long)oldv);
}

static long w25it_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25IT_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

/* Signed-decimal field printer -- the rc/errno/si_code fields
 * carry verbatim negatives (rc=-22 must land on the wire as
 * `-22`, not a clamped 0). */
static void w25it_ln_i64(struct w25_ln *l, long v)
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

#endif /* W25_ITIMER_UART_H */
