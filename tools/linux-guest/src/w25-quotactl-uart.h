/* w25-quotactl-uart.h -- the quotactl(2)/quotactl_fd(2) door
 * over the shared w25-proc-uart.h layer (via the w25-pt-uart.h
 * pt-door mid-layer for the w25_scN wrappers). Both nrs land in
 * the same do_quotactl dispatch; the fd door skips the
 * block-device lookup entirely. Kept lane-local so the pinned
 * sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_quotactl(cmd, special, id, addr)            nr 179
 *   sys_quotactl_fd(fd, cmd, id, addr)              nr 443
 *   sys_setgroups(gidsetsize, list)                 nr 116
 *   sys_setuid(uid)                                 nr 105
 *   sys_umount2(target, flags)                      nr 166
 *
 * The wire contract (uapi/linux/quota.h + fs/quota/quota.c,
 * 6.8.0-1061-aws host-probed under a -nostdlib probe BEFORE
 * the guest run -- see kernel/logs/w25-quotactl/
 * host-probe.log):
 *   cmd splits into cmds = cmd >> 8 (the Q_* / Q_X*
 *   subcommand half)
 *   and type = cmd & 0xff (0=usr, 1=grp, 2=prj).
 *   type >= MAXQUOTAS(3) refuses -EINVAL BEFORE the special
 *   resolution. special NULL is legal only for Q_SYNC (sync-all
 *   over every quota-enabled sb -> 0); any other cmd + NULL ->
 *   -ENODEV. Otherwise quotactl_block resolves special:
 *   missing path -> -ENOENT, non-blockdev -> -ENOTBLK, bad ptr
 *   -> -EFAULT, blockdev with no mounted sb -> -ENODEV. Only
 *   then does do_quotactl run: !s_qcop -> -ENOSYS, type not in
 *   s_quota_types -> -EINVAL, the permission gate (GETFMT/
 *   SYNC/GETINFO/XGETQSTATV/XQUOTASYNC free, GETQUOTA free for
 *   the caller's own usr id / in-group grp id, everything else
 *   CAP_SYS_ADMIN -> -EPERM), then the per-cmd dispatch.
 *
 * Quota-on plumbing this lane measures end-to-end: the persona
 * mounts the packed disk.img's partition-1 ext4 with
 * usrquota,grpquota (sets test_opt QUOTA, the gate
 * ext4_quota_on checks first), writes a byte-exact vfsv1
 * (QFMT_VFS_V1) aquota.user/aquota.group image the persona
 * emits itself (the format's zeroed-user file is 6144
 * deterministic bytes -- 13 nonzero u32s, verbatim from a
 * real quotacheck output; no host-side quota tooling is
 * needed at pack time), then Q_QUOTAON carries id=QFMT_VFS_V1
 * (4) and addr=the file path INSIDE the mount (ext4_quota_on
 * refuses -EXDEV off-sb). The dquot core + qfmt_v2 driver are
 * the buildroot fragment's CONFIG_QUOTA=y/CONFIG_QFMT_V2=y
 * carry; on this host the qfmt module is absent so quota_on
 * itself is guest-only evidence (host logged -ESRCH).
 *
 * US-ASCII only.
 */
#ifndef W25_QUOTACTL_UART_H
#define W25_QUOTACTL_UART_H

#include "w25-pt-uart.h"

#define W25QC_SYS_quotactl    179
#define W25QC_SYS_quotactl_fd 443
#define W25QC_SYS_setgroups   116
#define W25QC_SYS_setuid      105
#define W25QC_SYS_umount2     166

/* errno magnitudes the refusal doors match on (rc's ride the
 * negative-return convention: -EPERM/-ENODEV/-EINVAL/-ENOENT/
 * -ENOTBLK/-EFAULT/-ESRCH/-ENOSYS/-EBADF print as
 * -1/-19/-22/-2/-15/-14/-3/-38/-9). */
#define W25QC_EPERM    1
#define W25QC_ENOENT   2
#define W25QC_ESRCH    3
#define W25QC_EBADF    9
#define W25QC_EFAULT   14
#define W25QC_ENOTBLK  15
#define W25QC_EBUSY    16
#define W25QC_ENODEV   19
#define W25QC_EINVAL   22
#define W25QC_ENOSYS   38

/* uapi/linux/quota.h: the wire cmd word is
 * (subcommand << 8) | type. */
#define W25QC_SUBCMDSHIFT 8
#define W25QC_SUBCMDMASK  0x00ff
#define W25QC_CMD(c, t) \
    ((((unsigned long)(c)) << W25QC_SUBCMDSHIFT) | \
     ((unsigned long)(t) & W25QC_SUBCMDMASK))

#define W25QC_USRQUOTA 0
#define W25QC_GRPQUOTA 1
#define W25QC_PRJQUOTA 2
#define W25QC_MAXQUOTAS 3

#define W25QC_Q_SYNC         0x800001
#define W25QC_Q_QUOTAON      0x800002
#define W25QC_Q_QUOTAOFF     0x800003
#define W25QC_Q_GETFMT       0x800004
#define W25QC_Q_GETINFO      0x800005
#define W25QC_Q_SETINFO      0x800006
#define W25QC_Q_GETQUOTA     0x800007
#define W25QC_Q_SETQUOTA     0x800008
#define W25QC_Q_GETNEXTQUOTA 0x800009

/* uapi/linux/dqblk_xfs.h: the X command family encodes
 * XQM_CMD(x) = ('X' << 8) + x into the SAME subcommand slot --
 * quotactl dispatches on the cmds half regardless of family. */
