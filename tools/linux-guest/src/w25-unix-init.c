/* w25-unix-init -- the guest-side AF_UNIX driver for the
 * w25-unix-socket lane. Runs as /init inside the packed cpio
 * (the w25-proc/w25-sig precedent: a tiny static persona, no
 * busybox), driving the guest kernel's unix-domain transport
 * end to end as a dedicated path:
 *
 *   socketpair(AF_UNIX, SOCK_STREAM) -> `sp` -> write a->b
 *   -> select() on the b end flips empty->ready -> `sel` ->
 *   read b byte-exact -> `a2b` -> poll() on the a end reads
 *   empty pre-write, flips POLLIN after write b->a -> `pol`
 *   -> read a byte-exact -> `b2a` -> open(/proc/sys/kernel/
 *   ostype), read "Lin" (shared offset 3) -> sendmsg(a,
 *   SCM_RIGHTS fd) -> `scs` -> recvmsg(b) installs a NEW fd
 *   number naming the SAME open file description -> `scr` ->
 *   read(new fd) continues the sender's offset: "ux" -> `off`
 *   -> `w25ux all ... ok=1` -> park.
 *
 * What this lane adds over the family: the first AF_UNIX end
 * to end on the guest -- socket creation through the
 * proto_ops door, stream byte exchange in BOTH directions on
 * one pair, readiness reporting through BOTH the select and
 * poll ABIs (each proven empty->ready so the flip is causal,
 * not a stale flag), and SCM_RIGHTS ancillary fd passing with
 * the open-file-description offset as the identity proof --
 * a reopened path would reread "Li", a shared description
 * continues "ux".
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25uz`
 * prefix. -nostdlib static binary -- the radix-12 payload
 * budget rules glibc statics out, same as w25-proc/w25-sig.
 * Wire order IS the ordering proof: `sel` cannot precede the
 * a->b write it observed, `scr` cannot precede `scs`, and `off`
 * reads bytes the sender's fd consumed.
 */
