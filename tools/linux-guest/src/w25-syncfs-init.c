/* w25-syncfs-init -- the guest-side syncfs(2)/sync_file_range(2)
 * driver for the w25-syncfs lane. Runs as /init inside the packed
 * cpio (the w25 family precedent: a tiny static -nostdlib
 * persona, no busybox). No syncfs or sync_file_range mark exists
 * anywhere in the tree -- w24-fileio-persist exercised fsync(2)'s
 * file-scoped flush and sync(2)'s global barrier, but the
 * fd-scoped whole-filesystem flush was never the measured object
 * and the sync_file_range flag word was never exercised. The
 * chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   wrt   open("/w25fs.d", O_RDWR|O_CREAT|O_TRUNC, 0644) on the
 *         initramfs rootfs + a 64-byte patterned write -- the
 *         scratch fs the door-plumbing legs ride (ramfs: a real
 *         filesystem object carrying no media claim; the media
 *         proof is the block-device leg's).
 *   syf   syncfs(sfd) -> rc=0 -- the fd-scoped whole-filesystem
 *         flush door, first call.
 *   rbk   pread64(sfd, 0, 64) byte-exact against the pattern --
 *         the dirty range reads back intact post-flush.
 *   srw   pwrite64 re-dirties the range, then
 *         sync_file_range(sfd, 0, 64, SYNC_FILE_RANGE_WRITE) ->
 *         rc=0 -- the async-issue flag door.
 *   ebd   syncfs(0x7fff) -> -EBADF (-9): the bad-fd refusal.
 *   eiv   sync_file_range(sfd, 0, 64, 0x8) -> -EINVAL (-22): a
 *         flag bit outside WRITE|WAIT_BEFORE|WAIT_AFTER refused.
 *   sf2   syncfs(sfd) again -> rc=0: the same-fd repeat door.
 *   mnt   partition-scan wait on /dev/vda1 (the MBR type-0x83
 *         entry at LBA 128 the VMM staged into the virtio_blk
 *         backing out of the cpio's disk.img member), sysfs
 *         dev/start/size verbatim, then
 *         mount("/dev/vda1", "/mnt", "ext4", 0) READ-WRITE +
 *         /proc/mounts row cross-check BEFORE the mark prints
 *         (dev/fstype/rw parsed off the kernel's own mount-table
 *         row -- measured, never echoed; the w25-mount-fs
 *         convention).
 *   bwr   open("/mnt/w25fs-b.bin", O_RDWR) (the file the pack
 *         populated with 0x5a fill via mke2fs -d) + write the
 *         27-byte W25FS-BDEV needle at offset 0.
 *   srb   sync_file_range(bfd, 0, 27, WRITE|WAIT_BEFORE|
 *         WAIT_AFTER) -> rc=0 -- the before-and-after flag pair
 *         exercised on a real (block-backed) filesystem.
 *   bsf   syncfs(bfd) -> rc=0 -- the fd-scoped flush ON the
 *         mounted backing: every dirty page of the ext4 lands on
 *         the virtio_blk media frames.
 *   brd   open("/dev/vda1", O_RDONLY) and stream-scan the whole
 *         partition for the needle -- the O_DIRECT-free readback
 *         (a plain buffered bdev read) that confirms the bytes
 *         reached media. The file's data block was never read
 *         through the bdev cache before (fresh write), so a hit
 *         can only come from post-flush disk bytes. sec= the
 *         needle's partition sector; the leg-side census scans
 *         the live backing independently (bsk=) and the two
 *         agree.
 *   umn   close(bfd) + umount2("/mnt") -> rc=0 + the post-detach
 *         open("/mnt/w25fs-b.bin") answers -ENOENT (post=2) --
 *         the unmount really detached (the w25mf post-mark
 *         precedent).
 *   cls   teardown closes (sfd, vfd) -- u= the count of rc==0.
 *   cnt   the leg ledger: sf= syncfs doors, sr= sync_file_range
 *         doors, fl= flush confirmations (rbk eq + brd eq).
 *   all   aggregate; park.
 *
 * The honest bound: any failure to mint a stage's own verdict
 * emits `w25fs fail <stage>` verbatim and parks -- `fail` sits
 * between the prefix and the stage name so no census needle can
 * alias it (zero exclusion guards by construction, same as
 * w25-ppoll). Wire order is the causal order:
 *
 *   ini < wrt < syf < rbk < srw < ebd < eiv < sf2 < mnt < bwr
 *   < srb < bsf < brd < umn < cls < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks and
 * runs no handler -- every mark emits from the main flow, one
 * whole line per com1_raw pass.
 *
 * Prefix note: the lane brief named the prefix `w25sf`, which is
 * already owned by w25-signalfd (its census + hush marks live at
 * this tree's tip). This persona emits `w25fs` (verified free
 * repo-wide at the branch point) and the sidecar + doc disclose
 * the rename verbatim. */
