//! Pins for lane `w16-intx-isr` -- the legacy-INTx
//! line-to-guest-ISR chain proven end to end. The nohz sibling
//! closed the door (a committed staged vector the `sti; hlt`
//! shadow ate on VM-entry now defers and lands through the
//! armed interrupt window); this lane owns the producer and the
//! accounting on top of that door:
//!
//! * a persistent 8253-class cadence credit (`w16_tick_credit`)
//!   debits one quantum per serviced exit AND per park poll, so
//!   a door that stops firing mid-park still owes the guest its
//!   cadence (the pre-lane serviced cadence debited `exits`,
//!   frozen while halted; the park's `pit2.irq0_due()` feed was
//!   dead -- the guest never arms the i8253 in this boot).
//! * the drain takes at most one latched (pin,vec) per pass
//!   through the single `staged_inject` Option slot -- the PIC
//!   leg rides its own pass, and a full door only peeks
//!   (`w16_deferred`) instead of eating the take.
//! * the i8259 port writes reach the pair: the old `0x20/0x21/
//!   0xa0/0xa1` log-and-drop shadow arm is folded into the four
//!   model arms.
//! * both-sides census: `ioapic.asserts`, `pic.eois`,
//!   `uart.irq_falls` on the model side; the LAPIC EOI dword
//!   (`MMIO_EOI` 0x0b0, write-only on silicon -- a nonzero dword
//!   is the guest's ack), the UART IIR +2 reads, and the guest's
//!   own `No irq handler for <cpu>.<vec>` prints on the guest
//!   side.
//!
//! Canonical evidence:
//! `kernel/logs/w16-intx-isr/carrier-release.host-smp1-m768.log`
//! -- 4,098 park wakes through 4,099 interrupt-window exits,
//! 4,111 masked-RTE fallback commits, one ioapic-resolved 0x20
//! delivery (`w15 wake vec=0x20 src=4`), 10 ratelimited guest
//! `No irq handler` prints for vectors 0x20/0x30 (the guest's
//! IDT -> `do_IRQ` dispatch ran both classes).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const NEW_LOG: &str = "kernel/logs/w16-intx-isr/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W16_INTX_ISR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-intx-isr.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The cadence credit is verbatim in the leg: the counter, the
    /// per-exit debit, the park-side `&mut` plumbing + per-poll
    /// debit, the pick clause's credit term, the bounded fire
    /// prints, and the reset arms on real tick-class deliveries.
    #[test]
    fn credit_mechanism_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "let mut w16_tick_credit = 0u64;",
            "w16_tick_credit = w16_tick_credit.saturating_add(1);",
            "tick_credit: &'a mut u64",
            "tick_credit: &mut w16_tick_credit",
            "*p.tick_credit = p.tick_credit.saturating_add(1);",
            "*park.tick_credit >= W9_IRQ_PERIOD",
            "[vmm_smoke] w16intx fire pin=2 credit=",
            "[vmm_smoke] w16intx park fire pin=2 credit=",
            "w16_tick_credit = 0;",
            "*park.tick_credit = 0;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The park's pick clause carries the credit term ahead of
        // its own pin-2 assert (credit >= period opens the arm).
        let pick = leg
            .find("*park.tick_credit >= W9_IRQ_PERIOD")
            .expect("park pick credit term");
        let assert = leg[pick..]
            .find("park.ioapic.assert_line(2)")
            .expect("park pin-2 assert after credit term");
        assert!(assert > 0);
        // A delivered tick-class take resets the credit -- the
        // serviced cadence leg and both park commit arms carry it.
        assert!(
            leg.matches("w16_tick_credit = 0;").count() >= 3,
            "credit reset arms lost"
        );
    }

    /// The single-door drain: one latched (pin,vec) per pass,
    /// ioapic before PIC, the PIC leg on its own pass (never
    /// nested), peek-not-take while a door is in flight, the
    /// deferred ledger, and the masked-RTE fallback standing
    /// behind `!w15_inj_in_flight`.
    #[test]
    fn single_door_drain_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "while let Some((pin, vec)) = ioapic.take_pending()",
            "while let Some((irq, vec)) = pic.take_pending()",
            "w16_injects += 1;",
            "ioapic.peek_pending().is_some()",
            "pic.peek_pending().is_some()",
            "w16_deferred += 1;",
            "if !w15_inj_in_flight",
            "vm_inject_interrupt(vm_cptr, vec)",
            "vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8)",
            "w16_vec30 += 1;",
            "w15_inj_in_flight = true;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Order: IF gate -> ioapic take -> pic take (the serviced
        // drain's drain order, pinned by earlier lanes).
        let if_gate = leg.find("if rf & 0x200 != 0 {").expect("IF gate");
        let io_take = leg[if_gate..]
            .find("ioapic.take_pending()")
            .expect("ioapic take after IF gate");
        let pic_take = leg[if_gate + io_take..]
            .find("pic.take_pending()")
            .expect("pic take after ioapic take");
        assert!(pic_take > 0);
        // The PIC leg drains on its own pass -- its take sits
        // after the ioapic loop's break, inside
        // `if !w15_inj_in_flight`.
        let io_loop = leg
            .find("while let Some((pin, vec)) = ioapic.take_pending()")
            .expect("ioapic drain loop");
        let pic_loop = leg[io_loop..]
            .find("while let Some((irq, vec)) = pic.take_pending()")
            .expect("pic drain loop after ioapic");
        let mid = &leg[io_loop..io_loop + pic_loop];
        assert!(
            mid.contains("if !w15_inj_in_flight"),
            "pic leg must ride its own in-flight check"
        );
    }

    /// The twin-raise + unshadow + model-side census anchors:
    /// pin-2 Inject arms feed the PIC's IR0 beside the ioapic
    /// route, the guest's PIC port writes land on the pair
    /// (bounded print kept), and each model counts its own side.
    #[test]
    fn twin_raise_and_models_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        // Twin-raise on the serviced cadence leg and inside the
        // park pick's Inject arm, plus the pre-existing
        // pit/rtc/hpet/uart edges -- at least 3 `pic.raise_line`
        // sites stay pinned by sibling lanes.
        assert!(
            leg.matches("pic.raise_line(").count() >= 3,
            "twin-raise call sites lost"
        );
        for needle in [
            "pic.raise_line(pic::PIC_IRQ_PIT);",
            "pic.write_cmd(true, p1)",
            "pic.write_data(true, p1)",
            "pic.write_cmd(false, p1)",
            "pic.write_data(false, p1)",
            "[vmm_smoke] w10 pic out ",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let io = read_anchor(IOAPIC_RS);
        for needle in [
            "asserts: u64",
            "pub fn asserts(&self) -> u64 {",
            "self.asserts += 1;",
        ] {
            assert!(io.contains(needle), "ioapic_guest.rs lost {needle}");
        }
        let pic = read_anchor(PIC_RS);
        for needle in [
            "eois: u64",
            "self.eois += 1;",
            "pub fn eois(&self) -> u64 {",
        ] {
            assert!(pic.contains(needle), "pic.rs lost {needle}");
        }
        let uart = read_anchor(UART_RS);
        for needle in [
            "irq_falls: u64",
            "self.irq_falls += 1;",
            "pub fn irq_falls(&self) -> u64 {",
        ] {
            assert!(uart.contains(needle), "uart16550.rs lost {needle}");
        }
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            consumer.contains("pub const MMIO_EOI: usize = 0x0b0;"),
            "consumer.rs lost MMIO_EOI"
        );
    }

    /// The guest-acknowledgment trail is verbatim in the leg:
    /// the LAPIC EOI dword probe (count + clear + write-back
    /// under the shared dirty flag), the UART IIR +2 read count,
    /// the `No irq handler` guest-print count, the INTR fall
    /// census on the model, and the `w16intx done:` tail line.
    #[test]
    fn guest_ack_trail_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "con::Lapic::MMIO_EOI..con::Lapic::MMIO_EOI + 4",
            "w16_lapic_eoi += 1;",
            "let mut lapic_dirty = false;",
            "if lapic_dirty {",
            "w16_iir_reads += 1;",
            "w16_noirq += 1;",
            "\"No irq handler\"",
            "uart_rx.irq_falls()",
            "[vmm_smoke] w16intx done: io_raise=",
            " pic_raise=",
            " pic_eoi=",
            " vec30=",
            " defer=",
            " iir_rd=",
            " deassert=",
            " noirq=",
            " credit=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The EOI probe runs inside the stub-page read -- a
        // nonzero write-only dword is the guest's ack.
        let eo = leg
            .find("con::Lapic::MMIO_EOI..con::Lapic::MMIO_EOI + 4")
            .expect("EOI dword probe");
        let window = &leg[eo..eo + 800];
        assert!(
            window.contains("w16_lapic_eoi += 1;"),
            "EOI dword probe must count the ack"
        );
    }

    /// The canonical log records the e2e chain: producer fires on
    /// both sides of the halt line, the ioapic-resolved wake and
    /// the masked-RTE fallback wakes commit through the single
    /// door, the guest prints its `No irq handler` receipts for
    /// vectors 0x20 and 0x30, and the census tail closes the run.
    #[test]
    fn log_records_the_chain() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "[vmm_smoke] w16intx fire pin=2 credit=",
            "[vmm_smoke] w16intx park fire pin=2 credit=",
            "[vmm_smoke] w15 wake vec=0x20 src=4",
            "[vmm_smoke] w15 wake vec=0x30 src=6",
            "No irq handler for 0.48",
            "No irq handler for 0.32",
            "[vmm_smoke] w16 irq-window exit @exits=",
            "[vmm_smoke] w15 done: halt_entries=4098 wake_deliveries=4098",
            "[vmm_smoke] w16 done: window_exits=4099",
            "[vmm_smoke] w16intx done: io_raise=4112 io_out=0 io_dlv=1 pic_raise=1 pic_dlv=0 pic_out=0 pic_eoi=0 inj=1 vec30=4111 defer=0 entered=0 lapic_eoi=0 iir_rd=1 deassert=0 noirq=10 wake=4098 credit=1",
            "[vmm_smoke] w4 run done: exits=",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // Order: producer fires -> the ioapic wake commits -> the
        // park fallback wakes -> the census tail closes.
        let mut pos = 0usize;
        for needle in [
            "w16intx fire pin=2 credit=",
            "w15 wake vec=0x20 src=4",
            "w15 wake vec=0x30 src=6",
            "w15 done: halt_entries=",
            "w16intx done: io_raise=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The guest receipts are ratelimited pr_emerg prints --
        // count the verbatim vector acknowledgments that landed.
        let noirq48 = log.matches("No irq handler for 0.48").count();
        let noirq32 = log.matches("No irq handler for 0.32").count();
        assert!(
            noirq48 >= 8 && noirq32 >= 1,
            "guest receipts undercount: 0.48x{noirq48} 0.32x{noirq32}"
        );
    }

    /// Docs carry the mechanism + named bounds verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w16_tick_credit",
            "W15Park::tick_credit",
            "staged_inject",
            "w16_deferred",
            "MMIO_EOI",
            "No irq handler",
            "w16intx done",
            "vec30=",
            "PCAT_COMPAT",
            "w15 wake vec=0x20 src=4",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w16-intx-isr |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w16_intx_isr\"",
            "\"| w16-intx-isr |\"",
            "pub mod r_w16_intx_isr;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w16-intx-isr", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w16-intx-isr/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w16_intx_isr;"));
        assert!(successor_admits("| w16-intx-isr |"));
    }
}
