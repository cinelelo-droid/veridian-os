/* w25-statx-uart.h -- the statx(2) extended file-metadata
 * door over the shared w25-proc-uart.h layer for the
 * w25-statx lane: the five-argument dirfd-scoped metadata
 * read (dirfd + path + AT_* flags + field mask + 256-byte
 * statx buffer) PLUS the fixture calls whose mounts, links
 * and files give the mask and flag semantics something to
 * name (mkdir / symlink / mount tmpfs + ramfs / open /
 * write / unlink / rmdir / umount2 / pipe for the pipefs
 * fd door). Kept lane-local so the pinned sibling headers
 * stay byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mkdir(path, mode)                              nr 83
 *   sys_rmdir(path)                                    nr 84
 *   sys_unlink(path)                                   nr 87
 *   sys_symlink(target, linkpath)                      nr 88
 *   sys_umount2(path, flags)                           nr 166
 *   sys_statx(dirfd, path, flags, mask, buf)           nr 332
 *
 * Verified kernel-side verdicts the legs record verbatim
 * (host-probed on 6.8.0-1061-aws before the guest run;
 * the staged 6.6.14-0-virt guest kernel carries the same
 * statx uapi since 4.11):
 *   statx("/", 0, STATX_ALL) on ext4 AND tmpfs
 *      -> rc 0, mask 0x1fff (BASIC|BTIME|MNT_ID): the
 *      result mask = request INTERSECT capability over
 *      the unconditional floor -- BASIC|MNT_ID ride
 *      every answer, conditional fields (BTIME) only
 *      when asked AND supported
 *   statx("/", 0, STATX_TYPE)            -> mask 0x17ff:
 *      the narrow ask drops the conditional BTIME bit
 *      but cannot drop the unconditional floor
 *   statx on proc / sysfs / ramfs / pipefs
 *      -> mask 0x17ff (BASIC|MNT_ID, NO BTIME) and
 *      stx_btime zeroed: the mask never advertises a
 *      field it did not write (the btime-honesty bound)
 *   statx(dirfd, "f", 0, ALL) == statx(AT_FDCWD, path)
 *      field-for-field on the same object
 *   statx(dirfd, "", AT_EMPTY_PATH, ALL) on a dirfd
 *      -> the directory itself (S_IFDIR)
 *   statx(O_PATH fd, "", AT_EMPTY_PATH, ALL)
 *      -> rc 0: one of the few doors an empty-path fd
 *      still answers
 *   statx(link, AT_SYMLINK_NOFOLLOW) -> S_IFLNK self
 *      metadata; statx(link, 0) -> the followed file
 *   statx(missing)                       -> -ENOENT (2)
 *   statx(dirfd, "", 0)                  -> -ENOENT (the
 *      empty path needs AT_EMPTY_PATH)
 *   statx(closed dirfd, "x")             -> -EBADF (9)
 *   statx(regfile fd, "x")               -> -ENOTDIR (20)
 *   statx(path, invalid flag bit)        -> -EINVAL (22);
 *      AT_STATX_FORCE_SYNC|AT_STATX_DONT_SYNC -> -EINVAL
 *   statx(path, 0, ALL, bad ptr)         -> -EFAULT (14)
 */
#ifndef W25_STATX_UART_H
#define W25_STATX_UART_H

#include "w25-proc-uart.h"

#define W25TX_SYS_mkdir    83
#define W25TX_SYS_rmdir    84
#define W25TX_SYS_unlink   87
#define W25TX_SYS_symlink  88
#define W25TX_SYS_umount2  166
#define W25TX_SYS_statx    332

/* dirfd / AT_* flag constants (uapi linux/fcntl.h +
 * linux/stat.h, verified against the box's 6.8 headers
 * oracle): AT_FDCWD is the signed -100; the path flags
 * sit above the sync-type pair. */
#define W25TX_AT_FDCWD            (-100)
#define W25TX_AT_SYMLINK_NOFOLLOW 0x100
#define W25TX_AT_NO_AUTOMOUNT     0x800
#define W25TX_AT_EMPTY_PATH       0x1000
#define W25TX_AT_STATX_FORCE_SYNC 0x2000
#define W25TX_AT_STATX_DONT_SYNC  0x4000

/* The request/result mask bits (uapi linux/stat.h). The
 * result mask reports what the filesystem actually
 * supports -- a superset-capable fs returns 0x1fff even
 * when only STATX_TYPE was asked; a no-btime fs drops
 * 0x0800 AND zeroes stx_btime. */
