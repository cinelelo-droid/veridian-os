/* rev-w25-process-madvise: independent host re-probe of the
 * process_madvise(2) gate order + family taxonomy on
 * 6.8.0-1061-aws. libc syscall() + pidfd_open + fork, NOT
 * the lane's nostdlib persona. Run under:
 *   sudo -n unshare --fork --pid --mount-proc -Urn ./mv-reprobe   (fam2)
 *   sudo -n unshare --fork --pid --mount-proc ./mv-reprobe       (fam1)
 * Prints one line per leg: name rc=<syscall ret>. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <unistd.h>

#ifndef MADV_COLLAPSE
#define MADV_COLLAPSE 25
#endif
#ifndef MADV_COLD
#define MADV_COLD 20
#endif
#ifndef MADV_PAGEOUT
#define MADV_PAGEOUT 21
#endif

static char cht_tgt[4096] __attribute__((aligned(4096)));

static long raw_sc(long nr, long a1, long a2, long a3, long a4, long a5)
{
    /* raw x86_64 syscall -- returns the kernel's verbatim rax
     * (-errno included), no glibc -1/errno flattening. */
    long r;
    register long r10 __asm__("r10") = a4;
    register long r8 __asm__("r8") = a5;
    __asm__ volatile("syscall"
                     : "=a"(r)
                     : "a"(nr), "D"(a1), "S"(a2), "d"(a3), "r"(r10), "r"(r8)
                     : "rcx", "r11", "memory");
    return r;
}
static long pmadvise(int pfd, const struct iovec *v, unsigned long n,
                     int adv, unsigned long fl)
{
    return raw_sc(440, pfd, (long)v, (long)n, adv, (long)fl);
}
static long pidfd_open(long pid, long fl)
{
    return raw_sc(434, pid, fl, 0, 0, 0);
}

static void leg(const char *name, long rc)
{
    printf("%-24s rc=%ld\n", name, rc);
    fflush(stdout);
}

/* priv-drop child: report {su, pfd, pmrc} over a pipe. */
static void drop_leg(int use_parent, int wr)
{
    int pfd;
    long su, rc;
    long rep[3];
    struct iovec v;
    static char tgt[4096] __attribute__((aligned(4096)));
    if (use_parent)
        pfd = (int)pidfd_open(getppid(), 0);
    else
        pfd = (int)pidfd_open(getpid(), 0);
    su = setuid(1);
    v.iov_base = tgt;
    v.iov_len = 4096;
    rc = pmadvise(pfd, &v, 1, use_parent ? MADV_PAGEOUT : MADV_COLD, 0);
    rep[0] = su;
    rep[1] = pfd;
    rep[2] = rc;
    {
        ssize_t ig = write(wr, rep, sizeof(rep));
        (void)ig;
    }
    _exit(0);
}

