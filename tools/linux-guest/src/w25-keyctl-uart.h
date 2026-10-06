/* w25-keyctl-uart.h -- the kernel keyring (keyctl(2) /
 * add_key(2) / request_key(2)) door over the shared
 * w25-proc-uart.h layer: the add_key / request_key / keyctl /
 * clock_gettime syscalls the w25-keyctl persona needs, the
 * KEY_SPEC_* keyring selectors and KEYCTL_* opcode constants
 * the uapi carries, and the errno literals the refusal legs
 * record. The shared door tops out at w25_sc5, which already
 * covers every five-argument keyctl call -- no new register
 * door is needed, so this header is constants + thin wrappers
 * only. Kept lane-local so the pinned sibling headers stay
 * byte-identical.
 *
 * x86_64 syscall numbers used here (arch/x86/entry/syscalls/
 * syscall_64.tbl):
 *   sys_add_key(type, desc, payload, plen, ring)    nr 248
 *   sys_request_key(type, desc, callout, ring)      nr 249
 *   sys_keyctl(option, a2, a3, a4, a5)              nr 250
 *   sys_clock_gettime(clk, ts*)                     nr 228
 *
 * uapi linux/keyctl.h:
 *   KEY_SPEC_THREAD_KEYRING  -1    KEY_SPEC_PROCESS_KEYRING -2
 *   KEY_SPEC_SESSION_KEYRING -3    KEY_SPEC_USER_KEYRING    -4
 *   KEYCTL_GET_KEYRING_ID 0        KEYCTL_JOIN_SESSION_KEYRING 1
 *   KEYCTL_UPDATE 2   KEYCTL_REVOKE 3    KEYCTL_CHOWN 4
 *   KEYCTL_SETPERM 5  KEYCTL_DESCRIBE 6  KEYCTL_CLEAR 7
 *   KEYCTL_LINK 8   KEYCTL_UNLINK 9      KEYCTL_SEARCH 10
 *   KEYCTL_READ 11  KEYCTL_SET_REQKEY_KEYRING 14
 *   KEYCTL_INVALIDATE 21  KEYCTL_GET_PERSISTENT 22
 *
 * Errno surfaces the legs record verbatim (asm-generic/
 * errno-base.h + errno.h): -ENOKEY (126) a search /
 * request_key miss, -EOPNOTSUPP (95) an unknown keyctl
 * opcode, -EPERM (1) / -EACCES (13) a permission refusal,
 * -ENOENT (2) an unlink of a key the ring does not hold or
 * the absent /sbin/request-key helper exec, -EINVAL (22) a
 * malformed call.
 *
 * Host-verified honest semantics (kernel 6.8.0, uid 1000,
 * session ring auto-created):
 *   - add_key of an existing type+desc UPDATES the resident
 *     key and returns the SAME serial (update-in-place, not
 *     dedup-by-second-serial) -- the payload changes under the
 *     unchanged serial number.
 *   - keyctl(KEYCTL_SEARCH, ring, type, desc, 0) returns the
 *     found serial; a bogus description answers -ENOKEY.
 *   - keyctl(KEYCTL_READ, serial, buf, buflen) returns the
 *     payload length; when buflen < datalen the call still
 *     returns datalen and copies NOTHING into the caller's
 *     buffer (keyctl_read_key's `ret > buflen` break -- the
 *     honest short-buffer bound, never -EINVAL for "user"
 *     keys on this path).
 *   - keyctl(KEYCTL_DESCRIBE, serial, buf, buflen) returns
 *     the full "type;uid;gid;perm;desc" string length
 *     including the NUL; a short buffer likewise gets the
 *     length with nothing copied.
 *   - keyctl(KEYCTL_UPDATE, serial, p, n) returns 0 and a
 *     later READ returns the new payload verbatim.
 *   - request_key(type, desc, NULL, ring) finds the key in
 *     the session ring and returns its serial; with a
 *     callout_info string and no key present the kernel's
 *     /sbin/request-key upcall fails (no such file in the
 *     initramfs) -- -ENOENT is the honest answer, -ENOKEY the
 *     no-callout one.
 *   - keyctl(KEYCTL_LINK, serial, KEY_SPEC_PROCESS_KEYRING)
 *     creates the absent process keyring on demand and links
 *     rc 0; a repeat UNLINK of an already-unlinked key
 *     answers -ENOENT.
 *   - keyctl(KEYCTL_INVALIDATE, serial) returns 0 for an
 *     own key; a second invalidate of the now-gone serial
 *     answers -ENOKEY.
 *   - keyctl(0x7777, ...) -- an opcode past the table --
 *     answers -EOPNOTSUPP.
 */
#ifndef W25_KEYCTL_UART_H
#define W25_KEYCTL_UART_H

#include "w25-proc-uart.h"

#define W25KC_SYS_add_key          248
#define W25KC_SYS_request_key      249
#define W25KC_SYS_keyctl           250
#define W25KC_SYS_clock_gettime    228

#define W25KC_KEYCTL_UPDATE         2
#define W25KC_KEYCTL_DESCRIBE       6
#define W25KC_KEYCTL_CLEAR          7
#define W25KC_KEYCTL_LINK           8
#define W25KC_KEYCTL_UNLINK         9
#define W25KC_KEYCTL_SEARCH        10
#define W25KC_KEYCTL_READ          11
#define W25KC_KEYCTL_INVALIDATE    21

#define W25KC_KEY_SPEC_PROCESS_KEYRING (-2)
#define W25KC_KEY_SPEC_SESSION_KEYRING (-3)
#define W25KC_KEY_SPEC_USER_KEYRING    (-4)

#define W25KC_CLOCK_MONOTONIC 1

#define W25KC_EPERM        1
#define W25KC_ENOENT       2
#define W25KC_EACCES      13
#define W25KC_EINVAL      22
#define W25KC_ENOSYS      38
#define W25KC_EOPNOTSUPP  95
#define W25KC_ENOKEY     126

static long w25kc_add_key(const char *type, const char *desc,
                          const void *payload, unsigned long plen,
                          long ring)
{
    return w25_sc5(W25KC_SYS_add_key, (unsigned long)type,
                   (unsigned long)desc, (unsigned long)payload,
                   plen, (unsigned long)ring);
}

static long w25kc_request_key(const char *type, const char *desc,
                              const char *callout, long ring)
{
    return w25_sc4(W25KC_SYS_request_key, (unsigned long)type,
                   (unsigned long)desc, (unsigned long)callout,
                   (unsigned long)ring);
}

static long w25kc_keyctl(int op, unsigned long a2,
                         unsigned long a3, unsigned long a4,
                         unsigned long a5)
{
    return w25_sc5(W25KC_SYS_keyctl, (unsigned long)op, a2, a3,
                   a4, a5);
}

static long w25kc_clock_mono(struct w25_timespec *ts)
{
    return w25_sc2(W25KC_SYS_clock_gettime, W25KC_CLOCK_MONOTONIC,
                   (unsigned long)ts);
}

#endif /* W25_KEYCTL_UART_H */
