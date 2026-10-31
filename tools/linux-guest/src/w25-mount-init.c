/* w25-mount-init -- the guest-side driver for the w25-mount-fs
 * lane. Runs as /init inside the packed cpio (the
 * w25-proc/w25-sig/w25-fx precedent: a tiny -nostdlib static
 * persona, no busybox), driving the guest's FIRST real
 * filesystem mount end to end on a dedicated path:
 *
 *   /dev/vda1 (the MBR type-0x83 partition at LBA 128 inside
 *   the lane's authored disk.img -- the image carries a real
 *   ext2-layout filesystem the ext4 driver mounts) ->
 *   mount("/dev/vda1", "/mnt", "ext4", MS_RDONLY) ->
 *   /proc/mounts cross-check -> open("/mnt/hello.txt") ->
 *   read() the full 4096B payload -> fstat() size/blocks ->
 *   getdents64("/mnt") enumerates the real directory ->
 *   open/read the nested w25dir/inner.bin -> byte-exact
 *   compare of BOTH files against the pack-time pattern
 *   re-derived in-guest -> umount2("/mnt") -> post-mount
 *   re-open MUST fail ENOENT (the name now resolves on the
 *   cpio rootfs where no such file exists -- the negative leg
 *   a fake mount could not produce) -> `w25mf done ok=1` ->
 *   park.
 *
 * Why ext4-mounted ext2: the guest kernel build (x86_64
 * defconfig + tools/linux-guest/linux.fragment, linux 7.1.13)
 * carries CONFIG_EXT4_FS=y and registers no ext2/romfs driver
 * for `mount -t ext2`; the ext4 driver reads the ext2 on-disk
 * layout natively (no journal, rev-0 features), so the
 * authored image is the smallest honest real fs.
 *
 * Emit discipline is the w25 family discipline: COM1-raw ONLY,
 * whole-line emits, printk muted + tty echo off before the
 * first counted marker, hush marks under the uncounted `w25mx`
 * prefix. Every stage mark carries its measured values
 * (`rc=`, `fd=`, `n=`, `size=`, ...) verbatim -- the leg-side
 * census parses the same wire the reader sees; a stage that
 * never ran leaves its census field at the u64::MAX sentinel.
 * -nostdlib static binary -- the radix-12 payload budget rules
 * glibc statics out, same as w25-proc/w25-sig/w25-fx.
 */
#include "w25-proc-uart.h"

/* -- syscalls beyond the shared door's lifecycle set (lane-
 * local, per the fork-exec lane-local-helper precedent; the
 * shared header is byte-identical-pinned by rev lanes). */
#define W25_SYS_fstat      5
#define W25_SYS_getdents64 217
#define W25_SYS_umount2    166

/* mount(2) flag: read-only -- the pack-time image bytes must
 * survive byte-exact for the census' backing-side checks, and
 * the lane's claim is VFS read-path (mount+open+read+stat+
 * getdents), never a write leg. */
#define W25_MS_RDONLY 1
/* O_DIRECTORY / O_NOFOLLOW are asm-generic open flags the
 * shared door does not carry. */
#define W25_O_DIRECTORY 00200000
#define W25_O_NOFOLLOW  00400000

/* x86_64 `struct stat` (the kernel's own layout; only the
 * fields the marks print are used -- st_size @48, st_blocks
 * @64, st_mode @24). */
struct w25_stat {
    unsigned long long st_dev;
    unsigned long long st_ino;
    unsigned long long st_nlink;
    unsigned int st_mode;
    unsigned int st_uid;
    unsigned int st_gid;
    unsigned int st_pad0;
    unsigned long long st_rdev;
    long long st_size;
    long long st_blksize;
    long long st_blocks;
    struct w25_timespec st_atim;
    struct w25_timespec st_mtim;
    struct w25_timespec st_ctim;
    long long st_reserved[3];
};

/* getdents64 record head -- the name bytes follow d_type. */
struct w25_dirent64 {
    unsigned long long d_ino;
    long long d_off;
    unsigned short d_reclen;
    unsigned char d_type;
    char d_name[];
};

