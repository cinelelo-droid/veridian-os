/*
 * w25-fchmodat2-init.c -- the w25-fchmodat2 lane guest persona.
 * A single-process -nostdlib static /init (plus three forked
 * children serving the cwd-mutating and EPERM legs) that
 * measures the fchmodat2(2) door -- x86_64 nr 452, live since
 * kernel 6.6, the FIRST dedicated fchmodat2 surface as the
 * measured object in the guest (never called anywhere in the
 * corpus: zero hits in tools/linux-guest/src + vmm_smoke/src +
 * kernel/tests/r01a-host/src -- the integrator grep-verified).
 *
 * fchmodat2 is the flag door that resolves the legacy
 * fchmodat(2) gap: syscall(nr=452, dirfd, path, mode, flags)
 * where the only legal bits are AT_SYMLINK_NOFOLLOW (0x100) and
 * AT_EMPTY_PATH (0x1000); every other bit is -EINVAL before the
 * path walk. The measured surface is the flag-mask taxonomy,
 * the NOFOLLOW link verdicts (-EOPNOTSUPP, link/dangling/chain/
 * procfs), the follow-vs-nofollow chmod split on the target
 * inode, the dirfd grammar (dirfd+rel, AT_FDCWD, file-fd
 * -ENOTDIR, bad fd -EBADF, absolute path ignores dirfd), the
 * empty-path handling ("" -> -ENOENT without EMPTY_PATH;
 * fd+""+EMPTY_PATH chmods the fd's inode; AT_FDCWD+""+
 * EMPTY_PATH chmods the CALLER's CWD inode -- the box-killer
 * leg, staged inside a forked child parked in a sacrificial
 * scratch dir), the EPERM arm (setuid(65534) child), suid/sgid
 * preservation, the EROFS leg (remount-ro tmpfs), and the
 * legacy-contrast pair (nr 268 fchmodat never reads a flags
 * register -- stuffing AT_SYMLINK_NOFOLLOW into r10 still
 * chmods the TARGET; that is the contract this door fixes).
 *
 * Rides the lane-local w25-fchmodat2-uart.h door over the
 * frozen shared w25-proc-uart.h and emits single-line marks
 * over COM1, read back on the host side by vmm_smoke's census
 * arms. Every counted `w25f2 <stage>` mark emits ONLY after
 * its own rc check; aborts go out as `w25f2 fail <stage>` (the
 * fail token sits between prefix and stage so a stage-name arm
 * can never alias it); the `w25xz` hush preamble is uncounted;
 * COM1 is written only here (the children report through exit
 * status, never the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-fchmodat2/host-probe.log; 6.8.0-1061-aws, `sudo -n
 * unshare --fork --pid --mount-proc` real-root envelope -- the
 * -Urn userns variant was dropped because its sparse uid_map
 * cannot setuid(65534); probe.c verbatim there). The guest's
 * Alpine 6.6.14-0-virt kallsyms carries __x64_sys_fchmodat2 +
 * __x64_sys_fchmodat, so the door is LIVE on both families'
 * kernels -- the expected wire is the live column. `gpd` still
 * measures the door first and arms the `w25f2_eno` -ENOSYS
 * fork so the wire stays the honest measured truth on either
 * family (under eno every nr-452 call answers -38; the
 * staging doors -- mkdir/mount/symlink/openat -- are
 * unconditional and unaffected).
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   gpd  fa2(FDCWD,"nf",0600,0) door detect           -2/-38
 *   msk  umask(000) -- scratch modes land verbatim      0
 *   mnt  mkdir /w + mount tmpfs                        0/0
 *   dmd  mkdir the work + sacrificial-cwd dirs          0
 *   fcr  openat create /w/d/f 0600 + links             0
 *   apl  fa2(FDCWD,"d/f",0640,0) plain chmod            0
 *   avf  fstatat verify mode 0640                       0
 *   dfd  fa2(dfd,"f",0620,0) dirfd-relative             0
 *   dvf  fstatat(dfd,"f") verify 0620                   0
 *   ndf  fa2(filefd,"g",0600,0)                       -20
 *   bad  fa2(9999,"f",0600,0)                          -9
 *   abs  fa2(9999,"/w/d/f",0660,0) -- abs ignores fd     0
 *   f10  fa2(...,"d/f",_,0x100) NOFOLLOW on file         0
 *   f20  fa2(...,0x200) + fa2(...,0x300)          -22/-22
 *   f40  fa2(...,0x400) + fa2(...,0xffffffff)     -22/-22
 *   f1k  fa2(...,"d/f",_,0x1000) EMPTY ignored           0
 *   slf  fa2(...,"d/lx",_,0x100) link+nofollow         -95
 *   sfl  fa2(...,"d/lx",0600,0) follow -> target         0
 *   sfv  fstatat target 0600 + lstat link 0777           0
 *   snf  fa2(...,"d/lx",_,0x1100) combo + procfs   -95/-95
 *   chn  fa2(...,"d/l2",_,0x100) chain head            -95
 *   cfw  fa2(...,"d/l2",0620,0) follow chain             0
 *   cfv  fstatat target 0620                             0
 *   dng  fa2(...,"d/dl",_,0x100) dangling nofollow     -95
 *   dnf  fa2(...,"d/dl",_,0)     dangling follow        -2
 *   emp  fa2(FDCWD,"",0600,0) empty no-EMPTY            -2
 *   epf  fa2(filefd,"",0620,0x1000) + dirfd "",0710   0/0
 *   epv  child: chdir cwd1 + FDCWD+""+EMPTY chmods CWD
 *        inode (owner) -> r1=0, EMPTY_PATH re-arm 0700
 *        (fd door never path-walks), fstatat "."=0700
 *        exit code 0/errno; bind wst=0 (eno -> wst=38)
 *   eno  fa2(FDCWD,"gone",0600,0)                       -2
 *   nul  fa2(FDCWD,NULL,0600,0)                        -14
 *   dot  child: chdir cwd2 + fa2(FDCWD,".",0640,0)
 *        chmods cwd via the path door; wst=0
 *   prm  fa2(...,"d/f",06755,0) suid|sgid|sticky verbatim
 *        fstatat mode 6755                               0
 *   lgc  fchmodat268(d/lx,0620) + stuffed-0x100 call  0/0
 *        (legacy door never reads r10 -- target chmodded
 *        THROUGH the link both times)
 *   lgv  fstatat target 0600 after the stuffed call      0
 *   rom  tmpfs /w/ro remount ro: fa2(ro/f)             -30
 *   cld  child setuid(65534) fa2 -> -1 EPERM           wst=1
 *   cnt  ledger fa=<nr452 calls> lg=<nr268> ch=<children>
 *   all  presence-list aggregate ok=1 (+ all+)
 *
 * US-ASCII only.
 */

