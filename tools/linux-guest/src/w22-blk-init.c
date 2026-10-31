/*
 * w22-blk-init -- the w22-blk-persist lane's guest init. Runs as /init
 * inside the w22 initramfs under the Veridian VMX hypervisor. Clone of
 * w21-blk-init's raw-block-device flow, extended for the lane's own
 * bound: persistence across a REAL reset, not just within the boot.
 *
 * The disk backing is the lane's authored image: disk.img rides the
 * initramfs at /disk.img (the VMM also staged those same bytes into
 * the model's private backing store before first entry -- the guest
 * reads the member copy as the run's pristine reference).
 *
 * The proof, all as marker lines on /dev/console + a raw COM1 mirror:
 *
 *   1. mount the kernel filesystems (devtmpfs fallback node packed).
 *   2. name the binding + vda facts verbatim (dev/size/ro, capacity).
 *   3. name the shipped image itself: /disk.img size + its probe
 *      window's first bytes (the pristine reference).
 *   4. open /dev/vda O_RDWR + O_DIRECT; read the probe window at
 *      sectors 16..23 and the attempt ledger at sector 24.
 *   5. BOOT DISCRIMINATION on the attempt ledger:
 *      - att==0 (first boot): pwrite the 4 KiB pattern "W22PRST" +
 *        position bytes to the window, pwrite the attempt sector
 *        (tag + gen=1), fsync (a REQ_FLUSH on the wire), read-back
 *        + memcmp, /sys stat, then sync + ioperm + outb(0x06,
 *        0xCF9) -- the x86 reset-control register write hits the
 *        model's armed 0xCF9/0x64 door and commits a second boot
 *        (the guest's own reboot(RB_AUTOBOOT) path is commented
 *        out below -- the orderly chain parks in machine_shutdown
 *        before any door write lands).
 *      - att==1 (second boot): read-back of the window now carries
 *        the pattern (persist=1) or does not (persist=0) -- the
 *        killer evidence is a cross-reset read, no cache exists.
 *        imgdelta reports whether the live disk diverged from the
 *        pristine shipped image. Park.
 *      - anything else: unexpected ledger state -- park, verdict
 *        left to the leg's census (no reboot storm).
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

/* The x86 reset-control register (0xCF9) -- the same port the
 * kernel's BOOT_CF9 restart path writes; a nonzero byte is a
 * reset request the leg's w17r machinery arms into a commit. */
#define VERIDIAN_RCR_PORT 0xCF9
#define VERIDIAN_RCR_FULL_RST 0x06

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

/* One marker, COM1 raw only -- the w19p discipline. Mirroring to
 * /dev/console doubles the byte stream onto the same UART (the
 * guest console binds ttyS0) and the carrier's [guest] line
 * assembler sees the two writes byte-interleaved; w21's clean
 * lines came from a console path that never flushed, which is
 * not a property to build evidence on. The UART model sees the
 * raw bytes verbatim either way. */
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

#define PROBE_SEC 16          /* well inside the 2048-sector image */
#define PROBE_LEN 4096        /* 8 sectors -- a multi-sector data buffer */
#define ATTEMPT_SEC 24        /* the cross-boot ledger sector */
#define PATTERN_TAG "W22PRST" /* 7 bytes + position tail */
#define ATTEMPT_TAG "W22GEN"  /* attempt sector: tag + u32 gen */

