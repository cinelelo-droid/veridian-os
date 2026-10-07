/* w25-sendfile-uart.h -- the sendfile door over the shared
 * w25-proc-uart.h layer: sys_sendfile itself plus the lseek /
 * pipe2 / socketpair / rt_sigaction calls the
 * file-to-{pipe,socket} choreography needs, and the
 * AF_UNIX / SOCK_ / errno constants.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_lseek(fd, offset, whence)                   nr 8
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)    nr 13
 *   sys_sendfile(out_fd, in_fd, *offset, count)     nr 40
 *   sys_socketpair(domain, type, protocol, sv)      nr 53
 *   sys_pipe2(fds, flags)                           nr 293
 *
 * sendfile moves bytes between two fds with no userspace
 * transit: out_fd must be a stream sink (a pipe write end or a
 * stream socket -- the targets the kernel's do_splice_direct
 * path serves), in_fd a seekable regular file. offset
 * semantics: NULL means "use and advance in_fd's file
 * position"; non-NULL means "transfer from *offset, write the
 * consumed position back, in_fd position untouched".
 *
 * Refusal taxonomy (host-probed on this box's kernel before
 * the guest run):
 *   -ESPIPE (29)  in_fd non-seekable (pipe/socket) + non-NULL
 *                 offset -- the position bookkeeping has
 *                 nowhere to land
 *   -EINVAL (22)  in_fd non-seekable with NULL offset, a
 *                 negative *offset value, or an O_APPEND
 *                 out_fd
 *   -EAGAIN (11)  out_fd is O_NONBLOCK and its ring/buffer
 *                 is full
 *   -EPIPE  (32)  out_fd is a stream socket whose peer is
 *                 closed (SIGPIPE ignored first -- pid 1
 *                 cannot die on the default disposition)
 *   -EBADF  (9)   an fd that was never opened
 *   -EFAULT (14)  offset points at unmapped memory
 */
#ifndef W25_SENDFILE_UART_H
#define W25_SENDFILE_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_lseek         8
#define W25_SYS_rt_sigaction 13
#define W25_SYS_sendfile     40
#define W25_SYS_socketpair   53
#define W25_SYS_pipe2       293

#define W25_O_CREAT   00000100
#define W25_O_TRUNC   00001000
#define W25_O_APPEND  00002000
#define W25_O_CLOEXEC 0x00080000

#define W25_SEEK_SET 0
#define W25_SEEK_CUR 1

#define W25_AF_UNIX        1
#define W25_SOCK_STREAM    1
#define W25_SOCK_NONBLOCK  0x00000800

#define W25_SIGPIPE 13
#define W25_SIG_IGN 1ul

#define W25_EBADF   9
#define W25_EAGAIN 11
#define W25_EFAULT 14
#define W25_EINVAL 22
#define W25_ESPIPE 29
#define W25_EPIPE  32

static long w25_lseek(int fd, long off, int whence)
{
    return w25_sc3(W25_SYS_lseek, (unsigned long)fd,
                   (unsigned long)off, (unsigned long)whence);
}

static long w25_sendfile(int out_fd, int in_fd, long *offset,
                         unsigned long count)
{
    return w25_sc4(W25_SYS_sendfile, (unsigned long)out_fd,
                   (unsigned long)in_fd, (unsigned long)offset,
                   count);
}

static long w25_socketpair(int domain, int type, int *sv)
{
    return w25_sc4(W25_SYS_socketpair, (unsigned long)domain,
                   (unsigned long)type, 0, (unsigned long)sv);
}

static long w25_pipe2(int *fds, unsigned long flags)
{
    return w25_sc2(W25_SYS_pipe2, (unsigned long)fds, flags);
}

/* The kernel's sigaction record for rt_sigaction is 32 bytes:
 * sa_handler @0, sa_flags @8, sa_restorer @16, sa_mask @24 (one
 * 8-byte mask word on x86_64), and sigsetsize must be 8. For
 * SIG_IGN dispositions no restorer is needed -- the kernel
 * never builds a frame to return from. */
static long w25_rt_sigaction(int sig, unsigned long act[4])
{
    return w25_sc4(W25_SYS_rt_sigaction, (unsigned long)sig,
                   (unsigned long)act, 0, 8);
}

#endif /* W25_SENDFILE_UART_H */
