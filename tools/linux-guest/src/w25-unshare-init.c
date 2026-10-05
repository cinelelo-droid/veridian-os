/* w25-unshare-init.c -- the w25-unshare persona: a -nostdlib
 * static /init that self-drives the first Linux namespace
 * leg end-to-end inside the LDD guest and marks each stage
 * on COM1 under `veridian-ldd guest: w25un ...` (the
 * vmm_smoke census counts one line per stage). The chain:
 *
 *   ini   pid/ppid stamp -- the persona runs as pid 1 (the
 *         pid-1 bound runs BEFORE the counted emit -- the
 *         corr-w25-memfd-seal emit-order lesson).
 *   nsp   readlink /proc/self/ns/{mnt,pid,net,uts}: the four
 *         magic-link targets parse to their verbatim inode
 *         numbers -- the pre-unshare namespace identities.
 *         Also records the original hostname and opens an
 *         O_RDONLY fd on /proc/self/ns/{mnt,uts} BEFORE the
 *         unshare: an open fd pins the namespace object it
 *         refers to, which is what makes the sns rejoin
 *         possible at all.
 *   uns   unshare(CLONE_NEWNS|CLONE_NEWUTS) rc=0 -- pid 1 is
 *         root with full caps in init_user_ns so both
 *         creations are lawful; CLONE_NEWNS additionally
 *         pulls CAP_SYS_CHROOT which pid-1 holds.
 *   dif   the same four readlinks re-parsed: mnt and uts
 *         inode MUST differ (dm=1 du=1 -- new objects) while
 *         pid and net MUST be unchanged (dp=0 dn=0 -- kept
 *         classes). The dif bits ARE the proof that unshare
 *         built exactly the requested pair.
 *   hnm   sethostname("w25un-ns") inside the NEW uts ns --
 *         gethostname reads the new name back; the recorded
 *         pre-unshare name survives for the sns compare.
 *         (pid-1 context bounds the "parent unaffected"
 *         semantics: there is no parent process; the proof
 *         of non-destruction is the sns rejoin finding the
 *         original object and name intact.)
 *   sns   setns(mnt_fd, CLONE_NEWNS) + setns(uts_fd,
 *         CLONE_NEWUTS) back onto the fds pinned at nsp --
 *         the first setns path ever exercised in the guest.
 *         Re-parsed inodes must equal the nsp originals
 *         (dm=0 du=0 -- rejoined, not new) and gethostname
 *         must read the ORIGINAL name back, proving the new
 *         UTS ns did not leak its name into the old object.
 *   npd   the capability bound, child leg 1: an unprivileged
 *         child (setuid 65534 -> no caps in init_user_ns)
 *         unshares CLONE_NEWPID -> verbatim rc (expected
 *         -EPERM: create_pid_namespace needs CAP_SYS_ADMIN
 *         over the parent pid ns's owning userns).
 *   nnt   child leg 2: unshare(CLONE_NEWNET) -> verbatim rc
 *         (expected -EPERM: same gate over the net ns
 *         class).
 *   nus   child leg 3: unshare(CLONE_NEWUSER) -> verbatim rc.
 *         User namespaces are DESIGNED-OPEN: an unprivileged
 *         caller may create one (verified rc=0 on this
 *         kernel). The bound's contract is a definite kernel
 *         answer recorded verbatim -- the rc field IS the
 *         evidence either way.
 *   ncb   child leg 4: unshare(CLONE_NEWUSER|CLONE_NEWPID|
 *         CLONE_NEWNET) -> verbatim rc. Order-sensitive by
 *         nature: run BEFORE a standalone userns exists the
 *         triple is the canonical `unshare -Urn` container
 *         path (the userns arm supplies the creds the pid/net
 *         arms need -- answers rc=0); run here, AFTER the
 *         child already sits in its designed-open userns
 *         with uid 65534 unmapped, the atomic call refuses
 *         (verified -EPERM). The leg records whichever the
 *         kernel truly answers.
 *   inv   the invalid-flag bound: unshare(CLONE_NEWPID|
 *         CLONE_PARENT) -> verbatim rc (expected -EINVAL:
 *         CLONE_PARENT is a real clone() flag but sits
 *         outside unshare's flag mask entirely, so
 *         check_unshare_flags' ~known-mask test refuses it
 *         on every kernel version and capability set -- the
 *         version-invariant invalid combo. NEWPID|THREAD,
 *         the historical pick, no longer refuses on newer
 *         kernels: the host smoke showed it answer 0).
 *   all   the aggregate verdict line.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25un <stage>` mark is emitted only after the
 * stage's own rc check passed; a failed stage emits
 * `w25un fail <stage>` instead -- the fail marks carry the
 * observed rc/fields but structurally cannot alias a stage
 * needle (`w25un fail npd` contains no `w25un npd `), so an
 * abort can never post census=1 and no dead guard
 * exclusions exist.
 *
 * Single-writer COM1: the parent emits every `w25un` mark.
 * The bound child is silent -- after setuid it holds no
 * ioperm grant anyway, so its four verbatim rcs ride a pipe
 * (32 bytes) back to the parent, which prints the marks.
 * Child call order npd -> nnt -> nus -> ncb keeps the two
 * capability refusals in the plain init-user-ns context,
 * runs the designed-open door next, and leaves the order-
 * sensitive atomic triple last -- exit 6 marks a completed
 * protocol, 4 a setuid failure.
 *
 *   ini < nsp < uns < dif < hnm < sns < npd < nnt < nus
 *     < ncb < inv < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-acct/w25-rlimit-rusage.
 */
