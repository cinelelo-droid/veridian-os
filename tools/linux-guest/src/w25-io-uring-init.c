/* w25-io-uring-init -- the guest-side io_uring(7) end-to-end
 * driver for the w25-io-uring lane. Runs as /init inside the
 * packed cpio (the w25-proc/w25-pidfd precedent: a tiny static
 * persona, no busybox), driving the guest kernel's io_uring door
 * end to end for the first time -- no io_uring_setup /
 * io_uring_enter / io_uring_register mark exists anywhere in the
 * tree. Prior lanes proved ordinary read/write, mmap'd files
 * (w25-fmmap), pipes (w25-fifo-pipe) and event polling
 * (w25-epoll), but the async ring-pair ABI itself never ran:
 * io_uring_setup (x86_64 nr 425), the three magic mmaps at the
 * kernel-reported sq_off/cq_off offsets, SQ submit + enter (nr
 * 426) + CQE reap, and io_uring_register (nr 427).
 *
 * The persona drives:
 *   set: io_uring_setup(entries=8, &params) -> a real ring fd;
 *     the kernel-written params read back verbatim (sq_entries,
 *     cq_entries, features, the SINGLE_MMAP bit). A kernel
 *     without CONFIG_IO_URING answers -ENOSYS here and the lane
 *     bounds honestly.
 *   inv: the two setup-door -EINVAL refusal bounds --
 *     entries=0 and params.flags with an unassigned bit (1<<28)
 *     both answer -EINVAL verbatim.
 *   map: the three io_uring mmaps -- SQ ring at
 *     IORING_OFF_SQ_RING, CQ ring at IORING_OFF_CQ_RING (or the
 *     one shared mapping when params.features carries
 *     IORING_FEAT_SINGLE_MMAP), SQEs at IORING_OFF_SQES --
 *     MAP_SHARED|MAP_POPULATE, sizes derived from the kernel's
 *     own reported offsets, never hardcoded constants.
 *   nop: one IORING_OP_NOP -- sqe written at tail&mask, the sq
 *     array set, a full memory barrier, then *sq_tail bumped;
 *     io_uring_enter(fd, 1, 1, IORING_ENTER_GETEVENTS, NULL)
 *     reaps one CQE: user_data byte-exact, res==0.
 *   red: a real payload op -- IORING_OP_READ on
 *     /iuprobe/data.txt -> cqe.res == bytes read AND the bytes
 *     byte-identical to an independent pread() of the same file
 *     (cross-verified, never fabricated).
 *   err: honest failures -- IORING_OP_READ on a bogus fd ->
 *     cqe.res == -EBADF verbatim; opcode 0xff -> -EINVAL through
 *     whichever door the kernel uses (the CQE res or the enter
 *     rc; `dr` records which).
 *   ful: fill the SQ until the kernel's own space check trips
 *     (tail-head == ring_entries, space 0), then drain via one
 *     enter GETEVENTS reaping every CQE res==0.
 *   emp: empty-CQ enter behavior, recorded verbatim: enter(0,0,
 *     GETEVENTS) returns immediately (e0), and a forked child
 *     parked inside enter(0,1,GETEVENTS) is still blocked after
 *     80ms (blk) and is SIGKILLed + reaped (xst).
 *   wrp: ring-index wraparound -- with the raw SQ tail past
 *     ring_entries, the next submit lands at tail & mask, marked
 *     wrp=1 with the wrapped idx recorded.
 *   reg: io_uring_register(fd, IORING_REGISTER_BUFFERS, &iov, 1)
 *     on a real iovec -> rc 0 or the honest -EINVAL/-ENOMEM/
 *     -ENOSYS door; opcode 0x7777 -> -EINVAL verbatim.
 *   end: munmap every ring mapping (one shared or SQ+CQ) + the
 *     SQE array, close(fd) -- teardown clean.
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25qz`
 * prefix. The persona emits parent-side ONLY -- the emp child
 * never writes the wire -- so wire order IS causal order:
 *
 *   ini < set < inv < map < nop < red < err < ful < emp < wrp <
 *   reg < end < all
 *
 * A counted `w25iu <stage>` line emits only after the stage's
 * own rc check; structural aborts print `w25iu fail <stage>`
 * (the fail token sits BEFORE the stage tag, so a fail mark can
 * never alias a stage needle -- and the census arms exclude it
 * anyway). If the kernel build refuses the io_uring door
 * (-ENOSYS, or -EINVAL/-EOPNOTSUPP on the mint), the persona
 * prints the refusal verbatim as `w25iu bnd rc=<neg>` and parks
 * -- the honest bound, never a fabricated pass.
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-pidfd.
 */
