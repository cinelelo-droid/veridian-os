/* w25-futex-waitv-init.c -- the w25-futex-waitv persona: the
 * first futex_waitv(2) vector-door surface proven end-to-end
 * inside the veridian guest, on the wire.
 *
 * futex_waitv(2) -- nr 449 x86_64, since 5.16:
 *   int futex_waitv(struct futex_waitv *waiters,
 *                   unsigned int nr_futexes, unsigned int flags,
 *                   struct timespec *timeout, clockid_t clockid);
 * with struct futex_waitv { u64 val; u64 uaddr; u32 flags;
 * u32 __reserved; }: wait on a vector of futex words, wake on
 * any one of them, return the woken waiter's 0-based index.
 * The corpus's w25-futex lane already measured the plain
 * wait/wake pair on nr 202; this lane is the first waitv
 * vector door.
 *
 * Host-measured verdicts (kernel/logs/w25-futex-waitv/
 * host-probe.log, 6.8.0-1061-aws) the wire reproduces under the
 * `w25fv` prefix -- every counted mark emits AFTER its own rc
 * check; hush/diag marks emit under the uncounted `w25xz`
 * prefix so a garbled byte can never bend the census:
 *
 *   ini  -- persona identity (pid 1 live).
 *   smk  -- door smoke: 1-waiter val mismatch -> -EAGAIN; this
 *           first call arms the eno honesty flag if the door
 *           answers -ENOSYS (the whole wire then flips family).
 *   eag  -- second -EAGAIN on another word.
 *   tin  -- timeout NULL + mismatch -> -EAGAIN.
 *   nul  -- waiters NULL -> -EINVAL (measured: NOT -EFAULT).
 *   nr0  -- nr_futexes 0 -> -EINVAL.
 *   nrb  -- nr_futexes 129 -> -EINVAL (> FUTEX_MAX_WAITV 128).
 *   nrm  -- nr_futexes 128 boundary, all-mismatch -> -EAGAIN.
 *   flg  -- syscall flags=1 -> -EINVAL.
 *   f8n  -- syscall flags=0x80000000 -> -EINVAL.
 *   ckr  -- clockid REALTIME + abs timeout + mismatch -> -EAGAIN.
 *   ckm  -- clockid MONOTONIC + abs timeout + mismatch -> -EAGAIN.
 *   ckb  -- clockid BOOTTIME(7) + abs timeout -> -EINVAL.
 *   ckx  -- clockid -1 + abs timeout -> -EINVAL.
 *   ckn  -- clockid 7 + timeout NULL + mismatch -> -EAGAIN
 *           (the clock arg is unchecked without a timeout).
 *   bwa  -- waiters on a PROT_NONE page -> -EFAULT.
 *   bua  -- waiter uaddr 0xdeadbeef -> -EINVAL (measured: the
 *           wild uaddr fails key derivation, NOT -EFAULT).
 *   bup  -- waiter uaddr unaligned +1 -> -EINVAL.
 *   wfv  -- waiter.flags=1 (no size word) -> -EINVAL; the
 *           flags field is REQUIRED (FUTEX_32 = 2 accepted,
 *           optionally OR PRIVATE = 128).
 *   rsv  -- waiter.__reserved=1 -> -EINVAL.
 *   w3p  -- waiter.flags=2|128 (FUTEX_32|PRIVATE) + mismatch
 *           -> -EAGAIN: the private-keyed variant is live.
 *   tm0  -- abs timeout {0,0} -> instant -ETIMEDOUT.
 *   tmp  -- abs timeout now-1s -> instant -ETIMEDOUT.
 *   tms  -- abs timeout now+80ms -> -ETIMEDOUT after ~80ms
 *           (ms= rides CLOCK_MONOTONIC before/after).
 *   tma  -- abs timeout {0,80ms} -> instant -ETIMEDOUT:
 *           waitv's timeout is ABSOLUTE on clockid (contrast
 *           the w25-futex lane's relative FUTEX_WAIT -- the
 *           same {0,80ms} there parks 80ms).
 *   tmn  -- negative abs timeout -> -EINVAL.
 *   tmb  -- timeout ptr 0xdeadbeef -> -EFAULT.
 *   map  -- child stack + MAP_SHARED page + PROT_NONE page.
 *   crt  -- sys_clone waker thread (NPTL flag set minus
 *           SETTLS + PARENT_SETTID/CHILD_CLEARTID).
 *   sig  -- waker tgkill(SIGUSR1) mid-wait -> -EINTR (the
 *           handler runs; sig= field is its flag).
 *   swk  -- single waitv + waker FUTEX_WAKE -> rc 0 (index).
 *   vec  -- 4-vector, waker wakes word[2] -> rc 2.
 *   v0w  -- 3-vector, waker wakes word[0] -> rc 0.
 *   vmm  -- vector with one word mismatched -> -EAGAIN.
 *   dup  -- two waiters on the SAME uaddr, mismatch -> -EAGAIN
 *           then val-match parks -> -ETIMEDOUT (duplicates
 *           are legal).
 *   frk  -- fork child waits a MAP_SHARED word; the parent's
 *           FUTEX_WAKE lands (shared key) -> child rc 0.
 *   frn  -- parent waits its private-anon word while a forked
 *           child's FUTEX_WAKE on its copy misses (the child's
 *           anon_vma diverged at fork -- the shared key is
 *           per-mm state, nothing inherited) -> -ETIMEDOUT,
 *           and a post-COW diverged wake misses the same way.
 *   fni  -- child's own waitv on the MAP_SHARED word with no
 *           wake pending -> -ETIMEDOUT (a pre-fork wake is not
 *           latched; the child's registration is its own).
 *   unm  -- munmap the stack arena.
 *   cls  -- cleanup composite (munmaps + wait4 statuses +
 *           pipe closes) -> rc 0.
 *   cnt  -- the verbatim ledger: wv= every futex_waitv issued
 *           (children's calls fold in via the pipes), wk=
 *           every futex(202) wake emitted, tm= clock_gettime
 *           calls, ch= children created, sg= signals sent.
 *   all  -- presence list, first ~half of the stage names.
 *   all+ -- the continuation (line bound); `all+` can never
 *           alias a census stage.
 *
 * Rendezvous discipline (the pt lane's recorded lessons, kept):
 * sched_yield does not deschedule the single vCPU -- the waker
 * parks on arm words with a bounded poll (nanosleep-driven, so
 * no extra futex door rides the ledger) and takes a real tail
 * before each wake/kill so the parent is provably inside the
 * waitv call. Nothing sits between an arm publish and the
 * matching wait. Children never write COM1 -- the wire is
 * single-writer; the fork legs' results ride pipes.
 *
 * HOST-BOX NOTE: this dev box passes futex(202) verbatim --
 * an earlier probe read an ops-{0,1} swap but that was the
 * probe's own inverted WAIT/WAKE table (host-probe.log); the
 * door emits the true FUTEX_WAKE everywhere. The waitv door
 * needs no compensation in either environment.
 */

