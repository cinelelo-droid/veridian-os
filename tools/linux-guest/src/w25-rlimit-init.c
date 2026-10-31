/* w25-rlimit-init.c -- the w25-rlimit persona: a -nostdlib
 * static /init that self-drives the first resource-limit /
 * resource-usage leg end-to-end inside the LDD guest and marks
 * each stage on COM1 under `veridian-ldd guest: w25rl ...`
 * (the vmm_smoke census counts one line per stage). The chain:
 *
 *   ini   pid/ppid stamp -- the persona runs as pid 1.
 *   grl   getrlimit(RLIMIT_NOFILE) -> the boot's verbatim
 *         {cur,max}; the restore leg needs the real values,
 *         not an assumed 1024.
 *   srl   setrlimit(RLIMIT_NOFILE, {8,8}) rc=0 -- with stdio's
 *         three live descriptors the bound leaves exactly five
 *         open slots.
 *   emf   open("/dev/null") until the kernel refuses: fds 3..7
 *         land (opn=5) and the SIXTH open answers -EMFILE
 *         verbatim -- a REAL enforcement of the soft limit out
 *         of alloc_fd, not a simulated check. The observed rc
 *         prints verbatim whatever it is.
 *   rst   setrlimit back to the grl-recorded {cur,max} (root
 *         holds CAP_SYS_RESOURCE, so raising the hard limit is
 *         lawful) + close every opened fd.
 *   spn   ~0.5s+ of pure userspace CPU PLUS real RSS
 *         pressure (a touched anonymous VMA) so the usage
 *         read-back carries kernel-measured nonzeros -- the
 *         guest kernel's ru_maxrss samples mm->hiwater_rss,
 *         which only moves on new faults, so the exec'd
 *         binary's own pages alone report mx=0 (observed
 *         verbatim on the first carrier pass); the touched
 *         pages give the kernel a real peak to report.
 *   rus   getrusage(RUSAGE_SELF): ru_utime or ru_stime nonzero
 *         AND ru_maxrss>0 AND ru_minflt>0 -- the three field
 *         classes the brief names, printed verbatim.
 *   kid   fork a child that presses RSS + spins then
 *         exit_group(3). The child is silent (single-writer
 *         COM1); the parent marks the fork return.
 *   xit   wait4 reaps the child: st=0x0300 xst=3.
 *   ruc   getrusage(RUSAGE_CHILDREN) AFTER the reap -- the
 *         kernel accumulates the child's usage into the
 *         caller's children slot at wait4, so the read-back
 *         shows the child's real fields.
 *   cor   setrlimit(RLIMIT_CORE, {0,0}) then getrlimit reads
 *         the zeroed pair back -- the limit door in both
 *         directions on a second resource.
 *   epm   the dropped-privilege bound: a second child
 *         setuids to 65534 (CAP_SYS_RESOURCE gone) then
 *         setrlimit(RLIMIT_CORE, {1,1}) raises the hard limit
 *         above the inherited {0,0} -> -EPERM. The verbatim rc
 *         rides a pipe (post-setuid the child holds no ioperm
 *         grant -- the pipe IS its only channel) and it exits
 *         5 on any enforced refusal, 4 otherwise.
 *   inv   getrlimit(255) -> resource >= RLIM_NLIMITS (16) never
 *         names a real slot: -EINVAL verbatim.
 *   all   the aggregate verdict line.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25rl <stage>` mark is emitted only after the
 * stage's rc check passed; a failed stage emits
 * `w25rl fail <stage>` instead -- the fail marks carry the
 * observed rc/fields but structurally cannot alias a stage
 * needle, so an abort can never post census=1 and no dead
 * guard exclusions exist.
 *
 * Single-writer COM1: the parent emits every `w25rl` mark;
 * both children are silent -- the first exits while the
 * parent sits in wait4, the second's report rides the pipe.
 *
 *   ini < grl < srl < emf < rst < spn < rus < kid < xit
 *     < ruc < cor < epm < inv < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-acct/w25-posix-timer.
 */
