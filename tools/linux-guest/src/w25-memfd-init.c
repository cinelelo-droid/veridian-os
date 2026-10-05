/* w25-memfd-init.c -- the w25-memfd-seal persona: a -nostdlib
 * static /init that self-drives the first memfd_create +
 * file-sealing leg end-to-end inside the LDD guest and marks
 * each stage on COM1 under `veridian-ldd guest: w25md|w25me
 * ...` (the primary memfd runs `w25md`; the fresh-inode
 * second memfd runs `w25me`; the vmm_smoke census counts one
 * line per stage). The dispatch text's `w25mf`/`w25mx` wire
 * pair was already claimed by the w25-mount-fs lane (its
 * counted marks and its uncounted hush prefix), so the
 * memfd namespace rides `w25md`/`w25me` -- the lane's
 * documented fresh-wire convention; the two memfd NAMES stay
 * brief-verbatim `w25mf`/`w25mx` (inode names, never wire
 * tokens). The chain:
 *
 *   ini   pid/ppid of the single-writer pid 1.
 *   cre   memfd_create("w25mf", MFD_CLOEXEC|MFD_ALLOW_SEALING)
 *         fd>=0, then fstat for the kernel's own st_ino. A
 *         kernel without the memfd door answers -ENOSYS here
 *         -- the honest bound (`fail cre`, park). Flags MUST
 *         carry ALLOW_SEALING: without it the file is born
 *         F_SEAL_SEAL'd and no seal can ever be added (the
 *         lifecycle's F_GET_SEALS==0 birth then ADD_SEAL would
 *         be unreachable -- kernel contract, mm/memfd.c).
 *   wrt   write() the lane payload, rc==len.
 *   lrd   lseek(0)+read() back -- byte-exact compare.
 *   tr0   the pre-seal truncate bound: ftruncate grow to 8192
 *         rc=0 + ftruncate shrink back to len rc=0 + the
 *         payload still reads byte-exact -- grow/shrink are
 *         legal BEFORE the seals land.
 *   gs0   F_GET_SEALS == 0 -- born seal-free under
 *         ALLOW_SEALING.
 *   sl1   F_ADD_SEALS F_SEAL_WRITE|F_SEAL_SHRINK|F_SEAL_GROW|
 *         F_SEAL_SEAL rc=0 -- the full mask in one call.
 *   wep   write() now answers -EPERM verbatim.
 *   trg   ftruncate grow answers -EPERM verbatim.
 *   trs   ftruncate shrink answers -EPERM verbatim.
 *   sl2   F_ADD_SEALS again answers -EPERM -- F_SEAL_SEAL
 *         closed the door on itself.
 *   gs1   F_GET_SEALS returns the full 0x0f mask.
 *   map   mmap(PROT_READ|MAP_PRIVATE) still succeeds on the
 *         sealed-write file, the mapped bytes compare
 *         byte-exact, munmap rc=0 -- sealing blocks writes,
 *         not reads.
 *   reg   F_ADD_SEALS on a non-shmem regular file answers
 *         -EINVAL -- seals are shmem/hugetlbfs-scoped (the
 *         kernel's seals pointer covers ANY shmem inode,
 *         every tmpfs regular file included, and returns
 *         NULL elsewhere). The file is /proc/sys/kernel/
 *         printk opened O_WRONLY on the procfs mount hush()
 *         made: a '/'-created tmpfs file would itself carry
 *         a seals pointer -- born seals=0, a writable fd on
 *         it ACCEPTS F_ADD_SEALS (rc=0), so the '/'-file
 *         bound is unreachable because sealing succeeds
 *         there. procfs hands back a real S_IFREG inode
 *         with no shmem backing store, so fcntl takes the
 *         -EINVAL door. (Re-aim corr-w25-memfd-seal,
 *         F-W25MD-REV-2.)
 *   efl   memfd_create("w25mf", 0x80000000) answers -EINVAL --
 *         unknown flag bits refuse the create.
 *   cl    close(fd) rc=0.
 *   all   the aggregate verdict line.
 *
 *   then the second memfd under `w25me`: cre (a fresh shmem
 *   inode -- its st_ino differs from the first's) -> wrt a
 *   DISTINCT payload -> lrd byte-exact -> gs0 F_GET_SEALS==0
 *   (the first fd's full seal mask does not leak into a new
 *   memfd -- seals are per-file) -> cl -> all.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25md <stage>`/`w25me <stage>` mark is emitted
 * only after the stage's rc check passed; a failed stage
 * emits `w25md fail <stage>`/`w25me fail <stage>` instead --
 * the fail marks carry the observed rc but structurally
 * cannot alias a stage needle (the `fail` token sits between
 * the prefix and the stage name), so an abort can never post
 * census=1 and no dead guard exclusions exist.
 *
 *   ini < cre < wrt < lrd < tr0 < gs0 < sl1 < wep < trg < trs
 *     < sl2 < gs1 < map < reg < efl < cl < all
 *     < w25me: cre < wrt < lrd < gs0 < cl < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-mount/w25-sysvmsq.
 */
