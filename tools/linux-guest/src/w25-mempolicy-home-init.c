/*
 * w25-mempolicy-home-init.c -- the w25-mempolicy-home lane
 * guest persona. A single-process -nostdlib static /init
 * that measures the set_mempolicy_home_node(2) door --
 * x86_64 nr 450, the FIRST dedicated home-node steering
 * surface as the measured object in the guest (landed 6.0,
 * never called anywhere in the corpus). mbind(2) (nr 237)
 * stages the vma policies the door steers; set_mempolicy
 * (nr 238) proves the process-scope policy does not attach;
 * get_mempolicy (nr 239) reads the re-aimed home node back.
 *
 * Rides the lane-local w25-mempolicy-home-uart.h door over
 * the frozen shared w25-proc-uart.h (via the w25-pt-uart.h
 * mid-layer) and emits single-line marks over COM1, read
 * back on the host side by vmm_smoke's census arms. Every
 * counted `w25hn <stage>` mark emits ONLY after its own rc
 * check; aborts go out as `w25hn fail <stage>` (the fail
 * token sits between prefix and stage so a stage-name arm
 * can never alias it); the `w25xz` hush preamble is
 * uncounted; COM1 is written only here.
 *
 * Host-probe-derived verdict table (kernel/
 * logs/w25-mempolicy-home/host-probe.log; 6.8.0-1061-aws,
 * `sudo unshare -Urn`, CONFIG_NUMA=y with one node -- the
 * degenerate single-node case). The guest's committed
 * Alpine 6.6.14-0-virt payload carries
 * __x64_sys_set_mempolicy_home_node in its kallsyms as a
 * WEAK -ENOSYS stub (no CONFIG_NUMA): every door answers
 * -38 with args unevaluated. `gpd` measures the family
 * first and every later verdict forks on it, so the wire
 * is the honest measured truth either way:
 *
 *   ini  pid=1 ppid=0 identity                                    (both)
 *   gpd  home(0x1000,len 0,node 0,fl 0) family detect  rc=0/-38
 *        len-0 short-circuits before the vma walk live
 *   arm  mbind lane range MPOL_BIND{node0}             rc=0/-38
 *   hn0  home(bound range,16384,node 0,fl 0)           rc=0/-38
 *   hnr  idempotent repeat                              rc=0/-38
 *   fl1  flags=1                                    rc=-22/-38
 *   fl2  flags=2                                    rc=-22/-38
 *   flh  flags=0x80000000                           rc=-22/-38
 *   nd1  home_node=1 (in-range, offline)            rc=-22/-38
 *   n99  home_node=99                               rc=-22/-38
 *   nmx  home_node=MAX_NUMNODES(1024)               rc=-22/-38
 *   nbg  home_node=0x100000                         rc=-22/-38
 *        (every bad-node verdict is EINVAL -- the kernel's
 *        node_online() check maps them all the same; NO
 *        ENODEV anywhere on this kernel)
 *   lz0  len 0 no-op                                   rc=0/-38
 *   lz1  len 1 (PAGE_ALIGNs up to one page)            rc=0/-38
 *   lwf  len 0xfffffffffffff000 (end wraps)         rc=-22/-38
 *   lov  len 0xffffffffffff0000 (end wraps)         rc=-22/-38
 *   ual  unaligned start base+123                   rc=-22/-38
 *   unm  fully unmapped range                       rc=-2/-38
 *        (ENOENT, NOT EFAULT: the walk iterates only
 *        existing vmas and err stays -ENOENT)
 *   nop  fresh vma, default policy                  rc=-2/-38
 *        (policy-less vmas are skipped -> -ENOENT)
 *   dfl  mbind BIND then mbind DEFAULT              rc=-2/-38
 *        (DEFAULT clears the stored policy -> -ENOENT)
 *   loc  vma policy MPOL_LOCAL                      rc=-95/-38
 *   ilv  vma policy MPOL_INTERLEAVE{node0}          rc=-95/-38
 *   prf  vma policy MPOL_PREFERRED{node0}           rc=-95/-38
 *        (only BIND and PREFERRED_MANY are steerable;
 *        every other mode is -EOPNOTSUPP)
 *   pmy  vma policy MPOL_PREFERRED_MANY{node0}         rc=0/-38
 *   pmyr get_mempolicy F_NODE|F_ADDR readback          rc=0/-38
 *        (pol reads 0 live -- single node can only
 *        re-aim at node 0)
 *   hol  two bound vmas + munmap'd middle hole         rc=0/-38
 *        (interior gaps are skipped silently)
 *   prt  bound vma + unmapped tail in range            rc=0/-38
 *   led  leading unmapped page before the vma          rc=0/-38
 *   mix  BIND vma + LOCAL vma in one range          rc=-95/-38
 *        (the LOCAL leg trips the break)
 *   prc  process-scope BIND, fresh default vma      rc=-2/-38
 *        (the process policy never attaches to vmas)
 *   ord  unaligned + flags + bad node stacked       rc=-22/-38
 *   ofl  len 0 + flags 1 (flags check wins)         rc=-22/-38
 *   ond  len 0 + bad node (node check wins)         rc=-22/-38
 *   onu  bad node + unmapped (node precedes walk)   rc=-22/-38
 *   nul  start 0 (NULL page unmapped)               rc=-2/-38
 *   cnt  ledger hn=<nr450 calls> mb=<mbind calls>
 *        mm=<mmap calls> gp=<get_mempolicy calls>
 *        sp=<set_mempolicy calls>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-mempolicy-home-uart.h"

/* The persona is single-threaded; a static arena keeps the
 * stage buffers off the stack. */