#define W25QC_XQM_CMD(x)     (('X' << 8) + (x))
#define W25QC_Q_XQUOTAON     W25QC_XQM_CMD(1)
#define W25QC_Q_XQUOTAOFF    W25QC_XQM_CMD(2)
#define W25QC_Q_XGETQUOTA    W25QC_XQM_CMD(3)
#define W25QC_Q_XSETQLIM     W25QC_XQM_CMD(4)
#define W25QC_Q_XGETQSTAT    W25QC_XQM_CMD(5)
#define W25QC_Q_XQUOTARM     W25QC_XQM_CMD(6)
#define W25QC_Q_XQUOTASYNC   W25QC_XQM_CMD(7)
#define W25QC_Q_XGETQSTATV   W25QC_XQM_CMD(8)
#define W25QC_Q_XGETNEXTQUOTA W25QC_XQM_CMD(9)

#define W25QC_FS_USER_QUOTA  (1 << 0)
#define W25QC_FS_PROJ_QUOTA  (1 << 1)
#define W25QC_FS_GROUP_QUOTA (1 << 2)
#define W25QC_FS_QSTATV_VERSION1 1

/* Quota format ids (uapi/linux/quota.h): the Q_QUOTAON `id`
 * argument carries the format the named file holds. */
#define W25QC_QFMT_VFS_V0 2
#define W25QC_QFMT_VFS_V1 4

/* QIF_* bits: which if_dqblk fields a Q_SETQUOTA honors. */
#define W25QC_QIF_BLIMITS (1 << 0)
#define W25QC_QIF_ALL     0x3f

/* IIF_* bits: which if_dqinfo fields a Q_SETINFO honors. */
#define W25QC_IIF_BGRACE 1

/* uapi/linux/quota.h wire structs -- field-exact. */
struct w25qc_dqblk {
    unsigned long long dqb_bhardlimit;
    unsigned long long dqb_bsoftlimit;
    unsigned long long dqb_curspace;
    unsigned long long dqb_ihardlimit;
    unsigned long long dqb_isoftlimit;
    unsigned long long dqb_curinodes;
    unsigned long long dqb_btime;
    unsigned long long dqb_itime;
    unsigned int dqb_valid;
};

struct w25qc_nextdqblk {
    unsigned long long dqb_bhardlimit;
    unsigned long long dqb_bsoftlimit;
    unsigned long long dqb_curspace;
    unsigned long long dqb_ihardlimit;
    unsigned long long dqb_isoftlimit;
    unsigned long long dqb_curinodes;
    unsigned long long dqb_btime;
    unsigned long long dqb_itime;
    unsigned int dqb_valid;
    unsigned int dqb_id;
};

struct w25qc_dqinfo {
    unsigned long long dqi_bgrace;
    unsigned long long dqi_igrace;
    unsigned int dqi_flags;
    unsigned int dqi_valid;
};

/* fs_quota_statv's leading byte is the caller-supplied layout
 * selector (FS_QSTATV_VERSION1 == 1 -- anything else -> -EINVAL
 * before any quota state is touched). Only the version byte is
 * authored; the rest of the 4K buffer is scratch. */

/* asm-generic open flags the shared door does not carry:
 * O_PATH -- the fd door's cheapest "sb of this path" handle;
 * O_CREAT/O_TRUNC -- the quota-file writer's pair. */
#define W25QC_O_PATH  010000000
#define W25QC_O_CREAT 00000100
#define W25QC_O_TRUNC 00001000

/* The four-argument door: cmd word on rdi, special (block-dev
 * path) on rsi, id on rdx, addr on r10. */
static long w25qc_quotactl(unsigned long cmd, const char *special,
                           long id, void *addr)
{
    return w25_sc4(W25QC_SYS_quotactl, cmd,
                   (unsigned long)special, (unsigned long)id,
                   (unsigned long)addr);
}

/* The fd door (nr 443): fd on rdi, same cmd/id/addr tail. The
 * superblock is the fd's mount's -- no block device involved. */
static long w25qc_quotactl_fd(long fd, unsigned long cmd,
                              long id, void *addr)
{
    return w25_sc4(W25QC_SYS_quotactl_fd, (unsigned long)fd,
                   cmd, (unsigned long)id, (unsigned long)addr);
}

static long w25qc_setgroups(int n, const void *list)
{
    return w25_sc2(W25QC_SYS_setgroups, (unsigned long)n,
                   (unsigned long)list);
}

static long w25qc_setuid(long uid)
{
    return w25_sc1(W25QC_SYS_setuid, (unsigned long)uid);
}

static long w25qc_umount2(const char *target, int flags)
{
    return w25_sc2(W25QC_SYS_umount2, (unsigned long)target,
                   (unsigned long)flags);
}

/* mount(2) with a real data argument -- the shared w25_mount
 * hard-codes data NULL and the usrquota,grpquota option string
 * is what arms ext4's test_opt(QUOTA) gate for quota_on. */
static long w25qc_mount(const char *src, const char *dst,
                        const char *fstype, unsigned long flags,
                        const char *data)
{
    return w25_sc5(165 /* W25_SYS_mount */, (unsigned long)src,
                   (unsigned long)dst, (unsigned long)fstype,
                   flags, (unsigned long)data);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. */
static void w25qc_i64(struct w25_ln *l, long v)
{
    char b[24];
    int i = 0, neg = 0;
    unsigned long u;
    if (v < 0) {
        neg = 1;
        u = (unsigned long)(-(v + 1)) + 1;
    } else {
        u = (unsigned long)v;
    }
    do {
        b[i++] = (char)('0' + (u % 10));
        u /= 10;
    } while (u);
    if (neg)
        w25_ln_str(l, "-");
    while (i) {
        char c[2] = { b[--i], 0 };
        w25_ln_str(l, c);
    }
}

#endif /* W25_QUOTACTL_UART_H */
