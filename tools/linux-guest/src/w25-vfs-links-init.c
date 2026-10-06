/* w25-vfs-links-init -- the guest-side link(2)/symlink(2)/
 * readlink(2)/rename(2)/unlink(2) driver for the w25-vfs-links
 * lane. Runs as /init inside the packed cpio (the w25 family
 * precedent: a tiny static -nostdlib persona, no busybox). The
 * mounted-ext2 surface (w25-mount-fs, w24-fileio-persist,
 * w25-syncfs) exercised open/read/write/stat/getdents/umount;
 * the namei link graph itself was never the measured object --
 * that headline is corrected by the w25-fsync-dir precedent:
 * rename(2) and unlink(2) were already dedicated measured
 * objects there (its counted w25fsd rnm/unl marks bind the
 * ops' own rcs plus dirent readbacks; its census counts
 * rnm=1/unl=1 and its ledger counts rn=1); readlink(2)
 * outputs are the measured fields of w25-unshare's counted
 * w25un nsp/dif marks; symlink(2) rcs are the measured
 * l1=/l2= fields of w25-openat2's counted w25o2 set mark.
 * This lane's true firsts: the link(2) door itself and the
 * hardlink shared-inode identity proof. The chain, all on
 * the guest-mounted ext2:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   mnt   partition-scan wait on /dev/vda1 (the MBR type-0x83
 *         entry at LBA 128 the VMM staged out of the cpio's
 *         disk.img member), sysfs dev/start/size verbatim, then
 *         mount("/dev/vda1", "/mnt", "ext4", 0) READ-WRITE +
 *         /proc/mounts row cross-check BEFORE the mark prints
 *         (the w25-mount-fs / F-W25MF-REV-3 convention: dev/
 *         fstype/rw parsed off the kernel's own mount-table
 *         row -- measured, never echoed).
 *   crt   open("/mnt/w25vl-a.txt", O_RDWR|O_CREAT|O_TRUNC, 0644)
 *         + a 48-byte patterned write; the fd stays open for the
 *         eof leg. stat(a) verifies S_IFREG + nlink=1 and latches
 *         st_ino.
 *   lnk   link("/mnt/w25vl-a.txt", "/mnt/w25vl-b.txt") -> rc=0 --
 *         the hardlink door: a second name on the same inode.
 *   hst   stat(a) + stat(b): st_ino equal (and equal to crt's),
 *         st_nlink == 2 on both -- the shared-inode proof.
 *   sym   symlink("/mnt/w25vl-a.txt", "/mnt/w25vl-s.txt") ->
 *         rc=0 -- the symlink door: a new S_IFLNK inode whose
 *         body is the target bytes.
 *   rlk   readlink(s) -> the verbatim target byte-exact (not
 *         NUL-terminated) + the follow-vs-nofollow distinguish:
 *         stat(s) resolves to the target's inode (ino == a) while
 *         lstat(s) reports the link's own inode with S_IFLNK.
 *   eex   link(a, s) -> -EEXIST (-17): the name-already-exists
 *         refusal on a second hardlink creation.
 *   rnm   rename(b, "/mnt/w25vl-c.txt") -> rc=0; the inode keeps
 *         its identity (stat(c).st_ino == a's, nlink still 2)
 *         while open(b) answers -ENOENT -- the old name is gone.
 *   exd   rename(c, "/w25vl-x.txt") -> -EXDEV (-18): the
 *         cross-filesystem refusal (ext4 dir -> the initramfs
 *         rootfs); c survives on /mnt unchanged.
 *   unl   unlink(c) -> rc=0; stat(a).nlink decays 2 -> 1; the
 *         getdents64 pair brackets the unlink: /mnt lists the
 *         c-name before and never after, while the a-name stays
 *         listed both times.
 *   eof   pread64(wfd, 1 byte, at st_size) -> rc=0 -- the EOF
 *         door on the surviving link's fd -- plus a byte-exact
 *         pread64(wfd, WLEN, 0) full readback of the pattern.
 *   eno   open(c) -> -ENOENT (the unlinked name) and
 *         link("/mnt/w25vl-absent.txt", "/mnt/w25vl-d.txt") ->
 *         -ENOENT (the missing-source refusal pair).
 *   cls   close(wfd) -> u=1 -- every /mnt fd is shut so the
 *         detach below is not -EBUSY.
 *   umn   umount2("/mnt", 0) -> rc=0 + the post-detach
 *         open("/mnt/w25vl-a.txt") answers -ENOENT (post=2) --
 *         the unmount really detached (the w25mf precedent).
 *   cnt   the leg ledger: lk= link doors, sy= symlink doors,
 *         rl= readlink doors, rn= rename doors, un= unlink
 *         doors, st= stat/lstat calls, gd= getdents64 listing passes.
 *   all   aggregate; park.
 *
 * The honest bound: any failure to mint a stage's own verdict
 * emits `w25vl fail <stage>` verbatim and parks -- `fail` sits
 * between the prefix and the stage name so no census needle can
 * alias it (zero exclusion guards by construction, same as
 * w25-ppoll/w25-syncfs). Wire order is the causal order:
 *
 *   ini < mnt < crt < lnk < hst < sym < rlk < eex < rnm < exd
 *   < unl < eof < eno < cls < umn < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks and
 * runs no handler -- every mark emits from the main flow, one
 * whole line per com1_raw pass.
 *
 * Prefix: `w25vl` (verified free repo-wide at the branch point);
 * the uncounted hush preamble emits under `w25vh`.
 */
