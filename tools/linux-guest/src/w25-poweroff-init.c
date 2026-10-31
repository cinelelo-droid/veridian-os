/* w25-poweroff-init -- the guest-side poweroff driver for the
 * w25-acpi-poweroff lane. Runs as /init inside the packed cpio
 * (the cf9rst/net-init precedent: a tiny static persona, no
 * busybox), driving the guest's OWN orderly-shutdown path:
 *
 *   reboot(LINUX_REBOOT_CMD_POWER_OFF)
 *     -> kernel_power_off -> machine_power_off
 *     -> sys-off POWER_OFF handlers -> acpi_power_off (S5)
 *
 * -- the same syscall busybox `poweroff -f` and systemd poweroff
 * issue, so the kernel walks whatever door the FADT/DSDT tables
 * advertise (PM1a_CNT SLP_TYP|SLP_EN on this model when it is
 * present) or falls back to kernel_halt when it is not.
 *
 * Sequence: mark the request on COM1, sync() (the orderly-shutdown
 * courtesy the busybox applet does too), then the syscall. If the
 * call returns -- the kernel refused or fell back to halt -- the
 * miss is marked and pid-1 parks; init must not exit.
 *
 * Evidence lines go raw on COM1 (ioperm+outb) so a console path
 * that is already torn down cannot hide them; /dev/console is the
 * fallback when ioperm is denied.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <errno.h>
#include <fcntl.h>
#include <sys/reboot.h>
#include <sys/io.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <string.h>

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * serial log regardless of the tty/console plumbing state (the
 * whole point of the park-side evidence: a console path the
 * shutdown already tore still leaves the line). */
static void com1_raw(const char *s)
{
    int spin;
    if (ioperm(0x3f8, 8, 1) != 0)
        return;
    while (*s) {
        spin = 1 << 18;
        while ((inb(0x3f8 + 5) & 0x20) == 0 && --spin)
            ;
        outb((unsigned char)*s++, 0x3f8);
    }
    ioperm(0x3f8, 8, 0);
}

/* One marker to the serial log: COM1 raw is the PRIMARY path and
 * /dev/console only the fallback when ioperm is unavailable
 * (capabilitiy-dependent under a nested hypervisor). */
static void emit(const char *s)
{
    com1_raw(s);
    int fd = open("/dev/console", O_WRONLY | O_NOCTTY | O_NONBLOCK);
    if (fd >= 0) {
        if (write(fd, s, strlen(s)) < 0)
            { /* console gone is not a verdict */ }
        close(fd);
    }
}

/* Hex-emit one nibble/byte on COM1 via emit() chunks (keeps the
 * evidence path uniform -- same primary COM1, same fallback). */
static void emit_nybble(unsigned v)
{
    char c = (char)((v & 0xf) + '0');
    if (c > '9')
        c += 'a' - '9' - 1;
    char b[2] = { c, 0 };
    emit(b);
}

static void emit_hex8(unsigned long v)
{
    int i;
    for (i = 7; i >= 0; i--)
        emit_nybble((unsigned)(v >> (4 * i)));
}

static void emit_hex16(unsigned long v)
{
    int i;
    for (i = 15; i >= 0; i--)
        emit_nybble((unsigned)(v >> (4 * i)));
}

/* Read `path` into `buf` (cap `cap`); returns bytes read or -1. */
static int slurp(const char *path, unsigned char *buf, int cap)
{
    int fd = open(path, O_RDONLY);
    int n, tot = 0;
    if (fd < 0)
        return -1;
    while (tot < cap && (n = read(fd, buf + tot, cap - tot)) > 0)
        tot += n;
    close(fd);
    return tot;
}

static unsigned long rd32(const unsigned char *p)
{
    return (unsigned long)p[0] | ((unsigned long)p[1] << 8)
        | ((unsigned long)p[2] << 16) | ((unsigned long)p[3] << 24);
}

static unsigned long rd64(const unsigned char *p)
{
    return rd32(p) | (rd32(p + 4) << 32);
}

/* Dump the guest's view of the PM registers the FADT advertises --
 * verbatim evidence of which door the kernel actually parsed before
 * the poweroff fires. Fields: flags@112, pm1a evt/cnt@56/64,
 * SLEEP_CONTROL GAS @244 (addr at +4), SLEEP_STATUS GAS @256, and the
 * DSDT tail carrying \_S5_. All raw on COM1. */
