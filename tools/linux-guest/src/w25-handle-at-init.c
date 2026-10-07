/* w25-handle-at-init.c -- the w25-handle-at lane's guest
 * /init persona: the first dedicated name_to_handle_at(2) /
 * open_by_handle_at(2) end-to-end in the veridian corpus
 * (nrs 303/304 never called anywhere else -- verified by
 * corpus grep, which finds only unrelated uClibc build-log
 * compile lines).
 *
 * Single-process -nostdlib static /init emitting whole-line
 * COM1 stage marks `w25ha <stage> <fields> ok=N` under the
 * emit-then-fail discipline (every mark prints AFTER its own
 * verdicts land; a mismatch emits `w25ha fail <stage>` and
 * parks). The `w25xz` hush prefix is a separate uncounted
 * namespace. A forked child rides the epm stage but NEVER
 * touches COM1 -- the wire stays single-writer.
 *
 * The fixture deliberately mounts its own tmpfs on /w25ha.d
 * and builds there, so the handle verdicts name tmpfs'
 * generic_fh encoding (ino + generation, 12 bytes) whatever
 * flavor rootfs happens to be; /w25ha.x takes a second tmpfs
 * for the cross-mount bound and /w25ha.r a ramfs for the
 * -EOPNOTSUPP leg. Stage map:
 *
 *   ini   persona identity: the static /init IS pid 1.
 *   fix   the fixture: tmpfs mount + payload file + dir +
 *         symlink + second mount dir + ramfs dir + the
 *         long-lived fds (mount fd, path fd, dirfd).
 *   bsc   basic n2h on the payload file: rc/ht/hb/mnt and
 *         the first 8 f_handle bytes as hex.
 *   rep   deterministic repeat: a second mint equals bsc's.
 *   dfd   dirfd scoping: "../pp" under the dd dirfd and an
 *         absolute path over the same dirfd -- both bsc's.
 *   emp   AT_EMPTY_PATH: dirfd door on the open path fd --
 *         the empty string names the fd itself; bsc's handle.
 *   sln   symlink nofollow: the link's own handle (neq).
 *   slf   AT_SYMLINK_FOLLOW: the target's handle (eq).
 *   fid   AT_HANDLE_FID: the flag is accepted; on tmpfs'
 *         generic_fh the minted bytes are bsc's (recorded
 *         verbatim -- the flag picks a server fileid flavor,
 *         not a different syscall).
 *   drh   directory handle: n2h on dd mints one, and obh
 *         re-opens the dir by it (same-inode identity).
 *   dev   devtmpfs mints handles too: /dev/null's n2h.
 *   mnt   mount_id verdicts: a file inside the second tmpfs
 *         carries a different mnt_id than bsc's.
 *   obh   open_by_handle_at: re-open bsc's handle via the
 *         mount fd -> same inode, payload reads back.
 *   opf   the O_PATH flavor: obh O_PATH -> fstat sees the
 *         same inode.
 *   omf   the mount_fd contract: any open fd on the same
 *         superblock works (the path fd itself re-opens the
 *         handle), but an O_PATH fd is refused -EBADF.
 *   xsb   the cross-superblock bound: bsc's tmpfs-A handle
 *         via tmpfs-B's mount fd -> -ESTALE.
 *   epm   the CAP_DAC_READ_SEARCH gate: a forked child that
 *         setuid(65534)s loses the cap -- its obh answers
 *         -EPERM while its n2h("/") still succeeds (n2h needs
 *         no capability); both errnos ride a 2-byte pipe.
 *   esz   handle-buffer sizing: hb=4 and hb=0 both answer
 *         -EOVERFLOW and the kernel writes the needed size
 *         back into handle_bytes (need= verbatim); hb=129
 *         answers -EINVAL (MAX_HANDLE_SZ is 128).
 *   efl   a garbage flag bit -> -EINVAL.
 *   efa   bad pointers: n2h handle*, n2h mnt*, obh handle*
 *         all -> -EFAULT.
 *   eno   missing path -> -ENOENT; dirfd+empty path without
 *         AT_EMPTY_PATH -> -ENOENT.
 *   ebd   relative path + bad dirfd -> -EBADF; relative path
 *         under a regular-file dirfd -> -ENOTDIR.
 *   eop   filesystems without exportfs: procfs, sysfs, and
 *         a real ramfs mount all answer -EOPNOTSUPP.
 *   est   stale/garbage handles: all-0x55 bytes and a
 *         truncated copy of bsc's handle answer -ESTALE,
 *         while a wrong handle_type on VALID bytes still
 *         opens -- tmpfs' shmem_fh_to_dentry never reads
 *         fh_type, so the type is opaque to the decode
 *         (recorded verbatim).
 *   ein   obh size/refusals: hb=0 -> -EINVAL, hb=129 ->
 *         -EINVAL, mount_fd=-1 -> -EBADF.
 *   cls   teardown: close the long-lived fds, unlink inside
 *         the mounts before umounting (an open fd pins a
 *         mount busy), umount both tmpfs, rmdir the roots --
 *         u= counts rc==0 ops.
 *   cnt   the leg ledger: ha= name_to_handle_at calls, ob=
 *         open_by_handle_at calls, io= fd/namespace ops
 *         (open/close/read/write/fstat/mkdir/rmdir/unlink/
 *         symlink/pipe), mt= mount+umount2.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc the
 * syscall returned plus state the persona read back itself
 * (handle-byte equality via memcmp, same-inode identity via
 * fstat st_ino, payload readback via read+memcmp). No
 * kernel-internal state is asserted. Any failure to mint a
 * stage's own verdict emits `w25ha fail <stage>` verbatim
 * and parks -- `fail` sits between the prefix and the stage
 * name so no census needle can alias it (zero exclusion
 * guards by construction). Wire order is the causal order:
 *
 *   ini < fix < bsc < rep < dfd < emp < sln < slf < fid
 *   < drh < dev < mnt < obh < opf < omf < xsb < epm < esz
 *   < efl < efa < eno < ebd < eop < est < ein < cls < cnt
 *   < all
 *
 * Every rc verdict was host-probed on 6.8.0-1061-aws under
 * sudo unshare --fork --mount --pid --mount-proc BEFORE the
 * guest run and re-verified against the guest kernel's
 * fs/fhandle.c shape (do_handle_open's CAP_DAC_READ_SEARCH
 * gate on the caller's userns -- a root /init in a fresh
 * mount ns HAS the cap, so obh succeeds there and the -EPERM
 * bound rides a setuid child; exportfs-less filesystems --
 * proc/sys/ramfs -- answer -EOPNOTSUPP while tmpfs/devtmpfs
 * mint generic_fh handles).
 *
 * Single-writer COM1 discipline: every mark emits from the
 * main flow after its own rc check; the epm child writes
 * only its errno bytes on the pipe. -nostdlib static binary
 * -- the radix-12 payload budget rules glibc statics out,
 * same as the rest of the w25 family.
 */
