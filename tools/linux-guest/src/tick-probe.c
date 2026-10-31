/* veridian-ldd w24-guest-tick guest probe -- runs inside the
 * carrier guest under the `tickprobe` cmdline gate, driven by
 * /init the same way rng-probe/con-probe are (see
 * rootfs-overlay/init).
 *
 * Emits every marker raw on COM1 (ioperm + outb) like the other
 * probes: the carrier drains COM1 directly, which is the only
 * channel that provably reaches the host log under loglevel=3.
 *
 * The lane's claim: the guest never had jiffies -- the LAPIC
 * TSC-deadline model fired every armed deadline ~1 exit after the
 * WRMSR instead of at the real expiry, so hrtimer_interrupt ran
 * early every time, the clockevent reprogram loop never reached
 * a real tick boundary, and every blocking wait parked forever.
 *
 * The probe proves the fix end-to-end from the guest's own
 * clock domains:
 *   - times(2) returns clock ticks straight off jiffies_64:
 *     two samples around a real sleep must differ.
 *   - nanosleep(2) / clock_nanosleep must RETURN (a hrtimer
 *     expiry woke the sleeper at the armed deadline).
 *   - poll(2) with a timeout is a timed wait that must return
 *     ~on time (measured against CLOCK_MONOTONIC, which rides
 *     the guest's real TSC clocksource and always advanced).
 *   - sysinfo(2).uptime is the classic jiffies-derived uptime
 *     readout -- a second witness it moves.
 *
 *   [tickprobe] begin
 *   [tickprobe] j0=<ticks> mono=<ms>
 *   [tickprobe] nsleep rc=<rc> dt_ms=<elapsed> j=<ticks> dj=<delta>
 *   [tickprobe] poll rc=<rc> dt_ms=<elapsed> j=<ticks>
 *   [tickprobe] sysinfo uptime=<sec>s
 *   [tickprobe] done
 */
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/sysinfo.h>
#include <sys/times.h>
#include <time.h>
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

static void out(const char *fmt, ...)
{
    char buf[512];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(buf, sizeof(buf), fmt, ap);
    va_end(ap);
    com1_raw(buf);
}

static long long mono_ms(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0)
        return -1;
    return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

int main(void)
{
    struct tms tms;
    long long j0, j1, j2, m0, m1, m2;
    struct timespec req;
    int rc;

    out("[tickprobe] begin\n");

    j0 = (long long)times(&tms);
    m0 = mono_ms();
    out("[tickprobe] j0=%lld mono=%lld\n", j0, m0);

    /* A real hrtimer wait -- 400 ms. Under the anchored model
     * this parked forever (every deadline fired one exit early,
     * so the reprogram loop never let an expiry elapse). */
    req.tv_sec = 0;
    req.tv_nsec = 400 * 1000 * 1000;
    rc = nanosleep(&req, NULL);
    m1 = mono_ms();
    j1 = (long long)times(&tms);
    out("[tickprobe] nsleep rc=%d dt_ms=%lld j=%lld dj=%lld\n",
        rc, m1 - m0, j1, j1 - j0);

    /* A timed wait with a hard deadline -- poll's timeout rides
     * the same hrtimer wheel; measure elapsed against the real
     * monotonic clock. */
    m1 = mono_ms();
    rc = poll(NULL, 0, 300);
    m2 = mono_ms();
    j2 = (long long)times(&tms);
    out("[tickprobe] poll rc=%d dt_ms=%lld j=%lld dj=%lld\n",
        rc, m2 - m1, j2, j2 - j1);

    /* The classic jiffies-derived uptime readout (sysinfo
     * uptime is jiffies_64-based on this kernel). */
    {
        struct sysinfo si;
        if (sysinfo(&si) == 0)
            out("[tickprobe] sysinfo uptime=%lds\n", si.uptime);
        else
            out("[tickprobe] sysinfo rc=-1\n");
    }

    /* Verdict line -- the pin keys on the raw numbers, the
     * verdict is the legible summary. */
    out("[tickprobe] verdict jiffies=%s sleeps=%s\n",
        j2 > j0 ? "advancing" : "frozen",
        j2 > j0 ? "waking" : "parked");

    out("[tickprobe] done\n");
    return 0;
}
