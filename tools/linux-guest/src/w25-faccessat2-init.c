/*
 * w25-faccessat2-init.c -- the w25-faccessat2 lane guest persona.
 * A single-process -nostdlib static /init (plus six forked
 * children serving the cwd-touching and uid/gid-dropping legs)
 * that measures the faccessat2(2) door -- x86_64 nr 439, live
 * since kernel 5.8, the FIRST dedicated faccessat2 surface as
 * the measured object in the guest (never called anywhere in
 * the corpus: zero hits in tools/linux-guest/src +
 * vmm_smoke/src + kernel/tests/r01a-host/src -- the integrator
 * grep-verified).
 *
 * faccessat2 is the honest-access door: legacy faccessat(2)
 * (nr 269, 3-arg) cannot express AT_EACCESS or
 * AT_SYMLINK_NOFOLLOW at the syscall level at all (glibc's
 * faccessat() either silently ignores the flags or emulates
 * them via /proc/self/fd + a setresuid dance), so nr 439 is
 * the first door where flags={AT_EACCESS|AT_SYMLINK_NOFOLLOW|
 * AT_EMPTY_PATH} are a kernel contract. The measured surface
 * is the flag-faithfulness taxonomy: effective-vs-real
 * uid/gid access checks (children with ruid/euid split both
 * ways plus a supplementary-groups-cleared group leg),
 * symlink-nofollow on dangling/valid/chain/procfs links, the
 * empty-path fd door (O_PATH fd, dir fd, the AT_FDCWD+"" cwd
 * leg boxed in a sacrificial-scratch child), the flag/mode
 * EINVAL batteries, the dirfd grammar, noexec + EROFS mount
 * legs, and the legacy-contrast pair (nr 269 faccessat never
 * reads a flags register -- stuffing AT_SYMLINK_NOFOLLOW into
 * r10 still follows the link and answers -ENOENT where the
 * honest door answers 0).
 *
 * Rides the lane-local w25-faccessat2-uart.h door over the
 * frozen shared w25-proc-uart.h and emits single-line marks
 * over COM1, read back on the host side by vmm_smoke's census
 * arms. Every counted `w25ft <stage>` mark emits ONLY after
 * its own rc check; aborts go out as `w25ft fail <stage>`
 * (the fail token sits between prefix and stage so a
 * stage-name arm can never alias it); the `w25xz` hush
 * preamble is uncounted; COM1 is written only here (the
 * children report through wait4 exit status or a results
 * pipe, never the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-faccessat2/host-probe.log; 6.8.0-1061-aws, `sudo -n
 * unshare --fork --pid --mount-proc` real-root envelope --
 * the -Urn userns variant was dropped because its sparse
 * "0 0 1" uid_map EINVALs every setresuid to an unmapped
 * uid, and this surface IS the uid/gid taxonomy; probe.c
 * verbatim there). The guest's Alpine 6.6.14-0-virt kallsyms
 * carries __x64_sys_faccessat2 + __x64_sys_faccessat +
 * __x64_sys_access, so the door is LIVE on both families'
 * kernels -- the expected wire is the live column. `gpd`
 * still measures the door first and arms the `w25ft_eno`
 * -ENOSYS fork so the wire stays the honest measured truth
 * on either family (under eno every nr-439 call answers -38;
 * the staging doors -- mkdir/mount/symlink/openat/chown --
 * are unconditional and unaffected).
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   gpd  fa2(FDCWD,"nf",R_OK,0) door detect           -2/-38
 *   msk  umask(000) -- scratch modes land verbatim   0/022 (= rc=18)
 *   mnt  mkdir /w + mount tmpfs                        0/0
 *   dmd  mkdir work + sacrificial-cwd + mount dirs      0
 *   fcr  openat fixtures f/g/z/h/k + links + d2 + fds   0
 *   apl  fa2(FDCWD,"f",R_OK,0) plain access             0
 *   awf  fa2(FDCWD,"f",W_OK,0)                          0
 *   axf  fa2(FDCWD,"f",X_OK,0) 0644 no x bit          -13
 *   fok  fa2(FDCWD,"f",F_OK,0) existence                0
 *   rtf  root on g(0600): F=0 R=0 W=0 X=-13      0/0/0/-13
 *   dfd  fa2(dfd,"f",R_OK,0) dirfd-relative             0
 *   ndf  fa2(ofd_f,"g",R_OK,0) file fd + rel          -20
 *   bad  fa2(9999,"f",R_OK,0)                          -9
 *   abs  fa2(9999,"/w/d/f",R_OK,0) abs ignores fd       0
 *   f20  fa2("f",R_OK,0x200)+fa2("f",R_OK,0x100)      0/0
 *        (EACCESS and NOFOLLOW are legal bits)
 *   f80  fa2(...,0x800)+fa2(...,0x1300)             -22/0
 *   f4x  fa2(0x4)+fa2(0x4000)+fa2(0xffffffff)    -22/-22/-22
 *   mx   fa2("f",8)+("f",0xffff)+("f",7)       -22/-22/-13
 *   sln  fa2("dl",R_OK,0x100) dangling nofollow         0
 *   slf  fa2("dl",R_OK,0)     dangling follow          -2
 *   slp  fa2("dl",W_OK|X_OK|F_OK,0x100) link 0777   0/0/0
 *   slv  fa2("lx",R_OK,0x100)+fa2("l2",R_OK,0x100)    0/0
 *   cfw  fa2("l2",R_OK,0)     chain follow              0
 *   pfl  fa2("/proc/self/fd/1",R_OK,0x100)+follow     0/0
 *   emp  fa2(FDCWD,"",R_OK,0) empty no-EMPTY           -2
 *   epf  fa2(ofd_f,"",R_OK,0x1000)+X_OK              0/-13
 *   epg  fa2(ofd_g,"",R_OK)+fa2(ofd_d,"",W_OK)        0/0
 *   epn  fa2(ofd_f,"f",0x1000)+fa2("dl",0x1100)      -20/0
 *   epc  child: chdir cwd1 + FDCWD+""+EMPTY R|W|X
 *        all 0 -> exit 0 (eno -> 38); wst=0
 *   eac  child A ruid0/euid65534/egid65534, 9 door
 *        verdicts over pipe: 0,-13,0,-13,0,-13,0,-13,0
 *   eb2  child B ruid65534/euid0, 6 verdicts:
 *        -13,0,-13,0,-13,0
 *   nbd  child C nobody, 5 verdicts: -13,0,-13,0,0
 *   lnk  child E nobody link pair, 4 verdicts:
 *        -13,0,0,0
 *   dtr  child F nobody on d2(0700)/f -> wst=13
 *   nul  fa2(FDCWD,NULL,R_OK,0)                       -14
 *   nxe  tmpfs noexec: fa2(nx/x X)=-13 R=0 F=0  -13/0/0
 *   rom  tmpfs ro remount: fa2(ro/rf W)=-30 R=0  -30/0
 *   lgc  faccessat269("dl",R_OK)+stuffed 0x100    -2/-2
 *   lgw  faccessat269("lx",W_OK)+access21("dl")   0/-2
 *   cnt  ledger fa=<nr439 calls> lg=<nr269> ac=<nr21>
 *        ch=<children>
 *   all  presence-list aggregate ok=1 (+ all+)
 *
 * US-ASCII only.
 */

