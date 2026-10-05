/* w25-ptrace-uart.h -- the ptrace debugging door over the shared
 * w25-proc-uart.h layer: the ptrace/kill syscalls the w25-ptrace
 * persona needs, the PTRACE_* request ABI, the signal numbers the
 * stops carry, and the x86_64 user_regs_struct kernel struct.
 * Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_kill(pid, sig)                                 nr 62
 *   sys_ptrace(request, pid, addr, data)               nr 101
 *
 * The ptrace request ABI (uapi linux/ptrace.h + the x86_64
 * arch numbers): TRACEME 0 marks the caller traced by its real
 * parent; PEEKTEXT 1 / PEEKDATA 2 read one word of the tracee's
 * text/data at addr and copy it back through `data` -- a pointer
 * into the TRACER's own address space (generic_ptrace_peekdata
 * put_user()s the word there and returns 0; glibc's wrapper
 * passes a local and returns the word, the raw syscall does
 * not; -EIO is the kernel's copied!=size bound);
 * POKETEXT 4 / POKEDATA 5 write one word; CONT 7 resumes the
 * tracee delivering the signal in data (0 = none); SINGLESTEP 9
 * executes one user instruction and stops again with SIGTRAP;
 * GETREGS 12 copies the tracee's real user_regs_struct into the
 * data pointer; ATTACH 16 seizes pid (not yet the caller's
 * tracee) and produces a stop notification; DETACH 17 releases
 * the tracee back to free-run.
 *
 * Errno surfaces the legs record verbatim: -ESRCH (3) no such
 * process / not a tracee of ours, -EPERM (1) the target refuses
 * the seize (kernel threads and non-attachable tasks), -EIO (5)
 * the request the running kernel does not implement, -ENOSYS
 * (38) no ptrace door at all (the honest bound the `fail`
 * marks park on).
 *
 * Signals: SIGTRAP 5 rides the single-step stop, SIGSTOP 19 is
 * the job-control stop a raise() and an ATTACH's group-stop
 * notification carry.
 *
 * x86_64 struct user_regs_struct (uapi asm/ptrace.h): the
 * kernel fills 216 bytes, 27 u64 fields -- r15 @0, r14 @8,
 * r13 @16, r12 @24, rbp @32, rbx @40, r11 @48, r10 @56, r9 @64,
 * r8 @72, rax @80, rcx @88, rdx @96, rsi @104, rdi @112,
 * orig_rax @120, rip @128, cs @136, eflags @144, rsp @152,
 * ss @160, fs_base @168, gs_base @176, ds @184, es @192,
 * fs @200, gs @208. The persona reads rip/orig_rax/cs directly:
 * GETREGS is the real-register-state path, not a synthesized
 * struct.
 *
 * wait4 status encoding (a Linux wait status, not a ptrace
 * word): stopped iff (st & 0xff) == 0x7f, the stop signal sits
 * at (st >> 8) & 0xff; exited iff (st & 0x7f) == 0 with the
 * exit status at (st >> 8) & 0xff. A traced child's stops and
 * exits both report to the tracing parent without WUNTRACED.
 */
#ifndef W25_PTRACE_UART_H
#define W25_PTRACE_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_kill   62
#define W25_SYS_ptrace 101

#define W25_PTRACE_TRACEME    0
#define W25_PTRACE_PEEKTEXT   1
#define W25_PTRACE_PEEKDATA   2
#define W25_PTRACE_POKETEXT   4
#define W25_PTRACE_POKEDATA   5
#define W25_PTRACE_CONT       7
#define W25_PTRACE_SINGLESTEP 9
#define W25_PTRACE_GETREGS    12
#define W25_PTRACE_ATTACH     16
#define W25_PTRACE_DETACH     17

#define W25_SIGTRAP 5
#define W25_SIGSTOP 19

#define W25_EPERM  1
#define W25_ESRCH  3
#define W25_EIO    5
#define W25_ENOSYS 38

/* x86_64 user_regs_struct -- 216 bytes, offsets in the header
 * note. GETREGS copies the tracee's live set into this. */
struct w25_user_regs {
    unsigned long r15;         /* @0   */
    unsigned long r14;         /* @8   */
    unsigned long r13;         /* @16  */
    unsigned long r12;         /* @24  */
    unsigned long rbp;         /* @32  */
    unsigned long rbx;         /* @40  */
    unsigned long r11;         /* @48  */
    unsigned long r10;         /* @56  */
    unsigned long r9;          /* @64  */
    unsigned long r8;          /* @72  */
    unsigned long rax;         /* @80  */
    unsigned long rcx;         /* @88  */
    unsigned long rdx;         /* @96  */
    unsigned long rsi;         /* @104 */
    unsigned long rdi;         /* @112 */
    unsigned long orig_rax;    /* @120 */
    unsigned long rip;         /* @128 */
    unsigned long cs;          /* @136 */
    unsigned long eflags;      /* @144 */
    unsigned long rsp;         /* @152 */
    unsigned long ss;          /* @160 */
    unsigned long fs_base;     /* @168 */
    unsigned long gs_base;     /* @176 */
    unsigned long ds;          /* @184 */
    unsigned long es;          /* @192 */
    unsigned long fs;          /* @200 */
    unsigned long gs;          /* @208 */
};                             /* 216 total */

static long w25_kill(long pid, long sig)
{
    return w25_sc2(W25_SYS_kill, (unsigned long)pid,
                   (unsigned long)sig);
}

static long w25_ptrace(long req, long pid, unsigned long addr,
                       unsigned long data)
{
    return w25_sc4(W25_SYS_ptrace, (unsigned long)req,
                   (unsigned long)pid, addr, data);
}

#endif /* W25_PTRACE_UART_H */
