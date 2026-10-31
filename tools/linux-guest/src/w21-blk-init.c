/*
 * w21-blk-init -- the w21-blk-write lane's guest init. Runs as /init
 * inside the w21 initramfs under the Veridian VMX hypervisor: the
 * stock payload's one static init carries no block tools (no dd, no
 * busybox), so the sector-write step is done here at the raw block
 * device level -- the lane brief's named test-domain decision.
 *
 * The proof, all as marker lines on /dev/console + a raw COM1 mirror
 * (the leg's serial log pairs the guest's view with the model's own
 * w11/w14 census lines verbatim):
 *
 *   1. mount the kernel filesystems (devtmpfs auto-mounts too; the
 *      packed /dev/vda node is the fallback if it does not).
 *   2. name the binding honestly -- the pci fn's driver link, the
 *      block roster, and vda's own dev/size/ro sysfs attributes.
 *   3. open /dev/vda O_RDWR + O_DIRECT, capacity + sector size via
 *      BLKGETSIZE64/BLKSSZGET.
 *   4. baseline pread of sectors 16..23 (the 4 KiB probe window --
 *      zeros on the fresh scratch disk), then pwrite the 4 KiB
 *      pattern "W21BLKWR" + position bytes, fsync, pread the same
 *      window again. O_DIRECT keeps the page cache honest: every
 *      pread/pwrite is a real virtqueue chain (REQ_IN/REQ_OUT; the
 *      fsync's flush bio is a REQ_FLUSH).
 *   5. memcmp the read-back bytes, then /sys/block/vda/stat
 *      verbatim -- the guest kernel's own request accounting.
 *   6. park -- init must not exit.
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
#include <sys/stat.h>
#include <sys/sysmacros.h>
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

/* One marker to /dev/console and to COM1 -- the leg's serial log
 * sees the line through the UART model either way. COM1 raw goes
 * FIRST and the console write is O_NONBLOCK -- a wedged console
 * path must not starve the markers. */
static void mark(const char *msg)
{
    com1_raw(msg);
    int fd = open("/dev/console", O_WRONLY | O_NOCTTY | O_NONBLOCK);
    if (fd >= 0) {
        size_t n = strlen(msg);
        if (write(fd, msg, n) < 0)
            { /* console gone is not a verdict */ }
        close(fd);
    }
}

/* Hex-print the first 8 bytes of a buffer into line -- the tag +
 * head bytes make the sector's content readable in the carrier
 * log without a post-hoc dump. */
static void first8(const unsigned char *b, char *out)
{
    snprintf(out, 24, "%02x%02x%02x%02x%02x%02x%02x%02x",
             b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]);
}

#define PROBE_SEC 16          /* well inside the 16384-sector scratch disk */
#define PROBE_LEN 4096        /* 8 sectors -- a multi-sector data buffer */

/* sys/mount.h carries BLKSSZGET/BLKGETSIZE64 -- linux/fs.h is not
 * included (it collides with sys/mount.h's MS_* constants). */

/* Aligned to a page so O_DIRECT accepts the buffer address. */
static unsigned char wbuf[PROBE_LEN] __attribute__((aligned(4096)));
static unsigned char rbuf[PROBE_LEN] __attribute__((aligned(4096)));

