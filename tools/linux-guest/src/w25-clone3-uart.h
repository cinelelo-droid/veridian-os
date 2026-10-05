/* w25-clone3-uart.h -- the clone3 door over the pidfd lane's
 * door layer (w25-pidfd-uart.h -> w25-proc-uart.h): clone3 nr 435
 * with the struct-clone-args ABI (88 bytes), the CLONE_* flag
 * bits this lane exercises, and the EINVAL refusal constants.
 * The pidfd poll door (w25_poll + struct w25_pollfd) rides the
 * included w25-pidfd-uart.h -- the CLONE_PIDFD minted fd is
 * polled with the same machinery w25-pidfd proved. Kept
 * lane-local so the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall number (arch/x86/entry/syscalls/syscall_64.tbl):
 *   sys_clone3(cl_args, size)                          nr 435
 * (poll 7 / pipe 22 / wait4 61 / getpid 39 / exit_group 231 /
 *  pause 34 ride the included headers.)
 *
 * struct clone_args -- eleven u64 slots = 88 bytes
 * (CLONE_ARGS_SIZE_VER2; the kernel accepts 64 <= size <=
 * PAGE_SIZE and zero-checks any tail past the version it knows):
 *   flags        @0   CLONE_* bitmask
 *   pidfd        @8   int* in the caller's memory -- CLONE_PIDFD:
 *                     the minted pidfd is stored here at clone
 *                     time (no pidfd_open needed)
 *   child_tid    @16  pid_t* -- CLONE_CHILD_SETTID: store the tid
 *                     in the child's memory
 *   parent_tid   @24  pid_t* -- CLONE_PARENT_SETTID: store the
 *                     tid in the parent's memory
 *   exit_signal  @32  signal for the parent on child exit
 *   stack        @40  lowest byte of the child's stack (0 = the
 *                     fork-style shared-stack CoW copy)
 *   stack_size   @48
 *   tls          @56  CLONE_SETTLS: the new TLS
 *   set_tid      @64  pid_t* -- array of tids, one per ns level
 *   set_tid_size @72  elements in the set_tid array
 *   cgroup       @80  int -- CLONE_INTO_CGROUP target fd
 *
 * clone3(flags=0, exit_signal=SIGCHLD) is the fork-equivalent
 * path through the new ABI: the child is a CoW copy running this
 * image, and wait4 reaps the exit verbatim.
 *
 * CLONE_PIDFD (0x1000): mints a pidfd into *pidfd while clone3
 * returns the child pid. The minted fd polls POLLIN on the
 * zombie window exactly like the pidfd_open descriptor (the
 * descriptor pins the pid object, not a live task).
 *
 * set_tid/set_tid_size: the array names PIDs top-down across the
 * caller's pid-ns levels; size 1 names the child's pid in the
 * CURRENT ns (the only level a set_tid_size=1 caller sees).
 * Requires CAP_CHECKPOINT_RESTORE (CAP_SYS_ADMIN pre-6.3) in the
 * owning user ns -- the /init persona is uid 0 with full caps in
 * the init userns. The child lands with the requested tid:
 * three parent-side proofs exist -- the clone3 rc itself, the
 * CLONE_PARENT_SETTID store at *parent_tid, and the child's own
 * getpid() written down a pipe (pipe bytes, never COM1).
 *
 * CLONE_VFORK (0x4000): the vfork completion -- the parent
 * suspends until the child execs or exits; the child's
 * exit_group releases the parent verbatim.
 *
 * Refusal doors exercised verbatim (clone3_args_valid rejects
 * every one before any task is minted):
 *   CLONE_PIDFD | CLONE_THREAD -> -EINVAL (a thread-group
 *       member must share its leader's pidfd)
 *   size < CLONE_ARGS_SIZE_VER0 (64) -> -EINVAL
 *   set_tid_size > MAX_PID_NS_LEVEL (32) -> -EINVAL
 *   stack set with stack_size == 0 -> -EINVAL
 */
#ifndef W25_CLONE3_UART_H
#define W25_CLONE3_UART_H

#include "w25-pidfd-uart.h"

#define W25_SYS_clone3 435

#define W25_CLONE_PIDFD         0x00001000
#define W25_CLONE_VFORK         0x00004000
#define W25_CLONE_THREAD        0x00010000
#define W25_CLONE_PARENT_SETTID 0x00100000

#define W25_SIGCHLD 17
#define W25_EINVAL  22

#define W25_SYS_exit 60

struct w25_clone_args {
    unsigned long long flags;
    unsigned long long pidfd;
    unsigned long long child_tid;
    unsigned long long parent_tid;
    unsigned long long exit_signal;
    unsigned long long stack;
    unsigned long long stack_size;
    unsigned long long tls;
    unsigned long long set_tid;
    unsigned long long set_tid_size;
    unsigned long long cgroup;
};

static long w25_clone3(struct w25_clone_args *args,
                       unsigned long size)
{
    return w25_sc2(W25_SYS_clone3, (unsigned long)args, size);
}

/* exit (60) -- ends ONLY the calling thread, never the group.
 * The refusal doors' child-guard needs this form: a hypothetical
 * CLONE_THREAD mint shares the parent's address space, so an
 * exit_group guard would take the whole persona down with it. */
static void w25_exit(int code)
{
    w25_sc1(W25_SYS_exit, (unsigned long)code);
    for (;;)
        ;
}

static void w25_ca_reset(struct w25_clone_args *a)
{
    unsigned long long *p = (unsigned long long *)a;
    int i;
    for (i = 0; i < 11; i++)
        p[i] = 0;
}

#endif /* W25_CLONE3_UART_H */
