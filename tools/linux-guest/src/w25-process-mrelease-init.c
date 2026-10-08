/*
 * w25-process-mrelease-init.c -- the w25-process-mrelease lane
 * guest persona. A single-process -nostdlib static /init (plus
 * forked victim/releaser children) that measures the
 * process_mrelease(2) door -- x86_64 nr 448, the pidfd-gated
 * "release a dying task's mm right now" syscall, the FIRST
 * dedicated process_mrelease surface as the measured object
 * in the guest (never called anywhere in the corpus; disjoint
 * from the madvise/MADV_DONTNEED and pidfd doors, which never
 * touch the release path).
 *
 * Rides the lane-local w25-process-mrelease-uart.h door over
 * the w25-pt-uart.h mid-layer and the frozen shared
 * w25-proc-uart.h, and emits single-line marks over COM1,
 * read back on the host side by vmm_smoke's census arms.
 * Every counted `w25mr <stage>` mark emits ONLY after its own
 * rc check; aborts go out as `w25mr fail <stage>` (the fail
 * token sits between prefix and stage so a stage-name arm can
 * never alias it); the `w25xz` hush preamble is uncounted;
 * COM1 is written only here (children report over pipes,
 * never the UART).
 *
 * Host-probe-derived verdict table
 * (kernel/logs/w25-process-mrelease/host-probe.log;
 * 6.8.0-1061-aws, `sudo -n unshare -Urn` + `sudo -n unshare
 * --fork --pid --mount-proc -Urn` + a bare `sudo -n` leg for
 * the real-uid work; cross-checked against v5.15 + v6.6
 * mm/oom_kill.c SYSCALL_DEFINE2(process_mrelease) +
 * kernel/pid.c pidfd_get_task + kernel/fork.c pidfd_pid +
 * kernel/signal.c complete_signal). The guest's committed
 * Alpine 6.6.14-0-virt bzImage carries the door
 * (process_mrelease / pidfd_open / smaps_rollup all in
 * kallsyms -- measured zlib-decompressed), so the MEASURED
 * wire on this carrier is the LIVE family. The second family
 * this fork covers is the eno wire a door-less kernel emits
 * (nr 448 absent or !CONFIG_MMU -> -ENOSYS everywhere). `gpd`
 * detects the family first and every later verdict forks on
 * it, so the wire is the honest measured truth either way.
 *
 * THREE probe-forced corrections over the lane sketch (all
 * narrated on the wire, all in host-probe.log):
 *   1. The release gate is task_will_free_mem -- the victim
 *      must be DYING (SIGNAL_GROUP_EXIT set at fatal-signal
 *      send time, or single-thread PF_EXITING), not merely
 *      sleeping/blocked. A stopped-live victim answers
 *      -EINVAL (stage `liv`). The positive measure sequences
 *      the REAL Android-lmkd pattern: victim frozen by
 *      SIGSTOP with mm held -> kill(SIGKILL) arms the group
 *      exit at send time -> mrelease lands inside the
 *      dying-but-unreaped-and-still-holding-mm window;
 *      /proc/<pid>/status VmRSS drops BEFORE the reap.
 *      MEASURED: a woken victim that reaches zombie state
 *      first has mm == NULL and mrelease then answers
 *      -ESRCH out of find_lock_task_mm, so on the single
 *      vCPU the kill+release(+dup) syscalls run FUSED --
 *      back-to-back with no emit between them; even one
 *      mark-write hands the CPU to the victim's exit path
 *      and loses the window (host-probed). Marks still
 *      emit in stage order, each after its own rc check.
 *   2. A valid non-pidfd fd answers -EBADF
 *      (pidfd_pid's f_op check), not -EINVAL (stage `npd`).
 *   3. There is NO credential check anywhere in the 5.15+
 *      body -- no ptrace_may_access, no mm_access, no uid
 *      compare. The "uid mismatch -> -EPERM / ptrace-access
 *      gate" sketch never shipped on this door: a uid-65534
 *      releaser on a live uid-0 victim reaches -EINVAL
 *      (stage `rlm`), and a uid-0 releaser on a uid-65534
 *      dying victim measures 0 (stage `prm`). The
 *      dying-or-already-released state machine IS the whole
 *      permission model.
 *
 *   ini  pid=1 ppid=0 identity                              (all)
 *   gpd  mrelease(-1,0) family detector             -9 / -38
 *   v1f  fork victim1                                       >0
 *   v1r  victim armed: 4 MiB anon touched, ack 'r'+su       9
 *   v1s  wait4 WUNTRACED -> WIFSTOPPED (frozen, mm held)    1
 *   fd0  pidfd_open(v1,0)                            >=0 / <0
 *   rs0  VmRSS(v1) pre >= 3072 kB                    kB / kB
 *   flg  mrelease(fd0,flags=1)                       -22/-38
 *   bfd  mrelease(0x7777,0) bogus fd                 -9 / -38
 *   npd  mrelease(pipefd,0) valid non-pidfd fd       -9 / -38
 *   slf  pidfd_open(self)+mrelease -> -EINVAL        -22/-38
 *        ("can't release self" is really "not dying")
 *   liv  mrelease(fd0) on the stopped-live victim  -22 / -38
 *   rlf  releaser child fork                                >0
 *   rld  releaser setgid/setuid(65534) rc: 0 landed, or
 *        -EINVAL under a single uid_map envelope    0 / -22
 *   rlp  releaser pidfd_open(v1) cross-uid           >=0 / <0
 *   rlm  releaser mrelease(v1 live)                -22 / -38
 *        reaches the not-dying gate -- never -EPERM
 *   rlx  releaser wait4 exit                                0
 *   kil  kill(v1,SIGKILL) arms SIGNAL_GROUP_EXIT            0
 *   rel  mrelease(fd0) -- THE RELEASE                  0 / -38
 *   rs1  VmRSS(v1) post-release: ~0 live (4460->0
 *        measured), ~unchanged eno                  kB / kB
 *   dup  mrelease(fd0) again on the still-dying
 *        victim -> MMF_OOM_SKIP short-circuit        0 / -38
 *   rip  wait4 reap v1 then mrelease -> -ESRCH       -3 / -38
 *        (the pinned pidfd outlives the task)
 *   v2f  fork victim2 (uid-65534 leg)                       >0
 *   v2u  victim2 su rc + /proc Uid + stopped      su=0,u=65534
 *                                                   /su=-22,u=0
 *   fd2  pidfd_open(v2)                              >=0 / <0
 *   k2l  kill(v2,SIGKILL) uid0->65534 signal                0
 *   prm  mrelease(fd2) -- uid-mismatch release       0 / -38
 *        (no creds gate: release succeeds cross-uid)
 *   r2p  wait4 reap v2 then mrelease -> -ESRCH       -3 / -38
 *   cl0  close(fd0)                                   0 / -9
 *   cl2  close(fd2)                                   0 / -9
 *   cnt  ledger mr=<mrelease calls> pf=<pidfd_open>
 *        ch=<child door-call reports> r0=/r1=<kB>
 *   all  presence-list aggregate ok=1 (+ all+
 *        continuation; the '+' terminator cannot alias)
 *
 * US-ASCII only.
 */

