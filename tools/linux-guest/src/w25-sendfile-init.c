/* w25-sendfile-init -- the guest-side sendfile(2) driver for
 * the w25-sendfile lane. Runs as /init inside the packed cpio
 * (the w25-mount/w25-splice precedent: a tiny static persona,
 * no busybox), driving the guest kernel's zero-copy
 * file->{pipe,socket} transfer path end to end for the first
 * time as a dedicated arc:
 *
 *   mount /dev/vda1 (the ext2 image staged as the `disk.img`
 *     cpio member) RW on /tmp; make the source file (8192 bytes
 *     of a deterministic pattern) and the refusal sink on it
 *   pipe2(O_NONBLOCK|O_CLOEXEC) + socketpair(AF_UNIX,
 *     SOCK_STREAM|SOCK_NONBLOCK) mint the two stream sinks
 *   sfp/drn: sendfile(src -> pipe wr, NULL offset) moves all
 *     8192 bytes in one call; the pipe read-back is byte-exact
 *   adv: a NULL-offset sendfile advances the fd's own file
 *     position -- lseek(SEEK_CUR) reports 8192
 *   off: a non-NULL offset is in/out (100 -> 2100) while the
 *     fd's position is untouched (still 0); the drained bytes
 *     compare against pat[100..2100)
 *   sfs/rcv: sendfile(src -> socketpair) rides the socket's
 *     zero-copy send path; recv-side read() is byte-exact
 *   prt: partial-transfer accounting -- a 6144-positioned fd
 *     with an 8192 request returns the 2048 bytes to EOF and
 *     advances the position to exactly 8192
 *   refusals, each host-probed: -EAGAIN on a full NONBLOCK
 *     pipe (eag), -ESPIPE for a non-seekable in_fd under a
 *     non-NULL offset (esp), -EINVAL x3 (eiv: pipe in_fd with
 *     NULL offset, negative *offset, O_APPEND out_fd), -EPIPE
 *     on a closed-peer socketpair with SIGPIPE ignored (epi),
 *     -EBADF on an unopened in_fd (ebd), -EFAULT on an
 *     unmapped offset pointer (eft)
 *   `cnt` call ledger; `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25snz`
 * prefix. The persona is single-process (the zero-copy chain
 * is one process's fd choreography, no rendezvous), so every
 * mark is already serialized by the call order -- no go/ack
 * pair is needed; wire order is the causal order:
 *
 *   ini < pw < mnt < mkf < pip < sfp < drn < adv < off < sfs
 *     < rcv < prt < eag < esp < eiv < epi < ebd < eft < cnt
 *     < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-splice/w25-unix.
 */
#include "w25-sendfile-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25snz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25snz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25snz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25snz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25snz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the refusal returns
 * ARE the evidence, so they print verbatim (-29, -32, ...). */
static void sf_ln_long(struct w25_ln *l, long v)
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
static int sf_wait_blk(void)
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

/* Deterministic file pattern: every byte position derivable
 * from its index, so a byte-exact read-back proves the wire
 * never touched userspace. */
static void sf_patfill(char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        b[i] = (char)((i * 131 + (i >> 8)) & 0xff);
}

static int sf_memeq(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++) {
        if (a[i] != b[i])
            return 0;
    }
    return 1;
}

/* Read a stream fd (pipe read end or socket) to drain under
 * O_NONBLOCK: returns the byte total; the caller compares. */
static long sf_drain(int fd, char *dst, long cap)
{
    long n = 0;
    long last;
    for (;;) {
        last = w25_read(fd, dst + n, (unsigned long)(cap - n));
        if (last <= 0)
            break;
        n += last;
    }
    return n;
}

/* The source length: two pipe-ring pages -- comfortably under
 * the default 64 KiB ring so a single sendfile call commits
 * all of it. */
#define W25_SN_LEN 8192

static char sf_pat[W25_SN_LEN];
static char sf_rd[W25_SN_LEN];

