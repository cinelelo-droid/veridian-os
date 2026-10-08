/* w25-faccessat2-uart.h -- the faccessat2(2) door over the shared
 * w25-proc-uart.h layer: syscall nr 439 (live since 5.8), the FIRST
 * dedicated faccessat2 surface in the corpus. The door is
 * faccessat2(dirfd, path, mode, flags) where the ONLY legal flag
 * bits are AT_EACCESS (0x200), AT_SYMLINK_NOFOLLOW (0x100) and
 * AT_EMPTY_PATH (0x1000) -- every other bit is -EINVAL before the
 * path walk, and mode must be a subset of R_OK|W_OK|X_OK|F_OK (<=7,
 * anything bigger is -EINVAL). Legacy faccessat(2) (nr 269) is the
 * 3-arg door that cannot express any of this (glibc's own flags go
 * through an emulation dance or get silently dropped); nr 439 is
 * the first syscall-level door where AT_EACCESS / NOFOLLOW /
 * EMPTY_PATH are honest kernel contracts. The measured surface is
 * the flag-faithfulness taxonomy: effective-vs-real uid/gid access
 * checks, symlink-nofollow semantics, and the empty-path fd door.
 *
 * Plus the fixture doors the taxonomy needs (openat incl. O_PATH /
 * mkdir / chdir / symlink / chown / setresuid / setresgid /
 * setgroups / getresuid / getresgid / umask / pipe / mount
 * noexec+remount), the legacy doors nr 269 faccessat + nr 21
 * access for the dishonest-contract contrast legs, and the errno
 * constants the legs assert. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_access(path, mode)                                nr 21
 *   sys_setgroups(n, list)                                nr 116
 *   sys_setresuid(ruid, euid, suid)                       nr 117
 *   sys_getresuid(ruid*, euid*, suid*)                    nr 118
 *   sys_setresgid(rgid, egid, sgid)                       nr 119
 *   sys_getresgid(rgid*, egid*, sgid*)                    nr 120
 *   sys_chown(path, uid, gid)                             nr 92
 *   sys_chdir(path)                                       nr 80
 *   sys_mkdir(path, mode)                                 nr 83
 *   sys_symlink(target, linkpath)                         nr 88
 *   sys_umask(mask)                                       nr 95
 *   sys_umount2(path, flags)                              nr 166
 *   sys_openat(dirfd, path, flags, mode)                  nr 257
 *   sys_faccessat(dirfd, path, mode)        LEGACY        nr 269
 *   sys_faccessat2(dirfd, path, mode, flags)              nr 439
 *
 * Host-probed verdicts on 6.8.0-1061-aws (kernel/logs/
 * w25-faccessat2/host-probe.log -- every claim measured,
 * raw-negative-rc returns; real-root pid+mount ns envelope --
 * the -Urn userns variant's sparse "0 0 1" uid_map EINVALs
 * every setresuid to an unmapped uid, so the AT_EACCESS
 * children need the real-root envelope; measured, not assumed):
 *
 *   fa2(AT_FDCWD, "nf", R_OK, 0)        -> -2  ENOENT
 *     (the live-door answer; -38 ENOSYS would arm the fork)
 *   root on g(0600 root):               F_OK=0 R_OK=0 W_OK=0
 *     X_OK=-13 (a regular file needs an x bit even for root)
 *   fa2(dfd, "f", R_OK, 0)              -> 0   dirfd-relative
 *   fa2(ofd_f, "g", R_OK, 0)            -> -20 ENOTDIR (file fd
 *     + relative path)
 *   fa2(9999, "f", R_OK, 0)             -> -9  EBADF
 *   fa2(9999, "/abs/d/f", R_OK, 0)      -> 0   absolute path
 *     ignores the dirfd entirely
 *   flag battery: 0x200 EACCESS -> 0 (legal), 0x100 NOFOLLOW on
 *     a regfile -> 0 (legal), 0x800 AT_NO_AUTOMOUNT -> -22,
 *     0x4 / 0x4000 / 0xffffffff -> -22 EINVAL every unknown bit,
 *     0x1300 (EACCESS|NOFOLLOW|EMPTY all-legal combo) -> 0
 *   mode battery: mode=8 -> -22, mode=0xffff -> -22 (mode must
 *     be <=7); mode=7 (RWX) on a 0644 file -> -13
 *   link taxonomy (dl->"gone" dangling, lx->f, l2->l1->f chain):
 *     fa2("dl", R_OK, 0)      -> -2   dangling follow -> ENOENT
 *     fa2("dl", R/W/X/F,0x100)-> 0    NOFOLLOW checks the LINK
 *       inode (symlinks are 0777) -- exists even when its
 *       target does not
 *     fa2("lx", R_OK, 0x100)  -> 0    valid link nofollow
 *     fa2("l2", R_OK, 0x100)  -> 0    chain HEAD link
 *     fa2("l2", R_OK, 0)      -> 0    chain follow -> target
 *     fa2("/proc/self/fd/1", R_OK, 0x100/0) -> 0/0 procfs magic
 *   empty-path legs:
 *     fa2(FDCWD, "", R_OK, 0)         -> -2   "" needs EMPTY
 *     fa2(ofd_f, "", R_OK, 0x1000)    -> 0    O_PATH fd inode
 *     fa2(ofd_f, "", X_OK, 0x1000)    -> -13  (0644: x misses)
 *     fa2(ofd_g, "", R_OK, 0x1000)    -> 0    O_PATH on 0600
 *     fa2(ofd_d, "", R/W_OK, 0x1000)  -> 0/0  dirfd inode
 *     fa2(FDCWD, "", R_OK, 0x1000)    -> 0    CALLER's CWD
 *       inode (boxed in a forked child parked in scratch)
 *     fa2(ofd_f, "f", R_OK, 0x1000)   -> -20  ENOTDIR -- EMPTY
 *       only unlocks ""; a relative path on a file fd still
 *       refuses
 *     fa2(FDCWD, "dl", R_OK, 0x1100)  -> 0    NOFOLLOW|EMPTY on
 *       a non-empty path: EMPTY ignored, NOFOLLOW holds
 *   AT_EACCESS contrast (children, supp groups cleared first --
 *     access uses real uid+gid+group_info; eaccess uses
 *     effective uid+gid+group_info):
 *     A: ruid=0 euid=65534 egid=65534 ->
 *        g R_OK real 0 / eacc -13, W_OK 0 / -13;
 *        z(0660 uid65534) W eacc 0 (owner), X eacc -13;
 *        h(0060 grp65534) W eacc 0 (member);
 *        k(0060 root grp) R eacc -13 (not member) / real 0
 *        => 0,-13,0,-13,0,-13,0,-13,0
 *     B: ruid=65534 euid=0 -> g R real -13 / eacc 0,
 *        W -13 / 0, X eacc -13, F real 0
 *        => -13,0,-13,0,-13,0
 *     C: nobody 65534:65534 -> g R -13, f R 0 / W -13,
 *        z RW 0 (owner), h W 0 (group) => -13,0,-13,0,0
 *     E: nobody on lx2->g(0600): follow -13 vs nofollow 0
 *        (link inode 0777), W nofollow 0, dl F nofollow 0
 *        => -13,0,0,0
 *   traversal: nobody on d2(0700 root)/f -> -13 EACCES;
 *     root -> 0
 *   edges: NULL path -> -14 EFAULT; closed fd +""+EMPTY -> -9
 *   noexec mount: 0755 file on MS_NOEXEC tmpfs -> X_OK -13
 *     while R_OK/F_OK stay 0
 *   EROFS: tmpfs remounted MS_RDONLY|MS_REMOUNT -> W_OK -30,
 *     R_OK stays 0 (access DOES see the ro mount for W_OK)
 *   legacy contrast (the contract nr 439 fixes):
 *     faccessat269(FDCWD,"dl",R_OK)          -> -2
 *     faccessat269(FDCWD,"dl",R_OK,r10=0x100)-> -2 (the stuffed
 *       NOFOLLOW is silently dropped -- honest 0x100 gives 0)
 *     faccessat269(FDCWD,"lx",W_OK)          -> 0 (follow)
 *     access21("dl", R_OK)                   -> -2 (same door)
 *
 * Guest kernel (Alpine 6.6.14-0-virt) carries __x64_sys_
 * faccessat2 + __x64_sys_faccessat + __x64_sys_access in the
 * committed bzImage's kallsyms -- the door is LIVE (nr 439
 * entered the uapi table in 5.8). The first-door -ENOSYS (-38)
 * fork arms anyway so the wire stays honest on a kernel that
 * never registered it.
 */
