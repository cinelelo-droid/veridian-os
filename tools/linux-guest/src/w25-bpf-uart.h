/* w25-bpf-uart.h -- the bpf(2) door header for the w25-bpf
 * persona, over the shared w25-proc-uart.h + w25-pt-uart.h
 * layers. The persona needs: the bpf syscall number, the
 * bpf_cmd/map_type/prog_type constants the doors take, the
 * attr unions for map-create / elem ops / obj pin+get /
 * prog load / test_run, the insn builder for the two
 * verifier-clean programs, the unlinkat door the teardown
 * uses on the bpffs pin, the errno magnitudes the refusal
 * taxonomy asserts, and a signed-i64 printer for the
 * negative rcs (rc's ride the wire negative: -EPERM prints
 * "-1").
 *
 * x86_64 syscall numbers added here:
 *   sys_bpf(cmd, attr, size)                           nr 321
 *   sys_unlinkat(dirfd, pathname, flags)               nr 263
 *
 * bpf semantics (host-probed verbatim on 6.8.0-1061-aws
 * under `sudo unshare --fork --pid --mount-proc`,
 * kernel/logs/w25-bpf/host-probe.log): a privileged caller
 * (CAP_BPF-set pid 1) gets the full door set. ARRAY maps
 * pre-instantiate every slot -- a never-written lookup
 * returns rc 0 with a zeroed value, not -ENOENT; an
 * out-of-range lookup refuses -ENOENT; DELETE_ELEM on an
 * array refuses -EINVAL; GET_NEXT_KEY on an array wraps an
 * out-of-range key to slot 0 and refuses -ENOENT only at
 * the last index. HASH maps split the door honestly:
 * absent lookup -> -ENOENT, delete of an absent key ->
 * -ENOENT, update past max_entries -> -E2BIG, BPF_NOEXIST
 * on a live key -> -EEXIST. bpffs pins make map fds
 * path-addressable (OBJ_PIN then OBJ_GET hands back a
 * second fd to the same object; OBJ_GET on a missing path
 * -> -ENOENT; a second pin on a taken path -> -EEXIST).
 * PROG_LOAD verifies: a two-insn program loads clean, a
 * bad opcode or an out-of-range jump refuse -EINVAL.
 * PROG_TEST_RUN executes the program on a fake ctx and
 * returns its r0 in retval -- 42 vs 0 separates the two
 * loaded programs. Refusals: unknown cmd -> -EINVAL; a
 * NULL uattr pointer -> -EFAULT; attr size over PAGE_SIZE
 * -> -E2BIG; a bad map fd -> -EBADF; bogus map_type /
 * key_size 0 / max_entries 0 / bogus update flags ->
 * -EINVAL. Host unprivileged_bpf_disabled=2 makes an
 * unprivileged MAP_CREATE -> -EPERM (pid 1 in the guest is
 * privileged, so that leg is host-only evidence).
 *
 * Mark conventions: all persona emits ride the shared COM1
 * whole-line ledger built by w25_ln_*; every counted mark
 * is `w25bp <stage> <fields> ok=N`; the persona emits each
 * mark AFTER the stage's own rc/verdict check, so no
 * `w25bp fail` mark can alias a counted stage. The `w25xz`
 * hush prefix is a separate namespace, uncounted.
 *
 * US-ASCII only.
 */
#ifndef W25_BPF_UART_H
#define W25_BPF_UART_H

#include "w25-pt-uart.h"

#define W25BP_SYS_bpf       321
#define W25BP_SYS_unlinkat  263

/* bpf_cmd subset this lane issues (enum order in
 * linux/bpf.h). */
#define W25BP_MAP_CREATE       0
#define W25BP_MAP_LOOKUP_ELEM  1
#define W25BP_MAP_UPDATE_ELEM  2
#define W25BP_MAP_DELETE_ELEM  3
#define W25BP_MAP_GET_NEXT_KEY 4
#define W25BP_PROG_LOAD        5
#define W25BP_OBJ_PIN          6
#define W25BP_OBJ_GET          7
#define W25BP_PROG_TEST_RUN    10

