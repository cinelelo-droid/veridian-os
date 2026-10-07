/* rev-w25-rseq independent host probe -- -nostdlib, raw
 * syscall door, no glibc rseq pre-registration. Runs as pid 1
 * under sudo -n unshare --fork --pid --mount-proc. Re-derives
 * the lane's verdict set on 6.8.0-1061-aws plus the rev
 * lane's falsification probes:
 *   a8/a16/a24  len=64 on 8/16/24-aligned (not 32) slots --
 *       the impl claims len!=32 needs 32-align; upstream
 *       needs __alignof__(*rseq)=8 only. 0 => falsified.
 *   a4  len=64 on a 4-aligned slot -> -EINVAL (8-align floor).
 *   l28 len=28 (=offsetof(end)) at 8-align -> 0;
 *   l27 len=27 < offsetof(end) -> -EINVAL.
 *   tc  getcpu with non-NULL tcache arg -> 0 if arg3 ignored.
 *   epr already-registered same-ptr/len wrong-sig -> -EPERM
 *       (the man page documents EPERM only for unregister).
 *   cvm CLONE_VM child: sees the inherited cpu byte on the
 *       shared page but its own unregister answers -EINVAL
 *       (rseq_fork NULLs the registration under CLONE_VM).
 * Every fresh-register verdict runs in a forked child so a
 * successful register can't poison later doors off the
 * already-registered branch.
 */
typedef unsigned long u64;

static inline long sc1(long n, u64 a) {
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a)
                     : "rcx", "r11", "memory");
    return r;
}
static inline long sc3(long n, u64 a, u64 b, u64 c) {
    long r;
    __asm__ volatile("syscall" : "=a"(r)
                     : "a"(n), "D"(a), "S"(b), "d"(c)
                     : "rcx", "r11", "memory");
    return r;
}
static inline long sc4(long n, u64 a, u64 b, u64 c, u64 d) {
    register u64 r10 __asm__("r10") = d;
    long r;
    __asm__ volatile("syscall" : "=a"(r)
                     : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10)
                     : "rcx", "r11", "memory");
    return r;
}
static inline long sc5(long n, u64 a, u64 b, u64 c, u64 d, u64 e) {
    register u64 r10 __asm__("r10") = d;
    register u64 r8 __asm__("r8") = e;
    long r;
    __asm__ volatile("syscall" : "=a"(r)
                     : "a"(n), "D"(a), "S"(b), "d"(c), "r"(r10),
                       "r"(r8)
                     : "rcx", "r11", "memory");
    return r;
}
#define SYS_rseq 334
#define SYS_getcpu 309
#define SYS_fork 57
#define SYS_clone 56
#define SYS_wait4 61
#define SYS_exit_group 231
#define SYS_pipe 22
#define SYS_read 0
#define SYS_write 1

#define SIG 0x53053053UL
#define UNREG 1
#define EINVAL 22
#define EBUSY 16

struct rs {
    unsigned int cpu_id_start;
    unsigned int cpu_id;
    unsigned long rseq_cs;
    unsigned int flags;
    unsigned int node_id;
    unsigned int mm_cid;
    unsigned int pad;
} __attribute__((aligned(32)));

static struct rs area;
static union {
    struct rs r;
    char page[4096];
} big __attribute__((aligned(4096)));

static void emit(const char *tag, long v) {
    char b[24];
    int i = 0;
    u64 u;
    int neg = 0;
    for (const char *p = tag; *p; p++)
        sc3(SYS_write, 1, (u64)p, 1);
    if (v < 0) { neg = 1; u = (u64)(-(v + 1)) + 1; } else u = v;
    do { b[i++] = (char)('0' + (u % 10)); u /= 10; } while (u);
    if (neg) sc3(SYS_write, 1, (u64)"-", 1);
    while (i) sc3(SYS_write, 1, (u64)&b[--i], 1);
    sc3(SYS_write, 1, (u64)"\n", 1);
}
static void emitt(const char *tag) {
    for (const char *p = tag; *p; p++)
        sc3(SYS_write, 1, (u64)p, 1);
}

static long in_child(long (*fn)(void)) {
    int pfd[2];
    long pid;
    sc1(SYS_pipe, (u64)pfd);
    pid = sc1(SYS_fork, 0);
    if (pid == 0) {
        long v = fn();
        sc3(SYS_write, pfd[1], (u64)&v, 8);
        sc1(SYS_exit_group, 0);
        for (;;) { }
    }
    {
        long v = -9999;
        int wst = 0;
        sc3(SYS_read, pfd[0], (u64)&v, 8);
        sc4(SYS_wait4, pid, (u64)&wst, 0, 0);
        return v;
    }
}

