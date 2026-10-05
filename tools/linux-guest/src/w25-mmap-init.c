/* w25-mmap-init -- the guest-side anonymous-mapping + page-fault
 * driver for the w25-mmap-fault lane. Runs as /init inside the
 * packed cpio (the w25-sig precedent: a tiny static persona, no
 * busybox), driving the guest kernel's mmap/mprotect + SIGSEGV
 * delivery path end to end for the first time as a dedicated
 * path:
 *
 *   rt_sigaction(SIGSEGV, SA_SIGINFO|SA_RESTORER handler)
 *     -> mmap(NULL, 4096, PROT_READ|PROT_WRITE,
 *             MAP_PRIVATE|MAP_ANONYMOUS) -- a fresh anonymous
 *        private mapping whose pages do not exist yet
 *     -> demand fault: write two bytes into the mapping, read
 *        them back -- the first access faults each fresh
 *        anonymous page in (the demand-fault leg)
 *     -> mprotect(map, len, PROT_NONE) -- the VMA stays mapped
 *        but every access class is now denied
 *     -> sigsetjmp'd probes: a byte LOAD at map+0x101 and a byte
 *        STORE at map+0x234 -- each is a real #PF that delivers
 *        SIGSEGV to the SA_SIGINFO handler; the handler decodes
 *        siginfo_t in-context (si_signo/si_code/si_addr), records
 *        the faulting address, and siglongjmps back over the
 *        faulting instruction
 *     -> the parent compares each handler-recorded si_addr to
 *        the probed address verbatim (byte-exact, not page-
 *        granular)
 *     -> mprotect back to PROT_READ|PROT_WRITE -> write/read
 *        verify, including the demand-phase byte still resident
 *        (same page, no remap)
 *     -> munmap(map, len) rc
 *   then the `w25mm all` aggregate and park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the first
 * counted marker, hush marks under the uncounted `w25mz` prefix.
 * The handler emits `dlv` through the same ioperm door (a
 * syscall in a user handler is legal); the parent emits `adr`
 * per probe after the longjmp landing. Every `all` stage field
 * is derived from a recorded event -- mmap pointer, delivery
 * count, si_addr verdicts, mprotect/munmap rcs -- so a
 * suppressed fault or a skipped probe changes a printed field.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sig.
 */
