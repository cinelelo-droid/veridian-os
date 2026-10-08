/* w25-mount-setattr-uart.h -- the lane-local door header for
 * the w25-mount-setattr persona: the first dedicated
 * mount_setattr(2) surface (x86_64 nr 442, live since linux
 * 5.12) exercised end to end in the guest. Rides the shared
 * w25-proc-uart.h door (COM1 emit + base lifecycle set); this
 * header carries only what the lane adds: the mount_setattr
 * door + the new-mount-API doors that mint the mounts it
 * mutates (fsopen/fsconfig/fsmount/move_mount/open_tree --
 * the w25-mount-api chain), unshare for the private
 * mountns + the child userns, mkdir/statfs/newstat/symlink/
 * unlink for the fixture, fork/wait4/setuid/pipe for the
 * privilege + userns children, and the flag/attr constants
 * the marks print verbatim.
 *
 * Syscall numbers re-checked against the x86_64 uapi
 * (asm/unistd_64.h): newstat 4, pipe 22, fork 57, exit 60,
 * wait4 61, kill 62, mkdir 83, unlink 87, symlink 88,
 * setuid 105, statfs 137, mount 165, umount2 166,
 * clock_gettime 228, unshare 272, open_tree 428,
 * move_mount 429, fsopen 430, fsconfig 431, fsmount 432,
 * mount_setattr 442.
 * Flag words re-checked against include/uapi/linux/mount.h
 * + fcntl.h: struct mount_attr {attr_set, attr_clr,
 * propagation, userns_fd} = 32B (MOUNT_ATTR_SIZE_VER0);
 * MOUNT_ATTR_RDONLY 0x1, NOSUID 0x2, NODEV 0x4, NOEXEC 0x8,
 * _ATIME mask 0x70 (RELATIME 0x0 NOATIME 0x10 STRICTATIME
 * 0x20), NODIRATIME 0x80, IDMAP 0x100000, NOSYMFOLLOW
 * 0x200000; AT_SYMLINK_NOFOLLOW 0x100, AT_NO_AUTOMOUNT 0x800,
 * AT_EMPTY_PATH 0x1000, AT_RECURSIVE 0x8000; propagation
 * enum MS_UNBINDABLE 0x20000, MS_PRIVATE 0x40000, MS_SLAVE
 * 0x80000, MS_SHARED 0x100000 (MS_BIND 0x1000 and
 * MS_REMOUNT 0x20 are NOT in the mask). */
#ifndef W25_MOUNT_SETATTR_UART_H
#define W25_MOUNT_SETATTR_UART_H

#include "w25-proc-uart.h"

#define W25SA_SYS_newstat       4
#define W25SA_SYS_exit          60
#define W25SA_SYS_kill          62
#define W25SA_SYS_mkdir         83
#define W25SA_SYS_unlink        87
#define W25SA_SYS_symlink       88
#define W25SA_SYS_setuid        105
#define W25SA_SYS_statfs        137
#define W25SA_SYS_umount2       166
#define W25SA_SYS_clock_gettime 228
#define W25SA_SYS_unshare       272
#define W25SA_SYS_open_tree     428
#define W25SA_SYS_move_mount    429
#define W25SA_SYS_fsopen        430
#define W25SA_SYS_fsconfig      431
#define W25SA_SYS_fsmount       432
#define W25SA_SYS_mount_setattr 442

#define W25SA_CLONE_NEWNS       0x00020000
#define W25SA_CLONE_NEWUSER     0x10000000

/* linux/mount.h flag + attr words (verbatim uapi). */
#define W25SA_FSOPEN_CLOEXEC            0x00000001
#define W25SA_FSCONFIG_SET_STRING       1
#define W25SA_FSCONFIG_CMD_CREATE       6
#define W25SA_FSMOUNT_CLOEXEC           0x00000001
#define W25SA_MOVE_MOUNT_F_EMPTY_PATH   0x00000004
#define W25SA_OPEN_TREE_CLONE           1
#define W25SA_OPEN_TREE_CLOEXEC         002000000 /* O_CLOEXEC */
#define W25SA_AT_FDCWD                  (-100)

#define W25SA_AT_SYMLINK_NOFOLLOW 0x00000100
#define W25SA_AT_NO_AUTOMOUNT     0x00000800
#define W25SA_AT_EMPTY_PATH       0x00001000
#define W25SA_AT_RECURSIVE        0x00008000

#define W25SA_ATTR_RDONLY      0x00000001
#define W25SA_ATTR_NOSUID      0x00000002
#define W25SA_ATTR_NODEV       0x00000004
#define W25SA_ATTR_NOEXEC      0x00000008
#define W25SA_ATTR__ATIME      0x00000070
#define W25SA_ATTR_RELATIME    0x00000000
#define W25SA_ATTR_NOATIME     0x00000010
#define W25SA_ATTR_STRICTATIME 0x00000020
#define W25SA_ATTR_NODIRATIME  0x00000080
#define W25SA_ATTR_IDMAP       0x00100000
#define W25SA_ATTR_NOSYMFOLLOW 0x00200000

#define W25SA_MS_NOSYMFOLLOW 256
#define W25SA_MS_RDONLY     1
#define W25SA_MS_BIND       0x00001000
#define W25SA_MS_REMOUNT    0x00000020
#define W25SA_MS_UNBINDABLE 0x00020000
#define W25SA_MS_PRIVATE    0x00040000
#define W25SA_MS_SLAVE      0x00080000
#define W25SA_MS_SHARED     0x00100000
#define W25SA_MS_REC        0x00004000

