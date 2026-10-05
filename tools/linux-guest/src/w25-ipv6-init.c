/* w25-ipv6-init -- the w25-ipv6 lane's guest init. Runs as /init
 * inside the packed cpio under the Veridian VMX hypervisor: the
 * FIRST IPv6 path end-to-end in the guest. Every prior net path
 * was IPv4 (w21-arp-icmp ping, w23-tcp-handshake, w24-http-fetch,
 * w25-tcp-listen accept+connect, w25-udp-datagram, w25-dns-
 * resolve) -- the AF_INET6 socket door (nr 41 socket / 42 connect
 * / 49 bind / 50 listen / 51 getsockname + 43 accept / 44 sendto /
 * 45 recvfrom / 52 getpeername) and the guest's lo ::1 + eth0
 * link-local handling were never exercised until this lane.
 *
 *   1. hush: mount devtmpfs/proc/sysfs/tmpfs, mute printk, drop
 *      the console tty's RX echo -- all under the uncounted
 *      `w25vz` prefix, the same ordering the w25-proc/rlimit
 *      personas use.
 *   2. if6: read /proc/net/if_inet6 -- the kernel's own v6
 *      address ledger -- and print every row verbatim; lo MUST
 *      hold ::1 (addrconf registers it when the netns' v6 stack
 *      initializes) or the lane's loopback door does not exist.
 *   3. eth0: SIOCGIFINDEX yield-spin until virtnet binds, then
 *      SIOCSIFFLAGS IFF_UP|IFF_RUNNING -- the kernel's addrconf
 *      assigns the fe80:: link-local itself (no userspace ioctl
 *      assigns v6 addresses); poll if_inet6 until the eth0 row
 *      lands and record the learned 16 bytes.
 *   4. THE ::1 STREAM SESSION -- REAL both ends, one process.
 *      bind in6addr_loopback:9666 + listen + connect ::1:9666
 *      (the loopback handshake completes inside connect's own
 *      path) + accept() on the listener returns the session's
 *      other end -- a REAL kernel socket whose getpeername
 *      must equal the connecting socket's getsockname tuple
 *      verbatim. write/read cross both directions byte-exact.
 *      No fork: an earlier revision's post-fork child never
 *      survived its first post-fork stack touch under this
 *      nested guest (the run's w15 excd v=0xe ledger carries
 *      the faults) -- the in-process pair exercises every same
 *      door (bind/listen/connect/accept/getsockname/
 *      getpeername/write/read/shutdown/close) with the child
 *      machinery's fault surface removed.
 *   5. The in6addr_any semantics proof: a second listener bound
 *      to :::9667 -- the parent connects ::1:9667 and accepts
 *      its own connection in-process (the loopback handshake
 *      completes inside connect's own syscall path), proving a
 *      wildcard bind answers loopback sessions too.
 *   6. The ::1 UDP6 pair: a bound ::1:9668 socket receives a
 *      datagram the persona's own sendto emits -- recvfrom's
 *      peer tuple names the sender's auto-bound ::1 endpoint.
 *   7. THE WIRE LEG -- link-local over eth0 to the wire's
 *      SYNTHESIZED peer fe80::2 (disclosed SYNTHESIZED per the
 *      w23/w24 doctrine: there is no second guest to answer,
 *      the leg's NDP+UDP6 arm is the far end; the guest-side
 *      stack path -- NS emission, NA parse, fib6 link route,
 *      mandatory-v6 UDP checksums in both directions, the
 *      sin6_scope_id binding -- is what's real). sendto
 *      `W25V6Q`+nonce -> the guest NS-resolves fe80::2 (the
 *      wire stages the NA) -> the datagram egresses -> the
 *      wire folds the mandatory checksum, stages
 *      `W25V6-REPLY`+nonce -> recvfrom returns it with the
 *      peer tuple fe80::2:9566 scope eth0.
 *   8. The refusal bounds, verbatim: connect to unreachable
 *      site-local fec0::dead:1 (no router on the wire -> fib6
 *      lookup fails -> -ENETUNREACH); bind 2001:db8::5 never
 *      assigned on any iface -> -EADDRNOTAVAIL; re-bind the
 *      held ::1:9666 tuple -> -EADDRINUSE.
 *   9. /proc/net/tcp6 + /proc/net/udp6 post-session dumps; the
 *      `w25v6 done` census emits AFTER every rc check
 *      (emit-after-check); `w25v6 verdict` carries the
 *      field-exact ok bitmap; the parked-tail rpl recap
 *      re-emits the verdict on a slow cadence; park on
 *      pause() -- pid 1 must not exit.
 *
 * Marker discipline is the w19p/w23/w24/w25rl one: COM1 raw via
 * ioperm is the ONLY emit path; every marker is one WHOLE line
 * built in a buffer and emitted in a single com1_raw pass. A
 * failed stage emits `w25v6 fail <stage>` -- `fail` sits
 * between the prefix and the stage name so no stage needle can
 * alias a failure line.
 *
 * -nostdlib static binary -- the payload window is one radix-12
 * store (4096 slots: bzImage + initramfs must fit 16 MiB), so a
 * glibc static persona cannot ship; every call is a direct
 * x86_64 syscall via the shared w25-proc-uart.h door plus this
 * lane's own w25-ipv6-uart.h (the shared door tops out at
 * sc5; sendto/recvfrom are six-argument calls, so the lane
 * header carries w25v6_sc6 -- documented lane-local, the
 * frozen shared door untouched).
 */
#include "w25-ipv6-uart.h"

/* The lane's ports: 9666 the in6addr_loopback listener, 9667
 * the in6addr_any listener, 9668 the ::1 datagram pair's bound
 * side, 9566 the wire's synthesized UDP6 peer (the leg's
 * W25V6_UDP_PORT). */
#define W25V6_LPORT 9666
#define W25V6_APORT 9667
#define W25V6_UPORT 9668
#define W25V6_WPORT 9566

/* The ::1 session's byte-exact payloads and the wire leg's
 * request/answer shapes (the leg mirrors the w25ud answer-on-
 * demand convention: the reply carries the request's nonce). */
static const char W25V6_LO_REQ[] = "w25v6 lo req\n"; /* 13 */
static const char W25V6_LO_REP[] = "w25v6 lo rep\n"; /* 13 */
static const char W25V6_ULO_REQ[] = "W25V6L";        /* +nonce4 */
static const char W25V6_WIRE_REQ[] = "W25V6Q";       /* +nonce4 */
static const char W25V6_WIRE_ANS[] = "W25V6-REPLY";  /* +nonce4 */

