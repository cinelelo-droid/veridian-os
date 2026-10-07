/* w25-kcmp-uart.h -- the kcmp(2) door over the shared
 * w25-proc-uart.h layer (via the w25-pt-uart.h mid-layer for
 * the w25_scN wrappers and the clone/yield doors). Kept
 * lane-local so the pinned sibling headers stay byte-
 * identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_kcmp(pid1, pid2, type, idx1, idx2)          nr 312
 *   sys_epoll_create1(flags)                      nr 291
 *   sys_epoll_ctl(epfd, op, fd, event)            nr 233
 * The lane's open/read/write/pipe/dup2/close/fork/execve/
 * wait4 doors come from w25-proc-uart.h; clone/yield/exit
 * ride w25-pt-uart.h.
 *
 * The wire contract (uapi/linux/kcmp.h + kernel/kcmp.c,
 * host-probed on 6.8.0-1061-aws under a -nostdlib probe
 * BEFORE the guest run -- see kernel/logs/w25-kcmp/
 * host-probe.log):
 *   kcmp(pid1, pid2, type, idx1, idx2) compares kernel
 *   objects two tasks hold. type:
 *     0 KCMP_FILE     fd idx1 of pid1 vs fd idx2 of pid2 --
 *                     0 iff both land on the same struct file
 *     1 KCMP_VM       mm_struct
 *     2 KCMP_FILES    files_struct (descriptor table)
 *     3 KCMP_FS       fs_struct (root/cwd/umask)
 *     4 KCMP_SIGHAND  sighand_struct
 *     5 KCMP_IO       io_context (NULL == NULL -> 0)
 *     6 KCMP_SYSVSEM  sysvsem.undo_list (NULL == NULL -> 0)
 *     7 KCMP_EPOLL_TFD does pid1's fd idx1 sit inside pid2's
 *                     epoll fd? idx2 is NOT an fd here: it is
 *                     a caller-space POINTER to a
 *                     kcmp_epoll_slot { efd, tfd, toff } read
 *                     in pid2's table (see below).
 *   Verdicts: 0 same; 1/2 ordering-differ (the kernel
 *   obfuscates pointers, so the 1-vs-2 digit is per-boot
 *   unstable -- the wire asserts the >0 class, never the
 *   digit); -ESRCH a pid is dead; -EPERM ptrace check fails;
 *   -EBADF an fd index is not open in its task; -EINVAL the
 *   type is out of range or slot.efd is not an epoll fd;
 *   -ENOENT the epoll target (tfd,toff) is not registered;
 *   -EFAULT the idx2 slot pointer is not a readable user
 *   address; -ENOSYS the door is a stub.
 *   After a plain fork(): VM/FILES/FS/SIGHAND differ (>0)
 *   but IO/SYSVSEM are 0 (both sides NULL). After
 *   clone(CLONE_VM|CLONE_FILES|CLONE_FS|CLONE_SIGHAND|
 *   CLONE_IO|CLONE_SYSVSEM): all six are 0.
 *
 * The two families: the guest's Alpine 6.6.14-0-virt
 * kallsyms carries __x64_sys_kcmp + __x64_sys_epoll_create1
 * + __x64_sys_epoll_ctl -- the door is LIVE on both families'
 * kernels, so the live column is the expected wire. `dck`
 * still measures the door first and arms the `w25kp_eno`
 * -ENOSYS fork flag, so the wire stays the honest measured
 * truth on either family.
 *
 * US-ASCII only.
 */
#ifndef W25_KCMP_UART_H
#define W25_KCMP_UART_H

#include "w25-pt-uart.h"

#define W25KP_SYS_kcmp          312
#define W25KP_SYS_epoll_create1 291
#define W25KP_SYS_epoll_ctl     233

/* kcmp type tags (uapi/linux/kcmp.h). */
#define W25KP_KCMP_FILE      0
#define W25KP_KCMP_VM        1
#define W25KP_KCMP_FILES     2
#define W25KP_KCMP_FS        3
#define W25KP_KCMP_SIGHAND   4
#define W25KP_KCMP_IO        5
#define W25KP_KCMP_SYSVSEM   6
#define W25KP_KCMP_EPOLL_TFD 7

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -ENOENT/-ESRCH/-EBADF/-EFAULT/
 * -EINVAL/-ENOSYS print as -2/-3/-9/-14/-22/-38). */
#define W25KP_ENOENT   2
#define W25KP_ESRCH    3
#define W25KP_EBADF    9
#define W25KP_EFAULT   14
#define W25KP_EINVAL   22
#define W25KP_ENOSYS   38

/* epoll door bits (uapi/linux/eventpoll.h). */
#define W25KP_EPOLL_CTL_ADD 1
#define W25KP_EPOLLIN       0x001U

/* clone(2) flag the sibling arm adds to the pt mid-layer's
 * set: CLONE_IO shares the io_context object. */
#define W25KP_CLONE_IO 0x80000000UL

/* The KCMP_EPOLL_TFD argument block: idx2 carries a caller-
 * space pointer to this 12-byte record; efd/tfd index pid2's
 * descriptor table, toff picks among equal-numbered targets. */
struct w25kp_epoll_slot {
    unsigned int efd;
    unsigned int tfd;
    unsigned int toff;
};

/* epoll_ctl's event record (x86_64 packs it to 12 bytes). */
struct w25kp_epoll_event {
    unsigned int events;
    unsigned long long data;
} __attribute__((packed));

/* The five-argument door: pid1 rdi, pid2 rsi, type rdx,
 * idx1 r10, idx2 r8. */
static long w25kp_kcmp(long p1, long p2, long type,
                       unsigned long i1, unsigned long i2)
{
    return w25_sc5(W25KP_SYS_kcmp, (unsigned long)p1,
                   (unsigned long)p2, (unsigned long)type,
                   i1, i2);
}

static long w25kp_epoll_create1(int flags)
{
    return w25_sc1(W25KP_SYS_epoll_create1, (unsigned long)flags);
}

static long w25kp_epoll_ctl(int efd, int op, int fd,
                            struct w25kp_epoll_event *ev)
{
    return w25_sc4(W25KP_SYS_epoll_ctl, (unsigned long)efd,
                   (unsigned long)op, (unsigned long)fd,
                   (unsigned long)ev);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. Same shape the close_range sibling carries. */
static void w25kp_i64(struct w25_ln *l, long v)
{
    char b[24];
    int i = 0, neg = 0;
    unsigned long u;
    if (v < 0) {
        neg = 1;
        u = (unsigned long)(-(v + 1)) + 1;
    } else {
        u = (unsigned long)v;
    }
    do {
        b[i++] = (char)('0' + (u % 10));
        u /= 10;
    } while (u);
    if (neg)
        w25_ln_str(l, "-");
    while (i) {
        char c[2] = { b[--i], 0 };
        w25_ln_str(l, c);
    }
}

#endif /* W25_KCMP_UART_H */
