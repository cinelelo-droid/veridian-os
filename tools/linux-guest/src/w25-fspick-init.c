/* w25-fspick-init -- the guest-side driver for the
 * w25-fspick lane: the FIRST fspick(2) surface (x86_64 nr
 * 433, the detached-mount "pick" door of the new mount API,
 * landed in linux 5.8) exercised end-to-end in the guest.
 * Runs as /init inside the packed cpio -- a tiny -nostdlib
 * static persona (the w25-proc/w25-mount-api precedent: the
 * radix-12 payload budget rules glibc statics out).
 *
 * fspick(dirfd, path, flags) returns a detached mount-object
 * fd (anon_inode:[fscontext]) -- a "pick" of an existing
 * mount point that fsconfig(2) then reconfigures (the
 * FSCONFIG_CMD_RECONFIGURE leg is the new-API remount). The
 * honest measurement IS the taxonomy, host-verified on
 * 6.8.0-1061-aws before the guest run:
 *
 *   - THE MOUNT-ROOT RULE: fspick accepts only mount ROOTS.
 *     A subdir (-EINVAL), a regular file (-EINVAL), the
 *     parent dir (-EINVAL) all refuse; "sub/.." resolving
 *     back to the root and "." via the mount's own dirfd
 *     mint fds. The flag battery: FSPICK_CLOEXEC sets
 *     FD_CLOEXEC (vs 0 unset), FSPICK_NO_AUTOMOUNT mints
 *     (no automount point in the fixture -- the honest rc),
 *     FSPICK_SYMLINK_NOFOLLOW on a symlink answers -EINVAL
 *     (the link OBJECT is never a mount root; the follow door
 *     on a dangling link is -ENOENT), FSPICK_EMPTY_PATH
 *     unlocks "" on an fd rooted at a mount (O_PATH fd on
 *     the mount root -> fd; on a non-root subdir -> -EINVAL;
 *     AT_FDCWD+""+EMPTY -> the CALLER's CWD inode -- the
 *     persona chdirs to "/" so the leg picks the rootfs in
 *     every world).
 *   - THE VERB TABLE on a picked fd is the fs's own param
 *     spec: on tmpfs "ro"/"rw" (generic sb flags) and
 *     "size"=8m (the fs-specific verb -- statfs f_blocks
 *     flips 1024->2048) land via SET_* + CMD_RECONFIGURE;
 *     "nosuid"/"nodev"/"noexec" refuse -EINVAL at parse
 *     (tmpfs's table carries no MNT flags). CMD_CREATE on a
 *     picked context is -EBUSY (the context is a RECONFIGURE
 *     purpose), fsmount on it -EBUSY, cmd 99 -EOPNOTSUPP, an
 *     unstaged RECONFIGURE is a no-op 0. Post-ro writes go
 *     -EROFS; rw-back restores.
 *   - dirfd grammar: dirfd-relative "w25pi-mnt" -> fd,
 *     "." on the mount's own dirfd -> fd, a file fd +
 *     relative path -> -ENOTDIR, bogus dirfd + relative ->
 *     -EBADF while an absolute path ignores the dirfd
 *     entirely, absent path -> -ENOENT, "file/x" -> -ENOTDIR,
 *     NULL path -> -EFAULT.
 *   - rootfs pick + rw reconfigure: pid-1 full-caps owns its
 *     mountns so the reconfig lands (rc=0) -- the userns
 *     boundary verdict (-EPERM on foreign sb) lives in the
 *     host probe where -Urn makes the rootfs foreign.
 *   - teardown: umount2 on the mount while a pick fd is held
 *     -> -EBUSY (the pinned-mount refusal); close all minted
 *     fds -> umount2 lands 0/0; post-umount stat of probe.txt
 *     -> -ENOENT (the negative leg a fake attach could not
 *     produce).
 *
 * Wire shape (emit-after-check; a stage that never ran
 * leaves its census field at 0; `w25pi fail <stage>` keeps
 * `fail` between prefix and stage so a stage name can never
 * alias; hush under the uncounted `w25xz` prefix; single
 * COM1 writer):
 *
 *   ini  pid=1 ppid=0 clk=<rc>
 *   dir  mnt/mnt2/sub mkdirs, probe.txt seed, lnk symlink
 *   mnt  mount tmpfs /w25pi-mnt + /w25pi-mnt2
 *   pic  fspick(AT_FDCWD,"/w25pi-mnt",0)          -> fd
 *   rln  readlink /proc/self/fd/<pic>             "anon_inode:
 *        [fscontext]"
 *   vrb  picked-fd verbs: create=-16 bogus=-22 c99=-95
 *        fsm=-16 unstaged-reconf=0
 *   nos  SET_FLAG nosuid -> -22 (tmpfs table), reconf 0,
 *        mounts still rw
 *   ndv  SET_FLAG nodev  -> -22, reconf 0
 *   nxe  SET_FLAG noexec -> -22, reconf 0
 *   ro   SET_FLAG ro -> 0, reconf 0, mounts show ro,
 *        post-ro write -> -30 (-EROFS)
 *   rwb  SET_FLAG rw -> 0, reconf 0, mounts show rw,
 *        write lands again
 *   sz8  SET_STRING size=8m + reconf -> 0/0, statfs
 *        f_blocks = 2048 (8 MiB / 4 KiB)
 *   flg  flags 0x10 / 0x1000 / ~0 -> -22 x3
 *   clx  CLOEXEC pick -> fd with FD_CLOEXEC; flag0 -> bit 0
 *   nam  NO_AUTOMOUNT pick -> fd
 *   sbd  subdir pick -> -22 (not a mount root)
 *   rgf  regfile pick -> -22 (not a mount root)
 *   ddt  "mnt/sub/.." pick -> fd (resolves to the root)
 *   lkf  follow dangling lnk -> -2
 *   lkn  nofollow lnk -> -22 (a link is never a mount root)
 *   epf  O_PATH fd on mnt + "" + EMPTY_PATH -> fd
 *   epg  same fd + "" without EMPTY_PATH -> -2
 *   epn  O_PATH fd on sub + "" + EMPTY_PATH -> -22
 *   epc  AT_FDCWD + "" + EMPTY_PATH -> fd (cwd is "/" after
 *        the persona's chdir -- the rootfs mount root)
 *   dfd  dirfd grammar: pdir+"w25pi-mnt" -> fd, mdir+"." ->
 *        fd, mdir+"sub" -> -22, filefd+rel -> -20, badfd+rel
 *        -> -9, badfd+abs -> fd
 *   neo  absent path -> -2
 *   ntd  "probe.txt/x" -> -20
 *   nul  NULL path -> -14
 *   rfs  pick "/" + SET_FLAG rw + reconf -> fd/0/0
 *   ebs  umount2(mnt) while a pick fd is held -> -16
 *   um2  close all minted fds, umount2 mnt+mnt2 -> 0/0,
 *        stat probe.txt -> -2
 *   cnt  pk=<nr433 calls> cf=<nr431> fm=<nr432> mt=<mounts>
 *        um=<umount2 calls>
 *   all/all+ presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-fspick-uart.h"

void w25_main(void);

static struct w25_ln w25pi_ln;
static struct w25pi_stat w25pi_st;
static struct w25pi_statfs w25pi_sfs;
static char w25pi_mbuf[4096];     /* /proc/self/mounts scratch */
static char w25pi_fdp[40];        /* "/proc/self/fd/<n>"       */
static char w25pi_lbuf[64];       /* readlink target scratch   */
static long w25pi_pfd = -1;       /* the pic pick fd (held)    */
static unsigned long w25pi_n_pk;  /* nr-433 door calls         */
static unsigned long w25pi_n_cf;  /* nr-431 door calls         */
static unsigned long w25pi_n_fm;  /* nr-432 door calls         */
static unsigned long w25pi_n_mt;  /* nr-165 fixture mounts     */
static unsigned long w25pi_n_um;  /* nr-166 umount2 calls      */

