/* Independent host probe for rev-w25-enosys-frontier: the raw
 * six-arg inline-asm door (glibc syscall() hides raw -errno as
 * -1+errno). Replicates the persona triplet arg shape:
 *   v = door(nr, buf, 1, 0,0,0,0)      valid-ish args
 *   f = door(nr, buf, ~0UL, 0,0,0,0)   bogus flags
 *   n = door(nr, 0,0,0,0,0,0)          null ptr
 */
#include <stdio.h>
#include <sys/utsname.h>
static char buf[64];
static long door(unsigned long nr, unsigned long a, unsigned long b,
                 unsigned long c, unsigned long d, unsigned long e,
                 unsigned long f)
{
    long r;
    register unsigned long r4 __asm__("r10") = d;
    register unsigned long r5 __asm__("r8") = e;
    register unsigned long r6 __asm__("r9") = f;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a), "S"(b),
                                       "d"(c), "r"(r4), "r"(r5), "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}
int main(void)
{
    static const struct { unsigned long nr; const char *name; } t[] = {
        {454,"futex_wake"},{455,"futex_wait"},{456,"futex_requeue"},
        {457,"statmount"},{458,"listmount"},{459,"lsm_get_self_attr"},
        {460,"lsm_set_self_attr"},{461,"lsm_list_modules"},{462,"mseal"},
        {463,"setxattrat(beyond)"},{0xfffffffful,"0xffffffff"},
        {39,"getpid"},
    };
    struct utsname u; uname(&u);
    printf("# host %s %s\n", u.release, u.machine);
    for (unsigned i = 0; i < sizeof(t)/sizeof(t[0]); i++) {
        long v = door(t[i].nr,(unsigned long)buf,1,0,0,0,0);
        long f = door(t[i].nr,(unsigned long)buf,~0UL,0,0,0,0);
        long n = door(t[i].nr,0,0,0,0,0,0);
        printf("nr=%lu %s valid=%ld bogus=%ld null=%ld\n",
               t[i].nr, t[i].name, v, f, n);
    }
    return 0;
}