/* Aligned to a page so O_DIRECT accepts the buffer address. */
static unsigned char wbuf[PROBE_LEN] __attribute__((aligned(4096)));
static unsigned char rbuf[PROBE_LEN] __attribute__((aligned(4096)));
static unsigned char abuf[512] __attribute__((aligned(4096)));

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
                     "veridian-ldd guest: w22 blkinit stat %s", buf);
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
     * observed byte-interleave on this lane's early runs). The
     * lane's census rides COM1-raw only; kernel side output after
     * this point carries no verdict. Each boot re-runs init, so
     * boot 2 re-mutes itself. */
    {
        int pf = open("/proc/sys/kernel/printk", O_WRONLY);
        if (pf >= 0) {
            ssize_t pw = write(pf, "0", 1);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit "
                     "printk-mute rc=%d\n", (int)pw);
            mark(line);
            close(pf);
        }
    }

    /* Kill the console tty's RX echo -- the leg stages input
     * scripts into the UART (w13/w14/w15/w20/w17 scripted feeds)
     * and pid1 holds /dev/console rw, so the line discipline
     * echoes every staged byte back onto the TX stream and the
     * carrier's [guest] assembler merges them between marker
     * bytes (the observed interleave). Echo-off leaves the bytes
     * queued-and-quiet; the staged scripts have no reader here
     * anyway. */
    {
        struct termios t;
        int tf = open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK);
        if (tf < 0)
            tf = STDIN_FILENO;
        if (tcgetattr(tf, &t) == 0) {
            t.c_lflag &= ~(tcflag_t)(ECHO | ECHOE | ECHOK | ECHONL);
            int tr = tcsetattr(tf, TCSANOW, &t);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit "
                     "echo-off rc=%d\n", tr);
            mark(line);
        } else {
            mark("veridian-ldd guest: w22 blkinit echo-off n/a\n");
        }
        if (tf != STDIN_FILENO)
            close(tf);
    }

    mark("veridian-ldd guest: w22 blkinit begin\n");
    snprintf(line, sizeof line,
             "veridian-ldd guest: w22 blkinit mounts=%d\n", m_e);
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
                     "veridian-ldd guest: w22 blkinit pci2 driver=%s\n",
                     base ? base + 1 : link);
        } else {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit pci2 driver=none\n");
        }
        mark(line);
        DIR *d = opendir("/sys/block");
        if (d) {
            struct dirent *de;
            while ((de = readdir(d)) != NULL) {
                if (de->d_name[0] == '.')
                    continue;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w22 blkinit blk=%s\n",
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
                 "veridian-ldd guest: w22 blkinit vda dev=%s size=%s ro=%s\n",
                 dev_s, size_s, ro_s);
        mark(line);
        if (access("/dev/vda", F_OK) != 0) {
            unsigned int maj = 0, min = 0;
            if (sscanf(dev_s, "%u:%u", &maj, &min) == 2)
                mknod("/dev/vda", S_IFBLK | 0600, makedev(maj, min));
        }
    }

    /* The shipped image, verbatim: size + the pristine probe
     * window's first bytes. On boot 2 this is the reference the
     * live disk is diffed against. */
    {
        int f = open("/disk.img", O_RDONLY);
        if (f >= 0) {
            off_t sz = lseek(f, 0, SEEK_END);
            memset(rbuf, 0, sizeof rbuf);
            rc = pread(f, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
            first8(rbuf, hex);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit img size=%lld "
                     "rc=%zd first=%s\n",
                     (long long)sz, rc, rc > 0 ? hex : "-");
            close(f);
        } else {
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit img absent "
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
                 "veridian-ldd guest: w22 blkinit fail open "
                 "errno=%d tries=%d\n", errno, tries);
        mark(line);
        goto park;
    }
    snprintf(line, sizeof line,
             "veridian-ldd guest: w22 blkinit open od=%d\n", od);
    mark(line);

    {
        unsigned long long cap = 0;
        int blksz = 0;
        ioctl(fd, BLKGETSIZE64, &cap);
        ioctl(fd, BLKSSZGET, &blksz);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 blkinit cap bytes=%llu blksz=%d\n",
                 cap, blksz);
        mark(line);
    }

    /* The probe pattern: W22PRST tag + position-varying bytes --
     * cannot be confused with zero-fill or stale memory. */
    memcpy(wbuf, PATTERN_TAG, 7);
    for (int i = 7; i < PROBE_LEN; i++)
        wbuf[i] = (unsigned char)(0x40 + (i & 0x3f));

    /* The attempt ledger sector: zeros on the pristine image,
     * "W22GEN" + u32 gen once a boot has written it. */
    memset(abuf, 0, sizeof abuf);
    rc = pread(fd, abuf, 512, (off_t)ATTEMPT_SEC * 512);
    unsigned int att = 0;
    if (rc == 512 && memcmp(abuf, ATTEMPT_TAG, 6) == 0) {
        memcpy(&att, abuf + 6, 4);
    }
    first8(abuf, hex);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w22 blkinit att sec=%d rc=%zd "
             "first=%s att=%u\n",
             ATTEMPT_SEC, rc, rc > 0 ? hex : "-", att);
    mark(line);

    /* The probe window itself: zeros on boot 1, the pattern on
     * a persisted boot 2. */
    memset(rbuf, 0, sizeof rbuf);
    rc = pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
    first8(rbuf, hex);
    snprintf(line, sizeof line,
             "veridian-ldd guest: w22 blkinit pre sec=%d n=%d "
             "rc=%zd first=%s\n",
             PROBE_SEC, PROBE_LEN, rc, rc > 0 ? hex : "-");
    mark(line);

    if (att == 0) {
        /* -- BOOT 1: write the pattern + the ledger, flush,
         * verify in-boot, then take the reset door. -- */
        rc = pwrite(fd, wbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 blkinit wr sec=%d n=%d "
                 "rc=%zd errno=%d\n",
                 PROBE_SEC, PROBE_LEN, rc, rc < 0 ? errno : 0);
        mark(line);
        if (rc != PROBE_LEN) {
            mark("veridian-ldd guest: w22 blkinit fail "
                 "short write\n");
            goto park;
        }
        memset(abuf, 0, sizeof abuf);
        memcpy(abuf, ATTEMPT_TAG, 6);
        {
            unsigned int gen = 1;
            memcpy(abuf + 6, &gen, 4);
        }
        rc = pwrite(fd, abuf, 512, (off_t)ATTEMPT_SEC * 512);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 blkinit wratt sec=%d "
                 "rc=%zd errno=%d\n",
                 ATTEMPT_SEC, rc, rc < 0 ? errno : 0);
        mark(line);

        /* fsync -> the block layer's flush bio is a REQ_FLUSH on
         * the wire (the model offers bit 9). */
        rc = fsync(fd);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 blkinit fsync rc=%zd "
                 "errno=%d\n", rc, rc < 0 ? errno : 0);
        mark(line);

        /* In-boot read-back sanity (the w21 proof shape). */
        memset(rbuf, 0, sizeof rbuf);
        rc = pread(fd, rbuf, PROBE_LEN, (off_t)PROBE_SEC * 512);
        first8(rbuf, hex);
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 blkinit rd sec=%d n=%d "
                 "rc=%zd first=%s\n",
                 PROBE_SEC, PROBE_LEN, rc, rc > 0 ? hex : "-");
        mark(line);
        {
            int eq = (rc == PROBE_LEN)
                     && memcmp(rbuf, wbuf, PROBE_LEN) == 0;
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit match=%d\n",
                     eq);
            mark(line);
        }
        sys_stat_dump(fd);

        /* The reset door: write the x86 reset-control register
         * (0xCF9, RCR) directly -- the same silicon door the
         * kernel's BOOT_CF9 restart path asserts, and an arm the
         * leg's w17r machinery already watches (`w17r reset req
         * cf9` -> commit -> re-author -> generation 2). It is
         * deterministic: one outb, no device shutdown, no
         * protected->real transition.
         * The kernel's own paths all wedge in this VM before any
         * door write can land: reboot(RESTART) parks inside
         * machine_shutdown; sysrq 'c' panics then parks in the
         * post-dump loop; sysrq 'b' reaches emergency_restart's
         * DR/CR-write restart sequence but the null-IDT int3's
         * real-mode wander never faults (executes garbage CPUID
         * regions), so no SHUTDOWN exit arrives. The port write
         * is the honest hardware door the reset actually rides. */
        mark("veridian-ldd guest: w22 blkinit boot=1 "
             "crash=req\n");
        sync();
        {
            int pr = ioperm(VERIDIAN_RCR_PORT, 1, 1);
            snprintf(line, sizeof line,
                     "veridian-ldd guest: w22 blkinit "
                     "cf9 ioperm rc=%d\n", pr);
            mark(line);
            if (pr == 0) {
                /* RCR full-reset request (SYS_RST+FULL_RST);
                 * any nonzero byte opens the leg's door. */
                outb(VERIDIAN_RCR_FULL_RST, VERIDIAN_RCR_PORT);
                mark("veridian-ldd guest: w22 blkinit "
                     "cf9 outb returned (door denied)\n");
            }
        }
        goto park;
    }

    if (att == 1) {
        /* -- BOOT 2: the window must carry the pattern -- the
         * write landed on the backing BEFORE the reset and the
         * second boot reads it back. This read is the lane's
         * killer evidence. -- */
        int persist = (rc == PROBE_LEN)
                      && memcmp(rbuf, wbuf, PROBE_LEN) == 0;
        snprintf(line, sizeof line,
                 "veridian-ldd guest: w22 blkinit boot=2 "
                 "persist=%d\n", persist);
        mark(line);

        /* And the host-image delta the guest can see: the live
         * disk vs the pristine shipped image at the same window. */
        {
            int f = open("/disk.img", O_RDONLY);
            if (f >= 0) {
                unsigned char ibuf[PROBE_LEN]
                    __attribute__((aligned(4096)));
                memset(ibuf, 0, sizeof ibuf);
                ssize_t ir = pread(f, ibuf, PROBE_LEN,
                                   (off_t)PROBE_SEC * 512);
                int delta = (ir != PROBE_LEN)
                            || memcmp(ibuf, rbuf, PROBE_LEN) != 0;
                snprintf(line, sizeof line,
                         "veridian-ldd guest: w22 blkinit "
                         "imgdelta=%d\n", delta);
                close(f);
            } else {
                mark("veridian-ldd guest: w22 blkinit "
                     "imgdelta=? (no /disk.img)\n");
            }
            mark(line);
        }
        sys_stat_dump(fd);
        mark("veridian-ldd guest: w22 blkinit done\n");
        goto park;
    }

    /* Unexpected ledger state -- park without re-arming the
     * reset door; the leg's census names the divergence. */
    snprintf(line, sizeof line,
             "veridian-ldd guest: w22 blkinit unexp att=%u\n", att);
    mark(line);

park:
    /* init must not exit -- park so the leg's user-exit stream
     * keeps flowing (halt exits, the timed teardown census). */
    for (;;)
        pause();
}
