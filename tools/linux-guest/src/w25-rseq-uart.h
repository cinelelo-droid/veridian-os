/* w25-rseq-uart.h -- the rseq(2) door header for the w25-rseq
 * persona, over the shared w25-proc-uart.h + w25-pt-uart.h
 * layers. The persona needs: the rseq syscall number, the
 * getcpu number used for the cpu_id-readback contrast, the
 * uapi struct rseq layout (the six-field form the >=6.5 kernel
 * writes: cpu_id_start/cpu_id/rseq_cs/flags/node_id/mm_cid --
 * offsetof(end) is 28 and the 32-byte aligned slot is what
 * ORIG_RSEQ_SIZE registers), the RSEQ_FLAG_UNREGISTER bit, the
 * abort-signature cookie 0x53053053, and the errno magnitudes
 * the refusal taxonomy asserts. A signed-i64 printer rides
 * along because rc's cross the wire negative (-EPERM prints
 * "-1"). The pt layer is pulled for completeness with the w25
 * family even though this persona uses fork()+pipe for its
 * child stage -- rseq_fork() NULLs the registration under
 * CLONE_VM but copies it on a plain fork, and the fork-inherit
 * stage measures exactly that.
 *
 * x86_64 syscall numbers added here:
 *   sys_rseq(rseq, rseq_len, flags, sig)              nr 334
 *   sys_getcpu(cpu, node, tcache)                     nr 309
 *
 * Refusal/verdict taxonomy the 6.6/6.8 kernel/rseq.c dispatch
 * encodes (host-probed verbatim on 6.8.0-1061-aws under
 * sudo unshare --fork --pid --mount-proc with a -nostdlib
 * probe -- a libc-linked probe inherits glibc's startup
 * registration and every register-path door answers off the
 * already-registered branch instead):
 *
 *   - unregister path (flags & RSEQ_FLAG_UNREGISTER):
 *     extra flag bits -> -EINVAL; current->rseq NULL or ptr
 *     mismatch -> -EINVAL; rseq_len != current->rseq_len ->
 *     -EINVAL; sig != current->rseq_sig -> -EPERM; else the
 *     kernel resets cpu_id to -1 (RSEQ_CPU_ID_UNINITIALIZED)
 *     and cpu_id_start/node_id/mm_cid to 0, clears
 *     current->rseq, returns 0.
 *   - register path (flags == 0): nonzero flags -> -EINVAL.
 *     Already registered: ptr or rseq_len mismatch -> -EINVAL,
 *     sig mismatch -> -EPERM, same ptr+len+sig -> -EBUSY.
 *     Fresh register: rseq_len < 32 -> -EINVAL; len==32 needs 32-align
 *     (unaligned -> -EINVAL); len!=32 needs only
 *     __alignof__(*rseq)=8 alignment AND len >=
 *     offsetof(struct rseq, end) = 28 -- a
 *     64-byte len REGISTERS (len!=32 is not uniformly -EINVAL);
 *     !access_ok -> -EFAULT (NULL with len 32 lands here: NULL
 *     is 32-aligned so it passes the align gate and fails the
 *     range check); sig is stored VERBATIM as the unregister
 *     cookie -- the register path never compares it to
 *     0x53053053. On success the kernel schedules the
 *     cpu_id_start/cpu_id/node_id/mm_cid writeback so the
 *     fields are filled before user space resumes.
 *   - fork: rseq_fork() copies current->rseq/len/sig to the
 *     child on a plain fork (child sees the inherited cpu_id
 *     bytes on its COW page and holds a real registration it
 *     can unregister); under CLONE_VM the child starts
 *     unregistered. execve always clears.
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark is
 * `w25rq <stage> <fields> ok=N`; the persona emits each mark
 * AFTER the stage's own rc/verdict check, so no `w25rq fail`
 * mark can alias a counted stage. The `w25xz` hush prefix is
 * a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_RSEQ_UART_H
#define W25_RSEQ_UART_H

#include "w25-pt-uart.h"

#define W25RQ_SYS_rseq   334
#define W25RQ_SYS_getcpu 309

/* uapi/linux/rseq.h literals: the unregister bit, the
 * abort-signature cookie (the value glibc registers with --
 * the kernel stores it verbatim rather than validating it),
 * and the cpu_id=-1 RSEQ_CPU_ID_UNINITIALIZED readback the
 * unregister reset leaves behind. */
#define W25RQ_FLAG_UNREGISTER 1
#define W25RQ_SIG           0x53053053UL
#define W25RQ_CPU_ID_RESET  (-1L)

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -EPERM/-EINVAL/-EFAULT/-EBUSY
 * print as -1/-22/-14/-16). */
#define W25RQ_EPERM   1
#define W25RQ_EINVAL  22
#define W25RQ_EFAULT  14
#define W25RQ_EBUSY   16

/* uapi struct rseq, 6.5+ field layout: cpu_id_start(0) +
 * cpu_id(4) + rseq_cs(8..15) + flags(16) + node_id(20) +
 * mm_cid(24) + end[](28) inside a 32-byte aligned slot. The
 * kernel writes the first two u32s plus node_id/mm_cid on
 * every cpu-migration/update and resets them on unregister;
 * rseq_cs stays user-managed (this persona never arms a
 * critical section, so it observes the reset value 0). */
struct w25rq_rseq {
    unsigned int cpu_id_start;
    unsigned int cpu_id;
    unsigned long rseq_cs;
    unsigned int flags;
    unsigned int node_id;
    unsigned int mm_cid;
    unsigned int pad; /* offsetof(end)=28, aligned(32) -> 32 */
} __attribute__((aligned(32)));

/* The persona's registration slot must be the ORIG_RSEQ_SIZE
 * 32-byte aligned slot -- a longer struct would still register
 * (the flexible-len door) but the persona measures the 32-byte
 * contract. */
_Static_assert(sizeof(struct w25rq_rseq) == 32,
               "w25rq_rseq must be the 32-byte uapi slot");

/* The four-argument door: rseq ptr on rdi, rseq_len on rsi,
 * flags on rdx, sig on r10. */
static long w25rq_rseq(void *rseq, unsigned int len, int flags,
                       unsigned int sig)
{
    return w25_sc4(W25RQ_SYS_rseq, (unsigned long)rseq,
                   (unsigned long)len, (unsigned long)flags,
                   (unsigned long)sig);
}

/* getcpu for the cpu_id-readback contrast -- its third arg
 * is named `unused`; the kernel ignores it outright (the
 * host probe's tc leg passes 0xdeadbeef and still returns
 * 0). */
static long w25rq_getcpu(unsigned int *cpu, unsigned int *node)
{
    return w25_sc3(W25RQ_SYS_getcpu, (unsigned long)cpu,
                   (unsigned long)node, 0);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. */
static void w25rq_i64(struct w25_ln *l, long v)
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

#endif /* W25_RSEQ_UART_H */
