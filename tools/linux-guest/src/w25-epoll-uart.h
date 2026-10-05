/* w25-epoll-uart.h -- the epoll door over the shared
 * w25-proc-uart.h layer: the epoll_create1/epoll_ctl/
 * epoll_wait trio the w25-epoll persona needs plus the
 * evented-fd families it multiplexes (timerfd, eventfd2)
 * and the socketpair the EPOLLET edge-semantics leg needs.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_socketpair(domain, type, protocol, sv)      nr 53
 *   sys_epoll_wait(epfd, events, max, timeout_ms)   nr 232
 *   sys_epoll_ctl(epfd, op, fd, event)              nr 233
 *   sys_epoll_create1(flags)                        nr 291
 *     (fix corr-w25-epoll F-1: this door carried nr
 *      213 = sys_epoll_create, the legacy call whose
 *      positive `size` hint is ignored -- the persona's
 *      EPOLL_CLOEXEC flags value was consumed as that
 *      hint and the named call never dispatched; nr 291
 *      is sys_epoll_create1(flags) and applies CLOEXEC)
 *   sys_clock_gettime(clk, ts)                      nr 228
 *   sys_timerfd_create(clk, flags)                  nr 283
 *   sys_timerfd_settime(fd, flags, new, old)        nr 286
 *   sys_eventfd2(count, flags)                      nr 290
 *
 * struct epoll_event is 12 bytes packed: u32 events @0,
 * u64 data @4 (the kernel packs it -- no padding to 8).
 * EPOLL_CTL op codes: ADD=1 registers the fd+event into the
 * interest list, DEL=2 removes it (event arg ignored --
 * pass NULL), MOD=3 replaces the registered mask+data.
 * EPOLLIN=0x001 marks the fd readable; EPOLLET=1<<31 arms
 * edge-triggered delivery (a report only on a readiness
 * transition, never on a still-ready state); without it the
 * default is level-triggered (a report on every wait while
 * the fd stays ready).
 *
 * timerfd_settime takes a struct itimerspec -- two timespecs
 * back to back: it_interval @0 (tv_sec @0, tv_nsec @8),
 * it_value @16 (tv_sec @16, tv_nsec @24). flags=0 arms a
 * RELATIVE timer; a nonzero it_value arms, all-zero disarms.
 * A successful read(2) on the fd returns 8 bytes: the u64
 * count of expirations since the last read (>=1 when the
 * timer really fired; -EAGAIN on an unexpired NONBLOCK fd).
 * An unread expiry keeps the fd readable: under level
 * triggering epoll_wait re-reports it on every call until a
 * read drains it.
 *
 * eventfd2(count, flags): an 8-byte counter behind an fd.
 * A read on a nonzero counter returns the whole counter and
 * resets it to 0; an empty NONBLOCK fd reads -EAGAIN. The
 * counter being nonzero is the fd's readable state, so a
 * level-triggered interest keeps reporting until a read
 * drains it -- the second epoll_wait in the lvl/evl legs
 * proves re-report without any new write.
 *
 * socketpair(AF_UNIX=1, SOCK_STREAM|NONBLOCK|CLOEXEC, 0,
 * sv): a connected pair of kernel-internal stream sockets,
 * both fds returned by the one call. The EPOLLET leg writes
 * on sv[1] and watches sv[0]: the first byte transition
 * fires once, a partial drain leaves remaining bytes
 * still-ready but fires no second report (edge semantics --
 * the proof level triggering cannot give), and the next
 * write fires again.
 */
#ifndef W25_EPOLL_UART_H
#define W25_EPOLL_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_socketpair       53
#define W25_SYS_epoll_create1    291
#define W25_SYS_clock_gettime    228
#define W25_SYS_epoll_wait       232
#define W25_SYS_epoll_ctl        233
#define W25_SYS_timerfd_create   283
#define W25_SYS_timerfd_settime  286
#define W25_SYS_eventfd2         290

#define W25_CLOCK_MONOTONIC 1

#define W25_AF_UNIX      1
#define W25_SOCK_STREAM  1
#define W25_SOCK_NONBLOCK 0x800
#define W25_SOCK_CLOEXEC  0x80000

#define W25_EPOLLIN   0x00000001u
#define W25_EPOLLOUT  0x00000004u
#define W25_EPOLLET   0x80000000u

#define W25_EPOLL_CTL_ADD 1
#define W25_EPOLL_CTL_DEL 2
#define W25_EPOLL_CTL_MOD 3

#define W25_EPOLL_CLOEXEC 0x80000

/* The NONBLOCK/CLOEXEC flag values are the O_ constants the
 * anon-inode fd families share (04000/02000000 octal). */
#define W25_TFD_NONBLOCK 0x800
#define W25_TFD_CLOEXEC  0x80000
#define W25_EFD_NONBLOCK  0x800
#define W25_EFD_CLOEXEC   0x80000

#define W25_EAGAIN 11

/* itimerspec: it_interval then it_value, two timespecs. */
struct w25_itimerspec {
    struct w25_timespec it_interval;
    struct w25_timespec it_value;
};

/* struct epoll_event, the kernel's 12-byte packed shape:
 * u32 events @0, u64 data @4 (data carries the per-fd
 * cookie verbatim -- this lane's MOD leg rewrites it and
 * reads the new cookie back off the returned event). */
struct w25_epoll_event {
    unsigned int events;
    unsigned long long data;
} __attribute__((packed));

static long w25_socketpair(int domain, int type, int protocol,
                           int sv[2])
{
    return w25_sc4(W25_SYS_socketpair, (unsigned long)domain,
                   (unsigned long)type, (unsigned long)protocol,
                   (unsigned long)sv);
}

static long w25_epoll_create1(long flags)
{
    return w25_sc1(W25_SYS_epoll_create1, (unsigned long)flags);
}

static long w25_epoll_ctl(int epfd, long op, int fd,
                          struct w25_epoll_event *ev)
{
    return w25_sc4(W25_SYS_epoll_ctl, (unsigned long)epfd,
                   (unsigned long)op, (unsigned long)fd,
                   (unsigned long)ev);
}

static long w25_epoll_wait(int epfd, struct w25_epoll_event *evs,
                           long max, long timeout_ms)
{
    return w25_sc4(W25_SYS_epoll_wait, (unsigned long)epfd,
                   (unsigned long)evs, (unsigned long)max,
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

static long w25_eventfd2(unsigned long count, long flags)
{
    return w25_sc2(W25_SYS_eventfd2, count, (unsigned long)flags);
}

#endif /* W25_EPOLL_UART_H */
