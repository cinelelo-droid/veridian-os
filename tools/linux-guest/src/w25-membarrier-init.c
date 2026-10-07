/* w25-membarrier-init -- the guest-side membarrier(2) driver
 * for the w25-membarrier lane. Runs as /init inside the packed
 * cpio (the w25 family precedent: a tiny static -nostdlib
 * persona, no busybox). membarrier (syscall nr 324) was never
 * called anywhere in the corpus -- no persona issued the cmd/
 * flags/cpu_id door, so the whole contract sat unmeasured:
 * the QUERY mask (which commands the running kernel
 * advertises), the per-command refusal taxonomy (flags must
 * be zero except on the RSEQ door, cpu_id silently ignored
 * without FLAG_CPU, unknown/negative/multi-bit cmd -EINVAL,
 * the private-expedited family's -EPERM registration gate vs
 * GLOBAL_EXPEDITED's missing gate), the registrations mask
 * readback, and a REAL ordering interaction (a CLONE_VM
 * thread pair's store/load window with the door inside it --
 * measured on the real 6.6 guest, not asserted from a doc).
 * The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   qry   MEMBARRIER_CMD_QUERY: the advertised command mask
 *         (m=) and the cpu_id-ignored contrast (cp= --
 *         QUERY with cpu_id=7 still returns the mask).
 *   ufl   QUERY with flags=1 -> -EINVAL (the flag gate
 *         rejects flags on every command except RSEQ).
 *   unk   an out-of-range cmd (1024) -> -EINVAL, and a
 *         negative cmd (nb=) -> -EINVAL.
 *   mlt   a multi-bit cmd (3) -> -EINVAL: commands are
 *         single-bit values; a bitmask is not a command.
 *   glb   MEMBARRIER_CMD_GLOBAL rc=0, and the cpu_id-ignored
 *         contrast cp= (GLOBAL with cpu_id=7 -> 0).
 *   glf   GLOBAL with flags=1 -> -EINVAL.
 *   gxp   GLOBAL_EXPEDITED UNREGISTERED -> 0: the 6.6
 *         dispatch checks no READY bit on this door (the
 *         -EPERM gate exists only on the private family).
 *   rge   REGISTER_GLOBAL_EXPEDITED -> 0.
 *   gxe   GLOBAL_EXPEDITED post-register -> 0.
 *   pxf   PRIVATE_EXPEDITED with FLAG_CPU -> -EINVAL: the
 *         flag door exists only on the RSEQ command.
 *   pxp   PRIVATE_EXPEDITED unregistered -> -EPERM.
 *   rpe   REGISTER_PRIVATE_EXPEDITED -> 0.
 *   pxe   PRIVATE_EXPEDITED registered -> 0 (UP: the door
 *         returns through the mm_users==1/nr_cpu==1 early
 *         path or the real IPI fan-out -- the rc is the
 *         contract either way).
 *   sxp   PRIVATE_EXPEDITED_SYNC_CORE unregistered -> -EPERM.
 *   rsc   REGISTER_PRIVATE_EXPEDITED_SYNC_CORE -> 0.
 *   sxs   SYNC_CORE registered -> 0 (this door has no
 *         single-CPU early return: it smp_call_function's
 *         ipi_sync_core even on UP -- the one expedited door
 *         that still fires its full path on 1 vCPU).
 *   rqp   PRIVATE_EXPEDITED_RSEQ unregistered -> -EPERM.
 *   rrs   REGISTER_PRIVATE_EXPEDITED_RSEQ -> 0.
 *   rqx   RSEQ registered -> 0.
 *   rqf   RSEQ with flags=3 (FLAG_CPU|bad-bit) -> -EINVAL.
 *   rqc   RSEQ FLAG_CPU cpu_id=0 (self) -> 0, and the bad-cpu
 *         silent no-op bc= (cpu_id 9999 -> 0).
 *   grg   GET_REGISTRATIONS -> 340 (4|16|64|256: the four
 *         REGISTER_* commands this persona issued).
 *   grf   GET_REGISTRATIONS with flags=1 -> -EINVAL.
 *   ord   the ordering litmus: clone a CLONE_VM child, then
 *         128 iterations of {x=0;y=0; arm; x=1;
 *         membarrier(SYNC_CORE); y=1} against the child's
 *         {r1=y; barrier; r2=x} -- the forbidden outcome
 *         r1==1 && r2==0 (y observed but x not) is counted.
 *         it=/forb= record what the guest hardware observed.
 *   cls   teardown: signal the child out, join on the
 *         CLEARTID futex, munmap its stack -- u= counts rc==0
 *         ops.
 *   cnt   the leg ledger: mb= every membarrier call, it=
 *         litmus iterations, thr= children created.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc the
 * syscall returned plus state the persona read back itself
 * (the litmus's forbidden count is the guest hardware's own
 * observation, not a doc's promise). On a 1-vCPU guest the
 * expedited doors' IPI fan-out degenerates (GLOBAL has no
 * IPIs to send; PRIVATE_EXPEDITED early-returns; SYNC_CORE
 * still smp_call_function's the running CPU) -- the rc
 * contract is what the wire proves, and the litmus reports
 * the measured outcome under whatever SMP count the carrier
 * staged. Any failure to mint a stage's own verdict emits
 * `w25mb fail <stage>` verbatim and parks -- `fail` sits
 * between the prefix and the stage name so no census needle
 * can alias it (zero exclusion guards by construction).
 * Wire order is the causal order (the -EPERM probes precede
 * their REGISTER_* counterpart because registration is a
 * one-way mm latch):
 *
 *   ini < qry < ufl < unk < mlt < glb < glf < gxp < rge < gxe
 *   < pxf < pxp < rpe < pxe < sxp < rsc < sxs < rqp < rrs
 *   < rqx < rqf < rqc < grg < grf < ord < cls < cnt < all
 *
 * Every rc verdict was host-probed on 6.8.0-1061-aws under
 * sudo unshare BEFORE the guest run and re-verified against
 * the 6.6 kernel/sched/membarrier.c source (flags=0 gate for
 * every cmd except RSEQ; cpu_id forced -1 without FLAG_CPU;
 * GLOBAL_EXPEDITED's dispatch carries no READY check; the
 * private family checks READY -> -EPERM; FLAG_CPU bad cpu is
 * a silent no-op returning 0; GET_REGISTRATIONS masks the
 * REGISTER_* bits the mm holds).
 *
 * Single-writer COM1 discipline: the ordering child writes
 * only shared words and sys_exit()s -- every mark emits from
 * the main flow after its own rc check. -nostdlib static
 * binary -- the radix-12 payload budget rules glibc statics
 * out, same as the rest of the w25 family.
 */
