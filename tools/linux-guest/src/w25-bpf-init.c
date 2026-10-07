/* w25-bpf-init -- the guest-side bpf(2) driver for the
 * w25-bpf lane. Runs as /init inside the packed cpio
 * (the w25 family precedent: a tiny static -nostdlib
 * persona, no busybox). bpf (syscall nr 321) was never
 * called anywhere in the corpus -- no persona issued the
 * eBPF object door, so the whole contract sat unmeasured:
 * which map kinds instantiate which slots, how the elem
 * doors split present/absent/bounds refusals, whether the
 * bpffs pin path makes a map fd path-addressable, whether
 * the verifier takes a clean program and refuses a bad
 * one, and whether TEST_RUN actually executes it. The
 * chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   arr   ARRAY map (k4 v8 max16): create hands back an
 *         fd, UPDATE k0 sticks, LOOKUP reads back the
 *         exact 64-bit value.
 *   ams   array slot semantics: a never-written slot
 *         LOOKUPs rc=0 with a zeroed value (arrays
 *         pre-instantiate), an out-of-range key refuses
 *         -ENOENT, DELETE_ELEM on an array refuses
 *         -EINVAL.
 *   agn   array GET_NEXT_KEY walk: NULL -> slot 0, k0 ->
 *         slot 1, last index -> -ENOENT, out-of-range key
 *         wraps to slot 0.
 *   hsh   HASH map (k4 v8 max2): create + update + lookup
 *         roundtrip, GET_NEXT_KEY NULL -> the live key,
 *         DELETE removes, second lookup refuses -ENOENT.
 *   hfl   hash bounds: fill to max_entries, the next
 *         update refuses -E2BIG, BPF_NOEXIST on a live key
 *         refuses -EEXIST, delete of an absent key refuses
 *         -ENOENT.
 *   pin   bpffs: mount at /bpffs, OBJ_PIN the array map,
 *         OBJ_GET hands back a second fd to the SAME object
 *         (the lookup through it reads the stored value).
 *   pnf   pin-path refusals: OBJ_GET on a missing path ->
 *         -ENOENT, a second OBJ_PIN on the taken path ->
 *         -EEXIST.
 *   pld   PROG_LOAD: a `r0=42;exit` program and a
 *         `r0=0;exit` program both verify clean and hand
 *         back fds.
 *   prf   verifier refusals: opcode 0xff -> -EINVAL, a
 *         jump past the program end -> -EINVAL.
 *   run   PROG_TEST_RUN on a fake ctx: the 42-program
 *         returns retval=42, the 0-program returns
 *         retval=0 -- the programs actually executed; a
 *         TEST_RUN aimed at a map fd refuses -EINVAL.
 *   rfc   call-shape refusals: unknown cmd -> -EINVAL, a
 *         NULL uattr -> -EFAULT, an attr size over
 *         PAGE_SIZE -> -E2BIG.
 *   rfm   map-arg refusals: map_type 999 -> -EINVAL,
 *         key_size 0 -> -EINVAL, max_entries 0 -> -EINVAL,
 *         bogus update flags -> -EINVAL, LOOKUP on fd -1
 *         -> -EBADF.
 *   cls   teardown: close the five live fds, unlinkat the
 *         bpffs pin -- u= counts rc==0 ops.
 *   cnt   the leg ledger: bp= every bpf() call, cl= every
 *         close.
 *   all   aggregate; park.
 *
 * The honest bound: the wire claim per door is the rc the
 * syscall returned plus the value/next_key/retval the
 * persona measured itself. The guest /init runs as pid 1
 * uid 0 (full caps), so the privileged door set is
 * reachable; the -EPERM unprivileged refusal is host-only
 * evidence (the host's unprivileged_bpf_disabled=2 forces
 * it; the guest cannot drop privilege mid-persona without
 * a fork leg). Every rc verdict was host-probed on
 * 6.8.0-1061-aws under `sudo unshare --fork --pid
 * --mount-proc` BEFORE the guest run
 * (kernel/logs/w25-bpf/host-probe.log: array create ->
 * fd; update/lookup roundtrip exact; unwritten array slot
 * -> rc 0 zeros; out-of-range -> -ENOENT; array getnext
 * NULL->0, k0->1, last->-ENOENT, out-of-range->0 wrap;
 * array delete -> -EINVAL; hash update/lookup/delete
 * clean; absent lookup -> -ENOENT; over-max -> -E2BIG;
 * NOEXIST on live -> -EEXIST; bpffs mount+pin+get ->
 * second fd reads the same object; missing pin -> -ENOENT;
 * double pin -> -EEXIST; clean progs load; bad opcode /
 * bad jump -> -EINVAL; TEST_RUN retval separates 42 vs 0;
 * TEST_RUN on a map fd -> -EINVAL; unknown cmd -> -EINVAL;
 * NULL attr -> -EFAULT; oversize attr -> -E2BIG; bad map
 * args / bogus flags -> -EINVAL; bad fd -> -EBADF;
 * unprivileged create -> -EPERM).
 *
 * Any failure to mint a stage's own verdict emits `w25bp
 * fail <stage>` verbatim and parks -- `fail` sits between
 * the prefix and the stage name so no census needle can
 * alias it (zero exclusion guards by construction). Wire
 * order is the causal order (the maps must exist before
 * their slots can be probed; the pin must land before
 * OBJ_GET can hand back the second fd; the programs must
 * load before TEST_RUN can execute them):
 *
 *   ini < arr < ams < agn < hsh < hfl < pin < pnf < pld
 *   < prf < run < rfc < rfm < cls < cnt < all
 *
 * Single-writer COM1 discipline: no second thread exists --
 * every mark emits from the main flow after its own rc
 * check. -nostdlib static binary -- the radix-12 payload
 * budget rules glibc statics out, same as the rest of the
 * w25 family.
 */
