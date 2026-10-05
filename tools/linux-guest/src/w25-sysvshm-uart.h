/* w25-sysvshm-uart.h -- the SysV shared-memory door over the
 * shared w25-proc-uart.h layer: the shmget/shmat/shmctl/shmdt
 * syscalls the w25-sysv-shm persona needs, the IPC command/
 * flag ABI, and the x86_64 shmid64_ds kernel layout. Kept
 * lane-local so the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_shmget(key, size, shmflg)                      nr 29
 *   sys_shmat(shmid, shmaddr, shmflg)                  nr 30
 *   sys_shmctl(shmid, cmd, buf)                        nr 31
 *   sys_shmdt(shmaddr)                                 nr 67
 *
 * The IPC control ABI: IPC_CREAT is 01000 (0x200),
 * IPC_PRIVATE is key 0, and the shmctl commands are
 * IPC_RMID 0, IPC_SET 1, IPC_STAT 2. A removed segment
 * answers IPC_STAT with -EINVAL (22).
 *
 * x86_64 struct shmid64_ds (include/uapi/asm-generic/shmbuf.h):
 * the kernel fills 112 bytes -- ipc64_perm @0..47 (key @0,
 * uid @4, gid @8, cuid @12, cgid @16, mode @20, seq @24),
 * shm_segsz @48 (u64), shm_atime @56, shm_dtime @64,
 * shm_ctime @72, shm_cpid @80 (i32, pid of the creator),
 * shm_lpid @84 (i32, last shmat/shmdt caller), shm_nattch
 * @88 (u64). The persona reads segsz/cpid/nattch directly:
 * nattch counts every attach -- a fork() inherits the
 * parent's attach (+1), an independent shmat() adds one more,
 * shmdt() drops the named one, and exit() drops what the
 * dying task still holds.
 */
#ifndef W25_SYSVSHM_UART_H
#define W25_SYSVSHM_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_shmget 29
#define W25_SYS_shmat  30
#define W25_SYS_shmctl 31
#define W25_SYS_shmdt  67

#define W25_IPC_PRIVATE 0
#define W25_IPC_CREAT   00001000
#define W25_IPC_RMID    0
#define W25_IPC_SET     1
#define W25_IPC_STAT    2

#define W25_EINVAL 22
#define W25_ENOSYS 38

struct w25_shmid_ds {
    unsigned char shm_perm[48];      /* ipc64_perm @0..47 */
    unsigned long shm_segsz;         /* @48 */
    unsigned long shm_atime;         /* @56 */
    unsigned long shm_dtime;         /* @64 */
    unsigned long shm_ctime;         /* @72 */
    int shm_cpid;                    /* @80 */
    int shm_lpid;                    /* @84 */
    unsigned long shm_nattch;        /* @88 */
    unsigned long shm_pad4;          /* @96 */
    unsigned long shm_pad5;          /* @104 */
};                                   /* 112 total */

static long w25_shmget(long key, unsigned long size, long shmflg)
{
    return w25_sc3(W25_SYS_shmget, (unsigned long)key, size,
                   (unsigned long)shmflg);
}

static long w25_shmat(long shmid, const void *shmaddr, long shmflg)
{
    return w25_sc3(W25_SYS_shmat, (unsigned long)shmid,
                   (unsigned long)shmaddr, (unsigned long)shmflg);
}

static long w25_shmctl(long shmid, long cmd, struct w25_shmid_ds *buf)
{
    return w25_sc3(W25_SYS_shmctl, (unsigned long)shmid,
                   (unsigned long)cmd, (unsigned long)buf);
}

static long w25_shmdt(const void *shmaddr)
{
    return w25_sc1(W25_SYS_shmdt, (unsigned long)shmaddr);
}

#endif /* W25_SYSVSHM_UART_H */
