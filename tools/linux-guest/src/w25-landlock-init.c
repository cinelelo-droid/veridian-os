/* w25-landlock-init -- the guest-side Landlock LSM self-
 * restriction end-to-end driver for the w25-landlock lane.
 * Runs as /init inside the packed cpio (the w25-proc/
 * w25-pidfd precedent: a tiny static persona, no busybox),
 * driving the guest kernel's Landlock door end to end for the
 * first time as a dedicated lane. Prior legs proved file
 * paths (w25-fileio-persist, w25-mount-fs) and the seccomp
 * syscall-filter door (w25-seccomp), but the LSM self-
 * restriction itself never ran: landlock_create_ruleset
 * (x86_64 nr 444), landlock_add_rule LANDLOCK_RULE_PATH_BENEATH
 * (nr 445), PR_SET_NO_NEW_PRIVS + landlock_restrict_self
 * (nr 446).
 *
 * The persona drives:
 *   abi probe: landlock_create_ruleset(NULL, 0,
 *     LANDLOCK_CREATE_RULESET_VERSION) reads the kernel ABI
 *     verbatim -- a kernel without CONFIG_SECURITY_LANDLOCK
 *     answers -ENOSYS and the lane bounds here honestly.
 *   cre: ruleset mint, handled_access_fs = the full fs mask
 *     the observed ABI knows (ABI1 0x1fff / +REFER ABI2
 *     0x3fff / +TRUNCATE ABI3 0x7fff / +IOCTL_DEV ABI4+
 *     0xffff), size 8 (the ABI-1 head field).
 *   rul: O_PATH("/llprobe") + add_rule PATH_BENEATH granting
 *     READ_FILE|READ_DIR|EXECUTE on the probe dir.
 *   inv: the -EINVAL refusal bounds -- create_ruleset with
 *     size 0 AND add_rule with an unknown rule type (99) both
 *     answer -EINVAL verbatim.
 *   epm: the no_new_privs refusal bound -- /init rides root
 *     with CAP_SYS_ADMIN (which bypasses the nnp gate), so a
 *     forked child setuid(65534)s first: its restrict_self
 *     answers -EPERM, returned verbatim as an errno byte on a
 *     pipe. The child NEVER emits on COM1.
 *   nnp + rst: prctl(PR_SET_NO_NEW_PRIVS, 1) rc 0, then
 *     landlock_restrict_self(rfd, 0) rc 0 -- the ruleset
 *     enforces from this call's return.
 *   rin: open("/llprobe/data.txt", O_RDONLY) + read -- inside
 *     the granted subtree, succeeds verbatim.
 *   rou: open("/dev/null", O_RDONLY) -- outside the subtree,
 *     the LSM's verdict -EACCES verbatim.
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25qz`
 * prefix. The persona emits parent-side ONLY -- the epm child
 * reports through its pipe byte, never the wire -- so wire
 * order IS causal order:
 *
 *   ini < cre < rul < inv < epm < nnp < rst < rin < rou < all
 *
 * A counted `w25ll <stage>` line emits only after the stage's
 * own rc check; structural aborts print `w25ll fail <stage>`
 * (the fail token sits BEFORE the stage tag, so a fail mark
 * can never alias a stage needle -- and the census arms
 * exclude it anyway). If the kernel build refuses the
 * Landlock door (-ENOSYS/-EOPNOTSUPP, or -EINVAL on the
 * version probe / ruleset mint), the persona prints the
 * refusal verbatim as `w25ll bnd rc=<neg>` and parks -- the
 * honest bound, never a fabricated pass.
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-pidfd.
 */
#include "w25-landlock-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25qz` prefix so a garbled byte can never
 * bend the leg's per-stage census. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25qz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25qz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25qz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25qz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EPERM / -EACCES /
 * -EINVAL returns ARE the evidence, so they print verbatim. */
static void ll_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* A Landlock-door refusal is the honest bound: print the verbatim
 * rc under the `bnd` mark and park -- the lane records the
 * refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25ll bnd rc=");
    ll_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

/* The refusal classes the lane treats as the honest bound:
 * -ENOSYS (no Landlock syscall / LSM off), -EOPNOTSUPP, and
 * -EINVAL at the abi-probe or mint doors (unsupported abi class).
 * -EINVAL at the `inv` stage is a DIFFERENT door -- the deliberate
 * refusal bound, counted on its own stage. */
