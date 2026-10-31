/* w25-sig-init -- the guest-side signal-delivery driver for the
 * w25-signal-delivery lane. Runs as /init inside the packed cpio
 * (the w25-proc precedent: a tiny static persona, no busybox),
 * driving the guest kernel's POSIX signal path end to end for the
 * first time as a dedicated path:
 *
 *   rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER handler)
 *     -> rt_sigprocmask(SIG_BLOCK, usr1)  (the deterministic-order
 *        gate: the send lands while delivery is masked, so the
 *        pending signal is provably delivered by the unblock)
 *     -> fork() -> child kill(ppid, SIGUSR1) -> child _exit(0)
 *     -> parent reaps the sender, then rt_sigprocmask(SIG_UNBLOCK)
 *     -> pending SIGUSR1 delivers ON the unblock return path:
 *        the kernel builds an rt_sigframe on the live user stack,
 *        enters the SA_SIGINFO handler (sig, siginfo_t*, ucontext)
 *     -> handler emits `dlv` + `hdl` and verifies the delivery
 *        payload (sig==10, si_signo==10, si_code==SI_USER)
 *     -> handler ret -> sa_restorer -> rt_sigreturn -> the kernel
 *        restores the interrupted frame -- parent resumes at the
 *        post-syscall instruction with registers + globals intact
 *   then the fatal half:
 *     -> fork() -> child marks armed then NULL-store -> #PF ->
 *        kernel force-delivers SIGSEGV with no handler -> default
 *        action terminates the child
 *     -> parent wait4 observes WIFSIGNALED + WTERMSIG==11
 *
 * Pending-block ordering is the honest interleave control: the
 * sender's `snd` line lands while SIGUSR1 is masked, so nothing
 * the handler emits can byte-merge with it, and the delivery is
 * provably a PENDING delivery (send strictly precedes unblock on
 * the wire). The go/ack pipe pair is the same data-flow
 * serializer the lifecycle persona uses -- the child's ack byte
 * can only land after its `snd` line is already committed, so
 * the parent unblocks strictly after `snd` crossed the UART.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the first
 * counted marker, hush marks under the uncounted `w25sz` prefix.
 * The handler emits through the same ioperm door (a syscall in a
 * user handler is legal; nothing com1-side is in flight when the
 * unblock delivers). -nostdlib static binary -- the radix-12
 * payload budget rules glibc statics out, same as w25-proc.
 */
#include "w25-sig-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-proc-init's hush; the marks emit under
 * the uncounted `w25sz` prefix so a garbled byte can never bend
 * the leg's per-stage census. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25sz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25sz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25sz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25sz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* The handler-side evidence the parent reads after resume: `hit`
 * counts deliveries, `ok` latches the payload verdict. Globals on
 * purpose -- a post-sigreturn read observing the handler's writes
 * is itself part of the context-restore proof. */
static volatile int w25sg_hit;
static volatile int w25sg_ok;

/* SA_SIGINFO handler: (sig, siginfo_t*, ucontext_t*). Emits `dlv`
 * (the kernel built a frame and entered user handler code) then
 * `hdl` (the delivery payload verified: signal number on both
 * sides of the ABI, si_code == SI_USER naming kill(2) origin). */
static void w25sig_handler(int sig, void *info, void *uctx)
{
    struct w25_ln hl;
    const volatile int *si = (const volatile int *)info;
    int sno = si ? si[0] : -1;
    int code = si ? si[2] : -1;
    int ok;
    (void)uctx;

    w25sg_hit += 1;
    hl.n = 0;
    w25_ln_str(&hl, "veridian-ldd guest: w25sg dlv sig=");
    w25_ln_u32(&hl, (unsigned long)(sig < 0 ? 0 : sig));
    w25_ln_str(&hl, " sno=");
    w25_ln_u32(&hl, (unsigned long)(sno < 0 ? 0 : sno));
    w25_ln_str(&hl, " code=");
    w25_ln_u32(&hl, (unsigned long)(code < 0 ? 0 : code));
    w25_ln_flush(&hl);

    ok = (sig == W25_SIGUSR1 && sno == W25_SIGUSR1 && code == 0);
    w25sg_ok = ok;
    hl.n = 0;
    w25_ln_str(&hl, "veridian-ldd guest: w25sg hdl ok=");
    w25_ln_u32(&hl, (unsigned long)ok);
    w25_ln_flush(&hl);
}