#include "w25-vfs-links-uart.h"

#define W25VL_A "/mnt/w25vl-a.txt" /* the created file */
#define W25VL_B "/mnt/w25vl-b.txt" /* the hardlink name */
#define W25VL_C "/mnt/w25vl-c.txt" /* the rename target name */
#define W25VL_S "/mnt/w25vl-s.txt" /* the symlink name */
#define W25VL_D "/mnt/w25vl-d.txt" /* the ENOENT link target */
#define W25VL_GONE "/mnt/w25vl-absent.txt" /* never created */
#define W25VL_X "/w25vl-x.txt"     /* the EXDEV destination */

/* The file body: a 16-byte tag + position bytes, generated --
 * the readback compares against this regenerated shape, never a
 * quoted constant. */
#define W25VL_WLEN 48

static void w25vl_pat(unsigned char *b)
{
    const char *tag = "W25VL-LINK-GRAPH-";
    unsigned long i;
    for (i = 0; i < W25VL_WLEN; i++)
        b[i] = i < 16 ? (unsigned char)tag[i]
                      : (unsigned char)(0x30 + (i & 0xf));
}

static int w25vl_eq(const unsigned char *a, const unsigned char *b,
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
    w25_ln_str(ln, "veridian-ldd guest: w25vl fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25vh` prefix so a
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
        w25_ln_str(ln, "veridian-ldd guest: w25vh printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25vh echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25vh echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25vh mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Read a small sysfs/proc text file into buf (NUL-terminated);
 * returns bytes read or negative errno. */
static long vl_slurp(const char *path, char *buf, unsigned long n)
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
static void vl_span(struct w25_ln *ln, const char *s,
                    unsigned long n)
{
    while (n-- && ln->n < W25_LN_MAX - 2)
        ln->b[ln->n++] = *s++;
}

/* Does the getdents64 dump of fd `dfd` name `name`? Walks the
 * linux_dirent64 records by d_reclen; d_name is NUL-terminated
 * inside the record. Returns 1 present, 0 absent, -1 on a
 * getdents error. NOTE: the stream position does not rewind
 * between getdents64 syscalls -- a second scan on the same fd
 * would start at EOF and read a false absence, so every pass
 * opens its own fd (see vl_dir_has). */
static long vl_dirent_present(int dfd, const char *name,
                              unsigned long namelen)
{
    static unsigned char dbuf[1024];
    for (;;) {
        long n = w25vl_getdents64(dfd, dbuf, sizeof dbuf);
        long off;
        if (n < 0)
            return -1;
        if (n == 0)
            return 0;
        for (off = 0; off + W25VL_D_NAME <= n;) {
            unsigned long rl =
                (unsigned long)dbuf[off + W25VL_D_RECLEN] |
                ((unsigned long)dbuf[off + W25VL_D_RECLEN + 1]
                 << 8);
            const unsigned char *nm = dbuf + off + W25VL_D_NAME;
            unsigned long i = 0, ok = 1;
            if (rl == 0)
                break;
            for (; i < namelen; i++) {
                if (nm[i] != (unsigned char)name[i]) {
                    ok = 0;
                    break;
                }
            }
            if (ok && nm[namelen] == 0)
                return 1;
            off += (long)rl;
        }
    }
}

/* One fresh listing pass over `path` for `name`: opens the
 * directory, scans, closes. Every pass rides its own fd so a
 * prior pass's stream position can never shadow a live name.
 */
static long vl_dir_has(const char *path, const char *name,
                       unsigned long namelen)
{
    long dfd = w25_open(path, O_RDONLY, 0);
    long r;
    if (dfd < 0)
        return -1;
    r = vl_dirent_present((int)dfd, name, namelen);
    w25_close((int)dfd);
    return r;
}

static unsigned long vl_len(const char *s)
{
    unsigned long n = 0;
    while (s[n])
        n++;
    return n;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char wbuf[W25VL_WLEN], rbuf[96];
    static char mbuf[768];
    static char fbuf[96];
    static char pd[24], ps[24], pz[24];
    static struct w25vl_stat sa, sb;
    int wfd = -1;
    int u_ok = 0;
    long r;
    int ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_mnt, v_crt, v_lnk, v_hst, v_sym, v_rlk, v_eex;
    int v_rnm, v_exd, v_unl, v_eof, v_eno, v_cls, v_umn;
    /* the leg ledger */
    unsigned long n_lk = 0, n_sy = 0, n_rl = 0, n_rn = 0;
    unsigned long n_un = 0, n_st = 0, n_gd = 0;
    unsigned long tries, i;
    long mnt_rc, post;
    unsigned long ino_a = 0, nl_a = 0;
    unsigned long ino_b, ino_c, ino_s;
    unsigned long mode_a;
    long pre_c, post_c, post_a;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* mnt -- the block-device leg's mount. Partition-scan wait
     * first: /dev/vda1 appears only when the kernel parsed the
     * authored MBR entry off the live disk (a mount attempted
     * before the scan lands earns a false ENOENT, so the wait is
     * part of the evidence -- tr= the tries count). */
    tries = 0;
    {
        long dfd;
        for (; tries < 200; tries++) {
            dfd = w25_open("/dev/vda1", O_RDONLY | W25VL_O_NOFOLLOW,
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
            long sr = vl_slurp(pth[k], fbuf, sizeof fbuf);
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
    /* THE MOUNT: read-write -- the link-graph legs create and
     * destroy names, so the fs must take mutations. The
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
            long mrc = vl_slurp("/proc/mounts", mbuf, sizeof mbuf);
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
        w25_ln_str(&ln, "veridian-ldd guest: w25vl mnt rc=");
        w25vl_ln_i64(&ln, mnt_rc);
        w25_ln_str(&ln, " dev=");
        if (row)
            vl_span(&ln, row + ds, de - ds);
        else
            w25_ln_str(&ln, "?");
        w25_ln_str(&ln, " fstype=");
        if (row)
            vl_span(&ln, row + fs_s, fs_e - fs_s);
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

    /* crt -- create the file on the mounted fs and write the
     * pattern. The fd stays open (the eof leg's reader). stat(a)
     * proves the fresh inode: S_IFREG + nlink=1 + st_ino
     * latched. */
    w25vl_pat(wbuf);
    wfd = (int)w25_open(W25VL_A,
                        O_RDWR | W25VL_O_CREAT | W25VL_O_TRUNC,
                        0644);
    if (wfd < 0) {
        v_crt = 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25vl crt fd=");
        w25vl_ln_i64(&ln, wfd);
        w25_ln_str(&ln, " rc=-1 ok=0");
        w25_ln_flush(&ln);
        fail(&ln, "crt");
    }
    r = w25_write(wfd, (const char *)wbuf, W25VL_WLEN);
    {
        long s_rc = w25vl_stat(W25VL_A, &sa);
        n_st++;
        ino_a = w25vl_stat_u64(&sa, W25VL_ST_INO);
        nl_a = w25vl_stat_u64(&sa, W25VL_ST_NLINK);
        mode_a = w25vl_stat_u32(&sa, W25VL_ST_MODE);
        v_crt = (r == W25VL_WLEN && s_rc == 0 && nl_a == 1 &&
                 (mode_a & W25VL_S_IFMT) == W25VL_S_IFREG);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25vl crt fd=");
    w25vl_ln_i64(&ln, wfd);
    w25_ln_str(&ln, " w=");
    w25vl_ln_i64(&ln, r);
    w25_ln_str(&ln, " ino=");
    w25_ln_u32(&ln, ino_a);
    w25_ln_str(&ln, " nl=");
    w25_ln_u32(&ln, nl_a);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_crt);
    w25_ln_flush(&ln);
    if (!v_crt)
        fail(&ln, "crt");

    /* lnk -- the hardlink door: a second name on the same inode. */
    r = w25vl_link(W25VL_A, W25VL_B);
    n_lk++;
    v_lnk = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl lnk rc=");
    w25vl_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_lnk);
    w25_ln_flush(&ln);
    if (!v_lnk)
        fail(&ln, "lnk");

    /* hst -- the shared-inode proof: stat both names, st_ino
     * equal (== crt's latch) and nlink 2 on each. */
    {
        long r1 = w25vl_stat(W25VL_A, &sa);
        long r2 = w25vl_stat(W25VL_B, &sb);
        n_st += 2;
        ino_b = w25vl_stat_u64(&sb, W25VL_ST_INO);
        nl_a = w25vl_stat_u64(&sa, W25VL_ST_NLINK);
        v_hst = (r1 == 0 && r2 == 0 && ino_b == ino_a &&
                 nl_a == 2 &&
                 w25vl_stat_u64(&sb, W25VL_ST_NLINK) == 2);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25vl hst ino=");
    w25_ln_u32(&ln, ino_b);
    w25_ln_str(&ln, " nl=");
    w25_ln_u32(&ln, nl_a);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)(ino_b == ino_a));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_hst);
    w25_ln_flush(&ln);
    if (!v_hst)
        fail(&ln, "hst");

    /* sym -- the symlink door: a new S_IFLNK inode carrying the
     * target bytes. */
    r = w25vl_symlink(W25VL_A, W25VL_S);
    n_sy++;
    v_sym = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl sym rc=");
    w25vl_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sym);
    w25_ln_flush(&ln);
    if (!v_sym)
        fail(&ln, "sym");

    /* rlk -- the round-trip: readlink returns the verbatim
     * target bytes (not NUL-terminated), then the follow-vs-
     * nofollow distinguish: stat(s) resolves to the target inode
     * (st_ino == a's), lstat(s) reports the link's own inode
     * with S_IFLNK. */
    {
        unsigned long want = vl_len(W25VL_A);
        long n = w25vl_readlink(W25VL_S, (char *)rbuf,
                                sizeof rbuf - 1);
        long r1, r2;
        int fo, li;
        n_rl++;
        if (n >= 0 && n < (long)sizeof rbuf)
            rbuf[n] = 0;
        r1 = w25vl_stat(W25VL_S, &sa);
        r2 = w25vl_lstat(W25VL_S, &sb);
        n_st += 2;
        ino_s = w25vl_stat_u64(&sb, W25VL_ST_INO);
        fo = (r1 == 0 &&
              w25vl_stat_u64(&sa, W25VL_ST_INO) == ino_a);
        li = (r2 == 0 && ino_s != ino_a &&
              (w25vl_stat_u32(&sb, W25VL_ST_MODE) & W25VL_S_IFMT)
                  == W25VL_S_IFLNK);
        v_rlk = (n == (long)want &&
                 w25vl_eq(rbuf, (const unsigned char *)W25VL_A,
                          want) &&
                 fo && li);
        w25_ln_str(&ln, "veridian-ldd guest: w25vl rlk n=");
        w25vl_ln_i64(&ln, n);
        w25_ln_str(&ln, " eq=");
        w25_ln_u32(&ln, (unsigned long)(n == (long)want &&
                     w25vl_eq(rbuf,
                              (const unsigned char *)W25VL_A,
                              want)));
        w25_ln_str(&ln, " fo=");
        w25_ln_u32(&ln, (unsigned long)fo);
        w25_ln_str(&ln, " li=");
        w25_ln_u32(&ln, (unsigned long)li);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_rlk);
        w25_ln_flush(&ln);
        if (!v_rlk)
            fail(&ln, "rlk");
    }

    /* eex -- the name-exists refusal: a second link() onto the
     * symlink's name answers -EEXIST. */
    r = w25vl_link(W25VL_A, W25VL_S);
    n_lk++;
    v_eex = (r == -W25VL_EEXIST);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl eex rc=");
    w25vl_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eex);
    w25_ln_flush(&ln);
    if (!v_eex)
        fail(&ln, "eex");

    /* rnm -- the same-dir rename: the inode keeps its identity
     * under the new name (stat(c).st_ino == a's, nlink still 2)
     * and the old name is gone (open(b) -> -ENOENT). */
    r = w25vl_rename(W25VL_B, W25VL_C);
    n_rn++;
    {
        long r2 = w25vl_stat(W25VL_C, &sb);
        long en;
        long bfd;
        n_st++;
        ino_c = r2 == 0 ? w25vl_stat_u64(&sb, W25VL_ST_INO) : 0;
        bfd = w25_open(W25VL_B, O_RDONLY | W25VL_O_NOFOLLOW, 0);
        en = bfd < 0 ? bfd : 0;
        if (bfd >= 0)
            w25_close((int)bfd);
        v_rnm = (r == 0 && r2 == 0 && ino_c == ino_a &&
                 w25vl_stat_u64(&sb, W25VL_ST_NLINK) == 2 &&
                 en == -W25VL_ENOENT);
        w25_ln_str(&ln, "veridian-ldd guest: w25vl rnm rc=");
        w25vl_ln_i64(&ln, r);
        w25_ln_str(&ln, " ino=");
        w25_ln_u32(&ln, ino_c);
        w25_ln_str(&ln, " nl=");
        w25_ln_u32(&ln,
                   r2 == 0
                       ? w25vl_stat_u64(&sb, W25VL_ST_NLINK)
                       : 0);
        w25_ln_str(&ln, " en=");
        w25vl_ln_i64(&ln, en < 0 ? -en : en);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_rnm);
        w25_ln_flush(&ln);
        if (!v_rnm)
            fail(&ln, "rnm");
    }

    /* exd -- the cross-filesystem refusal: rename of the
     * ext4-mounted name onto the initramfs rootfs answers
     * -EXDEV; the source name survives on /mnt. */
    r = w25vl_rename(W25VL_C, W25VL_X);
    n_rn++;
    v_exd = (r == -W25VL_EXDEV);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl exd rc=");
    w25vl_ln_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_exd);
    w25_ln_flush(&ln);
    if (!v_exd)
        fail(&ln, "exd");

    /* unl -- the unlink leg: the getdents64 pair brackets the
     * removal (the c-name listed before, absent after), nlink
     * decays 2 -> 1 on the surviving a-name. Each listing pass
     * opens its own fd -- a shared fd's stream position would
     * sit at EOF after the first pass and shadow the a-name
     * (the iter-1 defect: post=-1 keep=0 ok=0). */
    {
        pre_c = vl_dir_has("/mnt", "w25vl-c.txt", 11);
        n_gd++;
        r = w25vl_unlink(W25VL_C);
        n_un++;
        {
            long r2 = w25vl_stat(W25VL_A, &sa);
            n_st++;
            nl_a = r2 == 0
                       ? w25vl_stat_u64(&sa, W25VL_ST_NLINK)
                       : 0;
        }
        post_c = vl_dir_has("/mnt", "w25vl-c.txt", 11);
        n_gd++;
        post_a = vl_dir_has("/mnt", "w25vl-a.txt", 11);
        n_gd++;
        v_unl = (r == 0 && nl_a == 1 && pre_c == 1 &&
                 post_c == 0 && post_a == 1);
        w25_ln_str(&ln, "veridian-ldd guest: w25vl unl rc=");
        w25vl_ln_i64(&ln, r);
        w25_ln_str(&ln, " nl=");
        w25_ln_u32(&ln, nl_a);
        w25_ln_str(&ln, " pre=");
        w25vl_ln_i64(&ln, pre_c);
        w25_ln_str(&ln, " post=");
        w25vl_ln_i64(&ln, post_c);
        w25_ln_str(&ln, " keep=");
        w25vl_ln_i64(&ln, post_a);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_unl);
        w25_ln_flush(&ln);
        if (!v_unl)
            fail(&ln, "unl");
    }

    /* eof -- the EOF door on the surviving link's fd: a pread64
     * at exactly st_size answers 0 bytes, and a full-range
     * pread64 re-reads the pattern byte-exact through the
     * hardlink's own name. */
    {
        long n0 = w25vl_pread64(wfd, (char *)rbuf, 1,
                              W25VL_WLEN);
        long n1 = w25vl_pread64(wfd, (char *)rbuf, W25VL_WLEN, 0);
        v_eof = (n0 == 0 && n1 == W25VL_WLEN &&
                 w25vl_eq(rbuf, wbuf, W25VL_WLEN));
        w25_ln_str(&ln, "veridian-ldd guest: w25vl eof rc=");
        w25vl_ln_i64(&ln, n0);
        w25_ln_str(&ln, " n=");
        w25vl_ln_i64(&ln, n1);
        w25_ln_str(&ln, " eq=");
        w25_ln_u32(&ln,
                   (unsigned long)(n1 == W25VL_WLEN &&
                                   w25vl_eq(rbuf, wbuf,
                                            W25VL_WLEN)));
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_eof);
        w25_ln_flush(&ln);
        if (!v_eof)
            fail(&ln, "eof");
    }

    /* eno -- the missing-name refusal pair: open of the
     * unlinked name answers -ENOENT, and link() on a source
     * that was never created answers -ENOENT. */
    {
        long cfd = w25_open(W25VL_C, O_RDONLY | W25VL_O_NOFOLLOW,
                            0);
        long e1 = cfd < 0 ? cfd : 0;
        long e2;
        if (cfd >= 0)
            w25_close((int)cfd);
        e2 = w25vl_link(W25VL_GONE, W25VL_D);
        n_lk++;
        v_eno = (e1 == -W25VL_ENOENT && e2 == -W25VL_ENOENT);
        w25_ln_str(&ln, "veridian-ldd guest: w25vl eno rc=");
        w25vl_ln_i64(&ln, e1);
        w25_ln_str(&ln, " rc2=");
        w25vl_ln_i64(&ln, e2);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_eno);
        w25_ln_flush(&ln);
        if (!v_eno)
            fail(&ln, "eno");
    }

    /* cls -- the teardown close: the surviving file's fd, still
     * open since crt. u= the count of rc==0. */
    u_ok = 0;
    if (w25_close(wfd) == 0)
        u_ok++;
    v_cls = (u_ok == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* umn -- detach the mount, then prove the detach: opening
     * the file path post-umount must answer -ENOENT. */
    r = w25vl_umount2("/mnt", 0);
    {
        long pfd;
        mnt_rc = r;
        pfd = w25_open(W25VL_A, O_RDONLY, 0);
        post = pfd < 0 ? pfd : 0;
        if (pfd >= 0)
            w25_close((int)pfd);
    }
    v_umn = (mnt_rc == 0 && post == -2 /* -ENOENT */);
    w25_ln_str(&ln, "veridian-ldd guest: w25vl umn rc=");
    w25vl_ln_i64(&ln, mnt_rc);
    w25_ln_str(&ln, " post=");
    w25vl_ln_i64(&ln, post < 0 ? -post : post);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_umn);
    w25_ln_flush(&ln);
    if (!v_umn)
        fail(&ln, "umn");

    /* cnt -- the leg ledger: lk= link doors, sy= symlink doors,
     * rl= readlink doors, rn= rename doors, un= unlink doors,
     * st= stat/lstat calls, gd= getdents64 listing passes. */
    {
        int v_cnt = (n_lk == 3 && n_sy == 1 && n_rl == 1 &&
                     n_rn == 2 && n_un == 1 && n_st == 7 &&
                     n_gd == 3);
        w25_ln_str(&ln, "veridian-ldd guest: w25vl cnt lk=");
        w25_ln_u32(&ln, n_lk);
        w25_ln_str(&ln, " sy=");
        w25_ln_u32(&ln, n_sy);
        w25_ln_str(&ln, " rl=");
        w25_ln_u32(&ln, n_rl);
        w25_ln_str(&ln, " rn=");
        w25_ln_u32(&ln, n_rn);
        w25_ln_str(&ln, " un=");
        w25_ln_u32(&ln, n_un);
        w25_ln_str(&ln, " st=");
        w25_ln_u32(&ln, n_st);
        w25_ln_str(&ln, " gd=");
        w25_ln_u32(&ln, n_gd);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_cnt);
        w25_ln_flush(&ln);
        if (!v_cnt)
            fail(&ln, "cnt");
    }

    /* all -- the aggregate verdict, then park. */
    ok = v_ini & v_mnt & v_crt & v_lnk & v_hst & v_sym & v_rlk &
         v_eex & v_rnm & v_exd & v_unl & v_eof & v_eno & v_cls &
         v_umn;
    w25_ln_str(&ln, "veridian-ldd guest: w25vl all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_str(&ln, " crt=");
    w25_ln_u32(&ln, (unsigned long)v_crt);
    w25_ln_str(&ln, " lnk=");
    w25_ln_u32(&ln, (unsigned long)v_lnk);
    w25_ln_str(&ln, " hst=");
    w25_ln_u32(&ln, (unsigned long)v_hst);
    w25_ln_str(&ln, " sym=");
    w25_ln_u32(&ln, (unsigned long)v_sym);
    w25_ln_str(&ln, " rlk=");
    w25_ln_u32(&ln, (unsigned long)v_rlk);
    w25_ln_str(&ln, " eex=");
    w25_ln_u32(&ln, (unsigned long)v_eex);
    w25_ln_str(&ln, " rnm=");
    w25_ln_u32(&ln, (unsigned long)v_rnm);
    w25_ln_str(&ln, " exd=");
    w25_ln_u32(&ln, (unsigned long)v_exd);
    w25_ln_str(&ln, " unl=");
    w25_ln_u32(&ln, (unsigned long)v_unl);
    w25_ln_str(&ln, " eof=");
    w25_ln_u32(&ln, (unsigned long)v_eof);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " umn=");
    w25_ln_u32(&ln, (unsigned long)v_umn);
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