static void w25pi_park(void)
{
    for (;;)
        w25_pause();
}

static void w25pi_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pi fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25pi_park();
}

/* Every counted mark lands only after its own verdict.
 * head opens the line; the caller appends fields; tail closes
 * with ok= and parks on a miss. */
static void w25pi_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pi ");
    w25_ln_str(l, stage);
}

static void w25pi_tail(struct w25_ln *l, const char *stage,
                       int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25pi_fail(l, stage);
}

static void w25pi_kv(struct w25_ln *l, const char *key, long v)
{
    w25_ln_str(l, key);
    pi_ln_long(l, v);
}

/* The presence-list emission: pre opens the mark, all appends
 * one " <name>" per call so the stage list can span the
 * all + all+ lines without a mega-line. */
static void w25pi_all(struct w25_ln *l, const char *name)
{
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* -ENOSYS is the only bound: the door is either implemented
 * or absent -- every other rc (even -EINVAL on flags, -EPERM
 * on a foreign reconfigure) is a measured verdict, not a
 * bound. The bnd mark prints once and parks. */
static void w25pi_bnd(struct w25_ln *l, long rc)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pi bnd rc=");
    pi_ln_long(l, rc);
    w25_ln_flush(l);
    w25pi_park();
}

/* Counted door wrappers -- the persona's own ledger. */
static long w25pi_pick(long dfd, const char *path,
                       unsigned long flags)
{
    w25pi_n_pk++;
    return w25pi_fspick(dfd, path, flags);
}