#include "w25-fchmodat2-uart.h"

void w25_main(void);

/* Single-threaded save for the three forked children; static
 * arenas keep the stage buffers (stat, path strings) off the
 * transient stack. */
static struct w25_ln w25f2_ln;
static int w25f2_eno;                  /* -ENOSYS family flag */
static struct w25f2_stat w25f2_st;
static int w25f2_dfd;                  /* dir fd on /w/d       */
static int w25f2_ffd;                  /* file fd on /w/d/f    */
static long w25f2_wst;                 /* last wait4 status    */
static unsigned long w25f2_n_fa;       /* nr-452 door calls    */
static unsigned long w25f2_n_lg;       /* nr-268 door calls    */
static unsigned long w25f2_n_ch;       /* forked children      */

static void w25f2_park(void)
{
    for (;;)
        w25_pause();
}

static void w25f2_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25f2 fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25f2_park();
}

/* Every counted mark lands only after its own verdict.
 * w25f2_head opens the line; the caller appends the stage's
 * fields; w25f2_tail closes with ok= and parks on a miss. */
static void w25f2_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25f2 ");
    w25_ln_str(l, stage);
}

static void w25f2_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25f2_park();
}

/* The presence-list emission: pre opens the mark, all appends
 * one " <name>" per call (the mrelease shape) so the stage
 * list can span the all + all+ lines without a mega-line. */
