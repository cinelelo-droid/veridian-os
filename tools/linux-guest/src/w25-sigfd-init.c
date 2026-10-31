/* w25-sigfd-init -- the guest-side signalfd end-to-end driver
 * for the w25-signalfd lane. Runs as /init inside the packed
 * cpio (the w25-proc/w25-inotify precedent: a tiny static
 * persona, no busybox), driving the guest kernel's signalfd
 * path end to end for the first time as a dedicated lane:
 *
 *   rt_sigprocmask(SIG_BLOCK, {SIGUSR1|SIGUSR2}) blocks the two
 *   probe signals so every raise below pends instead of
 *   delivering; rt_sigaction installs a never-run SA_SIGINFO
 *   handler on both (pid 1 is SIGNAL_UNKILLABLE -- a SIG_DFL
 *   USRn is dropped at send time, so the handlers are what
 *   keep the signals queueable; the block keeps them pending
 *   for the fd).
 *   signalfd4(-1, {SIGUSR1}, SFD_NONBLOCK|SFD_CLOEXEC) mints
 *   the descriptor; read(2) on the EMPTY queue -> -EAGAIN;
 *   poll(2) on the empty queue -> 0 fds / revents 0.
 *   kill(getpid(), SIGUSR1) queues the signal; poll -> 1 fd
 *   with POLLIN; read -> the 128-byte signalfd_siginfo, decoded
 *   ssi_signo @0 = 10, ssi_errno @4 = 0, ssi_code @8 = SI_USER
 *   0, ssi_pid @12 = our own pid, ssi_uid @16 = 0, bytes
 *   20..127 all zero (kill(2) fills nothing past ssi_uid).
 *   The read DEQUEUES the pending signal -- it can never reach
 *   the installed handler even after the block lifts.
 *   signalfd4(sfd, {SIGUSR2}, 0) on the live fd REPLACES the
 *   descriptor's mask (same fd returned). A second
 *   kill(SIGUSR1) then pends but is invisible to the fd: read
 *   -> -EAGAIN and poll -> 0, because the pending signal is no
 *   longer in the fd's mask (it stays pending the whole time).
 *   kill(SIGUSR2) is inside the new mask: poll -> 1|POLLIN and
 *   read -> the USR2 record (ssi_signo 12, SI_USER, own pid).
 *   rt_sigprocmask(SIG_UNBLOCK, both) lifts the block: the
 *   still-pending second SIGUSR1 delivers to the handler
 *   (dlv 0 -> 1, si_signo 10, si_code SI_USER) -- proving it
 *   was queued-but-masked-out the whole time, and proving the
 *   FIRST SIGUSR1's fd-consumed record is truly gone (a live
 *   one would have made dlv 2).
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25qz`
 * prefix. The persona is single-process end to end -- every
 * mark is serialized by call order, so wire order is the
 * causal order:
 *
 *   init < sbk < ins < sfd < ega < pl0 < kil < pl1 < srd
 *     < msk < ms2 < unb < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-inotify.
 */
#include "w25-sigfd-uart.h"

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

/* Signed decimal for the errno read-outs: the -EAGAIN returns
 * ARE the evidence, so they print verbatim (-11). */
static void sf_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* The delivery ledger: the never-run handler bumps the count and
 * records the delivered si_signo / si_code verbatim. volatile so
 * a signal arriving mid-read is always seen. */
static volatile long w25sf_dlv;
static volatile long w25sf_dlv_no;
static volatile long w25sf_dlv_code;

static void w25sf_on_sig(int sig, void *si, void *uc)
{
    int *w = (int *)si;
    (void)sig;
    (void)uc;
    w25sf_dlv += 1;
    w25sf_dlv_no = w[0];   /* si_signo @0 */
    w25sf_dlv_code = w[2]; /* si_code @8 */
}

/* The SA_RESTORER trampoline: the sigframe return targets this
 * user stub, which issues rt_sigreturn (nr 15) -- no libc
 * supplies one (the w25-signal-delivery precedent). */