#include "w25-io-uring-uart.h"

/* CQE user_data sentinels: byte-exact round-trips are part of the
 * evidence, so each submitter carries a distinct tag. */
#define W25IU_UD_NOP  0xC0DE0001ULL
#define W25IU_UD_RED  0xC0DE0002ULL
#define W25IU_UD_BAD  0xC0DE0003ULL
#define W25IU_UD_INV  0xC0DE0004ULL
#define W25IU_UD_FILL 0xC0DE0010ULL
#define W25IU_UD_WRP  0xC0DE0080ULL

#define W25IU_ENTRIES 8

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

/* Signed decimal for the errno read-outs: the -EINVAL / -EBADF
 * returns ARE the evidence, so they print verbatim. */
static void iu_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* An io_uring-door refusal is the honest bound: print the
 * verbatim rc under the `bnd` mark and park -- the lane records
 * the refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25iu bnd rc=");
    iu_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

/* The refusal classes the lane treats as the honest bound on the
 * mint door: -ENOSYS (no io_uring syscalls / CONFIG_IO_URING
 * off), -EOPNOTSUPP, and -EINVAL (the kernel rejected the mint
 * itself). -EINVAL at the `inv`/`err`/`reg` stages is a
 * DIFFERENT door -- the deliberate refusal bound, counted on
 * its own stage. */
static int w25iu_refused(long rc)
{
    return rc == -W25_ENOSYS || rc == -W25_EOPNOTSUPP ||
           rc == -W25_EINVAL;
}

/* The mapped rings, all pointers derived from the kernel-written
 * params -- never a hardcoded field offset. */
struct w25_iu_ring {
    int          fd;
    unsigned int sm;           /* SINGLE_MMAP shared ring */
    unsigned int cq_off_cqes;  /* kernel-reported cqes offset */
    unsigned char *sq_base;    /* SQ ring mapping */
    unsigned char *cq_base;    /* CQ ring mapping (== sq_base when sm) */
    unsigned char *es_base;    /* SQE array mapping */
    unsigned long sq_sz, cq_sz, es_sz;
    unsigned int *sq_head, *sq_tail, *sq_mask, *sq_entries;
    unsigned int *sq_array;
    unsigned int *cq_head, *cq_tail, *cq_mask, *cq_entries;
    struct w25_iu_sqe *sqes;
};

/* Prepare one SQE at the SQ tail's masked slot and bump the
 * tail past a full barrier -- the barrier is the submission's
 * load-bearing half (the kernel must see the sqe + array writes
 * before the tail move). Returns the masked index; *wrp records
 * whether the raw tail already wrapped the ring. */
static unsigned int w25iu_push_sqe(struct w25_iu_ring *r,
                                   const struct w25_iu_sqe *src,
                                   unsigned int *wrp)
{
    unsigned int t = *r->sq_tail;
    unsigned int idx = t & *r->sq_mask;
    unsigned char *d = (unsigned char *)&r->sqes[idx];
    unsigned long i;

    for (i = 0; i < sizeof(struct w25_iu_sqe); i++)
        d[i] = ((const unsigned char *)src)[i];
    r->sq_array[idx] = idx;
    if (wrp)
        *wrp = t >= *r->sq_entries;
    w25_barrier();
    *r->sq_tail = t + 1;
    return idx;
}

/* Reap one CQE if the CQ head/tail pair shows one pending.
 * Advances the head past a barrier (release the slot). */
