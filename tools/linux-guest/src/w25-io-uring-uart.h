/* w25-io-uring-uart.h -- lane-local syscall door for the w25-io-uring
 * /init persona. Syscall numbers + io_uring uapi layouts re-checked
 * against x86_64 asm/unistd_64.h + uapi/linux/io_uring.h on this box:
 *   io_uring_setup    425
 *   io_uring_enter    426
 *   io_uring_register 427
 *   mmap 9 / munmap 11 / pread64 17 / kill 62
 * io_uring_params = 120B (sq_off at byte 40, cq_off at byte 80);
 * io_uring_sqe = 64B; io_uring_cqe = 16B.
 */
#ifndef W25_IO_URING_UART_H
#define W25_IO_URING_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_mmap              9
#define W25_SYS_munmap           11
#define W25_SYS_pread64          17
#define W25_SYS_kill             62
#define W25_SYS_io_uring_setup  425
#define W25_SYS_io_uring_enter  426
#define W25_SYS_io_uring_reg    427

#define W25_PROT_READ    0x1
#define W25_PROT_WRITE   0x2
#define W25_PROT_RW      0x3
#define W25_MAP_SHARED   0x01
#define W25_MAP_POPULATE 0x8000

#define W25_EBADF       9
#define W25_ENOMEM     12
#define W25_EINVAL     22
#define W25_ENOSYS     38
#define W25_EOPNOTSUPP 95

/* mmap magic offsets (uapi/linux/io_uring.h) */
#define W25_IU_OFF_SQ_RING 0x00000000ULL
#define W25_IU_OFF_CQ_RING 0x08000000ULL
#define W25_IU_OFF_SQES    0x10000000ULL

/* io_uring_enter flags */
#define W25_IU_ENTER_GETEVENTS 0x1

/* io_uring_params->features */
#define W25_IU_FEAT_SINGLE_MMAP 0x1

/* sqe opcodes (only the ones this persona submits) */
#define W25_IU_OP_NOP  0
#define W25_IU_OP_READ 22

/* io_uring_register opcodes */
#define W25_IU_REG_BUFFERS 0

/* io_uring_params, 120 bytes, field offsets from uapi. The persona
 * never hardcodes ring offsets -- every pointer into the rings is
 * derived from the params the kernel itself wrote. */
struct w25_iu_params {
    unsigned int  sq_entries;    /* 0  */
    unsigned int  cq_entries;    /* 4  */
    unsigned int  flags;         /* 8  */
    unsigned int  sq_thread_cpu; /* 12 */
    unsigned int  sq_thread_idle;/* 16 */
    unsigned int  features;      /* 20 */
    unsigned int  wq_fd;         /* 24 */
    unsigned int  resv[3];       /* 28 */
    struct {                     /* 40 */
        unsigned int head;         /* 40 */
        unsigned int tail;         /* 44 */
        unsigned int ring_mask;    /* 48 */
        unsigned int ring_entries; /* 52 */
        unsigned int flags;        /* 56 */
        unsigned int dropped;      /* 60 */
        unsigned int array;        /* 64 */
        unsigned int resv1;        /* 68 */
        unsigned long long resv2;  /* 72 */
    } sq_off;
    struct {                     /* 80 */
        unsigned int head;         /* 80 */
        unsigned int tail;         /* 84 */
        unsigned int ring_mask;    /* 88 */
        unsigned int ring_entries; /* 92 */
        unsigned int overflow;     /* 96 */
        unsigned int cqes;         /* 100 */
        unsigned int flags;        /* 104 */
        unsigned int resv1;        /* 108 */
        unsigned long long resv2;  /* 112 */
    } cq_off;
};

/* io_uring_sqe, 64 bytes. */
struct w25_iu_sqe {
    unsigned char      opcode;     /* 0  */
    unsigned char      flags;      /* 1  */
    unsigned short     ioprio;     /* 2  */
    int                fd;         /* 4  */
    unsigned long long off;        /* 8  */
    unsigned long long addr;       /* 16 */
    unsigned int       len;        /* 24 */
    unsigned int       rw_flags;   /* 28 */
    unsigned long long user_data;  /* 32 */
    unsigned short     buf_index;  /* 40 */
    unsigned short     personality;/* 42 */
    int                splice_fd_in;/* 44 */
    unsigned long long pad2[2];    /* 48 */
};

/* io_uring_cqe, 16 bytes. */
struct w25_iu_cqe {
    unsigned long long user_data;  /* 0 */
    int                res;        /* 8 */
    unsigned int       flags;      /* 12 */
};

struct w25_iovec {
    void          *iov_base;
    unsigned long  iov_len;
};

static inline long w25_sc6(long nr, unsigned long a1,
                           unsigned long a2, unsigned long a3,
                           unsigned long a4, unsigned long a5,
                           unsigned long a6)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    register unsigned long r6 __asm__("r9") = a6;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5),
                                       "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

static long w25_mmap(unsigned long addr, unsigned long len,
                     int prot, int flags, int fd, unsigned long off)
{
    return w25_sc6(W25_SYS_mmap, addr, len, (unsigned long)prot,
                   (unsigned long)flags, (unsigned long)fd, off);
}

static long w25_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25_SYS_munmap, addr, len);
}

static long w25_pread64(int fd, void *buf, unsigned long len,
                        unsigned long off)
{
    return w25_sc4(W25_SYS_pread64, (unsigned long)fd,
                   (unsigned long)buf, len, off);
}

static long w25_kill(int pid, int sig)
{
    return w25_sc2(W25_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

static long w25_iu_setup(unsigned int entries,
                         struct w25_iu_params *p)
{
    return w25_sc2(W25_SYS_io_uring_setup, entries,
                   (unsigned long)p);
}

static long w25_iu_enter(int fd, unsigned int to_submit,
                         unsigned int min_complete, unsigned int flags)
{
    return w25_sc5(W25_SYS_io_uring_enter, (unsigned long)fd,
                   to_submit, min_complete, flags, 0);
}

static long w25_iu_register(int fd, unsigned int opcode,
                            const void *arg, unsigned int nr_args)
{
    return w25_sc4(W25_SYS_io_uring_reg, (unsigned long)fd, opcode,
                   (unsigned long)arg, nr_args);
}

static void w25_barrier(void)
{
    __sync_synchronize();
}

static void w25_memset(void *d, unsigned char c, unsigned long n)
{
    unsigned char *p = (unsigned char *)d;
    unsigned long i;
    for (i = 0; i < n; i++)
        p[i] = c;
}

static int w25_memcmp(const void *a, const void *b, unsigned long n)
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

#endif
