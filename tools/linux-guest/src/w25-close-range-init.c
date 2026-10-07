/*
 * w25-close-range-init.c -- the w25-close-range lane guest
 * persona. A single-process -nostdlib static /init (plus a
 * forked/exec'd child for the cloexec proof and a
 * clone(CLONE_FILES) sibling for the unshare proof) that
 * measures the close_range(2) door -- x86_64 nr 436, the
 * FIRST dedicated close_range surface as the measured object
 * in the guest (never called anywhere in the corpus;
 * disjoint from the w25-fd door which never arms a range
 * close over a shared/unshared table boundary).
 *
 * Rides the lane-local w25-close-range-uart.h door over the
 * frozen shared w25-proc-uart.h (via the w25-pt-uart.h
 * mid-layer) and emits single-line marks over COM1, read back
 * on the host side by vmm_smoke's census arms. Every counted
 * `w25cr <stage>` mark emits ONLY after its own rc check;
 * aborts go out as `w25cr fail <stage>` (the fail token sits
 * between prefix and stage so a stage-name arm can never
 * alias it); the `w25xz` hush preamble is uncounted; COM1 is
 * written only here (the children report over pipes, never
 * the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-close-range/host-probe.log; 6.8.0-1061-aws,
 * `sudo -n unshare -Urn`). The guest's Alpine 6.6.14-0-virt
 * kallsyms carries __x64_sys_close_range -- the door is LIVE
 * on both families' kernels (no CONFIG gate exists for nr
 * 436 since it landed in 5.9), so the live column is the
 * expected wire. `dcr` still measures the door first and
 * arms the `w25cr_eno` -ENOSYS fork flag, so the wire stays
 * the honest measured truth on either family:
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   dcr  close_range(100,100,0) door smoke on an empty set
 *        rc=0/-38 -- arms w25cr_eno
 *   gfd  open /dev/null x8 -> contiguous fds 3..10        rc=0/-38
 *   sub  close_range(5,7,0): 5,6,7 dead, 3,4,8,9,10 hold  rc=0/-38
 *   sgl  close_range(4,4,0): single-fd range, 4 dead,
 *        3 holds                                               rc=0/-38
 *   nid  close_range(4,4,0) on the already-dead fd --
 *        idempotent no-op                                      rc=0/-38
 *   nrg  close_range(100,200,0) over no open fds         rc=0/-38
 *   inv  close_range(9,3,0) fd > max_fd                rc=-22/-38
 *   fnb  close_range(8,8,1) flag bit 0               rc=-22/-38
 *   fb8  close_range(8,8,8) flag bit 3               rc=-22/-38
 *   fbh  close_range(8,8,0x80000000) high flag bit   rc=-22/-38
 *   fok  close_range(9,9,UNSHARE|CLOEXEC) -- the combo is
 *        legal: table unshared + fd 9 marked, not closed
 *        (F_GETFD reads back 1)                          rc=0/-38
 *   cem  close_range(8,8,CLOEXEC) marks fd 8 (F_GETFD=1),
 *        fd 3 untouched (F_GETFD=0)                      rc=0/-38
 *   exc  fork + execve("/init","probe",wfd): the exec'd
 *        instance's fd bitmask loses exactly the CLOEXEC
 *        marks (8,9) and keeps 0,1,2,3,10 + the pipe fds
 *        (m=<u32> read back over the pipe, eok=1); ch=1  rc=0/-38
 *   ush  close_range(3,3,UNSHARE): fd 3 dead in the
 *        unshared copy                                       rc=0/-38
 *   usf  clone(CLONE_FILES) sibling + pipe: parent's
 *        close_range(f1,f2,UNSHARE) leaves f1/f2 dead in
 *        the parent's private copy (pd=0) but ALIVE in the
 *        sibling's shared table (cv='1'); ch=2           rc=0/-38
 *   dup  dup2(10,20) then close_range(10,10,0): the
 *        range hits NUMBERS not files -- 10 dead, the
 *        20 alias holds; then close_range(20,20,0)     rc=0/-38
 *   c0   close_range(0,2,0): the stdio trio dies (COM1
 *        emit is PIO, not an fd -- the wire survives)    rc=0/-38
 *   r0   open /dev/null x3 -> lowest-free recycle lands
 *        exactly 0,1,2                                         n/a
 *   top  close_range(3,~0U,0): the canonical close-all-
 *        from-3 -- 8,9 dead, 0 holds                    rc=0/-38
 *   cnt  ledger cr=<close_range calls> op=<open calls>
 *        fx=<fcntl calls> ch=<child reports>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-close-range-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the children's
 * short pipe reports; a static arena keeps the stage buffers
 * off the stack. */
