/* w25-pkeys-uart.h -- the pkey_mprotect(2)/pkey_alloc(2)/
 * pkey_free(2) door over the shared w25-proc-uart.h layer
 * (via the w25-pt-uart.h mid-layer for the w25_scN wrappers and
 * the mmap/fork/pipe doors). Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_pkey_mprotect(addr, len, prot, pkey)     nr 329
 *   sys_pkey_alloc(flags, init_val)              nr 330
 *   sys_pkey_free(pkey)                          nr 331
 * The lane's mmap ride (nr 9) + fork/wait4/pipe come from
 * w25-pt-uart.h / w25-proc-uart.h.
 *
 * The wire contract (mm/mprotect.c + arch/x86/include/asm/
 * pkeys.h + arch/x86/kernel/fpu/xstate.c, verified against
 * v6.6 source and host-probed on 6.8.0-1061-aws under a
 * -nostdlib probe BEFORE the guest run -- see
 * kernel/logs/w25-pkeys/host-probe.log):
 *   pkey_alloc: flags must be 0 and init_val must be inside
 *   PKEY_ACCESS_MASK (PKEY_DISABLE_ACCESS=1 |
 *   PKEY_DISABLE_WRITE=2) -- either violation is -EINVAL
 *   before the mm lock. mm_pkey_alloc picks the first free
 *   bit in mm->context.pkey_allocation_map (mask = 16 keys,
 *   key0 implicitly allocated); exhaustion is -ENOSPC. A
 *   successful pick still goes through
 *   arch_set_user_pkey_access, which is -EINVAL when the CPU
 *   lacks X86_FEATURE_OSPKE (PKRU write).
 *   pkey_free: mm_pkey_free is -EINVAL when
 *   mm_pkey_is_allocated(pkey) is false -- negative keys,
 *   pkey >= arch_max_pkey(), the execute-only key, and any
 *   key whose map bit is clear. The reserved key0 CAN be
 *   freed on a live host (rc 0) -- afterwards
 *   pkey_mprotect(pkey=0) stops matching.
 *   pkey_mprotect: do_mprotect_pkey's refusal order is
 *   measured end to end: GROWSDOWN|GROWSUP together is
 *   -EINVAL; unaligned start is -EINVAL; len 0 is a 0 no-op;
 *   an end <= start wrap is -ENOMEM; then, under the mmap
 *   lock, an unallocated pkey != -1 is -EINVAL BEFORE the vma
 *   walk -- so a bad pkey beats an unmapped range, and the
 *   len-0/wrap checks beat a bad pkey. pkey -1 inherits the
 *   legacy mprotect semantics exactly (unmapped -> -ENOMEM).
 *
 * The three families this wire forks on: a kernel whose CPU
 * advertises OSPKE answers the table above (the live host
 * family the probe measured). A kernel that carries the
 * syscalls but sees no OSPKE (an MPK-configured build under
 * the VMM's flat CPUID table, which never advertises leaf7
 * ECX.PKU -- NOT this guest: the committed Alpine
 * 6.6.14-0-virt bzImage has !CONFIG_X86_INTEL_MEMORY_
 * PROTECTION_KEYS, so its pkey SYSCALL_DEFINEs are compiled
 * out entirely) is the -EINVAL family: pkey_allocation_map starts 0 and
 * execute_only_pkey stays 0 (init_new_context's PKU block is
 * OSPKE-gated), so the FIRST valid pkey_alloc picks key 0,
 * fails the PKRU write (-EINVAL) and leaves bit0 burned --
 * every later valid alloc is -ENOSPC; mm_pkey_is_allocated
 * never reports any key (pkey 0 aliases execute_only_pkey);
 * pkey_free is -EINVAL always; pkey_mprotect(pkey=-1) keeps
 * real mprotect semantics and every other pkey is -EINVAL
 * (after the grows/align/len0/wrap gates, in order). A kernel
 * that lacks the calls entirely answers -ENOSYS (-38)
 * everywhere -- measured on the same wire. The persona's
 * gpd door detects which family the guest carries and every
 * later verdict forks on that bit, so the wire is honest
 * either way.
 *
 * US-ASCII only.
 */
#ifndef W25_PKEYS_UART_H
#define W25_PKEYS_UART_H

#include "w25-pt-uart.h"

#define W25PK_SYS_pkey_mprotect  329
#define W25PK_SYS_pkey_alloc     330
#define W25PK_SYS_pkey_free      331

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -ENOMEM/-EINVAL/-ENOSPC/-ENOSYS
 * print as -12/-22/-28/-38). */
#define W25PK_ENOMEM   12
#define W25PK_EINVAL   22
#define W25PK_ENOSPC   28
#define W25PK_ENOSYS   38

/* init_val rights (uapi/asm-generic/mman-common.h). */
#define W25PK_PKEY_DISABLE_ACCESS  0x1
#define W25PK_PKEY_DISABLE_WRITE   0x2
#define W25PK_PKEY_ACCESS_MASK     0x3

/* prot bits beyond the shared W25_PROT_* set. */
#define W25PK_PROT_GROWSDOWN  0x01000000UL
#define W25PK_PROT_GROWSUP    0x02000000UL

/* The four-argument door: addr rdi, len rsi, prot rdx, pkey
 * r10. */
static long w25pk_pkey_mprotect(unsigned long addr,
                                unsigned long len, long prot,
                                long pkey)
{
    return w25_sc4(W25PK_SYS_pkey_mprotect, addr, len,
                   (unsigned long)prot, (unsigned long)pkey);
}

/* The two-argument door: flags rdi, init_val rsi. */
static long w25pk_pkey_alloc(unsigned long flags,
                             unsigned long init_val)
{
    return w25_sc2(W25PK_SYS_pkey_alloc, flags, init_val);
}

/* The one-argument door: pkey rdi. */
static long w25pk_pkey_free(long pkey)
{
    return w25_sc1(W25PK_SYS_pkey_free, (unsigned long)pkey);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. Same shape the mempolicy sibling carries. */
static void w25pk_i64(struct w25_ln *l, long v)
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

#endif /* W25_PKEYS_UART_H */
