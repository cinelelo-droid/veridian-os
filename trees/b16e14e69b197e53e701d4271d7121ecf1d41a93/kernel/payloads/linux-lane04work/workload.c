// lane04 guest workload — "guest does real work" proof binary.
//
// Runs inside the VeridianOS-hosted Linux guest (invoked from the
// interactive COM2 shell). Every step prints a self-identifying PASS/FAIL
// line on stdout (= guest ttyS1) so the serial transcript is the
// evidence; the final line is the contract marker
//   LANE04-WORKLOAD: PASS k/n
// (or FAIL — the host driver greps either way).
//
// Steps deliberately exercise every class of "real work" the mission
// asks for:
//   1. kernel VFS reads — real guest pseudo-fs content: /proc/version &
//                       /proc/meminfo when procfs exists (this Alpine
//                       virt kernel ships without CONFIG_PROC_FS — init
//                       reports ENODEV on mount), else sysfs fallbacks
//                       (/sys/devices/system/cpu/*). Either way, real
//                       guest-kernel VFS reads.
//   2. filesystem I/O — write 128 KiB patterned file to the guest
//                       rootfs, fsync, read back, byte-exact verify.
//   3. computation    — sieve of Eratosthenes to 2,000,000; prime count
//                       (148933 known) + XOR checksum + wall time.
//   4. fork/execve/waitpid — execve /bin/busybox `ls -la /`, parent
//                       waitpid checks clean exit 0.
//   5. signals        — SIGUSR1 handler via kill(self); child SIGTERM
//                       verified through waitpid WIFSIGNALED.
//   6. timing truth   — nanosleep(250ms) measured on CLOCK_MONOTONIC
//                       must land in [200ms, 900ms] (PIT-accumulator
//                       truthful-clock evidence).
//   7. memory         — 4 MiB malloc + pattern write + verify (real
//                       guest paging / allocator path).
//   8. program churn  — 8× fork+execve+waitpid of `busybox true` —
//                       sequential-process robustness (mission item c).
//
// Static glibc build (same recipe as init.c): gcc -O2 -static.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static int step_no, passed;

#define STEP(msg) do { \
    step_no++; \
    dprintf(1, "[WL] step %d: %s\n", step_no, msg); \
} while (0)
#define PASSF(...) do { \
    passed++; \
    dprintf(1, "[WL] PASS %d: ", step_no); \
    dprintf(1, __VA_ARGS__); \
    dprintf(1, "\n"); \
} while (0)
#define FAILF(...) do { \
    dprintf(1, "[WL] FAIL %d: ", step_no); \
    dprintf(1, __VA_ARGS__); \
    dprintf(1, "\n"); \
} while (0)

static long now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000L + ts.tv_nsec / 1000000L;
}

/* Read a whole small procfs file into buf (NUL-terminated). */
static long read_file(const char *path, char *buf, size_t cap) {
    int fd = open(path, O_RDONLY);
    if (fd < 0) return -1;
    ssize_t n = read(fd, buf, cap - 1);
    close(fd);
    if (n <= 0) return -1;
    buf[n] = 0;
    return n;
}

static volatile sig_atomic_t got_usr1;
static void usr1_handler(int sig) { (void)sig; got_usr1 = 1; }