static void w25f2_pre(struct w25_ln *l, const char *stage)
{
    w25f2_head(l, stage);
}

static void w25f2_all(struct w25_ln *l, const char *name)
{
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* The measured door (counted) plus the legacy door and the
 * fixture doors. The children's own calls ride their post-fork
 * copies -- the parent's ledger sees parent calls only. */
static long w25f2_fa2(int dirfd, const char *path,
                      unsigned long mode, unsigned long flags)
{
    w25f2_n_fa++;
    return w25f2_fchmodat2(dirfd, path, mode, flags);
}

static long w25f2_lg(int dirfd, const char *path,
                     unsigned long mode)
{
    w25f2_n_lg++;
    return w25f2_fchmodat(dirfd, path, mode);
}

static long w25f2_lgf(int dirfd, const char *path,
                      unsigned long mode, unsigned long junk)
{
    w25f2_n_lg++;
    return w25f2_fchmodat_junk(dirfd, path, mode, junk);
}

static void w25f2_rc(struct w25_ln *l, long rc)
{
    w25_ln_str(l, " rc=");
    w25f2_i64(l, rc);
}

static void w25f2_rc2(struct w25_ln *l, long rc)
{
    w25_ln_str(l, " rc2=");
    w25f2_i64(l, rc);
}

static void w25f2_mo(struct w25_ln *l, const char *key,
                     unsigned long mode)
{
    w25_ln_str(l, key);
    w25f2_oct6(l, mode);
}

/* mode() reads the raw permission word (low 12 bits) or ~0 on
 * error -- the verify legs' oracle. */
static unsigned long w25f2_mode_at(int dirfd, const char *path,
                                   unsigned long flags)
{
    if (w25f2_fstatat(dirfd, path, &w25f2_st, flags) != 0)
        return 0xffffffffUL;
    return w25f2_stat_mode(&w25f2_st);
}

static unsigned long w25f2_mode_fd(int fd)
{
    if (w25f2_fstat(fd, &w25f2_st) != 0)
        return 0xffffffffUL;
    return w25f2_stat_mode(&w25f2_st);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute printk
 * to the console, drop the console tty's RX echo -- BEFORE the
 * first counted marker. Identical ordering to the sibling
 * lanes' hush. The initramfs cpio carries the /dev, /proc and
 * /sys mount-point dirs. */
static void w25f2_hush(struct w25_ln *ln)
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

/* The cwd-mutating children (report over exit status, never
 * COM1). Each chdir()s into a fresh sacrificial scratch dir
 * under /w so the CWD-chmod legs never touch the parent's
 * cwd -- the same discipline that keeps the host probe's
 * scratch dirs sacrificial.
 *
 * epv child: fa2(FDCWD,"",0600,EMPTY) chmods its own cwd; the
 * EMPTY_PATH fd-door then re-arms 0700 without a path walk;
 * fstatat "." sees 0700. Exits 0 on full match, -r1's errno
 * magnitude when the door refuses (the eno fork reads 38), or
 * 99 on a verify miss. */
static void w25f2_child_epv(void)
{
    long r1, r2;
    if (w25f2_chdir("/w/cwd1") != 0)
        w25_exit_group(61);
    r1 = w25f2_fchmodat2(W25F2_AT_FDCWD, "", 0600,
                         W25F2_AT_EMPTY_PATH);
    if (r1 != 0)
        w25_exit_group((int)(-r1) & 0x3f);
    r2 = w25f2_fchmodat2(W25F2_AT_FDCWD, "", 0700,
                         W25F2_AT_EMPTY_PATH);
    if (r2 == 0 && w25f2_mode_at(W25F2_AT_FDCWD, ".", 0) == 0700)
        w25_exit_group(0);
    w25_exit_group(99);
}

/* dot child: fa2(FDCWD,".",0640,0) chmods its cwd via the
 * path door; exits 0 on mode-verified success, errno magnitude
 * on a door refusal, 98 on a verify miss. */
static void w25f2_child_dot(void)
{
    long r;
    if (w25f2_chdir("/w/cwd2") != 0)
        w25_exit_group(61);
    r = w25f2_fchmodat2(W25F2_AT_FDCWD, ".", 0640, 0);
    if (r != 0)
        w25_exit_group((int)(-r) & 0x3f);
    if (w25f2_mode_at(W25F2_AT_FDCWD, ".", 0) == 0640)
        w25_exit_group(0);
    w25_exit_group(98);
}

/* cld child: drop privileges, then chmod a root-owned file --
 * the door must answer -EPERM (errno 1). Exits the errno
 * magnitude (1 = EPERM arm confirmed, 38 under eno) or 63 if
 * the chmod lands (the verdict miss). */
static void w25f2_child_cld(void)
{
    long r;
    if (w25f2_setuid(65534) != 0)
        w25_exit_group(61);
    r = w25f2_fchmodat2(W25F2_AT_FDCWD, "/w/d/f", 0600, 0);
    if (r < 0)
        w25_exit_group((int)(-r) & 0x3f);
    w25_exit_group(63);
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
    struct w25_ln *l = &w25f2_ln;
    long rc, rc2;
    long self;
    long cp;
    unsigned long m;

    w25f2_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0. */
    w25f2_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25f2_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25f2_i64(l, w25_getppid());
    w25f2_tail(l, self == 1);

    /* gpd -- the door smoke: fa2 on a missing path answers
     * -ENOENT on a live kernel, -ENOSYS where nr 452 was never
     * registered (the honesty fork). */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "nf", 0600, 0);
    w25f2_eno = (rc == -(long)W25F2_ENOSYS);
    w25f2_head(l, "gpd");
    w25f2_rc(l, rc);
    w25_ln_str(l, " eno=");
    w25_ln_u32(l, w25f2_eno);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_ENOENT));

    /* msk -- umask(000): fixture modes land verbatim. */
    rc = w25f2_umask(0);
    w25f2_head(l, "msk");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == 0 || rc == 022);

    /* mnt -- the tmpfs scratch: mkdir /w + mount tmpfs on it.
     * The initramfs rootfs is ramfs and writable, but a lane
     * scratch fs keeps every fixture byte inside the lane's
     * own mount. */
    rc = w25f2_mkdir("/w", 0777);
    rc2 = w25f2_mount("tmpfs", "/w", "tmpfs", 0, 0);
    w25f2_head(l, "mnt");
    w25f2_rc(l, rc);
    w25f2_rc2(l, rc2);
    w25f2_tail(l, rc == 0 && rc2 == 0);

    /* dmd -- the work dir + the two sacrificial cwd dirs + the
     * EROFS mount-point dir. */
    rc = w25f2_mkdir("/w/d", 0777);
    rc |= w25f2_mkdir("/w/ro", 0777);
    rc |= w25f2_mkdir("/w/cwd1", 0777);
    rc |= w25f2_mkdir("/w/cwd2", 0777);
    w25f2_head(l, "dmd");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == 0);

    /* fcr -- create the target file 0600 and the link
     * taxonomy: l1->f, l2->l1 (chain), dl->gone (dangling),
     * lx->f (the nofollow target). Then chdir into /w/d so
     * every relative path resolves there. */
    rc = w25f2_openat(W25F2_AT_FDCWD, "/w/d/f",
                      W25F2_O_CREAT | O_RDWR, 0600);
    if (rc < 0)
        w25f2_fail(l, "fcr");
    w25f2_ffd = (int)rc;
    rc = w25f2_symlink("f", "/w/d/l1");
    rc |= w25f2_symlink("l1", "/w/d/l2");
    rc |= w25f2_symlink("gone", "/w/d/dl");
    rc |= w25f2_symlink("f", "/w/d/lx");
    rc |= w25f2_chdir("/w/d");
    w25f2_head(l, "fcr");
    w25f2_rc(l, rc);
    w25f2_mo(l, " m=", w25f2_mode_fd(w25f2_ffd));
    w25f2_tail(l, rc == 0 &&
                  w25f2_mode_fd(w25f2_ffd) == 0600);

    /* apl/avf -- the plain chmod applies the mode. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "f", 0640, 0);
    w25f2_head(l, "apl");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == 0);

    m = w25f2_mode_at(W25F2_AT_FDCWD, "f", 0);
    w25f2_head(l, "avf");
    w25f2_mo(l, " m=", m);
    w25f2_tail(l, m == (w25f2_eno ? 0600UL : 0640UL));

    /* dfd/dvf -- dirfd-relative: open /w/d once, chmod "f"
     * through the dir fd. */
    rc = w25f2_openat(W25F2_AT_FDCWD, "/w/d",
                      O_RDONLY | W25F2_O_DIRECTORY, 0);
    if (rc < 0)
        w25f2_fail(l, "dfd");
    w25f2_dfd = (int)rc;
    rc = w25f2_fa2(w25f2_dfd, "f", 0620, 0);
    w25f2_head(l, "dfd");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == 0 || rc == -(long)W25F2_ENOSYS);

    m = 0xffffffffUL;
    if (!w25f2_eno)
        m = w25f2_mode_at(w25f2_dfd, "f", 0);
    w25f2_head(l, "dvf");
    w25f2_mo(l, " m=", m);
    w25f2_tail(l, m == (w25f2_eno ? 0640UL : 0620UL));

    /* ndf -- a file fd + a relative path is -ENOTDIR. */
    rc = w25f2_fa2(w25f2_ffd, "g", 0600, 0);
    w25f2_head(l, "ndf");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_ENOTDIR));

    /* bad -- a garbage fd is -EBADF. */
    rc = w25f2_fa2(9999, "f", 0600, 0);
    w25f2_head(l, "bad");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EBADF));

    /* abs -- an absolute path ignores the dirfd entirely: the
     * garbage fd is never consulted. */
    rc = w25f2_fa2(9999, "/w/d/f", 0660, 0);
    w25f2_head(l, "abs");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS : 0));

    /* f10 -- AT_SYMLINK_NOFOLLOW on a regular file: the legal
     * bit lands the chmod. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "f", 0600,
                   W25F2_AT_SYMLINK_NOFOLLOW);
    w25f2_head(l, "f10");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS : 0));

    /* f20 -- unknown flag bits are -EINVAL before the walk:
     * 0x200 (AT_NO_AUTOMOUNT's bit elsewhere) and the 0x300
     * combo both refuse upfront. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "f", 0600, 0x200);
    rc2 = w25f2_fa2(W25F2_AT_FDCWD, "f", 0600, 0x300);
    w25f2_head(l, "f20");
    w25f2_rc(l, rc);
    w25f2_rc2(l, rc2);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EINVAL) &&
                    rc2 == (w25f2_eno ? -(long)W25F2_ENOSYS
                                        : -(long)W25F2_EINVAL));

    /* f40 -- 0x400 and the full mask 0xffffffff refuse the same
     * way: no unknown bit survives the mask. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "f", 0600, 0x400);
    rc2 = w25f2_fa2(W25F2_AT_FDCWD, "f", 0600, 0xffffffffUL);
    w25f2_head(l, "f40");
    w25f2_rc(l, rc);
    w25f2_rc2(l, rc2);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EINVAL) &&
                    rc2 == (w25f2_eno ? -(long)W25F2_ENOSYS
                                        : -(long)W25F2_EINVAL));

    /* f1k -- AT_EMPTY_PATH on a NON-empty path is ignored: the
     * chmod lands on the named file. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "f", 0600, W25F2_AT_EMPTY_PATH);
    w25f2_head(l, "f1k");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS : 0));

    /* slf -- the NOFOLLOW verdict: chmod the link itself is
     * -EOPNOTSUPP (the link inode is the object the flag
     * names). */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "lx", 0640,
                   W25F2_AT_SYMLINK_NOFOLLOW);
    w25f2_head(l, "slf");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EOPNOTSUPP));

    /* sfl -- the follow door: flags=0 chmods the TARGET. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "lx", 0600, 0);
    w25f2_head(l, "sfl");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS : 0));

    /* sfv -- the split verified: target mode moved, the link
     * inode's own mode stays the fixed 0777. */
    {
        unsigned long mt = 0xffffffffUL, ml = 0xffffffffUL;
        if (!w25f2_eno) {
            mt = w25f2_mode_at(W25F2_AT_FDCWD, "f", 0);
            ml = w25f2_mode_at(W25F2_AT_FDCWD, "lx",
                               W25F2_AT_SYMLINK_NOFOLLOW);
        }
        w25f2_head(l, "sfv");
        w25f2_mo(l, " mt=", mt);
        w25f2_mo(l, " ml=", ml);
        w25f2_tail(l, w25f2_eno ||
                      (mt == 0600 && ml == 0777));
    }

    /* snf -- the flag combo still loses on a link
     * (NOFOLLOW|EMPTY on a non-empty path), and a procfs magic
     * link answers -EOPNOTSUPP too. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "lx", 0640,
                   W25F2_AT_SYMLINK_NOFOLLOW | W25F2_AT_EMPTY_PATH);
    rc2 = w25f2_fa2(W25F2_AT_FDCWD, "/proc/self/fd/1", 0640,
                    W25F2_AT_SYMLINK_NOFOLLOW);
    w25f2_head(l, "snf");
    w25f2_rc(l, rc);
    w25f2_rc2(l, rc2);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EOPNOTSUPP) &&
                    rc2 == (w25f2_eno ? -(long)W25F2_ENOSYS
                                        : -(long)W25F2_EOPNOTSUPP));

    /* chn -- a link chain: the head link is a link, so the
     * nofollow verdict is still -EOPNOTSUPP. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "l2", 0640,
                   W25F2_AT_SYMLINK_NOFOLLOW);
    w25f2_head(l, "chn");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EOPNOTSUPP));

    /* cfw -- following the chain chmods the final target. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "l2", 0620, 0);
    w25f2_head(l, "cfw");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS : 0));

    m = w25f2_eno ? 0620UL : w25f2_mode_at(W25F2_AT_FDCWD, "f", 0);
    w25f2_head(l, "cfv");
    w25f2_mo(l, " m=", m);
    w25f2_tail(l, m == 0620);

    /* dng -- a dangling link still has a link inode: the
     * nofollow verdict is -EOPNOTSUPP, not -ENOENT. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "dl", 0600,
                   W25F2_AT_SYMLINK_NOFOLLOW);
    w25f2_head(l, "dng");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EOPNOTSUPP));

    /* dnf -- the follow door on a dangling link is -ENOENT
     * (the target lookup fails at the end of the walk). */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "dl", 0600, 0);
    w25f2_head(l, "dnf");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_ENOENT));

    /* emp -- "" without AT_EMPTY_PATH is -ENOENT. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "", 0600, 0);
    w25f2_head(l, "emp");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_ENOENT));

    /* epf -- fd + "" + AT_EMPTY_PATH chmods the fd's inode:
     * file fd AND dir fd both land, verified through fstat. */
    rc = w25f2_fa2(w25f2_ffd, "", 0620, W25F2_AT_EMPTY_PATH);
    rc2 = w25f2_fa2(w25f2_dfd, "", 0710, W25F2_AT_EMPTY_PATH);
    {
        unsigned long mf = 0xffffffffUL, md = 0xffffffffUL;
        if (!w25f2_eno) {
            mf = w25f2_mode_fd(w25f2_ffd);
            md = w25f2_mode_fd(w25f2_dfd);
        }
        w25f2_head(l, "epf");
        w25f2_rc(l, rc);
        w25f2_rc2(l, rc2);
        w25f2_mo(l, " mf=", mf);
        w25f2_mo(l, " md=", md);
        w25f2_tail(l, w25f2_eno ? (rc == -(long)W25F2_ENOSYS &&
                                   rc2 == -(long)W25F2_ENOSYS)
                                : (rc == 0 && rc2 == 0 &&
                                   mf == 0620 && md == 0710));
    }

    /* epv -- the CWD leg, boxed inside a forked child parked
     * in sacrificial /w/cwd1: AT_FDCWD+""+AT_EMPTY_PATH chmods
     * the CALLER's cwd inode (the box-killer on a real box).
     * The child proves the fd-door still answers afterward
     * (re-arms 0700 without a path walk) and that the path
     * door then sees the restored mode. wst = 0 on full match;
     * under eno the child's first call refuses and it exits
     * 38. */
    cp = w25_fork();
    if (cp == 0)
        w25f2_child_epv();
    w25f2_n_ch++;
    w25_wait4(cp, (int *)&w25f2_wst, 0);
    {
        long wst = (w25f2_wst >> 8) & 0xff;
        w25f2_head(l, "epv");
        w25_ln_str(l, " wst=");
        w25f2_i64(l, wst);
        w25f2_tail(l, cp > 0 &&
                      wst == (w25f2_eno ? (long)W25F2_ENOSYS : 0));
    }

    /* eno -- a missing path is -ENOENT. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "gone", 0600, 0);
    w25f2_head(l, "eno");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_ENOENT));

    /* nul -- a NULL path pointer is -EFAULT. */
    rc = w25f2_fa2(W25F2_AT_FDCWD, (const char *)0, 0600, 0);
    w25f2_head(l, "nul");
    w25f2_rc(l, rc);
    w25f2_tail(l, rc == (w25f2_eno ? -(long)W25F2_ENOSYS
                                   : -(long)W25F2_EFAULT));

    /* dot -- "." resolves the cwd through the path door: the
     * child parks in sacrificial /w/cwd2 and chmods it. */
    cp = w25_fork();
    if (cp == 0)
        w25f2_child_dot();
    w25f2_n_ch++;
    w25_wait4(cp, (int *)&w25f2_wst, 0);
    {
        long wst = (w25f2_wst >> 8) & 0xff;
        w25f2_head(l, "dot");
        w25_ln_str(l, " wst=");
        w25f2_i64(l, wst);
        w25f2_tail(l, cp > 0 &&
                      wst == (w25f2_eno ? (long)W25F2_ENOSYS : 0));
    }

    /* prm -- the full mode word lands verbatim: suid|sgid|
     * sticky ride through mode untouched (06755). */
    rc = w25f2_fa2(W25F2_AT_FDCWD, "f", 06755, 0);
    m = w25f2_eno ? 06755UL : w25f2_mode_at(W25F2_AT_FDCWD, "f", 0);
    w25f2_head(l, "prm");
    w25f2_rc(l, rc);
    w25f2_mo(l, " m=", m);
    w25f2_tail(l, (rc == (w25f2_eno ? -(long)W25F2_ENOSYS : 0)) &&
                  m == 06755);

    /* lgc -- the legacy 3-arg door (nr 268): the follow chmod
     * lands, and a stuffed AT_SYMLINK_NOFOLLOW in r10 is never
     * read -- the target gets chmodded THROUGH the link both
     * times. That silent drop is the dishonest contract
     * fchmodat2 exists to fix. */
    if (!w25f2_eno)
        w25f2_fa2(W25F2_AT_FDCWD, "f", 0640, 0); /* reset */
    rc = w25f2_lg(W25F2_AT_FDCWD, "lx", 0620);
    rc2 = w25f2_lgf(W25F2_AT_FDCWD, "lx", 0600,
                    W25F2_AT_SYMLINK_NOFOLLOW);
    w25f2_head(l, "lgc");
    w25f2_rc(l, rc);
    w25f2_rc2(l, rc2);
    w25f2_tail(l, w25f2_eno || (rc == 0 && rc2 == 0));

    m = w25f2_eno ? 0600UL : w25f2_mode_at(W25F2_AT_FDCWD, "f", 0);
    w25f2_head(l, "lgv");
    w25f2_mo(l, " m=", m);
    w25f2_tail(l, m == 0600);

    /* rom -- a read-only filesystem refuses the door: tmpfs
     * mounted rw, file created, remounted MS_RDONLY|
     * MS_REMOUNT, then fa2 answers -EROFS. */
    rc = w25f2_mount("tmpfs", "/w/ro", "tmpfs", 0, 0);
    if (rc == 0) {
        rc = w25f2_openat(W25F2_AT_FDCWD, "/w/ro/f",
                          W25F2_O_CREAT | O_RDWR, 0600);
        if (rc >= 0)
            w25_close((int)rc);
        rc = w25f2_mount("tmpfs", "/w/ro", "tmpfs",
                         W25F2_MS_RDONLY | W25F2_MS_REMOUNT, 0);
    }
    rc2 = (rc == 0)
              ? w25f2_fa2(W25F2_AT_FDCWD, "/w/ro/f", 0600, 0)
              : -90;
    w25f2_head(l, "rom");
    w25f2_rc(l, rc);
    w25f2_rc2(l, rc2);
    w25f2_tail(l, rc == 0 &&
                  rc2 == (w25f2_eno ? -(long)W25F2_ENOSYS
                                      : -(long)W25F2_EROFS));

    /* cld -- the EPERM arm: a setuid(65534) child chmods the
     * root-owned /w/d/f and the door answers -EPERM (errno 1
     * measured on the host; NOT EACCES -- the door's owner
     * check refuses before any traversal matters). */
    cp = w25_fork();
    if (cp == 0)
        w25f2_child_cld();
    w25f2_n_ch++;
    w25_wait4(cp, (int *)&w25f2_wst, 0);
    {
        long wst = (w25f2_wst >> 8) & 0xff;
        w25f2_head(l, "cld");
        w25_ln_str(l, " wst=");
        w25f2_i64(l, wst);
        w25f2_tail(l, cp > 0 &&
                      wst == (w25f2_eno ? (long)W25F2_ENOSYS
                                        : (long)W25F2_EPERM));
    }

    /* cnt -- the door-call ledger + the children count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25f2 cnt fa=");
    w25_ln_u32(l, w25f2_n_fa);
    w25_ln_str(l, " lg=");
    w25_ln_u32(l, w25f2_n_lg);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25f2_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all / all+ -- the presence-list aggregate across two
     * lines; the '+' terminator byte can never alias the
     * `all` stage name in the census arm. */
    w25f2_pre(l, "all");
    w25f2_all(l, "ini");
    w25f2_all(l, "gpd");
    w25f2_all(l, "msk");
    w25f2_all(l, "mnt");
    w25f2_all(l, "dmd");
    w25f2_all(l, "fcr");
    w25f2_all(l, "apl");
    w25f2_all(l, "avf");
    w25f2_all(l, "dfd");
    w25f2_all(l, "dvf");
    w25f2_all(l, "ndf");
    w25f2_all(l, "bad");
    w25f2_all(l, "abs");
    w25f2_all(l, "f10");
    w25f2_all(l, "f20");
    w25f2_all(l, "f40");
    w25f2_all(l, "f1k");
    w25f2_all(l, "slf");
    w25f2_all(l, "sfl");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);
    w25f2_pre(l, "all+");
    w25f2_all(l, "sfv");
    w25f2_all(l, "snf");
    w25f2_all(l, "chn");
    w25f2_all(l, "cfw");
    w25f2_all(l, "cfv");
    w25f2_all(l, "dng");
    w25f2_all(l, "dnf");
    w25f2_all(l, "emp");
    w25f2_all(l, "epf");
    w25f2_all(l, "epv");
    w25f2_all(l, "eno");
    w25f2_all(l, "nul");
    w25f2_all(l, "dot");
    w25f2_all(l, "prm");
    w25f2_all(l, "lgc");
    w25f2_all(l, "lgv");
    w25f2_all(l, "rom");
    w25f2_all(l, "cld");
    w25f2_all(l, "cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25f2_park();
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
