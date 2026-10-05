/* w25-posix-timer-init -- the guest-side POSIX-timer driver for
 * the w25-posix-timer lane. Runs as /init inside the packed cpio
 * (the w25-proc precedent: a tiny static persona, no busybox),
 * driving the guest kernel's POSIX per-process timer surface end
 * to end for the first time as a dedicated path:
 *
 *   rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER)
 *     -> timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL, signo=10,
 *        sigev_value = a 64-bit cookie) -> tidA
 *     -> timer_settime(tidA, one-shot 50ms)
 *     -> timer_gettime(tidA) armed: it_value nonzero (`gta`)
 *     -> ~50ms later the expiry posts a real signal: the kernel
 *        builds an rt_sigframe, enters the SA_SIGINFO handler --
 *        `dlv` (delivery facts: sig/sno/code/tid/ovr) then `hdl`
 *        (payload verdict incl. si_value round-trip of the
 *        caller's union sigval cookie and si_code == SI_TIMER)
 *     -> timer_gettime(tidA) post-expiry: it_value zero (`gtz`)
 *   then the deliberate handler-late overrun leg:
 *     -> rt_sigprocmask(SIG_BLOCK, usr1) (`blk`)
 *     -> timer_settime(tidA, 10ms/10ms repeating) (`rm2`)
 *     -> an ~85ms wait budget of blocked expirations coalescing
 *        onto one pending instance (the real masked span is
 *        flush-dominated: ~3,640 guest-ms on the raced clock,
 *        364 expirations at the 10ms interval)
 *     -> rt_sigprocmask(SIG_UNBLOCK) -> the pending signal
 *        delivers on the unblock return path: `odv` reports the
 *        si_overrun the kernel attached (>= 1 honest; a guest
 *        that cannot produce overruns prints the real 0)
 *     -> timer_getoverrun(tidA) (`gto`) -- the syscall's live
 *        read of the LATEST delivery's overrun residue (3 on the
 *        recorded run -- the timer kept delivering past the
 *        unblock, so this is not `odv`'s latched 364)
 *     -> timer_delete(tidA) (`del`) -> post-delete drain shows
 *        the hit count frozen (`dng` -- a deleted timer never
 *        fires again)
 *   then the repeating-timer leg on a fresh timer:
 *     -> timer_create -> tidB (`cr2`), settime 30ms/30ms (`rp2`)
 *     -> a ~95ms wait budget of live deliveries (the observed
 *        first->last stamp span ran ~3,603 guest-ms on the raced
 *        clock): 2+ deliveries, each interrupting nanosleep --
 *        the handler records CLOCK_MONOTONIC stamps of the first
 *        and last delivery (`rep` prints n, the two stamps, and
 *        the monotonic verdict)
 *     -> timer_delete(tidB) (`dl2`) -> drain -> hit count frozen
 *        (`neg` -- delete stops further delivery)
 *   then the never-armed-to-expiry negative:
 *     -> timer_create -> tidC, settime one-shot 60 SECONDS,
 *        timer_delete inside the arm window, then wait and
 *        confirm the count: hit count stays zero (`nvr` -- a
 *        deleted-before-first-expiry timer never fires)
 *   and the aggregate `all` line: every field derived from a
 *   recorded stage event, never a literal.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the first
 * counted marker, hush marks under the uncounted `w25nz` prefix.
 * Every counted `w25tm <stage>` mark emits only after its own rc
 * check passed (emit-after-check -- the F-W25EFD-REV-1 class
 * cannot exist here); an abort emits `w25tm fail <stage>`, a
 * line no `w25tm <stage> ` needle can alias. Handler-side emits
 * are bounded: `dlv`/`hdl`/`odv` print once each behind a
 * consumed emit flag -- the repeating stage's deliveries ride
 * counters and the `rep` line, not per-delivery wire traffic.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc.
 */
#include "w25-posix-timer-uart.h"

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
    w25_ln_str(ln, "veridian-ldd guest: w25tm fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-proc-init's hush; the marks emit
 * under the uncounted `w25nz` prefix so a garbled byte can never
 * bend the leg's per-stage census. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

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
 * the real clock source the whole leg rides. */
static unsigned long w25_mono_ns(void)
{
    struct w25_timespec t;
    t.tv_sec = 0;
    t.tv_nsec = 0;
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &t);
    return (unsigned long)t.tv_sec * 1000000000ul +
           (unsigned long)t.tv_nsec;
}

