/* rev-w25-cachestat independent host probe -- written fresh for the
 * hostile review; does NOT reuse the lane's /tmp/cs-probe.c.
 * Raw nr-451 calls, no glibc wrappers for the door. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

struct cs_range { uint64_t off, len; };
struct cs_stat { uint64_t nr_cache, nr_dirty, nr_writeback,
                 nr_evicted, nr_recently_fouled; };

static long cs(int fd, uint64_t off, uint64_t len,
               struct cs_stat *st, unsigned flags) {
    struct cs_range r = { off, len };
    struct cs_stat s;
    long rc = syscall(451, fd, &r, st ? st : &s, flags);
    return rc ? -errno : rc;
}
static long cs_raw(int fd, struct cs_range *r,
                   struct cs_stat *st, unsigned flags) {
    long rc = syscall(451, fd, r, st, flags);
    return rc ? -errno : rc;
}

static int fails;
#define CK(name, cond) do { \
    printf("%-46s %s\n", name, (cond) ? "ok" : "FAIL"); \
    if (!(cond)) fails++; } while (0)

static void write_pages(int fd, int n) {
    char pg[4096];
    for (int i = 0; i < n; i++) {
        memset(pg, 'A' + i, sizeof pg);
        if (write(fd, pg, sizeof pg) != sizeof pg) perror("write");
    }
}

int main(void) {
    struct cs_stat s;
    long rc;
    char pg[4096];

    /* ---- door grammar on a tmpfs file (/dev/shm) ---- */
    int fd = open("/dev/shm/revcs", O_RDWR | O_CREAT | O_TRUNC, 0600);
    CK("open tmpfs", fd >= 0);

    CK("fresh rc=0", cs(fd, 0, 0, &s, 0) == 0 && s.nr_cache == 0);
    CK("flags=1 -EINVAL", cs(fd, 0, 0, &s, 1) == -EINVAL);
    CK("flags=0x80000000 -EINVAL",
       cs(fd, 0, 0, &s, 0x80000000u) == -EINVAL);
    CK("range NULL -EFAULT", cs_raw(fd, NULL, &s, 0) == -EFAULT);
    { struct cs_range r = {0,0};
      CK("stat NULL -EFAULT", cs_raw(fd, &r, NULL, 0) == -EFAULT); }
    CK("range=-1 -EFAULT",
       cs_raw(fd, (void *)-1, &s, 0) == -EFAULT);
    { struct cs_range r = {0,0};
      CK("stat=-1 -EFAULT",
         cs_raw(fd, &r, (void *)-1, 0) == -EFAULT); }

    /* PROT_NONE crossing + PROT_READ stat placement */
    void *m = mmap(NULL, 8192, PROT_READ|PROT_WRITE,
                   MAP_PRIVATE|MAP_ANONYMOUS, -1, 0);
    mprotect((char *)m + 4096, 4096, PROT_NONE);
    { struct cs_range r = {0,0};
      CK("stat crossing PROT_NONE -EFAULT",
         cs_raw(fd, &r, (void *)((char *)m + 4096 - 8), 0)
         == -EFAULT); }
    mprotect((char *)m + 4096, 4096, PROT_READ);
    { struct cs_range r = {0,0};
      CK("stat on PROT_READ -EFAULT",
         cs_raw(fd, &r, (void *)((char *)m + 4096 - 8), 0)
         == -EFAULT); }
    munmap(m, 8192);

    /* ---- residency on tmpfs ---- */
    write_pages(fd, 4);
    rc = cs(fd, 0, 0, &s, 0);
    printf("tmpfs write4: rc=%ld c=%lu d=%lu w=%lu e=%lu f=%lu\n",
           rc, s.nr_cache, s.nr_dirty, s.nr_writeback,
           s.nr_evicted, s.nr_recently_fouled);
    CK("tmpfs c=4", rc == 0 && s.nr_cache == 4);
    CK("tmpfs all-or-nothing dirty (d==0||d==c)",
       s.nr_dirty == 0 || s.nr_dirty == s.nr_cache);
    CK("tmpfs HOST dirty==0 (6.8 claim)",
       s.nr_dirty == 0);
    CK("len=1B -> c=1", cs(fd,0,1,&s,0)==0 && s.nr_cache==1);
    CK("len=4097 -> c=2", cs(fd,0,4097,&s,0)==0 && s.nr_cache==2);
    CK("off=1 floor -> c=4", cs(fd,1,4*4096,&s,0)==0
       && s.nr_cache==4);
    CK("off=2p len0 -> c=2", cs(fd,2*4096,0,&s,0)==0
       && s.nr_cache==2);
    CK("off=EOF -> c=0", cs(fd,4*4096,4*4096,&s,0)==0
       && s.nr_cache==0);
    CK("off=64p -> c=0", cs(fd,64*4096,0,&s,0)==0
       && s.nr_cache==0);
    CK("len=(1G+1)p clamp -> c=4",
       cs(fd,0,((uint64_t)1<<30)*4096+4096,&s,0)==0
       && s.nr_cache==4);
    CK("off=4096 len=~0 wrap -> c=0",
       cs(fd,4096,~0UL,&s,0)==0 && s.nr_cache==0);
    for (int i = 0; i < 4; i++)
        pread(fd, pg, 4096, i * 4096);
    CK("pread -> c=4", cs(fd,0,0,&s,0)==0 && s.nr_cache==4);
    CK("fadvise DONTNEED rc=0 tmpfs",
       posix_fadvise(fd, 0, 0, POSIX_FADV_DONTNEED) == 0);
    rc = cs(fd, 0, 0, &s, 0);
    CK("tmpfs DONTNEED keeps c=4", rc == 0 && s.nr_cache == 4);

    /* mmap read fault installs folios on hole pages */
    int sf = open("/dev/shm/revcs-s", O_RDWR|O_CREAT|O_TRUNC, 0600);
    lseek(sf, 4 * 4096 - 1, SEEK_SET);
    write(sf, "x", 1);
    void *sm = mmap(NULL, 4 * 4096, PROT_READ, MAP_SHARED, sf, 0);
    volatile char z = ((volatile char *)sm)[0] +
                      ((volatile char *)sm)[2 * 4096];
    (void)z;
    CK("mmap read-fault holes -> c=3",
       cs(sf,0,0,&s,0)==0 && s.nr_cache==3);
    munmap(sm, 4 * 4096);
    /* mmap SHARED write fault */
    sm = mmap(NULL, 4096, PROT_READ|PROT_WRITE, MAP_SHARED, fd, 0);
    ((volatile char *)sm)[0] = 'z';
    munmap(sm, 4096);
    rc = cs(fd, 0, 0, &s, 0);
    CK("mmap write-fault c=4", rc == 0 && s.nr_cache == 4);

    int mfd = memfd_create("revcs", MFD_CLOEXEC);
    write_pages(mfd, 2);
    CK("memfd c=2", cs(mfd,0,0,&s,0)==0 && s.nr_cache==2);
    close(mfd);

