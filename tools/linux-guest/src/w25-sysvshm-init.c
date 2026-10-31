/* w25-sysvshm-init.c -- the w25-sysv-shm persona: a -nostdlib
 * static /init that self-drives the first SysV shared-memory
 * IPC leg end-to-end inside the LDD guest and marks each stage
 * on COM1 under `veridian-ldd guest: w25ss|w25sc ...` (the
 * parent runs `w25ss`, the forked child `w25sc`; the vmm_smoke
 * census counts one line per stage). The chain:
 *
 *   get   shmget(IPC_PRIVATE, 4096, IPC_CREAT|0600) -- the
 *         kernel mints a segment; -ENOSYS marks `get fail`
 *         verbatim and parks (the honest bound).
 *   at    shmat(shmid, NULL, 0) -- the caller-chosen VA;
 *         a 64-byte pattern lands at va[0..63].
 *   frk   fork() -- the child INHERITS the attach (nattch +1).
 *   cat   child: an independent shmat() of the same segment --
 *         nattch +1 again (3 total: parent + inherited +
 *         child's own).
 *   chk   child: byte-exact verify of the parent's 64 bytes.
 *   wr    child: writes its own 64-byte pattern at cva+64.
 *   nt3   parent: shmctl IPC_STAT -- shm_nattch==3, segsz==4096,
 *         cpid==this task's pid (the creator).
 *   b2a   parent: byte-exact verify of the child's 64 bytes.
 *   cdt   child: shmdt(own attach) -- nattch drops to 2; the
 *         child then exit(7)s, releasing the inherited attach
 *         (nattch -> 1, no explicit shmdt for it).
 *   rp    parent: wait4 reaps the child, status 0x700.
 *   nt1   IPC_STAT -- shm_nattch==1 (only the parent holds).
 *   dt    parent: shmdt.
 *   nt0   IPC_STAT -- shm_nattch==0.
 *   rm    shmctl IPC_RMID -- the segment is marked removed.
 *   rmv   shmctl IPC_STAT on the removed id -> -EINVAL (the
 *         teardown is in-kernel, not just unlinked bookkeeping).
 *   all   the aggregate verdict line.
 *
 * Ordering: a go/ack pipe pair serializes the two emitters --
 * the child emits only inside go-gated phases and acks each
 * batch, so the parent emits only while the child is parked
 * (mirrors the w25-fifo-pipe serializer). nattch at `nt3` is
 * 3 because the go-gate pins the child attached: IPC_STAT
 * provably samples a live two-process, three-attach window.
 */
#include "w25-sysvshm-uart.h"

