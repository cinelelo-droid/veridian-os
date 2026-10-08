/* w25-fchmodat2-uart.h -- the fchmodat2(2) door over the shared
 * w25-proc-uart.h layer: syscall nr 452 (live since 6.6), the
 * FIRST dedicated fchmodat2 surface in the corpus. The door is
 * fchmodat2(dirfd, path, mode, flags) where the ONLY legal flag
 * bits are AT_SYMLINK_NOFOLLOW (0x100) and AT_EMPTY_PATH
 * (0x1000) -- every other bit is -EINVAL before the path walk.
 * Plus the fixture doors the taxonomy needs (openat /
 * newfstatat / mkdir / chdir / symlink / setuid / umask /
 * umount2 / mount-remount), the legacy fchmodat nr 268 for the
 * dishonest-contract contrast leg, and the errno constants the
 * legs assert. Kept lane-local so the pinned sibling headers
 * stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_fstat(fd, st)                                     nr 5
 *   sys_chdir(path)                                       nr 80
 *   sys_mkdir(path, mode)                                 nr 83
 *   sys_symlink(target, linkpath)                         nr 88
 *   sys_umask(mask)                                       nr 95
 *   sys_setuid(uid)                                       nr 105
 *   sys_umount2(path, flags)                              nr 166
 *   sys_openat(dirfd, path, flags, mode)                  nr 257
 *   sys_newfstatat(dirfd, path, st, flags)                nr 262
 *   sys_fchmodat(dirfd, path, mode)         LEGACY        nr 268
 *   sys_fchmodat2(dirfd, path, mode, flags)               nr 452
 *
 * Host-probed verdicts on 6.8.0-1061-aws (kernel/logs/
 * w25-fchmodat2/host-probe.log -- every claim measured, raw
 * negative-rc returns, real-root pid+mount ns envelope; the
 * -Urn userns variant was dropped because its sparse uid_map
 * cannot setuid(65534) and this surface needs the EPERM arm):
 *
 *   fa2(AT_FDCWD, "nf", 0600, 0)        -> -2  ENOENT
 *     (the live-door answer; -38 ENOSYS would arm the fork)
 *   fa2(FDCWD, "d/f", 0640, 0)          -> 0,  mode lands
 *   fa2(dfd, "f", 0620, 0)              -> 0,  dirfd-relative
 *   fa2(filefd, "g", 0600, 0)           -> -20 ENOTDIR
 *   fa2(9999, "f", 0600, 0)             -> -9  EBADF
 *   fa2(9999, "/abs/f", 0660, 0)        -> 0   absolute path
 *     ignores the dirfd entirely
 *   fa2(FDCWD, "d/f", _, 0x100)         -> 0   NOFOLLOW on a
 *     regular file applies the chmod
 *   fa2(FDCWD, "d/f", _, 0x200/0x300/0x400/0xffffffff)
 *                                       -> -22 EINVAL, EVERY
 *     unknown bit is EINVAL-before-walk
 *   fa2(FDCWD, "d/f", _, 0x1000)        -> 0   EMPTY_PATH on a
 *     non-empty path is ignored
 *   fa2(FDCWD, "d/lx", _, 0x100)        -> -95 EOPNOTSUPP
 *     (the link inode is the object NOFOLLOW names)
 *   fa2(FDCWD, "d/lx", 0600, 0)         -> 0,  TARGET chmodded
 *     (link inode stays 0777 under lstat)
 *   fa2(FDCWD, "d/lx", _, 0x1100)       -> -95 (both-flag combo
 *     on a non-empty path still loses)
 *   fa2(FDCWD, "/proc/self/fd/N", _, 0x100) -> -95 procfs magic
 *     link
 *   fa2(FDCWD, "d/l2"(chain), _, 0x100) -> -95 (head link)
 *   fa2(FDCWD, "d/l2", 0620, 0)         -> 0,  target chmodded
 *     through the chain
 *   fa2(FDCWD, "d/dl"(dangling),_,0x100)-> -95 (the link inode
 *     exists even when its target does not)
 *   fa2(FDCWD, "d/dl", _, 0)            -> -2  dangling follow
 *   fa2(FDCWD, "", _, 0)                -> -2  empty path needs
 *     AT_EMPTY_PATH
 *   fa2(filefd, "", 0620, 0x1000)       -> 0,  chmods the fd's
 *     inode (fstat verifies)
 *   fa2(dirfd, "", 0710, 0x1000)        -> 0,  chmods the dir
 *     inode
 *   fa2(FDCWD, "", _, 0x1000)           -> 0,  chmods the
 *     CALLER's CWD inode (owner) -- the box-killer leg, run
 *     inside a sacrificial chdir scratch on host AND guest
 *   same under setuid(65534)            -> -1  EPERM (the
 *     fd-door never path-walks so EACCES cannot intervene)
 *   fa2(FDCWD, ".", 0640, 0)            -> 0,  chmods the cwd
 *     dir via the path door
 *   fa2(FDCWD, "d/f", 06755, 0)         -> 0,  suid|sgid|sticky
 *     land verbatim
 *   fchmodat268(FDCWD, "d/lx", 0620)    -> 0,  target chmodded
 *   fchmodat268(FDCWD, "d/lx", 0600, r10=0x100) -> 0, TARGET
 *     chmodded -- the 3-arg legacy door never reads the flags
 *     register (the dishonest contract nr 452 fixes)
 *   fa2(FDCWD, "ro/f", _, 0)            -> -30 EROFS (tmpfs
 *     remounted MS_RDONLY|MS_REMOUNT)
 *   child setuid(65534) fa2(FDCWD,"f")  -> -1  EPERM
 *
 * Guest kernel (Alpine 6.6.14-0-virt) carries __x64_sys_
 * fchmodat2 in the committed bzImage's kallsyms -- the door is
 * LIVE (nr 452 entered the uapi table in 6.6). The first-door
 * -ENOSYS (-38) fork arms anyway so the wire stays honest on a
 * kernel that never registered it.
 */
