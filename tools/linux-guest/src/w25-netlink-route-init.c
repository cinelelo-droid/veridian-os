/* w25-netlink-route-init -- the guest-side rtnetlink
 * (AF_NETLINK/NETLINK_ROUTE) driver for the w25-netlink-route
 * lane. Runs as /init inside the packed cpio (the w25 family
 * precedent: a tiny static -nostdlib persona, no busybox),
 * exercising the guest kernel's own route-netlink socket and
 * the RTM_GETLINK/RTM_GETADDR/RTM_GETROUTE dump protocol end
 * to end. The guest already rides a real virtio_net eth0
 * (ARP/ICMP/UDP/TCP/HTTP proven by the w19/w24/w25 network
 * lanes), but no NETLINK_ROUTE socket or dump mark exists
 * anywhere in the tree -- the kernel's own route-socket ABI
 * is unexercised until this persona:
 *
 *   net  netinit on an AF_INET control socket: lo brought up
 *        + 127.0.0.1/8 (SIOCSIFADDR/SIOCSIFNETMASK/SIOCSIFFLAGS),
 *        eth0 index yield-spun (virtnet binds during boot),
 *        10.0.2.15/24 assigned + IFF_UP|IFF_RUNNING
 *   drt  SIOCADDRT default route via 10.0.2.2 on eth0 -- the
 *        rc is recorded verbatim either way (the rte leg's
 *        default-route decode is honest about dflt=0)
 *   skt  socket(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE) -> fd
 *   bnd  bind(nl_pid=getpid(), nl_groups=0) -> rc=0 verbatim,
 *        then getsockname() read-back of the bound port id
 *   bb2  a SECOND socket bind claiming the same nl_pid -> the
 *        honest rc (-EADDRINUSE is the collision answer); a
 *        third socket bound to a bogus non-pid port id ->
 *        honest rc verbatim (port ids need not be real pids)
 *   bpn  socket(AF_NETLINK, SOCK_RAW, 0xff) -- a bogus netlink
 *        protocol number past MAX_LINKS -> -EPROTONOSUPPORT or
 *        -EINVAL verbatim
 *   lnk  RTM_GETLINK dump (NLM_F_REQUEST|NLM_F_DUMP,
 *        rtgen_family=AF_PACKET): recvmsg datagram chain until
 *        NLMSG_DONE, EVERY part walked via NLMSG_OK/NLMSG_NEXT
 *        (a datagram may carry several parts -- never assumed
 *        one-per-recv); MUST find lo (ifindex 1, operstate)
 *        AND eth0 (kernel-assigned ifindex, IFLA_IFNAME
 *        verbatim) with each part's type==RTM_NEWLINK and
 *        nlmsg_seq echo byte-exact; an NLMSG_ERROR part is an
 *        honest failure and prints its errno verbatim
 *   adr  RTM_GETADDR dump, rtgen_family=AF_INET: every
 *        RTM_NEWADDR part walked; eth0's IPv4 address +
 *        prefixlen printed byte-exact out of the
 *        ifaddrmsg+rtattr payloads (10.0.2.15/24 as netinit
 *        bound it -- never fabricated), lo's 127.0.0.1 seen
 *   rte  RTM_GETROUTE dump, AF_INET: every RTM_NEWROUTE part
 *        walked; rtm_dst_len/rtm_table + RTA_GATEWAY decoded;
 *        the default route's presence recorded (dflt=1 iff a
 *        main-table route with dst_len 0 carried a gateway)
 *   trn  one more GETLINK dump whose FIRST datagram lands in a
 *        deliberately short 512-byte buffer: the kernel's
 *        MSG_TRUNC bit in msg_flags is the honest bound
 *        (recorded verbatim -- trunc=0 is honest when every
 *        part fit); the dump is then drained to NLMSG_DONE so
 *        no half-read cursor survives on the socket
 *   bad  a nlmsghdr with a garbage type 0xffff -> the kernel's
 *        NLMSG_ERROR part carries its negative errno verbatim
 *   cls  close() on the route socket -> rc=0
 *   cnt  the leg ledger: dumps completed / RTM_NEWLINK parts /
 *        RTM_NEWADDR parts / RTM_NEWROUTE parts
 *   all  aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted
 * `w25nz` prefix. Single process -- no fork, no emit gate.
 * Every mark emits AFTER its own rc check carrying the rc
 * verbatim, so no stage carries a separate fail mark.
 * Blocking waits are banned under this carrier (the nested
 * guest's tick never commits; a kernel-blocking recv parks
 * pid 1 forever) -- every read is MSG_DONTWAIT inside a
 * yield-spin with a deadline. Wire order is the causal order:
 *
 *   ini < net < drt < skt < bnd < bb2 < bpn < lnk < adr <
 *   rte < trn < bad < cls < cnt < all
 *
 * Byte-order note: sockaddr_in.sin_addr and the IFA_LOCAL /
 * RTA_GATEWAY rta payloads are network-order u32s. The persona
 * reads them little-endian-composed from the wire bytes, so
 * 10.0.2.15 (wire 0a 00 02 0f) reads as 0x0f02000a, 10.0.2.2
 * as 0x0202000a, and 127.0.0.1 as 0x0100007f; nl_ln_ip prints
 * the low byte first to reproduce the dotted quad.
 */
#include "w25-netlink-route-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25nz` prefix so a garbled
 * byte can never bend the leg's per-stage census. devtmpfs
 * over /dev populates the console/tty nodes the hush opens. */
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

/* Signed decimal for the errno read-outs: the negative
 * returns ARE the evidence, so they print verbatim. */
