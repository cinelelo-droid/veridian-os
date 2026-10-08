/* w25-epoll-pwait2-init -- the guest-side epoll_pwait2(2)
 * driver for the w25-epoll-pwait2 lane. Runs as /init inside
 * the packed cpio (the w25 family precedent: a tiny static
 * -nostdlib persona, no busybox). No epoll_pwait2 or nr-441
 * mark exists anywhere in the tree -- the 64-bit-timespec
 * wait door is unexercised until this persona. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   ins   rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER) --
 *         the real-signal machinery the masked and -EINTR
 *         legs ride (the w25-ppoll delivery shape,
 *         memory-only).
 *   epc   epoll_create1(EPOLL_CLOEXEC) -> epfd.
 *   pip   pipe(2): the self-pipe -- a write-side byte makes
 *         the read end ready on demand; drained it is the
 *         fd that never goes ready.
 *   efd   eventfd2(0, NONBLOCK|CLOEXEC): the second
 *         readiness source for the parity leg.
 *   tfd   timerfd_create(CLOCK_MONOTONIC, NONBLOCK|
 *         CLOEXEC): the kernel-timer readiness source.
 *   add   epoll_ctl ADD of pf[0]/efd/tfd with EPOLLIN and
 *         the fd as the data cookie -- rc=0 each.
 *   par   the parity leg: a byte into pf[1] + a u64 into
 *         efd, then epoll_wait(epfd,,4,1500) and
 *         epoll_pwait2(epfd,,4,{1s},NULL,8) on the SAME
 *         ready set -- n1/n2 both 2 and the same (events,
 *         data) pairs land verbatim.
 *   nil   the NULL-timespec infinite wait on the still-ready
 *         set: returns at once, rc=2 -- then the byte and
 *         the u64 drain so later timeout legs see an empty
 *         interest set.
 *   twf   timerfd_settime 80ms one-shot then
 *         epoll_pwait2(epfd,,4,{4s}) -> rc=1, EPOLLIN on the
 *         tfd cookie, read() returns the 8-byte expiration
 *         count exp=1; el= records the guest-time wake
 *         verbatim.
 *   ns1   the minimum-sleep leg: epoll_pwait2(epfd,,4,
 *         {0,1},NULL,8) on an empty interest set -> rc=0;
 *         el_ns= records the real granularity the ask was
 *         raised to (the kernel rounds to its own timer
 *         cadence; the number is recorded, never asserted).
 *   tmo   epoll_pwait2(epfd,,4,{0,45ms}) on the empty set
 *         -> rc=0; el= bounded below by the ask (a wait
 *         cannot expire early); the upper side is guest-
 *         scheduler latency and is recorded, never asserted
 *         -- the w24-guest-tick lesson.
 *   eiv   the timespec grammar: {0,1000000000} -> -EINVAL,
 *         {0,-1} -> -EINVAL, {-1,0} -> -EINVAL.
 *   ssz   the sigsetsize grammar: a valid mask with sizes
 *         0/4/7/9/16/128 -> -EINVAL each; size 8 (=
 *         sizeof(sigset_t) on this ABI) proceeds to a real
 *         1ms wait -> rc=0.
 *   mxz   the maxevents grammar: 0 -> -EINVAL, -1 -> -EINVAL.
 *   efa   the EFAULT legs: unmapped events pointer WITH a
 *         byte re-armed in the pipe (the copyout only faults
 *         when an event is ready) -> -EFAULT, byte drained
 *         after; unmapped timespec pointer -> -EFAULT;
 *         unmapped sigset pointer with sigsetsize=8 ->
 *         -EFAULT.
 *   msk   the sigmask swap leg: a forked child nanosleeps
 *         60ms then kill(getppid(), SIGUSR1) and exits; the
 *         parent's epoll_pwait2(epfd,,4,{300ms},
 *         {SIGUSR1|SIGCHLD},8) on the empty set blocks
 *         delivery inside the window so the wait runs its
 *         full timeout (rc=0, el>=200), and the pending
 *         SIGUSR1 drains on the mask-restore return path:
 *         the handler has already run when control resumes
 *         (h1=1); sig= sno= code= are the latched
 *         si_signo/si_code (kill(2) -> SI_USER=0). SIGCHLD
 *         rides in the mask too -- the quiet child's exit
 *         edge must not wake the window (under ptrace an
 *         ignored SIGCHLD is still a traced signal stop and
 *         would cut the masked wait short; the mask makes
 *         the leg tracer- and carrier-identical).
 *   ein   the honest -EINTR leg: a second forked child
 *         nanosleeps 50ms then kill(getppid(), SIGUSR1); the
 *         unmasked epoll_pwait2(epfd,,4,{400ms}) is cut
 *         short -> rc=-4 and the handler has run (hit=2).
 *   cls   teardown closes (pf r/w, efd, tfd, epfd) -- u= the
 *         count of rc==0.
 *   cnt   the leg ledger: pw= epoll_pwait2 doors, ew=
 *         epoll_wait doors, ct= epoll_ctl doors, tm=
 *         timerfd_settime doors, fr= forks, kl= killer
 *         children the parent asked for, dl= deliveries the
 *         handler latched.
 *   all   aggregate; park.
 *
 * The honest bound: any failure to mint a stage's own verdict
 * emits `w25pw fail <stage>` verbatim and parks -- `fail`
 * sits between the prefix and the stage name so no census
 * needle can alias it (zero exclusion guards by
 * construction, same as w25-ppoll/w25-itimer). Wire order is
 * the causal order:
 *
 *   ini < ins < epc < pip < efd < tfd < add < par < nil <
 *   twf < ns1 < tmo < eiv < ssz < mxz < efa < msk < ein <
 *   cls < cnt < all
 *
 * Single-writer COM1 discipline: the forked children are
 * quiet (nanosleep + kill + exit_group only, never COM1) and
 * the SA_SIGINFO handler is memory-only (latch siginfo
 * facts + a hit counter, return), so every mark emits from
 * the main flow after its own rc check. The elapsed fields
 * ride CLOCK_MONOTONIC -- the w24-guest-tick clocksource --
 * and every temporal claim is the syscall's own verdict:
 * the guest clock races the wall, so bounds are syscall-rc +
 * window pairs, never durations alone.
 */
