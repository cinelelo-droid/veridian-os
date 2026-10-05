/* veridian-ldd w25-seccomp -- first seccomp-BPF path end-to-end
 * in the guest.
 *
 * A pid-1 persona over the w25-proc-uart.h raw-syscall door plus
 * the lane-local w25-seccomp-uart.h ABI (the seccomp/sigaction
 * layouts + cBPF encodings the frozen shared door does not
 * declare). Stage legs, in wire order:
 *
 *   ini   /init banner (pid=1 ppid=0).
 *   nnp   prctl(PR_SET_NO_NEW_PRIVS,1) rc=0 -- arms the privilege
 *         gate every unprivileged filter install needs.
 *   flt   seccomp(SECCOMP_SET_MODE_FILTER,0,&progA) rc=0 -- the
 *         nr-317 door installs cBPF program A: getppid (110) ->
 *         SECCOMP_RET_ERRNO|EPERM, all else SECCOMP_RET_ALLOW.
 *   epm   the enforcement verdict: getppid() -> -EPERM (-1)
 *         verbatim. The refusal lands in the syscall rc, never
 *         in a signal -- filter A's verdict IS the evidence.
 *   alw   getpid() -> 1 verbatim: a non-filtered nr under the
 *         same loaded program returns normally (the filter is
 *         per-nr, not blanket).
 *   kil   SECCOMP_RET_KILL_PROCESS/SIGSYS: a silent child
 *         installs program K (geteuid 107 ->
 *         SECCOMP_RET_KILL_PROCESS) through the prctl door
 *         -- NNP rides fork, so the install is legal --
 *         then calls geteuid and the whole process is killed
 *         outright; the parent wait4 reaps it and prints the
 *         status verbatim (the kernel reports SIGSYS=31,
 *         WIFSIGNALED; on this guest the coredump bit stays
 *         clear -- the wire carries st=0x1f crd=0).
 *   sig   rt_sigaction(31) installs an SA_SIGINFO|SA_RESTORER
 *         handler on the kernel-layout struct {handler, flags,
 *         restorer, mask} -- NOT glibc's mask-first layout;
 *         without SA_RESTORER + a rt_sigreturn (nr 15) trampoline
 *         the trapped SIGSYS cannot return and the proof dies.
 *   fl2   the SECOND filter leg through the classic door:
 *         prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &progB)
 *         rc=0 -- program B: getuid (102) -> SECCOMP_RET_TRAP.
 *   trp   getuid() -> SECCOMP_RET_TRAP: the kernel rolls the
 *         syscall back and force-delivers SIGSYS; the handler
 *         decodes the siginfo frame in-process -- si_code=1
 *         (SYS_SECCOMP), si_syscall=102, si_arch=0xc000003e
 *         (AUDIT_ARCH_X86_64), si_call_addr=the trapping rip --
 *         and rt_sigreturn resumes the instruction stream.
 *         The guest's verbatim post-trap rc is the syscall nr
 *         itself (102): TRAP is a rollback verdict, not an
 *         execution, so the register still holds the nr.
 *   ivm   the refusal bound: seccomp(255,0,NULL) -- 255 is not
 *         a real operation/mode -> -EINVAL (-22) verbatim.
 *   bad   a cBPF program whose JA jumps out of range -> the
 *         kernel's true refusal errno verbatim (never
 *         fabricated): bpf_prog_create's classic-BPF checker
 *         rejects it.
 *   all   the aggregate verdict line -- every field derived
 *         from the recorded stage verdicts, never a literal.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25sc <stage>` mark is emitted only after the
 * stage's rc check passed; a failed stage emits
 * `w25sc fail <stage>` instead -- the fail marks carry the
 * observed rc/fields but structurally cannot alias a stage
 * needle, so an abort can never post census=1 and no dead
 * guard exclusions exist.
 *
 * Prefix note: `w25sc` is shared with the w25-sysv-shm child
 * persona (`w25sc cat/chk/wr/cdt`). The stage tokens are
 * disjoint -- `w25sc <stage> ` needles cannot alias a
 * sysv-shm mark or a fail mark -- so the share is a disclosed
 * namespace overlap, not a needle collision (the F-W25SP-REV-4
 * class: disclosed in the lane doc + sidecar + pin).
 *
 * Single-writer COM1: the parent emits every `w25sc` mark;
 * the kill child is silent (COM1 is the parent's single
 * writer channel while it sits in wait4).
 *
 *   ini < nnp < flt < epm < alw < kil < sig < fl2 < trp
 *     < ivm < bad < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-acct/w25-posix-timer.
 */
