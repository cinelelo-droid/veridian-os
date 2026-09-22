/*
 * vsock-probe — the guest-side AF_VSOCK probe the K legs name
 * (r31-k/r38-k NOTES: `vsock-test --peer-cid 2 --peer-port 1024
 * --expect-connect` then a fixed-pattern write). Connects a
 * SOCK_STREAM to the host endpoint the VB1 accepter binds
 * (vbridge_contract: VB_VSOCK_HOST_CID=2, VB_VSOCK_PORT=1024),
 * writes a fixed pattern, optionally waits for one reply frame.
 *
 * Static binary (uClibc, -static) — runs inside the Buildroot
 * initramfs with no loader. Not the vbridge daemon: this is the
 * transport probe only; the session machine is the daemon's, and
 * the daemon stays recorded-absent until the guest crate lands.
 */
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

/* linux/vm_sockets.h shape, self-contained so no headers are
 * required beyond libc's socket plumbing. */
#ifndef AF_VSOCK
#define AF_VSOCK 40
#endif
#ifndef VMADDR_CID_ANY
#define VMADDR_CID_ANY 0xFFFFFFFFu
#endif
struct sockaddr_vm {
    unsigned short svm_family;
    unsigned short svm_reserved1;
    unsigned int svm_port;
    unsigned int svm_cid;
    unsigned char svm_zero[4];
};

#define PROBE_PATTERN "veridian-ldd vsock-probe r38-6\n"

static void usage(const char *argv0)
{
    fprintf(stderr,
        "usage: %s [--peer-cid N] [--peer-port N] [--expect-connect] "
        "[--expect-reply]\n",
        argv0);
}

int main(int argc, char **argv)
{
    unsigned int peer_cid = 2;    /* VB_VSOCK_HOST_CID */
    unsigned int peer_port = 1024; /* VB_VSOCK_PORT */
    int expect_connect = 0;
    int expect_reply = 0;

    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "--peer-cid") && i + 1 < argc) {
            peer_cid = (unsigned int)strtoul(argv[++i], NULL, 0);
        } else if (!strcmp(argv[i], "--peer-port") && i + 1 < argc) {
            peer_port = (unsigned int)strtoul(argv[++i], NULL, 0);
        } else if (!strcmp(argv[i], "--expect-connect")) {
            expect_connect = 1;
        } else if (!strcmp(argv[i], "--expect-reply")) {
            expect_reply = 1;
        } else if (!strcmp(argv[i], "--help") || !strcmp(argv[i], "-h")) {
            usage(argv[0]);
            return 0;
        } else {
            usage(argv[0]);
            return 64;
        }
    }

    int fd = socket(AF_VSOCK, SOCK_STREAM, 0);
    if (fd < 0) {
        printf("[VSOCK-PROBE] socket failed errno=%d (%s)\n",
               errno, strerror(errno));
        return 1;
    }
    printf("[VSOCK-PROBE] socket ok\n");

    struct sockaddr_vm addr;
    memset(&addr, 0, sizeof(addr));
    addr.svm_family = AF_VSOCK;
    addr.svm_port = peer_port;
    addr.svm_cid = peer_cid;

    if (connect(fd, (struct sockaddr *)&addr, sizeof(addr)) < 0) {
        printf("[VSOCK-PROBE] connect cid=%u port=%u failed errno=%d (%s)\n",
               peer_cid, peer_port, errno, strerror(errno));
        close(fd);
        return expect_connect ? 2 : 1;
    }
    printf("[VSOCK-PROBE] connect cid=%u port=%u ok\n", peer_cid, peer_port);

    const char *pat = PROBE_PATTERN;
    ssize_t n = write(fd, pat, strlen(pat));
    if (n < 0) {
        printf("[VSOCK-PROBE] write failed errno=%d (%s)\n",
               errno, strerror(errno));
        close(fd);
        return 3;
    }
    printf("[VSOCK-PROBE] tx bytes=%zd pattern=%s", n, pat);

    if (expect_reply) {
        char buf[256];
        ssize_t r = read(fd, buf, sizeof(buf) - 1);
        if (r < 0) {
            printf("[VSOCK-PROBE] reply failed errno=%d (%s)\n",
                   errno, strerror(errno));
            close(fd);
            return 4;
        }
        buf[r] = '\0';
        printf("[VSOCK-PROBE] rx bytes=%zd data=%s\n", r, buf);
    }

    close(fd);
    printf("[VSOCK-PROBE] done\n");
    return 0;
}
