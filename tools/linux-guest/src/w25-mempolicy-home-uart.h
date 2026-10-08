/* w25-mempolicy-home-uart.h -- the set_mempolicy_home_node(2)
 * door (plus the mbind/set_mempolicy/get_mempolicy staging
 * doors it steers) over the shared w25-proc-uart.h layer (via
 * the w25-pt-uart.h mid-layer for the w25_scN wrappers and
 * the mmap/munmap doors). Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mbind(addr, len, mode, nodemask, maxnode, flags)
 *                                              nr 237
 *   sys_set_mempolicy(mode, nodemask, maxnode)   nr 238
 *   sys_get_mempolicy(pol, nmask, maxnode, addr, flags)
 *                                              nr 239
 *   sys_set_mempolicy_home_node(start, len,
 *                               home_node, flags)
 *                                              nr 450
 * nr 450 landed in 6.0 as the home-node steering door for
 * MPOL_BIND + MPOL_PREFERRED_MANY vma policies; the lane's
 * mmap ride (nr 9) + munmap (nr 11) come from
 * w25-pt-uart.h / w25-proc-uart.h.
 *
 * The wire contract (mm/mempolicy.c SYSCALL_DEFINE4 on the
 * 6.8.0-1061-aws host, probed under `unshare -Urn` BEFORE the
 * guest run -- kernel/logs/w25-mempolicy-home/host-probe.log;
 * CONFIG_NUMA=y with one online node -- the degenerate
 * single-node case):
 *   check order: unaligned start -> -EINVAL, flags != 0 ->
 *   -EINVAL, home_node >= MAX_NUMNODES(1024) || !node_online
 *   -> -EINVAL (NOT -ENODEV -- offline and out-of-range both
 *   land EINVAL), len PAGE_ALIGNs up and start+len must not
 *   wrap (-EINVAL) nor equal start (len 0 -> 0 no-op,
 *   len-in-(0,4096) -> one page). The vma walk iterates only
 *   EXISTING vmas over [start,end): a fully unmapped range is
 *   -ENOENT (not EFAULT), a vma carrying no policy is skipped
 *   silently, and a vma whose mode is not MPOL_BIND /
 *   MPOL_PREFERRED_MANY trips -EOPNOTSUPP. Holes inside the
 *   range are skipped too: a leading/trailing/interior gap
 *   still returns 0 if the covered vmas take the update. The
 *   process-scope policy never attaches to a vma, so a fresh
 *   region under a process MPOL_BIND still reads -ENOENT.
 *   On success the vma's home_node field is re-pointed --
 *   observable via get_mempolicy F_NODE|F_ADDR (0 here; the
 *   single-node host can only ever re-aim at node 0, so the
 *   honest measurement is the taxonomy, not the effect).
 *
 * The two families: a kernel built with CONFIG_NUMA answers
 * the table above (the host family this probe measured); a
 * kernel built without it leaves nrs 237/238/239/450 on the
 * ni_syscall stub and EVERY door answers -ENOSYS (-38)
 * identically, args unevaluated. The persona's first door
 * (gpd) detects which family the guest carries and every
 * later verdict forks on that bit, so the wire is honest
 * either way.
 *
 * US-ASCII only.
 */
#ifndef W25_MEMPOLICY_HOME_UART_H
#define W25_MEMPOLICY_HOME_UART_H

#include "w25-pt-uart.h"

#define W25HN_SYS_mbind                    237
#define W25HN_SYS_set_mempolicy            238
#define W25HN_SYS_get_mempolicy            239
#define W25HN_SYS_set_mempolicy_home_node  450

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -ENOENT/-EINVAL/-EOPNOTSUPP/
 * -ENOSYS print as -2/-22/-95/-38). */
#define W25HN_ENOENT     2
#define W25HN_EFAULT    14
#define W25HN_ENOMEM    12
#define W25HN_EINVAL    22
#define W25HN_ENOSYS    38
#define W25HN_EOPNOTSUPP 95

/* Policy modes (uapi/linux/mempolicy.h). */
#define W25HN_MPOL_DEFAULT     0
#define W25HN_MPOL_PREFERRED   1
#define W25HN_MPOL_BIND        2
#define W25HN_MPOL_INTERLEAVE  3
#define W25HN_MPOL_LOCAL       4
#define W25HN_MPOL_PREFERRED_MANY  5

/* get_mempolicy's own flag word (used by the pmyr readback). */
#define W25HN_F_NODE          (1UL << 0)
#define W25HN_F_ADDR          (1UL << 1)

/* MAX_NUMNODES on the 6.8.0-1061-aws build (CONFIG_NODES_
 * SHIFT=10). */
#define W25HN_MAX_NUMNODES 1024

/* The six-argument mbind door: addr rdi, len rsi, mode rdx,
 * nodemask r10, maxnode r8, flags r9. */
static long w25hn_mbind(unsigned long addr, unsigned long len,
                        long mode, const unsigned long *nmask,
                        unsigned long maxnode, unsigned long flags)
{
    return w25_sc6(W25HN_SYS_mbind, addr, len, (unsigned long)mode,
                   (unsigned long)nmask, maxnode, flags);
}

/* The three-argument set_mempolicy door (process scope). */
static long w25hn_set_mempolicy(long mode, const unsigned long *nmask,
                                unsigned long maxnode)
{
    return w25_sc3(W25HN_SYS_set_mempolicy, (unsigned long)mode,
                   (unsigned long)nmask, maxnode);
}

/* The five-argument get_mempolicy door (the pmyr home-node
 * readback rides F_NODE|F_ADDR). */
static long w25hn_get_mempolicy(int *pol, unsigned long *nmask,
                                unsigned long maxnode,
                                unsigned long addr,
                                unsigned long flags)
{
    return w25_sc5(W25HN_SYS_get_mempolicy, (unsigned long)pol,
                   (unsigned long)nmask, maxnode, addr, flags);
}

/* The four-argument measured door: start rdi, len rsi,
 * home_node rdx, flags r10. */
static long w25hn_home_node(unsigned long start, unsigned long len,
                            unsigned long home_node,
                            unsigned long flags)
{
    return w25_sc4(W25HN_SYS_set_mempolicy_home_node, start, len,
                   home_node, flags);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. Same shape the mempolicy sibling carries. */
static void w25hn_i64(struct w25_ln *l, long v)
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

#endif /* W25_MEMPOLICY_HOME_UART_H */
