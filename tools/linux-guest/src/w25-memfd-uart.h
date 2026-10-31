/* w25-memfd-uart.h -- the memfd_create + file-sealing door over
 * the shared w25-proc-uart.h layer: the memfd_create/fcntl-seal
 * syscalls the w25-memfd persona needs, the seal/flag constants
 * the kernel's shmem sealing contract enforces, and the mmap
 * mmap read-back door. Kept lane-local so the pinned sibling
 * headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_fstat(fd, statbuf)                           nr 5
 *   sys_lseek(fd, off, whence)                       nr 8
 *   sys_mmap(addr, len, prot, flags, fd, off)        nr 9
 *   sys_munmap(addr, len)                            nr 11
 *   sys_ftruncate(fd, len)                           nr 77
 *   sys_fcntl(fd, cmd, arg)                          nr 72
 *   sys_memfd_create(name, flags)                    nr 319
 *
 * The memfd/sealing contract (mm/memfd.c + mm/shmem.c):
 * memfd_create returns an anonymous shmem-backed fd (O_RDWR);
 * a file created WITHOUT MFD_ALLOW_SEALING is born with
 * F_SEAL_SEAL already set, so the seal lifecycle this lane
 * proves requires flags = MFD_CLOEXEC | MFD_ALLOW_SEALING (3)
 * -- F_GET_SEALS then reads 0 at birth and F_ADD_SEALS is
 * legal. Unknown flag bits answer -EINVAL. A kernel without
 * CONFIG_MEMFD_CREATE answers -ENOSYS at create -- the honest
 * bound the `fail` marks park on (verified present on the
 * guest kernel's committed bzImage kallsyms:
 * __x64_sys_memfd_create + memfd_file_seals_ptr +
 * shmem_add_seals/shmem_get_seals).
 *
 * Seal bits (uapi linux/memfd.h): F_SEAL_SEAL 0x0001 (no
 * further seals may be added -- the self-sealing door closes),
 * F_SEAL_SHRINK 0x0002 (size may not be reduced -- ftruncate
 * shrink answers -EPERM), F_SEAL_GROW 0x0004 (size may not be
 * increased -- ftruncate grow answers -EPERM), F_SEAL_WRITE
 * 0x0008 (content may not be modified -- write() answers
 * -EPERM). The full mask 0x0f is what F_GET_SEALS returns
 * after all four land.
 *
 * fcntl commands (uapi linux/fcntl.h): F_ADD_SEALS = 1033,
 * F_GET_SEALS = 1034 (F_LINUX_SPECIFIC_BASE 1024 + 9/10).
 * Seals are shmem/hugetlbfs-scoped: F_ADD_SEALS on a file
 * whose inode carries no seals pointer answers -EINVAL (the
 * kernel's memfd_file_seals_ptr covers ANY shmem inode --
 * every tmpfs regular file included -- plus hugetlbfs, and
 * returns NULL elsewhere; no memfd-specific f_mode flag
 * exists). A '/'-created tmpfs file is born seals=0 and a
 * writable fd on it ACCEPTS F_ADD_SEALS (rc=0), so the
 * '/'-file -EINVAL bound is unreachable because sealing
 * succeeds there -- the negative bound needs a real
 * non-shmem S_IFREG inode. (Re-aim corr-w25-memfd-seal,
 * F-W25MD-REV-2.) PROT_READ/MAP_PRIVATE mmap of a
 * F_SEAL_WRITE'd memfd stays legal -- the seal blocks
 * writes, not reads.
 *
 * Errno surfaces the legs record verbatim: -EPERM (1) the
 * seal contract refusing write/grow/shrink/re-seal, -EINVAL
 * (22) the unknown-flag and not-a-memfd bounds, -ENOSYS (38)
 * no memfd door at all.
 *
 * struct stat (x86_64) fields the legs decode: st_ino @8
 * (u64) -- each memfd_create allocates a fresh shmem inode,
 * so the second memfd's ino != the first's (the "fresh
 * inode" evidence is a kernel-issued inode number, not a
 * fabricated field).
 *
 * Open-mode bits the regular-file bound needs beyond the
 * shared header's O_RDONLY/O_WRONLY/O_RDWR: O_CREAT 0100
 * makes the file the kernel then refuses to seal.
 */
#ifndef W25_MEMFD_UART_H
#define W25_MEMFD_UART_H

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

#define W25_SYS_fstat        5
#define W25_SYS_lseek        8
#define W25_SYS_mmap         9
#define W25_SYS_munmap      11
#define W25_SYS_ftruncate   77
#define W25_SYS_fcntl       72
#define W25_SYS_memfd_create 319

#define W25_SEEK_SET 0

#define W25_PROT_READ   0x1
#define W25_MAP_PRIVATE 0x02

#define W25_F_ADD_SEALS 1033
#define W25_F_GET_SEALS 1034

#define W25_F_SEAL_SEAL   0x01
#define W25_F_SEAL_SHRINK 0x02
#define W25_F_SEAL_GROW   0x04
#define W25_F_SEAL_WRITE  0x08
#define W25_F_SEAL_ALL    0x0f

#define W25_MFD_CLOEXEC       0x01
#define W25_MFD_ALLOW_SEALING 0x02
#define W25_MFD_FLAGS         (W25_MFD_CLOEXEC | W25_MFD_ALLOW_SEALING)

#define W25_O_CREAT 00000100

#define W25_EPERM   1
#define W25_EINVAL 22
#define W25_ENOSYS 38

static long w25_fstat(int fd, char *st)
{
    return w25_sc2(W25_SYS_fstat, (unsigned long)fd,
                   (unsigned long)st);
}

static long w25_lseek(int fd, long off, int whence)
{
    return w25_sc3(W25_SYS_lseek, (unsigned long)fd,
                   (unsigned long)off, (unsigned long)whence);
}

static long w25_mmap(unsigned long addr, unsigned long len,
                     int prot, int flags, int fd, unsigned long off)
{
    return w25_sc6(W25_SYS_mmap, addr, len, (unsigned long)prot,
                   (unsigned long)flags, (unsigned long)fd, off);
}

static long w25_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25_SYS_munmap, addr, len);
}

static long w25_ftruncate(int fd, long len)
{
    return w25_sc2(W25_SYS_ftruncate, (unsigned long)fd,
                   (unsigned long)len);
}

static long w25_fcntl(int fd, int cmd, unsigned long arg)
{
    return w25_sc3(W25_SYS_fcntl, (unsigned long)fd,
                   (unsigned long)cmd, arg);
}

static long w25_memfd_create(const char *name, unsigned long flags)
{
    return w25_sc2(W25_SYS_memfd_create, (unsigned long)name,
                   flags);
}

/* st_ino (u64) out of a raw 144-byte stat buffer -- offset 8
 * on x86_64. */
static unsigned long w25_stat_ino(const char *st)
{
    unsigned long v = 0;
    int i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | (unsigned long)(unsigned char)st[8 + i];
    return v;
}

#endif /* W25_MEMFD_UART_H */