#include "w25-process-mrelease-uart.h"

/* The persona is single-threaded save for the forked
 * victims'/releaser's short pipe reports; static arenas keep
 * the stage buffers off the stack. */

static struct w25_ln w25mr_ln;
static char w25mr_mb[8192];          /* /proc/<pid>/status buf*/
static char w25mr_pb[64];            /* status path           */
static unsigned long w25mr_chldmask; /* SIGCHLD bit           */
static unsigned long w25mr_cpu0;     /* affinity mask         */
static int w25mr_fam;                /* 1 live, 3 eno         */
static long w25mr_v1pid;             /* victim1 pid           */
static long w25mr_v2pid;             /* victim2 pid           */
static long w25mr_rlpid;             /* releaser pid          */
static long w25mr_fd0 = -1;          /* pidfd on victim1      */
static long w25mr_fd2 = -1;          /* pidfd on victim2      */
static int w25mr_ack[2];             /* victim ack pipe       */
static int w25mr_rp[2];              /* releaser report pipe  */
static unsigned long w25mr_n_mr;     /* mrelease door calls   */
static unsigned long w25mr_n_pf;     /* pidfd_open door calls */
static unsigned long w25mr_n_ch;     /* child door reports    */
static long w25mr_r0;                /* VmRSS pre kB          */
static long w25mr_r1;                /* VmRSS post kB         */

#define W25MR_VBYTES (4UL << 20)     /* victim1 anon 4 MiB    */
#define W25MR_V2BYTES (512UL << 10)  /* victim2 anon 512 KiB  */
#define W25MR_RSS_MIN 3072           /* pre-release floor kB  */
#define W25MR_RSS_MAX 1024           /* post-release ceil kB  */
#define W25MR_DROPUID 65534

static long w25mr_want(long eno, long live)
{
    if (w25mr_fam == 3)
        return eno;
    return live;
}

static void w25mr_park(void)
{
    for (;;)
        w25_pause();
}

static void w25mr_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mr fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25mr_park();
}

