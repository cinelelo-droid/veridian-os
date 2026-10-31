// lane04 deep-init — the "past UserspaceReached" payload. Contract marker
// goes out first via raw write(2) so UserspaceReached still lands even if
// a later step wedges; then the payload walks a syscall ladder that the
// stock print-and-sleep /init never exercises:
//
//   1. mkdir + mount procfs, sysfs, devtmpfs   (mount(2) / VFS)
//   2. open+read /proc/version, /proc/uptime    (procfs read path)
//   3. getdents64 listing of /dev               (devtmpfs readdir)
//   4. open /dev/console RDWR + write           (device node open/write)
//   5. fork + execve /helper + waitpid          (a *second* ring-3 program)
//   6. terminal marker "lane04 deep-init sequence complete"
//   7. reboot(RB_POWER_OFF) — guest-initiated orderly poweroff; the
//      "reboot: Power down" printk + ACPI S5 port poke are evidence
//      whether or not the modeled ACPI PM completes the power-down.
//
// Every step prints via raw write(1) so a failure line on the wire names
// the errno rather than vanishing into a stdio buffer.
#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <dirent.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sys/reboot.h>
#include <linux/reboot.h>
#include <termios.h>
#include <time.h>

static const char MARKER[] = "VeridianOS Linux guest init reached";
static const char DONE[] = "lane04 deep-init sequence complete";

static void say(const char *s) { write(1, s, strlen(s)); }

static void sayf(const char *what, int err) {
    char buf[160];
    int n = snprintf(buf, sizeof buf, "lane04 deep-init: %s failed errno=%d (%s)\n",
                     what, err, strerror(err));
    write(1, buf, n > 0 ? (size_t)n : 0);
}

static void dump_file(const char *path, const char *tag) {
    int fd = open(path, O_RDONLY);
    if (fd < 0) { sayf(path, errno); return; }
    char buf[512];
    ssize_t n = read(fd, buf, sizeof buf - 1);
    close(fd);
    if (n <= 0) { sayf(path, n < 0 ? errno : EIO); return; }
    buf[n] = 0;
    say("lane04 deep-init: ");
    say(tag);
    say(buf);
    if (buf[n - 1] != '\n') say("\n");
}

int main(void) {
    /* Contract marker first — UserspaceReached before anything else. */
    write(1, MARKER, sizeof(MARKER) - 1);
    write(1, "\n", 1);
    say("lane04 deep-init: marker emitted, starting sequence\n");

    /* --- step 1: filesystem mounts -------------------------------- */
    mkdir("/proc", 0555);
    mkdir("/sys", 0555);
    mkdir("/dev", 0755);
    if (mount("proc", "/proc", "procfs", 0, "") == 0)
        say("lane04 deep-init: procfs mounted\n");
    else
        sayf("mount /proc", errno);
    if (mount("sysfs", "/sys", "sysfs", 0, "") == 0)
        say("lane04 deep-init: sysfs mounted\n");
    else
        sayf("mount /sys", errno);
    if (mount("devtmpfs", "/dev", "devtmpfs", 0, "") == 0)
        say("lane04 deep-init: devtmpfs mounted\n");
    else
        sayf("mount /dev", errno);

    /* --- step 2: /proc reads -------------------------------------- */
    dump_file("/proc/version", "/proc/version: ");
    dump_file("/proc/uptime", "/proc/uptime: ");
    dump_file("/proc/cmdline", "/proc/cmdline: ");

    /* --- step 3: /dev listing -------------------------------------- */
    {
        DIR *d = opendir("/dev");
        if (!d) {
            sayf("opendir /dev", errno);
        } else {
            struct dirent *e;
            int count = 0;
            say("lane04 deep-init: /dev entries:");
            while ((e = readdir(d))) {
                if (strcmp(e->d_name, ".") && strcmp(e->d_name, "..")) {
                    say(" ");
                    say(e->d_name);
                    count++;
                }
            }
            closedir(d);
            char tail[64];
            int n = snprintf(tail, sizeof tail, " (%d entries)\n", count);
            write(1, tail, n > 0 ? (size_t)n : 0);
        }
    }

    /* --- step 4: console device node ------------------------------- */
    {
        int fd = open("/dev/console", O_WRONLY);
        if (fd >= 0) {
            write(fd, "lane04 deep-init: /dev/console write ok\n", 40);
            close(fd);
        } else {
            sayf("open /dev/console", errno);
        }
    }

    /* --- step 5: fork + exec a second program ---------------------- */
    {
        say("lane04 deep-init: fork+exec /helper starting\n");
        pid_t pid = fork();
        if (pid == 0) {
            execl("/helper", "helper", (char *)0);
            sayf("exec /helper", errno);
            _exit(127);
        } else if (pid > 0) {
            int st = 0;
            waitpid(pid, &st, 0);
            if (WIFEXITED(st)) {
                char buf[96];
                int n = snprintf(buf, sizeof buf,
                                 "lane04 deep-init: /helper exited status=%d\n",
                                 WEXITSTATUS(st));
                write(1, buf, n > 0 ? (size_t)n : 0);
            } else {
                say("lane04 deep-init: /helper did not exit cleanly\n");
            }
        } else {
            sayf("fork", errno);
        }
    }

    /* --- step 6: terminal marker ----------------------------------- */
    say(DONE);
    say("\n");

    /* --- step 7: guest-initiated poweroff --------------------------
       tty writes are async (xmit ring drained by IRQ4); the kernel's
       shutdown path masks the PIC and tears down the serial port, so
       anything still queued when reboot() runs is silently discarded —
       tcdrain + a settle window gives the ISR time to empty the ring
       before the port dies. */
    tcdrain(STDOUT_FILENO);
    {
        struct timespec d = { .tv_sec = 0, .tv_nsec = 200000000 };
        nanosleep(&d, 0);
    }
    sync();
    say("lane04 deep-init: requesting poweroff\n");
    tcdrain(STDOUT_FILENO);
    {
        struct timespec d = { .tv_sec = 0, .tv_nsec = 200000000 };
        nanosleep(&d, 0);
    }
    reboot(LINUX_REBOOT_CMD_POWER_OFF);
    sayf("reboot(RB_POWER_OFF)", errno);
    tcdrain(STDOUT_FILENO);

    /* Poweroff failed — park like the stock payload. */
    for (;;) {
        struct timespec ts = { .tv_sec = 60, .tv_nsec = 0 };
        nanosleep(&ts, 0);
    }
}
