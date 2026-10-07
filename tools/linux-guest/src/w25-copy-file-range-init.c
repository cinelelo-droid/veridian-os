/* w25-copy-file-range-init -- the guest-side copy_file_range(2)
 * driver for the w25-copy-file-range lane. Runs as /init inside
 * the packed cpio (the w25 family precedent: a tiny static
 * -nostdlib persona, no busybox). copy_file_range (syscall nr
 * 326) was never called anywhere in the corpus -- the w25
 * family's file-moving paths all rode read(2)/write(2) loops or
 * splice/sendsfile, and the copy_file_range contract itself
 * (the NULL-offset current-position door vs the explicit-offset
 * f_pos-frozen door, the EOF clamp, the same-inode overlap
 * refusal, the cross-superblock -EXDEV bound, the generic_
 * file_rw_checks refusal taxonomy) was never measured. The
 * chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   fix   the fixture: mkdir /w25cf.d + mkdir the mount target
 *         /w25cf.x + create/write the 64-byte source payload +
 *         create the empty destination -- every rc recorded.
 *   nul   the NULL-offset door: cfr(fi, NULL, fo, NULL, 64) --
 *         the copy starts at the CURRENT file positions and
 *         advances BOTH (pos==64 on both after a full copy).
 *   ofx   the explicit-offset door: cfr(fi, &8, fo, &4, 16) --
 *         16 bytes land at dst+4, the fds' positions stay
 *         frozen at 64, the passed offsets advance to
 *         24/20; a pread readback field-equals src+8.
 *   par   the EOF clamp: len 4096 from pos 48 copies the
 *         remaining 16 -- a short copy is success, not an
 *         error.
 *   eof   off_in at size: nothing to copy, rc 0.
 *   zln   len 0: rc 0 and the input position unmoved.
 *   sam   same-inode non-overlapping copy: cfr(fi, &0, frw,
 *         &128, 32) duplicates 32 bytes at offset 128 through
 *         a second OFD opened O_RDWR on the same inode (fi
 *         alone is O_RDONLY -- an unwritable fd_out would
 *         refuse -EBADF); the pread readback at 128
 *         field-equals the payload head.
 *   ovl   same-inode OVERLAPPING copy -> -EINVAL.
 *   snf   the same-fd NULL-NULL door: pos_in == pos_out ==
 *         the shared f_pos always overlaps -> -EINVAL
 *         (rides frw, the one descriptor open both ways).
 *   neg   negative off_in -> -EOVERFLOW (the uint64 wrap
 *         check fires before rw_verify_area).
 *   efl   flags != 0 -> -EINVAL (the syscall's own flag gate).
 *   efa   off_in at an unmapped address -> -EFAULT on
 *         copy_from_user.
 *   app   fd_out opened O_APPEND -> -EBADF.
 *   rir   fd_in opened O_WRONLY -> -EBADF.
 *   row   fd_out opened O_RDONLY -> -EBADF.
 *   clo   fd_in closed -> -EBADF on the fd lookup.
 *   pin   fd_in a pipe read end -> -EINVAL (!S_ISREG).
 *   pou   fd_out a pipe write end -> -EINVAL.
 *   nre   fd_in /dev/null (a char dev) -> -EINVAL.
 *   dir   fd_in a directory fd -> -EISDIR.
 *   dro   fd_out a directory fd -> -EISDIR.
 *   xdv   the superblock bound: mount a second tmpfs on
 *         /w25cf.x and cfr across (rootfs tmpfs -> mounted
 *         tmpfs) -> -EXDEV, while a same-sb copy inside the
 *         mount works (xr=8) -- the bound is the superblock,
 *         not the filesystem type.
 *   cls   teardown: close the long-lived fds (fi/fo/frw),
 *         unlink the files inside the mount before the umount
 *         (an open fd pins a mount busy), umount2, unlink the
 *         rootfs pair, rmdir both dirs -- u= counts rc==0 ops.
 *   cnt   the leg ledger: cf= copy_file_range calls, io=
 *         fd/namespace ops (open/close/read/write/pread/
 *         lseek/mkdir/rmdir/unlink/pipe), mt= mount+umount2.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc the
 * syscall returned plus state the persona read back itself
 * (fd positions via lseek(SEEK_CUR), payload bytes via
 * pread+memcmp, the mounted tmpfs's same-sb contrast). No
 * kernel-internal state is asserted. Any failure to mint a
 * stage's own verdict emits `w25cf fail <stage>` verbatim
 * and parks -- `fail` sits between the prefix and the stage
 * name so no census needle can alias it (zero exclusion
 * guards by construction). Wire order is the causal order:
 *
 *   ini < fix < nul < ofx < par < eof < zln < sam < ovl
 *   < snf < neg < efl < efa < app < rir < row < clo < pin
 *   < pou < nre < dir < dro < xdv < cls < cnt < all
 *
 * Every rc verdict was host-probed on 6.8.0-1061-aws under
 * sudo unshare BEFORE the guest run and re-verified against
 * the 7.1.13 guest's fs/read_write.c (generic_file_rw_checks:
 * dirs -EISDIR, non-REG -EINVAL, !R/!W/O_APPEND -EBADF;
 * generic_copy_file_checks: cross-sb -EXDEV without a matching
 * ->copy_file_range, pos+count uint64 wrap -EOVERFLOW,
 * same-inode overlap -EINVAL; rw_verify_area: pos<0 is
 * unreachable -- the wrap check fires first).
 *
 * Single-writer COM1 discipline: this persona never forks
 * and installs no signal handler -- every mark emits from
 * the main flow after its own rc check. -nostdlib static
 * binary -- the radix-12 payload budget rules glibc
 * statics out, same as the rest of the w25 family.
 */
