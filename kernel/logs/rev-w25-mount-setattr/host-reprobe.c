// rev-w25-mount-setattr independent host re-probe (this review's
// own program, not the lane's). mount_setattr(2) nr 442 on
// 6.8.0-1061-aws, inside a private mount+pid namespace.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#ifndef AT_EMPTY_PATH
#define AT_EMPTY_PATH 0x1000
#endif
#ifndef AT_SYMLINK_NOFOLLOW
#define AT_SYMLINK_NOFOLLOW 0x100
#endif
#ifndef AT_NO_AUTOMOUNT
#define AT_NO_AUTOMOUNT 0x800
#endif
#ifndef AT_RECURSIVE
#define AT_RECURSIVE 0x8000
#endif
#define MS_PRIVATE (1UL << 18)
#define MS_SHARED (1UL << 20)
#define MS_SLAVE (1UL << 19)
#define MS_UNBINDABLE (1UL << 17)
#ifndef OPEN_TREE_CLONE
#define OPEN_TREE_CLONE 1
#endif
#ifndef OPEN_TREE_CLOEXEC
#define OPEN_TREE_CLOEXEC 1U
#endif
#ifndef MOVE_MOUNT_F_EMPTY_PATH
#define MOVE_MOUNT_F_EMPTY_PATH 0x00000004
#endif
#ifndef FSOPEN_CLOEXEC
#define FSOPEN_CLOEXEC 0x00000001
#endif
#ifndef FSMOUNT_CLOEXEC
#define FSMOUNT_CLOEXEC 0x00000001
#endif
#ifndef FSCONFIG_SET_STRING
#define FSCONFIG_SET_STRING 1
#define FSCONFIG_CMD_CREATE 6
#endif

#define NR_MOUNT_SETATTR 442
#define NR_FSOPEN 430
#define NR_FSCONFIG 431
#define NR_FSMOUNT 432
#define NR_OPEN_TREE 428
#define NR_MOVE_MOUNT 429

#define MOUNT_ATTR_RDONLY 0x00000001ULL
#define MOUNT_ATTR_NOSUID 0x00000002ULL
#define MOUNT_ATTR_NODEV 0x00000004ULL
#define MOUNT_ATTR_NOEXEC 0x00000008ULL
#define MOUNT_ATTR__ATIME 0x00000070ULL
#define MOUNT_ATTR_NOATIME 0x00000010ULL
#define MOUNT_ATTR_STRICTATIME 0x00000020ULL
#define MOUNT_ATTR_RELATIME 0x00000000ULL /* enum value 0 inside the 0x70 mask */
#define MOUNT_ATTR_NODIRATIME 0x00000080ULL
#define MOUNT_ATTR_IDMAP 0x00100000ULL
#define MOUNT_ATTR_NOSYMFOLLOW 0x00200000ULL

struct mount_attr_v0 {
    uint64_t attr_set;
    uint64_t attr_clr;
    uint64_t propagation;
    uint64_t userns_fd;
};

static long ms(int dfd, const char *path, unsigned int flags,
               struct mount_attr_v0 *a, size_t size)
{
    return syscall(NR_MOUNT_SETATTR, dfd, path, flags, a, size);
}
static long fsopen(const char *name, unsigned int flags)
{
    return syscall(NR_FSOPEN, name, flags);
}
static long fsconfig(int fd, unsigned int cmd, const char *k,
                     const char *v, int aux)
{
    return syscall(NR_FSCONFIG, fd, cmd, k, v, aux);
}
static long fsmount(int fd, unsigned int flags, unsigned int msflags)
{
    return syscall(NR_FSMOUNT, fd, flags, msflags);
}
static long move_mount(int fdfd, const char *fpath, int tdfd,
                       const char *tpath, unsigned int flags)
{
    return syscall(NR_MOVE_MOUNT, fdfd, fpath, tdfd, tpath, flags);
}
static long open_tree(int dfd, const char *path, unsigned int flags)
{
    return syscall(NR_OPEN_TREE, dfd, path, flags);
}

static void show(const char *tag, long rc)
{
    printf("msb %s rc=%ld errno=%d\n", tag, rc, rc < 0 ? errno : 0);
}

static long sflags(const char *p)
{
    struct statfs s;
    if (statfs(p, &s) != 0) return -999;
    return (long)s.f_flags;
}

