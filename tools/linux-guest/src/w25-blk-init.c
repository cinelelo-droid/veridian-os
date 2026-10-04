/*
 * w25-blk-init -- the w25-blk-write-path lane's guest init. Runs as
 * /init inside the w25 initramfs under the Veridian VMX hypervisor.
 * Clone of w22-blk-init's raw-block-device flow, narrowed to this
 * lane's own bound: the guest's WRITE datapath end-to-end inside a
 * single boot -- no reset door, no ledger sector.
 *
 * The disk backing is the lane's authored image: disk.img rides the
 * initramfs at /disk.img (the VMM stages those same bytes into the
 * model's private backing frames before first entry -- the guest
 * reads the member copy as the run's pristine reference).
 *
 * The proof, all as marker lines on COM1-raw (the w19p discipline --
 * /dev/console writes byte-interleave with the kernel's own ttyS0
 * stream on this carrier):
 *
 *   1. mount the kernel filesystems (devtmpfs fallback node packed).
 *   2. name the binding + vda facts verbatim (dev/size/ro, capacity).
 *   3. name the shipped image itself: /disk.img size + its probe
 *      window's first bytes (the pristine reference).
 *   4. open /dev/vda O_RDWR + O_DIRECT; read the write window at
 *      sectors 64..71 and verify it reads pristine zeros.
 *   5. pwrite the 4 KiB pattern "W25WRIT" + position bytes to the
 *      window -- a real REQ_OUT chain on the wire.
 *   6. fsync (a REQ_FLUSH on the wire) + sync.
 *   7. read back from a DIFFERENT position: pread the 8 KiB window
 *      at sectors 60..75 and memcmp the embedded 4 KiB copy -- a
 *      shifted-offset re-read proves the bytes sit at their on-disk
 *      position, not a same-buffer echo.
 *   8. imgdelta: the live vda window vs the pristine /disk.img
 *      member at the same span must now differ.
 *   9. /sys stat + `w25 blkinit done ok=1`, then park -- the leg's
 *      teardown census emits the model-side write ledger.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <termios.h>
#include <sys/stat.h>
#include <sys/sysmacros.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <dirent.h>
#include <stdlib.h>

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * UART model even when the guest's console plumbing is down. */
static void com1_raw(const char *msg)
{
#if defined(__x86_64__) || defined(__i386__)
    if (ioperm(0x3f8, 8, 1) != 0)
        return;
    for (const char *p = msg; *p; p++) {
        int spin = 100000;
        while ((inb(0x3f8 + 5) & 0x20) == 0 && --spin)
            ;
        outb((unsigned char)*p, 0x3f8);
    }
    ioperm(0x3f8, 8, 0);
#else
    (void)msg;
#endif
}

/* One marker, COM1 raw only. Mirroring to /dev/console doubles the
 * byte stream onto the same UART and the carrier's [guest] line
 * assembler merges the two writes byte-interleaved -- the UART
 * model sees the raw bytes verbatim either way. */
static void mark(const char *msg)
{
    com1_raw(msg);
}

/* Hex-print the first 8 bytes of a buffer into line -- the tag +
 * head bytes make the sector's content readable in the carrier
 * log without a post-hoc dump. */
static void first8(const unsigned char *b, char *out)
{
    snprintf(out, 24, "%02x%02x%02x%02x%02x%02x%02x%02x",
             b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]);
}

#define PROBE_SEC 64          /* the write window: sectors 64..71 */
#define PROBE_LEN 4096        /* 8 sectors -- a multi-sector write */
#define VERIFY_SEC 60         /* the shifted read-back window */
#define VERIFY_LEN 8192       /* sectors 60..75 -- embeds 64..71 at
                               * byte offset 2048 */
#define PATTERN_TAG "W25WRIT" /* 7 bytes + position tail */

/* Aligned to a page so O_DIRECT accepts the buffer address. */
static unsigned char wbuf[PROBE_LEN] __attribute__((aligned(4096)));
static unsigned char rbuf[VERIFY_LEN] __attribute__((aligned(4096)));

static void sys_stat_dump(int vda_fd)
{
    (void)vda_fd;
    int f = open("/sys/block/vda/stat", O_RDONLY);
    if (f >= 0) {
        char buf[256];
        ssize_t rc = read(f, buf, sizeof buf - 1);
        close(f);
        if (rc > 0) {
            char line[320];
            buf[rc] = 0;
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit stat %s", buf);
            mark(line);
        }
    }
}

