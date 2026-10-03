/*
 * w19p-init -- w19-probe-wedge lane's guest init. Diag persona for
 * the virtio-pci probe wedge: the stock /init asks userspace
 * questions only, so this one reads the kernel's own ring buffer
 * (klogctl -- loglevel-independent), the pci per-fn resource table,
 * /proc/iomem, /proc/interrupts, and then forces a manual
 * driver bind through sysfs to see the probe run synchronously.
 *
 * Output discipline: COM1 raw writes only (the leg sees UART bytes
 * verbatim); the /dev/console path is skipped -- on the wedged run
 * the 8250 driver's port init never completed, so the real console
 * path is the suspect surface, not a reliable channel.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <sys/io.h>
#include <sys/klog.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <dirent.h>
#include <unistd.h>

static void com1_raw(const char *msg)
{
#if defined(__x86_64__) || defined(__i386__)
    if (ioperm(0x3f8, 8, 1) != 0)
        return;
    for (const char *p = msg; *p; p++) {
        int spin = 200000;
        while ((inb(0x3f8 + 5) & 0x20) == 0 && --spin)
            ;
        outb((unsigned char)*p, 0x3f8);
    }
    ioperm(0x3f8, 8, 0);
#else
    (void)msg;
#endif
}

static void mark(const char *msg)
{
    com1_raw(msg);
}

/* One line, host-side greppable: "w19p| <text>\n" */
static void out(const char *text)
{
    char buf[384];
    int n = snprintf(buf, sizeof buf, "w19p| %s\n", text);
    com1_raw(buf);
}

static int match(const char *p)
{
    static const char *const keys[] = {
        "pci ", "PCI:", "PCI ", "virtio", "BAR", "assign", "can't",
        "serial", "ttyS", "8250", "timer", "clockevent", "clocksource",
        "irq", "IRQ", "panic", "BUG", "WARNING", "RIP:", "unable",
        "stall", "watchdog", "softlockup", "hung", "deadlock",
        "deferred", "defer", "probe", "enable", "resource",
        "0x0000-0x", "window", "APIC", "lapic", "hpet", "PIT",
    };
    for (unsigned i = 0; i < sizeof(keys) / sizeof(keys[0]); i++)
        if (strstr(p, keys[i]))
            return 1;
    return 0;
}

