/* w25-process-vm-init -- the guest-side cross-process-memory
 * (process_vm_readv/process_vm_writev) driver for the
 * w25-process-vm lane. Runs as /init inside the packed cpio
 * (the w25 family precedent: a tiny static -nostdlib persona,
 * no busybox). No process_vm_* mark exists anywhere in the
 * tree -- the guest's remote-iovec copy path is unexercised
 * until this persona. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   frk   pipe pair + fork(): the child fills its own 64-byte
 *         buffer with the lane pattern, posts {buf, scratch,
 *         word0} down the ctl pipe (the address the parent's
 *         read aims at CAME from the child -- never a shared
 *         assumption), then parks on the go pipe's read.
 *   red   the parent's process_vm_readv copies the child's
 *         live buffer into the parent's own: rc==len and every
 *         byte identical to the recomputed pattern, the
 *         child-reported word0 echoed back verbatim.
 *   wrt   process_vm_writev installs the parent's 64-byte
 *         payload into the child's scratch buffer: rc==len.
 *   efa   the remote-side honest bound: an unmapped remote
 *         base (0x2000, below the child's lowest map) earns
 *         -EFAULT verbatim while the child still lives.
 *   ovz   the oversized bound: a 1 MiB remote request stops at
 *         the child's first unmapped page -- partial rc or an
 *         error, recorded verbatim either way (the first 64
 *         bytes still pattern-match when rc >= len).
 *   obs   the parent's go byte releases the child; it re-reads
 *         its OWN scratch and posts the observed 64 bytes down
 *         the ctl pipe -- the parent prints the child's view:
 *         the remote write is confirmed from inside the
 *         tracee, never from the parent's copy.
 *   xit   wait4 reaps the child's exit-6 status verbatim.
 *   esr   the dead-pid bound: the reaped child's pid answers
 *         -ESRCH verbatim on a fresh process_vm_readv.
 *   cnt   the leg ledger: bytes read / bytes written.
 *   all   aggregate; park.
 *
 * Single-writer COM1 discipline: the child NEVER writes the
 * UART -- its reports ride the ctl pipe, its readiness rides
 * blocking reads; every counted `w25pv <stage>` mark is the
 * parent's own, emitted AFTER the stage's rc check (a failed
 * stage emits `w25pv fail <stage>` whose fields record the
 * observed rc but which structurally cannot alias a stage
 * needle -- the w25-ptrace convention). Wire order is the
 * causal order:
 *
 *   ini < frk < red < wrt < efa < ovz < obs < xit < esr <
 *   cnt < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-ptrace/w25-sysvmsq.
 */
#include "w25-process-vm-uart.h"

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

/* Signed decimal for the errno read-outs: the -ESRCH/-EFAULT
 * refusals ARE the evidence, so they print verbatim (-3, -14). */
static void pv_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* 16-hex field for the addresses and word values -- the remote
 * read's byte-exactness and the scratch's child-observed value
 * print every digit. */
static void pv_ln_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

#define W25PV_LEN 64          /* the child buffer's byte count */
#define W25PV_OVZ 0x100000UL  /* the oversized bound's ask: 1
                               * MiB from the child's buffer
                               * base stops at its first
                               * unmapped page -- partial rc or
                               * error, never the full ask */
#define W25PV_BOGUS 0x2000UL  /* the remote bound's base: below
                               * the child's lowest map -- the
                               * kernel's -EFAULT answer */

/* The read pattern the child installs and the parent's copy
 * must match byte-for-byte; recomputed, never carried. */
static unsigned char w25pv_pat(unsigned long i)
{
    return (unsigned char)(0x40 + i);
}

/* The write payload's bytes -- a different formula than the
 * read pattern so the obs leg's byte-exact match cannot be a
 * stale-read coincidence. */
static unsigned char w25pv_pay(unsigned long i)
{
    return (unsigned char)(0xa0 + i);
}

/* The child's own buffers -- both live in this persona's .bss,
 * their addresses published to the parent down the ctl pipe
 * (the remote iov bases are child-reported, never fabricated
 * on the parent's side). */
static volatile unsigned char w25pv_buf[W25PV_LEN];
static volatile unsigned char w25pv_scratch[W25PV_LEN];