#ifndef W25_FCHMODAT2_UART_H
#define W25_FCHMODAT2_UART_H

#include "w25-proc-uart.h"

#define W25F2_SYS_fstat       5
#define W25F2_SYS_chdir       80
#define W25F2_SYS_mkdir       83
#define W25F2_SYS_symlink     88
#define W25F2_SYS_umask       95
#define W25F2_SYS_setuid      105
#define W25F2_SYS_umount2     166
#define W25F2_SYS_openat      257
#define W25F2_SYS_newfstatat  262
#define W25F2_SYS_fchmodat    268 /* legacy 3-arg door */
#define W25F2_SYS_fchmodat2   452 /* the measured door */

/* dirfd / flag constants (uapi linux/fcntl.h). */
#define W25F2_AT_FDCWD            (-100)
#define W25F2_AT_SYMLINK_NOFOLLOW 0x100
#define W25F2_AT_EMPTY_PATH       0x1000

/* openat flag bits not already in the shared header. */
#define W25F2_O_CREAT     0100
#define W25F2_O_DIRECTORY 00200000

/* mount(2) flag bits for the EROFS leg. */
#define W25F2_MS_RDONLY  1
#define W25F2_MS_REMOUNT 32

/* Errno magnitudes the legs assert verbatim. */
#define W25F2_EPERM      1
#define W25F2_ENOENT     2
#define W25F2_EBADF      9
#define W25F2_EACCES     13
#define W25F2_EFAULT     14
#define W25F2_ENOTDIR    20
#define W25F2_EINVAL     22
#define W25F2_EROFS      30
#define W25F2_ENOSYS     38
#define W25F2_EOPNOTSUPP 95

/* x86_64 struct stat byte offsets (the w25vl convention): the
 * 144-byte kernel stat, st_mode a u32 at offset 24. */
