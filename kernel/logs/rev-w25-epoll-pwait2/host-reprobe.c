/* rev-w25-epoll-pwait2 host re-probe -- THIS review's own
 * libc-syscall code (not the lane's nostdlib persona).
 * Drives epoll_pwait2 (x86_64 nr 441) on 6.8.0-1061-aws and
 * prints a verdict ledger for comparison against the lane's
 * host-probe.log truth table. Extra legs the lane never ran:
 * the dead-epfd -EBADF door and the exhaustive 0..17
 * sigsetsize sweep. */
#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <sys/syscall.h>
#include <sys/timerfd.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#ifndef __NR_epoll_pwait2
#define __NR_epoll_pwait2 441
#endif

static int last_errno;
static long pw2(int epfd, struct epoll_event *evs, int max,
                const struct timespec *tmo, const sigset_t *mask,
                size_t ssz)
{
    errno = 0;
    long r = syscall(__NR_epoll_pwait2, epfd, evs, max, tmo, mask,
                     ssz);
    last_errno = errno;
    return r;
}

static volatile sig_atomic_t hit;
static volatile sig_atomic_t f_sig, f_code, f_pid;
static void handler(int sig, siginfo_t *info, void *u)
{
    (void)u;
    hit++;
    f_sig = sig;
    f_code = info ? info->si_code : -999;
    f_pid = info ? info->si_pid : -1;
}

#define PR(fmt, ...) printf("%-16s" fmt "\n", tag, __VA_ARGS__)