static long c_nul32(void) { return sc4(SYS_rseq, 0, 32, 0, SIG); }
static long c_nul0(void) { return sc4(SYS_rseq, 0, 0, 0, SIG); }
static long c_len16(void) { return sc4(SYS_rseq, (u64)&area, 16, 0, SIG); }
static long c_len0a(void) { return sc4(SYS_rseq, (u64)&area, 0, 0, SIG); }
static long c_fl10(void) { return sc4(SYS_rseq, (u64)&area, 32, 0x10, SIG); }
static long c_unb(void) { return sc4(SYS_rseq, (u64)&area, 32, UNREG, SIG); }
static long c_unbb(void) { return sc4(SYS_rseq, (u64)&area, 32, UNREG | 0x10, SIG); }
static long c_badptr(void) {
    return sc4(SYS_rseq, (u64)&big + 4, 32, 0, SIG);
}
static long c_a8(void) { return sc4(SYS_rseq, (u64)&big + 8, 64, 0, SIG); }
static long c_a16(void) { return sc4(SYS_rseq, (u64)&big + 16, 64, 0, SIG); }
static long c_a24(void) { return sc4(SYS_rseq, (u64)&big + 24, 64, 0, SIG); }
static long c_a4(void) { return sc4(SYS_rseq, (u64)&big + 4, 64, 0, SIG); }
static long c_l28(void) { return sc4(SYS_rseq, (u64)&big + 8, 28, 0, SIG); }
static long c_l27(void) { return sc4(SYS_rseq, (u64)&big + 8, 27, 0, SIG); }
static long c_badsg(void) {
    return sc4(SYS_rseq, (u64)&area, 32, 0, 0xdeadbeefUL);
}
static long c_dbd2(void) {
    static struct rs a2;
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&a2, 32, 0, SIG);
}
static long c_dbs2(void) {
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
}
static long c_usg(void) {
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&area, 32, UNREG, 0xdeadbeefUL);
}
static long c_unr(void) {
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&area, 32, UNREG, SIG);
}
static long c_tc(void) {
    unsigned int c = 0, n = 0;
    return sc3(SYS_getcpu, (u64)&c, (u64)&n, 0xdeadbeefUL);
}
static long c_epr(void) {
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&area, 32, 0, 0xbad0bad0UL);
}
static long c_lenmis(void) {
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&area, 64, 0, SIG);
}
static long c_ureglen(void) {
    long r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    return sc4(SYS_rseq, (u64)&area, 64, UNREG, SIG);
}

static long c_fork_inh(void) {
    int pfd[2];
    long pid, r;
    r = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
    if (r != 0) return -9000 + r;
    sc1(SYS_pipe, (u64)pfd);
    pid = sc1(SYS_fork, 0);
    if (pid == 0) {
        long o[3];
        o[0] = (long)area.cpu_id;
        o[1] = sc4(SYS_rseq, (u64)&area, 32, UNREG, SIG);
        o[2] = sc4(SYS_rseq, (u64)&area, 64, 0, SIG);
        sc3(SYS_write, pfd[1], (u64)o, 24);
        sc1(SYS_exit_group, 0);
        for (;;) { }
    }
    {
        long o[3] = { -1, -1, -1 };
        int wst = 0;
        long pk;
        sc3(SYS_read, pfd[0], (u64)o, 24);
        sc4(SYS_wait4, pid, (u64)&wst, 0, 0);
        pk = sc4(SYS_rseq, (u64)&area, 32, 0, SIG);
        emitt("  child inh="); emit("", o[0]);
        emitt("  child un="); emit("", o[1]);
        emitt("  child g64="); emit("", o[2]);
        emitt("  pk="); emit("", pk);
        return (o[0] >= 0 && o[1] == 0 && o[2] == 0 &&
                pk == -EBUSY) ? 0 : 1;
    }
}

static long cvflag;
static struct rs cvarea;
static unsigned char cvstk[65536] __attribute__((aligned(16)));
static long c_cvm(void) {
    /* CLONE_VM child shares the mm: it can READ the
     * inherited kernel-written cpu_id byte on the shared
     * page, but its own task->rseq is NULL so unregister
     * must answer -EINVAL. Child reports via cvflag. */
    long r = sc4(SYS_rseq, (u64)&cvarea, 32, 0, SIG);
    long pid;
    if (r != 0) return -9000 + r;
    cvflag = -7;
    /* CLONE_VM (0x100) | SIGCHLD (17): wait4-able child on
     * the shared address space. */
    pid = sc5(SYS_clone, 0x100 | 17,
              (u64)(cvstk + sizeof(cvstk)), 0, 0, 0);
    if (pid == 0) {
        long inh = (long)(int)cvarea.cpu_id;
        long un = sc4(SYS_rseq, (u64)&cvarea, 32, UNREG, SIG);
        cvflag = ((inh >= 0 && inh < 256) ? 0x10000 : 0) |
                 ((un == -EINVAL) ? 0x8000 : 0);
        sc1(SYS_exit_group, 0);
        for (;;) { }
    }
    {
        int wst = 0;
        volatile int i;
        for (i = 0; i < 100000000 && cvflag == -7; i++)
            __asm__ volatile("pause" ::: "memory");
        sc4(SYS_wait4, pid, (u64)&wst, 0, 0);
        emitt("  cvm flag="); emit("", cvflag);
        return (cvflag & 0x18000) == 0x18000 ? 0 : cvflag;
    }
}

void _start(void) {
    emitt("rev-w25-rseq host probe\n");
    emit("nul32 ", in_child(c_nul32));
    emit("nul0  ", in_child(c_nul0));
    emit("badptr", in_child(c_badptr));
    emit("len16 ", in_child(c_len16));
    emit("len0a ", in_child(c_len0a));
    emit("fl10  ", in_child(c_fl10));
    emit("unb   ", in_child(c_unb));
    emit("unbb  ", in_child(c_unbb));
    emit("a8l64 ", in_child(c_a8));
    emit("a16l64", in_child(c_a16));
    emit("a24l64", in_child(c_a24));
    emit("a4l64 ", in_child(c_a4));
    emit("l28a8 ", in_child(c_l28));
    emit("l27a8 ", in_child(c_l27));
    emit("badsg ", in_child(c_badsg));
    emit("dbs2  ", in_child(c_dbs2));
    emit("dbd2  ", in_child(c_dbd2));
    emit("usg   ", in_child(c_usg));
    emit("epr   ", in_child(c_epr));
    emit("lenmis", in_child(c_lenmis));
    emit("uregln", in_child(c_ureglen));
    emit("unr   ", in_child(c_unr));
    emit("tc    ", in_child(c_tc));
    emit("fork  ", in_child(c_fork_inh));
    emit("cvm   ", in_child(c_cvm));
    sc1(SYS_exit_group, 0);
}