int main(void) {
    dprintf(1, "[WL] lane04 guest workload start pid=%d\n", getpid());

    /* -- step: kernel VFS reads ---------------------------------------- */
    STEP("kernel VFS reads (procfs if present, else sysfs)");
    {
        char ver[256], mem[2048], cpu_online[64], kernel_rel[256];
        int have_proc =
            read_file("/proc/version", ver, sizeof ver) > 0
            && read_file("/proc/meminfo", mem, sizeof mem) > 0;
        if (have_proc) {
            char *nl = strchr(ver, '\n');
            if (nl) *nl = 0;
            dprintf(1, "[WL]   /proc/version: %s\n", ver);
            char *mt = strstr(mem, "MemTotal:");
            if (mt) { char *e = strchr(mt, '\n'); if (e) *e = 0;
                      dprintf(1, "[WL]   %s\n", mt); }
            PASSF("procfs readable (version+meminfo)");
        } else {
            /* This Alpine virt kernel lacks procfs (mount -> ENODEV).
               sysfs is mounted and is equally real guest VFS. */
            dprintf(1, "[WL]   procfs absent in this kernel; using sysfs\n");
            int ok =
                read_file("/sys/devices/system/cpu/online",
                          cpu_online, sizeof cpu_online) > 0
                && read_file("/sys/kernel/uevent_seqnum",
                             kernel_rel, sizeof kernel_rel) > 0;
            char *nl = strchr(cpu_online, '\n');
            if (nl) *nl = 0;
            if (ok && cpu_online[0])
                PASSF("sysfs readable: cpu/online=%s uevent_seqnum=%s",
                      cpu_online, kernel_rel);
            else
                FAILF("sysfs reads failed cpu_online='%s'", cpu_online);
        }
    }

    /* -- step: filesystem write+read+verify ---------------------------- */
    STEP("filesystem I/O (128 KiB write/read/verify on rootfs)");
    {
        mkdir("/tmp", 0777); /* EEXIST is fine */
        const size_t N = 128 * 1024;
        uint8_t *wbuf = malloc(N);
        uint8_t *rbuf = malloc(N);
        int ok = wbuf && rbuf;
        uint64_t xs = 0x9e3779b97f4a7c15ull;
        if (ok) {
            for (size_t i = 0; i < N; i += 8) {
                xs ^= xs << 13; xs ^= xs >> 7; xs ^= xs << 17;
                memcpy(wbuf + i, &xs, 8);
            }
            int fd = open("/tmp/lane04-wl.bin", O_WRONLY | O_CREAT | O_TRUNC, 0644);
            if (fd < 0) ok = 0;
            else {
                ssize_t w = write(fd, wbuf, N);
                fsync(fd);
                close(fd);
                if (w != (ssize_t)N) ok = 0;
            }
            fd = open("/tmp/lane04-wl.bin", O_RDONLY);
            if (fd < 0) ok = 0;
            else {
                ssize_t r = read(fd, rbuf, N);
                close(fd);
                if (r != (ssize_t)N) ok = 0;
            }
            if (ok && memcmp(wbuf, rbuf, N) != 0) ok = 0;
        }
        if (ok) {
            struct stat st;
            stat("/tmp/lane04-wl.bin", &st);
            PASSF("/tmp/lane04-wl.bin %zu B written+read+verified (st_size=%lld)",
                  N, (long long)st.st_size);
        } else {
            FAILF("fs write/read/verify failed errno=%d", errno);
        }
        free(wbuf); free(rbuf);
    }

    /* -- step: computation — sieve to 2e6 ------------------------------- */
    STEP("computation (sieve of Eratosthenes to 2,000,000)");
    {
        const uint32_t LIM = 2000000;
        long t0 = now_ms();
        uint8_t *comp = calloc(LIM + 1, 1);
        uint32_t count = 0;
        uint64_t fold = 0xcbf29ce484222325ull;
        if (comp) {
            for (uint32_t i = 2; i * i <= LIM; i++)
                if (!comp[i])
                    for (uint32_t j = i * i; j <= LIM; j += i)
                        comp[j] = 1;
            for (uint32_t i = 2; i <= LIM; i++)
                if (!comp[i]) { count++; fold = (fold ^ i) * 1099511628211ull; }
        }
        long ms = now_ms() - t0;
        free(comp);
        /* primes < 2e6 = 148933 (OEIS A006880) */
        if (count == 148933)
            PASSF("primes<2e6 = %u checksum=%#llx wall=%ldms",
                  count, (unsigned long long)fold, ms);
        else
            FAILF("sieve count %u != 148933", count);
    }

    /* -- step: fork/execve/waitpid ------------------------------------- */
    STEP("fork/execve/waitpid — exec /bin/busybox ls -la /");
    {
        pid_t pid = fork();
        if (pid == 0) {
            char *argv[] = { "ls", "-la", "/", NULL };
            execv("/bin/ls", argv);
            _exit(126);
        }
        int st = 0;
        waitpid(pid, &st, 0);
        if (pid > 0 && WIFEXITED(st) && WEXITSTATUS(st) == 0)
            PASSF("child ls -la / exited 0 (raw status=%#x)", st);
        else
            FAILF("child status=%#x pid=%d", st, pid);
    }

    /* -- step: signals -------------------------------------------------- */
    STEP("signal handling (SIGUSR1 self + SIGTERM child)");
    {
        got_usr1 = 0;
        struct sigaction sa;
        memset(&sa, 0, sizeof sa);
        sa.sa_handler = usr1_handler;
        sigaction(SIGUSR1, &sa, NULL);
        kill(getpid(), SIGUSR1);
        int self_ok = (got_usr1 == 1);

        pid_t pid = fork();
        if (pid == 0) {
            for (;;) pause();
        }
        kill(pid, SIGTERM);
        int st = 0;
        waitpid(pid, &st, 0);
        int child_ok = WIFSIGNALED(st) && WTERMSIG(st) == SIGTERM;
        if (self_ok && child_ok)
            PASSF("SIGUSR1 handler ran; child died on SIGTERM (status=%#x)", st);
        else
            FAILF("self_usr1=%d child_status=%#x", self_ok, st);
    }

    /* -- step: timing truth -------------------------------------------- */
    STEP("timing (nanosleep 250ms vs CLOCK_MONOTONIC)");
    {
        struct timespec req = { .tv_sec = 0, .tv_nsec = 250000000 };
        long t0 = now_ms();
        nanosleep(&req, NULL);
        long el = now_ms() - t0;
        if (el >= 200 && el <= 900)
            PASSF("nanosleep(250ms) measured %ldms", el);
        else
            FAILF("nanosleep(250ms) measured %ldms (out of [200,900])", el);
    }

    /* -- step: memory ---------------------------------------------------- */
    STEP("memory (4 MiB malloc pattern verify)");
    {
        const size_t N = 4 * 1024 * 1024;
        uint8_t *p = malloc(N);
        int ok = p != NULL;
        uint64_t sum = 0;
        if (ok) {
            memset(p, 0xa5, N);
            for (size_t i = 0; i < N; i += 4096) sum += p[i];
            if (sum != 0xa5 * (N / 4096)) ok = 0;
        }
        if (ok) PASSF("4 MiB alloc+touch+verify sum=%llu",
                      (unsigned long long)sum);
        else FAILF("malloc/verify failed");
        free(p);
    }

    /* -- step: sequential program churn --------------------------------- */
    STEP("sequential programs (8x fork+execve+waitpid busybox true)");
    {
        int good = 0;
        for (int i = 0; i < 8; i++) {
            pid_t pid = fork();
            if (pid == 0) {
                char *argv[] = { "true", NULL };
                execv("/bin/true", argv);
                _exit(126);
            }
            int st = 0;
            waitpid(pid, &st, 0);
            if (pid > 0 && WIFEXITED(st) && WEXITSTATUS(st) == 0) good++;
        }
        if (good == 8)
            PASSF("8/8 sequential exec children exited 0");
        else
            FAILF("%d/8 children clean", good);
    }

    dprintf(1, "[WL] LANE04-WORKLOAD: %s %d/%d\n",
            passed == step_no ? "PASS" : "FAIL", passed, step_no);
    return passed == step_no ? 0 : 1;
}
