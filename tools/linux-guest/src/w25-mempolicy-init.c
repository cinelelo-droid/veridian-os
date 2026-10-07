/*
 * w25-mempolicy-init.c -- the w25-mempolicy lane guest
 * persona. A single-process -nostdlib static /init (plus one
 * forked child for the inheritance stage) that measures the
 * mbind(2)/set_mempolicy(2)/get_mempolicy(2) doors -- x86_64
 * nrs 237/238/239, the FIRST dedicated NUMA memory-policy
 * surface as the measured object in the guest (never called
 * anywhere in the corpus; disjoint from mincore/madvise/
 * mremap which never touch the policy layer).
 *
 * Rides the lane-local w25-mempolicy-uart.h door over the
 * frozen shared w25-proc-uart.h (via the w25-pt-uart.h
 * mid-layer) and emits single-line marks over COM1, read back
 * on the host side by vmm_smoke's census arms. Every counted
 * `w25mp <stage>` mark emits ONLY after its own rc check;
 * aborts go out as `w25mp fail <stage>` (the fail token sits
 * between prefix and stage so a stage-name arm can never
 * alias it); the `w25xz` hush preamble is uncounted; COM1 is
 * written only here (the child reports over a pipe, never
 * the UART).
 *
 * Host-probe-derived verdict table (kernel/
 * logs/w25-mempolicy/host-probe.log; 6.8.0-1061-aws,
 * `sudo unshare -Urn`, CONFIG_NUMA=y with one node -- the
 * degenerate single-node case). The guest's committed
 * Alpine 6.6.14-0-virt payload carries no mempolicy
 * internals in its kallsyms (no CONFIG_NUMA): every door
 * is expected on the ni_syscall
 * stub, i.e. -ENOSYS (-38) with args unevaluated. `gpd`
 * measures the family first and every later verdict forks on
 * it, so the wire is the honest measured truth either way:
 *
 *   ini  pid=1 ppid=0 identity                                    (both)
 *   gpd  get_mempolicy F_MEMS_ALLOWED mask window        rc=0/-38
 *        m0 bit0 set live family; probe: maxnode=1 writes
 *        nothing (canary survives), mask readback {node0}
 *   gdf  get_mempolicy flags=0 default readout           rc=0/-38
 *        pol=0 live; nmask written empty on live
 *   gdn  get_mempolicy F_NODE without F_ADDR          rc=-22/-38
 *   gpa  get_mempolicy F_ADDR over a lane buffer         rc=0/-38
 *        pol=0 live (default policy over the fresh vma)
 *   gpn  get_mempolicy F_NODE|F_ADDR same addr           rc=0/-38
 *        pol=0 live = node 0 (single node)
 *   gpu  get_mempolicy F_ADDR over an unmapped addr   rc=-14/-38
 *   eai  get_mempolicy F_ADDR|F_MEMS_ALLOWED          rc=-22/-38
 *   gpx  get_mempolicy maxnode 1<<40                  rc=-22/-38
 *   gpe  get_mempolicy nodemask EFAULT                rc=-14/-38
 *   gnz  get_mempolicy MEMS_ALLOWED maxnode=1            rc=0/-38
 *        rc 0 even live -- writes nothing; m0 keeps its
 *        caller bytes (canary check)
 *   smp  set_mempolicy MPOL_DEFAULT round-trip           rc=0/-38
 *        pol reads 0 back on live
 *   sml  set_mempolicy MPOL_LOCAL                        rc=0/-38
 *        pol reads 4 back on live
 *   smb  set_mempolicy MPOL_BIND mask{node0}             rc=0/-38
 *        pol reads 2 back, mask reads {node0} on live
 *   spi  set_mempolicy MPOL_PREFERRED mask{node0}        rc=0/-38
 *        pol reads 1 back on live
 *   sil  set_mempolicy MPOL_INTERLEAVE mask{node0}       rc=0/-38
 *        pol reads 3 back on live
 *   sbl  set_mempolicy MPOL_BIND NULL mask           rc=-22/-38
 *   sdm  set_mempolicy MPOL_DEFAULT mask{node0}      rc=-22/-38
 *   lcm  set_mempolicy MPOL_LOCAL mask{node0}        rc=-22/-38
 *   ile  set_mempolicy MPOL_INTERLEAVE empty mask    rc=-22/-38
 *   smn  set_mempolicy MPOL_PREFERRED_MANY{node0}    rc=0/-38
 *        mode 5 is legal WITH a mask on live (added in
 *        5.15; refused only by the empty-mask rule); pol
 *        reads 5 back
 *   emn  set_mempolicy mode 6 (>= MPOL_MAX)          rc=-22/-38
 *   ems  set_mempolicy STATIC|RELATIVE|BALANCING flags   rc=0/-38
 *        all three legal mode flags ride BIND on live
 *   emh  set_mempolicy unknown flag bit 16 (0x10000)  rc=-22/-38
 *        (the legal mode-flag set is bits 13/14/15 --
 *        STATIC/RELATIVE/BALANCING -- only)
 *   ebm  set_mempolicy BIND mask{node1}              rc=-22/-38
 *        bit beyond node_states[N_MEMORY]
 *   emx  set_mempolicy maxnode 1<<40                 rc=-22/-38
 *   emz  set_mempolicy BIND{node0} maxnode=1         rc=-22/-38
 *        window clips to empty (get_nodes decrements first)
 *   efu  set_mempolicy nodemask EFAULT               rc=-14/-38
 *   mbd  mbind lane anon range MPOL_BIND{node0}          rc=0/-38
 *        F_ADDR readback pol=2 + mask {node0}, F_NODE
 *        readback node 0 on live
 *   mbp  mbind MPOL_PREFERRED{node0} pol readback 1      rc=0/-38
 *   mbl  mbind MPOL_LOCAL pol readback 4                 rc=0/-38
 *   mb0  mbind MPOL_DEFAULT pol readback 0               rc=0/-38
 *   mny  mbind MPOL_PREFERRED_MANY{node0} pol rb 5       rc=0/-38
 *   ml0  mbind len 0 no-op                               rc=0/-38
 *   eba  mbind unaligned addr                        rc=-22/-38
 *   mbs  mbind STRICT over unmapped range            rc=-14/-38
 *   mem  mbind mode 6 (>= MPOL_MAX)                  rc=-22/-38
 *   mfl  mbind flag bit 8 (kernel-internal)        rc=-22/-38
 *        (MOVE_ALL is deliberately NOT a stage: its live
 *        verdict is capability-gated -- -EPERM under the
 *        probe's -Urn envelope, 0 for pid-1 init-userns
 *        root -- so it carries no honest guest-side
 *        expectation; the probe log records it)
 *   mmv  mbind MOVE|STRICT lane range                    rc=0/-38
 *        own-mm pages need no capability on live
 *   mef  mbind nodemask EFAULT                       rc=-14/-38
 *   inh  fork: child reads process pol + vma pol          rc=0/-38
 *        cp=2 cv=2 live (policy AND mbind'd vma both
 *        inherited); under eno both readbacks -38 and the
 *        child still reports over the pipe; ch=1
 *   cnt  ledger mp=<get_mempolicy calls> sp=<set_ calls>
 *        mb=<mbind calls> ch=<child reports>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-mempolicy-uart.h"

/* The persona is single-threaded save for the inh child's
 * short pipe report; a static arena keeps the stage buffers
 * off the stack. */