/* bpf_map_type subset. */
#define W25BP_MAP_TYPE_HASH   1
#define W25BP_MAP_TYPE_ARRAY  2

/* bpf_prog_type subset + the update flag the hash-full
 * stage exercises. */
#define W25BP_PROG_SOCKET_FILTER 1
#define W25BP_UPDATE_NOEXIST     1

/* errno magnitudes the refusal doors match on. */
#define W25BP_EPERM   1
#define W25BP_ENOENT  2
#define W25BP_E2BIG   7
#define W25BP_EBADF   9
#define W25BP_EFAULT  14
#define W25BP_EEXIST  17
#define W25BP_EINVAL  22

#define W25BP_AT_FDCWD (-100)

/* One eBPF instruction, packed the kernel way: the
 * dst:src 4-bit pair shares byte 1. */
struct w25bp_insn {
    unsigned char code;
    unsigned char dst_src;
    short off;
    int imm;
};

/* The attr union covering the doors this lane issues --
 * same field offsets as union bpf_attr for each cmd;
 * everything is zeroed before each call, and the size
 * handed to the kernel is the union's own size (under
 * PAGE_SIZE). */
union w25bp_attr {
    struct {
        unsigned int map_type;
        unsigned int key_size;
        unsigned int value_size;
        unsigned int max_entries;
        unsigned int map_flags;
    } create;
    struct {
        unsigned int map_fd;
        unsigned long long key;
        unsigned long long value;
        unsigned long long flags;
    } elem;
    struct {
        unsigned int prog_type;
        unsigned int insn_cnt;
        unsigned long long insns;
        unsigned long long license;
        unsigned int log_level;
        unsigned int log_size;
        unsigned long long log_buf;
    } prog;
    struct {
        unsigned long long pathname;
        unsigned int bpf_fd;
        unsigned int file_flags;
    } obj;
    struct {
        unsigned int prog_fd;
        unsigned int retval;
        unsigned int data_size_in;
        unsigned int data_size_out;
        unsigned long long data_in;
        unsigned long long data_out;
        unsigned int repeat;
        unsigned int duration;
    } test;
};

/* The one bpf door: cmd on rdi, attr on rsi, size on rdx. */
static long w25bp_bpf(long cmd, union w25bp_attr *attr,
                      unsigned long size)
{
    return w25_sc3(W25BP_SYS_bpf, cmd, (unsigned long)attr,
                   size);
}

/* The teardown door for the bpffs pin path. */
static long w25bp_unlinkat(const char *path)
{
    return w25_sc3(W25BP_SYS_unlinkat,
                   (unsigned long)W25BP_AT_FDCWD,
                   (unsigned long)path, 0);
}

/* Zero-fill an attr (no memset in -nostdlib). */
static void w25bp_azero(union w25bp_attr *a)
{
    unsigned char *p = (unsigned char *)a;
    unsigned long i;
    for (i = 0; i < sizeof(*a); i++)
        p[i] = 0;
}

static long w25bp_map_create(unsigned int type, unsigned int ks,
                             unsigned int vs, unsigned int max)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.create.map_type = type;
    a.create.key_size = ks;
    a.create.value_size = vs;
    a.create.max_entries = max;
    return w25bp_bpf(W25BP_MAP_CREATE, &a, sizeof(a));
}

static long w25bp_lookup(long fd, unsigned int *key,
                         unsigned long long *val)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.elem.map_fd = (unsigned int)fd;
    a.elem.key = (unsigned long long)key;
    a.elem.value = (unsigned long long)val;
    return w25bp_bpf(W25BP_MAP_LOOKUP_ELEM, &a, sizeof(a));
}

static long w25bp_update(long fd, unsigned int *key,
                         unsigned long long *val,
                         unsigned long long flags)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.elem.map_fd = (unsigned int)fd;
    a.elem.key = (unsigned long long)key;
    a.elem.value = (unsigned long long)val;
    a.elem.flags = flags;
    return w25bp_bpf(W25BP_MAP_UPDATE_ELEM, &a, sizeof(a));
}