static struct w25_ln w25hn_ln;
static unsigned long w25hn_node0[4] = { 1UL, 0, 0, 0 };
static int w25hn_pol;
static unsigned long w25hn_base;
static int w25hn_eno;            /* -ENOSYS family flag         */
static unsigned long w25hn_n_hn; /* nr-450 door calls           */
static unsigned long w25hn_n_mb; /* mbind door calls            */
static unsigned long w25hn_n_mm; /* mmap door calls             */
static unsigned long w25hn_n_gp; /* get_mempolicy door calls    */
static unsigned long w25hn_n_sp; /* set_mempolicy door calls    */

/* The guest land under -ENOSYS is flat: every expectation is
 * -38 whenever the first door measured the stub. */
static long w25hn_xget(long live)
{
    return w25hn_eno ? -(long)W25HN_ENOSYS : live;
}

static void w25hn_park(void)
{
    for (;;)
        w25_pause();
}

static void w25hn_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hn fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25hn_park();
}

/* Every counted mark lands only after its own rc verdict. The
 * caller pre-checks; mark_rc prints `w25hn <s> rc=<r>
 * ok=<v>` and parks on a mismatch. */
static void w25hn_mark_rc(struct w25_ln *l, const char *stage, long rc,
                          long want)
{
    int ok = (rc == want);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hn ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25hn_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25hn_park();
}

/* mark_rc with two trailing staging-door fields (the staged
 * mbind/munmap rcs print for audit; only the measured door's
 * rc carries the verdict). */
static void w25hn_mark_rc2(struct w25_ln *l, const char *stage,
                           long rc, long want, long s1, long s2)
{
    int ok = (rc == want);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hn ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25hn_i64(l, rc);
    w25_ln_str(l, " s=");
    w25hn_i64(l, s1);
    w25_ln_str(l, ",");
    w25hn_i64(l, s2);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25hn_park();
}

static void w25hn_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* The tallied doors. */
static long w25hn_hn(unsigned long s, unsigned long n,
                     unsigned long node, unsigned long f)
{
    w25hn_n_hn++;
    return w25hn_home_node(s, n, node, f);
}

static long w25hn_mb(unsigned long addr, unsigned long len, long mode,
                     const unsigned long *nmask, unsigned long maxnode,
                     unsigned long flags)
{
    w25hn_n_mb++;
    return w25hn_mbind(addr, len, mode, nmask, maxnode, flags);
}

static long w25hn_mm(unsigned long addr, unsigned long len, int prot,
                     int flags, long fd, long off)
{
    w25hn_n_mm++;
    return w25_mmap(addr, len, prot, flags, fd, off);
}

static long w25hn_gp(int *pol, unsigned long *nmask,
                     unsigned long maxnode, unsigned long addr,
                     unsigned long flags)
{
    w25hn_n_gp++;
    return w25hn_get_mempolicy(pol, nmask, maxnode, addr, flags);
}

static long w25hn_sp(long mode, const unsigned long *nmask,
                     unsigned long maxnode)
{
    w25hn_n_sp++;
    return w25hn_set_mempolicy(mode, nmask, maxnode);
}

/* Scratch-region helper: map a fresh anonymous region then
 * run the staging mbind over it, returning the region base.
 * A map failure is a persona fault, never a door verdict --
 * fail out uncounted. */