#include "w25-faccessat2-uart.h"

void w25_main(void);

/* Single-threaded save for the six forked children; static
 * arenas keep the stage buffers off the transient stack. */
static struct w25_ln w25ft_ln;
static int w25ft_eno;                  /* -ENOSYS family flag */
static long w25ft_wst;                 /* last wait4 status    */
static int w25ft_pipe[2];              /* child results pipe   */
static long w25ft_v[16];               /* child verdict buffer */
static int w25ft_dfd;                  /* dir fd on /w/d       */
static int w25ft_ofd_f;                /* O_PATH fd on /w/d/f  */
static int w25ft_ofd_g;                /* O_PATH fd on /w/d/g  */
static int w25ft_ofd_d;                /* O_PATH fd on /w/d    */
static unsigned long w25ft_n_fa;       /* nr-439 door calls    */
static unsigned long w25ft_n_lg;       /* nr-269 door calls    */
static unsigned long w25ft_n_ac;       /* nr-21  door calls    */
static unsigned long w25ft_n_ch;       /* forked children      */

static void w25ft_park(void)
{
    for (;;)
        w25_pause();
}

static void w25ft_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ft fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25ft_park();
}

/* Every counted mark lands only after its own verdict.
 * w25ft_head opens the line; the caller appends the stage's
 * fields; w25ft_tail closes with ok= and parks on a miss. */
static void w25ft_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ft ");
    w25_ln_str(l, stage);
}

static void w25ft_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25ft_park();
}

/* The presence-list emission: pre opens the mark, all appends
 * one " <name>" per call so the stage list can span the
 * all + all+ lines without a mega-line. */
static void w25ft_pre(struct w25_ln *l, const char *stage)
{
    w25ft_head(l, stage);
}

