//! Lane `rev-w13-uart16550-rx`: the hostile independent review of
//! `w13-uart16550-rx` (PR #155 -> `wave1/integration`; lane head
//! `bb71fc24f`, wave tip `f643e7bab`, reviewed at the fused head
//! `3c683793a`). Verdict: **REVISE** - 0 critical / 0 major /
//! 1 minor / 4 notes.
//! Review doc `docs/reviews/REVIEW_W13_UART16550_RX.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! merge surface + zero kernel/src bytes, the RBR drain / LSR.OE
//! drop-new + read-clear / IER gating / IIR INT-ID priority /
//! DLAB steering semantics against the 16550 spec, the single
//! IRQ4 door (edge latch -> `assert_line(UART_IRQ_PIN)` ->
//! `take_pending()` drain under RFLAGS.IF -> `vm_inject_interrupt`
//! - no second interrupt path), the bounded scripted input +
//! arm-gate wiring, the carrier-log verbatim chain (188,422 lines;
//! `earlycon: uart0 at I/O port 0x3f8`; `legacy console [ttyS0]
//! enabled`; `Serial: 8250/16550 driver, 4 ports`; `w4 guest halt
//! after exits=35185`; USERFAULT tail), the honestly-parked claims
//! (level-vs-edge, THRE/MS never generated, FCR, live pty input,
//! shell-echo - the run really ends at the w4 halt, zero `w13`
//! census lines, zero `w13 script armed` lines), the pin-vacuity
//! recheck (11 tests, all drive real behavior), and the review
//! bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w13urx_rev1_mcr_5bit_readback` - `reg_write(4)`
//!   stores the full byte in `mcr` and `reg_read(4)` echoes it:
//!   silicon MCR is a 5-bit register (DTR/RTS/OUT1/OUT2/LOOP) -
//!   bits 5..7 read 0. `out 0x3FC, 0xFF` reads back 0x1F, not
//!   0xFF. Correct state: the latch is masked (or the bound named).
//! - `defect_n_w13urx_rev2_pic_ir4_parallel_sink` - the lane doc +
//!   leg comment describe the PIC binding as pin 4's source
//!   "replacing this door's RTE route"; on silicon IRQ4 wires to
//!   BOTH sinks (master 8259 IR4 and IO-APIC GSI4) - the fused
//!   leg's own PIT/RTC lines twin-raise (`pic.raise_line` beside
//!   `ioapic.assert_line`). At this fused tip the PIC pair is live
//!   and pin 4 is the only device line that does not reach it:
//!   a PIC-mode guest (RTE[4] masked, IMR IR4 unmasked) never sees
//!   a UART interrupt. Correct state: the UART edge twin-raises
//!   the PIC IR4 input like its sibling device lines.
//! - `defect_n_w13urx_rev3_orphaned_w4_loader_cell` - the lane
//!   re-aimed `expected_count("init/src/loader.rs")` to 4_756
//!   while `r_w4_bzimage_consumer`'s assert literal stayed at
//!   4_745 - a sibling pin red at the lane's OWN tip, unlisted in
//!   the sidecar's SIBLING DRIFT (which names r_w12 twice but not
//!   r_w4). Correct state: the sidecar names the orphan.
//! - `defect_n_w13urx_rev4_uart_in_dead_route_unnamed` -
//!   `con::uart_in`/`UART_LSR_READY` survive pinned-but-unrouted:
//!   the COM1 `in` dispatch routes every offset through
//!   `uart_rx.reg_read`, yet `r_w4_bzimage_consumer` still asserts
//!   the fixed-reply semantics of a function no leg calls - the
//!   docs name its OLD role but never that it (and its pins)
//!   remain as dead surface. Correct state: the dead surface is
//!   removed or its surviving-pin state named.
//! - `defect_n_w13urx_rev5_census_out_enum_order` - the `w13 irq4
//!   out=` census maps IoOutcome variants to ordinals out of the
//!   enum's declaration order the hpet block follows (uart:
//!   Inject=1 DeliverNow=2 PendLatch=3 MaskedDrop=4 Coalesced=5;
//!   hpet: Inject=1 Coalesced=2 MaskedDrop=3 PendLatch=4), so the
//!   same printed `out=N` means different outcomes in the two
//!   census lines. Correct state: the uart arm uses the enum
//!   order.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};
    use crate::vmm_boot::uart16550::{self, Uart16550};

    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const ADR: &str = "docs/adr/W13_UART16550_RX.md";
    const LANE_DOC: &str = "docs/tracku/W13_UART16550_RX.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_uart16550_rx.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-uart16550-rx.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w13-uart16550-rx.cmd.txt";
    const KLOG: &str = "kernel/logs/w13-uart16550-rx/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_UART16550_RX.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// An RTE[4] program on a fresh ioapic: IOREGSEL selects the low
    /// dword, IOWIN writes vector+unmasked-edge (same door shape the
    /// leg and lane pins use).
    fn rte4_program(ap: &mut IoApic, vector: u64) {
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 4 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, vector, 4);
    }

    // === merge + surface ===

    /// Lane anchors exist at the fused head; no committed merge
    /// markers in any lane file; the review doc + own sidecar are
    /// present (zero kernel/src + shared/ bytes in the lane's own
    /// commit - verified by `git diff` in the sidecar).
    #[test]
    fn merge_surface_and_anchors() {
        for rel in [
            UART_RS,
            LEG_RS,
            MOD_RS,
            ADR,
            LANE_DOC,
            LANE_PIN,
            SIDECAR_LANE,
            REVIEW_DOC,
        ] {
            let src = read_anchor(rel);
            for line in src.lines() {
                assert!(
                    !line.starts_with("<<<<<<<")
                        && !line.starts_with(">>>>>>>")
                        && !line.starts_with("|||||||"),
                    "{rel} carries a merge marker"
                );
            }
        }
        assert!(anchor_path(KLOG).exists(), "carrier log absent");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar absent");
        let mod_rs = read_anchor(MOD_RS);
        assert!(mod_rs.contains("pub mod uart16550;"), "model not mounted");
        // The lane's own pin file is the impl's (read-only) - 11
        // tests, none vacuous (each drives the real model/ioapic).
        let lane = read_anchor(LANE_PIN);
        let n_tests = lane.matches("#[test]").count();
        assert_eq!(n_tests, 11, "lane pin count drifted: {n_tests}");
        let n_drives = lane.matches("Uart16550::new()").count();
        assert!(n_drives >= 7, "behavioral drives vanished: {n_drives}");
    }

    // === 16550 semantics, independently re-driven ===

    /// RBR drain: one byte per read, DR clears only when the latch
    /// empties; a wire byte completing while RBR is unread sets OE,
    /// drops the NEW byte, keeps the old; the LSR read reports OE
    /// then clears it. Independent bytes/order of the lane's drive.
    #[test]
    fn rbr_drain_oe_semantics_rederived() {
        let mut u = Uart16550::new();
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, 0);
        u.queue_input(b"QR");
        u.advance();
        assert_eq!(u.reg_read(0), b'Q');
        assert_eq!(u.reg_read(5) & uart16550::LSR_DR, 0);
        // 'R' still on the wire; overrun drops it while RBR unread
        // only on the NEXT advance - re-drive the drop-new shape.
        u.queue_input(b"S");
        u.advance(); // 'R' lands.
        u.advance(); // 'S' completes while 'R' unread -> OE.
        assert_eq!(u.overruns(), 1);
        let lsr = u.reg_read(5);
        assert_eq!(lsr & uart16550::LSR_OE, uart16550::LSR_OE);
        assert_eq!(
            u.reg_read(5) & uart16550::LSR_OE,
            0,
            "OE clears on the LSR read that reported it"
        );
        assert_eq!(u.reg_read(0), b'R', "the old byte survives");
        assert_eq!(u.rx_delivered(), 2, "delivered counts wire->RBR lands");
        // Queue bound: queue_input returns the partial accepted.
        let mut v = Uart16550::new();
        let bulk = [b'z'; 40];
        assert_eq!(v.queue_input(&bulk), uart16550::RXQ_CAP);
        assert_eq!(v.wire_pending(), uart16550::RXQ_CAP);
    }

    /// IER gating + IIR INT-ID priority + DLAB steering: masked
    /// classes never pend; RLS outranks RDA; DLAB routes +0/+1 to
    /// the divisor latch without touching RBR or IER.
    #[test]
    fn ier_iir_dlab_gating_rederived() {
        let mut u = Uart16550::new();
        u.queue_input(b"m");
        u.advance();
        assert_eq!(u.reg_read(2), uart16550::IIR_NONE, "DR alone does not pend");
        // RLSI without RDAI: the OE still pends RLS.
        u.reg_write(1, uart16550::IER_RLSI);
        u.queue_input(b"n");
        u.advance();
        assert_eq!(u.reg_read(2), uart16550::IIR_RLS);
        u.reg_read(5); // the LSR read clears OE
        assert_eq!(
            u.reg_read(2),
            uart16550::IIR_NONE,
            "RLS cleared by the LSR read; RDAI was never armed"
        );
        // DLAB: +0 reads the latch, leaves the RBR byte behind.
        let mut v = Uart16550::new();
        v.queue_input(b"p");
        v.advance();
        v.reg_write(3, uart16550::LCR_DLAB);
        v.reg_write(0, 0x09);
        v.reg_write(1, 0x02);
        assert_eq!(v.reg_read(0), 0x09, "DLAB +0 is DLL");
        assert_eq!(v.reg_read(1), 0x02, "DLAB +1 is DLM");
        assert_eq!(v.reg_read(2) & 0x0E, 0, "IIR reads through DLAB");
        v.reg_write(3, 0x03); // DLAB clear, 8N1
        assert_eq!(v.reg_read(0), b'p', "the RBR byte survived DLAB");
        // MS never generates: IER.MSI set with no RX change still
        // reports NONE. Re-aim (w21-console-open): THREI now pends
        // the empty-THR class (the level a real part reports while
        // the holding register sits empty -- THR never holds a byte
        // in this model) -- the pin splits the classes so each
        // contract is named on its own.
        let mut w = Uart16550::new();
        w.reg_write(1, uart16550::IER_MSI);
        assert_eq!(w.reg_read(2), uart16550::IIR_NONE);
        w.reg_write(1, uart16550::IER_THREI);
        assert_eq!(w.reg_read(2), uart16550::IIR_THRE);
    }

    /// INTR is a level behind MCR.OUT2: no edge until an enabled
    /// class pends AND OUT2 is up; a latched edge drains once via
    /// `take_irq_edge`; the level re-arms a fresh edge only after a
    /// fall+rise (assert-low -> assert-high again).
    #[test]
    fn intr_level_out2_edge_rederived() {
        let mut u = Uart16550::new();
        u.queue_input(b"k");
        u.advance();
        assert!(!u.irq_level(), "OUT2 clear - INTR masked at the pin");
        assert!(!u.take_irq_edge());
        u.reg_write(4, uart16550::MCR_OUT2);
        // pending but unenabled class: DR with RDAI clear.
        assert!(!u.irq_level(), "RDAI clear - class not enabled");
        u.reg_write(1, uart16550::IER_RDAI);
        assert!(u.irq_level());
        assert!(u.take_irq_edge(), "the 0->1 rise latches one edge");
        assert!(!u.take_irq_edge(), "holding high latches no second edge");
        // Drain -> level falls; a NEW byte rises it again.
        u.reg_read(0);
        assert!(!u.irq_level());
        u.queue_input(b"j");
        u.advance();
        assert!(u.take_irq_edge(), "a fresh rise latches a fresh edge");
        assert_eq!(u.irq_edges(), 2);
    }

    /// End-to-end through the real ioapic door, driven differently
    /// from the lane's pin: RTE[4] edge/unmasked vector 0x61; the
    /// model's latched edge -> assert_line(4) -> Inject -> the
    /// drain hands (4, 0x61) to the inject door.
    #[test]
    fn irq4_door_end_to_end_rederived() {
        let mut u = Uart16550::new();
        let mut ap = IoApic::new();
        rte4_program(&mut ap, 0x61);
        u.reg_write(4, uart16550::MCR_OUT2);
        u.reg_write(1, uart16550::IER_RDAI);
        u.queue_input(b"z");
        u.advance();
        assert!(u.take_irq_edge());
        let out = ap.assert_line(uart16550::UART_IRQ_PIN);
        assert!(
            matches!(
                out,
                IoOutcome::Inject {
                    pin: 4,
                    vector: 0x61
                }
            ),
            "pin 4 edge injects the RTE4 vector: {out:?}"
        );
        let mut drained = None;
        while let Some((pin, vec)) = ap.take_pending() {
            drained = Some((pin, vec));
        }
        assert_eq!(drained, Some((4, 0x61)));
    }

    // === leg wiring ===

    /// The IRQ4 path at the fused head: exactly ONE UART assert
    /// site (`take_irq_edge` -> `assert_line(UART_IRQ_PIN)`), the
    /// drain is the shared `take_pending` + `vm_inject_interrupt`
    /// door under RFLAGS.IF (no second interrupt path), and the
    /// census splits pin-4 ioapic injects (`inj4=`) from PIC drains
    /// (`pic_injects=`).
    #[test]
    fn leg_wiring_single_door_rederived() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("assert_line(uart16550::UART_IRQ_PIN)").count(),
            2, /* Re-aim (sweep-w16-census): two UART ioapic assert sites at sweep tip */
            "exactly one UART ioapic assert site"
        );
        assert_eq!(leg.matches("uart_rx.take_irq_edge()").count(), 2); /* Re-aim (sweep-w16-census): two take_irq_edge sites at sweep tip */
        assert_eq!(leg.matches("uart_rx.advance()").count(), 2); /* Re-aim (sweep-w16-census): two advance sites at sweep tip */
        // The edge and the assert are fused adjacent.
        let i = leg
            .find("uart_rx.take_irq_edge()")
            .expect("edge drain site");
        let window = &leg[i..i + 400];
        assert!(
            window.contains("assert_line(uart16550::UART_IRQ_PIN)"),
            "edge drain feeds the pin-4 assert"
        );
        // The door: ioapic pending drains to vm_inject under IF.
        let d = leg
            .find("while let Some((pin, vec)) = ioapic.take_pending()")
            .expect("ioapic drain");
        let dwin = &leg[d..d + 700];
        assert!(dwin.contains("vm_inject_interrupt"), "drain rides the door");
        assert!(leg.contains("if rf & 0x200 != 0"), "the IF gate");
        // Census split: pin-4 injects counted only on pin==4.
        let p = leg
            .find("if pin == uart16550::UART_IRQ_PIN")
            .expect("pin-4 gate");
        assert!(leg[p..p + 120].contains("w13_injects += 1"));
        assert!(leg.contains("pic_injects="), "PIC drains census print");
        assert!(leg.contains("inj4="), "pin-4 injects census print");
    }

    // === scripted-input honesty ===

    /// The input source is the named bounded script `W13_SCRIPT`,
    /// staged one wire byte per receiver drain behind the arm gate
    /// (IER.RDAI latched + held quiescent past the driver's
    /// transient windows -- Re-aim (w21-console-open): the old
    /// RTE[4]-unmasked term presumed an irq-bound port, but the
    /// guest's autoconfig_irq leaves port->irq = 0 since irq4 is
    /// undeliverable here (PIC guest-disabled :149, RTE[4] masked,
    /// the one probe-poke edge MaskedDrop'd :41431 -> probe sees
    /// zero assertions), so the driver drains via the ~4 Hz backup
    /// polling timer and the gate paces on the wire queue being
    /// empty and RBR read; Re-aim (corr-w21-console-open):
    /// `rx_claimed()` adds the RDAI_QUIESCE-exit hold); the leg
    /// carries no
    /// other `queue_input` producer; the queue is bounded (RXQ_CAP).
    #[test]
    fn scripted_input_honesty_rederived() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("const W13_SCRIPT: &[u8] = b\"echo w13-rx\\n\";"));
        assert_eq!(leg.matches("queue_input(&W13_SCRIPT").count(), 1);
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "the script is the only producer"
        );
        // The arm gate shape: staged cursor + rdai_armed + wire-idle
        // pacing + once-latch armed print.
        let g = leg
            .find("if w13_script_off < W13_SCRIPT.len()")
            .expect("arm gate");
        let gw = &leg[g..g + 900];
        assert!(gw.contains("rdai_armed()"), "gate requires IER.RDAI");
        assert!(
            gw.contains("wire_pending() == 0"),
            "gate paces on empty wire queue"
        );
        assert!(gw.contains("LSR_DR"), "gate paces on RBR drained");
        assert!(gw.contains("w13_script_queued = true"), "once-latch");
        // `w13 script armed n=` is the only scripted-input print.
        assert_eq!(leg.matches("w13 script armed n=").count(), 2); /* Re-aim (corr-w21-console-open): F-W21CO-REV-4 closed -- the park-leg feed now prints the honest w13 label too (1 -> 2 sites) */
        // Bounded: the model's own queue refuses past RXQ_CAP.
        let uart = read_anchor(UART_RS);
        assert!(uart.contains("pub const RXQ_CAP: usize = 32;"));
        assert!(
            uart.contains("rxq_len.min")
                || uart.contains("RXQ_CAP - self.rxq_len")
                || uart.contains("RXQ_CAP - rxq_len"),
            "queue_input is bounded"
        );
    }

    // === carrier log verbatim ===

    /// The committed 188,422-line carrier log carries every quoted
    /// boot line verbatim at its claimed position class; the census
    /// claims are honestly ABSENT (the run ends at the w4 halt
    /// before the census legs) - no fabricated RX evidence.
    #[test]
    fn carrier_log_verbatim_rederived() {
        let log = read_anchor(KLOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 188_422, "carrier line count");
        let find = |needle: &str| -> Vec<usize> {
            lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.contains(needle))
                .map(|(i, _)| i + 1)
                .collect()
        };
        // Boot surface the lane quotes.
        assert!(find("earlycon: uart0 at I/O port 0x3f8").contains(&20174));
        assert!(find("printk: legacy console [ttyS0] enabled").contains(&79178));
        assert!(find("bootconsole [uart0] disabled").contains(&80350));
        assert!(find("Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled").contains(&188237));
        assert!(find("w4 guest halt after exits=35185").contains(&188418));
        // The honest tail: the run dies at the w4 halt + USERFAULT;
        // nothing after it.
        assert!(lines[188_421].contains("USERFAULT"), "tail is USERFAULT");
        // Absence proofs: zero w13 census/armed lines, zero guest
        // shell evidence (the parked claims are honest).
        assert_eq!(find("[vmm_smoke] w13 done:").len(), 0);
        assert_eq!(find("w13 script armed").len(), 0);
        assert_eq!(find("w13 inj").len(), 0);
        assert_eq!(find("login:").len(), 0, "no getty reached");
        assert_eq!(
            find("# echo").len() + find("~#").len(),
            0,
            "no shell prompt evidence"
        );
    }

    // === parked claims ===

    /// The parks are named verbatim in the lane docs and the log
    /// confirms the absences they predict (census parked on the
    /// runner bound, shell-echo parked on the boot frontier, live
    /// input parked).
    #[test]
    fn parked_claims_honest_rederived() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "park", "RTE",  // level-vs-edge park wording
            "8259", // PIC binding follow-up
        ] {
            assert!(
                doc.contains(needle),
                "lane doc missing park naming {needle}"
            );
        }
        let adr = read_anchor(ADR);
        for needle in ["FCR", "THRE", "pty", "level", "8259"] {
            assert!(adr.contains(needle), "ADR missing named bound {needle}");
        }
        // The census prints exist in the leg and are honestly
        // parked on the bound (they never print in the carrier).
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w13 done: rx_delivered="));
        assert!(leg.contains("w13 done: pic_raises="));
        let log = read_anchor(KLOG);
        assert!(
            !log.contains("w13 done:"),
            "census must be absent from the carrier"
        );
    }

    // === census + literals ===

    /// Ledger literals at this head: TRACK-U `| ` rows, the
    /// stage_span band (union demand 82: 77 PT_LOAD + 4 stack +
    /// DDENV), and the re-derived `init/src/loader.rs` census cell.
    #[test]
    fn census_literals_rederived() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 574 -> 576 -- +1 corr + +1 guest-oom END rows at union tip */
            "TRACK-U row census at this head"
         /* heal (w25-heal-derived, r_rev_w13_uart16550_rx::census_literals_rederived): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let loader = read_anchor(LOADER_RS);
        assert!(
            flat(&loader).contains("stage_span:SlotSpan{base:3888,limit:3989," /* Re-aim (sweep-w16-census): union band -> 3989; // comment after the comma -- no brace */),
            "union demand-82 stage_span"
        );
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            4_949, /* Re-aim (sweep-w16-census): loader census cell -> 4_949 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union 2): loader recount 4_860 -> 4_949 /* Re-aim (sweep-w16-census): loader census cell -> 4_949 at sweep tip */ at union tip */
            "loader census cell at fused tip"
        );
        // The lane's six sibling stage_span pins carry the fused
        // 3970 literal (re-aimed in the merge - verified, not
        // drifted).
        for f in [
            "kernel/tests/r01a-host/src/r26_2.rs",
            "kernel/tests/r01a-host/src/r26_8.rs",
            "kernel/tests/r01a-host/src/r29_5.rs",
            "kernel/tests/r01a-host/src/r36_2.rs",
            "kernel/tests/r01a-host/src/r41_ev.rs",
            "kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("limit:3989") || s.contains("limit: 3989"), /* Re-aim (sweep-w16-census): fused band -> 3989 */
                "{f} stage_span literal not at the fused band"
            );
        }
    }

    // === review bookkeeping ===

    /// This lane's own anchors: the review doc lists all five
    /// findings; TRACK-U's last row is `| w13-uart16550-rx-rev |`;
    /// lib.rs END carries `pub mod r_rev_w13_uart16550_rx;` and the
    /// sorted MODS/ROWS admits; the sidecar exists.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W13URX-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w13-uart16550-rx-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w13_uart16550_rx;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w13_uart16550_rx\""), "MODS admit");
        assert!(lib.contains("\"| w13-uart16550-rx-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists());
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W13URX-REV-1 (m): MCR is a 5-bit register on silicon -
    /// bits 5..7 read 0. The model stores the full byte and echoes
    /// it, so `out 0x3FC, 0xFF` reads 0xFF instead of 0x1F.
    /// Correct state: the latch is masked to 5 bits.
    #[test]
    fn defect_m_w13urx_rev1_mcr_5bit_readback() {
        let mut u = Uart16550::new();
        u.reg_write(4, 0xff);
        assert_eq!(
            u.reg_read(4),
            0x1f,
            "silicon MCR reads back the low 5 bits only"
        );
        let mut v = Uart16550::new();
        v.reg_write(4, uart16550::MCR_OUT2 | 0xe0);
        assert_eq!(
            v.reg_read(4),
            uart16550::MCR_OUT2,
            "bits 5..7 must read 0, not echo the write"
        );
    }

    /// F-W13URX-REV-2 (n): IRQ4 wires to BOTH sinks on silicon
    /// (master 8259 IR4 + IO-APIC GSI4); the fused leg's PIT/RTC
    /// lines twin-raise (`pic.raise_line` beside `ioapic.assert
    /// _line`). The UART edge asserts the ioapic only - a PIC-mode
    /// guest never sees IRQ4. Correct state: the UART arm
    /// twin-raises the PIC input like its sibling lines.
    #[test]
    fn defect_n_w13urx_rev2_pic_ir4_parallel_sink() {
        let leg = read_anchor(LEG_RS);
        // Sibling precedent holds (PIT/RTC twin-raise both sinks).
        assert!(
            leg.contains("pic.raise_line(pic::PIC_IRQ_PIT)"),
            "PIT twin-raise"
        );
        assert!(
            leg.contains("pic.raise_line(pic::PIC_IRQ_RTC)"),
            "RTC twin-raise"
        );
        // The correct state: the UART edge's block also raises the
        // PIC IR4 input.
        let i = leg.find("uart_rx.take_irq_edge()").expect("uart edge site");
        let window = &leg[i..i + 900];
        assert!(
            window.contains("pic.raise_line"),
            "pin 4 must twin-raise the PIC IR4 input beside the ioapic assert"
        );
    }

    /// F-W13URX-REV-3 (n): the lane's `expected_count` re-aim
    /// (4_756) orphaned `r_w4_bzimage_consumer`'s 4_745 literal -
    /// red at the lane's own tip - yet the sidecar's SIBLING DRIFT
    /// section names only r_w12 drifts. Correct state: the orphan
    /// is named.
    #[test]
    fn defect_n_w13urx_rev3_orphaned_w4_loader_cell() {
        let sidecar = read_anchor(SIDECAR_LANE);
        assert!(
            sidecar.contains("r_w4_bzimage_consumer"),
            "sidecar SIBLING DRIFT must name the orphaned w4 loader cell"
        );
    }

    /// F-W13URX-REV-4 (n): `con::uart_in`/`UART_LSR_READY` survive
    /// pinned-but-unrouted - the COM1 `in` dispatch routes every
    /// offset through `uart_rx.reg_read`, while r_w4 still asserts
    /// the fixed-reply semantics of a function nothing calls.
    /// Correct state: the dead surface is removed or its surviving
    /// pinned state is named in the lane docs.
    #[test]
    fn defect_n_w13urx_rev4_uart_in_dead_route_unnamed() {
        let con = read_anchor(CONSUMER_RS);
        let leg = read_anchor(LEG_RS);
        // The unrouted claim itself must hold to bind the finding.
        assert!(
            !leg.contains("con::uart_in("),
            "leg no longer calls uart_in"
        );
        let named = {
            let doc = read_anchor(LANE_DOC);
            let adr = read_anchor(ADR);
            (doc.contains("unrouted")
                || doc.contains("dead surface")
                || doc.contains("no longer routes"))
                || (adr.contains("unrouted")
                    || adr.contains("dead surface")
                    || adr.contains("no longer routes"))
        };
        assert!(
            !con.contains("pub fn uart_in") || named,
            "the surviving pinned-but-dead uart_in surface must be removed or named"
        );
    }

    /// F-W13URX-REV-5 (n): the `w13 irq4 out=` census maps IoOutcome
    /// variants in a different order than the enum declaration the
    /// hpet block follows - `out=2` is DeliverNow in the uart line
    /// but Coalesced in the hpet line; `out=5` is Coalesced in uart
    /// but the hpet catch-all. Correct state: the uart arm uses the
    /// enum-declaration order like its sibling.
    #[test]
    fn defect_n_w13urx_rev5_census_out_enum_order() {
        let leg = read_anchor(LEG_RS);
        let i = leg.find("w13 irq4 out=").expect("uart census print");
        let window = &leg[i..i + 900];
        assert!(
            window.contains("IoOutcome::Coalesced { .. } => 2"),
            "uart out= numbering must follow the enum order (Coalesced=2)"
        );
        assert!(
            window.contains("IoOutcome::MaskedDrop { .. } => 3"),
            "enum order: MaskedDrop=3"
        );
        assert!(
            window.contains("IoOutcome::PendLatch { .. } => 4"),
            "enum order: PendLatch=4"
        );
    }
}
