/* w25-membarrier-uart.h -- the membarrier(2) door header for the
 * w25-membarrier persona, over the shared w25-proc-uart.h +
 * w25-pt-uart.h layers. The persona needs: the membarrier
 * syscall number and the command/flag/errno literals the
 * refusal taxonomy asserts, plus a signed-i64 printer for the
 * negative rcs the refusal doors return (rc's ride the wire
 * negative: -EPERM prints "-1"). The pt layer supplies the
 * proven clone/mmap/munmap/futex/gettid machinery the
 * ordering stage's second thread rides (CLONE_VM shares the
 * mm, so the private-expedited doors and the futex rendezvous
 * resolve on the shared words).
 *
 * x86_64 syscall number added here:
 *   sys_membarrier(cmd, flags, cpu_id)                 nr 324
 *
 * Command values (uapi/linux/membarrier.h, 6.6 tree): every
 * command is a single bit; QUERY is the odd zero value.
 * GET_REGISTRATIONS (bit 9) joined the uapi at 6.3
 * (uapi commit 544a4f2ecd45, "sched/membarrier:
 * Introduce MEMBARRIER_CMD_GET_REGISTRATIONS",
 * shipped in v6.3), so a 6.6 guest advertises the
 * full ten-command mask 0x3ff.
 *
 *   MEMBARRIER_CMD_QUERY                                0
 *   MEMBARRIER_CMD_GLOBAL                             (1 << 0)
 *   MEMBARRIER_CMD_GLOBAL_EXPEDITED                   (1 << 1)
 *   MEMBARRIER_CMD_REGISTER_GLOBAL_EXPEDITED          (1 << 2)
 *   MEMBARRIER_CMD_PRIVATE_EXPEDITED                  (1 << 3)
 *   MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED         (1 << 4)
 *   MEMBARRIER_CMD_PRIVATE_EXPEDITED_SYNC_CORE        (1 << 5)
 *   MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED_SYNC_CORE (1 << 6)
 *   MEMBARRIER_CMD_PRIVATE_EXPEDITED_RSEQ             (1 << 7)
 *   MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED_RSEQ    (1 << 8)
 *   MEMBARRIER_CMD_GET_REGISTRATIONS                  (1 << 9)
 *
 *   MEMBARRIER_CMD_FLAG_CPU                           (1 << 0)
 *
 * Refusal taxonomy the 6.6 kernel/sched/membarrier.c switch
 * encodes (host-probed verbatim on 6.8.0-1061-aws):
 *
 *   - flags must be 0 for every command EXCEPT
 *     PRIVATE_EXPEDITED_RSEQ (the only door accepting
 *     FLAG_CPU); any other flags word is -EINVAL.
 *   - cpu_id is silently forced to -1 unless flags carries
 *     FLAG_CPU -- a nonzero cpu_id is IGNORED, never
 *     validated (QUERY/GLOBAL with cpu_id=7 still return
 *     the mask / 0).
 *   - unknown, negative, or multi-bit cmd -> -EINVAL.
 *   - GLOBAL_EXPEDITED carries NO registration gate in the
 *     6.6 dispatch: membarrier_global_expedited() returns 0
 *     whether or not the mm registered -- the -EPERM gate
 *     exists only on the PRIVATE_EXPEDITED family
 *     (each private door checks its READY bit).
 *   - PRIVATE_EXPEDITED/RSEQ FLAG_CPU doors: bad or offline
 *     cpu_id is a silent no-op returning 0
 *     (cpu_id >= nr_cpu_ids || !cpu_online -> out). The
 *     mechanism is real in the 6.6 dispatch, but this
 *     persona's two FLAG_CPU calls run before the ord
 *     clone -- mm_users==1 at both, so the observed rc=0
 *     lands on the dispatch's single-mm early return
 *     (flags != SYNC_CORE && mm_users==1 -> 0) before
 *     cpu_id is consulted; the cpu_id gate is unexercised
 *     by this wire.
 *   - GET_REGISTRATIONS returns the mask of the REGISTER_*
 *     commands the calling mm issued.
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark is
 * `w25mb <stage> <fields> ok=N`; the persona emits each mark
 * AFTER the stage's own rc/verdict check, so no `w25mb fail`
 * mark can alias a counted stage. The `w25xz` hush prefix is
 * a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_MEMBARRIER_UART_H
#define W25_MEMBARRIER_UART_H

#include "w25-pt-uart.h"

#define W25MB_SYS_membarrier 324

/* Command literals -- single-bit values plus the zero QUERY. */
#define W25MB_CMD_QUERY        0
#define W25MB_CMD_GLOBAL       1
#define W25MB_CMD_GEXP         2
#define W25MB_CMD_RGEXP        4
#define W25MB_CMD_PEXP         8
#define W25MB_CMD_RPEXP        16
#define W25MB_CMD_PSC          32
#define W25MB_CMD_RPSC         64
#define W25MB_CMD_RSEQ         128
#define W25MB_CMD_RRSEQ        256
#define W25MB_CMD_GETREG       512
#define W25MB_FLAG_CPU         1

/* errno magnitudes the refusal doors match on (membarrier rcs
 * ride the negative-return convention: -EPERM/-EINVAL print as
 * -1/-22). */
#define W25MB_EPERM  1
#define W25MB_EINVAL 22

/* The three-argument door: cmd on rdi, flags on rsi, cpu_id on
 * rdx. The kernel reads cpu_id only when flags carries
 * FLAG_CPU; the door always passes it verbatim so the
 * cpu_id-ignored contrast stages measure the real behavior. */
static long w25mb_mb(int cmd, unsigned int flags, int cpu_id)
{
    return w25_sc3(W25MB_SYS_membarrier, (unsigned long)cmd,
                   (unsigned long)flags, (unsigned long)cpu_id);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. */
static void w25mb_i64(struct w25_ln *l, long v)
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

#endif /* W25_MEMBARRIER_UART_H */
