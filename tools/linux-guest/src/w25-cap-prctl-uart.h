/* w25-cap-prctl-uart.h -- the POSIX-capabilities + prctl(2)
 * door over the shared w25-proc-uart.h layer: the three
 * syscalls the w25-cap-prctl persona needs, the uapi cap
 * header/data structs, the capability bit indices and prctl
 * option numbers, and the errno values the honest-bound legs
 * record verbatim. Kept lane-local so the pinned sibling
 * headers stay byte-identical -- the shared door's w25_sc2 and
 * w25_sc5 already cover every call shape here.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_capget(hdrp, datap)   nr 125
 *   sys_capset(hdrp, datap)   nr 126
 *   sys_prctl(opt,a2,a3,a4,a5) nr 157
 *
 * capget fills the caller's struct __user_cap_data_struct
 * array with the target task's effective/permitted/inheritable
 * mask triples -- two u32 triples under
 * _LINUX_CAPABILITY_VERSION_3 (cap bits 0..63). capset writes
 * the caller's triples back (self-only: a foreign pid answers
 * -EPERM; this persona only ever round-trips its own masks).
 * prctl multiplexes per-task attributes: PR_SET_NAME /
 * PR_GET_NAME move the 16-byte comm, PR_CAPBSET_READ reports
 * one bit of the bounding set, PR_SET_DUMPABLE/PR_GET_DUMPABLE
 * the dumpable flag.
 *
 * Errno surfaces the legs record verbatim (asm-generic/
 * errno-base.h + errno.h): -EPERM (1) a foreign-pid capset or
 * an unprivileged door, -ESRCH (3) the capget target pid is
 * dead, -EINVAL (22) an unknown capability version, an
 * out-of-range cap bit at the bset door, or an out-of-table
 * prctl option, -ENOSYS (38) the door is not wired at all.
 * The persona never asserts the kernel's choice -- every
 * bound mark records the verbatim return.
 */
#ifndef W25_CAP_PRCTL_UART_H
#define W25_CAP_PRCTL_UART_H

#include "w25-proc-uart.h"

#define W25CP_SYS_capget 125
#define W25CP_SYS_capset 126
#define W25CP_SYS_prctl  157

/* uapi linux/capability.h: the version-3 header magic and the
 * per-task mask triple the kernel fills for each 32-cap word. */
#define W25CP_LINUX_CAPABILITY_VERSION_3 0x20080522U
#define W25CP_CAP_U32S                   2

/* Capability bit indices this lane names (uapi
 * linux/capability.h): CAP_CHOWN (0) the ownership-change bit
 * the persona reads back out of the masks, CAP_SYS_BOOT (22)
 * the reboot bit whose bounding-set presence PR_CAPBSET_READ
 * reports, and CAP_LAST_CAP (40 = CAP_CHECKPOINT_RESTORE on
 * the payload's 6.6-class kernel) -- anything above is
 * -EINVAL at the bset door. */
#define W25CP_CAP_CHOWN    0
#define W25CP_CAP_SYS_BOOT 22
#define W25CP_CAP_LAST     40

/* prctl option numbers (uapi linux/prctl.h). */
#define W25CP_PR_GET_DUMPABLE 3
#define W25CP_PR_SET_DUMPABLE 4
#define W25CP_PR_SET_NAME     15
#define W25CP_PR_GET_NAME     16
#define W25CP_PR_CAPBSET_READ 23

#define W25CP_EPERM  1
#define W25CP_ESRCH  3
#define W25CP_EINVAL 22
#define W25CP_ENOSYS 38

/* uapi linux/capability.h shapes: the header carries the ABI
 * version + target pid; each data element is one 32-cap word's
 * effective/permitted/inheritable triple. */
struct w25cp_cap_hdr {
    unsigned int version;
    int pid;
};

struct w25cp_cap_data {
    unsigned int effective;
    unsigned int permitted;
    unsigned int inheritable;
};

static long w25cp_capget(struct w25cp_cap_hdr *hdr,
                         struct w25cp_cap_data *dat)
{
    return w25_sc2(W25CP_SYS_capget, (unsigned long)hdr,
                   (unsigned long)dat);
}

static long w25cp_capset(struct w25cp_cap_hdr *hdr,
                         const struct w25cp_cap_data *dat)
{
    return w25_sc2(W25CP_SYS_capset, (unsigned long)hdr,
                   (unsigned long)dat);
}

static long w25cp_prctl(long opt, unsigned long a2,
                        unsigned long a3, unsigned long a4,
                        unsigned long a5)
{
    return w25_sc5(W25CP_SYS_prctl, (unsigned long)opt, a2, a3,
                   a4, a5);
}

#endif /* W25_CAP_PRCTL_UART_H */
