/* w25-flock-init -- the guest-side POSIX advisory record-locking
 * driver for the w25-fcntl-lock lane. Runs as /init inside the
 * packed cpio (the w25-unix/w25-fd/w25-fifo precedent: a tiny
 * static persona, no busybox), driving the guest kernel's
 * fcntl record-lock path end to end for the first time as a
 * dedicated path:
 *
 *   mount /dev/vda1 (the ext2 image staged as the `disk.img`
 *     cpio member) RW on /tmp
 *   open("/tmp/w25lkf", O_RDWR|O_CREAT|O_TRUNC, 0644) + a 32
 *     byte payload write -- a real file inside the mounted
 *     filesystem's namespace (record locks key on the inode)
 *   parent F_SETLK F_WRLCK [0,8) -> rc=0
 *   fork -> the child opens its OWN description of the file:
 *     F_SETLK F_WRLCK [0,8) -> -EAGAIN (record locks are not
 *       inherited across fork, so the parent's lock is a
 *       foreign owner blocking this attempt)
 *     F_GETLK [0,8) -> F_WRLCK ls=0 ll=8 pid=1 (the blocking
 *       lock's owner reported to the would-be-waiting side)
 *     F_SETLKW F_WRLCK [0,8) -> BLOCKS in the kernel's lock
 *       wait queue -- the parent's /proc/<pid>/stat sample
 *       reads state S inside the wait -- the parent's
 *       F_SETLK F_UNLCK [0,8) is what releases it -> rc=0
 *       (the child owns [0,8) now)
 *     split: child F_UNLCK [3,5) -> the kernel splits the
 *       range into [0,3) and [5,8); the parent's F_GETLK
 *       probes read the hole [3,5) as F_UNLCK and the two
 *       edge locks as F_WRLCK ls=0 ll=3 / hs=5 hl=3, both
 *       owned by the child
 *     merge: child F_SETLK F_WRLCK [3,5) -> the kernel
 *       coalesces the three ranges back into one [0,8); the
 *       parent's F_GETLK [0,8) reads ONE lock ls=0 ll=8
 *   OFD leg on the parent (disjoint range [16,24) so the
 *     child's POSIX lock never enters the probes): fd2
 *     F_OFD_SETLK -> 0; fd3 -- a DIFFERENT open file
 *     description of the same file, same process --
 *     F_OFD_SETLK on the same range -> -EAGAIN (the honest
 *     OFD verdict: ownership is per-description, NOT
 *     per-process like the POSIX locks); fd3 F_OFD_GETLK
 *     -> F_WRLCK l_pid=-1 (a description owns it, so no
 *     process id exists to report); fd2 F_OFD_GETLK on its
 *     own range -> F_UNLCK (an own-description lock never
 *     conflicts); fd2 F_OFD_SETLK again -> 0 (idempotent
 *     on the owning description)
 *   child exits 7; parent wait4s; `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25lz`
 * prefix. Parent marks emit under `w25lk`, child marks under
 * `w25lc` (the w25fp/w25fc split) -- both join the leg's
 * per-stage census.
 *
 * Mark interleave is impossible by construction, the w25-proc
 * pipe-door pattern: one `go` pipe + one `ack` pipe gate every
 * emission -- the child only emits while the parent is parked
 * inside a blocking read/F_GETLK-probe-free window, and the
 * parent only emits while the child is parked inside a
 * blocking go-read/F_SETLKW (or dead). The child's `wkw`
 * report itself waits for a `go` byte queued AFTER the
 * parent's `unl` mark flushes (the wake is causally behind
 * the unlock; the go byte is what keeps the report behind
 * the parent's emission on the wire too -- the same class
 * the fifo lane's `w2r`-behind-`pol` gate fixed). Wire
 * order is therefore the causal order:
 *
 *   init < pw < mnt < opn < lk1 < frk < cnf < own < lkw <
 *     chk < unl < wkw < spx < spl < mgx < mrg < ofd < rep < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-fd/w25-fifo.
 */
