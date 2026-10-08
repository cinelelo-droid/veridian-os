/* corr-w25-memfd-secret F-W25MS-REV-3: measure the MAP_PRIVATE
 * mmap verdict on a secretmem fd -- claimed on four surfaces,
 * never measured in the committed set. Raw verdicts printed. */
#include <stdio.h>
#include <errno.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <unistd.h>

int main(void)
{
    long fd = syscall(447, 0); /* memfd_secret(0) */
    printf("K cr rc=%ld e=%d\n", fd, fd < 0 ? errno : 0);
    if (fd < 0)
        return 1;
    errno = 0;
    void *p = mmap(NULL, 4096, PROT_READ | PROT_WRITE,
                   MAP_PRIVATE, (int)fd, 0);
    printf("K mpv rc=%s e=%d\n", p == MAP_FAILED ? "-1" : "ok",
           p == MAP_FAILED ? errno : 0);
    errno = 0;
    void *q = mmap(NULL, 4096, PROT_READ | PROT_WRITE,
                   MAP_SHARED, (int)fd, 0);
    printf("K msh rc=%s e=%d va=%p\n", q == MAP_FAILED ? "-1" : "ok",
           q == MAP_FAILED ? errno : 0, q);
    return 0;
}
