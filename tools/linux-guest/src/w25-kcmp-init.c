/*
 * w25-kcmp-init.c -- the w25-kcmp lane guest persona. A
 * single-process -nostdlib static /init (plus a forked
 * command child and a clone(CLONE_VM|CLONE_FILES|CLONE_FS|
 * CLONE_SIGHAND|CLONE_IO|CLONE_SYSVSEM) sibling -- kcmp needs
 * TWO live pids on the same kernel to compare anything) that
 * measures the kcmp(2) door -- x86_64 nr 312, the FIRST
 * dedicated kcmp surface as the measured object in the guest
 * (never called anywhere in the corpus).
 *
 * Rides the lane-local w25-kcmp-uart.h door over the frozen
 * shared w25-proc-uart.h (via the w25-pt-uart.h mid-layer)
 * and emits single-line marks over COM1, read back on the
 * host side by vmm_smoke's census arms. Every counted
 * `w25kp <stage>` mark emits ONLY after its own rc check;
 * aborts go out as `w25kp fail <stage>` (the fail token sits
 * between prefix and stage so a stage-name arm can never
 * alias it); the `w25xz` hush preamble is uncounted; COM1 is
 * written only here (the children report over pipes, never
 * the UART).
 *
 * NOTE on the tag: the dispatch named this lane's wire
 * prefix `w25kc`, but `w25kc` is already owned by the merged
 * w25-keyctl lane's live census machinery -- the pin wire
 * rides `w25kp`/`W25KP_*` instead (same divergence as
 * F-W25EF -> w25ept).
 *
 * Host-probe-derived verdict table (kernel/logs/
 * w25-kcmp/host-probe.log; 6.8.0-1061-aws, `sudo -n unshare
 * -Urn`, probe verbatim there). The guest's Alpine
 * 6.6.14-0-virt kallsyms carries __x64_sys_kcmp +
 * __x64_sys_epoll_create1 + __x64_sys_epoll_ctl -- the door
 * is LIVE on both families' kernels, so the live column is
 * the expected wire. `dck` still measures the door first and
 * arms the `w25kp_eno` -ENOSYS fork flag, so the wire stays
 * the honest measured truth on either family:
 *
 *   ini  pid=1 ppid=0 identity                                   (both)
 *   dck  kcmp(self,self,FILE,0,0) door smoke on fd 0
 *        (same file vs itself)                              rc=0/-38
 *   slf  self-battery: kcmp(self,self,T,0,0) for T=FILE,VM,
 *        FILES,FS,SIGHAND,IO,SYSVSEM -- every type's own
 *        object vs itself is 0                    rc=0 x7/-38
 *   frk  pipe pair + fork: the command child (cp) reports
 *        'R' and parks on the command pipe                 ch=1
 *   fvm  kcmp(self,cp,VM)     -- forked mm differs        rc>0
 *   fif  kcmp(self,cp,FILES)  -- forked table differs     rc>0
 *   ffs  kcmp(self,cp,FS)     -- forked fs differs        rc>0
 *   fsh  kcmp(self,cp,SIGHAND)-- forked sighand differs   rc>0
 *   fio  kcmp(self,cp,IO)     -- NULL io_context == NULL   rc=0
 *   fsv  kcmp(self,cp,SYSVSEM)-- NULL undo_list == NULL    rc=0
 *   cln  clone(CLONE_VM|CLONE_FILES|CLONE_FS|CLONE_SIGHAND|
 *        CLONE_IO|CLONE_SYSVSEM) sibling on a private stack
 *        (entry RIP pre-placed at the stack top -- the raw
 *        clone stub's `ret` is the child's first jump);
 *        sibling reports 'K' over its own pipe, spins on a
 *        shared release flag                            ch=2
 *   cvm  kcmp(self,sp,VM)     -- shared mm                rc=0
 *   cif  kcmp(self,sp,FILES)  -- shared table             rc=0
 *   cfs  kcmp(self,sp,FS)     -- shared fs                rc=0
 *   csh  kcmp(self,sp,SIGHAND)-- shared sighand           rc=0
 *   cio  kcmp(self,sp,IO)     -- shared io_context        rc=0
 *   csv  kcmp(self,sp,SYSVSEM)-- shared undo_list         rc=0
 *   fdl  FILE door vs the fork child: an inherited fd is the
 *        same struct file (i=0); a parent's fresh /dev/null
 *        open vs the child's own fresh open are distinct
 *        files (o>0); a dup2 alias vs its source is 0 (d=0)
 *   ded  child exits + wait4: kcmp(self,cp,VM) on the dead
 *        pid                                                 -3/-38
 *   bty  kcmp type 8 and 42 are out of range         -22 x2/-38
 *   bix  kcmp FILE with fd index 999 / 9999 not open -9 x2/-38
 *   eph  epoll_create1 + epoll_ctl ADD tp[0]: slot
 *        {efd,tp0,toff=0}; kcmp(self,self,EPOLL_TFD,tp0,
 *        &slot) -- idx1's file IS the registered target  rc=0
 *   epm  same slot, idx1=tp[1] (open but not the target):
 *        different files -> ordering                     rc>0
 *   ept  slot toff=7 (no such sequence offset)        -2/-38
 *   epn  slot tfd=tp[1] never registered               -2/-38
 *   epc  cross-pid: kcmp(sib,self,EPOLL_TFD,tp0,&slot)
 *        -- the CLONE_FILES sibling's idx1 view of tp0 IS
 *        pid2's registered file; then release sibling    rc=0
 *   epb  idx1=999 not open in task1                        -9/-38
 *   epe  slot efd=999 not open in task2                    -9/-38
 *   epx  slot efd=tp[1] open but not epoll               -22/-38
 *   epz  idx2=NULL slot pointer                          -14/-38
 *   cnt  ledger kc=<kcmp calls> ep=<epoll calls>
 *        op=<open calls> ch=<child reports>
 *   all  presence-list aggregate ok=1
 *
 * US-ASCII only.
 */

