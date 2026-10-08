// rev-w25-fspick hostile reprobe -- independent verdict re-derivation
// on this box (6.8.0-1061-aws) inside sacrificial /tmp scratch ONLY.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/syscall.h>
#include <unistd.h>

static int x_fspick(int dfd, const char *p, unsigned f) {
    return (int)syscall(433, dfd, p, f);
}
static int x_fsconfig(int fd, unsigned cmd, const char *k, const void *v, int a) {
    return (int)syscall(431, fd, cmd, k, v, a);
}
static int x_fsmount(int fd, unsigned f, unsigned a) {
    return (int)syscall(432, fd, f, a);
}
static int ret(int r) { return r < 0 ? -errno : r; }

#define FS_EMPTY_PATH 0x8
#define FS_CLOEXEC 0x1
#define FS_NO_AUTOMOUNT 0x80
#define FS_SYMLINK_NOFOLLOW 0x10000000
#define FSC_SET_FLAG 0
#define FSC_SET_STRING 1
#define FSC_CMD_CREATE 6
#define FSC_CMD_RECONFIGURE 7

int main(void) {
    const char *R = "/tmp/rev-pi-probe";
    char b[256], l[512];
    mkdir(R, 0755);
    snprintf(b, sizeof b, "%s/mnt", R); mkdir(b, 0755);
    snprintf(b, sizeof b, "%s/mnt2", R); mkdir(b, 0755);
    // scratch mounts (umount2 first in case of stale)
    snprintf(b, sizeof b, "%s/mnt", R);
    umount2(b, 0);
    mount("revtmpfs", b, "tmpfs", 0, "size=4m");
    snprintf(b, sizeof b, "%s/mnt/sub", R); mkdir(b, 0755);
    snprintf(b, sizeof b, "%s/mnt/reg", R);
    int rf = open(b, O_CREAT | O_WRONLY, 0644); close(rf);
    snprintf(b, sizeof b, "%s/dangling", R);
    snprintf(l, sizeof l, "%s/mnt", R);

    // rln: pick the scratch mount root, read the fd link
    int p = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt", 0);
    int rl = -1;
    if (p >= 0) {
        char link[64]; snprintf(link, sizeof link, "/proc/self/fd/%d", p);
        rl = (int)readlink(link, l, sizeof l - 1);
        if (rl >= 0) l[rl] = 0;
    }
    printf("rln fd=%d rl=%d link=%s\n", p, rl, p >= 0 ? l : "-");

    // vrb: verb battery on the picked fd
    int cre = ret(x_fsconfig(p, FSC_CMD_CREATE, NULL, NULL, 0));
    int bog = ret(x_fsconfig(p, FSC_SET_STRING, "bogus", "x", 0));
    int c99 = ret(x_fsconfig(p, 99, NULL, NULL, 0));
    int fsm = ret(x_fsmount(p, 0, 0));
    int unc = ret(x_fsconfig(p, FSC_CMD_RECONFIGURE, NULL, NULL, 0));
    printf("vrb cre=%d bog=%d c99=%d fsm=%d unc=%d\n", cre, bog, c99, fsm, unc);

    // nos/ndv/nxe: MNT flags must be -EINVAL at parse on tmpfs
    int nos = ret(x_fsconfig(p, FSC_SET_FLAG, "nosuid", NULL, 0));
    int ncx = ret(x_fsconfig(p, FSC_CMD_RECONFIGURE, NULL, NULL, 0));
    int ndv = ret(x_fsconfig(p, FSC_SET_FLAG, "nodev", NULL, 0));
    int nxe = ret(x_fsconfig(p, FSC_SET_FLAG, "noexec", NULL, 0));
    printf("nos=%d(recfg=%d) ndv=%d nxe=%d\n", nos, ncx, ndv, nxe);

    // ro/rwb: rw<->ro round trip + post-ro write
    int sro = ret(x_fsconfig(p, FSC_SET_FLAG, "ro", NULL, 0));
    int cro = ret(x_fsconfig(p, FSC_CMD_RECONFIGURE, NULL, NULL, 0));
    int fdw = open("/tmp/rev-pi-probe/mnt/reg", O_WRONLY | O_APPEND);
    int wr = fdw < 0 ? -errno : (int)write(fdw, "x", 1);
    if (wr >= 0) wr = wr < 0 ? wr : wr;
    int wrr = ret(wr); if (fdw >= 0) close(fdw);
    char mp[16] = {0};
    FILE *f = fopen("/proc/self/mounts", "r");
    int mro = 0;
    if (f) { while (fgets(l, sizeof l, f)) if (strstr(l, "/tmp/rev-pi-probe/mnt ") && strstr(l, "ro,")) mro = 1; fclose(f); }
    int srw = ret(x_fsconfig(p, FSC_SET_STRING, "rw", NULL, 0));
    int crw = ret(x_fsconfig(p, FSC_CMD_RECONFIGURE, NULL, NULL, 0));
    int fdw2 = open("/tmp/rev-pi-probe/mnt/reg", O_WRONLY | O_APPEND);
    int wr2 = fdw2 < 0 ? -errno : ret((int)write(fdw2, "x", 1)); if (fdw2 >= 0) close(fdw2);
    int mrw = 0; f = fopen("/proc/self/mounts", "r");
    if (f) { while (fgets(l, sizeof l, f)) if (strstr(l, "/tmp/rev-pi-probe/mnt ") && strstr(l, "rw,")) mrw = 1; fclose(f); }
    printf("ro set=%d rfn=%d mro=%d wr=%d | rwb set=%d rfn=%d mrw=%d wr=%d\n",
           sro, cro, mro, wrr, srw, crw, mrw, wr2);

    // sz8: fs-native size=8m -> f_blocks 2048
    int ssz = ret(x_fsconfig(p, FSC_SET_STRING, "size", "8m", 0));
    int csz = ret(x_fsconfig(p, FSC_CMD_RECONFIGURE, NULL, NULL, 0));
    struct statfs sf; long blk = -1;
    if (statfs("/tmp/rev-pi-probe/mnt", &sf) == 0) blk = sf.f_blocks;
    printf("sz8 set=%d rfn=%d blk=%ld\n", ssz, csz, blk);

    // flg: unknown flag bits -EINVAL before the walk
    int f10 = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt", 0x10));
    int f1000 = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt", 0x1000));
    int fall = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt", ~0u));
    printf("flg 10=%d 1000=%d all=%d\n", f10, f1000, fall);

    // clx: CLOEXEC arms FD_CLOEXEC
    int cf = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt", FS_CLOEXEC);
    long cl = cf >= 0 ? fcntl(cf, F_GETFD) : -1;
    printf("clx fd=%d fl=%ld\n", cf, cl);
    if (cf >= 0) close(cf);

    // sbd/rgf/lkf/lkn/ddt: ROOT-only grammar
    int sbd = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt/sub", 0));
    int sub = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt/sub/..", 0);
    int rgf = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt/reg", 0));
    int dot = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt/.", 0);
    int ddt = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/dangling", 0));
    symlink("/tmp/rev-pi-probe/mnt", "/tmp/rev-pi-probe/lnk");
    int lkf = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/lnk", 0);
    int lkn = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/lnk", FS_SYMLINK_NOFOLLOW));
    printf("sbd=%d sub=%d rgf=%d dot=%d ddt=%d lkf=%d lkn=%d\n", sbd, sub, rgf, dot, ddt, lkf, lkn);

    // epf/epg/epn/epc: empty-path quartet
    int op = open("/tmp/rev-pi-probe/mnt", O_PATH);
    int epf = x_fspick(op, "", FS_EMPTY_PATH);
    int epg = ret(x_fspick(AT_FDCWD, "", FS_EMPTY_PATH));
    int ops = open("/tmp/rev-pi-probe/mnt/sub", O_PATH);
    int epn = ret(x_fspick(ops, "", FS_EMPTY_PATH));
    chdir("/tmp/rev-pi-probe/mnt");
    int epc = x_fspick(AT_FDCWD, "", FS_EMPTY_PATH);
    printf("epf=%d epg=%d epgb=%d epn=%d epc=%d\n", epf, epg, ret(epg), epn, epc);

    // dfd: dirfd grammar
    int dd = open("/tmp/rev-pi-probe/mnt", O_DIRECTORY | O_RDONLY);
    int da = x_fspick(dd, "", FS_EMPTY_PATH);            // rel "" empty on dirfd
    int ddot = x_fspick(AT_FDCWD, ".", 0);
    int ff = open("/tmp/rev-pi-probe/mnt/reg", O_RDONLY);
    int dc = ret(x_fspick(ff, "x", 0));
    close(dd);
    int de = ret(x_fspick(dd, "x", 0));                  // dead fd
    int df = x_fspick(dd, "/tmp/rev-pi-probe/mnt", 0);   // dead fd + abs ignores dirfd
    printf("dfd a=%d dot=%d c=%d e=%d f=%d\n", da, ddot, dc, de, df);

    // neo/ntd/nul
    int neo = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/nope", 0));
    int ntd = ret(x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt/reg/x", 0));
    int nul = ret(x_fspick(AT_FDCWD, NULL, 0));
    printf("neo=%d ntd=%d nul=%d\n", neo, ntd, nul);

    // ebs/um2: pinned teardown
    int hold = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt2", 0);
    mount("revtmpfs2", "/tmp/rev-pi-probe/mnt2", "tmpfs", 0, "size=4m");
    hold = x_fspick(AT_FDCWD, "/tmp/rev-pi-probe/mnt2", 0);
    int ebs = ret(umount2("/tmp/rev-pi-probe/mnt2", 0));
    close(p); close(hold);
    int u1 = ret(umount2("/tmp/rev-pi-probe/mnt", 0));
    int u2 = ret(umount2("/tmp/rev-pi-probe/mnt2", 0));
    struct stat st; int neg = ret(stat("/tmp/rev-pi-probe/mnt/sub", &st));
    printf("ebs=%d um2 u1=%d u2=%d neg=%d\n", ebs, u1, u2, neg);
    return 0;
}