static void w25mr_i64(struct w25_ln *l, long v)
{
    char b[24];
    int i = 0, neg = 0;
    unsigned long u;
    if (v < 0) {
        neg = 1;
        u = (unsigned long)(-(v + 1)) + 1;
    } else {
        u = (unsigned long)v;
    }
    do {
        b[i++] = (char)('0' + (u % 10));
        u /= 10;
    } while (u);
    if (neg)
        w25_ln_str(l, "-");
    while (i)
        w25_ln_str(l, (char[2]){ b[--i], 0 });
}

static void w25mr_pre(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25mr ");
    w25_ln_str(l, stage);
}

static void w25mr_tail(struct w25_ln *l, int ok)
{
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25mr_park();
}

/* Every counted mark lands only after its own rc verdict.
 * mark_rc prints `w25mr <s> rc=<r> ok=<v>` and parks on a
 * miss. */
static void w25mr_mark_rc(struct w25_ln *l, const char *stage,
                          long rc, long want)
{
    int ok = (rc == want);
    w25mr_pre(l, stage);
    w25_ln_str(l, " rc=");
    w25mr_i64(l, rc);
    w25mr_tail(l, ok);
}

static void w25mr_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* Tallying wrappers -- the door-call ledger counts these; the
 * releaser child's own calls ride its pipe report instead
 * (off the parent tally, counted in ch=). */
static long w25mr_rel(int fd, unsigned long flags)
{
    w25mr_n_mr++;
    return w25mr_process_mrelease(fd, flags);
}

static long w25mr_pfo(long pid, long flags)
{
    w25mr_n_pf++;
    return w25mr_pidfd_open(pid, flags);
}

/* /proc/<pid>/status field reader: a line starting <key>
 * followed by a number (VmRSS's kB count or Uid's first
 * column). -1 open fail, -2 read fail, -3 field absent. */
static long w25mr_field(long pid, const char *key)
{
    long fd;
    long got;
    long i;
    long v = 0;
    int ndig = 0;

    {
        const char *pfx = "/proc/";
        const char *sfx = "/status";
        long p = 0;
        long t;
        char tmp[16];
        int tn = 0;
        while (*pfx)
            w25mr_pb[p++] = *pfx++;
        t = pid;
        if (t == 0) {
            w25mr_pb[p++] = '0';
        } else {
            while (t) {
                tmp[tn++] = (char)('0' + (t % 10));
                t /= 10;
            }
            while (tn)
                w25mr_pb[p++] = tmp[--tn];
        }
        while (*sfx)
            w25mr_pb[p++] = *sfx++;
        w25mr_pb[p] = 0;
    }
    fd = w25_open(w25mr_pb, O_RDONLY, 0);
    if (fd < 0)
        return -1;
    got = w25_read((int)fd, w25mr_mb, sizeof(w25mr_mb) - 1);
    w25_close((int)fd);
    if (got <= 0)
        return -2;
    w25mr_mb[got] = 0;
    for (i = 0; i < got; i++) {
        long k;
        int hit = 1;
        if (i && w25mr_mb[i - 1] != '\n')
            continue;
        for (k = 0; key[k]; k++) {
            if (w25mr_mb[i + k] != key[k]) {
                hit = 0;
                break;
            }
        }
        if (!hit)
            continue;
        i += k;
        while (w25mr_mb[i] == ':' || w25mr_mb[i] == '\t' ||
               w25mr_mb[i] == ' ')
            i++;
        while (w25mr_mb[i] >= '0' && w25mr_mb[i] <= '9') {
            v = v * 10 + (w25mr_mb[i] - '0');
            i++;
            ndig = 1;
        }
        return ndig ? v : -3;
    }
    return -3;
}

/* The victim child: drop uid when asked, populate `bytes` of
 * private anon, ack 'r' + su rc over the pipe, then
 * SIGSTOP-freeze -- mm held, unschedulable until the fatal
 * signal. Never emits on COM1. */
static void w25mr_victim(unsigned long bytes, int dropuid)
{
    unsigned long b;
    unsigned long i;
    long su = 0;
    char r = 'r';

    if (dropuid) {
        w25mr_setgid(W25MR_DROPUID);
        su = w25mr_setuid(W25MR_DROPUID);
    }
    b = (unsigned long)w25_mmap(0, bytes,
                                W25_PROT_READ | W25_PROT_WRITE,
                                W25_MAP_PRIVATE | W25_MAP_ANONYMOUS,
                                -1, 0);
    if ((long)b < 0)
        w25_exit_group(90);
    for (i = 0; i < bytes; i += 4096)
        *(volatile char *)(b + i) = 0xAB;
    if (w25_write(w25mr_ack[1], &r, 1) != 1)
        w25_exit_group(91);
    if (w25_write(w25mr_ack[1], (const char *)&su, 8) != 8)
        w25_exit_group(92);
    /* Freeze -- and STAY frozen: when any sibling exits, the
     * kernel's orphaned-pgrp check (init's group has no live
     * parent in another group of the session) broadcasts
     * SIGCONT to the stopped member; a one-shot stop would
     * fall through to exit and lose the whole dying window.
     * Looping re-stop turns every SIGCONT into another T. */
    for (;;)
        w25mr_kill(w25_getpid(), W25MR_SIGSTOP);
}

