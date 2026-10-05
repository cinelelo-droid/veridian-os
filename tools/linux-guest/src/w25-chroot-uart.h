/* w25-chroot-pivot: lane-local door header for the FIRST
 * chroot(2)/pivot_root(2) path end-to-end in the guest.
 *
 * The frozen shared door (w25-proc-uart.h) stays byte-frozen:
 * it carries the generic sc0..sc5 blocks, the serial/line
 * machinery, and the nrs every persona already shares. This
 * header adds ONLY the doors this lane opens that the shared
 * file never named -- the same lane-local extension pattern
 * w25-unshare used for unshare/setns/sethostname:
 *
 *   nr 79  getcwd     cwd read-back: inside the jail it is
 *                     "/", after the fchdir escape it is the
 *                     kernel's own escape dialect -- either
 *                     -ENOENT where the walk tops out, or the
 *                     verbatim "(unreachable)/" marker where
 *                     a mount ancestry still hangs (glibc's
 *                     wrapper folds the marker into ENOENT;
 *                     the raw syscall does not). Either
 *                     proves the cwd escaped the jail.
 *   nr 80  chdir      re-root the cwd at the jail, and the
 *                     ".." clamp probe at the jail root.
 *   nr 81  fchdir     the fd-pin escape door: a pre-chroot
 *                     dir fd parked outside the jail re-roots
 *                     the cwd on demand -- the documented
 *                     bound chroot(2) carries by design.
 *   nr 83  mkdir      the /jail skeleton (bin/lib/proc/
 *                     oldroot) built at runtime.
 *   nr 155 pivot_root the namespace flip -- all three
 *                     verbatim answers the kernel gives:
 *                     self-pivot inside the chroot refuses
 *                     -EBUSY (new_root sits on the caller's
 *                     own root mount); the pre-chroot witness
 *                     child's switch_root-shaped pivot
 *                     refuses -EINVAL (the initramfs rootfs
 *                     has no parent mount -- nothing can
 *                     pivot OUT of initramfs); and the pivot
 *                     that DOES work: pivot_root("/newroot",
 *                     "/newroot/oldroot") on a second tmpfs
 *                     inside the jail, legal because the
 *                     caller's root (jail tmpfs) HAS a
 *                     parent. The peeled-off jail root is
 *                     then observable at /oldroot.
 *   nr 161 chroot     the jail itself.
 *   nr 166 umount     flags-0 umount of /oldroot frees the
 *                     peeled jail tmpfs outright rc=0 (zero
 *                     refs after chroot_fs_refs); MNT_DETACH
 *                     on the freed path answers -EINVAL.
 *   nr 217 getdents64 the directory-listing proof that the
 *                     jail's "/" is the tmpfs root, not the
 *                     initramfs.
 *
 * Flag bits the shared door does not name:
 *   O_CREAT / O_TRUNC for the jail-only file and the
 *   /jail/bin/init copy; O_DIRECTORY for the parked pre-
 *   chroot root fd and every dir open; MNT_DETACH for the
 *   lazy unmount of the peeled-off old root.
 *
 * Capability contract (verified on the host smoke): pid 1
 * in the initramfs holds CAP_SYS_CHROOT + CAP_SYS_ADMIN in
 * the init user namespace; chroot/mount/pivot_root/umount
 * all answer. The witness child forks BEFORE the parent's
 * chroot, so its fs->root stays the old rootfs -- that is
 * what makes its switch_root attempt honest (its -EINVAL is
 * the initramfs bound, not a capability miss), and the
 * "chroot is per-process" bound is what the prc stage
 * records.
 */
#ifndef W25_CHROOT_UART_H
#define W25_CHROOT_UART_H

#include "w25-proc-uart.h"

#define O_CREAT        00000100
#define O_TRUNC        00001000
#define O_DIRECTORY    00200000

#define W25_MNT_DETACH 2

#define W25_SYS_getcwd     79
#define W25_SYS_chdir      80
#define W25_SYS_fchdir     81
#define W25_SYS_mkdir      83
#define W25_SYS_pivot_root 155
#define W25_SYS_chroot     161
#define W25_SYS_umount     166
#define W25_SYS_getdents64 217

static long w25_getcwd(char *buf, unsigned long n)
{
    return w25_sc2(W25_SYS_getcwd, (unsigned long)buf, n);
}

static long w25_chdir(const char *path)
{
    return w25_sc1(W25_SYS_chdir, (unsigned long)path);
}

static long w25_fchdir(int fd)
{
    return w25_sc1(W25_SYS_fchdir, (unsigned long)fd);
}

static long w25_mkdir(const char *path, unsigned long mode)
{
    return w25_sc2(W25_SYS_mkdir, (unsigned long)path, mode);
}

static long w25_pivot_root(const char *new_root,
                           const char *put_old)
{
    return w25_sc2(W25_SYS_pivot_root, (unsigned long)new_root,
                   (unsigned long)put_old);
}

static long w25_chroot(const char *path)
{
    return w25_sc1(W25_SYS_chroot, (unsigned long)path);
}

static long w25_umount(const char *target, unsigned long flags)
{
    return w25_sc2(W25_SYS_umount, (unsigned long)target,
                   flags);
}

/* getdents64 record header -- d_name is the flexible tail. */
struct w25_dirent64 {
    unsigned long d_ino;
    long d_off;
    unsigned short d_reclen;
    unsigned char d_type;
    char d_name[];
};

static long w25_getdents64(int fd, void *buf, unsigned long n)
{
    return w25_sc3(W25_SYS_getdents64, (unsigned long)fd,
                   (unsigned long)buf, n);
}

#endif /* W25_CHROOT_UART_H */
