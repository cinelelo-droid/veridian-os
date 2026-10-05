/*
 * w25-dns-init -- the w25-dns-resolve lane's guest init. Runs as
 * /init inside the packed cpio under the Veridian VMX hypervisor:
 * the FIRST real DNS resolution e2e from the guest, through the
 * libc resolver path -- not a hand-built datagram (that was
 * w24-dns-udp's proof) but getaddrinfo() itself: nsswitch
 * `hosts: files dns` -> /etc/hosts (no match) -> res_ninit on
 * the packed /etc/resolv.conf -> a real RFC 1035 wire query out
 * UDP :53 to the wire's synthesized nameserver 10.0.2.2 (the
 * w24-dns-udp arm, now a tiny zone: this lane's name serves the
 * gateway's own address so the resolved value can be dialed).
 *
 *   1. mount the kernel filesystems (devtmpfs auto-mounts too).
 *   2. wait for eth0 -- SIOCGIFINDEX retries while virtnet binds
 *      (the yield-spin: the nested guest's tick never commits
 *      under the carrier, so any kernel blocking wait parks
 *      pid1; CLOCK_MONOTONIC reads the TSC straight through the
 *      vDSO and each sched_yield feeds the binding kworker).
 *   3. assign 10.0.2.15/24 + IFF_UP via SIOCSIFADDR/
 *      SIOCSIFNETMASK/SIOCSIFFLAGS.
 *   4. read /etc/resolv.conf back and name the nameserver the
 *      resolver is about to dial (the packed file IS the config
 *      -- no persona-side synthesis).
 *   5. getaddrinfo("w25dr.test", "7", AF_INET|SOCK_STREAM): the
 *      resolver emits a real A query on a SOCK_DGRAM socket --
 *      ARP resolution, wire egress, the arm's parse, the staged
 *      A-record response, glibc's own wire parse -- and returns
 *      the resolved sockaddr. rc=0 + the ai_addr's bytes are the
 *      parse proof; the resolved IP must equal the record the
 *      wire served (10.0.2.2).
 *   6. LIVE USE: socket()+connect() on the resolved sockaddr --
 *      the wire's :7 peer (w23-tcp-handshake) completes a real
 *      TCP handshake, the guest's send() is ACKed and answered
 *      by the staged reply segment, shutdown+close run the
 *      FIN|ACK close. The resolved value flows into a real
 *      socket call -- the resolution is load-bearing, not
 *      decorative.
 *   7. /proc/net/tcp post-session dump; the `w25dr done` census
 *      emits AFTER every rc check (emit-after-check), then park
 *      -- pid 1 must not exit.
 *
 * Marker discipline is the w19/w23/w24 discipline: COM1 raw via
 * ioperm is the primary emit (the carrier's UART model sees it
 * even when the console plumbing is down), /dev/console only as
 * the unclaimed fallback -- the w20-era dual-write garble is why
 * there is exactly one path per mark.
 *
 * Static binary (-static) -- no loader in initramfs. glibc 2.35:
 * nss_files + nss_dns live IN libc proper since 2.34, so a static
 * getaddrinfo still emits the real wire query.
 */
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <net/if.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>

/* The nested guest has no working periodic tick under the carrier
 * (no LAPIC MMIO model -> the TSC-deadline vector lands spurious;
 * the PIT/IO-APIC legacy route never commits), so ANY kernel
 * blocking wait -- usleep, a timed poll, a timed recv -- parks
 * the caller forever, and the run then dies on the hypervisor's
 * post-userspace kernel-exit bound instead. Every timed wait
 * below is a yield-spin: CLOCK_MONOTONIC reads the TSC straight
 * through the vDSO (advances with no tick at all), and each
 * sched_yield hands the CPU to the probe/driver kworkers between
 * checks so the wait itself feeds the thing it waits on. */
static long long mono_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

/* One pacing step: a userspace-quiet window (no VM-exits at all)
 * then a single yield for the kworkers -- keeps the spin's exit
 * rate carrier-scale. */
static void spin_step(void)
{
    long long q = mono_ms() + 4;
    while (mono_ms() < q)
        ;
    sched_yield();
}

/* A timed poll that never blocks in the kernel: reissues the
 * zero-timeout poll between yield steps until the event or the
 * deadline. Returns the last poll() result. */
