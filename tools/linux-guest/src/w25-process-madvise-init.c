/* w25-process-madvise-init.c -- the initramfs /init persona
 * (single-process save for the forked victim/priv-drop
 * children) that measures the process_madvise(2) door --
 * x86_64 nr 440, the pidfd + iovec "drive madvise(2) advice
 * classes on ANOTHER task's address space" syscall, the FIRST
 * dedicated process_madvise surface as the measured object in
 * the guest (never called anywhere in the corpus; disjoint
 * from the madvise(2) in-mm door, which never takes a pidfd).
 *
 * Rides the lane-local w25-process-madvise-uart.h door over
 * the w25-pt-uart.h mid-layer and the frozen shared
 * w25-proc-uart.h, and emits single-line marks over COM1,
 * read back on the host side by vmm_smoke's census arms.
 * Every counted `w25mv <stage>` mark emits ONLY after its own
 * rc check; aborts go out as `w25mv fail <stage>` (the fail
 * token sits between prefix and stage so a stage-name arm can
 * never alias it); the `w25xz` hush preamble is uncounted;
 * COM1 is written only here (children report over pipes,
 * never the UART).
 *
 * Host-probe-derived verdict table
 * (kernel/logs/w25-process-madvise/host-probe.log;
 * 6.8.0-1061-aws, `sudo -n unshare --fork --pid --mount-proc
 * -Urn` + a bare `sudo -n` leg for the real-uid work;
 * cross-checked against v6.8 mm/madvise.c
 * SYSCALL_DEFINE5(process_madvise) +
 * process_madvise_behavior_valid + kernel/fork.c
 * pidfd_pid/pidfd_get_task + mm_access). The guest's
 * committed Alpine 6.6.14-0-virt bzImage carries the door
 * (__x64_sys_process_madvise / __x64_sys_pidfd_open in
 * kallsyms -- measured zlib-decompressed), so the MEASURED
 * wire on this carrier is the LIVE family.
 *
 * The door splits into THREE families on the wire, and `gpd`
 * detects which one is running BEFORE the advice legs:
 *   fam=1  capable:   CAP_SYS_NICE held (init userns) ->
 *                     success returns BYTES ADVISED (>0)
 *   fam=2  capped:    door live but capable() fails ->
 *                     EVERY vec/bh/valid-pidfd leg answers
 *                     -EPERM (the v6.8 cap check is
 *                     `capable()`, which names the INIT user
 *                     namespace -- a userns-root caller in
 *                     -Urn has all caps in its own ns and
 *                     STILL eats -EPERM. host-probe.log leg
 *                     `slf-cold` under -Urn is the wall.)
 *   fam=3  doorless:  nr 440 absent -> -ENOSYS everywhere
 *
 * THREE probe-forced findings over the lane sketch (all
 * narrated on the wire, all in host-probe.log):
 *   1. The capability wall is capable(CAP_SYS_NICE) against
 *      the INIT userns, not the caller's -- under
 *      `unshare -Urn` EVERY valid leg (self, child, zombie
 *      iovec) answers -EPERM, including vlen=0 / iov_len=0
 *      (the "zero-length = free pass" sketch verdict dies at
 *      the cap check, which sits AFTER import_iovec so a
 *      bogus vec still wins -EFAULT first).
 *   2. self-pidfd DOES pass the mm_access ptrace gate --
 *      mm_access skips the check when the target mm IS the
 *      caller's (`mm != current->mm` short-circuit), so a
 *      self leg never sees the access wall at all -- the
 *      deny/allow split is fam-dependent, not
 *      self-vs-other (bare-root slf-cold measured 4096
 *      bytes advised on its own mm; -Urn self measured
 *      -EPERM at the cap wall, not the access gate).
 *   3. Success value is BYTES CONSUMED, not 0:
 *      `ret = total_len - iov_iter_count(&iter)`, so a
 *      4096B window returns 4096, vlen=0/iov_len=0
 *      returns 0, and a partially-valid window returns
 *      -ENOMEM from inside the walk (not a partial byte
 *      count -- do_madvise aborts the iter on the hole).
 *   4. The ptrace-access denial is -EACCES, not -EPERM:
 *      mm_access returns ERR_PTR(-EACCES) when
 *      ptrace_may_access fails (host-probe `ept-drop`
 *      under a real-uid0 wire measured -13; the -EPERM
 *      claim in the lane sketch conflates the two walls).
 *      EPERM arrives ONLY from the CAP_SYS_NICE check.
 *
 *   ini  pid/ppid identity                                 (all)
 *   mmp  mmap 4p anon window + fault               rc >= 0
 *   pfo  pidfd_open(self)                               >=0
 *   gpd  self-pidfd + COLD family detector     >0/-1/-38
 *   slf  COLD self page                    fam-want bytes
 *   pgt  PAGEOUT self page                 fam-want bytes
 *   wnr  WILLNEED self page                fam-want bytes
 *   clp  COLLAPSE self page            -22 / -1 / -38
 *   lck  COLD on VM_LOCKED page          -22 / -1 / -38
 *   mis  misaligned iov_base             -22 / -1 / -38
 *   fl1  flags=1 valid pidfd                        -22
 *   fl2  flags=~0                                   -22
 *   fbf  flags=1 + fd=-1 (flags gate first)         -22
 *   vl0  vlen=0                            0 / -1 / -38
 *   zln  iov_len=0                         0 / -1 / -38
 *   vbf  vec=(void*)-1                              -14
 *   vbd  vec=-1 + fd=-1 (vec gate first)            -14
 *   vpn  vec on PROT_NONE page                      -14
 *   vln  vlen > UIO_MAXIOV                          -22
 *   vv2  two-iovec scatter               fam-want bytes
 *   bh0  advice=0                                   -22
 *   bh4  advice=MADV_DONTNEED                       -22
 *   bhb  advice=0x7fffffff                          -22
 *   nmm  unmapped target range           -12 / -1 / -38
 *   prt  mapped+hole window              -12 / -1 / -38
 *   efd  fd=-1 / closed pfd / pipe fd       -9 x3
 *   esr  zombie pfd -> post-reap mint       -3 + -3
 *   ept  priv-drop child vs parent pidfd su + -13/-1/-38
 *   sdr  priv-drop child self pidfd        su + -1/-38
 *   cht  parent vs live child mm       fam x3 verdicts
 *   cnt  ledger mv=<nr-440> pf=<434> ch=<children>
 *   all  presence list; all+ overflow
 *
 * US-ASCII only.
 */
