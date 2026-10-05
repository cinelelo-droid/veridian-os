/* w25-acct-init.c -- the w25-acct persona: a -nostdlib static
 * /init that self-drives the first BSD process accounting leg
 * end-to-end inside the LDD guest and marks each stage on COM1
 * under `veridian-ldd guest: w25ac|w25ax ...` (the parent runs
 * `w25ac`; the armed child runs `w25ax`; the vmm_smoke census
 * counts one line per stage). The chain:
 *
 *   fil   open("/acct.log", O_WRONLY|O_CREAT|O_TRUNC, 0600) on
 *         the initramfs rootfs (tmpfs -- CONFIG_TMPFS pinned, so
 *         statfs reports real free space and the accounting
 *         write path stays active) -- the file must EXIST
 *         before the kernel opens it O_APPEND.
 *   arm   acct("/acct.log") rc=0 -- BSD accounting is live:
 *         every process exit now appends an acct_v3 record.
 *         A kernel without CONFIG_BSD_PROCESS_ACCT answers
 *         -ENOSYS here -- the honest bound (`fail arm`, park).
 *   kid   fork(): the child sets its own comm via
 *         prctl(PR_SET_NAME, "w25ackid"), emits its arm mark
 *         (the parent sits inside wait4 -- single-writer COM1),
 *         spins ~3s of pure userspace CPU so the record's
 *         ac_utime decodes nonzero (the measured wire
 *         record: ut=303 AHZ ticks = 3.03s), then
 *         exit_group(7).
 *   xit   wait4 reaps the child: st=0x0700 xst=7. The kernel
 *         wrote the record inside do_exit BEFORE the reap, so
 *         the bytes are already on the file.
 *   rec   open("/acct.log", O_RDONLY) + read to EOF: n bytes,
 *         nrec=n/64 records, all on THIS boot's wire.
 *   ver   parse the records the kernel appended: locate the one
 *         whose ac_comm/ac_pid/ac_exitcode name our child and
 *         print the decoded fields verbatim -- ec=0x700, pid,
 *         ppid=1, uid=0, fl=AFORK|ASU (both pinned), ut/st/io/
 *         rw comp_t-decoded, etx=ac_etime raw bits,
 *         comm=w25ackid.
 *   dis   acct(NULL) rc=0 -- accounting off (the brief's close).
 *   eno   acct("/no-such-dir/x") -> the missing-file bound,
 *         -ENOENT verbatim.
 *   reg   acct("/dev/null") -> the not-a-regular-file bound,
 *         -EACCES verbatim (the kernel's S_ISREG check).
 *   epm   a second child: setuid(65534) drops CAP_SYS_PACCT, its
 *         acct() answers -EPERM whatever the path; the verbatim
 *         rc rides a pipe to the parent (the child cannot emit
 *         COM1 after the drop -- ioperm is CAP_SYS_RAWIO) and
 *         exits 5 for the parent's reap decode.
 *   all   the aggregate verdict line.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25ac <stage>`/`w25ax <stage>` mark is emitted only
 * after the stage's rc check passed; a failed stage emits
 * `w25ac fail <stage>`/`w25ax fail <stage>` instead -- the
 * fail marks carry the observed rc/fields but structurally
 * cannot alias a stage needle, so an abort can never post
 * census=1 and no dead guard exclusions exist.
 *
 * Ordering/single-writer COM1: the parent emits every `w25ac`
 * mark; the armed child's `w25ax kid` lands while the parent
 * sits inside wait4 (the child exits only after its mark
 * completes, and wait4 cannot return before the exit). The
 * epm child's report rides the pipe -- post-setuid it holds
 * no ioperm grant, so the pipe IS its only channel.
 *
 *   init < fil < arm < kid(ax) < xit < rec < ver < dis < eno
 *     < reg < epm < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-ptrace/w25-sysvmsq.
 */
#include "w25-acct-uart.h"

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

/* Signed decimal for the errno read-outs: the -ENOENT/-EACCES/
 * -EPERM/-ENOSYS bounds ARE the evidence, so they print
 * verbatim (-2, -13, -1, -38). */
static void ac_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* 2-hex field for ac_flag/ac_version (the 8-hex field prints
 * reuse the shared w25_ln_hex8). */
