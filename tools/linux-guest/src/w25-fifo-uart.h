/* w25-fifo-uart.h -- the FIFO door over the shared
 * w25-proc-uart.h layer: the mknod/stat/poll syscalls the
 * w25-fifo-pipe persona needs, the S_IFIFO mode bits, the
 * x86_64 stat layout, and the pollfd readiness ABI. Kept
 * lane-local so the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_newstat(path, statbuf)                         nr 4
 *   sys_poll(fds, nfds, timeout_ms)                    nr 7
 *   sys_mknod(path, mode, dev)                         nr 133
 *
 * The node-type ABI: st_mode's top nibble is S_IFMT 0170000;
 * a FIFO node carries S_IFIFO 0010000. mknod's `dev` arg is
 * ignored for FIFOs (the node has no rdev).
 *
 * The readiness ABI: pollfd is {fd i32, events i16, revents
 * i16} (8 bytes); POLLIN is 0x0001.
 *
 * x86_64 struct stat: the kernel writes 144 bytes; the field
 * offsets a -nostdlib reader needs are st_mode @24 (u32),
 * st_size @48 (i64), st_blocks @64 (i64). The layout below is
 * the same one w25-mount-init.c carries -- verified against
 * the kernel's cp_new_stat fill order.
 */
#ifndef W25_FIFO_UART_H
#define W25_FIFO_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_newstat 4
#define W25_SYS_poll    7
#define W25_SYS_mknod   133

#define W25_S_IFMT  00170000
#define W25_S_IFIFO 0010000

#define W25_POLLIN 0x0001

#define W25_EAGAIN 11

struct w25_stat {
    unsigned long st_dev;
    unsigned long st_ino;
    unsigned long st_nlink;
    unsigned int st_mode;
    unsigned int st_uid;
    unsigned int st_gid;
    unsigned int __pad0;
    unsigned long st_rdev;
    long st_size;
    long st_blksize;
    long st_blocks;
    unsigned long st_atime;
    unsigned long st_atime_nsec;
    unsigned long st_mtime;
    unsigned long st_mtime_nsec;
    unsigned long st_ctime;
    unsigned long st_ctime_nsec;
    long __unused[3];
};

struct w25_pollfd {
    int fd;
    short events;
    short revents;
};

static long w25_stat(const char *path, struct w25_stat *st)
{
    return w25_sc2(W25_SYS_newstat, (unsigned long)path,
                   (unsigned long)st);
}

static long w25_mknod(const char *path, unsigned int mode,
                      unsigned long dev)
{
    return w25_sc3(W25_SYS_mknod, (unsigned long)path,
                   (unsigned long)mode, dev);
}

static long w25_poll(struct w25_pollfd *fds, unsigned long nfds,
                     long timeout_ms)
{
    return w25_sc3(W25_SYS_poll, (unsigned long)fds, nfds,
                   (unsigned long)timeout_ms);
}

#endif /* W25_FIFO_UART_H */
