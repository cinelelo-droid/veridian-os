/*
 * net-init -- the w19-net-traffic lane's guest init. Runs as /init
 * inside the w19 initramfs under the Veridian VMX hypervisor: the
 * stock payload's one static init carries no net tools (no ip, no
 * ifconfig, no busybox), so the interface-up step is done here at
 * the ioctl level -- the lane brief's named test-domain decision.
 *
 * Every step is a marker line on /dev/console + a raw COM1 mirror,
 * so the carrier's serial log pairs the guest's view with the leg's
 * own w15/w19 exit-side lines verbatim:
 *
 *   1. mount the kernel filesystems (devtmpfs auto-mounts too).
 *   2. wait for eth0 -- SIOCGIFINDEX retries while virtnet binds.
 *   3. assign 10.0.2.15/24 + IFF_UP via SIOCSIFADDR/SIOCSIFFLAGS.
 *   4. UDP sends to 10.0.2.2:9 -- each send forces ARP resolution,
 *      so the transmitq carries real who-has frames. (w19/w20:
 *      the scripted wire's one-shot ARP reply (52:55:0a:00:02:02
 *      -> LEG_MAC) was served once at device-open -- before any
 *      solicitation existed -- so the entry stayed INCOMPLETE;
 *      unsolicited replies create no neighbour entry. w21: the
 *      wire now answers on demand -- the who-has itself stages
 *      the reply, so the entry must resolve.)
 *   5. dump /proc/net/arp, then w21: poll the ARP entry until it
 *      flips REACHABLE (flags 0x2), send a SOCK_RAW ICMP echo
 *      request and receive the staged reply, re-dump the
 *      neighbour + netdev counters.
 *   6. w23: the first real TCP session -- SOCK_STREAM connect to
 *      the wire's served endpoint 10.0.2.2:7; the wire answers
 *      as a faithful SYNTHESIZED peer (SYN-ACK, a staged reply
 *      to send(), FIN|ACK on close). send/recv/shutdown/close
 *      complete the exchange.
 *   7. w24: the first real HTTP exchange -- a SECOND
 *      SOCK_STREAM connection to the wire's other served
 *      endpoint 10.0.2.2:80. The guest sends a real
 *      "GET /w24 HTTP/1.0" request, the wire parses the request
 *      line and serves a staged HTTP/1.0 200 (headers + body
 *      segments, then the peer's FIN|ACK -- the
 *      server-initiated close). The guest reads to EOF
 *      (recv()==0), parses the status line + Content-Length and
 *      checks the body byte count against it, then close()s.
 *   8. w24 (dns-udp): the first real DNS exchange -- a real
 *      RFC 1035 query (proper header + question) for the name
 *      `w24dns.test` sent over a SOCK_DGRAM socket to the
 *      wire's synthesized nameserver 10.0.2.2:53; the wire
 *      answers with a spec-valid response (matching ID, one
 *      A answer) delivered through the same virtio rx path
 *      the ARP/ICMP/TCP answers rode, and the guest parses
 *      the answer's A record and prints the resolved
 *      address.
 *   9. w25 (tcp-bulk): the first sustained multi-segment
 *      stream -- a THIRD SOCK_STREAM connection to
 *      10.0.2.2:80 requesting "GET /w25 HTTP/1.0". The
 *      wire answers as the same faithful SYNTHESIZED peer
 *      but streams a 10240-byte body across dozens of
 *      seq-chained segments -- big enough that the staged
 *      response cannot fit one packet or one pending
 *      queue, so the guest's TCP stack does real sliding
 *      seq/ack tracking and segment-boundary reassembly,
 *      consuming until the peer's FIN lands mid-stream.
 *      The guest verifies the body byte-exact (a
 *      position-mixed fill it re-derives + an FNV-1a
 *      fold both sides print), reads /proc/net/snmp and
 *      /proc/net/netstat for the guest's own
 *      RetransSegs/TCPOFOQueue counters, then close()s.
 *  10. w25 (tcp-listen): the first INBOUND session -- the
 *      guest as SERVER: socket()+bind()+listen() on :8025,
 *      then a UDP knock to the wire's rendezvous port
 *      10.0.2.2:9425 announces the listener; the wire's
 *      SYNTHESIZED peer dials a real TCP session in on
 *      observation (answer-on-demand, never time-staged).
 *      The guest stack's own syn-recv + accept-queue path
 *      runs the 3-way handshake (SYN in, SYN|ACK out, ACK
 *      in), accept() returns the child fd, the request
 *      bytes arrive, the response leaves, close().
 *      /proc/net/tcp and Tcp PassiveOpens are the guest
 *      stack's own ledger of the half-open -> established
 *      -> child-socket path.
 *  11. w25 (udp-datagram): the FIRST UDP datagram exchange --
 *      a SOCK_DGRAM sendto() of `W25UDQ` + a lane nonce to the
 *      wire's synthesized datagram peer 10.0.2.2:9525, then
 *      recvfrom() of the `W25UD-REPLY` + nonce reply.
 *      Checksum-verified both ways: the wire folds the
 *      request's UDP checksum before parsing and verify-folds
 *      the reply's emitted datagram before staging; the
 *      guest's stack only delivers a clean-checksum datagram
 *      to recvfrom(), which also reports the peer tuple.
 *      /proc/net/udp and the Udp InDatagrams/OutDatagrams
 *      deltas are the guest stack's own ledger. Then park:
 *      init must not exit.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <errno.h>
#include <fcntl.h>
#include <net/if.h>
#include <linux/if_packet.h>
#include <netinet/in.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>
#include <dirent.h>
#include <stdlib.h>
#include <sys/klog.h>
#include <poll.h>
#include <time.h>
#include <sched.h>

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

static void spin_ms(long long ms)
{
    long long end = mono_ms() + ms;
    while (mono_ms() < end)
        spin_step();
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

/* w25 (udp-datagram): the recvfrom() twin of recv_wait --
 * same never-blocking yield-spin, but reports the datagram's
 * source address so the exchange's peer tuple is guest-verified
 * (the wire's synthesized peer answers from 10.0.2.2:9525). */
