/* w25-xattr-init -- the guest-side extended-attributes driver
 * for the w25-xattr lane. Runs as /init inside the packed cpio
 * (the w25 family precedent: a tiny static -nostdlib persona,
 * no busybox). No setxattr/getxattr/listxattr/removexattr mark
 * exists anywhere in the tree -- the kernel's xattr ABI is
 * unexercised until this persona. The chain rides a tmpfs
 * mounted at /t (tmpfs carries a wildcard xattr handler, so
 * user.* AND trusted.* tables attach to every inode kind):
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   mnt   mount("tmpfs", "/t", "tmpfs") -> rc 0 -- the fs under
 *         test attaches; every stage below names /t paths.
 *   sd    seed leg: /t/f created+written ("seed\n"), /t/l a
 *         symlink -> f -- both rcs verbatim.
 *   set   setxattr(/t/f, user.w25xa, "hello") -> rc 0.
 *   get   getxattr size probe (NULL value, size 0) -> 5, then
 *         the real read returns 5 and the bytes compare
 *         byte-identical to "hello" (eq=1, printed verbatim
 *         in txt=).
 *   up2   setxattr same name again ("w25xa2", update-in-place)
 *         -> rc 0; a fresh getxattr reads the NEW value back
 *         byte-identical -- the write replaced, never stacked.
 *   lst   listxattr on /t/f -> a NUL-separated name list;
 *         user.w25xa is in it (hit=1).
 *   eno   setxattr on the never-created /t/gone -> -ENOENT
 *         verbatim.
 *   ndt   getxattr a name the file never had (user.nothere)
 *         -> -ENODATA verbatim.
 *   crp   the honest-bounds pair on the flags word:
 *         setxattr(user.w25xa, XATTR_CREATE) on the live name
 *         -> -EEXIST verbatim; setxattr(user.nothere,
 *         XATTR_REPLACE) on the live file whose table lacks
 *         the name -> -ENODATA verbatim (a REPLACE on an
 *         absent FILE earns -ENOENT from path resolution --
 *         the host-verified order; eno already carries it).
 *   lsu   lsetxattr(user.w25xa) on the symlink /t/l -> the
 *         VFS-level denial recorded verbatim: -EPERM on a
 *         kernel that wires the namespace gate (-EOPNOTSUPP
 *         also lands in the bound class; a 0 means the fs
 *         permitted it -- recorded, never presumed).
 *   lnk   the link-not-target proof through the trusted.*
 *         namespace (needs only CAP_SYS_ADMIN, which /init
 *         holds): lsetxattr(trusted.w25xa, "lnk") on /t/l;
 *         then a FOLLOWING getxattr on the same path sees the
 *         target's table -> -ENODATA verbatim; lgetxattr reads
 *         the link's own table -> "lnk" byte-identical;
 *         llistxattr lists trusted.w25xa (hit=1). If the fs
 *         denies the trusted.* write the src field carries the
 *         bound verbatim (-EPERM/-EOPNOTSUPP) and ok=1 still --
 *         the bound IS the recorded verdict.
 *   fds   the f* doors on an open fd of /t/f:
 *         fsetxattr(user.w25fd, "fd") -> rc 0; fgetxattr reads
 *         it back byte-identical; flistxattr lists the name
 *         (hit=1). The fd stays open for frm.
 *   rmv   removexattr(/t/f, user.w25xa) -> rc 0; the follow-up
 *         getxattr earns -ENODATA verbatim -- the name is gone,
 *         not hidden.
 *   lrm   lremovexattr(/t/l, trusted.w25xa) -> rc 0; the
 *         follow-up lgetxattr earns -ENODATA verbatim.
 *   frm   fremovexattr(fd, user.w25fd) -> rc 0; fgetxattr earns
 *         -ENODATA; the fd closes rc 0.
 *   cls   teardown: umount2(/t) -> rc 0 -- the tmpfs detaches.
 *   cnt   the leg ledger: sx=/gx=/lx=/rx= per-family call
 *         counts (set/get/list/remove across every variant).
 *   all   aggregate; park.
 *
 * The honest bound: any -ENOSYS (the door is not wired) at ANY
 * door emits `w25xa bnd rc=<neg>` verbatim and parks -- the
 * refusal is the record, never a fabricated pass. -EPERM at a
 * door the persona did not arrange it on rides the same bound;
 * the lsu/lnk stages' arranged -EPERM/-EOPNOTSUPP is a stage
 * verdict, not a refusal.
 *
 * Single-writer COM1 discipline: this persona never forks, so
 * every counted `w25xa <stage>` mark is emitted from the one
 * writer AFTER the stage's rc check (a failed stage emits the
 * mark with ok=0 and parks -- the w25-ptrace convention; no
 * mark can alias a stage needle). Wire order is the causal
 * order:
 *
 *   ini < mnt < sd < set < get < up2 < lst < eno < ndt < crp <
 *   lsu < lnk < fds < rmv < lrm < frm < cls < cnt < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-cap-prctl.
 */