#include "w25-membarrier-uart.h"

/* The ordering litmus's iteration bound -- enough samples to
 * make a forbidden observation meaningful, cheap enough to
 * run inside the carrier's COM1 byte budget. */
#define W25MB_ITER 128
/* The child's stack arena (private anon mmap, 64 KiB). */
#define W25MB_STACK_LEN 65536

/* Shared litmus words -- CLONE_VM makes them common to the
 * parent and the ordering child. `go` is the two-phase
 * rendezvous: 1 = the parent's store/load window is armed,
 * 0 = the child's read is done. `ctid` rides the clone
 * CHILD_CLEARTID slot for the join. */
static volatile int w25mb_x, w25mb_y, w25mb_r1, w25mb_r2;
static volatile int w25mb_go, w25mb_done, w25mb_ctid, w25mb_ptid;

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits
 * between the prefix and the stage name so the census
 * needles can never alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25mb fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. */
static void hush(struct w25_ln *ln)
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

/* The ordering child: waits for the parent's armed window,
 * samples y then (after a barrier) x, publishes the pair, and
 * releases the rendezvous. The forbidden outcome is r1==1 &&
 * r2==0 -- y observed but the pre-membarrier x store not. It
 * never touches COM1 (single-writer discipline) and exits
 * through sys_exit so CHILD_CLEARTID wakes the join. */
