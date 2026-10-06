/* w25-statx-init -- the guest-side statx(2) extended
 * file-metadata driver for the w25-statx lane. Runs as
 * /init inside the packed cpio (the w25 family precedent:
 * a tiny static -nostdlib persona, no busybox). statx
 * appeared in the tree only inside w25-file-mmap's stat(2)
 * basic-field reads -- the EXTENDED door itself (the
 * dirfd-scoped five-argument call, the request-vs-result
 * capability mask split, AT_EMPTY_PATH's fd-naming, the
 * AT_SYMLINK_NOFOLLOW self-vs-target contrast, the btime
 * honesty bound, and the six-door refusal taxonomy) was
 * never the measured object; statx(2) (nr 332) was never
 * called anywhere. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   roo   statx("/", 0, STATX_ALL) on the initramfs rootfs
 *         -> rc 0 + the full decode (mask/blksize/mode/
 *         ino/size/blocks/nlink/uid/gid/atime/ctime/mtime/
 *         btime/mnt_id) + the mask's BASIC superset +
 *         the btime honesty pair (advertised iff filled).
 *   prc   statx("/proc") -> mask narrows to proc's
 *         capability: BASIC|MNT_ID, NO BTIME, btime=0.
 *   syf   statx("/sys") -> sysfs's same narrowed mask.
 *   dev   statx("/dev") on devtmpfs -> shmem-backed, the
 *         rootfs's same mask shape.
 *   mkd   mkdir /w25tx.d (the work dir) + /w25tx.t (tmpfs
 *         mount target) + /w25tx.sw (the mount-cutover
 *         witness) + create/write the scratch file + the
 *         symlink onto it + the pre-mount statx on .sw --
 *         pre= mask + mnt_id recorded for the swap.
 *   reg   statx on the scratch file -> S_IFREG|0600,
 *         sz=10, blk=8, nl=1, uid=gid=0, ino recorded.
 *   sln   the NOFOLLOW-vs-follow contrast: statx on the
 *         link with AT_SYMLINK_NOFOLLOW reads the LINK
 *         itself (S_IFLNK 120777, sz=10, own ino); the
 *         same path followed reads the file (S_IFREG,
 *         foi == reg's ino).
 *   dfr   the dirfd door: open /w25tx.d O_DIRECTORY ->
 *         statx(dfd, "f") must field-equal a fresh
 *         AT_FDCWD statx on the file's absolute path --
 *         eq=1 means the scoped door names the same inode
 *         (mask/times/mnt_id all identical).
 *   emp   statx(dfd, "", AT_EMPTY_PATH) -> the directory
 *         itself: S_IFDIR, field-equal to a statx on the
 *         dir's own path -- the empty path names the fd.
 *   opf   statx(O_PATH fd on the file, "", AT_EMPTY_PATH)
 *         -> rc 0 + S_IFREG + the file's ino: the empty-
 *         path handle still names the inode.
 *   bth   the btime-honesty bound, positive side: request
 *         STATX_BTIME on the file -- mb=1 only when the
 *         mask carries BTIME, and then btime MUST be a
 *         real nonzero stamp (the kernel never advertises
 *         a field it did not write).
 *   nrm   the mask is narrowed by the request: asking
 *         STATX_TYPE alone on "/" drops the conditional
 *         BTIME bit (the request gates which expensive
 *         fields get filled) -- msk == roo's mask minus
 *         BTIME -- while the kernel still over-returns
 *         the unconditional set BASIC|MNT_ID (adv=1:
 *         the answer outran the literal ask).
 *   nbk   the bound's other side: request STATX_BTIME on
 *         /proc -- proc has no creation time, so the mask
 *         STILL lacks BTIME and btime reads 0. Asking
 *         cannot conjure support.
 *   mnt   mount(tmpfs, /w25tx.t, size=4m) mrc=0 -> statx:
 *         the fresh tmpfs's mask equals the rootfs's
 *         (same capability set) but stx_mnt_id differs --
 *         a new mount names a new mount id.
 *   cut   mount(ramfs, /w25tx.sw) mrc=0 -> statx the SAME
 *         path again: post lacks BTIME and btime=0 while
 *         mnt_id changed -- the mask door watched the
 *         superblock swap (tmpfs capability -> ramfs
 *         capability) under an unchanged pathname.
 *   chr   statx("/dev/console") -> S_IFCHR + rdev 5:1:
 *         the device-number decode.
 *   pip   statx(pipe fd, "", AT_EMPTY_PATH) -> S_IFIFO
 *         010600 + pipefs's no-BTIME mask: an fd-scoped
 *         door onto a filesystem-less object still works.
 *   eno   statx on a nonexistent path -> -ENOENT (rc=-2).
 *   enp   statx(dfd, "", no flag) -> -ENOENT (rc=-2):
 *         the empty path demands AT_EMPTY_PATH.
 *   ebd   statx on a CLOSED dirfd -> -EBADF (rc=-9).
 *   ent   statx on a regular-file fd as dirfd -> -ENOTDIR
 *         (rc=-20).
 *   ein   statx("/", invalid flag bit 0x80000) -> -EINVAL
 *         AND statx("/", FORCE_SYNC|DONT_SYNC) -> -EINVAL
 *         (both flag-class refusals recorded).
 *   eft   statx("/", 0, ALL, bad ptr) -> -EFAULT (rc=-14).
 *   cls   teardown: unlink both entries, close the dirfd,
 *         umount2 both mounts, rmdir all three dirs -- u=
 *         counts rc==0 ops (unlink INSIDE the dirs before
 *         the umounts; an open fd pins a mount busy).
 *   cnt   the leg ledger: sx= statx calls, dr= namespace
 *         ops (mkdir + symlink + opens + closes + unlink +
 *         rmdir), mt= mount + umount2 calls.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc plus
 * the fields the kernel wrote into the persona's own
 * 256-byte buffer -- the result mask's capability bits,
 * the mode/ino/size/mnt_id decode, the btime pair the
 * mask MUST be honest about. No kernel-internal state is
 * asserted. Any failure to mint a stage's own verdict
 * emits `w25tx fail <stage>` verbatim and parks -- `fail`
 * sits between the prefix and the stage name so no census
 * needle can alias it (zero exclusion guards by
 * construction, same as w25-madvise). Wire order is the
 * causal order:
 *
 *   ini < roo < prc < syf < dev < mkd < reg < sln < dfr
 *   < emp < opf < bth < nrm < nbk < mnt < cut < chr < pip
 *   < eno < enp < ebd < ent < ein < eft < cls < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks
 * and installs no signal handler -- every mark emits from
 * the main flow after its own rc check. -nostdlib static
 * binary -- the radix-12 payload budget rules glibc
 * statics out, same as the rest of the w25 family.
 */