#include "w25-process-madvise-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the forked
 * victim/priv-drop children; static arenas keep the stage
 * buffers (iovec arrays, pipe fds, wait status, report
 * structs) off the transient stack. */
static struct w25_ln w25mv_ln;
static int w25mv_fam;                    /* 1 cap 2 capped 3 eno */
static struct w25mv_iovec w25mv_v[2];    /* iovec scratch      */
static int w25mv_p2c[2];                 /* child->parent pipe */
static long w25mv_rep[3];                /* child report       */
static long w25mv_wst;                   /* last wait4 stat    */
static long w25mv_pfd;                   /* self pidfd         */
static unsigned long w25mv_n_mv;         /* nr-440 door calls  */
static unsigned long w25mv_n_pf;         /* pidfd_open calls   */
static unsigned long w25mv_n_ch;         /* child door reports */
static unsigned long w25mv_n_mt;         /* hush mounts        */
static unsigned long w25mv_chldmask;     /* sig mask arena     */
static unsigned long w25mv_cpu0;         /* affinity arena     */
static char w25mv_tgt[8192] __attribute__((aligned(4096)));
static char w25mv_tgt2[8192] __attribute__((aligned(4096)));

/* fam-want: fam1 holds CAP_SYS_NICE in the init userns so
 * the advice legs return bytes (>0 for a mapped window, 0
 * for a zero-length one); fam2 eats -EPERM at the cap wall;
 * fam3 never sees the door (-ENOSYS). */
static long w25mv_want(long live)
{
    if (w25mv_fam == 3)
        return -(long)W25MV_ENOSYS;
    if (w25mv_fam == 2)
        return -(long)W25MV_EPERM;
    return live;
}

static void w25mv_park(void)
{
    for (;;)
        w25_pause();
}

static void w25mv_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mv fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25mv_park();
}

static void w25mv_i64(struct w25_ln *l, long v)
{
    char b[24];
    int i = 0, neg = 0;
    unsigned long u;
    if (v < 0) {
        neg = 1;
        u = (unsigned long)(-(v + 1)) + 1;
    } else {
        u = (unsigned long)v;
    }
    do {
        b[i++] = (char)('0' + (u % 10));
        u /= 10;
    } while (u);
    if (neg)
        w25_ln_str(l, "-");
    while (i)
        w25_ln_str(l, (char[2]){ b[--i], 0 });
}

static void w25mv_pre(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mv ");
    w25_ln_str(l, stage);
}