#define W25F2_ST_MODE  24
#define W25F2_STAT_LEN 144

struct w25f2_stat {
    unsigned char b[W25F2_STAT_LEN];
};

static unsigned long w25f2_stat_mode(const struct w25f2_stat *s)
{
    unsigned long v = 0;
    int i;
    for (i = 3; i >= 0; i--)
        v = (v << 8) | s->b[W25F2_ST_MODE + i];
    return v & 07777;
}

/* The measured door, 5 args, counted in the persona ledger by
 * the caller (w25f2_fa2 in init.c wraps this). */
static long w25f2_fchmodat2(int dirfd, const char *path,
                            unsigned long mode, unsigned long flags)
{
    return w25_sc5(W25F2_SYS_fchmodat2, (unsigned long)dirfd,
                   (unsigned long)path, mode, flags, 0);
}

/* The legacy 3-arg door (nr 268). w25f2_fchmodat_junk rides
 * w25_sc5 so r10 carries a stuffed AT_SYMLINK_NOFOLLOW the
 * kernel must never read -- the dishonest-contract leg. */
static long w25f2_fchmodat(int dirfd, const char *path,
                           unsigned long mode)
{
    return w25_sc3(W25F2_SYS_fchmodat, (unsigned long)dirfd,
                   (unsigned long)path, mode);
}

static long w25f2_fchmodat_junk(int dirfd, const char *path,
                              unsigned long mode,
                              unsigned long junk_flags)
{
    return w25_sc5(W25F2_SYS_fchmodat, (unsigned long)dirfd,
                   (unsigned long)path, mode, junk_flags, 0);
}

static long w25f2_openat(int dirfd, const char *path,
                         unsigned long flags, unsigned long mode)
{
    return w25_sc4(W25F2_SYS_openat, (unsigned long)dirfd,
                   (unsigned long)path, flags, mode);
}

static long w25f2_fstat(int fd, struct w25f2_stat *st)
{
    return w25_sc2(W25F2_SYS_fstat, (unsigned long)fd,
                   (unsigned long)st);
}

static long w25f2_fstatat(int dirfd, const char *path,
                          struct w25f2_stat *st,
                          unsigned long flags)
{
    return w25_sc4(W25F2_SYS_newfstatat, (unsigned long)dirfd,
                   (unsigned long)path, (unsigned long)st, flags);
}

static long w25f2_mkdir(const char *path, unsigned long mode)
{
    return w25_sc2(W25F2_SYS_mkdir, (unsigned long)path, mode);
}

static long w25f2_chdir(const char *path)
{
    return w25_sc1(W25F2_SYS_chdir, (unsigned long)path);
}

static long w25f2_symlink(const char *target, const char *lp)
{
    return w25_sc2(W25F2_SYS_symlink, (unsigned long)target,
                   (unsigned long)lp);
}

static long w25f2_umask(unsigned long mask)
{
    return w25_sc1(W25F2_SYS_umask, mask);
}

static long w25f2_setuid(unsigned long uid)
{
    return w25_sc1(W25F2_SYS_setuid, uid);
}

/* mount(2) with a data pointer -- the shared w25_mount pins
 * data=0 which is fine for tmpfs but the remount form keeps a
 * name here for legibility at the call site. */
static long w25f2_mount(const char *src, const char *dst,
                        const char *fstype, unsigned long flags,
                        const char *data)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)src,
                   (unsigned long)dst, (unsigned long)fstype,
                   flags, (unsigned long)data);
}

/* Signed decimal for the rc fields (rc=-2 / rc=-95 / rc=-22
 * carry the sign verbatim). */
static void w25f2_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* 6-octal-digit mode field so the type nibble and perm bits
 * read like stat(2) output (100640 / 040700 / 120777). The
 * input carries the file-type bits; the field prints all six
 * digits verbatim. */
static void w25f2_oct6(struct w25_ln *l, unsigned long v)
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

#endif /* W25_FCHMODAT2_UART_H */
