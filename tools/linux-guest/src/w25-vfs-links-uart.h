/* w25-vfs-links-uart.h -- the link(2)/symlink(2)/readlink(2)/
 * rename(2)/unlink(2) door over the shared w25-proc-uart.h layer:
 * the namei link-graph syscalls this lane's persona drives, the
 * stat/lstat pair the follow-vs-nofollow distinguish leg rides,
 * getdents64 for the dirent-cleared proof, umount2 for the
 * teardown, and the signed-decimal printer the verbatim negative
 * rc fields (-EEXIST/-EXDEV/-ENOENT) emit through. Kept
 * lane-local so the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_newstat(path, statbuf)                     nr 4
 *   sys_newlstat(path, statbuf)                    nr 6
 *   sys_pread64(fd, buf, count, pos)               nr 17
 *   sys_rename(old, new)                           nr 82
 *   sys_link(old, new)                             nr 86
 *   sys_unlink(path)                               nr 87
 *   sys_symlink(target, linkpath)                  nr 88
 *   sys_readlink(path, buf, bufsiz)                nr 89
 *   sys_umount2(target, flags)                     nr 166
 *   sys_getdents64(fd, dirent, count)              nr 217
 *
 * The link-graph contract the legs record verbatim (Linux
 * fs/namei.c + the ext2/ext4 inode ops):
 *   link(old, new)        -> rc 0; old and new now name the SAME
 *         inode (equal st_ino) and st_nlink grows 1 -> 2. A
 *         second link() onto a name that already exists answers
 *         -EEXIST (-17).
 *   symlink(target, lp)   -> rc 0; lp is a NEW inode of mode
 *         S_IFLNK whose body is the target bytes. stat(lp)
 *         FOLLOWS the link (target's st_ino); lstat(lp) reports
 *         the link inode itself.
 *   readlink(lp, buf, n)  -> byte count of the verbatim target,
 *         NOT NUL-terminated.
 *   rename(old, new)      -> rc 0; the inode keeps its identity
 *         (st_ino unchanged) under the new name; the old name
 *         answers -ENOENT. Across filesystems -> -EXDEV (-18).
 *   unlink(path)          -> rc 0; the dirent is removed
 *         (getdents64 no longer lists it) and st_nlink decays.
 *   open of a removed/never-created name -> -ENOENT (-2).
 *
 * struct stat on x86_64 (arch/x86/include/uapi/asm/stat.h): the
 * 144-byte flat record -- st_ino lives at byte 8, st_nlink at
 * byte 16, st_mode at byte 24, st_size at byte 48. The persona
 * reads the fields by offset so no libc header is needed.
 * linux_dirent64 (include/uapi/linux/dirent.h): d_ino u64 @0,
 * d_off s64 @8, d_reclen u16 @16, d_type u8 @18, d_name[] @19
 * NUL-terminated inside the record.
 */
#ifndef W25_VFS_LINKS_UART_H
#define W25_VFS_LINKS_UART_H

#include "w25-proc-uart.h"

#define W25VL_SYS_stat       4
#define W25VL_SYS_lstat      6
#define W25VL_SYS_pread64    17
#define W25VL_SYS_rename     82
#define W25VL_SYS_link       86
#define W25VL_SYS_unlink     87
#define W25VL_SYS_symlink    88
#define W25VL_SYS_readlink   89
#define W25VL_SYS_umount2    166
#define W25VL_SYS_getdents64 217

/* asm-generic open flags the shared door does not carry. */
#define W25VL_O_CREAT    00000100
#define W25VL_O_TRUNC    00001000
#define W25VL_O_NOFOLLOW 00400000

/* stat mode bits (S_IFMT mask + the two flavors this lane
 * distinguishes: the regular file and the symlink object). */
#define W25VL_S_IFMT  0170000
#define W25VL_S_IFREG 0100000
#define W25VL_S_IFLNK 0120000

/* struct stat byte offsets on x86_64 (see the header block). */
#define W25VL_ST_INO    8
#define W25VL_ST_NLINK  16
#define W25VL_ST_MODE   24
#define W25VL_ST_SIZE   48
#define W25VL_STAT_LEN  144

/* linux_dirent64 field offsets. */
#define W25VL_D_RECLEN 16
#define W25VL_D_NAME   19

/* Verified errno magnitudes the negative legs assert. */
#define W25VL_ENOENT 2
#define W25VL_EEXIST 17
#define W25VL_EXDEV  18

struct w25vl_stat {
    unsigned char b[W25VL_STAT_LEN];
};

static unsigned long w25vl_stat_u64(const struct w25vl_stat *s,
                                    unsigned long off)
{
    unsigned long v = 0;
    int i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | s->b[off + i];
    return v;
}

static unsigned long w25vl_stat_u32(const struct w25vl_stat *s,
                                    unsigned long off)
{
    unsigned long v = 0;
    int i;
    for (i = 3; i >= 0; i--)
        v = (v << 8) | s->b[off + i];
    return v;
}

static long w25vl_stat(const char *path, struct w25vl_stat *st)
{
    return w25_sc2(W25VL_SYS_stat, (unsigned long)path,
                   (unsigned long)st);
}

static long w25vl_lstat(const char *path, struct w25vl_stat *st)
{
    return w25_sc2(W25VL_SYS_lstat, (unsigned long)path,
                   (unsigned long)st);
}

static long w25vl_pread64(int fd, void *buf, unsigned long n,
                          unsigned long off)
{
    return w25_sc4(W25VL_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, n, off);
}

static long w25vl_rename(const char *old, const char *newp)
{
    return w25_sc2(W25VL_SYS_rename, (unsigned long)old,
                   (unsigned long)newp);
}

static long w25vl_link(const char *old, const char *newp)
{
    return w25_sc2(W25VL_SYS_link, (unsigned long)old,
                   (unsigned long)newp);
}

static long w25vl_unlink(const char *path)
{
    return w25_sc1(W25VL_SYS_unlink, (unsigned long)path);
}

static long w25vl_symlink(const char *target, const char *lp)
{
    return w25_sc2(W25VL_SYS_symlink, (unsigned long)target,
                   (unsigned long)lp);
}

static long w25vl_readlink(const char *path, char *buf,
                           unsigned long n)
{
    return w25_sc3(W25VL_SYS_readlink, (unsigned long)path,
                   (unsigned long)buf, n);
}

static long w25vl_umount2(const char *target, unsigned long flags)
{
    return w25_sc2(W25VL_SYS_umount2, (unsigned long)target,
                   flags);
}

static long w25vl_getdents64(int fd, void *buf, unsigned long n)
{
    return w25_sc3(W25VL_SYS_getdents64, (unsigned long)fd,
                   (unsigned long)buf, n);
}

/* Signed-decimal field printer -- the rc fields carry verbatim
 * negatives (rc=-17 on the EEXIST door, rc=-18 on EXDEV, rc=-2
 * on ENOENT). Same shape as the sibling lanes' i64 printers,
 * kept lane-local so each lane's machinery pins stay
 * independent. */
static void w25vl_ln_i64(struct w25_ln *l, long v)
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

#endif /* W25_VFS_LINKS_UART_H */
