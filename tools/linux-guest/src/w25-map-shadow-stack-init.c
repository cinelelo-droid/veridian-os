/*
 * w25-map-shadow-stack-init.c -- the w25-map-shadow-stack lane
 * guest persona. A single-process -nostdlib static /init (plus
 * forked children serving the store-fault and inherited-map
 * legs) that measures the map_shadow_stack(2) door -- x86_64 nr
 * 453, the FIRST dedicated map_shadow_stack surface as the
 * measured object in the guest (the syscall added in kernel 6.6
 * for the x86 CET user shadow stack; zero call-sites anywhere
 * else in the corpus).
 *
 * map_shadow_stack(addr, size, flags) maps a VM_SHADOW_STACK
 * region: MAP_ANONYMOUS|MAP_PRIVATE|MAP_ABOVE4G when addr==0
 * (the kernel picks an address above 4G; 32-bit userspace can't
 * shadow-stack to low addresses), MAP_FIXED_NOREPLACE when a
 * hint is given. With flags == SHADOW_STACK_SET_TOKEN (0x1) the
 * kernel writes the rstors64 restore token -- the switch cap --
 * at (base + size - 8), value (base + size) | 1; the token write
 * is the only way to store into the mapping (normal user stores
 * fault, and mprotect(PROT_WRITE) does NOT lift it -- the VM_
 * flag owns the store policy, not the PTE bits).
 *
 * Rides the lane-local w25-map-shadow-stack-uart.h door over
 * the frozen shared w25-proc-uart.h and emits single-line marks
 * over COM1, read back on the host side by vmm_smoke's census
 * arms. Every counted `w25hs <stage>` mark emits ONLY after its
 * own rc check; aborts go out as `w25hs fail <stage>` (the fail
 * token sits between prefix and stage so a stage-name arm can
 * never alias it); the `w25xz` hush preamble is uncounted; COM1
 * is written only here (the children report through exit
 * status, never the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-map-shadow-stack/host-probe.log; 6.8.0-1061-aws
 * user_shstk in cpuinfo, probes run verbatim there). The guest
 * kernel is Alpine 6.6.14-0-virt whose kallsyms carries
 * __x64_sys_map_shadow_stack, so the door exists on both
 * kernels; whether the guest's CPUID chain admits USER_SHSTK
 * decides live-vs-eno and `dck` measures it first, arming
 * w25hs_eno. Under eno every nr-453 call answers the same
 * negative verdict; the map-dependent legs then record the
 * refusal rc verbatim rather than a fabricated address family.
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   dck  flags=SET_TOKEN size=4096 addr=0 door check
 *        live: m>4G + eno=0 ; eno: rc<0 + eno=1          m|rc
 *   flg  flags=0x2 / -1 / 0xff on a live door: -EINVAL each
 *        (eno family records the same door's rc)     -22 x3
 *   sz0  flags=1 size=0 -> -ENOSPC; flags=0 size=0 ->
 *        -EINVAL (both legs are pre-mmap vetoes)   -28/-22
 *   sz7  size=7 flags=1 -> -ENOSPC                       -28
 *   na8  size=4097 flags=1 -> -EINVAL                    -22
 *   alm  size=4104 (8-aligned non-page) flags=1 -> m>0 and
 *        the token lands MID-MAP at m+4096 (offset is the
 *        raw size arg, not page-aligned)          tok@+4096
 *   nt0  flags=0 size=4096 -> m>0, last8==0 (no token)      0
 *   tok  dck map's last8 == (m+4096)|1                (m+sz)|1
 *   hg1  size=1<<40 flags=0 -> -ENOMEM                   -12
 *   ar4  addr=0x10000000 (<4G) -> -ERANGE                -34
 *   ag4  addr=0x100000000 (==4G floor, page-aligned) -> the
 *        hint is honored verbatim                   m=hint
 *   ahu  addr=0x700000000123 (unaligned) -> -EINVAL      -22
 *   cl4  addr colliding the dck map -> -EEXIST           -17
 *   wrf  forked child: plain store into the shadow map ->
 *        SIGSEGV (wst 0x8b>>4 -> 139 class)          st=139
 *   mpw  mprotect(m,4096,PROT_WRITE) -> rc=0 yet the child's
 *        store still SIGSEGVs (VM flag owns the store
 *        policy, not the PTE bits)                  0 + 139
 *   unm  munmap the nt0 map -> 0                          0
 *   frk  fork child reads the dck map's token: identical
 *        bytes (shared anon mapping) exit 0             st=0
 *   cnt  ledger ss=<nr-453 calls> mp=<mprotect> mm=<munmap>
 *        ch=<children>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-map-shadow-stack-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the forked children;
 * static arenas keep the stage buffers off the transient
 * stack. */