#include "w25-copy-file-range-uart.h"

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
    w25_ln_str(ln, "veridian-ldd guest: w25cf fail ");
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
    static char pay[64];
    static char rb[64];
    static const char pdir[] = "/w25cf.d";
    static const char psrc[] = "/w25cf.d/src";
    static const char pdst[] = "/w25cf.d/dst";
    static const char pmnt[] = "/w25cf.x";
    static const char pxf[] = "/w25cf.x/xf";
    static const char pxg[] = "/w25cf.x/xg";
    int fi = -1, fo = -1, frw = -1, pf[2];
    long r, r2, r3, oi, oo, pa, pb;
    int i, u_ok;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_fix, v_nul, v_ofx, v_par, v_eof, v_zln;
    int v_sam, v_ovl, v_snf, v_neg, v_efl, v_efa, v_app;
    int v_rir, v_row, v_clo, v_pin, v_pou, v_nre, v_dir;
    int v_dro, v_xdv, v_cls, v_cnt;
    unsigned long n_cf = 0, n_io = 0, n_mt = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    for (i = 0; i < 64; i++)
        pay[i] = (char)('a' + (i % 26));

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* fix -- the fixture: the work dir, the mount target dir,
     * the 64-byte source payload written and rewound, the
     * empty destination minted. */
    r = w25cf_mkdir(pdir, 0700);
    n_io++;
    r2 = w25cf_mkdir(pmnt, 0700);
    n_io++;
    {
        int w = (int)w25_open(psrc, O_RDWR | W25CF_O_CREAT | W25CF_O_TRUNC, 0600);
        n_io++;
        r3 = w25_write(w, pay, 64);
        n_io++;
        w25_close(w);
        n_io++;
    }
    {
        int w = (int)w25_open(pdst, O_RDWR | W25CF_O_CREAT | W25CF_O_TRUNC, 0600);
        n_io++;
        w25_close(w);
        n_io++;
    }
    v_fix = (r == 0 && r2 == 0 && r3 == 64);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf fix rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25cf_i64(&ln, r2);
    w25_ln_str(&ln, " w=");
    w25cf_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fix);
    w25_ln_flush(&ln);
    if (!v_fix)
        fail(&ln, "fix");

    /* The long-lived trio: fi reads the source fresh (pos 0),
     * fo writes the destination fresh (pos 0), frw is a second
     * open file description on the SOURCE opened O_RDWR -- the
     * same-inode door's writable output side (fi alone can never
     * carry it: an O_RDONLY fd_out refuses -EBADF). */
    fi = (int)w25_open(psrc, O_RDONLY, 0);
    n_io++;
    fo = (int)w25_open(pdst, O_RDWR, 0);
    n_io++;
    frw = (int)w25_open(psrc, O_RDWR, 0);
    n_io++;
    if (fi < 0 || fo < 0 || frw < 0)
        fail(&ln, "fix");

    /* nul -- the NULL-offset door: NULL offsets bind the fds'
     * CURRENT positions (fi was rewound by the fresh open) and
     * a full copy advances BOTH to 64. The readback lands the
     * payload verbatim in dst. */
    r = w25cf_cfr(fi, 0, fo, 0, 64, 0);
    n_cf++;
    pa = w25cf_lseek(fi, 0, W25CF_SEEK_CUR);
    n_io++;
    pb = w25cf_lseek(fo, 0, W25CF_SEEK_CUR);
    n_io++;
    v_nul = (r == 64 && pa == 64 && pb == 64);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf nul rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " pa=");
    w25cf_i64(&ln, pa);
    w25_ln_str(&ln, " pb=");
    w25cf_i64(&ln, pb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nul);
    w25_ln_flush(&ln);
    if (!v_nul)
        fail(&ln, "nul");

    /* ofx -- the explicit-offset door: 16 bytes from src+8
     * land at dst+4; the fds' positions stay frozen at 64
     * while the passed offsets advance to 24/20. The pread
     * readback at dst+4 field-equals the payload at +8. */
    oi = 8;
    oo = 4;
    r = w25cf_cfr(fi, &oi, fo, &oo, 16, 0);
    n_cf++;
    pa = w25cf_lseek(fi, 0, W25CF_SEEK_CUR);
    n_io++;
    pb = w25cf_lseek(fo, 0, W25CF_SEEK_CUR);
    n_io++;
    r2 = w25cf_pread(fo, rb, 16, 4);
    n_io++;
    v_ofx = (r == 16 && pa == 64 && pb == 64 &&
             oi == 24 && oo == 20 &&
             r2 == 16 && w25cf_eq(rb, pay + 8, 16));
    w25_ln_str(&ln, "veridian-ldd guest: w25cf ofx rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " pa=");
    w25cf_i64(&ln, pa);
    w25_ln_str(&ln, " pb=");
    w25cf_i64(&ln, pb);
    w25_ln_str(&ln, " oi=");
    w25cf_i64(&ln, oi);
    w25_ln_str(&ln, " oo=");
    w25cf_i64(&ln, oo);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)(r2 == 16 && w25cf_eq(rb, pay + 8, 16)));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ofx);
    w25_ln_flush(&ln);
    if (!v_ofx)
        fail(&ln, "ofx");

    /* par -- the EOF clamp: asking 4096 from pos 48 copies
     * the remaining 16 and advances the position to EOF --
     * a short copy is a success rc, not an error. */
    w25cf_lseek(fi, 48, W25CF_SEEK_SET);
    n_io++;
    r = w25cf_cfr(fi, 0, fo, 0, 4096, 0);
    n_cf++;
    pa = w25cf_lseek(fi, 0, W25CF_SEEK_CUR);
    n_io++;
    v_par = (r == 16 && pa == 64);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf par rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " pa=");
    w25cf_i64(&ln, pa);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_par);
    w25_ln_flush(&ln);
    if (!v_par)
        fail(&ln, "par");

    /* eof -- off_in at i_size: the clamp shrinks the count
     * to zero BEFORE the copy -- rc 0, not an error. */
    oi = 64;
    oo = 128;
    r = w25cf_cfr(fi, &oi, fo, &oo, 8, 0);
    n_cf++;
    v_eof = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf eof rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eof);
    w25_ln_flush(&ln);
    if (!v_eof)
        fail(&ln, "eof");

    /* zln -- len 0: rc 0, and the ret>0 gate leaves the
     * input position exactly where it was. */
    r = w25cf_cfr(fi, 0, fo, 0, 0, 0);
    n_cf++;
    pa = w25cf_lseek(fi, 0, W25CF_SEEK_CUR);
    n_io++;
    v_zln = (r == 0 && pa == 64);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf zln rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " pa=");
    w25cf_i64(&ln, pa);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_zln);
    w25_ln_flush(&ln);
    if (!v_zln)
        fail(&ln, "zln");

    /* sam -- the same-inode door, non-overlapping: 32 bytes
     * from src+0 land inside the SAME file at +128 (past
     * EOF -- the file grows); the pread readback at 128
     * field-equals the payload head. The output rides frw --
     * a second OFD on the same inode, writable; the input
     * stays fi so both positions carry through their own
     * file descriptions. */
    oi = 0;
    oo = 128;
    r = w25cf_cfr(fi, &oi, frw, &oo, 32, 0);
    n_cf++;
    r2 = w25cf_pread(fi, rb, 32, 128);
    n_io++;
    v_sam = (r == 32 && r2 == 32 && w25cf_eq(rb, pay, 32));
    w25_ln_str(&ln, "veridian-ldd guest: w25cf sam rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)(r2 == 32 && w25cf_eq(rb, pay, 32)));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sam);
    w25_ln_flush(&ln);
    if (!v_sam)
        fail(&ln, "sam");

    /* ovl -- the same-inode OVERLAPPING copy: src 0..32 vs
     * dst 16..48 intersect -> -EINVAL. */
    oi = 0;
    oo = 16;
    r = w25cf_cfr(fi, &oi, frw, &oo, 32, 0);
    n_cf++;
    v_ovl = (r == -W25CF_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf ovl rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ovl);
    w25_ln_flush(&ln);
    if (!v_ovl)
        fail(&ln, "ovl");

    /* snf -- the same-fd NULL-NULL door: both offsets bind
     * the shared f_pos, so pos_in == pos_out always overlaps
     * -> -EINVAL. frw carries it -- the same-OFD shape needs a
     * descriptor open BOTH ways (O_RDONLY on the output side
     * would refuse -EBADF before the overlap check). */
    r = w25cf_cfr(frw, 0, frw, 0, 32, 0);
    n_cf++;
    v_snf = (r == -W25CF_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf snf rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_snf);
    w25_ln_flush(&ln);
    if (!v_snf)
        fail(&ln, "snf");

    /* neg -- a negative off_in: the uint64 wrap check
     * (pos_in + count < pos_in in unsigned domain) fires
     * before rw_verify_area's own signed check -> -EOVERFLOW
     * verbatim, not -EINVAL. */
    oi = -8;
    oo = 8;
    r = w25cf_cfr(fi, &oi, fo, &oo, 8, 0);
    n_cf++;
    v_neg = (r == -W25CF_EOVERFLOW);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf neg rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_neg);
    w25_ln_flush(&ln);
    if (!v_neg)
        fail(&ln, "neg");

    /* efl -- the syscall's own flag gate: any nonzero flags
     * word is -EINVAL (COPY_FILE_SPLICE never reaches
     * userspace). */
    r = w25cf_cfr(fi, 0, fo, 0, 8, 1);
    n_cf++;
    v_efl = (r == -W25CF_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf efl rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efl);
    w25_ln_flush(&ln);
    if (!v_efl)
        fail(&ln, "efl");

    /* efa -- off_in at an unmapped address faults on
     * copy_from_user -> -EFAULT. */
    oo = 8;
    r = w25cf_cfr(fi, (long *)1, fo, &oo, 8, 0);
    n_cf++;
    v_efa = (r == -W25CF_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf efa rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_flush(&ln);
    if (!v_efa)
        fail(&ln, "efa");

    /* app -- the O_APPEND output refusal: generic_
     * file_rw_checks rejects an append-mode fd_out with
     * -EBADF (an append-mode copy would break the offset
     * contract). */
    {
        int a = (int)w25_open(pdst, O_WRONLY | W25CF_O_APPEND, 0);
        n_io++;
        r = w25cf_cfr(fi, 0, a, 0, 8, 0);
        n_cf++;
        w25_close(a);
        n_io++;
    }
    v_app = (r == -W25CF_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf app rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_app);
    w25_ln_flush(&ln);
    if (!v_app)
        fail(&ln, "app");

    /* rir -- a write-only fd_in refuses -EBADF. */
    {
        int w = (int)w25_open(psrc, O_WRONLY, 0);
        n_io++;
        r = w25cf_cfr(w, 0, fo, 0, 8, 0);
        n_cf++;
        w25_close(w);
        n_io++;
    }
    v_rir = (r == -W25CF_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf rir rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rir);
    w25_ln_flush(&ln);
    if (!v_rir)
        fail(&ln, "rir");

    /* row -- a read-only fd_out refuses -EBADF. */
    {
        int rd = (int)w25_open(pdst, O_RDONLY, 0);
        n_io++;
        r = w25cf_cfr(fi, 0, rd, 0, 8, 0);
        n_cf++;
        w25_close(rd);
        n_io++;
    }
    v_row = (r == -W25CF_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf row rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_row);
    w25_ln_flush(&ln);
    if (!v_row)
        fail(&ln, "row");

    /* clo -- a closed fd_in refuses -EBADF at the fd
     * lookup itself. */
    {
        int z = (int)w25_open(psrc, O_RDONLY, 0);
        n_io++;
        w25_close(z);
        n_io++;
        r = w25cf_cfr(z, 0, fo, 0, 8, 0);
        n_cf++;
    }
    v_clo = (r == -W25CF_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf clo rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_clo);
    w25_ln_flush(&ln);
    if (!v_clo)
        fail(&ln, "clo");

    /* pin/pou -- a pipe end is not a regular file:
     * generic_file_rw_checks refuses !S_ISREG with -EINVAL
     * on EITHER side of the copy. */
    w25_pipe(pf);
    n_io++;
    r = w25cf_cfr(pf[0], 0, fo, 0, 8, 0);
    n_cf++;
    v_pin = (r == -W25CF_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf pin rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pin);
    w25_ln_flush(&ln);
    if (!v_pin)
        fail(&ln, "pin");
    r = w25cf_cfr(fi, 0, pf[1], 0, 8, 0);
    n_cf++;
    v_pou = (r == -W25CF_EINVAL);
    w25_close(pf[0]);
    n_io++;
    w25_close(pf[1]);
    n_io++;
    w25_ln_str(&ln, "veridian-ldd guest: w25cf pou rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pou);
    w25_ln_flush(&ln);
    if (!v_pou)
        fail(&ln, "pou");

    /* nre -- /dev/null is a char device: !S_ISREG on the
     * input side -> -EINVAL. */
    {
        int n0 = (int)w25_open("/dev/null", O_RDONLY, 0);
        n_io++;
        r = w25cf_cfr(n0, 0, fo, 0, 8, 0);
        n_cf++;
        w25_close(n0);
        n_io++;
    }
    v_nre = (r == -W25CF_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf nre rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nre);
    w25_ln_flush(&ln);
    if (!v_nre)
        fail(&ln, "nre");

    /* dir/dro -- a directory fd refuses -EISDIR on EITHER
     * side: the dir check precedes the !S_ISREG check. */
    {
        int d = (int)w25_open(pdir, O_RDONLY | W25CF_O_DIRECTORY, 0);
        n_io++;
        r = w25cf_cfr(d, 0, fo, 0, 8, 0);
        n_cf++;
        w25_close(d);
        n_io++;
    }
    v_dir = (r == -W25CF_EISDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf dir rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dir);
    w25_ln_flush(&ln);
    if (!v_dir)
        fail(&ln, "dir");
    {
        int d = (int)w25_open(pdir, O_RDONLY | W25CF_O_DIRECTORY, 0);
        n_io++;
        r = w25cf_cfr(fi, 0, d, 0, 8, 0);
        n_cf++;
        w25_close(d);
        n_io++;
    }
    v_dro = (r == -W25CF_EISDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf dro rc=");
    w25cf_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dro);
    w25_ln_flush(&ln);
    if (!v_dro)
        fail(&ln, "dro");

    /* xdv -- the superblock bound: a fresh tmpfs mount on
     * /w25cf.x shares the rootfs's filesystem TYPE but not
     * its superblock. tmpfs carries no ->copy_file_range, so
     * the cross-sb copy refuses -EXDEV while the same-sb
     * copy inside the mount succeeds (xr=8): the bound is
     * the superblock, not the filesystem type. */
    {
        long mrc = w25cf_mount_tmpfs(pmnt, "size=1m");
        int xi, xg;
        n_mt++;
        xi = (int)w25_open(pxf, O_RDWR | W25CF_O_CREAT | W25CF_O_TRUNC, 0600);
        n_io++;
        r = w25cf_cfr(fi, 0, xi, 0, 8, 0);
        n_cf++;
        xg = (int)w25_open(pxg, O_RDWR | W25CF_O_CREAT | W25CF_O_TRUNC, 0600);
        n_io++;
        r3 = w25_write(xg, pay, 8);
        n_io++;
        w25cf_lseek(xg, 0, W25CF_SEEK_SET);
        n_io++;
        r2 = w25cf_cfr(xg, 0, xi, 0, 8, 0);
        n_cf++;
        w25_close(xg);
        n_io++;
        w25_close(xi);
        n_io++;
        v_xdv = (mrc == 0 && r == -W25CF_EXDEV && r2 == 8 && r3 == 8);
        w25_ln_str(&ln, "veridian-ldd guest: w25cf xdv mrc=");
        w25cf_i64(&ln, mrc);
        w25_ln_str(&ln, " rc=");
        w25cf_i64(&ln, r);
        w25_ln_str(&ln, " xr=");
        w25cf_i64(&ln, r2);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_xdv);
        w25_ln_flush(&ln);
        if (!v_xdv)
            fail(&ln, "xdv");
    }

    /* cls -- teardown: the mount's own files unlink BEFORE
     * the umount (an open fd pins a mount busy), then the
     * rootfs pair, the two dirs, and the long-lived fds. */
    u_ok = 0;
    u_ok += (w25cf_unlink(pxf) == 0);
    n_io++;
    u_ok += (w25cf_unlink(pxg) == 0);
    n_io++;
    u_ok += (w25cf_umount2(pmnt, 0) == 0);
    n_mt++;
    u_ok += (w25cf_unlink(psrc) == 0);
    n_io++;
    u_ok += (w25cf_unlink(pdst) == 0);
    n_io++;
    u_ok += (w25cf_rmdir(pmnt) == 0);
    n_io++;
    u_ok += (w25cf_rmdir(pdir) == 0);
    n_io++;
    u_ok += (w25_close(fi) == 0);
    n_io++;
    u_ok += (w25_close(fo) == 0);
    n_io++;
    u_ok += (w25_close(frw) == 0);
    n_io++;
    v_cls = (u_ok == 10);
    w25_ln_str(&ln, "veridian-ldd guest: w25cf cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: every copy_file_range call
     * (including the refused doors), every fd/namespace op,
     * every mount/umount2 call. */
    v_cnt = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25cf cnt cf=");
    w25_ln_u32(&ln, n_cf);
    w25_ln_str(&ln, " io=");
    w25_ln_u32(&ln, n_io);
    w25_ln_str(&ln, " mt=");
    w25_ln_u32(&ln, n_mt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate re-print of every per-stage
     * verdict, then park. */
    w25_ln_str(&ln, "veridian-ldd guest: w25cf all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " fix=");
    w25_ln_u32(&ln, (unsigned long)v_fix);
    w25_ln_str(&ln, " nul=");
    w25_ln_u32(&ln, (unsigned long)v_nul);
    w25_ln_str(&ln, " ofx=");
    w25_ln_u32(&ln, (unsigned long)v_ofx);
    w25_ln_str(&ln, " par=");
    w25_ln_u32(&ln, (unsigned long)v_par);
    w25_ln_str(&ln, " eof=");
    w25_ln_u32(&ln, (unsigned long)v_eof);
    w25_ln_str(&ln, " zln=");
    w25_ln_u32(&ln, (unsigned long)v_zln);
    w25_ln_str(&ln, " sam=");
    w25_ln_u32(&ln, (unsigned long)v_sam);
    w25_ln_str(&ln, " ovl=");
    w25_ln_u32(&ln, (unsigned long)v_ovl);
    w25_ln_str(&ln, " snf=");
    w25_ln_u32(&ln, (unsigned long)v_snf);
    w25_ln_str(&ln, " neg=");
    w25_ln_u32(&ln, (unsigned long)v_neg);
    w25_ln_str(&ln, " efl=");
    w25_ln_u32(&ln, (unsigned long)v_efl);
    w25_ln_str(&ln, " efa=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_str(&ln, " app=");
    w25_ln_u32(&ln, (unsigned long)v_app);
    w25_ln_str(&ln, " rir=");
    w25_ln_u32(&ln, (unsigned long)v_rir);
    w25_ln_str(&ln, " row=");
    w25_ln_u32(&ln, (unsigned long)v_row);
    w25_ln_str(&ln, " clo=");
    w25_ln_u32(&ln, (unsigned long)v_clo);
    w25_ln_str(&ln, " pin=");
    w25_ln_u32(&ln, (unsigned long)v_pin);
    w25_ln_str(&ln, " pou=");
    w25_ln_u32(&ln, (unsigned long)v_pou);
    w25_ln_str(&ln, " nre=");
    w25_ln_u32(&ln, (unsigned long)v_nre);
    w25_ln_str(&ln, " dir=");
    w25_ln_u32(&ln, (unsigned long)v_dir);
    w25_ln_str(&ln, " dro=");
    w25_ln_u32(&ln, (unsigned long)v_dro);
    w25_ln_str(&ln, " xdv=");
    w25_ln_u32(&ln, (unsigned long)v_xdv);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, 1);
    w25_ln_flush(&ln);

    park();
}

/* _start: /init entry -- the kernel jumps here with no libc. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
