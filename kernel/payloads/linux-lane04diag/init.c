// lane04 diagnostic /init — emits the contract marker via every plausible
// path so a single run discriminates stdio-buffering vs kernel-tty vs VMM.
#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <sys/io.h>
#include <time.h>

static const char MARKER[] = "VeridianOS Linux guest init reached";

int main(void) {
    /* Path A: raw write(2) — no stdio buffer between us and the tty. */
    write(1, "lane04 init: raw-write begin\n", 29);
    write(1, MARKER, sizeof(MARKER) - 1);
    write(1, "\n", 1);
    write(1, "lane04 init: raw-write end\n", 27);

    /* Path B: stdio with an explicit flush — tests buffered-vs-flushed. */
    printf("%s\n", MARKER);
    fflush(stdout);
    write(1, "lane04 init: stdio-fflush done\n", 31);

    /* Path C: ioperm + outb straight to COM1 — bypasses the kernel tty
       layer entirely; the VMM IOIO intercept delivers bytes to the
       emulated UART at CPL3. */
    if (ioperm(0x3f8, 8, 1) == 0) {
        const char *pfx = "lane04 init: ioperm-outb COM1 OK\r\n";
        for (const char *p = pfx; *p; p++) {
            while (!(inb(0x3fd) & 0x20)) { }
            outb((unsigned char)*p, 0x3f8);
        }
        for (const char *p = MARKER; *p; p++) {
            while (!(inb(0x3fd) & 0x20)) { }
            outb((unsigned char)*p, 0x3f8);
        }
        while (!(inb(0x3fd) & 0x20)) { }
        outb('\r', 0x3f8);
        while (!(inb(0x3fd) & 0x20)) { }
        outb('\n', 0x3f8);
    } else {
        write(1, "lane04 init: ioperm denied\n", 27);
    }

    for (;;) {
        struct timespec ts = { .tv_sec = 60, .tv_nsec = 0 };
        nanosleep(&ts, 0);
    }
}