void w25_main(void)
{
    static struct w25_ln ln;
    unsigned long ign_act[4];
    int pfd[2];
    int sv[2];
    int sv2[2];
    long tries, mrc, wfd, sfd, dfd, afd;
    long prc, skrc, rc, offv, pos, n, eq, last, fill, drn;
    long eia, eib, eic;
    long sf_calls, sf_good, sf_ref;
    int pw_ok, mnt_ok, mkf_ok, pip_ok, sfp_ok, drn_ok, adv_ok;
    int off_ok, sfs_ok, rcv_ok, prt_ok, eag_ok, esp_ok, eiv_ok;
    int epi_ok, ebd_ok, eft_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);
    sf_calls = 0;
    sf_good = 0;
    sf_ref = 0;

    w25_ln_str(&ln, "veridian-ldd guest: w25snd ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- mount leg: the ext2 image on the virtio-blk device -- */
    tries = sf_wait_blk();
    pw_ok = tries >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd pw tries=");
    sf_ln_long(&ln, tries);
    w25_ln_flush(&ln);
    if (!pw_ok) {
        w25_mark("veridian-ldd guest: w25snd pw fail\n");
        park();
    }

    /* RW mount: the sendfile source and refusal sink live on the
     * authored volume (the w25-mount/w25-splice precedent: ext2
     * image under the guest's ext4 driver). */
    mrc = w25_mount("/dev/vda1", "/tmp", "ext4", 0);
    mnt_ok = mrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd mnt rc=");
    sf_ln_long(&ln, mrc);
    w25_ln_str(&ln, " dev=vda1 fstype=ext4");
    w25_ln_flush(&ln);
    if (!mnt_ok) {
        w25_mark("veridian-ldd guest: w25snd mnt fail\n");
        park();
    }

    /* The chain's files: the pattern source (written, then
     * reopened O_RDONLY so its fd position is 0) and the
     * refusal sink for the esp/eiv in_fd probes. */
    sf_patfill(sf_pat, W25_SN_LEN);
    wfd = w25_open("/tmp/w25snd_src", O_WRONLY | W25_O_CREAT | W25_O_TRUNC,
                   0644);
    n = 0;
    if (wfd >= 0) {
        while (n < W25_SN_LEN) {
            last = w25_write((int)wfd, sf_pat + n, W25_SN_LEN - n);
            if (last <= 0)
                break;
            n += last;
        }
        w25_close((int)wfd);
    }
    sfd = w25_open("/tmp/w25snd_src", O_RDONLY, 0);
    dfd = w25_open("/tmp/w25snd_dst", O_WRONLY | W25_O_CREAT, 0644);
    mkf_ok = sfd >= 0 && dfd >= 0 && n == W25_SN_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd mkf sfd=");
    sf_ln_long(&ln, sfd);
    w25_ln_str(&ln, " dfd=");
    sf_ln_long(&ln, dfd);
    w25_ln_str(&ln, " n=");
    sf_ln_long(&ln, n);
    w25_ln_flush(&ln);
    if (!mkf_ok) {
        w25_mark("veridian-ldd guest: w25snd mkf fail\n");
        park();
    }

    /* The two stream sinks: a NONBLOCK pipe (the fill/drain and
     * -EAGAIN probes ride it) and a NONBLOCK stream socketpair
     * (the socket send path and the -EPIPE refusal). */
    prc = w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC);
    skrc = w25_socketpair(W25_AF_UNIX,
                          W25_SOCK_STREAM | W25_SOCK_NONBLOCK, sv);
    pip_ok = prc == 0 && skrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd pip rc=");
    sf_ln_long(&ln, prc);
    w25_ln_str(&ln, " skrc=");
    sf_ln_long(&ln, skrc);
    w25_ln_str(&ln, " r=");
    sf_ln_long(&ln, pfd[0]);
    w25_ln_str(&ln, " w=");
    sf_ln_long(&ln, pfd[1]);
    w25_ln_str(&ln, " s0=");
    sf_ln_long(&ln, sv[0]);
    w25_ln_str(&ln, " s1=");
    sf_ln_long(&ln, sv[1]);
    w25_ln_flush(&ln);
    if (!pip_ok) {
        w25_mark("veridian-ldd guest: w25snd pip fail\n");
        park();
    }

    /* sfp: file -> pipe, NULL offset. One call must commit the
     * whole file (8192 < the 64 KiB ring) -- the bytes move
     * kernel-side only, no read() buffer ever holds them. */
    rc = w25_sendfile(pfd[1], (int)sfd, (long *)0, W25_SN_LEN);
    sf_calls++;
    if (rc < 0)
        sf_ref++;
    else
        sf_good++;
    sfp_ok = rc == W25_SN_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd sfp rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sfp_ok);
    w25_ln_flush(&ln);

    /* drn: read the pipe back -- byte-exact against the pattern
     * is the zero-copy wire's proof. */
    n = sf_drain(pfd[0], sf_rd, W25_SN_LEN);
    eq = n == W25_SN_LEN && sf_memeq(sf_rd, sf_pat, W25_SN_LEN);
    drn_ok = eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd drn n=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " eq=");
    sf_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)drn_ok);
    w25_ln_flush(&ln);

    /* adv: a NULL-offset sendfile advanced the fd's own file
     * position -- SEEK_CUR must report the 8192 consumed. */
    pos = w25_lseek((int)sfd, 0, W25_SEEK_CUR);
    adv_ok = pos == W25_SN_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd adv pos=");
    sf_ln_long(&ln, pos);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)adv_ok);
    w25_ln_flush(&ln);

    /* off: the non-NULL form -- transfer from *offset=100, write
     * the consumed position back (2100), leave the fd position
     * untouched (re-zeroed to 0 first, still 0 after). The
     * drained bytes compare against pat[100..2100). */
    w25_lseek((int)sfd, 0, W25_SEEK_SET);
    offv = 100;
    rc = w25_sendfile(pfd[1], (int)sfd, &offv, 2000);
    sf_calls++;
    if (rc < 0)
        sf_ref++;
    else
        sf_good++;
    pos = w25_lseek((int)sfd, 0, W25_SEEK_CUR);
    n = sf_drain(pfd[0], sf_rd, 2000);
    eq = n == 2000 && sf_memeq(sf_rd, sf_pat + 100, 2000);
    off_ok = rc == 2000 && offv == 2100 && pos == 0 && eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd off rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " offv=");
    sf_ln_long(&ln, offv);
    w25_ln_str(&ln, " pos=");
    sf_ln_long(&ln, pos);
    w25_ln_str(&ln, " n=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " eq=");
    sf_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)off_ok);
    w25_ln_flush(&ln);

    /* sfs: file -> socketpair. The socket's send path takes the
     * same zero-copy copy_file_range plumbing; NULL offset
     * rides and advances the fd position (back to 8192). */
    w25_lseek((int)sfd, 0, W25_SEEK_SET);
    rc = w25_sendfile(sv[0], (int)sfd, (long *)0, W25_SN_LEN);
    sf_calls++;
    if (rc < 0)
        sf_ref++;
    else
        sf_good++;
    sfs_ok = rc == W25_SN_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd sfs rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sfs_ok);
    w25_ln_flush(&ln);

    /* rcv: the recv side's read() must land the same 8192
     * pattern bytes -- the socket wire never saw userspace. */
    n = sf_drain(sv[1], sf_rd, W25_SN_LEN);
    eq = n == W25_SN_LEN && sf_memeq(sf_rd, sf_pat, W25_SN_LEN);
    rcv_ok = eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd rcv n=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " eq=");
    sf_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rcv_ok);
    w25_ln_flush(&ln);

    /* prt: partial-transfer accounting -- position the fd at
     * 6144 and ask for 8192: the call returns the 2048 bytes to
     * EOF, advances the position to exactly 8192, and the drain
     * lands those 2048 bytes byte-exact. */
    w25_lseek((int)sfd, 6144, W25_SEEK_SET);
    rc = w25_sendfile(pfd[1], (int)sfd, (long *)0, W25_SN_LEN);
    sf_calls++;
    if (rc < 0)
        sf_ref++;
    else
        sf_good++;
    pos = w25_lseek((int)sfd, 0, W25_SEEK_CUR);
    n = sf_drain(pfd[0], sf_rd, W25_SN_LEN);
    eq = n == 2048 && sf_memeq(sf_rd, sf_pat + 6144, 2048);
    prt_ok = rc == 2048 && pos == W25_SN_LEN && eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd prt req=8192 rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " pos=");
    sf_ln_long(&ln, pos);
    w25_ln_str(&ln, " drn=");
    sf_ln_long(&ln, n);
    w25_ln_str(&ln, " eq=");
    sf_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)prt_ok);
    w25_ln_flush(&ln);

    /* eag: write()-fill the pipe ring to -EAGAIN, then a
     * NONBLOCK-out sendfile must answer -EAGAIN (the splice
     * sink cannot take the pages), not block. */
    fill = 0;
    for (;;) {
        last = w25_write(pfd[1], sf_pat, 4096);
        if (last <= 0)
            break;
        fill += last;
    }
    w25_lseek((int)sfd, 0, W25_SEEK_SET);
    rc = w25_sendfile(pfd[1], (int)sfd, (long *)0, 64);
    sf_calls++;
    if (rc < 0)
        sf_ref++;
    else
        sf_good++;
    drn = 0;
    for (;;) {
        last = w25_read(pfd[0], sf_rd, sizeof(sf_rd));
        if (last <= 0)
            break;
        drn += last;
    }
    eag_ok = fill == 65536 && rc == -W25_EAGAIN && drn == fill;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd eag fill=");
    sf_ln_long(&ln, fill);
    w25_ln_str(&ln, " rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " drn=");
    sf_ln_long(&ln, drn);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)eag_ok);
    w25_ln_flush(&ln);

    /* esp: a non-NULL offset against a non-seekable in_fd --
     * the kernel's position bookkeeping has nowhere to land on
     * a pipe, so the refusal is -ESPIPE. */
    offv = 0;
    rc = w25_sendfile((int)dfd, pfd[0], &offv, 64);
    sf_calls++;
    sf_ref++;
    esp_ok = rc == -W25_ESPIPE;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd esp rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)esp_ok);
    w25_ln_flush(&ln);

    /* eiv: three distinct -EINVAL shapes: (a) the same
     * non-seekable in_fd but with a NULL offset (the ESPIPE
     * check is offset-gated), (b) a negative *offset value,
     * (c) an O_APPEND-mode out_fd. */
    eia = w25_sendfile((int)dfd, pfd[0], (long *)0, 64);
    sf_calls++;
    offv = -5;
    eib = w25_sendfile(pfd[1], (int)sfd, &offv, 64);
    sf_calls++;
    afd = w25_open("/tmp/w25snd_app", O_WRONLY | W25_O_CREAT | W25_O_APPEND,
                   0644);
    eic = -1;
    if (afd >= 0) {
        eic = w25_sendfile((int)afd, (int)sfd, (long *)0, 64);
        sf_calls++;
        w25_close((int)afd);
    }
    sf_ref += (eia < 0) + (eib < 0) + (afd >= 0 && eic < 0);
    sf_good += (eia >= 0) + (eib >= 0) + (afd >= 0 && eic >= 0);
    eiv_ok = eia == -W25_EINVAL && eib == -W25_EINVAL &&
             eic == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd eiv a=");
    sf_ln_long(&ln, eia);
    w25_ln_str(&ln, " b=");
    sf_ln_long(&ln, eib);
    w25_ln_str(&ln, " c=");
    sf_ln_long(&ln, eic);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)eiv_ok);
    w25_ln_flush(&ln);

    /* epi: ignore SIGPIPE first (pid 1 cannot die on the default
     * disposition), then a fresh socketpair with the peer
     * closed: the sendfile's socket write must answer -EPIPE. */
    ign_act[0] = W25_SIG_IGN;
    ign_act[1] = 0;
    ign_act[2] = 0;
    ign_act[3] = 0;
    eia = w25_rt_sigaction(W25_SIGPIPE, ign_act);
    skrc = w25_socketpair(W25_AF_UNIX, W25_SOCK_STREAM, sv2);
    rc = -1;
    if (eia == 0 && skrc == 0) {
        w25_close(sv2[1]);
        w25_lseek((int)sfd, 0, W25_SEEK_SET);
        rc = w25_sendfile(sv2[0], (int)sfd, (long *)0, W25_SN_LEN);
        w25_close(sv2[0]);
    }
    sf_calls++;
    sf_ref++;
    epi_ok = eia == 0 && rc == -W25_EPIPE;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd epi rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)epi_ok);
    w25_ln_flush(&ln);

    /* ebd: an fd that was never opened is -EBADF, not a
     * crash or a hang. */
    rc = w25_sendfile(pfd[1], 42, (long *)0, 64);
    sf_calls++;
    sf_ref++;
    ebd_ok = rc == -W25_EBADF;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd ebd rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ebd_ok);
    w25_ln_flush(&ln);

    /* eft: an offset pointer into unmapped memory is -EFAULT
     * on the *offset read, before any bytes move. */
    rc = w25_sendfile(pfd[1], (int)sfd, (long *)0xdeadb000, 64);
    sf_calls++;
    sf_ref++;
    eft_ok = rc == -W25_EFAULT;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd eft rc=");
    sf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)eft_ok);
    w25_ln_flush(&ln);

    /* cnt: the per-call ledger -- every sendfile invocation of
     * the run, split good (rc >= 0) vs refused (rc < 0). */
    ok = pw_ok && mnt_ok && mkf_ok && pip_ok && sfp_ok &&
         drn_ok && adv_ok && off_ok && sfs_ok && rcv_ok &&
         prt_ok && eag_ok && esp_ok && eiv_ok && epi_ok &&
         ebd_ok && eft_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25snd cnt sf=");
    sf_ln_long(&ln, sf_calls);
    w25_ln_str(&ln, " sg=");
    sf_ln_long(&ln, sf_good);
    w25_ln_str(&ln, " rf=");
    sf_ln_long(&ln, sf_ref);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded syscall: the
     * mount/file/pipe rcs, the sendfile totals, the byte-exact
     * compares, the position read-outs, and the six refusal
     * errnos. */
    w25_ln_str(&ln, "veridian-ldd guest: w25snd all pw=");
    w25_ln_u32(&ln, (unsigned long)pw_ok);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_str(&ln, " mkf=");
    w25_ln_u32(&ln, (unsigned long)mkf_ok);
    w25_ln_str(&ln, " pip=");
    w25_ln_u32(&ln, (unsigned long)pip_ok);
    w25_ln_str(&ln, " sfp=");
    w25_ln_u32(&ln, (unsigned long)sfp_ok);
    w25_ln_str(&ln, " drn=");
    w25_ln_u32(&ln, (unsigned long)drn_ok);
    w25_ln_str(&ln, " adv=");
    w25_ln_u32(&ln, (unsigned long)adv_ok);
    w25_ln_str(&ln, " off=");
    w25_ln_u32(&ln, (unsigned long)off_ok);
    w25_ln_str(&ln, " sfs=");
    w25_ln_u32(&ln, (unsigned long)sfs_ok);
    w25_ln_str(&ln, " rcv=");
    w25_ln_u32(&ln, (unsigned long)rcv_ok);
    w25_ln_str(&ln, " prt=");
    w25_ln_u32(&ln, (unsigned long)prt_ok);
    w25_ln_str(&ln, " eag=");
    w25_ln_u32(&ln, (unsigned long)eag_ok);
    w25_ln_str(&ln, " esp=");
    w25_ln_u32(&ln, (unsigned long)esp_ok);
    w25_ln_str(&ln, " eiv=");
    w25_ln_u32(&ln, (unsigned long)eiv_ok);
    w25_ln_str(&ln, " epi=");
    w25_ln_u32(&ln, (unsigned long)epi_ok);
    w25_ln_str(&ln, " ebd=");
    w25_ln_u32(&ln, (unsigned long)ebd_ok);
    w25_ln_str(&ln, " eft=");
    w25_ln_u32(&ln, (unsigned long)eft_ok);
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
