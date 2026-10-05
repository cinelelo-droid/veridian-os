/* w25-sysvsem-init.c -- the w25-sysv-sem persona: a -nostdlib
 * static /init that self-drives the first SysV semaphore IPC
 * leg end-to-end inside the LDD guest and marks each stage on
 * COM1 under `veridian-ldd guest: w25se|w25sx ...` (the parent
 * runs `w25se`, the two forked children `w25sx`; the vmm_smoke
 * census counts one line per stage). The chain:
 *
 *   get   semget(IPC_PRIVATE, 4, IPC_CREAT|0600) -- the kernel
 *         mints a 4-sem set; -ENOSYS marks `get fail` verbatim
 *         and parks (the honest bound).
 *   sal   semctl SETALL {2,1,1,0} -- one ctl call seeds the set.
 *   ga0   semctl GETALL reads back v0..v3 byte-verbatim.
 *   stat  semctl IPC_STAT -- semid_ds: sem_nsems==4, sem_ctime
 *         nonzero (the SETALL stamped it).
 *   ega   semop {s3 -1 | IPC_NOWAIT} on s3==0 -> -EAGAIN: the
 *         would-block op refuses instead of sleeping.
 *   mno   semop batch {s0 -1, s1 +2, s2 wait-zero|IPC_NOWAIT}
 *         -> -EAGAIN and GETALL still reads {2,1,1,0}: an
 *         IPC_NOWAIT refusal anywhere rolls the WHOLE batch
 *         back -- atomic non-application is the proof.
 *   mop   semop batch {s0 -1, s1 +2} -> 0; GETALL reads
 *         {1,3,1,0}: the multi-op batch applied atomically.
 *   frk   fork() -- child A inherits the semid (no attaches to
 *         count here; the set is keyed kernel state).
 *   zrm   child A emits armed, acks, then blocks in
 *         semop {s1 wait-for-zero} while s1==3.
 *   zcn   parent semctl GETZCNT(s1)==1 -- in-kernel count of
 *         the parked zero-waiter, no blind sleep.
 *   zw0   child's zero-wait semop returns 0 the instant the
 *         parent's next op drops s1 to 0.
 *   udo   child's semop {s2 -1 | SEM_UNDO} -> s2=0, one undo
 *         adj registered against the child.
 *   zwk   parent's recorded semop {s1 -3} rc=0 (emitted
 *         post-ack: the parent never emits between the wake
 *         op and the child's ack, so COM1 stays single-writer).
 *   rp    parent wait4 reaps child A, status 0x900 (exit 9).
 *   und   parent semctl GETVAL(s2)==1 -- exit ran the undo
 *         adj: the kernel restored the child's decrement.
 *   fr2   fork() -- child B.
 *   brm   child B emits armed, acks, then blocks in
 *         semop {s3 -1} while s3==0.
 *   ncn   parent semctl GETNCNT(s3)==1 -- in-kernel count of
 *         the parked decrement waiter.
 *   drm   child's semop returns -EIDRM: semctl IPC_RMID on the
 *         set tore the wait queue out from under it.
 *   rm2   parent's recorded IPC_RMID rc=0 (post-ack emit, same
 *         single-writer rule as zwk).
 *   rp2   parent wait4 reaps child B, status 0x800 (exit 8).
 *   rmv   semctl IPC_STAT on the removed id -> -EINVAL.
 *   all   the aggregate verdict line.
 *
 * Ordering: a go/ack pipe pair serializes the two emitters
 * (the w25-sysv-shm discipline): the child emits only while
 * the parent is parked on a blocking ack read -- EXCEPT the
 * two wake stages, where the child is parked inside the
 * kernel itself: there the parent emits nothing between its
 * wake op (the s1 decrement / the IPC_RMID) and the child's
 * post-wake emit, so wire order stays the causal order:
 *
 *   init < get < sal < ga0 < stat < ega < mno < mop < frk
 *     < zrm < zcn < zw0 < udo < zwk < rp < und < fr2 < brm
 *     < ncn < drm < rm2 < rp2 < rmv < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-sysvshm.
 */
