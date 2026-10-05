/* w25-sched-uart.h -- the w25-sched persona's lane-local door:
 * the POSIX scheduling syscalls (getscheduler/setscheduler,
 * getparam/setparam, the priority bounds, yield, the affinity
 * pair, get/setpriority, rr_get_interval) plus the lane-local
 * emit helpers. Syscall numbers re-checked against the x86_64
 * uapi table (arch/x86/entry/syscalls/syscall_64.h of the
 * 6.6.14 payload): 24 sched_yield, 140 getpriority,
 * 141 setpriority, 142 sched_setparam, 143 sched_getparam,
 * 144 sched_setscheduler, 145 sched_getscheduler,
 * 146 sched_get_priority_max, 147 sched_get_priority_min,
 * 148 sched_rr_get_interval, 203 sched_setaffinity,
 * 204 sched_getaffinity. (The lane brief's list 24/127/140-149/
 * 203/204 carries two entries that name non-sched doors on
 * x86_64: 127 = rt_sigpending, 149 = mlock; neither is a
 * scheduling syscall -- the verified set above is what this
 * persona exercises.)
 *
 * Marks: `w25sd` (parent, counted), `w25sy` (yield child,
 * counted), `w25nz` (hush, uncounted). The brief's
 * w25sc_/w25sx_ names collide with the frozen w25-sysv-shm /
 * w25-sysv-sem child-mark prefixes already counted at tip, so
 * this lane runs fresh suffixes (the w25-memfd-seal
 * precedent).
 */
#ifndef W25_SCHED_UART_H
#define W25_SCHED_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_sched_yield            24
#define W25_SYS_getpriority            140
#define W25_SYS_setpriority            141
#define W25_SYS_sched_setparam         142
#define W25_SYS_sched_getparam         143
#define W25_SYS_sched_setscheduler     144
#define W25_SYS_sched_getscheduler     145
#define W25_SYS_sched_get_priority_max 146
#define W25_SYS_sched_get_priority_min 147
#define W25_SYS_sched_rr_get_interval  148
#define W25_SYS_sched_setaffinity      203
#define W25_SYS_sched_getaffinity      204

/* uapi/linux/sched.h policy numbers. */
#define W25_SCHED_OTHER    0
#define W25_SCHED_FIFO     1
#define W25_SCHED_RR       2
#define W25_SCHED_BATCH    3
/* 4 = SCHED_ISO (never implemented) */
#define W25_SCHED_IDLE     5
#define W25_SCHED_DEADLINE 6

/* uapi/linux/resource.h which selector. */
#define W25_PRIO_PROCESS 0

#define W25_EPERM  1
#define W25_ESRCH  3
#define W25_EINVAL 22
#define W25_ECHILD 10

/* uapi sched_setparam/sched_getparam payload (the legacy
 * sched_param door -- sched_attr {size,...} is the 314/315
 * pair, not these numbers). */
struct w25_sched_param {
    int sched_priority;
};

/* cpu_set_t is a fixed 1024-bit uapi bitmap: 128 bytes, cpu i
 * lives in word (i/64) bit (i%64). The raw syscalls copy
 * min(len, cpumask_size()) bytes, so the buffer only has to be
 * at least the kernel's cpumask_size(). */
#define W25_CPUSET_BYTES 128
struct w25_cpuset {
    unsigned char b[W25_CPUSET_BYTES];
};

static long w25_sched_yield(void)
{
    return w25_sc0(W25_SYS_sched_yield);
}

static long w25_sched_getscheduler(long pid)
{
    return w25_sc1(W25_SYS_sched_getscheduler, (unsigned long)pid);
}

static long w25_sched_getparam(long pid, struct w25_sched_param *p)
{
    return w25_sc2(W25_SYS_sched_getparam, (unsigned long)pid,
                   (unsigned long)p);
}

static long w25_sched_setparam(long pid, const struct w25_sched_param *p)
{
    return w25_sc2(W25_SYS_sched_setparam, (unsigned long)pid,
                   (unsigned long)p);
}

static long w25_sched_setscheduler(long pid, long pol,
                                   const struct w25_sched_param *p)
{
    return w25_sc3(W25_SYS_sched_setscheduler, (unsigned long)pid,
                   (unsigned long)pol, (unsigned long)p);
}

static long w25_sched_prio_max(long pol)
{
    return w25_sc1(W25_SYS_sched_get_priority_max, (unsigned long)pol);
}

static long w25_sched_prio_min(long pol)
{
    return w25_sc1(W25_SYS_sched_get_priority_min, (unsigned long)pol);
}

static long w25_sched_rr_interval(long pid, struct w25_timespec *ts)
{
    return w25_sc2(W25_SYS_sched_rr_get_interval, (unsigned long)pid,
                   (unsigned long)ts);
}

static long w25_sched_setaffinity(long pid, unsigned long len,
                                  const struct w25_cpuset *m)
{
    return w25_sc3(W25_SYS_sched_setaffinity, (unsigned long)pid,
                   len, (unsigned long)m);
}

static long w25_sched_getaffinity(long pid, unsigned long len,
                                  struct w25_cpuset *m)
{
    return w25_sc3(W25_SYS_sched_getaffinity, (unsigned long)pid,
                   len, (unsigned long)m);
}

/* The raw getpriority door returns nice_to_rlimit(task_nice) --
 * 20 - nice, in [1,40] -- so a negative nice can never alias an
 * errno return (kernel/sys.c "Ugh" comment). Callers print the
 * raw value verbatim and derive nice as 20 - ret. */
static long w25_getpriority(long which, long who)
{
    return w25_sc2(W25_SYS_getpriority, (unsigned long)which,
                   (unsigned long)who);
}

static long w25_setpriority(long which, long who, long niceval)
{
    return w25_sc3(W25_SYS_setpriority, (unsigned long)which,
                   (unsigned long)who, (unsigned long)niceval);
}

/* Signed decimal for the errno read-outs: the -EPERM/-EINVAL
 * bounds ARE the evidence, so they print verbatim. */
static void sd_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* 16-digit lowercase hex for the affinity mask's first u64 --
 * the cpu bitmap prints verbatim, not as a claim. */
static void sd_ln_hex64(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

static unsigned long sd_mask_word0(const struct w25_cpuset *m)
{
    unsigned long w = 0;
    int i;
    for (i = 0; i < 8; i++)
        w |= (unsigned long)m->b[i] << (8 * i);
    return w;
}

static unsigned long sd_mask_pop(const struct w25_cpuset *m)
{
    unsigned long n = 0;
    int i;
    for (i = 0; i < W25_CPUSET_BYTES; i++) {
        unsigned char x = m->b[i];
        while (x) {
            n += x & 1;
            x >>= 1;
        }
    }
    return n;
}

#endif /* W25_SCHED_UART_H */
