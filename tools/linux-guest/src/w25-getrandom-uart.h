/* w25-getrandom-uart.h -- the getrandom(2)/entropy door over
 * the shared w25-proc-uart.h layer: getrandom nr 318 with the
 * GRND_NONBLOCK/GRND_RANDOM/GRND_INSECURE flag doors, and the
 * clock_gettime that measures the blocking legs' dt (the
 * first blocking call after boot may legitimately block until
 * the entropy pool seeds -- the honesty is the RECORDED
 * delta, never an invented zero). Kept lane-local so the
 * pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (asm/unistd_64.h):
 *   sys_clock_gettime(clk, ts)                nr 228
 *   sys_getrandom(buf, buflen, flags)         nr 318
 *
 * Flag values (include/uapi/linux/random.h):
 *   GRND_NONBLOCK  0x0001 -- never block; -EAGAIN is the
 *                            honest answer when the pool is
 *                            unseeded, NEVER a fabricated
 *                            fill under NONBLOCK.
 *   GRND_RANDOM    0x0002 -- read the random source.
 *   GRND_INSECURE  0x0004 -- never block even unseeded (the
 *                            insecure path; kernel >= 5.6).
 * Any other flag bits answer -EINVAL.
 *
 * Semantics this lane's bounds ride: a zero buflen is legal
 * and returns 0; a buf the kernel cannot copy to answers
 * -EFAULT; the first BLOCKING call after boot may block until
 * the pool seeds (its dt is recorded verbatim -- a -EAGAIN
 * under flags=0 is a real model defect, blocking getrandom
 * must not EAGAIN); a >256-byte request either fills whole or
 * returns the kernel's own per-call bound -- the rc is
 * recorded, never an invented policy.
 *
 * errno values (asm-generic/errno-base.h): EFAULT 14,
 * EAGAIN 11, EINVAL 22.
 */
#ifndef W25_GETRANDOM_UART_H
#define W25_GETRANDOM_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_clock_gettime    228
#define W25_SYS_getrandom        318

#define W25_CLOCK_MONOTONIC 1

#define W25_GRND_NONBLOCK  0x0001u
#define W25_GRND_RANDOM    0x0002u
#define W25_GRND_INSECURE  0x0004u

#define W25_EFAULT 14
#define W25_EAGAIN 11
#define W25_EINVAL 22

static long w25_clock_gettime(long clk, struct w25_timespec *ts)
{
    return w25_sc2(W25_SYS_clock_gettime, (unsigned long)clk,
                   (unsigned long)ts);
}

static long w25_getrandom(void *buf, unsigned long len,
                          unsigned int flags)
{
    return w25_sc3(W25_SYS_getrandom, (unsigned long)buf, len,
                   (unsigned long)flags);
}

#endif /* W25_GETRANDOM_UART_H */
