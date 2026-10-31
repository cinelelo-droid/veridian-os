/*
 * vfs-e2e — the guest-side VFS syscall-surface probe (lane
 * ext-vfs-e2e). One file, one pass: openat(O_CREAT|O_WRONLY) ->
 * write -> close -> openat(O_RDONLY) -> read -> byte verify. /init
 * runs it twice, once on the ramfs mount (/ram) and once on the
 * tmpfs mount (/tmp), so one boot proves syscall delivery + buffer
 * copy + VFS in one path on both in-RAM fs types.
 *
 * Static binary (-static), staged at usr/bin/vfs-e2e by
 * post-build.sh alongside vsock-probe. Markers are `VFS-E2E`-tagged
 * single lines on stdout; the carrier serial log is the evidence
 * and the host pins needle it verbatim.
 */
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define PROBE_PATTERN "veridian-ldd vfs-e2e ext-vfs-e2e r1\n"
#define MARK "[VFS-E2E]"

static void fail(const char *path, const char *step)
{
    printf("%s fail path=%s step=%s errno=%d\n", MARK, path, step, errno);
    printf("%s done path=%s status=FAIL\n", MARK, path);
}

int main(int argc, char **argv)
{
    const char *path;
    char buf[128];
    const size_t plen = sizeof(PROBE_PATTERN) - 1;
    ssize_t nw, nr;
    int fd;

    if (argc != 2) {
        fprintf(stderr, "usage: %s <path>\n", argv[0]);
        return 2;
    }
    path = argv[1];

    printf("%s begin path=%s\n", MARK, path);

    fd = openat(AT_FDCWD, path, O_CREAT | O_WRONLY | O_TRUNC, 0644);
    if (fd < 0) {
        fail(path, "openat-create");
        return 1;
    }
    printf("%s openat-create fd=%d\n", MARK, fd);

    nw = write(fd, PROBE_PATTERN, plen);
    if (nw != (ssize_t)plen) {
        fail(path, "write");
        return 1;
    }
    printf("%s write n=%zd\n", MARK, nw);

    if (close(fd) != 0) {
        fail(path, "close");
        return 1;
    }
    printf("%s close rc=0\n", MARK);

    fd = openat(AT_FDCWD, path, O_RDONLY);
    if (fd < 0) {
        fail(path, "openat-open");
        return 1;
    }
    printf("%s openat-open fd=%d\n", MARK, fd);

    memset(buf, 0, sizeof(buf));
    nr = read(fd, buf, sizeof(buf));
    if (nr < 0) {
        fail(path, "read");
        return 1;
    }
    printf("%s read n=%zd\n", MARK, nr);

    if (close(fd) != 0) {
        fail(path, "close2");
        return 1;
    }
    printf("%s close2 rc=0\n", MARK);

    if (nr != (ssize_t)plen || memcmp(buf, PROBE_PATTERN, plen) != 0) {
        printf("%s verify match=0\n", MARK);
        printf("%s done path=%s status=FAIL\n", MARK, path);
        return 1;
    }
    printf("%s verify match=1\n", MARK);
    printf("%s done path=%s status=PASS\n", MARK, path);
    return 0;
}
