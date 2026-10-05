/* w25-ipv6-uart.h -- the AF_INET6 socket door over the shared
 * w25-proc-uart.h layer: the socket/bind/listen/connect/accept/
 * sendto/recvfrom/getsockname/getpeername/shutdown + poll +
 * clock_gettime + sched_yield syscalls the w25-ipv6 persona
 * needs, the sockaddr_in6 / ifreq uapi structs, and the sc6
 * register door the shared layer lacks. Kept lane-local so the
 * pinned sibling headers stay byte-identical -- the shared
 * door tops out at w25_sc5 and sendto/recvfrom each carry six
 * arguments, so this header adds w25v6_sc6 rather than growing
 * the frozen shared layer.
 *
 * x86_64 syscall numbers used here (present on the guest
 * kernel's committed bzImage -- __x64_sys_socket /
 * __x64_sys_connect / __x64_sys_accept / __x64_sys_sendto /
 * __x64_sys_recvfrom / __x64_sys_bind / __x64_sys_listen /
 * __x64_sys_getsockname / __x64_sys_getpeername /
 * __x64_sys_shutdown / __x64_sys_poll / __x64_sys_sched_yield /
 * __x64_sys_clock_gettime):
 *   sys_socket(domain, type, protocol)               nr 41
 *   sys_connect(fd, sockaddr*, len)                  nr 42
 *   sys_accept(fd, sockaddr*, len*)                  nr 43
 *   sys_sendto(fd, buf, len, flags, dst*, dlen)      nr 44
 *   sys_recvfrom(fd, buf, len, flags, src*, slen*)   nr 45
 *   sys_shutdown(fd, how)                            nr 48
 *   sys_bind(fd, sockaddr*, len)                     nr 49
 *   sys_listen(fd, backlog)                          nr 50
 *   sys_getsockname(fd, sockaddr*, len*)             nr 51
 *   sys_getpeername(fd, sockaddr*, len*)             nr 52
 *   sys_poll(pollfd*, nfds, timeout_ms)              nr  7
 *   sys_sched_yield()                                nr 24
 *   sys_clock_gettime(clk, ts*)                      nr 228
 *
 * sockaddr_in6 (uapi linux/in6.h, 28 bytes): u16 sin6_family
 * (AF_INET6 = 10), __be16 sin6_port, __be32 sin6_flowinfo,
 * 16-byte sin6_addr, u32 sin6_scope_id (HOST order -- the
 * egress ifindex a link-local destination names, unlike the
 * network-order fields around it).
 *
 * struct ifreq (uapi linux/if.h, 40 bytes): char[16] ifr_name
 * then a union arm -- u16 ifr_flags for the SIOCGIFFLAGS/
 * SIOCSIFFLAGS leg, u8 ifr_hwaddr[14] for SIOCGIFHWADDR, s32
 * ifr_ifindex for SIOCGIFINDEX.
 *
 * Ioctl numbers (uapi linux/sockios.h): SIOCGIFINDEX 0x8933,
 * SIOCGIFFLAGS 0x8913, SIOCSIFFLAGS 0x8914, SIOCGIFHWADDR
 * 0x8927. IFF_UP 0x1, IFF_RUNNING 0x40.
 *
 * Socket-domain constants (uapi linux/socket.h + in6.h):
 * AF_INET6 10, SOCK_STREAM 1, SOCK_DGRAM 2, SHUT_WR 1,
 * SHUT_RDWR 2. POLLIN 0x1, POLLOUT 0x4, POLLERR 0x8,
 * POLLHUP 0x10. CLOCK_MONOTONIC 1.
 *
 * Errno surfaces the legs record verbatim: -ENETUNREACH (101)
 * a connect whose fib6 lookup finds no route (the unreachable
 * site-local bound), -EADDRNOTAVAIL (99) a bind to an address
 * no local interface holds (the unassigned-address bound),
 * -EADDRINUSE (98) a second bind on a held tuple, -EINVAL (22)
 * a link-local bind/connect that omits sin6_scope_id,
 * -EAGAIN (11) the nonblocking empty-poll answer.
 */
#ifndef W25_IPV6_UART_H
#define W25_IPV6_UART_H

#include "w25-proc-uart.h"

#define W25V6_SYS_poll          7
#define W25V6_SYS_sched_yield   24
#define W25V6_SYS_socket        41
#define W25V6_SYS_connect       42
#define W25V6_SYS_accept        43
#define W25V6_SYS_sendto        44
#define W25V6_SYS_recvfrom      45
#define W25V6_SYS_shutdown      48
#define W25V6_SYS_bind          49
#define W25V6_SYS_listen        50
#define W25V6_SYS_getsockname   51
#define W25V6_SYS_getpeername   52
#define W25V6_SYS_clock_gettime 228

#define W25V6_AF_INET6    10
#define W25V6_SOCK_STREAM 1
#define W25V6_SOCK_DGRAM  2
#define W25V6_SHUT_WR     1
#define W25V6_SHUT_RDWR   2