#ifdef SYS_memfd_secret
    long secfd = syscall(SYS_memfd_secret, 0);
    printf("memfd_secret rc=%ld\n", secfd < 0 ? (long)-errno : secfd);
    if (secfd >= 0) {
        CK("secretmem fd rc=0 zeros",
           cs(secfd,0,0,&s,0)==0 && s.nr_cache==0);
        close(secfd);
    } else {
        CK("secretmem absent rc<0 (ENOSYS)", 1);
    }
#endif

    /* fd taxonomy */
    int p[2]; pipe(p);
    CK("pipe rd rc=0 zeros", cs(p[0],0,0,&s,0)==0
       && s.nr_cache==0);
    close(p[0]); close(p[1]);
    int dd = open("/dev/shm", O_RDONLY|O_DIRECTORY);
    CK("dir fd rc=0 zeros", cs(dd,0,0,&s,0)==0
       && s.nr_cache==0);
    close(dd);
    dd = open("/dev/null", O_RDWR);
    CK("/dev/null fd rc=0 zeros", cs(dd,0,0,&s,0)==0
       && s.nr_cache==0);
    close(dd);
    dd = socket(AF_UNIX, SOCK_STREAM, 0);
    CK("AF_UNIX fd rc=0 zeros", cs(dd,0,0,&s,0)==0
       && s.nr_cache==0);
    close(dd);
    dd = open("/proc/version", O_RDONLY);
    CK("procfs fd rc=0 zeros", cs(dd,0,0,&s,0)==0
       && s.nr_cache==0);
    close(dd);
    CK("fd=-1 -EBADF", cs(-1,0,0,&s,0) == -EBADF);
    dd = open("/dev/shm/revcs", O_RDONLY|O_PATH);
    CK("O_PATH -EBADF", cs(dd,0,0,&s,0) == -EBADF);
    close(dd);
    dd = open("/dev/shm/revcs", O_WRONLY);
    CK("O_WRONLY rc=0 c=4", cs(dd,0,0,&s,0)==0
       && s.nr_cache==4);
    close(dd);
    close(fd);
    fd = open("/dev/shm/revcs", O_RDWR);
    CK("close+reopen c=4", cs(fd,0,0,&s,0)==0 && s.nr_cache==4);
    CK("ftruncate 2p -> c=2",
       ftruncate(fd, 8192)==0 && cs(fd,0,0,&s,0)==0
       && s.nr_cache==2);
    CK("ftruncate 0 -> c=0",
       ftruncate(fd, 0)==0 && cs(fd,0,0,&s,0)==0
       && s.nr_cache==0);

    /* shared-cache child on the inherited fd after 3p rewrite */
    lseek(fd, 0, SEEK_SET);
    write_pages(fd, 3);
    static long crc; static struct cs_stat css;
    pid_t cp = fork();
    if (cp == 0) {
        struct cs_range r = {0,0};
        crc = cs_raw(fd, &r, &css, 0);
        _exit(crc == 0 && css.nr_cache == 3 ? 0 : 5);
    }
    int wst; waitpid(cp, &wst, 0);
    CK("clone child same cache c=3", WIFEXITED(wst)
       && WEXITSTATUS(wst) == 0);
    close(fd);

    /* ---- ext4 family (root fs) ---- */
    int ef = open("/home/ubuntu/revcs-ext4",
                  O_RDWR|O_CREAT|O_TRUNC, 0600);
    write_pages(ef, 4);
    rc = cs(ef, 0, 0, &s, 0);
    printf("ext4 write4: rc=%ld c=%lu d=%lu w=%lu e=%lu f=%lu\n",
           rc, s.nr_cache, s.nr_dirty, s.nr_writeback,
           s.nr_evicted, s.nr_recently_fouled);
    CK("ext4 c=4 d=4 (dirty leg)", rc == 0 && s.nr_cache == 4
       && s.nr_dirty == 4);
    fsync(ef);
    rc = cs(ef, 0, 0, &s, 0);
    printf("ext4 post-fsync: c=%lu d=%lu w=%lu e=%lu f=%lu\n",
           s.nr_cache, s.nr_dirty, s.nr_writeback,
           s.nr_evicted, s.nr_recently_fouled);
    CK("ext4 fsync d->0", s.nr_dirty == 0);
    posix_fadvise(ef, 0, 0, POSIX_FADV_DONTNEED);
    rc = cs(ef, 0, 0, &s, 0);
    printf("ext4 DONTNEED: c=%lu e=%lu f=%lu\n",
           s.nr_cache, s.nr_evicted, s.nr_recently_fouled);
    CK("ext4 DONTNEED evicts c=0", rc == 0 && s.nr_cache == 0);
    for (int i = 0; i < 4; i++) pread(ef, pg, 4096, i*4096);
    rc = cs(ef, 0, 0, &s, 0);
    printf("ext4 refault: c=%lu e=%lu f=%lu\n",
           s.nr_cache, s.nr_evicted, s.nr_recently_fouled);
    CK("ext4 refault c=4", rc == 0 && s.nr_cache == 4);
    close(ef);
    unlink("/home/ubuntu/revcs-ext4");

    printf("FAILS=%d\n", fails);
    return fails ? 1 : 0;
}
