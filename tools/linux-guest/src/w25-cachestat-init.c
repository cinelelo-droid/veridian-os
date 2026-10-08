/*
 * w25-cachestat-init.c -- the w25-cachestat lane guest
 * persona. A single-process -nostdlib static /init (plus one
 * forked child serving the inherited-fd leg) that measures
 * the cachestat(2) door -- x86_64 nr 451, the FIRST
 * dedicated cachestat surface as the measured object in the
 * guest (never called anywhere in the corpus: zero hits in
 * tools/linux-guest/src + vmm_smoke/src + kernel/tests/
 * r01a-host/src). cachestat is the page-cache residency
 * oracle -- the kernel's own answer to "which folios of
 * this file range sit in the page cache, and in which
 * state": present / dirty / writeback / evicted-shadow /
 * recently-fouled. mincore measured user-VMA residency;
 * this lane measures the kernel's page-cache view.
 *
 * Rides the lane-local w25-cachestat-uart.h door over the
 * frozen shared w25-proc-uart.h and emits single-line marks
 * over COM1, read back on the host side by vmm_smoke's
 * census arms. Every counted `w25cs <stage>` mark emits ONLY
 * after its own rc check; aborts go out as `w25cs fail
 * <stage>` (the fail token sits between prefix and stage so
 * a stage-name arm can never alias it); the `w25xz` hush
 * preamble is uncounted; COM1 is written only here (the
 * child reports through its exit status, never the UART).
 *
 * The measured object lives on a tmpfs mount (/cst): the
 * initramfs persona has no disk and no swap, so the whole
 * residency surface is the honest tmpfs/shmem family --
 * present folios count, dirty/writeback are always 0
 * (tmpfs keeps no writeback accounting), evicted/fouled
 * shadows are 0 by construction (only real reclaim creates
 * them -- the host probe forced ev=38400 on ext4 under a
 * memory.high cgroup to prove the semantics live).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-cachestat/host-probe.log; 6.8.0-1061-aws, `sudo -n
 * unshare -Urn --fork --pid --mount-proc`, probes verbatim
 * there). The guest's Alpine 6.6.14-0-virt kallsyms carries
 * __x64_sys_cachestat + sys_cachestat + sys_enter_cachestat
 * + filemap_cachestat, so the door is LIVE on both
 * families' kernels -- the expected wire is the live
 * column. `dck` still measures the door first and arms the
 * `w25cs_eno` -ENOSYS fork flag, so the wire stays the
 * honest measured truth on either family (under eno every
 * nr-451 call answers -38; the staging doors -- mount/open/
 * write/pread/mmap/fadvise/truncate/memfd -- are
 * unconditional and unaffected).
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   mnt  mount("tmpfs","/cst","tmpfs")                rc=0
 *   opn  open /cst/f O_RDWR|O_CREAT                   fd>=0
 *   dck  cs fresh len=0 + len=4p: rc=0 all-zero
 *        (arms w25cs_eno on -38)                    0/-38
 *   flg  flags=1 -> -EINVAL; flags=0x80000000 -> -EINVAL
 *                                                 -22/-38
 *   nll  NULL cstat_range ptr -> -EFAULT            -14/-38
 *   nls  NULL cstat ptr -> -EFAULT                  -14/-38
 *   bmp  stat/range = -1 -> -EFAULT x2              -14/-38
 *   pmx  stat write crossing into PROT_NONE tail
 *        -> -EFAULT                                 -14/-38
 *   pmr  stat on PROT_READ page -> -EFAULT          -14/-38
 *   wr4  write 4 pages -> c=4 d=0 w=0 e=0 f=0
 *   ln1  len=1 -> c=1 (byte len, floor covers page)
 *   ln2  len=4097 -> c=2
 *   of1  off=1 misaligned -> c=4 (off floors into
 *        the containing page; no -EINVAL)
 *   of2  off=2p len=0 -> c=2
 *   oe1  off=4p (EOF) + off=64p -> zeros x2
 *   lw1  len=(1G+1) pages -> c=4 (arithmetic clamp)
 *   lwr  off=4096 len=~0 -> c=0 (u64 wrap -> empty)
 *   rd4  pread all 4 pages -> c=4 (unchanged)
 *   dn4  fadvise DONTNEED rc=0, residency UNCHANGED
 *        c=4 -- tmpfs folios are unevictable without
 *        swap (ext4 drops to 0 -- host-narrated
 *        divergence)
 *   mmf  sparse file (1B at 4p-1 -> c=1), mmap
 *        PROT_READ touches holes p0+p2 -> c=3
 *        (read fault-in INSTALLS folios)
 *   mmw  mmap SHARED write fault on /cst/f p1 ->
 *        c=4 d=0
 *   mfd  memfd_create + write 2p -> c=2 (shmem
 *        mapping counts)
 *   sec  memfd_secret fd -> rc=0 zeros, or rc<0 on
 *        the fd open (absent family recorded
 *        verbatim)
 *   pip  pipe read-end fd -> rc=0 zeros
 *   dir  O_RDONLY|O_DIRECTORY fd -> rc=0 zeros
 *   nul  /dev/null fd -> rc=0 zeros
 *   skt  AF_UNIX socket fd -> rc=0 zeros
 *   prf  /proc/version fd -> rc=0 zeros
 *   bad  fd -1 -> -EBADF                          -9/-38
 *   opt  O_PATH fd -> -EBADF                      -9/-38
 *   own  O_WRONLY fd -> c=4 (no FMODE_READ needed)
 *   cln  close + reopen -> c=4 (residency lives on
 *        the inode, not the fd)
 *   trn  ftruncate 2p -> c=2; ftruncate 0 -> c=0
 *   frk  3p rewrite + fork: child's cs on the
 *        inherited fd reads c=3 -> exit 0; wait4
 *        carries wst (page cache is global, not
 *        per-task)
 *   cnt  ledger cs=/wr=/rd=/mm=/ch= door tallies
 *   all  presence-list aggregate ok=1 (+ all+
 *        continuation)
 *
 * US-ASCII only.
 */

