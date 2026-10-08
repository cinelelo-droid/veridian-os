/* w25-map-shadow-stack-uart.h -- the map_shadow_stack door over
 * the shared w25-proc-uart.h layer: syscall nr 453 (the x86 CET
 * user shadow-stack map door, added in kernel 6.6), plus the
 * mprotect/munmap/wait4 staging doors the persona needs, and the
 * verdict constants. Kept lane-local so the pinned sibling
 * headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_munmap(addr, len)                                  nr 11
 *   sys_mprotect(addr, len, prot)                          nr 10
 *   sys_wait4(pid, wstatus, options, rusage)               nr 61
 *   sys_map_shadow_stack(addr, size, flags)                nr 453
 *
 * The map_shadow_stack contract (mm/mmap.c +
 * arch/x86/kernel/shstk.c, all verdicts MEASURED on the host's
 * 6.8.0-1061-aws BEFORE the guest run -- kernel/logs/
 * w25-map-shadow-stack/host-probe.log): on a kernel+CPU carrying
 * X86_FEATURE_USER_SHSTK the door maps a VM_SHADOW_STACK region
 * (MAP_ANONYMOUS|MAP_PRIVATE|MAP_ABOVE4G; addr!=0 adds
 * MAP_FIXED_NOREPLACE) and, when flags ==
 * SHADOW_STACK_SET_TOKEN (0x1), writes an 8-byte restore token
 * at (base + size - 8) whose value is (base + size) | 1 (the
 * create_rstor_token write; token_offset is the RAW size arg, so
 * an 8-aligned non-page size parks the token mid-map). flags
 * beyond bit0 -> -EINVAL; set_tok && size < 8 -> -ENOSPC; size
 * not 8-aligned -> -EINVAL (the token-write alignment check);
 * addr && addr < 4G -> -ERANGE; unaligned addr -> -EINVAL;
 * occupied range -> -EEXIST. Without the feature the door is
 * -EOPNOTSUPP/-ENOSYS unconditionally (the eno fork).
 *
 * Errno surfaces the legs record verbatim: -EINVAL (22),
 * -ENOSPC (28), -ENOMEM (12), -ERANGE (34), -EEXIST (17),
 * -ENOSYS (38), -EOPNOTSUPP (95).
 */
#ifndef W25_MAP_SHADOW_STACK_UART_H
#define W25_MAP_SHADOW_STACK_UART_H

#include "w25-proc-uart.h"

#define W25HS_SYS_mprotect           10
#define W25HS_SYS_munmap             11
#define W25HS_SYS_wait4              61
#define W25HS_SYS_map_shadow_stack   453

#define W25HS_SET_TOKEN              0x1ul

#define W25HS_ENOMEM    12
#define W25HS_EFAULT    14
#define W25HS_EEXIST    17
#define W25HS_EINVAL    22
#define W25HS_ENOSPC    28
#define W25HS_ERANGE    34
#define W25HS_ENOSYS    38
#define W25HS_EOPNOTSUPP 95

#define W25HS_PROT_WRITE 2
#define W25HS_MADV_DONTNEED 4
#define W25HS_SYS_madvise 28

static long w25hs_map(unsigned long addr, unsigned long size,
                      unsigned long flags)
{
    return w25_sc3(W25HS_SYS_map_shadow_stack, addr, size, flags);
}

static long w25hs_mprotect(unsigned long addr, unsigned long len,
                           unsigned long prot)
{
    return w25_sc3(W25HS_SYS_mprotect, addr, len, prot);
}

static long w25hs_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25HS_SYS_munmap, addr, len);
}

static long w25hs_wait4(long pid, int *wst, long opt)
{
    return w25_sc4(W25HS_SYS_wait4, (unsigned long)pid,
                   (unsigned long)wst, (unsigned long)opt, 0);
}

/* Signed decimal for negative-rc fields. */
static void w25hs_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Low 32 bits of an address-ish field as 8 hex digits -- enough
 * to bind map identity on the wire without 64-bit sprawl. */
static void w25hs_hex(struct w25_ln *l, unsigned long v)
{
    w25_ln_hex8(l, v);
}

#endif /* W25_MAP_SHADOW_STACK_UART_H */
