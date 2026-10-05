/* w25-fifo-init -- the guest-side named-pipe driver for the
 * w25-fifo-pipe lane. Runs as /init inside the packed cpio (the
 * w25-unix/w25-fd precedent: a tiny static persona, no busybox),
 * driving the guest kernel's FIFO path end to end for the first
 * time as a dedicated path:
 *
 *   mount /dev/vda1 (the ext2 image staged as the `disk.img`
 *     cpio member) RW on /tmp
 *   mknod("/tmp/w25fp", S_IFIFO|0644) + mknod("/tmp/w25fq", ...)
 *     on the mounted filesystem -- the namespace rendezvous a
 *     socketpair never exercises
 *   stat: st_mode & S_IFMT == S_IFIFO on both nodes
 *   fork -> child emits `orw` then open(fifo1, O_RDONLY) which
 *     BLOCKS -- no writer exists; the parent's /proc/<pid>/stat
 *     poll shows the child in state S (sleeping inside open)
 *     before the parent's O_WRONLY open wakes it; the payload
 *     "W25FP-A2B" crosses parent->child byte-exact
 *   second fifo: parent holds O_RDONLY|O_NONBLOCK; with the
 *     child's O_WRONLY open but nothing written, read is
 *     -EAGAIN (not EOF -- a writer exists); the child's
 *     "W25FP-B2A" write is what the parent's poll reports as
 *     POLLIN; read drains it byte-exact -- bidirectional
 *     byte-stream evidence across two filesystem-namespace nodes
 *   child exits 7; parent wait4s; `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25fz`
 * prefix. Parent marks emit under `w25fp`, child marks under
 * `w25fc` (the w25pl/w25pc/w25ph split) -- both join the leg's
 * per-stage census. NOTE: the w25-fileio-persist sibling lane
 * owns the `w25fp-`-dash namespace (w25fp-mnt-rc= et al.) and
 * its own earlier `w25fp done: img=` census print; this lane's
 * space-form `w25fp <stage>` needles never match its lines and
 * this lane's `w25fp done: ini=` census prints strictly after
 * it, so the first-occurrence pins hold both ways.
 *
 * Mark interleave is impossible by construction, the w25-proc
 * pipe-door pattern: one `go` pipe + one `ack` pipe gate every
 * emission -- the child only emits while the parent is parked
 * inside a blocking read/poll, and the parent only emits while
 * the child is parked inside a blocking go-read/open/fifo-read
 * (or dead). Wire order is therefore the causal order:
 *
 *   orw < chk(st=S) < opw < wrr < ord < rdd < nbr < o2w
 *     < nbb(-EAGAIN) < pol(POLLIN) < w2r < b2a < rep < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-fd.
 */
#include "w25-fifo-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25fz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25fz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25fz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25fz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25fz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN return
 * IS the evidence, so it prints verbatim (-11). */
static void fp_ln_long(struct w25_ln *l, long v)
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
static int fp_wait_blk(void)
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
static char fp_proc_state(long pid)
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

/* The child's own copy of the shared line builder -- emission
 * only ever happens while the parent is parked on a blocking
 * read/poll, so both sides share the same buffer discipline
 * without sharing the buffer. */