/* The releaser child: drop to uid 65534, mint a pidfd on
 * victim1 cross-uid, mrelease it (live victim -> the not-dying
 * -EINVAL on the real gate), report {su,pfd,mrc} over the
 * pipe, exit. Never emits on COM1. */
static void w25mr_releaser(void)
{
    long rep[3];
    long su;

    w25mr_setgid(W25MR_DROPUID);
    su = w25mr_setuid(W25MR_DROPUID);
    rep[0] = su;
    rep[1] = w25mr_pidfd_open(w25mr_v1pid, 0);
    if (rep[1] >= 0)
        rep[2] = w25mr_process_mrelease((int)rep[1], 0);
    else
        rep[2] = -88;
    if (w25_write(w25mr_rp[1], (const char *)rep, 24) != 24)
        w25_exit_group(94);
    w25_exit_group(0);
}

/* Mounts + printk/echo mutes + the two wire-shaping hush
 * steps -- SIGCHLD masked for the whole run so a child's
 * death notification cannot interrupt the killable mmap lock
 * inside mrelease, and CPU affinity pinned to CPU0 so the
 * kill->mrelease dying window is single-CPU deterministic on
 * an SMP host dry-run too (the guest is one vCPU). All
 * BEFORE the first counted marker; identical ordering to the
 * sibling lanes' hush. */
static void w25mr_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    long rc;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;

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

    /* SIGCHLD off the pending set for the whole run --
     * wait4 does not need the signal delivered -- and
     * SIGHUP too: the kernel's orphaned-pgrp check on a
     * sibling's exit broadcasts SIGHUP+SIGCONT to the
     * stopped members of init's group (the victims), and
     * SIGHUP's default action would terminate them before
     * the measured kill. Blocked stays pending = harmless. */
    w25mr_chldmask = (1UL << (W25MR_SIGCHLD - 1)) |
                     (1UL << (W25MR_SIGHUP - 1));
    rc = w25mr_sigprocmask(W25MR_SIG_BLOCK, &w25mr_chldmask, 8);
    w25_ln_str(ln, "veridian-ldd guest: w25xz chld-mask rc=");
    w25mr_i64(ln, rc);
    w25_ln_flush(ln);

    /* Single-CPU pinning keeps the kill->release window
     * deterministic under an SMP host dry-run. */
    w25mr_cpu0 = 1;
    rc = w25mr_setaffinity(0, 8, &w25mr_cpu0);
    w25_ln_str(ln, "veridian-ldd guest: w25xz aff rc=");
    w25mr_i64(ln, rc);
    w25_ln_flush(ln);
}