static void w25ft_all(struct w25_ln *l, const char *name)
{
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* The measured door (counted) plus the legacy doors and the
 * fixture doors. The children's own calls ride their post-fork
 * copies -- the parent's ledger sees parent calls only. */
static long w25ft_fa2(int dirfd, const char *path,
                      unsigned long mode, unsigned long flags)
{
    w25ft_n_fa++;
    return w25ft_faccessat2(dirfd, path, mode, flags);
}

static long w25ft_lg(int dirfd, const char *path,
                     unsigned long mode)
{
    w25ft_n_lg++;
    return w25ft_faccessat(dirfd, path, mode);
}

static long w25ft_lgf(int dirfd, const char *path,
                      unsigned long mode, unsigned long junk)
{
    w25ft_n_lg++;
    return w25ft_faccessat_junk(dirfd, path, mode, junk);
}

static long w25ft_ac(const char *path, unsigned long mode)
{
    w25ft_n_ac++;
    return w25ft_access(path, mode);
}

static void w25ft_rc(struct w25_ln *l, long rc)
{
    w25_ln_str(l, " rc=");
    w25ft_i64(l, rc);
}

static void w25ft_rc2(struct w25_ln *l, long rc)
{
    w25_ln_str(l, " rc2=");
    w25ft_i64(l, rc);
}

static void w25ft_rc3(struct w25_ln *l, long rc)
{
    w25_ln_str(l, " rc3=");
    w25ft_i64(l, rc);
}

static void w25ft_vk(struct w25_ln *l, const char *key, long v)
{
    w25_ln_str(l, key);
    w25ft_i64(l, v);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute printk
 * to the console, drop the console tty's RX echo -- BEFORE the
 * first counted marker. Identical ordering to the sibling
 * lanes' hush. The initramfs cpio carries the /dev, /proc and
 * /sys mount-point dirs. */
static void w25ft_hush(struct w25_ln *ln)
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

/* Read n longs out of the results pipe a verdict child wrote
 * into w25ft_v. Returns the number of longs decoded. */
static int w25ft_pipe_take(int n)
{
    int got = 0;
    char *p = (char *)w25ft_v;
    long want = (long)n * 8;
    long rd;
    while (want > 0 &&
           (rd = w25_read(w25ft_pipe[0], p, (unsigned long)want)) > 0) {
        p += rd;
        want -= rd;
    }
    got = (int)((p - (char *)w25ft_v) / 8);
    return got;
}

/* The cwd-mutating + privilege-dropping children (report over
 * exit status or the results pipe, never COM1). Each that
 * mutates cwd chdir()s into a fresh sacrificial scratch dir
 * under /w so the cwd leg never touches the parent's cwd --
 * the same discipline that keeps the host probe's scratch
 * dirs sacrificial.
 *
 * epc child: fa2(FDCWD,"",R_OK|W_OK|X_OK,EMPTY) checks its own
 * cwd's inode three ways; all must be 0 on the 0777 scratch
 * dir. Exits 0 on the triple match, errno magnitude on a door
 * refusal (38 under eno), 99 on a split verdict. */
static void w25ft_child_epc(void)
{
    long r1, r2, r3;
    if (w25ft_chdir("/w/cwd1") != 0)
        w25_exit_group(61);
    r1 = w25ft_faccessat2(W25FT_AT_FDCWD, "", W25FT_R_OK,
                          W25FT_AT_EMPTY_PATH);
    if (r1 != 0)
        w25_exit_group((int)(-r1) & 0x3f);
    r2 = w25ft_faccessat2(W25FT_AT_FDCWD, "", W25FT_W_OK,
                          W25FT_AT_EMPTY_PATH);
    r3 = w25ft_faccessat2(W25FT_AT_FDCWD, "", W25FT_X_OK,
                          W25FT_AT_EMPTY_PATH);
    if (r2 == 0 && r3 == 0)
        w25_exit_group(0);
    w25_exit_group(99);
}

/* Shared results-pipe child machinery: the child drops
 * credentials per its persona, runs its door battery into the
 * verdict buffer, writes the longs, exits 0 on a full write. */
static int w25ft_child_send(const long *v, int n)
{
    const char *p = (const char *)v;
    long left = (long)n * 8;
    long wr;
    while (left > 0 &&
           (wr = w25_write(w25ft_pipe[1], p, (unsigned long)left)) > 0) {
        p += wr;
        left -= wr;
    }
    return left == 0;
}

/* eac child: ruid stays 0 (so the real-uid doors see root's
 * answer) while euid/egid drop to 65534 -- the AT_EACCESS split
 * measured both directions. Supplementary groups cleared first
 * (group_info rides the eaccess group check; leaving group 0
 * in the list would leak root-group membership into the
 * verdict). Payload: [ruid euid rgid egid v0..v8]. */
static void w25ft_child_eac(void)
{
    unsigned long ids[6];
    long v[13];
    if (w25ft_setgroups(0, (const void *)0) != 0)
        w25_exit_group(60);
    if (w25ft_setresgid((unsigned long)-1, 65534, (unsigned long)-1) != 0)
        w25_exit_group(61);
    if (w25ft_setresuid((unsigned long)-1, 65534, (unsigned long)-1) != 0)
        w25_exit_group(62);
    if (w25ft_getresuid(&ids[0], &ids[1], &ids[2]) != 0 ||
        w25ft_getresgid(&ids[3], &ids[4], &ids[5]) != 0)
        w25_exit_group(63);
    v[0] = (long)ids[0];
    v[1] = (long)ids[1];
    v[2] = (long)ids[3];
    v[3] = (long)ids[4];
    /* g: root:root 0600 */
    v[4] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_R_OK, 0);
    v[5] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_R_OK,
                            W25FT_AT_EACCESS);
    v[6] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_W_OK, 0);
    v[7] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_W_OK,
                            W25FT_AT_EACCESS);
    /* z: 65534:65534 0660 */
    v[8] = w25ft_faccessat2(W25FT_AT_FDCWD, "z", W25FT_W_OK,
                            W25FT_AT_EACCESS);
    v[9] = w25ft_faccessat2(W25FT_AT_FDCWD, "z", W25FT_X_OK,
                            W25FT_AT_EACCESS);
    /* h: root:65534 0060 (egid member) */
    v[10] = w25ft_faccessat2(W25FT_AT_FDCWD, "h", W25FT_W_OK,
                             W25FT_AT_EACCESS);
    /* k: root:root 0060 (egid NOT member) */
    v[11] = w25ft_faccessat2(W25FT_AT_FDCWD, "k", W25FT_R_OK,
                             W25FT_AT_EACCESS);
    v[12] = w25ft_faccessat2(W25FT_AT_FDCWD, "k", W25FT_R_OK, 0);
    if (!w25ft_child_send(v, 13))
        w25_exit_group(57);
    w25_exit_group(0);
}

/* eb2 child: the REVERSE split -- ruid drops to 65534 while
 * euid stays 0. access (real-uid) sees nobody; eaccess sees
 * root. Payload: [ruid euid v0..v5]. */
static void w25ft_child_eb2(void)
{
    unsigned long ids[3];
    long v[8];
    if (w25ft_setgroups(0, (const void *)0) != 0)
        w25_exit_group(60);
    if (w25ft_setresuid(65534, 0, 0) != 0)
        w25_exit_group(61);
    if (w25ft_getresuid(&ids[0], &ids[1], &ids[2]) != 0)
        w25_exit_group(63);
    v[0] = (long)ids[0];
    v[1] = (long)ids[1];
    v[2] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_R_OK, 0);
    v[3] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_R_OK,
                            W25FT_AT_EACCESS);
    v[4] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_W_OK, 0);
    v[5] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_W_OK,
                            W25FT_AT_EACCESS);
    v[6] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_X_OK,
                            W25FT_AT_EACCESS);
    v[7] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_F_OK, 0);
    if (!w25ft_child_send(v, 8))
        w25_exit_group(57);
    w25_exit_group(0);
}

/* nbd child: full nobody -- ruid=euid=suid=65534, groups
 * cleared. The plain access door's own verdicts.
 * Payload: [v0..v4]. */
static void w25ft_child_nbd(void)
{
    long v[5];
    if (w25ft_setgroups(0, (const void *)0) != 0)
        w25_exit_group(60);
    if (w25ft_setresgid(65534, 65534, 65534) != 0)
        w25_exit_group(61);
    if (w25ft_setresuid(65534, 65534, 65534) != 0)
        w25_exit_group(62);
    v[0] = w25ft_faccessat2(W25FT_AT_FDCWD, "g", W25FT_R_OK, 0);
    v[1] = w25ft_faccessat2(W25FT_AT_FDCWD, "f", W25FT_R_OK, 0);
    v[2] = w25ft_faccessat2(W25FT_AT_FDCWD, "f", W25FT_W_OK, 0);
    v[3] = w25ft_faccessat2(W25FT_AT_FDCWD, "z",
                            W25FT_R_OK | W25FT_W_OK, 0);
    v[4] = w25ft_faccessat2(W25FT_AT_FDCWD, "h", W25FT_W_OK, 0);
    if (!w25ft_child_send(v, 5))
        w25_exit_group(57);
    w25_exit_group(0);
}

