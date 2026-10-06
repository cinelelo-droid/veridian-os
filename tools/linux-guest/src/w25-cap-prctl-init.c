/* w25-cap-prctl-init -- the guest-side POSIX-capabilities +
 * prctl(2) driver for the w25-cap-prctl lane. Runs as /init
 * inside the packed cpio (the w25 family precedent: a tiny
 * static -nostdlib persona, no busybox). No capget/capset/
 * prctl mark exists anywhere in the tree -- the guest's
 * per-task capability mask and process-attribute doors are
 * unexercised until this persona. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   get   capget(VERSION_3, pid 1) -> rc 0; the four mask
 *         words print verbatim (e/p/e2/p2) and CAP_CHOWN is
 *         present in effective AND permitted (chw=1).
 *   set   capset writes the SAME masks back -> src 0; a fresh
 *         capget re-reads them -> vrc 0 and the triples compare
 *         byte-identical (eq=1) -- a round-trip write with no
 *         privilege mutation.
 *   inv   capget with a bogus version (0x11111111) -> -EINVAL
 *         verbatim; the kernel's rewrite of hdr.version prints
 *         verbatim (vr=20080522 -- it answers the CURRENT ABI
 *         version even while refusing).
 *   esr   capget on a nonexistent pid (0x400001) -> -ESRCH
 *         verbatim.
 *   snm   prctl(PR_SET_NAME, "w25cpname") -> rc 0.
 *   gnm   prctl(PR_GET_NAME, buf) -> rc 0 and the 16-byte comm
 *         is byte-identical to what was set (eq=1); the
 *         observed name prints verbatim in txt= -- the write
 *         is kernel-confirmed, never assumed.
 *   brd   prctl(PR_CAPBSET_READ, CAP_SYS_BOOT) -> the bounding
 *         set bit, 1 or 0, recorded verbatim.
 *   bin   the out-of-range door: PR_CAPBSET_READ on cap 64
 *         (above CAP_LAST_CAP) -> -EINVAL verbatim.
 *   dmp   prctl(PR_SET_DUMPABLE, 0) -> src 0; PR_GET_DUMPABLE
 *         reads the mutation back -> grc 0, v 0.
 *   bad   prctl(out-of-table option 0x7777) -> -EINVAL
 *         verbatim.
 *   cls   teardown: PR_SET_DUMPABLE restores 1 (the only
 *         mutated guest state) and PR_GET_DUMPABLE verifies
 *         v=1 -- the lane leaves the task attributes as it
 *         found them.
 *   cnt   the leg ledger: capget / capset / prctl call counts.
 *   all   aggregate; park.
 *
 * The honest bound: any -ENOSYS (the door is not wired) or
 * -EPERM (a refusal the persona did not arrange) at ANY door
 * emits `w25cp bnd rc=<neg>` verbatim and parks -- the refusal
 * is the record, never a fabricated pass.
 *
 * Single-writer COM1 discipline: this persona never forks, so
 * every counted `w25cp <stage>` mark is emitted from the one
 * writer AFTER the stage's rc check (a failed stage emits
 * `w25cp fail <stage>` whose fields record the observed rc but
 * which structurally cannot alias a stage needle -- the
 * w25-ptrace convention). Wire order is the causal order:
 *
 *   ini < get < set < inv < esr < snm < gnm < brd < bin <
 *   dmp < bad < cls < cnt < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-process-vm.
 */
#include "w25-cap-prctl-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Identical ordering to the sibling lanes'
 * hush; the marks emit under the uncounted `w25nz` prefix so a
 * garbled byte can never bend the leg's per-stage census.
 * devtmpfs over /dev populates the console/tty nodes the hush
 * opens. */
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

/* Signed decimal for the errno read-outs: the -EINVAL/-ESRCH
 * refusals ARE the evidence, so they print verbatim (-22, -3).
 */
static void cp_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

#define W25CP_NAME "w25cpname" /* the comm this lane installs and
                                * reads back -- 9 bytes, well
                                * under TASK_COMM_LEN's 15+NUL */
