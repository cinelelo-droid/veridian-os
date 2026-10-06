/* w25-openat2-init -- the guest-side openat2(2) RESOLVE_*
 * path-resolution driver for the w25-openat2 lane. Runs as
 * /init inside the packed cpio (the w25 family precedent: a
 * tiny static -nostdlib persona, no busybox), driving the
 * guest kernel's openat2 door FOR ITSELF end to end -- prior
 * legs opened paths only through classic open/openat (the
 * resolve=0 semantics openat2 shares); the resolve-mask
 * variants were never the measured thing:
 *
 *   set  filesystem setup on the writable rootfs: mkdir /jail,
 *        create /o2real.txt ("O2") + /jail/inner.txt ("I"),
 *        and the two-hop symlink chain /o2l2 -> /o2l1 ->
 *        /o2real.txt -- abort-capable: a setup failure posts
 *        `w25o2 fail set` and parks (the counted mark emits
 *        only after the rc check, so a fail line can never
 *        masquerade as its stage)
 *   oa2  the nr-437 presence probe: openat2(AT_FDCWD,
 *        "/o2real.txt", resolve=0) must mint a real fd; a
 *        -ENOSYS/-EPERM refusal posts `w25o2 bnd rc=<neg>` and
 *        parks -- the honest bound, never a fabricated pass
 *   bas  the resolve=0 baseline: openat2 through the symlink
 *        chain /o2l2 mints a real fd and reads the "O2" bytes
 *        verbatim -- the same walk classic open performs;
 *        the minted fd stays open for the nml leg's
 *        /proc/self/fd/N target
 *   nsl  RESOLVE_NO_SYMLINKS on the same /o2l2 chain path:
 *        the walk refuses the first symlink hop -> -ELOOP
 *        verbatim (the resolve=0 contrast already landed in
 *        `bas`)
 *   xdv  RESOLVE_NO_XDEV on /dev/null: the walk crosses the
 *        rootfs -> devtmpfs boundary at /dev -> -EXDEV
 *        verbatim; the resolve=0 contrast mints the fd
 *   irt  RESOLVE_IN_ROOT on a /jail dirfd: "../../inner.txt"
 *        would escape the jail root -- IN_ROOT clamps `..` AT
 *        the root so the walk lands /jail/inner.txt (fd, the
 *        "I" byte); the resolve=0 contrast escapes to
 *        /inner.txt and answers -ENOENT verbatim
 *   nml  RESOLVE_NO_MAGICLINKS on /proc/self/fd/<kfd>: the
 *        proc-fd magic link is refused -> -ELOOP verbatim;
 *        the resolve=0 contrast re-opens through it
 *   inv  refusal bounds: an unknown resolve bit (0x40) ->
 *        -EINVAL verbatim; an oversized open_how (usize 40 >
 *        24) with a NON-ZERO extension tail -> -E2BIG
 *        verbatim (copy_struct_from_user's zero-tail rule)
 *   all  aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25oz`
 * prefix. Single process -- no fork, no emit gate. Wire order
 * is the causal order:
 *
 *   init < set < oa2 < bas < nsl < xdv < irt < nml < inv < all
 */
#include "w25-openat2-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25oz` prefix so a garbled byte can never
 * bend the leg's per-stage census. The devtmpfs mount doubles as
 * the xdv leg's mount-boundary target. */
static void hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25oz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25oz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25oz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25oz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -ELOOP/-EXDEV/
 * -ENOENT/-EINVAL/-E2BIG returns ARE the evidence, so they print
 * verbatim (-40/-18/-2/-22/-7). */
static void oa2_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* An openat2-door refusal is the honest bound: print the verbatim
 * rc under the `bnd` mark and park -- the lane records the
 * refusal, never a fabricated stage pass. */
static void bound_and_park(struct w25_ln *ln, long rc)
{
    w25_ln_str(ln, "veridian-ldd guest: w25o2 bnd rc=");
    oa2_ln_long(ln, rc);
    w25_ln_flush(ln);
    park();
}

static int w25o2_refused(long rc)
{
    return rc == -W25_ENOSYS || rc == -W25_EPERM;
}

/* Append the decimal form of `v` at *s (single-writer small
 * formatter for the /proc/self/fd/<fd> path; fds stay < 100). */
