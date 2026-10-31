/*
 * time-probe — the guest-side advancing-time probe the ext-time-e2e
 * lane names (e2e path: guest reads advancing time). Reads the guest
 * clock twice back-to-back through BOTH delivery paths:
 *
 *   - libc clock_gettime(2) (glibc: the vDSO fast path when
 *     AT_SYSINFO_EHDR is present, transparent syscall fallback
 *     otherwise) — the path a normal C caller takes;
 *   - the raw clock_gettime(2) syscall — the fallback path itself.
 *
 * Each path must show t2 > t1 (advance) with a sane magnitude for a
 * back-to-back read (0 < delta < 60 s). A third pair brackets a
 * 100 ms nanosleep: its return is the TSC-deadline tick-delivery
 * proof (the wake needs the registered clockevent to fire), and the
 * pair's delta must land at sleep-scale magnitude (>= 50 ms, < 60 s).
 * The verdict rides CLOCK_MONOTONIC: on this guest the clocksource
 * chain reaches `clocksource: Switched to clocksource tsc`, so
 * advancing reads + a returning sleep are the end-to-end proof of the
 * TSC-deadline tick + timekeeping + vDSO delivery chain -- or the
 * lane records the verbatim bound where the guest parked instead.
 *
 * Prints one [TIME-PROBE] line per observation plus a `done` verdict
 * to stdout (the init console). Two invocation shapes:
 *
 *   - default: park forever afterwards -- the non-exiting userspace
 *     form, runnable as an rdinit= target;
 *   - `--hook`: return after the verdict (the /init pre-shell hook
 *     form, so the shell still takes the console).
 *
 * Static binary (-static, uClibc/glibc alike) — runs inside the
 * initramfs with no loader. Source of record: staged as
 * usr/bin/time-probe by the recipe post-build hook (post-build.sh).
 */
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <sys/syscall.h>

#ifndef AT_SYSINFO_EHDR
#define AT_SYSINFO_EHDR 33
#endif

/* A back-to-back pair must land inside this window: > 0 proves the
 * clock advanced, < 60 s proves it advanced at a sane magnitude (no
 * epoch-scale garbage, no wrap, no frozen counter reported as move).
 */
#define TIME_PROBE_MAX_DELTA_NS 60000000000LL
/* The sleep pair must land at sleep scale: the timer wake can only
 * happen after the clockevent fires, so a sub-50 ms delta means no
 * real sleep happened (early return / undelivered wake class). */
#define TIME_PROBE_SLEEP_NS 100000000LL
#define TIME_PROBE_MIN_SLEEP_DELTA_NS 50000000LL

static long long ts_ns(const struct timespec *ts)
{
    return (long long)ts->tv_sec * 1000000000LL + (long long)ts->tv_nsec;
}

/* use_syscall=0 -> libc (vDSO fast path / libc fallback);
 * use_syscall=1 -> raw clock_gettime(2). */
static int read_monotonic(int use_syscall, struct timespec *ts)
{
    long rc;
    if (use_syscall) {
        rc = syscall(SYS_clock_gettime, CLOCK_MONOTONIC, ts);
        return rc == 0 ? 0 : -1;
    }
    return clock_gettime(CLOCK_MONOTONIC, ts);
}

/* The auxiliary vector, walked off the stack layout (envp strings,
 * envp NULL, auxv pairs) — no getauxval dependency and no /proc need,
 * so the vdso presence check works with any libc even before the
 * initramfs filesystems are mounted. */
static unsigned long auxv_lookup(unsigned long type)
{
    extern char **environ;
    unsigned long *a = (unsigned long *)environ;

    while (*a)
        a++;
    a++;
    while (*a) {
        if (a[0] == type)
            return a[1];
        a += 2;
    }
    return 0;
}

static void emit_pair(const char *label, int use_syscall, int *all_advance,
                      int *all_magnitude)
{
    struct timespec t1, t2;
    long long d1, d2, delta;
    int advance_ok, magnitude_ok;

    if (read_monotonic(use_syscall, &t1) != 0 ||
        read_monotonic(use_syscall, &t2) != 0) {
        printf("[TIME-PROBE] %s monotonic read failed\n", label);
        fflush(stdout);
        *all_advance = 0;
        *all_magnitude = 0;
        return;
    }
    d1 = ts_ns(&t1);
    d2 = ts_ns(&t2);
    delta = d2 - d1;
    advance_ok = delta > 0;
    magnitude_ok = delta > 0 && delta < TIME_PROBE_MAX_DELTA_NS;
    *all_advance = *all_advance && advance_ok;
    *all_magnitude = *all_magnitude && magnitude_ok;
    printf("[TIME-PROBE] %s monotonic t1_ns=%lld t2_ns=%lld delta_ns=%lld "
           "advance_ok=%d magnitude_ok=%d\n",
           label, d1, d2, delta, advance_ok, magnitude_ok);
    fflush(stdout);
}

static void emit_sleep_pair(const char *label, int use_syscall, int *tick_ok)
{
    struct timespec t1, t2, req, rem;
    long long delta;
    int sleep_rc;

    if (read_monotonic(use_syscall, &t1) != 0) {
        printf("[TIME-PROBE] %s sleep t1 read failed\n", label);
        fflush(stdout);
        *tick_ok = 0;
        return;
    }
    req.tv_sec = 0;
    req.tv_nsec = TIME_PROBE_SLEEP_NS;
    sleep_rc = 0;
    while (nanosleep(&req, &rem) != 0) {
        if (errno != EINTR) {
            sleep_rc = -1;
            break;
        }
        req = rem;
    }
    if (read_monotonic(use_syscall, &t2) != 0) {
        printf("[TIME-PROBE] %s sleep t2 read failed\n", label);
        fflush(stdout);
        *tick_ok = 0;
        return;
    }
    delta = ts_ns(&t2) - ts_ns(&t1);
    if (sleep_rc != 0
        || !(delta >= TIME_PROBE_MIN_SLEEP_DELTA_NS
             && delta < TIME_PROBE_MAX_DELTA_NS)) {
        *tick_ok = 0;
    }
    printf("[TIME-PROBE] %s sleep delta_ns=%lld sleep_rc=%d tick_scale_ok=%d\n",
           label, delta, sleep_rc,
           sleep_rc == 0
               && delta >= TIME_PROBE_MIN_SLEEP_DELTA_NS
               && delta < TIME_PROBE_MAX_DELTA_NS);
    fflush(stdout);
}

int main(int argc, char **argv)
{
    unsigned long vdso_ehdr;
    int all_advance = 1, all_magnitude = 1, tick_ok = 1;
    int hook = argc > 1 && strcmp(argv[1], "--hook") == 0;

    vdso_ehdr = auxv_lookup(AT_SYSINFO_EHDR);

    printf("[TIME-PROBE] start pid=%d\n", (int)getpid());
    printf("[TIME-PROBE] vdso AT_SYSINFO_EHDR=0x%lx present=%d\n",
           vdso_ehdr, vdso_ehdr != 0);
    fflush(stdout);

    emit_pair("libc", 0, &all_advance, &all_magnitude);
    emit_pair("syscall", 1, &all_advance, &all_magnitude);
    emit_sleep_pair("libc", 0, &tick_ok);
    emit_sleep_pair("syscall", 1, &tick_ok);

    printf("[TIME-PROBE] done advance_ok=%d magnitude_ok=%d tick_ok=%d\n",
           all_advance, all_magnitude, tick_ok);
    fflush(stdout);

    if (hook)
        return 0;

    /* park — non-exiting userspace by construction */
    for (;;)
        pause();
    return 0;
}
