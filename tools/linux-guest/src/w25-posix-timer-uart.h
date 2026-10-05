/* w25-posix-timer-uart.h -- the POSIX-timer layer over the shared
 * w25-proc-uart.h door + the w25-sig-uart.h signal layer: the
 * timer_* syscalls, the uapi sigevent/itimerspec layouts, the
 * CLOCK_MONOTONIC/SIGEV_SIGNAL/SI_TIMER constants, and the
 * signed-decimal and 16-hex-digit field printers the
 * w25-posix-timer persona needs. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers:
 *   sys_timer_create(clockid, sigevent*, timer_t*)    nr 222
 *   sys_timer_settime(tid, flags, new*, old*)          nr 223
 *   sys_timer_gettime(tid, itimerspec*)                nr 224
 *   sys_timer_getoverrun(tid)                          nr 225
 *   sys_timer_delete(tid)                              nr 226
 *   sys_clock_gettime(clockid, timespec*)              nr 228
 *
 * The uapi sigevent the kernel's copy_sigevent_from_user reads is
 * 64 bytes: sigval @0 (8B), signo @8, notify @12, pad @16..63.
 * SIGEV_SIGNAL == 0; the delivery's siginfo then carries
 * si_code == SI_TIMER == -2 with _timer = {si_tid @16,
 * si_overrun @20, si_sigval @24 (8B)} inside _sifields.
 * itimerspec is it_interval then it_value, timespec each.
 * timer_t on the raw syscall ABI is a 32-bit kernel timer id the
 * kernel writes into the caller's int cell.
 */
#ifndef W25_POSIX_TIMER_UART_H
#define W25_POSIX_TIMER_UART_H

#include "w25-sig-uart.h"

#define W25_SYS_timer_create     222
#define W25_SYS_timer_settime    223
#define W25_SYS_timer_gettime    224
#define W25_SYS_timer_getoverrun 225
#define W25_SYS_timer_delete     226
#define W25_SYS_clock_gettime    228

#define W25_CLOCK_MONOTONIC 1
#define W25_SIGEV_SIGNAL    0
#define W25_SI_TIMER        (-2)

struct w25_sigevent {
    unsigned long value;
    int signo;
    int notify;
    int _pad[12];
};

struct w25_itimerspec {
    struct w25_timespec it_interval;
    struct w25_timespec it_value;
};

static long w25_timer_create(long clk, struct w25_sigevent *sev,
                             unsigned int *tid)
{
    return w25_sc3(W25_SYS_timer_create, (unsigned long)clk,
                   (unsigned long)sev, (unsigned long)tid);
}

static long w25_timer_settime(unsigned int tid, int flags,
                              const struct w25_itimerspec *its,
                              struct w25_itimerspec *old)
{
    return w25_sc4(W25_SYS_timer_settime, (unsigned long)tid,
                   (unsigned long)flags, (unsigned long)its,
                   (unsigned long)old);
}

static long w25_timer_gettime(unsigned int tid,
                              struct w25_itimerspec *its)
{
    return w25_sc2(W25_SYS_timer_gettime, (unsigned long)tid,
                   (unsigned long)its);
}

static long w25_timer_getoverrun(unsigned int tid)
{
    return w25_sc1(W25_SYS_timer_getoverrun,
                   (unsigned long)tid);
}

static long w25_timer_delete(unsigned int tid)
{
    return w25_sc1(W25_SYS_timer_delete, (unsigned long)tid);
}

static long w25_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

/* Signed-decimal field printer -- the rc/errno/si_code fields
 * carry verbatim negatives (si_code == -2 must land on the wire
 * as `-2`, not a clamped 0). */
static void w25_ln_i64(struct w25_ln *l, long v)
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

/* 16-hex-digit u64 field printer -- the si_value round-trip
 * cookie is a full word. */
static void w25_ln_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

#endif /* W25_POSIX_TIMER_UART_H */