#define W25TX_STATX_TYPE        0x0001U
#define W25TX_STATX_MODE        0x0002U
#define W25TX_STATX_NLINK       0x0004U
#define W25TX_STATX_UID         0x0008U
#define W25TX_STATX_GID         0x0010U
#define W25TX_STATX_ATIME       0x0020U
#define W25TX_STATX_MTIME       0x0040U
#define W25TX_STATX_CTIME       0x0080U
#define W25TX_STATX_INO         0x0100U
#define W25TX_STATX_SIZE        0x0200U
#define W25TX_STATX_BLOCKS      0x0400U
#define W25TX_STATX_BASIC_STATS 0x07ffU
#define W25TX_STATX_BTIME       0x0800U
#define W25TX_STATX_ALL         0x0fffU
#define W25TX_STATX_MNT_ID      0x1000U

/* stx_mode's type nibble (uapi linux/stat.h S_IFMT set --
 * the statx buffer carries the same S_IF* words as
 * stat(2)). */
#define W25TX_S_IFMT   0170000
#define W25TX_S_IFIFO  0010000
#define W25TX_S_IFCHR  0020000
#define W25TX_S_IFDIR  0040000
#define W25TX_S_IFREG  0100000
#define W25TX_S_IFLNK  0120000

/* O_DIRECTORY: open must name a directory; O_PATH: the
 * empty fd that still answers statx(..., AT_EMPTY_PATH)
 * (asm-generic fcntl.h octal -- 010000000 = 0x200000, the
 * w25-landlock lane's verified constant). O_CREAT|O_TRUNC
 * ride the scratch file create. */
#define W25TX_O_DIRECTORY 00200000
#define W25TX_O_PATH      010000000
#define W25TX_O_CREAT     0100
#define W25TX_O_TRUNC     01000

#define W25TX_ENOENT  2
#define W25TX_EBADF   9
#define W25TX_EFAULT  14
#define W25TX_ENOTDIR 20
#define W25TX_EINVAL  22

/* x86_64 `struct statx` -- the uapi-exact 256-byte layout
 * (linux/stat.h): mask u32 @0, blksize u32 @4, attributes
 * u64 @8, nlink/uid/gid u32 @16..27, mode u16 @28, spare
 * u16 @30, ino/size/blocks/attributes_mask u64 @32..63,
 * four 16-byte timestamps @64..127, rdev dev pair @128,
 * backing dev pair @136, mnt_id u64 @144, dio aligns @152,
 * __spare3[12] @160..255. */
struct w25tx_statx_ts {
    long tv_sec;
    unsigned int tv_nsec;
    int __reserved;
};

struct w25tx_statx {
    unsigned int stx_mask;
    unsigned int stx_blksize;
    unsigned long stx_attributes;
    unsigned int stx_nlink;
    unsigned int stx_uid;
    unsigned int stx_gid;
    unsigned short stx_mode;
    unsigned short __spare0;
    unsigned long stx_ino;
    unsigned long stx_size;
    unsigned long stx_blocks;
    unsigned long stx_attributes_mask;
    struct w25tx_statx_ts stx_atime;
    struct w25tx_statx_ts stx_btime;
    struct w25tx_statx_ts stx_ctime;
    struct w25tx_statx_ts stx_mtime;
    unsigned int stx_rdev_major;
    unsigned int stx_rdev_minor;
    unsigned int stx_dev_major;
    unsigned int stx_dev_minor;
    unsigned long stx_mnt_id;
    unsigned int stx_dio_mem_align;
    unsigned int stx_dio_offset_align;
    unsigned long __spare3[12];
};

/* statx(dirfd, pathname, flags, mask, statxbuf) -- the
 * extended-metadata door: dirfd-scoped like the *at()
 * family (AT_FDCWD for cwd-absolute paths), AT_* flags
 * steer path resolution (NOFOLLOW keeps the link itself,
 * EMPTY_PATH names the dirfd directly), mask asks for
 * fields -- and the RESULT mask reports what the
 * filesystem actually wrote. */
static long w25tx_statx(int dirfd, const char *path, int flags,
                        unsigned int mask, struct w25tx_statx *b)
{
    return w25_sc5(W25TX_SYS_statx, (unsigned long)dirfd,
                   (unsigned long)path, (unsigned long)flags,
                   (unsigned long)mask, (unsigned long)b);
}

