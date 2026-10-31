/* w25-mq-uart.h -- the POSIX message-queue door over the shared
 * w25-proc-uart.h layer: the mq_open / mq_unlink / mq_timedsend /
 * mq_timedreceive / mq_notify / mq_getsetattr syscalls, the
 * clock_gettime the timedreceive timeout needs, the rt_sigaction
 * + restorer trampoline the SIGEV_SIGNAL notification needs, and
 * the uapi record layouts (mq_attr / sigevent). Kept lane-local
 * so the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)      nr 13
 *   sys_rt_sigreturn()                                nr 15
 *   sys_clock_gettime(clk, ts)                        nr 228
 *   sys_mq_open(name, oflag, mode, attr)              nr 240
 *   sys_mq_unlink(name)                               nr 241
 *   sys_mq_timedsend(mqd, msg, len, prio, abs_tmo)    nr 242
 *   sys_mq_timedreceive(mqd, msg, len, prio*, abs_tmo) nr 243
 *   sys_mq_notify(mqd, sigevent*)                     nr 244
 *   sys_mq_getsetattr(mqd, new, old)                  nr 245
 *
 * struct mq_attr (uapi, 64 bytes): mq_flags / mq_maxmsg /
 * mq_msgsize / mq_curmsgs each a long, then four reserved longs.
 * Only maxmsg + msgsize are creation inputs (mq_open's attr);
 * mq_flags is the description's O_NONBLOCK bit.
 *
 * The notify record the kernel reads is its own 32-byte
 * sigevent: union sigval (8: sival_int @0) / sigev_signo @8 /
 * sigev_notify @12 / union { _tid @16 | {_function @16,
 * _attribute @24} }. SIGEV_SIGNAL=0 arms a one-shot signal on
 * the empty->nonempty transition; the delivered siginfo carries
 * si_code SI_MESGQ == -3.
 *
 * The kernel's rt_sigaction is 32 bytes: sa_handler @0,
 * sa_flags @8, sa_restorer @16, sa_mask @24 (one mask word);
 * sigsetsize 8. SA_SIGINFO selects the three-argument handler
 * (siginfo_t: si_signo @0, si_code @8). SA_RESTORER points the
 * sigframe return at user code issuing rt_sigreturn -- no libc
 * supplies one.
 */
#ifndef W25_MQ_UART_H
#define W25_MQ_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_rt_sigaction   13
#define W25_SYS_rt_sigreturn   15
#define W25_SYS_clock_gettime  228
#define W25_SYS_mq_open        240
#define W25_SYS_mq_unlink      241
#define W25_SYS_mq_timedsend   242
#define W25_SYS_mq_timedreceive 243
#define W25_SYS_mq_notify      244
#define W25_SYS_mq_getsetattr  245

#define W25_O_CREAT      00000100
#define W25_O_EXCL       00000200

#define W25_EAGAIN       11
#define W25_ENOENT       2
#define W25_ETIMEDOUT    110

#define W25_CLOCK_REALTIME  0
#define W25_CLOCK_MONOTONIC 1

#define W25_SIGEV_SIGNAL 0
#define W25_SIGUSR1      10
#define W25_SI_MESGQ     (-3)

#define W25_SA_SIGINFO   0x00000004ul
#define W25_SA_RESTORER  0x04000000ul

struct w25_mq_attr {
    long mq_flags;
    long mq_maxmsg;
    long mq_msgsize;
    long mq_curmsgs;
    long mq_reserved[4];
};

/* The kernel reads 32 bytes at these offsets; the buffer stays
 * 64 so either ABI bound reads the same fields. */
struct w25_sigevent {
    unsigned long w[8];
};

static long w25_rt_sigaction(int sig, unsigned long act[4],
                             unsigned long oact[4])
{
    return w25_sc4(W25_SYS_rt_sigaction, (unsigned long)sig,
                   (unsigned long)act, (unsigned long)oact, 8);
}

static long w25_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

static long w25_mq_open(const char *name, int oflag,
                        unsigned int mode, struct w25_mq_attr *attr)
{
    return w25_sc4(W25_SYS_mq_open, (unsigned long)name,
                   (unsigned long)oflag, (unsigned long)mode,
                   (unsigned long)attr);
}

static long w25_mq_unlink(const char *name)
{
    return w25_sc1(W25_SYS_mq_unlink, (unsigned long)name);
}

static long w25_mq_timedsend(int mqd, const char *msg,
                             unsigned long len, unsigned int prio,
                             struct w25_timespec *tmo)
{
    return w25_sc5(W25_SYS_mq_timedsend, (unsigned long)mqd,
                   (unsigned long)msg, len, (unsigned long)prio,
                   (unsigned long)tmo);
}

static long w25_mq_timedreceive(int mqd, char *msg,
                                unsigned long len, unsigned int *prio,
                                struct w25_timespec *tmo)
{
    return w25_sc5(W25_SYS_mq_timedreceive, (unsigned long)mqd,
                   (unsigned long)msg, len, (unsigned long)prio,
                   (unsigned long)tmo);
}

static long w25_mq_notify(int mqd, struct w25_sigevent *sev)
{
    return w25_sc2(W25_SYS_mq_notify, (unsigned long)mqd,
                   (unsigned long)sev);
}

static long w25_mq_getsetattr(int mqd, struct w25_mq_attr *n,
                              struct w25_mq_attr *o)
{
    return w25_sc3(W25_SYS_mq_getsetattr, (unsigned long)mqd,
                   (unsigned long)n, (unsigned long)o);
}

#endif /* W25_MQ_UART_H */
