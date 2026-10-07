/* w25-aio-init -- the guest-side Linux AIO (libaio-era async
 * I/O) end-to-end driver for the w25-aio lane. Runs as /init
 * inside the packed cpio (the w25-proc/w25-pidfd precedent: a
 * tiny static persona, no busybox), driving the guest kernel's
 * classic AIO door end to end for the first time -- no
 * io_setup / io_destroy / io_submit / io_cancel / io_getevents
 * mark exists anywhere in the tree (grep-verified; the
 * w25-io-uring lane measured the OTHER async-io family -- the
 * ring door, nr 425+ -- and never touched this one).
 *
 * The measured object (x86_64 nr): io_setup 206, io_destroy
 * 207, io_getevents 208, io_submit 209, io_cancel 210 (the
 * brief's nr list permuted the last three; strace decode on
 * the host proved the kernel table) -- raw
 * syscalls over hand-built packed `struct iocb` (64B) and
 * `struct io_event` (32B); io_submit takes an array of iocb
 * POINTERS, the classic ABI quirk. Every verdict was
 * host-probed on 6.8.0-1061-aws under `sudo unshare -Urn`
 * BEFORE the guest run (kernel/logs/w25-aio/host-probe.log);
 * the wire carries each rc verbatim.
 *
 * The persona drives:
 *   ini: pid=1 ppid=0 identity.
 *   stp: io_setup(8) + io_setup(4) -> two live, distinct
 *     nonzero ctxs.
 *   edg: the setup/destroy edge doors -- io_setup(0) ->
 *     -EINVAL, io_setup(NULL ctxp) -> -EFAULT, io_setup(1<<30)
 *     -> -EINVAL (over the aio-max-nr ceiling, and the ctxp
 *     stays unwritten -- a nonzero ctx IN is itself -EINVAL),
 *     io_destroy(garbage ctx) ->
 *     -EINVAL.
 *   sub: one IOCB_CMD_PREAD on the packed probe file -> submit
 *     rc 1, getevents reaps 1 event: data byte-exact, obj ==
 *     &iocb, res == 26 == an independent pread(), bytes
 *     memcmp-equal.
 *   bat: a 4-iocb batch [PREAD@6, PREADV@0, PWRITEV@0,
 *     PWRITE@8] -> rc 4, four events res 8/8/8/8, the two
 *     writes land byte-exact (verified by a plain pread of
 *     wfd). Then a 12-iocb over-capacity submit (the ctx asked
 *     8) -> rc 12 and all twelve events reap (the completion
 *     ring isn't bounded by the setup nr).
 *   cnc: io_cancel doors -- a pending IOCB_CMD_POLL on an
 *     unread pipe cancels -EINPROGRESS (the cancel is
 *     initiated async) and the event lands res=0 via a later
 *     getevents; cancel on a completed iocb -> -EINVAL, on a
 *     never-submitted iocb -> -EINVAL, NULL iocb -> -EFAULT,
 *     NULL result -> -EINVAL, garbage ctx -> -EINVAL.
 *   ein: EINVAL arg doors on the valid ctx -- submit nr -1,
 *     submit nr 0 answers rc 0, opcode 0xff -> -EINVAL,
 *     IOCB_CMD_NOOP -> -EINVAL (the enum name exists; the
 *     submit door refuses it), getevents min>nr / min<0 /
 *     nr<0 all -> -EINVAL.
 *   efd: EFAULT arg doors -- setup unmapped ctxp, submit
 *     unmapped iocb pointer, submit NULL iocbpp, getevents
 *     unmapped events (a staged pending event is required for
 *     the copy fault to trip -- an empty ring answers 0
 *     without touching the pointer), getevents unmapped ts.
 *   ect: the context's mm scope -- every door on a garbage ctx
 *     answers -EINVAL, and a forked child's io_getevents /
 *     io_submit / io_cancel / io_destroy on the parent's ctx
 *     ALL answer -EINVAL (the child has no ioctx table); the
 *     parent's ctx survives untouched. The child never emits.
 *   etm: the empty/timeout wait contract -- getevents(0,0,ts0),
 *     (0,1,ts50), (1,1,ts0) on an empty ring all return 0; a
 *     pending POLL iocb reaps 0, then a forked child's pipe
 *     write wakes a (1,1) wait -> rc 1, res=POLLIN|POLLRDNORM.
 *     The child writes the pipe, never the wire.
 *   efa: file/fd refusal classes -- PREAD on fd 0x7777 and
 *     PWRITE on an O_RDONLY fd refuse -EBADF at the SUBMIT
 *     door (no event posts); PREAD on an unmapped buf submits
 *     1 and the EVENT res carries -EFAULT; PREAD past EOF
 *     submits 1 with res 0; FSYNC/FDSYNC complete res 0.
 *   dst: io_destroy -- a live ctx2 -> 0, a second destroy ->
 *     -EINVAL, every door on the dead ctx -> -EINVAL, the main
 *     ctx's final destroy -> 0.
 *   cnt: the call ledger -- su/ds/sb/cn/ge counts of every
 *     door call the persona placed.
 *   all: the aggregate.
 * A counted `w25ao <stage>` line emits only after the stage's
 * own rc checks; structural aborts print `w25ao fail <stage>`
 * (the fail token sits BEFORE the stage tag, so a fail mark
 * can never alias a stage needle -- and the census arms
 * exclude it anyway). If io_setup refuses the door outright
 * (-ENOSYS/-EOPNOTSUPP) the persona prints `w25ao bnd
 * rc=<neg>` and parks -- the honest bound, never a fabricated
 * pass.
 *
 * Emit order (wire order IS causal order -- the ect/etm
 * children never write COM1):
 *   ini < stp < edg < sub < bat < cnc < ein < efd < ect < etm
 *   < efa < dst < cnt < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-pidfd.
 */
