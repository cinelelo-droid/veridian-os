/* w25-pthread-init -- the guest-side thread e2e for the
 * w25-pthread lane. Runs as /init inside the packed cpio (the
 * w25-mmap precedent: a tiny static persona, no busybox),
 * driving the guest kernel's thread path end to end for the
 * first time:
 *
 *   arch_prctl(ARCH_SET_FS/ARCH_GET_FS) on the main thread --
 *     the TLS door's parity check (fs base set, read back,
 *     fs:0 self-word + descriptor magic verified)
 *   -> clone(CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|
 *            CLONE_SYSVSEM|CLONE_THREAD|CLONE_SETTLS|
 *            CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID)
 *      -- the NPTL pthread_create door verbatim: shared mm,
 *         private stack, TLS base installed, parent-tid
 *         stored, child-tid cleared + futex-woken at exit
 *   -> contended mutex: parent and child A loop a shared
 *      counter under a futex-word lock (cmpxchg fast path,
 *      FUTEX_WAIT_PRIVATE when held, FUTEX_WAKE_PRIVATE on
 *      release); each holder waits INSIDE the critical
 *      section on the peer's iteration publication (want[])
 *      so the single-vCPU guest still parks the peer on the
 *      futex queue for real -- a sched_yield hint alone
 *      serializes the legs on one vCPU (one side races
 *      through untouched); real sleeps, real wakes, exact
 *      final counter
 *   -> join: FUTEX_WAIT on child A's ctid slot -- the kernel
 *      clears it to 0 and wakes the futex at thread exit
 *      (CLONE_CHILD_CLEARTID). Two door details NPTL's
 *      same-pointer trick hides: CLEARTID does NOT store the
 *      tid at create (PARENT_SETTID does that on the parent
 *      slot; glibc passes one pointer for both so the kernel's
 *      own store lands in the join word -- here the parent
 *      CAS-publishes the tid into ctid so the field stays a
 *      distinct evidence word), and the exit wake is
 *      mm-SHARED-keyed so the wait must be FUTEX_WAIT, not
 *      _PRIVATE -- the LLL_SHARED semantic glibc joins on
 *      (a private wait on ctid sleeps through the exit wake
 *      forever). Post-join the child's recorded
 *      tid/fs/fs0/magic/shm-cell/result verify
 *   -> detached: child B same flag set, never joined -- it
 *      publishes its shm cell, wakes a rendezvous futex, and
 *      exits; the parent reaps the rendezvous and then observes
 *      B's ctid slot drained to 0 by the kernel (exit proven,
 *      not just signaled)
 *   -> shared-memory visibility: one MAP_SHARED|MAP_ANONYMOUS
 *      page -- child A's cell and child B's cell read back
 *      byte-exact by the parent after their exits
 *   -> munmap both regions, `w25pz all` aggregate, park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25pz`
 * prefix -- the init/all banner marks ride it too: `w25pt`
 * is the ptrace lane's namespace and its census ini/all
 * needles aliased these two emits verbatim (F-W25PT-REV-1).
 * The leg's own census counts only the nine map..unm stage
 * marks. Emitting is PARENT-ONLY on purpose: two threads
 * emitting in one scheduling window byte-interleave on COM1
 * (each outb is a port-IO exit), so children record into the
 * shared task structs and the parent emits every verdict --
 * the fields are the children's own recorded values, so a
 * suppressed thread or skipped stage changes a printed field.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sig/w25-mmap.
 */
#include "w25-pt-uart.h"

/* The thread descriptor -- the create-time TLS block each child
 * carries: word 0 is the self word (real TLS shape: fs:0 holds
 * the descriptor's own address), word 1 a per-thread magic the
 * child reads back through the loaded fs base. */
struct w25pt_tls {
    unsigned long self;
    unsigned long magic;
};

/* The per-child record: the create arms fill ptid via the
 * clone door itself (CLONE_PARENT_SETTID stores the tid at
 * ptid before create returns); ctid starts -1, gets the tid
 * CAS-published by the parent (CLONE_CHILD_CLEARTID registers
 * the slot for the exit-side write of 0 + mm-shared-keyed
 * futex wake -- it does not itself store the tid at create).
 * The child fills the rest. */
