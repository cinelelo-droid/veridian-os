//! Pins for lane `w13-uart16550-rx` -- the honest RX half of the
//! 16550 UART the linux_leg carrier's COM1 console uses: until this
//! lane the surface was TX-only (`con::Uart` line-buffers guest
//! output, `con::uart_in` answered fixed LSR/0), so `LSR.DR` never
//! set, RBR never delivered a byte, and IRQ4 never asserted.
//!
//!   * `vmm_smoke/src/boot/uart16550.rs` -- the `Uart16550`
//!     register-file model: RBR drain clearing DR, LSR.DR/LSR.OE
//!     semantics, IER.RDAI/RLSI gating, computed IIR INT-ID priority
//!     decode (RLS > RDA; THRE/MS never generated -- named parked
//!     legs), DLAB steering to DLL/DLM, MCR.OUT2 gating the INTR
//!     line, and the bounded host-side wire queue `advance()` shifts
//!     one byte per serviced exit (the Pit2-class ~10 ms quantum,
//!     not baud-accurate -- named bound).
//!   * `vmm_smoke/src/linux_leg.rs` -- the fused port dispatch
//!     routes `0x3F8..=0x3FF` reads/writes through `reg_read`/
//!     `reg_write` (THR bytes still feed the host sink), per-exit
//!     `advance` + `take_irq_edge` hands rising INTR edges to
//!     `ioapic.assert_line(UART_IRQ_PIN)` -- pin 4, IRQ4 -> GSI4
//!     identity (no MADT ISO overrides it) -- the same merged
//!     inject door the HPET/PIT/RTC legs ride; the scripted input
//!     queues once the guest's IRQ4 path is masked-ready
//!     (IER.RDAI armed AND RTE[4] unmasked). The w13-pic-8259 PIC
//!     binding is the named follow-up input.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};
    use crate::vmm_boot::uart16550::{self, Uart16550};

    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const ADR: &str = "docs/adr/W13_UART16550_RX.md";
    const LANE_DOC: &str = "docs/tracku/W13_UART16550_RX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w13-uart16550-rx.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// An RTE[4] program in the pin suite's shape: IOREGSEL selects
    /// the low dword, IOWIN writes vector+unmasked-edge.
    fn rte4_program(ap: &mut IoApic, vector: u64) {
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 4 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, vector, 4);
    }

    /// RBR drain semantics: a queued byte lands on `advance`,
    /// LSR.DR reports it, `in 0x3F8` returns the byte and clears DR;
    /// the next wire byte arrives on a later advance -- never fused
    /// into the same read.
    #[test]
    fn rbr_drain_and_dr_semantics() {
        let mut u = Uart16550::new();
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, 0, "DR clear at reset");
        u.queue_input(b"ab");
        u.advance();
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, uart16550::LSR_DR);
        assert_eq!(u.reg_read(5) & uart16550::LSR_THRE, uart16550::LSR_THRE);
        assert_eq!(u.reg_read(0), b'a', "RBR returns the wire byte");
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, 0, "the drain cleared DR");
        // 'b' is still on the wire until the next service tick.
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, 0);
        u.advance();
        assert_eq!(u.reg_read(0), b'b');
        assert_eq!(u.rx_delivered(), 2);
        assert_eq!(u.rbr_reads(), 2);
    }

    /// IIR INT-ID priority decode: nothing pends -> bit0 set; RDAI
    /// + DR -> `IIR_RDA`; RLSI + OE -> `IIR_RLS` outranking a
    /// simultaneously pending RDA; masked sources never pend.
    #[test]
    fn iir_intid_priority_decode() {
        let mut u = Uart16550::new();
        assert_eq!(u.reg_read(2), uart16550::IIR_NONE);
        // DR alone does not pend while RDAI is clear.
        u.queue_input(b"a");
        u.advance();
        assert_eq!(u.reg_read(2), uart16550::IIR_NONE, "RDAI gates RDA");
        u.reg_write(1, uart16550::IER_RDAI);
        assert_eq!(u.reg_read(2), uart16550::IIR_RDA);
        // An OE under RLSI reports RLS ahead of RDA.
        u.reg_write(1, uart16550::IER_RDAI | uart16550::IER_RLSI);
        u.queue_input(b"b");
        u.advance(); // 'b' completes while 'a' unread -> OE.
        assert_eq!(
            u.reg_read(2),
            uart16550::IIR_RLS,
            "RLS outranks a pending RDA"
        );
        // The LSR read both reports and clears OE; RDA still pends
        // until RBR drains.
        assert_eq!(u.reg_read(5) & uart16550::LSR_OE, uart16550::LSR_OE);
        assert_eq!(u.reg_read(2), uart16550::IIR_RDA);
        u.reg_read(0);
        assert_eq!(u.reg_read(2), uart16550::IIR_NONE);
    }

    /// DLAB steers +0/+1 to the divisor latch: the baud program
    /// (LCR.DLAB set -> out 0x3F8 -> out 0x3F9) writes DLL/DLM, never
    /// drains RBR, never arms IER -- and DLAB reads return the latch.
    #[test]
    fn dlab_gates_divisor_latch() {
        let mut u = Uart16550::new();
        u.queue_input(b"x");
        u.advance();
        u.reg_write(3, uart16550::LCR_DLAB | 0x03); // 8N1 + DLAB
        u.reg_write(0, 0x0C); // DLL
        u.reg_write(1, 0x00); // DLM
        assert_eq!(u.reg_read(0), 0x0C, "DLAB read of +0 is DLL");
        assert_eq!(u.reg_read(1), 0x00);
        assert_eq!(
            u.reg_read(5) & uart16550::LSR_DR,
            uart16550::LSR_DR,
            "a DLAB +0 access did not drain RBR"
        );
        assert!(!u.rdai_armed(), "the DLM write never armed IER");
        u.reg_write(3, 0x03); // DLAB clear
        assert_eq!(u.reg_read(0), b'x', "RBR intact across the DLAB window");
    }

    /// The INTR line level: asserts under (enabled pending AND
    /// MCR.OUT2), deasserts on drain/disable; one edge latches per
    /// 0->1 transition -- holding high is not a new edge.
    #[test]
    fn irq4_level_and_edges() {
        let mut u = Uart16550::new();
        u.queue_input(b"ab");
        u.reg_write(1, uart16550::IER_RDAI);
        u.advance(); // 'a' lands; pending but OUT2 still low.
        assert!(!u.irq_level(), "OUT2 gates the INTR output");
        assert!(!u.take_irq_edge());
        u.reg_write(4, uart16550::MCR_OUT2);
        assert!(u.irq_level());
        assert!(u.take_irq_edge(), "the 0->1 transition latched");
        assert!(!u.take_irq_edge(), "one edge per rise");
        // Drain -> level drops; next byte rise latches a new edge.
        u.reg_read(0);
        assert!(!u.irq_level(), "drain deasserts the line");
        u.advance();
        assert!(u.irq_level());
        assert!(u.take_irq_edge(), "second byte = second edge");
        // Disable: clearing RDAI drops the line mid-pending.
        u.reg_write(1, 0);
        assert!(!u.irq_level());
        assert_eq!(u.irq_edges(), 2);
    }

    /// Overrun: a byte completing while RBR is unread sets LSR.OE,
    /// the new byte is lost, and the RLS class drives INTR when
    /// armed -- LSR read returns OE then read-clears it.
    #[test]
    fn overrun_semantics() {
        let mut u = Uart16550::new();
        u.queue_input(b"abc");
        u.advance(); // 'a' into RBR.
        u.advance(); // 'b' collides -> OE, 'b' lost.
        u.advance(); // 'c' collides -> OE again, 'c' lost.
        assert_eq!(u.overruns(), 2);
        let lsr = u.reg_read(5);
        assert_eq!(lsr & uart16550::LSR_OE, uart16550::LSR_OE);
        assert_eq!(lsr & uart16550::LSR_DR, uart16550::LSR_DR);
        assert_eq!(
            u.reg_read(5) & uart16550::LSR_OE,
            0,
            "the LSR read cleared OE"
        );
        assert_eq!(u.reg_read(0), b'a', "the unread byte is retained");
        assert_eq!(u.rx_delivered(), 1);
    }

    /// The merged door: an INTR edge asserts IO-APIC pin 4 and the
    /// RTE's vector drains through `take_pending` -- the identical
    /// route the w11/w12 device legs ride, no second path.
    #[test]
    fn irq4_edge_rides_ioapic_pin4() {
        let mut u = Uart16550::new();
        let mut ap = IoApic::new();
        rte4_program(&mut ap, 0x34);
        u.queue_input(b"a");
        u.reg_write(1, uart16550::IER_RDAI);
        u.reg_write(4, uart16550::MCR_OUT2);
        u.advance();
        assert!(u.take_irq_edge());
        assert!(matches!(
            ap.assert_line(uart16550::UART_IRQ_PIN),
            IoOutcome::Inject {
                pin: 4,
                vector: 0x34
            }
        ));
        assert_eq!(ap.take_pending(), Some((4, 0x34)));
        assert_eq!(ap.take_pending(), None);
    }

    /// The scripted-input leg end to end at the leg's own shape: arm
    /// on (RDAI && RTE4 unmasked), queue `echo w13-rx\n`, and every
    /// byte moves wire->RBR->guest across per-exit advances, one
    /// delivered inject each.
    #[test]
    fn scripted_input_reaches_door() {
        let mut u = Uart16550::new();
        let mut ap = IoApic::new();
        rte4_program(&mut ap, 0x34);
        const SCRIPT: &[u8] = b"echo w13-rx\n";
        // The leg's arm check verbatim: RDAI armed AND RTE[4] unmasked.
        u.reg_write(1, uart16550::IER_RLSI | uart16550::IER_RDAI);
        u.reg_write(4, uart16550::MCR_OUT2);
        let rte = ap.rte(uart16550::UART_IRQ_PIN);
        assert!(u.rdai_armed());
        assert!(!IoApic::decode_rte(uart16550::UART_IRQ_PIN, rte).masked);
        let n = u.queue_input(SCRIPT);
        assert_eq!(n, SCRIPT.len());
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
            while let Some((pin, _vec)) = ap.take_pending() {
                assert_eq!(pin, uart16550::UART_IRQ_PIN);
                injects += 1;
            }
            if u.reg_read(5) & uart16550::LSR_DR != 0 {
                assert_eq!(u.reg_read(2), uart16550::IIR_RDA);
                let _b = u.reg_read(0);
                drained += 1;
            }
            if u.wire_pending() == 0 && drained == SCRIPT.len() {
                break;
            }
        }
        assert_eq!(drained, SCRIPT.len(), "every scripted byte drained");
        assert_eq!(u.rx_delivered(), SCRIPT.len() as u64);
        assert_eq!(injects, SCRIPT.len() as u64, "one inject per byte");
        assert_eq!(u.overruns(), 0, "drain-paced delivery overruns none");
    }

    /// Parked decodes named verbatim: FCR latches but FIFOs never
    /// come online (IIR[7:6] stay 00), the MSR pin image is the w7
    /// reply verbatim, the MS class never pends, MCR.LOOP stores
    /// without a data path, and the SCR probe round-trips like the
    /// leg's old `uart_scratch` latch.
    /// Re-aim (w21-console-open): THRE is no longer parked -- the
    /// empty-THR class pends whenever IER.THREI is set (the level a
    /// real part reports while the holding register sits empty),
    /// which is the edge the 8250 driver's irq autoconfig binds on.
    #[test]
    fn parked_decodes_named() {
        let mut u = Uart16550::new();
        u.reg_write(2, 0x01); // FCR fifo-enable attempt
        assert_eq!(
            u.reg_read(2) & 0xC0,
            0,
            "IIR[7:6] stays 00 -- FIFOs never online"
        );
        assert_eq!(u.reg_read(6), uart16550::MSR_PO_PINS);
        // THREI armed with the sink idle: THR is always empty, so
        // the THRE class pends immediately like silicon's level.
        u.reg_write(1, uart16550::IER_THREI);
        assert_eq!(u.reg_read(2), uart16550::IIR_THRE);
        // MSI armed alone still never pends (parked leg).
        u.reg_write(1, uart16550::IER_MSI);
        assert_eq!(u.reg_read(2), uart16550::IIR_NONE);
        u.reg_write(1, 0);
        // MCR.LOOP stored, no data path: a THR byte does not loop
        // into RBR.
        u.reg_write(4, uart16550::MCR_LOOP);
        assert_eq!(u.reg_write(0, b'z'), Some(b'z'), "THR still emits");
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, 0);
        // SCR round-trip (the w7 probe parity).
        u.reg_write(7, 0x5A);
        assert_eq!(u.reg_read(7), 0x5A);
    }

    /// The leg's wiring: model mount, per-exit advance, the edge ->
    /// pin-4 assert, the masked-ready arm gate, the dispatch arms,
    /// the census line, and the w7 needle surviving as the move note.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "uart16550::Uart16550::new()",
            "uart_rx.advance()",
            "uart_rx.take_irq_edge()",
            "ioapic.assert_line(uart16550::UART_IRQ_PIN)",
            "uart_rx.reg_write(off, p1 as u8)",
            "uart_rx.reg_read(",
            // Re-aim (w21-console-open): the w13 feed paces
            // bytewise through the staged cursor slice.
            "uart_rx.queue_input(&W13_SCRIPT[w13_script_off..w13_script_off + 1])",
            "uart_rx.rdai_armed()",
            "w13_injects += 1",
            "[vmm_smoke] w13 done: rx_delivered=",
            // The w7 `uart_scratch` needle survives as the move note.
            "uart_scratch",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let boot = read_anchor(MOD_RS);
        assert!(
            boot.contains("pub mod uart16550;"),
            "boot/mod.rs missing the uart16550 mount"
        );
        let u = read_anchor(UART_RS);
        for needle in [
            "UART_IRQ_PIN: u8 = 4",
            "LCR_DLAB",
            "IER_RDAI",
            "IER_RLSI",
            "LSR_DR",
            "LSR_OE",
            "IIR_RDA",
            "IIR_RLS",
            "MCR_OUT2",
            "MSR_PO_PINS",
            "RXQ_CAP",
            "queue_input",
            "take_irq_edge",
            "advance",
            "reg_read",
            "reg_write",
            "rdai_armed",
        ] {
            assert!(u.contains(needle), "uart16550.rs missing {needle}");
        }
    }

    /// ADR + lane doc name the contract, the parked legs, and the
    /// evidence bound verbatim.
    #[test]
    fn docs_name_contract_and_bounds() {
        let adr = read_anchor(ADR);
        for needle in [
            "RBR",
            "LSR.DR",
            "LSR.OE",
            "IER.RDAI",
            "IIR",
            "IRQ4",
            "uart_scratch",
            "parked",
            "echo w13-rx",
        ] {
            assert!(
                adr.contains(needle),
                "W13_UART16550_RX.md ADR missing {needle}"
            );
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x3F8", "RBR", "LSR", "IIR", "IRQ4", "pin 4", "overrun", "parked", "advance", "script",
        ] {
            assert!(doc.contains(needle), "W13_UART16550_RX.md missing {needle}");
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
        assert!(last_row.starts_with("| w13-uart16550-rx |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w13_uart16550_rx;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w13-uart16550-rx", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 563 -> 576 -- +1 corr + +1 rev + +1 guest-oom END rows at union tip */ /* Re-aim (w13-uart16550-rx): +1 lane END row at tip */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w13_uart16550_rx::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
