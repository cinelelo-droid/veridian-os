/* veridian-ldd w19-rng-bind guest probe -- runs inside the carrier
 * guest under the `rngprobe` cmdline gate, driven by /init the same
 * way pf-probe is (see rootfs-overlay/init).
 *
 * Emits every marker raw on COM1 (ioperm + outb) like pf-probe: the
 * carrier drains COM1 directly, which is the only channel that
 * provably reaches the host log under loglevel=3 -- shell echoes to
 * /dev/console and /dev/ttyS0 from /init have never landed in any
 * committed carrier log, pf-probe's raw writes always do.
 *
 * The probe reports the whole bind chain, and the bound honestly:
 *   [rngprobe] pci 00:04.0 vendor=.. device=.. driver=..
 *   [rngprobe] virtio <dev> id=<n> status=<n> driver=<n>
 *   [rngprobe] hwrng avail=<..> cur=<..> name=<..>
 *   [rngprobe] read rc=<n> bytes=<n> hex=<..>
 *   [rngprobe] nodev=1            (no /dev/hwrng -- driver never bound)
 *   [rngprobe] dmesg: <line>      (every ring-buffer line naming the
 *                                rng path -- the kernel's own verdict
 *                                on why the function did or did not
 *                                bind, verbatim)
 *   [rngprobe] no-dmesg=1         (klogctl refused -- the bound named)
 */
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/io.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <dirent.h>

#ifndef SYSLOG_ACTION_READ_ALL
#define SYSLOG_ACTION_READ_ALL 3
#endif
#ifndef SYSLOG_ACTION_SIZE_BUFFER
#define SYSLOG_ACTION_SIZE_BUFFER 10
#endif
#ifndef SYS_syslog
#define SYS_syslog 103
#endif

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

static void out(const char *fmt, ...)
{
    char buf[512];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(buf, sizeof(buf), fmt, ap);
    va_end(ap);
    com1_raw(buf);
}

/* Small read: whole file -> NUL-terminated, trailing whitespace
 * stripped (sysfs attributes carry a trailing \n). Missing files
 * come back as the empty string so the bound line still prints. */
static void read_file(const char *path, char *dst, size_t cap)
{
    dst[0] = 0;
    int fd = open(path, O_RDONLY);
    if (fd < 0)
        return;
    ssize_t n = read(fd, dst, cap - 1);
    close(fd);
    if (n <= 0) {
        dst[0] = 0;
        return;
    }
    dst[n] = 0;
    while (n > 0 && (dst[n - 1] == '\n' || dst[n - 1] == ' ' || dst[n - 1] == '\t'))
        dst[--n] = 0;
}

/* Basename of a sysfs `driver` symlink target (e.g.
 * ../../bus/virtio/drivers/virtio_rng -> virtio_rng), or empty. */
static void driver_base(const char *path, char *dst, size_t cap)
{
    char link[256];
    dst[0] = 0;
    ssize_t n = readlink(path, link, sizeof(link) - 1);
    if (n <= 0)
        return;
    link[n] = 0;
    const char *base = strrchr(link, '/');
    strncpy(dst, base ? base + 1 : link, cap - 1);
    dst[cap - 1] = 0;
}

/* Does this virtio `device` attribute read as id 4? The kernel
 * prints it decimal; accept the hex spellings too. */
static int dev_is_rng(const char *v)
{
    return !strcmp(v, "4") || !strcmp(v, "0x4") ||
           !strcmp(v, "0x0004") || !strcmp(v, "0x00000004");
}

