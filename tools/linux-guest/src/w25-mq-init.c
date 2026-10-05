/* w25-mq-init -- the guest-side POSIX message-queue driver for
 * the w25-posix-mq lane. Runs as /init inside the packed cpio
 * (the w25-proc/w25-inotify precedent: a tiny static persona, no
 * busybox), driving the guest kernel's mqueue path end to end
 * for the first time as a dedicated path:
 *
 *   mq_open("w25mq", O_RDWR|O_CREAT|O_EXCL|O_NONBLOCK,
 *           {maxmsg=4, msgsize=64}) mints the queue + mqd1; a
 *   second mq_open on the same name (no O_CREAT, no NONBLOCK)
 *   binds mqd2 as the queue's BLOCKING description -- the same
 *   queue under two descriptors, per-description O_NONBLOCK.
 *   mq_getsetattr reads the creation shape back on mqd1
 *   (curmsgs empty, maxmsg/msgsize verbatim, O_NONBLOCK set
 *   among the per-description flags); mqd2's blocking shape
 *   is never queried.
 *   mq_timedreceive on the EMPTY nonblock mqd1 -> -EAGAIN;
 *   three sends at prios 5/30/0 + a fourth at 7 fill the
 *   queue, a fifth send -> -EAGAIN (full);
 *   the drain reads the four back in PRIORITY order
 *   30,7,5,0 -- the queue's own ordering, not send order.
 *   mq_notify arms a one-shot SIGEV_SIGNAL (SIGUSR1, sival
 *   0x5157): the empty->nonempty send fires it once
 *   (si_signo=10, si_code=SI_MESGQ=-3), a second
 *   empty->nonempty send with the registration consumed does
 *   NOT fire, and a re-arm fires once more.
 *   mq_timedreceive on the empty BLOCKING mqd2 with an
 *   absolute CLOCK_REALTIME deadline (~300ms) -> -ETIMEDOUT
 *   with a measured CLOCK_MONOTONIC window ~300ms -- a real
 *   timeout, not an instant -EAGAIN.
 *   fork: the child's inherited mqd1 receives the pre-fork
 *   "P"@7 and its inherited mqd2 sends the "K7"@9 reply --
 *   mqd inheritance across fork, both directions; child
 *   reaped exit 7.
 *   mq_unlink retires the name; a no-create mq_open after it
 *   -> -ENOENT.
 *   `all` aggregate; park.
 *
 *   Name form: the queue key is the bare single-component
 *   string `w25mq`, not POSIX's "/w25mq". Under the guest
 *   kernel's post-lookup-noperm mqueue path,
 *   start_creating_noperm hands QSTR(name) verbatim to
 *   lookup_noperm_common, which returns -EACCES for ANY name
 *   containing '/'. A '/'-prefixed mq_open therefore can only
 *   fail there; the bare key still queues under the same
 *   mqueue root dentry (POSIX '/name' is glibc-side
 *   convention, not part of the key this kernel stores).
 *   First-run evidence: '/w25mq' open returned a=-13; the
 *   bare name completes the whole chain below.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25qz`
 * prefix. The persona is single-process except the `inh` fork
 * (child emits nothing -- its recv verdict + reply ride the
 * shared queue itself), so every mark is already serialized by
 * call order -- wire order is the causal order:
 *
 *   init < opn < att < ega < snd < ful < rcv < nfy < tmo
 *     < inh < unl < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-inotify.
 */
#include "w25-mq-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25qz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25qz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25qz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25qz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25qz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN /
 * -ETIMEDOUT / -ENOENT returns ARE the evidence, so they print
 * verbatim (-11 / -110 / -2). */
static void mq_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* The notification ledger: the handler bumps the count and
 * records the delivered si_signo / si_code verbatim. volatile so
 * a signal arriving mid-poll is always seen. */
static volatile long w25mq_sig_ct;
static volatile long w25mq_sig_no;
static volatile long w25mq_sig_code;

static void w25mq_on_sig(int sig, void *si, void *uc)
{
    int *w = (int *)si;
    (void)sig;
    (void)uc;
    w25mq_sig_ct += 1;
    w25mq_sig_no = w[0];   /* si_signo @0 */
    w25mq_sig_code = w[2]; /* si_code @8 */
}

/* The SA_RESTORER trampoline: the sigframe return targets this
 * user stub, which issues rt_sigreturn (nr 15) -- no libc
 * supplies one (the w25-signal-delivery precedent). */
__attribute__((naked)) static void w25mq_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall" ::: "memory");
}

/* Busy-poll CLOCK_MONOTONIC for `ms` -- a pending signal runs
 * its handler inside the window regardless of how the wait is
 * spent, so a fixed poll window is the honest "did it fire"
 * test (and nanosleep's -EINTR early wake is deliberately not
 * relied on). */
