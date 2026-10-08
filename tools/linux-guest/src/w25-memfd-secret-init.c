/*
 * w25-memfd-secret-init.c -- the w25-memfd-secret lane guest
 * persona. A single-process -nostdlib static /init (plus a
 * forked command child serving the two-process stages) that
 * measures the memfd_secret(2) door -- x86_64 nr 447, the
 * FIRST dedicated memfd_secret surface as the measured
 * object in the guest (never called anywhere in the corpus:
 * zero hits in tools/linux-guest/src + vmm_smoke/src +
 * kernel/tests/r01a-host/src).
 *
 * Rides the lane-local w25-memfd-secret-uart.h door over the
 * frozen shared w25-proc-uart.h and emits single-line marks
 * over COM1, read back on the host side by vmm_smoke's
 * census arms. Every counted `w25ms <stage>` mark emits ONLY
 * after its own rc check; aborts go out as `w25ms fail
 * <stage>` (the fail token sits between prefix and stage so
 * a stage-name arm can never alias it); the `w25xz` hush
 * preamble is uncounted; COM1 is written only here (the
 * children report over pipes, never the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-memfd-secret/host-probe.log; 6.8.0-1061-aws,
 * `sudo -n unshare --fork --pid --mount-proc`,
 * probe verbatim there). The guest's Alpine
 * 6.6.14-0-virt kallsyms carries __x64_sys_memfd_secret +
 * secretmem_fault/mmap/setattr/release + vma_is_secretmem --
 * the door is LIVE on both families' kernels, so the live
 * column is the expected wire. `dck` still measures the
 * door first and arms the `w25ms_eno` -ENOSYS fork flag, so
 * the wire stays the honest measured truth on either family
 * (under eno the fd never exists: fd-ops answer -EBADF and
 * the secret VMA is absent, so the child's inherited-read
 * fault is SIGSEGV where the live family raises SIGBUS --
 * the marks record what IS true, never fabricate).
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   dck  memfd_secret(0) -- creates the secretmem fd    fd>=0/-38
 *   cex  memfd_secret(MFD_SECRET_EXCLUSIVE=0x800000): the
 *        exclusive bit was removed v6.6          -22/-38
 *   exc  memfd_secret(0x1): MFD_CLOEXEC was never a valid
 *        memfd_secret flag                       -22/-38
 *   bfl  bad-flags battery: 0x2|0x10000|0x200000 and -1LU
 *        (all-ones)                              -22 x2/-38
 *   fst  fstat: S_IFREG|0600 born mode, size 0, nlink 1,
 *        fresh inode captured                     ok/-9
 *   gsl  F_GET_SEALS on a secretmem fd             -22/-9
 *   asl  F_ADD_SEALS(F_SEAL_WRITE) refused         -22/-9
 *   ior  io-doors refusals: lseek -29, pread -29,
 *        pwrite -29, fsync -22, fallocate -95
 *        (EOPNOTSUPP -- secretmem_fops has no
 *        .fallocate; glibc posix_fallocate hides
 *        this inside a pwrite fallback)
 *   tr0  ftruncate set-once: first call lands
 *        i_size=0x1234                              rc=0/-9
 *   trs  second ftruncate (shrink 0x800) refused   -22/-9
 *   trg  second ftruncate (grow 0x3000) refused    -22/-9
 *   szn  fstat size reads back the landed 0x1234   sz/-9
 *   mmz  a second (size-0) fd maps fine -- mmap
 *        allowed at i_size 0                        va/-9
 *   zsb  fork child faults a page >= i_size on the
 *        size-0 map: SIGBUS live / SIGSEGV when the
 *        VMA is absent (eno)                 sig=7/11
 *   mms  MAP_SHARED mmap on the real fd lands a VA    va/-9
 *   zro  mapped page reads 0 at birth                b/-1
 *   wr1  write 0x99 + 0x7e through the map; read-back
 *   mm2  a second MAP_SHARED VMA on the same fd reads
 *        the first's byte -- same folio        b=0x99/-9
 *   mnc  mincore reports the page resident        rc=0 v=1
 *   mpt  mprotect RW->RO->RW round-trips            0 x2
 *   mpx  mprotect PROT_EXEC refused                -13
 *        (EACCES -- the 0600 secretmem inode has no
 *        x bits, so path_noexec refuses the exec
 *        upgrade; mmap's own PROT_EXEC refusal is
 *        the sibling -EPERM verdict)
 *   mad  madvise(MADV_DONTNEED) refused             -22
 *   mpp  /proc/self/maps line shows `/secretmem
 *        (deleted)`                               hit>=1/0
 *   frk  pipe pair + fork: the command child reports
 *        'R' and parks on the command pipe          ch=1
 *   fvb  child reads the INHERITED secret VMA's byte
 *        -- fork shares the secret folio       0x99/dead
 *   cmf  child's own MAP_SHARED mmap of the
 *        inherited fd lands the same folio: it
 *        sees 0x99, writes 0x42, parent sees 0x42
 *   ded  child exits + wait4 reaps                  st=0
 *   mun  munmap the parent's VMA                    rc=0
 *   cls  close the fd                               rc=0/-9
 *   cl2  fstat the closed fd                        -9/-9
 *   dbl  second memfd_secret(0) lands a FRESH inode
 *   cnt  ledger ms=<memfd_secret calls> mm=<mmap>
 *        ft=<ftruncate> ch=<child reports>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-memfd-secret-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the command
 * child's short pipe reports; static arenas keep the stage
 * buffers (stat slots, maps scratch, mincore vec) off the
 * parent stack. */
