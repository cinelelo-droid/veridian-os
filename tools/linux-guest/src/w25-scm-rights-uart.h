/* w25-scm-rights-uart.h -- the SCM_RIGHTS door over the shared
 * w25-proc-uart.h layer: the ancillary-data syscalls the
 * w25-scm-rights persona needs (socketpair, sendmsg/recvmsg,
 * fcntl), the SOL_SOCKET/SCM_RIGHTS/MSG_* constants, and the
 * msghdr/cmsghdr/iovec layouts the kernel's x86_64 ABI reads.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical (the w25-unix-uart.h precedent).
 *
 * x86_64 syscall numbers used here:
 *   sys_sendmsg(fd, msg, flags)                        nr 46
 *   sys_recvmsg(fd, msg, flags)                        nr 47
 *   sys_socketpair(domain, type, protocol, sv)         nr 53
 *   sys_fcntl(fd, cmd, arg)                            nr 72
 *
 * AF_UNIX (AF_LOCAL) is family 1; SOCK_DGRAM 2. This lane
 * rides the datagram member: ancillary data is attached to a
 * whole datagram, so every SCM_RIGHTS verdict (delivery,
 * coalescing, truncation, level-gate drop) is message-scoped
 * and one sendmsg/recvmsg pair proves one observable verdict.
 *
 * The fd-passing ABI: msghdr is {name ptr, namelen u32,
 * iov ptr, iovlen u64, control ptr, controllen u64, flags i32}
 * -- on x86_64 the u32 namelen pads the second slot to 16 so
 * iov lands at byte 16, control at 32, controllen at 40,
 * flags at 48. cmsghdr is {len u64, level i32, type i32} = 16
 * bytes, fd payload at 16. SCM_RIGHTS rides SOL_SOCKET:
 * CMSG_LEN(nfds*4) = 16 + nfds*4 bytes of header+payload;
 * CMSG_SPACE(4) = 24 and CMSG_SPACE(8) = 24 after the
 * align8 pad. Two consecutive 1-fd cmsgs occupy 48 bytes.
 *
 * MSG_CMSG_CLOEXEC (0x40000000) on recvmsg installs each
 * received fd with O_CLOEXEC; fcntl(F_GETFD) reads the flag
 * back (FD_CLOEXEC = 1). MSG_CTRUNC (0x8) in the returned
 * msg_flags reports the control buffer was too small and the
 * rights were dropped. An SCM_RIGHTS cmsg arriving under a
 * non-SOL_SOCKET level is silently skipped by scm_send -- the
 * datagram delivers its payload with no ancillary data. A
 * SOL_SOCKET cmsg whose type the unix transport does not know
 * fails sendmsg with -EINVAL outright. SCM_MAX_FD = 253.
 */
#ifndef W25_SCM_RIGHTS_UART_H
#define W25_SCM_RIGHTS_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_sendmsg    46
#define W25_SYS_recvmsg    47
#define W25_SYS_socketpair 53
#define W25_SYS_fcntl      72

#define W25_AF_UNIX      1
#define W25_SOCK_DGRAM   2

#define W25_SOL_SOCKET   1
#define W25_SCM_RIGHTS   1
#define W25_IPPROTO_TCP  6

#define W25_MSG_CMSG_CLOEXEC 0x40000000L
#define W25_MSG_CTRUNC       0x8

#define W25_F_GETFD     1
#define W25_FD_CLOEXEC  1

#define W25_EINVAL 22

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

/* CMSG header is 16 bytes; the fd payload is 4 per descriptor. */
#define W25_CMSG_HDR    16
#define W25_CMSG_LEN4   20 /* W25_CMSG_HDR + 4 (one fd) */
#define W25_CMSG_LEN8   24 /* W25_CMSG_HDR + 8 (two fds) */
#define W25_CMSG_SPACE4 24 /* align8(hdr) + align8(4) */
#define W25_CMSG_SPACE8 24 /* align8(hdr) + align8(8) */
#define W25_CMSG_X2     48 /* two consecutive 1-fd cmsgs */

static long w25_socketpair(int domain, int type, int protocol,
                           int *sv)
{
    return w25_sc4(W25_SYS_socketpair, (unsigned long)domain,
                   (unsigned long)type, (unsigned long)protocol,
                   (unsigned long)sv);
}

static long w25_sendmsg(int fd, struct w25_msghdr *msg, long flags)
{
    return w25_sc3(W25_SYS_sendmsg, (unsigned long)fd,
                   (unsigned long)msg, (unsigned long)flags);
}

static long w25_recvmsg(int fd, struct w25_msghdr *msg, long flags)
{
    return w25_sc3(W25_SYS_recvmsg, (unsigned long)fd,
                   (unsigned long)msg, (unsigned long)flags);
}

static long w25_fcntl(int fd, int cmd, long arg)
{
    return w25_sc3(W25_SYS_fcntl, (unsigned long)fd,
                   (unsigned long)cmd, (unsigned long)arg);
}

#endif /* W25_SCM_RIGHTS_UART_H */
