/* rev-w25-mempolicy-home: INDEPENDENT host probe of
 * set_mempolicy_home_node (nr 450) on 6.8.0-1061-aws.
 * Raw inline-asm syscall doors -- the kernel's verbatim
 * signed return, not glibc's -1+errno convention. */
#define _GNU_SOURCE
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <sys/utsname.h>

static long sc4(long nr, long a, long b, long c, long d) {
    long rc;
    register long r10 __asm__("r10") = d;
    __asm__ volatile("syscall"
                     : "=a"(rc)
                     : "a"(nr), "D"(a), "S"(b), "d"(c), "r"(r10)
                     : "rcx", "r11", "memory");
    return rc;
}
static long sc6(long nr, long a, long b, long c, long d, long e,
                long f) {
    long rc;
    register long r10 __asm__("r10") = d;
    register long r8 __asm__("r8") = e;
    register long r9 __asm__("r9") = f;
    __asm__ volatile("syscall"
                     : "=a"(rc)
                     : "a"(nr), "D"(a), "S"(b), "d"(c), "r"(r10),
                       "r"(r8), "r"(r9)
                     : "rcx", "r11", "memory");
    return rc;
}
static long sc3(long nr, long a, long b, long c) {
    long rc;
    __asm__ volatile("syscall"
                     : "=a"(rc)
                     : "a"(nr), "D"(a), "S"(b), "d"(c)
                     : "rcx", "r11", "memory");
    return rc;
}
static long sc5(long nr, long a, long b, long c, long d, long e) {
    long rc;
    register long r10 __asm__("r10") = d;
    register long r8 __asm__("r8") = e;
    __asm__ volatile("syscall"
                     : "=a"(rc)
                     : "a"(nr), "D"(a), "S"(b), "d"(c), "r"(r10),
                       "r"(r8)
                     : "rcx", "r11", "memory");
    return rc;
}

#define HN(s, n, node, f) sc4(450, (long)(s), (long)(n), (long)(node), (long)(f))
#define MB(a, l, m, nm, mx, fl) sc6(237, (long)(a), (long)(l), (long)(m), (long)(nm), (long)(mx), (long)(fl))
#define SMP(m, nm, mx) sc3(238, (long)(m), (long)(nm), (long)(mx))
#define GMP(pol, nm, mx, a, fl) sc5(239, (long)(pol), (long)(nm), (long)(mx), (long)(a), (long)(fl))

#define MPOL_BIND 2
#define MPOL_INTERLEAVE 3
#define MPOL_PREFERRED 1
#define MPOL_LOCAL 4
#define MPOL_PREFERRED_MANY 5
#define MPOL_DEFAULT 0

static unsigned long node0[16] = { 1UL };

