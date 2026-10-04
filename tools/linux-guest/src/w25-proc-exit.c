/* w25-proc-exit -- the exec'd child for the w25-process-lifecycle
 * lane. Runs as /bin/w25exit inside the packed cpio, reached ONLY
 * through the parent's execve() -- its first marker line landing on
 * the wire IS the exec proof (a binary that was never linked into
 * /init is emitting).
 *
 * Sequence: block on the go-pipe (fd 7, dup2'd by the parent before
 * execve -- the wire-order serializer: the parent's fork-rc and
 * wait0 lines are already on the wire before the go-byte unblocks
 * this side, so the two emit windows can never byte-interleave).
 * Then print getpid/getppid (ppid must read 1 -- init is the
 * parent), print the exit marker, _exit(42). The exit marker sits
 * immediately before the syscall so its wire position brackets the
 * real exit: the parent's `w25pl wait` return can only print after
 * it.
 *
 * Emit discipline: COM1-raw only, whole lines in one pass (the
 * w19p discipline -- /dev/console writes byte-interleave on this
 * carrier; printk is muted and tty echo is off by the time this
 * child runs). -nostdlib static binary (the radix-12 payload
 * budget cannot carry glibc statics) -- every call is a direct
 * x86_64 syscall via w25-proc-uart.h.
 */
#include "w25-proc-uart.h"

#define W25_FD_GO 7

void w25_main(void)
{
    static struct w25_ln ln;
    char byte = 0;

    w25_ln_reset(&ln);

    /* Park on the go-pipe: the parent's fork-rc + wait0 lines are
     * on the wire before its go-byte releases this side. */
    w25_read(W25_FD_GO, &byte, 1);

    /* Parentage half 2: the child's own view -- pid is the fork rc
     * the parent printed, ppid must read the parent's 1. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pc exec pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    w25_mark("veridian-ldd guest: w25pc exit 42\n");
    w25_exit_group(42);
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
