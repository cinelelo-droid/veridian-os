/* w25-unshare-uart.h -- the Linux namespace door over the
 * shared w25-proc-uart.h layer: the uname (for the hostname
 * read-back), readlink, sethostname, unshare, setns, and
 * setuid syscalls the w25-unshare persona needs plus the
 * CLONE_NEW* flag values the wire reports verbatim. Kept
 * lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here (verified against the
 * committed bzImage's kallsyms: __x64_sys_readlink,
 * __x64_sys_newuname, __x64_sys_sethostname,
 * __x64_sys_unshare, and __x64_sys_setns are all present in
 * the guest kernel):
 *   sys_newuname(buf)                            nr  63
 *   sys_readlink(path, buf, bufsiz)              nr  89
 *   sys_setuid(uid)                              nr 105
 *   sys_sethostname(name, len)                   nr 170
 *   sys_unshare(flags)                           nr 272
 *   sys_setns(fd, nstype)                        nr 308
 *
 * NOTE on gethostname: x86_64 HAS NO gethostname syscall --
 * nr 171 is sys_setdomainname, not a reader (a -nostdlib
 * persona that calls 171 to "read" the hostname SETS the
 * domainname to its buffer's bytes instead -- caught on the
 * host smoke pass). gethostname is a libc wrapper over
 * uname(); this header implements it the same way: uname()
 * fills struct utsname and nodename (the hostname) is copied
 * out of field [1].
 *
 * Clone flag bits (uapi linux/sched.h) the ns legs consume:
 *   CLONE_FS        0x00000200   -- fs_struct share flag
 *   CLONE_THREAD    0x00010000   -- same-thread-group flag
 *                                   (historically THE
 *                                   invalid-combo flag for
 *                                   unshare: older kernels
 *                                   refused ns|THREAD pairs
 *                                   -EINVAL, but newer
 *                                   kernels relaxed the
 *                                   gate -- THREAD|NEWPID
 *                                   answers 0 under caps on
 *                                   the 6.x host kernel, so
 *                                   THREAD is NOT the
 *                                   version-invariant
 *                                   refusal the inv leg
 *                                   needs)
 *   CLONE_PARENT    0x00008000   -- clone()'s no-new-thread
 *                                   flag; it sits OUTSIDE
 *                                   the unshare flag mask
 *                                   entirely, so any unshare
 *                                   call carrying it fails
 *                                   check_unshare_flags'
 *                                   ~known-mask test -EINVAL
 *                                   on every kernel version
 *                                   and under any capability
 *                                   set -- the inv leg's
 *                                   invalid flag combo
 *   CLONE_NEWNS     0x00020000   -- mount namespace (the
 *                                   FIRST namespace class;
 *                                   needs CAP_SYS_ADMIN plus
 *                                   CAP_SYS_CHROOT)
 *   CLONE_NEWCGROUP 0x02000000   -- cgroup namespace
 *   CLONE_NEWUTS    0x04000000   -- UTS namespace (hostname)
 *   CLONE_NEWIPC    0x08000000   -- SysV IPC namespace
 *   CLONE_NEWUSER   0x10000000   -- user namespace -- the ONE
 *                                   class creation is
 *                                   unprivileged by design
 *                                   (userns exists so an
 *                                   unprivileged caller can
 *                                   build a container root)
 *   CLONE_NEWPID    0x20000000   -- pid namespace for the
 *                                   caller's CHILDREN (the
 *                                   caller itself never
 *                                   moves); needs
 *                                   CAP_SYS_ADMIN over the
 *                                   parent pid ns's user ns
 *   CLONE_NEWNET    0x40000000   -- network namespace;
 *                                   needs CAP_SYS_ADMIN
 *
 * The capability contract the bound legs ride
 * (kernel/nsproxy.c create_new_namespaces +
 * kernel/user_namespace.c unshare_userns): every namespace
 * class except USER requires CAP_SYS_ADMIN in the caller's
 * user namespace -- after setuid(65534) the child holds no
 * caps in init_user_ns, so NEWPID and NEWNET answer -EPERM
 * verbatim. NEWUSER alone succeeds even unprivileged -- the
 * designed-open door (verified rc=0). The combined
 * NEWUSER|NEWPID|NEWNET triple is ORDER-SENSITIVE: attempted
 * first it is the canonical `unshare -Urn` container path
 * (the userns arm supplies the creds the rest need) and can
 * answer 0; attempted after the child already sits in its
 * userns with uid 65534 unmapped it refuses -EPERM
 * (verified). The legs record whichever answer the kernel
 * truly gives.
 *
 * Errno surfaces the legs record verbatim: -EPERM (1) on the
 * capability-bound ns creations, -EINVAL (22) on the invalid
 * flag combo.
 */
#ifndef W25_UNSHARE_UART_H
#define W25_UNSHARE_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_uname        63
#define W25_SYS_readlink     89
#define W25_SYS_setuid      105
#define W25_SYS_sethostname 170
#define W25_SYS_unshare     272
#define W25_SYS_setns       308

#define W25_CLONE_FS        0x00000200UL
#define W25_CLONE_PARENT    0x00008000UL
#define W25_CLONE_THREAD    0x00010000UL
#define W25_CLONE_NEWNS     0x00020000UL
#define W25_CLONE_NEWUTS    0x04000000UL
#define W25_CLONE_NEWIPC    0x08000000UL
#define W25_CLONE_NEWUSER   0x10000000UL
#define W25_CLONE_NEWPID    0x20000000UL
#define W25_CLONE_NEWNET    0x40000000UL

#define W25_EPERM   1
#define W25_EINVAL 22

static long w25_readlink(const char *path, char *buf,
                         unsigned long bufsiz)
{
    return w25_sc3(W25_SYS_readlink, (unsigned long)path,
                   (unsigned long)buf, bufsiz);
}

static long w25_setuid(long uid)
{
    return w25_sc1(W25_SYS_setuid, (unsigned long)uid);
}

/* struct utsname as the kernel fills it: six 65-byte fields
 * -- sysname, nodename, release, version, machine,
 * domainname. nodename IS the hostname. */
struct w25_utsname {
    char sysname[65];
    char nodename[65];
    char release[65];
    char version[65];
    char machine[65];
    char domainname[65];
};

static long w25_uname(struct w25_utsname *u)
{
    return w25_sc1(W25_SYS_uname, (unsigned long)u);
}

static long w25_sethostname(const char *name, unsigned long len)
{
    return w25_sc2(W25_SYS_sethostname, (unsigned long)name,
                   len);
}

/* gethostname via uname -- see the header comment: x86_64
 * has no gethostname nr, and calling 171 would SET the
 * domainname. Returns 0 with the NUL-terminated hostname in
 * name (truncated to len-1), <0 on uname failure. */
static long w25_gethostname(char *name, unsigned long len)
{
    struct w25_utsname u;
    unsigned long i;
    long rc;

    if (len == 0)
        return -W25_EINVAL;
    rc = w25_uname(&u);
    if (rc < 0)
        return rc;
    i = 0;
    while (i < len - 1 && u.nodename[i]) {
        name[i] = u.nodename[i];
        i++;
    }
    name[i] = 0;
    return 0;
}

static long w25_unshare(unsigned long flags)
{
    return w25_sc1(W25_SYS_unshare, flags);
}

static long w25_setns(int fd, unsigned long nstype)
{
    return w25_sc2(W25_SYS_setns, (unsigned long)fd, nstype);
}

#endif /* W25_UNSHARE_UART_H */
