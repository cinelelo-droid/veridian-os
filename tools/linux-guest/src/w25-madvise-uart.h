/* w25-madvise-uart.h -- the madvise(2) door over the shared
 * w25-proc-uart.h layer: the mmap/munmap/madvise/open/write/
 * fsync/close syscalls, the PROT_/MAP_ flag words, the MADV_
 * advice numbers the uapi carries, and the open-flag octals the
 * shared-file leg rides. Kept lane-local so the pinned sibling
 * headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mmap(addr, len, prot, flags, fd, off)           nr 9
 *   sys_munmap(addr, len)                               nr 11
 *   sys_madvise(addr, len, advice)                      nr 28
 *   sys_fsync(fd)                                       nr 74
 *
 * madvise advice numbers (include/uapi/asm-generic/mman-common.h):
 *   MADV_NORMAL      0 -- default readahead heuristics
 *   MADV_RANDOM      1 -- expect random order: no readahead
 *   MADV_SEQUENTIAL  2 -- expect sequential order: aggressive
 *                         readahead
 *   MADV_WILLNEED    3 -- prefetch the range now
 *   MADV_DONTNEED    4 -- drop the range: private anon refaults
 *                         zero pages; shared mappings repopulate
 *                         from the underlying object's up-to-date
 *                         contents (the page cache keeps dirty
 *                         map-writes -- the shared-vs-private
 *                         distinction the sdn leg proves)
 *   MADV_FREE        8 -- pages may be reclaimed; post-state is
 *                         unspecified (the fre leg records the
 *                         observed z verbatim, asserts rc only)
 *
 * Verified kernel-side verdicts the legs record verbatim
 * (host-probed on 6.8 before the guest run):
 *   unaligned addr or unknown advice value      -> -EINVAL
 *   range not under a live VMA                  -> -ENOMEM
 *   private anon DONTNEED                       -> rc 0 + zeros
 *   shared file DONTNEED (dirty map-writes)     -> rc 0 + the
 *                                                  shared page
 *                                                  cache keeps
 *                                                  the data
 *                                                  (not zeros)
 */
#ifndef W25_MADVISE_UART_H
#define W25_MADVISE_UART_H

#include "w25-proc-uart.h"

#define W25MAD_SYS_madvise 28
#define W25MAD_SYS_fsync   74

#define W25MAD_PROT_READ  1
#define W25MAD_PROT_WRITE 2

#define W25MAD_MAP_SHARED    0x01
#define W25MAD_MAP_PRIVATE   0x02
#define W25MAD_MAP_ANONYMOUS 0x20

#define W25MAD_MADV_NORMAL     0
#define W25MAD_MADV_RANDOM     1
#define W25MAD_MADV_SEQUENTIAL 2
#define W25MAD_MADV_WILLNEED   3
#define W25MAD_MADV_DONTNEED   4
#define W25MAD_MADV_FREE       8

/* O_CREAT|O_TRUNC octals for the shared-file leg's scratch file
 * (rootfs is a writable ramfs; the persona drops /w25mad.tmp
 * there). O_RDWR rides the shared header's define. */
#define W25MAD_O_CREAT 0100
#define W25MAD_O_TRUNC 01000

#define W25MAD_ENOMEM 12
#define W25MAD_EINVAL 22

/* A never-mapped VA for the -ENOMEM door: 0x700000000000 sits
 * under the 47-bit TASK_SIZE (~128 TiB), above every mapping a
 * fresh /init carries, and disjoint from the sibling lanes'
 * 0x600000000000 reservation band -- nothing in this persona
 * ever maps it. */
#define W25MAD_UNMAPPED_VA 0x700000000000UL

/* The sixth-argument syscall form mmap needs (fd on r8, off on
 * r9) -- the shared door tops out at w25_sc5, so the lane
 * carries its own copy like w25-mremap-uart.h does. */
static inline long w25mad_sc6(long nr, unsigned long a1, unsigned long a2,
                              unsigned long a3, unsigned long a4,
                              unsigned long a5, unsigned long a6)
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

static long w25mad_mmap(unsigned long addr, unsigned long len, int prot,
                        int flags, long fd, unsigned long off)
{
    return w25mad_sc6(9, addr, len, (unsigned long)prot,
                   (unsigned long)flags, (unsigned long)fd, off);
}

static long w25mad_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(11, addr, len);
}

static long w25mad_madvise(unsigned long addr, unsigned long len,
                           int advice)
{
    return w25_sc3(W25MAD_SYS_madvise, addr, len,
                   (unsigned long)advice);
}

static long w25mad_fsync(int fd)
{
    return w25_sc1(W25MAD_SYS_fsync, (unsigned long)fd);
}

#endif /* W25_MADVISE_UART_H */