int main(void)
{
    struct mount_attr_v0 a;
    memset(&a, 0, sizeof(a));
    char buf[8192];
    memset(buf, 0, sizeof(buf));
    long rc;
    int pipefd[2];

    /* inside unshare -mpf already; also do our own CLONE_NEWNS
     * + MS_PRIVATE to be fence-exact */
    if (unshare(CLONE_NEWNS) != 0) { show("unshare", -errno); return 1; }
    mount("none", "/", NULL, MS_PRIVATE | MS_REC, NULL);

    mkdir("/tmp/msbt", 0755);
    mkdir("/w25ms-tgt", 0755);
    mkdir("/w25ms-sc", 0755);

    /* ---- nop early-return family ---- */
    rc = ms(-1, "x", 0, &a, 32);
    show("nop badfd", rc);                    /* expect 0 */
    rc = ms(AT_FDCWD, "/nonexistent-path-xyz", 0, &a, 32);
    show("nop enoent", rc);                   /* expect 0 */
    a.attr_set = MOUNT_ATTR_NOSUID;
    rc = ms(-1, "", AT_EMPTY_PATH, &a, 32);
    show("door badfd", rc);                   /* -EBADF */
    a.attr_set = 0;

    /* pre-lookup legs (run anywhere: size/flag-mask checks and
     * the copy_struct_from_user tail checks happen BEFORE the
     * path lookup, so they do not need a mountpoint) */
    a.attr_set = MOUNT_ATTR_NOSUID;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0x80000000u, &a, 32);
    show("flags unknown", rc);                /* -EINVAL */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 0);  show("size0", rc);  /* -EINVAL */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 8);  show("size8", rc);  /* -EINVAL */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 31); show("size31", rc); /* -EINVAL */
    memcpy(buf, &a, 32); memset(buf + 32, 0, 32);
    buf[40] = 7;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, (struct mount_attr_v0 *)buf, 64);
    show("size64 nztail", rc);                /* -E2BIG */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 8192);
    show("size page+", rc);                   /* -E2BIG */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, (struct mount_attr_v0 *)0xdead000UL, 32);
    show("size badptr", rc);                  /* -EFAULT */
    a.attr_set = 0;

    /* ---- mint a tmpfs via the new mount api + attach ---- */
    long fsfd = fsopen("tmpfs", FSOPEN_CLOEXEC);
    show("fsopen", fsfd);
    fsconfig((int)fsfd, FSCONFIG_SET_STRING, "size", "4m", 0);
    fsconfig((int)fsfd, FSCONFIG_CMD_CREATE, NULL, NULL, 0);
    long mfd = fsmount((int)fsfd, FSMOUNT_CLOEXEC, 0);
    show("fsmount", mfd);
    rc = move_mount((int)mfd, "", AT_FDCWD, "/w25ms-tgt", MOVE_MOUNT_F_EMPTY_PATH);
    show("attach", rc);
    close((int)fsfd);

    /* land legs needing a real mountpoint */
    a.attr_set = MOUNT_ATTR_NOSUID;
    rc = ms(AT_FDCWD, "/w25ms-tgt", AT_NO_AUTOMOUNT, &a, 32);
    show("flags noautomount", rc);            /* 0 */
    rc = ms(AT_FDCWD, "/w25ms-tgt",
            AT_SYMLINK_NOFOLLOW | AT_NO_AUTOMOUNT | AT_EMPTY_PATH | AT_RECURSIVE,
            &a, 32);
    show("flags allfour", rc);                /* 0 */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("size32", rc); /* 0 */
    memcpy(buf, &a, 32); memset(buf + 32, 0, 32);
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, (struct mount_attr_v0 *)buf, 64);
    show("size64 ztail", rc);                 /* 0 */
    a.attr_set = 0;

    /* fd/path grammar on the real mount */
    a.attr_set = MOUNT_ATTR_NOSUID;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("set nosuid", rc);
    printf("msb fl_after_nosuid=%lx\n", sflags("/w25ms-tgt"));
    rc = ms(-9999, "", AT_EMPTY_PATH, &a, 32); show("badfd emptypath", rc);  /* -EBADF */
    rc = ms(AT_FDCWD, "/no-such-dir-xyz", 0, &a, 32); show("enoent", rc);    /* -ENOENT */
    rc = ms(AT_FDCWD, "", 0, &a, 32); show("empty noflag", rc);              /* -ENOENT */
    rc = ms(AT_FDCWD, NULL, 0, &a, 32); show("null path", rc);               /* -EFAULT */
    rc = ms(AT_FDCWD, "/etc", 0, &a, 32); show("non-mountpoint", rc);        /* -EINVAL */
    {
        int f = open("/tmp/msbt/regfile", O_CREAT | O_WRONLY, 0644);
        write(f, "x", 1); close(f);
        rc = ms(AT_FDCWD, "/tmp/msbt/regfile", 0, &a, 32); show("regfile", rc); /* -EINVAL */
    }
    /* dfd ignored on absolute path */
    rc = ms(-9999, "/w25ms-tgt", 0, &a, 32); show("dfd badfd abspath", rc);  /* 0 */
    /* dirfd + empty path */
    {
        int dfd = open("/w25ms-tgt", O_PATH | O_DIRECTORY);
        a.attr_clr = MOUNT_ATTR_NOSUID; a.attr_set = 0;
        rc = ms(dfd, "", AT_EMPTY_PATH, &a, 32); show("dirfd empty", rc);    /* 0 */
        close(dfd);
        a.attr_clr = 0;
    }

    /* symlink grammar */
    symlink("/w25ms-tgt", "/w25ms-sc/link");
    a.attr_set = MOUNT_ATTR_NOSUID;
    rc = ms(AT_FDCWD, "/w25ms-sc/link", 0, &a, 32); show("symlink follow", rc); /* 0 */
    a.attr_set = MOUNT_ATTR_NOSUID; a.attr_clr = 0;
    rc = ms(AT_FDCWD, "/w25ms-sc/link", AT_SYMLINK_NOFOLLOW, &a, 32);
    show("symlink nofollow", rc);                                           /* -EINVAL */
    a.attr_set = 0;

    /* RDONLY transition + EROFS write probe */
    a.attr_set = MOUNT_ATTR_RDONLY;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("rdonly set", rc);
    {
        int f = open("/w25ms-tgt/probe.txt", O_CREAT | O_WRONLY, 0644);
        long w = f < 0 ? f : write(f, "y", 1);
        if (f >= 0) { if (w < 0) w = -errno; close(f); }
        else w = -errno;
        printf("msb rdonly write rc=%ld\n", w);                             /* -EROFS */
    }
    a.attr_set = 0; a.attr_clr = MOUNT_ATTR_RDONLY;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("rdonly clr", rc);
    {
        int f = open("/w25ms-tgt/probe.txt", O_CREAT | O_WRONLY, 0644);
        long w = f < 0 ? f : write(f, "y", 1);
        if (f >= 0) { if (w < 0) w = -errno; close(f); }
        printf("msb rdonly-clr write rc=%ld\n", w);                         /* >=0 */
    }
    a.attr_clr = 0;

    /* multi-flag one call */
    a.attr_set = MOUNT_ATTR_NOSUID | MOUNT_ATTR_NODEV | MOUNT_ATTR_NOEXEC | MOUNT_ATTR_NODIRATIME;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("multi set", rc);
    a.attr_set = 0; a.attr_clr = MOUNT_ATTR_NOSUID | MOUNT_ATTR_NODEV | MOUNT_ATTR_NOEXEC | MOUNT_ATTR_NODIRATIME;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("multi clr", rc);
    a.attr_clr = 0;

    /* set+clr same bit -> net SET */
    a.attr_set = MOUNT_ATTR_NOSUID; a.attr_clr = MOUNT_ATTR_NOSUID;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("set+clr same", rc);
    printf("msb fl_after_samebit=%lx\n", sflags("/w25ms-tgt"));            /* NOSUID (0x2) present */
    a.attr_set = 0; a.attr_clr = MOUNT_ATTR_NOSUID;
    ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); a.attr_clr = 0;

    /* atime enum refusals + lands */
    a.attr_set = MOUNT_ATTR_NOATIME; a.attr_clr = 0;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("atime bare", rc);      /* -EINVAL */
    a.attr_set = MOUNT_ATTR_NOATIME; a.attr_clr = MOUNT_ATTR_NOATIME;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("atime partial", rc);   /* -EINVAL */
    a.attr_set = MOUNT_ATTR_NOATIME | MOUNT_ATTR_STRICTATIME; a.attr_clr = MOUNT_ATTR__ATIME;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("atime two", rc);       /* -EINVAL */
    a.attr_set = MOUNT_ATTR_NOATIME; a.attr_clr = MOUNT_ATTR__ATIME;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("atime noatime", rc);
    printf("msb fl_noatime=%lx\n", sflags("/w25ms-tgt"));
    a.attr_set = MOUNT_ATTR_STRICTATIME; a.attr_clr = MOUNT_ATTR__ATIME;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("atime strict", rc);
    printf("msb fl_strict=%lx\n", sflags("/w25ms-tgt"));
    a.attr_set = 0; a.attr_clr = MOUNT_ATTR__ATIME; /* RELATIME is the 0 enum value */
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("atime relatime", rc);
    printf("msb fl_relatime=%lx\n", sflags("/w25ms-tgt"));
    a.attr_clr = 0;

    /* unknown attr bits */
    a.attr_set = 0x80000000ULL; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("attrset unk", rc);
    a.attr_set = 0; a.attr_clr = 0x80000000ULL; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("attrclr unk", rc);
    a.attr_clr = 0;
    /* IDMAP in attr_clr */
    a.attr_clr = MOUNT_ATTR_IDMAP; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("idmap in clr", rc);
    a.attr_clr = 0;
    /* NOSYMFOLLOW */
    a.attr_set = MOUNT_ATTR_NOSYMFOLLOW; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("nosymfollow", rc);
    a.attr_set = 0;

    /* propagation enum on attached mount */
    unsigned long props[] = { MS_PRIVATE, MS_SHARED, MS_SLAVE, MS_UNBINDABLE };
    const char *pn[] = { "priv", "shared", "slave", "unbind" };
    for (int i = 0; i < 4; i++) {
        a.propagation = props[i];
        char t[32]; snprintf(t, sizeof t, "prop %s", pn[i]);
        rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show(t, rc);
    }
    a.propagation = 0;
    a.propagation = MS_BIND;  rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("prop bind", rc);
    a.propagation = MS_REMOUNT; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("prop remount", rc);
    a.propagation = MS_SHARED | MS_SLAVE; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("prop two", rc);
    a.propagation = 0;
    /* propagation + attr in one call */
    a.propagation = MS_PRIVATE; a.attr_set = MOUNT_ATTR_NODEV;
    rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("prop+attr", rc);
    a.propagation = 0; a.attr_set = 0; a.attr_clr = MOUNT_ATTR_NODEV;
    ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); a.attr_clr = 0;

    /* detached mount arm (fsmount fd) */
    {
        long f2 = fsopen("tmpfs", FSOPEN_CLOEXEC);
        fsconfig((int)f2, FSCONFIG_CMD_CREATE, NULL, NULL, 0);
        long m2 = fsmount((int)f2, FSMOUNT_CLOEXEC, 0);
        a.attr_set = MOUNT_ATTR_RDONLY;
        rc = ms((int)m2, "", AT_EMPTY_PATH, &a, 32); show("detached rdonly", rc);
        a.attr_set = 0;
        a.propagation = MS_PRIVATE;
        rc = ms((int)m2, "", AT_EMPTY_PATH, &a, 32); show("detached prop", rc);
        a.propagation = 0;
        close((int)f2); close((int)m2);
    }

    /* idmap grammar on the ATTACHED mount (all refusals) */
    a.attr_set = MOUNT_ATTR_IDMAP;
    a.userns_fd = 0x100000000ULL; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("idmap >intmax", rc); /* -EINVAL */
    a.userns_fd = 999999; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("idmap badfd", rc);           /* -EBADF */
    { int pf = open("/etc/hostname", O_RDONLY); a.userns_fd = pf; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("idmap nonuserns", rc); close(pf); } /* -EINVAL */
    { int uf = open("/proc/self/ns/user", O_RDONLY); a.userns_fd = uf; rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("idmap inituserns attached", rc); close(uf); } /* -EINVAL (attached) */
    a.userns_fd = 0; a.attr_set = 0;

    /* IDMAP happy path on a DETACHED mount via a forked
     * CLONE_NEWUSER child's userns fd */
    if (pipe(pipefd) == 0) {
        pid_t c = fork();
        if (c == 0) {
            close(pipefd[0]);
            /* child: new user ns, report its userns path */
            unshare(CLONE_NEWUSER);
            char p2[64]; snprintf(p2, sizeof p2, "/proc/%d/ns/user", getpid());
            write(pipefd[1], p2, sizeof p2);
            sleep(5);
            _exit(0);
        }
        close(pipefd[1]);
        char upath[64] = {0};
        read(pipefd[0], upath, sizeof upath);
        close(pipefd[0]);
        int uf = open(upath, O_RDONLY);
        long f2 = fsopen("tmpfs", FSOPEN_CLOEXEC);
        fsconfig((int)f2, FSCONFIG_CMD_CREATE, NULL, NULL, 0);
        long m2 = fsmount((int)f2, FSMOUNT_CLOEXEC, 0);
        a.attr_set = MOUNT_ATTR_IDMAP; a.userns_fd = uf;
        rc = ms((int)m2, "", AT_EMPTY_PATH, &a, 32); show("idmap detached", rc);        /* 0 */
        rc = ms((int)m2, "", AT_EMPTY_PATH, &a, 32); show("idmap second", rc);          /* -EPERM */
        a.attr_set = 0; a.userns_fd = 0;
        /* init userns on a fresh detached mount -> -EPERM */
        { int iuf = open("/proc/self/ns/user", O_RDONLY); long f3 = fsopen("tmpfs", FSOPEN_CLOEXEC); fsconfig((int)f3, FSCONFIG_CMD_CREATE, NULL, NULL, 0); long m3 = fsmount((int)f3, FSMOUNT_CLOEXEC, 0);
          a.attr_set = MOUNT_ATTR_IDMAP; a.userns_fd = iuf; rc = ms((int)m3, "", AT_EMPTY_PATH, &a, 32); show("idmap inituserns detached", rc); /* -EPERM */
          a.attr_set = 0; a.userns_fd = 0; close(iuf); close(f3); close(m3); }
        close(uf); close(f2); close(m2);
        kill(c, SIGKILL); waitpid(c, NULL, 0);
    }

    /* recursive subtree leg */
    mkdir("/w25ms-tgt/sub", 0755);
    {
        long f3 = fsopen("tmpfs", FSOPEN_CLOEXEC);
        fsconfig((int)f3, FSCONFIG_CMD_CREATE, NULL, NULL, 0);
        long m3 = fsmount((int)f3, FSMOUNT_CLOEXEC, 0);
        move_mount((int)m3, "", AT_FDCWD, "/w25ms-tgt/sub", MOVE_MOUNT_F_EMPTY_PATH);
        close(f3); close(m3);
        a.attr_set = MOUNT_ATTR_NOSYMFOLLOW;
        rc = ms(AT_FDCWD, "/w25ms-tgt", AT_RECURSIVE, &a, 32); show("recursive", rc);
        printf("msb rec topfl=%lx subfl=%lx\n", sflags("/w25ms-tgt"), sflags("/w25ms-tgt/sub"));
        a.attr_set = MOUNT_ATTR_NOEXEC; /* different bit to prove non-recursive top-only */
        ms(AT_FDCWD, "/w25ms-tgt", 0, &(struct mount_attr_v0){0}, 32);
        a.attr_set = MOUNT_ATTR_NOEXEC; a.attr_clr = 0;
        rc = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32); show("nonrec top", rc);
        printf("msb nrec topfl=%lx subfl=%lx\n", sflags("/w25ms-tgt"), sflags("/w25ms-tgt/sub"));
        a.attr_set = 0;
        umount2("/w25ms-tgt/sub", 0);
    }

    /* privilege envelope: setuid(65534) child must get -EPERM */
    {
        pid_t c = fork();
        if (c == 0) {
            setuid(65534);
            a.attr_set = MOUNT_ATTR_NOSUID;
            long r2 = ms(AT_FDCWD, "/w25ms-tgt", 0, &a, 32);
            _exit(r2 == -1 && errno == EPERM ? 1 : 0);
        }
        int st = 0; waitpid(c, &st, 0);
        printf("msb priv child exit=%d (1 = -EPERM as required)\n", WEXITSTATUS(st));
    }

    umount2("/w25ms-tgt", 0);
    show("done", 0);
    return 0;
}
