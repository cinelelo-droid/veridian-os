/*
 * time-probe — the guest-side advancing-time probe the ext-time-e2e
 * lane names (e2e path: guest reads advancing time).
 *
 * FREESTANDING, by necessity (the lane's own carrier evidence): the
 * lane's first run carried a glibc-static helper and the guest died
 * after 43 user exits with zero [TIME-PROBE] bytes — glibc's CRT stack
 * probes walk below the exec-time stack mapping and this guest's first
 * ring-3 demand fault hits the entry-stack #DF class (w15-init-runs
 * named it verbatim: `error_entry+0x17` on a user VA -> `Fatal
 * exception in interrupt`). A freestanding helper needs no libc, no
 * CRT, and ~200 bytes of stack inside the argv/env/auxv page that
 * execve already mapped — the honest way to read the clock without
 * touching kernel/src (the #DF fix is a different lane's scope and an
 * ABI-adjacent kernel change this mission forbids without a DECISAO).
 *
 * It reads the guest clock twice back-to-back through BOTH delivery
 * paths the mission names:
 *
 *   - the vDSO clock_gettime entry (auxv AT_SYSINFO_EHDR -> ELF
 *     dynsym -> __vdso_clock_gettime) — the vDSO path; if the guest
 *     carries no vDSO the pair falls back to the raw syscall and the
 *     log says so verbatim;
 *   - the raw clock_gettime(2) syscall — the fallback path itself.
 *
 * Each path must show t2 > t1 (advance) at sane magnitude for a
 * back-to-back read (0 < delta < 60 s). A third pair per path brackets
 * a 100 ms nanosleep: its return is the TSC-deadline tick-delivery
 * proof (the wake needs the registered clockevent to fire) and the
 * delta must land at sleep scale (>= 50 ms, < 60 s). The verdict rides
 * CLOCK_MONOTONIC: on this guest the clocksource chain reaches
 * `clocksource: Switched to clocksource tsc`, so advancing reads +
 * a returning sleep are the end-to-end proof of the TSC-deadline tick
 * + timekeeping + vDSO chain -- or the lane records the verbatim bound
 * where the guest parked instead.
 *
 * Output: one [TIME-PROBE] line per observation plus a `done` verdict,
 * raw write(1) (the init console fd). Two invocation shapes:
 *
 *   - default: park forever afterwards (the non-exiting userspace
 *     form, runnable as an rdinit= target);
 *   - `--hook`: return after the verdict (the /init pre-shell hook).
 *
 * Build: cc -static -nostdlib -fno-builtin -fno-stack-clash-protection
 * -no-pie -O2 (the recipe post-build hook and the lane runner use
 * exactly these flags; -no-pie keeps the w15 init band
 * [0x40_0000, 0x4B_8000) semantics). Staged as usr/bin/time-probe.
 */
#include <stddef.h>
#include <stdint.h>

#define SYS_write 1
#define SYS_clock_gettime 228
#define SYS_nanosleep 35
#define SYS_getpid 39
#define SYS_exit 60

#define CLOCK_MONOTONIC 1
#define AT_NULL 0
#define AT_SYSINFO_EHDR 33

#define TIME_PROBE_MAX_DELTA_NS 60000000000LL
#define TIME_PROBE_SLEEP_NS 100000000LL
#define TIME_PROBE_MIN_SLEEP_DELTA_NS 50000000LL

struct timespec {
    long tv_sec;
    long tv_nsec;
};

typedef long (*vdso_clock_gettime_fn)(long, struct timespec *);

static long sys_call3(long n, long a, long b, long c)
{
    long ret;
    __asm__ volatile("syscall"
                     : "=a"(ret)
                     : "a"(n), "D"(a), "S"(b), "d"(c)
                     : "rcx", "r11", "memory");
    return ret;
}

static size_t str_len(const char *s)
{
    size_t n = 0;
    while (s[n])
        n++;
    return n;
}

