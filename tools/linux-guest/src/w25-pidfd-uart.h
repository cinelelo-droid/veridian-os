/* w25-pidfd-uart.h -- the pidfd door over the shared
 * w25-proc-uart.h layer: pidfd_open / pidfd_send_signal plus
 * the poll(2) that proves the fd's exit-notification semantic.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here (verified against
 * arch/x86/entry/syscalls/syscall_64.tbl -- the generic table
 * keeps the same numbers at these slots):
 *   sys_poll(fds, nfds, timeout_ms)                    nr 7
 *   sys_pidfd_send_signal(pidfd, sig, info, flags)     nr 424
 *   sys_pidfd_open(pid, flags)                         nr 434
 * (fork 57 / pipe 22 / wait4 61 / nanosleep 35 / pause 34 /
 * getpid 39 / exit_group 231 ride the shared header.)
 *
 * pidfd_open(pid, flags): flags must be 0 (anything else is
 * -EINVAL). Returns an anon-inode descriptor bound to the
 * pid's struct pid -- the descriptor survives the target's
 * exit (it pins the pid object, not a live task). A pid that
 * is absent-or-reaped gives -ESRCH verbatim (find_get_pid
 * fails before any fd is minted).
 *
 * poll(2) on the pidfd -- the real pidfd poll semantic:
 * pidfd_poll reports EPOLLIN|EPOLLRDNORM exactly when the
 * bound task's whole thread group has exited (a ZOMBIE counts
 * -- exit_state is set while the task still waits on the
 * reap). While the child lives the fd polls 0 fds / revents 0;
 * once it exits (not yet reaped) poll returns 1|POLLIN. After
 * the reap the bound pid's task lookup fails and the fd polls
 * 0 again -- so the notification leg must observe the zombie
 * window, which this lane sequences explicitly.
 *
 * pidfd_send_signal(pidfd, sig, info, flags): flags must be 0;
 * info NULL lets the kernel compose a SI_USER record (as a
 * kill(2) would). The descriptor must be a live pidfd: a
 * bogus fd number or a live fd of the wrong type both answer
 * -EBADF; a dead bound process answers -ESRCH; a sig outside
 * 1..64 or nonzero flags answer -EINVAL. Delivery is the same
 * permissioned door as kill(2) -- no pid-reuse window exists
 * because the descriptor pins the target, which is the pidfd
 * path's whole point.
 *
 * struct pollfd { int fd @0; short events @4; short revents @6 }
 * -- 8 bytes; POLLIN=0x0001.
 */
#ifndef W25_PIDFD_UART_H
#define W25_PIDFD_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_poll             7
#define W25_SYS_pidfd_send_signal 424
#define W25_SYS_pidfd_open       434

#define W25_POLLIN  0x0001

#define W25_SIGKILL 9

#define W25_ESRCH 3
#define W25_EBADF 9
#define W25_ENOSYS 38
#define W25_EPERM 1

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

static long w25_pidfd_open(long pid, long flags)
{
    return w25_sc2(W25_SYS_pidfd_open, (unsigned long)pid,
                   (unsigned long)flags);
}

static long w25_pidfd_send_signal(int pidfd, int sig,
                                  const void *info, long flags)
{
    return w25_sc4(W25_SYS_pidfd_send_signal,
                   (unsigned long)pidfd, (unsigned long)sig,
                   (unsigned long)info, (unsigned long)flags);
}

#endif /* W25_PIDFD_UART_H */
