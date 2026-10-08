/* rev-w25-fchmodat2 independent host re-probe.
 * NOT the lane's persona: ordinary libc program, syscall(2) for nr 452/268,
 * fork() for the boxed legs. Every cwd-touching leg runs in a forked child
 * parked inside a sacrificial dir created by the caller (argv[1]).
 * Prints "PROBE <leg> rc=<ret> errno=<n> <note>" lines to stdout.
 */
#define _GNU_SOURCE
#include <sys/syscall.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sys/types.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

#define NR_FCHMODAT2 452
#define NR_FCHMODAT  268
#define AT_SYMLINK_NOFOLLOW 0x100
#define AT_EMPTY_PATH       0x1000

static long fa2(int dirfd, const char *p, mode_t m, unsigned flags) {
    return syscall(NR_FCHMODAT2, dirfd, p, m, flags);
}
static long lg(int dirfd, const char *p, mode_t m, unsigned junk) {
    /* libc syscall() loads vararg4 into r10: if the kernel read flags
     * for nr 268 this junk would bite; the claim is it never does. */
    return syscall(NR_FCHMODAT, dirfd, p, m, junk);
}
static void rep(const char *leg, long rc) {
    printf("PROBE %-6s rc=%ld errno=%d\n", leg, rc, rc < 0 ? errno : 0);
}
static unsigned mode_of(const char *p) {
    struct stat st;
    return lstat(p, &st) ? 0xffffffffu : (st.st_mode & 07777);
}
static unsigned fmode_of(int fd) {
    struct stat st;
    return fstat(fd, &st) ? 0xffffffffu : (st.st_mode & 07777);
}
static int child(const char *dir, void (*fn)(void)) {
    fflush(stdout);
    pid_t pid = fork();
    if (pid == 0) { chdir(dir); fn(); fflush(stdout); _exit(0); }
    int st; waitpid(pid, &st, 0);
    return WEXITSTATUS(st);
}

static char ROOT[4096];

static void leg_cwd(void) {
    /* boxed: AT_FDCWD + "" + EMPTY_PATH chmods the CWD inode itself */
    long rc = fa2(AT_FDCWD, "", 0600, AT_EMPTY_PATH);
    rep("epv", rc);
    printf("PROBE %-6s cwdmode=%o\n", "epvm", (int)mode_of("."));
}
static void leg_dot(void) {
    /* boxed: AT_FDCWD + "." + EMPTY_PATH chmods CWD via named path */
    long rc = fa2(AT_FDCWD, ".", 0640, AT_EMPTY_PATH);
    rep("dot", rc);
    printf("PROBE %-6s cwdmode=%o\n", "dotm", (int)mode_of("."));
}

int main(int argc, char **argv) {
    snprintf(ROOT, sizeof ROOT, "%s", argv[1]);
    chdir(ROOT);

    /* --- fixture --- */
    int f = open("f", O_CREAT | O_RDWR, 0644); close(f);
    int f2 = open("targ", O_CREAT | O_RDWR, 0600); close(f2);
    symlink("targ", "lnk");
    symlink("nothere", "dangling");
    mkdir("sub", 0755);
    int fdz = open("sub/rootfile", O_CREAT | O_RDWR, 0644); close(fdz);
    chmod("sub/rootfile", 0644); /* child EPERM leg touches ROOT/rootfile */
    int rf = open("rootfile", O_CREAT | O_RDWR, 0644); close(rf);

    /* 1. plain chmod via dirfd */
    rep("bas", fa2(AT_FDCWD, "f", 0600, 0));
    printf("PROBE %-6s mode=%o\n", "basm", (int)mode_of("f"));

    /* 2. flag grammar: EINVAL precedes the walk (nonexistent + bad flag) */
    rep("f200", fa2(AT_FDCWD, "f", 0600, 0x200));
    rep("f10", fa2(AT_FDCWD, "f", 0600, 0x10));
    rep("f40", fa2(AT_FDCWD, "f", 0600, 0x40));
    rep("f1k", fa2(AT_FDCWD, "f", 0600, 0x400));
    rep("f2k", fa2(AT_FDCWD, "f", 0600, 0x800));
    rep("fbd", fa2(AT_FDCWD, "missing", 0600, 0x200)); /* EINVAL not ENOENT */
    rep("mis", fa2(AT_FDCWD, "missing", 0600, 0));    /* ENOENT for flags=0 */

    /* 3. link taxonomy */
    rep("sfl", fa2(AT_FDCWD, "lnk", 0640, 0));                      /* follows */
    printf("PROBE %-6s targ=%o lnk=%o\n", "sflm", (int)mode_of("targ"), (int)mode_of("lnk"));
    rep("snf", fa2(AT_FDCWD, "lnk", 0600, AT_SYMLINK_NOFOLLOW));    /* EOPNOTSUPP */
    rep("dnf", fa2(AT_FDCWD, "dangling", 0600, AT_SYMLINK_NOFOLLOW)); /* EOPNOTSUPP even dangling */
    rep("dng", fa2(AT_FDCWD, "dangling", 0600, 0));                 /* ENOENT (walk resolves) */

    /* 4. fd grammar: dirfd must be a dir for relative paths */
    int filefd = open("f", O_RDONLY);
    rep("ndf", fa2(filefd, "inner", 0600, 0));        /* ENOTDIR */
    rep("ebf", fa2(9999, "f", 0600, 0));              /* EBADF */
    rep("efl", fa2(AT_FDCWD, (const char *)0xdead0000, 0600, 0)); /* EFAULT */

    /* 5. EMPTY_PATH on an fd: chmods fd's inode */
    rep("epf", fa2(filefd, "", 0601, AT_EMPTY_PATH));
    printf("PROBE %-6s fdmode=%o\n", "epfm", (int)fmode_of(filefd));
    rep("epn", fa2(filefd, "", 0600, 0));             /* "" + no EMPTY -> ENOENT */

    /* 6. legacy nr 268 ignores a stuffed r10 */
    rep("lgc", lg(AT_FDCWD, "lnk", 0601, 0xdeadbeef)); /* follows lnk, no EINVAL */
    printf("PROBE %-6s targ=%o\n", "lgcm", (int)mode_of("targ"));

    /* 7. procfs magic link: /proc/self/fd/N via fchmodat2 NOFOLLOW */
    rep("prc", fa2(AT_FDCWD, "/proc/self/fd/0", 0600, AT_SYMLINK_NOFOLLOW));

    /* 8. read-only fs: /proc file -> EROFS(-30) */
    rep("prm", fa2(AT_FDCWD, "/proc/version", 0600, 0));

    /* 9. boxed children in sacrificial dirs */
    mkdir("cwd1", 0755); mkdir("cwd2", 0755);
    printf("PROBE %-6s wst=%d\n", "epv", child("cwd1", leg_cwd));
    printf("PROBE %-6s cwd1=%o\n", "epvm", (int)mode_of("cwd1"));
    printf("PROBE %-6s wst=%d\n", "dot", child("cwd2", leg_dot));
    printf("PROBE %-6s cwd2=%o\n", "dotm", (int)mode_of("cwd2"));

    /* 10. dirfd+abs ignores dirfd; dirfd+rel resolves under dirfd */
    rep("abs", fa2(filefd, "/proc/version", 0600, 0)); /* EROFS proves abs walked */
    int dfd = open("sub", O_RDONLY | O_DIRECTORY);
    rep("dfd", fa2(dfd, "rootfile", 0602, 0));
    printf("PROBE %-6s mode=%o\n", "dfdm", (int)mode_of("sub/rootfile"));

    close(filefd); close(dfd);
    return 0;
}
