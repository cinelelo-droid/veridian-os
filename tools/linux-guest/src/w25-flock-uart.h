/* w25-flock-uart.h -- the fcntl record-locking door over the
 * shared w25-proc-uart.h layer: the fcntl syscall number, the
 * POSIX advisory-lock command codes, the OFD (open file
 * description) lock commands, the l_type constants, the x86_64
 * struct flock layout, and the O_CREAT/O_TRUNC open bits the
 * persona's file creation needs. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall number used here:
 *   sys_fcntl(fd, cmd, arg)                            nr 72
 *
 * POSIX advisory record-lock commands (asm-generic/fcntl.h):
 *   F_GETLK 5   -- report the first lock that would block
 *   F_SETLK 6   -- nonblocking set/clear/split/merge
 *   F_SETLKW 7  -- blocking set (waits inside the kernel's
 *                  lock wait queue)
 * OFD (open file description) lock commands -- the same
 * machinery keyed on the description, not the process:
 *   F_OFD_GETLK 36   F_OFD_SETLK 37   F_OFD_SETLKW 38
 * l_type values: F_RDLCK 0, F_WRLCK 1, F_UNLCK 2.
 * OFD locks report l_pid = -1 through F_GETLK/F_OFD_GETLK (the
 * owner is a description, not a process) -- the honest-verdict
 * field this lane asserts.
 *
 * x86_64 struct flock (asm-generic; flock and flock64 coincide
 * on this arch): short l_type@0, short l_whence@2, pad4,
 * off_t l_start@8, off_t l_len@16, pid_t l_pid@24, pad4 ->
 * 32 bytes.
 */
#ifndef W25_FLOCK_UART_H
#define W25_FLOCK_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_fcntl 72

#define W25_F_GETLK      5
#define W25_F_SETLK      6
#define W25_F_SETLKW     7
#define W25_F_OFD_GETLK  36
#define W25_F_OFD_SETLK  37
#define W25_F_OFD_SETLKW 38

#define W25_F_RDLCK 0
#define W25_F_WRLCK 1
#define W25_F_UNLCK 2

#define W25_O_CREAT 00000100
#define W25_O_TRUNC 00001000

#define W25_EAGAIN 11

struct w25_flock {
    short l_type;
    short l_whence;
    long l_start;
    long l_len;
    int l_pid;
    int __pad;
};

static long w25_fcntl(int fd, long cmd, struct w25_flock *fl)
{
    return w25_sc3(W25_SYS_fcntl, (unsigned long)fd,
                   (unsigned long)cmd, (unsigned long)fl);
}

#endif /* W25_FLOCK_UART_H */