static ssize_t recvfrom_wait(int fd, void *buf, size_t n,
                             long long ms, struct sockaddr_in *from,
                             socklen_t *flen)
{
    long long end = mono_ms() + ms;
    for (;;) {
        *flen = sizeof *from;
        memset(from, 0, sizeof *from);
        ssize_t rc = recvfrom(fd, buf, n, 0,
                              (struct sockaddr *)from, flen);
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

/* One marker to the serial log. w23: COM1 raw is the PRIMARY path
 * and /dev/console only the fallback when ioperm is unavailable
 * -- the w20-era dual write self-interleaved on this host: both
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

/* w24 (dns-udp): the stored-name-field walk shared by the
 * question and answer parses -- returns the offset one past the
 * field (a 0 byte ends it; a 0xc0 pointer ends it on the
 * pointer's second byte), or -1 when malformed: a label byte
 * >= 0x40 that is not a pointer, or a run past the message end. */
static long dns_name_end(const unsigned char *m, size_t n, size_t p)
{
    for (;;) {
        if (p >= n)
            return -1;
        unsigned l = m[p];
        if (l == 0)
            return (long)p + 1;
        if ((l & 0xc0) == 0xc0)
            return p + 2 <= n ? (long)p + 2 : -1;
        if ((l & 0xc0) != 0 || p + 1 + l > n)
            return -1;
        p += 1 + l;
    }
}

/* w25 (tcp-bulk): the served body's byte formula -- the
 * position-mixed fill the wire stages; the guest re-derives
 * every byte of its received body through the same function
 * and counts the mismatches (a swapped, missing, or
 * duplicated segment moves bytes off their offsets). */
static unsigned char w25_bulk_byte(unsigned long i)
{
    return (unsigned char)((i * 31 + (i >> 4) + 0xa5) & 0xff);
}

/* w25 (tcp-bulk): read a counter column out of a
 * /proc/net/{snmp,netstat} file -- those files hold pairs
 * of `Sec:` lines per section (a header line naming the
 * columns, then a values line in the same order), so the
 * key's column index on the header picks the value on the
 * second line. Returns the counter, or -1 when absent. */
static long proc_col_val(const char *path, const char *sec,
                         const char *key)
{
    int fd = open(path, O_RDONLY);
    char buf[8192], hbuf[8192], vbuf[8192];
    ssize_t r;
    size_t sl = strlen(sec);
    int got_h = 0;
    long val = -1;

    if (fd < 0)
        return -1;
    r = read(fd, buf, sizeof buf - 1);
    close(fd);
    if (r <= 0)
        return -1;
    buf[r] = 0;
    {
        char *p = buf;
        while (*p) {
            char *e = strchr(p, '\n');
            size_t n = e ? (size_t)(e - p) : strlen(p);
            if (n >= sl + 1 && !memcmp(p, sec, sl)
                && p[sl] == ':') {
                if (!got_h) {
                    if (n >= sizeof hbuf)
                        n = sizeof hbuf - 1;
                    memcpy(hbuf, p, n);
                    hbuf[n] = 0;
                    got_h = 1;
                } else {
                    if (n >= sizeof vbuf)
                        n = sizeof vbuf - 1;
                    memcpy(vbuf, p, n);
                    vbuf[n] = 0;
                    {
                        char *h = hbuf, *v = vbuf;
                        char *sh = NULL, *sv = NULL;
                        char *t;
                        long idx = -1, i = -1;
                        for (t = strtok_r(h, " \t", &sh); t;
                             t = strtok_r(NULL, " \t",
                                          &sh)) {
                            i++;
                            if (!strcmp(t, key)) {
                                idx = i;
                                break;
                            }
                        }
                        if (idx >= 0) {
                            i = -1;
                            for (t = strtok_r(v, " \t",
                                              &sv); t;
                                 t = strtok_r(NULL, " \t",
                                              &sv)) {
                                i++;
                                if (i == idx) {
                                    val = atol(t);
                                    break;
                                }
                            }
                        }
                    }
                    break;
                }
            }
            p = e ? e + 1 : p + n;
        }
    }
    return val;
}

int main(void)
{
    char line[256];
    struct ifreq ifr;
    struct sockaddr_in *sin = (struct sockaddr_in *)&ifr.ifr_addr;
    int sock = -1, ifindex = -1, tries;

    mark("veridian-ldd guest: w19 netinit begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    snprintf(line, sizeof line,
             "veridian-ldd guest: w19 netinit mounts=%d\n", m_e);
    mark(line);

    /* w19 diag: the guest's own answer to "did virtio-pci bind" --
     * the pci function's driver link, the virtio bus roster and
     * its per-device status, and the net roster. All sysfs, no
     * printk, immune to the leg's rdai-arm feed gate. */
    {
        char buf[2048];
        ssize_t r;
        mark("veridian-ldd guest: w19 diag sysfs begin\n");
        for (int i = 0; i < 8; i++) {
            snprintf(buf, sizeof buf, "/sys/bus/virtio/devices/virtio%d/status",
                     i);
            int f = open(buf, O_RDONLY);
            if (f < 0)
                break;
            r = read(f, buf, sizeof buf - 1);
            close(f);
            if (r > 0) {
                buf[r] = 0;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w19 diag virtio%d status=%s",
                         i, buf);
                mark(line);
            }
        }
        {
            int f = open("/sys/bus/pci/devices/0000:00:03.0/enable", O_RDONLY);
            if (f >= 0) {
                r = read(f, buf, sizeof buf - 1);
                close(f);
                if (r > 0) {
                    buf[r] = 0;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w19 diag pci3 enable=%s",
                             buf);
                    mark(line);
                }
            }
            f = open("/sys/bus/pci/devices/0000:00:03.0/virtio0/status",
                     O_RDONLY);
            if (f >= 0) {
                r = read(f, buf, sizeof buf - 1);
                close(f);
                if (r > 0) {
                    buf[r] = 0;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w19 diag pci3->virtio status=%s",
                             buf);
                    mark(line);
                }
            }
            /* Driver registry check: does /sys/bus/pci/drivers hold a
             * virtio-pci entry at all, and what does the pci bus's
             * driver roster look like? The difference between "driver
             * never registered" and "registered but unbound". */
            {
                DIR *dd = opendir("/sys/bus/pci/drivers");
                if (dd) {
                    struct dirent *de;
                    int ndrv = 0, have_vp = 0;
                    while ((de = readdir(dd)) != NULL) {
                        if (de->d_name[0] == '.')
                            continue;
                        ndrv++;
                        if (strstr(de->d_name, "virtio"))
                            have_vp = 1;
                    }
                    closedir(dd);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w19 diag ndrv=%d vp=%d\n",
                             ndrv, have_vp);
                    mark(line);
                }
                for (int i = 2; i < 8; i++) {
                    snprintf(buf, sizeof buf,
                             "/sys/bus/pci/devices/0000:00:%02x.0/enable", i);
                    int f = open(buf, O_RDONLY);
                    if (f < 0)
                        continue;
                    r = read(f, buf, sizeof buf - 1);
                    close(f);
                    if (r > 0) {
                        buf[r] = 0;
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w19 diag pci%d en=%s",
                                 i, buf);
                        mark(line);
                    }
                }
            }
            /* The kernel ring buffer names whatever the driver did or
             * failed to do. klogctl reads it regardless of loglevel --
             * FIRST so the pci/virtio lines print while the budget
             * lasts; the sysfs sweep trails it. */
            {
                int ksize = klogctl(10, NULL, 0);
                if (ksize > 0) {
                    char *kbuf = malloc(ksize + 1);
                    if (kbuf) {
                        int got = klogctl(3, kbuf, ksize);
                        kbuf[got > 0 ? got : 0] = 0;
                        mark("veridian-ldd guest: w19 dmesg begin\n");
                        char *p = kbuf;
                        while (*p) {
                            char *nl = strchr(p, '\n');
                            int len = nl ? nl - p : (int)strlen(p);
                            if (len > 150)
                                len = 150;
                            /* w20: match THIS line only -- strstr(p,..)
                             * scans p to the end of the whole ring, so
                             * once any virtio line exists ahead every
                             * earlier line "matches" and the dump
                             * degenerates to a full-ring print (hours
                             * of serial exits on a guest that probes
                             * for real). */
                            char tmp[160];
                            memcpy(tmp, p, len);
                            tmp[len] = 0;
                            if (strstr(tmp, "virtio") ||
                                strstr(tmp, "virtnet") ||
                                strstr(tmp, "pci 0000:00") ||
                                strstr(tmp, "PCI: ") ||
                                strstr(tmp, "BAR") ||
                                strstr(tmp, "assign") ||
                                strstr(tmp, "reserve") ||
                                strstr(tmp, "probe defer") ||
                                strstr(tmp, "deferred") ||
                                strstr(tmp, "enable device") ||
                                strstr(tmp, "iommu")) {
                                memcpy(line,
                                       "veridian-ldd guest: |", 21);
                                memcpy(line + 21, p, len);
                                line[21 + len] = '\n';
                                line[22 + len] = 0;
                                mark(line);
                            }
                            if (!nl)
                                break;
                            p = nl + 1;
                        }
                        mark("veridian-ldd guest: w19 dmesg end\n");
                        free(kbuf);
                    }
                }
            }
            /* Driver link of the net pci function, if bound. */
            {
                char link[256];
                ssize_t l = readlink("/sys/bus/pci/devices/0000:00:03.0/driver",
                                     link, sizeof link - 1);
                if (l > 0) {
                    link[l] = 0;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w19 diag pci3 driver=%s\n",
                             link);
                    mark(line);
                } else {
                    mark("veridian-ldd guest: w19 diag pci3 driver=none\n");
                }
            }
            /* /proc/iomem names the claimed pci windows verbatim. */
            {
                int f = open("/proc/iomem", O_RDONLY);
                if (f >= 0) {
                    static char io_buf[8192];
                    ssize_t r = read(f, io_buf, sizeof io_buf - 1);
                    close(f);
                    if (r > 0) {
                        io_buf[r] = 0;
                        char *p = io_buf;
                        while (*p) {
                            char *nl = strchr(p, '\n');
                            int len = nl ? nl - p : (int)strlen(p);
                            if (strstr(p, "PCI Bus") ||
                                strstr(p, "0000:00:0") ||
                                strstr(p, "reserved")) {
                                if (len > 120)
                                    len = 120;
                                memcpy(line,
                                       "veridian-ldd guest: I", 21);
                                memcpy(line + 21, p, len);
                                line[21 + len] = '\n';
                                line[22 + len] = 0;
                                mark(line);
                            }
                            if (!nl)
                                break;
                            p = nl + 1;
                        }
                    }
                }
            }
            /* /sys/class/net lists every bound net device. */
            DIR *d = opendir("/sys/class/net");
            if (d) {
                struct dirent *de;
                while ((de = readdir(d)) != NULL) {
                    if (de->d_name[0] == '.')
                        continue;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w19 diag net=%s\n",
                             de->d_name);
                    mark(line);
                }
                closedir(d);
            }
        }
    }

    sock = socket(AF_INET, SOCK_DGRAM, 0);
    if (sock < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w19 netinit fail socket errno=%d\n",
                 errno);
        mark(line);
        goto park;
    }

    /* virtnet binds during boot; poll the index until it exists.
     * The nested guest's virtio probe wall-time ran ~33 s on the
     * w20 committed run -- the 10 s bound raced it (fail -> park
     * on two w21 runs before the driver bound). 60 s covers the
     * observed pace with 3x headroom; still bounded, and the
     * fail line names the actual tries spent.
     * w24: the guest's tick never delivers under the carrier, so
     * the usleep() this used to run parked pid1 in clock_nanosleep
     * forever -- the bound census named the wedge verbatim. The
     * wait is now the yield-spin above: a 90 s deadline (probe
     * pace + headroom) paced by the vDSO clock, each step handing
     * the CPU to the kworker doing the bind. */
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
                 "veridian-ldd guest: w19 netinit fail ifindex tries=%d\n",
                 tries);
        mark(line);
        goto park;
    }

    /* The negotiated MAC -- the driver read it off the cfg image. */
    memset(&ifr, 0, sizeof ifr);
    strcpy(ifr.ifr_name, "eth0");
    if (ioctl(sock, SIOCGIFHWADDR, &ifr) == 0) {
        const unsigned char *m = (const unsigned char *)ifr.ifr_hwaddr.sa_data;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w19 netinit if=eth0 idx=%d "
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
                 "veridian-ldd guest: w19 netinit fail ifaddr errno=%d\n",
                 errno);
        mark(line);
        goto park;
    }
    sin->sin_addr.s_addr = htonl(0xffffff00);
    if (ioctl(sock, SIOCSIFNETMASK, &ifr) != 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w19 netinit fail netmask errno=%d\n",
                 errno);
        mark(line);
    }
    if (ioctl(sock, SIOCGIFFLAGS, &ifr) == 0) {
        ifr.ifr_flags |= IFF_UP | IFF_RUNNING;
        if (ioctl(sock, SIOCSIFFLAGS, &ifr) != 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w19 netinit fail ifup errno=%d\n",
                     errno);
            mark(line);
            goto park;
        }
    }
    mark("veridian-ldd guest: w19 netinit ifup\n");

    /* w20: a raw AF_PACKET frame first -- the L2 path needs no
     * ARP resolution, so the transmitq gets a real descriptor
     * chain the instant the ring is live (the UDP probes below
     * still exercise the neigh exchange). */
    {
        int ps = socket(AF_PACKET, SOCK_RAW, htons(0x0003));
        if (ps >= 0) {
            unsigned char frame[64];
            struct sockaddr_ll ll;
            ssize_t rc;
            memset(&ll, 0, sizeof ll);
            ll.sll_family = AF_PACKET;
            ll.sll_ifindex = ifindex;
            ll.sll_halen = 6;
            memset(frame, 0, sizeof frame);
            /* dst 52:55:0a:00:02:02 -- the staged gateway MAC the
             * scripted wire's ARP reply answered as. */
            frame[0] = 0x52; frame[1] = 0x55; frame[2] = 0x0a;
            frame[3] = 0x00; frame[4] = 0x02; frame[5] = 0x02;
            memcpy(ll.sll_addr, frame, 6);
            /* src -- the negotiated MAC. */
            frame[6] = 0x02; frame[7] = 0x76; frame[8] = 0x65;
            frame[9] = 0x72; frame[10] = 0x69; frame[11] = 0x64;
            frame[12] = 0x88; frame[13] = 0xb5; /* experimental etype */
            memcpy(frame + 14, "veridian w20 raw", 16);
            rc = sendto(ps, frame, 30, 0,
                        (const struct sockaddr *)&ll, sizeof ll);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w19 netinit rawtx rc=%zd errno=%d\n",
                     rc, rc < 0 ? errno : 0);
            mark(line);
            close(ps);
        }
    }

    /* Force TX: three datagrams to the staged gateway address.
     * Each unresolved send queues behind ARP -- the who-has frames
     * are the transmitq's real traffic. (w19/w20: the wire's staged
     * reply was already consumed at device-open -- unsolicited,
     * before any solicitation existed, so no neighbour entry was
     * created and the entry stayed INCOMPLETE. w21: the wire's
     * answer-on-demand service injects the reply after the
     * solicitation is observed, so the entry resolves.) */
    for (int i = 0; i < 3; i++) {
        struct sockaddr_in dst;
        char payload[64];
        ssize_t rc;
        memset(&dst, 0, sizeof dst);
        dst.sin_family = AF_INET;
        dst.sin_addr.s_addr = htonl(0x0a000202);
        dst.sin_port = htons(9);
        int n = snprintf(payload, sizeof payload,
                         "veridian w19 tx probe %d", i);
        rc = sendto(sock, payload, (size_t)n, 0,
                    (const struct sockaddr *)&dst, sizeof dst);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w19 netinit tx n=%d rc=%zd errno=%d\n",
                 i, rc, rc < 0 ? errno : 0);
        mark(line);
        spin_ms(500);
    }

    /* w20: the stack's own TX accounting + carrier state -- if
     * the doorbell census says the ring never advanced, these
     * say whether the stack ever emitted (tx_packets) and
     * whether the device reports the link carrier the xmit
     * path is gated on. */
    {
        int f = open("/sys/class/net/eth0/carrier", O_RDONLY);
        if (f >= 0) {
            char buf[32];
            ssize_t r = read(f, buf, sizeof buf - 1);
            close(f);
            if (r > 0) {
                buf[r] = 0;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w19 netinit carrier=%s",
                         buf);
                mark(line);
            }
        }
        f = open("/sys/class/net/eth0/operstate", O_RDONLY);
        if (f >= 0) {
            char buf[32];
            ssize_t r = read(f, buf, sizeof buf - 1);
            close(f);
            if (r > 0) {
                buf[r] = 0;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w19 netinit oper=%s",
                         buf);
                mark(line);
            }
        }
        f = open("/proc/net/dev", O_RDONLY);
        if (f >= 0) {
            char buf[2048];
            ssize_t r = read(f, buf, sizeof buf - 1);
            close(f);
            if (r > 0) {
                buf[r] = 0;
                mark("veridian-ldd guest: w19 netinit netdev begin\n");
                mark(buf);
            }
        }
    }

    /* The ARP table's view of the exchange, verbatim. */
    {
        int af = open("/proc/net/arp", O_RDONLY);
        if (af >= 0) {
            char buf[1024];
            ssize_t r = read(af, buf, sizeof buf - 1);
            if (r > 0) {
                buf[r] = 0;
                mark("veridian-ldd guest: w19 netinit arp begin\n");
                mark(buf);
            }
            close(af);
        }
    }

    /* w21: the wire now answers on demand -- the who-has itself
     * stages the reply -- so the neighbour entry must leave
     * INCOMPLETE. Poll /proc/net/arp until the 10.0.2.2 row's
     * Flags field carries 0x2 (ATF_COM -- a completed mapping);
     * prod the resolver with another datagram every ~2s so
     * retries keep flowing if the first probe window closed. */
    int arp_ok = 0;
    for (int i = 0; i < 60 && !arp_ok; i++) {
        int af = open("/proc/net/arp", O_RDONLY);
        unsigned flags = 0;
        if (af >= 0) {
            char buf[1024];
            ssize_t r = read(af, buf, sizeof buf - 1);
            close(af);
            if (r > 0) {
                char *row;
                buf[r] = 0;
                row = strstr(buf, "10.0.2.2");
                if (row) {
                    char ip[32], hwt[32], fl[32], hw[32], mk[32], dv[32];
                    /* "10.0.2.2 0x1 0x2 52:55:... * eth0" */
                    if (sscanf(row, "%31s %31s %31s %31s %31s %31s",
                               ip, hwt, fl, hw, mk, dv) >= 3)
                        flags = (unsigned)strtoul(fl, 0, 0);
                }
            }
        }
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w21 arp poll n=%d flags=0x%x\n",
                 i, flags);
        mark(line);
        if (flags & 0x2) {
            arp_ok = 1;
            mark("veridian-ldd guest: w21 arp REACHABLE "
                 "flags=0x2\n");
            break;
        }
        if (i % 8 == 7) {
            struct sockaddr_in dst;
            char payload[48];
            int n;
            memset(&dst, 0, sizeof dst);
            dst.sin_family = AF_INET;
            dst.sin_addr.s_addr = htonl(0x0a000202);
            dst.sin_port = htons(9);
            n = snprintf(payload, sizeof payload,
                         "veridian w21 arp prod %d", i);
            sendto(sock, payload, (size_t)n, 0,
                   (const struct sockaddr *)&dst, sizeof dst);
        }
        spin_ms(250);
    }
    if (!arp_ok)
        mark("veridian-ldd guest: w21 arp INCOMPLETE timeout\n");

    /* w21: the completed IP exchange -- a SOCK_RAW ICMP echo
     * request to 10.0.2.2 and the wire's staged reply. The
     * socket needs the resolved neighbour to egress, so a
     * received echo reply proves both directions of the
     * ARP-resolved path. */
    {
        int ps = socket(AF_INET, SOCK_RAW, IPPROTO_ICMP);
        if (ps < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w21 ping sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            int pfl = fcntl(ps, F_GETFL, 0);
            if (pfl >= 0)
                fcntl(ps, F_SETFL, pfl | O_NONBLOCK);
            for (int i = 0; i < 4; i++) {
                unsigned char pkt[48];
                struct sockaddr_in dst;
                unsigned csum;
                int plen;
                ssize_t rc;
                memset(pkt, 0, sizeof pkt);
                pkt[0] = 8; /* echo request */
                pkt[4] = 0x76;
                pkt[5] = 0x21;
                pkt[6] = (unsigned char)(i >> 8);
                pkt[7] = (unsigned char)i;
                memcpy(pkt + 8, "veridian w21 ping", 17);
                csum = 0;
                for (int k = 0; k < (int)sizeof pkt; k += 2)
                    csum += (unsigned)pkt[k] << 8 | pkt[k + 1];
                while (csum >> 16)
                    csum = (csum & 0xffff) + (csum >> 16);
                pkt[2] = (unsigned char)(~csum >> 8);
                pkt[3] = (unsigned char)(~csum & 0xff);
                memset(&dst, 0, sizeof dst);
                dst.sin_family = AF_INET;
                dst.sin_addr.s_addr = htonl(0x0a000202);
                rc = sendto(ps, pkt, sizeof pkt, 0,
                            (const struct sockaddr *)&dst,
                            sizeof dst);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w21 ping tx n=%d "
                         "rc=%zd errno=%d\n",
                         i, rc, rc < 0 ? errno : 0);
                mark(line);
                for (int t = 0; t < 4 && rc >= 0; t++) {
                    unsigned char rb[256];
                    rc = recv_wait(ps, rb, sizeof rb, 1000);
                    if (rc < 0) {
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w21 ping rx "
                                 "n=%d timeout\n", i);
                        mark(line);
                        break;
                    }
                    /* rb is IP + ICMP: v4 header, then the
                     * message -- type 0 + our id/seq is the
                     * staged echo reply. */
                    plen = (rb[0] & 0x0f) * 4;
                    if (rc >= plen + 8 && rb[9] == 1
                        && rb[plen] == 0 && rb[plen + 4] == 0x76
                        && rb[plen + 5] == 0x21
                        && rb[plen + 7] == (unsigned char)i) {
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w21 ping rx "
                                 "n=%d ttl=%u len=%zd\n",
                                 i, rb[8], rc);
                        mark(line);
                        break;
                    }
                }
                spin_ms(500);
            }
            close(ps);
        }
    }

    /* w21: the post-exchange view -- the neighbour entry and the
     * netdev counters after the ping round-trip. */
    {
        int af = open("/proc/net/arp", O_RDONLY);
        if (af >= 0) {
            char buf[1024];
            ssize_t r = read(af, buf, sizeof buf - 1);
            if (r > 0) {
                buf[r] = 0;
                mark("veridian-ldd guest: w21 arp2 begin\n");
                mark(buf);
            }
            close(af);
        }
        af = open("/proc/net/dev", O_RDONLY);
        if (af >= 0) {
            char buf[2048];
            ssize_t r = read(af, buf, sizeof buf - 1);
            close(af);
            if (r > 0) {
                buf[r] = 0;
                mark("veridian-ldd guest: w21 netdev2 begin\n");
                mark(buf);
            }
        }
    }

    /* w23 (tcp-handshake): the guest's first real TCP session.
     * SOCK_STREAM -> connect() to the wire's served endpoint
     * 10.0.2.2:7 (the same staged gateway the ARP/ICMP legs
     * answer as). The wire synthesizes the peer side honestly:
     * SYN-ACK completes the handshake, a staged reply segment
     * answers our send(), FIN|ACK answers our close. connect()
     * is non-blocking + poll so the handshake wait is bounded
     * and logged; the byte count and payload come back
     * verbatim. */
    {
        int ts = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        if (ts < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w23 sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            struct sockaddr_in dst;
            int fl, err = 0, pr;
            socklen_t el = sizeof err;
            memset(&dst, 0, sizeof dst);
            dst.sin_family = AF_INET;
            dst.sin_port = htons(7);
            dst.sin_addr.s_addr = htonl(0x0a000202);
            fl = fcntl(ts, F_GETFL, 0);
            if (fl >= 0)
                fcntl(ts, F_SETFL, fl | O_NONBLOCK);
            if (connect(ts, (const struct sockaddr *)&dst,
                        sizeof dst)
                < 0 && errno != EINPROGRESS) {
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w23 connect "
                         "errno=%d\n", errno);
                mark(line);
            } else {
                pr = wait_fd(ts, POLLOUT, 30000);
                if (getsockopt(ts, SOL_SOCKET, SO_ERROR,
                               &err, &el) < 0)
                    err = errno;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w23 connect "
                         "pr=%d err=%d\n", pr, err);
                mark(line);
                if (pr > 0 && err == 0) {
                    /* Established -- real data both ways, then
                     * the orderly close. */
                    static const char msg[] =
                        "veridian w23 tcp data\n";
                    ssize_t rc;
                    rc = send(ts, msg, sizeof msg - 1, 0);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w23 send "
                             "rc=%zd errno=%d\n",
                             rc, rc < 0 ? errno : 0);
                    mark(line);
                    {
                        unsigned char rb[256];
                        rc = recv_wait(ts, rb, sizeof rb, 10000);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w23 recv "
                                 "rc=%zd errno=%d\n",
                                 rc, rc < 0 ? errno : 0);
                        mark(line);
                        if (rc > 0) {
                            /* the payload verbatim, hex --
                             * capped so the hex dump fits the
                             * mark line. */
                            char hx[220];
                            size_t o = 0;
                            int lim = rc < 100 ? (int)rc : 100;
                            for (int k = 0; k < lim; k++)
                                o += snprintf(
                                    hx + o, sizeof hx - o,
                                    "%02x", rb[k]);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w23 "
                                     "rxd=%s\n", hx);
                            mark(line);
                        }
                    }
                    /* FIN toward the wire, then the peer's own
                     * FIN surfaces as recv()==0. */
                    rc = shutdown(ts, SHUT_WR);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w23 shutw "
                             "rc=%zd errno=%d\n",
                             rc, rc < 0 ? errno : 0);
                    mark(line);
                    {
                        unsigned char rb[64];
                        rc = recv_wait(ts, rb, sizeof rb, 10000);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w23 eof "
                                 "rc=%zd errno=%d\n",
                                 rc, rc < 0 ? errno : 0);
                        mark(line);
                    }
                }
                {
                    int crc = close(ts);
                    char tmp[96];
                    snprintf(tmp, sizeof tmp,
                             "veridian-ldd guest: w23 close "
                             "rc=%d\n", crc);
                    mark(tmp);
                }
            }
        }
        /* the post-session view -- /proc/net/tcp while the
         * timewait/closed rows still show. */
        {
            int af = open("/proc/net/tcp", O_RDONLY);
            if (af >= 0) {
                char buf[2048];
                ssize_t r = read(af, buf, sizeof buf - 1);
                close(af);
                if (r > 0) {
                    buf[r] = 0;
                    mark("veridian-ldd guest: w23 tcpdump begin\n");
                    mark(buf);
                }
            }
        }
        mark("veridian-ldd guest: w23 done\n");
    }

    /* w24 (http-fetch): the guest's first real HTTP exchange --
     * a SECOND SOCK_STREAM session on the same wire, to its
     * other served endpoint 10.0.2.2:80 (a bounded second
     * tracked connection -- the :7 session above is already
     * closed). The wire parses the request line and answers as
     * the same faithful SYNTHESIZED peer: SYN-ACK completes the
     * handshake, a staged HTTP/1.0 200 (headers segment + body
     * segments) answers the GET, and the peer's FIN|ACK is the
     * server-initiated close our recv()==0 observes. The parse
     * is part of the claim: the status line must read
     * "HTTP/1.0 200" and the body byte count must equal the
     * Content-Length the headers name. */
    {
        int hs = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        if (hs < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w24 sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            static const char req[] =
                "GET /w24 HTTP/1.0\r\nHost: veridian\r\n\r\n";
            struct sockaddr_in dst;
            static unsigned char rb[4096];
            ssize_t rc;
            int fl, err = 0, pr;
            socklen_t el = sizeof err;
            memset(&dst, 0, sizeof dst);
            dst.sin_family = AF_INET;
            dst.sin_port = htons(80);
            dst.sin_addr.s_addr = htonl(0x0a000202);
            fl = fcntl(hs, F_GETFL, 0);
            if (fl >= 0)
                fcntl(hs, F_SETFL, fl | O_NONBLOCK);
            if (connect(hs, (const struct sockaddr *)&dst,
                        sizeof dst)
                < 0 && errno != EINPROGRESS) {
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24 connect "
                         "errno=%d\n", errno);
                mark(line);
            } else {
                pr = wait_fd(hs, POLLOUT, 30000);
                if (getsockopt(hs, SOL_SOCKET, SO_ERROR,
                               &err, &el) < 0)
                    err = errno;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24 connect "
                         "pr=%d err=%d\n", pr, err);
                mark(line);
                if (pr > 0 && err == 0) {
                    /* Established -- send the request, then
                     * read the response to the peer's FIN. */
                    int eof = 0;
                    size_t total = 0;
                    rc = send(hs, req, sizeof req - 1, 0);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24 send "
                             "rc=%zd errno=%d\n",
                             rc, rc < 0 ? errno : 0);
                    mark(line);
                    /* The response arrives as several staged
                     * segments; the stream ends at the wire's
                     * FIN -- recv()==0, the EOF a real HTTP/1.0
                     * close produces. */
                    for (;;) {
                        rc = recv_wait(hs, rb + total,
                                       sizeof rb - total, 15000);
                        if (rc == 0) {
                            eof = 1;
                            break;
                        }
                        if (rc < 0) {
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w24 "
                                     "recv errno=%d\n",
                                     rc == -2 ? 0 : errno);
                            mark(line);
                            break;
                        }
                        total += (size_t)rc;
                        if (total == sizeof rb)
                            break;
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24 rx total=%zu eof=%d\n",
                             total, eof);
                    mark(line);
                    /* The minimal parse the claim needs: the
                     * status line's code, the header boundary,
                     * Content-Length vs the body byte count. */
                    {
                        int status = -1, clen = -1, ok = 0;
                        size_t hlen = 0, body = 0;
                        if (total > 12
                            && memcmp(rb, "HTTP/1.0 ", 9) == 0) {
                            status = (rb[9] - '0') * 100
                                + (rb[10] - '0') * 10
                                + (rb[11] - '0');
                        }
                        for (size_t i = 0; i + 4 <= total; i++) {
                            if (memcmp(rb + i, "\r\n\r\n", 4) == 0) {
                                hlen = i + 4;
                                break;
                            }
                        }
                        if (hlen) {
                            for (size_t i = 0; i + 16 <= hlen; i++) {
                                if (memcmp(rb + i, "Content-Length:",
                                           15) == 0) {
                                    size_t j = i + 15;
                                    clen = 0;
                                    while (j < hlen
                                           && rb[j] == ' ')
                                        j++;
                                    while (j < hlen
                                           && rb[j] >= '0'
                                           && rb[j] <= '9') {
                                        clen = clen * 10
                                            + (rb[j] - '0');
                                        j++;
                                    }
                                    break;
                                }
                            }
                            body = total - hlen;
                            ok = status == 200 && clen >= 0
                                && body == (size_t)clen;
                        }
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w24 status=%d "
                                 "clen=%d body=%zu eof=%d ok=%d\n",
                                 status, clen, body, eof, ok);
                        mark(line);
                        if (hlen && body) {
                            /* the served body verbatim, hex. */
                            char hx[220];
                            size_t o = 0;
                            size_t lim = body < 100 ? body : 100;
                            for (size_t k = 0; k < lim; k++)
                                o += snprintf(
                                    hx + o, sizeof hx - o,
                                    "%02x", rb[hlen + k]);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w24 rxd=%s\n", hx);
                            mark(line);
                        }
                    }
                }
                {
                    int crc = close(hs);
                    char tmp[96];
                    snprintf(tmp, sizeof tmp,
                             "veridian-ldd guest: w24 close "
                             "rc=%d\n", crc);
                    mark(tmp);
                }
            }
        }
        /* the post-session view -- /proc/net/tcp rows for both
         * connections while the timewait state still shows. */
        {
            int af = open("/proc/net/tcp", O_RDONLY);
            if (af >= 0) {
                char buf[2048];
                ssize_t r = read(af, buf, sizeof buf - 1);
                close(af);
                if (r > 0) {
                    buf[r] = 0;
                    mark("veridian-ldd guest: w24 tcpdump begin\n");
                    mark(buf);
                }
            }
        }
        mark("veridian-ldd guest: w24 done\n");
    }

    /* w24 (dns-udp): the real DNS query -> response -> parse
     * cycle over UDP :53 -- the first UDP e2e on this wire
     * (w19/w21 exercised only UDP *send* probes to :9, which no
     * arm answered). The guest composes a proper RFC 1035
     * message: 12-byte header (ID 0x2407, RD set, QDCOUNT 1)
     * + question (w24dns.test, QTYPE A, QCLASS IN); the wire's
     * nameserver echoes the ID + question and appends one A
     * answer; the guest verifies ID/QR/RCODE/ANCOUNT, skips the
     * question section, parses the first RR's RDATA as the
     * resolved address. */
    {
        int ds = socket(AF_INET, SOCK_DGRAM, 0);
        if (ds < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w24 dns sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            static const unsigned char qry[] = {
                0x24, 0x07,                 /* ID */
                0x01, 0x00,                 /* flags: RD */
                0x00, 0x01,                 /* QDCOUNT 1 */
                0x00, 0x00,                 /* ANCOUNT */
                0x00, 0x00,                 /* NSCOUNT */
                0x00, 0x00,                 /* ARCOUNT */
                0x06, 'w', '2', '4', 'd', 'n', 's',
                0x04, 't', 'e', 's', 't',
                0x00,
                0x00, 0x01,                 /* QTYPE A */
                0x00, 0x01,                 /* QCLASS IN */
            };
            struct sockaddr_in ns;
            ssize_t rc;
            int dfl = fcntl(ds, F_GETFL, 0);
            if (dfl >= 0)
                fcntl(ds, F_SETFL, dfl | O_NONBLOCK);
            memset(&ns, 0, sizeof ns);
            ns.sin_family = AF_INET;
            ns.sin_addr.s_addr = htonl(0x0a000202);
            ns.sin_port = htons(53);
            rc = sendto(ds, qry, sizeof qry, 0,
                        (const struct sockaddr *)&ns, sizeof ns);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w24 dns tx "
                     "name=w24dns.test id=0x2407 len=%u "
                     "rc=%zd errno=%d\n",
                     (unsigned)sizeof qry, rc,
                     rc < 0 ? errno : 0);
            mark(line);
            {
                /* the query's own wire bytes, hex -- the
                 * verbatim header+question evidence. */
                char hx[160];
                size_t o = 0;
                for (size_t k = 0; k < sizeof qry; k++)
                    o += snprintf(hx + o, sizeof hx - o, "%02x",
                                  qry[k]);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24 dns qry=%s\n",
                         hx);
                mark(line);
            }
            if (rc >= 0) {
                unsigned char rb[256];
                ssize_t rx = recv_wait(ds, rb, sizeof rb, 10000);
                if (rx < 0) {
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24 dns rx "
                             "rc=%zd\n", rx);
                    mark(line);
                } else {
                    /* rb is the DNS response message itself --
                     * a DGRAM recv strips IP+UDP. The header
                     * must echo our ID, set QR, carry RCODE 0
                     * and ANCOUNT >= 1. */
                    unsigned fl = 0, qd = 0, an = 0;
                    int ok = 0;
                    if (rx >= 12) {
                        fl = ((unsigned)rb[2] << 8) | rb[3];
                        qd = ((unsigned)rb[4] << 8) | rb[5];
                        an = ((unsigned)rb[6] << 8) | rb[7];
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24 dns rx "
                             "len=%zd id=0x%02x%02x flags=0x%04x "
                             "qd=%u an=%u\n",
                             rx, rx >= 1 ? rb[0] : 0,
                             rx >= 2 ? rb[1] : 0, fl, qd, an);
                    mark(line);
                    {
                        /* the response's verbatim message head,
                         * hex. */
                        char hx[200];
                        size_t o = 0;
                        size_t lim = (size_t)rx < 90
                            ? (size_t)rx : 90;
                        for (size_t k = 0; k < lim; k++)
                            o += snprintf(hx + o, sizeof hx - o,
                                          "%02x", rb[k]);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w24 dns "
                                 "rrh=%s\n", hx);
                        mark(line);
                    }
                    if (rx >= 12 && rb[0] == 0x24 && rb[1] == 0x07
                        && (fl & 0x8000) && (fl & 0xf) == 0
                        && an >= 1) {
                        /* skip the question section, then parse
                         * the first answer RR. */
                        size_t p = 12;
                        for (unsigned q = 0; q < qd; q++) {
                            long e = dns_name_end(rb, (size_t)rx,
                                                  p);
                            if (e < 0) {
                                p = (size_t)rx;
                                break;
                            }
                            p = (size_t)e + 4;
                        }
                        if (p + 10 <= (size_t)rx) {
                            long ne = dns_name_end(rb,
                                                   (size_t)rx, p);
                            if (ne >= 0) {
                                p = (size_t)ne;
                                if (p + 10 <= (size_t)rx) {
                                    unsigned ty =
                                        ((unsigned)rb[p] << 8)
                                        | rb[p + 1];
                                    unsigned cl =
                                        ((unsigned)rb[p + 2] << 8)
                                        | rb[p + 3];
                                    unsigned long ttl =
                                        ((unsigned long)rb[p + 4]
                                         << 24)
                                        | ((unsigned long)
                                           rb[p + 5] << 16)
                                        | ((unsigned long)
                                           rb[p + 6] << 8)
                                        | rb[p + 7];
                                    unsigned rl =
                                        ((unsigned)rb[p + 8] << 8)
                                        | rb[p + 9];
                                    p += 10;
                                    if (ty == 1 && cl == 1
                                        && rl == 4
                                        && p + 4 <= (size_t)rx) {
                                        snprintf(
                                            line, sizeof line,
                                            "veridian-ldd guest: "
                                            "w24 dns "
                                            "resolved=%u.%u.%u.%u "
                                            "ttl=%lu\n",
                                            rb[p], rb[p + 1],
                                            rb[p + 2], rb[p + 3],
                                            ttl);
                                        mark(line);
                                        ok = 1;
                                    }
                                }
                            }
                        }
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24 dns "
                             "done ok=%d\n", ok);
                    mark(line);
                }
            }
            close(ds);
        }
    }

    /* w24-multi-conn: the wire's two tracked sessions held
     * open AT ONCE. The serial blocks above ran :7 and :80
     * one-at-a-time to each one's close; here conn A (:7) and
     * conn B (:80) overlap for their whole lifetimes -- both
     * SYNs issued back-to-back before either handshake is
     * awaited, sends and drains interleaved while both are
     * established, and the closes ordered so each close path
     * runs inside the other's live window: A takes the
     * guest-initiated path (shutdown -> the peer's FIN|ACK ->
     * recv()==0) while B's response is still arriving, and B
     * takes the server-initiated path (the peer's FIN -> EOF
     * -> our own FIN) last -- so the peer's FINs arrive in the
     * opposite order to ours. Per-connection state is
     * asserted on both sides of the exchange: A's recv must
     * return the :7 reply verbatim (a cross-wired peer would
     * hand A B's HTTP bytes, and a seq/ack mixup would leave
     * A hanging), and B's must parse a real HTTP/1.0 200
     * whose Content-Length equals its body bytes. The
     * /proc/net/tcp dumps frame the run -- one table row per
     * served port while both sockets are open, then the
     * post-close rows. */
    {
        int as, bs, fl;
        int aerr = 0, berr = 0, pra, prb;
        socklen_t el = sizeof aerr;
        ssize_t rc;
        size_t bn = 0;
        static const char amsg[] = "veridian w24mc tcp a-data\n";
        static const char breq[] =
            "GET /w24 HTTP/1.0\r\nHost: veridian\r\n\r\n";
        static const char areply[] = "veridian w23 tcp reply\n";
        static unsigned char arb[256];
        static unsigned char brb[4096];

        as = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        bs = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        if (as < 0 || bs < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w24mc sock a=%d b=%d\n",
                     as, bs);
            mark(line);
        } else {
            struct sockaddr_in da, db;
            memset(&da, 0, sizeof da);
            da.sin_family = AF_INET;
            da.sin_port = htons(7);
            da.sin_addr.s_addr = htonl(0x0a000202);
            memset(&db, 0, sizeof db);
            db.sin_family = AF_INET;
            db.sin_port = htons(80);
            db.sin_addr.s_addr = htonl(0x0a000202);
            fl = fcntl(as, F_GETFL, 0);
            if (fl >= 0)
                fcntl(as, F_SETFL, fl | O_NONBLOCK);
            fl = fcntl(bs, F_GETFL, 0);
            if (fl >= 0)
                fcntl(bs, F_SETFL, fl | O_NONBLOCK);
            /* BOTH SYNs issued before either handshake is
             * awaited -- the wire stages both SYN-ACKs with the
             * two connections in flight together. */
            if (connect(as, (const struct sockaddr *)&da,
                        sizeof da)
                < 0)
                aerr = errno;
            if (connect(bs, (const struct sockaddr *)&db,
                        sizeof db)
                < 0)
                berr = errno;
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w24mc syn a-err=%d "
                     "b-err=%d\n", aerr, berr);
            mark(line);
            if (aerr == EINPROGRESS)
                aerr = 0;
            if (berr == EINPROGRESS)
                berr = 0;
            /* Both handshakes awaited while both are in
             * flight. */
            pra = wait_fd(as, POLLOUT, 30000);
            if (getsockopt(as, SOL_SOCKET, SO_ERROR,
                           &aerr, &el) < 0)
                aerr = errno;
            prb = wait_fd(bs, POLLOUT, 30000);
            if (getsockopt(bs, SOL_SOCKET, SO_ERROR,
                           &berr, &el) < 0)
                berr = errno;
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w24mc both-open "
                     "a_pr=%d a_err=%d b_pr=%d b_err=%d\n",
                     pra, aerr, prb, berr);
            mark(line);
            if (pra > 0 && aerr == 0 && prb > 0 && berr == 0) {
                mark("veridian-ldd guest: w24mc both-open=1\n");
                /* /proc/net/tcp while BOTH sessions are live --
                 * the guest-side concurrency proof: one table
                 * row per served port inside the same dump. */
                {
                    int af = open("/proc/net/tcp", O_RDONLY);
                    if (af >= 0) {
                        char buf[2048];
                        ssize_t r = read(af, buf, sizeof buf - 1);
                        close(af);
                        if (r > 0) {
                            buf[r] = 0;
                            mark("veridian-ldd guest: w24mc "
                                 "tcpdump-both-open begin\n");
                            mark(buf);
                        }
                    }
                }
                /* Interleaved sends: A's data then B's request,
                 * each inside the other's established window. */
                rc = send(as, amsg, sizeof amsg - 1, 0);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24mc a send "
                         "rc=%zd errno=%d\n",
                         rc, rc < 0 ? errno : 0);
                mark(line);
                rc = send(bs, breq, sizeof breq - 1, 0);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24mc b send "
                         "rc=%zd errno=%d\n",
                         rc, rc < 0 ? errno : 0);
                mark(line);
                /* A's echo reply drains first -- it must be the
                 * :7 reply verbatim. A cross-wired peer would
                 * hand A B's HTTP bytes; a seq mixup would
                 * leave A hanging on the deadline. */
                rc = recv_wait(as, arb, sizeof arb, 10000);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24mc a recv "
                         "rc=%zd errno=%d\n",
                         rc, rc < 0 ? errno : 0);
                mark(line);
                if (rc > 0) {
                    char hx[220];
                    size_t o = 0;
                    int lim = rc < 100 ? (int)rc : 100;
                    int ok;
                    for (int k = 0; k < lim; k++)
                        o += snprintf(hx + o, sizeof hx - o,
                                      "%02x", arb[k]);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24mc a "
                             "rxd=%s\n", hx);
                    mark(line);
                    ok = (size_t)rc == sizeof areply - 1
                        && memcmp(arb, areply,
                                  sizeof areply - 1) == 0;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24mc a "
                             "reply-ok=%d\n", ok);
                    mark(line);
                }
                /* A closes FIRST while B is still mid-response
                 * -- the guest-initiated close path exercised
                 * inside B's live window. */
                rc = shutdown(as, SHUT_WR);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24mc a shutw "
                         "rc=%zd errno=%d\n",
                         rc, rc < 0 ? errno : 0);
                mark(line);
                /* B's response drains to the peer's FIN -- the
                 * server-initiated close path, same parse as
                 * the serial fetch. */
                {
                    int eof = 0;
                    int status = -1, clen = -1, ok = 0;
                    size_t hlen = 0, body = 0;
                    for (;;) {
                        rc = recv_wait(bs, brb + bn,
                                       sizeof brb - bn, 15000);
                        if (rc == 0) {
                            eof = 1;
                            break;
                        }
                        if (rc < 0) {
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w24mc "
                                     "b recv errno=%d\n",
                                     rc == -2 ? 0 : errno);
                            mark(line);
                            break;
                        }
                        bn += (size_t)rc;
                        if (bn == sizeof brb)
                            break;
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24mc b rx "
                             "total=%zu eof=%d\n", bn, eof);
                    mark(line);
                    if (bn > 12
                        && memcmp(brb, "HTTP/1.0 ", 9) == 0) {
                        status = (brb[9] - '0') * 100
                            + (brb[10] - '0') * 10
                            + (brb[11] - '0');
                    }
                    for (size_t i = 0; i + 4 <= bn; i++) {
                        if (memcmp(brb + i, "\r\n\r\n", 4) == 0) {
                            hlen = i + 4;
                            break;
                        }
                    }
                    if (hlen) {
                        for (size_t i = 0; i + 16 <= hlen; i++) {
                            if (memcmp(brb + i, "Content-Length:",
                                       15) == 0) {
                                size_t j = i + 15;
                                clen = 0;
                                while (j < hlen && brb[j] == ' ')
                                    j++;
                                while (j < hlen && brb[j] >= '0'
                                       && brb[j] <= '9') {
                                    clen = clen * 10
                                        + (brb[j] - '0');
                                    j++;
                                }
                                break;
                            }
                        }
                        body = bn - hlen;
                        ok = status == 200 && clen >= 0
                            && body == (size_t)clen;
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w24mc b "
                             "status=%d clen=%d body=%zu "
                             "eof=%d ok=%d\n",
                             status, clen, body, eof, ok);
                    mark(line);
                    if (hlen && body) {
                        char hx[220];
                        size_t o = 0;
                        size_t lim = body < 100 ? body : 100;
                        for (size_t k = 0; k < lim; k++)
                            o += snprintf(
                                hx + o, sizeof hx - o,
                                "%02x", brb[hlen + k]);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w24mc b "
                                 "rxd=%s\n", hx);
                        mark(line);
                    }
                }
                /* B is drained; A's own peer FIN|ACK must still
                 * land on A's session -- the last cross-talk
                 * check: recv()==0, never B's bytes. */
                rc = recv_wait(as, arb, sizeof arb, 10000);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w24mc a eof "
                         "rc=%zd errno=%d\n",
                         rc, rc < 0 ? errno : 0);
                mark(line);
                /* Close order: B first -- its guest FIN answers
                 * the server's close inside A's last_ack
                 * window; A's final close then ACKs the peer's
                 * FIN. */
                {
                    int crc = close(bs);
                    char tmp[96];
                    snprintf(tmp, sizeof tmp,
                             "veridian-ldd guest: w24mc b close "
                             "rc=%d\n", crc);
                    mark(tmp);
                }
                {
                    int crc = close(as);
                    char tmp[96];
                    snprintf(tmp, sizeof tmp,
                             "veridian-ldd guest: w24mc a close "
                             "rc=%d\n", crc);
                    mark(tmp);
                }
                /* Post-close view: both sessions' lingering
                 * rows in one table. */
                {
                    int af = open("/proc/net/tcp", O_RDONLY);
                    if (af >= 0) {
                        char buf[2048];
                        ssize_t r = read(af, buf, sizeof buf - 1);
                        close(af);
                        if (r > 0) {
                            buf[r] = 0;
                            mark("veridian-ldd guest: w24mc "
                                 "tcpdump-post begin\n");
                            mark(buf);
                        }
                    }
                }
            } else {
                if (as >= 0)
                    close(as);
                if (bs >= 0)
                    close(bs);
            }
        }
        mark("veridian-ldd guest: w24mc done\n");
    }

    /* w25 (tcp-bulk): the first sustained multi-segment stream
     * through the guest's own TCP stack -- a third :80 session
     * whose GET pulls a 10 KiB body the wire serves across
     * dozens of seq-chained segments (the 8-packet tx queue can
     * never burst it, so the guest's ACKs pace the whole
     * stream). The guest reads to the peer's FIN, re-derives
     * every byte through the wire's own fill formula, folds
     * the body with the same FNV-1a the wire folds its served
     * ledger with, and checks the stack's own SNMP counters
     * for retransmits/out-of-order events. */
    {
        int ws = socket(AF_INET, SOCK_STREAM, 0);
        char line[192];
        if (ws < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25b sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            static const char req[] =
                "GET /w25 HTTP/1.0\r\nHost: veridian\r\n\r\n";
            struct sockaddr_in dst;
            static unsigned char rb[16384];
            ssize_t rc;
            int fl, err = 0, pr;
            socklen_t el = sizeof err;
            memset(&dst, 0, sizeof dst);
            dst.sin_family = AF_INET;
            dst.sin_port = htons(80);
            dst.sin_addr.s_addr = htonl(0x0a000202);
            fl = fcntl(ws, F_GETFL, 0);
            if (fl >= 0)
                fcntl(ws, F_SETFL, fl | O_NONBLOCK);
            if (connect(ws, (const struct sockaddr *)&dst,
                        sizeof dst)
                < 0 && errno != EINPROGRESS) {
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25b connect "
                         "errno=%d\n", errno);
                mark(line);
            } else {
                pr = wait_fd(ws, POLLOUT, 30000);
                if (getsockopt(ws, SOL_SOCKET, SO_ERROR,
                               &err, &el) < 0)
                    err = errno;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25b connect "
                         "pr=%d err=%d\n", pr, err);
                mark(line);
                if (pr > 0 && err == 0) {
                    /* Established -- send the request, then
                     * read to the wire's FIN. The body is
                     * 10240 bytes served as dozens of staged
                     * segments; every recv re-arms the window
                     * the wire's pump keys its next batch on. */
                    int eof = 0;
                    size_t total = 0;
                    rc = send(ws, req, sizeof req - 1, 0);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25b send "
                             "rc=%zd errno=%d\n",
                             rc, rc < 0 ? errno : 0);
                    mark(line);
                    for (;;) {
                        rc = recv_wait(ws, rb + total,
                                       sizeof rb - total, 30000);
                        if (rc == 0) {
                            eof = 1;
                            break;
                        }
                        if (rc < 0) {
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25b "
                                     "recv errno=%d\n",
                                     rc == -2 ? 0 : errno);
                            mark(line);
                            break;
                        }
                        total += (size_t)rc;
                        if (total == sizeof rb)
                            break;
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25b rx "
                             "total=%zu eof=%d\n",
                             total, eof);
                    mark(line);
                    /* Same minimal parse as w24: status code,
                     * header boundary, Content-Length vs the
                     * delivered body -- then the lane's own
                     * claim: every byte re-derived through the
                     * wire's fill formula and the whole body
                     * folded, so a swapped/duplicated/missing
                     * segment can never pass as a count. */
                    {
                        int status = -1, clen = -1, ok = 0;
                        size_t hlen = 0, body = 0, bad = 0;
                        unsigned long sum = 0xcbf29ce484222325UL;
                        if (total > 12
                            && memcmp(rb, "HTTP/1.0 ", 9) == 0) {
                            status = (rb[9] - '0') * 100
                                + (rb[10] - '0') * 10
                                + (rb[11] - '0');
                        }
                        for (size_t i = 0; i + 4 <= total; i++) {
                            if (memcmp(rb + i, "\r\n\r\n", 4) == 0) {
                                hlen = i + 4;
                                break;
                            }
                        }
                        if (hlen) {
                            for (size_t i = 0; i + 16 <= hlen; i++) {
                                if (memcmp(rb + i, "Content-Length:",
                                           15) == 0) {
                                    size_t j = i + 15;
                                    clen = 0;
                                    while (j < hlen
                                           && rb[j] == ' ')
                                        j++;
                                    while (j < hlen
                                           && rb[j] >= '0'
                                           && rb[j] <= '9') {
                                        clen = clen * 10
                                            + (rb[j] - '0');
                                        j++;
                                    }
                                    break;
                                }
                            }
                            body = total - hlen;
                            for (size_t k = 0; k < body; k++) {
                                if (rb[hlen + k]
                                    != w25_bulk_byte(k))
                                    bad++;
                                sum = (sum ^ rb[hlen + k])
                                    * 0x100000001b3UL;
                            }
                            ok = status == 200 && clen == 10240
                                && body == 10240 && bad == 0
                                && eof == 1;
                        }
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25b "
                                 "status=%d clen=%d body=%zu "
                                 "eof=%d ok=%d\n",
                                 status, clen, body, eof, ok);
                        mark(line);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25b "
                                 "verify bad=%zu sum=0x%lx\n",
                                 bad, sum);
                        mark(line);
                        /* The guest stack's own counters as
                         * the second ledger: RetransSegs and
                         * TCPOFOQueue over the whole run (the
                         * wire's in-order chain must keep both
                         * at zero). */
                        {
                            long rt = proc_col_val(
                                "/proc/net/snmp", "Tcp",
                                "RetransSegs");
                            long ofo = proc_col_val(
                                "/proc/net/netstat", "TcpExt",
                                "TCPOFOQueue");
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25b "
                                     "snmp retrans=%ld ofo=%ld\n",
                                     rt, ofo);
                            mark(line);
                        }
                    }
                }
                {
                    int crc = close(ws);
                    char tmp[96];
                    snprintf(tmp, sizeof tmp,
                             "veridian-ldd guest: w25b close "
                             "rc=%d\n", crc);
                    mark(tmp);
                }
            }
        }
        mark("veridian-ldd guest: w25b done\n");
    }

    /* w25tl (tcp-listen): the first INBOUND session -- the
     * guest as SERVER. socket()+bind()+listen() on :8025,
     * then a UDP knock to the wire's rendezvous port
     * (10.0.2.2:9425, payload "W25TL" + the bound port BE16)
     * announces the listener; the wire's SYNTHESIZED peer
     * dials the session on observation, so the causal order
     * is the guest's own -- bind+listen strictly before the
     * SYN arrives. The guest stack's real syn-recv /
     * accept-queue path runs the handshake; accept() returns
     * the child fd; the request arrives; the response leaves;
     * close(). /proc/net/tcp mid-session (the 0A LISTEN row +
     * the child's 01 ESTABLISHED row) and Tcp PassiveOpens
     * over the block are the guest stack's own ledger. */
    {
        char line[224];
        long po0 = proc_col_val("/proc/net/snmp", "Tcp",
                                "PassiveOpens");
        int ls = socket(AF_INET, SOCK_STREAM, 0);
        if (ls < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25tl sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            struct sockaddr_in me;
            int rc = 0;
            memset(&me, 0, sizeof me);
            me.sin_family = AF_INET;
            me.sin_port = htons(8025);
            me.sin_addr.s_addr = htonl(INADDR_ANY);
            rc = bind(ls, (struct sockaddr *)&me, sizeof me);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25tl bind rc=%d "
                     "errno=%d\n", rc, rc < 0 ? errno : 0);
            mark(line);
            if (rc == 0) {
                rc = listen(ls, 4);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25tl listen "
                         "rc=%d\n", rc);
                mark(line);
            }
            if (rc == 0) {
                /* Nonblocking accept -- the same yield-spin
                 * doctrine as every timed wait in this file
                 * (kernel timed waits park forever under the
                 * tickless guest). */
                int fl = fcntl(ls, F_GETFL, 0);
                if (fl >= 0)
                    fcntl(ls, F_SETFL, fl | O_NONBLOCK);
                /* The rendezvous knock -- the listen
                 * announcement the wire observes; its peer
                 * dials the inbound session on this frame,
                 * never by time. */
                {
                    int ks = socket(AF_INET, SOCK_DGRAM, 0);
                    if (ks < 0) {
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25tl "
                                 "ksock errno=%d\n", errno);
                        mark(line);
                    } else {
                        unsigned char knock[7] = {
                            'W', '2', '5', 'T', 'L',
                            (unsigned char)(8025 >> 8),
                            (unsigned char)(8025 & 0xff)
                        };
                        struct sockaddr_in gw;
                        ssize_t sr;
                        memset(&gw, 0, sizeof gw);
                        gw.sin_family = AF_INET;
                        gw.sin_port = htons(9425);
                        gw.sin_addr.s_addr = htonl(0x0a000202);
                        sr = sendto(ks, knock, sizeof knock, 0,
                                    (struct sockaddr *)&gw,
                                    sizeof gw);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25tl "
                                 "knock rc=%zd errno=%d\n",
                                 sr, sr < 0 ? errno : 0);
                        mark(line);
                        close(ks);
                    }
                }
                /* Accept: yield-spin until the wire's SYN lands
                 * the child socket on the accept queue. */
                {
                    int afd = -1, aerr = 0;
                    long long end = mono_ms() + 30000;
                    struct sockaddr_in peer;
                    socklen_t pl = sizeof peer;
                    for (;;) {
                        memset(&peer, 0, sizeof peer);
                        pl = sizeof peer;
                        afd = accept(ls, (struct sockaddr *)&peer,
                                     &pl);
                        if (afd >= 0)
                            break;
                        aerr = errno;
                        if (aerr != EAGAIN && aerr != EWOULDBLOCK)
                            break;
                        if (mono_ms() >= end) {
                            aerr = -1;
                            break;
                        }
                        spin_step();
                    }
                    {
                        unsigned ip0 = 0, ip1 = 0, ip2 = 0,
                                 ip3 = 0;
                        unsigned pport = 0;
                        if (afd >= 0) {
                            const unsigned char *pb =
                                (const unsigned char *)
                                    &peer.sin_addr.s_addr;
                            ip0 = pb[0];
                            ip1 = pb[1];
                            ip2 = pb[2];
                            ip3 = pb[3];
                            pport = ntohs(peer.sin_port);
                        }
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25tl "
                                 "accept fd=%d err=%d "
                                 "peer=%u.%u.%u.%u:%u\n",
                                 afd, afd < 0 ? aerr : 0,
                                 ip0, ip1, ip2, ip3, pport);
                        mark(line);
                    }
                    if (afd >= 0) {
                        /* The guest stack's own mid-session
                         * ledger: /proc/net/tcp's 0A LISTEN row
                         * for the bound socket and the child's
                         * 01 ESTABLISHED row -- the syn-recv +
                         * accept-queue path made legible. */
                        {
                            int tf = open("/proc/net/tcp",
                                          O_RDONLY);
                            if (tf >= 0) {
                                char tb[2048];
                                ssize_t tr =
                                    read(tf, tb, sizeof tb - 1);
                                close(tf);
                                if (tr > 0) {
                                    tb[tr] = 0;
                                    mark("veridian-ldd guest: "
                                         "w25tl tcpdump begin\n");
                                    mark(tb);
                                }
                            }
                        }
                        {
                            int fl2 = fcntl(afd, F_GETFL, 0);
                            if (fl2 >= 0)
                                fcntl(afd, F_SETFL,
                                      fl2 | O_NONBLOCK);
                        }
                        /* The request in. */
                        {
                            unsigned char rb[512];
                            ssize_t rcv = recv_wait(
                                afd, rb, sizeof rb - 1, 30000);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25tl "
                                     "recv rc=%zd errno=%d\n",
                                     rcv,
                                     rcv < 0 ? (rcv == -2
                                                ? 0 : errno)
                                             : 0);
                            mark(line);
                            if (rcv > 0) {
                                rb[rcv] = 0;
                                {
                                    /* Byte-exact over the full
                                     * 39-byte request -- the same
                                     * strictness the wire's rok
                                     * verdict holds on the
                                     * response direction. */
                                    int ok =
                                        rcv == 39
                                        && memcmp(rb,
                                                  "GET /w25tl HTTP/1.0\r\n"
                                                  "Host: veridian\r\n"
                                                  "\r\n",
                                                  39) == 0;
                                    snprintf(line, sizeof line,
                                             "veridian-ldd guest: "
                                             "w25tl req ok=%d "
                                             "n=%zd\n", ok, rcv);
                                    mark(line);
                                }
                            }
                        }
                        /* The response out -- the wire's rok
                         * ledger is the byte-exact verdict on
                         * these bytes. */
                        {
                            static const char resp[] =
                                "veridian w25tl listen reply\n";
                            ssize_t sr = send(afd, resp,
                                              sizeof resp - 1, 0);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25tl "
                                     "send rc=%zd errno=%d\n",
                                     sr, sr < 0 ? errno : 0);
                            mark(line);
                        }
                        {
                            int crc = close(afd);
                            snprintf(line, sizeof line,
                                     "veridian-ldd guest: w25tl "
                                     "close rc=%d\n", crc);
                            mark(line);
                        }
                    }
                }
                {
                    int crc = close(ls);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25tl lclose "
                             "rc=%d\n", crc);
                    mark(line);
                }
                /* The guest stack's own counters: Tcp
                 * PassiveOpens counts every completed inbound
                 * handshake -- the delta across this block is
                 * the accept path's own proof. */
                {
                    long po1 = proc_col_val("/proc/net/snmp",
                                            "Tcp", "PassiveOpens");
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25tl snmp "
                             "passive=%ld\n", po1);
                    mark(line);
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25tl "
                             "passive-delta=%ld\n",
                             po0 < 0 || po1 < 0 ? -1
                                                : po1 - po0);
                    mark(line);
                }
            }
        }
        mark("veridian-ldd guest: w25tl done\n");
    }

    /* w25ud (udp-datagram): the FIRST UDP datagram exchange --
     * SOCK_DGRAM sendto() to the wire's synthesized datagram
     * peer 10.0.2.2:9525 carrying `W25UDQ` + a lane nonce BE32
     * (10 bytes). The wire validates the request's UDP checksum
     * and answers with `W25UD-REPLY` + the nonce echoed (15
     * bytes), its own checksum computed AND verify-folded
     * before the reply stages; the guest's UDP stack only
     * delivers a clean-checksum datagram to recvfrom(), so the
     * returned datagram IS the inbound checksum verification --
     * checksum-verified both ways. recvfrom() reports the peer
     * tuple, and Udp InDatagrams/OutDatagrams over the block is
     * the guest stack's own ledger of the exchange. */
    {
        char line[224];
        long uin0 = proc_col_val("/proc/net/snmp", "Udp",
                                 "InDatagrams");
        long uout0 = proc_col_val("/proc/net/snmp", "Udp",
                                  "OutDatagrams");
        int us = socket(AF_INET, SOCK_DGRAM, 0);
        if (us < 0) {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25ud sock errno=%d\n",
                     errno);
            mark(line);
        } else {
            static const unsigned char req[10] = {
                'W', '2', '5', 'U', 'D', 'Q',
                0x25, 0xda, 0x1e, 0x05 /* the lane nonce */
            };
            struct sockaddr_in gw;
            ssize_t sr;
            int dfl = fcntl(us, F_GETFL, 0);
            if (dfl >= 0)
                fcntl(us, F_SETFL, dfl | O_NONBLOCK);
            memset(&gw, 0, sizeof gw);
            gw.sin_family = AF_INET;
            gw.sin_addr.s_addr = htonl(0x0a000202);
            gw.sin_port = htons(9525);
            sr = sendto(us, req, sizeof req, 0,
                        (const struct sockaddr *)&gw, sizeof gw);
            {
                /* The guest stack's chosen ephemeral port --
                 * the wire's `sport=` census names the same
                 * endpoint. */
                struct sockaddr_in me;
                socklen_t ml = sizeof me;
                unsigned lp = 0;
                /* Every tx field is measured, never a
                 * compile-time literal: `nonce` is extracted
                 * from the request's own bytes (req[6..10]
                 * BE32) and `len` is the sendto() result --
                 * a short or failed send prints a different
                 * number. */
                unsigned rn = ((unsigned)req[6] << 24)
                            | ((unsigned)req[7] << 16)
                            | ((unsigned)req[8] << 8)
                            | (unsigned)req[9];
                memset(&me, 0, sizeof me);
                if (getsockname(us, (struct sockaddr *)&me,
                                &ml) == 0)
                    lp = ntohs(me.sin_port);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25ud tx "
                         "nonce=0x%08x len=%zd lport=%u "
                         "rc=%zd errno=%d\n",
                         rn, sr, lp, sr,
                         sr < 0 ? errno : 0);
                mark(line);
            }
            {
                /* the request's own wire payload, hex. */
                char hx[64];
                size_t o = 0;
                for (size_t k = 0; k < sizeof req; k++)
                    o += snprintf(hx + o, sizeof hx - o, "%02x",
                                  req[k]);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25ud req=%s\n",
                         hx);
                mark(line);
            }
            if (sr >= 0) {
                unsigned char rb[256];
                struct sockaddr_in from;
                socklen_t flen = sizeof from;
                ssize_t rx = recvfrom_wait(us, rb, sizeof rb,
                                           10000, &from, &flen);
                if (rx < 0) {
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25ud rx "
                             "rc=%zd\n", rx);
                    mark(line);
                } else {
                    /* rb is the datagram's payload -- a DGRAM
                     * recvfrom strips IP+UDP (and the guest's
                     * stack already dropped a bad checksum).
                     * `from` reports the peer tuple. */
                    const unsigned char *pb =
                        (const unsigned char *)
                            &from.sin_addr.s_addr;
                    unsigned pport = ntohs(from.sin_port);
                    int pok = pb[0] == 10 && pb[1] == 0
                              && pb[2] == 2 && pb[3] == 2
                              && pport == 9525;
                    int ok = rx == 15
                             && !memcmp(rb, "W25UD-REPLY", 11)
                             && !memcmp(rb + 11, req + 6, 4)
                             && pok;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25ud rx "
                             "len=%zd peer=%u.%u.%u.%u:%u\n",
                             rx, pb[0], pb[1], pb[2], pb[3],
                             pport);
                    mark(line);
                    {
                        /* the reply's verbatim payload, hex. */
                        char hx[80];
                        size_t o = 0;
                        size_t lim = (size_t)rx < 24
                            ? (size_t)rx : 24;
                        for (size_t k = 0; k < lim; k++)
                            o += snprintf(hx + o, sizeof hx - o,
                                          "%02x", rb[k]);
                        snprintf(line, sizeof line,
                                 "veridian-ldd guest: w25ud "
                                 "ans=%s\n", hx);
                        mark(line);
                    }
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w25ud "
                             "ans ok=%d peerok=%d\n", ok, pok);
                    mark(line);
                }
            }
            /* The guest stack's own mid-exchange ledger: the
             * /proc/net/udp row for this still-open socket
             * (local 0.0.0.0:lport, rem 0.0.0.0:0). */
            {
                int uf = open("/proc/net/udp", O_RDONLY);
                if (uf >= 0) {
                    char ub[2048];
                    ssize_t ur = read(uf, ub, sizeof ub - 1);
                    close(uf);
                    if (ur > 0) {
                        ub[ur] = 0;
                        mark("veridian-ldd guest: w25ud "
                             "udpdump begin\n");
                        mark(ub);
                    }
                }
            }
            {
                int crc = close(us);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25ud close "
                         "rc=%d\n", crc);
                mark(line);
            }
            /* Udp InDatagrams/OutDatagrams across the block --
             * the guest stack's own counters for the request
             * out and the checksum-clean reply in. */
            {
                long uin1 = proc_col_val("/proc/net/snmp",
                                         "Udp", "InDatagrams");
                long uout1 = proc_col_val("/proc/net/snmp",
                                          "Udp", "OutDatagrams");
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25ud snmp "
                         "in=%ld out=%ld\n", uin1, uout1);
                mark(line);
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25ud "
                         "udp-delta in=%ld out=%ld\n",
                         uin0 < 0 || uin1 < 0 ? -1 : uin1 - uin0,
                         uout0 < 0 || uout1 < 0 ? -1
                                              : uout1 - uout0);
                mark(line);
            }
        }
        mark("veridian-ldd guest: w25ud done\n");
    }

    mark("veridian-ldd guest: w19 netinit park\n");
park:
    /* init must not exit -- park so the leg's user-exit stream
     * keeps flowing (halt exits, console traffic, the timed
     * teardown census). */
    for (;;)
        pause();
}