/* lnk child: nobody on the link pair -- lx2 -> g(0600 root):
 * follow checks the TARGET (-EACCES), nofollow checks the
 * LINK inode (0777 -> 0). Payload: [v0..v3]. */
static void w25ft_child_lnk(void)
{
    long v[4];
    if (w25ft_setresuid(65534, 65534, 65534) != 0)
        w25_exit_group(62);
    v[0] = w25ft_faccessat2(W25FT_AT_FDCWD, "lx2", W25FT_R_OK, 0);
    v[1] = w25ft_faccessat2(W25FT_AT_FDCWD, "lx2", W25FT_R_OK,
                            W25FT_AT_SYMLINK_NOFOLLOW);
    v[2] = w25ft_faccessat2(W25FT_AT_FDCWD, "lx2", W25FT_W_OK,
                            W25FT_AT_SYMLINK_NOFOLLOW);
    v[3] = w25ft_faccessat2(W25FT_AT_FDCWD, "dl", W25FT_F_OK,
                            W25FT_AT_SYMLINK_NOFOLLOW);
    if (!w25ft_child_send(v, 4))
        w25_exit_group(57);
    w25_exit_group(0);
}

/* dtr child: nobody + the traversal leg -- /w/d2 is 0700 root,
 * so a nobody cannot walk into it: -EACCES (errno 13). Exits
 * the errno magnitude. */
