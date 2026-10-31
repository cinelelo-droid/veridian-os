/*
 * w22-con-init -- the w22-virtio-console lane's guest init. Runs as
 * /init inside the w22 initramfs under the Veridian VMX hypervisor.
 * The lane's byte exchange is the virtio-console pair: the leg stages
 * the RX marker on receiveq (push_rx at construction) and the guest's
 * TX marker lands on the transmitq, drained to the host-side
 * `[VMM][hvc0]` sink -- the W12Wire/W15_RX_FRAME contract on a new
 * device class (transitional pci id 0x1003, virtio device 3).
 *
 * Every step is a marker line on /dev/console + a raw COM1 mirror --
 * the carrier's serial log pairs the guest's view with the leg's own
 * exit-side lines verbatim (the hvc0 path being tested is ALSO the
 * kernel's third console; cmdline still leads with ttyS0, so console
 * writes reach the UART regardless of hvc0 state):
 *
 *   1. mount the kernel filesystems (devtmpfs auto-mounts too).
 *   2. diag the virtio bus roster + the console pci fn's driver link
 *      (the w19-diag shape -- names stall vs bind verbatim).
 *   3. wait for /dev/hvc0 -- hvc_poll binds once the driver's
 *      FEATURES_OK+DRIVER_OK handshake completes.
 *   4. read the staged RX marker off hvc0 (bounded poll).
 *   5. write the guest TX marker to hvc0.
 *   6. park -- init must not exit.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/io.h>
#include <sys/klog.h>
#include <sys/mount.h>
#include <unistd.h>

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

/* One marker to /dev/console and to COM1 -- COM1 goes FIRST and the
 * console write is O_NONBLOCK (the w20 wedge lesson: a wedged
 * console/tty path must not starve the markers). */
static void mark(const char *msg)
{
    com1_raw(msg);
    int fd = open("/dev/console", O_WRONLY | O_NOCTTY | O_NONBLOCK);
    if (fd >= 0) {
        size_t n = strlen(msg);
        if (write(fd, msg, n) < 0)
            { /* console gone is not a verdict */ }
        close(fd);
    }
}

