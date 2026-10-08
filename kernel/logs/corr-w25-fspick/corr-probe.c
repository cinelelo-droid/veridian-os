// corr-w25-fspick host re-probe -- F-W25PI-REV-2 isolation:
// which descriptor ACTUALLY pins a mount against umount2(2)
// on this box (6.8.0-1061-aws). Independent code, glibc
// syscall(), scratch under /tmp/corr-pi-probe ONLY.
//
// Legs (each leg starts from a FRESH tmpfs mount so held fds
// from an earlier leg can never leak into the measurement):
//   L1  fspick fscontext fd held ALONE          -> umount2 = 0
//   L2  O_PATH dir fd on the mount root alone   -> -EBUSY
//   L3  pick fd + O_PATH dir fd held together   -> -EBUSY,
//       then close the O_PATH fd while the pick
//       fd stays held                         -> umount2 = 0
//       (the decisive leg: the O_PATH fd is the pin,
//       the pick fd contributes nothing)
//   L4  plain O_RDONLY|O_DIRECTORY fd alone     -> -EBUSY
//   L5  O_PATH fd on a SUBDIR of the mount      -> -EBUSY
//       (any fd referencing inside the mount pins it)
//   L6  cwd inside the mount                    -> -EBUSY
//   L7  pick fd after a successful fsconfig
//       CMD_RECONFIGURE                       -> umount2 = 0
//       (a reconfigured pick ctx still pins nothing)
//
// rcs are reported as the raw syscall result via a
// -errno-folded wrapper (-16 == -EBUSY), matching the
// persona's nostdlib convention.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

static int x_fspick(int dfd, const char *p, unsigned f) {
    return (int)syscall(433, dfd, p, f);
}
static int x_fsconfig(int fd, unsigned cmd, const char *k,
                      const void *v, int a) {
    return (int)syscall(431, fd, cmd, k, v, a);
}
static int rc(int r) { return r < 0 ? -errno : r; }

#define FSC_SET_FLAG 0
#define FSC_CMD_RECONFIGURE 7

static const char *ROOT = "/tmp/corr-pi-probe";
static const char *MNT = "/tmp/corr-pi-probe/mnt";
static const char *SUB = "/tmp/corr-pi-probe/mnt/sub";

static void fresh_mount(void) {
    umount2(MNT, 0);
    mkdir(ROOT, 0755);
    mkdir(MNT, 0755);
    mount("corrpi", MNT, "tmpfs", 0, "size=4m");
    mkdir(SUB, 0755);
}

int main(void) {
    char cwd[128];

    /* L1: the pick fd alone. */
    fresh_mount();
    int pk = x_fspick(AT_FDCWD, MNT, 0);
    int u = rc(umount2(MNT, 0));
    printf("L1 pickfd-alone pk=%d umount2=%d\n", pk, u);
    close(pk);

    /* L2: an O_PATH dir fd on the mount root alone. */
    fresh_mount();
    int op = open(MNT, O_RDONLY | O_PATH | O_DIRECTORY);
    u = rc(umount2(MNT, 0));
    printf("L2 opath-alone fd=%d umount2=%d\n", op, u);
    close(op);
    printf("L2b post-close umount2=%d\n", rc(umount2(MNT, 0)));

    /* L3: pick + O_PATH together, then drop the O_PATH while
       the pick fd stays held -- the pin must follow the
       O_PATH fd. */
    fresh_mount();
    pk = x_fspick(AT_FDCWD, MNT, 0);
    op = open(MNT, O_RDONLY | O_PATH | O_DIRECTORY);
    u = rc(umount2(MNT, 0));
    printf("L3 pick+opath pk=%d opath=%d umount2=%d\n", pk, op, u);
    close(op);
    u = rc(umount2(MNT, 0));
    printf("L3b opath-closed-pick-held pk=%d umount2=%d\n", pk, u);
    close(pk);

    /* L4: a plain O_RDONLY|O_DIRECTORY fd alone. */
    fresh_mount();
    int od = open(MNT, O_RDONLY | O_DIRECTORY);
    u = rc(umount2(MNT, 0));
    printf("L4 opendir-alone fd=%d umount2=%d\n", od, u);
    close(od);
    printf("L4b post-close umount2=%d\n", rc(umount2(MNT, 0)));

    /* L5: an O_PATH fd on a SUBDIR inside the mount. */
    fresh_mount();
    int ops = open(SUB, O_RDONLY | O_PATH | O_DIRECTORY);
    u = rc(umount2(MNT, 0));
    printf("L5 opath-subdir fd=%d umount2=%d\n", ops, u);
    close(ops);
    printf("L5b post-close umount2=%d\n", rc(umount2(MNT, 0)));

    /* L6: the process cwd inside the mount. */
    fresh_mount();
    if (getcwd(cwd, sizeof cwd) == NULL) {
        return 1;
    }
    if (chdir(MNT) != 0) {
        return 1;
    }
    u = rc(umount2(MNT, 0));
    printf("L6 cwd-inside umount2=%d\n", u);
    if (chdir(cwd) != 0) {
        return 1;
    }
    printf("L6b post-chdir-out umount2=%d\n", rc(umount2(MNT, 0)));

    /* L7: a pick fd AFTER a successful reconfigure. */
    fresh_mount();
    pk = x_fspick(AT_FDCWD, MNT, 0);
    int c1 = rc(x_fsconfig(pk, FSC_SET_FLAG, "ro", 0, 0));
    int c2 = rc(x_fsconfig(pk, FSC_CMD_RECONFIGURE, 0, 0, 0));
    u = rc(umount2(MNT, 0));
    printf("L7 pickfd-reconfigured pk=%d cfg=%d,%d umount2=%d\n",
           pk, c1, c2, u);
    close(pk);

    puts("done");
    return 0;
}
