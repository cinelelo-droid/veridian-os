/* w25-fadvise-init -- the guest-side posix_fadvise(2) /
 * fadvise64(2) driver for the w25-fadvise lane. Runs as /init
 * inside the packed cpio (the w25 family precedent: a tiny
 * static -nostdlib persona, no busybox). No fadvise mark exists
 * anywhere in the tree -- the file-advisory surface is
 * unexercised until this persona. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   opn   open /w25fa.tmp on the writable rootfs
 *         (O_RDWR|CREAT|TRUNC) + write the 16 KiB pattern
 *         (b[i] = i*0x9e+0x3d) -- the real file every advice
 *         door operates on.
 *   rd0   pread64 whole-file baseline: rd= bytes + the FNV-1a
 *         64-bit checksum ck= the re-read proofs compare
 *         verbatim.
 *   wil   fadvise64(fd, 0, 0, WILLNEED) rc=0 + whole-file
 *         re-read preserved (pv=1) -- the prefetch door.
 *   rnd   fadvise64 RANDOM rc=0, pv=1.
 *   seq   fadvise64 SEQUENTIAL rc=0, pv=1.
 *   nrm   fadvise64 NORMAL rc=0, pv=1 -- the advice reset.
 *   nrs   fadvise64 NOREUSE rc=0, pv=1.
 *   rng   the ranged door: fadvise64(fd, 4096, 8192, WILLNEED)
 *         rc=0 + the [4096,12288) slice re-reads preserved.
 *   dnt   ranged page-cache drop: fadvise64(fd, 4096, 8192,
 *         DONTNEED) rc=0 + the slice re-reads preserved --
 *         on ramfs the cache pages ARE the file, so a drop
 *         can only return the same bytes.
 *   wdn   whole-file DONTNEED (offset 0, len 0 = "to EOF")
 *         rc=0 + whole-file re-read preserved.
 *   eib   fadvise64 with advice 99 -> -EINVAL.
 *   ebf   fadvise64 on a closed fd -> -EBADF.
 *   wro   fadvise64 on the file opened O_WRONLY -> rc=0:
 *         vfs_fadvise has no FMODE_READ gate, so the
 *         O_WRONLY vs O_RDONLY distinction POSIX hints at
 *         (EBADF for not-open-for-reading) is one the Linux
 *         ABI does not make -- recorded verbatim.
 *   esp   fadvise64 on a pipe end -> -ESPIPE (no i_mapping).
 *   cls   close teardown on the scratch fd -- u= count of
 *         rc==0.
 *   cnt   the leg ledger: fv= fadvise64 calls, op= opens,
 *         wr= writes, pr= preads, cl= closes.
 *   all   aggregate; park.
 *
 * The honest bound: fadvise is advisory -- the wire claim per
 * door is acceptance (rc) plus byte-identical re-reads, never
 * a kernel-internal readahead state. Any failure to mint a
 * stage's own verdict emits `w25fa fail <stage>` verbatim and
 * parks -- `fail` sits between the prefix and the stage name
 * so no census needle can alias it (zero exclusion guards by
 * construction, same as w25-madvise). Wire order is the causal
 * order:
 *
 *   ini < opn < rd0 < wil < rnd < seq < nrm < nrs < rng < dnt
 *   < wdn < eib < ebf < wro < esp < cls < cnt < all
 *
 * Single-writer COM1 discipline: this persona never forks and
 * installs no signal handler -- every mark emits from the main
 * flow after its own rc check. -nostdlib static binary -- the
 * radix-12 payload budget rules glibc statics out, same as the
 * rest of the w25 family.
 */
#include "w25-fadvise-uart.h"

#define W25FA_FILE_LEN 16384UL
#define W25FA_RANGE_OFF 4096UL
#define W25FA_RANGE_LEN 8192UL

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
    w25_ln_str(ln, "veridian-ldd guest: w25fa fail ");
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

/* A 16-nibble hex field for the FNV-1a checksum fields (the
 * 8-nibble shared helper clips the u64). */
static void w25fa_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* Signed decimal for the rc/errno fields (rc=-9 / rc=-22 /
 * rc=-29 carry the sign verbatim). */
