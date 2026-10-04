/* w25-fd-init -- the guest-side fd-notification driver for the
 * w25-fd-notify lane. Runs as /init inside the packed cpio (the
 * w25-sig/w25-mm precedent: a tiny static persona, no busybox),
 * driving the guest kernel's file-descriptor notification
 * machinery end to end for the first time as a dedicated path:
 *
 *   timerfd_create(CLOCK_MONOTONIC, NONBLOCK)
 *     -> timerfd_settime one-shot 30ms
 *     -> poll(&tfd, 5000): POLLIN only lands when the guest
 *        kernel's timer wheel posts the expiry -- a real wait
 *        measured on CLOCK_MONOTONIC, driven by the guest's
 *        own timer interrupt cadence (the VMM's LAPIC/PIT
 *        models; nothing canned)
 *     -> read -> u64 expiry count >= 1
 *     -> periodic re-arm 20ms + nanosleep 55ms -> read ->
 *        accumulated expirations >= 2 (the tick fired again)
 *   eventfd2(NONBLOCK): write 5 + write 7 -> one read drains
 *     the whole counter (v=12, accumulate semantics) -> second
 *     read -EAGAIN (counter reset to 0)
 *   eventfd2(SEMAPHORE|NONBLOCK): write 3 -> three reads of 1
 *     each (counting-semaphore decrement) -> fourth read
 *     -EAGAIN (the semaphore is drained)
 *   rt_sigprocmask(SIG_BLOCK, {SIGUSR1}) -> rt_sigaction install
 *     of a real never-run SA_SIGINFO handler (pid 1 is
 *     SIGNAL_UNKILLABLE -- the guest kernel drops SIG_DFL
 *     signals to init outright, so the handler install is what
 *     keeps the signal queueable; blocked, it can only pend)
 *     -> signalfd4(-1, {SIGUSR1}, NONBLOCK) -> kill(getpid,
 *        SIGUSR1) -> read -> the 128-byte signalfd_siginfo
 *        record (ssi_signo=10, ssi_code=SI_USER=0,
 *        ssi_pid=getpid) -> second read -EAGAIN (the fd-side
 *        dequeue consumed the record; the handler can never
 *        run). `dlv` is the handler's own emit -- counted and
 *        expected to stay zero.
 *   then the `w25fd all` aggregate and park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25mz`
 * prefix. Every `all` stage field is derived from a recorded
 * event -- poll rc/revents/elapsed, the read byte counts, the
 * counter values, the siginfo fields, the handler's own
 * delivery latch -- so a stubbed leg (a swallowed expiry, a
 * full-counter read on a semaphore fd, a delivered handler)
 * changes a printed field.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sig/w25-mm.
 */
#include "w25-fd-uart.h"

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
static void fd_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Monotonic milliseconds between two CLOCK_MONOTONIC samples. */
static unsigned long fd_delta_ms(const struct w25_timespec *a,
                                 const struct w25_timespec *b)
{
    long sec = b->tv_sec - a->tv_sec;
    long nsec = b->tv_nsec - a->tv_nsec;
    return (unsigned long)(sec * 1000 + nsec / 1000000);
}

/* The SA_SIGINFO handler the signalfd leg installs but never
 * runs: pid 1 is SIGNAL_UNKILLABLE so a SIG_DFL SIGUSR1 would be
 * dropped at send time -- a real installed handler keeps the
 * signal queueable, and the block keeps it pending for the fd.
 * If delivery ever reached this frame the latch flips and `dlv`
 * emits; the census counts it and the `all` verdict fails. It
 * returns through rt_sigreturn like any normal handler. */
static volatile unsigned long w25fd_dlv_hit;

static void w25fd_handler(int sig, void *info, void *uctx)
{
    struct w25_ln hl;
    (void)info;
    (void)uctx;

    w25fd_dlv_hit += 1;
    hl.n = 0;
    w25_ln_str(&hl, "veridian-ldd guest: w25fd dlv sig=");
    w25_ln_u32(&hl, (unsigned long)(sig < 0 ? 0 : sig));
    w25_ln_flush(&hl);
}

/* The SA_RESTORER trampoline: this lane's handler returns
 * normally (no siglongjmp), so the kernel's sigframe return does
 * land here -- it must issue rt_sigreturn. */
