/* w25-fsync-dir-init -- the guest-side fsync(2)/fdatasync(2)
 * on DIRECTORY fds driver for the w25-fsync-dir lane. Runs as
 * /init inside the packed cpio (the w25 family precedent: a
 * tiny static -nostdlib persona, no busybox). fsync appeared
 * in the tree only as a file-scoped stage inside
 * w24-fileio-persist (`w dsy` flushed a regular fd, the dir
 * flush rode unmeasured); fsync on a DIRECTORY fd (draining
 * the dirent inode of a create/rename/unlink), fdatasync(2),
 * and the pair's refusal taxonomy were never the measured
 * object. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   mkd   mkdir /w25fsd.d on the writable ramfs rootfs.
 *   dfd   open /w25fsd.d O_RDONLY|O_DIRECTORY -- the dirfd
 *         every flush door rides.
 *   crt   create /w25fsd.d/fsd.t1 (O_RDWR|CREAT|TRUNC) +
 *         write the 4 KiB pattern (b[i] = i*0x9e+0x3d) -- the
 *         dirent mutation the dirfd fsync drains.
 *   fsy   fsync(dirfd) rc=0 THEN the dirent readback off a
 *         fresh O_DIRECTORY open: getdents64 records carry
 *         fsd.t1 byte-exact with d_type=DT_REG (de=1) -- the
 *         create's dirent flushed, not just the file's data.
 *   rnm   rename fsd.t1 -> fsd.rn rc=0 + readback: the new
 *         dirent fsd.rn present (ne=1) and the old fsd.t1
 *         absent (og=1).
 *   fda   fdatasync(dirfd) rc=0 + the fsd.rn dirent still
 *         byte-exact (de=1) -- the data-only sibling drains
 *         the same dirent inode.
 *   unl   a second dirent mutation: create fsd.t2, unlink it,
 *         fsync(dirfd) rc=0 -> readback: fsd.t2 gone (ug=1)
 *         while the sibling fsd.rn survives (kp=1).
 *   fil   fsync on the regular-file fd still rc=0 -- the
 *         baseline door.
 *   ebf   fsync on a closed dirfd -> -EBADF.
 *   eiv   fsync on a pipe end -> -EINVAL (host-verified 6.8:
 *         the pipe f_op has no fsync door at all; -ESPIPE is
 *         the seek-class refusal, not this one).
 *   ero   the rdonly-mount door: mount ramfs MS_RDONLY over
 *         /w25fsd.ro (the mount layer permitting -- the
 *         fragment carries CONFIG_TMPFS=y and ramfs is
 *         builtin), fsync + fdatasync on its dirfd recorded
 *         verbatim (rc 0 or -EROFS both honest).
 *   cls   teardown: close the watched fds, unlink fsd.rn,
 *         rmdir both dirs -- u= count of rc==0 ops.
 *   cnt   the leg ledger: fs= fsync calls, fd= fdatasync
 *         calls, dr= dirent/dir ops (mkdir + O_DIRECTORY
 *         opens + O_CREAT-in-dir + getdents64 + unlink +
 *         rmdir), rn= renames.
 *   all   aggregate; park.
 *
 * The honest bound: on the ramfs rootfs the dirent store IS
 * the metadata -- the wire claim per door is the flush's rc
 * plus the getdents64 dirent records byte-exact before/after,
 * never a kernel-internal writeback state. Any failure to
 * mint a stage's own verdict emits `w25fsd fail <stage>`
 * verbatim and parks -- `fail` sits between the prefix and
 * the stage name so no census needle can alias it (zero
 * exclusion guards by construction, same as w25-madvise).
 * Wire order is the causal order:
 *
 *   ini < mkd < dfd < crt < fsy < rnm < fda < unl < fil
 *   < ebf < eiv < ero < cls < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks and
 * installs no signal handler -- every mark emits from the
 * main flow after its own rc check. -nostdlib static binary
 * -- the radix-12 payload budget rules glibc statics out,
 * same as the rest of the w25 family.
 */
#include "w25-fsync-dir-uart.h"

