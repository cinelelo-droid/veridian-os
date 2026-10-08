/* w25-futex-waitv-uart.h -- the futex_waitv vector door over the
 * shared w25-proc-uart.h + w25-pt-uart.h layers: the lane-local
 * extras the w25-futex-waitv persona needs (the 5-arg waitv call
 * itself, CLOCK_MONOTONIC reads for the absolute-timeout legs, the
 * kill/tgkill signal doors for the -EINTR leg, the rt_sigaction
 * handler arm, and the signed-decimal line field for negative
 * rcs). Including the pt door reuses its proven clone/mmap/gettid
 * machinery -- the pinned headers stay byte-identical.
 *
 * x86_64 syscall numbers added here:
 *   sys_futex_waitv(waiters, nr, flags, timeout, clockid)  nr 449
 *   sys_clock_gettime(clk, ts)                             nr 228
 *   sys_tgkill(tgid, tid, sig)                             nr 234
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)           nr 13
 *
 * futex_waitv(2) (since 5.16): wait on a vector of futex words;
 * each struct futex_waitv { u64 val; u64 uaddr; u32 flags;
 * u32 __reserved; }. Measured on this box's 6.8.0-1061-aws (see
 * kernel/logs/w25-futex-waitv/host-probe.log):
 *   - waiter.flags is REQUIRED: FUTEX_32 (2) alone or OR'd with
 *     FUTEX_PRIVATE_FLAG (128); every other bits -> -EINVAL,
 *     __reserved must be 0 -> -EINVAL otherwise.
 *   - nr in [1,128]; waiters NULL or nr out of range -> -EINVAL.
 *     A PROT_NONE/wild waiters pointer -> -EFAULT; a wild or
 *     misaligned uaddr INSIDE the vector -> -EINVAL.
 *   - syscall flags must be 0 -> -EINVAL otherwise.
 *   - clockid is validated ONLY when timeout != NULL; the
 *     accepted set is {CLOCK_REALTIME=0, CLOCK_MONOTONIC=1},
 *     anything else -> -EINVAL. With timeout NULL the clock arg
 *     is unchecked.
 *   - timeout is ABSOLUTE on the given clock (contrast with
 *     FUTEX_WAIT's relative timespec); a past timeout returns
 *     -ETIMEDOUT instantly, a negative one -EINVAL.
 *   - success returns the woken waiter's 0-based index.
 *
 * HOST-BOX NOTE (host-probe.log): this box passes futex(202)
 * verbatim -- an earlier probe's ops-{0,1} swap read was its
 * own inverted WAIT/WAKE table. The persona emits the true
 * FUTEX_WAKE=1 on every surface; futex_waitv (449) needs no
 * compensation anywhere.
 */
#ifndef W25_FUTEX_WAITV_UART_H
#define W25_FUTEX_WAITV_UART_H

#include "w25-pt-uart.h"

#define W25FV_SYS_futex_waitv   449
#define W25FV_SYS_clock_gettime 228
#define W25FV_SYS_tgkill        234
#define W25FV_SYS_rt_sigaction  13
#define W25FV_SYS_rt_sigreturn  15
#define W25FV_SYS_futex         202

#define W25FV_CLOCK_REALTIME  0
#define W25FV_CLOCK_MONOTONIC 1

#define W25FV_FUTEX_32   2
#define W25FV_FUTEX_PRIV 128
#define W25FV_MAX_WAITV  128

#define W25FV_PROT_NONE 0
#define W25FV_SA_RESTORER 0x04000000ul

/* errno magnitudes the legs match on (rcs ride the
 * negative-return convention). */
#define W25FV_EINTR      4
#define W25FV_EAGAIN     11
#define W25FV_EFAULT     14
#define W25FV_EINVAL     22
#define W25FV_ENOSYS     38
#define W25FV_ETIMEDOUT  110

/* The wake-door op the kernel must receive: true FUTEX_WAKE
 * = 1 on every surface. (An earlier probe read an interposer
 * swap on this dev box's futex(202) ops {0,1}; re-derivation
 * against the real constants -- WAIT=0, WAKE=1 -- shows the
 * box is NORMAL: emit-1 returns a wake count, emit-0 returns
 * -EAGAIN as a mismatched WAIT. The "flip" was the probe's own
 * inverted constant table, which is why the compensating
 * emission happened to emit the true door.) */
#define W25FV_WAKE_OP 1

/* struct futex_waitv -- u64 val, u64 uaddr, u32 flags,
 * u32 __reserved. */
struct w25fv_waiter {
    unsigned long val;
    unsigned long uaddr;
    unsigned int flags;
    unsigned int reserved;
};

/* kernel sigaction for x86_64 rt_sigaction: handler, flags,
 * restorer, mask -- 32 bytes. */
struct w25fv_ksa {
    void (*handler)(int);
    unsigned long flags;
    void (*restorer)(void);
    unsigned long mask;
};

static long w25fv_waitv(const struct w25fv_waiter *waiters,
                        unsigned long nr, unsigned long flags,
                        const struct w25_timespec *timeout,
                        unsigned long clockid)
{
    return w25_sc5(W25FV_SYS_futex_waitv, (unsigned long)waiters,
                   nr, flags, (unsigned long)timeout,
                   (unsigned long)clockid);
}

static long w25fv_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25FV_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

static long w25fv_tgkill(long tgid, long tid, long sig)
{
    return w25_sc3(W25FV_SYS_tgkill, (unsigned long)tgid,
                   (unsigned long)tid, (unsigned long)sig);
}

static long w25fv_sigaction(long sig, const struct w25fv_ksa *act,
                            struct w25fv_ksa *oact)
{
    /* kernel x86_64 requires sigsetsize == sizeof(sigset_t) = 8 */
    return w25_sc4(W25FV_SYS_rt_sigaction, (unsigned long)sig,
                   (unsigned long)act, (unsigned long)oact, 8);
}

/* x86-64 requires SA_RESTORER: without it __setup_rt_frame fails
 * outright (there is no vDSO fallback restorer on this ISA) and
 * the pending signal kills the task with an SI_KERNEL SIGSEGV.
 * The trampoline issues rt_sigreturn (15); a plain handler `ret`
 * lands here, so it must be real code. */
static void w25fv_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

/* Plain-futex wake door (nr 202, arg4 pinned NULL so r10 never
 * carries last-call garbage -- the pt door's recorded hazard). */
static long w25fv_wake(int *uaddr, int val)
{
    return w25_sc4(W25FV_SYS_futex, (unsigned long)uaddr,
                   W25FV_WAKE_OP, (unsigned long)val, 0);
}

/* Signed-decimal field printer: waitv rcs are negative on
 * refusal paths (-EINVAL/-EFAULT/-ETIMEDOUT), and the ledger
 * records them verbatim -- the shared w25_ln_u32 helper would
 * print the unsigned wrap. Same shape the w25-futex door
 * carries. */
static void w25fv_ln_i64(struct w25_ln *l, long v)
{
    unsigned long u;
    if (v < 0) {
        if (l->n < W25_LN_MAX - 2)
            l->b[l->n++] = '-';
        u = (unsigned long)(-v);
    } else {
        u = (unsigned long)v;
    }
    w25_ln_u32(l, u);
}

#endif /* W25_FUTEX_WAITV_UART_H */