static void w25fd_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_itimerspec its;
    struct w25_timespec ts0, ts1;
    struct w25_pollfd pfd;
    unsigned long act[4];
    unsigned long mask, ela, exp, u64v;
    unsigned char u8b[8];
    unsigned char sbuf[256];
    const volatile unsigned int *si32;
    long rc, n, tfd, efd, mfd, sfd, dr, v1, v2, v3;
    int tcr_ok, tst_ok, pol_ok, twt_ok, tpr_ok, efd_ok;
    int acc_ok, sem_ok, sct_ok, sbk_ok, ins_ok, sfd_ok;
    int kil_ok, srd_ok, sdr_ok, ok;
    unsigned int sno, code, spid;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25fd init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- timerfd leg: expiry delivered by fd notification ----
     * timerfd_create on CLOCK_MONOTONIC, NONBLOCK so a read
     * never parks mid-leg; poll(2) is the notification wait. */
    tfd = w25_timerfd_create(W25_CLOCK_MONOTONIC,
                             W25_TFD_NONBLOCK | W25_TFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd tcr fd=");
    w25_ln_u32(&ln, tfd < 0 ? 0 : (unsigned long)tfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, tfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (tfd < 0) {
        w25_mark("veridian-ldd guest: w25fd tcr fail\n");
        park();
    }
    tcr_ok = 1;

    /* Arm a one-shot relative expiry 30ms out. */
    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 0;
    its.it_value.tv_sec = 0;
    its.it_value.tv_nsec = 30000000;
    rc = w25_timerfd_settime((int)tfd, 0, &its,
                           (struct w25_itimerspec *)0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd tst rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25fd tst fail\n");
        park();
    }
    tst_ok = 1;

    /* The notification wait: poll only posts POLLIN when the
     * guest kernel's timer wheel fires the expiry -- a real
     * guest-time wait on the tick, measured on CLOCK_MONOTONIC
     * around the call. The 30ms arm above expires inside the
     * emit gap between the marks (this carrier's exit-heavy
     * trace dilates userspace wall-clock ~40x against the
     * timer wheel's CLOCK_MONOTONIC cadence -- the run record
     * showed poll finding POLLIN already posted with ela=0),
     * so the leg re-arms a fresh 500ms one-shot adjacent to
     * the call: expiry then lands strictly inside the wait
     * window no matter the dilation. */
    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 0;
    its.it_value.tv_sec = 0;
    its.it_value.tv_nsec = 500000000;
    w25_timerfd_settime((int)tfd, 0, &its,
                        (struct w25_itimerspec *)0);
    ts0.tv_sec = 0;
    ts0.tv_nsec = 0;
    ts1 = ts0;
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts0);
    pfd.fd = (int)tfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    rc = w25_poll(&pfd, 1, 5000);
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &ts1);
    ela = fd_delta_ms(&ts0, &ts1);
    pol_ok = rc == 1 && (pfd.revents & W25_POLLIN) && ela >= 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25fd pol rc=");
    fd_ln_long(&ln, rc);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)(pfd.revents & W25_POLLIN));
    w25_ln_str(&ln, " ela=");
    w25_ln_u32(&ln, ela);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)pol_ok);
    w25_ln_flush(&ln);

    /* Read the expiry count off the fd: 8 bytes, >= 1. */
    n = w25_read((int)tfd, (char *)u8b, 8);
    exp = n == 8 ? *(unsigned long *)u8b : 0;
    twt_ok = n == 8 && exp >= 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25fd twt n=");
    fd_ln_long(&ln, n);
    w25_ln_str(&ln, " exp=");
    w25_ln_u32(&ln, exp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)twt_ok);
    w25_ln_flush(&ln);

    /* Re-arm periodic (20ms interval), sleep ~55ms of guest
     * time (the nanosleep itself rides the same tick), read the
     * accumulated count: >= 2 proves the timer wheel kept
     * firing, not one lucky edge. */
    exp = 0;
    n = -1;
    its.it_interval.tv_sec = 0;
    its.it_interval.tv_nsec = 20000000;
    its.it_value.tv_sec = 0;
    its.it_value.tv_nsec = 20000000;
    rc = w25_timerfd_settime((int)tfd, 0, &its,
                           (struct w25_itimerspec *)0);
    if (rc == 0) {
        w25_nanosleep(0, 55000000);
        n = w25_read((int)tfd, (char *)u8b, 8);
        exp = n == 8 ? *(unsigned long *)u8b : 0;
    }
    tpr_ok = rc == 0 && n == 8 && exp >= 2;
    w25_ln_str(&ln, "veridian-ldd guest: w25fd tpr exp=");
    w25_ln_u32(&ln, exp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)tpr_ok);
    w25_ln_flush(&ln);

    /* --- eventfd leg: accumulate vs counting semaphore ------ */
    efd = w25_eventfd2(0, W25_EFD_NONBLOCK | W25_EFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd efd fd=");
    w25_ln_u32(&ln, efd < 0 ? 0 : (unsigned long)efd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, efd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (efd < 0) {
        w25_mark("veridian-ldd guest: w25fd efd fail\n");
        park();
    }
    efd_ok = 1;

    /* Accumulate: two 8-byte writes add 5+7 into the counter;
     * one read returns the whole 12 and resets it; a second
     * read on the emptied NONBLOCK counter is -EAGAIN. */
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
    w25_ln_str(&ln, "veridian-ldd guest: w25fd acc v=");
    w25_ln_u32(&ln, u64v);
    w25_ln_str(&ln, " dr=");
    fd_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)acc_ok);
    w25_ln_flush(&ln);

    /* The counting semaphore: EFD_SEMAPHORE makes each read
     * return 1 and decrement the counter, never the whole. */
    mfd = w25_eventfd2(0, W25_EFD_SEMAPHORE | W25_EFD_NONBLOCK |
                          W25_EFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd sem fd=");
    w25_ln_u32(&ln, mfd < 0 ? 0 : (unsigned long)mfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, mfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (mfd < 0) {
        w25_mark("veridian-ldd guest: w25fd sem fail\n");
        park();
    }
    sem_ok = 1;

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
    w25_ln_str(&ln, "veridian-ldd guest: w25fd sct r1=");
    fd_ln_long(&ln, v1);
    w25_ln_str(&ln, " r2=");
    fd_ln_long(&ln, v2);
    w25_ln_str(&ln, " r3=");
    fd_ln_long(&ln, v3);
    w25_ln_str(&ln, " dr=");
    fd_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sct_ok);
    w25_ln_flush(&ln);

    /* --- signalfd leg: SIGUSR1 delivered via fd ------------- */
    mask = W25_SIGBIT(W25_SIGUSR1);
    rc = w25_rt_sigprocmask(W25_SIG_BLOCK, &mask,
                          (unsigned long *)0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd sbk rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        /* Never continue unblocked: SIGUSR1's default action
         * would end pid 1 on the raise below. */
        w25_mark("veridian-ldd guest: w25fd sbk fail\n");
        park();
    }
    sbk_ok = 1;

    /* Install the never-run handler: pid 1 is SIGNAL_UNKILLABLE,
     * so a SIG_DFL SIGUSR1 is dropped at send time and nothing
     * would ever pend. A real installed handler keeps the
     * signal queueable; the block keeps it pending for the fd,
     * and the fd-side dequeue removes it before any unmask
     * could deliver it -- the handler's `dlv` stays 0. */
    act[0] = (unsigned long)w25fd_handler;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25fd_restorer;
    act[3] = 0;
    rc = w25_rt_sigaction(W25_SIGUSR1, act, (unsigned long *)0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd ins rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25fd ins fail\n");
        park();
    }
    ins_ok = 1;

    sfd = w25_signalfd4(-1, &mask,
                        W25_SFD_NONBLOCK | W25_SFD_CLOEXEC);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd sfd fd=");
    w25_ln_u32(&ln, sfd < 0 ? 0 : (unsigned long)sfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, sfd < 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (sfd < 0) {
        w25_mark("veridian-ldd guest: w25fd sfd fail\n");
        park();
    }
    sfd_ok = 1;

    rc = w25_kill(w25_getpid(), W25_SIGUSR1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fd kil rc=");
    w25_ln_u32(&ln, rc == 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25fd kil fail\n");
        park();
    }
    kil_ok = 1;

    /* The siginfo arrives on the FD, not a handler frame: one
     * 128-byte signalfd_siginfo record, ssi_signo @0 = 10,
     * ssi_code @8 = SI_USER 0 (kill origin), ssi_pid @12 = the
     * sender (our own getpid). */
    sno = code = spid = 0;
    n = w25_read((int)sfd, (char *)sbuf, sizeof(sbuf));
    si32 = (const volatile unsigned int *)sbuf;
    if (n == 128) {
        sno = si32[0];
        code = si32[2];
        spid = si32[3];
    }
    srd_ok = n == 128 && sno == W25_SIGUSR1 && code == 0 &&
             spid == (unsigned int)w25_getpid();
    w25_ln_str(&ln, "veridian-ldd guest: w25fd srd n=");
    fd_ln_long(&ln, n);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)sno);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)spid);
    w25_ln_str(&ln, " code=");
    w25_ln_u32(&ln, (unsigned long)code);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)srd_ok);
    w25_ln_flush(&ln);

    /* The queue is drained: a second read returns -EAGAIN --
     * the fd-side dequeue consumed the record, so no later
     * unmask could ever deliver it to the handler either. */
    dr = w25_read((int)sfd, (char *)sbuf, sizeof(sbuf));
    sdr_ok = dr == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25fd sdr rc=");
    fd_ln_long(&ln, dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sdr_ok);
    w25_ln_flush(&ln);

    ok = tcr_ok && tst_ok && pol_ok && twt_ok && tpr_ok &&
         efd_ok && acc_ok && sem_ok && sct_ok && sbk_ok &&
         ins_ok && sfd_ok && kil_ok && srd_ok && sdr_ok &&
         w25fd_dlv_hit == 0;
    /* Every `all` field derives from a recorded event: the fd
     * rcs, the poll verdict, the byte/expiry/counter read-outs,
     * the siginfo decode, the drain rcs, and the handler's own
     * delivery latch (0 -- the fd carried the signal). */
    w25_ln_str(&ln, "veridian-ldd guest: w25fd all tcr=");
    w25_ln_u32(&ln, (unsigned long)tcr_ok);
    w25_ln_str(&ln, " tst=");
    w25_ln_u32(&ln, (unsigned long)tst_ok);
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, (unsigned long)pol_ok);
    w25_ln_str(&ln, " twt=");
    w25_ln_u32(&ln, (unsigned long)twt_ok);
    w25_ln_str(&ln, " tpr=");
    w25_ln_u32(&ln, (unsigned long)tpr_ok);
    w25_ln_str(&ln, " efd=");
    w25_ln_u32(&ln, (unsigned long)efd_ok);
    w25_ln_str(&ln, " acc=");
    w25_ln_u32(&ln, (unsigned long)acc_ok);
    w25_ln_str(&ln, " sem=");
    w25_ln_u32(&ln, (unsigned long)sem_ok);
    w25_ln_str(&ln, " sct=");
    w25_ln_u32(&ln, (unsigned long)sct_ok);
    w25_ln_str(&ln, " sbk=");
    w25_ln_u32(&ln, (unsigned long)sbk_ok);
    w25_ln_str(&ln, " ins=");
    w25_ln_u32(&ln, (unsigned long)ins_ok);
    w25_ln_str(&ln, " sfd=");
    w25_ln_u32(&ln, (unsigned long)sfd_ok);
    w25_ln_str(&ln, " kil=");
    w25_ln_u32(&ln, (unsigned long)kil_ok);
    w25_ln_str(&ln, " srd=");
    w25_ln_u32(&ln, (unsigned long)srd_ok);
    w25_ln_str(&ln, " sdr=");
    w25_ln_u32(&ln, (unsigned long)sdr_ok);
    w25_ln_str(&ln, " dlv=");
    w25_ln_u32(&ln, w25fd_dlv_hit);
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
 * for its 16-byte SSE stack ops -- the carrier log records the
 * verdict as `w15 excd v=0xd rip=0x4014c4 cpl=3`: #GP on the
 * `movaps` struct copy at the poll leg, kernel parked in
 * delay_tsc behind it. A naked asm entry sets the call-site
 * parity by hand: rsp%16 == 0 at `call`, so the callee's entry
 * rsp%16 == 8 convention holds and every offset gcc picks for
 * w25_main's frame lands aligned as intended. */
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
