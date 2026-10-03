/*
 * cf9rst -- the guest-side native reset-door writer for the
 * w21-cf9-reset lane. Runs inside the Buildroot initramfs under the
 * Veridian VMX hypervisor; the leg's staged scripts invoke it from
 * the interactive shell (one door per boot generation):
 *
 *   cf9rst cf9  -- the PCI reset-control register at I/O port
 *                  0xCF9: the canonical Linux sequence -- inb the
 *                  latched byte, outb(byte|0x02) to raise SYS_RST,
 *                  outb(byte|0x0E) to raise FULL_RST. On ICH-class
 *                  silicon (QEMU ich9_rst_cnt_write) the write with
 *                  bit2 set asserts the platform reset; bit1/bit3
 *                  writes only latch. This is what
 *                  arch/x86/kernel/reboot.c emits on the
 *                  BOOT_CF9_SAFE/BOOT_CF9_FORCE arm.
 *
 *   cf9rst kbd  -- the i8042 CPU-reset pulse: a bounded status poll
 *                  on 0x64 (IBF clear, like i8042_wait_write), then
 *                  the pulse command 0xFE to the command port --
 *                  bit0 of the output byte low, so the controller
 *                  pulls the reset line. This is the BOOT_KBD arm.
 *
 * Evidence lines go raw on COM1 (ioperm+outb) so a console path the
 * reset tears down cannot eat them. The door write itself is a PIO
 * trap on this carrier -- the last line expected on the wire is the
 * `pre` marker; a `post` line means the door did not fire.
 *
 * Static binary (-static) -- no loader in initramfs.
 */
#include <stdio.h>
#include <string.h>
#include <sys/io.h>
#include <unistd.h>

/* Emit one line raw on COM1 with ioperm -- reaches the carrier's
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

static void emit(const char *line)
{
    com1_raw(line);
    com1_raw("\n");
}

#if defined(__x86_64__) || defined(__i386__)
static int door_cf9(void)
{
    if (ioperm(0xcf9, 1, 1) != 0) {
        emit("w21cf9 cf9 ioperm-deny");
        return 1;
    }
    emit("w21cf9 cf9 pre");
    /* The canonical sequence verbatim: read the latched control
     * byte, raise SYS_RST (bit1) -- on silicon this write only
     * latches -- then raise FULL_RST (bit2|bit3 with bit1): the
     * bit2 write is the one that resets the platform. */
    unsigned char cur = inb(0xcf9);
    outb(cur | 0x02, 0xcf9);
    outb(cur | 0x0e, 0xcf9);
    /* Unreachable while the door fires: the second write is the
     * reset. Landing here means the trap did not latch a req. */
    emit("w21cf9 cf9 post");
    return 0;
}

static int door_kbd(void)
{
    if (ioperm(0x60, 8, 1) != 0) {
        emit("w21cf9 kbd ioperm-deny");
        return 1;
    }
    emit("w21cf9 kbd pre");
    /* i8042_wait_write: spin on the status register until IBF
     * clears, bounded so a wedged status read cannot hang the
     * shell. The model's 0x04 status arm exits on the first read. */
    int spin = 100000;
    while ((inb(0x64) & 0x02) != 0 && --spin)
        ;
    /* The pulse command: 0xF0..0xFF with bit0 clear pulls the
     * reset line -- the door the BOOT_KBD arm writes ten times
     * before the loop falls to the next reboot vector. */
    outb(0xfe, 0x64);
    emit("w21cf9 kbd post");
    return 0;
}
#else
static int door_cf9(void) { emit("w21cf9 cf9 unsupported"); return 1; }
static int door_kbd(void) { emit("w21cf9 kbd unsupported"); return 1; }
#endif

int main(int argc, char **argv)
{
    if (argc != 2) {
        emit("w21cf9 usage: cf9rst cf9|kbd");
        return 2;
    }
    if (!strcmp(argv[1], "cf9"))
        return door_cf9();
    if (!strcmp(argv[1], "kbd"))
        return door_kbd();
    emit("w21cf9 usage: cf9rst cf9|kbd");
    return 2;
}