static void ac_ln_hex2(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 1; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* ac_comm match: "w25ackid" + NUL padding to 16. */
static int ac_comm_is_kid(const char *r)
{
    static const char want[W25_ACCT_COMM] = "w25ackid";
    int i;
    for (i = 0; i < W25_ACCT_COMM; i++) {
        if (r[48 + i] != want[i])
            return 0;
    }
    return 1;
}

/* The accounting child: comm-set + arm mark (parent parked in
 * wait4 -- the single-writer COM1 invariant), then ~3s of
 * pure user CPU so ac_utime decodes nonzero, then exit 7 -- the
 * kernel appends its acct_v3 record inside do_exit. A
 * PR_SET_NAME refusal is the honest bound: `fail` mark, exit 3
 * (the parent's wait4 reads the exit status, not a mark). */
static void acct_kid(void)
{
    static struct w25_ln ln;
    static const char name[16] = "w25ackid";
    volatile unsigned long sp;
    long rc;

    ln.n = 0;
    rc = w25_prctl(W25_PR_SET_NAME, (unsigned long)name, 0, 0, 0);
    if (rc != 0) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ax fail kid rc=");
        ac_ln_long(&ln, rc);
        w25_ln_flush(&ln);
        w25_exit_group(3);
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25ax kid pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " comm=w25ackid ok=1");
    w25_ln_flush(&ln);

    /* ~3s of userspace CPU (the committed carrier's record
     * measured ut=303 AHZ ticks = 3.03s): the accounting
     * record's ac_utime field decodes to a nonzero USER_HZ
     * count -- the "utime present" proof is a real
     * kernel-measured value, not a zero the struct happened
     * to carry. */
    for (sp = 0; sp < 150000000UL; sp++)
        ;
    w25_exit_group(7);
}

/* The privilege-drop child: setuid(65534) drops CAP_SYS_PACCT,
 * then acct() must refuse -EPERM before the path is even opened
 * (capable() is the first check in acct_on). The verbatim rc
 * rides the pipe back -- after the uid drop the child holds no
 * ioperm grant, so COM1 is closed to it and the pipe is its
 * only channel. exit 5 on the observed -EPERM, 4 otherwise. */