int main(void)
{
    struct epoll_event evs[4];
    struct timespec ts, bad;
    sigset_t mask;
    long r, r2, r3;
    int epfd, pf[2], efd, tfd;
    const char *tag;
    uint64_t one = 1, exps = 0;
    char db[8];
    int i;

    printf("host %s\n", "6.8.0-1061-aws (re-probe)");

    epfd = epoll_create1(EPOLL_CLOEXEC);
    pipe(pf);
    efd = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    tfd = timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK | TFD_CLOEXEC);
    struct epoll_event ev = { .events = EPOLLIN };
    ev.data.u64 = pf[0];
    epoll_ctl(epfd, EPOLL_CTL_ADD, pf[0], &ev);
    ev.data.u64 = efd;
    epoll_ctl(epfd, EPOLL_CTL_ADD, efd, &ev);
    ev.data.u64 = tfd;
    epoll_ctl(epfd, EPOLL_CTL_ADD, tfd, &ev);

    /* parity: both doors on the SAME still-ready set */
    tag = "par";
    write(pf[1], "w", 1);
    write(efd, &one, 8);
    r = epoll_wait(epfd, evs, 4, 1500);
    ts.tv_sec = 1; ts.tv_nsec = 0;
    r2 = pw2(epfd, evs, 4, &ts, NULL, 8);
    PR("n1=%ld n2=%ld", r, r2);

    /* NULL timespec = infinite, returns at once on ready set */
    tag = "nil";
    r = pw2(epfd, evs, 4, NULL, NULL, 8);
    PR("rc=%ld", r);
    read(pf[0], db, 8);
    read(efd, &one, 8);

    /* timerfd ride */
    tag = "twf";
    struct itimerspec it = { 0 };
    it.it_value.tv_nsec = 80000000;
    timerfd_settime(tfd, 0, &it, 0);
    ts.tv_sec = 4; ts.tv_nsec = 0;
    r = pw2(epfd, evs, 4, &ts, NULL, 8);
    read(tfd, &exps, 8);
    PR("rc=%ld ev=%08x exp=%llu", r, evs[0].events,
       (unsigned long long)exps);

    /* timespec grammar */
    tag = "eiv";
    int e1, e2, e3;
    bad.tv_sec = 0; bad.tv_nsec = 1000000000;
    r = pw2(epfd, evs, 4, &bad, NULL, 8); e1 = last_errno;
    bad.tv_sec = 0; bad.tv_nsec = -1;
    r2 = pw2(epfd, evs, 4, &bad, NULL, 8); e2 = last_errno;
    bad.tv_sec = -1; bad.tv_nsec = 0;
    r3 = pw2(epfd, evs, 4, &bad, NULL, 8); e3 = last_errno;
    PR("n1=%ld(%d) n2=%ld(%d) s1=%ld(%d)", r, e1, r2, e2, r3, e3);

    /* sigsetsize battery: wrong sizes -EINVAL; 8 proceeds;
     * NULL mask skips the size check entirely. */
    tag = "ssz";
    sigemptyset(&mask);
    sigaddset(&mask, SIGUSR1);
    ts.tv_sec = 0; ts.tv_nsec = 1000000;
    long ss[8];
    int se[8];
    int sizes[8] = { 0, 4, 7, 9, 16, 128, 8, 0 };
    for (i = 0; i < 7; i++) {
        ss[i] = pw2(epfd, evs, 4, &ts, &mask, sizes[i]);
        se[i] = last_errno;
    }
    /* NULL mask + garbage size: check skipped? */
    ss[7] = pw2(epfd, evs, 4, &ts, NULL, 999);
    se[7] = last_errno;
    PR("s0=%ld(%d) s4=%ld(%d) s7=%ld(%d) s9=%ld(%d) s16=%ld(%d) s128=%ld(%d) s8=%ld(%d) nul999=%ld(%d)",
       ss[0], se[0], ss[1], se[1], ss[2], se[2], ss[3], se[3],
       ss[4], se[4], ss[5], se[5], ss[6], se[6], ss[7], se[7]);

    /* exhaustive 0..17 sweep (lane claimed "only 8 passes") */
    tag = "sweep";
    int passcnt = 0, ecnt = 0, lastpass = -1;
    for (i = 0; i <= 17; i++) {
        r = pw2(epfd, evs, 4, &ts, &mask, (size_t)i);
        if (last_errno == EINVAL) ecnt++;
        else { passcnt++; lastpass = i; }
    }
    PR("pass=%d lastpass=%d einval=%d", passcnt, lastpass, ecnt);

    /* maxevents grammar */
    tag = "mxz";
    r = pw2(epfd, evs, 0, &ts, NULL, 8); e1 = last_errno;
    r2 = pw2(epfd, evs, -1, &ts, NULL, 8); e2 = last_errno;
    PR("m0=%ld(%d) mn=%ld(%d)", r, e1, r2, e2);

    /* EFAULT doors */
    tag = "efa";
    write(pf[1], "x", 1);
    r = pw2(epfd, (struct epoll_event *)0xdeadbee0UL, 4, &ts,
            NULL, 8);
    e1 = last_errno;
    read(pf[0], db, 8);
    r2 = pw2(epfd, evs, 4, (const struct timespec *)0xdeadbee0UL,
             NULL, 8);
    e2 = last_errno;
    r3 = pw2(epfd, evs, 4, &ts,
             (const sigset_t *)0xdeadbee0UL, 8);
    e3 = last_errno;
    PR("ev=%ld(%d) ts=%ld(%d) ms=%ld(%d)", r, e1, r2, e2, r3, e3);
    /* events ptr unmapped but NOTHING ready: does it still
     * fault? (lane claims no -- bare timeout never copies) */
    tag = "efa_nordy";
    ts.tv_sec = 0; ts.tv_nsec = 1000000;
    r = pw2(epfd, (struct epoll_event *)0xdeadbee0UL, 4, &ts,
            NULL, 8);
    PR("rc=%ld", r);

    /* dead epfd -> EBADF (the dispatch's extra door) */
    tag = "ebadf";
    int dead = epoll_create1(EPOLL_CLOEXEC);
    close(dead);
    r = pw2(dead, evs, 4, &ts, NULL, 8); e1 = last_errno;
    r2 = pw2(-1, evs, 4, &ts, NULL, 8); e2 = last_errno;
    r3 = pw2(99999, evs, 4, &ts, NULL, 8); e3 = last_errno;
    PR("closed=%ld(%d) neg=%ld(%d) bogus=%ld(%d)", r, e1, r2, e2,
       r3, e3);
    /* EBADF vs grammar order: dead fd + bad timespec */
    tag = "ebadf_eiv";
    bad.tv_sec = 0; bad.tv_nsec = 1000000000;
    r = pw2(dead, evs, 4, &bad, NULL, 8);
    PR("rc=%ld errno=%d", r, last_errno);
    /* non-epoll fd: a pipe fd as epfd */
    tag = "ebadf_pipefd";
    r = pw2(pf[0], evs, 4, &ts, NULL, 8);
    PR("rc=%ld errno=%d", r, last_errno);

    /* masked wait: SIGUSR1|SIGCHLD blocked, pending delivery
     * on restore; the full window elapses. */
    tag = "msk";
    struct sigaction sa = { 0 };
    sa.sa_sigaction = handler;
    sa.sa_flags = SA_SIGINFO;
    sigaction(SIGUSR1, &sa, NULL);
    int h0 = hit;
    pid_t c = fork();
    if (c == 0) {
        struct timespec ns = { 0, 60000000 };
        nanosleep(&ns, NULL);
        kill(getppid(), SIGUSR1);
        _exit(0);
    }
    sigemptyset(&mask);
    sigaddset(&mask, SIGUSR1);
    sigaddset(&mask, SIGCHLD);
    ts.tv_sec = 0; ts.tv_nsec = 300000000;
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    r = pw2(epfd, evs, 4, &ts, &mask, 8);
    clock_gettime(CLOCK_MONOTONIC, &t1);
    long el = (t1.tv_sec - t0.tv_sec) * 1000 +
              (t1.tv_nsec - t0.tv_nsec) / 1000000;
    waitpid(c, NULL, 0);
    PR("rc=%ld el=%ld hit=%d sig=%d code=%d pid=%d", r, el,
       (int)(hit - h0), (int)f_sig, (int)f_code, (int)f_pid);

    /* unmasked EINTR leg */
    tag = "ein";
    c = fork();
    if (c == 0) {
        struct timespec ns = { 0, 50000000 };
        nanosleep(&ns, NULL);
        kill(getppid(), SIGUSR1);
        _exit(0);
    }
    ts.tv_sec = 0; ts.tv_nsec = 400000000;
    r = pw2(epfd, evs, 4, &ts, NULL, 8);
    waitpid(c, NULL, 0);
    PR("rc=%ld hit=%d", r, (int)hit);

    return 0;
}