#include "w25-bpf-uart.h"

/* The bpffs mount point + pin path (the cpio pack bakes
 * the dir; the pin rides under it). */
#define W25BP_FS   "/bpffs"
#define W25BP_PIN  "/bpffs/m0"

/* The stored array value + the stored hash value. */
#define W25BP_ARRVAL 0x1122334455667788ULL
#define W25BP_HSHVAL 0xaabbccddeeff0011ULL

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits
 * between the prefix and the stage name so the census
 * needles can never alias it. */
static void fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25bp fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    park();
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25xz printk-mute rc=");
        w25_ln_u32(ln, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(ln);
        w25_close((int)fd);
    }

    fd = w25_open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
    if (fd < 0)
        fd = 0; /* /init's stdio IS the console. */
    if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
        long tr;
        t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
        tr = w25_ioctl((int)fd, W25_TCSETS, &t);
        w25_ln_str(ln, "veridian-ldd guest: w25xz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static char logbuf[512];
    static unsigned char pkt[64];
    static struct w25bp_insn p42[2], p0[2];
    static struct w25bp_insn pbop[2], pjmp[3];
    unsigned int k, nk;
    unsigned long long v;
    long ma = -1, mh = -1, got = -1, pa = -1, pd = -1;
    long rc, r2, r3, r4, r5, r6;
    unsigned int rv = 0;
    int u = 0;
    /* stage verdicts the aggregate prints verbatim */
    int v_ini, v_arr, v_ams, v_agn, v_hsh, v_hfl, v_pin;
    int v_pnf, v_pld, v_prf, v_run, v_rfc, v_rfm, v_cls, v_cnt;
    /* the call ledger: bp= bpf doors, cl= closes */
    unsigned long n_bp = 0, n_cl = 0;
    union w25bp_attr aa;

    w25_ln_reset(&ln);
    hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_flush(&ln);
    if (!v_ini)
        fail(&ln, "ini");

    /* arr -- the ARRAY map roundtrip: create, update k0,
     * lookup k0 reads back the exact stored value. */
    ma = (n_bp++, w25bp_map_create(W25BP_MAP_TYPE_ARRAY, 4, 8, 16));
    k = 0;
    v = W25BP_ARRVAL;
    rc = (ma >= 0)
             ? (n_bp++, w25bp_update(ma, &k, &v, 0))
             : -1;
    v = 0;
    r2 = (ma >= 0)
             ? (n_bp++, w25bp_lookup(ma, &k, &v))
             : -1;
    v_arr = (ma >= 0 && rc == 0 && r2 == 0 && v == W25BP_ARRVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp arr fd=");
    w25bp_i64(&ln, ma);
    w25_ln_str(&ln, " u=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " l=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " v=");
    w25bp_hex16(&ln, v);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_arr);
    w25_ln_flush(&ln);
    if (!v_arr)
        fail(&ln, "arr");

    /* ams -- array slot semantics: unwritten k5 reads rc=0
     * zeros (arrays pre-instantiate every slot); k16 is out
     * of range -> -ENOENT; DELETE_ELEM on an array ->
     * -EINVAL (array slots cannot be deleted). */
    k = 5;
    v = 0xdeadbeefULL;
    rc = (n_bp++, w25bp_lookup(ma, &k, &v));
    k = 16;
    r2 = (n_bp++, w25bp_lookup(ma, &k, &v));
    k = 0;
    r3 = (n_bp++, w25bp_delete(ma, &k));
    v_ams = (rc == 0 && v == 0 && r2 == -W25BP_ENOENT &&
             r3 == -W25BP_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp ams l5=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " v5=");
    w25bp_hex16(&ln, v);
    w25_ln_str(&ln, " l16=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " d=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_ams);
    w25_ln_flush(&ln);
    if (!v_ams)
        fail(&ln, "ams");

    /* agn -- array GET_NEXT_KEY: NULL hands back slot 0;
     * k0 -> slot 1; the last index refuses -ENOENT; an
     * out-of-range key WRAPS to slot 0 (the array quirk --
     * getnext treats an out-of-range key as "start over"). */
    nk = 0xdeadbeef;
    rc = (n_bp++, w25bp_get_next(ma, 0, &nk));
    r2 = nk;
    k = 0;
    nk = 0xdeadbeef;
    r3 = (n_bp++, w25bp_get_next(ma, &k, &nk));
    r4 = nk;
    k = 15;
    nk = 0xdeadbeef;
    r5 = (n_bp++, w25bp_get_next(ma, &k, &nk));
    k = 16;
    nk = 0xdeadbeef;
    r6 = (n_bp++, w25bp_get_next(ma, &k, &nk));
    v_agn = (rc == 0 && r2 == 0 && r3 == 0 && r4 == 1 &&
             r5 == -W25BP_ENOENT && r6 == 0 && nk == 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp agn n0=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, "/");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " n1=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, "/");
    w25bp_i64(&ln, r4);
    w25_ln_str(&ln, " n15=");
    w25bp_i64(&ln, r5);
    w25_ln_str(&ln, " n16=");
    w25bp_i64(&ln, r6);
    w25_ln_str(&ln, "/");
    w25_ln_u32(&ln, nk);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_agn);
    w25_ln_flush(&ln);
    if (!v_agn)
        fail(&ln, "agn");

    /* hsh -- the HASH map roundtrip: create + update +
     * lookup reads back the stored value; GET_NEXT_KEY
     * NULL hands back the live key; DELETE removes it;
     * the second lookup refuses -ENOENT. */
    mh = (n_bp++, w25bp_map_create(W25BP_MAP_TYPE_HASH, 4, 8, 2));
    k = 0;
    v = W25BP_HSHVAL;
    rc = (mh >= 0)
             ? (n_bp++, w25bp_update(mh, &k, &v, 0))
             : -1;
    v = 0;
    r2 = (mh >= 0)
             ? (n_bp++, w25bp_lookup(mh, &k, &v))
             : -1;
    nk = 0xdeadbeef;
    r3 = (mh >= 0)
             ? (n_bp++, w25bp_get_next(mh, 0, &nk))
             : -1;
    r4 = (mh >= 0)
             ? (n_bp++, w25bp_delete(mh, &k))
             : -1;
    {
        unsigned long long v2 = 0;
        r5 = (mh >= 0)
                 ? (n_bp++, w25bp_lookup(mh, &k, &v2))
                 : -1;
    }
    v_hsh = (mh >= 0 && rc == 0 && r2 == 0 &&
             v == W25BP_HSHVAL && r3 == 0 && nk == 0 &&
             r4 == 0 && r5 == -W25BP_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp hsh fd=");
    w25bp_i64(&ln, mh);
    w25_ln_str(&ln, " u=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " l=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " v=");
    w25bp_hex16(&ln, W25BP_HSHVAL);
    w25_ln_str(&ln, " n=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, "/");
    w25_ln_u32(&ln, nk);
    w25_ln_str(&ln, " d=");
    w25bp_i64(&ln, r4);
    w25_ln_str(&ln, " l2=");
    w25bp_i64(&ln, r5);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_hsh);
    w25_ln_flush(&ln);
    if (!v_hsh)
        fail(&ln, "hsh");

    /* hfl -- hash bounds: refill k0 and add k1 (map now
     * at max_entries 2); k2's update refuses -E2BIG;
     * BPF_NOEXIST on live k0 refuses -EEXIST; delete of
     * absent k2 refuses -ENOENT. */
    k = 0;
    v = 1;
    rc = (n_bp++, w25bp_update(mh, &k, &v, 0));
    k = 1;
    r2 = (n_bp++, w25bp_update(mh, &k, &v, 0));
    k = 2;
    r3 = (n_bp++, w25bp_update(mh, &k, &v, 0));
    k = 0;
    r4 = (n_bp++, w25bp_update(mh, &k, &v,
                               W25BP_UPDATE_NOEXIST));
    k = 2;
    r5 = (n_bp++, w25bp_delete(mh, &k));
    v_hfl = (rc == 0 && r2 == 0 && r3 == -W25BP_E2BIG &&
             r4 == -W25BP_EEXIST && r5 == -W25BP_ENOENT);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp hfl u0=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " u1=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " u2=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, " unx=");
    w25bp_i64(&ln, r4);
    w25_ln_str(&ln, " d2=");
    w25bp_i64(&ln, r5);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_hfl);
    w25_ln_flush(&ln);
    if (!v_hfl)
        fail(&ln, "hfl");

    /* pin -- bpffs: mount the fs, OBJ_PIN the array map,
     * OBJ_GET hands back a SECOND fd to the same object --
     * a lookup through it reads the stored value. */
    rc = w25_mount("bpf", W25BP_FS, "bpf", 0);
    r2 = (rc == 0)
             ? (n_bp++, w25bp_obj_pin(ma, W25BP_PIN))
             : -1;
    got = (r2 == 0)
              ? (n_bp++, w25bp_obj_get(W25BP_PIN))
              : -1;
    k = 0;
    v = 0;
    r3 = (got >= 0)
             ? (n_bp++, w25bp_lookup(got, &k, &v))
             : -1;
    v_pin = (rc == 0 && r2 == 0 && got >= 0 && r3 == 0 &&
             v == W25BP_ARRVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp pin m=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " p=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " g=");
    w25bp_i64(&ln, got);
    w25_ln_str(&ln, " l=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, " v=");
    w25bp_hex16(&ln, v);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pin);
    w25_ln_flush(&ln);
    if (!v_pin)
        fail(&ln, "pin");

    /* pnf -- pin-path refusals: OBJ_GET on a missing path
     * -> -ENOENT; a second OBJ_PIN on the taken path ->
     * -EEXIST. */
    rc = (n_bp++, w25bp_obj_get("/bpffs/no-such"));
    r2 = (n_bp++, w25bp_obj_pin(ma, W25BP_PIN));
    v_pnf = (rc == -W25BP_ENOENT && r2 == -W25BP_EEXIST);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp pnf g=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " p=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pnf);
    w25_ln_flush(&ln);
    if (!v_pnf)
        fail(&ln, "pnf");

    /* pld -- PROG_LOAD: two clean two-insn programs (r0=42
     * and r0=0) both verify and hand back fds. */
    p42[0] = w25bp_mov64imm(0, 42);
    p42[1] = w25bp_exit();
    p0[0] = w25bp_mov64imm(0, 0);
    p0[1] = w25bp_exit();
    pa = (n_bp++, w25bp_prog_load(p42, 2, logbuf,
                                  sizeof(logbuf)));
    pd = (n_bp++, w25bp_prog_load(p0, 2, logbuf,
                                  sizeof(logbuf)));
    v_pld = (pa >= 0 && pd >= 0);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp pld a=");
    w25bp_i64(&ln, pa);
    w25_ln_str(&ln, " d=");
    w25bp_i64(&ln, pd);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_pld);
    w25_ln_flush(&ln);
    if (!v_pld)
        fail(&ln, "pld");

    /* prf -- verifier refusals: opcode 0xff is no such
     * insn class -> -EINVAL; ja +5 past the 3-insn end ->
     * -EINVAL. */
    pbop[0] = w25bp_badop();
    pbop[1] = w25bp_exit();
    pjmp[0] = w25bp_mov64imm(0, 0);
    pjmp[1] = w25bp_ja(5);
    pjmp[2] = w25bp_exit();
    rc = (n_bp++, w25bp_prog_load(pbop, 2, logbuf,
                                  sizeof(logbuf)));
    r2 = (n_bp++, w25bp_prog_load(pjmp, 3, logbuf,
                                  sizeof(logbuf)));
    v_prf = (rc == -W25BP_EINVAL && r2 == -W25BP_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp prf b=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " j=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_prf);
    w25_ln_flush(&ln);
    if (!v_prf)
        fail(&ln, "prf");

    /* run -- PROG_TEST_RUN on a fake ctx: the programs
     * actually execute -- the 42-program's retval comes
     * back 42, the 0-program's 0. A TEST_RUN aimed at a
     * map fd refuses -EINVAL (wrong object kind). */
    {
        int i;
        for (i = 0; i < 64; i++)
            pkt[i] = 0xaa;
    }
    rv = 0xdead;
    rc = (pa >= 0)
             ? (n_bp++, w25bp_test_run(pa, pkt, 64, &rv))
             : -1;
    r2 = rv;
    rv = 0xdead;
    r3 = (pd >= 0)
             ? (n_bp++, w25bp_test_run(pd, pkt, 64, &rv))
             : -1;
    r4 = rv;
    r5 = (n_bp++, w25bp_test_run(ma, pkt, 64, &rv));
    v_run = (rc == 0 && r2 == 42 && r3 == 0 && r4 == 0 &&
             r5 == -W25BP_EINVAL);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp run a=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, "/");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " d=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, "/");
    w25bp_i64(&ln, r4);
    w25_ln_str(&ln, " m=");
    w25bp_i64(&ln, r5);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_run);
    w25_ln_flush(&ln);
    if (!v_run)
        fail(&ln, "run");

    /* rfc -- call-shape refusals: unknown cmd 999 ->
     * -EINVAL; a NULL uattr pointer -> -EFAULT; an attr
     * size over PAGE_SIZE -> -E2BIG. */
    w25bp_azero(&aa);
    rc = (n_bp++, w25bp_bpf(999, &aa, sizeof(aa)));
    r2 = (n_bp++, w25bp_bpf(W25BP_MAP_CREATE, 0,
                            sizeof(aa)));
    w25bp_azero(&aa);
    aa.create.map_type = W25BP_MAP_TYPE_ARRAY;
    aa.create.key_size = 4;
    aa.create.value_size = 8;
    aa.create.max_entries = 4;
    r3 = (n_bp++, w25bp_bpf(W25BP_MAP_CREATE, &aa, 99999));
    v_rfc = (rc == -W25BP_EINVAL && r2 == -W25BP_EFAULT &&
             r3 == -W25BP_E2BIG);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp rfc c=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " n=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " s=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rfc);
    w25_ln_flush(&ln);
    if (!v_rfc)
        fail(&ln, "rfc");

    /* rfm -- map-arg refusals: map_type 999, key_size 0,
     * max_entries 0 all -> -EINVAL; a bogus update-flags
     * word -> -EINVAL; LOOKUP on fd -1 -> -EBADF. */
    rc = (n_bp++, w25bp_map_create(999, 4, 8, 4));
    r2 = (n_bp++, w25bp_map_create(W25BP_MAP_TYPE_ARRAY,
                                   0, 8, 4));
    r3 = (n_bp++, w25bp_map_create(W25BP_MAP_TYPE_ARRAY,
                                   4, 8, 0));
    k = 0;
    v = 1;
    r4 = (n_bp++, w25bp_update(ma, &k, &v, 999));
    v = 0;
    r5 = (n_bp++, w25bp_lookup(-1, &k, &v));
    v_rfm = (rc == -W25BP_EINVAL && r2 == -W25BP_EINVAL &&
             r3 == -W25BP_EINVAL && r4 == -W25BP_EINVAL &&
             r5 == -W25BP_EBADF);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp rfm t=");
    w25bp_i64(&ln, rc);
    w25_ln_str(&ln, " k=");
    w25bp_i64(&ln, r2);
    w25_ln_str(&ln, " m=");
    w25bp_i64(&ln, r3);
    w25_ln_str(&ln, " f=");
    w25bp_i64(&ln, r4);
    w25_ln_str(&ln, " d=");
    w25bp_i64(&ln, r5);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_rfm);
    w25_ln_flush(&ln);
    if (!v_rfm)
        fail(&ln, "rfm");

    /* cls -- teardown: close the five live fds (array,
     * hash, pinned-fd, both progs) + unlinkat the bpffs
     * pin. u= counts rc==0 ops. */
    u = 0;
    if (ma >= 0) {
        if ((n_cl++, w25_close((int)ma)) == 0)
            u++;
    }
    if (mh >= 0) {
        if ((n_cl++, w25_close((int)mh)) == 0)
            u++;
    }
    if (got >= 0) {
        if ((n_cl++, w25_close((int)got)) == 0)
            u++;
    }
    if (pa >= 0) {
        if ((n_cl++, w25_close((int)pa)) == 0)
            u++;
    }
    if (pd >= 0) {
        if ((n_cl++, w25_close((int)pd)) == 0)
            u++;
    }
    if (w25bp_unlinkat(W25BP_PIN) == 0)
        u++;
    v_cls = (u == 6);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp cls u=");
    w25_ln_u32(&ln, (unsigned long)u);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        fail(&ln, "cls");

    /* cnt -- the call ledger: every bpf() door and every
     * close this leg issued. */
    v_cnt = (n_bp == 41 && n_cl == 5);
    w25_ln_str(&ln, "veridian-ldd guest: w25bp cnt bp=");
    w25_ln_u32(&ln, n_bp);
    w25_ln_str(&ln, " cl=");
    w25_ln_u32(&ln, n_cl);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);
    if (!v_cnt)
        fail(&ln, "cnt");

    /* all -- the aggregate: every stage verdict re-printed
     * verbatim, ok=1 when the whole chain measured clean. */
    w25_ln_str(&ln, "veridian-ldd guest: w25bp all ini=");
    w25_ln_u32(&ln, (unsigned long)v_ini);
    w25_ln_str(&ln, " arr=");
    w25_ln_u32(&ln, (unsigned long)v_arr);
    w25_ln_str(&ln, " ams=");
    w25_ln_u32(&ln, (unsigned long)v_ams);
    w25_ln_str(&ln, " agn=");
    w25_ln_u32(&ln, (unsigned long)v_agn);
    w25_ln_str(&ln, " hsh=");
    w25_ln_u32(&ln, (unsigned long)v_hsh);
    w25_ln_str(&ln, " hfl=");
    w25_ln_u32(&ln, (unsigned long)v_hfl);
    w25_ln_str(&ln, " pin=");
    w25_ln_u32(&ln, (unsigned long)v_pin);
    w25_ln_str(&ln, " pnf=");
    w25_ln_u32(&ln, (unsigned long)v_pnf);
    w25_ln_str(&ln, " pld=");
    w25_ln_u32(&ln, (unsigned long)v_pld);
    w25_ln_str(&ln, " prf=");
    w25_ln_u32(&ln, (unsigned long)v_prf);
    w25_ln_str(&ln, " run=");
    w25_ln_u32(&ln, (unsigned long)v_run);
    w25_ln_str(&ln, " rfc=");
    w25_ln_u32(&ln, (unsigned long)v_rfc);
    w25_ln_str(&ln, " rfm=");
    w25_ln_u32(&ln, (unsigned long)v_rfm);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, 1);
    w25_ln_flush(&ln);

    park();
}

/* _start: /init entry -- the kernel jumps here with no libc. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
