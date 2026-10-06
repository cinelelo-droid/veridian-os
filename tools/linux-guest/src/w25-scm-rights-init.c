/* w25-scm-rights-init -- the guest-side SCM_RIGHTS driver for
 * the w25-scm-rights lane. Runs as /init inside the packed cpio
 * (the w25-proc/w25-unix precedent: a tiny static persona, no
 * busybox), driving the guest kernel's ancillary-data fd
 * passing end to end as a dedicated path:
 *
 *   socketpair(AF_UNIX, SOCK_DGRAM) -> `sp` -> open ostype,
 *   consume "Lin" (fd offset 3) -> `fdp` -> sendmsg a->b with a
 *   1-fd SCM_RIGHTS cmsg -> `snd` -> recvmsg installs a fresh
 *   fd number on the SAME open file description -> `rcv` ->
 *   read(g) continues the sender's offset: "ux" -> `off` ->
 *   close(f); read(g) still serves '\n' (the description
 *   outlives the sender's fd) -> `clf` -> one cmsg carries TWO
 *   fds -> `tfd` -> two 1-fd cmsgs in one sendmsg coalesce into
 *   ONE cmsg on the wire -> `nxh` -> recvmsg MSG_CMSG_CLOEXEC
 *   installs FD_CLOEXEC (fcntl-verified) -> `cex` -> a
 *   non-SOL_SOCKET level's SCM_RIGHTS cmsg is silently dropped
 *   (payload still delivers) -> `drp` -> recvmsg with no
 *   control buffer reports MSG_CTRUNC verbatim -> `trn` -> a
 *   SOL_SOCKET cmsg with an unknown type fails sendmsg
 *   -EINVAL verbatim -> `bad` -> close every fd -> `cls` ->
 *   `w25sr cnt` leg ledger -> `w25sr all` aggregate -> park.
 *
 * What this lane adds over the family: the first DEDICATED
 * SCM_RIGHTS path -- the w25-unix-socket leg proved a single
 * 1-fd hop inside its stream byte exchange; this persona holds
 * the rights machinery itself up: multi-fd cmessages, the
 * send-side multi-cmsg coalescing verdict, the CLOEXEC install
 * flag, the level-gate silent drop, the truncation refusal,
 * and the unknown-type -EINVAL bound. It rides SOCK_DGRAM
 * because ancillary is message-scoped: one sendmsg/recvmsg
 * pair is one observable verdict (the STREAM pair + a single
 * hop are already proven by w25ux).
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25rz`
 * prefix. -nostdlib static binary -- the radix-12 payload
 * budget rules glibc statics out. Wire order IS the ordering
 * proof: `rcv` cannot precede `snd`, `off` reads bytes the
 * sender's fd consumed, `clf` proves the description survived
 * the sender's close, and `drp`/`trn`/`bad` each carry the
 * kernel's refusal verdict verbatim.
 */
#include "w25-scm-rights-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-unix-init's hush; the marks emit
 * under the uncounted `w25rz` prefix so a garbled byte can never
 * bend the leg's per-stage census. */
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

/* Emit a signed value: `-<abs>` verbatim for errno returns. */
static void sr_i64(struct w25_ln *ln, long v)
{
    if (v < 0) {
        w25_ln_str(ln, "-");
        w25_ln_u32(ln, (unsigned long)(-v));
    } else {
        w25_ln_u32(ln, (unsigned long)v);
    }
}

/* The refusal door: print the verbatim stage + rc under `bnd`
 * and park -- a refusal is the BOUND the wire carries, never a
 * skipped stage. */
static void bound_and_park(struct w25_ln *ln, const char *st,
                           long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25sr bnd st=");
    w25_ln_str(ln, st);
    w25_ln_str(ln, " rc=");
    sr_i64(ln, rc);
    w25_ln_flush(ln);
    park();
}

static int sr_bytes_eq(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++) {
        if (a[i] != b[i])
            return 0;
    }
    return 1;
}