#include "w25-flock-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25lz` prefix so a garbled byte can never
 * bend the leg's per-stage census. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25lz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25lz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25lz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25lz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN returns
 * ARE the evidence, so they print verbatim (-11); the OFD
 * owner-less l_pid prints -1. */
static void lk_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Wait for the virtio partition to appear under devtmpfs (the
 * driver's MBR scan runs async to init's start). */
static int lk_wait_blk(void)
{
    int tries = 0;
    long fd;
    for (;;) {
        fd = w25_open("/dev/vda1", O_RDONLY | O_NONBLOCK, 0);
        if (fd >= 0) {
            w25_close((int)fd);
            return tries;
        }
        if (++tries > 200)
            return -1;
        w25_nanosleep(0, 100000000);
    }
}

/* Read /proc/<pid>/stat and return the state char (field 3,
 * after the LAST ')' -- comm can contain ')'-like bytes). */
static char lk_proc_state(long pid)
{
    char path[32];
    char buf[512];
    int i = 0, last = -1;
    long fd, n;
    long p = pid;

    {
        char *s = path;
        const char *t = "/proc/";
        while (*t)
            *s++ = *t++;
        if (p == 0) {
            *s++ = '0';
        } else {
            char d[16];
            int k = 0;
            while (p) {
                d[k++] = (char)('0' + (p % 10));
                p /= 10;
            }
            while (k)
                *s++ = d[--k];
        }
        t = "/stat";
        while (*t)
            *s++ = *t++;
        *s = 0;
    }

    fd = w25_open(path, O_RDONLY, 0);
    if (fd < 0)
        return '?';
    n = w25_read((int)fd, buf, sizeof(buf) - 1);
    w25_close((int)fd);
    if (n <= 0)
        return '?';
    buf[n] = 0;
    for (i = 0; i < n; i++)
        if (buf[i] == ')')
            last = i;
    if (last < 0 || last + 2 >= n)
        return '?';
    return buf[last + 2];
}

/* One F_GETLK / F_OFD_GETLK probe: the kernel overwrites `fl`
 * with the first lock that would block a WRLCK acquire of
 * [start,len) -- or F_UNLCK when nothing conflicts. Returns
 * the fcntl rc; the reported fields land in the outs. */
static long lk_getlk(int fd, long cmd, long start, long len,
                     long *typ, long *ls, long *ll, long *pid)
{
    struct w25_flock fl;
    long rc;
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = start;
    fl.l_len = len;
    fl.l_pid = 0;
    fl.__pad = 0;
    rc = w25_fcntl(fd, cmd, &fl);
    *typ = fl.l_type;
    *ls = fl.l_start;
    *ll = fl.l_len;
    *pid = fl.l_pid;
    return rc;
}

/* The child's own copy of the shared line builder -- emission
 * only ever happens while the parent is parked on a blocking
 * read/ack, so both sides share the same buffer discipline
 * without sharing the buffer. */
