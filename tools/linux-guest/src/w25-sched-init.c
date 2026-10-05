/* w25-sched-init.c -- the w25-sched persona: a -nostdlib
 * static /init that self-drives the first POSIX scheduling
 * leg end-to-end inside the LDD guest and marks each stage on
 * COM1 under `veridian-ldd guest: w25sd ...` (the yield child
 * emits its own counted `w25sy yld` line through the go/ack
 * pipe gate; the vmm_smoke census counts one line per stage).
 * The chain:
 *
 *   ini   pid/ppid stamp -- the persona runs as pid 1.
 *   gsc   sched_getscheduler(0) -> the boot policy verbatim
 *         (SCHED_OTHER=0 is the expected answer).
 *   gpm   sched_getparam(0) -> rc + sched_priority verbatim
 *         (0 while OTHER holds).
 *   bnd   sched_get_priority_max/min over OTHER+FIFO+RR ->
 *         six bounds verbatim (0/0, 99/1, 99/1).
 *   yld   sched_yield() -> rc verbatim (0).
 *   kid   fork a child. The parent marks the fork return,
 *         then pipes the go byte; the child yield-loops 8
 *         times, emits ONE `w25sy yld n= bad=` line on COM1
 *         (the gate keeps it a single-writer stream), writes
 *         the ack byte ('a' clean / 'f' a bad yield rc) and
 *         exits 7. The parent blocks on the ack read so the
 *         child's line lands between `kid` and `xit`.
 *   xit   wait4 reaps the child: st verbatim + xst + the ack
 *         byte -- the child's own yield verdict rides inside
 *         the parent's reap verdict.
 *   aff   sched_getaffinity(0, 128, &mask) -> rc (bytes the
 *         kernel copied) + first word hex + popcount --
 *         cpu0 set at minimum, whatever else the booted cpuset
 *         honestly holds.
 *   anr   sched_setaffinity(0, {cpu0}) -> rc, then
 *         getaffinity read-back: the narrowed mask round-trips
 *         through the kernel's own copy-out.
 *   ars   sched_setaffinity back to the aff-recorded mask ->
 *         rc, then getaffinity verifies the restore.
 *   sst   sched_setscheduler(0, SCHED_FIFO, {1}) -> rc
 *         verbatim, then getscheduler: under pid-1's
 *         CAP_SYS_NICE the flip should land (rc=0 pol=1); a
 *         refusal is equally honest (rc<0 pol=0). Either
 *         consistent pair is the evidence; an inconsistent
 *         pair is a fail mark.
 *   prm   sched_setparam(0, {req}) -> rc, then getparam
 *         read-back: req=7 under a live FIFO flip (nonzero rt
 *         priority legal only there), req=0 under OTHER.
 *   rst   sched_setscheduler(0, SCHED_OTHER, {0}) -> rc, then
 *         getscheduler -> pol=0: the policy door restored to
 *         the boot state.
 *   npr   getpriority(PRIO_PROCESS,0) -> the raw 20-nice
 *         return verbatim (20 == nice 0), then setpriority(-5)
 *         -> rc verbatim and a second getpriority: under
 *         CAP_SYS_NICE the drop lands (n2=25); a refusal is
 *         equally honest (n2 unchanged).
 *   np2   setpriority(+10) -> rc, then getpriority -> 10:
 *         raising the nice value needs no privilege, so the
 *         round-trip must land verbatim.
 *   nrs   setpriority(0) -> rc, then getpriority -> 20: the
 *         boot nice restored (the -CAP_SYS_NICE-shaped
 *         direction).
 *   rri   sched_rr_get_interval(0, &ts) -> rc + the timespec
 *         verbatim: on 6.6 the fair class answers a real CFS
 *         slice for OTHER (get_rr_interval_fair); a refusal
 *         prints verbatim too.
 *   inv   sched_get_priority_max(9) -> policy >= the uapi
 *         ceiling never names a real class: -EINVAL verbatim.
 *   all   the aggregate verdict line.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25sd <stage>` mark is emitted only after the
 * stage's rc check passed; a failed stage emits
 * `w25sd fail <stage>` instead -- the fail marks carry the
 * observed rc/fields but structurally cannot alias a stage
 * needle, so an abort can never post census=1 and no dead
 * guard exclusions exist.
 *
 * Single-writer COM1: the parent emits every `w25sd` mark;
 * the child's one `w25sy` line is serialized through the
 * go/ack pipe pair (parent writes go, child emits then writes
 * ack, parent blocks on ack) -- the same gate the
 * w25-sysv-shm children use.
 *
 *   ini < gsc < gpm < bnd < yld < kid < (w25sy yld) < xit
 *     < aff < anr < ars < sst < prm < rst < npr < np2 < nrs
 *     < rri < inv < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-rlimit-rusage.
 */
