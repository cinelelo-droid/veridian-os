/* w25-fanotify-init -- the guest-side fanotify driver for the
 * w25-fanotify lane. Runs as /init inside the packed cpio (the
 * w25-inotify precedent: a tiny static persona, no busybox),
 * driving the guest kernel's fanotify path end to end for the
 * first time as a dedicated path:
 *
 *   fanotify_init(FAN_CLASS_NOTIF|FAN_NONBLOCK, O_RDONLY) mints
 *     the instance fd -- pid 1 root holds CAP_SYS_ADMIN, so the
 *     NOTIF class needs no privilege fallback; a refusal still
 *     records verbatim and tries FAN_CLASS_CONTENT before the
 *     lane's honest abort
 *   fanotify_mark(fd, FAN_MARK_ADD, FAN_ACCESS|FAN_MODIFY|
 *     FAN_CLOSE, AT_FDCWD, "/w25fn-noent") -> -ENOENT verbatim
 *     (the path genuinely does not exist)
 *   create/write/close /tmpfile on the initramfs rootfs (a real
 *     tmpfs inode; fsnotify is VFS-generic, no mount needed)
 *   fanotify_mark(fd, FAN_MARK_ADD|FAN_MARK_MOUNT|
 *     FAN_MARK_FILESYSTEM, ...) -> -EINVAL verbatim (two mark
 *     types at once is an invalid flag combination)
 *   fanotify_mark(fd, FAN_MARK_ADD, 0x1b, AT_FDCWD, "/tmpfile")
 *     rc=0 -- the real inode mark
 *   open O_WRONLY + write + close -> the packed metadata stream
 *     reports MODIFY|CLOSE_WRITE -- the fsnotify merge coalesces
 *     the pair into one record's mask when both land before the
 *     drain (vers=3,
 *     metadata_len=24, fd a real descriptor on the object, pid
 *     the triggering task -- this pid-1 persona)
 *   open O_RDONLY + read + close -> FAN_ACCESS then
 *     FAN_CLOSE_NOWRITE
 *   FAN_MARK_ADD|FAN_MARK_IGNORED_MASK FAN_ACCESS -> a second
 *     open+read+close queues ONLY FAN_CLOSE_NOWRITE (the
 *     ignored-mask leg)
 *   FAN_MARK_REMOVE of the whole watch mask -> write+close
 *     queues nothing; the read still answers -EAGAIN (the
 *     removal suppression proof)
 *   fanotify_init(FAN_UNLIMITED_QUEUE) -- the queue-limit bound,
 *     honest rc verbatim (fd as root, -EPERM if the kernel
 *     refuses the capability)
 *   a bare read on the drained queue -> -EAGAIN
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25fz`
 * prefix. The persona is single-process (fanotify evidence is
 * one fd's event stream, no rendezvous), so every mark is
 * already serialized by the call order -- no go/ack pair is
 * needed; wire order is the causal order:
 *
 *   init < fni < eno < fil < inv < mrk < wr < rd < ign < rmv
 *     < unq < ega < all
 *
 * Counted marks emit `w25fn <stage>` ONLY after the stage's own
 * rc check; aborts emit `w25fn fail <stage>` -- the `fail`
 * token between the prefix and the stage name makes aliasing
 * structurally impossible, so no census arm needs an exclusion
 * guard (the w25-sysv-msq discipline).
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-fd/w25-in.
 */
#include "w25-fanotify-uart.h"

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

/* Signed decimal for the errno read-outs: the -EAGAIN/-ENOENT/
 * -EINVAL returns ARE the evidence, so they print verbatim
 * (-11/-2/-22). */
static void fn_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* The drain accumulator: how many fanotify_event_metadata
 * records one drain pass collected, the terminal read rc (the
 * -EAGAIN on an empty NONBLOCK queue is the drain's own
 * evidence), the first two records' masks, and the first
 * record's header fields verbatim (event_len/vers/metadata_len/
 * fd/pid) -- each op stages at most a pair (a write+close is
 * MODIFY+CLOSE_WRITE, a read+close ACCESS+CLOSE_NOWRITE). */