#include "w25-rlimit-uart.h"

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

/* Signed decimal for the errno read-outs: the -EMFILE/-EPERM/
 * -EINVAL bounds ARE the evidence, so they print verbatim. */
static void rl_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Pure userspace CPU burn: the volatile counter cannot fold
 * away, so the ticks the usage read-back reports are real. */
static void spin_cycles(unsigned long n)
{
    volatile unsigned long sp;
    for (sp = 0; sp < n; sp++)
        ;
}

/* Real RSS pressure for ru_maxrss: an anonymous VMA whose
 * every page is written -- the guest kernel's hiwater sample
 * moves on these faults, so the read-back carries a real
 * peak, not the zero the exec'd mappings alone report. The
 * byte writes are volatile so -Os keeps them. */
static long rss_press(unsigned long len, unsigned long *pg)
{
    long base;
    unsigned long i, n = 0;
    volatile unsigned char *p;

    *pg = 0;
    base = w25_mmap_anon(len);
    if (base < 0)
        return base;
    p = (volatile unsigned char *)base;
    for (i = 0; i < len; i += 4096) {
        p[i] = (unsigned char)(i >> 12);
        n++;
    }
    *pg = n;
    return base;
}

/* One rusage read-back line: rc verbatim plus the kernel's own
 * field values (utime/stime as whole microseconds, maxrss,
 * minflt, majflt). Shared by the rus and ruc stages so both
 * carry identical field names. */
static void rusage_emit(struct w25_ln *ln, const char *stage,
                        long rc, const struct w25_rusage *ru)
{
    unsigned long ut = ru->ut_sec * 1000000UL + ru->ut_usec;
    unsigned long st = ru->st_sec * 1000000UL + ru->st_usec;
    int ok;

    ok = rc == 0 && (ut != 0 || st != 0)
         && ru->maxrss != 0 && ru->minflt != 0;
    w25_ln_str(ln, "veridian-ldd guest: w25rl ");
    if (!ok)
        w25_ln_str(ln, "fail ");
    w25_ln_str(ln, stage);
    w25_ln_str(ln, " rc=");
    rl_ln_long(ln, rc);
    w25_ln_str(ln, " ut=");
    w25_ln_u32(ln, ut);
    w25_ln_str(ln, " st=");
    w25_ln_u32(ln, st);
    w25_ln_str(ln, " mx=");
    w25_ln_u32(ln, ru->maxrss);
    w25_ln_str(ln, " mn=");
    w25_ln_u32(ln, ru->minflt);
    w25_ln_str(ln, " mj=");
    w25_ln_u32(ln, ru->majflt);
    if (ok)
        w25_ln_str(ln, " ok=1");
    w25_ln_flush(ln);
}

/* The usage child: burns real user CPU then exits 3 -- the
 * parent reaps it and reads RUSAGE_CHILDREN. Silent: COM1 is
 * the parent's single writer channel while it parks in wait4. */
static void usage_kid(void)
{
    unsigned long pg = 0;
    rss_press(2UL * 1024 * 1024, &pg);
    spin_cycles(150000000UL);
    w25_exit_group(3);
}

/* The privilege-drop child: setuid(65534) drops
 * CAP_SYS_RESOURCE, then raising the inherited RLIMIT_CORE
 * hard bound ({0,0} -> {1,1}) must refuse -EPERM. The verbatim
 * rc rides the pipe back -- after the uid drop the child
 * holds no ioperm grant, so COM1 is closed to it and the pipe
 * is its only channel. exit 5 on any enforced refusal
 * (rc < 0), 4 otherwise. */