static int w25ll_refused(long rc)
{
    return rc == -W25_ENOSYS || rc == -W25_EOPNOTSUPP ||
           rc == -W25_EINVAL;
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_ll_ruleset_attr rattr;
    struct w25_ll_path_beneath_attr pattr;
    int pipes[2];
    int st;
    long kid, w;
    long rfd, abi, rc, pfd, r1, r2, r3;
    long nnp, rst, rin_fd, rin_rd, rou;
    unsigned char ebyte;
    unsigned long long mask;
    int ok_cre, ok_rul, ok_inv, ok_epm, ok_nnp, ok_rst, ok_rin,
        ok_rou;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25ll ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- cre: abi probe + ruleset mint -----------------------------
     * The VERSION probe reads the kernel's Landlock ABI
     * verbatim (attr/size ignored) -- a kernel without the LSM
     * answers -ENOSYS and the lane bounds here. The mint then
     * passes size 8 (the ABI-1 head field) with the fs mask the
     * OBSERVED abi supports: ABI1 0x1fff, ABI2 0x3fff
     * (REFER), ABI3 0x7fff (TRUNCATE), ABI4+ 0xffff
     * (IOCTL_DEV) -- a superset mask answers -EINVAL
     * by design, so the mask is ABI-capped, never guessed. */
    abi = w25_ll_create_ruleset(0, 0, W25_LL_CREATE_VERSION);
    if (abi < 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ll cre rc=");
        ll_ln_long(&ln, abi);
        w25_ln_str(&ln, " ok=0\n");
        w25_ln_flush(&ln);
        bound_and_park(&ln, abi);
    }
    mask = abi >= 4 ? W25_LL_FS_MASK_ABI4
           : abi == 3 ? W25_LL_FS_MASK_ABI3
           : abi == 2 ? W25_LL_FS_MASK_ABI2
                      : W25_LL_FS_MASK_ABI1;
    rattr.handled_access_fs = mask;
    rattr.handled_access_net = 0;
    rattr.scoped = 0;
    rfd = w25_ll_create_ruleset(&rattr, 8, 0);
    ok_cre = rfd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll cre fd=");
    ll_ln_long(&ln, rfd);
    w25_ln_str(&ln, " abi=");
    ll_ln_long(&ln, abi);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cre);
    w25_ln_flush(&ln);
    if (w25ll_refused(rfd))
        bound_and_park(&ln, rfd);
    if (!ok_cre)
        park();

    /* --- rul: the PATH_BENEATH grant -------------------------------
     * O_PATH("/llprobe") mints the grant root; add_rule on the
     * ruleset binds READ_FILE|READ_DIR|EXECUTE beneath it. The
     * probe dir + data file ship in the cpio. allowed_access
     * must sit inside the handled mask (a superset is -EINVAL). */
    pfd = w25_open("/llprobe", W25_O_PATH, 0);
    if (pfd < 0) {
        w25_mark("veridian-ldd guest: w25ll fail rul\n");
        park();
    }
    pattr.allowed_access =
        W25_LL_FS_READ_FILE | W25_LL_FS_READ_DIR | W25_LL_FS_EXECUTE;
    pattr.parent_fd = (int)pfd;
    pattr._pad = 0;
    rc = w25_ll_add_rule((int)rfd, W25_LL_RULE_PATH_BENEATH,
                         &pattr, 0);
    ok_rul = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll rul rc=");
    ll_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rul);
    w25_ln_flush(&ln);
    if (!ok_rul)
        park();
    w25_close((int)pfd);

    /* --- inv: the -EINVAL refusal bounds ---------------------------
     * create_ruleset(&attr, 0, 0): size 0 is under the ABI-1
     * head field -> -EINVAL verbatim. add_rule(rfd, 99, ...):
     * rule type 99 is no LANDLOCK_RULE_* -> -EINVAL verbatim.
     * Both ride a deliberate-bad-input door, independent of the
     * granted ruleset. */
    r1 = w25_ll_create_ruleset(&rattr, 0, 0);
    r2 = w25_ll_add_rule((int)rfd, 99, &pattr, 0);
    ok_inv = r1 == -W25_EINVAL && r2 == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll inv r1=");
    ll_ln_long(&ln, r1);
    w25_ln_str(&ln, " r2=");
    ll_ln_long(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_flush(&ln);

    /* --- epm: the no_new_privs refusal bound -----------------------
     * /init rides uid 0 in the init userns -- CAP_SYS_ADMIN
     * bypasses the nnp gate, so a root caller's restrict_self
     * would succeed here, never -EPERM. The bound therefore
     * rides a forked child that setuid(65534)s first (drops
     * every capability); its restrict_self answers -EPERM, sent
     * back verbatim as ONE errno byte on a pipe. The child
     * NEVER touches COM1 -- the wire stays single-writer. */
    if (w25_pipe(pipes) < 0) {
        w25_mark("veridian-ldd guest: w25ll fail pip\n");
        park();
    }
    kid = w25_fork();
    if (kid < 0) {
        w25_mark("veridian-ldd guest: w25ll fail frk\n");
        park();
    }
    if (kid == 0) {
        long rr;
        w25_close(pipes[0]);
        rr = w25_setuid(65534);
        if (rr < 0) {
            /* structural: the drop itself failed -- 0xfe can
             * never be an errno byte (errnos stay < 134). */
            ebyte = 0xfe;
        } else {
            rr = w25_ll_restrict_self((int)rfd, 0);
            ebyte = rr < 0 ? (unsigned char)(-rr) : 0;
        }
        {
            char b = (char)ebyte;
            (void)w25_write(pipes[1], &b, 1);
        }
        w25_exit_group(0);
    }
    w25_close(pipes[1]);
    ebyte = 0;
    r3 = w25_read(pipes[0], (char *)&ebyte, 1);
    st = 0;
    w = w25_wait4(kid, &st, 0);
    w25_close(pipes[0]);
    /* byte = -errno verbatim from the child's restrict_self;
     * 0 either means the call succeeded (a real ok=0 finding)
     * or the setuid failed (the xst=0 read still happened). */
    rc = r3 == 1 ? -(long)ebyte : -255;
    ok_epm = r3 == 1 && ebyte == W25_EPERM && w == kid &&
             (st & 0x7f) == 0 && ((st >> 8) & 0xff) == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll epm rc=");
    ll_ln_long(&ln, rc);
    w25_ln_str(&ln, " xst=");
    w25_ln_u32(&ln, ((st & 0x7f) == 0) ? (unsigned long)((st >> 8) & 0xff) : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_epm);
    w25_ln_flush(&ln);

    /* --- nnp: the one-way privilege gate ---------------------------
     * prctl(PR_SET_NO_NEW_PRIVS, 1): required before an
     * unprivileged restrict_self; harmless for root. */
    nnp = w25_prctl(W25_PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
    ok_nnp = nnp == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll nnp rc=");
    ll_ln_long(&ln, nnp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_nnp);
    w25_ln_flush(&ln);
    if (!ok_nnp)
        park();

    /* --- rst: the enforcement call --------------------------------
     * landlock_restrict_self(rfd, 0): from this call's return
     * the ruleset's handled fs rights are denied outside the
     * /llprobe grant. rc 0 verbatim. */
    rst = w25_ll_restrict_self((int)rfd, 0);
    ok_rst = rst == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll rst rc=");
    ll_ln_long(&ln, rst);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rst);
    w25_ln_flush(&ln);
    if (!ok_rst)
        park();

    /* --- rin: read INSIDE the granted subtree ----------------------
     * open("/llprobe/data.txt", O_RDONLY) under the enforced
     * ruleset -> a real fd; read() serves the packed bytes. */
    rin_fd = w25_open("/llprobe/data.txt", O_RDONLY, 0);
    rin_rd = -1;
    if (rin_fd >= 0) {
        char buf[16];
        rin_rd = w25_read((int)rin_fd, buf, sizeof(buf));
        w25_close((int)rin_fd);
    }
    ok_rin = rin_fd >= 0 && rin_rd > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll rin fd=");
    ll_ln_long(&ln, rin_fd);
    w25_ln_str(&ln, " rd=");
    ll_ln_long(&ln, rin_rd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rin);
    w25_ln_flush(&ln);

    /* --- rou: read OUTSIDE the granted subtree ---------------------
     * open("/dev/null", O_RDONLY) under the enforced ruleset:
     * /dev/null is not beneath /llprobe, so the LSM's verdict is
     * -EACCES verbatim -- the denial mark, the lane's load-
     * bearing half. */
    rou = w25_open("/dev/null", O_RDONLY, 0);
    ok_rou = rou == -W25_EACCES;
    w25_ln_str(&ln, "veridian-ldd guest: w25ll rou rc=");
    ll_ln_long(&ln, rou);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rou);
    w25_ln_flush(&ln);

    ok = ok_cre && ok_rul && ok_inv && ok_epm && ok_nnp && ok_rst &&
         ok_rin && ok_rou;
    /* Every `all` field derives from a recorded event: the
     * minted fd + observed abi, the add_rule rc, both -EINVAL
     * bounds, the child's -EPERM byte, the nnp + restrict rcs,
     * and the post-restriction in/out opens. */
    w25_ln_str(&ln, "veridian-ldd guest: w25ll all cre=");
    w25_ln_u32(&ln, (unsigned long)ok_cre);
    w25_ln_str(&ln, " rul=");
    w25_ln_u32(&ln, (unsigned long)ok_rul);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)ok_epm);
    w25_ln_str(&ln, " nnp=");
    w25_ln_u32(&ln, (unsigned long)ok_nnp);
    w25_ln_str(&ln, " rst=");
    w25_ln_u32(&ln, (unsigned long)ok_rst);
    w25_ln_str(&ln, " rin=");
    w25_ln_u32(&ln, (unsigned long)ok_rin);
    w25_ln_str(&ln, " rou=");
    w25_ln_u32(&ln, (unsigned long)ok_rou);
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
