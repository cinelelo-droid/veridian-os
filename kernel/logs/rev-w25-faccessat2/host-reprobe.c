/* rev-w25-faccessat2 independent host reprobe -- libc syscall(),
 * NOT the lane's nostdlib probe.c. Re-derives the verdicts the
 * lane claimed host-probed. */
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <sys/syscall.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sched.h>

static long raw(int nr, long a, long b, long c, long d) {
    long r = syscall(nr, a, b, c, d);
    return (r == -1) ? -errno : r;
}
static long fa2(int fd, const char *p, int m, int f) {
    return raw(439, fd, (long)p, m, f);
}
static long fa269(int fd, const char *p, int m, long junk) {
    /* 3-arg door with a stuffed r10 the kernel must not read */
    register long r10 __asm__("r10") = junk;
    register long r8 __asm__("r8") = 0;
    long ret;
    __asm__ volatile("syscall" : "=a"(ret)
        : "a"(269L), "D"((long)fd), "S"(p), "d"((long)m), "r"(r10), "r"(r8)
        : "rcx","r11","memory");
    return ret;
}
static void mkfile(const char *p, int m) {
    int f = open(p, O_CREAT|O_WRONLY, m); if (f>=0) close(f);
}
int main(void) {
    setbuf(stdout, NULL);
    /* scratch */
    mkdir("/tmp/revft-probe/s3", 0777);
    mkdir("/tmp/revft-probe/s3/d", 0777);
    chdir("/tmp/revft-probe/s3/d");
    umask(0);
    mkfile("f", 0644); mkfile("g", 0600); mkfile("z", 0660);
    mkfile("h", 0060); mkfile("k", 0060);
    chown("z", 65534, 65534); chown("h", 0, 65534);
    symlink("f", "lx"); symlink("gone", "dl"); symlink("l1","l2");
    symlink("f","l1"); symlink("g","lx2");
    int dfd = open(".", O_RDONLY|O_DIRECTORY);
    int ofd_f = open("f", O_PATH);

    printf("gpd_missing      %ld (exp -2)\n", fa2(AT_FDCWD,"nf",R_OK,0));
    printf("eaccess_legal    %ld (exp 0)\n", fa2(AT_FDCWD,"f",R_OK,0x200));
    printf("nofollow_legal   %ld (exp 0)\n", fa2(AT_FDCWD,"f",R_OK,0x100));
    printf("noautomount_800  %ld (exp -22)\n", fa2(AT_FDCWD,"f",R_OK,0x800));
    printf("badflag_4        %ld (exp -22)\n", fa2(AT_FDCWD,"f",R_OK,0x4));
    printf("badflag_4000     %ld (exp -22)\n", fa2(AT_FDCWD,"f",R_OK,0x4000));
    printf("badflag_ff       %ld (exp -22)\n", fa2(AT_FDCWD,"f",R_OK,0xffffffffu));
    printf("alllegal_1300    %ld (exp 0)\n", fa2(AT_FDCWD,"f",R_OK,0x1300));
    printf("mode8            %ld (exp -22)\n", fa2(AT_FDCWD,"f",8,0));
    printf("modeffff         %ld (exp -22)\n", fa2(AT_FDCWD,"f",0xffff,0));
    printf("mode7_xmiss      %ld (exp -13)\n", fa2(AT_FDCWD,"f",7,0));
    /* EINVAL-before-walk ordering the lane asserted but did
     * not log a probe row for: nonexistent path + bad flag */
    printf("MISSING+badflag  %ld (exp -22 if flag check first)\n",
           fa2(AT_FDCWD,"definitely-not-here",R_OK,0x4));
    printf("MISSING+mode8    %ld (exp -22)\n",
           fa2(AT_FDCWD,"definitely-not-here",8,0));
    printf("MISSING+flag0    %ld (exp -2)\n",
           fa2(AT_FDCWD,"definitely-not-here",R_OK,0));
    /* link taxonomy */
    printf("dl_nofollow      %ld (exp 0)\n", fa2(AT_FDCWD,"dl",R_OK,0x100));
    printf("dl_follow        %ld (exp -2)\n", fa2(AT_FDCWD,"dl",R_OK,0));
    printf("dl_W_nf          %ld (exp 0)\n", fa2(AT_FDCWD,"dl",W_OK,0x100));
    printf("dl_X_nf          %ld (exp 0)\n", fa2(AT_FDCWD,"dl",X_OK,0x100));
    printf("dl_F_nf          %ld (exp 0)\n", fa2(AT_FDCWD,"dl",F_OK,0x100));
    printf("l2_nofollow      %ld (exp 0)\n", fa2(AT_FDCWD,"l2",R_OK,0x100));
    printf("l2_follow        %ld (exp 0)\n", fa2(AT_FDCWD,"l2",R_OK,0));
    printf("magic_nf         %ld (exp 0)\n", fa2(AT_FDCWD,"/proc/self/fd/1",R_OK,0x100));
    /* dirfd grammar */
    printf("dfd_f            %ld (exp 0)\n", fa2(dfd,"f",R_OK,0));
    printf("filefd_rel       %ld (exp -20)\n", fa2(ofd_f,"g",R_OK,0));
    printf("badfd            %ld (exp -9)\n", fa2(9999,"f",R_OK,0));
    printf("badfd_abs        %ld (exp 0)\n", fa2(9999,"/tmp/revft-probe/s3/d/f",R_OK,0));
    /* empty-path */
    printf("empty_noEMPTY    %ld (exp -2)\n", fa2(AT_FDCWD,"",R_OK,0));
    printf("ofd_empty_R      %ld (exp 0)\n", fa2(ofd_f,"",R_OK,0x1000));
    printf("ofd_empty_X      %ld (exp -13)\n", fa2(ofd_f,"",X_OK,0x1000));
    printf("ofd_nonempty     %ld (exp -20)\n", fa2(ofd_f,"f",R_OK,0x1000));
    printf("dl_nf_empty      %ld (exp 0)\n", fa2(AT_FDCWD,"dl",R_OK,0x1100));
    /* legacy contrast */
    printf("lg269_dl         %ld (exp -2)\n", raw(269,AT_FDCWD,(long)"dl",R_OK,0));
    printf("lg269_stuffed    %ld (exp -2, flag dropped)\n", fa269(AT_FDCWD,"dl",R_OK,0x100));
    printf("lg269_lx_W       %ld (exp 0)\n", raw(269,AT_FDCWD,(long)"lx",W_OK,0));
    printf("access21_dl      %ld (exp -2)\n", raw(21,(long)"dl",R_OK,0,0));
    /* root on 0600 */
    printf("root_g_F         %ld (exp 0)\n", fa2(AT_FDCWD,"g",F_OK,0));
    printf("root_g_R         %ld (exp 0)\n", fa2(AT_FDCWD,"g",R_OK,0));
    printf("root_g_W         %ld (exp 0)\n", fa2(AT_FDCWD,"g",W_OK,0));
    printf("root_g_X         %ld (exp -13)\n", fa2(AT_FDCWD,"g",X_OK,0));
    /* AT_EACCESS split both directions in children */
    pid_t c = fork();
    if (c==0) {
        setgroups(0,NULL);
        setresgid(-1,65534,-1);
        setresuid(-1,65534,-1);   /* ruid=0 euid=65534 */
        long v0=fa2(AT_FDCWD,"g",R_OK,0);
        long v1=fa2(AT_FDCWD,"g",R_OK,0x200);
        long v2=fa2(AT_FDCWD,"k",R_OK,0x200);
        long v3=fa2(AT_FDCWD,"k",R_OK,0);
        long v4=fa2(AT_FDCWD,"h",W_OK,0x200);
        printf("childA r0/e65534: gR0=%ld gRe=%ld kRe=%ld kR0=%ld hWe=%ld (exp 0,-13,-13,0,0)\n",
               v0,v1,v2,v3,v4);
        fflush(NULL); _exit(0);
    }
    int st; waitpid(c,&st,0);
    c = fork();
    if (c==0) {
        setgroups(0,NULL);
        setresuid(65534,0,0);     /* ruid=65534 euid=0 */
        long v0=fa2(AT_FDCWD,"g",R_OK,0);
        long v1=fa2(AT_FDCWD,"g",R_OK,0x200);
        long v2=fa2(AT_FDCWD,"g",X_OK,0x200);
        printf("childB r65534/e0: gR0=%ld gRe=%ld gXe=%ld (exp -13,0,-13)\n",
               v0,v1,v2);
        fflush(NULL); _exit(0);
    }
    waitpid(c,&st,0);
    /* nobody link pair */
    c = fork();
    if (c==0) {
        setgroups(0,NULL); setresgid(65534,65534,65534);
        setresuid(65534,65534,65534);
        long v0=fa2(AT_FDCWD,"lx2",R_OK,0);
        long v1=fa2(AT_FDCWD,"lx2",R_OK,0x100);
        long v2=fa2(AT_FDCWD,"lx2",W_OK,0x100);
        long v3=fa2(AT_FDCWD,"dl",F_OK,0x100);
        printf("nobody lnk: follow=%ld nf=%ld nfW=%ld dlF=%ld (exp -13,0,0,0)\n",
               v0,v1,v2,v3);
        fflush(NULL); _exit(0);
    }
    waitpid(c,&st,0);
    /* traversal */
    mkdir("/tmp/revft-probe/s3/d2",0700); mkfile("/tmp/revft-probe/s3/d2/f",0644);
    c = fork();
    if (c==0) {
        setgroups(0,NULL); setresgid(65534,65534,65534);
        setresuid(65534,65534,65534);
        long v0=fa2(AT_FDCWD,"/tmp/revft-probe/s3/d2/f",R_OK,0);
        printf("dtr nobody: %ld (exp -13)\n", v0);
        fflush(NULL); _exit(0);
    }
    waitpid(c,&st,0);
    /* noexec + ro mount legs need CAP_SYS_ADMIN: try inside
     * the unshare envelope if present, else report skip */
    mkdir("/tmp/revft-probe/s3/nx",0777);
    if (mount("tmpfs","/tmp/revft-probe/s3/nx","tmpfs",MS_NOEXEC,0)==0) {
        mkfile("/tmp/revft-probe/s3/nx/x",0755);
        printf("noexec_X         %ld (exp -13)\n", fa2(AT_FDCWD,"/tmp/revft-probe/s3/nx/x",X_OK,0));
        printf("noexec_R         %ld (exp 0)\n", fa2(AT_FDCWD,"/tmp/revft-probe/s3/nx/x",R_OK,0));
    } else printf("noexec_mount     SKIP rc=%d\n", errno);
    mkdir("/tmp/revft-probe/s3/ro",0777);
    if (mount("tmpfs","/tmp/revft-probe/s3/ro","tmpfs",0,0)==0) {
        mkfile("/tmp/revft-probe/s3/ro/rf",0644);
        if (mount("tmpfs","/tmp/revft-probe/s3/ro","tmpfs",MS_RDONLY|MS_REMOUNT,0)==0) {
            printf("erofs_W          %ld (exp -30)\n", fa2(AT_FDCWD,"/tmp/revft-probe/s3/ro/rf",W_OK,0));
            printf("erofs_R          %ld (exp 0)\n", fa2(AT_FDCWD,"/tmp/revft-probe/s3/ro/rf",R_OK,0));
        } else printf("erofs_remount    SKIP rc=%d\n", errno);
    } else printf("erofs_mount      SKIP rc=%d\n", errno);
    printf("nul_path         %ld (exp -14)\n", fa2(AT_FDCWD,NULL,R_OK,0));
    return 0;
}
