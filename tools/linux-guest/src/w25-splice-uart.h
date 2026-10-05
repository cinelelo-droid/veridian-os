/* w25-splice-uart.h -- the splice door over the shared
 * w25-proc-uart.h layer: the splice / tee / vmsplice / pipe2
 * syscalls the zero-copy chain needs, the SPLICE_F_* flag
 * constants, the iovec record layout, and the six-argument
 * syscall wrapper splice's (fd_in, off_in, fd_out, off_out,
 * len, flags) signature requires. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_splice(fd_in, off_in, fd_out, off_out, len, flags) nr 275
 *   sys_tee(fd_in, fd_out, len, flags)                   nr 276
 *   sys_vmsplice(fd, iov, nr_segs, flags)              nr 278
 *   sys_pipe2(fds, flags)                              nr 293
 *
 * splice moves bytes between two kernel objects without a
 * userspace transit buffer: exactly one endpoint is a pipe, so
 *   fd -> pipe (fd_in a file, fd_out the pipe's write end)
 *   pipe -> fd (fd_in the pipe's read end, fd_out a file)
 * are the two directions. An off argument of NULL means "use
 * and advance the fd's own position"; a non-NULL off means
 * "splice from this explicit offset, fd position untouched".
 *
 * The flags word: SPLICE_F_MOVE 0x01 (a no-op hint since
 * 2.6.21), SPLICE_F_NONBLOCK 0x02 (the call itself fails
 * -EAGAIN instead of blocking: fd->pipe on a FULL pipe,
 * pipe->fd on an EMPTY one), SPLICE_F_MORE 0x04 (more data
 * follows), SPLICE_F_GIFT 0x08 (vmsplice's user pages are
 * gifted to the pipe).
 *
 * tee(fd_in, fd_out, len, flags) duplicates up to len bytes
 * from one pipe into another WITHOUT consuming the source --
 * the source's buffered bytes stay readable after the call.
 *
 * vmsplice(fd, iov, nr_segs, flags) maps nr_segs user-space
 * iov segments into the pipe's write end -- the guest kernel
 * shares the pages rather than copying them (the pipe then
 * reads or splices them out like any buffered bytes).
 *
 * pipe2(fds, flags) takes open(2) flags for both ends at once:
 * the persona rides O_NONBLOCK|O_CLOEXEC so every fill/drain
 * probe answers -EAGAIN immediately (nr 293, x86_64).
 */
#ifndef W25_SPLICE_UART_H
#define W25_SPLICE_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_splice   275
#define W25_SYS_tee      276
#define W25_SYS_vmsplice 278
#define W25_SYS_pipe2    293

#define W25_O_CREAT   00000100
#define W25_O_CLOEXEC 0x00080000

#define W25_SPLICE_F_MOVE     0x01
#define W25_SPLICE_F_NONBLOCK 0x02
#define W25_SPLICE_F_MORE     0x04
#define W25_SPLICE_F_GIFT     0x08

#define W25_EAGAIN 11

/* x86_64 iovec: base pointer + length, 16 bytes. */
struct w25_iovec {
    void *iov_base;
    unsigned long iov_len;
};

/* Six-argument syscall door: splice is the persona's only
 * 6-arg call (arg6 rides r9 like the kernel's own entry). */
static inline long w25_sc6(long nr, unsigned long a1,
                           unsigned long a2, unsigned long a3,
                           unsigned long a4, unsigned long a5,
                           unsigned long a6)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    register unsigned long r6 __asm__("r9") = a6;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5), "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

static long w25_splice(int fd_in, long *off_in, int fd_out,
                       long *off_out, unsigned long len,
                       unsigned long flags)
{
    return w25_sc6(W25_SYS_splice, (unsigned long)fd_in,
                   (unsigned long)off_in, (unsigned long)fd_out,
                   (unsigned long)off_out, len, flags);
}

static long w25_tee(int fd_in, int fd_out, unsigned long len,
                    unsigned long flags)
{
    return w25_sc4(W25_SYS_tee, (unsigned long)fd_in,
                   (unsigned long)fd_out, len, flags);
}

static long w25_vmsplice(int fd, const struct w25_iovec *iov,
                         unsigned long nr_segs, unsigned long flags)
{
    return w25_sc4(W25_SYS_vmsplice, (unsigned long)fd,
                   (unsigned long)iov, nr_segs, flags);
}

static long w25_pipe2(int *fds, unsigned long flags)
{
    return w25_sc2(W25_SYS_pipe2, (unsigned long)fds, flags);
}

#endif /* W25_SPLICE_UART_H */
