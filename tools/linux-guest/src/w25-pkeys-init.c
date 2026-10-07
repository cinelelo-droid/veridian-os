/*
 * w25-pkeys-init.c -- the w25-pkeys lane guest persona. A
 * single-process -nostdlib static /init (plus one forked
 * child for the inheritance stage) that measures the
 * pkey_mprotect(2)/pkey_alloc(2)/pkey_free(2) doors -- x86_64
 * nrs 329/330/331, the FIRST dedicated memory-protection-keys
 * (PKU/MPK) surface as the measured object in the guest
 * (never called anywhere in the corpus).
 *
 * Rides the lane-local w25-pkeys-uart.h door over the frozen
 * shared w25-proc-uart.h (via the w25-pt-uart.h mid-layer)
 * and emits single-line marks over COM1, read back on the
 * host side by vmm_smoke's census arms. Every counted
 * `w25pk <stage>` mark emits ONLY after its own rc check;
 * aborts go out as `w25pk fail <stage>` (the fail token sits
 * between prefix and stage so a stage-name arm can never
 * alias it); the `w25xz` hush preamble is uncounted; COM1 is
 * written only here (the child reports over a pipe, never
 * the UART).
 *
 * Host-probe-derived verdict table (kernel/logs/w25-pkeys/
 * host-probe.log; 6.8.0-1061-aws, `sudo -n unshare -Urn`,
 * host has pku+ospke; cross-checked against v6.6 source --
 * mm/mprotect.c do_mprotect_pkey + arch/x86/include/asm/
 * pkeys.h + arch/x86/include/asm/mmu_context.h). The guest's
 * committed Alpine 6.6.14-0-virt bzImage carries NO pkey
 * doors at all (CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS
 * unset -- the SYSCALL_DEFINEs compile out, so every
 * 329/330/331 slot resolves to sys_ni_syscall), so the
 * MEASURED wire on this carrier is the eno family: -ENOSYS
 * on every call, every stage. The middle family this fork
 * also covers is the "no-OSPKE" ein wire a pkeys-enabled
 * kernel would emit under the VMM's flat CPUID (leaf7
 * ECX.PKU never advertised): pkey_allocation_map starts 0
 * (init_new_context's key0-reserve bit is OSPKE-gated) and
 * execute_only_pkey stays 0, which would make the wire
 * STATEFUL (first valid alloc burns bit0 -EINVAL, later
 * allocs -ENOSPC, frees -EINVAL everywhere). A full-PKU
 * host answers the live wire. `gpd` detects the family
 * first and every later verdict forks on it, so the wire
 * is the honest measured truth either way:
 *
 *   ini  pid=1 ppid=0 identity                                    (all)
 *   gpd  pkey_alloc(0,0) family detector              k>=1/-22/-38
 *        live: key >= 1 (freed inside); ein: the first valid
 *        alloc hits the OSPKE gate -EINVAL and burns map bit0
 *   afl  pkey_alloc(flags=1, 0)                         -22/-22/-38
 *   aiv  pkey_alloc(0, init_val=4)                      -22/-22/-38
 *        init_val outside PKEY_ACCESS_MASK
 *   alm  pkey_alloc(0, init_val=-1)                     -22/-22/-38
 *   afx  pkey_alloc(flags=-1, 0)                        -22/-22/-38
 *   aw1  pkey_alloc(0, DISABLE_ACCESS)               k>=1/-28/-38
 *   aw2  pkey_alloc(0, DISABLE_WRITE)                k>=1/-28/-38
 *   aw3  pkey_alloc(0, ACCESS|WRITE)                 k>=1/-28/-38
 *   axh  exhaustion loop x17                   n=15,-28/0,-28/0,-38
 *        live: keys 1..15 then -ENOSPC; ein: all -28 (map
 *        already burned by gpd)
 *   af1  alloc(0,0) + free(rc|7)                 k>=1,0/-28,-22/-
 *        ein: -28 then free(7) -22; eno: -38/-38
 *   mpn  pkey_mprotect(buf,16K,PROT_READ,-1)             0/0/0
 *        pkey -1 = legacy mprotect on every family
 *   mp0  pkey_mprotect(buf,16K,RW,0)                     0/-22/-38
 *        live: key0 implicitly allocated; ein: key0 aliases
 *        execute_only 0 so is_allocated(0) is always false
 *   mpa  alloc + mprotect(buf,RW,key)            k>=1,0/-28,-22/-
 *   mpu  pkey_mprotect(buf+123,4K,RW,7)               -22/-22/-22
 *        unaligned start precedes the pkey gate
 *   mpz  pkey_mprotect(buf,0,RW,15)                     0/0/0
 *        len 0 precedes the pkey gate
 *   mpg  pkey_mprotect(buf,16K,GROWSDOWN|GROWSUP,-2)  -22/-22/-22
 *   mpb  pkey_mprotect(unmapped,4K,RW,5)            -22/-22/-22
 *        the pkey gate precedes the vma walk
 *   mpv  pkey_mprotect(unmapped,4K,RW,-1)           -12/-12/-12
 *   mpo  pkey_mprotect(wrap,8K,RW,-1)               -12/-12/-12
 *   mpw  pkey_mprotect(wrap,8K,RW,7)                -12/-12/-12
 *        the wrap check precedes the pkey gate too
 *   mpi  pkey_mprotect(buf,4K,RW,16)                -22/-22/-22
 *   mpq  pkey_mprotect(buf,4K,RW,-2)                -22/-22/-22
 *   mpr  maps readback: R -> r--p -> RW            0,1,0/0,1,0/
 *        pv=1 = /proc/self/maps carries the r--p line for the
 *        lane range -- proof the mprotect really landed (the
 *        pkey doors stay unverifiable on ein, so the readback
 *        pins the -1 leg's real-vma effect)
 *   fr0  pkey_free(0)                                    0/-22/-38
 *        live frees the RESERVED default key (measured);
 *        ein: execute_only_pkey==0 makes it unallocated
 *   frd  alloc -> free -> free                    0,-22/-22,-22/-
 *        ein: kd -28, free(5) -22 twice; live: double-free -22
 *   f16  pkey_free(16)                                -22/-22/-22
 *   f9n  pkey_free(-9)                                -22/-22/-22
 *   fun  pkey_free(7) unallocated                   -22/-22/-22
 *   mpf  pkey_mprotect(buf,4K,RW,0) after fr0       -22/-22/-22
 *        live: proof the reserved-key free really took effect
 *   inh  fork: child free(k||1) + alloc             see marks
 *        live c1=0 c2>=0 (map inherited); ein c1=-22 c2=-22
 *        (the map is NOT inherited -- arch_dup_pkeys early-
 *        returns without OSPKE, so the child's own first
 *        valid alloc is -EINVAL too); ch=1
 *   cnt  ledger al=<pkey_alloc> fr=<pkey_free>
 *        mp=<pkey_mprotect> ch=<child reports>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-pkeys-uart.h"

/* The persona is single-threaded save for the inh child's
 * short pipe report; static arenas keep the stage buffers off
 * the stack. */
