/*
 * w24-hvc0-init -- the w24-hvc0-input lane's guest init. Runs as
 * /init inside the w24 initramfs (the buildroot rootfs with only the
 * /init member swapped -- busybox /bin/sh is already inside) under
 * the Veridian VMX hypervisor.
 *
 * The lane's e2e: the leg stages a command script on the console's
 * receiveq FIFO behind w22's greeting (one push_rx door). This init:
 *
 *   1. mounts the kernel filesystems + a static /dev/hvc0 fallback
 *      node (devtmpfs normally binds it at driver register).
 *   2. opens /dev/hvc0 once -- O_RDWR|O_NOCTTY|O_NONBLOCK, bounded
 *      retry (w22's proven shape; a pre-bind open refuses cleanly).
 *   3. reads the greeting LINE byte-wise at init level -- the
 *      input-reached-the-guest marker -- leaving the command bytes
 *      in the port's line discipline for the shell.
 *   4. drops O_NONBLOCK, dup2's the port onto stdin/stdout/stderr,
 *      and execl's an interactive /bin/sh: each staged line echoes
 *      through the ldisc, executes, and answers on the transmitq
 *      back to the `[VMM][hvc0]` door verbatim.
 *
 * Every step is a marker line on /dev/console + a raw COM1 mirror --
 * com1_raw goes FIRST (the carrier's UART model is the only guest-
 * side door that lands post-earlycon; ttyS0 console writes are not
 * mirrored past the 8250 takeover, the w22 lesson).
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/sysmacros.h>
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

    mark("veridian-ldd guest: w24 hvc0init begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    snprintf(line, sizeof line,
             "veridian-ldd guest: w24 hvc0init mounts=%d\n", m_e);
    mark(line);

    /* Static fallback node (hvc major 229 minor 0 -- w22's pack
     * shipped the same): devtmpfs binds it at driver register; the
     * mknod is a no-op when devtmpfs already made it. */
    if (access("/dev/hvc0", F_OK) != 0)
        mknod("/dev/hvc0", S_IFCHR | 0600, makedev(229, 0));

    /* Open the port once and keep it for the session: greeting and
     * command bytes share one ldisc buffer, and no last-close
     * hangup can flush unread input between this read and the
     * shell's exec. 600 x 100 ms covers the nested-guest probe
     * pace the w20 run observed (~33 s) with headroom. */
    for (tries = 0; tries < 600; tries++) {
        hvc = open("/dev/hvc0", O_RDWR | O_NOCTTY | O_NONBLOCK);
        if (hvc >= 0)
            break;
        usleep(100000);
    }
    if (hvc < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w24 hvc0init fail hvc0-open tries=%d errno=%d\n",
                 tries, errno);
        mark(line);
        goto park;
    }
    mark("veridian-ldd guest: w24 hvc0init hvc0 open\n");

    /* Exactly one line at init level -- the greeting the host staged
     * ahead of the commands. Byte-wise so the command bytes stay in
     * the ldisc for the shell; bounded poll absorbs driver-side fill
     * latency after open. */
    {
        char rb[96];
        int got = 0;
        for (tries = 0; tries < 600 && got < (int)sizeof rb - 1; tries++) {
            ssize_t r = read(hvc, rb + got, 1);
            if (r == 1) {
                if (rb[got] == '\n') {
                    got++;
                    break;
                }
                got++;
                continue;
            }
            usleep(50000);
        }
        {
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
                     "veridian-ldd guest: w24 hvc0init rx n=%d data=%s\n",
                     got, esc);
        }
        mark(line);
    }

    /* Hand the port to an interactive busybox shell: stdin/stdout/
     * stderr ARE hvc0 from here on. O_NONBLOCK drops so the shell's
     * reads park properly; the staged script's lines echo through
     * the ldisc, execute, and answer on the wire. */
    {
        int fl = fcntl(hvc, F_GETFL);
        if (fl >= 0)
            fcntl(hvc, F_SETFL, fl & ~O_NONBLOCK);
        dup2(hvc, STDIN_FILENO);
        dup2(hvc, STDOUT_FILENO);
        dup2(hvc, STDERR_FILENO);
        mark("veridian-ldd guest: w24 hvc0init shell exec\n");
        execl("/bin/sh", "sh", "-i", (char *)NULL);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w24 hvc0init shell fail errno=%d\n",
                 errno);
        mark(line);
    }

park:
    mark("veridian-ldd guest: w24 hvc0init park\n");
    for (;;)
        pause();
}
