/* w25-mremap-uart.h -- the mremap(2) door over the shared
 * w25-proc-uart.h layer: the mmap/mremap/munmap syscalls, the
 * PROT_/MAP_ flag words the uapi carries, the MREMAP_
 * relocation flags, and the read(2)-into-VA -EFAULT probe the
 * unmapped-range legs ride. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mmap(addr, len, prot, flags, fd, off)          nr 9
 *   sys_munmap(addr, len)                              nr 11
 *   sys_mremap(old, old_len, new_len, flags, new)      nr 25
 *   sys_read(fd, buf, count)                           nr 0
 *
 * mremap flags (include/uapi/linux/mman.h):
 *   MREMAP_MAYMOVE   1 -- the kernel may relocate the VMA when
 *                         it cannot grow in place
 *   MREMAP_FIXED     2 -- relocate to exactly new_address;
 *                         requires MREMAP_MAYMOVE (-EINVAL
 *                         without it)
 *   MREMAP_DONTUNMAP 4 -- move the pages but leave the old VMA
 *                         mapped; private anon only, same
 *                         old_len == new_len move; accesses to
 *                         the old range re-fault fresh zero
 *                         pages (kernel >= 5.7)
 *
 * Verified kernel-side verdicts the legs record verbatim:
 *   grow without MREMAP_MAYMOVE when a VMA blocks the way
 *       -> -ENOMEM
 *   MREMAP_FIXED without MREMAP_MAYMOVE, an unknown flag bit,
 *       an unaligned old_address, or a DONTUNMAP grow
 *       -> -EINVAL
 *   old_address not under a live VMA -> -EFAULT
 *   read(fd, unmapped_va, 1) -> -EFAULT (the kernel's
 *       copy_to_user refuses; this is the door that proves the
 *       old range is unmapped -- write() to /dev/null never
 *       touches the user buffer so it cannot probe).
 */
#ifndef W25_MREMAP_UART_H
#define W25_MREMAP_UART_H

#include "w25-proc-uart.h"

#define W25MR_SYS_mremap 25

#define W25MR_PROT_NONE  0
#define W25MR_PROT_READ  1
#define W25MR_PROT_WRITE 2

#define W25MR_MAP_PRIVATE   0x02
#define W25MR_MAP_FIXED     0x10
#define W25MR_MAP_ANONYMOUS 0x20

#define W25MR_MREMAP_MAYMOVE   1
#define W25MR_MREMAP_FIXED     2
#define W25MR_MREMAP_DONTUNMAP 4

#define W25MR_ENOMEM 12
#define W25MR_EFAULT 14
#define W25MR_EINVAL 22

/* The fixed reservation VA: 0x600000000000 sits under the
 * 47-bit TASK_SIZE (~128 TiB) and above every mapping a fresh
 * /init carries (the static ELF image + its stack + the mmap
 * arena's top-down window) -- the reservation plus head-carve
 * makes the grow-in-place hole deterministic instead of
 * trusting the kernel's next-free-slot pick. */
#define W25MR_RESV_VA  0x600000000000UL
#define W25MR_RESV_LEN (1024UL * 4096)
#define W25MR_HOLE_LEN (256UL * 4096)

/* The sixth-argument syscall form mmap needs (fd on r8, off on
 * r9) -- the shared door tops out at w25_sc5, so the lane
 * carries its own copy like w25-mmap-uart.h does. */
static inline long w25mr_sc6(long nr, unsigned long a1, unsigned long a2,
                             unsigned long a3, unsigned long a4,
                             unsigned long a5, unsigned long a6)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    register unsigned long r6 __asm__("r9") = a6;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5),
                                       "r"(r6)
                     : "rcx", "r11", "memory");
    return r;
}

static long w25mr_mmap(unsigned long addr, unsigned long len, int prot,
                       int flags, long fd, unsigned long off)
{
    return w25mr_sc6(9, addr, len, (unsigned long)prot,
                   (unsigned long)flags, (unsigned long)fd, off);
}

static long w25mr_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(11, addr, len);
}

static long w25mr_mremap(unsigned long old_addr, unsigned long old_len,
                         unsigned long new_len, unsigned long flags,
                         unsigned long new_addr)
{
    return w25_sc5(W25MR_SYS_mremap, old_addr, old_len, new_len,
                   flags, new_addr);
}

/* The unmapped-range probe: read(2) into `va` copies kernel
 * bytes INTO the user buffer -- an unmapped destination earns
 * -EFAULT verbatim (write() to /dev/null never dereferences the
 * pointer and proves nothing). */
static long w25mr_probe_efault(int fd, unsigned long va)
{
    return w25_read(fd, (char *)va, 1);
}

#endif /* W25_MREMAP_UART_H */
