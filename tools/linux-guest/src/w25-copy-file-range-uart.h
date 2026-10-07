/* w25-copy-file-range-uart.h -- the copy_file_range(2) door header for
 * the w25-copy-file-range persona, over the shared w25-proc-uart.h
 * primitives. The persona needs: syscall numbers for
 *
 *   sys_lseek(fd, off, whence)                       nr 8
 *   sys_pread64(fd, buf, len, off)                   nr 17
 *   sys_mkdir(path, mode)                            nr 83
 *   sys_rmdir(path)                                  nr 84
 *   sys_unlink(path)                                 nr 87
 *   sys_umount2(tgt, flags)                          nr 166
 *   sys_copy_file_range(fi, oi*, fo, oo*, len, fl)   nr 326
 *
 * the open-flag + whence constants the doors ride (O_RDONLY /
 * O_WRONLY / O_RDWR / O_CREAT / O_TRUNC / O_APPEND / O_DIRECTORY,
 * SEEK_SET / SEEK_CUR), and the errno literals the refusal
 * taxonomy asserts (EBADF 9 / EFAULT 14 / EXDEV 18 / EISDIR 21 /
 * EINVAL 22 / EOVERFLOW 75).
 *
 * copy_file_range is a six-argument syscall: fd_in + off_in
 * pointer + fd_out + off_out pointer + len + flags, so the door
 * needs the r10/r8/r9 register trio -- the same shape the
 * w25-process-vm persona's w25pv_sc6 carries, re-declared here
 * so this lane's header stays self-contained like every other
 * w25-*-uart.h.
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark is
 * `w25cf <stage> <fields> ok=N`; the persona emits each mark
 * AFTER the stage's own rc/verdict check, so no `w25cf fail`
 * mark can alias a counted stage. The `w25xz` hush prefix is
 * a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_COPY_FILE_RANGE_UART_H
#define W25_COPY_FILE_RANGE_UART_H

#include "w25-proc-uart.h"

#define W25CF_SYS_lseek            8
#define W25CF_SYS_pread64          17
#define W25CF_SYS_mkdir            83
#define W25CF_SYS_rmdir            84
#define W25CF_SYS_unlink           87
#define W25CF_SYS_umount2          166
#define W25CF_SYS_copy_file_range  326

/* O_RDONLY/O_WRONLY/O_RDWR ride the shared header; the lane
 * supplies only the open-flag bits it does not carry. */
#define W25CF_O_CREAT      00000100
#define W25CF_O_TRUNC      00001000
#define W25CF_O_APPEND     00002000
#define W25CF_O_DIRECTORY  00200000

#define W25CF_SEEK_SET 0
#define W25CF_SEEK_CUR 1

#define W25CF_EBADF      9
#define W25CF_EFAULT     14
#define W25CF_EXDEV      18
#define W25CF_EISDIR     21
#define W25CF_EINVAL     22
#define W25CF_EOVERFLOW  75

/* The six-argument door -- fd_in + off_in + fd_out + off_out +
 * len + flags all ride registers; r9 is the x86_64 syscall
 * ABI's sixth register; rcx/r11 are the clobbered pair. Same
 * shape as the w25-process-vm persona's sc6. */
static inline long w25cf_sc6(long nr, unsigned long a1,
                             unsigned long a2, unsigned long a3,
                             unsigned long a4, unsigned long a5,
                             unsigned long a6)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    register unsigned long r6 __asm__("r9") = a6;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5),
                                       "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

static long w25cf_lseek(int fd, long off, int whence)
{
    return w25_sc3(W25CF_SYS_lseek, (unsigned long)fd,
                   (unsigned long)off, (unsigned long)whence);
}

static long w25cf_pread(int fd, char *buf, unsigned long n, long off)
{
    return w25_sc4(W25CF_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, n, (unsigned long)off);
}

static long w25cf_mkdir(const char *path, int mode)
{
    return w25_sc2(W25CF_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25cf_rmdir(const char *path)
{
    return w25_sc1(W25CF_SYS_rmdir, (unsigned long)path);
}

static long w25cf_unlink(const char *path)
{
    return w25_sc1(W25CF_SYS_unlink, (unsigned long)path);
}

static long w25cf_umount2(const char *tgt, int flags)
{
    return w25_sc2(W25CF_SYS_umount2, (unsigned long)tgt,
                   (unsigned long)flags);
}

/* w25_mount hardcodes data=0; the size= option rides the
 * fifth mount arg (same shape as w25tx_mount_tmpfs). */
static long w25cf_mount_tmpfs(const char *dst, const char *data)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)"tmpfs",
                   (unsigned long)dst, (unsigned long)"tmpfs",
                   0, (unsigned long)data);
}

static long w25cf_cfr(int fi, long *oi, int fo, long *oo,
                      unsigned long len, unsigned int flags)
{
    return w25cf_sc6(W25CF_SYS_copy_file_range, (unsigned long)fi,
                     (unsigned long)oi, (unsigned long)fo,
                     (unsigned long)oo, len, (unsigned long)flags);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EBADF prints "-9"); the shared w25_ln_u32 is
 * unsigned-only. */
static void w25cf_i64(struct w25_ln *l, long v)
{
    char b[24];
    int i = 0, neg = 0;
    unsigned long u;
    if (v < 0) {
        neg = 1;
        u = (unsigned long)(-(v + 1)) + 1;
    } else {
        u = (unsigned long)v;
    }
    do {
        b[i++] = (char)('0' + (u % 10));
        u /= 10;
    } while (u);
    if (neg)
        w25_ln_str(l, "-");
    while (i) {
        char c[2] = { b[--i], 0 };
        w25_ln_str(l, c);
    }
}

/* Compare n bytes; 1 on equal. The readback legs bind the
 * copied payload verbatim rather than trusting rc alone. */
static int w25cf_eq(const char *a, const char *b, unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

#endif /* W25_COPY_FILE_RANGE_UART_H */
