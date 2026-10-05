/* w25-clone3-init -- the guest-side clone3 end-to-end driver for
 * the w25-clone3 lane. Runs as /init inside the packed cpio (the
 * w25-proc/w25-sigfd/w25-pidfd precedent: a tiny static persona,
 * no busybox), driving the guest kernel's clone3 door end to end
 * for the first time as a dedicated lane. fork()/clone() itself
 * is already proven (w25-fork-exec, w25-pthread); the
 * struct-clone-args ABI never ran.
 *
 *   clone3(flags=0, exit_signal=SIGCHLD) mints child-1, which
 *   exit_group(42)s immediately -- the fork-equivalent path
 *   through the new ABI; wait4 reaps the SIGCHLD status verbatim
 *   (st=0x00002a00). clone3(CLONE_PIDFD, exit_signal=SIGCHLD,
 *   pidfd=&slot) mints child-2 blocked on a go-byte read -- the
 *   deterministic form of "a child that sleeps" (the guest's
 *   CLOCK_MONOTONIC races ~6000x wall under this carrier, the
 *   w25-posix-timer measurement, so a blocking read -- not a
 *   nanosleep -- orders poll-before vs poll-after exit). The
 *   pidfd comes back through *pidfd at clone time; poll(pfd,
 *   POLLIN, 0) on the provably-alive child reads 0/0, the go
 *   byte releases it into exit_group(43), and a bounded retry
 *   reads 1|POLLIN on the zombie window -- the real pidfd poll
 *   semantic (w25-pidfd's door, reused verbatim). wait4 reaps
 *   st=0x00002b00 xst=43.
 *
 *   clone3(set_tid={4242}, set_tid_size=1, CLONE_PARENT_SETTID,
 *   exit_signal=SIGCHLD) mints child-3: three parent-side proofs
 *   of the requested tid -- the clone3 rc itself, the
 *   CLONE_PARENT_SETTID store at *parent_tid, and the child's
 *   OWN getpid() written down a pipe (pipe bytes are the only
 *   child->parent channel; COM1 stays single-writer). wait4
 *   reaps the tid child's exit-0. clone3(CLONE_VFORK,
 *   exit_signal=SIGCHLD) mints child-4: the vfork completion
 *   suspends the parent until the child exit_group(44)s; wait4
 *   reaps st=0x00002c00 verbatim.
 *
 *   Refusal bounds all verbatim -EINVAL: CLONE_PIDFD with
 *   CLONE_THREAD (a member must share its leader's pidfd); a
 *   size below CLONE_ARGS_SIZE_VER0 (64); set_tid_size above
 *   MAX_PID_NS_LEVEL (32); stack set with stack_size == 0.
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25qz`
 * prefix. The persona emits parent-side ONLY -- every child
 * must never touch COM1 (child-1 exits; child-2 reads its go
 * byte; child-3 writes its getpid down a pipe; child-4
 * exits), so wire order is the causal order and no child mark
 * can interleave a parent's emit:
 *
 *   ini < cl3 < xit < pid < pl0 < go < pl1 < xi2 < tid < vfk
 *     < ref < all
 *
 * A counted `w25cl <stage>` line emits only after the stage's
 * own rc check; structural aborts print `w25cl fail <stage>`
 * (the fail token sits BEFORE the stage tag, so a fail mark can
 * never alias a stage needle -- and the census arms exclude it
 * anyway). If the kernel build refuses the clone3 door
 * (-ENOSYS/-EPERM), the persona prints the refusal verbatim as
 * `w25cl bnd rc=<neg>` and parks -- the honest bound, never a
 * fabricated pass.
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sigfd/w25-pidfd.
 */
#include "w25-clone3-uart.h"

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

/* Signed decimal for the errno read-outs: the -EINVAL returns
 * ARE the evidence, so they print verbatim (-22). */
static void cl_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* A clone3-door refusal is the honest bound: print the verbatim
 * rc under the `bnd` mark and park -- the lane records the
 * refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25cl bnd rc=");
    cl_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