#include "w25-sysvsem-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first counted
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25ez` prefix so a garbled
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
        w25_ln_str(ln, "veridian-ldd guest: w25ez printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25ez echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25ez echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25ez mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN/-EIDRM/
 * -EINVAL returns ARE the evidence, so they print verbatim
 * (-11, -43, -22). */
static void se_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* GETALL snapshot into vals[4], then emit `v0= v1= v2= v3=`
 * fields; returns the semctl rc so the caller can fold it
 * into the stage verdict. */
static long se_getall(long semid, unsigned short *vals)
{
    return w25_semctl(semid, 0, W25_GETALL, (unsigned long)vals);
}

static void se_ln_vals(struct w25_ln *l, const unsigned short *vals)
{
    int i;
    for (i = 0; i < 4; i++) {
        w25_ln_str(l, " v");
        w25_ln_u32(l, (unsigned long)i);
        w25_ln_str(l, "=");
        w25_ln_u32(l, vals ? (unsigned long)vals[i] : 0);
    }
}

/* Child A: go-gated emit, block on s1 zero-wait, then the
 * SEM_UNDO decrement on s2, ack, exit(9). Emissions only ever
 * happen while the parent is parked on a blocking ack read or
 * has just released us -- single-writer COM1. */
static void child_a(int go_r, int ack_w, long semid)
{
    static struct w25_ln ln;
    struct w25_sembuf op;
    char one = 0;
    long rc;

    ln.n = 0;

    /* Arm: tell the parent we are about to enter the
     * zero-wait, ack, then block. GETZCNT is the parent's
     * proof we made it into the wait queue. */
    w25_read(go_r, &one, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sx zrm rc=1");
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    op.sem_num = 1;
    op.sem_op = 0;
    op.sem_flg = 0;
    rc = w25_semop(semid, &op, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sx zw0 rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);

    /* The undo decrement: s2 1 -> 0 with SEM_UNDO; exit()
     * replays the adj (s2 back to 1) without a release op. */
    op.sem_num = 2;
    op.sem_op = -1;
    op.sem_flg = W25_SEM_UNDO;
    rc = w25_semop(semid, &op, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sx udo rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(9);
}

/* Child B: go-gated emit, block on the s3 decrement while
 * s3==0, get woken -EIDRM by the parent's IPC_RMID, ack,
 * exit(8). */
static void child_b(int go_r, int ack_w, long semid)
{
    static struct w25_ln ln;
    struct w25_sembuf op;
    char one = 0;
    long rc;

    ln.n = 0;

    w25_read(go_r, &one, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sx brm rc=1");
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    op.sem_num = 3;
    op.sem_op = -1;
    op.sem_flg = 0;
    rc = w25_semop(semid, &op, 1);
    /* IPC_RMID woke the wait: rc must be -EIDRM (-43), the
     * only return a removal produces here (no signals ride
     * this persona). */
    w25_ln_str(&ln, "veridian-ldd guest: w25sx drm rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(8);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_semid_ds ds;
    struct w25_sembuf ops[3];
    unsigned short setv[4], vals[4];
    int go[2], ack[2];
    char ch;
    long semid, rc, rc2, c, w, n;
    int st = 0;
    int tries;
    int get_ok, sal_ok, ga0_ok, stat_ok, ega_ok, mno_ok;
    int mop_ok, frk_ok, zcn_ok, zwk_ok, rp_ok, und_ok;
    int fr2_ok, ncn_ok, rm2_ok, rp2_ok, rmv_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25se init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- get leg: kernel mints the 4-sem set ---------------- */
    semid = w25_semget(W25_IPC_PRIVATE, 4, W25_IPC_CREAT | 0600);
    get_ok = semid >= 0;
    if (!get_ok) {
        /* Honest bound: ENOSYS (-38) lands here verbatim when
         * the guest kernel lacks CONFIG_SYSVIPC. */
        w25_ln_str(&ln, "veridian-ldd guest: w25se get fail rc=");
        se_ln_long(&ln, semid);
        w25_ln_flush(&ln);
        park();
    }
    /* The counted stage mark rides only on success -- the
     * emit sits behind the abort check (the frk/fr2 shape;
     * F-W25SE-REV-2). */
    w25_ln_str(&ln, "veridian-ldd guest: w25se get id=");
    se_ln_long(&ln, semid);
    w25_ln_flush(&ln);

    /* --- sal leg: SETALL seeds {2,1,1,0} ---------------------
     * s0 the multi-op playground, s1 the zero-wait, s2 the
     * undo sem, s3 the blocked-decrement that IPC_RMID wakes. */
    setv[0] = 2;
    setv[1] = 1;
    setv[2] = 1;
    setv[3] = 0;
    rc = w25_semctl(semid, 0, W25_SETALL, (unsigned long)setv);
    sal_ok = rc == 0;
    if (!sal_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25se sal fail rc=");
        se_ln_long(&ln, rc);
        w25_ln_flush(&ln);
        park();
    }
    /* Same emit-after-check shape as get. */
    w25_ln_str(&ln, "veridian-ldd guest: w25se sal rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);

    /* --- ga0 leg: GETALL reads the seed verbatim ------------ */
    rc = se_getall(semid, vals);
    ga0_ok = rc == 0 && vals[0] == 2 && vals[1] == 1 &&
             vals[2] == 1 && vals[3] == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25se ga0 rc=");
    se_ln_long(&ln, rc);
    se_ln_vals(&ln, vals);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ga0_ok);
    w25_ln_flush(&ln);

    /* --- stat leg: IPC_STAT decodes the live semid_ds -------
     * nsems==4 and ctime nonzero (SETALL stamped it). */
    rc = w25_semctl(semid, 0, W25_IPC_STAT, (unsigned long)&ds);
    stat_ok = rc == 0 && ds.sem_nsems == 4 && ds.sem_ctime != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25se stat rc=");
    se_ln_long(&ln, rc);
    w25_ln_str(&ln, " ns=");
    w25_ln_u32(&ln, rc == 0 ? ds.sem_nsems : 0);
    w25_ln_str(&ln, " ct=");
    w25_ln_u32(&ln, rc == 0 && ds.sem_ctime != 0 ? 1 : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)stat_ok);
    w25_ln_flush(&ln);

    /* --- ega leg: IPC_NOWAIT refuses the would-block --------
     * s3==0: a -1 decrement with IPC_NOWAIT answers -EAGAIN
     * instead of sleeping. */
    ops[0].sem_num = 3;
    ops[0].sem_op = -1;
    ops[0].sem_flg = W25_IPC_NOWAIT;
    rc = w25_semop(semid, ops, 1);
    ega_ok = rc == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25se ega rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);

    /* --- mno leg: atomic NON-application --------------------
     * batch {s0 -1, s1 +2, s2 wait-zero|NOWAIT}: s2==1 makes
     * the zero-op refuse, so the WHOLE batch fails -EAGAIN and
     * s0/s1 stay untouched -- GETALL still {2,1,1,0}. */
    ops[0].sem_num = 0;
    ops[0].sem_op = -1;
    ops[0].sem_flg = 0;
    ops[1].sem_num = 1;
    ops[1].sem_op = 2;
    ops[1].sem_flg = 0;
    ops[2].sem_num = 2;
    ops[2].sem_op = 0;
    ops[2].sem_flg = W25_IPC_NOWAIT;
    rc = w25_semop(semid, ops, 3);
    rc2 = se_getall(semid, vals);
    mno_ok = rc == -W25_EAGAIN && rc2 == 0 && vals[0] == 2 &&
             vals[1] == 1 && vals[2] == 1 && vals[3] == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25se mno rc=");
    se_ln_long(&ln, rc);
    se_ln_vals(&ln, vals);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mno_ok);
    w25_ln_flush(&ln);

    /* --- mop leg: the atomic multi-op ------------------------
     * batch {s0 -1, s1 +2} applies both in one semop: GETALL
     * reads {1,3,1,0}. */
    ops[0].sem_num = 0;
    ops[0].sem_op = -1;
    ops[0].sem_flg = 0;
    ops[1].sem_num = 1;
    ops[1].sem_op = 2;
    ops[1].sem_flg = 0;
    rc = w25_semop(semid, ops, 2);
    rc2 = se_getall(semid, vals);
    mop_ok = rc == 0 && rc2 == 0 && vals[0] == 1 &&
             vals[1] == 3 && vals[2] == 1 && vals[3] == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25se mop rc=");
    se_ln_long(&ln, rc);
    se_ln_vals(&ln, vals);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mop_ok);
    w25_ln_flush(&ln);

    /* --- rendezvous pipes + fork A --------------------------- */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25se pipe fail\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25se frk fail\n");
        park();
    }
    if (c == 0)
        child_a(go[0], ack[1], semid);
    frk_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25se frk rc=");
    se_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* Release child A to its zrm emit + zero-wait block; the
     * ack lands once the mark is on the wire -- then GETZCNT
     * provably samples the parked waiter (no blind sleep). */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    tries = 0;
    for (;;) {
        n = w25_semctl(semid, 1, W25_GETZCNT, 0);
        if (n == 1 || ++tries > 400)
            break;
        w25_nanosleep(0, 5000000);
    }
    zcn_ok = n == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25se zcn n=");
    se_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)zcn_ok);
    w25_ln_flush(&ln);

    /* Drop s1 3 -> 0: the child's wait-for-zero completes the
     * instant this op lands. Emit NOTHING between here and the
     * child's ack -- the woken child owns COM1 for its
     * zw0/udo batch. */
    ops[0].sem_num = 1;
    ops[0].sem_op = -3;
    ops[0].sem_flg = 0;
    rc = w25_semop(semid, ops, 1);
    zwk_ok = rc == 0;
    w25_read(ack[0], &ch, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25se zwk rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);

    /* --- rp leg: reap child A; xst 9 is its verdict byte ---- */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rp_ok = (w == c) && exited && xst == 9;
        w25_ln_str(&ln, "veridian-ldd guest: w25se rp rc=");
        se_ln_long(&ln, w);
        w25_ln_str(&ln, " st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_flush(&ln);
    }

    /* --- und leg: SEM_UNDO restored s2 ----------------------
     * the child's `udo` op drove s2 to 0 with an undo adj;
     * exit() replayed it, so GETVAL now reads 1 again. */
    n = w25_semctl(semid, 2, W25_GETVAL, 0);
    und_ok = n == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25se und v=");
    se_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)und_ok);
    w25_ln_flush(&ln);

    /* --- fork B: the blocked-decrement / IPC_RMID pair ------ */
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25se fr2 fail\n");
        park();
    }
    if (c == 0)
        child_b(go[0], ack[1], semid);
    fr2_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25se fr2 rc=");
    se_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* Release child B to its brm emit + blocking decrement;
     * GETNCNT(s3)==1 proves it is parked in the wait queue. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    tries = 0;
    for (;;) {
        n = w25_semctl(semid, 3, W25_GETNCNT, 0);
        if (n == 1 || ++tries > 400)
            break;
        w25_nanosleep(0, 5000000);
    }
    ncn_ok = n == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25se ncn n=");
    se_ln_long(&ln, n);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ncn_ok);
    w25_ln_flush(&ln);

    /* Remove the set out from under the parked decrement:
     * IPC_RMID wakes it with -EIDRM. Record the rc but emit
     * nothing until the child's `drm` batch lands on the
     * wire -- single-writer COM1 again. */
    rc = w25_semctl(semid, 0, W25_IPC_RMID, 0);
    rm2_ok = rc == 0;
    w25_read(ack[0], &ch, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25se rm2 rc=");
    se_ln_long(&ln, rc);
    w25_ln_flush(&ln);

    /* --- rp2 leg: reap child B; xst 8 is its verdict byte --- */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rp2_ok = (w == c) && exited && xst == 8;
        w25_ln_str(&ln, "veridian-ldd guest: w25se rp2 rc=");
        se_ln_long(&ln, w);
        w25_ln_str(&ln, " st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_flush(&ln);
    }

    /* --- rmv leg: IPC_STAT on the removed id -> -EINVAL ----- */
    rc = w25_semctl(semid, 0, W25_IPC_STAT, (unsigned long)&ds);
    rmv_ok = rc == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25se rmv rc=");
    se_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rmv_ok);
    w25_ln_flush(&ln);

    ok = get_ok && sal_ok && ga0_ok && stat_ok && ega_ok &&
         mno_ok && mop_ok && frk_ok && zcn_ok && zwk_ok &&
         rp_ok && und_ok && fr2_ok && ncn_ok && rm2_ok &&
         rp2_ok && rmv_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts; the child
     * verdicts ride their own `w25sx` marks. */
    w25_ln_str(&ln, "veridian-ldd guest: w25se all get=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_str(&ln, " sal=");
    w25_ln_u32(&ln, (unsigned long)sal_ok);
    w25_ln_str(&ln, " ga0=");
    w25_ln_u32(&ln, (unsigned long)ga0_ok);
    w25_ln_str(&ln, " stat=");
    w25_ln_u32(&ln, (unsigned long)stat_ok);
    w25_ln_str(&ln, " ega=");
    w25_ln_u32(&ln, (unsigned long)ega_ok);
    w25_ln_str(&ln, " mno=");
    w25_ln_u32(&ln, (unsigned long)mno_ok);
    w25_ln_str(&ln, " mop=");
    w25_ln_u32(&ln, (unsigned long)mop_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " zcn=");
    w25_ln_u32(&ln, (unsigned long)zcn_ok);
    w25_ln_str(&ln, " zwk=");
    w25_ln_u32(&ln, (unsigned long)zwk_ok);
    w25_ln_str(&ln, " rp=");
    w25_ln_u32(&ln, (unsigned long)rp_ok);
    w25_ln_str(&ln, " und=");
    w25_ln_u32(&ln, (unsigned long)und_ok);
    w25_ln_str(&ln, " fr2=");
    w25_ln_u32(&ln, (unsigned long)fr2_ok);
    w25_ln_str(&ln, " ncn=");
    w25_ln_u32(&ln, (unsigned long)ncn_ok);
    w25_ln_str(&ln, " rm2=");
    w25_ln_u32(&ln, (unsigned long)rm2_ok);
    w25_ln_str(&ln, " rp2=");
    w25_ln_u32(&ln, (unsigned long)rp2_ok);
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
