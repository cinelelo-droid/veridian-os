/* w25-sysvmsq-init.c -- the w25-sysv-msq persona: a -nostdlib
 * static /init that self-drives the first SysV message-queue
 * IPC leg end-to-end inside the LDD guest and marks each stage
 * on COM1 under `veridian-ldd guest: w25sm|w25sn ...` (the
 * parent runs `w25sm`, the two forked children `w25sn`; the
 * vmm_smoke census counts one line per stage). The chain:
 *
 *   get   msgget(IPC_PRIVATE, IPC_CREAT|0600) -- the kernel
 *         mints the queue; -ENOSYS marks `fail get` verbatim
 *         and parks (the honest bound).
 *   snd   three msgsnd at mtypes 1/2/3 (payloads 10/10/12
 *         bytes) -- the send path fills the queue.
 *   typ   msgrcv(msgtyp=2) returns the type-2 message first
 *         though types 1 and 3 sit queued ahead/behind it --
 *         per-type selection, not head-of-queue.
 *   stt   msgctl(IPC_STAT) decodes the live msqid_ds: qnum==2,
 *         cbytes==22, lspid==1 (init sent them), qbytes live,
 *         ctime nonzero.
 *   e2b   a 64-byte type-4 payload queued, then msgrcv(msgsz=32,
 *         flags=0) -> -E2BIG and the message STAYS queued --
 *         the oversized-receive refusal.
 *   noe   the same receive with MSG_NOERROR returns rc=32 --
 *         the truncation path consumes the message.
 *   nwt   msgrcv(msgtyp=9|IPC_NOWAIT) on the {1,3} queue ->
 *         -ENOMSG: typed-empty, not queue-empty.
 *   frk   fork() -- child A inherits the msqid.
 *   arm   child A armed-emits, acks, then blocks in
 *         msgrcv(msgtyp=7) while the queue holds types {1,3}
 *         only -- a typed wait that cannot return early.
 *   syc   parent reads /proc/<pid>/syscall until it shows
 *         nr 70 -- the kernel's own proof the child is inside
 *         sys_msgrcv before the wake is sent (no blind sleep).
 *   rcv   parent's msgsnd(mtype=7, 11B) lands; child A's
 *         blocked receive returns it with the type tag intact.
 *   snw   parent's recorded send rc=0 (emitted post-ack: the
 *         parent never emits between the wake send and the
 *         child's ack, so COM1 stays single-writer).
 *   rp    parent wait4 reaps child A, status 0x900 (exit 9).
 *   lsp   msgctl(IPC_STAT): msg_lrpid == child A's pid and
 *         msg_rtime stamped -- the kernel recorded who
 *         received.
 *   fr2   fork() -- child B.
 *   brm   child B armed-emits, acks, then blocks in
 *         msgrcv(msgtyp=7) on the same queue.
 *   sc2   parent /proc/<pid>/syscall -> nr 70 again.
 *   drm   parent's msgctl(IPC_RMID) tears the queue out;
 *         child B's blocked msgrcv returns -EIDRM.
 *   rm2   parent's recorded IPC_RMID rc=0 (post-ack emit, the
 *         same single-writer rule as snw).
 *   rp2   parent wait4 reaps child B, status 0x800 (exit 8).
 *   rmv   post-removal: msgctl(IPC_STAT) on the dead id ->
 *         -EINVAL and msgsnd on it -> -EINVAL.
 *   all   the aggregate verdict line.
 *
 * Emit discipline ("census arms emit AFTER rc check"): a
 * counted `w25sm <stage>`/`w25sn <stage>` mark is emitted only
 * after the stage's rc check passed; a failed stage emits
 * `w25sm fail <stage>`/`w25sn fail <stage>` instead -- the
 * fail marks carry the observed rc/fields but structurally
 * cannot alias a stage needle, so an abort can never post
 * census=1 and no dead guard exclusions exist.
 *
 * Ordering: a go/ack pipe pair serializes the two emitters
 * (the w25-sysv-shm/w25-sysv-sem discipline): the child emits
 * only while the parent is parked on a blocking ack read --
 * EXCEPT the two wake stages, where the child is parked inside
 * the kernel itself: there the parent emits nothing between
 * its wake op (the type-7 send / the IPC_RMID) and the child's
 * post-wake emit, so wire order stays the causal order:
 *
 *   init < get < snd < typ < stt < e2b < noe < nwt < frk
 *     < arm < syc < rcv < snw < rp < lsp < fr2 < brm < sc2
 *     < drm < rm2 < rp2 < rmv < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-sysvsem.
 */
