/* w25-sigfd-uart.h -- the signalfd door over the shared
 * w25-proc-uart.h layer: the signalfd4 syscall itself, the
 * poll(2) that proves the fd's readiness semantic, and the
 * rt_sigprocmask + rt_sigaction + kill trio the pending-signal
 * chain needs. Kept lane-local so the pinned sibling headers
 * stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_poll(fds, nfds, timeout_ms)                nr 7
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)   nr 13
 *   sys_rt_sigprocmask(how, set, oset, sigsetsize) nr 14
 *   sys_kill(pid, sig)                             nr 62
 *   sys_signalfd4(fd, mask, sizemask, flags)       nr 289
 *
 * signalfd4(fd=-1, mask, sizemask=8, flags) creates a new
 * signalfd; signalfd4 on an EXISTING signalfd fd REPLACES the
 * descriptor's signal mask (the flags word is creation-time
 * only on that path -- the update passes flags=0). read(2)
 * returns 128-byte struct signalfd_siginfo records for pending
 * signals that are BOTH blocked in the caller AND inside the
 * fd's current mask: ssi_signo @0 (u32), ssi_errno @4 (s32),
 * ssi_code @8 (s32; SI_USER==0 for a kill(2) origin),
 * ssi_pid @12 (u32, the sender), ssi_uid @16 (u32), then
 * ssi_fd/tid/band/overrun/trapno/status/int/ptr/utime/stime/
 * addr/addr_lsb/syscall/call_addr/arch through the 28-byte pad
 * -- bytes 20..127 all read back zero for a plain kill(2)
 * record. The read dequeues the pending signal: a blocked
 * handler can never see a record the fd already consumed, and
 * a signal pending-but-not-in-the-fd's-mask stays pending
 * (invisible to read AND to poll) until either the mask moves
 * back or the block lifts.
 *
 * poll(2): struct pollfd { int fd @0; short events @4;
 * short revents @6 } -- 8 bytes; POLLIN=0x0001. signalfd_poll
 * reports POLLIN exactly when a pending signal inside the fd's
 * mask exists, so an empty queue polls 0, a queued in-mask
 * signal polls 1|POLLIN, and a queued out-of-mask signal still
 * polls 0.
 *
 * The kernel's rt_sigaction is 32 bytes: sa_handler @0,
 * sa_flags @8, sa_restorer @16, sa_mask @24; sigsetsize 8.
 * SA_SIGINFO selects the three-argument handler (siginfo_t:
 * si_signo @0, si_code @8); SA_RESTORER points the sigframe
 * return at user code issuing rt_sigreturn -- no libc supplies
 * one (the w25-signal-delivery precedent). SIG_BLOCK=0 /
 * SIG_UNBLOCK=1 for rt_sigprocmask's how.
 */
#ifndef W25_SIGFD_UART_H
#define W25_SIGFD_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_poll             7
#define W25_SYS_rt_sigaction     13
#define W25_SYS_rt_sigprocmask   14
#define W25_SYS_kill             62
#define W25_SYS_signalfd4        289

#define W25_POLLIN          0x0001

/* The NONBLOCK/CLOEXEC flag values are the O_ constants the
 * anon-inode fd families share (04000/02000000 octal). */
#define W25_SFD_NONBLOCK 0x800
#define W25_SFD_CLOEXEC  0x80000

#define W25_EAGAIN 11

#define W25_SIG_BLOCK   0
#define W25_SIG_UNBLOCK 1
#define W25_SIGUSR1     10
#define W25_SIGUSR2     12

#define W25_SA_SIGINFO   0x00000004ul
#define W25_SA_RESTORER  0x04000000ul

/* bit index inside the single-word mask for signal n. */
#define W25_SIGBIT(n) (1ul << ((n) - 1))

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

/* signalfd4(fd, mask, sizemask, flags) -- the kernel arg order
 * puts sizemask BEFORE flags (SYSCALL_DEFINE4(signalfd4, ufd,
 * user_mask, sizemask, flags)); fd=-1 creates a new signalfd, a
 * live signalfd fd replaces its mask (flags ignored there). */
static long w25_signalfd4(int fd, const unsigned long *mask,
                          long flags)
{
    return w25_sc4(W25_SYS_signalfd4, (unsigned long)fd,
                   (unsigned long)mask, 8, (unsigned long)flags);
}

#endif /* W25_SIGFD_UART_H */