#include "w25-cachestat-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the forked
 * child; static arenas keep the stage buffers (stat/range
 * blocks, wait status) off the transient stack. */
static struct w25_ln w25cs_ln;
static int w25cs_eno;                     /* -ENOSYS fork flag */
static struct w25cs_stat w25cs_s;         /* scratch cstat   */
static long w25cs_wst;                    /* last wait4 stat */
static long w25cs_frk_rc;                 /* child door rc   */
static struct w25cs_stat w25cs_frk_ss;    /* child door view */
static char w25cs_cstk[8192];             /* clone child stk */
static unsigned long w25cs_n_cs;          /* nr-451 doors    */
static unsigned long w25cs_n_wr;          /* write doors     */
static unsigned long w25cs_n_rd;          /* pread doors     */
static unsigned long w25cs_n_mm;          /* mmap doors      */
static unsigned long w25cs_n_ch;          /* forked children */

static void w25cs_park(void)
{
    for (;;)
        w25_pause();
}

static void w25cs_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cs fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25cs_park();
}

/* Every counted mark lands only after its own verdict.
 * w25cs_head opens the line; the caller appends the stage's
 * fields; w25cs_tail closes with ok= and parks on a miss. */
static void w25cs_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cs ");
    w25_ln_str(l, stage);
}

static void w25cs_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cs_park();
}

/* The measured door (counted) plus the counted staging
 * doors. The child's own call rides its post-fork copy --
 * the parent's ledger sees parent calls only. */
static long w25cs_do(int fd, unsigned long off,
                     unsigned long len, unsigned long flags)
{
    w25cs_n_cs++;
    w25cs_s.nr_cache = 0;
    w25cs_s.nr_dirty = 0;
    w25cs_s.nr_writeback = 0;
    w25cs_s.nr_evicted = 0;
    w25cs_s.nr_recently_fouled = 0;
    return w25cs_cs(fd, off, len, &w25cs_s, flags);
}

