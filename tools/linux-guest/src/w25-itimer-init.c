/* w25-itimer-init -- the guest-side setitimer(2)/getitimer(2)
 * driver for the w25-itimer lane. Runs as /init inside the
 * packed cpio (the w25 family precedent: a tiny static
 * -nostdlib persona, no busybox). No setitimer/getitimer or
 * SIGALRM/SIGVTALRM/SIGPROF mark exists anywhere in the tree --
 * the itimer surface is unexercised until this persona. The
 * chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   ins   rt_sigaction(SIGALRM, SA_SIGINFO|SA_RESTORER) -> rc 0
 *   inv   rt_sigaction(SIGVTALRM, ...) -> rc 0
 *   inp   rt_sigaction(SIGPROF, ...) -> rc 0
 *   arm   setitimer(ITIMER_REAL, one-shot 50ms) -> rc 0
 *   gta   getitimer(ITIMER_REAL) on the adjacent syscall,
 *         it_value nonzero / it_interval zero (read BEFORE the
 *         emit -- the guest clock races ~6000x wall on this
 *         carrier, so the armed read must not cross a flush
 *         gap).
 *   dlv   the 50ms one-shot expiry posts a real SIGALRM: the
 *         kernel builds the rt_sigframe and enters the
 *         SA_SIGINFO handler -- the latched delivery facts
 *         (sig/sno/code verbatim, the hit count) print here.
 *   gtz   getitimer post-expiry: it_value zero (spent).
 *   blk   rt_sigprocmask(SIG_BLOCK, alrm) -> rc 0
 *   rm2   setitimer(ITIMER_REAL, 10ms/10ms periodic) -> rc 0
 *   mwt   the masked window: deliveries while blocked coalesce
 *         onto the ONE pending standard-signal instance -- the
 *         hit count holds zero across the whole masked span.
 *   unb   SIG_UNBLOCK -> the coalesced pending instance lands
 *         on the unblock's return path: delta == 1 exactly
 *         (many expirations collapsed; standard signals carry
 *         no queue count).
 *   rep   live periodic deliveries continue: n >= 2 further
 *         hits with CLOCK_MONOTONIC stamps a<=b.
 *   dsr   disarm: setitimer(ITIMER_REAL, zero it_value) -> rc 0
 *   fro   drain window: the hit count freezes (a disarmed
 *         timer never fires again).
 *   old   the old_value out-param leg: arm REAL 40ms then
 *         setitimer(80ms, old=&ov) on the ADJACENT syscall --
 *         ov.it_value reports the previous arm's nonzero
 *         residue verbatim (oms=); then disarm.
 *   vt    setitimer(ITIMER_VIRTUAL, 40ms one-shot) -> rc 0
 *   vdv   SIGVTALRM delivered: VIRTUAL only ticks while the
 *         process runs in USER mode, so the wait is a pure
 *         userspace spin (no sleeps -- sleeping burns zero
 *         virtual time). Facts verbatim.
 *   vgz   getitimer(ITIMER_VIRTUAL) spent: it_value zero.
 *   prf   setitimer(ITIMER_PROF, 40ms one-shot) -> rc 0
 *   pdv   SIGPROF delivered: PROF counts utime+stime, so the
 *         same spin (plus its clock_gettime polls) burns it.
 *   ebv   setitimer(which=3) -> -EINVAL verbatim (which past
 *         ITIMER_PROF).
 *   egl   getitimer(which=3) -> -EINVAL verbatim.
 *   etv   setitimer(REAL, tv_usec=-1) -> -EINVAL verbatim
 *         (timeval_valid refuses the malformed timeval).
 *   cnt   the leg ledger: st=/gt= per-syscall counts, dl= the
 *         total deliveries seen across all routes.
 *   all   aggregate; park.
 *
 * The honest bound: any -ENOSYS (the door is not wired) at ANY
 * door emits `w25it fail <stage>` verbatim and parks -- the
 * refusal is the record, never a fabricated pass.
 *
 * Single-writer COM1 discipline: this persona never forks, and
 * the signal handler NEVER touches the wire -- the guest's
 * CLOCK_MONOTONIC races orders of magnitude past wall time on
 * this carrier, so an expiry can land between ANY two
 * instructions including mid-flush; the handler routes the hit
 * onto per-route counters and latches once-only fact cells,
 * and the main flow emits the marks at safe points (the
 * w25-posix-timer convention). Every counted `w25it <stage>`
 * mark emits AFTER its own rc check; `fail` sits between the
 * prefix and the stage name so no census needle can alias it.
 * Wire order is the causal order:
 *
 *   ini < ins < inv < inp < arm < gta < dlv < gtz < blk < rm2
 *   < mwt < unb < rep < dsr < fro < old < vt < vdv < vgz < prf
 *   < pdv < ebv < egl < etv < cnt < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-posix-timer.
 */