#include "w25-seccomp-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first counted
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25nz` prefix so a garbled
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25nz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25nz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25nz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EPERM/-EINVAL
 * refusal bounds ARE the evidence, so they print verbatim. */
static void sc_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Emit one counted stage mark (ok != 0) or its `fail` sibling
 * (ok == 0). The `fail` token sits between the prefix and the
 * stage name so a fail line can never alias a stage needle. */
static void sc_emit(struct w25_ln *ln, const char *stage, int ok)
{
    w25_ln_str(ln, "veridian-ldd guest: w25sc ");
    if (!ok)
        w25_ln_str(ln, "fail ");
    w25_ln_str(ln, stage);
}

/* --- the SIGSYS record the TRAP handler fills ---------------
 * Memory-only inside the handler (the w25-posix-timer lesson):
 * the trapped frame's siginfo fields are copied to globals and
 * the persona prints them after rt_sigreturn resumes the main
 * line -- no syscalls run inside the handler. */
static struct w25_sigsys_rec w25_sig;

static void w25_sigsys_hdl(int sig, void *info, void *ucontext)
{
    unsigned char *si = (unsigned char *)info;

    (void)sig;
    (void)ucontext;
    w25_sig.hits++;
    w25_sig.code    = *(int *)(si + W25_SI_OFF_CODE);
    w25_sig.addr_lo = *(unsigned int *)(si + W25_SI_OFF_ADDR);
    w25_sig.addr_hi = *(unsigned int *)(si + W25_SI_OFF_ADDR + 4);
    w25_sig.nr      = *(int *)(si + W25_SI_OFF_NR);
    w25_sig.arch    = *(unsigned int *)(si + W25_SI_OFF_ARCH);
}

/* SA_RESTORER trampoline: the kernel's rt_sigaction layout names
 * this as the return address; it must invoke rt_sigreturn
 * (nr 15) so the kernel restores the interrupted frame. */
__attribute__((naked)) static void w25_sigsys_restorer(void)
{
    __asm__ volatile(
        "movq $15, %%rax\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}

/* --- the cBPF programs ----------------------------------------
 * Each is {LD nr; JEQ <nr> jt=1 jf=0; RET ALLOW; RET <verdict>}:
 * load seccomp_data.nr (offset 0), compare against the test nr,
 * on match skip ONE insn to the verdict; the fall-through is
 * ALLOW (jt=1/jf=0 -- jt=0/jf=1 would invert the filter and
 * filter everything else). Program A rides the seccomp() door,
 * program K the child's prctl door, program B the parent's
 * prctl door; bad_prog is a JA that jumps past its own end so
 * bpf_prog_create's checker refuses it. */
static struct w25_sock_filter w25_prog_errno[] = {
    { W25_BPF_LD_W_ABS,  0, 0, W25_SECCOMP_DATA_NR_OFF },
    { W25_BPF_JMP_JEQ_K, 1, 0, W25_SYS_getppid },
    { W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_ALLOW },
    { W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_ERRNO_EPERM },
};
static struct w25_sock_filter w25_prog_kill[] = {
    { W25_BPF_LD_W_ABS,  0, 0, W25_SECCOMP_DATA_NR_OFF },
    { W25_BPF_JMP_JEQ_K, 1, 0, W25_SYS_geteuid },
    { W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_ALLOW },
    { W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_KILL_PROCESS },
};
static struct w25_sock_filter w25_prog_trap[] = {
    { W25_BPF_LD_W_ABS,  0, 0, W25_SECCOMP_DATA_NR_OFF },
    { W25_BPF_JMP_JEQ_K, 1, 0, W25_SYS_getuid },
    { W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_ALLOW },
    { W25_BPF_RET_K,     0, 0, W25_SECCOMP_RET_TRAP },
};
static struct w25_sock_filter w25_prog_bad[] = {
    { W25_BPF_JMP_JA, 0, 0, 5 },
};

static struct w25_sock_fprog w25_fp_errno = {
    4, w25_prog_errno
};
static struct w25_sock_fprog w25_fp_kill = {
    4, w25_prog_kill
};
static struct w25_sock_fprog w25_fp_trap = {
    4, w25_prog_trap
};
static struct w25_sock_fprog w25_fp_bad = {
    1, w25_prog_bad
};

/* The kill child: inherits NNP + programs A and B-less state
 * (it forks before fl2 lands), stacks program K through the
 * prctl door, then calls the filtered nr. SECCOMP_RET_KILL_
 * PROCESS is an unconditional kill -- no handler runs, no rc
 * returns; the parent reads the verdict from wait4. Silent:
 * COM1 is the parent's single writer channel. */
static void kill_child(void)
{
    w25_prctl(W25_PR_SET_SECCOMP, W25_SECCOMP_MODE_FILTER,
              (long)&w25_fp_kill, 0, 0);
    w25_geteuid();
    w25_exit_group(99); /* only reached if the kill fails */
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_kernel_sigaction sa;
    long rc, c;
    int st = 0;
    int nnp_ok, flt_ok, epm_ok, alw_ok, kil_ok, sig_ok;
    int fl2_ok, trp_ok, ivm_ok, bad_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini: the pid-1 stamp -------------------------------- */
    w25_ln_str(&ln, "veridian-ldd guest: w25sc ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- nnp: no_new_privs, the privilege gate for unprivileged
     *     filter installs ------------------------------- */
    rc = w25_prctl(W25_PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
    nnp_ok = rc == 0;
    sc_emit(&ln, "nnp", nnp_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (nnp_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!nnp_ok)
        park(); /* the honest bound: no NNP, no filter path */

    /* --- flt: the nr-317 door installs program A --------------
     * getppid (110) -> ERRNO|EPERM; everything else -> ALLOW. */
    rc = w25_seccomp(W25_SECCOMP_SET_MODE_FILTER, 0, &w25_fp_errno);
    flt_ok = rc == 0;
    sc_emit(&ln, "flt", flt_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (flt_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!flt_ok)
        park(); /* the honest bound: the door refused */

    /* --- epm: the enforcement verdict -------------------------
     * getppid is filtered: the kernel rolls the syscall back
     * and reports -EPERM in the rc -- the ERRNO verdict lands
     * in the return slot, no signal, no side channel. */
    rc = w25_getppid();
    epm_ok = rc == -W25_EPERM;
    sc_emit(&ln, "epm", epm_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (epm_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!epm_ok)
        park(); /* recorded, not claimed */

    /* --- alw: a non-filtered nr under the loaded program ------
     * getpid (39) matches no JEQ -> ALLOW -> returns pid 1
     * verbatim. Proves the filter is per-nr, not blanket. */
    rc = w25_getpid();
    alw_ok = rc == 1;
    sc_emit(&ln, "alw", alw_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (alw_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!alw_ok)
        park();

    /* --- kil: SECCOMP_RET_KILL_PROCESS/SIGSYS -----------------
     * the child inherits NNP + program A, stacks program K
     * (geteuid -> KILL_PROCESS) via prctl, and is killed
     * outright on the geteuid call; the parent's wait4 reads
     * the verdict: WIFSIGNALED, termsig == SIGSYS. */
    c = w25_fork();
    if (c < 0) {
        sc_emit(&ln, "frk", 0);
        w25_ln_str(&ln, " rc=");
        sc_ln_long(&ln, c);
        w25_ln_flush(&ln);
        park();
    }
    if (c == 0)
        kill_child();
    rc = w25_wait4(c, &st, 0);
    kil_ok = rc == c && (st & 0x7f) == W25_SIGSYS;
    sc_emit(&ln, "kil", kil_ok);
    w25_ln_str(&ln, " st=");
    w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
    w25_ln_str(&ln, " wif=");
    w25_ln_u32(&ln, (st & 0x7f) != 0 && (st & 0x7f) != 0x7f);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)(st & 0x7f));
    w25_ln_str(&ln, " crd=");
    w25_ln_u32(&ln, (unsigned long)((st >> 7) & 1));
    if (kil_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!kil_ok)
        park();

    /* --- sig: SA_SIGINFO|SA_RESTORER handler on SIGSYS --------
     * kernel-layout sigaction {handler, flags, restorer, mask},
     * sigsetsize 8 -- a glibc-shape struct would hand the
     * kernel flags=0/restorer=NULL and the trap would kill. */
    sa.handler  = w25_sigsys_hdl;
    sa.flags    = W25_SA_SIGINFO | W25_SA_RESTORER;
    sa.restorer = w25_sigsys_restorer;
    sa.mask     = 0;
    rc = w25_rt_sigaction(W25_SIGSYS, &sa, (void *)0, 8);
    sig_ok = rc == 0;
    sc_emit(&ln, "sig", sig_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (sig_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!sig_ok)
        park();

    /* --- fl2: the second filter leg through the classic door --
     * prctl(PR_SET_SECCOMP, MODE_FILTER, &progB) stacks program
     * B (getuid -> TRAP) on top of A. */
    rc = w25_prctl(W25_PR_SET_SECCOMP, W25_SECCOMP_MODE_FILTER,
                   (long)&w25_fp_trap, 0, 0);
    fl2_ok = rc == 0;
    sc_emit(&ln, "fl2", fl2_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (fl2_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!fl2_ok)
        park();

    /* --- trp: SECCOMP_RET_TRAP + siginfo decode ---------------
     * getuid traps: the kernel rolls the syscall back,
     * force-delivers SIGSYS, the handler records si_code/
     * si_syscall/si_arch/si_call_addr, rt_sigreturn resumes.
     * The post-trap rc prints verbatim -- TRAP is a rollback
     * verdict, so rax still holds the nr (102). */
    rc = w25_getuid();
    trp_ok = w25_sig.hits == 1 && w25_sig.code == W25_SYS_SECCOMP_CODE
             && w25_sig.nr == W25_SYS_getuid
             && w25_sig.arch == W25_AUDIT_ARCH_X86_64;
    sc_emit(&ln, "trp", trp_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    w25_ln_str(&ln, " hit=");
    w25_ln_u32(&ln, (unsigned long)w25_sig.hits);
    w25_ln_str(&ln, " cd=");
    w25_ln_u32(&ln, (unsigned long)w25_sig.code);
    w25_ln_str(&ln, " nr=");
    w25_ln_u32(&ln, (unsigned long)w25_sig.nr);
    w25_ln_str(&ln, " ar=");
    w25_ln_hex8(&ln, (unsigned long)w25_sig.arch);
    w25_ln_str(&ln, " ad=");
    w25_ln_hex8(&ln, (unsigned long)w25_sig.addr_hi);
    w25_ln_hex8(&ln, (unsigned long)w25_sig.addr_lo);
    if (trp_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!trp_ok)
        park();

    /* --- ivm: the invalid-mode refusal bound ------------------
     * seccomp(255, 0, NULL): 255 names no real operation --
     * the kernel refuses -EINVAL verbatim. */
    rc = w25_seccomp(255, 0, (void *)0);
    ivm_ok = rc == -W25_EINVAL;
    sc_emit(&ln, "ivm", ivm_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (ivm_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!ivm_ok)
        park(); /* whatever the kernel said rides the wire */

    /* --- bad: the bad-insn refusal bound ----------------------
     * a JA out of the program's own range: bpf_prog_create's
     * classic checker refuses -- the kernel's true errno
     * prints verbatim, whatever it is. */
    rc = w25_seccomp(W25_SECCOMP_SET_MODE_FILTER, 0, &w25_fp_bad);
    bad_ok = rc < 0;
    sc_emit(&ln, "bad", bad_ok);
    w25_ln_str(&ln, " rc=");
    sc_ln_long(&ln, rc);
    if (bad_ok)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    if (!bad_ok)
        park(); /* an accepted bad program IS the finding */

    /* --- all: the aggregate ----------------------------------
     * every field derived from the recorded stage verdicts --
     * never a literal. */
    ok = nnp_ok && flt_ok && epm_ok && alw_ok && kil_ok && sig_ok
         && fl2_ok && trp_ok && ivm_ok && bad_ok;
    sc_emit(&ln, "all", ok);
    w25_ln_str(&ln, " nnp=");
    w25_ln_u32(&ln, (unsigned long)nnp_ok);
    w25_ln_str(&ln, " flt=");
    w25_ln_u32(&ln, (unsigned long)flt_ok);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)epm_ok);
    w25_ln_str(&ln, " alw=");
    w25_ln_u32(&ln, (unsigned long)alw_ok);
    w25_ln_str(&ln, " kil=");
    w25_ln_u32(&ln, (unsigned long)kil_ok);
    w25_ln_str(&ln, " sig=");
    w25_ln_u32(&ln, (unsigned long)sig_ok);
    w25_ln_str(&ln, " fl2=");
    w25_ln_u32(&ln, (unsigned long)fl2_ok);
    w25_ln_str(&ln, " trp=");
    w25_ln_u32(&ln, (unsigned long)trp_ok);
    w25_ln_str(&ln, " ivm=");
    w25_ln_u32(&ln, (unsigned long)ivm_ok);
    w25_ln_str(&ln, " bad=");
    w25_ln_u32(&ln, (unsigned long)bad_ok);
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