int main(void)
{
    char v[256], d[256], l[128], path[300];

    out("veridian-ldd guest: w19 rngprobe begin\n");

    /* The virtio-pci probe can still be in flight when /init runs
     * (each enable costs seconds of emulated cfg traffic). Bounded
     * wait: report the state once the driver symlink appears or the
     * budget is spent -- the bound is honest either way. */
    {
        int waits = 0;
        while (waits++ < 25) {
            struct stat sb;
            if (lstat("/sys/bus/pci/devices/0000:00:04.0/driver", &sb) == 0)
                break;
            sleep(1);
        }
        out("[rngprobe] wait=%d\n", waits - 1);
    }

    /* The PCI function: vendor/device plus the bound driver (the
     * pci -> virtio-pci leg of the chain). */
    read_file("/sys/bus/pci/devices/0000:00:04.0/vendor", v, sizeof(v));
    read_file("/sys/bus/pci/devices/0000:00:04.0/device", d, sizeof(d));
    driver_base("/sys/bus/pci/devices/0000:00:04.0/driver", l, sizeof(l));
    out("[rngprobe] pci 00:04.0 vendor=%s device=%s driver=%s\n",
        v, d, l);

    /* The virtio bus: find the device whose id is 4 and report its
     * driver binding + status register -- the virtio-pci -> virtio
     * -> virtio_rng leg. */
    {
        DIR *vd = opendir("/sys/bus/virtio/devices");
        char hit[64] = "";
        if (vd) {
            struct dirent *de;
            while ((de = readdir(vd)) != NULL) {
                if (strncmp(de->d_name, "virtio", 6) != 0)
                    continue;
                snprintf(path, sizeof(path),
                    "/sys/bus/virtio/devices/%s/device", de->d_name);
                char did[32];
                read_file(path, did, sizeof(did));
                if (dev_is_rng(did))
                    snprintf(hit, sizeof(hit), "%s", de->d_name);
            }
            closedir(vd);
        }
        if (hit[0]) {
            char st[64], drv[128], idv[32];
            snprintf(path, sizeof(path),
                "/sys/bus/virtio/devices/%s/status", hit);
            read_file(path, st, sizeof(st));
            snprintf(path, sizeof(path),
                "/sys/bus/virtio/devices/%s/driver", hit);
            driver_base(path, drv, sizeof(drv));
            snprintf(path, sizeof(path),
                "/sys/bus/virtio/devices/%s/device", hit);
            read_file(path, idv, sizeof(idv));
            out("[rngprobe] virtio %s id=%s status=%s driver=%s\n",
                hit, idv, st, drv);
        } else {
            out("[rngprobe] virtio nodev=1 no id=4 device on bus\n");
        }
    }

    /* The hwrng registration the driver performs on bind. */
    {
        char a[128], cu[128], nm[128];
        read_file("/sys/class/misc/hw_random/rng_available", a, sizeof(a));
        read_file("/sys/class/misc/hw_random/rng_current", cu, sizeof(cu));
        read_file("/sys/class/misc/hw_random/rng_name", nm, sizeof(nm));
        out("[rngprobe] hwrng avail=%s cur=%s name=%s\n", a, cu, nm);
    }

    /* The on-demand entropy read: opening /dev/hwrng and reading it
     * is exactly the requestq drain this lane exists to prove. A
     * bound driver answers with bytes; an absent one is the named
     * bound. */
    {
        int fd = open("/dev/hwrng", O_RDONLY);
        if (fd >= 0) {
            unsigned char rbuf[64];
            int got = 0, rc = 0;
            for (int i = 0; i < 4 && got < 64; i++) {
                rc = read(fd, rbuf + got, 64 - got);
                if (rc <= 0)
                    break;
                got += rc;
            }
            char hex[129];
            for (int i = 0; i < got && i < 64; i++)
                snprintf(hex + i * 2, 3, "%02x", rbuf[i]);
            if (got < 64)
                hex[got * 2] = 0;
            else
                hex[128] = 0;
            out("[rngprobe] dd rc=%d bytes=%d hex=%s\n", rc, got, hex);
            close(fd);
        } else {
            out("[rngprobe] nodev=1 /dev/hwrng absent errno=%d\n", errno);
        }
    }

    /* The kernel's own account: every ring-buffer line touching the
     * rng path (probe verdicts, BAR assignment failures, the hwrng
     * registration) -- verbatim, no paraphrase. */
    {
        int size = syscall(SYS_syslog, SYSLOG_ACTION_SIZE_BUFFER, NULL, 0);
        if (size > 0) {
            char *kbuf = malloc(size + 1);
            int n = kbuf ? syscall(SYS_syslog, SYSLOG_ACTION_READ_ALL,
                                   kbuf, size) : -1;
            if (n > 0) {
                kbuf[n] = 0;
                char *line = strtok(kbuf, "\n");
                while (line) {
                    const char *p = line;
                    while (*p == '<' || (*p >= '0' && *p <= '9') ||
                           *p == '>' || *p == ',' || *p == ';' || *p == ' ')
                        p++;
                    if (strstr(p, "virtio") || strstr(p, "hwrng") ||
                        strstr(p, "hw_random") || strstr(p, "random") ||
                        strstr(p, "pci") || strstr(p, "PCI") ||
                        strstr(p, "BAR") || strstr(p, "e820") ||
                        strstr(p, "ACPI") || strstr(p, "window") ||
                        strstr(p, "assign") || strstr(p, "resource"))
                        out("[rngprobe] dmesg: %s\n", p);
                    line = strtok(NULL, "\n");
                }
            } else {
                out("[rngprobe] dmesg-empty=1\n");
            }
            free(kbuf);
        } else {
            out("[rngprobe] no-dmesg=1 klogctl=%d errno=%d\n",
                size, errno);
        }
    }

    out("veridian-ldd guest: w19 rngprobe end\n");
    return 0;
}
