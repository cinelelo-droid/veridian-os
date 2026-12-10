/*
 * payload-test — the L16 reproducible-payload smoke binary.
 *
 * Built -static by tools/build-linux-payload.sh (host gcc, glibc) and
 * staged as /usr/bin/payload-test in the initramfs. Proves, from inside
 * the guest, that a freshly compiled static binary runs with no loader:
 * it prints the uname tuple, does a write/read round-trip through the
 * guest tmpfs, and exits 0. `--fail` exits 3 after the start marker so
 * the checker's negative path is behavioral, not a string hunt.
 *
 * Markers (one per line, stable spellings):
 *   [L16-PAYLOAD-TEST] start
 *   [L16-PAYLOAD-TEST] uname sysname=<s> release=<r> machine=<m>
 *   [L16-PAYLOAD-TEST] file-roundtrip ok
 *   [L16-PAYLOAD-TEST] ok
 */
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/utsname.h>

static const char PAYLOAD[] = "veridian-l16-payload\n";
static const char PATH[] = "/tmp/l16-payload-test.txt";

int main(int argc, char **argv)
{
    struct utsname un;
    char buf[64];
    FILE *f;
    size_t n;

    printf("[L16-PAYLOAD-TEST] start\n");
    fflush(stdout);

    if (argc > 1 && strcmp(argv[1], "--fail") == 0) {
        printf("[L16-PAYLOAD-TEST] fail (injected)\n");
        fflush(stdout);
        return 3;
    }

    if (uname(&un) != 0) {
        perror("uname");
        return 1;
    }
    printf("[L16-PAYLOAD-TEST] uname sysname=%s release=%s machine=%s\n",
           un.sysname, un.release, un.machine);

    f = fopen(PATH, "w");
    if (f == NULL) {
        perror("fopen write");
        return 1;
    }
    if (fputs(PAYLOAD, f) < 0 || fclose(f) != 0) {
        perror("write");
        return 1;
    }
    f = fopen(PATH, "r");
    if (f == NULL) {
        perror("fopen read");
        return 1;
    }
    n = fread(buf, 1, sizeof(buf) - 1, f);
    fclose(f);
    buf[n] = '\0';
    if (strcmp(buf, PAYLOAD) != 0) {
        fprintf(stderr, "[L16-PAYLOAD-TEST] roundtrip mismatch: %s", buf);
        return 2;
    }
    printf("[L16-PAYLOAD-TEST] file-roundtrip ok\n");
    printf("[L16-PAYLOAD-TEST] ok\n");
    fflush(stdout);
    return 0;
}
