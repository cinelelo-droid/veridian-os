/* w25-fd-uart.h -- the fd-notification door over the shared
 * w25-proc-uart.h layer: the timerfd/eventfd/signalfd syscalls,
 * the poll wait that proves the notification semantic, the
 * clock_gettime pair the elapsed-time evidence needs, and the
 * rt_sigprocmask + rt_sigaction + kill trio the signalfd leg
 * needs. Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_poll(fds, nfds, timeout_ms)                nr 7
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)   nr 13
 *   sys_rt_sigprocmask(how, set, oset, sigsetsize) nr 14
 *   sys_kill(pid, sig)                             nr 62
 *   sys_clock_gettime(clk, ts)                     nr 228
 *   sys_timerfd_create(clk, flags)                 nr 283
 *   sys_timerfd_settime(fd, flags, new, old)       nr 284
 *   sys_signalfd4(fd, mask, sizemask, flags)       nr 289
 *   sys_eventfd2(count, flags)                     nr 290
 *
 * timerfd_settime takes a struct itimerspec -- two timespecs
 * back to back: it_interval @0 (tv_sec @0, tv_nsec @8),
 * it_value @16 (tv_sec @16, tv_nsec @24). flags=0 arms a
 * RELATIVE timer; a nonzero it_value arms, all-zero disarms.
 * A successful read(2) on the fd returns 8 bytes: the u64
 * count of expirations since the last read (>=1 when the
 * timer really fired; -EAGAIN on an unexpired NONBLOCK fd).
 *
 * signalfd4(fd=-1, mask, sizemask=8, flags) creates a new
 * signalfd: read(2) returns struct signalfd_siginfo records
 * of 128 bytes each for pending signals inside mask that are
 * blocked in the caller -- ssi_signo @0 (u32), ssi_errno @4,
 * ssi_code @8 (i32; SI_USER==0 for a kill(2) origin),
 * ssi_pid @12 (u32, the sender). The fd dequeues the pending
 * signal: a handler installed for the same signal never runs
 * while it stays blocked, and once the fd read consumes the
 * record the handler can never see it.
 *
 * eventfd2(count, flags): an 8-byte counter behind an fd.
 * Without EFD_SEMAPHORE a read returns the WHOLE counter and
 * resets it to 0 (accumulate semantics); with EFD_SEMAPHORE
 * each read returns 1 and decrements the counter by one
 * (counting-semaphore semantics). An empty NONBLOCK fd reads
 * -EAGAIN. Writes add their u64 to the counter.
 *
 * poll(2): struct pollfd { int fd @0; short events @4;
 * short revents @6 } -- 8 bytes; POLLIN=0x0001. The poll
 * return is the number of fds with a nonzero revents; the
 * timerfd's POLLIN only lands when the guest kernel's timer
 * wheel posts the expiry -- driven by the guest's real timer
 * interrupt cadence (the VMM's LAPIC/PIT models; there is no
 * canned injection path on this carrier).
 */
#ifndef W25_FD_UART_H
#define W25_FD_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_poll             7
#define W25_SYS_rt_sigaction     13
#define W25_SYS_rt_sigprocmask   14
#define W25_SYS_kill             62
#define W25_SYS_clock_gettime    228
#define W25_SYS_timerfd_create   283
#define W25_SYS_timerfd_settime  286
#define W25_SYS_timerfd_gettime  287
#define W25_SYS_signalfd4        289
#define W25_SYS_eventfd2         290

#define W25_CLOCK_MONOTONIC 1
#define W25_POLLIN          0x0001

/* The NONBLOCK/CLOEXEC flag values are the O_ constants the
 * anon-inode fd families share (04000/02000000 octal). */
#define W25_TFD_NONBLOCK 0x800
#define W25_TFD_CLOEXEC  0x80000
#define W25_EFD_SEMAPHORE 1
#define W25_EFD_NONBLOCK  0x800
#define W25_EFD_CLOEXEC   0x80000
#define W25_SFD_NONBLOCK 0x800
#define W25_SFD_CLOEXEC  0x80000

#define W25_EAGAIN 11

#define W25_SIG_BLOCK 0
#define W25_SIGUSR1   10

#define W25_SA_SIGINFO   0x00000004ul
#define W25_SA_RESTORER  0x04000000ul

/* bit index inside the single-word mask for signal n. */
#define W25_SIGBIT(n) (1ul << ((n) - 1))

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

static long w25_rt_sigaction(int sig, unsigned long act[4],
                             unsigned long oact[4])
{
    return w25_sc4(W25_SYS_rt_sigaction, (unsigned long)sig,
                   (unsigned long)act, (unsigned long)oact, 8);
}

static long w25_rt_sigprocmask(int how, const unsigned long *set,
                               unsigned long *oset)
{
    return w25_sc4(W25_SYS_rt_sigprocmask, (unsigned long)how,
                   (unsigned long)set, (unsigned long)oset, 8);
}

static long w25_kill(long pid, int sig)
{
    return w25_sc2(W25_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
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

/* signalfd4(fd, mask, sizemask, flags) -- the kernel arg order
 * puts sizemask BEFORE flags (SYSCALL_DEFINE4(signalfd4, ufd,
 * user_mask, sizemask, flags)); fd=-1 creates a new signalfd. */
static long w25_signalfd4(int fd, const unsigned long *mask,
                          long flags)
{
    return w25_sc4(W25_SYS_signalfd4, (unsigned long)fd,
                   (unsigned long)mask, 8, (unsigned long)flags);
}

static long w25_eventfd2(unsigned long count, long flags)
{
    return w25_sc2(W25_SYS_eventfd2, count, (unsigned long)flags);
}

#endif /* W25_FD_UART_H */