#include "w25-kcmp-uart.h"

void w25_main(void);

/* The persona is single-threaded save for the children's
 * short pipe reports and the sibling's spin; static arenas
 * keep the stage buffers and the sibling stack off the
 * parent's stack. */
static struct w25_ln w25kp_ln;
static int w25kp_eno;              /* -ENOSYS family flag     */
static unsigned long w25kp_n_kc;   /* kcmp door calls         */
static unsigned long w25kp_n_ep;   /* epoll door calls        */
static unsigned long w25kp_n_op;   /* open door calls         */
static unsigned long w25kp_n_ch;   /* child pipe reports      */
static int w25kp_pc[2];            /* parent->child cmd pipe  */
static int w25kp_cp[2];            /* child->parent rpt pipe  */
static int w25kp_kfd[2];           /* sibling report pipe     */
static unsigned char w25kp_cstk[8192]; /* sibling stack arena */
static volatile int w25kp_cgo;     /* sibling release flag    */

/* The guest land under -ENOSYS is flat: every expectation is
 * -38 whenever the first door measured the stub. */
static long w25kp_xget(long live)
{
    return w25kp_eno ? -(long)W25KP_ENOSYS : live;
}

/* Ordering-differ verdicts (kcmp's 1/2 are per-boot unstable
 * -- the kernel obfuscates the pointers it compares) collapse
 * to their sign class: live wants rc > 0, eno wants -38. */
static int w25kp_okdiff(long rc)
{
    return w25kp_eno ? (rc == -(long)W25KP_ENOSYS) : (rc > 0);
}

static void w25kp_park(void)
{
    for (;;)
        w25_pause();
}

static void w25kp_fail(struct w25_ln *l, const char *stage)
{
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25kp fail ");
    w25_ln_str(l, stage);
    w25_ln_flush(l);
    w25kp_park();
}

/* Every counted mark lands only after its own rc verdict.
 * mark_rc prints `w25kp <s> rc=<r> ok=<v>` and parks on a
 * mismatch. */
static void w25kp_mark_rc(struct w25_ln *l, const char *stage,
                          long rc, long want)
{
    int ok = (rc == want);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25kp ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25kp_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25kp_park();
}

/* Ordering-class stages print the raw rc plus the
 * classification bit; eno folds to the -38 equality. */
static void w25kp_mark_diff(struct w25_ln *l, const char *stage,
                            long rc)
{
    int ok = w25kp_okdiff(rc);
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25kp ");
    w25_ln_str(l, stage);
    w25_ln_str(l, " rc=");
    w25kp_i64(l, rc);
    w25_ln_str(l, " ok=");
    w25_ln_u32(l, ok ? 1 : 0);
    w25_ln_flush(l);
    if (!ok)
        w25kp_park();
}

