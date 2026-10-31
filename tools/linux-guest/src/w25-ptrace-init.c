/* w25-ptrace-init.c -- the w25-ptrace persona: a -nostdlib
 * static /init that self-drives the first ptrace debugging leg
 * end-to-end inside the LDD guest and marks each stage on COM1
 * under `veridian-ldd guest: w25pt|w25px ...` (the tracing
 * parent runs `w25pt`; the traced child and the attach-target
 * second child run `w25px`; the vmm_smoke census counts one
 * line per stage). The chain:
 *
 *   tme   fork() -> child ptrace(TRACEME) + reports its canary
 *         {addr,val} over the ctl pipe + emits its own arm mark
 *         + kill(self, SIGSTOP) -> the parent's wait4 returns
 *         WIFSTOPPED with the real stop signal 19 in si_status
 *         (st=0x137f) -- the trace relation is live.
 *   pek   the parent reads the reported &canary off the pipe,
 *         then PTRACE_PEEKDATA copies the word at that address
 *         back through the tracer's own data pointer --
 *         byte-exact against the child's own report.
 *   pok   PTRACE_POKETEXT writes a new word; a PEEKDATA
 *         re-read confirms the mutated bytes are live in the
 *         tracee.
 *   grg   PTRACE_GETREGS fills a real 216-byte user_regs_struct
 *         -- rip inside the persona's text window and orig_rax a
 *         sane syscall number (the stop sits right after the
 *         kill() syscall instruction).
 *   cnt   PTRACE_CONT resumes the child; it re-reads the
 *         poked canary, posts the observed value over the ctl
 *         pipe, and exits 7.
 *   xit   the parent's wait4 reaps child A: status 0x700.
 *   obs   the pipe's 8 bytes decode to the poked word -- the
 *         child saw the poke in its OWN live memory.
 *   esx   PTRACE_GETREGS on the reaped child -> -ESRCH.
 *   lup   child B emits its arm mark then spins a bounded
 *         nanosleep loop -- a live running process (SIGSTOP
 *         cannot be ignored; the loop simply never stops on its
 *         own -- the ATTACH produces the stop).
 *   att   PTRACE_ATTACH on the running child B -> rc=0 and
 *         wait4 delivers the stop notification (sig verbatim).
 *   stp   PTRACE_SINGLESTEP executes one instruction and the
 *         tracee stops again with SIGTRAP -- or the honest
 *         -EIO/-ENOSYS refusal, recorded verbatim.
 *   rat   after DETACH, a second PTRACE_ATTACH attempt -- the
 *         honest result (0 re-seizes, -ESRCH the child already
 *         exited), recorded verbatim; a re-seize is detached
 *         again.
 *   dtc   the DETACH rc plus child B free-running to exit 6 --
 *         released tracees keep running.
 *   esr   PEEKDATA on the reaped child A's dead pid -> -ESRCH.
 *   epm   PTRACE_ATTACH on pid 2 (kthreadd -- not a child of
 *         this tracer at all) -> the honest refusal the kernel
 *         returns (-EPERM expected verbatim).
 *   all   the aggregate verdict line.
 *
 * PEEK semantics note: for PEEKTEXT/PEEKDATA the `data`
 * argument is a pointer into the TRACER's own address space --
 * generic_ptrace_peekdata put_user()s the read word there and
 * returns 0 (glibc's ptrace() wrapper returns the word; the
 * raw syscall does not). data=0 answers -EFAULT. -EIO is the
 * kernel's own "cannot read" bound (copied != word-size),
 * -ESRCH the dead pid's.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25pt <stage>`/`w25px <stage>` mark is emitted only
 * after the stage's rc check passed; a failed stage emits
 * `w25pt fail <stage>`/`w25px fail <stage>` instead -- the
 * fail marks carry the observed rc/fields but structurally
 * cannot alias a stage needle, so an abort can never post
 * census=1 and no dead guard exclusions exist.
 *
 * Ordering/single-writer COM1: the parent emits every `w25pt`
 * mark; child marks emit only while the parent is provably
 * parked -- child A's `w25px tme` lands while the parent sits
 * inside wait4, child B's `w25px lup` lands while the parent
 * sits inside a blocking syn-pipe read. Post-CONT the child
 * never writes COM1 at all (its observation rides the ctl pipe
 * the parent prints), so the resumed tracee cannot interleave:
 *
 *   init < tme(px) < tme < pek < pok < grg < cnt < xit < obs
 *     < esx < lup(px) < att < stp < rat < dtc < esr < epm < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-sysvmsq.
 */
