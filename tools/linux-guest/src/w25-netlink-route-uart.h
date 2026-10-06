/* w25-netlink-route-uart.h -- the AF_NETLINK/NETLINK_ROUTE door over
 * the shared w25-proc-uart.h layer: the socket/bind/sendto/recvmsg/
 * getsockname + sched_yield + clock_gettime syscalls the
 * w25-netlink-route persona needs, the sockaddr_nl / nlmsghdr /
 * rtgenmsg / ifinfomsg / ifaddrmsg / rtmsg / rtattr / nlmsgerr /
 * ifreq / rtentry / msghdr / iovec uapi structs, and the sc6
 * register door the shared layer lacks. Kept lane-local so the
 * pinned sibling headers stay byte-identical -- the shared door
 * tops out at w25_sc5 and sendto/recvfrom each carry six
 * arguments, so this header adds w25nl_sc6 rather than growing
 * the frozen shared layer.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_socket(domain, type, protocol)               nr 41
 *   sys_sendto(fd, buf, len, flags, dst*, dlen)      nr 44
 *   sys_recvfrom(fd, buf, len, flags, src*, slen*)   nr 45
 *   sys_recvmsg(fd, msghdr*, flags)                  nr 47
 *   sys_bind(fd, sockaddr*, len)                     nr 49
 *   sys_getsockname(fd, sockaddr*, len*)             nr 51
 *   sys_sched_yield()                                nr 24
 *   sys_clock_gettime(clk, ts*)                      nr 228
 *
 * sockaddr_nl (uapi linux/netlink.h, 12 bytes): u16 nl_family
 * (AF_NETLINK = 16), u16 nl_pad, u32 nl_pid (0 = kernel picks
 * the process pid on the first bind; a nonzero value is the
 * caller's own port id), u32 nl_groups (legacy multicast mask;
 * 0 = no groups).
 *
 * nlmsghdr (16 bytes): u32 nlmsg_len (header included), u16
 * nlmsg_type, u16 nlmsg_flags, u32 nlmsg_seq, u32 nlmsg_pid.
 * nlmsgerr: s32 error (0 = ack, negative = -errno verbatim)
 * then the offending nlmsghdr verbatim.
 * rtgenmsg (1 byte): u8 rtgen_family -- the dump family
 * selector (AF_PACKET 17 for links, AF_INET 2 for addrs and
 * routes).
 * ifinfomsg (16 bytes): u8 ifi_family, u8 pad, u16 ifi_type,
 * s32 ifi_index, u32 ifi_flags, u32 ifi_change.
 * ifaddrmsg (8 bytes): u8 ifa_family, u8 ifa_prefixlen, u8
 * ifa_flags, u8 ifa_scope, u32 ifa_index.
 * rtmsg (12 bytes): u8 rtm_family, u8 rtm_dst_len, u8
 * rtm_src_len, u8 rtm_tos, u8 rtm_table, u8 rtm_protocol, u8
 * rtm_scope, u8 rtm_type, u32 rtm_flags.
 * rtattr (4 bytes): u16 rta_len, u16 rta_type; payload follows
 * RTA_ALIGN(4)-aligned.
 * msghdr (56 bytes on x86_64): ptr msg_name, u32 msg_namelen
 * (+4 pad), ptr msg_iov, u64 msg_iovlen, ptr msg_control, u64
 * msg_controllen, u32 msg_flags (+4 pad); iovec = ptr iov_base
 * + u64 iov_len (16 bytes). msg_flags is kernel-written on
 * return -- MSG_TRUNC (0x20) set when the datagram ran longer
 * than the offered iov.
 * rtentry (uapi linux/route.h): u64 rt_pad1, sockaddr rt_dst,
 * sockaddr rt_gateway, sockaddr rt_genmask, u16 rt_flags, s16
 * rt_pad2, u64 rt_pad3, ptr rt_pad4, s16 rt_metric, ptr rt_dev,
 * u64 rt_mtu, u64 rt_window, u16 rt_irtt. sockaddr = u16
 * sa_family + u8 sa_data[14] (16 bytes).
 *
 * Message/type/flag values (uapi linux/netlink.h +
 * linux/rtnetlink.h + linux/if_link.h + linux/if_addr.h):
 *   NETLINK_ROUTE 0            NLMSG_ERROR 2
 *   NLMSG_DONE 3               NLM_F_REQUEST 0x01
 *   NLM_F_DUMP (ROOT|MATCH) 0x300
 *   RTM_NEWLINK 16  RTM_GETLINK 18
 *   RTM_NEWADDR 20  RTM_GETADDR 22
 *   RTM_NEWROUTE 24 RTM_GETROUTE 26
 *   IFLA_IFNAME 3   IFLA_OPERSTATE 16
 *   IFA_ADDRESS 1   IFA_LOCAL 2   IFA_LABEL 3
 *   RTA_DST 1  RTA_OIF 4  RTA_GATEWAY 5  RTA_TABLE 11
 *   RT_TABLE_MAIN 254   RTN_UNICAST 1
 *   IF_OPER_UP 6 (linux/if.h); lo is ifindex 1 in a fresh
 *   netns.
 *
 * AF_* / SOCK_* (linux/socket.h): AF_INET 2, AF_NETLINK 16,
 * AF_PACKET 17, SOCK_RAW 3. ioctl numbers (linux/sockios.h):
 * SIOCGIFFLAGS 0x8913, SIOCSIFFLAGS 0x8914, SIOCSIFADDR 0x8916,
 * SIOCSIFNETMASK 0x891c, SIOCGIFHWADDR 0x8927, SIOCADDRT
 * 0x890b, SIOCGIFINDEX 0x8933. IFF_UP 0x1, IFF_RUNNING 0x40;
 * RTF_UP 0x1, RTF_GATEWAY 0x2.
 *
 * Errno surfaces the legs record verbatim (asm-generic/
 * errno-base.h + errno.h): -EPROTONOSUPPORT (93) a socket() on
 * a netlink protocol number beyond MAX_LINKS, -EADDRINUSE (98)
 * a second socket claiming a held nl_pid, -EINVAL (22) a
 * malformed request, -EAGAIN (11) the MSG_DONTWAIT empty-queue
 * answer.
 */
