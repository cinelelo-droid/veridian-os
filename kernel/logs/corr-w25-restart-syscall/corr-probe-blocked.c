/* corr-w25-restart-syscall probe 2 (host re-probe, no lane code):
 * the user-stageable kernel-internal replay. SIG_BLOCK SIGALRM
 * before a 2000ms nanosleep; a forked child kill()s mid-sleep ->
 * NO deliverable signal -> the kernel's own ax=219 rewind fires:
 * strace records `restart_syscall(...) = 0` and the sleep
 * completes rc=0 over the full duration. The pending SIGALRM
 * delivers on unblock (post-expiry). No freezer/ptrace/jobctl
 * needed -- ordinary userspace stages the no-deliverable
 * condition. Run under `strace -f`.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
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

static int hits;
static long hit_at;

static void handler(int sig)
{
    (void)sig;
    hits++;
    hit_at = mono_ms();
}

int main(void)
{
    printf("=== corr probe 2: SIG_BLOCK-staged kernel-internal replay ===\n");
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = handler;
    sigemptyset(&sa.sa_mask);
    sa.sa_flags = 0;
    if (sigaction(SIGALRM, &sa, NULL) != 0) {
        perror("sigaction");
        return 1;
    }
    sigset_t blk, empty;
    sigemptyset(&blk);
    sigaddset(&blk, SIGALRM);
    sigemptyset(&empty);
    if (sigprocmask(SIG_BLOCK, &blk, NULL) != 0) {
        perror("sigprocmask BLOCK");
        return 1;
    }
    printf("SIG_BLOCK [ALRM] armed; nanosleep 2000ms; kill lands mid-sleep\n");

    pid_t c = fork();
    if (c == 0) {
        usleep(80 * 1000);
        kill(getppid(), SIGALRM);
        _exit(0);
    }

    struct timespec rq = { .tv_sec = 2, .tv_nsec = 0 }, rm;
    long t0 = mono_ms();
    int rc = nanosleep(&rq, &rm);
    int e = errno;
    long el = mono_ms() - t0;
    printf("blocked-window: nanosleep rc=%d errno=%d el=%ldms rm=%ldms hits-before-unblock=%d\n",
           rc, e, el, rm.tv_sec * 1000 + rm.tv_nsec / 1000000,
           hits);

    if (sigprocmask(SIG_SETMASK, &empty, NULL) != 0) {
        perror("sigprocmask SETMASK");
        return 1;
    }
    printf("after-unblock: hits=%d hit_at=%ldms (post-expiry delivery if ~2000)\n",
           hits, hit_at - t0 + 0);

    int st;
    waitpid(c, &st, 0);
    printf("done\n");
    return 0;
}
