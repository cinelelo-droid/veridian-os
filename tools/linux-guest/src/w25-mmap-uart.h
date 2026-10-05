/* w25-mmap-uart.h -- the memory-fault door over the shared
 * w25-proc-uart.h layer: the mmap/mprotect/munmap syscalls, the
 * rt_* signal syscalls, the kernel sigaction ABI layout, the
 * siginfo_t fault fields, and the setjmp/longjmp pair the
 * w25-mmap-fault persona's fault probes need. Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_mmap(addr, len, prot, flags, fd, off)          nr 9
 *   sys_mprotect(addr, len, prot)                      nr 10
 *   sys_munmap(addr, len)                              nr 11
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)       nr 13
 *   sys_rt_sigprocmask(how, set, oset, sigsetsize)     nr 14
 *   sys_rt_sigreturn()                                 nr 15
 * The kernel's sigaction for rt_sigaction is 32 bytes:
 *   sa_handler @0, sa_flags @8, sa_restorer @16, sa_mask @24
 * (one 8-byte mask word -- _NSIG_WORDS is 1 on x86_64), and
 * sigsetsize must be 8. SA_SIGINFO selects the three-argument
 * handler form (rdi=sig, rsi=siginfo_t*, rdx=ucontext*);
 * SA_RESTORER points the kernel's sigframe return at user code
 * that issues rt_sigreturn -- no libc is present to supply one.
 * siginfo_t on a #PF delivery: si_signo @0, si_errno @4,
 * si_code @8, then the _sigfault union's si_addr @16 (the raw
 * CR2 value -- byte-exact, not page-granular). si_code decodes
 * SEGV_MAPERR (1) for an unmapped address and SEGV_ACCERR (2)
 * for a protection fault (the PROT_NONE class this lane
 * exercises).
 *
 * The probe pair: w25_mm_setjmp saves callee-saved state +
 * return rip/rsp; w25_mm_longjmp restores it and jumps. The
 * sigsetjmp/siglongjmp wrappers add the signal-mask save and
 * restore through rt_sigprocmask so a handler that abandons its
 * frame (longjmp out, never rt_sigreturn) does not leave
 * SIGSEGV masked in the live task -- a second fault still
 * delivers. Abandoning the frame is POSIX-legal (longjmp from a
 * handler); the kernel-side frame is simply never resumed.
 */
#ifndef W25_MMAP_UART_H
#define W25_MMAP_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_mmap           9
#define W25_SYS_mprotect       10
#define W25_SYS_munmap         11
#define W25_SYS_rt_sigaction   13
#define W25_SYS_rt_sigprocmask 14
#define W25_SYS_rt_sigreturn   15

#define W25_PROT_NONE  0
#define W25_PROT_READ  1
#define W25_PROT_WRITE 2

#define W25_MAP_PRIVATE   0x02
#define W25_MAP_ANONYMOUS 0x20

#define W25_SIG_BLOCK   0
#define W25_SIG_UNBLOCK 1
#define W25_SIG_SETMASK 2

#define W25_SIGSEGV 11

#define W25_SA_SIGINFO   0x00000004ul
#define W25_SA_RESTORER  0x04000000ul

#define W25_SEGV_MAPERR 1
#define W25_SEGV_ACCERR 2

/* The sixth-argument syscall form mmap needs: fd on r8, offset
 * on r9. */
static inline long w25_sc6(long nr, unsigned long a1, unsigned long a2,
                           unsigned long a3, unsigned long a4,
                           unsigned long a5, unsigned long a6)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    register unsigned long r6 __asm__("r9") = a6;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5),
                                       "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

static long w25_mmap(unsigned long addr, unsigned long len, int prot,
                     int flags, long fd, unsigned long off)
{
    return w25_sc6(W25_SYS_mmap, addr, len, (unsigned long)prot,
                   (unsigned long)flags, (unsigned long)fd, off);
}

static long w25_mprotect(unsigned long addr, unsigned long len, int prot)
{
    return w25_sc3(W25_SYS_mprotect, addr, len, (unsigned long)prot);
}