static int wait_fd(int fd, short events, long long ms)
{
    long long end = mono_ms() + ms;
    struct pollfd pfd;
    for (;;) {
        pfd.fd = fd;
        pfd.events = events;
        pfd.revents = 0;
        int pr = poll(&pfd, 1, 0);
        if (pr != 0)
            return pr;
        if (mono_ms() >= end)
            return 0;
        spin_step();
    }
}

/* A timed recv that never blocks: O_NONBLOCK is set by the
 * callers; EAGAIN retries between yield steps until data, EOF,
 * a real error, or the deadline. Returns recv's last result
 * (>=0 data/EOF, -1 real error) or -2 on deadline. */
static ssize_t recv_wait(int fd, void *buf, size_t n, long long ms)
{
    long long end = mono_ms() + ms;
    for (;;) {
        ssize_t rc = recv(fd, buf, n, 0);
        if (rc >= 0)
            return rc;
        if (errno != EAGAIN && errno != EWOULDBLOCK)
            return rc;
        if (mono_ms() >= end)
            return -2;
        spin_step();
    }
}

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * UART model even when the guest's console plumbing is down.
 * Returns nonzero once the port was claimed and the bytes pushed. */
static int com1_raw(const char *msg)
{
#if defined(__x86_64__) || defined(__i386__)
    if (ioperm(0x3f8, 8, 1) != 0)
        return 0;
    for (const char *p = msg; *p; p++) {
        int spin = 100000;
        while ((inb(0x3f8 + 5) & 0x20) == 0 && --spin)
            ;
        outb((unsigned char)*p, 0x3f8);
    }
    ioperm(0x3f8, 8, 0);
    return 1;
#else
    (void)msg;
    return 0;
#endif
}

/* One marker to the serial log. COM1 raw is the PRIMARY path and
 * /dev/console only the fallback when ioperm is unavailable --
 * the w20-era dual write self-interleaved on this host: both
 * streams land on the same UART, so the two copies of every mark
 * raced byte-by-byte into one garbled line. The anti-wedge
 * property is preserved: when COM1 can't be claimed, the console
 * copy still carries the marker (O_NONBLOCK so a wedged tty path
 * can't starve it). */
static void mark(const char *msg)
{
    if (com1_raw(msg))
        return;
    int fd = open("/dev/console", O_WRONLY | O_NOCTTY | O_NONBLOCK);
    if (fd >= 0) {
        size_t n = strlen(msg);
        if (write(fd, msg, n) < 0)
            { /* console gone is not a verdict */ }
        close(fd);
    }
}

/* Read one line out of /etc/resolv.conf and echo the nameserver
 * the resolver will dial -- the packed file IS the config; this
 * only witnesses it, never synthesizes it. Returns the parsed
 * dotted quad (zero-terminated) or NULL when absent. */
static const char *resolv_nameserver(void)
{
    static char ns[64];
    char buf[512];
    int fd = open("/etc/resolv.conf", O_RDONLY);
    ssize_t r;
    if (fd < 0)
        return NULL;
    r = read(fd, buf, sizeof buf - 1);
    close(fd);
    if (r <= 0)
        return NULL;
    buf[r] = 0;
    char *p = buf;
    while (p < buf + r) {
        while (*p == ' ' || *p == '\t' || *p == '\n')
            p++;
        if (strncmp(p, "nameserver", 10) == 0) {
            p += 10;
            while (*p == ' ' || *p == '\t')
                p++;
            size_t n = 0;
            while (p[n] && p[n] != ' ' && p[n] != '\t'
                   && p[n] != '\n' && n < sizeof ns - 1)
                n++;
            memcpy(ns, p, n);
            ns[n] = 0;
            return ns;
        }
        while (*p && *p != '\n')
            p++;
    }
    return NULL;
}

