// lane04 work-payload /init — interactive COM2 shell + GCP responder.
//
// Same contract as linux-lane04shell/init (proven): userspace marker
// first, devtmpfs/procfs mounts, session marker on /dev/console, then a
// child that adopts /dev/ttyS1 (emulated COM2) as ctty and execs
// busybox sh -i.
//
// This payload additionally forks a SECOND child that execs
// /sbin/vgcp-child — the GCP responder bound to /dev/ttyS0 (COM1), the
// wire the host-side guest_control channel listens on. When it runs,
// the same boot proves both transports live: negotiation -> Ready on
// COM1 while real work runs on COM2. If the binary is absent the child
// exits quietly and the run degrades to the shell-only payload.
//
// Parent waits for the shell child; on its exit it terminates the GCP
// child, emits the shared payload-done marker, and powers off.
#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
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

static void console(const char *s) {
    int fd = open("/dev/console", O_WRONLY);
    if (fd >= 0) {
        write(fd, s, strlen(s));
        close(fd);
    } else {
        write(1, s, strlen(s));
    }
}

static void consolef(const char *what, int err) {
    char buf[160];
    int n = snprintf(buf, sizeof buf,
                     "lane04 work-init: %s failed errno=%d (%s)\n",
                     what, err, strerror(err));
    console(n > 0 ? buf : "lane04 work-init: consolef overflow\n");
}

static void drain_stdin_out(void) {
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
    mkdir("/sbin", 0755);
    mkdir("/tmp", 0777);
    if (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0)
        consolef("mount /dev", errno);
    if (mount("proc", "/proc", "procfs", 0, "") != 0)
        consolef("mount /proc", errno);
    if (mount("sysfs", "/sys", "sysfs", 0, "") != 0)
        consolef("mount /sys", errno);
    /* tmpfs /tmp gives the workload a second, non-rootfs write target. */
    if (mount("tmpfs", "/tmp", "tmpfs", 0, "size=8m") != 0)
        consolef("mount /tmp", errno);

    if (mknod("/dev/ttyS1", S_IFCHR | 0600, makedev(4, 65)) != 0 && errno != EEXIST)
        consolef("mknod /dev/ttyS1", errno);
    mknod("/dev/ttyS0", S_IFCHR | 0600, makedev(4, 64));
    mknod("/dev/null", S_IFCHR | 0666, makedev(1, 3));
    mknod("/dev/console", S_IFCHR | 0600, makedev(5, 1));

    console("lane04 work-init: /dev up, spawning GCP responder + COM2 session\n");

    /* Child 1 — GCP responder on /dev/ttyS0 (COM1). Spawned BEFORE the
       shell so it is in place when the host queues its HELLO at the
       userspace marker. O_NOCTTY inside the agent; quiet exec failure
       degrades to shell-only behaviour. */
    pid_t gcp = fork();
    if (gcp == 0) {
        setsid();
        char *argv[] = { "vgcp-child", NULL };
        execv("/sbin/vgcp-child", argv);
        _exit(127);
    }

    console(SESSION);
    console("\n");
    drain_stdin_out();

    /* Child 2 — interactive shell on /dev/ttyS1 (emulated COM2). */
    pid_t pid = fork();
    if (pid == 0) {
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
                         "lane04 work-init: ttyS1 shell exited status=%#x\n", st);
        console(buf);
    }

    /* Shell is done — stop the GCP responder so the run can end. */
    if (gcp > 0) {
        kill(gcp, SIGTERM);
        waitpid(gcp, NULL, 0);
    }

    console(DONE);
    console("\n");
    drain_stdin_out();
    sync();
    console("lane04 work-init: requesting poweroff\n");
    drain_stdin_out();
    reboot(LINUX_REBOOT_CMD_POWER_OFF);
    consolef("reboot(RB_POWER_OFF)", errno);

    for (;;) {
        struct timespec ts = { .tv_sec = 60, .tv_nsec = 0 };
        nanosleep(&ts, 0);
    }
}
