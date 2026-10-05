/* w25-inotify-uart.h -- the inotify door over the shared
 * w25-proc-uart.h layer: the inotify_init1 / inotify_add_watch /
 * inotify_rm_watch syscalls, the mkdir/chmod/rename/unlink calls
 * the event-generating file ops need, the IN_* mask constants,
 * and the inotify_event record layout. Kept lane-local so the
 * pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_rename(oldpath, newpath)                       nr 82
 *   sys_mkdir(path, mode)                              nr 83
 *   sys_unlink(path)                                   nr 87
 *   sys_chmod(path, mode)                              nr 90
 *   sys_inotify_add_watch(fd, path, mask)              nr 254
 *   sys_inotify_rm_watch(fd, wd)                       nr 255
 *   sys_inotify_init1(flags)                           nr 294
 *
 * The watch mask: IN_MODIFY 0x00000002, IN_ATTRIB 0x00000004,
 * IN_MOVED_FROM 0x00000040, IN_MOVED_TO 0x00000080,
 * IN_CREATE 0x00000100, IN_DELETE 0x00000200, IN_IGNORED
 * 0x00008000 (queued by rm_watch whatever the mask), IN_ISDIR
 * 0x40000000 (OR'd into the mask of events whose subject is a
 * directory). The lane's add_watch mask is the six child-event
 * bits 0x03c6 | IN_IGNORED 0x8000 = 0x83c6.
 *
 * inotify_init1's flags are the open(2) flag values:
 * IN_NONBLOCK 0x00000800, IN_CLOEXEC 0x00080000.
 *
 * read(fd) on the instance returns a packed stream of
 *   struct { s32 wd; u32 mask; u32 cookie; u32 len; char name[]; }
 * records -- a 16-byte header + `len` name bytes (the child's
 * NUL-terminated basename, padded); the next record sits at
 * +16+len. A NONBLOCK instance's read is -EAGAIN when the queue
 * is empty (the drain's terminal condition). IN_MOVED_FROM and
 * IN_MOVED_TO share one nonzero cookie per rename -- the
 * pairing proof.
 */
#ifndef W25_INOTIFY_UART_H
#define W25_INOTIFY_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_rename            82
#define W25_SYS_mkdir             83
#define W25_SYS_unlink            87
#define W25_SYS_chmod             90
#define W25_SYS_inotify_add_watch 254
#define W25_SYS_inotify_rm_watch  255
#define W25_SYS_inotify_init1     294

#define W25_O_CREAT      00000100

#define W25_IN_NONBLOCK  0x00000800
#define W25_IN_CLOEXEC   0x00080000

#define W25_IN_MODIFY     0x00000002
#define W25_IN_ATTRIB     0x00000004
#define W25_IN_MOVED_FROM 0x00000040
#define W25_IN_MOVED_TO   0x00000080
#define W25_IN_CREATE     0x00000100
#define W25_IN_DELETE     0x00000200
#define W25_IN_ISDIR      0x40000000
#define W25_IN_IGNORED    0x00008000

#define W25_IN_WATCH_MASK 0x000083c6

#define W25_EAGAIN 11

struct w25_inotify_event {
    int wd;
    unsigned int mask;
    unsigned int cookie;
    unsigned int len;
    char name[];
};

static long w25_rename(const char *oldpath, const char *newpath)
{
    return w25_sc2(W25_SYS_rename, (unsigned long)oldpath,
                   (unsigned long)newpath);
}

static long w25_mkdir(const char *path, unsigned int mode)
{
    return w25_sc2(W25_SYS_mkdir, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25_unlink(const char *path)
{
    return w25_sc1(W25_SYS_unlink, (unsigned long)path);
}

static long w25_chmod(const char *path, unsigned int mode)
{
    return w25_sc2(W25_SYS_chmod, (unsigned long)path,
                   (unsigned long)mode);
}

static long w25_inotify_init1(unsigned long flags)
{
    return w25_sc1(W25_SYS_inotify_init1, flags);
}

static long w25_inotify_add_watch(int fd, const char *path,
                                  unsigned long mask)
{
    return w25_sc3(W25_SYS_inotify_add_watch,
                   (unsigned long)fd, (unsigned long)path, mask);
}

static long w25_inotify_rm_watch(int fd, unsigned long wd)
{
    return w25_sc2(W25_SYS_inotify_rm_watch,
                   (unsigned long)fd, wd);
}

#endif /* W25_INOTIFY_UART_H */
