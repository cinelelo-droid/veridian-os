/* w25-sched-affinity-init -- the guest-side
 * sched_setaffinity(203)/sched_getaffinity(204) driver for
 * the w25-sched-affinity lane. Runs as /init inside the
 * packed cpio (the w25 family precedent: a tiny static
 * -nostdlib persona, no busybox). The w25-sched sibling
 * already rode the doors' basic {cpu0} narrow/restore
 * round-trip (its aff/anr/ars legs); the affinity contract
 * itself -- the cpusetsize copy bound, the empty-vs-mixed
 * intersect refusal, the -EPERM/-ESRCH/-EFAULT taxonomy,
 * fork inheritance, and the cross-pid doors -- was never
 * the measured object. This persona claims exactly that
 * negative space. Every verdict below was first probed on
 * the host kernel (6.8.0-1061-aws) so the guest's wire
 * values have a second implementation's reading behind
 * them; where the two kernels differ (cpumask_size: 32 on
 * the guest build, 8 on the host build) the leg prints
 * the guest's own rc verbatim and the verdict binds the
 * guest-side shape. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   boo   getaffinity(0, 128, m) -> the boot mask:
 *         rc 32 (the guest build's cpumask_size), word0
 *         0000000000000001, popcount 1 -- under --smp 1
 *         only cpu0 is ever runnable.
 *   pid   getaffinity(getpid()) -> field-equal to boo:
 *         pid 0 and the persona's own pid name the same
 *         task.
 *   wrt   getaffinity(0, 64, m) on a 0xAA-filled buffer:
 *         rc 32 and bytes [32,64) still 0xAA -- the kernel
 *         copies out exactly cpumask_size, no more.
 *   nrm   getaffinity(0, {4,8,12,24}, m): the door's real
 *         size contract -- word alignment binds (4 and 12
 *         -> -EINVAL), and any aligned len under the
 *         kernel's 32-byte mask returns len itself, not
 *         cpumask_size: min(len, cpumask_size) per 6.6's
 *         sys_sched_getaffinity.
 *   zro   getaffinity(0, 0, m) -> -EINVAL.
 *   set   setaffinity(0, 32, {cpu0}) -> rc 0, then a
 *         getaffinity read-back: n=1. The only set the
 *         smp1 topology can accept.
 *   emt   setaffinity(0, 32, {}) -> -EINVAL: an empty
 *         intersect refuses.
 *   off   setaffinity(0, 32, {cpu200}) -> -EINVAL: every
 *         requested cpu is not-possible, the intersect
 *         is empty again.
 *   mix   setaffinity(0, 32, {cpu0,cpu200}) -> rc 0 +
 *         read-back n=1: a NON-empty intersect is not a
 *         refusal -- the mask silently narrows to the
 *         allowed part. The leg that separates "mask
 *         element invalid" from "whole request invalid".
 *   hib   setaffinity(0, 32, {cpu255}) -> -EINVAL: the
 *         top bit of the kernel's own mask size, same
 *         refusal class.
 *   szz   setaffinity(0, 0, {cpu0}) -> -EINVAL: size 0
 *         refuses before the mask is ever read.
 *   kid   fork a parked-on-pipe child; parent's
 *         getaffinity(child) field-equals the parent mask:
 *         fork inherits cpus_allowed.
 *   xst   setaffinity(child, 32, {cpu0}) rc 0 + a
 *         getaffinity(child) read-back n=1 -- the
 *         cross-pid set door on a live task.
 *   epm   the child drops to uid 65534 (setuid), then
 *         setaffinity(parent) -> -EPERM while
 *         getaffinity(parent) still reads rc 32 and its
 *         own self-set stays rc 0: the refusal names the
 *         target's creds, not the call. Verdicts ride
 *         back over the ack pipe (4 longs) so COM1 stays
 *         single-writer.
 *   esr   after the child exits and wait4 reaps it:
 *         getaffinity(child) -> -ESRCH AND
 *         setaffinity(child) -> -ESRCH -- both doors
 *         refuse a dead pid identically.
 *   eft   setaffinity + getaffinity on a bad user pointer
 *         -> -EFAULT each.
 *   eq0   the closing mask read: getaffinity(0, 128)
 *         field-equals boo -- every refusal above left the
 *         mask untouched (the stability witness).
 *   cls   teardown: the go/ack pipe fds close, u= counts
 *         rc==0 closes.
 *   cnt   the leg ledger: sa= setaffinity calls, ga=
 *         getaffinity calls, fx= fixture ops (pipe/fork/
 *         wait4/setuid/close/pipe-io across BOTH
 *         processes).
 *   all   the aggregate: every stage's verdict bit, in
 *         wire order.
 *
 * The honest bound: the wire claim per stage is the rc plus
 * the mask bytes the kernel copied into the persona's own
 * buffer. No kernel-internal state is asserted. Any failure
 * to mint a stage's own verdict emits `w25sa fail <stage>`
 * verbatim and parks -- `fail` sits between the prefix and
 * the stage name so no census needle can alias it (zero
 * exclusion guards by construction, the w25-madvise
 * precedent). Wire order is the causal order:
 *
 *   ini < boo < pid < wrt < nrm < zro < set < emt < off
 *   < mix < hib < szz < kid < xst < epm < esr < eft < eq0
 *   < cls < cnt < all
 *
 * Single-writer COM1 discipline: the child never touches
 * COM1 -- its epm verdicts ride the ack pipe and the
 * parent prints them. -nostdlib static binary -- the
 * radix-12 payload budget rules glibc statics out, same
 * as the rest of the w25 family.
 */