struct fn_acc {
    long n;
    long rc;
    unsigned long m1;
    unsigned long m2;
    unsigned long el;
    unsigned long v;
    unsigned long ml;
    long fd1;
    long pid1;
};

/* Drain the instance's NONBLOCK queue: parse every metadata
 * record the kernel hands over until a read comes back -EAGAIN.
 * The record shape is the 24-byte fanotify_event_metadata
 * (uapi linux/fanotify.h) stepped by event_len; a torn record
 * (event_len < 24 or unaligned) stops the walk rather than
 * smearing the line. Delivered fds are left open -- they carry
 * FMODE_NONOTIFY and closing them inside a drain would itself
 * be an access on the marked object; a handful of leaked fds is
 * honest. */
static void fn_drain(int fd, struct fn_acc *a)
{
    char buf[1024];
    a->n = 0;
    a->m1 = 0;
    a->m2 = 0;
    a->el = 0;
    a->v = 0;
    a->ml = 0;
    a->fd1 = -3;
    a->pid1 = -3;
    for (;;) {
        long n = w25_read(fd, buf, sizeof(buf));
        long off;
        if (n <= 0) {
            a->rc = n;
            return;
        }
        off = 0;
        while (off + 24 <= n) {
            struct w25_fanotify_metadata *ev =
                (struct w25_fanotify_metadata *)(buf + off);
            if (a->n == 0) {
                a->m1 = ev->mask;
                a->el = ev->event_len;
                a->v = ev->vers;
                a->ml = ev->metadata_len;
                a->fd1 = ev->fd;
                a->pid1 = ev->pid;
            } else if (a->n == 1) {
                a->m2 = ev->mask;
            }
            a->n += 1;
            if (ev->event_len < 24 || (ev->event_len & 7))
                break;
            off += ev->event_len;
        }
    }
}

/* Emit one `w25fn <stage>` drain verdict: n events, the first
 * two masks verbatim (hex8), and the first record's header
 * fields -- event_len / vers / metadata_len / fd / pid are the
 * honest fanotify_event_metadata decode. */
static void fn_emit_ev(struct w25_ln *ln, const char *stage,
                       struct fn_acc *a, int ok)
{
    w25_ln_str(ln, "veridian-ldd guest: w25fn ");
    w25_ln_str(ln, stage);
    w25_ln_str(ln, " n=");
    fn_ln_long(ln, a->n);
    w25_ln_str(ln, " m1=");
    w25_ln_hex8(ln, a->m1);
    w25_ln_str(ln, " m2=");
    w25_ln_hex8(ln, a->m2);
    w25_ln_str(ln, " el=");
    w25_ln_u32(ln, a->el);
    w25_ln_str(ln, " v=");
    w25_ln_u32(ln, a->v);
    w25_ln_str(ln, " ml=");
    w25_ln_u32(ln, a->ml);
    w25_ln_str(ln, " fd=");
    fn_ln_long(ln, a->fd1);
    w25_ln_str(ln, " pid=");
    fn_ln_long(ln, a->pid1);
    w25_ln_str(ln, " ok=");
    w25_ln_u32(ln, (unsigned long)ok);
    w25_ln_flush(ln);
}

/* The abort marks emit `w25fn fail <stage>` -- the `fail` token
 * sits between the prefix and the stage name, so a fail mark
 * can never alias a counted stage needle. One whole-line emit
 * through the ln buffer, same as every counted mark. */
