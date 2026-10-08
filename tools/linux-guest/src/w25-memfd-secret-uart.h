/* w25-memfd-secret-uart.h -- the memfd_secret door over the
 * shared w25-proc-uart.h layer: syscall nr 447 (creates a
 * secretmem fd whose folios are unmapped even from the
 * kernel's own direct map), the fd/mmap/io doors the
 * surface needs, and the verdict constants the kernel's
 * secretmem contract enforces. Kept lane-local so the
 * pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_fstat(fd, statbuf)                           nr 5
 *   sys_lseek(fd, off, whence)                       nr 8
 *   sys_mmap(addr, len, prot, flags, fd, off)        nr 9
 *   sys_mprotect(addr, len, prot)                    nr 10
 *   sys_munmap(addr, len)                            nr 11
 *   sys_pread64(fd, buf, count, pos)                 nr 17
 *   sys_pwrite64(fd, buf, count, pos)                nr 18
 *   sys_mincore(addr, len, vec)                      nr 27
 *   sys_madvise(addr, len, advice)                   nr 28
 *   sys_fcntl(fd, cmd, arg)                          nr 72
 *   sys_fsync(fd)                                    nr 74
 *   sys_ftruncate(fd, len)                           nr 77
 *   sys_fallocate(fd, mode, off, len)                nr 285
 *   sys_memfd_secret(flags)                          nr 447
 *
 * The secretmem contract (mm/secretmem.c): memfd_secret
 * creates an O_RDWR anon inode whose folios are removed
 * from the kernel direct map. flags must be 0 -- the only
 * bit ever accepted (MFD_SECRET_EXCLUSIVE 0x800000) was
 * removed upstream in v6.6, so EVERY nonzero flag answers
 * -EINVAL on both the 6.8 host and the Alpine 6.6.14-0-virt
 * guest. The fd is a real S_IFREG/0600 inode but refuses
 * the whole file grammar: lseek/pread/pwrite/fallocate
 * answer -ESPIPE, fcntl seals + fsync answer -EINVAL, and
 * ftruncate is SET-ONCE (the first call lands i_size; every
 * later call answers -EINVAL regardless of direction).
 * mmap REQUIRES MAP_SHARED (MAP_PRIVATE answers -EINVAL);
 * faulting a page at/above i_size raises SIGBUS. fork
 * INHERITS the secret VMA and a child's own MAP_SHARED mmap
 * of the inherited fd lands the same folio -- the secret
 * is hidden from the kernel direct map, not from a forked
 * child. A kernel without CONFIG_SECRETMEM answers -ENOSYS
 * -- the honest bound the `fail` marks park on (verified
 * present on the guest's committed bzImage kallsyms:
 * __x64_sys_memfd_secret + secretmem_fault/mmap/setattr/
 * release + vma_is_secretmem; Alpine 6.6.14-0-virt).
 *
 * Errno surfaces the legs record verbatim: -EINVAL (22) the
 * flag/seal/fsync/private-mmap/madvise/second-ftruncate
 * bounds, -ESPIPE (29) the io doors, -EACCES (13) the
 * mprotect PROT_EXEC upgrade (the 0600 inode fails
 * path_noexec; mmap's own PROT_EXEC refusal is -EPERM),
 * -EOPNOTSUPP (95) fallocate, -EBADF (9) a dead/closed fd,
 * -ENOSYS (38) no door at all.
 *
 * struct stat (x86_64) fields the legs decode: st_mode @24
 * (u32, born 0100600), st_ino @8 (u64 -- each create lands
 * a fresh inode), st_nlink @16 (u64, born 1), st_size @48
 * (s64).
 *
 * US-ASCII only.
 */
#ifndef W25_MEMFD_SECRET_UART_H
#define W25_MEMFD_SECRET_UART_H

#include "w25-proc-uart.h"

/* mmap's sixth argument (the file offset) rides r9 -- the
 * shared door tops out at sc5, so the lane-local header
 * carries the 6-arg form itself. */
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
                                       "d"(a3), "r"(r4), "r"(r5),
                                       "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

#define W25MS_SYS_fstat         5
#define W25MS_SYS_lseek         8
#define W25MS_SYS_mmap          9
#define W25MS_SYS_mprotect     10
#define W25MS_SYS_munmap       11
#define W25MS_SYS_pread64      17
#define W25MS_SYS_pwrite64     18
#define W25MS_SYS_mincore      27
#define W25MS_SYS_madvise      28
#define W25MS_SYS_fcntl        72
#define W25MS_SYS_fsync        74
#define W25MS_SYS_ftruncate    77
#define W25MS_SYS_fallocate   285
#define W25MS_SYS_memfd_secret 447

