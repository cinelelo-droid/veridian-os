/* w25-futex-init.c -- the w25-futex persona: the first
 * futex(2) wait/wake path proven end-to-end inside the
 * veridian guest, on the wire.
 *
 * The leg shape (every counted mark emits AFTER its own rc
 * check, under the `w25fu` prefix; hush/diag marks emit under
 * the uncounted `w25fw` prefix so a garbled byte can never
 * bend the per-stage census):
 *
 *   ini  -- persona identity (pid 1 live).
 *   ega  -- FUTEX_WAIT with a wrong expected value on a
 *           live word -> -EAGAIN, the immediate-mismatch
 *           refusal door.
 *   ewk  -- FUTEX_WAKE(1) on a word with no waiters -> rc 0,
 *           the empty-queue door.
 *   tmo  -- FUTEX_WAIT + a 50ms timespec -> -ETIMEDOUT; the
 *           measured ms rides CLOCK_MONOTONIC before/after
 *           (the kernel's timeout shares that timebase, so
 *           the delta is honest guest-clock elapsed time).
 *   map  -- the child's stack arena (private anon mmap).
 *   crt  -- sys_clone waker thread: the NPTL flag set minus
 *           SETTLS (no TLS word needed; fs is inherited and
 *           unused) with PARENT_SETTID + CHILD_CLEARTID --
 *           ptid stores at create, ctid is CAS-published by
 *           the parent and drains + futex-wakes on exit.
 *   wak  -- THE rendezvous: the parent arms `w25fu_arm`, the
 *           child -- already parked or about to read -- sees
 *           the arm, takes a 100ms tail (the parent's
 *           publish-to-wait path is two syscalls, no COM1
 *           line between, so the tail is oversized-proof),
 *           bumps cond_a, and FUTEX_WAKEs one waiter. The
 *           parent's recorded waits/woke must show a real
 *           parked sleep, and the child's recorded wake rc
 *           (wkr=) must be exactly the 1 parked waiter.
 *   prv  -- the same rendezvous over FUTEX_WAIT_PRIVATE /
 *           FUTEX_WAKE_PRIVATE end to end (arm2 rendezvous
 *           also rides the private pair): the mm-shared futex
 *           still resolves through the private key because
 *           both threads share the mm via CLONE_VM.
 *   ext  -- the kernel's own wake: the parent arms
 *           `w25fu_join_in`, the child takes a 200ms exit
 *           tail (the pthread lane's proven window for the
 *           publish-to-ctid-poll path) and sys_exit()s; the
 *           CLONE_CHILD_CLEARTID door then writes 0 to ctid
 *           and issues the mm-SHARED-keyed futex wake, so the
 *           parent's wait MUST be FUTEX_WAIT shared (a
 *           private wait on ctid sleeps through it -- the pt
 *           lane's recorded lesson). waits/woke count the
 *           real rendezvous, not an already-drained slot.
 *   zro  -- FUTEX_WAKE(1) on cond_a after the queue drained
 *           -> rc 0: the post-rendezvous empty door.
 *   unm  -- munmap the stack arena.
 *   cnt  -- the parent's verbatim ledger: w= waits issued
 *           (ega + tmo + one per rendezvous leg), e= -EAGAIN
 *           returns, t= -ETIMEDOUT returns, z= empty-wake
 *           zero doors, k= wake calls issued, n= the child's
 *           recorded waiter-hit sum across both rendezvous
 *           wakes, pw= private waits issued, thr= children.
 *   all  -- aggregate: every per-leg ok field re-printed.
 *
 * Single-vCPU discipline (the pt lane's recorded lessons):
 * sched_yield does NOT deschedule the guest's single vCPU
 * (the running leg can race its whole budget before the peer
 * lands) -- rendezvous arms + real futex sleeps/tails are
 * what make every wake land on a parked waiter, and nothing
 * sits between an arm publish and the matching wait.
 */

#include "w25-futex-uart.h"

