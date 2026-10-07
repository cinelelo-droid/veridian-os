/* w25-handle-at-uart.h -- the name_to_handle_at(2) /
 * open_by_handle_at(2) door header for the w25-handle-at
 * persona, over the shared w25-proc-uart.h primitives. The
 * persona needs: syscall numbers for
 *
 *   sys_fstat(fd, stat)                                  nr 5
 *   sys_mkdir(path, mode)                                nr 83
 *   sys_rmdir(path)                                      nr 84
 *   sys_symlink(old, new)                                nr 88
 *   sys_unlink(path)                                     nr 87
 *   sys_setuid(uid)                                      nr 105
 *   sys_umount2(tgt, flags)                              nr 166
 *   sys_name_to_handle_at(dfd, path, fh, mnt*, flag)     nr 303
 *   sys_open_by_handle_at(mfd, fh, flags)                nr 304
 *
 * the AT_ + O_ flag constants the doors ride (AT_FDCWD,
 * AT_SYMLINK_FOLLOW, AT_EMPTY_PATH, AT_HANDLE_FID,
 * O_CREAT, O_DIRECTORY, O_PATH), and the errno literals
 * the refusal taxonomy asserts (EPERM 1 / ENOENT 2 /
 * EBADF 9 / EFAULT 14 / ENOTDIR 20 / EINVAL 22 /
 * EOVERFLOW 75 / EOPNOTSUPP 95 / ESTALE 116).
 *
 * name_to_handle_at is a five-argument door: dirfd + path
 * + file_handle* + mount_id* + flags all ride registers --
 * the shared w25_sc5 already carries five. open_by_handle_at
 * is a three-argument door: mount_fd + file_handle* + flags.
 * No r10/r8/r9 register trio is needed, so this header
 * carries no sc6.
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark is
 * `w25ha <stage> <fields> ok=N`; the persona emits each mark
 * AFTER the stage's own rc/verdict check, so no `w25ha fail`
 * mark can alias a counted stage. The `w25xz` hush prefix is
 * a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_HANDLE_AT_UART_H
#define W25_HANDLE_AT_UART_H

#include "w25-proc-uart.h"

#define W25HA_SYS_fstat             5
#define W25HA_SYS_mkdir             83
#define W25HA_SYS_rmdir             84
#define W25HA_SYS_unlink            87
#define W25HA_SYS_symlink           88
#define W25HA_SYS_setuid            105
#define W25HA_SYS_umount2           166
#define W25HA_SYS_name_to_handle_at 303
#define W25HA_SYS_open_by_handle_at 304

/* O_RDONLY/O_WRONLY/O_RDWR ride the shared header; the lane
 * supplies only the open/at-flag bits it does not carry. */
#define W25HA_O_CREAT      00000100
#define W25HA_O_DIRECTORY  00200000
#define W25HA_O_PATH       010000000

#define W25HA_AT_FDCWD          (-100)
#define W25HA_AT_SYMLINK_FOLLOW 0x400
#define W25HA_AT_EMPTY_PATH     0x1000
#define W25HA_AT_HANDLE_FID     0x200

#define W25HA_EPERM       1
#define W25HA_ENOENT      2
#define W25HA_EBADF       9
#define W25HA_EFAULT      14
#define W25HA_ENOTDIR     20
#define W25HA_EINVAL      22
#define W25HA_EOVERFLOW   75
#define W25HA_EOPNOTSUPP  95
#define W25HA_ESTALE      116

/* struct file_handle, capacity 128 -- MAX_HANDLE_SZ. The
 * kernel writes handle_bytes (the needed size on -EOVERFLOW)
 * and handle_type, then copies f_handle bytes. */
#define W25HA_MAX_HANDLE_SZ 128
struct w25ha_fh {
    unsigned int handle_bytes;
    int handle_type;
    unsigned char f_handle[W25HA_MAX_HANDLE_SZ];
};

/* Kernel struct stat, the head fields only -- st_dev at
 * offset 0 and st_ino at offset 8 are the two slots the
 * same-inode verdicts read. */
struct w25ha_kstat {
    unsigned long d[27];
};

static long w25ha_fstat(int fd, struct w25ha_kstat *st)
{
    return w25_sc2(W25HA_SYS_fstat, (unsigned long)fd,
                   (unsigned long)st);
}

static long w25ha_mkdir(const char *path, int mode)
{
    return w25_sc2(W25HA_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25ha_rmdir(const char *path)
{
    return w25_sc1(W25HA_SYS_rmdir, (unsigned long)path);
}

static long w25ha_unlink(const char *path)
{
    return w25_sc1(W25HA_SYS_unlink, (unsigned long)path);
}

static long w25ha_symlink(const char *old, const char *newp)
{
    return w25_sc2(W25HA_SYS_symlink, (unsigned long)old,
                   (unsigned long)newp);
}

static long w25ha_setuid(int uid)
{
    return w25_sc1(W25HA_SYS_setuid, (unsigned long)uid);
}

static long w25ha_umount2(const char *tgt, int flags)
{
    return w25_sc2(W25HA_SYS_umount2, (unsigned long)tgt,
                   (unsigned long)flags);
}

static long w25ha_n2h(int dfd, const char *path,
                      struct w25ha_fh *fh, int *mnt, int flag)
{
    return w25_sc5(W25HA_SYS_name_to_handle_at,
                   (unsigned long)dfd, (unsigned long)path,
                   (unsigned long)fh, (unsigned long)mnt,
                   (unsigned long)flag);
}

static long w25ha_obh(int mfd, struct w25ha_fh *fh, int flags)
{
    return w25_sc3(W25HA_SYS_open_by_handle_at,
                   (unsigned long)mfd, (unsigned long)fh,
                   (unsigned long)flags);
}

/* w25_mount's data arg rides the fifth mount arg; the lane
 * names the fstype explicitly so tmpfs and ramfs share the
 * one door. */
static long w25ha_mount_fs(const char *fst, const char *dst,
                           const char *data)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)fst,
                   (unsigned long)dst, (unsigned long)fst,
                   0, (unsigned long)data);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EBADF prints "-9"); the shared w25_ln_u32 is
 * unsigned-only. */
static void w25ha_i64(struct w25_ln *l, long v)
{
    char b[24];
    int i = 0, neg = 0;
    unsigned long u;
    if (v < 0) {
        neg = 1;
        u = (unsigned long)(-(v + 1)) + 1;
    } else {
        u = (unsigned long)v;
    }
    do {
        b[i++] = (char)('0' + (u % 10));
        u /= 10;
    } while (u);
    if (neg)
        w25_ln_str(l, "-");
    while (i) {
        char c[2] = { b[--i], 0 };
        w25_ln_str(l, c);
    }
}

/* Compare n bytes; 1 on equal. Handle-identical verdicts bind
 * the returned f_handle bytes verbatim rather than trusting
 * rc alone. */
static int w25ha_eq(const unsigned char *a, const unsigned char *b,
                    unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

/* First 8 f_handle bytes as a little-endian u64 -- the wire
 * hex field that pins the minted handle's inode word. */
static unsigned long w25ha_h8(const struct w25ha_fh *fh)
{
    unsigned long v = 0;
    int i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | fh->f_handle[i];
    return v;
}

#endif /* W25_HANDLE_AT_UART_H */
