/* w25-proc-init -- the guest-side process-lifecycle driver for the
 * w25-process-lifecycle lane. Runs as /init inside the packed cpio
 * (the poweroff/cf9rst precedent: a tiny static persona, no
 * busybox), driving the guest's OWN userland process lifecycle for
 * the first time as a dedicated path:
 *
 *   fork() -> child execve("/bin/w25exit") -> child _exit(42)
 *     -> parent waitpid -> WIFEXITED + WEXITSTATUS==42 verified
 *     -> chain printed -> second fork+execve("/bin/w25hold") parked
 *
 * The wait-blocking proof is wire order: the child's `w25pc exit`
 * marker is emitted immediately before _exit(42), so a `w25pl wait`
 * return line can only land after it -- a waitpid that returned
 * early would print first. The WNOHANG probe (`wait0`) is the
 * honest-control half: it runs while the child is verifiably alive
 * (blocked on the go-pipe) and must return rc=0.
 *
 * PID/parentage honesty: getpid/getppid print on every side --
 * init is pid 1 ppid 0, both children must read ppid=1. The held
 * child (`w25hold`) stays alive at the park so the leg's task
 * census walks it as a live task_struct (comm=w25hold, kernel-
 * verified fork+exec persistence).
 *
 * Emit discipline (the w19p one): COM1-raw ONLY -- /dev/console
 * writes double the byte stream onto the same UART and the
 * carrier's [guest] line assembler merges the two writes
 * byte-interleaved. Kernel printk is muted and the console tty's
 * RX echo is dropped BEFORE the first marker (the leg stages
 * input scripts into the UART; echo-off leaves those bytes
 * queued-and-quiet), and every marker is one whole line emitted
 * in a single com1_raw pass.
 *
 * Two more interleave classes sit INSIDE the persona itself:
 * the hush marks can race residual kernel bytes (they run before
 * the mute lands), so they emit under the uncounted `w25pz`
 * prefix and never join the leg's census; and a parent's marker
 * can byte-interleave with a child's when both emit inside the
 * same scheduling window (each byte is its own port-IO exit --
 * observed verbatim: `w25pl fork rc=` and `w25pc exec pid=`
 * merged into one [guest] line). The serializer is a pipe, not a
 * sleep -- guest-time nanosleep elapses near-instantly on the
 * wire when the emulated clock outruns wall time: each child
 * blocks on its parent's go-byte, and the second child answers
 * with an ack-byte the parent waits for before `w25pl done`.
 * -nostdlib static binary (the payload window is one radix-12
 * store, 4096 slots: bzImage + initramfs must fit inside it, so a
 * glibc static persona cannot ship) -- every call is a direct
 * x86_64 syscall via w25-proc-uart.h.
 */
#include "w25-proc-uart.h"

