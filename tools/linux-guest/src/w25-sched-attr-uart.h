/* w25-sched-attr-uart.h -- the w25-sched-attr lane's
 * door-local syscalls + uapi payloads, on top of the shared
 * w25-proc-uart.h COM1/raw-syscall base. The doors under
 * measurement (x86_64 table order, the 6.6.14-0-virt
 * payload): 314 sched_setattr, 315 sched_getattr; the
 * fixture doors (pipe, fork, read, write, wait4,
 * exit_group) ride the shared base.
 *
 * The sched_attr contract this lane measures, probed on the
 * host kernel (6.8.0-1061-aws) under BOTH capability
 * envelopes before the guest run so every guest verdict has
 * a second implementation's reading behind it:
 *
 *   - struct sched_attr is the negotiated-size ABI:
 *     uattr->size must be >= 48 (VER0) and <= PAGE_SIZE;
 *     larger sizes pass when every byte past 56 is zero
 *     (else -E2BIG). size==0 is not an error at all: it is
 *     the "apply all defaults" reset form.
 *   - The doors' size taxonomies are ASYMMETRIC:
 *     setattr size<48 or >PAGE -> -E2BIG; getattr same
 *     inputs -> -EINVAL. Measured on the host, recorded in
 *     host-probe.log.
 *   - sched_nice is CLAMPED into [-20,19] by
 *     sched_copy_attr -- out-of-range values return rc=0
 *     and read back clamped (no EINVAL).
 *   - Permission rule: raising nice, RT priorities,
 *     SCHED_DEADLINE params, util clamps all need
 *     CAP_SYS_NICE on the init userns (-EPERM under
 *     `unshare -Urn`, rc=0 under real root). The guest's
 *     pid-1 init-userns root holds it, so the live family
 *     is the predicted guest wire.
 *   - policy validation (prio bound, bad policy id,
 *     deadline shape, unknown flag bit) is -EINVAL and
 *     fires BEFORE the cap check.
 *   - SCHED_FLAG_KEEP_POLICY/KEEP_PARAMS are legal SET
 *     flags; RESET_ON_FORK makes the child come up at
 *     OTHER/nice=0; the get door rejects ANY nonzero
 *     flags arg with -EINVAL.
 *   - ESRCH on a reaped pid, EFAULT on a bad user pointer,
 *     EINVAL on pid < 0.
 *   - Fork inheritance: the child carries the parent's
 *     policy/nice/prio unless RESET_ON_FORK was armed.
 */
#ifndef W25_SCHED_ATTR_UART_H
#define W25_SCHED_ATTR_UART_H

#include "w25-proc-uart.h"

#define W25AT_SYS_sched_setattr  314
#define W25AT_SYS_sched_getattr  315

#define W25AT_POL_OTHER    0u
#define W25AT_POL_FIFO     1u
#define W25AT_POL_RR       2u
#define W25AT_POL_BATCH    3u
#define W25AT_POL_IDLE     5u
#define W25AT_POL_DEADLINE 6u

#define W25AT_FL_RESET_ON_FORK 0x01UL
#define W25AT_FL_RECLAIM       0x02UL
#define W25AT_FL_DL_OVERRUN    0x04UL
#define W25AT_FL_KEEP_POLICY   0x08UL
#define W25AT_FL_KEEP_PARAMS   0x10UL
#define W25AT_FL_UTIL_MIN      0x20UL
#define W25AT_FL_UTIL_MAX      0x40UL

#define W25AT_ATTR_VER0 48u
#define W25AT_ATTR_BYTES 56u

#define W25AT_EPERM   1
#define W25AT_ESRCH   3
#define W25AT_E2BIG   7
#define W25AT_EFAULT  14
#define W25AT_EINVAL  22
#define W25AT_ENOSYS  38
#define W25AT_EOPNOTSUPP 95

/* The negotiated-size uapi payload the doors move. */
struct w25at_attr {
    unsigned int size;
    unsigned int sched_policy;
    unsigned long sched_flags;
    int sched_nice;
    unsigned int sched_priority;
    unsigned long sched_runtime;
    unsigned long sched_deadline;
    unsigned long sched_period;
    unsigned int sched_util_min;
    unsigned int sched_util_max;
};

static long w25at_setattr(long pid, const struct w25at_attr *a,
                          unsigned long flags)
{
    return w25_sc3(W25AT_SYS_sched_setattr, (unsigned long)pid,
                   (unsigned long)a, flags);
}

static long w25at_getattr(long pid, struct w25at_attr *a,
                          unsigned int size, unsigned long flags)
{
    return w25_sc4(W25AT_SYS_sched_getattr, (unsigned long)pid,
                   (unsigned long)a, (unsigned long)size, flags);
}

/* Raw-pointer forms for the EFAULT legs -- a typed
 * struct pointer would make the invalid address look
 * legitimate in a casual read. */
static long w25at_setattr_raw(long pid, unsigned long a,
                            unsigned long flags)
{
    return w25_sc3(W25AT_SYS_sched_setattr, (unsigned long)pid,
                   a, flags);
}

static long w25at_getattr_raw(long pid, unsigned long a,
                            unsigned int size, unsigned long flags)
{
    return w25_sc4(W25AT_SYS_sched_getattr, (unsigned long)pid,
                   a, (unsigned long)size, flags);
}

/* The zeroed baseline every set leg starts from: size names
 * the VER1 56-byte form, policy OTHER, everything else 0. */
static void w25at_base(struct w25at_attr *a)
{
    unsigned char *p = (unsigned char *)a;
    int i;
    for (i = 0; i < (int)sizeof(*a); i++)
        p[i] = 0;
    a->size = W25AT_ATTR_BYTES;
    a->sched_policy = W25AT_POL_OTHER;
}

/* Field printers -- lane-local mirrors of the family's
 * i64/u32/hex emitters so each lane's door machinery pins
 * stay independent (the w25tx precedent). */
static void w25at_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

/* One u64 as sixteen lowercase hex digits -- the flags
 * word printed verbatim so KEEP/CLAMP bits read off the
 * page. */
static void w25at_hex16(struct w25_ln *l, unsigned long v)
{
    char b[17];
    int i;
    static const char h[] = "0123456789abcdef";
    for (i = 15; i >= 0; i--) {
        b[i] = h[v & 15];
        v >>= 4;
    }
    b[16] = 0;
    w25_ln_str(l, b);
}

/* The attr body as compact named fields -- the
 * get-door readbacks print this verbatim. */
static void w25at_fields(struct w25_ln *l, const struct w25at_attr *a)
{
    w25_ln_str(l, " sz=");
    w25_ln_u32(l, a->size);
    w25_ln_str(l, " pol=");
    w25_ln_u32(l, a->sched_policy);
    w25_ln_str(l, " fl=");
    w25at_hex16(l, a->sched_flags);
    w25_ln_str(l, " nice=");
    w25at_i64(l, a->sched_nice);
    w25_ln_str(l, " prio=");
    w25_ln_u32(l, a->sched_priority);
    w25_ln_str(l, " rt=");
    w25at_i64(l, (long)a->sched_runtime);
    w25_ln_str(l, " dl=");
    w25at_i64(l, (long)a->sched_deadline);
    w25_ln_str(l, " per=");
    w25at_i64(l, (long)a->sched_period);
    w25_ln_str(l, " umn=");
    w25_ln_u32(l, a->sched_util_min);
    w25_ln_str(l, " umx=");
    w25_ln_u32(l, a->sched_util_max);
}
#endif
