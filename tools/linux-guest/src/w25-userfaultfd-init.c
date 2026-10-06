/* w25-userfaultfd-init -- the guest-side userfaultfd(2) driver
 * for the w25-userfaultfd lane. Runs as /init inside the packed
 * cpio (the w25 family precedent: a tiny static -nostdlib
 * persona, no busybox). No userfaultfd mark exists anywhere in
 * the tree -- the kernel's post-fault user-resolution path is
 * unexercised until this persona (the w14-userfault-thread7 row
 * was the KERNEL USERFAULT park teardown, a different surface
 * entirely). The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   ffd   userfaultfd(O_CLOEXEC | UFFD_USER_MODE_ONLY) -- the
 *         real fd minted by nr 323.
 *   api   UFFDIO_API handshake: api=0xaa in and out, features
 *         UFFD_FEATURE_THREAD_ID requested; the ioctls bitmask
 *         the kernel writes back (REGISTER|UNREGISTER|API bits)
 *         and the granted features print verbatim.
 *   map   a private anonymous MAP range (2 pages) -- the pages
 *         stay unpopulated until faulted; MAP_PRIVATE|ANON is
 *         the MISSING-mode class.
 *   reg   UFFDIO_REGISTER mode=MISSING over the whole range; the
 *         range's supported-ioctls bitmask prints verbatim.
 *   thr   clone() the faulting child with the NPTL create set
 *         (CLONE_VM|FS|FILES|SIGHAND|SYSVSEM|THREAD|PARENT_
 *         SETTID|CHILD_CLEARTID -- minus SETTLS): shared mm, own
 *         stack, the create-time tid store lands in the join
 *         word, and the child's sys_exit clears it and wakes the
 *         futex. The child publishes its own gettid into the
 *         shared record, then reads page0 word0 -- inside a
 *         MISSING-registered range the read blocks in the
 *         kernel's uffd wait, no SIGSEGV, no zero-fill.
 *   ev1   the monitor's blocking read(uffd) returns
 *         UFFD_EVENT_PAGEFAULT (0x12) with the fault address =
 *         page0 and ptid = the child's tid -- the event names
 *         the FAULTING thread.
 *   cp1   UFFDIO_COPY dst=page0 src=the persona's pattern page
 *         (len 4096, mode 0) installs a real page with known
 *         bytes and wakes the parked faulting thread; copy=4096
 *         returns verbatim.
 *   ev2   the child resumes INTO its next read -- page1 of the
 *         range -- which faults again; the second PAGEFAULT
 *         event lands with the second page's address.
 *   cp2   UFFDIO_COPY installs the second pattern page.
 *   bnd   the refusal door: UFFDIO_COPY aimed at an address
 *         past the registered range earns the kernel's verbatim
 *         errno -- never a fabricated success.
 *   obs   the join: the parent futex-waits the child's ctid
 *         word to 0 (the kernel's CHILD_CLEARTID store + wake),
 *         then prints the child's OWN record -- tid, the two
 *         resumed read-backs v0/v1 (byte-exact against the
 *         installed pattern words).
 *   unr   UFFDIO_UNREGISTER {base, 8192} tears the watch down.
 *   clo   close(uffd) + munmap the range and the child stack.
 *   cnt   the leg ledger: events seen + bytes installed.
 *   all   aggregate; park.
 *
 * Single-writer COM1 discipline: the child NEVER writes the
 * UART -- its whole evidence rides the shared record (which the
 * parent prints after the join); every counted `w25uf <stage>`
 * mark emits AFTER its own rc check. Wire order is the causal
 * order -- ev1 exists only while the child's fault is parked,
 * cp1 is what resumes it:
 *
 *   ini < ffd < api < map < reg < thr < ev1 < cp1 < ev2 < cp2
 *       < bnd < obs < unr < clo < cnt < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-ptrace/w25-sysvmsq.
 */
#include "w25-userfaultfd-uart.h"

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

/* Signed decimal for the errno read-outs: the -ENOENT/-EINVAL
 * answers ARE the evidence, so they print verbatim (-2, -22). */
static void uf_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* 16-hex field for the addresses and bit masks the wire
 * carries. */
static void uf_ln_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

#define W25UF_LEN  8192   /* the watched range: two pages */
#define W25UF_PG   4096   /* one page per fault/copy leg */
#define W25UF_STK  65536  /* the faulting thread's stack */