/* open(2) flags the shared door does not carry. */
#define W25SA_O_CREAT     00000100
#define W25SA_O_EXCL      00000200
#define W25SA_O_DIRECTORY 00200000

/* errno literals the marks may carry verbatim. */
#define W25SA_EPERM    1
#define W25SA_ENOENT   2
#define W25SA_E2BIG    7
#define W25SA_EBADF    9
#define W25SA_EFAULT   14
#define W25SA_EBUSY    16
#define W25SA_ENODEV   19
#define W25SA_EINVAL   22
#define W25SA_EROFS    30
#define W25SA_ENOSYS   38

#define W25SA_CLOCK_MONOTONIC 1

#define W25SA_TMPFS_MAGIC 0x1021994u

/* struct mount_attr -- the uapi payload verbatim (4 x u64,
 * MOUNT_ATTR_SIZE_VER0 = 32). */
struct w25sb_attr {
    unsigned long long attr_set;
    unsigned long long attr_clr;
    unsigned long long propagation;
    unsigned long long userns_fd;
};

/* x86_64 `struct stat` (kernel layout; only the fields the
 * marks print are used -- st_size @48, st_ino @8). */
struct w25sb_stat {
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
 * (int val[2], 8 B), f_flags @80, sizeof 120. */
struct w25sb_statfs {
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

/* ST_* flag bits statfs f_flags reports (the mount-setattr
 * transitions read back here): RDONLY 1, NOSUID 2, NODEV 4,
 * NOEXEC 8, NOATIME 1024, NODIRATIME 2048, RELATIME 4096. */
#define W25SA_ST_RDONLY    1
#define W25SA_ST_NOSUID    2
#define W25SA_ST_NODEV     4
#define W25SA_ST_NOEXEC    8
#define W25SA_ST_NOATIME   1024
#define W25SA_ST_NODIRATIME 2048
#define W25SA_ST_RELATIME  4096

static long w25sb_mkdir(const char *path, unsigned int mode)
{
    return w25_sc2(W25SA_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}


static long w25sb_symlink(const char *target, const char *link)
{
    return w25_sc2(W25SA_SYS_symlink, (unsigned long)target,
                   (unsigned long)link);
}

static long w25sb_umount2(const char *path, long flags)
{
    return w25_sc2(W25SA_SYS_umount2, (unsigned long)path,
                   (unsigned long)flags);
}

static long w25sb_stat(const char *path, struct w25sb_stat *st)
{
    return w25_sc2(W25SA_SYS_newstat, (unsigned long)path,
                   (unsigned long)st);
}

static long w25sb_statfs(const char *path, struct w25sb_statfs *s)
{
    return w25_sc2(W25SA_SYS_statfs, (unsigned long)path,
                   (unsigned long)s);
}

static long w25sb_fsopen(const char *name, unsigned int flags)
{
    return w25_sc2(W25SA_SYS_fsopen, (unsigned long)name,
                   (unsigned long)flags);
}

static long w25sb_fsconfig(long fd, unsigned int cmd,
                           const char *key, const void *value,
                           int aux)
{
    return w25_sc5(W25SA_SYS_fsconfig, (unsigned long)fd,
                   (unsigned long)cmd, (unsigned long)key,
                   (unsigned long)value, (unsigned long)aux);
}

static long w25sb_fsmount(long fd, unsigned int flags,
                          unsigned int mount_attrs)
{
    return w25_sc3(W25SA_SYS_fsmount, (unsigned long)fd,
                   (unsigned long)flags,
                   (unsigned long)mount_attrs);
}

static long w25sb_move_mount(long from_dfd, const char *from_path,
                             long to_dfd, const char *to_path,
                             unsigned int flags)
{
    return w25_sc5(W25SA_SYS_move_mount, (unsigned long)from_dfd,
                   (unsigned long)from_path, (unsigned long)to_dfd,
                   (unsigned long)to_path, (unsigned long)flags);
}

static long w25sb_open_tree(long dfd, const char *path,
                            unsigned int flags)
{
    return w25_sc3(W25SA_SYS_open_tree, (unsigned long)dfd,
                   (unsigned long)path, (unsigned long)flags);
}

static long w25sb_unshare(unsigned long flags)
{
    return w25_sc1(W25SA_SYS_unshare, flags);
}

static long w25sb_setuid(long uid)
{
    return w25_sc1(W25SA_SYS_setuid, (unsigned long)uid);
}

static long w25sb_exit(int code)
{
    w25_sc1(W25SA_SYS_exit, (unsigned long)code);
    __builtin_unreachable();
}


/* The measured door itself: mount_setattr(dfd, path, flags,
 * struct mount_attr *, size). */
static long w25sb_setattr(long dfd, const char *path,
                          unsigned long flags,
                          const struct w25sb_attr *attr,
                          unsigned long size)
{
    return w25_sc5(W25SA_SYS_mount_setattr, (unsigned long)dfd,
                   (unsigned long)path, (unsigned long)flags,
                   (unsigned long)attr, (unsigned long)size);
}

/* Signed decimal for the errno read-outs: the negative
 * returns ARE the evidence, so they print verbatim. */
static void w25sb_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_MOUNT_SETATTR_UART_H */