int main(void)
{
    char line[320];
    char hex[24];
    int fd = -1, od = 1, tries;
    ssize_t rc;

    mark("veridian-ldd guest: w21 blkinit begin\n");

    int m_e = 0;
    m_e |= (mount("devtmpfs", "/dev", "devtmpfs", 0, "") != 0) * 1;
    m_e |= (mount("proc", "/proc", "proc", 0, "") != 0) * 2;
    m_e |= (mount("sysfs", "/sys", "sysfs", 0, "") != 0) * 4;
    m_e |= (mount("tmpfs", "/tmp", "tmpfs", 0, "") != 0) * 8;
    snprintf(line, sizeof line,
             "veridian-ldd guest: w21 blkinit mounts=%d\n", m_e);
    mark(line);

    /* The guest's own bind evidence: the virtio-blk pci function's
     * driver link + the block roster -- `virtio-pci` bound on
     * 00:02.0 and `vda` present is the guest-side "driver bound"
     * line, no printk needed. */
    {
        char link[256];
        ssize_t l = readlink("/sys/bus/pci/devices/0000:00:02.0/driver",
                             link, sizeof link - 1);
        if (l > 0) {
            link[l] = 0;
            const char *base = strrchr(link, '/');
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w21 blkinit pci2 driver=%s\n",
                     base ? base + 1 : link);
        } else {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w21 blkinit pci2 driver=none\n");
        }
        mark(line);
        DIR *d = opendir("/sys/block");
        if (d) {
            struct dirent *de;
            while ((de = readdir(d)) != NULL) {
                if (de->d_name[0] == '.')
                    continue;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w21 blkinit blk=%s\n",
                         de->d_name);
                mark(line);
            }
            closedir(d);
        }
    }

    /* vda facts verbatim: dev node major:minor, capacity in
     * sectors, and the ro flag -- `ro=1` would name the
     * write-protect bound before any write is attempted. */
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
        /* trim trailing newlines for the one-line marker */
        for (char *p = dev_s; *p; p++)
            if (*p == '\n') *p = 0;
        for (char *p = size_s; *p; p++)
            if (*p == '\n') *p = 0;
        for (char *p = ro_s; *p; p++)
            if (*p == '\n') *p = 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w21 blkinit vda dev=%s size=%s ro=%s\n",
                 dev_s, size_s, ro_s);
        mark(line);
        /* mknod fallback -- devtmpfs normally already provides
         * /dev/vda; if it did not, the sysfs dev= pair mints it. */
        if (access("/dev/vda", F_OK) != 0) {
            unsigned int maj = 0, min = 0;
            if (sscanf(dev_s, "%u:%u", &maj, &min) == 2)
                mknod("/dev/vda", S_IFBLK | 0600, makedev(maj, min));
        }
    }

    /* Open with O_DIRECT so the sector traffic is real virtqueue
     * chains, not page-cache hits. Fall back to a cached open if
     * the kernel refuses -- the marker names which path ran. */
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
                 "veridian-ldd guest: w21 blkinit fail open errno=%d tries=%d\n",
                 errno, tries);
        mark(line);
        goto park;
    }
    snprintf(line, sizeof line,
             "veridian-ldd guest: w21 blkinit open od=%d\n", od);
    mark(line);

    {
        unsigned long long cap = 0;
        int blksz = 0;
        ioctl(fd, BLKGETSIZE64, &cap);
        ioctl(fd, BLKSSZGET, &blksz);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w21 blkinit cap bytes=%llu blksz=%d\n",
                 cap, blksz);
        mark(line);
    }

    /* The 4 KiB probe pattern: the W21BLKWR tag first, then
     * position-varying printable bytes -- a written sector that
     * cannot be confused with zero-fill or stale memory. */
    memcpy(wbuf, "W21BLKWR", 8);
    for (int i = 8; i < PROBE_LEN; i++)
        wbuf[i] = (unsigned char)(0x40 + (i & 0x3f));

    /* Baseline: the probe window reads as zeros on the fresh
     * scratch disk (any other bytes are named verbatim, not
     * assumed). */
    memset(rbuf, 0, sizeof rbuf);
    rc = pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
    first8(rbuf, hex);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w21 blkinit pre sec=%d n=%d rc=%zd first=%s\n",
             PROBE_SEC, PROBE_LEN, rc, rc > 0 ? hex : "-");
    mark(line);

    rc = pwrite(fd, wbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w21 blkinit wr sec=%d n=%d rc=%zd errno=%d\n",
             PROBE_SEC, PROBE_LEN, rc, rc < 0 ? errno : 0);
    mark(line);
    if (rc != PROBE_LEN) {
        mark("veridian-ldd guest: w21 blkinit fail short write\n");
        goto park;
    }

    /* fsync -> the block layer's flush bio is a REQ_FLUSH on the
     * wire when the device advertised FLUSH (the model offers
     * bit 9). */
    rc = fsync(fd);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w21 blkinit fsync rc=%zd errno=%d\n",
             rc, rc < 0 ? errno : 0);
    mark(line);

    /* The persistence proof: a second read of the same window
     * carries the written bytes -- guest->device DMA write,
     * model write-back to backing, device->guest read-back. */
    memset(rbuf, 0, sizeof rbuf);
    rc = pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
    first8(rbuf, hex);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w21 blkinit rd sec=%d n=%d rc=%zd first=%s\n",
             PROBE_SEC, PROBE_LEN, rc, rc > 0 ? hex : "-");
    mark(line);

    {
        int eq = (rc == PROBE_LEN) && memcmp(rbuf, wbuf, PROBE_LEN) == 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w21 blkinit match=%d\n", eq);
        mark(line);
    }

    /* The kernel's own block accounting, verbatim -- reads/writes
     * completed and sectors moved on this device. */
    {
        int f = open("/sys/block/vda/stat", O_RDONLY);
        if (f >= 0) {
            char buf[256];
            rc = read(f, buf, sizeof buf - 1);
            close(f);
            if (rc > 0) {
                buf[rc] = 0;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w21 blkinit stat %s", buf);
                mark(line);
            }
        }
    }

    mark("veridian-ldd guest: w21 blkinit done\n");
park:
    /* init must not exit -- park so the leg's user-exit stream
     * keeps flowing (halt exits, the timed teardown census). */
    for (;;)
        pause();
}
