/* w25-epoll-init -- the guest-side epoll driver for the
 * w25-epoll lane. Runs as /init inside the packed cpio (the
 * w25-sig/w25-mm/w25-fd precedent: a tiny static persona, no
 * busybox), driving the guest kernel's event-multiplexing
 * machinery end to end for the first time as a dedicated
 * path:
 *
 *   epoll_create1(EPOLL_CLOEXEC) -> `epc`
 *   timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC) -> `tfd`
 *   epoll_ctl(ADD, tfd, EPOLLIN, data.fd=tfd) -> `add`
 *   timerfd_settime one-shot 500ms armed adjacent to the wait
 *     -> `arm`
 *   epoll_wait(5000): the event lands only when the guest
 *     kernel's timer wheel posts the expiry -- a real blocked
 *     wait measured on CLOCK_MONOTONIC around the call,
 *     driven by the guest's own timer interrupt cadence (the
 *     VMM's LAPIC/PIT models; nothing canned) -> `wt1`
 *   epoll_wait again with NO read in between: the unread
 *     expiry keeps the fd ready, so a level-triggered
 *     interest re-reports it -> n=1 -> `lvl` (the LT proof)
 *   read(tfd) drains the expiry (n=8, exp>=1); a third
 *     epoll_wait(150ms) reports nothing -> `trd`
 *   epoll_ctl(MOD, tfd, data.fd=0x1e7 magic) + re-arm 400ms
 *     + epoll_wait -> n=1, data.fd=487: the MOD'd interest
 *     (mask+data replaced) is what fires -> `mod`
 *   eventfd2(0, NONBLOCK|CLOEXEC) -> `efd`
 *   epoll_ctl(ADD, efd, EPOLLIN) -> `ead`
 *   write(efd, 1): epoll_wait -> n=1, and a second wait with
 *     no read in between -> n=1 again (the counter still
 *     nonzero keeps the fd ready -- LT re-report #2) -> `evl`
 *   epoll_ctl(DEL, efd): write 5 leaves the fd itself
 *     readable but the epfd no longer watches it ->
 *     epoll_wait(150ms) n=0 -> `del`
 *   socketpair(AF_UNIX, SOCK_STREAM|NONBLOCK|CLOEXEC) -> `sp`
 *   epoll_ctl(ADD, sv[0], EPOLLIN|EPOLLET) -> `eta`
 *   write(sv[1], "ab", 2): epoll_wait -> n=1 EPOLLIN on the
 *     data.fd the ADD registered -> `et1`
 *   read(sv[0], 1 byte) leaves 'b' still buffered: an edge
 *     interest reports only the readiness transition, so
 *     epoll_wait(200ms) -> n=0 despite pending data -> `et2`
 *     (the EPOLLET proof -- level semantics would re-report)
 *   write(sv[1], "c", 1): a NEW transition fires -> n=1;
 *     drain to -EAGAIN collects the 2 remaining bytes ->
 *     `et3`
 *   then the `w25ep all` aggregate and park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25mz`
 * prefix. Every `all` stage field is derived from a recorded
 * event -- the fd rcs, the wait n/events/cookie/elapsed, the
 * byte/counter read-outs, the drained re-waits -- so a stubbed
 * leg (a wait that always fires, an edge that re-fires on a
 * partial drain, a deleted fd still reporting) changes a
 * printed field.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sig/w25-mm/w25-fd.
 */