static struct w25_ln w25pk_ln;
static unsigned long w25pk_buf;      /* lane anon range       */
static long w25pk_ks[17];            /* axh exhaustion holds  */
static char w25pk_mb[32768];         /* /proc/self/maps read  */
static int w25pk_fam;                /* 1 live, 2 ein, 3 eno  */
static unsigned long w25pk_n_al;     /* pkey_alloc door calls */
static unsigned long w25pk_n_fr;     /* pkey_free door calls  */
static unsigned long w25pk_n_mp;     /* pkey_mprotect calls   */
static unsigned long w25pk_n_ch;     /* child pipe reports    */
static int w25pk_pfd[2];             /* inh report pipe       */

#define W25PK_HI_UNMAPPED 0x7ff000000000UL
#define W25PK_WRAP_ADDR   0xfffffffffffff000UL
#define W25PK_BUFLEN      16384UL

/* Family fork: ein carries the syscall bodies but no OSPKE;
 * eno lacks the doors entirely; anything else is live. */
static long w25pk_want(long ein, long live)
{
    if (w25pk_fam == 3)
        return -(long)W25PK_ENOSYS;
    if (w25pk_fam == 2)
        return ein;
    return live;
}

static void w25pk_park(void)
{
    for (;;)
        w25_pause();
}

static void w25pk_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pk fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25pk_park();
}

/* Every counted mark lands only after its own rc verdict.
 * mark_rc prints `w25pk <s> rc=<r> ok=<v>` and parks on a
 * mismatch. */