static unsigned long w25hn_region(struct w25_ln *l, unsigned long len,
                                  long mode,
                                  const unsigned long *nmask,
                                  long *src)
{
    long b = w25hn_mm(0, len, 3 /* PROT_READ|PROT_WRITE */,
                      0x22 /* MAP_PRIVATE|MAP_ANONYMOUS */, -1, 0);
    if (b < 0)
        w25hn_fail(l, "map");
    if (src) {
        *src = w25hn_mb((unsigned long)b, len, mode, nmask, 128, 0);
        /* A live-family staging miss is still honest to
         * measure through: the door's verdict then reads off
         * the policy state the miss left behind. The field
         * print keeps the miss audible on the wire. */
    }
    return (unsigned long)b;
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the leg's
 * per-stage census. The initramfs cpio carries the /dev,
 * /proc and /sys mount-point dirs. */
static void w25hn_hush(struct w25_ln *ln)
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

void w25_main(void)
{
    struct w25_ln *l = &w25hn_ln;
    long rc, s1, s2, s3;
    unsigned long r;
    int ok;

    w25hn_hush(l);

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25hn ini pid=");
        w25hn_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25hn_i64(l, ppid);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25hn_park();
    }

    /* The lane's bound staging region: 16KiB private anon,
     * the target of every range-shaped stage that needs an
     * armed MPOL_BIND vma. */
    rc = w25hn_mm(0, 16384, 3 /* PROT_READ|PROT_WRITE */,
                  0x22 /* MAP_PRIVATE|MAP_ANONYMOUS */, -1, 0);
    if (rc < 0)
        w25hn_fail(l, "map");
    w25hn_base = (unsigned long)rc;

    /* gpd -- the family detector: len 0 on an arbitrary
     * aligned address. Live family: the node/flags/alignment
     * checks pass, end == start short-circuits before the
     * vma walk -> rc 0. -ENOSYS family: rc -38. This verdict
     * arms `w25hn_eno` for every later stage. */
    rc = w25hn_hn(0x1000, 0, 0, 0);
    w25hn_eno = (rc == -(long)W25HN_ENOSYS);
    w25hn_mark_rc(l, "gpd", rc, w25hn_xget(0));

    /* arm -- mbind the lane region MPOL_BIND{node0}. */
    rc = w25hn_mb(w25hn_base, 16384, W25HN_MPOL_BIND,
                  w25hn_node0, 128, 0);
    w25hn_mark_rc(l, "arm", rc, w25hn_xget(0));

    /* hn0 -- the nominal door: re-point the bound region's
     * home node at node 0. */
    rc = w25hn_hn(w25hn_base, 16384, 0, 0);
    w25hn_mark_rc(l, "hn0", rc, w25hn_xget(0));

    /* hnr -- the idempotent repeat. */
    rc = w25hn_hn(w25hn_base, 16384, 0, 0);
    w25hn_mark_rc(l, "hnr", rc, w25hn_xget(0));

    /* The flags battery: flags is reserved, nonzero is
     * -EINVAL on every bit position. */
    rc = w25hn_hn(w25hn_base, 16384, 0, 1);
    w25hn_mark_rc(l, "fl1", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 16384, 0, 2);
    w25hn_mark_rc(l, "fl2", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 16384, 0, 0x80000000UL);
    w25hn_mark_rc(l, "flh", rc, w25hn_xget(-(long)W25HN_EINVAL));

    /* The node battery: home_node >= MAX_NUMNODES or
     * !node_online -> -EINVAL on all of them (the kernel maps
     * offline and out-of-range identically -- no ENODEV). */
    rc = w25hn_hn(w25hn_base, 16384, 1, 0);
    w25hn_mark_rc(l, "nd1", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 16384, 99, 0);
    w25hn_mark_rc(l, "n99", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 16384, W25HN_MAX_NUMNODES, 0);
    w25hn_mark_rc(l, "nmx", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 16384, 0x100000, 0);
    w25hn_mark_rc(l, "nbg", rc, w25hn_xget(-(long)W25HN_EINVAL));

    /* The len battery: 0 is a no-op, a sub-page len rounds
     * up and still lands the update; end-wrap lens are
     * -EINVAL (not -ENOMEM on this kernel). */
    rc = w25hn_hn(w25hn_base, 0, 0, 0);
    w25hn_mark_rc(l, "lz0", rc, w25hn_xget(0));
    rc = w25hn_hn(w25hn_base, 1, 0, 0);
    w25hn_mark_rc(l, "lz1", rc, w25hn_xget(0));
    rc = w25hn_hn(w25hn_base, 0xfffffffffffff000UL, 0, 0);
    w25hn_mark_rc(l, "lwf", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 0xffffffffffff0000UL, 0, 0);
    w25hn_mark_rc(l, "lov", rc, w25hn_xget(-(long)W25HN_EINVAL));

    /* ual -- unaligned start. */
    rc = w25hn_hn(w25hn_base + 123, 16384, 0, 0);
    w25hn_mark_rc(l, "ual", rc, w25hn_xget(-(long)W25HN_EINVAL));

    /* unm -- a fully unmapped range: -ENOENT (not EFAULT). */
    rc = w25hn_hn(0x0000700000000000UL, 16384, 0, 0);
    w25hn_mark_rc(l, "unm", rc, w25hn_xget(-(long)W25HN_ENOENT));

    /* nop -- a mapped region that never got a vma policy:
     * the walk skips it -> -ENOENT. */
    r = w25hn_region(l, 16384, 0, 0, 0);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc(l, "nop", rc, w25hn_xget(-(long)W25HN_ENOENT));

    /* dfl -- mbind BIND then mbind DEFAULT: the stored vma
     * policy clears back to none -> -ENOENT. */
    r = w25hn_region(l, 16384, W25HN_MPOL_BIND, w25hn_node0, &s1);
    s2 = w25hn_mb(r, 16384, W25HN_MPOL_DEFAULT, 0, 0, 0);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc2(l, "dfl", rc, w25hn_xget(-(long)W25HN_ENOENT),
                   s1, s2);

    /* loc/ilv/prf -- vma policies outside {BIND,
     * PREFERRED_MANY}: -EOPNOTSUPP. */
    r = w25hn_region(l, 16384, W25HN_MPOL_LOCAL, 0, &s1);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc2(l, "loc", rc, w25hn_xget(-(long)W25HN_EOPNOTSUPP),
                   s1, 0);
    r = w25hn_region(l, 16384, W25HN_MPOL_INTERLEAVE,
                     w25hn_node0, &s1);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc2(l, "ilv", rc, w25hn_xget(-(long)W25HN_EOPNOTSUPP),
                   s1, 0);
    r = w25hn_region(l, 16384, W25HN_MPOL_PREFERRED,
                     w25hn_node0, &s1);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc2(l, "prf", rc, w25hn_xget(-(long)W25HN_EOPNOTSUPP),
                   s1, 0);

    /* pmy -- the other steerable mode. */
    r = w25hn_region(l, 16384, W25HN_MPOL_PREFERRED_MANY,
                     w25hn_node0, &s1);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc2(l, "pmy", rc, w25hn_xget(0), s1, 0);

    /* pmyr -- get_mempolicy F_NODE|F_ADDR over that region
     * reads the re-aimed home node back (0 live). */
    w25hn_pol = -1;
    rc = w25hn_gp(&w25hn_pol, 0, 0, r,
                  W25HN_F_NODE | W25HN_F_ADDR);
    ok = (rc == w25hn_xget(0)) && (w25hn_eno || w25hn_pol == 0);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hn pmyr rc=");
    w25hn_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25hn_i64(l, w25hn_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25hn_park();

    /* hol -- a real interior hole: map 48KiB, drop the
     * middle 16KiB, bind both surviving vmas, steer the
     * whole range. The walk iterates only existing vmas --
     * the gap is skipped and the verdict is 0. */
    s1 = w25hn_mm(0, 49152, 3 /* PROT_READ|PROT_WRITE */,
                  0x22 /* MAP_PRIVATE|MAP_ANONYMOUS */, -1, 0);
    if (s1 < 0)
        w25hn_fail(l, "map");
    r = (unsigned long)s1;
    s1 = w25_munmap(r + 16384, 16384);
    s2 = w25hn_mb(r, 16384, W25HN_MPOL_BIND, w25hn_node0, 128, 0);
    s3 = w25hn_mb(r + 32768, 16384, W25HN_MPOL_BIND,
                  w25hn_node0, 128, 0);
    rc = w25hn_hn(r, 49152, 0, 0);
    w25hn_mark_rc2(l, "hol", rc, w25hn_xget(0), s1, s2 + s3);

    /* prt -- the bound region plus a 48KiB unmapped tail:
     * the tail has no vma, the covered vma steers fine. */
    rc = w25hn_hn(w25hn_base, 65536, 0, 0);
    w25hn_mark_rc(l, "prt", rc, w25hn_xget(0));

    /* led -- a leading unmapped page before the vma. */
    rc = w25hn_hn(w25hn_base - 4096, 20480, 0, 0);
    w25hn_mark_rc(l, "led", rc, w25hn_xget(0));

    /* mix -- one range covering a BIND vma and a LOCAL vma:
     * the LOCAL leg trips -EOPNOTSUPP. */
    s1 = w25hn_mm(0, 32768, 3 /* PROT_READ|PROT_WRITE */,
                  0x22 /* MAP_PRIVATE|MAP_ANONYMOUS */, -1, 0);
    if (s1 < 0)
        w25hn_fail(l, "map");
    r = (unsigned long)s1;
    s1 = w25hn_mb(r, 16384, W25HN_MPOL_BIND, w25hn_node0, 128, 0);
    s2 = w25hn_mb(r + 16384, 16384, W25HN_MPOL_LOCAL, 0, 0, 0);
    rc = w25hn_hn(r, 32768, 0, 0);
    w25hn_mark_rc2(l, "mix", rc, w25hn_xget(-(long)W25HN_EOPNOTSUPP),
                   s1, s2);

    /* prc -- arm the PROCESS-scope policy then steer a fresh
     * default-policy vma: the process policy never attaches
     * to the vma -> -ENOENT. Restore the default after. */
    s1 = w25hn_sp(W25HN_MPOL_BIND, w25hn_node0, 128);
    r = w25hn_region(l, 16384, 0, 0, 0);
    rc = w25hn_hn(r, 16384, 0, 0);
    w25hn_mark_rc2(l, "prc", rc, w25hn_xget(-(long)W25HN_ENOENT),
                   s1, 0);
    rc = w25hn_sp(W25HN_MPOL_DEFAULT, 0, 0);
    if (rc != w25hn_xget(0))
        w25hn_fail(l, "rst");

    /* ord/ofl/ond/onu -- the stacked refusals: which check
     * fires is unobservable, but the ordering the marks
     * prove is that all four land EINVAL. */
    rc = w25hn_hn(w25hn_base + 123, 16384, 99, 1);
    w25hn_mark_rc(l, "ord", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 0, 0, 1);
    w25hn_mark_rc(l, "ofl", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(w25hn_base, 0, 99, 0);
    w25hn_mark_rc(l, "ond", rc, w25hn_xget(-(long)W25HN_EINVAL));
    rc = w25hn_hn(0x0000700000000000UL, 16384, 99, 0);
    w25hn_mark_rc(l, "onu", rc, w25hn_xget(-(long)W25HN_EINVAL));

    /* nul -- start 0: the NULL page is unmapped. */
    rc = w25hn_hn(0, 4096, 0, 0);
    w25hn_mark_rc(l, "nul", rc, w25hn_xget(-(long)W25HN_ENOENT));

    /* cnt -- the door ledger: nr-450 / mbind / mmap /
     * get_mempolicy / set_mempolicy call counts. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hn cnt hn=");
    w25_ln_u32(l, w25hn_n_hn);
    w25_ln_str(l, " mb=");
    w25_ln_u32(l, w25hn_n_mb);
    w25_ln_str(l, " mm=");
    w25_ln_u32(l, w25hn_n_mm);
    w25_ln_str(l, " gp=");
    w25_ln_u32(l, w25hn_n_gp);
    w25_ln_str(l, " sp=");
    w25_ln_u32(l, w25hn_n_sp);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hn all");
    w25hn_all(l, "ini", 1);
    w25hn_all(l, "gpd", 1);
    w25hn_all(l, "arm", 1);
    w25hn_all(l, "hn0", 1);
    w25hn_all(l, "hnr", 1);
    w25hn_all(l, "fl1", 1);
    w25hn_all(l, "fl2", 1);
    w25hn_all(l, "flh", 1);
    w25hn_all(l, "nd1", 1);
    w25hn_all(l, "n99", 1);
    w25hn_all(l, "nmx", 1);
    w25hn_all(l, "nbg", 1);
    w25hn_all(l, "lz0", 1);
    w25hn_all(l, "lz1", 1);
    w25hn_all(l, "lwf", 1);
    w25hn_all(l, "lov", 1);
    w25hn_all(l, "ual", 1);
    w25hn_all(l, "unm", 1);
    w25hn_all(l, "nop", 1);
    w25hn_all(l, "dfl", 1);
    w25hn_all(l, "loc", 1);
    w25hn_all(l, "ilv", 1);
    w25hn_all(l, "prf", 1);
    w25hn_all(l, "pmy", 1);
    w25hn_all(l, "pmyr", 1);
    w25hn_all(l, "hol", 1);
    w25hn_all(l, "prt", 1);
    w25hn_all(l, "led", 1);
    w25hn_all(l, "mix", 1);
    w25hn_all(l, "prc", 1);
    w25hn_all(l, "ord", 1);
    w25hn_all(l, "ofl", 1);
    w25hn_all(l, "ond", 1);
    w25hn_all(l, "onu", 1);
    w25hn_all(l, "nul", 1);
    w25hn_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25hn_park();
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