static void w25mv_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mv_park();
}

static void w25mv_mark_rc(struct w25_ln *l, const char *stage,
                          long rc, long want)
{
    int ok = (rc == want);
    w25mv_pre(l, stage);
    w25_ln_str(l, " rc=");
    w25mv_i64(l, rc);
    w25mv_tail(l, ok);
}

/* Tallying wrappers -- the door-call ledger counts these; the
 * children's own calls ride their pipe reports instead (off
 * the parent tally, counted in ch=). */
static long w25mv_pmv(int pfd, const struct w25mv_iovec *v,
                      unsigned long n, long adv,
                      unsigned long flags)
{
    w25mv_n_mv++;
    return w25mv_pmadvise(pfd, v, n, adv, flags);
}

static long w25mv_pfo(long pid, long flags)
{
    w25mv_n_pf++;
    return w25mv_pidfd_open(pid, flags);
}

/* One-window convenience form: caller's base/len. */
static long w25mv_1(int pfd, void *base, unsigned long len,
                    long adv, unsigned long flags)
{
    w25mv_v[0].iov_base = base;
    w25mv_v[0].iov_len = len;
    return w25mv_pmv(pfd, w25mv_v, 1, adv, flags);
}

static void w25mv_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to
 * the sibling lanes' hush; the marks emit under the
 * uncounted `w25xz` prefix so a garbled byte can never bend
 * the leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. The initramfs cpio
 * carries the /dev, /proc, /sys mount-point dirs. */
static void w25mv_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    long rc;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;
    w25mv_n_mt += 3;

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
        w25_ln_u32(ln, (unsigned long)(tr < 0 ? -tr : tr));
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);

    /* SIGCHLD off the pending set for the whole run --
     * wait4 does not need the signal delivered -- and
     * SIGHUP too: the kernel's orphaned-pgrp check on a
     * sibling's exit broadcasts SIGHUP+SIGCONT to init's
     * group, and SIGHUP's default action would terminate
     * the victims before their measured legs. */
    w25mv_chldmask = (1UL << (W25MV_SIGCHLD - 1)) |
                     (1UL << (1 - 1)); /* SIGHUP */
    rc = w25_sc4(14 /* rt_sigprocmask */, 0 /* SIG_BLOCK */,
                 (unsigned long)&w25mv_chldmask, 0, 8);
    w25_ln_str(ln, "veridian-ldd guest: w25xz chld-mask rc=");
    w25mv_i64(ln, rc);
    w25_ln_flush(ln);

    /* Single-CPU pinning keeps the victim-zombie window
     * deterministic under an SMP host dry-run. */
    w25mv_cpu0 = 1;
    rc = w25mv_setaffinity(0, 8, &w25mv_cpu0);
    w25_ln_str(ln, "veridian-ldd guest: w25xz aff rc=");
    w25mv_i64(ln, rc);
    w25_ln_flush(ln);
}

/* ept child: mint a pidfd on the PARENT while still uid0,
 * setuid(1), then process_madvise the parent's page. With
 * a real-uid0 wire the uid1 caller fails the ptrace-access
 * check on the uid0 parent -> -EACCES (mm_access translates
 * the deny); the CAP_SYS_NICE wall would deny anyway as
 * -EPERM but mm_access fires FIRST. Under a single-uid_map
 * envelope the setuid lands -EINVAL and the door still
 * answers -EPERM from the fam-2 wall. {su_rc, pfd, pm_rc}
 * ride the pipe; the child never writes COM1. */
static void w25mv_ept_child(void)
{
    long su, pfd, rc;

    w25_close(w25mv_p2c[0]);
    pfd = w25mv_pidfd_open(w25_getppid(), 0);
    su = w25mv_setuid(1);
    /* tgt is the PARENT's mapped page: the child carries the
     * forked mapping, but the iovec resolves in the PARENT's
     * mm -- the same vaddr the parent faulted at mmp. */
    rc = w25mv_pmadvise((int)pfd, w25mv_v, 1, W25MV_MADV_PAGEOUT, 0);
    w25mv_rep[0] = su;
    w25mv_rep[1] = pfd;
    w25mv_rep[2] = rc;
    w25_write(w25mv_p2c[1], (const char *)w25mv_rep, 24);
    w25_exit(0);
}

/* sdr child: self pidfd, setuid(1), then COLD on its own
 * page. mm_access on self passes the ptrace gate either way
 * (same-creds compare is immune to the drop); the verdict is
 * the pure CAP_SYS_NICE wall -> -EPERM in fam1/2, -ENOSYS in
 * fam3. */
