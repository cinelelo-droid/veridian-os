/* w25-eventfd-uart.h -- the eventfd/timerfd door over the
 * shared w25-proc-uart.h layer: the anon-inode fd family this
 * lane exercises natively (eventfd2 for the counter +
 * semaphore semantics and the fork-shared counter leg,
 * timerfd_create/timerfd_settime/timerfd_gettime for the
 * oneshot + periodic expiration-count legs), the poll(2) wait
 * the readiness-transitions leg needs, and the clock_gettime
 * the itimerspec records read. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_poll(fds, nfds, timeout_ms)                nr 7
 *   sys_clock_gettime(clk, ts)                     nr 228
 *   sys_timerfd_create(clk, flags)                 nr 283
 *   sys_timerfd_settime(fd, flags, new, old)       nr 286
 *   sys_timerfd_gettime(fd, cur)                   nr 287
 *   sys_eventfd2(count, flags)                     nr 290
 *
 * eventfd2(count, flags): an 8-byte counter behind an fd.
 * Without EFD_SEMAPHORE a read returns the WHOLE counter and
 * resets it to 0 (accumulate semantics); with EFD_SEMAPHORE
 * each read returns 1 and decrements the counter by one
 * (counting-semaphore semantics). An empty NONBLOCK fd reads
 * -EAGAIN; writes add their u64 to the counter and a write
 * that would push the counter past ULLONG_MAX-1 answers
 * -EAGAIN instead (the saturated-write bound; a write of
 * ULLONG_MAX itself is -EINVAL). The counter is ONE shared
 * file description -- a fork() child's write lands in the
 * parent's read (no per-process copy).
 *
 * eventfd poll readiness: POLLIN only while the counter is
 * nonzero; POLLOUT while the counter is below ULLONG_MAX-1
 * (at least one unit writable). A fresh counter polls
 * POLLOUT-only; a nonzero counter polls POLLIN|POLLOUT; a
 * saturated counter polls POLLIN-only (POLLOUT withdrawn).
 *
 * timerfd_settime takes a struct itimerspec -- two timespecs
 * back to back: it_interval @0 (tv_sec @0, tv_nsec @8),
 * it_value @16 (tv_sec @16, tv_nsec @24). flags=0 arms a
 * RELATIVE timer; a nonzero it_value arms, all-zero disarms.
 * A one-shot fires once: the successful read returns 8 bytes,
 * the u64 expiration count 1. A periodic (it_interval > 0)
 * rearms every interval: the read returns the u64 count of
 * expirations accumulated since the last read. An unexpired
 * NONBLOCK fd reads -EAGAIN; timerfd_gettime reports the
 * current it_value (all-zero once a spent one-shot drains).
 *
 * poll(2): struct pollfd { int fd @0; short events @4;
 * short revents @6 } -- 8 bytes; POLLIN=0x0001,
 * POLLOUT=0x0004. The timerfd's POLLIN lands when the guest
 * kernel's timer wheel posts the expiry -- driven by the
 * guest's real LAPIC/PIT cadence (no canned injection path
 * on this carrier).
 */
#ifndef W25_EVENTFD_UART_H
#define W25_EVENTFD_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_poll             7
#define W25_SYS_clock_gettime    228
#define W25_SYS_timerfd_create   283
#define W25_SYS_timerfd_settime  286
#define W25_SYS_timerfd_gettime  287
#define W25_SYS_eventfd2         290

#define W25_CLOCK_MONOTONIC 1
#define W25_POLLIN          0x0001
#define W25_POLLOUT         0x0004

/* The NONBLOCK/CLOEXEC flag values are the O_ constants the
 * anon-inode fd families share (04000/02000000 octal). */
#define W25_TFD_NONBLOCK 0x800
#define W25_TFD_CLOEXEC  0x80000
#define W25_EFD_SEMAPHORE 1
#define W25_EFD_NONBLOCK  0x800
#define W25_EFD_CLOEXEC   0x80000

#define W25_EAGAIN 11

/* itimerspec: it_interval then it_value, two timespecs. */
struct w25_itimerspec {
    struct w25_timespec it_interval;
    struct w25_timespec it_value;
};

struct w25_pollfd {
    int fd;
    short events;
    short revents;
};

static long w25_poll(struct w25_pollfd *fds, unsigned long nfds,
                     long timeout_ms)
{
    return w25_sc3(W25_SYS_poll, (unsigned long)fds, nfds,
                   (unsigned long)timeout_ms);
}

static long w25_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

static long w25_timerfd_create(long clk, long flags)
{
    return w25_sc2(W25_SYS_timerfd_create, (unsigned long)clk,
                   (unsigned long)flags);
}

static long w25_timerfd_settime(int fd, long flags,
                                const struct w25_itimerspec *nv,
                                struct w25_itimerspec *ov)
{
    return w25_sc4(W25_SYS_timerfd_settime, (unsigned long)fd,
                   (unsigned long)flags, (unsigned long)nv,
                   (unsigned long)ov);
}

static long w25_timerfd_gettime(int fd, struct w25_itimerspec *cur)
{
    return w25_sc2(W25_SYS_timerfd_gettime, (unsigned long)fd,
                   (unsigned long)cur);
}

static long w25_eventfd2(unsigned long count, long flags)
{
    return w25_sc2(W25_SYS_eventfd2, count, (unsigned long)flags);
}

#endif /* W25_EVENTFD_UART_H */