#include "w25-sched-affinity-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits
 * between the prefix and the stage name so the census
 * needles can never alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25sa fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. */
static void hush(struct w25_ln *ln)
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

/* The epm fixture: parked on the go pipe until the parent
 * has measured kid/xst, then drops to nobody and runs its
 * three doors. The four-long report rides the ack pipe --
 * the child never writes COM1 (single-writer discipline).
 * rep[0] setuid rc, rep[1] setaffinity(parent), rep[2]
 * setaffinity(self), rep[3] getaffinity(parent). */
static void affinity_kid(int go_r, int ack_w)
{
    struct w25sa_cpuset one, m;
    long rep[4];
    char b;

    while (w25_read(go_r, &b, 1) <= 0)
        ;
    rep[0] = w25sa_setuid(65534);
    w25sa_zero(&one);
    one.w[0] = 1;
    rep[1] = w25sa_setaffinity(w25_getppid(), 32, &one);
    rep[2] = w25sa_setaffinity(0, 32, &one);
    w25sa_zero(&m);
    rep[3] = w25sa_getaffinity(w25_getppid(), W25SA_SET_BYTES, &m);
    w25_write(ack_w, (char *)rep, sizeof(rep));
    w25_exit_group(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25sa_cpuset m, mr, boo, one;
    int go[2], ack[2];
    long rep[4];
    long r, r2, c, w;
    int st, ok, i, u_ok, ub;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_boo, v_pid, v_wrt, v_nrm, v_zro, v_set;
    int v_emt, v_off, v_mix, v_hib, v_szz, v_kid, v_xst;
    int v_epm, v_esr, v_eft, v_eq0, v_cls;
    unsigned long n_sa = 0, n_ga = 0, n_fx = 0, nb;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* boo -- the boot mask anchor every later leg compares
     * against: rc names the guest build's cpumask_size, n
     * the runnable set. */
    w25sa_zero(&boo);
    r = w25sa_getaffinity(0, W25SA_SET_BYTES, &boo);
    n_ga++;
    nb = w25sa_popcount(&boo);
    v_boo = (r == 32 && boo.w[0] == 1 && nb == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa boo rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " w0=");
    w25sa_hex16(&ln, boo.w[0]);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, nb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_boo);
    w25_ln_flush(&ln);
    if (!v_boo)
        fail(&ln, "boo");

    /* pid -- getpid() and pid 0 name the same task: the
     * field-equal read. */
    w25sa_zero(&mr);
    r = w25sa_getaffinity(w25_getpid(), W25SA_SET_BYTES, &mr);
    n_ga++;
    v_pid = (r == 32 && w25sa_eq(&mr, &boo));
    w25_ln_str(&ln, "veridian-ldd guest: w25sa pid rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " w0=");
    w25sa_hex16(&ln, mr.w[0]);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, w25sa_popcount(&mr));
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)w25sa_eq(&mr, &boo));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pid);
    w25_ln_flush(&ln);
    if (!v_pid)
        fail(&ln, "pid");

    /* wrt -- the copy bound: a 0xAA-filled buffer asks for
     * 64 bytes but the kernel writes exactly its own 32.
     * ub counts tail bytes still holding the sentinel. */
    {
        unsigned char *p = (unsigned char *)&mr;
        for (i = 0; i < W25SA_SET_BYTES; i++)
            p[i] = 0xAA;
    }
    r = w25sa_getaffinity(0, 64, &mr);
    n_ga++;
    ub = 0;
    {
        unsigned char *p = (unsigned char *)&mr;
        for (i = 32; i < 64; i++)
            ub += (p[i] == 0xAA);
    }
    v_wrt = (r == 32 && ub == 32 && mr.w[0] == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa wrt rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " ub=");
    w25_ln_u32(&ln, (unsigned long)ub);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_wrt);
    w25_ln_flush(&ln);
    if (!v_wrt)
        fail(&ln, "wrt");

    /* nrm -- the get-door's real size contract, probed at four
     * lens. 6.6's sys_sched_getaffinity: EINVAL when
     * len*8 < nr_cpu_ids or len is not word-aligned, else
     * min(len, cpumask_size). The mask it serves here is
     * 32 bytes; a 1-CPU possible set keeps nr_cpu_ids at 1,
     * so every word-aligned len below 32 returns len. */
    long r4, r8, r12, r24;

    w25sa_zero(&mr);
    r4 = w25sa_getaffinity(0, 4, &mr);
    w25sa_zero(&mr);
    r8 = w25sa_getaffinity(0, 8, &mr);
    w25sa_zero(&mr);
    r12 = w25sa_getaffinity(0, 12, &mr);
    w25sa_zero(&mr);
    r24 = w25sa_getaffinity(0, 24, &mr);
    n_ga += 4;
    v_nrm = (r4 == -22) && (r8 == 8) && (r12 == -22) && (r24 == 24);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa nrm r4=");
    w25sa_i64(&ln, r4);
    w25_ln_str(&ln, " r8=");
    w25sa_i64(&ln, r8);
    w25_ln_str(&ln, " r12=");
    w25sa_i64(&ln, r12);
    w25_ln_str(&ln, " r24=");
    w25sa_i64(&ln, r24);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_flush(&ln);
    if (!v_nrm)
        fail(&ln, "nrm");

    /* zro -- size 0 refuses on the get door too. */
    w25sa_zero(&mr);
    r = w25sa_getaffinity(0, 0, &mr);
    n_ga++;
    v_zro = (r == -22);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa zro rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_zro);
    w25_ln_flush(&ln);
    if (!v_zro)
        fail(&ln, "zro");

    /* set -- the only mask smp1 can take: {cpu0} in, then
     * the read-back proves the store. */
    w25sa_zero(&one);
    one.w[0] = 1;
    r = w25sa_setaffinity(0, 32, &one);
    n_sa++;
    w25sa_zero(&mr);
    r2 = w25sa_getaffinity(0, W25SA_SET_BYTES, &mr);
    n_ga++;
    nb = w25sa_popcount(&mr);
    v_set = (r == 0 && r2 == 32 && nb == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa set rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " rb=");
    w25sa_i64(&ln, r2);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, nb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_set);
    w25_ln_flush(&ln);
    if (!v_set)
        fail(&ln, "set");

    /* emt -- the empty intersect refuses. */
    w25sa_zero(&m);
    r = w25sa_setaffinity(0, 32, &m);
    n_sa++;
    v_emt = (r == -22);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa emt rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_emt);
    w25_ln_flush(&ln);
    if (!v_emt)
        fail(&ln, "emt");

    /* off -- a mask of only not-possible cpus: the
     * intersect is empty, same refusal class. */
    w25sa_zero(&m);
    m.w[3] = 1UL << 8; /* cpu 200 */
    r = w25sa_setaffinity(0, 32, &m);
    n_sa++;
    v_off = (r == -22);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa off rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_off);
    w25_ln_flush(&ln);
    if (!v_off)
        fail(&ln, "off");

    /* mix -- {cpu0, cpu200}: the intersect keeps cpu0, so
     * the call SUCCEEDS and the mask narrows. The leg that
     * separates element-level invalidity from a whole-call
     * refusal. */
    w25sa_zero(&m);
    m.w[0] = 1;
    m.w[3] = 1UL << 8;
    r = w25sa_setaffinity(0, 32, &m);
    n_sa++;
    w25sa_zero(&mr);
    r2 = w25sa_getaffinity(0, W25SA_SET_BYTES, &mr);
    n_ga++;
    nb = w25sa_popcount(&mr);
    v_mix = (r == 0 && r2 == 32 && nb == 1 && mr.w[0] == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa mix rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " rb=");
    w25sa_i64(&ln, r2);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, nb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mix);
    w25_ln_flush(&ln);
    if (!v_mix)
        fail(&ln, "mix");

    /* hib -- the top bit of the kernel's own mask window:
     * cpu255 is not-possible, same -EINVAL. */
    w25sa_zero(&m);
    m.w[3] = 1UL << 63; /* cpu 255 */
    r = w25sa_setaffinity(0, 32, &m);
    n_sa++;
    v_hib = (r == -22);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa hib rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_hib);
    w25_ln_flush(&ln);
    if (!v_hib)
        fail(&ln, "hib");

    /* szz -- size 0 refuses before the mask is read. */
    r = w25sa_setaffinity(0, 0, &one);
    n_sa++;
    v_szz = (r == -22);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa szz rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_szz);
    w25_ln_flush(&ln);
    if (!v_szz)
        fail(&ln, "szz");

    /* kid -- fork the pipe-parked child; the parent's
     * getaffinity on it must field-equal the parent mask:
     * cpus_allowed inherits across fork. */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sa kid pid=-1 ok=0");
        w25_ln_flush(&ln);
        fail(&ln, "kid");
    }
    n_fx += 2;
    c = w25_fork();
    n_fx++;
    if (c == 0)
        affinity_kid(go[0], ack[1]); /* noreturn */
    w25sa_zero(&mr);
    r = w25sa_getaffinity(c, W25SA_SET_BYTES, &mr);
    n_ga++;
    v_kid = (c > 0 && r == 32 && w25sa_eq(&mr, &boo));
    w25_ln_str(&ln, "veridian-ldd guest: w25sa kid pid=");
    w25sa_i64(&ln, c);
    w25_ln_str(&ln, " rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)w25sa_eq(&mr, &boo));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_kid);
    w25_ln_flush(&ln);
    if (!v_kid)
        fail(&ln, "kid");

    /* xst -- the cross-pid set door on a live task: set
     * {cpu0} on the child, read the child back. */
    r = w25sa_setaffinity(c, 32, &one);
    n_sa++;
    w25sa_zero(&mr);
    r2 = w25sa_getaffinity(c, W25SA_SET_BYTES, &mr);
    n_ga++;
    nb = w25sa_popcount(&mr);
    v_xst = (r == 0 && r2 == 32 && nb == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa xst rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " rb=");
    w25sa_i64(&ln, r2);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, nb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_xst);
    w25_ln_flush(&ln);
    if (!v_xst)
        fail(&ln, "xst");

    /* epm -- drop the child's creds and watch the doors:
     * set on the parent's task refuses -EPERM, get on the
     * same task still reads, self-set stays allowed. The
     * child's four verdicts ride the ack pipe. */
    r = w25_write(go[1], "g", 1);
    n_fx++;
    r2 = w25_read(ack[0], (char *)rep, sizeof(rep));
    n_fx++;
    v_epm = (r == 1 && r2 == (long)sizeof(rep) &&
             rep[0] == 0 && rep[1] == -1 && rep[2] == 0 &&
             rep[3] == 32);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa epm sur=");
    w25sa_i64(&ln, rep[0]);
    w25_ln_str(&ln, " psr=");
    w25sa_i64(&ln, rep[1]);
    w25_ln_str(&ln, " ssr=");
    w25sa_i64(&ln, rep[2]);
    w25_ln_str(&ln, " pgr=");
    w25sa_i64(&ln, rep[3]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_epm);
    w25_ln_flush(&ln);
    if (!v_epm)
        fail(&ln, "epm");

    /* esr -- after the child exits and wait4 reaps it, both
     * doors name the dead pid -ESRCH. */
    w = w25_wait4(c, &st, 0);
    n_fx++;
    w25sa_zero(&mr);
    r = w25sa_getaffinity(c, W25SA_SET_BYTES, &mr);
    n_ga++;
    r2 = w25sa_setaffinity(c, 32, &one);
    n_sa++;
    v_esr = (w == c && (st & 0x7f) == 0 && r == -3 && r2 == -3);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa esr w=");
    w25sa_i64(&ln, w);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, (unsigned long)((st >> 8) & 0xff));
    w25_ln_str(&ln, " grc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " src=");
    w25sa_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_esr);
    w25_ln_flush(&ln);
    if (!v_esr)
        fail(&ln, "esr");

    /* eft -- a bad user pointer refuses -EFAULT on both
     * doors. */
    r = w25sa_setaffinity(0, 32,
                        (const struct w25sa_cpuset *)
                            (unsigned long)0x1);
    n_sa++;
    r2 = w25sa_getaffinity(0, W25SA_SET_BYTES,
                           (struct w25sa_cpuset *)(unsigned long)0x1);
    n_ga++;
    v_eft = (r == -14 && r2 == -14);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa eft src=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " grc=");
    w25sa_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
    w25_ln_flush(&ln);
    if (!v_eft)
        fail(&ln, "eft");

    /* eq0 -- the closing read: every refusal left the mask
     * untouched (the stability witness against boo). */
    w25sa_zero(&mr);
    r = w25sa_getaffinity(0, W25SA_SET_BYTES, &mr);
    n_ga++;
    nb = w25sa_popcount(&mr);
    v_eq0 = (r == 32 && w25sa_eq(&mr, &boo) && nb == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa eq0 rc=");
    w25sa_i64(&ln, r);
    w25_ln_str(&ln, " w0=");
    w25sa_hex16(&ln, mr.w[0]);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, nb);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)w25sa_eq(&mr, &boo));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eq0);
    w25_ln_flush(&ln);
    if (!v_eq0)
        fail(&ln, "eq0");

    /* cls -- teardown: the go/ack pipe fds close; u=
     * counts rc==0 closes. */
    u_ok = (w25_close(go[0]) == 0) + (w25_close(go[1]) == 0) +
           (w25_close(ack[0]) == 0) + (w25_close(ack[1]) == 0);
    n_fx += 4;
    v_cls = (u_ok == 4);
    w25_ln_str(&ln, "veridian-ldd guest: w25sa cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: sa= setaffinity calls (eleven:
     * set/emt/off/mix/hib/szz/xst/esr/eft in the parent,
     * plus the child's psr/ssr), ga= getaffinity calls
     * (sixteen: boo/pid/wrt/nrm x4/zro/set-rb/mix-rb/kid/
     * xst-rb/esr/eft/eq0 in the parent plus the child's
     * pgr), fx= fixture ops (thirteen: pipe x2, fork,
     * go-write, ack-read, wait4, close x4 in the parent
     * plus the child's go-read/setuid/ack-write). */
    n_sa += 2;
    n_ga += 1;
    n_fx += 3;
    w25_ln_str(&ln, "veridian-ldd guest: w25sa cnt sa=");
    w25_ln_u32(&ln, n_sa);
    w25_ln_str(&ln, " ga=");
    w25_ln_u32(&ln, n_ga);
    w25_ln_str(&ln, " fx=");
    w25_ln_u32(&ln, n_fx);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln,
               (unsigned long)(n_sa == 11 && n_ga == 16 &&
                               n_fx == 13));
    w25_ln_flush(&ln);

    ok = v_ini && v_boo && v_pid && v_wrt && v_nrm && v_zro &&
         v_set && v_emt && v_off && v_mix && v_hib && v_szz &&
         v_kid && v_xst && v_epm && v_esr && v_eft && v_eq0 &&
         v_cls;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, the child's piped verdicts, mask bytes
     * the kernel wrote -- never a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25sa all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " boo=");
    w25_ln_u32(&ln, (unsigned long)v_boo);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)v_pid);
    w25_ln_str(&ln, " wrt=");
    w25_ln_u32(&ln, (unsigned long)v_wrt);
    w25_ln_str(&ln, " nrm=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_str(&ln, " zro=");
    w25_ln_u32(&ln, (unsigned long)v_zro);
    w25_ln_str(&ln, " set=");
    w25_ln_u32(&ln, (unsigned long)v_set);
    w25_ln_str(&ln, " emt=");
    w25_ln_u32(&ln, (unsigned long)v_emt);
    w25_ln_str(&ln, " off=");
    w25_ln_u32(&ln, (unsigned long)v_off);
    w25_ln_str(&ln, " mix=");
    w25_ln_u32(&ln, (unsigned long)v_mix);
    w25_ln_str(&ln, " hib=");
    w25_ln_u32(&ln, (unsigned long)v_hib);
    w25_ln_str(&ln, " szz=");
    w25_ln_u32(&ln, (unsigned long)v_szz);
    w25_ln_str(&ln, " kid=");
    w25_ln_u32(&ln, (unsigned long)v_kid);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, (unsigned long)v_xst);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)v_epm);
    w25_ln_str(&ln, " esr=");
    w25_ln_u32(&ln, (unsigned long)v_esr);
    w25_ln_str(&ln, " eft=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
    w25_ln_str(&ln, " eq0=");
    w25_ln_u32(&ln, (unsigned long)v_eq0);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc
 * init is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