/* The installed pages' byte patterns -- page p's word0 is the
 * LE u64 of bytes 0x40+p*8.. so the child's read-back is a
 * byte-exact verdict, never a stale read. */
static unsigned char w25uf_pat(unsigned long p, unsigned long i)
{
    return (unsigned char)(0x40 + p * 8 + i);
}

/* The shared record the child fills and the parent prints --
 * CLONE_VM makes .bss common to both threads. join tid word,
 * the child's own gettid, and the two resumed read-backs. */
struct w25uf_rec {
    volatile int tid_word; /* clone ptid/ctid -- kernel stores
                          * the tid at create and clears it at
                          * the child's exit */
    volatile long tid;     /* the child's gettid() */
    volatile int phase;    /* 1 = child ran (pre-fault record),
                          * 2 = both read-backs recorded */
    volatile unsigned long v0;
    volatile unsigned long v1;
};
static volatile struct w25uf_rec w25uf_rec;
static volatile unsigned long w25uf_base;

/* The faulting child: publish its own tid, then read page0
 * word0 -- an unpopulated page inside a MISSING-registered
 * range, so the read parks IN the kernel's uffd wait until the
 * monitor's UFFDIO_COPY installs the page. The resumed read
 * lands the installed bytes verbatim; page1's read repeats the
 * round. sys_exit (nr 60) ends THIS thread -- never the group --
 * and the CHILD_CLEARTID store+wake is the parent's join. COM1
 * is never touched here -- the parent owns the wire. */
