/* w25-userfaultfd-uart.h -- the userfaultfd(2) door over the
 * shared w25-proc-uart.h layer: the syscalls the w25-userfaultfd
 * persona needs (userfaultfd itself, mmap/munmap for the watched
 * range + the child stack, clone/futex/exit for the faulting
 * thread, gettid for the THREAD_ID cross-check), the uffd ioctl
 * command words, the uapi structs, and the flag bits the legs
 * record verbatim. Kept lane-local so the pinned sibling headers
 * stay byte-identical -- the shared door tops out at w25_sc5.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_mmap(addr, len, prot, flags, fd, off)          nr 9
 *   sys_munmap(addr, len)                              nr 11
 *   sys_clone(flags, cstk, ptid, ctid, tls)            nr 56
 *   sys_exit(code)                                     nr 60
 *   sys_gettid()                                       nr 186
 *   sys_futex(uaddr, op, val)                          nr 202
 *   sys_userfaultfd(flags)                             nr 323
 *
 * The clone door is the NPTL create shape verbatim (the
 * w25-pthread lane's proven flag set minus SETTLS -- the child
 * runs plain C on its own stack and never touches %fs):
 * CLONE_VM (the address space is shared -- the child's page
 * fault lands in the SAME mm the monitor registered, which is
 * the whole mechanism) | CLONE_FS | CLONE_FILES |
 * CLONE_SIGHAND | CLONE_SYSVSEM | CLONE_THREAD |
 * CLONE_PARENT_SETTID (the kernel stores the new tid at *ptid
 * before create returns) | CLONE_CHILD_CLEARTID (registers
 * *ctid for the exit-side store of 0 + the mm-shared-keyed
 * futex wake). Aiming ptid and ctid at the SAME word is the
 * glibc create idiom: the create-time tid store lands in the
 * join word, the child's sys_exit clears it and wakes the
 * futex -- the parent's FUTEX_WAIT is the join.
 *
 * The ioctl command words (uapi linux/userfaultfd.h): UFFDIO =
 * 0xAA and the subcommand numbers _UFFDIO_REGISTER 0x00,
 * _UFFDIO_UNREGISTER 0x01, _UFFDIO_WAKE 0x02, _UFFDIO_COPY 0x03,
 * _UFFDIO_ZEROPAGE 0x04, _UFFDIO_WRITEPROTECT 0x06,
 * _UFFDIO_CONTINUE 0x07, _UFFDIO_API 0x3F. _IOWR/_IOR are the
 * asm-generic _IOC encodings (dir<<30 | type<<8 | size<<16 |
 * nr), so:
 *   UFFDIO_API        _IOWR(0xAA, 0x3F, 24) = 0xc018aa3f
 *   UFFDIO_REGISTER   _IOWR(0xAA, 0x00, 32) = 0xc020aa00
 *   UFFDIO_UNREGISTER  _IOR(0xAA, 0x01, 16) = 0x8010aa01
 *   UFFDIO_WAKE        _IOR(0xAA, 0x02, 16) = 0x8010aa02
 *   UFFDIO_COPY       _IOWR(0xAA, 0x03, 40) = 0xc028aa03
 *   UFFDIO_ZEROPAGE   _IOWR(0xAA, 0x04, 32) = 0xc020aa04
 *
 * The userfaultfd flags argument takes O_CLOEXEC / O_NONBLOCK
 * plus UFFD_USER_MODE_ONLY (bit 0 -- the post-5.11 unprivileged
 * door; harmless under the pid-1 root persona, which also holds
 * CAP_SYS_PTRACE). UFFD_FEATURE_THREAD_ID (features bit 8)
 * makes each PAGEFAULT message's feat.ptid field name the
 * faulting thread -- the wire-level proof the event belongs to
 * the child, not the monitor.
 *
 * uffd_msg layout (packed): event u8 @0, reserved 7 bytes, then
 * arg.pagefault { flags u64 @8, address u64 @16, feat.ptid u32
 * @24 } -- 32 bytes total. A read() shorter than the message
 * gets -EINVAL; event 0x12 is UFFD_EVENT_PAGEFAULT and
 * UFFD_PAGEFAULT_FLAG_WRITE (bit 0) marks a write fault -- our
 * legs read never-dirtied pages, so the events carry fl=0.
 */
#ifndef W25_USERFAULTFD_UART_H
#define W25_USERFAULTFD_UART_H

#include "w25-proc-uart.h"

#define W25UF_SYS_mmap         9
#define W25UF_SYS_munmap       11
#define W25UF_SYS_clone        56
#define W25UF_SYS_exit         60
#define W25UF_SYS_gettid       186
#define W25UF_SYS_futex        202
#define W25UF_SYS_userfaultfd  323

/* map flags -- same layout as the sibling doors. */
#define W25UF_PROT_READ  1
#define W25UF_PROT_WRITE 2
#define W25UF_MAP_PRIVATE   0x02
#define W25UF_MAP_ANONYMOUS 0x20

/* the NPTL create flag set minus CLONE_SETTLS (no TLS on the
 * faulting thread's plain-C entry). */
#define W25UF_CLONE_VM             0x00000100ul
#define W25UF_CLONE_FS             0x00000200ul
#define W25UF_CLONE_FILES          0x00000400ul
#define W25UF_CLONE_SIGHAND        0x00000800ul
#define W25UF_CLONE_THREAD         0x00010000ul
#define W25UF_CLONE_SYSVSEM        0x00040000ul
#define W25UF_CLONE_PARENT_SETTID  0x00100000ul
#define W25UF_CLONE_CHILD_CLEARTID 0x00200000ul
#define W25UF_CLONE_FLAGS                                              \
    (W25UF_CLONE_VM | W25UF_CLONE_FS | W25UF_CLONE_FILES |            \
     W25UF_CLONE_SIGHAND | W25UF_CLONE_SYSVSEM | W25UF_CLONE_THREAD | \
     W25UF_CLONE_PARENT_SETTID | W25UF_CLONE_CHILD_CLEARTID)