static struct w25_ln w25cr_ln;
static int w25cr_eno;            /* -ENOSYS family flag       */
static unsigned long w25cr_n_cr; /* close_range door calls    */
static unsigned long w25cr_n_op; /* open door calls           */
static unsigned long w25cr_n_fx; /* fcntl door calls          */
static unsigned long w25cr_n_ch; /* child pipe reports        */
static int w25cr_pfd[2];         /* exc/usf report pipes      */

/* The guest land under -ENOSYS is flat: every expectation is
 * -38 whenever the first door measured the stub. */
static long w25cr_xget(long live)
{
    return w25cr_eno ? -(long)W25CR_ENOSYS : live;
}

static void w25cr_park(void)
{
    for (;;)
        w25_pause();
}

static void w25cr_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25cr_park();
}

/* Every counted mark lands only after its own rc verdict. The
 * caller pre-checks; mark_rc prints `w25cr <s> rc=<r>
 * ok=<v>` and parks on a mismatch. */
static void w25cr_mark_rc(struct w25_ln *l, const char *stage, long rc,
                          long want)
{
    int ok = (rc == want);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();
}

static void w25cr_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* close_range with the tally counted. */
static long w25cr_cr(unsigned int fd, unsigned int max_fd,
                     unsigned int flags)
{
    w25cr_n_cr++;
    return w25cr_range(fd, max_fd, flags);
}

static long w25cr_open(const char *path, int flags)
{
    w25cr_n_op++;
    return w25_open(path, flags, 0);
}

/* F_GETFD as the dead/alive verifier: >= 0 open (bit0 is the
 * cloexec mark), -EBADF dead. Counted on the parent ledger
 * only -- the children's own checks stay off the tally. */
