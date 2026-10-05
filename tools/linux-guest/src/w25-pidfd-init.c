/* w25-pidfd-init -- the guest-side pidfd end-to-end driver for
 * the w25-pidfd lane. Runs as /init inside the packed cpio (the
 * w25-proc/w25-sigfd precedent: a tiny static persona, no
 * busybox), driving the guest kernel's pidfd path end to end
 * for the first time as a dedicated lane. Process lifecycle
 * itself is already proven (w25-process-lifecycle + fork-exec);
 * the pidfd variant never ran.
 *
 *   pipe() + fork() mints child-1, which SLEEPS blocked on a
 *   go-byte read -- the deterministic form of "a child that
 *   sleeps": the guest's CLOCK_MONOTONIC races ~6000x wall under
 *   this carrier (the w25-posix-timer measurement), so a
 *   nanosleep-based nap cannot order "poll before exit" vs
 *   "poll after exit"; a blocking read can. The parent
 *   pidfd_open(kid1, 0) mints the descriptor; poll(pfd, POLLIN,
 *   0) while the child is provably alive (still blocked) reads
 *   0 fds / revents 0. The parent's go byte wakes the child
 *   into exit_group(42); a bounded poll retry then reads 1 |
 *   POLLIN -- the real pidfd poll semantic (the bound task's
 *   exit reports POLLIN while the zombie still waits on the
 *   reap). wait4 then reaps the normal-exit status verbatim.
 *   A second forked child pause()s forever; pidfd_open +
 *   pidfd_send_signal(pfd, SIGKILL, NULL, 0) kills it and
 *   wait4 reaps WIFSIGNALED/SIGKILL verbatim. Refusal bounds:
 *   pidfd_send_signal on the reaped child-1's pidfd -> -ESRCH
 *   (the descriptor pins the pid object but its task is gone),
 *   pidfd_open on the reaped pid -> -ESRCH, and
 *   pidfd_send_signal on a bogus fd AND on a live non-pidfd fd
 *   (dev/null) -> -EBADF. `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25qz`
 * prefix. The persona emits parent-side ONLY -- both children
 * never touch COM1 (the sleeping child reads; the killed child
 * pauses), so wire order is the causal order and no child mark
 * can interleave a parent's emit:
 *
 *   ini < frk < pfd < pl0 < go < pl1 < xit < fk2 < pf2 < sig
 *     < kld < sigd < ded < bad < all
 *
 * A counted `w25pf <stage>` line emits only after the stage's
 * own rc check; structural aborts print `w25pf fail <stage>`
 * (the fail token sits BEFORE the stage tag, so a fail mark can
 * never alias a stage needle -- and the census arms exclude it
 * anyway). If the kernel build refuses the pidfd door
 * (-ENOSYS/-EPERM), the persona prints the refusal verbatim as
 * `w25pf bnd rc=<neg>` and parks -- the honest bound, never a
 * fabricated pass.
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sigfd.
 */
#include "w25-pidfd-uart.h"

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

/* Signed decimal for the errno read-outs: the -ESRCH / -EBADF
 * returns ARE the evidence, so they print verbatim (-3 / -9). */
static void pf_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* A pidfd-door refusal is the honest bound: print the verbatim
 * rc under the `bnd` mark and park -- the lane records the
 * refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25pf bnd rc=");
    pf_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

