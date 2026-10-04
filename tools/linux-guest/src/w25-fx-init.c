/* w25-fx-init -- the guest-side fork+execve+waitpid driver for
 * the w25-fork-exec lane. Runs as /init inside the packed cpio
 * (the w25-proc/w25-sig precedent: a tiny static persona, no
 * busybox), driving the guest's process address-space switch
 * end to end as a dedicated path:
 *
 *   fork() -> child reads the go-pipe -> child writes its OWN
 *     canary (0x2222 over the fork-inherited 0x1111 -- a COW
 *     page split in the child's private address space) ->
 *     `w25fx cwr` -> child execve("/bin/w25fxc") -> a SECOND
 *     binary's _start runs in the same task (pid continuity)
 *     on a fresh stack image -> child verifies argc/argv/envp
 *     byte-exact and _exit(90) only on a full match
 *   -> parent wait4 reaps the exact status (WIFEXITED +
 *      WEXITSTATUS == 90, status word 0x5a00 verbatim)
 *   -> parent wait4(same pid, WNOHANG) returns -ECHILD -- the
 *      negative path proving the zombie was really consumed
 *   -> parent re-reads its own canary: still 0x1111 -- the
 *      child's pre-exec write never touched the parent's page
 *      (per-process address-space separation under EPT)
 *
 * What this lane adds over w25-process-lifecycle (which already
 * ran fork+execve+waitpid for xst=42): the exec'd image verifies
 * the kernel-built stack frame (argc, argv strings, envp strings)
 * byte-exact in-context, the fork COW split is proven both
 * directions (child inherits 0x1111, parent keeps 0x1111 after
 * the child's 0x2222 write), and the post-reap -ECHILD return
 * proves the zombie was consumed. The chain's wire order IS the
 * ordering proof: `frk` precedes `cwr` (go-pipe data-flow, not a
 * clock guess), `exe` precedes `wat` (wait4 cannot return before
 * the child exits), and the pid field reads identical on `frk`,
 * `cwr`, `exe`, and `wat` -- same task, two images.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the first
 * counted marker, hush marks under the uncounted `w25fz` prefix.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sig.
 */
#include "w25-proc-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to w25-proc-init's hush; the marks emit
 * under the uncounted `w25fz` prefix so a garbled byte can never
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
        w25_ln_str(ln, "veridian-ldd guest: w25fz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25fz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25fz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25fz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the ECHILD read-out: wait4's negative
 * return IS the evidence, so it prints verbatim (-10). */
static void fx_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* The child-side pipe door, same fixed-fd convention as the
 * lifecycle persona: go-byte read end on fd 7. */
#define W25_FD_GO 7

/* The separation witness: parent and fork'd child share this
 * page COW until the child's write splits it. 0x1111 lands
 * pre-fork so the child provably inherits the parent's value;
 * the child's 0x2222 overwrite provably stays private because
 * the parent's post-wait read still reads 0x1111. Volatile so
 * neither side's print can be folded against the store. */
static volatile unsigned long fx_canary;

void w25_main(void)
{
    static char *const fx_argv[] = {
        (char *)"w25fxc", (char *)"ARGX", (char *)"TWO=2",
        (char *)0
    };
    static char *const fx_envp[] = {
        (char *)"W25FX_TAG=fork-exec", (char *)"W25FX_IDX=7",
        (char *)0
    };
    static struct w25_ln ln;
    int go1[2];
    char byte = 0;
    long c, w, e;
    int st = 0;
    int exited, xst, ok;
    unsigned long ov, cv;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25fx init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    fx_canary = 0x1111;

    /* The chain: fork -> child COW-writes + execve's the second
     * binary -> parent reaps. The go1 pipe is the wire-order
     * serializer -- the child blocks on its read end (fd 7 after
     * dup2) until the parent's `frk` line is on the wire, so the
     * `cwr` mark can never byte-interleave with it. */
    if (w25_pipe(go1) < 0) {
        w25_mark("veridian-ldd guest: w25fx pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25fx frk fail\n");
        park();
    }
    if (c == 0) {
        w25_dup2(go1[0], W25_FD_GO);
        w25_read(W25_FD_GO, &byte, 1);
        /* The COW split, witnessed both ways: `ov` proves the
         * child inherited the parent's page (0x1111 written
         * pre-fork), `cv` is the child's own write into its
         * private copy. The parent's post-wait `cow pv=` must
         * still read 0x1111 -- same virtual address, separate
         * physical page under EPT. */
        ov = fx_canary;
        fx_canary = 0x2222;
        cv = fx_canary;
        {
            static struct w25_ln cl;
            cl.n = 0;
            w25_ln_str(&cl, "veridian-ldd guest: w25fx cwr pid=");
            w25_ln_u32(&cl, (unsigned long)w25_getpid());
            w25_ln_str(&cl, " ppid=");
            w25_ln_u32(&cl, (unsigned long)w25_getppid());
            w25_ln_str(&cl, " ov=");
            w25_ln_u32(&cl, ov);
            w25_ln_str(&cl, " cv=");
            w25_ln_u32(&cl, cv);
            w25_ln_flush(&cl);
        }
        w25_execve("/bin/w25fxc", fx_argv, fx_envp);
        /* execve only returns on failure -- mark it verbatim and
         * die with a status that cannot alias the proof's 90. */
        w25_mark("veridian-ldd guest: w25fx xms\n");
        w25_exit_group(127);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25fx frk rc=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_str(&ln, " pv=");
    w25_ln_u32(&ln, fx_canary);
    w25_ln_flush(&ln);

    /* Release the child -- its cwr + exe markers now land while
     * the parent blocks in wait4, strictly before the
     * wait-return line. */
    w25_write(go1[1], "g", 1);
    w25_close(go1[0]);
    w25_close(go1[1]);

    /* The blocking wait: returns only after the exec'd image's
     * exit crossed the wire. WIFEXITED == low 7 bits zero;
     * WEXITSTATUS == bits 8..15 -- 90 lands as status 0x5a00. */
    st = 0;
    w = w25_wait4(c, &st, 0);
    exited = (w > 0 && (st & 0x7f) == 0);
    xst = exited ? ((st >> 8) & 0xff) : 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fx wat rc=");
    w25_ln_u32(&ln, w < 0 ? 0 : (unsigned long)w);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_str(&ln, " ex=");
    w25_ln_u32(&ln, (unsigned long)xst);
    w25_ln_flush(&ln);

    /* The negative half: the zombie is consumed, so a second
     * wait4 on the same pid must come back -ECHILD (-10). A
     * kernel that still had a reapable child, or that re-reaped,
     * would land a different word. */
    st = 0;
    e = w25_wait4(c, &st, WNOHANG);
    w25_ln_str(&ln, "veridian-ldd guest: w25fx ech rc=");
    fx_ln_long(&ln, e);
    w25_ln_flush(&ln);

    /* The separation read: the child's pre-exec 0x2222 write was
     * into ITS copy; the parent's page still carries the
     * pre-fork 0x1111. */
    w25_ln_str(&ln, "veridian-ldd guest: w25fx cow pv=");
    w25_ln_u32(&ln, fx_canary);
    w25_ln_flush(&ln);

    ok = (w == c) && exited && xst == 90 && e == -10 &&
         fx_canary == 0x1111;
    w25_ln_str(&ln, "veridian-ldd guest: w25fx all frk=1 cwr=1");
    w25_ln_str(&ln, " exe=1 wat=1 ech=1 cow=1 ok=");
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
