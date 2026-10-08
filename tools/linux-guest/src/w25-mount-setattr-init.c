/* w25-mount-setattr-init -- the guest-side driver for the
 * w25-mount-setattr lane: the FIRST dedicated
 * mount_setattr(2) surface (x86_64 nr 442, live since linux
 * 5.12) exercised end-to-end in the guest. Runs as /init
 * inside the packed cpio -- a tiny -nostdlib static persona
 * (the w25 family precedent: the radix-12 payload budget
 * rules glibc statics out).
 *
 * mount_setattr(2) mutates a mount's attribute set through a
 * 32-byte uapi struct {attr_set, attr_clr, propagation,
 * userns_fd}; the sibling lane w25-mount-api minted mounts
 * via fsopen/fsconfig/fsmount/move_mount/open_tree but never
 * called the attr arm. The leg, inside a PRIVATE mount
 * namespace (unshare(CLONE_NEWNS) + MS_PRIVATE/MS_REC on /
 * before the first mutating call -- the box-killer fence):
 *
 *   door: real attr + fd=-1 -> -EBADF; the all-zero attr is
 *     the kernel nop early-return (0 even on a bad fd --
 *     measured host-side, emitted verbatim)
 *   mint: fsopen(tmpfs) + size=4m + CMD_CREATE + fsmount +
 *     move_mount onto /w25sa-tgt (the w25-mount-api chain);
 *     write+statfs(TMPFS_MAGIC, f_blocks=1024)+read proof
 *   attr_set/attr_clr transitions, each read back through
 *     statfs f_flags: RDONLY set (write -> -EROFS) + clr;
 *     NOSUID|NODEV|NOEXEC|NODIRATIME set + clr; set+clr of
 *     the same bit in one call -> net SET (set wins)
 *   the _ATIME enum (mask 0x70, one value only, must be
 *     claimed in attr_clr): NOATIME -> f_flags 0x400, then
 *     STRICTATIME, then RELATIME back; the refusal family --
 *     bare atime in attr_set without the mask in attr_clr ->
 *     -EINVAL, partial mask -> -EINVAL, two values -> -EINVAL
 *   unknown bits in attr_set and attr_clr -> -EINVAL each
 *   MOUNT_ATTR_IDMAP in attr_clr -> -EINVAL (set-only field)
 *   propagation enum: MS_PRIVATE/MS_SHARED/MS_SLAVE/
 *     MS_UNBINDABLE all land 0 on an attached mount (a real
 *     ns mutation, reverted); MS_BIND / MS_REMOUNT / two
 *     propagation bits -> -EINVAL verbatim; propagation +
 *     attr_set in one call -> both land
 *   flags: unknown bit -> -EINVAL; AT_NO_AUTOMOUNT /
 *     AT_SYMLINK_NOFOLLOW / the all-four combo -> 0
 *   symlink: follow -> 0 (lands on the target mount);
 *     AT_SYMLINK_NOFOLLOW on the link itself -> -EINVAL
 *   size: 0/8/31 -> -EINVAL; 32 -> 0; 64 with a zero tail ->
 *     0 (copy_struct_from_user zero-pad); 64 nonzero tail and
 *     >PAGE_SIZE -> -E2BIG; bad pointer -> -EFAULT
 *   path/fd grammar: fd=-9999 -> -EBADF; ENOENT; empty path
 *     without AT_EMPTY_PATH -> -ENOENT; NULL -> -EFAULT;
 *     dirfd + "" + AT_EMPTY_PATH -> 0; a path that is not a
 *     mountpoint -> -EINVAL; a regular file -> -EINVAL
 *   detached mount (fsmount fd, never attached): RDONLY
 *     set+clr and MS_SHARED land 0 -- the detached arm of
 *     do_mount_setattr
 *   idmap: a forked child's unshare(CLONE_NEWUSER) userns fd
 *     + MOUNT_ATTR_IDMAP on the detached mount -> 0; a second
 *     IDMAP on the already-idmapped mount -> -EPERM;
 *     userns_fd grammar -- >INT_MAX -> -EINVAL, a bad fd ->
 *     -EBADF, a non-userns fd -> -EINVAL, the init userns ->
 *     -EPERM; IDMAP on the ATTACHED mount -> -EINVAL (the
 *     anon-ns rule, verbatim)
 *   MOUNT_ATTR_NOSYMFOLLOW set -> 0 (6.6 uapi bit 0x200000)
 *   AT_RECURSIVE: a second tmpfs minted under the first;
 *     recursive set lands on BOTH mounts' f_flags; the
 *     non-recursive set touches only the top one
 *   privilege envelope: a setuid(65534) child's setattr ->
 *     -EPERM carried back through wait4
 *   teardown: umount2 both attach points, post-umount stat
 *     -> -ENOENT; cnt ledger sa=/st=/rf=/mt=/ch=; all/all+
 *     presence list
 *
 * Emit discipline is the w25 family discipline: COM1-raw
 * ONLY, whole-line emits, printk muted + tty echo off before
 * the first counted mark, hush marks under the uncounted
 * `w25sq` prefix. Every stage mark carries its verbatim
 * rc's -- the leg-side census parses the same wire the
 * reader sees. A stage that never ran leaves its census
 * field at 0. The `w25sb fail <stage>` line + park is the
 * honest bound: a mint door that refuses (-ENOSYS/-EPERM/
 * -ENODEV) lands one mark and stops, so the census reads
 * zero on every later stage.
 *
 * US-ASCII only.
 */
