/* w25-splice-init -- the guest-side splice/tee/vmsplice driver
 * for the w25-splice lane. Runs as /init inside the packed cpio
 * (the w25-mount/w25-fifo precedent: a tiny static persona, no
 * busybox), driving the guest kernel's zero-copy fd<->pipe
 * machinery end to end for the first time as a dedicated path:
 *
 *   mount /dev/vda1 (the ext2 image staged as the `disk.img`
 *     cpio member) RW on /tmp; make the source file (8192 bytes
 *     of a deterministic pattern), the splice sink, and the
 *     vmsplice sink on it
 *   pipe2(O_NONBLOCK|O_CLOEXEC) mints the main pipe
 *   splice(src fd -> pipe wr) then splice(pipe rd -> dst fd):
 *     the file's 8192 bytes transit a pipe with NO userspace
 *     copy, and the dst file reads back byte-exact
 *   SPLICE_F_NONBLOCK -EAGAIN both directions: pipe->fd on the
 *     drained (empty) pipe answers -11; fd->pipe on a
 *     write()-filled (full) pipe answers -11
 *   vmsplice gifts a two-iovec user range into the pipe; the
 *     splice-out drain lands byte-exact in the vms sink
 *   tee(pipe A -> pipe B) duplicates without consuming: the
 *     source pipe still reads its bytes AND the destination
 *     reads the same bytes -- the non-consuming-dup proof
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25iz`
 * prefix. The persona is single-process (the zero-copy chain
 * is one process's fd choreography, no rendezvous), so every
 * mark is already serialized by the call order -- no go/ack
 * pair is needed; wire order is the causal order:
 *
 *   init < pw < mnt < mkf < pip < sp1 < sp2 < cmp < ein < eou
 *     < vms < tee < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-inotify.
 */
#include "w25-splice-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25iz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25iz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25iz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25iz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25iz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN returns
 * ARE the evidence, so they print verbatim (-11). */
static void sp_ln_long(struct w25_ln *l, long v)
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
static int sp_wait_blk(void)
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
static void sp_patfill(char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        b[i] = (char)((i * 131 + (i >> 8)) & 0xff);
}

static int sp_memeq(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++) {
        if (a[i] != b[i])
            return 0;
    }
    return 1;
}

/* The splice chain length (2 pages -- comfortably under the
 * default 64 KiB pipe ring) and the vmsplice iov total
 * (3000 + 2196 = 5196, deliberately non-page-aligned). */
#define W25_SP_LEN  8192
#define W25_VM_LEN  5196
#define W25_VM_A    3000
#define W25_TEE_LEN 4096

