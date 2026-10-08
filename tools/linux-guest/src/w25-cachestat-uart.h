/* w25-cachestat-uart.h -- the cachestat(2) door over the
 * shared w25-proc-uart.h layer: syscall nr 451 (the
 * page-cache residency oracle, live since kernel 6.5),
 * plus the file/mmap/fadvise staging doors the persona
 * needs to build measured residency states, and the
 * verdict constants. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_lseek(fd, off, whence)                              nr 8
 *   sys_mmap(addr, len, prot, flags, fd, off)               nr 9
 *   sys_mprotect(addr, len, prot)                          nr 10
 *   sys_munmap(addr, len)                                  nr 11
 *   sys_pread64(fd, buf, cnt, off)                         nr 17
 *   sys_socket(fam, type, proto)                           nr 41
 *   sys_fsync(fd)                                          nr 74
 *   sys_ftruncate(fd, len)                                 nr 77
 *   sys_fadvise64(fd, off, len, advice)                   nr 221
 *   sys_memfd_create(name, flags)                         nr 319
 *   sys_memfd_secret(flags)                               nr 447
 *   sys_cachestat(fd, csr, cstat, flags)                  nr 451
 *
 * The cachestat contract (mm/filemap.c SYSCALL_DEFINE4 +
 * do_cachestat; all verdicts MEASURED on the host's
 * 6.8.0-1061-aws BEFORE the guest run -- kernel/logs/
 * w25-cachestat/host-probe.log): cachestat walks the
 * file's mapping xarray from first_index = off>>PAGE_SHIFT
 * to last_index = (off+len-1)>>PAGE_SHIFT (len==0 -> EOF)
 * and counts present folios (nr_cache), folios carrying
 * the dirty bit (nr_dirty), folios under writeback
 * (nr_writeback), workingset shadow entries
 * (nr_evicted), and recent shadows
 * (nr_recently_fouled). flags must be 0 (-EINVAL any
 * nonzero); a NULL/unmapped range or stat buffer is
 * -EFAULT, including a stat write that CROSSES into an
 * unmapped or read-only page. The file descriptor
 * grammar is measured truth: a bad fd is -EBADF, an
 * O_PATH fd is -EBADF, while a dir fd, a pipe, a
 * socket, /dev/null, a procfs file, an O_WRONLY fd,
 * and a memfd_secret fd all answer rc=0 with zero
 * counts (the door reads file->f_mapping, which every
 * inode carries; non-file mappings are simply empty).
 * off is NOT page-aligned-checked: a misaligned off
 * floors into the containing page (measured off=1 and
 * off=4095 both rc=0). len is byte-granular with floor
 * semantics (len=1 covers the first page; len=4097
 * covers two); off+len past EOF counts only present
 * pages; len is not clamped to a fixed maximum -- the
 * (off+len-1) arithmetic can WRAP u64 (off=4096,
 * len=~0 measured cache=0 -- the wrapped last_index
 * falls below first_index, an empty range).
 *
 * Residency battery on tmpfs/shmem (the guest surface --
 * the initramfs persona runs with no disk and no swap):
 * a fresh file reads all-zero; write() installs folios
 * (nr_cache rises, nr_dirty stays 0 -- tmpfs has no
 * writeback accounting); pread does not change it;
 * mmap read-faults on a sparse hole INSTALL folios
 * (measured c=1 -> c=3 after touching pages 0,2 of a
 * 4-page file carrying only page 3); MAP_SHARED write
 * faults install folios with dirty still 0; posix_
 * fadvise(DONTNEED) is a residency NO-OP on tmpfs
 * (unevictable without swap -- the honest divergence
 * from ext4, where the same call dropped cache 4 -> 0
 * measured on the host); close+reopen keeps residency
 * (the page cache lives on the inode, not the fd);
 * ftruncate drops the tail folios (c=4 -> c=2 -> c=0);
 * an unlinked-but-open file keeps its folios. A forked
 * child sees the identical global page cache through
 * the inherited fd. memfd_create pages count (shmem
 * mapping); memfd_secret's mapping answers rc=0 zeros
 * (secretmem folios sit outside the counted xarray);
 * and only real memory reclaim creates nr_evicted
 * shadow entries (host ext4 under a memory.high cgroup
 * pushed a 150MB file to ev=38400 + foul tracking
 * recent shadows -- never reachable on this lane's
 * guest surface, narrated as 0-by-construction).
 *
 * Errno surfaces the legs record verbatim: -EINVAL (22)
 * the flag-refusal door, -EFAULT (14) the bad-pointer
 * taxonomy, -EBADF (9) the fd grammar, -ENOSYS (38)
 * only on a kernel that never registered nr 451 (the
 * honesty fork).
 *
 */
#ifndef W25_CACHESTAT_UART_H
#define W25_CACHESTAT_UART_H

#include "w25-proc-uart.h"

/* Six-arg door for mmap(2). */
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

#define W25CS_SYS_lseek        8
#define W25CS_SYS_mmap         9
#define W25CS_SYS_mprotect    10
#define W25CS_SYS_munmap      11
#define W25CS_SYS_pread64     17
#define W25CS_SYS_socket      41
#define W25CS_SYS_fsync       74
#define W25CS_SYS_ftruncate   77
#define W25CS_SYS_fadvise64  221
#define W25CS_SYS_memfd_create 319
#define W25CS_SYS_memfd_secret 447
#define W25CS_SYS_cachestat  451

