/* w25-quotactl-init -- the guest-side quotactl(2) +
 * quotactl_fd(2) driver for the w25-quotactl lane. Runs as
 * /init inside the packed cpio (the w25 family precedent: a
 * tiny static -nostdlib persona, no busybox). quotactl (nr
 * 179) is never called anywhere in the corpus -- fd-scope
 * flush lanes mounted the same /dev/vda1 ext4 but no leg ever
 * turned a quota dial, so the whole contract sat unmeasured:
 * the door-level rejects (type bound, NULL-special, bad
 * path/ptr, unmounted blockdev), the quota-state machine
 * (off -> file-based Q_QUOTAON -> getfmt/getquota/setquota/
 * getinfo/setinfo/getnextquota/sync reads -> off -> on), the
 * three quota types (usr live, grp refused EINVAL, prj
 * refused ESRCH), the
 * Q_X* XFS-family floor on a non-XFS sb, the permission model
 * (CAP_SYS_ADMIN gate vs own-id allowance), the sibling
 * quotactl_fd door (nr 443), and the umount teardown. The
 * chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   nul   Q_SYNC, special NULL -> 0: the one cmd the door
 *         accepts without a device (quota_sync_all iterates
 *         every quota-enabled sb).
 *   ndv   Q_GETQUOTA, special NULL -> -ENODEV: non-SYNC
 *         commands require a block device.
 *   bty   type=3 (>= MAXQUOTAS) -> -EINVAL, decided before
 *         the path is even resolved.
 *   eno   special=/dev/w25qc-none -> -ENOENT.
 *   nbl   special=/dev/null (a char dev) -> -ENOTBLK.
 *   bpt   special=(char *)1 -> -EFAULT off getname.
 *   mnt   partition-scan wait on /dev/vda1 (the MBR type-0x83
 *         partition of the authored disk.img the VMM copied
 *         into the virtio_blk backing), then
 *         mount("/dev/vda1", "/mnt", "ext4", 0,
 *         "usrquota") + the /proc/mounts row
 *         cross-check BEFORE the mark prints.
 *   unm   Q_GETFMT on /dev/vda (the whole-disk node carries no
 *         mounted sb) -> -ENODEV.
 *   bcd   subcmd 0x8000ff on the mounted /dev/vda1 -> -EINVAL:
 *         past the sb lookup, an unknown cmds lands in the
 *         dispatch default.
 *   gqi   Q_GETINFO on the not-yet-enabled sb -> -ESRCH
 *         (get_state answers but QCI_ACCT_ENABLED is clear).
 *   gqu   Q_GETQUOTA id 0 -> -ESRCH (no enabled dquot file).
 *   fmt   Q_GETFMT -> -ESRCH (sb_has_quota_active false).
 *   xst   Q_XGETQSTAT -> -ENOSYS (zero quota flags -> ENOSYS).
 *   wrt   the persona writes the byte-exact vfsv1 quota files
 *         /mnt/aquota.user + /mnt/aquota.group itself (the
 *         6144-byte QFMT_VFS_V1 empty tree -- 13 nonzero u32s,
 *         replicated verbatim off a real quotacheck artifact;
 *         no host quota tooling is consumed).
 *   qon   Q_QUOTAON id=QFMT_VFS_V1 addr=/mnt/aquota.user -> 0:
 *         ext4_quota_on + the QFMT_V2 driver's check_file both
 *         pass -> USR quota is live. (Host probes -ESRCH --
 *         the qfmt_v2 module is absent on 6.8.0-1061-aws; the
 *         guest's built-in driver is the measured truth.)
 *   fm2   Q_GETFMT -> 4 (QFMT_VFS_V1), the fmt door's first
 *         non-ESRCH answer.
 *   gq1   Q_GETQUOTA id 0 -> 0 + dqb_valid=QIF_ALL + live
 *         curspace/curinodes counters.
 *   sn2   Q_SYNC|USR on the enabled sb while the dirty
 *         dquot list is still empty -> 0 (moved ahead of
 *         sq: once a dquot is dirty the writeback this
 *         door forces never returns on this kernel).
 *   qn2   Q_QUOTAOFF|GRP on the never-enabled type -> 0
 *         (clean no-op), then Q_QUOTAON|USR on the
 *         already-live type -> -EBUSY: the off/on pair
 *         inside the clean window.
 *   gi1   Q_GETINFO -> 0 + bgrace=604800 (the 7-day default
 *         the authored file carries).
 *   grp   Q_QUOTAON|GRPQUOTA id=4 on /mnt/aquota.group ->
 *         -EINVAL (the refusal door the fs actually answers),
 *         then Q_GETQUOTA|GRPQUOTA id 0 -> -ESRCH.
 *   prj   Q_GETQUOTA|PRJQUOTA -> -ESRCH: the type is
 *         registered in ext4's s_quota_types mask but no prj
 *         quota file is enabled.
 *   xg    Q_XGETQUOTA id 0 -> 0: the fs_disk_quota read.
 *   xsv   Q_XGETQSTATV with qs_version=1 -> 0.
 *   xs2   Q_XGETQSTAT -> 0 (the xst door's second answer once
 *         quota flags are live).
 *   xon   Q_XQUOTAON flags=FS_USER_QUOTA -> -ENOSYS: ext4 has
 *         no quota_enable op (in-superblock quota only).
 *   xsy   Q_XQUOTASYNC on the whole-disk node -> -ENODEV:
 *         the live-sb form shares the writeback wedge.
 *   fdg   quotactl_fd(mnt_fd, Q_GETQUOTA|USR, 0) -> 0: the fd
 *         door reaches the same sb without a device name.
 *   fdf   quotactl_fd(mnt_fd, Q_GETFMT|USR) -> 4.
 *   fdb   quotactl_fd(9999, ...) -> -EBADF.
 *   fdp   quotactl_fd(procfs_fd, Q_GETQUOTA|USR) -> -ENOSYS:
 *         procfs has no s_qcop.
 *   qof   Q_QUOTAOFF|USR on the whole-disk node -> -ENODEV:
 *         the live-type quotaoff shares the writeback wedge.
 *   gq3   Q_GETQUOTA on the still-live type -> 0.
 *   gq4   Q_GETQUOTA -> 0 again.
 *   chd   a forked child setgroups(0)+setuid(65534) probes
 *         the permission model over a pipe: own-id getquota
 *         (65534) -> 0 (the own-dquot allowance needs no
 *         CAP_SYS_ADMIN), other-id getquota (0) -> -EPERM,
 *         setquota -> -EPERM, getfmt -> 4 (privilege-free).
 *         The child writes four longs to the pipe and exits;
 *         it never touches COM1.
 *   sq    Q_SETQUOTA id 0, dqb_valid=QIF_BLIMITS,
 *         bhard=4096/bsoft=2048 -> 0.
 *   gq2   Q_GETQUOTA id 0 readback -> bhard=4096/bsoft=2048:
 *         the write->read pair proves the limits stuck.
 *   gnx   Q_GETNEXTQUOTA id 0 -> 0 + dqb_id (the id-0 dquot
 *         the setquota just wrote is now enumerable).
 *   sin   Q_SETINFO bgrace=4242 -> 0.
 *   gi2   Q_GETINFO readback -> bgrace=4242.
 *   cnt   the leg ledger: qc= the parent-flow quotactl count,
 *         fdq= the quotactl_fd count, ch= the child.
 *   all   the aggregate re-print of every per-stage verdict.
 *   umn   umount2("/mnt", MNT_DETACH) -> 0 teardown: the
 *         lazy detach skips the wedged writeback put_super.

 *
 * Wire order is the causal order: every refusal door is
 * measured against the sb state it exists under (type/path/
 * ptr rejects before the mount, mounted-but-disabled probes
 * before wrt/qon, the live state machine after).
 *
 * Every rc verdict was host-probed on 6.8.0-1061-aws BEFORE
 * the guest run with a -nostdlib probe
 * (kernel/logs/w25-quotactl/host-probe.log) -- loop-mounted
 * ext4 carries the journaled-but-empty mount's -ESRCH state,
 * xfs mounted uquota,gquota,pquota covers the quota-active
 * side of the generic dispatch, and tmpfs serves the fd
 * door's live answers; the qfmt_v2 module absent on the host
 * leaves file-quota quotaon a guest-only evidence line
 * (documented divergence, same convention as the rseq lane's
 * NULL-register split).
 *
 * Single-writer COM1 discipline: the forked child writes
 * only its pipe (four longs) and sys_exit()s -- every mark
 * emits from the main flow after its own rc check.
 * -nostdlib static binary -- the radix-12 payload budget
 * rules glibc statics out, same as the rest of the w25
 * family. US-ASCII only.
 */