static struct w25_ln w25ms_ln;
static int w25ms_eno;               /* -ENOSYS family flag    */
static long w25ms_fd = -1;          /* primary secretmem fd   */
static long w25ms_fd2 = -1;         /* size-0 fd for zsb      */
static unsigned long w25ms_ino;     /* primary fd's st_ino    */
static long w25ms_p = -1;           /* parent's secret VMA    */
static long w25ms_q2 = -1;          /* size-0 fd's map        */
static long w25ms_dead;             /* rendezvous child gone  */
static long w25ms_wst;              /* last wait4 status      */
static char w25ms_st[144];          /* raw stat slot          */
static unsigned char w25ms_mvec[8]; /* mincore vec            */
static char w25ms_maps[16384];      /* /proc/self/maps scratch*/
static int w25ms_pc[2];             /* parent->child cmd pipe */
static int w25ms_cp[2];             /* child->parent rpt pipe */
static unsigned long w25ms_n_ms;    /* memfd_secret door calls*/
static unsigned long w25ms_n_mm;    /* mmap door calls        */
static unsigned long w25ms_n_ft;    /* ftruncate door calls   */
static unsigned long w25ms_n_ch;    /* child pipe reports     */

#define W25MS_SIZE 0x1234L

static void w25ms_park(void)
{
    for (;;)
        w25_pause();
}

static void w25ms_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ms fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25ms_park();
}

/* Every counted mark lands only after its own verdict.
 * w25ms_head opens the line; the caller appends the stage's
 * fields; w25ms_tail closes with ok= and parks on a miss. */
static void w25ms_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ms ");
    w25_ln_str(l, stage);
}

static void w25ms_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25ms_park();
}

/* memfd_secret / mmap / ftruncate with the tallies counted.
 * (The child's own calls ride its post-fork copy -- the
 * parent's ledger sees parent calls only.) */
static long w25ms_msec(unsigned long flags)
{
    w25ms_n_ms++;
    return w25ms_memfd_secret(flags);
}

static long w25ms_mm(unsigned long len, int prot, int flags,
                     int fd, unsigned long off)
{
    w25ms_n_mm++;
    return w25ms_mmap(0, len, prot, flags, fd, off);
}