static void mq_spin_ms(long ms)
{
    struct w25_timespec a, b;
    long d = 0;
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &a);
    while (d < ms) {
        w25_clock_gettime(W25_CLOCK_MONOTONIC, &b);
        d = (b.tv_sec - a.tv_sec) * 1000 +
            (b.tv_nsec - a.tv_nsec) / 1000000;
    }
}

/* Fill the sigevent the kernel reads: sival_int @0, signo @8,
 * notify @12; the remaining words stay zeroed. */
static void mq_sev_signal(struct w25_sigevent *sev, int signo,
                          int val)
{
    unsigned int *u = (unsigned int *)sev;
    unsigned int i;
    for (i = 0; i < 16; i++)
        u[i] = 0;
    u[0] = (unsigned int)val;
    u[2] = (unsigned int)signo;
    u[3] = W25_SIGEV_SIGNAL;
}

/* Drain every queued message on the NONBLOCK mqd; returns the
 * count (the -EAGAIN tail is the drain's own terminal). */
static long mq_drain(int mqd)
{
    char b[64];
    unsigned int p;
    long n = 0;
    while (w25_mq_timedreceive(mqd, b, sizeof(b), &p, 0) >= 0)
        n++;
    return n;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_mq_attr attr, oattr;
    static struct w25_sigevent sev;
    struct w25_timespec tmo, m0, m1;
    unsigned long act[4];
    char rb[64];
    unsigned int prio;
    long mqd1, mqd2, r, s4, s5, n0;
    long p0, p1, p2, p3;
    long f1, f2, f3, ms;
    long pid, frk_pid, xst, rlen, urc, nx;
    int ok_opn, ok_att, ok_ega, ok_snd, ok_ful, ok_rcv, ok_nfy;
    int ok_tmo, ok_inh, ok_unl, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25mq init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* Belt-and-braces clean slate: a stale queue name from an
     * earlier generation would otherwise fail the O_EXCL. */
    w25_mq_unlink("w25mq");

    /* --- open: one queue, two descriptions ------------------ */
    attr.mq_flags = 0;
    attr.mq_maxmsg = 4;
    attr.mq_msgsize = 64;
    attr.mq_curmsgs = 0;
    mqd1 = w25_mq_open("w25mq",
                       O_RDWR | W25_O_CREAT | W25_O_EXCL | O_NONBLOCK,
                       0600, &attr);
    mqd2 = -1;
    if (mqd1 >= 0)
        mqd2 = w25_mq_open("w25mq", O_RDWR, 0, 0);
    ok_opn = mqd1 >= 0 && mqd2 >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq opn a=");
    mq_ln_long(&ln, mqd1);
    w25_ln_str(&ln, " b=");
    mq_ln_long(&ln, mqd2);
    w25_ln_str(&ln, " mx=4 ms=64");
    w25_ln_flush(&ln);
    if (!ok_opn) {
        w25_mark("veridian-ldd guest: w25mq opn fail\n");
        park();
    }

    /* --- getattr: the creation shape read back on mqd1 ----- */
    r = w25_mq_getsetattr((int)mqd1, 0, &oattr);
    ok_att = r == 0 && oattr.mq_maxmsg == 4 &&
             oattr.mq_msgsize == 64 && oattr.mq_curmsgs == 0 &&
             (oattr.mq_flags & O_NONBLOCK) != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq att rc=");
    mq_ln_long(&ln, r);
    w25_ln_str(&ln, " fl=");
    w25_ln_u32(&ln, (unsigned long)oattr.mq_flags);
    w25_ln_str(&ln, " mx=");
    w25_ln_u32(&ln, (unsigned long)oattr.mq_maxmsg);
    w25_ln_str(&ln, " ms=");
    w25_ln_u32(&ln, (unsigned long)oattr.mq_msgsize);
    w25_ln_str(&ln, " cur=");
    w25_ln_u32(&ln, (unsigned long)oattr.mq_curmsgs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_att);
    w25_ln_flush(&ln);

    /* --- empty-queue -EAGAIN on the NONBLOCK description ---- */
    prio = 0;
    r = w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &prio, 0);
    ok_ega = r == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq ega rc=");
    mq_ln_long(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ega);
    w25_ln_flush(&ln);

    /* --- send three at prios 5 / 30 / 0 --------------------- */
    {
        long r0 = w25_mq_timedsend((int)mqd1, "a", 1, 5, 0);
        long r1 = w25_mq_timedsend((int)mqd1, "b", 1, 30, 0);
        long r2 = w25_mq_timedsend((int)mqd1, "c", 1, 0, 0);
        ok_snd = r0 == 0 && r1 == 0 && r2 == 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25mq snd r0=");
        mq_ln_long(&ln, r0);
        w25_ln_str(&ln, " r1=");
        mq_ln_long(&ln, r1);
        w25_ln_str(&ln, " r2=");
        mq_ln_long(&ln, r2);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_snd);
        w25_ln_flush(&ln);
    }

    /* --- full: the fourth send fills 4/4, the fifth -EAGAIN - */
    s4 = w25_mq_timedsend((int)mqd1, "d", 1, 7, 0);
    s5 = w25_mq_timedsend((int)mqd1, "e", 1, 9, 0);
    ok_ful = s4 == 0 && s5 == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq ful s4=");
    mq_ln_long(&ln, s4);
    w25_ln_str(&ln, " s5=");
    mq_ln_long(&ln, s5);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ful);
    w25_ln_flush(&ln);

    /* --- drain: priority order 30,7,5,0, not send order ----- */
    p0 = p1 = p2 = p3 = -1;
    prio = 0;
    if (w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &prio, 0) >= 0)
        p0 = prio;
    prio = 0;
    if (w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &prio, 0) >= 0)
        p1 = prio;
    prio = 0;
    if (w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &prio, 0) >= 0)
        p2 = prio;
    prio = 0;
    if (w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &prio, 0) >= 0)
        p3 = prio;
    ok_rcv = p0 == 30 && p1 == 7 && p2 == 5 && p3 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq rcv p0=");
    mq_ln_long(&ln, p0);
    w25_ln_str(&ln, " p1=");
    mq_ln_long(&ln, p1);
    w25_ln_str(&ln, " p2=");
    mq_ln_long(&ln, p2);
    w25_ln_str(&ln, " p3=");
    mq_ln_long(&ln, p3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rcv);
    w25_ln_flush(&ln);

    /* --- mq_notify: one-shot SIGEV_SIGNAL + re-arm ---------- */
    act[0] = (unsigned long)w25mq_on_sig;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25mq_restorer;
    act[3] = 0;
    w25mq_sig_ct = 0;
    w25mq_sig_no = 0;
    w25mq_sig_code = 0;
    r = w25_rt_sigaction(W25_SIGUSR1, act, 0);
    n0 = r;
    mq_sev_signal(&sev, W25_SIGUSR1, 0x5157);
    r = w25_mq_notify((int)mqd1, &sev);
    if (n0 == 0 && r == 0) {
        /* armed on an empty queue: the next send is the
         * empty->nonempty transition the registration waits on */
        w25_mq_timedsend((int)mqd1, "n", 1, 1, 0);
        mq_spin_ms(400);
        f1 = w25mq_sig_ct;
        /* once: the registration is consumed -- drain back to
         * empty, send again, and the same transition must NOT
         * fire without a fresh mq_notify */
        mq_drain((int)mqd1);
        w25_mq_timedsend((int)mqd1, "m", 1, 1, 0);
        mq_spin_ms(400);
        f2 = w25mq_sig_ct;
        /* re-arm: a second mq_notify re-arms the one-shot; the
         * next empty->nonempty send fires it again */
        mq_drain((int)mqd1);
        mq_sev_signal(&sev, W25_SIGUSR1, 0x5157);
        r = w25_mq_notify((int)mqd1, &sev);
        w25_mq_timedsend((int)mqd1, "k", 1, 1, 0);
        mq_spin_ms(400);
        f3 = w25mq_sig_ct;
        mq_drain((int)mqd1);
    } else {
        f1 = f2 = f3 = 0;
    }
    ok_nfy = n0 == 0 && f1 == 1 && f2 == 1 && f3 == 2 &&
             w25mq_sig_no == W25_SIGUSR1 &&
             w25mq_sig_code == W25_SI_MESGQ;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq nfy rc=");
    mq_ln_long(&ln, r);
    w25_ln_str(&ln, " sg=");
    mq_ln_long(&ln, w25mq_sig_no);
    w25_ln_str(&ln, " cd=");
    mq_ln_long(&ln, w25mq_sig_code);
    w25_ln_str(&ln, " f1=");
    mq_ln_long(&ln, f1);
    w25_ln_str(&ln, " f2=");
    mq_ln_long(&ln, f2);
    w25_ln_str(&ln, " f3=");
    mq_ln_long(&ln, f3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_nfy);
    w25_ln_flush(&ln);

    /* --- timedreceive: a real ~300ms absolute timeout ------ */
    r = w25_clock_gettime(W25_CLOCK_REALTIME, &tmo);
    tmo.tv_nsec += 300000000;
    if (tmo.tv_nsec >= 1000000000) {
        tmo.tv_nsec -= 1000000000;
        tmo.tv_sec += 1;
    }
    prio = 0;
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &m0);
    r = w25_mq_timedreceive((int)mqd2, rb, sizeof(rb), &prio, &tmo);
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &m1);
    ms = (m1.tv_sec - m0.tv_sec) * 1000 +
         (m1.tv_nsec - m0.tv_nsec) / 1000000;
    ok_tmo = r == -W25_ETIMEDOUT && ms >= 150 && ms < 5000;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq tmo rc=");
    mq_ln_long(&ln, r);
    w25_ln_str(&ln, " ms=");
    mq_ln_long(&ln, ms);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_tmo);
    w25_ln_flush(&ln);

    /* --- mqd inheritance across fork ------------------------ */
    /* The parent queues "P"@7 BEFORE the fork; the child holds
     * no mq_open of its own -- receiving it proves the
     * inherited mqd1 is live. The child then sends its verdict
     * reply on the inherited mqd2 and exits 7. */
    r = w25_mq_timedsend((int)mqd1, "P", 1, 7, 0);
    pid = w25_fork();
    frk_pid = pid;
    if (pid == 0) {
        char wb[8];
        long rr;
        unsigned int cp = 0;
        wb[0] = 'K';
        wb[1] = '!';
        rr = w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &cp, 0);
        if (rr == 1 && cp == 7 && rb[0] == 'P')
            wb[1] = '7';
        w25_mq_timedsend((int)mqd2, wb, 2, 9, 0);
        w25_exit_group(7);
    }
    xst = -1;
    if (pid > 0) {
        int ws = 0;
        w25_wait4(pid, &ws, 0);
        xst = (ws >> 8) & 0xff;
    }
    prio = 0;
    rb[0] = 0;
    rb[1] = 0;
    rlen = w25_mq_timedreceive((int)mqd1, rb, sizeof(rb), &prio, 0);
    ok_inh = pid > 0 && xst == 7 && rlen == 2 && prio == 9 &&
             rb[0] == 'K' && rb[1] == '7';
    w25_ln_str(&ln, "veridian-ldd guest: w25mq inh frk=");
    mq_ln_long(&ln, frk_pid);
    w25_ln_str(&ln, " xst=");
    mq_ln_long(&ln, xst);
    w25_ln_str(&ln, " rp=");
    mq_ln_long(&ln, (long)prio);
    w25_ln_str(&ln, " cp=");
    w25_ln_str(&ln, rb[0] == 'K' ? "K7" : "?");
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_inh);
    w25_ln_flush(&ln);

    /* --- unlink: the name retires under live descriptors ---- */
    urc = w25_mq_unlink("w25mq");
    nx = w25_mq_open("w25mq", O_RDWR | O_NONBLOCK, 0, 0);
    ok_unl = urc == 0 && nx == -W25_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25mq unl u=");
    mq_ln_long(&ln, urc);
    w25_ln_str(&ln, " nx=");
    mq_ln_long(&ln, nx);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_unl);
    w25_ln_flush(&ln);

    ok = ok_opn && ok_att && ok_ega && ok_snd && ok_ful &&
         ok_rcv && ok_nfy && ok_tmo && ok_inh && ok_unl;
    /* Every `all` field derives from a recorded event: the
     * descriptors, the attr read-back, both -EAGAIN rcs, the
     * drained priorities, the notification counts/signo/code,
     * the measured timeout window, the child's reaped status +
     * reply, and the unlink re-open verdict. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mq all opn=");
    w25_ln_u32(&ln, (unsigned long)ok_opn);
    w25_ln_str(&ln, " att=");
    w25_ln_u32(&ln, (unsigned long)ok_att);
    w25_ln_str(&ln, " ega=");
    w25_ln_u32(&ln, (unsigned long)ok_ega);
    w25_ln_str(&ln, " snd=");
    w25_ln_u32(&ln, (unsigned long)ok_snd);
    w25_ln_str(&ln, " ful=");
    w25_ln_u32(&ln, (unsigned long)ok_ful);
    w25_ln_str(&ln, " rcv=");
    w25_ln_u32(&ln, (unsigned long)ok_rcv);
    w25_ln_str(&ln, " nfy=");
    w25_ln_u32(&ln, (unsigned long)ok_nfy);
    w25_ln_str(&ln, " tmo=");
    w25_ln_u32(&ln, (unsigned long)ok_tmo);
    w25_ln_str(&ln, " inh=");
    w25_ln_u32(&ln, (unsigned long)ok_inh);
    w25_ln_str(&ln, " unl=");
    w25_ln_u32(&ln, (unsigned long)ok_unl);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * sets the call-site parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_main\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
