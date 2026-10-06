/* w25-statfs-init -- the guest-side statfs(2)/fstatfs(2)
 * filesystem-geometry query driver for the w25-statfs lane.
 * Runs as /init inside the packed cpio (the w25 family
 * precedent: a tiny static -nostdlib persona, no busybox).
 * statfs appeared in the tree only as a mount-proof witness
 * inside w25-mount-api (`w25ma rw typ=01021994 blk=1024`
 * read the fsconfig size=4m config off a landed mount); the
 * geometry QUERY path itself -- the per-filesystem magic
 * census, the statfs/fstatfs identity of the same
 * superblock, the live bfree delta under a write, the
 * mount-cutover re-read, and the pair's refusal taxonomy --
 * was never the measured object; fstatfs(2) (nr 138) was
 * never called anywhere. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   roo   statfs("/") on the initramfs rootfs -> rc 0 +
 *         TMPFS_MAGIC 01021994 + bsize 4096 + namelen 255
 *         (rootfs IS an internal tmpfs instance under
 *         CONFIG_TMPFS -- the guest's own wire verdict
 *         corrected the lane's first ramfs guess).
 *   prc   statfs("/proc") -> PROC_SUPER_MAGIC 9fa0.
 *   syf   statfs("/sys") -> SYSFS_MAGIC 62656572.
 *   dev   statfs("/dev") on devtmpfs -> TMPFS_MAGIC 01021994
 *         (devtmpfs is shmem-backed).
 *   fdr   the statfs-vs-fstatfs identity door: open "/"
 *         O_RDONLY|O_DIRECTORY, run BOTH doors, compare every
 *         geometry member field-for-field (type/blocks/bfree/
 *         bavail/files/ffree/fsid/namelen/frsize/flags) --
 *         eq=1 means the two doors read the SAME superblock.
 *   opf   fstatfs on an O_PATH fd -> rc 0 + TMPFS_MAGIC: the
 *         empty-path handle still names a superblock (one of
 *         the few syscalls O_PATH answers).
 *   mkd   mkdir /w25st.t (tmpfs target) + /w25st.sw (the
 *         mount-cutover witness) + the pre-mount statfs on
 *         .sw -- typ=01021994 recorded for the swap.
 *   mnt   mount(tmpfs, /w25st.t, size=4m) mrc=0 -> statfs
 *         typ=01021994 blk=1024 (the size= config verbatim)
 *         bs=4096 nl=255.
 *   fmn   fstatfs on the O_RDONLY|O_DIRECTORY dirfd into
 *         /w25st.t vs a fresh statfs on the path -> eq=1
 *         (same superblock, two doors -- fsid identical).
 *   gwr   create /w25st.t/w25st.bin + write 8192 bytes ->
 *         statfs re-read: f_bfree dropped exactly dfb=2 pages
 *         (the geometry is live, not canned).
 *   ffi   fstatfs on the regular FILE fd vs statfs on the
 *         file's own PATH -> eq=1 (a file names its
 *         containing filesystem through both doors).
 *   cut   mount(ramfs, /w25st.sw) mrc=0 -> statfs the SAME
 *         path again: pre=01021994 post=858458f6 blk=0 --
 *         the geometry door watched the superblock swap
 *         (tmpfs -> ramfs, magic AND zero-block geometry)
 *         under an unchanged pathname.
 *   pip   fstatfs on a pipe end -> rc 0 + PIPEFS_MAGIC
 *         50495045 (any fd answers; a pipe's fs is pipefs).
 *   eno   statfs on a nonexistent path -> -ENOENT (rc=-2).
 *   ebf   fstatfs on a closed fd -> -EBADF (rc=-9).
 *   eft   statfs("/", bad ptr) -> -EFAULT AND fstatfs(fd,
 *         bad ptr) -> -EFAULT (sfr=-14 ffr=-14).
 *   cls   teardown: close the watched fds, unlink the file,
 *         umount2 both mounts, rmdir both dirs -- u= counts
 *         rc==0 ops (order: unlink INSIDE the mount before
 *         the umount; an open fd pins the mount busy).
 *   cnt   the leg ledger: sf= statfs calls, ff= fstatfs
 *         calls, dr= namespace ops (mkdir + opens + closes +
 *         unlink + rmdir), mt= mount + umount2 calls.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc plus
 * the geometry fields the kernel wrote into the persona's
 * own buffer -- the magic words, the size=-configured block
 * counts, the write-driven bfree delta, the fsid equality
 * the two doors MUST agree on for one superblock. No
 * kernel-internal state is asserted. Any failure to mint a
 * stage's own verdict emits `w25st fail <stage>` verbatim
 * and parks -- `fail` sits between the prefix and the stage
 * name so no census needle can alias it (zero exclusion
 * guards by construction, same as w25-madvise).
 * Wire order is the causal order:
 *
 *   ini < roo < prc < syf < dev < fdr < opf < mkd < mnt
 *   < fmn < gwr < ffi < cut < pip < eno < ebf < eft < cls
 *   < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks
 * and installs no signal handler -- every mark emits from
 * the main flow after its own rc check. -nostdlib static
 * binary -- the radix-12 payload budget rules glibc statics
 * out, same as the rest of the w25 family.
 */
