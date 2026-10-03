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
 *      so the transmitq carries real who-has frames; the scripted
 *      wire's ARP reply (52:55:0a:00:02:02 -> LEG_MAC) completes
 *      the exchange and a data datagram follows it.
 *   5. dump /proc/net/arp, then park -- init must not exit.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <errno.h>
#include <fcntl.h>
#include <net/if.h>
#include <netinet/in.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/socket.h>
#include <unistd.h>
#include <dirent.h>
#include <stdlib.h>
#include <sys/klog.h>

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * UART model even when the guest's console plumbing is down. */
static void com1_raw(const char *msg)
{
#if defined(__x86_64__) || defined(__i386__)
    if (ioperm(0x3f8, 8, 1) != 0)
        return;
    for (const char *p = msg; *p; p++) {
        int spin = 100000;
        while ((inb(0x3f8 + 5) & 0x20) == 0 && --spin)
            ;
        outb((unsigned char)*p, 0x3f8);
    }
    ioperm(0x3f8, 8, 0);
#else
    (void)msg;
#endif
}

/* One marker to /dev/console and to COM1 -- the leg's serial log
 * sees the line through the UART model either way. */
static void mark(const char *msg)
{
    int fd = open("/dev/console", O_WRONLY | O_NOCTTY);
    if (fd >= 0) {
        size_t n = strlen(msg);
        if (write(fd, msg, n) < 0)
            { /* console gone is not a verdict */ }
        close(fd);
    }
    com1_raw(msg);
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
                            if (strstr(p, "virtio") ||
                                strstr(p, "virtnet") ||
                                strstr(p, "pci 0000:00") ||
                                strstr(p, "PCI: ") ||
                                strstr(p, "BAR") ||
                                strstr(p, "assign") ||
                                strstr(p, "reserve") ||
                                strstr(p, "probe defer") ||
                                strstr(p, "deferred") ||
                                strstr(p, "enable device") ||
                                strstr(p, "iommu")) {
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

    /* virtnet binds during boot; poll the index until it exists. */
    memset(&ifr, 0, sizeof ifr);
    strcpy(ifr.ifr_name, "eth0");
    for (tries = 0; tries < 100; tries++) {
        if (ioctl(sock, SIOCGIFINDEX, &ifr) == 0) {
            ifindex = ifr.ifr_ifindex;
            break;
        }
        usleep(100000);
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

    /* Force TX: three datagrams to the staged gateway address.
     * Each unresolved send queues behind ARP -- the who-has frames
     * are the transmitq's real traffic, and the wire's ARP reply
     * completes the exchange so data frames follow. */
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
        usleep(500000);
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

    mark("veridian-ldd guest: w19 netinit park\n");
park:
    /* init must not exit -- park so the leg's user-exit stream
     * keeps flowing (halt exits, console traffic, the timed
     * teardown census). */
    for (;;)
        pause();
}
