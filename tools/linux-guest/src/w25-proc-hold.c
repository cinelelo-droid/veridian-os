/* w25-proc-hold -- the held child for the w25-process-lifecycle
 * lane. Runs as /bin/w25hold inside the packed cpio, reached ONLY
 * through the parent's second fork+execve.
 *
 * Sequence: block on the go-pipe (fd 7, dup2'd by the parent
 * before execve -- the wire-order serializer: the parent's fork2
 * line is already on the wire before the go-byte releases this
 * side), print getpid/getppid once, then push the ack-byte back
 * down the ack-pipe (fd 9) so the parent's `w25pl done` line
 * provably follows the hold marker -- data-flow ordering, not a
 * clock guess. Then park in pause() forever: its job is
 * persistence, not exit -- while the parent idles at the park the
 * leg's halt-bound task census walks the guest's task list and
 * finds this process as a live task_struct (comm=w25hold),
 * kernel-side verification that a fork+execve'd product is a real
 * task, printed by the model, not the guest.
 *
 * Emit discipline: COM1-raw only, whole lines in one pass (the
 * w19p discipline -- /dev/console writes byte-interleave on this
 * carrier; printk is muted and tty echo is off by the time this
 * child runs). -nostdlib static binary (the radix-12 payload
 * budget cannot carry glibc statics) -- every call is a direct
 * x86_64 syscall via w25-proc-uart.h.
 */
#include "w25-proc-uart.h"

#define W25_FD_GO  7
#define W25_FD_ACK 9

void w25_main(void)
{
    static struct w25_ln ln;
    char byte = 0;

    w25_ln_reset(&ln);

    /* Park on the go-pipe until the parent's fork2 line is on the
     * wire. */
    w25_read(W25_FD_GO, &byte, 1);

    w25_ln_str(&ln, "veridian-ldd guest: w25ph hold pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* Ack back: the parent's done line blocks on this byte. */
    w25_write(W25_FD_ACK, "h", 1);

    for (;;)
        w25_pause();
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