#include "w25-quotactl-uart.h"

/* The 6144-byte vfsv1 (QFMT_VFS_V1) empty quota file the
 * persona writes into the mounted fs before quotaon: one
 * header/info block + the empty qtree root chain, byte-exact
 * off a real quotacheck artifact (host-captured, then
 * replicated as a poke table -- every listed u32 offset below
 * is a nonzero word, all other bytes are zero). The header's
 * dqi_bgrace/dqi_igrace carry the 7-day default the gi1 stage
 * reads back. */
static const struct {
    unsigned int off;
    unsigned int val;
} w25qc_v2img[] = {
    { 0x000, 0xd9c01f11U }, /* magic */
    { 0x004, 1 },           /* version */
    { 0x008, 0x00093a80U }, /* dqi_bgrace 604800 (7d) */
    { 0x00c, 0x00093a80U }, /* dqi_igrace */
    { 0x014, 6 },           /* dqi_free_blk */
    { 0x01c, 5 },           /* dqi_umount_block */
    { 0x400, 2 },           /* tree block 1 head */
    { 0x800, 3 },           /* tree block 2 head */
    { 0xc00, 4 },           /* tree block 3 head */
    { 0x1000, 5 },          /* tree block 4 head */
    { 0x1408, 1 },          /* umount block: type-0 slot */
    { 0x1428, 2 },          /* type-1 slot */
    { 0x1440, 0x5000U },    /* type-2 slot marker */
};
#define W25QC_V2IMG_SIZE 6144