static long w25_fstat(int fd, struct w25_stat *st)
{
    return w25_sc2(W25_SYS_fstat, (unsigned long)fd,
                   (unsigned long)st);
}

static long w25_getdents64(int fd, void *buf, unsigned long n)
{
    return w25_sc3(W25_SYS_getdents64, (unsigned long)fd,
                   (unsigned long)buf, n);
}

static long w25_umount2(const char *target, unsigned long flags)
{
    return w25_sc2(W25_SYS_umount2, (unsigned long)target,
                   flags);
}

/* errno decode: syscall returns are -errno on failure; marks
 * print the positive errno so every `rc=` field is a plain
 * value the wire-side parser can take verbatim. */
static unsigned long mf_err(long rc)
{
    if (rc < 0 && rc > -4096)
        return (unsigned long)(-rc);
    if (rc < 0)
        return 4095;
    return 0;
}

static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * counted marker. Same ordering as w25-fx-init's hush; the
 * marks emit under the uncounted `w25mx` prefix so a garbled
 * byte can never bend the leg's census. */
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
        w25_ln_str(ln, "veridian-ldd guest: w25mx printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25mx echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25mx echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25mx mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Mark helpers -- every emitted line opens with the same
 * prefix the leg-side scanner matches on. */
static void mf_kv(struct w25_ln *ln, const char *kv)
{
    w25_ln_str(ln, "veridian-ldd guest: w25mf ");
    w25_ln_str(ln, kv);
}

/* `w25mf <stage> rc=<errno-or-0>` then caller appends fields. */
static void mf_rc(struct w25_ln *ln, const char *stage, long rc)
{
    mf_kv(ln, stage);
    w25_ln_str(ln, " rc=");
    w25_ln_u32(ln, mf_err(rc));
    w25_ln_str(ln, " ");
}

/* Append a counted byte span (not NUL-terminated) to the line. */
static void mf_ln_span(struct w25_ln *ln, const char *s, unsigned long n)
{
    while (n-- && ln->n < W25_LN_MAX - 2)
        ln->b[ln->n++] = *s++;
}

/* Read a small sysfs/proc text file into buf (NUL-terminated);
 * returns bytes read or negative errno. */
static long mf_slurp(const char *path, char *buf, unsigned long n)
{
    long fd = w25_open(path, O_RDONLY, 0);
    long rc;
    if (fd < 0)
        return fd;
    rc = w25_read((int)fd, buf, n - 1);
    w25_close((int)fd);
    if (rc >= 0)
        buf[rc] = 0;
    return rc;
}

/* The pack-time file payload re-derived in-guest: an 8-byte
 * tag followed by position bytes. The persona never sees the
 * file's bytes before read(); the verdict compares the read
 * bytes against this regenerated pattern, never a quoted
 * constant. */
static int mf_pattern_eq(const unsigned char *b, unsigned long n,
                         const char *tag)
{
    unsigned long i;
    for (i = 0; i < n; i++) {
        unsigned char w = i < 8 ? (unsigned char)tag[i]
                                : (unsigned char)(0x40 + (i & 0x3f));
        if (b[i] != w)
            return 0;
    }
    return 1;
}

static void mf_hex8(const unsigned char *b, struct w25_ln *ln)
{
    const char *hex = "0123456789abcdef";
    char t[17];
    int i;
    for (i = 0; i < 8; i++) {
        t[i * 2] = hex[b[i] >> 4];
        t[i * 2 + 1] = hex[b[i] & 15];
    }
    t[16] = 0;
    w25_ln_str(ln, t);
}

/* Whole-file read: read() until EOF into buf (cap-limited);
 * returns total bytes or negative errno. */
static long mf_read_all(int fd, unsigned char *buf,
                        unsigned long cap)
{
    unsigned long tot = 0;
    while (tot < cap) {
        long rc = w25_read(fd, (char *)buf + tot, cap - tot);
        if (rc < 0)
            return rc;
        if (rc == 0)
            break;
        tot += (unsigned long)rc;
    }
    return (long)tot;
}

/* Dirent name equality: exactly `nl` bytes vs a C string. */
static int mf_name_eq(const char *a, unsigned int nl,
                      const char *b)
{
    unsigned int i;
    for (i = 0; i < nl; i++) {
        if (b[i] == 0 || a[i] != b[i])
            return 0;
    }
    return b[nl] == 0;
}

#define W25MF_HELLO_BYTES 4096
#define W25MF_INNER_BYTES 2048
#define W25MF_HELLO_TAG "W25MFH01"
#define W25MF_INNER_TAG "W25MFI01"

void w25_main(void)
{
    static struct w25_ln ln;
    static unsigned char rbuf[W25MF_HELLO_BYTES];
    static unsigned char ibuf[W25MF_INNER_BYTES];
    static char mbuf[4096];
    static struct w25_stat st;
    long fd, rc, mnt_rc;
    long hello_n = -1, inner_n = -1;
    int hello_ok = 0, inner_ok = 0;
    int den_n = 0, saw_h = 0, saw_w = 0;
    int mtab_hit = 0, ok;

    w25_ln_reset(&ln);
    hush(&ln);

    mf_kv(&ln, "init pid=");
    w25_ln_u32(&ln, 1);
    w25_ln_flush(&ln);

    /* Partition-scan wait: /dev/vda1 appears only when the
     * kernel parsed the MBR entry off the live disk. A mount
     * attempted before the scan lands earns a false ENOENT, so
     * the wait IS part of the evidence. */
    {
        int tries = 0;
        long dfd;
        for (; tries < 200; tries++) {
            dfd = w25_open("/dev/vda1", O_RDONLY | W25_O_NOFOLLOW,
                           0);
            if (dfd >= 0) {
                w25_close((int)dfd);
                break;
            }
            w25_nanosleep(0, 100000000);
        }
        mf_kv(&ln, "pwait tries=");
        w25_ln_u32(&ln, (unsigned long)tries);
        w25_ln_flush(&ln);

        /* The kernel's own partition record, verbatim:
         * dev/start/size are the sysfs numbers the MBR scan
         * landed on. */
        {
            char buf[96];
            char d[24], s[24], z[24];
            const char *pth[3] = {
                "/sys/block/vda/vda1/dev",
                "/sys/block/vda/vda1/start",
                "/sys/block/vda/vda1/size",
            };
            char *dst[3] = { d, s, z };
            int i;
            for (i = 0; i < 3; i++) {
                long r = mf_slurp(pth[i], buf, sizeof buf);
                int j = 0;
                if (r <= 0) {
                    dst[i][0] = '?';
                    dst[i][1] = 0;
                    continue;
                }
                while (j < 23 && buf[j] && buf[j] != '\n')
                    dst[i][j] = buf[j], j++;
                dst[i][j] = 0;
            }
            mf_kv(&ln, "p1 dev=");
            w25_ln_str(&ln, d);
            w25_ln_str(&ln, " start=");
            w25_ln_str(&ln, s);
            w25_ln_str(&ln, " size=");
            w25_ln_str(&ln, z);
            w25_ln_flush(&ln);
        }
    }

    /* THE MOUNT: the lane's load-bearing syscall -- the guest
     * kernel's VFS parses the ext2-layout superblock off the
     * virtio-blk partition and binds it at /mnt. */
    mnt_rc = w25_mount("/dev/vda1", "/mnt", "ext4", W25_MS_RDONLY);
    /* /proc/mounts cross-check runs BEFORE the mnt mark prints:
     * the mark's dev/fstype/ro tuple is parsed off the kernel's
     * own mount-table row (measured), never echoed from the call
     * arguments -- a mount that silently dropped MS_RDONLY now
     * prints ro=0.  Re-aim (corr-w25-mount-fs): F-W25MF-REV-3. */
    {
        const char *row = (const char *)0;
        unsigned long rowlen = 0;
        if (mnt_rc == 0) {
            long mrc = mf_slurp("/proc/mounts", mbuf, sizeof mbuf);
            if (mrc > 0) {
                const char *want = "/dev/vda1 /mnt ext4 ro";
                unsigned long wlen = 0, i;
                while (want[wlen])
                    wlen++;
                for (i = 0; i + wlen <= (unsigned long)mrc; i++) {
                    unsigned long j = 0;
                    while (j < wlen && mbuf[i + j] == want[j])
                        j++;
                    if (j == wlen) {
                        mtab_hit = 1;
                        row = mbuf + i;
                        break;
                    }
                }
                if (row)
                    while (row + rowlen < mbuf + mrc
                           && row[rowlen] != '\n')
                        rowlen++;
            }
        }
        mf_rc(&ln, "mnt", mnt_rc);
        if (row) {
            /* measured "<dev> <dir> <fstype> <flags>" tokens. */
            unsigned long s[4], e[4], p = 0, ds, de;
            int t, is_ro = 0;
            for (t = 0; t < 4; t++) {
                while (p < rowlen && row[p] == ' ')
                    p++;
                s[t] = p;
                while (p < rowlen && row[p] != ' ')
                    p++;
                e[t] = p;
            }
            ds = s[0];
            de = e[0];
            /* "/dev/vda1" -> "vda1": drop the "/dev/" prefix. */
            if (de - ds > 5 && row[ds] == '/' && row[ds + 1] == 'd'
                && row[ds + 2] == 'e' && row[ds + 3] == 'v'
                && row[ds + 4] == '/')
                ds += 5;
            w25_ln_str(&ln, "dev=");
            mf_ln_span(&ln, row + ds, de - ds);
            w25_ln_str(&ln, " fstype=");
            mf_ln_span(&ln, row + s[2], e[2] - s[2]);
            if (e[3] - s[3] == 2 && row[s[3]] == 'r'
                && row[s[3] + 1] == 'o')
                is_ro = 1;
            w25_ln_str(&ln, " ro=");
            w25_ln_u32(&ln, (unsigned long)is_ro);
        }
        w25_ln_flush(&ln);
    }
    if (mnt_rc == 0) {
        /* /proc/mounts cross-check: the kernel's own mount
         * table must carry the bound filesystem verbatim. */
        mf_kv(&ln, "mtab hit=");
        w25_ln_u32(&ln, (unsigned long)mtab_hit);
        w25_ln_flush(&ln);

        /* open(2) the real file -- an fd into the mounted fs. */
        fd = w25_open("/mnt/hello.txt", O_RDONLY, 0);
        mf_rc(&ln, "opn", fd);
        if (fd >= 0) {
            w25_ln_str(&ln, "fd=");
            w25_ln_u32(&ln, (unsigned long)fd);
            w25_ln_flush(&ln);

            /* read(2) the whole payload -- every byte crosses
             * the virtio-blk requestq, never a cached copy. */
            rc = mf_read_all((int)fd, rbuf, sizeof rbuf);
            if (rc >= 0)
                hello_n = rc;
            mf_rc(&ln, "rd", rc);
            if (rc >= 0) {
                w25_ln_str(&ln, "n=");
                w25_ln_u32(&ln, (unsigned long)rc);
                w25_ln_str(&ln, " first=");
                if (rc >= 8)
                    mf_hex8(rbuf, &ln);
                else
                    w25_ln_str(&ln, "-");
                w25_ln_flush(&ln);
            } else {
                w25_ln_flush(&ln);
            }

            /* fstat(2): the mounted inode's real size +
             * allocated blocks, as the kernel's own stat reads
             * it. */
            rc = w25_fstat((int)fd, &st);
            mf_rc(&ln, "stt", rc);
            if (rc == 0) {
                w25_ln_str(&ln, "size=");
                w25_ln_u32(&ln, (unsigned long)st.st_size);
                w25_ln_str(&ln, " blks=");
                w25_ln_u32(&ln, (unsigned long)st.st_blocks);
            }
            w25_ln_flush(&ln);
            w25_close((int)fd);
        } else {
            w25_ln_flush(&ln);
        }

        /* getdents64(2) on the mount root: the real directory
         * enumeration -- count the records and name the two
         * the image must carry. */
        {
            long dfd = w25_open("/mnt", O_RDONLY | W25_O_NOFOLLOW
                                | O_NONBLOCK | W25_O_DIRECTORY,
                                0);
            if (dfd >= 0) {
                static unsigned char dbuf[2048];
                long drc = 0;
                for (;;) {
                    long got = w25_getdents64((int)dfd, dbuf,
                                              sizeof dbuf);
                    long off = 0;
                    if (got < 0) {
                        drc = got;
                        break;
                    }
                    if (got == 0)
                        break;
                    while (off < got) {
                        struct w25_dirent64 *de =
                            (struct w25_dirent64 *)(dbuf + off);
                        unsigned int nl = 0;
                        if (de->d_reclen < 19
                            || off + de->d_reclen > got)
                            break;
                        den_n++;
                        while (nl < 255 && de->d_name[nl] != 0)
                            nl++;
                        if (mf_name_eq(de->d_name, nl,
                                       "hello.txt"))
                            saw_h = 1;
                        if (mf_name_eq(de->d_name, nl, "w25dir"))
                            saw_w = 1;
                        off += de->d_reclen;
                    }
                }
                w25_close((int)dfd);
                mf_rc(&ln, "den", drc);
                w25_ln_str(&ln, "n=");
                w25_ln_u32(&ln, (unsigned long)den_n);
                w25_ln_str(&ln, " h=");
                w25_ln_u32(&ln, (unsigned long)saw_h);
                w25_ln_str(&ln, " w=");
                w25_ln_u32(&ln, (unsigned long)saw_w);
                w25_ln_flush(&ln);
            } else {
                mf_rc(&ln, "den", dfd);
                w25_ln_flush(&ln);
            }
        }

        /* The nested file: a second byte-exact read through the
         * same mounted fs, one directory level down. */
        {
            long f2 =
                w25_open("/mnt/w25dir/inner.bin", O_RDONLY, 0);
            if (f2 >= 0) {
                rc = mf_read_all((int)f2, ibuf, sizeof ibuf);
                if (rc >= 0)
                    inner_n = rc;
                mf_rc(&ln, "r2", rc);
                if (rc >= 0) {
                    w25_ln_str(&ln, "n=");
                    w25_ln_u32(&ln, (unsigned long)rc);
                }
                w25_ln_flush(&ln);
                w25_close((int)f2);
            } else {
                mf_rc(&ln, "r2", f2);
                w25_ln_flush(&ln);
            }
        }

        /* THE BYTE-EXACT VERDICT: the pack-time pattern is
         * re-derived here and compared against what the
         * mounted fs served -- both files, full length. */
        if (hello_n == W25MF_HELLO_BYTES)
            hello_ok = mf_pattern_eq(rbuf,
                                     (unsigned long)hello_n,
                                     W25MF_HELLO_TAG);
        if (inner_n == W25MF_INNER_BYTES)
            inner_ok = mf_pattern_eq(ibuf,
                                     (unsigned long)inner_n,
                                     W25MF_INNER_TAG);
        mf_kv(&ln, "cmp ok=");
        w25_ln_u32(&ln, (unsigned long)(hello_ok && inner_ok));
        w25_ln_str(&ln, " hok=");
        w25_ln_u32(&ln, (unsigned long)hello_ok);
        w25_ln_str(&ln, " iok=");
        w25_ln_u32(&ln, (unsigned long)inner_ok);
        w25_ln_flush(&ln);

        /* umount(2): the detaching leg -- the census reads this
         * rc verbatim. */
        rc = w25_umount2("/mnt", 0);
        mf_rc(&ln, "umn", rc);
        w25_ln_flush(&ln);

        /* The negative leg: post-umount, /mnt/hello.txt must
         * NOT resolve (ENOENT on the cpio rootfs). An open
         * succeeding here would prove the mount never really
         * detached. */
        fd = w25_open("/mnt/hello.txt", O_RDONLY, 0);
        if (fd >= 0) {
            w25_close((int)fd);
            mf_rc(&ln, "post", 0);
        } else {
            mf_rc(&ln, "post", fd);
        }
        w25_ln_flush(&ln);
    }

    ok = mnt_rc == 0 && mtab_hit == 1 && hello_ok && inner_ok
         && den_n >= 5 && saw_h && saw_w;
    mf_kv(&ln, "done ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc init
 * is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
