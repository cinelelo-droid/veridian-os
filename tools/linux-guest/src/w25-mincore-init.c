/* w25-mincore-init -- the guest-side mincore(2) driver for
 * the w25-mincore lane. Runs as /init inside the packed cpio
 * (the w25 family precedent: a tiny static -nostdlib
 * persona, no busybox). mincore (syscall nr 27) was never
 * called anywhere in the corpus -- no persona issued the
 * residency-query door, so the whole contract sat
 * unmeasured: what the vec byte per page means on each
 * mapping kind, how residency latches on touch vs read vs
 * write, and which ranges the kernel refuses. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   unm   anon-private 8-page mmap, queried untouched: every
 *         vec byte zero -- residency starts at fault, not at
 *         map.
 *   tch   touch pages {0,2,4,6}, requery: v=00000055, rs=4 --
 *         per-page granularity, the kernel latches exactly
 *         the faulted pages (no prefault of neighbors).
 *   ful   touch the remaining {1,3,5,7}: v=000000ff, rs=8 --
 *         the touch-and-requery resident-count delta.
 *   fsh   the sparse tmpfs fixture (/w25mc.f: pages 0,1
 *         written through IO, ftruncate to 8 pages so 2..7
 *         are holes), fresh MAP_SHARED map: v=00000003,
 *         rs=2 -- residency tracks the page cache's file
 *         pages, not the map's touch state; the holes have
 *         no page.
 *   frd   the two read doors on the holes, split honestly
 *         by the real kernel: an IO read() of hole page 2
 *         (rd=4096 zeros) does NOT instantiate -- the shmem
 *         read path serves zeros without allocating the
 *         folio -- while a read-fault of hole page 3
 *         through the shared map (rb=0) DOES instantiate it
 *         (the fault allocates the file's folio): v=0000000b,
 *         rs=3. The early host probe claimed both doors
 *         served the zero page; the persona's own strace
 *         on the real kernel falsified that -- the vec
 *         carries the measured bitmap, not the doc shape.
 *   fwr   write-touch pages 2,3 through the shared map:
 *         v=0000000f, rs=4 -- write faults instantiate the
 *         file's pages (dirty resident).
 *   mun   munmap the map's second half (pages 4..7): rc=0.
 *   enm   requery across the munmap edge -> -ENOMEM (-12);
 *         the surviving first half still reads v=0000000f,
 *         rs=4 (rv=/sv=/srs=).
 *   ual   unaligned addr (base+1) -> -EINVAL (-22).
 *   nmp   a never-mapped hole (mmap+munmap to mint it)
 *         -> -ENOMEM (-12), and a len so large start+len
 *         wraps -> -ENOMEM (hg=-12).
 *   zl0   len == 0 -> 0: this kernel accepts a zero-length
 *         query as a no-op success (host-probed verdict --
 *         the man page's -EINVAL shape is not the 6.8/6.6
 *         dispatch's).
 *   bvc   vec aimed at a PROT_READ map -> -EFAULT (-14):
 *         the kernel fills its page batch then fails the
 *         copy_to_user.
 *   cls   teardown: munmap the surviving file half + the
 *         anon map + the readonly vec map + close + unlink
 *         -- u= counts rc==0 ops.
 *   cnt   the leg ledger: mc= every mincore call, mp= mmap
 *         calls, mu= munmap calls.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc the
 * syscall returned plus the vec bitmap/readback the persona
 * measured itself (v= packs the vec bytes' bit0s, page i on
 * bit i; rs= is the resident count). The tmpfs-vs-disk-file
 * divergence is real -- the guest's initramfs rootfs IS
 * tmpfs, so the file stages measure shmem semantics (a
 * populated file's pages are resident at map time; a hole is
 * resident only after a write fault). On a disk file the
 * same doors would ride readahead/eviction, which this guest
 * cannot stage. Every rc verdict was host-probed on
 * 6.8.0-1061-aws under `sudo unshare --fork --pid
 * --mount-proc` BEFORE the guest run
 * (kernel/logs/w25-mincore/host-probe.log: untouched anon
 * all-zeros; touch {0,2,4,6} -> 0100010001000100; all -> all
 * resident; tmpfs sparse fresh -> 0101000000000000; IO read
 * of a hole stays absent while the shared-map read-fault on
 * a hole INSTANTIATES it -> 0101000100000000; write-touch
 * 2,3 ->
 * 0101010100000000; requery across a munmap edge -> -ENOMEM;
 * surviving half -> 01010101; unaligned -> -EINVAL; a
 * never-mapped hole and a wrapping len -> -ENOMEM; len 0 ->
 * 0; vec in a PROT_READ map or unmapped hole -> -EFAULT).
 *
 * Any failure to mint a stage's own verdict emits `w25mc
 * fail <stage>` verbatim and parks -- `fail` sits between
 * the prefix and the stage name so no census needle can
 * alias it (zero exclusion guards by construction). Wire
 * order is the causal order (residency must be faulted in
 * before it can be queried resident; the holes must exist
 * before the IO-read-vs-read-fault-vs-write-fault contrast
 * runs):
 *
 *   ini < unm < tch < ful < fsh < frd < fwr < mun < enm
 *   < ual < nmp < zl0 < bvc < cls < cnt < all
 *
 * Single-writer COM1 discipline: no second thread exists --
 * every mark emits from the main flow after its own rc
 * check. -nostdlib static binary -- the radix-12 payload
 * budget rules glibc statics out, same as the rest of the
 * w25 family.
 */