/* The arm rendezvous words: the child parks on each while it
 * reads 0; the parent stores 1 + wakes it only when its own
 * matching futex_wait is the very next thing it does. */
static volatile int w25fu_arm;
static volatile int w25fu_arm2;
static volatile int w25fu_join_in;

/* The two rendezvous condition words (shared + private) and
 * the solo-probe word for the ega/ewk/tmo doors. */
static volatile int w25fu_cond_a;
static volatile int w25fu_cond_b;
static volatile int w25fu_cond_e;

/* The create slots: ptid is kernel-stored at create
 * (PARENT_SETTID); ctid is registered for the exit-side
 * 0-write + futex wake (CHILD_CLEARTID stores nothing at
 * create -- the parent CAS-publishes the tid into it). */
static volatile int w25fu_ptid;
static volatile int w25fu_ctid;

/* The child's own records, read back by the parent after the
 * rendezvous: its gettid and the verbatim rcs its two
 * rendezvous wakes returned (each must be the 1 parked
 * waiter). */
static volatile long w25fu_kid_tid;
static volatile long w25fu_wkr_a;
static volatile long w25fu_wkr_b;

/* The parent's ledger -- recorded events, never literals. */
static unsigned long w25fu_w;
static unsigned long w25fu_e;
static unsigned long w25fu_t;
static unsigned long w25fu_z;
static unsigned long w25fu_k;
static unsigned long w25fu_pw;
static unsigned long w25fu_thr;

/* Wake-side tails: the publish-to-poll path on the parent is
 * two syscalls with no COM1 emit between -- tens of us worst
 * case; 100ms is oversized-proof for the cond rendezvous
 * legs, and the 200ms join tail is the pthread lane's
 * proven window for the ctid poll path. The tmo leg's 50ms
 * timeout is in the guest's own CLOCK_MONOTONIC domain. */
#define W25FU_WAKE_TAIL_NS 100000000ul /* 100 ms */
#define W25FU_EXIT_TAIL_NS 200000000ul /* 200 ms */
#define W25FU_TMO_NS       50000000ul  /* 50 ms  */
#define W25FU_STACK_LEN    65536

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * marker. Identical ordering to the pt lane's hush; the
 * marks emit under the uncounted `w25fw` prefix. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25fw printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25fw echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25fw echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25fw mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* A 16-nibble hex field for addresses (the 8-nibble shared
 * helper would clip a canonical 47-bit user address). */
static void w25fu_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* The waker child: two rendezvous wake legs (shared then
 * private), then the exit-tail join. Each leg: wait the arm
 * word, take the tail so the parent is provably parked on the
 * condition word, bump the word, wake exactly one waiter, and
 * record the wake's rc verbatim (the parked-waiter count the
 * kernel returned). */
static void w25fu_child(void)
{
    w25fu_kid_tid = w25_gettid();

    for (;;) {
        int cur = w25fu_arm;
        if (cur != 0)
            break;
        w25fu_futex((int *)&w25fu_arm, W25_FUTEX_WAIT, cur, 0);
    }
    w25_nanosleep(0, W25FU_WAKE_TAIL_NS);
    __sync_fetch_and_add(&w25fu_cond_a, 1);
    w25fu_wkr_a = w25fu_futex((int *)&w25fu_cond_a,
                            W25_FUTEX_WAKE, 1, 0);

    for (;;) {
        int cur = w25fu_arm2;
        if (cur != 0)
            break;
        w25fu_futex((int *)&w25fu_arm2, W25_FUTEX_WAIT_PRIVATE,
                    cur, 0);
    }
    w25_nanosleep(0, W25FU_WAKE_TAIL_NS);
    __sync_fetch_and_add(&w25fu_cond_b, 1);
    w25fu_wkr_b = w25fu_futex((int *)&w25fu_cond_b,
                            W25_FUTEX_WAKE_PRIVATE, 1, 0);

    /* Hold the ctid live until the parent is inside its join
     * poll, THEN take the exit tail so the kernel's
     * clear+wake lands inside a registered futex sleep. */
    for (;;) {
        int cur = w25fu_join_in;
        if (cur != 0)
            break;
        w25fu_futex((int *)&w25fu_join_in, W25_FUTEX_WAIT, cur,
                    0);
    }
    w25_nanosleep(0, W25FU_EXIT_TAIL_NS);
    __sync_synchronize();
    w25_exit(0);
}