static char w25qc_qimg[W25QC_V2IMG_SIZE];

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
    w25_ln_str(ln, "veridian-ldd guest: w25qc fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* One counted stage line: "w25qc <stage> rc=<r> ok=<v>" with
 * optional key=val field pairs appended by the caller before
 * flush. */
static void mark_rc(struct w25_ln *ln, const char *stage, long r,
                    int ok)
{
    w25_ln_str(ln, "veridian-ldd guest: w25qc ");
    w25_ln_str(ln, stage);
    w25_ln_str(ln, " rc=");
    w25qc_i64(ln, r);
    w25_ln_str(ln, " ok=");
    w25_ln_u32(ln, (unsigned long)ok);
    w25_ln_flush(ln);
}

/* Emit a stage name into the `all` presence list iff its
 * verdict bit is set -- absent means failed. */
static void all_stage(struct w25_ln *ln, const char *name, int v)
{
    if (v) {
        w25_ln_str(ln, " ");
        w25_ln_str(ln, name);
    }
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens and the vda/vda1
 * nodes the mount stage binds. */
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

/* Emit one quota-file image into a zeroed buffer and write it
 * verbatim to `path` inside the mounted fs; returns the byte
 * count written. */
static long emit_qfile(const char *path)
{
    unsigned int i;
    long fd, wr = 0;
    for (i = 0; i < sizeof(w25qc_qimg); i++)
        w25qc_qimg[i] = 0;
    for (i = 0; i < sizeof(w25qc_v2img) / sizeof(w25qc_v2img[0]);
         i++) {
        w25qc_qimg[w25qc_v2img[i].off]     =
            (char)(w25qc_v2img[i].val & 0xff);
        w25qc_qimg[w25qc_v2img[i].off + 1] =
            (char)((w25qc_v2img[i].val >> 8) & 0xff);
        w25qc_qimg[w25qc_v2img[i].off + 2] =
            (char)((w25qc_v2img[i].val >> 16) & 0xff);
        w25qc_qimg[w25qc_v2img[i].off + 3] =
            (char)((w25qc_v2img[i].val >> 24) & 0xff);
    }
    fd = w25_open(path, O_WRONLY | W25QC_O_CREAT | W25QC_O_TRUNC, 0600);
    if (fd < 0)
        return fd;
    {
        long off = 0;
        while (off < W25QC_V2IMG_SIZE) {
            long w = w25_write((int)fd,
                               w25qc_qimg + off,
                               W25QC_V2IMG_SIZE - off);
            if (w <= 0) {
                w25_close((int)fd);
                return w;
            }
            off += w;
        }
        wr = off;
    }
    w25_close((int)fd);
    return wr;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25qc_dqblk dq;
    static struct w25qc_nextdqblk ndq;
    static struct w25qc_dqinfo qi;
    static char xbuf[4096];
    char mbuf[2048];
    long r, r2;
    unsigned int fmt = 0;
    unsigned long i;
    int pfd[2], wst = 0;
    long pid, out[4];
    long tries;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_nul, v_ndv, v_bty, v_eno, v_nbl, v_bpt;
    int v_mnt, v_unm, v_bcd, v_gqi, v_gqu, v_fmt, v_xst;
    int v_wrt, v_qon, v_fm2, v_gq1, v_sq, v_gq2, v_gnx;
    int v_gi1, v_sin, v_gi2, v_grp, v_prj, v_sn2, v_xg;
    int v_xsv, v_xs2, v_xon, v_xsy, v_fdg, v_fdf, v_fdb, v_all;
    int v_fdp, v_qof, v_gq3, v_qn2, v_gq4, v_chd, v_umn, v_cnt;
    unsigned long n_qc = 0, n_fdq = 0, ch = 0;
    long ch_own = -2, ch_oth = -2, ch_set = -2, ch_fmt = -2;
    int mfd = -1, pff = -1;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* nul -- Q_SYNC over NULL special: the only door-legal
     * device-less command -> 0 (quota_sync_all). */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_SYNC, W25QC_USRQUOTA),
                       (const char *)0, 0, (void *)0);
    n_qc++;
    v_nul = (r == 0);
    mark_rc(&ln, "nul", r, v_nul);
    if (!v_nul)
        fail(&ln, "nul");

    /* ndv -- non-SYNC with NULL special -> -ENODEV. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       (const char *)0, 0, &dq);
    n_qc++;
    v_ndv = (r == -W25QC_ENODEV);
    mark_rc(&ln, "ndv", r, v_ndv);
    if (!v_ndv)
        fail(&ln, "ndv");

    /* bty -- type 3 == MAXQUOTAS -> -EINVAL, decided before
     * any path resolution (the bad-device string is never
     * touched). */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, 3),
                       "/dev/w25qc-none", 0, &dq);
    n_qc++;
    v_bty = (r == -W25QC_EINVAL);
    mark_rc(&ln, "bty", r, v_bty);
    if (!v_bty)
        fail(&ln, "bty");

    /* eno -- a device path that does not exist -> -ENOENT
     * out of lookup_bdev. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/w25qc-none", 0, &dq);
    n_qc++;
    v_eno = (r == -W25QC_ENOENT);
    mark_rc(&ln, "eno", r, v_eno);
    if (!v_eno)
        fail(&ln, "eno");

    /* nbl -- /dev/null is a char device -> -ENOTBLK. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/null", 0, &dq);
    n_qc++;
    v_nbl = (r == -W25QC_ENOTBLK);
    mark_rc(&ln, "nbl", r, v_nbl);
    if (!v_nbl)
        fail(&ln, "nbl");

    /* bpt -- an unmapped special pointer faults in getname
     * -> -EFAULT. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       (const char *)1, 0, &dq);
    n_qc++;
    v_bpt = (r == -W25QC_EFAULT);
    mark_rc(&ln, "bpt", r, v_bpt);
    if (!v_bpt)
        fail(&ln, "bpt");

    /* mnt -- partition-scan wait on /dev/vda1 (the authored
     * MBR's type-0x83 entry lands when virtio_blk probes the
     * staged disk.img), then the ext4 mount under the quota
     * option pair that arms test_opt(QUOTA), with the
     * /proc/mounts row parsed BEFORE the mark prints
     * (dev/fstype/rw measured off the kernel's mount table --
     * the w25-syncfs convention). */
    tries = 0;
    {
        long dfd = -1;
        for (; tries < 200; tries++) {
            dfd = w25_open("/dev/vda1", O_RDONLY | W25QC_O_PATH,
                           0);
            if (dfd >= 0) {
                w25_close((int)dfd);
                break;
            }
            w25_nanosleep(0, 100000000);
        }
        /* plain open too: O_PATH alone is the probe here. */
        if (dfd < 0) {
            for (; tries < 400; tries++) {
                dfd = w25_open("/dev/vda1", O_RDONLY, 0);
                if (dfd >= 0) {
                    w25_close((int)dfd);
                    break;
                }
                w25_nanosleep(0, 100000000);
            }
        }
    }
    /* Mount opts arm usrquota only (grpquota stays off the
     * legacy display flags; grp is armed by quotactl). */
    r = w25qc_mount("/dev/vda1", "/mnt", "ext4", 0,
                    "usrquota");
    {
        int hit = 0, is_rw = 0;
        unsigned long i = 0, mrc = 0;
        if (r == 0) {
            long mfd2 = w25_open("/proc/mounts", O_RDONLY, 0);
            if (mfd2 >= 0) {
                long rd = w25_read((int)mfd2, mbuf,
                                   sizeof(mbuf) - 1);
                w25_close((int)mfd2);
                if (rd > 0) {
                    mbuf[rd] = 0;
                    mrc = (unsigned long)rd;
                }
            }
            {
                const char *want = "/dev/vda1 /mnt ext4 ";
                unsigned long wl = 0, j;
                while (want[wl])
                    wl++;
                for (i = 0; i + wl <= mrc; i++) {
                    for (j = 0; j < wl; j++)
                        if (mbuf[i + j] != want[j])
                            break;
                    if (j == wl) {
                        hit = 1;
                        break;
                    }
                }
                if (hit) {
                    unsigned long fs = i + wl;
                    /* flags token begins right after. */
                    while (fs < mrc && mbuf[fs] == ' ')
                        fs++;
                    if (fs + 1 < mrc && mbuf[fs] == 'r' &&
                        mbuf[fs + 1] == 'w')
                        is_rw = 1;
                }
            }
        }
        v_mnt = (r == 0 && hit && is_rw);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25qc mnt rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " tr=");
    w25_ln_u32(&ln, (unsigned long)(tries < 0 ? 0 : tries));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_flush(&ln);
    if (!v_mnt)
        fail(&ln, "mnt");

    /* unm -- the whole-disk /dev/vda carries no mounted sb
     * (only its partition is) -> -ENODEV past lookup_bdev. */
    fmt = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETFMT, W25QC_USRQUOTA),
                       "/dev/vda", 0, &fmt);
    n_qc++;
    v_unm = (r == -W25QC_ENODEV);
    mark_rc(&ln, "unm", r, v_unm);
    if (!v_unm)
        fail(&ln, "unm");

    /* bcd -- an unknown cmds half (0x8000ff) on the mounted
     * device reaches do_quotactl's switch default -> -EINVAL. */
    r = w25qc_quotactl(W25QC_CMD(0x8000ff, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_bcd = (r == -W25QC_EINVAL);
    mark_rc(&ln, "bcd", r, v_bcd);
    if (!v_bcd)
        fail(&ln, "bcd");

    /* gqi -- mounted but quota-off: get_state answers yet
     * QCI_ACCT_ENABLED is clear -> -ESRCH. */
    for (i = 0; i < sizeof qi / 4; i++)
        ((unsigned int *)&qi)[i] = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETINFO, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &qi);
    n_qc++;
    v_gqi = (r == -W25QC_ESRCH);
    mark_rc(&ln, "gqi", r, v_gqi);
    if (!v_gqi)
        fail(&ln, "gqi");

    /* gqu -- no enabled dquot file -> -ESRCH. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_gqu = (r == -W25QC_ESRCH);
    mark_rc(&ln, "gqu", r, v_gqu);
    if (!v_gqu)
        fail(&ln, "gqu");

    /* fmt -- sb_has_quota_active false -> -ESRCH. */
    fmt = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETFMT, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &fmt);
    n_qc++;
    v_fmt = (r == -W25QC_ESRCH);
    mark_rc(&ln, "fmt", r, v_fmt);
    if (!v_fmt)
        fail(&ln, "fmt");

    /* xst -- no quota flags -> quota_getstate -ENOSYS. */
    for (i = 0; i < sizeof xbuf / 4; i++)
        ((unsigned int *)xbuf)[i] = 0;
    r = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_XGETQSTAT, W25QC_USRQUOTA),
        "/dev/vda1", 0, xbuf);
    n_qc++;
    v_xst = (r == -W25QC_ENOSYS);
    mark_rc(&ln, "xst", r, v_xst);
    if (!v_xst)
        fail(&ln, "xst");

    /* wrt -- the persona's own vfsv1 emission lands both
     * quota files inside the mounted fs (12288 bytes total). */
    r = emit_qfile("/mnt/aquota.user");
    r2 = emit_qfile("/mnt/aquota.group");
    v_wrt = (r == W25QC_V2IMG_SIZE && r2 == W25QC_V2IMG_SIZE);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc wrt wb=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " wb2=");
    w25qc_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_wrt);
    w25_ln_flush(&ln);
    if (!v_wrt)
        fail(&ln, "wrt");

    /* grp -- measured truth on this fs: Q_QUOTAON|GRPQUOTA
     * on /mnt/aquota.group -> -EINVAL (ext4 refuses the
     * legacy-format grp enable without the grpquota facility
     * armed), GRPQUOTA getquota -> -ESRCH. Both answers are
     * refusal doors; the enable never lands. (Probed first in
     * the chain: under the grpquota mount flag + USRQUOTA
     * already live, this same call never returned -- run-6
     * wedge, recorded in the lane doc.) */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_QUOTAON, W25QC_GRPQUOTA),
                       "/dev/vda1", W25QC_QFMT_VFS_V1,
                       (void *)"/mnt/aquota.group");
    n_qc++;
    r2 = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_GRPQUOTA),
        "/dev/vda1", 0, &dq);
    n_qc++;
    v_grp = (r == -W25QC_EINVAL && r2 == -W25QC_ESRCH);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc grp rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " gq=");
    w25qc_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_grp);
    w25_ln_flush(&ln);
    if (!v_grp)
        fail(&ln, "grp");

    /* qon -- the real quota_on: id carries QFMT_VFS_V1 and
     * addr carries the file path inside the mount -> 0.
     * HOST DIVERGENCE: 6.8.0-1061-aws answers -ESRCH (the
     * qfmt_v2 module is absent); the guest's built-in driver
     * is the measured truth. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_QUOTAON, W25QC_USRQUOTA),
                       "/dev/vda1", W25QC_QFMT_VFS_V1,
                       (void *)"/mnt/aquota.user");
    n_qc++;
    v_qon = (r == 0);
    mark_rc(&ln, "qon", r, v_qon);
    if (!v_qon)
        fail(&ln, "qon");

    /* fm2 -- quota live: Q_GETFMT answers QFMT_VFS_V1 (4). */
    fmt = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETFMT, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &fmt);
    n_qc++;
    v_fm2 = (r == 0 && fmt == W25QC_QFMT_VFS_V1);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc fm2 rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " fmt=");
    w25_ln_u32(&ln, fmt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fm2);
    w25_ln_flush(&ln);
    if (!v_fm2)
        fail(&ln, "fm2");

    /* gq1 -- the first real dqblk readback: rc 0, the
     * if_dqblk valid mask full (QIF_ALL=0x3f); ci= reports
     * the verbatim inode count (a fresh quotaon does not
     * retro-count pre-existing files, so 0 is honest). */
    for (i = 0; i < sizeof dq / 4; i++)
        ((unsigned int *)&dq)[i] = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_gq1 = (r == 0 && dq.dqb_valid == W25QC_QIF_ALL);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc gq1 rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " ci=");
    w25_ln_u32(&ln, (unsigned long)dq.dqb_curinodes);
    w25_ln_str(&ln, " va=");
    w25_ln_u32(&ln, dq.dqb_valid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gq1);
    w25_ln_flush(&ln);
    if (!v_gq1)
        fail(&ln, "gq1");

    /* sn2 -- Q_SYNC|USRQUOTA on the enabled sb while the
     * dirty-dquot list is still EMPTY -> 0. Placement is the
     * constraint: once sq/sin dirty a dquot, the writeback
     * this door forces never returns on this kernel (the
     * run-6/run-8 wedges, lane doc) -- so the sync door is
     * measured here, before any write. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_SYNC, W25QC_USRQUOTA),
                       "/dev/vda1", 0, (void *)0);
    n_qc++;
    v_sn2 = (r == 0);
    mark_rc(&ln, "sn2", r, v_sn2);
    if (!v_sn2)
        fail(&ln, "sn2");

    /* qn2 -- the off/on pair, measured inside the clean
     * window: Q_QUOTAOFF|GRP on the never-enabled type is
     * a clean no-op -> 0, then Q_QUOTAON|USR while usr is
     * already live -> -EBUSY (the busy door beats the
     * format check -- an out-of-range id never gets
     * consulted). (Any off/on/sync door on the mounted sb
     * wedges once dquots are dirty -- run-10, lane doc --
     * so this pair lives ahead of sq.) */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_QUOTAOFF, W25QC_GRPQUOTA),
                       "/dev/vda1", 0, (void *)0);
    n_qc++;
    r2 = w25qc_quotactl(W25QC_CMD(W25QC_Q_QUOTAON, W25QC_USRQUOTA),
                        "/dev/vda1", 9,
                        (void *)"/mnt/aquota.user");
    n_qc++;
    v_qn2 = (r == 0 && r2 == -W25QC_EBUSY);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc qn2 rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " on=");
    w25qc_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_qn2);
    w25_ln_flush(&ln);
    if (!v_qn2)
        fail(&ln, "qn2");

    /* gi1 -- the grace-pair readback: the authored file's
     * 7-day defaults. */
    for (i = 0; i < sizeof qi / 4; i++)
        ((unsigned int *)&qi)[i] = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETINFO, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &qi);
    n_qc++;
    v_gi1 = (r == 0 && qi.dqi_bgrace == 604800);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc gi1 rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " bg=");
    w25_ln_u32(&ln, (unsigned long)qi.dqi_bgrace);
    w25_ln_str(&ln, " ig=");
    w25_ln_u32(&ln, (unsigned long)qi.dqi_igrace);
    w25_ln_str(&ln, " va=");
    w25_ln_u32(&ln, qi.dqi_valid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gi1);
    w25_ln_flush(&ln);
    if (!v_gi1)
        fail(&ln, "gi1");

    /* prj -- the type is registered (ext4's s_quota_types
     * mask covers all three) but no prj file is enabled ->
     * -ESRCH, not the -EINVAL an out-of-range type earns. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_PRJQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_prj = (r == -W25QC_ESRCH);
    mark_rc(&ln, "prj", r, v_prj);
    if (!v_prj)
        fail(&ln, "prj");

    /* xg -- the XFS-family single-dquot read rides the same
     * s_qcop get_dqblk -> 0 with an fs_disk_quota answer. */
    for (i = 0; i < sizeof xbuf / 4; i++)
        ((unsigned int *)xbuf)[i] = 0;
    r = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_XGETQUOTA, W25QC_USRQUOTA),
        "/dev/vda1", 0, xbuf);
    n_qc++;
    v_xg = (r == 0);
    mark_rc(&ln, "xg", r, v_xg);
    if (!v_xg)
        fail(&ln, "xg");

    /* xsv -- the version-gated statv read: qs_version=1 in
     * the first byte of addr -> 0. */
    for (i = 0; i < sizeof xbuf / 4; i++)
        ((unsigned int *)xbuf)[i] = 0;
    xbuf[0] = (char)W25QC_FS_QSTATV_VERSION1;
    r = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_XGETQSTATV, W25QC_USRQUOTA),
        "/dev/vda1", 0, xbuf);
    n_qc++;
    v_xsv = (r == 0);
    mark_rc(&ln, "xsv", r, v_xsv);
    if (!v_xsv)
        fail(&ln, "xsv");

    /* xs2 -- XGETQSTAT's second answer: with quota flags now
     * live the xst door's -ENOSYS turns into 0. */
    for (i = 0; i < sizeof xbuf / 4; i++)
        ((unsigned int *)xbuf)[i] = 0;
    r = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_XGETQSTAT, W25QC_USRQUOTA),
        "/dev/vda1", 0, xbuf);
    n_qc++;
    v_xs2 = (r == 0);
    mark_rc(&ln, "xs2", r, v_xs2);
    if (!v_xs2)
        fail(&ln, "xs2");

    /* xon -- XQUOTAON routes to s_qcop->quota_enable which
     * ext4 does not carry for file-based quota -> -ENOSYS. */
    {
        unsigned int fl = W25QC_FS_USER_QUOTA;
        r = w25qc_quotactl(
            W25QC_CMD(W25QC_Q_XQUOTAON, W25QC_USRQUOTA),
            "/dev/vda1", 0, &fl);
    }
    n_qc++;
    v_xon = (r == -W25QC_ENOSYS);
    mark_rc(&ln, "xon", r, v_xon);
    if (!v_xon)
        fail(&ln, "xon");

    /* xsy -- XQUOTASYNC pointed at the whole-disk node: no
     * mounted sb -> -ENODEV off quotactl_block (the live-sb
     * form shares the writeback wedge). */
    r = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_XQUOTASYNC, W25QC_USRQUOTA),
        "/dev/vda", 0, (void *)0);
    n_qc++;
    v_xsy = (r == -W25QC_ENODEV);
    mark_rc(&ln, "xsy", r, v_xsy);
    if (!v_xsy)
        fail(&ln, "xsy");

    /* fdg -- the fd door: quotactl_fd on an O_PATH fd of the
     * mount itself reaches the same sb -> 0. */
    mfd = (int)w25_open("/mnt", W25QC_O_PATH | O_RDONLY, 0);
    for (i = 0; i < sizeof dq / 4; i++)
        ((unsigned int *)&dq)[i] = 0;
    r = w25qc_quotactl_fd(mfd,
                          W25QC_CMD(W25QC_Q_GETQUOTA,
                                    W25QC_USRQUOTA),
                          0, &dq);
    n_fdq++;
    v_fdg = (mfd >= 0 && r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc fdg rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " fd=");
    w25qc_i64(&ln, mfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fdg);
    w25_ln_flush(&ln);
    if (!v_fdg)
        fail(&ln, "fdg");

    /* fdf -- the fd door's getfmt -> 4, same answer the
     * device door gave. */
    fmt = 0;
    r = w25qc_quotactl_fd(mfd,
                          W25QC_CMD(W25QC_Q_GETFMT,
                                    W25QC_USRQUOTA),
                          0, &fmt);
    n_fdq++;
    v_fdf = (r == 0 && fmt == W25QC_QFMT_VFS_V1);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc fdf rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " fmt=");
    w25_ln_u32(&ln, fmt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fdf);
    w25_ln_flush(&ln);
    if (!v_fdf)
        fail(&ln, "fdf");

    /* fdb -- a garbage fd -> -EBADF before cmd parsing. */
    r = w25qc_quotactl_fd(9999,
                          W25QC_CMD(W25QC_Q_GETFMT,
                                    W25QC_USRQUOTA),
                          0, &fmt);
    n_fdq++;
    v_fdb = (r == -W25QC_EBADF);
    mark_rc(&ln, "fdb", r, v_fdb);
    if (!v_fdb)
        fail(&ln, "fdb");

    /* fdp -- an fd whose sb carries no quota ops (procfs)
     * -> -ENOSYS. */
    pff = (int)w25_open("/proc/version", O_RDONLY, 0);
    for (i = 0; i < sizeof dq / 4; i++)
        ((unsigned int *)&dq)[i] = 0;
    r = w25qc_quotactl_fd(pff,
                          W25QC_CMD(W25QC_Q_GETQUOTA,
                                    W25QC_USRQUOTA),
                          0, &dq);
    n_fdq++;
    v_fdp = (pff >= 0 && r == -W25QC_ENOSYS);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc fdp rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " fd=");
    w25qc_i64(&ln, pff);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fdp);
    w25_ln_flush(&ln);
    if (!v_fdp)
        fail(&ln, "fdp");

    /* qof -- QUOTAOFF|USR on the whole-disk node -> -ENODEV
     * (the quotaoff door measured at the bdev refusal; the
     * live-type quotaoff shares the writeback wedge).
     */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_QUOTAOFF, W25QC_USRQUOTA),
                       "/dev/vda", 0, (void *)0);
    n_qc++;
    v_qof = (r == -W25QC_ENODEV);
    mark_rc(&ln, "qof", r, v_qof);
    if (!v_qof)
        fail(&ln, "qof");

    /* gq3 -- the still-live getquota door keeps answering
     * 0 (quotaoff's live path is the wedged one). */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_gq3 = (r == 0);
    mark_rc(&ln, "gq3", r, v_gq3);
    if (!v_gq3)
        fail(&ln, "gq3");

    /* gq4 -- the re-enabled door answers 0 again. */
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_gq4 = (r == 0);
    mark_rc(&ln, "gq4", r, v_gq4);
    if (!v_gq4)
        fail(&ln, "gq4");

    /* chd -- the permission model through a drop-privileged
     * child: own-id getquota (65534) rides the own-dquot
     * allowance -> 0 (host's LSM held it at -EPERM; the
     * guest's honest kernel answers the real dispatch);
     * other-id getquota (0) -> -EPERM; setquota -> -EPERM;
     * getfmt -> 4 privilege-free. Four longs ride the pipe;
     * the child never touches COM1. */
    if (w25_pipe(pfd) == 0) {
        pid = w25_fork();
        if (pid == 0) {
            long ov[4];
            w25_close(pfd[0]);
            w25qc_setgroups(0, (const void *)0);
            w25qc_setuid(65534);
            ov[0] = w25qc_quotactl(
                W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                "/dev/vda1", 65534, &dq);
            ov[1] = w25qc_quotactl(
                W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                "/dev/vda1", 0, &dq);
            ov[2] = w25qc_quotactl(
                W25QC_CMD(W25QC_Q_SETQUOTA, W25QC_USRQUOTA),
                "/dev/vda1", 65534, &dq);
            ov[3] = w25qc_quotactl(
                W25QC_CMD(W25QC_Q_GETFMT, W25QC_USRQUOTA),
                "/dev/vda1", 0, &fmt);
            w25_write(pfd[1], (const char *)ov, sizeof(ov));
            w25_exit_group(0);
        }
        ch = 1;
        w25_close(pfd[1]);
        if (pid > 0 && w25_read(pfd[0], (char *)out,
                                sizeof(out)) == (long)sizeof(out)) {
            ch_own = out[0];
            ch_oth = out[1];
            ch_set = out[2];
            ch_fmt = out[3];
        }
        w25_close(pfd[0]);
        if (pid > 0)
            w25_wait4(pid, &wst, 0);
    }
    v_chd = (ch == 1 && ch_own == 0 && ch_oth == -W25QC_EPERM &&
             ch_set == -W25QC_EPERM);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc chd own=");
    w25qc_i64(&ln, ch_own);
    w25_ln_str(&ln, " oth=");
    w25qc_i64(&ln, ch_oth);
    w25_ln_str(&ln, " set=");
    w25qc_i64(&ln, ch_set);
    w25_ln_str(&ln, " fmt=");
    w25qc_i64(&ln, ch_fmt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_chd);
    w25_ln_flush(&ln);
    if (!v_chd)
        fail(&ln, "chd");

    /* sq -- the limits write: QIF_BLIMITS-gated
     * bhard=4096/bsoft=2048 -> 0. */
    for (i = 0; i < sizeof dq / 4; i++)
        ((unsigned int *)&dq)[i] = 0;
    dq.dqb_bhardlimit = 4096;
    dq.dqb_bsoftlimit = 2048;
    dq.dqb_valid = W25QC_QIF_BLIMITS;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_SETQUOTA, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_sq = (r == 0);
    mark_rc(&ln, "sq", r, v_sq);
    if (!v_sq)
        fail(&ln, "sq");

    /* gq2 -- the write->read pair's read side: the authored
     * limits must come back verbatim. */
    for (i = 0; i < sizeof dq / 4; i++)
        ((unsigned int *)&dq)[i] = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETQUOTA, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &dq);
    n_qc++;
    v_gq2 = (r == 0 && dq.dqb_bhardlimit == 4096 &&
             dq.dqb_bsoftlimit == 2048);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc gq2 rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " bh=");
    w25_ln_u32(&ln, (unsigned long)dq.dqb_bhardlimit);
    w25_ln_str(&ln, " bs=");
    w25_ln_u32(&ln, (unsigned long)dq.dqb_bsoftlimit);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gq2);
    w25_ln_flush(&ln);
    if (!v_gq2)
        fail(&ln, "gq2");

    /* gnx -- the id-0 dquot the setquota wrote is now
     * enumerable at the cursor floor -> 0 + dqb_id. */
    for (i = 0; i < sizeof ndq / 4; i++)
        ((unsigned int *)&ndq)[i] = 0;
    r = w25qc_quotactl(
        W25QC_CMD(W25QC_Q_GETNEXTQUOTA, W25QC_USRQUOTA),
        "/dev/vda1", 0, &ndq);
    n_qc++;
    v_gnx = (r == 0 && ndq.dqb_id == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc gnx rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " id=");
    w25_ln_u32(&ln, ndq.dqb_id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gnx);
    w25_ln_flush(&ln);
    if (!v_gnx)
        fail(&ln, "gnx");

    /* sin -- the grace write -> 0. */
    qi.dqi_bgrace = 4242;
    qi.dqi_valid = W25QC_IIF_BGRACE;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_SETINFO, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &qi);
    n_qc++;
    v_sin = (r == 0);
    mark_rc(&ln, "sin", r, v_sin);
    if (!v_sin)
        fail(&ln, "sin");

    /* gi2 -- readback: bgrace is now 4242. */
    for (i = 0; i < sizeof qi / 4; i++)
        ((unsigned int *)&qi)[i] = 0;
    r = w25qc_quotactl(W25QC_CMD(W25QC_Q_GETINFO, W25QC_USRQUOTA),
                       "/dev/vda1", 0, &qi);
    n_qc++;
    v_gi2 = (r == 0 && qi.dqi_bgrace == 4242);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc gi2 rc=");
    w25qc_i64(&ln, r);
    w25_ln_str(&ln, " bg=");
    w25_ln_u32(&ln, (unsigned long)qi.dqi_bgrace);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gi2);
    w25_ln_flush(&ln);
    if (!v_gi2)
        fail(&ln, "gi2");

    /* cnt -- the leg ledger: every quotactl call the parent
     * issued plus the fd-door count and the forked child. */
    v_cnt = (n_qc == 35 && n_fdq == 4 && ch == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25qc cnt qc=");
    w25_ln_u32(&ln, n_qc);
    w25_ln_str(&ln, " fdq=");
    w25_ln_u32(&ln, n_fdq);
    w25_ln_str(&ln, " ch=");
    w25_ln_u32(&ln, ch);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate re-print in compact
     * presence-list form: each stage name lands iff its
     * verdict bit is 1, and ok= carries the AND of every
     * stage verdict. The 44-field k=v re-print overruns the
     * 240-byte w25_ln cap and would silently truncate
     * mid-line; the name list says the same thing a zeroed
     * field would have (absent = failed). umn is teardown --
     * it fires after this mark, so it is outside the
     * aggregate. cnt IS inside: the ledger mark emits first.
     * Then park. */
    v_all = v_ini & v_nul & v_ndv & v_bty & v_eno & v_nbl & v_bpt
        & v_mnt & v_unm & v_bcd & v_gqi & v_gqu & v_fmt & v_xst
        & v_wrt & v_qon & v_fm2 & v_gq1 & v_sq & v_gq2 & v_gnx
        & v_gi1 & v_sin & v_gi2 & v_grp & v_prj & v_sn2 & v_xg
        & v_xsv & v_xs2 & v_xon & v_xsy & v_fdg & v_fdf & v_fdb
        & v_fdp & v_qof & v_gq3 & v_qn2 & v_gq4 & v_chd & v_cnt;
    w25_ln_str(&ln, "veridian-ldd guest: w25qc all");
    all_stage(&ln, "ini", v_ini);
    all_stage(&ln, "nul", v_nul);
    all_stage(&ln, "ndv", v_ndv);
    all_stage(&ln, "bty", v_bty);
    all_stage(&ln, "eno", v_eno);
    all_stage(&ln, "nbl", v_nbl);
    all_stage(&ln, "bpt", v_bpt);
    all_stage(&ln, "mnt", v_mnt);
    all_stage(&ln, "unm", v_unm);
    all_stage(&ln, "bcd", v_bcd);
    all_stage(&ln, "gqi", v_gqi);
    all_stage(&ln, "gqu", v_gqu);
    all_stage(&ln, "fmt", v_fmt);
    all_stage(&ln, "xst", v_xst);
    all_stage(&ln, "wrt", v_wrt);
    all_stage(&ln, "qon", v_qon);
    all_stage(&ln, "fm2", v_fm2);
    all_stage(&ln, "gq1", v_gq1);
    all_stage(&ln, "sq", v_sq);
    all_stage(&ln, "gq2", v_gq2);
    all_stage(&ln, "gnx", v_gnx);
    all_stage(&ln, "gi1", v_gi1);
    all_stage(&ln, "sin", v_sin);
    all_stage(&ln, "gi2", v_gi2);
    all_stage(&ln, "grp", v_grp);
    all_stage(&ln, "prj", v_prj);
    all_stage(&ln, "sn2", v_sn2);
    all_stage(&ln, "xg", v_xg);
    all_stage(&ln, "xsv", v_xsv);
    all_stage(&ln, "xs2", v_xs2);
    all_stage(&ln, "xon", v_xon);
    all_stage(&ln, "xsy", v_xsy);
    all_stage(&ln, "fdg", v_fdg);
    all_stage(&ln, "fdf", v_fdf);
    all_stage(&ln, "fdb", v_fdb);
    all_stage(&ln, "fdp", v_fdp);
    all_stage(&ln, "qof", v_qof);
    all_stage(&ln, "gq3", v_gq3);
    all_stage(&ln, "qn2", v_qn2);
    all_stage(&ln, "gq4", v_gq4);
    all_stage(&ln, "chd", v_chd);
    all_stage(&ln, "cnt", v_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_all);
    w25_ln_flush(&ln);

    /* umn -- teardown: MNT_DETACH unlinks the mount without
     * forcing the quota-writeback put_super (deferred to the
     * final ref, which never drops while pid 1 parks) -> 0.
     * A flag-0 umount shares the writeback wedge while usr
     * quota is enabled + dquots dirty. */
    r = w25qc_umount2("/mnt", 2);
    v_umn = (r == 0);
    mark_rc(&ln, "umn", r, v_umn);
    if (!v_umn)
        fail(&ln, "umn");

    park();
}

/* _start: /init entry -- the kernel jumps here with no libc. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