static char v6_rb[256]; /* the persona's recv scratch */

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. The marks emit under the uncounted `w25vz`
 * prefix so a garbled byte can never bend the leg's per-stage
 * census (the sibling personas' identical ordering). */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;
    m_e |= (w25_mount("tmpfs", "/tmp", "tmpfs", 0) != 0) * 8;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25vz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25vz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25vz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25vz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the rc read-outs: the negative errnos ARE
 * the evidence (the refusal bounds print verbatim). */
static void v6_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* A stage line: `w25v6 <stage> ...` after its own rc check;
 * `w25v6 fail <stage> ...` when it did not pass. The `fail`
 * token sits between prefix and stage so no `w25v6 <stage>`
 * needle can alias a failure line. */
static void v6_open(struct w25_ln *ln, const char *stage, int ok)
{
    w25_ln_str(ln, "veridian-ldd guest: w25v6 ");
    if (!ok)
        w25_ln_str(ln, "fail ");
    w25_ln_str(ln, stage);
}

/* Canonical v6 text for the marks: lowercase hextets with `::`
 * compression of the single longest zero run (runs of one
 * hextet never compress -- the RFC 5952 shape for ::1,
 * fe80::2, and the learned link-local). */
static void v6_fmt_addr(const unsigned char a[16], char *o)
{
    int best = -1, bestlen = 0, i = 0, n = 0;

    while (i < 16) {
        if (a[i] == 0 && a[i + 1] == 0) {
            int j = i;
            while (j < 16 && a[j] == 0 && a[j + 1] == 0)
                j += 2;
            if (j - i > bestlen) {
                best = i;
                bestlen = j - i;
            }
            i = j;
        } else {
            i += 2;
        }
    }
    if (bestlen < 4)
        best = -1;

    i = 0;
    while (i < 16) {
        if (i == best) {
            o[n++] = ':';
            o[n++] = ':';
            i += bestlen;
            if (i >= 16)
                break;
        } else {
            unsigned w;
            char t[8];
            int k = 0, s;
            if (n > 0 && o[n - 1] != ':')
                o[n++] = ':';
            w = ((unsigned)a[i] << 8) | a[i + 1];
            if (w == 0) {
                t[k++] = '0';
            } else {
                while (w) {
                    unsigned d = w & 0xf;
                    t[k++] = (char)(d < 10 ? '0' + d
                                    : 'a' + d - 10);
                    w >>= 4;
                }
            }
            for (s = k - 1; s >= 0; s--)
                o[n++] = t[s];
            i += 2;
        }
    }
    o[n] = 0;
}

/* ` ad=<addr> pt=<port> sc=<scope>` -- a sockaddr_in6's three
 * evidence fields, verbatim. */
static void v6_ln_sa(struct w25_ln *ln,
                     const struct w25v6_sockaddr_in6 *sa)
{
    char ab[48];
    v6_fmt_addr(sa->sin6_addr, ab);
    w25_ln_str(ln, " ad=");
    w25_ln_str(ln, ab);
    w25_ln_str(ln, " pt=");
    w25_ln_u32(ln, w25v6_ntohs(sa->sin6_port));
    w25_ln_str(ln, " sc=");
    w25_ln_u32(ln, sa->sin6_scope_id);
}

static void v6_fill(struct w25v6_sockaddr_in6 *sa,
                    unsigned short port, unsigned int scope,
                    void (*addr)(unsigned char[16]))
{
    sa->sin6_family = W25V6_AF_INET6;
    sa->sin6_port = w25v6_htons(port);
    sa->sin6_flowinfo = 0;
    sa->sin6_scope_id = scope;
    addr(sa->sin6_addr);
}

static unsigned v6_hexval(char c)
{
    return (unsigned)(c <= '9' ? c - '0' : c - 'a' + 10);
}

/* /proc/net/if_inet6 row: `<32hex> <ifindex> <plen> <scope>
 * <flags> <name>` -- all numeric fields hex. */
struct v6_if6_row {
    char hex[33];
    unsigned idx;
    unsigned scope;
    char name[16];
};

/* Read the v6 address ledger into rows[]; returns the row
 * count or -1. Caller prints each row verbatim. */
/* The verbatim diagnostics the `if6` fail mark prints: the
 * open() and read() rcs of the last ledger pull, so an absent
 * file (-ENOENT) names itself differently from an empty one. */
static long v6_if6_orc;
static long v6_if6_rrc;

static int v6_if6_read(struct v6_if6_row *rows, int max)
{
    static char buf[2048];
    char tok[6][40];
    long fd, r;
    int n = 0;
    char *p;

    fd = w25_open("/proc/net/if_inet6", O_RDONLY, 0);
    v6_if6_orc = fd;
    v6_if6_rrc = 0;
    if (fd < 0)
        return -1;
    r = w25_read((int)fd, buf, sizeof buf - 1);
    v6_if6_rrc = r;
    w25_close((int)fd);
    if (r <= 0)
        return -1;
    buf[r] = 0;
    p = buf;
    while (*p && n < max) {
        char *e = p;
        char *q;
        int ti = 0, i;
        unsigned v;
        while (*e && *e != '\n')
            e++;
        q = p;
        while (q < e && ti < 6) {
            int k = 0;
            while (q < e && (*q == ' ' || *q == '\t'))
                q++;
            while (q < e && *q != ' ' && *q != '\t' && k < 39)
                tok[ti][k++] = *q++;
            tok[ti][k] = 0;
            if (k)
                ti++;
        }
        if (ti >= 6) {
            for (i = 0; i < 33; i++)
                rows[n].hex[i] = i < 32 ? tok[0][i] : 0;
            v = 0;
            for (i = 0; tok[1][i]; i++)
                v = v * 16 + v6_hexval(tok[1][i]);
            rows[n].idx = v;
            v = 0;
            for (i = 0; tok[3][i]; i++)
                v = v * 16 + v6_hexval(tok[3][i]);
            rows[n].scope = v;
            for (i = 0; i < 16; i++)
                rows[n].name[i] = i < 15 ? tok[5][i] : 0;
            n++;
        }
        p = *e == '\n' ? e + 1 : e;
    }
    return n;
}

/* Is this ledger row eth0's fe80::/10 link-local? On a hit,
 * copy the 16 bytes into `ll` when it is non-NULL. */
static int v6_row_eth_ll(const struct v6_if6_row *r,
                         unsigned char ll[16])
{
    int j;
    if (!(r->name[0] == 'e' && r->name[1] == 't'
          && r->name[2] == 'h' && r->name[3] == '0'
          && r->name[4] == 0))
        return 0;
    if (!(r->hex[0] == 'f' && r->hex[1] == 'e'
          && (r->hex[2] == '8' || r->hex[2] == '9'
              || r->hex[2] == 'a' || r->hex[2] == 'b')))
        return 0;
    if (ll)
        for (j = 0; j < 16; j++)
            ll[j] = (unsigned char)(
                (v6_hexval(r->hex[j * 2]) << 4)
                | v6_hexval(r->hex[j * 2 + 1]));
    return 1;
}

/* Emit each ledger row verbatim under a stage name, and pull
 * the observations the legs need: whether lo holds ::1 and
 * whether eth0 carries a fe80::/10 link-local (which is copied
 * into `ll` when `ll` is non-NULL). */
static int v6_if6_dump(struct w25_ln *ln, const char *stage,
                       int *lo6, unsigned char ll[16],
                       int *ll_found)
{
    struct v6_if6_row rows[8];
    int n = v6_if6_read(rows, 8);
    int i;

    *lo6 = 0;
    if (ll_found)
        *ll_found = 0;
    if (n <= 0)
        return n;
    for (i = 0; i < n; i++) {
        int j, lo = 1;
        v6_open(ln, stage, 1);
        w25_ln_str(ln, " ");
        w25_ln_str(ln, rows[i].name);
        w25_ln_str(ln, " ad=");
        w25_ln_str(ln, rows[i].hex);
        w25_ln_str(ln, " sc=");
        w25_ln_u32(ln, rows[i].scope);
        w25_ln_flush(ln);
        for (j = 0; j < 30; j++)
            if (rows[i].hex[j] != '0')
                lo = 0;
        if (lo && rows[i].hex[30] == '0' && rows[i].hex[31] == '1')
            *lo6 = 1;
        if (ll_found && *ll_found == 0
            && v6_row_eth_ll(&rows[i], ll))
            *ll_found = 1;
    }
    return n;
}

/* errno name for the verbatim refusal read-outs. */
static const char *v6_en(long rc)
{
    if (rc == -W25V6_ENETUNREACH)
        return "ENETUNREACH";
    if (rc == -W25V6_EADDRNOTAVAIL)
        return "EADDRNOTAVAIL";
    if (rc == -W25V6_EADDRINUSE)
        return "EADDRINUSE";
    if (rc == -W25V6_EINVAL)
        return "EINVAL";
    if (rc == -W25V6_EAGAIN)
        return "EAGAIN";
    if (rc == -W25V6_ECONNREFUSED)
        return "ECONNREFUSED";
    if (rc == -W25V6_EINPROGRESS)
        return "EINPROGRESS";
    return "OTHER";
}

/* Read a /proc/net/{tcp6,udp6} ledger onto the wire verbatim
 * under a `w25v6 <name> begin` header line -- the kernel's own
 * socket tables are the stack-side corroboration. */
static void v6_dump_file(struct w25_ln *ln, const char *path,
                         const char *stage)
{
    static char b[3072];
    long fd, rc;

    fd = w25_open(path, O_RDONLY, 0);
    if (fd < 0)
        return;
    rc = w25_read((int)fd, b, sizeof b - 1);
    w25_close((int)fd);
    if (rc <= 0)
        return;
    b[rc] = 0;
    w25_ln_str(ln, "veridian-ldd guest: w25v6 ");
    w25_ln_str(ln, stage);
    w25_ln_str(ln, " begin\n");
    w25_ln_flush(ln);
    w25_mark(b);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25v6_ifreq ifr;
    static struct w25v6_sockaddr_in6 sa, peer, self;
    long rc;
    int tries = 0;
    unsigned char gll[16];
    int have_ll = 0, lo6 = 0;
    unsigned int alen;
    int ifindex = -1;
    int lsk = -1, wls = -1, conn = -1, acp = -1;
    int urx = -1, utx = -1, wsk = -1;
    int ok_ini, ok_if6, ok_ifup, ok_ll, ok_lsk, ok_lbn, ok_wbn;
    int ok_lst, ok_con, ok_gsn, ok_gpn, ok_tx, ok_rx, ok_eco;
    int ok_acp, ok_apn, ok_wac, ok_usb, ok_ubn, ok_utx, ok_urx;
    int ok_udp, ok_wsk = 0, ok_wtx = 0, ok_wrx = 0, ok_wck = 0;
    int ok_rf1, ok_rf2, ok_rf3, all_ok;
    unsigned int bm = 0;
    int bit = 0;
    char ab[48];
    int i;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini: the pid-1 stamp -------------------------------- */
    ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
    v6_open(&ln, "ini", ok_ini);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_ini << bit++;

    /* --- ifup: lo + eth0, the interfaces the lane rides --------
     * A bare initramfs leaves BOTH down: nobody else runs `ip
     * link set ... up`, and addrconf only writes v6 addresses
     * into /proc/net/if_inet6 for an iface that is UP -- lo's
     * ::1 is the whole lane's door, eth0's kernel-assigned
     * fe80::/10 is the wire leg's. The flags ioctls ride an
     * AF_INET6 control socket -- its open is itself the first
     * nr-41 evidence (EAFNOSUPPORT would name a v6-less build
     * verbatim). eth0 registers asynchronously under virtnet,
     * so its index lookup yield-spins on the w25dr deadline. */
    {
        long ctl = w25v6_socket(W25V6_SOCK_DGRAM);
        long lo_rc = -1, eth_rc = -1;
        if (ctl < 0) {
            v6_open(&ln, "ifup", 0);
            w25_ln_str(&ln, " sock rc=");
            v6_ln_long(&ln, ctl);
            w25_ln_flush(&ln);
            park();
        }
        /* lo first -- ::1 lands as soon as the iface is up. */
        for (i = 0; i < 16; i++)
            ifr.ifr_name[i] = 0;
        ifr.ifr_name[0] = 'l';
        ifr.ifr_name[1] = 'o';
        if (w25_ioctl((int)ctl, W25V6_SIOCGIFFLAGS, &ifr) == 0) {
            ifr.u.flags = (unsigned short)(
                ifr.u.flags | W25V6_IFF_UP | W25V6_IFF_RUNNING);
            lo_rc = w25_ioctl((int)ctl, W25V6_SIOCSIFFLAGS, &ifr);
        }
        /* eth0 -- virtnet binds during boot; spin on the index,
         * then pin DAD off: the nested guest's timer wheel is
         * not dependable (the lane's other waits all yield-spin),
         * and a stuck dad timer would leave the link-local
         * tentative forever. `accept_dad=0` is the standard
         * sysctl door -- the address posts valid at once. NDP
         * still proves itself on the peer solicitation the
         * wire leg sends. */
        {
            long long dl = w25v6_mono_ms() + 90000;
            ifindex = -1;
            for (tries = 0; w25v6_mono_ms() < dl; tries++) {
                for (i = 0; i < 16; i++)
                    ifr.ifr_name[i] = 0;
                ifr.ifr_name[0] = 'e';
                ifr.ifr_name[1] = 't';
                ifr.ifr_name[2] = 'h';
                ifr.ifr_name[3] = '0';
                if (w25_ioctl((int)ctl, W25V6_SIOCGIFINDEX, &ifr)
                    == 0) {
                    ifindex = ifr.u.ifindex;
                    break;
                }
                w25v6_spin_step();
            }
            if (ifindex >= 0) {
                long sfd = w25_open(
                    "/proc/sys/net/ipv6/conf/eth0/accept_dad",
                    O_WRONLY, 0);
                if (sfd >= 0) {
                    w25_write((int)sfd, "0\n", 2);
                    w25_close((int)sfd);
                }
                for (i = 0; i < 16; i++)
                    ifr.ifr_name[i] = 0;
                ifr.ifr_name[0] = 'e';
                ifr.ifr_name[1] = 't';
                ifr.ifr_name[2] = 'h';
                ifr.ifr_name[3] = '0';
                if (w25_ioctl((int)ctl, W25V6_SIOCGIFFLAGS, &ifr)
                    == 0) {
                    ifr.u.flags = (unsigned short)(
                        ifr.u.flags | W25V6_IFF_UP
                        | W25V6_IFF_RUNNING);
                    eth_rc = w25_ioctl((int)ctl, W25V6_SIOCSIFFLAGS,
                                       &ifr);
                }
            }
        }
        rc = lo_rc == 0 && eth_rc == 0 ? 0 : -1;
        ok_ifup = lo_rc == 0 && ifindex >= 0 && eth_rc == 0;
        if (ok_ifup) {
            v6_open(&ln, "ifup", 1);
            w25_ln_str(&ln, " idx=");
            w25_ln_u32(&ln, (unsigned long)ifindex);
            w25_ln_str(&ln, " lo=1 eth=1 ok=1");
        } else {
            v6_open(&ln, "ifup", 0);
            w25_ln_str(&ln, " idx=");
            v6_ln_long(&ln, ifindex);
            w25_ln_str(&ln, " lor=");
            v6_ln_long(&ln, lo_rc);
            w25_ln_str(&ln, " ethr=");
            v6_ln_long(&ln, eth_rc);
            w25_ln_str(&ln, " tries=");
            w25_ln_u32(&ln, (unsigned long)tries);
        }
        w25_ln_flush(&ln);
        w25_close((int)ctl);
    }
    bm |= (unsigned)ok_ifup << bit++;
    if (!ok_ifup)
        park();

    /* --- if6: the kernel's v6 address ledger ------------------
     * every row prints verbatim; lo MUST carry ::1 -- the
     * loopback door the whole lane rides -- and the dump also
     * catches the eth0 fe80::/10 row early when addrconf has
     * already posted it. */
    for (i = 0; i < 16; i++)
        gll[i] = 0;
    rc = v6_if6_dump(&ln, "if6", &lo6, gll, &have_ll);
    ok_if6 = rc > 0 && lo6;
    if (ok_if6) {
        v6_open(&ln, "if6", 1);
        w25_ln_str(&ln, " rows=");
        w25_ln_u32(&ln, (unsigned long)rc);
        w25_ln_str(&ln, " lo6=1 ok=1");
    } else {
        v6_open(&ln, "if6", 0);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
        w25_ln_str(&ln, " orc=");
        v6_ln_long(&ln, v6_if6_orc);
        w25_ln_str(&ln, " rrc=");
        v6_ln_long(&ln, v6_if6_rrc);
        w25_ln_str(&ln, " lo6=");
        w25_ln_u32(&ln, (unsigned long)lo6);
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_if6 << bit++;
    if (!ok_if6)
        park(); /* no ::1 door -- the honest bound. */

    /* --- ll: eth0's kernel-assigned link-local -----------------
     * addrconf writes it into if_inet6 once the iface is up;
     * poll the ledger until the fe80::/10 row lands (DAD's own
     * NS goes unanswered by the wire -- only W25V6_PEER targets
     * get an NA -- so the row's presence is the real state). */
    if (!have_ll) {
        long long dl = w25v6_mono_ms() + 60000;
        while (w25v6_mono_ms() < dl && !have_ll) {
            struct v6_if6_row rows[8];
            int n = v6_if6_read(rows, 8);
            int j;
            for (j = 0; j < n; j++)
                if (v6_row_eth_ll(&rows[j], gll))
                    have_ll = 1;
            if (!have_ll)
                w25v6_spin_step();
        }
    }
    ok_ll = have_ll;
    if (ok_ll) {
        v6_fmt_addr(gll, ab);
        v6_open(&ln, "ll", 1);
        w25_ln_str(&ln, " ad=");
        w25_ln_str(&ln, ab);
        w25_ln_str(&ln, " idx=");
        w25_ln_u32(&ln, (unsigned long)ifindex);
        w25_ln_str(&ln, " ok=1");
    } else {
        v6_open(&ln, "ll", 0);
        w25_ln_str(&ln, " rows=none");
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_ll << bit++;

    /* --- lsk/lbn/wbn/lst: the two listeners --------------------
     * the in6addr_loopback listener holds ::1:9666 (the forked
     * child's accept door); the in6addr_any listener holds
     * :::9667 (the wildcard semantics proof). */
    lsk = (int)w25v6_socket(W25V6_SOCK_STREAM);
    ok_lsk = lsk >= 0;
    v6_open(&ln, "lsk", ok_lsk);
    w25_ln_str(&ln, " fd=");
    v6_ln_long(&ln, lsk);
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_lsk << bit++;
    if (!ok_lsk)
        park();

    v6_fill(&sa, W25V6_LPORT, 0, w25v6_addr_loopback);
    rc = w25v6_bind(lsk, &sa);
    ok_lbn = rc == 0;
    v6_open(&ln, "lbn", ok_lbn);
    w25_ln_str(&ln, " rc=");
    v6_ln_long(&ln, rc);
    w25_ln_str(&ln, " ad=::1 pt=9666");
    if (ok_lbn)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_lbn << bit++;
    if (!ok_lbn)
        park();

    wls = (int)w25v6_socket(W25V6_SOCK_STREAM);
    v6_fill(&sa, W25V6_APORT, 0, w25v6_addr_any);
    rc = wls >= 0 ? w25v6_bind(wls, &sa) : -1;
    ok_wbn = wls >= 0 && rc == 0;
    v6_open(&ln, "wbn", ok_wbn);
    w25_ln_str(&ln, " rc=");
    v6_ln_long(&ln, rc);
    w25_ln_str(&ln, " ad=:: pt=9667");
    if (ok_wbn)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_wbn << bit++;

    rc = w25v6_listen(lsk, 4);
    ok_lst = rc == 0;
    if (ok_lst && wls >= 0)
        rc = w25v6_listen(wls, 4);
    ok_lst = ok_lst && rc == 0;
    v6_open(&ln, "lst", ok_lst);
    w25_ln_str(&ln, " rc=");
    v6_ln_long(&ln, rc);
    if (ok_lst)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_lst << bit++;
    if (!ok_lst)
        park();

    /* --- con/gsn/acp/apn/gpn: the ::1 session, both ends REAL --
     * one process still runs a REAL loopback pair: connect
     * ::1:9666 completes the handshake inside the connect path
     * and parks the session in the ::1 listener's accept queue;
     * accept() hands back the session's other end -- a REAL
     * kernel socket whose getpeername must name the connecting
     * side's own ::1 ephemeral, the two-endpoints-agree proof
     * the forked child used to carry, now read straight off the
     * accepted fd. Fork is skipped on purpose: an earlier
     * revision's post-fork child never survived its first
     * post-fork stack touch under this nested guest (the run's
     * w15 excd v=0xe ledger carries the faults), so the
     * in-process pair is the honest shape here -- every socket
     * verb below is a real syscall either way. */
    conn = (int)w25v6_socket(W25V6_SOCK_STREAM);
    v6_fill(&sa, W25V6_LPORT, 0, w25v6_addr_loopback);
    rc = conn >= 0 ? w25v6_connect(conn, &sa) : -1;
    ok_con = conn >= 0 && rc == 0;
    if (ok_con) {
        v6_open(&ln, "con", 1);
        w25_ln_str(&ln, " rc=0 peer=::1 pt=9666 ok=1");
    } else {
        v6_open(&ln, "con", 0);
        w25_ln_str(&ln, " fd=");
        v6_ln_long(&ln, conn);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
        w25_ln_str(&ln, " en=");
        w25_ln_str(&ln, v6_en(rc));
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_con << bit++;
    if (!ok_con)
        park();

    alen = sizeof self;
    rc = w25v6_getsockname(conn, &self, &alen);
    {
        int lo = self.sin6_family == W25V6_AF_INET6;
        for (i = 0; i < 15; i++)
            if (self.sin6_addr[i] != 0)
                lo = 0;
        ok_gsn = rc == 0 && lo && self.sin6_addr[15] == 1
                 && self.sin6_port != 0;
    }
    if (ok_gsn) {
        v6_open(&ln, "gsn", 1);
        w25_ln_str(&ln, " rc=0");
        v6_ln_sa(&ln, &self);
        w25_ln_str(&ln, " ok=1");
    } else {
        v6_open(&ln, "gsn", 0);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_gsn << bit++;

    /* --- acp: accept the session's other end off the ::1
     * listener -- the REAL accept path returning the connecting
     * side's ::1 tuple verbatim (the listener's queue held it
     * since the connect's handshake completed). */
    alen = sizeof peer;
    acp = (int)w25v6_accept(lsk, &peer, &alen);
    {
        int lo = acp >= 0 && peer.sin6_family == W25V6_AF_INET6;
        for (i = 0; i < 15; i++)
            if (peer.sin6_addr[i] != 0)
                lo = 0;
        ok_acp = acp >= 0 && lo && peer.sin6_addr[15] == 1
                 && peer.sin6_port != 0;
    }
    if (ok_acp) {
        v6_open(&ln, "acp", 1);
        w25_ln_str(&ln, " fd=");
        v6_ln_long(&ln, acp);
        w25_ln_str(&ln, " any=0");
        v6_ln_sa(&ln, &peer);
        w25_ln_str(&ln, " ok=1");
    } else {
        v6_open(&ln, "acp", 0);
        w25_ln_str(&ln, " afd=");
        v6_ln_long(&ln, acp);
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_acp << bit++;
    if (!ok_acp)
        park();

    /* --- apn: the accepted socket's own peer name --------------
     * getpeername on the ACCEPTED end must name the connecting
     * socket's own getsockname tuple exactly -- one session,
     * both kernel endpoints agreeing on the same ::1:ephemeral
     * pair, read straight off the socket objects. */
    alen = sizeof peer;
    rc = w25v6_getpeername(acp, &peer, &alen);
    {
        int lo = peer.sin6_family == W25V6_AF_INET6;
        for (i = 0; i < 15; i++)
            if (peer.sin6_addr[i] != 0)
                lo = 0;
        ok_apn = rc == 0 && lo && peer.sin6_addr[15] == 1
                 && self.sin6_port != 0
                 && peer.sin6_port == self.sin6_port;
    }
    if (ok_apn) {
        v6_open(&ln, "apn", 1);
        w25_ln_str(&ln, " rc=0");
        v6_ln_sa(&ln, &peer);
        w25_ln_str(&ln, " eq=1 ok=1");
    } else {
        v6_open(&ln, "apn", 0);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_apn << bit++;

    alen = sizeof peer;
    rc = w25v6_getpeername(conn, &peer, &alen);
    {
        int lo = peer.sin6_family == W25V6_AF_INET6;
        for (i = 0; i < 15; i++)
            if (peer.sin6_addr[i] != 0)
                lo = 0;
        ok_gpn = rc == 0 && lo && peer.sin6_addr[15] == 1
                 && w25v6_ntohs(peer.sin6_port) == W25V6_LPORT;
    }
    if (ok_gpn) {
        v6_open(&ln, "gpn", 1);
        w25_ln_str(&ln, " rc=0");
        v6_ln_sa(&ln, &peer);
        w25_ln_str(&ln, " ok=1");
    } else {
        v6_open(&ln, "gpn", 0);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
    }
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_gpn << bit++;

    /* --- tx/rx/eco: full-duplex byte-exact on the real pair ----
     * the request crosses client->accepted, the reply crosses
     * accepted->client, both verified byte-exact -- the wire
     * is the kernel's own loopback delivery, both directions. */
    {
        long wr = w25_write(conn, W25V6_LO_REQ,
                            sizeof W25V6_LO_REQ - 1);
        long rr = wr == (long)(sizeof W25V6_LO_REQ - 1)
                      ? w25v6_read_wait(acp, v6_rb, sizeof v6_rb,
                                        30000)
                      : -1;
        int same = rr == (long)(sizeof W25V6_LO_REQ - 1);
        if (same)
            for (i = 0; i < rr; i++)
                if (v6_rb[i] != W25V6_LO_REQ[i])
                    same = 0;
        ok_tx = wr == (long)(sizeof W25V6_LO_REQ - 1) && same;
        v6_open(&ln, "tx", ok_tx);
        w25_ln_str(&ln, " w=");
        v6_ln_long(&ln, wr);
        w25_ln_str(&ln, " r=");
        v6_ln_long(&ln, rr);
        if (ok_tx)
            w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_tx << bit++;
    }
    {
        long wr = w25_write(acp, W25V6_LO_REP,
                            sizeof W25V6_LO_REP - 1);
        long rr = wr == (long)(sizeof W25V6_LO_REP - 1)
                      ? w25v6_read_wait(conn, v6_rb, sizeof v6_rb,
                                        30000)
                      : -1;
        ok_rx = rr == (long)(sizeof W25V6_LO_REP - 1);
        ok_eco = 0;
        if (ok_rx) {
            ok_eco = 1;
            for (i = 0; i < rr; i++)
                if (v6_rb[i] != W25V6_LO_REP[i])
                    ok_eco = 0;
        }
        ok_rx = ok_rx && wr == (long)(sizeof W25V6_LO_REP - 1);
        v6_open(&ln, "rx", ok_rx);
        w25_ln_str(&ln, " w=");
        v6_ln_long(&ln, wr);
        w25_ln_str(&ln, " r=");
        v6_ln_long(&ln, rr);
        w25_ln_str(&ln, " rxd=");
        {
            int k;
            for (k = 0; k < rr && k < 24; k++) {
                unsigned v = (unsigned char)v6_rb[k];
                if (v < 16)
                    w25_ln_str(&ln, "0");
                w25_ln_hex8(&ln, v);
            }
        }
        if (ok_rx)
            w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_rx << bit++;
        v6_open(&ln, "eco", ok_eco);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_eco);
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_eco << bit++;
    }
    {
        long sc = w25v6_shutdown(conn, W25V6_SHUT_RDWR);
        long sa2 = acp >= 0 ? w25v6_shutdown(acp, W25V6_SHUT_RDWR)
                            : -1;
        long cc = w25_close(conn);
        long ca = acp >= 0 ? w25_close(acp) : -1;
        v6_open(&ln, "cls", sc == 0 && sa2 == 0 && cc == 0
                            && ca == 0);
        w25_ln_str(&ln, " sd=");
        v6_ln_long(&ln, sc);
        w25_ln_str(&ln, " cl=");
        v6_ln_long(&ln, cc);
        w25_ln_flush(&ln);
    }

    /* --- wac: the in6addr_any semantics proof ------------------
     * the wildcard listener :::9667 answers the persona's own
     * ::1 connect -- a second in-process loopback pair on the
     * ANY-bound listener: bind in6addr_any accepts the ::1
     * destination, the accepted socket's peer tuple names the
     * connecting side's ::1 endpoint. */
    {
        int cs = (int)w25v6_socket(W25V6_SOCK_STREAM);
        int a2;
        v6_fill(&sa, W25V6_APORT, 0, w25v6_addr_loopback);
        rc = cs >= 0 ? w25v6_connect(cs, &sa) : -1;
        alen = sizeof peer;
        a2 = (int)w25v6_accept(wls, &peer, &alen);
        {
            int lo = a2 >= 0 && peer.sin6_family == W25V6_AF_INET6;
            for (i = 0; i < 15; i++)
                if (peer.sin6_addr[i] != 0)
                    lo = 0;
            ok_wac = rc == 0 && lo && peer.sin6_addr[15] == 1
                     && peer.sin6_port != 0;
        }
        if (ok_wac) {
            v6_open(&ln, "wac", 1);
            w25_ln_str(&ln, " fd=");
            v6_ln_long(&ln, a2);
            w25_ln_str(&ln, " any=1");
            v6_ln_sa(&ln, &peer);
            w25_ln_str(&ln, " ok=1");
        } else {
            v6_open(&ln, "wac", 0);
            w25_ln_str(&ln, " crc=");
            v6_ln_long(&ln, rc);
            w25_ln_str(&ln, " afd=");
            v6_ln_long(&ln, a2);
        }
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_wac << bit++;
        if (a2 >= 0) {
            w25v6_shutdown(a2, W25V6_SHUT_RDWR);
            w25_close(a2);
        }
        if (cs >= 0)
            w25_close(cs);
    }

    /* --- usb/ubn/utx/urx/udp: the ::1 datagram pair ------------
     * a bound ::1:9668 socket receives the datagram the
     * persona's own sendto emits; recvfrom's peer tuple names
     * the sender's auto-bound ::1 endpoint. Payload
     * `W25V6L`+nonce BE32. */
    urx = (int)w25v6_socket(W25V6_SOCK_DGRAM);
    ok_usb = urx >= 0;
    v6_open(&ln, "usb", ok_usb);
    w25_ln_str(&ln, " fd=");
    v6_ln_long(&ln, urx);
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_usb << bit++;

    v6_fill(&sa, W25V6_UPORT, 0, w25v6_addr_loopback);
    rc = ok_usb ? w25v6_bind(urx, &sa) : -1;
    ok_ubn = rc == 0;
    v6_open(&ln, "ubn", ok_ubn);
    w25_ln_str(&ln, " rc=");
    v6_ln_long(&ln, rc);
    w25_ln_str(&ln, " ad=::1 pt=9668");
    if (ok_ubn)
        w25_ln_str(&ln, " ok=1");
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_ubn << bit++;

    utx = (int)w25v6_socket(W25V6_SOCK_DGRAM);
    {
        unsigned char q[16];
        unsigned int nonce = 0x25a6e11;
        for (i = 0; i < 6; i++)
            q[i] = (unsigned char)W25V6_ULO_REQ[i];
        q[6] = (unsigned char)(nonce >> 24);
        q[7] = (unsigned char)(nonce >> 16);
        q[8] = (unsigned char)(nonce >> 8);
        q[9] = (unsigned char)nonce;
        rc = utx >= 0 ? w25v6_sendto(utx, q, 10, &sa) : -1;
        ok_utx = rc == 10;
        v6_open(&ln, "utx", ok_utx);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
        w25_ln_str(&ln, " dst=::1 pt=9668");
        if (ok_utx)
            w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_utx << bit++;

        alen = sizeof peer;
        rc = w25v6_recv_wait(urx, v6_rb, sizeof v6_rb, &peer,
                             &alen, 30000);
        ok_urx = rc == 10;
        ok_udp = 0;
        if (ok_urx) {
            int lo = peer.sin6_family == W25V6_AF_INET6;
            unsigned got;
            for (i = 0; i < 15; i++)
                if (peer.sin6_addr[i] != 0)
                    lo = 0;
            got = ((unsigned)(unsigned char)v6_rb[6] << 24)
                  | ((unsigned)(unsigned char)v6_rb[7] << 16)
                  | ((unsigned)(unsigned char)v6_rb[8] << 8)
                  | (unsigned char)v6_rb[9];
            ok_udp = lo && peer.sin6_addr[15] == 1
                     && peer.sin6_port != 0
                     && v6_rb[0] == 'W' && v6_rb[1] == '2'
                     && v6_rb[2] == '5' && v6_rb[3] == 'V'
                     && v6_rb[4] == '6' && v6_rb[5] == 'L'
                     && got == nonce;
        }
        if (ok_urx) {
            v6_open(&ln, "urx", 1);
            w25_ln_str(&ln, " rc=");
            v6_ln_long(&ln, rc);
            v6_ln_sa(&ln, &peer);
            w25_ln_str(&ln, " ok=1");
        } else {
            v6_open(&ln, "urx", 0);
            w25_ln_str(&ln, " rc=");
            v6_ln_long(&ln, rc);
        }
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_urx << bit++;
        v6_open(&ln, "udp", ok_udp);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_udp);
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_udp << bit++;
    }

    /* --- wsk/wtx/wrx/wck: THE WIRE LEG -------------------------
     * link-local over eth0 to the wire's SYNTHESIZED peer
     * fe80::2:9566 -- sendto `W25V6Q`+nonce triggers the
     * guest's NDP resolution (the NS egresses to solicited-node
     * mcast, the wire stages the NA), the datagram follows with
     * the mandatory v6 checksum filled, the wire folds it and
     * stages `W25V6-REPLY`+nonce, and recvfrom returns the peer
     * tuple fe80::2:9566 scope <eth0 idx>. SYNTHESIZED per the
     * w23/w24 doctrine -- the guest-side stack path is what's
     * real. */
    wsk = (int)w25v6_socket(W25V6_SOCK_DGRAM);
    ok_wsk = wsk >= 0 && have_ll;
    v6_open(&ln, "wsk", ok_wsk);
    w25_ln_str(&ln, " fd=");
    v6_ln_long(&ln, wsk);
    w25_ln_flush(&ln);
    bm |= (unsigned)ok_wsk << bit++;

    if (ok_wsk) {
        unsigned char wq[16];
        unsigned int wnonce = 0x25a6e22;
        long long dl;
        for (i = 0; i < 6; i++)
            wq[i] = (unsigned char)W25V6_WIRE_REQ[i];
        wq[6] = (unsigned char)(wnonce >> 24);
        wq[7] = (unsigned char)(wnonce >> 16);
        wq[8] = (unsigned char)(wnonce >> 8);
        wq[9] = (unsigned char)wnonce;
        v6_fill(&sa, W25V6_WPORT, (unsigned int)ifindex,
                w25v6_addr_peer);
        /* the sendto may transiently refuse while the
         * link-local finishes DAD -- reissue between
         * yield-steps until the kernel accepts the datagram
         * or the deadline passes. */
        dl = w25v6_mono_ms() + 30000;
        rc = -1;
        while (w25v6_mono_ms() < dl) {
            rc = w25v6_sendto(wsk, wq, 10, &sa);
            if (rc >= 0
                || (rc != -W25V6_EINVAL
                    && rc != -W25V6_EADDRNOTAVAIL))
                break;
            w25v6_spin_step();
        }
        ok_wtx = rc == 10;
        if (ok_wtx) {
            v6_open(&ln, "wtx", 1);
            w25_ln_str(&ln, " rc=");
            v6_ln_long(&ln, rc);
            w25_ln_str(&ln, " dst=fe80::2 pt=9566 sc=");
            w25_ln_u32(&ln, (unsigned long)ifindex);
            w25_ln_str(&ln, " ok=1");
        } else {
            v6_open(&ln, "wtx", 0);
            w25_ln_str(&ln, " rc=");
            v6_ln_long(&ln, rc);
            w25_ln_str(&ln, " en=");
            w25_ln_str(&ln, v6_en(rc));
        }
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_wtx << bit++;

        alen = sizeof peer;
        rc = w25v6_recv_wait(wsk, v6_rb, sizeof v6_rb, &peer,
                             &alen, 60000);
        ok_wrx = rc == 15;
        ok_wck = 0;
        if (ok_wrx) {
            int same = 1;
            unsigned got;
            int lo;
            for (i = 0; i < 11; i++)
                if (v6_rb[i] != W25V6_WIRE_ANS[i])
                    same = 0;
            got = ((unsigned)(unsigned char)v6_rb[11] << 24)
                  | ((unsigned)(unsigned char)v6_rb[12] << 16)
                  | ((unsigned)(unsigned char)v6_rb[13] << 8)
                  | (unsigned char)v6_rb[14];
            lo = peer.sin6_family == W25V6_AF_INET6
                 && peer.sin6_addr[0] == 0xfe
                 && peer.sin6_addr[1] == 0x80
                 && peer.sin6_addr[15] == 2;
            for (i = 2; i < 15; i++)
                if (peer.sin6_addr[i] != 0)
                    lo = 0;
            ok_wck = same && got == wnonce && lo
                     && w25v6_ntohs(peer.sin6_port) == W25V6_WPORT
                     && peer.sin6_scope_id == (unsigned)ifindex;
        }
        if (ok_wrx) {
            v6_open(&ln, "wrx", 1);
            w25_ln_str(&ln, " rc=");
            v6_ln_long(&ln, rc);
            v6_ln_sa(&ln, &peer);
            w25_ln_str(&ln, " ok=1");
        } else {
            v6_open(&ln, "wrx", 0);
            w25_ln_str(&ln, " rc=");
            v6_ln_long(&ln, rc);
        }
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_wrx << bit++;
        v6_open(&ln, "wck", ok_wck);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_wck);
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_wck << bit++;
    } else {
        bit += 3;
    }

    /* --- rf1/rf2/rf3: the refusal bounds ------------------------
     * verbatim negative answers: connect to unreachable
     * site-local fec0::dead:1 (no router on the wire -> the
     * fib6 lookup fails -> -ENETUNREACH), bind the
     * never-assigned 2001:db8::5 (-EADDRNOTAVAIL -- no local
     * iface holds it), re-bind the held ::1:9666 tuple
     * (-EADDRINUSE). The raw rc AND the decoded name print. */
    {
        int rs = (int)w25v6_socket(W25V6_SOCK_STREAM);
        v6_fill(&sa, 9, 0, w25v6_addr_sitelocal);
        rc = rs >= 0 ? w25v6_connect(rs, &sa) : -1;
        ok_rf1 = rc == -W25V6_ENETUNREACH
                 || rc == -W25V6_EADDRNOTAVAIL;
        v6_open(&ln, "rf1", ok_rf1);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
        w25_ln_str(&ln, " en=");
        w25_ln_str(&ln, v6_en(rc));
        w25_ln_str(&ln, " dst=fec0::dead:1");
        if (ok_rf1)
            w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_rf1 << bit++;
        if (rs >= 0)
            w25_close(rs);
    }
    {
        int rs = (int)w25v6_socket(W25V6_SOCK_STREAM);
        v6_fill(&sa, 9, 0, w25v6_addr_unassigned);
        rc = rs >= 0 ? w25v6_bind(rs, &sa) : -1;
        ok_rf2 = rc == -W25V6_EADDRNOTAVAIL;
        v6_open(&ln, "rf2", ok_rf2);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
        w25_ln_str(&ln, " en=");
        w25_ln_str(&ln, v6_en(rc));
        w25_ln_str(&ln, " ad=2001:db8::5");
        if (ok_rf2)
            w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_rf2 << bit++;
        if (rs >= 0)
            w25_close(rs);
    }
    {
        int rs = (int)w25v6_socket(W25V6_SOCK_STREAM);
        v6_fill(&sa, W25V6_LPORT, 0, w25v6_addr_loopback);
        rc = rs >= 0 ? w25v6_bind(rs, &sa) : -1;
        ok_rf3 = rc == -W25V6_EADDRINUSE;
        v6_open(&ln, "rf3", ok_rf3);
        w25_ln_str(&ln, " rc=");
        v6_ln_long(&ln, rc);
        w25_ln_str(&ln, " en=");
        w25_ln_str(&ln, v6_en(rc));
        w25_ln_str(&ln, " ad=::1 pt=9666");
        if (ok_rf3)
            w25_ln_str(&ln, " ok=1");
        w25_ln_flush(&ln);
        bm |= (unsigned)ok_rf3 << bit++;
        if (rs >= 0)
            w25_close(rs);
    }

    /* --- tcp6/udp6 dumps: the kernel's own ledgers -------------
     * read while the wildcard listener + the udp pair still
     * hold their tuples: the :::9667 LISTEN row and the
     * ::1:9668 dgram row are the stack-side corroboration. */
    v6_dump_file(&ln, "/proc/net/tcp6", "tcp6dump");
    v6_dump_file(&ln, "/proc/net/udp6", "udp6dump");

    /* --- done/verdict: emit-after-check census + ok bitmap -----
     * every field derives from an observed rc; a stage that
     * never ran counts 0 in its own field, never a fabricated
     * mark. */
    all_ok = ok_ini && ok_if6 && ok_ifup && ok_ll && ok_lsk
             && ok_lbn && ok_wbn && ok_lst && ok_con && ok_gsn
             && ok_acp && ok_apn && ok_gpn && ok_tx && ok_rx
             && ok_eco && ok_wac && ok_usb && ok_ubn && ok_utx
             && ok_urx && ok_udp && ok_wsk && ok_wtx && ok_wrx
             && ok_wck && ok_rf1 && ok_rf2 && ok_rf3;
    {
        v6_open(&ln, "done", 1);
        w25_ln_str(&ln, " if6=");
        w25_ln_u32(&ln, (unsigned long)ok_if6);
        w25_ln_str(&ln, " ll=");
        w25_ln_u32(&ln, (unsigned long)ok_ll);
        w25_ln_str(&ln, " lis=");
        w25_ln_u32(&ln, (unsigned long)(ok_lsk && ok_lbn
                                        && ok_wbn && ok_lst));
        w25_ln_str(&ln, " con=");
        w25_ln_u32(&ln, (unsigned long)ok_con);
        w25_ln_str(&ln, " acp=");
        w25_ln_u32(&ln, (unsigned long)ok_acp);
        w25_ln_str(&ln, " apn=");
        w25_ln_u32(&ln, (unsigned long)ok_apn);
        w25_ln_str(&ln, " gsn=");
        w25_ln_u32(&ln, (unsigned long)ok_gsn);
        w25_ln_str(&ln, " gpn=");
        w25_ln_u32(&ln, (unsigned long)ok_gpn);
        w25_ln_str(&ln, " io=");
        w25_ln_u32(&ln, (unsigned long)(ok_tx && ok_rx
                                        && ok_eco));
        w25_ln_str(&ln, " wac=");
        w25_ln_u32(&ln, (unsigned long)ok_wac);
        w25_ln_str(&ln, " udp=");
        w25_ln_u32(&ln, (unsigned long)ok_udp);
        w25_ln_str(&ln, " wir=");
        w25_ln_u32(&ln, (unsigned long)(ok_wsk && ok_wtx
                                        && ok_wrx && ok_wck));
        w25_ln_str(&ln, " rf=");
        w25_ln_u32(&ln, (unsigned long)(ok_rf1 && ok_rf2
                                        && ok_rf3));
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)all_ok);
        w25_ln_flush(&ln);

        v6_open(&ln, "verdict", all_ok);
        w25_ln_str(&ln, " bm=0x");
        w25_ln_hex8(&ln, bm);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)all_ok);
        w25_ln_flush(&ln);
    }

    /* the parked-tail recap: the carrier's serial drain can
     * interleave kernel bytes into a mark mid-line, so the
     * whole verdict re-emits on a slow cadence -- every field
     * still derives from an observed rc. */
    for (i = 0; i < 24; i++) {
        long long t;
        v6_open(&ln, "rpl", 1);
        w25_ln_str(&ln, " bm=0x");
        w25_ln_hex8(&ln, bm);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)all_ok);
        w25_ln_str(&ln, " ll=");
        if (have_ll) {
            v6_fmt_addr(gll, ab);
            w25_ln_str(&ln, ab);
        } else {
            w25_ln_str(&ln, "-");
        }
        w25_ln_flush(&ln);
        t = w25v6_mono_ms();
        while (w25v6_mono_ms() - t < 250)
            w25v6_spin_step();
    }

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init
 * is required. Call main-equivalent and never return. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