static void w25pk_mark_rc(struct w25_ln *l, const char *stage,
                          long rc, long want)
{
    int ok = (rc == want);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pk ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25pk_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25pk_park();
}

static void w25pk_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* The three doors with the ledger tally counted. */
static long w25pk_al(unsigned long flags, unsigned long init_val)
{
    w25pk_n_al++;
    return w25pk_pkey_alloc(flags, init_val);
}

static long w25pk_fr(long pkey)
{
    w25pk_n_fr++;
    return w25pk_pkey_free(pkey);
}

static long w25pk_mt(unsigned long addr, unsigned long len,
                     long prot, long pkey)
{
    w25pk_n_mp++;
    return w25pk_pkey_mprotect(addr, len, prot, pkey);
}

/* /proc/self/maps readback: does the line for the lane range
 * carry "r--p" as its perms? This is the only stage that
 * proves an mprotect really landed (vs. an rc-only claim). */
static int w25pk_pv(unsigned long base)
{
    long fd, got, i;
    char hx[13];
    int pfx;
    long v = (long)base;
    int j;

    fd = w25_open("/proc/self/maps", 0, 0);
    if (fd < 0)
        return -1;
    got = w25_read((int)fd, w25pk_mb, sizeof(w25pk_mb) - 1);
    w25_close((int)fd);
    if (got <= 0)
        return -2;
    w25pk_mb[got] = 0;

    /* hex digits of base, no leading zeros (maps prints the
     * same form). */
    for (j = 0; j < 12; j++) {
        int d = (int)((v >> ((11 - j) * 4)) & 0xf);
        hx[j] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
    hx[12] = 0;
    pfx = 0;
    while (hx[pfx] == '0' && pfx < 11)
        pfx++;

    for (i = 0; i < got; i++) {
        if (i == 0 || w25pk_mb[i - 1] == '\n') {
            int ok = 1;
            int n;
            for (n = pfx; n < 12; n++) {
                if (w25pk_mb[i + n - pfx] != hx[n]) {
                    ok = 0;
                    break;
                }
            }
            if (!ok || w25pk_mb[i + 12 - pfx] != '-')
                continue;
            /* skip to the first space then read the 4 perms */
            {
                long m = i + 12 - pfx + 1;
                while (m < got && w25pk_mb[m] != ' ')
                    m++;
                if (m + 4 < got && w25pk_mb[m + 1] == 'r' &&
                    w25pk_mb[m + 2] == '-' &&
                    w25pk_mb[m + 3] == '-' &&
                    w25pk_mb[m + 4] == 'p')
                    return 1;
            }
        }
    }
    return 0;
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the leg's
 * per-stage census. The initramfs cpio carries the /dev,
 * /proc and /sys mount-point dirs. */
static void w25pk_hush(struct w25_ln *ln)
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
    struct w25_ln *l = &w25pk_ln;
    long rc;
    int ok;

    w25pk_hush(l);

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk ini pid=");
        w25pk_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25pk_i64(l, ppid);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* The lane anon buffer the mprotect stages walk -- 16KiB
     * private anonymous mapping; the buffer pointer is
     * lane-stable for the whole run. */
    rc = w25_mmap(0, W25PK_BUFLEN, 3 /* PROT_READ|PROT_WRITE */,
                  0x22 /* MAP_PRIVATE|MAP_ANONYMOUS */, -1, 0);
    if (rc < 0)
        w25pk_fail(l, "map");
    w25pk_buf = (unsigned long)rc;

    /* gpd -- the family detector: the first valid pkey_alloc.
     * Live: a fresh key >= 1 (freed inside). Ein: the picked
     * key-0 PKRU write is refused by the missing OSPKE -- rc
     * -EINVAL, and map bit0 is left burned so every later
     * alloc is -ENOSPC. Eno: -38. */
    {
        long fr = -1;
        rc = w25pk_al(0, 0);
        if (rc >= 0) {
            w25pk_fam = 1;
            fr = w25pk_fr(rc);
        } else if (rc == -(long)W25PK_EINVAL) {
            w25pk_fam = 2;
        } else if (rc == -(long)W25PK_ENOSYS) {
            w25pk_fam = 3;
        }
        ok = (w25pk_fam != 0) && (w25pk_fam != 1 || fr == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk gpd rc=");
        w25pk_i64(l, rc);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* afl -- flags must be 0 (checked before the mm lock). */
    rc = w25pk_al(1, 0);
    w25pk_mark_rc(l, "afl", rc, w25pk_want(-(long)W25PK_EINVAL,
                                         -(long)W25PK_EINVAL));

    /* aiv -- init_val outside PKEY_ACCESS_MASK. */
    rc = w25pk_al(0, 4);
    w25pk_mark_rc(l, "aiv", rc, w25pk_want(-(long)W25PK_EINVAL,
                                         -(long)W25PK_EINVAL));

    /* alm -- init_val all-ones. */
    rc = w25pk_al(0, (unsigned long)-1);
    w25pk_mark_rc(l, "alm", rc, w25pk_want(-(long)W25PK_EINVAL,
                                         -(long)W25PK_EINVAL));

    /* afx -- flags all-ones. */
    rc = w25pk_al((unsigned long)-1, 0);
    w25pk_mark_rc(l, "afx", rc, w25pk_want(-(long)W25PK_EINVAL,
                                         -(long)W25PK_EINVAL));

    /* aw1 -- init_val DISABLE_ACCESS rides a real key on
     * live; on ein the map is already burned -> -ENOSPC. */
    {
        long k = w25pk_al(0, W25PK_PKEY_DISABLE_ACCESS);
        long want = w25pk_want(-(long)W25PK_ENOSPC, -2);
        ok = (w25pk_fam == 1) ? (k >= 1) : (k == want);
        if (w25pk_fam == 1)
            w25pk_fr(k);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk aw1 rc=");
        w25pk_i64(l, k);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* aw2 -- DISABLE_WRITE. */
    {
        long k = w25pk_al(0, W25PK_PKEY_DISABLE_WRITE);
        ok = (w25pk_fam == 1) ? (k >= 1)
                            : (k == w25pk_want(-(long)W25PK_ENOSPC, -2));
        if (w25pk_fam == 1)
            w25pk_fr(k);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk aw2 rc=");
        w25pk_i64(l, k);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* aw3 -- DISABLE_ACCESS|DISABLE_WRITE. */
    {
        long k = w25pk_al(0, W25PK_PKEY_ACCESS_MASK);
        ok = (w25pk_fam == 1) ? (k >= 1)
                            : (k == w25pk_want(-(long)W25PK_ENOSPC, -2));
        if (w25pk_fam == 1)
            w25pk_fr(k);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk aw3 rc=");
        w25pk_i64(l, k);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* axh -- exhaustion: 17 alloc tries either way (the tally
     * stays honest per family). Live: keys 1..15 then
     * -ENOSPC (key0 held). Ein: every call -ENOSPC (bit0
     * burned at gpd). */
    {
        int n = 0;
        long last = 0;
        int i;
        for (i = 0; i < 17; i++) {
            long k = w25pk_al(0, 0);
            if (k >= 0)
                w25pk_ks[n++] = k;
            else
                last = k;
        }
        for (i = 0; i < n; i++)
            w25pk_fr(w25pk_ks[i]);
        ok = (w25pk_fam == 1)
                 ? (n == 15 && last == -(long)W25PK_ENOSPC)
                 : (n == 0 &&
                    last == w25pk_want(-(long)W25PK_ENOSPC, 0));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk axh rc=");
        w25pk_i64(l, last);
        w25_ln_str(l, " n=");
        w25_ln_u32(l, (unsigned long)n);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* af1 -- alloc + free round trip; on ein the alloc is
     * -ENOSPC and the free falls back to key 7 (-EINVAL). */
    {
        long k = w25pk_al(0, 0);
        long fr = w25pk_fr(k >= 0 ? k : 7);
        long ek = w25pk_want(-(long)W25PK_ENOSPC, -2);
        long ef = w25pk_want(-(long)W25PK_EINVAL, -2);
        ok = (w25pk_fam == 1) ? (k >= 1 && fr == 0)
                            : (k == ek && fr == ef);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk af1 rc=");
        w25pk_i64(l, k);
        w25_ln_str(l, " fr=");
        w25pk_i64(l, fr);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* mpn -- pkey -1 is plain mprotect on every family:
     * pull the lane range down to PROT_READ. */
    rc = w25pk_mt(w25pk_buf, W25PK_BUFLEN, W25_PROT_READ, -1);
    w25pk_mark_rc(l, "mpn", rc, w25pk_want(0, 0));

    /* mp0 -- key 0 is the implicitly-allocated default on
     * live (rc 0, restores RW); on ein key0 aliases
     * execute_only_pkey so is_allocated(0) is false ->
     * -EINVAL. */
    rc = w25pk_mt(w25pk_buf, W25PK_BUFLEN,
                  W25_PROT_READ | W25_PROT_WRITE, 0);
    w25pk_mark_rc(l, "mp0", rc,
                  w25pk_want(-(long)W25PK_EINVAL, 0));

    /* mpa -- mprotect under a real allocated key. Ein: the
     * alloc is -ENOSPC and the mprotect -EINVAL (key 3). */
    {
        long kp = w25pk_al(0, 0);
        long mc = w25pk_mt(w25pk_buf, W25PK_BUFLEN,
                           W25_PROT_READ | W25_PROT_WRITE,
                           kp >= 0 ? kp : 3);
        long ek = w25pk_want(-(long)W25PK_ENOSPC, -2);
        long em = w25pk_want(-(long)W25PK_EINVAL, -2);
        ok = (w25pk_fam == 1) ? (kp >= 1 && mc == 0)
                            : (kp == ek && mc == em);
        if (w25pk_fam == 1)
            w25pk_fr(kp);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk mpa kp=");
        w25pk_i64(l, kp);
        w25_ln_str(l, " mc=");
        w25pk_i64(l, mc);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* mpu -- unaligned start precedes the pkey gate (key 7 is
     * unallocated everywhere -- the -EINVAL is the align
     * check's, not the pkey's). */
    rc = w25pk_mt(w25pk_buf + 123, 4096,
                  W25_PROT_READ | W25_PROT_WRITE, 7);
    w25pk_mark_rc(l, "mpu", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* mpz -- len 0 precedes the pkey gate: 0 even with the
     * never-valid key 15. */
    rc = w25pk_mt(w25pk_buf, 0, W25_PROT_READ | W25_PROT_WRITE,
                  15);
    w25pk_mark_rc(l, "mpz", rc, w25pk_want(0, 0));

    /* mpg -- GROWSDOWN|GROWSUP together is the first check. */
    rc = w25pk_mt(w25pk_buf, W25PK_BUFLEN,
                  (long)(W25PK_PROT_GROWSDOWN | W25PK_PROT_GROWSUP),
                  -2);
    w25pk_mark_rc(l, "mpg", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* mpb -- the pkey gate precedes the vma walk: unmapped
     * range + unallocated key 5 -> -EINVAL, not -ENOMEM. */
    rc = w25pk_mt(W25PK_HI_UNMAPPED, 4096,
                  W25_PROT_READ | W25_PROT_WRITE, 5);
    w25pk_mark_rc(l, "mpb", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* mpv -- unmapped range with the -1 passthrough: the vma
     * walk's -ENOMEM. */
    rc = w25pk_mt(W25PK_HI_UNMAPPED, 4096,
                  W25_PROT_READ | W25_PROT_WRITE, -1);
    w25pk_mark_rc(l, "mpv", rc, w25pk_want(-(long)W25PK_ENOMEM,
                                         -(long)W25PK_ENOMEM));

    /* mpo -- the wrap check: end <= start -> -ENOMEM. */
    rc = w25pk_mt(W25PK_WRAP_ADDR, 8192,
                  W25_PROT_READ | W25_PROT_WRITE, -1);
    w25pk_mark_rc(l, "mpo", rc, w25pk_want(-(long)W25PK_ENOMEM,
                                         -(long)W25PK_ENOMEM));

    /* mpw -- the wrap check precedes the pkey gate too:
     * wrap + unallocated key 7 still -> -ENOMEM. */
    rc = w25pk_mt(W25PK_WRAP_ADDR, 8192,
                  W25_PROT_READ | W25_PROT_WRITE, 7);
    w25pk_mark_rc(l, "mpw", rc, w25pk_want(-(long)W25PK_ENOMEM,
                                         -(long)W25PK_ENOMEM));

    /* mpi -- pkey >= arch_max_pkey. */
    rc = w25pk_mt(w25pk_buf, 4096,
                  W25_PROT_READ | W25_PROT_WRITE, 16);
    w25pk_mark_rc(l, "mpi", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* mpq -- pkey -2 (any pkey < -1). */
    rc = w25pk_mt(w25pk_buf, 4096,
                  W25_PROT_READ | W25_PROT_WRITE, -2);
    w25pk_mark_rc(l, "mpq", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* mpr -- the maps readback: drop to R via -1, confirm the
     * r--p line exists for the lane range, restore RW via -1.
     * pv=1 means the mprotect truly landed on the vma -- real
     * state, not just an rc. */
    {
        long rm = w25pk_mt(w25pk_buf, W25PK_BUFLEN,
                           W25_PROT_READ, -1);
        int pv = (rm == 0) ? w25pk_pv(w25pk_buf) : -1;
        long rw = w25pk_mt(w25pk_buf, W25PK_BUFLEN,
                           W25_PROT_READ | W25_PROT_WRITE, -1);
        ok = (w25pk_fam == 3)
            ? (rm == -(long)W25PK_ENOSYS &&
               pv == -1 && rw == -(long)W25PK_ENOSYS)
            : (rm == 0 && pv == 1 && rw == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk mpr rm=");
        w25pk_i64(l, rm);
        w25_ln_str(l, " pv=");
        w25pk_i64(l, pv);
        w25_ln_str(l, " rw=");
        w25pk_i64(l, rw);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* fr0 -- pkey_free(0): live frees the RESERVED default
     * key (rc 0, measured); ein refuses -EINVAL (key0 aliases
     * the execute_only slot so is_allocated never holds). */
    rc = w25pk_fr(0);
    w25pk_mark_rc(l, "fr0", rc,
                  w25pk_want(-(long)W25PK_EINVAL, 0));

    /* frd -- alloc -> free -> same free again: live gets the
     * double-free -EINVAL; ein is -EINVAL on both. (On live
     * kd can be 0 -- fr0 freed the reserved default key, so
     * bit0 is the first free slot here.) */
    {
        long kd = w25pk_al(0, 0);
        long f1 = w25pk_fr(kd >= 0 ? kd : 5);
        long f2 = w25pk_fr(kd >= 0 ? kd : 5);
        long ek = w25pk_want(-(long)W25PK_ENOSPC, -2);
        ok = (w25pk_fam == 1) ? (kd >= 0 && f1 == 0 &&
                               f2 == -(long)W25PK_EINVAL)
                            : (kd == ek &&
                               f1 == w25pk_want(-(long)W25PK_EINVAL,
                                                -2) &&
                               f2 == w25pk_want(-(long)W25PK_EINVAL,
                                                -2));
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25pk frd kd=");
        w25pk_i64(l, kd);
        w25_ln_str(l, " f1=");
        w25pk_i64(l, f1);
        w25_ln_str(l, " f2=");
        w25pk_i64(l, f2);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25pk_park();
    }

    /* f16 -- key at/above arch_max_pkey. */
    rc = w25pk_fr(16);
    w25pk_mark_rc(l, "f16", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* f9n -- negative key. */
    rc = w25pk_fr(-9);
    w25pk_mark_rc(l, "f9n", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* fun -- free of a key that was never allocated. */
    rc = w25pk_fr(7);
    w25pk_mark_rc(l, "fun", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* mpf -- post-free proof: pkey_mprotect(pkey=0) after fr0.
     * Live: key0 was really freed -> -EINVAL (the dealloc
     * took effect). Ein/eno: -EINVAL for other causes. */
    rc = w25pk_mt(w25pk_buf, 4096,
                  W25_PROT_READ | W25_PROT_WRITE, 0);
    w25pk_mark_rc(l, "mpf", rc,
                  w25pk_want(-(long)W25PK_EINVAL,
                             -(long)W25PK_EINVAL));

    /* inh -- fork inheritance: arm a held key in the parent
     * (live: alloc'd; ein/eno: refused), fork, let the child
     * free the armed key and alloc one of its own, report
     * both rcs over the pipe. On ein the child proves the
     * map is NOT inherited: arch_dup_pkeys early-returns
     * without OSPKE, so the child mm's pkey_allocation_map
     * stays zeroed and its FIRST valid alloc burns key0
     * -EINVAL on its own (the same -EINVAL the parent's own
     * first alloc took). */
    {
        long pk = w25pk_al(0, 0);
        long pr;
        pr = w25_pipe(w25pk_pfd);
        if (pr < 0)
            w25pk_fail(l, "ipipe");
        pr = w25_fork();
        if (pr < 0)
            w25pk_fail(l, "ifork");
        if (pr == 0) {
            /* Child: free the armed key and alloc a fresh one;
             * write the pair down the pipe. No COM1 here --
             * the parent owns the wire. */
            long cp[2];
            cp[0] = w25pk_pkey_free(pk >= 0 ? pk : 1);
            cp[1] = w25pk_pkey_alloc(0, 0);
            w25_write(w25pk_pfd[1], (const char *)cp, 16);
            w25_exit(0);
        }
        {
            long cp[2] = { -99, -99 };
            int st = 0;
            long got;
            int cok;
            w25_close(w25pk_pfd[1]);
            got = w25_read(w25pk_pfd[0], (char *)cp, 16);
            w25_wait4(pr, &st, 0);
            w25_close(w25pk_pfd[0]);
            if (w25pk_fam == 1)
                w25pk_fr(pk);
            w25pk_n_ch = 1;
            /* Live: c1=0 (the child's map copy carried the
             * armed key), c2>=0. Ein: c1=-22, c2=-22 (map
             * zeroed -- arch_dup_pkeys early-returns without
             * OSPKE -- so the child's first alloc -EINVALs).
             * Eno: -38/-38. */
            cok = (got == 16) &&
                  ((w25pk_fam == 1 &&
                    cp[0] == 0 && cp[1] >= 0) ||
                   (w25pk_fam == 2 &&
                    cp[0] == -(long)W25PK_EINVAL &&
                    cp[1] == -(long)W25PK_EINVAL) ||
                   (w25pk_fam == 3 &&
                    cp[0] == -(long)W25PK_ENOSYS &&
                    cp[1] == -(long)W25PK_ENOSYS));
            w25_ln_reset(l);
            w25_ln_str(l, "veridian-ldd guest: w25pk inh rc=");
            w25pk_i64(l, pk);
            w25_ln_str(l, " c1=");
            w25pk_i64(l, cp[0]);
            w25_ln_str(l, " c2=");
            w25pk_i64(l, cp[1]);
            w25_ln_str(l, " ch=");
            w25_ln_u32(l, (unsigned long)w25pk_n_ch);
            w25_ln_str(l, " ok=");
            w25_ln_u32(l, cok ? 1 : 0);
            w25_ln_flush(l);
            if (!cok)
                w25pk_park();
        }
    }

    /* cnt -- the door ledger: pkey_alloc / pkey_free /
     * pkey_mprotect call counts plus the child report count.
     * The child's own doors run off the tally (private map). */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pk cnt al=");
    w25_ln_u32(l, w25pk_n_al);
    w25_ln_str(l, " fr=");
    w25_ln_u32(l, w25pk_n_fr);
    w25_ln_str(l, " mp=");
    w25_ln_u32(l, w25pk_n_mp);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25pk_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25pk all");
    w25pk_all(l, "ini", 1);
    w25pk_all(l, "gpd", 1);
    w25pk_all(l, "afl", 1);
    w25pk_all(l, "aiv", 1);
    w25pk_all(l, "alm", 1);
    w25pk_all(l, "afx", 1);
    w25pk_all(l, "aw1", 1);
    w25pk_all(l, "aw2", 1);
    w25pk_all(l, "aw3", 1);
    w25pk_all(l, "axh", 1);
    w25pk_all(l, "af1", 1);
    w25pk_all(l, "mpn", 1);
    w25pk_all(l, "mp0", 1);
    w25pk_all(l, "mpa", 1);
    w25pk_all(l, "mpu", 1);
    w25pk_all(l, "mpz", 1);
    w25pk_all(l, "mpg", 1);
    w25pk_all(l, "mpb", 1);
    w25pk_all(l, "mpv", 1);
    w25pk_all(l, "mpo", 1);
    w25pk_all(l, "mpw", 1);
    w25pk_all(l, "mpi", 1);
    w25pk_all(l, "mpq", 1);
    w25pk_all(l, "mpr", 1);
    w25pk_all(l, "fr0", 1);
    w25pk_all(l, "frd", 1);
    w25pk_all(l, "f16", 1);
    w25pk_all(l, "f9n", 1);
    w25pk_all(l, "fun", 1);
    w25pk_all(l, "mpf", 1);
    w25pk_all(l, "inh", w25pk_n_ch == 1);
    w25pk_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25pk_park();
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
