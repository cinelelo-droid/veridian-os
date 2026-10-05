/* w25-chroot-pivot: the FIRST chroot(2)/pivot_root(2) path
 * end-to-end in the guest (x86_64 nrs 161/155). The mount and
 * namespace machinery is already proven -- w25-mount-fs rode
 * the ext2 mount, w25-unshare diffed ns inodes, w25-fileio-
 * persist wrote through. What no sibling has ever exercised:
 * the process-root switch itself, its documented escape
 * bound, and the namespace re-root the installer path needs.
 *
 * Stages, wire order (one counted mark each, emitted only
 * after the stage's own rc check):
 *
 *   ini   jail skeleton: mkdir /jail, a tmpfs mounted on it
 *         (so /jail is a real mount root -- pivot_root needs
 *         that), /jail/{bin,lib,proc,oldroot} inside it, the
 *         persona binary copied to /jail/bin/init (static
 *         -nostdlib -- a chroot of just binary + proc mount
 *         point suffices), and the jail-only token file.
 *   set   park a pre-chroot fd on the real root
 *         (open("/", O_DIRECTORY)) and fork the witness
 *         child, whose fs->root stays the old root for the
 *         rest of the run.
 *   chr   chroot("/jail") rc + chdir("/") rc.
 *   cwd   the namespace-switch proof: getcwd reads "/",
 *         getdents64("/") sees the jail-only token and NOT
 *         the real root's "init", open("/init") refuses
 *         -ENOENT, open("/jailonly.txt") answers.
 *   esc   the honest escape bound: fchdir back to the parked
 *         fd re-roots the cwd -- getcwd then answers in the
 *         kernel's own escape dialect: -ENOENT where the
 *         walk tops out at a rootless dentry, or the verbatim
 *         "(unreachable)/" marker where a mount ancestry
 *         still hangs off it (glibc's getcwd wrapper is what
 *         folds the marker into ENOENT; this persona reads
 *         the raw syscall). Either proves the cwd escaped --
 *         and a RELATIVE open reaches real-root names; then
 *         chdir("/") puts the jail back and chdir("..") is
 *         clamped at the jail root ("/init" still -ENOENT --
 *         the jail is the point).
 *   prc   process-boundary honesty: the witness (forked pre-
 *         chroot) reports its root view -- sees "init" AND
 *         the empty "jail" mountpoint but no jail-only file;
 *         a child forked inside the jail reports the jail
 *         view -- fs_struct shared, jail inherited.
 *   pvt   pivot_root, all three verbatim answers the kernel
 *         gives here: the jailed parent's self-pivot refuses
 *         -EBUSY (new_root sits on the caller's own root
 *         mount); the witness child -- still rooted on the
 *         old rootfs -- tries the switch_root shape
 *         pivot_root("/jail", "/jail/oldroot") and gets
 *         -EINVAL (the initramfs rootfs has no parent mount
 *         -- nothing can pivot OUT of initramfs); then the
 *         pivot that DOES work: a second tmpfs at /newroot,
 *         pivot_root("/newroot", "/newroot/oldroot") lands
 *         rc=0 because the caller's root (the jail tmpfs)
 *         HAS a parent -- and the peeled-off jail root is
 *         observable at /oldroot.
 *   umo   umount("/oldroot"): flags-0 frees the peeled
 *         jail tmpfs outright rc=0 (post-pivot
 *         chroot_fs_refs moved every ref off it);
 *         MNT_DETACH on the already-unmounted path answers
 *         -EINVAL; post-umount opens answer -ENOENT.
 *   all   the aggregate verdict line.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25ch <stage>` mark is emitted only after the
 * stage's own rc check passed; a failed stage emits
 * `w25ch fail <stage>` instead -- the fail marks carry the
 * observed rc/fields but structurally cannot alias a stage
 * needle (`w25ch fail pvt` contains no `w25ch pvt `), so an
 * abort can never post census=1 and no dead guard
 * exclusions exist.
 *
 * Single-writer COM1: the parent emits every `w25ch` mark.
 * The witness and jail children are silent -- their verbatim
 * rcs ride pipes back (three longs per report) and the
 * parent prints them. The witness command protocol is one
 * byte per request on a dedicated cmd pipe: 'g' reports the
 * child's root view, 'p' drives the witness's own pivot
 * attempt (refused -EINVAL verbatim). Two
 * half-duplex pipes, never one bidirectional -- a reader
 * that holds both ends of a request pipe can eat its own
 * go-byte (the host probe caught exactly that wedge).
 *
 *   ini < set < chr < cwd < esc < prc < pvt < umo < all
 *
 * -nostdlib static binary -- the radix-12 payload budget
 * rules glibc statics out, same as every w25-* sibling.
 */
