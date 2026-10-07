/* w25-rseq-init -- the guest-side rseq(2) driver for the
 * w25-rseq lane. Runs as /init inside the packed cpio (the
 * w25 family precedent: a tiny static -nostdlib persona, no
 * busybox). rseq (syscall nr 334) is never called anywhere in
 * the corpus -- the membarrier lane measured the door's
 * membarrier side but nothing ever registered a restartable
 * sequence, so the whole contract sat unmeasured: the refusal
 * taxonomy (bad ptr/len/flags doors, unregister-before-
 * register), the registration state machine (register ->
 * EBUSY/EINVAL/EPERM double-door shapes -> unregister -> the
 * kernel's cpu_id reset -> re-register), the sig-as-cookie
 * semantics (the register path stores sig VERBATIM -- a
 * wrong-sig register still returns 0 and the unregister door
 * demands the stored cookie, not the ABI constant), the
 * kernel's field writeback (cpu_id/cpu_id_start read back
 * against sched_getcpu), and the fork-inherit semantics
 * (rseq_fork copies the registration on a plain fork -- the
 * child holds a real registration on its COW copy; CLONE_VM
 * would NULL it instead). The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   nul   rseq(NULL, 32, 0, SIG) -> 0 ON THIS GUEST: NULL
 *         is 32-aligned and access_ok is a range-only check
 *         (0+32 < TASK_SIZE), so the NULL area REGISTERS
 *         inertly -- current->rseq stays NULL and the
 *         deferred cpu writeback faults into a SIGSEGV the
 *         pid-1 init swallows. The 6.8.0-1061-aws host
 *         probes -EFAULT for the same call (its patched
 *         tree faults synchronously) -- the guest's 6.6.14
 *         verdict is the measured truth here; both are
 *         recorded in host-probe.log.
 *   lnl   rseq(&area, 16, 0, SIG) -> -EINVAL: len < ORIG
 *         size 32 is rejected before alignment is even read.
 *   flf   rseq(&area, 32, 0x10, SIG) -> -EINVAL: a non-
 *         unregister flag bit falls to `unlikely(flags)`.
 *   unb   rseq(&area, 32, UNREG, SIG) -> -EINVAL: unregister
 *         with current->rseq NULL refuses.
 *   bsg   rseq(&area, 32, 0, 0xdeadbeef) -> 0: sig is stored
 *         verbatim as a cookie -- the register path never
 *         compares it to 0x53053053.
 *   ubd   rseq(&area, 32, UNREG, 0xdeadbeef) -> 0: the
 *         unregister door demands the STORED cookie; rst=
 *         reads the kernel's cpu_id reset (-1).
 *   reg   rseq(&area, 32, 0, SIG) -> 0: the clean register.
 *   cpu   field readback: st=cpu_id_start cp=cpu_id nid=
 *         node_id cid=mm_cid against gc=getcpu() -- the
 *         kernel wrote st==cp==gc (>=0) before user space
 *         resumed.
 *   dbs   rseq(&area, 32, 0, SIG) -> -EBUSY: same ptr, same
 *         len, same sig is the already-registered refusal.
 *   dbd   rseq(&area2, 32, 0, SIG) -> -EINVAL: a different
 *         ptr mismatches current->rseq.
 *   usg   rseq(&area, 32, UNREG, 0xdeadbeef) -> -EPERM: the
 *         unregister sig check's errno -- the rseq(2) man
 *         page documents EPERM verbatim for this door.
 *   unr   rseq(&area, 32, UNREG, SIG) -> 0; rst= reads the
 *         kernel's cpu_id reset to -1 (UNINITIALIZED).
 *   uag   rseq(&area, 32, UNREG, SIG) -> -EINVAL: cleared.
 *   rrg   rseq(&area, 32, 0, SIG) -> 0: clean re-register;
 *         cp= is live again.
 *   frk   fork-inherit: inh= the child's inherited cpu_id
 *         bytes, un= the child's own unregister rc, g64= the
 *         child's re-register with len 64 (the flexible-len
 *         door: len!=32 is legal when aligned and >=
 *         offsetof(end)=28), pk= the parent's post-join
 *         same-ptr re-register -- -EBUSY proves the child's
 *         unregister never touched the parent's state.
 *   cls   teardown: the final unregister -> 0.
 *   cnt   the leg ledger: rq= parent rseq calls, crq= child
 *         rseq calls, ch= children created.
 *   all   aggregate; park.
 *
 * The honest bound: every wire rc is the syscall's own
 * return plus state the persona read back itself (the
 * cpu_id reset to -1 after unregister is the kernel's
 * write, observed on the persona's own page). Any failure
 * to mint a stage's own verdict emits `w25rq fail <stage>`
 * verbatim and parks -- `fail` sits between the prefix and
 * the stage name so no census needle can alias it (zero
 * exclusion guards by construction). Wire order is the
 * causal order (the unregister-before-register refusal
 * precedes the first register because registration is the
 * state the refusal exists against):
 *
 *   ini < nul < lnl < flf < unb < bsg < ubd < reg < cpu
 *   < dbs < dbd < usg < unr < uag < rrg < frk < cls < cnt < all
 *
 * Every rc verdict was host-probed on 6.8.0-1061-aws under
 * sudo unshare --fork --pid --mount-proc BEFORE the guest
 * run with a -nostdlib probe (kernel/logs/w25-rseq/
 * host-probe.log) -- a libc-linked probe inherits glibc's
 * startup rseq registration and every register-path door
 * answers off the already-registered branch instead. The
 * dispatch was re-verified against kernel/rseq.c on both
 * sides of the staging pair (6.8.0-1061-aws host and the
 * Alpine 6.6.14-0-virt payload: same flexible-len form on
 * the measured guest -- len==32 needs 32-align; len!=32
 * needs only __alignof__(*rseq)=8 alignment AND len >=
 * offsetof(end)=28 (the Ubuntu host tree probes stricter:
 * 32-align for len!=32 too -- a third kernel-tree
 * divergence); sig stored verbatim; unregister resets
 * cpu_id to -1; rseq_fork copies on a plain fork, NULLs
 * under CLONE_VM, execve clears). CONFIG_RSEQ is
 * `config RSEQ bool "Enable rseq() system call" if EXPERT;
 * default y` under x86's HAVE_RSEQ, with COND_SYSCALL(rseq)
 * the -ENOSYS fallback when n -- the door can be compiled
 * out; the wire's reg rc=0 proves it enabled in THIS build.
 *
 * Single-writer COM1 discipline: the forked child writes
 * only its pipe (three longs) and sys_exit()s -- every mark
 * emits from the main flow after its own rc check.
 * -nostdlib static binary -- the radix-12 payload budget
 * rules glibc statics out, same as the rest of the w25
 * family, and it is also load-bearing for correctness: a
 * libc-linked persona would arrive pre-registered by glibc
 * and never see the unregistered first-call branch.
 */