static void child_run(int go_r, int ack_w)
{
    static struct w25_ln ln;
    char one = 0;
    long fd, rc, typ, ls, ll, pid;
    struct w25_flock fl;
    int cnf_ok, own_ok, wkw_ok, spx_ok, mgx_ok;

    ln.n = 0;

    /* The child's OWN open file description -- record locks
     * are not inherited across fork(), so the parent's held
     * [0,8) is a foreign lock to this side. */
    fd = w25_open("/tmp/w25lkf", O_RDWR, 0);

    /* Phase 1, gated by go: F_SETLK conflict. The parent holds
     * F_WRLCK [0,8); the nonblocking attempt must return
     * -EAGAIN (POSIX says an immediate failure, not a wait). */
    w25_read(go_r, &one, 1);
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 0;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    rc = w25_fcntl((int)fd, W25_F_SETLK, &fl);
    cnf_ok = rc == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25lc cnf rc=");
    lk_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cnf_ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 2, gated by go: F_GETLK owner report -- the first
     * lock that would block this side's [0,8) acquire is the
     * parent's: F_WRLCK over [0,8), l_pid = the owner's pid
     * (the parent, init's pid 1). */
    w25_read(go_r, &one, 1);
    rc = lk_getlk((int)fd, W25_F_GETLK, 0, 8, &typ, &ls, &ll, &pid);
    own_ok = rc == 0 && typ == W25_F_WRLCK && ls == 0 && ll == 8 &&
             pid == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25lc own typ=");
    lk_ln_long(&ln, typ);
    w25_ln_str(&ln, " ls=");
    lk_ln_long(&ln, ls);
    w25_ln_str(&ln, " ll=");
    lk_ln_long(&ln, ll);
    w25_ln_str(&ln, " pid=");
    lk_ln_long(&ln, pid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)own_ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 3, gated by go: emit `lkw`, ack, then F_SETLKW --
     * this call BLOCKS in the kernel's lock wait queue while
     * the parent still holds [0,8). The parent's `chk` mark is
     * the /proc sample of this side state-S inside the wait;
     * the parent's `unl` mark is the unlock that wakes it. */
    w25_read(go_r, &one, 1);
    w25_mark("veridian-ldd guest: w25lc lkw\n");
    w25_write(ack_w, "a", 1);
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 0;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    rc = w25_fcntl((int)fd, W25_F_SETLKW, &fl);
    /* Returned -- this side owns [0,8) now. go4 is queued
     * behind the parent's `unl` emission, so this report can
     * never race it on the wire. */
    w25_read(go_r, &one, 1);
    wkw_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lc wkw rc=");
    lk_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)wkw_ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 5, gated by go: split -- unlock the middle [3,5)
     * of this side's [0,8); the kernel splits the held range
     * into [0,3) and [5,8). The parent's `spl` probes are the
     * witness (hole F_UNLCK, both edges F_WRLCK len 3). */
    w25_read(go_r, &one, 1);
    fl.l_type = W25_F_UNLCK;
    fl.l_whence = 0;
    fl.l_start = 3;
    fl.l_len = 2;
    fl.l_pid = 0;
    fl.__pad = 0;
    rc = w25_fcntl((int)fd, W25_F_SETLK, &fl);
    spx_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lc spx rc=");
    lk_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)spx_ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 6, gated by go: merge -- re-lock the hole [3,5);
     * the kernel coalesces [0,3)+[3,5)+[5,8) back into one
     * [0,8). The parent's `mrg` probe is the witness (one
     * lock, len 8). */
    w25_read(go_r, &one, 1);
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 3;
    fl.l_len = 2;
    fl.l_pid = 0;
    fl.__pad = 0;
    rc = w25_fcntl((int)fd, W25_F_SETLK, &fl);
    mgx_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lc mgx rc=");
    lk_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mgx_ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 7, gated by go: the parent's `mrg` probe reads
     * this side's merged lock, so this side must hold it --
     * park on go7 (queued behind the parent's `mrg`/`ofd`
     * marks), then exit 7 for the reap verdict. */
    w25_read(go_r, &one, 1);
    w25_exit_group(7);
}

