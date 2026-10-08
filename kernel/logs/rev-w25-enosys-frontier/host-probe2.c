/* Variant probes: does the -22/-14 asymmetry track usize value,
 * req->size field, or buffer contents? */
#include <stdio.h>
#include <string.h>
static char buf[4096];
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
    /* 457 statmount / 458 listmount with different usize legs */
    for (int k = 0; k < 2; k++) {
        unsigned long nr = k ? 458 : 457;
        printf("nr=%lu usize=1: %ld  usize=~0: %ld  usize=4096: %ld  usize=16: %ld  usize=PAGE+1: %ld\n",
               nr,
               door(nr,(unsigned long)buf,1,0,0,0,0),
               door(nr,(unsigned long)buf,~0UL,0,0,0,0),
               door(nr,(unsigned long)buf,4096,0,0,0,0),
               door(nr,(unsigned long)buf,16,0,0,0,0),
               door(nr,(unsigned long)buf,4097,0,0,0,0));
    }
    /* listmount with req->size preset (a plausible alt probe shape) */
    memset(buf, 0, sizeof(buf));
    *(unsigned int*)buf = 16;   /* req->size = 16 */
    printf("458 size=16 usize=~0: %ld\n", door(458,(unsigned long)buf,~0UL,0,0,0,0));
    *(unsigned int*)buf = 4096;
    printf("458 size=4096 usize=~0: %ld\n", door(458,(unsigned long)buf,~0UL,0,0,0,0));
    return 0;
}