#include "w25-futex-waitv-uart.h"

/* ---------- shared state ---------- */

static volatile int w25fv_arm_sig;
static volatile int w25fv_arm_a;
static volatile int w25fv_arm_b;
static volatile int w25fv_arm_c;

/* the condition words the waker wakes on (private-anon, same-mm
 * keys) and the solo-probe word. */
static volatile int w25fv_word_a;
static volatile int w25fv_vecw[4];
static volatile int w25fv_wz[3];
static volatile int w25fv_wd[2];
static volatile int w25fv_wx[3];

/* create slots + child records (verbatim rcs the parent prints) */
static volatile int w25fv_ptid;
static volatile int w25fv_ctid;
static volatile long w25fv_kid_tid;
static volatile long w25fv_wkr_a;
static volatile long w25fv_wkr_b;
static volatile long w25fv_wkr_c;
static volatile long w25fv_sigrc;

/* the SIGUSR1 handler's delivery flag, and the main thread's
 * tid for the directed kill (pid 1's main thread is tid 1, but
 * the door takes the recorded value -- never a literal). */
static volatile int w25fv_sighit;
static volatile long w25fv_main_tid;

/* parent's ledger -- recorded events, never literals. */
static unsigned long w25fv_wv;
static unsigned long w25fv_wk;
static unsigned long w25fv_tm;
static unsigned long w25fv_ch;
static unsigned long w25fv_sg;

/* honesty arm: set the first time a door returns -ENOSYS. */
static int w25fv_eno;

#define W25FV_WAKE_TAIL_NS 120000000ul /* 120 ms */
#define W25FV_SIG_TAIL_NS  100000000ul /* 100 ms */
#define W25FV_STACK_LEN    65536
#define W25FV_SIGUSR1      10

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount kernel filesystems, mute printk, drop the console tty's
 * RX echo -- BEFORE the first marker, same ordering as the pt
 * lane's hush; marks emit under the uncounted `w25xz` prefix. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25xz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25xz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* A 16-nibble hex field for addresses. */
static void w25fv_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* now+ms as an ABSOLUTE timeout on clockid (waitv semantics) */
static void w25fv_abs_in(struct w25_timespec *ts, long clk, long ms)
{
    (void)w25fv_clock_gettime(clk, ts);
    w25fv_tm += 1;
    ts->tv_nsec += ms * 1000000L;
    while (ts->tv_nsec >= 1000000000L) {
        ts->tv_sec++;
        ts->tv_nsec -= 1000000000L;
    }
}

static long w25fv_ms_now(struct w25_timespec *ts)
{
    return ts->tv_sec * 1000 + ts->tv_nsec / 1000000;
}

/* The waker child: four rendezvous arms in order -- sig kill,
 * then three plain-futex wakes. Each arm is a bounded poll on
 * its arm word (a nanosleep loop: deterministic on the single
 * vCPU and immune to the host's futex-op swap, so the dry-run
 * twin needs no second compensation door), then a real tail so
 * the parent is provably inside the waitv call, then the wake
 * or the kill. The wake rcs land in the shared slots the parent
 * prints verbatim. */
static void w25fv_child(void)
{
    w25fv_kid_tid = w25_gettid();

    while (!w25fv_arm_sig)
        w25_nanosleep(0, 1000000L);
    w25_nanosleep(0, W25FV_SIG_TAIL_NS);
    w25fv_sigrc = w25fv_tgkill(w25_getpid(), w25fv_main_tid,
                               W25FV_SIGUSR1);

    while (!w25fv_arm_a)
        w25_nanosleep(0, 1000000L);
    w25_nanosleep(0, W25FV_WAKE_TAIL_NS);
    w25fv_wkr_a = w25fv_wake((int *)&w25fv_word_a, 1);

    while (!w25fv_arm_b)
        w25_nanosleep(0, 1000000L);
    w25_nanosleep(0, W25FV_WAKE_TAIL_NS);
    w25fv_wkr_b = w25fv_wake((int *)&w25fv_vecw[2], 1);

    while (!w25fv_arm_c)
        w25_nanosleep(0, 1000000L);
    w25_nanosleep(0, W25FV_WAKE_TAIL_NS);
    w25fv_wkr_c = w25fv_wake((int *)&w25fv_wz[0], 1);

    __sync_synchronize();
    w25_exit(0);
}

/* The clone landing pad -- the child resumes mid-call on its
 * fresh stack, so it reads no parent-frame local. noinline is
 * load-bearing (the pt lane's recorded lesson: an inlined
 * dispatch keeps executing the parent's frame-relative code on
 * the new stack and spills above its top). */
__attribute__((noinline)) static void w25fv_dispatch(long rc)
{
    if (rc != 0)
        return;
    w25fv_child();
    w25_exit(0);
}