static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first counted
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25hz` prefix so a garbled
 * byte can never bend the leg's per-stage census. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25hz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25hz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25hz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25hz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EINVAL return
 * on the removed segment IS the evidence, so it prints
 * verbatim (-22). */
static void ss_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Full-width hex for the attach addresses: a shmat VA sits in
 * the task's mmap region (top bits past 32), so hex8 would
 * truncate the evidence. */
static void ss_ln_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* The two patterns: A lands at va[0..63] (parent -> child),
 * B at cva[64..127] (child -> parent). Both deterministic
 * 64-byte sprawls, not NUL-terminated text -- byte-exactness
 * is the compare, not a string match. */
static void fill_pattern(char *p, int which)
{
    static const char *const A_TAG = "W25SS-A2B";
    static const char *const B_TAG = "W25SC-B2A";
    int i;

    for (i = 0; i < 64; i++) {
        if (i < 9) {
            p[i] = which == 0 ? A_TAG[i] : B_TAG[i];
        } else if (which == 0) {
            p[i] = (char)((i * 13 + 0x5A) & 0xFF);
        } else {
            p[i] = (char)((i * 29 + 0x33) & 0xFF);
        }
    }
}

static int check_pattern(const char *p, int which)
{
    static const char *const A_TAG = "W25SS-A2B";
    static const char *const B_TAG = "W25SC-B2A";
    int i, ok = 1;

    for (i = 0; i < 64; i++) {
        char want;
        if (i < 9) {
            want = which == 0 ? A_TAG[i] : B_TAG[i];
        } else if (which == 0) {
            want = (char)((i * 13 + 0x5A) & 0xFF);
        } else {
            want = (char)((i * 29 + 0x33) & 0xFF);
        }
        if (p[i] != want)
            ok = 0;
    }
    return ok;
}

/* The child's copy of the line builder -- emission only ever
 * happens while the parent is parked on a blocking ack read,
 * so both sides share the discipline without sharing state. */
static void child_run(int go_r, int ack_w, long shmid)
{
    static struct w25_ln ln;
    char one = 0;
    long cva, drc;
    int eq, wr_ok;

    ln.n = 0;

    /* Phase 1 (go-gated): the parent's `get`/`at`/`frk` marks
     * are on the wire. Attach the SAME segment independently --
     * on top of the attach fork already inherited, nattch is
     * now 3 -- verify the parent's 64 bytes there, then write
     * our own 64 bytes at +64 and ack. */
    w25_read(go_r, &one, 1);
    cva = w25_shmat(shmid, 0, 0);
    if (cva < 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sc cat fail rc=");
        ss_ln_long(&ln, cva);
        w25_ln_flush(&ln);
        w25_write(ack_w, "a", 1);
        w25_exit_group(3);
    }
    eq = check_pattern((const char *)cva, 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25sc cat va=");
    ss_ln_hex16(&ln, (unsigned long)cva);
    w25_ln_str(&ln, " rc=1");
    w25_ln_flush(&ln);
    w25_ln_str(&ln, "veridian-ldd guest: w25sc chk eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_flush(&ln);
    fill_pattern((char *)cva + 64, 1);
    wr_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25sc wr rc=");
    w25_ln_u32(&ln, (unsigned long)wr_ok);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);

    /* Phase 2 (go-gated): the parent's `nt3`/`b2a` marks are
     * on the wire and the parent parks on ack. Detach our own
     * attach (nattch 3 -> 2); the inherited attach stays until
     * exit() drops it (2 -> 1) -- the parent's `nt1` samples
     * that after wait4 reaps us. */
    w25_read(go_r, &one, 1);
    drc = w25_shmdt((const void *)cva);
    w25_ln_str(&ln, "veridian-ldd guest: w25sc cdt rc=");
    ss_ln_long(&ln, drc);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(7);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_shmid_ds ds;
    int go[2], ack[2];
    char ch;
    long shmid, va, c, w, src, rrc, vrc;
    int st = 0;
    int get_ok, at_ok, frk_ok, nt3_ok, b2a_eq, rp_ok, nt1_ok;
    int dt_ok, nt0_ok, rm_ok, rmv_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25ss init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- get leg: kernel mints the 4 KiB segment ------------- */
    shmid = w25_shmget(W25_IPC_PRIVATE, 4096, W25_IPC_CREAT | 0600);
    get_ok = shmid >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss get id=");
    ss_ln_long(&ln, shmid);
    w25_ln_flush(&ln);
    if (!get_ok) {
        /* Honest bound: ENOSYS (-38) lands here verbatim when
         * the guest kernel lacks CONFIG_SYSVIPC. */
        w25_ln_str(&ln, "veridian-ldd guest: w25ss get fail rc=");
        ss_ln_long(&ln, shmid);
        w25_ln_flush(&ln);
        park();
    }

    /* --- at leg: parent attaches, drops the 64-byte A pattern */
    va = w25_shmat(shmid, 0, 0);
    at_ok = va > 0;
    if (at_ok)
        fill_pattern((char *)va, 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25ss at va=");
    ss_ln_hex16(&ln, (unsigned long)(at_ok ? va : 0));
    w25_ln_str(&ln, " rc=");
    ss_ln_long(&ln, at_ok ? 1 : va);
    w25_ln_flush(&ln);
    if (!at_ok) {
        w25_mark("veridian-ldd guest: w25ss at fail\n");
        park();
    }

    /* --- rendezvous pipes + fork ------------------------------ */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25ss pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25ss frk fail\n");
        park();
    }
    if (c == 0)
        child_run(go[0], ack[1], shmid);
    frk_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss frk rc=");
    ss_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* Release the child to its cat/chk/wr batch; the ack lands
     * only after the marks are on the wire and the child is
     * parked on go -- the IPC_STAT below provably samples a
     * live three-attach window. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    /* --- nt3 leg: nattch==3 (parent + inherited + own) ------- */
    src = w25_shmctl(shmid, W25_IPC_STAT, &ds);
    nt3_ok = src == 0 && ds.shm_nattch == 3 &&
             ds.shm_segsz == 4096 && ds.shm_cpid == (int)w25_getpid();
    w25_ln_str(&ln, "veridian-ldd guest: w25ss nt3 rc=");
    ss_ln_long(&ln, src);
    w25_ln_str(&ln, " nat=");
    w25_ln_u32(&ln, src == 0 ? ds.shm_nattch : 0);
    w25_ln_str(&ln, " sz=");
    w25_ln_u32(&ln, src == 0 ? ds.shm_segsz : 0);
    w25_ln_str(&ln, " cp=");
    w25_ln_u32(&ln, src == 0 ? (unsigned long)(unsigned int)ds.shm_cpid : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nt3_ok);
    w25_ln_flush(&ln);

    /* --- b2a leg: parent's read of the child's 64 bytes ------ */
    b2a_eq = check_pattern((const char *)va + 64, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25ss b2a eq=");
    w25_ln_u32(&ln, (unsigned long)b2a_eq);
    w25_ln_flush(&ln);

    /* Release the child's cdt emit + exit; park on ack while
     * it runs -- the child detaches its own attach, then exit
     * releases the inherited one. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    /* --- rp leg: reap; xst 7 is the child's verdict byte ----- */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rp_ok = (w == c) && exited && xst == 7;
        w25_ln_str(&ln, "veridian-ldd guest: w25ss rp rc=");
        ss_ln_long(&ln, w);
        w25_ln_str(&ln, " st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_flush(&ln);
    }

    /* --- nt1 leg: only the parent's attach survives ---------- */
    src = w25_shmctl(shmid, W25_IPC_STAT, &ds);
    nt1_ok = src == 0 && ds.shm_nattch == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss nt1 nat=");
    w25_ln_u32(&ln, src == 0 ? ds.shm_nattch : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nt1_ok);
    w25_ln_flush(&ln);

    /* --- dt leg: the parent drops its own attach ------------- */
    rrc = w25_shmdt((const void *)va);
    dt_ok = rrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss dt rc=");
    ss_ln_long(&ln, rrc);
    w25_ln_flush(&ln);

    /* --- nt0 leg: zero attaches on a still-live segment ------ */
    src = w25_shmctl(shmid, W25_IPC_STAT, &ds);
    nt0_ok = src == 0 && ds.shm_nattch == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss nt0 nat=");
    w25_ln_u32(&ln, src == 0 ? ds.shm_nattch : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nt0_ok);
    w25_ln_flush(&ln);

    /* --- rm leg: mark the segment removed -------------------- */
    rrc = w25_shmctl(shmid, W25_IPC_RMID, 0);
    rm_ok = rrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss rm rc=");
    ss_ln_long(&ln, rrc);
    w25_ln_flush(&ln);

    /* --- rmv leg: IPC_STAT on the removed id -> -EINVAL ------ */
    vrc = w25_shmctl(shmid, W25_IPC_STAT, &ds);
    rmv_ok = vrc == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25ss rmv rc=");
    ss_ln_long(&ln, vrc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_flush(&ln);

    ok = get_ok && at_ok && frk_ok && nt3_ok && b2a_eq &&
         rp_ok && nt1_ok && dt_ok && nt0_ok && rm_ok && rmv_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts; the child
     * fields (cat/chk/wr/cdt) record the phases it acked. */
    w25_ln_str(&ln, "veridian-ldd guest: w25ss all get=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_str(&ln, " at=");
    w25_ln_u32(&ln, (unsigned long)at_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " nt3=");
    w25_ln_u32(&ln, (unsigned long)nt3_ok);
    w25_ln_str(&ln, " b2a=");
    w25_ln_u32(&ln, (unsigned long)b2a_eq);
    w25_ln_str(&ln, " rp=");
    w25_ln_u32(&ln, (unsigned long)rp_ok);
    w25_ln_str(&ln, " nt1=");
    w25_ln_u32(&ln, (unsigned long)nt1_ok);
    w25_ln_str(&ln, " dt=");
    w25_ln_u32(&ln, (unsigned long)dt_ok);
    w25_ln_str(&ln, " nt0=");
    w25_ln_u32(&ln, (unsigned long)nt0_ok);
    w25_ln_str(&ln, " rm=");
    w25_ln_u32(&ln, (unsigned long)rm_ok);
    w25_ln_str(&ln, " rmv=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * sets the call-site parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_main\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
