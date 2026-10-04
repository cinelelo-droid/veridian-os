/* w25-unix-uart.h -- the AF_UNIX door over the shared
 * w25-proc-uart.h layer: the socket/sockopt syscalls the
 * w25-unix-socket persona needs (socketpair, sendmsg/recvmsg,
 * poll, select), the AF_UNIX/SCM_RIGHTS constants, and the
 * msghdr/cmsghdr/pollfd/fd_set layouts the kernel's x86_64 ABI
 * reads. Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_poll(fds, nfds, timeout_ms)                    nr 7
 *   sys_select(nfds, rfds, wfds, efds, tv)             nr 23
 *   sys_socket(domain, type, protocol)                 nr 41
 *   sys_sendmsg(fd, msg, flags)                        nr 46
 *   sys_recvmsg(fd, msg, flags)                        nr 47
 *   sys_socketpair(domain, type, protocol, sv)         nr 53
 *
 * AF_UNIX (AF_LOCAL) is family 1; SOCK_STREAM 1, SOCK_DGRAM 2.
 * A socketpair(AF_UNIX, SOCK_STREAM) is a kernel-internal
 * connected pair -- no filesystem path is bound and no wire is
 * touched, so every byte exchanged rides the guest's af_unix
 * stream transport.
 *
 * The readiness ABI: pollfd is {fd i32, events i16, revents
 * i16} (8 bytes); POLLIN is 0x0001. select's fd_set is a
 * 128-slot bitmap of unsigned longs (16 bytes holds fds
 * 0..127); nfds is the highest watched fd + 1.
 *
 * The fd-passing ABI: msghdr is {name ptr, namelen u32,
 * iov ptr, iovlen u64, control ptr, controllen u64, flags i32}
 * -- on x86_64 the u32 namelen pads the second slot to 16 so
 * iov lands at byte 16, control at 32, flags at 48. cmsghdr is
 * {len u64, level i32, type i32} = 16 bytes, data at 16.
 * SCM_RIGHTS rides SOL_SOCKET: CMSG_LEN(4)=20 bytes of header+
 * payload, CMSG_SPACE(4)=24 with the alignment pad. The
 * receiving side's fd number is independent of the sender's --
 * the kernel installs a new fd referring to the SAME open file
 * description (shared file offset), which is exactly what the
 * persona's offset-continuation probe proves.
 */
#ifndef W25_UNIX_UART_H
#define W25_UNIX_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_poll       7
#define W25_SYS_select     23
#define W25_SYS_socket     41
#define W25_SYS_sendmsg    46
#define W25_SYS_recvmsg    47
#define W25_SYS_socketpair 53

#define W25_AF_UNIX      1
#define W25_SOCK_STREAM  1
#define W25_SOCK_DGRAM   2

#define W25_POLLIN 0x0001

#define W25_SOL_SOCKET 1
#define W25_SCM_RIGHTS 1

struct w25_pollfd {
    int fd;
    short events;
    short revents;
};

struct w25_iovec {
    void *base;
    unsigned long len;
};

/* x86_64 msghdr: the u32 namelen pads to keep iov 8-aligned;
 * field order below produces name@0, namelen@8(+4 pad),
 * iov@16, iovlen@24, control@32, controllen@40, flags@48. */
struct w25_msghdr {
    void *name;
    unsigned int namelen;
    struct w25_iovec *iov;
    unsigned long iovlen;
    void *control;
    unsigned long controllen;
    int flags;
};

struct w25_cmsghdr {
    unsigned long len;
    int level;
    int type;
};

/* CMSG header is 16 bytes; a single int fd payload is 4. */
#define W25_CMSG_HDR   16
#define W25_CMSG_LEN4  20 /* W25_CMSG_HDR + 4 */
#define W25_CMSG_SPACE4 24 /* align8(len4) + align8(hdr) */

static long w25_poll(struct w25_pollfd *fds, unsigned long nfds,
                     long timeout_ms)
{
    return w25_sc3(W25_SYS_poll, (unsigned long)fds, nfds,
                   (unsigned long)timeout_ms);
}

static long w25_select(long nfds, unsigned long *rfds,
                       unsigned long *wfds, unsigned long *efds,
                       struct w25_timespec *tv)
{
    return w25_sc5(W25_SYS_select, (unsigned long)nfds,
                   (unsigned long)rfds, (unsigned long)wfds,
                   (unsigned long)efds, (unsigned long)tv);
}

static long w25_socket(int domain, int type, int protocol)
{
    return w25_sc3(W25_SYS_socket, (unsigned long)domain,
                   (unsigned long)type, (unsigned long)protocol);
}

static long w25_socketpair(int domain, int type, int protocol,
                           int *sv)
{
    return w25_sc4(W25_SYS_socketpair, (unsigned long)domain,
                   (unsigned long)type, (unsigned long)protocol,
                   (unsigned long)sv);
}

static long w25_sendmsg(int fd, struct w25_msghdr *msg, int flags)
{
    return w25_sc3(W25_SYS_sendmsg, (unsigned long)fd,
                   (unsigned long)msg, (unsigned long)flags);
}

static long w25_recvmsg(int fd, struct w25_msghdr *msg, int flags)
{
    return w25_sc3(W25_SYS_recvmsg, (unsigned long)fd,
                   (unsigned long)msg, (unsigned long)flags);
}

#endif /* W25_UNIX_UART_H */
