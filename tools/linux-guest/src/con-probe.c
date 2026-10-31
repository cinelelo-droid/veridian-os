/*
 * con-probe -- the guest-side console-binding census for the
 * w21-console-open lane. Runs inside the Buildroot initramfs under
 * the Veridian VMX hypervisor, gated on the `conprobe` cmdline
 * token and invoked by /init BEFORE the `exec /bin/sh` handoff.
 *
 * w20-shell-interact bounded the gap: the guest's console-open path
 * never engaged the modeled 16550 -- zero post-probe register writes,
 * IER.RDAI never latched, every /dev sink silent. This probe captures
 * the guest's own view of the console plumbing so the host log can
 * name which residual is real:
 *
 *   (a) /dev/console -> tty0/vt (console= ordering / VT_CONSOLE)
 *   (b) serial8250 probed but ttyS0 registration skipped
 *   (c) ttyS0 registered but /dev/console maps elsewhere
 *   (d) PIO model serving a different base/irq than the driver
 *       claimed
 *
 * Sections, each line raw-emitted on COM1 (ioperm+outb) so a dead
 * console path cannot eat the evidence:
 *
 *   c: /proc/consoles    -- which consoles the kernel enabled,
 *                           and which index is the /dev/console dev.
 *   d: /proc/tty/drivers -- registered tty drivers (serial present?).
 *   s: /proc/tty/driver/serial -- the serinfo dump: per-line uart
 *                           type, iobase, irq, tx/rx byte counts --
 *                           the DIRECT answer to (d) and (b).
 *   t: /sys/class/tty    -- the tty devices that registered at all
 *                           (console, ttyS*, tty0, hvc0, ...).
 *   o: open() results    -- /dev/console, /dev/ttyS0, /dev/tty0,
 *                           /dev/hvc0, /dev/kmsg, with errno when the
 *                           open fails (6=ENXIO binds (b); 19=ENODEV
 *                           a missing node; success + TIOCGSERIAL
 *                           binds (c)/(d)).
 *   g: TIOCGSERIAL       -- serial_struct the driver claims on the
 *                           successfully opened fds: type, line,
 *                           port (iobase), irq, flags.
 *   w: write() results   -- a staged marker byte-string pushed into
 *                           each opened fd; on a live ttyS0 the THR
 *                           writes land on the carrier wire -- the
 *                           e2e TX proof this lane is named for.
 *
 * Output budget: every line is short and the whole dump stays under
 * ~4 KiB of wire bytes; each byte is a VM-exit on this carrier so
 * the dump is deliberately terse.
 *
 * Static binary (uClibc, -static) -- no loader in initramfs.
 */
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <unistd.h>

/* struct serial_struct layout the 8250 driver fills for
 * TIOCGSERIAL (include/uapi/linux/serial.h) -- pulled in as a local
 * copy so the build does not depend on kernel headers being staged
 * in the toolchain sysroot. */
struct serial_struct_local {
    int type;
    int line;
    unsigned int port;
    int irq;
    int flags;
    int xmit_fifo_size;
    int custom_divisor;
    int baud_base;
    unsigned short close_delay;
    char io_type;
    char reserved_char[1];
    int hub6;
    unsigned short closing_wait;
    unsigned short closing_wait2;
    unsigned char *iomem_base;
    unsigned short iomem_reg_shift;
    unsigned int port_high;
    unsigned long iomap_base;
};
#ifndef TIOCGSERIAL
#define TIOCGSERIAL 0x541E
#endif

/* Emit one line raw on COM1 with ioperm -- reaches the carrier's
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

static void emit(const char *line)
{
    com1_raw(line);
    com1_raw("\n");
}

/* Emit a file's contents line-by-line under `tag`, capped at
 * `budget` bytes of payload so a huge dump cannot eat the window. */