#include "w25-sched-uart.h"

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

/* The yield child: 8 sched_yields, then one counted line and
 * the ack byte. `a` = every yield answered 0; `f` = a bad rc
 * rode the loop (the line carries the count either way). The
 * child never touches COM1 until the parent's go byte releases
 * it -- the go/ack pair is the single-writer serializer. */
static void yield_kid(int go_r, int ack_w)
{
    struct w25_ln ln;
    char ch = 0;
    int bad = 0;
    int n;
    long rc = 0;

    w25_read(go_r, &ch, 1);
    for (n = 0; n < 8; n++) {
        rc = w25_sched_yield();
        if (rc != 0)
            bad++;
    }
    w25_ln_reset(&ln);
    if (bad == 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sy yld n=8"
                        " bad=0 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sy fail yld"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " n=");
        w25_ln_u32(&ln, (unsigned long)n);
        w25_ln_str(&ln, " bad=");
        w25_ln_u32(&ln, (unsigned long)bad);
    }
    w25_ln_flush(&ln);
    ch = bad == 0 ? 'a' : 'f';
    w25_write(ack_w, &ch, 1);
    w25_exit_group(bad == 0 ? 7 : 6);
}

static void zero_cpuset(struct w25_cpuset *m)
{
    int i;
    for (i = 0; i < W25_CPUSET_BYTES; i++)
        m->b[i] = 0;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_cpuset m0, mn, mr;
    static struct w25_sched_param prm0;
    static struct w25_timespec rrts;
    int go[2], ack[2];
    long rc, rc2, w, c, pol, req, got;
    long mxo, mno, mxf, mnf, mxr, mnr;
    long n0, n2, n3, n4;
    int st = 0;
    char ch = 0;
    unsigned long w0;
    int gsc_ok, gpm_ok, bnd_ok, yld_ok, kid_ok, xit_ok;
    int aff_ok, anr_ok, ars_ok, sst_ok, prm_ok, rst_ok;
    int npr_ok, np2_ok, nrs_ok, rri_ok, inv_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini: the pid-1 stamp --------------------------------- */
    w25_ln_str(&ln, "veridian-ldd guest: w25sd ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- gsc leg: the boot policy ------------------------------
     * getscheduler's return IS the policy number, not an rc
     * pair -- the honest answer prints verbatim (SCHED_OTHER=0
     * is the expected boot state; any other defined policy
     * still counts, only a negative errno fails). */
    pol = w25_sched_getscheduler(0);
    gsc_ok = pol >= 0 && pol <= W25_SCHED_DEADLINE;
    if (gsc_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd gsc pol=");
        sd_ln_long(&ln, pol);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail gsc"
                        " rc=");
        sd_ln_long(&ln, pol);
    }
    w25_ln_flush(&ln);
    if (!gsc_ok)
        park(); /* no policy door at all -- the honest bound. */

    /* --- gpm leg: the param read --------------------------------
     * sched_priority under SCHED_OTHER must be 0; under a live
     * RT policy it must sit inside 1..99. The kernel's answer
     * prints verbatim either way. */
    prm0.sched_priority = -9;
    rc = w25_sched_getparam(0, &prm0);
    got = prm0.sched_priority;
    gpm_ok = rc == 0 && (pol == W25_SCHED_OTHER
                        ? got == 0 : (got >= 1 && got <= 99));
    if (gpm_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd gpm rc=0"
                        " pri=");
        sd_ln_long(&ln, got);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail gpm"
                        " rc=");
        sd_ln_long(&ln, rc);
        if (rc == 0) {
            w25_ln_str(&ln, " pri=");
            sd_ln_long(&ln, got);
        }
    }
    w25_ln_flush(&ln);
    if (!gpm_ok)
        park(); /* the param door is dead. */

    /* --- bnd leg: the static priority bounds --------------------
     * get_priority_{max,min} over the three policies the brief
     * names -- OTHER=0..0 and FIFO/RR=1..99 are the canonical
     * uapi answers; all six print verbatim. */
    mxo = w25_sched_prio_max(W25_SCHED_OTHER);
    mno = w25_sched_prio_min(W25_SCHED_OTHER);
    mxf = w25_sched_prio_max(W25_SCHED_FIFO);
    mnf = w25_sched_prio_min(W25_SCHED_FIFO);
    mxr = w25_sched_prio_max(W25_SCHED_RR);
    mnr = w25_sched_prio_min(W25_SCHED_RR);
    bnd_ok = mxo == 0 && mno == 0 && mxf == 99 && mnf == 1
             && mxr == 99 && mnr == 1;
    if (bnd_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd bnd mxo=0"
                        " mno=0 mxf=99 mnf=1 mxr=99 mnr=1"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail bnd"
                        " mxo=");
        sd_ln_long(&ln, mxo);
        w25_ln_str(&ln, " mno=");
        sd_ln_long(&ln, mno);
        w25_ln_str(&ln, " mxf=");
        sd_ln_long(&ln, mxf);
        w25_ln_str(&ln, " mnf=");
        sd_ln_long(&ln, mnf);
        w25_ln_str(&ln, " mxr=");
        sd_ln_long(&ln, mxr);
        w25_ln_str(&ln, " mnr=");
        sd_ln_long(&ln, mnr);
    }
    w25_ln_flush(&ln);
    if (!bnd_ok)
        park(); /* the bounds door lied -- recorded, not claimed. */

    /* --- yld leg: sched_yield() ----------------------------------
     * the only sched door that can never refuse -- rc prints
     * verbatim ahead of the fork so the child's loop has a
     * parent's zero-rc baseline. */
    rc = w25_sched_yield();
    yld_ok = rc == 0;
    if (yld_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd yld rc=0"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail yld"
                        " rc=");
        sd_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    if (!yld_ok)
        park();

    /* --- kid/xit legs: the yielding child -------------------------
     * go/ack pipes gate the child's single COM1 line between
     * the parent's `kid` and `xit` marks (the w25-sysv-shm
     * serializer). The child's clean-verdict byte rides the ack
     * pipe so the parent's reap verdict covers the loop. */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25sd fail pip\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25sd fail frk\n");
        park();
    }
    if (c == 0)
        yield_kid(go[0], ack[1]);
    kid_ok = c > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sd kid pid=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    w25_write(go[1], "g", 1);
    ch = 0;
    rc = w25_read(ack[0], &ch, 1);

    st = 0;
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w == c && (st & 0x7f) == 0);
        int xst = exited ? (int)((st >> 8) & 0xff) : 0;
        xit_ok = exited && xst == 7 && rc == 1 && ch == 'a';
        if (xit_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25sd xit"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=7 ack=a ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25sd fail xit"
                            " rc=");
            sd_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " rd=");
            sd_ln_long(&ln, rc);
            w25_ln_str(&ln, " ack=");
            {
                char cb[2];
                cb[0] = ch ? ch : '?';
                cb[1] = 0;
                w25_ln_str(&ln, cb);
            }
        }
        w25_ln_flush(&ln);
    }
    if (!xit_ok)
        park();

    /* --- aff leg: the boot cpuset ---------------------------------
     * getaffinity's return is the kernel's copy-out size in
     * bytes (cpumask_size()), not a 0/1 -- the byte count, the
     * first mask word, and the popcount all print verbatim.
     * cpu0 must be set at minimum on this uniprocessor boot. */
    zero_cpuset(&m0);
    rc = w25_sched_getaffinity(0, W25_CPUSET_BYTES, &m0);
    w0 = sd_mask_word0(&m0);
    aff_ok = rc > 0 && rc <= W25_CPUSET_BYTES && (w0 & 1) != 0;
    if (aff_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd aff rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " w0=");
        sd_ln_hex64(&ln, w0);
        w25_ln_str(&ln, " n=");
        w25_ln_u32(&ln, sd_mask_pop(&m0));
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail aff"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " w0=");
        sd_ln_hex64(&ln, w0);
    }
    w25_ln_flush(&ln);
    if (!aff_ok)
        park(); /* the affinity door is dead. */

    /* --- anr leg: narrow to cpu0, read back -----------------------
     * the narrowed mask round-trips through the kernel's own
     * copy-out -- on this uniprocessor boot the narrow lands on
     * the boot mask itself, but the door still runs in both
     * directions (and on a multi-AP boot it would carry the
     * real shrunken bits). */
    zero_cpuset(&mn);
    mn.b[0] = 1;
    rc = w25_sched_setaffinity(0, W25_CPUSET_BYTES, &mn);
    zero_cpuset(&mr);
    rc2 = rc == 0
          ? w25_sched_getaffinity(0, W25_CPUSET_BYTES, &mr) : -1;
    {
        unsigned long mw = sd_mask_word0(&mr);
        anr_ok = rc == 0 && rc2 > 0 && (mw & 1) != 0;
        if (anr_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25sd anr"
                            " rc=0 rc2=");
            sd_ln_long(&ln, rc2);
            w25_ln_str(&ln, " w0=");
            sd_ln_hex64(&ln, mw);
            w25_ln_str(&ln, " n=");
            w25_ln_u32(&ln, sd_mask_pop(&mr));
            w25_ln_str(&ln, " ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25sd fail anr"
                            " rc=");
            sd_ln_long(&ln, rc);
            w25_ln_str(&ln, " rc2=");
            sd_ln_long(&ln, rc2);
            w25_ln_str(&ln, " w0=");
            sd_ln_hex64(&ln, mw);
        }
        w25_ln_flush(&ln);
    }
    if (!anr_ok)
        park();

    /* --- ars leg: restore the recorded mask -----------------------
     * the aff-recorded bytes go back through setaffinity and a
     * getaffinity re-read must land on the same word0. */
    rc = w25_sched_setaffinity(0, W25_CPUSET_BYTES, &m0);
    zero_cpuset(&mr);
    rc2 = rc == 0
          ? w25_sched_getaffinity(0, W25_CPUSET_BYTES, &mr) : -1;
    {
        unsigned long mw = sd_mask_word0(&mr);
        ars_ok = rc == 0 && rc2 > 0 && mw == w0;
        if (ars_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25sd ars"
                            " rc=0 rc2=");
            sd_ln_long(&ln, rc2);
            w25_ln_str(&ln, " w0=");
            sd_ln_hex64(&ln, mw);
            w25_ln_str(&ln, " ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25sd fail ars"
                            " rc=");
            sd_ln_long(&ln, rc);
            w25_ln_str(&ln, " rc2=");
            sd_ln_long(&ln, rc2);
            w25_ln_str(&ln, " w0=");
            sd_ln_hex64(&ln, mw);
        }
        w25_ln_flush(&ln);
    }
    if (!ars_ok)
        park();

    /* --- sst leg: the RT flip --------------------------------------
     * sched_setscheduler(0, SCHED_FIFO, {1}): under pid-1's
     * CAP_SYS_NICE the flip should land; a refusal is equally
     * honest evidence about the guest's credential model. The
     * getscheduler read-back decides which truth posted --
     * either consistent pair counts; an inconsistent pair is
     * a fail mark. */
    prm0.sched_priority = 1;
    rc = w25_sched_setscheduler(0, W25_SCHED_FIFO, &prm0);
    pol = w25_sched_getscheduler(0);
    sst_ok = (rc == 0 && pol == W25_SCHED_FIFO)
             || (rc < 0 && pol == W25_SCHED_OTHER);
    if (sst_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd sst rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " pol=");
        sd_ln_long(&ln, pol);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail sst"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " pol=");
        sd_ln_long(&ln, pol);
    }
    w25_ln_flush(&ln);
    if (!sst_ok)
        park(); /* the policy door's own report disagreed. */

    /* --- prm leg: the param door in both directions -----------------
     * under a live FIFO flip, {7} is a legal rt priority and
     * getparam must read it back; under OTHER only {0} is
     * legal. The requested value prints verbatim with the
     * read-back. */
    req = (pol == W25_SCHED_FIFO) ? 7 : 0;
    prm0.sched_priority = (int)req;
    rc = w25_sched_setparam(0, &prm0);
    prm0.sched_priority = -9;
    rc2 = rc == 0 ? w25_sched_getparam(0, &prm0) : -1;
    got = prm0.sched_priority;
    prm_ok = rc == 0 && rc2 == 0 && got == req;
    if (prm_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd prm rc=0"
                        " rc2=0 req=");
        sd_ln_long(&ln, req);
        w25_ln_str(&ln, " pri=");
        sd_ln_long(&ln, got);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail prm"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " rc2=");
        sd_ln_long(&ln, rc2);
        w25_ln_str(&ln, " req=");
        sd_ln_long(&ln, req);
        if (rc2 == 0) {
            w25_ln_str(&ln, " pri=");
            sd_ln_long(&ln, got);
        }
    }
    w25_ln_flush(&ln);
    if (!prm_ok)
        park();

    /* --- rst leg: restore the boot policy ---------------------------
     * back to SCHED_OTHER{0} -- legal under every credential
     * model (a non-RT policy never needs CAP_SYS_NICE). */
    prm0.sched_priority = 0;
    rc = w25_sched_setscheduler(0, W25_SCHED_OTHER, &prm0);
    pol = w25_sched_getscheduler(0);
    rst_ok = rc == 0 && pol == W25_SCHED_OTHER;
    if (rst_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd rst rc=0"
                        " pol=");
        sd_ln_long(&ln, pol);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail rst"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " pol=");
        sd_ln_long(&ln, pol);
    }
    w25_ln_flush(&ln);
    if (!rst_ok)
        park();

    /* --- npr leg: the nice read + the privileged drop ----------------
     * getpriority's raw return is 20-nice (the "Ugh" offset),
     * so nice 0 prints as 20. setpriority(-5) then needs
     * CAP_SYS_NICE -- under pid-1 it should land and the
     * read-back prints 25; a refusal leaves the raw 20
     * standing. Both consistent pairs count. */
    n0 = w25_getpriority(W25_PRIO_PROCESS, 0);
    rc = w25_setpriority(W25_PRIO_PROCESS, 0, -5);
    n2 = w25_getpriority(W25_PRIO_PROCESS, 0);
    npr_ok = n0 == 20
             && ((rc == 0 && n2 == 25)
                 || (rc < 0 && n2 == n0));
    if (npr_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd npr n0=");
        sd_ln_long(&ln, n0);
        w25_ln_str(&ln, " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " n2=");
        sd_ln_long(&ln, n2);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail npr"
                        " n0=");
        sd_ln_long(&ln, n0);
        w25_ln_str(&ln, " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " n2=");
        sd_ln_long(&ln, n2);
    }
    w25_ln_flush(&ln);
    if (!npr_ok)
        park();

    /* --- np2 leg: the free-direction round-trip ----------------------
     * raising the nice value needs no privilege: setpriority
     * (+10) must land and getpriority must answer 20-10 = 10. */
    rc = w25_setpriority(W25_PRIO_PROCESS, 0, 10);
    n3 = w25_getpriority(W25_PRIO_PROCESS, 0);
    np2_ok = rc == 0 && n3 == 10;
    if (np2_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd np2 rc=0"
                        " n3=10 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail np2"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " n3=");
        sd_ln_long(&ln, n3);
    }
    w25_ln_flush(&ln);
    if (!np2_ok)
        park();

    /* --- nrs leg: restore the boot nice ------------------------------
     * 10 -> 0 lowers the nice value, so the CAP_SYS_NICE shape
     * of the door runs here too; getpriority reads 20 back. */
    rc = w25_setpriority(W25_PRIO_PROCESS, 0, 0);
    n4 = w25_getpriority(W25_PRIO_PROCESS, 0);
    nrs_ok = rc == 0 && n4 == 20;
    if (nrs_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd nrs rc=0"
                        " n4=20 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail nrs"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " n4=");
        sd_ln_long(&ln, n4);
    }
    w25_ln_flush(&ln);
    if (!nrs_ok)
        park();

    /* --- rri leg: the round-robin interval ---------------------------
     * on 6.6 the fair class's get_rr_interval answers the CFS
     * slice for OTHER (a real, kernel-computed timespec); a
     * refusal would print verbatim instead. */
    rrts.tv_sec = -9;
    rrts.tv_nsec = -9;
    rc = w25_sched_rr_interval(0, &rrts);
    rri_ok = rc == 0 && rrts.tv_sec >= 0 && rrts.tv_nsec >= 0
             && rrts.tv_nsec < 1000000000L;
    if (rri_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd rri rc=0"
                        " sec=");
        sd_ln_long(&ln, rrts.tv_sec);
        w25_ln_str(&ln, " nsec=");
        sd_ln_long(&ln, rrts.tv_nsec);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail rri"
                        " rc=");
        sd_ln_long(&ln, rc);
        if (rc == 0) {
            w25_ln_str(&ln, " sec=");
            sd_ln_long(&ln, rrts.tv_sec);
            w25_ln_str(&ln, " nsec=");
            sd_ln_long(&ln, rrts.tv_nsec);
        }
    }
    w25_ln_flush(&ln);
    if (!rri_ok)
        park();

    /* --- inv leg: the bad-policy bound ---------------------------------
     * policy 9 names no uapi class -- get_priority_max must
     * refuse -EINVAL, the observed rc printed verbatim. */
    rc = w25_sched_prio_max(9);
    inv_ok = rc == -W25_EINVAL;
    if (inv_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd inv rc=-22"
                        " pol=9 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sd fail inv"
                        " rc=");
        sd_ln_long(&ln, rc);
        w25_ln_str(&ln, " pol=9");
    }
    w25_ln_flush(&ln);

    ok = gsc_ok && gpm_ok && bnd_ok && yld_ok && kid_ok
         && xit_ok && aff_ok && anr_ok && ars_ok && sst_ok
         && prm_ok && rst_ok && npr_ok && np2_ok && nrs_ok
         && rri_ok && inv_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts. */
    w25_ln_str(&ln, "veridian-ldd guest: w25sd all gsc=");
    w25_ln_u32(&ln, (unsigned long)gsc_ok);
    w25_ln_str(&ln, " gpm=");
    w25_ln_u32(&ln, (unsigned long)gpm_ok);
    w25_ln_str(&ln, " bnd=");
    w25_ln_u32(&ln, (unsigned long)bnd_ok);
    w25_ln_str(&ln, " yld=");
    w25_ln_u32(&ln, (unsigned long)yld_ok);
    w25_ln_str(&ln, " kid=");
    w25_ln_u32(&ln, (unsigned long)kid_ok);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)xit_ok);
    w25_ln_str(&ln, " aff=");
    w25_ln_u32(&ln, (unsigned long)aff_ok);
    w25_ln_str(&ln, " anr=");
    w25_ln_u32(&ln, (unsigned long)anr_ok);
    w25_ln_str(&ln, " ars=");
    w25_ln_u32(&ln, (unsigned long)ars_ok);
    w25_ln_str(&ln, " sst=");
    w25_ln_u32(&ln, (unsigned long)sst_ok);
    w25_ln_str(&ln, " prm=");
    w25_ln_u32(&ln, (unsigned long)prm_ok);
    w25_ln_str(&ln, " rst=");
    w25_ln_u32(&ln, (unsigned long)rst_ok);
    w25_ln_str(&ln, " npr=");
    w25_ln_u32(&ln, (unsigned long)npr_ok);
    w25_ln_str(&ln, " np2=");
    w25_ln_u32(&ln, (unsigned long)np2_ok);
    w25_ln_str(&ln, " nrs=");
    w25_ln_u32(&ln, (unsigned long)nrs_ok);
    w25_ln_str(&ln, " rri=");
    w25_ln_u32(&ln, (unsigned long)rri_ok);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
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
