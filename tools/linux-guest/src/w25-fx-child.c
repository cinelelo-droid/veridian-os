/* w25-fx-child -- the exec'd second binary for the w25-fork-exec
 * lane. Runs as /bin/w25fxc inside the packed cpio, reached ONLY
 * through the forked child's execve() -- its `w25fx exe` marker
 * landing on the wire IS the exec proof, and the pid it prints
 * IS the fork rc the parent emitted: same task, new image.
 *
 * What it proves beyond "a second binary ran": the kernel-built
 * initial stack frame is walked and verified in-context --
 *   argc == 3
 *   argv = { "w25fxc", "ARGX", "TWO=2" }   (byte-exact strings,
 *                                           not just argc)
 *   envp = { "W25FX_TAG=fork-exec", "W25FX_IDX=7", NULL }
 * A wrong argv layout, a missing envp entry, or a garbled
 * string lands a non-90 exit code (91 argv-side, 92 envp-side)
 * that the parent's `w25fx wat` decode reads verbatim -- so the
 * single `ex=90` on the wire certifies the whole stack image,
 * not just "some child exited".
 *
 * Emit discipline: COM1-raw only, whole lines in one pass (the
 * w19p discipline -- printk is muted and tty echo off by the
 * time this image runs). -nostdlib static binary -- every call
 * is a direct x86_64 syscall via w25-proc-uart.h.
 */
#include "w25-proc-uart.h"

/* The stage ledger: the pre-exec image dup2'd the status
 * pipe's write end onto fd 8 before execve; fds persist
 * across the address-space switch (no CLOEXEC), so this
 * image's 'E' byte landing in the parent's drain is itself
 * fd-table-persistence-across-exec evidence. */
#define W25_FD_ST 8

static int fx_streq(const char *a, const char *b)
{
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

/* Entry stack layout at _start (x86_64 SysV): sp[0] = argc,
 * sp[1..argc] = argv pointers, sp[argc+1] = NULL, envp begins
 * at sp[argc+2] and is itself NULL-terminated. */
void w25_main(unsigned long *sp)
{
    static struct w25_ln ln;
    long argc = (long)sp[0];
    char **argv = (char **)&sp[1];
    char **envp = (char **)&sp[argc + 2];
    int aok, eok, code;

    w25_ln_reset(&ln);

    aok = argc == 3 &&
          fx_streq(argv[0], "w25fxc") &&
          fx_streq(argv[1], "ARGX") &&
          fx_streq(argv[2], "TWO=2");
    eok = envp[0] && envp[1] && !envp[2] &&
          fx_streq(envp[0], "W25FX_TAG=fork-exec") &&
          fx_streq(envp[1], "W25FX_IDX=7");

    w25_ln_str(&ln, "veridian-ldd guest: w25fx exe pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " argc=");
    w25_ln_u32(&ln, argc < 0 ? 0 : (unsigned long)argc);
    w25_ln_str(&ln, " aok=");
    w25_ln_u32(&ln, (unsigned long)aok);
    w25_ln_str(&ln, " eok=");
    w25_ln_u32(&ln, (unsigned long)eok);
    w25_ln_flush(&ln);

    /* Stage-confirm byte to the parent's ledger -- fd 8 came
     * through the execve open. Unconditional: the `exe` mark
     * fired whatever the verify verdict is. */
    w25_write(W25_FD_ST, "E", 1);

    code = aok ? (eok ? 90 : 92) : 91;
    w25_exit_group(code);
}

void _start(void)
{
    unsigned long *sp;
    __asm__ volatile("movq %%rsp, %0" : "=r"(sp));
    w25_main(sp);
    w25_exit_group(0);
}