#include "w25-syncfs-uart.h"

/* The scratch file on the initramfs rootfs (ramfs -- a real fs
 * object, no media claim) and the pack-populated file inside the
 * mounted ext2-layout ext4. */
#define W25FS_SCRATCH "/w25fs.d"
#define W25FS_BDEVFILE "/mnt/w25fs-b.bin"

/* The scratch pattern: a 12-byte tag + position bytes, generated
 * -- the readback compares against this regenerated shape, never
 * a quoted constant. wbuf2 is the re-dirty leg's distinct tag. */
#define W25FS_WLEN 64

static void w25fs_pat(unsigned char *b, const char *tag,
                      unsigned char base)
{
    unsigned long i;
    for (i = 0; i < W25FS_WLEN; i++)
        b[i] = i < 12 ? (unsigned char)tag[i]
                      : (unsigned char)(base + (i & 0x3f));
}

static int w25fs_eq(const unsigned char *a, const unsigned char *b,
                    unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits between
 * the prefix and the stage name so the census needles can never
 * alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25fs fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25fy` prefix so a
 * garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty/block nodes
 * (vda/vda1 included); sysfs carries the partition record. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25fy printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25fy echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25fy echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25fy mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Read a small sysfs/proc text file into buf (NUL-terminated);
 * returns bytes read or negative errno. */
static long fs_slurp(const char *path, char *buf, unsigned long n)
{
    long fd = w25_open(path, O_RDONLY, 0);
    long rc;
    if (fd < 0)
        return fd;
    rc = w25_read((int)fd, buf, n - 1);
    w25_close((int)fd);
    if (rc >= 0)
        buf[rc] = 0;
    return rc;
}

/* Append a counted byte span (not NUL-terminated) to the line. */
static void fs_span(struct w25_ln *ln, const char *s,
                    unsigned long n)
{
    while (n-- && ln->n < W25_LN_MAX - 2)
        ln->b[ln->n++] = *s++;
}

void w25_main(void)
{
    static struct w25_ln ln;
    /* the scratch leg's buffers + the block-device stream scan */
    static unsigned char wbuf[W25FS_WLEN], wbuf2[W25FS_WLEN];
    static unsigned char rbuf[W25FS_WLEN];
    static unsigned char xbuf[65536];
    static unsigned char xtail[W25FS_BDEV_NLEN - 1];
    static char mbuf[768];
    static char fbuf[96];
    static char pd[24], ps[24], pz[24];
    int sfd = -1, bfd = -1, vfd = -1;
    int u_ok = 0;
    long r;
    int ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_wrt, v_syf, v_rbk, v_srw, v_ebd, v_eiv, v_sf2;
    int v_mnt, v_bwr, v_srb, v_bsf, v_brd, v_umn, v_cls;
    /* the leg ledger */
    unsigned long n_sf = 0, n_sr = 0, n_fl = 0;
    unsigned long tries, i;
    long mnt_rc, post;
    long found_off = -1, done = 0;
    unsigned long tail_n = 0;
    int scan_ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* wrt -- open the scratch file on the initramfs rootfs and
     * write the first 64-byte pattern: the dirty range every
     * scratch leg operates on. */
    w25fs_pat(wbuf, "W25FS-DIRTY-", 0x40);
    sfd = (int)w25_open(W25FS_SCRATCH,
                        O_RDWR | W25FS_O_CREAT | W25FS_O_TRUNC,
                        0644);
    if (sfd < 0) {
        v_wrt = 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25fs wrt fd=");
        w25fs_ln_i64(&ln, sfd);
        w25_ln_str(&ln, " rc=-1 ok=0");
        w25_ln_flush(&ln);
        fail(&ln, "wrt");
    }
    r = w25_write(sfd, (const char *)wbuf, W25FS_WLEN);
    v_wrt = (r == W25FS_WLEN);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs wrt fd=");
    w25fs_ln_i64(&ln, sfd);
    w25_ln_str(&ln, " rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_wrt);
    w25_ln_flush(&ln);
    if (!v_wrt)
        fail(&ln, "wrt");

    /* syf -- the first measured door: syncfs(2), the fd-scoped
     * whole-filesystem flush on the scratch file. */
    r = w25fs_syncfs(sfd);
    n_sf++;
    v_syf = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs syf rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_syf);
    w25_ln_flush(&ln);
    if (!v_syf)
        fail(&ln, "syf");

    /* rbk -- byte-exact readback of the dirty range post-flush. */
    r = w25fs_pread64(sfd, (char *)rbuf, W25FS_WLEN, 0);
    v_rbk = (r == W25FS_WLEN &&
             w25fs_eq(rbuf, wbuf, W25FS_WLEN));
    if (v_rbk)
        n_fl++;
    w25_ln_str(&ln, "veridian-ldd guest: w25fs rbk rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, r < 0 ? 0 : (unsigned long)r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)v_rbk);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rbk);
    w25_ln_flush(&ln);
    if (!v_rbk)
        fail(&ln, "rbk");

    /* srw -- re-dirty the range (a distinct tag), then
     * sync_file_range(fd, 0, 64, SYNC_FILE_RANGE_WRITE): the
     * async-issue form of the ranged flush. */
    w25fs_pat(wbuf2, "W25FS-DIRTY+", 0x60);
    r = w25fs_pwrite64(sfd, wbuf2, W25FS_WLEN, 0);
    {
        long w2 = r;
        r = w25fs_sync_file_range(sfd, 0, W25FS_WLEN,
                                  W25FS_SFR_WRITE);
        n_sr++;
        v_srw = (w2 == W25FS_WLEN && r == 0);
        w25_ln_str(&ln, "veridian-ldd guest: w25fs srw wr=");
        w25fs_ln_i64(&ln, w2);
        w25_ln_str(&ln, " rc=");
        w25fs_ln_i64(&ln, r);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_srw);
        w25_ln_flush(&ln);
        if (!v_srw)
            fail(&ln, "srw");
    }

    /* ebd -- the bad-fd refusal: syncfs on a descriptor the
     * persona never opened answers -EBADF. */
    r = w25fs_syncfs(0x7fff);
    n_sf++;
    v_ebd = (r == -W25FS_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs ebd rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ebd);
    w25_ln_flush(&ln);
    if (!v_ebd)
        fail(&ln, "ebd");

    /* eiv -- the bad-flag refusal: bit 3 is outside
     * WRITE|WAIT_BEFORE|WAIT_AFTER and must answer -EINVAL. */
    r = w25fs_sync_file_range(sfd, 0, W25FS_WLEN, 0x8);
    n_sr++;
    v_eiv = (r == -W25FS_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs eiv rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_flush(&ln);
    if (!v_eiv)
        fail(&ln, "eiv");

    /* sf2 -- a second syncfs on the same fd is accepted. */
    r = w25fs_syncfs(sfd);
    n_sf++;
    v_sf2 = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs sf2 rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sf2);
    w25_ln_flush(&ln);
    if (!v_sf2)
        fail(&ln, "sf2");

    /* mnt -- the block-device leg's mount. Partition-scan wait
     * first: /dev/vda1 appears only when the kernel parsed the
     * authored MBR entry off the live disk (a mount attempted
     * before the scan lands earns a false ENOENT, so the wait is
     * part of the evidence -- tr= the tries count). */
    tries = 0;
    {
        long dfd;
        for (; tries < 200; tries++) {
            dfd = w25_open("/dev/vda1", O_RDONLY | W25FS_O_NOFOLLOW,
                           0);
            if (dfd >= 0) {
                w25_close((int)dfd);
                break;
            }
            w25_nanosleep(0, 100000000);
        }
    }
    /* The kernel's own partition record, verbatim. */
    {
        const char *pth[3] = {
            "/sys/block/vda/vda1/dev",
            "/sys/block/vda/vda1/start",
            "/sys/block/vda/vda1/size",
        };
        char *dst[3] = { pd, ps, pz };
        int k;
        for (k = 0; k < 3; k++) {
            long sr = fs_slurp(pth[k], fbuf, sizeof fbuf);
            int j = 0;
            if (sr <= 0) {
                dst[k][0] = '?';
                dst[k][1] = 0;
                continue;
            }
            while (j < 23 && fbuf[j] && fbuf[j] != '\n')
                dst[k][j] = fbuf[j], j++;
            dst[k][j] = 0;
        }
    }
    /* THE MOUNT: read-write -- the lane's claim is the flush
     * path, so the fs must take dirty writes (w25-mount-fs's
     * MS_RDONLY read-path claim deliberately differs). The
     * /proc/mounts cross-check runs BEFORE the mnt mark prints:
     * dev/fstype/rw parse off the kernel's own mount-table row
     * (measured), never echoed from the call arguments. */
    mnt_rc = w25_mount("/dev/vda1", "/mnt", "ext4", 0);
    {
        const char *row = (const char *)0;
        unsigned long rowlen = 0, wlen = 0;
        int hit = 0, is_rw = 0;
        unsigned long ds = 0, de = 0, fs_s = 0, fs_e = 0;
        if (mnt_rc == 0) {
            long mrc = fs_slurp("/proc/mounts", mbuf, sizeof mbuf);
            const char *want = "/dev/vda1 /mnt ext4";
            while (want[wlen])
                wlen++;
            if (mrc > 0) {
                for (i = 0; i + wlen <= (unsigned long)mrc; i++) {
                    unsigned long j = 0;
                    while (j < wlen && mbuf[i + j] == want[j])
                        j++;
                    if (j == wlen) {
                        hit = 1;
                        row = mbuf + i;
                        break;
                    }
                }
            }
            if (row)
                while (row + rowlen < mbuf + mrc &&
                       row[rowlen] != '\n')
                    rowlen++;
        }
        if (row) {
            /* measured "<dev> <dir> <fstype> <flags>" tokens. */
            unsigned long s[4], e[4], p = 0;
            int t;
            for (t = 0; t < 4; t++) {
                while (p < rowlen && row[p] == ' ')
                    p++;
                s[t] = p;
                while (p < rowlen && row[p] != ' ')
                    p++;
                e[t] = p;
            }
            ds = s[0];
            de = e[0];
            fs_s = s[2];
            fs_e = e[2];
            /* "/dev/vda1" -> "vda1": drop the "/dev/" prefix. */
            if (de - ds > 5 && row[ds] == '/' && row[ds + 1] == 'd'
                && row[ds + 2] == 'e' && row[ds + 3] == 'v'
                && row[ds + 4] == '/') {
                ds += 5;
            }
            /* flags token: "rw" (read-write), not "ro". */
            if (e[3] - s[3] >= 2 && row[s[3]] == 'r' &&
                row[s[3] + 1] == 'w')
                is_rw = 1;
        }
        v_mnt = (mnt_rc == 0 && hit && is_rw);
        w25_ln_str(&ln, "veridian-ldd guest: w25fs mnt rc=");
        w25fs_ln_i64(&ln, mnt_rc);
        w25_ln_str(&ln, " dev=");
        if (row)
            fs_span(&ln, row + ds, de - ds);
        else
            w25_ln_str(&ln, "?");
        w25_ln_str(&ln, " fstype=");
        if (row)
            fs_span(&ln, row + fs_s, fs_e - fs_s);
        else
            w25_ln_str(&ln, "?");
        w25_ln_str(&ln, " rw=");
        w25_ln_u32(&ln, (unsigned long)is_rw);
        w25_ln_str(&ln, " hit=");
        w25_ln_u32(&ln, (unsigned long)hit);
        w25_ln_str(&ln, " tr=");
        w25_ln_u32(&ln, tries);
        w25_ln_str(&ln, " pd=");
        w25_ln_str(&ln, pd);
        w25_ln_str(&ln, " ps=");
        w25_ln_str(&ln, ps);
        w25_ln_str(&ln, " pz=");
        w25_ln_str(&ln, pz);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_mnt);
        w25_ln_flush(&ln);
        if (!v_mnt)
            fail(&ln, "mnt");
    }

    /* bwr -- write the backing-flush needle at offset 0 of the
     * pack-populated file inside the mounted ext4. */
    bfd = (int)w25_open(W25FS_BDEVFILE, O_RDWR, 0);
    if (bfd < 0) {
        v_bwr = 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25fs bwr fd=");
        w25fs_ln_i64(&ln, bfd);
        w25_ln_str(&ln, " rc=-1 ok=0");
        w25_ln_flush(&ln);
        fail(&ln, "bwr");
    }
    r = w25_write(bfd, W25FS_BDEV_NEEDLE, W25FS_BDEV_NLEN);
    v_bwr = (r == W25FS_BDEV_NLEN);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs bwr fd=");
    w25fs_ln_i64(&ln, bfd);
    w25_ln_str(&ln, " rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_bwr);
    w25_ln_flush(&ln);
    if (!v_bwr)
        fail(&ln, "bwr");

    /* srb -- the before-and-after flag pair on the real
     * block-backed fs: WRITE|WAIT_BEFORE|WAIT_AFTER submits the
     * dirty range and waits on it. */
    r = w25fs_sync_file_range(bfd, 0, W25FS_BDEV_NLEN,
                              W25FS_SFR_WRITE_AND_WAIT);
    n_sr++;
    v_srb = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs srb rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_srb);
    w25_ln_flush(&ln);
    if (!v_srb)
        fail(&ln, "srb");

    /* bsf -- the lane's headline: syncfs on a mounted-backing fd
     * flushes every dirty page of the ext4 to the virtio_blk
     * media frames. */
    r = w25fs_syncfs(bfd);
    n_sf++;
    v_bsf = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs bsf rc=");
    w25fs_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_bsf);
    w25_ln_flush(&ln);
    if (!v_bsf)
        fail(&ln, "bsf");

    /* brd -- the O_DIRECT-free readback: stream the whole
     * partition through a plain buffered bdev read and scan for
     * the needle. rc=0 means the scan ran to a clean EOF; sec=
     * is the needle's sector; eq=1 the byte-exact hit. */
    vfd = (int)w25_open("/dev/vda1", O_RDONLY | W25FS_O_NOFOLLOW,
                        0);
    scan_ok = 0;
    r = 0;
    if (vfd >= 0) {
        scan_ok = 1;
        for (;;) {
            long n = w25_read(vfd, (char *)xbuf, sizeof xbuf);
            unsigned long lim;
            if (n < 0) {
                r = n;
                scan_ok = 0;
                break;
            }
            if (n == 0)
                break;
            /* the scan window is tail ++ xbuf: a needle that
             * straddles the 64 KiB read boundary still lands. */
            lim = tail_n + (unsigned long)n;
            for (i = 0;
                 i + W25FS_BDEV_NLEN <= lim && found_off < 0;
                 i++) {
                int eq = 1;
                unsigned long j;
                for (j = 0; j < W25FS_BDEV_NLEN; j++) {
                    unsigned long k = i + j;
                    unsigned char c =
                        k < tail_n
                            ? xtail[k]
                            : xbuf[k - tail_n];
                    if (c != (unsigned char)
                            W25FS_BDEV_NEEDLE[j]) {
                        eq = 0;
                        break;
                    }
                }
                if (eq)
                    found_off = (long)(done - (long)tail_n +
                                       (long)i);
            }
            /* carry the last NLEN-1 stream bytes into tail. */
            {
                unsigned long keep = tail_n + (unsigned long)n;
                if (keep > W25FS_BDEV_NLEN - 1)
                    keep = W25FS_BDEV_NLEN - 1;
                {
                    unsigned long base = tail_n +
                                         (unsigned long)n - keep;
                    unsigned long j;
                    for (j = 0; j < keep; j++) {
                        unsigned long k = base + j;
                        xtail[j] = k < tail_n
                                       ? xtail[k]
                                       : xbuf[k - tail_n];
                    }
                    tail_n = keep;
                }
            }
            done += n;
        }
    }
    v_brd = (vfd >= 0 && scan_ok && found_off >= 0);
    if (v_brd)
        n_fl++;
    w25_ln_str(&ln, "veridian-ldd guest: w25fs brd rc=");
    w25fs_ln_i64(&ln, vfd < 0 ? (long)vfd : r);
    w25_ln_str(&ln, " sec=");
    w25_ln_u32(&ln, found_off < 0 ? 0
                                  : (unsigned long)found_off / 512);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)(found_off >= 0));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_brd);
    w25_ln_flush(&ln);
    if (!v_brd)
        fail(&ln, "brd");

    /* umn -- close the mounted-fs fd, detach the mount, then
     * prove the detach: opening the file path post-umount must
     * answer -ENOENT. */
    if (w25_close(bfd) == 0)
        u_ok++;
    r = w25fs_umount2("/mnt", 0);
    {
        long pfd;
        mnt_rc = r;
        pfd = w25_open(W25FS_BDEVFILE, O_RDONLY, 0);
        post = pfd < 0 ? pfd : 0;
        if (pfd >= 0)
            w25_close((int)pfd);
    }
    v_umn = (u_ok == 1 && mnt_rc == 0 &&
             post == -2 /* -ENOENT */);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs umn rc=");
    w25fs_ln_i64(&ln, mnt_rc);
    w25_ln_str(&ln, " cbf=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " post=");
    w25fs_ln_i64(&ln, post < 0 ? -post : post);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_umn);
    w25_ln_flush(&ln);
    if (!v_umn)
        fail(&ln, "umn");

    /* cls -- teardown closes (sfd, vfd). */
    u_ok = 0;
    if (w25_close(sfd) == 0)
        u_ok++;
    if (w25_close(vfd) == 0)
        u_ok++;
    v_cls = (u_ok == 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25fs cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: sf= syncfs doors, sr=
     * sync_file_range doors, fl= flush confirmations (rbk eq +
     * brd eq). */
    {
        int v_cnt = (n_sf == 4 && n_sr == 3 && n_fl == 2);
        w25_ln_str(&ln, "veridian-ldd guest: w25fs cnt sf=");
        w25_ln_u32(&ln, n_sf);
        w25_ln_str(&ln, " sr=");
        w25_ln_u32(&ln, n_sr);
        w25_ln_str(&ln, " fl=");
        w25_ln_u32(&ln, n_fl);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_cnt);
        w25_ln_flush(&ln);
        if (!v_cnt)
            fail(&ln, "cnt");
    }

    /* all -- the aggregate verdict, then park. */
    ok = v_ini & v_wrt & v_syf & v_rbk & v_srw & v_ebd & v_eiv &
         v_sf2 & v_mnt & v_bwr & v_srb & v_bsf & v_brd & v_umn &
         v_cls;
    w25_ln_str(&ln, "veridian-ldd guest: w25fs all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " wrt=");
    w25_ln_u32(&ln, (unsigned long)v_wrt);
    w25_ln_str(&ln, " syf=");
    w25_ln_u32(&ln, (unsigned long)v_syf);
    w25_ln_str(&ln, " rbk=");
    w25_ln_u32(&ln, (unsigned long)v_rbk);
    w25_ln_str(&ln, " srw=");
    w25_ln_u32(&ln, (unsigned long)v_srw);
    w25_ln_str(&ln, " ebd=");
    w25_ln_u32(&ln, (unsigned long)v_ebd);
    w25_ln_str(&ln, " eiv=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_str(&ln, " sf2=");
    w25_ln_u32(&ln, (unsigned long)v_sf2);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_str(&ln, " bwr=");
    w25_ln_u32(&ln, (unsigned long)v_bwr);
    w25_ln_str(&ln, " srb=");
    w25_ln_u32(&ln, (unsigned long)v_srb);
    w25_ln_str(&ln, " bsf=");
    w25_ln_u32(&ln, (unsigned long)v_bsf);
    w25_ln_str(&ln, " brd=");
    w25_ln_u32(&ln, (unsigned long)v_brd);
    w25_ln_str(&ln, " umn=");
    w25_ln_u32(&ln, (unsigned long)v_umn);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init
 * is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
