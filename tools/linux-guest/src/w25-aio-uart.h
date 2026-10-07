/* w25-aio-uart.h -- lane-local syscall door for the w25-aio
 * /init persona. Syscall numbers + the libaio-era uapi layouts
 * re-checked against x86_64 asm/unistd_64.h + uapi/linux/
 * aio_abi.h on this box:
 *   io_setup    206
 *   io_destroy  207
 *   io_getevents 208
 *   io_submit   209
 *   io_cancel   210
 * (the brief's nr list had submit/cancel/getevents permuted;
 * the x86_64 table + strace decode on this box are the
 * authority -- probe wins over sketch.)
 *   kill 62 / pipe 22 (frozen header)
 * struct iocb = 64B; struct io_event = 32B; io_submit takes an
 * array of iocb POINTERS (the classic ABI quirk -- not a flat
 * struct array). Classic AIO is disjoint from the io_uring
 * family the w25-io-uring lane already measured.
 */
#ifndef W25_AIO_UART_H
#define W25_AIO_UART_H

#include "w25-proc-uart.h"

#define W25AO_SYS_pread64      17
#define W25AO_SYS_kill         62
#define W25AO_SYS_io_setup    206
#define W25AO_SYS_io_destroy  207
#define W25AO_SYS_io_getevents 208
#define W25AO_SYS_io_submit   209
#define W25AO_SYS_io_cancel   210

#define W25AO_O_CREAT 00000100
#define W25AO_O_TRUNC 00001000

/* errno magnitudes the verdicts print verbatim. */
#define W25AO_EPERM        1
#define W25AO_ENOENT       2
#define W25AO_EBADF        9
#define W25AO_EAGAIN      11
#define W25AO_ENOMEM      12
#define W25AO_EFAULT      14
#define W25AO_EINVAL      22
#define W25AO_ENOSYS      38
#define W25AO_EOPNOTSUPP  95
#define W25AO_EINPROGRESS 115
#define W25AO_ECANCELED   125

/* iocb opcodes (uapi/linux/aio_abi.h) -- IOCB_CMD_NOOP(6) exists
 * in the enum but the 6.8 submit door refuses it -EINVAL;
 * measured host-side before authoring. */
#define W25AO_CMD_PREAD   0
#define W25AO_CMD_PWRITE  1
#define W25AO_CMD_FSYNC   2
#define W25AO_CMD_FDSYNC  3
#define W25AO_CMD_POLL    5
#define W25AO_CMD_NOOP    6
#define W25AO_CMD_PREADV  7
#define W25AO_CMD_PWRITEV 8

/* poll mask bits for the IOCB_CMD_POLL events field. */
#define W25AO_POLLIN     0x0001
#define W25AO_POLLRDNORM 0x0040

struct w25ao_iocb {
    unsigned long long aio_data;     /* 0  */
    unsigned int       aio_key;      /* 8  (kernel-set req#) */
    unsigned int       aio_rw_flags; /* 12 */
    unsigned short     aio_lio_opcode;/* 16 */
    short              aio_reqprio;  /* 18 */
    unsigned int       aio_fildes;   /* 20 */
    unsigned long long aio_buf;      /* 24 */
    unsigned long long aio_nbytes;   /* 32 */
    long long          aio_offset;   /* 40 */
    unsigned long long aio_reserved2;/* 48 */
    unsigned int       aio_flags;    /* 56 */
    unsigned int       aio_resfd;    /* 60 */
} __attribute__((packed));           /* 64 bytes */

struct w25ao_io_event {
    unsigned long long data;         /* 0  the iocb's aio_data */
    unsigned long long obj;          /* 8  the iocb's address */
    long long          res;          /* 16 result */
    long long          res2;         /* 24 secondary */
} __attribute__((packed));           /* 32 bytes */

struct w25ao_iovec {
    void          *iov_base;
    unsigned long  iov_len;
};

static long w25ao_pread64(int fd, void *buf, unsigned long len,
                          unsigned long off)
{
    return w25_sc4(W25AO_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, len, off);
}

static long w25ao_kill(int pid, int sig)
{
    return w25_sc2(W25AO_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

static long w25ao_io_setup(unsigned int nr, unsigned long *ctxp)
{
    return w25_sc2(W25AO_SYS_io_setup, nr, (unsigned long)ctxp);
}

static long w25ao_io_destroy(unsigned long ctx)
{
    return w25_sc1(W25AO_SYS_io_destroy, ctx);
}

static long w25ao_io_submit(unsigned long ctx, long nr,
                            struct w25ao_iocb **iocbpp)
{
    return w25_sc3(W25AO_SYS_io_submit, ctx, (unsigned long)nr,
                   (unsigned long)iocbpp);
}

static long w25ao_io_cancel(unsigned long ctx, struct w25ao_iocb *iocb,
                            struct w25ao_io_event *ev)
{
    return w25_sc3(W25AO_SYS_io_cancel, ctx, (unsigned long)iocb,
                   (unsigned long)ev);
}

static long w25ao_io_getevents(unsigned long ctx, long min, long nr,
                               struct w25ao_io_event *ev,
                               struct w25_timespec *ts)
{
    return w25_sc5(W25AO_SYS_io_getevents, ctx, min, nr,
                   (unsigned long)ev, (unsigned long)ts);
}

static void w25ao_memset(void *d, unsigned char c, unsigned long n)
{
    unsigned char *p = (unsigned char *)d;
    unsigned long i;
    for (i = 0; i < n; i++)
        p[i] = c;
}

static int w25ao_memcmp(const void *a, const void *b, unsigned long n)
{
    const unsigned char *x = (const unsigned char *)a;
    const unsigned char *y = (const unsigned char *)b;
    unsigned long i;
    for (i = 0; i < n; i++) {
        if (x[i] != y[i])
            return 1;
    }
    return 0;
}

#endif /* W25_AIO_UART_H */