/* Park /init forever -- pid 1 must not exit (the leg's exit stream
 * keeps flowing past a refused door). */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker. The
 * carrier's UART merges every COM1 byte; an in-flight kernel line
 * or a staged-script echo wedges between marker bytes (the
 * observed byte-interleave on w22's early runs). Same ordering
 * w25-blk-init uses; both marks go on the wire so the pin reads
 * the refusal paths verbatim. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    /* These first marks CAN race residual kernel bytes (they run
     * before the mute lands) -- they emit under the uncounted
     * `w25pz` prefix so a garbled byte can never bend the leg's
     * per-side census. The counted `w25pl` stream starts after. */
    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25pz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25pz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25pz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25pz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* The child-side pipe doors: the go-byte read end lands on fd 7
 * (dup2'd in the forked child before execve), and the hold child's
 * ack-byte write end lands on fd 9. Fixed numbers keep the exec'd
 * binaries free of argv parsing. */
#define W25_FD_GO  7
#define W25_FD_ACK 9

void w25_main(void)
{
    static char *const exit_argv[] = { (char *)"w25exit", (char *)0 };
    static char *const hold_argv[] = { (char *)"w25hold", (char *)0 };
    static char *const envp[] = { (char *)0 };
    static struct w25_ln ln;
    int go1[2], go2[2], ack2[2];
    char byte = 0;
    long c, w0, w, h;
    int st = 0;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* Parentage half 1: init's own identity -- pid 1, ppid 0. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pl init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* The lifecycle chain: fork, child execve's a DISTINCT binary,
     * child _exit(42), parent blocks in waitpid, decodes the
     * status. The fork rc IS the child pid. The go1 pipe is the
     * wire-order serializer -- the child blocks on its read end
     * (fd 7 after dup2) until the parent's own lines are on the
     * wire. */
    if (w25_pipe(go1) < 0) {
        w25_mark("veridian-ldd guest: w25pl pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25pl fork fail\n");
        park();
    }
    if (c == 0) {
        w25_dup2(go1[0], W25_FD_GO);
        w25_execve("/bin/w25exit", exit_argv, envp);
        /* execve only returns on failure -- mark it verbatim and
         * die with a status that cannot alias the proof's 42. */
        w25_mark("veridian-ldd guest: w25pc exec miss\n");
        w25_exit_group(127);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pl fork rc=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* The non-blocking probe: the child is alive past this point
     * by construction (it is parked on the go-pipe read), so rc=0
     * is the honest "no reapable status yet". */
    st = 0;
    w0 = w25_wait4(c, &st, WNOHANG);
    w25_ln_str(&ln, "veridian-ldd guest: w25pl wait0 rc=");
    w25_ln_u32(&ln, w0 < 0 ? 0 : (unsigned long)w0);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_flush(&ln);

    /* Release the child -- its exec+exit markers now land while
     * the parent blocks in wait4, strictly before the wait-return
     * line. */
    w25_write(go1[1], "g", 1);

    /* The blocking wait -- returns only after the child's exit
     * marker has already crossed the wire. wait4 status decode:
     * WIFEXITED == low 7 bits zero; WEXITSTATUS == bits 8..15. */
    st = 0;
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25pl wait rc=");
        w25_ln_u32(&ln, w < 0 ? 0 : (unsigned long)w);
        w25_ln_str(&ln, " st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " exited=");
        w25_ln_u32(&ln, (unsigned long)exited);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_flush(&ln);
        ok = (w == c) && exited && xst == 42;
    }
    w25_close(go1[0]);
    w25_close(go1[1]);

    /* Second child, held alive at the park: the leg's task census
     * walks it as comm=w25hold -- kernel-side proof the fork+exec
     * product persists as a real task_struct. go2 gates its emit
     * behind this side's fork2 line; ack2 makes the done line
     * provably follow the child's hold marker. */
    if (w25_pipe(go2) < 0 || w25_pipe(ack2) < 0) {
        w25_mark("veridian-ldd guest: w25pl pipe2 fail\n");
        park();
    }
    h = w25_fork();
    if (h == 0) {
        w25_dup2(go2[0], W25_FD_GO);
        w25_dup2(ack2[1], W25_FD_ACK);
        w25_execve("/bin/w25hold", hold_argv, envp);
        w25_mark("veridian-ldd guest: w25ph exec miss\n");
        w25_exit_group(127);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pl fork2 rc=");
    w25_ln_u32(&ln, h < 0 ? 0 : (unsigned long)h);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, h < 0 ? 0 : (unsigned long)h);
    w25_ln_flush(&ln);

    w25_write(go2[1], "g", 1);
    /* The child's ack-byte lands only after its hold marker is
     * already on the wire -- done ordering is data-flow, not a
     * clock guess. */
    w25_read(ack2[0], &byte, 1);
    w25_close(go2[0]);
    w25_close(go2[1]);
    w25_close(ack2[0]);
    w25_close(ack2[1]);

    w25_ln_str(&ln, "veridian-ldd guest: w25pl done fork=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_str(&ln, " wait=");
    w25_ln_u32(&ln, w < 0 ? 0 : (unsigned long)w);
    w25_ln_str(&ln, " hold=");
    w25_ln_u32(&ln, h < 0 ? 0 : (unsigned long)h);
    w25_ln_str(&ln, " xst=42 ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init is
 * required. Call main-equivalent and exit with its code. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