__attribute__((naked)) static void w25sf_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall" ::: "memory");
}

/* Bytes 20..127 of a 128-byte signalfd_siginfo all read back
 * zero for a plain kill(2) record (the kernel's signalfd
 * copyinfo memsets the record, then fills only signo/errno/
 * code/pid/uid for SI_USER). */
static int sf_tail_zeroed(const unsigned char *b, unsigned long n)
{
    unsigned long i;
    for (i = 20; i < n; i++) {
        if (b[i] != 0)
            return 0;
    }
    return 1;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char sbuf[128];
    struct w25_pollfd pfd;
    unsigned long act[4];
    unsigned long both, mask, mask2;
    const volatile unsigned int *si32;
    long sfd, rc, n, r1, p0, p1, p2, sno, code, spid, suid, serr;
    long d0, d1, msk_rc;
    int ok_sbk, ok_ins, ok_sfd, ok_ega, ok_pl0, ok_kil, ok_pl1;
    int ok_srd, ok_msk, ok_ms2, ok_unb, ok;
    int zt;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25sf init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- sbk: block USR1+USR2 so every raise below pends ---- */
    both = W25_SIGBIT(W25_SIGUSR1) | W25_SIGBIT(W25_SIGUSR2);
    rc = w25_rt_sigprocmask(W25_SIG_BLOCK, &both,
                          (unsigned long *)0);
    ok_sbk = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf sbk rc=");
    sf_ln_long(&ln, rc);
    w25_ln_flush(&ln);
    if (rc != 0) {
        /* Never continue unblocked: a USR1 default action would
         * end pid 1 on the first raise below. */
        w25_mark("veridian-ldd guest: w25sf sbk fail\n");
        park();
    }

    /* --- ins: the never-run handlers that keep the signals
     *     queueable (pid 1 is SIGNAL_UNKILLABLE -- a SIG_DFL
     *     USRn is dropped at send time and nothing pends) --- */
    act[0] = (unsigned long)w25sf_on_sig;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25sf_restorer;
    act[3] = 0;
    w25sf_dlv = 0;
    w25sf_dlv_no = 0;
    w25sf_dlv_code = 0;
    r1 = w25_rt_sigaction(W25_SIGUSR1, act, (unsigned long *)0);
    p0 = w25_rt_sigaction(W25_SIGUSR2, act, (unsigned long *)0);
    ok_ins = r1 == 0 && p0 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf ins rc=");
    sf_ln_long(&ln, r1);
    w25_ln_str(&ln, " rc2=");
    sf_ln_long(&ln, p0);
    w25_ln_flush(&ln);
    if (!ok_ins) {
        w25_mark("veridian-ldd guest: w25sf ins fail\n");
        park();
    }

    /* --- sfd: mint the descriptor masked on USR1 ------------ */
    mask = W25_SIGBIT(W25_SIGUSR1);
    sfd = w25_signalfd4(-1, &mask,
                        W25_SFD_NONBLOCK | W25_SFD_CLOEXEC);
    ok_sfd = sfd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf sfd fd=");
    sf_ln_long(&ln, sfd);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, sfd >= 0 ? 1 : 0);
    w25_ln_flush(&ln);
    if (sfd < 0) {
        w25_mark("veridian-ldd guest: w25sf sfd fail\n");
        park();
    }

    /* --- ega: read(2) on the EMPTY queue -> -EAGAIN --------- */
    n = w25_read((int)sfd, (char *)sbuf, sizeof(sbuf));
    ok_ega = n == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf ega rc=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ega);
    w25_ln_flush(&ln);

    /* --- pl0: poll on the empty queue -> 0 fds ------------- */
    pfd.fd = (int)sfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p0 = w25_poll(&pfd, 1, 0);
    ok_pl0 = p0 == 0 && pfd.revents == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf pl0 rc=");
    sf_ln_long(&ln, p0);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pfd.revents);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pl0);
    w25_ln_flush(&ln);

    /* --- kil: queue USR1 to ourselves ----------------------- */
    rc = w25_kill(w25_getpid(), W25_SIGUSR1);
    ok_kil = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf kil rc=");
    sf_ln_long(&ln, rc);
    w25_ln_flush(&ln);
    if (rc != 0) {
        w25_mark("veridian-ldd guest: w25sf kil fail\n");
        park();
    }

    /* --- pl1: the queued signal polls POLLIN ---------------- */
    pfd.fd = (int)sfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p1 = w25_poll(&pfd, 1, 2000);
    ok_pl1 = p1 == 1 && (pfd.revents & W25_POLLIN) != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf pl1 rc=");
    sf_ln_long(&ln, p1);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pfd.revents);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pl1);
    w25_ln_flush(&ln);

    /* --- srd: the 128-byte signalfd_siginfo, deep-decoded ---
     * ssi_signo @0 = 10, ssi_errno @4 = 0, ssi_code @8 =
     * SI_USER 0 (kill origin), ssi_pid @12 = our own pid,
     * ssi_uid @16 = 0, bytes 20..127 all zero. The read
     * DEQUEUES the pending record -- the blocked handler can
     * never see it now. */
    sno = code = spid = suid = serr = 0;
    zt = 0;
    n = w25_read((int)sfd, (char *)sbuf, sizeof(sbuf));
    si32 = (const volatile unsigned int *)sbuf;
    if (n == 128) {
        sno = si32[0];
        serr = si32[1];
        code = si32[2];
        spid = si32[3];
        suid = si32[4];
        zt = sf_tail_zeroed(sbuf, sizeof(sbuf));
    }
    ok_srd = n == 128 && sno == W25_SIGUSR1 && serr == 0 &&
             code == 0 && spid == (unsigned int)w25_getpid() &&
             suid == 0 && zt == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf srd n=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)sno);
    w25_ln_str(&ln, " cd=");
    w25_ln_u32(&ln, (unsigned long)code);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)spid);
    w25_ln_str(&ln, " uid=");
    w25_ln_u32(&ln, (unsigned long)suid);
    w25_ln_str(&ln, " err=");
    w25_ln_u32(&ln, (unsigned long)serr);
    w25_ln_str(&ln, " zt=");
    w25_ln_u32(&ln, (unsigned long)zt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_srd);
    w25_ln_flush(&ln);

    /* --- msk: signalfd4 on the LIVE fd replaces its mask ----
     * The descriptor's mask becomes {USR2}; a fresh kill(USR1)
     * still pends (blocked) but is now out-of-mask for this fd:
     * read -> -EAGAIN and poll -> 0. The pending USR1 is NOT
     * consumed -- it stays queued for `unb` to prove. */
    mask2 = W25_SIGBIT(W25_SIGUSR2);
    msk_rc = w25_signalfd4((int)sfd, &mask2, 0);
    r1 = w25_kill(w25_getpid(), W25_SIGUSR1);
    n = w25_read((int)sfd, (char *)sbuf, sizeof(sbuf));
    pfd.fd = (int)sfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p1 = w25_poll(&pfd, 1, 0);
    ok_msk = msk_rc == sfd && r1 == 0 && n == -W25_EAGAIN &&
             p1 == 0 && pfd.revents == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf msk rc=");
    sf_ln_long(&ln, msk_rc);
    w25_ln_str(&ln, " r1=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " p1=");
    sf_ln_long(&ln, p1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_msk);
    w25_ln_flush(&ln);

    /* --- ms2: the new mask is live: USR2 polls + reads ------ */
    r1 = w25_kill(w25_getpid(), W25_SIGUSR2);
    pfd.fd = (int)sfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p2 = w25_poll(&pfd, 1, 2000);
    sno = code = spid = 0;
    n = w25_read((int)sfd, (char *)sbuf, sizeof(sbuf));
    si32 = (const volatile unsigned int *)sbuf;
    if (n == 128) {
        sno = si32[0];
        code = si32[2];
        spid = si32[3];
    }
    ok_ms2 = r1 == 0 && p2 == 1 && (pfd.revents & W25_POLLIN) != 0 &&
             n == 128 && sno == W25_SIGUSR2 && code == 0 &&
             spid == (unsigned int)w25_getpid();
    w25_ln_str(&ln, "veridian-ldd guest: w25sf ms2 p2=");
    sf_ln_long(&ln, p2);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)sno);
    w25_ln_str(&ln, " cd=");
    w25_ln_u32(&ln, (unsigned long)code);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)spid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ms2);
    w25_ln_flush(&ln);

    /* --- unb: lift the block; the masked-out USR1 delivers ---
     * d0 reads the ledger with the block still on (0 -- every
     * raise so far is either fd-consumed or still pending);
     * SIG_UNBLOCK then delivers the pending second USR1 to the
     * handler (d1=1). Had the fd's first read not dequeued
     * USR1 #1, the ledger would show 2 here. */
    d0 = w25sf_dlv;
    rc = w25_rt_sigprocmask(W25_SIG_UNBLOCK, &both,
                          (unsigned long *)0);
    w25_nanosleep(0, 1000000);
    d1 = w25sf_dlv;
    ok_unb = rc == 0 && d0 == 0 && d1 == 1 &&
             w25sf_dlv_no == W25_SIGUSR1 && w25sf_dlv_code == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sf unb d0=");
    sf_ln_long(&ln, d0);
    w25_ln_str(&ln, " d1=");
    sf_ln_long(&ln, d1);
    w25_ln_str(&ln, " sg=");
    sf_ln_long(&ln, w25sf_dlv_no);
    w25_ln_str(&ln, " cd=");
    sf_ln_long(&ln, w25sf_dlv_code);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_unb);
    w25_ln_flush(&ln);

    ok = ok_sbk && ok_ins && ok_sfd && ok_ega && ok_pl0 &&
         ok_kil && ok_pl1 && ok_srd && ok_msk && ok_ms2 && ok_unb;
    /* Every `all` field derives from a recorded event: the
     * block/install/create rcs, both empty-queue reads, both
     * poll verdicts, the deep-decoded siginfo fields, the mask
     * replacement's out-of-mask -EAGAIN + poll-0, the new-mask
     * USR2 record, and the delivered ledger. */
    w25_ln_str(&ln, "veridian-ldd guest: w25sf all sbk=");
    w25_ln_u32(&ln, (unsigned long)ok_sbk);
    w25_ln_str(&ln, " ins=");
    w25_ln_u32(&ln, (unsigned long)ok_ins);
    w25_ln_str(&ln, " sfd=");
    w25_ln_u32(&ln, (unsigned long)ok_sfd);
    w25_ln_str(&ln, " ega=");
    w25_ln_u32(&ln, (unsigned long)ok_ega);
    w25_ln_str(&ln, " pl0=");
    w25_ln_u32(&ln, (unsigned long)ok_pl0);
    w25_ln_str(&ln, " kil=");
    w25_ln_u32(&ln, (unsigned long)ok_kil);
    w25_ln_str(&ln, " pl1=");
    w25_ln_u32(&ln, (unsigned long)ok_pl1);
    w25_ln_str(&ln, " srd=");
    w25_ln_u32(&ln, (unsigned long)ok_srd);
    w25_ln_str(&ln, " msk=");
    w25_ln_u32(&ln, (unsigned long)ok_msk);
    w25_ln_str(&ln, " ms2=");
    w25_ln_u32(&ln, (unsigned long)ok_ms2);
    w25_ln_str(&ln, " unb=");
    w25_ln_u32(&ln, (unsigned long)ok_unb);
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