int main(void)
{
    char line[256];
    struct ifreq ifr;
    struct sockaddr_in *sin = (struct sockaddr_in *)&ifr.ifr_addr;
    int sock = -1, ifindex = -1, tries;
    int ok_gai = 0, ok_conn = 0, ok_echo = 0;
    int gai_rc = -1, rd_nai = 0;
    char rd_str[64] = "-";

    /* The leg stages every lane's shell scripts into UART RX
     * byte-wise (w13..w24..w25fp..). This initramfs ships no
     * shell, so the typed bytes only round-trip through the tty
     * line discipline's ECHO and weave into this persona's marks
     * mid-line -- the first carrier run left every guest mark
     * decodable-but-garbled. Clear ECHO on the console ld so the
     * staged input queues silently and the marks stay verbatim;
     * TCSANOW keeps it a plain ioctl, not a blocking change. */
    {
        struct termios tio;
        int ef = open("/dev/console", O_RDWR | O_NOCTTY);
        if (ef >= 0) {
            if (tcgetattr(ef, &tio) == 0) {
                tio.c_lflag &= ~(ECHO | ECHONL);
                tcsetattr(ef, TCSANOW, &tio);
            }
            close(ef);
        }
        int sf = open("/dev/ttyS0", O_RDWR | O_NOCTTY);
        if (sf >= 0) {
            if (tcgetattr(sf, &tio) == 0) {
                tio.c_lflag &= ~(ECHO | ECHONL);
                tcsetattr(sf, TCSANOW, &tio);
            }
            close(sf);
        }
    }

    mark("veridian-ldd guest: w25dr init begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25dr mounts=%d\n", m_e);
    mark(line);

    sock = socket(AF_INET, SOCK_DGRAM, 0);
    if (sock < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr netinit fail socket "
                 "errno=%d\n", errno);
        mark(line);
        goto park;
    }

    /* virtnet binds during boot; poll the index until it exists.
     * The nested guest's virtio probe wall-time ran ~33 s on the
     * w20 committed run; the 90 s yield-spin deadline covers the
     * observed pace with headroom. */
    memset(&ifr, 0, sizeof ifr);
    strcpy(ifr.ifr_name, "eth0");
    {
        long long dl = mono_ms() + 90000;
        for (tries = 0; mono_ms() < dl; tries++) {
            if (ioctl(sock, SIOCGIFINDEX, &ifr) == 0) {
                ifindex = ifr.ifr_ifindex;
                break;
            }
            spin_step();
        }
    }
    if (ifindex < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr netinit fail ifindex "
                 "tries=%d\n", tries);
        mark(line);
        goto park;
    }

    /* The negotiated MAC -- the driver read it off the cfg image. */
    memset(&ifr, 0, sizeof ifr);
    strcpy(ifr.ifr_name, "eth0");
    if (ioctl(sock, SIOCGIFHWADDR, &ifr) == 0) {
        const unsigned char *m =
            (const unsigned char *)ifr.ifr_hwaddr.sa_data;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr netinit if=eth0 idx=%d "
                 "mac=%02x:%02x:%02x:%02x:%02x:%02x\n",
                 ifindex, m[0], m[1], m[2], m[3], m[4], m[5]);
        mark(line);
    }

    /* 10.0.2.15/24 -- the staged net the ARP reply answers for. */
    memset(&ifr, 0, sizeof ifr);
    strcpy(ifr.ifr_name, "eth0");
    sin->sin_family = AF_INET;
    sin->sin_addr.s_addr = htonl(0x0a00020f);
    if (ioctl(sock, SIOCSIFADDR, &ifr) != 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr netinit fail ifaddr "
                 "errno=%d\n", errno);
        mark(line);
        goto park;
    }
    sin->sin_addr.s_addr = htonl(0xffffff00);
    if (ioctl(sock, SIOCSIFNETMASK, &ifr) != 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr netinit fail netmask "
                 "errno=%d\n", errno);
        mark(line);
    }
    if (ioctl(sock, SIOCGIFFLAGS, &ifr) == 0) {
        ifr.ifr_flags |= IFF_UP | IFF_RUNNING;
        if (ioctl(sock, SIOCSIFFLAGS, &ifr) != 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25dr netinit fail ifup "
                     "errno=%d\n", errno);
            mark(line);
            goto park;
        }
    }
    mark("veridian-ldd guest: w25dr netinit ifup\n");

    /* The resolver's own config, packed in the cpio: resolv.conf
     * names the wire's synthesized nameserver, nsswitch names
     * `files dns` so /etc/hosts (localhost only) is tried first
     * and the miss falls through to a real wire query. */
    {
        const char *ns = resolv_nameserver();
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr resolv ns=%s ok=%d\n",
                 ns ? ns : "(none)", ns != NULL);
        mark(line);
    }

    /* THE RESOLUTION -- getaddrinfo() through the real resolver:
     * nsswitch -> dns -> res_ninit on the packed resolv.conf ->
     * a composed RFC 1035 query out a SOCK_DGRAM socket to
     * 10.0.2.2:53. AF_INET pins the A query (one datagram, one
     * answer); SOCK_STREAM asks for the connect()-ready
     * sockaddr. The wire's arm answers w25dr.test with the
     * gateway's own address so the resolved value lands on a
     * live TCP peer. rc and the resolved bytes print verbatim;
     * a miss names its own bound, never a fabricated mark. */
    {
        struct addrinfo hints, *res = NULL, *ai;
        int gai;
        memset(&hints, 0, sizeof hints);
        hints.ai_family = AF_INET;
        hints.ai_socktype = SOCK_STREAM;
        gai = getaddrinfo("w25dr.test", "7", &hints, &res);
        gai_rc = gai;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr gai name=w25dr.test "
                 "svc=7 rc=%d%s%s\n",
                 gai, gai ? " " : "",
                 gai ? gai_strerror(gai) : "");
        mark(line);
        if (gai == 0 && res != NULL) {
            int n = 0;
            for (ai = res; ai; ai = ai->ai_next) {
                if (ai->ai_family == AF_INET) {
                    struct sockaddr_in *a =
                        (struct sockaddr_in *)ai->ai_addr;
                    char ab[64];
                    inet_ntop(AF_INET, &a->sin_addr, ab,
                              sizeof ab);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25dr "
                             "ai%d=%s:%u\n", n, ab,
                             (unsigned)ntohs(a->sin_port));
                    mark(line);
                    n++;
                }
            }
            /* The resolved value verbatim -- the answer the
             * resolver's own wire parse delivered. */
            {
                struct sockaddr_in *a =
                    (struct sockaddr_in *)res->ai_addr;
                char ab[64];
                inet_ntop(AF_INET, &a->sin_addr, ab, sizeof ab);
                snprintf(rd_str, sizeof rd_str, "%s", ab);
                rd_nai = n;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25dr "
                         "resolved=%s port=%u nai=%d\n",
                         ab, (unsigned)ntohs(a->sin_port), n);
                mark(line);
            }
            ok_gai = 1;

            /* LIVE USE -- socket()+connect() on the resolved
             * sockaddr: the wire's :7 peer answers as the
             * w23 synthesized peer (SYN-ACK, a staged reply to
             * send(), FIN|ACK on close). connect() is
             * non-blocking + the yield-spin poll so the
             * handshake wait is bounded and logged. */
            {
                int ts = socket(res->ai_family, res->ai_socktype,
                                res->ai_protocol);
                if (ts < 0) {
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25dr conn "
                             "sock errno=%d\n", errno);
                    mark(line);
                } else {
                    int fl, err = 0, pr;
                    socklen_t el = sizeof err;
                    fl = fcntl(ts, F_GETFL, 0);
                    if (fl >= 0)
                        fcntl(ts, F_SETFL, fl | O_NONBLOCK);
                    /* The resolved sockaddr flows straight into
                     * the socket call -- ai_addr is the value
                     * getaddrinfo returned, unedited. */
                    if (connect(ts, res->ai_addr,
                                res->ai_addrlen)
                            < 0 && errno != EINPROGRESS) {
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25dr "
                                 "conn errno=%d\n", errno);
                        mark(line);
                    } else {
                        pr = wait_fd(ts, POLLOUT, 30000);
                        if (getsockopt(ts, SOL_SOCKET, SO_ERROR,
                                       &err, &el) < 0)
                            err = errno;
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25dr "
                                 "conn pr=%d err=%d\n", pr, err);
                        mark(line);
                        if (pr > 0 && err == 0) {
                            /* Established on the resolved
                             * address -- real data both ways,
                             * then the orderly close. The
                             * peer's staged reply is the
                             * w23-tcp payload verbatim. */
                            static const char msg[] =
                                "w25dr resolve use\n";
                            static const char want[] =
                                "veridian w23 tcp reply\n";
                            ssize_t rc;
                            rc = send(ts, msg, sizeof msg - 1, 0);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25dr "
                                     "send rc=%zd errno=%d\n",
                                     rc, rc < 0 ? errno : 0);
                            mark(line);
                            {
                                unsigned char rb[256];
                                rc = recv_wait(ts, rb,
                                               sizeof rb, 10000);
                                snprintf(line, sizeof line,
                                         "veridian-ldd guest: "
                                         "w25dr recv "
                                         "rc=%zd errno=%d\n",
                                         rc, rc < 0 ? errno : 0);
                                mark(line);
                                if (rc > 0) {
                                    char hx[220];
                                    size_t o = 0;
                                    int lim = rc < 100
                                        ? (int)rc : 100;
                                    for (int k = 0; k < lim; k++)
                                        o += snprintf(
                                            hx + o,
                                            sizeof hx - o,
                                            "%02x", rb[k]);
                                    snprintf(line, sizeof line,
                                             "veridian-ldd "
                                             "guest: w25dr "
                                             "rxd=%s\n", hx);
                                    mark(line);
                                    if ((size_t)rc
                                            == sizeof want - 1
                                        && memcmp(rb, want,
                                                  sizeof want - 1)
                                               == 0) {
                                        ok_echo = 1;
                                        mark("veridian-ldd "
                                             "guest: w25dr "
                                             "echo ok=1\n");
                                    } else {
                                        mark("veridian-ldd "
                                             "guest: w25dr "
                                             "echo ok=0\n");
                                    }
                                }
                            }
                            rc = shutdown(ts, SHUT_WR);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25dr "
                                     "shutw rc=%zd errno=%d\n",
                                     rc, rc < 0 ? errno : 0);
                            mark(line);
                            {
                                unsigned char rb[64];
                                rc = recv_wait(ts, rb,
                                               sizeof rb, 10000);
                                snprintf(line, sizeof line,
                                         "veridian-ldd guest: "
                                         "w25dr eof "
                                         "rc=%zd errno=%d\n",
                                         rc, rc < 0 ? errno : 0);
                                mark(line);
                            }
                            ok_conn = 1;
                        }
                    }
                    {
                        int crc = close(ts);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25dr "
                                 "close rc=%d\n", crc);
                        mark(line);
                    }
                }
            }
            freeaddrinfo(res);
        }
    }

    /* The post-session view -- /proc/net/tcp while the
     * timewait/closed rows still show. */
    {
        int af = open("/proc/net/tcp", O_RDONLY);
        if (af >= 0) {
            char buf[2048];
            ssize_t r = read(af, buf, sizeof buf - 1);
            close(af);
            if (r > 0) {
                buf[r] = 0;
                mark("veridian-ldd guest: w25dr tcpdump begin\n");
                mark(buf);
            }
        }
    }

    /* The lane's census emits AFTER every rc check above --
     * each field derives from an observed outcome; a stage that
     * never ran counts 0 in its own field, never a fabricated
     * mark. */
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25dr done gai=%d conn=%d "
             "echo=%d ok=%d\n",
             ok_gai, ok_conn, ok_echo,
             ok_gai && ok_conn && ok_echo);
    mark(line);

    /* The carrier's serial drain interleaves kernel-side bytes
     * into guest COM1 bursts mid-line, so a one-shot mark can
     * land garbled when it races the exit trace. The parked tail
     * is the quiet window: re-emit the whole verdict as one
     * compact recap on a slow cadence -- copies that reach the
     * log between kernel bursts stay verbatim, and every field
     * still derives from an observed rc, never a fabricated
     * mark. */
    for (int i = 0; i < 240; i++) {
        long long t;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25dr rpl grc=%d gai=%d "
                 "conn=%d echo=%d ok=%d rd=%s nai=%d\n",
                 gai_rc, ok_gai, ok_conn, ok_echo,
                 ok_gai && ok_conn && ok_echo, rd_str, rd_nai);
        mark(line);
        t = mono_ms();
        while (mono_ms() - t < 250)
            spin_step();
    }

park:
    /* pid 1 must not exit -- park the same way every prior
     * persona does: pause() blocks pid1 in the kernel, the
     * leg's post-userspace bound counts the uninterrupted
     * kernel-exit streak, and the teardown census fires. A
     * yield-spin here keeps emitting user exits and starves
     * that bound -- the carrier would only end on timeout
     * with no final census. */
    for (;;)
        pause();
}
