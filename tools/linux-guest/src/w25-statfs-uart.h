/* w25-statfs-uart.h -- the statfs(2)/fstatfs(2) filesystem-
 * geometry query door over the shared w25-proc-uart.h layer
 * for the w25-statfs lane: the path-scoped and fd-scoped
 * superblock readouts PLUS the fixture calls whose mounts and
 * files give the geometry something to name (mkdir / mount
 * tmpfs with a size= config / open / write / unlink / rmdir /
 * umount2 / pipe for the pipefs fd door). Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mkdir(path, mode)                              nr 83
 *   sys_rmdir(path)                                    nr 84
 *   sys_unlink(path)                                   nr 87
 *   sys_statfs(path, buf)                              nr 137
 *   sys_fstatfs(fd, buf)                               nr 138
 *   sys_umount2(path, flags)                           nr 166
 *
 * Verified kernel-side verdicts the legs record verbatim
 * (host-probed on 6.8.0-1061-aws before the guest run):
 *   statfs("/") on the initramfs rootfs       -> TMPFS_MAGIC
 *      0x01021994 (rootfs IS an internal tmpfs instance
 *      under CONFIG_TMPFS -- the guest's own wire verdict
 *      corrected the lane's first ramfs guess; ramfs only
 *      appears on this lane's own cutover mount)
 *   statfs("/proc")                           -> 0x9fa0
 *      (PROC_SUPER_MAGIC)
 *   statfs("/sys")                            -> 0x62656572
 *      (SYSFS_MAGIC)
 *   statfs("/dev") on devtmpfs                -> TMPFS_MAGIC
 *      0x01021994 (devtmpfs is shmem-backed)
 *   statfs(tmpfs size=4m mount)               -> 0x01021994 +
 *      f_blocks=1024 (the size= config verbatim, 4 KiB
 *      pages) -- the same proof w25-mount-api's fsconfig
 *      size=4m rode
 *   fstatfs(dirfd) vs statfs(path)            -> field-equal
 *      (type/fsid/flags identical -- the two doors read the
 *      same superblock)
 *   fstatfs(O_PATH fd)                        -> rc 0 (one of
 *      the few doors an empty-path fd still answers)
 *   fstatfs(pipe end)                         -> rc 0,
 *      PIPEFS_MAGIC 0x50495045
 *   statfs(nonexistent path)                  -> -ENOENT
 *   fstatfs(closed fd)                        -> -EBADF
 *   statfs(path, bad ptr) / fstatfs(fd, bad)  -> -EFAULT
 *   write 8 KiB into the size=4m tmpfs        -> f_bfree
 *      drops exactly 2 (the geometry is live)
 */
#ifndef W25_STATFS_UART_H
#define W25_STATFS_UART_H

#include "w25-proc-uart.h"

#define W25ST_SYS_mkdir    83
#define W25ST_SYS_rmdir    84
#define W25ST_SYS_unlink   87
#define W25ST_SYS_statfs   137
#define W25ST_SYS_fstatfs  138
#define W25ST_SYS_umount2  166

/* O_DIRECTORY: open must name a directory; O_PATH: the empty
 * fd that still answers fstatfs (asm-generic fcntl.h octal --
 * 010000000 = 0x200000, the w25-landlock lane's verified
 * constant). O_CREAT|O_TRUNC ride the scratch file create. */
#define W25ST_O_DIRECTORY 00200000
#define W25ST_O_PATH      010000000
#define W25ST_O_CREAT     0100
#define W25ST_O_TRUNC     01000

#define W25ST_ENOENT 2
#define W25ST_EBADF  9
#define W25ST_EFAULT 14

/* uapi linux/magic.h (verified on the box's 6.8 headers oracle
 * -- the staged 7.1.13 guest kernel carries the same words). */
#define W25ST_RAMFS_MAGIC    0x858458f6UL
#define W25ST_TMPFS_MAGIC    0x01021994UL
#define W25ST_PROC_MAGIC     0x9fa0UL
#define W25ST_SYSFS_MAGIC    0x62656572UL
#define W25ST_PIPEFS_MAGIC   0x50495045UL

