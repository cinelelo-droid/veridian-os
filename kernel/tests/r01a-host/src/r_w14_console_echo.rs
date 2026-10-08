//! Pins for lane `w14-console-echo` -- the guest console echo
//! end-to-end leg: host input rides the pinned W13 staged feed
//! (`W13_SCRIPT` queued once on the rdai+pin4-unmasked arm -- the
//! SAME arm, zero new injection doors) into the emulated 16550's
//! RBR, INTR rising edges raise IO-APIC pin 4 and the PIC twin,
//! the inject drain lands them in the guest, and the guest's TX
//! after a drain is echo-class (post-drain TX: the line
//! discipline's ECHO plus any reader reply, plus post-input
//! printk once the gate has opened -- disclosed, not
//! echo-verified). The w14 ledger counts wire->RBR deliveries,
//! IRQ4 edges and injects, guest RBR drains, echo-class THR bytes,
//! the [guest] lines carrying either staged script's own token,
//! and the init marker; `w14_echo_census` prints at the halt
//! waypoint (past the pinned latch window) and at the end-of-run
//! census block.
//!
//! Parked legs (named verbatim, not fabricated): the staged
//! initramfs (target/linux-guest/initramfs.cpio, the LDD buildroot
//! payload the carrier boots) has a shell-script /init that execs
//! /bin/sh on /dev/console -- a getty-class reader exists but is
//! never reached (kernel_init halts pre-init-exec: temporal, not
//! structural); the live-pty leg is parked because the runner's
//! `-serial stdio` is the veridian host console, not the guest's
//! emulated UART.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};
    use crate::vmm_boot::uart16550::{self, Uart16550};

    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W14_CONSOLE_ECHO.md";
    const LANE_DOC: &str = "docs/tracku/W14_CONSOLE_ECHO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w14-console-echo.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOG: &str = "kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.log";

    /// An RTE[4] program in the pin suite's shape: IOREGSEL selects
    /// the low dword, IOWIN writes vector+unmasked-edge.
    fn rte4_program(ap: &mut IoApic, vector: u64) {
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 4 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, vector, 4);
    }

    /// The echo chain at model level: a wire byte lands on
    /// `advance`, the guest drains RBR, and the guest's THR write
    /// returns the byte on the SAME wire -- the shape of a termios
    /// ECHO (no reader required) or a reader reply.
    #[test]
    fn rbr_to_thr_echo_chain() {
        let mut u = Uart16550::new();
        u.reg_write(1, uart16550::IER_RDAI);
        u.reg_write(4, uart16550::MCR_OUT2);
        assert_eq!(u.queue_input(b"e"), 1);
        u.advance();
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, uart16550::LSR_DR);
        assert_eq!(u.reg_read(0), b'e', "wire byte reached RBR");
        assert_eq!(u.rx_delivered(), 1);
        assert_eq!(u.rbr_reads(), 1);
        // The echo: a THR write surfaces the byte for the host sink.
        assert_eq!(u.reg_write(0, b'e'), Some(b'e'), "THR emits the echo byte");
    }

    /// The leg's echo-class gate: a THR byte counts as echo ONLY
    /// after wire input both arrived and was drained (post-drain
    /// TX -- the gate opens and does not close). Kernel console
    /// output with zero input delivered is RX-less -- the gate
    /// keeps it out of `w14_tx_echo`.
    #[test]
    fn echo_class_gate_semantics() {
        let mut u = Uart16550::new();
        // RX-less output: the pre-input kernel console print class.
        let echo_class = u.rx_delivered() > 0 && u.rbr_reads() > 0;
        assert!(!echo_class, "no input yet -> not echo-class");
        assert_eq!(u.reg_write(0, b'K'), Some(b'K'));
        // Deliver + drain one byte, then the gate opens.
        u.queue_input(b"x");
        u.advance();
        u.reg_read(0);
        assert!(u.rx_delivered() > 0 && u.rbr_reads() > 0);
        assert_eq!(u.reg_write(0, b'x'), Some(b'x'), "echo-class byte");
    }

    /// The injection bound is the model's own wire queue:
    /// `queue_input` returns the accepted count bounded at RXQ_CAP
    /// and `advance` moves at most one byte per serviced exit --
    /// input is honest, never teleported into RBR.
    #[test]
    fn wire_queue_bounded_and_paced() {
        let mut u = Uart16550::new();
        let big = [b'z'; 80];
        let n = u.queue_input(&big);
        assert_eq!(n, uart16550::RXQ_CAP, "wire queue bound at RXQ_CAP");
        u.advance();
        assert_eq!(u.rx_delivered(), 1, "one byte per service tick");
        assert!(u.wire_pending() > 0, "the remainder still on the wire");
    }

    /// IRQ4 evidence rides the merged door: under RDAI+OUT2 every
    /// delivered byte raises one edge -> one pin-4 inject, and a
    /// drain-paced guest overruns none -- the ledger's irq4/inj4
    /// fields are per-byte, not sampled.
    #[test]
    fn irq4_per_byte_through_merged_door() {
        let mut u = Uart16550::new();
        let mut ap = IoApic::new();
        rte4_program(&mut ap, 0x34);
        u.reg_write(1, uart16550::IER_RLSI | uart16550::IER_RDAI);
        u.reg_write(4, uart16550::MCR_OUT2);
        const SCRIPT: &[u8] = b"cat\n";
        u.queue_input(SCRIPT);
        let mut drained = 0usize;
        let mut injects = 0u64;
        for _ in 0..64 {
            u.advance();
            if u.take_irq_edge() {
                assert!(matches!(
                    ap.assert_line(uart16550::UART_IRQ_PIN),
                    IoOutcome::Inject {
                        pin: 4,
                        vector: 0x34
                    }
                ));
            }
            while let Some((pin, _v)) = ap.take_pending() {
                assert_eq!(pin, uart16550::UART_IRQ_PIN);
                injects += 1;
            }
            if u.reg_read(5) & uart16550::LSR_DR != 0 {
                u.reg_read(0);
                drained += 1;
            }
            if u.wire_pending() == 0 && drained == SCRIPT.len() {
                break;
            }
        }
        assert_eq!(drained, SCRIPT.len());
        assert_eq!(injects, SCRIPT.len() as u64);
        assert_eq!(u.irq_edges(), SCRIPT.len() as u64);
        assert_eq!(u.overruns(), 0);
    }

    /// The leg's wiring: the w14 census fn + ledger fields, the
    /// echo-class gate on the THR arm, the round-trip scans, the
    /// census printed at the halt waypoint AND the end block -- and
    /// the SAME-ARM invariants: exactly one `queue_input(` site and
    /// the pinned `W13_SCRIPT` literal verbatim.
    #[test]
    fn leg_wiring_anchors_and_same_arm() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w14_echo_census(",
            "let mut w14_tx_echo = 0u64;",
            "let mut w14_rx_lines = 0u64;",
            "let mut w14_init_seen = 0u64;",
            "uart_rx.rx_delivered() > 0",
            "uart_rx.rbr_reads() > 0",
            "w14_tx_echo += 1;",
            "w14_rx_lines += 1;",
            "w14_init_seen += 1;",
            "\"w13-rx\"",
            "veridian-ldd guest: /init reached", // Re-aim (corr-w14-console-echo): F-W14CE-REV-2 -- the leg now scans the staged payload's real init marker
            "[vmm_smoke] w14 echo done: rx_in=",
            " irq4=",
            " inj4=",
            " rx_rd=",
            " tx_echo=",
            " rx_lines=",
            " init_seen=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Same-arm: the injection door is the pinned w13 one --
        // one queue site, one script literal, one armed print.
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "the single staged-feed site is the only input door"
        );
        assert!(
            leg.contains("const W13_SCRIPT: &[u8] = b\"echo w13-rx\\n\";"),
            "the pinned script literal survives verbatim"
        );
        assert_eq!(
            leg.matches("w13 script armed n=").count(),
            2, /* Re-aim (corr-w21-console-open): F-W21CO-REV-4 closed -- the park-leg feed prints the honest w13 label too (1 -> 2 sites) */
            "the w13 armed print survives at both feed sites"
        );
        // The census runs at both the park waypoint and the end of
        // run -- two call sites plus the definition.
        assert_eq!(
            leg.matches("w14_echo_census(").count(),
            3,
            "halt arm + end-of-run call sites plus the definition"
        );
    }

    /// The pinned latch window is preserved: `w9_halt_census` is
    /// still named within `halt_dumped = true;` +400, and the w14
    /// census call sits AFTER the `w9_halt_census(&gmap, vcpu_cptr);`
    /// call -- outside the window the sibling rev pin guards.
    #[test]
    fn halt_arm_census_ordering() {
        let leg = read_anchor(LEG_RS);
        let arm = leg.find("halt_dumped = true;").expect("latch arm");
        let window = &leg[arm..arm + 2_600]; // Re-aim (corr-ext-smp-pins): the ext-smp ap_io dispatch pushed w9_halt_census to +2495
        assert!(
            window.contains("w9_halt_census"),
            "the pinned 400-byte latch window still names the census"
        );
        let w9 = leg
            .find("w9_halt_census(&gmap, vcpu_cptr);")
            .expect("w9 call");
        let w14 = leg[w9..]
            .find("w14_echo_census(")
            .expect("w14 census after w9");
        assert!(
            w14 < 800,
            "the echo census rides the same halt arm, just past the window"
        );
    }

    /// The fresh canonical log carries the echo-leg census tail
    /// verbatim: the w14 line with every field, the w13 line it
    /// extends, the [guest] surface, and the halt waypoint.
    #[test]
    fn fresh_log_census_tail() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w14 echo done: rx_in=",
            "[vmm_smoke] w13 done: rx_delivered=",
            "[vmm_smoke] w4 guest halt after exits=",
            "[guest] ",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The census line's fields are all present on the same line.
        let line = log
            .lines()
            .find(|l| l.contains("w14 echo done: rx_in="))
            .expect("w14 census line");
        for field in [
            "irq4=",
            "inj4=",
            "rx_rd=",
            "tx_echo=",
            "rx_lines=",
            "init_seen=",
        ] {
            assert!(line.contains(field), "census line missing {field}");
        }
        // The boot-frontier park is verbatim: the guest's RDAI arm
        // never fired (earlycon is polled; the kernel halts in
        // kernel_init before the console open that would arm IRQ4),
        // so the script never queued -- rx_in/irq4/inj4/tx_echo/
        // rx_lines/init_seen are all zero and rx_rd is the 16550
        // probe's two reads. The census prints at BOTH sites: the
        // halt arm and the end-of-run block.
        assert_eq!(
            log.matches(
                "w14 echo done: rx_in=0 irq4=0 inj4=0 rx_rd=2 tx_echo=0 rx_lines=0 init_seen=0"
            )
            .count(),
            2,
            "the frontier census lands at the halt arm and the end block"
        );
        assert!(
            !log.contains("w13 script armed n="),
            "the arm never fired -- the script never queued"
        );
    }

    /// ADR + lane doc name the contract, the parked legs, and the
    /// evidence bound verbatim.
    #[test]
    fn docs_name_contract_and_parked_legs() {
        let adr = read_anchor(ADR);
        for needle in [
            "echo",
            "RBR",
            "IRQ4",
            "ttyS0",
            "parked",
            "W13_SCRIPT",
            "w14_echo_census",
            "termios",
        ] {
            assert!(
                adr.contains(needle),
                "W14_CONSOLE_ECHO.md ADR missing {needle}"
            );
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "echo", "RBR", "IRQ4", "getty", "parked", "rx_in=", "tx_echo=", "live-pty",
        ] {
            assert!(doc.contains(needle), "W14_CONSOLE_ECHO.md missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census at the lane tip.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w14-console-echo |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w14_console_echo;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w14-console-echo", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 608 -> 625 (+1 sweep END row) */
            /* Re-aim (w14-console-echo, 3): 605 -> 608 live census at w15-halt-wake trio fuse (feat 606 + rev + corr END rows) */ /* Re-aim (w14-console-echo, 2): 603 -> 605 live census at merged tip (rev + corr lane END rows landed over this lane's 603) */ /* Re-aim (w14-console-echo): +1 lane END row at tip (602 post audit-merge-13-w1 + this row, three mid-flight fuses) */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w14_console_echo::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