static void w25fa_i64(struct w25_ln *l, long v)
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
static unsigned long w25fa_fnv(const volatile unsigned char *p,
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

/* The file pattern: b[i] = i*0x9e+0x3d. */
static void w25fa_fill(volatile unsigned char *p, unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++)
        p[i] = (unsigned char)(i * 0x9e + 0x3d);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char filepat[W25FA_FILE_LEN];
    static unsigned char rdbuf[W25FA_FILE_LEN];
    int fd = -1;
    int pf[2];
    long r, w, rd;
    int ok, pv, u_ok;
    unsigned long ck = 0, ckx;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_opn, v_rd0, v_wil, v_rnd, v_seq, v_nrm, v_nrs;
    int v_rng, v_dnt, v_wdn, v_eib, v_ebf, v_wro, v_esp, v_cls;
    unsigned long n_fv = 0, n_op = 0, n_wr = 0, n_pr = 0;
    unsigned long n_cl = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* opn -- the real file every door operates on: create
     * /w25fa.tmp on the writable rootfs and lay down the
     * 16 KiB pattern. */
    w25fa_fill(filepat, W25FA_FILE_LEN);
    fd = (int)w25_open("/w25fa.tmp",
                       O_RDWR | W25FA_O_CREAT | W25FA_O_TRUNC,
                       0600);
    n_op++;
    w = (fd >= 0) ? w25_write(fd, (const char *)filepat,
                              W25FA_FILE_LEN)
                  : -1;
    n_wr++;
    v_opn = (fd >= 0 && w == (long)W25FA_FILE_LEN);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa opn fd=");
    w25fa_i64(&ln, fd);
    w25_ln_str(&ln, " w=");
    w25fa_i64(&ln, w);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_opn);
    w25_ln_flush(&ln);
    if (!v_opn)
        fail(&ln, "opn");

    /* rd0 -- the whole-file baseline: the checksum every
     * advice door's re-read must reproduce verbatim. */
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    ckx = w25fa_fnv(filepat, W25FA_FILE_LEN);
    if (rd == (long)W25FA_FILE_LEN)
        ck = w25fa_fnv(rdbuf, W25FA_FILE_LEN);
    v_rd0 = (rd == (long)W25FA_FILE_LEN && ck == ckx && ck != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa rd0 rd=");
    w25fa_i64(&ln, rd);
    w25_ln_str(&ln, " ck=");
    w25fa_hex16(&ln, ck);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rd0);
    w25_ln_flush(&ln);
    if (!v_rd0)
        fail(&ln, "rd0");

    /* wil/rnd/seq/nrm/nrs -- the whole-file advisory doors
     * (len 0 = "to EOF"): acceptance (rc 0) plus the bytes
     * re-read identical to the baseline -- advisory is
     * semantic-preserving, so every advice leaves the byte
     * stream verbatim. */
    r = w25fa_fadvise(fd, 0, 0, W25FA_FADV_WILLNEED);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    pv = (rd == (long)W25FA_FILE_LEN &&
          w25fa_fnv(rdbuf, W25FA_FILE_LEN) == ck);
    v_wil = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa wil rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_wil);
    w25_ln_flush(&ln);
    if (!v_wil)
        fail(&ln, "wil");

    r = w25fa_fadvise(fd, 0, 0, W25FA_FADV_RANDOM);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    pv = (rd == (long)W25FA_FILE_LEN &&
          w25fa_fnv(rdbuf, W25FA_FILE_LEN) == ck);
    v_rnd = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa rnd rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rnd);
    w25_ln_flush(&ln);
    if (!v_rnd)
        fail(&ln, "rnd");

    r = w25fa_fadvise(fd, 0, 0, W25FA_FADV_SEQUENTIAL);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    pv = (rd == (long)W25FA_FILE_LEN &&
          w25fa_fnv(rdbuf, W25FA_FILE_LEN) == ck);
    v_seq = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa seq rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_seq);
    w25_ln_flush(&ln);
    if (!v_seq)
        fail(&ln, "seq");

    r = w25fa_fadvise(fd, 0, 0, W25FA_FADV_NORMAL);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    pv = (rd == (long)W25FA_FILE_LEN &&
          w25fa_fnv(rdbuf, W25FA_FILE_LEN) == ck);
    v_nrm = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa nrm rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_flush(&ln);
    if (!v_nrm)
        fail(&ln, "nrm");

    r = w25fa_fadvise(fd, 0, 0, W25FA_FADV_NOREUSE);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    pv = (rd == (long)W25FA_FILE_LEN &&
          w25fa_fnv(rdbuf, W25FA_FILE_LEN) == ck);
    v_nrs = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa nrs rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nrs);
    w25_ln_flush(&ln);
    if (!v_nrs)
        fail(&ln, "nrs");

    /* rng -- the ranged door: offset+len WILLNEED over the
     * [4096,12288) slice, then that slice re-reads byte-
     * identical. */
    r = w25fa_fadvise(fd, W25FA_RANGE_OFF, W25FA_RANGE_LEN,
                      W25FA_FADV_WILLNEED);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_RANGE_LEN, W25FA_RANGE_OFF);
    n_pr++;
    pv = (rd == (long)W25FA_RANGE_LEN &&
          w25fa_fnv(rdbuf, W25FA_RANGE_LEN) ==
              w25fa_fnv(filepat + W25FA_RANGE_OFF,
                        W25FA_RANGE_LEN));
    v_rng = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa rng rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rng);
    w25_ln_flush(&ln);
    if (!v_rng)
        fail(&ln, "rng");

    /* dnt -- ranged page-cache drop: DONTNEED over the same
     * [4096,12288) slice. rc 0 and the slice still re-reads
     * byte-identical -- on the ramfs rootfs the cache pages
     * ARE the file, so a drop can only return the same
     * bytes. */
    r = w25fa_fadvise(fd, W25FA_RANGE_OFF, W25FA_RANGE_LEN,
                      W25FA_FADV_DONTNEED);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_RANGE_LEN, W25FA_RANGE_OFF);
    n_pr++;
    pv = (rd == (long)W25FA_RANGE_LEN &&
          w25fa_fnv(rdbuf, W25FA_RANGE_LEN) ==
              w25fa_fnv(filepat + W25FA_RANGE_OFF,
                        W25FA_RANGE_LEN));
    v_dnt = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa dnt rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dnt);
    w25_ln_flush(&ln);
    if (!v_dnt)
        fail(&ln, "dnt");

    /* wdn -- whole-file DONTNEED (offset 0, len 0): rc 0 and
     * the full file re-reads byte-identical. */
    r = w25fa_fadvise(fd, 0, 0, W25FA_FADV_DONTNEED);
    n_fv++;
    rd = w25fa_pread(fd, rdbuf, W25FA_FILE_LEN, 0);
    n_pr++;
    pv = (rd == (long)W25FA_FILE_LEN &&
          w25fa_fnv(rdbuf, W25FA_FILE_LEN) == ck);
    v_wdn = (r == 0 && pv);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa wdn rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_wdn);
    w25_ln_flush(&ln);
    if (!v_wdn)
        fail(&ln, "wdn");

    /* The refusal doors -- every rc recorded verbatim and
     * checked against the pinned errno. */
    r = w25fa_fadvise(fd, 0, 0, 99);
    n_fv++;
    v_eib = (r == -W25FA_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa eib rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eib);
    w25_ln_flush(&ln);
    if (!v_eib)
        fail(&ln, "eib");

    {
        int zfd = (int)w25_open("/dev/null", O_RDONLY, 0);
        n_op++;
        if (zfd >= 0) {
            w25_close(zfd);
            n_cl++;
        }
        r = w25fa_fadvise(zfd, 0, 0, W25FA_FADV_WILLNEED);
        n_fv++;
        v_ebf = (zfd >= 0 && r == -W25FA_EBADF);
        w25_ln_str(&ln, "veridian-ldd guest: w25fa ebf rc=");
        w25fa_i64(&ln, r);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_ebf);
        w25_ln_flush(&ln);
        if (!v_ebf)
            fail(&ln, "ebf");
    }

    /* wro -- the O_WRONLY door: vfs_fadvise carries no
     * FMODE_READ gate, so fadvise on the write-only fd is
     * ACCEPTED (rc 0) -- the O_WRONLY/O_RDONLY refusal the
     * POSIX wording hints at is not one the Linux ABI makes.
     * Recorded verbatim. */
    {
        int wfd = (int)w25_open("/w25fa.tmp", O_WRONLY, 0);
        n_op++;
        r = (wfd >= 0)
            ? w25fa_fadvise(wfd, 0, 0, W25FA_FADV_WILLNEED)
            : -1;
        n_fv++;
        if (wfd >= 0) {
            w25_close(wfd);
            n_cl++;
        }
        v_wro = (wfd >= 0 && r == 0);
        w25_ln_str(&ln, "veridian-ldd guest: w25fa wro fd=");
        w25fa_i64(&ln, wfd);
        w25_ln_str(&ln, " rc=");
        w25fa_i64(&ln, r);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_wro);
        w25_ln_flush(&ln);
        if (!v_wro)
            fail(&ln, "wro");
    }

    /* esp -- a pipe end carries no i_mapping: fadvise on it
     * must refuse -ESPIPE. */
    pf[0] = -1;
    pf[1] = -1;
    r = w25_pipe(pf);
    if (r == 0) {
        r = w25fa_fadvise(pf[0], 0, 0, W25FA_FADV_WILLNEED);
        n_fv++;
        w25_close(pf[0]);
        w25_close(pf[1]);
        n_cl += 2;
    }
    v_esp = (r == -W25FA_ESPIPE);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa esp rc=");
    w25fa_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_esp);
    w25_ln_flush(&ln);
    if (!v_esp)
        fail(&ln, "esp");

    /* cls -- teardown: close the scratch fd. */
    u_ok = 0;
    if (fd >= 0 && w25_close(fd) == 0)
        u_ok++;
    n_cl++;
    v_cls = (u_ok == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25fa cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: 12 fadvise64 calls, 3 opens,
     * 1 write, 9 preads, 5 closes. */
    w25_ln_str(&ln, "veridian-ldd guest: w25fa cnt fv=");
    w25_ln_u32(&ln, n_fv);
    w25_ln_str(&ln, " op=");
    w25_ln_u32(&ln, n_op);
    w25_ln_str(&ln, " wr=");
    w25_ln_u32(&ln, n_wr);
    w25_ln_str(&ln, " pr=");
    w25_ln_u32(&ln, n_pr);
    w25_ln_str(&ln, " cl=");
    w25_ln_u32(&ln, n_cl);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln,
               (unsigned long)(n_fv == 12 && n_op == 3 &&
                               n_wr == 1 && n_pr == 9 &&
                               n_cl == 5));
    w25_ln_flush(&ln);

    ok = v_ini && v_opn && v_rd0 && v_wil && v_rnd && v_seq &&
         v_nrm && v_nrs && v_rng && v_dnt && v_wdn && v_eib &&
         v_ebf && v_wro && v_esp && v_cls;
    /* Every stage field is derived from a recorded event --
     * syscall rcs, returned fds, checksum equality -- never a
     * compile-time literal. */
    w25_ln_str(&ln, "veridian-ldd guest: w25fa all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " opn=");
    w25_ln_u32(&ln, (unsigned long)v_opn);
    w25_ln_str(&ln, " rd0=");
    w25_ln_u32(&ln, (unsigned long)v_rd0);
    w25_ln_str(&ln, " wil=");
    w25_ln_u32(&ln, (unsigned long)v_wil);
    w25_ln_str(&ln, " rnd=");
    w25_ln_u32(&ln, (unsigned long)v_rnd);
    w25_ln_str(&ln, " seq=");
    w25_ln_u32(&ln, (unsigned long)v_seq);
    w25_ln_str(&ln, " nrm=");
    w25_ln_u32(&ln, (unsigned long)v_nrm);
    w25_ln_str(&ln, " nrs=");
    w25_ln_u32(&ln, (unsigned long)v_nrs);
    w25_ln_str(&ln, " rng=");
    w25_ln_u32(&ln, (unsigned long)v_rng);
    w25_ln_str(&ln, " dnt=");
    w25_ln_u32(&ln, (unsigned long)v_dnt);
    w25_ln_str(&ln, " wdn=");
    w25_ln_u32(&ln, (unsigned long)v_wdn);
    w25_ln_str(&ln, " eib=");
    w25_ln_u32(&ln, (unsigned long)v_eib);
    w25_ln_str(&ln, " ebf=");
    w25_ln_u32(&ln, (unsigned long)v_ebf);
    w25_ln_str(&ln, " wro=");
    w25_ln_u32(&ln, (unsigned long)v_wro);
    w25_ln_str(&ln, " esp=");
    w25_ln_u32(&ln, (unsigned long)v_esp);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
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
