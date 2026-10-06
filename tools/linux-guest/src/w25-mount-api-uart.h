/* w25-mount-api-uart.h -- the lane-local door header for the
 * w25-mount-api persona: the first new-mount-API chain
 * (fsopen(2)/fsconfig/fsmount/move_mount/open_tree, the five
 * calls that replaced mount(2) in linux 5.2) exercised
 * end-to-end in the guest. Rides the shared w25-proc-uart.h
 * door (COM1 emit + base lifecycle set); this header carries
 * only what the lane adds: the five new-API syscall doors,
 * umount2/mkdir/statfs/stat for the fixture, and the flag
 * constants the marks print verbatim.
 *
 * Syscall numbers re-checked against the x86_64 uapi
 * (asm/unistd_64.h): open_tree 428, move_mount 429,
 * fsopen 430, fsconfig 431, fsmount 432, umount2 166,
 * mkdir 83, newstat 4, statfs 137, clock_gettime 228.
 * Flag words re-checked against linux/mount.h /
 * include/uapi: FSOPEN_CLOEXEC=1, FSCONFIG_SET_STRING=1,
 * FSCONFIG_CMD_CREATE=6, FSCONFIG_CMD_RECONFIGURE=7,
 * FSMOUNT_CLOEXEC=1, MOVE_MOUNT_F_EMPTY_PATH=0x4,
 * MOVE_MOUNT__MASK=0x377 (SET_GROUP 0x100 + BENEATH
 * 0x200 joined the mask in linux 6.8; re-corrected by
 * corr-w25-mount-api -- the pre-corr decl carried the
 * pre-6.8 0x177), OPEN_TREE_CLONE=1,
 * OPEN_TREE_CLOEXEC=O_CLOEXEC. */
#ifndef W25_MOUNT_API_UART_H
#define W25_MOUNT_API_UART_H

#include "w25-proc-uart.h"

#define W25MA_SYS_newstat      4
#define W25MA_SYS_mkdir        83
#define W25MA_SYS_statfs       137
#define W25MA_SYS_umount2      166
#define W25MA_SYS_clock_gettime 228
#define W25MA_SYS_open_tree    428
#define W25MA_SYS_move_mount   429
#define W25MA_SYS_fsopen       430
#define W25MA_SYS_fsconfig     431
#define W25MA_SYS_fsmount      432

/* linux/mount.h flag words (verbatim uapi). */
#define W25MA_FSOPEN_CLOEXEC           0x00000001
#define W25MA_FSCONFIG_SET_STRING      1
#define W25MA_FSCONFIG_CMD_CREATE      6
#define W25MA_FSCONFIG_CMD_RECONFIGURE 7
#define W25MA_FSMOUNT_CLOEXEC          0x00000001
#define W25MA_MOVE_MOUNT_F_EMPTY_PATH  0x00000004
#define W25MA_MOVE_MOUNT__MASK         0x00000377
#define W25MA_OPEN_TREE_CLONE          1
#define W25MA_OPEN_TREE_CLOEXEC        002000000 /* O_CLOEXEC */
#define W25MA_AT_FDCWD                 (-100)

/* open(2) flags the shared door does not carry. */
#define W25MA_O_CREAT   00000100
#define W25MA_O_EXCL    00000200
#define W25MA_O_CLOEXEC 002000000

#define W25MA_TMPFS_MAGIC 0x1021994u

/* errno literals the marks may carry verbatim. */
#define W25MA_EPERM    1
#define W25MA_ENOENT   2
#define W25MA_EBUSY    16
#define W25MA_ENODEV   19
#define W25MA_EINVAL   22
#define W25MA_ENOSYS   38

#define W25MA_CLOCK_MONOTONIC 1

/* x86_64 `struct stat` (kernel layout; only the fields the
 * marks print are used -- st_size @48). */
struct w25ma_stat {
    unsigned long long st_dev;
    unsigned long long st_ino;
    unsigned long long st_nlink;
    unsigned int st_mode;
    unsigned int st_uid;
    unsigned int st_gid;
    unsigned int st_pad0;
    unsigned long long st_rdev;
    long long st_size;
    long long st_blksize;
    long long st_blocks;
    struct w25_timespec st_atim;
    struct w25_timespec st_mtim;
    struct w25_timespec st_ctim;
    long long st_reserved[3];
};

/* x86_64 `struct statfs` -- f_type @0, f_bsize @8,
 * f_blocks @16, f_fsid @56 = uapi __kernel_fsid_t
 * (int val[2], 8 B), f_namelen @64, f_frsize @72,
 * f_flags @80, f_spare @88, sizeof 120 (re-corrected by
 * corr-w25-mount-api -- the pre-corr decl carried a
 * 16-byte fsid). */
struct w25ma_statfs {
    long long f_type;
    long long f_bsize;
    unsigned long long f_blocks;
    unsigned long long f_bfree;
    unsigned long long f_bavail;
    unsigned long long f_files;
    unsigned long long f_ffree;
    int f_fsid[2];
    long long f_namelen;
    long long f_frsize;
    long long f_flags;
    long long f_spare[4];
};

static long w25ma_mkdir(const char *path, unsigned int mode)
{
    return w25_sc2(W25MA_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25ma_umount2(const char *path, long flags)
{
    return w25_sc2(W25MA_SYS_umount2, (unsigned long)path,
                   (unsigned long)flags);
}

static long w25ma_stat(const char *path, struct w25ma_stat *st)
{
    return w25_sc2(W25MA_SYS_newstat, (unsigned long)path,
                   (unsigned long)st);
}

static long w25ma_statfs(const char *path, struct w25ma_statfs *s)
{
    return w25_sc2(W25MA_SYS_statfs, (unsigned long)path,
                   (unsigned long)s);
}

static long w25ma_fsopen(const char *name, unsigned int flags)
{
    return w25_sc2(W25MA_SYS_fsopen, (unsigned long)name,
                   (unsigned long)flags);
}

static long w25ma_fsconfig(long fd, unsigned int cmd,
                           const char *key, const void *value,
                           int aux)
{
    return w25_sc5(W25MA_SYS_fsconfig, (unsigned long)fd,
                   (unsigned long)cmd, (unsigned long)key,
                   (unsigned long)value, (unsigned long)aux);
}

static long w25ma_fsmount(long fd, unsigned int flags,
                          unsigned int mount_attrs)
{
    return w25_sc3(W25MA_SYS_fsmount, (unsigned long)fd,
                   (unsigned long)flags,
                   (unsigned long)mount_attrs);
}

static long w25ma_move_mount(long from_dfd, const char *from_path,
                             long to_dfd, const char *to_path,
                             unsigned int flags)
{
    return w25_sc5(W25MA_SYS_move_mount, (unsigned long)from_dfd,
                   (unsigned long)from_path, (unsigned long)to_dfd,
                   (unsigned long)to_path, (unsigned long)flags);
}

static long w25ma_open_tree(long dfd, const char *path,
                            unsigned int flags)
{
    return w25_sc3(W25MA_SYS_open_tree, (unsigned long)dfd,
                   (unsigned long)path, (unsigned long)flags);
}

static long w25ma_clock_mono(struct w25_timespec *ts)
{
    return w25_sc2(W25MA_SYS_clock_gettime,
                   W25MA_CLOCK_MONOTONIC, (unsigned long)ts);
}

/* Signed decimal for the errno read-outs: the negative
 * returns ARE the evidence, so they print verbatim. */
static void ma_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_MOUNT_API_UART_H */
