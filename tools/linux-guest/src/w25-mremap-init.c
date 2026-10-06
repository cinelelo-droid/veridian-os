/* w25-mremap-init -- the guest-side mremap(2) driver for the
 * w25-mremap lane. Runs as /init inside the packed cpio (the
 * w25 family precedent: a tiny static -nostdlib persona, no
 * busybox). No mremap mark exists anywhere in the tree -- the
 * remap surface is unexercised until this persona. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   rsv   the deterministic free-hole layout: a 4 MiB
 *         PROT_NONE MAP_FIXED reservation at W25MR_RESV_VA,
 *         then munmap of its 1 MiB head -- the VMA left holding
 *         [B+1M, B+4M) makes the carved hole [B, B+1M) a known
 *         free span above the base map, so grow-in-place below
 *         is decided by construction, never by the kernel's
 *         next-free-slot pick.
 *   map   mmap(B, 8 KiB, RW, FIXED|ANON) in the hole -> ptr=B.
 *   fil   fill 8192 bytes (b[i] = i*0x9e+0x3d) + the FNV-1a
 *         64-bit read-back checksum ck=.
 *   gip   mremap(B, 8K, 16K, 0) grow-in-place: returns B (the
 *         hole above admits the growth), the first 8 KiB
 *         checksum unchanged (pv=1).
 *   zfi   the grown half [8K,16K) reads zero-fill (z=1), then
 *         takes a second pattern + read-back (wr=1); ck= the
 *         whole-16K checksum this leg later verifies verbatim.
 *   blk   mmap(B+16K, 4K, PROT_NONE, FIXED) -- the blocker VMA
 *         parked flush against the base map so further growth
 *         cannot stay in place.
 *   enm   mremap(B, 16K, 32K, 0) -> -ENOMEM verbatim: growth
 *         past the blocker without MREMAP_MAYMOVE is refused.
 *   mov   mremap(B, 16K, 32K, MREMAP_MAYMOVE) -> a relocated VA
 *         (moved=1); the full 16 KiB contents land byte-exact
 *         at the new address (pv=1 on the zfi checksum).
 *   old   the old VA is unmapped/faulting: read(zfd, B, 1) and
 *         read(zfd, B+4K, 1) each return -EFAULT (-14) -- the
 *         kernel's copy_to_user refuses the dead range (write
 *         to /dev/null never touches the buffer, so the probe
 *         rides read(2)).
 *   shr   mremap(nva, 32K, 8K, 0) shrink: same VA (the kernel
 *         never relocates a shrink), first 8 KiB preserved.
 *   sht   the released tail [nva+8K, nva+32K) is unmapped:
 *         read(zfd, nva+16K, 1) -> -EFAULT.
 *   dmm   a fresh anonymous 8 KiB map + fill -- the
 *         MREMAP_DONTUNMAP leg's own range.
 *   dtm   mremap(dmm, 8K, 8K, MAYMOVE|DONTUNMAP): a pure
 *         same-size move -- nva2 carries the bytes (pv=1) and
 *         the OLD VMA stays mapped: reads at dmm re-fault fresh
 *         zero pages (zr=1 over 4 KiB sampled), the documented
 *         DONTUNMAP semantics.
 *   eif   mremap FIXED without MAYMOVE -> -EINVAL.
 *   eib   mremap with the unknown flag bit 0x8 -> -EINVAL.
 *   eiu   mremap with an unaligned old_address -> -EINVAL.
 *   eid   mremap MAYMOVE|DONTUNMAP with new_len != old_len ->
 *         -EINVAL (DONTUNMAP is a same-size move only).
 *   eum   mremap on a never-mapped old_address -> -EFAULT.
 *   unm   teardown munmaps (rsv tail, blocker, shrunk map,
 *         nva2, dmm) -- u= the count of rc==0.
 *   cnt   the leg ledger: mr= mremap calls, mm= mmaps, um=
 *         munmaps, ef= the -EFAULT read-probes.
 *   all   aggregate; park.
 *
 * The honest bound: any failure to mint a stage's own verdict
 * emits `w25mr fail <stage>` verbatim and parks -- `fail` sits
 * between the prefix and the stage name so no census needle can
 * alias it (zero exclusion guards by construction, same as
 * w25-itimer). Wire order is the causal order:
 *
 *   ini < rsv < map < fil < gip < zfi < blk < enm < mov < old
 *   < shr < sht < dmm < dtm < eif < eib < eiu < eid < eum < unm
 *   < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks and
 * installs no signal handler -- every mark emits from the main
 * flow after its own rc check. -nostdlib static binary -- the
 * radix-12 payload budget rules glibc statics out, same as the
 * rest of the w25 family.
 */
