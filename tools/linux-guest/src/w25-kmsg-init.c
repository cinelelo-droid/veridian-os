/* w25-kmsg-init -- the guest-side kernel-log-boundary driver
 * for the w25-syslog-kmsg lane. Runs as /init inside the
 * packed cpio (the w25-proc/w25-signalfd precedent: a tiny
 * static persona, no busybox), proving the kernel printk ring
 * buffer boundary end to end for the first time as a dedicated
 * lane:
 *
 *   open("/dev/kmsg", O_WRONLY) takes the userspace INJECT side
 *   of the boundary; one write() of `<5>w25km-ring-token-7f3d2a`
 *   lands ONE record in the ring with facility LOG_USER -- its
 *   read-back header is `<13>` (pri = 8 + level 5).
 *   syslog(SIZE_BUFFER) reads the ring's text-arena size (a
 *   power of two); syslog(SIZE_UNREAD) counts the BYTES still
 *   unread on the type-2 read cursor.
 *   syslog(READ) dequeues exactly one unread record in the
 *   `<pri>text` format (the type-2 cursor advances): a
 *   SIZE_UNREAD pair around the READ drops by the dequeued
 *   record's byte count -- measured inside a bounded
 *   quiet-window retry because a straggler record landing
 *   between the size reads widens the delta honestly (t
 *   recorded).
 *   `d2q` keeps READing until the self-written token's own
 *   `<13>` record dequeues -- the byte-verified type-2
 *   read-back (rdc = records dequeued; stragglers landing
 *   AFTER the token never block it; an evicted token would
 *   end the drain on empty-unread or the rdc bound with
 *   hit=0 recorded).
 *   syslog(READ_ALL) dumps the whole live ring as `<pri>text`
 *   lines: the token reads back byte-verified -- `cnt` counts
 *   the `<13>` + token + line-end records (exactly one) and
 *   the record's bytes ride the mark verbatim in `rec=`.
 *   Errno honesty: syslog(99) -> -EINVAL, syslog(READ_ALL,
 *   buf, -1) -> -EINVAL, open("/dev/w25km-absent") -> -ENOENT
 *   -- the negative return is the evidence, printed verbatim.
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25kz`
 * prefix. The persona is single-process end to end -- every
 * mark is serialized by call order, so wire order is the
 * causal order:
 *
 *   init < opn < wrt < szb < szu < red < su2 < d2q < ral < inv
 *     < enf < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-inotify.
 */
#include "w25-kmsg-uart.h"

/* The self-written record's body (the `<5>` level prefix is
 * consumed by devkmsg_write and never reaches the record
 * text). */
#define W25KM_TOKEN "w25km-ring-token-7f3d2a"
#define W25KM_MSG "<5>" W25KM_TOKEN "\n"

/* The ring's text arena is CONFIG_LOG_BUF_SHIFT bytes; the
 * read-back dump expands each record with its
 * `pri,seq,us,flags;` header, so a 1 MiB buffer holds any
 * dump a plausible ring produces. .bss only -- the file stays
 * small. */
