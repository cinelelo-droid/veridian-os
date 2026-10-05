/* w25-inotify-init -- the guest-side inotify driver for the
 * w25-inotify lane. Runs as /init inside the packed cpio (the
 * w25-mount/w25-fifo precedent: a tiny static persona, no
 * busybox), driving the guest kernel's inotify path end to end
 * for the first time as a dedicated path:
 *
 *   mount /dev/vda1 (the ext2 image staged as the `disk.img`
 *     cpio member) RW on /tmp, mkdir /tmp/w25in on it -- the
 *     watched object is a directory inside the mounted fs
 *   inotify_init1(NONBLOCK|CLOEXEC) mints the instance fd;
 *     inotify_add_watch registers the dir for
 *     CREATE|MODIFY|ATTRIB|MOVED_FROM|MOVED_TO|DELETE|IGNORED
 *   open(O_CREAT) a child -> read reports IN_CREATE named
 *     w25ina
 *   write the child -> IN_MODIFY; chmod it -> IN_ATTRIB
 *   rename w25ina->w25inb -> IN_MOVED_FROM + IN_MOVED_TO
 *     carrying one nonzero cookie (the pairing)
 *   unlink it -> IN_DELETE
 *   bare read on the drained queue -> -EAGAIN
 *   inotify_rm_watch -> IN_IGNORED queued, and a create after
 *     the removal queues NOTHING (read still -EAGAIN) -- the
 *     rm_watch suppression proof
 *   `all` aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25iz`
 * prefix. The persona is single-process (inotify evidence is
 * one fd's event stream, no rendezvous), so every mark is
 * already serialized by the call order -- no go/ack pair is
 * needed; wire order is the causal order:
 *
 *   init < pw < mnt < mkd < ino < adw < cre < mod < att
 *     < mov < del < ega < rmw < sup < all
 *
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-unix/w25-fd.
 */
#include "w25-inotify-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles, and
 * drop the console tty's RX echo -- BEFORE the first marker.
 * Identical ordering to the sibling lanes' hush; the marks emit
 * under the uncounted `w25iz` prefix so a garbled byte can never
 * bend the leg's per-stage census. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25iz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25iz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25iz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25iz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno read-outs: the -EAGAIN return
 * IS the evidence, so it prints verbatim (-11). */
static void in_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Wait for the virtio partition to appear under devtmpfs (the
 * driver's MBR scan runs async to init's start). */
static int in_wait_blk(void)
{
    int tries = 0;
    long fd;
    for (;;) {
        fd = w25_open("/dev/vda1", O_RDONLY | O_NONBLOCK, 0);
        if (fd >= 0) {
            w25_close((int)fd);
            return tries;
        }
        if (++tries > 200)
            return -1;
        w25_nanosleep(0, 100000000);
    }
}

/* The drain accumulator: how many records one drain pass
 * collected, the terminal read rc (the -EAGAIN on an empty
 * NONBLOCK queue is the drain's own evidence), and the first
 * two events' (mask, cookie, name) verbatim -- each op stages
 * at most a pair (rename's MOVED_FROM/MOVED_TO). */
struct in_acc {
    long n;
    long rc;
    unsigned long ev1;
    unsigned long ev2;
    unsigned long ck1;
    unsigned long ck2;
    char nm1[16];
    char nm2[16];
};

static void in_nmcpy(char *dst, const char *src, unsigned int len)
{
    unsigned int i = 0;
    /* The event's name field is `len` bytes, NUL-terminated
     * inside; copy the string bounded so a wire-torn record
     * can't smear the line. */
    while (i < len && src[i] && i < 15) {
        dst[i] = src[i];
        i++;
    }
    dst[i] = 0;
}

/* Drain the instance's NONBLOCK queue: parse every record the
 * kernel hands over until a read comes back -EAGAIN (the
 * record shape is {wd s32, mask u32, cookie u32, len u32,
 * name[len]} -- 16-byte header + name). */