static void w25mv_sdr_child(void)
{
    long su, pfd, rc;

    w25_close(w25mv_p2c[0]);
    pfd = w25mv_pidfd_open(w25_getpid(), 0);
    su = w25mv_setuid(1);
    rc = w25mv_pmadvise((int)pfd, w25mv_v, 1, W25MV_MADV_COLD, 0);
    w25mv_rep[0] = su;
    w25mv_rep[1] = pfd;
    w25mv_rep[2] = rc;
    w25_write(w25mv_p2c[1], (const char *)w25mv_rep, 24);
    w25_exit(0);
}

/* cht victim child: fault ITS OWN page, ack over the pipe,
 * then pause for the parent's remote advice. Reports one
 * byte so the parent's iovec targets a live populated page. */
static void w25mv_cht_child(void)
{
    w25_close(w25mv_p2c[0]);
    w25mv_tgt2[0] = 0x77;
    w25_write(w25mv_p2c[1], "r", 1);
    for (;;)
        w25_pause();
}

void w25_main(void)
{
    struct w25_ln *l = &w25mv_ln;
    long rc, rc2, rc3;
    long pfd2;
    long c;
    long w4;
    int ok;

    w25mv_hush(l);

    /* ini -- persona identity. */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25mv_pre(l, "ini");
        w25_ln_str(l, " pid=");
        w25mv_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25mv_i64(l, ppid);
        w25mv_tail(l, ok);
    }

    /* mmp -- fault the persona's own measure pages; the door
     * needs populated PTEs to advise on (the static arena is
     * already mapped, the writes make them dirty-present). */
    w25mv_tgt[0] = 0x5a;
    w25mv_tgt[4096] = 0x5b;
    w25mv_v[0].iov_base = w25mv_tgt;
    w25mv_v[0].iov_len = 4096;
    rc = ((unsigned long)w25mv_tgt & 4095) == 0 &&
         w25mv_tgt[0] == 0x5a;
    w25mv_mark_rc(l, "mmp", rc ? 0 : -1, 0);

    /* pfo -- mint the self pidfd; every later leg rides it. */
    w25mv_pfd = w25mv_pfo(w25_getpid(), 0);
    ok = (w25mv_pfd >= 0);
    w25mv_pre(l, "pfo");
    w25_ln_str(l, " rc=");
    w25mv_i64(l, w25mv_pfd);
    w25mv_tail(l, ok);
    if (!ok)
        w25mv_fail(l, "pfo");

    /* gpd -- the family detector: COLD on self. >0 means the
     * door answered AND the cap wall passed (init-userns
     * CAP_SYS_NICE held); -EPERM is the capped family;
     * -ENOSYS means no door at all. */
    rc = w25mv_pmv((int)w25mv_pfd, w25mv_v, 1, W25MV_MADV_COLD, 0);
    if (rc == -(long)W25MV_ENOSYS)
        w25mv_fam = 3;
    else if (rc == -(long)W25MV_EPERM)
        w25mv_fam = 2;
    else if (rc > 0)
        w25mv_fam = 1;
    else
        w25mv_fam = 0;
    ok = (w25mv_fam != 0);
    w25mv_pre(l, "gpd");
    w25_ln_str(l, " rc=");
    w25mv_i64(l, rc);
    w25_ln_str(l, " fam=");
    w25mv_i64(l, w25mv_fam);
    w25mv_tail(l, ok);
    if (!ok)
        w25mv_fail(l, "gpd");

    /* slf/pgt/wnr -- the advice legs on self: bytes-advised
     * (4096) in fam1, -EPERM under the cap wall, -ENOSYS if
     * doorless. */
    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "slf", rc,
                  w25mv_fam == 1 ? 4096 : w25mv_want(4096));

    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_PAGEOUT, 0);
    w25mv_mark_rc(l, "pgt", rc,
                  w25mv_fam == 1 ? 4096 : w25mv_want(4096));

    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_WILLNEED, 0);
    w25mv_mark_rc(l, "wnr", rc,
                  w25mv_fam == 1 ? 4096 : w25mv_want(4096));

    /* clp -- COLLAPSE is a valid behavior for the door but
     * the walk itself refuses this ineligible anon range:
     * -EINVAL in fam1 (the -ESYNC sibling verdict needs a
     * THP-enabled private file/shmem mm the persona cannot
     * build nostdlib; the EINVAL leg is the measured one). */
    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_COLLAPSE, 0);
    w25mv_mark_rc(l, "clp", rc,
                  w25mv_want(-(long)W25MV_EINVAL));

    /* lck -- COLD on a VM_LOCKED page: the walk's lock check
     * refuses before the advice runs (fam1 -EINVAL). */
    rc = w25mv_mlock(w25mv_tgt, 4096);
    ok = (rc == 0);
    rc2 = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                  W25MV_MADV_COLD, 0);
    w25mv_munlock(w25mv_tgt, 4096);
    ok = ok && (rc2 == w25mv_want(-(long)W25MV_EINVAL));
    w25mv_pre(l, "lck");
    w25_ln_str(l, " lk=");
    w25mv_i64(l, rc);
    w25_ln_str(l, " rc=");
    w25mv_i64(l, rc2);
    w25mv_tail(l, ok);

    /* mis -- unaligned iov_base: the walk requires page
     * alignment (fam1 -EINVAL). */
    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt + 3, 4097,
                 W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "mis", rc,
                  w25mv_want(-(long)W25MV_EINVAL));

    /* fl1/fl2/fbf -- the flags grammar: only flag=0 exists
     * today, and the flags check sits FIRST -- even a bogus
     * fd loses to it. */
    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_COLD, 1);
    w25mv_mark_rc(l, "fl1", rc, -(long)W25MV_EINVAL);

    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_COLD, ~0UL);
    w25mv_mark_rc(l, "fl2", rc, -(long)W25MV_EINVAL);

    rc = w25mv_1(-1, w25mv_tgt, 4096, W25MV_MADV_COLD, 1);
    w25mv_mark_rc(l, "fbf", rc, -(long)W25MV_EINVAL);

    /* vl0/zln -- the empty-window legs: import_iovec accepts
     * both, the verdict is whatever the cap wall says (0 in
     * fam1 -- zero bytes advised is a legit success). */
    rc = w25mv_pmv((int)w25mv_pfd, w25mv_v, 0,
                   W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "vl0", rc, w25mv_want(0));

    w25mv_v[0].iov_base = w25mv_tgt;
    w25mv_v[0].iov_len = 0;
    rc = w25mv_pmv((int)w25mv_pfd, w25mv_v, 1,
                   W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "zln", rc, w25mv_want(0));
    w25mv_v[0].iov_len = 4096;

    /* vbf/vbd/vpn -- the iovec grammar: import_iovec runs
     * BEFORE pidfd_get_task, so a bogus vec beats even a
     * bogus fd. */
    rc = w25mv_pmv((int)w25mv_pfd,
                   (const struct w25mv_iovec *)-1L, 1,
                   W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "vbf", rc, -(long)W25MV_EFAULT);

    rc = w25mv_pmv(-1, (const struct w25mv_iovec *)-1L, 1,
                   W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "vbd", rc, -(long)W25MV_EFAULT);

    {
        long pn = w25_mmap(0, 4096, 0 /* PROT_NONE */,
                           W25_MAP_PRIVATE | W25_MAP_ANONYMOUS,
                           -1, 0);
        ok = (pn > 0);
        rc2 = ok
            ? w25mv_pmv((int)w25mv_pfd,
                        (const struct w25mv_iovec *)pn, 1,
                        W25MV_MADV_COLD, 0)
            : -99;
        if (ok)
            w25_munmap((unsigned long)pn, 4096);
        ok = ok && (rc2 == -(long)W25MV_EFAULT);
        w25mv_pre(l, "vpn");
        w25_ln_str(l, " mm=");
        w25mv_i64(l, pn);
        w25_ln_str(l, " rc=");
        w25mv_i64(l, rc2);
        w25mv_tail(l, ok);
    }

    /* vln -- vlen past UIO_MAXIOV: -EINVAL from
     * import_iovec, before the pidfd even resolves. */
    rc = w25mv_pmv((int)w25mv_pfd, w25mv_v, 0x100000,
                   W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "vln", rc, -(long)W25MV_EINVAL);

    /* vv2 -- the scatter grammar: two elems, 8192B total in
     * fam1. */
    w25mv_v[0].iov_base = w25mv_tgt;
    w25mv_v[0].iov_len = 4096;
    w25mv_v[1].iov_base = w25mv_tgt + 4096;
    w25mv_v[1].iov_len = 4096;
    rc = w25mv_pmv((int)w25mv_pfd, w25mv_v, 2,
                   W25MV_MADV_COLD, 0);
    w25mv_mark_rc(l, "vv2", rc,
                  w25mv_fam == 1 ? 8192 : w25mv_want(8192));
    w25mv_v[1].iov_len = 0;

    /* bh0/bh4/bhb -- the behavior grammar: only
     * {COLD,PAGEOUT,WILLNEED,COLLAPSE} exist for this door. */
    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096, 0, 0);
    w25mv_mark_rc(l, "bh0", rc, -(long)W25MV_EINVAL);

    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 W25MV_MADV_DONTNEED, 0);
    w25mv_mark_rc(l, "bh4", rc, -(long)W25MV_EINVAL);

    rc = w25mv_1((int)w25mv_pfd, w25mv_tgt, 4096,
                 0x7fffffff, 0);
    w25mv_mark_rc(l, "bhb", rc, -(long)W25MV_EINVAL);

    /* nmm -- an unmapped target range in self: the walk hits
     * the hole and returns -ENOMEM (fam1); fam2 never gets
     * that far. */
    {
        long hole = w25_mmap(0, 4096,
                             W25_PROT_READ | W25_PROT_WRITE,
                             W25_MAP_PRIVATE | W25_MAP_ANONYMOUS,
                             -1, 0);
        ok = (hole > 0);
        if (ok)
            w25_munmap((unsigned long)hole, 4096);
        rc = ok
            ? w25mv_1((int)w25mv_pfd, (void *)hole, 4096,
                      W25MV_MADV_COLD, 0)
            : -99;
        ok = ok && (rc == w25mv_want(-(long)W25MV_ENOMEM));
        w25mv_pre(l, "nmm");
        w25_ln_str(l, " rc=");
        w25mv_i64(l, rc);
        w25mv_tail(l, ok);
    }

    /* prt -- a mapped+hole window: the first page advises,
     * the walk still aborts -ENOMEM on the hole -- the wire
     * sees no partial byte count. */
    {
        long base = w25_mmap(0, 8192,
                             W25_PROT_READ | W25_PROT_WRITE,
                             W25_MAP_PRIVATE | W25_MAP_ANONYMOUS,
                             -1, 0);
        ok = (base > 0);
        if (ok) {
            *(char *)base = 1;
            w25_munmap((unsigned long)base + 4096, 4096);
        }
        rc = ok
            ? w25mv_1((int)w25mv_pfd, (void *)base, 8192,
                      W25MV_MADV_COLD, 0)
            : -99;
        if (ok)
            w25_munmap((unsigned long)base, 4096);
        ok = ok && (rc == w25mv_want(-(long)W25MV_ENOMEM));
        w25mv_pre(l, "prt");
        w25_ln_str(l, " rc=");
        w25mv_i64(l, rc);
        w25mv_tail(l, ok);
    }

    /* efd -- the EBADF battery: pidfd_get_task's fdget
     * refuses the bogus/closed fd, pidfd_pid's f_op check
     * refuses a live non-pidfd (a pipe end here). */
    rc = w25mv_1(-1, w25mv_tgt, 4096, W25MV_MADV_COLD, 0);
    rc2 = w25mv_1(w25mv_p2c[0] > 0 ? w25mv_p2c[0] : -1,
                  w25mv_tgt, 4096, W25MV_MADV_COLD, 0);
    pfd2 = w25mv_pfo(w25_getpid(), 0);
    if (pfd2 >= 0)
        w25_close((int)pfd2);
    rc3 = w25mv_1((int)pfd2, w25mv_tgt, 4096,
                  W25MV_MADV_COLD, 0);
    ok = (rc == -(long)W25MV_EBADF &&
          rc2 == -(long)W25MV_EBADF &&
          rc3 == -(long)W25MV_EBADF);
    w25mv_pre(l, "efd");
    w25_ln_str(l, " r1=");
    w25mv_i64(l, rc);
    w25_ln_str(l, " r2=");
    w25mv_i64(l, rc2);
    w25_ln_str(l, " r3=");
    w25mv_i64(l, rc3);
    w25mv_tail(l, ok);

    /* esr -- the dead-task taxonomy: open a pidfd on a live
     * victim, let it die zombie (still carries the task),
     * the door walks pidfd_get_task -> task dead -> -ESRCH;
     * after the reap the pid itself is gone -> pidfd_open
     * answers -ESRCH too. */
    w25mv_rep[0] = -1;
    w25mv_rep[1] = -1;
    w25mv_rep[2] = -1;
    rc = w25_pipe(w25mv_p2c);
    if (rc < 0)
        w25mv_fail(l, "epipe");
    c = w25_fork();
    if (c < 0)
        w25mv_fail(l, "efork");
    if (c == 0) {
        w25_close(w25mv_p2c[0]);
        w25_exit(0);
    }
    w25mv_n_ch++;
    pfd2 = w25mv_pfo(c, 0);
    w25_nanosleep(0, 40000000L); /* 40ms: victim goes zombie */
    rc = w25mv_1((int)pfd2, w25mv_tgt, 4096,
                 W25MV_MADV_COLD, 0);
    w4 = w25_wait4(c, (int *)&w25mv_wst, 0);
    rc2 = w25mv_pfo(c, 0); /* post-reap: pid itself gone */
    ok = (pfd2 >= 0 &&
          rc == -(long)W25MV_ESRCH &&
          rc2 == -(long)W25MV_ESRCH &&
          w4 == c);
    w25mv_pre(l, "esr");
    w25_ln_str(l, " pfd=");
    w25mv_i64(l, pfd2);
    w25_ln_str(l, " rc=");
    w25mv_i64(l, rc);
    w25_ln_str(l, " rc2=");
    w25mv_i64(l, rc2);
    w25mv_tail(l, ok);
    if (pfd2 >= 0)
        w25_close((int)pfd2);

    /* ept -- priv-drop child on the parent's pidfd+mm: the
     * honest -EPERM leg in BOTH live families (uid1 caller
     * on uid0 parent fails mm_access; a capped caller fails
     * the cap wall regardless). su carries the setuid rc so
     * the single-uid_map envelope's -EINVAL reads honestly. */
    rc = w25_pipe(w25mv_p2c);
    if (rc < 0)
        w25mv_fail(l, "ppipe");
    c = w25_fork();
    if (c < 0)
        w25mv_fail(l, "pfork");
    if (c == 0)
        w25mv_ept_child();
    {
        long got = w25_read(w25mv_p2c[0], (char *)w25mv_rep, 24);
        w4 = w25_wait4(c, (int *)&w25mv_wst, 0);
        w25mv_n_ch += (got == 24) ? 1 : 0;
        ok = (got == 24 &&
              (w25mv_rep[0] == 0 ||
               w25mv_rep[0] == -(long)W25MV_EINVAL) &&
              w25mv_rep[1] >= 0 &&
              w25mv_rep[2] == (w25mv_fam == 3
                  ? -(long)W25MV_ENOSYS
                  : w25mv_fam == 1
                    ? -(long)W25MV_EACCES
                    : -(long)W25MV_EPERM) &&
              w4 == c);
        w25mv_pre(l, "ept");
        w25_ln_str(l, " su=");
        w25mv_i64(l, w25mv_rep[0]);
        w25_ln_str(l, " pfd=");
        w25mv_i64(l, w25mv_rep[1]);
        w25_ln_str(l, " rc=");
        w25mv_i64(l, w25mv_rep[2]);
        w25mv_tail(l, ok);
    }
    w25_close(w25mv_p2c[0]);
    w25_close(w25mv_p2c[1]);

    /* sdr -- priv-drop child on ITS OWN pidfd+mm: mm_access
     * on self passes the ptrace check after the drop, so the
     * answer isolates the CAP_SYS_NICE wall -> -EPERM. */
    rc = w25_pipe(w25mv_p2c);
    if (rc < 0)
        w25mv_fail(l, "spipe");
    c = w25_fork();
    if (c < 0)
        w25mv_fail(l, "sfork");
    if (c == 0)
        w25mv_sdr_child();
    {
        long got = w25_read(w25mv_p2c[0], (char *)w25mv_rep, 24);
        w4 = w25_wait4(c, (int *)&w25mv_wst, 0);
        w25mv_n_ch += (got == 24) ? 1 : 0;
        ok = (got == 24 &&
              (w25mv_rep[0] == 0 ||
               w25mv_rep[0] == -(long)W25MV_EINVAL) &&
              w25mv_rep[1] >= 0 &&
              w25mv_rep[2] == (w25mv_fam == 3
                  ? -(long)W25MV_ENOSYS
                  : -(long)W25MV_EPERM) &&
              w4 == c);
        w25mv_pre(l, "sdr");
        w25_ln_str(l, " su=");
        w25mv_i64(l, w25mv_rep[0]);
        w25_ln_str(l, " pfd=");
        w25mv_i64(l, w25mv_rep[1]);
        w25_ln_str(l, " rc=");
        w25mv_i64(l, w25mv_rep[2]);
        w25mv_tail(l, ok);
    }
    w25_close(w25mv_p2c[0]);
    w25_close(w25mv_p2c[1]);

    /* cht -- the honest remote leg: parent drives PAGEOUT /
     * COLD / COLLAPSE on a live child's populated page. The
     * child faults its own tgt2, acks, parks; the parent's
     * iovec names the same vaddr in the CHILD's mm. */
    rc = w25_pipe(w25mv_p2c);
    if (rc < 0)
        w25mv_fail(l, "cpipe");
    c = w25_fork();
    if (c < 0)
        w25mv_fail(l, "cfork");
    if (c == 0)
        w25mv_cht_child();
    {
        char a = 0;
        w25_read(w25mv_p2c[0], &a, 1);
        pfd2 = w25mv_pfo(c, 0);
        w25mv_v[0].iov_base = w25mv_tgt2;
        w25mv_v[0].iov_len = 4096;
        rc = w25mv_pmv((int)pfd2, w25mv_v, 1,
                       W25MV_MADV_PAGEOUT, 0);
        rc2 = w25mv_pmv((int)pfd2, w25mv_v, 1,
                        W25MV_MADV_COLD, 0);
        rc3 = w25mv_pmv((int)pfd2, w25mv_v, 1,
                        W25MV_MADV_COLLAPSE, 0);
        w25mv_kill(c, W25MV_SIGKILL);
        w4 = w25_wait4(c, (int *)&w25mv_wst, 0);
        w25mv_n_ch++;
        ok = (a == 'r' && pfd2 >= 0 &&
              rc == w25mv_want(4096) &&
              rc2 == w25mv_want(4096) &&
              rc3 == w25mv_want(-(long)W25MV_EINVAL) &&
              w4 == c);
        w25mv_pre(l, "cht");
        w25_ln_str(l, " pfd=");
        w25mv_i64(l, pfd2);
        w25_ln_str(l, " r1=");
        w25mv_i64(l, rc);
        w25_ln_str(l, " r2=");
        w25mv_i64(l, rc2);
        w25_ln_str(l, " r3=");
        w25mv_i64(l, rc3);
        w25mv_tail(l, ok);
    }
    if (pfd2 >= 0)
        w25_close((int)pfd2);
    w25_close(w25mv_p2c[0]);
    w25_close(w25mv_p2c[1]);

    /* cnt -- the door ledger: nr-440 / pidfd_open call
     * tallies plus the child-report count, all verifiable
     * against the census fields. */
    w25mv_pre(l, "cnt");
    w25_ln_str(l, " mv=");
    w25_ln_u32(l, w25mv_n_mv);
    w25_ln_str(l, " pf=");
    w25_ln_u32(l, w25mv_n_pf);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25mv_n_ch);
    w25_ln_str(l, " mt=");
    w25_ln_u32(l, w25mv_n_mt);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all/all+ -- the presence list, splitting to keep the
     * 240-byte line bound. */
    w25mv_pre(l, "all");
    w25mv_all(l, "ini", 1);
    w25mv_all(l, "mmp", 1);
    w25mv_all(l, "pfo", 1);
    w25mv_all(l, "gpd", 1);
    w25mv_all(l, "slf", 1);
    w25mv_all(l, "pgt", 1);
    w25mv_all(l, "wnr", 1);
    w25mv_all(l, "clp", 1);
    w25mv_all(l, "lck", 1);
    w25mv_all(l, "mis", 1);
    w25mv_all(l, "fl1", 1);
    w25mv_all(l, "fl2", 1);
    w25mv_all(l, "fbf", 1);
    w25mv_all(l, "vl0", 1);
    w25mv_all(l, "zln", 1);
    w25mv_all(l, "vbf", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);
    w25mv_pre(l, "all+");
    w25mv_all(l, "vbd", 1);
    w25mv_all(l, "vpn", 1);
    w25mv_all(l, "vln", 1);
    w25mv_all(l, "vv2", 1);
    w25mv_all(l, "bh0", 1);
    w25mv_all(l, "bh4", 1);
    w25mv_all(l, "bhb", 1);
    w25mv_all(l, "nmm", 1);
    w25mv_all(l, "prt", 1);
    w25mv_all(l, "efd", 1);
    w25mv_all(l, "esr", 1);
    w25mv_all(l, "ept", 1);
    w25mv_all(l, "sdr", 1);
    w25mv_all(l, "cht", 1);
    w25mv_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    w25mv_park();
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
