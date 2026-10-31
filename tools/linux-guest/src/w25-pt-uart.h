/* w25-pt-uart.h -- the thread door over the shared
 * w25-proc-uart.h layer: the clone/futex/TLS syscall numbers and
 * flags the w25-pthread persona needs, layered lane-local so the
 * pinned sibling headers (w25-proc-uart.h, w25-mmap-uart.h) stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_sched_yield()                                  nr 24
 *   sys_clone(flags, cstk, ptid, ctid, tls)            nr 56
 *   sys_exit(code)                                     nr 60
 *   sys_arch_prctl(code, addr)                         nr 158
 *   sys_gettid()                                       nr 186
 *   sys_futex(uaddr, op, val)                          nr 202
 *   sys_mmap(addr, len, prot, flags, fd, off)          nr 9
 *   sys_munmap(addr, len)                              nr 11
 *
 * The create door: x86_64 sys_clone carries five arguments --
 * rdi flags, rsi child_stack, rdx parent_tidptr,
 * r10 child_tidptr, r8 tls -- so it rides the five-arg wrapper
 * with child_tidptr on r10 and the tls pointer on r8 (the same
 * register layout the kernel's sys_clone reads). The flag set
 * is the NPTL create set verbatim: CLONE_VM (the address space
 * is shared -- "shared-memory visibility" is the honest
 * in-process form) | CLONE_FS | CLONE_FILES | CLONE_SIGHAND |
 * CLONE_SYSVSEM | CLONE_THREAD | CLONE_SETTLS (arg5 loads the
 * child's %fs base -- the TLS pointer the child verifies via
 * ARCH_GET_FS readback and an fs:0 load) | CLONE_PARENT_SETTID
 * (the kernel stores the new tid at *ptid before the create
 * returns) | CLONE_CHILD_CLEARTID (registers *ctid for the
 * exit-side write of 0 + futex wake -- it does NOT store the
 * tid at create; NPTL aims ptid and ctid at the same word so
 * the create store covers the join slot, here the parent
 * CAS-publishes it instead). The exit wake is mm-SHARED-keyed
 * (the clear_child_tid door keys on the mm), so join-side
 * waits must be FUTEX_WAIT shared -- a _PRIVATE wait on ctid
 * never sees the kernel's wake.
 *
 * The contended-mutex door: a pthread_mutex is a futex word.
 * lock() = cmpxchg 0->1 fast path, futex(FUTEX_WAIT_PRIVATE,
 * word, 1) when held; unlock() = store 0 +
 * futex(FUTEX_WAKE_PRIVATE, word, 1) -- the FUTEX_WAIT /
 * FUTEX_WAKE pair the guest kernel's futex queue carries, with
 * real sleeps because each holder nanosleeps 1ms inside the
 * critical section (W25PT_HOLD_NS): removing the holder from
 * the runnable set is what makes the single-vCPU guest park
 * the peer on the queue inside the hold. A sched_yield in the
 * same spot was disproven -- the running leg raced all 300
 * iterations before the peer was ever scheduled.
 *
 * TLS: sys_clone's fifth argument installs the child's %fs base
 * verbatim; the child proves it two ways -- arch_prctl(
 * ARCH_GET_FS) reads the base back equal to the pointer passed
 * at create, and an inline `movq %fs:0` load reads the
 * descriptor's self-word through the segment (the real TLS
 * semantic: %fs addressing resolves the loaded base). The
 * main thread arms its own fs via arch_prctl(ARCH_SET_FS) as
 * the door's parity check.
 */
#ifndef W25_PT_UART_H
#define W25_PT_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_mmap         9
#define W25_SYS_munmap       11
#define W25_SYS_sched_yield  24
#define W25_SYS_clone        56
#define W25_SYS_exit         60
#define W25_SYS_arch_prctl   158
#define W25_SYS_gettid       186
#define W25_SYS_futex        202

/* map flags shared with the sibling door's layout. */
#define W25_PROT_READ  1
#define W25_PROT_WRITE 2
#define W25_MAP_SHARED    0x01
#define W25_MAP_PRIVATE   0x02
#define W25_MAP_ANONYMOUS 0x20

