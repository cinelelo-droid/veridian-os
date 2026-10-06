/* w25-mount-api-init -- the guest-side driver for the
 * w25-mount-api lane: the FIRST new-mount-API
 * (fsopen/fsconfig/fsmount/move_mount/open_tree, the
 * mount-context door introduced in linux 5.2) exercised
 * end-to-end in the guest. Runs as /init inside the packed
 * cpio -- a tiny -nostdlib static persona (the
 * w25-proc/w25-mount-fs precedent: the radix-12 payload
 * budget rules glibc statics out).
 *
 * Every landed mount in the tree used classic mount(2); the
 * new-API chain has never carried a mark anywhere. The leg:
 *
 *   fsopen("tmpfs", FSOPEN_CLOEXEC) -> fsfd
 *   fsopen("w25ma-nosuch", 0) -> -ENODEV/-ENOENT honest
 *   fsconfig(fsfd, FSCONFIG_SET_STRING, "size", "4m") -> 0
 *   fsconfig(fsfd, FSCONFIG_CMD_CREATE) -> 0 (superblock)
 *   fsconfig CMD_CREATE again -> -EBUSY; SET_STRING after
 *     create -> -EBUSY (the wrong-stage sequence errors,
 *     verbatim)
 *   fsmount(fsfd, FSMOUNT_CLOEXEC, 0) -> mfd (detached mount)
 *   move_mount(mfd, "", AT_FDCWD, "/w25ma-tgt",
 *              MOVE_MOUNT_F_EMPTY_PATH) -> 0 (attached)
 *   the mount is REAL: open/write/stat/read at the target
 *     and statfs shows TMPFS_MAGIC + f_blocks=1024 (the
 *     size=4m config landed: 4 MiB / 4 KiB pages)
 *   open_tree(AT_FDCWD, "/", OPEN_TREE_CLOEXEC|CLONE) ->
 *     treefd (detached clone of the rootfs tree); move_mount
 *     onto /w25ma-cln -> bind-mount equivalent via the new
 *     API (stat /w25ma-cln/init proves the cloned tree
 *     carries the real rootfs, incl. the persona's own
 *     image). If "/" refuses in a userns-scoped world the
 *     persona falls back to cloning /w25ma-src -- which the
 *     dir stage seeded with tag.txt, so the witness stat
 *     through the clone still has a real inode to land on --
 *     and records both rc's verbatim.
 *   teardown: close fsfd/mfd/treefd FIRST (a minted
 *     mount/context fd pins its mount -- umount2 on a still-
 *     held tree answers -EBUSY verbatim, host-verified),
 *     then umount2 both attach points; the post-umount stat
 *     of probe.txt MUST go -ENOENT (the negative leg a fake
 *     attach could not produce).
 *
 * Emit discipline is the w25 family discipline: COM1-raw
 * ONLY, whole-line emits, printk muted + tty echo off before
 * the first counted mark, hush marks under the uncounted
 * `w25mb` prefix. Every stage mark carries its verbatim
 * rc's -- the leg-side census parses the same wire the
 * reader sees. A stage that never ran leaves its census
 * field at 0. The `w25ma bnd` door is the honest refusal:
 * -ENOSYS/-EPERM/-ENODEV at the mint points parks the
 * persona after one bound mark -- the leg then asserts
 * bnd==0 as proof the doors are real.
 */
#include "w25-mount-api-uart.h"

/* -ENODEV/-ENOENT is a legitimate answer for a bogus fs name
 * but NOT for tmpfs -- the staged kernel carries
 * CONFIG_TMPFS=y, so -ENODEV/-ENOENT on the mint would mean
 * the registration never happened (a defect to bound on,
 * not fabricate around). -ENOSYS/-EPERM mean the door itself
 * is absent/scoped out. */
static int w25ma_is_bound(long rc)
{
    return rc == -W25MA_ENOSYS || rc == -W25MA_EPERM ||
           rc == -W25MA_ENODEV;
}

static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the honest bound and park forever -- the census sees
 * one `w25ma bnd rc=<errno>` line and zeros on every later
 * stage. */
