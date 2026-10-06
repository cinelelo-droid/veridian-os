/* w25-madvise-init -- the guest-side madvise(2) driver for the
 * w25-madvise lane. Runs as /init inside the packed cpio (the
 * w25 family precedent: a tiny static -nostdlib persona, no
 * busybox). No madvise mark exists anywhere in the tree -- the
 * advisory surface is unexercised until this persona. The
 * chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   map   mmap(0, 8 KiB, RW, PRIVATE|ANON) -> ptr= the
 *         kernel-picked VA the whole leg loops over.
 *   fil   fill 8192 bytes (b[i] = i*0x9e+0x3d) + the FNV-1a
 *         64-bit read-back checksum ck=.
 *   dnt   madvise(map, 8K, MADV_DONTNEED) rc=0, then the range
 *         re-reads zero-fill (z=1) -- the private-anon
 *         discard semantics, verbatim.
 *   rfi   refill the same map (salt 0x5a) + read-back ck2= --
 *         the discarded pages re-fault fresh and writable.
 *   dn2   a second MADV_DONTNEED on the same map: rc=0 and
 *         zero-fill again (z=1) -- the repeated-DONTNEED leg.
 *   wil   fill salt 0x11, madvise MADV_WILLNEED rc=0, contents
 *         preserved (pv=1) -- the advisory door accepted with
 *         no observable semantic change.
 *   rnd   MADV_RANDOM rc=0, pv=1.
 *   seq   MADV_SEQUENTIAL rc=0, pv=1.
 *   nrm   MADV_NORMAL rc=0, pv=1 -- the advice reset.
 *   fre   fill salt 0x33, madvise MADV_FREE rc=0; zp= records
 *         the observed post-state verbatim (1 = zeroed, 0 =
 *         retained) -- FREE's post-state is unspecified, so
 *         only rc enters the verdict.
 *   shm   the shared leg's own mapping: open /w25mad.tmp on
 *         the writable rootfs (O_RDWR|CREAT|TRUNC), write
 *         8192 bytes of file pattern A, fsync, then
 *         mmap MAP_SHARED + fill pattern B via the map and
 *         read it back (b=1).
 *   sdn   madvise(shm, 8K, DONTNEED) rc=0; re-read shows the
 *         range is NOT zeroed (z=0) -- the shared page cache
 *         keeps the dirty map-writes (mb=1) rather than the
 *         pre-map file bytes (fb=0). The shared-vs-private
 *         DONTNEED distinction, verbatim.
 *   eib   madvise with unknown advice 99 -> -EINVAL.
 *   eiu   madvise with an unaligned addr -> -EINVAL.
 *   enm   madvise DONTNEED on the never-mapped
 *         W25MAD_UNMAPPED_VA -> -ENOMEM.
 *   unm   teardown munmaps (private map + shared map) --
 *         u= the count of rc==0.
 *   cnt   the leg ledger: mv= madvise calls, mm= mmaps, um=
 *         munmaps.
 *   all   aggregate; park.
 *
 * The honest bound: any failure to mint a stage's own verdict
 * emits `w25mad fail <stage>` verbatim and parks -- `fail`
 * sits between the prefix and the stage name so no census
 * needle can alias it (zero exclusion guards by construction,
 * same as w25-mremap). Wire order is the causal order:
 *
 *   ini < map < fil < dnt < rfi < dn2 < wil < rnd < seq < nrm
 *   < fre < shm < sdn < eib < eiu < enm < unm < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks and
 * installs no signal handler -- every mark emits from the main
 * flow after its own rc check. -nostdlib static binary -- the
 * radix-12 payload budget rules glibc statics out, same as the
 * rest of the w25 family.
 *
 * Prefix divergence disclosed: the dispatch named `w25ma`, but
 * w25-mount-api already owns `w25ma <stage>` census arms on
 * this file's wire -- the lane rides `w25mad` so neither
 * census can alias the other (the w25efd eventfd precedent).
 */