static long w25pi_cfg(long fd, unsigned long cmd,
                      const char *key, const void *value,
                      long aux)
{
    w25pi_n_cf++;
    return w25pi_fsconfig(fd, cmd, key, value, aux);
}

static long w25pi_fsm(long fd, unsigned long flags,
                      unsigned long attrs)
{
    w25pi_n_fm++;
    return w25pi_fsmount(fd, flags, attrs);
}

static long w25pi_mnt(const char *src, const char *dst,
                      const char *fs, unsigned long flags,
                      const void *data)
{
    w25pi_n_mt++;
    return w25_sc5(W25PI_SYS_mount, (unsigned long)src,
                   (unsigned long)dst, (unsigned long)fs, flags,
                   (unsigned long)data);
}

static long w25pi_umt(const char *path, long flags)
{
    w25pi_n_um++;
    return w25pi_umount2(path, flags);
}

/* /proc/self/mounts scanner: locate the line for `mp` (space-
 * bracketed so /w25pi-mnt never aliases /w25pi-mnt2) and test
 * whether its opts field carries `tok` as a whole comma token
 * ("ro" must not match "rootflags" or the ,ro, inside
 * another option). Returns 1 present / 0 absent / -1 no line. */
static long w25pi_mount_opt(const char *mp, const char *tok)
{
    long fd, n, i, j, nl = 0, tl = 0;
    long os, oe, p, k;
    char needle[40];

    while (mp[nl])
        nl++;
    while (tok[tl])
        tl++;
    /* " <mp> " -- space on both sides pins the mountpoint
     * field exactly (/w25pi-mnt never aliases /w25pi-mnt2). */
    needle[0] = ' ';
    for (i = 0; i < nl && i < 36; i++)
        needle[i + 1] = mp[i];
    needle[nl + 1] = ' ';
    nl += 2;

    fd = w25_open("/proc/self/mounts", O_RDONLY, 0);
    if (fd < 0)
        return -1;
    n = w25_read(fd, w25pi_mbuf, sizeof(w25pi_mbuf) - 1);
    w25_close(fd);
    if (n <= 0)
        return -1;
    w25pi_mbuf[n] = 0;

    for (i = 0; i + nl <= n; i++) {
        for (j = 0; j < nl; j++)
            if (w25pi_mbuf[i + j] != needle[j])
                break;
        if (j == nl)
            break;
    }
    if (i + nl > n)
        return -1;
    /* i sits on the space ahead of the mp field; the fstype
     * token follows mp's trailing space, then opts is the
     * next space-bounded field. */
    i += nl;                              /* fstype start */
    while (i < n && w25pi_mbuf[i] != ' ' &&
           w25pi_mbuf[i] != '\n')
        i++;
    os = i + 1;                           /* opts start */
    oe = os;
    while (oe < n && w25pi_mbuf[oe] != ' ' &&
           w25pi_mbuf[oe] != '\n')
        oe++;
    /* whole-token scan over opts[os .. oe) */
    for (p = os; p + tl <= oe; p++) {
        if ((p == os || w25pi_mbuf[p - 1] == ',') &&
            (p + tl == oe || w25pi_mbuf[p + tl] == ',')) {
            for (k = 0; k < tl; k++)
                if (w25pi_mbuf[p + k] != tok[k])
                    break;
            if (k == tl)
                return 1;
        }
    }
    return 0;
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute printk
 * on the consoles, drop the console tty's RX echo -- BEFORE the
 * first counted marker. Identical ordering to the sibling
 * lanes' hush; uncounted prefix so a garbled byte can never
 * bend the leg's per-stage census. */
static void w25pi_hush(struct w25_ln *l)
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
        w25_ln_str(l, "veridian-ldd guest: w25xz printk-mute rc=");
        w25_ln_u32(l, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(l);
        w25_close((int)fd);
    }

    fd = w25_open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
    if (fd < 0)
        fd = 0;
    if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
        long tr;
        t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
        tr = w25_ioctl((int)fd, W25_TCSETS, &t);
        w25_ln_str(l, "veridian-ldd guest: w25xz echo-off rc=");
        w25_ln_u32(l, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(l);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(l, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(l, (unsigned long)m_e);
    w25_ln_flush(l);
}

/* _start's C receiver: no argv branch -- this persona has no
 * exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25pi_ln;
    struct w25_timespec t0;
    long crc, rc, f, g, dfd, dfd2, ffd, ofd, ofd2;
    long u1, u2, neg, mrw, mro, wr, wfd, rl;
    long r1, r2, r3, r4, r5, r6;

    w25pi_hush(l);

    /* Pin the caller's CWD to the rootfs mount root so the
     * AT_FDCWD+""+EMPTY_PATH leg (epc) resolves the same
     * inode in every world (dry-run + guest). */
    w25pi_chdir("/");

    /* ---- ini: pid-1 identity + a clock read rc ---- */
    crc = w25pi_clock_mono(&t0);
    w25pi_head(l, "ini");
    w25pi_kv(l, " pid=", w25_getpid());
    w25pi_kv(l, " ppid=", w25_getppid());
    w25pi_kv(l, " clk=", crc);
    w25pi_tail(l, "ini", w25_getpid() == 1 && w25_getppid() == 0);

    /* ---- dir: the two mountpoint dirs on the cpio rootfs --
     * ONLY these two; every fixture inside /w25pi-mnt is made
     * after the tmpfs lands or the pick would see the
     * rootfs-ghosted path (-ENOENT, the wrong taxonomy). */
    r1 = w25pi_mkdir("/w25pi-mnt", 0755);
    r2 = w25pi_mkdir("/w25pi-mnt2", 0755);
    w25pi_head(l, "dir");
    w25pi_kv(l, " m1=", r1);
    w25pi_kv(l, " m2=", r2);
    w25pi_tail(l, "dir", r1 == 0 && r2 == 0);

    /* ---- mnt: the two tmpfs fixtures the pick legs read,
     * plus the inside-the-mount tree the grammar legs walk:
     * sub (the not-a-mount-root subdir), probe.txt (the
     * regfile), lnk -> a dangling target, lnk2 -> /proc. */
    r1 = w25pi_mnt("tmpfs", "/w25pi-mnt", "tmpfs", 0, "size=4m");
    r2 = w25pi_mnt("tmpfs", "/w25pi-mnt2", "tmpfs", 0,
                   "size=2m");
    r3 = r4 = -1;
    wr = -1;
    if (r1 == 0)
        r3 = w25pi_mkdir("/w25pi-mnt/sub", 0755);
    if (r1 == 0) {
        wfd = w25_open("/w25pi-mnt/probe.txt",
                       O_WRONLY | W25PI_O_CREAT | W25PI_O_EXCL,
                       0644);
        if (wfd >= 0) {
            wr = w25_write((int)wfd, "PI", 2);
            w25_close((int)wfd);
        }
        r4 = w25pi_symlink("/w25pi-nonexistent-target",
                           "/w25pi-mnt/lnk");
        w25pi_symlink("/proc", "/w25pi-mnt/lnk2");
    }
    w25pi_head(l, "mnt");
    w25pi_kv(l, " rc=", r1);
    w25pi_kv(l, " rc2=", r2);
    w25pi_kv(l, " sb=", r3);
    w25pi_kv(l, " wr=", wr);
    w25pi_kv(l, " ln=", r4);
    w25pi_tail(l, "mnt", r1 == 0 && r2 == 0 && r3 == 0 &&
                   wr == 2 && r4 == 0);

    /* ---- pic: the pick door mints an fscontext fd ---- */
    w25pi_pfd = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    if (w25pi_pfd == -W25PI_ENOSYS)
        w25pi_bnd(l, w25pi_pfd);
    w25pi_head(l, "pic");
    w25pi_kv(l, " fd=", w25pi_pfd);
    w25pi_tail(l, "pic", w25pi_pfd >= 0);

    /* ---- rln: the picked fd's identity is the fscontext
     * anon inode ("anon_inode:[fscontext]" verbatim) ---- */
    {
        long n;
        w25pi_fdp[0] = 0;
        {
            static const char pre[] = "/proc/self/fd/";
            long i;
            for (i = 0; pre[i]; i++)
                w25pi_fdp[i] = pre[i];
            if (w25pi_pfd >= 0 && w25pi_pfd < 10) {
                w25pi_fdp[i] = (char)('0' + w25pi_pfd);
                w25pi_fdp[i + 1] = 0;
            } else if (w25pi_pfd >= 10) {
                w25pi_fdp[i] = (char)('0' + w25pi_pfd / 10);
                w25pi_fdp[i + 1] = (char)('0' + w25pi_pfd % 10);
                w25pi_fdp[i + 2] = 0;
            }
        }
        for (n = 0; n < (long)sizeof(w25pi_lbuf); n++)
            w25pi_lbuf[n] = 0;
        rl = w25pi_readlink(w25pi_fdp, w25pi_lbuf,
                            sizeof(w25pi_lbuf) - 1);
        {
            static const char want[] = "anon_inode:[fscontext]";
            long i, same = 1;
            for (i = 0; want[i]; i++)
                if (w25pi_lbuf[i] != want[i])
                    same = 0;
            if (w25pi_lbuf[i] != 0)
                same = 0;
            w25pi_head(l, "rln");
            w25pi_kv(l, " rl=", rl);
            w25pi_kv(l, " tag=", same);
            w25pi_tail(l, "rln", rl == 22 && same == 1);
        }
    }

    /* ---- vrb: the wrong-verb taxonomy on a picked fd ----
     * CMD_CREATE on a RECONFIGURE-purpose context is -EBUSY;
     * an unknown key is -EINVAL; cmd 99 is -EOPNOTSUPP;
     * fsmount (nr 432) on a picked fd is -EBUSY; an unstaged
     * RECONFIGURE is a no-op 0. Nothing lands -- the fd is
     * closed unstaged. */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = r3 = r4 = r5 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_CREATE,
                       (const char *)0, (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG,
                       "w25pi-bogus", (const void *)0, 0);
        r3 = w25pi_cfg(f, 99, "x", (const void *)0, 0);
        r4 = w25pi_fsm(f, W25PI_FSMOUNT_CLOEXEC, 0);
        r5 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    w25pi_head(l, "vrb");
    w25pi_kv(l, " cre=", r1);
    w25pi_kv(l, " bog=", r2);
    w25pi_kv(l, " c99=", r3);
    w25pi_kv(l, " fsm=", r4);
    w25pi_kv(l, " unc=", r5);
    w25pi_tail(l, "vrb", r1 == -W25PI_EBUSY && r2 == -W25PI_EINVAL &&
                  r3 == -W25PI_EOPNOTSUPP && r4 == -W25PI_EBUSY &&
                  r5 == 0);

    /* ---- nos/ndv/nxe: the MNT-flag verbs refuse at parse on
     * a picked tmpfs (the fs's param table carries no mount
     * flags); the unstaged reconf is a no-op and the mount
     * stays rw. */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG, "nosuid",
                       (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    mrw = w25pi_mount_opt("/w25pi-mnt", "rw");
    w25pi_head(l, "nos");
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_kv(l, " mrw=", mrw);
    w25pi_tail(l, "nos", r1 == -W25PI_EINVAL && r2 == 0 && mrw == 1);

    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG, "nodev",
                       (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    w25pi_head(l, "ndv");
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_tail(l, "ndv", r1 == -W25PI_EINVAL && r2 == 0);

    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG, "noexec",
                       (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    w25pi_head(l, "nxe");
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_tail(l, "nxe", r1 == -W25PI_EINVAL && r2 == 0);

    /* ---- ro: the sb-flag verb DOES parse + land: mounts
     * shows the ro token and a post-reconf write goes -EROFS
     * (the remount is real, not staged-only). */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG, "ro",
                       (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    mro = w25pi_mount_opt("/w25pi-mnt", "ro");
    wfd = w25_open("/w25pi-mnt/after-ro.txt",
                   O_WRONLY | W25PI_O_CREAT, 0644);
    if (wfd >= 0)
        w25_close((int)wfd);
    w25pi_head(l, "ro");
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_kv(l, " mro=", mro);
    w25pi_kv(l, " wr=", wfd);
    w25pi_tail(l, "ro", r1 == 0 && r2 == 0 && mro == 1 &&
                  wfd == -W25PI_EROFS);

    /* ---- rwb: rw-back completes the remount cycle ---- */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG, "rw",
                       (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    mrw = w25pi_mount_opt("/w25pi-mnt", "rw");
    wfd = w25_open("/w25pi-mnt/after-rw.txt",
                   O_WRONLY | W25PI_O_CREAT, 0644);
    wr = -1;
    if (wfd >= 0) {
        wr = w25_write((int)wfd, "K", 1);
        w25_close((int)wfd);
    }
    w25pi_head(l, "rwb");
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_kv(l, " mrw=", mrw);
    w25pi_kv(l, " wr=", wr);
    w25pi_tail(l, "rwb", r1 == 0 && r2 == 0 && mrw == 1 && wr == 1);

    /* ---- sz8: the fs-specific verb lands too -- size=8m on
     * the picked tmpfs flips statfs f_blocks 1024 -> 2048. */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_STRING, "size",
                       "8m", 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    rc = w25pi_statfs("/w25pi-mnt", &w25pi_sfs);
    w25pi_head(l, "sz8");
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_kv(l, " blk=",
             rc == 0 ? (long)w25pi_sfs.f_blocks : -1);
    w25pi_tail(l, "sz8", r1 == 0 && r2 == 0 && rc == 0 &&
                  w25pi_sfs.f_blocks == 2048 &&
                  w25pi_sfs.f_bsize == 4096);

    /* ---- flg: unknown flag bits refuse -EINVAL before the
     * walk ---- */
    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0x10);
    r2 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0x1000);
    r3 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", ~0ul);
    w25pi_head(l, "flg");
    w25pi_kv(l, " a=", r1);
    w25pi_kv(l, " b=", r2);
    w25pi_kv(l, " c=", r3);
    w25pi_tail(l, "flg", r1 == -W25PI_EINVAL && r2 == -W25PI_EINVAL &&
                  r3 == -W25PI_EINVAL);

    /* ---- clx: CLOEXEC arms FD_CLOEXEC on the minted fd ---- */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt",
                   W25PI_FSPICK_CLOEXEC);
    r1 = f >= 0 ? w25pi_fcntl(f, W25PI_F_GETFD, 0) : -999;
    r2 = r1 >= 0 ? (r1 & W25PI_FD_CLOEXEC) : -999;
    g = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt", 0);
    r3 = g >= 0 ? w25pi_fcntl(g, W25PI_F_GETFD, 0) : -999;
    r4 = r3 >= 0 ? (r3 & W25PI_FD_CLOEXEC) : -999;
    if (f >= 0)
        w25_close((int)f);
    if (g >= 0)
        w25_close((int)g);
    w25pi_head(l, "clx");
    w25pi_kv(l, " fd=", f);
    w25pi_kv(l, " clo=", r2);
    w25pi_kv(l, " fd2=", g);
    w25pi_kv(l, " clo2=", r4);
    w25pi_tail(l, "clx", f >= 0 && r2 == 1 && g >= 0 && r4 == 0);

    /* ---- nam: NO_AUTOMOUNT mints (no automount point in the
     * fixture -- the honest fd verdict). */
    f = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt",
                   W25PI_FSPICK_NO_AUTOMOUNT);
    if (f >= 0)
        w25_close((int)f);
    w25pi_head(l, "nam");
    w25pi_kv(l, " fd=", f);
    w25pi_tail(l, "nam", f >= 0);

    /* ---- mount-root grammar ---- */
    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/sub", 0);
    w25pi_head(l, "sbd");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "sbd", r1 == -W25PI_EINVAL);

    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/probe.txt", 0);
    w25pi_head(l, "rgf");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "rgf", r1 == -W25PI_EINVAL);

    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/sub/..", 0);
    if (r1 >= 0)
        w25_close((int)r1);
    w25pi_head(l, "ddt");
    w25pi_kv(l, " fd=", r1);
    w25pi_tail(l, "ddt", r1 >= 0);

    /* ---- link battery: the follow door on the dangling
     * link walks to a missing target (-ENOENT); NOFOLLOW
     * lands on the link OBJECT which is never a mount root
     * (-EINVAL). */
    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/lnk", 0);
    w25pi_head(l, "lkf");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "lkf", r1 == -W25PI_ENOENT);

    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/lnk",
                    W25PI_FSPICK_SYMLINK_NOFOLLOW);
    w25pi_head(l, "lkn");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "lkn", r1 == -W25PI_EINVAL);

    /* ---- EMPTY_PATH battery ---- */
    ofd = w25_open("/w25pi-mnt",
                   O_RDONLY | W25PI_O_PATH | W25PI_O_DIRECTORY,
                   0);
    r1 = ofd >= 0 ? w25pi_pick(ofd, "", W25PI_FSPICK_EMPTY_PATH)
                  : -999;
    r2 = ofd >= 0 ? w25pi_pick(ofd, "", 0) : -999;
    if (r1 >= 0)
        w25_close((int)r1);
    if (r2 >= 0)
        w25_close((int)r2);
    w25pi_head(l, "epf");
    w25pi_kv(l, " ofd=", ofd);
    w25pi_kv(l, " fd=", r1);
    w25pi_tail(l, "epf", ofd >= 0 && r1 >= 0);

    w25pi_head(l, "epg");
    w25pi_kv(l, " rc=", r2);
    w25pi_tail(l, "epg", r2 == -W25PI_ENOENT);

    ofd2 = w25_open("/w25pi-mnt/sub",
                    O_RDONLY | W25PI_O_PATH | W25PI_O_DIRECTORY,
                    0);
    r1 = ofd2 >= 0 ? w25pi_pick(ofd2, "", W25PI_FSPICK_EMPTY_PATH)
                   : -999;
    if (r1 >= 0)
        w25_close((int)r1);
    w25pi_head(l, "epn");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "epn", r1 == -W25PI_EINVAL);

    /* epc: AT_FDCWD+""+EMPTY picks the caller's CWD -- the
     * persona chdir'd "/" at start so the target is the
     * rootfs mount root in every world. */
    r1 = w25pi_pick(W25PI_AT_FDCWD, "", W25PI_FSPICK_EMPTY_PATH);
    if (r1 >= 0)
        w25_close((int)r1);
    w25pi_head(l, "epc");
    w25pi_kv(l, " fd=", r1);
    w25pi_tail(l, "epc", r1 >= 0);

    /* ---- dfd: the dirfd grammar ---- */
    dfd = w25_open("/", O_RDONLY | W25PI_O_DIRECTORY, 0);
    dfd2 = w25_open("/w25pi-mnt", O_RDONLY | W25PI_O_DIRECTORY,
                    0);
    ffd = w25_open("/w25pi-mnt/probe.txt", O_RDONLY, 0);
    r1 = dfd >= 0 ? w25pi_pick(dfd, "w25pi-mnt", 0) : -999;
    r2 = dfd2 >= 0 ? w25pi_pick(dfd2, ".", 0) : -999;
    r3 = dfd2 >= 0 ? w25pi_pick(dfd2, "sub", 0) : -999;
    r4 = ffd >= 0 ? w25pi_pick(ffd, "x", 0) : -999;
    r5 = w25pi_pick(-99, "w25pi-mnt", 0);
    r6 = w25pi_pick(-99, "/w25pi-mnt", 0);
    if (r1 >= 0)
        w25_close((int)r1);
    if (r2 >= 0)
        w25_close((int)r2);
    if (r3 >= 0)
        w25_close((int)r3);
    if (r6 >= 0)
        w25_close((int)r6);
    if (dfd >= 0)
        w25_close((int)dfd);
    if (dfd2 >= 0)
        w25_close((int)dfd2);
    if (ffd >= 0)
        w25_close((int)ffd);
    w25pi_head(l, "dfd");
    w25pi_kv(l, " a=", r1);
    w25pi_kv(l, " b=", r2);
    w25pi_kv(l, " c=", r3);
    w25pi_kv(l, " d=", r4);
    w25pi_kv(l, " e=", r5);
    w25pi_kv(l, " f=", r6);
    w25pi_tail(l, "dfd", r1 >= 0 && r2 >= 0 && r3 == -W25PI_EINVAL &&
                  r4 == -W25PI_ENOTDIR && r5 == -W25PI_EBADF &&
                  r6 >= 0);

    /* ---- the path-walk edges ---- */
    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/nosuch", 0);
    w25pi_head(l, "neo");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "neo", r1 == -W25PI_ENOENT);

    r1 = w25pi_pick(W25PI_AT_FDCWD, "/w25pi-mnt/probe.txt/x", 0);
    w25pi_head(l, "ntd");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "ntd", r1 == -W25PI_ENOTDIR);

    r1 = w25pi_pick(W25PI_AT_FDCWD, (const char *)0, 0);
    w25pi_head(l, "nul");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "nul", r1 == -W25PI_EFAULT);

    /* ---- rfs: the rootfs pick + an owned reconfigure ----
     * pid-1 full-caps owns its mountns, so "rw" (the no-op
     * flag -- the mount already rides rw) parses AND lands.
     * The foreign-sb -EPERM leg lives in the host probe's
     * -Urn envelope where the rootfs is not ours. */
    f = w25pi_pick(W25PI_AT_FDCWD, "/", 0);
    r1 = r2 = -999;
    if (f >= 0) {
        r1 = w25pi_cfg(f, W25PI_FSCONFIG_SET_FLAG, "rw",
                       (const void *)0, 0);
        r2 = w25pi_cfg(f, W25PI_FSCONFIG_CMD_RECONFIGURE,
                       (const char *)0, (const void *)0, 0);
        w25_close((int)f);
    }
    w25pi_head(l, "rfs");
    w25pi_kv(l, " pk=", f);
    w25pi_kv(l, " set=", r1);
    w25pi_kv(l, " rfn=", r2);
    w25pi_tail(l, "rfs", f >= 0 && r1 == 0 && r2 == 0);

    /* ---- ebs: a held pick fd pins the mount -- umount2
     * refuses -EBUSY while the fscontext is open (host-meas-
     * ured: same refusal with an O_PATH fd held -- ofd stays
     * open here as the second pin). */
    r1 = w25pi_umt("/w25pi-mnt", 0);
    w25pi_head(l, "ebs");
    w25pi_kv(l, " rc=", r1);
    w25pi_tail(l, "ebs", r1 == -W25PI_EBUSY);

    /* ---- um2: close every minted pin THEN umount -- 0/0;
     * the post-umount stat of probe.txt MUST go -ENOENT (the
     * name resolves on the cpio rootfs where it never was). */
    r1 = w25pi_pfd >= 0 ? w25_close((int)w25pi_pfd) : 0;
    r2 = ofd >= 0 ? w25_close((int)ofd) : 0;
    r3 = ofd2 >= 0 ? w25_close((int)ofd2) : 0;
    u1 = w25pi_umt("/w25pi-mnt", 0);
    u2 = w25pi_umt("/w25pi-mnt2", 0);
    neg = w25pi_stat("/w25pi-mnt/probe.txt", &w25pi_st);
    w25pi_head(l, "um2");
    w25pi_kv(l, " u1=", u1);
    w25pi_kv(l, " u2=", u2);
    w25pi_kv(l, " neg=", neg);
    w25pi_kv(l, " cl=", r1 + r2 + r3);
    w25pi_tail(l, "um2", u1 == 0 && u2 == 0 && neg == -W25PI_ENOENT &&
                  r1 + r2 + r3 == 0);

    /* ---- cnt: the persona's own ledger ---- */
    w25pi_head(l, "cnt");
    w25pi_kv(l, " pk=", (long)w25pi_n_pk);
    w25pi_kv(l, " cf=", (long)w25pi_n_cf);
    w25pi_kv(l, " fm=", (long)w25pi_n_fm);
    w25pi_kv(l, " mt=", (long)w25pi_n_mt);
    w25pi_kv(l, " um=", (long)w25pi_n_um);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* ---- all / all+: the presence-list aggregate ---- */
    w25pi_head(l, "all");
    w25pi_all(l, "ini");
    w25pi_all(l, "dir");
    w25pi_all(l, "mnt");
    w25pi_all(l, "pic");
    w25pi_all(l, "rln");
    w25pi_all(l, "vrb");
    w25pi_all(l, "nos");
    w25pi_all(l, "ndv");
    w25pi_all(l, "nxe");
    w25pi_all(l, "ro");
    w25pi_all(l, "rwb");
    w25pi_all(l, "sz8");
    w25pi_all(l, "flg");
    w25pi_all(l, "clx");
    w25pi_all(l, "nam");
    w25pi_all(l, "sbd");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);
    w25pi_head(l, "all+");
    w25pi_all(l, "rgf");
    w25pi_all(l, "ddt");
    w25pi_all(l, "lkf");
    w25pi_all(l, "lkn");
    w25pi_all(l, "epf");
    w25pi_all(l, "epg");
    w25pi_all(l, "epn");
    w25pi_all(l, "epc");
    w25pi_all(l, "dfd");
    w25pi_all(l, "neo");
    w25pi_all(l, "ntd");
    w25pi_all(l, "nul");
    w25pi_all(l, "rfs");
    w25pi_all(l, "ebs");
    w25pi_all(l, "um2");
    w25pi_all(l, "cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    w25pi_park();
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