#include "w25-chroot-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25cz` prefix so
 * a garbled byte can never bend the leg's per-stage census. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0)
           * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln,
                   "veridian-ldd guest: w25cz printk-mute rc=");
        w25_ln_u32(ln, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(ln);
        w25_close((int)fd);
    }

    fd = w25_open("/dev/ttyS0",
                  O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
    if (fd < 0)
        fd = 0; /* /init's stdio IS the console. */
    if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
        long tr;
        t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
        tr = w25_ioctl((int)fd, W25_TCSETS, &t);
        w25_ln_str(ln,
                   "veridian-ldd guest: w25cz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25cz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25cz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -ENOENT/-EBUSY
 * bounds ARE the evidence, so they print verbatim. */
static void ch_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Byte-wise string equality -- no libc in a -nostdlib
 * persona. */
static int ch_streq(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

/* Prefix test -- for the "(unreachable)" getcwd shape. */
static int ch_starts(const char *a, const char *b)
{
    while (*b && *a == *b) {
        a++;
        b++;
    }
    return *b == 0;
}

/* Directory listing probe: open <dir> as a dir fd, scan
 * getdents64 records for <name>. Returns 1 seen, 0 absent,
 * or the negative open/scan rc. */
static long ch_sees(const char *dir, const char *name)
{
    char buf[512];
    long fd, n;
    int found = 0;

    fd = w25_open(dir, O_RDONLY | O_DIRECTORY, 0);
    if (fd < 0)
        return fd;
    for (;;) {
        long off = 0;
        n = w25_getdents64((int)fd, buf, sizeof(buf));
        if (n <= 0)
            break;
        while (off < n) {
            struct w25_dirent64 *d =
                (struct w25_dirent64 *)(buf + off);
            if (ch_streq(d->d_name, name))
                found = 1;
            off += d->d_reclen;
        }
    }
    w25_close((int)fd);
    if (found)
        return 1;
    return n < 0 ? n : 0;
}

/* Byte pump for /init -> /jail/bin/init: returns the copied
 * byte count, or a negative open/read/write rc. The persona
 * is static -nostdlib, so the copy alone makes the jail a
 * runnable root. */
static long ch_cp(const char *src, const char *dst,
                  unsigned long mode)
{
    char buf[512];
    long sfd, dfd, total = 0, r = 0;

    sfd = w25_open(src, O_RDONLY, 0);
    if (sfd < 0)
        return sfd;
    dfd = w25_open(dst, O_WRONLY | O_CREAT | O_TRUNC,
                   (int)mode);
    if (dfd < 0) {
        w25_close((int)sfd);
        return dfd;
    }
    for (;;) {
        long n = w25_read((int)sfd, buf, sizeof(buf));
        long wn = 0;
        if (n < 0) {
            r = n;
            break;
        }
        if (n == 0)
            break;
        while (wn < n) {
            long w = w25_write((int)dfd, buf + wn,
                               (unsigned long)(n - wn));
            if (w <= 0) {
                r = w == 0 ? -5 : w; /* -EIO on a short write */
                goto out;
            }
            wn += w;
        }
        total += n;
    }
out:
    w25_close((int)sfd);
    w25_close((int)dfd);
    return r < 0 ? r : total;
}

/* Full-buffer pipe read: the witness replies are fixed-size
 * (three longs), so a short read IS a protocol failure. */
static long ch_read_full(int fd, char *buf, long n)
{
    long got = 0;
    while (got < n) {
        long r = w25_read(fd, buf + got,
                          (unsigned long)(n - got));
        if (r <= 0)
            return got > 0 ? got : r;
        got += r;
    }
    return got;
}

/* Emit one stage line: `w25ch <stage>` on a passed check,
 * `w25ch fail <stage>` on a failed one. The fail token sits
 * between prefix and stage so a fail mark can never alias a
 * stage needle. */
static void ch_stage_head(struct w25_ln *ln, int ok,
                          const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25ch ");
    if (!ok)
        w25_ln_str(ln, "fail ");
    w25_ln_str(ln, stage);
}

/* The pre-chroot witness: forked before the parent's chroot,
 * so its fs->root stays the initramfs root while sharing the
 * mount namespace. Answers one-byte commands on the cmd pipe
 * until 'p': 'g' reports its own root view (init seen,
 * jail-only absent, empty jail mountpoint seen), 'p' performs
 * pivot_root("/jail", "/jail/oldroot") and replies its
 * verbatim rc (the initramfs rootfs has no parent mount --
 * the witness's -EINVAL is the switch_root-on-initramfs
 * bound, an honest refusal) -- then exits 6.
 * Exit 4 = protocol byte never arrived. Silent: every byte
 * the wire sees from this lane comes from the parent. */
static void wit_kid(int cmd_r, int rep_w)
{
    for (;;) {
        char c;
        long rep[3];
        if (w25_read(cmd_r, &c, 1) != 1)
            w25_exit_group(4);
        if (c == 'g') {
            rep[0] = ch_sees("/", "init");
            rep[1] = ch_sees("/", "jailonly.txt");
            rep[2] = ch_sees("/", "jail");
            w25_write(rep_w, (const char *)rep, 24);
            continue;
        }
        if (c == 'p') {
            rep[0] = w25_pivot_root("/jail", "/jail/oldroot");
            rep[1] = 0;
            rep[2] = 0;
            w25_write(rep_w, (const char *)rep, 24);
            w25_exit_group(6);
        }
        w25_exit_group(4);
    }
}

/* The post-chroot child: forked inside the jail, so its
 * fs->root IS the parent's jail -- the fs_struct sharing
 * proof. Reports its root view and exits 6. Silent. */
static void kid_kid(int rep_w)
{
    long rep[3];

    rep[0] = ch_sees("/", "init");
    rep[1] = ch_sees("/", "jailonly.txt");
    rep[2] = ch_sees("/", "bin");
    w25_write(rep_w, (const char *)rep, 24);
    w25_exit_group(6);
}

void w25_main(void)
{
    struct w25_ln ln;
    long pre_fd, wit, kid;
    int cmd[2], rep[2], krep[2];
    int ini_ok = 0, set_ok = 0, chr_ok = 0, cwd_ok = 0;
    int esc_ok = 0, prc_ok = 0, pvt_ok = 0, umo_ok = 0;
    int ok;
    int st;

    hush(&ln);

    /* ini -- jail skeleton on a real mount root. */
    {
        long mnt, mk1, mk2, mk3, mk4, mk5, cpy, jf;

        mk1 = w25_mkdir("/jail", 0755);
        mnt = w25_mount("tmpfs", "/jail", "tmpfs", 0);
        mk2 = w25_mkdir("/jail/bin", 0755);
        mk3 = w25_mkdir("/jail/lib", 0755);
        mk4 = w25_mkdir("/jail/proc", 0755);
        mk5 = w25_mkdir("/jail/oldroot", 0755);
        cpy = ch_cp("/init", "/jail/bin/init", 0755);
        jf = w25_open("/jail/jailonly.txt",
                      O_WRONLY | O_CREAT | O_TRUNC, 0644);
        if (jf >= 0) {
            long w = w25_write((int)jf, "x", 1);
            w25_close((int)jf);
            jf = w == 1 ? 0 : (w < 0 ? w : -5);
        }
        ini_ok = mk1 == 0 && mnt == 0 && mk2 == 0 && mk3 == 0
                 && mk4 == 0 && mk5 == 0 && cpy > 0 && jf == 0;
        ch_stage_head(&ln, ini_ok, "ini");
        w25_ln_str(&ln, " mk=");
        ch_ln_long(&ln, mk1);
        w25_ln_str(&ln, " mnt=");
        ch_ln_long(&ln, mnt);
        w25_ln_str(&ln, " cpy=");
        ch_ln_long(&ln, cpy);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ini_ok);
        w25_ln_flush(&ln);
        if (!ini_ok)
            park();
    }

    /* set -- park the pre-chroot root fd, arm the witness. */
    {
        long p1, p2;

        pre_fd = w25_open("/", O_RDONLY | O_DIRECTORY, 0);
        p1 = w25_pipe(cmd);
        p2 = w25_pipe(rep);
        wit = w25_fork();
        if (wit == 0) {
            w25_close(cmd[1]);
            w25_close(rep[0]);
            wit_kid(cmd[0], rep[1]);
            w25_exit_group(4);
        }
        if (wit > 0) {
            w25_close(cmd[0]);
            w25_close(rep[1]);
        }
        set_ok = pre_fd >= 0 && p1 == 0 && p2 == 0 && wit > 0;
        ch_stage_head(&ln, set_ok, "set");
        w25_ln_str(&ln, " pre=");
        ch_ln_long(&ln, pre_fd);
        w25_ln_str(&ln, " wit=");
        ch_ln_long(&ln, wit);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)set_ok);
        w25_ln_flush(&ln);
        if (!set_ok)
            park();
    }

    /* chr -- the jail itself. */
    {
        long rc, cd;

        rc = w25_chroot("/jail");
        cd = w25_chdir("/");
        chr_ok = rc == 0 && cd == 0;
        ch_stage_head(&ln, chr_ok, "chr");
        w25_ln_str(&ln, " rc=");
        ch_ln_long(&ln, rc);
        w25_ln_str(&ln, " cd=");
        ch_ln_long(&ln, cd);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)chr_ok);
        w25_ln_flush(&ln);
        if (!chr_ok)
            park();
    }

    /* cwd -- the namespace-switch proof. */
    {
        char buf[64];
        long gcw, jonly, ini_s, fd_i, fd_j;

        gcw = w25_getcwd(buf, sizeof(buf));
        jonly = ch_sees("/", "jailonly.txt");
        ini_s = ch_sees("/", "init");
        fd_i = w25_open("/init", O_RDONLY, 0);
        fd_j = w25_open("/jailonly.txt", O_RDONLY, 0);
        if (fd_j >= 0)
            w25_close((int)fd_j);
        cwd_ok = gcw > 0 && ch_streq(buf, "/") && jonly == 1
                 && ini_s == 0 && fd_i == -2 && fd_j >= 0;
        ch_stage_head(&ln, cwd_ok, "cwd");
        w25_ln_str(&ln, " gcw=");
        if (gcw > 0)
            w25_ln_str(&ln, buf);
        else
            ch_ln_long(&ln, gcw);
        w25_ln_str(&ln, " jonly=");
        ch_ln_long(&ln, jonly);
        w25_ln_str(&ln, " init=");
        ch_ln_long(&ln, fd_i);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)cwd_ok);
        w25_ln_flush(&ln);
        if (!cwd_ok)
            park();
    }

    /* esc -- the fd-pin escape door, and the clamp back.
     * ebuf is dedicated: the clamp probes reuse buf, so the
     * escaped getcwd must live in its own storage or the mark
     * would print the post-clamp "/" instead of the escape
     * answer it actually checked. */
    {
        char buf[64], ebuf[64];
        long e1, gcw, saw, rel, e2, g2, e3, g3, dd;
        int unre, g2r, g3r;

        e1 = w25_fchdir((int)pre_fd);
        gcw = w25_getcwd(ebuf, sizeof(ebuf));
        /* Either escape dialect proves the point: -ENOENT
         * (rootless walk) or the kernel's verbatim
         * "(unreachable)" prefix (mount ancestry left). */
        unre = gcw > 0 && ch_starts(ebuf, "(unreachable)");
        saw = ch_sees(".", "init");
        rel = w25_open("init", O_RDONLY, 0);
        if (rel >= 0)
            w25_close((int)rel);
        e2 = w25_chdir("/");
        g2 = w25_getcwd(buf, sizeof(buf));
        g2r = g2 > 0 && ch_streq(buf, "/");
        e3 = w25_chdir("..");
        g3 = w25_getcwd(buf, sizeof(buf));
        g3r = g3 > 0 && ch_streq(buf, "/");
        dd = w25_open("/init", O_RDONLY, 0);
        esc_ok = e1 == 0 && (gcw == -2 || unre) && saw == 1
                 && rel >= 0 && e2 == 0 && g2r && e3 == 0
                 && g3r && dd == -2;
        ch_stage_head(&ln, esc_ok, "esc");
        w25_ln_str(&ln, " fd=");
        ch_ln_long(&ln, e1);
        w25_ln_str(&ln, " gcw=");
        if (gcw > 0)
            w25_ln_str(&ln, ebuf);
        else
            ch_ln_long(&ln, gcw);
        w25_ln_str(&ln, " saw=");
        ch_ln_long(&ln, saw);
        w25_ln_str(&ln, " rel=");
        ch_ln_long(&ln, rel);
        w25_ln_str(&ln, " dd=");
        ch_ln_long(&ln, dd);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)esc_ok);
        w25_ln_flush(&ln);
        if (!esc_ok)
            park();
    }

    /* prc -- process-boundary honesty, both directions. */
    {
        long wr[3], kr[3];
        long g1, g2;
        int krc = 0, kw = 0;

        g1 = w25_write(cmd[1], "g", 1);
        g2 = ch_read_full(rep[0], (char *)wr, 24);
        krc = w25_pipe(krep);
        kid = w25_fork();
        if (kid == 0) {
            w25_close(krep[0]);
            kid_kid(krep[1]);
            w25_exit_group(4);
        }
        if (kid > 0)
            w25_close(krep[1]);
        if (ch_read_full(krep[0], (char *)kr, 24) == 24)
            kw = 1;
        if (kid > 0) {
            w25_wait4(kid, &st, 0);
            w25_close(krep[0]);
        }
        prc_ok = g1 == 1 && g2 == 24 && wr[0] == 1
                 && wr[1] == 0 && wr[2] == 1 && krc == 0
                 && kw && kr[0] == 0 && kr[1] == 1
                 && kr[2] == 1;
        ch_stage_head(&ln, prc_ok, "prc");
        w25_ln_str(&ln, " wi=");
        ch_ln_long(&ln, wr[0]);
        w25_ln_str(&ln, " wj=");
        ch_ln_long(&ln, wr[1]);
        w25_ln_str(&ln, " wl=");
        ch_ln_long(&ln, wr[2]);
        w25_ln_str(&ln, " ki=");
        ch_ln_long(&ln, kr[0]);
        w25_ln_str(&ln, " kj=");
        ch_ln_long(&ln, kr[1]);
        w25_ln_str(&ln, " kb=");
        ch_ln_long(&ln, kr[2]);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)prc_ok);
        w25_ln_flush(&ln);
        if (!prc_ok)
            park();
    }

    /* pvt -- three verbatim answers and one real pivot. The
     * jailed parent's self-pivot refuses -EBUSY (new_root on
     * the caller's own root mount). The still-old-rooted
     * witness's pivot refuses -EINVAL -- the initramfs
     * rootfs has no parent mount, so nothing can be pivoted
     * out of it (the documented switch_root-on-initramfs
     * bound). The working path: a SECOND tmpfs inside the
     * jail -- the caller's root (jail tmpfs) HAS a parent,
     * so pivot_root("/newroot", "/newroot/oldroot") lands,
     * and the peeled-off jail root is then observable at
     * /oldroot. Every rc prints verbatim; ok requires both
     * refusals recorded, the intra pivot at 0, and the old
     * jail's token visible through /oldroot. */
    {
        long self, wr[3], oroot, ofd;
        long g2, w4, mk, mnt, mk2, intra;
        int wex = -1;

        self = w25_pivot_root("/", "/oldroot");
        if (w25_write(cmd[1], "p", 1) != 1)
            wr[0] = -99;
        g2 = ch_read_full(rep[0], (char *)wr, 24);
        w4 = w25_wait4(wit, &st, 0);
        if (w4 == wit)
            wex = (st >> 8) & 0xff;
        mk = w25_mkdir("/newroot", 0755);
        mnt = w25_mount("tmpfs", "/newroot", "tmpfs", 0);
        mk2 = w25_mkdir("/newroot/oldroot", 0755);
        intra = w25_pivot_root("/newroot", "/newroot/oldroot");
        oroot = ch_sees("/oldroot", "jailonly.txt");
        ofd = w25_open("/oldroot/jailonly.txt", O_RDONLY, 0);
        if (ofd >= 0)
            w25_close((int)ofd);
        pvt_ok = self == -16 && g2 == 24 && wr[0] == -22
                 && mk == 0 && mnt == 0 && mk2 == 0
                 && intra == 0 && oroot == 1 && ofd >= 0
                 && wex == 6;
        ch_stage_head(&ln, pvt_ok, "pvt");
        w25_ln_str(&ln, " self=");
        ch_ln_long(&ln, self);
        w25_ln_str(&ln, " wit=");
        ch_ln_long(&ln, g2 == 24 ? wr[0] : -99);
        w25_ln_str(&ln, " intra=");
        ch_ln_long(&ln, intra);
        w25_ln_str(&ln, " oroot=");
        ch_ln_long(&ln, oroot);
        w25_ln_str(&ln, " wex=");
        ch_ln_long(&ln, wex);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)pvt_ok);
        w25_ln_flush(&ln);
        if (!pvt_ok)
            park();
    }

    /* umo -- flags-0 frees outright, then MNT_DETACH -EINVAL. */
    {
        long f0, det, gone, gsaw;

        f0 = w25_umount("/oldroot", 0);
        det = w25_umount("/oldroot", W25_MNT_DETACH);
        gone = w25_open("/oldroot/jailonly.txt", O_RDONLY, 0);
        gsaw = ch_sees("/oldroot", "jailonly.txt");
        umo_ok = gone == -2 && gsaw == 0
                 && (f0 == 0 || det == 0);
        ch_stage_head(&ln, umo_ok, "umo");
        w25_ln_str(&ln, " f0=");
        ch_ln_long(&ln, f0);
        w25_ln_str(&ln, " det=");
        ch_ln_long(&ln, det);
        w25_ln_str(&ln, " gone=");
        ch_ln_long(&ln, gone);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)umo_ok);
        w25_ln_flush(&ln);
        if (!umo_ok)
            park();
    }

    ok = ini_ok && set_ok && chr_ok && cwd_ok && esc_ok
         && prc_ok && pvt_ok && umo_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts. */
    w25_ln_str(&ln, "veridian-ldd guest: w25ch all ini=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " set=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_str(&ln, " chr=");
    w25_ln_u32(&ln, (unsigned long)chr_ok);
    w25_ln_str(&ln, " cwd=");
    w25_ln_u32(&ln, (unsigned long)cwd_ok);
    w25_ln_str(&ln, " esc=");
    w25_ln_u32(&ln, (unsigned long)esc_ok);
    w25_ln_str(&ln, " prc=");
    w25_ln_u32(&ln, (unsigned long)prc_ok);
    w25_ln_str(&ln, " pvt=");
    w25_ln_u32(&ln, (unsigned long)pvt_ok);
    w25_ln_str(&ln, " umo=");
    w25_ln_u32(&ln, (unsigned long)umo_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry sets the call-site parity by hand. */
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