static void epm_kid(int rep_w)
{
    struct w25_rlimit rl;
    long rc;

    if (w25_setuid(65534) != 0)
        w25_exit_group(4);
    rl.cur = 1;
    rl.max = 1;
    rc = w25_setrlimit(W25_RLIMIT_CORE, &rl);
    w25_write(rep_w, (const char *)&rc, 8);
    w25_exit_group(rc < 0 ? 5 : 4);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_rlimit rl;
    static struct w25_rusage ru;
    int opn_fds[32];
    int pip[2];
    long rc, w, kid_rc, c, c2;
    int st = 0;
    int opn, nth, cls, i;
    int grl_ok, srl_ok, emf_ok, rst_ok, spn_ok, rus_ok;
    int kid_ok, xit_ok, ruc_ok, cor_ok, epm_ok, inv_ok, ok;
    unsigned long oc = 0, om = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini: the pid-1 stamp --------------------------------- */
    w25_ln_str(&ln, "veridian-ldd guest: w25rl ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- grl leg: read RLIMIT_NOFILE's boot values -------------
     * the restore leg needs the kernel's real {cur,max}, not
     * an assumed default -- they print verbatim. */
    rc = w25_getrlimit(W25_RLIMIT_NOFILE, &rl);
    grl_ok = rc == 0;
    if (grl_ok) {
        oc = rl.cur;
        om = rl.max;
        w25_ln_str(&ln, "veridian-ldd guest: w25rl grl rc=0"
                        " cur=");
        w25_ln_u32(&ln, oc);
        w25_ln_str(&ln, " max=");
        w25_ln_u32(&ln, om);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl fail grl"
                        " rc=");
        rl_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    if (!grl_ok)
        park(); /* no limit door at all -- the honest bound. */

    /* --- srl leg: tighten RLIMIT_NOFILE to {8,8} ----------------
     * three stdio descriptors are already live, so the bound
     * leaves exactly five open slots for the emf leg to fill. */
    rl.cur = 8;
    rl.max = 8;
    rc = w25_setrlimit(W25_RLIMIT_NOFILE, &rl);
    srl_ok = rc == 0;
    if (srl_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl srl rc=0"
                        " cur=8 max=8 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl fail srl"
                        " rc=");
        rl_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    if (!srl_ok)
        park();

    /* --- emf leg: open until the kernel refuses -----------------
     * alloc_fd's fd expansion stops at the soft bound: opens
     * land fds 3..7 (opn=5), the next call answers -EMFILE
     * verbatim. Whatever the kernel actually answers prints --
     * the observed rc IS the enforcement evidence. */
    opn = 0;
    rc = -1;
    while (opn < 32) {
        rc = w25_open("/dev/null", O_RDONLY, 0);
        if (rc < 0)
            break;
        opn_fds[opn++] = (int)rc;
    }
    nth = opn + 1;
    emf_ok = rc < 0 && opn >= 1;
    if (emf_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl emf rc=");
        rl_ln_long(&ln, rc);
        w25_ln_str(&ln, " opn=");
        w25_ln_u32(&ln, (unsigned long)opn);
        w25_ln_str(&ln, " nth=");
        w25_ln_u32(&ln, (unsigned long)nth);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl fail emf"
                        " rc=");
        rl_ln_long(&ln, rc);
        w25_ln_str(&ln, " opn=");
        w25_ln_u32(&ln, (unsigned long)opn);
    }
    w25_ln_flush(&ln);
    if (!emf_ok)
        park(); /* no enforced bound -- recorded, not claimed. */

    /* --- rst leg: restore the boot limits + release the fds ----
     * root's CAP_SYS_RESOURCE makes the hard-limit raise
     * lawful; the closes hand the five slots back. */
    rl.cur = oc;
    rl.max = om;
    rc = w25_setrlimit(W25_RLIMIT_NOFILE, &rl);
    cls = 0;
    for (i = 0; i < opn && i < 32; i++) {
        if (w25_close(opn_fds[i]) == 0)
            cls++;
    }
    rst_ok = rc == 0;
    if (rst_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl rst rc=0"
                        " cur=");
        w25_ln_u32(&ln, oc);
        w25_ln_str(&ln, " max=");
        w25_ln_u32(&ln, om);
        w25_ln_str(&ln, " cls=");
        w25_ln_u32(&ln, (unsigned long)cls);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl fail rst"
                        " rc=");
        rl_ln_long(&ln, rc);
        w25_ln_str(&ln, " cls=");
        w25_ln_u32(&ln, (unsigned long)cls);
    }
    w25_ln_flush(&ln);
    if (!rst_ok)
        park();

    /* --- spn leg: RSS pressure + real userspace CPU -------------
     * a 4 MiB anonymous touch (1024 pages) so ru_maxrss has a
     * real peak to report -- the exec'd binary's own mappings
     * alone answered mx=0 verbatim on the first carrier pass
     * -- then ~250M iterations so utime/stime lands nonzero.
     * Emit-after-check: the counted mark prints only inside
     * the mmap-verdict branch with the ok field derived, not
     * a literal; a refusal rides `w25rl fail spn` carrying the
     * verbatim map= rc and parks (no pressed pages means rus
     * would read mx=0 anyway -- recorded, not claimed). */
    {
        unsigned long pg = 0;
        long mb = rss_press(4UL * 1024 * 1024, &pg);
        spin_cycles(250000000UL);
        spn_ok = mb >= 0;
        if (spn_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl spn map=ok");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl fail spn"
                            " map=");
            rl_ln_long(&ln, mb);
        }
        w25_ln_str(&ln, " pg=");
        w25_ln_u32(&ln, pg);
        w25_ln_str(&ln, " n=250000000");
        if (spn_ok) {
            w25_ln_str(&ln, " ok=");
            w25_ln_u32(&ln, (unsigned long)spn_ok);
        }
        w25_ln_flush(&ln);
    }
    if (!spn_ok)
        park();

    /* --- rus leg: getrusage(RUSAGE_SELF) --------------------------
     * the three field classes the brief names: ru_utime or
     * ru_stime nonzero after the spin, ru_maxrss>0 (resident
     * peak), ru_minflt>0 (minor faults). All fields print
     * verbatim whatever they hold. */
    rc = w25_getrusage(W25_RUSAGE_SELF, &ru);
    rusage_emit(&ln, "rus", rc, &ru);
    rus_ok = rc == 0
             && (ru.ut_sec != 0 || ru.ut_usec != 0
                 || ru.st_sec != 0 || ru.st_usec != 0)
             && ru.maxrss != 0 && ru.minflt != 0;
    if (!rus_ok)
        park();

    /* --- kid/xit/ruc legs: the reaped-child usage -----------------
     * the child spins silently then exits 3; wait4's reap is
     * what moves its usage into the caller's RUSAGE_CHILDREN
     * slot, so the ruc read must follow the reap. */
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25rl fail frk\n");
        park();
    }
    if (c == 0)
        usage_kid();
    kid_ok = c > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25rl kid pid=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    st = 0;
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w == c && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        xit_ok = exited && xst == 3;
        if (xit_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl xit"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=3 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl fail xit"
                            " rc=");
            rl_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }
    if (!xit_ok)
        park();

    rc = w25_getrusage(W25_RUSAGE_CHILDREN, &ru);
    rusage_emit(&ln, "ruc", rc, &ru);
    ruc_ok = rc == 0
             && (ru.ut_sec != 0 || ru.ut_usec != 0
                 || ru.st_sec != 0 || ru.st_usec != 0)
             && ru.maxrss != 0 && ru.minflt != 0;
    if (!ruc_ok)
        park();

    /* --- cor leg: a second resource's limit door ------------------
     * setrlimit(RLIMIT_CORE, {0,0}) then getrlimit reads the
     * zeroed pair back -- write and read of the same slot. The
     * {0,0} hard bound is also what the epm child's raise
     * attempt collides with. */
    rl.cur = 0;
    rl.max = 0;
    rc = w25_setrlimit(W25_RLIMIT_CORE, &rl);
    {
        struct w25_rlimit rl2;
        long rc2 = -1;
        if (rc == 0)
            rc2 = w25_getrlimit(W25_RLIMIT_CORE, &rl2);
        cor_ok = rc == 0 && rc2 == 0
                 && rl2.cur == 0 && rl2.max == 0;
        if (cor_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl cor"
                            " rc=0 cur=");
            w25_ln_u32(&ln, rl2.cur);
            w25_ln_str(&ln, " max=");
            w25_ln_u32(&ln, rl2.max);
            w25_ln_str(&ln, " ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl fail cor"
                            " rc=");
            rl_ln_long(&ln, rc);
            w25_ln_str(&ln, " rc2=");
            rl_ln_long(&ln, rc2);
            if (rc2 == 0) {
                w25_ln_str(&ln, " cur=");
                w25_ln_u32(&ln, rl2.cur);
                w25_ln_str(&ln, " max=");
                w25_ln_u32(&ln, rl2.max);
            }
        }
        w25_ln_flush(&ln);
    }
    if (!cor_ok)
        park();

    /* --- epm leg: the dropped-privilege bound ----------------------
     * the second child setuids to 65534 (CAP_SYS_RESOURCE
     * gone) then lifts the inherited RLIMIT_CORE hard bound
     * {0,0} -> {1,1}: do_prlimit's new_max > old_max check
     * refuses -EPERM. The verbatim rc rides the pipe; the
     * child's exit is reaped here. */
    if (w25_pipe(pip) < 0) {
        w25_mark("veridian-ldd guest: w25rl fail pip\n");
        park();
    }
    c2 = w25_fork();
    if (c2 < 0) {
        w25_mark("veridian-ldd guest: w25rl fail fr2\n");
        park();
    }
    if (c2 == 0) {
        w25_close(pip[0]);
        epm_kid(pip[1]);
    }
    w25_close(pip[1]);

    st = 0;
    w = w25_wait4(c2, &st, 0);
    kid_rc = -999;
    rc = w25_read(pip[0], (char *)&kid_rc, 8);
    w25_close(pip[0]);
    {
        int exited = (w == c2 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        epm_ok = rc == 8 && kid_rc < 0 && exited && xst == 5;
        if (epm_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl epm"
                            " rc=");
            rl_ln_long(&ln, kid_rc);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=5 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25rl fail epm"
                            " rc=");
            rl_ln_long(&ln, kid_rc);
            w25_ln_str(&ln, " rd=");
            rl_ln_long(&ln, rc);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }

    /* --- inv leg: the bad-resource bound ----------------------------
     * resource >= RLIM_NLIMITS (16) never names a real limit
     * slot -- 255 is unambiguously out of range. The observed
     * rc prints verbatim (-EINVAL is the expected answer). */
    rc = w25_getrlimit(255, &rl);
    inv_ok = rc < 0;
    if (inv_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl inv rc=");
        rl_ln_long(&ln, rc);
        w25_ln_str(&ln, " res=255 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25rl fail inv"
                        " rc=");
        rl_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    ok = grl_ok && srl_ok && emf_ok && rst_ok && spn_ok
         && rus_ok && kid_ok && xit_ok && ruc_ok && cor_ok
         && epm_ok && inv_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts. */
    w25_ln_str(&ln, "veridian-ldd guest: w25rl all grl=");
    w25_ln_u32(&ln, (unsigned long)grl_ok);
    w25_ln_str(&ln, " srl=");
    w25_ln_u32(&ln, (unsigned long)srl_ok);
    w25_ln_str(&ln, " emf=");
    w25_ln_u32(&ln, (unsigned long)emf_ok);
    w25_ln_str(&ln, " rst=");
    w25_ln_u32(&ln, (unsigned long)rst_ok);
    w25_ln_str(&ln, " spn=");
    w25_ln_u32(&ln, (unsigned long)spn_ok);
    w25_ln_str(&ln, " rus=");
    w25_ln_u32(&ln, (unsigned long)rus_ok);
    w25_ln_str(&ln, " kid=");
    w25_ln_u32(&ln, (unsigned long)kid_ok);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)xit_ok);
    w25_ln_str(&ln, " ruc=");
    w25_ln_u32(&ln, (unsigned long)ruc_ok);
    w25_ln_str(&ln, " cor=");
    w25_ln_u32(&ln, (unsigned long)cor_ok);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)epm_ok);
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
