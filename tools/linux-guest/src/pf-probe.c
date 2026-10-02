/*
 * pf-probe -- the guest-side controlled page-fault probe for the
 * w16-pf-delivery lane. Runs inside the Buildroot initramfs under
 * the Veridian VMX hypervisor; every marker goes to /dev/console
 * (the carrier's serial log) so the leg's own `w16 pfd`/`w16 inj`
 * exit-side lines pair with the guest's view verbatim.
 *
 * The probe exercises the recoverable #PF path the lane is built
 * to witness end to end -- VM-exit #PF -> leg reflect-inject ->
 * guest IDT #PF entry (CR2 + error code) -> do_page_fault resolves
 * the mapping -> iret back to the faulting userspace instruction:
 *
 *   1. `w16 pfprobe begin` -- announce before any touch.
 *   2. `w16 pfprobe touch va=0x...` -- the fresh demand-fault VA:
 *      an anonymous mmap page, committed present=N, so the first
 *      write raises a real #PF whose CR2 is exactly this address.
 *   3. `w16 pfprobe touched` -- reached only if the fault resolved
 *      and the faulting instruction completed (the store lands).
 *   4. `w16 pfprobe continued` -- the verdict the lane names:
 *      execution carried on past the resolved fault site, no
 *      escalation (#DF/#TF would have oopsed; a wrong CR2 would
 *      have faulted the same way again or SIGSEGV'd the probe).
 *
 * A second page is faulted through a read instead of a write to
 * vary the error-code bits the log records (bit0 present, bit1
 * write, bit4 ifetch stay 0 for data accesses in ring 3).
 *
 * Static binary (uClibc/musl, -static) -- no loader in initramfs.
 */
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/mman.h>
#include <unistd.h>

#define PROBE_BEGIN "veridian-ldd guest: w16 pfprobe begin\n"
#define PROBE_CONT "veridian-ldd guest: w16 pfprobe continued\n"

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * UART model even when the guest's console plumbing is down. */
static void com1_raw(const char *msg)
{
#if defined(__x86_64__) || defined(__i386__)
    if (ioperm(0x3f8, 8, 1) != 0)
        return;
    /* Poll LSR THRE before each byte like a polled 8250 console. */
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

static void console_line(const char *msg)
{
    /* The raw COM1 write always fires -- the carrier drains the
     * same line the earlycon/bootconsole uses. Then the device
     * paths: /dev/kmsg (printk fan-out), /dev/console, /dev/ttyS0,
     * stdout last for standalone runs under a shell. */
    com1_raw(msg);
    FILE *con = fopen("/dev/kmsg", "w");
    if (con == NULL) {
        con = fopen("/dev/console", "w");
    }
    if (con == NULL) {
        con = fopen("/dev/ttyS0", "w");
    }
    if (con != NULL) {
        fputs(msg, con);
        fflush(con);
        fclose(con);
    } else {
        fputs(msg, stdout);
        fflush(stdout);
    }
}

static void console_va(const char *prefix, unsigned long va)
{
    char buf[96];
    snprintf(buf, sizeof(buf), "veridian-ldd guest: %s va=0x%lx\n",
        prefix, va);
    console_line(buf);
}

int main(void)
{
    volatile unsigned long sink = 0;
    unsigned long page = (unsigned long)sysconf(_SC_PAGESIZE);

    console_line(PROBE_BEGIN);

    unsigned char *map = mmap(NULL, page * 4,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (map == MAP_FAILED) {
        char buf[96];
        snprintf(buf, sizeof(buf),
            "veridian-ldd guest: w16 pfprobe mmap failed errno=%d\n",
            errno);
        console_line(buf);
        return 1;
    }

    /* Demand-fault a write to an unmapped anonymous page -- the
     * fault the lane's exit-side `w16 pfd`/`w16 inj` lines witness
     * with err bit1 set (write, not-present, user). */
    console_va("w16 pfprobe touch", (unsigned long)map);
    map[0] = 0xA5;
    console_line("veridian-ldd guest: w16 pfprobe touched wr\n");

    /* A second fault on a read path -- the error code drops bit1,
     * so the log shows the resolved-vs-signalled distinction rides
     * the same door. */
    console_va("w16 pfprobe read", (unsigned long)map + page);
    sink += map[page];

    /* A third -- deeper into the region, after the two resolves,
     * so the log records a clean back-to-back delivery pair. */
    console_va("w16 pfprobe touch2", (unsigned long)map + page * 2);
    map[page * 2] = 0x5A;
    console_line("veridian-ldd guest: w16 pfprobe touched wr2\n");

    if (sink == 0) {
        /* Reads of never-written pages return 0 -- sink stays 0;
         * it exists only to keep the read from being optimized
         * out. Consume it so the store ordering is observably
         * real. */
        console_line("veridian-ldd guest: w16 pfprobe sink=0\n");
    }

    console_line(PROBE_CONT);
    munmap(map, page * 4);
    return 0;
}