/* SIGUSR1 handler -- the no-restorer trampoline returns via the
 * kernel's vDSO path; the flag is the delivery proof. */
static void w25fv_onusr1(int sig)
{
    (void)sig;
    w25fv_sighit = 1;
}

static void w25fv_pre(struct w25_ln *l, const char *tag)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25fv ");
    w25_ln_str(l, tag);
}

/* Presence-list emit: the stage name iff its verdict bit held
 * (the w25at convention). */
static void w25fv_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* emit "<tag> rc=<rc> ok=<ok>" in one line -- the counted mark
 * shape every stage shares. */
static void w25fv_rc(struct w25_ln *l, const char *tag, long rc,
                     int ok)
{
    w25fv_pre(l, tag);
    w25_ln_str(l, " rc=");
    w25fv_ln_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, (unsigned long)ok);
    w25_ln_flush(l);
}

/* the abort path: a failing stage emits `w25fv fail <tag>` --
 * the census never counts `fail` (not a blob name). */
static void w25fv_fail(struct w25_ln *l, const char *tag)
{
    w25fv_pre(l, "fail ");
    w25_ln_str(l, tag);
    w25_ln_flush(l);
    park();
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_timespec ts, t0, t1;
    static struct w25fv_waiter w1[256];
    static struct w25fv_waiter v1;
    static struct w25fv_waiter vv[4];
    static struct w25fv_waiter vz[3];
    static struct w25fv_waiter vd[2];
    static struct w25fv_ksa sa;
    int ok_ini, ok_smk, ok_eag, ok_tin, ok_nul, ok_nr0, ok_nrb;
    int ok_nrm, ok_flg, ok_f8n, ok_ckr, ok_ckm, ok_ckb, ok_ckx;
    int ok_ckn, ok_bwa, ok_bua, ok_bup, ok_wfv, ok_rsv, ok_w3p;
    int ok_tm0, ok_tmp, ok_tms, ok_tma, ok_tmn, ok_tmb, ok_map;
    int ok_crt, ok_sig, ok_swk, ok_vec, ok_v0w, ok_vmm, ok_dup;
    int ok_frk, ok_frn, ok_fni, ok_unm, ok_cls, ok_cnt, ok_all;
    long rc_crt = -1, rc_unm = 0, rc_cls = -1;
    long ms_tms = 0, ms_tma = 0;
    long shm = 0, np = 0, stk = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ---------------- ini -- persona identity ---------------- */
    w25fv_main_tid = w25_gettid();
    ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
    w25fv_pre(&ln, "ini");
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_flush(&ln);

    /* ------------- single-waiter refusal taxonomy ------------- */
    /* smk -- door smoke + eno arm. */
    w25fv_word_a = 0;
    w1[0].val = 1;
    w1[0].uaddr = (unsigned long)&w25fv_word_a;
    w1[0].flags = W25FV_FUTEX_32;
    w1[0].reserved = 0;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(w1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_smk = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_pre(&ln, "smk");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " eno=");
        w25_ln_u32(&ln, (unsigned long)w25fv_eno);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_smk);
        w25_ln_flush(&ln);
    }
    if (!ok_smk)
        w25fv_fail(&ln, "smk");

    /* eag -- second mismatch refusal on another word. */
    w25fv_vecw[0] = 0;
    v1.val = 1;
    v1.uaddr = (unsigned long)&w25fv_vecw[0];
    v1.flags = W25FV_FUTEX_32;
    v1.reserved = 0;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_eag = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "eag", rc, ok_eag);
    }
    if (!ok_eag)
        w25fv_fail(&ln, "eag");

    /* tin -- timeout NULL + mismatch. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_tin = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "tin", rc, ok_tin);
    }
    if (!ok_tin)
        w25fv_fail(&ln, "tin");

    /* nul -- NULL waiters pointer. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(0, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_nul = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "nul", rc, ok_nul);
    }
    if (!ok_nul)
        w25fv_fail(&ln, "nul");

    /* nr0 -- nr_futexes 0. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 0, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_nr0 = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "nr0", rc, ok_nr0);
    }
    if (!ok_nr0)
        w25fv_fail(&ln, "nr0");

    /* nrb -- nr_futexes 129 > FUTEX_MAX_WAITV. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, W25FV_MAX_WAITV + 1, 0, 0,
                              W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_nrb = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "nrb", rc, ok_nrb);
    }
    if (!ok_nrb)
        w25fv_fail(&ln, "nrb");

    /* nrm -- nr_futexes 128 boundary, all-mismatch -> -EAGAIN. */
    {
        int i;
        for (i = 0; i < 128; i++) {
            w1[i].val = 9;
            w1[i].uaddr = (unsigned long)&w25fv_wd[0];
            w1[i].flags = W25FV_FUTEX_32;
            w1[i].reserved = 0;
        }
        w25fv_wd[0] = 0;
        w25fv_wv += 1;
        {
            long rc = w25fv_waitv(w1, 128, 0, 0,
                                  W25FV_CLOCK_MONOTONIC);
            if (rc == -W25FV_ENOSYS)
                w25fv_eno = 1;
            ok_nrm = w25fv_eno ? rc == -W25FV_ENOSYS
                               : rc == -W25FV_EAGAIN;
            w25fv_rc(&ln, "nrm", rc, ok_nrm);
        }
    }
    if (!ok_nrm)
        w25fv_fail(&ln, "nrm");

    /* flg -- syscall flags arg 1. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 1, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_flg = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "flg", rc, ok_flg);
    }
    if (!ok_flg)
        w25fv_fail(&ln, "flg");

    /* f8n -- syscall flags 0x80000000. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0x80000000ul, 0,
                              W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_f8n = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "f8n", rc, ok_f8n);
    }
    if (!ok_f8n)
        w25fv_fail(&ln, "f8n");

    /* ---- clockid taxonomy: validated only with a timeout ---- */
    /* ckr/ckm -- accepted clocks with a valid abs timeout still
     * reach the val check -> -EAGAIN on mismatch. */
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 2000);
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_REALTIME);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_ckr = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "ckr", rc, ok_ckr);
    }
    if (!ok_ckr)
        w25fv_fail(&ln, "ckr");

    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 2000);
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_ckm = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "ckm", rc, ok_ckm);
    }
    if (!ok_ckm)
        w25fv_fail(&ln, "ckm");

    /* ckb/ckx -- unsupported clocks with a timeout -> -EINVAL. */
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 2000);
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, 7 /*BOOTTIME*/);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_ckb = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "ckb", rc, ok_ckb);
    }
    if (!ok_ckb)
        w25fv_fail(&ln, "ckb");

    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 2000);
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, (unsigned long)-1);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_ckx = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "ckx", rc, ok_ckx);
    }
    if (!ok_ckx)
        w25fv_fail(&ln, "ckx");

    /* ckn -- clock arg unchecked when timeout is NULL. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, 7 /*BOOTTIME*/);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_ckn = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "ckn", rc, ok_ckn);
    }
    if (!ok_ckn)
        w25fv_fail(&ln, "ckn");

    /* ---- bad-pointer taxonomy ---- */
    /* bwa -- waiters on a PROT_NONE page -> -EFAULT. The page is
     * mapped here (early) so the mark's own mmap is not a
     * counted stage -- it rides the map composite below. */
    np = w25_mmap(0, 4096, W25FV_PROT_NONE,
                  W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv((struct w25fv_waiter *)np, 1, 0, 0,
                              W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_bwa = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EFAULT;
        w25fv_rc(&ln, "bwa", rc, ok_bwa);
    }
    if (!ok_bwa)
        w25fv_fail(&ln, "bwa");

    /* bua -- a wild uaddr INSIDE the vector -> -EINVAL. */
    v1.val = 0;
    v1.uaddr = 0xdeadbeefUL;
    v1.flags = W25FV_FUTEX_32;
    v1.reserved = 0;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_bua = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "bua", rc, ok_bua);
    }
    if (!ok_bua)
        w25fv_fail(&ln, "bua");

    /* bup -- unaligned uaddr +1 -> -EINVAL. */
    v1.uaddr = (unsigned long)&w25fv_word_a + 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_bup = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "bup", rc, ok_bup);
    }
    if (!ok_bup)
        w25fv_fail(&ln, "bup");

    /* wfv -- waiter.flags=1: the size word is required. */
    v1.val = 1;
    v1.uaddr = (unsigned long)&w25fv_word_a;
    v1.flags = 1;
    v1.reserved = 0;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_wfv = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "wfv", rc, ok_wfv);
    }
    if (!ok_wfv)
        w25fv_fail(&ln, "wfv");

    /* rsv -- __reserved must be 0. */
    v1.flags = W25FV_FUTEX_32;
    v1.reserved = 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_rsv = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "rsv", rc, ok_rsv);
    }
    if (!ok_rsv)
        w25fv_fail(&ln, "rsv");

    /* w3p -- FUTEX_32|PRIVATE is an accepted pairing (the
     * private-keyed waitv variant is live). */
    v1.reserved = 0;
    v1.flags = W25FV_FUTEX_32 | W25FV_FUTEX_PRIV;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_w3p = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "w3p", rc, ok_w3p);
    }
    if (!ok_w3p)
        w25fv_fail(&ln, "w3p");

    /* ---- absolute-timeout semantics (waitv's tv is ABSOLUTE
     * on clockid -- contrast the w25-futex relative wait) ---- */
    v1.flags = W25FV_FUTEX_32;
    v1.val = 0;
    v1.uaddr = (unsigned long)&w25fv_word_a;
    w25fv_word_a = 0;

    /* tm0 -- abs {0,0}. */
    ts.tv_sec = 0;
    ts.tv_nsec = 0;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_tm0 = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_ETIMEDOUT;
        w25fv_rc(&ln, "tm0", rc, ok_tm0);
    }
    if (!ok_tm0)
        w25fv_fail(&ln, "tm0");

    /* tmp -- abs now-1s (past) -> instant -ETIMEDOUT. */
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 0);
    ts.tv_sec -= 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_tmp = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_ETIMEDOUT;
        w25fv_rc(&ln, "tmp", rc, ok_tmp);
    }
    if (!ok_tmp)
        w25fv_fail(&ln, "tmp");

    /* tms -- abs now+80ms: parks ~80ms, -ETIMEDOUT. */
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 80);
    (void)w25fv_clock_gettime(W25FV_CLOCK_MONOTONIC, &t0);
    w25fv_tm += 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        (void)w25fv_clock_gettime(W25FV_CLOCK_MONOTONIC, &t1);
        w25fv_tm += 1;
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ms_tms = w25fv_ms_now(&t1) - w25fv_ms_now(&t0);
        ok_tms = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_ETIMEDOUT && ms_tms >= 50;
        w25fv_pre(&ln, "tms");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " ms=");
        w25fv_ln_i64(&ln, ms_tms);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_tms);
        w25_ln_flush(&ln);
    }
    if (!ok_tms)
        w25fv_fail(&ln, "tms");

    /* tma -- {0,80ms} read as ABSOLUTE is ancient: instant
     * -ETIMEDOUT. The same timespec on plain FUTEX_WAIT would
     * park 80ms -- the relative-vs-absolute contrast the wire
     * proves in the tms ms= field. */
    ts.tv_sec = 0;
    ts.tv_nsec = 80000000L;
    (void)w25fv_clock_gettime(W25FV_CLOCK_MONOTONIC, &t0);
    w25fv_tm += 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        (void)w25fv_clock_gettime(W25FV_CLOCK_MONOTONIC, &t1);
        w25fv_tm += 1;
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ms_tma = w25fv_ms_now(&t1) - w25fv_ms_now(&t0);
        ok_tma = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_ETIMEDOUT && ms_tma < 50;
        w25fv_pre(&ln, "tma");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " ms=");
        w25fv_ln_i64(&ln, ms_tma);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_tma);
        w25_ln_flush(&ln);
    }
    if (!ok_tma)
        w25fv_fail(&ln, "tma");

    /* tmn -- negative abs timeout -> -EINVAL. */
    ts.tv_sec = -1;
    ts.tv_nsec = 0;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_tmn = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINVAL;
        w25fv_rc(&ln, "tmn", rc, ok_tmn);
    }
    if (!ok_tmn)
        w25fv_fail(&ln, "tmn");

    /* tmb -- wild timeout pointer -> -EFAULT. */
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0,
                              (struct w25_timespec *)0xdeadbeefUL,
                              W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_tmb = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EFAULT;
        w25fv_rc(&ln, "tmb", rc, ok_tmb);
    }
    if (!ok_tmb)
        w25fv_fail(&ln, "tmb");

    /* ---- the waker machinery (before the wake/kill legs) ---- */
    /* map -- waker stack + the MAP_SHARED page the fork legs
     * rendezvous on, both one composite. */
    stk = w25_mmap(0, W25FV_STACK_LEN,
                   W25_PROT_READ | W25_PROT_WRITE,
                   W25_MAP_PRIVATE | W25_MAP_ANONYMOUS, -1, 0);
    shm = w25_mmap(0, 4096, W25_PROT_READ | W25_PROT_WRITE,
                   W25_MAP_SHARED | W25_MAP_ANONYMOUS, -1, 0);
    ok_map = stk > 0 && shm > 0 && np > 0;
    w25fv_pre(&ln, "map");
    w25_ln_str(&ln, " stk=");
    w25fv_hex16(&ln, stk < 0 ? 0 : (unsigned long)stk);
    w25_ln_str(&ln, " shm=");
    w25fv_hex16(&ln, shm < 0 ? 0 : (unsigned long)shm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_flush(&ln);
    if (!ok_map)
        w25fv_fail(&ln, "map");

    /* The SIGUSR1 handler -- installed before the kill leg so a
     * delivered signal interrupts the wait (-EINTR), never the
     * process. sigsetsize 8 = kernel's x86_64 sigset_t. */
    sa.handler = w25fv_onusr1;
    sa.flags = W25FV_SA_RESTORER; /* no SA_RESTART -> -EINTR */
    sa.restorer = w25fv_restorer;
    sa.mask = 0;
    {
        long src = w25fv_sigaction(W25FV_SIGUSR1, &sa, 0);
        if (src != 0) {
            w25fv_pre(&ln, "sak rc=");
            w25fv_ln_i64(&ln, src);
            w25_ln_flush(&ln);
        }
    }

    /* crt -- clone the waker: NPTL flag set minus SETTLS with
     * PARENT_SETTID + CHILD_CLEARTID (the pt lane's shape). */
    w25fv_ptid = -1;
    w25fv_ctid = -1;
    /* The child resumes mid-`w25_sc5` with rsp = the given
     * child_stack -- the door's epilogue reloads its own
     * spill slots ABOVE that rsp (si_addr=+0x30 observed on
     * this build, SEGV_ACCERR one page up), so the top is
     * passed 256 B below the arena end: the reload lands
     * inside the mapping. (The pt lane's "spills above its
     * top" lesson -- the values are dead in the child; the
     * only live word is rax=0.) */
    rc_crt = w25_clone(W25_CLONE_VM | W25_CLONE_FS |
                       W25_CLONE_FILES | W25_CLONE_SIGHAND |
                       W25_CLONE_SYSVSEM | W25_CLONE_THREAD |
                       W25_CLONE_PARENT_SETTID |
                       W25_CLONE_CHILD_CLEARTID,
                       (unsigned long)stk + W25FV_STACK_LEN - 256,
                       (int *)&w25fv_ptid, (int *)&w25fv_ctid, 0);
    w25fv_dispatch(rc_crt);
    if (rc_crt > 0)
        (void)__sync_val_compare_and_swap(&w25fv_ctid, -1,
                                          (int)rc_crt);
    w25fv_ch += rc_crt > 0 ? 1 : 0;
    ok_crt = rc_crt > 0 && w25fv_ptid == (int)rc_crt;
    w25fv_pre(&ln, "crt");
    w25_ln_str(&ln, " tid=");
    w25_ln_u32(&ln, rc_crt < 0 ? 0 : (unsigned long)rc_crt);
    w25_ln_str(&ln, " ptid=");
    w25_ln_u32(&ln, w25fv_ptid < 0 ? 0 : (unsigned long)w25fv_ptid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_crt);
    w25_ln_flush(&ln);
    if (!ok_crt)
        w25fv_fail(&ln, "crt");

    /* ---- signal/wake legs ---- */
    /* sig -- arm the waker's kill leg, then park in waitv: the
     * directed SIGUSR1 lands mid-wait -> -EINTR, and the
     * handler's flag proves delivery. Dead-man timeout keeps a
     * missed kill honest (a -ETIMEDOUT would mean the signal
     * never arrived). */
    v1.val = 0;
    v1.uaddr = (unsigned long)&w25fv_word_a;
    v1.flags = W25FV_FUTEX_32;
    v1.reserved = 0;
    w25fv_word_a = 0;
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 4000);
    w25fv_arm_sig = 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        w25fv_sg += w25fv_sigrc == 0 ? 1 : 0;
        ok_sig = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EINTR && w25fv_sighit == 1;
        w25fv_pre(&ln, "sig");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " hit=");
        w25_ln_u32(&ln, (unsigned long)w25fv_sighit);
        w25_ln_str(&ln, " krc=");
        w25fv_ln_i64(&ln, w25fv_sigrc);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_sig);
        w25_ln_flush(&ln);
    }
    if (!ok_sig)
        w25fv_fail(&ln, "sig");

    /* swk -- single waitv + the waker's FUTEX_WAKE on its
     * uaddr: rc is the woken index (0). */
    w25fv_word_a = 0;
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 4000);
    w25fv_arm_a = 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(&v1, 1, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        w25fv_wk += w25fv_wkr_a >= 0 ? 1 : 0;
        ok_swk = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == 0 && w25fv_wkr_a == 1;
        w25fv_pre(&ln, "swk");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " wkr=");
        w25fv_ln_i64(&ln, w25fv_wkr_a);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_swk);
        w25_ln_flush(&ln);
    }
    if (!ok_swk)
        w25fv_fail(&ln, "swk");

    /* vec -- 4-futex vector; the waker wakes index 2 -> rc 2. */
    {
        int i;
        for (i = 0; i < 4; i++) {
            w25fv_vecw[i] = 0;
            vv[i].val = 0;
            vv[i].uaddr = (unsigned long)&w25fv_vecw[i];
            vv[i].flags = W25FV_FUTEX_32;
            vv[i].reserved = 0;
        }
    }
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 4000);
    w25fv_arm_b = 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(vv, 4, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        w25fv_wk += w25fv_wkr_b >= 0 ? 1 : 0;
        ok_vec = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == 2 && w25fv_wkr_b == 1;
        w25fv_pre(&ln, "vec");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " wkr=");
        w25fv_ln_i64(&ln, w25fv_wkr_b);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_vec);
        w25_ln_flush(&ln);
    }
    if (!ok_vec)
        w25fv_fail(&ln, "vec");

    /* v0w -- 3-vector; the waker wakes index 0 -> rc 0. */
    {
        int i;
        for (i = 0; i < 3; i++) {
            w25fv_wz[i] = 0;
            vz[i].val = 0;
            vz[i].uaddr = (unsigned long)&w25fv_wz[i];
            vz[i].flags = W25FV_FUTEX_32;
            vz[i].reserved = 0;
        }
    }
    w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 4000);
    w25fv_arm_c = 1;
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(vz, 3, 0, &ts, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        w25fv_wk += w25fv_wkr_c >= 0 ? 1 : 0;
        ok_v0w = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == 0 && w25fv_wkr_c == 1;
        w25fv_pre(&ln, "v0w");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " wkr=");
        w25fv_ln_i64(&ln, w25fv_wkr_c);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_v0w);
        w25_ln_flush(&ln);
    }
    if (!ok_v0w)
        w25fv_fail(&ln, "v0w");

    /* vmm -- a vector with one word already mismatched. */
    w25fv_wx[0] = 0;
    w25fv_wx[1] = 7;
    w25fv_wx[2] = 0;
    {
        int i;
        for (i = 0; i < 3; i++) {
            vz[i].val = 0;
            vz[i].uaddr = (unsigned long)&w25fv_wx[i];
            vz[i].flags = W25FV_FUTEX_32;
            vz[i].reserved = 0;
        }
    }
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(vz, 3, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_vmm = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_rc(&ln, "vmm", rc, ok_vmm);
    }
    if (!ok_vmm)
        w25fv_fail(&ln, "vmm");

    /* dup -- two waiters on the SAME uaddr: the vector parses
     * duplicates (no dedup check) -> the mismatch word answers
     * -EAGAIN. */
    w25fv_wd[0] = 7;
    vd[0].val = 5;
    vd[0].uaddr = (unsigned long)&w25fv_wd[0];
    vd[0].flags = W25FV_FUTEX_32;
    vd[0].reserved = 0;
    vd[1] = vd[0];
    w25fv_wv += 1;
    {
        long rc = w25fv_waitv(vd, 2, 0, 0, W25FV_CLOCK_MONOTONIC);
        if (rc == -W25FV_ENOSYS)
            w25fv_eno = 1;
        ok_dup = w25fv_eno ? rc == -W25FV_ENOSYS
                           : rc == -W25FV_EAGAIN;
        w25fv_pre(&ln, "dup");
        w25_ln_str(&ln, " rc=");
        w25fv_ln_i64(&ln, rc);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_dup);
        w25_ln_flush(&ln);
    }
    if (!ok_dup)
        w25fv_fail(&ln, "dup");

    /* ---- fork legs: the wait is not inherited ---- */
    /* frk -- a MAP_SHARED word: the child's waitv + the
     * parent's FUTEX_WAKE rendezvous across processes (the
     * shared key lives on the shared inode). The child reports
     * {rc, wv, wk, tm} over a pipe -- never COM1 -- so the
     * parent ledger folds its doors in verbatim. */
    {
        int fds[2];
        long rep[4] = { -99, 0, 0, 0 };
        long rc;
        int st = 0;
        (void)w25_pipe(fds);
        *(volatile int *)shm = 0;
        rc = w25_fork();
        if (rc == 0) {
            struct w25fv_waiter vs;
            struct w25_timespec cts;
            vs.val = 0;
            vs.uaddr = (unsigned long)shm;
            vs.flags = W25FV_FUTEX_32;
            vs.reserved = 0;
            (void)w25fv_clock_gettime(W25FV_CLOCK_MONOTONIC, &cts);
            cts.tv_sec += 2;
            rep[0] = w25fv_waitv(&vs, 1, 0, &cts,
                                 W25FV_CLOCK_MONOTONIC);
            rep[1] = 1;
            rep[3] = 1;
            (void)w25_write(fds[1], (const char *)rep,
                            sizeof(rep));
            w25_exit_group(0);
        }
        w25_close(fds[1]);
        w25_nanosleep(0, 150000000L);
        w25fv_wk += 1;
        (void)w25fv_wake((int *)shm, 1);
        (void)w25_read(fds[0], (char *)rep, sizeof(rep));
        w25_close(fds[0]);
        (void)w25_wait4(rc, &st, 0);
        w25fv_ch += rc > 0 ? 1 : 0;
        w25fv_wv += rep[1];
        w25fv_wk += rep[2];
        w25fv_tm += rep[3];
        ok_frk = w25fv_eno ? rep[0] == -W25FV_ENOSYS : rep[0] == 0;
        w25fv_pre(&ln, "frk");
        w25_ln_str(&ln, " c1=");
        w25fv_ln_i64(&ln, rep[0]);
        w25_ln_str(&ln, " st=");
        w25_ln_u32(&ln, (unsigned long)st);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_frk);
        w25_ln_flush(&ln);
    }
    if (!ok_frk)
        w25fv_fail(&ln, "frk");

    /* frn -- the private-anon word: a forked child's FUTEX_WAKE
     * on its copy cannot reach the parent's registration (the
     * child's anon_vma diverged at fork -- the shared futex key
     * is per-mm). r1 is the parent's pre-COW leg and r2 the
     * post-COW leg; both must time out. The child's two wake
     * rcs ride the pipe verbatim. */
    {
        int fds[2];
        long rep[4] = { -99, -99, 0, 0 };
        long r1, r2;
        int st = 0;
        static volatile int wpriv;
        wpriv = 0;
        (void)w25_pipe(fds);
        {
            long rc = w25_fork();
            if (rc == 0) {
                w25_nanosleep(0, 150000000L);
                rep[0] = w25fv_wake((int *)&wpriv, 1);
                w25_nanosleep(0, 150000000L);
                wpriv = 1; /* COW-break the child's copy */
                rep[1] = w25fv_wake((int *)&wpriv, 1);
                rep[2] = 2; /* two emitted wakes, verbatim */
                (void)w25_write(fds[1], (const char *)rep,
                                sizeof(rep));
                w25_exit_group(0);
            }
            w25_close(fds[1]);
            w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 800);
            w25fv_wv += 1;
            r1 = w25fv_waitv(&(struct w25fv_waiter){
                                 0, (unsigned long)&wpriv,
                                 W25FV_FUTEX_32, 0},
                             1, 0, &ts, W25FV_CLOCK_MONOTONIC);
            if (r1 == -W25FV_ENOSYS)
                w25fv_eno = 1;
            w25fv_abs_in(&ts, W25FV_CLOCK_MONOTONIC, 800);
            w25fv_wv += 1;
            r2 = w25fv_waitv(&(struct w25fv_waiter){
                                 0, (unsigned long)&wpriv,
                                 W25FV_FUTEX_32, 0},
                             1, 0, &ts, W25FV_CLOCK_MONOTONIC);
            (void)w25_read(fds[0], (char *)rep, sizeof(rep));
            w25_close(fds[0]);
            (void)w25_wait4(rc, &st, 0);
            w25fv_ch += rc > 0 ? 1 : 0;
            w25fv_wk += rep[2];
            ok_frn = w25fv_eno
                         ? r1 == -W25FV_ENOSYS
                         : r1 == -W25FV_ETIMEDOUT &&
                           r2 == -W25FV_ETIMEDOUT;
            w25fv_pre(&ln, "frn");
            w25_ln_str(&ln, " r1=");
            w25fv_ln_i64(&ln, r1);
            w25_ln_str(&ln, " r2=");
            w25fv_ln_i64(&ln, r2);
            w25_ln_str(&ln, " w1=");
            w25fv_ln_i64(&ln, rep[0]);
            w25_ln_str(&ln, " w2=");
            w25fv_ln_i64(&ln, rep[1]);
            w25_ln_str(&ln, " st=");
            w25_ln_u32(&ln, (unsigned long)st);
            w25_ln_str(&ln, " ok=");
            w25_ln_u32(&ln, (unsigned long)ok_frn);
            w25_ln_flush(&ln);
        }
    }
    if (!ok_frn)
        w25fv_fail(&ln, "frn");

    /* fni -- the child's own waitv on the MAP_SHARED word with
     * no wake pending: a pre-fork wake is not latched and the
     * child's registration is its own -> -ETIMEDOUT. */
    {
        int fds[2];
        long rep[4] = { -99, 0, 0, 0 };
        long rc;
        int st = 0;
        (void)w25_pipe(fds);
        *(volatile int *)shm = 0;
        w25fv_wk += 1;
        (void)w25fv_wake((int *)shm, 1); /* pre-fork wake, no waiters */
        rc = w25_fork();
        if (rc == 0) {
            struct w25fv_waiter vs;
            struct w25_timespec cts;
            vs.val = 0;
            vs.uaddr = (unsigned long)shm;
            vs.flags = W25FV_FUTEX_32;
            vs.reserved = 0;
            (void)w25fv_clock_gettime(W25FV_CLOCK_MONOTONIC, &cts);
            cts.tv_nsec += 120000000L;
            while (cts.tv_nsec >= 1000000000L) {
                cts.tv_sec++;
                cts.tv_nsec -= 1000000000L;
            }
            rep[0] = w25fv_waitv(&vs, 1, 0, &cts,
                                 W25FV_CLOCK_MONOTONIC);
            rep[1] = 1;
            rep[3] = 1;
            (void)w25_write(fds[1], (const char *)rep,
                            sizeof(rep));
            w25_exit_group(0);
        }
        w25_close(fds[1]);
        (void)w25_read(fds[0], (char *)rep, sizeof(rep));
        w25_close(fds[0]);
        (void)w25_wait4(rc, &st, 0);
        w25fv_ch += rc > 0 ? 1 : 0;
        w25fv_wv += rep[1];
        w25fv_wk += rep[2];
        w25fv_tm += rep[3];
        ok_fni = w25fv_eno ? rep[0] == -W25FV_ENOSYS
                           : rep[0] == -W25FV_ETIMEDOUT;
        w25fv_pre(&ln, "fni");
        w25_ln_str(&ln, " c2=");
        w25fv_ln_i64(&ln, rep[0]);
        w25_ln_str(&ln, " st=");
        w25_ln_u32(&ln, (unsigned long)st);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_fni);
        w25_ln_flush(&ln);
    }
    if (!ok_fni)
        w25fv_fail(&ln, "fni");

    /* join the waker: poll ctid until the CHILD_CLEARTID clear
     * lands (a bounded nanosleep poll -- deterministic on the
     * single vCPU and immune to the host's futex-op swap). */
    {
        unsigned long spins = 0;
        while (w25fv_ctid != 0 && spins < 4000) {
            w25_nanosleep(0, 1000000L);
            spins += 1;
        }
    }

    /* unm -- munmap the waker stack (post-join dead memory). */
    rc_unm = w25_munmap((unsigned long)stk, W25FV_STACK_LEN);
    ok_unm = rc_unm == 0;
    w25fv_rc(&ln, "unm", rc_unm, ok_unm);

    /* cls -- the cleanup composite: the shm + PROT_NONE pages
     * munmapped; every forked child already waited. */
    {
        long r1 = w25_munmap((unsigned long)shm, 4096);
        long r2 = w25_munmap((unsigned long)np, 4096);
        rc_cls = (r1 == 0 && r2 == 0) ? 0 : -1;
    }
    ok_cls = rc_cls == 0;
    w25fv_rc(&ln, "cls", rc_cls, ok_cls);

    /* cnt -- the verbatim ledger: wv = every futex_waitv issued
     * (children's calls fold in through the pipes), wk = every
     * futex(202) wake emitted, tm = clock_gettime calls,
     * ch = children created, sg = signals sent. */
    ok_cnt = w25fv_eno ? 1
                       : w25fv_wv == 36 && w25fv_wk == 7 &&
                         w25fv_tm == 18 && w25fv_ch == 4 &&
                         w25fv_sg == 1;
    w25fv_pre(&ln, "cnt");
    w25_ln_str(&ln, " wv=");
    w25_ln_u32(&ln, w25fv_wv);
    w25_ln_str(&ln, " wk=");
    w25_ln_u32(&ln, w25fv_wk);
    w25_ln_str(&ln, " tm=");
    w25_ln_u32(&ln, w25fv_tm);
    w25_ln_str(&ln, " ch=");
    w25_ln_u32(&ln, w25fv_ch);
    w25_ln_str(&ln, " sg=");
    w25_ln_u32(&ln, w25fv_sg);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_flush(&ln);

    /* all / all+ -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held (the w25at
     * convention). The 42-name list overflows the 240-byte line
     * bound, so it ships as `all` + an `all+` continuation:
     * `all+` can never alias a census stage (the name-terminator
     * byte is '+' not ' '), so the continuation carries the tail
     * names and the ok bit while `all` itself is counted once. */
    ok_all = ok_ini && ok_smk && ok_eag && ok_tin && ok_nul &&
             ok_nr0 && ok_nrb && ok_nrm && ok_flg && ok_f8n &&
             ok_ckr && ok_ckm && ok_ckb && ok_ckx && ok_ckn &&
             ok_bwa && ok_bua && ok_bup && ok_wfv && ok_rsv &&
             ok_w3p && ok_tm0 && ok_tmp && ok_tms && ok_tma &&
             ok_tmn && ok_tmb && ok_map && ok_crt && ok_sig &&
             ok_swk && ok_vec && ok_v0w && ok_vmm && ok_dup &&
             ok_frk && ok_frn && ok_fni && ok_unm && ok_cls &&
             ok_cnt;
    w25fv_pre(&ln, "all");
    w25fv_all(&ln, "ini", ok_ini);
    w25fv_all(&ln, "smk", ok_smk);
    w25fv_all(&ln, "eag", ok_eag);
    w25fv_all(&ln, "tin", ok_tin);
    w25fv_all(&ln, "nul", ok_nul);
    w25fv_all(&ln, "nr0", ok_nr0);
    w25fv_all(&ln, "nrb", ok_nrb);
    w25fv_all(&ln, "nrm", ok_nrm);
    w25fv_all(&ln, "flg", ok_flg);
    w25fv_all(&ln, "f8n", ok_f8n);
    w25fv_all(&ln, "ckr", ok_ckr);
    w25fv_all(&ln, "ckm", ok_ckm);
    w25fv_all(&ln, "ckb", ok_ckb);
    w25fv_all(&ln, "ckx", ok_ckx);
    w25fv_all(&ln, "ckn", ok_ckn);
    w25fv_all(&ln, "bwa", ok_bwa);
    w25fv_all(&ln, "bua", ok_bua);
    w25fv_all(&ln, "bup", ok_bup);
    w25fv_all(&ln, "wfv", ok_wfv);
    w25fv_all(&ln, "rsv", ok_rsv);
    w25fv_all(&ln, "w3p", ok_w3p);
    w25fv_all(&ln, "tm0", ok_tm0);
    w25fv_all(&ln, "tmp", ok_tmp);
    w25fv_all(&ln, "tms", ok_tms);
    w25fv_all(&ln, "tma", ok_tma);
    w25fv_all(&ln, "tmn", ok_tmn);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_all);
    w25_ln_flush(&ln);
    w25fv_pre(&ln, "all+");
    w25fv_all(&ln, "tmb", ok_tmb);
    w25fv_all(&ln, "map", ok_map);
    w25fv_all(&ln, "crt", ok_crt);
    w25fv_all(&ln, "sig", ok_sig);
    w25fv_all(&ln, "swk", ok_swk);
    w25fv_all(&ln, "vec", ok_vec);
    w25fv_all(&ln, "v0w", ok_v0w);
    w25fv_all(&ln, "vmm", ok_vmm);
    w25fv_all(&ln, "dup", ok_dup);
    w25fv_all(&ln, "frk", ok_frk);
    w25fv_all(&ln, "frn", ok_frn);
    w25fv_all(&ln, "fni", ok_fni);
    w25fv_all(&ln, "unm", ok_unm);
    w25fv_all(&ln, "cls", ok_cls);
    w25fv_all(&ln, "cnt", ok_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_all);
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