static int w25pf_refused(long rc)
{
    return rc == -W25_ENOSYS || rc == -W25_EPERM;
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_pollfd pfd;
    int go[2];
    int st, st2;
    long kid, kid2, rc, pfd1, pfd2, nfd;
    long p0, p1, w, w2, g, tr;
    long r_bad, r_nfd, r_ded, r_sigd;
    int ok_frk, ok_pfd, ok_pl0, ok_go, ok_pl1, ok_xit;
    int ok_fk2, ok_pf2, ok_sig, ok_kld, ok_sigd, ok_ded, ok_bad;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25pf ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- frk: the go-gated sleeping child -------------------------
     * pipe() pairs the release door; the child blocks in read()
     * until the parent's `go` byte lands, then exit_group(42).
     * Sleeping-on-read is the deterministic nap: the racing
     * guest clock cannot reorder "poll before exit" vs
     * "poll after exit" against a blocking read. The child
     * NEVER emits -- the wire stays single-writer. */
    if (w25_pipe(go) < 0) {
        w25_mark("veridian-ldd guest: w25pf fail pip\n");
        park();
    }
    kid = w25_fork();
    if (kid < 0) {
        w25_mark("veridian-ldd guest: w25pf fail frk\n");
        park();
    }
    if (kid == 0) {
        char ch = 0;
        w25_close(go[1]);
        (void)w25_read(go[0], &ch, 1);
        w25_exit_group(42);
    }
    ok_frk = kid > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf frk kid=");
    w25_ln_u32(&ln, (unsigned long)kid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_frk);
    w25_ln_flush(&ln);
    if (!ok_frk)
        park(); /* no child -> no pidfd leg possible. */

    /* --- pfd: mint the pidfd on the live child --------------------
     * pidfd_open(kid, 0): flags must be 0; a live child gives a
     * real anon-inode descriptor. A kernel refusing the door
     * (-ENOSYS/-EPERM) is the lane's honest bound -- record the
     * verbatim rc and stop. */
    pfd1 = w25_pidfd_open(kid, 0);
    ok_pfd = pfd1 >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf pfd fd=");
    pf_ln_long(&ln, pfd1);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, ok_pfd ? 1 : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pfd);
    w25_ln_flush(&ln);
    if (w25pf_refused(pfd1))
        bound_and_park(&ln, pfd1);
    if (!ok_pfd)
        park();

    /* --- pl0: poll the pidfd while the child is provably alive ---
     * the child is still blocked on the go read, so exit-state
     * POLLIN cannot be reported: 0 fds / revents 0 is the live
     * answer. */
    pfd.fd = (int)pfd1;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p0 = w25_poll(&pfd, 1, 0);
    ok_pl0 = p0 == 0 && pfd.revents == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf pl0 rc=");
    pf_ln_long(&ln, p0);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pfd.revents);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pl0);
    w25_ln_flush(&ln);

    /* --- go: release the child ------------------------------------ */
    g = w25_write(go[1], "g", 1);
    ok_go = g == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf go rc=");
    pf_ln_long(&ln, g);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_go);
    w25_ln_flush(&ln);
    if (!ok_go) {
        w25_mark("veridian-ldd guest: w25pf fail go\n");
        park();
    }

    /* --- pl1: the exit-notification leg ----------------------------
     * Poll until the bound task's exit flips the fd readable;
     * each try is a 10 ms bounded wait so guest-clock racing can
     * only shorten a try, never fabricate a miss into a pass.
     * tr= counts tries; the POLLIN report lands while the child
     * is still a ZOMBIE (unreaped) -- that is the pidfd poll
     * semantic: exit observable ahead of the reap. */
    pfd.fd = (int)pfd1;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p1 = 0;
    tr = 0;
    while (tr < 200) {
        tr += 1;
        rc = w25_poll(&pfd, 1, 10);
        if (rc != 0) {
            p1 = rc;
            break;
        }
    }
    ok_pl1 = p1 == 1 && (pfd.revents & W25_POLLIN) != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf pl1 rc=");
    pf_ln_long(&ln, p1);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pfd.revents);
    w25_ln_str(&ln, " tr=");
    pf_ln_long(&ln, tr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pl1);
    w25_ln_flush(&ln);

    /* --- xit: reap the normal exit --------------------------------
     * wait4(kid) returns the child verbatim: WIFEXITED (low 7
     * bits zero) and WEXITSTATUS 42 -> status 0x00002a00. */
    st = 0;
    w = w25_wait4(kid, &st, 0);
    ok_xit = w == kid && (st & 0x7f) == 0 &&
             ((st >> 8) & 0xff) == 42;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf xit pid=");
    pf_ln_long(&ln, w);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st & 0x7f) == 0) ? (unsigned long)((st >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_xit);
    w25_ln_flush(&ln);

    /* --- fk2 + pf2: the second live child --------------------------
     * This one pause()s forever -- the pidfd_send_signal target.
     * Again the child never emits. */
    kid2 = w25_fork();
    if (kid2 < 0) {
        w25_mark("veridian-ldd guest: w25pf fail fk2\n");
        park();
    }
    if (kid2 == 0) {
        for (;;)
            w25_pause();
    }
    ok_fk2 = kid2 > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf fk2 kid=");
    w25_ln_u32(&ln, (unsigned long)kid2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_fk2);
    w25_ln_flush(&ln);
    if (!ok_fk2)
        park();

    pfd2 = w25_pidfd_open(kid2, 0);
    ok_pf2 = pfd2 >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf pf2 fd=");
    pf_ln_long(&ln, pfd2);
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, ok_pf2 ? 1 : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pf2);
    w25_ln_flush(&ln);
    if (w25pf_refused(pfd2))
        bound_and_park(&ln, pfd2);
    if (!ok_pf2)
        park();

    /* --- sig: the signal-through-descriptor leg --------------------
     * pidfd_send_signal(pfd2, SIGKILL, NULL, 0): info NULL lets
     * the kernel compose the SI_USER record; flags must be 0.
     * The descriptor pins the target -- no pid-reuse window. */
    rc = w25_pidfd_send_signal((int)pfd2, W25_SIGKILL, 0, 0);
    ok_sig = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf sig rc=");
    pf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_sig);
    w25_ln_flush(&ln);
    if (w25pf_refused(rc))
        bound_and_park(&ln, rc);

    /* --- kld: reap the killed status verbatim ----------------------
     * wait4(kid2) blocks until the SIGKILL completes the exit;
     * WIFSIGNALED + WTERMSIG 9 -> status 0x00000009. */
    st2 = 0;
    w2 = w25_wait4(kid2, &st2, 0);
    {
        int signaled = (st2 & 0x7f) != 0 && (st2 & 0x7f) != 0x7f;
        ok_kld = w2 == kid2 && signaled && (st2 & 0x7f) == W25_SIGKILL;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pf kld pid=");
    pf_ln_long(&ln, w2);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st2);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)(st2 & 0x7f));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_kld);
    w25_ln_flush(&ln);

    /* --- sigd: signal a DEAD-bound pidfd ----------------------------
     * child-1 is reaped: its pidfd still pins the pid object but
     * the task lookup fails -> -ESRCH verbatim. */
    r_sigd = w25_pidfd_send_signal((int)pfd1, W25_SIGKILL, 0, 0);
    ok_sigd = r_sigd == -W25_ESRCH;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf sigd rc=");
    pf_ln_long(&ln, r_sigd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_sigd);
    w25_ln_flush(&ln);

    /* --- ded: open a dead/absent pid -------------------------------
     * child-1's pid was reaped -> find_get_pid fails -> -ESRCH
     * verbatim. */
    r_ded = w25_pidfd_open(kid, 0);
    ok_ded = r_ded == -W25_ESRCH;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf ded rc=");
    pf_ln_long(&ln, r_ded);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ded);
    w25_ln_flush(&ln);

    /* --- bad: the bad-fd bound -------------------------------------
     * pidfd_send_signal(-1) -> -EBADF (fdget fails); a live
     * non-pidfd fd (dev/null) -> -EBADF (not a pidfd file). Both
     * print verbatim. */
    nfd = w25_open("/dev/null", O_RDONLY, 0);
    r_bad = w25_pidfd_send_signal(-1, W25_SIGKILL, 0, 0);
    r_nfd = w25_pidfd_send_signal((int)nfd, W25_SIGKILL, 0, 0);
    ok_bad = r_bad == -W25_EBADF && r_nfd == -W25_EBADF;
    w25_ln_str(&ln, "veridian-ldd guest: w25pf bad r1=");
    pf_ln_long(&ln, r_bad);
    w25_ln_str(&ln, " r2=");
    pf_ln_long(&ln, r_nfd);
    w25_ln_str(&ln, " nfd=");
    pf_ln_long(&ln, nfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
    w25_ln_flush(&ln);

    ok = ok_frk && ok_pfd && ok_pl0 && ok_go && ok_pl1 && ok_xit &&
         ok_fk2 && ok_pf2 && ok_sig && ok_kld && ok_sigd && ok_ded &&
         ok_bad;
    /* Every `all` field derives from a recorded event: the
     * fork/pidfd rcs, both poll verdicts on the zombie window,
     * the go write, both wait4 reaps (normal-exit + killed
     * status), and the three verbatim refusal rcs. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pf all frk=");
    w25_ln_u32(&ln, (unsigned long)ok_frk);
    w25_ln_str(&ln, " pfd=");
    w25_ln_u32(&ln, (unsigned long)ok_pfd);
    w25_ln_str(&ln, " pl0=");
    w25_ln_u32(&ln, (unsigned long)ok_pl0);
    w25_ln_str(&ln, " go=");
    w25_ln_u32(&ln, (unsigned long)ok_go);
    w25_ln_str(&ln, " pl1=");
    w25_ln_u32(&ln, (unsigned long)ok_pl1);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)ok_xit);
    w25_ln_str(&ln, " fk2=");
    w25_ln_u32(&ln, (unsigned long)ok_fk2);
    w25_ln_str(&ln, " pf2=");
    w25_ln_u32(&ln, (unsigned long)ok_pf2);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)ok_sig);
    w25_ln_str(&ln, " kld=");
    w25_ln_u32(&ln, (unsigned long)ok_kld);
    w25_ln_str(&ln, " sigd=");
    w25_ln_u32(&ln, (unsigned long)ok_sigd);
    w25_ln_str(&ln, " ded=");
    w25_ln_u32(&ln, (unsigned long)ok_ded);
    w25_ln_str(&ln, " bad=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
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
