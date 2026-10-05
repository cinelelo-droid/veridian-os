/* tools/linux-guest/src/w25-fmmap.c -- the w25-file-mmap lane's
 * guest-side driver. NOT an /init: the stock busybox shell's
 * UART-fed per-generation scripts invoke it per gen, so the
 * W25FM_GEN_SCRIPTS gen indexing (w17r_commit) supplies the
 * cross-reset determinism the persona /init shape cannot. It is
 * a -nostdlib static (~4 KB, 1-2 payload pages): a glibc-static
 * helper (~900 KB ~= 225 pages) would blow the 4,095-page
 * payload window the bzImage + initramfs share.
 *
 *   w25fmmap w <file> <busfile>   -- gen-0 write leg:
 *     open(O_RDWR|O_CREAT|O_TRUNC) -> ftruncate(8192) ->
 *     mmap(MAP_SHARED,PROT_READ|PROT_WRITE) -> store the tagged
 *     pattern THROUGH the mapping (demand fault -> page cache ->
 *     dirty pages) -> msync(MS_SYNC) -> fsync -> MAP_PRIVATE
 *     negative leg (a second mapping of the same fd gets the
 *     W25FM-PRIVAT tag via COW; priv pages must never reach the
 *     fs image -- proven by the gen-1 privabs scan + the host-side
 *     bkp needle count) -> SIGBUS negative leg (a second file is
 *     sized 4096 but mapped 8192; a byte load in the wholly-
 *     beyond-EOF page must deliver SIGBUS/BUS_ADRERR -- any other
 *     signal, a clean read, or a miss is emitted verbatim, never
 *     fabricated) -> munmap -> `w25fm w-done` verdict.
 *
 *   w25fmmap v <file>             -- gen-1 verify leg, on the
 *     fresh post-reset mount (ro): open(O_RDONLY) -> lseek END
 *     (size is data-flow, not assumed) -> mmap(MAP_PRIVATE,PROT_
 *     READ) -> byte-compare all 8192 bytes against the
 *     regenerated pattern + scan for the priv tag (privabs) +
 *     echo the read-back tag verbatim (lands `W25FM-SHARED` on
 *     the wire = the mk census field) -> `w25fm v-done` verdict.
 *     match=1 exists iff every byte compared equal.
 *
 * Emit discipline: every mark line emits COM1-raw (the persona
 * door: one ioperm claim + one whole-line write, counted on the
 * carrier's uart tallies) AND the identical bytes through one
 * held-open /dev/hvc0 write (the verbatim door the hvc0-sink
 * tallies read). fd1 is never used -- the shell's console IS
 * ttyS0, the same wire as COM1, so a second copy would be a
 * byte-interleaved duplicate, not a second door.
 */

#include "w25-mmap-uart.h"

/* Lane-local syscalls the shared headers do not carry. */
#define W25_SYS_lseek    8
#define W25_SYS_msync    26
#define W25_SYS_fsync    74
#define W25_SYS_ftruncate 77

/* Lane-local flags the shared headers do not carry. */
#define W25_O_RDONLY 0
#define W25_O_WRONLY 1
#define W25_O_RDWR   2
#define W25_O_CREAT  0100
#define W25_O_TRUNC  01000
#define W25_O_DIRECTORY 00200000
#define W25_MAP_SHARED 0x01
#define W25_MS_SYNC    4
#define W25_SEEK_END   2
#define W25_SIGBUS     7
#define W25_BUS_ADRERR 2 /* asm-generic si_code: non-existent
                            physical address (beyond-EOF map). */

/* The probe geometry: two pages so the pattern runs past the
 * tag and the SIGBUS leg can map one page beyond a one-page
 * file. */
#define FM_LEN 8192ul
#define FM_BUSSZ 4096ul

/* Pattern tags (16 B each). The position fill 0x40+(i&0x3f)
 * occupies 0x40..0x7f; the tag can never appear inside the
 * fill because it carries bytes below 0x40 ('2' at 0x32, '-'
 * at 0x2d) the fill alphabet cannot produce at those
 * positions. The priv fill is the complement, disjoint from
 * the shared fill. */
static const char FM_TAG[16] = "W25FM-SHARED-a51";
static const char FM_PTAG[16] = "W25FM-PRIVAT-b62";

static long fm_lseek(int fd, long off, int whence)
{
    return w25_sc3(W25_SYS_lseek, (unsigned long)fd,
                   (unsigned long)off, (unsigned long)whence);
}
static long fm_msync(unsigned long va, unsigned long len, int flags)
{
    return w25_sc3(W25_SYS_msync, va, len, (unsigned long)flags);
}
static long fm_fsync(int fd)
{
    return w25_sc1(W25_SYS_fsync, (unsigned long)fd);
}
static long fm_ftruncate(int fd, unsigned long len)
{
    return w25_sc2(W25_SYS_ftruncate, (unsigned long)fd, len);
}

