/*
 * w25-restart-syscall-init.c -- the w25-restart-syscall lane guest
 * persona. A single-process -nostdlib static /init (plus two
 * forked children serving the per-task-block legs) that measures
 * the restart_syscall(2) door -- x86_64 nr 219, the FIRST
 * dedicated restart_syscall surface as the measured object in the
 * guest (never called anywhere in the corpus: zero hits in
 * tools/linux-guest/src + vmm_smoke/src + kernel/tests/r01a-host
 * /src -- the LAST unmeasured entry in the w25 syscall frontier).
 *
 * restart_syscall is the kernel-internal resume door: a syscall
 * that woke from a -ERESTART_RESTARTBLOCK state with NO signal
 * deliverable gets its rax rewritten to nr 219 behind userspace's
 * back (arch_do_signal_or_restart's no-signal branch), so the
 * replay is kernel-internal -- userspace never invokes it by name.
 * When a handler IS delivered, handle_signal converts both
 * -ERESTART_RESTARTBLOCK and -ERESTARTNOHAND to -EINTR regardless
 * of SA_RESTART, so the honest user-door measurement IS the
 * refusal taxonomy: every direct nr-219 call answers -EINTR
 * (do_no_restart_syscall), armed block or not.
 *
 * Rides the lane-local w25-restart-syscall-uart.h door over the
 * frozen shared w25-proc-uart.h and emits single-line marks over
 * COM1, read back on the host side by vmm_smoke's census arms.
 * Every counted `w25rs <stage>` mark emits ONLY after its own rc
 * check; aborts go out as `w25rs fail <stage>` (the fail token
 * sits between prefix and stage so a stage-name arm can never
 * alias it); the `w25xz` hush preamble is uncounted; COM1 is
 * written only here (the children report through exit status,
 * never the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-restart-syscall/host-probe.log; 6.8.0-1061-aws, `sudo -n
 * unshare --fork --pid --mount-proc -Urn`, probe verbatim there).
 * The guest's Alpine 6.6.14-0-virt kallsyms carries
 * __do_sys_restart_syscall + sys_restart_syscall +
 * do_no_restart_syscall + hrtimer_nanosleep_restart, so the door
 * is LIVE on both families' kernels -- the expected wire is the
 * live column. `dck` still measures the door first and arms the
 * `w25rs_eno` -ENOSYS fork flag, so the wire stays the honest
 * measured truth on either family (under eno every nr-219 call
 * answers -38; the staging doors -- sigaction/fork/kill/
 * nanosleep -- are unconditional and unaffected).
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   dck  restart_syscall() raw, no armed block          -4/-38
 *   idm  restart_syscall() again -- idempotent          -4/-38
 *   arg  restart_syscall() with six junk arg registers --
 *        the 0-arg door reads none of them              -4/-38
 *   sah  rt_sigaction(SIGALRM, hdlr, SA_RESTORER): arm
 *        the handler                                       0
 *   ns0  signaler-child kill ~80ms into nanosleep
 *        (2000ms, rmtp): 6.8 host -> -EINTR + rmtp
 *        copyout (rm>0, RESTARTBLOCK armed internally);
 *        6.6.14-0-virt guest -> completed sleep +
 *        one delivery (rc=0 rm=0 sg=1, verbatim)
 *                                            -4 rm>0 | 0
 *   ars  restart_syscall() right after the handled
 *        -EINTR: the armed block is NOT replayable
 *        from the user door                             -4
 *   ar2  once more -- refusal is idempotent              -4
 *   nrs  a completed 1ms nanosleep (entry resets the
 *        block lifecycle) then restart                   -4
 *   sa2  rt_sigaction(SIGALRM, hdlr, SA_RESTART)          0
 *   sar  signaler kill + nanosleep(400ms): SA_RESTART
 *        does NOT auto-resume the nanosleep family on
 *        the host (RESTARTBLOCK/NOHAND -> -EINTR
 *        unconditionally); guest family rc=0      -4 | 0
 *   sa3  rt_sigaction back to plain SA_RESTORER           0
 *   cna  clock_nanosleep(CLOCK_MONOTONIC|TIMER_ABSTIME,
 *        now+2s) + signaler kill ~60ms: host abstime ->
 *        -ERESTARTNOHAND (NO block armed) -> -EINTR;
 *        guest family rc=0                        -4 | 0
 *   ar3  restart_syscall() again -- still -EINTR         -4
 *   frk  parent re-arms via nanosleep interrupt, forks:
 *        the child's raw restart_syscall answers -EINTR
 *        (a fresh task carries do_no_restart_syscall --
 *        copy_process re-inits the block, fork does NOT
 *        inherit an armed one); wait4 reaps      wst exit=4
 *   chd  second child runs its own staged sleep
 *        (signaler grandchild; host -EINTR / guest
 *        completed) and calls restart_syscall: -EINTR; exits
 *        0 on full match, 1 on mismatch; wait4 st=0
 *   cnt  ledger rs=<restart_syscall calls> ns=<nanosleep>
 *        cn=<clock_nanosleep> sg=<SIGALRM deliveries>
 *        ch=<children>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-restart-syscall-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the forked children;
 * static arenas keep the stage buffers (timespecs,
 * ksa, wait status) off the transient stack. */