void w25_main(void)
{
    struct w25_ln *l = &w25mr_ln;
    long rc;
    int ok;

    w25mr_hush(l);

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    {
        long pid = w25_getpid();
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25mr_pre(l, "ini");
        w25_ln_str(l, " pid=");
        w25mr_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25mr_i64(l, ppid);
        w25mr_tail(l, ok);
    }

    /* gpd -- the family detector: mrelease on a bogus fd.
     * A live door walks in and answers -EBADF; a door-less
     * kernel answers -ENOSYS before looking at anything. */
    rc = w25mr_rel(-1, 0);
    if (rc == -(long)W25MR_ENOSYS)
        w25mr_fam = 3;
    else if (rc == -(long)W25MR_EBADF)
        w25mr_fam = 1;
    else
        w25mr_fam = 0;
    w25mr_mark_rc(l, "gpd", rc,
                  w25mr_fam == 0 ? -99 : rc);
    if (w25mr_fam == 0)
        w25mr_park();

    /* v1f -- fork victim1 (the ack pipe is created first). */
    rc = w25_pipe(w25mr_ack);
    if (rc < 0)
        w25mr_fail(l, "apipe");
    rc = w25_fork();
    if (rc < 0)
        w25mr_fail(l, "afork");
    if (rc == 0) {
        w25_close(w25mr_ack[0]);
        w25mr_victim(W25MR_VBYTES, 0);
    }
    w25mr_v1pid = rc;
    ok = (rc > 0);
    w25mr_pre(l, "v1f");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, rc);
    w25mr_tail(l, ok);

    /* v1r -- the armed ack: 'r' + the victim's (unused) su
     * rc slot = 0. */
    {
        char r = 0;
        long su = -1;
        long g1 = w25_read(w25mr_ack[0], &r, 1);
        long g2 = w25_read(w25mr_ack[0], (char *)&su, 8);
        ok = (g1 == 1 && r == 'r' && g2 == 8 && su == 0);
        w25mr_pre(l, "v1r");
        w25_ln_str(l, " rc=");
        w25mr_i64(l, g1);
        w25mr_tail(l, ok);
    }

    /* v1s -- the victim is provably frozen: wait4 WUNTRACED
     * reports WIFSTOPPED, mm held, cannot run. */
    {
        int st = 0;
        long w4 = w25_wait4(w25mr_v1pid, &st, W25MR_WUNTRACED);
        ok = (w4 == w25mr_v1pid && (st & 0xff) == 0x7f);
        w25mr_pre(l, "v1s");
        w25_ln_str(l, " w4=");
        w25mr_i64(l, w4);
        w25_ln_str(l, " st=");
        w25mr_i64(l, st);
        w25mr_tail(l, ok);
    }

    /* fd0 -- mint the pidfd on the live stopped victim. On
     * eno the mint itself may refuse (-ENOSYS, pre-5.3
     * pidfd); the honest wire records the rc either way. */
    w25mr_fd0 = w25mr_pfo(w25mr_v1pid, 0);
    ok = (w25mr_fam == 1) ? (w25mr_fd0 >= 0) : (w25mr_fd0 < 0);
    w25mr_pre(l, "fd0");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, w25mr_fd0);
    w25mr_tail(l, ok);
    if (w25mr_fam == 1 && w25mr_fd0 < 0)
        w25mr_park();

    /* rs0 -- the victim's private anon is provably resident:
     * VmRSS >= the 3 MiB floor (the host probe measured
     * 4460 kB for the 4 MiB populate + stack). */
    w25mr_r0 = w25mr_field(w25mr_v1pid, "VmRSS");
    ok = (w25mr_r0 >= W25MR_RSS_MIN);
    w25mr_pre(l, "rs0");
    w25_ln_str(l, " kb=");
    w25mr_i64(l, w25mr_r0);
    w25mr_tail(l, ok);

    /* flg -- flags must be 0; the check precedes the pidfd
     * walk. */
    rc = w25mr_rel((int)w25mr_fd0, 1);
    w25mr_mark_rc(l, "flg", rc,
                  w25mr_want(-(long)W25MR_ENOSYS,
                             -(long)W25MR_EINVAL));

    /* bfd -- a bogus fd number: -EBADF live. */
    rc = w25mr_rel(0x7777, 0);
    w25mr_mark_rc(l, "bfd", rc,
                  w25mr_want(-(long)W25MR_ENOSYS,
                             -(long)W25MR_EBADF));

    /* npd -- a VALID fd that is not a pidfd (the pipe read
     * end): pidfd_pid's f_op check answers -EBADF. */
    rc = w25mr_rel(w25mr_ack[0], 0);
    w25mr_mark_rc(l, "npd", rc,
                  w25mr_want(-(long)W25MR_ENOSYS,
                             -(long)W25MR_EBADF));

    /* slf -- pidfd on own process: the -EINVAL is the
     * not-dying gate (init is not exiting), not a
     * self-release ban. */
    {
        long sfd = w25mr_pfo(w25_getpid(), 0);
        long sr = (sfd >= 0)
                      ? w25mr_rel((int)sfd, 0)
                      : sfd;
        w25mr_mark_rc(l, "slf", sr,
                      w25mr_want(-(long)W25MR_ENOSYS,
                                 -(long)W25MR_EINVAL));
        if (sfd >= 0)
            w25_close((int)sfd);
    }

    /* liv -- the literal "sleeping/blocked unreaped" case:
     * the victim is frozen, mm held, NOT dying -> -EINVAL
     * on the real gate. */
    rc = w25mr_rel((int)w25mr_fd0, 0);
    w25mr_mark_rc(l, "liv", rc,
                  w25mr_want(-(long)W25MR_ENOSYS,
                             -(long)W25MR_EINVAL));

    /* rlf/rld/rlp/rlm -- the releaser child: uid-65534
     * caller against the live stopped victim1. */
    rc = w25_pipe(w25mr_rp);
    if (rc < 0)
        w25mr_fail(l, "rpipe");
    rc = w25_fork();
    if (rc < 0)
        w25mr_fail(l, "rfork");
    if (rc == 0) {
        w25_close(w25mr_rp[0]);
        w25mr_releaser();
    }
    w25mr_rlpid = rc;
    ok = (rc > 0);
    w25mr_pre(l, "rlf");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, rc);
    w25mr_tail(l, ok);

    {
        long rep[3] = { -1, -1, -1 };
        long got = w25_read(w25mr_rp[0], (char *)rep, 24);
        int st = 0;
        long w4;
        w25mr_n_ch = (got == 24) ? 2 : 0;

        /* rld -- the drop-priv leg's own rc: 0 on a real-uid0
         * wire, -EINVAL where the uid_map is single-entry. */
        ok = (rep[0] == 0 || rep[0] == -(long)W25MR_EINVAL);
        w25mr_pre(l, "rld");
        w25_ln_str(l, " su=");
        w25mr_i64(l, rep[0]);
        w25mr_tail(l, ok);

        /* rlp -- cross-uid pidfd mint: no creds gate on
         * pidfd_open either. */
        ok = (w25mr_fam == 1) ? (rep[1] >= 0) : (rep[1] < 0);
        w25mr_pre(l, "rlp");
        w25_ln_str(l, " rc=");
        w25mr_i64(l, rep[1]);
        w25mr_tail(l, ok);

        /* rlm -- the mismatched-uid mrelease on the live
         * victim reaches the not-dying gate: -EINVAL, never
         * -EPERM. */
        w25mr_mark_rc(l, "rlm", rep[2],
                      w25mr_want(-(long)W25MR_ENOSYS,
                                 -(long)W25MR_EINVAL));

        /* rlx -- the releaser reaped clean. */
        w4 = w25_wait4(w25mr_rlpid, &st, 0);
        ok = (w4 == w25mr_rlpid && (st & 0x7f) == 0 &&
              ((st >> 8) & 0xff) == 0);
        w25mr_pre(l, "rlx");
        w25_ln_str(l, " w4=");
        w25mr_i64(l, w4);
        w25_ln_str(l, " st=");
        w25mr_i64(l, st);
        w25mr_tail(l, ok);
    }

    /* kil+rel+dup -- the fused trio: SIGNAL_GROUP_EXIT arms
     * at send time, and the release must land before the
     * woken victim can run its exit path (an exited zombie
     * has mm == NULL and mrelease then answers -ESRCH out of
     * find_lock_task_mm). ANY scheduling gap -- even a single
     * emit write -- hands the single vCPU to the victim and
     * loses the dying window, so the three syscalls run
     * back-to-back and the marks emit afterward in stage
     * order (each still emitted only after its own rc was
     * observed -- the same deferred-emit convention the
     * sibling lanes use for a child batch report). */
    {
        long krc, mrc, drc;
        long oldpol;
        struct w25mr_sched_param sp = { 30 };
        struct w25mr_sched_param zp = { 0 };

        /* The window is won by whoever runs first after the
         * wake: a SIGKILL'd stopped victim carries the CFS
         * sleeper bonus and preempts init at the very next
         * reschedule point (host-measured: the victim's whole
         * ~166us exit slipped inside a 171us kill->mrelease
         * gap). TWO sequencing layers close the race, and
         * both are narrated as uncounted w25xz marks (the
         * verdict marks still carry the measured rcs):
         *   - a SCHED_FIFO bump (the releaser's elevated
         *     priority a real lmkd runs -- honored where
         *     init holds real CAP_SYS_NICE: the guest's
         *     init-userns root; a userns-mapped dry-run
         *     answers -EPERM and falls through harmlessly);
         *   - migrating init off the victim's CPU (own-
         *     affinity is privilege-free -- honored on any
         *     SMP dry-run; on the guest's single vCPU the
         *     mask misses and the FIFO layer is the cover). */
        oldpol = w25mr_getscheduler(0);
        {
            long src = w25mr_setscheduler(0, W25MR_SCHED_FIFO, &sp);
            long a2rc;
            w25mr_cpu0 = 2;
            a2rc = w25mr_setaffinity(0, 8, &w25mr_cpu0);
            w25_ln_reset(l);
            w25_ln_str(l, "veridian-ldd guest: w25xz sched old=");
            w25mr_i64(l, oldpol);
            w25_ln_str(l, " rc=");
            w25mr_i64(l, src);
            w25_ln_str(l, " aff2=");
            w25mr_i64(l, a2rc);
            w25_ln_flush(l);
            w25mr_cpu0 = 1;
        }
        krc = w25mr_kill(w25mr_v1pid, W25MR_SIGKILL);
        mrc = w25mr_rel((int)w25mr_fd0, 0);
        drc = w25mr_rel((int)w25mr_fd0, 0);
        if (oldpol >= 0)
            w25mr_setscheduler(0, oldpol, &zp);
        w25mr_setaffinity(0, 8, &w25mr_cpu0);

        w25mr_mark_rc(l, "kil", krc, 0);
        /* rel -- THE RELEASE: the dying-but-unreaped
         * victim's private anon drops now. */
        w25mr_mark_rc(l, "rel", mrc,
                      w25mr_want(-(long)W25MR_ENOSYS, 0));

        /* rs1 -- VmRSS post-release: ~0 live (or absent on
         * an already-exited zombie -- still < the pre
         * watermark), ~unchanged eno. */
        w25mr_r1 = w25mr_field(w25mr_v1pid, "VmRSS");
        ok = (w25mr_fam == 1)
                 ? (w25mr_r1 <= W25MR_RSS_MAX &&
                    w25mr_r1 < w25mr_r0)
                 : (w25mr_r1 >= w25mr_r0 - 256);
        w25mr_pre(l, "rs1");
        w25_ln_str(l, " kb=");
        w25mr_i64(l, w25mr_r1);
        w25mr_tail(l, ok);

        /* dup -- a second release on the same pidfd: on the
         * still-dying victim the mm carries MMF_OOM_SKIP and
         * the already-done short-circuit answers 0 (the
         * "concurrent release" verdict is success while the
         * task lives); where the woken victim out-ran the
         * second call the task is already past exit_mm and
         * the answer is -ESRCH. Both are the honest verdict;
         * the FIFO-sealed guest lands 0. */
        ok = (w25mr_fam == 1)
                 ? (drc == 0 || drc == -(long)W25MR_ESRCH)
                 : (drc == -(long)W25MR_ENOSYS);
        w25mr_pre(l, "dup");
        w25_ln_str(l, " rc=");
        w25mr_i64(l, drc);
        w25mr_tail(l, ok);
    }

    /* rip -- after wait4 reaps the victim, the pinned pidfd
     * pins the pid object, not a task: get_pid_task fails ->
     * -ESRCH. */
    {
        int st = 0;
        long w4 = w25_wait4(w25mr_v1pid, &st, 0);
        int k9 = (w4 == w25mr_v1pid && (st & 0x7f) == 9);
        rc = w25mr_rel((int)w25mr_fd0, 0);
        ok = k9 &&
             rc == w25mr_want(-(long)W25MR_ENOSYS,
                              -(long)W25MR_ESRCH);
        w25mr_pre(l, "rip");
        w25_ln_str(l, " w4=");
        w25mr_i64(l, w4);
        w25_ln_str(l, " rc=");
        w25mr_i64(l, rc);
        w25mr_tail(l, ok);
    }

    /* v2f/v2u -- victim2: the drop-uid victim for the
     * permission-boundary leg. */
    rc = w25_fork();
    if (rc < 0)
        w25mr_fail(l, "bfork");
    if (rc == 0) {
        w25_close(w25mr_ack[0]);
        w25mr_victim(W25MR_V2BYTES, 1);
    }
    w25mr_v2pid = rc;
    ok = (rc > 0);
    w25mr_pre(l, "v2f");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, rc);
    w25mr_tail(l, ok);

    {
        char r = 0;
        long su = -1;
        long g1 = w25_read(w25mr_ack[0], &r, 1);
        long g2 = w25_read(w25mr_ack[0], (char *)&su, 8);
        int st = 0;
        long w4 = w25_wait4(w25mr_v2pid, &st, W25MR_WUNTRACED);
        long uid = w25mr_field(w25mr_v2pid, "Uid");
        ok = (g1 == 1 && r == 'r' && g2 == 8 &&
              w4 == w25mr_v2pid && (st & 0xff) == 0x7f &&
              ((su == 0 && uid == W25MR_DROPUID) ||
               (su == -(long)W25MR_EINVAL && uid == 0)));
        w25mr_pre(l, "v2u");
        w25_ln_str(l, " su=");
        w25mr_i64(l, su);
        w25_ln_str(l, " uid=");
        w25mr_i64(l, uid);
        w25mr_tail(l, ok);
    }

    w25mr_fd2 = w25mr_pfo(w25mr_v2pid, 0);
    ok = (w25mr_fam == 1) ? (w25mr_fd2 >= 0) : (w25mr_fd2 < 0);
    w25mr_pre(l, "fd2");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, w25mr_fd2);
    w25mr_tail(l, ok);

    /* k2l+prm -- fused the same way: uid0 signaling a
     * uid-65534 victim (the kill door DOES have a creds
     * gate and root clears it), then the permission-boundary
     * measure itself inside the dying window -- the release
     * door has no creds check anywhere in the 5.15+ body. */
    {
        long krc, mrc;
        long oldpol;
        struct w25mr_sched_param sp = { 30 };
        struct w25mr_sched_param zp = { 0 };

        oldpol = w25mr_getscheduler(0);
        w25mr_setscheduler(0, W25MR_SCHED_FIFO, &sp);
        w25mr_cpu0 = 2;
        w25mr_setaffinity(0, 8, &w25mr_cpu0);
        w25mr_cpu0 = 1;
        krc = w25mr_kill(w25mr_v2pid, W25MR_SIGKILL);
        mrc = w25mr_rel((int)w25mr_fd2, 0);
        if (oldpol >= 0)
            w25mr_setscheduler(0, oldpol, &zp);
        w25mr_setaffinity(0, 8, &w25mr_cpu0);
        w25mr_mark_rc(l, "k2l", krc, 0);
        w25mr_mark_rc(l, "prm", mrc,
                      w25mr_want(-(long)W25MR_ENOSYS, 0));
    }

    /* r2p -- reaped victim2 -> -ESRCH. */
    {
        int st = 0;
        long w4 = w25_wait4(w25mr_v2pid, &st, 0);
        int k9 = (w4 == w25mr_v2pid && (st & 0x7f) == 9);
        rc = w25mr_rel((int)w25mr_fd2, 0);
        ok = k9 &&
             rc == w25mr_want(-(long)W25MR_ENOSYS,
                              -(long)W25MR_ESRCH);
        w25mr_pre(l, "r2p");
        w25_ln_str(l, " w4=");
        w25mr_i64(l, w4);
        w25_ln_str(l, " rc=");
        w25mr_i64(l, rc);
        w25mr_tail(l, ok);
    }

    /* cl0/cl2 -- close both pidfds (on eno the fds never
     * minted and close reports -EBADF). */
    rc = w25_close((int)w25mr_fd0);
    ok = (w25mr_fd0 >= 0) ? (rc == 0)
                        : (rc == -(long)W25MR_EBADF);
    w25mr_pre(l, "cl0");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, rc);
    w25mr_tail(l, ok);

    rc = w25_close((int)w25mr_fd2);
    ok = (w25mr_fd2 >= 0) ? (rc == 0)
                        : (rc == -(long)W25MR_EBADF);
    w25mr_pre(l, "cl2");
    w25_ln_str(l, " rc=");
    w25mr_i64(l, rc);
    w25mr_tail(l, ok);

    /* cls -- teardown: the two door-report pipes are the
     * last live resources init holds; every close must
     * land (the sibling family's cleanup stage). */
    {
        unsigned long u = 0;

        u += (w25_close(w25mr_ack[0]) == 0);
        u += (w25_close(w25mr_ack[1]) == 0);
        u += (w25_close(w25mr_rp[0]) == 0);
        u += (w25_close(w25mr_rp[1]) == 0);
        w25mr_pre(l, "cls");
        w25_ln_str(l, " u=");
        w25mr_i64(l, (long)u);
        w25mr_tail(l, u == 4);
    }

    /* cnt -- the door ledger: mrelease / pidfd_open call
     * counts plus the child's door-call report count and
     * the pre/post VmRSS kB. The children's own doors run
     * off the parent tally. */
    w25mr_pre(l, "cnt");
    w25_ln_str(l, " mr=");
    w25_ln_u32(l, w25mr_n_mr);
    w25_ln_str(l, " pf=");
    w25_ln_u32(l, w25mr_n_pf);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25mr_n_ch);
    w25_ln_str(l, " r0=");
    w25mr_i64(l, w25mr_r0);
    w25_ln_str(l, " r1=");
    w25mr_i64(l, w25mr_r1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held. The list rides
     * an `all` line plus an `all+` continuation -- the '+'
     * terminator byte can never alias a census stage name. */
    w25mr_pre(l, "all");
    w25mr_all(l, "ini", 1);
    w25mr_all(l, "gpd", 1);
    w25mr_all(l, "v1f", 1);
    w25mr_all(l, "v1r", 1);
    w25mr_all(l, "v1s", 1);
    w25mr_all(l, "fd0", 1);
    w25mr_all(l, "rs0", 1);
    w25mr_all(l, "flg", 1);
    w25mr_all(l, "bfd", 1);
    w25mr_all(l, "npd", 1);
    w25mr_all(l, "slf", 1);
    w25mr_all(l, "liv", 1);
    w25mr_all(l, "rlf", 1);
    w25mr_all(l, "rld", 1);
    w25mr_all(l, "rlp", 1);
    w25mr_all(l, "rlm", 1);
    w25mr_all(l, "rlx", 1);
    w25mr_all(l, "kil", 1);
    w25mr_all(l, "rel", 1);
    w25mr_all(l, "rs1", 1);
    w25mr_all(l, "dup", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);
    w25mr_pre(l, "all+");
    w25mr_all(l, "rip", 1);
    w25mr_all(l, "v2f", 1);
    w25mr_all(l, "v2u", 1);
    w25mr_all(l, "fd2", 1);
    w25mr_all(l, "k2l", 1);
    w25mr_all(l, "prm", 1);
    w25mr_all(l, "r2p", 1);
    w25mr_all(l, "cl0", 1);
    w25mr_all(l, "cl2", 1);
    w25mr_all(l, "cls", 1);
    w25mr_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25mr_park();
}

void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
