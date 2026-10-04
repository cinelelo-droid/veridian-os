/*
 * w25-shell-init -- the w25-guest-shell lane's guest init. Runs as
 * /init inside the w25 initramfs (the buildroot rootfs with the /init
 * and /etc/inittab members swapped -- busybox init/getty/login/sh are
 * already inside) under the Veridian VMX hypervisor.
 *
 * The lane's e2e: the FIRST interactive login session on hvc0. The
 * leg keeps w22's greeting + w24's command bytes on the console's
 * receiveq FIFO (one push_rx door -- the merged lanes' staging is
 * not re-aimed). This init:
 *
 *   1. mounts the kernel filesystems + a static /dev/hvc0 fallback
 *      node (devtmpfs normally binds it at driver register) + devpts
 *      (the pty plumbing a real login session expects).
 *   2. opens /dev/hvc0 once -- O_RDWR|O_NOCTTY|O_NONBLOCK, bounded
 *      retry (w22's proven shape; a pre-bind open refuses cleanly).
 *   3. drains the host's boot-time staged bytes at init level -- the
 *      greeting + command script share this rx FIFO and would reach
 *      getty's username read as bogus logins otherwise. The drain
 *      count is itself the input-path marker.
 *   4. closes the port and execs /sbin/init: busybox init reads the
 *      lane /etc/inittab and respawns `getty -L hvc0 0 vt100`; getty
 *      opens the port with a controlling tty and execs login. The
 *      "veridian-ldd login:" prompt on the wire is the TTY-session
 *      boundary this lane proves -- the host-side feed answers it
 *      over the same input door.
 *
 * Every step is a marker line on /dev/console and a raw COM1 mirror
 * -- com1_raw goes FIRST (the carrier's UART model is the only
 * guest-side door that lands post-earlycon; ttyS0 console writes
 * are not mirrored past the 8250 takeover, the w22 lesson).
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

    mark("veridian-ldd guest: w25 shellinit begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    m_e |= (mount("devpts", "/dev/pts", "devpts", 0, "") != 0) * 16;
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 shellinit mounts=%d\n", m_e);
    mark(line);

    /* Static fallback node (hvc major 229 minor 0 -- w22's pack
     * shipped the same): devtmpfs binds it at driver register; the
     * mknod is a no-op when devtmpfs already made it. */
    if (access("/dev/hvc0", F_OK) != 0)
        mknod("/dev/hvc0", S_IFCHR | 0600, makedev(229, 0));

    /* Open the port once for the drain: the staged greeting +
     * command bytes sit in the receiveq FIFO and land in the port's
     * ldisc as they are served -- a pre-bind open refuses cleanly,
     * 600 x 100 ms covers the nested-guest probe pace the w20 run
     * observed (~33 s) with headroom. */
    for (tries = 0; tries < 600; tries++) {
        hvc = open("/dev/hvc0", O_RDWR | O_NOCTTY | O_NONBLOCK);
        if (hvc >= 0)
            break;
        usleep(100000);
    }
    if (hvc < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 shellinit fail hvc0-open tries=%d errno=%d\n",
                 tries, errno);
        mark(line);
        goto park;
    }
    mark("veridian-ldd guest: w25 shellinit hvc0 open\n");

    /* Drain the boot-time staged lines: the w22 greeting plus the
     * w24 command script (three newline-terminated lines, 60 B on
     * the merged union). Byte-wise with a quiet-poll tail so a
     * partial delivery still reports honestly; anything left for
     * getty afterwards would be a named bound, not silence. */
    {
        int got = 0, lines = 0, quiet = 0;
        for (tries = 0; tries < 600 && lines < 3; tries++) {
            char c;
            ssize_t r = read(hvc, &c, 1);
            if (r == 1) {
                got++;
                if (c == '\n')
                    lines++;
                quiet = 0;
                continue;
            }
            if (got == 0)
                continue;
            if (++quiet >= 20)
                break;
            usleep(50000);
        }
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 shellinit drain n=%d lines=%d\n",
                 got, lines);
        mark(line);
        /* The serial door above byte-collides with the kernel's own
         * console=ttyS0 printk stream -- the drain census also goes
         * out on hvc0 itself so the virtio-console wire carries it
         * verbatim for the lane's gate evidence. */
        snprintf(line, sizeof line,
                 "w25 shellinit drain n=%d lines=%d\n", got, lines);
        if (write(hvc, line, strlen(line)) < 0)
            { /* a dropped census line is not a verdict */ }
    }

    /* Hand the port to the real init path: busybox init respawns
     * getty on hvc0 (the lane /etc/inittab), getty+login turn the
     * port into a controlling-tty session, and the scripted
     * username/commands the host feeds over the same input door
     * drive the first interactive shell. No dup2 here -- init and
     * getty manage their own stdio. */
    close(hvc);
    mark("veridian-ldd guest: w25 shellinit init exec\n");
    execl("/sbin/init", "init", (char *)NULL);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 shellinit init fail errno=%d\n",
             errno);
    mark(line);

park:
    mark("veridian-ldd guest: w25 shellinit park\n");
    for (;;)
        pause();
}
