/* w25-eventfd-init -- the guest-side eventfd/timerfd driver for
 * the w25-eventfd lane. Runs as /init inside the packed cpio
 * (the w25-epoll/w25-fd-notify precedent: a tiny static
 * -nostdlib persona, no busybox), driving the guest kernel's
 * anon-inode counter + timer fds end to end FOR THEMSELVES --
 * prior legs only rode eventfd/timerfd as notification doors
 * behind epoll/poll waits (w25-epoll, w25-fd-notify); this
 * lane exercises the fds' own semantics natively:
 *
 *   eventfd2(0, NONBLOCK|CLOEXEC) mints the counter fd -> `efd`
 *   acc  accumulate semantics: write 5 + write 7, one read
 *        returns the whole 12 and resets the counter to 0;
 *        the next NONBLOCK read on the emptied counter
 *        answers -EAGAIN
 *   pol  poll(2) readiness tracks the counter state:
 *        counter 0 -> POLLOUT only (writable, not readable);
 *        write 2 -> POLLIN|POLLOUT; drain -> POLLOUT again
 *   sat  the ULLONG_MAX-1 bound: write 0xFFFFFFFFFFFFFFFE in
 *        one 8-byte write, the next 1-unit write answers
 *        -EAGAIN, poll withdraws POLLOUT (POLLIN only), and
 *        the drain read returns the full counter
 *   sem  eventfd2(0, SEMAPHORE|NONBLOCK|CLOEXEC) -> `sem`
 *   sct  counting-semaphore semantics: write 3, then three
 *        reads of exactly 1 each (never the whole counter),
 *        the fourth answers -EAGAIN
 *   frk  fork(): the rendezvous pipes arm the child's emit
 *        gate; the counter carries the parent's pre-fork 5
 *   wr   child (w25ec): one 8-byte write of 21 into the
 *        INHERITED eventfd -- same file description, same
 *        counter
 *   shr  parent: the shared-counter read returns 26 = 5 + 21
 *        (a private copy could only show the parent's 5);
 *        the next read -EAGAINs on the now-drained counter
 *   rp   wait4 reaps the child, exit status 14
 *   tfd  timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC)
 *   one  one-shot: arm 200ms, poll posts POLLIN, read returns
 *        expiration count 1, next read -EAGAIN, a follow-up
 *        poll stays silent, timerfd_gettime reports the spent
 *        spec all-zero (disarmed)
 *   per  periodic: arm interval 100ms / first 100ms, sleep
 *        ~350ms, read returns the accumulated expiration count
 *        (>=2); sleep again, second read accumulates more
 *        (>=1 -- the wheel still fires); disarm + drain leaves
 *        read -EAGAIN and a silent poll
 *   all  aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25ez`
 * prefix. The fork leg is two processes, so a go/ack pipe pair
 * serializes the emitters -- the child emits only while the
 * parent is parked on a blocking ack read (the w25-sysv-shm
 * serializer, itself the w25-fifo-pipe lesson); wire order is
 * the causal order:
 *
 *   init < efd < acc < pol < sat < sem < sct < frk < wr
 *     < shr < rp < tfd < one < per < all
 */
#include "w25-eventfd-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25ez` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25ez printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25ez echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25ez echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25ez mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN returns
 * ARE the evidence, so they print verbatim (-11). */
static void ef_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Wide decimal for the saturated-counter read-out: the
 * ULLONG_MAX-1 drain is 20 digits and the shared door's
 * w25_ln_u32 scratch (t[16]) does not fit it -- the pinned
 * header is not ours to grow, so the lane carries its own
 * correctly-sized printer. */
static void ef_ln_u64(struct w25_ln *l, unsigned long v)
{
    char t[24];
    int i = 0;
    if (v == 0) {
        w25_ln_str(l, "0");
        return;
    }
    while (v) {
        t[i++] = (char)('0' + (v % 10));
        v /= 10;
    }
    while (i && l->n < W25_LN_MAX - 2)
        l->b[l->n++] = t[--i];
}

/* Arm `fd` for a RELATIVE expiry: `ms` out, `ival_ms` period
 * (0 = one-shot). Returns the settime rc. */
static long ef_arm_ms(int fd, long ms, long ival_ms)
{
    struct w25_itimerspec its;

    its.it_interval.tv_sec = ival_ms / 1000;
    its.it_interval.tv_nsec = (ival_ms % 1000) * 1000000;
    its.it_value.tv_sec = ms / 1000;
    its.it_value.tv_nsec = (ms % 1000) * 1000000;
    return w25_timerfd_settime(fd, 0, &its,
                               (struct w25_itimerspec *)0);
}

