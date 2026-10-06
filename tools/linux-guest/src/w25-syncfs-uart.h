/* w25-syncfs-uart.h -- the syncfs(2)/sync_file_range(2) door over
 * the shared w25-proc-uart.h layer: the two fd-scoped flush
 * syscalls, the pread/pwrite positional-io pair the dirty-range
 * legs write and re-read through, umount2 for the teardown, and
 * the signed-decimal printer the verbatim negative rc fields
 * (-EBADF/-EINVAL) emit through. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_pread64(fd, buf, count, pos)               nr 17
 *   sys_pwrite64(fd, buf, count, pos)              nr 18
 *   sys_umount2(target, flags)                     nr 166
 *   sys_sync_file_range(fd, off, nbytes, flags)    nr 277
 *   sys_syncfs(fd)                                 nr 306
 *
 * syncfs(2) is the fd-scoped whole-filesystem flush: it commits
 * every dirty page, inode, and superblock of the filesystem that
 * contains the passed fd -- strictly wider than fsync(2)'s
 * single-file scope (w24-fileio-persist rode fsync+sync; syncfs
 * itself was never the measured object). Verified kernel-side
 * verdicts the legs record verbatim:
 *   fd not open                              -> -EBADF (-9)
 *   valid fd                                 -> rc 0 (accepted;
 *       a second syncfs on the same fd answers 0 again)
 *
 * sync_file_range(2) writes out a byte range of one file with a
 * three-bit flag word (include/uapi/linux/fs.h):
 *   SYNC_FILE_RANGE_WAIT_BEFORE  1 -- wait on already-submitted
 *                                     writeback in the range
 *   SYNC_FILE_RANGE_WRITE        2 -- submit the dirty pages
 *   SYNC_FILE_RANGE_WAIT_AFTER   4 -- wait on the submitted pages
 *   SYNC_FILE_RANGE_WRITE_AND_WAIT 7 -- all three, the
 *                                     before-and-after pair
 * any bit outside WRITE|WAIT_BEFORE|WAIT_AFTER -> -EINVAL (-22).
 *
 * The block-device leg's needle: the persona writes it into a
 * file on the mounted ext4 and the leg-side census scans the
 * virtio_blk model's private backing for it (`bsk=` sector /
 * `bref=` pristine-image count) -- one constant both sides
 * quote, so the packed source and the census cannot drift
 * apart (the w25fp convention).
 */
#ifndef W25_SYNCFS_UART_H
#define W25_SYNCFS_UART_H

#include "w25-proc-uart.h"

#define W25FS_SYS_pread64         17
#define W25FS_SYS_pwrite64        18
#define W25FS_SYS_umount2         166
#define W25FS_SYS_sync_file_range 277
#define W25FS_SYS_syncfs          306

/* asm-generic open flags the shared door does not carry. */
#define W25FS_O_CREAT    00000100
#define W25FS_O_TRUNC    00001000
#define W25FS_O_NOFOLLOW 00400000

/* sync_file_range flag bits + the combined before/after form. */
#define W25FS_SFR_WAIT_BEFORE 1
#define W25FS_SFR_WRITE       2
#define W25FS_SFR_WAIT_AFTER  4
#define W25FS_SFR_WRITE_AND_WAIT 7

/* Verified errno magnitudes the negative legs assert. */
#define W25FS_EBADF 9
#define W25FS_EINVAL 22

/* The backing-flush needle quoted verbatim on both sides of the
 * carrier: the persona writes it at file offset 0 inside the
 * pack-populated /mnt/w25fs-b.bin and the leg scans the live
 * virtio_blk backing for it (byte-wise -- a file's data block
 * need not sit sector-aligned to the string). 27 bytes. */
#define W25FS_BDEV_NEEDLE "W25FS-BDEV-f5d2a8c1e6b94037"
#define W25FS_BDEV_NLEN 27

static long w25fs_pread64(int fd, void *buf, unsigned long n,
                          unsigned long off)
{
    return w25_sc4(W25FS_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, n, off);
}

static long w25fs_pwrite64(int fd, const void *buf, unsigned long n,
                           unsigned long off)
{
    return w25_sc4(W25FS_SYS_pwrite64, (unsigned long)fd,
                   (unsigned long)buf, n, off);
}

static long w25fs_umount2(const char *target, unsigned long flags)
{
    return w25_sc2(W25FS_SYS_umount2, (unsigned long)target,
                   flags);
}

static long w25fs_sync_file_range(int fd, unsigned long off,
                                 unsigned long n, unsigned long flags)
{
    return w25_sc4(W25FS_SYS_sync_file_range, (unsigned long)fd,
                   off, n, flags);
}

static long w25fs_syncfs(int fd)
{
    return w25_sc1(W25FS_SYS_syncfs, (unsigned long)fd);
}

/* Signed-decimal field printer -- the rc fields carry verbatim
 * negatives (rc=-9 on the bad-fd door, rc=-22 on the bad-flag
 * door). Same shape as the sibling lanes' i64 printers, kept
 * lane-local so each lane's machinery pins stay independent. */
static void w25fs_ln_i64(struct w25_ln *l, long v)
{
    unsigned long u;
    if (v < 0) {
        if (l->n < W25_LN_MAX - 2)
            l->b[l->n++] = '-';
        u = (unsigned long)(-v);
    } else {
        u = (unsigned long)v;
    }
    w25_ln_u32(l, u);
}

#endif /* W25_SYNCFS_UART_H */