static void acct_epm_kid(int rep_w)
{
    long rc;

    if (w25_setuid(65534) != 0)
        w25_exit_group(4);
    rc = w25_acct("/acct.log");
    w25_write(rep_w, (const char *)&rc, 8);
    w25_exit_group(rc == -W25_EPERM ? 5 : 4);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static char rec_buf[W25_ACCT_V3_LEN * 16];
    long kid_rc;
    long c, c2, w, fd, rc;
    int pip[2];
    int st = 0;
    int fil_ok, arm_ok, xit_ok, rec_ok, ver_ok, dis_ok;
    int eno_ok, reg_ok, epm_ok, ok;
    int nrec = 0, found = -1;
    long total = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25ac init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- fil leg: create the accounting file -------------------
     * the kernel opens the path itself O_WRONLY|O_APPEND -- the
     * file must already exist as a regular file. O_TRUNC gives a
     * clean slate (no stale records from a prior run of this
     * boot -- the rootfs is per-boot anyway). */
    fd = w25_open("/acct.log", O_WRONLY | W25_O_CREAT | W25_O_TRUNC,
                  0600);
    fil_ok = fd >= 0;
    if (fil_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fil fd=");
        w25_ln_u32(&ln, (unsigned long)fd);
        w25_ln_str(&ln, " path=/acct.log ok=1");
        w25_ln_flush(&ln);
        w25_close((int)fd);
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fail fil rc=");
        ac_ln_long(&ln, fd);
        w25_ln_flush(&ln);
        park(); /* no file -- the honest bound. */
    }

    /* --- arm leg: acct(path) turns accounting ON ---------------
     * capable(CAP_SYS_PACCT) -> filp_open(O_WRONLY|O_APPEND)
     * -> S_ISREG -> acct_on. A guest built without
     * CONFIG_BSD_PROCESS_ACCT answers -ENOSYS here -- the
     * honest bound: `fail arm` carries the errno verbatim and
     * the leg parks (the syscall contract IS the evidence). */
    rc = w25_acct("/acct.log");
    arm_ok = rc == 0;
    if (arm_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac arm rc=0"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fail arm"
                        " rc=");
        ac_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    if (!arm_ok)
        park(); /* the -ENOSYS/-EINVAL bound -- recorded, not
                 * fabricated. */

    /* --- kid leg: the accounted exit ----------------------------
     * the child sets its own comm (the record's ac_comm names a
     * lane string, not an inherited guess), emits its arm mark
     * while the parent sits in wait4, burns real user CPU, and
     * exits 7 -- the kernel appends the record in do_exit,
     * before the reap can return. */
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25ac fail frk\n");
        park();
    }
    if (c == 0)
        acct_kid();

    w = w25_wait4(c, &st, 0);
    {
        int exited = (w == c && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        xit_ok = exited && xst == 7;
        if (xit_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25ac xit"
                            " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=7 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25ac fail xit"
                            " rc=");
            ac_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }
    if (!xit_ok)
        park(); /* no accounted exit -- the bound. */

    /* --- rec leg: read the accounting file back -----------------
     * the kernel's O_APPEND writes land on the file; reading it
     * in the SAME boot proves the write path end-to-end (the
     * brief's own read-back). Records are fixed 64-byte acct_v3
     * -- n must be a multiple of 64 and exactly 1 record (the
     * zero-strays claim pins the count, not just presence). */
    fd = w25_open("/acct.log", O_RDONLY, 0);
    total = -1;
    if (fd >= 0) {
        long got;
        total = 0;
        do {
            got = w25_read((int)fd, rec_buf + total,
                           sizeof(rec_buf) - (unsigned long)total);
            if (got > 0)
                total += got;
        } while (got > 0 && total < (long)sizeof(rec_buf));
        w25_close((int)fd);
        if (got < 0)
            total = got;
    }
    nrec = (total >= 0 && (total % W25_ACCT_V3_LEN) == 0)
           ? (int)(total / W25_ACCT_V3_LEN)
           : -1;
    /* Re-aim (corr-w25-acct): the gate pins nrec == 1 exactly
     * -- the record stream claims zero strays, so a stray
     * record aborts the leg rather than passing silently. */
    rec_ok = fd >= 0 && total >= W25_ACCT_V3_LEN && nrec == 1;
    if (rec_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac rec fd=");
        w25_ln_u32(&ln, (unsigned long)fd);
        w25_ln_str(&ln, " n=");
        w25_ln_u32(&ln, (unsigned long)total);
        w25_ln_str(&ln, " nrec=");
        w25_ln_u32(&ln, (unsigned long)nrec);
        w25_ln_str(&ln, " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fail rec"
                        " fd=");
        ac_ln_long(&ln, fd);
        w25_ln_str(&ln, " n=");
        ac_ln_long(&ln, total);
    }
    w25_ln_flush(&ln);
    if (!rec_ok)
        park();

    /* --- ver leg: verify the record's fields --------------------
     * walk every 64-byte record the kernel appended and find
     * ours: ac_comm == "w25ackid" AND ac_pid == the forked pid
     * AND ac_exitcode == 0x700. The decoded fields print
     * verbatim: uid/ppid real, AFORK set, ut>0 (the child
     * burned real user CPU), ac_etime's raw float bits. */
    {
        int i;
        unsigned long ec = 0, pid = 0, ppid = 0, uid = 0;
        unsigned long ut = 0, stf = 0, io = 0, rw = 0, etx = 0;
        unsigned int fl = 0, vr = 0;
        for (i = 0; i < nrec; i++) {
            const char *r = rec_buf + i * W25_ACCT_V3_LEN;
            if (ac_comm_is_kid(r)
                && w25_av3_u32(r, 16) == (unsigned long)c
                && w25_av3_u32(r, 4) == 0x700) {
                found = i;
                fl = w25_av3_u8(r, 0);
                vr = w25_av3_u8(r, 1);
                ec = w25_av3_u32(r, 4);
                uid = w25_av3_u32(r, 8);
                pid = w25_av3_u32(r, 16);
                ppid = w25_av3_u32(r, 20);
                etx = w25_av3_u32(r, 28);
                ut = w25_av3_comp(r, 32);
                stf = w25_av3_comp(r, 34);
                io = w25_av3_comp(r, 38);
                rw = w25_av3_comp(r, 40);
            }
        }
        /* Re-aim (corr-w25-acct): fl pins both observed bits
         * (AFORK|ASU == 0x03, not AFORK alone) and vr pins the
         * whole byte (0x03 -- version | byteorder unmasked,
         * the uapi's 0x80 tags BIG-endian only). */
        ver_ok = found >= 0 && ec == 0x700 && pid == (unsigned long)c
                 && ppid == 1 && uid == 0 && (fl & 0x03) == 0x03
                 && vr == 0x03 && ut > 0;
        if (ver_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25ac ver ri=");
            w25_ln_u32(&ln, (unsigned long)found);
            w25_ln_str(&ln, " nrec=");
            w25_ln_u32(&ln, (unsigned long)nrec);
            w25_ln_str(&ln, " ec=");
            w25_ln_hex8(&ln, ec);
            w25_ln_str(&ln, " pid=");
            w25_ln_u32(&ln, pid);
            w25_ln_str(&ln, " ppid=");
            w25_ln_u32(&ln, ppid);
            w25_ln_str(&ln, " uid=");
            w25_ln_u32(&ln, uid);
            w25_ln_str(&ln, " fl=");
            ac_ln_hex2(&ln, fl);
            w25_ln_str(&ln, " vr=");
            ac_ln_hex2(&ln, vr);
            w25_ln_str(&ln, " ut=");
            w25_ln_u32(&ln, ut);
            w25_ln_str(&ln, " st=");
            w25_ln_u32(&ln, stf);
            w25_ln_str(&ln, " io=");
            w25_ln_u32(&ln, io);
            w25_ln_str(&ln, " rw=");
            w25_ln_u32(&ln, rw);
            w25_ln_str(&ln, " etx=");
            w25_ln_hex8(&ln, etx);
            w25_ln_str(&ln, " comm=w25ackid ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25ac fail ver"
                            " nrec=");
            ac_ln_long(&ln, nrec);
            w25_ln_str(&ln, " found=");
            ac_ln_long(&ln, found);
            w25_ln_str(&ln, " ec=");
            w25_ln_hex8(&ln, ec);
            w25_ln_str(&ln, " pid=");
            w25_ln_u32(&ln, pid);
        }
        w25_ln_flush(&ln);
    }
    if (!ver_ok)
        park();

    /* --- dis leg: acct(NULL) turns accounting OFF ---------------
     * the brief's close: after verification, disable. */
    rc = w25_acct(0);
    dis_ok = rc == 0;
    if (dis_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac dis rc=0"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fail dis"
                        " rc=");
        ac_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- eno leg: the missing-file bound ------------------------
     * accounting is off; the kernel opens the path itself and
     * /no-such-dir/x doesn't exist -> -ENOENT verbatim. */
    rc = w25_acct("/no-such-dir/x");
    eno_ok = rc == -W25_ENOENT;
    if (eno_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac eno rc=-2"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fail eno"
                        " rc=");
        ac_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- reg leg: not a regular file ------------------------------
     * /dev/null opens fine but the S_ISREG check refuses it --
     * -EACCES verbatim. */
    rc = w25_acct("/dev/null");
    reg_ok = rc == -W25_EACCES;
    if (reg_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac reg rc=-13"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25ac fail reg"
                        " rc=");
        ac_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- epm leg: the dropped-privilege bound ---------------------
     * the second child setuids to 65534 (CAP_SYS_PACCT gone)
     * then calls acct(): -EPERM fires before the path open.
     * Its verbatim rc rides the pipe; its exit is reaped here
     * -- accounting is off, so this exit writes NO record. */
    if (w25_pipe(pip) < 0) {
        w25_mark("veridian-ldd guest: w25ac fail pip\n");
        park();
    }
    c2 = w25_fork();
    if (c2 < 0) {
        w25_mark("veridian-ldd guest: w25ac fail fr2\n");
        park();
    }
    if (c2 == 0) {
        w25_close(pip[0]);
        acct_epm_kid(pip[1]);
    }
    w25_close(pip[1]);

    st = 0;
    w = w25_wait4(c2, &st, 0);
    kid_rc = -999;
    rc = w25_read(pip[0], (char *)&kid_rc, 8);
    w25_close(pip[0]);
    {
        int exited = (w == c2 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        epm_ok = rc == 8 && kid_rc == -W25_EPERM
                 && exited && xst == 5;
        if (epm_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25ac epm"
                            " rc=-1 st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=5 ok=1");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25ac fail epm"
                            " rc=");
            ac_ln_long(&ln, kid_rc);
            w25_ln_str(&ln, " rd=");
            ac_ln_long(&ln, rc);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }

    ok = fil_ok && arm_ok && xit_ok && rec_ok && ver_ok
         && dis_ok && eno_ok && reg_ok && epm_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts; the child's
     * own mark rides its `w25ax` line. */
    w25_ln_str(&ln, "veridian-ldd guest: w25ac all fil=");
    w25_ln_u32(&ln, (unsigned long)fil_ok);
    w25_ln_str(&ln, " arm=");
    w25_ln_u32(&ln, (unsigned long)arm_ok);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)xit_ok);
    w25_ln_str(&ln, " rec=");
    w25_ln_u32(&ln, (unsigned long)rec_ok);
    w25_ln_str(&ln, " ver=");
    w25_ln_u32(&ln, (unsigned long)ver_ok);
    w25_ln_str(&ln, " dis=");
    w25_ln_u32(&ln, (unsigned long)dis_ok);
    w25_ln_str(&ln, " eno=");
    w25_ln_u32(&ln, (unsigned long)eno_ok);
    w25_ln_str(&ln, " reg=");
    w25_ln_u32(&ln, (unsigned long)reg_ok);
    w25_ln_str(&ln, " epm=");
    w25_ln_u32(&ln, (unsigned long)epm_ok);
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