#include "w25-mincore-uart.h"

/* The measured window: 8 pages per map (one vec byte each --
 * v= packs them bit i = page i). */
#define W25MC_NPG 8
#define W25MC_PG 4096UL

/* The sparse tmpfs fixture (the initramfs rootfs IS tmpfs --
 * a '/'-created file is a legal file-backed MAP_SHARED
 * target). */
#define W25MC_FILE "/w25mc.f"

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
    w25_ln_str(ln, "veridian-ldd guest: w25mc fail ");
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

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char vec[W25MC_NPG];
    static char pg[W25MC_PG];
    long a = -1, f = -1, h = -1, r = -1;
    long fd = -1, rc, r2, hg, rd, w;
    long rb = -1;
    unsigned long vb;
    int rs;
    int u = 0, i;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_unm, v_tch, v_ful, v_fsh, v_frd, v_fwr;
    int v_mun, v_enm, v_ual, v_nmp, v_zl0, v_bvc, v_cls, v_cnt;
    /* the call ledger: mc= mincore doors, mp= mmaps,
     * mu= munmaps */
    unsigned long n_mc = 0, n_mp = 0, n_mu = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* unm -- the anon-private 8-page map queried untouched:
     * residency starts at fault, not at map -- every vec
     * byte zero. */
    a = w25_mmap(0, W25MC_NPG * W25MC_PG,
                 W25_PROT_READ | W25_PROT_WRITE,
                 W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    n_mp++;
    w25mc_vzero(vec, W25MC_NPG);
    rc = (a >= 0)
             ? (n_mc++, w25mc_mc((unsigned long)a,
                               W25MC_NPG * W25MC_PG, vec))
             : a;
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_unm = (a >= 0 && rc == 0 && vb == 0 && rs == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc unm rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " rs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unm);
    w25_ln_flush(&ln);
    if (!v_unm)
        fail(&ln, "unm");

    /* tch -- write one byte to pages {0,2,4,6}, requery:
     * per-page granularity -- the kernel latches exactly the
     * faulted pages (0100010001000100 = v 0x55), no neighbor
     * prefault. */
    ((volatile unsigned char *)a)[0 * W25MC_PG] = 1;
    ((volatile unsigned char *)a)[2 * W25MC_PG] = 1;
    ((volatile unsigned char *)a)[4 * W25MC_PG] = 1;
    ((volatile unsigned char *)a)[6 * W25MC_PG] = 1;
    w25mc_vzero(vec, W25MC_NPG);
    rc = (n_mc++, w25mc_mc((unsigned long)a,
                         W25MC_NPG * W25MC_PG, vec));
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_tch = (rc == 0 && vb == 0x55 && rs == 4);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc tch rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " rs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_tch);
    w25_ln_flush(&ln);
    if (!v_tch)
        fail(&ln, "tch");

    /* ful -- touch the remaining pages {1,3,5,7}: every page
     * resident -- the touch-and-requery resident-count delta
     * completes. */
    ((volatile unsigned char *)a)[1 * W25MC_PG] = 1;
    ((volatile unsigned char *)a)[3 * W25MC_PG] = 1;
    ((volatile unsigned char *)a)[5 * W25MC_PG] = 1;
    ((volatile unsigned char *)a)[7 * W25MC_PG] = 1;
    w25mc_vzero(vec, W25MC_NPG);
    rc = (n_mc++, w25mc_mc((unsigned long)a,
                         W25MC_NPG * W25MC_PG, vec));
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_ful = (rc == 0 && vb == 0xff && rs == 8);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc ful rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " rs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ful);
    w25_ln_flush(&ln);
    if (!v_ful)
        fail(&ln, "ful");

    /* fsh -- the sparse tmpfs fixture: write pages 0,1
     * through IO (w=8192), ftruncate to 8 pages so 2..7 are
     * holes, fresh MAP_SHARED map. Residency tracks the
     * page cache's file pages -- the written pages read
     * resident on a never-touched map, the holes have no
     * page. */
    for (i = 0; i < (int)W25MC_PG; i++)
        pg[i] = 'K';
    fd = w25_open(W25MC_FILE, O_RDWR | W25MC_O_CREAT | W25MC_O_TRUNC,
                  0600);
    w = -1;
    r2 = -1;
    if (fd >= 0) {
        w = w25_write((int)fd, pg, W25MC_PG);
        if (w == W25MC_PG)
            w += w25_write((int)fd, pg, W25MC_PG);
        r2 = w25mc_ftruncate(fd, W25MC_NPG * W25MC_PG);
    }
    if (fd >= 0 && w == 2 * (long)W25MC_PG && r2 == 0) {
        f = w25_mmap(0, W25MC_NPG * W25MC_PG,
                     W25_PROT_READ | W25_PROT_WRITE,
                     W25_MAP_SHARED, (int)fd, 0);
        n_mp++;
    }
    w25mc_vzero(vec, W25MC_NPG);
    rc = (f >= 0)
             ? (n_mc++, w25mc_mc((unsigned long)f,
                               W25MC_NPG * W25MC_PG, vec))
             : f;
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_fsh = (fd >= 0 && w == 2 * (long)W25MC_PG && r2 == 0 &&
             f >= 0 && rc == 0 && vb == 0x03 && rs == 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc fsh w=");
    w25mc_i64(&ln, w);
    w25_ln_str(&ln, " tr=");
    w25mc_i64(&ln, r2);
    w25_ln_str(&ln, " rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " rs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fsh);
    w25_ln_flush(&ln);
    if (!v_fsh)
        fail(&ln, "fsh");

    /* frd -- the two read doors on the holes, and they
     * SPLIT on the real kernel: the IO read() at f_pos=8192
     * (hole page 2 -> rd=4096 zeros) never instantiates,
     * while the shared-map read-fault on hole page 3
     * (rb=0) DOES -- the fault allocates the folio, so the
     * bitmap gains bit 3: 0x0b / rs=3. */
    rd = w25_read((int)fd, pg, W25MC_PG);
    rb = (long)((volatile unsigned char *)f)[3 * W25MC_PG];
    w25mc_vzero(vec, W25MC_NPG);
    rc = (n_mc++, w25mc_mc((unsigned long)f,
                         W25MC_NPG * W25MC_PG, vec));
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_frd = (rc == 0 && rd == (long)W25MC_PG && rb == 0 &&
             vb == 0x0b && rs == 3);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc frd rd=");
    w25mc_i64(&ln, rd);
    w25_ln_str(&ln, " rb=");
    w25mc_i64(&ln, rb);
    w25_ln_str(&ln, " rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " rs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_frd);
    w25_ln_flush(&ln);
    if (!v_frd)
        fail(&ln, "frd");

    /* fwr -- write-touch pages 2,3 through the shared map:
     * write faults DO instantiate the file's pages -- dirty
     * resident, bitmap 0x0f / rs=4. */
    ((volatile unsigned char *)f)[2 * W25MC_PG] = 'x';
    ((volatile unsigned char *)f)[3 * W25MC_PG] = 'y';
    w25mc_vzero(vec, W25MC_NPG);
    rc = (n_mc++, w25mc_mc((unsigned long)f,
                         W25MC_NPG * W25MC_PG, vec));
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_fwr = (rc == 0 && vb == 0x0f && rs == 4);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc fwr rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " v=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " rs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fwr);
    w25_ln_flush(&ln);
    if (!v_fwr)
        fail(&ln, "fwr");

    /* mun -- partial munmap: drop the map's second half
     * (pages 4..7). */
    rc = (n_mu++, w25_munmap((unsigned long)f + 4 * W25MC_PG,
                            4 * W25MC_PG));
    v_mun = (rc == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc mun rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mun);
    w25_ln_flush(&ln);
    if (!v_mun)
        fail(&ln, "mun");

    /* enm -- requery across the munmap edge: the original
     * 8-page range now covers 4 mapped + 4 unmapped pages
     * -> -ENOMEM. The surviving first half still reads its
     * honest bitmap (rv=0 sv=0000000f srs=4). */
    w25mc_vzero(vec, W25MC_NPG);
    rc = (n_mc++, w25mc_mc((unsigned long)f,
                         W25MC_NPG * W25MC_PG, vec));
    w25mc_vzero(vec, W25MC_NPG);
    r2 = (n_mc++, w25mc_mc((unsigned long)f, 4 * W25MC_PG, vec));
    vb = w25mc_vpack(vec, W25MC_NPG);
    rs = w25mc_vrs(vec, W25MC_NPG);
    v_enm = (rc == -W25MC_ENOMEM && r2 == 0 && vb == 0x0f &&
             rs == 4);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc enm rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " rv=");
    w25mc_i64(&ln, r2);
    w25_ln_str(&ln, " sv=");
    w25_ln_hex8(&ln, vb);
    w25_ln_str(&ln, " srs=");
    w25_ln_u32(&ln, (unsigned long)rs);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_enm);
    w25_ln_flush(&ln);
    if (!v_enm)
        fail(&ln, "enm");

    /* ual -- unaligned addr: the start must be page-aligned
     * -> -EINVAL. */
    rc = (n_mc++, w25mc_mc((unsigned long)a + 1, W25MC_PG, vec));
    v_ual = (rc == -W25MC_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc ual rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ual);
    w25_ln_flush(&ln);
    if (!v_ual)
        fail(&ln, "ual");

    /* nmp -- a never-mapped hole (mmap+munmap mints the hole
     * before the query) -> -ENOMEM; and a len so large
     * start+len wraps -> -ENOMEM (the kernel's end<=start
     * bound). */
    h = w25_mmap(0, 4 * W25MC_PG, W25_PROT_READ | W25_PROT_WRITE,
                 W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    n_mp++;
    if (h >= 0) {
        n_mu++;
        w25_munmap((unsigned long)h, 4 * W25MC_PG);
    }
    rc = (h >= 0)
             ? (n_mc++, w25mc_mc((unsigned long)h, W25MC_PG, vec))
             : h;
    hg = (h >= 0)
             ? (n_mc++, w25mc_mc((unsigned long)h,
                               ~0UL - (W25MC_PG - 1), vec))
             : h;
    v_nmp = (h >= 0 && rc == -W25MC_ENOMEM && hg == -W25MC_ENOMEM);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc nmp rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " hg=");
    w25mc_i64(&ln, hg);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nmp);
    w25_ln_flush(&ln);
    if (!v_nmp)
        fail(&ln, "nmp");

    /* zl0 -- len 0: this kernel accepts a zero-length query
     * as a no-op success (host-probed rc=0 -- not the man
     * page's -EINVAL). */
    rc = (n_mc++, w25mc_mc((unsigned long)a, 0, vec));
    v_zl0 = (rc == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc zl0 rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_zl0);
    w25_ln_flush(&ln);
    if (!v_zl0)
        fail(&ln, "zl0");

    /* bvc -- vec aimed at a PROT_READ map: the kernel fills
     * its page batch, then the copy_to_user faults -> -EFAULT. */
    r = w25_mmap(0, W25MC_PG, W25_PROT_READ,
                 W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    n_mp++;
    rc = (r >= 0)
             ? (n_mc++, w25mc_mc((unsigned long)a, W25MC_PG,
                               (unsigned char *)r))
             : r;
    v_bvc = (r >= 0 && rc == -W25MC_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc bvc rc=");
    w25mc_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_bvc);
    w25_ln_flush(&ln);
    if (!v_bvc)
        fail(&ln, "bvc");

    /* cls -- teardown: drop the surviving file half, the anon
     * map, and the readonly vec map; close the fd; unlink the
     * fixture. u= counts rc==0 ops. */
    u = 0;
    if (f >= 0) {
        if ((n_mu++, w25_munmap((unsigned long)f, 4 * W25MC_PG)) == 0)
            u++;
    }
    if (a >= 0) {
        if ((n_mu++, w25_munmap((unsigned long)a,
                               W25MC_NPG * W25MC_PG)) == 0)
            u++;
    }
    if (r >= 0) {
        if ((n_mu++, w25_munmap((unsigned long)r, W25MC_PG)) == 0)
            u++;
    }
    if (fd >= 0) {
        if (w25_close((int)fd) == 0)
            u++;
        if (w25mc_unlink(W25MC_FILE) == 0)
            u++;
    }
    v_cls = (u == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc cls u=");
    w25_ln_u32(&ln, (unsigned long)u);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the call ledger: every mincore door, mmap, and
     * munmap this leg issued. */
    v_cnt = (n_mc == 13 && n_mp == 4 && n_mu == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25mc cnt mc=");
    w25_ln_u32(&ln, n_mc);
    w25_ln_str(&ln, " mp=");
    w25_ln_u32(&ln, n_mp);
    w25_ln_str(&ln, " mu=");
    w25_ln_u32(&ln, n_mu);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate: every stage verdict re-printed
     * verbatim, ok=1 when the whole chain measured clean. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mc all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " unm=");
    w25_ln_u32(&ln, (unsigned long)v_unm);
    w25_ln_str(&ln, " tch=");
    w25_ln_u32(&ln, (unsigned long)v_tch);
    w25_ln_str(&ln, " ful=");
    w25_ln_u32(&ln, (unsigned long)v_ful);
    w25_ln_str(&ln, " fsh=");
    w25_ln_u32(&ln, (unsigned long)v_fsh);
    w25_ln_str(&ln, " frd=");
    w25_ln_u32(&ln, (unsigned long)v_frd);
    w25_ln_str(&ln, " fwr=");
    w25_ln_u32(&ln, (unsigned long)v_fwr);
    w25_ln_str(&ln, " mun=");
    w25_ln_u32(&ln, (unsigned long)v_mun);
    w25_ln_str(&ln, " enm=");
    w25_ln_u32(&ln, (unsigned long)v_enm);
    w25_ln_str(&ln, " ual=");
    w25_ln_u32(&ln, (unsigned long)v_ual);
    w25_ln_str(&ln, " nmp=");
    w25_ln_u32(&ln, (unsigned long)v_nmp);
    w25_ln_str(&ln, " zl0=");
    w25_ln_u32(&ln, (unsigned long)v_zl0);
    w25_ln_str(&ln, " bvc=");
    w25_ln_u32(&ln, (unsigned long)v_bvc);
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
