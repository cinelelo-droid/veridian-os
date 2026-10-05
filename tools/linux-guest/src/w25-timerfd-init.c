/* w25-timerfd-init -- the guest-side timerfd(2) driver for
 * the w25-timerfd lane. Runs as /init inside the packed cpio
 * (the w25-epoll/w25-eventfd precedent: a tiny static
 * -nostdlib persona, no busybox), driving the guest kernel's
 * timer file descriptor FOR ITSELF end to end -- prior legs
 * only rode a timerfd as a notification door (w25-epoll fed
 * epoll_wait with it, w25-fd-notify sampled it through poll)
 * or as one stage inside a wider object census (w25-eventfd);
 * the timerfd syscall trio's own surface was never the
 * measured thing:
 *
 *   tcr  timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK|
 *        TFD_CLOEXEC) mints the timer fd -- abort-capable:
 *        a mint failure posts `w25tf tcr fail` and parks
 *        (the counted mark emits only after the rc check, so
 *        the fail line can never masquerade as its stage)
 *   one  one-shot: arm 50ms, poll posts POLLIN, read returns
 *        the 8-byte expiration count 1, the drained NONBLOCK
 *        read -EAGAINs
 *   per  periodic: arm 10ms first / 20ms interval, ~50ms of
 *        guest sleep accumulates the expirations into ONE
 *        read (count >= 2; the honest bound is recorded
 *        verbatim -- coalescing is real), disarm clears the
 *        pending ticks and the next read -EAGAINs
 *   gtm  timerfd_gettime on an ARMED 60s timer returns a
 *        nonzero remaining it_value -- the gettime sits on
 *        the syscall immediately after settime (the guest's
 *        CLOCK_MONOTONIC races ahead of the wall under KVM,
 *        so the read must not sit behind a mark flush), then
 *        disarms
 *   abs  TFD_TIMER_ABSTIME: an absolute deadline one second
 *        in the past is VALID (a negative relative it_value
 *        would answer -EINVAL) and fires on the next hrtimer
 *        tick -- a bounded poll posts POLLIN, the read returns
 *        exp=1
 *   dis  disarm via it_value=0 on an armed 60s timer: the
 *        post-disarm read -EAGAINs and a bounded poll stays
 *        silent
 *   inv  refusal bounds: timerfd_settime on a non-timer fd
 *        (/dev/null -- a real fd of the wrong object type)
 *        answers -EINVAL verbatim; timerfd_create on a bad
 *        clockid answers -EINVAL
 *   all  aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25tz`
 * prefix. Single process -- no fork, no emit gate. Wire order
 * is the causal order:
 *
 *   init < tcr < one < per < gtm < abs < dis < inv < all
 */
#include "w25-timerfd-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25tz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25tz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25tz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25tz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25tz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN/-EINVAL
 * returns ARE the evidence, so they print verbatim (-11/-22). */
static void tf_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Arm `fd` for a RELATIVE expiry: `ms` out, `ival_ms` period
 * (0 = one-shot). Returns the settime rc. */