static int w25cl_refused(long rc)
{
    return rc == -W25_ENOSYS || rc == -W25_EPERM;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_clone_args ca;
    struct w25_pollfd pfd;
    int go[2];
    int tp[2];
    int pf_slot;
    int st, st2, st3, st4;
    long kid, kid2, kid3, kid4;
    long rc, w, w2, w3, w4, g, tr, p0, p1, cpid, req, ptid;
    long r1, r2, r3, r4;
    int ok_ini, ok_cl3, ok_xit, ok_pid, ok_pl0, ok_go, ok_pl1;
    int ok_xi2, ok_tid, ok_vfk, ok_ref;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    rc = w25_getpid();
    ok_ini = rc == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl ini pid=");
    w25_ln_u32(&ln, (unsigned long)rc);
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_flush(&ln);

    /* --- cl3: the plain clone3 child -------------------------
     * flags=0 + exit_signal=SIGCHLD is the fork-equivalent path
     * through the struct-clone-args ABI: the child is a CoW copy
     * that runs this image and exit_group(42)s. wait4 then
     * reaps the SIGCHLD status verbatim. The child NEVER
     * emits -- the wire stays single-writer. */
    w25_ca_reset(&ca);
    ca.exit_signal = W25_SIGCHLD;
    kid = w25_clone3(&ca, sizeof(ca));
    if (kid == 0)
        w25_exit_group(42);
    ok_cl3 = kid > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl cl3 kid=");
    cl_ln_long(&ln, kid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cl3);
    w25_ln_flush(&ln);
    if (w25cl_refused(kid))
        bound_and_park(&ln, kid);
    if (!ok_cl3)
        park(); /* no child -> no clone3 leg possible. */

    /* --- xit: reap child-1's normal exit ----------------------
     * wait4(kid) blocks for the SIGCHLD-notified exit:
     * WIFEXITED + WEXITSTATUS 42 -> status 0x00002a00. */
    st = 0;
    w = w25_wait4(kid, &st, 0);
    ok_xit = w == kid && (st & 0x7f) == 0 &&
             ((st >> 8) & 0xff) == 42;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl xit pid=");
    cl_ln_long(&ln, w);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st & 0x7f) == 0) ? (unsigned long)((st >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_xit);
    w25_ln_flush(&ln);

    /* --- pid: CLONE_PIDFD mints the fd at clone time ----------
     * clone_args.pidfd is an int* in the CALLER's memory: the
     * kernel stores the minted pidfd there while clone3 returns
     * the child pid -- no pidfd_open needed (the mint is the
     * flag's whole point). Child-2 is go-gated like the
     * w25-pidfd sleeping child: a blocking read, not a
     * nanosleep, so poll-before vs poll-after exit cannot
     * reorder under the racing guest clock. */
    if (w25_pipe(go) < 0) {
        w25_mark("veridian-ldd guest: w25cl fail pip\n");
        park();
    }
    w25_ca_reset(&ca);
    pf_slot = -1;
    ca.flags = W25_CLONE_PIDFD;
    ca.pidfd = (unsigned long long)&pf_slot;
    ca.exit_signal = W25_SIGCHLD;
    kid2 = w25_clone3(&ca, sizeof(ca));
    if (kid2 == 0) {
        char ch = 0;
        w25_close(go[1]);
        (void)w25_read(go[0], &ch, 1);
        w25_exit_group(43);
    }
    ok_pid = kid2 > 0 && pf_slot >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl pid kid=");
    cl_ln_long(&ln, kid2);
    w25_ln_str(&ln, " fd=");
    cl_ln_long(&ln, (long)pf_slot);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pid);
    w25_ln_flush(&ln);
    if (w25cl_refused(kid2))
        bound_and_park(&ln, kid2);
    if (!ok_pid)
        park();

    /* --- pl0: poll the clone-minted pidfd while the child is
     * provably alive ------------------------------------------
     * The child is still blocked on the go read, so exit-state
     * POLLIN cannot be reported: 0 fds / revents 0 is the live
     * answer -- same semantic as the pidfd_open descriptor. */
    pfd.fd = pf_slot;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    p0 = w25_poll(&pfd, 1, 0);
    ok_pl0 = p0 == 0 && pfd.revents == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl pl0 rc=");
    cl_ln_long(&ln, p0);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pfd.revents);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pl0);
    w25_ln_flush(&ln);

    /* --- go: release the child -------------------------------- */
    g = w25_write(go[1], "g", 1);
    ok_go = g == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl go rc=");
    cl_ln_long(&ln, g);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_go);
    w25_ln_flush(&ln);
    if (!ok_go) {
        w25_mark("veridian-ldd guest: w25cl fail go\n");
        park();
    }

    /* --- pl1: the exit-notification leg ------------------------
     * Poll until the bound task's exit flips the fd readable;
     * each try is a 10 ms bounded wait so guest-clock racing can
     * only shorten a try, never fabricate a miss into a pass.
     * tr= counts tries; the POLLIN report lands while the child
     * is still a ZOMBIE (unreaped) -- the real pidfd poll
     * semantic on a CLONE_PIDFD mint: exit observable ahead of
     * the reap. */
    pfd.fd = pf_slot;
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
    w25_ln_str(&ln, "veridian-ldd guest: w25cl pl1 rc=");
    cl_ln_long(&ln, p1);
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pfd.revents);
    w25_ln_str(&ln, " tr=");
    cl_ln_long(&ln, tr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_pl1);
    w25_ln_flush(&ln);

    /* --- xi2: reap child-2's exit ------------------------------
     * wait4(kid2) returns verbatim: WIFEXITED, WEXITSTATUS 43
     * -> status 0x00002b00. */
    st2 = 0;
    w2 = w25_wait4(kid2, &st2, 0);
    ok_xi2 = w2 == kid2 && (st2 & 0x7f) == 0 &&
             ((st2 >> 8) & 0xff) == 43;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl xi2 pid=");
    cl_ln_long(&ln, w2);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st2);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st2 & 0x7f) == 0) ? (unsigned long)((st2 >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_xi2);
    w25_ln_flush(&ln);

    /* --- tid: set_tid lands the requested tid -----------------
     * set_tid={4242} + set_tid_size=1 names the child's pid in
     * the current ns; CLONE_PARENT_SETTID stores the tid at
     * *ptid in the PARENT's memory; the child writes its own
     * getpid() down a pipe. Three parent-side proofs of the
     * requested tid: the clone3 rc, the *ptid store, and the
     * child's own read-back -- pipe bytes, never COM1. */
    req = 4242;
    ptid = 0;
    cpid = 0;
    if (w25_pipe(tp) < 0) {
        w25_mark("veridian-ldd guest: w25cl fail pip\n");
        park();
    }
    w25_ca_reset(&ca);
    ca.flags = W25_CLONE_PARENT_SETTID;
    ca.set_tid = (unsigned long long)&req;
    ca.set_tid_size = 1;
    ca.parent_tid = (unsigned long long)&ptid;
    ca.exit_signal = W25_SIGCHLD;
    kid3 = w25_clone3(&ca, sizeof(ca));
    if (kid3 == 0) {
        long me = w25_getpid();
        w25_close(tp[0]);
        (void)w25_write(tp[1], (char *)&me, sizeof(me));
        w25_exit_group(0);
    }
    if (kid3 > 0) {
        long got = 0;
        long nr;
        w25_close(tp[1]); /* parent holds only the read end */
        nr = w25_read(tp[0], (char *)&got, sizeof(got));
        cpid = nr == (long)sizeof(got) ? got : 0;
        st3 = 0;
        w3 = w25_wait4(kid3, &st3, 0);
    } else {
        st3 = 0;
        w3 = 0;
    }
    ok_tid = kid3 == req && ptid == req && cpid == req &&
             w3 == req && (st3 & 0x7f) == 0 &&
             ((st3 >> 8) & 0xff) == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl tid rc=");
    cl_ln_long(&ln, kid3);
    w25_ln_str(&ln, " ptid=");
    cl_ln_long(&ln, ptid);
    w25_ln_str(&ln, " cpid=");
    cl_ln_long(&ln, cpid);
    w25_ln_str(&ln, " w=");
    cl_ln_long(&ln, w3);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st3 & 0x7f) == 0) ? (unsigned long)((st3 >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_tid);
    w25_ln_flush(&ln);
    if (w25cl_refused(kid3))
        bound_and_park(&ln, kid3);
    if (kid3 <= 0)
        park();

    /* --- vfk: the vfork completion ----------------------------
     * CLONE_VFORK suspends the parent until child-4 execs or
     * exits -- it exit_group(44)s, the parent resumes
     * post-completion, and wait4 reaps st=0x00002c00 verbatim. */
    w25_ca_reset(&ca);
    ca.flags = W25_CLONE_VFORK;
    ca.exit_signal = W25_SIGCHLD;
    kid4 = w25_clone3(&ca, sizeof(ca));
    if (kid4 == 0)
        w25_exit_group(44);
    st4 = 0;
    w4 = w25_wait4(kid4, &st4, 0);
    ok_vfk = kid4 > 0 && w4 == kid4 && (st4 & 0x7f) == 0 &&
             ((st4 >> 8) & 0xff) == 44;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl vfk kid=");
    cl_ln_long(&ln, kid4);
    w25_ln_str(&ln, " w=");
    cl_ln_long(&ln, w4);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st4);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st4 & 0x7f) == 0) ? (unsigned long)((st4 >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_vfk);
    w25_ln_flush(&ln);
    if (w25cl_refused(kid4))
        bound_and_park(&ln, kid4);

    /* --- ref: the verbatim -EINVAL refusal doors --------------
     * Every refusal prints its verbatim rc -- the recorded
     * evidence is the errno itself. Each door also carries a
     * child-guard: should the kernel ever ACCEPT a refusal door,
     * the minted child exits at once (rc 0x66) instead of
     * running on as a second COM1 writer:
     *   r1: CLONE_PIDFD | CLONE_THREAD -> -EINVAL
     *       (clone3_args_valid: a member must share its
     *       leader's pidfd; the thread-guard is w25_exit --
     *       exit_group would kill the whole persona)
     *   r2: size 8 < CLONE_ARGS_SIZE_VER0 (64) -> -EINVAL
     *   r3: set_tid_size 33 > MAX_PID_NS_LEVEL (32) -> -EINVAL
     *   r4: stack set with stack_size == 0 -> -EINVAL            */
    w25_ca_reset(&ca);
    pf_slot = -1;
    ca.flags = W25_CLONE_PIDFD | W25_CLONE_THREAD;
    ca.pidfd = (unsigned long long)&pf_slot;
    ca.exit_signal = W25_SIGCHLD;
    r1 = w25_clone3(&ca, sizeof(ca));
    if (r1 == 0)
        w25_exit(0x66);
    w25_ca_reset(&ca);
    ca.exit_signal = W25_SIGCHLD;
    r2 = w25_clone3(&ca, 8);
    if (r2 == 0)
        w25_exit_group(0x66);
    w25_ca_reset(&ca);
    ca.exit_signal = W25_SIGCHLD;
    ca.set_tid = (unsigned long long)&req;
    ca.set_tid_size = 33;
    r3 = w25_clone3(&ca, sizeof(ca));
    if (r3 == 0)
        w25_exit_group(0x66);
    w25_ca_reset(&ca);
    ca.exit_signal = W25_SIGCHLD;
    ca.stack = (unsigned long long)&ln;
    ca.stack_size = 0;
    r4 = w25_clone3(&ca, sizeof(ca));
    if (r4 == 0)
        w25_exit_group(0x66);
    ok_ref = r1 == -W25_EINVAL && r2 == -W25_EINVAL &&
             r3 == -W25_EINVAL && r4 == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25cl ref r1=");
    cl_ln_long(&ln, r1);
    w25_ln_str(&ln, " r2=");
    cl_ln_long(&ln, r2);
    w25_ln_str(&ln, " r3=");
    cl_ln_long(&ln, r3);
    w25_ln_str(&ln, " r4=");
    cl_ln_long(&ln, r4);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ref);
    w25_ln_flush(&ln);

    ok = ok_ini && ok_cl3 && ok_xit && ok_pid && ok_pl0 && ok_go &&
         ok_pl1 && ok_xi2 && ok_tid && ok_vfk && ok_ref;
    /* Every `all` field derives from a recorded event: the
     * clone3 rcs, the clone-minted pidfd, both poll verdicts on
     * the zombie window, the go write, all four wait4 reaps, the
     * three tid proofs (rc + parent_tid + the child's own
     * getpid), and the four verbatim refusal rcs. */
    w25_ln_str(&ln, "veridian-ldd guest: w25cl all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " cl3=");
    w25_ln_u32(&ln, (unsigned long)ok_cl3);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)ok_xit);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)ok_pid);
    w25_ln_str(&ln, " pl0=");
    w25_ln_u32(&ln, (unsigned long)ok_pl0);
    w25_ln_str(&ln, " go=");
    w25_ln_u32(&ln, (unsigned long)ok_go);
    w25_ln_str(&ln, " pl1=");
    w25_ln_u32(&ln, (unsigned long)ok_pl1);
    w25_ln_str(&ln, " xi2=");
    w25_ln_u32(&ln, (unsigned long)ok_xi2);
    w25_ln_str(&ln, " tid=");
    w25_ln_u32(&ln, (unsigned long)ok_tid);
    w25_ln_str(&ln, " vfk=");
    w25_ln_u32(&ln, (unsigned long)ok_vfk);
    w25_ln_str(&ln, " ref=");
    w25_ln_u32(&ln, (unsigned long)ok_ref);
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
