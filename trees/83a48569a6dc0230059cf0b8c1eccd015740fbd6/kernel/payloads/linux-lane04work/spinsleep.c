// lane04 spinsleep — guest scheduling-latency probe (HLT-bound audit).
//
// Two modes:
//   spinsleep hog <ms>        pure userspace busy-spin for <ms> of
//                             CLOCK_MONOTONIC (vDSO — no syscalls, so
//                             ZERO guest VM-exits), then exit. Used in
//                             the background to test whether another
//                             guest task can be scheduled/preempted
//                             while a CPU-bound task runs.
//   spinsleep sleep <ms>      nanosleep(<ms>) then print the MEASURED
//                             elapsed time. Concurrent with `hog`: if
//                             the guest scheduler can preempt, elapsed
//                             ≈ <ms>; if scheduling is HLT-bound (no
//                             periodic VM-exit source), the wake waits
//                             for hog's voluntary exit → elapsed ≈ hog.
//   spinsleep alt <ms> <n>    n phases of (busy-spin <ms> + nanosleep
//                             <ms>), printing the measured wall time of
//                             each phase — reveals whether ticks land
//                             during spin (preemption-capable) or only
//                             at sleep boundaries (HLT-bound).
//
// Prints [SS] lines on stdout. Static glibc: gcc -O2 -static.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static long now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000L + ts.tv_nsec / 1000000L;
}

static void spin_ms(long ms) {
    long end = now_ms() + ms;
    /* clock_gettime resolves through the vDSO (rdtsc) — no syscall, no
       interceptable instruction, so this loop generates no VM-exits:
       exactly the HLT-bound probe the audit calls for. */
    while (now_ms() < end)
        ;
}

int main(int argc, char **argv) {
    if (argc < 3) {
        dprintf(2, "usage: spinsleep hog <ms> | alt <ms> <iters>\n");
        return 2;
    }
    long ms = atol(argv[2]);
    if (strcmp(argv[1], "hog") == 0) {
        long t0 = now_ms();
        dprintf(1, "[SS] hog start %ldms target\n", ms);
        spin_ms(ms);
        dprintf(1, "[SS] hog done actual=%ldms\n", now_ms() - t0);
        return 0;
    }
    if (strcmp(argv[1], "sleep") == 0) {
        struct timespec req = { ms / 1000, (ms % 1000) * 1000000L };
        long t0 = now_ms();
        nanosleep(&req, NULL);
        dprintf(1, "[SS] sleep target=%ldms actual=%ldms\n", ms, now_ms() - t0);
        return 0;
    }
    if (strcmp(argv[1], "alt") == 0 && argc >= 4) {
        int iters = atoi(argv[3]);
        for (int i = 0; i < iters; i++) {
            long t0 = now_ms();
            spin_ms(ms);
            long sp = now_ms() - t0;
            struct timespec req = { ms / 1000, (ms % 1000) * 1000000L };
            t0 = now_ms();
            nanosleep(&req, NULL);
            long sl = now_ms() - t0;
            dprintf(1, "[SS] alt %d/%d spin=%ldms sleep=%ldms\n",
                    i + 1, iters, sp, sl);
        }
        return 0;
    }
    dprintf(2, "[SS] bad args\n");
    return 2;
}