#include "w25-madvise-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits between
 * the prefix and the stage name so the census needles can never
 * alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25mad fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25rz` prefix so a
 * garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty nodes the hush
 * opens. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25rz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25rz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25rz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25rz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* A 16-nibble hex field for addresses and checksums (the
 * 8-nibble shared helper clips both a canonical 47-bit user
 * address and the u64 FNV-1a). */
static void w25mad_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* Signed decimal for the rc/errno fields (rc=-12 / rc=-22
 * carry the sign verbatim). */
static void w25mad_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

/* FNV-1a over `n` bytes -- the contents checksum a stage
 * compares verbatim (byte-exact preservation is the claim; an
 * equal hash over the whole span is the honest stand-in a
 * 240-byte line can carry). */
static unsigned long w25mad_fnv(const volatile unsigned char *p,
                                unsigned long n)
{
    unsigned long h = 1469598103934665603UL;
    unsigned long i;
    for (i = 0; i < n; i++) {
        h ^= p[i];
        h *= 1099511628211UL;
    }
    return h;
}

/* The fill pattern: b[i] = i*0x9e+0x3d, xored with `salt` so
 * the mapping legs carry distinct bytes. */
static void w25mad_fill(volatile unsigned char *p, unsigned long n,
                        unsigned char salt)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        p[i] = (unsigned char)(i * 0x9e + 0x3d) ^ salt;
}

/* Byte-sum zero check over `n` bytes -- 1 only when every byte
 * reads 0x00 (the DONTNEED re-read proofs). */
static int w25mad_all_zero(const volatile unsigned char *p,
                           unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++) {
        if (p[i] != 0)
            return 0;
    }
    return 1;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char filepat[8192];
    unsigned long map = 0, shm = 0;
    unsigned long ck = 0, ckw = 0;
    int zfd = -1;
    long r;
    int ok, u_ok;
    int zp, mb, fb;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_map, v_fil, v_dnt, v_rfi, v_dn2, v_wil, v_rnd;
    int v_seq, v_nrm, v_fre, v_shm, v_sdn;
    int v_eib, v_eiu, v_enm, v_unm;
    unsigned long n_mv = 0, n_mm = 0, n_um = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* map -- the 8 KiB private anonymous RW map the whole leg
     * loops over. */
    r = w25mad_mmap(0, 8192,
                    W25MAD_PROT_READ | W25MAD_PROT_WRITE,
                    W25MAD_MAP_PRIVATE | W25MAD_MAP_ANONYMOUS,
                    -1, 0);
    n_mm++;
    map = (r > 0) ? (unsigned long)r : 0;
    v_map = (map != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad map ptr=");
    w25mad_hex16(&ln, map);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_map);
    w25_ln_flush(&ln);
    if (!v_map)
        fail(&ln, "map");

    /* fil -- pattern + the 8 KiB read-back checksum. */
    w25mad_fill((volatile unsigned char *)map, 8192, 0x00);
    ck = w25mad_fnv((const volatile unsigned char *)map, 8192);
    v_fil = (ck != 0 &&
             ck == w25mad_fnv((const volatile unsigned char *)map,
                              8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mad fil ck=");
    w25mad_hex16(&ln, ck);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fil);
    w25_ln_flush(&ln);
    if (!v_fil)
        fail(&ln, "fil");

    /* dnt -- THE zero-fill proof: MADV_DONTNEED drops the
     * private-anon pages; the range re-faults zero-fill on the
     * next touch. */
    r = w25mad_madvise(map, 8192, W25MAD_MADV_DONTNEED);
    n_mv++;
    {
        int z = w25mad_all_zero(
            (const volatile unsigned char *)map, 8192);
        v_dnt = (r == 0 && z == 1);
        w25_ln_str(&ln, "veridian-ldd guest: w25mad dnt rc=");
        w25mad_i64(&ln, r);
        w25_ln_str(&ln, " z=");
        w25_ln_u32(&ln, (unsigned long)z);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_dnt);
        w25_ln_flush(&ln);
        if (!v_dnt)
            fail(&ln, "dnt");
    }

    /* rfi -- the discarded range is writable again: a second
     * pattern lands on fresh demand-zero pages. */
    w25mad_fill((volatile unsigned char *)map, 8192, 0x5a);
    {
        unsigned long ck2 =
            w25mad_fnv((const volatile unsigned char *)map, 8192);
        v_rfi = (ck2 != 0 && ck2 != ck &&
                 ck2 == w25mad_fnv(
                     (const volatile unsigned char *)map, 8192));
        w25_ln_str(&ln, "veridian-ldd guest: w25mad rfi ck=");
        w25mad_hex16(&ln, ck2);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_rfi);
        w25_ln_flush(&ln);
        if (!v_rfi)
            fail(&ln, "rfi");
    }

    /* dn2 -- the repeated DONTNEED on the same private map:
     * rc 0 and zero-fill again. */
    r = w25mad_madvise(map, 8192, W25MAD_MADV_DONTNEED);
    n_mv++;
    {
        int z = w25mad_all_zero(
            (const volatile unsigned char *)map, 8192);
        v_dn2 = (r == 0 && z == 1);
        w25_ln_str(&ln, "veridian-ldd guest: w25mad dn2 rc=");
        w25mad_i64(&ln, r);
        w25_ln_str(&ln, " z=");
        w25_ln_u32(&ln, (unsigned long)z);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_dn2);
        w25_ln_flush(&ln);
        if (!v_dn2)
            fail(&ln, "dn2");
    }

    /* wil/rnd/seq/nrm -- the advisory doors: acceptance (rc 0)
     * plus contents preserved verbatim against the 0x11 fill.
     * The honest bound: these are hint-only doors -- the wire
     * records acceptance + no observable semantic change, not a
     * kernel-internal readahead state. */
    w25mad_fill((volatile unsigned char *)map, 8192, 0x11);
    ckw = w25mad_fnv((const volatile unsigned char *)map, 8192);
    r = w25mad_madvise(map, 8192, W25MAD_MADV_WILLNEED);
    n_mv++;
    v_wil = (r == 0 &&
             ckw == w25mad_fnv((const volatile unsigned char *)map,
                               8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mad wil rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)v_wil);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_wil);
    w25_ln_flush(&ln);
    if (!v_wil)
        fail(&ln, "wil");

    r = w25mad_madvise(map, 8192, W25MAD_MADV_RANDOM);
    n_mv++;
    v_rnd = (r == 0 &&
             ckw == w25mad_fnv((const volatile unsigned char *)map,
                               8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mad rnd rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)v_rnd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rnd);
    w25_ln_flush(&ln);
    if (!v_rnd)
        fail(&ln, "rnd");

    r = w25mad_madvise(map, 8192, W25MAD_MADV_SEQUENTIAL);
    n_mv++;
    v_seq = (r == 0 &&
             ckw == w25mad_fnv((const volatile unsigned char *)map,
                               8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mad seq rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)v_seq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_seq);
    w25_ln_flush(&ln);
    if (!v_seq)
        fail(&ln, "seq");

    r = w25mad_madvise(map, 8192, W25MAD_MADV_NORMAL);
    n_mv++;
    v_nrm = (r == 0 &&
             ckw == w25mad_fnv((const volatile unsigned char *)map,
                               8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mad nrm rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_flush(&ln);
    if (!v_nrm)
        fail(&ln, "nrm");

    /* fre -- MADV_FREE acceptance; the post-state is
     * unspecified (the kernel may keep the pages until it needs
     * them), so zp= records the observed zero-state verbatim
     * and only rc enters the verdict. */
    w25mad_fill((volatile unsigned char *)map, 8192, 0x33);
    r = w25mad_madvise(map, 8192, W25MAD_MADV_FREE);
    n_mv++;
    zp = w25mad_all_zero((const volatile unsigned char *)map, 8192);
    v_fre = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad fre rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " zp=");
    w25_ln_u32(&ln, (unsigned long)zp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fre);
    w25_ln_flush(&ln);
    if (!v_fre)
        fail(&ln, "fre");

    /* shm -- the shared leg's own mapping: a scratch file on
     * the writable rootfs (pattern A via write+fsync), mapped
     * MAP_SHARED, then pattern B written through the map and
     * read back (b=1). */
    {
        long w;
        zfd = (int)w25_open("/w25mad.tmp",
                            O_RDWR | W25MAD_O_CREAT |
                                W25MAD_O_TRUNC,
                            0600);
        if (zfd < 0)
            fail(&ln, "shm");
        w25mad_fill(filepat, 8192, 0xa5);
        w = w25_write(zfd, (const char *)filepat, 8192);
        {
            long fs = w25mad_fsync(zfd);
            r = w25mad_mmap(0, 8192,
                            W25MAD_PROT_READ | W25MAD_PROT_WRITE,
                            W25MAD_MAP_SHARED, zfd, 0);
            n_mm++;
            shm = (r > 0) ? (unsigned long)r : 0;
            v_shm = (w == 8192 && fs == 0 && shm != 0);
            /* the map-written pattern B reads back */
            if (shm) {
                static unsigned char bp[8192];
                unsigned long i;
                int b = 1;
                w25mad_fill((volatile unsigned char *)shm, 8192,
                            0x5c);
                w25mad_fill(bp, 8192, 0x5c);
                for (i = 0; i < 8192; i++)
                    if (((const volatile unsigned char *)shm)[i] !=
                        bp[i])
                        b = 0;
                v_shm = v_shm && b;
            }
            w25_ln_str(&ln,
                       "veridian-ldd guest: w25mad shm fd=");
            w25mad_i64(&ln, zfd);
            w25_ln_str(&ln, " w=");
            w25mad_i64(&ln, w);
            w25_ln_str(&ln, " fs=");
            w25mad_i64(&ln, fs);
            w25_ln_str(&ln, " ptr=");
            w25mad_hex16(&ln, shm);
            w25_ln_str(&ln, " b=");
            w25_ln_u32(&ln, (unsigned long)(shm != 0 &&
                       v_shm));
            w25_ln_str(&ln, " ok=");
            w25_ln_u32(&ln, (unsigned long)v_shm);
            w25_ln_flush(&ln);
            if (!v_shm)
                fail(&ln, "shm");
        }
    }

    /* sdn -- the shared-vs-private DONTNEED distinction:
     * same advice on a MAP_SHARED file mapping -- rc 0, but
     * the range does NOT re-fault zeros (z=0): the shared page
     * cache keeps the up-to-date contents, here the dirty
     * map-written pattern B (mb=1, fb=0 recorded verbatim). */
    r = w25mad_madvise(shm, 8192, W25MAD_MADV_DONTNEED);
    n_mv++;
    {
        int z = w25mad_all_zero(
            (const volatile unsigned char *)shm, 8192);
        unsigned long ckB = w25mad_fnv(
            (const volatile unsigned char *)shm, 8192);
        unsigned long refB;
        mb = 0;
        fb = 0;
        {
            static unsigned char bp2[8192];
            w25mad_fill(bp2, 8192, 0x5c);
            refB = w25mad_fnv(
                (const volatile unsigned char *)bp2, 8192);
        }
        if (ckB == refB)
            mb = 1;
        if (ckB == w25mad_fnv(
                (const volatile unsigned char *)filepat, 8192))
            fb = 1;
        v_sdn = (r == 0 && z == 0);
        w25_ln_str(&ln, "veridian-ldd guest: w25mad sdn rc=");
        w25mad_i64(&ln, r);
        w25_ln_str(&ln, " z=");
        w25_ln_u32(&ln, (unsigned long)z);
        w25_ln_str(&ln, " mb=");
        w25_ln_u32(&ln, (unsigned long)mb);
        w25_ln_str(&ln, " fb=");
        w25_ln_u32(&ln, (unsigned long)fb);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_sdn);
        w25_ln_flush(&ln);
        if (!v_sdn)
            fail(&ln, "sdn");
    }

    /* The refusal doors -- every rc recorded verbatim and
     * checked against the pinned errno. */
    r = w25mad_madvise(map, 8192, 99);
    n_mv++;
    v_eib = (r == -W25MAD_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad eib rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eib);
    w25_ln_flush(&ln);
    if (!v_eib)
        fail(&ln, "eib");

    r = w25mad_madvise(map + 1, 8192, W25MAD_MADV_DONTNEED);
    n_mv++;
    v_eiu = (r == -W25MAD_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad eiu rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eiu);
    w25_ln_flush(&ln);
    if (!v_eiu)
        fail(&ln, "eiu");

    r = w25mad_madvise(W25MAD_UNMAPPED_VA, 8192,
                       W25MAD_MADV_DONTNEED);
    n_mv++;
    v_enm = (r == -W25MAD_ENOMEM);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad enm rc=");
    w25mad_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_enm);
    w25_ln_flush(&ln);
    if (!v_enm)
        fail(&ln, "enm");

    /* unm -- teardown: the private base map and the shared
     * file map. */
    u_ok = 0;
    if (map && w25mad_munmap(map, 8192) == 0)
        u_ok++;
    n_um++;
    if (shm && w25mad_munmap(shm, 8192) == 0)
        u_ok++;
    n_um++;
    v_unm = (u_ok == 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25mad unm u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unm);
    w25_ln_flush(&ln);
    if (!v_unm)
        fail(&ln, "unm");

    if (zfd >= 0)
        w25_close(zfd);

    /* cnt -- the leg ledger: 11 madvise calls, 2 mmaps, 2
     * munmaps. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mad cnt mv=");
    w25_ln_u32(&ln, n_mv);
    w25_ln_str(&ln, " mm=");
    w25_ln_u32(&ln, n_mm);
    w25_ln_str(&ln, " um=");
    w25_ln_u32(&ln, n_um);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln,
               (unsigned long)(n_mv == 11 && n_mm == 2 &&
                               n_um == 2));
    w25_ln_flush(&ln);

    ok = v_ini && v_map && v_fil && v_dnt && v_rfi && v_dn2 &&
         v_wil && v_rnd && v_seq && v_nrm && v_fre && v_shm &&
         v_sdn && v_eib && v_eiu && v_enm && v_unm;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, returned pointers, checksum equality,
     * zero-fill scans -- never a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mad all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)v_map);
    w25_ln_str(&ln, " fil=");
    w25_ln_u32(&ln, (unsigned long)v_fil);
    w25_ln_str(&ln, " dnt=");
    w25_ln_u32(&ln, (unsigned long)v_dnt);
    w25_ln_str(&ln, " rfi=");
    w25_ln_u32(&ln, (unsigned long)v_rfi);
    w25_ln_str(&ln, " dn2=");
    w25_ln_u32(&ln, (unsigned long)v_dn2);
    w25_ln_str(&ln, " wil=");
    w25_ln_u32(&ln, (unsigned long)v_wil);
    w25_ln_str(&ln, " rnd=");
    w25_ln_u32(&ln, (unsigned long)v_rnd);
    w25_ln_str(&ln, " seq=");
    w25_ln_u32(&ln, (unsigned long)v_seq);
    w25_ln_str(&ln, " nrm=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_str(&ln, " fre=");
    w25_ln_u32(&ln, (unsigned long)v_fre);
    w25_ln_str(&ln, " shm=");
    w25_ln_u32(&ln, (unsigned long)v_shm);
    w25_ln_str(&ln, " sdn=");
    w25_ln_u32(&ln, (unsigned long)v_sdn);
    w25_ln_str(&ln, " eib=");
    w25_ln_u32(&ln, (unsigned long)v_eib);
    w25_ln_str(&ln, " eiu=");
    w25_ln_u32(&ln, (unsigned long)v_eiu);
    w25_ln_str(&ln, " enm=");
    w25_ln_u32(&ln, (unsigned long)v_enm);
    w25_ln_str(&ln, " unm=");
    w25_ln_u32(&ln, (unsigned long)v_unm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init
 * is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