static long w25_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25_SYS_munmap, addr, len);
}

static long w25_rt_sigaction(int sig, unsigned long act[4],
                             unsigned long oact[4])
{
    return w25_sc4(W25_SYS_rt_sigaction, (unsigned long)sig,
                   (unsigned long)act, (unsigned long)oact, 8);
}

static long w25_rt_sigprocmask(int how, const unsigned long *set,
                               unsigned long *oset)
{
    return w25_sc4(W25_SYS_rt_sigprocmask, (unsigned long)how,
                   (unsigned long)set, (unsigned long)oset, 8);
}

/* The probe jump buffer: saved rip/rsp plus every callee-saved
 * register and the pre-probe signal mask. */
struct w25_jb {
    unsigned long rip;
    unsigned long rbx;
    unsigned long rsp;
    unsigned long rbp;
    unsigned long r12;
    unsigned long r13;
    unsigned long r14;
    unsigned long r15;
    unsigned long mask;
};

/* Register-only setjmp/longjmp as file-scope asm -- the saved
 * rip is the caller's return address and the saved rsp is the
 * caller's stack as it was at the call, so a longjmp resumes
 * exactly where the matching setjmp returned, with the supplied
 * value in rax. */
__asm__(
".text\n"
".globl w25_mm_setjmp\n"
".type w25_mm_setjmp,@function\n"
"w25_mm_setjmp:\n"
"    movq (%rsp), %rax\n"
"    movq %rax, 0(%rdi)\n"
"    movq %rbx, 8(%rdi)\n"
"    leaq 8(%rsp), %rax\n"
"    movq %rax, 16(%rdi)\n"
"    movq %rbp, 24(%rdi)\n"
"    movq %r12, 32(%rdi)\n"
"    movq %r13, 40(%rdi)\n"
"    movq %r14, 48(%rdi)\n"
"    movq %r15, 56(%rdi)\n"
"    xorl %eax, %eax\n"
"    ret\n"
".size w25_mm_setjmp,.-w25_mm_setjmp\n"
".globl w25_mm_longjmp\n"
".type w25_mm_longjmp,@function\n"
"w25_mm_longjmp:\n"
"    movq %rsi, %rax\n"
"    testl %eax, %eax\n"
"    jnz 1f\n"
"    movl $1, %eax\n"
"1:\n"
"    movq 0(%rdi), %rdx\n"
"    movq 8(%rdi), %rbx\n"
"    movq 16(%rdi), %rsp\n"
"    movq 24(%rdi), %rbp\n"
"    movq 32(%rdi), %r12\n"
"    movq 40(%rdi), %r13\n"
"    movq 48(%rdi), %r14\n"
"    movq 56(%rdi), %r15\n"
"    jmpq *%rdx\n"
".size w25_mm_longjmp,.-w25_mm_longjmp\n");

int w25_mm_setjmp(struct w25_jb *jb);
void w25_mm_longjmp(struct w25_jb *jb, int val);

/* sigsetjmp: snapshot the live signal mask into the buffer
 * (rt_sigprocmask with a NULL set fills oset without changing
 * the mask), then take the register snapshot. returns_twice
 * keeps the caller's post-call state honest -- the second
 * return is the longjmp landing. */
static int __attribute__((noinline, returns_twice))
w25_sigsetjmp(struct w25_jb *jb)
{
    int r;
    w25_rt_sigprocmask(W25_SIG_BLOCK, (unsigned long *)0,
                       &jb->mask);
    r = w25_mm_setjmp(jb);
    return r;
}

/* siglongjmp: restore the setjmp-time mask FIRST (the abandoned
 * frame's live mask has the delivered signal added) so the
 * delivery path stays unmasked, then take the register jump.
 * Never returns. */
static void __attribute__((noinline, noreturn))
w25_siglongjmp(struct w25_jb *jb, int val)
{
    w25_rt_sigprocmask(W25_SIG_SETMASK, &jb->mask,
                       (unsigned long *)0);
    w25_mm_longjmp(jb, val);
    __builtin_unreachable();
}

#endif /* W25_MMAP_UART_H */
