/* veridian-ldd w25-seccomp -- per-syscall enforcement verdicts in the
 * guest, proved by a pid-1 persona.
 *
 * Extends the raw-syscall door (w25-proc-uart.h) with the seccomp
 * ABI this lane's persona exercises end to end:
 *
 *   - nr 157 prctl (5-arg shape -- the shared door declares no
 *     w25_prctl): PR_SET_NO_NEW_PRIVS (38) arms the privilege gate a
 *     seccomp filter install needs on an unprivileged process, and
 *     PR_SET_SECCOMP (22, arg SECCOMP_MODE_FILTER=2) installs a cBPF
 *     program through the classic door.
 *   - nr 317 seccomp: SECCOMP_SET_MODE_FILTER (1) installs the same
 *     struct sock_fprog through the modern door; flags must be 0 or a
 *     SECCOMP_FILTER_FLAG_* bit. mode 255 is not a real mode ->
 *     -EINVAL; a cBPF program whose last insn jumps out of range ->
 *     -EINVAL (the kernel's own refusal, printed verbatim).
 *   - nr 13 rt_sigaction installing an SA_SIGINFO|SA_RESTORER
 *     handler on SIGSYS (31) so the SECCOMP_RET_TRAP verdict's
 *     siginfo frame is decoded in-process: si_code == SYS_SECCOMP
 *     (1), si_syscall = the filtered nr, si_arch =
 *     AUDIT_ARCH_X86_64 (0xc000003e). The kernel's rt_sigaction
 *     in-memory layout is {handler, flags, restorer, mask} -- NOT
 *     glibc's (mask-first); passing a userspace sigaction verbatim
 *     yields flags=0/restorer=NULL and the trapped SIGSYS kills the
 *     process instead of delivering siginfo.
 *   - The enforcement verdicts a cBPF program returns through
 *     SECCOMP_RET_ACTION (upper 16 bits of the u32 verdict):
 *     SECCOMP_RET_ERRNO|EPERM (0x00050001) makes the filtered
 *     syscall read -EPERM; SECCOMP_RET_TRAP (0x00030000) raises
 *     SIGSYS; SECCOMP_RET_KILL_PROCESS (0x80000000) kills the caller
 *     outright; SECCOMP_RET_ALLOW (0x7fff0000) passes.
 *
 * Filter shape: struct sock_filter {u16 code; u8 jt; u8 jf; u32 k},
 * packed into struct sock_fprog {u16 len; pad; filter*}. The loaded
 * program loads seccomp_data.nr (u32 @ offset 0 via
 * BPF_LD|BPF_W|BPF_ABS), BPF_JUMPs on the test nr (JEQ with jt=1 --
 * on a match skip ONE insn to the verdict; jf=0 falls through to
 * ALLOW), else returns SECCOMP_RET_ALLOW.
 *
 * Enforcement contract the persona rides: filters compose by
 * precedence -- every installed program runs on every syscall, the
 * most restrictive verdict wins (KILL_PROCESS > TRAP > ERRNO > ALLOW
 * -- lower ret value is more restrictive). A filter inherited across
 * fork binds the child with the parent's policy; once NNP is set the
 * inherited child may stack further filters but never relax one.
 * NO_NEW_PRIVS is one-way; a setuid by the privileged parent clears
 * nothing (the persona stays root; priv-drop games don't apply).
 *
 * -nostdlib, freestanding. No libc, no heap; syscall rc surface =
 * long (negative errno verbatim -- never reinterpreted). */
#ifndef VERIDIAN_W25_SECCOMP_UART_H
#define VERIDIAN_W25_SECCOMP_UART_H

#include "w25-proc-uart.h"

/* x86_64 syscall nrs the shared door does not declare. */
#define W25_SYS_rt_sigaction 13
#define W25_SYS_prctl        157
#define W25_SYS_seccomp      317
#define W25_SYS_getuid       102
#define W25_SYS_geteuid      107

/* prctl options + seccomp mode. */
#define W25_PR_SET_NO_NEW_PRIVS 38
#define W25_PR_SET_SECCOMP      22
#define W25_SECCOMP_MODE_FILTER 2

/* seccomp() operations. */
#define W25_SECCOMP_SET_MODE_FILTER 1

/* SIGSYS + the kernel rt_sigaction flag bits. SA_RESTORER must be
 * set by userspace on x86_64 and name a trampoline that invokes
 * rt_sigreturn (nr 15); without it the delivered SIGSYS frame
 * cannot return. */
#define W25_SIGSYS        31
#define W25_SA_SIGINFO    0x00000004UL
#define W25_SA_RESTORER   0x04000000UL