static void dump_pm_regs(void)
{
    unsigned char facp[512];
    unsigned char dsdt_tail[24];
    int n = slurp("/sys/firmware/acpi/tables/FACP", facp, sizeof facp);
    if (n < 276) {
        emit("veridian-ldd guest: w25 facp missing\n");
        return;
    }
    emit("veridian-ldd guest: w25 facp fl=");
    emit_hex8(rd32(facp + 112));
    emit(" evt=");
    emit_hex8(rd32(facp + 56));
    emit(" cnt=");
    emit_hex8(rd32(facp + 64));
    emit(" sctl=");
    emit_hex16(rd64(facp + 248));
    emit(" ssts=");
    emit_hex16(rd64(facp + 260));
    emit("\n");

    /* The last 13 bytes of the DSDT are the hand-encoded root-scope
     * \_S5_ package; read them back verbatim. */
    {
        int fd = open("/sys/firmware/acpi/tables/DSDT", O_RDONLY);
        int n2 = 0, d;
        unsigned char tmp[256];
        if (fd < 0) {
            emit("veridian-ldd guest: w25 dsdt missing\n");
            return;
        }
        /* stream to the tail */
        {
            int last_start = -1, tot = 0;
            unsigned char buf[512];
            while ((d = read(fd, buf, sizeof buf)) > 0) {
                tot += d;
            }
            close(fd);
            fd = open("/sys/firmware/acpi/tables/DSDT", O_RDONLY);
            if (fd < 0) return;
            {
                int want = tot - 13;
                int off = 0;
                while (off < want && (d = read(fd, tmp, want - off > 256 ? 256 : want - off)) > 0)
                    off += d;
                while (n2 < 13 && (d = read(fd, dsdt_tail + n2, 13 - n2)) > 0)
                    n2 += d;
            }
            close(fd);
        }
        emit("veridian-ldd guest: w25 dsdt tail=");
        {
            int i;
            for (i = 0; i < n2; i++)
                emit_hex8(dsdt_tail[i]);
        }
        emit("\n");
    }
}

/* Scan /dev/kmsg for the ACPI lines loglevel=3 suppresses -- the
 * `(supports ...)` verdict and any eval error name the door's fate
 * verbatim. Each kmsg record is "prio,seq,usec,flags;TEXT"; emit the
 * text of records that mention the sleep/PM markers, bounded so a
 * chatty boot can't storm the serial log. */
static void scan_kmsg(void)
{
    static const char *const needles[] = {
        "supports", "ACPI Error", "ACPI Warning", "ACPI BIOS",
        "Sleep", "sleep", "_S5", "PM:", "power off", "No power",
    };
    static char buf[65536];
    int n, i, shown = 0;
    /* syslog(SYSLOG_ACTION_READ_ALL=3) -- the ring buffer itself,
     * no /dev node plumbing required. */
    n = syscall(SYS_syslog, 3, buf, (int)sizeof buf - 1);
    if (n <= 0) {
        emit("veridian-ldd guest: w25 kmsg miss\n");
        return;
    }
    {
        char *p = buf, *end = buf + n;
        buf[n] = 0;
        while (p < end && *p) {
            char *eol = p;
            while (eol < end && *eol && *eol != '\n')
                eol++;
            char *semi = p;
            while (semi < eol && *semi != ';')
                semi++;
            char *text = (semi < eol && *semi == ';') ? semi + 1 : p;
            char saved = *eol;
            *eol = 0;
            for (i = 0; i < (int)(sizeof needles / sizeof needles[0]); i++) {
                if (strstr(text, needles[i])) {
                    if (shown < 48) {
                        shown++;
                        emit("veridian-ldd guest: w25 kmsg: ");
                        emit(text);
                        emit("\n");
                    }
                    break;
                }
            }
            *eol = saved;
            if (!*eol)
                break;
            p = eol + 1;
        }
    }
    if (!shown)
        emit("veridian-ldd guest: w25 kmsg: no pm lines\n");
}

int main(void)
{
    emit("veridian-ldd guest: w25 poweroff req\n");
    /* sysfs for the ACPI table dump -- PID 1 carries CAP_SYS_ADMIN;
     * failure is non-fatal (the dump markers name it). */
    if (mount("sysfs", "/sys", "sysfs", 0, NULL) != 0)
        emit("veridian-ldd guest: w25 sysfs mount miss\n");
    dump_pm_regs();
    scan_kmsg();
    /* Orderly shutdown courtesy -- same as busybox poweroff: flush
     * the writeback caches before the kernel tears the machine
     * down. */
    sync();
    /* LINUX_REBOOT_CMD_POWER_OFF via the libc door -- identical to
     * reboot(LINUX_REBOOT_MAGIC1, MAGIC2, CMD_POWER_OFF, NULL).
     * Returns only on failure (EPERM, bad magic); on the door's
     * success path -- or on the kernel's halt fallback when no
     * power-off handler is registered -- pid-1 never comes back. */
    /* The kernel-driven door fires (or doesn't) inside reboot():
     * do_kernel_power_off -> acpi_power_off ->
     * acpi_hw_extended_sleep -> WAK_STS clear then the SLP_TYP|SLP_EN
     * door byte on the extended-sleep GAS ports. A miss (syscall
     * returns, or the do_exit fallback panic) is marked. */
    if (reboot(RB_POWER_OFF) != 0) {
        char b[64];
        int n = 0;
        const char *p = "veridian-ldd guest: w25 poweroff miss rc=";
        while (*p) b[n++] = *p++;
        b[n++] = (errno < 0) ? '-' : ' ';
        int e = errno < 0 ? -errno : errno;
        b[n++] = (char)('0' + (e / 10) % 10);
        b[n++] = (char)('0' + e % 10);
        b[n++] = '\n';
        b[n] = 0;
        emit(b);
    }
    /* init must not exit -- park so the leg's exit stream keeps
     * flowing past a refused door (halt exits, console traffic,
     * the timed teardown census). */
    for (;;)
        pause();
}