#define W25V6_POLLIN  0x0001
#define W25V6_POLLOUT 0x0004
#define W25V6_POLLERR 0x0008
#define W25V6_POLLHUP 0x0010

#define W25V6_CLOCK_MONOTONIC 1

#define W25V6_SIOCGIFFLAGS 0x8913
#define W25V6_SIOCSIFFLAGS 0x8914
#define W25V6_SIOCGIFHWADDR 0x8927
#define W25V6_SIOCGIFINDEX  0x8933
#define W25V6_IFF_UP      0x0001
#define W25V6_IFF_RUNNING 0x0040

#define W25V6_EAGAIN        11
#define W25V6_EINVAL        22
#define W25V6_EADDRINUSE    98
#define W25V6_EADDRNOTAVAIL 99
#define W25V6_ENETUNREACH   101
#define W25V6_ECONNREFUSED  111
#define W25V6_EINPROGRESS   115

/* The six-argument door -- sendto/recvfrom carry a sockaddr
 * pointer + length beyond sc5's reach. r9 is the x86_64
 * syscall ABI's sixth register; rcx/r11 are still the
 * clobbered pair. */
static inline long w25v6_sc6(long nr, unsigned long a1,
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

struct w25v6_sockaddr_in6 {
    unsigned short sin6_family;
    unsigned short sin6_port;
    unsigned int sin6_flowinfo;
    unsigned char sin6_addr[16];
    unsigned int sin6_scope_id;
};

struct w25v6_ifreq {
    char ifr_name[16];
    union {
        unsigned short flags;
        int ifindex;
        unsigned char hwaddr[14];
    } u;
};

struct w25v6_pollfd {
    int fd;
    short events;
    short revents;
};

/* ::1 and in6addr_any as compile-time literals -- the persona
 * binds/ connects these verbatim; every other v6 literal is
 * built field-wise where it is used. */
static void w25v6_addr_loopback(unsigned char a[16])
{
    int i;
    for (i = 0; i < 16; i++)
        a[i] = 0;
    a[15] = 1;
}

static void w25v6_addr_any(unsigned char a[16])
{
    int i;
    for (i = 0; i < 16; i++)
        a[i] = 0;
}

/* fe80::2 -- the wire's synthesized link-local peer (the leg's
 * W25V6_PEER). */
static void w25v6_addr_peer(unsigned char a[16])
{
    int i;
    for (i = 0; i < 16; i++)
        a[i] = 0;
    a[0] = 0xfe;
    a[1] = 0x80;
    a[15] = 2;
}

/* 2001:db8::5 -- the never-assigned documentation address the
 * EADDRNOTAVAIL bound binds. */
static void w25v6_addr_unassigned(unsigned char a[16])
{
    int i;
    for (i = 0; i < 16; i++)
        a[i] = 0;
    a[0] = 0x20;
    a[1] = 0x01;
    a[2] = 0x0d;
    a[3] = 0xb8;
    a[15] = 5;
}

/* fec0::dead:1 -- the unreachable site-local address the
 * ENETUNREACH bound dials (fec0:0000:0000:0000:0000:0000:
 * dead:0001): with no router on the wire the guest's fib6
 * lookup refuses synchronously. */
static void w25v6_addr_sitelocal(unsigned char a[16])
{
    int i;
    for (i = 0; i < 16; i++)
        a[i] = 0;
    a[0] = 0xfe;
    a[1] = 0xc0;
    a[12] = 0xde;
    a[13] = 0xad;
    a[15] = 1;
}

static unsigned short w25v6_htons(unsigned short v)
{
    return (unsigned short)((v >> 8) | (v << 8));
}

static unsigned short w25v6_ntohs(unsigned short v)
{
    return w25v6_htons(v);
}

static long w25v6_socket(int type)
{
    return w25_sc3(W25V6_SYS_socket, W25V6_AF_INET6,
                   (unsigned long)type, 0);
}

static long w25v6_bind(int fd, const struct w25v6_sockaddr_in6 *a)
{
    return w25_sc3(W25V6_SYS_bind, (unsigned long)fd,
                   (unsigned long)a, sizeof(*a));
}

static long w25v6_listen(int fd, int backlog)
{
    return w25_sc2(W25V6_SYS_listen, (unsigned long)fd,
                   (unsigned long)backlog);
}

static long w25v6_accept(int fd, struct w25v6_sockaddr_in6 *a,
                         unsigned int *len)
{
    return w25_sc3(W25V6_SYS_accept, (unsigned long)fd,
                   (unsigned long)a, (unsigned long)len);
}

static long w25v6_connect(int fd, const struct w25v6_sockaddr_in6 *a)
{
    return w25_sc3(W25V6_SYS_connect, (unsigned long)fd,
                   (unsigned long)a, sizeof(*a));
}

static long w25v6_getsockname(int fd, struct w25v6_sockaddr_in6 *a,
                              unsigned int *len)
{
    return w25_sc3(W25V6_SYS_getsockname, (unsigned long)fd,
                   (unsigned long)a, (unsigned long)len);
}

static long w25v6_getpeername(int fd, struct w25v6_sockaddr_in6 *a,
                              unsigned int *len)
{
    return w25_sc3(W25V6_SYS_getpeername, (unsigned long)fd,
                   (unsigned long)a, (unsigned long)len);
}

static long w25v6_sendto(int fd, const void *buf, unsigned long n,
                         const struct w25v6_sockaddr_in6 *a)
{
    if (a)
        return w25v6_sc6(W25V6_SYS_sendto, (unsigned long)fd,
                         (unsigned long)buf, n, 0,
                         (unsigned long)a, sizeof(*a));
    return w25v6_sc6(W25V6_SYS_sendto, (unsigned long)fd,
                     (unsigned long)buf, n, 0, 0, 0);
}

static long w25v6_recvfrom(int fd, void *buf, unsigned long n,
                           struct w25v6_sockaddr_in6 *a,
                           unsigned int *len)
{
    if (a)
        return w25v6_sc6(W25V6_SYS_recvfrom, (unsigned long)fd,
                         (unsigned long)buf, n, 0,
                         (unsigned long)a, (unsigned long)len);
    return w25v6_sc6(W25V6_SYS_recvfrom, (unsigned long)fd,
                     (unsigned long)buf, n, 0, 0, 0);
}

static long w25v6_shutdown(int fd, int how)
{
    return w25_sc2(W25V6_SYS_shutdown, (unsigned long)fd,
                   (unsigned long)how);
}

static long w25v6_poll_one(int fd, short events, int timeout_ms)
{
    struct w25v6_pollfd p;
    p.fd = fd;
    p.events = events;
    p.revents = 0;
    return w25_sc3(W25V6_SYS_poll, (unsigned long)&p, 1,
                   (unsigned long)timeout_ms);
}

static long w25v6_sched_yield(void)
{
    return w25_sc0(W25V6_SYS_sched_yield);
}

static long w25v6_clock_mono(struct w25_timespec *ts)
{
    return w25_sc2(W25V6_SYS_clock_gettime, W25V6_CLOCK_MONOTONIC,
                   (unsigned long)ts);
}

/* The nested guest has no working periodic tick under the
 * carrier (the w25-dns comment is authoritative: no LAPIC MMIO
 * model -> the TSC-deadline vector lands spurious, and any
 * kernel blocking wait parks the caller), so every timed wait
 * here is a yield-spin: CLOCK_MONOTONIC reads the TSC through
 * the syscall door (it advances with no tick at all) and each
 * sched_yield hands the CPU to the probe/driver kworkers
 * between checks. Guest-ms race wall-ms ~6000x on this carrier
 * -- all ms= budgets below are generous worst-case windows. */
static long long w25v6_mono_ms(void)
{
    struct w25_timespec ts;
    w25v6_clock_mono(&ts);
    return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

static void w25v6_spin_step(void)
{
    long long q = w25v6_mono_ms() + 4;
    while (w25v6_mono_ms() < q)
        ;
    w25v6_sched_yield();
}

/* A recvfrom that never blocks in the kernel: O_NONBLOCK-style
 * reissues between yield steps (the persona never sets
 * O_NONBLOCK -- recvfrom on an empty socket answers -EAGAIN
 * only when MSG_DONTWAIT lands in flags, so the flag carries
 * it: MSG_DONTWAIT 0x40). Returns the last recvfrom result
 * (>=0 bytes, -errno on a real error) or -2 on deadline. */
#define W25V6_MSG_DONTWAIT 0x40
static long w25v6_recv_wait(int fd, void *buf, unsigned long n,
                            struct w25v6_sockaddr_in6 *a,
                            unsigned int *len, long long ms)
{
    long long end = w25v6_mono_ms() + ms;
    for (;;) {
        long rc;
        if (a)
            rc = w25v6_sc6(W25V6_SYS_recvfrom, (unsigned long)fd,
                           (unsigned long)buf, n,
                           W25V6_MSG_DONTWAIT, (unsigned long)a,
                           (unsigned long)len);
        else
            rc = w25v6_sc6(W25V6_SYS_recvfrom, (unsigned long)fd,
                           (unsigned long)buf, n,
                           W25V6_MSG_DONTWAIT, 0, 0);
        if (rc >= 0)
            return rc;
        if (rc != -W25V6_EAGAIN)
            return rc;
        if (w25v6_mono_ms() >= end)
            return -2;
        w25v6_spin_step();
    }
}

/* Same yield-spin wrapper for a plain connected-socket read()
 * (nr 0 has no flags arg, so the door is the recvfrom above
 * with a NULL peer -- a NULL src sockaddr on a stream socket
 * is a legal recvfrom). Kept for the stream leg's bounded
 * reply wait. */
static long w25v6_read_wait(int fd, void *buf, unsigned long n,
                            long long ms)
{
    return w25v6_recv_wait(fd, buf, n, (void *)0, (void *)0, ms);
}

#endif /* W25_IPV6_UART_H */