#ifndef W25_FACCESSAT2_UART_H
#define W25_FACCESSAT2_UART_H

#include "w25-proc-uart.h"

#define W25FT_SYS_access      21
#define W25FT_SYS_chdir       80
#define W25FT_SYS_mkdir       83
#define W25FT_SYS_symlink     88
#define W25FT_SYS_chown       92
#define W25FT_SYS_umask       95
#define W25FT_SYS_setgroups   116
#define W25FT_SYS_setresuid   117
#define W25FT_SYS_getresuid   118
#define W25FT_SYS_setresgid   119
#define W25FT_SYS_getresgid   120
#define W25FT_SYS_umount2     166
#define W25FT_SYS_openat      257
#define W25FT_SYS_faccessat   269 /* legacy 3-arg door */
#define W25FT_SYS_faccessat2  439 /* the measured door */

/* dirfd / flag constants (uapi linux/fcntl.h). */
#define W25FT_AT_FDCWD            (-100)
#define W25FT_AT_SYMLINK_NOFOLLOW 0x100
#define W25FT_AT_EACCESS          0x200
#define W25FT_AT_NO_AUTOMOUNT     0x800
#define W25FT_AT_EMPTY_PATH       0x1000

/* access(2) mode bits (uapi unistd.h). */
#define W25FT_X_OK 1
#define W25FT_W_OK 2
#define W25FT_R_OK 4
#define W25FT_F_OK 0

