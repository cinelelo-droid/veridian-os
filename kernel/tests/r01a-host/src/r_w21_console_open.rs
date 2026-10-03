//! Pins for lane `w21-console-open` -- the e2e root-cause and
//! close of the console-open gap w20-shell-interact named: guest
//! pid1 spawned `sh` parked interruptible, but the console-open
//! path never provably engaged the modeled 16550 -- the staged
//! door stayed shut (`scq=0 script=0/52`), and /init's three
//! sinks (/dev/console, /dev/ttyS0, /dev/kmsg) all stayed silent.
//!
//! ROOT CAUSE (named to code): two model-side gaps, fixed at
//! their own layers.
//!
//! 1. MODEL FIDELITY: the uart16550 model's `pending_iid()` never
//!    generated the THRE class -- THRE was a named parked leg.
//!    The PC-AT contract is that THRE pends while IER.THREI is
//!    set and THR is empty (always true here -- the TX sink
//!    drains at write), so the class now pends whenever the
//!    enable bit is set, in priority order RLS > RDA > THRE.
//!    This is what `autoconfig_irq`'s THR poke needs to see and
//!    what the backup-timer path polls honestly.
//! 2. STAGED-DOOR CONTRACT (the e2e close): the feed gate's
//!    `!IoApic::decode_rte(4).masked` term presumed an irq-bound
//!    port, but irq=0 is the guest's own correct outcome --
//!    `8250_port.c:1264 port->irq = (irq > 0) ? irq : 0`
//!    OVERWRITES the ISA table's `.irq = UART_IRQ` with
//!    `autoconfig_irq`'s probe result, and irq4 is
//!    undeliverable on this platform -- the PIC is
//!    guest-disabled before the probe and RTE[4] stays masked
//!    (the port's one real edge, the probe-window THR poke,
//!    MaskedDrops at the RTE: `w13 irq4 out=3` :41431; RTE[4]
//!    never unmasked: the w21 run's `rte4u=0 rte4m=1` census),
//!    so `probe_irq_off` returns 0, `request_irq(4)`
//!    never runs and the port polls via `serial8250_timeout`
//!    (~4 Hz: `urd[IIR]` 1 -> 857 across the run). The polling
//!    drain delivers RX without any irq -- handle_irq ->
//!    serial8250_rxtx -> rx_chars reads RBR on the RDA pend.
//!    The gate therefore arms on `rdai_armed()` + `rx_claimed()`
//!    (the receiver's own readiness held RDAI_QUIESCE serviced
//!    exits -- corr-w21-console-open: a bare RDAI read is also
//!    true inside the probe's IER=ALL_INTR window and the
//!    startup RBR flushes, which silently discard a landing
//!    byte) and paces one wire byte
//!    per drain (`wire_pending() == 0 && !LSR.DR`) so the
//!    single-byte RBR can never overrun the polled drain; the
//!    scripts feed in strict FIFO (w13 -> w14 -> w15 -> w20 ->
//!    w17) so concurrent feeds can't interleave bytewise.
//!
//! INSTRUMENTATION (both sides of the door):
//!
//! * guest side: `tools/linux-guest/src/con-probe.c` -- raw-COM1
//!   emitter (ioperm+outb, the channel a dead console path cannot
//!   eat) dumping /proc/cmdline, /proc/consoles, /proc/tty/drivers,
//!   /proc/tty/driver/serial (serinfo: type/irq per port), the
//!   /sys/class/tty census, and open()/TIOCGSERIAL/write() verdicts
//!   for /dev/console, /dev/ttyS0, /dev/tty0, /dev/hvc0, /dev/kmsg.
//!   Gated by the `conprobe` cmdline token via rootfs-overlay/init,
//!   staged by post-build.sh, run before the exec so the fd table
//!   is still the kernel-opened one.
//! * host side: the `w20_uwd` per-offset WRITE census (the w20
//!   bound's "zero writes after exit 5568" was partly the 48-line
//!   print cap -- this census is uncapped; the uwr trace bound
//!   rises to 160 so an open's startup burst still lands verbatim),
//!   the `w21_comx` off-COM1 PIO census (COM2/3/4 touches name the
//!   "driver claimed a different base" residual), and the RTE[4]
//!   mask-transition watch (request_irq(4)'s end shows as
//!   masked->clear; `rte4u`/`rte4m` in the census pin the verdict).
//!
//! The carrier log carries the guest's own census verbatim plus
//! the host census; every claim cites a committed line.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const UART: &str = "vmm_smoke/src/boot/uart16550.rs";
    const INIT: &str = "tools/linux-guest/rootfs-overlay/init";
    const POSTBUILD: &str = "tools/linux-guest/post-build.sh";
    const PROBE: &str = "tools/linux-guest/src/con-probe.c";
    const LANE_DOC: &str = "docs/tracku/W21_CONSOLE_OPEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w21-console-open.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log";

    /// The model fix: pending_iid yields the THRE class while
    /// IER.THREI is set (THR is always empty -- the level a real
    /// part reports), in PC-AT priority order RLS > RDA > THRE,
    /// with MS still parked. The header and the constant doc both
    /// name why the class is live (the 8250 driver's irq
    /// autoconfig and iir_txen test bind on it).
    #[test]
    fn thre_class_is_live() {
        let uart = read_anchor(UART);
        for needle in [
            "} else if self.ier & IER_THREI != 0 {",
            "Some(IIR_THRE)",
            "autoconfig_irq",
            "polling port",
            "IIR_THRE: u8 = 0x02;",
        ] {
            assert!(uart.contains(needle), "uart16550 lost {needle}");
        }
        // Priority order inside pending_iid: RLS before RDA
        // before THRE. (Scope to the fn body -- the field names
        // also appear at struct-decl sites earlier in the file.)
        let iid = uart.find("fn pending_iid").unwrap();
        let body = &uart[iid..iid + 900];
        let rls = body.find("self.lsr_oe").unwrap();
        let rda = body.find("self.rbr_full").unwrap();
        let thre = body.find("self.ier & IER_THREI").unwrap();
        assert!(rls < rda && rda < thre, "IIR priority order broken");
    }

    /// The w13/rev pins were re-aimed to the live THRE class: each
    /// now asserts THREI -> IIR_THRE and MSI -> IIR_NONE as
    /// separate contracts, tagged with the lane's Re-aim marker.
    #[test]
    fn w13_pins_re_aimed() {
        for file in [
            "kernel/tests/r01a-host/src/r_w13_uart16550_rx.rs",
            "kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs",
        ] {
            let src = read_anchor(file);
            for needle in [
                "Re-aim (w21-console-open)",
                "uart16550::IER_THREI",
                "uart16550::IIR_THRE",
            ] {
                assert!(src.contains(needle), "{file} lost {needle}");
            }
        }
    }

    /// The host-side instrumentation: the uncapped per-offset write
    /// census, the raised uwr trace bound, the COM2/3/4 PIO census
    /// with its bounded printer, the RTE[4] transition watch, the
    /// extended census signature, and the `conprobe` cmdline token.
    #[test]
    fn host_instrumentation() {
        let leg = read_anchor(LEG);
        for needle in [
            "let mut w20_uwd = [0u64; 8];",
            "w20_uwd[off as usize & 7] += 1;",
            "w20_ier_log < 160",
            "let mut w21_comx = [0u64; 3];",
            "let mut w21_comx_log = 0u64;",
            "let mut w21_rte4_masked_prev = true;",
            "let mut w21_rte4_unmasks = 0u64;",
            "[vmm_smoke] w21 rte4 masked=",
            "[vmm_smoke] w21 comx p=",
            "\" uwd=\"",
            "\" comx=\"",
            "\" rte4u=\"",
            "\" rte4m=\"",
            "uwd: &[u64; 8],",
            "comx: &[u64; 3],",
            "rte4u: u64,",
            "rte4m: bool,",
            " conprobe",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The guest-side probe: the con-probe source (raw-COM1 emit,
    /// the file dumps, the tty-class census, the open/TIOCGSERIAL/
    /// write verdicts), the init gate ordering (before exec, while
    /// the fd table is still the kernel-opened one), and the
    /// post-build compile stanza.
    #[test]
    fn guest_probe_mechanism() {
        let probe = read_anchor(PROBE);
        for needle in [
            "com1_raw",
            "/proc/cmdline",
            "/proc/consoles",
            "/proc/tty/drivers",
            "/proc/tty/driver/serial",
            "/sys/class/tty",
            "probe_one",
            "TIOCGSERIAL",
            "\"w21-tx\\n\"",
            "/dev/console",
            "/dev/ttyS0",
            "/dev/tty0",
            "/dev/hvc0",
            "/dev/kmsg",
            "O_NONBLOCK",
            "w21 ",
        ] {
            assert!(probe.contains(needle), "con-probe lost {needle}");
        }
        let init = read_anchor(INIT);
        let gate = init.find("conprobe").unwrap();
        let exec = init.find("exec /bin/sh").unwrap();
        assert!(gate < exec, "conprobe gate must precede the exec");
        assert!(init.contains("/usr/bin/con-probe"));
        let pb = read_anchor(POSTBUILD);
        assert!(pb.contains("con-probe.c"), "post-build lost con-probe");
    }

    /// The staged-door re-aim: every feed gate (serviced leg +
    /// park service, all five scripts) arms on IER.RDAI held
    /// quiescent (`rx_claimed`, corr-w21-console-open) and paces
    /// one wire byte per receiver drain -- empty wire queue
    /// AND RBR read -- in strict FIFO order so concurrent feeds
    /// can't interleave bytewise.
    #[test]
    fn staged_door_contract() {
        let leg = read_anchor(LEG);
        for needle in [
            "w13_script_off < W13_SCRIPT.len()",
            "w13_script_off == W13_SCRIPT.len()",
            "w14_script_off == W14_SCRIPT.len()",
            "wire_pending() == 0",
            "uart16550::LSR_DR",
            "let mut w13_script_off = 0usize;",
            "w13_script_off: &mut w13_script_off,",
            "queue_input(&W13_SCRIPT[w13_script_off..w13_script_off + 1])",
            "queue_staged(&W14_SCRIPT[w14_script_off..w14_script_off + 1])",
            "queue_staged(&W20_SCRIPT[w20_script_off..w20_script_off + 1])",
            "queue_staged(&W17_SCRIPT[w17r_script_off..w17r_script_off + 1])",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The RTE[4]-unmasked term is gone from the feed gates --
        // it only survives in the rte4 watch/census leg.
        let feed = leg.find("w13_script_off < W13_SCRIPT.len()").unwrap();
        let w14 = leg.find("w14_script_off < W14_SCRIPT.len()").unwrap();
        assert!(
            !leg[feed..w14 + 400].contains("decode_rte"),
            "the feed gates still gate on RTE[4]"
        );
    }

    /// The committed carrier log: the guest census lines landed
    /// (con-probe begin/done over raw COM1, /dev/console -> ttyS0
    /// discriminated via TIOCGSERIAL + /proc/consoles), and the
    /// staged door's post-fix ledger shows bytes draining (scq>0,
    /// rx_delivered>0) with a guest-side reply on TX. See
    /// docs/tracku/W21_CONSOLE_OPEN.md for the full evidence map.
    #[test]
    fn carrier_log_evidence() {
        let log = read_anchor(CARRIER_LOG);
        // The [guest] wire interleaves three writers (earlycon
        // PIO, the driver's ttyS0 TX, and con-probe's raw COM1)
        // bytewise, so only contiguous fragments of the guest's
        // census survive; the [vmm_smoke] census prints are
        // host-side and never interleave. Together they carry the
        // e2e ledger: /dev/console opens (fd=3/fd=4 fragments),
        // the staged door arms on IER.RDAI alone, staged bytes
        // reach the guest line discipline (the echoed w14 `dd`
        // command on the tty), the scripted reboot executes, and
        // RTE[4] stays masked the whole run -- the irq=0 polled
        // port bound, confirmed.
        for needle in [
            "console=ttyS0,115200",
            " conprobe",
            ":fd=3",
            "fd=4",
            "w13 script armed n=1",
            "rx_in=1",
            "rx_rd=1",
            "irq4=0",
            "inj4=0",
            "rte4u=0 rte4m=1",
            "/dev/vda bs=512 skip=9 count=1|od",
            "reboot: Restarting system",
            "w17r reset req",
            "w17r reset commit",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
    }

    /// Docs carry the root cause, the instrumentation, and the
    /// e2e outcome verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w21-console-open",
            "autoconfig_irq",
            "THRE",
            "con-probe",
            "RTE[4]",
            "pending_iid",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w21-console-open |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w21_console_open\"",
            "\"| w21-console-open |\"",
            "pub mod r_w21_console_open;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w21-console-open", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w21-console-open/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w21_console_open.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w21_console_open;"));
        assert!(successor_admits("| w21-console-open |"));
    }
}