static struct w25_ln w25hs_ln;
static long w25hs_eno;                 /* 0 live; else refusal rc */
static unsigned long w25hs_m;          /* the dck map base       */
static unsigned long w25hs_m0;         /* the nt0 map base       */
static unsigned long w25hs_ma;         /* the alm map base       */
static long w25hs_wst;                 /* last wait4 status      */
static unsigned long w25hs_n_ss;       /* nr-453 door calls      */
static unsigned long w25hs_n_mp;       /* mprotect door calls    */
static unsigned long w25hs_n_mm;       /* munmap door calls      */
static unsigned long w25hs_n_ch;       /* forked children        */

static void w25hs_park(void)
{
    for (;;)
        w25_pause();
}

static void w25hs_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hs fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25hs_park();
}

/* Every counted mark lands only after its own verdict.
 * w25hs_head opens the line; the caller appends the stage's
 * fields; w25hs_tail closes with ok= and parks on a miss. */
static void w25hs_head(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hs ");
    w25_ln_str(l, stage);
}

static void w25hs_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25hs_park();
}

/* The measured door (counted) plus the staging doors. The
 * children's own calls ride their post-fork copies -- the
 * parent's ledger sees parent calls only. */
static long w25hs_mss(unsigned long addr, unsigned long size,
                      unsigned long flags)
{
    w25hs_n_ss++;
    return w25hs_map(addr, size, flags);
}

static long w25hs_mp(unsigned long a, unsigned long len,
                     unsigned long prot)
{
    w25hs_n_mp++;
    return w25hs_mprotect(a, len, prot);
}

