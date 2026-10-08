/* w25-enosys-uart.h -- the beyond-table frontier door set over
 * the shared w25-proc-uart.h layer: syscall nrs 454..462, the
 * last numbers on the x86_64 table the 6.6 guest can never
 * answer (every one lands in the -ENOSYS family because the
 * door does not exist), plus the boundary probes nr 463 and
 * 0xffffffff and the getpid (nr 39) machinery-sanity door.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * WIRE-PREFIX DIVERGENCE (disclosed per the w25ss->w25hs
 * precedent): the dispatch prescribed the `w25ef` tag; that
 * prefix is w25-eventfd's live census surface (w25ef_* counters
 * + `w25ef <stage>` marks in vmm_smoke/src/linux_leg.rs), so
 * this lane rides `w25en` instead -- the persona marks, the
 * census arm/blob, the pin file, and this header all agree.
 *
 * x86_64 syscall numbers used here:
 *   sys_getpid()                                           nr 39
 *   sys_futex_wake(uaddr, flags, nr_wake, bitmask)          nr 454  (6.7)
 *   sys_futex_wait(uaddr, val, bitmask, flags, ts, clock)   nr 455  (6.7)
 *   sys_futex_requeue(ua1,flags,nr1,ua2,nr2,cmp)            nr 456  (6.7)
 *   sys_statmount(req, usize)                               nr 457  (6.8)
 *   sys_listmount(req, usize)                               nr 458  (6.8)
 *   sys_lsm_get_self_attr(attr, ctx, size, flags)           nr 459  (6.8)
 *   sys_lsm_set_self_attr(attr, ctx, size, flags)           nr 460  (6.8)
 *   sys_lsm_list_modules(ids, size, flags)                  nr 461  (6.8)
 *   sys_mseal(addr, len, flags)                             nr 462  (6.10)
 *   <unassigned on 6.13>                                    nr 463  boundary
 *   <out-of-range>                                          nr 0xffffffff
 *
 * Guest contract: Alpine 6.6.14-0-virt carries no table entry
 * past nr 453 -- the committed bzImage's greppable __x64_sys_*
 * name region shows none of the nine new names (futex_wake,
 * futex_wait, futex_requeue, statmount, listmount, the three
 * lsm_self_attr doors, mseal; kernel/logs/w25-enosys-frontier/
 * kallsyms-absence.log). A doorless nr is argument-blind: the
 * entry path stamps pt_regs.ax = -ENOSYS before any arg is
 * consulted, so each nr's valid-args / bogus-flags / null-ptr
 * triplet reads the same -38 verbatim.
 *
 * Host contract (6.8.0-1061-aws, kernel/logs/w25-enosys-
 * frontier/host-probe.log -- the live-family reference): nrs
 * 454-456 are live futex doors (-EINVAL on these arg tuples),
 * 457-458 live mount-api doors (-EINVAL valid / -EFAULT null),
 * 459-460 live lsm doors (-EINVAL), 461 live (-EFAULT), 462
 * still -ENOSYS (6.10), 463 and 0xffffffff -ENOSYS, getpid a
 * real pid.
 *
 * Errno surfaces the legs record verbatim: -EFAULT (14),
 * -EINVAL (22), -ENOSYS (38).
 */
#ifndef W25_ENOSYS_UART_H
#define W25_ENOSYS_UART_H

#include "w25-proc-uart.h"

/* Six-arg door for the frontier nrs (the frozen layer stops at
 * w25_sc5; the same shape the sibling lanes carry locally). */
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

#define W25EN_SYS_getpid             39
#define W25EN_SYS_futex_wake         454
#define W25EN_SYS_futex_wait         455
#define W25EN_SYS_futex_requeue      456
#define W25EN_SYS_statmount          457
#define W25EN_SYS_listmount          458
#define W25EN_SYS_lsm_get_self_attr  459
#define W25EN_SYS_lsm_set_self_attr  460
#define W25EN_SYS_lsm_list_modules   461
#define W25EN_SYS_mseal              462
#define W25EN_SYS_beyond_463         463
#define W25EN_SYS_beyond_ff          0xfffffffful

#define W25EN_EFAULT    14
#define W25EN_EINVAL    22
#define W25EN_ENOSYS    38

/* The raw six-arg door: every frontier nr takes this shape
 * regardless of its live-kernel prototype -- the argument-
 * blindness is the surface under test. */
static long w25en_door(unsigned long nr, unsigned long a,
                       unsigned long b, unsigned long c,
                       unsigned long d, unsigned long e,
                       unsigned long f)
{
    return w25_sc6(nr, a, b, c, d, e, f);
}

/* Signed decimal for negative-rc fields. */
static void w25en_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#endif /* W25_ENOSYS_UART_H */
