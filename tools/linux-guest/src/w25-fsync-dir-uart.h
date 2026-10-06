/* w25-fsync-dir-uart.h -- the fsync(2)/fdatasync(2) door over
 * the shared w25-proc-uart.h layer for the w25-fsync-dir lane:
 * the pair of flush doors PLUS the dirent-mutating calls whose
 * dirty directory inode they flush (mkdir / create / rename /
 * unlink / rmdir), the getdents64 dirent readback, and the ro
 * mount the EROFS door rides. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_lseek(fd, off, whence)                         nr 8
 *   sys_fsync(fd)                                      nr 74
 *   sys_fdatasync(fd)                                  nr 75
 *   sys_rename(old, new)                               nr 82
 *   sys_mkdir(path, mode)                              nr 83
 *   sys_rmdir(path)                                    nr 84
 *   sys_unlink(path)                                   nr 87
 *   sys_umount2(path, flags)                           nr 166
 *   sys_getdents64(fd, buf, count)                     nr 217
 *
 * Verified kernel-side verdicts the legs record verbatim
 * (host-probed on 6.8.0-1061-aws before the guest run):
 *   fsync(dirfd O_RDONLY|O_DIRECTORY)               -> rc 0
 *      (the directory f_op carries noop_fsync on the
 *      ramfs/tmpfs class -- the flush door exists and
 *      drains the dirent inode, not the file's data)
 *   fdatasync(dirfd) post rename                    -> rc 0
 *   fsync(regular O_RDWR fd)                        -> rc 0
 *   fsync(closed dirfd)                             -> -EBADF
 *   fsync(pipe end) / fdatasync(pipe end)           -> -EINVAL
 *      (the pipe's f_op carries no fsync door at all;
 *      -ESPIPE is the seek-class refusal a pos-bearing
 *      op earns, not the fsync verdict -- the "-EINVAL/
 *      ESPIPE" pair in the brief resolves to -EINVAL
 *      verbatim on the real kernel)
 *   fsync(dirfd) on an MS_RDONLY mount              -> rc 0
 *      (nothing dirty to flush; -EROFS is the create/
 *      write refusal class, not the bare flush -- the
 *      guest kernel's verdict lands verbatim either way)
 */
#ifndef W25_FSYNC_DIR_UART_H
#define W25_FSYNC_DIR_UART_H

#include "w25-proc-uart.h"

#define W25FSD_SYS_lseek      8
#define W25FSD_SYS_fsync      74
#define W25FSD_SYS_fdatasync  75
#define W25FSD_SYS_rename     82
#define W25FSD_SYS_mkdir      83
#define W25FSD_SYS_rmdir      84
#define W25FSD_SYS_unlink     87
#define W25FSD_SYS_umount2    166
#define W25FSD_SYS_getdents64 217

/* O_DIRECTORY: open must name a directory (asm-generic
 * fcntl.h octal). O_CREAT|O_TRUNC ride the scratch file
 * create inside the watched dir; MS_RDONLY arms the ro
 * mount door. */
#define W25FSD_O_DIRECTORY 00200000
#define W25FSD_O_CREAT     0100
#define W25FSD_O_TRUNC     01000
#define W25FSD_MS_RDONLY   1

#define W25FSD_EBADF  9
#define W25FSD_EINVAL 22
#define W25FSD_EROFS  30

#define W25FSD_SEEK_SET 0

/* fsync(fd) -- the flush door. rc 0 on a directory fd is the
 * measured object: the dirent inode drains, never the file's
 * data. */
static long w25fsd_fsync(int fd)
{
    return w25_sc1(W25FSD_SYS_fsync, (unsigned long)fd);
}

/* fdatasync(fd) -- the data-only sibling door; on a directory
 * fd the dirent inode is the whole payload either way. */
static long w25fsd_fdatasync(int fd)
{
    return w25_sc1(W25FSD_SYS_fdatasync, (unsigned long)fd);
}

static long w25fsd_mkdir(const char *path, int mode)
{
    return w25_sc2(W25FSD_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25fsd_rmdir(const char *path)
{
    return w25_sc1(W25FSD_SYS_rmdir, (unsigned long)path);
}

static long w25fsd_unlink(const char *path)
{
    return w25_sc1(W25FSD_SYS_unlink, (unsigned long)path);
}

static long w25fsd_rename(const char *old, const char *newp)
{
    return w25_sc2(W25FSD_SYS_rename, (unsigned long)old,
                   (unsigned long)newp);
}

static long w25fsd_umount2(const char *path, int flags)
{
    return w25_sc2(W25FSD_SYS_umount2, (unsigned long)path,
                   (unsigned long)flags);
}

/* getdents64(fd, buf, count) -- the dirent readback: the
 * kernel's own linux_dirent64 records carry the dirent bytes
 * the dirfd flush drained. */
static long w25fsd_getdents64(int fd, unsigned char *buf,
                              unsigned long count)
{
    return w25_sc3(W25FSD_SYS_getdents64, (unsigned long)fd,
                   (unsigned long)buf, count);
}

/* lseek(fd, 0, SEEK_SET) -- rewinds a directory fd's getdents
 * cursor when a second scan off the same fd is wanted (the
 * persona prefers fresh opens; kept for completeness). */
static long w25fsd_lseek0(int fd)
{
    return w25_sc3(W25FSD_SYS_lseek, (unsigned long)fd, 0,
                   W25FSD_SEEK_SET);
}

#endif /* W25_FSYNC_DIR_UART_H */