#include "w25-unix-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-proc-init's hush; the marks emit
 * under the uncounted `w25uz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25uz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25uz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25uz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25uz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Read exactly want bytes or the stream's short truth; returns
 * the byte count the guest actually delivered. */
static long ux_full_read(int fd, char *buf, long want)
{
    long got = 0;
    while (got < want) {
        long r = w25_read(fd, buf + got, (unsigned long)(want - got));
        if (r <= 0)
            break;
        got += r;
    }
    return got;
}

static int ux_bytes_eq(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++) {
        if (a[i] != b[i])
            return 0;
    }
    return 1;
}

void w25_main(void)
{
    static struct w25_ln ln;
    int sv[2];
    char wbuf[16];
    char rbuf[16];
    unsigned long rset[2];
    struct w25_timespec tv0;
    struct w25_pollfd pfd;
    long rc, rn;
    int a, b, f, g;
    int ok_sp, ok_sel, ok_a2b, ok_pol, ok_b2a, ok_scs, ok_scr, ok_off;
    long sel_pre, sel_n, pol_pre, pol_n;
    int pol_ev, cmsg_ok;
    char cbuf[W25_CMSG_SPACE4];
    char rctl[32];
    struct w25_iovec iov_s, iov_r;
    struct w25_msghdr msg_s, msg_r;
    struct w25_cmsghdr *cm;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25ux init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* sp: the connected pair. AF_UNIX+SOCK_STREAM+proto 0 -- no
     * bind, no path, no wire; both fds land in one syscall. */
    sv[0] = -1;
    sv[1] = -1;
    rc = w25_socketpair(W25_AF_UNIX, W25_SOCK_STREAM, 0, sv);
    a = sv[0];
    b = sv[1];
    ok_sp = (rc == 0 && a >= 0 && b >= 0 && a != b);
    w25_ln_str(&ln, "veridian-ldd guest: w25ux sp a=");
    w25_ln_u32(&ln, (unsigned long)(a < 0 ? 0 : a));
    w25_ln_str(&ln, " b=");
    w25_ln_u32(&ln, (unsigned long)(b < 0 ? 0 : b));
    w25_ln_str(&ln, " rc=");
    w25_ln_u32(&ln, (unsigned long)(rc < 0 ? 0 : rc));
    w25_ln_flush(&ln);
    if (!ok_sp) {
        w25_mark("veridian-ldd guest: w25ux sp fail\n");
        park();
    }

    /* sel + a2b: a->b data flow, select-witnessed. pre-samples
     * the b end empty (proving the flag is not stale-set), the
     * write pushes 9 bytes, the post-select must report the fd
     * readable -- then the read drains it byte-exact. */
    wbuf[0] = 'W'; wbuf[1] = '2'; wbuf[2] = '5'; wbuf[3] = 'U';
    wbuf[4] = 'X'; wbuf[5] = '-'; wbuf[6] = 'A'; wbuf[7] = '2';
    wbuf[8] = 'B';
    tv0.tv_sec = 0;
    tv0.tv_nsec = 0;
    rset[0] = 0;
    rset[1] = 0;
    rset[b / 64] |= 1UL << (b % 64);
    sel_pre = w25_select(b + 1, rset, 0, 0, &tv0);
    rn = w25_write(a, wbuf, 9);
    rset[0] = 0;
    rset[1] = 0;
    rset[b / 64] |= 1UL << (b % 64);
    sel_n = w25_select(b + 1, rset, 0, 0, &tv0);
    ok_sel = (sel_pre == 0 && sel_n == 1 &&
              (rset[b / 64] & (1UL << (b % 64))) != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ux sel pre=");
    w25_ln_u32(&ln, (unsigned long)(sel_pre < 0 ? 0 : sel_pre));
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, (unsigned long)(sel_n < 0 ? 0 : sel_n));
    w25_ln_str(&ln, " fd=");
    w25_ln_u32(&ln, (unsigned long)b);
    w25_ln_str(&ln, " rdy=");
    w25_ln_u32(&ln, (unsigned long)ok_sel);
    w25_ln_flush(&ln);
    if (!ok_sel || rn != 9) {
        w25_mark("veridian-ldd guest: w25ux sel fail\n");
        park();
    }
    rc = ux_full_read(b, rbuf, 9);
    ok_a2b = (rc == 9 && ux_bytes_eq(rbuf, "W25UX-A2B", 9));
    w25_ln_str(&ln, "veridian-ldd guest: w25ux a2b w=");
    w25_ln_u32(&ln, 9);
    w25_ln_str(&ln, " r=");
    w25_ln_u32(&ln, (unsigned long)(rc < 0 ? 0 : rc));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_a2b);
    w25_ln_flush(&ln);
    if (!ok_a2b) {
        w25_mark("veridian-ldd guest: w25ux a2b fail\n");
        park();
    }

    /* pol + b2a: the return direction, poll-witnessed. The a end
     * reads empty pre-write, the b->a write flips POLLIN. */
    wbuf[6] = 'B'; wbuf[7] = '2'; wbuf[8] = 'A';
    pfd.fd = a;
    pfd.events = W25_POLLIN;
    pfd.revents = 0;
    pol_pre = w25_poll(&pfd, 1, 0);
    rn = w25_write(b, wbuf, 9);
    pfd.revents = 0;
    pol_n = w25_poll(&pfd, 1, 0);
    pol_ev = (pfd.revents & W25_POLLIN) != 0;
    ok_pol = (pol_pre == 0 && pol_n == 1 && pol_ev);
    w25_ln_str(&ln, "veridian-ldd guest: w25ux pol pre=");
    w25_ln_u32(&ln, (unsigned long)(pol_pre < 0 ? 0 : pol_pre));
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, (unsigned long)(pol_n < 0 ? 0 : pol_n));
    w25_ln_str(&ln, " ev=");
    w25_ln_u32(&ln, (unsigned long)pol_ev);
    w25_ln_flush(&ln);
    if (!ok_pol || rn != 9) {
        w25_mark("veridian-ldd guest: w25ux pol fail\n");
        park();
    }
    rc = ux_full_read(a, rbuf, 9);
    ok_b2a = (rc == 9 && ux_bytes_eq(rbuf, "W25UX-B2A", 9));
    w25_ln_str(&ln, "veridian-ldd guest: w25ux b2a w=");
    w25_ln_u32(&ln, 9);
    w25_ln_str(&ln, " r=");
    w25_ln_u32(&ln, (unsigned long)(rc < 0 ? 0 : rc));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_b2a);
    w25_ln_flush(&ln);
    if (!ok_b2a) {
        w25_mark("veridian-ldd guest: w25ux b2a fail\n");
        park();
    }

    /* scs/scr/off: SCM_RIGHTS. ostype reads "Linux\n"; the
     * sender consumes "Lin" so the shared offset sits at 3,
     * then the fd rides a 1-byte "F" payload a->b. The receiver's
     * fd number is fresh -- the DESCRIPTION is the same, so a
     * 2-byte read on it must continue "ux", not reread "Li". */
    f = (int)w25_open("/proc/sys/kernel/ostype", O_RDONLY, 0);
    if (f < 0) {
        w25_mark("veridian-ldd guest: w25ux scs fail\n");
        park();
    }
    rc = w25_read(f, rbuf, 3);
    rbuf[3] = 0;
    if (rc != 3 || !ux_bytes_eq(rbuf, "Lin", 3)) {
        w25_mark("veridian-ldd guest: w25ux scs fail\n");
        park();
    }

    cm = (struct w25_cmsghdr *)cbuf;
    cm->len = W25_CMSG_LEN4;
    cm->level = W25_SOL_SOCKET;
    cm->type = W25_SCM_RIGHTS;
    *(int *)(cbuf + W25_CMSG_HDR) = f;
    iov_s.base = (void *)"F";
    iov_s.len = 1;
    msg_s.name = 0;
    msg_s.namelen = 0;
    msg_s.iov = &iov_s;
    msg_s.iovlen = 1;
    msg_s.control = cbuf;
    msg_s.controllen = W25_CMSG_SPACE4;
    msg_s.flags = 0;
    rc = w25_sendmsg(a, &msg_s, 0);
    ok_scs = (rc == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25ux scs rc=");
    w25_ln_u32(&ln, (unsigned long)(rc < 0 ? 0 : rc));
    w25_ln_str(&ln, " f=");
    w25_ln_u32(&ln, (unsigned long)(f < 0 ? 0 : f));
    w25_ln_flush(&ln);
    if (!ok_scs) {
        w25_mark("veridian-ldd guest: w25ux scs fail\n");
        park();
    }

    iov_r.base = rbuf;
    iov_r.len = 8;
    msg_r.name = 0;
    msg_r.namelen = 0;
    msg_r.iov = &iov_r;
    msg_r.iovlen = 1;
    msg_r.control = rctl;
    msg_r.controllen = sizeof(rctl);
    msg_r.flags = 0;
    rc = w25_recvmsg(b, &msg_r, 0);
    cm = (struct w25_cmsghdr *)rctl;
    g = -1;
    cmsg_ok = 0;
    if (rc > 0 && cm->level == W25_SOL_SOCKET &&
        cm->type == W25_SCM_RIGHTS && cm->len >= W25_CMSG_LEN4) {
        g = *(int *)(rctl + W25_CMSG_HDR);
        cmsg_ok = 1;
    }
    ok_scr = (rc == 1 && rbuf[0] == 'F' && cmsg_ok && g >= 0 &&
              g != f);
    w25_ln_str(&ln, "veridian-ldd guest: w25ux scr rc=");
    w25_ln_u32(&ln, (unsigned long)(rc < 0 ? 0 : rc));
    w25_ln_str(&ln, " g=");
    w25_ln_u32(&ln, (unsigned long)(g < 0 ? 0 : g));
    w25_ln_str(&ln, " cmsg=");
    w25_ln_u32(&ln, (unsigned long)cmsg_ok);
    w25_ln_flush(&ln);
    if (!ok_scr) {
        w25_mark("veridian-ldd guest: w25ux scr fail\n");
        park();
    }

    rc = ux_full_read(g, rbuf, 2);
    rbuf[2] = 0;
    ok_off = (rc == 2 && ux_bytes_eq(rbuf, "ux", 2));
    w25_ln_str(&ln, "veridian-ldd guest: w25ux off pre=Lin dat=");
    w25_ln_str(&ln, rbuf);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_off);
    w25_ln_flush(&ln);
    if (!ok_off) {
        w25_mark("veridian-ldd guest: w25ux off fail\n");
        park();
    }

    w25_close(f);
    w25_close(g);
    w25_close(a);
    w25_close(b);

    w25_ln_str(&ln, "veridian-ldd guest: w25ux all sp=");
    w25_ln_u32(&ln, (unsigned long)ok_sp);
    w25_ln_str(&ln, " sel=");
    w25_ln_u32(&ln, (unsigned long)ok_sel);
    w25_ln_str(&ln, " a2b=");
    w25_ln_u32(&ln, (unsigned long)ok_a2b);
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, (unsigned long)ok_pol);
    w25_ln_str(&ln, " b2a=");
    w25_ln_u32(&ln, (unsigned long)ok_b2a);
    w25_ln_str(&ln, " scs=");
    w25_ln_u32(&ln, (unsigned long)ok_scs);
    w25_ln_str(&ln, " scr=");
    w25_ln_u32(&ln, (unsigned long)ok_scr);
    w25_ln_str(&ln, " off=");
    w25_ln_u32(&ln, (unsigned long)ok_off);
    w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init is
 * required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