/* openat flag bits not already in the shared header. */
#define W25FT_O_CREAT     0100
#define W25FT_O_DIRECTORY 00200000
#define W25FT_O_PATH      010000000

/* mount(2) flag bits for the noexec + EROFS legs. */
#define W25FT_MS_RDONLY  1
#define W25FT_MS_NOEXEC  8
#define W25FT_MS_REMOUNT 32

/* Errno magnitudes the legs assert verbatim. */
#define W25FT_EPERM      1
#define W25FT_ENOENT     2
#define W25FT_EBADF      9
#define W25FT_EACCES     13
#define W25FT_EFAULT     14
#define W25FT_ENOTDIR    20
#define W25FT_EINVAL     22
#define W25FT_EROFS      30
#define W25FT_ENOSYS     38

/* The measured door, 4 args, counted in the persona ledger by
 * the caller (w25ft_fa2 in init.c wraps this). */
static long w25ft_faccessat2(int dirfd, const char *path,
                             unsigned long mode, unsigned long flags)
{
    return w25_sc4(W25FT_SYS_faccessat2, (unsigned long)dirfd,
                   (unsigned long)path, mode, flags);
}

/* The legacy 3-arg door (nr 269). w25ft_faccessat_junk rides
 * w25_sc5 so r10 carries a stuffed AT_SYMLINK_NOFOLLOW the
 * kernel must never read -- the dishonest-contract leg. */
static long w25ft_faccessat(int dirfd, const char *path,
                            unsigned long mode)
{
    return w25_sc3(W25FT_SYS_faccessat, (unsigned long)dirfd,
                   (unsigned long)path, mode);
}

static long w25ft_faccessat_junk(int dirfd, const char *path,
                               unsigned long mode,
                               unsigned long junk_flags)
{
    return w25_sc5(W25FT_SYS_faccessat, (unsigned long)dirfd,
                   (unsigned long)path, mode, junk_flags, 0);
}

/* nr 21 access(path, mode) -- the FDCWD-only legacy door. */
static long w25ft_access(const char *path, unsigned long mode)
{
    return w25_sc2(W25FT_SYS_access, (unsigned long)path, mode);
}

static long w25ft_openat(int dirfd, const char *path,
                         unsigned long flags, unsigned long mode)
{
    return w25_sc4(W25FT_SYS_openat, (unsigned long)dirfd,
                   (unsigned long)path, flags, mode);
}

static long w25ft_mkdir(const char *path, unsigned long mode)
{
    return w25_sc2(W25FT_SYS_mkdir, (unsigned long)path, mode);
}

static long w25ft_chdir(const char *path)
{
    return w25_sc1(W25FT_SYS_chdir, (unsigned long)path);
}

static long w25ft_symlink(const char *target, const char *lp)
{
    return w25_sc2(W25FT_SYS_symlink, (unsigned long)target,
                   (unsigned long)lp);
}

static long w25ft_chown(const char *path, unsigned long uid,
                        unsigned long gid)
{
    return w25_sc3(W25FT_SYS_chown, (unsigned long)path, uid, gid);
}

static long w25ft_umask(unsigned long mask)
{
    return w25_sc1(W25FT_SYS_umask, mask);
}

static long w25ft_setresuid(unsigned long r, unsigned long e,
                            unsigned long s)
{
    return w25_sc3(W25FT_SYS_setresuid, r, e, s);
}

static long w25ft_setresgid(unsigned long r, unsigned long e,
                            unsigned long s)
{
    return w25_sc3(W25FT_SYS_setresgid, r, e, s);
}

static long w25ft_setgroups(unsigned long n, const void *list)
{
    return w25_sc2(W25FT_SYS_setgroups, n, (unsigned long)list);
}

static long w25ft_getresuid(unsigned long *r, unsigned long *e,
                            unsigned long *s)
{
    return w25_sc3(W25FT_SYS_getresuid, (unsigned long)r,
                   (unsigned long)e, (unsigned long)s);
}

static long w25ft_getresgid(unsigned long *r, unsigned long *e,
                            unsigned long *s)
{
    return w25_sc3(W25FT_SYS_getresgid, (unsigned long)r,
                   (unsigned long)e, (unsigned long)s);
}

/* mount(2) with a data pointer -- the shared w25_mount pins
 * data=0 which is fine for tmpfs but the noexec/remount forms
 * keep a name here for legibility at the call site. */
static long w25ft_mount(const char *src, const char *dst,
                        const char *fstype, unsigned long flags,
                        const char *data)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)src,
                   (unsigned long)dst, (unsigned long)fstype,
                   flags, (unsigned long)data);
}

/* Signed decimal for the rc/v= fields (rc=-2 / v=-13 carry the
 * sign verbatim). */
static void w25ft_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_FACCESSAT2_UART_H */