static char rbuf[1 << 20];
static char one[512];

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems (devtmpfs is what puts the
 * /dev/kmsg node on the tree), mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first counted
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25kz` prefix so a garbled
 * byte can never bend the leg's per-stage census. Returns the
 * mount error mask for the `init` line to report. */
static int hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25kz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25kz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25kz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25kz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
    return m_e;
}

/* Signed decimal for the errno read-outs: the negative returns
 * ARE the evidence, so they print verbatim (-22). */
static void km_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}


/* atoi over a bounded field (digits only; -1 on the first
 * non-digit). */
static long km_atoi(const char *s, long n)
{
    long v = 0, i;
    for (i = 0; i < n; i++) {
        if (s[i] < '0' || s[i] > '9')
            return i == 0 ? -1 : v;
        v = v * 10 + (s[i] - '0');
    }
    return v;
}

/* Parse the `<pri>text` header of one syslog-format record at
 * `p` spanning `n` bytes: `<` + digits + `>` gives *pri, and
 * *hdr (when non-NULL) the byte offset just past `>` -- where
 * the record text starts. Returns 1 when the header is
 * well-formed. */
static int km_parse_rec(const char *p, long n, long *pri,
                        long *hdr)
{
    long i, gt = -1;
    if (n < 4 || p[0] != '<')
        return 0;
    for (i = 1; i < n; i++) {
        if (p[i] == '>') {
            gt = i;
            break;
        }
        if (p[i] == '\n' || p[i] == '<')
            return 0;
    }
    if (gt < 2)
        return 0;
    *pri = km_atoi(p + 1, gt - 1);
    if (*pri < 0)
        return 0;
    if (hdr)
        *hdr = gt + 1;
    return 1;
}

/* A record's TEXT (the span after its `<pri>` header) carries
 * the printk timestamp prefix `[<secs>.<usec>] ` when
 * CONFIG_PRINTK_TIME is on -- observed on this ring verbatim
 * (`<13>[   66.414780] w25km-ring-token-7f3d2a`), the
 * timestamp being part of the stored text. Match the token's
 * record text: optional `[`-then-anything-to-`]` prefix plus
 * one space, then exactly TOKEN, then the text end. */
static int km_is_token_text(const char *t, long n)
{
    const char *tok = W25KM_TOKEN;
    long tlen = 0, i = 0, k;
    while (tok[tlen])
        tlen++;
    if (i < n && t[i] == '[') {
        i++;
        while (i < n && t[i] != ']')
            i++;
        if (i >= n)
            return 0; /* '[' never closed */
        i++;
        if (i < n && t[i] == ' ')
            i++;
    }
    if (n - i != tlen)
        return 0;
    for (k = 0; k < tlen; k++) {
        if (t[i + k] != tok[k])
            return 0;
    }
    return 1;
}

/* Byte-exact check of ONE type-2-read record against the
 * self-written token: the record is `<13>` + optional
 * `[ts] ` + TOKEN + optional trailing newline. */
static int km_is_token_rec(const char *b, long n)
{
    long pri = -1, hdr = -1;
    if (n > 0 && b[n - 1] == '\n')
        n--;
    if (!km_parse_rec(b, n, &pri, &hdr) || pri != 13)
        return 0;
    return km_is_token_text(b + hdr, n - hdr);
}

/* Scan the READ_ALL dump for the token's record: every line
 * `<13>[ts] TOKEN` (timestamp optional, token closing the
 * line) counts once in *cnt -- a partial record, a duplicated
 * write, or a foreign-pri text merely containing the token
 * would break the byte check. *hits counts the token substring
 * wherever it sits. For the first full hit the record's whole
 * line goes to *rs + *re so its bytes ride the `ral` mark
 * verbatim (timestamp included). */
static int km_find_token(const char *buf, long n, long *cnt,
                         long *pri, long *rs, long *re)
{
    const char *tok = W25KM_TOKEN;
    long tlen = 0, i, hits = 0;
    *cnt = 0;
    *pri = -1;
    *rs = -1;
    *re = -1;
    while (tok[tlen])
        tlen++;
    for (i = 0; i + tlen <= n; i++) {
        long j;
        if (buf[i] != tok[0])
            continue;
        for (j = 1; j < tlen; j++) {
            if (buf[i + j] != tok[j])
                break;
        }
        if (j != tlen)
            continue;
        hits++;
    }
    i = 0;
    while (i < n) {
        long s = i, e = i, lp, hdr;
        while (e < n && buf[e] != '\n')
            e++;
        i = e + 1;
        if (!km_parse_rec(buf + s, e - s, &lp, &hdr))
            continue;
        if (lp != 13)
            continue;
        if (km_is_token_text(buf + s + hdr, e - s - hdr)) {
            if (*cnt == 0) {
                *pri = lp;
                *rs = s;
                *re = e;
            }
            *cnt += 1;
        }
    }
    return hits;
}

/* Copy buf[s..e) into the line, bounded -- the verbatim ring
 * record rides the mark so the read-back bytes sit on the wire
 * themselves. */
static void km_ln_slice(struct w25_ln *l, const char *b, long s,
                        long e)
{
    while (s < e && l->n < W25_LN_MAX - 2)
        l->b[l->n++] = b[s++];
}

/* Sanitized ctx print: newlines would split the mark, so the
 * diagnostic window emits them as `|`. */
static void km_ln_ctx(struct w25_ln *l, const char *b, long s,
                      long e)
{
    while (s < e && l->n < W25_LN_MAX - 2) {
        char c = b[s++];
        if (c == '\n')
            c = '|';
        else if (c < 32 || c > 126)
            c = '.';
        l->b[l->n++] = c;
    }
}

void w25_main(void)
{
    static struct w25_ln ln;
    long fd, rc, n, szb, szu1, szu2, n1, hits, cnt, pri, pri_r;
    long rc_i1, rc_i2, rc_e, rs, re, rdc, d2h;
    int m_e, ok_ini, ok_opn, ok_wrt, ok_szb, ok_szu, ok_red;
    int ok_su2, ok_d2q, ok_ral, ok_inv, ok_enf, ok;
    int tries;

    w25_ln_reset(&ln);
    m_e = hush(&ln);

    /* --- init: persona up, mount mask recorded ------------- */
    ok_ini = m_e == 0 && w25_getpid() == 1 && w25_getppid() == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25km init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)m_e);
    w25_ln_flush(&ln);

    /* --- opn: the inject side of the boundary -- the counted
     * stage mark emits strictly AFTER the abort check, so an
     * aborted leg posts census=0 on the stage -------------- */
    fd = w25_open("/dev/kmsg", O_WRONLY, 0);
    ok_opn = fd >= 0;
    if (fd < 0) {
        w25_mark("veridian-ldd guest: w25km opn fail\n");
        park();
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25km opn fd=");
    km_ln_long(&ln, fd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_opn);
    w25_ln_flush(&ln);

    /* --- wrt: ONE record onto the ring -- emit-after-check,
     * same census honesty as opn --------------------------- */
    rc = w25_write((int)fd, W25KM_MSG, sizeof(W25KM_MSG) - 1);
    ok_wrt = rc == (long)(sizeof(W25KM_MSG) - 1);
    w25_close((int)fd);
    if (!ok_wrt) {
        w25_mark("veridian-ldd guest: w25km wrt fail\n");
        park();
    }
    w25_ln_str(&ln, "veridian-ldd guest: w25km wrt n=");
    km_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_wrt);
    w25_ln_flush(&ln);

    /* --- szb: the ring's text-arena size ------------------- */
    szb = w25_syslog(W25_SYSLOG_SIZE_BUFFER, (char *)0, 0);
    ok_szb = szb > 0 && (szb & (szb - 1)) == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25km szb n=");
    km_ln_long(&ln, szb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_szb);
    w25_ln_flush(&ln);

    /* --- szu: records still on the type-2 cursor ----------- */
    szu1 = w25_syslog(W25_SYSLOG_SIZE_UNREAD, (char *)0, 0);
    ok_szu = szu1 > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25km szu n=");
    km_ln_long(&ln, szu1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_szu);
    w25_ln_flush(&ln);

    /* --- red/su2: the type-2 read DEQUEUES one record ------
     * READ consumes the oldest unread record (`<pri>text`),
     * and SIZE_UNREAD counts BYTES -- a second SIZE_UNREAD
     * must read szu - n. A straggler kernel record landing
     * between the size reads widens the delta honestly --
     * retry the triple inside a bounded quiet window and
     * record the attempt count. */
    pri_r = -1;
    n1 = 0;
    szu1 = 0;
    szu2 = 0;
    tries = 0;
    do {
        szu1 = w25_syslog(W25_SYSLOG_SIZE_UNREAD, (char *)0, 0);
        n1 = w25_syslog(W25_SYSLOG_READ, one, (long)sizeof one);
        szu2 = w25_syslog(W25_SYSLOG_SIZE_UNREAD, (char *)0, 0);
        tries++;
    } while (szu1 > 0 && n1 > 0 && szu2 != szu1 - n1 &&
             tries < 16);
    if (n1 > 0) {
        long pn = n1 < (long)sizeof one ? n1 : (long)sizeof one;
        km_parse_rec(one, pn, &pri_r, (long *)0);
    }
    ok_red = n1 > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25km red n=");
    km_ln_long(&ln, n1);
    w25_ln_str(&ln, " pri=");
    km_ln_long(&ln, pri_r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_red);
    w25_ln_flush(&ln);
    ok_su2 = szu1 > 0 && n1 > 0 && szu2 == szu1 - n1;
    w25_ln_str(&ln, "veridian-ldd guest: w25km su2 a=");
    km_ln_long(&ln, szu1);
    w25_ln_str(&ln, " b=");
    km_ln_long(&ln, szu2);
    w25_ln_str(&ln, " t=");
    w25_ln_u32(&ln, (unsigned long)tries);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_su2);
    w25_ln_flush(&ln);

    /* --- d2q: drain the type-2 channel until the token's own
     * record dequeues -- the byte-verified read-back. New
     * records append after the token in FIFO order, so the
     * drain can never be starved by them; it ends on the hit,
     * on empty-unread (an evicted token -- honest hit=0), or
     * on the read bound. Each byte-exact `<13>token` record
     * counts once in d2h. */
    d2h = 0;
    rs = -1;
    re = 0;
    n = 0;
    rc = -1;
    for (rdc = 0; rdc < 65536; rdc++) {
        long cur = w25_syslog(W25_SYSLOG_SIZE_UNREAD, (char *)0,
                              0);
        if (cur <= 0) {
            rc = cur; /* empty unread: token evicted or caught up */
            break;
        }
        n = w25_syslog(W25_SYSLOG_READ, one, (long)sizeof one);
        if (n <= 0)
            break;
        if (km_is_token_rec(one, n)) {
            d2h = 1;
            rs = 0;
            re = n; /* the record's own trailing `\n` stays
                     * out of rec= -- a whole-line mark */
            if (re > 0 && one[re - 1] == '\n')
                re--;
            rdc++;
            break;
        }
    }
    ok_d2q = rdc > 0 && d2h == 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25km d2q rdc=");
    km_ln_long(&ln, rdc);
    w25_ln_str(&ln, " hit=");
    km_ln_long(&ln, d2h);
    w25_ln_str(&ln, " rec=");
    if (rs >= 0)
        km_ln_slice(&ln, one, rs, re);
    if (!d2h) {
        /* last= carries the head of the final dequeued
         * record and cur= the unread count that ended the
         * drain -- on a miss they show what the cursor
         * actually held. */
        w25_ln_str(&ln, " last=");
        if (n > 0)
            km_ln_ctx(&ln, one, 0, n < 40 ? n : 40);
        w25_ln_str(&ln, " cur=");
        km_ln_long(&ln, rc);
    }
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_d2q);
    w25_ln_flush(&ln);

    /* --- ral: READ_ALL dumps the ring; the token reads back
     * byte-verified -- exactly one `<13>` + token + line-end
     * record (its own header's pri 13 = LOG_USER facility +
     * level 5, the userspace-boundary stamp) and the record's
     * bytes ride the mark verbatim in `rec=` ----------------- */
    n = w25_syslog(W25_SYSLOG_READ_ALL, rbuf, (long)sizeof rbuf);
    cnt = 0;
    pri = -1;
    rs = -1;
    re = -1;
    hits = n > 0 ? km_find_token(rbuf, n, &cnt, &pri, &rs, &re)
                 : 0;
    /* Diagnostic (uncounted w25kz channel): the raw dump window
     * around the first token byte -- the record's true shape,
     * header and all. */
    if (hits > 0) {
        long ti = 0, cs, ce, tlen = 0, k;
        /* pos= is the first byte offset where the token's own
         * chars actually match -- the compare bound is the
         * token's real length, never its NUL terminator (the
         * devkmsg dump is NUL-free, so a compare that ran
         * through the terminator could never match and could
         * only exhaust at the scan-end sentinel). */
        while (W25KM_TOKEN[tlen])
            tlen++;
        for (ti = 0; ti + tlen <= n; ti++) {
            for (k = 0; k < tlen; k++)
                if (rbuf[ti + k] != W25KM_TOKEN[k])
                    break;
            if (k == tlen)
                break;
        }
        cs = ti - 48 < 0 ? 0 : ti - 48;
        ce = ti + 48 > n ? n : ti + 48;
        w25_ln_str(&ln, "veridian-ldd guest: w25kz dbg pos=");
        km_ln_long(&ln, ti);
        w25_ln_str(&ln, " ctx=");
        km_ln_ctx(&ln, rbuf, cs, ce);
        w25_ln_flush(&ln);
    }
    ok_ral = n > 0 && hits == 1 && cnt == 1 && pri == 13;
    w25_ln_str(&ln, "veridian-ldd guest: w25km ral n=");
    km_ln_long(&ln, n);
    w25_ln_str(&ln, " hit=");
    km_ln_long(&ln, hits);
    w25_ln_str(&ln, " cnt=");
    km_ln_long(&ln, cnt);
    w25_ln_str(&ln, " pri=");
    km_ln_long(&ln, pri);
    w25_ln_str(&ln, " rec=");
    if (rs >= 0)
        km_ln_slice(&ln, rbuf, rs, re);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ral);
    w25_ln_flush(&ln);

    /* --- inv: the errno doors are honest ------------------- */
    rc_i1 = w25_syslog(99, one, (long)sizeof one);
    rc_i2 = w25_syslog(W25_SYSLOG_READ_ALL, rbuf, -1);
    ok_inv = rc_i1 == -W25_EINVAL && rc_i2 == -W25_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25km inv rc=");
    km_ln_long(&ln, rc_i1);
    w25_ln_str(&ln, " rc2=");
    km_ln_long(&ln, rc_i2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_flush(&ln);

    /* --- enf: the absent node names its errno -------------- */
    rc_e = w25_open("/dev/w25km-absent", O_RDWR, 0);
    ok_enf = rc_e == -W25_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25km enf rc=");
    km_ln_long(&ln, rc_e);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_enf);
    w25_ln_flush(&ln);

    ok = ok_ini && ok_opn && ok_wrt && ok_szb && ok_szu &&
         ok_red && ok_su2 && ok_d2q && ok_ral && ok_inv &&
         ok_enf;
    /* Every `all` field derives from a recorded event: the
     * mount mask + pid pair, the open/write rcs, both size
     * ops, the type-2 dequeue byte delta, the drained-to-token
     * read-back, the dump byte-check fields, and the two
     * errno doors. */
    w25_ln_str(&ln, "veridian-ldd guest: w25km all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " opn=");
    w25_ln_u32(&ln, (unsigned long)ok_opn);
    w25_ln_str(&ln, " wrt=");
    w25_ln_u32(&ln, (unsigned long)ok_wrt);
    w25_ln_str(&ln, " szb=");
    w25_ln_u32(&ln, (unsigned long)ok_szb);
    w25_ln_str(&ln, " szu=");
    w25_ln_u32(&ln, (unsigned long)ok_szu);
    w25_ln_str(&ln, " red=");
    w25_ln_u32(&ln, (unsigned long)ok_red);
    w25_ln_str(&ln, " su2=");
    w25_ln_u32(&ln, (unsigned long)ok_su2);
    w25_ln_str(&ln, " d2q=");
    w25_ln_u32(&ln, (unsigned long)ok_d2q);
    w25_ln_str(&ln, " ral=");
    w25_ln_u32(&ln, (unsigned long)ok_ral);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_str(&ln, " enf=");
    w25_ln_u32(&ln, (unsigned long)ok_enf);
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
