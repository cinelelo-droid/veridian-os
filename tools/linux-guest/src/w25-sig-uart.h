/* w25-sig-uart.h -- the signal-delivery layer over the shared
 * w25-proc-uart.h door: the rt_* signal syscalls, the kernel
 * sigaction ABI layout, and the restorer-trampoline constants the
 * w25-signal-delivery persona needs. Kept lane-local so the
 * process-lifecycle lane's pinned header stays byte-identical.
 *
 * x86_64 syscall numbers and the rt_sigaction uapi layout:
 *   sys_rt_sigaction(sig, act, oact, sigsetsize)   nr 13
 *   sys_rt_sigprocmask(how, set, oset, sigsetsize) nr 14
 *   sys_rt_sigreturn()                             nr 15
 *   sys_kill(pid, sig)                             nr 62
 * The kernel's sigaction for rt_sigaction is 32 bytes:
 *   sa_handler @0, sa_flags @8, sa_restorer @16, sa_mask @24
 * (one 8-byte mask word -- _NSIG_WORDS is 1 on x86_64), and
 * sigsetsize must be 8. SA_SIGINFO selects the three-argument
 * handler form (rdi=sig, rsi=siginfo_t*, rdx=ucontext*); si_signo
 * sits at offset 0 and si_code at offset 8 of siginfo_t, and a
 * kill(2)-origin delivery carries si_code == SI_USER == 0.
 * SA_RESTORER points the kernel's sigframe return at user code
 * that issues rt_sigreturn -- no libc is present to supply one.
 */
#ifndef W25_SIG_UART_H
#define W25_SIG_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_rt_sigaction   13
#define W25_SYS_rt_sigprocmask 14
#define W25_SYS_rt_sigreturn   15
#define W25_SYS_kill           62

#define W25_SIG_BLOCK   0
#define W25_SIG_UNBLOCK 1
#define W25_SIG_SETMASK 2

#define W25_SIGUSR1 10
#define W25_SIGSEGV 11

#define W25_SA_SIGINFO   0x00000004ul
#define W25_SA_RESTORER  0x04000000ul

/* bit index inside the single-word mask for signal n. */
#define W25_SIGBIT(n) (1ul << ((n) - 1))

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

static long w25_kill(long pid, int sig)
{
    return w25_sc2(W25_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

#endif /* W25_SIG_UART_H */