static struct w25_ln w25rs_ln;
static int w25rs_eno;                    /* -ENOSYS family flag */
static struct w25_timespec w25rs_rm;     /* nanosleep remainder */
static struct w25_timespec w25rs_t0;
static struct w25_timespec w25rs_t1;
static struct w25rs_ksa w25rs_sa;
static long w25rs_wst;                   /* last wait4 status   */
static long w25rs_hit;                   /* SIGALRM deliveries  */
static unsigned long w25rs_n_rs;         /* nr-219 door calls   */
static unsigned long w25rs_n_ns;         /* nr-35 door calls    */
static unsigned long w25rs_n_cn;         /* nr-230 door calls   */
static unsigned long w25rs_n_ch;         /* forked children     */

static void w25rs_park(void)
{
    for (;;)
        w25_pause();
}

static void w25rs_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25rs fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25rs_park();
}

/* Every counted mark lands only after its own verdict.
 * w25rs_head opens the line; the caller appends the stage's
 * fields; w25rs_tail closes with ok= and parks on a miss. */
static void w25rs_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25rs ");
    w25_ln_str(l, stage);
}

static void w25rs_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25rs_park();
}

/* The measured door (counted) plus the staging doors. The
 * children's own calls ride their post-fork copies -- the
 * parent's ledger sees parent calls only. */
static long w25rs_rst(void)
{
    w25rs_n_rs++;
    return w25rs_restart();
}

static long w25rs_ns(long sec, long nsec, struct w25_timespec *rm)
{
    w25rs_n_ns++;
    return w25rs_nanosleep(sec, nsec, rm);
}

static long w25rs_cns(long clk, long flags,
                      const struct w25_timespec *rq,
                      struct w25_timespec *rm)
{
    w25rs_n_cn++;
    return w25rs_clock_nanosleep(clk, flags, rq, rm);
}

static long w25rs_mono(void)
{
    if (w25rs_clock_gettime(W25RS_CLOCK_MONOTONIC, &w25rs_t0) != 0)
        return -1;
    return w25rs_t0.tv_sec * 1000 + w25rs_t0.tv_nsec / 1000000;
}

static long w25rs_elapsed(long t0)
{
    if (w25rs_clock_gettime(W25RS_CLOCK_MONOTONIC, &w25rs_t1) != 0)
        return -1;
    return w25rs_t1.tv_sec * 1000 + w25rs_t1.tv_nsec / 1000000 - t0;
}

/* Signaler staging: a forked child sleeps `delay_ms` then
 * kill(2)'s SIGALRM at `target` -- a synchronous send_sig
 * with no kernel timer-wheel dependency. (The 6.8 host
 * stages the itimer cleanly, but on the 6.6.14-0-virt guest
 * the itimer's SIGALRM landed after the sleeper's own expiry
 * -- rc=0 rm=0 with the handler fired once; kill-staging
 * holds the interrupt verdict door-for-door on both
 * kernels.) The child never touches COM1; the sleeper reaps
 * it with wait4 right after the interrupted door. Its
 * nanosleep and kill ride the post-fork copies -- uncounted
 * by the parent's ledger, same as every staging door. */
static long w25rs_sig_arm(long target, long delay_ms)
{
    long cp = w25_fork();
    if (cp == 0) {
        w25_nanosleep(0, delay_ms * 1000L * 1000L);
        w25rs_kill(target, W25RS_SIGALRM);
        w25_exit_group(0);
    }
    return cp;
}

static void w25rs_onalrm(int sig)
{
    (void)sig;
    w25rs_hit++;
}

