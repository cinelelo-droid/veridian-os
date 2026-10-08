/* rev-w25-fchmodat2 boxed legs: ro-mount + nobody-chmod.
 * usage: rev-f2-priv rom <path>      (run inside unshare -Urm, path on ro mount)
 *        rev-f2-priv cld <path>      (run as real root; setuid 65534 then chmod)
 */
#define _GNU_SOURCE
#include <sys/syscall.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
int main(int argc, char **argv) {
    if (!strcmp(argv[1], "cld")) {
        if (setuid(65534)) { printf("PROBE cldsetup rc=-1 errno=%d\n", errno); return 99; }
    }
    long r = syscall(452, AT_FDCWD, argv[2], 0600, 0);
    printf("PROBE %-8s rc=%ld errno=%d\n", argv[1], r, r < 0 ? errno : 0);
    fflush(stdout);
    return r < 0 ? errno : 0;
}
