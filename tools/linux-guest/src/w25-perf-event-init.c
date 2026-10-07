/* w25-perf-event-init -- the guest-side perf_event_open(2)
 * driver for the w25-perf-event lane. Runs as /init inside
 * the packed cpio (the w25 family precedent: a tiny static
 * -nostdlib persona, no busybox). perf_event_open (syscall
 * nr 298) is never called anywhere in the corpus -- no
 * persona ever opened a perf fd, so the whole perf file
 * contract sat unmeasured: the attr taxonomy (size bounds,
 * unknown type, invalid flags, pid/cpu pairs, group_fd
 * doors, the out-of-table SW config), the descriptor verbs
 * (IOC_ID / bogus ioctl / ENABLE / DISABLE / RESET), the
 * read shapes ({value,time_enabled,time_running,id} = 32
 * bytes under read_format 0x7; {nr, values} group shape
 * under GROUP|ID), the CLOEXEC descriptor flag, and the
 * metadata mmap page. The chain:
 *
 *   ini   pid/ppid identity + par= the kernel's
 *         perf_event_paranoid sysctl read verbatim through
 *         the /proc the hush mounted.
 *   szl   attr.size=8 (< PERF_ATTR_SIZE_VER0=64) -> -E2BIG:
 *         the err_size path answers one errno for both
 *         bounds -- the man page's -EINVAL-for-small claim
 *         is not what the kernel does.
 *   szb   attr.size=4224 (> PAGE_SIZE) -> -E2BIG.
 *   typ   attr.type=0xdeadbeef (no PMU in the idr) ->
 *         -ENOENT.
 *   flg   flags=0x10 outside PERF_FLAG_ALL -> -EINVAL.
 *   pcc   pid=-1 cpu=-1 -> -EINVAL (the all-pids-all-cpus
 *         hole).
 *   cpb   pid=-1 cpu=1024 -> -EINVAL (cpu >= nr_cpu_ids).
 *   gfb   group_fd=9999 -> -EBADF.
 *   gnp   group_fd=an open /dev/null fd -> -EBADF (the
 *         is_perf_file check answers the same errno).
 *   swn   PERF_TYPE_SOFTWARE config=0xdeadbeef -> -ENOENT.
 *   opn   SW CPU_CLOCK, disabled=1, read_format=0x7 ->
 *         fd>=3, the live counting descriptor.
 *   idr   ioctl(fd, PERF_EVENT_IOC_ID) -> 0 with a nonzero
 *         event id (read_format carries PERF_FORMAT_ID).
 *   ioc   ioctl(fd, 0x2460) -> -ENOTTY.
 *   cex   open with flags=PERF_FLAG_FD_CLOEXEC -> fd>=0 and
 *         F_GETFD & FD_CLOEXEC == 1.
 *   ena   IOC_ENABLE -> 0; a busy window then one 32-byte
 *         read: v1= the task cpu-clock count, >0.
 *   dis   IOC_DISABLE -> 0; fz= proves the frozen contract:
 *         two reads across a second busy window return the
 *         identical value.
 *   rst   IOC_RESET -> 0; zv= the post-reset read value, 0.
 *   grp   group semantics: a leader opened GROUP|ID plus
 *         one child opened on group_fd=leader; read on the
 *         leader -> 40 bytes, nr=2.
 *   mmp   mmap(9 pages) on the main fd -> mp=1 the mapping
 *         landed, doff=4096 data_offset, dsz=32768
 *         data_size, ver=0 the metadata version, mun= the
 *         munmap rc.
 *   cls   close(main fd) -> 0.
 *   cnt   the leg ledger: pe= parent perf_event_open calls,
 *         ioc= ioctl calls, rd= read calls.
 *   all   aggregate; park.
 *
 * The honest bound: every wire rc is the syscall's own
 * return plus state the persona read back itself (the
 * frozen disabled-window identity, the metadata page
 * fields, the F_GETFD flag bit). Any failure to mint a
 * stage's own verdict emits `w25pe fail <stage>` verbatim
 * and parks -- `fail` sits between the prefix and the
 * stage name so no census needle can alias it (zero
 * exclusion guards by construction). Wire order is the
 * causal order (the taxonomy refusals run before any live
 * descriptor exists; the enable/disable/reset sequence is
 * the descriptor's own lifecycle):
 *
 *   ini < szl < szb < typ < flg < pcc < cpb < gfb < gnp
 *   < swn < opn < idr < ioc < cex < ena < dis < rst < grp
 *   < mmp < cls < cnt < all
 *
 * Every rc verdict was host-probed on 6.8.0-1061-aws under
 * sudo -n BEFORE the guest run with a -nostdlib probe
 * (kernel/logs/w25-perf-event/host-probe.log; the host's
 * kernel.perf_event_paranoid=4 is a Debian-class sysctl
 * that CAP_SYS_ADMIN bypasses -- the guest persona runs
 * pid-1 root under the same capability, so the parity is
 * honest). The dispatch was re-verified against
 * kernel/events/core.c on both sides (6.8.0-1061-aws host
 * and the Alpine 6.6.14-0-virt payload whose vmlinux
 * carries sys_perf_event_open): the E2BIG single-errno
 * err_size path, the ENOENT idr miss for unknown types and
 * out-of-table SW configs, the pid/cpu EINVAL pairs, the
 * EBADF group_fd doors, the ENOTTY unknown-ioctl fall-
 * through, the frozen disabled count, the 40-byte GROUP|ID
 * leader read, and the metadata page layout are version-
 * stable uapi semantics.
 *
 * Single-writer COM1 discipline: one process emits every
 * mark after its own rc check; -nostdlib static binary,
 * the w25 family payload budget.
 */
