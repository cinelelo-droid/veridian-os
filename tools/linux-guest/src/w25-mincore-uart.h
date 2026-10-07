/* w25-mincore-uart.h -- the mincore(2) door header for the
 * w25-mincore persona, over the shared w25-proc-uart.h +
 * w25-pt-uart.h layers. The persona needs: the mincore
 * syscall number, the ftruncate/unlink doors the sparse-file
 * fixture rides, the errno magnitudes the refusal taxonomy
 * asserts, a signed-i64 printer for the negative rcs (rc's
 * ride the wire negative: -ENOMEM prints "-12"), and the
 * vec packers (one unsigned char per page, bit0 = resident
 * in core). The pt layer supplies the proven mmap/munmap
 * machinery every stage stands on.
 *
 * x86_64 syscall numbers added here:
 *   sys_mincore(addr, len, vec)                        nr 27
 *   sys_ftruncate(fd, length)                          nr 77
 *   sys_unlink(pathname)                               nr 87
 *
 * mincore semantics (host-probed verbatim on 6.8.0-1061-aws,
 * kernel/logs/w25-mincore/host-probe.log): the vec byte per
 * page is bit0 = the page is resident in core -- for
 * anonymous pages, resident iff faulted in (an untouched
 * private anon map reads all zeros; touching a page latches
 * its bit). For a MAP_SHARED tmpfs file, resident iff the
 * file's page exists in the page cache: written pages are
 * present, hole pages are not, and the two read doors SPLIT:
 * an IO read() of a hole leaves it absent while a read-fault
 * through the shared map INSTANTIATES it (the fault allocates
 * the folio); a write fault instantiates too.
 * Refusals: unaligned addr -> -EINVAL; a range covering
 * unmapped pages (a munmap edge straddle, a never-mapped
 * hole, or a len that wraps start+len) -> -ENOMEM; len == 0
 * -> 0 on this kernel (not -EINVAL); a vec the kernel cannot
 * write (PROT_READ map or unmapped hole) -> -EFAULT.
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark is
 * `w25mc <stage> <fields> ok=N`; the persona emits each mark
 * AFTER the stage's own rc/verdict check, so no `w25mc fail`
 * mark can alias a counted stage. The `w25xz` hush prefix is
 * a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_MINCORE_UART_H
#define W25_MINCORE_UART_H

#include "w25-pt-uart.h"

#define W25MC_SYS_mincore   27
#define W25MC_SYS_ftruncate 77
#define W25MC_SYS_unlink    87

/* errno magnitudes the refusal doors match on (mincore rcs
 * ride the negative-return convention: -ENOMEM prints as
 * "-12"). */
#define W25MC_ENOMEM 12
#define W25MC_EFAULT 14
#define W25MC_EINVAL 22

/* The sparse-file fixture's open flags (the shared header
 * carries only the O_RDONLY/O_WRONLY/O_RDWR/NOCTTY/NONBLOCK
 * five). */
#define W25MC_O_CREAT 0100
#define W25MC_O_TRUNC 01000

/* The residency door: addr on rdi, len on rsi, vec on rdx. */
static long w25mc_mc(unsigned long addr, unsigned long len,
                     unsigned char *vec)
{
    return w25_sc3(W25MC_SYS_mincore, addr, len,
                   (unsigned long)vec);
}

/* The sparse-file fixture doors: size the holey tmpfs file,
 * drop it in teardown. */
static long w25mc_ftruncate(long fd, unsigned long len)
{
    return w25_sc2(W25MC_SYS_ftruncate, (unsigned long)fd, len);
}

static long w25mc_unlink(const char *path)
{
    return w25_sc1(W25MC_SYS_unlink, (unsigned long)path);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -ENOMEM prints "-12"); the shared w25_ln_u32 is
 * unsigned-only. Same shape as the w25mb door's, kept
 * lane-local so each lane's machinery pins stay independent. */
static void w25mc_i64(struct w25_ln *l, long v)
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

/* vec helpers: one unsigned char per page, bit0 = resident.
 * vpack folds the vec's low bits into a u32 bitmask (page i
 * rides bit i -- an 8-page bitmap prints as hex8) and vrs
 * counts resident pages. */
static void w25mc_vzero(unsigned char *v, int n)
{
    int i;
    for (i = 0; i < n; i++)
        v[i] = 0;
}

static unsigned long w25mc_vpack(const unsigned char *v, int n)
{
    unsigned long b = 0;
    int i;
    for (i = 0; i < n; i++)
        b |= ((unsigned long)(v[i] & 1)) << i;
    return b;
}

static int w25mc_vrs(const unsigned char *v, int n)
{
    int s = 0, i;
    for (i = 0; i < n; i++)
        s += v[i] & 1;
    return s;
}

#endif /* W25_MINCORE_UART_H */