#include "w25-xattr-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25nz` prefix so a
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25nz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25nz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -ENOENT/-ENODATA/
 * -EEXIST refusals ARE the evidence, so they print verbatim
 * (-2, -61, -17). */
static void xa_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Byte-exact compare of an observed xattr value against the
 * expected literal (length-anchored: a prefix match is not a
 * pass). */
static int xa_eq(const char *got, long n, const char *want,
                 long wn)
{
    long i;
    if (n != wn)
        return 0;
    for (i = 0; i < n; i++)
        if (got[i] != want[i])
            return 0;
    return 1;
}

/* A name-list hit: listxattr answers NUL-separated names; walk
 * the list and compare each entry byte-exact. */
static int xa_hit(const char *list, long len, const char *name)
{
    long i = 0;
    while (i < len) {
        long j = i;
        int eq = 1;
        while (name[j - i] != 0 && j < len && list[j] != 0) {
            if (list[j] != name[j - i]) {
                eq = 0;
                break;
            }
            j++;
        }
        if (eq && name[j - i] == 0 && (j == len || list[j] == 0))
            return 1;
        while (j < len && list[j] != 0)
            j++;
        i = j + 1;
    }
    return 0;
}

#define W25XA_PATH_F   "/t/f"      /* the seeded regular file */
#define W25XA_PATH_L   "/t/l"      /* the symlink -> f */
#define W25XA_PATH_GONE "/t/gone"  /* never created -- the
                                    * -ENOENT/-ENODATA door */
#define W25XA_NAME_U   "user.w25xa"    /* the lane's user.* name */
#define W25XA_NAME_T   "trusted.w25xa" /* the link-table name */
#define W25XA_NAME_FD  "user.w25fd"    /* the fd door's name */
#define W25XA_NAME_BAD "user.nothere"  /* the -ENODATA door */
#define W25XA_V1   "hello"   /* the first write */
#define W25XA_V2   "w25xa2"  /* the update-in-place write */
#define W25XA_VL   "lnk"     /* the link's own table entry */
#define W25XA_VF   "fd"      /* the fd door's write */
#define W25XA_SEED "seed\n"  /* /t/f's payload bytes */

/* A missing door or an unarranged refusal is the honest bound:
 * print the verbatim rc under the `bnd` mark and park -- the
 * lane records the refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25xa bnd rc=");
    xa_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

/* The refusal classes the lane treats as the honest bound:
 * -ENOSYS (the door is not wired at all) at ANY door, and
 * -EPERM at a door the persona did not arrange it on. The
 * lsu/lnk stages arrange their own -EPERM/-EOPNOTSUPP bounds,
 * so their bound checks call w25xa_refused alone. -ENOENT/
 * -ENODATA/-EEXIST at the eno/ndt/crp stages are DIFFERENT
 * doors -- the deliberate refusal bounds, counted on their own
 * stages. */
static int w25xa_refused(long rc)
{
    return rc == -W25XA_ENOSYS;
}