#include "w25-memfd-uart.h"

/* The two payloads: distinct lengths and bytes so the second
 * memfd's read-back cannot be the first fd's content aliased
 * (the fresh-inode proof carries real divergence). */
static const char W25MD_TAG[] = "w25md-memfd-payload-9f3a7c2e";
static const char W25ME_TAG[] = "w25me-fresh-inode-6b1d04a8";

static unsigned long md_len(const char *s)
{
    unsigned long n = 0;
    while (s[n])
        n++;
    return n;
}

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop RX echo on BOTH console doors -- BEFORE the first
 * counted marker. The leg stages every prior lane's shell
 * scripts into the UART byte-wise; with no shell in the
 * initramfs those bytes only round-trip through tty ECHO and
 * would weave into marks mid-line (the w25-dns-resolve run-2
 * lesson). Hush marks emit under the uncounted `w25nz`
 * prefix so a garbled byte can never bend the leg's census. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    int i;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25nz printk-mute rc=");
        w25_ln_u32(ln, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(ln);
        w25_close((int)fd);
    }

    /* ECHO off on /dev/console AND /dev/ttyS0 -- both doors
     * front the same UART RX stream the leg stages scripts
     * into; clearing only one leaves the echo weave open on
     * the other. */
    for (i = 0; i < 2; i++) {
        fd = w25_open(i == 0 ? "/dev/console" : "/dev/ttyS0",
                      O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
        if (fd < 0)
            fd = 0; /* /init's stdio IS the console. */
        if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
            long tr;
            t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
            tr = w25_ioctl((int)fd, W25_TCSETS, &t);
            w25_ln_str(ln, "veridian-ldd guest: w25nz echo-off");
            w25_ln_u32(ln, (unsigned long)i);
            w25_ln_str(ln, " rc=");
            w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
            w25_ln_flush(ln);
        } else {
            w25_mark("veridian-ldd guest: w25nz echo-off n/a\n");
        }
        if (fd != 0)
            w25_close((int)fd);
    }

    w25_ln_str(ln, "veridian-ldd guest: w25nz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EPERM/-EINVAL/
 * -ENOSYS bounds ARE the evidence, so they print verbatim
 * (-1, -22, -38). */
static void md_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Abort a `w25md` stage: the fail mark carries the observed
 * rc but the `fail` token between prefix and stage name makes
 * needle aliasing structurally impossible -- the counted
 * `w25md <stage>` arms can never match this line. */
static void md_fail(struct w25_ln *l, const char *stage, long rc)
{
    w25_ln_str(l, "veridian-ldd guest: w25md fail ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    md_ln_long(l, rc);
    w25_ln_flush(l);
    park();
}

/* The `w25me` twin for the second memfd's legs. */
static void me_fail(struct w25_ln *l, const char *stage, long rc)
{
    w25_ln_str(l, "veridian-ldd guest: w25me fail ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    md_ln_long(l, rc);
    w25_ln_flush(l);
    park();
}

/* Byte-exact compare of the read-back buffer against the
 * stage's own payload string. */
static int md_tag_eq(const char *buf, const char *tag,
                     unsigned long n)
{
    unsigned long i;
    for (i = 0; i < n; i++) {
        if (buf[i] != tag[i])
            return 0;
    }
    return 1;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static char st_buf[160];
    static char rd_buf[96];
    unsigned long ino1 = 0, ino2 = 0;
    unsigned long n1 = md_len(W25MD_TAG);
    unsigned long n2 = md_len(W25ME_TAG);
    long fd, fd2, rfd, rc, rc2, va;
    int seals;
    int cre_ok, wrt_ok, lrd_ok, tr0_ok, gs0_ok, sl1_ok, wep_ok;
    int trg_ok, trs_ok, sl2_ok, gs1_ok, map_ok, reg_ok, efl_ok;
    int cl_ok, ok;
    int e_cre, e_wrt, e_lrd, e_gs0, e_cl, e_ok;
    int grc, src, cmp2, um;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini leg: the single-writer pid 1 --------------------
     * pid==1/ppid==0 by construction (this binary IS /init);
     * the bound runs FIRST like every other counted stage's
     * check: a non-pid-1 persona parks before the counted
     * mark can post, and ok is derived from the gate, never
     * literal (Re-aim corr-w25-memfd-seal, F-W25MD-REV-1). */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        int ini_ok;
        if (pid != 1)
            park(); /* not pid 1 -- the honest bound. */
        ini_ok = pid == 1;
        w25_ln_str(&ln, "veridian-ldd guest: w25md ini pid=");
        w25_ln_u32(&ln, (unsigned long)pid);
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)ppid);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ini_ok);
        w25_ln_flush(&ln);
    }

    /* --- cre leg: memfd_create ------------------------------
     * flags = MFD_CLOEXEC|MFD_ALLOW_SEALING: ALLOW_SEALING is
     * REQUIRED -- without it the file is born F_SEAL_SEAL'd
     * and the seal lifecycle cannot exist. -ENOSYS on a guest
     * without CONFIG_MEMFD_CREATE is the honest bound. */
    fd = w25_memfd_create("w25mf", W25_MFD_FLAGS);
    cre_ok = fd >= 0;
    if (cre_ok) {
        rc = w25_fstat((int)fd, st_buf);
        if (rc == 0)
            ino1 = w25_stat_ino(st_buf);
        w25_ln_str(&ln, "veridian-ldd guest: w25md cre fd=");
        w25_ln_u32(&ln, (unsigned long)fd);
        w25_ln_str(&ln, " fl=");
        w25_ln_u32(&ln, W25_MFD_FLAGS);
        w25_ln_str(&ln, " ino=");
        w25_ln_u32(&ln, ino1);
        w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "cre", fd); /* -ENOSYS bound named. */
    }

    /* --- wrt leg: real bytes onto the anonymous file ---------
     * the payload write must land full-length BEFORE any seal
     * exists. */
    rc = w25_write((int)fd, W25MD_TAG, n1);
    wrt_ok = rc == (long)n1;
    if (wrt_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md wrt rc=");
        w25_ln_u32(&ln, (unsigned long)rc);
        w25_ln_str(&ln, " n=");
        w25_ln_u32(&ln, n1);
        w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "wrt", rc);
    }

    /* --- lrd leg: lseek+read byte-exact ----------------------
     * a fresh offset+read proves the bytes persist on the
     * object, not in a buffer the persona kept. */
    rc = w25_lseek((int)fd, 0, W25_SEEK_SET);
    if (rc == 0)
        rc = w25_read((int)fd, rd_buf, n1);
    lrd_ok = rc == (long)n1 && md_tag_eq(rd_buf, W25MD_TAG, n1);
    if (lrd_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md lrd rc=");
        w25_ln_u32(&ln, (unsigned long)rc);
        w25_ln_str(&ln, " cmp=1 ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "lrd", rc);
    }

    /* --- tr0 leg: the pre-seal truncate bound ----------------
     * grow to 8192 then shrink back to the payload length --
     * both rc=0 while no seals exist (the post-seal twins
     * below must answer -EPERM verbatim). The payload bytes
     * survive the round-trip intact. */
    grc = (int)w25_ftruncate((int)fd, 8192);
    src = grc == 0 ? (int)w25_ftruncate((int)fd, (long)n1) : -1;
    cmp2 = 0;
    if (src == 0) {
        rc = w25_lseek((int)fd, 0, W25_SEEK_SET);
        if (rc == 0)
            rc = w25_read((int)fd, rd_buf, n1);
        cmp2 = rc == (long)n1 && md_tag_eq(rd_buf, W25MD_TAG, n1);
    }
    tr0_ok = grc == 0 && src == 0 && cmp2 == 1;
    if (tr0_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md tr0 grc=0"
                        " src=0 cmp=1 ok=1");
        w25_ln_flush(&ln);
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25md fail tr0"
                        " grc=");
        md_ln_long(&ln, grc);
        w25_ln_str(&ln, " src=");
        md_ln_long(&ln, src);
        w25_ln_str(&ln, " cmp=");
        w25_ln_u32(&ln, (unsigned long)cmp2);
        w25_ln_flush(&ln);
        park();
    }

    /* --- gs0 leg: born seal-free -----------------------------
     * F_GET_SEALS reads 0 under MFD_ALLOW_SEALING. */
    seals = (int)w25_fcntl((int)fd, W25_F_GET_SEALS, 0);
    gs0_ok = seals == 0;
    if (gs0_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md gs0 rc=0"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "gs0", seals);
    }

    /* --- sl1 leg: the full seal mask in one call -------------
     * WRITE|SHRINK|GROW|SEAL = 0x0f. */
    rc = w25_fcntl((int)fd, W25_F_ADD_SEALS, W25_F_SEAL_ALL);
    sl1_ok = rc == 0;
    if (sl1_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md sl1 rc=0"
                        " mask=15 ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "sl1", rc);
    }

    /* --- wep leg: write() now answers -EPERM -----------------
     * F_SEAL_WRITE makes every write fail with EPERM -- the
     * seal contract enforced by the guest kernel. */
    rc = w25_write((int)fd, "x", 1);
    wep_ok = rc == -W25_EPERM;
    if (wep_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md wep rc=-1"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "wep", rc);
    }

    /* --- trg leg: ftruncate grow answers -EPERM --------------
     * F_SEAL_GROW refuses the size increase. */
    rc = w25_ftruncate((int)fd, 8192);
    trg_ok = rc == -W25_EPERM;
    if (trg_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md trg rc=-1"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "trg", rc);
    }

    /* --- trs leg: ftruncate shrink answers -EPERM ------------
     * F_SEAL_SHRINK refuses the size reduction. */
    rc = w25_ftruncate((int)fd, 8);
    trs_ok = rc == -W25_EPERM;
    if (trs_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md trs rc=-1"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "trs", rc);
    }

    /* --- sl2 leg: F_SEAL_SEAL closed the door on itself ------
     * a second F_ADD_SEALS answers -EPERM. */
    rc = w25_fcntl((int)fd, W25_F_ADD_SEALS, W25_F_SEAL_WRITE);
    sl2_ok = rc == -W25_EPERM;
    if (sl2_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md sl2 rc=-1"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "sl2", rc);
    }

    /* --- gs1 leg: the full mask reads back -------------------
     * F_GET_SEALS returns WRITE|SHRINK|GROW|SEAL = 0x0f. */
    seals = (int)w25_fcntl((int)fd, W25_F_GET_SEALS, 0);
    gs1_ok = seals == W25_F_SEAL_ALL;
    if (gs1_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md gs1 rc=15"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "gs1", seals);
    }

    /* --- map leg: sealed-write memfd still maps read-only ---
     * F_SEAL_WRITE blocks writes, not reads: mmap(PROT_READ,
     * MAP_PRIVATE) succeeds, the mapped bytes compare
     * byte-exact, and munmap closes the mapping cleanly. */
    va = w25_mmap(0, n1, W25_PROT_READ, W25_MAP_PRIVATE,
                  (int)fd, 0);
    map_ok = 0;
    um = -1;
    if (va > 0) {
        const char *mp = (const char *)va;
        int eq = md_tag_eq(mp, W25MD_TAG, n1);
        um = (int)w25_munmap((unsigned long)va, n1);
        map_ok = eq == 1 && um == 0;
        if (map_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25md map"
                            " va=");
            w25_ln_hex8(&ln, (unsigned long)va & 0xfffffffful);
            w25_ln_str(&ln, " cmp=1 um=0 ok=1");
            w25_ln_flush(&ln);
        }
    }
    if (!map_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md fail map"
                        " rc=");
        md_ln_long(&ln, va);
        w25_ln_str(&ln, " um=");
        md_ln_long(&ln, um);
        w25_ln_flush(&ln);
        park();
    }

    /* --- reg leg: seals are shmem/hugetlbfs-scoped -----------
     * F_ADD_SEALS on a non-shmem regular file answers -EINVAL.
     * The file is /proc/sys/kernel/printk opened O_WRONLY on
     * the procfs mount hush() made: a '/'-created tmpfs file
     * would itself carry a seals pointer -- born seals=0, a
     * writable fd on it ACCEPTS F_ADD_SEALS (rc=0), so the
     * '/'-file bound is unreachable because sealing succeeds
     * there. procfs hands back a real S_IFREG inode with no
     * shmem backing store, so fcntl takes the -EINVAL door.
     * (Re-aim corr-w25-memfd-seal, F-W25MD-REV-2.) */
    rfd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    rc = rfd >= 0
         ? w25_fcntl((int)rfd, W25_F_ADD_SEALS, W25_F_SEAL_WRITE)
         : rfd;
    reg_ok = rc == -W25_EINVAL;
    if (reg_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md reg rc=-22"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25md fail reg"
                        " rc=");
        md_ln_long(&ln, rc);
        w25_ln_str(&ln, " fd=");
        md_ln_long(&ln, rfd);
        w25_ln_flush(&ln);
        park();
    }
    if (rfd >= 0)
        w25_close((int)rfd);

    /* --- efl leg: unknown flag bits refuse the create --------
     * bit 31 is not a defined MFD_* flag -> -EINVAL. */
    rc = w25_memfd_create("w25mf", 0x80000000ul);
    efl_ok = rc == -W25_EINVAL;
    if (efl_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md efl rc=-22"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "efl", rc);
    }

    /* --- cl leg: close the sealed fd --------------------------
     * close() is always legal; the first memfd's lifecycle
     * ends here. */
    rc = w25_close((int)fd);
    cl_ok = rc == 0;
    if (cl_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25md cl rc=0"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        md_fail(&ln, "cl", rc);
    }

    ok = cre_ok && wrt_ok && lrd_ok && tr0_ok && gs0_ok
         && sl1_ok && wep_ok && trg_ok && trs_ok && sl2_ok
         && gs1_ok && map_ok && reg_ok && efl_ok && cl_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25md all cre=");
    w25_ln_u32(&ln, (unsigned long)cre_ok);
    w25_ln_str(&ln, " wrt=");
    w25_ln_u32(&ln, (unsigned long)wrt_ok);
    w25_ln_str(&ln, " lrd=");
    w25_ln_u32(&ln, (unsigned long)lrd_ok);
    w25_ln_str(&ln, " tr0=");
    w25_ln_u32(&ln, (unsigned long)tr0_ok);
    w25_ln_str(&ln, " gs0=");
    w25_ln_u32(&ln, (unsigned long)gs0_ok);
    w25_ln_str(&ln, " sl1=");
    w25_ln_u32(&ln, (unsigned long)sl1_ok);
    w25_ln_str(&ln, " wep=");
    w25_ln_u32(&ln, (unsigned long)wep_ok);
    w25_ln_str(&ln, " trg=");
    w25_ln_u32(&ln, (unsigned long)trg_ok);
    w25_ln_str(&ln, " trs=");
    w25_ln_u32(&ln, (unsigned long)trs_ok);
    w25_ln_str(&ln, " sl2=");
    w25_ln_u32(&ln, (unsigned long)sl2_ok);
    w25_ln_str(&ln, " gs1=");
    w25_ln_u32(&ln, (unsigned long)gs1_ok);
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)map_ok);
    w25_ln_str(&ln, " reg=");
    w25_ln_u32(&ln, (unsigned long)reg_ok);
    w25_ln_str(&ln, " efl=");
    w25_ln_u32(&ln, (unsigned long)efl_ok);
    w25_ln_str(&ln, " cl=");
    w25_ln_u32(&ln, (unsigned long)cl_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    /* === w25me: the second memfd -- a fresh inode =============
     * distinct payload + independent seal state prove the new
     * fd backs a NEW shmem object, not the sealed one: its
     * st_ino differs, its bytes are its own, and F_GET_SEALS
     * reads 0 (the first fd's 0x0f mask does not leak). */
    fd2 = w25_memfd_create("w25mx", W25_MFD_FLAGS);
    e_cre = fd2 >= 0;
    if (e_cre) {
        rc = w25_fstat((int)fd2, st_buf);
        if (rc == 0)
            ino2 = w25_stat_ino(st_buf);
        w25_ln_str(&ln, "veridian-ldd guest: w25me cre fd=");
        w25_ln_u32(&ln, (unsigned long)fd2);
        w25_ln_str(&ln, " ino=");
        w25_ln_u32(&ln, ino2);
        w25_ln_str(&ln, " dif=");
        w25_ln_u32(&ln, (unsigned long)(ino2 != ino1));
        w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
    } else {
        me_fail(&ln, "cre", fd2);
    }

    rc = w25_write((int)fd2, W25ME_TAG, n2);
    e_wrt = rc == (long)n2;
    if (e_wrt) {
        w25_ln_str(&ln, "veridian-ldd guest: w25me wrt rc=");
        w25_ln_u32(&ln, (unsigned long)rc);
        w25_ln_str(&ln, " n=");
        w25_ln_u32(&ln, n2);
        w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
    } else {
        me_fail(&ln, "wrt", rc);
    }

    rc = w25_lseek((int)fd2, 0, W25_SEEK_SET);
    if (rc == 0)
        rc = w25_read((int)fd2, rd_buf, n2);
    e_lrd = rc == (long)n2 && md_tag_eq(rd_buf, W25ME_TAG, n2);
    if (e_lrd) {
        w25_ln_str(&ln, "veridian-ldd guest: w25me lrd rc=");
        w25_ln_u32(&ln, (unsigned long)rc);
        w25_ln_str(&ln, " cmp=1 ok=1");
        w25_ln_flush(&ln);
    } else {
        me_fail(&ln, "lrd", rc);
    }

    seals = (int)w25_fcntl((int)fd2, W25_F_GET_SEALS, 0);
    e_gs0 = seals == 0;
    if (e_gs0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25me gs0 rc=0"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        me_fail(&ln, "gs0", seals);
    }

    rc2 = w25_close((int)fd2);
    e_cl = rc2 == 0;
    if (e_cl) {
        w25_ln_str(&ln, "veridian-ldd guest: w25me cl rc=0"
                        " ok=1");
        w25_ln_flush(&ln);
    } else {
        me_fail(&ln, "cl", rc2);
    }

    e_ok = e_cre && e_wrt && e_lrd && e_gs0 && e_cl;
    w25_ln_str(&ln, "veridian-ldd guest: w25me all cre=");
    w25_ln_u32(&ln, (unsigned long)e_cre);
    w25_ln_str(&ln, " wrt=");
    w25_ln_u32(&ln, (unsigned long)e_wrt);
    w25_ln_str(&ln, " lrd=");
    w25_ln_u32(&ln, (unsigned long)e_lrd);
    w25_ln_str(&ln, " gs0=");
    w25_ln_u32(&ln, (unsigned long)e_gs0);
    w25_ln_str(&ln, " cl=");
    w25_ln_u32(&ln, (unsigned long)e_cl);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)e_ok);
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
