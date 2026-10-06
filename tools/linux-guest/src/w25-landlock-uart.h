/* w25-landlock-uart.h -- the Landlock door over the shared
 * w25-proc-uart.h layer: landlock_create_ruleset /
 * landlock_add_rule / landlock_restrict_self plus the prctl
 * PR_SET_NO_NEW_PRIVS prerequisite and the setuid used to drop
 * privileges for the -EPERM refusal bound. Kept lane-local so
 * the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here (verified against
 * arch/x86/entry/syscalls/syscall_64.tbl -- the generic table
 * keeps the same numbers at these slots):
 *   sys_prctl(option, arg2, arg3, arg4, arg5)          nr 157
 *   sys_setuid(uid)                                  nr 105
 *   sys_landlock_create_ruleset(attr, size, flags)   nr 444
 *   sys_landlock_add_rule(rfd, type, attr, flags)    nr 445
 *   sys_landlock_restrict_self(rfd, flags)           nr 446
 * (fork 57 / pipe 22 / wait4 61 / open 2 / read 0 / write 1 /
 * pause 34 / getpid 39 / exit_group 231 ride the shared
 * header.)
 *
 * landlock_create_ruleset(attr, size, flags): flags
 * LANDLOCK_CREATE_RULESET_VERSION (1) is the ABI probe --
 * attr/size ignored, returns the kernel's highest supported
 * ABI (>=1) verbatim. flags 0 mints the ruleset fd; attr is
 * struct landlock_ruleset_attr { __u64 handled_access_fs;
 * __u64 handled_access_net; __u64 scoped } -- this persona
 * passes size 8 (the ABI-1 head field), the kernel zero-fills
 * the rest; size 0 or a size under offsetofend(handled_-
 * access_fs)=8 and nonzero flags all answer -EINVAL. The fs
 * mask is ABI-capped: ABI 1 knows bits 0..11 (0xfff), ABI 2
 * adds REFER (0x1fff), ABI 3 adds TRUNCATE (0x3fff); bits the
 * ABI does not know answer -EINVAL. A kernel built without
 * CONFIG_SECURITY_LANDLOCK answers -ENOSYS at the door.
 *
 * landlock_add_rule(rfd, LANDLOCK_RULE_PATH_BENEATH=1,
 * attr, 0): attr is struct landlock_path_beneath_attr
 * { __u64 allowed_access; __s32 parent_fd } padded to 16
 * bytes; parent_fd must be an O_PATH descriptor on the grant
 * root; allowed_access must sit inside the ruleset's handled
 * mask (a superset answers -EINVAL); flags must be 0; an
 * unknown rule type answers -EINVAL.
 *
 * landlock_restrict_self(rfd, 0): enforces the ruleset on the
 * caller -- requires no_new_privs OR CAP_SYS_ADMIN in the
 * caller's userns (an unprivileged caller without no_new_privs
 * answers -EPERM; /init rides as root so the bound needs a
 * setuid'd child to observe it). On success the ruleset's
 * handled fs rights are denied outside every granted
 * PATH_BENEATH subtree -- an open(2) outside answers -EACCES
 * verbatim.
 *
 * prctl(PR_SET_NO_NEW_PRIVS=38, 1, 0, 0, 0): the one-way
 * privilege gate; rc 0. setuid(65534) from root drops every
 * capability -- the -EPERM refusal bound's shape.
 */
#ifndef W25_LANDLOCK_UART_H
#define W25_LANDLOCK_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_prctl                  157
#define W25_SYS_setuid                 105
#define W25_SYS_landlock_create_ruleset 444
#define W25_SYS_landlock_add_rule       445
#define W25_SYS_landlock_restrict_self  446

#define W25_PR_SET_NO_NEW_PRIVS 38

#define W25_LL_CREATE_VERSION 1
#define W25_LL_RULE_PATH_BENEATH 1

/* Landlock fs access bits: ABI1 carries rights through
 * MAKE_SYM (bits 0-12 -> 0x1fff); ABI2 adds REFER (bit 13 ->
 * 0x3fff); ABI3 adds TRUNCATE (bit 14 -> 0x7fff); ABI4 adds
 * IOCTL_DEV (bit 15 -> 0xffff). */
#define W25_LL_FS_EXECUTE    0x0001
#define W25_LL_FS_READ_FILE  0x0002
#define W25_LL_FS_READ_DIR   0x0004
#define W25_LL_FS_MASK_ABI1  0x1fff
#define W25_LL_FS_MASK_ABI2  0x3fff
#define W25_LL_FS_MASK_ABI3  0x7fff
#define W25_LL_FS_MASK_ABI4  0xffff

#define W25_O_PATH 010000000 /* octal; 0x200000 == O_PATH */

#define W25_EPERM      1
#define W25_EACCES    13
#define W25_EINVAL    22
#define W25_ENOSYS    38
#define W25_EOPNOTSUPP 95

/* struct landlock_ruleset_attr -- size 8 passed (the ABI-1
 * head field; the kernel zero-fills handled_access_net and
 * scoped). */
struct w25_ll_ruleset_attr {
    unsigned long long handled_access_fs;
    unsigned long long handled_access_net;
    unsigned long long scoped;
};

/* struct landlock_path_beneath_attr -- 16 bytes verbatim. */
struct w25_ll_path_beneath_attr {
    unsigned long long allowed_access;
    int parent_fd;
    int _pad;
};

static long w25_prctl(long option, unsigned long a2,
                      unsigned long a3, unsigned long a4,
                      unsigned long a5)
{
    return w25_sc5(W25_SYS_prctl, (unsigned long)option, a2, a3,
                   a4, a5);
}

static long w25_setuid(long uid)
{
    return w25_sc1(W25_SYS_setuid, (unsigned long)uid);
}

static long w25_ll_create_ruleset(const void *attr,
                                  unsigned long size, long flags)
{
    return w25_sc3(W25_SYS_landlock_create_ruleset,
                   (unsigned long)attr, size, (unsigned long)flags);
}

static long w25_ll_add_rule(int rfd, long rule_type,
                            const void *attr, long flags)
{
    return w25_sc4(W25_SYS_landlock_add_rule, (unsigned long)rfd,
                   (unsigned long)rule_type, (unsigned long)attr,
                   (unsigned long)flags);
}

static long w25_ll_restrict_self(int rfd, long flags)
{
    return w25_sc2(W25_SYS_landlock_restrict_self,
                   (unsigned long)rfd, (unsigned long)flags);
}

#endif /* W25_LANDLOCK_UART_H */