static void oa2_dec(char **s, unsigned long v)
{
    char t[8];
    int i = 0;
    while (v) {
        t[i++] = (char)('0' + (v % 10));
        v /= 10;
    }
    while (i)
        *(*s)++ = t[--i];
}

void w25_main(void)
{
    static struct w25_ln ln;
    struct w25_open_how how;
    char rd[8];
    long mk, f1, w1, f2, w2, l1, l2;
    long prb, kfd, r, r0, jfd, jrc, jn, rc2;
    long n;
    int b;
    int set_ok, oa2_ok, bas_ok, nsl_ok, xdv_ok, irt_ok, nml_ok;
    int inv_ok;
    int ok;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25o2 ini pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- set leg: the filesystem setup ----------------------------
     * The rootfs the cpio unpacks into is writable (the
     * w25-chroot-pivot precedent): mkdir /jail (the IN_ROOT
     * jail), create /o2real.txt carrying "O2" + /jail/inner.txt
     * carrying "I" (the byte contrast between a clamped and an
     * escaped walk), and the two-hop symlink chain
     * /o2l2 -> /o2l1 -> /o2real.txt. Every rc is recorded; a
     * structural failure posts `w25o2 fail set` and parks. */
    mk = w25_mkdir("/jail", 0755);
    f1 = w25_open("/o2real.txt", O_WRONLY | O_CREAT | O_TRUNC, 0644);
    w1 = -1;
    if (f1 >= 0) {
        w1 = w25_write((int)f1, "O2", 2);
        w25_close((int)f1);
    }
    f2 = w25_open("/jail/inner.txt", O_WRONLY | O_CREAT | O_TRUNC,
                  0644);
    w2 = -1;
    if (f2 >= 0) {
        w2 = w25_write((int)f2, "I", 1);
        w25_close((int)f2);
    }
    l1 = w25_symlink("/o2real.txt", "/o2l1");
    l2 = w25_symlink("/o2l1", "/o2l2");
    set_ok = mk == 0 && f1 >= 0 && w1 == 2 && f2 >= 0 && w2 == 1 &&
             l1 == 0 && l2 == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 set mk=");
    oa2_ln_long(&ln, mk);
    w25_ln_str(&ln, " f1=");
    oa2_ln_long(&ln, f1);
    w25_ln_str(&ln, " w1=");
    oa2_ln_long(&ln, w1);
    w25_ln_str(&ln, " f2=");
    oa2_ln_long(&ln, f2);
    w25_ln_str(&ln, " w2=");
    oa2_ln_long(&ln, w2);
    w25_ln_str(&ln, " l1=");
    oa2_ln_long(&ln, l1);
    w25_ln_str(&ln, " l2=");
    oa2_ln_long(&ln, l2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_flush(&ln);
    if (!set_ok) {
        w25_mark("veridian-ldd guest: w25o2 fail set\n");
        park();
    }

    /* --- oa2 leg: the nr-437 presence probe ------------------------
     * The FIRST openat2 the lane makes: a plain resolve=0 open of
     * the real file. -ENOSYS/-EPERM is the honest bound -- the
     * mark records the verbatim rc, the `bnd` mark prints, park.
     * Any other negative is a broken environment, not a bound:
     * the mark posts ok=0, then `w25o2 fail oa2` parks. */
    how.flags = O_RDONLY;
    how.mode = 0;
    how.resolve = 0;
    prb = w25_openat2(W25_AT_FDCWD, "/o2real.txt", &how,
                      sizeof(how));
    oa2_ok = prb >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 oa2 rc=");
    oa2_ln_long(&ln, prb);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)oa2_ok);
    w25_ln_flush(&ln);
    if (w25o2_refused(prb))
        bound_and_park(&ln, prb);
    if (!oa2_ok) {
        w25_mark("veridian-ldd guest: w25o2 fail oa2\n");
        park();
    }
    w25_close((int)prb);

    /* --- bas leg: the resolve=0 baseline ----------------------------
     * Open the /o2l2 -> /o2l1 -> /o2real.txt CHAIN with
     * resolve=0 -- a plain openat2 follows symlinks exactly the
     * way classic open does: a real fd, the "O2" bytes verbatim.
     * The minted fd stays open as `kfd`: the nml leg's
     * /proc/self/fd/N target needs a live descriptor. */
    kfd = w25_openat2(W25_AT_FDCWD, "/o2l2", &how, sizeof(how));
    n = -1;
    b = 0;
    rd[0] = rd[1] = 0;
    if (kfd >= 0)
        n = w25_read((int)kfd, rd, 8);
    bas_ok = kfd >= 0 && n == 2 && rd[0] == 'O' && rd[1] == '2';
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 bas fd=");
    oa2_ln_long(&ln, kfd);
    w25_ln_str(&ln, " n=");
    oa2_ln_long(&ln, n);
    w25_ln_str(&ln, " m=");
    w25_ln_u32(&ln, (unsigned long)(n == 2 && rd[0] == 'O' &&
                                    rd[1] == '2'));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)bas_ok);
    w25_ln_flush(&ln);
    if (kfd < 0) {
        w25_mark("veridian-ldd guest: w25o2 fail bas\n");
        park();
    }

    /* --- nsl leg: RESOLVE_NO_SYMLINKS --------------------------------
     * The same /o2l2 chain path with NO_SYMLINKS: the walk
     * refuses the FIRST symlink hop -> -ELOOP verbatim (the
     * resolve=0 proof of the same path landed in `bas`). */
    how.flags = O_RDONLY;
    how.mode = 0;
    how.resolve = W25_RESOLVE_NO_SYMLINKS;
    r = w25_openat2(W25_AT_FDCWD, "/o2l2", &how, sizeof(how));
    nsl_ok = r == -W25_ELOOP;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 nsl rc=");
    oa2_ln_long(&ln, r);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nsl_ok);
    w25_ln_flush(&ln);

    /* --- xdv leg: RESOLVE_NO_XDEV ------------------------------------
     * /dev/null sits on the devtmpfs hush mounted over /dev: the
     * walk's mount-point crossing is refused -> -EXDEV verbatim;
     * the resolve=0 contrast on the same path mints the fd. */
    how.flags = O_RDONLY;
    how.mode = 0;
    how.resolve = W25_RESOLVE_NO_XDEV;
    r = w25_openat2(W25_AT_FDCWD, "/dev/null", &how, sizeof(how));
    how.resolve = 0;
    r0 = w25_openat2(W25_AT_FDCWD, "/dev/null", &how, sizeof(how));
    xdv_ok = r == -W25_EXDEV && r0 >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 xdv rc=");
    oa2_ln_long(&ln, r);
    w25_ln_str(&ln, " r0=");
    oa2_ln_long(&ln, r0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)xdv_ok);
    w25_ln_flush(&ln);
    if (r0 >= 0)
        w25_close((int)r0);

    /* --- irt leg: RESOLVE_IN_ROOT ------------------------------------
     * jfd pins /jail as the walk's root. "../../inner.txt" tries
     * to escape twice -- IN_ROOT clamps each `..` AT the jail
     * root, so the path lands /jail/inner.txt: a real fd and the
     * "I" byte. The resolve=0 contrast escapes the jail for real
     * and reads /inner.txt off the true root -- -ENOENT verbatim
     * (the file only exists inside the jail). */
    jfd = w25_open("/jail", O_RDONLY | O_DIRECTORY, 0);
    jrc = -1;
    jn = -1;
    b = 0;
    r0 = -1;
    if (jfd >= 0) {
        how.flags = O_RDONLY;
        how.mode = 0;
        how.resolve = W25_RESOLVE_IN_ROOT;
        jrc = w25_openat2(jfd, "../../inner.txt", &how,
                          sizeof(how));
        if (jrc >= 0) {
            jn = w25_read((int)jrc, rd, 8);
            if (jn > 0)
                b = (unsigned char)rd[0];
        }
        how.resolve = 0;
        r0 = w25_openat2(jfd, "../../inner.txt", &how,
                         sizeof(how));
    }
    irt_ok = jfd >= 0 && jrc >= 0 && jn == 1 && b == 'I' &&
             r0 == -W25_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 irt jfd=");
    oa2_ln_long(&ln, jfd);
    w25_ln_str(&ln, " fd=");
    oa2_ln_long(&ln, jrc);
    w25_ln_str(&ln, " n=");
    oa2_ln_long(&ln, jn);
    w25_ln_str(&ln, " b=");
    w25_ln_hex8(&ln, (unsigned long)b);
    w25_ln_str(&ln, " r0=");
    oa2_ln_long(&ln, r0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)irt_ok);
    w25_ln_flush(&ln);
    if (jrc >= 0)
        w25_close((int)jrc);
    if (r0 >= 0)
        w25_close((int)r0);
    if (jfd >= 0)
        w25_close((int)jfd);

    /* --- nml leg: RESOLVE_NO_MAGICLINKS ------------------------------
     * /proc/self/fd/<kfd> is a magic link -- a procfs fd symlink
     * resolved via nd_jump_link, not a stored path. NO_MAGICLINKS
     * refuses the hop -> -ELOOP verbatim; resolve=0 re-opens the
     * kfd's file through the magic door. The path string is built
     * at runtime so the fd number is never assumed. */
    {
        char mp[32];
        char *s = mp;
        const char *pfx = "/proc/self/fd/";
        while (*pfx)
            *s++ = *pfx++;
        oa2_dec(&s, (unsigned long)kfd);
        *s = 0;
        how.flags = O_RDONLY;
        how.mode = 0;
        how.resolve = W25_RESOLVE_NO_MAGICLINKS;
        r = w25_openat2(W25_AT_FDCWD, mp, &how, sizeof(how));
        how.resolve = 0;
        r0 = w25_openat2(W25_AT_FDCWD, mp, &how, sizeof(how));
    }
    nml_ok = r == -W25_ELOOP && r0 >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 nml rc=");
    oa2_ln_long(&ln, r);
    w25_ln_str(&ln, " r0=");
    oa2_ln_long(&ln, r0);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)nml_ok);
    w25_ln_flush(&ln);
    if (r0 >= 0)
        w25_close((int)r0);

    /* --- inv leg: the refusal bounds ----------------------------------
     * resolve=0x40 is outside the defined mask (NO_XDEV ..
     * CACHED = 0x3f) -> -EINVAL verbatim. An oversized open_how
     * (usize 40 > the kernel's 24) with a NON-ZERO extension
     * tail trips copy_struct_from_user's zero-tail rule ->
     * -E2BIG verbatim (an all-zero tail would be legal forward
     * compat -- the bound deliberately dirties the tail). */
    {
        unsigned char big[40];
        int i;
        how.flags = O_RDONLY;
        how.mode = 0;
        how.resolve = 0x40;
        r = w25_openat2(W25_AT_FDCWD, "/o2real.txt", &how,
                        sizeof(how));
        how.resolve = 0;
        for (i = 0; i < 24; i++)
            big[i] = ((unsigned char *)&how)[i];
        for (i = 24; i < 40; i++)
            big[i] = 0xa5;
        rc2 = w25_openat2(W25_AT_FDCWD, "/o2real.txt",
                          (const struct w25_open_how *)big,
                          sizeof(big));
    }
    inv_ok = r == -W25_EINVAL && rc2 == -W25_E2BIG;
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 inv r1=");
    oa2_ln_long(&ln, r);
    w25_ln_str(&ln, " r2=");
    oa2_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_flush(&ln);

    ok = set_ok && oa2_ok && bas_ok && nsl_ok && xdv_ok &&
         irt_ok && nml_ok && inv_ok;
    /* Every `all` field derives from a recorded event: the
     * setup rcs, the probe fd, the baseline chain-open and its
     * read bytes, the four verbatim refusal rcs (-ELOOP x2,
     * -EXDEV, -ENOENT), and both bound rcs (-EINVAL, -E2BIG). */
    w25_ln_str(&ln, "veridian-ldd guest: w25o2 all set=");
    w25_ln_u32(&ln, (unsigned long)set_ok);
    w25_ln_str(&ln, " oa2=");
    w25_ln_u32(&ln, (unsigned long)oa2_ok);
    w25_ln_str(&ln, " bas=");
    w25_ln_u32(&ln, (unsigned long)bas_ok);
    w25_ln_str(&ln, " nsl=");
    w25_ln_u32(&ln, (unsigned long)nsl_ok);
    w25_ln_str(&ln, " xdv=");
    w25_ln_u32(&ln, (unsigned long)xdv_ok);
    w25_ln_str(&ln, " irt=");
    w25_ln_u32(&ln, (unsigned long)irt_ok);
    w25_ln_str(&ln, " nml=");
    w25_ln_u32(&ln, (unsigned long)nml_ok);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)inv_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm entry
 * sets the call-site parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_main\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
