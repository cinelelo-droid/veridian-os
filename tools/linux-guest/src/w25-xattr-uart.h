/* w25-xattr-uart.h -- the extended-attributes door over the
 * shared w25-proc-uart.h layer: the twelve xattr syscalls the
 * w25-xattr persona needs plus the symlink and umount2 legs the
 * chain's fs choreography rides, the XATTR_CREATE/XATTR_REPLACE
 * flag bits, and the errno values the honest-bound legs record
 * verbatim. Kept lane-local so the pinned sibling headers stay
 * byte-identical -- the shared door's w25_sc2..w25_sc5 already
 * cover every call shape here.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_setxattr(path,name,val,size,flags)   nr 188
 *   sys_lsetxattr(path,name,val,size,flags)  nr 189
 *   sys_fsetxattr(fd,name,val,size,flags)    nr 190
 *   sys_getxattr(path,name,val,size)         nr 191
 *   sys_lgetxattr(path,name,val,size)        nr 192
 *   sys_fgetxattr(fd,name,val,size)          nr 193
 *   sys_listxattr(path,list,size)            nr 194
 *   sys_llistxattr(path,list,size)           nr 195
 *   sys_flistxattr(fd,list,size)             nr 196
 *   sys_removexattr(path,name)               nr 197
 *   sys_lremovexattr(path,name)              nr 198
 *   sys_fremovexattr(fd,name)                nr 199
 *   sys_symlink(target,linkpath)             nr 88
 *   sys_umount(target,flags)                 nr 166
 *
 * The setxattr family writes a namespaced name+value pair on an
 * inode; flags XATTR_CREATE (1) refuses an existing name
 * (-EEXIST) and XATTR_REPLACE (2) refuses an absent name
 * (-ENODATA). getxattr size 0 + NULL value is the size-probe
 * idiom -- it returns the value length without copying. The
 * list family returns a NUL-separated name list. The l*
 * variants operate on the link itself when the path names a
 * symlink; the f* variants name an open fd. The VFS refuses
 * user.* writes on a symlink outright (-EPERM) and reads
 * (-ENODATA), while the trusted.* namespace needs only
 * CAP_SYS_ADMIN -- /init carries it -- so a trusted.* pair on
 * the link is observable only through the l* doors: a plain
 * getxattr follows the link and sees the target's (empty)
 * table. That asymmetry IS the link-not-target proof.
 *
 * Errno surfaces the legs record verbatim (asm-generic/
 * errno-base.h + errno.h): -EPERM (1) a user.* door on a
 * symlink, -ENOENT (2) the path does not resolve, -EEXIST (17)
 * XATTR_CREATE on a live name, -ENODATA (61) no such name on
 * the inode (and XATTR_REPLACE's absent-name refusal, and a
 * user.* read on a symlink), -EOPNOTSUPP (95) the fs has no
 * xattr table at all, -ENOSYS (38) the door is not wired. The
 * persona never asserts the kernel's choice -- every bound
 * mark records the verbatim return.
 */
#ifndef W25_XATTR_UART_H
#define W25_XATTR_UART_H

#include "w25-proc-uart.h"

#define W25XA_SYS_setxattr    188
#define W25XA_SYS_lsetxattr   189
#define W25XA_SYS_fsetxattr   190
#define W25XA_SYS_getxattr    191
#define W25XA_SYS_lgetxattr   192
#define W25XA_SYS_fgetxattr   193
#define W25XA_SYS_listxattr   194
#define W25XA_SYS_llistxattr  195
#define W25XA_SYS_flistxattr  196
#define W25XA_SYS_removexattr 197
#define W25XA_SYS_lremovexattr 198
#define W25XA_SYS_fremovexattr 199
#define W25XA_SYS_symlink     88
#define W25XA_SYS_umount2     166

/* uapi linux/xattr.h flag bits for the setxattr family. */
#define W25XA_XATTR_CREATE  1
#define W25XA_XATTR_REPLACE 2

/* uapi fcntl.h flag bits the seed leg needs on top of the
 * shared door's set. */
#define W25XA_O_CREAT 00000100
#define W25XA_O_TRUNC 00001000

#define W25XA_EPERM      1
#define W25XA_ENOENT     2
#define W25XA_EEXIST    17
#define W25XA_ENOSYS    38
#define W25XA_ENODATA   61
#define W25XA_EOPNOTSUPP 95

static long w25xa_setxattr(const char *path, const char *name,
                           const void *val, unsigned long size,
                           int flags)
{
    return w25_sc5(W25XA_SYS_setxattr, (unsigned long)path,
                   (unsigned long)name, (unsigned long)val, size,
                   (unsigned long)flags);
}

static long w25xa_lsetxattr(const char *path, const char *name,
                            const void *val, unsigned long size,
                            int flags)
{
    return w25_sc5(W25XA_SYS_lsetxattr, (unsigned long)path,
                   (unsigned long)name, (unsigned long)val, size,
                   (unsigned long)flags);
}

static long w25xa_fsetxattr(int fd, const char *name,
                            const void *val, unsigned long size,
                            int flags)
{
    return w25_sc5(W25XA_SYS_fsetxattr, (unsigned long)fd,
                   (unsigned long)name, (unsigned long)val, size,
                   (unsigned long)flags);
}

static long w25xa_getxattr(const char *path, const char *name,
                           void *val, unsigned long size)
{
    return w25_sc4(W25XA_SYS_getxattr, (unsigned long)path,
                   (unsigned long)name, (unsigned long)val, size);
}

static long w25xa_lgetxattr(const char *path, const char *name,
                            void *val, unsigned long size)
{
    return w25_sc4(W25XA_SYS_lgetxattr, (unsigned long)path,
                   (unsigned long)name, (unsigned long)val, size);
}

static long w25xa_fgetxattr(int fd, const char *name, void *val,
                            unsigned long size)
{
    return w25_sc4(W25XA_SYS_fgetxattr, (unsigned long)fd,
                   (unsigned long)name, (unsigned long)val, size);
}

static long w25xa_listxattr(const char *path, char *list,
                            unsigned long size)
{
    return w25_sc3(W25XA_SYS_listxattr, (unsigned long)path,
                   (unsigned long)list, size);
}

static long w25xa_llistxattr(const char *path, char *list,
                             unsigned long size)
{
    return w25_sc3(W25XA_SYS_llistxattr, (unsigned long)path,
                   (unsigned long)list, size);
}

static long w25xa_flistxattr(int fd, char *list,
                             unsigned long size)
{
    return w25_sc3(W25XA_SYS_flistxattr, (unsigned long)fd,
                   (unsigned long)list, size);
}

static long w25xa_removexattr(const char *path, const char *name)
{
    return w25_sc2(W25XA_SYS_removexattr, (unsigned long)path,
                   (unsigned long)name);
}

static long w25xa_lremovexattr(const char *path, const char *name)
{
    return w25_sc2(W25XA_SYS_lremovexattr, (unsigned long)path,
                   (unsigned long)name);
}

static long w25xa_fremovexattr(int fd, const char *name)
{
    return w25_sc2(W25XA_SYS_fremovexattr, (unsigned long)fd,
                   (unsigned long)name);
}

static long w25xa_symlink(const char *target, const char *linkpath)
{
    return w25_sc2(W25XA_SYS_symlink, (unsigned long)target,
                   (unsigned long)linkpath);
}

static long w25xa_umount2(const char *target, int flags)
{
    return w25_sc2(W25XA_SYS_umount2, (unsigned long)target,
                   (unsigned long)flags);
}

#endif /* W25_XATTR_UART_H */
