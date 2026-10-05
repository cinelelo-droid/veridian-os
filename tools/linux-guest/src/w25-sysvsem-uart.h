/* w25-sysvsem-uart.h -- the SysV semaphore door over the
 * shared w25-proc-uart.h layer: the semget/semop/semctl
 * syscalls the w25-sysv-sem persona needs, the IPC command/
 * flag ABI, the sembuf op layout, and the x86_64 semid64_ds
 * kernel struct. Kept lane-local so the pinned sibling
 * headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_semget(key, nsems, semflg)                     nr 64
 *   sys_semop(semid, sops, nsops)                      nr 65
 *   sys_semctl(semid, semnum, cmd, arg)                nr 66
 *
 * The IPC control ABI: IPC_PRIVATE is key 0, IPC_CREAT is
 * 01000 (0x200), and the semctl commands are IPC_RMID 0,
 * IPC_SET 1, IPC_STAT 2, GETPID 11, GETVAL 12, GETALL 13,
 * GETNCNT 14, GETZCNT 15, SETVAL 16, SETALL 17 (the
 * asm-generic uapi order). sem_flg carries IPC_NOWAIT
 * 04000 (0x800) and SEM_UNDO 010000 (0x1000).
 *
 * struct sembuf (uapi/linux/sem.h) is a 6-byte packed op:
 * {u16 sem_num, i16 sem_op, i16 sem_flg} -- the kernel
 * reads nsops entries in one atomic batch: every op
 * applies or, on an IPC_NOWAIT refusal / a fault, none do.
 * A sem_op < 0 blocks until the value reaches |op|
 * (semncnt counts those waiters), sem_op == 0 blocks until
 * the value IS zero (semzcnt counts those), sem_op > 0 adds
 * and never blocks. Removing the set (IPC_RMID) wakes every
 * blocked op with -EIDRM (43); a blocked op with IPC_NOWAIT
 * never sleeps and fails -EAGAIN (11) instead. SEM_UNDO
 * registers an undo adj the kernel replays at task exit.
 *
 * x86_64 struct semid64_ds (include/uapi/asm-generic/
 * sembuf.h): the kernel fills 104 bytes -- ipc64_perm
 * @0..47 (key @0, uid @4, gid @8, cuid @12, cgid @16,
 * mode @20, seq @24), sem_otime @48 (u64, last semop),
 * __unused1 @56, sem_ctime @64 (u64, last semctl change),
 * __unused2 @72, sem_nsems @80 (u64), __unused3/4
 * @88/@96. The persona reads nsems + ctime directly:
 * SETALL stamps ctime, so ct!=0 proves the live ctl path.
 */
#ifndef W25_SYSVSEM_UART_H
#define W25_SYSVSEM_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_semget 64
#define W25_SYS_semop  65
#define W25_SYS_semctl 66

#define W25_IPC_PRIVATE 0
#define W25_IPC_CREAT   00001000
#define W25_IPC_RMID    0
#define W25_IPC_SET     1
#define W25_IPC_STAT    2
#define W25_GETPID      11
#define W25_GETVAL      12
#define W25_GETALL      13
#define W25_GETNCNT     14
#define W25_GETZCNT     15
#define W25_SETVAL      16
#define W25_SETALL      17

#define W25_IPC_NOWAIT  00004000
#define W25_SEM_UNDO    00010000

#define W25_EAGAIN 11
#define W25_EINVAL 22
#define W25_ENOSYS 38
#define W25_EIDRM  43

/* 6-byte packed op, uapi/linux/sem.h verbatim. */
struct w25_sembuf {
    unsigned short sem_num;
    short sem_op;
    short sem_flg;
};

struct w25_semid_ds {
    unsigned char sem_perm[48];      /* ipc64_perm @0..47 */
    unsigned long sem_otime;         /* @48 */
    unsigned long sem_unused1;       /* @56 */
    unsigned long sem_ctime;         /* @64 */
    unsigned long sem_unused2;       /* @72 */
    unsigned long sem_nsems;         /* @80 */
    unsigned long sem_pad3;          /* @88 */
    unsigned long sem_pad4;          /* @96 */
};                                   /* 104 total */

static long w25_semget(long key, long nsems, long semflg)
{
    return w25_sc3(W25_SYS_semget, (unsigned long)key,
                   (unsigned long)nsems, (unsigned long)semflg);
}

static long w25_semop(long semid, struct w25_sembuf *sops,
                      unsigned long nsops)
{
    return w25_sc3(W25_SYS_semop, (unsigned long)semid,
                   (unsigned long)sops, nsops);
}

/* semctl's fourth arg is a scalar-as-pointer: SETVAL the int,
 * GETALL/SETALL the unsigned-short array, IPC_STAT the
 * semid_ds buffer, GETVAL/GETNCNT/GETZCNT/GETPID/RMID unused. */
static long w25_semctl(long semid, long semnum, long cmd,
                       unsigned long arg)
{
    return w25_sc4(W25_SYS_semctl, (unsigned long)semid,
                   (unsigned long)semnum, (unsigned long)cmd, arg);
}

#endif /* W25_SYSVSEM_UART_H */
