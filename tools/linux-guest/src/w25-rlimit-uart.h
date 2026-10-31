/* w25-rlimit-uart.h -- the resource-limit / resource-usage door
 * over the shared w25-proc-uart.h layer: the getrlimit,
 * setrlimit, getrusage, and setuid syscalls the w25-rlimit
 * persona needs plus the uapi structs (struct rlimit, struct
 * rusage) whose fields the wire reports verbatim. Kept
 * lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here (verified against the
 * committed bzImage's kallsyms: __x64_sys_getrlimit,
 * __x64_sys_setrlimit, __x64_sys_getrusage, and
 * __x64_sys_wait4 are all present in the guest kernel):
 *   sys_getrlimit(resource, rlim)                    nr  97
 *   sys_getrusage(who, ru)                           nr  98
 *   sys_setuid(uid)                                  nr 105
 *   sys_setrlimit(resource, rlim)                    nr 160
 *
 * struct rlimit (uapi linux/resource.h, 16 bytes): two
 * unsigned longs -- rlim_cur (the soft limit the kernel
 * enforces) then rlim_max (the hard ceiling a non-privileged
 * caller may not raise). RLIM_INFINITY is ~0UL.
 *
 * struct rusage (uapi linux/resource.h, 144 bytes, 18 longs):
 *   @0  ru_utime.tv_sec  / @8  .tv_usec  -- user CPU
 *   @16 ru_stime.tv_sec  / @24 .tv_usec  -- system CPU
 *   @32 ru_maxrss  -- peak resident set, kilobytes
 *   @40 ru_ixrss   / @48 ru_idrss / @56 ru_isrss (unused)
 *   @64 ru_minflt  -- minor faults (reclaimable pages)
 *   @72 ru_majflt  -- major faults (I/O required)
 *   @80 ru_nswap   / @88 ru_inblock / @96 ru_oublock
 *   @104 ru_msgsnd / @112 ru_msgrcv / @120 ru_nsignals
 *   @128 ru_nvcsw  / @136 ru_nivcsw
 *
 * RUSAGE who selectors: RUSAGE_SELF 0 charges the calling
 * process; RUSAGE_CHILDREN -1 accumulates a reaped child's
 * usage into the caller's children slot AT wait4 time -- the
 * door must be read after the reap to see the child's fields.
 *
 * Resource numbers (uapi linux/resource.h): RLIMIT_CPU 0,
 * RLIMIT_CORE 4, RLIMIT_NPROC 6, RLIMIT_NOFILE 7,
 * RLIM_NLIMITS 16 (the bound the getrlimit(-EINVAL) leg
 * exceeds: resource >= 16 never names a real limit slot).
 *
 * The enforcement contract the persona rides (kernel/sys.c
 * do_prlimit + fs/file.c alloc_fd):
 *   - RLIMIT_NOFILE sits in alloc_fd's fd expansion path:
 *     with cur=8 and stdio's three descriptors live, the
 *     opens land fds 3..7 (five opens) and the SIXTH open
 *     answers -EMFILE verbatim -- a real enforced refusal,
 *     not a simulation.
 *   - do_prlimit's bound order: cur > max is -EINVAL;
 *     new_max > old_max without CAP_SYS_RESOURCE is -EPERM.
 *     The epm leg rides the second: after setuid(65534) the
 *     child holds no caps, so lifting a zeroed hard limit
 *     (RLIMIT_CORE {0,0} -> {1,1}) answers -EPERM.
 *
 * Errno surfaces the legs record verbatim: -EMFILE (24) fd
 * table full at the soft bound, -EPERM (1) hard-limit raise
 * without privilege, -EINVAL (22) resource out of range.
 */
#ifndef W25_RLIMIT_UART_H
#define W25_RLIMIT_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_mmap       9
#define W25_SYS_getrlimit  97
#define W25_SYS_getrusage  98
#define W25_SYS_setuid    105
#define W25_SYS_setrlimit 160

#define W25_RLIMIT_CORE   4
#define W25_RLIMIT_NOFILE 7

#define W25_RUSAGE_SELF     0
#define W25_RUSAGE_CHILDREN (-1)

#define W25_EPERM   1
#define W25_EINVAL 22
#define W25_EMFILE 24

#define W25_PROT_RW        3
#define W25_MAP_PRIV_ANON  0x22

struct w25_rlimit {
    unsigned long cur;
    unsigned long max;
};

struct w25_rusage {
    unsigned long ut_sec;
    unsigned long ut_usec;
    unsigned long st_sec;
    unsigned long st_usec;
    unsigned long maxrss;
    unsigned long ixrss;
    unsigned long idrss;
    unsigned long isrss;
    unsigned long minflt;
    unsigned long majflt;
    unsigned long nswap;
    unsigned long inblock;
    unsigned long oublock;
    unsigned long msgsnd;
    unsigned long msgrcv;
    unsigned long nsignals;
    unsigned long nvcsw;
    unsigned long nivcsw;
};

static long w25_getrlimit(unsigned int resource,
                          struct w25_rlimit *rl)
{
    return w25_sc2(W25_SYS_getrlimit, (unsigned long)resource,
                   (unsigned long)rl);
}

static long w25_setrlimit(unsigned int resource,
                          const struct w25_rlimit *rl)
{
    return w25_sc2(W25_SYS_setrlimit, (unsigned long)resource,
                   (unsigned long)rl);
}

static long w25_getrusage(int who, struct w25_rusage *ru)
{
    return w25_sc2(W25_SYS_getrusage, (unsigned long)who,
                   (unsigned long)ru);
}

static long w25_setuid(long uid)
{
    return w25_sc1(W25_SYS_setuid, (unsigned long)uid);
}

/* The shared layer's six-argument wrapper -- mmap's offset is
 * the sixth slot (r9), so the lane carries the w25_sc6 shape
 * the frozen w25-proc-uart.h does not declare. */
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

/* mmap(NULL, len, PROT_READ|PROT_WRITE, MAP_PRIVATE|
 * MAP_ANONYMOUS, -1, 0) -- an anonymous VMA whose pages fault
 * real RSS so the usage read-back carries a kernel-measured
 * nonzero hiwater on a kernel that only samples it on new
 * faults. */
static long w25_mmap_anon(unsigned long len)
{
    return w25_sc6(W25_SYS_mmap, 0, len, W25_PROT_RW,
                   W25_MAP_PRIV_ANON, (unsigned long)-1, 0);
}

#endif /* W25_RLIMIT_UART_H */