#include "w25-itimer-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits between
 * the prefix and the stage name so the census needles can never
 * alias it (zero exclusion guards by construction). */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25it fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25nz` prefix so a
 * garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty nodes the hush
 * opens. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25nz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25nz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* CLOCK_MONOTONIC in ns -- the guest tick (w24-guest-tick) is
 * the real clock source the leg's waits ride. */
static unsigned long w25it_mono_ns(void)
{
    struct w25_timespec t;
    t.tv_sec = 0;
    t.tv_nsec = 0;
    w25it_clock_gettime(W25IT_CLOCK_MONOTONIC, &t);
    return (unsigned long)t.tv_sec * 1000000000ul +
           (unsigned long)t.tv_nsec;
}

/* Sleep until CLOCK_MONOTONIC advances `ms` past now:
 * deliveries keep interrupting nanosleep (EINTR), so the loop
 * measures the clock itself, never the sleep count. The poll
 * bound is the honest bound -- a dead timebase ends the wait
 * instead of hanging the leg. */
static long w25it_nsl;
static int w25it_polls;

static void w25_wait_ms(unsigned long ms)
{
    unsigned long deadline = w25it_mono_ns() + ms * 1000000ul;
    int polls = 0;
    while (w25it_mono_ns() < deadline && ++polls < 6000) {
        w25it_nsl = w25_nanosleep(0, 1000000);
        w25it_polls = polls;
    }
}

/* Pure-userspace spin: the clock to burn is the process's own
 * utime (ITIMER_VIRTUAL) or utime+stime (ITIMER_PROF) -- a
 * nanosleep spends neither, so the wait grinds a register loop
 * and only polls the monotonic deadline (and the hit flag)
 * once per chunk. `sp` records the chunks the wait consumed. */
static volatile unsigned long w25it_sink;

static unsigned long w25it_burn(volatile int *hit, long chunks_max,
                               unsigned long ms_deadline)
{
    unsigned long sp = 0;
    unsigned long deadline = w25it_mono_ns() + ms_deadline * 1000000ul;
    unsigned long i;
    while (*hit == 0 && sp < (unsigned long)chunks_max) {
        for (i = 0; i < 65536; i++)
            w25it_sink += (unsigned long)i * 3 + 1;
        sp++;
        if (w25it_mono_ns() > deadline)
            break;
    }
    return sp;
}

/* Handler-side evidence the main flow prints at safe points.
 * The handler never touches COM1 (a mid-flush delivery would
 * tear a line): it routes the hit onto hit[route], latches the
 * first delivery's facts into the route's once-only cell, and
 * records the first/last CLOCK_MONOTONIC stamps for the
 * periodic leg. `route` selects the expectation:
 *   1 = ITIMER_REAL one-shot (SIGALRM), 2 = ITIMER_REAL
 *   periodic (SIGALRM), 3 = ITIMER_VIRTUAL (SIGVTALRM),
 *   4 = ITIMER_PROF (SIGPROF), 5 = the old_value leg's brief
 *   re-arm (SIGALRM sink), 0 = disarmed sink.
 */
static volatile int w25it_route;
static volatile int w25it_hit[8];
static volatile unsigned long w25it_t0, w25it_tn;
static volatile int w25it_ok[8];
static volatile int w25it_dl;

static struct {
    int sig;
    int sno;
    int code;
    int pid;
    unsigned long ms;
} w25it_f_dlv, w25it_f_unb, w25it_f_vdv, w25it_f_pdv;

/* Expected signo per route. */
static int w25it_expect(int route)
{
    if (route == 3)
        return W25IT_SIGVTALRM;
    if (route == 4)
        return W25IT_SIGPROF;
    return W25IT_SIGALRM;
}

/* SA_SIGINFO handler: (sig, siginfo_t*, ucontext_t*). Reads the
 * raw fields straight off the kernel-built siginfo at the uapi
 * offsets (si_signo@0, si_code@8, si_pid@16 for the privileged
 * send), routes the hit, latches the once-only fact cell, and
 * returns -- memory only, besides the clock read for the
 * delivery stamp. */
static void w25it_handler(int sig, void *info, void *uctx)
{
    const volatile int *si = (const volatile int *)info;
    int sno = si ? si[0] : -1;
    int code = si ? si[2] : -999;
    int pid = si ? si[4] : -1;
    unsigned long now = w25it_mono_ns();
    int route = w25it_route & 7;
    int n;
    int ok;
    (void)uctx;

    w25it_dl++;
    n = ++w25it_hit[route];
    ok = (sig == w25it_expect(route) && sno == w25it_expect(route));
    w25it_ok[route] &= ok;
    if (n == 1) {
        struct {
            int sig;
            int sno;
            int code;
            int pid;
            unsigned long ms;
        } *f = (void *)0;
        if (route == 1)
            f = (void *)&w25it_f_dlv;
        else if (route == 2)
            f = (void *)&w25it_f_unb;
        else if (route == 3)
            f = (void *)&w25it_f_vdv;
        else if (route == 4)
            f = (void *)&w25it_f_pdv;
        if (f) {
            f->sig = sig;
            f->sno = sno;
            f->code = code;
            f->pid = pid;
            f->ms = now / 1000000ul;
        }
    }
    if (route == 2) {
        if (w25it_t0 == 0)
            w25it_t0 = now;
        w25it_tn = now;
    }
}

/* The SA_RESTORER trampoline: the kernel points the sigframe's
 * return address here; handler `ret` lands on it and it issues
 * rt_sigreturn so the kernel restores the interrupted frame. */
static void w25it_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

/* itimerval in ms: the stage fields print the rounded ms the
 * kernel reported back. */
static unsigned long w25it_val_ms(const struct w25it_itimerval *v)
{
    return (unsigned long)v->it_value.tv_sec * 1000ul +
           (unsigned long)v->it_value.tv_usec / 1000ul;
}

static unsigned long w25it_ivl_ms(const struct w25it_itimerval *v)
{
    return (unsigned long)v->it_interval.tv_sec * 1000ul +
           (unsigned long)v->it_interval.tv_usec / 1000ul;
}

void w25_main(void)
{
    unsigned long act[4];
    unsigned long mask;
    struct w25it_itimerval itv, cur, oldv;
    static struct w25_ln ln;
    long rc;
    long rc_ins = -999, rc_inv = -999, rc_inp = -999;
    long rc_arm = -999, rc_gtz = -999, rc_blk = -999;
    long rc_rm2 = -999, rc_unb = -999, rc_dsr = -999;
    long rc_oar = -999, rc_ost = -999, rc_ods = -999;
    long rc_vt = -999, rc_vgz = -999, rc_prf = -999;
    long rc_ebv = -999, rc_egl = -999, rc_etv = -999;
    unsigned long v_ms, oms;
    int ok, froz;
    int h0, h1;
    int ok_gta = 0, ok_dlv = 0, ok_mwt = 0, ok_unb = 0;
    int ok_rep = 0, ok_fro = 0, ok_old = 0, ok_vdv = 0;
    int ok_vgz = 0, ok_pdv = 0;
    unsigned long sp;
    int n_st = 0, n_gt = 0;

    w25_ln_reset(&ln);
    hush(&ln);
    for (rc = 0; rc < 8; rc++)
        w25it_ok[rc] = 1;

    w25_ln_str(&ln, "veridian-ldd guest: w25it ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    /* Install the SA_SIGINFO+SA_RESTORER handlers on SIGALRM,
     * SIGVTALRM and SIGPROF -- all three defaults are fatal, so
     * the installs precede every arm. */
    act[0] = (unsigned long)w25it_handler;
    act[1] = W25IT_SA_SIGINFO | W25IT_SA_RESTORER;
    act[2] = (unsigned long)w25it_restorer;
    act[3] = 0;
    rc = w25_rt_sigaction(W25IT_SIGALRM, act, (unsigned long *)0);
    rc_ins = rc;
    if (rc != 0)
        fail(&ln, "ins");
    w25_ln_str(&ln, "veridian-ldd guest: w25it ins rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    rc = w25_rt_sigaction(W25IT_SIGVTALRM, act,
                        (unsigned long *)0);
    rc_inv = rc;
    if (rc != 0)
        fail(&ln, "inv");
    w25_ln_str(&ln, "veridian-ldd guest: w25it inv rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    rc = w25_rt_sigaction(W25IT_SIGPROF, act, (unsigned long *)0);
    rc_inp = rc;
    if (rc != 0)
        fail(&ln, "inp");
    w25_ln_str(&ln, "veridian-ldd guest: w25it inp rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    /* Arm the 50ms one-shot on ITIMER_REAL, then read it_value
     * back on the adjacent syscall: the guest's monotonic
     * clock races orders of magnitude past wall time on this
     * carrier, so the armed read must run BEFORE the next line
     * flush or the arm expires inside the emit gap and the
     * wire honestly records v=0. */
    w25it_route = 1;
    itv.it_interval.tv_sec = 0;
    itv.it_interval.tv_usec = 0;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = 50000;
    rc = w25it_setitimer(W25IT_ITIMER_REAL, &itv,
                       (struct w25it_itimerval *)0);
    n_st++;
    rc_arm = rc;
    if (rc_arm != 0)
        fail(&ln, "arm");
    rc = w25it_getitimer(W25IT_ITIMER_REAL, &cur);
    n_gt++;
    v_ms = w25it_val_ms(&cur);
    ok_gta = (rc == 0 && v_ms > 0 && v_ms <= 50 &&
              w25it_ivl_ms(&cur) == 0);
    {
        long rc_gta = rc;
        w25_ln_str(&ln, "veridian-ldd guest: w25it arm rc=");
        w25it_ln_i64(&ln, rc_arm);
        w25_ln_str(&ln, " us=");
        w25_ln_u32(&ln, (unsigned long)itv.it_value.tv_usec);
        w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        if (rc_gta != 0)
            fail(&ln, "gta");
        w25_ln_str(&ln, "veridian-ldd guest: w25it gta rc=");
        w25it_ln_i64(&ln, rc_gta);
        w25_ln_str(&ln, " v=");
        w25_ln_u32(&ln, v_ms);
        w25_ln_str(&ln, " iv=");
        w25_ln_u32(&ln, w25it_ivl_ms(&cur));
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_gta);
        w25_ln_flush(&ln);
    }
    if (!ok_gta)
        fail(&ln, "gta");

    /* Wait out the 50ms arm plus slack; the expiry posts
     * SIGALRM and the handler latches the delivery facts into
     * w25it_f_dlv (the clock races, so the wait's guest-ms
     * collapse -- the delivery, not the duration, is the
     * evidence). */
    w25_wait_ms(120);
    if (w25it_hit[1] < 1) {
        /* Uncounted diagnosis: hit count + clock + last
         * nanosleep rc + poll count, so a missed delivery is
         * named from data, not guessed. */
        w25_ln_str(&ln, "veridian-ldd guest: w25nz dbg hit=");
        w25_ln_u32(&ln, (unsigned long)w25it_hit[1]);
        w25_ln_str(&ln, " now=");
        w25_ln_u32(&ln, w25it_mono_ns() / 1000000ul);
        w25_ln_str(&ln, " nsl=");
        w25it_ln_i64(&ln, w25it_nsl);
        w25_ln_str(&ln, " pol=");
        w25_ln_u32(&ln, (unsigned long)w25it_polls);
        w25_ln_flush(&ln);
        fail(&ln, "dlv");
    }
    /* The one-shot delivery, verbatim from the handler's
     * once-only snapshot: signo/siginfo.si_signo/si_code/si_pid
     * and the delivery stamp. si_code is printed verbatim --
     * the privileged kernel send reads SI_KERNEL (0x80 == 128)
     * on this ABI. */
    ok_dlv = (w25it_ok[1] && w25it_f_dlv.sig == W25IT_SIGALRM &&
              w25it_f_dlv.sno == W25IT_SIGALRM);
    w25_ln_str(&ln, "veridian-ldd guest: w25it dlv sig=");
    w25it_ln_i64(&ln, w25it_f_dlv.sig);
    w25_ln_str(&ln, " sno=");
    w25it_ln_i64(&ln, w25it_f_dlv.sno);
    w25_ln_str(&ln, " code=");
    w25it_ln_i64(&ln, w25it_f_dlv.code);
    w25_ln_str(&ln, " pid=");
    w25it_ln_i64(&ln, w25it_f_dlv.pid);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25it_hit[1]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_dlv);
    w25_ln_flush(&ln);
    if (!ok_dlv)
        fail(&ln, "dlv");

    /* getitimer on the spent one-shot: it_value zero. */
    rc = w25it_getitimer(W25IT_ITIMER_REAL, &cur);
    n_gt++;
    v_ms = w25it_val_ms(&cur);
    ok = (rc == 0 && v_ms == 0);
    rc_gtz = rc;
    if (rc != 0)
        fail(&ln, "gtz");
    w25_ln_str(&ln, "veridian-ldd guest: w25it gtz rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_u32(&ln, v_ms);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);
    if (!ok)
        fail(&ln, "gtz");

    /* The standard-signal coalescing leg: mask SIGALRM, re-arm
     * REAL repeating 10ms/10ms, hold a masked window -- the
     * expirations during the window collapse onto the ONE
     * pending instance (standard signals carry no queue
     * count). */
    mask = W25_SIGBIT(W25IT_SIGALRM);
    rc = w25_rt_sigprocmask(W25IT_SIG_BLOCK, &mask,
                          (unsigned long *)0);
    rc_blk = rc;
    if (rc != 0)
        fail(&ln, "blk");
    w25_ln_str(&ln, "veridian-ldd guest: w25it blk rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    itv.it_interval.tv_sec = 0;
    itv.it_interval.tv_usec = 10000;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = 10000;
    w25it_route = 2;
    w25it_t0 = 0;
    w25it_tn = 0;
    rc = w25it_setitimer(W25IT_ITIMER_REAL, &itv,
                       (struct w25it_itimerval *)0);
    n_st++;
    rc_rm2 = rc;
    if (rc != 0)
        fail(&ln, "rm2");
    w25_ln_str(&ln, "veridian-ldd guest: w25it rm2 rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " us=");
    w25_ln_u32(&ln, (unsigned long)itv.it_interval.tv_usec);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    /* The masked window: the hit count must hold ZERO across
     * the whole span -- nothing may deliver while blocked. */
    h0 = w25it_hit[2];
    {
        unsigned long w0 = w25it_mono_ns();
        w25_wait_ms(100);
        v_ms = (w25it_mono_ns() - w0) / 1000000ul;
    }
    h1 = w25it_hit[2];
    ok_mwt = (h0 == 0 && h1 == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25it mwt w=");
    w25_ln_u32(&ln, v_ms);
    w25_ln_str(&ln, " h0=");
    w25_ln_u32(&ln, (unsigned long)h0);
    w25_ln_str(&ln, " h1=");
    w25_ln_u32(&ln, (unsigned long)h1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_mwt);
    w25_ln_flush(&ln);
    if (!ok_mwt)
        fail(&ln, "mwt");

    /* Unblock: the coalesced pending instance delivers on this
     * syscall's return path. Read the hit delta IMMEDIATELY on
     * return -- delta == 1 is the many-expirations-to-one
     * collapse verbatim; further periodic hits continue after
     * the read (they count into rep, not into the delta). */
    rc = w25_rt_sigprocmask(W25IT_SIG_UNBLOCK, &mask,
                          (unsigned long *)0);
    rc_unb = rc;
    h1 = w25it_hit[2];
    ok_unb = (rc == 0 && h1 == 1);
    if (rc != 0)
        fail(&ln, "unb");
    w25_ln_str(&ln, "veridian-ldd guest: w25it unb rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)h1);
    w25_ln_str(&ln, " sig=");
    w25it_ln_i64(&ln, w25it_f_unb.sig);
    w25_ln_str(&ln, " code=");
    w25it_ln_i64(&ln, w25it_f_unb.code);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_unb);
    w25_ln_flush(&ln);
    if (!ok_unb)
        fail(&ln, "unb");

    /* Live periodic deliveries continue: >= 2 further hits
     * inside the wait budget, each stamping CLOCK_MONOTONIC. */
    h0 = w25it_hit[2];
    w25_wait_ms(95);
    ok_rep = (w25it_hit[2] >= h0 + 2 && w25it_tn >= w25it_t0 &&
              w25it_t0 != 0 && w25it_ok[2]);
    if (!ok_rep)
        fail(&ln, "rep");
    w25_ln_str(&ln, "veridian-ldd guest: w25it rep n=");
    w25_ln_u32(&ln, (unsigned long)w25it_hit[2]);
    w25_ln_str(&ln, " a=");
    w25_ln_u32(&ln, w25it_t0 / 1000000ul);
    w25_ln_str(&ln, " b=");
    w25_ln_u32(&ln, w25it_tn / 1000000ul);
    w25_ln_str(&ln, " mono=");
    w25_ln_u32(&ln, (unsigned long)(w25it_tn >= w25it_t0));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rep);
    w25_ln_flush(&ln);

    /* Disarm: it_value zero stops the periodic. */
    itv.it_interval.tv_sec = 0;
    itv.it_interval.tv_usec = 0;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = 0;
    rc = w25it_setitimer(W25IT_ITIMER_REAL, &itv,
                       (struct w25it_itimerval *)0);
    n_st++;
    rc_dsr = rc;
    if (rc != 0)
        fail(&ln, "dsr");
    w25_ln_str(&ln, "veridian-ldd guest: w25it dsr rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    /* The drain window: drain in-flight edges, freeze the
     * count, wait a further multi-interval window, compare. A
     * disarmed timer never fires again. */
    w25_wait_ms(40);
    {
        int held = w25it_hit[2];
        w25_wait_ms(70);
        froz = (w25it_hit[2] == held);
    }
    ok_fro = froz;
    if (!froz)
        fail(&ln, "fro");
    w25_ln_str(&ln, "veridian-ldd guest: w25it fro n=");
    w25_ln_u32(&ln, (unsigned long)w25it_hit[2]);
    w25_ln_str(&ln, " fz=");
    w25_ln_u32(&ln, (unsigned long)froz);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    /* The old_value out-param leg on a fresh route: arm REAL
     * 40ms, then setitimer(80ms, old=&ov) on the adjacent
     * syscall -- ov.it_value reports the PREVIOUS arm's nonzero
     * residue verbatim; then disarm. No emits between the
     * calls: the raced clock would burn the 40ms arm inside an
     * emit gap (emit-adjacent, like arm/gta). */
    w25it_route = 5;
    itv.it_interval.tv_sec = 0;
    itv.it_interval.tv_usec = 0;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = 40000;
    rc_oar = w25it_setitimer(W25IT_ITIMER_REAL, &itv,
                           (struct w25it_itimerval *)0);
    n_st++;
    itv.it_value.tv_usec = 80000;
    rc_ost = w25it_setitimer(W25IT_ITIMER_REAL, &itv, &oldv);
    n_st++;
    oms = w25it_val_ms(&oldv);
    itv.it_value.tv_usec = 0;
    rc_ods = w25it_setitimer(W25IT_ITIMER_REAL, &itv,
                           (struct w25it_itimerval *)0);
    n_st++;
    ok_old = (rc_oar == 0 && rc_ost == 0 && rc_ods == 0 &&
              oms > 0 && oms <= 40);
    w25_ln_str(&ln, "veridian-ldd guest: w25it old rc=");
    w25it_ln_i64(&ln, rc_ost);
    w25_ln_str(&ln, " oms=");
    w25_ln_u32(&ln, oms);
    w25_ln_str(&ln, " iv=");
    w25_ln_u32(&ln, w25it_ivl_ms(&oldv));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_old);
    w25_ln_flush(&ln);
    if (!ok_old)
        fail(&ln, "old");

    /* ITIMER_VIRTUAL: the cpu timer only ticks while the
     * process executes in USER mode -- the wait is a pure
     * userspace spin (no nanosleep; sleeping burns zero
     * virtual time). The clock_gettime deadline poll rides
     * stime, which VIRTUAL does not count. */
    w25it_route = 3;
    itv.it_interval.tv_sec = 0;
    itv.it_interval.tv_usec = 0;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = 40000;
    rc = w25it_setitimer(W25IT_ITIMER_VIRTUAL, &itv,
                       (struct w25it_itimerval *)0);
    n_st++;
    rc_vt = rc;
    if (rc != 0)
        fail(&ln, "vt");
    w25_ln_str(&ln, "veridian-ldd guest: w25it vt rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " us=");
    w25_ln_u32(&ln, (unsigned long)itv.it_value.tv_usec);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    sp = w25it_burn(&w25it_hit[3], 6000, 2000);
    ok_vdv = (w25it_hit[3] >= 1 && w25it_ok[3] &&
              w25it_f_vdv.sig == W25IT_SIGVTALRM &&
              w25it_f_vdv.sno == W25IT_SIGVTALRM);
    w25_ln_str(&ln, "veridian-ldd guest: w25it vdv sig=");
    w25it_ln_i64(&ln, w25it_f_vdv.sig);
    w25_ln_str(&ln, " sno=");
    w25it_ln_i64(&ln, w25it_f_vdv.sno);
    w25_ln_str(&ln, " code=");
    w25it_ln_i64(&ln, w25it_f_vdv.code);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25it_hit[3]);
    w25_ln_str(&ln, " sp=");
    w25_ln_u32(&ln, sp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_vdv);
    w25_ln_flush(&ln);
    if (!ok_vdv)
        fail(&ln, "vdv");

    /* getitimer on the spent virtual timer: it_value zero. */
    rc = w25it_getitimer(W25IT_ITIMER_VIRTUAL, &cur);
    n_gt++;
    v_ms = w25it_val_ms(&cur);
    ok_vgz = (rc == 0 && v_ms == 0);
    rc_vgz = rc;
    if (rc != 0)
        fail(&ln, "vgz");
    w25_ln_str(&ln, "veridian-ldd guest: w25it vgz rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_u32(&ln, v_ms);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_vgz);
    w25_ln_flush(&ln);
    if (!ok_vgz)
        fail(&ln, "vgz");

    /* ITIMER_PROF: utime+stime -- the same spin burns it (the
     * deadline polls' clock_gettime syscalls count too). */
    w25it_route = 4;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = 40000;
    rc = w25it_setitimer(W25IT_ITIMER_PROF, &itv,
                       (struct w25it_itimerval *)0);
    n_st++;
    rc_prf = rc;
    if (rc != 0)
        fail(&ln, "prf");
    w25_ln_str(&ln, "veridian-ldd guest: w25it prf rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " us=");
    w25_ln_u32(&ln, (unsigned long)itv.it_value.tv_usec);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    sp = w25it_burn(&w25it_hit[4], 6000, 2000);
    ok_pdv = (w25it_hit[4] >= 1 && w25it_ok[4] &&
              w25it_f_pdv.sig == W25IT_SIGPROF &&
              w25it_f_pdv.sno == W25IT_SIGPROF);
    w25_ln_str(&ln, "veridian-ldd guest: w25it pdv sig=");
    w25it_ln_i64(&ln, w25it_f_pdv.sig);
    w25_ln_str(&ln, " sno=");
    w25it_ln_i64(&ln, w25it_f_pdv.sno);
    w25_ln_str(&ln, " code=");
    w25it_ln_i64(&ln, w25it_f_pdv.code);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25it_hit[4]);
    w25_ln_str(&ln, " sp=");
    w25_ln_u32(&ln, sp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pdv);
    w25_ln_flush(&ln);
    if (!ok_pdv)
        fail(&ln, "pdv");

    w25it_route = 0;

    /* The refusal doors, verbatim: a which past ITIMER_PROF is
     * -EINVAL on both syscalls; a malformed timeval
     * (tv_usec = -1 fails timeval_valid) is -EINVAL on
     * setitimer. */
    rc = w25it_setitimer(3, &itv, (struct w25it_itimerval *)0);
    n_st++;
    rc_ebv = rc;
    w25_ln_str(&ln, "veridian-ldd guest: w25it ebv rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)(rc == -W25IT_EINVAL));
    w25_ln_flush(&ln);

    rc = w25it_getitimer(3, &cur);
    n_gt++;
    rc_egl = rc;
    w25_ln_str(&ln, "veridian-ldd guest: w25it egl rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)(rc == -W25IT_EINVAL));
    w25_ln_flush(&ln);

    itv.it_interval.tv_sec = 0;
    itv.it_interval.tv_usec = 0;
    itv.it_value.tv_sec = 0;
    itv.it_value.tv_usec = -1;
    rc = w25it_setitimer(W25IT_ITIMER_REAL, &itv,
                       (struct w25it_itimerval *)0);
    n_st++;
    rc_etv = rc;
    w25_ln_str(&ln, "veridian-ldd guest: w25it etv rc=");
    w25it_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)(rc == -W25IT_EINVAL));
    w25_ln_flush(&ln);

    /* The leg ledger: per-syscall call counts + the total
     * deliveries the handler counted across all routes. */
    w25_ln_str(&ln, "veridian-ldd guest: w25it cnt st=");
    w25_ln_u32(&ln, (unsigned long)n_st);
    w25_ln_str(&ln, " gt=");
    w25_ln_u32(&ln, (unsigned long)n_gt);
    w25_ln_str(&ln, " dl=");
    w25_ln_u32(&ln, (unsigned long)w25it_dl);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    ok = rc_ins == 0 && rc_inv == 0 && rc_inp == 0 &&
         rc_arm == 0 && ok_gta && ok_dlv && rc_gtz == 0 &&
         rc_blk == 0 && rc_rm2 == 0 && ok_mwt && rc_unb == 0 &&
         ok_unb && ok_rep && rc_dsr == 0 && ok_fro && ok_old &&
         rc_vt == 0 && ok_vdv && rc_vgz == 0 && rc_prf == 0 &&
         ok_pdv && rc_ebv == -W25IT_EINVAL &&
         rc_egl == -W25IT_EINVAL && rc_etv == -W25IT_EINVAL;
    /* Every stage field derives from a recorded event: ins/inv/
     * inp are the install rcs, arm/rm2/dsr/vt/prf the setitimer
     * rcs, gta/gtz/vgz the getitimer verdicts, dlv/unb/vdv/pdv
     * the handler-latched delivery verdicts, blk/unb the mask
     * rcs, mwt/fro the windowed-hit verdicts, old the
     * old_value readback, ebv/egl/etv the -EINVAL doors. A
     * skipped or failed stage changes the printed number --
     * nothing is a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25it all ini=1 ins=");
    w25_ln_u32(&ln, (unsigned long)(rc_ins == 0));
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)(rc_inv == 0));
    w25_ln_str(&ln, " inp=");
    w25_ln_u32(&ln, (unsigned long)(rc_inp == 0));
    w25_ln_str(&ln, " arm=");
    w25_ln_u32(&ln, (unsigned long)(rc_arm == 0));
    w25_ln_str(&ln, " gta=");
    w25_ln_u32(&ln, (unsigned long)ok_gta);
    w25_ln_str(&ln, " dlv=");
    w25_ln_u32(&ln, (unsigned long)ok_dlv);
    w25_ln_str(&ln, " gtz=");
    w25_ln_u32(&ln, (unsigned long)(rc_gtz == 0));
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, (unsigned long)(rc_blk == 0));
    w25_ln_str(&ln, " rm2=");
    w25_ln_u32(&ln, (unsigned long)(rc_rm2 == 0));
    w25_ln_str(&ln, " mwt=");
    w25_ln_u32(&ln, (unsigned long)ok_mwt);
    w25_ln_str(&ln, " unb=");
    w25_ln_u32(&ln, (unsigned long)ok_unb);
    w25_ln_str(&ln, " rep=");
    w25_ln_u32(&ln, (unsigned long)ok_rep);
    w25_ln_str(&ln, " dsr=");
    w25_ln_u32(&ln, (unsigned long)(rc_dsr == 0));
    w25_ln_str(&ln, " fro=");
    w25_ln_u32(&ln, (unsigned long)ok_fro);
    w25_ln_str(&ln, " old=");
    w25_ln_u32(&ln, (unsigned long)ok_old);
    w25_ln_str(&ln, " vt=");
    w25_ln_u32(&ln, (unsigned long)(rc_vt == 0));
    w25_ln_str(&ln, " vdv=");
    w25_ln_u32(&ln, (unsigned long)ok_vdv);
    w25_ln_str(&ln, " vgz=");
    w25_ln_u32(&ln, (unsigned long)ok_vgz);
    w25_ln_str(&ln, " prf=");
    w25_ln_u32(&ln, (unsigned long)(rc_prf == 0));
    w25_ln_str(&ln, " pdv=");
    w25_ln_u32(&ln, (unsigned long)ok_pdv);
    w25_ln_str(&ln, " ebv=");
    w25_ln_u32(&ln, (unsigned long)(rc_ebv == -W25IT_EINVAL));
    w25_ln_str(&ln, " egl=");
    w25_ln_u32(&ln, (unsigned long)(rc_egl == -W25IT_EINVAL));
    w25_ln_str(&ln, " etv=");
    w25_ln_u32(&ln, (unsigned long)(rc_etv == -W25IT_EINVAL));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* _start: enter w25_main; a return is impossible (park). */
void _start(void)
{
    w25_main();
    for (;;)
        ;
}