static void bnd_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25ma bnd rc=");
    ma_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25mb` prefix so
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
        w25_ln_str(ln, "veridian-ldd guest: w25mb printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25mb echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25mb echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25mb mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25ma_statfs sfs;
    static struct w25ma_stat st;
    static char rdbuf[8];
    struct w25_timespec t0;
    long fsfd = -1, mfd = -1, trf = -1;
    long d1, d2, d3, fsb_rc, rc, cre2, set2, trc, fb_rc;
    long wfd, wr, ffs, src_rc, rfd, n, cln_rc, st_rc, ino;
    long u1, u2, neg, c1, c2, c3;
    long mounts_done = 0, umounts_done = 0, files_done = 0;
    int ok_ini, ok_dir, ok_fso, ok_fsb, ok_cfg, ok_cre,
        ok_seq, ok_fsm, ok_mov, ok_rw, ok_otr, ok_cln,
        ok_um2, ok_cnt, all_ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ---------------------------------------------------
     * pid/ppid identity + a CLOCK_MONOTONIC read rc. */
    {
        long crc = w25ma_clock_mono(&t0);
        ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25ma ini pid=");
        w25_ln_u32(&ln, (unsigned long)w25_getpid());
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)w25_getppid());
        w25_ln_str(&ln, " clk=");
        ma_ln_long(&ln, crc);
        w25_ln_flush(&ln);
        if (!ok_ini)
            park();
    }

    /* --- dir ----------------------------------------------------
     * The three mount targets: /w25ma-tgt (the tmpfs attach
     * point), /w25ma-cln (the detached-clone attach point),
     * /w25ma-src (the open_tree fallback source -- seeded
     * with tag.txt so a cloned /w25ma-src still carries a
     * stat-able witness inode). */
    d1 = w25ma_mkdir("/w25ma-tgt", 0755);
    d2 = w25ma_mkdir("/w25ma-cln", 0755);
    d3 = w25ma_mkdir("/w25ma-src", 0755);
    wfd = w25_open("/w25ma-src/tag.txt",
                   O_WRONLY | W25MA_O_CREAT | W25MA_O_EXCL,
                   0644);
    wr = -1;
    if (wfd >= 0) {
        wr = w25_write((int)wfd, "TG", 2);
        w25_close((int)wfd);
    }
    ok_dir = d1 == 0 && d2 == 0 && d3 == 0 && wr == 2;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma dir t=");
    ma_ln_long(&ln, d1);
    w25_ln_str(&ln, " c=");
    ma_ln_long(&ln, d2);
    w25_ln_str(&ln, " s=");
    ma_ln_long(&ln, d3);
    w25_ln_str(&ln, " tg=");
    ma_ln_long(&ln, wr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_dir);
    w25_ln_flush(&ln);
    if (!ok_dir)
        park();

    /* --- fso ----------------------------------------------------
     * fsopen("tmpfs", FSOPEN_CLOEXEC) mints the fs_context fd. */
    fsfd = w25ma_fsopen("tmpfs", W25MA_FSOPEN_CLOEXEC);
    if (w25ma_is_bound(fsfd))
        bnd_and_park(&ln, fsfd);
    ok_fso = fsfd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma fso fd=");
    ma_ln_long(&ln, fsfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_fso);
    w25_ln_flush(&ln);
    if (!ok_fso)
        park();

    /* --- fsb ----------------------------------------------------
     * fsopen on a name the staged kernel never registered --
     * the honest -ENODEV bound (a filesystem lookup that
     * resolves nothing). A positive fd would be a fabricated
     * name; it prints verbatim either way. */
    fsb_rc = w25ma_fsopen("w25ma-nosuch", 0);
    if (fsb_rc >= 0)
        w25_close((int)fsb_rc);
    ok_fsb = fsb_rc == -W25MA_ENODEV || fsb_rc == -W25MA_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma fsb rc=");
    ma_ln_long(&ln, fsb_rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_fsb);
    w25_ln_flush(&ln);
    if (!ok_fsb)
        park();

    /* --- cfg ----------------------------------------------------
     * fsconfig SET_STRING size=4m -- the parameter lands on
     * the still-open context (no superblock yet). */
    rc = w25ma_fsconfig(fsfd, W25MA_FSCONFIG_SET_STRING,
                        "size", "4m", 0);
    if (rc == -W25MA_ENOSYS || rc == -W25MA_EPERM)
        bnd_and_park(&ln, rc);
    ok_cfg = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma cfg rc=");
    ma_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cfg);
    w25_ln_flush(&ln);
    if (!ok_cfg)
        park();

    /* --- cre ----------------------------------------------------
     * FSCONFIG_CMD_CREATE -- the tmpfs superblock is created
     * inside the context. */
    rc = w25ma_fsconfig(fsfd, W25MA_FSCONFIG_CMD_CREATE,
                        (const char *)0, (const void *)0, 0);
    if (rc == -W25MA_ENOSYS || rc == -W25MA_EPERM)
        bnd_and_park(&ln, rc);
    ok_cre = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma cre rc=");
    ma_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cre);
    w25_ln_flush(&ln);
    if (!ok_cre)
        park();

    /* --- seq ----------------------------------------------------
     * The wrong-stage errors verbatim: CMD_CREATE on an
     * already-created context and SET_STRING after creation
     * both refuse -EBUSY (the kernel's own sequence bound).
     * Neither disturbs the created context -- fsmount still
     * works. */
    cre2 = w25ma_fsconfig(fsfd, W25MA_FSCONFIG_CMD_CREATE,
                          (const char *)0, (const void *)0, 0);
    set2 = w25ma_fsconfig(fsfd, W25MA_FSCONFIG_SET_STRING,
                          "size", "8m", 0);
    ok_seq = (cre2 == -W25MA_EBUSY || cre2 == -W25MA_EINVAL) &&
             (set2 == -W25MA_EBUSY || set2 == -W25MA_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25ma seq c2=");
    ma_ln_long(&ln, cre2);
    w25_ln_str(&ln, " s2=");
    ma_ln_long(&ln, set2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_seq);
    w25_ln_flush(&ln);
    if (!ok_seq)
        park();

    /* --- fsm ----------------------------------------------------
     * fsmount mints the detached-mount fd over the created
     * superblock. */
    mfd = w25ma_fsmount(fsfd, W25MA_FSMOUNT_CLOEXEC, 0);
    if (mfd == -W25MA_ENOSYS || mfd == -W25MA_EPERM)
        bnd_and_park(&ln, mfd);
    ok_fsm = mfd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma fsm fd=");
    ma_ln_long(&ln, mfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_fsm);
    w25_ln_flush(&ln);
    if (!ok_fsm)
        park();

    /* --- mov ----------------------------------------------------
     * move_mount attaches the detached mount at /w25ma-tgt
     * (F_EMPTY_PATH reads the detached mount's own root). */
    rc = w25ma_move_mount(mfd, "", W25MA_AT_FDCWD,
                          "/w25ma-tgt",
                          W25MA_MOVE_MOUNT_F_EMPTY_PATH);
    if (rc == -W25MA_ENOSYS || rc == -W25MA_EPERM)
        bnd_and_park(&ln, rc);
    ok_mov = rc == 0;
    if (ok_mov)
        mounts_done += 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma mov rc=");
    ma_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_mov);
    w25_ln_flush(&ln);
    if (!ok_mov)
        park();

    /* --- rw -----------------------------------------------------
     * The mount is REAL: a file written on the target reads
     * back byte-exact, stat sees it, and statfs on the
     * attach point shows TMPFS_MAGIC with f_blocks=1024 --
     * the size=4m fsconfig landed (4 MiB in 4 KiB blocks is a
     * number only a configured tmpfs can report). */
    wfd = w25_open("/w25ma-tgt/probe.txt",
                   O_WRONLY | W25MA_O_CREAT | W25MA_O_EXCL,
                   0644);
    wr = -1;
    if (wfd >= 0) {
        wr = w25_write((int)wfd, "MA", 2);
        w25_close((int)wfd);
    }
    files_done += (wr == 2);
    ffs = w25ma_statfs("/w25ma-tgt", &sfs);
    src_rc = w25ma_stat("/w25ma-tgt/probe.txt", &st);
    rfd = w25_open("/w25ma-tgt/probe.txt", O_RDONLY, 0);
    n = -1;
    rdbuf[0] = rdbuf[1] = 0;
    if (rfd >= 0) {
        n = w25_read((int)rfd, rdbuf, 4);
        w25_close((int)rfd);
    }
    ok_rw = wfd >= 0 && wr == 2 && ffs == 0 &&
            (unsigned long long)sfs.f_type == W25MA_TMPFS_MAGIC &&
            sfs.f_blocks == 1024 && sfs.f_bsize == 4096 &&
            src_rc == 0 && st.st_size == 2 &&
            n == 2 && rdbuf[0] == 'M' && rdbuf[1] == 'A';
    w25_ln_str(&ln, "veridian-ldd guest: w25ma rw wr=");
    ma_ln_long(&ln, wr);
    w25_ln_str(&ln, " typ=");
    w25_ln_hex8(&ln, (unsigned long)sfs.f_type);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, (unsigned long)sfs.f_blocks);
    w25_ln_str(&ln, " sz=");
    ma_ln_long(&ln, src_rc == 0 ? (long)st.st_size : -1);
    w25_ln_str(&ln, " n=");
    ma_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rw);
    w25_ln_flush(&ln);
    if (!ok_rw)
        park();

    /* --- otr ----------------------------------------------------
     * open_tree(AT_FDCWD, "/", CLOEXEC|CLONE) mints a detached
     * clone of the rootfs mount (CLONE, not AT_RECURSIVE --
     * the submounts stay out, the plain rootfs tree rides).
     * The guest runs as pid-1 full-caps root in its own
     * mountns, so "/" clones cleanly; a scoped-down world
     * that refuses (locked children under the source, a
     * userns bound) falls back to cloning the seeded
     * /w25ma-src dir (its tag.txt rides the clone as the
     * witness inode) and records both rc's verbatim. */
    trf = w25ma_open_tree(W25MA_AT_FDCWD, "/",
                          W25MA_OPEN_TREE_CLOEXEC |
                          W25MA_OPEN_TREE_CLONE);
    trc = trf;
    fb_rc = -1;
    if (trf < 0) {
        fb_rc = w25ma_open_tree(W25MA_AT_FDCWD, "/w25ma-src",
                                W25MA_OPEN_TREE_CLOEXEC |
                                W25MA_OPEN_TREE_CLONE);
        trf = fb_rc;
        if (trf < 0 &&
            (trc == -W25MA_ENOSYS || trc == -W25MA_EPERM ||
             fb_rc == -W25MA_ENOSYS || fb_rc == -W25MA_EPERM))
            bnd_and_park(&ln, trc);
    }
    ok_otr = trf >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma otr rc=");
    ma_ln_long(&ln, trc);
    w25_ln_str(&ln, " fb=");
    ma_ln_long(&ln, fb_rc);
    w25_ln_str(&ln, " fd=");
    ma_ln_long(&ln, trf);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_otr);
    w25_ln_flush(&ln);
    if (!ok_otr)
        park();

    /* --- cln ----------------------------------------------------
     * move_mount attaches the detached clone at /w25ma-cln --
     * the bind-mount equivalent via the new API. The proof is
     * a stat through the clone: the persona's own /init when
     * "/" cloned, else /w25ma-src's tag.txt under the
     * fallback clone -- the witness inode verbatim either
     * way. */
    cln_rc = w25ma_move_mount(trf, "", W25MA_AT_FDCWD,
                              "/w25ma-cln",
                              W25MA_MOVE_MOUNT_F_EMPTY_PATH);
    if (cln_rc == -W25MA_ENOSYS || cln_rc == -W25MA_EPERM)
        bnd_and_park(&ln, cln_rc);
    st_rc = -1;
    ino = 0;
    if (cln_rc == 0) {
        mounts_done += 1;
        st_rc = w25ma_stat(fb_rc < 0 ? "/w25ma-cln/init"
                                   : "/w25ma-cln/tag.txt",
                           &st);
        if (st_rc == 0)
            ino = (long)st.st_ino;
    }
    ok_cln = cln_rc == 0 && st_rc == 0 && st.st_size > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma cln rc=");
    ma_ln_long(&ln, cln_rc);
    w25_ln_str(&ln, " st=");
    ma_ln_long(&ln, st_rc);
    w25_ln_str(&ln, " ino=");
    ma_ln_long(&ln, ino);
    w25_ln_str(&ln, " sz=");
    ma_ln_long(&ln, st_rc == 0 ? (long)st.st_size : -1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cln);
    w25_ln_flush(&ln);
    if (!ok_cln)
        park();

    /* --- um2 ----------------------------------------------------
     * Teardown: close the three minted fds FIRST -- a still-
     * open fs_context/fsmount/open_tree fd pins its mount and
     * umount2 answers -EBUSY (host-verified) -- then umount2
     * the clone attach and the tmpfs attach, then the
     * negative leg: probe.txt MUST now stat -ENOENT (the
     * name resolves on the cpio rootfs where no such file
     * ever existed). */
    c1 = fsfd >= 0 ? w25_close((int)fsfd) : 0;
    c2 = mfd >= 0 ? w25_close((int)mfd) : 0;
    c3 = trf >= 0 ? w25_close((int)trf) : 0;
    u1 = w25ma_umount2("/w25ma-cln", 0);
    u2 = w25ma_umount2("/w25ma-tgt", 0);
    umounts_done += (u1 == 0) + (u2 == 0);
    neg = w25ma_stat("/w25ma-tgt/probe.txt", &st);
    ok_um2 = u1 == 0 && u2 == 0 && neg == -W25MA_ENOENT &&
             c1 == 0 && c2 == 0 && c3 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma um2 u1=");
    ma_ln_long(&ln, u1);
    w25_ln_str(&ln, " u2=");
    ma_ln_long(&ln, u2);
    w25_ln_str(&ln, " neg=");
    ma_ln_long(&ln, neg);
    w25_ln_str(&ln, " cl=");
    ma_ln_long(&ln, c1 + c2 + c3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_um2);
    w25_ln_flush(&ln);

    /* --- cnt ----------------------------------------------------
     * The persona's own ledger: mounts attached through the
     * new API (the tmpfs at /w25ma-tgt + the detached clone
     * at /w25ma-cln), umounts, files created on the mounted
     * tmpfs -- the fields the leg's census ledgers bind. */
    ok_cnt = mounts_done == 2 && umounts_done == 2 &&
             files_done == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma cnt mounts=");
    w25_ln_u32(&ln, (unsigned long)mounts_done);
    w25_ln_str(&ln, " umounts=");
    w25_ln_u32(&ln, (unsigned long)umounts_done);
    w25_ln_str(&ln, " files=");
    w25_ln_u32(&ln, (unsigned long)files_done);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_flush(&ln);

    /* --- all ----------------------------------------------------
     * Every per-stage verdict, aggregated. */
    all_ok = ok_ini && ok_dir && ok_fso && ok_fsb && ok_cfg &&
             ok_cre && ok_seq && ok_fsm && ok_mov && ok_rw &&
             ok_otr && ok_cln && ok_um2 && ok_cnt;
    w25_ln_str(&ln, "veridian-ldd guest: w25ma all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " dir=");
    w25_ln_u32(&ln, (unsigned long)ok_dir);
    w25_ln_str(&ln, " fso=");
    w25_ln_u32(&ln, (unsigned long)ok_fso);
    w25_ln_str(&ln, " fsb=");
    w25_ln_u32(&ln, (unsigned long)ok_fsb);
    w25_ln_str(&ln, " cfg=");
    w25_ln_u32(&ln, (unsigned long)ok_cfg);
    w25_ln_str(&ln, " cre=");
    w25_ln_u32(&ln, (unsigned long)ok_cre);
    w25_ln_str(&ln, " seq=");
    w25_ln_u32(&ln, (unsigned long)ok_seq);
    w25_ln_str(&ln, " fsm=");
    w25_ln_u32(&ln, (unsigned long)ok_fsm);
    w25_ln_str(&ln, " mov=");
    w25_ln_u32(&ln, (unsigned long)ok_mov);
    w25_ln_str(&ln, " rw=");
    w25_ln_u32(&ln, (unsigned long)ok_rw);
    w25_ln_str(&ln, " otr=");
    w25_ln_u32(&ln, (unsigned long)ok_otr);
    w25_ln_str(&ln, " cln=");
    w25_ln_u32(&ln, (unsigned long)ok_cln);
    w25_ln_str(&ln, " um2=");
    w25_ln_u32(&ln, (unsigned long)ok_um2);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)all_ok);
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
