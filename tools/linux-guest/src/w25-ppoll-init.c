/* w25-ppoll-init -- the guest-side ppoll(2)/pselect6(2) driver
 * for the w25-ppoll lane. Runs as /init inside the packed cpio
 * (the w25 family precedent: a tiny static -nostdlib persona,
 * no busybox). No ppoll or pselect6 mark exists anywhere in the
 * tree -- the precise-timeout polling surface is unexercised
 * until this persona. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   ins   rt_sigaction(SIGALRM, SA_SIGINFO|SA_RESTORER) -- the
 *         real-signal machinery the masked and -EINTR legs
 *         ride (the w25-itimer delivery shape, memory-only).
 *   sp    socketpair(AF_UNIX, SOCK_DGRAM, 0): sv[0]/sv[1] --
 *         a write-side byte makes the peer poll-ready on
 *         demand.
 *   pip   pipe(2): an empty read end -- the fd that never
 *         goes ready, so timeout expiry legs answer rc=0.
 *   tfc   timerfd_create(CLOCK_MONOTONIC): the kernel-timer
 *         readiness source.
 *   tfd   timerfd_settime 60ms one-shot, then
 *         ppoll(tfd,POLLIN,300ms) -> rc=1, revents POLLIN,
 *         read() returns the 8-byte expiration count
 *         exp=1; el= records the guest-time wake verbatim.
 *   slp   ppoll(NULL, 0, {0,60500000}): the NULL-fd pure
 *         sleep -- ns-precision ask (60.5ms is not a jiffy
 *         multiple), rc=0 after the window; el= the
 *         measured elapsed ms, bounded below by the ask (a
 *         wait cannot expire early); the upper side is
 *         guest-scheduler latency and is recorded, never
 *         asserted -- the w24-guest-tick lesson.
 *   rdy   write one byte into sv[0], then
 *         ppoll(sv[1],POLLIN,300ms) -> rc=1 on the ready
 *         byte, revents POLLIN; the byte is drained.
 *   tmo   ppoll(pipe_r,POLLIN,55ms) -> rc=0: the empty pipe's
 *         expiry leg, el= bounded below by the ask.
 *   msk   the sigmask install+drain+restore leg: arm
 *         ITIMER_REAL 60ms, then
 *         ppoll(NULL,0,300ms,{SIGALRM}) -- the mask blocks
 *         delivery inside the window so the wait runs its full
 *         timeout (rc=0, el>=200), and the pending SIGALRM
 *         drains on the mask-restore return path: the handler
 *         has already run when control resumes (h1=1);
 *         el>=200 proves the wait ran its window. sig=
 *         sno=14 code=128 are the latched si_signo/si_code.
 *   ein   the honest -EINTR leg: arm ITIMER_REAL 50ms, then
 *         ppoll(NULL,0,400ms) with no mask -- a real signal
 *         arrives mid-wait and the call answers rc=-4; the
 *         handler has run (hit=2).
 *   psr   pselect6 same-shape ready leg: write a byte, then
 *         pselect6(sv1+1, {sv1},,,,300ms,NULL) -> rc=1, the
 *         bit set in readfds on return.
 *   pst   pselect6 pure-sleep: pselect6(0,NULL,NULL,NULL,
 *         {0,65250000},NULL) -> rc=0, el>=65.
 *   psm   pselect6 masked leg: arm ITIMER_REAL 60ms, then
 *         pselect6(0,NULL,NULL,NULL,300ms,&{mask,8}) -- the
 *         two-word pack form -- same verdict as msk: rc=0,
 *         hit=3 on return, el>=200.
 *   eiv   ppoll bad timespec {0, 1000000000} -> -EINVAL.
 *   eis   pselect6 bad timespec {0, 1000000000} -> -EINVAL.
 *   efa   ppoll unmapped fds pointer -> -EFAULT.
 *   efb   pselect6 unmapped readfds pointer -> -EFAULT.
 *   cls   teardown closes (sv0, sv1, pipe r/w, tfd) -- u= the
 *         count of rc==0.
 *   cnt   the leg ledger: pp= ppoll calls, ps= pselect6 calls,
 *         tm= timerfd doors, st= setitimer arms, dl= deliveries
 *         the handler latched.
 *   all   aggregate; park.
 *
 * The honest bound: any failure to mint a stage's own verdict
 * emits `w25pp fail <stage>` verbatim and parks -- `fail` sits
 * between the prefix and the stage name so no census needle
 * can alias it (zero exclusion guards by construction, same
 * as w25-itimer/w25-mremap). Wire order is the causal order:
 *
 *   ini < ins < sp < pip < tfc < tfd < slp < rdy < tmo < msk
 *   < ein < psr < pst < psm < eiv < eis < efa < efb < cls
 *   < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks; the
 * SA_SIGINFO handler is memory-only (latch siginfo facts + a
 * hit counter, return) so every mark emits from the main flow
 * after its own rc check. The elapsed fields ride
 * CLOCK_MONOTONIC -- the w24-guest-tick clocksource -- and
 * every temporal claim is the syscall's own verdict: the guest
 * clock races the wall, so bounds are syscall-rc + window
 * pairs, never durations alone.
 */
