// lane04 interactive-shell /init — the "interactive demo" payload.
//
// Contract marker first (UserspaceReached), then bring up just enough
// guest plumbing for a real shell on ttyS1:
//
//   1. mount devtmpfs + procfs
//   2. mknod /dev/ttyS1 if devtmpfs didn't make one (8250 must have
//      registered the port — the node alone doesn't create the device)
//   3. emit the VMM session marker "lane04 interactive shell up" on
//      /dev/console (COM1) — the hypervisor arms its interactive-session
//      exit budget on that line
//   4. fork: child = setsid + open(/dev/ttyS1) + TIOCSCTTY + dup2(0,1,2)
//      + exec busybox sh -i  → a real interactive shell whose ctty is
//      the emulated COM2, not the console
//   5. parent waits for the shell to exit (host sends `exit`), then
//      emits the payload-done marker and requests orderly poweroff
//
// Everything the host sees on COM2 comes from the shell — this init
// never touches ttyS1 itself except to hand it to the child.
#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sys/ioctl.h>
#include <sys/reboot.h>
#include <sys/sysmacros.h>
#include <linux/reboot.h>
#include <termios.h>
#include <time.h>

static const char MARKER[] = "VeridianOS Linux guest init reached";
static const char SESSION[] = "lane04 interactive shell up";
static const char DONE[] = "lane04 deep-init sequence complete";

static void say(const char *s) { write(1, s, strlen(s)); }

static void console(const char *s) {
    int fd = open("/dev/console", O_WRONLY);
    if (fd >= 0) {
        write(fd, s, strlen(s));
        close(fd);
    } else {
        say(s);
    }
}

static void consolef(const char *what, int err) {
    char buf[160];
    int n = snprintf(buf, sizeof buf,
                     "lane04 shell-init: %s failed errno=%d (%s)\n",
                     what, err, strerror(err));
    console(n > 0 ? buf : "lane04 shell-init: consolef overflow\n");
}

static void drain_stdin_out(void) {
    /* tty writes are async — give the ISR a moment to empty the xmit
       ring before the port can die underneath it. */
    tcdrain(STDOUT_FILENO);
    struct timespec d = { .tv_sec = 0, .tv_nsec = 200000000 };
    nanosleep(&d, 0);
}

int main(void) {
    /* Contract marker first — UserspaceReached before anything else. */
    write(1, MARKER, sizeof(MARKER) - 1);
    write(1, "\n", 1);

    mkdir("/proc", 0555);
    mkdir("/sys", 0555);
    mkdir("/dev", 0755);
    mkdir("/bin", 0755);
    if (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0)
        consolef("mount /dev", errno);
    if (mount("proc", "/proc", "procfs", 0, "") != 0)
        consolef("mount /proc", errno);

    /* devtmpfs populates ttyS1 only if the 8250 driver registered the
       port; make the node either way — an open() on a node with no
       registered port fails EIO, which is honest evidence either way. */
    if (mknod("/dev/ttyS1", S_IFCHR | 0600, makedev(4, 65)) != 0 && errno != EEXIST)
        consolef("mknod /dev/ttyS1", errno);
    mknod("/dev/null", S_IFCHR | 0666, makedev(1, 3));
    mknod("/dev/console", S_IFCHR | 0600, makedev(5, 1));

    console("lane04 shell-init: /dev up, announcing COM2 session\n");
    console(SESSION);
    console("\n");
    drain_stdin_out();

    pid_t pid = fork();
    if (pid == 0) {
        /* New session, then adopt ttyS1 as the controlling terminal —
           getty semantics, so the shell gets working job control. */
        setsid();
        int fd = open("/dev/ttyS1", O_RDWR);
        if (fd < 0) {
            consolef("open /dev/ttyS1", errno);
            _exit(127);
        }
        ioctl(fd, TIOCSCTTY, 1);
        dup2(fd, STDIN_FILENO);
        dup2(fd, STDOUT_FILENO);
        dup2(fd, STDERR_FILENO);
        if (fd > STDERR_FILENO)
            close(fd);
        /* Banner on ttyS1 itself — first proof the transport is live. */
        const char *banner =
            "lane04 guest shell: ttyS1 attached (emulated COM2 -> host socket)\n";
        write(STDOUT_FILENO, banner, strlen(banner));
        char *argv[] = { "sh", "-i", NULL };
        execv("/bin/busybox", argv);
        const char *err = "lane04 guest shell: exec /bin/busybox failed\n";
        write(STDOUT_FILENO, err, strlen(err));
        _exit(126);
    }
    if (pid < 0) {
        consolef("fork", errno);
    } else {
        int st = 0;
        waitpid(pid, &st, 0);
        char buf[96];
        int n = snprintf(buf, sizeof buf,
                         "lane04 shell-init: ttyS1 shell exited status=%#x\n", st);
        console(buf);
    }

    /* Reuse the deep-init terminal marker: the VMM drains ~2k exits and
       stops — a clean end to the session when the host sends `exit`. */
    console(DONE);
    console("\n");
    drain_stdin_out();
    sync();
    console("lane04 shell-init: requesting poweroff\n");
    drain_stdin_out();
    reboot(LINUX_REBOOT_CMD_POWER_OFF);
    consolef("reboot(RB_POWER_OFF)", errno);

    for (;;) {
        struct timespec ts = { .tv_sec = 60, .tv_nsec = 0 };
        nanosleep(&ts, 0);
    }
}