static void w25kp_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* kcmp/epoll/open with the tallies counted. */
static long w25kp_kc(long p1, long p2, long type,
                     unsigned long i1, unsigned long i2)
{
    w25kp_n_kc++;
    return w25kp_kcmp(p1, p2, type, i1, i2);
}

static long w25kp_e1(int flags)
{
    w25kp_n_ep++;
    return w25kp_epoll_create1(flags);
}

static long w25kp_ectl(int efd, int op, int fd,
                       struct w25kp_epoll_event *ev)
{
    w25kp_n_ep++;
    return w25kp_epoll_ctl(efd, op, fd, ev);
}

static long w25kp_open(const char *path, int flags)
{
    w25kp_n_op++;
    return w25_open(path, flags, 0);
}

/* The clone sibling's entry: pre-placed at the top of the
 * private stack arena (the raw clone stub's `ret` jumps
 * here). Reads globals only -- never the UART, never the
 * parent's stack. */
static void w25kp_sib_entry(void)
{
    char b = 'K';
    w25_write(w25kp_kfd[1], &b, 1);
    while (!w25kp_cgo)
        w25_yield();
    w25_exit(0);
}

/* The CLONE_VM clone MUST go through a real `ret` for the
 * stack-top entry trick to work: an inlined raw syscall
 * leaves the child falling through into the caller's frame
 * on the new stack (deadlocked on the report pipe -- the
 * w25-kcmp lesson). A naked leaf stub is the only shape that
 * keeps the child's first executed instruction after clone
 * a `ret` that pops the pre-placed entry RIP off cstk. Args
 * arrive in rdi/rsi (flags/cstk); rdx/r10/r8 are cleared
 * for the ptid/ctid/tls slots. */
