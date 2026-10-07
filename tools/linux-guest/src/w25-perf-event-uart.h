/* w25-perf-event-uart.h -- the lane-local door layer for
 * the w25-perf-event persona: perf_event_open(2) nr 298
 * plus the ioctl/fcntl/mmap plumbing the perf file
 * descriptor contract needs, layered lane-local so the
 * pinned sibling headers (w25-proc-uart.h, w25-pt-uart.h)
 * stay byte-identical.
 *
 * x86_64 syscall numbers used here (on top of the shared
 * header's set):
 *   sys_perf_event_open(attr, pid, cpu, group_fd, flags) nr 298
 *   sys_fcntl(fd, cmd, arg)                             nr 72
 *
 * The perf_event_attr uapi V0 slot is 64 bytes:
 *   type            u32 @0   (SOFTWARE=1 here)
 *   size            u32 @4   (PERF_ATTR_SIZE_VER0=64)
 *   config          u64 @8   (CPU_CLOCK=0, TASK_CLOCK=1)
 *   sample_period   u64 @16
 *   sample_type     u64 @24
 *   read_format     u64 @32  (T|T_RUNNING|ID=0x7 / G|ID=0xc)
 *   bitfield        u64 @40  (disabled=bit0)
 * and the persona never populates past offset 40, so a flat
 * u64[8] image with those five slots set is the whole door.
 *
 * Dispatch facts the marks bind (host-probed on
 * 6.8.0-1061-aws under sudo -n, recorded verbatim in
 * kernel/logs/w25-perf-event/host-probe.log):
 *   - flags outside PERF_FLAG_ALL (0xf) -> -EINVAL.
 *   - attr.size < 64 OR > PAGE_SIZE -> -E2BIG (the err_size
 *     path is a single errno for both bounds -- the man
 *     page's -EINVAL for small sizes is not what the kernel
 *     answers).
 *   - pid == -1 && cpu < 0 -> -EINVAL; cpu >= nr_cpu_ids
 *     -> -EINVAL.
 *   - an unknown attr.type (no PMU in the idr) -> -ENOENT.
 *   - a PERF_TYPE_SOFTWARE config beyond the table ->
 *     -ENOENT (not -EINVAL).
 *   - group_fd that is not an open perf fd -> -EBADF
 *     (perf_fget_light answers EBADF for both the bad and
 *     the non-perf descriptor).
 *   - flags PERF_FLAG_FD_CLOEXEC lands O_CLOEXEC on the new
 *     descriptor (F_GETFD & FD_CLOEXEC == 1).
 *   - ioctl doors: ENABLE/DISABLE/RESET -> 0 on a live fd;
 *     IOC_ID -> 0 and a nonzero event id when the event was
 *     opened with PERF_FORMAT_ID; an unknown command ->
 *     -ENOTTY.
 *   - a disabled SW counter's read value is FROZEN across a
 *     busy window (rc 32 = {value,time_enabled,time_running,
 *     id} under read_format 0x7); RESET zeroes it.
 *   - group read on a leader opened PERF_FORMAT_GROUP|ID:
 *     {nr, nr x {value,id}} -> 40 bytes with one child.
 *   - mmap of 1+8 pages lands a metadata page with
 *     version=0, data_offset=4096, data_size=32768.
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark is
 * `w25pe <stage> <fields> ok=N`; the persona emits each mark
 * AFTER the stage's own rc/verdict check, so no `w25pe fail`
 * mark can alias a counted stage. The `w25xz` hush prefix is
 * a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_PERF_EVENT_UART_H
#define W25_PERF_EVENT_UART_H

#include "w25-pt-uart.h"

#define W25PE_SYS_perf_event_open 298
#define W25PE_SYS_fcntl           72

/* attr slot values the persona arms. */
#define W25PE_TYPE_SOFTWARE 1
#define W25PE_CFG_CPU_CLOCK 0
#define W25PE_CFG_TASK_CLOCK 1
#define W25PE_ATTR_V0       64

/* read_format bits: TOTAL_TIME_ENABLED|TOTAL_TIME_RUNNING|
 * ID for the main counting fd; GROUP|ID for the group
 * leader. */
#define W25PE_RF_MAIN  0x7
#define W25PE_RF_GROUP 0xc

/* ioctl command words (uapi _IO '$'): the doors the persona
 * drives plus the refusal probes. */
#define W25PE_IOC_ENABLE  0x2400
#define W25PE_IOC_DISABLE 0x2401
#define W25PE_IOC_RESET   0x2403
#define W25PE_IOC_ID      0x80082407
#define W25PE_IOC_BOGUS   0x2460

/* syscall flags arg: PERF_FLAG_FD_CLOEXEC; 0x10 is the
 * first bit outside the kernel's PERF_FLAG_ALL mask. */
#define W25PE_FLAG_CLOEXEC 8

/* fcntl doors for the CLOEXEC readback. */
#define W25PE_F_GETFD    1
#define W25PE_FD_CLOEXEC 1

/* perf_event_mmap_page field offsets the persona reads back
 * (uapi/linux/perf_event.h): version u32 @0, data_head
 * @0x400, data_tail @0x408, data_offset @0x410, data_size
 * @0x418. */
#define W25PE_MMAP_PAGES 9 /* 1 metadata + 8 data */

/* errno magnitudes the refusal doors match on (rc's ride
 * the negative-return convention). */
#define W25PE_ENOENT 2
#define W25PE_E2BIG  7
#define W25PE_EBADF  9
#define W25PE_EINVAL 22
#define W25PE_ENOTTY 25

/* The five-argument door: attr on rdi, pid on rsi, cpu on
 * rdx, group_fd on r10, flags on r8. */
static long w25pe_pe(void *attr, long pid, long cpu,
                     long group_fd, long flags)
{
    return w25_sc5(W25PE_SYS_perf_event_open,
                   (unsigned long)attr, (unsigned long)pid,
                   (unsigned long)cpu, (unsigned long)group_fd,
                   (unsigned long)flags);
}

static long w25pe_fcntl_getfd(long fd)
{
    return w25_sc3(W25PE_SYS_fcntl, (unsigned long)fd,
                   W25PE_F_GETFD, 0);
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -EINVAL prints "-22"); the shared w25_ln_u32 is
 * unsigned-only. */
static void w25pe_i64(struct w25_ln *l, long v)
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

#endif /* W25_PERF_EVENT_UART_H */