/* The NPTL create flag set -- each member named separately so
 * the door reads as the flag semantics, not a magic u32. */
#define W25_CLONE_VM             0x00000100ul
#define W25_CLONE_FS             0x00000200ul
#define W25_CLONE_FILES          0x00000400ul
#define W25_CLONE_SIGHAND        0x00000800ul
#define W25_CLONE_THREAD         0x00010000ul
#define W25_CLONE_SYSVSEM        0x00040000ul
#define W25_CLONE_SETTLS         0x00080000ul
#define W25_CLONE_PARENT_SETTID  0x00100000ul
#define W25_CLONE_CHILD_CLEARTID 0x00200000ul
#define W25_CLONE_PTHREAD_FLAGS                                              \
    (W25_CLONE_VM | W25_CLONE_FS | W25_CLONE_FILES | W25_CLONE_SIGHAND |     \
     W25_CLONE_SYSVSEM | W25_CLONE_THREAD | W25_CLONE_SETTLS |               \
     W25_CLONE_PARENT_SETTID | W25_CLONE_CHILD_CLEARTID)

/* futex operations: the PRIVATE variants (no shared-mapping
 * walk -- the word lives in the shared mm the clone set made
 * common). */
#define W25_FUTEX_WAIT         0
#define W25_FUTEX_WAKE         1
#define W25_FUTEX_PRIVATE      0x80
#define W25_FUTEX_WAIT_PRIVATE (W25_FUTEX_WAIT | W25_FUTEX_PRIVATE)
#define W25_FUTEX_WAKE_PRIVATE (W25_FUTEX_WAKE | W25_FUTEX_PRIVATE)

/* arch_prctl codes (x86_64): the fs-base set/read door. */
#define W25_ARCH_SET_FS 0x1002
#define W25_ARCH_GET_FS 0x1003

/* The sixth-argument door mmap needs (fd on r8, off on r9) --
 * the same register spread the sibling mm header carries. */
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

static long w25_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25_SYS_munmap, addr, len);
}

static long w25_clone(unsigned long flags, unsigned long cstk,
                      int *ptid, int *ctid, void *tls)
{
    return w25_sc5(W25_SYS_clone, flags, cstk, (unsigned long)ptid,
                   (unsigned long)ctid, (unsigned long)tls);
}

static void w25_exit(int code)
{
    w25_sc1(W25_SYS_exit, (unsigned long)code);
    __builtin_unreachable();
}

static long w25_futex(int *uaddr, int op, int val)
{
    /* arg4 = timeout pointer: a 3-arg door leaves whatever r10
     * last held -- garbage addresses either EFAULT instantly
     * (never sleeping) or land on mapped memory for an
     * accidental infinite timespec (tv_sec garbage -- observed
     * both on strace). NULL means unbounded, explicitly. */
    return w25_sc4(W25_SYS_futex, (unsigned long)uaddr,
                   (unsigned long)op, (unsigned long)val, 0);
}

static long w25_gettid(void)
{
    return w25_sc0(W25_SYS_gettid);
}

static long w25_yield(void)
{
    return w25_sc0(W25_SYS_sched_yield);
}

static long w25_arch_prctl(int code, unsigned long addr)
{
    return w25_sc2(W25_SYS_arch_prctl, (unsigned long)code, addr);
}

/* The thread's own TLS word: an inline %fs:0 load -- the load
 * resolves through the segment base sys_clone's tls argument
 * (or arch_prctl ARCH_SET_FS) installed, so reading the
 * descriptor's self-word back proves the base landed, not just
 * that a syscall returned a value. */
static inline unsigned long w25_fs0(void)
{
    unsigned long v;
    __asm__ volatile("movq %%fs:0, %0" : "=r"(v));
    return v;
}

/* fs:8 -- the descriptor's second word, read through the same
 * loaded base: the magic check rides the segment, not the
 * global. */
static inline unsigned long w25_fs8(void)
{
    unsigned long v;
    __asm__ volatile("movq %%fs:8, %0" : "=r"(v));
    return v;
}

#endif /* W25_PT_UART_H */