int main(void)
{
    char line[320];

    com1_raw("w19p| netinit begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    snprintf(line, sizeof line, "w19p| mounts=%d", m_e);
    com1_raw(line);
    com1_raw("\n");

    /* Ring buffer census first: size + first/last lines so the host
     * can tell a truncated dump from a genuinely-empty pci section. */
    int ksize = klogctl(10, NULL, 0);
    snprintf(line, sizeof line, "w19p| ksize=%d", ksize);
    com1_raw(line);
    com1_raw("\n");

    if (ksize > 0) {
        char *kbuf = malloc(ksize + 1);
        if (kbuf) {
            int got = klogctl(3, kbuf, ksize);
            if (got < 0)
                got = 0;
            kbuf[got] = 0;
            snprintf(line, sizeof line, "w19p| kgot=%d", got);
            com1_raw(line);
            com1_raw("\n");

            /* Pass 1: matched lines, capped. */
            int shown = 0, total = 0;
            char *last_nl = kbuf;
            for (char *p = kbuf; *p && shown < 220;) {
                char *nl = strchr(p, '\n');
                int len = nl ? nl - p : (int)strlen(p);
                total++;
                if (nl)
                    last_nl = nl;
                if (match(p)) {
                    int cl = len > 200 ? 200 : len;
                    memcpy(line, "w19p| |", 7);
                    memcpy(line + 7, p, cl);
                    line[7 + cl] = '\n';
                    line[8 + cl] = 0;
                    com1_raw(line);
                    shown++;
                }
                if (!nl)
                    break;
                p = nl + 1;
            }
            snprintf(line, sizeof line,
                     "w19p| ring_lines=%d matched=%d", total, shown);
            com1_raw(line);
            com1_raw("\n");

            /* Pass 2: the ring tail verbatim -- the kernel's newest
             * words at /init time regardless of the match table. */
            int tail_n = 0;
            char *marks[64];
            for (char *p = kbuf; *p;) {
                char *nl = strchr(p, '\n');
                marks[tail_n & 63] = p;
                tail_n++;
                if (!nl)
                    break;
                p = nl + 1;
            }
            (void)last_nl;
            int start = tail_n > 60 ? tail_n - 60 : 0;
            com1_raw("w19p| tail begin\n");
            for (int i = start; i < tail_n; i++) {
                char *p = marks[i & 63];
                int len = 0;
                while (p[len] && p[len] != '\n')
                    len++;
                int cl = len > 200 ? 200 : len;
                memcpy(line, "w19p| ~", 7);
                memcpy(line + 7, p, cl);
                line[7 + cl] = '\n';
                line[8 + cl] = 0;
                com1_raw(line);
            }
            com1_raw("w19p| tail end\n");
            free(kbuf);
        }
    }

    /* Per-fn pci resource table: BAR assignment state verbatim. */
    {
        const char *fns[] = {
            "/sys/bus/pci/devices/0000:00:02.0/resource",
            "/sys/bus/pci/devices/0000:00:03.0/resource",
            "/sys/bus/pci/devices/0000:00:04.0/resource",
        };
        for (int i = 0; i < 3; i++) {
            int f = open(fns[i], O_RDONLY);
            if (f < 0)
                continue;
            char buf[1024];
            ssize_t r = read(f, buf, sizeof buf - 1);
            close(f);
            if (r > 0) {
                buf[r] = 0;
                char *p = buf;
                for (int j = 0; j < 6 && *p; j++) {
                    char *nl = strchr(p, '\n');
                    int len = nl ? nl - p : (int)strlen(p);
                    int cl = len > 100 ? 100 : len;
                    memcpy(line, "w19p| res", 9);
                    line[9] = '0' + i;
                    line[10] = ':';
                    memcpy(line + 11, p, cl);
                    line[11 + cl] = '\n';
                    line[12 + cl] = 0;
                    com1_raw(line);
                    if (!nl)
                        break;
                    p = nl + 1;
                }
            }
        }
    }

    /* /proc/iomem: the PCI window claims. */
    {
        int f = open("/proc/iomem", O_RDONLY);
        if (f >= 0) {
            static char io_buf[16384];
            ssize_t r = read(f, io_buf, sizeof io_buf - 1);
            close(f);
            if (r > 0) {
                io_buf[r] = 0;
                com1_raw("w19p| iomem begin\n");
                char *p = io_buf;
                int n = 0;
                while (*p && n < 120) {
                    char *nl = strchr(p, '\n');
                    int len = nl ? nl - p : (int)strlen(p);
                    int cl = len > 110 ? 110 : len;
                    memcpy(line, "w19p| M", 7);
                    memcpy(line + 7, p, cl);
                    line[7 + cl] = '\n';
                    line[8 + cl] = 0;
                    com1_raw(line);
                    n++;
                    if (!nl)
                        break;
                    p = nl + 1;
                }
                com1_raw("w19p| iomem end\n");
            }
        }
    }

    /* /proc/interrupts: which irqchips/routes the guest armed. */
    {
        int f = open("/proc/interrupts", O_RDONLY);
        if (f >= 0) {
            static char i_buf[8192];
            ssize_t r = read(f, i_buf, sizeof i_buf - 1);
            close(f);
            if (r > 0) {
                i_buf[r] = 0;
                com1_raw("w19p| intr begin\n");
                char *p = i_buf;
                int n = 0;
                while (*p && n < 80) {
                    char *nl = strchr(p, '\n');
                    int len = nl ? nl - p : (int)strlen(p);
                    int cl = len > 110 ? 110 : len;
                    memcpy(line, "w19p| I", 7);
                    memcpy(line + 7, p, cl);
                    line[7 + cl] = '\n';
                    line[8 + cl] = 0;
                    com1_raw(line);
                    n++;
                    if (!nl)
                        break;
                    p = nl + 1;
                }
                com1_raw("w19p| intr end\n");
            }
        }
    }

    /* Force the bind: write each virtio fn's BDF to the virtio-pci
     * driver's bind -- the probe runs synchronously on this write;
     * any kernel complaint lands in the ring tail we re-read after. */
    {
        const char *bdf[] = {
            "0000:00:02.0", "0000:00:03.0", "0000:00:04.0",
        };
        for (int i = 0; i < 3; i++) {
            int f = open("/sys/bus/pci/drivers/virtio-pci/bind", O_WRONLY);
            if (f < 0) {
                snprintf(line, sizeof line,
                         "w19p| bind%d open errno=%d", i, errno);
                com1_raw(line);
                com1_raw("\n");
                break;
            }
            ssize_t w = write(f, bdf[i], strlen(bdf[i]));
            close(f);
            snprintf(line, sizeof line,
                     "w19p| bind%d %s wrote=%d errno=%d",
                     i, bdf[i], (int)w, errno);
            com1_raw(line);
            com1_raw("\n");
        }
    }

    /* Re-read the ring tail after the bind attempts. */
    {
        int ks2 = klogctl(10, NULL, 0);
        char *kbuf = malloc(ks2 + 1);
        if (kbuf && ks2 > 0) {
            int got = klogctl(3, kbuf, ks2);
            if (got < 0)
                got = 0;
            kbuf[got] = 0;
            int tail_n = 0;
            char *marks[64];
            for (char *p = kbuf; *p;) {
                char *nl = strchr(p, '\n');
                marks[tail_n & 63] = p;
                tail_n++;
                if (!nl)
                    break;
                p = nl + 1;
            }
            int start = tail_n > 50 ? tail_n - 50 : 0;
            com1_raw("w19p| tail2 begin\n");
            for (int i = start; i < tail_n; i++) {
                char *p = marks[i & 63];
                int len = 0;
                while (p[len] && p[len] != '\n')
                    len++;
                int cl = len > 200 ? 200 : len;
                memcpy(line, "w19p| ~", 7);
                memcpy(line + 7, p, cl);
                line[7 + cl] = '\n';
                line[8 + cl] = 0;
                com1_raw(line);
            }
            com1_raw("w19p| tail2 end\n");
            free(kbuf);
        }
    }

    com1_raw("w19p| done parking\n");
    for (;;)
        pause();
}