static long w25cr_getfd(int fd)
{
    w25cr_n_fx++;
    return w25cr_fcntl(fd, W25CR_F_GETFD, 0);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the leg's
 * per-stage census. The initramfs cpio carries the /dev,
 * /proc and /sys mount-point dirs. */
static void w25cr_hush(struct w25_ln *ln)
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

/* The exec'd-instance branch: argv[1]=="probe" scans the
 * caller-visible descriptor table 0..31 via F_GETFD and
 * writes the u32 open bitmask to the fd named by argv[2].
 * Never touches COM1 -- the parent owns the wire. */
static int w25cr_probe_mode(char **argv)
{
    int wfd = 0;
    const char *s = argv[2];
    unsigned long m = 0;
    int i;
    while (*s >= '0' && *s <= '9') {
        wfd = wfd * 10 + (*s - '0');
        s++;
    }
    for (i = 0; i < 32; i++)
        if (w25cr_fcntl(i, W25CR_F_GETFD, 0) >= 0)
            m |= 1UL << i;
    w25_write(wfd, (const char *)&m, 4);
    w25_exit_group(0);
    return 0;
}

static int w25cr_strieq(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

/* _start hands the initial stack (argc at rsp[0], argv at
 * rsp[1..]) to w25_entry; the probe branch exits before the
 * persona's stage chain ever runs. */
void w25_entry(unsigned long *stk)
{
    long argc = (long)stk[0];
    char **argv = (char **)&stk[1];
    if (argc >= 3 && w25cr_strieq(argv[1], "probe"))
        w25cr_probe_mode(argv);
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25cr_ln;
    long rc;
    int ok;
    int i;

    w25cr_hush(l);

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25cr ini pid=");
        w25cr_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25cr_i64(l, ppid);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25cr_park();
    }

    /* dcr -- the door smoke + family detector: an empty-range
     * close is a no-op on live and the stub's -38 under eno.
     * The verdict arms `w25cr_eno` for every later stage. */
    rc = w25cr_cr(100, 100, 0);
    w25cr_eno = (rc == -(long)W25CR_ENOSYS);
    w25cr_mark_rc(l, "dcr", rc, w25cr_xget(0));

    /* gfd -- build the fd pool: /dev/null x8 must land
     * contiguous at 3..10 (0,1,2 are the console). Under eno
     * the door isn't touched so the pool still builds. */
    {
        int f[8];
        int g = 1;
        for (i = 0; i < 8; i++) {
            f[i] = (int)w25cr_open("/dev/null", W25CR_O_RDWR);
            if (f[i] != 3 + i)
                g = 0;
        }
        if (!g)
            w25cr_fail(l, "gfd");
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25cr gfd f=");
        for (i = 0; i < 8; i++)
            w25cr_i64(l, f[i]);
        w25_ln_str(l, " ok=1");
        w25_ln_flush(l);
    }

    /* sub -- the core close: close_range(5,7,0) kills exactly
     * 5,6,7 and leaves 3,4,8,9,10 open. */
    rc = w25cr_cr(5, 7, 0);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno) {
        ok = ok && (w25cr_getfd(5) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(6) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(7) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(3) >= 0) && (w25cr_getfd(4) >= 0) &&
             (w25cr_getfd(8) >= 0) && (w25cr_getfd(9) >= 0) &&
             (w25cr_getfd(10) >= 0);
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr sub rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* sgl -- lo == hi: a one-fd range. */
    rc = w25cr_cr(4, 4, 0);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno)
        ok = ok && (w25cr_getfd(4) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(3) >= 0);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr sgl rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* nid -- re-closing an already-dead fd is a 0 no-op. */
    rc = w25cr_cr(4, 4, 0);
    w25cr_mark_rc(l, "nid", rc, w25cr_xget(0));

    /* nrg -- a range with no open fds at all. */
    rc = w25cr_cr(100, 200, 0);
    w25cr_mark_rc(l, "nrg", rc, w25cr_xget(0));

    /* inv -- fd > max_fd is -EINVAL on live. */
    rc = w25cr_cr(9, 3, 0);
    w25cr_mark_rc(l, "inv", rc, w25cr_xget(-(long)W25CR_EINVAL));

    /* Flag refusals: bit 0 (1), bit 3 (8), bit 31
     * (0x80000000) are all outside UNSHARE|CLOEXEC. */
    rc = w25cr_cr(8, 8, 1);
    w25cr_mark_rc(l, "fnb", rc, w25cr_xget(-(long)W25CR_EINVAL));
    rc = w25cr_cr(8, 8, 8);
    w25cr_mark_rc(l, "fb8", rc, w25cr_xget(-(long)W25CR_EINVAL));
    rc = w25cr_cr(8, 8, 0x80000000U);
    w25cr_mark_rc(l, "fbh", rc, w25cr_xget(-(long)W25CR_EINVAL));

    /* fok -- UNSHARE|CLOEXEC combined is legal: the table is
     * unshared and fd 9 gets marked, not closed (F_GETFD = 1
     * = open + FD_CLOEXEC). */
    rc = w25cr_cr(9, 9, W25CR_UNSHARE | W25CR_CLOEXEC);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno)
        ok = ok && (w25cr_getfd(9) == W25CR_FD_CLOEXEC);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr fok rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " g9=");
    if (!w25cr_eno)
        w25cr_i64(l, w25cr_getfd(9));
    else
        w25cr_i64(l, -1);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* cem -- CLOEXEC alone marks fd 8, leaves fd 3's flag
     * word clear. */
    rc = w25cr_cr(8, 8, W25CR_CLOEXEC);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno)
        ok = ok && (w25cr_getfd(8) == W25CR_FD_CLOEXEC) &&
             (w25cr_getfd(3) == 0);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr cem rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* exc -- the exec'd-instance bitmap proof: 8 and 9 carry
     * the CLOEXEC mark, so a real execve drops exactly those
     * two and keeps 0,1,2,3,10 + the report pipe. The child
     * writes the 32-bit survivor mask down the pipe; the
     * parent emits. */
    {
        long pr;
        char wfdstr[8];
        int n = 0, t;
        int eok = 0;
        unsigned long got = 0, want = 0;
        rc = w25_pipe(w25cr_pfd);
        if (rc < 0)
            w25cr_fail(l, "expipe");
        t = w25cr_pfd[1];
        if (t >= 10)
            wfdstr[n++] = (char)('0' + t / 10);
        wfdstr[n++] = (char)('0' + t % 10);
        wfdstr[n] = 0;
        pr = w25_fork();
        if (pr < 0)
            w25cr_fail(l, "exfork");
        if (pr == 0) {
            char *const av[] = { (char *)"init", (char *)"probe",
                                 wfdstr, (char *)0 };
            char *const ev[] = { (char *)"w25cr=1", (char *)0 };
            w25_execve("/init", av, ev);
            w25_exit_group(127);
        }
        w25_close(w25cr_pfd[1]);
        {
            int st = 0;
            long gotn = w25_read(w25cr_pfd[0], (char *)&got, 4);
            w25_wait4(pr, &st, 0);
            w25_close(w25cr_pfd[0]);
            w25cr_n_ch = 1;
            /* Live expected set: 0,1,2 + 3 + 10 + both pipe
             * ends (fork gave the child both); 8,9 die. Under
             * eno nothing was marked so the mask also carries
             * 8,9. */
            if (!w25cr_eno) {
                want = (1UL << 0) | (1UL << 1) | (1UL << 2) |
                       (1UL << 3) | (1UL << 10) |
                       (1UL << w25cr_pfd[0]) |
                       (1UL << w25cr_pfd[1]);
            } else {
                want = (1UL << 0) | (1UL << 1) | (1UL << 2) |
                       (1UL << 3) | (1UL << 8) | (1UL << 9) |
                       (1UL << 10) |
                       (1UL << w25cr_pfd[0]) |
                       (1UL << w25cr_pfd[1]);
            }
            eok = (gotn == 4) && (got == want);
            w25_ln_reset(l);
            w25_ln_str(l, "veridian-ldd guest: w25cr exc m=");
            w25_ln_hex8(l, got);
            w25_ln_str(l, " want=");
            w25_ln_hex8(l, want);
            w25_ln_str(l, " ch=");
            w25_ln_u32(l, w25cr_n_ch);
            w25_ln_str(l, " ok=");
            w25_ln_u32(l, eok ? 1 : 0);
            w25_ln_flush(l);
            if (!eok)
                w25cr_park();
        }
    }

    /* ush -- UNSHARE solo: fd 3 dies in the freshly unshared
     * copy. */
    rc = w25cr_cr(3, 3, W25CR_UNSHARE);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno)
        ok = ok && (w25cr_getfd(3) == -(long)W25CR_EBADF);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr ush rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* usf -- the shared-table proof: a clone(CLONE_FILES)
     * sibling holds THE SAME descriptor table as the parent.
     * The parent's close_range(f1,f2,UNSHARE) first unshares
     * -- the close lands on the parent's private copy -- so
     * the sibling still sees f1/f2 open. */
    {
        long pr;
        int f1 = -1, f2 = -1;
        char rb = 'x';
        int uok = 0;
        rc = w25_pipe(w25cr_pfd);
        if (rc < 0)
            w25cr_fail(l, "uspipe");
        f1 = (int)w25cr_open("/dev/null", W25CR_O_RDWR);
        f2 = (int)w25cr_open("/dev/null", W25CR_O_RDWR);
        if (f1 < 0 || f2 < 0 || f2 != f1 + 1)
            w25cr_fail(l, "usfd");
        pr = w25_clone(W25CR_CLONE_FILES, 0, 0, 0, 0);
        if (pr < 0)
            w25cr_fail(l, "usclone");
        if (pr == 0) {
            /* Child: reads the SHARED table -- no marks, no
             * COM1, one verdict byte down the pipe. */
            char vb = '0';
            int v = (w25cr_fcntl(f1, W25CR_F_GETFD, 0) >= 0) &&
                    (w25cr_fcntl(f2, W25CR_F_GETFD, 0) >= 0);
            vb = (char)('0' + (v ? 1 : 0));
            w25_write(w25cr_pfd[1], &vb, 1);
            w25_exit(0);
        }
        {
            int st = 0;
            long pd1, pd2, gotn;
            rc = w25cr_cr((unsigned int)f1, (unsigned int)f2,
                          W25CR_UNSHARE);
            pd1 = w25cr_getfd(f1);
            pd2 = w25cr_getfd(f2);
            gotn = w25_read(w25cr_pfd[0], &rb, 1);
            w25_wait4(pr, &st, 0);
            w25_close(w25cr_pfd[0]);
            w25_close(w25cr_pfd[1]);
            w25cr_n_ch = 2;
            /* Live: rc 0, parent's copy dead at f1/f2, the
             * sibling's shared view says '1' (both open).
             * Eno: rc -38, fds live on both sides. */
            if (!w25cr_eno)
                uok = (rc == 0) && (gotn == 1) && (rb == '1') &&
                      (pd1 == -(long)W25CR_EBADF) &&
                      (pd2 == -(long)W25CR_EBADF);
            else
                uok = (rc == -(long)W25CR_ENOSYS) &&
                      (gotn == 1) && (rb == '1');
            w25_ln_reset(l);
            w25_ln_str(l, "veridian-ldd guest: w25cr usf rc=");
            w25cr_i64(l, rc);
            w25_ln_str(l, " f=");
            w25cr_i64(l, f1);
            w25cr_i64(l, f2);
            w25_ln_str(l, " pd=");
            w25cr_i64(l, pd1);
            w25cr_i64(l, pd2);
            w25_ln_str(l, " cv=");
            {
                char bb[2] = { rb, 0 };
                w25_ln_str(l, bb);
            }
            w25_ln_str(l, " ch=");
            w25_ln_u32(l, w25cr_n_ch);
            w25_ln_str(l, " ok=");
            w25_ln_u32(l, uok ? 1 : 0);
            w25_ln_flush(l);
            if (!uok)
                w25cr_park();
        }
    }

    /* dup -- the range hits descriptor NUMBERS, not open
     * files: dup2(10,20) gives a second entry for the same
     * file; closing [10,10] kills 10 and leaves 20 live. */
    {
        long r1 = w25_dup2(10, 20);
        long rc1 = w25cr_cr(10, 10, 0);
        long a20 = -99, d10 = -99, d20 = -99;
        long rc2;
        if (!w25cr_eno) {
            d10 = w25cr_getfd(10);
            a20 = w25cr_getfd(20);
        }
        rc2 = w25cr_cr(20, 20, 0);
        if (!w25cr_eno)
            d20 = w25cr_getfd(20);
        if (!w25cr_eno)
            ok = (r1 == 20) && (rc1 == 0) && (rc2 == 0) &&
                 (d10 == -(long)W25CR_EBADF) && (a20 >= 0) &&
                 (d20 == -(long)W25CR_EBADF);
        else
            ok = (rc1 == -(long)W25CR_ENOSYS) &&
                 (rc2 == -(long)W25CR_ENOSYS);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25cr dup rc=");
        w25cr_i64(l, rc1);
        w25_ln_str(l, " d10=");
        w25cr_i64(l, d10);
        w25_ln_str(l, " a20=");
        w25cr_i64(l, a20);
        w25_ln_str(l, " rc2=");
        w25cr_i64(l, rc2);
        w25_ln_str(l, " d20=");
        w25cr_i64(l, d20);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25cr_park();
    }

    /* c0 -- the stdio trio: close_range(0,2,0) kills 0,1,2.
     * The wire survives because COM1 emit is a PIO write, not
     * a descriptor. */
    rc = w25cr_cr(0, 2, 0);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno)
        ok = ok && (w25cr_getfd(0) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(1) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(2) == -(long)W25CR_EBADF);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr c0 rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* r0 -- lowest-free recycle: three opens land exactly on
     * 0,1,2 again. */
    {
        long n0 = w25cr_open("/dev/null", W25CR_O_RDWR);
        long n1 = w25cr_open("/dev/null", W25CR_O_RDWR);
        long n2 = w25cr_open("/dev/null", W25CR_O_RDWR);
        ok = (n0 == 0) && (n1 == 1) && (n2 == 2);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25cr r0 n=");
        w25cr_i64(l, n0);
        w25cr_i64(l, n1);
        w25cr_i64(l, n2);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25cr_park();
    }

    /* top -- the canonical posix_spawn hygiene shape:
     * close_range(3, ~0U, 0) drops every descriptor >= 3
     * (8,9 -- still live with their marks -- die here) while
     * 0,1,2 hold. */
    rc = w25cr_cr(3, 0xffffffffU, 0);
    ok = (rc == w25cr_xget(0));
    if (!w25cr_eno)
        ok = ok && (w25cr_getfd(8) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(9) == -(long)W25CR_EBADF) &&
             (w25cr_getfd(0) >= 0);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr top rc=");
    w25cr_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25cr_park();

    /* cnt -- the door-call ledger: every counted close_range
     * + open + fcntl call this persona made, plus the child
     * report count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr cnt cr=");
    w25_ln_u32(l, w25cr_n_cr);
    w25_ln_str(l, " op=");
    w25_ln_u32(l, w25cr_n_op);
    w25_ln_str(l, " fx=");
    w25_ln_u32(l, w25cr_n_fx);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25cr_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25cr all");
    w25cr_all(l, "ini", 1);
    w25cr_all(l, "dcr", 1);
    w25cr_all(l, "gfd", 1);
    w25cr_all(l, "sub", 1);
    w25cr_all(l, "sgl", 1);
    w25cr_all(l, "nid", 1);
    w25cr_all(l, "nrg", 1);
    w25cr_all(l, "inv", 1);
    w25cr_all(l, "fnb", 1);
    w25cr_all(l, "fb8", 1);
    w25cr_all(l, "fbh", 1);
    w25cr_all(l, "fok", 1);
    w25cr_all(l, "cem", 1);
    w25cr_all(l, "exc", 1);
    w25cr_all(l, "ush", 1);
    w25cr_all(l, "usf", 1);
    w25cr_all(l, "dup", 1);
    w25cr_all(l, "c0", 1);
    w25cr_all(l, "r0", 1);
    w25cr_all(l, "top", 1);
    w25cr_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25cr_park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry passes the stack pointer to w25_entry (which reads
 * argc/argv for the probe branch) and sets call-site parity
 * by hand. */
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