static int w25iu_reap(struct w25_iu_ring *r, unsigned long long *ud,
                      long *res)
{
    unsigned int h = *r->cq_head;
    unsigned int tl = *r->cq_tail;
    struct w25_iu_cqe *c;

    if (h == tl)
        return 0;
    c = (struct w25_iu_cqe *)(r->cq_base + r->cq_off_cqes +
         (h & *r->cq_mask) * sizeof(struct w25_iu_cqe));
    *ud = c->user_data;
    *res = c->res;
    w25_barrier();
    *r->cq_head = h + 1;
    return 1;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25_iu_params p;
    static struct w25_iu_ring r;
    static unsigned char rbuf[64], vbuf[64], regbuf[256];
    static struct w25_iovec iov;
    struct w25_iu_params p2;
    struct w25_iu_sqe sqe;
    long fd, rr, ffd, pr, kid, w;
    long en, e0;
    int st;
    unsigned int wrp, ful_flag, eq;
    unsigned long long ud, ring_sz, sq_sz, cq_sz, es_sz;
    long res, iv_res, bd_res;
    unsigned int sbt, drn, spc, used, i;
    int dr_door, ver;
    int ok_set, ok_inv, ok_map, ok_nop, ok_red, ok_err, ok_ful,
        ok_emp, ok_wrp, ok_reg, ok_end;
    unsigned int idx, msk;
    long cl;
    int um;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25iu ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* set: mint the ring. The params block is zeroed so the
     * kernel's write-back is the only data source. */
    w25_memset(&p, 0, sizeof(p));
    fd = w25_iu_setup(W25IU_ENTRIES, &p);
    if (fd < 0) {
        if (w25iu_refused(fd))
            bound_and_park(&ln, fd);
        w25_mark("veridian-ldd guest: w25iu fail set\n");
        park();
    }
    ok_set = fd >= 0 && p.sq_entries == W25IU_ENTRIES &&
             p.cq_entries >= W25IU_ENTRIES;
    r.sm = (p.features & W25_IU_FEAT_SINGLE_MMAP) ? 1 : 0;
    r.fd = (int)fd;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu set fd=");
    iu_ln_long(&ln, fd);
    w25_ln_str(&ln, " sq=");
    w25_ln_u32(&ln, p.sq_entries);
    w25_ln_str(&ln, " cq=");
    w25_ln_u32(&ln, p.cq_entries);
    w25_ln_str(&ln, " ft=");
    w25_ln_u32(&ln, p.features);
    w25_ln_str(&ln, " sm=");
    w25_ln_u32(&ln, r.sm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_set);
    w25_ln_flush(&ln);

    /* inv: the two setup-door refusal bounds -- entries=0 and an
     * unassigned params.flags bit both answer -EINVAL verbatim. */
    w25_memset(&p2, 0, sizeof(p2));
    e0 = w25_iu_setup(0, &p2);
    if (e0 >= 0)
        w25_close((int)e0);
    w25_memset(&p2, 0, sizeof(p2));
    p2.flags = 1u << 28;
    rr = w25_iu_setup(W25IU_ENTRIES, &p2);
    if (rr >= 0)
        w25_close((int)rr);
    ok_inv = e0 == -W25_EINVAL && rr == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu inv e0=");
    iu_ln_long(&ln, e0);
    w25_ln_str(&ln, " bf=");
    iu_ln_long(&ln, rr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_flush(&ln);

    /* map: three kernel-offset mmaps -- SQ ring at 0x0, CQ ring
     * at 0x8000000, SQEs at 0x10000000; a SINGLE_MMAP ring shares
     * one mapping sized max(sq,cq). Sizes come from the kernel's
     * own offsets. */
    sq_sz = (unsigned long)p.sq_off.array +
            (unsigned long)p.sq_entries * 4;
    cq_sz = (unsigned long)p.cq_off.cqes +
            (unsigned long)p.cq_entries * sizeof(struct w25_iu_cqe);
    es_sz = (unsigned long)p.sq_entries * sizeof(struct w25_iu_sqe);
    ring_sz = sq_sz > cq_sz ? sq_sz : cq_sz;

    r.sq_sz = sq_sz;
    r.cq_sz = cq_sz;
    r.es_sz = es_sz;
    r.sq_base = 0;
    r.cq_base = 0;
    r.es_base = 0;
    ok_map = 0;
    if (r.sm) {
        rr = w25_mmap(0, ring_sz, W25_PROT_RW,
                      W25_MAP_SHARED | W25_MAP_POPULATE,
                      (int)fd, W25_IU_OFF_SQ_RING);
        if (rr > -4096 && rr < 0)
            w25_mark("veridian-ldd guest: w25iu fail map\n");
        else if (rr > 0) {
            r.sq_base = (unsigned char *)rr;
            r.cq_base = (unsigned char *)rr;
            rr = w25_mmap(0, es_sz, W25_PROT_RW,
                          W25_MAP_SHARED | W25_MAP_POPULATE,
                          (int)fd, W25_IU_OFF_SQES);
            if (rr > -4096 && rr < 0) {
                w25_mark("veridian-ldd guest: w25iu fail map\n");
            } else if (rr > 0) {
                r.es_base = (unsigned char *)rr;
                ok_map = 1;
            }
        }
    } else {
        rr = w25_mmap(0, sq_sz, W25_PROT_RW,
                      W25_MAP_SHARED | W25_MAP_POPULATE,
                      (int)fd, W25_IU_OFF_SQ_RING);
        long rr2 = rr > 0
            ? w25_mmap(0, cq_sz, W25_PROT_RW,
                       W25_MAP_SHARED | W25_MAP_POPULATE,
                       (int)fd, W25_IU_OFF_CQ_RING)
            : -1;
        long rr3 = rr2 > 0
            ? w25_mmap(0, es_sz, W25_PROT_RW,
                       W25_MAP_SHARED | W25_MAP_POPULATE,
                       (int)fd, W25_IU_OFF_SQES)
            : -1;
        if (rr > 0 && rr2 > 0 && rr3 > 0) {
            r.sq_base = (unsigned char *)rr;
            r.cq_base = (unsigned char *)rr2;
            r.es_base = (unsigned char *)rr3;
            ok_map = 1;
        } else {
            w25_mark("veridian-ldd guest: w25iu fail map\n");
        }
    }
    if (!ok_map)
        park();
    r.sq_head    = (unsigned int *)(r.sq_base + p.sq_off.head);
    r.sq_tail    = (unsigned int *)(r.sq_base + p.sq_off.tail);
    r.sq_mask    = (unsigned int *)(r.sq_base + p.sq_off.ring_mask);
    r.sq_entries = (unsigned int *)(r.sq_base + p.sq_off.ring_entries);
    r.sq_array   = (unsigned int *)(r.sq_base + p.sq_off.array);
    r.cq_head    = (unsigned int *)(r.cq_base + p.cq_off.head);
    r.cq_tail    = (unsigned int *)(r.cq_base + p.cq_off.tail);
    r.cq_mask    = (unsigned int *)(r.cq_base + p.cq_off.ring_mask);
    r.cq_entries = (unsigned int *)(r.cq_base + p.cq_off.ring_entries);
    r.cq_off_cqes = p.cq_off.cqes;
    r.sqes = (struct w25_iu_sqe *)r.es_base;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu map sq=");
    w25_ln_u32(&ln, sq_sz);
    w25_ln_str(&ln, " cq=");
    w25_ln_u32(&ln, cq_sz);
    w25_ln_str(&ln, " es=");
    w25_ln_u32(&ln, es_sz);
    w25_ln_str(&ln, " sm=");
    w25_ln_u32(&ln, r.sm);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_flush(&ln);

    /* dbg (UNCOUNTED, w25qz-class): the kernel's own reported
     * offsets + the first 70 bytes of the ring mapping (the
     * emit loop walks 96 but W25_LN_MAX truncates the wire
     * line at 70 comma values), so a parameter/mmap decode
     * bug is visible verbatim on the wire. */
    w25_ln_str(&ln, "veridian-ldd guest: w25iu dbg p_soff=");
    {
        const unsigned int *po = &p.sq_off.head;
        int k;
        for (k = 0; k < 9; k++) {
            if (k) w25_ln_str(&ln, ",");
            w25_ln_u32(&ln, po[k]);
        }
    }
    w25_ln_str(&ln, " p_coff=");
    {
        const unsigned int *po = &p.cq_off.head;
        int k;
        for (k = 0; k < 9; k++) {
            if (k) w25_ln_str(&ln, ",");
            w25_ln_u32(&ln, po[k]);
        }
    }
    w25_ln_str(&ln, " ring=");
    {
        int k;
        for (k = 0; k < 96; k++) {
            if (k) w25_ln_str(&ln, ",");
            w25_ln_u32(&ln, r.sq_base[k]);
        }
    }
    w25_ln_flush(&ln);

    /* nop: one IORING_OP_NOP through the SQ -> enter -> CQE
     * round-trip: user_data byte-exact, res 0. */
    w25_memset(&sqe, 0, sizeof(sqe));
    sqe.opcode = W25_IU_OP_NOP;
    sqe.user_data = W25IU_UD_NOP;
    idx = w25iu_push_sqe(&r, &sqe, &wrp);
    msk = *r.sq_mask;
    en = w25_iu_enter(r.fd, 1, 1, W25_IU_ENTER_GETEVENTS);
    res = -1;
    ud = 0;
    {
        int rp = w25iu_reap(&r, &ud, &res);
        ok_nop = en == 1 && rp == 1 && res == 0 &&
                 ud == W25IU_UD_NOP;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25iu nop idx=");
    w25_ln_u32(&ln, idx);
    w25_ln_str(&ln, " msk=");
    w25_ln_u32(&ln, msk);
    w25_ln_str(&ln, " bar=1 en=");
    iu_ln_long(&ln, en);
    w25_ln_str(&ln, " res=");
    iu_ln_long(&ln, res);
    w25_ln_str(&ln, " ud=");
    w25_ln_u32(&ln, (unsigned long)(ud == W25IU_UD_NOP));
    w25_ln_str(&ln, " wrp=");
    w25_ln_u32(&ln, wrp);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_nop);
    w25_ln_flush(&ln);
    if (!ok_nop) {
        w25_mark("veridian-ldd guest: w25iu fail nop\n");
        park();
    }

    /* red: IORING_OP_READ on the packed probe file -> res ==
     * bytes read, bytes identical to an independent pread(). */
    ffd = w25_open("/iuprobe/data.txt", O_RDONLY, 0);
    if (ffd < 0) {
        w25_mark("veridian-ldd guest: w25iu fail red\n");
        park();
    }
    w25_memset(&sqe, 0, sizeof(sqe));
    sqe.opcode = W25_IU_OP_READ;
    sqe.fd = (int)ffd;
    sqe.off = 0;
    sqe.addr = (unsigned long)rbuf;
    sqe.len = sizeof(rbuf);
    sqe.user_data = W25IU_UD_RED;
    w25iu_push_sqe(&r, &sqe, 0);
    en = w25_iu_enter(r.fd, 1, 1, W25_IU_ENTER_GETEVENTS);
    res = -1;
    ud = 0;
    {
        int rp = w25iu_reap(&r, &ud, &res);
        w25_memset(vbuf, 0, sizeof(vbuf));
        pr = w25_pread64((int)ffd, vbuf, sizeof(vbuf), 0);
        ver = rp == 1 && res > 0 && res == pr &&
              w25_memcmp(rbuf, vbuf, (unsigned long)res) == 0;
        ok_red = en == 1 && ver && ud == W25IU_UD_RED;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25iu red fd=");
    iu_ln_long(&ln, ffd);
    w25_ln_str(&ln, " res=");
    iu_ln_long(&ln, res);
    w25_ln_str(&ln, " pr=");
    iu_ln_long(&ln, pr);
    w25_ln_str(&ln, " ver=");
    w25_ln_u32(&ln, (unsigned long)ver);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_red);
    w25_ln_flush(&ln);
    w25_close((int)ffd);

    /* err: honest failure doors -- a READ on a bogus fd reaps
     * -EBADF; opcode 0xff answers -EINVAL through whichever door
     * the kernel uses (dr=1 CQE res, dr=2 enter rc, dr=0 dropped
     * -- recorded verbatim either way). */
    w25_memset(&sqe, 0, sizeof(sqe));
    sqe.opcode = W25_IU_OP_READ;
    sqe.fd = 0x7777;
    sqe.off = 0;
    sqe.addr = (unsigned long)rbuf;
    sqe.len = sizeof(rbuf);
    sqe.user_data = W25IU_UD_BAD;
    w25iu_push_sqe(&r, &sqe, 0);
    en = w25_iu_enter(r.fd, 1, 1, W25_IU_ENTER_GETEVENTS);
    bd_res = -1;
    ud = 0;
    {
        int rp = w25iu_reap(&r, &ud, &bd_res);
        if (!rp || ud != W25IU_UD_BAD)
            bd_res = -9999; /* no/dirty CQE -- recorded verbatim */
    }
    w25_memset(&sqe, 0, sizeof(sqe));
    sqe.opcode = 0xff;
    sqe.user_data = W25IU_UD_INV;
    w25iu_push_sqe(&r, &sqe, 0);
    rr = w25_iu_enter(r.fd, 1, 1, W25_IU_ENTER_GETEVENTS);
    dr_door = 0;
    iv_res = 0;
    if (rr < 0) {
        dr_door = 2;
        iv_res = rr;
    } else {
        int rp = w25iu_reap(&r, &ud, &iv_res);
        if (rp)
            dr_door = 1;
    }
    ok_err = bd_res == -W25_EBADF && iv_res == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu err bd=");
    iu_ln_long(&ln, bd_res);
    w25_ln_str(&ln, " iv=");
    iu_ln_long(&ln, iv_res);
    w25_ln_str(&ln, " dr=");
    w25_ln_u32(&ln, (unsigned long)dr_door);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_err);
    w25_ln_flush(&ln);

    /* ful: fill the SQ until the kernel's own space check trips
     * -- used == ring_entries, space 0 -- then one enter drains
     * every CQE res==0. The last fill submission itself already
     * wraps the masked index when the raw tail passes entries. */
    sbt = 0;
    used = *r.sq_tail - *r.sq_head;
    while (*r.sq_entries - used > 0) {
        w25_memset(&sqe, 0, sizeof(sqe));
        sqe.opcode = W25_IU_OP_NOP;
        sqe.user_data = W25IU_UD_FILL + sbt;
        w25iu_push_sqe(&r, &sqe, 0);
        sbt++;
        used++;
    }
    ful_flag = *r.sq_tail - *r.sq_head == *r.sq_entries;
    spc = *r.sq_entries - (*r.sq_tail - *r.sq_head);
    en = w25_iu_enter(r.fd, sbt, sbt, W25_IU_ENTER_GETEVENTS);
    drn = 0;
    ok_ful = ful_flag == 1 && spc == 0;
    for (i = 0; i < sbt; i++) {
        long rr2 = -1;
        int rp = w25iu_reap(&r, &ud, &rr2);
        if (!rp || rr2 != 0)
            ok_ful = 0;
        else
            drn++;
    }
    ok_ful = ok_ful && en == (long)sbt && drn == sbt;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu ful sbt=");
    w25_ln_u32(&ln, sbt);
    w25_ln_str(&ln, " ful=");
    w25_ln_u32(&ln, ful_flag);
    w25_ln_str(&ln, " spc=");
    w25_ln_u32(&ln, spc);
    w25_ln_str(&ln, " en=");
    iu_ln_long(&ln, en);
    w25_ln_str(&ln, " drn=");
    w25_ln_u32(&ln, drn);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ful);
    w25_ln_flush(&ln);

    /* emp: the empty-CQ enter contract, recorded verbatim.
     * enter(0,0,GETEVENTS) returns immediately (e0); a forked
     * child parked in enter(0,1,GETEVENTS) with nothing in
     * flight is still blocked after 80ms (blk) and is SIGKILLed
     * + reaped (xst = the terminating signal). The child never
     * emits -- it never touches the wire. */
    eq = *r.cq_head == *r.cq_tail;
    e0 = w25_iu_enter(r.fd, 0, 0, W25_IU_ENTER_GETEVENTS);
    kid = w25_fork();
    if (kid == 0) {
        long crc = w25_iu_enter(r.fd, 0, 1, W25_IU_ENTER_GETEVENTS);
        w25_exit_group((int)(crc < 0 ? 0x60 : 0x40 + crc));
    } else if (kid < 0) {
        w25_mark("veridian-ldd guest: w25iu fail emp\n");
        park();
    }
    w25_nanosleep(0, 80000000);
    w = w25_wait4(kid, &st, WNOHANG);
    {
        int blk;
        int xst;
        if (w == 0) {
            blk = 1;
            w25_kill((int)kid, 9);
            w25_wait4(kid, &st, 0);
            xst = st & 0x7f;
        } else {
            blk = 0;
            xst = (st >> 8) & 0xff;
        }
        ok_emp = eq == 1 && e0 == 0 && blk == 1 && xst == 9;
        w25_ln_str(&ln, "veridian-ldd guest: w25iu emp eq=");
        w25_ln_u32(&ln, eq);
        w25_ln_str(&ln, " e0=");
        iu_ln_long(&ln, e0);
        w25_ln_str(&ln, " blk=");
        w25_ln_u32(&ln, (unsigned long)blk);
        w25_ln_str(&ln, " xst=");
        w25_ln_u32(&ln, (unsigned long)xst);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_emp);
        w25_ln_flush(&ln);
    }

    /* wrp: with the raw SQ tail past ring_entries the next
     * submit lands at tail & mask -- the wraparound path, marked
     * with the wrapped index. */
    w25_memset(&sqe, 0, sizeof(sqe));
    sqe.opcode = W25_IU_OP_NOP;
    sqe.user_data = W25IU_UD_WRP;
    idx = w25iu_push_sqe(&r, &sqe, &wrp);
    en = w25_iu_enter(r.fd, 1, 1, W25_IU_ENTER_GETEVENTS);
    res = -1;
    ud = 0;
    {
        int rp = w25iu_reap(&r, &ud, &res);
        ok_wrp = wrp == 1 && en == 1 && rp == 1 && res == 0 &&
                 ud == W25IU_UD_WRP;
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25iu wrp idx=");
    w25_ln_u32(&ln, idx);
    w25_ln_str(&ln, " wrp=");
    w25_ln_u32(&ln, wrp);
    w25_ln_str(&ln, " en=");
    iu_ln_long(&ln, en);
    w25_ln_str(&ln, " res=");
    iu_ln_long(&ln, res);
    w25_ln_str(&ln, " ud=");
    w25_ln_u32(&ln, (unsigned long)(ud == W25IU_UD_WRP));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_wrp);
    w25_ln_flush(&ln);

    /* reg: REGISTER_BUFFERS on a real iovec -> rc 0 or the
     * honest -EINVAL/-ENOMEM/-ENOSYS door; opcode 0x7777 ->
     * -EINVAL verbatim. */
    iov.iov_base = regbuf;
    iov.iov_len = sizeof(regbuf);
    e0 = w25_iu_register(r.fd, W25_IU_REG_BUFFERS, &iov, 1);
    rr = w25_iu_register(r.fd, 0x7777, (void *)0, 0);
    ok_reg = (e0 == 0 || e0 == -W25_EINVAL || e0 == -W25_ENOMEM ||
              e0 == -W25_ENOSYS) && rr == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu reg r1=");
    iu_ln_long(&ln, e0);
    w25_ln_str(&ln, " r2=");
    iu_ln_long(&ln, rr);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_reg);
    w25_ln_flush(&ln);

    /* end: munmap every mapping (one shared ring or SQ+CQ) + the
     * SQE array, then close -- teardown clean. */
    um = 0;
    if (r.sm) {
        um += w25_munmap((unsigned long)r.sq_base, ring_sz) == 0;
    } else {
        um += w25_munmap((unsigned long)r.sq_base, sq_sz) == 0;
        um += w25_munmap((unsigned long)r.cq_base, cq_sz) == 0;
    }
    um += w25_munmap((unsigned long)r.es_base, es_sz) == 0;
    cl = w25_close(r.fd);
    ok_end = um == (r.sm ? 2 : 3) && cl == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25iu end um=");
    w25_ln_u32(&ln, (unsigned long)um);
    w25_ln_str(&ln, " cl=");
    iu_ln_long(&ln, cl);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_end);
    w25_ln_flush(&ln);

    ok = ok_set && ok_inv && ok_map && ok_nop && ok_red &&
         ok_err && ok_ful && ok_emp && ok_wrp && ok_reg && ok_end;
    /* Every `all` field derives from a recorded event: the minted
     * fd + kernel-written params, the two setup-door -EINVALs,
     * the mapped sizes, the NOP/READ CQEs, the -EBADF/-EINVAL
     * failure doors, the full-ring fill + drain, the empty-CQ
     * enter contract, the wrapped submit, the register doors,
     * and the teardown rcs. */
    w25_ln_str(&ln, "veridian-ldd guest: w25iu all set=");
    w25_ln_u32(&ln, (unsigned long)ok_set);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_str(&ln, " map=");
    w25_ln_u32(&ln, (unsigned long)ok_map);
    w25_ln_str(&ln, " nop=");
    w25_ln_u32(&ln, (unsigned long)ok_nop);
    w25_ln_str(&ln, " red=");
    w25_ln_u32(&ln, (unsigned long)ok_red);
    w25_ln_str(&ln, " err=");
    w25_ln_u32(&ln, (unsigned long)ok_err);
    w25_ln_str(&ln, " ful=");
    w25_ln_u32(&ln, (unsigned long)ok_ful);
    w25_ln_str(&ln, " emp=");
    w25_ln_u32(&ln, (unsigned long)ok_emp);
    w25_ln_str(&ln, " wrp=");
    w25_ln_u32(&ln, (unsigned long)ok_wrp);
    w25_ln_str(&ln, " reg=");
    w25_ln_u32(&ln, (unsigned long)ok_reg);
    w25_ln_str(&ln, " end=");
    w25_ln_u32(&ln, (unsigned long)ok_end);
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
