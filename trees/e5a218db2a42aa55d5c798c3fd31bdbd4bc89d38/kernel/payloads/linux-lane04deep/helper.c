// lane04 deep-init helper — the second ring-3 program. Runs from a
// fork+execve of /init, proves exec works end-to-end (new address space,
// argv/env, its own exit status), and writes to both fds to show fd
// plumbing survives exec.
#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    char buf[128];
    int n = snprintf(buf, sizeof buf,
                     "lane04 helper: exec'd ok argc=%d argv0=%s pid=%ld\n",
                     argc, argc > 0 ? argv[0] : "?", (long)getpid());
    write(1, buf, n > 0 ? (size_t)n : 0);
    write(2, "lane04 helper: stderr path ok\n", 30);
    return 42;
}