/* siginfo_t offsets the SA_SIGINFO handler decodes: si_signo @0,
 * si_errno @4, si_code @8, then the _sigsys payload:
 * si_call_addr @16 (8 bytes), si_syscall @24 (4 bytes),
 * si_arch @28 (4 bytes). si_code == 1 is SYS_SECCOMP. */
#define W25_SI_OFF_CODE   8
#define W25_SI_OFF_ADDR   16
#define W25_SI_OFF_NR     24
#define W25_SI_OFF_ARCH   28
#define W25_SYS_SECCOMP_CODE 1
#define W25_AUDIT_ARCH_X86_64 0xc000003eUL

/* seccomp_data.nr sits at offset 0 (u32). */
#define W25_SECCOMP_DATA_NR_OFF 0

/* cBPF opcodes used by the persona's programs. (0x16 would be
 * BPF_RET|BPF_A -- "return the accumulator" -- which turns every
 * verdict into "return nr", i.e. verdict ~0 == SECCOMP_RET_KILL;
 * the K operand is 0x00 so RET|K is 0x06.) */
#define W25_BPF_LD_W_ABS  (0x20)          /* BPF_LD|BPF_W|BPF_ABS */
#define W25_BPF_JMP_JEQ_K (0x15)          /* BPF_JMP|BPF_JEQ|BPF_K */
#define W25_BPF_JMP_JA    (0x05)          /* BPF_JMP|BPF_JA */
#define W25_BPF_RET_K     (0x06)          /* BPF_RET|BPF_K */

/* SECCOMP_RET_ACTION verdicts (upper 16 bits). */
#define W25_SECCOMP_RET_ALLOW        0x7fff0000UL
#define W25_SECCOMP_RET_TRAP         0x00030000UL
#define W25_SECCOMP_RET_ERRNO        0x00050000UL
#define W25_SECCOMP_RET_KILL_PROCESS 0x80000000UL
/* SECCOMP_RET_ERRNO|EPERM as a literal u32: data low16 = EPERM. */
#define W25_SECCOMP_RET_ERRNO_EPERM  (W25_SECCOMP_RET_ERRNO | W25_EPERM)

#define W25_EPERM 1
#define W25_EINVAL 22

/* struct sock_filter -- one cBPF insn (uapi). */
struct w25_sock_filter {
    unsigned short code;   /* opcode */
    unsigned char  jt;     /* jump-true offset */
    unsigned char  jf;     /* jump-false offset */
    unsigned int   k;      /* generic operand */
};

/* struct sock_fprog -- program descriptor passed to
 * prctl(PR_SET_SECCOMP) / seccomp(SECCOMP_SET_MODE_FILTER). */
struct w25_sock_fprog {
    unsigned short len;
    struct w25_sock_filter *filter;
};

/* Kernel rt_sigaction in-memory ABI (NOT glibc order):
 * {handler, flags, restorer, mask} -- mask is the LAST 8 bytes,
 * sigsetsize argument = 8. */
struct w25_kernel_sigaction {
    void (*handler)(int, void *, void *);
    unsigned long flags;
    void (*restorer)(void);
    unsigned long mask;
};

/* ---------- five-argument shapes ---------- */

/* prctl(option, arg2, arg3, arg4, arg5). */
static long w25_prctl(long option, long arg2, long arg3, long arg4, long arg5) {
    return w25_sc5(W25_SYS_prctl, option, arg2, arg3, arg4, arg5);
}

/* seccomp(unsigned int operation, unsigned int flags, void *args). */
static long w25_seccomp(long op, long flags, void *uargs) {
    return w25_sc3(W25_SYS_seccomp, op, flags, (long)uargs);
}

/* rt_sigaction(signo, act, oact, sigsetsize) -- sigsetsize is 8 on
 * x86_64 (one u64 mask word). */
static long w25_rt_sigaction(long sig, const struct w25_kernel_sigaction *act,
                             struct w25_kernel_sigaction *oact, long sigsetsize) {
    return w25_sc4(W25_SYS_rt_sigaction, sig, (long)act, (long)oact, sigsetsize);
}

static long w25_getuid(void)  { return w25_sc0(W25_SYS_getuid); }
static long w25_geteuid(void) { return w25_sc0(W25_SYS_geteuid); }

/* siginfo record the SIGSYS handler fills. Memory-only -- the
 * handler writes globals and returns; the persona prints the fields
 * after the trap returns to the trap site. */
struct w25_sigsys_rec {
    volatile long hits;     /* deliveries seen */
    volatile long code;     /* si_code (SYS_SECCOMP == 1) */
    volatile long addr_lo;  /* si_call_addr low 32 bits */
    volatile long addr_hi;  /* si_call_addr high 32 bits */
    volatile long nr;       /* si_syscall */
    volatile long arch;     /* si_arch (AUDIT_ARCH_X86_64) */
};

#endif /* VERIDIAN_W25_SECCOMP_UART_H */
