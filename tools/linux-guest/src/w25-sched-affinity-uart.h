/* w25-sched-affinity-uart.h -- the w25-sched-affinity lane's
 * door-local syscalls + uapi payloads, on top of the shared
 * w25-proc-uart.h COM1/raw-syscall base. The doors under
 * measurement (x86_64 table order, the 6.6.14 payload):
 * 203 sched_setaffinity, 204 sched_getaffinity; the fixture
 * door 105 setuid (the unprivileged child's uid drop that
 * makes the -EPERM refusal reachable).
 *
 * The affinity contract this lane measures, probed against
 * the host kernel first (6.8.0-1061-aws) so every guest
 * verdict has a second independent implementation's
 * reading behind it:
 *
 *   - getaffinity(pid, cpusetsize, mask) returns the
 *     kernel's cpumask_size() in bytes (32 on the guest
 *     build, 8 on the host build) and writes EXACTLY that
 *     many bytes -- an oversized userspace buffer keeps
 *     its tail sentinel. cpusetsize < the kernel's own
 *     size is -EINVAL, so the undersized bound differs
 *     per kernel build and must be stated per kernel.
 *   - setaffinity(pid, cpusetsize, mask) intersects the
 *     request with the task's allowed set: an EMPTY
 *     intersect is -EINVAL (all-empty mask, or only
 *     not-possible cpus), a NON-empty intersect succeeds
 *     and the mask silently narrows to the allowed part.
 *   - Permission rule: sched_setaffinity on ANOTHER uid's
 *     task is -EPERM without CAP_SYS_NICE, while
 *     sched_getaffinity on that same task stays readable
 *     (the get door carries no cred check).
 *   - ESRCH on a reaped pid, EFAULT on a bad user pointer.
 *   - Fork inheritance: the child's allowed mask equals
 *     the parent's at fork time.
 */
#ifndef W25_SCHED_AFFINITY_UART_H
#define W25_SCHED_AFFINITY_UART_H

#include "w25-proc-uart.h"

#define W25SA_SYS_setuid             105
#define W25SA_SYS_sched_setaffinity  203
#define W25SA_SYS_sched_getaffinity  204

/* Userspace cpuset the doors move: 128 bytes = 1024 cpus --
 * comfortably oversized for both kernels measured (guest
 * cpumask_size 32, host 8) so the copy-bound legs can watch
 * the tail sentinel survive. */
struct w25sa_cpuset {
    unsigned long w[16];
};
#define W25SA_SET_BYTES 128

static long w25sa_setaffinity(long pid, unsigned long len,
                            const struct w25sa_cpuset *m)
{
    return w25_sc3(W25SA_SYS_sched_setaffinity,
                   (unsigned long)pid, len, (unsigned long)m);
}

static long w25sa_getaffinity(long pid, unsigned long len,
                            struct w25sa_cpuset *m)
{
    return w25_sc3(W25SA_SYS_sched_getaffinity,
                   (unsigned long)pid, len, (unsigned long)m);
}

static long w25sa_setuid(unsigned long uid)
{
    return w25_sc1(W25SA_SYS_setuid, uid);
}

/* Zero the whole userspace set -- the popcount/comparator
 * below read all sixteen words, so a call must always see
 * a fully-defined buffer. */
static void w25sa_zero(struct w25sa_cpuset *m)
{
    int i;
    for (i = 0; i < 16; i++)
        m->w[i] = 0;
}

/* Population count over the full userspace set; with the
 * buffer zeroed before the call, words past the kernel's
 * copy bound stay zero and add nothing. */
static unsigned long w25sa_popcount(const struct w25sa_cpuset *m)
{
    unsigned long n = 0;
    int i, b;
    for (i = 0; i < 16; i++) {
        unsigned long w = m->w[i];
        for (b = 0; b < 64; b++) {
            n += w & 1;
            w >>= 1;
        }
    }
    return n;
}

/* Whole-buffer equality; honest only on zeroed buffers. */
static int w25sa_eq(const struct w25sa_cpuset *a,
                    const struct w25sa_cpuset *b)
{
    int i;
    for (i = 0; i < 16; i++)
        if (a->w[i] != b->w[i])
            return 0;
    return 1;
}

/* Field printers -- lane-local mirrors of the family's
 * i64/u32/hex emitters so each lane's door machinery pins
 * stay independent (the w25tx precedent). */
static void w25sa_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

/* One u64 as sixteen lowercase hex digits -- the mask's
 * word0 printed verbatim (0000000000000001 reads off the
 * page as "cpu0 and nothing else"). */
static void w25sa_hex16(struct w25_ln *l, unsigned long v)
{
    char b[17];
    int i;
    static const char h[] = "0123456789abcdef";
    for (i = 15; i >= 0; i--) {
        b[i] = h[v & 15];
        v >>= 4;
    }
    b[16] = 0;
    w25_ln_str(l, b);
}
#endif