/* x86_64 `struct statfs` -- uapi-exact 120-byte layout:
 * f_type @0, f_bsize @8, f_blocks @16, f_bfree @24,
 * f_bavail @32, f_files @40, f_ffree @48, f_fsid @56
 * (__kernel_fsid_t = int val[2] = 8 B -- the F-W25MA-REV-3
 * lesson: NOT a 16-byte member), f_namelen @64, f_frsize @72,
 * f_flags @80, f_spare[4] @88..119. gcc offsetof probe on the
 * persona header + libc statfs cross-verified. */
struct w25st_statfs {
    long f_type;
    long f_bsize;
    unsigned long f_blocks;
    unsigned long f_bfree;
    unsigned long f_bavail;
    unsigned long f_files;
    unsigned long f_ffree;
    int f_fsid[2];
    long f_namelen;
    long f_frsize;
    long f_flags;
    long f_spare[4];
};

/* statfs(path, buf) -- the path-scoped geometry door: names
 * the superblock of the filesystem the path resolves into
 * (symlinks followed -- statfs("/proc/self/fd") still reads
 * proc). */
static long w25st_statfs(const char *path, struct w25st_statfs *b)
{
    return w25_sc2(W25ST_SYS_statfs, (unsigned long)path,
                   (unsigned long)b);
}

/* fstatfs(fd, buf) -- the fd-scoped sibling: names the
 * superblock of the filesystem the fd lives on. Any fd
 * answers -- a dirfd, a regular file, an O_PATH handle, even
 * a pipe end (its filesystem is pipefs). */
static long w25st_fstatfs(int fd, struct w25st_statfs *b)
{
    return w25_sc2(W25ST_SYS_fstatfs, (unsigned long)fd,
                   (unsigned long)b);
}

static long w25st_mkdir(const char *path, int mode)
{
    return w25_sc2(W25ST_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25st_rmdir(const char *path)
{
    return w25_sc1(W25ST_SYS_rmdir, (unsigned long)path);
}

static long w25st_unlink(const char *path)
{
    return w25_sc1(W25ST_SYS_unlink, (unsigned long)path);
}

static long w25st_umount2(const char *path, int flags)
{
    return w25_sc2(W25ST_SYS_umount2, (unsigned long)path,
                   (unsigned long)flags);
}

/* mount("tmpfs", dst, "tmpfs", flags, data) -- the shared
 * w25_mount hardcodes data=0; the size= option rides the data
 * argument (size=4m -> f_blocks=1024 4 KiB pages verbatim). */
static long w25st_mount_tmpfs(const char *dst, const char *data)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)"tmpfs",
                   (unsigned long)dst, (unsigned long)"tmpfs",
                   0, (unsigned long)data);
}

/* mount("ramfs", dst, "ramfs", 0, NULL) -- the cutover door:
 * the same path that read TMPFS on the rootfs superblock
 * reports RAMFS + zero-block geometry once the ramfs
 * instance lands on it. */
static long w25st_mount_ramfs(const char *dst)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)"ramfs",
                   (unsigned long)dst, (unsigned long)"ramfs",
                   0, 0);
}

/* Signed decimal for the rc/errno fields (rc=-2 / rc=-9 /
 * rc=-14 carry the sign verbatim). */
static void w25st_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

/* The magic/type fields print as fixed 8-hex-digit words so
 * TMPFS's leading zero survives verbatim (01021994). */
static void w25st_hex8(struct w25_ln *l, unsigned long v)
{
    w25_ln_hex8(l, v & 0xffffffffUL);
}

/* Field-equal comparison for the statfs-vs-fstatfs identity
 * doors: every geometry member the kernel wrote (f_spare
 * excluded -- its bytes are pad). Single-writer persona, no
 * concurrent mutation, so even the live counters compare
 * equal. */
static int w25st_eq(const struct w25st_statfs *a,
                    const struct w25st_statfs *b)
{
    return a->f_type == b->f_type && a->f_bsize == b->f_bsize &&
           a->f_blocks == b->f_blocks &&
           a->f_bfree == b->f_bfree &&
           a->f_bavail == b->f_bavail &&
           a->f_files == b->f_files &&
           a->f_ffree == b->f_ffree &&
           a->f_fsid[0] == b->f_fsid[0] &&
           a->f_fsid[1] == b->f_fsid[1] &&
           a->f_namelen == b->f_namelen &&
           a->f_frsize == b->f_frsize &&
           a->f_flags == b->f_flags;
}

#endif /* W25_STATFS_UART_H */