static long w25ms_ft(int fd, long len)
{
    w25ms_n_ft++;
    return w25ms_ftruncate(fd, len);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to
 * the sibling lanes' hush; the marks emit under the
 * uncounted `w25xz` prefix so a garbled byte can never bend
 * the leg's per-stage census. The initramfs cpio carries
 * the /dev, /proc and /sys mount-point dirs. */
static void w25ms_hush(struct w25_ln *ln)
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

/* The command child's loop (fork -- full COW copy, no
 * shared stack concerns): park on the command pipe; 'V'
 * reports the inherited secret VMA's first byte (kills the
 * child outright when the VMA is absent -- the honest
 * SIGSEGV the eno wire records); 'M' mmaps the inherited
 * fd MAP_SHARED, reports the byte it saw then plants 0x42
 * and munmaps; 'X' exits. The child NEVER touches COM1. */
static void w25ms_child(void)
{
    char c;
    for (;;) {
        if (w25_read(w25ms_pc[0], &c, 1) != 1)
            w25_exit_group(2);
        if (c == 'V') {
            volatile unsigned char b =
                *((volatile unsigned char *)w25ms_p);
            w25_write(w25ms_cp[1], (const char *)&b, 1);
        } else if (c == 'M') {
            long q = w25ms_mmap(0, W25MS_SIZE,
                                W25MS_PROT_READ | W25MS_PROT_WRITE,
                                W25MS_MAP_SHARED, (int)w25ms_fd, 0);
            if (q < 0) {
                char f = 'f';
                w25_write(w25ms_cp[1], &f, 1);
            } else {
                char b = *((char *)q);
                *((char *)q) = 0x42;
                w25_write(w25ms_cp[1], &b, 1);
                w25ms_munmap((unsigned long)q, W25MS_SIZE);
            }
        } else if (c == 'X') {
            w25_exit_group(0);
        }
    }
}

/* _start's C receiver: no argv branch -- this persona has
 * no exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25ms_ln;
    long rc, r2, r3, r4, r5;
    long self;
    long cp = -1;
    long q;
    char b;
    int hit, n, i;

    w25ms_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    w25ms_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25ms_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25ms_i64(l, w25_getppid());
    w25ms_tail(l, self == 1);

    /* dck -- the door smoke: memfd_secret(0) creates the
     * secretmem fd, or the whole surface is -ENOSYS. */
    rc = w25ms_msec(0);
    w25ms_fd = rc;
    w25ms_eno = (rc == -(long)W25MS_ENOSYS);
    w25ms_head(l, "dck");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " eno=");
    w25_ln_u32(l, w25ms_eno);
    w25ms_tail(l, w25ms_eno ? 1 : (rc >= 0));

    /* cex -- MFD_SECRET_EXCLUSIVE (0x800000): removed v6.6,
     * so even the exclusive bit is -EINVAL now. */
    rc = w25ms_msec(W25MS_MFD_SECRET_EXCLUSIVE);
    w25ms_head(l, "cex");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_ENOSYS
                                   : -(long)W25MS_EINVAL));

    /* exc -- MFD_CLOEXEC (0x1) was never a memfd_secret
     * flag. */
    rc = w25ms_msec(0x1);
    w25ms_head(l, "exc");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_ENOSYS
                                   : -(long)W25MS_EINVAL));

    /* bfl -- two more impossible flag words. */
    rc = w25ms_msec(0x2UL | 0x10000UL | 0x200000UL);
    r2 = w25ms_msec(~0UL);
    w25ms_head(l, "bfl");
    w25_ln_str(l, " r1=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " r2=");
    w25ms_i64(l, r2);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_ENOSYS
                                   : -(long)W25MS_EINVAL)
                && r2 == rc);

    /* fst -- a real fd: fstat mode/size/nlink, capture the
     * inode. */
    rc = w25ms_fstat((int)w25ms_fd, w25ms_st);
    w25ms_ino = rc == 0 ? w25ms_stat_ino(w25ms_st) : 0;
    w25ms_head(l, "fst");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " mode=");
    w25_ln_hex8(l, rc == 0 ? w25ms_stat_mode(w25ms_st) : 0);
    w25_ln_str(l, " sz=");
    w25ms_i64(l, rc == 0 ? w25ms_stat_size(w25ms_st) : -1);
    w25_ln_str(l, " nl=");
    w25_ln_u32(l, rc == 0 ? w25ms_stat_nlink(w25ms_st) : 0);
    w25_ln_str(l, " ino=");
    w25_ln_u32(l, w25ms_ino);
    w25ms_tail(l, w25ms_eno ? (rc == -(long)W25MS_EBADF)
               : (rc == 0
                  && w25ms_stat_mode(w25ms_st) == 0100600UL
                  && w25ms_stat_size(w25ms_st) == 0
                  && w25ms_stat_nlink(w25ms_st) == 1
                  && w25ms_ino != 0));

    /* gsl/asl -- the seal grammar is refused: secretmem
     * inodes carry no seals pointer. */
    rc = w25ms_fcntl((int)w25ms_fd, W25MS_F_GET_SEALS, 0);
    w25ms_head(l, "gsl");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF
                                   : -(long)W25MS_EINVAL));

    rc = w25ms_fcntl((int)w25ms_fd, W25MS_F_ADD_SEALS,
                     W25MS_F_SEAL_WRITE);
    w25ms_head(l, "asl");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF
                                   : -(long)W25MS_EINVAL));

    /* ior -- the io doors: lseek/pread/pwrite/fallocate all
     * answer -ESPIPE (no file position on a secretmem fd),
     * fsync answers -EINVAL. */
    rc = w25ms_lseek((int)w25ms_fd, 0, W25MS_SEEK_SET);
    r2 = w25ms_pread((int)w25ms_fd, &b, 1, 0);
    r3 = w25ms_pwrite((int)w25ms_fd, "x", 1, 0);
    r4 = w25ms_fsync((int)w25ms_fd);
    r5 = w25ms_fallocate((int)w25ms_fd, 0, 0, 4096);
    w25ms_head(l, "ior");
    w25_ln_str(l, " sk=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " rd=");
    w25ms_i64(l, r2);
    w25_ln_str(l, " wr=");
    w25ms_i64(l, r3);
    w25_ln_str(l, " sy=");
    w25ms_i64(l, r4);
    w25_ln_str(l, " fa=");
    w25ms_i64(l, r5);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF
                                   : -(long)W25MS_ESPIPE)
                && r2 == rc && r3 == rc
                && r4 == (w25ms_eno ? -(long)W25MS_EBADF
                                    : -(long)W25MS_EINVAL)
                && r5 == (w25ms_eno ? -(long)W25MS_EBADF
                                    : -95));

    /* tr0/trs/trg -- ftruncate is SET-ONCE: the first call
     * lands i_size, every later call refuses regardless of
     * direction. */
    rc = w25ms_ft((int)w25ms_fd, W25MS_SIZE);
    w25ms_head(l, "tr0");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF : 0));

    rc = w25ms_ft((int)w25ms_fd, 0x800);
    w25ms_head(l, "trs");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF
                                   : -(long)W25MS_EINVAL));

    rc = w25ms_ft((int)w25ms_fd, 0x3000);
    w25ms_head(l, "trg");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF
                                   : -(long)W25MS_EINVAL));

    /* szn -- the landed i_size reads back through fstat. */
    rc = w25ms_fstat((int)w25ms_fd, w25ms_st);
    w25ms_head(l, "szn");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " sz=");
    w25ms_i64(l, rc == 0 ? w25ms_stat_size(w25ms_st) : -1);
    w25ms_tail(l, w25ms_eno ? (rc == -(long)W25MS_EBADF)
               : (rc == 0
                  && w25ms_stat_size(w25ms_st) == W25MS_SIZE));

    /* mmz -- a fresh size-0 fd still MAP_SHARED-maps; the
     * VMA exists before any page can be faulted. */
    w25ms_fd2 = w25ms_msec(0);
    q = w25ms_mm(4096, W25MS_PROT_READ | W25MS_PROT_WRITE,
                 W25MS_MAP_SHARED, (int)w25ms_fd2, 0);
    w25ms_q2 = q;
    w25ms_head(l, "mmz");
    w25_ln_str(l, " fd2=");
    w25ms_i64(l, w25ms_fd2);
    w25_ln_str(l, " va=");
    w25ms_i64(l, q);
    w25ms_tail(l, w25ms_eno ? (q == -(long)W25MS_EBADF)
                            : (w25ms_fd2 >= 0 && q > 0));

    /* zsb -- a forked child faults offset 0 on the size-0
     * map: SIGBUS live (page >= i_size), SIGSEGV under eno
     * (no VMA at all). */
    rc = w25_fork();
    if (rc == 0) {
        volatile unsigned char z =
            *((volatile unsigned char *)w25ms_q2);
        w25_exit_group((int)z);
    }
    w25_wait4(rc, (int *)&w25ms_wst, 0);
    w25ms_head(l, "zsb");
    w25_ln_str(l, " wst=");
    w25_ln_u32(l, (unsigned long)w25ms_wst);
    w25_ln_str(l, " sig=");
    w25_ln_u32(l, (unsigned long)(w25ms_wst & 0x7f));
    w25ms_tail(l, (w25ms_wst & 0x7f) ==
                  (w25ms_eno ? 11UL : 7UL));

    /* mms -- MAP_SHARED mmap on the real fd (MAP_PRIVATE is
     * refused -EINVAL on this surface). */
    w25ms_p = w25ms_mm(W25MS_SIZE,
                       W25MS_PROT_READ | W25MS_PROT_WRITE,
                       W25MS_MAP_SHARED, (int)w25ms_fd, 0);
    w25ms_head(l, "mms");
    w25_ln_str(l, " va=");
    w25ms_i64(l, w25ms_p);
    w25ms_tail(l, w25ms_eno ? (w25ms_p == -(long)W25MS_EBADF)
                            : (w25ms_p > 0));

    /* zro -- the mapped page reads 0 at birth. */
    b = w25ms_p > 0 ? *((char *)w25ms_p) : (char)-1;
    w25ms_head(l, "zro");
    w25_ln_str(l, " b=");
    w25ms_i64(l, (unsigned char)b);
    w25ms_tail(l, w25ms_eno ? (b == (char)-1) : (b == 0));

    /* wr1 -- store two bytes through the map, read back. */
    if (w25ms_p > 0) {
        *((char *)w25ms_p) = (char)0x99;
        *((char *)w25ms_p + (W25MS_SIZE - 1)) = (char)0x7e;
    }
    w25ms_head(l, "wr1");
    w25_ln_str(l, " v0=");
    w25ms_i64(l, w25ms_p > 0
                     ? (unsigned char)*((char *)w25ms_p) : 0xff);
    w25_ln_str(l, " v1=");
    w25ms_i64(l, w25ms_p > 0
                     ? (unsigned char)*((char *)w25ms_p
                                        + (W25MS_SIZE - 1))
                     : 0xff);
    w25ms_tail(l, w25ms_eno
                  ? (w25ms_p < 0)
                  : (*((unsigned char *)w25ms_p) == 0x99
                     && *((unsigned char *)w25ms_p
                          + (W25MS_SIZE - 1)) == 0x7e));

    /* mm2 -- a second MAP_SHARED VMA on the same fd sees the
     * first's byte: same secret folio. */
    q = w25ms_mm(W25MS_SIZE, W25MS_PROT_READ | W25MS_PROT_WRITE,
                 W25MS_MAP_SHARED, (int)w25ms_fd, 0);
    w25ms_head(l, "mm2");
    w25_ln_str(l, " va=");
    w25ms_i64(l, q);
    w25_ln_str(l, " b=");
    w25ms_i64(l, q > 0 ? (unsigned char)*((char *)q) : 0xff);
    w25ms_tail(l, w25ms_eno ? (q == -(long)W25MS_EBADF)
               : (q > 0 && *((unsigned char *)q) == 0x99));

    /* mnc -- mincore reports the faulted pages resident. */
    rc = w25ms_p > 0
         ? w25ms_mincore((unsigned long)w25ms_p, 4096,
                         w25ms_mvec)
         : -(long)W25MS_EBADF;
    w25ms_head(l, "mnc");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " v=");
    w25_ln_u32(l, rc == 0 ? w25ms_mvec[0] & 1 : 0);
    w25ms_tail(l, w25ms_eno ? (rc < 0)
                            : (rc == 0 && (w25ms_mvec[0] & 1)));

    /* mpt -- mprotect RW->RO->RW round-trips on the
     * secret VMA. */
    rc = w25ms_p > 0
         ? w25ms_mprotect((unsigned long)w25ms_p, 4096,
                          W25MS_PROT_READ)
         : -(long)W25MS_EBADF;
    r2 = w25ms_p > 0
         ? w25ms_mprotect((unsigned long)w25ms_p, 4096,
                          W25MS_PROT_READ | W25MS_PROT_WRITE)
         : -(long)W25MS_EBADF;
    w25ms_head(l, "mpt");
    w25_ln_str(l, " r1=");
    w25ms_i64(l, rc);
    w25_ln_str(l, " r2=");
    w25ms_i64(l, r2);
    w25ms_tail(l, w25ms_eno ? (rc < 0 && r2 < 0)
                            : (rc == 0 && r2 == 0));

    /* mpx -- PROT_EXEC is refused: secretmem folios never
     * carry exec. */
    rc = w25ms_p > 0
         ? w25ms_mprotect((unsigned long)w25ms_p, 4096,
                          W25MS_PROT_READ | W25MS_PROT_EXEC)
         : -(long)W25MS_EBADF;
    w25ms_head(l, "mpx");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, w25ms_eno ? (rc < 0)
                            : (rc == -(long)W25MS_EACCES));

    /* mad -- MADV_DONTNEED is refused on secretmem (the
     * folios can't be dropped out from under the map). */
    rc = w25ms_p > 0
         ? w25ms_madvise((unsigned long)w25ms_p, 4096,
                         W25MS_MADV_DONTNEED)
         : -(long)W25MS_EBADF;
    w25ms_head(l, "mad");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, w25ms_eno ? (rc < 0)
                            : (rc == -(long)W25MS_EINVAL));

    /* mpp -- /proc/self/maps names the VMA `/secretmem
     * (deleted)`. */
    hit = 0;
    rc = w25_open("/proc/self/maps", O_RDONLY, 0);
    if (rc >= 0) {
        for (;;) {
            n = (int)w25_read((int)rc, w25ms_maps, 15000);
            if (n <= 0)
                break;
            w25ms_maps[n] = 0;
            for (i = 0; i + 8 <= n; i++)
                if (w25ms_maps[i] == 's'
                    && w25ms_maps[i + 1] == 'e'
                    && w25ms_maps[i + 2] == 'c'
                    && w25ms_maps[i + 3] == 'r'
                    && w25ms_maps[i + 4] == 'e'
                    && w25ms_maps[i + 5] == 't'
                    && w25ms_maps[i + 6] == 'm'
                    && w25ms_maps[i + 7] == 'e'
                    && w25ms_maps[i + 8] == 'm')
                    hit++;
        }
        w25_close((int)rc);
    }
    w25ms_head(l, "mpp");
    w25_ln_str(l, " hit=");
    w25_ln_u32(l, (unsigned long)hit);
    w25ms_tail(l, w25ms_eno ? (hit == 0) : (hit >= 1));

    /* frk -- the command child: reports 'R' then parks on
     * the command pipe. */
    if (w25_pipe(w25ms_pc) != 0 || w25_pipe(w25ms_cp) != 0)
        w25ms_fail(l, "fpipe");
    cp = w25_fork();
    if (cp == 0) {
        w25_close(w25ms_pc[1]);
        w25_close(w25ms_cp[0]);
        b = 'R';
        w25_write(w25ms_cp[1], &b, 1);
        w25ms_child();
    }
    w25_close(w25ms_pc[0]);
    w25_close(w25ms_cp[1]);
    w25ms_pc[0] = -1;
    w25ms_cp[1] = -1;
    n = (int)w25_read(w25ms_cp[0], &b, 1);
    if (n == 1)
        w25ms_n_ch++;
    w25ms_head(l, "frk");
    w25_ln_str(l, " cp=");
    w25ms_i64(l, cp);
    w25_ln_str(l, " r=");
    w25_ln_u32(l, n == 1 ? (unsigned char)b : 0);
    w25ms_tail(l, cp > 0 && n == 1 && b == 'R');

    /* fvb -- 'V': the child reads the INHERITED secret
     * VMA's first byte (0x99 from wr1) -- fork shares the
     * secret folio. Under eno there is no VMA: the read
     * kills the child (SIGSEGV) and the pipe goes EOF. */
    b = 'V';
    w25_write(w25ms_pc[1], &b, 1);
    n = (int)w25_read(w25ms_cp[0], &b, 1);
    if (n == 1) {
        w25ms_n_ch++;
    } else {
        w25_wait4(cp, (int *)&w25ms_wst, 0);
        w25ms_dead = 1;
    }
    w25ms_head(l, "fvb");
    w25_ln_str(l, " n=");
    w25_ln_u32(l, (unsigned long)(n < 0 ? 0 : n));
    w25_ln_str(l, " b=");
    w25_ln_u32(l, n == 1 ? (unsigned char)b : 0);
    w25_ln_str(l, " sig=");
    w25_ln_u32(l, w25ms_dead
                      ? (unsigned long)(w25ms_wst & 0x7f) : 0);
    w25ms_tail(l, w25ms_eno
                  ? (n == 0 && w25ms_dead
                     && (w25ms_wst & 0x7f) == 11)
                  : (n == 1 && (unsigned char)b == 0x99));

    /* cmf -- 'M': the child's own MAP_SHARED mmap of the
     * inherited fd lands the same folio -- it reports the
     * 0x99 it saw then plants 0x42, which the parent's own
     * VMA immediately reads back. */
    if (w25ms_dead) {
        r2 = -(long)W25MS_EBADF;
        b = 0;
    } else {
        b = 'M';
        w25_write(w25ms_pc[1], &b, 1);
        n = (int)w25_read(w25ms_cp[0], &b, 1);
        if (n == 1)
            w25ms_n_ch++;
        else
            b = 0;
        r2 = w25ms_p > 0 ? (unsigned char)*((char *)w25ms_p)
                         : 0xff;
    }
    w25ms_head(l, "cmf");
    w25_ln_str(l, " cm=");
    w25_ln_u32(l, (unsigned char)b);
    w25_ln_str(l, " pv=");
    w25_ln_u32(l, (unsigned long)(r2 < 0 ? 0xff : r2));
    w25ms_tail(l, w25ms_eno
                  ? (w25ms_dead != 0)
                  : ((unsigned char)b == 0x99 && r2 == 0x42));

    /* ded -- 'X': child exits 0; wait4 reaps it. */
    if (w25ms_dead) {
        r2 = w25ms_wst;
    } else {
        b = 'X';
        w25_write(w25ms_pc[1], &b, 1);
        w25_wait4(cp, (int *)&w25ms_wst, 0);
        r2 = w25ms_wst;
    }
    w25ms_head(l, "ded");
    w25_ln_str(l, " wst=");
    w25_ln_u32(l, (unsigned long)r2);
    w25ms_tail(l, w25ms_eno ? ((r2 & 0x7f) == 11)
                            : (r2 == 0));

    /* mun -- drop the parent's secret VMA. */
    rc = w25ms_munmap((unsigned long)w25ms_p, W25MS_SIZE);
    w25ms_head(l, "mun");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, w25ms_eno ? (rc < 0) : (rc == 0));

    /* cls/cl2 -- close lifecycle: close lands 0, fstat on
     * the dead fd answers -EBADF. */
    rc = w25_close((int)w25ms_fd);
    w25ms_head(l, "cls");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == (w25ms_eno ? -(long)W25MS_EBADF : 0));

    rc = w25ms_fstat((int)w25ms_fd, w25ms_st);
    w25ms_head(l, "cl2");
    w25_ln_str(l, " rc=");
    w25ms_i64(l, rc);
    w25ms_tail(l, rc == -(long)W25MS_EBADF);

    /* dbl -- a second create lands a FRESH inode. */
    w25ms_fd2 = w25ms_msec(0);
    rc = w25ms_fstat((int)w25ms_fd2, w25ms_st);
    w25ms_head(l, "dbl");
    w25_ln_str(l, " fd=");
    w25ms_i64(l, w25ms_fd2);
    w25_ln_str(l, " di=");
    w25_ln_u32(l, rc == 0 ? w25ms_stat_ino(w25ms_st) : 0);
    w25ms_tail(l, w25ms_eno ? (w25ms_fd2 == -(long)W25MS_ENOSYS)
               : (w25ms_fd2 >= 0 && rc == 0
                  && w25ms_stat_ino(w25ms_st) != w25ms_ino));
    if (w25ms_fd2 >= 0)
        w25_close((int)w25ms_fd2);

    /* cnt -- the door-call ledger + the child report
     * count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ms cnt ms=");
    w25_ln_u32(l, w25ms_n_ms);
    w25_ln_str(l, " mm=");
    w25_ln_u32(l, w25ms_n_mm);
    w25_ln_str(l, " ft=");
    w25_ln_u32(l, w25ms_n_ft);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25ms_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held (each mark
     * parked on a miss, so reaching here means all held). */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25ms all");
    w25_ln_str(l, " ini dck cex exc bfl fst gsl asl ior tr0");
    w25_ln_str(l, " trs trg szn mmz zsb mms zro wr1 mm2 mnc");
    w25_ln_str(l, " mpt mpx mad mpp frk fvb cmf ded mun cls");
    w25_ln_str(l, " cl2 dbl cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25ms_park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc
 * at entry-parity rsp%16 == 0, not the SysV post-call
 * parity a C function assumes (the w25-fd `vec=0xd` lesson:
 * a plain-C _start misaligns w25_main's SSE stack ops). A
 * naked asm entry passes the stack pointer to w25_entry and
 * sets call-site parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "movq %%rsp, %%rdi\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_entry\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