static __attribute__((naked)) long
w25kp_clone_vm(unsigned long flags, unsigned long cstk)
{
    __asm__ volatile(
        "movq $56, %%rax\n\t"
        "xorq %%rdx, %%rdx\n\t"
        "xorq %%r10, %%r10\n\t"
        "xorq %%r8, %%r8\n\t"
        "syscall\n\t"
        "ret\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}

/* `w25xz` hush preamble: mount devtmpfs+proc+sysfs, mute
 * printk to the console, drop the console tty's RX echo --
 * BEFORE the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the leg's
 * per-stage census. The initramfs cpio carries the /dev,
 * /proc and /sys mount-point dirs. */
static void w25kp_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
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
}

/* _start's C receiver: no argv branch -- this persona has no
 * exec'd instance. */
void w25_entry(unsigned long *stk)
{
    (void)stk;
    w25_main();
    w25_exit_group(0);
}

void w25_main(void)
{
    struct w25_ln *l = &w25kp_ln;
    long rc;
    int ok;
    int i;
    long self;
    long cp = -1;   /* forked command child pid */
    long sp = -1;   /* clone sibling pid        */
    int d0 = -1;    /* inherited-by-child fd    */

    w25kp_hush(l);
    self = w25_getpid();

    /* ini -- the identity mark: pid 1, ppid 0, on the init
     * userns root. */
    {
        long pid = self;
        long ppid = w25_getppid();
        ok = (pid == 1 && ppid == 0);
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp ini pid=");
        w25kp_i64(l, pid);
        w25_ln_str(l, " ppid=");
        w25kp_i64(l, ppid);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25kp_park();
    }

    /* dck -- the door smoke + family detector: a self-vs-self
     * FILE compare on fd 0 is a 0 on live and the stub's -38
     * under eno. The verdict arms `w25kp_eno` for every later
     * stage. */
    rc = w25kp_kc(self, self, W25KP_KCMP_FILE, 0, 0);
    w25kp_eno = (rc == -(long)W25KP_ENOSYS);
    w25kp_mark_rc(l, "dck", rc, w25kp_xget(0));

    /* slf -- the self battery: every one of the seven object
     * types compares a task against itself; all are 0 on
     * live (IO/SYSVSEM: NULL == NULL), -38 under eno. */
    {
        long r[7];
        int sok = 1;
        for (i = 0; i < 7; i++) {
            r[i] = w25kp_kc(self, self, i, 0, 0);
            sok = sok && (r[i] == w25kp_xget(0));
        }
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp slf t=");
        for (i = 0; i < 7; i++)
            w25kp_i64(l, r[i]);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, sok ? 1 : 0);
        w25_ln_flush(l);
        if (!sok)
            w25kp_park();
    }

    /* frk -- the second live pid: a forked command child.
     * Layout: pc = parent->child commands ('O' open /dev/null
     * and report the fd, 'X' exit), cp = child->parent
     * reports. d0 opened BEFORE the fork so the child
     * inherits the same struct file for the FILE door. */
    {
        char rb = 'x';
        long pr;
        rc = w25_pipe(w25kp_pc);
        if (rc < 0)
            w25kp_fail(l, "fpipe");
        rc = w25_pipe(w25kp_cp);
        if (rc < 0)
            w25kp_fail(l, "fpipe");
        d0 = (int)w25kp_open("/dev/null", O_RDWR);
        if (d0 < 0)
            w25kp_fail(l, "fopen");
        pr = w25_fork();
        if (pr < 0)
            w25kp_fail(l, "ffork");
        if (pr == 0) {
            /* Child: reports 'R', then serves 'O' opens and
             * 'X' exit on the command pipe. Never COM1. */
            char cmd;
            w25_close(w25kp_pc[1]);
            w25_close(w25kp_cp[0]);
            w25_write(w25kp_cp[1], "R", 1);
            while (w25_read(w25kp_pc[0], &cmd, 1) == 1) {
                if (cmd == 'O') {
                    long f = w25_open("/dev/null", O_RDWR, 0);
                    w25_write(w25kp_cp[1], (char *)&f, 4);
                } else {
                    w25_exit_group(0);
                }
            }
            w25_exit_group(0);
        }
        cp = pr;
        w25_close(w25kp_pc[0]);
        w25_close(w25kp_cp[1]);
        ok = (w25_read(w25kp_cp[0], &rb, 1) == 1) && (rb == 'R');
        w25kp_n_ch = 1;
        if (!ok)
            w25kp_fail(l, "frk");
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp frk cp=");
        w25kp_i64(l, cp);
        w25_ln_str(l, " ok=1");
        w25_ln_flush(l);
    }

    /* fvm/fif/ffs/fsh -- forked-child object battery: the
     * child's own mm/files/fs/sighand copies differ from the
     * parent's (ordering digit is per-boot unstable; the ok
     * bit is the >0 class). */
    w25kp_mark_diff(l, "fvm",
        w25kp_kc(self, cp, W25KP_KCMP_VM, 0, 0));
    w25kp_mark_diff(l, "fif",
        w25kp_kc(self, cp, W25KP_KCMP_FILES, 0, 0));
    w25kp_mark_diff(l, "ffs",
        w25kp_kc(self, cp, W25KP_KCMP_FS, 0, 0));
    w25kp_mark_diff(l, "fsh",
        w25kp_kc(self, cp, W25KP_KCMP_SIGHAND, 0, 0));
    /* fio/fsv -- the NULL-object pair: neither side ever
     * touched io_uring or sysv sems, so both io_context and
     * undo_list are NULL -- and NULL == NULL is 0. */
    w25kp_mark_rc(l, "fio",
        w25kp_kc(self, cp, W25KP_KCMP_IO, 0, 0),
        w25kp_xget(0));
    w25kp_mark_rc(l, "fsv",
        w25kp_kc(self, cp, W25KP_KCMP_SYSVSEM, 0, 0),
        w25kp_xget(0));

    /* cln -- the shared-everything sibling: clone with all
     * six share flags on a private stack whose top carries
     * the child's first RIP (the clone stub's `ret` pops it).
     * The sibling writes 'K' over its own pipe, then spins
     * on the CLONE_VM-shared release flag. */
    {
        char kb = 'x';
        unsigned long *top;
        rc = w25_pipe(w25kp_kfd);
        if (rc < 0)
            w25kp_fail(l, "kpipe");
        w25kp_cgo = 0;
        top = (unsigned long *)(((unsigned long)
              (w25kp_cstk + sizeof(w25kp_cstk))) & ~15UL);
        top -= 2;
        top[0] = (unsigned long)w25kp_sib_entry;
        sp = w25kp_clone_vm(W25_CLONE_VM | W25_CLONE_FILES |
                            W25_CLONE_FS | W25_CLONE_SIGHAND |
                            W25KP_CLONE_IO | W25_CLONE_SYSVSEM,
                            (unsigned long)top);
        if (sp < 0)
            w25kp_fail(l, "kclone");
        ok = (w25_read(w25kp_kfd[0], &kb, 1) == 1) &&
             (kb == 'K');
        w25kp_n_ch = 2;
        if (!ok)
            w25kp_fail(l, "cln");
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp cln sp=");
        w25kp_i64(l, sp);
        w25_ln_str(l, " ok=1");
        w25_ln_flush(l);
    }

    /* cvm/cif/cfs/csh/cio/csv -- the flipped battery: every
     * object the sibling shares with the parent compares 0
     * on live, -38 under eno. */
    w25kp_mark_rc(l, "cvm",
        w25kp_kc(self, sp, W25KP_KCMP_VM, 0, 0), w25kp_xget(0));
    w25kp_mark_rc(l, "cif",
        w25kp_kc(self, sp, W25KP_KCMP_FILES, 0, 0),
        w25kp_xget(0));
    w25kp_mark_rc(l, "cfs",
        w25kp_kc(self, sp, W25KP_KCMP_FS, 0, 0), w25kp_xget(0));
    w25kp_mark_rc(l, "csh",
        w25kp_kc(self, sp, W25KP_KCMP_SIGHAND, 0, 0),
        w25kp_xget(0));
    w25kp_mark_rc(l, "cio",
        w25kp_kc(self, sp, W25KP_KCMP_IO, 0, 0), w25kp_xget(0));
    w25kp_mark_rc(l, "csv",
        w25kp_kc(self, sp, W25KP_KCMP_SYSVSEM, 0, 0),
        w25kp_xget(0));

    /* fdl -- the FILE door against the live fork child:
     *   i: fd d0 inherited across the fork -- same struct
     *      file in both tables -> 0.
     *   o: parent opens a fresh /dev/null (pf), child opens
     *      its own (cf over the pipe) -- two distinct struct
     *      files -> ordering.
     *   d: dup2(d0, 20) aliases the parent's fd 7 -- same
     *      struct file -> 0. */
    {
        long pf, cf = -1;
        long ri, ro, rd;
        char od[4];
        int fok2 = 1;
        pf = w25kp_open("/dev/null", O_RDWR);
        if (pf < 0)
            w25kp_fail(l, "dlopen");
        if (w25_write(w25kp_pc[1], "O", 1) != 1)
            fok2 = 0;
        if (fok2 && w25_read(w25kp_cp[0], od, 4) == 4) {
            cf = 0;
            for (i = 0; i < 4; i++)
                cf |= ((long)(unsigned char)od[i]) << (8 * i);
        } else {
            fok2 = 0;
        }
        if (!fok2 || cf < 0)
            w25kp_fail(l, "dlcmd");
        ri = w25kp_kc(self, cp, W25KP_KCMP_FILE,
                      (unsigned long)d0, (unsigned long)d0);
        ro = w25kp_kc(self, cp, W25KP_KCMP_FILE,
                      (unsigned long)pf, (unsigned long)cf);
        rc = w25_dup2(d0, 20);
        if (rc != 20)
            w25kp_fail(l, "dldup");
        rd = w25kp_kc(self, self, W25KP_KCMP_FILE,
                      (unsigned long)d0, 20);
        if (w25kp_eno) {
            ok = (ri == -(long)W25KP_ENOSYS) &&
                 (ro == -(long)W25KP_ENOSYS) &&
                 (rd == -(long)W25KP_ENOSYS);
        } else {
            ok = (ri == 0) && (ro > 0) && (rd == 0);
        }
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp fdl i=");
        w25kp_i64(l, ri);
        w25_ln_str(l, " o=");
        w25kp_i64(l, ro);
        w25_ln_str(l, " d=");
        w25kp_i64(l, rd);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25kp_park();
    }

    /* ded -- the dead-pid door: tell the child to exit, reap
     * it, then compare against the stale pid: -ESRCH on live
     * (the type never reaches dispatch), -38 under eno. */
    {
        int st = 0;
        long dr;
        if (w25_write(w25kp_pc[1], "X", 1) != 1)
            w25kp_fail(l, "decmd");
        w25_wait4(cp, &st, 0);
        w25_close(w25kp_pc[1]);
        w25_close(w25kp_cp[0]);
        dr = w25kp_kc(self, cp, W25KP_KCMP_VM, 0, 0);
        w25kp_mark_rc(l, "ded", dr,
                      w25kp_xget(-(long)W25KP_ESRCH));
    }

    /* bty -- out-of-range types: 8 and 42 are both -EINVAL. */
    {
        long r8 = w25kp_kc(self, self, 8, 0, 0);
        long r42 = w25kp_kc(self, self, 42, 0, 0);
        if (w25kp_eno) {
            ok = (r8 == -(long)W25KP_ENOSYS) &&
                 (r42 == -(long)W25KP_ENOSYS);
        } else {
            ok = (r8 == -(long)W25KP_EINVAL) &&
                 (r42 == -(long)W25KP_EINVAL);
        }
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp bty t8=");
        w25kp_i64(l, r8);
        w25_ln_str(l, " t42=");
        w25kp_i64(l, r42);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25kp_park();
    }

    /* bix -- FILE door with descriptor numbers that are not
     * open in their task: -EBADF in both directions. */
    {
        long r1 = w25kp_kc(self, self, W25KP_KCMP_FILE, 999, 0);
        long r2 = w25kp_kc(self, self, W25KP_KCMP_FILE, 0,
                           9999);
        if (w25kp_eno) {
            ok = (r1 == -(long)W25KP_ENOSYS) &&
                 (r2 == -(long)W25KP_ENOSYS);
        } else {
            ok = (r1 == -(long)W25KP_EBADF) &&
                 (r2 == -(long)W25KP_EBADF);
        }
        w25_ln_reset(l);
        w25_ln_str(l, "veridian-ldd guest: w25kp bix i1=");
        w25kp_i64(l, r1);
        w25_ln_str(l, " i2=");
        w25kp_i64(l, r2);
        w25_ln_str(l, " ok=");
        w25_ln_u32(l, ok ? 1 : 0);
        w25_ln_flush(l);
        if (!ok)
            w25kp_park();
    }

    /* epl doors -- the KCMP_EPOLL_TFD surface. Real ABI:
     * kcmp(tfd's task, epoll's task, EPOLL_TFD, tfd_idx,
     * &slot) where idx2 is a caller-space POINTER to
     * kcmp_epoll_slot { efd, tfd, toff } indexed in pid2's
     * table. eph: tp[0] registered in our own epoll fd --
     * comparing tp[0] against the registered target is 0. */
    {
        int efd, tp[2];
        long ec;
        struct w25kp_epoll_event ev;
        struct w25kp_epoll_slot sl;
        long rh, rm;
        efd = (int)w25kp_e1(0);
        if (efd < 0)
            w25kp_fail(l, "epfd");
        rc = w25_pipe(tp);
        if (rc < 0)
            w25kp_fail(l, "epipe");
        ev.events = W25KP_EPOLLIN;
        ev.data = 0x77;
        ec = w25kp_ectl(efd, W25KP_EPOLL_CTL_ADD, tp[0], &ev);
        if (ec != 0)
            w25kp_fail(l, "epctl");
        sl.efd = (unsigned int)efd;
        sl.tfd = (unsigned int)tp[0];
        sl.toff = 0;
        rh = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[0],
                      (unsigned long)&sl);
        w25kp_mark_rc(l, "eph", rh, w25kp_xget(0));

        /* epm -- idx1 is a live fd but a DIFFERENT file than
         * the registered target: ordering, not equality. */
        rm = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[1],
                      (unsigned long)&sl);
        w25kp_mark_diff(l, "epm", rm);

        /* ept -- right tfd, a toff that does not exist: the
         * (tfd,toff) lookup walks the same-numbered target
         * sequence and misses -> -ENOENT. */
        sl.toff = 7;
        rc = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[0],
                      (unsigned long)&sl);
        w25kp_mark_rc(l, "ept", rc,
                      w25kp_xget(-(long)W25KP_ENOENT));

        /* epn -- tfd that was never registered in efd. */
        sl.tfd = (unsigned int)tp[1];
        sl.toff = 0;
        rc = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[1],
                      (unsigned long)&sl);
        w25kp_mark_rc(l, "epn", rc,
                      w25kp_xget(-(long)W25KP_ENOENT));

        /* epc -- the cross-pid door: task1 is the CLONE_FILES
         * sibling (its descriptor table is ours), task2 owns
         * the epoll fd -- tp[0] is registered, so the compare
         * is 0. Then release the sibling (shared cgo flag)
         * and reap it. */
        sl.tfd = (unsigned int)tp[0];
        {
            int st2 = 0;
            long eok;
            rc = w25kp_kc(sp, self, W25KP_KCMP_EPOLL_TFD,
                          (unsigned long)tp[0],
                          (unsigned long)&sl);
            w25kp_cgo = 1;
            w25_wait4(sp, &st2, 0);
            w25_close(w25kp_kfd[0]);
            w25_close(w25kp_kfd[1]);
            eok = w25kp_eno ? (rc == -(long)W25KP_ENOSYS)
                            : (rc == 0 && st2 == 0);
            w25_ln_reset(l);
            w25_ln_str(l, "veridian-ldd guest: w25kp epc rc=");
            w25kp_i64(l, rc);
            w25_ln_str(l, " st=");
            w25kp_i64(l, st2);
            w25_ln_str(l, " ok=");
            w25_ln_u32(l, eok ? 1 : 0);
            w25_ln_flush(l);
            if (!eok)
                w25kp_park();
        }

        /* epb -- idx1=999 is not an open fd in task1. */
        rc = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD, 999,
                      (unsigned long)&sl);
        w25kp_mark_rc(l, "epb", rc,
                      w25kp_xget(-(long)W25KP_EBADF));

        /* epe -- slot.efd=999 is not open in task2. */
        sl.efd = 999;
        rc = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[0],
                      (unsigned long)&sl);
        w25kp_mark_rc(l, "epe", rc,
                      w25kp_xget(-(long)W25KP_EBADF));

        /* epx -- slot.efd open but not an epoll fd. */
        sl.efd = (unsigned int)tp[1];
        rc = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[0],
                      (unsigned long)&sl);
        w25kp_mark_rc(l, "epx", rc,
                      w25kp_xget(-(long)W25KP_EINVAL));

        /* epz -- idx2 is a NULL slot pointer: the kernel's
         * copy_from_user misses -> -EFAULT. */
        rc = w25kp_kc(self, self, W25KP_KCMP_EPOLL_TFD,
                      (unsigned long)tp[0], 0);
        w25kp_mark_rc(l, "epz", rc,
                      w25kp_xget(-(long)W25KP_EFAULT));

        w25_close(tp[0]);
        w25_close(tp[1]);
        w25_close(efd);
    }

    /* cnt -- the door-call ledger: every counted kcmp +
     * epoll + open call this persona made, plus the child
     * report count. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25kp cnt kc=");
    w25_ln_u32(l, w25kp_n_kc);
    w25_ln_str(l, " ep=");
    w25_ln_u32(l, w25kp_n_ep);
    w25_ln_str(l, " op=");
    w25_ln_u32(l, w25kp_n_op);
    w25_ln_str(l, " ch=");
    w25_ln_u32(l, w25kp_n_ch);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held. */
    w25_ln_reset(l);
    w25_ln_str(l, "veridian-ldd guest: w25kp all");
    w25kp_all(l, "ini", 1);
    w25kp_all(l, "dck", 1);
    w25kp_all(l, "slf", 1);
    w25kp_all(l, "frk", 1);
    w25kp_all(l, "fvm", 1);
    w25kp_all(l, "fif", 1);
    w25kp_all(l, "ffs", 1);
    w25kp_all(l, "fsh", 1);
    w25kp_all(l, "fio", 1);
    w25kp_all(l, "fsv", 1);
    w25kp_all(l, "cln", 1);
    w25kp_all(l, "cvm", 1);
    w25kp_all(l, "cif", 1);
    w25kp_all(l, "cfs", 1);
    w25kp_all(l, "csh", 1);
    w25kp_all(l, "cio", 1);
    w25kp_all(l, "csv", 1);
    w25kp_all(l, "fdl", 1);
    w25kp_all(l, "ded", 1);
    w25kp_all(l, "bty", 1);
    w25kp_all(l, "bix", 1);
    w25kp_all(l, "eph", 1);
    w25kp_all(l, "epm", 1);
    w25kp_all(l, "ept", 1);
    w25kp_all(l, "epn", 1);
    w25kp_all(l, "epc", 1);
    w25kp_all(l, "epb", 1);
    w25kp_all(l, "epe", 1);
    w25kp_all(l, "epx", 1);
    w25kp_all(l, "epz", 1);
    w25kp_all(l, "cnt", 1);
    w25_ln_str(l, " ok=1");
    w25_ln_flush(l);

    /* The persona has nothing else to do -- park so the
     * carrier can finish the wire read and tear down. */
    w25kp_park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry passes the stack pointer to w25_entry and sets
 * call-site parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "movq %%rsp, %%rdi\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_entry\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
