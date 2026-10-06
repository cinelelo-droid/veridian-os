/* w25-getrandom-init -- the guest-side getrandom(2)/urandom
 * entropy-path driver for the w25-getrandom lane. Runs as
 * /init inside the packed cpio (the w25 family precedent: a
 * tiny static -nostdlib persona, no busybox), exercising the
 * guest kernel's own getrandom(318) syscall plus the
 * /dev/urandom and /dev/random read doors end to end. The
 * w24-virtio-rng lane proved the virtio-rng DEVICE datapath
 * (requestq chains, byte counts, needs_reset); no
 * getrandom(318) or /dev/[u]random read mark exists anywhere
 * in the tree -- the guest-side syscall leg is unexercised
 * until this persona:
 *
 *   ins  getrandom(buf,16,GRND_INSECURE): the insecure door
 *        never blocks even unseeded -- real bytes or the
 *        honest rc, never a fabricated fill
 *   nbk  getrandom(buf,16,GRND_NONBLOCK): returns
 *        immediately; -EAGAIN is the honest answer when the
 *        pool is unseeded (recorded verbatim), NEVER a
 *        fabricated fill under NONBLOCK
 *   blk  the first BLOCKING getrandom(buf,16,0): may
 *        legitimately block until the pool seeds -- the dt
 *        is recorded verbatim rather than asserted either
 *        way; a -EAGAIN under blocking flags is a real
 *        model defect (blocking getrandom must not EAGAIN)
 *   gnr  two blocking getrandom calls return DISTINCT
 *        buffers -- a byte-compare lands diff=1; an
 *        all-equal or all-zero pair is a fabricated read,
 *        not entropy
 *   bnd  refusal doors: buflen-0 returns rc 0, a buffer the
 *        kernel cannot copy to answers -EFAULT verbatim,
 *        flags=~0u answers -EINVAL verbatim
 *   urd  read() on /dev/urandom returns real bytes
 *   rnd  the first read() on /dev/random: the same honesty
 *        rule -- the block-or-fill dt is recorded, never
 *        fabricated
 *   dev  the two devices' buffers byte-compared -- distinct
 *        reads, not copies
 *   grn  getrandom(buf,16,GRND_RANDOM): the random-source
 *        door with its own dt recorded
 *   big  a 512-byte request: the kernel either fills whole
 *        or returns its own per-call bound -- the rc is
 *        recorded, no invented policy
 *   src  the guest byte total the census-side rng-virtqueue
 *        correlation binds to (the device-side rqf/rqb/rqq
 *        fields ride the `w25gr done` census line)
 *   all  aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw
 * ONLY, whole-line emits, printk muted + tty echo off before
 * the first counted marker, hush marks under the uncounted
 * `w25gz` prefix. Single process -- no fork, no emit gate.
 * Every mark emits AFTER its own rc check carrying the rc
 * verbatim, so no stage carries a separate fail mark. Wire
 * order is the causal order:
 *
 *   ini < ins < nbk < blk < gnr < bnd < urd < rnd < dev <
 *   grn < big < src < all
 */
