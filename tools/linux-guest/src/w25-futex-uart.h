/* w25-futex-uart.h -- the futex wait/wake door over the shared
 * w25-proc-uart.h + w25-pt-uart.h layers: the lane-local
 * extras the w25-futex persona needs (a timeout-carrying futex
 * call, CLOCK_MONOTONIC reads for the ETIMEDOUT leg, the errno
 * magnitudes, and a signed-decimal line field for negative
 * rcs). Including the pt door reuses its proven clone/mmap/
 * futex/gettid machinery -- the pinned headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers added here:
 *   sys_futex(uaddr, op, val, timeout, uaddr2, val3)   nr 202
 *   sys_clock_gettime(clk, ts)                         nr 228
 *
 * futex(2) argument order on x86_64: rdi uaddr, rsi op,
 * rdx val, r10 timeout -- arg4 is the timeout pointer for
 * FUTEX_WAIT/FUTEX_WAIT_PRIVATE (NULL = unbounded). The
 * pt header's w25_futex pins arg4 to NULL; the tmo leg
 * needs a real timespec pointer on r10, so the w25fu door
 * takes it as an explicit fourth parameter -- callers pass
 * NULL for every unbounded wait/wake so r10 never carries
 * last-call garbage (the EFAULT/accidental-timespec hazard
 * the pt door documents).
 *
 * The ETIMEDOUT leg's measured delta is in the guest's own
 * CLOCK_MONOTONIC domain -- the kernel's futex timeout and
 * clock_gettime share that timebase, so the printed ms is an
 * honest elapsed-time record regardless of how the guest TSC
 * races the host wall.
 */
#ifndef W25_FUTEX_UART_H
#define W25_FUTEX_UART_H

#include "w25-pt-uart.h"

#define W25FU_SYS_clock_gettime 228
#define W25FU_CLOCK_MONOTONIC   1

/* errno magnitudes the legs match on (futex rcs ride the
 * negative-return convention: -EAGAIN / -ETIMEDOUT). */
#define W25FU_EAGAIN     11
#define W25FU_ETIMEDOUT  110

/* The 4-arg futex door: uaddr/op/val + explicit timeout
 * pointer on r10 (NULL = unbounded wait; WAKE ignores it).
 * FUTEX_WAIT on a shared word is op 0, FUTEX_WAKE op 1;
 * OR W25_FUTEX_PRIVATE (0x80) for the per-mm private queue
 * -- both threads share the mm via CLONE_VM, so the private
 * rendezvous resolves. NOTE the one asymmetry that matters:
 * the kernel's CLONE_CHILD_CLEARTID exit wake keys on the
 * mm (shared), so the ctid join wait must ride FUTEX_WAIT
 * shared -- a _PRIVATE wait there sleeps through the exit
 * wake forever (the pt lane's recorded lesson). */
static long w25fu_futex(int *uaddr, int op, int val,
                        const struct w25_timespec *timeout)
{
    return w25_sc4(W25_SYS_futex, (unsigned long)uaddr,
                   (unsigned long)op, (unsigned long)val,
                   (unsigned long)timeout);
}

static long w25fu_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25FU_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

/* Signed-decimal field printer: futex rcs are negative on
 * refusal paths (-EAGAIN/-ETIMEDOUT), and the ledger line
 * records them verbatim -- the shared w25_ln_u32 helper would
 * print the unsigned wrap. Same shape the syncfs door
 * carries. */
static void w25fu_ln_i64(struct w25_ln *l, long v)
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

#endif /* W25_FUTEX_UART_H */