#define W25MS_SEEK_SET 0

#define W25MS_PROT_READ  0x1
#define W25MS_PROT_WRITE 0x2
#define W25MS_PROT_EXEC  0x4
#define W25MS_MAP_SHARED   0x01
#define W25MS_MAP_PRIVATE  0x02

#define W25MS_MADV_DONTNEED 4

#define W25MS_F_ADD_SEALS 1033
#define W25MS_F_GET_SEALS 1034
#define W25MS_F_SEAL_WRITE 0x08

#define W25MS_MFD_SECRET_EXCLUSIVE 0x800000UL

#define W25MS_EPERM   1
#define W25MS_EBADF   9
#define W25MS_EACCES 13
#define W25MS_EINVAL 22
#define W25MS_ESPIPE 29
#define W25MS_ENOSYS 38

static long w25ms_fstat(int fd, char *st)
{
    return w25_sc2(W25MS_SYS_fstat, (unsigned long)fd,
                   (unsigned long)st);
}

static long w25ms_lseek(int fd, long off, int whence)
{
    return w25_sc3(W25MS_SYS_lseek, (unsigned long)fd,
                   (unsigned long)off, (unsigned long)whence);
}

static long w25ms_mmap(unsigned long addr, unsigned long len,
                       int prot, int flags, int fd,
                       unsigned long off)
{
    return w25_sc6(W25MS_SYS_mmap, addr, len, (unsigned long)prot,
                   (unsigned long)flags, (unsigned long)fd, off);
}

static long w25ms_mprotect(unsigned long addr, unsigned long len,
                           int prot)
{
    return w25_sc3(W25MS_SYS_mprotect, addr, len,
                   (unsigned long)prot);
}

static long w25ms_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25MS_SYS_munmap, addr, len);
}

static long w25ms_pread(int fd, void *buf, unsigned long n,
                        long pos)
{
    return w25_sc4(W25MS_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, n, (unsigned long)pos);
}

static long w25ms_pwrite(int fd, const void *buf,
                         unsigned long n, long pos)
{
    return w25_sc4(W25MS_SYS_pwrite64, (unsigned long)fd,
                   (unsigned long)buf, n, (unsigned long)pos);
}

static long w25ms_mincore(unsigned long addr, unsigned long len,
                          unsigned char *vec)
{
    return w25_sc3(W25MS_SYS_mincore, addr, len,
                   (unsigned long)vec);
}

static long w25ms_madvise(unsigned long addr, unsigned long len,
                          int advice)
{
    return w25_sc3(W25MS_SYS_madvise, addr, len,
                   (unsigned long)advice);
}

static long w25ms_fcntl(int fd, int cmd, unsigned long arg)
{
    return w25_sc3(W25MS_SYS_fcntl, (unsigned long)fd,
                   (unsigned long)cmd, arg);
}

static long w25ms_fsync(int fd)
{
    return w25_sc1(W25MS_SYS_fsync, (unsigned long)fd);
}

static long w25ms_ftruncate(int fd, long len)
{
    return w25_sc2(W25MS_SYS_ftruncate, (unsigned long)fd,
                   (unsigned long)len);
}

static long w25ms_fallocate(int fd, int mode, long off, long len)
{
    return w25_sc4(W25MS_SYS_fallocate, (unsigned long)fd,
                   (unsigned long)mode, (unsigned long)off,
                   (unsigned long)len);
}

static long w25ms_memfd_secret(unsigned long flags)
{
    return w25_sc1(W25MS_SYS_memfd_secret, flags);
}

/* struct stat decoders on a raw 144-byte stat buffer. */
static unsigned long w25ms_stat_mode(const char *st)
{
    unsigned long v = 0;
    int i;
    for (i = 3; i >= 0; i--)
        v = (v << 8) | (unsigned long)(unsigned char)st[24 + i];
    return v;
}

static unsigned long w25ms_stat_ino(const char *st)
{
    unsigned long v = 0;
    int i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | (unsigned long)(unsigned char)st[8 + i];
    return v;
}

static unsigned long w25ms_stat_nlink(const char *st)
{
    unsigned long v = 0;
    int i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | (unsigned long)(unsigned char)st[16 + i];
    return v;
}

static long w25ms_stat_size(const char *st)
{
    unsigned long v = 0;
    int i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | (unsigned long)(unsigned char)st[48 + i];
    return (long)v;
}

/* Signed decimal for negative-rc fields. */
static void w25ms_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_MEMFD_SECRET_UART_H */