/* Build a sendmsg carrying one SCM_RIGHTS cmsg over `nfds` fds. */
static void sr_msg_rights(struct w25_msghdr *m, struct w25_iovec *iv,
                          char *payload, unsigned long plen,
                          char *cbuf, int *fds, int nfds, int level,
                          int type, unsigned long controllen)
{
    struct w25_cmsghdr *cm = (struct w25_cmsghdr *)cbuf;
    int i;

    for (i = 0; i < (int)(sizeof(struct w25_msghdr)); i++)
        ((char *)m)[i] = 0;
    cm->len = W25_CMSG_HDR + (unsigned long)(nfds > 0 ? nfds * 4 : 4);
    cm->level = level;
    cm->type = type;
    for (i = 0; i < nfds; i++)
        ((int *)(cbuf + W25_CMSG_HDR))[i] = fds[i];
    iv->base = (void *)payload;
    iv->len = plen;
    m->name = 0;
    m->namelen = 0;
    m->iov = iv;
    m->iovlen = 1;
    m->control = cbuf;
    m->controllen = controllen;
    m->flags = 0;
}

/* Parse the first cmsg out of a received msghdr; writes fd[0]
 * and fd[1] (when len covers them) and returns the header count
 * actually present (0/1 here -- the kernel coalesces SCM_RIGHTS
 * sends into one cmsg on the wire). */
static int sr_take_cmsg(struct w25_msghdr *m, int *g0, int *g1)
{
    struct w25_cmsghdr *cm;

    *g0 = -1;
    *g1 = -1;
    if (m->controllen < W25_CMSG_LEN4)
        return 0;
    cm = (struct w25_cmsghdr *)m->control;
    if (cm->level != W25_SOL_SOCKET || cm->type != W25_SCM_RIGHTS)
        return 0;
    if (cm->len >= W25_CMSG_LEN4)
        *g0 = *((int *)((char *)m->control + W25_CMSG_HDR));
    if (cm->len >= W25_CMSG_LEN8)
        *g1 = *((int *)((char *)m->control + W25_CMSG_HDR + 4));
    return 1;
}