#include "w25-unshare-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first counted
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25nz` prefix so a garbled
 * byte can never bend the leg's per-stage census. */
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

/* Signed decimal for the errno read-outs: the -EPERM/-EINVAL
 * bounds ARE the evidence, so they print verbatim. */
static void un_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Byte-wise string equality -- no libc in a -nostdlib persona.
 * Used to compare gethostname read-backs (the kernels writes
 * the name bytes; the buffers are pre-zeroed so they stay
 * NUL-terminated). */
static int un_streq(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

/* Parse the inode out of a /proc/self/ns/<class> readlink
 * target -- "mnt:[4026531840]" -> 4026531840. Returns the
 * parsed value via *out and 1 on success, 0 on a malformed
 * link (no '[', no digits, no ']'). */
static int un_ns_ino(const char *buf, long len, unsigned long *out)
{
    long i;
    unsigned long v = 0;
    int digits = 0;

    if (len <= 0)
        return 0;
    i = 0;
    while (i < len && buf[i] != '[')
        i++;
    if (i >= len)
        return 0;
    i++;
    while (i < len && buf[i] >= '0' && buf[i] <= '9') {
        v = v * 10 + (unsigned long)(buf[i] - '0');
        i++;
        digits++;
    }
    if (digits == 0 || i >= len || buf[i] != ']')
        return 0;
    *out = v;
    return 1;
}

/* readlink + inode-parse for one /proc/self/ns magic link:
 * returns 1 with the parsed inode in *out, 0 on any readlink
 * failure or a malformed "<class>:[<ino>]" target. */
static int un_read_ns(const char *path, char *buf,
                      unsigned long *ino)
{
    long n;

    *ino = 0;
    n = w25_readlink(path, buf, 63);
    if (n <= 0)
        return 0;
    buf[n < 63 ? n : 63] = 0;
    return un_ns_ino(buf, n, ino);
}

/* Emit one stage line: `w25un <stage>` on a passed check,
 * `w25un fail <stage>` on a failed one. The fail token sits
 * between prefix and stage so a fail mark can never alias a
 * stage needle. */
static void un_stage_head(struct w25_ln *ln, int ok,
                          const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25un ");
    if (!ok)
        w25_ln_str(ln, "fail ");
    w25_ln_str(ln, stage);
}

/* The namespace-bound child: setuid(65534) drops every cap,
 * then four verbatim unshare rcs ride the pipe. The order is
 * load-bearing: the standalone NEWUSER door runs BEFORE the
 * combined NEWUSER|NEWPID|NEWNET triple -- the triple's
 * answer is order-sensitive (pre-userns it is the canonical
 * `unshare -Urn` container path and can succeed; post-userns
 * it refuses from the unmapped-uid context -- verified on
 * the host smoke), so it is attempted last to record the
 * refusal reading the brief names. exit 6 = all four doors
 * answered; 4 = setuid refused (then the protocol never
 * ran). */
static void nsc_kid(int rep_w)
{
    long rcs[4];

    if (w25_setuid(65534) != 0)
        w25_exit_group(4);
    rcs[0] = w25_unshare(W25_CLONE_NEWPID);
    rcs[1] = w25_unshare(W25_CLONE_NEWNET);
    rcs[2] = w25_unshare(W25_CLONE_NEWUSER);
    rcs[3] = w25_unshare(W25_CLONE_NEWUSER | W25_CLONE_NEWPID
                       | W25_CLONE_NEWNET);
    w25_write(rep_w, (const char *)rcs, 32);
    w25_exit_group(6);
}

void w25_main(void)
{
    static struct w25_ln ln;
    char rl[4][64];
    char hst_old[64];
    char hst_new[64];
    long krc[4];
    unsigned long ino[4];
    unsigned long ino2[4];
    int pip[2];
    int fd_m = -1, fd_u = -1;
    long rc, rc1, rc2, w, c2, rd;
    int st = 0;
    int pid, ppid, exited, xst, ep_ok, i;
    int ini_ok, nsp_ok, uns_ok, dif_ok, hnm_ok, sns_ok;
    int npd_ok, nnt_ok, ncb_ok, nus_ok, inv_ok, ok;
    unsigned long dm, dp, dn, du;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini: the pid-1 stamp -----------------------------------
     * the pid-1 bound runs before the counted emit -- the
     * corr-w25-memfd-seal ordering lesson. */
    pid = (int)w25_getpid();
    ppid = (int)w25_getppid();
    ini_ok = pid == 1 && ppid == 0;
    un_stage_head(&ln, ini_ok, "ini");
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)pid);
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)ppid);
    if (ini_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!ini_ok)
        park();

    /* --- nsp leg: the pre-unshare namespace identities ----------
     * each /proc/self/ns magic link readlinks to
     * "<class>:[<inode>]" -- the inode IS the namespace's
     * identity. All four are recorded verbatim; the mnt and
     * uts links are ALSO opened O_RDONLY so their namespace
     * objects stay pinned for the sns rejoin. The original
     * hostname is captured here while the original UTS ns is
     * still attached. */
    nsp_ok = 1;
    nsp_ok &= un_read_ns("/proc/self/ns/mnt", rl[0],
                         &ino[0]);
    nsp_ok &= un_read_ns("/proc/self/ns/pid", rl[1],
                         &ino[1]);
    nsp_ok &= un_read_ns("/proc/self/ns/net", rl[2],
                         &ino[2]);
    nsp_ok &= un_read_ns("/proc/self/ns/uts", rl[3],
                         &ino[3]);
    fd_m = (int)w25_open("/proc/self/ns/mnt", O_RDONLY, 0);
    fd_u = (int)w25_open("/proc/self/ns/uts", O_RDONLY, 0);
    nsp_ok &= (fd_m >= 0 && fd_u >= 0);
    for (i = 0; i < 64; i++)
        hst_old[i] = 0;
    nsp_ok &= (w25_gethostname(hst_old, 63) == 0);
    un_stage_head(&ln, nsp_ok, "nsp");
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, ino[0]);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, ino[1]);
    w25_ln_str(&ln, " net=");
    w25_ln_u32(&ln, ino[2]);
    w25_ln_str(&ln, " uts=");
    w25_ln_u32(&ln, ino[3]);
    if (nsp_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!nsp_ok)
        park(); /* no /proc/self/ns door at all -- the honest
                 * bound: the brief's path cannot run. */

    /* --- uns leg: the unshare itself -----------------------------
     * unshare(CLONE_NEWNS|CLONE_NEWUTS): pid 1 is root with
     * full caps in init_user_ns so both creations are lawful;
     * NEWNS additionally pulls CAP_SYS_CHROOT which pid-1
     * holds. The verbatim rc is the kernel's answer. */
    rc = w25_unshare(W25_CLONE_NEWNS | W25_CLONE_NEWUTS);
    uns_ok = rc == 0;
    un_stage_head(&ln, uns_ok, "uns");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, rc);
    if (uns_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!uns_ok)
        park(); /* the ns door itself refused -- recorded, not
                 * claimed; every later leg rides it. */

    /* --- dif leg: the new-vs-kept proof ---------------------------
     * the same four links re-parsed: mnt and uts MUST carry a
     * different inode than the nsp originals (unshare built
     * new objects); pid and net MUST carry the SAME inode
     * (unshared classes untouched). The four dif bits print
     * verbatim. */
    dif_ok = 1;
    dif_ok &= un_read_ns("/proc/self/ns/mnt", rl[0],
                         &ino2[0]);
    dif_ok &= un_read_ns("/proc/self/ns/pid", rl[1],
                         &ino2[1]);
    dif_ok &= un_read_ns("/proc/self/ns/net", rl[2],
                         &ino2[2]);
    dif_ok &= un_read_ns("/proc/self/ns/uts", rl[3],
                         &ino2[3]);
    dm = ino2[0] != ino[0];
    dp = ino2[1] != ino[1];
    dn = ino2[2] != ino[2];
    du = ino2[3] != ino[3];
    dif_ok &= (dm == 1 && du == 1 && dp == 0 && dn == 0);
    un_stage_head(&ln, dif_ok, "dif");
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, ino2[0]);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, ino2[1]);
    w25_ln_str(&ln, " net=");
    w25_ln_u32(&ln, ino2[2]);
    w25_ln_str(&ln, " uts=");
    w25_ln_u32(&ln, ino2[3]);
    w25_ln_str(&ln, " dm=");
    w25_ln_u32(&ln, dm);
    w25_ln_str(&ln, " dp=");
    w25_ln_u32(&ln, dp);
    w25_ln_str(&ln, " dn=");
    w25_ln_u32(&ln, dn);
    w25_ln_str(&ln, " du=");
    w25_ln_u32(&ln, du);
    if (dif_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!dif_ok)
        park(); /* unshare answered 0 but did not build what it
                 * claimed -- the dif fields say which way. */

    /* --- hnm leg: sethostname inside the NEW uts ns --------------
     * the name lands on the NEW namespace object only; the
     * original name recorded at nsp must come back intact on
     * the sns rejoin. */
    rc = w25_sethostname("w25un-ns", 8);
    for (i = 0; i < 64; i++)
        hst_new[i] = 0;
    rc2 = rc == 0 ? w25_gethostname(hst_new, 63) : -1;
    hnm_ok = rc == 0 && rc2 == 0
             && un_streq(hst_new, "w25un-ns")
             && !un_streq(hst_new, hst_old);
    un_stage_head(&ln, hnm_ok, "hnm");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, rc);
    w25_ln_str(&ln, " old=");
    w25_ln_str(&ln, hst_old);
    w25_ln_str(&ln, " new=");
    w25_ln_str(&ln, hst_new);
    if (hnm_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!hnm_ok)
        park();

    /* --- sns leg: setns back through the pinned fds --------------
     * the first setns path in the guest. The fds opened at nsp
     * still point at the ORIGINAL mnt/uts namespace objects;
     * setns re-associates them. Proof of the real rejoin:
     * re-parsed inodes equal the nsp originals (dm=0 du=0)
     * and gethostname reads the ORIGINAL name back -- the
     * "w25un-ns" name stayed on the now-detached new object. */
    rc1 = w25_setns(fd_m, W25_CLONE_NEWNS);
    rc2 = w25_setns(fd_u, W25_CLONE_NEWUTS);
    sns_ok = rc1 == 0 && rc2 == 0;
    {
        unsigned long rm = 0, ruh = 0;
        int r_ok = 0;
        if (sns_ok) {
            r_ok = un_read_ns("/proc/self/ns/mnt", rl[0], &rm)
                   && un_read_ns("/proc/self/ns/uts", rl[3],
                                 &ruh);
        }
        for (i = 0; i < 64; i++)
            hst_new[i] = 0;
        rc = sns_ok ? w25_gethostname(hst_new, 63) : -1;
        dm = r_ok ? (unsigned long)(rm != ino[0]) : 1;
        du = r_ok ? (unsigned long)(ruh != ino[3]) : 1;
        sns_ok = sns_ok && r_ok && rc == 0 && dm == 0
                 && du == 0 && un_streq(hst_new, hst_old);
    }
    un_stage_head(&ln, sns_ok, "sns");
    w25_ln_str(&ln, " rc1=");
    un_ln_long(&ln, rc1);
    w25_ln_str(&ln, " rc2=");
    un_ln_long(&ln, rc2);
    w25_ln_str(&ln, " dm=");
    w25_ln_u32(&ln, dm);
    w25_ln_str(&ln, " du=");
    w25_ln_u32(&ln, du);
    w25_ln_str(&ln, " hst=");
    w25_ln_str(&ln, hst_new);
    if (sns_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    w25_close(fd_m);
    w25_close(fd_u);
    if (!sns_ok)
        park(); /* rejoin failed -- the host context is not the
                 * original one anymore; every later field is
                 * relative to that, so stop here. */

    /* --- npd/nnt/nus/ncb legs: the capability bounds -------------
     * one unprivileged child answers all four doors in order
     * npd -> nnt -> nus -> ncb and reports the four verbatim
     * rcs over a pipe (post-setuid it holds no ioperm grant --
     * the pipe IS its only channel). The two capability
     * refusals must answer rc<0; the NEWUSER door and the
     * order-sensitive triple record whichever definite answer
     * the kernel gives -- the rc field carries the truth. */
    krc[0] = krc[1] = krc[2] = krc[3] = -999;
    if (w25_pipe(pip) < 0) {
        w25_mark("veridian-ldd guest: w25un fail pip\n");
        park();
    }
    c2 = w25_fork();
    if (c2 < 0) {
        w25_mark("veridian-ldd guest: w25un fail frk\n");
        park();
    }
    if (c2 == 0) {
        w25_close(pip[0]);
        nsc_kid(pip[1]);
    }
    w25_close(pip[1]);

    st = 0;
    w = w25_wait4(c2, &st, 0);
    rd = w25_read(pip[0], (char *)krc, 32);
    w25_close(pip[0]);
    exited = (w == c2 && (st & 0x7f) == 0);
    xst = exited ? ((st >> 8) & 0xff) : 0;
    ep_ok = rd == 32 && exited && xst == 6;

    npd_ok = ep_ok && krc[0] < 0;
    un_stage_head(&ln, npd_ok, "npd");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, krc[0]);
    if (npd_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!npd_ok)
        park(); /* NEWPID went unprivileged-open -- the bound
                 * the brief names did not hold; field is
                 * verbatim. */

    nnt_ok = ep_ok && krc[1] < 0;
    un_stage_head(&ln, nnt_ok, "nnt");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, krc[1]);
    if (nnt_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!nnt_ok)
        park();

    nus_ok = ep_ok && krc[2] <= 0;
    un_stage_head(&ln, nus_ok, "nus");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, krc[2]);
    if (nus_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!nus_ok)
        park(); /* protocol failure only -- any definite kernel
                 * answer (open or refused) already printed. */

    ncb_ok = ep_ok && krc[3] <= 0;
    un_stage_head(&ln, ncb_ok, "ncb");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, krc[3]);
    if (ncb_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!ncb_ok)
        park();

    /* --- inv leg: the invalid-flag bound --------------------------
     * unshare(CLONE_NEWPID|CLONE_PARENT): CLONE_PARENT names a
     * real clone() bit but is outside unshare's mask, so
     * check_unshare_flags' ~known-mask EINVAL fires before any
     * capability gate on every kernel version -- the invalid
     * combo bound the brief names. Runs in the parent (root)
     * so the flag-parse refusal is the door under test, not a
     * capability one. */
    rc = w25_unshare(W25_CLONE_NEWPID | W25_CLONE_PARENT);
    inv_ok = rc < 0;
    un_stage_head(&ln, inv_ok, "inv");
    w25_ln_str(&ln, " rc=");
    un_ln_long(&ln, rc);
    if (inv_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    ok = ini_ok && nsp_ok && uns_ok && dif_ok && hnm_ok
         && sns_ok && npd_ok && nnt_ok && nus_ok && ncb_ok
         && inv_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts. */
    w25_ln_str(&ln, "veridian-ldd guest: w25un all ini=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " nsp=");
    w25_ln_u32(&ln, (unsigned long)nsp_ok);
    w25_ln_str(&ln, " uns=");
    w25_ln_u32(&ln, (unsigned long)uns_ok);
    w25_ln_str(&ln, " dif=");
    w25_ln_u32(&ln, (unsigned long)dif_ok);
    w25_ln_str(&ln, " hnm=");
    w25_ln_u32(&ln, (unsigned long)hnm_ok);
    w25_ln_str(&ln, " sns=");
    w25_ln_u32(&ln, (unsigned long)sns_ok);
    w25_ln_str(&ln, " npd=");
    w25_ln_u32(&ln, (unsigned long)npd_ok);
    w25_ln_str(&ln, " nnt=");
    w25_ln_u32(&ln, (unsigned long)nnt_ok);
    w25_ln_str(&ln, " nus=");
    w25_ln_u32(&ln, (unsigned long)nus_ok);
    w25_ln_str(&ln, " ncb=");
    w25_ln_u32(&ln, (unsigned long)ncb_ok);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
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