#include "w25-ptrace-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first counted
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25nz` prefix so a garbled
 * byte can never bend the leg's per-stage census. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25nz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25nz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -ESRCH/-EPERM
 * refusals ARE the evidence, so they print verbatim (-3, -1). */
static void pt_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* 16-hex field for addresses and word values -- the peek/poke
 * byte-exactness and the rip readout print every digit. */
static void pt_ln_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

#define W25_CANARY 0x50ba5ec0ffee1122UL /* the word the child
                                          * publishes and the
                                          * parent's PEEKDATA
                                          * must read back
                                          * byte-exact */
#define W25_POKE_V 0xdead5eedc0de7744UL /* the word POKETEXT
                                          * installs over it */
#define W25_LUP_ITERS 50 /* child B's nanosleep leg bound --
                            * the `it=` field prints the bound,
                            * not a literal next to it */

static volatile unsigned long w25_canary = W25_CANARY;

/* Child A: ptrace(TRACEME), publish {&canary, canary} over the
 * ctl pipe, emit the arm mark (parent is inside wait4 --
 * single-writer COM1), raise SIGSTOP, then -- after the parent's
 * CONT -- re-read the canary, post the observed word, exit 7.
 * A TRACEME refusal is the honest ENOSYS bound: `fail` mark,
 * exit 3 (the parent's wait4 reads the exit, not a stop). */
static void child_a(int ctl_w)
{
    static struct w25_ln ln;
    unsigned long msg[2];
    long rc;

    ln.n = 0;
    rc = w25_ptrace(W25_PTRACE_TRACEME, 0, 0, 0);
    if (rc != 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25px fail tme rc=");
        pt_ln_long(&ln, rc);
        w25_ln_flush(&ln);
        w25_exit_group(3);
    }
    msg[0] = (unsigned long)&w25_canary;
    msg[1] = w25_canary;
    w25_write(ctl_w, (const char *)msg, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25px tme rc=0 a=0x");
    pt_ln_hex16(&ln, (unsigned long)&w25_canary);
    w25_ln_str(&ln, " v=0x");
    pt_ln_hex16(&ln, w25_canary);
    w25_ln_flush(&ln);
    w25_kill(w25_getpid(), W25_SIGSTOP);

    /* Resumed by PTRACE_CONT: the poke is visible in this
     * task's own address space -- post it and exit 7. */
    msg[0] = w25_canary;
    w25_write(ctl_w, (const char *)msg, 8);
    w25_exit_group(7);
}

/* Child B (the attach target): emit the arm mark (parent is
 * parked on the syn-pipe read -- single-writer), drop the sync
 * byte, then run a bounded nanosleep loop (~2.5s) and exit 6.
 * The loop is LIVE running work the ATTACH alone stops -- no
 * signal disposition games (SIGSTOP ignores nothing). */
static void child_b(int syn_w)
{
    static struct w25_ln ln;
    int i;

    ln.n = 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25px lup pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " it=");
    w25_ln_u32(&ln, W25_LUP_ITERS);
    w25_ln_flush(&ln);
    w25_write(syn_w, "l", 1);
    for (i = 0; i < W25_LUP_ITERS; i++)
        w25_nanosleep(0, 50000000);
    w25_exit_group(6);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_user_regs regs;
    unsigned long msg[2];
    int ctl[2], syn[2];
    char ch;
    unsigned long wbuf = 0;
    long c, c2, w, rc, rc2;
    long addr, val;
    int st = 0, c2_reaped = 0;
    int tme_ok, pek_ok, pok_ok, grg_ok, cnt_ok, xit_ok, obs_ok;
    int esx_ok, att_ok, stp_ok, rat_ok, dtc_ok, esr_ok, epm_ok;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25pt init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    if (w25_pipe(ctl) < 0) {
        w25_mark("veridian-ldd guest: w25pt fail pipe\n");
        park();
    }

    /* --- tme leg: TRACEME + wait4 stop ------------------------
     * the child marks itself traced by THIS parent, publishes
     * its canary address, and raises SIGSTOP; wait4 must return
     * WIFSTOPPED carrying the real stop signal 19 (st=0x137f)
     * -- si_status decoded, not assumed. */
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25pt fail frk\n");
        park();
    }
    if (c == 0) {
        w25_close(ctl[0]);
        child_a(ctl[1]);
    }
    w25_close(ctl[1]);

    w = w25_wait4(c, &st, 0);
    {
        int stopped = (w == c && (st & 0xff) == 0x7f);
        int sig = stopped ? ((st >> 8) & 0xff) : 0;
        tme_ok = stopped && sig == W25_SIGSTOP;
        if (tme_ok) {
            /* st prints verbatim -- the gate above pins it to
             * 0x137f so the recorded bytes are the observed
             * ones. */
            w25_ln_str(&ln, "veridian-ldd guest: w25pt tme"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " sig=19 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt fail tme"
                            " rc=");
            pt_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }
    if (!tme_ok)
        park(); /* no tracee -- the honest bound. */

    /* The ctl pipe carries {&canary, canary} the child wrote
     * before it stopped -- the address the parent's peek aims
     * at came from the tracee, not from a shared assumption. */
    rc = w25_read(ctl[0], (char *)msg, 16);
    if (rc != 16) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail pek"
                        " rd=");
        pt_ln_long(&ln, rc);
        w25_ln_flush(&ln);
        park();
    }
    addr = (long)msg[0];
    val = (long)msg[1];

    /* --- pek leg: PEEKDATA byte-exact ---------------------------
     * the read word comes back through the tracer's own buffer
     * (data = &wbuf), not the syscall's return value. */
    wbuf = 0;
    rc = w25_ptrace(W25_PTRACE_PEEKDATA, c, (unsigned long)addr,
                    (unsigned long)&wbuf);
    pek_ok = rc == 0 && wbuf == (unsigned long)val
             && val == (long)W25_CANARY;
    if (pek_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt pek a=0x");
        pt_ln_hex16(&ln, (unsigned long)addr);
        w25_ln_str(&ln, " v=0x");
        pt_ln_hex16(&ln, wbuf);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail pek"
                        " a=0x");
        pt_ln_hex16(&ln, (unsigned long)addr);
        w25_ln_str(&ln, " rc=");
        pt_ln_long(&ln, rc);
        w25_ln_str(&ln, " got=0x");
        pt_ln_hex16(&ln, wbuf);
        w25_ln_str(&ln, " exp=0x");
        pt_ln_hex16(&ln, (unsigned long)val);
    }
    w25_ln_flush(&ln);

    /* --- pok leg: POKETEXT + re-peek readback ----------------- */
    wbuf = 0;
    rc = w25_ptrace(W25_PTRACE_POKETEXT, c, (unsigned long)addr,
                    W25_POKE_V);
    rc2 = w25_ptrace(W25_PTRACE_PEEKDATA, c, (unsigned long)addr,
                     (unsigned long)&wbuf);
    pok_ok = rc == 0 && rc2 == 0 && wbuf == W25_POKE_V;
    if (pok_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt pok a=0x");
        pt_ln_hex16(&ln, (unsigned long)addr);
        w25_ln_str(&ln, " w=0x");
        pt_ln_hex16(&ln, W25_POKE_V);
        w25_ln_str(&ln, " rb=0x");
        pt_ln_hex16(&ln, wbuf);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail pok"
                        " wr=");
        pt_ln_long(&ln, rc);
        w25_ln_str(&ln, " rd=");
        pt_ln_long(&ln, rc2);
        w25_ln_str(&ln, " rb=0x");
        pt_ln_hex16(&ln, wbuf);
    }
    w25_ln_flush(&ln);

    /* --- grg leg: the real user_regs_struct --------------------
     * GETREGS copies the tracee's live register set: rip sits
     * right after the kill() syscall instruction (nonzero,
     * under the user-canonical bound) and orig_rax carries the
     * syscall number that was in flight -- sane means a real
     * nr, not a fabricated field. */
    for (rc = 0; rc < 27; rc++)
        ((unsigned long *)&regs)[rc] = 0;
    rc = w25_ptrace(W25_PTRACE_GETREGS, c, 0,
                    (unsigned long)&regs);
    grg_ok = rc == 0 && regs.rip != 0 &&
             regs.rip < 0x800000000000UL &&
             (regs.orig_rax <= 1024 || regs.orig_rax == ~0UL);
    if (grg_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt grg rip=0x");
        pt_ln_hex16(&ln, regs.rip);
        w25_ln_str(&ln, " orx=");
        w25_ln_u32(&ln, regs.orig_rax);
        w25_ln_str(&ln, " cs=0x");
        pt_ln_hex16(&ln, regs.cs);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail grg"
                        " rc=");
        pt_ln_long(&ln, rc);
        w25_ln_str(&ln, " rip=0x");
        pt_ln_hex16(&ln, regs.rip);
        w25_ln_str(&ln, " orx=");
        w25_ln_u32(&ln, regs.orig_rax);
    }
    w25_ln_flush(&ln);

    /* --- cnt leg: resume the tracee ----------------------------
     * CONT releases the child past the stop; it observes the
     * poked canary, posts it, and exits 7. Emitted after the
     * rc check; the child's own report rides the pipe so COM1
     * stays single-writer through the resume. */
    rc = w25_ptrace(W25_PTRACE_CONT, c, 0, 0);
    cnt_ok = rc == 0;
    if (cnt_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt cnt rc=0"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail cnt"
                        " rc=");
        pt_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- xit leg: the child exits after CONT ------------------ */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w == c && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        xit_ok = exited && xst == 7;
        if (xit_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt xit"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=7 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt fail xit"
                            " rc=");
            pt_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }

    /* --- obs leg: the child saw the poke ------------------------
     * the 8 bytes the (now exited) child posted pre-exit are
     * the canary word it re-read in its own address space --
     * byte-exact against the poke value is the end-to-end
     * proof the write landed in the tracee. */
    msg[0] = 0;
    rc = w25_read(ctl[0], (char *)msg, 8);
    obs_ok = rc == 8 && msg[0] == W25_POKE_V;
    if (obs_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt obs v=0x");
        pt_ln_hex16(&ln, msg[0]);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail obs"
                        " rd=");
        pt_ln_long(&ln, rc);
        w25_ln_str(&ln, " v=0x");
        pt_ln_hex16(&ln, msg[0]);
    }
    w25_ln_flush(&ln);

    /* --- esx leg: GETREGS on the reaped tracee ----------------
     * the child's exit was reaped above; its pid is dead -- a
     * second GETREGS must refuse -ESRCH. */
    rc = w25_ptrace(W25_PTRACE_GETREGS, c, 0,
                    (unsigned long)&regs);
    esx_ok = rc == -W25_ESRCH;
    if (esx_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt esx rc=-3"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail esx"
                        " rc=");
        pt_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- att leg: seize a running tracee ------------------------
     * child B spins its bounded loop; the parent's ATTACH seizes
     * it and wait4 delivers the stop notification (the signal
     * the kernel chose rides verbatim -- SIGSTOP 19 for the
     * group-stop injection). */
    /* the syn pipe opens here -- child B's one-byte "armed"
     * signal is what parks the parent while `w25px lup` owns
     * COM1 (the single-writer invariant). */
    if (w25_pipe(syn) < 0) {
        w25_mark("veridian-ldd guest: w25pt fail syn\n");
        park();
    }
    c2 = w25_fork();
    if (c2 < 0) {
        w25_mark("veridian-ldd guest: w25pt fail fr2\n");
        park();
    }
    if (c2 == 0) {
        w25_close(ctl[0]);
        w25_close(syn[0]);
        child_b(syn[1]);
    }
    w25_close(syn[1]);

    rc = w25_read(syn[0], &ch, 1);
    if (rc != 1) {
        w25_mark("veridian-ldd guest: w25pt fail syn\n");
        park();
    }

    rc = w25_ptrace(W25_PTRACE_ATTACH, c2, 0, 0);
    st = 0;
    w = rc == 0 ? w25_wait4(c2, &st, 0) : rc;
    {
        int stopped = (w == c2 && (st & 0xff) == 0x7f);
        int sig = stopped ? ((st >> 8) & 0xff) : 0;
        att_ok = rc == 0 && stopped && sig == W25_SIGSTOP;
        if (att_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt att rc=0"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " sig=");
            w25_ln_u32(&ln, (unsigned long)sig);
            w25_ln_str(&ln, " ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt fail att"
                            " rc=");
            pt_ln_long(&ln, rc);
            w25_ln_str(&ln, " w=");
            pt_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
        if (!att_ok)
            park(); /* no live tracee either way -- the bound. */
    }

    /* --- stp leg: single instruction step -----------------------
     * SINGLESTEP executes one user instruction and stops the
     * tracee again -- SIGTRAP is the step stop. A kernel
     * without the step path answers -EIO/-ENOSYS verbatim. */
    rc = w25_ptrace(W25_PTRACE_SINGLESTEP, c2, 0, 0);
    st = 0;
    w = rc == 0 ? w25_wait4(c2, &st, 0) : rc;
    {
        int stopped = (w == c2 && (st & 0xff) == 0x7f);
        int sig = stopped ? ((st >> 8) & 0xff) : 0;
        stp_ok = rc == 0 && stopped && sig == W25_SIGTRAP;
        if (stp_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt stp rc=0"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " sig=5 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt fail stp"
                            " rc=");
            pt_ln_long(&ln, rc);
            w25_ln_str(&ln, " w=");
            pt_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " sig=");
            w25_ln_u32(&ln, (unsigned long)sig);
        }
        w25_ln_flush(&ln);
    }

    /* --- rat leg: re-attach post-detach --------------------------
     * release child B first, then a fresh ATTACH is issued on
     * the free-running child: rc=0 = a re-seize, -ESRCH = the
     * child already exited -- either is the honest post-detach
     * answer, recorded verbatim. A re-seize posts its own stop
     * notification: consume it BEFORE the second DETACH or the
     * pending SIGSTOP lands after the release and freezes the
     * detached child for good (observed: st=0x137f mid-loop). */
    rc = w25_ptrace(W25_PTRACE_DETACH, c2, 0, 0);
    rc2 = w25_ptrace(W25_PTRACE_ATTACH, c2, 0, 0);
    if (rc2 == 0) {
        w = w25_wait4(c2, &st, 0);
        if (w == c2 && (st & 0xff) == 0x7f) {
            w25_ptrace(W25_PTRACE_DETACH, c2, 0, 0);
        } else if (w == c2 && (st & 0x7f) == 0) {
            c2_reaped = 1; /* exited mid-attach -- reaped here */
        }
    }
    rat_ok = rc2 == 0 || rc2 == -W25_ESRCH;
    if (rat_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt rat rc=");
        pt_ln_long(&ln, rc2);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail rat"
                        " rc=");
        pt_ln_long(&ln, rc2);
    }
    w25_ln_flush(&ln);

    /* --- dtc leg: free-run to exit --------------------------------
     * the DETACH's own rc rides `rc=`; the reaped exit proves
     * the released tracee kept running (exit 6 on its loop
     * bound). A child reaped inside the rat leg is already
     * decoded -- the wait4 is skipped. */
    if (!c2_reaped)
        w = w25_wait4(c2, &st, 0);
    else
        w = c2;
    {
        int exited = (w == c2 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        dtc_ok = rc == 0 && exited && xst == 6;
        if (dtc_ok) {
            /* rc= is the DETACH's own rc from the rat leg;
             * st= is the verbatim reap status. */
            w25_ln_str(&ln, "veridian-ldd guest: w25pt dtc rc=0"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=6 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25pt fail dtc"
                            " rc=");
            pt_ln_long(&ln, rc);
            w25_ln_str(&ln, " w=");
            pt_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }

    /* --- esr leg: a dead pid refuses ------------------------------
     * child A was reaped above -- PEEKDATA on its pid must
     * answer -ESRCH (the attach check fires before the data
     * pointer is used). */
    rc = w25_ptrace(W25_PTRACE_PEEKDATA, c, (unsigned long)addr,
                    (unsigned long)&wbuf);
    esr_ok = rc == -W25_ESRCH;
    if (esr_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt esr rc=-3"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail esr"
                        " rc=");
        pt_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- epm leg: a non-child refuses ------------------------------
     * pid 2 (kthreadd) is no child of this tracer -- the kernel
     * refuses the seize outright; the honest errno lands
     * verbatim (-EPERM expected). A surprise seize is released
     * again so pid 2 stays untouched. */
    rc = w25_ptrace(W25_PTRACE_ATTACH, 2, 0, 0);
    if (rc == 0)
        w25_ptrace(W25_PTRACE_DETACH, 2, 0, 0); /* leave kthreadd */
    epm_ok = rc == -W25_EPERM;
    if (epm_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt epm rc=-1"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25pt fail epm"
                        " rc=");
        pt_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    ok = tme_ok && pek_ok && pok_ok && grg_ok && cnt_ok &&
         xit_ok && obs_ok && esx_ok && att_ok && stp_ok &&
         rat_ok && dtc_ok && esr_ok && epm_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts; the child
     * verdicts ride their own `w25px` marks. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pt all tme=");
    w25_ln_u32(&ln, (unsigned long)tme_ok);
    w25_ln_str(&ln, " pek=");
    w25_ln_u32(&ln, (unsigned long)pek_ok);
    w25_ln_str(&ln, " pok=");
    w25_ln_u32(&ln, (unsigned long)pok_ok);
    w25_ln_str(&ln, " grg=");
    w25_ln_u32(&ln, (unsigned long)grg_ok);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)xit_ok);
    w25_ln_str(&ln, " obs=");
    w25_ln_u32(&ln, (unsigned long)obs_ok);
    w25_ln_str(&ln, " esx=");
    w25_ln_u32(&ln, (unsigned long)esx_ok);
    w25_ln_str(&ln, " att=");
    w25_ln_u32(&ln, (unsigned long)att_ok);
    w25_ln_str(&ln, " stp=");
    w25_ln_u32(&ln, (unsigned long)stp_ok);
    w25_ln_str(&ln, " rat=");
    w25_ln_u32(&ln, (unsigned long)rat_ok);
    w25_ln_str(&ln, " dtc=");
    w25_ln_u32(&ln, (unsigned long)dtc_ok);
    w25_ln_str(&ln, " esr=");
    w25_ln_u32(&ln, (unsigned long)esr_ok);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)epm_ok);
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