/* The child's copy of the lane: one go-gated write into the
 * inherited eventfd, its mark emitted while the parent is
 * parked on the ack read, then ack + exit(14). */
static void child_run(int go_r, int ack_w, int efd)
{
    static struct w25_ln ln;
    char one = 0;
    unsigned long v = 21;
    long rc;

    ln.n = 0;

    /* Phase 1 (go-gated): the parent's init/efd/acc/pol/sat/
     * sem/sct/frk marks are on the wire and the counter holds
     * the parent's pre-fork 5. Write +21 into the SAME counter
     * -- the file description rides the fork, so this is a
     * shared-counter write, not a per-process copy. */
    w25_read(go_r, &one, 1);
    rc = w25_write(efd, (const char *)&v, 8);
    w25_ln_str(&ln, "veridian-ldd guest: w25ec wr rc=");
    ef_ln_long(&ln, rc);
    w25_ln_str(&ln, " v=");
    ef_ln_u64(&ln, rc == 8 ? v : 0);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(14);
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_pollfd pfd;
    struct w25_itimerspec cur;
    int go[2], ack[2];
    unsigned char u8b[8];
    unsigned long u64v, rd;
    char ch;
    long efd, mfd, tfd, rc, n, c, w;
    long v1, v2, v3, dr, e0, e1, e2, exp, ex2;
    int st = 0;
    int efd_ok, acc_ok, pol_ok, sat_ok, sem_ok, sct_ok;
    int frk_ok, shr_ok, rp_ok, tfd_ok, one_ok, per_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    {
        struct w25_timespec clk;
        long crc = w25_clock_gettime(W25_CLOCK_MONOTONIC, &clk);
        w25_ln_str(&ln, "veridian-ldd guest: w25ef init pid=");
        w25_ln_u32(&ln, (unsigned long)w25_getpid());
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)w25_getppid());
        w25_ln_str(&ln, " clk=");
        ef_ln_long(&ln, crc);
        w25_ln_flush(&ln);
    }

    /* --- efd leg: mint the counter fd ------------------------ */
    efd = w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25ef efd fd=");
    w25_ln_u32(&ln, efd < 0 ? 0 : (unsigned long)efd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, efd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (efd < 0) {
        w25_mark("veridian-ldd guest: w25ef efd fail\n");
        park();
    }
    efd_ok = 1;

    /* --- acc leg: accumulate semantics ------------------------
     * Two 8-byte writes add 5+7 into the counter; ONE read
     * returns the whole 12 and resets it; a second read on the
     * emptied NONBLOCK counter is -EAGAIN. */
    u64v = 5;
    rc = w25_write((int)efd, (const char *)&u64v, 8);
    if (rc == 8) {
        u64v = 7;
        rc = w25_write((int)efd, (const char *)&u64v, 8);
    }
    n = -1;
    dr = -1;
    u64v = 0;
    if (rc == 8) {
        n = w25_read((int)efd, (char *)u8b, 8);
        if (n == 8)
            u64v = *(unsigned long *)u8b;
        dr = w25_read((int)efd, (char *)u8b, 8);
    } else {
        n = rc;
    }
    acc_ok = n == 8 && u64v == 12 && dr == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25ef acc v=");
    ef_ln_u64(&ln, u64v);
    w25_ln_str(&ln, " dr=");
    ef_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)acc_ok);
    w25_ln_flush(&ln);

    /* --- pol leg: poll(2) readiness tracks the counter -------
     * The counter sits at 0 (acc drained it): POLLOUT only.
     * write 2 -> POLLIN joins POLLOUT. The drain read drops it
     * back to POLLOUT -- readiness is the counter's state, not
     * a latched edge. */
    pfd.fd = (int)efd;
    pfd.events = W25_POLLIN | W25_POLLOUT;
    pfd.revents = 0;
    e0 = -1;
    e1 = -1;
    e2 = -1;
    rc = w25_poll(&pfd, 1, 0);
    if (rc == 1)
        e0 = pfd.revents;
    u64v = 2;
    n = w25_write((int)efd, (const char *)&u64v, 8);
    if (n == 8) {
        pfd.revents = 0;
        rc = w25_poll(&pfd, 1, 0);
        if (rc == 1)
            e1 = pfd.revents;
        n = w25_read((int)efd, (char *)u8b, 8);
        if (n == 8) {
            pfd.revents = 0;
            rc = w25_poll(&pfd, 1, 0);
            if (rc == 1)
                e2 = pfd.revents;
        }
    }
    pol_ok = e0 == W25_POLLOUT &&
             e1 == (W25_POLLIN | W25_POLLOUT) &&
             e2 == W25_POLLOUT;
    w25_ln_str(&ln, "veridian-ldd guest: w25ef pol e0=");
    ef_ln_long(&ln, e0);
    w25_ln_str(&ln, " e1=");
    ef_ln_long(&ln, e1);
    w25_ln_str(&ln, " e2=");
    ef_ln_long(&ln, e2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)pol_ok);
    w25_ln_flush(&ln);

    /* --- sat leg: the ULLONG_MAX-1 bound ----------------------
     * One write packs the counter to 0xFFFFFFFFFFFFFFFE; the
     * next 1-unit write would overflow it, so NONBLOCK answers
     * -EAGAIN; poll withdraws POLLOUT (POLLIN only); the drain
     * read returns the full 20-digit counter and POLLOUT comes
     * back. */
    u64v = ~0UL - 1; /* 0xFFFFFFFFFFFFFFFE -- the writable max. */
    n = w25_write((int)efd, (const char *)&u64v, 8);
    u64v = 1;
    dr = -1;
    e1 = -1;
    e2 = -1;
    rd = 0;
    if (n == 8) {
        dr = w25_write((int)efd, (const char *)&u64v, 8);
        pfd.revents = 0;
        rc = w25_poll(&pfd, 1, 0);
        if (rc == 1)
            e1 = pfd.revents;
        n = w25_read((int)efd, (char *)u8b, 8);
        if (n == 8) {
            rd = *(unsigned long *)u8b;
            pfd.revents = 0;
            rc = w25_poll(&pfd, 1, 0);
            if (rc == 1)
                e2 = pfd.revents;
        }
    }
    sat_ok = dr == -W25_EAGAIN && e1 == W25_POLLIN &&
             rd == ~0UL - 1 && e2 == W25_POLLOUT;
    w25_ln_str(&ln, "veridian-ldd guest: w25ef sat w2=");
    ef_ln_long(&ln, dr);
    w25_ln_str(&ln, " ev=");
    ef_ln_long(&ln, e1);
    w25_ln_str(&ln, " dr=");
    ef_ln_u64(&ln, rd);
    w25_ln_str(&ln, " e2=");
    ef_ln_long(&ln, e2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sat_ok);
    w25_ln_flush(&ln);

    /* --- sem leg: the counting semaphore ---------------------- */
    mfd = w25_eventfd2(0, W25_EFD_SEMAPHORE | W25_EFD_NONBLOCK |
                          W25_EFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25ef sem fd=");
    w25_ln_u32(&ln, mfd < 0 ? 0 : (unsigned long)mfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, mfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (mfd < 0) {
        w25_mark("veridian-ldd guest: w25ef sem fail\n");
        park();
    }
    sem_ok = 1;

    /* sct: EFD_SEMAPHORE makes each read return 1 and decrement
     * the counter, never the whole -- three reads of 1 drain a
     * counter of 3; the fourth is -EAGAIN. */
    u64v = 3;
    v1 = v2 = v3 = dr = -1;
    n = w25_write((int)mfd, (const char *)&u64v, 8);
    if (n == 8) {
        n = w25_read((int)mfd, (char *)u8b, 8);
        v1 = n == 8 ? (long)*(unsigned long *)u8b : n;
        n = w25_read((int)mfd, (char *)u8b, 8);
        v2 = n == 8 ? (long)*(unsigned long *)u8b : n;
        n = w25_read((int)mfd, (char *)u8b, 8);
        v3 = n == 8 ? (long)*(unsigned long *)u8b : n;
        dr = w25_read((int)mfd, (char *)u8b, 8);
    }
    sct_ok = v1 == 1 && v2 == 1 && v3 == 1 && dr == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25ef sct r1=");
    ef_ln_long(&ln, v1);
    w25_ln_str(&ln, " r2=");
    ef_ln_long(&ln, v2);
    w25_ln_str(&ln, " r3=");
    ef_ln_long(&ln, v3);
    w25_ln_str(&ln, " dr=");
    ef_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sct_ok);
    w25_ln_flush(&ln);

    /* --- frk leg: rendezvous pipes + fork ---------------------
     * The parent's 5 lands in the counter BEFORE the fork so
     * the child's +21 must sum to 26 on a shared file
     * description (a private copy would show only 5). */
    u64v = 5;
    rc = w25_write((int)efd, (const char *)&u64v, 8);
    frk_ok = 0;
    shr_ok = 0;
    rp_ok = 0;
    if (rc == 8 && w25_pipe(go) >= 0 && w25_pipe(ack) >= 0) {
        c = w25_fork();
        if (c < 0) {
            w25_mark("veridian-ldd guest: w25ef frk fail\n");
            park();
        }
        if (c == 0)
            child_run(go[0], ack[1], (int)efd);
        frk_ok = 1;
        w25_ln_str(&ln, "veridian-ldd guest: w25ef frk rc=");
        ef_ln_long(&ln, c);
        w25_ln_str(&ln, " child=");
        w25_ln_u32(&ln, (unsigned long)c);
        w25_ln_flush(&ln);

        /* Release the child's write+emit; the ack lands only
         * after `w25ec wr` is on the wire and the child parked
         * -- the parent's read below provably samples the
         * shared counter AFTER the child's add. */
        w25_write(go[1], "g", 1);
        w25_read(ack[0], &ch, 1);

        /* --- shr leg: the fork-shared counter -----------------
         * One counter shared parent<->child: 5 + 21 = 26.
         * The drain follows for the record (empty NONBLOCK read
         * is -EAGAIN). */
        n = w25_read((int)efd, (char *)u8b, 8);
        rd = n == 8 ? *(unsigned long *)u8b : 0;
        dr = w25_read((int)efd, (char *)u8b, 8);
        shr_ok = n == 8 && rd == 26 && dr == -W25_EAGAIN;
        w25_ln_str(&ln, "veridian-ldd guest: w25ef shr v=");
        ef_ln_u64(&ln, rd);
        w25_ln_str(&ln, " dr=");
        ef_ln_long(&ln, dr);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)shr_ok);
        w25_ln_flush(&ln);

        /* --- rp leg: reap; xst 14 is the child's verdict byte - */
        w = w25_wait4(c, &st, 0);
        {
            int exited = (w > 0 && (st & 0x7f) == 0);
            int xst = exited ? ((st >> 8) & 0xff) : 0;
            rp_ok = (w == c) && exited && xst == 14;
            w25_ln_str(&ln, "veridian-ldd guest: w25ef rp rc=");
            ef_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=");
            w25_ln_u32(&ln, (unsigned long)xst);
            w25_ln_str(&ln, " ok=");
            w25_ln_u32(&ln, (unsigned long)rp_ok);
            w25_ln_flush(&ln);
        }
    } else {
        w25_mark("veridian-ldd guest: w25ef frk fail\n");
        park();
    }

    /* --- tfd leg: mint the timer fd --------------------------- */
    tfd = w25_timerfd_create(W25_CLOCK_MONOTONIC,
                             W25_TFD_NONBLOCK | W25_TFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25ef tfd fd=");
    w25_ln_u32(&ln, tfd < 0 ? 0 : (unsigned long)tfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, tfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (tfd < 0) {
        w25_mark("veridian-ldd guest: w25ef tfd fail\n");
        park();
    }
    tfd_ok = 1;

    /* --- one leg: the one-shot --------------------------------
     * Arm 200ms; poll posts POLLIN when the timer wheel fires;
     * the read returns the 8-byte expiration count (1 for a
     * one-shot); a second NONBLOCK read -EAGAINs; a bounded
     * poll stays silent (nothing pending); gettime reports the
     * spent spec all-zero. */
    rc = ef_arm_ms((int)tfd, 200, 0);
    pfd.fd = (int)tfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    e1 = -1;
    n = -1;
    exp = 0;
    dr = -1;
    e2 = -1;
    v3 = -1;
    if (rc == 0) {
        w25_poll(&pfd, 1, 5000);
        e1 = pfd.revents;
        n = w25_read((int)tfd, (char *)u8b, 8);
        if (n == 8)
            exp = *(unsigned long *)u8b;
        dr = w25_read((int)tfd, (char *)u8b, 8);
        pfd.revents = 0;
        e2 = w25_poll(&pfd, 1, 150);
        cur.it_value.tv_sec = 1;
        cur.it_value.tv_nsec = 1;
        cur.it_interval.tv_sec = 1;
        cur.it_interval.tv_nsec = 1;
        v3 = w25_timerfd_gettime((int)tfd, &cur);
    }
    one_ok = e1 == W25_POLLIN && n == 8 && exp == 1 &&
             dr == -W25_EAGAIN && e2 == 0 && v3 == 0 &&
             cur.it_value.tv_sec == 0 && cur.it_value.tv_nsec == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ef one rc=");
    ef_ln_long(&ln, rc);
    w25_ln_str(&ln, " ev=");
    ef_ln_long(&ln, e1);
    w25_ln_str(&ln, " n=");
    ef_ln_long(&ln, n);
    w25_ln_str(&ln, " exp=");
    ef_ln_u64(&ln, exp);
    w25_ln_str(&ln, " dr=");
    ef_ln_long(&ln, dr);
    w25_ln_str(&ln, " p0=");
    ef_ln_long(&ln, e2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)one_ok);
    w25_ln_flush(&ln);

    /* --- per leg: the periodic --------------------------------
     * Arm 100ms/100ms; ~350ms of guest sleep accumulates >=2
     * expirations into ONE read; a second sleep adds more (the
     * wheel still fires -- the periodic keeps running between
     * reads); disarm + the pending-expiry drain leaves -EAGAIN
     * and a silent poll. */
    rc = ef_arm_ms((int)tfd, 100, 100);
    n = -1;
    v1 = -1;
    exp = 0;
    ex2 = 0;
    dr = -1;
    e2 = -1;
    if (rc == 0) {
        w25_nanosleep(0, 350000000);
        n = w25_read((int)tfd, (char *)u8b, 8);
        if (n == 8)
            exp = *(unsigned long *)u8b;
        w25_nanosleep(0, 250000000);
        v1 = w25_read((int)tfd, (char *)u8b, 8);
        if (v1 == 8)
            ex2 = *(unsigned long *)u8b;
        dr = ef_arm_ms((int)tfd, 0, 0); /* all-zero disarms */
        v2 = w25_read((int)tfd, (char *)u8b, 8);
        pfd.revents = 0;
        e2 = w25_poll(&pfd, 1, 150);
    } else {
        v2 = -1;
    }
    per_ok = n == 8 && exp >= 2 && v1 == 8 && ex2 >= 1 &&
             dr == 0 && v2 == -W25_EAGAIN && e2 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ef per rc=");
    ef_ln_long(&ln, rc);
    w25_ln_str(&ln, " n=");
    ef_ln_long(&ln, n);
    w25_ln_str(&ln, " exp=");
    ef_ln_u64(&ln, exp);
    w25_ln_str(&ln, " ex2=");
    ef_ln_u64(&ln, ex2);
    w25_ln_str(&ln, " dis=");
    ef_ln_long(&ln, dr);
    w25_ln_str(&ln, " dr=");
    ef_ln_long(&ln, v2);
    w25_ln_str(&ln, " p0=");
    ef_ln_long(&ln, e2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)per_ok);
    w25_ln_flush(&ln);

    ok = efd_ok && acc_ok && pol_ok && sat_ok && sem_ok &&
         sct_ok && frk_ok && shr_ok && rp_ok && tfd_ok &&
         one_ok && per_ok;
    /* Every `all` field derives from a recorded event: the fd
     * creations, the counter read-outs, the poll verdicts, the
     * shared-counter sum, the reap, and the timer expiry
     * counts. */
    w25_ln_str(&ln, "veridian-ldd guest: w25ef all efd=");
    w25_ln_u32(&ln, (unsigned long)efd_ok);
    w25_ln_str(&ln, " acc=");
    w25_ln_u32(&ln, (unsigned long)acc_ok);
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, (unsigned long)pol_ok);
    w25_ln_str(&ln, " sat=");
    w25_ln_u32(&ln, (unsigned long)sat_ok);
    w25_ln_str(&ln, " sem=");
    w25_ln_u32(&ln, (unsigned long)sem_ok);
    w25_ln_str(&ln, " sct=");
    w25_ln_u32(&ln, (unsigned long)sct_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " shr=");
    w25_ln_u32(&ln, (unsigned long)shr_ok);
    w25_ln_str(&ln, " rp=");
    w25_ln_u32(&ln, (unsigned long)rp_ok);
    w25_ln_str(&ln, " tfd=");
    w25_ln_u32(&ln, (unsigned long)tfd_ok);
    w25_ln_str(&ln, " one=");
    w25_ln_u32(&ln, (unsigned long)one_ok);
    w25_ln_str(&ln, " per=");
    w25_ln_u32(&ln, (unsigned long)per_ok);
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