#include "w25-statfs-uart.h"

#define W25ST_WR_LEN 8192UL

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
    w25_ln_str(ln, "veridian-ldd guest: w25st fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25sz` prefix so
 * a garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty nodes the
 * hush opens. */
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

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char wbuf[W25ST_WR_LEN];
    static struct w25st_statfs a, b;
    int tfd = -1, ffd = -1, sw_mounted = 0, t_mounted = 0;
    int pf[2];
    long r, r2, mrc = -1, crc = -1;
    unsigned long blk, bfree_pre;
    int ok, u_ok, want;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_roo, v_prc, v_syf, v_dev, v_fdr, v_opf;
    int v_mkd, v_mnt, v_fmn, v_gwr, v_ffi, v_cut, v_pip;
    int v_eno, v_ebf, v_eft, v_cls;
    unsigned long n_sf = 0, n_ff = 0, n_dr = 0, n_mt = 0;
    unsigned long eq, pre_typ = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25st ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* roo -- the rootfs geometry: initramfs unpacks into
     * rootfs, an internal tmpfs instance under
     * CONFIG_TMPFS, so the magic reads TMPFS's own
     * 01021994 (not ramfs -- the guest's wire verdict
     * corrected the lane's first guess). bsize 4096 +
     * namelen 255 recorded. */
    r = w25st_statfs("/", &a);
    n_sf++;
    v_roo = (r == 0 && a.f_type == (long)W25ST_TMPFS_MAGIC &&
             a.f_bsize == 4096 && a.f_namelen == 255);
    w25_ln_str(&ln, "veridian-ldd guest: w25st roo rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " bs=");
    w25st_i64(&ln, a.f_bsize);
    w25_ln_str(&ln, " nl=");
    w25st_i64(&ln, a.f_namelen);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_roo);
    w25_ln_flush(&ln);
    if (!v_roo)
        fail(&ln, "roo");

    /* prc -- proc's own magic word. */
    r = w25st_statfs("/proc", &a);
    n_sf++;
    v_prc = (r == 0 && a.f_type == (long)W25ST_PROC_MAGIC);
    w25_ln_str(&ln, "veridian-ldd guest: w25st prc rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_prc);
    w25_ln_flush(&ln);
    if (!v_prc)
        fail(&ln, "prc");

    /* syf -- sysfs's magic word. */
    r = w25st_statfs("/sys", &a);
    n_sf++;
    v_syf = (r == 0 && a.f_type == (long)W25ST_SYSFS_MAGIC);
    w25_ln_str(&ln, "veridian-ldd guest: w25st syf rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_syf);
    w25_ln_flush(&ln);
    if (!v_syf)
        fail(&ln, "syf");

    /* dev -- devtmpfs is shmem-backed: TMPFS_MAGIC, not a
     * devfs word. */
    r = w25st_statfs("/dev", &a);
    n_sf++;
    v_dev = (r == 0 && a.f_type == (long)W25ST_TMPFS_MAGIC);
    w25_ln_str(&ln, "veridian-ldd guest: w25st dev rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dev);
    w25_ln_flush(&ln);
    if (!v_dev)
        fail(&ln, "dev");

    /* fdr -- THE identity door: statfs on the path AND
     * fstatfs on the dirfd must report the same superblock
     * field-for-field (fsid included). */
    {
        int dfd = (int)w25_open("/", O_RDONLY | W25ST_O_DIRECTORY,
                                0);
        n_dr++;
        r = w25st_statfs("/", &a);
        n_sf++;
        r2 = (dfd >= 0) ? w25st_fstatfs(dfd, &b) : -1;
        n_ff++;
        if (dfd >= 0) {
            w25_close(dfd);
            n_dr++;
        }
        eq = (r == 0 && r2 == 0 && w25st_eq(&a, &b)) ? 1UL : 0UL;
        v_fdr = (dfd >= 0 && r == 0 && r2 == 0 && eq == 1);
        w25_ln_str(&ln, "veridian-ldd guest: w25st fdr fd=");
        w25st_i64(&ln, dfd);
        w25_ln_str(&ln, " rc=");
        w25st_i64(&ln, r2);
        w25_ln_str(&ln, " eq=");
        w25_ln_u32(&ln, eq);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_fdr);
        w25_ln_flush(&ln);
        if (!v_fdr)
            fail(&ln, "fdr");
    }

    /* opf -- the O_PATH door: an empty-path fd cannot read or
     * readdir, but fstatfs still answers -- the handle names
     * a superblock. */
    {
        int ofd = (int)w25_open("/", O_RDONLY | W25ST_O_PATH, 0);
        n_dr++;
        r = (ofd >= 0) ? w25st_fstatfs(ofd, &a) : -1;
        n_ff++;
        if (ofd >= 0) {
            w25_close(ofd);
            n_dr++;
        }
        v_opf = (ofd >= 0 && r == 0 &&
                 a.f_type == (long)W25ST_TMPFS_MAGIC);
        w25_ln_str(&ln, "veridian-ldd guest: w25st opf fd=");
        w25st_i64(&ln, ofd);
        w25_ln_str(&ln, " rc=");
        w25st_i64(&ln, r);
        w25_ln_str(&ln, " typ=");
        w25st_hex8(&ln, (unsigned long)a.f_type);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_opf);
        w25_ln_flush(&ln);
        if (!v_opf)
            fail(&ln, "opf");
    }

    /* mkd -- the mount fixture: .t carries the size=4m tmpfs
     * the geometry reads back; .sw carries the mount-cutover
     * witness (pre-mount statfs recorded for the swap). */
    r = w25st_mkdir("/w25st.t", 0700);
    n_dr++;
    r2 = w25st_mkdir("/w25st.sw", 0700);
    n_dr++;
    {
        long pr = w25st_statfs("/w25st.sw", &a);
        n_sf++;
        pre_typ = (unsigned long)a.f_type;
        v_mkd = (r == 0 && r2 == 0 && pr == 0 &&
                 a.f_type == (long)W25ST_TMPFS_MAGIC);
        w25_ln_str(&ln, "veridian-ldd guest: w25st mkd rc=");
        w25st_i64(&ln, r);
        w25_ln_str(&ln, " rc2=");
        w25st_i64(&ln, r2);
        w25_ln_str(&ln, " pre=");
        w25st_hex8(&ln, (unsigned long)a.f_type);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_mkd);
        w25_ln_flush(&ln);
    }
    if (!v_mkd)
        fail(&ln, "mkd");

    /* mnt -- the size=-configured tmpfs: size=4m must read
     * back as f_blocks=1024 4 KiB pages (the same geometry
     * contract w25-mount-api's fsconfig probe rode). */
    mrc = w25st_mount_tmpfs("/w25st.t", "size=4m");
    n_mt++;
    if (mrc == 0)
        t_mounted = 1;
    r = w25st_statfs("/w25st.t", &a);
    n_sf++;
    blk = (r == 0) ? a.f_blocks : 0;
    v_mnt = (mrc == 0 && r == 0 &&
             a.f_type == (long)W25ST_TMPFS_MAGIC &&
             blk == 1024 && a.f_bsize == 4096 &&
             a.f_namelen == 255);
    w25_ln_str(&ln, "veridian-ldd guest: w25st mnt mrc=");
    w25st_i64(&ln, mrc);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, blk);
    w25_ln_str(&ln, " bs=");
    w25st_i64(&ln, a.f_bsize);
    w25_ln_str(&ln, " nl=");
    w25st_i64(&ln, a.f_namelen);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_flush(&ln);
    if (!v_mnt)
        fail(&ln, "mnt");

    /* fmn -- the fd door into the mount: a dirfd on
     * /w25st.t's fstatfs must field-match the path's
     * statfs (fsid identical -- same superblock). */
    tfd = (int)w25_open("/w25st.t", O_RDONLY | W25ST_O_DIRECTORY,
                        0);
    n_dr++;
    r = w25st_statfs("/w25st.t", &a);
    n_sf++;
    r2 = (tfd >= 0) ? w25st_fstatfs(tfd, &b) : -1;
    n_ff++;
    eq = (r == 0 && r2 == 0 && w25st_eq(&a, &b)) ? 1UL : 0UL;
    v_fmn = (tfd >= 0 && r == 0 && r2 == 0 && eq == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25st fmn fd=");
    w25st_i64(&ln, tfd);
    w25_ln_str(&ln, " rc=");
    w25st_i64(&ln, r2);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fmn);
    w25_ln_flush(&ln);
    if (!v_fmn)
        fail(&ln, "fmn");

    /* gwr -- the live-geometry door: 8192 bytes into the
     * size=4m tmpfs must drop f_bfree by exactly 2 4 KiB
     * pages. The before/after read rides the same path. */
    {
        long w = -1;
        unsigned long i;
        r = w25st_statfs("/w25st.t", &a);
        n_sf++;
        bfree_pre = a.f_bfree;
        for (i = 0; i < W25ST_WR_LEN; i++)
            wbuf[i] = (unsigned char)(i * 0x9e + 0x3d);
        ffd = (int)w25_open("/w25st.t/w25st.bin",
                            O_RDWR | W25ST_O_CREAT | W25ST_O_TRUNC,
                            0600);
        n_dr++;
        if (ffd >= 0)
            w = w25_write(ffd, (const char *)wbuf, W25ST_WR_LEN);
        r2 = w25st_statfs("/w25st.t", &b);
        n_sf++;
        v_gwr = (r == 0 && ffd >= 0 &&
                 w == (long)W25ST_WR_LEN && r2 == 0 &&
                 bfree_pre - b.f_bfree == 2);
        w25_ln_str(&ln, "veridian-ldd guest: w25st gwr fd=");
        w25st_i64(&ln, ffd);
        w25_ln_str(&ln, " w=");
        w25st_i64(&ln, w);
        w25_ln_str(&ln, " dfb=");
        w25_ln_u32(&ln,
                   (r == 0 && r2 == 0)
                       ? (bfree_pre - b.f_bfree)
                       : 0UL);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_gwr);
        w25_ln_flush(&ln);
        if (!v_gwr)
            fail(&ln, "gwr");
    }

    /* ffi -- the file-fd door: fstatfs on the regular file's
     * own fd names its containing tmpfs -- field-equal to a
     * statfs on the file's own path. */
    r = w25st_statfs("/w25st.t/w25st.bin", &a);
    n_sf++;
    r2 = (ffd >= 0) ? w25st_fstatfs(ffd, &b) : -1;
    n_ff++;
    eq = (r == 0 && r2 == 0 && w25st_eq(&a, &b)) ? 1UL : 0UL;
    v_ffi = (r == 0 && r2 == 0 && eq == 1 &&
             a.f_type == (long)W25ST_TMPFS_MAGIC);
    w25_ln_str(&ln, "veridian-ldd guest: w25st ffi fd=");
    w25st_i64(&ln, ffd);
    w25_ln_str(&ln, " rc=");
    w25st_i64(&ln, r2);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ffi);
    w25_ln_flush(&ln);
    if (!v_ffi)
        fail(&ln, "ffi");

    /* cut -- the mount cutover: the SAME path /w25st.sw
     * reported TMPFS (rootfs) at mkd; after a ramfs mount
     * lands on it the identical path string reports RAMFS
     * with ramfs's zero-block geometry -- the geometry door
     * watched the superblock swap, magic AND counts. */
    crc = w25st_mount_ramfs("/w25st.sw");
    n_mt++;
    if (crc == 0)
        sw_mounted = 1;
    r = w25st_statfs("/w25st.sw", &a);
    n_sf++;
    blk = (r == 0) ? a.f_blocks : 0;
    v_cut = (crc == 0 && r == 0 &&
             a.f_type == (long)W25ST_RAMFS_MAGIC &&
             blk == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25st cut mrc=");
    w25st_i64(&ln, crc);
    w25_ln_str(&ln, " pre=");
    w25st_hex8(&ln, pre_typ);
    w25_ln_str(&ln, " post=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, blk);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cut);
    w25_ln_flush(&ln);
    if (!v_cut)
        fail(&ln, "cut");

    /* pip -- a pipe end answers fstatfs too: its filesystem
     * is pipefs, magic 50495045. */
    pf[0] = -1;
    pf[1] = -1;
    r = w25_pipe(pf);
    if (r == 0) {
        r = w25st_fstatfs(pf[0], &a);
        n_ff++;
        w25_close(pf[0]);
        w25_close(pf[1]);
    }
    v_pip = (r == 0 && a.f_type == (long)W25ST_PIPEFS_MAGIC);
    w25_ln_str(&ln, "veridian-ldd guest: w25st pip rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " typ=");
    w25st_hex8(&ln, (unsigned long)a.f_type);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_flush(&ln);
    if (!v_pip)
        fail(&ln, "pip");

    /* The refusal doors -- every rc recorded verbatim and
     * checked against the pinned errno. */
    r = w25st_statfs("/w25st.t/no/such/entry", &a);
    n_sf++;
    v_eno = (r == -W25ST_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25st eno rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_flush(&ln);
    if (!v_eno)
        fail(&ln, "eno");

    /* ebf -- a closed fd names no superblock: -EBADF. */
    {
        int zfd = (int)w25_open("/", O_RDONLY | W25ST_O_DIRECTORY,
                                0);
        n_dr++;
        if (zfd >= 0) {
            w25_close(zfd);
            n_dr++;
        }
        r = w25st_fstatfs(zfd, &a);
        n_ff++;
        v_ebf = (zfd >= 0 && r == -W25ST_EBADF);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25st ebf rc=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ebf);
    w25_ln_flush(&ln);
    if (!v_ebf)
        fail(&ln, "ebf");

    /* eft -- the bad-pointer refusal on BOTH doors:
     * statfs("/", 1) and fstatfs(ffd, 1) each earn
     * -EFAULT (the copy-out refuses before any geometry
     * is computed). */
    r = w25st_statfs("/", (struct w25st_statfs *)1);
    n_sf++;
    r2 = (ffd >= 0)
             ? w25st_fstatfs(ffd, (struct w25st_statfs *)1)
             : -1;
    n_ff++;
    v_eft = (r == -W25ST_EFAULT && r2 == -W25ST_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25st eft sfr=");
    w25st_i64(&ln, r);
    w25_ln_str(&ln, " ffr=");
    w25st_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
    w25_ln_flush(&ln);
    if (!v_eft)
        fail(&ln, "eft");

    /* cls -- teardown: unlink the file INSIDE the tmpfs
     * mount (after umount the path resolves to the empty
     * ramfs dir -> -ENOENT), close the watched fds, umount
     * both mounts, rmdir both dirs. want= recomputes off
     * the recorded mount flags. */
    u_ok = 0;
    want = 2; /* ffd + tfd closes */
    want += 2; /* rmdir .t + .sw */
    want += 1; /* unlink */
    if (t_mounted)
        want++;
    if (sw_mounted)
        want++;
    r = w25st_unlink("/w25st.t/w25st.bin");
    n_dr++;
    if (r == 0)
        u_ok++;
    if (ffd >= 0 && w25_close(ffd) == 0)
        u_ok++;
    if (tfd >= 0 && w25_close(tfd) == 0)
        u_ok++;
    if (t_mounted) {
        n_mt++;
        if (w25st_umount2("/w25st.t", 0) == 0) {
            u_ok++;
            t_mounted = 0;
        }
    }
    if (sw_mounted) {
        n_mt++;
        if (w25st_umount2("/w25st.sw", 0) == 0) {
            u_ok++;
            sw_mounted = 0;
        }
    }
    r = w25st_rmdir("/w25st.t");
    n_dr++;
    if (r == 0)
        u_ok++;
    r = w25st_rmdir("/w25st.sw");
    n_dr++;
    if (r == 0)
        u_ok++;
    v_cls = (u_ok == want && !t_mounted && !sw_mounted);
    w25_ln_str(&ln, "veridian-ldd guest: w25st cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: sf= statfs calls (fourteen:
     * roo + prc + syf + dev + fdr's reference + mkd's
     * pre + mnt + fmn's reference + gwr x2 + ffi's
     * reference + cut + eno + eft), ff= fstatfs calls
     * (seven: fdr + opf + fmn + ffi + pip + ebf + eft),
     * dr= namespace ops (thirteen: mkdir x2 + open/close
     * pairs fdr opf ebf + fmn open + gwr open + unlink +
     * rmdir x2 -- cls's ffd/tfd closes ride u_ok, not the
     * dr ledger), mt= mount +
     * umount2 calls (four). */
    w25_ln_str(&ln, "veridian-ldd guest: w25st cnt sf=");
    w25_ln_u32(&ln, n_sf);
    w25_ln_str(&ln, " ff=");
    w25_ln_u32(&ln, n_ff);
    w25_ln_str(&ln, " dr=");
    w25_ln_u32(&ln, n_dr);
    w25_ln_str(&ln, " mt=");
    w25_ln_u32(&ln, n_mt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln,
               (unsigned long)(n_sf == 14 && n_ff == 7 &&
                               n_dr == 13 && n_mt == 4));
    w25_ln_flush(&ln);

    ok = v_ini && v_roo && v_prc && v_syf && v_dev && v_fdr &&
         v_opf && v_mkd && v_mnt && v_fmn && v_gwr && v_ffi &&
         v_cut && v_pip && v_eno && v_ebf && v_eft && v_cls;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, returned fds, buffer fields the kernel
     * wrote -- never a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25st all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " roo=");
    w25_ln_u32(&ln, (unsigned long)v_roo);
    w25_ln_str(&ln, " prc=");
    w25_ln_u32(&ln, (unsigned long)v_prc);
    w25_ln_str(&ln, " syf=");
    w25_ln_u32(&ln, (unsigned long)v_syf);
    w25_ln_str(&ln, " dev=");
    w25_ln_u32(&ln, (unsigned long)v_dev);
    w25_ln_str(&ln, " fdr=");
    w25_ln_u32(&ln, (unsigned long)v_fdr);
    w25_ln_str(&ln, " opf=");
    w25_ln_u32(&ln, (unsigned long)v_opf);
    w25_ln_str(&ln, " mkd=");
    w25_ln_u32(&ln, (unsigned long)v_mkd);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_str(&ln, " fmn=");
    w25_ln_u32(&ln, (unsigned long)v_fmn);
    w25_ln_str(&ln, " gwr=");
    w25_ln_u32(&ln, (unsigned long)v_gwr);
    w25_ln_str(&ln, " ffi=");
    w25_ln_u32(&ln, (unsigned long)v_ffi);
    w25_ln_str(&ln, " cut=");
    w25_ln_u32(&ln, (unsigned long)v_cut);
    w25_ln_str(&ln, " pip=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_str(&ln, " ebf=");
    w25_ln_u32(&ln, (unsigned long)v_ebf);
    w25_ln_str(&ln, " eft=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc
 * init is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