#include "w25-mount-setattr-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the two forked
 * children (userns + priv legs); static arenas keep the
 * stage buffers (mount_attr/statfs/stat blocks, pipe state,
 * wait status) off the transient stack. */
static struct w25_ln w25sb_ln;
static int w25sb_eno;                    /* -ENOSYS door flag */
static struct w25sb_attr w25sb_a;        /* attr scratch     */
static struct w25sb_statfs w25sb_sf;     /* statfs scratch   */
static struct w25sb_stat w25sb_st;       /* stat scratch     */
static long w25sb_wst;                   /* last wait4 stat  */
static unsigned long w25sb_n_sa;         /* nr-442 doors     */
static unsigned long w25sb_n_st;         /*   rc == 0        */
static unsigned long w25sb_n_rf;         /*   rc < 0         */
static unsigned long w25sb_n_mt;         /* mint doors       */
static unsigned long w25sb_n_ch;         /* child checks     */

static void w25sb_park(void)
{
    for (;;)
        w25_pause();
}

/* A mint door that refuses lands ONE bound mark and parks:
 * the census then reads the emitted stage and zero on every
 * stage after it. */
static void w25sb_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25sb fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25sb_park();
}

/* Every counted mark lands only after its own verdict.
 * w25sb_head opens the line; the caller appends the stage's
 * fields; w25sb_tail closes with ok= and parks on a miss. */
static void w25sb_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25sb ");
    w25_ln_str(l, stage);
}

static void w25sb_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25sb_fail(l, "tail");
}

static void w25sb_rc(struct w25_ln *l, const char *tag, long v)
{
    w25_ln_str(l, tag);
    w25sb_i64(l, v);
}

/* The measured door (counted) with the rc-side ledger split
 * -- ok (rc==0) vs refusal (rc<0). The forked child's own
 * call rides its post-fork copy, so the parent's ledger sees
 * parent calls only. */
static long w25sb_do(long dfd, const char *path,
                     unsigned long flags,
                     const struct w25sb_attr *a,
                     unsigned long size)
{
    long rc;
    w25sb_n_sa++;
    rc = w25sb_setattr(dfd, path, flags, a, size);
    if (rc == 0)
        w25sb_n_st++;
    else if (rc < 0)
        w25sb_n_rf++;
    return rc;
}

/* An attr block pre-armed with attr_set=NOSUID -- the "real
 * attr" the grammar/size legs carry so a door answer is a
 * door answer, not the kernel's all-zero nop early-return. */
static void w25sb_real_attr(struct w25sb_attr *a)
{
    a->attr_set = W25SA_ATTR_NOSUID;
    a->attr_clr = 0;
    a->propagation = 0;
    a->userns_fd = 0;
}

static void w25sb_zero_attr(struct w25sb_attr *a)
{
    a->attr_set = 0;
    a->attr_clr = 0;
    a->propagation = 0;
    a->userns_fd = 0;
}

static void w25sb_mt(void) { w25sb_n_mt++; }

/* statfs on the target -- the f_flags readback each
 * transition is judged by. Returns the raw f_flags. */
static long w25sb_flags_of(const char *path)
{
    long rc = w25sb_statfs(path, &w25sb_sf);
    if (rc != 0)
        return -1000000 + rc; /* impossible value, flagged */
    return (long)w25sb_sf.f_flags;
}

/* `w25sq` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to
 * the sibling lanes' hush; the marks emit under the
 * uncounted `w25sq` prefix so a garbled byte can never bend
 * the leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. The initramfs cpio
 * carries the /dev, /proc, /sys mount-point dirs. */