static char sp_pat[W25_SP_LEN];
static char sp_rd[W25_SP_LEN];
static char sp_vpat[W25_VM_LEN];

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_iovec iov[2];
    long zero_off;
    int pfd[2];
    int tfa[2];
    int tfb[2];
    long tries, mrc, sfd, dfd, vfd, prc, wrc, cfd;
    long done, last, n, eq, trc, na, nb;
    long eirc, fill, eorc, drn, vrc, vd, vlast;
    int pw_ok, mnt_ok, mkf_ok, pip_ok, sp1_ok, sp2_ok, cmp_ok;
    int ein_ok, eou_ok, vms_ok, tee_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25sp init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- mount leg: the ext2 image on the virtio-blk device -- */
    tries = sp_wait_blk();
    pw_ok = tries >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp pw tries=");
    sp_ln_long(&ln, tries);
    w25_ln_flush(&ln);
    if (!pw_ok) {
        w25_mark("veridian-ldd guest: w25sp pw fail\n");
        park();
    }

    /* RW mount: the spliced files live on the authored volume.
     * The ext2 layout reads fine under the guest's ext4 driver
     * (the w25-mount/w25-fileio precedent: no ext2 driver in
     * the buildroot kernel, ext4 covers the family). */
    mrc = w25_mount("/dev/vda1", "/tmp", "ext4", 0);
    mnt_ok = mrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp mnt rc=");
    sp_ln_long(&ln, mrc);
    w25_ln_str(&ln, " dev=vda1 fstype=ext4");
    w25_ln_flush(&ln);
    if (!mnt_ok) {
        w25_mark("veridian-ldd guest: w25sp mnt fail\n");
        park();
    }

    /* The chain's files: the pattern source (write it, then
     * reopen O_RDONLY so its fd position is 0 -- the splice
     * off_in=NULL form consumes fd position), the splice sink
     * (O_WRONLY, position 0), and the vmsplice sink. */
    sp_patfill(sp_pat, W25_SP_LEN);
    sp_patfill(sp_vpat, W25_VM_LEN);
    sfd = w25_open("/tmp/w25sp_src", O_WRONLY | W25_O_CREAT, 0644);
    done = 0;
    if (sfd >= 0) {
        while (done < W25_SP_LEN) {
            last = w25_write((int)sfd, sp_pat + done,
                             W25_SP_LEN - done);
            if (last <= 0)
                break;
            done += last;
        }
        w25_close((int)sfd);
    }
    sfd = w25_open("/tmp/w25sp_src", O_RDONLY, 0);
    dfd = w25_open("/tmp/w25sp_dst", O_WRONLY | W25_O_CREAT, 0644);
    vfd = w25_open("/tmp/w25sp_vms", O_WRONLY | W25_O_CREAT, 0644);
    mkf_ok = sfd >= 0 && dfd >= 0 && vfd >= 0 && done == W25_SP_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp mkf sfd=");
    sp_ln_long(&ln, sfd);
    w25_ln_str(&ln, " dfd=");
    sp_ln_long(&ln, dfd);
    w25_ln_str(&ln, " vfd=");
    sp_ln_long(&ln, vfd);
    w25_ln_str(&ln, " n=");
    sp_ln_long(&ln, done);
    w25_ln_flush(&ln);
    if (!mkf_ok) {
        w25_mark("veridian-ldd guest: w25sp mkf fail\n");
        park();
    }

    /* The main pipe: both ends O_NONBLOCK so every later
     * fill/drain probe reports honestly. */
    prc = w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC);
    pip_ok = prc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp pip rc=");
    sp_ln_long(&ln, prc);
    w25_ln_str(&ln, " r=");
    sp_ln_long(&ln, pfd[0]);
    w25_ln_str(&ln, " w=");
    sp_ln_long(&ln, pfd[1]);
    w25_ln_flush(&ln);
    if (!pip_ok) {
        w25_mark("veridian-ldd guest: w25sp pip fail\n");
        park();
    }

    /* sp1: file -> pipe. off_in NULL rides the fd's own
     * position (0 from the O_RDONLY reopen); the bytes move
     * kernel-side only -- no read() buffer ever holds them. */
    done = 0;
    last = 0;
    while (done < W25_SP_LEN) {
        last = w25_splice((int)sfd, (long *)0, pfd[1], (long *)0,
                          W25_SP_LEN - done, 0);
        if (last <= 0)
            break;
        done += last;
    }
    sp1_ok = done == W25_SP_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp sp1 n=");
    sp_ln_long(&ln, done);
    w25_ln_str(&ln, " rc=");
    sp_ln_long(&ln, last);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sp1_ok);
    w25_ln_flush(&ln);

    /* sp2: pipe -> file. The dst fd's position advances like a
     * write() made them -- same bytes, still zero-copy. */
    done = 0;
    last = 0;
    while (done < W25_SP_LEN) {
        last = w25_splice(pfd[0], (long *)0, (int)dfd, (long *)0,
                          W25_SP_LEN - done, 0);
        if (last <= 0)
            break;
        done += last;
    }
    sp2_ok = done == W25_SP_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp sp2 n=");
    sp_ln_long(&ln, done);
    w25_ln_str(&ln, " rc=");
    sp_ln_long(&ln, last);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sp2_ok);
    w25_ln_flush(&ln);

    /* cmp: read the dst file back and compare against the
     * pattern -- the byte-exactness verdict on the fd->pipe->fd
     * chain (the verification read is for proof, not transit). */
    cfd = w25_open("/tmp/w25sp_dst", O_RDONLY, 0);
    n = 0;
    if (cfd >= 0) {
        for (;;) {
            last = w25_read((int)cfd, sp_rd + n, W25_SP_LEN - n);
            if (last <= 0)
                break;
            n += last;
        }
        w25_close((int)cfd);
    }
    eq = n == W25_SP_LEN && sp_memeq(sp_rd, sp_pat, W25_SP_LEN);
    cmp_ok = cfd >= 0 && eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp cmp n=");
    sp_ln_long(&ln, n);
    w25_ln_str(&ln, " eq=");
    sp_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cmp_ok);
    w25_ln_flush(&ln);

    /* ein: the EMPTY-pipe direction. The main pipe is drained
     * (sp2 consumed it), so a pipe->fd splice under
     * SPLICE_F_NONBLOCK must answer -EAGAIN, not block. */
    eirc = w25_splice(pfd[0], (long *)0, (int)dfd, (long *)0, 64,
                      W25_SPLICE_F_NONBLOCK);
    ein_ok = eirc == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp ein rc=");
    sp_ln_long(&ln, eirc);
    w25_ln_str(&ln, " fl=");
    w25_ln_hex8(&ln, W25_SPLICE_F_NONBLOCK);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ein_ok);
    w25_ln_flush(&ln);

    /* eou: the FULL-pipe direction. write() packs the ring to
     * -EAGAIN, then fd->pipe under SPLICE_F_NONBLOCK must
     * answer -EAGAIN; the post-drain count shows the fill
     * really transited. */
    fill = 0;
    for (;;) {
        last = w25_write(pfd[1], sp_pat, 4096);
        if (last <= 0)
            break;
        fill += last;
    }
    zero_off = 0;
    eorc = w25_splice((int)sfd, &zero_off, pfd[1], (long *)0, 64,
                      W25_SPLICE_F_NONBLOCK);
    drn = 0;
    for (;;) {
        last = w25_read(pfd[0], sp_rd, sizeof(sp_rd));
        if (last <= 0)
            break;
        drn += last;
    }
    eou_ok = fill >= 4096 && eorc == -W25_EAGAIN && drn == fill;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp eou fill=");
    sp_ln_long(&ln, fill);
    w25_ln_str(&ln, " rc=");
    sp_ln_long(&ln, eorc);
    w25_ln_str(&ln, " fl=");
    w25_ln_hex8(&ln, W25_SPLICE_F_NONBLOCK);
    w25_ln_str(&ln, " drn=");
    sp_ln_long(&ln, drn);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)eou_ok);
    w25_ln_flush(&ln);

    /* vms: vmsplice gifts the two-iovec user range into the
     * pipe (user pages shared into the ring, not copied), the
     * splice-out drain lands them in the vms sink, and the
     * read-back proves byte-exactness. */
    iov[0].iov_base = sp_vpat;
    iov[0].iov_len = W25_VM_A;
    iov[1].iov_base = sp_vpat + W25_VM_A;
    iov[1].iov_len = W25_VM_LEN - W25_VM_A;
    vrc = w25_vmsplice(pfd[1], iov, 2, W25_SPLICE_F_GIFT);
    vd = 0;
    vlast = 0;
    while (vrc > 0 && vd < vrc) {
        vlast = w25_splice(pfd[0], (long *)0, (int)vfd,
                           (long *)0, (unsigned long)(vrc - vd), 0);
        if (vlast <= 0)
            break;
        vd += vlast;
    }
    cfd = w25_open("/tmp/w25sp_vms", O_RDONLY, 0);
    n = 0;
    if (cfd >= 0) {
        for (;;) {
            last = w25_read((int)cfd, sp_rd + n,
                            (unsigned long)(W25_VM_LEN - n));
            if (last <= 0)
                break;
            n += last;
        }
        w25_close((int)cfd);
    }
    eq = vrc == W25_VM_LEN && vd == W25_VM_LEN &&
         n == W25_VM_LEN && sp_memeq(sp_rd, sp_vpat, W25_VM_LEN);
    vms_ok = eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp vms rc=");
    sp_ln_long(&ln, vrc);
    w25_ln_str(&ln, " n=");
    sp_ln_long(&ln, n);
    w25_ln_str(&ln, " eq=");
    sp_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)vms_ok);
    w25_ln_flush(&ln);

    /* tee: pipe A is fed zero-copy (splice at explicit offset
     * 0 -- fd position untouched), tee() duplicates into pipe
     * B WITHOUT consuming A. Both reads then return the same
     * bytes: a= the non-consuming proof, b= the duplicate. */
    prc = w25_pipe2(tfa, O_NONBLOCK | W25_O_CLOEXEC);
    wrc = w25_pipe2(tfb, O_NONBLOCK | W25_O_CLOEXEC);
    zero_off = 0;
    trc = -1;
    na = 0;
    nb = 0;
    eq = 0;
    if (prc == 0 && wrc == 0) {
        w25_splice((int)sfd, &zero_off, tfa[1], (long *)0,
                   W25_TEE_LEN, 0);
        trc = w25_tee(tfa[0], tfb[1], W25_TEE_LEN, 0);
        na = w25_read(tfa[0], sp_rd, W25_TEE_LEN);
        eq = na == W25_TEE_LEN && sp_memeq(sp_rd, sp_pat, na);
        nb = w25_read(tfb[0], sp_rd, W25_TEE_LEN);
        if (nb != W25_TEE_LEN || !sp_memeq(sp_rd, sp_pat, nb))
            eq = 0;
    }
    tee_ok = prc == 0 && wrc == 0 && trc == W25_TEE_LEN &&
             eq != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25sp tee rc=");
    sp_ln_long(&ln, trc);
    w25_ln_str(&ln, " a=");
    sp_ln_long(&ln, na);
    w25_ln_str(&ln, " b=");
    sp_ln_long(&ln, nb);
    w25_ln_str(&ln, " eq=");
    sp_ln_long(&ln, eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)tee_ok);
    w25_ln_flush(&ln);

    ok = pw_ok && mnt_ok && mkf_ok && pip_ok && sp1_ok &&
         sp2_ok && cmp_ok && ein_ok && eou_ok && vms_ok &&
         tee_ok;
    /* Every `all` field derives from a recorded syscall: the
     * mount/file/pipe rcs, the splice totals, the byte-exact
     * compares, both -EAGAIN read-outs, and the tee pair. */
    w25_ln_str(&ln, "veridian-ldd guest: w25sp all pw=");
    w25_ln_u32(&ln, (unsigned long)pw_ok);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_str(&ln, " mkf=");
    w25_ln_u32(&ln, (unsigned long)mkf_ok);
    w25_ln_str(&ln, " pip=");
    w25_ln_u32(&ln, (unsigned long)pip_ok);
    w25_ln_str(&ln, " sp1=");
    w25_ln_u32(&ln, (unsigned long)sp1_ok);
    w25_ln_str(&ln, " sp2=");
    w25_ln_u32(&ln, (unsigned long)sp2_ok);
    w25_ln_str(&ln, " cmp=");
    w25_ln_u32(&ln, (unsigned long)cmp_ok);
    w25_ln_str(&ln, " ein=");
    w25_ln_u32(&ln, (unsigned long)ein_ok);
    w25_ln_str(&ln, " eou=");
    w25_ln_u32(&ln, (unsigned long)eou_ok);
    w25_ln_str(&ln, " vms=");
    w25_ln_u32(&ln, (unsigned long)vms_ok);
    w25_ln_str(&ln, " tee=");
    w25_ln_u32(&ln, (unsigned long)tee_ok);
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