static void nl_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Dotted-quad print of a wire-order IPv4 word -- the rta
 * payload's bytes in order, low byte of the LE-composed word
 * first (see the header's byte-order note). */
static void nl_ln_ip(struct w25_ln *l, unsigned int a)
{
    w25_ln_u32(l, a & 0xff);
    w25_ln_str(l, ".");
    w25_ln_u32(l, (a >> 8) & 0xff);
    w25_ln_str(l, ".");
    w25_ln_u32(l, (a >> 16) & 0xff);
    w25_ln_str(l, ".");
    w25_ln_u32(l, (a >> 24) & 0xff);
}

/* Colon-hex print of a 6-byte MAC. */
static void nl_ln_mac(struct w25_ln *l, const unsigned char *m)
{
    static const char hx[] = "0123456789abcdef";
    int i;
    for (i = 0; i < 6 && l->n < W25_LN_MAX - 2; i++) {
        if (i && l->n < W25_LN_MAX - 3)
            l->b[l->n++] = ':';
        l->b[l->n++] = hx[m[i] >> 4];
        l->b[l->n++] = hx[m[i] & 15];
    }
}

/* The per-dump tally the leg walks into. rcv = recvmsg
 * datagrams read, parts = nlmsghdr parts walked, seqok =
 * parts whose nlmsg_seq echoed the request verbatim, err =
 * the first nonzero NLMSG_ERROR errno field (0 = none), trunc
 * = datagrams that arrived MSG_TRUNC-set, tmo = deadline
 * expiries. */
struct nl_dump {
    long rcv;
    long parts;
    long seqok;
    long err;
    long trunc;
    long tmo;
    long links;
    long addrs;
    long routes;
    int lo_idx;
    int lo_op;
    int eth_idx;     /* IN: expected eth0 ifindex for addr match */
    int eth_lnk_idx; /* OUT: ifindex the dump's eth0 part carried */
    int eth_op;
    int eth_addr_idx;
    unsigned int eth_addr;
    int eth_pfx;
    int lo_addr_seen;
    int dflt_seen;
    unsigned int dflt_gw;
    int dflt_tbl;
};

/* rtattr cursor over a part's attribute span: `at`/`al` walk
 * together -- RTA_OK/RTA_NEXT semantics by hand so a malformed
 * rta_len can never run the cursor past the datagram's end.
 * Returns the attr type (0 ends the walk); `*rt` points into
 * the datagram at the current attr. */
static int nl_rta_next(const unsigned char *b, long base,
                       long *at, long *al,
                       const struct w25nl_rtattr **rt)
{
    unsigned int rta_len;
    unsigned int rta_type;

    if (*al < 4)
        return 0;
    rta_len = (unsigned int)(b[base + *at] |
                             ((unsigned int)b[base + *at + 1] << 8));
    rta_type = (unsigned int)(b[base + *at + 2] |
                              ((unsigned int)b[base + *at + 3] << 8));
    if (rta_len < 4 || (long)rta_len > *al)
        return 0;
    *rt = (const struct w25nl_rtattr *)(b + base + *at);
    *at += (long)((rta_len + 3) & ~3u);
    *al -= (long)((rta_len + 3) & ~3u);
    return (int)rta_type;
}

/* Pull a u32 payload out of a validated rtattr -- the four
 * bytes past the attr header, little-endian composed (the
 * wire order is the network order). */
static unsigned int nl_rta_u32(const struct w25nl_rtattr *rt)
{
    const unsigned char *p = (const unsigned char *)rt + 4;
    return (unsigned int)(p[0] | ((unsigned int)p[1] << 8) |
                          ((unsigned int)p[2] << 16) |
                          ((unsigned int)p[3] << 24));
}

/* ifinfomsg body + attr walk for one RTM_NEWLINK part: lo's
 * ifindex+operstate and eth0's ifindex+operstate recorded
 * verbatim (IFLA_IFNAME names the iface, IFLA_OPERSTATE is its
 * RFC 2863 state byte). */
static void nl_newlink(const unsigned char *b, long pos,
                       struct nl_dump *d)
{
    const struct w25nl_ifinfomsg *ifi =
        (const struct w25nl_ifinfomsg *)(b + pos + 16);
    const struct w25nl_nlmsghdr *h =
        (const struct w25nl_nlmsghdr *)(b + pos);
    long at = 0, al = (long)h->nlmsg_len - 16 - 16;
    const struct w25nl_rtattr *rt;
    char name[8];
    int i, op = -1;

    d->links++;
    for (i = 0; i < 8; i++)
        name[i] = 0;
    while ((i = nl_rta_next(b, pos + 32, &at, &al, &rt)) != 0) {
        if (i == W25NL_IFLA_IFNAME) {
            long n = (long)rt->rta_len - 4;
            const unsigned char *p =
                (const unsigned char *)rt + 4;
            long j;
            if (n >= 1 && n <= 7) {
                for (j = 0; j < n && p[j]; j++)
                    name[j] = (char)p[j];
                name[j] = 0;
            }
        } else if (i == W25NL_IFLA_OPERSTATE &&
                   rt->rta_len >= 4 + 1) {
            op = *((const unsigned char *)rt + 4);
        }
    }
    if (name[0] == 'l' && name[1] == 'o' && name[2] == 0) {
        d->lo_idx = ifi->ifi_index;
        d->lo_op = op;
    }
    if (name[0] == 'e' && name[1] == 't' && name[2] == 'h' &&
        name[3] == '0' && name[4] == 0) {
        d->eth_lnk_idx = ifi->ifi_index;
        d->eth_op = op;
    }
}

/* ifaddrmsg body + attr walk for one RTM_NEWADDR part: eth0's
 * IPv4 address recorded byte-exact (IFA_LOCAL preferred -- on
 * a point-to-point peer IFA_ADDRESS names the peer, not the
 * local end) and lo's 127.0.0.1 sighting flagged. */
static void nl_newaddr(const unsigned char *b, long pos,
                       struct nl_dump *d)
{
    const struct w25nl_ifaddrmsg *ifa =
        (const struct w25nl_ifaddrmsg *)(b + pos + 16);
    const struct w25nl_nlmsghdr *h =
        (const struct w25nl_nlmsghdr *)(b + pos);
    long at = 0, al = (long)h->nlmsg_len - 16 - 8;
    const struct w25nl_rtattr *rt;
    unsigned int local = 0, addr = 0;
    int i;

    d->addrs++;
    while ((i = nl_rta_next(b, pos + 24, &at, &al, &rt)) != 0) {
        if (i == W25NL_IFA_LOCAL && rt->rta_len >= 4 + 4)
            local = nl_rta_u32(rt);
        if (i == W25NL_IFA_ADDRESS && rt->rta_len >= 4 + 4)
            addr = nl_rta_u32(rt);
    }
    {
        unsigned int v = local ? local : addr;
        if (ifa->ifa_index == (unsigned int)d->eth_idx &&
            d->eth_idx > 0 && ifa->ifa_family == W25NL_AF_INET) {
            d->eth_addr_idx = (int)ifa->ifa_index;
            d->eth_addr = v;
            d->eth_pfx = ifa->ifa_prefixlen;
        }
        if (ifa->ifa_family == W25NL_AF_INET && v == 0x0100007fu)
            d->lo_addr_seen = 1;
    }
}

/* rtmsg body + attr walk for one RTM_NEWROUTE part: the
 * default route is a dst_len-0 entry in the main table; its
 * RTA_GATEWAY payload + table id are recorded verbatim
 * (rtm_table carries the low 8 bits, RTA_TABLE the full u32
 * when the kernel emits it). */
static void nl_newroute(const unsigned char *b, long pos,
                        struct nl_dump *d)
{
    const struct w25nl_rtmsg *rtm =
        (const struct w25nl_rtmsg *)(b + pos + 16);
    const struct w25nl_nlmsghdr *h =
        (const struct w25nl_nlmsghdr *)(b + pos);
    long at = 0, al = (long)h->nlmsg_len - 16 - 12;
    const struct w25nl_rtattr *rt;
    unsigned int gw = 0, tbl = 0;
    int i;

    d->routes++;
    while ((i = nl_rta_next(b, pos + 28, &at, &al, &rt)) != 0) {
        if (i == W25NL_RTA_GATEWAY && rt->rta_len >= 4 + 4)
            gw = nl_rta_u32(rt);
        if (i == W25NL_RTA_TABLE && rt->rta_len >= 4 + 4)
            tbl = nl_rta_u32(rt);
    }
    if (!tbl)
        tbl = rtm->rtm_table;
    if (rtm->rtm_family == W25NL_AF_INET && rtm->rtm_dst_len == 0 &&
        tbl == W25NL_RT_TABLE_MAIN && gw != 0) {
        d->dflt_seen = 1;
        d->dflt_gw = gw;
        d->dflt_tbl = (int)tbl;
    }
}

/* Send one dump request: nlmsghdr + rtgenmsg, 20 bytes on the
 * wire (nlmsg_len 17 = hdr+family; the 3 pad bytes are
 * alignment only). */
static long nl_send_dump(int fd, unsigned short type,
                         unsigned char family, unsigned int seq)
{
    unsigned char msg[20];
    struct w25nl_sockaddr_nl k;
    int i;

    for (i = 0; i < 20; i++)
        msg[i] = 0;
    msg[0] = 17; /* nlmsg_len = 16 hdr + 1 rtgenmsg */
    msg[4] = (unsigned char)(type & 0xff);
    msg[5] = (unsigned char)(type >> 8);
    msg[6] = (unsigned char)(W25NL_NLM_F_REQUEST |
                             W25NL_NLM_F_DUMP);
    msg[7] = (unsigned char)((W25NL_NLM_F_REQUEST |
                              W25NL_NLM_F_DUMP) >> 8);
    msg[8] = (unsigned char)(seq & 0xff);
    msg[9] = (unsigned char)((seq >> 8) & 0xff);
    msg[10] = (unsigned char)((seq >> 16) & 0xff);
    msg[11] = (unsigned char)((seq >> 24) & 0xff);
    /* nlmsg_pid stays 0 -- the bound socket owns the port. */
    msg[16] = family;
    k.nl_family = W25NL_AF_NETLINK;
    k.nl_pad = 0;
    k.nl_pid = 0; /* the kernel */
    k.nl_groups = 0;
    return w25nl_sendto(fd, msg, 20, &k);
}

/* One recvmsg into iov `buf`, MSG_DONTWAIT, with a yield-spin
 * deadline -- kernel blocking reads are banned under this
 * carrier. Returns the recvmsg rc; mh->msg_flags is
 * kernel-written on success. */
static long nl_recv_wait(int fd, struct w25nl_msghdr *mh,
                         struct w25nl_iovec *iov,
                         unsigned char *buf, long cap,
                         long long dl)
{
    long n;
    for (;;) {
        iov->iov_base = buf;
        iov->iov_len = (unsigned long)cap;
        mh->msg_name = 0;
        mh->msg_namelen = 0;
        mh->msg_pad = 0;
        mh->msg_iov = iov;
        mh->msg_iovlen = 1;
        mh->msg_control = 0;
        mh->msg_controllen = 0;
        mh->msg_flags = 0;
        mh->msg_pad2 = 0;
        n = w25nl_recvmsg(fd, mh);
        if (n >= 0)
            return n;
        if (n != -W25NL_EAGAIN)
            return n;
        if (w25nl_mono_ms() >= dl)
            return -2;
        w25nl_spin_step();
    }
}

/* Walk every nlmsghdr part inside one received datagram:
 * seq-echo accounting, DONE/ERROR termination, and the
 * per-kind body parse. Never parses past a truncated tail. */
static void nl_walk_parts(const unsigned char *buf, long n,
                          unsigned int seq, unsigned short want,
                          struct nl_dump *d, int *done)
{
    long pos = 0;
    while (n - pos >= 16) {
        const struct w25nl_nlmsghdr *h =
            (const struct w25nl_nlmsghdr *)(buf + pos);
        long plen;
        if (h->nlmsg_len < 16 || (long)h->nlmsg_len > n - pos)
            break; /* a truncated tail is never parsed */
        plen = (long)h->nlmsg_len;
        d->parts++;
        if (h->nlmsg_seq == seq)
            d->seqok++;
        if (h->nlmsg_type == W25NL_NLMSG_DONE) {
            *done = 1;
        } else if (h->nlmsg_type == W25NL_NLMSG_ERROR) {
            if (h->nlmsg_len >= 20 && !d->err) {
                const unsigned char *ep =
                    (const unsigned char *)h + 16;
                d->err = (long)(int)(ep[0] | (ep[1] << 8) |
                                     ((unsigned int)ep[2] << 16) |
                                     ((unsigned int)ep[3] << 24));
            }
            *done = 1;
        } else if (h->nlmsg_type == want) {
            if (want == W25NL_RTM_NEWLINK)
                nl_newlink(buf, pos, d);
            else if (want == W25NL_RTM_NEWADDR)
                nl_newaddr(buf, pos, d);
            else if (want == W25NL_RTM_NEWROUTE)
                nl_newroute(buf, pos, d);
        }
        pos += (plen + 3) & ~3;
    }
}

/* One full dump chain: send the request, then datagrams until
 * NLMSG_DONE/NLMSG_ERROR/deadline. `cap` sizes every recv --
 * callers pass the big buffer for full dumps. Returns 0 when
 * the chain ran to a terminal part (DONE or ERROR -- err
 * carries the honest errno), -1 when no terminal part ever
 * landed. */
static int nl_dump(int fd, unsigned short req_type,
                   unsigned char family, unsigned int seq,
                   unsigned short want, struct nl_dump *d,
                   unsigned char *buf, long cap)
{
    struct w25nl_msghdr mh;
    struct w25nl_iovec iov;
    long n;
    long long dl;
    int done = 0;
    long rc = nl_send_dump(fd, req_type, family, seq);

    if (rc < 0) {
        d->err = rc;
        return -1;
    }
    dl = w25nl_mono_ms() + 60000;
    while (!done) {
        n = nl_recv_wait(fd, &mh, &iov, buf, cap, dl);
        if (n < 0) {
            if (n == -2)
                d->tmo++;
            else
                d->err = n;
            return -1;
        }
        d->rcv++;
        if (mh.msg_flags & W25NL_MSG_TRUNC)
            d->trunc++;
        nl_walk_parts(buf, n, seq, want, d, &done);
        if (n == 0)
            done = 1;
    }
    return 0;
}

/* One garbage-type request + its NLMSG_ERROR reply: sends a
 * bare nlmsghdr (no payload) and reads ONE datagram. */
static int nl_bad_probe(int fd, unsigned int seq,
                        unsigned char *buf, long cap,
                        long *rc_o, long *err_o)
{
    unsigned char msg[16];
    struct w25nl_sockaddr_nl k;
    struct w25nl_msghdr mh;
    struct w25nl_iovec iov;
    long rc;
    long long dl;
    int i;

    for (i = 0; i < 16; i++)
        msg[i] = 0;
    msg[0] = 16; /* nlmsg_len = bare header */
    msg[4] = 0xff;
    msg[5] = 0xff; /* nlmsg_type = garbage */
    msg[6] = W25NL_NLM_F_REQUEST;
    msg[8] = (unsigned char)(seq & 0xff);
    msg[9] = (unsigned char)((seq >> 8) & 0xff);
    msg[10] = (unsigned char)((seq >> 16) & 0xff);
    msg[11] = (unsigned char)((seq >> 24) & 0xff);
    k.nl_family = W25NL_AF_NETLINK;
    k.nl_pad = 0;
    k.nl_pid = 0;
    k.nl_groups = 0;
    rc = w25nl_sendto(fd, msg, 16, &k);
    if (rc < 0) {
        *rc_o = rc;
        return -1;
    }
    dl = w25nl_mono_ms() + 60000;
    rc = nl_recv_wait(fd, &mh, &iov, buf, cap, dl);
    *rc_o = rc;
    if (rc < 0)
        return -1;
    if (rc >= 20) {
        const struct w25nl_nlmsghdr *h =
            (const struct w25nl_nlmsghdr *)buf;
        if (h->nlmsg_type == W25NL_NLMSG_ERROR &&
            h->nlmsg_len >= 20) {
            const unsigned char *ep = buf + 16;
            *err_o = (long)(int)(ep[0] | (ep[1] << 8) |
                                 ((unsigned int)ep[2] << 16) |
                                 ((unsigned int)ep[3] << 24));
        }
    }
    return 0;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char rbuf[65536], tbuf[512];
    static struct w25nl_ifreq ifr;
    static struct w25nl_rtentry rte;
    static struct w25nl_sockaddr_nl sa, self, alt;
    static struct nl_dump dl_lnk, dl_adr, dl_rte;
    struct w25_timespec t0;
    long ctl, nlfd, nl2, nl3, rc, lrc;
    long lo_addr = -1, lo_up = -1, eth_addr = -1, eth_msk = -1,
        eth_up = -1, hw_rc = -1, gw_rc, bnd2 = -1, bnd3 = -1;
    long lnk_rc, adr_rc, rte_rc, trn_rc, bad_rc;
    long e_rc = -1, e_err = -1;
    unsigned int alen;
    unsigned char mac[6];
    int tries = 0;
    int ifindex = -1;
    int i;
    int ok_ini, ok_net, ok_drt, ok_skt, ok_bnd, ok_bb2, ok_bpn,
        ok_lnk, ok_adr, ok_rte, ok_trn, ok_bad, ok_cls, ok_cnt,
        all_ok;
    long dumps_done = 0;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ----------------------------------------------------
     * pid/ppid identity + a CLOCK_MONOTONIC read rc. */
    {
        long crc = w25nl_clock_mono(&t0);
        ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25nl ini pid=");
        w25_ln_u32(&ln, (unsigned long)w25_getpid());
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)w25_getppid());
        w25_ln_str(&ln, " clk=");
        nl_ln_long(&ln, crc);
        w25_ln_flush(&ln);
    }

    /* --- net: lo + eth0 up, eth0's IPv4 bound -------------------
     * A bare initramfs leaves every iface down and unnumbered:
     * the RTM_GETADDR dump's eth0 row exists only because this
     * leg binds it. lo gets 127.0.0.1/8 the same ioctl way so
     * the dump carries a second row; eth0 gets the staged
     * net's 10.0.2.15/24 -- the w19/w25dr convention the wire
     * answers for. eth0 registers asynchronously under
     * virtnet, so its index lookup yield-spins on the w25dr
     * deadline. */
    ctl = w25nl_socket(W25NL_AF_INET, W25NL_SOCK_DGRAM, 0);
    if (ctl >= 0) {
        for (i = 0; i < 16; i++)
            ifr.ifr_name[i] = 0;
        ifr.ifr_name[0] = 'l';
        ifr.ifr_name[1] = 'o';
        ifr.u.addr.sin_family = W25NL_AF_INET;
        ifr.u.addr.sin_port = 0;
        ifr.u.addr.sin_addr = 0x0100007fu; /* 127.0.0.1 */
        for (i = 0; i < 8; i++)
            ifr.u.addr.sin_zero[i] = 0;
        lo_addr = w25_ioctl((int)ctl, W25NL_SIOCSIFADDR, &ifr);
        ifr.u.addr.sin_addr = 0x000000ffu; /* 255.0.0.0 */
        w25_ioctl((int)ctl, W25NL_SIOCSIFNETMASK, &ifr);
        if (w25_ioctl((int)ctl, W25NL_SIOCGIFFLAGS, &ifr) == 0) {
            ifr.u.flags =
                (unsigned short)(ifr.u.flags | W25NL_IFF_UP);
            lo_up = w25_ioctl((int)ctl, W25NL_SIOCSIFFLAGS, &ifr);
        }
        {
            long long ddl = w25nl_mono_ms() + 90000;
            for (tries = 0; w25nl_mono_ms() < ddl; tries++) {
                for (i = 0; i < 16; i++)
                    ifr.ifr_name[i] = 0;
                ifr.ifr_name[0] = 'e';
                ifr.ifr_name[1] = 't';
                ifr.ifr_name[2] = 'h';
                ifr.ifr_name[3] = '0';
                if (w25_ioctl((int)ctl, W25NL_SIOCGIFINDEX, &ifr)
                    == 0) {
                    ifindex = ifr.u.ifindex;
                    break;
                }
                w25nl_spin_step();
            }
        }
        if (ifindex >= 0) {
            ifr.u.addr.sin_family = W25NL_AF_INET;
            ifr.u.addr.sin_port = 0;
            ifr.u.addr.sin_addr = 0x0f02000au; /* 10.0.2.15 */
            for (i = 0; i < 8; i++)
                ifr.u.addr.sin_zero[i] = 0;
            eth_addr = w25_ioctl((int)ctl, W25NL_SIOCSIFADDR,
                                 &ifr);
            ifr.u.addr.sin_addr = 0x00ffffffu; /* /24 */
            eth_msk = w25_ioctl((int)ctl, W25NL_SIOCSIFNETMASK,
                                &ifr);
            for (i = 0; i < 16; i++)
                ifr.ifr_name[i] = 0;
            ifr.ifr_name[0] = 'e';
            ifr.ifr_name[1] = 't';
            ifr.ifr_name[2] = 'h';
            ifr.ifr_name[3] = '0';
            if (w25_ioctl((int)ctl, W25NL_SIOCGIFFLAGS, &ifr)
                == 0) {
                ifr.u.flags = (unsigned short)(ifr.u.flags |
                                               W25NL_IFF_UP |
                                               W25NL_IFF_RUNNING);
                eth_up = w25_ioctl((int)ctl, W25NL_SIOCSIFFLAGS,
                                   &ifr);
            }
            for (i = 0; i < 16; i++)
                ifr.ifr_name[i] = 0;
            ifr.ifr_name[0] = 'e';
            ifr.ifr_name[1] = 't';
            ifr.ifr_name[2] = 'h';
            ifr.ifr_name[3] = '0';
            hw_rc = w25_ioctl((int)ctl, W25NL_SIOCGIFHWADDR,
                              &ifr);
            for (i = 0; i < 6; i++)
                mac[i] = ifr.u.hwaddr[i];
        }
    }
    ok_net = ctl >= 0 && lo_addr == 0 && lo_up == 0 &&
             ifindex >= 0 && eth_addr == 0 && eth_msk == 0 &&
             eth_up == 0 && hw_rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl net ctl=");
    nl_ln_long(&ln, ctl);
    w25_ln_str(&ln, " idx=");
    nl_ln_long(&ln, ifindex);
    w25_ln_str(&ln, " lor=");
    nl_ln_long(&ln, lo_addr);
    w25_ln_str(&ln, " lup=");
    nl_ln_long(&ln, lo_up);
    w25_ln_str(&ln, " adr=");
    nl_ln_long(&ln, eth_addr);
    w25_ln_str(&ln, " msk=");
    nl_ln_long(&ln, eth_msk);
    w25_ln_str(&ln, " up=");
    nl_ln_long(&ln, eth_up);
    w25_ln_str(&ln, " mac=");
    if (hw_rc == 0)
        nl_ln_mac(&ln, mac);
    else
        w25_ln_str(&ln, "-");
    w25_ln_str(&ln, " tries=");
    w25_ln_u32(&ln, (unsigned long)tries);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_net);
    w25_ln_flush(&ln);
    if (!ok_net)
        park();

    /* --- drt: a default route for the rte leg to read -----------
     * SIOCADDRT the classic way: dst 0.0.0.0 mask 0.0.0.0 via
     * gateway 10.0.2.2 (the staged wire address), RTF_UP +
     * RTF_GATEWAY. The rc is verbatim either way -- a refusal
     * is honest and rte's dflt=0 then names it. */
    for (i = 0; i < (int)sizeof(rte); i++)
        ((unsigned char *)&rte)[i] = 0;
    rte.rt_dst.sin_family = W25NL_AF_INET;
    rte.rt_gateway.sin_family = W25NL_AF_INET;
    rte.rt_gateway.sin_addr = 0x0202000au; /* 10.0.2.2 */
    rte.rt_genmask.sin_family = W25NL_AF_INET;
    rte.rt_flags = W25NL_RTF_UP | W25NL_RTF_GATEWAY;
    gw_rc = w25_ioctl((int)ctl, W25NL_SIOCADDRT, &rte);
    ok_drt = gw_rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl drt rc=");
    nl_ln_long(&ln, gw_rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_drt);
    w25_ln_flush(&ln);

    /* --- skt: the NETLINK_ROUTE socket ----------------------------
     * The lane's measured object: socket(AF_NETLINK, SOCK_RAW,
     * NETLINK_ROUTE) -- the route netlink door itself. */
    nlfd = w25nl_socket(W25NL_AF_NETLINK, W25NL_SOCK_RAW,
                        W25NL_NETLINK_ROUTE);
    ok_skt = nlfd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl skt fd=");
    nl_ln_long(&ln, nlfd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_skt);
    w25_ln_flush(&ln);
    if (!ok_skt)
        park();

    /* --- bnd: bind nl_pid=getpid() groups=0, read it back ---------
     * An explicit nonzero port id (the pid) exercises the
     * caller-chosen bind path; groups=0 keeps the socket off
     * every multicast set. getsockname reads the port id the
     * kernel recorded -- it must echo the pid verbatim. */
    for (i = 0; i < (int)sizeof(sa); i++)
        ((unsigned char *)&sa)[i] = 0;
    sa.nl_family = W25NL_AF_NETLINK;
    sa.nl_pid = (unsigned int)w25_getpid();
    sa.nl_groups = 0;
    rc = w25nl_bind((int)nlfd, &sa);
    lrc = -1;
    if (rc == 0) {
        alen = sizeof(self);
        lrc = w25nl_getsockname((int)nlfd, &self, &alen);
    }
    ok_bnd = rc == 0 && lrc == 0 &&
             self.nl_pid == (unsigned int)w25_getpid();
    w25_ln_str(&ln, "veridian-ldd guest: w25nl bnd rc=");
    nl_ln_long(&ln, rc);
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " bpid=");
    w25_ln_u32(&ln, lrc == 0 ? (unsigned long)self.nl_pid : 0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bnd);
    w25_ln_flush(&ln);

    /* --- bb2: the collision + bogus-pid binds -----------------------
     * A second socket claiming the SAME nl_pid collides --
     * -EADDRINUSE is the honest answer. A bogus port id that
     * is no live pid is still a legal port id (netlink port
     * ids are just numbers) -- the rc is recorded verbatim,
     * whatever it is. */
    nl2 = w25nl_socket(W25NL_AF_NETLINK, W25NL_SOCK_RAW,
                       W25NL_NETLINK_ROUTE);
    if (nl2 >= 0) {
        for (i = 0; i < (int)sizeof(alt); i++)
            ((unsigned char *)&alt)[i] = 0;
        alt.nl_family = W25NL_AF_NETLINK;
        alt.nl_pid = (unsigned int)w25_getpid();
        alt.nl_groups = 0;
        bnd2 = w25nl_bind((int)nl2, &alt);
    }
    nl3 = w25nl_socket(W25NL_AF_NETLINK, W25NL_SOCK_RAW,
                       W25NL_NETLINK_ROUTE);
    if (nl3 >= 0) {
        for (i = 0; i < (int)sizeof(alt); i++)
            ((unsigned char *)&alt)[i] = 0;
        alt.nl_family = W25NL_AF_NETLINK;
        alt.nl_pid = 0xfffff00u; /* no such pid -- bogus port id */
        alt.nl_groups = 0;
        bnd3 = w25nl_bind((int)nl3, &alt);
    }
    ok_bb2 = nl2 >= 0 && nl3 >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl bb2 dup=");
    nl_ln_long(&ln, bnd2);
    w25_ln_str(&ln, " bogus=");
    nl_ln_long(&ln, bnd3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bb2);
    w25_ln_flush(&ln);

    /* --- bpn: a bogus netlink protocol number -----------------------
     * socket(AF_NETLINK, SOCK_RAW, 0xff): protocol 255 is past
     * the MAX_LINKS table -- the kernel refuses with
     * -EPROTONOSUPPORT (the documented door) or -EINVAL; the
     * rc prints verbatim either way. */
    rc = w25nl_socket(W25NL_AF_NETLINK, W25NL_SOCK_RAW, 0xff);
    ok_bpn = rc == -W25NL_EPROTONOSUPPORT || rc == -W25NL_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl bpn rc=");
    nl_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bpn);
    w25_ln_flush(&ln);

    /* --- lnk: the RTM_GETLINK dump -----------------------------------
     * NLM_F_DUMP over rtgen_family AF_PACKET walks every
     * interface the kernel knows: lo (always ifindex 1 in a
     * fresh netns) and the virtio_net eth0 MUST both appear,
     * each as type==RTM_NEWLINK with the request's seq echoed
     * byte-exact. An NLMSG_ERROR part would end the dump as an
     * honest failure -- its errno prints verbatim. */
    for (i = 0; i < (int)sizeof(dl_lnk); i++)
        ((unsigned char *)&dl_lnk)[i] = 0;
    dl_lnk.lo_idx = -1;
    dl_lnk.lo_op = -1;
    dl_lnk.eth_lnk_idx = -1;
    dl_lnk.eth_op = -1;
    lnk_rc = nl_dump((int)nlfd, W25NL_RTM_GETLINK,
                     W25NL_AF_PACKET, 0x250001, W25NL_RTM_NEWLINK,
                     &dl_lnk, rbuf, (long)sizeof(rbuf));
    ok_lnk = lnk_rc == 0 && dl_lnk.err == 0 &&
             dl_lnk.lo_idx == 1 && dl_lnk.eth_lnk_idx == ifindex &&
             dl_lnk.seqok == dl_lnk.parts && dl_lnk.trunc == 0 &&
             dl_lnk.tmo == 0 && dl_lnk.parts > 0;
    dumps_done += lnk_rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl lnk rc=");
    nl_ln_long(&ln, lnk_rc);
    w25_ln_str(&ln, " rcv=");
    nl_ln_long(&ln, dl_lnk.rcv);
    w25_ln_str(&ln, " parts=");
    nl_ln_long(&ln, dl_lnk.parts);
    w25_ln_str(&ln, " links=");
    nl_ln_long(&ln, dl_lnk.links);
    w25_ln_str(&ln, " seqok=");
    nl_ln_long(&ln, dl_lnk.seqok);
    w25_ln_str(&ln, " lo_idx=");
    nl_ln_long(&ln, dl_lnk.lo_idx);
    w25_ln_str(&ln, " lo_op=");
    nl_ln_long(&ln, dl_lnk.lo_op);
    w25_ln_str(&ln, " eth_idx=");
    nl_ln_long(&ln, dl_lnk.eth_lnk_idx);
    w25_ln_str(&ln, " eth_op=");
    nl_ln_long(&ln, dl_lnk.eth_op);
    w25_ln_str(&ln, " err=");
    nl_ln_long(&ln, dl_lnk.err);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_lnk);
    w25_ln_flush(&ln);

    /* --- adr: the RTM_GETADDR dump ------------------------------------
     * rtgen_family AF_INET walks the IPv4 address table: the
     * eth0 row MUST name 10.0.2.15/24 byte-exact out of the
     * ifaddrmsg+rtattr payloads (netinit bound it -- the dump
     * is the kernel reading its own ledger back), and lo's
     * 127.0.0.1 shows alongside. */
    for (i = 0; i < (int)sizeof(dl_adr); i++)
        ((unsigned char *)&dl_adr)[i] = 0;
    dl_adr.eth_idx = ifindex; /* the ifindex the eth0 row must carry */
    dl_adr.eth_addr_idx = -1;
    adr_rc = nl_dump((int)nlfd, W25NL_RTM_GETADDR, W25NL_AF_INET,
                     0x250002, W25NL_RTM_NEWADDR, &dl_adr, rbuf,
                     (long)sizeof(rbuf));
    ok_adr = adr_rc == 0 && dl_adr.err == 0 &&
             dl_adr.eth_addr == 0x0f02000au &&
             dl_adr.eth_pfx == 24 && dl_adr.lo_addr_seen &&
             dl_adr.seqok == dl_adr.parts && dl_adr.trunc == 0 &&
             dl_adr.tmo == 0 && dl_adr.parts > 0;
    dumps_done += adr_rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl adr rc=");
    nl_ln_long(&ln, adr_rc);
    w25_ln_str(&ln, " rcv=");
    nl_ln_long(&ln, dl_adr.rcv);
    w25_ln_str(&ln, " parts=");
    nl_ln_long(&ln, dl_adr.parts);
    w25_ln_str(&ln, " addrs=");
    nl_ln_long(&ln, dl_adr.addrs);
    w25_ln_str(&ln, " seqok=");
    nl_ln_long(&ln, dl_adr.seqok);
    w25_ln_str(&ln, " eth_idx=");
    nl_ln_long(&ln, dl_adr.eth_addr_idx);
    w25_ln_str(&ln, " ip=");
    nl_ln_ip(&ln, dl_adr.eth_addr);
    w25_ln_str(&ln, " pfx=");
    nl_ln_long(&ln, dl_adr.eth_pfx);
    w25_ln_str(&ln, " lo=");
    w25_ln_u32(&ln, (unsigned long)dl_adr.lo_addr_seen);
    w25_ln_str(&ln, " err=");
    nl_ln_long(&ln, dl_adr.err);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_adr);
    w25_ln_flush(&ln);

    /* --- rte: the RTM_GETROUTE dump ------------------------------------
     * AF_INET routes: the kernel's own fib walks back -- the
     * 10.0.2.0/24 link route netinit's address install
     * created, plus the drt leg's default route when that add
     * took (dflt=1 iff a main-table dst_len-0 route carried an
     * RTA_GATEWAY). Honest either way: dflt=0 is the record
     * if SIOCADDRT refused. */
    for (i = 0; i < (int)sizeof(dl_rte); i++)
        ((unsigned char *)&dl_rte)[i] = 0;
    dl_rte.dflt_tbl = -1;
    rte_rc = nl_dump((int)nlfd, W25NL_RTM_GETROUTE, W25NL_AF_INET,
                     0x250003, W25NL_RTM_NEWROUTE, &dl_rte, rbuf,
                     (long)sizeof(rbuf));
    ok_rte = rte_rc == 0 && dl_rte.err == 0 &&
             dl_rte.routes > 0 && dl_rte.seqok == dl_rte.parts &&
             dl_rte.trunc == 0 && dl_rte.tmo == 0 &&
             (ok_drt ? (dl_rte.dflt_seen == 1 &&
                        dl_rte.dflt_gw == 0x0202000au)
                     : 1);
    dumps_done += rte_rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl rte rc=");
    nl_ln_long(&ln, rte_rc);
    w25_ln_str(&ln, " rcv=");
    nl_ln_long(&ln, dl_rte.rcv);
    w25_ln_str(&ln, " parts=");
    nl_ln_long(&ln, dl_rte.parts);
    w25_ln_str(&ln, " routes=");
    nl_ln_long(&ln, dl_rte.routes);
    w25_ln_str(&ln, " seqok=");
    nl_ln_long(&ln, dl_rte.seqok);
    w25_ln_str(&ln, " dflt=");
    w25_ln_u32(&ln, (unsigned long)dl_rte.dflt_seen);
    w25_ln_str(&ln, " gw=");
    nl_ln_ip(&ln, dl_rte.dflt_gw);
    w25_ln_str(&ln, " tbl=");
    nl_ln_long(&ln, dl_rte.dflt_tbl);
    w25_ln_str(&ln, " err=");
    nl_ln_long(&ln, dl_rte.err);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_rte);
    w25_ln_flush(&ln);

    /* --- trn: the truncation bound --------------------------------------
     * One more GETLINK dump, but the FIRST datagram lands in a
     * 512-byte buffer: a part larger than the buffer truncates
     * and the kernel sets MSG_TRUNC in msg_flags -- the honest
     * bound, recorded verbatim (trunc=0 is honest when every
     * part fit). The rest of the dump is then drained to
     * NLMSG_DONE into the big buffer so no half-read dump
     * cursor survives on the socket. */
    {
        struct w25nl_msghdr mh;
        struct w25nl_iovec iov;
        struct nl_dump dl_trn;
        long n, first_rc, first_fl = -1;
        long long ddl;
        int done = 0;

        for (i = 0; i < (int)sizeof(dl_trn); i++)
            ((unsigned char *)&dl_trn)[i] = 0;
        rc = nl_send_dump((int)nlfd, W25NL_RTM_GETLINK,
                          W25NL_AF_PACKET, 0x250004);
        if (rc < 0) {
            dl_trn.err = rc;
            first_rc = rc;
        } else {
            ddl = w25nl_mono_ms() + 60000;
            first_rc = nl_recv_wait((int)nlfd, &mh, &iov, tbuf,
                                    (long)sizeof(tbuf), ddl);
            if (first_rc == -2) {
                dl_trn.tmo++;
            } else if (first_rc < 0) {
                dl_trn.err = first_rc;
            } else {
                first_fl = (long)mh.msg_flags;
                dl_trn.rcv++;
                if (mh.msg_flags & W25NL_MSG_TRUNC)
                    dl_trn.trunc++;
                /* the first datagram's parts -- a one-
                 * datagram dump that fit 512 whole terminates
                 * right here */
                nl_walk_parts(tbuf, first_rc, 0x250004,
                              W25NL_RTM_NEWLINK, &dl_trn,
                              &done);
            }
            /* drain whatever is left, into the big buffer */
            while (!done && first_rc >= 0) {
                n = nl_recv_wait((int)nlfd, &mh, &iov, rbuf,
                                 (long)sizeof(rbuf), ddl);
                if (n < 0) {
                    if (n == -2)
                        dl_trn.tmo++;
                    else
                        dl_trn.err = n;
                    break;
                }
                dl_trn.rcv++;
                if (mh.msg_flags & W25NL_MSG_TRUNC)
                    dl_trn.trunc++;
                nl_walk_parts(rbuf, n, 0x250004,
                              W25NL_RTM_NEWLINK, &dl_trn,
                              &done);
                if (n == 0)
                    done = 1;
            }
        }
        trn_rc = first_rc;
        ok_trn = trn_rc >= 0 && dl_trn.err == 0 &&
                 dl_trn.tmo == 0;
        dumps_done += first_rc >= 0 && dl_trn.err == 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25nl trn rc=");
        nl_ln_long(&ln, trn_rc);
        w25_ln_str(&ln, " fl=");
        nl_ln_long(&ln, first_fl);
        w25_ln_str(&ln, " trunc=");
        nl_ln_long(&ln, dl_trn.trunc);
        w25_ln_str(&ln, " rcv=");
        nl_ln_long(&ln, dl_trn.rcv);
        w25_ln_str(&ln, " parts=");
        nl_ln_long(&ln, dl_trn.parts);
        w25_ln_str(&ln, " err=");
        nl_ln_long(&ln, dl_trn.err);
        w25_ln_str(&ln, " ok=");
        w25_ln_u32(&ln, (unsigned long)ok_trn);
        w25_ln_flush(&ln);
    }

    /* --- bad: the garbage-type request -----------------------------------
     * A bare nlmsghdr whose type is 0xffff -- outside every
     * registered rtnetlink family -- must come back as an
     * NLMSG_ERROR part; the error field IS the kernel's
     * answer, printed verbatim. */
    bad_rc = nl_bad_probe((int)nlfd, 0x250005, rbuf,
                          (long)sizeof(rbuf), &e_rc, &e_err);
    ok_bad = bad_rc == 0 && e_err != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl bad rc=");
    nl_ln_long(&ln, e_rc);
    w25_ln_str(&ln, " err=");
    nl_ln_long(&ln, e_err);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
    w25_ln_flush(&ln);

    /* --- cls: close the route socket ------------------------------------- */
    rc = w25_close((int)nlfd);
    w25_close((int)nl2);
    w25_close((int)nl3);
    w25_close((int)ctl);
    ok_cls = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl cls rc=");
    nl_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cls);
    w25_ln_flush(&ln);

    /* --- cnt: the leg ledger ----------------------------------------------
     * dumps = completed dump chains, links/addrs/routes = the
     * RTM_NEW* parts the kernel served inside them. */
    ok_cnt = dumps_done >= 3 && dl_lnk.links >= 2 &&
             dl_adr.addrs >= 2 && dl_rte.routes >= 1;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl cnt dumps=");
    nl_ln_long(&ln, dumps_done);
    w25_ln_str(&ln, " links=");
    nl_ln_long(&ln, dl_lnk.links);
    w25_ln_str(&ln, " addrs=");
    nl_ln_long(&ln, dl_adr.addrs);
    w25_ln_str(&ln, " routes=");
    nl_ln_long(&ln, dl_rte.routes);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded event. */
    all_ok = ok_ini && ok_net && ok_drt && ok_skt && ok_bnd &&
             ok_bb2 && ok_bpn && ok_lnk && ok_adr && ok_rte &&
             ok_trn && ok_bad && ok_cls && ok_cnt;
    w25_ln_str(&ln, "veridian-ldd guest: w25nl all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " net=");
    w25_ln_u32(&ln, (unsigned long)ok_net);
    w25_ln_str(&ln, " drt=");
    w25_ln_u32(&ln, (unsigned long)ok_drt);
    w25_ln_str(&ln, " skt=");
    w25_ln_u32(&ln, (unsigned long)ok_skt);
    w25_ln_str(&ln, " bnd=");
    w25_ln_u32(&ln, (unsigned long)ok_bnd);
    w25_ln_str(&ln, " bb2=");
    w25_ln_u32(&ln, (unsigned long)ok_bb2);
    w25_ln_str(&ln, " bpn=");
    w25_ln_u32(&ln, (unsigned long)ok_bpn);
    w25_ln_str(&ln, " lnk=");
    w25_ln_u32(&ln, (unsigned long)ok_lnk);
    w25_ln_str(&ln, " adr=");
    w25_ln_u32(&ln, (unsigned long)ok_adr);
    w25_ln_str(&ln, " rte=");
    w25_ln_u32(&ln, (unsigned long)ok_rte);
    w25_ln_str(&ln, " trn=");
    w25_ln_u32(&ln, (unsigned long)ok_trn);
    w25_ln_str(&ln, " bad=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)ok_cls);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)all_ok);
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
