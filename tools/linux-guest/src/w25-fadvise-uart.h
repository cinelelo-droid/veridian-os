/* w25-fadvise-uart.h -- the fadvise64(2) door over the shared
 * w25-proc-uart.h layer: the fadvise64/pread64 syscalls, the
 * POSIX_FADV_ advice numbers the uapi carries, and the open-flag
 * octals the scratch-file leg rides. Kept lane-local so the
 * pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_pread64(fd, buf, count, pos)                   nr 17
 *   sys_fadvise64_64(fd, offset, len, advice)          nr 221
 *
 * fadvise advice numbers (include/uapi/asm-generic/fadvise.h):
 *   POSIX_FADV_NORMAL      0 -- default readahead window
 *   POSIX_FADV_RANDOM      1 -- expect random order
 *   POSIX_FADV_SEQUENTIAL  2 -- expect sequential order
 *   POSIX_FADV_WILLNEED    3 -- initiate readahead now
 *   POSIX_FADV_DONTNEED    4 -- drop the range's page cache
 *   POSIX_FADV_NOREUSE     5 -- data used once, no reuse expected
 *
 * Verified kernel-side verdicts the legs record verbatim
 * (host-probed on 6.8 before the guest run):
 *   advice value outside 0..5                      -> -EINVAL
 *   fd closed or never opened                      -> -EBADF
 *   fd on a pipe or socket (no i_mapping)          -> -ESPIPE
 *   len with sign bit set (loff_t < 0)             -> -EINVAL
 *   O_WRONLY fd on a regular file                  -> rc 0
 *      (vfs_fadvise carries no FMODE_READ gate --
 *      the O_WRONLY/O_RDONLY distinction the ABI
 *      does not make; recorded verbatim)
 *   every advice on a regular file                 -> rc 0 and
 *      the bytes re-read identical (advisory is
 *      semantic-preserving; DONTNEED drops clean
 *      page-cache pages only -- on the ramfs rootfs
 *      the pages are the file, so the byte stream
 *      is guaranteed preserved)
 */
#ifndef W25_FADVISE_UART_H
#define W25_FADVISE_UART_H

#include "w25-proc-uart.h"

#define W25FA_SYS_pread64    17
#define W25FA_SYS_fadvise64  221

#define W25FA_FADV_NORMAL     0
#define W25FA_FADV_RANDOM     1
#define W25FA_FADV_SEQUENTIAL 2
#define W25FA_FADV_WILLNEED   3
#define W25FA_FADV_DONTNEED   4
#define W25FA_FADV_NOREUSE    5

/* O_CREAT|O_TRUNC octals for the scratch file (rootfs is a
 * writable ramfs; the persona drops /w25fa.tmp there). O_RDWR
 * and O_WRONLY ride the shared header's defines. */
#define W25FA_O_CREAT 0100
#define W25FA_O_TRUNC 01000

#define W25FA_EBADF  9
#define W25FA_EINVAL 22
#define W25FA_ESPIPE 29

/* fadvise64(fd, offset, len, advice) -- 4 args fit the shared
 * sc4 door (a4 on r10). offset/len are single-register 64-bit
 * values on x86_64 (the fadvise64_64 pair-splitting form is a
 * 32-bit ABI concern only). */
static long w25fa_fadvise(int fd, unsigned long off,
                        unsigned long len, int advice)
{
    return w25_sc4(W25FA_SYS_fadvise64, (unsigned long)fd, off,
                   len, (unsigned long)advice);
}

/* pread64(fd, buf, count, pos) -- positioned read so every
 * re-read proof addresses its exact byte range without an
 * lseek step on the shared fd. */
static long w25fa_pread(int fd, unsigned char *buf,
                        unsigned long count, unsigned long pos)
{
    return w25_sc4(W25FA_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, count, pos);
}

#endif /* W25_FADVISE_UART_H */
