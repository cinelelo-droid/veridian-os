/* w25-sysvmsq-uart.h -- the SysV message-queue door over the
 * shared w25-proc-uart.h layer: the msgget/msgsnd/msgrcv/msgctl
 * syscalls the w25-sysv-msq persona needs, the IPC command/flag
 * ABI, the msgbuf record, and the x86_64 msqid64_ds kernel
 * struct. Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_msgget(key, msgflg)                            nr 68
 *   sys_msgsnd(msqid, msgp, msgsz, msgflg)             nr 69
 *   sys_msgrcv(msqid, msgp, msgsz, msgtyp, msgflg)     nr 70
 *   sys_msgctl(msqid, cmd, buf)                        nr 71
 *
 * The IPC control ABI: IPC_PRIVATE is key 0, IPC_CREAT is
 * 01000 (0x200), IPC_EXCL 02000, IPC_NOWAIT 04000 (shared
 * with semop's flag), MSG_NOERROR 010000, MSG_EXCEPT 020000;
 * the msgctl commands are IPC_RMID 0, IPC_SET 1, IPC_STAT 2
 * (the asm-generic uapi order).
 *
 * struct msgbuf (uapi/linux/msg.h) is {long mtype, char
 * mtext[]}: mtype > 0 mandatory; msgrcv msgtyp > 0 selects the
 * FIRST message of that type (FIFO inside the type, skipping
 * every other queued type), msgtyp == 0 takes the head of the
 * whole queue. msgsz bounds the mtext copy: an oversized queued
 * message fails -E2BIG (7) unless MSG_NOERROR truncates it to
 * msgsz instead. A receive with no matching type fails
 * -ENOMSG (42) under IPC_NOWAIT and sleeps without it; a send
 * over msg_qbytes behaves the same with -EAGAIN (11). Removing
 * the queue (IPC_RMID) wakes every blocked receiver with
 * -EIDRM (43) and every later op on the dead id answers
 * -EINVAL (22).
 *
 * x86_64 struct msqid64_ds (include/uapi/asm-generic/
 * msgbuf.h): the kernel fills 120 bytes -- ipc64_perm @0..47
 * (key @0, uid @4, gid @8, cuid @12, cgid @16, mode @20,
 * seq @24), msg_stime @48 (u64, last msgsnd), msg_rtime @56
 * (u64, last msgrcv), msg_ctime @64 (u64, last msgctl change),
 * msg_cbytes @72 (u64, live bytes), msg_qnum @80 (u64, live
 * count), msg_qbytes @88 (u64, cap), msg_lspid @96 (i32, last
 * sender), msg_lrpid @100 (i32, last receiver), __unused4/5
 * @104/@112. The persona reads qnum/cbytes/lspid/lrpid/ctime
 * directly: IPC_STAT is the live-metadata path.
 */
#ifndef W25_SYSVMSQ_UART_H
#define W25_SYSVMSQ_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_msgget 68
#define W25_SYS_msgsnd 69
#define W25_SYS_msgrcv 70
#define W25_SYS_msgctl 71

#define W25_IPC_PRIVATE 0
#define W25_IPC_CREAT   00001000
#define W25_IPC_EXCL    00002000
#define W25_IPC_NOWAIT  00004000
#define W25_MSG_NOERROR 00010000
#define W25_MSG_EXCEPT  00020000

#define W25_IPC_RMID    0
#define W25_IPC_SET     1
#define W25_IPC_STAT    2

#define W25_E2BIG  7
#define W25_EAGAIN 11
#define W25_EINVAL 22
#define W25_ENOSYS 38
#define W25_ENOMSG 42
#define W25_EIDRM  43

/* {long mtype, char mtext[]} -- the msgp record both the send
 * and the receive read. 64 bytes of mtext is the persona's
 * whole payload window (the MSG_NOERROR leg truncates one to
 * 32). */
struct w25_msqbuf {
    long mtype;
    char mtext[64];
};

/* x86_64 msqid64_ds -- 120 bytes, offsets in the header note. */
struct w25_msqid_ds {
    unsigned char msg_perm[48];      /* ipc64_perm @0..47 */
    unsigned long msg_stime;         /* @48 */
    unsigned long msg_rtime;         /* @56 */
    unsigned long msg_ctime;         /* @64 */
    unsigned long msg_cbytes;        /* @72 */
    unsigned long msg_qnum;          /* @80 */
    unsigned long msg_qbytes;        /* @88 */
    int msg_lspid;                   /* @96 */
    int msg_lrpid;                   /* @100 */
    unsigned long msg_unused4;       /* @104 */
    unsigned long msg_unused5;       /* @112 */
};                                   /* 120 total */

static long w25_msgget(long key, long msgflg)
{
    return w25_sc2(W25_SYS_msgget, (unsigned long)key,
                   (unsigned long)msgflg);
}

static long w25_msgsnd(long msqid, const void *msgp,
                       unsigned long msgsz, long msgflg)
{
    return w25_sc4(W25_SYS_msgsnd, (unsigned long)msqid,
                   (unsigned long)msgp, msgsz,
                   (unsigned long)msgflg);
}

static long w25_msgrcv(long msqid, void *msgp,
                       unsigned long msgsz, long msgtyp,
                       long msgflg)
{
    return w25_sc5(W25_SYS_msgrcv, (unsigned long)msqid,
                   (unsigned long)msgp, msgsz,
                   (unsigned long)msgtyp, (unsigned long)msgflg);
}

/* msgctl's third arg is the msqid_ds buffer for IPC_STAT and
 * stays unused for IPC_RMID. */
static long w25_msgctl(long msqid, long cmd, unsigned long buf)
{
    return w25_sc3(W25_SYS_msgctl, (unsigned long)msqid,
                   (unsigned long)cmd, buf);
}

#endif /* W25_SYSVMSQ_UART_H */