static void w25sb_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;
    w25sb_n_mt += 3;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25sq printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25sq echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25sq echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25sq mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* _start's C receiver: no argv branch -- this persona has
 * no exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25sb_ln;
    struct w25sb_attr *a = &w25sb_a;
    long rc, r2, r3, r4, fl, self;
    long fsfd, mfd, mfd2, dfd, ufd, cp, fd;
    long sub_fsfd, sub_mfd;
    char c = 'x';
    char pbuf[64];
    int w25sb_p2c[2]; /* parent writes: release the child */

    w25sb_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    w25sb_head(l, "ini");
    w25sb_rc(l, " pid=", self);
    w25sb_rc(l, " ppid=", w25_getppid());
    w25sb_tail(l, self == 1);

    /* uns -- the private mountns fence BEFORE the first
     * mutating call: unshare(CLONE_NEWNS) then
     * MS_PRIVATE|MS_REC over "/" so nothing below can
     * propagate out. */
    rc = w25sb_unshare(W25SA_CLONE_NEWNS);
    w25sb_mt();
    r2 = w25_mount("none", "/", (void *)0,
                   W25SA_MS_PRIVATE | W25SA_MS_REC);
    w25sb_head(l, "uns");
    w25sb_rc(l, " us=", rc);
    w25sb_rc(l, " pv=", r2);
    w25sb_tail(l, rc == 0 && r2 == 0);

    /* dir -- the fixture: /w25sa-tgt (attach point) and
     * /w25sa-sc (scratch: the symlink + the regular file).
     * The sub-mount's attach dir is made LATER, on the
     * mounted tmpfs -- a dir made now would be shadowed by
     * the mount. */
    rc = w25sb_mkdir("/w25sa-tgt", 0755);
    r2 = w25sb_mkdir("/w25sa-sc", 0755);
    r4 = w25sb_symlink("/w25sa-tgt", "/w25sa-sc/link");
    fd = w25_open("/w25sa-sc/file", O_WRONLY | W25SA_O_CREAT,
                  0644);
    if (fd >= 0) {
        w25_write((int)fd, "x", 1);
        w25_close((int)fd);
    }
    w25sb_head(l, "dir");
    w25sb_rc(l, " t=", rc);
    w25sb_rc(l, " s=", r2);
    w25sb_rc(l, " l=", r4);
    w25sb_rc(l, " f=", fd);
    w25sb_tail(l, rc == 0 && r2 == 0 && r4 == 0 && fd >= 0);

    /* dck -- the nr-442 door itself: a REAL attr (NOSUID)
     * aimed at fd=-1 must read -EBADF; -ENOSYS means the
     * door is absent and every later leg's expectation flips
     * to it. */
    w25sb_real_attr(a);
    rc = w25sb_do(-1, "", W25SA_AT_EMPTY_PATH, a, 32);
    if (rc == -(long)W25SA_ENOSYS)
        w25sb_eno = 1;
    w25sb_head(l, "dck");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " eno=", w25sb_eno);
    w25sb_tail(l, w25sb_eno ? rc == -38 : rc == -9);

    /* mnt -- the measured object: mint tmpfs via the new
     * mount API (fsopen + size=4m + CMD_CREATE + fsmount);
     * bound honestly if any door refuses. */
    w25sb_n_mt += 4;
    fsfd = w25sb_fsopen("tmpfs", W25SA_FSOPEN_CLOEXEC);
    rc = fsfd;
    r2 = -9999;
    r3 = -9999;
    if (fsfd >= 0) {
        r2 = w25sb_fsconfig(fsfd, W25SA_FSCONFIG_SET_STRING,
                            "size", "4m", 0);
        r3 = w25sb_fsconfig(fsfd, W25SA_FSCONFIG_CMD_CREATE,
                            0, 0, 0);
        mfd = w25sb_fsmount(fsfd, W25SA_FSMOUNT_CLOEXEC, 0);
        w25_close((int)fsfd);
    } else {
        mfd = fsfd;
    }
    w25sb_head(l, "mnt");
    w25sb_rc(l, " fso=", rc);
    w25sb_rc(l, " cfg=", r2);
    w25sb_rc(l, " cre=", r3);
    w25sb_rc(l, " fsm=", mfd);
    w25sb_tail(l, fsfd >= 0 && r2 == 0 && r3 == 0 &&
               mfd >= 0);

    /* att -- move_mount attaches the detached mount onto the
     * fixture dir. */
    w25sb_mt();
    rc = w25sb_move_mount(mfd, "", W25SA_AT_FDCWD,
                          "/w25sa-tgt",
                          W25SA_MOVE_MOUNT_F_EMPTY_PATH);
    w25_close((int)mfd);
    w25sb_head(l, "att");
    w25sb_rc(l, " mov=", rc);
    w25sb_tail(l, rc == 0);

    /* rw -- the mount is REAL: write+read probe.txt and
     * statfs carries TMPFS_MAGIC + f_blocks=1024 (the 4m
     * config verbatim). */
    fd = w25_open("/w25sa-tgt/probe.txt",
                  O_WRONLY | W25SA_O_CREAT, 0644);
    rc = fd;
    r2 = 0;
    if (fd >= 0) {
        r2 = w25_write((int)fd, "veridian-w25sa", 14);
        w25_close((int)fd);
    }
    r3 = w25sb_statfs("/w25sa-tgt", &w25sb_sf);
    w25sb_head(l, "rw");
    w25sb_rc(l, " op=", rc);
    w25sb_rc(l, " wr=", r2);
    w25sb_rc(l, " fs=", r3);
    w25sb_rc(l, " typ=", (long)w25sb_sf.f_type);
    w25sb_rc(l, " blk=", (long)w25sb_sf.f_blocks);
    w25sb_tail(l, fd >= 0 && r2 == 14 && r3 == 0 &&
               (unsigned long)w25sb_sf.f_type ==
                   W25SA_TMPFS_MAGIC &&
               w25sb_sf.f_blocks == 1024);

    /* sro -- RDONLY set: fl picks up bit0, a write into the
     * mount answers -EROFS. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_RDONLY;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    fd = w25_open("/w25sa-tgt/wr2", O_WRONLY | W25SA_O_CREAT,
                  0644);
    if (fd >= 0)
        w25_close((int)fd);
    w25sb_head(l, "sro");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_rc(l, " wr=", fd);
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 && (fl & 1) && fd == -30));

    /* cro -- RDONLY cleared: bit0 drops, writes land. */
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR_RDONLY;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    fd = w25_open("/w25sa-tgt/wr2", O_WRONLY | W25SA_O_CREAT,
                  0644);
    if (fd >= 0)
        w25_close((int)fd);
    w25sb_head(l, "cro");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_rc(l, " wr=", fd);
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 && !(fl & 1) && fd >= 0));

    /* sfl -- the flag family: NOSUID|NODEV|NOEXEC|
     * NODIRATIME all land in one call; cfl clears them. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOSUID | W25SA_ATTR_NODEV |
                  W25SA_ATTR_NOEXEC | W25SA_ATTR_NODIRATIME;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    w25sb_head(l, "sfl");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 &&
                             (fl & 0x80e) == 0x80e));

    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR_NOSUID | W25SA_ATTR_NODEV |
                  W25SA_ATTR_NOEXEC | W25SA_ATTR_NODIRATIME;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    w25sb_head(l, "cfl");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 && !(fl & 0x80e)));

    /* sxo -- set+clr of the SAME bit in one call: build_
     * mount_kattr applies attr_set then attr_clr... host
     * measured NET SET (the mnt flag survives) -- the call
     * clears the userland bit first, so set wins. Emit
     * verbatim; ok binds the honest net-SET. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOSUID;
    a->attr_clr = W25SA_ATTR_NOSUID;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    w25sb_head(l, "sxo");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 && (fl & 2)));

    /* restore: clear NOSUID so the next legs read a clean
     * base; rides the counted door. */
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR_NOSUID;
    w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);

    /* atm -- the atime enum: each transition must claim the
     * whole 0x70 mask in attr_clr and put ONE value in
     * attr_set. NOATIME -> f_flags 0x400, STRICTATIME clears
     * RELATIME+NOATIME, RELATIME -> 0x1000. */
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR__ATIME;
    a->attr_set = W25SA_ATTR_NOATIME;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR__ATIME;
    a->attr_set = W25SA_ATTR_STRICTATIME;
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    r3 = w25sb_flags_of("/w25sa-tgt");
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR__ATIME;
    a->attr_set = W25SA_ATTR_RELATIME;
    r4 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "atm");
    w25sb_rc(l, " a1=", rc);
    w25sb_rc(l, " f1=", fl);
    w25sb_rc(l, " a2=", r2);
    w25sb_rc(l, " f2=", r3);
    w25sb_rc(l, " a3=", r4);
    w25sb_rc(l, " f3=", w25sb_flags_of("/w25sa-tgt"));
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38 &&
                               r4 == -38)
                          : (rc == 0 && (fl & 0x400) &&
                             !(fl & 0x1000) &&
                             r2 == 0 && !(r3 & 0x1400) &&
                             r4 == 0));

    /* atx -- the atime refusals, verbatim: bare value in
     * attr_set without the mask in attr_clr -> -EINVAL;
     * partial mask -> -EINVAL; two values set at once ->
     * -EINVAL. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOATIME;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOATIME;
    a->attr_clr = 0x30;
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR__ATIME;
    a->attr_set = W25SA_ATTR_NOATIME | W25SA_ATTR_STRICTATIME;
    r3 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "atx");
    w25sb_rc(l, " p1=", rc);
    w25sb_rc(l, " p2=", r2);
    w25sb_rc(l, " p3=", r3);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38 &&
                               r3 == -38)
                          : (rc == -22 && r2 == -22 &&
                             r3 == -22));

    /* suk -- unknown bits: 0x80000000 in attr_set and in
     * attr_clr each refuse -EINVAL. */
    w25sb_zero_attr(a);
    a->attr_set = 0x80000000ull;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->attr_clr = 0x80000000ull;
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "suk");
    w25sb_rc(l, " s=", rc);
    w25sb_rc(l, " c=", r2);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38)
                          : (rc == -22 && r2 == -22));

    /* idc -- MOUNT_ATTR_IDMAP is a SET-only field; putting it
     * in attr_clr refuses -EINVAL before any userns check. */
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR_IDMAP;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "idc");
    w25sb_rc(l, " rc=", rc);
    w25sb_tail(l, w25sb_eno ? rc == -38 : rc == -22);

    /* prp -- the propagation enum on an attached mount:
     * MS_PRIVATE/MS_SHARED/MS_SLAVE/MS_UNBINDABLE each land;
     * restore PRIVATE after each so later legs ride a known
     * peer state. */
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_PRIVATE;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_SHARED;
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_PRIVATE;
    w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_SLAVE;
    r3 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_PRIVATE;
    w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_UNBINDABLE;
    r4 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_PRIVATE;
    w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "prp");
    w25sb_rc(l, " p1=", rc);
    w25sb_rc(l, " p2=", r2);
    w25sb_rc(l, " p3=", r3);
    w25sb_rc(l, " p4=", r4);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38 &&
                               r3 == -38 && r4 == -38)
                          : (rc == 0 && r2 == 0 && r3 == 0 &&
                             r4 == 0));

    /* prx -- propagation refusals verbatim: MS_BIND is not
     * in the enum, MS_REMOUNT is a mount(2) flag not a
     * propagation, two propagation bits at once refuse the
     * hweight>1 rule. */
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_BIND;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_REMOUNT;
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_SHARED | W25SA_MS_SLAVE;
    r3 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "prx");
    w25sb_rc(l, " b=", rc);
    w25sb_rc(l, " r=", r2);
    w25sb_rc(l, " t=", r3);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38 &&
                               r3 == -38)
                          : (rc == -22 && r2 == -22 &&
                             r3 == -22));

    /* pxc -- propagation and attr_set in one call land
     * together: NOSUID into f_flags while MS_PRIVATE lands. */
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_PRIVATE;
    a->attr_set = W25SA_ATTR_NOSUID;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR_NOSUID;
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "pxc");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_rc(l, " cl=", r2);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38)
                          : (rc == 0 && (fl & 2) &&
                             r2 == 0));

    /* flg -- the flags argument: an unknown bit refuses
     * -EINVAL; AT_NO_AUTOMOUNT, AT_SYMLINK_NOFOLLOW (on the
     * real dir), and the all-four combo with empty path all
     * land. */
    w25sb_real_attr(a);
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0x400000, a,
                  32);
    w25sb_real_attr(a);
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt",
                  W25SA_AT_NO_AUTOMOUNT, a, 32);
    w25sb_real_attr(a);
    r3 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt",
                  W25SA_AT_SYMLINK_NOFOLLOW, a, 32);
    dfd = w25_open("/w25sa-tgt", O_RDONLY | W25SA_O_DIRECTORY,
                   0);
    w25sb_real_attr(a);
    r4 = w25sb_do(dfd, "",
                  W25SA_AT_SYMLINK_NOFOLLOW |
                  W25SA_AT_NO_AUTOMOUNT |
                  W25SA_AT_EMPTY_PATH | W25SA_AT_RECURSIVE,
                  a, 32);
    if (dfd >= 0)
        w25_close((int)dfd);
    w25sb_head(l, "flg");
    w25sb_rc(l, " uk=", rc);
    w25sb_rc(l, " na=", r2);
    w25sb_rc(l, " nf=", r3);
    w25sb_rc(l, " cm=", r4);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38 &&
                               r3 == -38 && r4 == -38)
                          : (rc == -22 && r2 == 0 &&
                             r3 == 0 && r4 == 0));

    /* lnk -- the symlink grammar: follow lands on the target
     * mount; AT_SYMLINK_NOFOLLOW refuses the link itself
     * (-EINVAL: not a mountpoint). */
    w25sb_real_attr(a);
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-sc/link", 0, a, 32);
    w25sb_real_attr(a);
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-sc/link",
                  W25SA_AT_SYMLINK_NOFOLLOW, a, 32);
    w25sb_head(l, "lnk");
    w25sb_rc(l, " f=", rc);
    w25sb_rc(l, " n=", r2);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38)
                          : (rc == 0 && r2 == -22));

    /* siz -- the size grammar: <32 refuses -EINVAL, 32 lands,
     * 64 with a zero tail lands (copy_struct_from_user
     * zero-pads), 64 nonzero / >PAGE_SIZE refuse -E2BIG, a
     * bad pointer refuses -EFAULT. */
    w25sb_real_attr(a);
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 0);
    w25sb_real_attr(a);
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 8);
    w25sb_real_attr(a);
    r3 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 31);
    w25sb_real_attr(a);
    r4 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "siz");
    w25sb_rc(l, " s0=", rc);
    w25sb_rc(l, " s8=", r2);
    w25sb_rc(l, " s31=", r3);
    w25sb_rc(l, " s32=", r4);
    {
        /* the >32 tails share one 4-page arena so the 64B
         * and 8192B cases read the same byte source */
        extern char w25sb_big[8192];
        long sz1, sz2, sz3, sz4;
        ((struct w25sb_attr *)w25sb_big)->attr_set =
            W25SA_ATTR_NOSUID;
        sz1 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0,
                       (struct w25sb_attr *)w25sb_big, 64);
        w25sb_big[40] = 1; /* nonzero tail byte */
        sz2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0,
                       (struct w25sb_attr *)w25sb_big, 64);
        sz3 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0,
                       (struct w25sb_attr *)w25sb_big, 8192);
        sz4 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0,
                       (struct w25sb_attr *)0x1, 32);
        w25sb_rc(l, " zt=", sz1);
        w25sb_rc(l, " nt=", sz2);
        w25sb_rc(l, " pg=", sz3);
        w25sb_rc(l, " bp=", sz4);
        w25sb_tail(l, w25sb_eno
                      ? (rc == -38)
                      : (rc == -22 && r2 == -22 && r3 == -22 &&
                         r4 == 0 && sz1 == 0 && sz2 == -7 &&
                         sz3 == -7 && sz4 == -14));
    }

    /* pth -- the fd/path grammar, every refusal verbatim:
     * bad fd, ENOENT path, empty path without AT_EMPTY_PATH,
     * NULL path, a dir that is not a mountpoint, a regular
     * file. */
    /* (dfd is ignored for absolute paths -- the -EBADF leg
     * must aim the fd through "" + AT_EMPTY_PATH) */
    w25sb_real_attr(a);
    rc = w25sb_do(-9999, "", W25SA_AT_EMPTY_PATH, a, 32);
    w25sb_real_attr(a);
    r2 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-nothere", 0, a, 32);
    w25sb_real_attr(a);
    r3 = w25sb_do(W25SA_AT_FDCWD, "", 0, a, 32);
    w25sb_real_attr(a);
    r4 = w25sb_do(W25SA_AT_FDCWD, (const char *)0, 0, a, 32);
    w25sb_head(l, "pth");
    w25sb_rc(l, " bd=", rc);
    w25sb_rc(l, " ne=", r2);
    w25sb_rc(l, " em=", r3);
    w25sb_rc(l, " nl=", r4);
    {
        long nm, fi;
        w25sb_real_attr(a);
        nm = w25sb_do(W25SA_AT_FDCWD, "/w25sa-sc", 0, a, 32);
        w25sb_real_attr(a);
        fi = w25sb_do(W25SA_AT_FDCWD, "/w25sa-sc/file", 0, a,
                      32);
        w25sb_rc(l, " nm=", nm);
        w25sb_rc(l, " fi=", fi);
        w25sb_tail(l, w25sb_eno
                      ? (rc == -38)
                      : (rc == -9 && r2 == -2 && r3 == -2 &&
                         r4 == -14 && nm == -22 && fi == -22));
    }

    /* dfd -- the all-zero attr nop (fd=-1 answers 0 -- the
     * kernel's early return before any fd/path lookup) and
     * the honest dirfd + "" + AT_EMPTY_PATH door. */
    w25sb_zero_attr(a);
    rc = w25sb_do(-1, "/w25sa-nothere", 0, a, 32);
    dfd = w25_open("/w25sa-tgt", O_RDONLY | W25SA_O_DIRECTORY,
                   0);
    w25sb_real_attr(a);
    r2 = w25sb_do(dfd, "", W25SA_AT_EMPTY_PATH, a, 32);
    if (dfd >= 0)
        w25_close((int)dfd);
    w25sb_head(l, "dfd");
    w25sb_rc(l, " np=", rc);
    w25sb_rc(l, " rc=", r2);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38)
                          : (rc == 0 && r2 == 0));

    /* otr -- open_tree CLONE of the attached mount -> a
     * detached clone fd (mfd2): the detached arm's test
     * object. */
    w25sb_mt();
    mfd2 = w25sb_open_tree(W25SA_AT_FDCWD, "/w25sa-tgt",
                           W25SA_OPEN_TREE_CLONE |
                           W25SA_OPEN_TREE_CLOEXEC);
    w25sb_head(l, "otr");
    w25sb_rc(l, " fd=", mfd2);
    w25sb_tail(l, mfd2 >= 0);

    /* det -- the detached arm of do_mount_setattr: RDONLY
     * set+clr and a propagation change all land on the
     * never-attached clone. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_RDONLY;
    rc = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
    w25sb_zero_attr(a);
    a->attr_clr = W25SA_ATTR_RDONLY;
    r2 = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
    w25sb_zero_attr(a);
    a->propagation = W25SA_MS_SHARED;
    r3 = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
    w25sb_head(l, "det");
    w25sb_rc(l, " s1=", rc);
    w25sb_rc(l, " c1=", r2);
    w25sb_rc(l, " pr=", r3);
    w25sb_tail(l, w25sb_eno ? (rc == -38 && r2 == -38 &&
                               r3 == -38)
                          : (rc == 0 && r2 == 0 && r3 == 0));

    /* urn -- the child userns: a forked child unshares
     * CLONE_NEWUSER and parks on a pipe; the parent opens
     * /proc/<pid>/ns/user for the idmap legs. The child
     * never writes COM1 (single-writer wire) -- it reports
     * through the pipe byte and exits on release. */
    {
        int c2p[2]; /* child writes: ready + its unshare rc */
        w25sb_n_ch++;
        w25_pipe(w25sb_p2c);
        w25_pipe(c2p);
        cp = w25_fork();
        if (cp == 0) {
            long urc = w25sb_unshare(W25SA_CLONE_NEWUSER);
            char b2 = urc == 0 ? 'y' : 'n';
            w25_write(c2p[1], &b2, 1);
            w25_read(w25sb_p2c[0], &c, 1); /* park till release */
            w25sb_exit(0);
        }
        w25_close(w25sb_p2c[0]);
        w25_close(c2p[1]);
        w25_read(c2p[0], &c, 1);
        w25_close(c2p[0]);
        /* /proc/<pid>/ns/user while the child parks */
        pbuf[0] = 0;
        {
            const char *pfx = "/proc/";
            const char *sfx = "/ns/user";
            int i = 0;
            const char *s = pfx;
            while (*s)
                pbuf[i++] = *s++;
            {
                char tb[16];
                int tn = 0;
                long tv = cp;
                if (tv == 0)
                    tb[tn++] = '0';
                while (tv) {
                    tb[tn++] = (char)('0' + (tv % 10));
                    tv /= 10;
                }
                while (tn)
                    pbuf[i++] = tb[--tn];
            }
            s = sfx;
            while (*s)
                pbuf[i++] = *s++;
            pbuf[i] = 0;
        }
        ufd = w25_open(pbuf, O_RDONLY, 0);
        w25sb_head(l, "urn");
        w25sb_rc(l, " fk=", cp);
        w25_ln_str(l, " us=");
        l->b[l->n++] = c;
        l->b[l->n] = 0;
        w25sb_rc(l, " uf=", ufd);
        w25sb_tail(l, cp > 0 && (c == 'y' || c == 'n') &&
                   ufd >= 0);
    }

    /* idm -- THE idmap leg: MOUNT_ATTR_IDMAP on the detached
     * mount with the child's userns fd. Host measured 0; the
     * anon-ns rule makes this the only shape that can land. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_IDMAP;
    a->userns_fd = (unsigned long)ufd;
    rc = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
    w25sb_head(l, "idm");
    w25sb_rc(l, " rc=", rc);
    w25sb_tail(l, w25sb_eno ? rc == -38 : rc == 0);

    /* id2 -- a second IDMAP on the already-idmapped mount
     * refuses -EPERM (the once-only idmap rule). */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_IDMAP;
    a->userns_fd = (unsigned long)ufd;
    rc = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
    w25sb_head(l, "id2");
    w25sb_rc(l, " rc=", rc);
    w25sb_tail(l, w25sb_eno ? rc == -38 : rc == -1);

    /* idx -- the userns_fd grammar verbatim: IDMAP on the
     * ATTACHED mount refuses -EINVAL (not an anon ns);
     * userns_fd > INT_MAX refuses -EINVAL; a bad fd -EBADF;
     * a non-userns fd -EINVAL; the init userns -EPERM. */
    {
        long at1, hi, bf, nu, iu, selfns;
        w25sb_zero_attr(a);
        a->attr_set = W25SA_ATTR_IDMAP;
        a->userns_fd = (unsigned long)ufd;
        at1 = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
        w25sb_zero_attr(a);
        a->attr_set = W25SA_ATTR_IDMAP;
        a->userns_fd = ~0ull;
        hi = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
        w25sb_zero_attr(a);
        a->attr_set = W25SA_ATTR_IDMAP;
        a->userns_fd = 9999;
        bf = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
        w25sb_zero_attr(a);
        a->attr_set = W25SA_ATTR_IDMAP;
        a->userns_fd = 0; /* fd 0 = console, not a userns */
        nu = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
        selfns = w25_open("/proc/self/ns/user", O_RDONLY, 0);
        w25sb_zero_attr(a);
        a->attr_set = W25SA_ATTR_IDMAP;
        a->userns_fd = (unsigned long)selfns;
        iu = w25sb_do(mfd2, "", W25SA_AT_EMPTY_PATH, a, 32);
        if (selfns >= 0)
            w25_close((int)selfns);
        w25sb_head(l, "idx");
        w25sb_rc(l, " at=", at1);
        w25sb_rc(l, " hi=", hi);
        w25sb_rc(l, " bf=", bf);
        w25sb_rc(l, " nu=", nu);
        w25sb_rc(l, " iu=", iu);
        w25sb_tail(l, w25sb_eno
                      ? (at1 == -38)
                      : (at1 == -22 && hi == -22 &&
                         bf == -9 && nu == -22 &&
                         iu == -1));
    }

    /* release + reap the userns child (it parks on the
     * pipe). */
    w25_write(w25sb_p2c[1], "r", 1);
    w25_close(w25sb_p2c[1]);
    w25_wait4(cp, (int *)&w25sb_wst, 0);
    w25_close((int)ufd);
    w25_close((int)mfd2);

    /* sny -- MOUNT_ATTR_NOSYMFOLLOW (uapi 0x200000, present
     * since 6.6.y) sets like any attr bit. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOSYMFOLLOW;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    fl = w25sb_flags_of("/w25sa-tgt");
    w25sb_head(l, "sny");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " fl=", fl);
    w25sb_tail(l, w25sb_eno ? rc == -38 : rc == 0);

    /* sub -- a second tmpfs minted + attached under the
     * first, so AT_RECURSIVE has a real sub-mount to walk.
     * The attach dir is made NOW, on the mounted tmpfs. */
    r4 = w25sb_mkdir("/w25sa-tgt/sub", 0755);
    sub_fsfd = w25sb_fsopen("tmpfs", W25SA_FSOPEN_CLOEXEC);
    sub_mfd = -1;
    rc = -9999;
    w25sb_n_mt += 4;
    if (sub_fsfd >= 0) {
        w25sb_fsconfig(sub_fsfd, W25SA_FSCONFIG_CMD_CREATE,
                       0, 0, 0);
        sub_mfd = w25sb_fsmount(sub_fsfd,
                                W25SA_FSMOUNT_CLOEXEC, 0);
        w25_close((int)sub_fsfd);
        if (sub_mfd >= 0)
            rc = w25sb_move_mount(sub_mfd, "",
                                  W25SA_AT_FDCWD,
                                  "/w25sa-tgt/sub",
                                  W25SA_MOVE_MOUNT_F_EMPTY_PATH);
        if (sub_mfd >= 0)
            w25_close((int)sub_mfd);
    }
    w25sb_head(l, "sub");
    w25sb_rc(l, " mk=", r4);
    w25sb_rc(l, " fso=", sub_fsfd);
    w25sb_rc(l, " fsm=", sub_mfd);
    w25sb_rc(l, " mov=", rc);
    w25sb_tail(l, r4 == 0 && sub_fsfd >= 0 && sub_mfd >= 0 &&
               rc == 0);

    /* rec -- AT_RECURSIVE: NOSUID lands on the top mount AND
     * the sub-mount (both f_flags read back). */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOSUID;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt",
                  W25SA_AT_RECURSIVE, a, 32);
    w25sb_head(l, "rec");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " tf=", w25sb_flags_of("/w25sa-tgt"));
    w25sb_rc(l, " sf=", w25sb_flags_of("/w25sa-tgt/sub"));
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 &&
                             (w25sb_flags_of("/w25sa-tgt") & 2) &&
                             (w25sb_flags_of("/w25sa-tgt/sub") & 2)));

    /* nrc -- NOEXEC without AT_RECURSIVE: the top mount
     * carries it, the sub-mount does not. */
    w25sb_zero_attr(a);
    a->attr_set = W25SA_ATTR_NOEXEC;
    rc = w25sb_do(W25SA_AT_FDCWD, "/w25sa-tgt", 0, a, 32);
    w25sb_head(l, "nrc");
    w25sb_rc(l, " rc=", rc);
    w25sb_rc(l, " tf=", w25sb_flags_of("/w25sa-tgt"));
    w25sb_rc(l, " sf=", w25sb_flags_of("/w25sa-tgt/sub"));
    w25sb_tail(l, w25sb_eno ? rc == -38
                          : (rc == 0 &&
                             (w25sb_flags_of("/w25sa-tgt") & 8) &&
                             !(w25sb_flags_of("/w25sa-tgt/sub") & 8)));

    /* upr -- the privilege envelope: a setuid(65534) child's
     * setattr on the attached mount refuses -EPERM. The
     * child never writes COM1 -- it reports through the
     * exit code wait4 carries back. */
    w25sb_n_ch++;
    cp = w25_fork();
    if (cp == 0) {
        long prc;
        w25sb_setuid(65534);
        w25sb_zero_attr(a);
        a->attr_set = W25SA_ATTR_NOSUID;
        prc = w25sb_setattr(W25SA_AT_FDCWD, "/w25sa-tgt", 0,
                            a, 32);
        w25sb_exit((int)(-prc) & 0x7f);
    }
    w25_wait4(cp, (int *)&w25sb_wst, 0);
    w25sb_head(l, "upr");
    w25sb_rc(l, " fk=", cp);
    w25sb_rc(l, " ec=", (w25sb_wst >> 8) & 0xff);
    w25sb_tail(l, cp > 0 &&
               ((w25sb_wst >> 8) & 0xff) == 1);

    /* um2 -- teardown: umount2 the sub then the top attach
     * point; the post-umount stat of probe.txt must go
     * -ENOENT (the negative leg a fake attach could not
     * produce). */
    w25sb_mt();
    rc = w25sb_umount2("/w25sa-tgt/sub", 0);
    w25sb_mt();
    r2 = w25sb_umount2("/w25sa-tgt", 0);
    r3 = w25sb_stat("/w25sa-tgt/probe.txt", &w25sb_st);
    w25sb_head(l, "um2");
    w25sb_rc(l, " u1=", rc);
    w25sb_rc(l, " u2=", r2);
    w25sb_rc(l, " neg=", r3);
    w25sb_tail(l, rc == 0 && r2 == 0 && r3 == -2);

    /* cnt -- the door-call ledger + the child count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25sb cnt sa=");
    w25_ln_u32(l, w25sb_n_sa);
    w25_ln_str(l, " st=");
    w25_ln_u32(l, w25sb_n_st);
    w25_ln_str(l, " rf=");
    w25_ln_u32(l, w25sb_n_rf);
    w25_ln_str(l, " mt=");
    w25_ln_u32(l, w25sb_n_mt);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25sb_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all / all+ -- the presence-list aggregate: every
     * counted stage's name iff its verdict bit held (each
     * mark parked on a miss, so reaching here means all
     * held). Two lines: the '+' continuation dodges the
     * census stage match. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25sb all");
    w25_ln_str(l, " ini uns dir dck mnt att rw sro cro sfl");
    w25_ln_str(l, " cfl sxo atm atx suk idc prp prx pxc flg");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25sb all+");
    w25_ln_str(l, " lnk siz pth dfd otr det urn idm id2 idx");
    w25_ln_str(l, " sny sub rec nrc upr um2 cnt all ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25sb_park();
}

char w25sb_big[8192];

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry passes the stack pointer to w25_entry and sets
 * call-site parity by hand. */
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