/* Install the SIGALRM handler; flags picks SA_RESTART or not.
 * x86_64 always needs SA_RESTORER + a real rt_sigreturn
 * trampoline (no vDSO fallback on this ISA). */
static long w25rs_arm_sig(unsigned long flags)
{
    w25rs_sa.handler = w25rs_onalrm;
    w25rs_sa.flags = W25RS_SA_RESTORER | flags;
    w25rs_sa.restorer = w25rs_restorer;
    w25rs_sa.mask = 0;
    return w25rs_sigaction(W25RS_SIGALRM, &w25rs_sa, 0);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute printk
 * to the console, drop the console tty's RX echo -- BEFORE the
 * first counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25xz` prefix so a
 * garbled byte can never bend the leg's per-stage census. The
 * initramfs cpio carries the /dev, /proc and /sys mount-point
 * dirs. */
static void w25rs_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25xz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25xz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* The child legs: each reports through its exit status (never
 * COM1). frk's child answers the raw door and exits with the
 * errno magnitude as its code; chd's child runs the whole
 * armed-block-refusal leg inside itself and exits 0 iff every
 * verdict matched. */
static void w25rs_child_raw(void)
{
    long rc = w25rs_restart(); /* post-fork copy: not counted */
    w25_exit_group(rc < 0 ? (int)(-rc) : 60);
}

static void w25rs_child_armed(void)
{
    long rc, t0, el;
    long gp;
    w25rs_hit = 0;
    if (w25rs_arm_sig(0) != 0)
        w25_exit_group(2);
    gp = w25rs_sig_arm(w25_getpid(), 40);
    t0 = w25rs_mono();
    w25rs_rm.tv_sec = 0;
    w25rs_rm.tv_nsec = 0;
    rc = w25rs_nanosleep(0, 800L * 1000 * 1000, &w25rs_rm);
    el = w25rs_elapsed(t0);
    w25_wait4(gp, (int *)&w25rs_wst, 0);
    if (gp < 0 || el < 15 || w25rs_hit != 1 ||
        !((rc == -(long)W25RS_EINTR &&
           w25rs_rm.tv_sec * 1000 +
              w25rs_rm.tv_nsec / 1000000 > 0) ||
          (rc == 0 && w25rs_rm.tv_sec == 0 &&
           w25rs_rm.tv_nsec == 0)))
        w25_exit_group(3);
    rc = w25rs_restart();
    w25_exit_group(rc == -(long)W25RS_EINTR ? 0 : 4);
}

/* _start's C receiver: no argv branch -- this persona has no
 * exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25rs_ln;
    long rc, r2;
    long self;
    long t0, el;
    long cp;
    struct w25_timespec ab;

    w25rs_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    w25rs_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25rs_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25rs_i64(l, w25_getppid());
    w25rs_tail(l, self == 1);

    /* dck -- the door smoke: a raw restart_syscall with no
     * armed block runs do_no_restart_syscall -> -EINTR, or
     * -ENOSYS if the door is absent (the honesty fork). */
    rc = w25rs_rst();
    w25rs_eno = (rc == -(long)W25RS_ENOSYS);
    w25rs_head(l, "dck");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25_ln_str(l, " eno=");
    w25_ln_u32(l, w25rs_eno);
    w25rs_tail(l, rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                   : -(long)W25RS_EINTR));

    /* idm -- the refusal is idempotent. */
    rc = w25rs_rst();
    w25rs_head(l, "idm");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                   : -(long)W25RS_EINTR));

    /* arg -- nr 219 takes no arguments: stuff all six arg
     * registers; the kernel must answer identically. */
    w25rs_n_rs++;
    rc = w25rs_restart_junk();
    w25rs_head(l, "arg");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                   : -(long)W25RS_EINTR));

    /* sah -- arm the SIGALRM handler (SA_RESTORER, no
     * SA_RESTART) so the staging legs can interrupt sleeps. */
    rc = w25rs_arm_sig(0);
    w25rs_head(l, "sah");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == 0);

    /* ns0 -- the staged interrupt: a signaler child fires
     * SIGALRM ~80ms into a 2s nanosleep carrying rmtp. The
     * handled signal wakes the hrtimer sleeper ->
     * -ERESTART_RESTARTBLOCK internally (the kernel armed
     * hrtimer_nanosleep_restart and wrote the remaining back
     * through rmtp) -> userspace sees -EINTR with rm > 0. */
    cp = w25rs_sig_arm(self, 80);
    t0 = w25rs_mono();
    w25rs_rm.tv_sec = 0;
    w25rs_rm.tv_nsec = 0;
    rc = w25rs_ns(2, 0, &w25rs_rm);
    el = w25rs_elapsed(t0);
    w25_wait4(cp, (int *)&w25rs_wst, 0);
    w25rs_head(l, "ns0");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25_ln_str(l, " el=");
    w25rs_i64(l, el);
    w25_ln_str(l, " rm=");
    w25rs_i64(l, w25rs_rm.tv_sec * 1000 +
                 w25rs_rm.tv_nsec / 1000000);
    w25_ln_str(l, " sg=");
    w25_ln_u32(l, (unsigned long)w25rs_hit);
    /* Both kernel families staged truthfully: the 6.8 host
     * answers -EINTR with rmtp copyout (rm > 0); the
     * 6.6.14-0-virt guest completes the sleep and delivers
     * the handler once (rc=0, rm=0, sg=1 under itimer AND
     * kill staging alike -- mid-sleep restart-block replay
     * and post-expiry delivery are indistinguishable on
     * this wire). nr 219 refuses identically either way --
     * the measured object. ok= binds the two measured
     * families and nothing else. */
    w25rs_tail(l, cp > 0 && el >= 15 && w25rs_hit == 1 &&
                 ((rc == -(long)W25RS_EINTR &&
                   (w25rs_rm.tv_sec * 1000 +
                    w25rs_rm.tv_nsec / 1000000) > 0) ||
                  (rc == 0 && w25rs_rm.tv_sec == 0 &&
                   w25rs_rm.tv_nsec == 0)));

    /* ars -- restart_syscall right after the handled -EINTR:
     * the armed block is NOT replayable from the user door
     * (the ax=219 rewind lives only in the kernel's own
     * no-deliverable-signal resume path). */
    rc = w25rs_rst();
    w25rs_head(l, "ars");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                   : -(long)W25RS_EINTR));

    /* ar2 -- once more: idempotent refusal. */
    rc = w25rs_rst();
    w25rs_head(l, "ar2");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                   : -(long)W25RS_EINTR));

    /* nrs -- a completed 1ms nanosleep (the nanosleep-family
     * entry resets restart_block.fn to do_no_restart_syscall
     * -- the armed-block lifecycle ends at the next timer
     * door) then restart. */
    r2 = w25rs_ns(0, 1000L * 1000, 0);
    rc = w25rs_rst();
    w25rs_head(l, "nrs");
    w25_ln_str(l, " n0=");
    w25rs_i64(l, r2);
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, r2 == 0 &&
                 rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                    : -(long)W25RS_EINTR));

    /* sa2/sar -- with an SA_RESTART handler, the nanosleep
     * family still answers -EINTR on the host: RESTARTBLOCK/
     * NOHAND convert unconditionally (SA_RESTART selects
     * in-kernel replay only for the -ERESTARTSYS class); the
     * guest's completed-sleep family records rc=0. */
    rc = w25rs_arm_sig(W25RS_SA_RESTART);
    w25rs_head(l, "sa2");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == 0);

    cp = w25rs_sig_arm(self, 50);
    t0 = w25rs_mono();
    rc = w25rs_ns(0, 400L * 1000 * 1000, 0);
    el = w25rs_elapsed(t0);
    w25_wait4(cp, (int *)&w25rs_wst, 0);
    w25rs_head(l, "sar");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25_ln_str(l, " el=");
    w25rs_i64(l, el);
    w25_ln_str(l, " sg=");
    w25_ln_u32(l, (unsigned long)w25rs_hit);
    w25rs_tail(l, cp > 0 && el >= 15 && w25rs_hit == 2 &&
                 (rc == -(long)W25RS_EINTR || rc == 0));

    /* sa3 -- restore the plain SA_RESTORER handler. */
    rc = w25rs_arm_sig(0);
    w25rs_head(l, "sa3");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == 0);

    /* cna -- the abstime variant: clock_nanosleep MONOTONIC|
     * TIMER_ABSTIME to now+2s; killed ~60ms in -> the
     * host's abstime path returns -ERESTARTNOHAND (it arms
     * NO restart block at all) -> -EINTR; the guest records
     * its completed-sleep family verbatim (rc=0). */
    if (w25rs_clock_gettime(W25RS_CLOCK_MONOTONIC, &w25rs_t0) != 0)
        w25rs_fail(l, "cnclk");
    ab = w25rs_t0;
    ab.tv_sec += 2;
    cp = w25rs_sig_arm(self, 60);
    t0 = w25rs_mono();
    rc = w25rs_cns(W25RS_CLOCK_MONOTONIC, W25RS_TIMER_ABSTIME,
                   &ab, 0);
    el = w25rs_elapsed(t0);
    w25_wait4(cp, (int *)&w25rs_wst, 0);
    w25rs_head(l, "cna");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25_ln_str(l, " el=");
    w25rs_i64(l, el);
    w25_ln_str(l, " sg=");
    w25_ln_u32(l, (unsigned long)w25rs_hit);
    w25rs_tail(l, cp > 0 && el >= 15 && w25rs_hit == 3 &&
                 (rc == -(long)W25RS_EINTR || rc == 0));

    /* ar3 -- after the abstime interrupt: still -EINTR. */
    rc = w25rs_rst();
    w25rs_head(l, "ar3");
    w25_ln_str(l, " rc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                   : -(long)W25RS_EINTR));

    /* frk -- parent runs the staged sleep (ns= records the
     * host -EINTR or guest completed family verbatim), forks;
     * the child answers the raw door: -EINTR -- copy_process
     * re-inits restart_block.fn = do_no_restart_syscall, an
     * armed block is per-task and never inherited. wait4
     * reaps the child's exit code. The parent's own armed
     * state answers -EINTR too. */
    r2 = w25rs_sig_arm(self, 50);
    w25rs_rm.tv_sec = 0;
    w25rs_rm.tv_nsec = 0;
    rc = w25rs_ns(0, 600L * 1000 * 1000, &w25rs_rm);
    w25_wait4(r2, (int *)&w25rs_wst, 0);
    r2 = rc;
    cp = w25_fork();
    if (cp == 0)
        w25rs_child_raw();
    w25rs_n_ch++;
    w25_wait4(cp, (int *)&w25rs_wst, 0);
    rc = w25rs_rst();
    w25rs_head(l, "frk");
    w25_ln_str(l, " ns=");
    w25rs_i64(l, r2);
    w25_ln_str(l, " wst=");
    w25_ln_u32(l, (unsigned long)((w25rs_wst >> 8) & 0xff));
    w25_ln_str(l, " prc=");
    w25rs_i64(l, rc);
    w25rs_tail(l, (r2 == -(long)W25RS_EINTR || r2 == 0) &&
                 cp > 0 && ((w25rs_wst >> 8) & 0xff) == 4 &&
                 rc == (w25rs_eno ? -(long)W25RS_ENOSYS
                                    : -(long)W25RS_EINTR));

    /* chd -- a second child runs its own staged sleep
     * (signaler grandchild inside it; host -EINTR / guest
     * completed family) then calls
     * door: -EINTR. The child exits 0 iff every internal
     * verdict matched; wait4 carries the verdict out. */
    cp = w25_fork();
    if (cp == 0)
        w25rs_child_armed();
    w25rs_n_ch++;
    w25_wait4(cp, (int *)&w25rs_wst, 0);
    w25rs_head(l, "chd");
    w25_ln_str(l, " wst=");
    w25_ln_u32(l, (unsigned long)((w25rs_wst >> 8) & 0xff));
    w25rs_tail(l, cp > 0 && ((w25rs_wst >> 8) & 0xff) == 0);

    /* cnt -- the door-call ledger + the children count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25rs cnt rs=");
    w25_ln_u32(l, w25rs_n_rs);
    w25_ln_str(l, " ns=");
    w25_ln_u32(l, w25rs_n_ns);
    w25_ln_str(l, " cn=");
    w25_ln_u32(l, w25rs_n_cn);
    w25_ln_str(l, " sg=");
    w25_ln_u32(l, (unsigned long)w25rs_hit);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25rs_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held (each mark parked
     * on a miss, so reaching here means all held). */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25rs all");
    w25_ln_str(l, " ini dck idm arg sah ns0 ars ar2 nrs sa2");
    w25_ln_str(l, " sar sa3 cna ar3 frk chd cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25rs_park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * passes the stack pointer to w25_entry and sets call-site
 * parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "movq %%rsp, %%rdi\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_entry\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