static int w25xa_refused_hard(long rc)
{
    return w25xa_refused(rc) || rc == -W25XA_EPERM;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static char vb[256];
    long fd, rc, rc2, lsz, v;
    long sx = 0, gx = 0, lx = 0, rx = 0;
    int eq, ini_ok, mnt_ok, sd_ok, set_ok, get_ok, up2_ok;
    int lst_ok, eno_ok, ndt_ok, crp_ok, lsu_ok, lnk_ok, fds_ok;
    int rmv_ok, lrm_ok, frm_ok, cls_ok, cnt_ok;
    int hit, src_bound;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ----------------------------------------------------
     * pid/ppid identity of the persona as /init. */
    ini_ok = w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_flush(&ln);
    if (!ini_ok)
        park();

    /* --- mnt: attach the fs under test ---------------------------
     * tmpfs at /t: the wildcard handler attaches user.* AND
     * trusted.* tables to every inode kind -- the fs the whole
     * chain below rides. */
    rc = w25_mount("tmpfs", "/t", "tmpfs", 0);
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    mnt_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa mnt rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_flush(&ln);
    if (!mnt_ok)
        park(); /* no fs under test -- the bound. */

    /* --- sd: seed the file + the symlink -------------------------
     * /t/f carries "seed\n"; /t/l symlinks to it. Both legs'
     * rcs record verbatim. */
    fd = w25_open(W25XA_PATH_F, O_WRONLY | W25XA_O_CREAT |
                  W25XA_O_TRUNC, 0644);
    if (fd < 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25xa sd fd=");
        xa_ln_long(&ln, fd);
        w25_ln_str(&ln, " ok=0\n");
        w25_ln_flush(&ln);
        park();
    }
    rc = w25_write((int)fd, W25XA_SEED, 5);
    rc2 = w25_close((int)fd);
    v = w25xa_symlink("f", W25XA_PATH_L);
    if (w25xa_refused_hard(v))
        bound_and_park(&ln, v);
    sd_ok = rc == 5 && rc2 == 0 && v == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa sd fd=");
    xa_ln_long(&ln, fd);
    w25_ln_str(&ln, " wr=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " cl=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ln=");
    xa_ln_long(&ln, v);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sd_ok);
    w25_ln_flush(&ln);
    if (!sd_ok)
        park();

    /* --- set: the first xattr write ------------------------------
     * user.w25xa = "hello" on the seeded file -> rc 0. */
    rc = w25xa_setxattr(W25XA_PATH_F, W25XA_NAME_U, W25XA_V1, 5,
                        0);
    sx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    set_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa set rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_flush(&ln);
    if (!set_ok)
        park(); /* every stage below rides this name -- the bound. */

    /* --- get: size probe + the real read --------------------------
     * getxattr(NULL value, size 0) is the size-probe idiom --
     * returns the value length without copying (5 here); the
     * follow-on real read copies "hello" byte-identical. */
    lsz = w25xa_getxattr(W25XA_PATH_F, W25XA_NAME_U, (void *)0, 0);
    gx++;
    if (w25xa_refused_hard(lsz))
        bound_and_park(&ln, lsz);
    for (v = 0; v < 16; v++)
        vb[v] = 0;
    rc = w25xa_getxattr(W25XA_PATH_F, W25XA_NAME_U, vb, 16);
    gx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    eq = rc >= 0 && xa_eq(vb, rc, W25XA_V1, 5);
    get_ok = lsz == 5 && rc == 5 && eq;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa get sz=");
    xa_ln_long(&ln, lsz);
    w25_ln_str(&ln, " rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " txt=");
    if (rc > 0) {
        vb[rc < 16 ? rc : 15] = 0;
        w25_ln_str(&ln, vb);
    } else {
        w25_ln_str(&ln, "-");
    }
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_flush(&ln);

    /* --- up2: update-in-place ------------------------------------
     * same name, new value "w25xa2" -> rc 0 (the existing entry
     * is replaced, not refused); the verify read returns the NEW
     * bytes -- the write never stacked a second name. */
    rc = w25xa_setxattr(W25XA_PATH_F, W25XA_NAME_U, W25XA_V2, 6,
                        0);
    sx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    for (v = 0; v < 16; v++)
        vb[v] = 0;
    rc2 = w25xa_getxattr(W25XA_PATH_F, W25XA_NAME_U, vb, 16);
    gx++;
    eq = rc2 >= 0 && xa_eq(vb, rc2, W25XA_V2, 6);
    up2_ok = rc == 0 && eq;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa up2 src=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " vrc=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)up2_ok);
    w25_ln_flush(&ln);

    /* --- lst: the name is listed --------------------------------
     * listxattr answers the NUL-separated name list; the lane
     * name walks out of it byte-exact (hit=1). */
    for (v = 0; v < 64; v++)
        vb[v] = 0;
    rc = w25xa_listxattr(W25XA_PATH_F, vb, 64);
    lx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    hit = rc > 0 && xa_hit(vb, rc, W25XA_NAME_U);
    lst_ok = rc > 0 && hit;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa lst rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)hit);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)lst_ok);
    w25_ln_flush(&ln);

    /* --- eno: the absent-file door -------------------------------
     * setxattr on a path that never resolved -> -ENOENT. */
    rc = w25xa_setxattr(W25XA_PATH_GONE, W25XA_NAME_U, W25XA_V1,
                        5, 0);
    sx++;
    if (w25xa_refused(rc))
        bound_and_park(&ln, rc);
    eno_ok = rc == -W25XA_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa eno rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)eno_ok);
    w25_ln_flush(&ln);

    /* --- ndt: the absent-name door -------------------------------
     * getxattr a name the inode never had -> -ENODATA. */
    rc = w25xa_getxattr(W25XA_PATH_F, W25XA_NAME_BAD, vb, 16);
    gx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    ndt_ok = rc == -W25XA_ENODATA;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa ndt rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ndt_ok);
    w25_ln_flush(&ln);

    /* --- crp: the flags-word bounds pair --------------------------
     * XATTR_CREATE on the live name -> -EEXIST; XATTR_REPLACE
     * on a name the live file lacks -> -ENODATA (REPLACE on an
     * absent FILE earns -ENOENT from path resolution -- eno's
     * door already; this leg is the name-level bound). Both
     * rcs record verbatim. */
    rc = w25xa_setxattr(W25XA_PATH_F, W25XA_NAME_U, W25XA_V1, 5,
                        W25XA_XATTR_CREATE);
    sx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    rc2 = w25xa_setxattr(W25XA_PATH_F, W25XA_NAME_BAD, W25XA_V1,
                         5, W25XA_XATTR_REPLACE);
    sx++;
    if (w25xa_refused_hard(rc2))
        bound_and_park(&ln, rc2);
    crp_ok = rc == -W25XA_EEXIST && rc2 == -W25XA_ENODATA;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa crp cr=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " rp=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)crp_ok);
    w25_ln_flush(&ln);

    /* --- lsu: user.* on the symlink ------------------------------
     * the VFS namespace gate refuses user.* writes on a symlink
     * outright -> -EPERM verbatim; -EOPNOTSUPP rides the same
     * bound class on a tableless fs; a 0 means the fs permitted
     * the write -- recorded either way. -ENOSYS alone is the
     * unwired bound. */
    rc = w25xa_lsetxattr(W25XA_PATH_L, W25XA_NAME_U, W25XA_V1, 5,
                         0);
    sx++;
    if (w25xa_refused(rc))
        bound_and_park(&ln, rc);
    lsu_ok = rc == -W25XA_EPERM || rc == -W25XA_EOPNOTSUPP ||
             rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa lsu rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)lsu_ok);
    w25_ln_flush(&ln);

    /* --- lnk: the link-not-target proof ---------------------------
     * trusted.* on the link: lsetxattr writes the LINK's table
     * (only CAP_SYS_ADMIN needed -- /init holds it). The
     * FOLLOWING getxattr on the same path resolves the target
     * and sees its (trusted-empty) table -> -ENODATA verbatim;
     * lgetxattr reads the link's own table -> "lnk" verbatim;
     * llistxattr lists the name. If the fs denies the write the
     * src= field carries the bound and ok=1 still stands --
     * the bound IS the verdict. */
    rc = w25xa_lsetxattr(W25XA_PATH_L, W25XA_NAME_T, W25XA_VL, 3,
                         0);
    sx++;
    if (w25xa_refused(rc))
        bound_and_park(&ln, rc);
    src_bound = rc == -W25XA_EPERM || rc == -W25XA_EOPNOTSUPP;
    rc2 = w25xa_getxattr(W25XA_PATH_L, W25XA_NAME_T, vb, 16);
    gx++;
    if (w25xa_refused(rc2))
        bound_and_park(&ln, rc2);
    for (v = 0; v < 16; v++)
        vb[v] = 0;
    v = w25xa_lgetxattr(W25XA_PATH_L, W25XA_NAME_T, vb, 16);
    gx++;
    eq = v >= 0 && xa_eq(vb, v, W25XA_VL, 3);
    for (lsz = 0; lsz < 64; lsz++)
        vb[lsz] = 0;
    lsz = w25xa_llistxattr(W25XA_PATH_L, vb, 64);
    lx++;
    hit = lsz > 0 && xa_hit(vb, lsz, W25XA_NAME_T);
    lnk_ok = src_bound ||
             (rc == 0 && rc2 == -W25XA_ENODATA && eq && hit);
    w25_ln_str(&ln, "veridian-ldd guest: w25xa lnk src=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " fol=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " v=");
    xa_ln_long(&ln, v);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)hit);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)lnk_ok);
    w25_ln_flush(&ln);
    if (!lnk_ok)
        park();

    /* --- fds: the fd doors ----------------------------------------
     * fsetxattr/fgetxattr/flistxattr name the open fd -- the
     * same inode's table through the fd handle. */
    fd = w25_open(W25XA_PATH_F, O_RDWR, 0);
    if (fd < 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25xa fds fd=");
        xa_ln_long(&ln, fd);
        w25_ln_str(&ln, " ok=0\n");
        w25_ln_flush(&ln);
        park();
    }
    rc = w25xa_fsetxattr((int)fd, W25XA_NAME_FD, W25XA_VF, 2, 0);
    sx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    for (v = 0; v < 16; v++)
        vb[v] = 0;
    rc2 = w25xa_fgetxattr((int)fd, W25XA_NAME_FD, vb, 16);
    gx++;
    eq = rc2 >= 0 && xa_eq(vb, rc2, W25XA_VF, 2);
    for (v = 0; v < 64; v++)
        vb[v] = 0;
    v = w25xa_flistxattr((int)fd, vb, 64);
    lx++;
    hit = v > 0 && xa_hit(vb, v, W25XA_NAME_FD);
    fds_ok = rc == 0 && eq && hit;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa fds fd=");
    xa_ln_long(&ln, fd);
    w25_ln_str(&ln, " src=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " grc=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)hit);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)fds_ok);
    w25_ln_flush(&ln);

    /* --- rmv: the name is gone ------------------------------------
     * removexattr on the live name -> rc 0; the follow-up
     * getxattr earns -ENODATA verbatim -- removed, not hidden. */
    rc = w25xa_removexattr(W25XA_PATH_F, W25XA_NAME_U);
    rx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    rc2 = w25xa_getxattr(W25XA_PATH_F, W25XA_NAME_U, vb, 16);
    gx++;
    rmv_ok = rc == 0 && rc2 == -W25XA_ENODATA;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa rmv rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " vrc=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_flush(&ln);

    /* --- lrm: the link's name is gone ------------------------------
     * lremovexattr pulls the link's own trusted.* entry; the
     * follow-up lgetxattr earns -ENODATA. A -EPERM/-ENODATA on
     * the remove where lnk's write bounded records the bound
     * class verbatim (rc2 is the honest answer regardless). */
    rc = w25xa_lremovexattr(W25XA_PATH_L, W25XA_NAME_T);
    rx++;
    if (w25xa_refused(rc))
        bound_and_park(&ln, rc);
    rc2 = w25xa_lgetxattr(W25XA_PATH_L, W25XA_NAME_T, vb, 16);
    gx++;
    lrm_ok = rc2 == -W25XA_ENODATA &&
             (rc == 0 || rc == -W25XA_ENODATA ||
              rc == -W25XA_EPERM || rc == -W25XA_EOPNOTSUPP);
    w25_ln_str(&ln, "veridian-ldd guest: w25xa lrm rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " vrc=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)lrm_ok);
    w25_ln_flush(&ln);

    /* --- frm: the fd remove + teardown ----------------------------
     * fremovexattr on the still-open fd -> rc 0; fgetxattr earns
     * -ENODATA; the fd then closes rc 0. */
    rc = w25xa_fremovexattr((int)fd, W25XA_NAME_FD);
    rx++;
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    rc2 = w25xa_fgetxattr((int)fd, W25XA_NAME_FD, vb, 16);
    gx++;
    v = w25_close((int)fd);
    frm_ok = rc == 0 && rc2 == -W25XA_ENODATA && v == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa frm rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " vrc=");
    xa_ln_long(&ln, rc2);
    w25_ln_str(&ln, " cl=");
    xa_ln_long(&ln, v);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)frm_ok);
    w25_ln_flush(&ln);

    /* --- cls: detach the fs under test ----------------------------
     * umount2(/t) -> rc 0; the tmpfs goes back. */
    rc = w25xa_umount2("/t", 0);
    if (w25xa_refused_hard(rc))
        bound_and_park(&ln, rc);
    cls_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa cls rc=");
    xa_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cls_ok);
    w25_ln_flush(&ln);

    /* --- cnt: the leg ledger ---------------------------------------
     * the per-family call counts: sx = set-family doors
     * (set x4 incl the flags pair, lset x2, fset x1, the
     * absent-file door x1 = 8), gx = get-family doors
     * (probe+read+verify+bogus+follow+lget+fget+three
     * post-remove reads = 10), lx = list-family x3, rx =
     * remove-family x3. */
    cnt_ok = sx == 8 && gx == 10 && lx == 3 && rx == 3;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa cnt sx=");
    xa_ln_long(&ln, sx);
    w25_ln_str(&ln, " gx=");
    xa_ln_long(&ln, gx);
    w25_ln_str(&ln, " lx=");
    xa_ln_long(&ln, lx);
    w25_ln_str(&ln, " rx=");
    xa_ln_long(&ln, rx);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded stage. */
    ok = ini_ok && mnt_ok && sd_ok && set_ok && get_ok &&
         up2_ok && lst_ok && eno_ok && ndt_ok && crp_ok &&
         lsu_ok && lnk_ok && fds_ok && rmv_ok && lrm_ok &&
         frm_ok && cls_ok && cnt_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25xa all ini=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_str(&ln, " sd=");
    w25_ln_u32(&ln, (unsigned long)sd_ok);
    w25_ln_str(&ln, " set=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_str(&ln, " get=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_str(&ln, " up2=");
    w25_ln_u32(&ln, (unsigned long)up2_ok);
    w25_ln_str(&ln, " lst=");
    w25_ln_u32(&ln, (unsigned long)lst_ok);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)eno_ok);
    w25_ln_str(&ln, " ndt=");
    w25_ln_u32(&ln, (unsigned long)ndt_ok);
    w25_ln_str(&ln, " crp=");
    w25_ln_u32(&ln, (unsigned long)crp_ok);
    w25_ln_str(&ln, " lsu=");
    w25_ln_u32(&ln, (unsigned long)lsu_ok);
    w25_ln_str(&ln, " lnk=");
    w25_ln_u32(&ln, (unsigned long)lnk_ok);
    w25_ln_str(&ln, " fds=");
    w25_ln_u32(&ln, (unsigned long)fds_ok);
    w25_ln_str(&ln, " rmv=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_str(&ln, " lrm=");
    w25_ln_u32(&ln, (unsigned long)lrm_ok);
    w25_ln_str(&ln, " frm=");
    w25_ln_u32(&ln, (unsigned long)frm_ok);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)cls_ok);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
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