#define W25UF_FUTEX_WAIT 0

/* userfaultfd(2) flags + features. */
#define W25UF_O_CLOEXEC            0x00080000ul
#define W25UF_USER_MODE_ONLY       0x1ul
#define W25UF_FEATURE_THREAD_ID    0x100ul /* 1 << 8 */

/* ioctl command words (see the header comment for the
 * _IOC encoding). */
#define W25UF_UFFDIO_API        0xc018aa3ful
#define W25UF_UFFDIO_REGISTER   0xc020aa00ul
#define W25UF_UFFDIO_UNREGISTER 0x8010aa01ul
#define W25UF_UFFDIO_WAKE       0x8010aa02ul
#define W25UF_UFFDIO_COPY       0xc028aa03ul
#define W25UF_UFFDIO_ZEROPAGE   0xc020aa04ul

/* uapi constants the legs record verbatim. */
#define W25UF_API                   0xaaul
#define W25UF_EVENT_PAGEFAULT       0x12ul
#define W25UF_PAGEFAULT_FLAG_WRITE  0x1ul
#define W25UF_REGISTER_MODE_MISSING 0x1ul
#define W25UF_COPY_MODE_DONTWAKE    0x1ul

/* the ioctls-bit positions the API + REGISTER answers carry. */
#define W25UF_BIT_REGISTER    (1ul << 0)
#define W25UF_BIT_UNREGISTER  (1ul << 1)
#define W25UF_BIT_WAKE        (1ul << 2)
#define W25UF_BIT_COPY        (1ul << 3)
#define W25UF_BIT_ZEROPAGE    (1ul << 4)
#define W25UF_BIT_WRITEPROTECT (1ul << 6)
#define W25UF_BIT_API         (1ul << 63)

/* errno literals the marks may print verbatim. */
#define W25UF_EPERM   1
#define W25UF_ENOENT  2
#define W25UF_EAGAIN  11
#define W25UF_EFAULT  14
#define W25UF_EINVAL  22
/* the sibling-convention name the corr bnd verdict binds
 * (corr-w25-userfaultfd): an alias of W25UF_ENOENT above. */
#define W25_ENOENT    W25UF_ENOENT

struct w25uf_range {
    unsigned long start;
    unsigned long len;
};

struct w25uf_api {
    unsigned long api;
    unsigned long features;
    unsigned long ioctls;
};

struct w25uf_register {
    struct w25uf_range range;
    unsigned long mode;
    unsigned long ioctls;
};

struct w25uf_copy {
    unsigned long dst;
    unsigned long src;
    unsigned long len;
    unsigned long mode;
    long copy;
};

/* uffd_msg decoded: the event byte @0, the pagefault union's
 * flags @8 / address @16 / feat.ptid @24 -- the packed uapi
 * shape, 32 bytes. */
struct w25uf_msg {
    unsigned char event;
    unsigned char r1;
    unsigned short r2;
    unsigned int r3;
    unsigned long pf_flags;
    unsigned long pf_addr;
    unsigned int pf_ptid;
    unsigned int pf_pad;
};

/* The six-argument door -- mmap's (addr, len, prot, flags, fd,
 * off) tuple needs arg4..arg6 on r10/r8/r9; the shared layer
 * tops out at w25_sc5. */
static inline long w25uf_sc6(long nr, unsigned long a1,
                             unsigned long a2, unsigned long a3,
                             unsigned long a4, unsigned long a5,
                             unsigned long a6)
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

/* clone carries five arguments -- rdi flags, rsi child_stack,
 * rdx parent_tidptr, r10 child_tidptr, r8 tls -- the register
 * layout the kernel's sys_clone reads. */
static inline long w25uf_sc5_clone(unsigned long flags,
                                   unsigned long cstk,
                                   void *ptid, void *ctid,
                                   unsigned long tls)
{
    return w25_sc5(W25UF_SYS_clone, flags, cstk,
                   (unsigned long)ptid, (unsigned long)ctid, tls);
}

static long w25uf_mmap(unsigned long len, unsigned long prot,
                       unsigned long flags)
{
    return w25uf_sc6(W25UF_SYS_mmap, 0, len, prot, flags,
                     (unsigned long)-1, 0);
}

static long w25uf_munmap(unsigned long addr, unsigned long len)
{
    return w25_sc2(W25UF_SYS_munmap, addr, len);
}

static long w25uf_clone(unsigned long cstk, void *tidptr)
{
    return w25uf_sc5_clone(W25UF_CLONE_FLAGS, cstk, tidptr,
                           tidptr, 0);
}

static void w25uf_exit_thread(int code)
{
    w25_sc1(W25UF_SYS_exit, (unsigned long)code);
    __builtin_unreachable();
}

static long w25uf_gettid(void)
{
    return w25_sc0(W25UF_SYS_gettid);
}

static long w25uf_futex_wait(volatile int *uaddr, int val)
{
    return w25_sc3(W25UF_SYS_futex, (unsigned long)uaddr,
                   W25UF_FUTEX_WAIT, (unsigned long)val);
}

static long w25uf_userfaultfd(unsigned long flags)
{
    return w25_sc1(W25UF_SYS_userfaultfd, flags);
}

#endif /* W25_USERFAULTFD_UART_H */