static long w25hs_um(unsigned long a, unsigned long len)
{
    w25hs_n_mm++;
    return w25hs_munmap(a, len);
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute printk
 * to the console, drop the console tty's RX echo -- BEFORE the
 * first counted marker. Identical ordering to the sibling
 * lanes' hush; the marks emit under the uncounted `w25xz`
 * prefix so a garbled byte can never bend the leg's per-stage
 * census. The initramfs cpio carries the /dev, /proc and /sys
 * mount-point dirs. */
static void w25hs_hush(struct w25_ln *ln)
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

/* Read a u64 from a live shadow-stack map. Under eno there is
 * no map; the caller gates on w25hs_eno. Plain loads of a
 * VM_SHADOW_STACK mapping are legal -- only stores fault. */
static unsigned long w25hs_ld(unsigned long p)
{
    return *(volatile unsigned long *)p;
}

/* wrf's child: a plain store into the parent's shadow map. The
 * kernel must SIGSEGV it; the exit code is the status tail the
 * parent prints. Never writes COM1. */
static void w25hs_child_store(void)
{
    *(volatile unsigned long *)w25hs_m = 0x55UL;
    w25_exit_group(60); /* reachable only if the store worked */
}

/* mpw's child: same store after the parent's PROT_WRITE claim. */
static void w25hs_child_store2(void)
{
    *(volatile unsigned long *)w25hs_m = 0x55UL;
    w25_exit_group(60);
}

/* frk's child: re-read the parent's token word; exit 0 iff the
 * bytes are identical in the child (shared anon mapping). */
static void w25hs_child_peek(void)
{
    unsigned long want = (w25hs_m + 4096) | 1;
    w25_exit_group(w25hs_ld(w25hs_m + 4088) == want ? 0 : 3);
}

/* _start's C receiver: no argv branch -- this persona has no
 * exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25hs_ln;
    long rc, r2, r3;
    long self;
    long cp;
    unsigned long tok;

    w25hs_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    w25hs_head(l, "ini");
    w25_ln_str(l, " pid=");
    w25hs_i64(l, self);
    w25_ln_str(l, " ppid=");
    w25hs_i64(l, w25_getppid());
    w25hs_tail(l, self == 1);

    /* dck -- the door check: flags=SET_TOKEN size=4096 addr=0.
     * Live: a base above 4G (MAP_ABOVE4G) and eno=0. Refusal:
     * -EOPNOTSUPP (95) or -ENOSYS (38); eno carries the rc so
     * every follow-on leg asserts the same refusal family. */
    rc = w25hs_mss(0, 4096, W25HS_SET_TOKEN);
    if (rc < 0)
        w25hs_eno = rc;
    else
        w25hs_m = (unsigned long)rc;
    w25hs_head(l, "dck");
    if (w25hs_eno) {
        w25_ln_str(l, " rc=");
        w25hs_i64(l, rc);
        w25_ln_str(l, " eno=1");
        w25hs_tail(l, rc == -(long)W25HS_EOPNOTSUPP ||
                      rc == -(long)W25HS_ENOSYS ||
                      rc == -(long)W25HS_EINVAL);
    } else {
        w25_ln_str(l, " m=");
        w25hs_hex(l, w25hs_m >> 32);
        w25_ln_str(l, " eno=0");
        w25hs_tail(l, w25hs_m >= 0x100000000UL &&
                      (w25hs_m & 0xfffUL) == 0);
    }

    /* flg -- the flag refusal: bits beyond SHADOW_STACK_SET_TOKEN
     * (0x1) are -EINVAL on a live door. Three probes: 0x2, -1,
     * 0xff; same-size 4096 on all. Under eno the door answers
     * the refusal rc before the flags parse -- record it. */
    rc = w25hs_mss(0, 4096, 0x2UL);
    r2 = w25hs_mss(0, 4096, ~0UL);
    r3 = w25hs_mss(0, 4096, 0xffUL);
    w25hs_head(l, "flg");
    w25_ln_str(l, " a=");
    w25hs_i64(l, rc);
    w25_ln_str(l, " b=");
    w25hs_i64(l, r2);
    w25_ln_str(l, " c=");
    w25hs_i64(l, r3);
    w25hs_tail(l, w25hs_eno
                  ? (rc == w25hs_eno && r2 == w25hs_eno &&
                     r3 == w25hs_eno)
                  : (rc == -(long)W25HS_EINVAL &&
                     r2 == -(long)W25HS_EINVAL &&
                     r3 == -(long)W25HS_EINVAL));

    /* sz0 -- size=0: flags=1 -> -ENOSPC (the set_tok && size<8
     * veto lands before the size-0 EINVAL in SYSCALL_DEFINE3);
     * flags=0 -> -EINVAL. */
    rc = w25hs_mss(0, 0, W25HS_SET_TOKEN);
    r2 = w25hs_mss(0, 0, 0);
    w25hs_head(l, "sz0");
    w25_ln_str(l, " t=");
    w25hs_i64(l, rc);
    w25_ln_str(l, " n=");
    w25hs_i64(l, r2);
    w25hs_tail(l, w25hs_eno
                  ? (rc == w25hs_eno && r2 == w25hs_eno)
                  : (rc == -(long)W25HS_ENOSPC &&
                     r2 == -(long)W25HS_EINVAL));

    /* sz7 -- size=7 flags=1: still the ENOSPC small-token veto
     * (8-aligned is checked at the token write; sub-8 sizes are
     * cut earlier). */
    rc = w25hs_mss(0, 7, W25HS_SET_TOKEN);
    w25hs_head(l, "sz7");
    w25_ln_str(l, " rc=");
    w25hs_i64(l, rc);
    w25hs_tail(l, w25hs_eno ? rc == w25hs_eno
                            : rc == -(long)W25HS_ENOSPC);

    /* na8 -- size=4097 (non-8-aligned) flags=1 -> -EINVAL: the
     * token write demands 8-alignment. */
    rc = w25hs_mss(0, 4097, W25HS_SET_TOKEN);
    w25hs_head(l, "na8");
    w25_ln_str(l, " rc=");
    w25hs_i64(l, rc);
    w25hs_tail(l, w25hs_eno ? rc == w25hs_eno
                            : rc == -(long)W25HS_EINVAL);

    /* alm -- size=4104 (8-aligned, non-page) flags=1 -> the map
     * rounds to 2 pages but the token lands at base+4104-8 =
     * base+4096, i.e. MID-MAP: token_offset is the raw size arg,
     * not the page-aligned length. Value = (base+4104)|1. */
    rc = w25hs_mss(0, 4104, W25HS_SET_TOKEN);
    tok = 0;
    if (rc > 0) {
        w25hs_ma = (unsigned long)rc;
        tok = w25hs_ld(w25hs_ma + 4096);
    }
    w25hs_head(l, "alm");
    if (rc > 0) {
        w25_ln_str(l, " m=");
        w25hs_hex(l, w25hs_ma >> 32);
        w25_ln_str(l, " tok=");
        w25hs_hex(l, tok >> 32);
        w25hs_tail(l, (w25hs_ma & 0xfffUL) == 0 &&
                      tok == ((w25hs_ma + 4104) | 1));
    } else {
        w25_ln_str(l, " rc=");
        w25hs_i64(l, rc);
        w25hs_tail(l, w25hs_eno && rc == w25hs_eno);
    }

    /* nt0 -- flags=0 size=4096: a real map with NO token; the
     * tail word reads zero. */
    rc = w25hs_mss(0, 4096, 0);
    tok = 0;
    if (rc > 0) {
        w25hs_m0 = (unsigned long)rc;
        tok = w25hs_ld(w25hs_m0 + 4088);
    }
    w25hs_head(l, "nt0");
    if (rc > 0) {
        w25_ln_str(l, " m=");
        w25hs_hex(l, w25hs_m0 >> 32);
        w25_ln_str(l, " last8=");
        w25hs_hex(l, tok);
        w25hs_tail(l, (w25hs_m0 & 0xfffUL) == 0 && tok == 0);
    } else {
        w25_ln_str(l, " rc=");
        w25hs_i64(l, rc);
        w25hs_tail(l, w25hs_eno && rc == w25hs_eno);
    }

    /* tok -- the dck map's restore token at base+4088:
     * (base+4096)|1 verbatim -- the switch-cap word rstors64
     * consumes. */
    tok = 0;
    if (!w25hs_eno && w25hs_m)
        tok = w25hs_ld(w25hs_m + 4088);
    w25hs_head(l, "tok");
    if (w25hs_eno) {
        w25_ln_str(l, " sk=eno");
        w25hs_tail(l, 1);
    } else {
        w25_ln_str(l, " v=");
        w25hs_hex(l, tok >> 32);
        w25hs_tail(l, tok == ((w25hs_m + 4096) | 1));
    }

    /* hg1 -- size=1<<40 flags=0 -> -ENOMEM: do_mmap fails the
     * huge request before the shstk tail runs. */
    rc = w25hs_mss(0, 1UL << 40, 0);
    w25hs_head(l, "hg1");
    w25_ln_str(l, " rc=");
    w25hs_i64(l, rc);
    w25hs_tail(l, w25hs_eno ? rc == w25hs_eno
                            : rc == -(long)W25HS_ENOMEM);

    /* ar4 -- addr=0x10000000 (below the MAP_ABOVE4G floor) ->
     * -ERANGE: the hint is range-vetoed before alignment. */
    rc = w25hs_mss(0x10000000UL, 4096, W25HS_SET_TOKEN);
    w25hs_head(l, "ar4");
    w25_ln_str(l, " rc=");
    w25hs_i64(l, rc);
    w25hs_tail(l, w25hs_eno ? rc == w25hs_eno
                            : rc == -(long)W25HS_ERANGE);

    /* ag4 -- addr=0x100000000 exactly: the 4G floor is INCLUSIVE
     * -- MAP_FIXED_NOREPLACE honors it verbatim. */
    rc = w25hs_mss(0x100000000UL, 4096, W25HS_SET_TOKEN);
    w25hs_head(l, "ag4");
    if (rc > 0) {
        w25_ln_str(l, " m=");
        w25hs_hex(l, (unsigned long)rc >> 32);
        w25hs_tail(l, (unsigned long)rc == 0x100000000UL);
    } else {
        w25_ln_str(l, " rc=");
        w25hs_i64(l, rc);
        w25hs_tail(l, w25hs_eno && rc == w25hs_eno);
    }

    /* ahu -- addr=0x700000000123 unaligned -> -EINVAL (the
     * alignment check runs before the collision scan). */
    rc = w25hs_mss(0x700000000123UL, 4096, W25HS_SET_TOKEN);
    w25hs_head(l, "ahu");
    w25_ln_str(l, " rc=");
    w25hs_i64(l, rc);
    w25hs_tail(l, w25hs_eno ? rc == w25hs_eno
                            : rc == -(long)W25HS_EINVAL);

    /* cl4 -- addr colliding the still-live dck map ->
     * -EEXIST (MAP_FIXED_NOREPLACE). */
    rc = w25hs_mss(w25hs_m ? w25hs_m : 0x200000000UL,
                   4096, W25HS_SET_TOKEN);
    w25hs_head(l, "cl4");
    w25_ln_str(l, " rc=");
    w25hs_i64(l, rc);
    w25hs_tail(l, w25hs_eno ? rc == w25hs_eno
                            : rc == -(long)W25HS_EEXIST);

    /* wrf -- a forked child does a plain store into the shadow
     * map: the kernel must SIGSEGV it (VM_SHADOW_STACK admits
     * only WRSS/INCSSP/restore-token stores). The child's death
     * status is the verdict: 139 = signal 11 + core flag. Under
     * eno there is no map -- the mark records sk=eno. */
    w25hs_wst = 0;
    if (!w25hs_eno) {
        cp = w25_fork();
        if (cp == 0)
            w25hs_child_store();
        w25hs_n_ch++;
        w25_wait4(cp, (int *)&w25hs_wst, 0);
    }
    w25hs_head(l, "wrf");
    if (w25hs_eno) {
        w25_ln_str(l, " sk=eno");
        w25hs_tail(l, 1);
    } else {
        w25_ln_str(l, " st=");
        w25hs_i64(l, w25hs_wst);
        w25hs_tail(l, (w25hs_wst & 0x7f) == 11);
    }

    /* mpw -- mprotect(map,4096,PROT_WRITE) returns 0 (the PTE
     * claim is granted) yet a child's store STILL faults: the
     * VM_SHADOW_STACK store policy survives the prot change. */
    rc = 0;
    w25hs_wst = 0;
    if (!w25hs_eno) {
        rc = w25hs_mp(w25hs_m, 4096, W25HS_PROT_WRITE);
        cp = w25_fork();
        if (cp == 0)
            w25hs_child_store2();
        w25hs_n_ch++;
        w25_wait4(cp, (int *)&w25hs_wst, 0);
    }
    w25hs_head(l, "mpw");
    if (w25hs_eno) {
        w25_ln_str(l, " sk=eno");
        w25hs_tail(l, 1);
    } else {
        w25_ln_str(l, " mp=");
        w25hs_i64(l, rc);
        w25_ln_str(l, " st=");
        w25hs_i64(l, w25hs_wst);
        w25hs_tail(l, rc == 0 && (w25hs_wst & 0x7f) == 11);
    }

    /* unm -- munmap the nt0 map: the shadow VMA tears down like
     * any private anon map. Under eno there is no map -- the
     * mark records sk=eno. */
    rc = 0;
    if (!w25hs_eno)
        rc = w25hs_um(w25hs_m0, 4096);
    w25hs_head(l, "unm");
    if (w25hs_eno) {
        w25_ln_str(l, " sk=eno");
        w25hs_tail(l, 1);
    } else {
        w25_ln_str(l, " rc=");
        w25hs_i64(l, rc);
        w25hs_tail(l, rc == 0);
    }

    /* frk -- a forked child re-reads the parent's token word:
     * the shadow map is shared-anon across fork (MAP_PRIVATE but
     * CoW-less VM flag), the token bytes carry over. */
    w25hs_wst = 0;
    if (!w25hs_eno) {
        cp = w25_fork();
        if (cp == 0)
            w25hs_child_peek();
        w25hs_n_ch++;
        w25_wait4(cp, (int *)&w25hs_wst, 0);
    }
    w25hs_head(l, "frk");
    if (w25hs_eno) {
        w25_ln_str(l, " sk=eno");
        w25hs_tail(l, 1);
    } else {
        w25_ln_str(l, " st=");
        w25hs_i64(l, (w25hs_wst >> 8) & 0xff);
        w25hs_tail(l, ((w25hs_wst >> 8) & 0xff) == 0);
    }

    /* cnt -- the door-call ledger + the children count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hs cnt ss=");
    w25_ln_u32(l, w25hs_n_ss);
    w25_ln_str(l, " mp=");
    w25_ln_u32(l, w25hs_n_mp);
    w25_ln_str(l, " mm=");
    w25_ln_u32(l, w25hs_n_mm);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25hs_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted stage's
     * name iff its verdict bit held (each mark parked on a
     * miss, so reaching here means all held). */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25hs all");
    w25_ln_str(l, " ini dck flg sz0 sz7 na8 alm nt0 tok hg1");
    w25_ln_str(l, " ar4 ag4 ahu cl4 wrf mpw unm frk cnt");
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the carrier
     * can finish the wire read and tear down. */
    w25hs_park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * passes the stack pointer to w25_entry and sets call-site
 * parity by hand. */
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