#ifndef W25_NETLINK_ROUTE_UART_H
#define W25_NETLINK_ROUTE_UART_H

#include "w25-proc-uart.h"

#define W25NL_SYS_sched_yield   24
#define W25NL_SYS_socket        41
#define W25NL_SYS_sendto        44
#define W25NL_SYS_recvfrom      45
#define W25NL_SYS_recvmsg       47
#define W25NL_SYS_bind          49
#define W25NL_SYS_getsockname   51
#define W25NL_SYS_clock_gettime 228

#define W25NL_AF_INET    2
#define W25NL_AF_INET6   10
#define W25NL_AF_NETLINK 16
#define W25NL_AF_PACKET  17
#define W25NL_SOCK_DGRAM 2
#define W25NL_SOCK_RAW   3
#define W25NL_NETLINK_ROUTE 0

#define W25NL_NLM_F_REQUEST 0x01
#define W25NL_NLM_F_DUMP    0x300

#define W25NL_NLMSG_ERROR 2
#define W25NL_NLMSG_DONE  3

#define W25NL_RTM_NEWLINK  16
#define W25NL_RTM_GETLINK  18
#define W25NL_RTM_NEWADDR  20
#define W25NL_RTM_GETADDR  22
#define W25NL_RTM_NEWROUTE 24
#define W25NL_RTM_GETROUTE 26

#define W25NL_IFLA_IFNAME    3
#define W25NL_IFLA_OPERSTATE 16

#define W25NL_IFA_ADDRESS 1
#define W25NL_IFA_LOCAL   2
#define W25NL_IFA_LABEL   3

#define W25NL_RTA_DST     1
#define W25NL_RTA_OIF     4
#define W25NL_RTA_GATEWAY 5
#define W25NL_RTA_TABLE   11

#define W25NL_RT_TABLE_MAIN  254
#define W25NL_RT_TABLE_LOCAL 255
#define W25NL_RTN_UNICAST    1
#define W25NL_IF_OPER_UP     6

#define W25NL_SIOCGIFFLAGS 0x8913
#define W25NL_SIOCSIFFLAGS 0x8914
#define W25NL_SIOCSIFADDR  0x8916
#define W25NL_SIOCSIFNETMASK 0x891c
#define W25NL_SIOCGIFHWADDR  0x8927
#define W25NL_SIOCADDRT      0x890b
#define W25NL_SIOCGIFINDEX   0x8933
#define W25NL_IFF_UP      0x0001
#define W25NL_IFF_RUNNING 0x0040
#define W25NL_RTF_UP      0x0001
#define W25NL_RTF_GATEWAY 0x0002

#define W25NL_MSG_TRUNC    0x20
#define W25NL_MSG_DONTWAIT 0x40

#define W25NL_CLOCK_MONOTONIC 1

#define W25NL_EAGAIN         11
#define W25NL_EINVAL         22
#define W25NL_EPROTONOSUPPORT 93
#define W25NL_EADDRINUSE     98

/* The six-argument door -- sendto/recvfrom carry a sockaddr
 * pointer + length beyond sc5's reach. r9 is the x86_64
 * syscall ABI's sixth register; rcx/r11 are still the
 * clobbered pair. */