int main(void)
{
    char line[256];
    int hvc = -1, tries;

    mark("veridian-ldd guest: w22 coninit begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    snprintf(line, sizeof line,
             "veridian-ldd guest: w22 coninit mounts=%d\n", m_e);
    mark(line);

    /* w22 diag: the guest's own answer to "did virtio-pci bind" --
     * the virtio bus roster + per-device status byte, and the
     * console pci function (00:05.0)'s driver link. All sysfs --
     * immune to the leg's feed gate, so the stall-vs-bind split is
     * named verbatim on the wire. */
    {
        char buf[2048];
        ssize_t r;
        mark("veridian-ldd guest: w22 diag sysfs begin\n");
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
                         "veridian-ldd guest: w22 diag virtio%d status=%s",
                         i, buf);
                mark(line);
            }
        }
        /* The console pci fn's bound driver (virtio-pci when the
         * probe reached it, none when the enumerate never offered). */
        {
            char link[256];
            ssize_t l = readlink("/sys/bus/pci/devices/0000:00:05.0/driver",
                                 link, sizeof link - 1);
            if (l > 0) {
                link[l] = 0;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w22 diag pci5 driver=%s\n",
                         link);
                mark(line);
            } else {
                mark("veridian-ldd guest: w22 diag pci5 driver=none\n");
            }
            int f = open("/sys/bus/pci/devices/0000:00:05.0/enable", O_RDONLY);
            if (f >= 0) {
                r = read(f, buf, sizeof buf - 1);
                close(f);
                if (r > 0) {
                    buf[r] = 0;
                    snprintf(line, sizeof line,
                             "veridian-ldd guest: w22 diag pci5 enable=%s",
                             buf);
                    mark(line);
                }
            }
        }
        /* The kernel ring buffer names whatever the probe did --
         * virtio/hvc/pci lines only (the w20 lesson: match THIS line,
         * never the tail-scan). */
        {
            int ksize = klogctl(10, NULL, 0);
            if (ksize > 0) {
                char *kbuf = malloc(ksize + 1);
                if (kbuf) {
                    int got = klogctl(3, kbuf, ksize);
                    kbuf[got > 0 ? got : 0] = 0;
                    mark("veridian-ldd guest: w22 dmesg begin\n");
                    char *p = kbuf;
                    while (*p) {
                        char *nl = strchr(p, '\n');
                        int len = nl ? nl - p : (int)strlen(p);
                        if (len > 150)
                            len = 150;
                        char tmp[160];
                        memcpy(tmp, p, len);
                        tmp[len] = 0;
                        if (strstr(tmp, "virtio") ||
                            strstr(tmp, "hvc") ||
                            strstr(tmp, "pci 0000:00") ||
                            strstr(tmp, "PCI: ") ||
                            strstr(tmp, "console") ||
                            strstr(tmp, "probe defer") ||
                            strstr(tmp, "deferred")) {
                            memcpy(line, "veridian-ldd guest: |", 20);
                            memcpy(line + 20, p, len);
                            line[20 + len] = '\n';
                            line[21 + len] = 0;
                            mark(line);
                        }
                        if (!nl)
                            break;
                        p = nl + 1;
                    }
                    mark("veridian-ldd guest: w22 dmesg end\n");
                    free(kbuf);
                }
            }
        }
    }

    /* /dev/hvc0 exists once virtio_console bound the port -- devtmpfs
     * creates the node at device add. 60 s covers the nested-guest
     * probe pace the w20 run observed (~33 s) with 3x headroom; the
     * fail line names the tries spent. */
    for (tries = 0; tries < 600; tries++) {
        hvc = open("/dev/hvc0", O_RDWR | O_NOCTTY | O_NONBLOCK);
        if (hvc >= 0)
            break;
        usleep(100000);
    }
    if (hvc < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 coninit fail hvc0-open tries=%d errno=%d\n",
                 tries, errno);
        mark(line);
        goto park;
    }
    mark("veridian-ldd guest: w22 coninit hvc0 open\n");

    /* The staged RX marker -- the leg pushed it on receiveq at
     * construction; the first IN interrupt + descriptor chain lands
     * it in the port buffer. Bounded poll; the marker line echoes
     * verbatim for the wire. */
    {
        char rb[128];
        int got = 0;
        for (tries = 0; tries < 300 && got <= 0; tries++) {
            ssize_t r = read(hvc, rb, sizeof rb - 1);
            if (r > 0) {
                rb[r] = 0;
                got = (int)r;
                break;
            }
            usleep(100000);
        }
        if (got > 0) {
            char esc[160];
            int n = 0;
            for (int i = 0; i < got && n < (int)sizeof esc - 4; i++) {
                unsigned char c = (unsigned char)rb[i];
                if (c >= 0x20 && c < 0x7f)
                    esc[n++] = (char)c;
                else
                    n += snprintf(esc + n, sizeof esc - n, "\\x%02x", c);
            }
            esc[n] = 0;
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 coninit hvc0 rx n=%d data=%s\n",
                     got, esc);
        } else {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 coninit hvc0 rx empty tries=%d\n",
                     tries);
        }
        mark(line);
    }

    /* The guest's TX marker -- the transmitq chain carries it to the
     * leg's drain, which emits the `[VMM][hvc0]` host-log line. */
    {
        const char *tx = "w22-con-tx e2e-mark-0x022\n";
        ssize_t w = write(hvc, tx, strlen(tx));
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 coninit hvc0 tx rc=%zd errno=%d\n",
                 w, w < 0 ? errno : 0);
        mark(line);
    }

park:
    mark("veridian-ldd guest: w22 coninit park\n");
    for (;;)
        pause();
}