static void in_drain(int fd, struct in_acc *a)
{
    char buf[1024];
    a->n = 0;
    a->ev1 = 0;
    a->ev2 = 0;
    a->ck1 = 0;
    a->ck2 = 0;
    a->nm1[0] = 0;
    a->nm2[0] = 0;
    for (;;) {
        long n = w25_read(fd, buf, sizeof(buf));
        long off;
        if (n <= 0) {
            a->rc = n;
            return;
        }
        off = 0;
        while (off + 16 <= n) {
            struct w25_inotify_event *ev =
                (struct w25_inotify_event *)(buf + off);
            if (a->n == 0) {
                a->ev1 = ev->mask;
                a->ck1 = ev->cookie;
                in_nmcpy(a->nm1, ev->name, ev->len);
            } else if (a->n == 1) {
                a->ev2 = ev->mask;
                a->ck2 = ev->cookie;
                in_nmcpy(a->nm2, ev->name, ev->len);
            }
            a->n += 1;
            off += 16 + ev->len;
        }
    }
}

/* Emit one `w25in <stage>` drain verdict: n events, the first
 * mask verbatim (hex8), and the first event's name. */
static void in_emit_ev(struct w25_ln *ln, const char *stage,
                       struct in_acc *a, int ok)
{
    w25_ln_str(ln, "veridian-ldd guest: w25in ");
    w25_ln_str(ln, stage);
    w25_ln_str(ln, " n=");
    in_ln_long(ln, a->n);
    w25_ln_str(ln, " ev=");
    w25_ln_hex8(ln, a->ev1);
    w25_ln_str(ln, " nm=");
    w25_ln_str(ln, a->nm1[0] ? a->nm1 : "-");
    w25_ln_str(ln, " ok=");
    w25_ln_u32(ln, (unsigned long)ok);
    w25_ln_flush(ln);
}