#include "w25-perf-event-uart.h"

/* The attr image the persona arms -- a flat 64-byte V0
 * slot: [0]=type|size<<32, [1]=config, [4]=read_format,
 * [5]=bitfield(disabled=bit0). */
static unsigned long w25pe_attr[8];

static void w25pe_mk(unsigned long type, unsigned long cfg,
                     unsigned long size, unsigned long rf,
                     unsigned long dis)
{
    int i;
    for (i = 0; i < 8; i++)
        w25pe_attr[i] = 0;
    w25pe_attr[0] = type | (size << 32);
    w25pe_attr[1] = cfg;
    w25pe_attr[4] = rf;
    w25pe_attr[5] = dis;
}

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
    w25_ln_str(ln, "veridian-ldd guest: w25pe fail ");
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

/* A deterministic busy window the counter stage measures
 * -- the volatile counter keeps -Os from folding it. */
static void w25pe_spin(unsigned long n)
{
    volatile unsigned long i;
    for (i = 0; i < n; i++)
        ;
}

void w25_main(void)
{
    static struct w25_ln ln;
    long r, fd = -1, nfd = -1, cfd = -1, gl = -1, gc = -1;
    long id = -1, v1 = 0, v2 = 0, v3 = 1, v4 = 1;
    long map = -1, doff = -1, dsz = -1, ver = -1, mun = -1;
    long par = -1, cx = -1, gnr = -1;
    long pb[8];
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_szl, v_szb, v_typ, v_flg, v_pcc, v_cpb;
    int v_gfb, v_gnp, v_swn, v_opn, v_idr, v_ioc, v_cex;
    int v_ena, v_dis, v_rst, v_grp, v_mmp, v_cls, v_cnt;
    unsigned long n_pe = 0, n_ioc = 0, n_rd = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity + the kernel's perf paranoid
     * sysctl verbatim (proc is already mounted). The
     * persona is pid-1 root: CAP_SYS_ADMIN bypasses every
     * paranoid level on either kernel, so the value is
     * datum, not gate. */
    {
        long pfd = w25_open("/proc/sys/kernel/perf_event_paranoid",
                            0, 0);
        if (pfd >= 0) {
            char pb2[16];
            long n = w25_read((int)pfd, pb2, sizeof(pb2) - 1);
            if (n > 0) {
                int i2 = 0;
                long acc = 0, sgn = 1;
                if (pb2[0] == '-') {
                    sgn = -1;
                    i2 = 1;
                }
                for (; i2 < n; i2++) {
                    if (pb2[i2] < '0' || pb2[i2] > '9')
                        break;
                    acc = acc * 10 + (pb2[i2] - '0');
                }
                par = acc * sgn;
            }
            w25_close((int)pfd);
        }
    }
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " par=");
    w25pe_i64(&ln, par);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* szl -- attr.size 8, below PERF_ATTR_SIZE_VER0 64:
     * the err_size path answers -E2BIG for the UNDER bound
     * too (single errno, both directions). */
    w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_CPU_CLOCK, 8, 0, 0);
    r = w25pe_pe(w25pe_attr, 0, -1, -1, 0);
    n_pe++;
    v_szl = (r == -W25PE_E2BIG);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe szl rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_szl);
    w25_ln_flush(&ln);
    if (!v_szl)
        fail(&ln, "szl");

    /* szb -- attr.size 4224 > PAGE_SIZE: the same err_size
     * path -> -E2BIG. */
    w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_CPU_CLOCK, 4224,
             0, 0);
    r = w25pe_pe(w25pe_attr, 0, -1, -1, 0);
    n_pe++;
    v_szb = (r == -W25PE_E2BIG);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe szb rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_szb);
    w25_ln_flush(&ln);
    if (!v_szb)
        fail(&ln, "szb");

    /* typ -- attr.type 0xdeadbeef: no PMU idr entry ->
     * -ENOENT (the door is ENOENT, not ENODEV or EINVAL). */
    w25pe_mk(0xdeadbeef, 0, W25PE_ATTR_V0, 0, 0);
    r = w25pe_pe(w25pe_attr, 0, -1, -1, 0);
    n_pe++;
    v_typ = (r == -W25PE_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe typ rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_typ);
    w25_ln_flush(&ln);
    if (!v_typ)
        fail(&ln, "typ");

    /* flg -- flags 0x10, the first bit outside
     * PERF_FLAG_ALL (0xf) -> -EINVAL before attr is even
     * copied. */
    w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_CPU_CLOCK,
             W25PE_ATTR_V0, 0, 0);
    r = w25pe_pe(w25pe_attr, 0, -1, -1, 0x10);
    n_pe++;
    v_flg = (r == -W25PE_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe flg rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_flg);
    w25_ln_flush(&ln);
    if (!v_flg)
        fail(&ln, "flg");

    /* pcc -- pid -1 and cpu -1 together: no scope ->
     * -EINVAL. */
    r = w25pe_pe(w25pe_attr, -1, -1, -1, 0);
    n_pe++;
    v_pcc = (r == -W25PE_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe pcc rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pcc);
    w25_ln_flush(&ln);
    if (!v_pcc)
        fail(&ln, "pcc");

    /* cpb -- cpu 1024 against pid -1: cpu >= nr_cpu_ids ->
     * -EINVAL on the 1-vCPU guest AND the host. */
    r = w25pe_pe(w25pe_attr, -1, 1024, -1, 0);
    n_pe++;
    v_cpb = (r == -W25PE_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe cpb rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cpb);
    w25_ln_flush(&ln);
    if (!v_cpb)
        fail(&ln, "cpb");

    /* gfb -- group_fd 9999 is not an open fd -> -EBADF. */
    r = w25pe_pe(w25pe_attr, 0, -1, 9999, 0);
    n_pe++;
    v_gfb = (r == -W25PE_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe gfb rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gfb);
    w25_ln_flush(&ln);
    if (!v_gfb)
        fail(&ln, "gfb");

    /* gnp -- group_fd an open /dev/null descriptor: open
     * but not a perf file -> the same -EBADF. */
    nfd = w25_open("/dev/null", 0, 0);
    r = w25pe_pe(w25pe_attr, 0, -1, nfd, 0);
    n_pe++;
    if (nfd >= 0)
        w25_close((int)nfd);
    v_gnp = (r == -W25PE_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe gnp rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_gnp);
    w25_ln_flush(&ln);
    if (!v_gnp)
        fail(&ln, "gnp");

    /* swn -- a SOFTWARE config past the swevent table ->
     * -ENOENT (perf_swevent_init's idr miss, same errno as
     * the unknown-type door). */
    w25pe_mk(W25PE_TYPE_SOFTWARE, 0xdeadbeef, W25PE_ATTR_V0,
             0, 0);
    r = w25pe_pe(w25pe_attr, 0, -1, -1, 0);
    n_pe++;
    v_swn = (r == -W25PE_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe swn rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_swn);
    w25_ln_flush(&ln);
    if (!v_swn)
        fail(&ln, "swn");

    /* opn -- the live door: SW CPU_CLOCK on self (pid 0,
     * cpu -1), disabled at open so the count starts under
     * persona control, read_format T|T_RUNNING|ID. */
    w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_CPU_CLOCK,
             W25PE_ATTR_V0, W25PE_RF_MAIN, 1);
    fd = w25pe_pe(w25pe_attr, 0, -1, -1, 0);
    n_pe++;
    v_opn = (fd >= 3);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe opn fd=");
    w25pe_i64(&ln, fd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_opn);
    w25_ln_flush(&ln);
    if (!v_opn)
        fail(&ln, "opn");

    /* idr -- IOC_ID hands back the event's id (nonzero
     * kernel-assigned; the fd's read_format carries
     * PERF_FORMAT_ID). */
    r = w25_ioctl((int)fd, W25PE_IOC_ID, &id);
    n_ioc++;
    v_idr = (r == 0 && id != 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe idr rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " id=");
    w25pe_i64(&ln, id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_idr);
    w25_ln_flush(&ln);
    if (!v_idr)
        fail(&ln, "idr");

    /* ioc -- an unknown command word on the live fd falls
     * through the perf switch -> -ENOTTY. */
    r = w25_ioctl((int)fd, W25PE_IOC_BOGUS, 0);
    n_ioc++;
    v_ioc = (r == -W25PE_ENOTTY);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe ioc rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ioc);
    w25_ln_flush(&ln);
    if (!v_ioc)
        fail(&ln, "ioc");

    /* cex -- a fresh fd under flags PERF_FLAG_FD_CLOEXEC:
     * F_GETFD reads FD_CLOEXEC back set. */
    w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_TASK_CLOCK,
             W25PE_ATTR_V0, 0, 1);
    cfd = w25pe_pe(w25pe_attr, 0, -1, -1, W25PE_FLAG_CLOEXEC);
    n_pe++;
    if (cfd >= 0)
        cx = w25pe_fcntl_getfd(cfd);
    if (cfd >= 0)
        w25_close((int)cfd);
    v_cex = (cfd >= 0 && (cx & W25PE_FD_CLOEXEC) == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe cex fd=");
    w25pe_i64(&ln, cfd);
    w25_ln_str(&ln, " cx=");
    w25pe_i64(&ln, cx);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cex);
    w25_ln_flush(&ln);
    if (!v_cex)
        fail(&ln, "cex");

    /* ena -- ENABLE on the main fd, a busy window, then the
     * 32-byte {value,te,tr,id} read: v1 is the task cpu
     * clock in nanoseconds -- the persona ran, so >0. */
    r = w25_ioctl((int)fd, W25PE_IOC_ENABLE, 0);
    n_ioc++;
    w25pe_spin(2000000);
    {
        long rr = w25_read((int)fd, (char *)pb, 32);
        n_rd++;
        if (rr == 32)
            v1 = pb[0];
    }
    v_ena = (r == 0 && v1 > 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe ena rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " v1=");
    w25pe_i64(&ln, v1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ena);
    w25_ln_flush(&ln);
    if (!v_ena)
        fail(&ln, "ena");

    /* dis -- DISABLE, then the frozen-window contract: two
     * reads across a second busy window return the same
     * value (a disabled SW counter does not count). fz=
     * is the kernel's word for it. */
    r = w25_ioctl((int)fd, W25PE_IOC_DISABLE, 0);
    n_ioc++;
    {
        long rr = w25_read((int)fd, (char *)pb, 32);
        n_rd++;
        if (rr == 32)
            v2 = pb[0];
    }
    w25pe_spin(4000000);
    {
        long rr = w25_read((int)fd, (char *)pb, 32);
        n_rd++;
        if (rr == 32)
            v3 = pb[0];
    }
    v_dis = (r == 0 && v3 == v2);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe dis rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " fz=");
    w25pe_i64(&ln, v3 == v2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dis);
    w25_ln_flush(&ln);
    if (!v_dis)
        fail(&ln, "dis");

    /* rst -- RESET zeroes the count: zv= the post-reset
     * read value, exactly 0. */
    r = w25_ioctl((int)fd, W25PE_IOC_RESET, 0);
    n_ioc++;
    {
        long rr = w25_read((int)fd, (char *)pb, 32);
        n_rd++;
        if (rr == 32)
            v4 = pb[0];
    }
    v_rst = (r == 0 && v4 == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe rst rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " zv=");
    w25pe_i64(&ln, v4);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rst);
    w25_ln_flush(&ln);
    if (!v_rst)
        fail(&ln, "rst");

    /* grp -- group semantics: a TASK_CLOCK leader opened
     * GROUP|ID plus a CPU_CLOCK child grouped under it;
     * the leader's read is {nr, {value,id}[]} = 40 bytes
     * with nr=2. */
    w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_TASK_CLOCK,
             W25PE_ATTR_V0, W25PE_RF_GROUP, 1);
    gl = w25pe_pe(w25pe_attr, 0, -1, -1, 0);
    n_pe++;
    if (gl >= 0) {
        w25pe_mk(W25PE_TYPE_SOFTWARE, W25PE_CFG_CPU_CLOCK,
                 W25PE_ATTR_V0, 0, 1);
        gc = w25pe_pe(w25pe_attr, 0, -1, gl, 0);
        n_pe++;
    }
    if (gl >= 0 && gc >= 0) {
        long rr = w25_read((int)gl, (char *)pb, 64);
        n_rd++;
        if (rr == 40)
            gnr = pb[0];
        w25_close((int)gc);
        w25_close((int)gl);
        r = rr;
    } else {
        r = -1;
        if (gc >= 0)
            w25_close((int)gc);
        if (gl >= 0)
            w25_close((int)gl);
    }
    v_grp = (gl >= 0 && gc >= 0 && r == 40 && gnr == 2);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe grp gl=");
    w25pe_i64(&ln, gl >= 0 ? 1 : 0);
    w25_ln_str(&ln, " gc=");
    w25pe_i64(&ln, gc >= 0 ? 1 : 0);
    w25_ln_str(&ln, " rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " nr=");
    w25pe_i64(&ln, gnr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_grp);
    w25_ln_flush(&ln);
    if (!v_grp)
        fail(&ln, "grp");

    /* mmp -- the metadata page: mmap 1+8 pages on the main
     * fd, read version / data_offset / data_size back out
     * of the uapi layout, munmap it. */
    map = w25_mmap(0, W25PE_MMAP_PAGES * 4096, 3, 0x01, fd, 0);
    if (map > 0 || map < -4096) {
        ver = *(volatile unsigned int *)(unsigned long)map;
        doff = *(volatile unsigned long *)((unsigned long)map
                                           + 0x410);
        dsz = *(volatile unsigned long *)((unsigned long)map
                                          + 0x418);
        mun = w25_munmap((unsigned long)map,
                         W25PE_MMAP_PAGES * 4096);
    }
    v_mmp = ((map > 0 || map < -4096) && doff == 4096 &&
             dsz == 32768 && mun == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe mmp mp=");
    w25pe_i64(&ln, (map > 0 || map < -4096) ? 1 : 0);
    w25_ln_str(&ln, " doff=");
    w25pe_i64(&ln, doff);
    w25_ln_str(&ln, " dsz=");
    w25pe_i64(&ln, dsz);
    w25_ln_str(&ln, " ver=");
    w25pe_i64(&ln, ver);
    w25_ln_str(&ln, " mun=");
    w25pe_i64(&ln, mun);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_mmp);
    w25_ln_flush(&ln);
    if (!v_mmp)
        fail(&ln, "mmp");

    /* cls -- teardown: the last door on the main fd. */
    r = w25_close((int)fd);
    v_cls = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe cls rc=");
    w25pe_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: every perf_event_open the
     * parent issued (nine taxonomy refusals + the live fd
     * + the cloexec fd + the group pair), the five ioctl
     * verbs, and the five reads. */
    v_cnt = (n_pe == 13 && n_ioc == 5 && n_rd == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25pe cnt pe=");
    w25_ln_u32(&ln, n_pe);
    w25_ln_str(&ln, " ioc=");
    w25_ln_u32(&ln, n_ioc);
    w25_ln_str(&ln, " rd=");
    w25_ln_u32(&ln, n_rd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate re-print of every per-stage
     * verdict, then park. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pe all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " szl=");
    w25_ln_u32(&ln, (unsigned long)v_szl);
    w25_ln_str(&ln, " szb=");
    w25_ln_u32(&ln, (unsigned long)v_szb);
    w25_ln_str(&ln, " typ=");
    w25_ln_u32(&ln, (unsigned long)v_typ);
    w25_ln_str(&ln, " flg=");
    w25_ln_u32(&ln, (unsigned long)v_flg);
    w25_ln_str(&ln, " pcc=");
    w25_ln_u32(&ln, (unsigned long)v_pcc);
    w25_ln_str(&ln, " cpb=");
    w25_ln_u32(&ln, (unsigned long)v_cpb);
    w25_ln_str(&ln, " gfb=");
    w25_ln_u32(&ln, (unsigned long)v_gfb);
    w25_ln_str(&ln, " gnp=");
    w25_ln_u32(&ln, (unsigned long)v_gnp);
    w25_ln_str(&ln, " swn=");
    w25_ln_u32(&ln, (unsigned long)v_swn);
    w25_ln_str(&ln, " opn=");
    w25_ln_u32(&ln, (unsigned long)v_opn);
    w25_ln_str(&ln, " idr=");
    w25_ln_u32(&ln, (unsigned long)v_idr);
    w25_ln_str(&ln, " ioc=");
    w25_ln_u32(&ln, (unsigned long)v_ioc);
    w25_ln_str(&ln, " cex=");
    w25_ln_u32(&ln, (unsigned long)v_cex);
    w25_ln_str(&ln, " ena=");
    w25_ln_u32(&ln, (unsigned long)v_ena);
    w25_ln_str(&ln, " dis=");
    w25_ln_u32(&ln, (unsigned long)v_dis);
    w25_ln_str(&ln, " rst=");
    w25_ln_u32(&ln, (unsigned long)v_rst);
    w25_ln_str(&ln, " grp=");
    w25_ln_u32(&ln, (unsigned long)v_grp);
    w25_ln_str(&ln, " mmp=");
    w25_ln_u32(&ln, (unsigned long)v_mmp);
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
