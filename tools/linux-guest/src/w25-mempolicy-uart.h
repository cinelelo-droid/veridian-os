/* w25-mempolicy-uart.h -- the mbind(2)/set_mempolicy(2)/
 * get_mempolicy(2) door over the shared w25-proc-uart.h layer
 * (via the w25-pt-uart.h mid-layer for the w25_scN wrappers and
 * the mmap/clone doors). Kept lane-local so the pinned sibling
 * headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mbind(addr, len, mode, nodemask, maxnode, flags)
 *                                              nr 237
 *   sys_set_mempolicy(mode, nodemask, maxnode)   nr 238
 *   sys_get_mempolicy(pol, nmask, maxnode, addr, flags)
 *                                              nr 239
 * The lane's mmap ride (nr 9) + munmap (nr 11) + fork/wait4/
 * pipe come from w25-pt-uart.h / w25-proc-uart.h.
 *
 * The wire contract (uapi/linux/mempolicy.h + mm/mempolicy.c,
 * 6.8.0-1061-aws host-probed under a -nostdlib probe BEFORE
 * the guest run -- see kernel/logs/w25-mempolicy/
 * host-probe.log):
 *   nodemask is an unsigned-long array pointer and maxnode is
 *   in BITS; the kernel's get_nodes() decrements maxnode
 *   first, so the effective window is [0, maxnode-1) -- a
 *   maxnode=1 call reads zero bits (a BIND over it is the
 *   empty-mask -EINVAL, and MEMS_ALLOWED writes nothing).
 *   modes: MPOL_DEFAULT=0 MPOL_PREFERRED=1 MPOL_BIND=2
 *   MPOL_INTERLEAVE=3 MPOL_LOCAL=4 MPOL_PREFERRED_MANY=5
 *   (>= MPOL_MAX=6 is -EINVAL), OR'd
 *   with the legal mode flags MPOL_F_STATIC_NODES (1<<15) /
 *   MPOL_F_RELATIVE_NODES (1<<14) / MPOL_F_NUMA_BALANCING
 *   (1<<13) -- any other high bit is -EINVAL.
 *   get_mempolicy flags: MPOL_F_NODE (return the node id
 *   instead of the mode -- refused -EINVAL without F_ADDR),
 *   MPOL_F_ADDR (walk the vma at addr -- unmapped is
 *   -EFAULT), MPOL_F_MEMS_ALLOWED (write the allowed mask;
 *   F_ADDR+MEMS_ALLOWED together are -EINVAL, and policy/
 *   nmask are each independently optional -- NULL means skip
 *   that store). MEMS_ALLOWED writes only
 *   ceil((maxnode-1)/64) ulongs, rc 0.
 *   set_mempolicy: BIND/INTERLEAVE need a non-empty mask
 *   (-EINVAL), DEFAULT/LOCAL need an empty one (-EINVAL on a
 *   set bit), mask bits beyond node_states[N_MEMORY] are
 *   -EINVAL, oversized maxnode is -EINVAL, a wild nodemask
 *   pointer is -EFAULT.
 *   mbind: addr must be page-aligned (-EINVAL), the range
 *   must be vma-covered (-EFAULT strict or not, at least on
 *   this kernel), len 0 is a 0 no-op, flags outside
 *   STRICT|MOVE|MOVE_ALL are -EINVAL, MOVE_ALL wants
 *   CAP_SYS_NICE on the init userns (host -Urn envelope
 *   measured -EPERM; guest pid 1 holds it).
 *
 * The two families: a kernel built with CONFIG_NUMA answers
 * the table above (the host family this probe measured); a
 * kernel built without it leaves nrs 237/238/239 on the
 * ni_syscall stub and EVERY door answers -ENOSYS (-38)
 * identically, args unevaluated. The persona's first door
 * (gpd) detects which family the guest carries and every
 * later verdict forks on that bit, so the wire is honest
 * either way.
 *
 * US-ASCII only.
 */
#ifndef W25_MEMPOLICY_UART_H
#define W25_MEMPOLICY_UART_H

#include "w25-pt-uart.h"

#define W25MP_SYS_mbind          237
#define W25MP_SYS_set_mempolicy  238
#define W25MP_SYS_get_mempolicy  239

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -EPERM/-EINVAL/-EFAULT/-ENOSYS
 * print as -1/-22/-14/-38). */
#define W25MP_EPERM    1
#define W25MP_EFAULT   14
#define W25MP_ENOMEM   12
#define W25MP_EINVAL   22
#define W25MP_ENOSYS   38

/* Policy modes (uapi/linux/mempolicy.h). */
#define W25MP_MPOL_DEFAULT     0
#define W25MP_MPOL_PREFERRED   1
#define W25MP_MPOL_BIND        2
#define W25MP_MPOL_INTERLEAVE  3
#define W25MP_MPOL_LOCAL       4
#define W25MP_MPOL_PREFERRED_MANY  5

/* MPOL_MAX on this uapi is 6 -- >= 6 is the true
 * out-of-range mode refusal (PREFERRED_MANY is legal
 * on both doors when the mask is non-empty). */

/* Mode flags OR'd into the mode word of mbind/set_mempolicy
 * (the legal set on this kernel -- NUMA_BALANCING is
 * CONFIG_NUMA_BALANCING-gated upstream). */
#define W25MP_F_NUMA_BALANCING (1UL << 13)
#define W25MP_F_RELATIVE_NODES (1UL << 14)
#define W25MP_F_STATIC_NODES   (1UL << 15)

/* get_mempolicy's own flag word. */
#define W25MP_F_NODE          (1UL << 0)
#define W25MP_F_ADDR          (1UL << 1)
#define W25MP_F_MEMS_ALLOWED  (1UL << 2)

/* mbind's movement flags. */
#define W25MP_MF_STRICT    (1UL << 0)
#define W25MP_MF_MOVE      (1UL << 1)
#define W25MP_MF_MOVE_ALL  (1UL << 2)

/* The six-argument door: addr rdi, len rsi, mode rdx,
 * nodemask r10, maxnode r8, flags r9. */
static long w25mp_mbind(unsigned long addr, unsigned long len,
                        long mode, const unsigned long *nmask,
                        unsigned long maxnode, unsigned long flags)
{
    return w25_sc6(W25MP_SYS_mbind, addr, len, (unsigned long)mode,
                   (unsigned long)nmask, maxnode, flags);
}

/* The three-argument door: mode rdi, nodemask rsi, maxnode rdx. */
static long w25mp_set_mempolicy(long mode, const unsigned long *nmask,
                                unsigned long maxnode)
{
    return w25_sc3(W25MP_SYS_set_mempolicy, (unsigned long)mode,
                   (unsigned long)nmask, maxnode);
}

/* The five-argument door: policy rdi, nmask rsi, maxnode rdx,
 * addr r10, flags r8. */
static long w25mp_get_mempolicy(int *pol, unsigned long *nmask,
                                unsigned long maxnode,
                                unsigned long addr,
                                unsigned long flags)
{
    return w25_sc5(W25MP_SYS_get_mempolicy, (unsigned long)pol,
                   (unsigned long)nmask, maxnode, addr, flags);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. Same shape the quotactl sibling carries. */
static void w25mp_i64(struct w25_ln *l, long v)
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

#endif /* W25_MEMPOLICY_UART_H */