struct w25pt_task {
    volatile int ctid;
    volatile int ptid;
    volatile int kind;          /* 1 = joinable A, 2 = detached B */
    volatile int done;
    volatile long tid;          /* the child's own gettid() */
    volatile unsigned long fs;  /* the child's ARCH_GET_FS readback */
    volatile unsigned long fs0; /* the child's inline %fs:0 load */
    volatile unsigned long mgc; /* the child's descriptor magic */
    volatile long ret;          /* the child's result word */
    volatile long iters;        /* loop legs the child finished */
};

/* Shared run ledger -- futex traffic counters and the contested
 * word the mutex guards. Atomics via __sync builtins: the
 * counters themselves are evidence (a lost update is a verdict
 * change). */
static volatile int w25pt_mtx_word;
static volatile long w25pt_mtx_ctr;
static volatile unsigned long w25pt_mtx_waits;
static volatile unsigned long w25pt_mtx_waitr;
static volatile unsigned long w25pt_mtx_wakes;
static volatile unsigned long w25pt_mtx_waker;

/* The detached child's rendezvous: it stores 1 and futex-wakes
 * this word; the parent waits while it is 0. Its ctid slot is
 * then observed drained -- exit proven past the signal. */
static volatile int w25pt_det_done;

/* The join rendezvous: child A, once its record is complete,
 * parks on this word until the parent publishes 1 -- i.e.,
 * until the parent is at the top of its join poll, already
 * about to futex_wait the ctid slot. Only then does the child
 * take its 50ms exit tail and sys_exit, so the kernel's
 * clear+wake lands inside a real parent sleep (waits/woke
 * count a genuine rendezvous, not an already-drained slot).
 * Without it the asymmetric alternation -- the child can
 * finish its 300 iterations while the parent still holds
 * hold-sleeps -- lets the child's tail expire and its exit
 * drain ctid before the parent's first poll (observed on the
 * guest: jn waits=0 woke=0 ctid=0 with ret/done already set). */
static volatile int w25pt_join_in;

/* The leg start gate: both contenders fetch_add once, the first
 * futex-waits while the word reads <2, the second's add trips
 * it and wakes the peer. Without the gate a single-vCPU guest
 * serializes the whole thing -- the create wakes the child
 * leftmost on the runqueue, so the child can run its ENTIRE
 * leg before the parent's first cmpxchg and the mutex records
 * waits=0 (observed: waits=0 waitr=0 on a stock 1-vCPU boot,
 * while the same binary contended on the host). Gated, both
 * threads are inside the leg when the first held-word sleep
 * fires, so every handoff parks the peer on the futex queue.
 *
 * NOTE on the handoff op: sched_yield INSIDE the lock did NOT
 * move the guest's single vCPU either -- gated, the running
 * leg still raced all 300 iterations before the peer ever
 * landed a cmpxchg (carrier: waits=0 waitr=0 wakes=600
 * waker=0; on taskset-pinned host the same binary read
 * waits=599). A yield is a hint a scheduler may ignore; the
 * leg now sleeps the holder on a real timer instead (see
 * W25PT_HOLD_NS) -- descheduling is not a hint, so the peer
 * provably runs inside the hold. */
static volatile int w25pt_gate;

/* The child's own loop index, recorded per iteration (the
 * child's COM1 writes get dropped on the guest -- it never
 * marks; the parent reads this instead). */
static volatile long w25pt_dbg_a[4];

static void w25pt_gate_arm(void)
{
    if (__sync_fetch_and_add(&w25pt_gate, 1) == 0) {
        for (;;) {
            int cur = w25pt_gate;
            if (cur >= 2)
                break;
            w25_futex((int *)&w25pt_gate, W25_FUTEX_WAIT_PRIVATE,
                      cur);
        }
    } else {
        w25_futex((int *)&w25pt_gate, W25_FUTEX_WAKE_PRIVATE, 1);
    }
}

/* Child A's exit tail: after done=1 the child sleeps before
 * sys_exit, so the parent -- whose post-leg path to the ctid
 * futex_wait is short (a yield and a loop entry) -- is already
 * inside the wait when the kernel clears the slot and wakes
 * it. Without the tail the join can land past the clear
 * (ctid already 0, waits=0 -- observed on the guest where the
 * child outran the parent), which would count the door but
 * never the wake. */
