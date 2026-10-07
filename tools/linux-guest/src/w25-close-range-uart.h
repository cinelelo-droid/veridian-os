/* w25-close-range-uart.h -- the close_range(2) door over the
 * shared w25-proc-uart.h layer (via the w25-pt-uart.h
 * mid-layer for the w25_scN wrappers and the clone/futex
 * doors). Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall number (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_close_range(fd, max_fd, flags)                 nr 436
 * The lane's open/read/write/pipe/dup2/close/fork/execve/
 * wait4 doors come from w25-proc-uart.h; clone rides
 * w25-pt-uart.h. fcntl(2) nr 72 lands lane-local here --
 * F_GETFD is the stage-verifier (dead/alive/cloexec) every
 * close effect is read back through.
 *
 * The wire contract (uapi/linux/close_range.h +
 * fs/file.c::__close_range, 6.8.0-1061-aws host-probed under
 * a -nostdlib probe BEFORE the guest run -- see
 * kernel/logs/w25-close-range/host-probe.log):
 *   close_range(fd, max_fd, 0) closes every OPEN descriptor
 *   in [fd, max_fd]; descriptors already closed in the range
 *   cost nothing (idempotent no-op), an empty set is rc 0.
 *   fd > max_fd is -EINVAL. flags outside the legal set
 *   CLOSE_RANGE_UNSHARE(2)|CLOSE_RANGE_CLOEXEC(4) are -EINVAL.
 *   UNSHARE copies the descriptor table first (the
 *   unshare(CLONE_FILES) semantics), then the close applies
 *   to the private copy -- a sibling sharing the table via
 *   clone(CLONE_FILES) keeps its view untouched.
 *   CLOEXEC marks the range's descriptors FD_CLOEXEC instead
 *   of closing them -- F_GETFD reads back 1, and the marks
 *   die across a real execve(2) while unmarked fds survive.
 *   UNSHARE|CLOEXEC combined is legal (unshare, then mark).
 *   max_fd = ~0U (UINT_MAX) is the canonical "close
 *   everything from fd up" -- the posix_spawn hygiene shape.
 *
 * The two families: the guest's Alpine 6.6.14-0-virt
 * kallsyms carries __x64_sys_close_range (the door landed in
 * 5.9, no CONFIG gate) -- every stage expects the live
 * verdicts this header documents. `dcr` measures the door
 * first and arms the -ENOSYS fork flag anyway (a guest
 * kernel without the door would answer -38 on every call,
 * args unevaluated), so the wire stays the honest measured
 * truth on either family.
 *
 * US-ASCII only.
 */
#ifndef W25_CLOSE_RANGE_UART_H
#define W25_CLOSE_RANGE_UART_H

#include "w25-pt-uart.h"

#define W25CR_SYS_close_range  436
#define W25CR_SYS_fcntl        72

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -EBADF/-EINVAL/-ENOSYS print
 * as -9/-22/-38). */
#define W25CR_EBADF    9
#define W25CR_EINVAL   22
#define W25CR_ENOSYS   38

/* close_range flag bits (uapi/linux/close_range.h). */
#define W25CR_UNSHARE  (1U << 1)
#define W25CR_CLOEXEC  (1U << 2)

/* fcntl commands + the descriptor flag the CLOEXEC stages
 * read back. */
#define W25CR_F_GETFD  1
#define W25CR_FD_CLOEXEC 1

/* clone(2) flags for the shared-table UNSHARE proof. */
#define W25CR_CLONE_FILES 0x400UL

/* open(2) flag bits the persona's fd pool uses. O_* live in
 * the shared header already; these alias for legibility. */
#define W25CR_O_RDWR   2

/* The three-argument door: fd rdi, max_fd rsi, flags rdx. */
static long w25cr_range(unsigned int fd, unsigned int max_fd,
                        unsigned int flags)
{
    return w25_sc3(W25CR_SYS_close_range, (unsigned long)fd,
                   (unsigned long)max_fd, (unsigned long)flags);
}

/* fcntl's three-argument door: fd rdi, cmd rsi, arg rdx. */
static long w25cr_fcntl(int fd, int cmd, unsigned long arg)
{
    return w25_sc3(W25CR_SYS_fcntl, (unsigned long)fd,
                   (unsigned long)cmd, arg);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. Same shape the mempolicy sibling carries. */
static void w25cr_i64(struct w25_ln *l, long v)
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

#endif /* W25_CLOSE_RANGE_UART_H */