static long w25bp_delete(long fd, unsigned int *key)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.elem.map_fd = (unsigned int)fd;
    a.elem.key = (unsigned long long)key;
    return w25bp_bpf(W25BP_MAP_DELETE_ELEM, &a, sizeof(a));
}

static long w25bp_get_next(long fd, unsigned int *key,
                           unsigned int *next_key)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.elem.map_fd = (unsigned int)fd;
    a.elem.key = (unsigned long long)key;
    a.elem.value = (unsigned long long)next_key;
    return w25bp_bpf(W25BP_MAP_GET_NEXT_KEY, &a, sizeof(a));
}

static long w25bp_obj_pin(long fd, const char *path)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.obj.pathname = (unsigned long long)path;
    a.obj.bpf_fd = (unsigned int)fd;
    return w25bp_bpf(W25BP_OBJ_PIN, &a, sizeof(a));
}

static long w25bp_obj_get(const char *path)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.obj.pathname = (unsigned long long)path;
    return w25bp_bpf(W25BP_OBJ_GET, &a, sizeof(a));
}

static long w25bp_prog_load(struct w25bp_insn *insns,
                            unsigned int n, char *logbuf,
                            unsigned int logsz)
{
    union w25bp_attr a;
    w25bp_azero(&a);
    a.prog.prog_type = W25BP_PROG_SOCKET_FILTER;
    a.prog.insn_cnt = n;
    a.prog.insns = (unsigned long long)insns;
    a.prog.license = (unsigned long long)"GPL";
    a.prog.log_level = 1;
    a.prog.log_size = logsz;
    a.prog.log_buf = (unsigned long long)logbuf;
    return w25bp_bpf(W25BP_PROG_LOAD, &a, sizeof(a));
}

static long w25bp_test_run(long fd, void *data_in,
                           unsigned int data_sz,
                           unsigned int *retval)
{
    union w25bp_attr a;
    long rc;
    w25bp_azero(&a);
    a.test.prog_fd = (unsigned int)fd;
    a.test.data_in = (unsigned long long)data_in;
    a.test.data_size_in = data_sz;
    a.test.repeat = 1;
    rc = w25bp_bpf(W25BP_PROG_TEST_RUN, &a, sizeof(a));
    *retval = a.test.retval;
    return rc;
}

/* Insn builders. mov64 imm -> dst_reg is 0xb7; exit is
 * 0x95. The bad door ships opcode 0xff (no such insn
 * class). */
static struct w25bp_insn w25bp_mov64imm(unsigned char reg,
                                        int imm)
{
    struct w25bp_insn i;
    i.code = 0xb7;
    i.dst_src = reg;
    i.off = 0;
    i.imm = imm;
    return i;
}

static struct w25bp_insn w25bp_exit(void)
{
    struct w25bp_insn i;
    i.code = 0x95;
    i.dst_src = 0;
    i.off = 0;
    i.imm = 0;
    return i;
}

static struct w25bp_insn w25bp_badop(void)
{
    struct w25bp_insn i;
    i.code = 0xff;
    i.dst_src = 0;
    i.off = 0;
    i.imm = 0;
    return i;
}

/* ja +off (unconditional jump) -- opcode 0x05; off beyond
 * the program end is the out-of-range refusal. */
static struct w25bp_insn w25bp_ja(short off)
{
    struct w25bp_insn i;
    i.code = 0x05;
    i.dst_src = 0;
    i.off = off;
    i.imm = 0;
    return i;
}

/* The persona's own signed-i64 printer (rc's ride the wire
 * negative: -ENOENT prints "-2"); the shared w25_ln_u32 is
 * unsigned-only. Same shape as the w25mc door's, kept
 * lane-local so each lane's machinery pins stay
 * independent. */
static void w25bp_i64(struct w25_ln *l, long v)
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

/* A 64-bit value prints as two hex8 halves (the shared
 * printer tops out at u32). */
static void w25bp_hex16(struct w25_ln *l, unsigned long long v)
{
    w25_ln_hex8(l, (unsigned long)(v >> 32));
    w25_ln_hex8(l, (unsigned long)(v & 0xffffffffULL));
}

#endif /* W25_BPF_UART_H */