static struct w25_ln w25mp_ln;
static unsigned long w25mp_mask[4];
static unsigned long w25mp_zero4[4];
static unsigned long w25mp_node0[4] = { 1UL, 0, 0, 0 };
static unsigned long w25mp_node1[4] = { 2UL, 0, 0, 0 };
static int w25mp_pol;
static unsigned long w25mp_mb_base;
static int w25mp_eno;            /* -ENOSYS family flag       */
static unsigned long w25mp_n_mp; /* get_mempolicy door calls  */
static unsigned long w25mp_n_sp; /* set_mempolicy door calls  */
static unsigned long w25mp_n_mb; /* mbind door calls          */
static unsigned long w25mp_n_ch; /* child pipe reports        */
static int w25mp_pfd[2];         /* inh report pipe           */

/* The guest land under -ENOSYS is flat: every expectation is
 * -38 whenever the first door measured the stub. */
static long w25mp_xget(long live)
{
    return w25mp_eno ? -(long)W25MP_ENOSYS : live;
}

static void w25mp_park(void)
{
    for (;;)
        w25_pause();
}

static void w25mp_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25mp_park();
}

/* Every counted mark lands only after its own rc verdict. The
 * caller pre-checks; mark_rc prints `w25mp <s> rc=<r>
 * [fields] ok=<v>` and parks on a mismatch. */