#define W25PT_EXIT_TAIL_NS 200000000ul /* 200 ms -- the parent's
 * publish-to-poll path (a whole-line UART print on the
 * emulated COM1, byte-polled) can burn tens of ms on the
 * guest; the tail must out-live it or the parent's first
 * ctid read lands past the kernel's clear (observed: a 50ms
 * tail still read ctid=0 waits=0 when the interposed print
 * cost more than the tail). */

static struct w25pt_task w25pt_task_a;
static struct w25pt_task w25pt_task_b;
static struct w25pt_tls w25pt_tls_main;
static struct w25pt_tls w25pt_tls_a;
static struct w25pt_tls w25pt_tls_b;

/* The clone dispatch: which task + shared page the next child
 * picks up -- written before every clone (the shm pointer once
 * at map time), read by the child on its new stack before it
 * does anything else. The shm pointer MUST be a global: the
 * child resumes mid-call on a fresh stack where parent-frame
 * locals do not exist -- an argument or local holding it would
 * read garbage. Sequential creates make the task hand-off
 * race-free. */
static volatile struct w25pt_task *w25pt_pend;
static volatile unsigned long *w25pt_shm_g;

#define W25PT_MAGIC_MAIN 0x4d41494e5f544c53UL /* "MAIN_TLS" */
#define W25PT_MAGIC_A    0xa110cacedf000001UL
#define W25PT_MAGIC_B    0xb220cacedf000002UL
#define W25PT_SHM_A      0xa5a5a5a5UL
#define W25PT_SHM_B      0x5b5b5b5bUL
#define W25PT_ITERS      300
#define W25PT_STACK_LEN  65536
#define W25PT_SHM_LEN    4096

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the w25-mmap/w25-sig hush; the marks
 * emit under the uncounted `w25pz` prefix so a garbled byte can
 * never bend the leg's per-stage census. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25pz printk-mute rc=");
        w25_ln_u32(ln, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(ln);
        w25_close((int)fd);
    }

    fd = w25_open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
    if (fd < 0)
        fd = 0; /* /init's stdio IS the console. */
    if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
        long tr;
        t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
        tr = w25_ioctl((int)fd, W25_TCSETS, &t);
        w25_ln_str(ln, "veridian-ldd guest: w25pz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25pz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25pz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* A 16-nibble hex field for addresses (the 8-nibble shared
 * helper would clip a canonical 47-bit user address). */
static void w25pt_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* The pthread_mutex door over one futex word: cmpxchg fast
 * path, then real FUTEX_WAIT_PRIVATE sleeps while the word
 * reads held. `waits` counts every issued wait call, `waitr`
 * the ones that slept and were woken (rc 0); EAGAIN returns
 * (the word released between the failed cmpxchg and the wait
 * call) are counted in waits but not waitr -- honest futex
 * rendezvous accounting. */
static void w25pt_mtx_lock(void)
{
    for (;;) {
        if (__sync_val_compare_and_swap(&w25pt_mtx_word, 0, 1) == 0)
            return;
        __sync_fetch_and_add(&w25pt_mtx_waits, 1);
        __sync_fetch_and_add(&w25pt_dbg_a[2], 1);
        if (w25_futex((int *)&w25pt_mtx_word, W25_FUTEX_WAIT_PRIVATE,
                      1) == 0)
            __sync_fetch_and_add(&w25pt_mtx_waitr, 1);
    }
}

static void w25pt_mtx_unlock(void)
{
    long r;
    w25pt_mtx_word = 0;
    __sync_fetch_and_add(&w25pt_mtx_wakes, 1);
    r = w25_futex((int *)&w25pt_mtx_word, W25_FUTEX_WAKE_PRIVATE, 1);
    if (r > 0)
        __sync_fetch_and_add(&w25pt_mtx_waker, 1);
}

/* The hold-time budget inside the critical section: long
 * enough that the peer -- the only other runnable thread on
 * the single vCPU -- is scheduled, attempts the lock, fails
 * the cmpxchg, and parks on the mutex futex for real; short
 * enough that 300 iterations stay cheap (~0.3s per leg). */
#define W25PT_HOLD_NS 1000000ul /* 1 ms */