#include "w25-epoll-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-mm-init's hush; the marks emit
 * under the uncounted `w25mz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25mz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25mz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25mz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25mz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN drains
 * ARE the evidence, so they print verbatim (-11). */
static void ep_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Monotonic milliseconds between two CLOCK_MONOTONIC samples. */
static unsigned long ep_delta_ms(const struct w25_timespec *a,
                                 const struct w25_timespec *b)
{
    long sec = b->tv_sec - a->tv_sec;
    long nsec = b->tv_nsec - a->tv_nsec;
    return (unsigned long)(sec * 1000 + nsec / 1000000);
}

/* Arm a one-shot relative expiry `ms` out on the timerfd. */
static long ep_arm_ms(int tfd, long ms)
{
    struct w25_itimerspec its;

    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 0;
    its.it_value.tv_sec = ms / 1000;
    its.it_value.tv_nsec = (ms % 1000) * 1000000;
    return w25_timerfd_settime(tfd, 0, &its,
                               (struct w25_itimerspec *)0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_epoll_event ev;
    struct w25_epoll_event evs[4];
    struct w25_timespec ts0, ts1;
    unsigned char u8b[8];
    unsigned char sbuf[8];
    unsigned long ela, exp, u64v;
    int sv[2];
    long rc, n, epfd, tfd, efd, w2, rb;
    int epc_ok, tfd_ok, add_ok, arm_ok, wt1_ok, lvl_ok;
    int trd_ok, mod_ok, efd_ok, ead_ok, evl_ok, del_ok;
    int sp_ok, eta_ok, et1_ok, et2_ok, et3_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25ep init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- epoll instance ------------------------------------ */
    epfd = w25_epoll_create1(W25_EPOLL_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep epc fd=");
    w25_ln_u32(&ln, epfd < 0 ? 0 : (unsigned long)epfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, epfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (epfd < 0) {
        w25_mark("veridian-ldd guest: w25ep epc fail\n");
        park();
    }
    epc_ok = 1;

    /* --- level leg over timerfd: the wait is the guest's own
     * timer wheel posting the expiry ------------------------ */
    tfd = w25_timerfd_create(W25_CLOCK_MONOTONIC,
                             W25_TFD_NONBLOCK | W25_TFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep tfd fd=");
    w25_ln_u32(&ln, tfd < 0 ? 0 : (unsigned long)tfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, tfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (tfd < 0) {
        w25_mark("veridian-ldd guest: w25ep tfd fail\n");
        park();
    }
    tfd_ok = 1;

    /* Register the timerfd under a default (level-triggered)
     * EPOLLIN interest; data.fd carries the fd back. */
    ev.events = W25_EPOLLIN;
    ev.data = (unsigned long)tfd;
    rc = w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_ADD, (int)tfd,
                       &ev);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep add rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep add fail\n");
        park();
    }
    add_ok = 1;

    /* Arm a 500ms one-shot for the stage mark (the settime rc
     * IS the stage event). The expiry the wait measures is a
     * fresh re-arm adjacent to the call below -- the emit gap
     * between the marks dilates ~40x against CLOCK_MONOTONIC
     * (the w25-fd-notify precedent). */
    rc = ep_arm_ms((int)tfd, 500);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep arm rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep arm fail\n");
        park();
    }
    arm_ok = 1;

    /* The multiplexed wait: epoll_wait only returns when the
     * timer wheel fires on the real LAPIC/PIT cadence -- a
     * real guest-time wait, CLOCK_MONOTONIC-bracketed. The
     * arm above expires inside the emit gap between the
     * marks (this carrier's exit-heavy trace dilates
     * userspace wall-clock ~40x against the timer wheel's
     * CLOCK_MONOTONIC cadence -- the first run showed the
     * wait finding EPOLLIN already posted with ela=0), so
     * the leg re-arms a fresh one-shot adjacent to the call
     * (settime clears the pending ticks): expiry then lands
     * strictly inside the wait window no matter the
     * dilation. */
    ep_arm_ms((int)tfd, 500);
    ts0.tv_sec = 0;
    ts0.tv_nsec = 0;
    ts1 = ts0;
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts0);
    evs[0].events = 0;
    evs[0].data = 0;
    n = w25_epoll_wait((int)epfd, evs, 1, 5000);
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts1);
    ela = ep_delta_ms(&ts0, &ts1);
    wt1_ok = n == 1 && (evs[0].events & W25_EPOLLIN) &&
             evs[0].data == (unsigned long)tfd && ela >= 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep wt1 n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)(evs[0].events &
                                    W25_EPOLLIN));
    w25_ln_str(&ln, " dfd=");
    w25_ln_u32(&ln, (unsigned long)evs[0].data);
    w25_ln_str(&ln, " ela=");
    w25_ln_u32(&ln, ela);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)wt1_ok);
    w25_ln_flush(&ln);

    /* Level semantics: the expiry sits UNREAD, so the fd is
     * still ready -- a second wait on the unchanged interest
     * re-reports it without any new event. A pretend-level
     * epoll that only ever fires on transitions returns 0
     * here. */
    evs[0].events = 0;
    evs[0].data = 0;
    n = w25_epoll_wait((int)epfd, evs, 1, 250);
    lvl_ok = n == 1 && (evs[0].events & W25_EPOLLIN) &&
             evs[0].data == (unsigned long)tfd;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep lvl n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)(evs[0].events &
                                    W25_EPOLLIN));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)lvl_ok);
    w25_ln_flush(&ln);

    /* Drain: the 8-byte expiry count comes off the fd, and
     * once drained a bounded wait reports nothing -- the
     * level report tracked real readiness, not a latch. */
    n = w25_read((int)tfd, (char *)u8b, 8);
    exp = n == 8 ? *(unsigned long *)u8b : 0;
    evs[0].events = 0;
    evs[0].data = 0;
    w2 = w25_epoll_wait((int)epfd, evs, 1, 150);
    trd_ok = n == 8 && exp >= 1 && w2 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep trd n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " exp=");
    w25_ln_u32(&ln, exp);
    w25_ln_str(&ln, " w0=");
    ep_ln_long(&ln, w2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)trd_ok);
    w25_ln_flush(&ln);

    /* --- MOD leg: replace the registered interest's data --
     * the returned event must carry the NEW cookie, proving
     * EPOLL_CTL_MOD really rewrote the interest entry. */
    ev.events = W25_EPOLLIN;
    ev.data = 487; /* 0x1e7 magic -- no real fd. */
    rc = w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_MOD, (int)tfd,
                       &ev);
    n = -1;
    evs[0].events = 0;
    evs[0].data = 0;
    if (rc == 0 && ep_arm_ms((int)tfd, 400) == 0)
        n = w25_epoll_wait((int)epfd, evs, 1, 4000);
    mod_ok = rc == 0 && n == 1 &&
             (evs[0].events & W25_EPOLLIN) && evs[0].data == 487;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep mod rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_str(&ln, " n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " dfd=");
    w25_ln_u32(&ln, (unsigned long)evs[0].data);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mod_ok);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep mod fail\n");
        park();
    }
    /* The timerfd stays registered under the MOD'd cookie but
     * must never fire into the later legs' waits: disarm it
     * (all-zero it_value) and drain any pending expiry. */
    ep_arm_ms((int)tfd, 0);
    n = w25_read((int)tfd, (char *)u8b, 8);
    (void)n;

    /* --- level leg over eventfd: counter-nonzero is the
     * readable state --------------------------------------- */
    efd = w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep efd fd=");
    w25_ln_u32(&ln, efd < 0 ? 0 : (unsigned long)efd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, efd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (efd < 0) {
        w25_mark("veridian-ldd guest: w25ep efd fail\n");
        park();
    }
    efd_ok = 1;

    ev.events = W25_EPOLLIN;
    ev.data = (unsigned long)efd;
    rc = w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_ADD, (int)efd,
                       &ev);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep ead rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep ead fail\n");
        park();
    }
    ead_ok = 1;

    /* write 1 -> the counter goes nonzero -> both the first
     * wait AND a second wait with no read in between report
     * it (level again: still-ready re-report); the drain read
     * returns the counter and resets it. */
    u64v = 1;
    rc = w25_write((int)efd, (const char *)&u64v, 8);
    n = -1;
    w2 = -1;
    evs[0].events = 0;
    evs[0].data = 0;
    if (rc == 8)
        n = w25_epoll_wait((int)epfd, evs, 1, 2000);
    if (n == 1)
        w2 = w25_epoll_wait((int)epfd, evs, 1, 250);
    u64v = 0;
    rb = w25_read((int)efd, (char *)u8b, 8);
    if (rb == 8)
        u64v = *(unsigned long *)u8b;
    evl_ok = rc == 8 && n == 1 && w2 == 1 && u64v == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep evl n1=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " n2=");
    ep_ln_long(&ln, w2);
    w25_ln_str(&ln, " v=");
    w25_ln_u32(&ln, u64v);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)evl_ok);
    w25_ln_flush(&ln);

    /* --- DEL leg: removing the interest stops the reports
     * even while the fd itself stays readable --------------- */
    rc = w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_DEL, (int)efd,
                       (struct w25_epoll_event *)0);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep del fail\n");
        park();
    }
    /* The fd is now readable (counter 1 from evl is drained;
     * write a fresh 5) but unwatched: the wait must stay
     * empty -- a deleted interest still reporting would fire
     * here. One mark carries both the ctl verdict and the
     * silent wait. */
    u64v = 5;
    w2 = w25_write((int)efd, (const char *)&u64v, 8);
    n = w25_epoll_wait((int)epfd, evs, 1, 150);
    del_ok = w2 == 8 && n == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep del rc=1 n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)del_ok);
    w25_ln_flush(&ln);

    /* --- edge leg over a socketpair: EPOLLET reports the
     * transition, never the still-ready state --------------- */
    sv[0] = -1;
    sv[1] = -1;
    rc = w25_socketpair(W25_AF_UNIX,
                        W25_SOCK_STREAM | W25_SOCK_NONBLOCK |
                            W25_SOCK_CLOEXEC,
                        0, sv);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep sp a=");
    w25_ln_u32(&ln, sv[0] < 0 ? 0 : (unsigned long)sv[0]);
    w25_ln_str(&ln, " b=");
    w25_ln_u32(&ln, sv[1] < 0 ? 0 : (unsigned long)sv[1]);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep sp fail\n");
        park();
    }
    sp_ok = 1;

    /* Register sv[0] EPOLLIN|EPOLLET -- the edge-armed end. */
    ev.events = W25_EPOLLIN | W25_EPOLLET;
    ev.data = (unsigned long)sv[0];
    rc = w25_epoll_ctl((int)epfd, W25_EPOLL_CTL_ADD, sv[0],
                       &ev);
    w25_ln_str(&ln, "veridian-ldd guest: w25ep eta rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25ep eta fail\n");
        park();
    }
    eta_ok = 1;

    /* First transition: two bytes land on sv[1] -> sv[0]
     * flips not-ready->ready, the edge fires once. */
    rb = w25_write(sv[1], "ab", 2);
    evs[0].events = 0;
    evs[0].data = 0;
    n = w25_epoll_wait((int)epfd, evs, 4, 3000);
    et1_ok = rb == 2 && n == 1 &&
             (evs[0].events & W25_EPOLLIN) &&
             evs[0].data == (unsigned long)sv[0];
    w25_ln_str(&ln, "veridian-ldd guest: w25ep et1 n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)(evs[0].events &
                                    W25_EPOLLIN));
    w25_ln_str(&ln, " dfd=");
    w25_ln_u32(&ln, (unsigned long)evs[0].data);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)et1_ok);
    w25_ln_flush(&ln);

    /* THE EDGE PROOF: read only ONE byte -- 'b' stays
     * buffered, so the fd is still readable -- but a
     * level-triggered re-report must NOT come: EPOLLET fires
     * on transitions only. The bounded wait returns 0 while
     * real data sits pending. */
    rb = w25_read(sv[0], (char *)sbuf, 1);
    n = w25_epoll_wait((int)epfd, evs, 4, 200);
    et2_ok = rb == 1 && n == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep et2 rb=");
    ep_ln_long(&ln, rb);
    w25_ln_str(&ln, " n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)et2_ok);
    w25_ln_flush(&ln);

    /* A NEW write is a fresh transition: 'c' lands, the edge
     * fires again, and the drain collects the pending 'b' +
     * 'c' (2 bytes) before -EAGAIN. */
    rb = w25_write(sv[1], "c", 1);
    evs[0].events = 0;
    evs[0].data = 0;
    n = w25_epoll_wait((int)epfd, evs, 4, 3000);
    w2 = 0;
    for (;;) {
        long r = w25_read(sv[0], (char *)sbuf, sizeof(sbuf));
        if (r > 0) {
            w2 += r;
            continue;
        }
        break; /* -EAGAIN: the pair is drained. */
    }
    et3_ok = rb == 1 && n == 1 &&
             (evs[0].events & W25_EPOLLIN) && w2 == 2;
    w25_ln_str(&ln, "veridian-ldd guest: w25ep et3 n=");
    ep_ln_long(&ln, n);
    w25_ln_str(&ln, " rb=");
    ep_ln_long(&ln, w2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)et3_ok);
    w25_ln_flush(&ln);

    ok = epc_ok && tfd_ok && add_ok && arm_ok && wt1_ok &&
         lvl_ok && trd_ok && mod_ok && efd_ok && ead_ok &&
         evl_ok && del_ok && sp_ok && eta_ok && et1_ok &&
         et2_ok && et3_ok;
    /* Every `all` field derives from a recorded event: the fd
     * rcs, the wait counts/events/cookies/elapsed, the byte
     * and counter read-outs, and the bounded no-report
     * waits -- a stubbed leg changes a printed field. */
    w25_ln_str(&ln, "veridian-ldd guest: w25ep all epc=");
    w25_ln_u32(&ln, (unsigned long)epc_ok);
    w25_ln_str(&ln, " tfd=");
    w25_ln_u32(&ln, (unsigned long)tfd_ok);
    w25_ln_str(&ln, " add=");
    w25_ln_u32(&ln, (unsigned long)add_ok);
    w25_ln_str(&ln, " arm=");
    w25_ln_u32(&ln, (unsigned long)arm_ok);
    w25_ln_str(&ln, " wt1=");
    w25_ln_u32(&ln, (unsigned long)wt1_ok);
    w25_ln_str(&ln, " lvl=");
    w25_ln_u32(&ln, (unsigned long)lvl_ok);
    w25_ln_str(&ln, " trd=");
    w25_ln_u32(&ln, (unsigned long)trd_ok);
    w25_ln_str(&ln, " mod=");
    w25_ln_u32(&ln, (unsigned long)mod_ok);
    w25_ln_str(&ln, " efd=");
    w25_ln_u32(&ln, (unsigned long)efd_ok);
    w25_ln_str(&ln, " ead=");
    w25_ln_u32(&ln, (unsigned long)ead_ok);
    w25_ln_str(&ln, " evl=");
    w25_ln_u32(&ln, (unsigned long)evl_ok);
    w25_ln_str(&ln, " del=");
    w25_ln_u32(&ln, (unsigned long)del_ok);
    w25_ln_str(&ln, " sp=");
    w25_ln_u32(&ln, (unsigned long)sp_ok);
    w25_ln_str(&ln, " eta=");
    w25_ln_u32(&ln, (unsigned long)eta_ok);
    w25_ln_str(&ln, " et1=");
    w25_ln_u32(&ln, (unsigned long)et1_ok);
    w25_ln_str(&ln, " et2=");
    w25_ln_u32(&ln, (unsigned long)et2_ok);
    w25_ln_str(&ln, " et3=");
    w25_ln_u32(&ln, (unsigned long)et3_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes. A plain-C _start compiled to a prologue
 * shuffle (push/pop + push -> rsp odd-mod-16 at the call), so
 * w25_main's frame ran one slot off the alignment gcc assumed
 * for its 16-byte SSE stack ops -- the w25-fd-notify carrier
 * recorded the verdict as `w15 excd v=0xd rip=0x4014c4 cpl=3`:
 * #GP on the `movaps` struct copy at its poll leg. A naked asm
 * entry sets the call-site parity by hand: rsp%16 == 0 at
 * `call`, so the callee's entry rsp%16 == 8 convention holds
 * and every offset gcc picks for w25_main's frame lands
 * aligned as intended. */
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
