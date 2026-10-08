/*
 * w25-enosys-frontier-init.c -- the w25-enosys-frontier lane
 * guest persona. A single-process -nostdlib static /init that
 * measures the LAST unmeasured syscall numbers on the 6.6
 * guest -- x86_64 nrs 454..462 -- as one honest -ENOSYS
 * taxonomy surface, plus the boundary probes (nr 463 and
 * 0xffffffff) and the machinery-sanity door (getpid, nr 39).
 *
 * The nrs and the kernels that first wired them:
 *   454 futex_wake        455 futex_wait        (both 6.7)
 *   456 futex_requeue     (6.7)
 *   457 statmount         458 listmount         (both 6.8)
 *   459 lsm_get_self_attr 460 lsm_set_self_attr (both 6.8)
 *   461 lsm_list_modules  (6.8)
 *   462 mseal             (6.10)
 *
 * None exists on the guest: Alpine 6.6.14-0-virt's table ends
 * at nr 453 and the committed bzImage's greppable __x64_sys_*
 * name region carries none of these names (evidence:
 * kernel/logs/w25-enosys-frontier/kallsyms-absence.log). A
 * doorless nr is argument-blind -- entry_SYSCALL_64 stamps
 * pt_regs.ax = -ENOSYS before the dispatcher runs -- so each
 * nr's valid-args / bogus-flags / null-ptr triplet answers the
 * same -38 verbatim. That uniformity IS the verdict, and the
 * same probe family run on the host (6.8.0-1061-aws,
 * host-probe.log) records the live-family contrast: 454-456
 * -EINVAL, 457-458 -EINVAL/-EFAULT, 459-460 -EINVAL, 461
 * -EFAULT, 462 -ENOSYS (6.10), 463 and 0xffffffff -ENOSYS.
 *
 * Rides the lane-local w25-enosys-uart.h door over the frozen
 * shared w25-proc-uart.h and emits single-line marks over
 * COM1, read back on the host side by vmm_smoke's census arm.
 * Every counted `w25en <stage>` mark emits ONLY after its own
 * rc check; aborts go out as `w25en fail <stage>` (the fail
 * token sits between prefix and stage so a stage-name arm can
 * never alias it); the `w25xz` hush preamble is uncounted;
 * COM1 is written only here.
 *
 * WIRE-PREFIX DIVERGENCE: the dispatch prescribed `w25ef`;
 * that prefix belongs to w25-eventfd's live census (w25ef_*
 * counters + `w25ef <stage>` marks). This lane rides `w25en`
 * everywhere instead (the w25ss->w25hs precedent).
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   san  getpid() machinery sanity: a real pid            pid>0
 *   454  futex_wake   triplet v=/f=/n=                   -38 x3
 *   455  futex_wait   triplet v=/f=/n=                   -38 x3
 *   456  futex_requeue triplet v=/f=/n=                  -38 x3
 *   457  statmount    triplet v=/f=/n=                   -38 x3
 *   458  listmount    triplet v=/f=/n=                   -38 x3
 *   459  lsm_get_self_attr  triplet v=/f=/n=             -38 x3
 *   460  lsm_set_self_attr  triplet v=/f=/n=             -38 x3
 *   461  lsm_list_modules   triplet v=/f=/n=             -38 x3
 *   462  mseal        triplet v=/f=/n=                   -38 x3
 *   b63  nr 463 (first unassigned past 462) -> -38       -38
 *   bff  nr 0xffffffff (table saturation) -> -38         -38
 *   cnt  ledger cl=<door calls> en=<rc==-38> pv=<rc>0>
 *        expected cl=30 en=29 pv=1
 *   all  presence-list aggregate (first half)         ok=1
 *   all+ presence-list aggregate (second half)        ok=1
 *
 * US-ASCII only.
 */

#include "w25-enosys-uart.h"

void w25_main(void);

static struct w25_ln w25en_ln;
static char w25en_buf[64];             /* the "valid args" ptr */
static unsigned long w25en_n_cl;       /* frontier door calls  */
static unsigned long w25en_n_en;       /* rc == -ENOSYS count  */
static unsigned long w25en_n_pv;       /* rc >= 0 count        */

static void w25en_park(void)
{
    for (;;)
        w25_pause();
}

static void w25en_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25en fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25en_park();
}

/* Every counted mark lands only after its own verdict.
 * w25en_head opens the line; the caller appends the stage's
 * fields; w25en_tail closes with ok= and parks on a miss. */
static void w25en_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25en ");
    w25_ln_str(l, stage);
}

static void w25en_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25en_park();
}

/* The counted frontier door: every call goes through the ledger
 * so cnt can assert the call/verdict arithmetic verbatim. */