/* The SA_RESTORER trampoline: the kernel points the sigframe's
 * return address here; handler `ret` lands on it and it issues
 * rt_sigreturn so the kernel restores the interrupted frame. */
static void w25sig_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

/* The child-side pipe doors, same fixed-fd convention as the
 * lifecycle persona: go-byte read end on fd 7, ack-byte write end
 * on fd 9. */
#define W25_FD_GO  7
#define W25_FD_ACK 9

/* The sender child's snd marker -- a second process reporting the
 * kill(2) rc against the parent's pid. */
static void hl_snd(unsigned long me, unsigned long ppid, long rc)
{
    struct w25_ln hl;
    hl.n = 0;
    w25_ln_str(&hl, "veridian-ldd guest: w25sg snd pid=");
    w25_ln_u32(&hl, me);
    w25_ln_str(&hl, " ppid=");
    w25_ln_u32(&hl, ppid);
    w25_ln_str(&hl, " sig=10 rc=");
    w25_ln_u32(&hl, rc < 0 ? 0 : (unsigned long)rc);
    w25_ln_flush(&hl);
}

/* The crasher child's armed marker -- emitted BEFORE the faulting
 * store so a kill mid-emit can never leave the stage unmarked. */
static void hl_arm(unsigned long me, unsigned long ppid)
{
    struct w25_ln hl;
    hl.n = 0;
    w25_ln_str(&hl, "veridian-ldd guest: w25sg arm pid=");
    w25_ln_u32(&hl, me);
    w25_ln_str(&hl, " ppid=");
    w25_ln_u32(&hl, ppid);
    w25_ln_flush(&hl);
}

