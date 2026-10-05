/* w25-acct-uart.h -- the BSD process accounting door over the
 * shared w25-proc-uart.h layer: the acct/prctl/setuid syscalls
 * the w25-acct persona needs, the acct_v3 record ABI the kernel
 * appends on process exit, and the comp_t decode the persona's
 * own verification leg runs on the read-back bytes. Kept
 * lane-local so the pinned sibling headers stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_setuid(uid)                                  nr 105
 *   sys_prctl(option, arg2..arg5)                    nr 157
 *   sys_acct(const char *name)                       nr 163
 *
 * The acct(2) contract (kernel/acct.c): acct(path) turns BSD
 * process accounting ON -- the kernel opens the path itself
 * (O_WRONLY|O_APPEND|O_LARGEFILE, the file must already exist,
 * S_ISREG required) and appends one acct_v3 record per process
 * exit while accounting is live; acct(NULL) turns it OFF. The
 * capable(CAP_SYS_PACCT) check fires BEFORE the path is opened,
 * so a dropped-privilege caller answers -EPERM on any path at
 * all. CONFIG_BSD_PROCESS_ACCT is compiled into the guest
 * (verified off the committed bzImage's kallsyms:
 * __x64_sys_acct + acct_process/acct_collect/acct_on +
 * acct_update_integrals + the acct_v3 type name are all
 * present); a build without it answers -ENOSYS at the arm leg
 * -- the honest bound the `fail` marks park on.
 *
 * struct acct_v3 (uapi linux/acct.h, 64 bytes):
 *   @0  ac_flag u8     -- AFORK 0x01 (set at fork, cleared by a
 *                       successful exec -- this lane's child
 *                       never execs, so the bit stays set),
 *                       ASU 0x02 / ACORE 0x08 / AXSIG 0x10 the
 *                       other defined bits.
 *   @1  ac_version u8  -- ACCT_VERSION | ACCT_BYTEORDER: 0x03
 *                       on x86_64 (V3 + little-endian byteorder
 *                       0x00; the uapi's 0x80 bit tags the
 *                       BIG-endian record, not this one).
 *   @2  ac_tty u16
 *   @4  ac_exitcode u32 -- the do_exit status verbatim:
 *                       exit_group(7) records 0x00000700, the
 *                       wait4 encoding.
 *   @8  ac_uid u32 / @12 ac_gid u32
 *   @16 ac_pid u32 / @20 ac_ppid u32
 *   @24 ac_btime u32   -- process start, epoch seconds.
 *   @28 ac_etime float -- elapsed AHZ ticks (USER_HZ=100
 *                       units, not seconds -- printed raw hex --
 *                       -nostdlib has no float->int helpers).
 *   @32 ac_utime comp_t / @34 ac_stime comp_t -- user/system
 *                       CPU in USER_HZ clock_t units.
 *   @36 ac_mem / @38 ac_io / @40 ac_rw comp_t
 *   @42 ac_minflt / @44 ac_majflt / @46 ac_swaps comp_t
 *   @48 ac_comm[16]    -- TASK_COMM_LEN: the exiting task's
 *                       comm, NUL-padded (the persona's child
 *                       sets its own comm via prctl
 *                       PR_SET_NAME so the record names a lane
 *                       string, not a shared assumption).
 *
 * comp_t (u16): 3-bit exponent in bits 13..15 + 13-bit
 * mantissa -- value = (v & 0x1fff) << (3 * (v >> 13)).
 *
 * Errno surfaces the legs record verbatim: -ENOSYS (38) no
 * accounting door at all, -ENOENT (2) the file's path misses,
 * -EACCES (13) the path exists but is not a regular file,
 * -EPERM (1) the caller dropped CAP_SYS_PACCT.
 *
 * Open-mode bits the file-create leg needs beyond the shared
 * header's O_RDONLY/O_WRONLY/O_RDWR: O_CREAT 0100 makes the
 * accounting file before the kernel opens it O_APPEND.
 */
#ifndef W25_ACCT_UART_H
#define W25_ACCT_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_setuid 105
#define W25_SYS_prctl  157
#define W25_SYS_acct   163

#define W25_PR_SET_NAME 15

#define W25_O_CREAT 00000100
#define W25_O_TRUNC 00001000

#define W25_EPERM   1
#define W25_ENOENT  2
#define W25_EACCES 13
#define W25_ENOSYS 38

#define W25_ACCT_V3_LEN 64
#define W25_ACCT_COMM   16

static long w25_setuid(long uid)
{
    return w25_sc1(W25_SYS_setuid, (unsigned long)uid);
}

static long w25_prctl(long opt, unsigned long a2, unsigned long a3,
                      unsigned long a4, unsigned long a5)
{
    return w25_sc5(W25_SYS_prctl, (unsigned long)opt, a2, a3, a4, a5);
}

static long w25_acct(const char *path)
{
    return w25_sc1(W25_SYS_acct, (unsigned long)path);
}

/* acct_v3 field decoders over the raw 64-byte record -- the
 * persona verifies its OWN read-back bytes, so the fields the
 * wire reports are the kernel's, not a re-derivation. */
static unsigned int w25_av3_u8(const char *r, int off)
{
    return (unsigned int)(unsigned char)r[off];
}

static unsigned int w25_av3_u16(const char *r, int off)
{
    return (unsigned int)(unsigned char)r[off]
           | ((unsigned int)(unsigned char)r[off + 1] << 8);
}

static unsigned long w25_av3_u32(const char *r, int off)
{
    unsigned long v = 0;
    int i;
    for (i = 3; i >= 0; i--)
        v = (v << 8) | (unsigned long)(unsigned char)r[off + i];
    return v;
}

/* comp_t -> u64: (v & 0x1fff) << (3 * exp). */
static unsigned long w25_av3_comp(const char *r, int off)
{
    unsigned int v = w25_av3_u16(r, off);
    return (unsigned long)(v & 0x1fff) << (3 * (v >> 13));
}

#endif /* W25_ACCT_UART_H */
