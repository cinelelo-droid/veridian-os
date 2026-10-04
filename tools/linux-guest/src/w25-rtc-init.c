/* w25-rtc-init -- the guest-side wall-clock driver for the
 * w25-rtc-wallclock lane. Runs as /init inside the packed cpio
 * (the cf9rst/w25-poweroff precedent: a tiny static persona, no
 * busybox), reading the MC146818 RTC the way `hwclock --show`
 * does -- the raw 0x70 index / 0x71 data door under ioperm.
 *
 * Sequence: mark the request on COM1, claim the two door ports,
 * poll register A's UIP bit until the update-in-progress window
 * closes (the spec-safe read point), then walk the calendar
 * registers seconds/minutes/hours/day/month/year + the century
 * byte at 0x32 and print them verbatim. Register B is read
 * first because it carries the decode mode (DM = binary vs BCD,
 * 24/12 hour) -- the parsed wall line decodes per those bits,
 * never assumes BCD.
 *
 * Cross-check: sysinfo(2).uptime is jiffies-derived on this
 * kernel (the tickprobe precedent) and times(2) returns clock
 * ticks straight off jiffies_64; a 1.2 s nanosleep straddles
 * one emulated second boundary, so the second wall read must
 * land a different `sec`. time(2) shows the kernel's own wall
 * clock -- the rtc_cmos hctosys seed, if the boot probe set it.
 *
 * Evidence lines go raw on COM1 (ioperm+outb) so a console path
 * that is already torn down cannot hide them; /dev/console is
 * the fallback when ioperm is denied.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <errno.h>
#include <fcntl.h>
#include <sys/io.h>
#include <sys/syscall.h>
#include <sys/sysinfo.h>
#include <sys/times.h>
#include <time.h>
#include <unistd.h>
#include <string.h>

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * serial log regardless of the tty/console plumbing state. */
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
 * /dev/console only the fallback when ioperm is unavailable. */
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

/* Decimal emit -- small positive numbers only (register values,
 * counts, seconds). */
static void emit_num(unsigned long v)
{
    char buf[24];
    int i = (int)sizeof buf;
    buf[--i] = 0;
    if (v == 0)
        buf[--i] = '0';
    while (v) {
        buf[--i] = (char)('0' + v % 10);
        v /= 10;
    }
    emit(&buf[i]);
}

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
    for (i = 1; i >= 0; i--)
        emit_nybble((unsigned)(v >> (4 * i)));
}

/* MC146818 door read: select `idx` on 0x70, read 0x71 -- the
 * CMOS_READ() idiom the kernel's rtc_cmos driver itself uses. */
static unsigned char rtc_read(unsigned char idx)
{
    outb(idx, 0x70);
    return inb(0x71);
}

static unsigned bcd(unsigned char v)
{
    return ((v >> 4) & 0xf) * 10 + (v & 0xf);
}

/* Decode one calendar register per register B's data mode:
 * DM=0 -> BCD, DM=1 -> binary. */
static unsigned dec(unsigned char v, int binary)
{
    return binary ? (unsigned)v : bcd(v);
}

struct wall {
    unsigned sec, min, hour, dow, dom, mon, year, cen;
    int pm; /* hour byte bit7: the PM meridian under the 12h face */
};

static void read_wall(struct wall *w, int binary)
{
    w->sec = dec(rtc_read(0x00), binary);
    w->min = dec(rtc_read(0x02), binary);
    w->hour = dec(rtc_read(0x04) & 0x7f, binary);
    /* Bit7 of the hour byte is the PM meridian under the 12h
     * face (outside DM's scope) -- re-read the same register
     * inside the UIP-stable sweep so the masked decode above
     * stays the single calendar value. */
    w->pm = (rtc_read(0x04) & 0x80) != 0;
    w->dow = dec(rtc_read(0x06), binary);
    w->dom = dec(rtc_read(0x07), binary);
    w->mon = dec(rtc_read(0x08), binary);
    w->year = dec(rtc_read(0x09), binary);
    /* Century (0x32) is outside DM's scope -- silicon serves
     * it as a fixed BCD byte and this model serves it
     * verbatim, so decode BCD unconditionally. */
    w->cen = bcd(rtc_read(0x32));
}

static void emit_wall(const struct wall *w, int h24)
{
    emit_num(w->cen * 100 + w->year);
    emit("-");
    if (w->mon < 10) emit("0");
    emit_num(w->mon);
    emit("-");
    if (w->dom < 10) emit("0");
    emit_num(w->dom);
    emit(" ");
    if (w->hour < 10) emit("0");
    emit_num(w->hour);
    emit(":");
    if (w->min < 10) emit("0");
    emit_num(w->min);
    emit(":");
    if (w->sec < 10) emit("0");
    emit_num(w->sec);
    /* Under the 12h face the bare hour is ambiguous -- qualify
     * the meridian (the PM bit captured off the hour byte). */
    if (!h24)
        emit(w->pm ? " PM" : " AM");
}