#include "w25-epoll-pwait2-uart.h"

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
    w25_ln_str(ln, "veridian-ldd guest: w25pw fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25xz` prefix so
 * a garbled byte can never bend the leg's per-stage census.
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

/* CLOCK_MONOTONIC in ns -- the guest tick (w24-guest-tick)
 * is the real clocksource every elapsed-window bound rides. */
static unsigned long w25pw_mono_ns(void)
{
    struct w25_timespec t;
    t.tv_sec = 0;
    t.tv_nsec = 0;
    w25pw_clock_gettime(W25PW_CLOCK_MONOTONIC, &t);
    return (unsigned long)t.tv_sec * 1000000000ul +
           (unsigned long)t.tv_nsec;
}

static unsigned long w25pw_el_ms(unsigned long t0,
                                 unsigned long t1)
{
    return (t1 - t0) / 1000000ul;
}

/* Handler-side evidence, memory only: the delivery count and
 * the latest delivery's latched facts. sig/arg (rdi) is the
 * vector's signal number; sno/code/pid come straight off the
 * kernel-built siginfo at the uapi offsets (si_signo@0,
 * si_code@8, si_pid@16). The handler never touches COM1 --
 * a mid-flush delivery would tear a line. */
static volatile int w25pw_hit;
static volatile int w25pw_f_sig, w25pw_f_sno, w25pw_f_code,
    w25pw_f_pid;

static void w25pw_handler(int sig, void *info, void *uctx)
{
    const volatile int *si = (const volatile int *)info;
    (void)uctx;
    w25pw_hit++;
    w25pw_f_sig = sig;
    w25pw_f_sno = si ? si[0] : -999;
    w25pw_f_code = si ? si[2] : -999;
    w25pw_f_pid = si ? si[4] : -1;
}

/* The SA_RESTORER trampoline: the kernel points the
 * sigframe's return address here; handler `ret` lands on it
 * and it issues rt_sigreturn so the kernel restores the
 * interrupted frame. */
static void w25pw_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

/* The quiet killer child: nanosleep then kill(getppid(),
 * SIGUSR1) then exit. Never writes COM1 -- the single-writer
 * wire discipline rides on the child emitting nothing. */
static void w25pw_killer(long nsec)
{
    w25_nanosleep(0, nsec);
    w25_kill(w25_getppid(), W25_SIGUSR1);
    w25_exit_group(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    int pf[2] = { -1, -1 };
    int efd = -1, tfd = -1, epfd = -1;
    int u_ok = 0;
    long r, r2, r3;
    int ok;
    int i;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_ins, v_epc, v_pip, v_efd, v_tfd, v_add;
    int v_par, v_nil, v_twf, v_ns1, v_tmo, v_eiv, v_ssz;
    int v_mxz, v_efa, v_msk, v_ein, v_cls;
    /* the leg ledger */
    unsigned long n_pw = 0, n_ew = 0, n_ct = 0, n_tm = 0;
    unsigned long n_fr = 0, n_kl = 0;
    unsigned long mask_usr1;
    unsigned long act[4];
    struct w25pw_epoll_event ev;
    static struct w25pw_epoll_event evs[4];
    struct w25pw_itimerspec it;
    struct w25_timespec ts, bad;
    unsigned long t0, t1, el;
    unsigned long long exps;
    unsigned long long one;
    int h0, s0, s4, s7, s9, s16, s128;
    static const unsigned long ssz_bad[6] = { 0, 4, 7, 9, 16,
                                              128 };
    long ssz_rc[6];
    long c;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* ins -- install the SA_SIGINFO SIGUSR1 handler the
     * signal legs ride. act = { handler, flags, restorer,
     * mask } over the 32-byte kernel sigaction; sigsetsize
     * is 8. */
    act[0] = (unsigned long)w25pw_handler;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25pw_restorer;
    act[3] = 0;
    r = w25_rt_sigaction(W25_SIGUSR1, act, 0);
    v_ins = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw ins rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ins);
    w25_ln_flush(&ln);
    if (!v_ins)
        fail(&ln, "ins");

    /* epc -- the epoll interest set itself. */
    r = w25pw_epoll_create1(W25PW_EPOLL_CLOEXEC);
    epfd = (int)r;
    v_epc = (r >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw epc rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_epc);
    w25_ln_flush(&ln);
    if (!v_epc)
        fail(&ln, "epc");

    /* pip -- the self-pipe: a write-side byte is the
     * on-demand readiness source; empty, it is the fd that
     * never goes ready. */
    r = w25_pipe(pf);
    v_pip = (r == 0 && pf[0] >= 0 && pf[1] >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw pip rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " r=");
    w25pw_ln_i64(&ln, (long)pf[0]);
    w25_ln_str(&ln, " w=");
    w25pw_ln_i64(&ln, (long)pf[1]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_flush(&ln);
    if (!v_pip)
        fail(&ln, "pip");

    /* efd -- the counter readiness source. */
    r = w25pw_eventfd2(0, W25PW_EFD_NONBLOCK | W25PW_EFD_CLOEXEC);
    efd = (int)r;
    v_efd = (r >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw efd rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efd);
    w25_ln_flush(&ln);
    if (!v_efd)
        fail(&ln, "efd");

    /* tfd -- the kernel-timer readiness source. */
    r = w25pw_timerfd_create(W25PW_CLOCK_MONOTONIC,
                             W25PW_TFD_NONBLOCK |
                                 W25PW_TFD_CLOEXEC);
    tfd = (int)r;
    v_tfd = (r >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw tfd rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_tfd);
    w25_ln_flush(&ln);
    if (!v_tfd)
        fail(&ln, "tfd");

    /* add -- register pf[0], efd, tfd for EPOLLIN with the
     * fd as the data cookie. */
    ev.events = W25PW_EPOLLIN;
    ev.data = (unsigned long long)pf[0];
    r = w25pw_epoll_ctl(epfd, W25PW_EPOLL_CTL_ADD, pf[0], &ev);
    n_ct++;
    ev.data = (unsigned long long)efd;
    r2 = w25pw_epoll_ctl(epfd, W25PW_EPOLL_CTL_ADD, efd, &ev);
    n_ct++;
    ev.data = (unsigned long long)tfd;
    r3 = w25pw_epoll_ctl(epfd, W25PW_EPOLL_CTL_ADD, tfd, &ev);
    n_ct++;
    v_add = (r == 0 && r2 == 0 && r3 == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw add rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25pw_ln_i64(&ln, r2);
    w25_ln_str(&ln, " rc3=");
    w25pw_ln_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_add);
    w25_ln_flush(&ln);
    if (!v_add)
        fail(&ln, "add");

    /* par -- the parity leg: arm the pipe byte + the
     * eventfd u64, then epoll_wait and epoll_pwait2 scan the
     * SAME ready set -- both doors must report n=2 with the
     * same (events,data) pairs. */
    r = w25_write(pf[1], "w", 1);
    one = 1;
    r2 = w25_write(efd, (const char *)&one, 8);
    if (r != 1 || r2 != 8)
        fail(&ln, "par");
    r = w25pw_epoll_wait(epfd, evs, 4, 1500);
    n_ew++;
    {
        int n1 = (int)r, p1 = 0, e1 = 0, p2 = 0, e2 = 0, n2;
        for (i = 0; i < r && i < 4; i++) {
            if (evs[i].data == (unsigned long long)pf[0] &&
                (evs[i].events & W25PW_EPOLLIN))
                p1 = 1;
            if (evs[i].data == (unsigned long long)efd &&
                (evs[i].events & W25PW_EPOLLIN))
                e1 = 1;
        }
        ts.tv_sec = 1;
        ts.tv_nsec = 0;
        r2 = w25pw_pwait2(epfd, evs, 4, &ts, 0, 8);
        n_pw++;
        n2 = (int)r2;
        for (i = 0; i < r2 && i < 4; i++) {
            if (evs[i].data == (unsigned long long)pf[0] &&
                (evs[i].events & W25PW_EPOLLIN))
                p2 = 1;
            if (evs[i].data == (unsigned long long)efd &&
                (evs[i].events & W25PW_EPOLLIN))
                e2 = 1;
        }
        v_par = (n1 == 2 && n2 == 2 && p1 && e1 && p2 && e2);
        w25_ln_str(&ln, "veridian-ldd guest: w25pw par n1=");
        w25pw_ln_i64(&ln, (long)n1);
        w25_ln_str(&ln, " n2=");
        w25pw_ln_i64(&ln, (long)n2);
        w25_ln_str(&ln, " pr=");
        w25_ln_u32(&ln, (unsigned long)(p1 && p2));
        w25_ln_str(&ln, " ef=");
        w25_ln_u32(&ln, (unsigned long)(e1 && e2));
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_par);
        w25_ln_flush(&ln);
        if (!v_par)
            fail(&ln, "par");
    }

    /* nil -- the NULL-timespec infinite wait on the still-
     * ready set returns at once (rc=2, not a hang): the
     * kernel never consults a timeout that is not there.
     * Then the byte + the u64 drain so the timeout legs
     * below see an empty interest set. */
    r = w25pw_pwait2(epfd, evs, 4, 0, 0, 8);
    n_pw++;
    v_nil = (r == 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw nil rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nil);
    w25_ln_flush(&ln);
    if (!v_nil)
        fail(&ln, "nil");
    {
        char db[8];
        r = w25_read(pf[0], db, 8); /* the par/nil byte */
        r2 = w25_read(efd, (char *)&one, 8); /* the u64 */
        if (r != 1 || r2 != 8)
            fail(&ln, "nil");
    }

    /* twf -- the timerfd one-shot ride: arm 80ms, then a
     * 4s-cap wait returns at the expiry with EPOLLIN on the
     * tfd cookie; read() answers the 8-byte expiration
     * count. */
    it.it_interval.tv_sec = 0;
    it.it_interval.tv_nsec = 0;
    it.it_value.tv_sec = 0;
    it.it_value.tv_nsec = 80000000;
    r = w25pw_timerfd_settime(tfd, 0, &it, 0);
    n_tm++;
    if (r != 0)
        fail(&ln, "twf");
    t0 = w25pw_mono_ns();
    ts.tv_sec = 4;
    ts.tv_nsec = 0;
    r = w25pw_pwait2(epfd, evs, 4, &ts, 0, 8);
    n_pw++;
    t1 = w25pw_mono_ns();
    el = w25pw_el_ms(t0, t1);
    exps = 0;
    r2 = w25_read(tfd, (char *)&exps, 8);
    v_twf = (r == 1 && (evs[0].events & W25PW_EPOLLIN) &&
             evs[0].data == (unsigned long long)tfd &&
             r2 == 8 && exps == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw twf rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ev=");
    w25_ln_hex8(&ln, (unsigned long)evs[0].events);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " exp=");
    w25_ln_u32(&ln, (unsigned long)exps);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_twf);
    w25_ln_flush(&ln);
    if (!v_twf)
        fail(&ln, "twf");

    /* ns1 -- the minimum-sleep leg: {0,1} nanosecond on an
     * empty interest set. The kernel rounds the ask up to
     * its real timer cadence; el_ns= records that
     * granularity verbatim (bounded below by the ask, never
     * above -- the w24-guest-tick lesson). */
    ts.tv_sec = 0;
    ts.tv_nsec = 1;
    t0 = w25pw_mono_ns();
    r = w25pw_pwait2(epfd, evs, 4, &ts, 0, 8);
    n_pw++;
    t1 = w25pw_mono_ns();
    el = t1 - t0;
    v_ns1 = (r == 0 && el >= 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw ns1 rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " el_ns=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ns1);
    w25_ln_flush(&ln);
    if (!v_ns1)
        fail(&ln, "ns1");

    /* tmo -- the 45ms expiry on the empty interest set:
     * rc=0 and the elapsed window is bounded below by the
     * ask. */
    ts.tv_sec = 0;
    ts.tv_nsec = 45000000;
    t0 = w25pw_mono_ns();
    r = w25pw_pwait2(epfd, evs, 4, &ts, 0, 8);
    n_pw++;
    t1 = w25pw_mono_ns();
    el = w25pw_el_ms(t0, t1);
    v_tmo = (r == 0 && el >= 40);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw tmo rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_tmo);
    w25_ln_flush(&ln);
    if (!v_tmo)
        fail(&ln, "tmo");

    /* eiv -- the timespec grammar: nsec out of range and
     * negative sec both answer -EINVAL. */
    bad.tv_sec = 0;
    bad.tv_nsec = 1000000000;
    r = w25pw_pwait2(epfd, evs, 4, &bad, 0, 8);
    n_pw++;
    bad.tv_sec = 0;
    bad.tv_nsec = -1;
    r2 = w25pw_pwait2(epfd, evs, 4, &bad, 0, 8);
    n_pw++;
    bad.tv_sec = -1;
    bad.tv_nsec = 0;
    r3 = w25pw_pwait2(epfd, evs, 4, &bad, 0, 8);
    n_pw++;
    v_eiv = (r == -W25PW_EINVAL && r2 == -W25PW_EINVAL &&
             r3 == -W25PW_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw eiv n1=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " n2=");
    w25pw_ln_i64(&ln, r2);
    w25_ln_str(&ln, " s1=");
    w25pw_ln_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_flush(&ln);
    if (!v_eiv)
        fail(&ln, "eiv");

    /* ssz -- the sigsetsize grammar: a valid mask with a
     * wrong size answers -EINVAL for every size tried
     * (the kernel requires sigsetsize == sizeof(sigset_t)
     * == 8 on this ABI); the correct size proceeds to the
     * real wait. */
    mask_usr1 = W25_SIGBIT(W25_SIGUSR1);
    ts.tv_sec = 0;
    ts.tv_nsec = 1000000;
    for (i = 0; i < 6; i++) {
        ssz_rc[i] = w25pw_pwait2(epfd, evs, 4, &ts,
                                 &mask_usr1, ssz_bad[i]);
        n_pw++;
    }
    s0 = (int)ssz_rc[0];
    s4 = (int)ssz_rc[1];
    s7 = (int)ssz_rc[2];
    s9 = (int)ssz_rc[3];
    s16 = (int)ssz_rc[4];
    s128 = (int)ssz_rc[5];
    r = w25pw_pwait2(epfd, evs, 4, &ts, &mask_usr1, 8);
    n_pw++;
    v_ssz = (s0 == -W25PW_EINVAL && s4 == -W25PW_EINVAL &&
             s7 == -W25PW_EINVAL && s9 == -W25PW_EINVAL &&
             s16 == -W25PW_EINVAL && s128 == -W25PW_EINVAL &&
             r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw ssz s0=");
    w25pw_ln_i64(&ln, (long)s0);
    w25_ln_str(&ln, " s4=");
    w25pw_ln_i64(&ln, (long)s4);
    w25_ln_str(&ln, " s7=");
    w25pw_ln_i64(&ln, (long)s7);
    w25_ln_str(&ln, " s9=");
    w25pw_ln_i64(&ln, (long)s9);
    w25_ln_str(&ln, " s16=");
    w25pw_ln_i64(&ln, (long)s16);
    w25_ln_str(&ln, " s128=");
    w25pw_ln_i64(&ln, (long)s128);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ssz);
    w25_ln_flush(&ln);
    if (!v_ssz)
        fail(&ln, "ssz");

    /* mxz -- the maxevents grammar: 0 and negative both
     * answer -EINVAL. */
    ts.tv_sec = 0;
    ts.tv_nsec = 1000000;
    r = w25pw_pwait2(epfd, evs, 0, &ts, 0, 8);
    n_pw++;
    r2 = w25pw_pwait2(epfd, evs, -1, &ts, 0, 8);
    n_pw++;
    v_mxz = (r == -W25PW_EINVAL && r2 == -W25PW_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw mxz m0=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " mn=");
    w25pw_ln_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mxz);
    w25_ln_flush(&ln);
    if (!v_mxz)
        fail(&ln, "mxz");

    /* efa -- the EFAULT legs. The events-pointer fault only
     * fires when an event is READY to copy out (a bare
     * timeout never touches the buffer), so the pipe byte
     * is re-armed for ev=, drained after; the timespec and
     * sigset pointer faults fire before any wait. */
    r = w25_write(pf[1], "x", 1);
    if (r != 1)
        fail(&ln, "efa");
    ts.tv_sec = 1;
    ts.tv_nsec = 0;
    r = w25pw_pwait2(epfd, (struct w25pw_epoll_event *)0xdeadbee0UL,
                     4, &ts, 0, 8);
    n_pw++;
    {
        char db[8];
        r2 = w25_read(pf[0], db, 8); /* drain the byte */
        if (r2 < 0)
            fail(&ln, "efa");
    }
    r2 = w25pw_pwait2(epfd, evs, 4,
                      (const struct w25_timespec *)0xdeadbee0UL,
                      0, 8);
    n_pw++;
    r3 = w25pw_pwait2(epfd, evs, 4, &ts,
                      (const unsigned long *)0xdeadbee0UL, 8);
    n_pw++;
    v_efa = (r == -W25PW_EFAULT && r2 == -W25PW_EFAULT &&
             r3 == -W25PW_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw efa ev=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " ts=");
    w25pw_ln_i64(&ln, r2);
    w25_ln_str(&ln, " ms=");
    w25pw_ln_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_flush(&ln);
    if (!v_efa)
        fail(&ln, "efa");

    /* msk -- the sigmask swap leg: a quiet child nanosleeps
     * 60ms then kill()s the parent; the masked
     * epoll_pwait2 blocks delivery inside the window so the
     * wait runs its full timeout, and the pending SIGUSR1
     * drains on the mask-restore return path -- the handler
     * has already run when control resumes. */
    h0 = w25pw_hit;
    c = w25_fork();
    n_fr++;
    if (c == 0)
        w25pw_killer(60000000); /* child: quiet, never returns */
    n_kl++;
    ts.tv_sec = 0;
    ts.tv_nsec = 300000000;
    mask_usr1 |= W25_SIGBIT(17); /* SIGCHLD: the exit edge
                                * stays pending too. */
    t0 = w25pw_mono_ns();
    r = w25pw_pwait2(epfd, evs, 4, &ts, &mask_usr1, 8);
    n_pw++;
    t1 = w25pw_mono_ns();
    el = w25pw_el_ms(t0, t1);
    {
        int h1 = w25pw_hit - h0;
        int st = 0;
        w25_wait4(c, &st, 0);
        /* si_pid of a kill(2) delivery is the sender --
         * the killer child's own pid. */
        v_msk = (r == 0 && el >= 200 && h1 == 1 &&
                 w25pw_f_sig == W25_SIGUSR1 &&
                 w25pw_f_sno == W25_SIGUSR1 &&
                 w25pw_f_code == W25PW_SI_USER &&
                 w25pw_f_pid == (int)c);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pw msk rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " el=");
    w25_ln_u32(&ln, el);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25pw_hit);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)w25pw_f_sig);
    w25_ln_str(&ln, " sno=");
    w25_ln_u32(&ln, (unsigned long)w25pw_f_sno);
    w25_ln_str(&ln, " code=");
    w25pw_ln_i64(&ln, (long)w25pw_f_code);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_msk);
    w25_ln_flush(&ln);
    if (!v_msk)
        fail(&ln, "msk");

    /* ein -- the honest -EINTR leg: a second quiet child
     * delivers SIGUSR1 50ms into the unmasked 400ms wait;
     * the call is cut short and the handler has run. */
    c = w25_fork();
    n_fr++;
    if (c == 0)
        w25pw_killer(50000000); /* child: quiet, never returns */
    n_kl++;
    ts.tv_sec = 0;
    ts.tv_nsec = 400000000;
    r = w25pw_pwait2(epfd, evs, 4, &ts, 0, 8);
    n_pw++;
    {
        int st = 0;
        w25_wait4(c, &st, 0);
    }
    v_ein = (r == -W25PW_EINTR && w25pw_hit >= 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw ein rc=");
    w25pw_ln_i64(&ln, r);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25pw_hit);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
    w25_ln_flush(&ln);
    if (!v_ein)
        fail(&ln, "ein");

    /* cls -- teardown closes. */
    u_ok = 0;
    u_ok += (w25_close(pf[0]) == 0);
    u_ok += (w25_close(pf[1]) == 0);
    u_ok += (w25_close(efd) == 0);
    u_ok += (w25_close(tfd) == 0);
    u_ok += (w25_close(epfd) == 0);
    v_cls = (u_ok == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25pw cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: doors the parent minted, in
     * the syscall's own counts. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pw cnt pw=");
    w25_ln_u32(&ln, n_pw);
    w25_ln_str(&ln, " ew=");
    w25_ln_u32(&ln, n_ew);
    w25_ln_str(&ln, " ct=");
    w25_ln_u32(&ln, n_ct);
    w25_ln_str(&ln, " tm=");
    w25_ln_u32(&ln, n_tm);
    w25_ln_str(&ln, " fr=");
    w25_ln_u32(&ln, n_fr);
    w25_ln_str(&ln, " kl=");
    w25_ln_u32(&ln, n_kl);
    w25_ln_str(&ln, " dl=");
    w25_ln_u32(&ln, (unsigned long)w25pw_hit);
    w25_ln_flush(&ln);

    /* all -- the aggregate verdict, then park. */
    ok = v_ini & v_ins & v_epc & v_pip & v_efd & v_tfd &
         v_add & v_par & v_nil & v_twf & v_ns1 & v_tmo &
         v_eiv & v_ssz & v_mxz & v_efa & v_msk & v_ein &
         v_cls;
    w25_ln_str(&ln, "veridian-ldd guest: w25pw all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " ins=");
    w25_ln_u32(&ln, (unsigned long)v_ins);
    w25_ln_str(&ln, " epc=");
    w25_ln_u32(&ln, (unsigned long)v_epc);
    w25_ln_str(&ln, " pip=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_str(&ln, " efd=");
    w25_ln_u32(&ln, (unsigned long)v_efd);
    w25_ln_str(&ln, " tfd=");
    w25_ln_u32(&ln, (unsigned long)v_tfd);
    w25_ln_str(&ln, " add=");
    w25_ln_u32(&ln, (unsigned long)v_add);
    w25_ln_str(&ln, " par=");
    w25_ln_u32(&ln, (unsigned long)v_par);
    w25_ln_str(&ln, " nil=");
    w25_ln_u32(&ln, (unsigned long)v_nil);
    w25_ln_str(&ln, " twf=");
    w25_ln_u32(&ln, (unsigned long)v_twf);
    w25_ln_str(&ln, " ns1=");
    w25_ln_u32(&ln, (unsigned long)v_ns1);
    w25_ln_str(&ln, " tmo=");
    w25_ln_u32(&ln, (unsigned long)v_tmo);
    w25_ln_str(&ln, " eiv=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_str(&ln, " ssz=");
    w25_ln_u32(&ln, (unsigned long)v_ssz);
    w25_ln_str(&ln, " mxz=");
    w25_ln_u32(&ln, (unsigned long)v_mxz);
    w25_ln_str(&ln, " efa=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_str(&ln, " msk=");
    w25_ln_u32(&ln, (unsigned long)v_msk);
    w25_ln_str(&ln, " ein=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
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