#include "w25-getrandom-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25gz` prefix so a garbled
 * byte can never bend the leg's per-stage census. devtmpfs
 * over /dev is what populates the /dev/random (1:8) and
 * /dev/urandom (1:9) char nodes the read legs open (the cpio
 * carries them too -- belt and suspenders so the doors exist
 * even if this mount were refused). */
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
        w25_ln_str(ln, "veridian-ldd guest: w25gz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25gz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25gz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25gz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN/-EFAULT/
 * -EINVAL returns ARE the evidence, so they print verbatim
 * (-11/-14/-22). */
static void gr_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* The head-8-byte fingerprint of a filled buffer: 16 hex
 * digits, the same shape the carrier's `w13 rng ... fp=`
 * chain prints device-side. The host pin asserts no guest hd
 * ever equals a device fp -- the kernel remixes device bytes
 * through its own pool, so a literal match across the device
 * boundary could only be a fabricated stream. */
static void gr_hd8(struct w25_ln *l, const unsigned char *b)
{
    static const char hx[] = "0123456789abcdef";
    int i;
    for (i = 0; i < 8 && l->n < W25_LN_MAX - 2; i++) {
        l->b[l->n++] = hx[b[i] >> 4];
        l->b[l->n++] = hx[b[i] & 15];
    }
}

/* Any nonzero byte in the first `n` of `b` -- an all-zero
 * "random" buffer is a fabricated read, not entropy. */
static int gr_nz(const unsigned char *b, int n)
{
    int i, nz = 0;
    for (i = 0; i < n; i++)
        nz |= b[i] != 0;
    return nz;
}

/* Byte-compare over `n`: 1 iff the buffers differ somewhere
 * -- the two-reads-distinct proof. */
static int gr_diff(const unsigned char *a, const unsigned char *b,
                   int n)
{
    int i, d = 0;
    for (i = 0; i < n; i++)
        d |= a[i] != b[i];
    return d;
}

/* Guest-ms between two CLOCK_MONOTONIC reads -- the racing
 * guest clock (~6000x wall under this carrier) means dt is
 * RECORDED, never asserted. */
static long gr_dt(const struct w25_timespec *a,
                  const struct w25_timespec *b)
{
    return (b->tv_sec - a->tv_sec) * 1000 +
           (b->tv_nsec - a->tv_nsec) / 1000000;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char ins_b[16], nbk_b[16], blk_b[16],
        a_b[16], b_b[16], urd_b[16], rnd_b[16], grn_b[16],
        big_b[512];
    struct w25_timespec t0, t1;
    long fd, gb, dt_b, dt_r, dt_g;
    long ins, nbk, blk, gna, gnb, z, ef, ei, urd, rnd, grn, big;
    int ins_ok, nbk_ok, blk_ok, gnr_ok, bnd_ok, urd_ok, rnd_ok,
        dev_ok, grn_ok, big_ok, src_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);
    gb = 0;

    /* --- ini ----------------------------------------------------
     * pid/ppid identity + a CLOCK_MONOTONIC read rc -- the
     * clock's dt fields are only meaningful if the syscall
     * itself answers. */
    {
        long crc = w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0);
        w25_ln_str(&ln, "veridian-ldd guest: w25gr ini pid=");
        w25_ln_u32(&ln, (unsigned long)w25_getpid());
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)w25_getppid());
        w25_ln_str(&ln, " clk=");
        gr_ln_long(&ln, crc);
        w25_ln_flush(&ln);
    }

    /* --- ins: GRND_INSECURE, the never-blocking door ------------
     * The insecure path skips the seeded check entirely -- it
     * is the one call guaranteed to answer even on an unseeded
     * pool, so it cannot perturb the seed state the blocking
     * legs then measure. Real bytes or the verbatim rc. */
    ins = w25_getrandom(ins_b, 16, W25_GRND_INSECURE);
    if (ins > 0)
        gb += ins;
    ins_ok = ins == 16 && gr_nz(ins_b, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr ins rc=");
    gr_ln_long(&ln, ins);
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)gr_nz(ins_b, 16));
    w25_ln_str(&ln, " hd=");
    gr_hd8(&ln, ins_b);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ins_ok);
    w25_ln_flush(&ln);

    /* --- nbk: GRND_NONBLOCK, honest -EAGAIN if unseeded ---------
     * Returns immediately either way: 16 real bytes on a
     * seeded pool, a verbatim -EAGAIN on an unseeded one. Both
     * are honest answers; a fabricated fill under NONBLOCK is
     * the only failure (rc==16 with zero/copied bytes cannot
     * happen from a real kernel -- nz records the fill). */
    nbk = w25_getrandom(nbk_b, 16, W25_GRND_NONBLOCK);
    if (nbk > 0)
        gb += nbk;
    nbk_ok = (nbk == 16 && gr_nz(nbk_b, 16)) ||
             nbk == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25gr nbk rc=");
    gr_ln_long(&ln, nbk);
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)gr_nz(nbk_b, 16));
    w25_ln_str(&ln, " hd=");
    gr_hd8(&ln, nbk_b);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nbk_ok);
    w25_ln_flush(&ln);

    /* --- blk: the first BLOCKING getrandom, dt recorded ---------
     * flags=0 may legitimately block until the pool seeds --
     * the dt is the honest record either way (the racing guest
     * clock, ~6000x wall, is the lens; a real block is real
     * guest time). A -EAGAIN here is a REAL MODEL DEFECT:
     * blocking getrandom must not EAGAIN. */
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0);
    blk = w25_getrandom(blk_b, 16, 0);
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &t1);
    dt_b = gr_dt(&t0, &t1);
    if (blk > 0)
        gb += blk;
    blk_ok = blk == 16 && gr_nz(blk_b, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr blk rc=");
    gr_ln_long(&ln, blk);
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)gr_nz(blk_b, 16));
    w25_ln_str(&ln, " hd=");
    gr_hd8(&ln, blk_b);
    w25_ln_str(&ln, " dt=");
    gr_ln_long(&ln, dt_b);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)blk_ok);
    w25_ln_flush(&ln);

    /* --- gnr: two blocking calls, byte-distinct, nonzero --------
     * The "real bytes" proof: two calls return DISTINCT
     * buffers -- an all-equal or all-zero pair is a fabricated
     * read, not entropy. */
    gna = w25_getrandom(a_b, 16, 0);
    gnb = w25_getrandom(b_b, 16, 0);
    if (gna > 0)
        gb += gna;
    if (gnb > 0)
        gb += gnb;
    gnr_ok = gna == 16 && gnb == 16 && gr_diff(a_b, b_b, 16) &&
             gr_nz(a_b, 16) && gr_nz(b_b, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr gnr a=");
    gr_ln_long(&ln, gna);
    w25_ln_str(&ln, " b=");
    gr_ln_long(&ln, gnb);
    w25_ln_str(&ln, " diff=");
    w25_ln_u32(&ln, (unsigned long)gr_diff(a_b, b_b, 16));
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)(gr_nz(a_b, 16) &
                                    gr_nz(b_b, 16)));
    w25_ln_str(&ln, " hd1=");
    gr_hd8(&ln, a_b);
    w25_ln_str(&ln, " hd2=");
    gr_hd8(&ln, b_b);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)gnr_ok);
    w25_ln_flush(&ln);

    /* --- bnd: the refusal doors ---------------------------------
     * buflen-0 is legal and returns 0; a buffer the kernel
     * cannot copy to ((void *)1, below the lowest mapped page)
     * answers -EFAULT verbatim; flags=~0u -- bits outside the
     * GRND_* set -- answers -EINVAL verbatim. */
    z = w25_getrandom(a_b, 0, 0);
    ef = w25_getrandom((void *)1, 16, 0);
    ei = w25_getrandom(a_b, 16, 0xffffffffu);
    bnd_ok = z == 0 && ef == -W25_EFAULT && ei == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25gr bnd z=");
    gr_ln_long(&ln, z);
    w25_ln_str(&ln, " ef=");
    gr_ln_long(&ln, ef);
    w25_ln_str(&ln, " ei=");
    gr_ln_long(&ln, ei);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)bnd_ok);
    w25_ln_flush(&ln);

    /* --- urd: read() on /dev/urandom -----------------------------
     * The device-door half of the urandom leg: real bytes
     * through the char node, not the syscall. */
    fd = w25_open("/dev/urandom", O_RDONLY, 0);
    urd = -1;
    if (fd >= 0) {
        urd = w25_read((int)fd, (char *)urd_b, 16);
        w25_close((int)fd);
    }
    if (urd > 0)
        gb += urd;
    urd_ok = fd >= 0 && urd == 16 && gr_nz(urd_b, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr urd rc=");
    gr_ln_long(&ln, urd);
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)gr_nz(urd_b, 16));
    w25_ln_str(&ln, " hd=");
    gr_hd8(&ln, urd_b);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)urd_ok);
    w25_ln_flush(&ln);

    /* --- rnd: the first read() on /dev/random, dt recorded ------
     * The same honesty rule as blk: a first read may
     * legitimately block until the pool seeds -- the dt is
     * recorded, never fabricated. */
    fd = w25_open("/dev/random", O_RDONLY, 0);
    rnd = -1;
    dt_r = -1;
    if (fd >= 0) {
        w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0);
        rnd = w25_read((int)fd, (char *)rnd_b, 16);
        w25_clock_gettime(W25_CLOCK_MONOTONIC, &t1);
        dt_r = gr_dt(&t0, &t1);
        w25_close((int)fd);
    }
    if (rnd > 0)
        gb += rnd;
    rnd_ok = fd >= 0 && rnd == 16 && gr_nz(rnd_b, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr rnd rc=");
    gr_ln_long(&ln, rnd);
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)gr_nz(rnd_b, 16));
    w25_ln_str(&ln, " hd=");
    gr_hd8(&ln, rnd_b);
    w25_ln_str(&ln, " dt=");
    gr_ln_long(&ln, dt_r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rnd_ok);
    w25_ln_flush(&ln);

    /* --- dev: the two devices' buffers differ byte-wise ---------
     * distinct reads, not copies -- the byte-compare gates on
     * both device reads having filled honestly. */
    {
        int d = gr_diff(urd_b, rnd_b, 16);
        dev_ok = urd_ok && rnd_ok && d;
        w25_ln_str(&ln, "veridian-ldd guest: w25gr dev diff=");
        w25_ln_u32(&ln, (unsigned long)d);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)dev_ok);
        w25_ln_flush(&ln);
    }

    /* --- grn: the GRND_RANDOM source door, dt recorded ----------
     * The flags door to the random source -- same block-or-
     * fill honesty: the dt is recorded; a -EAGAIN here is a
     * real defect. */
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0);
    grn = w25_getrandom(grn_b, 16, W25_GRND_RANDOM);
    w25_clock_gettime(W25_CLOCK_MONOTONIC, &t1);
    dt_g = gr_dt(&t0, &t1);
    if (grn > 0)
        gb += grn;
    grn_ok = grn == 16 && gr_nz(grn_b, 16);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr grn rc=");
    gr_ln_long(&ln, grn);
    w25_ln_str(&ln, " nz=");
    w25_ln_u32(&ln, (unsigned long)gr_nz(grn_b, 16));
    w25_ln_str(&ln, " hd=");
    gr_hd8(&ln, grn_b);
    w25_ln_str(&ln, " dt=");
    gr_ln_long(&ln, dt_g);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)grn_ok);
    w25_ln_flush(&ln);

    /* --- big: the 512-byte request, verbatim rc ------------------
     * Entropy-exhaustion honesty: a >256-byte request either
     * fills whole or returns the kernel's own per-call bound
     * -- the rc is recorded verbatim, no invented policy. */
    big = w25_getrandom(big_b, 512, 0);
    if (big > 0)
        gb += big;
    big_ok = big > 0 &&
             gr_nz(big_b, big > 512 ? 512 : (int)big);
    w25_ln_str(&ln, "veridian-ldd guest: w25gr big req=512 rc=");
    gr_ln_long(&ln, big);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)big_ok);
    w25_ln_flush(&ln);

    /* --- src: the guest byte total --------------------------------
     * The guest-side accounting the census-side correlation
     * binds: the `w25gr done` census carries the rng leg's
     * device-side ledger verbatim (rqf= fills, rqb= bytes,
     * rqq= requestq chains) -- rqq>0 names that the guest's
     * bytes COULD have come through the rng virtqueue into
     * the pool the kernel mixed them out of. The byte
     * streams themselves can never match across the device
     * boundary (the kernel remixes device bytes -- a literal
     * fp==hd match would be a fabricated stream). */
    src_ok = gb > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25gr src gb=");
    gr_ln_long(&ln, gb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)src_ok);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded event: the
     * flag-door fills, the refusal rcs, the device reads, the
     * byte-compares, and the guest byte total. */
    ok = ins_ok && nbk_ok && blk_ok && gnr_ok && bnd_ok &&
         urd_ok && rnd_ok && dev_ok && grn_ok && big_ok &&
         src_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25gr all ins=");
    w25_ln_u32(&ln, (unsigned long)ins_ok);
    w25_ln_str(&ln, " nbk=");
    w25_ln_u32(&ln, (unsigned long)nbk_ok);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, (unsigned long)blk_ok);
    w25_ln_str(&ln, " gnr=");
    w25_ln_u32(&ln, (unsigned long)gnr_ok);
    w25_ln_str(&ln, " bnd=");
    w25_ln_u32(&ln, (unsigned long)bnd_ok);
    w25_ln_str(&ln, " urd=");
    w25_ln_u32(&ln, (unsigned long)urd_ok);
    w25_ln_str(&ln, " rnd=");
    w25_ln_u32(&ln, (unsigned long)rnd_ok);
    w25_ln_str(&ln, " dev=");
    w25_ln_u32(&ln, (unsigned long)dev_ok);
    w25_ln_str(&ln, " grn=");
    w25_ln_u32(&ln, (unsigned long)grn_ok);
    w25_ln_str(&ln, " big=");
    w25_ln_u32(&ln, (unsigned long)big_ok);
    w25_ln_str(&ln, " src=");
    w25_ln_u32(&ln, (unsigned long)src_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry sets the call-site parity by hand. */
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