#include "w25-sysvmsq-uart.h"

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

/* Signed decimal for the errno read-outs: the -E2BIG/-ENOMSG/
 * -EIDRM/-EINVAL returns ARE the evidence, so they print
 * verbatim (-7, -42, -43, -22). */
static void sm_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

static int sm_text_eq(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

/* Fill {mtype, mtext[0..len)} and send one message. */
static long sm_send(long msqid, struct w25_msqbuf *tx,
                    long mtype, const char *text, long len)
{
    long i;
    tx->mtype = mtype;
    for (i = 0; i < len; i++)
        tx->mtext[i] = text[i];
    return w25_msgsnd(msqid, tx, (unsigned long)len, 0);
}

/* Build "/proc/<pid>/syscall" and read the live syscall number
 * the task sits in -- the in-kernel blocked-in-msgrcv proof
 * (GETZCNT's analog for a wait the msqid_ds cannot count).
 * Returns the parsed nr (70 expected), -1 on a non-numeric
 * state ("running"), -2 on io failure. */
static long sm_syscall_nr(long pid)
{
    char path[40];
    char buf[96];
    const char *pre = "/proc/";
    const char *suf = "/syscall";
    long fd, n, nr;
    int i;

    i = 0;
    while (*pre)
        path[i++] = *pre++;
    if (pid == 0) {
        path[i++] = '0';
    } else {
        char t[16];
        int k = 0;
        long v = pid;
        while (v) {
            t[k++] = (char)('0' + (v % 10));
            v /= 10;
        }
        while (k)
            path[i++] = t[--k];
    }
    while (*suf)
        path[i++] = *suf++;
    path[i] = 0;

    fd = w25_open(path, O_RDONLY, 0);
    if (fd < 0)
        return -2;
    n = w25_read((int)fd, buf, sizeof(buf) - 1);
    w25_close((int)fd);
    if (n <= 0)
        return -2;
    buf[n] = 0;
    if (buf[0] < '0' || buf[0] > '9')
        return -1; /* "running" -- inside no syscall */
    nr = 0;
    i = 0;
    while (buf[i] >= '0' && buf[i] <= '9')
        nr = nr * 10 + (buf[i++] - '0');
    return nr;
}

/* Poll /proc/<pid>/syscall until the child reports nr==70
 * (sys_msgrcv) or the bound trips; returns the last nr read. */
static long sm_wait_msgrcv(long pid)
{
    long nr = -2;
    int tries = 0;
    for (;;) {
        nr = sm_syscall_nr(pid);
        if (nr == 70 || ++tries > 400)
            break;
        w25_nanosleep(0, 5000000);
    }
    return nr;
}

/* Child A: go-gated emit, block in msgrcv(msgtyp=7) while the
 * queue holds only types {1,3}, take the parent's wake send,
 * ack, exit(9). Emissions only ever happen while the parent is
 * parked on a blocking ack read -- single-writer COM1. */
static void child_a(int go_r, int ack_w, long msqid)
{
    static struct w25_ln ln;
    static struct w25_msqbuf rx;
    char one = 0;
    long rc;

    ln.n = 0;

    /* Arm: tell the parent we are about to enter the typed
     * wait, ack, then block. /proc/<pid>/syscall is the
     * parent's proof we made it into the kernel's sleep. */
    w25_read(go_r, &one, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sn arm rc=1");
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    rx.mtype = 0;
    rc = w25_msgrcv(msqid, &rx, 64, 7, 0);
    if (rc == 11 && rx.mtype == 7 &&
        sm_text_eq(rx.mtext, "w25msq-wake", 11)) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sn rcv rc=11"
                        " mt=7 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sn fail rcv"
                        " rc=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " mt=");
        sm_ln_long(&ln, rx.mtype);
    }
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(9);
}

/* Child B: go-gated emit, block in msgrcv(msgtyp=7), get woken
 * -EIDRM by the parent's IPC_RMID, ack, exit(8). */
static void child_b(int go_r, int ack_w, long msqid)
{
    static struct w25_ln ln;
    static struct w25_msqbuf rx;
    char one = 0;
    long rc;

    ln.n = 0;

    w25_read(go_r, &one, 1);
    w25_ln_str(&ln, "veridian-ldd guest: w25sn brm rc=1");
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    rx.mtype = 0;
    rc = w25_msgrcv(msqid, &rx, 64, 7, 0);
    /* IPC_RMID woke the wait: rc must be -EIDRM (-43), the
     * only return a removal produces here (no signals ride
     * this persona). */
    if (rc == -W25_EIDRM) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sn drm rc=-43");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sn fail drm"
                        " rc=");
        sm_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    w25_write(ack_w, "a", 1);
    w25_exit_group(8);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_msqid_ds ds;
    static struct w25_msqbuf tx, rx;
    const char *m1 = "w25msq-one";     /* 10 */
    const char *m2 = "w25msq-two";     /* 10 */
    const char *m3 = "w25msq-three";   /* 12 */
    const char *mw = "w25msq-wake";    /* 11 */
    int go[2], ack[2];
    char ch;
    long msqid, rc, rc2, c, w, n, nr;
    int st = 0;
    int get_ok, snd_ok, typ_ok, stt_ok, e2b_ok, noe_ok;
    int nwt_ok, frk_ok, syc_ok, snw_ok, rp_ok, lsp_ok;
    int fr2_ok, sc2_ok, rm2_ok, rp2_ok, rmv_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25sm init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- get leg: kernel mints the queue --------------------
     * counted mark only after the rc check; a failure emits
     * `fail get` and parks (the honest ENOSYS bound). */
    msqid = w25_msgget(W25_IPC_PRIVATE, W25_IPC_CREAT | 0600);
    get_ok = msqid >= 0;
    if (get_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm get id=");
        sm_ln_long(&ln, msqid);
        w25_ln_flush(&ln);
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail get"
                        " rc=");
        sm_ln_long(&ln, msqid);
        w25_ln_flush(&ln);
        park();
    }

    /* --- snd leg: three sends at types 1/2/3 ---------------- */
    rc = sm_send(msqid, &tx, 1, m1, 10);
    rc2 = sm_send(msqid, &tx, 2, m2, 10);
    n = sm_send(msqid, &tx, 3, m3, 12);
    snd_ok = rc == 0 && rc2 == 0 && n == 0;
    if (snd_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm snd r0=0"
                        " r1=0 r2=0 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail snd"
                        " r0=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " r1=");
        sm_ln_long(&ln, rc2);
        w25_ln_str(&ln, " r2=");
        sm_ln_long(&ln, n);
    }
    w25_ln_flush(&ln);

    /* --- typ leg: per-type selection -------------------------
     * the queue holds types {1,2,3} in that send order; a
     * msgtyp=2 receive pulls the MIDDLE type out first --
     * FIFO inside the type, ordered across none. */
    rx.mtype = 0;
    rc = w25_msgrcv(msqid, &rx, 64, 2, 0);
    typ_ok = rc == 10 && rx.mtype == 2 &&
             sm_text_eq(rx.mtext, "w25msq-two", 10);
    if (typ_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm typ rc=10"
                        " mt=2 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail typ"
                        " rc=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " mt=");
        sm_ln_long(&ln, rx.mtype);
    }
    w25_ln_flush(&ln);

    /* --- stt leg: IPC_STAT decodes the live msqid_ds --------
     * after `typ`, the queue holds types {1,3}: qnum==2,
     * cbytes==22, lspid==1 (init sent), ctime nonzero. */
    rc = w25_msgctl(msqid, W25_IPC_STAT, (unsigned long)&ds);
    stt_ok = rc == 0 && ds.msg_qnum == 2 && ds.msg_cbytes == 22 &&
             ds.msg_lspid == 1 && ds.msg_ctime != 0 &&
             ds.msg_qbytes != 0;
    if (stt_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm stt rc=0"
                        " qn=2 cb=22 lsp=1 qb=");
        w25_ln_u32(&ln, ds.msg_qbytes);
        w25_ln_str(&ln, " ct=1 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail stt"
                        " rc=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " qn=");
        sm_ln_long(&ln, rc == 0 ? (long)ds.msg_qnum : -1);
        w25_ln_str(&ln, " cb=");
        sm_ln_long(&ln, rc == 0 ? (long)ds.msg_cbytes : -1);
    }
    w25_ln_flush(&ln);

    /* --- e2b leg: the oversized-receive refusal --------------
     * queue a 64-byte type-4 payload; msgrcv(msgsz=32, no
     * MSG_NOERROR) must refuse -E2BIG and leave it queued. */
    tx.mtype = 4;
    for (n = 0; n < 64; n++)
        tx.mtext[n] = (char)('A' + (n % 26));
    n = w25_msgsnd(msqid, &tx, 64, 0);
    rx.mtype = 0;
    rc = w25_msgrcv(msqid, &rx, 32, 4, 0);
    e2b_ok = n == 0 && rc == -W25_E2BIG;
    if (e2b_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm e2b rc=-7"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail e2b"
                        " sn=");
        sm_ln_long(&ln, n);
        w25_ln_str(&ln, " rc=");
        sm_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- noe leg: MSG_NOERROR truncation ----------------------
     * the same 64-byte type-4 message, msgsz=32 + MSG_NOERROR:
     * returns 32 (truncated) and consumes it -- queue back to
     * types {1,3} alone. */
    rx.mtype = 0;
    rc = w25_msgrcv(msqid, &rx, 32, 4, W25_MSG_NOERROR);
    noe_ok = rc == 32 && rx.mtype == 4;
    if (noe_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm noe rc=32"
                        " mt=4 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail noe"
                        " rc=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " mt=");
        sm_ln_long(&ln, rx.mtype);
    }
    w25_ln_flush(&ln);

    /* --- nwt leg: IPC_NOWAIT on an absent type ----------------
     * types {1,3} sit queued but a msgtyp=9 receive must
     * answer -ENOMSG, not block and not steal another type. */
    rc = w25_msgrcv(msqid, &rx, 64, 9, W25_IPC_NOWAIT);
    nwt_ok = rc == -W25_ENOMSG;
    if (nwt_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm nwt rc=-42"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail nwt"
                        " rc=");
        sm_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- rendezvous pipes + fork A --------------------------- */
    if (w25_pipe(go) < 0 || w25_pipe(ack) < 0) {
        w25_mark("veridian-ldd guest: w25sm fail pipe\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25sm fail frk\n");
        park();
    }
    if (c == 0)
        child_a(go[0], ack[1], msqid);
    frk_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25sm frk rc=");
    sm_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* Release child A to its arm emit + typed block; the ack
     * lands once the mark is on the wire -- then the syscall
     * file provably samples the parked receiver (no blind
     * sleep): nr 70 is sys_msgrcv. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    nr = sm_wait_msgrcv(c);
    syc_ok = nr == 70;
    if (syc_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm syc nr=70"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail syc"
                        " nr=");
        sm_ln_long(&ln, nr);
    }
    w25_ln_flush(&ln);

    /* Land the type-7 wake message: the child's typed receive
     * completes the instant this send lands. Emit NOTHING
     * between here and the child's ack -- the woken child owns
     * COM1 for its rcv mark. On a send failure, RMID unsticks
     * the child so the chain still reports instead of wedging. */
    rc = sm_send(msqid, &tx, 7, mw, 11);
    snw_ok = rc == 0;
    if (!snw_ok)
        w25_msgctl(msqid, W25_IPC_RMID, 0); /* unstick the child */
    w25_read(ack[0], &ch, 1);
    if (snw_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm snw rc=0"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail snw"
                        " rc=");
        sm_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- rp leg: reap child A; xst 9 is its verdict byte ---- */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rp_ok = (w == c) && exited && xst == 9;
        if (rp_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25sm rp rc=");
            sm_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=9");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25sm fail rp"
                            " rc=");
            sm_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }

    /* --- lsp leg: the kernel recorded the receiver -----------
     * IPC_STAT after the wake: msg_lrpid is child A's pid and
     * msg_rtime is stamped; qnum still 2 (types {1,3}). */
    rc = w25_msgctl(msqid, W25_IPC_STAT, (unsigned long)&ds);
    lsp_ok = rc == 0 && ds.msg_lrpid == (int)c &&
             ds.msg_rtime != 0 && ds.msg_qnum == 2;
    if (lsp_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm lsp rc=0"
                        " lr=");
        sm_ln_long(&ln, c);
        w25_ln_str(&ln, " rt=1 qn=2 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail lsp"
                        " rc=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " lr=");
        sm_ln_long(&ln, rc == 0 ? (long)ds.msg_lrpid : -1);
        w25_ln_str(&ln, " qn=");
        sm_ln_long(&ln, rc == 0 ? (long)ds.msg_qnum : -1);
    }
    w25_ln_flush(&ln);

    /* --- fork B: the blocked-receive / IPC_RMID pair -------- */
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25sm fail fr2\n");
        park();
    }
    if (c == 0)
        child_b(go[0], ack[1], msqid);
    fr2_ok = 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25sm fr2 rc=");
    sm_ln_long(&ln, c);
    w25_ln_str(&ln, " child=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_flush(&ln);

    /* Release child B to its brm emit + blocking receive;
     * /proc/<pid>/syscall nr 70 proves it parked inside
     * sys_msgrcv before the removal. */
    w25_write(go[1], "g", 1);
    w25_read(ack[0], &ch, 1);

    nr = sm_wait_msgrcv(c);
    sc2_ok = nr == 70;
    if (sc2_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm sc2 nr=70"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail sc2"
                        " nr=");
        sm_ln_long(&ln, nr);
    }
    w25_ln_flush(&ln);

    /* Remove the queue out from under the parked receive:
     * IPC_RMID wakes it with -EIDRM. Record the rc but emit
     * nothing until the child's `drm` mark lands on the wire
     * -- single-writer COM1 again. On an RMID failure a type-7
     * send unsticks the child so the chain still reports. */
    rc = w25_msgctl(msqid, W25_IPC_RMID, 0);
    rm2_ok = rc == 0;
    if (!rm2_ok)
        sm_send(msqid, &tx, 7, mw, 11); /* unstick the child */
    w25_read(ack[0], &ch, 1);
    if (rm2_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm rm2 rc=0"
                        " ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail rm2"
                        " rc=");
        sm_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);

    /* --- rp2 leg: reap child B; xst 8 is its verdict byte --- */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w > 0 && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        rp2_ok = (w == c) && exited && xst == 8;
        if (rp2_ok) {
            w25_ln_str(&ln, "veridian-ldd guest: w25sm rp2 rc=");
            sm_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
            w25_ln_str(&ln, " xst=8");
        } else {
            w25_ln_str(&ln, "veridian-ldd guest: w25sm fail rp2"
                            " rc=");
            sm_ln_long(&ln, w);
            w25_ln_str(&ln, " st=");
            w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        }
        w25_ln_flush(&ln);
    }

    /* --- rmv leg: the dead id refuses every op --------------
     * IPC_STAT on the removed queue -> -EINVAL; msgsnd on it
     * -> -EINVAL (not a stale success, not -EIDRM -- the id
     * itself is gone). */
    rc = w25_msgctl(msqid, W25_IPC_STAT, (unsigned long)&ds);
    rc2 = w25_msgsnd(msqid, &tx, 11, W25_IPC_NOWAIT);
    rmv_ok = rc == -W25_EINVAL && rc2 == -W25_EINVAL;
    if (rmv_ok) {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm rmv st=-22"
                        " sn=-22 ok=1");
    } else {
        w25_ln_str(&ln, "veridian-ldd guest: w25sm fail rmv"
                        " st=");
        sm_ln_long(&ln, rc);
        w25_ln_str(&ln, " sn=");
        sm_ln_long(&ln, rc2);
    }
    w25_ln_flush(&ln);

    ok = get_ok && snd_ok && typ_ok && stt_ok && e2b_ok &&
         noe_ok && nwt_ok && frk_ok && syc_ok && snw_ok &&
         rp_ok && lsp_ok && fr2_ok && sc2_ok && rm2_ok &&
         rp2_ok && rmv_ok;
    /* Every `all` field derives from a recorded stage -- one
     * emission per stage is what the census counts; the child
     * verdicts ride their own `w25sn` marks. */
    w25_ln_str(&ln, "veridian-ldd guest: w25sm all get=");
    w25_ln_u32(&ln, (unsigned long)get_ok);
    w25_ln_str(&ln, " snd=");
    w25_ln_u32(&ln, (unsigned long)snd_ok);
    w25_ln_str(&ln, " typ=");
    w25_ln_u32(&ln, (unsigned long)typ_ok);
    w25_ln_str(&ln, " stt=");
    w25_ln_u32(&ln, (unsigned long)stt_ok);
    w25_ln_str(&ln, " e2b=");
    w25_ln_u32(&ln, (unsigned long)e2b_ok);
    w25_ln_str(&ln, " noe=");
    w25_ln_u32(&ln, (unsigned long)noe_ok);
    w25_ln_str(&ln, " nwt=");
    w25_ln_u32(&ln, (unsigned long)nwt_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " syc=");
    w25_ln_u32(&ln, (unsigned long)syc_ok);
    w25_ln_str(&ln, " snw=");
    w25_ln_u32(&ln, (unsigned long)snw_ok);
    w25_ln_str(&ln, " rp=");
    w25_ln_u32(&ln, (unsigned long)rp_ok);
    w25_ln_str(&ln, " lsp=");
    w25_ln_u32(&ln, (unsigned long)lsp_ok);
    w25_ln_str(&ln, " fr2=");
    w25_ln_u32(&ln, (unsigned long)fr2_ok);
    w25_ln_str(&ln, " sc2=");
    w25_ln_u32(&ln, (unsigned long)sc2_ok);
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