static int in_nm_eq(const char *a, const char *b)
{
    int i = 0;
    for (;;) {
        if (a[i] != b[i])
            return 0;
        if (!a[i])
            return 1;
        i++;
    }
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct in_acc a;
    char eb[64];
    long mrc, krc, ifd, wd, cfd, nwr, crc, rrc, urc, suprc;
    long supfd, rmc;
    long tries;
    int pw_ok, mnt_ok, mkd_ok, ino_ok, adw_ok, cre_ok, mod_ok;
    int att_ok, mov_ok, del_ok, ega_ok, rmw_ok, sup_ok, ok;
    int eq;

    w25_ln_reset(&ln);
    hush(&ln);

    w25_ln_str(&ln, "veridian-ldd guest: w25in init pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25_ln_flush(&ln);

    /* --- mount leg: the ext2 image on the virtio-blk device -- */
    tries = in_wait_blk();
    pw_ok = tries >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25in pw tries=");
    in_ln_long(&ln, tries);
    w25_ln_flush(&ln);
    if (!pw_ok) {
        w25_mark("veridian-ldd guest: w25in pw fail\n");
        park();
    }

    /* RW mount: the watched tree lives on the authored volume.
     * The ext2 layout reads fine under the guest's ext4 driver
     * (the w25-mount/w25-fileio precedent: no ext2 driver in
     * the buildroot kernel, ext4 covers the family). */
    mrc = w25_mount("/dev/vda1", "/tmp", "ext4", 0);
    mnt_ok = mrc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25in mnt rc=");
    in_ln_long(&ln, mrc);
    w25_ln_str(&ln, " dev=vda1 fstype=ext4");
    w25_ln_flush(&ln);
    if (!mnt_ok) {
        w25_mark("veridian-ldd guest: w25in mnt fail\n");
        park();
    }

    /* The watched directory -- a real inode on the mounted
     * volume, so every event below is the fs layer's own
     * fsnotify post. */
    krc = w25_mkdir("/tmp/w25in", 0755);
    mkd_ok = krc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25in mkd rc=");
    in_ln_long(&ln, krc);
    w25_ln_flush(&ln);
    if (!mkd_ok) {
        w25_mark("veridian-ldd guest: w25in mkd fail\n");
        park();
    }

    /* --- the inotify instance -------------------------------- */
    ifd = w25_inotify_init1(W25_IN_NONBLOCK | W25_IN_CLOEXEC);
    ino_ok = ifd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25in ino fd=");
    in_ln_long(&ln, ifd);
    w25_ln_flush(&ln);
    if (!ino_ok) {
        w25_mark("veridian-ldd guest: w25in ino fail\n");
        park();
    }

    wd = w25_inotify_add_watch((int)ifd, "/tmp/w25in",
                             W25_IN_WATCH_MASK);
    adw_ok = wd >= 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25in adw wd=");
    in_ln_long(&ln, wd);
    w25_ln_str(&ln, " mask=");
    w25_ln_hex8(&ln, W25_IN_WATCH_MASK);
    w25_ln_flush(&ln);
    if (!adw_ok) {
        w25_mark("veridian-ldd guest: w25in adw fail\n");
        park();
    }

    /* IN_CREATE: a new child inside the watched dir. */
    cfd = w25_open("/tmp/w25in/w25ina",
                   O_WRONLY | W25_O_CREAT, 0644);
    if (cfd >= 0)
        w25_close((int)cfd);
    in_drain((int)ifd, &a);
    cre_ok = a.n == 1 && a.ev1 == W25_IN_CREATE &&
             in_nm_eq(a.nm1, "w25ina");
    in_emit_ev(&ln, "cre", &a, cre_ok);

    /* IN_MODIFY: write the child. (The open rides O_WRONLY
     * alone -- IN_OPEN/IN_CLOSE_* are outside the mask, so the
     * write's own post is the only record.) */
    cfd = w25_open("/tmp/w25in/w25ina", O_WRONLY, 0);
    nwr = -1;
    if (cfd >= 0) {
        nwr = w25_write((int)cfd, "x", 1);
        w25_close((int)cfd);
    }
    in_drain((int)ifd, &a);
    mod_ok = nwr == 1 && a.n == 1 && a.ev1 == W25_IN_MODIFY;
    in_emit_ev(&ln, "mod", &a, mod_ok);

    /* IN_ATTRIB: chmod flips mode bits -> metadata event. */
    crc = w25_chmod("/tmp/w25in/w25ina", 0600);
    in_drain((int)ifd, &a);
    att_ok = crc == 0 && a.n == 1 && a.ev1 == W25_IN_ATTRIB;
    in_emit_ev(&ln, "att", &a, att_ok);

    /* IN_MOVED_FROM -> IN_MOVED_TO: the rename posts the pair
     * under one nonzero cookie -- the pairing is the proof. */
    rrc = w25_rename("/tmp/w25in/w25ina", "/tmp/w25in/w25inb");
    in_drain((int)ifd, &a);
    eq = a.n == 2 && a.ck1 != 0 && a.ck1 == a.ck2;
    mov_ok = rrc == 0 && eq &&
             a.ev1 == W25_IN_MOVED_FROM &&
             a.ev2 == W25_IN_MOVED_TO &&
             in_nm_eq(a.nm1, "w25ina") && in_nm_eq(a.nm2, "w25inb");
    w25_ln_str(&ln, "veridian-ldd guest: w25in mov n=");
    in_ln_long(&ln, a.n);
    w25_ln_str(&ln, " f=");
    w25_ln_hex8(&ln, a.ev1);
    w25_ln_str(&ln, " t=");
    w25_ln_hex8(&ln, a.ev2);
    w25_ln_str(&ln, " ck=");
    w25_ln_hex8(&ln, a.ck1);
    w25_ln_str(&ln, " eq=");
    w25_ln_u32(&ln, (unsigned long)eq);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)mov_ok);
    w25_ln_flush(&ln);

    /* IN_DELETE: unlink the renamed child. */
    urc = w25_unlink("/tmp/w25in/w25inb");
    in_drain((int)ifd, &a);
    del_ok = urc == 0 && a.n == 1 && a.ev1 == W25_IN_DELETE &&
             in_nm_eq(a.nm1, "w25inb");
    in_emit_ev(&ln, "del", &a, del_ok);

    /* The EAGAIN drain's bare form: every stage above ended on
     * a -11 tail; this stage proves the drained queue answers
     * -EAGAIN with NO op at all. */
    suprc = w25_read((int)ifd, eb, sizeof(eb));
    ega_ok = suprc == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25in ega rc=");
    in_ln_long(&ln, suprc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ega_ok);
    w25_ln_flush(&ln);

    /* rm_watch: the removal queues IN_IGNORED on the instance
     * and retires the watch descriptor. */
    rmc = w25_inotify_rm_watch((int)ifd, (unsigned long)wd);
    in_drain((int)ifd, &a);
    rmw_ok = rmc == 0 && a.n == 1 && a.ev1 == W25_IN_IGNORED;
    w25_ln_str(&ln, "veridian-ldd guest: w25in rmw rc=");
    in_ln_long(&ln, rmc);
    w25_ln_str(&ln, " n=");
    in_ln_long(&ln, a.n);
    w25_ln_str(&ln, " ev=");
    w25_ln_hex8(&ln, a.ev1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)rmw_ok);
    w25_ln_flush(&ln);

    /* Suppression: with the watch gone, a create inside the
     * dir queues NOTHING -- the read still comes back -EAGAIN. */
    supfd = w25_open("/tmp/w25in/w25inc",
                     O_WRONLY | W25_O_CREAT, 0644);
    if (supfd >= 0)
        w25_close((int)supfd);
    suprc = w25_read((int)ifd, eb, sizeof(eb));
    sup_ok = supfd >= 0 && suprc == -W25_EAGAIN;
    w25_ln_str(&ln, "veridian-ldd guest: w25in sup rc=");
    in_ln_long(&ln, suprc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)sup_ok);
    w25_ln_flush(&ln);

    ok = pw_ok && mnt_ok && mkd_ok && ino_ok && adw_ok &&
         cre_ok && mod_ok && att_ok && mov_ok && del_ok &&
         ega_ok && rmw_ok && sup_ok;
    /* Every `all` field derives from a recorded event: the
     * mount/mkdir/instance rcs, the watch descriptor, the
     * drained event masks/names/cookies, the bare -EAGAIN
     * read, and the suppression read. */
    w25_ln_str(&ln, "veridian-ldd guest: w25in all pw=");
    w25_ln_u32(&ln, (unsigned long)pw_ok);
    w25_ln_str(&ln, " mnt=");
    w25_ln_u32(&ln, (unsigned long)mnt_ok);
    w25_ln_str(&ln, " mkd=");
    w25_ln_u32(&ln, (unsigned long)mkd_ok);
    w25_ln_str(&ln, " ino=");
    w25_ln_u32(&ln, (unsigned long)ino_ok);
    w25_ln_str(&ln, " adw=");
    w25_ln_u32(&ln, (unsigned long)adw_ok);
    w25_ln_str(&ln, " cre=");
    w25_ln_u32(&ln, (unsigned long)cre_ok);
    w25_ln_str(&ln, " mod=");
    w25_ln_u32(&ln, (unsigned long)mod_ok);
    w25_ln_str(&ln, " att=");
    w25_ln_u32(&ln, (unsigned long)att_ok);
    w25_ln_str(&ln, " mov=");
    w25_ln_u32(&ln, (unsigned long)mov_ok);
    w25_ln_str(&ln, " del=");
    w25_ln_u32(&ln, (unsigned long)del_ok);
    w25_ln_str(&ln, " ega=");
    w25_ln_u32(&ln, (unsigned long)ega_ok);
    w25_ln_str(&ln, " rmw=");
    w25_ln_u32(&ln, (unsigned long)rmw_ok);
    w25_ln_str(&ln, " sup=");
    w25_ln_u32(&ln, (unsigned long)sup_ok);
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