int main(void) {
    struct utsname u;
    uname(&u);
    printf("R ini pid=%d ppid=%d uname=%s\n", getpid(), getppid(),
           u.release);
    printf("R gpd rc=%ld\n", HN(0x1000, 0, 0, 0));
    char *base = mmap(0, 16384, PROT_READ | PROT_WRITE,
                      MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    printf("R map base=%p\n", (void *)base);
    printf("R arm rc=%ld\n", MB(base, 16384, MPOL_BIND, node0, 128, 0));
    printf("R hn0 rc=%ld\n", HN(base, 16384, 0, 0));
    printf("R hnr rc=%ld\n", HN(base, 16384, 0, 0));
    printf("R fl1 rc=%ld\n", HN(base, 16384, 0, 1));
    printf("R fl2 rc=%ld\n", HN(base, 16384, 0, 2));
    printf("R flh rc=%ld\n", HN(base, 16384, 0, 0x80000000UL));
    printf("R nd1 rc=%ld\n", HN(base, 16384, 1, 0));
    printf("R n99 rc=%ld\n", HN(base, 16384, 99, 0));
    printf("R nmx rc=%ld\n", HN(base, 16384, 1024, 0));
    printf("R nbg rc=%ld\n", HN(base, 16384, 0x100000, 0));
    printf("R lz0 rc=%ld\n", HN(base, 0, 0, 0));
    printf("R lz1 rc=%ld\n", HN(base, 1, 0, 0));
    printf("R lwf rc=%ld\n", HN(base, 0xfffffffffffff000UL, 0, 0));
    printf("R lov rc=%ld\n", HN(base, 0xffffffffffff0000UL, 0, 0));
    printf("R ual rc=%ld\n", HN((unsigned long)base + 123, 16384, 0, 0));
    printf("R unm rc=%ld\n", HN(0x0000700000000000UL, 16384, 0, 0));
    char *r1 = mmap(0, 16384, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    printf("R nop rc=%ld\n", HN(r1, 16384, 0, 0));
    char *r2 = mmap(0, 16384, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    long s1 = MB(r2, 16384, MPOL_BIND, node0, 128, 0);
    long s2 = MB(r2, 16384, MPOL_DEFAULT, 0, 0, 0);
    printf("R dfl rc=%ld (s=%ld,%ld)\n", HN(r2, 16384, 0, 0), s1, s2);
    char *rl = mmap(0, 16384, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    s1 = MB(rl, 16384, MPOL_LOCAL, 0, 0, 0);
    printf("R loc rc=%ld (s=%ld)\n", HN(rl, 16384, 0, 0), s1);
    char *ri = mmap(0, 16384, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    s1 = MB(ri, 16384, MPOL_INTERLEAVE, node0, 128, 0);
    printf("R ilv rc=%ld (s=%ld)\n", HN(ri, 16384, 0, 0), s1);
    char *rp = mmap(0, 16384, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    s1 = MB(rp, 16384, MPOL_PREFERRED, node0, 128, 0);
    printf("R prf rc=%ld (s=%ld)\n", HN(rp, 16384, 0, 0), s1);
    char *ry = mmap(0, 16384, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    s1 = MB(ry, 16384, MPOL_PREFERRED_MANY, node0, 128, 0);
    long ryrc = HN(ry, 16384, 0, 0);
    int pol = -1;
    long rb = GMP(&pol, 0, 0, (unsigned long)ry, 1 | 2);
    printf("R pmy rc=%ld (s=%ld)\n", ryrc, s1);
    printf("R pmyr rb=%ld pol=%d\n", rb, pol);
    char *rh = mmap(0, 49152, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    long mu = munmap(rh + 16384, 16384);
    s1 = MB(rh, 16384, MPOL_BIND, node0, 128, 0);
    s2 = MB(rh + 32768, 16384, MPOL_BIND, node0, 128, 0);
    printf("R hol rc=%ld (munmap=%ld s=%ld,%ld)\n",
           HN(rh, 49152, 0, 0), mu, s1, s2);
    printf("R prt rc=%ld\n", HN(base, 65536, 0, 0));
    printf("R led rc=%ld\n", HN(base - 4096, 20480, 0, 0));
    char *rx = mmap(0, 32768, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    s1 = MB(rx, 16384, MPOL_BIND, node0, 128, 0);
    s2 = MB(rx + 16384, 16384, MPOL_LOCAL, 0, 0, 0);
    printf("R mix rc=%ld (s=%ld,%ld)\n", HN(rx, 32768, 0, 0), s1, s2);
    s1 = SMP(MPOL_BIND, node0, 128);
    char *rpz = mmap(0, 16384, PROT_READ | PROT_WRITE,
                     MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    printf("R prc rc=%ld (s=%ld)\n", HN(rpz, 16384, 0, 0), s1);
    printf("R rst rc=%ld\n", SMP(MPOL_DEFAULT, 0, 0));
    printf("R ord rc=%ld\n", HN((unsigned long)base + 123, 16384, 99, 1));
    printf("R ofl rc=%ld\n", HN(base, 0, 0, 1));
    printf("R ond rc=%ld\n", HN(base, 0, 99, 0));
    printf("R onu rc=%ld\n", HN(0x0000700000000000UL, 16384, 99, 0));
    printf("R nul rc=%ld\n", HN(0, 4096, 0, 0));
    return 0;
}
