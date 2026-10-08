/* rev-w25-map-shadow-stack independent host probe.
 * Re-derives every claimed map_shadow_stack(2) verdict on
 * 6.8.0-1061-aws (user_shstk in cpuinfo). No reuse of the
 * lane's probe sources. nr 453 invoked via raw syscall().
 */
#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>
#include <asm/prctl.h>

#ifndef ARCH_SHSTK_ENABLE
#define ARCH_SHSTK_ENABLE 0x4001
#endif

static long mss(unsigned long addr, unsigned long size, unsigned long flags) {
    errno = 0;
    long rc = syscall(453, addr, size, flags);
    if (rc == -1) return -errno;
    return rc;
}

static void pr(const char *tag, long rc) {
    printf("%-24s rc=%ld (errno %ld)\n", tag, rc, rc < 0 ? -rc : 0L);
}

/* A child that stores a byte into p[off]; exit status tells
 * whether the store faulted (SIGSEGV=139) or succeeded. */
static int child_store(void *p, size_t off) {
    pid_t pid = fork();
    if (pid == 0) {
        *(volatile char *)((char *)p + off) = 0xAB;
        _exit(0);
    }
    int st;
    waitpid(pid, &st, 0);
    return st;
}

static int child_read64(void *p, size_t off, unsigned long *out) {
    int fd[2];
    pipe(fd);
    pid_t pid = fork();
    if (pid == 0) {
        close(fd[0]);
        unsigned long v = *(volatile unsigned long *)((char *)p + off);
        write(fd[1], &v, 8);
        _exit(0);
    }
    close(fd[1]);
    int st;
    waitpid(pid, &st, 0);
    if (read(fd[0], out, 8) != 8) return -1;
    close(fd[0]);
    return st;
}

int main(void) {
    printf("kernel: ");
    fflush(stdout);
    system("uname -r");
    printf("== flag refusal ladder ==\n");
    pr("flags=0x2 sz4k", mss(0, 0x1000, 0x2));
    pr("flags=-1 sz4k", mss(0, 0x1000, -1ul));
    pr("flags=0xff sz4k", mss(0, 0x1000, 0xff));
    pr("flags=0 sz0", mss(0, 0, 0));

    printf("== size taxonomy (flags=SET_TOKEN) ==\n");
    for (unsigned long sz = 0; sz <= 9; sz++) {
        char t[32];
        snprintf(t, sizeof t, "flags=1 size=%lu", sz);
        pr(t, mss(0, sz, 1));
    }
    pr("flags=1 size=4097", mss(0, 4097, 1));
    pr("flags=1 size=4104", mss(0, 4104, 1));
    pr("flags=1 size=1<<40", mss(0, 1ul << 40, 1));

    printf("== addr taxonomy (flags=1, size=4096) ==\n");
    pr("addr=0x10000000 (<4G)", mss(0x10000000ul, 0x1000, 1));
    pr("addr=0x40126e (<4G+unalign)", mss(0x40126eul, 0x1000, 1));
    pr("addr=0x100000000 (=4G)", mss(0x100000000ul, 0x1000, 1));
    pr("addr=0x700000000123 (unalign)", mss(0x700000000123ul, 0x1000, 1));
    pr("addr=0x700000000000 (hint)", mss(0x700000000000ul, 0x1000, 1));

    printf("== token arithmetic ==\n");
    long m1 = mss(0, 0x1000, 1);
    printf("map sz4096: 0x%lx\n", m1);
    if (m1 > 0) {
        unsigned long tok = *(volatile unsigned long *)((char *)m1 + 0x1000 - 8);
        printf("token@+4088  = 0x%lx  expect (m+4096)|1 = 0x%lx\n",
               tok, (unsigned long)m1 + 0x1000 | 1);
    }
    long m2 = mss(0, 4104, 1);
    printf("map sz4104: 0x%lx\n", m2);
    if (m2 > 0) {
        unsigned long t_mid = *(volatile unsigned long *)((char *)m2 + 4096);
        unsigned long t_tail = *(volatile unsigned long *)((char *)m2 + 8184);
        printf("token@+4096  = 0x%lx  expect (m+4104)|1 = 0x%lx\n",
               t_mid, (unsigned long)m2 + 4104 | 1);
        printf("word@+8184   = 0x%lx  expect 0 (mid-map placement)\n", t_tail);
    }
    long m0 = mss(0, 0x1000, 0);
    printf("map flags=0: 0x%lx\n", m0);
    if (m0 > 0) {
        unsigned long tail = *(volatile unsigned long *)((char *)m0 + 0x1000 - 8);
        printf("tail@+4088   = 0x%lx  expect 0 (no token)\n", tail);
    }

    printf("== collision ==\n");
    if (m1 > 0) pr("re-map same addr", mss((unsigned long)m1, 0x1000, 1));

    printf("== store policy ==\n");
    long m3 = mss(0, 0x1000, 1);
    if (m3 > 0) {
        int st = child_store((void *)m3, 0);
        printf("plain store child st=%d (139=SIGSEGV)\n", st);
        long mp = mprotect((void *)m3, 0x1000, PROT_READ | PROT_WRITE);
        printf("mprotect(PROT_WRITE) rc=%ld\n", mp);
        int st2 = child_store((void *)m3, 8);
        printf("post-mprotect store st=%d (139=SIGSEGV)\n", st2);
    }

    printf("== fork token inheritance ==\n");
    long m4 = mss(0, 0x1000, 1);
    if (m4 > 0) {
        unsigned long ptok = *(volatile unsigned long *)((char *)m4 + 0x1000 - 8);
        unsigned long ctok = 0;
        int st = child_read64((void *)m4, 0x1000 - 8, &ctok);
        printf("parent tok=0x%lx child tok=0x%lx st=%d\n", ptok, ctok, st);
    }

    printf("== munmap / arch_prctl ==\n");
    if (m4 > 0) pr("munmap", munmap((void *)m4, 0x1000));
    errno = 0; { long _r = syscall(SYS_arch_prctl, ARCH_SHSTK_ENABLE, 1); pr("ARCH_SHSTK_ENABLE", _r == -1 ? -errno : _r); }
    return 0;
}