static long tf_arm_ms(int fd, long ms, long ival_ms)
{
    struct w25_itimerspec its;

    its.it_interval.tv_sec = ival_ms / 1000;
    its.it_interval.tv_nsec = (ival_ms % 1000) * 1000000;
    its.it_value.tv_sec = ms / 1000;
    its.it_value.tv_nsec = (ms % 1000) * 1000000;
    return w25_timerfd_settime(fd, 0, &its,
                               (struct w25_itimerspec *)0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_pollfd pfd;
    struct w25_itimerspec cur;
    unsigned char u8b[8];
    unsigned long exp;
    long tfd, nfd, rc, n, dr, ev, g, s, ns, dis, rc2, ck;
    int tcr_ok, one_ok, per_ok, gtm_ok, abs_ok, dis_ok, inv_ok;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    {
        struct w25_timespec clk;
        long crc = w25_clock_gettime(W25_CLOCK_MONOTONIC, &clk);
        w25_ln_str(&ln, "veridian-ldd guest: w25tf init pid=");
        w25_ln_u32(&ln, (unsigned long)w25_getpid());
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)w25_getppid());
        w25_ln_str(&ln, " clk=");
        tf_ln_long(&ln, crc);
        w25_ln_flush(&ln);
    }

    /* --- tcr leg: mint the timer fd --------------------------
     * Emit-after-check: the counted `w25tf tcr` line posts only
     * on a live fd; a mint failure posts the fail mark and
     * parks -- every downstream stage needs the fd, so this is
     * the lane's one abort. */
    tfd = w25_timerfd_create(W25_CLOCK_MONOTONIC,
                             W25_TFD_NONBLOCK | W25_TFD_CLOEXEC);
    tcr_ok = tfd >= 0;
    if (!tcr_ok) {
        w25_mark("veridian-ldd guest: w25tf tcr fail\n");
        park();
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25tf tcr fd=");
    w25_ln_u32(&ln, (unsigned long)tfd);
    w25_ln_str(&ln, " rc=1\n");
    w25_ln_flush(&ln);

    pfd.fd = (int)tfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;

    /* --- one leg: the one-shot --------------------------------
     * Arm 50ms; poll posts POLLIN once the wheel fires (under
     * the racing guest clock the 50ms arm typically lands
     * expired before poll runs -- either way POLLIN answers);
     * the read returns the 8-byte expiration count 1; the
     * drained NONBLOCK read -EAGAINs. */
    rc = tf_arm_ms((int)tfd, 50, 0);
    ev = -1;
    n = -1;
    exp = 0;
    dr = -1;
    if (rc == 0) {
        pfd.revents = 0;
        rc2 = w25_poll(&pfd, 1, 5000);
        if (rc2 == 1)
            ev = pfd.revents;
        n = w25_read((int)tfd, (char *)u8b, 8);
        if (n == 8)
            exp = *(unsigned long *)u8b;
        dr = w25_read((int)tfd, (char *)u8b, 8);
    }
    one_ok = rc == 0 && ev == W25_POLLIN && n == 8 && exp == 1 &&
             dr == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25tf one rc=");
    tf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ev=");
    tf_ln_long(&ln, ev);
    w25_ln_str(&ln, " n=");
    tf_ln_long(&ln, n);
    w25_ln_str(&ln, " exp=");
    w25_ln_u32(&ln, exp);
    w25_ln_str(&ln, " dr=");
    tf_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)one_ok);
    w25_ln_flush(&ln);

    /* --- per leg: the periodic --------------------------------
     * Arm 10ms first / 20ms interval; ~50ms of guest sleep
     * accumulates the expirations into ONE read -- the count is
     * recorded verbatim (coalescing semantics are real: the
     * wheel's fires land in one read-out). Disarm clears the
     * pending ticks; the next read -EAGAINs. */
    rc = tf_arm_ms((int)tfd, 10, 20);
    n = -1;
    exp = 0;
    dis = -1;
    dr = -1;
    if (rc == 0) {
        w25_nanosleep(0, 50000000);
        n = w25_read((int)tfd, (char *)u8b, 8);
        if (n == 8)
            exp = *(unsigned long *)u8b;
        dis = tf_arm_ms((int)tfd, 0, 0); /* all-zero disarms */
        dr = w25_read((int)tfd, (char *)u8b, 8);
    }
    per_ok = rc == 0 && n == 8 && exp >= 2 && dis == 0 &&
             dr == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25tf per rc=");
    tf_ln_long(&ln, rc);
    w25_ln_str(&ln, " n=");
    tf_ln_long(&ln, n);
    w25_ln_str(&ln, " exp=");
    w25_ln_u32(&ln, exp);
    w25_ln_str(&ln, " dis=");
    tf_ln_long(&ln, dis);
    w25_ln_str(&ln, " dr=");
    tf_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)per_ok);
    w25_ln_flush(&ln);

    /* --- gtm leg: gettime on an ARMED timer -------------------
     * Arm 60s; the gettime sits on the ADJACENT syscall with no
     * emit between -- the guest's monotonic clock races the wall
     * (~6000x measured on this carrier), so any flush would let
     * the arm lapse. The remaining it_value lands nonzero; the
     * leg then disarms so the timer cannot leak into abs. */
    rc = tf_arm_ms((int)tfd, 60000, 0);
    g = -1;
    s = 0;
    ns = 0;
    dis = -1;
    if (rc == 0) {
        cur.it_value.tv_sec = 0;
        cur.it_value.tv_nsec = 0;
        g = w25_timerfd_gettime((int)tfd, &cur);
        if (g == 0) {
            s = cur.it_value.tv_sec;
            ns = cur.it_value.tv_nsec;
        }
        dis = tf_arm_ms((int)tfd, 0, 0);
    }
    gtm_ok = rc == 0 && g == 0 && (s != 0 || ns != 0) && dis == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25tf gtm rc=");
    tf_ln_long(&ln, rc);
    w25_ln_str(&ln, " g=");
    tf_ln_long(&ln, g);
    w25_ln_str(&ln, " s=");
    tf_ln_long(&ln, s);
    w25_ln_str(&ln, " ns=");
    tf_ln_long(&ln, ns);
    w25_ln_str(&ln, " dis=");
    tf_ln_long(&ln, dis);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)gtm_ok);
    w25_ln_flush(&ln);

    /* --- abs leg: TFD_TIMER_ABSTIME ----------------------------
     * The discriminant: an absolute deadline ALREADY PAST is a
     * valid arm -- rc 0, never -EINVAL the way a negative
     * relative it_value on a flags=0 arm would answer -- that
     * fires on the next hrtimer tick rather than inside
     * settime. Read CLOCK_MONOTONIC, arm ABSTIME at now-1s, a
     * bounded poll posts POLLIN, and the read returns exp=1.
     * (First attempt polled timeout 0 -- a past-deadline
     * hrtimer is still asynchronous, and the nonblocking poll
     * legitimately raced the tick: arm rc 0, poll 0, read
     * -EAGAIN. The bound waits for the tick.) */
    {
        struct w25_timespec now;
        struct w25_itimerspec its;

        ck = w25_clock_gettime(W25_CLOCK_MONOTONIC, &now);
        its.it_interval.tv_sec = 0;
        its.it_interval.tv_nsec = 0;
        its.it_value.tv_sec = now.tv_sec - 1;
        its.it_value.tv_nsec = now.tv_nsec;
        rc = ck == 0 ? w25_timerfd_settime((int)tfd,
                                           W25_TFD_TIMER_ABSTIME,
                                           &its,
                                           (struct w25_itimerspec *)0)
                     : ck;
        ev = -1;
        n = -1;
        exp = 0;
        dr = -1;
        if (rc == 0) {
            pfd.revents = 0;
            rc2 = w25_poll(&pfd, 1, 5000);
            if (rc2 == 1)
                ev = pfd.revents;
            n = w25_read((int)tfd, (char *)u8b, 8);
            if (n == 8)
                exp = *(unsigned long *)u8b;
            dr = w25_read((int)tfd, (char *)u8b, 8);
        }
        abs_ok = ck == 0 && rc == 0 && ev == W25_POLLIN &&
                 n == 8 && exp == 1 && dr == -W25_EAGAIN;
        w25_ln_str(&ln, "veridian-ldd guest: w25tf abs ck=");
        tf_ln_long(&ln, ck);
        w25_ln_str(&ln, " rc=");
        tf_ln_long(&ln, rc);
        w25_ln_str(&ln, " ev=");
        tf_ln_long(&ln, ev);
        w25_ln_str(&ln, " n=");
        tf_ln_long(&ln, n);
        w25_ln_str(&ln, " exp=");
        w25_ln_u32(&ln, exp);
        w25_ln_str(&ln, " dr=");
        tf_ln_long(&ln, dr);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)abs_ok);
        w25_ln_flush(&ln);
    }

    /* --- dis leg: disarm via it_value=0 ------------------------
     * Arm 60s (so the disarm provably cancels a live timer, not
     * a spent one), settime all-zero disarms, the read -EAGAINs,
     * a bounded poll stays silent. */
    rc2 = tf_arm_ms((int)tfd, 60000, 0);
    dis = -1;
    dr = -1;
    ev = -1;
    if (rc2 == 0) {
        cur.it_value.tv_sec = 0;
        cur.it_value.tv_nsec = 0;
        cur.it_interval.tv_sec = 0;
        cur.it_interval.tv_nsec = 0;
        dis = w25_timerfd_settime((int)tfd, 0, &cur,
                                  (struct w25_itimerspec *)0);
        dr = w25_read((int)tfd, (char *)u8b, 8);
        pfd.revents = 0;
        n = w25_poll(&pfd, 1, 150);
        if (n == 1)
            ev = pfd.revents;
        else if (n == 0)
            ev = 0;
    }
    dis_ok = rc2 == 0 && dis == 0 && dr == -W25_EAGAIN && ev == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25tf dis arm=");
    tf_ln_long(&ln, rc2);
    w25_ln_str(&ln, " rc=");
    tf_ln_long(&ln, dis);
    w25_ln_str(&ln, " dr=");
    tf_ln_long(&ln, dr);
    w25_ln_str(&ln, " ev=");
    tf_ln_long(&ln, ev);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)dis_ok);
    w25_ln_flush(&ln);

    /* --- inv leg: the refusal bounds ---------------------------
     * settime on a NON-timer fd answers -EINVAL (a real fd of
     * the wrong object type -- /dev/null, not -EBADF); create
     * on a clockid the kernel does not support answers -EINVAL. */
    nfd = w25_open("/dev/null", O_RDONLY, 0);
    rc = -1;
    if (nfd >= 0) {
        struct w25_itimerspec its;
        its.it_interval.tv_sec = 0;
        its.it_interval.tv_nsec = 0;
        its.it_value.tv_sec = 1;
        its.it_value.tv_nsec = 0;
        rc = w25_timerfd_settime((int)nfd, 0, &its,
                                 (struct w25_itimerspec *)0);
        w25_close((int)nfd);
    }
    rc2 = w25_timerfd_create(999, 0);
    if (rc2 >= 0)
        w25_close((int)rc2);
    inv_ok = rc == -W25_EINVAL && rc2 == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25tf inv rc1=");
    tf_ln_long(&ln, rc);
    w25_ln_str(&ln, " rc2=");
    tf_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_flush(&ln);

    ok = tcr_ok && one_ok && per_ok && gtm_ok && abs_ok &&
         dis_ok && inv_ok;
    /* Every `all` field derives from a recorded event: the fd
     * mint, both expiry read-outs, the armed gettime, the
     * absolute past-deadline fire, the disarm drain, and both
     * refusal rcs. */
    w25_ln_str(&ln, "veridian-ldd guest: w25tf all tcr=");
    w25_ln_u32(&ln, (unsigned long)tcr_ok);
    w25_ln_str(&ln, " one=");
    w25_ln_u32(&ln, (unsigned long)one_ok);
    w25_ln_str(&ln, " per=");
    w25_ln_u32(&ln, (unsigned long)per_ok);
    w25_ln_str(&ln, " gtm=");
    w25_ln_u32(&ln, (unsigned long)gtm_ok);
    w25_ln_str(&ln, " abs=");
    w25_ln_u32(&ln, (unsigned long)abs_ok);
    w25_ln_str(&ln, " dis=");
    w25_ln_u32(&ln, (unsigned long)dis_ok);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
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