static long w25tx_mkdir(const char *path, int mode)
{
    return w25_sc2(W25TX_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25tx_rmdir(const char *path)
{
    return w25_sc1(W25TX_SYS_rmdir, (unsigned long)path);
}

static long w25tx_unlink(const char *path)
{
    return w25_sc1(W25TX_SYS_unlink, (unsigned long)path);
}

static long w25tx_symlink(const char *target, const char *linkpath)
{
    return w25_sc2(W25TX_SYS_symlink, (unsigned long)target,
                   (unsigned long)linkpath);
}

static long w25tx_umount2(const char *path, int flags)
{
    return w25_sc2(W25TX_SYS_umount2, (unsigned long)path,
                   (unsigned long)flags);
}

/* mount("tmpfs", dst, "tmpfs", flags, data) -- the shared
 * w25_mount hardcodes data=0; the size= option rides the
 * data argument (size=4m -> a bound tmpfs, the same config
 * contract w25-mount-api and w25-statfs rode). */
static long w25tx_mount_tmpfs(const char *dst, const char *data)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)"tmpfs",
                   (unsigned long)dst, (unsigned long)"tmpfs",
                   0, (unsigned long)data);
}

/* mount("ramfs", dst, "ramfs", 0, NULL) -- the cutover
 * door: the same path that answered with the rootfs's
 * capability mask reports RAMFS's narrower mask (BASIC|
 * MNT_ID, never BTIME) once the ramfs instance lands. */
static long w25tx_mount_ramfs(const char *dst)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)"ramfs",
                   (unsigned long)dst, (unsigned long)"ramfs",
                   0, 0);
}

/* Signed decimal for the rc/errno fields (rc=-2 / rc=-9 /
 * rc=-20 / rc=-22 / rc=-14 carry the sign verbatim). */
static void w25tx_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

/* The request/result mask fields print as fixed 4-hex-digit
 * words (1fff / 17ff) so the BASIC|BTIME|MNT_ID bit split
 * reads verbatim. */
static void w25tx_hex4(struct w25_ln *l, unsigned long v)
{
    static const char d[] = "0123456789abcdef";
    char b[5];
    b[0] = d[(v >> 12) & 0xf];
    b[1] = d[(v >> 8) & 0xf];
    b[2] = d[(v >> 4) & 0xf];
    b[3] = d[v & 0xf];
    b[4] = 0;
    w25_ln_str(l, b);
}

/* stx_mode prints as a fixed 6-octal-digit word so the
 * type nibble and perm bits read like stat(2) output
 * (040755 / 100600 / 120777 / 010600 / 020620). */
static void w25tx_oct6(struct w25_ln *l, unsigned long v)
{
    static const char d[] = "01234567";
    char b[7];
    b[0] = d[(v >> 15) & 7];
    b[1] = d[(v >> 12) & 7];
    b[2] = d[(v >> 9) & 7];
    b[3] = d[(v >> 6) & 7];
    b[4] = d[(v >> 3) & 7];
    b[5] = d[v & 7];
    b[6] = 0;
    w25_ln_str(l, b);
}

/* Field-equal comparison for the door-equivalence legs:
 * every named member the kernel wrote (__spare fields
 * excluded -- their bytes are pad). Single-writer persona,
 * no concurrent mutation, so two doors onto the same
 * object compare equal field-for-field. */
static int w25tx_eq(const struct w25tx_statx *a,
                    const struct w25tx_statx *b)
{
    return a->stx_mask == b->stx_mask &&
           a->stx_blksize == b->stx_blksize &&
           a->stx_attributes == b->stx_attributes &&
           a->stx_nlink == b->stx_nlink &&
           a->stx_uid == b->stx_uid &&
           a->stx_gid == b->stx_gid &&
           a->stx_mode == b->stx_mode &&
           a->stx_ino == b->stx_ino &&
           a->stx_size == b->stx_size &&
           a->stx_blocks == b->stx_blocks &&
           a->stx_attributes_mask == b->stx_attributes_mask &&
           a->stx_atime.tv_sec == b->stx_atime.tv_sec &&
           a->stx_atime.tv_nsec == b->stx_atime.tv_nsec &&
           a->stx_btime.tv_sec == b->stx_btime.tv_sec &&
           a->stx_btime.tv_nsec == b->stx_btime.tv_nsec &&
           a->stx_ctime.tv_sec == b->stx_ctime.tv_sec &&
           a->stx_ctime.tv_nsec == b->stx_ctime.tv_nsec &&
           a->stx_mtime.tv_sec == b->stx_mtime.tv_sec &&
           a->stx_mtime.tv_nsec == b->stx_mtime.tv_nsec &&
           a->stx_rdev_major == b->stx_rdev_major &&
           a->stx_rdev_minor == b->stx_rdev_minor &&
           a->stx_dev_major == b->stx_dev_major &&
           a->stx_dev_minor == b->stx_dev_minor &&
           a->stx_mnt_id == b->stx_mnt_id;
}

#endif /* W25_STATX_UART_H */