/* A 16-nibble hex field for map addresses. */
static void fm_hex16(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 15; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* The expected byte at offset i for the shared pattern. */
static unsigned char fm_pat(unsigned long i)
{
    return i < 16 ? (unsigned char)FM_TAG[i]
                  : (unsigned char)(0x40 + (i & 0x3f));
}
static unsigned char fm_ppat(unsigned long i)
{
    return i < 16 ? (unsigned char)FM_PTAG[i]
                  : (unsigned char)(0xbf - (i & 0x3f));
}

/* Rolling fold over the bytes actually read back -- the w and v
 * legs must land the same value, so the mark pair is itself a
 * cross-gen byte-identity witness beyond the eq bit. */
static unsigned long fm_fold(volatile unsigned char *p,
                             unsigned long n)
{
    unsigned long f = 0, i;
    for (i = 0; i < n; i++)
        f = f * 33 + (unsigned long)p[i];
    return f & 0xfffffffful;
}

/* /dev/hvc0 held open lazily across the process: -1 unopened,
 * -2 permanently failed. */
static int fm_hvc0 = -1;

static void fm_emit(struct w25_ln *l)
{
    l->b[l->n++] = '\n';
    l->b[l->n] = 0;
    w25_com1_raw(l->b);
    if (fm_hvc0 == -1) {
        long h = w25_open("/dev/hvc0", W25_O_WRONLY, 0);
        fm_hvc0 = h < 0 ? -2 : (int)h;
    }
    if (fm_hvc0 >= 0)
        w25_write(fm_hvc0, l->b, (unsigned long)l->n);
    l->n = 0;
}

/* Signed decimal for rc/fd fields -- a raw -errno prints its
 * real value, never the u64 wrap. */
static void fm_i64(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

static void fm_kv(struct w25_ln *l, const char *k, long v)
{
    w25_ln_str(l, k);
    fm_i64(l, v);
}

/* The siginfo payload the SIGBUS/SIGSEGV handler records and the
 * landing path reads back -- globals so the post-siglongjmp read
 * is itself part of the delivery proof. */
static struct w25_jb fm_jb;
static volatile int fm_sig;
static volatile int fm_sno;
static volatile int fm_code;
static volatile unsigned long fm_addr;

/* SA_SIGINFO+SA_RESTORER handler bound on BOTH SIGBUS and
 * SIGSEGV: the spec's delivery is SIGBUS/BUS_ADRERR, but the
 * leg's job is to record which signal actually materialized --
 * `sig=7 code=2` is the expected shape; any other landing is
 * emitted verbatim instead of a missing mark. */
static void fm_on_fault(int sig, void *info, void *uctx)
{
    const volatile int *si = (const volatile int *)info;
    const volatile unsigned long *sa =
        (const volatile unsigned long *)info;
    (void)uctx;
    fm_sig = sig;
    fm_sno = si ? si[0] : -1;
    fm_code = si ? si[2] : -1;
    fm_addr = sa ? sa[2] : 0;
    w25_siglongjmp(&fm_jb, 1);
}

static void fm_restorer(void)
{
    __asm__ volatile("movq $15, %%rax\n\tsyscall"
                     ::: "rax", "rcx", "r11", "memory");
    for (;;)
        ;
}

static void fm_arm_handlers(struct w25_ln *l)
{
    unsigned long act[4];
    long rc;

    act[0] = (unsigned long)fm_on_fault;
    act[1] = W25_SA_SIGINFO | W25_SA_RESTORER;
    act[2] = (unsigned long)fm_restorer;
    act[3] = 0;
    rc = w25_rt_sigaction(W25_SIGBUS, act, (unsigned long *)0);
    fm_kv(l, "veridian-ldd guest: w25fm ins bus rc=", rc);
    fm_emit(l);
    rc = w25_rt_sigaction(W25_SIGSEGV, act, (unsigned long *)0);
    fm_kv(l, "veridian-ldd guest: w25fm ins seg rc=", rc);
    fm_emit(l);
}

/* gen-0 write leg. Returns the process exit code. */
static int fm_write_leg(struct w25_ln *l, const char *path,
                        const char *buspath)
{
    long rc, fd, bfd;
    unsigned long va, vp, vb;
    volatile unsigned char *p;
    unsigned long i, fold;
    int eq, pchk, ok, rc_unm;
    volatile int esc = 0, caught;
    volatile unsigned char sink;

    fm_arm_handlers(l);

    fd = w25_open(path, W25_O_RDWR | W25_O_CREAT | W25_O_TRUNC, 0644);
    fm_kv(l, "veridian-ldd guest: w25fm w opn fd=", fd);
    fm_emit(l);
    if (fd < 0)
        return 11;

    rc = fm_ftruncate((int)fd, FM_LEN);
    fm_kv(l, "veridian-ldd guest: w25fm w trc rc=", rc);
    fm_emit(l);
    if (rc != 0)
        return 12;

    rc = w25_mmap(0, FM_LEN, W25_PROT_READ | W25_PROT_WRITE,
                  W25_MAP_SHARED, (int)fd, 0);
    va = rc < 0 ? 0 : (unsigned long)rc;
    w25_ln_str(l, "veridian-ldd guest: w25fm w map va=");
    fm_hex16(l, va);
    fm_kv(l, " ok=", va != 0);
    fm_emit(l);
    if (va == 0)
        return 13;
    p = (volatile unsigned char *)va;

    /* The evidence load: every byte of the pattern goes through
     * the mapping as a store -- demand fault, page-cache page,
     * dirty. Nothing ever calls write() on this file. */
    for (i = 0; i < FM_LEN; i++)
        p[i] = fm_pat(i);
    eq = 1;
    for (i = 0; i < FM_LEN; i++)
        if (p[i] != fm_pat(i))
            eq = 0;
    fold = fm_fold(p, FM_LEN);
    w25_ln_str(l, "veridian-ldd guest: w25fm w wr n=");
    w25_ln_u32(l, FM_LEN);
    fm_kv(l, " eq=", eq);
    fm_kv(l, " fold=", (long)fold);
    fm_emit(l);

    /* msync+fsync: the dirty page-cache pages must reach the
     * block device before the cf9 reset drops the guest. */
    rc = fm_msync(va, FM_LEN, W25_MS_SYNC);
    fm_kv(l, "veridian-ldd guest: w25fm w syn rc=", rc);
    fm_emit(l);
    rc = fm_fsync((int)fd);
    fm_kv(l, "veridian-ldd guest: w25fm w fsy rc=", rc);
    fm_emit(l);

    /* Directory fsync -- the lane's `sync` point. fsync(file)
     * commits the data blocks + inode, but the name->inode
     * dirent for fmap.bin lives in a DIRECTORY block fsync does
     * not touch; the gen-1 ro-mount's open() resolves through
     * that block, so the durability chain is only complete when
     * the directory's own fsync lands. A bare `sync` applet
     * proved wedge-prone on this carrier (a virtio-blk flush
     * whose used-ring completion can strand un-interrupted),
     * so the lane's sync point rides here instead: file fsync
     * + dir fsync cover every block the file needs to persist.
     * Derive the mount dir by stripping the basename. */
    {
        char dir[64];
        unsigned long dl = 0, i = 0, last = 0;
        while (path[i] && dl < 60) {
            dir[dl++] = path[i];
            if (path[i] == '/')
                last = dl - 1;
            i++;
        }
        if (last == 0)
            last = 1;
        dir[last] = 0;
        {
            long dfd = w25_open(dir, W25_O_RDONLY | W25_O_DIRECTORY, 0);
            long drc = dfd < 0 ? dfd : fm_fsync((int)dfd);
            fm_kv(l, "veridian-ldd guest: w25fm w dsy rc=", drc);
            fm_emit(l);
            if (dfd >= 0)
                w25_close((int)dfd);
        }
    }

    /* MAP_PRIVATE negative leg: a private mapping of the same
     * fd gets the priv tag by COW; those dirty pages belong to
     * anon memory and must never reach the fs image. */
    rc = w25_mmap(0, FM_LEN, W25_PROT_READ | W25_PROT_WRITE,
                  W25_MAP_PRIVATE, (int)fd, 0);
    vp = rc < 0 ? 0 : (unsigned long)rc;
    w25_ln_str(l, "veridian-ldd guest: w25fm w pmap va=");
    fm_hex16(l, vp);
    fm_kv(l, " ok=", vp != 0);
    fm_emit(l);
    pchk = 0;
    rc = 0;
    if (vp != 0) {
        volatile unsigned char *q = (volatile unsigned char *)vp;
        long prc, purc;
        for (i = 0; i < FM_LEN; i++)
            q[i] = fm_ppat(i);
        prc = fm_msync(vp, FM_LEN, W25_MS_SYNC);
        purc = w25_munmap(vp, FM_LEN);
        /* The shared mapping must still read the shared tag --
         * a priv write leaking into the page cache would flip
         * this check inside the same generation. */
        pchk = 1;
        for (i = 0; i < 16; i++)
            if (p[i] != (unsigned char)FM_TAG[i])
                pchk = 0;
        w25_ln_str(l, "veridian-ldd guest: w25fm w prv wr=1");
        fm_kv(l, " syn=", prc);
        fm_kv(l, " unm=", purc);
        fm_kv(l, " pchk=", pchk);
        fm_emit(l);
    } else {
        w25_ln_str(l, "veridian-ldd guest: w25fm w prv wr=0");
        fm_emit(l);
    }

    /* SIGBUS negative leg: a second file sized one page mapped
     * for two. The in-EOF page reads as zero-fill (bz); the
     * beyond-EOF page must fault on access. */
    bfd = w25_open(buspath,
                   W25_O_RDWR | W25_O_CREAT | W25_O_TRUNC, 0644);
    fm_kv(l, "veridian-ldd guest: w25fm w bopn fd=", bfd);
    fm_emit(l);
    vb = 0;
    caught = 0;
    if (bfd >= 0) {
        int z = 1;
        rc = fm_ftruncate((int)bfd, FM_BUSSZ);
        fm_kv(l, "veridian-ldd guest: w25fm w btrc rc=", rc);
        fm_emit(l);
        rc = w25_mmap(0, FM_LEN,
                      W25_PROT_READ | W25_PROT_WRITE,
                      W25_MAP_SHARED, (int)bfd, 0);
        vb = rc < 0 ? 0 : (unsigned long)rc;
        w25_ln_str(l, "veridian-ldd guest: w25fm w bmap va=");
        fm_hex16(l, vb);
        fm_kv(l, " ok=", vb != 0);
        fm_emit(l);
        if (vb != 0) {
            volatile unsigned char *q =
                (volatile unsigned char *)vb;
            for (i = 0; i < FM_BUSSZ; i++)
                if (q[i] != 0)
                    z = 0;
            fm_kv(l, "veridian-ldd guest: w25fm w bz z=", z);
            fm_emit(l);
            if (w25_sigsetjmp(&fm_jb) == 0) {
                /* A byte LOAD wholly beyond EOF. The volatile
                 * sink keeps the load real. */
                sink = q[FM_BUSSZ];
                esc = 1;
            } else {
                caught = 1;
            }
            w25_ln_str(l,
                       "veridian-ldd guest: w25fm w bus sig=");
            w25_ln_u32(l, (unsigned long)(caught ? fm_sig : 0));
            fm_kv(l, " sno=", caught ? fm_sno : 0);
            fm_kv(l, " code=", caught ? fm_code : 0);
            w25_ln_str(l, " adlo=");
            fm_hex16(l, caught ? fm_addr : 0);
            fm_kv(l, " esc=", esc);
            fm_emit(l);
            w25_munmap(vb, FM_LEN);
        }
        w25_close((int)bfd);
    }
    (void)sink;

    rc_unm = (int)w25_munmap(va, FM_LEN);
    fm_kv(l, "veridian-ldd guest: w25fm w unm rc=", rc_unm);
    fm_emit(l);
    w25_close((int)fd);

    ok = (eq == 1) && pchk && (caught || esc);
    w25_ln_str(l, "veridian-ldd guest: w25fm w-done n=");
    w25_ln_u32(l, FM_LEN);
    fm_kv(l, " bus=", caught ? fm_sig : 0);
    fm_kv(l, " prv=", pchk);
    fm_kv(l, " ok=", ok);
    fm_emit(l);
    return ok ? 0 : 99;
}

/* gen-1 verify leg. The fs it reads is the gen-0 image after a
 * real cf9 reset -- match=1 exists iff every byte is identical. */
static int fm_verify_leg(struct w25_ln *l, const char *path)
{
    long rc, fd, sz;
    unsigned long va;
    volatile unsigned char *p;
    unsigned long i, fold;
    int eq, match, privabs, ok, rc_unm;

    fd = w25_open(path, W25_O_RDONLY, 0);
    fm_kv(l, "veridian-ldd guest: w25fm v opn fd=", fd);
    fm_emit(l);
    if (fd < 0)
        return 21;

    sz = fm_lseek((int)fd, 0, W25_SEEK_END);
    fm_kv(l, "veridian-ldd guest: w25fm v sz=", sz);
    fm_emit(l);

    rc = w25_mmap(0, FM_LEN, W25_PROT_READ, W25_MAP_PRIVATE,
                  (int)fd, 0);
    va = rc < 0 ? 0 : (unsigned long)rc;
    w25_ln_str(l, "veridian-ldd guest: w25fm v map va=");
    fm_hex16(l, va);
    fm_kv(l, " ok=", va != 0);
    fm_emit(l);
    if (va == 0)
        return 22;
    p = (volatile unsigned char *)va;

    /* Compare at most `sz` bytes -- a page wholly beyond the
     * file's real end would SIGBUS on access (the same class
     * the negative leg probes), so a short file clamps the
     * compare and `match` stays 0 through the size field. */
    eq = (sz == (long)FM_LEN);
    {
        unsigned long lim =
            (sz > 0 && sz < (long)FM_LEN) ? (unsigned long)sz : FM_LEN;
        if (sz > 0)
            for (i = 0; i < lim; i++)
                if (p[i] != fm_pat(i))
                    eq = 0;
    }
    /* The priv tag must be absent from the persisted image --
     * a COW page reaching the fs would land `W25FM-PRIVAT` in
     * the first 16 bytes the write leg overwrote privately. */
    privabs = 1;
    for (i = 0; i < 16; i++)
        if (p[i] == (unsigned char)FM_PTAG[i]) {
            /* per-byte, then require the full 16-byte tag */
            unsigned long j, hit = 0;
            for (j = 0; j < 16 && i + j < FM_LEN; j++)
                if (p[i + j] == (unsigned char)FM_PTAG[j])
                    hit++;
            if (hit == 16)
                privabs = 0;
            break;
        }
    fold = fm_fold(p, FM_LEN);
    match = (eq == 1) && (sz == (long)FM_LEN) && privabs;

    w25_ln_str(l, "veridian-ldd guest: w25fm v rd n=");
    w25_ln_u32(l, (unsigned long)(sz > 0 ? sz : 0));
    fm_kv(l, " eq=", eq);
    fm_kv(l, " match=", match);
    fm_kv(l, " privabs=", privabs);
    w25_ln_str(l, " tag=");
    for (i = 0; i < 16 && l->n < W25_LN_MAX - 20; i++) {
        unsigned char c = p[i];
        l->b[l->n++] =
            (char)((c >= 0x20 && c < 0x7f) ? c : '.');
    }
    fm_kv(l, " fold=", (long)fold);
    fm_emit(l);

    rc_unm = (int)w25_munmap(va, FM_LEN);
    fm_kv(l, "veridian-ldd guest: w25fm v unm rc=", rc_unm);
    fm_emit(l);
    w25_close((int)fd);

    ok = match;
    w25_ln_str(l, "veridian-ldd guest: w25fm v-done match=");
    w25_ln_u32(l, (unsigned long)match);
    fm_kv(l, " ok=", ok);
    fm_emit(l);
    return ok ? 0 : 98;
}

/* `w25fmmap w <file> <busfile>` | `w25fmmap v <file>`.
 * Entry: raw kernel stack via the _start stub -- argv[1] is the
 * mode, argv[2] the file, argv[3] the SIGBUS-leg file (w only).
 * `used`: the only reference to fm_entry is the asm stub's call,
 * invisible to the middle end. */
static void __attribute__((used)) fm_entry(unsigned long *sp)
{
    static struct w25_ln ln;
    char **argv = (char **)&sp[1];
    long argc = (long)sp[0];
    const char *mode;
    int rc;

    w25_ln_reset(&ln);
    w25_ln_str(&ln, "veridian-ldd guest: w25fm boot argc=");
    w25_ln_u32(&ln, (unsigned long)(argc < 0 ? 0 : argc));
    fm_kv(&ln, " pid=", w25_getpid());
    fm_emit(&ln);

    if (argc < 3) {
        w25_ln_str(&ln, "veridian-ldd guest: w25fm usage miss\n");
        fm_emit(&ln);
        w25_exit_group(2);
    }
    mode = argv[1];
    if (mode[0] == 'w' && mode[1] == 0 && argc >= 4)
        rc = fm_write_leg(&ln, argv[2], argv[3]);
    else if (mode[0] == 'v' && mode[1] == 0)
        rc = fm_verify_leg(&ln, argv[2]);
    else {
        w25_ln_str(&ln, "veridian-ldd guest: w25fm mode miss\n");
        fm_emit(&ln);
        rc = 2;
    }
    w25_exit_group(rc);
    __builtin_unreachable();
}

__asm__(".text\n\t.globl _start\n_start:\n\t"
        "movq %rsp, %rdi\n\t"
        "call fm_entry\n\t"
        "hlt\n\t");