static void uf_child(void)
{
    volatile unsigned long *p;

    w25uf_rec.tid = w25uf_gettid();
    w25uf_rec.phase = 1;
    p = (volatile unsigned long *)w25uf_base;
    w25uf_rec.v0 = p[0];
    w25uf_rec.v1 = *(volatile unsigned long *)(w25uf_base + W25UF_PG);
    w25uf_rec.phase = 2;
    w25uf_exit_thread(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char pg0[W25UF_PG], pg1[W25UF_PG];
    struct w25uf_api api;
    struct w25uf_register reg;
    struct w25uf_copy cpy;
    struct w25uf_msg msg;
    unsigned long i;
    long rc, fd, base, stk;
    long thr = 0;
    long ev_seen = 0, cp_bytes = 0;
    int ini_ok, ffd_ok, api_ok, map_ok, reg_ok, thr_ok;
    int ev1_ok, cp1_ok, ev2_ok, cp2_ok, bnd_ok;
    int obs_ok, unr_ok, clo_ok, cnt_ok, ok;
    long rd;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ----------------------------------------------------
     * pid/ppid identity of the persona as /init. */
    ini_ok = w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_flush(&ln);

    /* --- ffd: the real fd ----------------------------------------
     * userfaultfd(O_CLOEXEC|UFFD_USER_MODE_ONLY) -- nr 323 mints
     * the fd the whole leg rides. USER_MODE_ONLY is the post-5.11
     * unprivileged door; the root persona holds CAP_SYS_PTRACE
     * either way, so the flag proves the modern door. */
    fd = w25uf_userfaultfd(W25UF_O_CLOEXEC | W25UF_USER_MODE_ONLY);
    ffd_ok = fd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf ffd fd=");
    uf_ln_long(&ln, fd);
    w25_ln_str(&ln, " fl=0x");
    uf_ln_hex16(&ln, W25UF_O_CLOEXEC | W25UF_USER_MODE_ONLY);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ffd_ok);
    w25_ln_flush(&ln);
    if (!ffd_ok)
        park(); /* no fd -- the whole chain is dead; park. */

    /* --- api: UFFDIO_API handshake --------------------------------
     * api=0xaa both directions, THREAD_ID requested; the kernel
     * writes back the granted features + the supported-ioctls
     * bitmask (REGISTER bit0, UNREGISTER bit1, API bit63). */
    api.api = W25UF_API;
    api.features = W25UF_FEATURE_THREAD_ID;
    api.ioctls = 0;
    rc = w25_ioctl((int)fd, W25UF_UFFDIO_API, &api);
    api_ok = rc == 0 && api.api == W25UF_API &&
             (api.ioctls & W25UF_BIT_REGISTER) != 0 &&
             (api.ioctls & W25UF_BIT_UNREGISTER) != 0 &&
             (api.ioctls & W25UF_BIT_API) != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf api rc=");
    uf_ln_long(&ln, rc);
    w25_ln_str(&ln, " io=0x");
    uf_ln_hex16(&ln, api.ioctls);
    w25_ln_str(&ln, " ft=0x");
    uf_ln_hex16(&ln, api.features);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)api_ok);
    w25_ln_flush(&ln);
    if (!api_ok)
        park();

    /* --- map: the watched range -----------------------------------
     * 2 pages of private anonymous memory -- populated lazily,
     * so both pages are unmapped-content until faulted. */
    base = w25uf_mmap(W25UF_LEN, W25UF_PROT_READ | W25UF_PROT_WRITE,
                      W25UF_MAP_PRIVATE | W25UF_MAP_ANONYMOUS);
    map_ok = base > 0;
    if (map_ok)
        w25uf_base = (unsigned long)base;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf map a=0x");
    uf_ln_hex16(&ln, base < 0 ? 0 : (unsigned long)base);
    w25_ln_str(&ln, " n=");
    w25_ln_u32(&ln, W25UF_LEN);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)map_ok);
    w25_ln_flush(&ln);
    if (!map_ok)
        park();

    /* --- reg: UFFDIO_REGISTER MISSING ------------------------------
     * watch the whole range for missing-page faults; the
     * answer's ioctls bitmask names what the range supports
     * (WAKE|COPY|ZEROPAGE...). */
    reg.range.start = (unsigned long)base;
    reg.range.len = W25UF_LEN;
    reg.mode = W25UF_REGISTER_MODE_MISSING;
    reg.ioctls = 0;
    rc = w25_ioctl((int)fd, W25UF_UFFDIO_REGISTER, &reg);
    reg_ok = rc == 0 && (reg.ioctls & W25UF_BIT_COPY) != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf reg rc=");
    uf_ln_long(&ln, rc);
    w25_ln_str(&ln, " io=0x");
    uf_ln_hex16(&ln, reg.ioctls);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)reg_ok);
    w25_ln_flush(&ln);
    if (!reg_ok)
        park();

    /* the pattern pages UFFDIO_COPY installs. */
    for (i = 0; i < W25UF_PG; i++) {
        pg0[i] = w25uf_pat(0, i);
        pg1[i] = w25uf_pat(1, i);
    }

    /* --- thr: clone the faulting thread ---------------------------
     * NPTL create set (minus SETTLS): shared mm so the child's
     * page fault lands in the range the monitor registered; a
     * fresh private stack; PARENT_SETTID+CHILD_CLEARTID on the
     * same word -- the create-time tid store is the join cell
     * the exit clears and futex-wakes. */
    stk = w25uf_mmap(W25UF_STK,
                     W25UF_PROT_READ | W25UF_PROT_WRITE,
                     W25UF_MAP_PRIVATE | W25UF_MAP_ANONYMOUS);
    if (stk < 0) {
        w25_mark("veridian-ldd guest: w25uf fail stk\n");
        park();
    }
    w25uf_rec.tid_word = 0;
    w25uf_rec.tid = 0;
    w25uf_rec.phase = 0;
    w25uf_rec.v0 = 0;
    w25uf_rec.v1 = 0;
    thr = w25uf_clone((unsigned long)stk + W25UF_STK,
                      (void *)&w25uf_rec.tid_word);
    if (thr == 0)
        uf_child(); /* never returns -- sys_exit ends this thread */
    thr_ok = thr > 1 && w25uf_rec.tid_word == (int)thr;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf thr tid=");
    w25_ln_u32(&ln, (unsigned long)(thr > 0 ? thr : 0));
    w25_ln_str(&ln, " rc=");
    uf_ln_long(&ln, thr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)thr_ok);
    w25_ln_flush(&ln);
    if (!thr_ok)
        park();

    /* --- ev1: the first page fault event ---------------------------
     * the monitor's blocking read: returns only once the
     * child's load parked inside the range -- the event IS the
     * proof the thread blocked. pt= names the faulting tid
     * (THREAD_ID granted at api). */
    rd = w25_read((int)fd, (char *)&msg, sizeof(msg));
    ev1_ok = rd == (long)sizeof(msg) &&
             msg.event == W25UF_EVENT_PAGEFAULT &&
             msg.pf_addr == (unsigned long)base &&
             (msg.pf_flags & W25UF_PAGEFAULT_FLAG_WRITE) == 0;
    ev_seen += ev1_ok; /* tally the validated event, not the issued read */
    w25_ln_str(&ln, "veridian-ldd guest: w25uf ev1 ev=0x");
    uf_ln_hex16(&ln, msg.event);
    w25_ln_str(&ln, " a=0x");
    uf_ln_hex16(&ln, msg.pf_addr);
    w25_ln_str(&ln, " fl=");
    w25_ln_u32(&ln, (unsigned long)msg.pf_flags);
    w25_ln_str(&ln, " pt=");
    w25_ln_u32(&ln, msg.pf_ptid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ev1_ok);
    w25_ln_flush(&ln);

    /* --- cp1: UFFDIO_COPY installs page0 -----------------------------
     * dst=the faulted page, src=the pattern page, len one page,
     * mode 0 -- copy + wake the parked faulting thread. */
    cpy.dst = (unsigned long)base;
    cpy.src = (unsigned long)pg0;
    cpy.len = W25UF_PG;
    cpy.mode = 0;
    cpy.copy = 0;
    rc = w25_ioctl((int)fd, W25UF_UFFDIO_COPY, &cpy);
    cp1_ok = rc == 0 && cpy.copy == W25UF_PG;
    cp_bytes += cpy.copy > 0 ? cpy.copy : 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf cp1 rc=");
    uf_ln_long(&ln, rc);
    w25_ln_str(&ln, " cp=");
    uf_ln_long(&ln, cpy.copy);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cp1_ok);
    w25_ln_flush(&ln);

    /* --- ev2: the resumed child's second fault ----------------------
     * the child woke from cp1 and ran into page1's read -- the
     * second PAGEFAULT event lands with the second page's
     * address, the same faulting tid. */
    rd = w25_read((int)fd, (char *)&msg, sizeof(msg));
    ev2_ok = rd == (long)sizeof(msg) &&
             msg.event == W25UF_EVENT_PAGEFAULT &&
             msg.pf_addr == (unsigned long)base + W25UF_PG &&
             (msg.pf_flags & W25UF_PAGEFAULT_FLAG_WRITE) == 0;
    ev_seen += ev2_ok; /* tally the validated event, not the issued read */
    w25_ln_str(&ln, "veridian-ldd guest: w25uf ev2 ev=0x");
    uf_ln_hex16(&ln, msg.event);
    w25_ln_str(&ln, " a=0x");
    uf_ln_hex16(&ln, msg.pf_addr);
    w25_ln_str(&ln, " fl=");
    w25_ln_u32(&ln, (unsigned long)msg.pf_flags);
    w25_ln_str(&ln, " pt=");
    w25_ln_u32(&ln, msg.pf_ptid);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ev2_ok);
    w25_ln_flush(&ln);

    /* --- cp2: UFFDIO_COPY installs page1 -------------------------- */
    cpy.dst = (unsigned long)base + W25UF_PG;
    cpy.src = (unsigned long)pg1;
    cpy.len = W25UF_PG;
    cpy.mode = 0;
    cpy.copy = 0;
    rc = w25_ioctl((int)fd, W25UF_UFFDIO_COPY, &cpy);
    cp2_ok = rc == 0 && cpy.copy == W25UF_PG;
    cp_bytes += cpy.copy > 0 ? cpy.copy : 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf cp2 rc=");
    uf_ln_long(&ln, rc);
    w25_ln_str(&ln, " cp=");
    uf_ln_long(&ln, cpy.copy);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cp2_ok);
    w25_ln_flush(&ln);

    /* --- bnd: the out-of-range refusal -------------------------------
     * a COPY aimed past the registered range's end -- the
     * kernel's verbatim errno, never a fabricated copy. */
    cpy.dst = (unsigned long)base + W25UF_LEN;
    cpy.src = (unsigned long)pg0;
    cpy.len = W25UF_PG;
    cpy.mode = 0;
    cpy.copy = 0;
    rc = w25_ioctl((int)fd, W25UF_UFFDIO_COPY, &cpy);
    bnd_ok = rc == -W25_ENOENT; /* the pinned errno, not any refusal */
    w25_ln_str(&ln, "veridian-ldd guest: w25uf bnd a=0x");
    uf_ln_hex16(&ln, (unsigned long)base + W25UF_LEN);
    w25_ln_str(&ln, " rc=");
    uf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)bnd_ok);
    w25_ln_flush(&ln);

    /* --- obs: the join + the child's own record ----------------------
     * futex-wait the tid word to 0 (the kernel's CLEARTID
     * store+wake at sys_exit), then print what the resumed
     * thread itself recorded: its tid + the two read-back
     * words, byte-exact against the installed patterns. */
    {
        int v;
        while ((v = w25uf_rec.tid_word) != 0)
            w25uf_futex_wait(&w25uf_rec.tid_word, v);
    }
    {
        unsigned long e0 = 0, e1 = 0;
        long j;
        for (j = 7; j >= 0; j--) {
            e0 = (e0 << 8) | w25uf_pat(0, (unsigned long)j);
            e1 = (e1 << 8) | w25uf_pat(1, (unsigned long)j);
        }
        obs_ok = w25uf_rec.phase == 2 &&
                 w25uf_rec.tid == thr &&
                 w25uf_rec.v0 == e0 && w25uf_rec.v1 == e1;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25uf obs tid=");
    uf_ln_long(&ln, w25uf_rec.tid);
    w25_ln_str(&ln, " v0=0x");
    uf_ln_hex16(&ln, w25uf_rec.v0);
    w25_ln_str(&ln, " v1=0x");
    uf_ln_hex16(&ln, w25uf_rec.v1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)obs_ok);
    w25_ln_flush(&ln);

    /* --- unr: UFFDIO_UNREGISTER --------------------------------------
     * the watch comes off the range. */
    {
        struct w25uf_range rr;
        rr.start = (unsigned long)base;
        rr.len = W25UF_LEN;
        rc = w25_ioctl((int)fd, W25UF_UFFDIO_UNREGISTER, &rr);
    }
    unr_ok = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf unr rc=");
    uf_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)unr_ok);
    w25_ln_flush(&ln);

    /* --- clo: teardown ----------------------------------------------
     * close the fd and unmap both regions -- every byte the
     * chain minted released. */
    {
        long c1 = w25_close((int)fd);
        long m1 = w25uf_munmap((unsigned long)base, W25UF_LEN);
        long m2 = w25uf_munmap((unsigned long)stk, W25UF_STK);
        clo_ok = c1 == 0 && m1 == 0 && m2 == 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25uf clo rc=");
        uf_ln_long(&ln, c1);
        w25_ln_str(&ln, " m1=");
        uf_ln_long(&ln, m1);
        w25_ln_str(&ln, " m2=");
        uf_ln_long(&ln, m2);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)clo_ok);
        w25_ln_flush(&ln);
    }

    /* --- cnt: the leg ledger -----------------------------------------
     * events observed + bytes installed across the copy legs. */
    cnt_ok = ev_seen == 2 && cp_bytes == 2 * W25UF_PG;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf cnt ev=");
    uf_ln_long(&ln, ev_seen);
    w25_ln_str(&ln, " cp=");
    uf_ln_long(&ln, cp_bytes);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)cnt_ok);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded stage. */
    ok = ini_ok && ffd_ok && api_ok && map_ok && reg_ok &&
         thr_ok && ev1_ok && cp1_ok && ev2_ok && cp2_ok &&
         bnd_ok && obs_ok && unr_ok && clo_ok && cnt_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25uf all ini=");
    w25_ln_u32(&ln, (unsigned long)ini_ok);
    w25_ln_str(&ln, " ffd=");
    w25_ln_u32(&ln, (unsigned long)ffd_ok);
    w25_ln_str(&ln, " api=");
    w25_ln_u32(&ln, (unsigned long)api_ok);
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)map_ok);
    w25_ln_str(&ln, " reg=");
    w25_ln_u32(&ln, (unsigned long)reg_ok);
    w25_ln_str(&ln, " thr=");
    w25_ln_u32(&ln, (unsigned long)thr_ok);
    w25_ln_str(&ln, " ev1=");
    w25_ln_u32(&ln, (unsigned long)ev1_ok);
    w25_ln_str(&ln, " cp1=");
    w25_ln_u32(&ln, (unsigned long)cp1_ok);
    w25_ln_str(&ln, " ev2=");
    w25_ln_u32(&ln, (unsigned long)ev2_ok);
    w25_ln_str(&ln, " cp2=");
    w25_ln_u32(&ln, (unsigned long)cp2_ok);
    w25_ln_str(&ln, " bnd=");
    w25_ln_u32(&ln, (unsigned long)bnd_ok);
    w25_ln_str(&ln, " obs=");
    w25_ln_u32(&ln, (unsigned long)obs_ok);
    w25_ln_str(&ln, " unr=");
    w25_ln_u32(&ln, (unsigned long)unr_ok);
    w25_ln_str(&ln, " clo=");
    w25_ln_u32(&ln, (unsigned long)clo_ok);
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