#include "w25-statx-uart.h"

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
    w25_ln_str(ln, "veridian-ldd guest: w25tx fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. */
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

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25tx_statx a, b;
    static const char w25tx_target[] = "/w25tx.d/f";
    static const char w25tx_payload[] = "w25tx lane";
    int dfd = -1, t_mounted = 0, sw_mounted = 0;
    int pf[2];
    long r, r2, mrc = -1, crc = -1;
    int ok, u_ok, want;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_roo, v_prc, v_syf, v_dev, v_mkd, v_reg;
    int v_sln, v_dfr, v_emp, v_opf, v_bth, v_nrm, v_nbk;
    int v_mnt, v_cut, v_chr, v_pip, v_eno, v_enp, v_ebd;
    int v_ent, v_ein, v_eft, v_cls;
    unsigned long n_sx = 0, n_dr = 0, n_mt = 0;
    unsigned long eq, neq, nb, mb;
    unsigned long roo_mask = 0, roo_mid = 0;
    unsigned long pre_mask = 0, pre_mid = 0, reg_ino = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* roo -- the STATX_ALL decode on the rootfs: every
     * named member printed verbatim. The mask is the fs's
     * capability set (BASIC must be complete; BTIME is
     * whatever tmpfs honestly offers -- the mb/bt pair
     * binds the honesty, not a guessed support bit). */
    r = w25tx_statx(W25TX_AT_FDCWD, "/", 0, W25TX_STATX_ALL, &a);
    n_sx++;
    roo_mask = a.stx_mask;
    roo_mid = a.stx_mnt_id;
    v_roo = (r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR &&
             a.stx_blksize == 4096 && a.stx_mnt_id != 0 &&
             ((a.stx_mask & W25TX_STATX_BTIME)
                  ? a.stx_btime.tv_sec > 0
                  : a.stx_btime.tv_sec == 0));
    w25_ln_str(&ln, "veridian-ldd guest: w25tx roo rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " bs=");
    w25_ln_u32(&ln, a.stx_blksize);
    w25_ln_str(&ln, " ino=");
    w25_ln_u32(&ln, a.stx_ino);
    w25_ln_str(&ln, " sz=");
    w25_ln_u32(&ln, a.stx_size);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, a.stx_blocks);
    w25_ln_str(&ln, " nl=");
    w25_ln_u32(&ln, a.stx_nlink);
    w25_ln_str(&ln, " ui=");
    w25_ln_u32(&ln, a.stx_uid);
    w25_ln_str(&ln, " gi=");
    w25_ln_u32(&ln, a.stx_gid);
    w25_ln_str(&ln, " at=");
    w25tx_i64(&ln, a.stx_atime.tv_sec);
    w25_ln_str(&ln, " ct=");
    w25tx_i64(&ln, a.stx_ctime.tv_sec);
    w25_ln_str(&ln, " mt=");
    w25tx_i64(&ln, a.stx_mtime.tv_sec);
    w25_ln_str(&ln, " bt=");
    w25tx_i64(&ln, a.stx_btime.tv_sec);
    w25_ln_str(&ln, " mid=");
    w25_ln_u32(&ln, a.stx_mnt_id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_roo);
    w25_ln_flush(&ln);
    if (!v_roo)
        fail(&ln, "roo");

    /* prc -- proc narrows the mask to its own capability:
     * BASIC|MNT_ID, no BTIME, and stx_btime zeroed. The
     * request was STATX_ALL -- the result is what proc
     * actually supports. */
    r = w25tx_statx(W25TX_AT_FDCWD, "/proc", 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    v_prc = (r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mask & W25TX_STATX_BTIME) == 0 &&
             a.stx_btime.tv_sec == 0 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx prc rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " bt=");
    w25tx_i64(&ln, a.stx_btime.tv_sec);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_prc);
    w25_ln_flush(&ln);
    if (!v_prc)
        fail(&ln, "prc");

    /* syf -- sysfs's same no-btime capability mask. */
    r = w25tx_statx(W25TX_AT_FDCWD, "/sys", 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    v_syf = (r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mask & W25TX_STATX_BTIME) == 0 &&
             a.stx_btime.tv_sec == 0 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx syf rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_syf);
    w25_ln_flush(&ln);
    if (!v_syf)
        fail(&ln, "syf");

    /* dev -- devtmpfs is shmem-backed: the mask reads the
     * same capability shape the rootfs reported (whatever
     * BTIME honesty the wire showed). */
    r = w25tx_statx(W25TX_AT_FDCWD, "/dev", 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    v_dev = (r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             a.stx_mask == roo_mask &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx dev rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dev);
    w25_ln_flush(&ln);
    if (!v_dev)
        fail(&ln, "dev");

    /* mkd -- the fixture: .d carries the work dir (the
     * scratch file + its symlink live inside it for the
     * dirfd and NOFOLLOW doors), .t carries the tmpfs
     * mount, .sw carries the mount-cutover witness
     * (pre-mount mask + mnt_id recorded for the swap). */
    r = w25tx_mkdir("/w25tx.d", 0700);
    n_dr++;
    r2 = w25tx_mkdir("/w25tx.t", 0700);
    n_dr++;
    {
        long r3 = w25tx_mkdir("/w25tx.sw", 0700);
        long fr, w = -1, lr, pr;
        n_dr++;
        fr = w25_open("/w25tx.d/f",
                      O_RDWR | W25TX_O_CREAT | W25TX_O_TRUNC, 0600);
        n_dr++;
        if (fr >= 0) {
            w = w25_write((int)fr, w25tx_payload, 10);
            w25_close((int)fr);
            n_dr++;
        }
        lr = w25tx_symlink("/w25tx.d/f", "/w25tx.d/l");
        n_dr++;
        pr = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.sw", 0,
                         W25TX_STATX_ALL, &a);
        n_sx++;
        pre_mask = a.stx_mask;
        pre_mid = a.stx_mnt_id;
        v_mkd = (r == 0 && r2 == 0 && r3 == 0 && fr >= 0 &&
                 w == 10 && lr == 0 && pr == 0 &&
                 (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                     W25TX_STATX_BASIC_STATS);
        w25_ln_str(&ln, "veridian-ldd guest: w25tx mkd rc=");
        w25tx_i64(&ln, r);
        w25_ln_str(&ln, " rc2=");
        w25tx_i64(&ln, r2);
        w25_ln_str(&ln, " rc3=");
        w25tx_i64(&ln, r3);
        w25_ln_str(&ln, " fd=");
        w25tx_i64(&ln, fr);
        w25_ln_str(&ln, " w=");
        w25tx_i64(&ln, w);
        w25_ln_str(&ln, " lr=");
        w25tx_i64(&ln, lr);
        w25_ln_str(&ln, " pre=");
        w25tx_hex4(&ln, pre_mask);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_mkd);
        w25_ln_flush(&ln);
    }
    if (!v_mkd)
        fail(&ln, "mkd");

    /* reg -- the scratch file's own decode: S_IFREG|0600,
     * 10 bytes on 8 512-B blocks, one link, root-owned;
     * its ino is recorded for the NOFOLLOW/dirfd/O_PATH
     * equivalence legs. */
    r = w25tx_statx(W25TX_AT_FDCWD, w25tx_target, 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    reg_ino = a.stx_ino;
    v_reg = (r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFREG &&
             a.stx_size == 10 && a.stx_nlink == 1 &&
             a.stx_uid == 0 && a.stx_gid == 0 &&
             a.stx_ino != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx reg rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " sz=");
    w25_ln_u32(&ln, a.stx_size);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, a.stx_blocks);
    w25_ln_str(&ln, " nl=");
    w25_ln_u32(&ln, a.stx_nlink);
    w25_ln_str(&ln, " ino=");
    w25_ln_u32(&ln, a.stx_ino);
    w25_ln_str(&ln, " bt=");
    w25tx_i64(&ln, a.stx_btime.tv_sec);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_reg);
    w25_ln_flush(&ln);
    if (!v_reg)
        fail(&ln, "reg");

    /* sln -- the AT_SYMLINK_NOFOLLOW door: the link itself
     * decodes as S_IFLNK 120777 with size == the target
     * string's length and its OWN ino; the same path
     * followed decodes the file (S_IFREG, foi == reg's
     * recorded ino). */
    r = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.d/l",
                    W25TX_AT_SYMLINK_NOFOLLOW, W25TX_STATX_ALL,
                    &a);
    n_sx++;
    r2 = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.d/l", 0,
                     W25TX_STATX_ALL, &b);
    n_sx++;
    eq = (r == 0 && r2 == 0 && b.stx_ino == reg_ino &&
          a.stx_ino != reg_ino && a.stx_ino != 0) ? 1UL : 0UL;
    v_sln = (r == 0 && r2 == 0 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFLNK &&
             a.stx_size == 10 &&
             (b.stx_mode & W25TX_S_IFMT) == W25TX_S_IFREG &&
             eq == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx sln nfm=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " nfi=");
    w25_ln_u32(&ln, a.stx_ino);
    w25_ln_str(&ln, " fom=");
    w25tx_oct6(&ln, b.stx_mode);
    w25_ln_str(&ln, " foi=");
    w25_ln_u32(&ln, b.stx_ino);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sln);
    w25_ln_flush(&ln);
    if (!v_sln)
        fail(&ln, "sln");

    /* dfr -- the dirfd door: statx(dfd, "f") scoped into
     * /w25tx.d must field-equal a fresh AT_FDCWD read of
     * the file's absolute path -- mask, times and mnt_id
     * included (the same inode through two doors). */
    dfd = (int)w25_open("/w25tx.d", O_RDONLY | W25TX_O_DIRECTORY,
                        0);
    n_dr++;
    r = (dfd >= 0) ? w25tx_statx(dfd, "f", 0, W25TX_STATX_ALL,
                                 &a)
                   : -1;
    n_sx++;
    r2 = w25tx_statx(W25TX_AT_FDCWD, w25tx_target, 0,
                     W25TX_STATX_ALL, &b);
    n_sx++;
    eq = (r == 0 && r2 == 0 && w25tx_eq(&a, &b)) ? 1UL : 0UL;
    v_dfr = (dfd >= 0 && r == 0 && r2 == 0 && eq == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx dfr fd=");
    w25tx_i64(&ln, dfd);
    w25_ln_str(&ln, " rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dfr);
    w25_ln_flush(&ln);
    if (!v_dfr)
        fail(&ln, "dfr");

    /* emp -- AT_EMPTY_PATH: statx(dfd, "") names the
     * directory the fd was opened on -- field-equal to a
     * statx on the dir's own path. */
    r = (dfd >= 0) ? w25tx_statx(dfd, "", W25TX_AT_EMPTY_PATH,
                                 W25TX_STATX_ALL, &a)
                   : -1;
    n_sx++;
    r2 = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.d", 0,
                     W25TX_STATX_ALL, &b);
    n_sx++;
    eq = (r == 0 && r2 == 0 && w25tx_eq(&a, &b)) ? 1UL : 0UL;
    v_emp = (r == 0 && r2 == 0 && eq == 1 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR &&
             a.stx_ino != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx emp rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " ino=");
    w25_ln_u32(&ln, a.stx_ino);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_emp);
    w25_ln_flush(&ln);
    if (!v_emp)
        fail(&ln, "emp");

    /* opf -- the O_PATH door: an empty-path fd cannot read
     * or write, but statx(dfd, "", AT_EMPTY_PATH) still
     * answers -- the handle names the inode. */
    {
        int ofd = (int)w25_open(w25tx_target,
                                O_RDONLY | W25TX_O_PATH, 0);
        n_dr++;
        r = (ofd >= 0) ? w25tx_statx(ofd, "",
                                     W25TX_AT_EMPTY_PATH,
                                     W25TX_STATX_ALL, &a)
                       : -1;
        n_sx++;
        if (ofd >= 0) {
            w25_close(ofd);
            n_dr++;
        }
        v_opf = (ofd >= 0 && r == 0 &&
                 (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFREG &&
                 a.stx_ino == reg_ino);
        w25_ln_str(&ln, "veridian-ldd guest: w25tx opf fd=");
        w25tx_i64(&ln, ofd);
        w25_ln_str(&ln, " rc=");
        w25tx_i64(&ln, r);
        w25_ln_str(&ln, " mod=");
        w25tx_oct6(&ln, a.stx_mode);
        w25_ln_str(&ln, " ino=");
        w25_ln_u32(&ln, a.stx_ino);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_opf);
        w25_ln_flush(&ln);
        if (!v_opf)
            fail(&ln, "opf");
    }

    /* bth -- the btime-honesty bound's positive side:
     * request STATX_BTIME on the file. mb=1 iff the result
     * mask carries BTIME; when it does, btime MUST be a
     * real nonzero stamp -- the mask never advertises a
     * field it did not write. */
    r = w25tx_statx(W25TX_AT_FDCWD, w25tx_target, 0,
                    W25TX_STATX_BTIME, &a);
    n_sx++;
    mb = (a.stx_mask & W25TX_STATX_BTIME) ? 1UL : 0UL;
    v_bth = (r == 0 &&
             (mb == 1 ? a.stx_btime.tv_sec > 0
                      : a.stx_btime.tv_sec == 0));
    w25_ln_str(&ln, "veridian-ldd guest: w25tx bth mb=");
    w25_ln_u32(&ln, mb);
    w25_ln_str(&ln, " bt=");
    w25tx_i64(&ln, a.stx_btime.tv_sec);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_bth);
    w25_ln_flush(&ln);
    if (!v_bth)
        fail(&ln, "bth");

    /* nrm -- the request mask narrows the answer, not the
     * floor: asking for STATX_TYPE alone drops the
     * conditional BTIME bit (the request gates which
     * expensive fields get filled) but the kernel still
     * over-returns the unconditional set -- BASIC|MNT_ID
     * ride every answer. adv=1 means the result mask
     * outran the literal ask; the mask itself must equal
     * roo's mask minus the conditional BTIME bit. */
    r = w25tx_statx(W25TX_AT_FDCWD, "/", 0, W25TX_STATX_TYPE,
                    &a);
    n_sx++;
    eq = (r == 0 && a.stx_mask != W25TX_STATX_TYPE &&
          (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
              W25TX_STATX_BASIC_STATS &&
          (a.stx_mask & W25TX_STATX_MNT_ID) != 0 &&
          (a.stx_mask & W25TX_STATX_BTIME) == 0 &&
          a.stx_mask == (roo_mask & ~W25TX_STATX_BTIME))
             ? 1UL : 0UL;
    v_nrm = (r == 0 && eq == 1 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx nrm req=");
    w25tx_hex4(&ln, W25TX_STATX_TYPE);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " adv=");
    w25_ln_u32(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_flush(&ln);
    if (!v_nrm)
        fail(&ln, "nrm");

    /* nbk -- the honesty bound's other side: ask for
     * STATX_BTIME on /proc (no creation time) -- the mask
     * still lacks BTIME and the field reads 0. Asking
     * cannot conjure support. */
    r = w25tx_statx(W25TX_AT_FDCWD, "/proc", 0,
                    W25TX_STATX_BTIME, &a);
    n_sx++;
    v_nbk = (r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mask & W25TX_STATX_BTIME) == 0 &&
             a.stx_btime.tv_sec == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx nbk req=");
    w25tx_hex4(&ln, W25TX_STATX_BTIME);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " bt=");
    w25tx_i64(&ln, a.stx_btime.tv_sec);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nbk);
    w25_ln_flush(&ln);
    if (!v_nbk)
        fail(&ln, "nbk");

    /* mnt -- the size=-configured tmpfs mount: a fresh
     * tmpfs carries the rootfs's same capability mask
     * (tmpfs both) but a NEW stx_mnt_id -- the mask names
     * the fs type, the mnt_id names the instance. */
    mrc = w25tx_mount_tmpfs("/w25tx.t", "size=4m");
    n_mt++;
    if (mrc == 0)
        t_mounted = 1;
    r = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.t", 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    neq = (r == 0 && a.stx_mnt_id != 0 &&
           a.stx_mnt_id != roo_mid) ? 1UL : 0UL;
    v_mnt = (mrc == 0 && r == 0 && a.stx_mask == roo_mask &&
             neq == 1 && a.stx_blksize == 4096 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx mnt mrc=");
    w25tx_i64(&ln, mrc);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " mid=");
    w25_ln_u32(&ln, a.stx_mnt_id);
    w25_ln_str(&ln, " neq=");
    w25_ln_u32(&ln, neq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_flush(&ln);
    if (!v_mnt)
        fail(&ln, "mnt");

    /* cut -- the mount cutover: the SAME path /w25tx.sw
     * answered with the rootfs's mask at mkd; after a
     * ramfs mount lands the identical path reports
     * ramfs's narrower capability (BASIC|MNT_ID, never
     * BTIME) and a new mnt_id -- the mask door watched
     * the superblock swap. nb=1 records whether the swap
     * also narrowed away a real btime. */
    crc = w25tx_mount_ramfs("/w25tx.sw");
    n_mt++;
    if (crc == 0)
        sw_mounted = 1;
    r = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.sw", 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    nb = ((pre_mask & W25TX_STATX_BTIME) != 0 &&
          (a.stx_mask & W25TX_STATX_BTIME) == 0) ? 1UL : 0UL;
    v_cut = (crc == 0 && r == 0 &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mask & W25TX_STATX_BTIME) == 0 &&
             a.stx_btime.tv_sec == 0 &&
             a.stx_mnt_id != 0 && a.stx_mnt_id != pre_mid);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx cut mrc=");
    w25tx_i64(&ln, crc);
    w25_ln_str(&ln, " pre=");
    w25tx_hex4(&ln, pre_mask);
    w25_ln_str(&ln, " post=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " nb=");
    w25_ln_u32(&ln, nb);
    w25_ln_str(&ln, " mid=");
    w25_ln_u32(&ln, a.stx_mnt_id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cut);
    w25_ln_flush(&ln);
    if (!v_cut)
        fail(&ln, "cut");

    /* chr -- /dev/console decodes through the same door:
     * S_IFCHR with the device numbers riding
     * stx_rdev_major/minor (5:1, the console's own pair). */
    r = w25tx_statx(W25TX_AT_FDCWD, "/dev/console", 0,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    v_chr = (r == 0 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFCHR &&
             a.stx_rdev_major == 5 && a.stx_rdev_minor == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx chr rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " rma=");
    w25_ln_u32(&ln, a.stx_rdev_major);
    w25_ln_str(&ln, " rmi=");
    w25_ln_u32(&ln, a.stx_rdev_minor);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_chr);
    w25_ln_flush(&ln);
    if (!v_chr)
        fail(&ln, "chr");

    /* pip -- a pipe end answers the EMPTY_PATH door too:
     * its filesystem is pipefs (no BTIME, no real mount),
     * its type S_IFIFO 010600. */
    pf[0] = -1;
    pf[1] = -1;
    r = w25_pipe(pf);
    if (r == 0) {
        r = w25tx_statx(pf[0], "", W25TX_AT_EMPTY_PATH,
                        W25TX_STATX_ALL, &a);
        n_sx++;
        w25_close(pf[0]);
        w25_close(pf[1]);
    }
    v_pip = (r == 0 &&
             (a.stx_mode & W25TX_S_IFMT) == W25TX_S_IFIFO &&
             (a.stx_mask & W25TX_STATX_BASIC_STATS) ==
                 W25TX_STATX_BASIC_STATS &&
             (a.stx_mask & W25TX_STATX_BTIME) == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx pip rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " mod=");
    w25tx_oct6(&ln, a.stx_mode);
    w25_ln_str(&ln, " msk=");
    w25tx_hex4(&ln, a.stx_mask);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_flush(&ln);
    if (!v_pip)
        fail(&ln, "pip");

    /* The refusal doors -- every rc recorded verbatim and
     * checked against the pinned errno. */

    /* eno -- a path that does not resolve: -ENOENT. */
    r = w25tx_statx(W25TX_AT_FDCWD, "/w25tx.d/no/such/entry",
                    0, W25TX_STATX_ALL, &a);
    n_sx++;
    v_eno = (r == -W25TX_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx eno rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_flush(&ln);
    if (!v_eno)
        fail(&ln, "eno");

    /* enp -- the empty path without AT_EMPTY_PATH names
     * nothing: -ENOENT, not the dirfd's own stat. */
    r = (dfd >= 0) ? w25tx_statx(dfd, "", 0, W25TX_STATX_ALL,
                                 &a)
                   : -1;
    n_sx++;
    v_enp = (dfd >= 0 && r == -W25TX_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx enp rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_enp);
    w25_ln_flush(&ln);
    if (!v_enp)
        fail(&ln, "enp");

    /* ebd -- a closed dirfd names nothing: -EBADF (a real
     * fd value that was closed, not a synthetic -1). */
    {
        int zfd = (int)w25_open("/w25tx.d",
                                O_RDONLY | W25TX_O_DIRECTORY, 0);
        n_dr++;
        if (zfd >= 0) {
            w25_close(zfd);
            n_dr++;
        }
        r = w25tx_statx(zfd, "f", 0, W25TX_STATX_ALL, &a);
        n_sx++;
        v_ebd = (zfd >= 0 && r == -W25TX_EBADF);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25tx ebd rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ebd);
    w25_ln_flush(&ln);
    if (!v_ebd)
        fail(&ln, "ebd");

    /* ent -- a regular-file fd used as a dirfd cannot
     * scope a relative lookup: -ENOTDIR. */
    {
        int efd = (int)w25_open(w25tx_target, O_RDONLY, 0);
        n_dr++;
        r = w25tx_statx(efd, "x", 0, W25TX_STATX_ALL, &a);
        n_sx++;
        if (efd >= 0) {
            w25_close(efd);
            n_dr++;
        }
        v_ent = (efd >= 0 && r == -W25TX_ENOTDIR);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25tx ent rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ent);
    w25_ln_flush(&ln);
    if (!v_ent)
        fail(&ln, "ent");

    /* ein -- two flag-class refusals on the same call: an
     * unknown flag bit (0x80000, above every defined AT_*
     * bit) earns -EINVAL, and so does the contradictory
     * FORCE_SYNC|DONT_SYNC pair (both bits of the
     * AT_STATX_SYNC_TYPE mask set). */
    r = w25tx_statx(W25TX_AT_FDCWD, "/", 0x80000,
                    W25TX_STATX_ALL, &a);
    n_sx++;
    r2 = w25tx_statx(W25TX_AT_FDCWD, "/",
                     W25TX_AT_STATX_FORCE_SYNC |
                         W25TX_AT_STATX_DONT_SYNC,
                     W25TX_STATX_ALL, &b);
    n_sx++;
    v_ein = (r == -W25TX_EINVAL && r2 == -W25TX_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx ein rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25tx_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
    w25_ln_flush(&ln);
    if (!v_ein)
        fail(&ln, "ein");

    /* eft -- the bad-buffer refusal: the copy-out refuses
     * before any field is computed. */
    r = w25tx_statx(W25TX_AT_FDCWD, "/", 0, W25TX_STATX_ALL,
                    (struct w25tx_statx *)1);
    n_sx++;
    v_eft = (r == -W25TX_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx eft rc=");
    w25tx_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
    w25_ln_flush(&ln);
    if (!v_eft)
        fail(&ln, "eft");

    /* cls -- teardown: unlink the link and the file inside
     * /w25tx.d, close the still-open dirfd, umount the
     * tmpfs and the ramfs, rmdir all three dirs. want=
     * recomputes off the recorded mount flags. */
    u_ok = 0;
    want = 2; /* unlink l + f */
    want += 1; /* dfd close */
    want += 3; /* rmdir .d + .t + .sw */
    if (t_mounted)
        want++;
    if (sw_mounted)
        want++;
    r = w25tx_unlink("/w25tx.d/l");
    n_dr++;
    if (r == 0)
        u_ok++;
    r = w25tx_unlink("/w25tx.d/f");
    n_dr++;
    if (r == 0)
        u_ok++;
    if (dfd >= 0 && w25_close(dfd) == 0)
        u_ok++;
    if (t_mounted) {
        n_mt++;
        if (w25tx_umount2("/w25tx.t", 0) == 0) {
            u_ok++;
            t_mounted = 0;
        }
    }
    if (sw_mounted) {
        n_mt++;
        if (w25tx_umount2("/w25tx.sw", 0) == 0) {
            u_ok++;
            sw_mounted = 0;
        }
    }
    r = w25tx_rmdir("/w25tx.d");
    n_dr++;
    if (r == 0)
        u_ok++;
    r = w25tx_rmdir("/w25tx.t");
    n_dr++;
    if (r == 0)
        u_ok++;
    r = w25tx_rmdir("/w25tx.sw");
    n_dr++;
    if (r == 0)
        u_ok++;
    v_cls = (u_ok == want && !t_mounted && !sw_mounted);
    w25_ln_str(&ln, "veridian-ldd guest: w25tx cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: sx= statx calls (twenty-seven:
     * roo + prc + syf + dev + mkd's pre + reg + sln x2 +
     * dfr's pair + emp's pair + opf + bth + nrm + nbk +
     * mnt + cut + chr + pip + eno + enp + ebd + ent +
     * ein x2 + eft), dr= namespace ops (eighteen: mkdir
     * x3 + symlink + mkd's open/close pair + dfr's open +
     * opf's open/close + ebd's open/close + ent's
     * open/close + unlink x2 + rmdir x3 -- cls's dfd close
     * rides u_ok, not the dr ledger, same as statfs),
     * mt= mount + umount2 calls (four). */
    w25_ln_str(&ln, "veridian-ldd guest: w25tx cnt sx=");
    w25_ln_u32(&ln, n_sx);
    w25_ln_str(&ln, " dr=");
    w25_ln_u32(&ln, n_dr);
    w25_ln_str(&ln, " mt=");
    w25_ln_u32(&ln, n_mt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln,
               (unsigned long)(n_sx == 27 && n_dr == 18 &&
                               n_mt == 4));
    w25_ln_flush(&ln);

    ok = v_ini && v_roo && v_prc && v_syf && v_dev && v_mkd &&
         v_reg && v_sln && v_dfr && v_emp && v_opf && v_bth &&
         v_nrm && v_nbk && v_mnt && v_cut && v_chr && v_pip &&
         v_eno && v_enp && v_ebd && v_ent && v_ein && v_eft &&
         v_cls;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, returned fds, buffer fields the kernel
     * wrote -- never a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25tx all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " roo=");
    w25_ln_u32(&ln, (unsigned long)v_roo);
    w25_ln_str(&ln, " prc=");
    w25_ln_u32(&ln, (unsigned long)v_prc);
    w25_ln_str(&ln, " syf=");
    w25_ln_u32(&ln, (unsigned long)v_syf);
    w25_ln_str(&ln, " dev=");
    w25_ln_u32(&ln, (unsigned long)v_dev);
    w25_ln_str(&ln, " mkd=");
    w25_ln_u32(&ln, (unsigned long)v_mkd);
    w25_ln_str(&ln, " reg=");
    w25_ln_u32(&ln, (unsigned long)v_reg);
    w25_ln_str(&ln, " sln=");
    w25_ln_u32(&ln, (unsigned long)v_sln);
    w25_ln_str(&ln, " dfr=");
    w25_ln_u32(&ln, (unsigned long)v_dfr);
    w25_ln_str(&ln, " emp=");
    w25_ln_u32(&ln, (unsigned long)v_emp);
    w25_ln_str(&ln, " opf=");
    w25_ln_u32(&ln, (unsigned long)v_opf);
    w25_ln_str(&ln, " bth=");
    w25_ln_u32(&ln, (unsigned long)v_bth);
    w25_ln_str(&ln, " nrm=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_str(&ln, " nbk=");
    w25_ln_u32(&ln, (unsigned long)v_nbk);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_str(&ln, " cut=");
    w25_ln_u32(&ln, (unsigned long)v_cut);
    w25_ln_str(&ln, " chr=");
    w25_ln_u32(&ln, (unsigned long)v_chr);
    w25_ln_str(&ln, " pip=");
    w25_ln_u32(&ln, (unsigned long)v_pip);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_str(&ln, " enp=");
    w25_ln_u32(&ln, (unsigned long)v_enp);
    w25_ln_str(&ln, " ebd=");
    w25_ln_u32(&ln, (unsigned long)v_ebd);
    w25_ln_str(&ln, " ent=");
    w25_ln_u32(&ln, (unsigned long)v_ent);
    w25_ln_str(&ln, " ein=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
    w25_ln_str(&ln, " eft=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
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