#define W25CP_BOGUS_PID 0x400001 /* above the default pid_max --
                                * guaranteed dead, the -ESRCH
                                * door */
#define W25CP_BOGUS_VER 0x11111111U /* not any
                                * _LINUX_CAPABILITY_VERSION_* --
                                * the -EINVAL door */
#define W25CP_BOGUS_OP 0x7777 /* out-of-table prctl option --
                                * the -EINVAL door */

/* A missing door or an unarranged refusal is the honest bound:
 * print the verbatim rc under the `bnd` mark and park -- the
 * lane records the refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25cp bnd rc=");
    cp_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

/* The refusal classes the lane treats as the honest bound:
 * -ENOSYS (the door is not wired at all) and -EPERM (a refusal
 * the persona did not arrange -- the measured doors are all
 * self-targeted as pid 1 with a full set). -EINVAL/-ESRCH at
 * the inv/esr/bin/bad stages are DIFFERENT doors -- the
 * deliberate refusal bounds, counted on their own stages. */
static int w25cp_refused(long rc)
{
    return rc == -W25CP_ENOSYS || rc == -W25CP_EPERM;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25cp_cap_hdr hdr;
    static struct w25cp_cap_data dat[W25CP_CAP_U32S];
    static struct w25cp_cap_data chk[W25CP_CAP_U32S];
    static char nm[16];
    unsigned int chw;
    long rc, vrc, gv;
    long cg = 0, cs = 0, pc = 0;
    long i;
    int eq, ini_ok, get_ok, set_ok, inv_ok, esr_ok, snm_ok;
    int gnm_ok, brd_ok, bin_ok, dmp_ok, bad_ok, cls_ok, cnt_ok;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ----------------------------------------------------
     * pid/ppid identity of the persona as /init. */
    ini_ok = w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_flush(&ln);

    /* --- get: capget the live masks of pid 1 ---------------------
     * the version-3 header names the persona's own pid (the
     * ini stage proved it is 1) -- a pid-targeted read, not
     * the implicit self door. The four mask words print
     * verbatim; chw= reports CAP_CHOWN present in effective
     * AND permitted, decoded from the returned masks alone. */
    hdr.version = W25CP_LINUX_CAPABILITY_VERSION_3;
    hdr.pid = (int)w25_getpid();
    for (i = 0; i < W25CP_CAP_U32S; i++)
        dat[i].effective = dat[i].permitted =
            dat[i].inheritable = 0;
    rc = w25cp_capget(&hdr, dat);
    cg++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    chw = rc == 0 &&
          (dat[0].effective & (1U << W25CP_CAP_CHOWN)) != 0 &&
          (dat[0].permitted & (1U << W25CP_CAP_CHOWN)) != 0;
    get_ok = rc == 0 && chw;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp get rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " e=");
    w25_ln_hex8(&ln, dat[0].effective);
    w25_ln_str(&ln, " p=");
    w25_ln_hex8(&ln, dat[0].permitted);
    w25_ln_str(&ln, " e2=");
    w25_ln_hex8(&ln, dat[1].effective);
    w25_ln_str(&ln, " p2=");
    w25_ln_hex8(&ln, dat[1].permitted);
    w25_ln_str(&ln, " chw=");
    w25_ln_u32(&ln, (unsigned long)chw);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_flush(&ln);
    if (!get_ok)
        park(); /* the masks the rest of the chain round-trips
                 * never landed -- the bound. */

    /* --- set: capset the identical masks back --------------------
     * a round-trip write with no privilege mutation: pid 0
     * (self -- a foreign pid is -EPERM by ABI), the same
     * triples the get leg read, then a fresh capget must
     * return byte-identical masks. */
    hdr.version = W25CP_LINUX_CAPABILITY_VERSION_3;
    hdr.pid = 0;
    rc = w25cp_capset(&hdr, dat);
    cs++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    hdr.version = W25CP_LINUX_CAPABILITY_VERSION_3;
    hdr.pid = 0;
    for (i = 0; i < W25CP_CAP_U32S; i++)
        chk[i].effective = chk[i].permitted =
            chk[i].inheritable = 0;
    vrc = w25cp_capget(&hdr, chk);
    cg++;
    if (w25cp_refused(vrc))
        bound_and_park(&ln, vrc);
    eq = rc == 0 && vrc == 0;
    if (eq) {
        for (i = 0; i < W25CP_CAP_U32S; i++)
            if (chk[i].effective != dat[i].effective ||
                chk[i].permitted != dat[i].permitted ||
                chk[i].inheritable != dat[i].inheritable)
                eq = 0;
    }
    set_ok = rc == 0 && vrc == 0 && eq;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp set src=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " vrc=");
    cp_ln_long(&ln, vrc);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_flush(&ln);

    /* --- inv: the bogus-version door -------------------------------
     * a header magic that is none of the three published ABI
     * versions earns -EINVAL verbatim; the kernel still writes
     * the CURRENT version back into hdr.version on the way
     * out -- that rewrite prints verbatim in vr=. */
    hdr.version = W25CP_BOGUS_VER;
    hdr.pid = 0;
    rc = w25cp_capget(&hdr, dat);
    cg++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    inv_ok = rc == -W25CP_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp inv rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " vr=");
    w25_ln_hex8(&ln, hdr.version);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_flush(&ln);

    /* --- esr: the dead-pid door ------------------------------------
     * a pid above the default pid_max cannot name a live
     * task -- find_task_by_vpid misses and the kernel answers
     * -ESRCH verbatim. */
    hdr.version = W25CP_LINUX_CAPABILITY_VERSION_3;
    hdr.pid = W25CP_BOGUS_PID;
    rc = w25cp_capget(&hdr, dat);
    cg++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    esr_ok = rc == -W25CP_ESRCH;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp esr pid=");
    w25_ln_u32(&ln, W25CP_BOGUS_PID);
    w25_ln_str(&ln, " rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)esr_ok);
    w25_ln_flush(&ln);

    /* --- snm: install the comm ------------------------------------
     * PR_SET_NAME takes a NUL-terminated name; the kernel
     * truncates to TASK_COMM_LEN-1 and NUL-pads. */
    rc = w25cp_prctl(W25CP_PR_SET_NAME,
                     (unsigned long)W25CP_NAME, 0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    snm_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp snm rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)snm_ok);
    w25_ln_flush(&ln);

    /* --- gnm: read the comm back ----------------------------------
     * PR_GET_NAME fills a 16-byte buffer with the live comm --
     * the observed bytes must be byte-identical to the name
     * the snm leg installed (the write is kernel-confirmed,
     * never assumed); the observed string prints verbatim in
     * txt=. */
    for (i = 0; i < 16; i++)
        nm[i] = 0;
    rc = w25cp_prctl(W25CP_PR_GET_NAME, (unsigned long)nm,
                     0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    eq = rc == 0;
    if (eq) {
        const char *want = W25CP_NAME;
        for (i = 0; i < 10; i++)
            if (nm[i] != want[i])
                eq = 0;
    }
    gnm_ok = rc == 0 && eq;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp gnm rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " txt=");
    w25_ln_str(&ln, nm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)gnm_ok);
    w25_ln_flush(&ln);

    /* --- brd: the bounding-set read --------------------------------
     * PR_CAPBSET_READ reports one bit of the bounding set --
     * CAP_SYS_BOOT's presence (1) or absence (0) recorded
     * verbatim either way; pid 1's bounding set is full on the
     * payload kernel but the mark does not presume it. */
    rc = w25cp_prctl(W25CP_PR_CAPBSET_READ,
                     (unsigned long)W25CP_CAP_SYS_BOOT, 0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    brd_ok = rc == 0 || rc == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp brd cap=");
    w25_ln_u32(&ln, W25CP_CAP_SYS_BOOT);
    w25_ln_str(&ln, " rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)brd_ok);
    w25_ln_flush(&ln);

    /* --- bin: the out-of-range-cap door -----------------------------
     * cap 64 is above CAP_LAST_CAP (40 on this kernel class)
     * -- the cap_valid gate answers -EINVAL verbatim. */
    rc = w25cp_prctl(W25CP_PR_CAPBSET_READ, 64, 0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    bin_ok = rc == -W25CP_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp bin cap=");
    w25_ln_u32(&ln, 64);
    w25_ln_str(&ln, " rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)bin_ok);
    w25_ln_flush(&ln);

    /* --- dmp: the dumpable mutation + read-back --------------------
     * PR_SET_DUMPABLE clears the flag, PR_GET_DUMPABLE reads
     * the mutation back: v=0 proves the write landed. The
     * restore rides the cls teardown leg below. */
    rc = w25cp_prctl(W25CP_PR_SET_DUMPABLE, 0, 0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    gv = w25cp_prctl(W25CP_PR_GET_DUMPABLE, 0, 0, 0, 0);
    pc++;
    if (w25cp_refused(gv))
        bound_and_park(&ln, gv);
    dmp_ok = rc == 0 && gv == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp dmp src=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " v=");
    cp_ln_long(&ln, gv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)dmp_ok);
    w25_ln_flush(&ln);

    /* --- bad: the out-of-table-option door -------------------------
     * prctl option 0x7777 is no published command -- the
     * default arm answers -EINVAL verbatim. */
    rc = w25cp_prctl(W25CP_BOGUS_OP, 0, 0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    bad_ok = rc == -W25CP_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp bad op=");
    w25_ln_hex8(&ln, W25CP_BOGUS_OP);
    w25_ln_str(&ln, " rc=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)bad_ok);
    w25_ln_flush(&ln);

    /* --- cls: teardown ---------------------------------------------
     * the only guest state this lane mutated is the dumpable
     * flag -- restore it to 1 and read the restore back: the
     * task attributes end as they were found. */
    rc = w25cp_prctl(W25CP_PR_SET_DUMPABLE, 1, 0, 0, 0);
    pc++;
    if (w25cp_refused(rc))
        bound_and_park(&ln, rc);
    gv = w25cp_prctl(W25CP_PR_GET_DUMPABLE, 0, 0, 0, 0);
    pc++;
    if (w25cp_refused(gv))
        bound_and_park(&ln, gv);
    cls_ok = rc == 0 && gv == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp cls src=");
    cp_ln_long(&ln, rc);
    w25_ln_str(&ln, " v=");
    cp_ln_long(&ln, gv);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cls_ok);
    w25_ln_flush(&ln);

    /* --- cnt: the leg ledger ---------------------------------------
     * the per-door call counts: capget legs get/set-verify/
     * inv/esr, one capset round-trip, the nine prctl doors. */
    cnt_ok = cg == 4 && cs == 1 && pc == 9;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp cnt cg=");
    cp_ln_long(&ln, cg);
    w25_ln_str(&ln, " cs=");
    cp_ln_long(&ln, cs);
    w25_ln_str(&ln, " pc=");
    cp_ln_long(&ln, pc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded stage. */
    ok = ini_ok && get_ok && set_ok && inv_ok && esr_ok &&
         snm_ok && gnm_ok && brd_ok && bin_ok && dmp_ok &&
         bad_ok && cls_ok && cnt_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25cp all ini=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " get=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_str(&ln, " set=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_str(&ln, " esr=");
    w25_ln_u32(&ln, (unsigned long)esr_ok);
    w25_ln_str(&ln, " snm=");
    w25_ln_u32(&ln, (unsigned long)snm_ok);
    w25_ln_str(&ln, " gnm=");
    w25_ln_u32(&ln, (unsigned long)gnm_ok);
    w25_ln_str(&ln, " brd=");
    w25_ln_u32(&ln, (unsigned long)brd_ok);
    w25_ln_str(&ln, " bin=");
    w25_ln_u32(&ln, (unsigned long)bin_ok);
    w25_ln_str(&ln, " dmp=");
    w25_ln_u32(&ln, (unsigned long)dmp_ok);
    w25_ln_str(&ln, " bad=");
    w25_ln_u32(&ln, (unsigned long)bad_ok);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)cls_ok);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry sets the call-site parity by hand. */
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