static void emit_epoch(unsigned long secs)
{
    /* Days-to-civil (Howard Hinnant's algorithm, proleptic
     * Gregorian) -- the kernel's own rtc_tm_to_time decode. */
    unsigned long days = secs / 86400;
    unsigned rem = (unsigned)(secs % 86400);
    unsigned long z = days + 719468;
    unsigned long era = z / 146097;
    unsigned long doe = z - era * 146097;
    unsigned long yoe = (doe - doe / 1460 + doe / 36524
        - doe / 146096) / 365;
    unsigned long y = yoe + era * 400;
    unsigned long doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    unsigned long mp = (5 * doy + 2) / 153;
    unsigned d = (unsigned)(doy - (153 * mp + 2) / 5 + 1);
    unsigned m = (unsigned)(mp < 10 ? mp + 3 : mp - 9);
    if (m <= 2)
        y += 1;
    emit_num(y);
    emit("-");
    if (m < 10) emit("0");
    emit_num(m);
    emit("-");
    if (d < 10) emit("0");
    emit_num(d);
    emit(" ");
    emit_num(rem / 3600);
    emit(":");
    if ((rem / 60) % 60 < 10) emit("0");
    emit_num((rem / 60) % 60);
    emit(":");
    if (rem % 60 < 10) emit("0");
    emit_num(rem % 60);
}

int main(void)
{
    emit("veridian-ldd guest: w25rtc req\n");

    if (ioperm(0x70, 2, 1) != 0) {
        emit("veridian-ldd guest: w25rtc ioperm miss\n");
        for (;;)
            pause();
    }

    /* The spec read point: poll register A until UIP clears --
     * once bit 7 drops, the calendar fields are stable for the
     * remainder of the update cycle. Bound the spin so a stuck
     * UIP can't wedge the persona. */
    {
        unsigned long polls = 0;
        unsigned char a;
        do {
            a = rtc_read(0x0a);
            polls++;
        } while ((a & 0x80) && polls < 4000000);
        emit("veridian-ldd guest: w25rtc uip polls=");
        emit_num(polls);
        emit(" last=0x");
        emit_hex8(a);
        emit("\n");
    }

    /* Register B first: DM selects BCD vs binary, 24/12 the hour
     * face -- the parse below follows whatever the guest finds. */
    {
        unsigned char b = rtc_read(0x0b);
        int binary = (b & 0x04) != 0;
        int h24 = (b & 0x02) != 0;
        struct wall w0, w1;
        struct timespec req = { 1, 200 * 1000 * 1000 };
        struct sysinfo si;
        struct tms tms;
        time_t rt;
        long j0, j1;

        read_wall(&w0, binary);

        /* Raw register evidence -- the bytes the parsed line is
         * decoded from, verbatim. */
        emit("veridian-ldd guest: w25rtc regs dm=");
        emit_num(binary);
        emit(" 24h=");
        emit_num(h24);
        emit(" sec=0x");
        emit_hex8(rtc_read(0x00));
        emit(" min=0x");
        emit_hex8(rtc_read(0x02));
        emit(" hr=0x");
        emit_hex8(rtc_read(0x04));
        emit(" dow=0x");
        emit_hex8(rtc_read(0x06));
        emit(" dom=0x");
        emit_hex8(rtc_read(0x07));
        emit(" mon=0x");
        emit_hex8(rtc_read(0x08));
        emit(" yr=0x");
        emit_hex8(rtc_read(0x09));
        emit(" cen=0x");
        emit_hex8(rtc_read(0x32));
        emit(" B=0x");
        emit_hex8(b);
        emit("\n");

        /* The parsed wall clock, decoded per DM. */
        emit("veridian-ldd guest: w25rtc wall ");
        emit_wall(&w0, h24);
        emit("\n");

        /* The kernel's own wall clock (time(2)) -- the rtc_cmos
         * hctosys seed if the boot probe bound it. */
        rt = time((time_t *)0);
        emit("veridian-ldd guest: w25rtc date ");
        emit_epoch((unsigned long)rt);
        emit("\n");

        /* Jiffies witness: times() returns clock ticks off
         * jiffies_64; sysinfo.uptime is the classic derived
         * readout. */
        j0 = (long)times(&tms);
        nanosleep(&req, (void *)0);
        j1 = (long)times(&tms);
        read_wall(&w1, binary);

        emit("veridian-ldd guest: w25rtc wall2 ");
        emit_wall(&w1, h24);
        emit("\n");

        emit("veridian-ldd guest: w25rtc chk up=");
        if (sysinfo(&si) == 0)
            emit_num((unsigned long)si.uptime);
        else
            emit("nan");
        emit(" j0=");
        emit_num((unsigned long)j0);
        emit(" dj=");
        emit_num((unsigned long)(j1 - j0));
        emit(" rtc_adv=");
        emit_num(w1.sec != w0.sec || w1.min != w0.min ? 1 : 0);
        emit("\n");

        emit("veridian-ldd guest: w25rtc done\n");
    }

    /* init must not exit -- park so the leg's exit stream keeps
     * flowing to the halt bound and the teardown census. */
    for (;;)
        pause();
}