#include "w25-aio-uart.h"

/* iocb aio_data sentinels: byte-exact round-trips are part of
 * the evidence, so each submitter carries a distinct tag. */
#define W25AO_UD_SUB  0xA10A01ULL
#define W25AO_UD_B0   0xA10B01ULL
#define W25AO_UD_B1   0xA10B02ULL
#define W25AO_UD_B2   0xA10B03ULL
#define W25AO_UD_B3   0xA10B04ULL
#define W25AO_UD_OV   0xA10B40ULL
#define W25AO_UD_PL   0xA10C01ULL
#define W25AO_UD_PL2  0xA10D02ULL
#define W25AO_UD_EFT  0xA10E02ULL
#define W25AO_UD_BB   0xA10F02ULL
#define W25AO_UD_EO   0xA10F03ULL
#define W25AO_UD_FS   0xA10F05ULL
#define W25AO_UD_FD   0xA10F06ULL

/* Poll revents the host measured for a readable pipe:
 * POLLIN | POLLRDNORM. */
#define W25AO_POLL_RD  0x41

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25xz` prefix so a garbled byte can never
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

/* Signed decimal for the errno read-outs: the -EINVAL / -EBADF
 * returns ARE the evidence, so they print verbatim. */
static void ao_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* An AIO-door refusal is the honest bound: print the verbatim
 * rc under the `bnd` mark and park -- the lane records the
 * refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25ao bnd rc=");
    ao_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

static void iocb_init(struct w25ao_iocb *b, unsigned short op,
                      int fd, unsigned long buf, unsigned long nb,
                      long long off, unsigned long long data)
{
    w25ao_memset(b, 0, sizeof(*b));
    b->aio_lio_opcode = op;
    b->aio_fildes = (unsigned int)fd;
    b->aio_buf = buf;
    b->aio_nbytes = nb;
    b->aio_offset = off;
    b->aio_data = data;
}

/* Reap a child with a bounded wait -- the probe children only
 * run a handful of syscalls, so the WNOHANG loop returns in the
 * first iterations; if a defect ever wedges one, kill it rather
 * than hang the run. */
static int reap_kid(long kid, int *st)
{
    int tries;
    for (tries = 0; tries < 40; tries++) {
        long w = w25_wait4(kid, st, WNOHANG);
        if (w == kid)
            return 1;
        w25_nanosleep(0, 50000000);
    }
    w25ao_kill((int)kid, 9);
    return w25_wait4(kid, st, 0) == kid;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25ao_iocb cb, cb2, cbx[4], ov[12], pol;
    static struct w25ao_iocb *lst[16];
    static struct w25ao_io_event ev[16];
    static unsigned char rbuf[64], vbuf[64], wpay[16], bbuf[64];
    static struct w25ao_iovec iovr, iovw;
    struct w25_timespec ts0, ts50, ts60;
    unsigned long ctx, ctx2, dead;
    long r, r2, r3, fd, wfd, pr, kid;
    long s_z, s_nl, s_hg, s_bd;
    long sub_s, sub_ge;
    long b_s, b_ge, ov_s, ov_g;
    long c_ps, c_cc, c_ge, c_dn, c_nv, c_nl, c_nr, c_bc;
    long n_ng, n_z, n_op, n_np, n_mn, n_mi, n_nr;
    long f_se, f_ui, f_ub, f_ue, f_ut, f_sf, f_dr;
    long e_sb, e_gb, e_cb, e_db;
    long m_e0, m_e1, m_e2, m_ps, m_p0, m_pg;
    long a_bf, a_bg, a_bb, a_br, a_eo, a_er, a_wr, a_fs, a_fr, a_fd;
    long d_d1, d_d2, d_os, d_og, d_oc, d_fn;
    int st, pv, child_ok;
    int i;
    long res, bbres, eores, fsres, fdsres;
    unsigned long n_su = 0, n_ds = 0, n_sb = 0, n_cn = 0, n_ge = 0;
    int ok_ini, ok_stp, ok_edg, ok_sub, ok_bat, ok_cnc, ok_ein,
        ok_efd, ok_ect, ok_etm, ok_efa, ok_dst, ok_cnt, ok_all;
    int pp[2], pp2[2];

    ts0.tv_sec = 0;
    ts0.tv_nsec = 0;
    ts50.tv_sec = 0;
    ts50.tv_nsec = 50000000;
    ts60.tv_sec = 60;
    ts60.tv_nsec = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_flush(&ln);

    /* stp: mint two contexts. io_setup insists *ctxp == 0 on
     * entry (a nonzero ctx in is itself -EINVAL), so the ctxs
     * start zeroed. */
    ctx = 0;
    r = w25ao_io_setup(8, &ctx);
    n_su++;
    if (r < 0) {
        if (r == -W25AO_ENOSYS || r == -W25AO_EOPNOTSUPP)
            bound_and_park(&ln, r);
        w25_mark("veridian-ldd guest: w25ao fail stp\n");
        park();
    }
    ctx2 = 0;
    r2 = w25ao_io_setup(4, &ctx2);
    n_su++;
    ok_stp = r == 0 && ctx != 0 &&
             r2 == 0 && ctx2 != 0 && ctx2 != ctx;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao stp s=");
    ao_ln_long(&ln, r);
    w25_ln_str(&ln, " s2=");
    ao_ln_long(&ln, r2);
    w25_ln_str(&ln, " c1=");
    w25_ln_u32(&ln, ctx != 0);
    w25_ln_str(&ln, " c2=");
    w25_ln_u32(&ln, ctx2 != 0);
    w25_ln_str(&ln, " neq=");
    w25_ln_u32(&ln, ctx2 != ctx);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_stp);
    w25_ln_flush(&ln);
    if (!ok_stp) {
        w25_mark("veridian-ldd guest: w25ao fail stp\n");
        park();
    }

    /* edg: the setup/destroy edge doors. Every refused setup
     * leaves the ctxp zeroed. */
    dead = 0;
    s_z = w25ao_io_setup(0, &dead);
    n_su++;
    s_nl = w25ao_io_setup(8, (unsigned long *)0);
    n_su++;
    {
        unsigned long huge_ctx = 0;
        s_hg = w25ao_io_setup(1u << 30, &huge_ctx);
        n_su++;
        r3 = huge_ctx == 0; /* refused huge setup wrote? */
    }
    s_bd = w25ao_io_destroy(0xDEADBEEFUL);
    n_ds++;
    ok_edg = s_z == -W25AO_EINVAL && s_nl == -W25AO_EFAULT &&
             s_hg == -W25AO_EINVAL && r3 == 1 &&
             s_bd == -W25AO_EINVAL && dead == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao edg z=");
    ao_ln_long(&ln, s_z);
    w25_ln_str(&ln, " nl=");
    ao_ln_long(&ln, s_nl);
    w25_ln_str(&ln, " hg=");
    ao_ln_long(&ln, s_hg);
    w25_ln_str(&ln, " hk=");
    w25_ln_u32(&ln, (unsigned long)r3);
    w25_ln_str(&ln, " dk=");
    w25_ln_u32(&ln, dead == 0);
    w25_ln_str(&ln, " bd=");
    ao_ln_long(&ln, s_bd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_edg);
    w25_ln_flush(&ln);

    /* sub: one PREAD on the packed probe file. */
    fd = w25_open("/aoprobe/data.txt", O_RDONLY, 0);
    if (fd < 0) {
        w25_mark("veridian-ldd guest: w25ao fail sub\n");
        park();
    }
    w25ao_memset(rbuf, 0, sizeof(rbuf));
    iocb_init(&cb, W25AO_CMD_PREAD, (int)fd, (unsigned long)rbuf,
              26, 0, W25AO_UD_SUB);
    lst[0] = &cb;
    sub_s = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    sub_ge = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    res = ev[0].res;
    w25ao_memset(vbuf, 0, sizeof(vbuf));
    pr = w25ao_pread64((int)fd, vbuf, 26, 0);
    ok_sub = sub_s == 1 && sub_ge == 1 && res == 26 && res == pr &&
             ev[0].data == W25AO_UD_SUB &&
             ev[0].obj == (unsigned long)&cb &&
             w25ao_memcmp(rbuf, vbuf, 26) == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao sub s=");
    ao_ln_long(&ln, sub_s);
    w25_ln_str(&ln, " ge=");
    ao_ln_long(&ln, sub_ge);
    w25_ln_str(&ln, " res=");
    ao_ln_long(&ln, res);
    w25_ln_str(&ln, " pr=");
    ao_ln_long(&ln, pr);
    w25_ln_str(&ln, " ud=");
    w25_ln_u32(&ln, ev[0].data == W25AO_UD_SUB);
    w25_ln_str(&ln, " ob=");
    w25_ln_u32(&ln, ev[0].obj == (unsigned long)&cb);
    w25_ln_str(&ln, " ver=");
    w25_ln_u32(&ln, res == pr && w25ao_memcmp(rbuf, vbuf, 26) == 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_sub);
    w25_ln_flush(&ln);
    if (!ok_sub) {
        w25_mark("veridian-ldd guest: w25ao fail sub\n");
        park();
    }

    /* bat: [PREAD@6, PREADV@0, PWRITEV@0, PWRITE@8] -> rc 4,
     * res 8/8/8/8, both writes land (wpay wpay back on wfd).
     * Then the 12-iocb over-capacity submit -> rc 12, all
     * reaped. */
    wfd = w25_open("/aow/data.bin", O_RDWR | W25AO_O_CREAT |
                   W25AO_O_TRUNC, 0600);
    if (wfd < 0) {
        w25_mark("veridian-ldd guest: w25ao fail bat\n");
        park();
    }
    wpay[0] = 'W'; wpay[1] = 'R'; wpay[2] = 'T'; wpay[3] = '!';
    wpay[4] = 'o'; wpay[5] = 'k'; wpay[6] = '7'; wpay[7] = '7';
    iovr.iov_base = vbuf;
    iovr.iov_len = 8;
    iovw.iov_base = wpay;
    iovw.iov_len = 8;
    w25ao_memset(bbuf, 0, sizeof(bbuf));
    w25ao_memset(vbuf, 0, sizeof(vbuf));
    iocb_init(&cbx[0], W25AO_CMD_PREAD, (int)fd,
              (unsigned long)bbuf, 8, 6, W25AO_UD_B0);
    iocb_init(&cbx[1], W25AO_CMD_PREADV, (int)fd,
              (unsigned long)&iovr, 1, 0, W25AO_UD_B1);
    iocb_init(&cbx[2], W25AO_CMD_PWRITEV, (int)wfd,
              (unsigned long)&iovw, 1, 0, W25AO_UD_B2);
    iocb_init(&cbx[3], W25AO_CMD_PWRITE, (int)wfd,
              (unsigned long)wpay, 8, 8, W25AO_UD_B3);
    for (i = 0; i < 4; i++)
        lst[i] = &cbx[i];
    b_s = w25ao_io_submit(ctx, 4, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    b_ge = w25ao_io_getevents(ctx, 4, 4, ev, &ts60);
    n_ge++;
    {
        long r0 = -1, r1 = -1, r2b = -1, r3b = -1;
        int b_pw;
        for (i = 0; i < 4 && i < (int)b_ge; i++) {
            if (ev[i].data == W25AO_UD_B0) r0 = ev[i].res;
            if (ev[i].data == W25AO_UD_B1) r1 = ev[i].res;
            if (ev[i].data == W25AO_UD_B2) r2b = ev[i].res;
            if (ev[i].data == W25AO_UD_B3) r3b = ev[i].res;
        }
        w25ao_memset(vbuf, 0, sizeof(vbuf));
        pr = w25ao_pread64((int)wfd, vbuf, 16, 0);
        b_pw = pr == 16 && w25ao_memcmp(vbuf, wpay, 8) == 0 &&
               w25ao_memcmp(vbuf + 8, wpay, 8) == 0;
        for (i = 0; i < 12; i++) {
            iocb_init(&ov[i], W25AO_CMD_PREAD, (int)fd,
                      (unsigned long)bbuf, 1, 0, W25AO_UD_OV + i);
            lst[i] = &ov[i];
        }
        ov_s = w25ao_io_submit(ctx, 12, lst);
        n_sb++;
        w25ao_memset(ev, 0, sizeof(ev));
        ov_g = w25ao_io_getevents(ctx, 12, 12, ev, &ts60);
        n_ge++;
        {
            int ores = 1;
            for (i = 0; i < 12 && i < (int)ov_g; i++)
                if (ev[i].res != 1)
                    ores = 0;
            ok_bat = b_s == 4 && b_ge == 4 && r0 == 8 && r1 == 8 &&
                     r2b == 8 && r3b == 8 && b_pw &&
                     ov_s == 12 && ov_g == 12 && ores;
            w25_ln_str(&ln, "veridian-ldd guest: w25ao bat s=");
            ao_ln_long(&ln, b_s);
            w25_ln_str(&ln, " ge=");
            ao_ln_long(&ln, b_ge);
            w25_ln_str(&ln, " r0=");
            ao_ln_long(&ln, r0);
            w25_ln_str(&ln, " r1=");
            ao_ln_long(&ln, r1);
            w25_ln_str(&ln, " r2=");
            ao_ln_long(&ln, r2b);
            w25_ln_str(&ln, " r3=");
            ao_ln_long(&ln, r3b);
            w25_ln_str(&ln, " pw=");
            w25_ln_u32(&ln, (unsigned long)b_pw);
            w25_ln_str(&ln, " ov=");
            ao_ln_long(&ln, ov_s);
            w25_ln_str(&ln, " og=");
            ao_ln_long(&ln, ov_g);
            w25_ln_str(&ln, " ok=");
            w25_ln_u32(&ln, (unsigned long)ok_bat);
            w25_ln_flush(&ln);
        }
    }
    if (!ok_bat) {
        w25_mark("veridian-ldd guest: w25ao fail bat\n");
        park();
    }

    /* cnc: cancel doors. */
    if (w25_pipe(pp) < 0) {
        w25_mark("veridian-ldd guest: w25ao fail cnc\n");
        park();
    }
    w25ao_memset(&pol, 0, sizeof(pol));
    pol.aio_lio_opcode = W25AO_CMD_POLL;
    pol.aio_fildes = (unsigned int)pp[0];
    pol.aio_buf = W25AO_POLLIN;
    pol.aio_data = W25AO_UD_PL;
    lst[0] = &pol;
    c_ps = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    c_cc = w25ao_io_cancel(ctx, &pol, &ev[0]);
    n_cn++;
    w25ao_memset(ev, 0, sizeof(ev));
    c_ge = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    res = ev[0].res;
    c_dn = w25ao_io_cancel(ctx, &cb, &ev[0]);
    n_cn++;
    c_nv = w25ao_io_cancel(ctx, &cb2, &ev[0]);
    n_cn++;
    c_nl = w25ao_io_cancel(ctx, (struct w25ao_iocb *)0, &ev[0]);
    n_cn++;
    c_nr = w25ao_io_cancel(ctx, &cb, (struct w25ao_io_event *)0);
    n_cn++;
    c_bc = w25ao_io_cancel(0xDEADBEEFUL, &cb, &ev[0]);
    n_cn++;
    ok_cnc = c_ps == 1 && c_cc == -W25AO_EINPROGRESS &&
             c_ge == 1 && res == 0 && ev[0].data == W25AO_UD_PL &&
             c_dn == -W25AO_EINVAL && c_nv == -W25AO_EINVAL &&
             c_nl == -W25AO_EFAULT && c_nr == -W25AO_EINVAL &&
             c_bc == -W25AO_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao cnc ps=");
    ao_ln_long(&ln, c_ps);
    w25_ln_str(&ln, " cc=");
    ao_ln_long(&ln, c_cc);
    w25_ln_str(&ln, " ge=");
    ao_ln_long(&ln, c_ge);
    w25_ln_str(&ln, " res=");
    ao_ln_long(&ln, res);
    w25_ln_str(&ln, " ud=");
    w25_ln_u32(&ln, ev[0].data == W25AO_UD_PL);
    w25_ln_str(&ln, " dn=");
    ao_ln_long(&ln, c_dn);
    w25_ln_str(&ln, " nv=");
    ao_ln_long(&ln, c_nv);
    w25_ln_str(&ln, " nl=");
    ao_ln_long(&ln, c_nl);
    w25_ln_str(&ln, " nr=");
    ao_ln_long(&ln, c_nr);
    w25_ln_str(&ln, " bc=");
    ao_ln_long(&ln, c_bc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnc);
    w25_ln_flush(&ln);

    /* ein: EINVAL arg doors on the valid ctx. */
    n_ng = w25ao_io_submit(ctx, -1, lst);
    n_sb++;
    n_z = w25ao_io_submit(ctx, 0, (struct w25ao_iocb **)0);
    n_sb++;
    iocb_init(&cb2, 0xff, (int)fd, (unsigned long)rbuf, 8, 0,
              W25AO_UD_EFT);
    lst[0] = &cb2;
    n_op = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    iocb_init(&cb2, W25AO_CMD_NOOP, 0, 0, 0, 0, W25AO_UD_EFT + 1);
    lst[0] = &cb2;
    n_np = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    n_mn = w25ao_io_getevents(ctx, 2, 1, ev, &ts0);
    n_ge++;
    n_mi = w25ao_io_getevents(ctx, -1, 1, ev, &ts0);
    n_ge++;
    n_nr = w25ao_io_getevents(ctx, 0, -1, ev, &ts0);
    n_ge++;
    ok_ein = n_ng == -W25AO_EINVAL && n_z == 0 &&
             n_op == -W25AO_EINVAL && n_np == -W25AO_EINVAL &&
             n_mn == -W25AO_EINVAL && n_mi == -W25AO_EINVAL &&
             n_nr == -W25AO_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao ein ng=");
    ao_ln_long(&ln, n_ng);
    w25_ln_str(&ln, " z=");
    ao_ln_long(&ln, n_z);
    w25_ln_str(&ln, " op=");
    ao_ln_long(&ln, n_op);
    w25_ln_str(&ln, " np=");
    ao_ln_long(&ln, n_np);
    w25_ln_str(&ln, " mn=");
    ao_ln_long(&ln, n_mn);
    w25_ln_str(&ln, " mi=");
    ao_ln_long(&ln, n_mi);
    w25_ln_str(&ln, " nr=");
    ao_ln_long(&ln, n_nr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ein);
    w25_ln_flush(&ln);

    /* efd: EFAULT arg doors. The unmapped-ev fault needs a
     * staged pending event: an empty ring returns 0 without
     * touching the pointer. */
    f_se = w25ao_io_setup(4, (unsigned long *)0xDEAD0000UL);
    n_su++;
    {
        struct w25ao_iocb *badl[1];
        badl[0] = (struct w25ao_iocb *)0xDEAD0000UL;
        f_ui = w25ao_io_submit(ctx, 1, badl);
        n_sb++;
        f_ub = w25ao_io_submit(ctx, 1, (struct w25ao_iocb **)0);
        n_sb++;
    }
    iocb_init(&cb2, W25AO_CMD_PREAD, (int)fd, (unsigned long)rbuf,
              8, 0, W25AO_UD_EFT + 2);
    lst[0] = &cb2;
    f_sf = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    f_ue = w25ao_io_getevents(ctx, 1, 1,
                              (struct w25ao_io_event *)0xDEAD0000UL,
                              &ts60);
    n_ge++;
    w25ao_memset(ev, 0, sizeof(ev));
    f_dr = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    f_ut = w25ao_io_getevents(ctx, 0, 1, ev,
                              (struct w25_timespec *)0xDEAD0000UL);
    n_ge++;
    ok_efd = f_se == -W25AO_EFAULT && f_ui == -W25AO_EFAULT &&
             f_ub == -W25AO_EFAULT && f_ue == -W25AO_EFAULT &&
             f_ut == -W25AO_EFAULT && f_sf == 1 && f_dr == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao efd se=");
    ao_ln_long(&ln, f_se);
    w25_ln_str(&ln, " ui=");
    ao_ln_long(&ln, f_ui);
    w25_ln_str(&ln, " ub=");
    ao_ln_long(&ln, f_ub);
    w25_ln_str(&ln, " ue=");
    ao_ln_long(&ln, f_ue);
    w25_ln_str(&ln, " ut=");
    ao_ln_long(&ln, f_ut);
    w25_ln_str(&ln, " dr=");
    ao_ln_long(&ln, f_dr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_efd);
    w25_ln_flush(&ln);

    /* ect: garbage ctx -> -EINVAL everywhere; a forked child's
     * ops on the parent's ctx ALL -> -EINVAL (no ioctx table
     * crosses fork). The child exits 0x40 + EINVAL count and
     * never writes the wire; pv proves the parent ctx lives. */
    e_sb = w25ao_io_submit(0xDEADBEEFUL, 1, lst);
    n_sb++;
    e_gb = w25ao_io_getevents(0xDEADBEEFUL, 0, 1, ev, &ts0);
    n_ge++;
    e_cb = w25ao_io_cancel(0xDEADBEEFUL, &cb, &ev[0]);
    n_cn++;
    e_db = w25ao_io_destroy(0xDEADBEEFUL);
    n_ds++;
    kid = w25_fork();
    if (kid == 0) {
        int ne = 0;
        struct w25ao_io_event cev;
        struct w25ao_iocb *cl = &cb;
        ne += w25ao_io_getevents(ctx, 0, 1, &cev,
                                 (struct w25_timespec *)0) ==
               -W25AO_EINVAL;
        ne += w25ao_io_submit(ctx, 1, &cl) == -W25AO_EINVAL;
        ne += w25ao_io_cancel(ctx, &cb, &cev) == -W25AO_EINVAL;
        ne += w25ao_io_destroy(ctx) == -W25AO_EINVAL;
        w25_exit_group(0x40 + ne);
    } else if (kid < 0) {
        w25_mark("veridian-ldd guest: w25ao fail ect\n");
        park();
    }
    child_ok = reap_kid(kid, &st) && ((st >> 8) & 0xff) == 0x44;
    pv = w25ao_io_getevents(ctx, 0, 1, ev, &ts0) == 0;
    n_ge++;
    ok_ect = e_sb == -W25AO_EINVAL && e_gb == -W25AO_EINVAL &&
             e_cb == -W25AO_EINVAL && e_db == -W25AO_EINVAL &&
             child_ok && pv;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao ect sb=");
    ao_ln_long(&ln, e_sb);
    w25_ln_str(&ln, " gb=");
    ao_ln_long(&ln, e_gb);
    w25_ln_str(&ln, " cb=");
    ao_ln_long(&ln, e_cb);
    w25_ln_str(&ln, " db=");
    ao_ln_long(&ln, e_db);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)((st >> 8) & 0xff));
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)pv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ect);
    w25_ln_flush(&ln);

    /* etm: the empty/timeout wait contract, then a pipe-write
     * wake through the AIO POLL door. */
    w25ao_memset(ev, 0, sizeof(ev));
    m_e0 = w25ao_io_getevents(ctx, 0, 0, ev, &ts0);
    n_ge++;
    m_e1 = w25ao_io_getevents(ctx, 0, 1, ev, &ts50);
    n_ge++;
    m_e2 = w25ao_io_getevents(ctx, 1, 1, ev, &ts0);
    n_ge++;
    if (w25_pipe(pp2) < 0) {
        w25_mark("veridian-ldd guest: w25ao fail etm\n");
        park();
    }
    w25ao_memset(&pol, 0, sizeof(pol));
    pol.aio_lio_opcode = W25AO_CMD_POLL;
    pol.aio_fildes = (unsigned int)pp2[0];
    pol.aio_buf = W25AO_POLLIN;
    pol.aio_data = W25AO_UD_PL2;
    lst[0] = &pol;
    m_ps = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    m_p0 = w25ao_io_getevents(ctx, 0, 1, ev, &ts0);
    n_ge++;
    kid = w25_fork();
    if (kid == 0) {
        w25_nanosleep(0, 200000000);
        w25_write(pp2[1], "z", 1);
        w25_exit_group(0x40);
    } else if (kid < 0) {
        w25_mark("veridian-ldd guest: w25ao fail etm\n");
        park();
    }
    w25ao_memset(ev, 0, sizeof(ev));
    m_pg = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    res = ev[0].res;
    r = reap_kid(kid, &st);
    ok_etm = m_e0 == 0 && m_e1 == 0 && m_e2 == 0 && m_ps == 1 &&
             m_p0 == 0 && m_pg == 1 && res == W25AO_POLL_RD &&
             ev[0].data == W25AO_UD_PL2 && r;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao etm e0=");
    ao_ln_long(&ln, m_e0);
    w25_ln_str(&ln, " e1=");
    ao_ln_long(&ln, m_e1);
    w25_ln_str(&ln, " e2=");
    ao_ln_long(&ln, m_e2);
    w25_ln_str(&ln, " ps=");
    ao_ln_long(&ln, m_ps);
    w25_ln_str(&ln, " p0=");
    ao_ln_long(&ln, m_p0);
    w25_ln_str(&ln, " pg=");
    ao_ln_long(&ln, m_pg);
    w25_ln_str(&ln, " res=");
    ao_ln_long(&ln, res);
    w25_ln_str(&ln, " ud=");
    w25_ln_u32(&ln, ev[0].data == W25AO_UD_PL2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_etm);
    w25_ln_flush(&ln);

    /* efa: file/fd refusal classes. */
    iocb_init(&cb2, W25AO_CMD_PREAD, 0x7777, (unsigned long)rbuf,
              8, 0, W25AO_UD_BB - 1);
    lst[0] = &cb2;
    a_bf = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    a_bg = w25ao_io_getevents(ctx, 0, 1, ev, &ts0);
    n_ge++;
    iocb_init(&cb2, W25AO_CMD_PREAD, (int)fd, 0xDEAD0000UL, 8, 0,
              W25AO_UD_BB);
    lst[0] = &cb2;
    a_bb = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    a_br = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    bbres = ev[0].res;
    iocb_init(&cb2, W25AO_CMD_PREAD, (int)fd, (unsigned long)rbuf,
              8, 1048576, W25AO_UD_EO);
    lst[0] = &cb2;
    a_eo = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    a_er = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    eores = ev[0].res;
    iocb_init(&cb2, W25AO_CMD_PWRITE, (int)fd, (unsigned long)wpay,
              8, 0, W25AO_UD_BB + 1);
    lst[0] = &cb2;
    a_wr = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    iocb_init(&cb2, W25AO_CMD_FSYNC, (int)wfd, 0, 0, 0,
              W25AO_UD_FS);
    lst[0] = &cb2;
    a_fs = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    a_fr = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    fsres = ev[0].res;
    iocb_init(&cb2, W25AO_CMD_FDSYNC, (int)wfd, 0, 0, 0,
              W25AO_UD_FD);
    lst[0] = &cb2;
    a_fd = w25ao_io_submit(ctx, 1, lst);
    n_sb++;
    w25ao_memset(ev, 0, sizeof(ev));
    r3 = w25ao_io_getevents(ctx, 1, 1, ev, &ts60);
    n_ge++;
    fdsres = ev[0].res;
    ok_efa = a_bf == -W25AO_EBADF && a_bg == 0 &&
             a_bb == 1 && a_br == 1 && bbres == -W25AO_EFAULT &&
             a_eo == 1 && a_er == 1 && eores == 0 &&
             a_wr == -W25AO_EBADF &&
             a_fs == 1 && a_fr == 1 && fsres == 0 &&
             a_fd == 1 && r3 == 1 && fdsres == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao efa bf=");
    ao_ln_long(&ln, a_bf);
    w25_ln_str(&ln, " bg=");
    ao_ln_long(&ln, a_bg);
    w25_ln_str(&ln, " bb=");
    ao_ln_long(&ln, bbres);
    w25_ln_str(&ln, " eo=");
    ao_ln_long(&ln, eores);
    w25_ln_str(&ln, " wr=");
    ao_ln_long(&ln, a_wr);
    w25_ln_str(&ln, " fs=");
    ao_ln_long(&ln, fsres);
    w25_ln_str(&ln, " fd=");
    ao_ln_long(&ln, fdsres);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_efa);
    w25_ln_flush(&ln);

    /* dst: destroy -- live -> 0, double -> -EINVAL, every door
     * on the dead ctx -> -EINVAL, final main-ctx destroy -> 0. */
    d_d1 = w25ao_io_destroy(ctx2);
    n_ds++;
    d_d2 = w25ao_io_destroy(ctx2);
    n_ds++;
    d_os = w25ao_io_submit(ctx2, 1, lst);
    n_sb++;
    d_og = w25ao_io_getevents(ctx2, 0, 1, ev, &ts0);
    n_ge++;
    d_oc = w25ao_io_cancel(ctx2, &cb, &ev[0]);
    n_cn++;
    d_fn = w25ao_io_destroy(ctx);
    n_ds++;
    ok_dst = d_d1 == 0 && d_d2 == -W25AO_EINVAL &&
             d_os == -W25AO_EINVAL && d_og == -W25AO_EINVAL &&
             d_oc == -W25AO_EINVAL && d_fn == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao dst d1=");
    ao_ln_long(&ln, d_d1);
    w25_ln_str(&ln, " d2=");
    ao_ln_long(&ln, d_d2);
    w25_ln_str(&ln, " os=");
    ao_ln_long(&ln, d_os);
    w25_ln_str(&ln, " og=");
    ao_ln_long(&ln, d_og);
    w25_ln_str(&ln, " oc=");
    ao_ln_long(&ln, d_oc);
    w25_ln_str(&ln, " fn=");
    ao_ln_long(&ln, d_fn);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_dst);
    w25_ln_flush(&ln);

    /* cnt: the call ledger -- su/ds/sb/cn/ge counts of every
     * door call the persona placed. */
    ok_cnt = n_su > 0 && n_ds > 0 && n_sb > 0 && n_cn > 0 &&
             n_ge > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao cnt su=");
    w25_ln_u32(&ln, n_su);
    w25_ln_str(&ln, " ds=");
    w25_ln_u32(&ln, n_ds);
    w25_ln_str(&ln, " sb=");
    w25_ln_u32(&ln, n_sb);
    w25_ln_str(&ln, " cn=");
    w25_ln_u32(&ln, n_cn);
    w25_ln_str(&ln, " ge=");
    w25_ln_u32(&ln, n_ge);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_flush(&ln);

    ok_all = ok_ini && ok_stp && ok_edg && ok_sub && ok_bat &&
             ok_cnc && ok_ein && ok_efd && ok_ect && ok_etm &&
             ok_efa && ok_dst && ok_cnt;
    w25_ln_str(&ln, "veridian-ldd guest: w25ao all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " stp=");
    w25_ln_u32(&ln, (unsigned long)ok_stp);
    w25_ln_str(&ln, " edg=");
    w25_ln_u32(&ln, (unsigned long)ok_edg);
    w25_ln_str(&ln, " sub=");
    w25_ln_u32(&ln, (unsigned long)ok_sub);
    w25_ln_str(&ln, " bat=");
    w25_ln_u32(&ln, (unsigned long)ok_bat);
    w25_ln_str(&ln, " cnc=");
    w25_ln_u32(&ln, (unsigned long)ok_cnc);
    w25_ln_str(&ln, " ein=");
    w25_ln_u32(&ln, (unsigned long)ok_ein);
    w25_ln_str(&ln, " efd=");
    w25_ln_u32(&ln, (unsigned long)ok_efd);
    w25_ln_str(&ln, " ect=");
    w25_ln_u32(&ln, (unsigned long)ok_ect);
    w25_ln_str(&ln, " etm=");
    w25_ln_u32(&ln, (unsigned long)ok_etm);
    w25_ln_str(&ln, " efa=");
    w25_ln_u32(&ln, (unsigned long)ok_efa);
    w25_ln_str(&ln, " dst=");
    w25_ln_u32(&ln, (unsigned long)ok_dst);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_all);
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