void w25_main(void)
{
    static struct w25_ln ln;
    int go[2], ack[2];
    char ch;
    long c, tries;
    long mrc, ofd, wn, flk, ulk;
    long g1, g2, g3, g4;
    long mt, lt, ls, ll, lp, ht, hs, hl, hp;
    long mtyp, mls, mll, mpid;
    long fd2, fd3, s1, s2, s3, ux, g, gt, gp, v, gv;
    struct w25_flock fl;
    int st = 0;
    char pst = '?';
    int pw_ok, mnt_ok, opn_ok, lk1_ok, frk_ok, chk_ok, unl_ok;
    int spl_ok, mrg_ok, ofd_ok, rep_ok, ok;
    long w;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25lk init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- mount leg: the ext2 image on the virtio-blk device -- */
    tries = lk_wait_blk();
    pw_ok = tries >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk pw tries=");
    lk_ln_long(&ln, tries);
    w25_ln_flush(&ln);
    if (!pw_ok) {
        w25_mark("veridian-ldd guest: w25lk pw fail\n");
        park();
    }

    /* RW mount: the lock-probe file must live on it. The ext2
     * layout reads fine under the guest's ext4 driver (the
     * w25-mount/w25-fileio/w25-fifo precedent: no ext2 driver
     * in the buildroot kernel, ext4 covers the family). */
    mrc = w25_mount("/dev/vda1", "/tmp", "ext4", 0);
    mnt_ok = mrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk mnt rc=");
    lk_ln_long(&ln, mrc);
    w25_ln_str(&ln, " dev=vda1 fstype=ext4");
    w25_ln_flush(&ln);
    if (!mnt_ok) {
        w25_mark("veridian-ldd guest: w25lk mnt fail\n");
        park();
    }

    /* --- open leg: a real file on the mounted ext2 ---------- */
    ofd = w25_open("/tmp/w25lkf", O_RDWR | W25_O_CREAT | W25_O_TRUNC,
                   0644);
    wn = -1;
    if (ofd >= 0)
        wn = w25_write((int)ofd, "W25LK-RANGE-DATA-0123456789abcdef",
                       32);
    opn_ok = ofd >= 0 && wn == 32;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk opn fd=");
    lk_ln_long(&ln, ofd);
    w25_ln_str(&ln, " wrt=");
    lk_ln_long(&ln, wn);
    w25_ln_flush(&ln);
    if (!opn_ok) {
        w25_mark("veridian-ldd guest: w25lk opn fail\n");
        park();
    }

    /* --- lk1 leg: the parent's F_WRLCK [0,8) ----------------- */
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 0;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    flk = w25_fcntl((int)ofd, W25_F_SETLK, &fl);
    lk1_ok = flk == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk lk1 rc=");
    lk_ln_long(&ln, flk);
    w25_ln_flush(&ln);
    if (!lk1_ok) {
        w25_mark("veridian-ldd guest: w25lk lk1 fail\n");
        park();
    }

    /* --- rendezvous leg -------------------------------------- */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25lk pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25lk frk fail\n");
        park();
    }
    if (c == 0)
        child_run(go[0], ack[1]);
    frk_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk frk rc=");
    lk_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* cnf + own rounds: the child's -EAGAIN conflict attempt
     * and its F_GETLK owner report emit while this side parks
     * on the ack reads. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    /* lkw round: release the child's pre-block mark + ack, then
     * the child enters F_SETLKW. This side's `chk` provably
     * samples the child INSIDE the lock wait -- poll
     * /proc/<pid>/stat until the state char settles into S
     * (the go3 ack lands only after `lkw` flushed, and the
     * child does nothing between the ack and the syscall). */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    tries = 0;
    for (;;) {
        pst = lk_proc_state(c);
        if (pst != 'R' || ++tries > 40)
            break;
        w25_nanosleep(0, 25000000);
    }
    chk_ok = pst == 'S';
    w25_ln_str(&ln, "veridian-ldd guest: w25lk chk st=");
    if (pst == '?') {
        w25_ln_str(&ln, "?");
    } else {
        char s2[2];
        s2[0] = pst;
        s2[1] = 0;
        w25_ln_str(&ln, s2);
    }
    w25_ln_str(&ln, " tr=");
    w25_ln_u32(&ln, (unsigned long)tries);
    w25_ln_flush(&ln);

    /* The unlock: this is the wake -- the child's blocked
     * F_SETLKW returns only because this F_UNLCK lands.
     * `unl` flushes before go4 is written, so the child's
     * `wkw` report provably follows it on the wire. */
    fl.l_type = W25_F_UNLCK;
    fl.l_whence = 0;
    fl.l_start = 0;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    ulk = w25_fcntl((int)ofd, W25_F_SETLK, &fl);
    unl_ok = ulk == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk unl rc=");
    lk_ln_long(&ln, ulk);
    w25_ln_flush(&ln);

    /* wkw round: the go byte releases the child's report emit
     * (its F_SETLKW already returned on the unlock); the ack
     * lands after `wkw` flushed. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    /* spx round: release the child's split unlock, then probe
     * the three subranges -- the hole [3,5) must read
     * F_UNLCK while the edges [0,3) and [5,8) still read
     * F_WRLCK, each report's l_pid naming the child. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    g1 = lk_getlk((int)ofd, W25_F_GETLK, 3, 2, &mt, &mls, &mll,
                  &mpid);
    g2 = lk_getlk((int)ofd, W25_F_GETLK, 0, 3, &lt, &ls, &ll, &lp);
    g3 = lk_getlk((int)ofd, W25_F_GETLK, 5, 8, &ht, &hs, &hl, &hp);
    spl_ok = g1 == 0 && g2 == 0 && g3 == 0 && mt == W25_F_UNLCK &&
             lt == W25_F_WRLCK && ls == 0 && ll == 3 && lp == c &&
             ht == W25_F_WRLCK && hs == 5 && hl == 3 && hp == c;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk spl mt=");
    lk_ln_long(&ln, mt);
    w25_ln_str(&ln, " lt=");
    lk_ln_long(&ln, lt);
    w25_ln_str(&ln, " ls=");
    lk_ln_long(&ln, ls);
    w25_ln_str(&ln, " ll=");
    lk_ln_long(&ln, ll);
    w25_ln_str(&ln, " lp=");
    lk_ln_long(&ln, lp);
    w25_ln_str(&ln, " ht=");
    lk_ln_long(&ln, ht);
    w25_ln_str(&ln, " hs=");
    lk_ln_long(&ln, hs);
    w25_ln_str(&ln, " hl=");
    lk_ln_long(&ln, hl);
    w25_ln_str(&ln, " hp=");
    lk_ln_long(&ln, hp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)spl_ok);
    w25_ln_flush(&ln);

    /* mgx round: release the child's hole re-lock, then the
     * merge probe -- F_GETLK [0,8) must read ONE lock ls=0
     * ll=8 owned by the child (an unmerged pair would report
     * the first edge's ll=3). */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    g4 = lk_getlk((int)ofd, W25_F_GETLK, 0, 8, &mtyp, &mls, &mll,
                  &mpid);
    mrg_ok = g4 == 0 && mtyp == W25_F_WRLCK && mls == 0 &&
             mll == 8 && mpid == c;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk mrg typ=");
    lk_ln_long(&ln, mtyp);
    w25_ln_str(&ln, " ls=");
    lk_ln_long(&ln, mls);
    w25_ln_str(&ln, " ll=");
    lk_ln_long(&ln, mll);
    w25_ln_str(&ln, " pid=");
    lk_ln_long(&ln, mpid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mrg_ok);
    w25_ln_flush(&ln);

    /* --- OFD leg: per-DESCRIPTION ownership verdict -----------
     * Two fresh opens of the same file = two descriptions in
     * the SAME process. The OFD lock on fd2 conflicts with an
     * F_OFD_SETLK on fd3 anyway (ownership is not per-process
     * like the POSIX locks are); fd3's F_OFD_GETLK reports the
     * conflict with l_pid=-1 (a description, not a process,
     * owns it); fd2's own F_OFD_GETLK reads F_UNLCK (an own-
     * -description lock never conflicts); the idempotent
     * re-set + the release ride fd2. Disjoint range [16,24)
     * keeps the child's POSIX [0,8) out of every probe. */
    fd2 = w25_open("/tmp/w25lkf", O_RDWR, 0);
    fd3 = w25_open("/tmp/w25lkf", O_RDWR, 0);
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 16;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    s1 = w25_fcntl((int)fd2, W25_F_OFD_SETLK, &fl);
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 16;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    s2 = w25_fcntl((int)fd3, W25_F_OFD_SETLK, &fl);
    g = lk_getlk((int)fd3, W25_F_OFD_GETLK, 16, 8, &gt, &mls, &mll,
                 &gp);
    v = lk_getlk((int)fd2, W25_F_OFD_GETLK, 16, 8, &gv, &mls, &mll,
                 &mpid);
    fl.l_type = W25_F_WRLCK;
    fl.l_whence = 0;
    fl.l_start = 16;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    s3 = w25_fcntl((int)fd2, W25_F_OFD_SETLK, &fl);
    fl.l_type = W25_F_UNLCK;
    fl.l_whence = 0;
    fl.l_start = 16;
    fl.l_len = 8;
    fl.l_pid = 0;
    fl.__pad = 0;
    ux = w25_fcntl((int)fd2, W25_F_OFD_SETLK, &fl);
    ofd_ok = fd2 >= 0 && fd3 >= 0 && s1 == 0 && s2 == -W25_EAGAIN &&
             g == 0 && gt == W25_F_WRLCK && gp == -1 && v == 0 &&
             gv == W25_F_UNLCK && s3 == 0 && ux == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25lk ofd s1=");
    lk_ln_long(&ln, s1);
    w25_ln_str(&ln, " s2=");
    lk_ln_long(&ln, s2);
    w25_ln_str(&ln, " gt=");
    lk_ln_long(&ln, gt);
    w25_ln_str(&ln, " gp=");
    lk_ln_long(&ln, gp);
    w25_ln_str(&ln, " gv=");
    lk_ln_long(&ln, gv);
    w25_ln_str(&ln, " s3=");
    lk_ln_long(&ln, s3);
    w25_ln_str(&ln, " ux=");
    lk_ln_long(&ln, ux);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ofd_ok);
    w25_ln_flush(&ln);

    /* Reap the child: go7 releases its exit(7); exit code 7 is
     * the distinct verdict a well-formed run carries. */
    w25_write(go[1], "g", 1);
    st = 0;
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rep_ok = (w == c) && exited && xst == 7;
        w25_ln_str(&ln, "veridian-ldd guest: w25lk rep rc=");
        lk_ln_long(&ln, w);
        w25_ln_str(&ln, " st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_flush(&ln);
    }

    ok = pw_ok && mnt_ok && opn_ok && lk1_ok && frk_ok && chk_ok &&
         unl_ok && spl_ok && mrg_ok && ofd_ok && rep_ok;
    /* Every `all` field derives from a recorded event: the
     * mount/open/lock/unlock rcs, the /proc state sample, the
     * F_GETLK probe fields, the OFD verdict fields, and the
     * child's exit status. */
    w25_ln_str(&ln, "veridian-ldd guest: w25lk all pw=");
    w25_ln_u32(&ln, (unsigned long)pw_ok);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_str(&ln, " opn=");
    w25_ln_u32(&ln, (unsigned long)opn_ok);
    w25_ln_str(&ln, " lk1=");
    w25_ln_u32(&ln, (unsigned long)lk1_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " chk=");
    w25_ln_u32(&ln, (unsigned long)chk_ok);
    w25_ln_str(&ln, " unl=");
    w25_ln_u32(&ln, (unsigned long)unl_ok);
    w25_ln_str(&ln, " spl=");
    w25_ln_u32(&ln, (unsigned long)spl_ok);
    w25_ln_str(&ln, " mrg=");
    w25_ln_u32(&ln, (unsigned long)mrg_ok);
    w25_ln_str(&ln, " ofd=");
    w25_ln_u32(&ln, (unsigned long)ofd_ok);
    w25_ln_str(&ln, " rep=");
    w25_ln_u32(&ln, (unsigned long)rep_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * sets the call-site parity by hand. */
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