static void fn_fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25fn fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct fn_acc a;
    char eb[64];
    long mypid, ffd, cfd, nwr, crc, mrc, wfd, rfd, rdv, cl1, cl2;
    long eno, inv, grc, rrc, rrc2, ufd, ega;
    int ini_ok, eno_ok, fil_ok, inv_ok, mrk_ok, wr_ok, rd_ok;
    int ign_ok, rmv_ok, unq_ok, ega_ok, ok;
    int meta_ok;

    w25_ln_reset(&ln);
    hush(&ln);

    mypid = w25_getpid();
    w25_ln_str(&ln, "veridian-ldd guest: w25fn init pid=");
    w25_ln_u32(&ln, (unsigned long)mypid);
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- the fanotify instance -------------------------------- */
    ffd = w25_fanotify_init(W25_FAN_CLASS_NOTIF | W25_FAN_NONBLOCK,
                            O_RDONLY);
    ini_ok = ffd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn fni fd=");
    fn_ln_long(&ln, ffd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_flush(&ln);
    if (!ini_ok) {
        /* The honest refusal path: record the NOTIF rc verbatim,
         * then fall back to FAN_CLASS_CONTENT -- this guest
         * kernel builds without FANOTIFY_ACCESS_PERMISSIONS, so
         * the fallback's answer is itself a recorded bound. The
         * fallback mark rides the uncounted hush prefix -- it
         * only exists on the refusal path. */
        long cnt = w25_fanotify_init(W25_FAN_CLASS_CONTENT |
                                     W25_FAN_NONBLOCK, O_RDONLY);
        w25_ln_str(&ln, "veridian-ldd guest: w25fz cnt rc=");
        fn_ln_long(&ln, cnt);
        w25_ln_flush(&ln);
        if (cnt >= 0)
            ffd = cnt;
        else {
            fn_fail(&ln, "fni");
            park();
        }
    }

    /* -ENOENT bound: a mark on a path that genuinely does not
     * exist refuses verbatim. */
    eno = w25_fanotify_mark((int)ffd, W25_FAN_MARK_ADD,
                            W25_FN_WATCH_MASK, W25_AT_FDCWD,
                            "/w25fn-noent");
    eno_ok = eno == -W25_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn eno rc=");
    fn_ln_long(&ln, eno);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)eno_ok);
    w25_ln_flush(&ln);

    /* The marked object: a real regular file on the initramfs
     * rootfs (tmpfs -- fsnotify posts are VFS-generic, no mount
     * leg needed, no disk.img member). */
    cfd = w25_open("/tmpfile", O_WRONLY | W25_O_CREAT, 0644);
    nwr = -1;
    crc = -1;
    if (cfd >= 0) {
        nwr = w25_write((int)cfd, "f", 1);
        crc = w25_close((int)cfd);
    }
    fil_ok = cfd >= 0 && nwr == 1 && crc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn fil fd=");
    fn_ln_long(&ln, cfd);
    w25_ln_str(&ln, " wr=");
    fn_ln_long(&ln, nwr);
    w25_ln_str(&ln, " cl=");
    fn_ln_long(&ln, crc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)fil_ok);
    w25_ln_flush(&ln);
    if (!fil_ok) {
        fn_fail(&ln, "fil");
        park();
    }

    /* -EINVAL bound: FAN_MARK_MOUNT|FAN_MARK_FILESYSTEM together
     * is an invalid flag combination (the mark-type bits are
     * mutually exclusive) -- the kernel's own refusal, verbatim. */
    inv = w25_fanotify_mark((int)ffd,
                            W25_FAN_MARK_ADD | W25_FAN_MARK_MOUNT |
                                W25_FAN_MARK_FILESYSTEM,
                            W25_FN_WATCH_MASK, W25_AT_FDCWD,
                            "/tmpfile");
    inv_ok = inv == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn inv rc=");
    fn_ln_long(&ln, inv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_flush(&ln);

    /* The real mark: ACCESS|MODIFY|CLOSE on /tmpfile's inode. */
    mrc = w25_fanotify_mark((int)ffd, W25_FAN_MARK_ADD,
                            W25_FN_WATCH_MASK, W25_AT_FDCWD,
                            "/tmpfile");
    mrk_ok = mrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn mrk rc=");
    fn_ln_long(&ln, mrc);
    w25_ln_str(&ln, " mask=");
    w25_ln_hex8(&ln, W25_FN_WATCH_MASK);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mrk_ok);
    w25_ln_flush(&ln);
    if (!mrk_ok) {
        fn_fail(&ln, "mrk");
        park();
    }

    /* FAN_MODIFY + FAN_CLOSE_WRITE: a write-side open posts the
     * pair (FAN_OPEN sits outside the mask, so the write's own
     * post and the writable close are the only records). */
    wfd = w25_open("/tmpfile", O_WRONLY, 0);
    nwr = -1;
    cl1 = -1;
    if (wfd >= 0) {
        nwr = w25_write((int)wfd, "y", 1);
        cl1 = w25_close((int)wfd);
    }
    fn_drain((int)ffd, &a);
    meta_ok = a.el >= 24 && (a.el & 7) == 0 &&
              a.v == W25_FANOTIFY_METADATA_VERSION &&
              a.ml == W25_FANOTIFY_METADATA_LEN && a.fd1 >= 0 &&
              a.pid1 == mypid;
    /* fsnotify coalesces the write's MODIFY post and the close's
     * CLOSE_WRITE post into ONE record when both land on the same
     * mark before a read -- the merged mask 0x0a is the honest
     * shape; the unmerged pair (n=2, 0x02 then 0x08) is accepted
     * too so the gate names the real event stream either way. */
    wr_ok = wfd >= 0 && nwr == 1 && cl1 == 0 &&
            ((a.n == 1 &&
              a.m1 == (W25_FAN_MODIFY | W25_FAN_CLOSE_WRITE)) ||
             (a.n == 2 && a.m1 == W25_FAN_MODIFY &&
              a.m2 == W25_FAN_CLOSE_WRITE)) &&
            meta_ok;
    fn_emit_ev(&ln, "wr", &a, wr_ok);

    /* FAN_ACCESS + FAN_CLOSE_NOWRITE: a read-side open posts
     * the read pair -- merged to one record's mask 0x11 the same
     * way. */
    rfd = w25_open("/tmpfile", O_RDONLY, 0);
    rdv = -1;
    cl2 = -1;
    if (rfd >= 0) {
        rdv = w25_read((int)rfd, eb, 1);
        cl2 = w25_close((int)rfd);
    }
    fn_drain((int)ffd, &a);
    meta_ok = a.el >= 24 && (a.el & 7) == 0 &&
              a.v == W25_FANOTIFY_METADATA_VERSION &&
              a.ml == W25_FANOTIFY_METADATA_LEN && a.fd1 >= 0 &&
              a.pid1 == mypid;
    rd_ok = rfd >= 0 && rdv == 1 && cl2 == 0 &&
            ((a.n == 1 &&
              a.m1 == (W25_FAN_ACCESS | W25_FAN_CLOSE_NOWRITE)) ||
             (a.n == 2 && a.m1 == W25_FAN_ACCESS &&
              a.m2 == W25_FAN_CLOSE_NOWRITE)) &&
            meta_ok;
    fn_emit_ev(&ln, "rd", &a, rd_ok);

    /* FAN_MARK_IGNORED_MASK: adding FAN_ACCESS to the mark's
     * ignored mask suppresses the ACCESS post -- the same
     * open+read+close now queues ONLY FAN_CLOSE_NOWRITE. */
    grc = w25_fanotify_mark((int)ffd,
                            W25_FAN_MARK_ADD | W25_FAN_MARK_IGNORED_MASK,
                            W25_FAN_ACCESS, W25_AT_FDCWD,
                            "/tmpfile");
    rfd = w25_open("/tmpfile", O_RDONLY, 0);
    rdv = -1;
    cl2 = -1;
    if (rfd >= 0) {
        rdv = w25_read((int)rfd, eb, 1);
        cl2 = w25_close((int)rfd);
    }
    fn_drain((int)ffd, &a);
    ign_ok = grc == 0 && rfd >= 0 && rdv == 1 && cl2 == 0 &&
             a.n == 1 && a.m1 == W25_FAN_CLOSE_NOWRITE;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn ign rc=");
    fn_ln_long(&ln, grc);
    w25_ln_str(&ln, " n=");
    fn_ln_long(&ln, a.n);
    w25_ln_str(&ln, " m1=");
    w25_ln_hex8(&ln, a.m1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ign_ok);
    w25_ln_flush(&ln);

    /* FAN_MARK_REMOVE of the whole watch mask: with every event
     * bit gone the mark queues NOTHING -- a write+close posts
     * zero records and the read still answers -EAGAIN. */
    rrc = w25_fanotify_mark((int)ffd, W25_FAN_MARK_REMOVE,
                            W25_FN_WATCH_MASK, W25_AT_FDCWD,
                            "/tmpfile");
    wfd = w25_open("/tmpfile", O_WRONLY, 0);
    if (wfd >= 0) {
        w25_write((int)wfd, "z", 1);
        w25_close((int)wfd);
    }
    rrc2 = w25_read((int)ffd, eb, sizeof(eb));
    rmv_ok = rrc == 0 && rrc2 == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn rmv rc=");
    fn_ln_long(&ln, rrc);
    w25_ln_str(&ln, " rd=");
    fn_ln_long(&ln, rrc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_flush(&ln);

    /* Queue-limit bound: FAN_UNLIMITED_QUEUE lifts the 16384
     * event cap but requires CAP_SYS_ADMIN -- pid 1 root holds
     * it; a refusal would print the honest -EPERM. The second
     * instance is closed again -- closing the notification group
     * fd itself posts no event. */
    ufd = w25_fanotify_init(W25_FAN_CLASS_NOTIF | W25_FAN_NONBLOCK |
                                W25_FAN_UNLIMITED_QUEUE,
                            O_RDONLY);
    unq_ok = ufd >= 0;
    if (ufd >= 0)
        w25_close((int)ufd);
    w25_ln_str(&ln, "veridian-ldd guest: w25fn unq fd=");
    fn_ln_long(&ln, ufd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)unq_ok);
    w25_ln_flush(&ln);

    /* The EAGAIN drain's bare form: every drain above ended on a
     * -11 tail; this stage proves the drained queue answers
     * -EAGAIN with NO op at all. */
    ega = w25_read((int)ffd, eb, sizeof(eb));
    ega_ok = ega == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25fn ega rc=");
    fn_ln_long(&ln, ega);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ega_ok);
    w25_ln_flush(&ln);

    ok = ini_ok && eno_ok && fil_ok && inv_ok && mrk_ok &&
         wr_ok && rd_ok && ign_ok && rmv_ok && unq_ok && ega_ok;
    /* Every `all` field derives from a recorded rc or a drained
     * record: the init/mask/mark rcs, the errno bounds, the
     * metadata header fields, the ignored-mask suppression, and
     * the drained-queue reads. */
    w25_ln_str(&ln, "veridian-ldd guest: w25fn all fni=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)eno_ok);
    w25_ln_str(&ln, " fil=");
    w25_ln_u32(&ln, (unsigned long)fil_ok);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_str(&ln, " mrk=");
    w25_ln_u32(&ln, (unsigned long)mrk_ok);
    w25_ln_str(&ln, " wr=");
    w25_ln_u32(&ln, (unsigned long)wr_ok);
    w25_ln_str(&ln, " rd=");
    w25_ln_u32(&ln, (unsigned long)rd_ok);
    w25_ln_str(&ln, " ign=");
    w25_ln_u32(&ln, (unsigned long)ign_ok);
    w25_ln_str(&ln, " rmv=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_str(&ln, " unq=");
    w25_ln_u32(&ln, (unsigned long)unq_ok);
    w25_ln_str(&ln, " ega=");
    w25_ln_u32(&ln, (unsigned long)ega_ok);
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
