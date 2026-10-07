#define _GNU_SOURCE
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <sys/syscall.h>
#include <string.h>
#include <errno.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <sys/mount.h>
#include <sys/stat.h>

struct fh { unsigned int handle_bytes; int handle_type; unsigned char f_handle[128]; };
static long n2h(int dfd, const char *p, struct fh *h, int *mnt, int fl) { errno=0; return syscall(SYS_name_to_handle_at, dfd, p, h, mnt, fl); }
static long obh(int mfd, struct fh *h, int fl) { errno=0; return syscall(SYS_open_by_handle_at, mfd, h, fl); }
#define P(...) do { printf(__VA_ARGS__); } while(0)
int main(void) {
    struct fh h; int mnt; long r; struct fh g;
    /* fixture on already-mounted /tmp/w25haprobe.d tmpfs (probe1 made it) */
    int mfd = open("/tmp/w25haprobe.d", O_RDONLY|O_DIRECTORY);
    int fpp = open("/tmp/w25haprobe.d/pp", O_RDONLY);
    /* esz: hb bands */
    g.handle_type=0; memset(g.f_handle,0,128);
    g.handle_bytes=4; r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",&g,&mnt,0); P("n2h hb=4 rc=%ld errno=%d hb=%u\n",r,errno,g.handle_bytes);
    g.handle_bytes=0; r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",&g,&mnt,0); P("n2h hb=0 rc=%ld errno=%d hb=%u\n",r,errno,g.handle_bytes);
    g.handle_bytes=129; r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",&g,&mnt,0); P("n2h hb=129 rc=%ld errno=%d\n",r,errno);
    /* efl bad flag */
    memset(&h,0,sizeof h); h.handle_bytes=128; r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",&h,&mnt,0x800); P("n2h flag=0x800 rc=%ld errno=%d\n",r,errno);
    /* efa */
    memset(&h,0,sizeof h); h.handle_bytes=128; r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",(struct fh*)0x1,&mnt,0); P("n2h fh=0x1 rc=%ld errno=%d\n",r,errno);
    r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",&h,(int*)0x1,0); P("n2h mnt=0x1 rc=%ld errno=%d\n",r,errno);
    memset(&h,0,sizeof h); h.handle_bytes=128; n2h(AT_FDCWD,"/tmp/w25haprobe.d/pp",&h,&mnt,0);
    r=obh(mfd,(struct fh*)0x1,O_RDONLY); P("obh fh=0x1 rc=%ld errno=%d\n",r,errno);
    /* eno */
    memset(&g,0,sizeof g); g.handle_bytes=128; r=n2h(AT_FDCWD,"/tmp/w25haprobe.d/nope",&g,&mnt,0); P("n2h missing rc=%ld errno=%d\n",r,errno);
    int dfd = open("/tmp/w25haprobe.d", O_RDONLY|O_DIRECTORY);
    r=n2h(dfd,"",&g,&mnt,0); P("n2h dfd+'' no AT_EMPTY rc=%ld errno=%d\n",r,errno);
    /* ebd */
    r=n2h(-1,"w25haprobe.d/pp",&g,&mnt,0); P("n2h rel+dfd=-1 rc=%ld errno=%d\n",r,errno);
    r=n2h(-1,"/tmp/w25haprobe.d/pp",&g,&mnt,0); P("n2h abs+dfd=-1 rc=%ld errno=%d\n",r,errno);
    r=n2h(fpp,"x",&g,&mnt,0); P("n2h rel+regfile-dfd rc=%ld errno=%d\n",r,errno);
    /* eop: proc sys ramfs */
    r=n2h(AT_FDCWD,"/proc/self/status",&g,&mnt,0); P("n2h /proc rc=%ld errno=%d\n",r,errno);
    r=n2h(AT_FDCWD,"/sys/kernel",&g,&mnt,0); P("n2h /sys rc=%ld errno=%d\n",r,errno);
    mkdir("/tmp/w25haprobe.r",0700);
    if (mount("ramfs","/tmp/w25haprobe.r","ramfs",0,NULL)==0) {
        r=n2h(AT_FDCWD,"/tmp/w25haprobe.r",&g,&mnt,0); P("n2h ramfs rc=%ld errno=%d\n",r,errno);
    } else P("ramfs mount failed errno=%d\n",errno);
    /* est: garbage + trunc */
    memset(&g,0x55,12); g.handle_bytes=12; g.handle_type=1; r=obh(mfd,&g,O_RDONLY); P("obh 0x55 rc=%ld errno=%d\n",r,errno);
    g=h; g.handle_bytes=4; r=obh(mfd,&g,O_RDONLY); P("obh trunc rc=%ld errno=%d\n",r,errno);
    /* ein band */
    g=h; g.handle_bytes=0; r=obh(mfd,&g,O_RDONLY); P("obh hb=0 rc=%ld errno=%d\n",r,errno);
    g=h; g.handle_bytes=129; r=obh(mfd,&g,O_RDONLY); P("obh hb=129 rc=%ld errno=%d\n",r,errno);
    r=obh(-1,&h,O_RDONLY); P("obh mfd=-1 rc=%ld errno=%d\n",r,errno);
    /* cap gate, flush before _exit */
    pid_t kid = fork();
    if (kid==0) {
        setuid(65534);
        r=obh(mfd,&h,O_RDONLY); printf("unpriv obh rc=%ld errno=%d\n",r,errno); fflush(stdout);
        memset(&g,0,sizeof g); g.handle_bytes=128;
        r=n2h(AT_FDCWD,"/",&g,&mnt,0); printf("unpriv n2h rc=%ld ht=%d hb=%u\n",r,g.handle_type,g.handle_bytes); fflush(stdout);
        _exit(0);
    }
    int st; waitpid(kid,&st,0);
    /* devtmpfs mint */
    memset(&g,0,sizeof g); g.handle_bytes=128; r=n2h(AT_FDCWD,"/dev/null",&g,&mnt,0); P("n2h /dev/null rc=%ld ht=%d hb=%u\n",r,g.handle_type,g.handle_bytes);
    return 0;
}