static void w25mp_mark_rc(struct w25_ln *l, const char *stage, long rc,
                          long want)
{
    int ok = (rc == want);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();
}

static void w25mp_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* get_mempolicy with the tally counted. */
static long w25mp_get(int *pol, unsigned long *nmask,
                      unsigned long maxnode, unsigned long addr,
                      unsigned long flags)
{
    w25mp_n_mp++;
    return w25mp_get_mempolicy(pol, nmask, maxnode, addr, flags);
}

static long w25mp_set(long mode, const unsigned long *nmask,
                      unsigned long maxnode)
{
    w25mp_n_sp++;
    return w25mp_set_mempolicy(mode, nmask, maxnode);
}

static long w25mp_mb(unsigned long addr, unsigned long len, long mode,
                     const unsigned long *nmask, unsigned long maxnode,
                     unsigned long flags)
{
    w25mp_n_mb++;
    return w25mp_mbind(addr, len, mode, nmask, maxnode, flags);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the leg's
 * per-stage census. The initramfs cpio carries the /dev,
 * /proc and /sys mount-point dirs. */
static void w25mp_hush(struct w25_ln *ln)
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

void w25_main(void)
{
    struct w25_ln *l = &w25mp_ln;
    long rc;
    int ok;

    w25mp_hush(l);

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25mp ini pid=");
        w25mp_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25mp_i64(l, ppid);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25mp_park();
    }

    /* The lane anon buffer the F_ADDR stages + mbind walk --
     * 16KiB private anonymous mapping; the buffer pointer is
     * lane-stable for the whole run. */
    rc = w25_mmap(0, 16384, 3 /* PROT_READ|PROT_WRITE */,
                  0x22 /* MAP_PRIVATE|MAP_ANONYMOUS */, -1, 0);
    if (rc < 0)
        w25mp_fail(l, "map");
    w25mp_mb_base = (unsigned long)rc;

    /* gpd -- the family detector: F_MEMS_ALLOWED writes the
     * allowed-node mask. Live family: rc 0 and bit0 set
     * (single node). -ENOSYS family: rc -38 and the mask is
     * untouched (keep the -1 canary honest). This verdict
     * arms `w25mp_eno` for every later stage. */
    w25mp_mask[0] = ~0UL;
    w25mp_mask[1] = ~0UL;
    w25mp_mask[2] = ~0UL;
    w25mp_mask[3] = ~0UL;
    rc = w25mp_get(0, w25mp_mask, 128, 0, W25MP_F_MEMS_ALLOWED);
    w25mp_eno = (rc == -(long)W25MP_ENOSYS);
    ok = (rc == w25mp_xget(0));
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp gpd rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " m0=");
    w25_ln_hex8(l, w25mp_mask[0]);
    w25_ln_str(l, " m3=");
    w25_ln_hex8(l, w25mp_mask[3]);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* gdf -- the default-policy readout: no flags, no addr.
     * Live: pol=0 (MPOL_DEFAULT) and the mask comes back
     * empty. */
    w25mp_mask[0] = ~0UL;
    w25mp_mask[1] = ~0UL;
    w25mp_mask[2] = ~0UL;
    w25mp_mask[3] = ~0UL;
    w25mp_pol = -1;
    rc = w25mp_get(&w25mp_pol, w25mp_mask, 128, 0, 0);
    ok = (rc == w25mp_xget(0));
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp gdf rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " m0=");
    w25_ln_hex8(l, w25mp_mask[0]);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* gdn -- F_NODE without F_ADDR is -EINVAL on live. */
    w25mp_pol = -1;
    rc = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base, W25MP_F_NODE);
    w25mp_mark_rc(l, "gdn", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* gpa -- F_ADDR over the mapped lane buffer: default
     * policy (0) over a fresh anonymous vma on live. */
    w25mp_pol = -1;
    rc = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base, W25MP_F_ADDR);
    ok = (rc == w25mp_xget(0)) && (w25mp_eno || w25mp_pol == 0);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp gpa rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* gpn -- F_NODE|F_ADDR: the node id the addr lives on.
     * Single-node live box: 0. */
    w25mp_pol = -1;
    rc = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,
                   W25MP_F_NODE | W25MP_F_ADDR);
    ok = (rc == w25mp_xget(0)) && (w25mp_eno || w25mp_pol == 0);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp gpn rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* gpu -- F_ADDR over unmapped address space: -EFAULT. */
    w25mp_pol = -1;
    rc = w25mp_get(&w25mp_pol, 0, 0, 0x0000700000000000UL,
                   W25MP_F_ADDR);
    w25mp_mark_rc(l, "gpu", rc, w25mp_xget(-(long)W25MP_EFAULT));

    /* eai -- F_ADDR|F_MEMS_ALLOWED: invalid flag combo. */
    rc = w25mp_get(0, w25mp_mask, 128, w25mp_mb_base,
                   W25MP_F_ADDR | W25MP_F_MEMS_ALLOWED);
    w25mp_mark_rc(l, "eai", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* gpx -- maxnode beyond the kernel's bound: -EINVAL. */
    rc = w25mp_get(&w25mp_pol, w25mp_mask, 1UL << 40, 0,
                   W25MP_F_MEMS_ALLOWED);
    w25mp_mark_rc(l, "gpx", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* gpe -- nodemask points nowhere: -EFAULT. */
    rc = w25mp_get(0, (unsigned long *)0xdead0000UL, 128, 0,
                   W25MP_F_MEMS_ALLOWED);
    w25mp_mark_rc(l, "gpe", rc, w25mp_xget(-(long)W25MP_EFAULT));

    /* gnz -- MEMS_ALLOWED with maxnode=1: the window clips to
     * zero bits, rc is still 0 and the mask keeps the caller
     * canary (the kernel writes ceil((maxnode-1)/64)=0
     * ulongs). */
    w25mp_mask[0] = ~0UL;
    rc = w25mp_get(0, w25mp_mask, 1, 0, W25MP_F_MEMS_ALLOWED);
    ok = (rc == w25mp_xget(0)) &&
         (w25mp_eno || w25mp_mask[0] == ~0UL);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp gnz rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " m0=");
    w25_ln_hex8(l, w25mp_mask[0]);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* smp -- set_mempolicy MPOL_DEFAULT round-trip: clears to
     * the default, readback pol 0. */
    rc = w25mp_set(W25MP_MPOL_DEFAULT, 0, 0);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, 0, 0);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 0));
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp smp rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* sml -- MPOL_LOCAL set, pol 4 readback. */
    rc = w25mp_set(W25MP_MPOL_LOCAL, 0, 0);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, 0, 0);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 4));
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp sml rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* smb -- MPOL_BIND mask{node0}, pol 2 + mask readback. */
    rc = w25mp_set(W25MP_MPOL_BIND, w25mp_node0, 128);
    w25mp_pol = -1;
    w25mp_mask[0] = ~0UL;
    w25mp_mask[1] = ~0UL;
    {
        long rb = w25mp_get(&w25mp_pol, w25mp_mask, 128, 0, 0);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 2 &&
                           w25mp_mask[0] == 1UL));
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp smb rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " m0=");
    w25_ln_hex8(l, w25mp_mask[0]);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* spi -- MPOL_PREFERRED mask{node0}, pol 1 readback. */
    rc = w25mp_set(W25MP_MPOL_PREFERRED, w25mp_node0, 128);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, 0, 0);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 1));
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp spi rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* sil -- MPOL_INTERLEAVE mask{node0}, pol 3 readback. */
    rc = w25mp_set(W25MP_MPOL_INTERLEAVE, w25mp_node0, 128);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, 0, 0);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 3));
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp sil rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* Restore the default before the refusal taxonomy -- a
     * live INTERLEAVE would colour later probes. */
    rc = w25mp_set(W25MP_MPOL_DEFAULT, 0, 0);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "rst");

    /* sbl -- BIND with no mask: BIND requires non-empty. */
    rc = w25mp_set(W25MP_MPOL_BIND, 0, 0);
    w25mp_mark_rc(l, "sbl", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* sdm -- DEFAULT with a mask set bit: DEFAULT wants the
     * mask empty. */
    rc = w25mp_set(W25MP_MPOL_DEFAULT, w25mp_node0, 128);
    w25mp_mark_rc(l, "sdm", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* lcm -- LOCAL with a mask set bit: same empty-mask rule. */
    rc = w25mp_set(W25MP_MPOL_LOCAL, w25mp_node0, 128);
    w25mp_mark_rc(l, "lcm", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* ile -- INTERLEAVE over an empty mask window. */
    rc = w25mp_set(W25MP_MPOL_INTERLEAVE, w25mp_zero4, 128);
    w25mp_mark_rc(l, "ile", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* smn -- MPOL_PREFERRED_MANY{node0}: mode 5 is legal
     * with a mask (the empty-mask form is the refusal --
     * that's the `ile`-class rule, measured by the host
     * probe as -EINVAL for set(5, NULL, 0)); pol reads 5
     * back on live. */
    rc = w25mp_set(W25MP_MPOL_PREFERRED_MANY, w25mp_node0, 128);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, 0, 0);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 5));
    }
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp smn rc=");
    w25mp_i64(l, rc);
    w25_ln_str(l, " pol=");
    w25mp_i64(l, w25mp_pol);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mp_park();

    /* emn -- mode 6: MPOL_MAX on this uapi (PREFERRED_MANY
     * is 5, so >= 6 is the true out-of-range refusal). */
    rc = w25mp_set(6, w25mp_node0, 128);
    w25mp_mark_rc(l, "emn", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* ems -- the three legal mode flags ride BIND{node0}:
     * STATIC_NODES|RELATIVE_NODES|NUMA_BALANCING are all
     * accepted on the host family (NUMA_BALANCING is
     * CONFIG_NUMA_BALANCING-gated upstream). */
    rc = w25mp_set(W25MP_MPOL_BIND | (long)W25MP_F_STATIC_NODES,
                   w25mp_node0, 128);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "ems1");
    rc = w25mp_set(W25MP_MPOL_BIND | (long)W25MP_F_RELATIVE_NODES,
                   w25mp_node0, 128);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "ems2");
    rc = w25mp_set(W25MP_MPOL_BIND | (long)W25MP_F_NUMA_BALANCING,
                   w25mp_node0, 128);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "ems3");
    w25mp_mark_rc(l, "ems", rc, w25mp_xget(0));

    /* emh -- unknown flag bit 16 (0x10000) on the mode
     * word: outside the legal bit-13/14/15 set. */
    rc = w25mp_set(0x10000 | W25MP_MPOL_BIND, w25mp_node0, 128);
    w25mp_mark_rc(l, "emh", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* ebm -- BIND over mask{node1}: beyond
     * node_states[N_MEMORY] on the single-node family. */
    rc = w25mp_set(W25MP_MPOL_BIND, w25mp_node1, 128);
    w25mp_mark_rc(l, "ebm", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* emx -- oversized maxnode. */
    rc = w25mp_set(W25MP_MPOL_BIND, w25mp_node0, 1UL << 40);
    w25mp_mark_rc(l, "emx", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* emz -- BIND{node0} with maxnode=1: get_nodes()
     * decrements first, so the window reads zero bits ->
     * empty-mask -EINVAL even though bit 0 is set. */
    rc = w25mp_set(W25MP_MPOL_BIND, w25mp_node0, 1);
    w25mp_mark_rc(l, "emz", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* efu -- nodemask pointer faults. */
    rc = w25mp_set(W25MP_MPOL_BIND, (unsigned long *)0xdead0000UL, 128);
    w25mp_mark_rc(l, "efu", rc, w25mp_xget(-(long)W25MP_EFAULT));

    /* Restore DEFAULT ahead of the mbind leg. */
    rc = w25mp_set(W25MP_MPOL_DEFAULT, 0, 0);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "rst2");

    /* mbd -- mbind the lane range MPOL_BIND{node0}; the
     * F_ADDR readback's pol field is captured into pv
     * BEFORE the F_NODE call overwrites w25mp_pol, so the
     * ok-expression asserts BIND pol 2 + mask {node0} and
     * the F_NODE readback sees node 0. Three marks' worth
     * of proof in one stage line. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_BIND,
                  w25mp_node0, 128, 0);
    w25mp_pol = -1;
    w25mp_mask[0] = ~0UL;
    {
        long rb = w25mp_get(&w25mp_pol, w25mp_mask, 128,
                            w25mp_mb_base, W25MP_F_ADDR);
        long pv = w25mp_pol;
        long nd = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,
                            W25MP_F_NODE | W25MP_F_ADDR);
        long nv = w25mp_pol;
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno
                  ? (rb == -(long)W25MP_ENOSYS &&
                     nd == -(long)W25MP_ENOSYS)
                  : (rb == 0 && pv == W25MP_MPOL_BIND &&
                     w25mp_mask[0] == 1UL &&
                     nd == 0 && nv == 0));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25mp mbd rc=");
        w25mp_i64(l, rc);
        w25_ln_str(l, " rb=");
        w25mp_i64(l, rb);
        w25_ln_str(l, " m0=");
        w25_ln_hex8(l, w25mp_mask[0]);
        w25_ln_str(l, " nd=");
        w25mp_i64(l, nd);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25mp_park();
    }

    /* mbp -- mbind MPOL_PREFERRED{node0}, F_ADDR pol 1. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_PREFERRED,
                  w25mp_node0, 128, 0);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,
                            W25MP_F_ADDR);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 1));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25mp mbp rc=");
        w25mp_i64(l, rc);
        w25_ln_str(l, " pol=");
        w25mp_i64(l, w25mp_pol);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25mp_park();
    }

    /* mbl -- mbind MPOL_LOCAL, F_ADDR pol 4. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_LOCAL,
                  0, 0, 0);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,
                            W25MP_F_ADDR);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 4));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25mp mbl rc=");
        w25mp_i64(l, rc);
        w25_ln_str(l, " pol=");
        w25mp_i64(l, w25mp_pol);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25mp_park();
    }

    /* mb0 -- mbind MPOL_DEFAULT clears the vma policy;
     * F_ADDR pol 0. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_DEFAULT,
                  0, 0, 0);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,
                            W25MP_F_ADDR);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 0));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25mp mb0 rc=");
        w25mp_i64(l, rc);
        w25_ln_str(l, " pol=");
        w25mp_i64(l, w25mp_pol);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25mp_park();
    }

    /* mny -- mbind MPOL_PREFERRED_MANY{node0}: legal on
     * mbind with a mask, pol reads 5 back on live. */
    rc = w25mp_mb(w25mp_mb_base, 16384,
                  W25MP_MPOL_PREFERRED_MANY, w25mp_node0, 128, 0);
    w25mp_pol = -1;
    {
        long rb = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,
                            W25MP_F_ADDR);
        ok = (rc == w25mp_xget(0)) &&
             (w25mp_eno ? (rb == -(long)W25MP_ENOSYS)
                        : (rb == 0 && w25mp_pol == 5));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25mp mny rc=");
        w25mp_i64(l, rc);
        w25_ln_str(l, " pol=");
        w25mp_i64(l, w25mp_pol);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25mp_park();
    }

    /* Restore DEFAULT on the range for the refusal leg. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_DEFAULT,
                  0, 0, 0);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "mrst0");

    /* ml0 -- len 0 is a no-op 0 on live. */
    rc = w25mp_mb(w25mp_mb_base, 0, W25MP_MPOL_BIND,
                  w25mp_node0, 128, 0);
    w25mp_mark_rc(l, "ml0", rc, w25mp_xget(0));

    /* eba -- unaligned base address: -EINVAL. */
    rc = w25mp_mb(w25mp_mb_base + 123, 4096, W25MP_MPOL_BIND,
                  w25mp_node0, 128, 0);
    w25mp_mark_rc(l, "eba", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* mbs -- STRICT over an unmapped range: -EFAULT even
     * without STRICT the range must be vma-covered on this
     * kernel; STRICT is the sharpest form. */
    rc = w25mp_mb(0x0000700000000000UL, 16384, W25MP_MPOL_BIND,
                  w25mp_node0, 128, W25MP_MF_STRICT);
    w25mp_mark_rc(l, "mbs", rc, w25mp_xget(-(long)W25MP_EFAULT));

    /* mem -- mbind mode 6: >= MPOL_MAX, the true
     * out-of-range refusal (mode 5 is PREFERRED_MANY,
     * legal -- measured by `mny`). */
    rc = w25mp_mb(w25mp_mb_base, 16384, 6, w25mp_node0, 128, 0);
    w25mp_mark_rc(l, "mem", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* mfl -- flag bit 8 is kernel-internal and unnamed in
     * this uapi (the header's W25MP_MF_* set ends at
     * MOVE_ALL 4): refused. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_BIND,
                  w25mp_node0, 128, 1UL << 8);
    w25mp_mark_rc(l, "mfl", rc, w25mp_xget(-(long)W25MP_EINVAL));

    /* mmv -- MOVE|STRICT over the lane's own pages: no
     * capability needed (own mm). Live family rc 0. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_BIND,
                  w25mp_node0, 128,
                  W25MP_MF_STRICT | W25MP_MF_MOVE);
    w25mp_mark_rc(l, "mmv", rc, w25mp_xget(0));

    /* Restore DEFAULT on the lane range so the inheritance
     * stage rebinds cleanly. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_DEFAULT,
                  0, 0, 0);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "mrst");

    /* mef -- mbind nodemask faults. */
    rc = w25mp_mb(w25mp_mb_base, 16384, W25MP_MPOL_BIND,
                  (unsigned long *)0xdead0000UL, 128, 0);
    w25mp_mark_rc(l, "mef", rc, w25mp_xget(-(long)W25MP_EFAULT));

    /* inh -- fork inheritance: arm a process BIND{node0} and
     * a vma BIND{node0} on the lane range, fork, and let the
     * child read both back over the pipe (process-scope pol
     * via flags=0, vma-scope via F_ADDR). Under eno the arm
     * calls and the child's reads all answer -38 and the
     * report still lands -- the child's pipe readout is the
     * honest wire either way. */
    {
        long arm1 = w25mp_set(W25MP_MPOL_BIND, w25mp_node0, 128);
        long arm2 = w25mp_mb(w25mp_mb_base, 16384,
                             W25MP_MPOL_BIND, w25mp_node0, 128, 0);
        long pr;
        if (arm1 != w25mp_xget(0) || arm2 != w25mp_xget(0))
            w25mp_fail(l, "iarm");
        pr = w25_pipe(w25mp_pfd);
        if (pr < 0)
            w25mp_fail(l, "ipipe");
        pr = w25_fork();
        if (pr < 0)
            w25mp_fail(l, "ifork");
        if (pr == 0) {
            /* Child: read the inherited policies and write the
             * pair down the pipe. No COM1 here -- the parent
             * owns the wire. */
            long cp[2];
            int pp = -1;
            int pv = -1;
            long r1 = w25mp_get_mempolicy(&pp, 0, 0, 0, 0);
            long r2 = w25mp_get_mempolicy(&pv, 0, 0,
                                          w25mp_mb_base,
                                          W25MP_F_ADDR);
            cp[0] = (r1 == 0) ? pp : r1;
            cp[1] = (r2 == 0) ? pv : r2;
            w25_write(w25mp_pfd[1], (const char *)cp, 16);
            w25_exit(0);
        }
        {
            long cp[2] = { -99, -99 };
            int st = 0;
            long got;
            int cok;
            w25_close(w25mp_pfd[1]);
            got = w25_read(w25mp_pfd[0], (char *)cp, 16);
            w25_wait4(pr, &st, 0);
            w25_close(w25mp_pfd[0]);
            w25mp_n_ch = 1;
            /* Live: cp=2 cv=2 (both policies inherited).
             * Eno: cp=-38 cv=-38 (the child's own reads hit
             * the stub -- the report still lands). */
            cok = (got == 16) &&
                  (w25mp_eno
                       ? (cp[0] == -(long)W25MP_ENOSYS &&
                          cp[1] == -(long)W25MP_ENOSYS)
                       : (cp[0] == 2 && cp[1] == 2));
            w25_ln_reset(l);
            w25_ln_str(l, "veridian-ldd guest: w25mp inh cp=");
            w25mp_i64(l, cp[0]);
            w25_ln_str(l, " cv=");
            w25mp_i64(l, cp[1]);
            w25_ln_str(l, " ch=");
            w25_ln_u32(l, (unsigned long)w25mp_n_ch);
            w25_ln_str(l, " ok=");
            w25_ln_u32(l, cok ? 1 : 0);
            w25_ln_flush(l);
            if (!cok)
                w25mp_park();
        }
    }

    /* Restore the process default before the teardown
     * ledger. */
    rc = w25mp_set(W25MP_MPOL_DEFAULT, 0, 0);
    if (rc != w25mp_xget(0))
        w25mp_fail(l, "rst3");

    /* cnt -- the door ledger: get_mempolicy / set_mempolicy /
     * mbind call counts plus the child report count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp cnt mp=");
    w25_ln_u32(l, w25mp_n_mp);
    w25_ln_str(l, " sp=");
    w25_ln_u32(l, w25mp_n_sp);
    w25_ln_str(l, " mb=");
    w25_ln_u32(l, w25mp_n_mb);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25mp_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mp all");
    w25mp_all(l, "ini", 1);
    w25mp_all(l, "gpd", 1);
    w25mp_all(l, "gdf", 1);
    w25mp_all(l, "gdn", 1);
    w25mp_all(l, "gpa", 1);
    w25mp_all(l, "gpn", 1);
    w25mp_all(l, "gpu", 1);
    w25mp_all(l, "eai", 1);
    w25mp_all(l, "gpx", 1);
    w25mp_all(l, "gpe", 1);
    w25mp_all(l, "gnz", 1);
    w25mp_all(l, "smp", 1);
    w25mp_all(l, "sml", 1);
    w25mp_all(l, "smb", 1);
    w25mp_all(l, "spi", 1);
    w25mp_all(l, "sil", 1);
    w25mp_all(l, "sbl", 1);
    w25mp_all(l, "sdm", 1);
    w25mp_all(l, "lcm", 1);
    w25mp_all(l, "ile", 1);
    w25mp_all(l, "smn", 1);
    w25mp_all(l, "emn", 1);
    w25mp_all(l, "ems", 1);
    w25mp_all(l, "emh", 1);
    w25mp_all(l, "ebm", 1);
    w25mp_all(l, "emx", 1);
    w25mp_all(l, "emz", 1);
    w25mp_all(l, "efu", 1);
    w25mp_all(l, "mbd", 1);
    w25mp_all(l, "mbp", 1);
    w25mp_all(l, "mbl", 1);
    w25mp_all(l, "mb0", 1);
    w25mp_all(l, "mny", 1);
    w25mp_all(l, "ml0", 1);
    w25mp_all(l, "eba", 1);
    w25mp_all(l, "mbs", 1);
    w25mp_all(l, "mem", 1);
    w25mp_all(l, "mfl", 1);
    w25mp_all(l, "mmv", 1);
    w25mp_all(l, "mef", 1);
    w25mp_all(l, "inh", w25mp_n_ch == 1);
    w25mp_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25mp_park();
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