int main(void)
{
    static char tgt[8192] __attribute__((aligned(4096)));
    struct iovec v, v2[2];
    long rc, rc2, rc3;
    int pfd, pfd2, pipefd[2];
    pid_t c;
    int st;
    long rep[3];
    char a;
    ssize_t ig;

    printf("mv-reprobe: host 6.8.0-1061-aws\n");
    tgt[0] = 0x5a;
    tgt[4096] = 0x5b;

    printf("pid=%d ppid=%d uid=%d euid=%d\n", getpid(), getppid(),
           getuid(), geteuid());

    pfd = (int)pidfd_open(getpid(), 0);
    leg("pfo_self", pfd);

    /* family detector: COLD on own page */
    v.iov_base = tgt;
    v.iov_len = 4096;
    rc = pmadvise(pfd, &v, 1, MADV_COLD, 0);
    leg("gpd_cold_self", rc);

    rc = pmadvise(pfd, &v, 1, MADV_PAGEOUT, 0);
    leg("pgt_self", rc);
    rc = pmadvise(pfd, &v, 1, MADV_WILLNEED, 0);
    leg("wnr_self", rc);
    rc = pmadvise(pfd, &v, 1, MADV_COLLAPSE, 0);
    leg("clp_self", rc);

    /* VM_LOCKED page + COLD */
    rc2 = mlock(tgt, 4096);
    rc = pmadvise(pfd, &v, 1, MADV_COLD, 0);
    munlock(tgt, 4096);
    printf("%-24s lk=%ld rc=%ld\n", "lck_locked", rc2, rc);

    /* misaligned iov_base */
    v.iov_base = tgt + 3;
    v.iov_len = 4097;
    rc = pmadvise(pfd, &v, 1, MADV_COLD, 0);
    leg("mis_align", rc);
    v.iov_base = tgt;
    v.iov_len = 4096;

    /* flags grammar: flags!=0 is the FIRST gate */
    rc = pmadvise(pfd, &v, 1, MADV_COLD, 1);
    leg("fl1_flag1", rc);
    rc = pmadvise(pfd, &v, 1, MADV_COLD, ~0UL);
    leg("fl2_flagFF", rc);
    rc = pmadvise(-1, &v, 1, MADV_COLD, 1);
    leg("fbf_flag1_badfd", rc);
    rc = pmadvise(pfd, (struct iovec *)-1L, 1, MADV_COLD, 1);
    leg("flag_over_badvec", rc);

    /* zero-length legs */
    rc = pmadvise(pfd, &v, 0, MADV_COLD, 0);
    leg("vl0_vlen0", rc);
    v.iov_len = 0;
    rc = pmadvise(pfd, &v, 1, MADV_COLD, 0);
    leg("zln_iovlen0", rc);
    v.iov_len = 4096;

    /* iovec grammar: import_iovec precedes pidfd_get_task */
    rc = pmadvise(pfd, (struct iovec *)-1L, 1, MADV_COLD, 0);
    leg("vbf_badvec", rc);
    rc = pmadvise(-1, (struct iovec *)-1L, 1, MADV_COLD, 0);
    leg("vbd_badvec_badfd", rc);
    {
        void *pn = mmap(0, 4096, PROT_NONE,
                        MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        rc = pmadvise(pfd, (struct iovec *)pn, 1, MADV_COLD, 0);
        leg("vpn_vec_prot_none", rc);
        if (pn != MAP_FAILED)
            munmap(pn, 4096);
    }
    rc = pmadvise(pfd, &v, 0x100000, MADV_COLD, 0);
    leg("vln_maxiov", rc);
    /* vec gate before behavior gate: bad vec + bad advice */
    rc = pmadvise(pfd, (struct iovec *)-1L, 1, 0x7fffffff, 0);
    leg("vec_over_badbehav", rc);
    /* pidfd before behavior: bad fd + bad advice -> EBADF wins */
    rc = pmadvise(-1, &v, 1, 0x7fffffff, 0);
    leg("pidfd_over_badbehav", rc);

    /* two-iovec scatter */
    v2[0].iov_base = tgt;
    v2[0].iov_len = 4096;
    v2[1].iov_base = tgt + 4096;
    v2[1].iov_len = 4096;
    rc = pmadvise(pfd, v2, 2, MADV_COLD, 0);
    leg("vv2_scatter", rc);

    /* behavior grammar */
    rc = pmadvise(pfd, &v, 1, 0, 0);
    leg("bh0_adv0", rc);
    rc = pmadvise(pfd, &v, 1, MADV_DONTNEED, 0);
    leg("bh4_dontneed", rc);
    rc = pmadvise(pfd, &v, 1, 0x7fffffff, 0);
    leg("bhb_big", rc);

    /* ENOMEM legs */
    {
        void *hole = mmap(0, 4096, PROT_READ | PROT_WRITE,
                          MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        munmap(hole, 4096);
        v.iov_base = hole;
        v.iov_len = 4096;
        rc = pmadvise(pfd, &v, 1, MADV_COLD, 0);
        leg("nmm_unmapped", rc);
        v.iov_base = tgt;
        v.iov_len = 4096;
    }
    {
        char *base = mmap(0, 8192, PROT_READ | PROT_WRITE,
                          MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        base[0] = 1;
        munmap(base + 4096, 4096);
        v.iov_base = base;
        v.iov_len = 8192;
        rc = pmadvise(pfd, &v, 1, MADV_COLD, 0);
        leg("prt_hole", rc);
        munmap(base, 4096);
        v.iov_base = tgt;
        v.iov_len = 4096;
    }

    /* EBADF battery */
    rc = pmadvise(-1, &v, 1, MADV_COLD, 0);
    rc2 = pmadvise(STDOUT_FILENO, &v, 1, MADV_COLD, 0);
    pfd2 = (int)pidfd_open(getpid(), 0);
    close(pfd2);
    rc3 = pmadvise(pfd2, &v, 1, MADV_COLD, 0);
    printf("%-24s r1=%ld r2=%ld r3=%ld\n", "efd_battery", rc, rc2, rc3);

    /* ESRCH pair: zombie pidfd + post-reap mint */
    if (pipe(pipefd) == 0 && (c = fork()) == 0) {
        close(pipefd[0]);
        _exit(0);
    }
    close(pipefd[1]);
    pfd2 = (int)pidfd_open(c, 0);
    usleep(60000);
    rc = pmadvise(pfd2, &v, 1, MADV_COLD, 0);
    waitpid(c, &st, 0);
    rc2 = (long)pidfd_open(c, 0);
    printf("%-24s pfd=%d rc=%ld rc2=%ld\n", "esr_dead", pfd2, rc, rc2);
    if (pfd2 >= 0)
        close(pfd2);

    /* ept: priv-drop child on PARENT's pidfd */
    if (pipe(pipefd) == 0 && (c = fork()) == 0) {
        close(pipefd[0]);
        drop_leg(1, pipefd[1]);
        _exit(1);
    }
    {
        ssize_t got = read(pipefd[0], rep, sizeof(rep));
        waitpid(c, &st, 0);
        printf("%-24s got=%zd su=%ld pfd=%ld rc=%ld\n", "ept_parent",
               got, rep[0], rep[1], rep[2]);
    }
    close(pipefd[0]);
    close(pipefd[1]);

    /* sdr: priv-drop child on its OWN pidfd */
    if (pipe(pipefd) == 0 && (c = fork()) == 0) {
        close(pipefd[0]);
        drop_leg(0, pipefd[1]);
        _exit(1);
    }
    {
        ssize_t got = read(pipefd[0], rep, sizeof(rep));
        waitpid(c, &st, 0);
        printf("%-24s got=%zd su=%ld pfd=%ld rc=%ld\n", "sdr_self",
               got, rep[0], rep[1], rep[2]);
    }
    close(pipefd[0]);
    close(pipefd[1]);

    /* cht: live child remote legs -- child faults the shared-layout
     * static cht_tgt, acks, parks; parent's iovec names the same
     * vaddr (same binary, same address post-fork). */
    if (pipe(pipefd) == 0 && (c = fork()) == 0) {
        close(pipefd[0]);
        cht_tgt[0] = 0x77;
        ig = write(pipefd[1], "r", 1);
        (void)ig;
        for (;;)
            pause();
    }
    close(pipefd[1]);
    ig = read(pipefd[0], &a, 1);
    (void)ig;
    pfd2 = (int)pidfd_open(c, 0);
    v.iov_base = cht_tgt;
    v.iov_len = 4096;
    rc = pmadvise(pfd2, &v, 1, MADV_PAGEOUT, 0);
    rc2 = pmadvise(pfd2, &v, 1, MADV_COLD, 0);
    rc3 = pmadvise(pfd2, &v, 1, MADV_COLLAPSE, 0);
    printf("%-24s pfd=%d r1=%ld r2=%ld r3=%ld\n", "cht_remote",
           pfd2, rc, rc2, rc3);
    kill(c, SIGKILL);
    waitpid(c, &st, 0);
    close(pipefd[0]);
    if (pfd2 >= 0)
        close(pfd2);

    printf("done\n");
    return 0;
}
