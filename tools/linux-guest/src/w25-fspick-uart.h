/* w25-fspick-uart.h -- the lane-local door header for the
 * w25-fspick persona: the first fspick(2) surface (x86_64 nr
 * 433, landed 5.8) exercised end-to-end in the guest. Rides
 * the shared w25-proc-uart.h door (COM1 emit + base lifecycle
 * set); this header carries only what the lane adds: the
 * fspick/fsconfig/fsmount doors, the fixture syscalls
 * (mount/umount2/mkdir/symlink/stat/statfs/readlink/fcntl/
 * chdir), and the flag constants the marks print verbatim.
 *
 * Syscall numbers re-checked against the x86_64 uapi
 * (asm/unistd_64.h): newstat 4, fcntl 72, chdir 80, mkdir 83,
 * symlink 88, readlink 89, statfs 137, umount2 166,
 * clock_gettime 228, fsconfig 431, fsmount 432, fspick 433.
 * Flag words re-checked against include/uapi/linux/mount.h:
 * FSPICK_CLOEXEC=0x1, FSPICK_SYMLINK_NOFOLLOW=0x2,
 * FSPICK_NO_AUTOMOUNT=0x4, FSPICK_EMPTY_PATH=0x8
 * (FSPICK__MASK=0xf); FSCONFIG_SET_FLAG=0,
 * FSCONFIG_SET_STRING=1, FSCONFIG_SET_FD=5,
 * FSCONFIG_CMD_CREATE=6, FSCONFIG_CMD_RECONFIGURE=7;
 * FSMOUNT_CLOEXEC=1; AT_FDCWD=-100; O_PATH=010000000,
 * O_DIRECTORY=0200000, O_CLOEXEC=02000000. */
#ifndef W25_FSPICK_UART_H
#define W25_FSPICK_UART_H

#include "w25-proc-uart.h"

#define W25PI_SYS_newstat        4
#define W25PI_SYS_fcntl          72
#define W25PI_SYS_chdir          80
#define W25PI_SYS_mkdir          83
#define W25PI_SYS_symlink        88
#define W25PI_SYS_readlink       89
#define W25PI_SYS_statfs         137
#define W25PI_SYS_mount          165
#define W25PI_SYS_umount2        166
#define W25PI_SYS_clock_gettime  228
#define W25PI_SYS_fsconfig       431
#define W25PI_SYS_fsmount        432
#define W25PI_SYS_fspick         433

/* linux/mount.h flag words (verbatim uapi). */
#define W25PI_FSPICK_CLOEXEC          0x00000001
#define W25PI_FSPICK_SYMLINK_NOFOLLOW 0x00000002
#define W25PI_FSPICK_NO_AUTOMOUNT     0x00000004
#define W25PI_FSPICK_EMPTY_PATH       0x00000008

#define W25PI_FSCONFIG_SET_FLAG       0
#define W25PI_FSCONFIG_SET_STRING     1
#define W25PI_FSCONFIG_SET_FD         5
#define W25PI_FSCONFIG_CMD_CREATE     6
#define W25PI_FSCONFIG_CMD_RECONFIGURE 7

#define W25PI_FSMOUNT_CLOEXEC         0x00000001
#define W25PI_AT_FDCWD                (-100)

/* open(2)/fcntl(2) words the shared door does not carry. */
#define W25PI_O_CREAT     00000100
#define W25PI_O_EXCL      00000200
#define W25PI_O_CLOEXEC   02000000
#define W25PI_O_DIRECTORY 00200000
#define W25PI_O_PATH      010000000
#define W25PI_F_GETFD     1
#define W25PI_FD_CLOEXEC  1

/* errno literals the marks may carry verbatim. */
#define W25PI_EPERM        1
#define W25PI_ENOENT       2
#define W25PI_EBADF        9
#define W25PI_EACCES       13
#define W25PI_EFAULT       14
#define W25PI_EBUSY        16
#define W25PI_ENOTDIR      20
#define W25PI_EINVAL       22
#define W25PI_EROFS        30
#define W25PI_ELOOP        40
#define W25PI_ENOSYS       38
#define W25PI_EOPNOTSUPP   95

#define W25PI_CLOCK_MONOTONIC 1
#define W25PI_TMPFS_MAGIC 0x1021994u

/* x86_64 `struct stat` (kernel layout; only the fields the
 * marks print are used -- st_ino @8, st_size @48). */
struct w25pi_stat {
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
 * f_blocks @16 (the corr-w25-mount-api fsid=8B layout). */
struct w25pi_statfs {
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

static long w25pi_fspick(long dfd, const char *path,
                         unsigned long flags)
{
    return w25_sc3(W25PI_SYS_fspick, (unsigned long)dfd,
                   (unsigned long)path, flags);
}

static long w25pi_fsconfig(long fd, unsigned long cmd,
                           const char *key, const void *value,
                           long aux)
{
    return w25_sc5(W25PI_SYS_fsconfig, (unsigned long)fd, cmd,
                   (unsigned long)key, (unsigned long)value,
                   (unsigned long)aux);
}

static long w25pi_fsmount(long fd, unsigned long flags,
                          unsigned long attrs)
{
    return w25_sc3(W25PI_SYS_fsmount, (unsigned long)fd, flags,
                   (unsigned long)attrs);
}

static long w25pi_mkdir(const char *path, unsigned int mode)
{
    return w25_sc2(W25PI_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25pi_symlink(const char *target, const char *path)
{
    return w25_sc2(W25PI_SYS_symlink, (unsigned long)target,
                   (unsigned long)path);
}

static long w25pi_readlink(const char *path, char *buf,
                           unsigned long n)
{
    return w25_sc3(W25PI_SYS_readlink, (unsigned long)path,
                   (unsigned long)buf, n);
}

static long w25pi_umount2(const char *path, long flags)
{
    return w25_sc2(W25PI_SYS_umount2, (unsigned long)path,
                   (unsigned long)flags);
}

static long w25pi_stat(const char *path, struct w25pi_stat *st)
{
    return w25_sc2(W25PI_SYS_newstat, (unsigned long)path,
                   (unsigned long)st);
}

static long w25pi_statfs(const char *path,
                         struct w25pi_statfs *s)
{
    return w25_sc2(W25PI_SYS_statfs, (unsigned long)path,
                   (unsigned long)s);
}

static long w25pi_fcntl(long fd, unsigned long cmd, long arg)
{
    return w25_sc3(W25PI_SYS_fcntl, (unsigned long)fd, cmd,
                   (unsigned long)arg);
}

static long w25pi_chdir(const char *path)
{
    return w25_sc1(W25PI_SYS_chdir, (unsigned long)path);
}

static long w25pi_clock_mono(struct w25_timespec *ts)
{
    return w25_sc2(W25PI_SYS_clock_gettime,
                   W25PI_CLOCK_MONOTONIC, (unsigned long)ts);
}

/* Signed decimal for the errno read-outs: the negative
 * returns ARE the evidence, so they print verbatim. */
static void pi_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_FSPICK_UART_H */