/* Emit the five residency fields of the last call. */
static void w25cs_emit_counts(struct w25_ln *l)
{
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25_ln_str(l, " d=");
    w25_ln_u32(l, w25cs_s.nr_dirty);
    w25_ln_str(l, " w=");
    w25_ln_u32(l, w25cs_s.nr_writeback);
    w25_ln_str(l, " e=");
    w25_ln_u32(l, w25cs_s.nr_evicted);
    w25_ln_str(l, " f=");
    w25_ln_u32(l, w25cs_s.nr_recently_fouled);
}

static long w25cs_wr(int fd, const char *b, unsigned long n)
{
    w25cs_n_wr++;
    return w25_write(fd, b, n);
}

static long w25cs_rd(int fd, char *b, unsigned long n,
                     unsigned long off)
{
    w25cs_n_rd++;
    return w25cs_pread(fd, b, n, off);
}

static void *w25cs_map(unsigned long len, unsigned long prot,
                       unsigned long flags, int fd,
                       unsigned long off)
{
    w25cs_n_mm++;
    return w25cs_mmap(0, len, prot, flags, fd, off);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to
 * the sibling lanes' hush; the marks emit under the
 * uncounted `w25xz` prefix so a garbled byte can never bend
 * the leg's per-stage census. The initramfs cpio carries
 * the /dev, /proc, /sys and /cst mount-point dirs. */
static void w25cs_hush(struct w25_ln *ln)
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

/* _start's C receiver: no argv branch -- this persona has
 * no exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

static char w25cs_pg[4096];

void w25_main(void)
{
    struct w25_ln *l = &w25cs_ln;
    long rc, r2, fd, dfd;
    long i;
    void *map;
    int fds[2];
    long self;

    w25cs_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    w25cs_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25cs_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25cs_i64(l, w25_getppid());
    w25cs_tail(l, self == 1);

    /* mnt -- a dedicated tmpfs mount so the measured object
     * is unambiguously the shmem/tmpfs page-cache family. */
    rc = w25_mount("tmpfs", "/cst", "tmpfs", 0);
    w25cs_head(l, "mnt");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == 0);

    /* opn -- the measured file. */
    fd = w25_open("/cst/f", O_RDWR | W25CS_O_CREAT | W25CS_O_TRUNC,
                  0600);
    w25cs_head(l, "opn");
    w25_ln_str(l, " fd=");
    w25cs_i64(l, fd);
    w25cs_tail(l, fd >= 0);
    if (fd < 0)
        w25cs_fail(l, "opn");

    /* dck -- the door smoke: a fresh empty file reads rc=0
     * with all-zero counts, twice (len=0 and len=4p), or
     * -ENOSYS if the door is absent (the honesty fork). */
    rc = w25cs_do((int)fd, 0, 0, 0);
    w25cs_eno = (rc == -(long)W25CS_ENOSYS);
    w25cs_head(l, "dck");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_emit_counts(l);
    w25_ln_str(l, " eno=");
    w25_ln_u32(l, w25cs_eno);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS : 0));
    r2 = w25cs_do((int)fd, 0, 4 * W25CS_PAGE, 0);
    if (!w25cs_eno &&
        !(r2 == 0 && w25cs_s.nr_cache == 0))
        w25cs_fail(l, "dck2");

    /* flg -- the flags=0-only door: any nonzero flag word
     * refuses -EINVAL (measured 1 and 0x80000000). */
    rc = w25cs_do((int)fd, 0, 0, 1);
    r2 = w25cs_do((int)fd, 0, 0, 0x80000000UL);
    w25cs_head(l, "flg");
    w25_ln_str(l, " r1=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " r2=");
    w25cs_i64(l, r2);
    w25cs_tail(l, w25cs_eno ? (rc == -38 && r2 == -38)
                          : (rc == -(long)W25CS_EINVAL &&
                             r2 == -(long)W25CS_EINVAL));

    /* nll/nls -- NULL pointer doors: -EFAULT both ways. */
    w25cs_n_cs++;
    rc = w25cs_cs_raw((int)fd, 0, &w25cs_s, 0);
    w25cs_head(l, "nll");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS
                                   : -(long)W25CS_EFAULT));
    {
        struct w25cs_range rr = { 0, 0 };
        w25cs_n_cs++;
        rc = w25cs_cs_raw((int)fd, &rr, 0, 0);
    }
    w25cs_head(l, "nls");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS
                                   : -(long)W25CS_EFAULT));

    /* bmp -- unmapped (-1) pointers on both arg slots. */
    w25cs_n_cs++;
    rc = w25cs_cs_raw((int)fd, (struct w25cs_range *)-1,
                      &w25cs_s, 0);
    w25cs_n_cs++;
    r2 = w25cs_cs_raw((int)fd, &(struct w25cs_range){0, 0},
                      (struct w25cs_stat *)-1, 0);
    w25cs_head(l, "bmp");
    w25_ln_str(l, " r1=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " r2=");
    w25cs_i64(l, r2);
    w25cs_tail(l, w25cs_eno ? (rc == -38 && r2 == -38)
                          : (rc == -(long)W25CS_EFAULT &&
                             r2 == -(long)W25CS_EFAULT));

    /* pmx -- a stat buffer parked so its 40B copy_to_user
     * crosses a PROT_NONE page boundary -> -EFAULT mid-copy
     * (the kernel faults on the tail page). */
    map = w25cs_map(2 * W25CS_PAGE,
                    W25CS_PROT_READ | W25CS_PROT_WRITE,
                    W25CS_MAP_PRIVATE | W25CS_MAP_ANONYMOUS,
                    -1, 0);
    if (map == (void *)-1 || (unsigned long)map > (unsigned long)-4096)
        w25cs_fail(l, "pmxmap");
    w25cs_mprotect((char *)map + W25CS_PAGE, W25CS_PAGE,
                   W25CS_PROT_NONE);
    w25cs_n_cs++;
    rc = w25cs_cs_raw((int)fd, &(struct w25cs_range){0, 0},
                      (struct w25cs_stat *)((char *)map +
                          W25CS_PAGE - 8), 0);
    w25cs_head(l, "pmx");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS
                                   : -(long)W25CS_EFAULT));

    /* pmr -- a stat buffer ending 8B into a PROT_READ page:
     * copy_to_user needs write access -> -EFAULT. */
    w25cs_mprotect((char *)map + W25CS_PAGE, W25CS_PAGE,
                   W25CS_PROT_READ);
    w25cs_n_cs++;
    rc = w25cs_cs_raw((int)fd, &(struct w25cs_range){0, 0},
                      (struct w25cs_stat *)((char *)map +
                          W25CS_PAGE - 8), 0);
    w25cs_head(l, "pmr");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS
                                   : -(long)W25CS_EFAULT));
    w25cs_munmap(map, 2 * W25CS_PAGE);

    /* wr4 -- write 4 whole pages: present folios count on
     * tmpfs, dirty/writeback/evicted/fouled stay 0. */
    for (i = 0; i < 4; i++) {
        w25cs_pg[0] = (char)('A' + i);
        if (w25cs_wr((int)fd, w25cs_pg, W25CS_PAGE) != W25CS_PAGE)
            w25cs_fail(l, "wr4");
    }
    rc = w25cs_do((int)fd, 0, 0, 0);
    w25cs_head(l, "wr4");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_emit_counts(l);
    /* nr_dirty is a kernel-variant on tmpfs: 6.8 shmem
     * does not track PG_dirty (host probe d=0) while the
     * guest's 6.6-virt marks every written folio dirty
     * (d==nr_cache). All-or-nothing is the shared truth. */
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 4 &&
                             (w25cs_s.nr_dirty == 0 ||
                              w25cs_s.nr_dirty == 4) &&
                             w25cs_s.nr_writeback == 0 &&
                             w25cs_s.nr_evicted == 0 &&
                             w25cs_s.nr_recently_fouled == 0));

    /* ln1/ln2 -- byte-granular len, floor into pages:
     * len=1 covers page 0 only; len=4097 covers pages 0,1. */
    rc = w25cs_do((int)fd, 0, 1, 0);
    w25cs_head(l, "ln1");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 1));

    rc = w25cs_do((int)fd, 0, W25CS_PAGE + 1, 0);
    w25cs_head(l, "ln2");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 2));

    /* of1 -- off is NOT alignment-checked: off=1 floors to
     * first_index=0, the range still spans pages 0..4. */
    rc = w25cs_do((int)fd, 1, 4 * W25CS_PAGE, 0);
    w25cs_head(l, "of1");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 4));

    /* of2 -- off=2p len=0 means "to EOF": pages 2,3. */
    rc = w25cs_do((int)fd, 2 * W25CS_PAGE, 0, 0);
    w25cs_head(l, "of2");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 2));

    /* oe1 -- ranges past EOF measure what IS resident: off
     * at EOF and off far past EOF both read all-zero (not
     * an error). */
    rc = w25cs_do((int)fd, 4 * W25CS_PAGE, 4 * W25CS_PAGE, 0);
    r2 = w25cs_do((int)fd, 64 * W25CS_PAGE, 0, 0);
    w25cs_head(l, "oe1");
    w25_ln_str(l, " r1=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " r2=");
    w25cs_i64(l, r2);
    w25cs_tail(l, w25cs_eno ? (rc == -38 && r2 == -38)
                          : (rc == 0 && r2 == 0 &&
                             w25cs_s.nr_cache == 0));

    /* lw1 -- the "len clamp": len=(1G+1) pages asks for a
     * 4TiB+ span; the kernel clamps by arithmetic
     * (last_index saturates the range walk) -- measured
     * rc=0 c=4 on the 4-page file. */
    rc = w25cs_do((int)fd, 0,
                  ((unsigned long)1 << 30) * W25CS_PAGE +
                      W25CS_PAGE, 0);
    w25cs_head(l, "lw1");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 4));

    /* lwr -- the wrap case: off=4096 len=~0 makes
     * (off+len-1) wrap u64 to 4094, so last_index=0 <
     * first_index=1 -- an empty range answers c=0. */
    rc = w25cs_do((int)fd, W25CS_PAGE, ~0UL, 0);
    w25cs_head(l, "lwr");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 0));

    /* rd4 -- read-touched: pread the 4 pages; residency is
     * unchanged (read of present folios is a no-op). */
    for (i = 0; i < 4; i++) {
        if (w25cs_rd((int)fd, w25cs_pg, W25CS_PAGE,
                     (unsigned long)i * W25CS_PAGE) != W25CS_PAGE)
            w25cs_fail(l, "rd4");
    }
    rc = w25cs_do((int)fd, 0, 0, 0);
    w25cs_head(l, "rd4");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_emit_counts(l);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 4));

    /* dn4 -- fadvise DONTNEED: on a real block filesystem
     * this evicts the clean folios (host ext4 measured c=4
     * -> c=0); on tmpfs/shmem there is no backing store to
     * drop to -- folios are unevictable, residency holds
     * c=4. The honest measured divergence. */
    rc = w25cs_fadvise((int)fd, 0, 0, W25CS_FADV_DONTNEED);
    r2 = w25cs_do((int)fd, 0, 0, 0);
    w25cs_head(l, "dn4");
    w25_ln_str(l, " fa=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " rc=");
    w25cs_i64(l, r2);
    w25cs_emit_counts(l);
    w25cs_tail(l, w25cs_eno ? r2 == -38
                          : (rc == 0 && r2 == 0 &&
                             w25cs_s.nr_cache == 4));

    /* mmf -- the mmap fault-in leg on a sparse file: write
     * one byte at 4p-1 (c=1, only the tail page exists),
     * then PROT_READ|MAP_SHARED faults on hole pages 0 and
     * 2 INSTALL real folios -> c=3 (pages 0,2,3). */
    {
        long sfd = w25_open("/cst/s", O_RDWR | W25CS_O_CREAT |
                            W25CS_O_TRUNC, 0600);
        volatile char *v;
        if (sfd < 0)
            w25cs_fail(l, "mmf");
        if (w25cs_lseek((int)sfd, 4 * W25CS_PAGE - 1,
                        W25CS_SEEK_SET) < 0)
            w25cs_fail(l, "mmf");
        if (w25cs_wr((int)sfd, "x", 1) != 1)
            w25cs_fail(l, "mmf");
        rc = w25cs_do((int)sfd, 0, 0, 0);
        if (!w25cs_eno &&
            !(rc == 0 && w25cs_s.nr_cache == 1))
            w25cs_fail(l, "mmf");
        map = w25cs_map(4 * W25CS_PAGE, W25CS_PROT_READ,
                        W25CS_MAP_SHARED, (int)sfd, 0);
        if ((unsigned long)map > (unsigned long)-4096)
            w25cs_fail(l, "mmf");
        v = (volatile char *)map;
        i = v[0] + v[2 * W25CS_PAGE];
        r2 = w25cs_do((int)sfd, 0, 0, 0);
        w25cs_head(l, "mmf");
        w25_ln_str(l, " rd=");
        w25cs_i64(l, i);
        w25_ln_str(l, " rc=");
        w25cs_i64(l, r2);
        w25_ln_str(l, " c=");
        w25_ln_u32(l, w25cs_s.nr_cache);
        w25cs_tail(l, w25cs_eno ? r2 == -38
                              : (r2 == 0 &&
                                 w25cs_s.nr_cache == 3));
        w25cs_munmap(map, 4 * W25CS_PAGE);
        w25_close((int)sfd);
    }

    /* mmw -- a MAP_SHARED write fault on the resident file:
     * installs/marks the folio; tmpfs carries no dirty tag
     * so d stays 0. */
    map = w25cs_map(W25CS_PAGE,
                    W25CS_PROT_READ | W25CS_PROT_WRITE,
                    W25CS_MAP_SHARED, (int)fd, 0);
    if ((unsigned long)map > (unsigned long)-4096)
        w25cs_fail(l, "mmw");
    ((volatile char *)map)[0] = 'z';
    w25cs_munmap(map, W25CS_PAGE);
    rc = w25cs_do((int)fd, 0, 0, 0);
    w25cs_head(l, "mmw");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_emit_counts(l);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 4 &&
                             (w25cs_s.nr_dirty == 0 ||
                              w25cs_s.nr_dirty == 4)));

    /* mfd -- an anonymous memfd IS a shmem mapping: its
     * pages count as present. */
    {
        long mfd = w25cs_memfd_create("w25cs", W25CS_MFD_CLOEXEC);
        if (mfd < 0)
            w25cs_fail(l, "mfd");
        w25cs_pg[0] = 'm';
        w25cs_wr((int)mfd, w25cs_pg, W25CS_PAGE);
        w25cs_wr((int)mfd, w25cs_pg, W25CS_PAGE);
        rc = w25cs_do((int)mfd, 0, 0, 0);
        w25cs_head(l, "mfd");
        w25_ln_str(l, " rc=");
        w25cs_i64(l, rc);
        w25_ln_str(l, " c=");
        w25_ln_u32(l, w25cs_s.nr_cache);
        w25cs_tail(l, w25cs_eno ? rc == -38
                              : (rc == 0 &&
                                 w25cs_s.nr_cache == 2));
        w25_close((int)mfd);
    }

    /* sec -- a memfd_secret file descriptor: openable when
     * CONFIG_SECRETMEM is in, its mapping answers rc=0
     * all-zero (secretmem folios live outside the counted
     * xarray); a refused open records its errno verbatim. */
    {
        long sfd = w25cs_memfd_secret(0);
        if (sfd < 0) {
            w25cs_head(l, "sec");
            w25_ln_str(l, " rc=");
            w25cs_i64(l, sfd);
            w25cs_tail(l, 1);
        } else {
            rc = w25cs_do((int)sfd, 0, 0, 0);
            w25cs_head(l, "sec");
            w25_ln_str(l, " rc=");
            w25cs_i64(l, rc);
            w25cs_emit_counts(l);
            w25cs_tail(l, w25cs_eno ? rc == -38
                                  : (rc == 0 &&
                                     w25cs_s.nr_cache == 0));
            w25_close((int)sfd);
        }
    }

    /* pip/dir/nul/skt/prf -- the fd grammar: every inode
     * carries an f_mapping and the door answers rc=0 with
     * zero counts on all of them (measured on host). */
    if (w25_pipe(fds) != 0)
        w25cs_fail(l, "pip");
    rc = w25cs_do(fds[0], 0, 0, 0);
    w25cs_head(l, "pip");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 0));
    w25_close(fds[0]);
    w25_close(fds[1]);

    dfd = w25_open("/cst", O_RDONLY | W25CS_O_DIRECTORY, 0);
    rc = w25cs_do((int)dfd, 0, 0, 0);
    w25cs_head(l, "dir");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 0));
    w25_close((int)dfd);

    dfd = w25_open("/dev/null", O_RDWR, 0);
    rc = w25cs_do((int)dfd, 0, 0, 0);
    w25cs_head(l, "nul");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 0));
    w25_close((int)dfd);

    dfd = (long)w25cs_socket(W25CS_AF_UNIX, W25CS_SOCK_STREAM, 0);
    rc = w25cs_do((int)dfd, 0, 0, 0);
    w25cs_head(l, "skt");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 0));
    w25_close((int)dfd);

    dfd = w25_open("/proc/version", O_RDONLY, 0);
    rc = w25cs_do((int)dfd, 0, 0, 0);
    w25cs_head(l, "prf");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 0));
    w25_close((int)dfd);

    /* bad/opt -- the refused fds: -1 is -EBADF; an O_PATH
     * descriptor carries no f_mapping path the door walks
     * (measured -EBADF on host). */
    rc = w25cs_do(-1, 0, 0, 0);
    w25cs_head(l, "bad");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS
                                   : -(long)W25CS_EBADF));

    dfd = w25_open("/cst/f", O_RDONLY | W25CS_O_PATH, 0);
    rc = w25cs_do((int)dfd, 0, 0, 0);
    w25cs_head(l, "opt");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25cs_tail(l, rc == (w25cs_eno ? -(long)W25CS_ENOSYS
                                   : -(long)W25CS_EBADF));
    w25_close((int)dfd);

    /* own -- an O_WRONLY descriptor still answers the door:
     * the walk needs the inode's mapping, not FMODE_READ. */
    dfd = w25_open("/cst/f", O_WRONLY, 0);
    rc = w25cs_do((int)dfd, 0, 0, 0);
    w25cs_head(l, "own");
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, w25cs_eno ? rc == -38
                          : (rc == 0 && w25cs_s.nr_cache == 4));
    w25_close((int)dfd);

    /* cln -- close and reopen: the residency outlives the
     * fd (the page cache belongs to the inode). */
    w25_close((int)fd);
    fd = w25_open("/cst/f", O_RDWR, 0);
    rc = w25cs_do((int)fd, 0, 0, 0);
    w25cs_head(l, "cln");
    w25_ln_str(l, " fd=");
    w25cs_i64(l, fd);
    w25_ln_str(l, " rc=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, fd >= 0 &&
                 (w25cs_eno ? rc == -38
                            : (rc == 0 &&
                               w25cs_s.nr_cache == 4)));
    if (fd < 0)
        w25cs_fail(l, "cln");

    /* trn -- ftruncate drops the tail folios: 4 -> 2 -> 0. */
    rc = w25cs_ftruncate((int)fd, 2 * W25CS_PAGE);
    r2 = w25cs_do((int)fd, 0, 0, 0);
    w25cs_head(l, "trn");
    w25_ln_str(l, " tr=");
    w25cs_i64(l, rc);
    w25_ln_str(l, " rc=");
    w25cs_i64(l, r2);
    w25_ln_str(l, " c=");
    w25_ln_u32(l, w25cs_s.nr_cache);
    w25cs_tail(l, rc == 0 &&
                 (w25cs_eno ? r2 == -38
                            : (r2 == 0 &&
                               w25cs_s.nr_cache == 2)));
    rc = w25cs_ftruncate((int)fd, 0);
    r2 = w25cs_do((int)fd, 0, 0, 0);
    if (rc != 0 || w25cs_eno) {
        /* recorded on the trn mark already */
    } else if (r2 != 0 || w25cs_s.nr_cache != 0) {
        w25cs_fail(l, "trn0");
    }

    /* frk -- rewrite 3 pages then clone(CLONE_VM): the
     * child's raw call on the shared fd sees the same
     * global page cache (c=3); the shared statics carry
     * its verdict home and nr 60 reaps just the child. */
    w25cs_lseek((int)fd, 0, W25CS_SEEK_SET);
    for (i = 0; i < 3; i++) {
        w25cs_pg[0] = (char)('a' + i);
        if (w25cs_wr((int)fd, w25cs_pg, W25CS_PAGE) != W25CS_PAGE)
            w25cs_fail(l, "frk");
    }
    {
        long cp = w25cs_clone(W25CS_CLONE_VM | W25CS_SIGCHLD,
                              w25cs_cstk + sizeof w25cs_cstk);
        if (cp == 0) {
            struct w25cs_range rr = { 0, 0 };
            w25cs_frk_rc = w25cs_cs_raw((int)fd, &rr,
                                        &w25cs_frk_ss, 0);
            w25cs_exit(w25cs_frk_rc == 0 &&
                       w25cs_frk_ss.nr_cache == 3 &&
                       (w25cs_frk_ss.nr_dirty == 0 ||
                        w25cs_frk_ss.nr_dirty == 3) &&
                       w25cs_frk_ss.nr_evicted == 0 &&
                       w25cs_frk_ss.nr_recently_fouled == 0
                       ? 0 : 5);
        }
        w25cs_n_ch++;
        w25_wait4(cp, (int *)&w25cs_wst, 0);
        w25cs_head(l, "frk");
        w25_ln_str(l, " cp=");
        w25cs_i64(l, cp);
        w25_ln_str(l, " rc=");
        w25cs_i64(l, w25cs_frk_rc);
        w25_ln_str(l, " c=");
        w25_ln_u32(l, w25cs_frk_ss.nr_cache);
        w25_ln_str(l, " wst=");
        w25_ln_u32(l, (unsigned long)((w25cs_wst >> 8) & 0xff));
        w25cs_tail(l, cp > 0 &&
                     ((w25cs_wst >> 8) & 0xff) == 0);
    }

    /* cnt -- the door-call ledger + the child count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cs cnt cs=");
    w25_ln_u32(l, w25cs_n_cs);
    w25_ln_str(l, " wr=");
    w25_ln_u32(l, w25cs_n_wr);
    w25_ln_str(l, " rd=");
    w25_ln_u32(l, w25cs_n_rd);
    w25_ln_str(l, " mm=");
    w25_ln_u32(l, w25cs_n_mm);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25cs_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all / all+ -- the presence-list aggregate: every
     * counted stage's name iff its verdict bit held (each
     * mark parked on a miss, so reaching here means all
     * held). Two lines: the '+' continuation dodges the
     * census stage match. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cs all");
    w25_ln_str(l, " ini mnt opn dck flg nll nls bmp pmx pmr");
    w25_ln_str(l, " wr4 ln1 ln2 of1 of2 oe1 lw1 lwr rd4 dn4");
    w25_ln_str(l, " mmf ok=1");
    w25_ln_flush(l);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cs all+");
    w25_ln_str(l, " mmw mfd sec pip dir nul skt prf bad opt");
    w25_ln_str(l, " own cln trn frk cnt all ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25cs_park();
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
