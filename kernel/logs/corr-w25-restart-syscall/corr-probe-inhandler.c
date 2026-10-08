/* corr-w25-restart-syscall probe 1 (host re-probe, no lane code):
 * the delivered-handler window armed-block replay. SIGALRM kills a
 * 2000ms nanosleep at ~80ms -> the kernel arms
 * hrtimer_nanosleep_restart as current->restart_block.fn and
 * delivers the handler. INSIDE the handler (pre-rt_sigreturn) a
 * raw syscall(219) REPLAYS the armed block -- sleeps the full
 * remainder (~1920ms) and returns 0; a second in-handler call
 * also returns 0. This is the leg the lane's persona never
 * staged (its handler only bumps a counter). glibc convention:
 * raw asm-equivalent via syscall(2); -1 + errno.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static long mono_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000L + ts.tv_nsec / 1000000L;
}

/* Handler-owned fields only (no printf inside the handler --
 * the in-handler syscall(219) blocks ~1920ms and stdio is not
 * async-signal-safe). */
static int hits;
static long rst1 = -999, elapsed1, rst2 = -999;

static void handler(int sig)
{
    (void)sig;
    hits++;
    long t0 = mono_ms();
    rst1 = syscall(219); /* replay the armed restart_block */
    elapsed1 = mono_ms() - t0;
    rst2 = syscall(219); /* second in-handler call */
}

int main(void)
{
    printf("=== corr probe 1: in-handler armed-block replay (nr 219) ===\n");
    long raw = syscall(219);
    printf("raw-no-block=%ld (fresh task -> -EINTR)\n",
           raw == -1 ? -errno : raw);

    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = handler;
    sigemptyset(&sa.sa_mask);
    sa.sa_flags = 0; /* plain handled signal, no SA_RESTART */
    if (sigaction(SIGALRM, &sa, NULL) != 0) {
        perror("sigaction");
        return 1;
    }

    pid_t c = fork();
    if (c == 0) {
        usleep(80 * 1000); /* ~80ms into the 2000ms nanosleep */
        kill(getppid(), SIGALRM);
        _exit(0);
    }

    struct timespec rq = { .tv_sec = 2, .tv_nsec = 0 }, rm;
    long t0 = mono_ms();
    int rc = nanosleep(&rq, &rm);
    int e = errno;
    long el = mono_ms() - t0;
    printf("ns rc=%d errno=%d el=%ldms rm=%ldms hits=%d\n", rc, e,
           el, rm.tv_sec * 1000 + rm.tv_nsec / 1000000, hits);
    printf("  in-handler: rst1=%ld elapsed=%ldms rst2=%ld\n", rst1,
           elapsed1, rst2);
    long post = syscall(219);
    printf("  post-handler raw219=%ld\n", post == -1 ? -errno : post);

    int st;
    waitpid(c, &st, 0);
    printf("done\n");
    return 0;
}