/* The contested work leg both threads run: K increments under
 * the futex lock, a nanosleep INSIDE the critical section so
 * the holder leaves the runnable set entirely -- the only
 * contending thread then provably runs inside the hold,
 * attempts the lock, fails the cmpxchg against the held word,
 * and parks on the mutex futex (waitr counts its real sleep,
 * waker the wake the unlock then finds). The gate first puts
 * both threads inside the leg so the first hold already meets
 * a runnable peer; the sleep then makes the handoff
 * unconditional -- a sched_yield in the same spot let the
 * running leg race every iteration before the peer was
 * scheduled on the guest's 1-vCPU boot (waits=0), even gated.
 * The final counter MUST read 2*K -- a lost increment is a
 * mutex failure, not a timing artifact. */
static void w25pt_mtx_leg(volatile struct w25pt_task *t)
{
    int i;
    /* The gate fires only for the two real contenders
     * (parent + child A): both must be armed before either
     * starts iterating. */
    if (!t)
        w25_mark("veridian-ldd guest: w25pz legP arm\n");
    w25pt_gate_arm();
    if (!t)
        w25_mark("veridian-ldd guest: w25pz legP gate\n");
    for (i = 0; i < W25PT_ITERS; i++) {
        if (t)
            w25pt_dbg_a[0] = i + 1;
        else if ((i % 60) == 0) {
            struct w25_ln ln2;
            w25_ln_reset(&ln2);
            w25_ln_str(&ln2, "veridian-ldd guest: w25pz legP i=");
            w25_ln_u32(&ln2, (unsigned long)i);
            w25_ln_str(&ln2, " c=");
            w25_ln_u32(&ln2, (unsigned long)w25pt_dbg_a[0]);
            w25_ln_str(&ln2, " slp=");
            w25_ln_u32(&ln2, (unsigned long)w25pt_dbg_a[3]);
            w25_ln_str(&ln2, " wt=");
            w25_ln_u32(&ln2, (unsigned long)w25pt_dbg_a[2]);
            w25_ln_str(&ln2, " wrd=");
            w25_ln_u32(&ln2, (unsigned long)w25pt_mtx_word);
            w25_ln_str(&ln2, "\n");
            w25_ln_flush(&ln2);
        }
        w25pt_mtx_lock();
        w25pt_mtx_ctr += 1;
        if (t)
            __sync_fetch_and_add(&w25pt_dbg_a[1], 1);
        w25_nanosleep(0, W25PT_HOLD_NS);
        if (t)
            __sync_fetch_and_add(&w25pt_dbg_a[3], 1);
        w25pt_mtx_unlock();
    }
    if (!t)
        w25_mark("veridian-ldd guest: w25pz legP done\n");
    if (t)
        t->iters = W25PT_ITERS;
}

/* Child A (joinable): records its own tid, the TLS readback
 * (ARCH_GET_FS + the inline fs:0 load + descriptor magic), runs
 * its contended-mutex leg, publishes its shm cell, stamps done,
 * and exits via sys_exit -- the CLONE_CHILD_CLEARTID slot then
 * drains and futex-wakes the parent's join. */
static void w25pt_child_a(volatile struct w25pt_task *t,
                          volatile struct w25pt_tls *tls,
                          volatile unsigned long *shm)
{
    unsigned long gv = 0;
    w25_arch_prctl(W25_ARCH_GET_FS, (unsigned long)&gv);
    t->tid = w25_gettid();
    t->fs = gv;
    t->fs0 = w25_fs0();
    t->mgc = w25_fs8();
    (void)tls;
    w25pt_mtx_leg(t);
    shm[0] = W25PT_SHM_A;
    t->ret = 0x5a;
    __sync_synchronize();
    t->done = 1;
    /* Hold the ctid live until the parent is inside its join
     * poll, THEN take the exit tail so the kernel's clear+wake
     * lands inside the parent's registered futex sleep. */
    while (w25pt_join_in == 0)
        w25_futex((int *)&w25pt_join_in, W25_FUTEX_WAIT, 0);
    w25_nanosleep(0, W25PT_EXIT_TAIL_NS);
    w25_exit(0);
}

/* Child B (detached): no join at all -- publishes its shm cell,
 * stamps the rendezvous word + wakes it, then exits. The
 * parent observes the wake and then the kernel-drained ctid
 * slot. */