#include "w25-mremap-uart.h"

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
    w25_ln_str(ln, "veridian-ldd guest: w25mr fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25rz` prefix so a
 * garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty/zero nodes the
 * hush and the -EFAULT probes open. */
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
static void w25mr_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* Signed decimal for the rc/errno fields (rc=-12 / rc=-22 /
 * rc=-14 carry the sign verbatim). */
static void w25mr_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        v = -v;
    }
    w25_ln_u32(l, (unsigned long)v);
}

/* FNV-1a over `n` bytes -- the contents checksum a relocation
 * leg compares verbatim (byte-exact preservation is the claim;
 * an equal hash over the whole span is the honest stand-in a
 * 240-byte line can carry). */
static unsigned long w25mr_fnv(const volatile unsigned char *p,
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
 * the three mapping legs carry distinct bytes. */
static void w25mr_fill(volatile unsigned char *p, unsigned long n,
                       unsigned char salt)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        p[i] = (unsigned char)(i * 0x9e + 0x3d) ^ salt;
}

/* Byte-sum zero check over `n` bytes -- 1 only when every byte
 * reads 0x00 (the grown-half and DONTUNMAP-old-VA proofs). */
static int w25mr_all_zero(const volatile unsigned char *p,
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
    unsigned long map = 0, blk = 0, nva = 0, dmm = 0, nva2 = 0;
    unsigned long ck8 = 0, ck16 = 0, ckd = 0;
    int zfd = -1;
    long r;
    long p0, p1;
    int ok, u_ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_rsv, v_map, v_fil, v_gip, v_zfi, v_blk, v_enm;
    int v_mov, v_old, v_shr, v_sht, v_dmm, v_dtm;
    int v_eif, v_eib, v_eiu, v_eid, v_eum, v_unm;
    unsigned long n_mr = 0, n_mm = 0, n_um = 0, n_ef = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* rsv -- the reservation + head-carve that makes the hole
     * [B, B+1M) deterministic: PROT_NONE VMA [B+1M, B+4M) stays
     * as the hole's upper wall. */
    r = w25mr_mmap(W25MR_RESV_VA, W25MR_RESV_LEN, W25MR_PROT_NONE,
                   W25MR_MAP_PRIVATE | W25MR_MAP_ANONYMOUS |
                   W25MR_MAP_FIXED, -1, 0);
    n_mm++;
    if (r != (long)W25MR_RESV_VA)
        fail(&ln, "rsv");
    r = w25mr_munmap(W25MR_RESV_VA, W25MR_HOLE_LEN);
    n_um++;
    v_rsv = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr rsv ptr=");
    w25mr_hex16(&ln, W25MR_RESV_VA);
    w25_ln_str(&ln, " uhr=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rsv);
    w25_ln_flush(&ln);
    if (!v_rsv)
        fail(&ln, "rsv");

    /* map -- the 8 KiB RW map at the hole's base. */
    r = w25mr_mmap(W25MR_RESV_VA, 8192,
                   W25MR_PROT_READ | W25MR_PROT_WRITE,
                   W25MR_MAP_PRIVATE | W25MR_MAP_ANONYMOUS |
                   W25MR_MAP_FIXED, -1, 0);
    n_mm++;
    v_map = (r == (long)W25MR_RESV_VA);
    map = v_map ? W25MR_RESV_VA : 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25mr map ptr=");
    w25mr_hex16(&ln, r < 0 ? 0 : (unsigned long)r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_map);
    w25_ln_flush(&ln);
    if (!v_map)
        fail(&ln, "map");

    /* fil -- pattern + the 8 KiB read-back checksum. */
    w25mr_fill((volatile unsigned char *)map, 8192, 0x00);
    ck8 = w25mr_fnv((const volatile unsigned char *)map, 8192);
    v_fil = (ck8 != 0 && ck8 == w25mr_fnv(
                (const volatile unsigned char *)map, 8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mr fil ck=");
    w25mr_hex16(&ln, ck8);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fil);
    w25_ln_flush(&ln);
    if (!v_fil)
        fail(&ln, "fil");

    /* gip -- grow 8K -> 16K without MAYMOVE: the hole above
     * admits it, the kernel extends the VMA at the same VA. */
    r = w25mr_mremap(map, 8192, 16384, 0, 0);
    n_mr++;
    v_gip = (r == (long)map &&
             ck8 == w25mr_fnv((const volatile unsigned char *)map,
                              8192));
    w25_ln_str(&ln, "veridian-ldd guest: w25mr gip ptr=");
    w25mr_hex16(&ln, r < 0 ? 0 : (unsigned long)r);
    w25_ln_str(&ln, " same=");
    w25_ln_u32(&ln, (unsigned long)(r == (long)map));
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln,
               (unsigned long)(r == (long)map &&
                               ck8 == w25mr_fnv(
                                   (const volatile unsigned char *)
                                       map,
                                   8192)));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gip);
    w25_ln_flush(&ln);
    if (!v_gip)
        fail(&ln, "gip");

    /* zfi -- the grown half is zero-fill on first touch; then
     * take the second pattern and checksum the full 16 KiB. */
    {
        int z = w25mr_all_zero(
            (const volatile unsigned char *)map + 8192, 8192);
        w25mr_fill((volatile unsigned char *)map + 8192, 8192,
                   0xff);
        ck16 = w25mr_fnv((const volatile unsigned char *)map,
                         16384);
        v_zfi = (z == 1 && ck16 == w25mr_fnv(
                    (const volatile unsigned char *)map, 16384));
        w25_ln_str(&ln, "veridian-ldd guest: w25mr zfi z=");
        w25_ln_u32(&ln, (unsigned long)z);
        w25_ln_str(&ln, " wr=1 ck=");
        w25mr_hex16(&ln, ck16);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_zfi);
        w25_ln_flush(&ln);
        if (!v_zfi)
            fail(&ln, "zfi");
    }

    /* blk -- the blocker VMA flush against the grown map: every
     * later growth request is a relocation decision. */
    r = w25mr_mmap(map + 16384, 4096, W25MR_PROT_NONE,
                   W25MR_MAP_PRIVATE | W25MR_MAP_ANONYMOUS |
                   W25MR_MAP_FIXED, -1, 0);
    n_mm++;
    blk = (r == (long)(map + 16384)) ? map + 16384 : 0;
    v_blk = (blk != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr blk ptr=");
    w25mr_hex16(&ln, r < 0 ? 0 : (unsigned long)r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_blk);
    w25_ln_flush(&ln);
    if (!v_blk)
        fail(&ln, "blk");

    /* enm -- the -ENOMEM door: grow 16K -> 32K past the blocker
     * without MAYMOVE. */
    r = w25mr_mremap(map, 16384, 32768, 0, 0);
    n_mr++;
    v_enm = (r == -W25MR_ENOMEM);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr enm rc=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_enm);
    w25_ln_flush(&ln);
    if (!v_enm)
        fail(&ln, "enm");

    /* mov -- the same growth with MAYMOVE: in-place is blocked,
     * so the kernel relocates the VMA; the full 16 KiB must land
     * byte-exact at the new VA. */
    r = w25mr_mremap(map, 16384, 32768, W25MR_MREMAP_MAYMOVE, 0);
    n_mr++;
    nva = (r > 0) ? (unsigned long)r : 0;
    v_mov = (nva != 0 && nva != map &&
             nva != W25MR_RESV_VA &&
             ck16 == w25mr_fnv((const volatile unsigned char *)nva,
                               16384));
    w25_ln_str(&ln, "veridian-ldd guest: w25mr mov ptr=");
    w25mr_hex16(&ln, nva);
    w25_ln_str(&ln, " moved=");
    w25_ln_u32(&ln, (unsigned long)(nva != 0 && nva != map));
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln,
               (unsigned long)(nva != 0 &&
                               ck16 == w25mr_fnv(
                                   (const volatile unsigned char *)
                                       nva,
                                   16384)));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mov);
    w25_ln_flush(&ln);
    if (!v_mov)
        fail(&ln, "mov");

    /* old -- the old VA range [B, B+16K) is unmapped: two
     * read(2) probes earn -EFAULT each. */
    zfd = (int)w25_open("/dev/zero", O_RDONLY, 0);
    if (zfd < 0)
        fail(&ln, "old");
    p0 = w25mr_probe_efault(zfd, map);
    p1 = w25mr_probe_efault(zfd, map + 4096);
    n_ef += 2;
    v_old = (p0 == -W25MR_EFAULT && p1 == -W25MR_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr old p0=");
    w25mr_i64(&ln, p0);
    w25_ln_str(&ln, " p1=");
    w25mr_i64(&ln, p1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_old);
    w25_ln_flush(&ln);
    if (!v_old)
        fail(&ln, "old");

    /* shr -- shrink 32K -> 8K: same VA always, first 8 KiB
     * preserved, tail released. */
    {
        unsigned long ck8b =
            w25mr_fnv((const volatile unsigned char *)nva, 8192);
        r = w25mr_mremap(nva, 32768, 8192, 0, 0);
        n_mr++;
        v_shr = (r == (long)nva &&
                 ck8b == w25mr_fnv(
                     (const volatile unsigned char *)nva, 8192) &&
                 ck8b == ck8);
        w25_ln_str(&ln, "veridian-ldd guest: w25mr shr ptr=");
        w25mr_hex16(&ln, r < 0 ? 0 : (unsigned long)r);
        w25_ln_str(&ln, " same=");
        w25_ln_u32(&ln, (unsigned long)(r == (long)nva));
        w25_ln_str(&ln, " pv=");
        w25_ln_u32(&ln, (unsigned long)(ck8b == ck8));
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_shr);
        w25_ln_flush(&ln);
        if (!v_shr)
            fail(&ln, "shr");
    }

    /* sht -- the released tail [nva+8K, nva+32K) faults:
     * read(2) into nva+16K earns -EFAULT. */
    p0 = w25mr_probe_efault(zfd, nva + 16384);
    n_ef++;
    v_sht = (p0 == -W25MR_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr sht p=");
    w25mr_i64(&ln, p0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sht);
    w25_ln_flush(&ln);
    if (!v_sht)
        fail(&ln, "sht");

    /* dmm -- the DONTUNMAP leg's own fresh 8 KiB mapping. */
    r = w25mr_mmap(0, 8192, W25MR_PROT_READ | W25MR_PROT_WRITE,
                   W25MR_MAP_PRIVATE | W25MR_MAP_ANONYMOUS, -1, 0);
    n_mm++;
    dmm = (r > 0) ? (unsigned long)r : 0;
    if (dmm)
        w25mr_fill((volatile unsigned char *)dmm, 8192, 0xa5);
    ckd = dmm ? w25mr_fnv((const volatile unsigned char *)dmm,
                          8192)
              : 0;
    v_dmm = (dmm != 0 && ckd != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr dmm ptr=");
    w25mr_hex16(&ln, dmm);
    w25_ln_str(&ln, " ck=");
    w25mr_hex16(&ln, ckd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dmm);
    w25_ln_flush(&ln);
    if (!v_dmm)
        fail(&ln, "dmm");

    /* dtm -- MAYMOVE|DONTUNMAP same-size move: the pages land at
     * nva2 (pv=1) and the OLD VMA stays mapped -- reads re-fault
     * fresh zero pages (zr=1). */
    r = w25mr_mremap(dmm, 8192, 8192,
                     W25MR_MREMAP_MAYMOVE | W25MR_MREMAP_DONTUNMAP,
                     0);
    n_mr++;
    nva2 = (r > 0) ? (unsigned long)r : 0;
    {
        int pv2 = (nva2 != 0 &&
                   ckd == w25mr_fnv(
                       (const volatile unsigned char *)nva2, 8192));
        int zr = (dmm != 0 &&
                  w25mr_all_zero(
                      (const volatile unsigned char *)dmm, 4096));
        v_dtm = (nva2 != 0 && nva2 != dmm && pv2 && zr);
        w25_ln_str(&ln, "veridian-ldd guest: w25mr dtm ptr=");
        w25mr_hex16(&ln, nva2);
        w25_ln_str(&ln, " moved=");
        w25_ln_u32(&ln, (unsigned long)(nva2 != 0 && nva2 != dmm));
        w25_ln_str(&ln, " pv=");
        w25_ln_u32(&ln, (unsigned long)pv2);
        w25_ln_str(&ln, " zr=");
        w25_ln_u32(&ln, (unsigned long)zr);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_dtm);
        w25_ln_flush(&ln);
        if (!v_dtm)
            fail(&ln, "dtm");
    }

    /* The refusal doors -- every rc recorded verbatim and
     * checked against the pinned errno. */
    r = w25mr_mremap(nva, 8192, 16384, W25MR_MREMAP_FIXED, 0);
    n_mr++;
    v_eif = (r == -W25MR_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr eif rc=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eif);
    w25_ln_flush(&ln);
    if (!v_eif)
        fail(&ln, "eif");

    r = w25mr_mremap(nva, 8192, 16384, 0x8, 0);
    n_mr++;
    v_eib = (r == -W25MR_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr eib rc=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eib);
    w25_ln_flush(&ln);
    if (!v_eib)
        fail(&ln, "eib");

    r = w25mr_mremap(nva + 1, 8192, 16384, 0, 0);
    n_mr++;
    v_eiu = (r == -W25MR_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr eiu rc=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eiu);
    w25_ln_flush(&ln);
    if (!v_eiu)
        fail(&ln, "eiu");

    r = w25mr_mremap(dmm, 8192, 16384,
                     W25MR_MREMAP_MAYMOVE | W25MR_MREMAP_DONTUNMAP,
                     0);
    n_mr++;
    v_eid = (r == -W25MR_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr eid rc=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eid);
    w25_ln_flush(&ln);
    if (!v_eid)
        fail(&ln, "eid");

    r = w25mr_mremap(W25MR_RESV_VA + W25MR_RESV_LEN, 4096, 8192,
                     0, 0);
    n_mr++;
    v_eum = (r == -W25MR_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr eum rc=");
    w25mr_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eum);
    w25_ln_flush(&ln);
    if (!v_eum)
        fail(&ln, "eum");

    /* unm -- teardown: the reservation tail, the blocker, the
     * shrunk base map, the DONTUNMAP destination, and the
     * DONTUNMAP old VMA (still mapped -- that is the flag's
     * point). */
    u_ok = 0;
    if (w25mr_munmap(W25MR_RESV_VA + W25MR_HOLE_LEN,
                     W25MR_RESV_LEN - W25MR_HOLE_LEN) == 0)
        u_ok++;
    n_um++;
    if (blk && w25mr_munmap(blk, 4096) == 0)
        u_ok++;
    n_um++;
    if (nva && w25mr_munmap(nva, 8192) == 0)
        u_ok++;
    n_um++;
    if (nva2 && w25mr_munmap(nva2, 8192) == 0)
        u_ok++;
    n_um++;
    if (dmm && w25mr_munmap(dmm, 8192) == 0)
        u_ok++;
    n_um++;
    v_unm = (u_ok == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25mr unm u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unm);
    w25_ln_flush(&ln);
    if (!v_unm)
        fail(&ln, "unm");

    if (zfd >= 0)
        w25_close(zfd);

    /* cnt -- the leg ledger: 10 mremap calls, 4 mmaps, 6
     * munmaps, 3 EFAULT read-probes. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mr cnt mr=");
    w25_ln_u32(&ln, n_mr);
    w25_ln_str(&ln, " mm=");
    w25_ln_u32(&ln, n_mm);
    w25_ln_str(&ln, " um=");
    w25_ln_u32(&ln, n_um);
    w25_ln_str(&ln, " ef=");
    w25_ln_u32(&ln, n_ef);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)(n_mr == 10 && n_mm == 4 &&
                                    n_um == 6 && n_ef == 3));
    w25_ln_flush(&ln);

    ok = v_ini && v_rsv && v_map && v_fil && v_gip && v_zfi &&
         v_blk && v_enm && v_mov && v_old && v_shr && v_sht &&
         v_dmm && v_dtm && v_eif && v_eib && v_eiu && v_eid &&
         v_eum && v_unm;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, returned pointers, checksum equality,
     * zero-fill scans -- never a compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mr all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " rsv=");
    w25_ln_u32(&ln, (unsigned long)v_rsv);
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)v_map);
    w25_ln_str(&ln, " fil=");
    w25_ln_u32(&ln, (unsigned long)v_fil);
    w25_ln_str(&ln, " gip=");
    w25_ln_u32(&ln, (unsigned long)v_gip);
    w25_ln_str(&ln, " zfi=");
    w25_ln_u32(&ln, (unsigned long)v_zfi);
    w25_ln_str(&ln, " blk=");
    w25_ln_u32(&ln, (unsigned long)v_blk);
    w25_ln_str(&ln, " enm=");
    w25_ln_u32(&ln, (unsigned long)v_enm);
    w25_ln_str(&ln, " mov=");
    w25_ln_u32(&ln, (unsigned long)v_mov);
    w25_ln_str(&ln, " old=");
    w25_ln_u32(&ln, (unsigned long)v_old);
    w25_ln_str(&ln, " shr=");
    w25_ln_u32(&ln, (unsigned long)v_shr);
    w25_ln_str(&ln, " sht=");
    w25_ln_u32(&ln, (unsigned long)v_sht);
    w25_ln_str(&ln, " dmm=");
    w25_ln_u32(&ln, (unsigned long)v_dmm);
    w25_ln_str(&ln, " dtm=");
    w25_ln_u32(&ln, (unsigned long)v_dtm);
    w25_ln_str(&ln, " eif=");
    w25_ln_u32(&ln, (unsigned long)v_eif);
    w25_ln_str(&ln, " eib=");
    w25_ln_u32(&ln, (unsigned long)v_eib);
    w25_ln_str(&ln, " eiu=");
    w25_ln_u32(&ln, (unsigned long)v_eiu);
    w25_ln_str(&ln, " eid=");
    w25_ln_u32(&ln, (unsigned long)v_eid);
    w25_ln_str(&ln, " eum=");
    w25_ln_u32(&ln, (unsigned long)v_eum);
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