static void w25ft_child_dtr(void)
{
    long r;
    if (w25ft_setgroups(0, (const void *)0) != 0)
        w25_exit_group(60);
    if (w25ft_setresgid(65534, 65534, 65534) != 0)
        w25_exit_group(61);
    if (w25ft_setresuid(65534, 65534, 65534) != 0)
        w25_exit_group(62);
    r = w25ft_faccessat2(W25FT_AT_FDCWD, "/w/d2/f", W25FT_R_OK, 0);
    w25_exit_group((int)(-r) & 0x3f);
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
    struct w25_ln *l = &w25ft_ln;
    long rc, rc2, rc3;
    long self;
    long cp;
    int i;
    int ok;

    w25ft_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0. */
    w25ft_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25ft_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25ft_i64(l, w25_getppid());
    w25ft_tail(l, self == 1);

    /* gpd -- the door smoke: fa2 on a missing path answers
     * -ENOENT on a live kernel, -ENOSYS where nr 439 was never
     * registered (the honesty fork). */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "nf", W25FT_R_OK, 0);
    w25ft_eno = (rc == -(long)W25FT_ENOSYS);
    w25ft_head(l, "gpd");
    w25ft_rc(l, rc);
    w25_ln_str(l, " eno=");
    w25_ln_u32(l, w25ft_eno);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_ENOENT));

    /* msk -- umask(000): fixture modes land verbatim. */
    rc = w25ft_umask(0);
    w25ft_head(l, "msk");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == 0 || rc == 022);

    /* mnt -- the tmpfs scratch: mkdir /w + mount tmpfs on it.
     * The initramfs rootfs is ramfs and writable, but a lane
     * scratch fs keeps every fixture byte inside the lane's
     * own mount. */
    rc = w25ft_mkdir("/w", 0777);
    rc2 = w25ft_mount("tmpfs", "/w", "tmpfs", 0, 0);
    w25ft_head(l, "mnt");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == 0 && rc2 == 0);

    /* dmd -- the work dir + the sacrificial cwd dir + the
     * noexec/ro mount-point dirs + the traversal-denied dir. */
    rc = w25ft_mkdir("/w/d", 0777);
    rc |= w25ft_mkdir("/w/cwd1", 0777);
    rc |= w25ft_mkdir("/w/nx", 0777);
    rc |= w25ft_mkdir("/w/ro", 0777);
    rc |= w25ft_mkdir("/w/d2", 0700);
    w25ft_head(l, "dmd");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == 0);

    /* fcr -- create the fixture set: f 0644 root, g 0600 root,
     * z 0660 uid65534:gid65534, h 0060 root:65534,
     * k 0060 root:root, the traversal target d2/f 0644, and
     * the link taxonomy lx->f, l1->f, l2->l1 (chain),
     * dl->gone (dangling), lx2->g (link to restricted target).
     * Then chdir into /w/d so every relative path resolves
     * there, and open the dir + O_PATH fds the empty-path legs
     * ride. */
    rc = w25ft_openat(W25FT_AT_FDCWD, "/w/d/f",
                      W25FT_O_CREAT | O_RDWR, 0644);
    if (rc >= 0) {
        w25_close((int)rc);
        rc = 0;
    }
    rc |= w25ft_openat(W25FT_AT_FDCWD, "/w/d/g",
                       W25FT_O_CREAT | O_RDWR, 0600) < 0;
    rc |= w25ft_openat(W25FT_AT_FDCWD, "/w/d/z",
                       W25FT_O_CREAT | O_RDWR, 0660) < 0;
    rc |= w25ft_openat(W25FT_AT_FDCWD, "/w/d/h",
                       W25FT_O_CREAT | O_RDWR, 0060) < 0;
    rc |= w25ft_openat(W25FT_AT_FDCWD, "/w/d/k",
                       W25FT_O_CREAT | O_RDWR, 0060) < 0;
    rc |= w25ft_openat(W25FT_AT_FDCWD, "/w/d2/f",
                       W25FT_O_CREAT | O_RDWR, 0644) < 0;
    rc |= w25ft_chown("/w/d/z", 65534, 65534);
    rc |= w25ft_chown("/w/d/h", 0, 65534);
    rc |= w25ft_symlink("f", "/w/d/lx");
    rc |= w25ft_symlink("f", "/w/d/l1");
    rc |= w25ft_symlink("l1", "/w/d/l2");
    rc |= w25ft_symlink("gone", "/w/d/dl");
    rc |= w25ft_symlink("g", "/w/d/lx2");
    rc |= w25ft_chdir("/w/d");
    w25ft_dfd = (int)w25ft_openat(W25FT_AT_FDCWD, "/w/d",
                                  O_RDONLY | W25FT_O_DIRECTORY, 0);
    w25ft_ofd_f = (int)w25ft_openat(W25FT_AT_FDCWD, "/w/d/f",
                                    W25FT_O_PATH, 0);
    w25ft_ofd_g = (int)w25ft_openat(W25FT_AT_FDCWD, "/w/d/g",
                                    W25FT_O_PATH, 0);
    w25ft_ofd_d = (int)w25ft_openat(W25FT_AT_FDCWD, "/w/d",
                                    W25FT_O_PATH, 0);
    if (w25ft_dfd < 0 || w25ft_ofd_f < 0 || w25ft_ofd_g < 0 ||
        w25ft_ofd_d < 0)
        rc = -1;
    w25ft_head(l, "fcr");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == 0);

    /* apl -- the plain read door. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK, 0);
    w25ft_head(l, "apl");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* awf -- the write door on a writable file. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_W_OK, 0);
    w25ft_head(l, "awf");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* axf -- exec on 0644: the x bits miss -> -EACCES. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_X_OK, 0);
    w25ft_head(l, "axf");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_EACCES));

    /* fok -- existence. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_F_OK, 0);
    w25ft_head(l, "fok");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* rtf -- the root row on g (0600, owner root): F/R/W all
     * 0 under CAP_DAC_OVERRIDE; X_OK still -EACCES because a
     * regular file with no x bit set is never executable, even
     * for root. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "g", W25FT_R_OK, 0);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "g", W25FT_W_OK, 0);
    rc3 = w25ft_fa2(W25FT_AT_FDCWD, "g", W25FT_X_OK, 0);
    {
        long rf = w25ft_fa2(W25FT_AT_FDCWD, "g", W25FT_F_OK, 0);
        w25ft_head(l, "rtf");
        w25ft_rc(l, rc);
        w25ft_rc2(l, rc2);
        w25ft_rc3(l, rc3);
        w25ft_vk(l, " rf=", rf);
        w25ft_tail(l, w25ft_eno
                          ? (rc == -(long)W25FT_ENOSYS)
                          : (rc == 0 && rc2 == 0 && rf == 0 &&
                             rc3 == -(long)W25FT_EACCES));
    }

    /* dfd -- dirfd-relative: the open /w/d dir fd + "f". */
    rc = w25ft_fa2(w25ft_dfd, "f", W25FT_R_OK, 0);
    w25ft_head(l, "dfd");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* ndf -- a FILE fd + a relative path is -ENOTDIR. */
    rc = w25ft_fa2(w25ft_ofd_f, "g", W25FT_R_OK, 0);
    w25ft_head(l, "ndf");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_ENOTDIR));

    /* bad -- a garbage fd is -EBADF. */
    rc = w25ft_fa2(9999, "f", W25FT_R_OK, 0);
    w25ft_head(l, "bad");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_EBADF));

    /* abs -- an absolute path ignores the dirfd entirely: the
     * garbage fd is never consulted. */
    rc = w25ft_fa2(9999, "/w/d/f", W25FT_R_OK, 0);
    w25ft_head(l, "abs");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* f20 -- the two flag bits that ARE the door's raison
     * d'etre: AT_EACCESS (0x200) and AT_SYMLINK_NOFOLLOW
     * (0x100) on a regular file both land. (0x200 was -EINVAL
     * on the fchmodat2 door -- on faccessat2 it is legal.) */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK,
                   W25FT_AT_EACCESS);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK,
                    W25FT_AT_SYMLINK_NOFOLLOW);
    w25ft_head(l, "f20");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* f80 -- AT_NO_AUTOMOUNT (0x800) is NOT a legal faccessat2
     * bit (it lives on the stat/openat family) -> -EINVAL; the
     * all-legal combo 0x1300 (EACCESS|NOFOLLOW|EMPTY_PATH)
     * lands. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK,
                   W25FT_AT_NO_AUTOMOUNT);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK, 0x1300);
    w25ft_head(l, "f80");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_EINVAL) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* f4x -- the invalid-flag battery: 0x4, 0x4000 and the
     * full mask all refuse -EINVAL before the walk. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK, 0x4);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK, 0x4000);
    rc3 = w25ft_fa2(W25FT_AT_FDCWD, "f", W25FT_R_OK, 0xffffffffUL);
    w25ft_head(l, "f4x");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_rc3(l, rc3);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_EINVAL) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EINVAL) &&
                    rc3 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EINVAL));

    /* mx -- the mode battery: mode must be a subset of
     * R_OK|W_OK|X_OK (<=7); 8 and 0xffff are -EINVAL, while
     * mode=7 (RWX) is a legal mask that lands the x miss on
     * 0644 -> -EACCES. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "f", 8, 0);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "f", 0xffff, 0);
    rc3 = w25ft_fa2(W25FT_AT_FDCWD, "f", 7, 0);
    w25ft_head(l, "mx");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_rc3(l, rc3);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_EINVAL) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EINVAL) &&
                    rc3 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EACCES));

    /* sln -- the NOFOLLOW verdict on a DANGLING link: the
     * check runs on the link inode itself (symlinks read
     * 0777) so R_OK on the link is 0 even though its target
     * does not exist. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "dl", W25FT_R_OK,
                   W25FT_AT_SYMLINK_NOFOLLOW);
    w25ft_head(l, "sln");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* slf -- the follow door on the same dangling link is
     * -ENOENT (the target lookup fails at the end of the
     * walk). The 0 vs -2 split IS the flag-faithfulness
     * measurement. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "dl", W25FT_R_OK, 0);
    w25ft_head(l, "slf");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_ENOENT));

    /* slp -- the link inode's full row: R/W/X/F all 0 under
     * NOFOLLOW (symlinks are 0777 to everyone). */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "dl", W25FT_W_OK,
                   W25FT_AT_SYMLINK_NOFOLLOW);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "dl", W25FT_X_OK,
                    W25FT_AT_SYMLINK_NOFOLLOW);
    rc3 = w25ft_fa2(W25FT_AT_FDCWD, "dl", W25FT_F_OK,
                    W25FT_AT_SYMLINK_NOFOLLOW);
    w25ft_head(l, "slp");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_rc3(l, rc3);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc3 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* slv -- valid link + chain head under NOFOLLOW: both
     * answer on the link inode. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "lx", W25FT_R_OK,
                   W25FT_AT_SYMLINK_NOFOLLOW);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "l2", W25FT_R_OK,
                    W25FT_AT_SYMLINK_NOFOLLOW);
    w25ft_head(l, "slv");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* cfw -- following the chain resolves to the target f. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "l2", W25FT_R_OK, 0);
    w25ft_head(l, "cfw");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* pfl -- a procfs magic link under NOFOLLOW answers on
     * the link; follow resolves it. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "/proc/self/fd/1", W25FT_R_OK,
                   W25FT_AT_SYMLINK_NOFOLLOW);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "/proc/self/fd/1", W25FT_R_OK,
                    0);
    w25ft_head(l, "pfl");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* emp -- "" without AT_EMPTY_PATH is -ENOENT. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, "", W25FT_R_OK, 0);
    w25ft_head(l, "emp");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_ENOENT));

    /* epf -- O_PATH fd + "" + EMPTY_PATH checks the fd's
     * inode: R_OK lands, X_OK on 0644 misses. */
    rc = w25ft_fa2(w25ft_ofd_f, "", W25FT_R_OK,
                   W25FT_AT_EMPTY_PATH);
    rc2 = w25ft_fa2(w25ft_ofd_f, "", W25FT_X_OK,
                    W25FT_AT_EMPTY_PATH);
    w25ft_head(l, "epf");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EACCES));

    /* epg -- O_PATH on g (0600 root) + O_PATH dir fd + "":
     * root sees both. */
    rc = w25ft_fa2(w25ft_ofd_g, "", W25FT_R_OK,
                   W25FT_AT_EMPTY_PATH);
    rc2 = w25ft_fa2(w25ft_ofd_d, "", W25FT_W_OK,
                    W25FT_AT_EMPTY_PATH);
    w25ft_head(l, "epg");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS : 0) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* epn -- EMPTY_PATH does not rescue a NON-empty path: a
     * file fd + relative path is still -ENOTDIR; and the
     * NOFOLLOW|EMPTY combo on a non-empty dangling path keeps
     * the nofollow verdict. */
    rc = w25ft_fa2(w25ft_ofd_f, "f", W25FT_R_OK,
                   W25FT_AT_EMPTY_PATH);
    rc2 = w25ft_fa2(W25FT_AT_FDCWD, "dl", W25FT_R_OK,
                    W25FT_AT_SYMLINK_NOFOLLOW |
                    W25FT_AT_EMPTY_PATH);
    w25ft_head(l, "epn");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_ENOTDIR) &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* epc -- the CWD leg, boxed inside a forked child parked
     * in sacrificial /w/cwd1: AT_FDCWD+""+AT_EMPTY_PATH checks
     * the CALLER's cwd inode (the shape that chmodded /tmp on
     * a prior lane's box; access-only here but kept boxed).
     * wst = 0 on the all-three match; under eno the child's
     * first call refuses and it exits 38. */
    cp = w25_fork();
    if (cp == 0)
        w25ft_child_epc();
    w25ft_n_ch++;
    w25_wait4(cp, (int *)&w25ft_wst, 0);
    {
        long wst = (w25ft_wst >> 8) & 0xff;
        w25ft_head(l, "epc");
        w25_ln_str(l, " wst=");
        w25ft_i64(l, wst);
        w25ft_tail(l, cp > 0 &&
                      wst == (w25ft_eno ? (long)W25FT_ENOSYS : 0));
    }

    /* eac -- the AT_EACCESS split, direction A: the child's
     * ruid stays 0 (real-uid doors see root's verdicts) while
     * euid/egid drop to 65534. Nine verdicts ride the pipe:
     * [ruid euid rgid egid g:R0 g:Re g:W0 g:We z:We z:Xe
     *  h:We k:Re k:R0] = 0,65534,0,65534 then
     *  0,-13,0,-13,0,-13,0,-13,0. */
    if (w25_pipe(w25ft_pipe) != 0)
        w25ft_fail(l, "eac");
    cp = w25_fork();
    if (cp == 0)
        w25ft_child_eac();
    w25ft_n_ch++;
    w25_close(w25ft_pipe[1]);
    i = w25ft_pipe_take(13);
    w25_close(w25ft_pipe[0]);
    w25_wait4(cp, (int *)&w25ft_wst, 0);
    {
        static const long exp[9] = { 0, -13, 0, -13, 0, -13, 0,
                                     -13, 0 };
        long wst = (w25ft_wst >> 8) & 0xff;
        ok = (i == 13) && wst == 0;
        if (!w25ft_eno)
            ok = ok && w25ft_v[0] == 0 && w25ft_v[1] == 65534 &&
                 w25ft_v[2] == 0 && w25ft_v[3] == 65534;
        w25ft_head(l, "eac");
        w25ft_vk(l, " ru=", w25ft_v[0]);
        w25ft_vk(l, " eu=", w25ft_v[1]);
        w25ft_vk(l, " rg=", w25ft_v[2]);
        w25ft_vk(l, " eg=", w25ft_v[3]);
        for (i = 0; i < 9; i++) {
            char key[5] = " v0=";
            key[2] = (char)('0' + i);
            w25ft_vk(l, key, w25ft_v[4 + i]);
            if (!w25ft_eno && w25ft_v[4 + i] != exp[i])
                ok = 0;
            if (w25ft_eno && w25ft_v[4 + i] != -(long)W25FT_ENOSYS)
                ok = 0;
        }
        w25ft_tail(l, ok);
    }

    /* eb2 -- direction B: ruid drops to 65534, euid stays 0.
     * access sees nobody; eaccess sees root.
     * [ruid euid g:R0 g:Re g:W0 g:We g:Xe g:F0] =
     *  65534,0 then -13,0,-13,0,-13,0. */
    if (w25_pipe(w25ft_pipe) != 0)
        w25ft_fail(l, "eb2");
    cp = w25_fork();
    if (cp == 0)
        w25ft_child_eb2();
    w25ft_n_ch++;
    w25_close(w25ft_pipe[1]);
    i = w25ft_pipe_take(8);
    w25_close(w25ft_pipe[0]);
    w25_wait4(cp, (int *)&w25ft_wst, 0);
    {
        static const long exp[6] = { -13, 0, -13, 0, -13, 0 };
        long wst = (w25ft_wst >> 8) & 0xff;
        ok = (i == 8) && wst == 0;
        if (!w25ft_eno)
            ok = ok && w25ft_v[0] == 65534 && w25ft_v[1] == 0;
        w25ft_head(l, "eb2");
        w25ft_vk(l, " ru=", w25ft_v[0]);
        w25ft_vk(l, " eu=", w25ft_v[1]);
        for (i = 0; i < 6; i++) {
            char key[5] = " v0=";
            key[2] = (char)('0' + i);
            w25ft_vk(l, key, w25ft_v[2 + i]);
            if (!w25ft_eno && w25ft_v[2 + i] != exp[i])
                ok = 0;
            if (w25ft_eno && w25ft_v[2 + i] != -(long)W25FT_ENOSYS)
                ok = 0;
        }
        w25ft_tail(l, ok);
    }

    /* nbd -- the full-nobody row: r/e/s all 65534, groups
     * cleared. g(R)=-13, f(R)=0, f(W)=-13, z(RW)=0 owner,
     * h(W)=0 member: -13,0,-13,0,0. */
    if (w25_pipe(w25ft_pipe) != 0)
        w25ft_fail(l, "nbd");
    cp = w25_fork();
    if (cp == 0)
        w25ft_child_nbd();
    w25ft_n_ch++;
    w25_close(w25ft_pipe[1]);
    i = w25ft_pipe_take(5);
    w25_close(w25ft_pipe[0]);
    w25_wait4(cp, (int *)&w25ft_wst, 0);
    {
        static const long exp[5] = { -13, 0, -13, 0, 0 };
        long wst = (w25ft_wst >> 8) & 0xff;
        ok = (i == 5) && wst == 0;
        w25ft_head(l, "nbd");
        for (i = 0; i < 5; i++) {
            char key[5] = " v0=";
            key[2] = (char)('0' + i);
            w25ft_vk(l, key, w25ft_v[i]);
            if (!w25ft_eno && w25ft_v[i] != exp[i])
                ok = 0;
            if (w25ft_eno && w25ft_v[i] != -(long)W25FT_ENOSYS)
                ok = 0;
        }
        w25ft_tail(l, ok);
    }

    /* lnk -- nobody on the link pair: lx2 -> g(0600 root).
     * Follow checks the TARGET (-13), nofollow checks the
     * LINK inode (0777 -> 0): -13,0,0,0. */
    if (w25_pipe(w25ft_pipe) != 0)
        w25ft_fail(l, "lnk");
    cp = w25_fork();
    if (cp == 0)
        w25ft_child_lnk();
    w25ft_n_ch++;
    w25_close(w25ft_pipe[1]);
    i = w25ft_pipe_take(4);
    w25_close(w25ft_pipe[0]);
    w25_wait4(cp, (int *)&w25ft_wst, 0);
    {
        static const long exp[4] = { -13, 0, 0, 0 };
        long wst = (w25ft_wst >> 8) & 0xff;
        ok = (i == 4) && wst == 0;
        w25ft_head(l, "lnk");
        for (i = 0; i < 4; i++) {
            char key[5] = " v0=";
            key[2] = (char)('0' + i);
            w25ft_vk(l, key, w25ft_v[i]);
            if (!w25ft_eno && w25ft_v[i] != exp[i])
                ok = 0;
            if (w25ft_eno && w25ft_v[i] != -(long)W25FT_ENOSYS)
                ok = 0;
        }
        w25ft_tail(l, ok);
    }

    /* dtr -- the traversal leg: nobody cannot walk into a
     * 0700 dir -> -EACCES on the file inside (wst=13). */
    cp = w25_fork();
    if (cp == 0)
        w25ft_child_dtr();
    w25ft_n_ch++;
    w25_wait4(cp, (int *)&w25ft_wst, 0);
    {
        long wst = (w25ft_wst >> 8) & 0xff;
        w25ft_head(l, "dtr");
        w25_ln_str(l, " wst=");
        w25ft_i64(l, wst);
        w25ft_tail(l, cp > 0 &&
                      wst == (w25ft_eno ? (long)W25FT_ENOSYS
                                        : (long)W25FT_EACCES));
    }

    /* nul -- a NULL path pointer is -EFAULT. */
    rc = w25ft_fa2(W25FT_AT_FDCWD, (const char *)0, W25FT_R_OK,
                   0);
    w25ft_head(l, "nul");
    w25ft_rc(l, rc);
    w25ft_tail(l, rc == (w25ft_eno ? -(long)W25FT_ENOSYS
                                   : -(long)W25FT_EFAULT));

    /* nxe -- the noexec mount leg: a 0755 file on a tmpfs
     * mounted MS_NOEXEC answers -EACCES for X_OK (the door
     * checks path_noexec before the permission walk) while
     * R_OK and F_OK stay fine. */
    rc = w25ft_mount("tmpfs", "/w/nx", "tmpfs",
                     W25FT_MS_NOEXEC, 0);
    if (rc == 0) {
        rc = w25ft_openat(W25FT_AT_FDCWD, "/w/nx/x",
                          W25FT_O_CREAT | O_RDWR, 0755);
        if (rc >= 0) {
            w25_close((int)rc);
            rc = 0;
        }
    }
    rc2 = (rc == 0) ? w25ft_fa2(W25FT_AT_FDCWD, "/w/nx/x",
                                W25FT_X_OK, 0)
                    : -90;
    rc3 = (rc == 0) ? w25ft_fa2(W25FT_AT_FDCWD, "/w/nx/x",
                                W25FT_R_OK, 0)
                    : -90;
    w25ft_head(l, "nxe");
    w25ft_rc(l, rc2);
    w25ft_rc2(l, rc3);
    w25ft_tail(l, rc == 0 &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EACCES) &&
                    rc3 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* rom -- the EROFS leg: tmpfs mounted rw, file created,
     * remounted MS_RDONLY|MS_REMOUNT; W_OK then answers -EROFS
     * (access DOES see the ro mount for a write check) while
     * R_OK stays 0. */
    rc = w25ft_mount("tmpfs", "/w/ro", "tmpfs", 0, 0);
    if (rc == 0) {
        rc = w25ft_openat(W25FT_AT_FDCWD, "/w/ro/rf",
                          W25FT_O_CREAT | O_RDWR, 0644);
        if (rc >= 0) {
            w25_close((int)rc);
            rc = 0;
        }
        if (rc == 0)
            rc = w25ft_mount("tmpfs", "/w/ro", "tmpfs",
                             W25FT_MS_RDONLY | W25FT_MS_REMOUNT,
                             0);
    }
    rc2 = (rc == 0) ? w25ft_fa2(W25FT_AT_FDCWD, "/w/ro/rf",
                                W25FT_W_OK, 0)
                    : -90;
    rc3 = (rc == 0) ? w25ft_fa2(W25FT_AT_FDCWD, "/w/ro/rf",
                                W25FT_R_OK, 0)
                    : -90;
    w25ft_head(l, "rom");
    w25ft_rc(l, rc2);
    w25ft_rc2(l, rc3);
    w25ft_tail(l, rc == 0 &&
                    rc2 == (w25ft_eno ? -(long)W25FT_ENOSYS
                                      : -(long)W25FT_EROFS) &&
                    rc3 == (w25ft_eno ? -(long)W25FT_ENOSYS : 0));

    /* lgc -- the legacy 3-arg door (nr 269): the follow check
     * on the dangling link is -ENOENT, and a stuffed
     * AT_SYMLINK_NOFOLLOW in r10 is never read -- the same
     * -ENOENT where the honest 0x100 flag answered 0. That
     * silent drop is the contract nr 439 exists to fix. */
    rc = w25ft_lg(W25FT_AT_FDCWD, "dl", W25FT_R_OK);
    rc2 = w25ft_lgf(W25FT_AT_FDCWD, "dl", W25FT_R_OK,
                    W25FT_AT_SYMLINK_NOFOLLOW);
    w25ft_head(l, "lgc");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == -(long)W25FT_ENOENT &&
                    rc2 == -(long)W25FT_ENOENT);

    /* lgw -- the rest of the legacy surface: follow on the
     * valid link sees the target (W_OK on 0644 = 0) and
     * access(21), the FDCWD-only door, answers the same -2 on
     * the dangling link. */
    rc = w25ft_lg(W25FT_AT_FDCWD, "lx", W25FT_W_OK);
    rc2 = w25ft_ac("dl", W25FT_R_OK);
    w25ft_head(l, "lgw");
    w25ft_rc(l, rc);
    w25ft_rc2(l, rc2);
    w25ft_tail(l, rc == 0 && rc2 == -(long)W25FT_ENOENT);

    /* cnt -- the door-call ledger + the children count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ft cnt fa=");
    w25_ln_u32(l, w25ft_n_fa);
    w25_ln_str(l, " lg=");
    w25_ln_u32(l, w25ft_n_lg);
    w25_ln_str(l, " ac=");
    w25_ln_u32(l, w25ft_n_ac);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25ft_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all / all+ -- the presence-list aggregate across two
     * lines; the '+' terminator byte can never alias the
     * `all` stage name in the census arm. */
    w25ft_pre(l, "all");
    w25ft_all(l, "ini");
    w25ft_all(l, "gpd");
    w25ft_all(l, "msk");
    w25ft_all(l, "mnt");
    w25ft_all(l, "dmd");
    w25ft_all(l, "fcr");
    w25ft_all(l, "apl");
    w25ft_all(l, "awf");
    w25ft_all(l, "axf");
    w25ft_all(l, "fok");
    w25ft_all(l, "rtf");
    w25ft_all(l, "dfd");
    w25ft_all(l, "ndf");
    w25ft_all(l, "bad");
    w25ft_all(l, "abs");
    w25ft_all(l, "f20");
    w25ft_all(l, "f80");
    w25ft_all(l, "f4x");
    w25ft_all(l, "mx");
    w25ft_all(l, "sln");
    w25ft_all(l, "slf");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);
    w25ft_pre(l, "all+");
    w25ft_all(l, "slp");
    w25ft_all(l, "slv");
    w25ft_all(l, "cfw");
    w25ft_all(l, "pfl");
    w25ft_all(l, "emp");
    w25ft_all(l, "epf");
    w25ft_all(l, "epg");
    w25ft_all(l, "epn");
    w25ft_all(l, "epc");
    w25ft_all(l, "eac");
    w25ft_all(l, "eb2");
    w25ft_all(l, "nbd");
    w25ft_all(l, "lnk");
    w25ft_all(l, "dtr");
    w25ft_all(l, "nul");
    w25ft_all(l, "nxe");
    w25ft_all(l, "rom");
    w25ft_all(l, "lgc");
    w25ft_all(l, "lgw");
    w25ft_all(l, "cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25ft_park();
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