#include "w25-ppoll-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits between
 * the prefix and the stage name so the census needles can never
 * alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25pp fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25rz` prefix so a
 * garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty nodes. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25rz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25rz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25rz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25rz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* CLOCK_MONOTONIC in ns -- the guest tick (w24-guest-tick) is
 * the real clocksource every elapsed-window bound rides. */
static unsigned long w25pp_mono_ns(void)
{
    struct w25_timespec t;
    t.tv_sec = 0;
    t.tv_nsec = 0;
    w25pp_clock_gettime(W25PP_CLOCK_MONOTONIC, &t);
    return (unsigned long)t.tv_sec * 1000000000ul +
           (unsigned long)t.tv_nsec;
}

static unsigned long w25pp_el_ms(unsigned long t0, unsigned long t1)
{
    return (t1 - t0) / 1000000ul;
}

/* Handler-side evidence, memory only: the delivery count and
 * the latest delivery's latched facts. sig/arg (rdi) is the
 * vector's signal number; sno/code/pid come straight off the
 * kernel-built siginfo at the uapi offsets (si_signo@0,
 * si_code@8, si_pid@16). The handler never touches COM1 --
 * a mid-flush delivery would tear a line. */
static volatile int w25pp_hit;
static volatile int w25pp_f_sig, w25pp_f_sno, w25pp_f_code,
    w25pp_f_pid;

static void w25pp_handler(int sig, void *info, void *uctx)
{
    const volatile int *si = (const volatile int *)info;
    (void)uctx;
    w25pp_hit++;
    w25pp_f_sig = sig;
    w25pp_f_sno = si ? si[0] : -999;
    w25pp_f_code = si ? si[2] : -999;
    w25pp_f_pid = si ? si[4] : -1;
}

/* The SA_RESTORER trampoline: the kernel points the sigframe's
 * return address here; handler `ret` lands on it and it issues
 * rt_sigreturn so the kernel restores the interrupted frame. */
static void w25pp_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

/* One-shot ITIMER_REAL arm in microseconds -- the real signal
 * that either stays pending inside a masked window (msk, psm)
 * or cuts an unmasked wait short (ein). */
static long w25pp_arm_alarm(long usec)
{
    struct w25pp_itimerval nv;
    nv.it_interval.tv_sec = 0;
    nv.it_interval.tv_usec = 0;
    nv.it_value.tv_sec = usec / 1000000;
    nv.it_value.tv_usec = usec % 1000000;
    return w25pp_setitimer(W25PP_ITIMER_REAL, &nv, 0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    int sv[2] = { -1, -1 };
    int pf[2] = { -1, -1 };
    int tfd = -1;
    int u_ok = 0;
    long r, rr;
    int ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_ins, v_sp, v_pip, v_tfc, v_tfd, v_slp, v_rdy;
    int v_tmo, v_msk, v_ein, v_psr, v_pst, v_psm;
    int v_eiv, v_eis, v_efa, v_efb, v_cls;
    /* the leg ledger */
    unsigned long n_pp = 0, n_ps = 0, n_tm = 0, n_st = 0;
    unsigned long mask_alrm;
    struct w25pp_sigpack pack;
    struct w25pp_pollfd fds1[1];
    struct w25pp_itimerspec it;
    struct w25_timespec ts;
    unsigned long rdset[16];
    unsigned long t0, t1, el, elus;
    unsigned long exps;
    long h0;
    unsigned long act[4];

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* ins -- install the SA_SIGINFO SIGALRM handler the signal
     * legs ride. act = { handler, flags, restorer, mask } over
     * the 32-byte kernel sigaction; sigsetsize is 8. */
    act[0] = (unsigned long)w25pp_handler;
    act[1] = W25PP_SA_SIGINFO | W25PP_SA_RESTORER;
    act[2] = (unsigned long)w25pp_restorer;
    act[3] = 0;
    r = w25_rt_sigaction(W25PP_SIGALRM, act, 0);
    v_ins = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp ins rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ins);
    w25_ln_flush(&ln);
    if (!v_ins)
        fail(&ln, "ins");

    /* sp -- the AF_UNIX datagram socketpair: a byte into
     * sv[0] makes sv[1] poll POLLIN-ready. */
    r = w25pp_socketpair(W25PP_AF_UNIX, W25PP_SOCK_DGRAM, 0, sv);
    v_sp = (r == 0 && sv[0] >= 0 && sv[1] >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp sp rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " a=");
    w25_ln_u32(&ln, (unsigned long)sv[0]);
    w25_ln_str(&ln, " b=");
    w25_ln_u32(&ln, (unsigned long)sv[1]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sp);
    w25_ln_flush(&ln);
    if (!v_sp)
        fail(&ln, "sp");

    /* pip -- the empty pipe: the read end never goes ready. */
    r = w25_pipe(pf);
    v_pip = (r == 0 && pf[0] >= 0 && pf[1] >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp pip rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " r=");
    w25_ln_u32(&ln, (unsigned long)pf[0]);
    w25_ln_str(&ln, " w=");
    w25_ln_u32(&ln, (unsigned long)pf[1]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_flush(&ln);
    if (!v_pip)
        fail(&ln, "pip");

    /* tfc -- the CLOCK_MONOTONIC timerfd the readiness leg
     * waits on. */
    r = w25pp_timerfd_create(W25PP_CLOCK_MONOTONIC, 0);
    n_tm++;
    tfd = (int)r;
    v_tfc = (r >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp tfc rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " fd=");
    w25_ln_u32(&ln, r >= 0 ? (unsigned long)r : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_tfc);
    w25_ln_flush(&ln);
    if (!v_tfc)
        fail(&ln, "tfc");

    /* tfd -- arm a 60ms one-shot, ppoll until ready, read the
     * expiration count. */
    it.it_interval.tv_sec = 0;
    it.it_interval.tv_nsec = 0;
    it.it_value.tv_sec = 0;
    it.it_value.tv_nsec = 60000000;
    r = w25pp_timerfd_settime(tfd, 0, &it, 0);
    n_tm++;
    fds1[0].fd = tfd;
    fds1[0].events = W25PP_POLLIN;
    fds1[0].revents = 0;
    ts.tv_sec = 0;
    ts.tv_nsec = 300000000;
    t0 = w25pp_mono_ns();
    rr = w25pp_ppoll(fds1, 1, &ts, 0);
    n_pp++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    exps = 0;
    if (rr == 1)
        w25_read(tfd, (char *)&exps, 8);
    v_tfd = (r == 0 && rr == 1 &&
             (fds1[0].revents & W25PP_POLLIN) != 0 &&
             exps == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp tfd rc=");
    w25pp_ln_i64(&ln, rr);
    w25_ln_str(&ln, " rv=");
    w25_ln_u32(&ln, (unsigned long)(fds1[0].revents & 0xffff));
    w25_ln_str(&ln, " exp=");
    w25_ln_u32(&ln, exps);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_tfd);
    w25_ln_flush(&ln);
    if (!v_tfd)
        fail(&ln, "tfd");

    /* slp -- the NULL-fd pure sleep: the 60.5ms ask rides the
     * ns-precision timespec field and the us-resolution elapsed
     * field binds the asked value's microsecond form, so a
     * ms-floor-truncating door (answering at 60.0ms) is caught
     * and not only a jiffy-early one. */
    ts.tv_sec = 0;
    ts.tv_nsec = 60500000;
    t0 = w25pp_mono_ns();
    r = w25pp_ppoll(0, 0, &ts, 0);
    n_pp++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    elus = (t1 - t0) / 1000ul;
    v_slp = (r == 0 && el >= 60 && elus >= 60500);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp slp rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " ns=");
    w25_ln_u32(&ln, 60500000ul);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " elus=");
    w25_ln_u32(&ln, elus);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_slp);
    w25_ln_flush(&ln);
    if (!v_slp)
        fail(&ln, "slp");

    /* rdy -- a byte into sv[0] makes sv[1] POLLIN-ready; the
     * wait returns immediately against a 300ms ceiling. */
    w25_write(sv[0], "x", 1);
    fds1[0].fd = sv[1];
    fds1[0].events = W25PP_POLLIN;
    fds1[0].revents = 0;
    ts.tv_sec = 0;
    ts.tv_nsec = 300000000;
    t0 = w25pp_mono_ns();
    r = w25pp_ppoll(fds1, 1, &ts, 0);
    n_pp++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    v_rdy = (r == 1 && (fds1[0].revents & W25PP_POLLIN) != 0);
    {
        char d;
        w25_read(sv[1], &d, 1);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pp rdy rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " rv=");
    w25_ln_u32(&ln, (unsigned long)(fds1[0].revents & 0xffff));
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rdy);
    w25_ln_flush(&ln);
    if (!v_rdy)
        fail(&ln, "rdy");

    /* tmo -- the empty pipe's expiry: rc=0 after the window. */
    fds1[0].fd = pf[0];
    fds1[0].events = W25PP_POLLIN;
    fds1[0].revents = 0;
    ts.tv_sec = 0;
    ts.tv_nsec = 55000000;
    t0 = w25pp_mono_ns();
    r = w25pp_ppoll(fds1, 1, &ts, 0);
    n_pp++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    v_tmo = (r == 0 && el >= 55);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp tmo rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_tmo);
    w25_ln_flush(&ln);
    if (!v_tmo)
        fail(&ln, "tmo");

    /* msk -- sigmask install + drain + restore: SIGALRM is
     * masked for the 300ms window, so the 60ms arm stays
     * pending; the wait runs to expiry (rc=0, el>=200) and the
     * handler has run by the time control returns (h1=1). */
    h0 = w25pp_hit;
    if (w25pp_arm_alarm(60000) != 0)
        fail(&ln, "msk");
    n_st++;
    mask_alrm = W25_SIGBIT(W25PP_SIGALRM);
    ts.tv_sec = 0;
    ts.tv_nsec = 300000000;
    t0 = w25pp_mono_ns();
    r = w25pp_ppoll(0, 0, &ts, &mask_alrm);
    n_pp++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    v_msk = (r == 0 && h0 == 0 && w25pp_hit == 1 &&
             w25pp_f_sig == W25PP_SIGALRM &&
             w25pp_f_sno == W25PP_SIGALRM &&
             w25pp_f_code == W25PP_SI_KERNEL &&
             el >= 200);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp msk rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " h0=");
    w25pp_ln_i64(&ln, h0);
    w25_ln_str(&ln, " h1=");
    w25pp_ln_i64(&ln, w25pp_hit);
    w25_ln_str(&ln, " sig=");
    w25pp_ln_i64(&ln, w25pp_f_sig);
    w25_ln_str(&ln, " sno=");
    w25pp_ln_i64(&ln, w25pp_f_sno);
    w25_ln_str(&ln, " code=");
    w25pp_ln_i64(&ln, w25pp_f_code);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_msk);
    w25_ln_flush(&ln);
    if (!v_msk)
        fail(&ln, "msk");

    /* ein -- the real-signal -EINTR: the 50ms arm fires inside
     * the unmasked 400ms wait and cuts it short. */
    if (w25pp_arm_alarm(50000) != 0)
        fail(&ln, "ein");
    n_st++;
    ts.tv_sec = 0;
    ts.tv_nsec = 400000000;
    t0 = w25pp_mono_ns();
    r = w25pp_ppoll(0, 0, &ts, 0);
    n_pp++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    v_ein = (r == -W25PP_EINTR && w25pp_hit == 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp ein rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " hit=");
    w25pp_ln_i64(&ln, w25pp_hit);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
    w25_ln_flush(&ln);
    if (!v_ein)
        fail(&ln, "ein");

    /* psr -- pselect6 same-shape ready leg: a byte into sv[0],
     * readfds {sv[1]} against a 300ms ceiling. */
    w25_write(sv[0], "y", 1);
    w25pp_fd_zero(rdset);
    w25pp_fd_set(sv[1], rdset);
    ts.tv_sec = 0;
    ts.tv_nsec = 300000000;
    t0 = w25pp_mono_ns();
    r = w25pp_pselect6(sv[1] + 1, rdset, 0, 0, &ts, 0);
    n_ps++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    v_psr = (r == 1 && w25pp_fd_isset(sv[1], rdset) != 0);
    {
        char d;
        w25_read(sv[1], &d, 1);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pp psr rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " bit=");
    w25_ln_u32(&ln, (unsigned long)w25pp_fd_isset(sv[1], rdset));
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_psr);
    w25_ln_flush(&ln);
    if (!v_psr)
        fail(&ln, "psr");

    /* pst -- pselect6 pure sleep on an empty set: same
     * us-resolution elapsed binding as slp -- a ms-floor door
     * answering at 65.0ms is caught by the 65250us bound. */
    ts.tv_sec = 0;
    ts.tv_nsec = 65250000;
    t0 = w25pp_mono_ns();
    r = w25pp_pselect6(0, 0, 0, 0, &ts, 0);
    n_ps++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    elus = (t1 - t0) / 1000ul;
    v_pst = (r == 0 && el >= 65 && elus >= 65250);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp pst rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " elus=");
    w25_ln_u32(&ln, elus);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pst);
    w25_ln_flush(&ln);
    if (!v_pst)
        fail(&ln, "pst");

    /* psm -- pselect6 masked leg: the 6th argument carries the
     * two-word pack { sigmask pointer, size 8 } -- same
     * install+drain+restore semantics as msk. */
    if (w25pp_arm_alarm(60000) != 0)
        fail(&ln, "psm");
    n_st++;
    mask_alrm = W25_SIGBIT(W25PP_SIGALRM);
    pack.ss = (unsigned long)&mask_alrm;
    pack.ss_len = 8;
    ts.tv_sec = 0;
    ts.tv_nsec = 300000000;
    t0 = w25pp_mono_ns();
    r = w25pp_pselect6(0, 0, 0, 0, &ts, &pack);
    n_ps++;
    t1 = w25pp_mono_ns();
    el = w25pp_el_ms(t0, t1);
    v_psm = (r == 0 && w25pp_hit == 3 &&
             w25pp_f_code == W25PP_SI_KERNEL &&
             el >= 200);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp psm rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " hit=");
    w25pp_ln_i64(&ln, w25pp_hit);
    w25_ln_str(&ln, " code=");
    w25pp_ln_i64(&ln, w25pp_f_code);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_psm);
    w25_ln_flush(&ln);
    if (!v_psm)
        fail(&ln, "psm");

    /* eiv -- ppoll refuses a timespec whose tv_nsec is out of
     * range: -EINVAL. */
    ts.tv_sec = 0;
    ts.tv_nsec = 1000000000;
    r = w25pp_ppoll(0, 0, &ts, 0);
    n_pp++;
    v_eiv = (r == -W25PP_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp eiv rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_flush(&ln);
    if (!v_eiv)
        fail(&ln, "eiv");

    /* eis -- pselect6 same refusal. */
    r = w25pp_pselect6(0, 0, 0, 0, &ts, 0);
    n_ps++;
    v_eis = (r == -W25PP_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp eis rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eis);
    w25_ln_flush(&ln);
    if (!v_eis)
        fail(&ln, "eis");

    /* efa -- ppoll refuses an unmapped pollfd pointer:
     * -EFAULT. */
    ts.tv_sec = 0;
    ts.tv_nsec = 1000000;
    r = w25pp_ppoll((struct w25pp_pollfd *)0xdeadbee0ul, 1, &ts,
                    0);
    n_pp++;
    v_efa = (r == -W25PP_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp efa rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_flush(&ln);
    if (!v_efa)
        fail(&ln, "efa");

    /* efb -- pselect6 refuses an unmapped readfds pointer:
     * -EFAULT. n>0 forces the kernel to read the set. */
    r = w25pp_pselect6(sv[1] + 1, (unsigned long *)0xdeadbee0ul,
                       0, 0, &ts, 0);
    n_ps++;
    v_efb = (r == -W25PP_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp efb rc=");
    w25pp_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efb);
    w25_ln_flush(&ln);
    if (!v_efb)
        fail(&ln, "efb");

    /* cls -- teardown closes every minted fd. */
    u_ok = 0;
    if (w25_close(sv[0]) == 0)
        u_ok++;
    if (w25_close(sv[1]) == 0)
        u_ok++;
    if (w25_close(pf[0]) == 0)
        u_ok++;
    if (w25_close(pf[1]) == 0)
        u_ok++;
    if (w25_close(tfd) == 0)
        u_ok++;
    v_cls = (u_ok == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25pp cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the call ledger: pp= ppoll doors, ps= pselect6
     * doors, tm= timerfd doors, st= setitimer arms, dl=
     * deliveries the handler latched. */
    {
        int v_cnt = (n_pp == 8 && n_ps == 5 && n_tm == 2 &&
                     n_st == 3 && w25pp_hit == 3);
        w25_ln_str(&ln, "veridian-ldd guest: w25pp cnt pp=");
        w25_ln_u32(&ln, n_pp);
        w25_ln_str(&ln, " ps=");
        w25_ln_u32(&ln, n_ps);
        w25_ln_str(&ln, " tm=");
        w25_ln_u32(&ln, n_tm);
        w25_ln_str(&ln, " st=");
        w25_ln_u32(&ln, n_st);
        w25_ln_str(&ln, " dl=");
        w25pp_ln_i64(&ln, w25pp_hit);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_cnt);
        w25_ln_flush(&ln);
        if (!v_cnt)
            fail(&ln, "cnt");
    }

    /* all -- the aggregate verdict, then park. */
    ok = v_ini & v_ins & v_sp & v_pip & v_tfc & v_tfd & v_slp &
         v_rdy & v_tmo & v_msk & v_ein & v_psr & v_pst & v_psm &
         v_eiv & v_eis & v_efa & v_efb & v_cls;
    w25_ln_str(&ln, "veridian-ldd guest: w25pp all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " ins=");
    w25_ln_u32(&ln, (unsigned long)v_ins);
    w25_ln_str(&ln, " sp=");
    w25_ln_u32(&ln, (unsigned long)v_sp);
    w25_ln_str(&ln, " pip=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_str(&ln, " tfc=");
    w25_ln_u32(&ln, (unsigned long)v_tfc);
    w25_ln_str(&ln, " tfd=");
    w25_ln_u32(&ln, (unsigned long)v_tfd);
    w25_ln_str(&ln, " slp=");
    w25_ln_u32(&ln, (unsigned long)v_slp);
    w25_ln_str(&ln, " rdy=");
    w25_ln_u32(&ln, (unsigned long)v_rdy);
    w25_ln_str(&ln, " tmo=");
    w25_ln_u32(&ln, (unsigned long)v_tmo);
    w25_ln_str(&ln, " msk=");
    w25_ln_u32(&ln, (unsigned long)v_msk);
    w25_ln_str(&ln, " ein=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
    w25_ln_str(&ln, " psr=");
    w25_ln_u32(&ln, (unsigned long)v_psr);
    w25_ln_str(&ln, " pst=");
    w25_ln_u32(&ln, (unsigned long)v_pst);
    w25_ln_str(&ln, " psm=");
    w25_ln_u32(&ln, (unsigned long)v_psm);
    w25_ln_str(&ln, " eiv=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_str(&ln, " eis=");
    w25_ln_u32(&ln, (unsigned long)v_eis);
    w25_ln_str(&ln, " efa=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_str(&ln, " efb=");
    w25_ln_u32(&ln, (unsigned long)v_efb);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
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
