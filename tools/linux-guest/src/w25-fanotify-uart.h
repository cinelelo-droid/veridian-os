/* w25-fanotify-uart.h -- the fanotify door over the shared
 * w25-proc-uart.h layer: the fanotify_init / fanotify_mark
 * syscalls, the FAN_* init/mark/mask constants, and the packed
 * fanotify_event_metadata record layout. Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (uapi asm/unistd_64.h):
 *   sys_fanotify_init(flags, event_f_flags)              nr 300
 *   sys_fanotify_mark(fd, flags, mask, dirfd, path)      nr 301
 *
 * fanotify_init's class field occupies bits 2-3 of `flags`
 * (FAN_CLASS_NOTIF 0x00 / FAN_CLASS_CONTENT 0x04 /
 * FAN_CLASS_PRE_CONTENT 0x08 -- the CONTENT/PRE_CONTENT classes
 * need CONFIG_FANOTIFY_ACCESS_PERMISSIONS, which this guest
 * kernel does not build, so a CONTENT fallback answers -EINVAL
 * verbatim); FAN_NONBLOCK 0x02 makes the instance fd's reads
 * answer -EAGAIN on an empty queue; FAN_UNLIMITED_QUEUE 0x10
 * lifts the 16384-event queue cap (CAP_SYS_ADMIN required --
 * pid 1 root holds it; the honest rc is recorded verbatim).
 *
 * fanotify_mark's `flags` splits into the op bits
 * (FAN_MARK_ADD 0x01 / FAN_MARK_REMOVE 0x02 / FAN_MARK_FLUSH
 * 0x80), the mark-type bits (FAN_MARK_INODE 0x00 /
 * FAN_MARK_MOUNT 0x10 / FAN_MARK_FILESYSTEM 0x100 -- mutually
 * exclusive, a two-type combination is -EINVAL), and modifiers
 * (FAN_MARK_IGNORED_MASK 0x20 applies `mask` to the mark's
 * IGNORED mask instead of its event mask). The `mask` argument
 * is the event bitmask the mark listens for: FAN_ACCESS 0x01
 * (read), FAN_MODIFY 0x02 (write), FAN_CLOSE_WRITE 0x08 +
 * FAN_CLOSE_NOWRITE 0x10 = FAN_CLOSE 0x18. The lane's watch
 * mask ACCESS|MODIFY|CLOSE = 0x1b; dirfd AT_FDCWD = -100.
 *
 * read(fd) on the instance returns a packed stream of
 *   struct { u32 event_len; u8 vers; u8 reserved;
 *            u16 metadata_len; u64 mask; s32 fd; s32 pid; }
 * records -- 24-byte headers stepped by event_len (vers is
 * FANOTIFY_METADATA_VERSION 3, metadata_len 24, fd a real
 * O_RDONLY descriptor on the marked object the listener must
 * close, pid the triggering task's tgid -- 1 for this pid-1
 * persona).
 */
#ifndef W25_FANOTIFY_UART_H
#define W25_FANOTIFY_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_fanotify_init 300
#define W25_SYS_fanotify_mark 301

#define W25_AT_FDCWD (-100)

#define W25_O_CREAT      00000100

/* fanotify_init flags */
#define W25_FAN_CLOEXEC         0x00000001
#define W25_FAN_NONBLOCK        0x00000002
#define W25_FAN_CLASS_NOTIF     0x00000000
#define W25_FAN_CLASS_CONTENT   0x00000004
#define W25_FAN_UNLIMITED_QUEUE 0x00000010

/* fanotify_mark op/type/modifier flags */
#define W25_FAN_MARK_ADD         0x00000001
#define W25_FAN_MARK_REMOVE      0x00000002
#define W25_FAN_MARK_MOUNT       0x00000010
#define W25_FAN_MARK_IGNORED_MASK 0x00000020
#define W25_FAN_MARK_FILESYSTEM  0x00000100

/* event mask bits */
#define W25_FAN_ACCESS        0x00000001
#define W25_FAN_MODIFY        0x00000002
#define W25_FAN_CLOSE_WRITE   0x00000008
#define W25_FAN_CLOSE_NOWRITE 0x00000010
#define W25_FAN_CLOSE (W25_FAN_CLOSE_WRITE | W25_FAN_CLOSE_NOWRITE)

/* ACCESS|MODIFY|CLOSE = 0x1b -- the lane's watch mask. */
#define W25_FN_WATCH_MASK \
    (W25_FAN_ACCESS | W25_FAN_MODIFY | W25_FAN_CLOSE)

#define W25_FANOTIFY_METADATA_VERSION 3
#define W25_FANOTIFY_METADATA_LEN     24

#define W25_EAGAIN 11
#define W25_ENOENT 2
#define W25_EINVAL 22

struct w25_fanotify_metadata {
    unsigned int event_len;
    unsigned char vers;
    unsigned char reserved;
    unsigned short metadata_len;
    unsigned long mask;
    int fd;
    int pid;
};

static long w25_fanotify_init(unsigned long flags,
                            unsigned long event_f_flags)
{
    return w25_sc2(W25_SYS_fanotify_init, flags, event_f_flags);
}

static long w25_fanotify_mark(int fd, unsigned long flags,
                              unsigned long mask, long dirfd,
                              const char *path)
{
    return w25_sc5(W25_SYS_fanotify_mark, (unsigned long)fd, flags,
                   mask, (unsigned long)dirfd,
                   (unsigned long)path);
}

#endif /* W25_FANOTIFY_UART_H */