/* The frk child rides clone + CLONE_VM (not fork) so its
 * door verdict lands in the shared statics the parent
 * prints; it exits through nr 60 (the lone exit) since
 * exit_group would reap the VM-shared parent too. */
#define W25CS_SYS_clone       56
#define W25CS_SYS_exit        60
#define W25CS_CLONE_VM      0x100
#define W25CS_SIGCHLD         17

#define W25CS_O_CREAT      00000100
#define W25CS_O_TRUNC      00001000
#define W25CS_O_DIRECTORY  00200000
#define W25CS_O_PATH      010000000

#define W25CS_PROT_NONE   0
#define W25CS_PROT_READ   1
#define W25CS_PROT_WRITE  2
#define W25CS_MAP_SHARED    0x01
#define W25CS_MAP_PRIVATE   0x02
#define W25CS_MAP_ANONYMOUS 0x20

#define W25CS_SEEK_SET 0
#define W25CS_AF_UNIX  1
#define W25CS_SOCK_STREAM 1
#define W25CS_FADV_DONTNEED 4
#define W25CS_MFD_CLOEXEC 1

#define W25CS_PAGE 4096

#define W25CS_EBADF    9
#define W25CS_EFAULT  14
#define W25CS_EINVAL  22
#define W25CS_ENOSYS  38
#define W25CS_ENOENT   2

/* uapi: the range pair handed in by pointer. */
struct w25cs_range {
    unsigned long off;
    unsigned long len;
};

/* uapi struct cachestat -- five u64 fields, 40 bytes. */
struct w25cs_stat {
    unsigned long nr_cache;
    unsigned long nr_dirty;
    unsigned long nr_writeback;
    unsigned long nr_evicted;
    unsigned long nr_recently_fouled;
};

static long w25cs_cs(int fd, unsigned long off,
                     unsigned long len,
                     struct w25cs_stat *s, unsigned long flags)
{
    struct w25cs_range r;
    r.off = off;
    r.len = len;
    return w25_sc4(W25CS_SYS_cachestat, (unsigned long)fd,
                   (unsigned long)&r, (unsigned long)s, flags);
}

static long w25cs_cs_raw(int fd, struct w25cs_range *r,
                         struct w25cs_stat *s,
                         unsigned long flags)
{
    return w25_sc4(W25CS_SYS_cachestat, (unsigned long)fd,
                   (unsigned long)r, (unsigned long)s, flags);
}

static long w25cs_lseek(int fd, unsigned long off,
                        unsigned long whence)
{
    return w25_sc3(W25CS_SYS_lseek, (unsigned long)fd, off,
                   whence);
}

static long w25cs_pread(int fd, char *buf, unsigned long n,
                        unsigned long off)
{
    return w25_sc4(W25CS_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, n, off);
}

static void *w25cs_mmap(unsigned long addr, unsigned long len,
                        unsigned long prot, unsigned long flags,
                        int fd, unsigned long off)
{
    return (void *)w25_sc6(W25CS_SYS_mmap, addr, len, prot,
                           flags, (unsigned long)fd, off);
}

static long w25cs_mprotect(void *a, unsigned long n,
                           unsigned long prot)
{
    return w25_sc3(W25CS_SYS_mprotect, (unsigned long)a, n,
                   prot);
}

static long w25cs_munmap(void *a, unsigned long n)
{
    return w25_sc2(W25CS_SYS_munmap, (unsigned long)a, n);
}

static long w25cs_socket(int fam, int type, int proto)
{
    return w25_sc3(W25CS_SYS_socket, (unsigned long)fam,
                   (unsigned long)type, (unsigned long)proto);
}

static long w25cs_fsync(int fd)
{
    return w25_sc1(W25CS_SYS_fsync, (unsigned long)fd);
}

static long w25cs_ftruncate(int fd, unsigned long len)
{
    return w25_sc2(W25CS_SYS_ftruncate, (unsigned long)fd,
                   len);
}

static long w25cs_fadvise(int fd, unsigned long off,
                          unsigned long len, unsigned long adv)
{
    return w25_sc4(W25CS_SYS_fadvise64, (unsigned long)fd,
                   off, len, adv);
}

static long w25cs_memfd_create(const char *name,
                               unsigned long flags)
{
    return w25_sc2(W25CS_SYS_memfd_create,
                   (unsigned long)name, flags);
}

static long w25cs_memfd_secret(unsigned long flags)
{
    return w25_sc1(W25CS_SYS_memfd_secret, flags);
}

static long w25cs_clone(unsigned long flags, void *cstack)
{
    return w25_sc5(W25CS_SYS_clone, flags,
                   (unsigned long)cstack, 0, 0, 0);
}

static void w25cs_exit(int code)
{
    w25_sc1(W25CS_SYS_exit, (unsigned long)code);
    __builtin_unreachable();
}

/* Signed decimal for negative-rc fields. */
static void w25cs_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_CACHESTAT_UART_H */