void w25_main(void)
{
    unsigned long act[4];
    unsigned long mask;
    int go[2], ack[2], go2[2];
    static struct w25_ln ln;
    char byte = 0;
    long c, w, h;
    long rc_act, rc_blk, rc_snd, rc_unb, rc_ack;
    int st;
    int sig_n, core, wif, ok_seg, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25sg init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* Install the SA_SIGINFO+SA_RESTORER handler, then mask
     * SIGUSR1 -- the send lands while delivery is blocked so the
     * wire proves pending-signal semantics and the handler's
     * marks can never interleave with the sender's. */
    act[0] = (unsigned long)w25sig_handler;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25sig_restorer;
    act[3] = 0;
    rc_act = w25_rt_sigaction(W25_SIGUSR1, act, (unsigned long *)0);
    mask = W25_SIGBIT(W25_SIGUSR1);
    rc_blk = w25_rt_sigprocmask(W25_SIG_BLOCK, &mask,
                              (unsigned long *)0);

    w25_ln_str(&ln, "veridian-ldd guest: w25sg ins rc=");
    w25_ln_u32(&ln, rc_act < 0 ? 0 : (unsigned long)rc_act);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, rc_blk < 0 ? 0 : (unsigned long)rc_blk);
    w25_ln_flush(&ln);
    if (rc_act != 0 || rc_blk != 0) {
        w25_mark("veridian-ldd guest: w25sg ins fail\n");
        park();
    }

    /* The sender half: a second process (forked child, own pid)
     * kill()s the masked parent. go gates its send behind the
     * parent's fork line; ack makes the unblock provably follow
     * the snd marker. */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25sg pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25sg fork fail\n");
        park();
    }
    if (c == 0) {
        w25_dup2(go[0], W25_FD_GO);
        w25_dup2(ack[1], W25_FD_ACK);
        w25_read(W25_FD_GO, &byte, 1);
        rc_snd = w25_kill(w25_getppid(), W25_SIGUSR1);
        hl_snd((unsigned long)w25_getpid(),
               (unsigned long)w25_getppid(), rc_snd);
        w25_write(W25_FD_ACK, "k", 1);
        w25_exit_group(0);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25sg fork rc=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    w25_write(go[1], "g", 1);
    rc_ack = w25_read(ack[0], &byte, 1);
    w25_close(go[0]);
    w25_close(go[1]);
    w25_close(ack[0]);
    w25_close(ack[1]);
    /* Reap the sender before the unblock -- the pending signal is
     * now the only event left for the delivery path to run. */
    st = 0;
    w = w25_wait4(c, &st, 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25sg reap rc=");
    w25_ln_u32(&ln, w < 0 ? 0 : (unsigned long)w);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_flush(&ln);

    /* The delivery: unblocking a mask that has a pending SIGUSR1
     * makes the kernel build the rt_sigframe and enter the
     * handler on THIS return path -- dlv/hdl land here, then
     * rt_sigreturn restores the frame and execution resumes at
     * the post-syscall instruction. */
    rc_unb = w25_rt_sigprocmask(W25_SIG_UNBLOCK, &mask,
                              (unsigned long *)0);

    w25_ln_str(&ln, "veridian-ldd guest: w25sg ret rc=");
    w25_ln_u32(&ln, rc_unb < 0 ? 0 : (unsigned long)rc_unb);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25sg_hit);
    w25_ln_str(&ln, " hok=");
    w25_ln_u32(&ln, (unsigned long)w25sg_ok);
    w25_ln_flush(&ln);

    /* The fatal half: a second child marks itself armed then
     * stores through NULL -- #PF in user mode, no handler, so the
     * kernel's default action terminates it with SIGSEGV and the
     * parent's wait4 observes WIFSIGNALED + WTERMSIG == 11. */
    if (w25_pipe(go2) < 0) {
        w25_mark("veridian-ldd guest: w25sg pipe2 fail\n");
        park();
    }
    h = w25_fork();
    if (h < 0) {
        w25_mark("veridian-ldd guest: w25sg fork2 fail\n");
        park();
    }
    if (h == 0) {
        w25_dup2(go2[0], W25_FD_GO);
        w25_read(W25_FD_GO, &byte, 1);
        hl_arm((unsigned long)w25_getpid(),
               (unsigned long)w25_getppid());
        *(volatile unsigned long *)0 = 0xdeadbeef;
        w25_exit_group(126); /* unreachable: SIGSEGV wins first */
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25sg fork2 rc=");
    w25_ln_u32(&ln, (unsigned long)h);
    w25_ln_flush(&ln);
    w25_write(go2[1], "g", 1);

    st = 0;
    w = w25_wait4(h, &st, 0);
    sig_n = st & 0x7f;
    core = (st & 0x80) != 0;
    wif = w > 0 && sig_n != 0 && sig_n != 0x7f;
    ok_seg = (w == h) && wif && sig_n == W25_SIGSEGV;
    w25_ln_str(&ln, "veridian-ldd guest: w25sg seg rc=");
    w25_ln_u32(&ln, w < 0 ? 0 : (unsigned long)w);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)sig_n);
    w25_ln_str(&ln, " core=");
    w25_ln_u32(&ln, (unsigned long)core);
    w25_ln_flush(&ln);
    w25_close(go2[0]);
    w25_close(go2[1]);

    ok = rc_act == 0 && rc_blk == 0 && rc_unb == 0 &&
         w25sg_hit == 1 && w25sg_ok == 1 && ok_seg;
    /* Every stage field is derived from a recorded event, never a
     * compile-time literal: a skipped or repeated stage would change
     * the printed number. `ins` counts the install+mask rcs, `snd`
     * the sender's ack byte (its mark was committed first), `dlv`
     * handler entries, `hdl` the latched payload verdict, `ret` the
     * unblock rc and `seg` the fatal decode verdict. */
    w25_ln_str(&ln, "veridian-ldd guest: w25sg all ins=");
    w25_ln_u32(&ln, (unsigned long)(rc_act == 0 && rc_blk == 0));
    w25_ln_str(&ln, " snd=");
    w25_ln_u32(&ln, (unsigned long)(rc_ack == 1));
    w25_ln_str(&ln, " dlv=");
    w25_ln_u32(&ln, (unsigned long)(w25sg_hit > 0));
    w25_ln_str(&ln, " hdl=");
    w25_ln_u32(&ln, (unsigned long)w25sg_ok);
    w25_ln_str(&ln, " ret=");
    w25_ln_u32(&ln, (unsigned long)(rc_unb == 0));
    w25_ln_str(&ln, " seg=");
    w25_ln_u32(&ln, (unsigned long)ok_seg);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init is
 * required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
