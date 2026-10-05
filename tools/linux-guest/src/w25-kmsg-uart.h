/* w25-kmsg-uart.h -- the kernel-log-boundary door over the
 * shared w25-proc-uart.h layer: the syslog(2) syscall itself
 * (the read side of the kernel printk ring buffer) plus the
 * open/write side through /dev/kmsg (the userspace record
 * injector). Kept lane-local so the pinned sibling headers
 * stay byte-identical.
 *
 * x86_64 syscall numbers used here:
 *   sys_syslog(type, buf, len)                       nr 103
 *
 * syslog actions (uapi linux/syslog.h):
 *   SYSLOG_ACTION_READ        2 -- dequeue ONE unread record;
 *                                  advances the type-2 cursor
 *                                  (syslog_seq) so the record
 *                                  can never be type-2-read
 *                                  again
 *   SYSLOG_ACTION_READ_ALL    3 -- copy ALL live ring records
 *                                  into buf, `<pri>text\n` per
 *                                  line (the syslog record
 *                                  format -- the devkmsg
 *                                  `pri,seq,us,flags;text`
 *                                  header only rides /dev/kmsg
 *                                  file reads); does not move
 *                                  the type-2 cursor. Each
 *                                  record's text carries its
 *                                  printk timestamp prefix
 *                                  `[secs.usec] ` verbatim
 *                                  (CONFIG_PRINTK_TIME -- the
 *                                  timestamp IS stored text).
 *   SYSLOG_ACTION_SIZE_UNREAD 9 -- number of BYTES still
 *                                  unread on the type-2
 *                                  cursor
 *   SYSLOG_ACTION_SIZE_BUFFER 10 -- the ring's text-arena size
 *                                  (a power of two)
 *
 * Any other type is rejected -EINVAL by do_syslog; a NULL buf
 * or a negative len on the read actions is -EINVAL as well.
 * The capability gate (CAP_SYSLOG, which /init-as-root holds)
 * runs BEFORE the switch, so every action here reaches its
 * case.
 *
 * /dev/kmsg is the boundary's other side: one write() injects
 * ONE record into the same ring the syslog read-back dumps.
 * The record lands with facility LOG_USER (1), so its
 * read-back header's pri is 8 + level (a kernel-origin record
 * is always facility 0, pri <= 7). Writing `<5>TEXT` selects
 * level LOG_NOTICE (5), so the self-written record reads back
 * as `<13>[ts] TEXT` -- the timestamp prefix stamped ahead of
 * the submitted text.
 */
#ifndef W25_KMSG_UART_H
#define W25_KMSG_UART_H

#include "w25-proc-uart.h"

#define W25_SYS_syslog           103

#define W25_SYSLOG_READ           2
#define W25_SYSLOG_READ_ALL       3
#define W25_SYSLOG_SIZE_UNREAD    9
#define W25_SYSLOG_SIZE_BUFFER   10

#define W25_EINVAL 22
#define W25_ENOENT  2

static long w25_syslog(long type, char *buf, long len)
{
    return w25_sc3(W25_SYS_syslog, type,
                   (unsigned long)buf, (unsigned long)len);
}

#endif /* W25_KMSG_UART_H */