static void child_run(int go_r, int ack_w)
{
    static struct w25_ln ln;
    char b[32];
    char one = 0;
    long fd, n;
    int i, ok;
    static const char *const A2B = "W25FP-A2B";
    static const char *const B2A = "W25FP-B2A";

    ln.n = 0;

    /* Phase 1: gated by go -- the parent's `frk` is on the wire.
     * Emit `orw`, ack it, then open the read end: no writer
     * exists yet, so the open BLOCKS until the parent's
     * O_WRONLY open wakes it -- the parent's `chk` mark reads
     * this task's state as S in the window. */
    w25_read(go_r, &one, 1);
    w25_mark("veridian-ldd guest: w25fc orw\n");
    w25_write(ack_w, "a", 1);
    fd = w25_open("/tmp/w25fp", O_RDONLY, 0);

    /* The open returned (a writer arrived); read the payload.
     * The read blocks until the parent's write lands. */
    n = -1;
    if (fd >= 0)
        n = w25_read((int)fd, b, sizeof(b));

    /* Phase 2: gated by go -- the parent's `opw`/`wrr` marks are
     * on the wire. Report the open + read results byte-exact. */
    w25_read(go_r, &one, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fc ord fd=");
    w25_ln_u32(&ln, fd < 0 ? 0 : (unsigned long)fd);
    w25_ln_flush(&ln);
    ok = 0;
    if (n == 9) {
        ok = 1;
        for (i = 0; i < 9; i++)
            if (b[i] != A2B[i])
                ok = 0;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25fc rdd n=");
    fp_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 3: gated by go -- open the SECOND fifo's write end
     * (the parent's nonblocking reader already holds it open,
     * so this returns immediately), report it, ack, wait. */
    w25_read(go_r, &one, 1);
    w25_close((int)fd);
    fd = w25_open("/tmp/w25fq", O_WRONLY, 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fc o2w fd=");
    w25_ln_u32(&ln, fd < 0 ? 0 : (unsigned long)fd);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 4: gated by go -- the parent's `nbb` EAGAIN mark is
     * on the wire and the parent is parked in poll. The write
     * below is what poll reports as POLLIN. The mark itself
     * waits for a SECOND go byte: poll wakes the parent the
     * instant the write lands, so emitting now would race the
     * parent's `pol` mark on the same wire (the first cut of
     * this phase shredded both heads -- `pol=0 w2r=0` on an
     * otherwise-passing run). */
    w25_read(go_r, &one, 1);
    n = -1;
    if (fd >= 0)
        n = w25_write((int)fd, B2A, 9);
    w25_read(go_r, &one, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fc w2r n=");
    fp_ln_long(&ln, n);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(7);
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_stat st1, st2;
    struct w25_pollfd pfd;
    int go[2], ack[2];
    char b[32];
    char ch;
    long mrc, krc, src, ofd, nfd, wn, nbb, pol, bn, w;
    long c, tries;
    int st = 0;
    char pst = '?';
    int pw_ok, mnt_ok, mkn_ok, stt_ok, frk_ok, chk_ok, opw_ok;
    int wrr_ok, nbr_ok, nbb_ok, pol_ok, b2a_ok, rep_ok, ok;
    int fifo1, fifo2;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25fp init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- mount leg: the ext2 image on the virtio-blk device -- */
    tries = fp_wait_blk();
    pw_ok = tries >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp pw tries=");
    fp_ln_long(&ln, tries);
    w25_ln_flush(&ln);
    if (!pw_ok) {
        w25_mark("veridian-ldd guest: w25fp pw fail\n");
        park();
    }

    /* RW mount: mknod must be able to create the node on it.
     * The ext2 layout reads fine under the guest's ext4 driver
     * (the w25-mount/w25-fileio precedent: no ext2 driver in
     * the buildroot kernel, ext4 covers the family). */
    mrc = w25_mount("/dev/vda1", "/tmp", "ext4", 0);
    mnt_ok = mrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp mnt rc=");
    fp_ln_long(&ln, mrc);
    w25_ln_str(&ln, " dev=vda1 fstype=ext4");
    w25_ln_flush(&ln);
    if (!mnt_ok) {
        w25_mark("veridian-ldd guest: w25fp mnt fail\n");
        park();
    }

    /* --- mknod leg: two FIFO nodes on the mounted ext2 ------- */
    krc = w25_mknod("/tmp/w25fp", W25_S_IFIFO | 0644, 0);
    if (krc == 0)
        krc = w25_mknod("/tmp/w25fq", W25_S_IFIFO | 0644, 0);
    mkn_ok = krc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp mkn rc=");
    fp_ln_long(&ln, krc);
    w25_ln_flush(&ln);
    if (!mkn_ok) {
        w25_mark("veridian-ldd guest: w25fp mkn fail\n");
        park();
    }

    /* stat both nodes: st_mode & S_IFMT == S_IFIFO on each is
     * the in-filesystem proof that the namespace rendezvous
     * points exist as FIFO nodes, not anonymous objects. */
    src = w25_stat("/tmp/w25fp", &st1);
    fifo1 = 0;
    if (src == 0)
        fifo1 = (st1.st_mode & W25_S_IFMT) == W25_S_IFIFO;
    src = w25_stat("/tmp/w25fq", &st2);
    fifo2 = 0;
    if (src == 0)
        fifo2 = (st2.st_mode & W25_S_IFMT) == W25_S_IFIFO;
    stt_ok = fifo1 && fifo2;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp stt m1=");
    w25_ln_hex8(&ln, (unsigned long)st1.st_mode);
    w25_ln_str(&ln, " m2=");
    w25_ln_hex8(&ln, (unsigned long)st2.st_mode);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)stt_ok);
    w25_ln_flush(&ln);
    if (!stt_ok) {
        w25_mark("veridian-ldd guest: w25fp stt fail\n");
        park();
    }

    /* --- rendezvous leg -------------------------------------- */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25fp pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25fp frk fail\n");
        park();
    }
    if (c == 0)
        child_run(go[0], ack[1]);
    frk_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp frk rc=");
    fp_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* Release the child to its `orw` mark + blocking open; the
     * ack lands only after the mark is on the wire, so this
     * side's `chk` provably samples the child INSIDE (or just
     * about to enter) the reader open -- poll /proc/<pid>/stat
     * until the state char settles into S. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    tries = 0;
    for (;;) {
        pst = fp_proc_state(c);
        if (pst != 'R' || ++tries > 40)
            break;
        w25_nanosleep(0, 25000000);
    }
    chk_ok = pst == 'S';
    w25_ln_str(&ln, "veridian-ldd guest: w25fp chk st=");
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

    /* The writer open: this is the rendezvous -- the child's
     * blocked O_RDONLY open wakes only because this O_WRONLY
     * lands. */
    ofd = w25_open("/tmp/w25fp", O_WRONLY, 0);
    opw_ok = ofd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp opw fd=");
    w25_ln_u32(&ln, ofd < 0 ? 0 : (unsigned long)ofd);
    w25_ln_flush(&ln);
    if (!opw_ok) {
        w25_mark("veridian-ldd guest: w25fp opw fail\n");
        park();
    }

    /* The payload: 9 bytes, byte-exact on the child's read. The
     * child is parked on its fifo read until this lands. */
    wn = w25_write((int)ofd, "W25FP-A2B", 9);
    wrr_ok = wn == 9;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp wrr n=");
    fp_ln_long(&ln, wn);
    w25_ln_flush(&ln);

    /* Let the child report ord/rdd while this side parks on
     * ack, then open fifo2's read end NONBLOCK: returns at once
     * even with no writer (the O_RDONLY|O_NONBLOCK carve-out). */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    nfd = w25_open("/tmp/w25fq", O_RDONLY | O_NONBLOCK, 0);
    nbr_ok = nfd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp nbr fd=");
    w25_ln_u32(&ln, nfd < 0 ? 0 : (unsigned long)nfd);
    w25_ln_flush(&ln);
    if (!nbr_ok) {
        w25_mark("veridian-ldd guest: w25fp nbr fail\n");
        park();
    }

    /* The child opens fifo2's write end now (a reader exists,
     * so it returns at once) and acks; this side then reads an
     * EMPTY fifo that HAS a writer: POSIX says -EAGAIN, not 0
     * (EOF wants zero writers). */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    nbb = w25_read((int)nfd, b, sizeof(b));
    nbb_ok = nbb == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25fp nbb rc=");
    fp_ln_long(&ln, nbb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nbb_ok);
    w25_ln_flush(&ln);

    /* The readiness wait: poll the nonempty-writer fifo while
     * the child writes -- pre= samples the fd immediately
     * (timeout 0, expected empty: the child is still gated),
     * then the blocking poll parks until the write lands as
     * POLLIN. */
    pfd.fd = (int)nfd;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    {
        struct w25_pollfd pre;
        long prn;
        pre.fd = (int)nfd;
        pre.events = W25_POLLIN;
        pre.revents = 0;
        prn = w25_poll(&pre, 1, 0);
        w25_write(go[1], "g", 1);
        pol = w25_poll(&pfd, 1, 10000);
        w25_ln_str(&ln, "veridian-ldd guest: w25fp pol pre=");
        fp_ln_long(&ln, prn);
        w25_ln_str(&ln, " n=");
        fp_ln_long(&ln, pol);
        w25_ln_str(&ln, " ev=");
        w25_ln_u32(&ln, (unsigned long)(pfd.revents & W25_POLLIN));
        w25_ln_flush(&ln);
    }
    pol_ok = pol >= 1 && (pfd.revents & W25_POLLIN);

    /* `pol` is flushed; release the child's `w2r` mark emit and
     * park on its ack -- while the child emits, this side is
     * inside the blocking read and emits nothing. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);
    bn = w25_read((int)nfd, b, sizeof(b));
    b2a_ok = 0;
    if (bn == 9) {
        const char *B2A = "W25FP-B2A";
        int i;
        b2a_ok = 1;
        for (i = 0; i < 9; i++)
            if (b[i] != B2A[i])
                b2a_ok = 0;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25fp b2a n=");
    fp_ln_long(&ln, bn);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)b2a_ok);
    w25_ln_flush(&ln);

    /* Reap the child: exit code 7 is the distinct verdict a
     * well-formed run carries. */
    st = 0;
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rep_ok = (w == c) && exited && xst == 7;
        w25_ln_str(&ln, "veridian-ldd guest: w25fp rep rc=");
        fp_ln_long(&ln, w);
        w25_ln_str(&ln, " st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_flush(&ln);
    }

    ok = pw_ok && mnt_ok && mkn_ok && stt_ok && frk_ok &&
         chk_ok && opw_ok && wrr_ok && nbr_ok && nbb_ok &&
         pol_ok && b2a_ok && rep_ok;
    /* Every `all` field derives from a recorded event: the
     * mount/mknod/stat rcs, the /proc state sample, the open
     * fds, the byte counts, the EAGAIN errno, the poll verdict,
     * the payload compares, and the child's exit status. */
    w25_ln_str(&ln, "veridian-ldd guest: w25fp all pw=");
    w25_ln_u32(&ln, (unsigned long)pw_ok);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_str(&ln, " mkn=");
    w25_ln_u32(&ln, (unsigned long)mkn_ok);
    w25_ln_str(&ln, " stt=");
    w25_ln_u32(&ln, (unsigned long)stt_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " chk=");
    w25_ln_u32(&ln, (unsigned long)chk_ok);
    w25_ln_str(&ln, " opw=");
    w25_ln_u32(&ln, (unsigned long)opw_ok);
    w25_ln_str(&ln, " wrr=");
    w25_ln_u32(&ln, (unsigned long)wrr_ok);
    w25_ln_str(&ln, " nbr=");
    w25_ln_u32(&ln, (unsigned long)nbr_ok);
    w25_ln_str(&ln, " nbb=");
    w25_ln_u32(&ln, (unsigned long)nbb_ok);
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, (unsigned long)pol_ok);
    w25_ln_str(&ln, " b2a=");
    w25_ln_u32(&ln, (unsigned long)b2a_ok);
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