/* The clone landing pad: the child resumes mid-call on its
 * fresh stack, so it reads no parent-frame local -- it goes
 * straight to the child work and sys_exit()s; it never
 * returns through here. noinline is load-bearing: inlined
 * into w25_main the child path keeps executing the parent's
 * frame-relative code on the new stack and spills above the
 * stack top (observed: SIGSEGV at stack_top+0xa0 on host). */
__attribute__((noinline)) static void w25fu_dispatch(long rc)
{
    if (rc != 0)
        return;
    w25fu_child();
    w25_exit(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    long rc_ega, rc_ewk, rc_tmo, rc_map, rc_crt, rc_zro, rc_unm;
    long ms_tmo = 0;
    long wa_waits = 0, wa_woke = 0;
    long pb_waits = 0, pb_woke = 0;
    long jn_waits = 0, jn_woke = 0;
    long wkr_n;
    int ok_ini, ok_ega, ok_ewk, ok_tmo, ok_map, ok_crt, ok_wak;
    int ok_prv, ok_ext, ok_zro, ok_unm, ok_cnt, ok_all;
    struct w25_timespec t0, t1, tmo;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: pid 1, ppid 0. */
    ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_flush(&ln);

    /* ega -- FUTEX_WAIT wrong-expected on a live word:
     * cond_e reads 0, expected is 7 -> -EAGAIN, the
     * mismatch refusal, issued and returned with no sleep. */
    w25fu_cond_e = 0;
    w25fu_w += 1;
    rc_ega = w25fu_futex((int *)&w25fu_cond_e, W25_FUTEX_WAIT,
                         7, 0);
    if (rc_ega == -W25FU_EAGAIN)
        w25fu_e += 1;
    ok_ega = rc_ega == -W25FU_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu ega rc=");
    w25fu_ln_i64(&ln, rc_ega);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ega);
    w25_ln_flush(&ln);

    /* ewk -- FUTEX_WAKE(1) on a word with no waiters:
     * rc 0, the empty-queue door. */
    w25fu_k += 1;
    rc_ewk = w25fu_futex((int *)&w25fu_cond_e, W25_FUTEX_WAKE,
                         1, 0);
    if (rc_ewk == 0)
        w25fu_z += 1;
    ok_ewk = rc_ewk == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu ewk rc=");
    w25fu_ln_i64(&ln, rc_ewk);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ewk);
    w25_ln_flush(&ln);

    /* tmo -- FUTEX_WAIT + 50ms timeout on a matching word
     * (cond_e still 0, expected 0): it sleeps, the kernel's
     * timer expires, rc is -ETIMEDOUT. ms rides
     * CLOCK_MONOTONIC before/after. */
    tmo.tv_sec = 0;
    tmo.tv_nsec = (long)W25FU_TMO_NS;
    (void)w25fu_clock_gettime(W25FU_CLOCK_MONOTONIC, &t0);
    w25fu_w += 1;
    rc_tmo = w25fu_futex((int *)&w25fu_cond_e, W25_FUTEX_WAIT,
                         0, &tmo);
    (void)w25fu_clock_gettime(W25FU_CLOCK_MONOTONIC, &t1);
    if (rc_tmo == -W25FU_ETIMEDOUT)
        w25fu_t += 1;
    ms_tmo = (t1.tv_sec - t0.tv_sec) * 1000 +
             (t1.tv_nsec - t0.tv_nsec) / 1000000;
    ok_tmo = rc_tmo == -W25FU_ETIMEDOUT;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu tmo rc=");
    w25fu_ln_i64(&ln, rc_tmo);
    w25_ln_str(&ln, " ms=");
    w25fu_ln_i64(&ln, ms_tmo);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_tmo);
    w25_ln_flush(&ln);

    /* map -- the child's stack arena. */
    rc_map = w25_mmap(0, W25FU_STACK_LEN,
                      W25_PROT_READ | W25_PROT_WRITE,
                      W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    ok_map = rc_map > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu map stk=");
    w25fu_hex16(&ln, rc_map < 0 ? 0 : (unsigned long)rc_map);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_flush(&ln);
    if (!ok_map) {
        w25_mark("veridian-ldd guest: w25fu map fail\n");
        park();
    }

    /* crt -- clone the waker: the NPTL flag set minus SETTLS
     * (the child needs no TLS word -- fs is inherited and
     * unused) with PARENT_SETTID + CHILD_CLEARTID so ctid is
     * the kernel's exit-side clear+wake slot. */
    w25fu_ptid = -1;
    w25fu_ctid = -1;
    rc_crt = w25_clone(W25_CLONE_VM | W25_CLONE_FS |
                       W25_CLONE_FILES | W25_CLONE_SIGHAND |
                       W25_CLONE_SYSVSEM | W25_CLONE_THREAD |
                       W25_CLONE_PARENT_SETTID |
                       W25_CLONE_CHILD_CLEARTID,
                       (unsigned long)rc_map + W25FU_STACK_LEN,
                       (int *)&w25fu_ptid, (int *)&w25fu_ctid,
                       (void *)0);
    w25fu_dispatch(rc_crt);
    /* Publish the child's tid into ctid -- CAS on -1 so a
     * child that already exited (ctid already 0 via the
     * kernel's clear) is not re-armed with a stale tid. */
    if (rc_crt > 0)
        (void)__sync_val_compare_and_swap(&w25fu_ctid, -1,
                                          (int)rc_crt);
    w25fu_thr += rc_crt > 0 ? 1 : 0;
    ok_crt = rc_crt > 0 && w25fu_ptid == (int)rc_crt;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu crt tid=");
    w25_ln_u32(&ln, rc_crt < 0 ? 0 : (unsigned long)rc_crt);
    w25_ln_str(&ln, " ptid=");
    w25_ln_u32(&ln, w25fu_ptid < 0 ? 0 : (unsigned long)w25fu_ptid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_crt);
    w25_ln_flush(&ln);
    if (!ok_crt) {
        w25_mark("veridian-ldd guest: w25fu crt fail\n");
        park();
    }

    /* wak -- the shared rendezvous: arm the child's wake,
     * then wait cond_a while it reads <1. NOTHING sits
     * between the publish and the poll -- a COM1 line here
     * is tens of ms of byte-polled UART the child's tail
     * would have to out-live. */
    w25fu_arm = 1;
    w25fu_k += 1;
    (void)w25fu_futex((int *)&w25fu_arm, W25_FUTEX_WAKE, 1, 0);
    for (;;) {
        int cur = w25fu_cond_a;
        if (cur >= 1)
            break;
        w25fu_w += 1;
        wa_waits += 1;
        if (w25fu_futex((int *)&w25fu_cond_a, W25_FUTEX_WAIT,
                        cur, 0) == 0)
            wa_woke += 1;
    }
    ok_wak = wa_waits >= 1 && wa_woke >= 1 && w25fu_cond_a == 1 &&
             w25fu_wkr_a == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu wak waits=");
    w25fu_ln_i64(&ln, wa_waits);
    w25_ln_str(&ln, " woke=");
    w25fu_ln_i64(&ln, wa_woke);
    w25_ln_str(&ln, " val=");
    w25_ln_u32(&ln, (unsigned long)w25fu_cond_a);
    w25_ln_str(&ln, " wkr=");
    w25fu_ln_i64(&ln, w25fu_wkr_a);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_wak);
    w25_ln_flush(&ln);

    /* prv -- the PRIVATE rendezvous: same shape end to end
     * on the private queue pair (the child's arm2 wait and
     * this wait both ride _PRIVATE; the mm is shared via
     * CLONE_VM so the private key resolves). */
    w25fu_arm2 = 1;
    w25fu_k += 1;
    (void)w25fu_futex((int *)&w25fu_arm2, W25_FUTEX_WAKE_PRIVATE,
                      1, 0);
    for (;;) {
        int cur = w25fu_cond_b;
        if (cur >= 1)
            break;
        w25fu_w += 1;
        w25fu_pw += 1;
        pb_waits += 1;
        if (w25fu_futex((int *)&w25fu_cond_b,
                        W25_FUTEX_WAIT_PRIVATE, cur, 0) == 0)
            pb_woke += 1;
    }
    ok_prv = pb_waits >= 1 && pb_woke >= 1 && w25fu_cond_b == 1 &&
             w25fu_wkr_b == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu prv waits=");
    w25fu_ln_i64(&ln, pb_waits);
    w25_ln_str(&ln, " woke=");
    w25fu_ln_i64(&ln, pb_woke);
    w25_ln_str(&ln, " val=");
    w25_ln_u32(&ln, (unsigned long)w25fu_cond_b);
    w25_ln_str(&ln, " wkr=");
    w25fu_ln_i64(&ln, w25fu_wkr_b);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_prv);
    w25_ln_flush(&ln);

    /* The w25fw diag line -- internal state the counted
     * marks don't carry (uncounted so it can never bend the
     * census). */
    w25_ln_str(&ln, "veridian-ldd guest: w25fw dbg kid=");
    w25fu_ln_i64(&ln, w25fu_kid_tid);
    w25_ln_str(&ln, " arm=");
    w25_ln_u32(&ln, (unsigned long)w25fu_arm);
    w25_ln_str(&ln, " arm2=");
    w25_ln_u32(&ln, (unsigned long)w25fu_arm2);
    w25_ln_str(&ln, " ca=");
    w25_ln_u32(&ln, (unsigned long)w25fu_cond_a);
    w25_ln_str(&ln, " cb=");
    w25_ln_u32(&ln, (unsigned long)w25fu_cond_b);
    w25_ln_str(&ln, " ctid=");
    w25fu_ln_i64(&ln, w25fu_ctid);
    w25_ln_str(&ln, " w=");
    w25_ln_u32(&ln, w25fu_w);
    w25_ln_str(&ln, " k=");
    w25_ln_u32(&ln, w25fu_k);
    w25_ln_str(&ln, "\n");
    w25_ln_flush(&ln);

    /* ext -- the kernel's own exit wake: arm the child's
     * exit tail, then FUTEX_WAIT shared on ctid (the
     * clear_child_tid wake is mm-shared-keyed -- a _PRIVATE
     * wait sleeps through it forever). waits/woke count the
     * real rendezvous. */
    w25fu_join_in = 1;
    w25fu_k += 1;
    (void)w25fu_futex((int *)&w25fu_join_in, W25_FUTEX_WAKE, 1,
                      0);
    for (;;) {
        int cur = w25fu_ctid;
        if (cur == 0)
            break;
        w25fu_w += 1;
        jn_waits += 1;
        if (w25fu_futex((int *)&w25fu_ctid, W25_FUTEX_WAIT,
                        cur, 0) == 0)
            jn_woke += 1;
    }
    ok_ext = jn_waits >= 1 && jn_woke >= 1 && w25fu_ctid == 0 &&
             w25fu_kid_tid == rc_crt;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu ext waits=");
    w25fu_ln_i64(&ln, jn_waits);
    w25_ln_str(&ln, " woke=");
    w25fu_ln_i64(&ln, jn_woke);
    w25_ln_str(&ln, " ctid=");
    w25_ln_u32(&ln, (unsigned long)w25fu_ctid);
    w25_ln_str(&ln, " kid=");
    w25fu_ln_i64(&ln, w25fu_kid_tid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ext);
    w25_ln_flush(&ln);

    /* zro -- FUTEX_WAKE(1) on cond_a with the queue drained:
     * rc 0 again, the post-rendezvous empty door. */
    w25fu_k += 1;
    rc_zro = w25fu_futex((int *)&w25fu_cond_a, W25_FUTEX_WAKE,
                         1, 0);
    if (rc_zro == 0)
        w25fu_z += 1;
    ok_zro = rc_zro == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu zro rc=");
    w25fu_ln_i64(&ln, rc_zro);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_zro);
    w25_ln_flush(&ln);

    /* unm -- munmap the stack arena (post-join: the child's
     * stack is dead memory now). */
    rc_unm = w25_munmap((unsigned long)rc_map, W25FU_STACK_LEN);
    ok_unm = rc_unm == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu unm rc=");
    w25fu_ln_i64(&ln, rc_unm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_unm);
    w25_ln_flush(&ln);
    if (!ok_unm) {
        w25_mark("veridian-ldd guest: w25fu unm fail\n");
        park();
    }

    /* cnt -- the verbatim ledger. w = every issued wait call
     * (ega + tmo + one per rendezvous leg); e = -EAGAIN
     * returns; t = -ETIMEDOUT returns; z = empty-wake rc 0
     * doors (ewk + zro); k = wake calls issued; n = the
     * child's recorded waiter-hit sum (wkr_a + wkr_b);
     * pw = private waits issued; thr = children created. */
    wkr_n = w25fu_wkr_a + w25fu_wkr_b;
    ok_cnt = w25fu_w == 5 && w25fu_e == 1 && w25fu_t == 1 &&
             w25fu_z == 2 && w25fu_k == 5 && wkr_n == 2 &&
             w25fu_pw == 1 && w25fu_thr == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu cnt w=");
    w25_ln_u32(&ln, w25fu_w);
    w25_ln_str(&ln, " e=");
    w25_ln_u32(&ln, w25fu_e);
    w25_ln_str(&ln, " t=");
    w25_ln_u32(&ln, w25fu_t);
    w25_ln_str(&ln, " z=");
    w25_ln_u32(&ln, w25fu_z);
    w25_ln_str(&ln, " k=");
    w25_ln_u32(&ln, w25fu_k);
    w25_ln_str(&ln, " n=");
    w25fu_ln_i64(&ln, wkr_n);
    w25_ln_str(&ln, " pw=");
    w25_ln_u32(&ln, w25fu_pw);
    w25_ln_str(&ln, " thr=");
    w25_ln_u32(&ln, w25fu_thr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_flush(&ln);

    /* all -- every per-leg ok field re-printed: a suppressed
     * leg or a skipped stage changes a printed field. */
    ok_all = ok_ini && ok_ega && ok_ewk && ok_tmo && ok_map &&
             ok_crt && ok_wak && ok_prv && ok_ext && ok_zro &&
             ok_unm && ok_cnt;
    w25_ln_str(&ln, "veridian-ldd guest: w25fu all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " ega=");
    w25_ln_u32(&ln, (unsigned long)ok_ega);
    w25_ln_str(&ln, " ewk=");
    w25_ln_u32(&ln, (unsigned long)ok_ewk);
    w25_ln_str(&ln, " tmo=");
    w25_ln_u32(&ln, (unsigned long)ok_tmo);
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_str(&ln, " crt=");
    w25_ln_u32(&ln, (unsigned long)ok_crt);
    w25_ln_str(&ln, " wak=");
    w25_ln_u32(&ln, (unsigned long)ok_wak);
    w25_ln_str(&ln, " prv=");
    w25_ln_u32(&ln, (unsigned long)ok_prv);
    w25_ln_str(&ln, " ext=");
    w25_ln_u32(&ln, (unsigned long)ok_ext);
    w25_ln_str(&ln, " zro=");
    w25_ln_u32(&ln, (unsigned long)ok_zro);
    w25_ln_str(&ln, " unm=");
    w25_ln_u32(&ln, (unsigned long)ok_unm);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_all);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc
 * init is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