#include "w25-rseq-uart.h"

/* The registration arenas -- static so both are zero-filled
 * and 32-byte aligned by the linker. area2 exists only for
 * the different-ptr EINVAL door. */
static struct w25rq_rseq w25rq_area;
static struct w25rq_rseq w25rq_area2;

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits
 * between the prefix and the stage name so the census
 * needles can never alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25rq fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. */
static void hush(struct w25_ln *ln)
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

void w25_main(void)
{
    static struct w25_ln ln;
    long r;
    unsigned int gc_cpu = 0, gc_node = 0;
    int pfd[2];
    long pid, out[3];
    int wst = 0;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_nul, v_lnl, v_flf, v_unb, v_bsg, v_ubd;
    int v_reg, v_cpu, v_dbs, v_dbd, v_usg, v_unr, v_uag;
    int v_rrg, v_frk, v_cls, v_cnt;
    unsigned long n_rq = 0, n_crq = 0, ch = 0;
    long inh = -2, un_rc = -2, g64_rc = -2, pk_rc = -2;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* nul -- NULL ptr, len 32: on this 6.6.14 guest NULL
     * REGISTERS inertly -- the align gate passes (0 % 32),
     * access_ok is a range check that 0+32 clears, and the
     * call stores current->rseq=NULL (a no-op vs the never-
     * registered state, so the chain below runs
     * unperturbed). The 6.8 host patched tree faults at
     * syscall time (-14); the assert holds the GUEST-
     * probed 0, the divergence is on the wire. */
    r = w25rq_rseq((void *)0, 32, 0, W25RQ_SIG);
    n_rq++;
    v_nul = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq nul rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_nul);
    w25_ln_flush(&ln);
    if (!v_nul)
        fail(&ln, "nul");

    /* lnl -- len 16: below ORIG_RSEQ_SIZE the dispatch
     * refuses before alignment is even consulted ->
     * -EINVAL. (The len door's other half -- len 64
     * REGISTERS -- is measured in the fork stage where a
     * registration cannot perturb the parent's chain.) */
    r = w25rq_rseq(&w25rq_area, 16, 0, W25RQ_SIG);
    n_rq++;
    v_lnl = (r == -W25RQ_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq lnl rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_lnl);
    w25_ln_flush(&ln);
    if (!v_lnl)
        fail(&ln, "lnl");

    /* flf -- a non-unregister flag bit (0x10): the
     * `unlikely(flags)` gate -> -EINVAL. */
    r = w25rq_rseq(&w25rq_area, 32, 0x10, W25RQ_SIG);
    n_rq++;
    v_flf = (r == -W25RQ_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq flf rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_flf);
    w25_ln_flush(&ln);
    if (!v_flf)
        fail(&ln, "flf");

    /* unb -- unregister before any register: current->rseq
     * is NULL -> -EINVAL. */
    r = w25rq_rseq(&w25rq_area, 32, W25RQ_FLAG_UNREGISTER,
                   W25RQ_SIG);
    n_rq++;
    v_unb = (r == -W25RQ_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq unb rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unb);
    w25_ln_flush(&ln);
    if (!v_unb)
        fail(&ln, "unb");

    /* bsg -- register with a WRONG sig: the register path
     * stores sig verbatim as the unregister cookie and
     * never compares it to RSEQ_SIG -> 0. The task is now
     * registered under 0xdeadbeef. */
    r = w25rq_rseq(&w25rq_area, 32, 0, 0xdeadbeefUL);
    n_rq++;
    v_bsg = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq bsg rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_bsg);
    w25_ln_flush(&ln);
    if (!v_bsg)
        fail(&ln, "bsg");

    /* ubd -- unregister under the stored cookie: the sig
     * check compares current->rseq_sig to the presented
     * sig, and the stored sig IS 0xdeadbeef -> 0. rst=
     * reads the kernel's cpu_id reset (-1 = UNINITIALIZED)
     * the unregister left behind on this page. */
    r = w25rq_rseq(&w25rq_area, 32, W25RQ_FLAG_UNREGISTER,
                   0xdeadbeefUL);
    n_rq++;
    v_ubd = (r == 0 &&
             (int)w25rq_area.cpu_id == (int)W25RQ_CPU_ID_RESET);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq ubd rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " rst=");
    w25rq_i64(&ln, (long)(int)w25rq_area.cpu_id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ubd);
    w25_ln_flush(&ln);
    if (!v_ubd)
        fail(&ln, "ubd");

    /* reg -- the clean register on the real 32-byte uapi
     * struct. sizeof/offset asserts live at build time in
     * the header. Sentinel the two cpu fields first so the
     * `cpu` stage's readback can only be the kernel's write
     * (the ubd unregister left cpu_id at -1; 0xdeadbeef is
     * a value no writeback path ever produces). */
    w25rq_area.cpu_id_start = 0xdeadbeefU;
    w25rq_area.cpu_id = 0xdeadbeefU;
    r = w25rq_rseq(&w25rq_area, 32, 0, W25RQ_SIG);
    n_rq++;
    v_reg = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq reg rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_reg);
    w25_ln_flush(&ln);
    if (!v_reg)
        fail(&ln, "reg");

    /* cpu -- the kernel's field writeback: cpu_id_start
     * and cpu_id hold the current cpu by the time user
     * space resumes; gc= is the sched_getcpu contrast
     * (getcpu's third arg is `unused` -- the kernel
     * ignores it outright). nid=/cid= are
     * reported verbatim -- the kernel's node_id/mm_cid
     * writes ride the same notify-resume path but their
     * values are mm/topology state, not asserted. */
    w25rq_getcpu(&gc_cpu, &gc_node);
    v_cpu = ((int)w25rq_area.cpu_id >= 0 &&
             w25rq_area.cpu_id == w25rq_area.cpu_id_start &&
             w25rq_area.cpu_id == gc_cpu);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq cpu st=");
    w25_ln_u32(&ln, (unsigned long)w25rq_area.cpu_id_start);
    w25_ln_str(&ln, " cp=");
    w25_ln_u32(&ln, (unsigned long)w25rq_area.cpu_id);
    w25_ln_str(&ln, " nid=");
    w25_ln_u32(&ln, (unsigned long)w25rq_area.node_id);
    w25_ln_str(&ln, " cid=");
    w25_ln_u32(&ln, (unsigned long)w25rq_area.mm_cid);
    w25_ln_str(&ln, " gc=");
    w25_ln_u32(&ln, (unsigned long)gc_cpu);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cpu);
    w25_ln_flush(&ln);
    if (!v_cpu)
        fail(&ln, "cpu");

    /* dbs -- same ptr, same len, same sig: the already-
     * registered door -> -EBUSY. */
    r = w25rq_rseq(&w25rq_area, 32, 0, W25RQ_SIG);
    n_rq++;
    v_dbs = (r == -W25RQ_EBUSY);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq dbs rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dbs);
    w25_ln_flush(&ln);
    if (!v_dbs)
        fail(&ln, "dbs");

    /* dbd -- a DIFFERENT ptr at the same len+sig: ptr
     * mismatch against current->rseq -> -EINVAL. */
    r = w25rq_rseq(&w25rq_area2, 32, 0, W25RQ_SIG);
    n_rq++;
    v_dbd = (r == -W25RQ_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq dbd rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_dbd);
    w25_ln_flush(&ln);
    if (!v_dbd)
        fail(&ln, "dbd");

    /* usg -- unregister with the wrong sig while
     * registered: the sig check answers -EPERM -- the errno
     * the rseq(2) man page lists verbatim for this door
     * (EPERM also fires undocumented on the
     * already-registered wrong-sig re-register door). */
    r = w25rq_rseq(&w25rq_area, 32, W25RQ_FLAG_UNREGISTER,
                   0xdeadbeefUL);
    n_rq++;
    v_usg = (r == -W25RQ_EPERM);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq usg rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_usg);
    w25_ln_flush(&ln);
    if (!v_usg)
        fail(&ln, "usg");

    /* unr -- the clean unregister: rc 0 and the kernel
     * resets cpu_id to -1 on this page. */
    r = w25rq_rseq(&w25rq_area, 32, W25RQ_FLAG_UNREGISTER,
                   W25RQ_SIG);
    n_rq++;
    v_unr = (r == 0 &&
             (int)w25rq_area.cpu_id == (int)W25RQ_CPU_ID_RESET);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq unr rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " rst=");
    w25rq_i64(&ln, (long)(int)w25rq_area.cpu_id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_unr);
    w25_ln_flush(&ln);
    if (!v_unr)
        fail(&ln, "unr");

    /* uag -- unregister again: current->rseq cleared ->
     * -EINVAL. */
    r = w25rq_rseq(&w25rq_area, 32, W25RQ_FLAG_UNREGISTER,
                   W25RQ_SIG);
    n_rq++;
    v_uag = (r == -W25RQ_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq uag rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_uag);
    w25_ln_flush(&ln);
    if (!v_uag)
        fail(&ln, "uag");

    /* rrg -- re-register after a clean unregister: back
     * through the fresh-register path -> 0; cp= shows the
     * kernel's writeback live again. */
    r = w25rq_rseq(&w25rq_area, 32, 0, W25RQ_SIG);
    n_rq++;
    v_rrg = (r == 0 && (int)w25rq_area.cpu_id >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq rrg rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " cp=");
    w25_ln_u32(&ln, (unsigned long)w25rq_area.cpu_id);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rrg);
    w25_ln_flush(&ln);
    if (!v_rrg)
        fail(&ln, "rrg");

    /* frk -- the fork-inherit door: rseq_fork copies
     * current->rseq/len/sig to the child on a plain fork,
     * so the child arrives REGISTERED with a COW copy of
     * this page (its inherited cpu_id bytes intact), can
     * unregister itself, and can re-register -- including
     * with len 64, the flexible-len door (len!=32 is legal
     * when 32-aligned and >= offsetof(end)=28). pk= is the
     * parent's post-join same-ptr re-register: -EBUSY
     * proves the child's unregister only cleared the
     * child's task state. The child writes three longs to
     * a pipe and exits -- it never touches COM1. */
    if (w25_pipe(pfd) == 0) {
        pid = w25_fork();
        if (pid == 0) {
            long outv[3];
            w25_close(pfd[0]);
            outv[0] = (long)w25rq_area.cpu_id;
            outv[1] = w25rq_rseq(&w25rq_area, 32,
                                 W25RQ_FLAG_UNREGISTER,
                                 W25RQ_SIG);
            outv[2] = w25rq_rseq(&w25rq_area, 64, 0,
                                 W25RQ_SIG);
            w25_write(pfd[1], (const char *)outv,
                      sizeof(outv));
            w25_exit_group(0);
        }
        ch = 1;
        w25_close(pfd[1]);
        if (pid > 0 && w25_read(pfd[0], (char *)out,
                                sizeof(out)) == (long)sizeof(out)) {
            inh = out[0];
            un_rc = out[1];
            g64_rc = out[2];
            n_crq = 2;
        }
        w25_close(pfd[0]);
        if (pid > 0)
            w25_wait4(pid, &wst, 0);
    }
    pk_rc = w25rq_rseq(&w25rq_area, 32, 0, W25RQ_SIG);
    n_rq++;
    v_frk = (ch == 1 && inh >= 0 && un_rc == 0 &&
             g64_rc == 0 && pk_rc == -W25RQ_EBUSY);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq frk inh=");
    w25rq_i64(&ln, inh);
    w25_ln_str(&ln, " un=");
    w25rq_i64(&ln, un_rc);
    w25_ln_str(&ln, " g64=");
    w25rq_i64(&ln, g64_rc);
    w25_ln_str(&ln, " pk=");
    w25rq_i64(&ln, pk_rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_frk);
    w25_ln_flush(&ln);
    if (!v_frk)
        fail(&ln, "frk");

    /* cls -- teardown: the final unregister clears the
     * persona's registration before the ledger print. */
    r = w25rq_rseq(&w25rq_area, 32, W25RQ_FLAG_UNREGISTER,
                   W25RQ_SIG);
    n_rq++;
    v_cls = (r == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq cls rc=");
    w25rq_i64(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the leg ledger: every rseq call the parent
     * issued (fixed doors plus the post-join EBUSY probe
     * and the teardown), the child's two calls reported
     * over the pipe, and the forked child itself. */
    v_cnt = (n_rq == 15 && n_crq == 2 && ch == 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25rq cnt rq=");
    w25_ln_u32(&ln, n_rq);
    w25_ln_str(&ln, " crq=");
    w25_ln_u32(&ln, n_crq);
    w25_ln_str(&ln, " ch=");
    w25_ln_u32(&ln, ch);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate re-print of every per-stage
     * verdict, then park. */
    w25_ln_str(&ln, "veridian-ldd guest: w25rq all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " nul=");
    w25_ln_u32(&ln, (unsigned long)v_nul);
    w25_ln_str(&ln, " lnl=");
    w25_ln_u32(&ln, (unsigned long)v_lnl);
    w25_ln_str(&ln, " flf=");
    w25_ln_u32(&ln, (unsigned long)v_flf);
    w25_ln_str(&ln, " unb=");
    w25_ln_u32(&ln, (unsigned long)v_unb);
    w25_ln_str(&ln, " bsg=");
    w25_ln_u32(&ln, (unsigned long)v_bsg);
    w25_ln_str(&ln, " ubd=");
    w25_ln_u32(&ln, (unsigned long)v_ubd);
    w25_ln_str(&ln, " reg=");
    w25_ln_u32(&ln, (unsigned long)v_reg);
    w25_ln_str(&ln, " cpu=");
    w25_ln_u32(&ln, (unsigned long)v_cpu);
    w25_ln_str(&ln, " dbs=");
    w25_ln_u32(&ln, (unsigned long)v_dbs);
    w25_ln_str(&ln, " dbd=");
    w25_ln_u32(&ln, (unsigned long)v_dbd);
    w25_ln_str(&ln, " usg=");
    w25_ln_u32(&ln, (unsigned long)v_usg);
    w25_ln_str(&ln, " unr=");
    w25_ln_u32(&ln, (unsigned long)v_unr);
    w25_ln_str(&ln, " uag=");
    w25_ln_u32(&ln, (unsigned long)v_uag);
    w25_ln_str(&ln, " rrg=");
    w25_ln_u32(&ln, (unsigned long)v_rrg);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)v_frk);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, 1);
    w25_ln_flush(&ln);

    park();
}

/* _start: /init entry -- the kernel jumps here with no libc. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