static void w25mb_child(void)
{
    for (;;) {
        int cur;
        while ((cur = w25mb_go) == 0)
            w25_futex((int *)&w25mb_go, W25_FUTEX_WAIT_PRIVATE,
                      cur);
        if (w25mb_done)
            break;
        {
            int a1 = w25mb_y;
            __sync_synchronize();
            w25mb_r1 = a1;
            w25mb_r2 = w25mb_x;
        }
        w25mb_go = 0;
        w25_futex((int *)&w25mb_go, W25_FUTEX_WAKE_PRIVATE, 1);
    }
    w25_exit(0);
}

/* The clone landing pad: the child resumes mid-call on its
 * fresh stack, so it reads no parent-frame local -- it goes
 * straight to the child work and sys_exit()s; it never
 * returns through here. noinline is load-bearing: inlined
 * into w25_main the child path keeps executing the parent's
 * frame-relative code on the new stack and spills above the
 * stack top (the w25fu lane's recorded lesson). */
__attribute__((noinline)) static void w25mb_dispatch(long rc)
{
    if (rc != 0)
        return;
    w25mb_child();
    w25_exit(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    long r, r2, rc_ord = 0;
    int it, forb, u_ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_qry, v_ufl, v_unk, v_mlt, v_glb, v_glf;
    int v_gxp, v_rge, v_gxe, v_pxf, v_pxp, v_rpe, v_pxe;
    int v_sxp, v_rsc, v_sxs, v_rqp, v_rrs, v_rqx, v_rqf;
    int v_rqc, v_grg, v_grf, v_ord, v_cls, v_cnt;
    unsigned long n_mb = 0, thr = 0;
    long stk = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* qry -- MEMBARRIER_CMD_QUERY: the advertised command
     * mask. The 6.6 uapi carries ten commands (QUERY's zero
     * value is not a bit) so the BITMASK literal is 0x3ff
     * = 1023, minus GLOBAL if the kernel booted nohz_full.
     * cp= is the cpu_id-ignored contrast: QUERY takes no
     * flags, and the dispatch forces cpu_id to -1 unless
     * FLAG_CPU is set -- cpu_id=7 is dropped, not checked. */
    r = w25mb_mb(W25MB_CMD_QUERY, 0, 0);
    n_mb++;
    r2 = w25mb_mb(W25MB_CMD_QUERY, 0, 7);
    n_mb++;
    v_qry = (r == 1023 && r2 == 1023);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb qry m=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " cp=");
    w25mb_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_qry);
    w25_ln_flush(&ln);
    if (!v_qry)
        fail(&ln, "qry");

    /* ufl -- QUERY with a flags word: the dispatch's flag
     * gate fires before any command body -> -EINVAL. */
    r = w25mb_mb(W25MB_CMD_QUERY, 1, 0);
    n_mb++;
    v_ufl = (r == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb ufl rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ufl);
    w25_ln_flush(&ln);
    if (!v_ufl)
        fail(&ln, "ufl");

    /* unk -- a cmd beyond GET_REGISTRATIONS' bit (1024) and
     * a negative cmd (nb=): both fall through the dispatch's
     * second switch to its -EINVAL default. */
    r = w25mb_mb(1024, 0, 0);
    n_mb++;
    r2 = w25mb_mb(-1, 0, 0);
    n_mb++;
    v_unk = (r == -W25MB_EINVAL && r2 == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb unk rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " nb=");
    w25mb_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unk);
    w25_ln_flush(&ln);
    if (!v_unk)
        fail(&ln, "unk");

    /* mlt -- a multi-bit cmd word: commands are single-bit
     * values; 3 names no case -> -EINVAL. */
    r = w25mb_mb(3, 0, 0);
    n_mb++;
    v_mlt = (r == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb mlt rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mlt);
    w25_ln_flush(&ln);
    if (!v_mlt)
        fail(&ln, "mlt");

    /* glb -- MEMBARRIER_CMD_GLOBAL: the shared-alias door.
     * rc=0 (nohz_full would re-aim it -EINVAL; this kernel
     * boots full tick). cp= again proves cpu_id is dropped
     * without FLAG_CPU -- GLOBAL with cpu_id=7 is still 0. */
    r = w25mb_mb(W25MB_CMD_GLOBAL, 0, 0);
    n_mb++;
    r2 = w25mb_mb(W25MB_CMD_GLOBAL, 0, 7);
    n_mb++;
    v_glb = (r == 0 && r2 == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb glb rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " cp=");
    w25mb_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_glb);
    w25_ln_flush(&ln);
    if (!v_glb)
        fail(&ln, "glb");

    /* glf -- GLOBAL with a flags word -> -EINVAL. */
    r = w25mb_mb(W25MB_CMD_GLOBAL, 1, 0);
    n_mb++;
    v_glf = (r == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb glf rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_glf);
    w25_ln_flush(&ln);
    if (!v_glf)
        fail(&ln, "glf");

    /* gxp -- GLOBAL_EXPEDITED with NO registration: the 6.6
     * dispatch calls membarrier_global_expedited() with no
     * READY-bit gate at all -- an unregistered caller gets
     * 0, not the man page's -EPERM. The host probe agreed
     * (rc=0 on a busy SMP box). */
    r = w25mb_mb(W25MB_CMD_GEXP, 0, 0);
    n_mb++;
    v_gxp = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb gxp rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gxp);
    w25_ln_flush(&ln);
    if (!v_gxp)
        fail(&ln, "gxp");

    /* rge -- REGISTER_GLOBAL_EXPEDITED: latches the mm's
     * GLOBAL_EXPEDITED|READY state. -> 0. */
    r = w25mb_mb(W25MB_CMD_RGEXP, 0, 0);
    n_mb++;
    v_rge = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rge rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rge);
    w25_ln_flush(&ln);
    if (!v_rge)
        fail(&ln, "rge");

    /* gxe -- GLOBAL_EXPEDITED registered: still 0 (on UP it
     * early-returns; on SMP it IPIs the runqueues carrying
     * GLOBAL_EXPEDITED state). */
    r = w25mb_mb(W25MB_CMD_GEXP, 0, 0);
    n_mb++;
    v_gxe = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb gxe rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gxe);
    w25_ln_flush(&ln);
    if (!v_gxe)
        fail(&ln, "gxe");

    /* pxf -- PRIVATE_EXPEDITED with FLAG_CPU: the flag door
     * exists only on the RSEQ command; any other cmd +
     * nonzero flags is the dispatch's -EINVAL. */
    r = w25mb_mb(W25MB_CMD_PEXP, W25MB_FLAG_CPU, 0);
    n_mb++;
    v_pxf = (r == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb pxf rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pxf);
    w25_ln_flush(&ln);
    if (!v_pxf)
        fail(&ln, "pxf");

    /* pxp -- PRIVATE_EXPEDITED UNREGISTERED: the private
     * family's READY-bit gate refuses -EPERM. */
    r = w25mb_mb(W25MB_CMD_PEXP, 0, 0);
    n_mb++;
    v_pxp = (r == -W25MB_EPERM);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb pxp rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pxp);
    w25_ln_flush(&ln);
    if (!v_pxp)
        fail(&ln, "pxp");

    /* rpe -- REGISTER_PRIVATE_EXPEDITED -> 0. */
    r = w25mb_mb(W25MB_CMD_RPEXP, 0, 0);
    n_mb++;
    v_rpe = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rpe rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rpe);
    w25_ln_flush(&ln);
    if (!v_rpe)
        fail(&ln, "rpe");

    /* pxe -- PRIVATE_EXPEDITED registered -> 0. */
    r = w25mb_mb(W25MB_CMD_PEXP, 0, 0);
    n_mb++;
    v_pxe = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb pxe rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pxe);
    w25_ln_flush(&ln);
    if (!v_pxe)
        fail(&ln, "pxe");

    /* sxp -- SYNC_CORE unregistered -> -EPERM (its own
     * READY bit, independent of the plain private door's). */
    r = w25mb_mb(W25MB_CMD_PSC, 0, 0);
    n_mb++;
    v_sxp = (r == -W25MB_EPERM);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb sxp rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sxp);
    w25_ln_flush(&ln);
    if (!v_sxp)
        fail(&ln, "sxp");

    /* rsc -- REGISTER_PRIVATE_EXPEDITED_SYNC_CORE -> 0. */
    r = w25mb_mb(W25MB_CMD_RPSC, 0, 0);
    n_mb++;
    v_rsc = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rsc rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rsc);
    w25_ln_flush(&ln);
    if (!v_rsc)
        fail(&ln, "rsc");

    /* sxs -- SYNC_CORE registered -> 0. This door has no
     * single-CPU early return in 6.6: it smp_call_function's
     * ipi_sync_core even on UP -- the door the ordering
     * litmus below puts inside its window. */
    r = w25mb_mb(W25MB_CMD_PSC, 0, 0);
    n_mb++;
    v_sxs = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb sxs rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sxs);
    w25_ln_flush(&ln);
    if (!v_sxs)
        fail(&ln, "sxs");

    /* rqp -- PRIVATE_EXPEDITED_RSEQ unregistered -> -EPERM. */
    r = w25mb_mb(W25MB_CMD_RSEQ, 0, 0);
    n_mb++;
    v_rqp = (r == -W25MB_EPERM);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rqp rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rqp);
    w25_ln_flush(&ln);
    if (!v_rqp)
        fail(&ln, "rqp");

    /* rrs -- REGISTER_PRIVATE_EXPEDITED_RSEQ -> 0. */
    r = w25mb_mb(W25MB_CMD_RRSEQ, 0, 0);
    n_mb++;
    v_rrs = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rrs rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rrs);
    w25_ln_flush(&ln);
    if (!v_rrs)
        fail(&ln, "rrs");

    /* rqx -- RSEQ registered -> 0. */
    r = w25mb_mb(W25MB_CMD_RSEQ, 0, 0);
    n_mb++;
    v_rqx = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rqx rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rqx);
    w25_ln_flush(&ln);
    if (!v_rqx)
        fail(&ln, "rqx");

    /* rqf -- RSEQ with flags=3 (FLAG_CPU|bad-bit): the one
     * door that accepts a flags word still masks it to
     * FLAG_CPU only -> -EINVAL. */
    r = w25mb_mb(W25MB_CMD_RSEQ, 3, 0);
    n_mb++;
    v_rqf = (r == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rqf rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rqf);
    w25_ln_flush(&ln);
    if (!v_rqf)
        fail(&ln, "rqf");

    /* rqc -- RSEQ FLAG_CPU: cpu_id=0 (self) -> 0, and
     * cpu_id=9999 (>= nr_cpu_ids, or offline) is a silent
     * no-op -> 0, not -EINVAL. The observed bc=0 lands on
     * the dispatch's single-mm early return (both calls
     * precede the ord clone, so mm_users==1) before
     * cpu_id is consulted -- the cpu_id no-op path is
     * real in the 6.6 dispatch but unexercised here. */
    r = w25mb_mb(W25MB_CMD_RSEQ, W25MB_FLAG_CPU, 0);
    n_mb++;
    r2 = w25mb_mb(W25MB_CMD_RSEQ, W25MB_FLAG_CPU, 9999);
    n_mb++;
    v_rqc = (r == 0 && r2 == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb rqc rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " bc=");
    w25mb_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rqc);
    w25_ln_flush(&ln);
    if (!v_rqc)
        fail(&ln, "rqc");

    /* grg -- GET_REGISTRATIONS: the mask of REGISTER_*
     * commands this mm holds -- this persona issued all
     * four (4|16|64|256 = 340). */
    r = w25mb_mb(W25MB_CMD_GETREG, 0, 0);
    n_mb++;
    v_grg = (r == 340);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb grg rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_grg);
    w25_ln_flush(&ln);
    if (!v_grg)
        fail(&ln, "grg");

    /* grf -- GET_REGISTRATIONS with a flags word -> -EINVAL. */
    r = w25mb_mb(W25MB_CMD_GETREG, 1, 0);
    n_mb++;
    v_grf = (r == -W25MB_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb grf rc=");
    w25mb_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_grf);
    w25_ln_flush(&ln);
    if (!v_grf)
        fail(&ln, "grf");

    /* ord -- the ordering litmus. The kernel-doc scenario:
     * CPU0 stores x, issues membarrier, stores y; CPU1 loads
     * y then x -- BUG is r1==1 && r2==0 (y observed, x not).
     * The child rides CLONE_VM so the pair shares the mm the
     * private doors register on. SYNC_CORE is the door inside
     * the window: the one expedited command with no UP early
     * return -- it smp_call_function's ipi_sync_core even on
     * a single-CPU guest, so the measured window always
     * carries a real kernel-side serialization, and on SMP
     * it IPIs the runqueues running this mm. it=/forb= are
     * the guest hardware's own observation. */
    forb = 0;
    w25mb_go = 0;
    w25mb_done = 0;
    w25mb_ptid = -1;
    w25mb_ctid = -1;
    stk = w25_mmap(0, W25MB_STACK_LEN,
                   W25_PROT_READ | W25_PROT_WRITE,
                   W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    if (stk <= 0)
        fail(&ln, "ord");
    rc_ord = w25_clone(W25_CLONE_VM | W25_CLONE_FS |
                       W25_CLONE_FILES | W25_CLONE_SIGHAND |
                       W25_CLONE_SYSVSEM | W25_CLONE_THREAD |
                       W25_CLONE_PARENT_SETTID |
                       W25_CLONE_CHILD_CLEARTID,
                       (unsigned long)stk + W25MB_STACK_LEN,
                       (int *)&w25mb_ptid, (int *)&w25mb_ctid,
                       (void *)0);
    w25mb_dispatch(rc_ord);
    /* Publish the child's tid into ctid -- CAS on -1 so a
     * child that already exited (ctid already 0 via the
     * kernel's clear) is not re-armed with a stale tid. */
    if (rc_ord > 0)
        (void)__sync_val_compare_and_swap(&w25mb_ctid, -1,
                                          (int)rc_ord);
    thr += rc_ord > 0 ? 1 : 0;
    it = 0;
    if (rc_ord > 0) {
        for (it = 0; it < W25MB_ITER; it++) {
            w25mb_x = 0;
            w25mb_y = 0;
            __sync_synchronize();
            w25mb_go = 1;
            w25_futex((int *)&w25mb_go, W25_FUTEX_WAKE_PRIVATE, 1);
            w25mb_x = 1;
            r = w25mb_mb(W25MB_CMD_PSC, 0, 0);
            n_mb++;
            w25mb_y = 1;
            while (w25mb_go == 1)
                w25_futex((int *)&w25mb_go,
                          W25_FUTEX_WAIT_PRIVATE, 1);
            if (w25mb_r1 == 1 && w25mb_r2 == 0)
                forb++;
        }
    }
    v_ord = (rc_ord > 0 && it == W25MB_ITER && forb == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb ord crt=");
    w25mb_i64(&ln, rc_ord);
    w25_ln_str(&ln, " it=");
    w25_ln_u32(&ln, (unsigned long)it);
    w25_ln_str(&ln, " forb=");
    w25_ln_u32(&ln, (unsigned long)forb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ord);
    w25_ln_flush(&ln);
    if (!v_ord)
        fail(&ln, "ord");

    /* cls -- teardown: signal the child out through the
     * rendezvous, join on the CLEARTID slot (the kernel's
     * exit-side clear+wake keys on the shared mm, so the
     * wait rides FUTEX_WAIT shared), and munmap the stack. */
    u_ok = 0;
    w25mb_done = 1;
    __sync_synchronize();
    w25mb_go = 1;
    u_ok += (w25_futex((int *)&w25mb_go, W25_FUTEX_WAKE_PRIVATE,
                       1) >= 0);
    for (;;) {
        int cur = w25mb_ctid;
        if (cur == 0)
            break;
        w25_futex((int *)&w25mb_ctid, W25_FUTEX_WAIT, cur);
    }
    u_ok += (w25mb_ctid == 0);
    u_ok += (w25_munmap((unsigned long)stk, W25MB_STACK_LEN) == 0);
    v_cls = (u_ok == 3);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: every membarrier call (fixed
     * doors plus the 128 litmus calls), the litmus
     * iterations, the created thread. The rendezvous's futex
     * sleeps are scheduler-paced and deliberately uncounted
     * -- only fixed-count doors bind. */
    v_cnt = (n_mb == (unsigned long)(27 + W25MB_ITER) &&
             it == W25MB_ITER && thr == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25mb cnt mb=");
    w25_ln_u32(&ln, n_mb);
    w25_ln_str(&ln, " it=");
    w25_ln_u32(&ln, (unsigned long)it);
    w25_ln_str(&ln, " thr=");
    w25_ln_u32(&ln, thr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate re-print of every per-stage
     * verdict, then park. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mb all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " qry=");
    w25_ln_u32(&ln, (unsigned long)v_qry);
    w25_ln_str(&ln, " ufl=");
    w25_ln_u32(&ln, (unsigned long)v_ufl);
    w25_ln_str(&ln, " unk=");
    w25_ln_u32(&ln, (unsigned long)v_unk);
    w25_ln_str(&ln, " mlt=");
    w25_ln_u32(&ln, (unsigned long)v_mlt);
    w25_ln_str(&ln, " glb=");
    w25_ln_u32(&ln, (unsigned long)v_glb);
    w25_ln_str(&ln, " glf=");
    w25_ln_u32(&ln, (unsigned long)v_glf);
    w25_ln_str(&ln, " gxp=");
    w25_ln_u32(&ln, (unsigned long)v_gxp);
    w25_ln_str(&ln, " rge=");
    w25_ln_u32(&ln, (unsigned long)v_rge);
    w25_ln_str(&ln, " gxe=");
    w25_ln_u32(&ln, (unsigned long)v_gxe);
    w25_ln_str(&ln, " pxf=");
    w25_ln_u32(&ln, (unsigned long)v_pxf);
    w25_ln_str(&ln, " pxp=");
    w25_ln_u32(&ln, (unsigned long)v_pxp);
    w25_ln_str(&ln, " rpe=");
    w25_ln_u32(&ln, (unsigned long)v_rpe);
    w25_ln_str(&ln, " pxe=");
    w25_ln_u32(&ln, (unsigned long)v_pxe);
    w25_ln_str(&ln, " sxp=");
    w25_ln_u32(&ln, (unsigned long)v_sxp);
    w25_ln_str(&ln, " rsc=");
    w25_ln_u32(&ln, (unsigned long)v_rsc);
    w25_ln_str(&ln, " sxs=");
    w25_ln_u32(&ln, (unsigned long)v_sxs);
    w25_ln_str(&ln, " rqp=");
    w25_ln_u32(&ln, (unsigned long)v_rqp);
    w25_ln_str(&ln, " rrs=");
    w25_ln_u32(&ln, (unsigned long)v_rrs);
    w25_ln_str(&ln, " rqx=");
    w25_ln_u32(&ln, (unsigned long)v_rqx);
    w25_ln_str(&ln, " rqf=");
    w25_ln_u32(&ln, (unsigned long)v_rqf);
    w25_ln_str(&ln, " rqc=");
    w25_ln_u32(&ln, (unsigned long)v_rqc);
    w25_ln_str(&ln, " grg=");
    w25_ln_u32(&ln, (unsigned long)v_grg);
    w25_ln_str(&ln, " grf=");
    w25_ln_u32(&ln, (unsigned long)v_grf);
    w25_ln_str(&ln, " ord=");
    w25_ln_u32(&ln, (unsigned long)v_ord);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, 1);
    w25_ln_flush(&ln);

    park();
}

/* _start: /init entry -- the kernel jumps here with no libc. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