static int str_eq(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

static void out(const char *s)
{
    sys_call3(SYS_write, 1, (long)s, (long)str_len(s));
}

static void out_u64(unsigned long long v)
{
    char buf[24];
    int i = 23;
    buf[i] = '\0';
    if (v == 0)
        buf[--i] = '0';
    while (v) {
        buf[--i] = (char)('0' + (v % 10));
        v /= 10;
    }
    out(&buf[i]);
}

static void out_i64(long long v)
{
    if (v < 0) {
        out("-");
        out_u64((unsigned long long)(-(v + 1)) + 1ULL);
    } else {
        out_u64((unsigned long long)v);
    }
}

static void out_hex(unsigned long v)
{
    char buf[19];
    int i = 18;
    static const char dig[] = "0123456789abcdef";
    buf[i] = '\0';
    if (v == 0)
        buf[--i] = '0';
    while (v) {
        buf[--i] = dig[v & 0xf];
        v >>= 4;
    }
    out("0x");
    out(&buf[i]);
}

static long long ts_ns(const struct timespec *ts)
{
    return (long long)ts->tv_sec * 1000000000LL + (long long)ts->tv_nsec;
}

static long read_monotonic_syscall(struct timespec *ts)
{
    return sys_call3(SYS_clock_gettime, CLOCK_MONOTONIC, (long)ts, 0);
}

/* ── the vDSO: dynsym walk for __vdso_clock_gettime ─────────────────── */
struct elf64_dyn {
    long d_tag;
    unsigned long d_un;
};

static unsigned long gnu_hash(const char *name)
{
    unsigned long h = 5381;
    while (*name) {
        h = (h << 5) + h + (unsigned char)*name;
        name++;
    }
    return h;
}

/* Resolve __vdso_clock_gettime in the mapped vDSO at `base`. The image
 * is linked at a high VA (0xffffffffff600000 on x86-64 kernel vDSOs,
 * 0 on some hosts' vDSOs), so every dynamic value is a link VA
 * translated with img_off = x - link_base and bounds-checked against
 * the PT_LOAD extent. DT_HASH (sysv) walk first -- the kernel vDSO
 * ships it and the host debug re-derived it as the table that carries
 * the symbol -- then DT_GNU_HASH as the secondary. Any doubt resolves
 * to 0 (the caller falls back to the raw syscall and says so). */
static vdso_clock_gettime_fn vdso_lookup(unsigned long base)
{
    const unsigned char *img = (const unsigned char *)base;
    unsigned long phoff, link_base = ~0UL, load_end = 0, span;
    unsigned short phentsize, phnum, i;
    unsigned long symtab_va = 0, strtab_va = 0;
    unsigned long sysv_hash_va = 0, gnu_hash_va = 0, syment = 24;
    const char *want = "__vdso_clock_gettime";

    if (!base || img[0] != 0x7f || img[1] != 'E' || img[2] != 'L'
        || img[3] != 'F')
        return 0;
    phoff = *(const unsigned long *)(img + 32);
    phentsize = *(const unsigned short *)(img + 54);
    phnum = *(const unsigned short *)(img + 56);

    for (i = 0; i < phnum; i++) {
        const unsigned char *ph = img + phoff + (unsigned long)i * phentsize;
        if (*(const unsigned int *)ph == 1) { /* PT_LOAD */
            unsigned long vaddr = *(const unsigned long *)(ph + 16);
            unsigned long memsz = *(const unsigned long *)(ph + 40);
            if (vaddr < link_base)
                link_base = vaddr;
            if (vaddr + memsz > load_end)
                load_end = vaddr + memsz;
        }
    }
    if (link_base == ~0UL || load_end <= link_base)
        return 0;
    span = load_end - link_base;
    if (span > 0x400000)
        return 0;

    for (i = 0; i < phnum; i++) {
        const unsigned char *ph = img + phoff + (unsigned long)i * phentsize;
        if (*(const unsigned int *)ph == 2) { /* PT_DYNAMIC */
            unsigned long vaddr = *(const unsigned long *)(ph + 16);
            const struct elf64_dyn *d;
            if (vaddr < link_base || vaddr - link_base + 16 > span)
                return 0;
            d = (const struct elf64_dyn *)(img + (vaddr - link_base));
            for (; d->d_tag != AT_NULL
                 && (unsigned long)(d + 1) <= (unsigned long)img + span;
                 d++) {
                switch (d->d_tag) {
                case 6: /* DT_SYMTAB */
                    symtab_va = d->d_un;
                    break;
                case 5: /* DT_STRTAB */
                    strtab_va = d->d_un;
                    break;
                case 4: /* DT_HASH */
                    sysv_hash_va = d->d_un;
                    break;
                case 0x6ffffef5: /* DT_GNU_HASH */
                    gnu_hash_va = d->d_un;
                    break;
                case 11: /* DT_SYMENT */
                    syment = d->d_un;
                    break;
                default:
                    break;
                }
            }
        }
    }
    if (symtab_va < link_base || strtab_va < link_base)
        return 0;
    symtab_va -= link_base;
    strtab_va -= link_base;
    if (symtab_va >= span || strtab_va >= span || syment == 0 || syment > 64)
        return 0;

    /* DT_HASH sysv walk: nbucket, nchain, buckets[], chain[] -- the
     * chain length is the symbol count, so the scan is bounded. */
    if (sysv_hash_va >= link_base && sysv_hash_va - link_base + 8 <= span) {
        const unsigned int *h = (const unsigned int *)(img + (sysv_hash_va - link_base));
        unsigned int nchain = h[1];
        unsigned int sym;

        if (nchain > 1 && nchain < 0x10000) {
            for (sym = 1; sym < nchain; sym++) {
                unsigned long s_off = symtab_va + (unsigned long)sym * syment;
                unsigned long n_off;
                const unsigned char *s;
                unsigned int st_name;

                if (s_off + 24 > span)
                    return 0;
                s = img + s_off;
                st_name = *(const unsigned int *)s;
                n_off = strtab_va + st_name;
                if (n_off + 24 > span)
                    continue;
                if (str_eq((const char *)(img + n_off), want)) {
                    unsigned long st_value = *(const unsigned long *)(s + 8);
                    if (st_value < link_base || st_value >= load_end)
                        return 0;
                    return (vdso_clock_gettime_fn)(base + (st_value - link_base));
                }
            }
        }
    }

    /* DT_GNU_HASH walk (secondary): nbuckets, symoffset, bloom_size,
     * bloom_shift, bloom[], buckets[], chain[]. */
    if (gnu_hash_va >= link_base && gnu_hash_va - link_base + 16 <= span) {
        const unsigned int *gh = (const unsigned int *)(img + (gnu_hash_va - link_base));
        unsigned int nbuckets = gh[0], symoffset = gh[1], bloom_size = gh[2];
        const unsigned long *bloom;
        const unsigned int *buckets, *chain;
        unsigned long h = gnu_hash(want);
        unsigned int b, sym, stop;

        if (!nbuckets || nbuckets > 0x10000 || !bloom_size
            || bloom_size > 0x1000)
            return 0;
        bloom = (const unsigned long *)(gh + 4);
        buckets = (const unsigned int *)(bloom + bloom_size);
        chain = buckets + nbuckets;
        if ((unsigned long)(chain + 2) - (unsigned long)img > span)
            return 0;
        b = buckets[h % nbuckets];
        if (b < symoffset)
            return 0;
        stop = symoffset + nbuckets + 0x1000; /* bounded walk */
        for (sym = b; sym < stop; sym++) {
            unsigned long s_off = symtab_va + (unsigned long)sym * syment;
            unsigned long n_off;
            const unsigned char *s;
            unsigned int st_name;

            if ((unsigned long)(chain + (sym - symoffset) + 1) - (unsigned long)img
                > span)
                return 0;
            if (s_off + 24 > span)
                return 0;
            s = img + s_off;
            st_name = *(const unsigned int *)s;
            n_off = strtab_va + st_name;
            if (n_off + 24 > span)
                continue;
            if (str_eq((const char *)(img + n_off), want)) {
                unsigned long st_value = *(const unsigned long *)(s + 8);
                if (st_value < link_base || st_value >= load_end)
                    return 0;
                return (vdso_clock_gettime_fn)(base + (st_value - link_base));
            }
            if (chain[sym - symoffset] & 1)
                break;
        }
    }
    return 0;
}

/* ── the probe pairs ────────────────────────────────────────────────── */
static vdso_clock_gettime_fn g_vdso;
static unsigned long g_vdso_base;

static long read_monotonic(int use_syscall, struct timespec *ts)
{
    if (!use_syscall && g_vdso)
        return g_vdso(CLOCK_MONOTONIC, ts);
    return read_monotonic_syscall(ts);
}

static void emit_pair(const char *label, int use_syscall, int *all_advance,
                      int *all_magnitude)
{
    struct timespec t1, t2;
    long long d1, d2, delta;
    int advance_ok, magnitude_ok;

    if (read_monotonic(use_syscall, &t1) != 0
        || read_monotonic(use_syscall, &t2) != 0) {
        out("[TIME-PROBE] ");
        out(label);
        out(" monotonic read failed\n");
        *all_advance = 0;
        *all_magnitude = 0;
        return;
    }
    d1 = ts_ns(&t1);
    d2 = ts_ns(&t2);
    delta = d2 - d1;
    advance_ok = delta > 0;
    magnitude_ok = delta > 0 && delta < TIME_PROBE_MAX_DELTA_NS;
    *all_advance = *all_advance && advance_ok;
    *all_magnitude = *all_magnitude && magnitude_ok;
    out("[TIME-PROBE] ");
    out(label);
    out(" monotonic t1_ns=");
    out_i64(d1);
    out(" t2_ns=");
    out_i64(d2);
    out(" delta_ns=");
    out_i64(delta);
    out(" advance_ok=");
    out_u64((unsigned long long)advance_ok);
    out(" magnitude_ok=");
    out_u64((unsigned long long)magnitude_ok);
    out("\n");
}

static void emit_sleep_pair(const char *label, int use_syscall, int *tick_ok)
{
    struct timespec t1, t2, req, rem;
    long long delta;
    long rc;

    if (read_monotonic(use_syscall, &t1) != 0) {
        out("[TIME-PROBE] ");
        out(label);
        out(" sleep t1 read failed\n");
        *tick_ok = 0;
        return;
    }
    req.tv_sec = 0;
    req.tv_nsec = TIME_PROBE_SLEEP_NS;
    rc = 0;
    for (;;) {
        long ret = sys_call3(SYS_nanosleep, (long)&req, (long)&rem, 0);
        if (ret >= 0)
            break;
        if (ret != -4) { /* -EINTR retried; anything else is a failed sleep */
            rc = -1;
            break;
        }
        req = rem;
    }
    if (read_monotonic(use_syscall, &t2) != 0) {
        out("[TIME-PROBE] ");
        out(label);
        out(" sleep t2 read failed\n");
        *tick_ok = 0;
        return;
    }
    delta = ts_ns(&t2) - ts_ns(&t1);
    if (rc != 0
        || !(delta >= TIME_PROBE_MIN_SLEEP_DELTA_NS
             && delta < TIME_PROBE_MAX_DELTA_NS)) {
        *tick_ok = 0;
    }
    out("[TIME-PROBE] ");
    out(label);
    out(" sleep delta_ns=");
    out_i64(delta);
    out(" sleep_rc=");
    out_i64(rc);
    out(" tick_scale_ok=");
    out_u64((unsigned long long)(rc == 0
                                 && delta >= TIME_PROBE_MIN_SLEEP_DELTA_NS
                                 && delta < TIME_PROBE_MAX_DELTA_NS));
    out("\n");
}

static unsigned long auxv_lookup(unsigned long type, unsigned long *auxv)
{
    unsigned long *a = auxv;
    while (a[0]) {
        if (a[0] == type)
            return a[1];
        a += 2;
    }
    return 0;
}

/* argv/envp/auxv off the caller's stack: after argv's NULL comes the
 * envp strings (skipped to their NULL), then the auxv pairs. */
static unsigned long *auxv_from_argv(long argc, char **argv)
{
    unsigned long *a = (unsigned long *)(argv + argc + 1);
    while (*a)
        a++;
    return a + 1;
}

void probe_main(long argc, char **argv)
{
    unsigned long *auxv = auxv_from_argv(argc, argv);
    unsigned long vdso_ehdr;
    int all_advance = 1, all_magnitude = 1, tick_ok = 1;
    int hook = 0;

    if (argc > 1 && argv[1] && str_eq(argv[1], "--hook"))
        hook = 1;

    vdso_ehdr = auxv_lookup(AT_SYSINFO_EHDR, auxv);
    g_vdso_base = vdso_ehdr;
    g_vdso = vdso_lookup(vdso_ehdr);

    out("[TIME-PROBE] start pid=");
    out_u64((unsigned long long)sys_call3(SYS_getpid, 0, 0, 0));
    out("\n");
    out("[TIME-PROBE] vdso AT_SYSINFO_EHDR=");
    out_hex(vdso_ehdr);
    out(" present=");
    out_u64((unsigned long long)(vdso_ehdr != 0));
    out(" resolved=");
    out_u64((unsigned long long)(g_vdso != 0));
    out("\n");

    if (g_vdso) {
        emit_pair("vdso", 0, &all_advance, &all_magnitude);
    } else {
        out("[TIME-PROBE] vdso clock_gettime absent -- syscall fallback "
            "armed for the libc-path pair\n");
        emit_pair("vdso(fallback-syscall)", 1, &all_advance,
                  &all_magnitude);
    }
    emit_pair("syscall", 1, &all_advance, &all_magnitude);
    if (g_vdso) {
        emit_sleep_pair("vdso", 0, &tick_ok);
    } else {
        emit_sleep_pair("vdso(fallback-syscall)", 1, &tick_ok);
    }
    emit_sleep_pair("syscall", 1, &tick_ok);

    out("[TIME-PROBE] done advance_ok=");
    out_u64((unsigned long long)all_advance);
    out(" magnitude_ok=");
    out_u64((unsigned long long)all_magnitude);
    out(" tick_ok=");
    out_u64((unsigned long long)tick_ok);
    out("\n");

    if (hook)
        sys_call3(SYS_exit, 0, 0, 0);

    /* park — non-exiting userspace by construction */
    for (;;) {
        struct timespec pause = { 60, 0 };
        sys_call3(SYS_nanosleep, (long)&pause, 0, 0);
    }
}

/* Naked entry: the C prologue would push registers before any rsp read,
 * corrupting the argc/argv parse (the segfault class this shape avoids),
 * so the frame setup is asm and the ABI-aligned call is all C sees. */
__attribute__((naked, noreturn)) void _start(void)
{
    __asm__ volatile(
        "xorl %%ebp, %%ebp\n\t"
        "movq (%%rsp), %%rdi\n\t"      /* argc */
        "leaq 8(%%rsp), %%rsi\n\t"     /* argv */
        "andq $-16, %%rsp\n\t"
        "call probe_main\n\t"
        "ud2\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