void w25_main(void)
{
    static struct w25_ln ln;
    int sv[2];
    char pl[2];
    char rbuf[16];
    char cbuf[64];
    char rctl[64];
    struct w25_iovec iv_s, iv_r;
    struct w25_msghdr msg_s, msg_r;
    struct w25_cmsghdr *cm;
    long rc, r2;
    int a, b, f, g, n1, n2, g2, g3, h3, h4, g4, g5, h5, g6;
    int h6, h7, h8;
    int ok_ini, ok_sp, ok_fdp, ok_snd, ok_rcv, ok_off, ok_clf;
    int ok_tfd, ok_nxh, ok_cex, ok_drp, ok_trn, ok_bad, ok_cls;
    int cmsg_ok, ncm;
    int sm = 0, rm = 0, rf = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    f = g = n1 = n2 = g2 = g3 = h3 = h4 = g4 = g5 = h5 = g6 = -1;
    h6 = h7 = h8 = -1;

    ok_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25sr ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_flush(&ln);
    if (!ok_ini)
        bound_and_park(&ln, "ini", w25_getpid());

    /* sp: the connected pair. AF_UNIX+SOCK_DGRAM+proto 0 -- no
     * bind, no path, no wire; ancillary rides whole datagrams
     * so every verdict is message-scoped. */
    sv[0] = -1;
    sv[1] = -1;
    rc = w25_socketpair(W25_AF_UNIX, W25_SOCK_DGRAM, 0, sv);
    a = sv[0];
    b = sv[1];
    ok_sp = (rc == 0 && a >= 0 && b >= 0 && a != b);
    w25_ln_str(&ln, "veridian-ldd guest: w25sr sp a=");
    w25_ln_u32(&ln, (unsigned long)(a < 0 ? 0 : a));
    w25_ln_str(&ln, " b=");
    w25_ln_u32(&ln, (unsigned long)(b < 0 ? 0 : b));
    w25_ln_str(&ln, " rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_sp);
    w25_ln_flush(&ln);
    if (!ok_sp)
        bound_and_park(&ln, "sp", rc);

    /* fdp: the fd that rides first. /proc/sys/kernel/ostype
     * reads "Linux\n"; consuming "Lin" parks the shared offset
     * at 3 so a received fd must continue "ux", not reread
     * "Li". */
    f = (int)w25_open("/proc/sys/kernel/ostype", O_RDONLY, 0);
    rc = f >= 0 ? w25_read(f, rbuf, 3) : f;
    if (rc == 3)
        rbuf[3] = 0;
    ok_fdp = (f >= 0 && rc == 3 && sr_bytes_eq(rbuf, "Lin", 3));
    w25_ln_str(&ln, "veridian-ldd guest: w25sr fdp fd=");
    w25_ln_u32(&ln, (unsigned long)(f < 0 ? 0 : f));
    w25_ln_str(&ln, " rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " dat=");
    w25_ln_str(&ln, rc == 3 ? rbuf : "?");
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_fdp);
    w25_ln_flush(&ln);
    if (!ok_fdp)
        bound_and_park(&ln, "fdp", rc);

    /* snd: one SCM_RIGHTS cmsg, one fd, 1-byte payload "F". */
    pl[0] = 'F';
    pl[1] = 0;
    ((int *)cbuf)[0] = f;
    sr_msg_rights(&msg_s, &iv_s, pl, 1, cbuf, &f, 1,
                  W25_SOL_SOCKET, W25_SCM_RIGHTS, W25_CMSG_SPACE4);
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    ok_snd = (rc == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sr snd rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " f=");
    w25_ln_u32(&ln, (unsigned long)f);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_snd);
    w25_ln_flush(&ln);
    if (!ok_snd)
        bound_and_park(&ln, "snd", rc);

    /* rcv: the datagram + the rights. The kernel installs a NEW
     * fd number naming the SAME open file description. */
    iv_r.base = rbuf;
    iv_r.len = 8;
    msg_r.name = 0;
    msg_r.namelen = 0;
    msg_r.iov = &iv_r;
    msg_r.iovlen = 1;
    msg_r.control = rctl;
    msg_r.controllen = sizeof(rctl);
    msg_r.flags = 0;
    rc = w25_recvmsg(b, &msg_r, 0);
    rm++;
    g = -1;
    {
        int dmy = -1;
        cmsg_ok = (rc > 0 && sr_take_cmsg(&msg_r, &g, &dmy) == 1 &&
                   g >= 0);
    }
    if (g >= 0)
        rf++;
    ok_rcv = (rc == 1 && rbuf[0] == 'F' && cmsg_ok && g != f);
    w25_ln_str(&ln, "veridian-ldd guest: w25sr rcv rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " g=");
    w25_ln_u32(&ln, (unsigned long)(g < 0 ? 0 : g));
    w25_ln_str(&ln, " cl=");
    w25_ln_u32(&ln, msg_r.controllen);
    w25_ln_str(&ln, " cmsg=");
    w25_ln_u32(&ln, (unsigned long)cmsg_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rcv);
    w25_ln_flush(&ln);
    if (!ok_rcv)
        bound_and_park(&ln, "rcv", rc);

    /* off: shared-description proof -- the received fd resumes
     * the sender's offset (3): "ux", never a reopened "Li". */
    rc = g >= 0 ? w25_read(g, rbuf, 2) : -1;
    if (rc == 2)
        rbuf[2] = 0;
    ok_off = (rc == 2 && sr_bytes_eq(rbuf, "ux", 2));
    w25_ln_str(&ln, "veridian-ldd guest: w25sr off pre=Lin dat=");
    w25_ln_str(&ln, rc == 2 ? rbuf : "?");
    w25_ln_str(&ln, " rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_off);
    w25_ln_flush(&ln);
    if (!ok_off)
        bound_and_park(&ln, "off", rc);

    /* clf: the description outlives the sender's fd -- close f
     * and the received fd still serves the tail byte. */
    r2 = w25_close(f);
    rc = w25_read(g, rbuf, 1);
    ok_clf = (r2 == 0 && rc == 1 && rbuf[0] == '\n');
    w25_ln_str(&ln, "veridian-ldd guest: w25sr clf cl=");
    sr_i64(&ln, r2);
    w25_ln_str(&ln, " rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_clf);
    w25_ln_flush(&ln);
    if (!ok_clf)
        bound_and_park(&ln, "clf", rc);

    /* tfd: TWO fds inside ONE cmsg -- n1 a /dev/null sink, n2 a
     * fresh ostype description. The received pair must be
     * distinct descriptions: write(g2)==1 on the null sink and
     * read(g3)=="Lin" from offset 0 (not the f chain's "ux\n"
     * continuation). */
    n1 = (int)w25_open("/dev/null", O_WRONLY, 0);
    n2 = (int)w25_open("/proc/sys/kernel/ostype", O_RDONLY, 0);
    if (n1 < 0 || n2 < 0)
        bound_and_park(&ln, "tfd", n1 < 0 ? n1 : n2);
    {
        int tf[2];
        tf[0] = n1;
        tf[1] = n2;
        pl[0] = 'T';
        sr_msg_rights(&msg_s, &iv_s, pl, 1, cbuf, tf, 2,
                      W25_SOL_SOCKET, W25_SCM_RIGHTS,
                      W25_CMSG_SPACE8);
    }
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    msg_r.control = rctl;
    msg_r.controllen = sizeof(rctl);
    msg_r.flags = 0;
    rbuf[0] = 0;
    r2 = w25_recvmsg(b, &msg_r, 0);
    rm++;
    g2 = -1;
    g3 = -1;
    cmsg_ok = (r2 > 0 && sr_take_cmsg(&msg_r, &g2, &g3) == 1 &&
               g2 >= 0 && g3 >= 0);
    if (cmsg_ok)
        rf += 2;
    {
        long nv = cmsg_ok ? w25_write(g2, "Z", 1) : -1;
        long rd = cmsg_ok ? w25_read(g3, rbuf + 1, 3) : -1;
        if (rd == 3)
            rbuf[4] = 0;
        ok_tfd = (rc == 1 && r2 == 1 && cmsg_ok &&
                  nv == 1 && rd == 3 &&
                  sr_bytes_eq(rbuf + 1, "Lin", 3));
        w25_ln_str(&ln, "veridian-ldd guest: w25sr tfd rc=");
        sr_i64(&ln, rc);
        w25_ln_str(&ln, " g2=");
        w25_ln_u32(&ln, (unsigned long)(g2 < 0 ? 0 : g2));
        w25_ln_str(&ln, " g3=");
        w25_ln_u32(&ln, (unsigned long)(g3 < 0 ? 0 : g3));
        w25_ln_str(&ln, " nv=");
        sr_i64(&ln, nv);
        w25_ln_str(&ln, " eq=");
        w25_ln_u32(&ln,
                   (unsigned long)(rd == 3 &&
                                   sr_bytes_eq(rbuf + 1, "Lin", 3)));
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_tfd);
        w25_ln_flush(&ln);
        if (!ok_tfd)
            bound_and_park(&ln, "tfd", r2);
    }

    /* nxh: TWO consecutive 1-fd SCM_RIGHTS cmsgs in ONE sendmsg
     * -- the kernel iterates send-side headers, collects every
     * fd into the datagram's scm cookie, and emits ONE cmsg on
     * the wire. snt=2 is what was sent; ncm= counts what the
     * receiver sees (coalescing is the honest verdict). */
    h3 = (int)w25_open("/dev/null", O_WRONLY, 0);
    h4 = (int)w25_open("/proc/sys/kernel/ostype", O_RDONLY, 0);
    if (h3 < 0 || h4 < 0)
        bound_and_park(&ln, "nxh", h3 < 0 ? h3 : h4);
    {
        struct w25_cmsghdr *c1 = (struct w25_cmsghdr *)cbuf;
        struct w25_cmsghdr *c2 =
            (struct w25_cmsghdr *)(cbuf + W25_CMSG_SPACE4);

        c1->len = W25_CMSG_LEN4;
        c1->level = W25_SOL_SOCKET;
        c1->type = W25_SCM_RIGHTS;
        *(int *)(cbuf + W25_CMSG_HDR) = h3;
        c2->len = W25_CMSG_LEN4;
        c2->level = W25_SOL_SOCKET;
        c2->type = W25_SCM_RIGHTS;
        *(int *)(cbuf + W25_CMSG_SPACE4 + W25_CMSG_HDR) = h4;
        pl[0] = 'N';
        iv_s.base = pl;
        iv_s.len = 1;
        msg_s.name = 0;
        msg_s.namelen = 0;
        msg_s.iov = &iv_s;
        msg_s.iovlen = 1;
        msg_s.control = cbuf;
        msg_s.controllen = W25_CMSG_X2;
        msg_s.flags = 0;
    }
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    msg_r.control = rctl;
    msg_r.controllen = sizeof(rctl);
    msg_r.flags = 0;
    rbuf[0] = 0;
    r2 = w25_recvmsg(b, &msg_r, 0);
    rm++;
    g4 = -1;
    g5 = -1;
    ncm = 0;
    if (r2 > 0 && msg_r.controllen >= W25_CMSG_LEN4) {
        cm = (struct w25_cmsghdr *)rctl;
        if (cm->level == W25_SOL_SOCKET &&
            cm->type == W25_SCM_RIGHTS) {
            ncm = 1;
            if (cm->len >= W25_CMSG_LEN4)
                g4 = *(int *)(rctl + W25_CMSG_HDR);
            if (cm->len >= W25_CMSG_LEN8)
                g5 = *(int *)(rctl + W25_CMSG_HDR + 4);
        }
    }
    if (g4 >= 0)
        rf++;
    if (g5 >= 0)
        rf++;
    {
        long nv = g4 >= 0 ? w25_write(g4, "Q", 1) : -1;
        long rd = g5 >= 0 ? w25_read(g5, rbuf + 1, 2) : -1;
        if (rd == 2)
            rbuf[3] = 0;
        ok_nxh = (rc == 1 && r2 == 1 && rbuf[0] == 'N' &&
                  ncm == 1 && g4 >= 0 && g5 >= 0 && nv == 1 &&
                  rd == 2 && sr_bytes_eq(rbuf + 1, "Li", 2));
        w25_ln_str(&ln,
                   "veridian-ldd guest: w25sr nxh snt=2 rc=");
        sr_i64(&ln, rc);
        w25_ln_str(&ln, " ncm=");
        w25_ln_u32(&ln, (unsigned long)ncm);
        w25_ln_str(&ln, " g4=");
        w25_ln_u32(&ln, (unsigned long)(g4 < 0 ? 0 : g4));
        w25_ln_str(&ln, " g5=");
        w25_ln_u32(&ln, (unsigned long)(g5 < 0 ? 0 : g5));
        w25_ln_str(&ln, " rd=");
        w25_ln_str(&ln, rd == 2 ? rbuf + 1 : "?");
        w25_ln_str(&ln, " nv=");
        sr_i64(&ln, nv);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_nxh);
        w25_ln_flush(&ln);
        if (!ok_nxh)
            bound_and_park(&ln, "nxh", r2);
    }

    /* cex: MSG_CMSG_CLOEXEC on recvmsg -- the installed fd must
     * carry FD_CLOEXEC (fcntl F_GETFD bit 1); the earlier plain
     * install g must not. */
    h5 = (int)w25_open("/dev/null", O_WRONLY, 0);
    if (h5 < 0)
        bound_and_park(&ln, "cex", h5);
    pl[0] = 'C';
    sr_msg_rights(&msg_s, &iv_s, pl, 1, cbuf, &h5, 1,
                  W25_SOL_SOCKET, W25_SCM_RIGHTS, W25_CMSG_SPACE4);
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    msg_r.control = rctl;
    msg_r.controllen = sizeof(rctl);
    msg_r.flags = 0;
    r2 = w25_recvmsg(b, &msg_r, W25_MSG_CMSG_CLOEXEC);
    rm++;
    g6 = -1;
    {
        int dmy = -1;
        cmsg_ok = (r2 > 0 && sr_take_cmsg(&msg_r, &g6, &dmy) == 1 &&
                   g6 >= 0);
    }
    if (g6 >= 0)
        rf++;
    {
        long fl = g6 >= 0 ? w25_fcntl(g6, W25_F_GETFD, 0) : -1;
        long nl = g >= 0 ? w25_fcntl(g, W25_F_GETFD, 0) : -1;
        ok_cex = (rc == 1 && r2 == 1 && cmsg_ok &&
                  (fl & W25_FD_CLOEXEC) != 0 &&
                  (nl & W25_FD_CLOEXEC) == 0);
        w25_ln_str(&ln, "veridian-ldd guest: w25sr cex rc=");
        sr_i64(&ln, r2);
        w25_ln_str(&ln, " g=");
        w25_ln_u32(&ln, (unsigned long)(g6 < 0 ? 0 : g6));
        w25_ln_str(&ln, " fl=");
        sr_i64(&ln, fl);
        w25_ln_str(&ln, " nl=");
        sr_i64(&ln, nl);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_cex);
        w25_ln_flush(&ln);
        if (!ok_cex)
            bound_and_park(&ln, "cex", r2);
    }

    /* drp: the level gate -- an SCM_RIGHTS cmsg under a
     * non-SOL_SOCKET level is silently skipped by scm_send: the
     * datagram delivers its payload with NO ancillary data, no
     * fd is installed, nothing refuses. */
    h6 = (int)w25_open("/dev/null", O_WRONLY, 0);
    if (h6 < 0)
        bound_and_park(&ln, "drp", h6);
    pl[0] = 'D';
    sr_msg_rights(&msg_s, &iv_s, pl, 1, cbuf, &h6, 1,
                  W25_IPPROTO_TCP, W25_SCM_RIGHTS,
                  W25_CMSG_SPACE4);
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    msg_r.control = rctl;
    msg_r.controllen = sizeof(rctl);
    msg_r.flags = 0;
    rbuf[0] = 0;
    r2 = w25_recvmsg(b, &msg_r, 0);
    rm++;
    {
        int got = -1;
        int dmy = -1;
        cmsg_ok = (r2 > 0 && sr_take_cmsg(&msg_r, &got, &dmy) == 1);
        ok_drp = (rc == 1 && r2 == 1 && rbuf[0] == 'D' &&
                  !cmsg_ok && msg_r.controllen == 0 && got < 0);
        w25_ln_str(&ln,
                   "veridian-ldd guest: w25sr drp snt=1 rc=");
        sr_i64(&ln, r2);
        w25_ln_str(&ln, " cl=");
        w25_ln_u32(&ln, msg_r.controllen);
        w25_ln_str(&ln, " cmsg=");
        w25_ln_u32(&ln, (unsigned long)cmsg_ok);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_drp);
        w25_ln_flush(&ln);
        if (!ok_drp)
            bound_and_park(&ln, "drp", r2);
    }

    /* trn: recvmsg with NO control buffer on a datagram that
     * carries rights -- the kernel reports MSG_CTRUNC verbatim
     * and drops the carried fd ref. */
    h7 = (int)w25_open("/dev/null", O_WRONLY, 0);
    if (h7 < 0)
        bound_and_park(&ln, "trn", h7);
    pl[0] = 'X';
    sr_msg_rights(&msg_s, &iv_s, pl, 1, cbuf, &h7, 1,
                  W25_SOL_SOCKET, W25_SCM_RIGHTS, W25_CMSG_SPACE4);
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    msg_r.name = 0;
    msg_r.namelen = 0;
    msg_r.iov = &iv_r;
    msg_r.iovlen = 1;
    msg_r.control = 0;
    msg_r.controllen = 0;
    msg_r.flags = 0;
    rbuf[0] = 0;
    r2 = w25_recvmsg(b, &msg_r, 0);
    rm++;
    ok_trn = (rc == 1 && r2 == 1 && rbuf[0] == 'X' &&
              (msg_r.flags & W25_MSG_CTRUNC) != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25sr trn rc=");
    sr_i64(&ln, r2);
    w25_ln_str(&ln, " fl=");
    w25_ln_u32(&ln, (unsigned long)(msg_r.flags < 0 ? 0
                                                  : msg_r.flags));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_trn);
    w25_ln_flush(&ln);
    if (!ok_trn)
        bound_and_park(&ln, "trn", r2);

    /* bad: a SOL_SOCKET cmsg whose type the unix transport does
     * not know refuses the whole sendmsg with -EINVAL -- the
     * datagram is never emitted. */
    h8 = (int)w25_open("/dev/null", O_WRONLY, 0);
    if (h8 < 0)
        bound_and_park(&ln, "bad", h8);
    pl[0] = 'B';
    sr_msg_rights(&msg_s, &iv_s, pl, 1, cbuf, &h8, 1,
                  W25_SOL_SOCKET, 0x55, W25_CMSG_SPACE4);
    rc = w25_sendmsg(a, &msg_s, 0);
    sm++;
    ok_bad = (rc == -W25_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25sr bad rc=");
    sr_i64(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
    w25_ln_flush(&ln);
    if (!ok_bad)
        bound_and_park(&ln, "bad", rc);

    /* cls: every descriptor this persona still owns, closed
     * rc 0. (f was already closed at clf.) */
    {
        int cls_set[16];
        int i, cl = 0;
        cls_set[0] = a;
        cls_set[1] = b;
        cls_set[2] = g;
        cls_set[3] = n1;
        cls_set[4] = n2;
        cls_set[5] = g2;
        cls_set[6] = g3;
        cls_set[7] = h3;
        cls_set[8] = h4;
        cls_set[9] = g4;
        cls_set[10] = g5;
        cls_set[11] = h5;
        cls_set[12] = g6;
        cls_set[13] = h6;
        cls_set[14] = h7;
        cls_set[15] = h8;
        for (i = 0; i < 16; i++) {
            if (cls_set[i] >= 0)
                cl += (w25_close(cls_set[i]) != 0);
        }
        ok_cls = (cl == 0);
        w25_ln_str(&ln, "veridian-ldd guest: w25sr cls n=16 cl=");
        w25_ln_u32(&ln, (unsigned long)cl);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_cls);
        w25_ln_flush(&ln);
        if (!ok_cls)
            bound_and_park(&ln, "cls", cl);
    }

    /* cnt: the persona's own door ledger -- sendmsg calls,
     * recvmsg calls, and fds actually installed on this side. */
    {
        int ok_cnt = (sm == 7 && rm == 6 && rf == 6);
        w25_ln_str(&ln, "veridian-ldd guest: w25sr cnt sm=");
        w25_ln_u32(&ln, (unsigned long)sm);
        w25_ln_str(&ln, " rm=");
        w25_ln_u32(&ln, (unsigned long)rm);
        w25_ln_str(&ln, " rf=");
        w25_ln_u32(&ln, (unsigned long)rf);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_cnt);
        w25_ln_flush(&ln);
        if (!ok_cnt)
            bound_and_park(&ln, "cnt", sm);
        w25_ln_str(&ln, "veridian-ldd guest: w25sr all ini=");
        w25_ln_u32(&ln, (unsigned long)ok_ini);
        w25_ln_str(&ln, " sp=");
        w25_ln_u32(&ln, (unsigned long)ok_sp);
        w25_ln_str(&ln, " fdp=");
        w25_ln_u32(&ln, (unsigned long)ok_fdp);
        w25_ln_str(&ln, " snd=");
        w25_ln_u32(&ln, (unsigned long)ok_snd);
        w25_ln_str(&ln, " rcv=");
        w25_ln_u32(&ln, (unsigned long)ok_rcv);
        w25_ln_str(&ln, " off=");
        w25_ln_u32(&ln, (unsigned long)ok_off);
        w25_ln_str(&ln, " clf=");
        w25_ln_u32(&ln, (unsigned long)ok_clf);
        w25_ln_str(&ln, " tfd=");
        w25_ln_u32(&ln, (unsigned long)ok_tfd);
        w25_ln_str(&ln, " nxh=");
        w25_ln_u32(&ln, (unsigned long)ok_nxh);
        w25_ln_str(&ln, " cex=");
        w25_ln_u32(&ln, (unsigned long)ok_cex);
        w25_ln_str(&ln, " drp=");
        w25_ln_u32(&ln, (unsigned long)ok_drp);
        w25_ln_str(&ln, " trn=");
        w25_ln_u32(&ln, (unsigned long)ok_trn);
        w25_ln_str(&ln, " bad=");
        w25_ln_u32(&ln, (unsigned long)ok_bad);
        w25_ln_str(&ln, " cls=");
        w25_ln_u32(&ln, (unsigned long)ok_cls);
        w25_ln_str(&ln, " cnt=");
        w25_ln_u32(&ln, (unsigned long)ok_cnt);
        w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
    }

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init is
 * required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