static void dump_file(const char *path, const char *tag, int budget)
{
    char hdr[96];
    snprintf(hdr, sizeof(hdr), "w21 %s %s:", tag, path);
    emit(hdr);

    int fd = open(path, O_RDONLY | O_NONBLOCK);
    if (fd < 0) {
        char buf[96];
        snprintf(buf, sizeof(buf), "w21 %s open-fail errno=%d",
            tag, errno);
        emit(buf);
        return;
    }
    int used = 0;
    char rbuf[256];
    ssize_t n;
    char line[200];
    int llen = 0;
    while (used < budget && (n = read(fd, rbuf, sizeof(rbuf))) > 0) {
        for (ssize_t i = 0; i < n && used < budget; i++) {
            char c = rbuf[i];
            used++;
            if (c == '\n' || llen >= (int)sizeof(line) - 16) {
                line[llen] = 0;
                char out[220];
                snprintf(out, sizeof(out), "w21 %s | %s", tag, line);
                emit(out);
                llen = 0;
            } else if (c >= 32 && c < 127) {
                line[llen++] = c;
            } else if (c == '\t') {
                line[llen++] = ' ';
            }
        }
    }
    if (llen > 0) {
        line[llen] = 0;
        char out[220];
        snprintf(out, sizeof(out), "w21 %s | %s", tag, line);
        emit(out);
    }
    close(fd);
}

/* List /sys/class/tty entries that name the console suspects --
 * each match emitted on its own line. */
static void dump_tty_class(void)
{
    emit("w21 t /sys/class/tty:");
    DIR *d = opendir("/sys/class/tty");
    if (!d) {
        char buf[96];
        snprintf(buf, sizeof(buf), "w21 t opendir-fail errno=%d",
            errno);
        emit(buf);
        return;
    }
    struct dirent *e;
    int n = 0;
    while ((e = readdir(d)) != NULL) {
        if (e->d_name[0] == '.')
            continue;
        /* Only the lane's suspects: console, ttyS*, tty0, hvc*,
         * tty (the controlling-tty node). */
        if (!strncmp(e->d_name, "ttyS", 4) ||
            !strcmp(e->d_name, "console") ||
            !strcmp(e->d_name, "tty") ||
            !strcmp(e->d_name, "tty0") ||
            !strncmp(e->d_name, "hvc", 3)) {
            char buf[272];
            snprintf(buf, sizeof(buf), "w21 t | %s", e->d_name);
            emit(buf);
            n++;
        }
    }
    closedir(d);
    char buf[64];
    snprintf(buf, sizeof(buf), "w21 t matched=%d", n);
    emit(buf);
}

/* Open `path` O_RDWR|O_NOCTTY|O_NONBLOCK and report; on success run
 * TIOCGSERIAL (serial ports fill serial_struct; other ttys fail
 * with EINVAL/ENOTTY -- that contrast is the mapping evidence) and
 * push the marker line. Returns the fd or -1. */
static int probe_one(const char *path, const char *tag)
{
    char buf[160];
    int fd = open(path, O_RDWR | O_NOCTTY | O_NONBLOCK);
    snprintf(buf, sizeof(buf), "w21 o %-12s fd=%d errno=%d",
        path, fd, fd < 0 ? errno : 0);
    emit(buf);
    if (fd < 0)
        return -1;

    struct serial_struct_local ss;
    memset(&ss, 0, sizeof(ss));
    int rc = ioctl(fd, TIOCGSERIAL, &ss);
    snprintf(buf, sizeof(buf),
        "w21 g %-12s rc=%d errno=%d type=%d line=%d port=%x irq=%d flags=%x",
        path, rc, rc < 0 ? errno : 0,
        ss.type, ss.line, ss.port, ss.irq, ss.flags);
    emit(buf);

    const char *mark = "w21-tx\n";
    ssize_t wrc = write(fd, mark, 7);
    snprintf(buf, sizeof(buf), "w21 w %-12s rc=%d errno=%d",
        path, (int)wrc, wrc < 0 ? errno : 0);
    emit(buf);
    return fd;
}

int main(void)
{
    emit("w21 conprobe begin");

    dump_file("/proc/cmdline", "k", 200);
    dump_file("/proc/consoles", "c", 400);
    dump_file("/proc/tty/drivers", "d", 600);
    dump_file("/proc/tty/driver/serial", "s", 700);
    dump_tty_class();

    int con = probe_one("/dev/console", "con");
    int s0 = probe_one("/dev/ttyS0", "ttyS0");
    probe_one("/dev/tty0", "tty0");
    probe_one("/dev/hvc0", "hvc0");
    probe_one("/dev/kmsg", "kmsg");

    /* fcntl shows which real device /dev/console resolved to:
     * F_GETFL is fine, but the pairing that discriminates (c) is
     * whether console's TIOCGSERIAL equals ttyS0's -- already
     * printed above. Close out. */
    if (con >= 0)
        close(con);
    if (s0 >= 0)
        close(s0);

    emit("w21 conprobe done");
    return 0;
}