static void w25pt_child_b(volatile struct w25pt_task *t,
                          volatile struct w25pt_tls *tls,
                          volatile unsigned long *shm)
{
    unsigned long gv = 0;
    w25_arch_prctl(W25_ARCH_GET_FS, (unsigned long)&gv);
    t->tid = w25_gettid();
    t->fs = gv;
    t->fs0 = w25_fs0();
    t->mgc = w25_fs8();
    (void)tls;
    shm[8] = W25PT_SHM_B;
    t->ret = 0xb5;
    __sync_synchronize();
    w25pt_det_done = 1;
    w25_futex((int *)&w25pt_det_done, W25_FUTEX_WAKE, 1);
    w25_exit(0);
}

/* The clone landing pad. The child resumes mid-call with rsp
 * on its fresh stack: no parent-frame local may be read on the
 * child path, so the dispatch key comes off the shared global
 * set before the clone (sequential creates -> race-free) and
 * the child work runs as calls on the child's own stack,
 * ending in sys_exit -- it never returns through here. */
static void w25pt_dispatch(long rc)
{
    volatile struct w25pt_task *t;
    if (rc != 0)
        return;
    t = w25pt_pend;
    if (t->kind == 1)
        w25pt_child_a(t, &w25pt_tls_a, w25pt_shm_g);
    else
        w25pt_child_b(t, &w25pt_tls_b, w25pt_shm_g);
    w25_exit(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    volatile struct w25pt_task *ta = &w25pt_task_a;
    volatile struct w25pt_task *tb = &w25pt_task_b;
    volatile unsigned long *shm;
    long rc_map_stk, rc_map_shm, rc_crt, rc_unm0, rc_unm1;
    unsigned long stk, shmp;
    unsigned long gv = 0, fs0 = 0;
    long jn_waits = 0, jn_woke = 0, det_tries = 0;
    int ok_map, ok_tl0, ok_crt, ok_jn, ok_mtx, ok_tls, ok_det;
    int ok_shm, ok_unm, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25pz init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* Two mappings: the private anonymous arena both child
     * stacks come out of, and the MAP_SHARED page the
     * visibility proof rides (shmem-backed in the guest -- a
     * real shared mapping, not just same-mm access). */
    rc_map_stk = w25_mmap(0, 2 * W25PT_STACK_LEN,
                          W25_PROT_READ | W25_PROT_WRITE,
                          W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    rc_map_shm = w25_mmap(0, W25PT_SHM_LEN,
                          W25_PROT_READ | W25_PROT_WRITE,
                          W25_MAP_SHARED | W25_MAP_ANONYMOUS, -1, 0);
    stk = rc_map_stk < 0 ? 0 : (unsigned long)rc_map_stk;
    shmp = rc_map_shm < 0 ? 0 : (unsigned long)rc_map_shm;
    shm = (volatile unsigned long *)shmp;
    w25pt_shm_g = shm;
    ok_map = stk != 0 && shmp != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt map stk=");
    w25pt_hex16(&ln, stk);
    w25_ln_str(&ln, " shm=");
    w25pt_hex16(&ln, shmp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_flush(&ln);
    if (!ok_map) {
        w25_mark("veridian-ldd guest: w25pt map fail\n");
        park();
    }

    /* The TLS door's parity check on the main thread: arm fs
     * with the descriptor, read the base back through
     * ARCH_GET_FS, and read fs:0 itself -- the loaded segment
     * base resolving the self-word is the real TLS semantic. */
    w25pt_tls_main.self = (unsigned long)&w25pt_tls_main;
    w25pt_tls_main.magic = W25PT_MAGIC_MAIN;
    {
        long sr = w25_arch_prctl(W25_ARCH_SET_FS,
                                 (unsigned long)&w25pt_tls_main);
        long gr = w25_arch_prctl(W25_ARCH_GET_FS,
                                 (unsigned long)&gv);
        unsigned long mgc;
        fs0 = w25_fs0();
        mgc = w25_fs8();
        ok_tl0 = sr == 0 && gr == 0 && gv == (unsigned long)&w25pt_tls_main &&
                 fs0 == (unsigned long)&w25pt_tls_main &&
                 mgc == W25PT_MAGIC_MAIN;
        w25_ln_str(&ln, "veridian-ldd guest: w25pt tl0 set=");
        w25pt_hex16(&ln, (unsigned long)&w25pt_tls_main);
        w25_ln_str(&ln, " got=");
        w25pt_hex16(&ln, gv);
        w25_ln_str(&ln, " fs0=");
        w25pt_hex16(&ln, fs0);
        w25_ln_str(&ln, " mgc=");
        w25pt_hex16(&ln, mgc);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_tl0);
        w25_ln_flush(&ln);
    }

    /* pthread_create (joinable): the NPTL flag set verbatim --
     * shared mm, private stack top, parent-tid store, child-tid
     * clear+wake on exit, TLS base installed from arg5. */
    w25pt_tls_a.self = (unsigned long)&w25pt_tls_a;
    w25pt_tls_a.magic = W25PT_MAGIC_A;
    w25pt_tls_b.self = (unsigned long)&w25pt_tls_b;
    w25pt_tls_b.magic = W25PT_MAGIC_B;
    ta->kind = 1;
    ta->ctid = -1;
    ta->ptid = -1;
    w25pt_pend = ta;
    rc_crt = w25_clone(W25_CLONE_PTHREAD_FLAGS,
                       stk + W25PT_STACK_LEN, (int *)&ta->ptid,
                       (int *)&ta->ctid, (void *)&w25pt_tls_a);
    w25pt_dispatch(rc_crt);
    /* Publish the child's tid into its ctid slot -- the word
     * the kernel will write 0 to + futex-wake on exit (NPTL
     * gets this for free by pointing ptid and ctid at the same
     * word; kept split here so ptid stays create-side
     * evidence). CAS on -1 so a child that already exited --
     * its ctid already 0 via the kernel's clear -- is not
     * re-armed with a stale tid. */
    if (rc_crt > 0)
        (void)__sync_val_compare_and_swap(&ta->ctid, -1,
                                          (int)rc_crt);
    ok_crt = rc_crt > 0 && ta->ptid == (int)rc_crt;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt crt tid=");
    w25_ln_u32(&ln, rc_crt < 0 ? 0 : (unsigned long)rc_crt);
    w25_ln_str(&ln, " ptid=");
    w25_ln_u32(&ln, ta->ptid < 0 ? 0 : (unsigned long)ta->ptid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_crt);
    w25_ln_flush(&ln);
    if (!ok_crt) {
        w25_mark("veridian-ldd guest: w25pt crt fail\n");
        park();
    }

    /* The parent's own contended leg -- concurrent with child
     * A's; the gate puts both inside the leg, the sleep inside
     * the lock puts the peer on the mutex futex queue on a
     * single vCPU too. */
    w25pt_mtx_leg((volatile struct w25pt_task *)0);

    {
        w25_ln_str(&ln, "veridian-ldd guest: w25pz dbg tid=");
        w25_ln_u32(&ln, (unsigned long)ta->tid);
        w25_ln_str(&ln, " itr=");
        w25_ln_u32(&ln, (unsigned long)ta->iters);
        w25_ln_str(&ln, " gate=");
        w25_ln_u32(&ln, (unsigned long)w25pt_gate);
        w25_ln_str(&ln, " wrd=");
        w25_ln_u32(&ln, (unsigned long)w25pt_mtx_word);
        w25_ln_str(&ln, " ctr=");
        w25_ln_u32(&ln, (unsigned long)w25pt_mtx_ctr);
        w25_ln_str(&ln, " wts=");
        w25_ln_u32(&ln, (unsigned long)w25pt_mtx_waits);
        w25_ln_str(&ln, " ctid=");
        w25_ln_u32(&ln, (unsigned long)(ta->ctid < 0 ? 9999 : ta->ctid));
        w25_ln_str(&ln, " jin=");
        w25_ln_u32(&ln, (unsigned long)w25pt_join_in);
        w25_ln_str(&ln, "\n");
        w25_ln_flush(&ln);
    }

    /* Release the child from its rendezvous -- it now holds
     * its ctid live through a 200ms tail, wide enough for this
     * thread's first futex_wait below to register even when
     * the print above ran the whole tail's worth on the
     * emulated UART. NOTHING may sit between the publish and
     * the poll: any COM1 line here is ~10s of ms of byte-
     * polled UART time that the child's tail must then
     * out-live. */
    w25pt_join_in = 1;
    w25_futex((int *)&w25pt_join_in, W25_FUTEX_WAKE, 1);

    /* pthread_join: FUTEX_WAIT on the child's ctid slot --
     * the kernel writes 0 there and wakes the futex at thread
     * exit. The exit wake is issued mm-SHARED-keyed (the
     * clear_child_tid door keys on the mm, not the private
     * queue), so the wait MUST be FUTEX_WAIT (shared), never
     * _PRIVATE -- glibc joins with LLL_SHARED for exactly this
     * reason; a private wait on ctid sleeps through the exit
     * wake forever (observed: private waiters do not resume).
     * waits/woke count the real rendezvous traffic. NO yield
     * before the poll: on the guest's 1-vCPU run a yield
     * descheduled the parent for the whole 50ms tail -- the
     * child exited mid-slice and the first poll read a slot
     * already drained (observed: jn waits=0 woke=0 ctid=0).
     * The rendezvous + tail guarantee the slot is still live
     * at this first read; the poll enters the futex sleep
     * inside that window and the exit wake lands on it. */
    for (;;) {
        int cur = ta->ctid;
        if (cur == 0)
            break;
        jn_waits += 1;
        if (w25_futex((int *)&ta->ctid, W25_FUTEX_WAIT,
                      cur) == 0)
            jn_woke += 1;
    }
    ok_jn = jn_waits >= 1 && jn_woke >= 1 && ta->ctid == 0 &&
            ta->done == 1 && ta->ret == 0x5a &&
            ta->iters == W25PT_ITERS;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt jn waits=");
    w25_ln_u32(&ln, (unsigned long)jn_waits);
    w25_ln_str(&ln, " woke=");
    w25_ln_u32(&ln, (unsigned long)jn_woke);
    w25_ln_str(&ln, " ctid=");
    w25_ln_u32(&ln, (unsigned long)ta->ctid);
    w25_ln_str(&ln, " ret=");
    w25_ln_u32(&ln, (unsigned long)ta->ret);
    w25_ln_str(&ln, " done=");
    w25_ln_u32(&ln, (unsigned long)ta->done);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_jn);
    w25_ln_flush(&ln);

    /* Contended-mutex verdict: real sleeps (waitr), real wakes
     * (waker), and the counter exact -- 2*W25PT_ITERS or the
     * lock leaked. Post-join the child's counters are final. */
    ok_mtx = w25pt_mtx_waits > 0 && w25pt_mtx_waitr > 0 &&
             w25pt_mtx_wakes > 0 && w25pt_mtx_waker > 0 &&
             w25pt_mtx_ctr == 2 * W25PT_ITERS;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt mtx waits=");
    w25_ln_u32(&ln, w25pt_mtx_waits);
    w25_ln_str(&ln, " waitr=");
    w25_ln_u32(&ln, w25pt_mtx_waitr);
    w25_ln_str(&ln, " wakes=");
    w25_ln_u32(&ln, w25pt_mtx_wakes);
    w25_ln_str(&ln, " waker=");
    w25_ln_u32(&ln, w25pt_mtx_waker);
    w25_ln_str(&ln, " ctr=");
    w25_ln_u32(&ln, (unsigned long)w25pt_mtx_ctr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_mtx);
    w25_ln_flush(&ln);

    /* TLS verdict on child A: tid matches the create return,
     * ARCH_GET_FS read back the descriptor the clone arg
     * installed, the inline fs:0 load resolved the self-word,
     * and the magic rode the loaded base. */
    ok_tls = ta->tid == rc_crt &&
             ta->fs == (unsigned long)&w25pt_tls_a &&
             ta->fs0 == (unsigned long)&w25pt_tls_a &&
             ta->mgc == W25PT_MAGIC_A;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt tls tid=");
    w25_ln_u32(&ln, (unsigned long)ta->tid);
    w25_ln_str(&ln, " fs=");
    w25pt_hex16(&ln, ta->fs);
    w25_ln_str(&ln, " fs0=");
    w25pt_hex16(&ln, ta->fs0);
    w25_ln_str(&ln, " mgc=");
    w25pt_hex16(&ln, ta->mgc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_tls);
    w25_ln_flush(&ln);

    /* pthread_create detached: same flag set, never joined --
     * the child publishes and wakes the rendezvous, then exits
     * on its own. */
    tb->kind = 2;
    tb->ctid = -1;
    tb->ptid = -1;
    w25pt_det_done = 0;
    w25pt_pend = tb;
    {
        long rc_det = w25_clone(W25_CLONE_PTHREAD_FLAGS,
                                stk + 2 * W25PT_STACK_LEN,
                                (int *)&tb->ptid, (int *)&tb->ctid,
                                (void *)&w25pt_tls_b);
        w25pt_dispatch(rc_det);
        if (rc_det > 0)
            (void)__sync_val_compare_and_swap(&tb->ctid, -1,
                                              (int)rc_det);
        ok_det = rc_det > 0 && tb->ptid == (int)rc_det;
    }
    if (!ok_det) {
        w25_mark("veridian-ldd guest: w25pt crt fail\n");
        park();
    }
    /* Wait the rendezvous, then bound-poll the ctid slot: the
     * kernel drains it to 0 at thread exit -- det's ok
     * requires exit observed, not just the wake. The wait
     * rides the shared door for the same reason as the join:
     * the child's wake side uses FUTEX_WAKE (shared) to match. */
    for (;;) {
        int cur = w25pt_det_done;
        if (cur != 0)
            break;
        w25_futex((int *)&w25pt_det_done, W25_FUTEX_WAIT, 0);
    }
    for (det_tries = 0; det_tries < 100000 && tb->ctid != 0;
         det_tries++)
        w25_yield();
    ok_det = ok_det && w25pt_det_done == 1 && tb->ctid == 0 &&
             tb->tid == tb->ptid && tb->done == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt det done=");
    w25_ln_u32(&ln, (unsigned long)w25pt_det_done);
    w25_ln_str(&ln, " ctid=");
    w25_ln_u32(&ln, (unsigned long)tb->ctid);
    w25_ln_str(&ln, " tries=");
    w25_ln_u32(&ln, (unsigned long)det_tries);
    w25_ln_str(&ln, " tid=");
    w25_ln_u32(&ln, (unsigned long)tb->tid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_det);
    w25_ln_flush(&ln);

    /* Shared-memory visibility: the MAP_SHARED page carries
     * child A's cell and child B's cell -- both written by
     * threads that have now provably exited, both read back
     * byte-exact by the parent. */
    ok_shm = shm[0] == W25PT_SHM_A && shm[8] == W25PT_SHM_B;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt shm a=");
    w25pt_hex16(&ln, shm[0]);
    w25_ln_str(&ln, " b=");
    w25pt_hex16(&ln, shm[8]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_shm);
    w25_ln_flush(&ln);

    /* Unmap both regions -- family parity on the rc stage: a
     * failed unmap emits `unm fail` + parks so the wire record
     * is never silent. */
    rc_unm0 = w25_munmap(stk, 2 * W25PT_STACK_LEN);
    rc_unm1 = w25_munmap(shmp, W25PT_SHM_LEN);
    ok_unm = rc_unm0 == 0 && rc_unm1 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pt unm rc=");
    w25_ln_u32(&ln, rc_unm0 == 0 && rc_unm1 == 0 ? 0 : 1);
    w25_ln_flush(&ln);
    if (!ok_unm) {
        w25_mark("veridian-ldd guest: w25pt unm fail\n");
        park();
    }

    ok = ok_map && ok_tl0 && ok_crt && ok_jn && ok_mtx &&
         ok_tls && ok_det && ok_shm && ok_unm;
    /* Every `all` field is a recorded event, never a literal:
     * the map pointers, the door rcs, the children's own
     * recorded tid/fs/fs0/magic cells, the join's futex
     * traffic, the mutex counter -- a suppressed thread or a
     * skipped stage changes a printed field. */
    w25_ln_str(&ln, "veridian-ldd guest: w25pz all map=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_str(&ln, " tl0=");
    w25_ln_u32(&ln, (unsigned long)ok_tl0);
    w25_ln_str(&ln, " crt=");
    w25_ln_u32(&ln, (unsigned long)ok_crt);
    w25_ln_str(&ln, " jn=");
    w25_ln_u32(&ln, (unsigned long)ok_jn);
    w25_ln_str(&ln, " mtx=");
    w25_ln_u32(&ln, (unsigned long)ok_mtx);
    w25_ln_str(&ln, " tls=");
    w25_ln_u32(&ln, (unsigned long)ok_tls);
    w25_ln_str(&ln, " det=");
    w25_ln_u32(&ln, (unsigned long)ok_det);
    w25_ln_str(&ln, " shm=");
    w25_ln_u32(&ln, (unsigned long)ok_shm);
    w25_ln_str(&ln, " unm=");
    w25_ln_u32(&ln, (unsigned long)ok_unm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init
 * is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