/* Sleep until CLOCK_MONOTONIC advances `ms` past now: deliveries
 * keep interrupting nanosleep (EINTR), so the loop measures the
 * clock itself, never the sleep count. The poll bound is the
 * honest bound -- a dead timebase ends the wait instead of
 * hanging the leg, and the stage fields then record the refusal
 * verbatim. */
static long w25tm_nsl;
static int w25tm_polls;

static void w25_wait_ms(unsigned long ms)
{
    unsigned long deadline = w25_mono_ns() + ms * 1000000ul;
    int polls = 0;
    while (w25_mono_ns() < deadline && ++polls < 6000) {
        w25tm_nsl = w25_nanosleep(0, 1000000);
        w25tm_polls = polls;
    }
}

/* The sigval cookie each timer arms with; the handler verifies
 * the full 8-byte word si_value carries. */
#define W25_COOKIE_A 0x25c0ffee1122aa55ul
#define W25_COOKIE_B 0x25c0ffeebb66cc33ul

/* Handler-side evidence the main flow prints after resume.
 * The guest's CLOCK_MONOTONIC races far past wall time on this
 * carrier, so an expiry can land between ANY two instructions --
 * including inside a main-side COM1 line flush. A handler that
 * wrote COM1 would interleave bytes mid-line, so the handler
 * never touches the wire: it routes the delivery onto its
 * timer's hit counter and snapshots the delivery fields into a
 * per-stage cell written exactly once (first route-1 hit = the
 * one-shot; second = the unblock-path coalesced delivery --
 * nothing delivers while the signal is masked, so the second
 * hit IS the overrun-context one). Main emits the `dlv`/`hdl`/
 * `odv` marks from the recorded fields at the next safe point;
 * the values exist only because the kernel entered user code
 * with a live siginfo -- the same facts an in-handler emit
 * would carry, minus the torn-line hazard. `expect` is the
 * sigval cookie the live stage armed. */
static volatile int w25tm_route;
static volatile unsigned long w25tm_expect;
static volatile int w25tm_hit[4];
static volatile unsigned long w25tm_t0, w25tm_tn;
static volatile int w25tm_ok_dlv, w25tm_ok_odv, w25tm_ok_rep;
static struct {
    int sig;
    int sno;
    int code;
    int tid;
    int ovr;
    unsigned long val;
    unsigned long ms;
} w25tm_f_dlv, w25tm_f_odv;

/* SA_SIGINFO handler: (sig, siginfo_t*, ucontext_t*). Reads the
 * raw fields straight off the kernel-built siginfo at the uapi
 * offsets (si_signo@0, si_code@8, si_tid@16, si_overrun@20,
 * si_sigval@24), routes the hit, latches the once-only stage
 * verdicts, and returns -- memory only, no syscalls besides the
 * clock read it does for the delivery stamp. */
static void w25tm_handler(int sig, void *info, void *uctx)
{
    const volatile int *si = (const volatile int *)info;
    int sno = si ? si[0] : -1;
    int code = si ? si[2] : -999;
    int tid = si ? si[4] : -1;
    int ovr = si ? si[5] : -1;
    unsigned long val = si ? *(const volatile unsigned long *)&si[6] : 0;
    unsigned long now = w25_mono_ns();
    int route = w25tm_route & 3;
    int n;
    int ok;
    (void)uctx;

    n = ++w25tm_hit[route];
    ok = (sig == W25_SIGUSR1 && sno == W25_SIGUSR1 &&
          code == W25_SI_TIMER && val == w25tm_expect);
    if (route == 1 && n == 1) {
        w25tm_f_dlv.sig = sig;
        w25tm_f_dlv.sno = sno;
        w25tm_f_dlv.code = code;
        w25tm_f_dlv.tid = tid;
        w25tm_f_dlv.ovr = ovr;
        w25tm_f_dlv.val = val;
        w25tm_f_dlv.ms = now / 1000000ul;
        w25tm_ok_dlv = ok;
    } else if (route == 1 && n == 2) {
        w25tm_f_odv.sig = sig;
        w25tm_f_odv.sno = sno;
        w25tm_f_odv.code = code;
        w25tm_f_odv.tid = tid;
        w25tm_f_odv.ovr = ovr;
        w25tm_f_odv.val = val;
        w25tm_f_odv.ms = now / 1000000ul;
        w25tm_ok_odv = ok && ovr >= 1;
    } else if (route == 2) {
        if (n == 1)
            w25tm_t0 = now;
        w25tm_tn = now;
        w25tm_ok_rep &= ok;
    }
}