#include "w25-mmap-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-sig-init's hush; the marks emit
 * under the uncounted `w25mz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25mz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25mz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25mz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25mz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* A 16-nibble hex field for addresses (the 8-nibble shared
 * helper would clip a canonical 47-bit user address). */
static void w25mm_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* The handler-side evidence the parent reads after each longjmp
 * landing: `hit` counts deliveries, `got[]` records each
 * delivery's decoded si_addr, `sig`/`sno`/`code` the last
 * delivery's siginfo fields. Globals on purpose -- a
 * post-siglongjmp read observing the handler's writes is itself
 * part of the delivery proof. */
static volatile int w25mm_hit;
static volatile int w25mm_sig;
static volatile int w25mm_sno;
static volatile int w25mm_code;
static volatile unsigned long w25mm_got[4];
static volatile unsigned long w25mm_sink;
static struct w25_jb w25mm_jb;

/* SA_SIGINFO handler: (sig, siginfo_t*, ucontext_t*). Decodes
 * the fault payload in-context -- si_signo @0, si_code @8 (both
 * int), si_addr @16 (u64, the raw CR2) -- emits `dlv`, records
 * the faulting address, then siglongjmps back over the probe.
 * It never returns through rt_sigreturn: the abandoned frame is
 * POSIX-legal and the mask restore inside siglongjmp keeps
 * SIGSEGV deliverable for the next probe. */
static void w25mm_handler(int sig, void *info, void *uctx)
{
    struct w25_ln hl;
    const volatile int *si = (const volatile int *)info;
    const volatile unsigned long *sa =
        (const volatile unsigned long *)info;
    int sno = si ? si[0] : -1;
    int code = si ? si[2] : -1;
    unsigned long addr = sa ? sa[2] : 0;
    int h = w25mm_hit;
    (void)uctx;

    w25mm_sig = sig;
    w25mm_sno = sno;
    w25mm_code = code;
    if (h >= 0 && h < 4)
        w25mm_got[h] = addr;
    w25mm_hit = h + 1;

    hl.n = 0;
    w25_ln_str(&hl, "veridian-ldd guest: w25mm dlv sig=");
    w25_ln_u32(&hl, (unsigned long)(sig < 0 ? 0 : sig));
    w25_ln_str(&hl, " sno=");
    w25_ln_u32(&hl, (unsigned long)(sno < 0 ? 0 : sno));
    w25_ln_str(&hl, " code=");
    w25_ln_u32(&hl, (unsigned long)(code < 0 ? 0 : code));
    w25_ln_str(&hl, " addr=");
    w25mm_hex16(&hl, addr);
    w25_ln_flush(&hl);

    w25_siglongjmp(&w25mm_jb, 1);
}

/* The SA_RESTORER trampoline: provided for ABI parity with the
 * w25-sig precedent -- the siglongjmp design means a handler
 * `ret` never lands here. */
static void w25mm_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

void w25_main(void)
{
    unsigned long act[4];
    static struct w25_ln ln;
    long rc_act, rc_map, rc_ptn, rc_rw2, rc_unm;
    unsigned long map, exp0, exp1;
    volatile unsigned char *p;
    int dmd_ok, rw2_ok, ok;
    /* The esc/adr verdicts cross the setjmp'd probe boundary --
     * volatile so the landing path never reads a stale cached
     * copy (the setjmp clobber rule). */
    volatile int adr0_ok, adr1_ok;
    volatile int esc0 = 0, esc1 = 0;
    unsigned char rd0, rd1;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25mm init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* Install the SA_SIGINFO+SA_RESTORER handler FIRST -- every
     * later stage's fault must deliver into it. */
    act[0] = (unsigned long)w25mm_handler;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)w25mm_restorer;
    act[3] = 0;
    rc_act = w25_rt_sigaction(W25_SIGSEGV, act, (unsigned long *)0);
    w25_ln_str(&ln, "veridian-ldd guest: w25mm ins rc=");
    w25_ln_u32(&ln, rc_act < 0 ? 0 : (unsigned long)rc_act);
    w25_ln_flush(&ln);
    if (rc_act != 0) {
        w25_mark("veridian-ldd guest: w25mm ins fail\n");
        park();
    }

    /* The anonymous private mapping: no backing file, no pages
     * yet -- the first touch of each is a demand fault. */
    rc_map = w25_mmap(0, 4096, W25_PROT_READ | W25_PROT_WRITE,
                      W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    map = rc_map < 0 ? 0 : (unsigned long)rc_map;
    w25_ln_str(&ln, "veridian-ldd guest: w25mm map ptr=");
    w25mm_hex16(&ln, map);
    w25_ln_str(&ln, " len=4096 ok=");
    w25_ln_u32(&ln, (unsigned long)(map != 0));
    w25_ln_flush(&ln);
    if (map == 0) {
        w25_mark("veridian-ldd guest: w25mm map fail\n");
        park();
    }
    p = (volatile unsigned char *)map;

    /* Demand fault: the first write to a fresh anonymous page
     * faults it in; the read-back proves the faulted page is
     * mapped and holds data. Two edges of the page, both
     * derived -- the emitted `w*` name the bytes attempted,
     * the `r*` the bytes the faulted page read back. */
    p[0] = 0x5a;
    rd0 = p[0];
    p[4095] = 0xa5;
    rd1 = p[4095];
    dmd_ok = (rd0 == 0x5a && rd1 == 0xa5);
    w25_ln_str(&ln, "veridian-ldd guest: w25mm dmd w0=");
    w25_ln_u32(&ln, 0x5a);
    w25_ln_str(&ln, " r0=");
    w25_ln_u32(&ln, (unsigned long)rd0);
    w25_ln_str(&ln, " w1=");
    w25_ln_u32(&ln, 0xa5);
    w25_ln_str(&ln, " r1=");
    w25_ln_u32(&ln, (unsigned long)rd1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)dmd_ok);
    w25_ln_flush(&ln);

    /* Deny every access class on the still-mapped VMA. */
    rc_ptn = w25_mprotect(map, 4096, W25_PROT_NONE);
    w25_ln_str(&ln, "veridian-ldd guest: w25mm ptn rc=");
    w25_ln_u32(&ln, rc_ptn < 0 ? 0 : (unsigned long)rc_ptn);
    w25_ln_flush(&ln);
    if (rc_ptn != 0) {
        w25_mark("veridian-ldd guest: w25mm ptn fail\n");
        park();
    }

    /* Probe 0 -- a byte LOAD at map+0x101: a real #PF on a
     * PROT_NONE page; SIGSEGV must deliver into the handler,
     * which decodes si_addr (raw CR2, byte-exact) and longjmps
     * back. If the access does NOT fault, esc0 latches and the
     * verdict reads 0 -- a suppressed fault changes a field. */
    exp0 = map + 0x101;
    if (w25_sigsetjmp(&w25mm_jb) == 0) {
        w25mm_sink = *(volatile unsigned char *)exp0;
        esc0 = 1;
    }
    adr0_ok = (!esc0) && w25mm_hit >= 1 && w25mm_sig == W25_SIGSEGV &&
              w25mm_sno == W25_SIGSEGV && w25mm_got[0] == exp0;
    w25_ln_str(&ln, "veridian-ldd guest: w25mm adr n=0 exp=");
    w25mm_hex16(&ln, exp0);
    w25_ln_str(&ln, " got=");
    w25mm_hex16(&ln, w25mm_got[0]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)adr0_ok);
    w25_ln_flush(&ln);

    /* Probe 1 -- a byte STORE at map+0x234: the second delivery
     * proves the mask restore inside siglongjmp kept SIGSEGV
     * deliverable. */
    exp1 = map + 0x234;
    if (w25_sigsetjmp(&w25mm_jb) == 0) {
        *(volatile unsigned char *)exp1 = 0xa5;
        esc1 = 1;
    }
    adr1_ok = (!esc1) && w25mm_hit >= 2 && w25mm_sig == W25_SIGSEGV &&
              w25mm_sno == W25_SIGSEGV && w25mm_got[1] == exp1;
    w25_ln_str(&ln, "veridian-ldd guest: w25mm adr n=1 exp=");
    w25mm_hex16(&ln, exp1);
    w25_ln_str(&ln, " got=");
    w25mm_hex16(&ln, w25mm_got[1]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)adr1_ok);
    w25_ln_flush(&ln);

    /* Re-arm the mapping RW: the mprotect restores access, a new
     * store lands and reads back, and the demand-phase byte at
     * offset 0 still reads 0x5a -- the same faulted page, never
     * remapped. */
    rc_rw2 = w25_mprotect(map, 4096, W25_PROT_READ | W25_PROT_WRITE);
    if (rc_rw2 == 0) {
        p[0x234] = 0x3c;
        rd1 = p[0x234];
        rd0 = p[0];
    } else {
        rd1 = 0;
        rd0 = 0;
    }
    rw2_ok = (rc_rw2 == 0 && rd1 == 0x3c && rd0 == 0x5a);
    w25_ln_str(&ln, "veridian-ldd guest: w25mm rw2 rc=");
    w25_ln_u32(&ln, rc_rw2 < 0 ? 0 : (unsigned long)rc_rw2);
    w25_ln_str(&ln, " wr=");
    w25_ln_u32(&ln, 0x3c);
    w25_ln_str(&ln, " rd=");
    w25_ln_u32(&ln, (unsigned long)rd1);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, (unsigned long)rd0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rw2_ok);
    w25_ln_flush(&ln);
    if (rc_rw2 != 0) {
        w25_mark("veridian-ldd guest: w25mm rw2 fail\n");
        park();
    }

    /* The unmap rc -- the mapping is gone after this point.
     * Family parity with the other rc-carrying stages: a
     * failed munmap emits its own `unm fail` abort mark and
     * parks, so the census's `unm fail` exclusion is live and
     * the wire record of a failed unmap is never silent. */
    rc_unm = w25_munmap(map, 4096);
    w25_ln_str(&ln, "veridian-ldd guest: w25mm unm rc=");
    w25_ln_u32(&ln, rc_unm < 0 ? 0 : (unsigned long)rc_unm);
    w25_ln_flush(&ln);
    if (rc_unm != 0) {
        w25_mark("veridian-ldd guest: w25mm unm fail\n");
        park();
    }

    ok = rc_act == 0 && map != 0 && dmd_ok && rc_ptn == 0 &&
         w25mm_hit == 2 && adr0_ok && adr1_ok && rw2_ok &&
         rc_unm == 0;
    /* Every stage field is derived from a recorded event, never
     * a compile-time literal: `ins`/`ptn`/`unm` the syscall rcs,
     * `map` the returned pointer, `dmd` the read-back verdict,
     * `seg` the handler's own delivery count, `adr` the verified
     * si_addr verdicts, `rw2` the re-arm + persistence verdict. */
    w25_ln_str(&ln, "veridian-ldd guest: w25mm all ins=");
    w25_ln_u32(&ln, (unsigned long)(rc_act == 0));
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)(map != 0));
    w25_ln_str(&ln, " dmd=");
    w25_ln_u32(&ln, (unsigned long)dmd_ok);
    w25_ln_str(&ln, " ptn=");
    w25_ln_u32(&ln, (unsigned long)(rc_ptn == 0));
    w25_ln_str(&ln, " seg=");
    w25_ln_u32(&ln, (unsigned long)w25mm_hit);
    w25_ln_str(&ln, " adr=");
    w25_ln_u32(&ln, (unsigned long)(adr0_ok + adr1_ok));
    w25_ln_str(&ln, " rw2=");
    w25_ln_u32(&ln, (unsigned long)rw2_ok);
    w25_ln_str(&ln, " unm=");
    w25_ln_u32(&ln, (unsigned long)(rc_unm == 0));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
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