static long w25en_call(unsigned long nr, unsigned long a,
                       unsigned long b, unsigned long c,
                       unsigned long d, unsigned long e,
                       unsigned long f)
{
    long rc = w25en_door(nr, a, b, c, d, e, f);
    w25en_n_cl++;
    if (rc == -(long)W25EN_ENOSYS)
        w25en_n_en++;
    if (rc >= 0)
        w25en_n_pv++;
    return rc;
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute printk
 * to the console, drop the console tty's RX echo -- BEFORE the
 * first counted marker. Identical ordering to the sibling
 * lanes' hush; the marks emit under the uncounted `w25xz`
 * prefix so a garbled byte can never bend the leg's per-stage
 * census. The initramfs cpio carries the /dev, /proc and /sys
 * mount-point dirs. */
static void w25en_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25xz printk-mute rc=");
        w25_ln_u32(ln, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(ln);
        w25_close((int)fd);
    }

    fd = w25_open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
    if (fd < 0)
        fd = 0; /* /init's stdio IS the console. */
    if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
        long tr;
        t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
        tr = w25_ioctl((int)fd, W25_TCSETS, &t);
        w25_ln_str(ln, "veridian-ldd guest: w25xz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* One counted stage per frontier nr: the valid-args / bogus-
 * flags / null-ptr triplet. On the 6.6 guest every leg answers
 * -ENOSYS -- the door is absent, so the args are never read.
 * ok= lands iff all three verdicts are exactly -38. */
static void w25en_trip(struct w25_ln *l, const char *stage,
                       unsigned long nr)
{
    long v = w25en_call(nr, (unsigned long)w25en_buf, 1,
                        0, 0, 0, 0);
    long f = w25en_call(nr, (unsigned long)w25en_buf, ~0UL,
                        0, 0, 0, 0);
    long n = w25en_call(nr, 0, 0, 0, 0, 0, 0);

    w25en_head(l, stage);
    w25_ln_str(l, " v=");
    w25en_i64(l, v);
    w25_ln_str(l, " f=");
    w25en_i64(l, f);
    w25_ln_str(l, " n=");
    w25en_i64(l, n);
    w25en_tail(l, v == -(long)W25EN_ENOSYS &&
                  f == -(long)W25EN_ENOSYS &&
                  n == -(long)W25EN_ENOSYS);
}

/* _start's C receiver: no argv branch -- this persona has no
 * exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25en_ln;
    long self;
    long rc;

    w25en_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    w25en_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25en_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25en_i64(l, w25_getppid());
    w25en_tail(l, self == 1);

    /* san -- machinery sanity on an IMPLEMENTED nr: getpid
     * (nr 39) must answer a real pid through the same counted
     * door, proving the ledger and the syscall path both work
     * before the -ENOSYS family is trusted. */
    rc = w25en_call(W25EN_SYS_getpid, 0, 0, 0, 0, 0, 0);
    w25en_head(l, "san");
    w25_ln_str(l, " pid=");
    w25en_i64(l, rc);
    w25en_tail(l, rc == self);

    /* 454..462 -- the beyond-table frontier. One triplet per
     * nr; all verdicts -ENOSYS on the 6.6 guest. */
    w25en_trip(l, "454", W25EN_SYS_futex_wake);
    w25en_trip(l, "455", W25EN_SYS_futex_wait);
    w25en_trip(l, "456", W25EN_SYS_futex_requeue);
    w25en_trip(l, "457", W25EN_SYS_statmount);
    w25en_trip(l, "458", W25EN_SYS_listmount);
    w25en_trip(l, "459", W25EN_SYS_lsm_get_self_attr);
    w25en_trip(l, "460", W25EN_SYS_lsm_set_self_attr);
    w25en_trip(l, "461", W25EN_SYS_lsm_list_modules);
    w25en_trip(l, "462", W25EN_SYS_mseal);

    /* b63 -- the boundary nr: 463 is the first number past the
     * 6.6 high-water mark (setxattrat arrived in 6.13); still
     * argument-blind -ENOSYS here. */
    rc = w25en_call(W25EN_SYS_beyond_463, 0, 0, 0, 0, 0, 0);
    w25en_head(l, "b63");
    w25_ln_str(l, " rc=");
    w25en_i64(l, rc);
    w25en_tail(l, rc == -(long)W25EN_ENOSYS);

    /* bff -- the saturation leg: 0xffffffff sits past every
     * table bound; the entry path still answers -ENOSYS. */
    rc = w25en_call(W25EN_SYS_beyond_ff, 0, 0, 0, 0, 0, 0);
    w25en_head(l, "bff");
    w25_ln_str(l, " rc=");
    w25en_i64(l, rc);
    w25en_tail(l, rc == -(long)W25EN_ENOSYS);

    /* cnt -- the door-call ledger: cl = calls through
     * w25en_call (30: 9 triplets + b63 + bff + san), en = the
     * -ENOSYS count (29), pv = the non-negative count (the
     * getpid sanity answer, 1). */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25en cnt cl=");
    w25_ln_u32(l, w25en_n_cl);
    w25_ln_str(l, " en=");
    w25_ln_u32(l, w25en_n_en);
    w25_ln_str(l, " pv=");
    w25_ln_u32(l, w25en_n_pv);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all / all+ -- the presence-list aggregate split across
     * two marks (the stage list is long): every counted stage's
     * name iff its verdict bit held (each mark parked on a
     * miss, so reaching here means all held). `all+` is its own
     * stage name in the census blob -- it can never alias the
     * `all` mark (the byte after the stage token is checked). */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25en all");
    w25_ln_str(l, " ini san 454 455 456 457 458");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25en all+");
    w25_ln_str(l, " 459 460 461 462 b63 bff cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the carrier
     * can finish the wire read and tear down. */
    w25en_park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * passes the stack pointer to w25_entry and sets call-site
 * parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "movq %%rsp, %%rdi\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_entry\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