#include "w25-handle-at-uart.h"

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
    w25_ln_str(ln, "veridian-ldd guest: w25ha fail ");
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

/* A fresh file_handle: capacity 128, cleared payload. */
static void fh_reset(struct w25ha_fh *fh)
{
    unsigned long i;
    fh->handle_bytes = W25HA_MAX_HANDLE_SZ;
    fh->handle_type = 0;
    for (i = 0; i < W25HA_MAX_HANDLE_SZ; i++)
        fh->f_handle[i] = 0;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25ha_fh fh_a, fh_b, fh_c;
    static struct w25ha_kstat st_a, st_b;
    static char pay[24];
    static char rb[32];
    static const char pdir[] = "/w25ha.d";
    static const char pfil[] = "/w25ha.d/pp";
    static const char pdd[] = "/w25ha.d/dd";
    static const char pln[] = "/w25ha.d/ln";
    static const char pmnt[] = "/w25ha.x";
    static const char pxf[] = "/w25ha.x/xf";
    static const char pram[] = "/w25ha.r";
    static const char prf[] = "/w25ha.r/rf";
    static const char devnull[] = "/dev/null";
    static const char procf[] = "/proc/self/status";
    static const char sysf[] = "/sys/kernel";
    int mfd = -1, mfd2 = -1, fd_pp = -1, dfd = -1;
    int pipes[2];
    long r, r2, r3;
    int m1, m2;
    int i, u_ok;
    unsigned char eb[2];
    int st;
    long kid, w;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_fix, v_bsc, v_rep, v_dfd, v_emp, v_sln;
    int v_slf, v_fid, v_drh, v_dev, v_mnt, v_obh, v_opf;
    int v_omf, v_xsb, v_epm, v_esz, v_efl, v_efa, v_eno;
    int v_ebd, v_eop, v_est, v_ein, v_cls, v_cnt;
    unsigned long n_ha = 0, n_ob = 0, n_io = 0, n_mt = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    for (i = 0; i < 24; i++)
        pay[i] = "w25ha-handle-payload24b!"[i];

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* fix -- the fixture: the work dir gets its own tmpfs
     * mount so the handle verdicts name tmpfs' generic_fh
     * encoding whatever rootfs is; the payload file, the
     * inner dir, and the symlink live inside it; /w25ha.x
     * and /w25ha.r stay bare dirs for the later mounts;
     * mfd/fd_pp/dfd are the long-lived fds (mount door,
     * path fd, dirfd) the rest of the leg rides. */
    r = w25ha_mkdir(pdir, 0700);
    n_io++;
    if (r < 0)
        fail(&ln, "fix");
    r2 = w25ha_mount_fs("tmpfs", pdir, "size=4m");
    n_mt++;
    if (r2 < 0)
        fail(&ln, "fix");
    fd_pp = (int)w25_open(pfil, O_RDWR | W25HA_O_CREAT, 0600);
    n_io++;
    if (fd_pp < 0)
        fail(&ln, "fix");
    r3 = w25_write(fd_pp, pay, 24);
    n_io++;
    if (r3 != 24)
        fail(&ln, "fix");
    r2 = w25ha_mkdir(pdd, 0700);
    n_io++;
    if (r2 < 0)
        fail(&ln, "fix");
    r2 = w25ha_symlink("pp", pln);
    n_io++;
    if (r2 < 0)
        fail(&ln, "fix");
    r2 = w25ha_mkdir(pmnt, 0700);
    n_io++;
    if (r2 < 0)
        fail(&ln, "fix");
    r2 = w25ha_mkdir(pram, 0700);
    n_io++;
    if (r2 < 0)
        fail(&ln, "fix");
    mfd = (int)w25_open(pdir, O_RDONLY | W25HA_O_DIRECTORY, 0);
    n_io++;
    if (mfd < 0)
        fail(&ln, "fix");
    dfd = (int)w25_open(pdd, O_RDONLY | W25HA_O_DIRECTORY, 0);
    n_io++;
    if (dfd < 0)
        fail(&ln, "fix");
    v_fix = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ha fix rc=0 mrc=0 w=24");
    w25_ln_str(&ln, " ln=0 d2=0 d3=0 ok=");
    w25_ln_u32(&ln, (unsigned long)v_fix);
    w25_ln_flush(&ln);

    /* bsc -- the basic mint: path -> file_handle + mount_id. */
    fh_reset(&fh_a);
    r = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_a, &m1, 0);
    n_ha++;
    v_bsc = (r == 0 && fh_a.handle_bytes > 0 &&
             fh_a.handle_bytes <= W25HA_MAX_HANDLE_SZ && m1 != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha bsc rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ht=");
    w25ha_i64(&ln, fh_a.handle_type);
    w25_ln_str(&ln, " hb=");
    w25_ln_u32(&ln, fh_a.handle_bytes);
    w25_ln_str(&ln, " mnt=");
    w25ha_i64(&ln, (long)m1);
    w25_ln_str(&ln, " hx=");
    w25_ln_hex8(&ln, w25ha_h8(&fh_a));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_bsc);
    w25_ln_flush(&ln);
    if (!v_bsc)
        fail(&ln, "bsc");

    /* rep -- a second mint of the same path must answer
     * byte-identical handle bytes (tmpfs' generic_fh is
     * ino+generation, stable for a live inode). */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b, &m2, 0);
    n_ha++;
    v_rep = (r == 0 && fh_b.handle_bytes == fh_a.handle_bytes &&
             w25ha_eq(fh_a.f_handle, fh_b.f_handle,
                      fh_a.handle_bytes) &&
             m2 == m1);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha rep rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)v_rep);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rep);
    w25_ln_flush(&ln);
    if (!v_rep)
        fail(&ln, "rep");

    /* dfd -- dirfd scoping: "../pp" under the dd dirfd names
     * the payload file, and an absolute path over the same
     * dirfd overrides it -- both mint bsc's handle. */
    fh_reset(&fh_b);
    r = w25ha_n2h(dfd, "../pp", &fh_b, &m2, 0);
    n_ha++;
    fh_reset(&fh_c);
    r2 = w25ha_n2h(dfd, pfil, &fh_c, &m2, 0);
    n_ha++;
    v_dfd = (r == 0 && r2 == 0 &&
             w25ha_eq(fh_a.f_handle, fh_b.f_handle,
                      fh_a.handle_bytes) &&
             w25ha_eq(fh_a.f_handle, fh_c.f_handle,
                      fh_a.handle_bytes));
    w25_ln_str(&ln, "veridian-ldd guest: w25ha dfd rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)v_dfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dfd);
    w25_ln_flush(&ln);
    if (!v_dfd)
        fail(&ln, "dfd");

    /* emp -- AT_EMPTY_PATH: the empty string names dirfd's
     * own file, so the path fd mints bsc's handle. */
    fh_reset(&fh_b);
    r = w25ha_n2h(fd_pp, "", &fh_b, &m2,
                  W25HA_AT_EMPTY_PATH);
    n_ha++;
    v_emp = (r == 0 &&
             w25ha_eq(fh_a.f_handle, fh_b.f_handle,
                      fh_a.handle_bytes));
    w25_ln_str(&ln, "veridian-ldd guest: w25ha emp rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)v_emp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_emp);
    w25_ln_flush(&ln);
    if (!v_emp)
        fail(&ln, "emp");

    /* sln -- nofollow: the symlink mints the LINK's own
     * handle, which differs from its target's. */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, pln, &fh_b, &m2, 0);
    n_ha++;
    v_sln = (r == 0 && fh_b.handle_bytes == fh_a.handle_bytes &&
             !w25ha_eq(fh_a.f_handle, fh_b.f_handle,
                       fh_a.handle_bytes));
    w25_ln_str(&ln, "veridian-ldd guest: w25ha sln rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " neq=");
    w25_ln_u32(&ln, (unsigned long)v_sln);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sln);
    w25_ln_flush(&ln);
    if (!v_sln)
        fail(&ln, "sln");

    /* slf -- AT_SYMLINK_FOLLOW: the link resolves to its
     * target and mints bsc's handle. */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, pln, &fh_b, &m2,
                  W25HA_AT_SYMLINK_FOLLOW);
    n_ha++;
    v_slf = (r == 0 &&
             w25ha_eq(fh_a.f_handle, fh_b.f_handle,
                      fh_a.handle_bytes));
    w25_ln_str(&ln, "veridian-ldd guest: w25ha slf rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)v_slf);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_slf);
    w25_ln_flush(&ln);
    if (!v_slf)
        fail(&ln, "slf");

    /* fid -- AT_HANDLE_FID: the flag is accepted; on tmpfs'
     * generic_fh the minted bytes equal bsc's (recorded
     * verbatim -- the verdict is rc, not a guessed type). */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b, &m2,
                  W25HA_AT_HANDLE_FID);
    n_ha++;
    v_fid = (r == 0 &&
             w25ha_eq(fh_a.f_handle, fh_b.f_handle,
                      fh_a.handle_bytes));
    w25_ln_str(&ln, "veridian-ldd guest: w25ha fid rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ht=");
    w25ha_i64(&ln, fh_b.handle_type);
    w25_ln_str(&ln, " hb=");
    w25_ln_u32(&ln, fh_b.handle_bytes);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)v_fid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_fid);
    w25_ln_flush(&ln);
    if (!v_fid)
        fail(&ln, "fid");

    /* drh -- a directory mints a handle too, and obh
     * re-opens the dir by it (same-inode via fstat). */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, pdd, &fh_b, &m2, 0);
    n_ha++;
    r2 = w25ha_obh(mfd, &fh_b, O_RDONLY | W25HA_O_DIRECTORY);
    n_ob++;
    r3 = -1;
    if (r2 >= 0) {
        if (w25ha_fstat((int)r2, &st_a) == 0 &&
            w25ha_fstat(dfd, &st_b) == 0)
            r3 = (st_a.d[1] == st_b.d[1]) ? 1 : 0;
        n_io += 2;
        w25_close((int)r2);
        n_io++;
    }
    v_drh = (r == 0 && r2 >= 0 && r3 == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha drh rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ht=");
    w25ha_i64(&ln, fh_b.handle_type);
    w25_ln_str(&ln, " hb=");
    w25_ln_u32(&ln, fh_b.handle_bytes);
    w25_ln_str(&ln, " orc=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " ieq=");
    w25ha_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_drh);
    w25_ln_flush(&ln);
    if (!v_drh)
        fail(&ln, "drh");

    /* dev -- devtmpfs carries exportfs too: /dev/null mints
     * a handle. */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, devnull, &fh_b, &m2, 0);
    n_ha++;
    v_dev = (r == 0 && fh_b.handle_bytes > 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha dev rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ht=");
    w25ha_i64(&ln, fh_b.handle_type);
    w25_ln_str(&ln, " hb=");
    w25_ln_u32(&ln, fh_b.handle_bytes);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dev);
    w25_ln_flush(&ln);
    if (!v_dev)
        fail(&ln, "dev");

    /* mnt -- mount_id is a per-mount-instance id: a file on
     * the second tmpfs answers a different mnt_id than bsc's
     * (the mount + file mint happen here; mfd2 is the bound's
     * own mount fd). */
    r = w25ha_mount_fs("tmpfs", pmnt, "size=4m");
    n_mt++;
    if (r < 0)
        fail(&ln, "mnt");
    r2 = (int)w25_open(pxf, O_RDWR | W25HA_O_CREAT, 0600);
    n_io++;
    if (r2 < 0)
        fail(&ln, "mnt");
    w25_close((int)r2);
    n_io++;
    fh_reset(&fh_b);
    r2 = w25ha_n2h(W25HA_AT_FDCWD, pxf, &fh_b, &m2, 0);
    n_ha++;
    mfd2 = (int)w25_open(pmnt, O_RDONLY | W25HA_O_DIRECTORY, 0);
    n_io++;
    v_mnt = (r2 == 0 && mfd2 >= 0 && m2 != m1);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha mnt mrc=0 rc=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " m1=");
    w25ha_i64(&ln, (long)m1);
    w25_ln_str(&ln, " m2=");
    w25ha_i64(&ln, (long)m2);
    w25_ln_str(&ln, " neq=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_flush(&ln);
    if (!v_mnt)
        fail(&ln, "mnt");

    /* obh -- the re-open: bsc's handle via the mount fd
     * answers a real fd naming the same inode, and the
     * payload reads back verbatim. */
    r = w25ha_obh(mfd, &fh_a, O_RDONLY);
    n_ob++;
    r2 = -1;
    r3 = -1;
    if (r >= 0) {
        if (w25ha_fstat((int)r, &st_a) == 0 &&
            w25ha_fstat(fd_pp, &st_b) == 0)
            r2 = (st_a.d[1] == st_b.d[1]) ? 1 : 0;
        n_io += 2;
        r3 = w25_read((int)r, rb, 24);
        n_io++;
        w25_close((int)r);
        n_io++;
    }
    v_obh = (r >= 0 && r2 == 1 && r3 == 24 &&
             w25ha_eq((unsigned char *)pay, (unsigned char *)rb,
                      24));
    w25_ln_str(&ln, "veridian-ldd guest: w25ha obh rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ieq=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)(r3 == 24 &&
               w25ha_eq((unsigned char *)pay,
                        (unsigned char *)rb, 24)));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_obh);
    w25_ln_flush(&ln);
    if (!v_obh)
        fail(&ln, "obh");

    /* opf -- the O_PATH flavor: obh with O_PATH answers an
     * fd whose fstat names the same inode. */
    r = w25ha_obh(mfd, &fh_a, W25HA_O_PATH);
    n_ob++;
    r2 = -1;
    if (r >= 0) {
        if (w25ha_fstat((int)r, &st_a) == 0 &&
            w25ha_fstat(fd_pp, &st_b) == 0)
            r2 = (st_a.d[1] == st_b.d[1]) ? 1 : 0;
        n_io += 2;
        w25_close((int)r);
        n_io++;
    }
    v_opf = (r >= 0 && r2 == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha opf rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ieq=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_opf);
    w25_ln_flush(&ln);
    if (!v_opf)
        fail(&ln, "opf");

    /* omf -- the mount_fd contract: do_handle_open resolves
     * the fd to a *mount* then a superblock, so any open fd
     * on the same sb works (the path fd itself re-opens the
     * handle); an O_PATH fd carries no readable file and is
     * refused -EBADF. */
    r = w25ha_obh(fd_pp, &fh_a, O_RDONLY);
    n_ob++;
    r2 = -1;
    if (r >= 0) {
        if (w25ha_fstat((int)r, &st_a) == 0 &&
            w25ha_fstat(fd_pp, &st_b) == 0)
            r2 = (st_a.d[1] == st_b.d[1]) ? 1 : 0;
        n_io += 2;
        w25_close((int)r);
        n_io++;
    }
    r3 = (int)w25_open(pdir, W25HA_O_PATH | W25HA_O_DIRECTORY, 0);
    n_io++;
    if (r3 < 0)
        fail(&ln, "omf");
    {
        long ro = w25ha_obh((int)r3, &fh_a, O_RDONLY);
        n_ob++;
        w25_close((int)r3);
        n_io++;
        r3 = ro;
    }
    v_omf = (r >= 0 && r2 == 1 && r3 == -W25HA_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha omf rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ieq=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_omf);
    w25_ln_flush(&ln);
    if (!v_omf)
        fail(&ln, "omf");

    /* xsb -- the cross-superblock bound: bsc's tmpfs-A
     * handle via tmpfs-B's mount fd answers -ESTALE (the
     * decode happens on the fd's own superblock, which can
     * never find the foreign inode). */
    r = w25ha_obh(mfd2, &fh_a, O_RDONLY);
    n_ob++;
    v_xsb = (r == -W25HA_ESTALE);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha xsb rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_xsb);
    w25_ln_flush(&ln);
    if (!v_xsb)
        fail(&ln, "xsb");

    /* epm -- the CAP_DAC_READ_SEARCH gate: a forked child
     * setuid(65534)s (dropping every capability), then its
     * obh answers -EPERM while its n2h("/") still succeeds --
     * the cap gates the re-open, not the mint. Both errnos
     * ride a 2-byte pipe back; the child NEVER touches COM1. */
    if (w25_pipe(pipes) < 0)
        fail(&ln, "epm");
    n_io++;
    kid = w25_fork();
    if (kid < 0)
        fail(&ln, "epm");
    if (kid == 0) {
        long rr;
        unsigned char b0 = 0xfe, b1 = 0xfe;
        w25_close(pipes[0]);
        rr = w25ha_setuid(65534);
        if (rr < 0) {
            /* structural: the drop itself failed -- 0xfe can
             * never be an errno byte (errnos stay < 134). */
        } else {
            static struct w25ha_fh kfh;
            int km = 0;
            rr = w25ha_obh(mfd, &fh_a, O_RDONLY);
            b0 = rr < 0 ? (unsigned char)(-rr) : 0;
            kfh.handle_bytes = W25HA_MAX_HANDLE_SZ;
            rr = w25ha_n2h(W25HA_AT_FDCWD, "/", &kfh, &km, 0);
            b1 = rr < 0 ? (unsigned char)(-rr) : 0;
        }
        {
            unsigned char out[2];
            out[0] = b0;
            out[1] = b1;
            (void)w25_write(pipes[1], (const char *)out, 2);
        }
        w25_exit_group(0);
    }
    w25_close(pipes[1]);
    n_io++;
    eb[0] = 0;
    eb[1] = 0;
    r3 = w25_read(pipes[0], (char *)eb, 2);
    n_io++;
    st = 0;
    w = w25_wait4(kid, &st, 0);
    w25_close(pipes[0]);
    n_io++;
    /* byte pair = -errno verbatim from the child's two doors;
     * a short read or the 0xfe structural marker lands here
     * as a mismatch, not a fabricated verdict. */
    r = (r3 == 2) ? -(long)eb[0] : -255;
    r2 = (r3 == 2) ? -(long)eb[1] : -255;
    v_epm = (r3 == 2 && eb[0] == W25HA_EPERM && eb[1] == 0 &&
             w == kid && (st & 0x7f) == 0 &&
             ((st >> 8) & 0xff) == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha epm rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " n2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st & 0x7f) == 0) ?
               (unsigned long)((st >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_epm);
    w25_ln_flush(&ln);
    if (!v_epm)
        fail(&ln, "epm");

    /* esz -- the size band: handle_bytes=4 and =0 both
     * answer -EOVERFLOW (the kernel wants room for the full
     * encoding and writes the needed size back -- need= is
     * the verbatim answer); 129 is over MAX_HANDLE_SZ and
     * answers -EINVAL. */
    fh_reset(&fh_b);
    fh_b.handle_bytes = 4;
    r = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b, &m2, 0);
    n_ha++;
    r2 = (long)fh_b.handle_bytes; /* the kernel's needed size */
    fh_reset(&fh_b);
    fh_b.handle_bytes = 0;
    {
        long ro = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b,
                            &m2, 0);
        n_ha++;
        r3 = ro;
    }
    fh_reset(&fh_b);
    fh_b.handle_bytes = 129;
    {
        long ro = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b,
                            &m2, 0);
        n_ha++;
        v_esz = (r == -W25HA_EOVERFLOW &&
                 r3 == -W25HA_EOVERFLOW &&
                 ro == -W25HA_EINVAL && r2 > 0);
        w25_ln_str(&ln, "veridian-ldd guest: w25ha esz rc=");
        w25ha_i64(&ln, r);
        w25_ln_str(&ln, " rc2=");
        w25ha_i64(&ln, r3);
        w25_ln_str(&ln, " rc3=");
        w25ha_i64(&ln, ro);
        w25_ln_str(&ln, " need=");
        w25ha_i64(&ln, r2);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_esz);
        w25_ln_flush(&ln);
    }
    if (!v_esz)
        fail(&ln, "esz");

    /* efl -- a garbage flag bit (0x8000 is not a known
     * AT_* handle flag) answers -EINVAL. */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b, &m2,
                  0x8000);
    n_ha++;
    v_efl = (r == -W25HA_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha efl rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efl);
    w25_ln_flush(&ln);
    if (!v_efl)
        fail(&ln, "efl");

    /* efa -- bad pointers: the n2h handle*, the n2h mnt*,
     * and the obh handle* all answer -EFAULT. */
    r = w25ha_n2h(W25HA_AT_FDCWD, pfil,
                  (struct w25ha_fh *)0x1, &m2, 0);
    n_ha++;
    r2 = w25ha_n2h(W25HA_AT_FDCWD, pfil, &fh_b,
                   (int *)0x1, 0);
    n_ha++;
    r3 = w25ha_obh(mfd, (struct w25ha_fh *)0x1, O_RDONLY);
    n_ob++;
    v_efa = (r == -W25HA_EFAULT && r2 == -W25HA_EFAULT &&
             r3 == -W25HA_EFAULT);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha efa rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " rc3=");
    w25ha_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_flush(&ln);
    if (!v_efa)
        fail(&ln, "efa");

    /* eno -- a missing path answers -ENOENT; a dirfd +
     * empty path WITHOUT AT_EMPTY_PATH also answers -ENOENT
     * (the empty string names nothing without the flag). */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, "/w25ha.d/nope", &fh_b,
                  &m2, 0);
    n_ha++;
    fh_reset(&fh_b);
    r2 = w25ha_n2h(dfd, "", &fh_b, &m2, 0);
    n_ha++;
    v_eno = (r == -W25HA_ENOENT && r2 == -W25HA_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha eno rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_flush(&ln);
    if (!v_eno)
        fail(&ln, "eno");

    /* ebd -- a relative path under a bad dirfd (-1 is not
     * AT_FDCWD) answers -EBADF; a relative path under a
     * regular-file dirfd answers -ENOTDIR. */
    fh_reset(&fh_b);
    r = w25ha_n2h(-1, "w25ha.d/pp", &fh_b, &m2, 0);
    n_ha++;
    fh_reset(&fh_b);
    r2 = w25ha_n2h(fd_pp, "x", &fh_b, &m2, 0);
    n_ha++;
    v_ebd = (r == -W25HA_EBADF && r2 == -W25HA_ENOTDIR);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha ebd rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ebd);
    w25_ln_flush(&ln);
    if (!v_ebd)
        fail(&ln, "ebd");

    /* eop -- filesystems without exportfs refuse at n2h:
     * procfs and sysfs answer -EOPNOTSUPP, and so does a
     * real ramfs mount (mounted here, unmounted before the
     * next stage). */
    fh_reset(&fh_b);
    r = w25ha_n2h(W25HA_AT_FDCWD, procf, &fh_b, &m2, 0);
    n_ha++;
    fh_reset(&fh_b);
    r2 = w25ha_n2h(W25HA_AT_FDCWD, sysf, &fh_b, &m2, 0);
    n_ha++;
    {
        long mrc = w25ha_mount_fs("ramfs", pram, 0);
        long ro = -1;
        long uf = -1;
        n_mt++;
        if (mrc == 0) {
            int rf = (int)w25_open(prf, O_RDWR | W25HA_O_CREAT,
                                   0600);
            n_io++;
            if (rf >= 0) {
                w25_close(rf);
                n_io++;
            }
            fh_reset(&fh_b);
            ro = w25ha_n2h(W25HA_AT_FDCWD, prf, &fh_b,
                           &m2, 0);
            n_ha++;
            (void)w25ha_unlink(prf);
            n_io++;
            uf = w25ha_umount2(pram, 0);
            n_mt++;
        }
        v_eop = (r == -W25HA_EOPNOTSUPP &&
                 r2 == -W25HA_EOPNOTSUPP &&
                 ro == -W25HA_EOPNOTSUPP && uf == 0);
        w25_ln_str(&ln,
                   "veridian-ldd guest: w25ha eop rc=");
        w25ha_i64(&ln, r);
        w25_ln_str(&ln, " rc2=");
        w25ha_i64(&ln, r2);
        w25_ln_str(&ln, " rc3=");
        w25ha_i64(&ln, ro);
        w25_ln_str(&ln, " mrc=");
        w25ha_i64(&ln, mrc);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)v_eop);
        w25_ln_flush(&ln);
    }
    if (!v_eop)
        fail(&ln, "eop");

    /* est -- stale/garbage handles on the mount fd: an
     * all-0x55 payload and a truncated copy of bsc's handle
     * both answer -ESTALE, but a wrong handle_type on valid
     * bytes still opens -- tmpfs' shmem_fh_to_dentry never
     * reads fh_type, so the type field is opaque to the
     * decode (FILEID_INVALID is the encode-side sentinel;
     * the fd is closed after counting; rc3 records it
     * verbatim). */
    fh_reset(&fh_b);
    for (i = 0; i < 12; i++)
        fh_b.f_handle[i] = 0x55;
    fh_b.handle_bytes = 12;
    fh_b.handle_type = 1;
    r = w25ha_obh(mfd, &fh_b, O_RDONLY);
    n_ob++;
    fh_b = fh_a;
    fh_b.handle_bytes = 4;
    r2 = w25ha_obh(mfd, &fh_b, O_RDONLY);
    n_ob++;
    fh_b = fh_a;
    fh_b.handle_type = 99;
    r3 = w25ha_obh(mfd, &fh_b, O_RDONLY);
    n_ob++;
    if (r3 >= 0) {
        w25_close((int)r3);
        n_io++;
    }
    v_est = (r == -W25HA_ESTALE && r2 == -W25HA_ESTALE &&
             r3 >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha est rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " rc3=");
    w25ha_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_est);
    w25_ln_flush(&ln);
    if (!v_est)
        fail(&ln, "est");

    /* ein -- the obh size/refusal band: handle_bytes=0 and
     * =129 are malformed input (-EINVAL), and a -1 mount fd
     * answers -EBADF. */
    fh_b = fh_a;
    fh_b.handle_bytes = 0;
    r = w25ha_obh(mfd, &fh_b, O_RDONLY);
    n_ob++;
    fh_b = fh_a;
    fh_b.handle_bytes = 129;
    r2 = w25ha_obh(mfd, &fh_b, O_RDONLY);
    n_ob++;
    r3 = w25ha_obh(-1, &fh_a, O_RDONLY);
    n_ob++;
    v_ein = (r == -W25HA_EINVAL && r2 == -W25HA_EINVAL &&
             r3 == -W25HA_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha ein rc=");
    w25ha_i64(&ln, r);
    w25_ln_str(&ln, " rc2=");
    w25ha_i64(&ln, r2);
    w25_ln_str(&ln, " rc3=");
    w25ha_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
    w25_ln_flush(&ln);
    if (!v_ein)
        fail(&ln, "ein");

    /* cls -- teardown: close the long-lived fds, unlink the
     * files inside the mounts before umounting (an open fd
     * pins a mount busy), umount both tmpfs, rmdir the
     * roots. u= counts rc==0 ops. */
    u_ok = 0;
    if (w25_close(mfd) == 0)
        u_ok++;
    n_io++;
    if (w25_close(mfd2) == 0)
        u_ok++;
    n_io++;
    if (w25_close(fd_pp) == 0)
        u_ok++;
    n_io++;
    if (w25_close(dfd) == 0)
        u_ok++;
    n_io++;
    if (w25ha_unlink(pln) == 0)
        u_ok++;
    n_io++;
    if (w25ha_unlink(pfil) == 0)
        u_ok++;
    n_io++;
    if (w25ha_rmdir(pdd) == 0)
        u_ok++;
    n_io++;
    if (w25ha_unlink(pxf) == 0)
        u_ok++;
    n_io++;
    if (w25ha_umount2(pmnt, 0) == 0)
        u_ok++;
    n_mt++;
    if (w25ha_umount2(pdir, 0) == 0)
        u_ok++;
    n_mt++;
    if (w25ha_rmdir(pmnt) == 0)
        u_ok++;
    n_io++;
    if (w25ha_rmdir(pram) == 0)
        u_ok++;
    n_io++;
    if (w25ha_rmdir(pdir) == 0)
        u_ok++;
    n_io++;
    v_cls = (u_ok == 13);
    w25_ln_str(&ln, "veridian-ldd guest: w25ha cls u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: every name_to_handle_at call
     * (including the refused doors), every open_by_handle_at
     * call, every fd/namespace op, every mount/umount2. */
    v_cnt = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ha cnt ha=");
    w25_ln_u32(&ln, n_ha);
    w25_ln_str(&ln, " ob=");
    w25_ln_u32(&ln, n_ob);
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
    w25_ln_str(&ln, "veridian-ldd guest: w25ha all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " fix=");
    w25_ln_u32(&ln, (unsigned long)v_fix);
    w25_ln_str(&ln, " bsc=");
    w25_ln_u32(&ln, (unsigned long)v_bsc);
    w25_ln_str(&ln, " rep=");
    w25_ln_u32(&ln, (unsigned long)v_rep);
    w25_ln_str(&ln, " dfd=");
    w25_ln_u32(&ln, (unsigned long)v_dfd);
    w25_ln_str(&ln, " emp=");
    w25_ln_u32(&ln, (unsigned long)v_emp);
    w25_ln_str(&ln, " sln=");
    w25_ln_u32(&ln, (unsigned long)v_sln);
    w25_ln_str(&ln, " slf=");
    w25_ln_u32(&ln, (unsigned long)v_slf);
    w25_ln_str(&ln, " fid=");
    w25_ln_u32(&ln, (unsigned long)v_fid);
    w25_ln_str(&ln, " drh=");
    w25_ln_u32(&ln, (unsigned long)v_drh);
    w25_ln_str(&ln, " dev=");
    w25_ln_u32(&ln, (unsigned long)v_dev);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)v_mnt);
    w25_ln_str(&ln, " obh=");
    w25_ln_u32(&ln, (unsigned long)v_obh);
    w25_ln_str(&ln, " opf=");
    w25_ln_u32(&ln, (unsigned long)v_opf);
    w25_ln_str(&ln, " omf=");
    w25_ln_u32(&ln, (unsigned long)v_omf);
    w25_ln_str(&ln, " xsb=");
    w25_ln_u32(&ln, (unsigned long)v_xsb);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)v_epm);
    w25_ln_str(&ln, " esz=");
    w25_ln_u32(&ln, (unsigned long)v_esz);
    w25_ln_str(&ln, " efl=");
    w25_ln_u32(&ln, (unsigned long)v_efl);
    w25_ln_str(&ln, " efa=");
    w25_ln_u32(&ln, (unsigned long)v_efa);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)v_eno);
    w25_ln_str(&ln, " ebd=");
    w25_ln_u32(&ln, (unsigned long)v_ebd);
    w25_ln_str(&ln, " eop=");
    w25_ln_u32(&ln, (unsigned long)v_eop);
    w25_ln_str(&ln, " est=");
    w25_ln_u32(&ln, (unsigned long)v_est);
    w25_ln_str(&ln, " ein=");
    w25_ln_u32(&ln, (unsigned long)v_ein);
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