int main(void)
{
    char line[320];
    char hex[24];
    int fd = -1, od = 1, tries;
    ssize_t rc;

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;

    /* Mute kernel printk on the consoles BEFORE the first marker
     * -- the carrier's UART merges every COM1 byte, and an
     * in-flight kernel line wedges between marker bytes (the
     * observed byte-interleave on w22's early runs). The lane's
     * census rides COM1-raw only; kernel side output after this
     * point carries no verdict. */
    {
        int pf = open("/proc/sys/kernel/printk", O_WRONLY);
        if (pf >= 0) {
            ssize_t pw = write(pf, "0", 1);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit "
                     "printk-mute rc=%d\n", (int)pw);
            mark(line);
            close(pf);
        }
    }

    /* Kill the console tty's RX echo -- the leg stages input
     * scripts into the UART and pid1 holds /dev/console rw, so the
     * line discipline echoes every staged byte back onto the TX
     * stream. Echo-off leaves the bytes queued-and-quiet; the
     * staged scripts have no reader here anyway. */
    {
        struct termios t;
        int tf = open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK);
        if (tf < 0)
            tf = STDIN_FILENO;
        if (tcgetattr(tf, &t) == 0) {
            t.c_lflag &= ~(tcflag_t)(ECHO | ECHOE | ECHOK | ECHONL);
            int tr = tcsetattr(tf, TCSANOW, &t);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit "
                     "echo-off rc=%d\n", tr);
            mark(line);
        } else {
            mark("veridian-ldd guest: w25 blkinit echo-off n/a\n");
        }
        if (tf != STDIN_FILENO)
            close(tf);
    }

    mark("veridian-ldd guest: w25 blkinit begin\n");
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 blkinit mounts=%d\n", m_e);
    mark(line);

    /* The guest's own bind evidence: the virtio-blk pci function's
     * driver link + the block roster. */
    {
        char link[256];
        ssize_t l = readlink("/sys/bus/pci/devices/0000:00:02.0/driver",
                             link, sizeof link - 1);
        if (l > 0) {
            link[l] = 0;
            const char *base = strrchr(link, '/');
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit pci2 driver=%s\n",
                     base ? base + 1 : link);
        } else {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit pci2 driver=none\n");
        }
        mark(line);
        DIR *d = opendir("/sys/block");
        if (d) {
            struct dirent *de;
            while ((de = readdir(d)) != NULL) {
                if (de->d_name[0] == '.')
                    continue;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w25 blkinit blk=%s\n",
                         de->d_name);
                mark(line);
            }
            closedir(d);
        }
    }

    /* vda facts verbatim: dev node major:minor, capacity in
     * sectors, and the ro flag. */
    {
        char dev_s[32] = "?", size_s[32] = "?", ro_s[8] = "?";
        int f = open("/sys/block/vda/dev", O_RDONLY);
        if (f >= 0) {
            rc = read(f, dev_s, sizeof dev_s - 1);
            close(f);
            if (rc > 0)
                dev_s[rc] = 0;
        }
        f = open("/sys/block/vda/size", O_RDONLY);
        if (f >= 0) {
            rc = read(f, size_s, sizeof size_s - 1);
            close(f);
            if (rc > 0)
                size_s[rc] = 0;
        }
        f = open("/sys/block/vda/ro", O_RDONLY);
        if (f >= 0) {
            rc = read(f, ro_s, sizeof ro_s - 1);
            close(f);
            if (rc > 0)
                ro_s[rc] = 0;
        }
        for (char *p = dev_s; *p; p++)
            if (*p == '\n') *p = 0;
        for (char *p = size_s; *p; p++)
            if (*p == '\n') *p = 0;
        for (char *p = ro_s; *p; p++)
            if (*p == '\n') *p = 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 blkinit vda dev=%s size=%s ro=%s\n",
                 dev_s, size_s, ro_s);
        mark(line);
        if (access("/dev/vda", F_OK) != 0) {
            unsigned int maj = 0, min = 0;
            if (sscanf(dev_s, "%u:%u", &maj, &min) == 2)
                mknod("/dev/vda", S_IFBLK | 0600, makedev(maj, min));
        }
    }

    /* The shipped image, verbatim: size + the pristine write
     * window's first bytes -- the reference the live disk is
     * diffed against after the write. */
    {
        int f = open("/disk.img", O_RDONLY);
        if (f >= 0) {
            off_t sz = lseek(f, 0, SEEK_END);
            memset(rbuf, 0, sizeof rbuf);
            rc = pread(f, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
            first8(rbuf, hex);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit img size=%lld "
                     "rc=%zd first=%s\n",
                     (long long)sz, rc, rc > 0 ? hex : "-");
            close(f);
        } else {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit img absent "
                     "errno=%d\n", errno);
        }
        mark(line);
    }

    /* O_DIRECT open: every pread/pwrite is a real virtqueue
     * chain, not a page-cache hit. */
    for (tries = 0; tries < 100 && fd < 0; tries++) {
        fd = open("/dev/vda", O_RDWR | O_DIRECT);
        if (fd < 0 && errno == EINVAL) {
            fd = open("/dev/vda", O_RDWR);
            od = 0;
        }
        if (fd < 0)
            usleep(100000);
    }
    if (fd < 0) {
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 blkinit fail open "
                 "errno=%d tries=%d\n", errno, tries);
        mark(line);
        goto park;
    }
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 blkinit open od=%d\n", od);
    mark(line);

    {
        unsigned long long cap = 0;
        int blksz = 0;
        ioctl(fd, BLKGETSIZE64, &cap);
        ioctl(fd, BLKSSZGET, &blksz);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 blkinit cap bytes=%llu blksz=%d\n",
                 cap, blksz);
        mark(line);
    }

    /* The write pattern: W25WRIT tag + position-varying bytes --
     * cannot be confused with zero-fill or stale memory, and the
     * leg re-derives it byte-for-byte for the census `pat=` count. */
    memcpy(wbuf, PATTERN_TAG, 7);
    for (int i = 7; i < PROBE_LEN; i++)
        wbuf[i] = (unsigned char)(0x40 + (i & 0x3f));

    /* The window pre-read: the pristine image carries zeros here. */
    memset(rbuf, 0, sizeof rbuf);
    rc = pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
    first8(rbuf, hex);
    {
        int zero = (rc == PROBE_LEN);
        for (int i = 0; zero && i < PROBE_LEN; i++)
            if (rbuf[i] != 0)
                zero = 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 blkinit pre sec=%d n=%d "
                 "rc=%zd first=%s zero=%d\n",
                 PROBE_SEC, PROBE_LEN, rc, rc > 0 ? hex : "-", zero);
        mark(line);
    }

    /* THE WRITE: one pwrite of the full 4 KiB pattern -- one
     * REQ_OUT chain on the requestq (header + data + status). */
    rc = pwrite(fd, wbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 blkinit wr sec=%d n=%d "
             "rc=%zd errno=%d\n",
             PROBE_SEC, PROBE_LEN, rc, rc < 0 ? errno : 0);
    mark(line);
    if (rc != PROBE_LEN) {
        mark("veridian-ldd guest: w25 blkinit fail "
             "short write\n");
        goto park;
    }

    /* fsync -> the block layer's flush bio is a REQ_FLUSH on
     * the wire (the model offers bit 9); then a whole-system
     * sync for good measure. */
    rc = fsync(fd);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 blkinit fsync rc=%zd "
             "errno=%d\n", rc, rc < 0 ? errno : 0);
    mark(line);
    sync();

    /* THE VERIFY: re-read from a DIFFERENT position -- pread the
     * 8 KiB window at sectors 60..75 and byte-compare the embedded
     * 4 KiB copy at offset 2048. A same-offset pread could hide a
     * positional bug (bytes landing one sector off); the shifted
     * window can only match if the write landed exactly where the
     * driver addressed it. */
    memset(rbuf, 0, sizeof rbuf);
    rc = pread(fd, rbuf, VERIFY_LEN, (off_t)VERIFY_SEC * 512);
    first8(rbuf, hex);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w25 blkinit rd sec=%d n=%d "
             "rc=%zd first=%s\n",
             VERIFY_SEC, VERIFY_LEN, rc, rc > 0 ? hex : "-");
    mark(line);
    {
        int eq = (rc == VERIFY_LEN)
                 && memcmp(rbuf + (PROBE_SEC - VERIFY_SEC) * 512,
                           wbuf, PROBE_LEN) == 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 blkinit match=%d\n", eq);
        mark(line);
    }

    /* The host-image delta the guest can see: the live vda window
     * vs the pristine shipped image at the same span. */
    {
        int f = open("/disk.img", O_RDONLY);
        if (f >= 0) {
            unsigned char ibuf[PROBE_LEN]
                __attribute__((aligned(4096)));
            memset(ibuf, 0, sizeof ibuf);
            ssize_t ir = pread(f, ibuf, PROBE_LEN,
                               (off_t)PROBE_SEC * 512);
            int delta = (ir != PROBE_LEN)
                        || memcmp(ibuf, rbuf
                                     + (PROBE_SEC - VERIFY_SEC) * 512,
                                  PROBE_LEN) != 0;
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w25 blkinit "
                     "imgdelta=%d\n", delta);
            close(f);
        } else {
            mark("veridian-ldd guest: w25 blkinit "
                 "imgdelta=? (no /disk.img)\n");
        }
        mark(line);
    }

    sys_stat_dump(fd);
    {
        /* The lane's guest-side verdict: write accepted, read-back
         * byte-exact at the shifted position. */
        int ok = (rc == VERIFY_LEN)
                 && memcmp(rbuf + (PROBE_SEC - VERIFY_SEC) * 512,
                           wbuf, PROBE_LEN) == 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w25 blkinit done ok=%d\n", ok);
        mark(line);
    }
    goto park;

park:
    /* init must not exit -- park so the leg's user-exit stream
     * keeps flowing (halt exits, the timed teardown census). */
    for (;;)
        pause();
}