/* The SA_RESTORER trampoline: the kernel points the sigframe's
 * return address here; handler `ret` lands on it and it issues
 * rt_sigreturn so the kernel restores the interrupted frame. */
static void w25tm_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

void w25_main(void)
{
    unsigned long act[4];
    unsigned long mask;
    struct w25_sigevent sev;
    struct w25_itimerspec its, cur;
    static struct w25_ln ln;
    unsigned int tidA = 0, tidB = 0, tidC = 0;
    long rc;
    long gto;
    long rc_ins = -999, rc_cre = -999, rc_arm = -999;
    long rc_blk = -999, rc_rm2 = -999, rc_unb = -999;
    long rc_del = -999, rc_cr2 = -999, rc_rp2 = -999;
    long rc_dl2 = -999;
    unsigned long v_ms;
    int ok, froz;
    int ok_gta = 0, ok_gtz = 0, ok_dng = 0, ok_rep = 0;
    int ok_neg = 0, ok_nvr = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25tm ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* Install the SA_SIGINFO+SA_RESTORER handler on SIGUSR1. */
    act[0] = (unsigned long)w25tm_handler;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25tm_restorer;
    act[3] = 0;
    rc = w25_rt_sigaction(W25_SIGUSR1, act, (unsigned long *)0);
    rc_ins = rc;
    if (rc != 0)
        fail(&ln, "ins");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm ins rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_flush(&ln);

    /* timer_create on CLOCK_MONOTONIC, SIGEV_SIGNAL signo 10,
     * sigval = the lane cookie. -ENOSYS here is the honest bound:
     * the refusal would emit `w25tm fail cre` and park -- the
     * census then records zero armed stages. */
    sev.value = W25_COOKIE_A;
    sev.signo = W25_SIGUSR1;
    sev.notify = W25_SIGEV_SIGNAL;
    rc = w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidA);
    rc_cre = rc;
    if (rc != 0)
        fail(&ln, "cre");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm cre rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_str(&ln, " tid=");
    w25_ln_u32(&ln, (unsigned long)tidA);
    w25_ln_flush(&ln);

    w25tm_route = 1;
    w25tm_expect = W25_COOKIE_A;

    /* Arm the 50ms one-shot, then read it_value back on the
     * adjacent syscall: the guest's monotonic clock races
     * orders of magnitude faster than wall time on this
     * carrier (~6.7s of guest-ms per COM1 line emit), so the
     * armed-read must run BEFORE the next line flush or the
     * 50ms arm expires inside the emit gap and the wire
     * honestly records v=0. */
    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 0;
    its.it_value.tv_sec = 0;
    its.it_value.tv_nsec = 50000000;
    rc = w25_timer_settime(tidA, 0, &its,
                           (struct w25_itimerspec *)0);
    rc_arm = rc;
    if (rc_arm != 0)
        fail(&ln, "arm");
    rc = w25_timer_gettime(tidA, &cur);
    v_ms = (unsigned long)cur.it_value.tv_sec * 1000ul +
           (unsigned long)cur.it_value.tv_nsec / 1000000ul;
    ok_gta = (rc == 0 && v_ms > 0);
    {
        long rc_gta = rc;
        w25_ln_str(&ln, "veridian-ldd guest: w25tm arm rc=");
        w25_ln_i64(&ln, rc_arm);
        w25_ln_str(&ln, " ns=");
        w25_ln_u32(&ln, (unsigned long)its.it_value.tv_nsec);
        w25_ln_str(&ln, " now=");
        w25_ln_u32(&ln, w25_mono_ns() / 1000000ul);
        w25_ln_flush(&ln);
        if (rc_gta != 0)
            fail(&ln, "gta");
        w25_ln_str(&ln, "veridian-ldd guest: w25tm gta rc=");
        w25_ln_i64(&ln, rc_gta);
        w25_ln_str(&ln, " v=");
        w25_ln_u32(&ln, v_ms);
        w25_ln_str(&ln, " ivn=");
        w25_ln_i64(&ln, (long)cur.it_value.tv_nsec);
        w25_ln_str(&ln, " now=");
        w25_ln_u32(&ln, w25_mono_ns() / 1000000ul);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_gta);
        w25_ln_flush(&ln);
    }

    /* Wait out the 50ms arm plus slack; the expiry posts the
     * signal and the handler latches the delivery fields into
     * w25tm_f_dlv (the observed clock races, so the wait's
     * guest-ms collapse -- the delivery, not the duration, is
     * the evidence). */
    w25_wait_ms(120);
    if (w25tm_hit[1] < 1) {
        /* Uncounted diagnosis: hit count + clock + last
         * nanosleep rc + poll count, so a missed delivery is
         * named from data, not guessed. */
        w25_ln_str(&ln, "veridian-ldd guest: w25nz dbg hit=");
        w25_ln_u32(&ln, (unsigned long)w25tm_hit[1]);
        w25_ln_str(&ln, " now=");
        w25_ln_u32(&ln, w25_mono_ns() / 1000000ul);
        w25_ln_str(&ln, " nsl=");
        w25_ln_i64(&ln, w25tm_nsl);
        w25_ln_str(&ln, " pol=");
        w25_ln_u32(&ln, (unsigned long)w25tm_polls);
        w25_ln_flush(&ln);
        fail(&ln, "dlv");
    }
    /* The one-shot delivery, verbatim from the handler's
     * once-only snapshot: sig/si_signo/si_code/si_tid/
     * si_overrun/delivery-stamp, then the payload verdict
     * (the full 8-byte si_value round-trip + SI_TIMER). */
    w25_ln_str(&ln, "veridian-ldd guest: w25tm dlv sig=");
    w25_ln_i64(&ln, w25tm_f_dlv.sig);
    w25_ln_str(&ln, " sno=");
    w25_ln_i64(&ln, w25tm_f_dlv.sno);
    w25_ln_str(&ln, " code=");
    w25_ln_i64(&ln, w25tm_f_dlv.code);
    w25_ln_str(&ln, " tid=");
    w25_ln_i64(&ln, w25tm_f_dlv.tid);
    w25_ln_str(&ln, " ovr=");
    w25_ln_i64(&ln, w25tm_f_dlv.ovr);
    w25_ln_str(&ln, " ms=");
    w25_ln_u32(&ln, w25tm_f_dlv.ms);
    w25_ln_flush(&ln);
    w25_ln_str(&ln, "veridian-ldd guest: w25tm hdl val=0x");
    w25_ln_hex16(&ln, w25tm_f_dlv.val);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)w25tm_ok_dlv);
    w25_ln_flush(&ln);

    /* timer_gettime on the spent one-shot: it_value zero. */
    rc = w25_timer_gettime(tidA, &cur);
    v_ms = (unsigned long)cur.it_value.tv_sec * 1000ul +
           (unsigned long)cur.it_value.tv_nsec / 1000000ul;
    ok_gtz = (rc == 0 && v_ms == 0);
    if (rc != 0)
        fail(&ln, "gtz");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm gtz rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_u32(&ln, v_ms);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_gtz);
    w25_ln_flush(&ln);

    /* The deliberate handler-late overrun leg: mask SIGUSR1,
     * re-arm tidA repeating 10ms/10ms, hold ~85ms -- a wait
     * budget, not the window: the real masked span is
     * flush-dominated (~3,640 guest-ms on the raced clock, 364
     * expirations at the 10ms interval) and the expirations
     * coalesce onto the one pending standard-signal instance. */
    mask = W25_SIGBIT(W25_SIGUSR1);
    rc = w25_rt_sigprocmask(W25_SIG_BLOCK, &mask,
                          (unsigned long *)0);
    rc_blk = rc;
    if (rc != 0)
        fail(&ln, "blk");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm blk rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_flush(&ln);

    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 10000000;
    its.it_value.tv_sec = 0;
    its.it_value.tv_nsec = 10000000;
    rc = w25_timer_settime(tidA, 0, &its,
                           (struct w25_itimerspec *)0);
    rc_rm2 = rc;
    if (rc != 0)
        fail(&ln, "rm2");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm rm2 rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ns=");
    w25_ln_u32(&ln, (unsigned long)its.it_interval.tv_nsec);
    w25_ln_flush(&ln);

    w25_wait_ms(85);

    /* Unblock: the coalesced pending signal delivers on this
     * syscall's return path -- the handler latches it as the
     * second route-1 hit (nothing can deliver while masked, so
     * hit #2 is by construction the overrun-context delivery
     * carrying the accumulated si_overrun). */
    rc = w25_rt_sigprocmask(W25_SIG_UNBLOCK, &mask,
                          (unsigned long *)0);
    rc_unb = rc;
    if (rc != 0)
        fail(&ln, "unb");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm unb rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25tm_hit[1]);
    w25_ln_flush(&ln);
    if (w25tm_hit[1] < 2)
        fail(&ln, "odv");
    /* The overrun-context delivery, verbatim from the
     * handler's once-only snapshot: si_overrun >= 1 is the
     * honest handler-late overrun claim -- the raw field is
     * what the wire records. */
    w25_ln_str(&ln, "veridian-ldd guest: w25tm odv sig=");
    w25_ln_i64(&ln, w25tm_f_odv.sig);
    w25_ln_str(&ln, " sno=");
    w25_ln_i64(&ln, w25tm_f_odv.sno);
    w25_ln_str(&ln, " code=");
    w25_ln_i64(&ln, w25tm_f_odv.code);
    w25_ln_str(&ln, " tid=");
    w25_ln_i64(&ln, w25tm_f_odv.tid);
    w25_ln_str(&ln, " ovr=");
    w25_ln_i64(&ln, w25tm_f_odv.ovr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)w25tm_ok_odv);
    w25_ln_flush(&ln);

    /* timer_getoverrun's own read is the LIVE latest-delivery
     * overrun residue on the still-armed timer (3 on the
     * recorded run -- tidA kept delivering past the unblock, so
     * this is not `odv`'s latched 364). */
    gto = w25_timer_getoverrun(tidA);
    if (gto < 0)
        fail(&ln, "gto");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm gto rc=");
    w25_ln_i64(&ln, gto < 0 ? gto : 0);
    w25_ln_str(&ln, " gto=");
    w25_ln_i64(&ln, gto);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)(gto >= 1 && w25tm_ok_odv));
    w25_ln_flush(&ln);

    /* Delete tidA, then prove the deleted timer never fires:
     * drain the in-flight window, freeze the hit count, wait a
     * further multi-interval window, compare. */
    rc = w25_timer_delete(tidA);
    rc_del = rc;
    if (rc != 0)
        fail(&ln, "del");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm del rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_flush(&ln);

    w25_wait_ms(40);
    {
        int held = w25tm_hit[1];
        w25_wait_ms(70);
        froz = (w25tm_hit[1] == held);
    }
    ok_dng = froz;
    if (!froz)
        fail(&ln, "dng");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm dng n=");
    w25_ln_u32(&ln, (unsigned long)w25tm_hit[1]);
    w25_ln_str(&ln, " fz=");
    w25_ln_u32(&ln, (unsigned long)froz);
    w25_ln_flush(&ln);

    /* The repeating-timer leg on a fresh timer: 30ms/30ms, a
     * ~95ms wait budget of live deliveries (the observed
     * first->last stamp span ran ~3,603 guest-ms on the raced
     * clock). */
    sev.value = W25_COOKIE_B;
    sev.signo = W25_SIGUSR1;
    sev.notify = W25_SIGEV_SIGNAL;
    rc = w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidB);
    rc_cr2 = rc;
    if (rc != 0)
        fail(&ln, "cr2");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm cr2 rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_str(&ln, " tid=");
    w25_ln_u32(&ln, (unsigned long)tidB);
    w25_ln_flush(&ln);

    w25tm_ok_rep = 1;
    w25tm_expect = W25_COOKIE_B;
    w25tm_route = 2;

    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 30000000;
    its.it_value.tv_sec = 0;
    its.it_value.tv_nsec = 30000000;
    rc = w25_timer_settime(tidB, 0, &its,
                           (struct w25_itimerspec *)0);
    rc_rp2 = rc;
    if (rc != 0)
        fail(&ln, "rp2");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm rp2 rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_str(&ln, " ns=");
    w25_ln_u32(&ln, (unsigned long)its.it_interval.tv_nsec);
    w25_ln_flush(&ln);

    w25_wait_ms(95);

    /* Recurring expiry observed: n deliveries with monotonic
     * CLOCK_MONOTONIC stamps recorded inside the handler, plus
     * each route-2 hit's siginfo verdict AND-folded into
     * w25tm_ok_rep (a wrong COOKIE_B now fails the leg). */
    ok_rep = (w25tm_hit[2] >= 2 && w25tm_tn >= w25tm_t0 &&
              w25tm_ok_rep);
    if (!ok_rep)
        fail(&ln, "rep");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm rep n=");
    w25_ln_u32(&ln, (unsigned long)w25tm_hit[2]);
    w25_ln_str(&ln, " a=");
    w25_ln_u32(&ln, w25tm_t0 / 1000000ul);
    w25_ln_str(&ln, " b=");
    w25_ln_u32(&ln, w25tm_tn / 1000000ul);
    w25_ln_str(&ln, " mono=");
    w25_ln_u32(&ln, (unsigned long)(w25tm_tn >= w25tm_t0));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rep);
    w25_ln_flush(&ln);

    /* Delete tidB, then prove delete stops further delivery. */
    rc = w25_timer_delete(tidB);
    rc_dl2 = rc;
    if (rc != 0)
        fail(&ln, "dl2");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm dl2 rc=");
    w25_ln_i64(&ln, rc);
    w25_ln_flush(&ln);

    w25_wait_ms(40);
    {
        int held = w25tm_hit[2];
        w25_wait_ms(70);
        froz = (w25tm_hit[2] == held);
    }
    ok_neg = froz;
    if (!froz)
        fail(&ln, "neg");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm neg n=");
    w25_ln_u32(&ln, (unsigned long)w25tm_hit[2]);
    w25_ln_str(&ln, " fz=");
    w25_ln_u32(&ln, (unsigned long)froz);
    w25_ln_flush(&ln);

    /* The never-fired negative: create, arm 60 SECONDS, delete
     * on the adjacent syscalls, wait, and read the hit count.
     * The racing guest clock makes a ~60ms arm window
     * unwinnable for the delete (the expiry lands before the
     * delete syscall can enter the kernel), so the arm is
     * long and the `w=` field records the guest-ms between
     * the arm and the delete's return -- < 60000 by
     * construction, i.e. the delete provably landed inside
     * the arm window. A timer deleted before first expiry
     * never fires: hit count stays zero. */
    sev.value = W25_COOKIE_B;
    sev.signo = W25_SIGUSR1;
    sev.notify = W25_SIGEV_SIGNAL;
    rc = w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidC);
    if (rc == 0) {
        unsigned long t_arm;
        its.it_interval.tv_sec = 0;
        its.it_interval.tv_nsec = 0;
        its.it_value.tv_sec = 60;
        its.it_value.tv_nsec = 0;
        w25tm_route = 3;
        t_arm = w25_mono_ns();
        rc = w25_timer_settime(tidC, 0, &its,
                               (struct w25_itimerspec *)0);
        if (rc == 0)
            rc = w25_timer_delete(tidC);
        /* Window in guest-ms between arming and the delete
         * having run; must sit under the 60s arm for the
         * never-fires claim to bind. */
        ok_nvr = (w25_mono_ns() - t_arm) < 60000000000ul;
        v_ms = (w25_mono_ns() - t_arm) / 1000000ul;
    } else {
        v_ms = 0;
        ok_nvr = 0;
    }
    if (rc != 0)
        fail(&ln, "nvr");
    w25_wait_ms(120);
    ok_nvr = ok_nvr && (w25tm_hit[3] == 0);
    if (!ok_nvr)
        fail(&ln, "nvr");
    w25_ln_str(&ln, "veridian-ldd guest: w25tm nvr fz=");
    w25_ln_u32(&ln, (unsigned long)(w25tm_hit[3] == 0));
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, (unsigned long)w25tm_hit[3]);
    w25_ln_str(&ln, " w=");
    w25_ln_u32(&ln, v_ms);
    w25_ln_flush(&ln);

    w25tm_route = 0;

    ok = rc_ins == 0 && rc_cre == 0 && rc_arm == 0 && ok_gta &&
         w25tm_hit[1] >= 1 && w25tm_ok_dlv && ok_gtz &&
         rc_blk == 0 && rc_rm2 == 0 && rc_unb == 0 &&
         w25tm_ok_odv && gto >= 1 && rc_del == 0 && ok_dng &&
         rc_cr2 == 0 && rc_rp2 == 0 && ok_rep && rc_dl2 == 0 &&
         ok_neg && ok_nvr;
    /* Every stage field derives from a recorded event: ins is the
     * install rc, cre/cr2 the create rcs, arm/rm2/rp2 the settime
     * rcs, gta/gtz the gettime verdicts, dlv/hdl/odv the handler-
     * latched payload verdicts, blk/unb the mask rcs, gto the
     * syscall's overrun read, del/dl2 the delete rcs, dng/neg/
     * nvr the frozen-window verdicts, rep the recurring-delivery
     * verdict. A skipped or failed stage changes the printed
     * number -- nothing is a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25tm all ins=");
    w25_ln_u32(&ln, (unsigned long)(rc_ins == 0));
    w25_ln_str(&ln, " cre=");
    w25_ln_u32(&ln, (unsigned long)(rc_cre == 0));
    w25_ln_str(&ln, " arm=");
    w25_ln_u32(&ln, (unsigned long)(rc_arm == 0));
    w25_ln_str(&ln, " gta=");
    w25_ln_u32(&ln, (unsigned long)ok_gta);
    w25_ln_str(&ln, " dlv=");
    w25_ln_u32(&ln, (unsigned long)(w25tm_hit[1] >= 1));
    w25_ln_str(&ln, " hdl=");
    w25_ln_u32(&ln, (unsigned long)w25tm_ok_dlv);
    w25_ln_str(&ln, " gtz=");
    w25_ln_u32(&ln, (unsigned long)ok_gtz);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, (unsigned long)(rc_blk == 0));
    w25_ln_str(&ln, " rm2=");
    w25_ln_u32(&ln, (unsigned long)(rc_rm2 == 0));
    w25_ln_str(&ln, " unb=");
    w25_ln_u32(&ln, (unsigned long)(rc_unb == 0));
    w25_ln_str(&ln, " odv=");
    w25_ln_u32(&ln, (unsigned long)w25tm_ok_odv);
    w25_ln_str(&ln, " gto=");
    w25_ln_u32(&ln, (unsigned long)(gto >= 1));
    w25_ln_str(&ln, " del=");
    w25_ln_u32(&ln, (unsigned long)(rc_del == 0));
    w25_ln_str(&ln, " dng=");
    w25_ln_u32(&ln, (unsigned long)ok_dng);
    w25_ln_str(&ln, " cr2=");
    w25_ln_u32(&ln, (unsigned long)(rc_cr2 == 0));
    w25_ln_str(&ln, " rp2=");
    w25_ln_u32(&ln, (unsigned long)(rc_rp2 == 0));
    w25_ln_str(&ln, " rep=");
    w25_ln_u32(&ln, (unsigned long)ok_rep);
    w25_ln_str(&ln, " dl2=");
    w25_ln_u32(&ln, (unsigned long)(rc_dl2 == 0));
    w25_ln_str(&ln, " neg=");
    w25_ln_u32(&ln, (unsigned long)ok_neg);
    w25_ln_str(&ln, " nvr=");
    w25_ln_u32(&ln, (unsigned long)ok_nvr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init
 * is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
