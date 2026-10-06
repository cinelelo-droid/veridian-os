/* w25-openat2-uart.h -- the openat2(2) door over the shared
 * w25-proc-uart.h layer: openat2 itself (x86_64 nr 437, the
 * four-argument extensible open -- dirfd, path, a user
 * open_how {flags, mode, resolve}, and the caller-declared
 * struct size), plus the filesystem setup doors this lane's
 * resolution legs need (mkdir nr 83 for the /jail root,
 * symlink nr 88 for the symlink chain). Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_mkdir(path, mode)                                  nr 83
 *   sys_symlink(target, linkpath)                          nr 88
 *   sys_openat2(dirfd, path, open_how*, usize)            nr 437
 * (openat2 landed in linux 5.6; the buildroot payload
 * carries it. A kernel predating it answers -ENOSYS -- the
 * lane's honest bound.)
 *
 * struct open_how is three u64s: flags @0 (the O_* set the
 * classic open/openat take), mode @8 (creation mode), and
 * resolve @16 -- the path-walk policy mask openat2 adds:
 *   RESOLVE_NO_XDEV       0x01  refuse mount-point crossing
 *                               (-EXDEV class on a walk into
 *                               a mounted filesystem)
 *   RESOLVE_NO_MAGICLINKS 0x02  refuse magic-link hops
 *                               (/proc/self/fd/N, the
 *                               nd_jump_link class) -> -ELOOP
 *   RESOLVE_NO_SYMLINKS   0x04  refuse every symlink hop,
 *                               terminal components included
 *                               -> -ELOOP (implies the magic
 *                               class)
 *   RESOLVE_BENEATH       0x08  every hop must stay at-or-
 *                               below dirfd's subtree
 *   RESOLVE_IN_ROOT       0x10  dirfd IS the root for the
 *                               walk: absolute paths re-root
 *                               inside it and `..` hops that
 *                               would escape clamp AT the
 *                               root (the chroot-style jail
 *                               semantic)
 *   RESOLVE_CACHED        0x20  force a cache-only walk
 *                               (-EAGAIN on a miss)
 * An unknown resolve bit answers -EINVAL; a usize larger
 * than the kernel's open_how with a NON-ZERO extension tail
 * answers -E2BIG (copy_struct_from_user zero-tail rule --
 * an all-zero tail is legal forward-compat, so the bound
 * drives a deliberately dirty tail).
 *
 * A plain resolve=0 openat2 is a drop-in openat: it follows
 * the same symlink chain, mounts, and magic links classic
 * open(2) does -- this lane's baseline.
 */
#ifndef W25_OPENAT2_UART_H
#define W25_OPENAT2_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_mkdir   83
#define W25_SYS_symlink 88
#define W25_SYS_openat2 437

/* open/openat2 flag space additions the shared door does
 * not carry (O_RDONLY/O_WRONLY/O_RDWR/O_NOCTTY/O_NONBLOCK
 * live there). */
#define O_CREAT        00000100
#define O_TRUNC        00001000
#define O_DIRECTORY    00200000

/* dirfd magic: the CWD-relative caller. */
#define W25_AT_FDCWD (-100)

/* resolve-mask bits (linux/openat2.h). */
#define W25_RESOLVE_NO_XDEV       0x01
#define W25_RESOLVE_NO_MAGICLINKS 0x02
#define W25_RESOLVE_NO_SYMLINKS   0x04
#define W25_RESOLVE_BENEATH       0x08
#define W25_RESOLVE_IN_ROOT       0x10
#define W25_RESOLVE_CACHED        0x20

/* errno constants the read-outs print verbatim. */
#define W25_EPERM   1
#define W25_ENOENT  2
#define W25_E2BIG   7
#define W25_EAGAIN  11
#define W25_EXDEV   18
#define W25_EINVAL  22
#define W25_ENOSYS  38
#define W25_ELOOP   40

/* open_how: flags, mode, resolve -- 24 bytes. */
struct w25_open_how {
    unsigned long flags;
    unsigned long mode;
    unsigned long resolve;
};

static long w25_mkdir(const char *path, unsigned long mode)
{
    return w25_sc2(W25_SYS_mkdir, (unsigned long)path, mode);
}

static long w25_symlink(const char *target, const char *linkpath)
{
    return w25_sc2(W25_SYS_symlink, (unsigned long)target,
                   (unsigned long)linkpath);
}

static long w25_openat2(long dirfd, const char *path,
                        const struct w25_open_how *how,
                        unsigned long usize)
{
    return w25_sc4(W25_SYS_openat2, (unsigned long)dirfd,
                   (unsigned long)path, (unsigned long)how, usize);
}

#endif /* W25_OPENAT2_UART_H */