#define W25FSD_PAT_LEN 4096UL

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
    w25_ln_str(ln, "veridian-ldd guest: w25fsd fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25rz` prefix so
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
        w25_ln_str(ln, "veridian-ldd guest: w25rz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25rz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25rz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25rz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the rc/errno fields (rc=-9 / rc=-22 /
 * rc=-30 carry the sign verbatim). */
static void w25fsd_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

static int w25fsd_streq(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

/* The file pattern: b[i] = i*0x9e+0x3d. */
static void w25fsd_fill(volatile unsigned char *p, unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        p[i] = (unsigned char)(i * 0x9e + 0x3d);
}

/* linux_dirent64 layout (uapi): d_ino u64 @0, d_off s64 @8,
 * d_reclen u16 @16, d_type u8 @18, d_name[] @19. The readback
 * walks the records byte-wise -- the packed buffer guarantees
 * no alignment. */
#define W25FSD_DE_RECLEN 16
#define W25FSD_DE_TYPE   18
#define W25FSD_DE_NAME   19
#define W25FSD_DT_REG    8

static unsigned char w25fsd_dbuf[2048];

/* Open `path` as O_RDONLY|O_DIRECTORY, run one getdents64
 * sweep, and report whether `name` sits in a record
 * byte-exact (want_type < 0 matches any d_type, else must
 * equal -- DT_REG for the files this persona makes). dr_ops
 * counts the two dir syscalls the sweep rides (open +
 * getdents64); a failed open still counts the attempt. */
static int w25fsd_dirent_has(const char *path, const char *name,
                             int want_type, unsigned long *dr_ops)
{
    long fd, n;
    unsigned long off;
    int found = 0;

    fd = w25_open(path, O_RDONLY | W25FSD_O_DIRECTORY, 0);
    (*dr_ops)++;
    if (fd < 0)
        return -1;
    n = w25fsd_getdents64((int)fd, w25fsd_dbuf,
                          (unsigned long)sizeof(w25fsd_dbuf));
    (*dr_ops)++;
    w25_close((int)fd);
    if (n <= 0)
        return -1;
    off = 0;
    while (off < (unsigned long)n) {
        unsigned rl = (unsigned)w25fsd_dbuf[off + W25FSD_DE_RECLEN] |
                      ((unsigned)w25fsd_dbuf[off + W25FSD_DE_RECLEN + 1]
                       << 8);
        unsigned ty = (unsigned)w25fsd_dbuf[off + W25FSD_DE_TYPE];
        const char *nm = (const char *)&w25fsd_dbuf[off +
                                                  W25FSD_DE_NAME];
        if (rl < W25FSD_DE_NAME || off + rl > (unsigned long)n)
            break;
        if (w25fsd_streq(nm, name) &&
            (want_type < 0 || (int)ty == want_type))
            found = 1;
        off += rl;
    }
    return found;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char filepat[W25FSD_PAT_LEN];
    int dfd = -1, ffd = -1, pf[2];
    int ro_mounted = 0, rofd = -1, ro_mkd = 0;
    long r, w, mrc = -1, frc = -1, drc = -1;
    int ok, u_ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_mkd, v_dfd, v_crt, v_fsy, v_rnm, v_fda, v_unl;
    int v_fil, v_ebf, v_eiv, v_ero, v_cls;
    unsigned long n_fs = 0, n_fd = 0, n_dr = 0, n_rn = 0;
    int de, ne, og, ug, kp;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* mkd -- the watched directory on the ramfs rootfs. */
    r = w25fsd_mkdir("/w25fsd.d", 0700);
    n_dr++;
    v_mkd = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd mkd rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mkd);
    w25_ln_flush(&ln);
    if (!v_mkd)
        fail(&ln, "mkd");

    /* dfd -- the dirfd every flush door rides: read-only +
     * O_DIRECTORY; a flush drains the inode, it does not need
     * write access on the fd. */
    dfd = (int)w25_open("/w25fsd.d",
                        O_RDONLY | W25FSD_O_DIRECTORY, 0);
    n_dr++;
    v_dfd = (dfd >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd dfd fd=");
    w25fsd_i64(&ln, dfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dfd);
    w25_ln_flush(&ln);
    if (!v_dfd)
        fail(&ln, "dfd");

    /* crt -- the dirent mutation: create fsd.t1 inside the
     * watched dir and lay down the 4 KiB pattern. */
    w25fsd_fill(filepat, W25FSD_PAT_LEN);
    ffd = (int)w25_open("/w25fsd.d/fsd.t1",
                        O_RDWR | W25FSD_O_CREAT | W25FSD_O_TRUNC,
                        0600);
    n_dr++;
    w = (ffd >= 0) ? w25_write(ffd, (const char *)filepat,
                               W25FSD_PAT_LEN)
                   : -1;
    v_crt = (ffd >= 0 && w == (long)W25FSD_PAT_LEN);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd crt fd=");
    w25fsd_i64(&ln, ffd);
    w25_ln_str(&ln, " w=");
    w25fsd_i64(&ln, w);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_crt);
    w25_ln_flush(&ln);
    if (!v_crt)
        fail(&ln, "crt");

    /* fsy -- THE measured door: fsync on the DIRECTORY fd
     * drains the dirent inode the create dirtied, then the
     * fresh-open getdents64 sweep proves fsd.t1's record
     * byte-exact (name + DT_REG) -- the dirent flushed, not
     * just the file's data. */
    r = w25fsd_fsync(dfd);
    n_fs++;
    de = w25fsd_dirent_has("/w25fsd.d", "fsd.t1", W25FSD_DT_REG,
                           &n_dr);
    v_fsy = (r == 0 && de == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd fsy rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " de=");
    w25fsd_i64(&ln, de);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fsy);
    w25_ln_flush(&ln);
    if (!v_fsy)
        fail(&ln, "fsy");

    /* rnm -- the rename dirent mutation: fsd.t1 -> fsd.rn,
     * then the readback names the new record byte-exact and
     * the old one absent. */
    r = w25fsd_rename("/w25fsd.d/fsd.t1", "/w25fsd.d/fsd.rn");
    n_rn++;
    ne = w25fsd_dirent_has("/w25fsd.d", "fsd.rn", W25FSD_DT_REG,
                           &n_dr);
    og = (w25fsd_dirent_has("/w25fsd.d", "fsd.t1",
                            W25FSD_DT_REG, &n_dr) == 0);
    v_rnm = (r == 0 && ne == 1 && og == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd rnm rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " ne=");
    w25fsd_i64(&ln, ne);
    w25_ln_str(&ln, " og=");
    w25_ln_u32(&ln, (unsigned long)og);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rnm);
    w25_ln_flush(&ln);
    if (!v_rnm)
        fail(&ln, "rnm");

    /* fda -- the data-only sibling on the dirfd: fdatasync
     * drains the same dirent inode; the fsd.rn record reads
     * back byte-exact after it. */
    r = w25fsd_fdatasync(dfd);
    n_fd++;
    de = w25fsd_dirent_has("/w25fsd.d", "fsd.rn", W25FSD_DT_REG,
                           &n_dr);
    v_fda = (r == 0 && de == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd fda rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " de=");
    w25fsd_i64(&ln, de);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fda);
    w25_ln_flush(&ln);
    if (!v_fda)
        fail(&ln, "fda");

    /* unl -- the unlink dirent mutation: a second file
     * created then removed inside the watched dir; the dirfd
     * fsync drains that delta too (fsd.t2 gone, fsd.rn kept). */
    {
        int t2 = (int)w25_open("/w25fsd.d/fsd.t2",
                               O_RDWR | W25FSD_O_CREAT |
                                   W25FSD_O_TRUNC,
                               0600);
        n_dr++;
        if (t2 >= 0)
            w25_close(t2);
        r = w25fsd_unlink("/w25fsd.d/fsd.t2");
        n_dr++;
        if (r == 0) {
            r = w25fsd_fsync(dfd);
            n_fs++;
        }
    }
    ug = (w25fsd_dirent_has("/w25fsd.d", "fsd.t2", -1, &n_dr) == 0);
    kp = w25fsd_dirent_has("/w25fsd.d", "fsd.rn", W25FSD_DT_REG,
                           &n_dr);
    v_unl = (r == 0 && ug == 1 && kp == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd unl rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " ug=");
    w25_ln_u32(&ln, (unsigned long)ug);
    w25_ln_str(&ln, " kp=");
    w25_ln_u32(&ln, (unsigned long)kp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unl);
    w25_ln_flush(&ln);
    if (!v_unl)
        fail(&ln, "unl");

    /* fil -- the baseline door: fsync on the regular-file fd
     * (still open from crt) must return rc=0. */
    r = w25fsd_fsync(ffd);
    n_fs++;
    v_fil = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd fil rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fil);
    w25_ln_flush(&ln);
    if (!v_fil)
        fail(&ln, "fil");

    /* The refusal doors -- every rc recorded verbatim and
     * checked against the pinned errno. */
    {
        int zfd = (int)w25_open("/w25fsd.d",
                                O_RDONLY | W25FSD_O_DIRECTORY, 0);
        n_dr++;
        if (zfd >= 0)
            w25_close(zfd);
        r = w25fsd_fsync(zfd);
        n_fs++;
        v_ebf = (zfd >= 0 && r == -W25FSD_EBADF);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd ebf rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ebf);
    w25_ln_flush(&ln);
    if (!v_ebf)
        fail(&ln, "ebf");

    /* eiv -- a pipe end carries no fsync f_op at all:
     * fsync on it must refuse -EINVAL (the -ESPIPE class is
     * the seek-door refusal; host-verified 6.8 verbatim). */
    pf[0] = -1;
    pf[1] = -1;
    r = w25_pipe(pf);
    if (r == 0) {
        r = w25fsd_fsync(pf[0]);
        n_fs++;
        w25_close(pf[0]);
        w25_close(pf[1]);
    }
    v_eiv = (r == -W25FSD_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd eiv rc=");
    w25fsd_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_flush(&ln);
    if (!v_eiv)
        fail(&ln, "eiv");

    /* ero -- the rdonly-mount door: ramfs MS_RDONLY over
     * /w25fsd.ro if the mount layer allows (mrc recorded
     * verbatim; the mkdir counts dr regardless). On the mount
     * the flush doors run verbatim -- rc 0 (nothing dirty) or
     * -EROFS are both honest verdicts. */
    mrc = w25fsd_mkdir("/w25fsd.ro", 0700);
    n_dr++;
    if (mrc == 0) {
        ro_mkd = 1;
        mrc = w25_mount("ramfs", "/w25fsd.ro", "ramfs",
                        W25FSD_MS_RDONLY);
        if (mrc == 0) {
            ro_mounted = 1;
            rofd = (int)w25_open("/w25fsd.ro",
                                 O_RDONLY | W25FSD_O_DIRECTORY, 0);
            n_dr++;
            if (rofd >= 0) {
                frc = w25fsd_fsync(rofd);
                n_fs++;
                drc = w25fsd_fdatasync(rofd);
                n_fd++;
            }
        }
    }
    v_ero = (mrc != 0) ||
            (rofd >= 0 &&
             (frc == 0 || frc == -W25FSD_EROFS) &&
             (drc == 0 || drc == -W25FSD_EROFS));
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd ero mrc=");
    w25fsd_i64(&ln, mrc);
    w25_ln_str(&ln, " frc=");
    w25fsd_i64(&ln, frc);
    w25_ln_str(&ln, " drc=");
    w25fsd_i64(&ln, drc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ero);
    w25_ln_flush(&ln);
    if (!v_ero)
        fail(&ln, "ero");

    /* cls -- teardown: umount the ro mount, close the watched
     * fds, unlink fsd.rn, rmdir both dirs. u= counts the
     * rc==0 teardown ops against the doors that actually ran
     * (want= recomputes off the recorded flags -- a refused
     * ro mount drops the umount/open/rmdir trio honestly). */
    u_ok = 0;
    {
        int want = 4; /* ffd + dfd closes, unlink, rmdir .d */
        if (ro_mkd)
            want++; /* rmdir .ro */
        if (ro_mounted)
            want++; /* umount2 */
        if (rofd >= 0)
            want++; /* rofd close */
        /* rofd must close BEFORE the umount -- an open fd
         * into the mounted fs pins it busy. */
        if (rofd >= 0 && w25_close(rofd) == 0)
            u_ok++;
        if (ro_mounted &&
            w25fsd_umount2("/w25fsd.ro", 0) == 0) {
            u_ok++;
            ro_mounted = 0;
        }
        if (ffd >= 0 && w25_close(ffd) == 0)
            u_ok++;
        if (dfd >= 0 && w25_close(dfd) == 0)
            u_ok++;
        r = w25fsd_unlink("/w25fsd.d/fsd.rn");
        n_dr++;
        if (r == 0)
            u_ok++;
        r = w25fsd_rmdir("/w25fsd.d");
        n_dr++;
        if (r == 0)
            u_ok++;
        r = w25fsd_rmdir("/w25fsd.ro");
        n_dr++;
        if (r == 0)
            u_ok++;
        v_cls = (u_ok == want && !ro_mounted);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: fs= fsync calls, fd= fdatasync
     * calls, dr= dirent/dir ops (mkdir + O_DIRECTORY opens +
     * O_CREAT-in-dir + getdents64 + unlink + rmdir), rn=
     * renames. The ro door's one fsync + one fdatasync + one
     * dirfd open land in the ledger only when its mount
     * allowed -- the expecteds recompute off the recorded
     * rofd flag. */
    {
        unsigned long ro_ran = (rofd >= 0) ? 1UL : 0UL;
        w25_ln_str(&ln, "veridian-ldd guest: w25fsd cnt fs=");
        w25_ln_u32(&ln, n_fs);
        w25_ln_str(&ln, " fd=");
        w25_ln_u32(&ln, n_fd);
        w25_ln_str(&ln, " dr=");
        w25_ln_u32(&ln, n_dr);
        w25_ln_str(&ln, " rn=");
        w25_ln_u32(&ln, n_rn);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln,
                   (unsigned long)(n_fs == 5 + ro_ran &&
                                   n_fd == 1 + ro_ran &&
                                   n_dr == 22 + ro_ran &&
                                   n_rn == 1));
        w25_ln_flush(&ln);
    }

    ok = v_ini && v_mkd && v_dfd && v_crt && v_fsy && v_rnm &&
         v_fda && v_unl && v_fil && v_ebf && v_eiv && v_ero &&
         v_cls;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, returned fds, dirent-readback hits --
     * never a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25fsd all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " mkd=");
    w25_ln_u32(&ln, (unsigned long)v_mkd);
    w25_ln_str(&ln, " dfd=");
    w25_ln_u32(&ln, (unsigned long)v_dfd);
    w25_ln_str(&ln, " crt=");
    w25_ln_u32(&ln, (unsigned long)v_crt);
    w25_ln_str(&ln, " fsy=");
    w25_ln_u32(&ln, (unsigned long)v_fsy);
    w25_ln_str(&ln, " rnm=");
    w25_ln_u32(&ln, (unsigned long)v_rnm);
    w25_ln_str(&ln, " fda=");
    w25_ln_u32(&ln, (unsigned long)v_fda);
    w25_ln_str(&ln, " unl=");
    w25_ln_u32(&ln, (unsigned long)v_unl);
    w25_ln_str(&ln, " fil=");
    w25_ln_u32(&ln, (unsigned long)v_fil);
    w25_ln_str(&ln, " ebf=");
    w25_ln_u32(&ln, (unsigned long)v_ebf);
    w25_ln_str(&ln, " eiv=");
    w25_ln_u32(&ln, (unsigned long)v_eiv);
    w25_ln_str(&ln, " ero=");
    w25_ln_u32(&ln, (unsigned long)v_ero);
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