static inline long w25nl_sc6(long nr, unsigned long a1,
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

struct w25nl_sockaddr_nl {
    unsigned short nl_family;
    unsigned short nl_pad;
    unsigned int nl_pid;
    unsigned int nl_groups;
};

struct w25nl_nlmsghdr {
    unsigned int nlmsg_len;
    unsigned short nlmsg_type;
    unsigned short nlmsg_flags;
    unsigned int nlmsg_seq;
    unsigned int nlmsg_pid;
};

struct w25nl_rtgenmsg {
    unsigned char rtgen_family;
};

struct w25nl_ifinfomsg {
    unsigned char ifi_family;
    unsigned char ifi_pad;
    unsigned short ifi_type;
    int ifi_index;
    unsigned int ifi_flags;
    unsigned int ifi_change;
};

struct w25nl_ifaddrmsg {
    unsigned char ifa_family;
    unsigned char ifa_prefixlen;
    unsigned char ifa_flags;
    unsigned char ifa_scope;
    unsigned int ifa_index;
};

struct w25nl_rtmsg {
    unsigned char rtm_family;
    unsigned char rtm_dst_len;
    unsigned char rtm_src_len;
    unsigned char rtm_tos;
    unsigned char rtm_table;
    unsigned char rtm_protocol;
    unsigned char rtm_scope;
    unsigned char rtm_type;
    unsigned int rtm_flags;
};

struct w25nl_rtattr {
    unsigned short rta_len;
    unsigned short rta_type;
};

struct w25nl_nlmsgerr {
    int error;
    struct w25nl_nlmsghdr msg;
};

struct w25nl_iovec {
    void *iov_base;
    unsigned long iov_len;
};

struct w25nl_msghdr {
    void *msg_name;
    unsigned int msg_namelen;
    unsigned int msg_pad;
    struct w25nl_iovec *msg_iov;
    unsigned long msg_iovlen;
    void *msg_control;
    unsigned long msg_controllen;
    unsigned int msg_flags;
    unsigned int msg_pad2;
};

/* sockaddr_in riding inside ifreq/rtentry sockaddr slots --
 * u16 sin_family, u16 sin_port (network order), u32 sin_addr
 * (network order), u8 sin_zero[8]: 16 bytes, exactly the
 * sa_data span. */
struct w25nl_sockaddr_in {
    unsigned short sin_family;
    unsigned short sin_port;
    unsigned int sin_addr;
    unsigned char sin_zero[8];
};

struct w25nl_ifreq {
    char ifr_name[16];
    union {
        unsigned short flags;
        int ifindex;
        unsigned char hwaddr[14];
        struct w25nl_sockaddr_in addr;
    } u;
};

struct w25nl_rtentry {
    unsigned long rt_pad1;
    struct w25nl_sockaddr_in rt_dst;
    struct w25nl_sockaddr_in rt_gateway;
    struct w25nl_sockaddr_in rt_genmask;
    unsigned short rt_flags;
    short rt_pad2;
    unsigned long rt_pad3;
    void *rt_pad4;
    short rt_metric;
    char *rt_dev;
    unsigned long rt_mtu;
    unsigned long rt_window;
    unsigned short rt_irtt;
};

static long w25nl_socket(int domain, int type, int proto)
{
    return w25_sc3(W25NL_SYS_socket, (unsigned long)domain,
                   (unsigned long)type, (unsigned long)proto);
}

static long w25nl_bind(int fd, const struct w25nl_sockaddr_nl *a)
{
    return w25_sc3(W25NL_SYS_bind, (unsigned long)fd,
                   (unsigned long)a, sizeof(*a));
}

static long w25nl_getsockname(int fd, struct w25nl_sockaddr_nl *a,
                              unsigned int *len)
{
    return w25_sc3(W25NL_SYS_getsockname, (unsigned long)fd,
                   (unsigned long)a, (unsigned long)len);
}

static long w25nl_sendto(int fd, const void *buf, unsigned long n,
                         const struct w25nl_sockaddr_nl *a)
{
    if (a)
        return w25nl_sc6(W25NL_SYS_sendto, (unsigned long)fd,
                         (unsigned long)buf, n, 0,
                         (unsigned long)a, sizeof(*a));
    return w25nl_sc6(W25NL_SYS_sendto, (unsigned long)fd,
                     (unsigned long)buf, n, 0, 0, 0);
}

static long w25nl_recvfrom(int fd, void *buf, unsigned long n)
{
    return w25nl_sc6(W25NL_SYS_recvfrom, (unsigned long)fd,
                     (unsigned long)buf, n, W25NL_MSG_DONTWAIT,
                     0, 0);
}

static long w25nl_recvmsg(int fd, struct w25nl_msghdr *mh)
{
    return w25_sc3(W25NL_SYS_recvmsg, (unsigned long)fd,
                   (unsigned long)mh, W25NL_MSG_DONTWAIT);
}

static long w25nl_sched_yield(void)
{
    return w25_sc0(W25NL_SYS_sched_yield);
}

static long w25nl_clock_mono(struct w25_timespec *ts)
{
    return w25_sc2(W25NL_SYS_clock_gettime, W25NL_CLOCK_MONOTONIC,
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
static long long w25nl_mono_ms(void)
{
    struct w25_timespec ts;
    w25nl_clock_mono(&ts);
    return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

static void w25nl_spin_step(void)
{
    long long q = w25nl_mono_ms() + 4;
    while (w25nl_mono_ms() < q)
        ;
    w25nl_sched_yield();
}

#endif /* W25_NETLINK_ROUTE_UART_H */