/* Child: fill the read buffer, publish {buf, scratch, word0}
 * down the ctl pipe (24 bytes), park on the go pipe's read,
 * then re-read the scratch the parent was aimed at and post
 * its observed bytes back down the ctl pipe. exit 6. COM1 is
 * never touched here -- the parent owns the wire. */
static void pv_child(int ctl_w, int go_r)
{
    unsigned long msg[3];
    char ch;
    long i;

    for (i = 0; i < W25PV_LEN; i++)
        w25pv_buf[i] = w25pv_pat((unsigned long)i);
    msg[0] = (unsigned long)w25pv_buf;
    msg[1] = (unsigned long)w25pv_scratch;
    msg[2] = ((volatile unsigned long *)w25pv_buf)[0];
    w25_write(ctl_w, (const char *)msg, 24);

    /* Park until the parent's remote read + write + bound legs
     * have all landed; the go byte is the release. */
    if (w25_read(go_r, &ch, 1) != 1)
        w25_exit_group(5);

    /* The parent's writev landed in MY scratch while I slept --
     * post the observed 64 bytes verbatim; the parent's `obs`
     * verdict is this byte-exact compare. */
    w25_write(ctl_w, (const char *)w25pv_scratch, W25PV_LEN);
    w25_exit_group(6);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char rbuf[W25PV_LEN];
    static unsigned char pay[W25PV_LEN];
    static unsigned char ovzbuf[65536]; /* the oversized leg's
                                         * local landing --
                                         * generous so the
                                         * REMOTE side's first
                                         * unmapped page is the
                                         * bound the mark
                                         * records */
    static struct w25pv_iovec liov, riov;
    unsigned long msg[3];
    unsigned long obs[W25PV_LEN / 8];
    int ctl[2], go[2];
    char gob = 'g';
    long c, w, rc;
    unsigned long buf_addr, scr_addr, word0;
    long rd_bytes = 0, wr_bytes = 0;
    long mm, i;
    int st = 0;
    int ini_ok, frk_ok, red_ok, wrt_ok, efa_ok, ovz_ok;
    int obs_ok, xit_ok, esr_ok, cnt_ok, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ----------------------------------------------------
     * pid/ppid identity of the persona as /init. */
    ini_ok = w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_flush(&ln);

    /* --- frk: pipe pair + fork + the child's report -------------
     * ctl carries child->parent ({buf, scratch, word0} = 24
     * bytes), go carries the parent's release byte. The remote
     * iov bases the legs use are child-reported, so a fork that
     * never produced the report cannot pass the stage. */
    if (w25_pipe(ctl) < 0 || w25_pipe(go) < 0) {
        w25_mark("veridian-ldd guest: w25pv fail pipe\n");
        park();
    }
    c = w25_fork();
    if (c < 0) {
        w25_mark("veridian-ldd guest: w25pv fail frk\n");
        park();
    }
    if (c == 0) {
        w25_close(ctl[0]);
        w25_close(go[1]);
        pv_child(ctl[1], go[0]);
    }
    w25_close(ctl[1]);
    w25_close(go[0]);

    msg[0] = msg[1] = msg[2] = 0;
    rc = w25_read(ctl[0], (char *)msg, 24);
    if (rc != 24) {
        w25_ln_str(&ln, "veridian-ldd guest: w25pv fail frk"
                        " rd=");
        pv_ln_long(&ln, rc);
        w25_ln_flush(&ln);
        park();
    }
    buf_addr = msg[0];
    scr_addr = msg[1];
    word0 = msg[2];
    {
        unsigned long exp0 = 0;
        for (i = 7; i >= 0; i--)
            exp0 = (exp0 << 8) | w25pv_pat((unsigned long)i);
        frk_ok = c > 1 && buf_addr != 0 && scr_addr != 0 &&
                 word0 == exp0;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25pv frk pid=");
    w25_ln_u32(&ln, (unsigned long)c);
    w25_ln_str(&ln, " a=0x");
    pv_ln_hex16(&ln, buf_addr);
    w25_ln_str(&ln, " s=0x");
    pv_ln_hex16(&ln, scr_addr);
    w25_ln_str(&ln, " w=0x");
    pv_ln_hex16(&ln, word0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_flush(&ln);
    if (!frk_ok)
        park(); /* no verified remote target -- the bound. */

    /* --- red: process_vm_readv byte-exact -----------------------
     * the child's live buffer copied into the parent's own
     * rbuf: rc must be the full 64 and every byte must match
     * the recomputed pattern; v= prints the read-back word0 so
     * the wire carries the actual observed bytes. */
    for (i = 0; i < W25PV_LEN; i++)
        rbuf[i] = 0;
    liov.iov_base = rbuf;
    liov.iov_len = W25PV_LEN;
    riov.iov_base = (void *)buf_addr;
    riov.iov_len = W25PV_LEN;
    rc = w25pv_readv(c, &liov, 1, &riov, 1);
    mm = 0;
    if (rc == W25PV_LEN) {
        for (i = 0; i < W25PV_LEN; i++)
            if (rbuf[i] != w25pv_pat((unsigned long)i))
                mm++;
        if (((unsigned long *)rbuf)[0] != word0)
            mm++;
    }
    red_ok = rc == W25PV_LEN && mm == 0;
    rd_bytes += rc > 0 ? rc : 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv red a=0x");
    pv_ln_hex16(&ln, buf_addr);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, W25PV_LEN);
    w25_ln_str(&ln, " rc=");
    pv_ln_long(&ln, rc);
    w25_ln_str(&ln, " mm=");
    pv_ln_long(&ln, mm);
    w25_ln_str(&ln, " v=0x");
    pv_ln_hex16(&ln, ((unsigned long *)rbuf)[0]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)red_ok);
    w25_ln_flush(&ln);

    /* --- wrt: process_vm_writev lands in the child ---------------
     * the parent's payload written into the child's scratch --
     * the child-observed read-back rides the obs leg. */
    for (i = 0; i < W25PV_LEN; i++)
        pay[i] = w25pv_pay((unsigned long)i);
    liov.iov_base = pay;
    liov.iov_len = W25PV_LEN;
    riov.iov_base = (void *)scr_addr;
    riov.iov_len = W25PV_LEN;
    rc = w25pv_writev(c, &liov, 1, &riov, 1);
    wr_bytes += rc > 0 ? rc : 0;
    wrt_ok = rc == W25PV_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv wrt a=0x");
    pv_ln_hex16(&ln, scr_addr);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, W25PV_LEN);
    w25_ln_str(&ln, " rc=");
    pv_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)wrt_ok);
    w25_ln_flush(&ln);

    /* --- efa: the bogus-remote bound -----------------------------
     * the child still parks on the go pipe; a remote base
     * below its lowest map must earn -EFAULT verbatim. */
    liov.iov_base = rbuf;
    liov.iov_len = W25PV_LEN;
    riov.iov_base = (void *)W25PV_BOGUS;
    riov.iov_len = W25PV_LEN;
    rc = w25pv_readv(c, &liov, 1, &riov, 1);
    efa_ok = rc == -W25PV_EFAULT;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv efa a=0x");
    pv_ln_hex16(&ln, W25PV_BOGUS);
    w25_ln_str(&ln, " rc=");
    pv_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)efa_ok);
    w25_ln_flush(&ln);

    /* --- ovz: the oversized bound --------------------------------
     * a 1 MiB remote ask from the child's buffer base: the
     * copy stops at its first unmapped page -- a partial rc or
     * an error, the kernel's honest answer either way. When
     * the partial covers the pattern region those bytes still
     * match. */
    for (i = 0; i < 64; i++)
        ovzbuf[i] = 0;
    liov.iov_base = ovzbuf;
    liov.iov_len = W25PV_OVZ;
    riov.iov_base = (void *)buf_addr;
    riov.iov_len = W25PV_OVZ;
    rc = w25pv_readv(c, &liov, 1, &riov, 1);
    mm = -1;
    if (rc >= W25PV_LEN) {
        mm = 0;
        for (i = 0; i < W25PV_LEN; i++)
            if (ovzbuf[i] != w25pv_pat((unsigned long)i))
                mm++;
    }
    /* honest bound: a partial count or an error -- never the
     * full 1 MiB ask. */
    ovz_ok = rc < (long)W25PV_OVZ && (mm <= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25pv ovz n=");
    w25_ln_u32(&ln, W25PV_OVZ);
    w25_ln_str(&ln, " rc=");
    pv_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ovz_ok);
    w25_ln_flush(&ln);

    /* --- obs: the child-observed write ----------------------------
     * the go byte releases the child; it re-reads its OWN
     * scratch and posts the observed 64 bytes down the ctl
     * pipe -- the parent's verdict is the byte-exact compare
     * against the payload it wrote, and the observed bytes are
     * what lands on the wire (the child's view, not the
     * parent's). */
    for (i = 0; i < W25PV_LEN / 8; i++)
        obs[i] = 0;
    w25_write(go[1], &gob, 1);
    rc = w25_read(ctl[0], (char *)obs, W25PV_LEN);
    mm = 0;
    if (rc == W25PV_LEN) {
        for (i = 0; i < W25PV_LEN; i++)
            if (((unsigned char *)obs)[i] !=
                w25pv_pay((unsigned long)i))
                mm++;
    }
    obs_ok = rc == W25PV_LEN && mm == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv obs rd=");
    pv_ln_long(&ln, rc);
    w25_ln_str(&ln, " mm=");
    pv_ln_long(&ln, mm);
    w25_ln_str(&ln, " v=0x");
    pv_ln_hex16(&ln, obs[0]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)obs_ok);
    w25_ln_flush(&ln);

    /* --- xit: wait4 reaps the child -------------------------------
     * exit status 6 verbatim (st=0x600) -- the released child
     * ran its read-back to completion and exited on its own. */
    w = w25_wait4(c, &st, 0);
    {
        int exited = (w == c && (st & 0x7f) == 0);
        int xst = exited ? ((st >> 8) & 0xff) : 0;
        xit_ok = exited && xst == 6;
        w25_ln_str(&ln, "veridian-ldd guest: w25pv xit st=");
        w25_ln_hex8(&ln, (unsigned long)(unsigned int)st);
        w25_ln_str(&ln, " xst=");
        pv_ln_long(&ln, xst);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)xit_ok);
        w25_ln_flush(&ln);
    }

    /* --- esr: the dead-pid bound ----------------------------------
     * the child's pid was reaped above -- a fresh readv on it
     * must answer -ESRCH verbatim. */
    liov.iov_base = rbuf;
    liov.iov_len = W25PV_LEN;
    riov.iov_base = (void *)buf_addr;
    riov.iov_len = W25PV_LEN;
    rc = w25pv_readv(c, &liov, 1, &riov, 1);
    esr_ok = rc == -W25PV_ESRCH;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv esr rc=");
    pv_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)esr_ok);
    w25_ln_flush(&ln);

    w25_close(go[1]);
    w25_close(ctl[0]);

    /* --- cnt: the leg ledger --------------------------------------
     * bytes moved across the remote-iovec boundary: the red
     * leg's full read + the wrt leg's full write. */
    cnt_ok = rd_bytes == W25PV_LEN && wr_bytes == W25PV_LEN;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv cnt rd=");
    pv_ln_long(&ln, rd_bytes);
    w25_ln_str(&ln, " wr=");
    pv_ln_long(&ln, wr_bytes);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded stage. */
    ok = ini_ok && frk_ok && red_ok && wrt_ok && efa_ok &&
         ovz_ok && obs_ok && xit_ok && esr_ok && cnt_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25pv all ini=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " frk=");
    w25_ln_u32(&ln, (unsigned long)frk_ok);
    w25_ln_str(&ln, " red=");
    w25_ln_u32(&ln, (unsigned long)red_ok);
    w25_ln_str(&ln, " wrt=");
    w25_ln_u32(&ln, (unsigned long)wrt_ok);
    w25_ln_str(&ln, " efa=");
    w25_ln_u32(&ln, (unsigned long)efa_ok);
    w25_ln_str(&ln, " ovz=");
    w25_ln_u32(&ln, (unsigned long)ovz_ok);
    w25_ln_str(&ln, " obs=");
    w25_ln_u32(&ln, (unsigned long)obs_ok);
    w25_ln_str(&ln, " xit=");
    w25_ln_u32(&ln, (unsigned long)xit_ok);
    w25_ln_str(&ln, " esr=");
    w25_ln_u32(&ln, (unsigned long)esr_ok);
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
