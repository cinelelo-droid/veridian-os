//! Pins for lane `w15-halt-wake` -- the dead-park wake: a HLTed
//! vCPU makes no exits, and the exit-debited interrupt model only
//! services pending vectors while the vCPU exits, so the guest
//! parked in `pv_native_safe_halt` mid-initcall could never wake.
//! The prior canonical tail
//! (`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`)
//! shows it verbatim:
//!
//! ```text
//! [vmm_smoke] w4 guest halt after exits=30852
//! [vmm_smoke] w9 halt: rip=0xffffffff819d2a1f ... rflags=0x246 if=1
//! [vmm_smoke] w9 halt loop bound: 48 consecutive halt-class exits
//! [vmm_smoke] w4 run done: exits=30899
//! ```
//!
//! The mechanism now parked in-model: the HALT arm enters a park
//! loop (`PAUSE` exits keep the old resume -- a pause spin is a
//! hint, not an interrupt wait), each poll debits the identical
//! service quantum the serviced-exit block makes (`pit2.tick()` /
//! `lapic.tick()` / pit/rtc/hpet advance / UART wire + script arm /
//! virtio drains w11-w13 + w14 census), and the park leaves only
//! for a deliverable vector -- an NMI-class latch at any
//! RFLAGS.IF, or any pending external vector under IF=1 (HLT wakes
//! on INTR or NMI; with IF=0 only an NMI can wake it). The staged
//! vector enters through the same `vm_inject_interrupt` door,
//! taken only behind a committed call (peek -> commit -> take).
//! The gate verbatim: `rf & 0x200 != 0`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const PRIOR_LOG: &str = "kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log";
    const NEW_LOG: &str = "kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.log";
    const LANE_ADR: &str = "docs/adr/W15_HALT_WAKE.md";
    const LANE_DOC: &str = "docs/tracku/W15_HALT_WAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-halt-wake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The w14 tail carries the park verbatim: the halt waypoint
    /// after initmem-free, the `safe_halt` RIP with IF=1, the 48
    /// consecutive halt-class exits churn, and the designed run
    /// close -- 1:1 hlt->resume->hlt with zero delivery possible.
    #[test]
    fn prior_tail_names_the_dead_park() {
        let log = read_anchor(PRIOR_LOG);
        for needle in [
            "Freeing unused kernel image (initmem) memory: 2636K",
            "[vmm_smoke] w4 guest halt after exits=30852",
            "w9 halt: rip=0xffffffff819d2a1f",
            "rflags=0x246 if=1",
            "w9 halt loop bound: 48 consecutive halt-class exits",
            "[vmm_smoke] w4 run done: exits=30899",
        ] {
            assert!(log.contains(needle), "prior log missing {needle}");
        }
        // Order: initmem-free -> halt waypoint -> 48-bound ->
        // run-done (the dead park, in order).
        let mut pos = 0usize;
        for needle in [
            "Freeing unused kernel image (initmem)",
            "w4 guest halt after exits=",
            "w9 halt loop bound:",
            "w4 run done: exits=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The deliverable-interrupt check at park: the IF gate verbatim
    /// (`rf & 0x200 != 0` on the frozen RFLAGS), the HALT-only gate
    /// (PAUSE keeps the old resume), and the pick order mirroring
    /// the serviced-exit chain -- NMI first (not IF-maskable), then
    /// under IF the LVTT-due, IPI, ioapic, pic, and the pit0 leg.
    #[test]
    fn wake_gate_verbatim_and_pick_order() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "if exit == VCPU_RUN_EXIT_HALT",
            "rf & 0x200 != 0",
            "park.lapic.peek_nmi()",
            "park.lapic.peek_due()",
            "park.lapic.pending_ipi()",
            "park.ioapic.peek_pending()",
            "park.pic.peek_pending()",
            "park.pit2.irq0_due()",
            "W9_IRQ_VECTOR as u8",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Pick order inside the park loop: NMI -> due -> IPI ->
        // ioapic -> pic -> pit0.
        let mut pos = leg
            .find("let wake: Option<(u8, u8)>")
            .expect("wake pick present");
        for needle in [
            "peek_nmi()",
            "peek_due()",
            "pending_ipi()",
            "ioapic.peek_pending()",
            "pic.peek_pending()",
            "irq0_due()",
        ] {
            let idx = leg[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("pick order missing {needle}"));
            pos += idx + needle.len();
        }
        // The pit0 leg keeps the serviced-chain semantics: assert
        // pin 2 first, an unmasked RTE drains through the ioapic,
        // anything else falls back to the legacy vector.
        for needle in ["park.ioapic.assert_line(2)", "park.pit2.take_irq0()"] {
            assert!(leg.contains(needle), "pit0 leg lost {needle}");
        }
    }

    /// Timer models keep generating while parked: the park service
    /// debits the same per-exit quantum -- pit2/lapic tick, pit/rtc/
    /// hpet advance, UART wire -- plus the virtio drains (a kicked
    /// request completes while the guest waits on its interrupt).
    #[test]
    fn parked_loop_still_polls_timer_models() {
        let leg = read_anchor(LINUX_LEG);
        let start = leg
            .find("fn w15_park_service")
            .expect("park service fn exists");
        let body = &leg[start..];
        for needle in [
            "p.pit2.tick()",
            "p.lapic.tick()",
            "p.pit.advance(pit::PIT_TICKS_PER_EXIT)",
            "p.rtc.advance(rtc::RTC_MILLITICKS_PER_EXIT)",
            "p.hpet.advance(hpet::HPET_TICKS_PER_EXIT)",
            "p.uart_rx.advance()",
            "p.uart_rx.take_irq_edge()",
            "w11_service(",
            "w12_service(",
            "w13_service(",
            "w14_poll(",
        ] {
            assert!(body.contains(needle), "park service lost {needle}");
        }
        // The legs that cannot transition without a guest action
        // stay out: the LAPIC MMIO page poll (a parked vCPU writes
        // no registers) and the ICR census (a guest-write-only
        // tally).
        let end = body.find("\nfn ").expect("park service ends");
        let body = &body[..end];
        assert!(!body.contains("mmio_sync"), "page poll leaked in");
        assert!(!body.contains("icr_tally"), "ICR census leaked in");
    }

    /// The staged vector enters through the same door --
    /// `vm_inject_interrupt` -- and the latch is consumed only
    /// behind a committed call (peek -> commit -> take). Every
    /// source's take sits inside the `is_ok()` arm.
    #[test]
    fn same_door_consume_after_commit() {
        let leg = read_anchor(LINUX_LEG);
        // The park's own commit site -- find it inside the HALT
        // arm's park block (the outer chain's commit sits earlier).
        let park = leg
            .find("if exit == VCPU_RUN_EXIT_HALT")
            .expect("park gate exists");
        let commit = leg[park..]
            .find("vm_inject_interrupt")
            .map(|i| park + i)
            .expect("park commit exists");
        assert!(
            leg[commit..commit + 160].contains(".is_ok()"),
            "park commit not gated on is_ok()"
        );
        // Re-aim (w16-intx-isr): the park commit's src arms grew --
        // w16's ioapic/PIC takes now record credit resets and the
        // vec30 fallback arm comments its tick-class delivery -- so
        // `take_irq0()` / the wake tally / the streak reset sit past
        // the old 2600-byte window (live: ~4500). The pinned
        // semantics are unchanged: every take still sits inside the
        // `is_ok()` arm.
        let window = &leg[commit..commit + 4700];
        for needle in [
            "take_nmi()",
            "take_due()",
            "take_ipi()",
            "take_pending()",
            "take_irq0()",
        ] {
            assert!(
                window.contains(needle),
                "commit window lost a take ({needle:?})"
            );
        }
        assert!(
            window.contains("w15_wake_deliveries += 1;"),
            "wake tally missing"
        );
        assert!(
            window.contains("halt_streak = 0;"),
            "streak reset on delivered wake missing"
        );
    }

    /// The two new non-consuming views mirror `take_pending`
    /// exactly -- same lowest-pin resolution, same vector decode,
    /// zero mutation (`self.out` is read, never cleared).
    #[test]
    fn new_peeks_are_non_consuming() {
        let io = read_anchor(IOAPIC_RS);
        let start = io
            .find("pub fn peek_pending(&self)")
            .expect("ioapic peek exists");
        let body = &io[start..start + 700];
        assert!(body.contains("self.out.trailing_zeros()"));
        assert!(body.contains("decode_rte"));
        assert!(!body.contains("self.out &="), "ioapic peek consumes");
        let pic = read_anchor(PIC_RS);
        let start = pic
            .find("pub fn peek_pending(&self)")
            .expect("pic peek exists");
        let body = &pic[start..start + 800];
        assert!(body.contains("self.out.trailing_zeros()"));
        assert!(body.contains("self.master.icw2"));
        assert!(body.contains("self.slave.icw2"));
        assert!(!body.contains("self.out &="), "pic peek consumes");
    }

    /// The park bound is honest: 2048 polls (~20 s of guest-time at
    /// the ~10 ms quantum) with no deliverable vector prints
    /// `w15 park bound:` and stops -- a real dead park is named,
    /// not churned into exits.
    #[test]
    fn park_bound_named_not_hidden() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "W15_PARK_POLL_BOUND: u64 = 2048",
            "if polls >= W15_PARK_POLL_BOUND",
            "[vmm_smoke] w15 park bound: ",
            " polls without a deliverable vector if=",
        ] {
            assert!(leg.contains(needle), "bound surface lost {needle}");
        }
        // PAUSE exits stay on the old resume -- the park gate is
        // the HLT-only check inside the union arm.
        assert!(leg.contains("VCPU_RUN_EXIT_HALT | VCPU_RUN_EXIT_PAUSE"));
        // The pinned 48-bound stays verbatim -- an unreachable
        // secondary guard now that wakes deliver.
        for needle in [
            "if halt_streak >= 48 {",
            "w9 halt loop bound: ",
            " consecutive halt-class exits",
        ] {
            assert!(leg.contains(needle), "pinned bound lost {needle}");
        }
    }

    /// The census lines: halt-entries / wake-deliveries /
    /// resumed-exits / park-polls tallied on the w15 counters, the
    /// per-wake print under its budget, and the `w15 done:` line.
    #[test]
    fn census_lines_present() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "let mut w15_halt_entries = 0u64;",
            "let mut w15_wake_deliveries = 0u64;",
            "let mut w15_resumed_exits = 0u64;",
            "let mut w15_park_polls = 0u64;",
            "w15_halt_entries += 1;",
            "[vmm_smoke] w15 wake vec=",
            "[vmm_smoke] w15 done: halt_entries=",
            " wake_deliveries=",
            " resumed_exits=",
            " park_polls=",
        ] {
            assert!(leg.contains(needle), "census lost {needle}");
        }
    }

    /// The first park dumps the armed state -- `w10_lapic_dump` at
    /// `w15_halt_entries == 1` names which sources the guest
    /// programmed at the halt (LVTT/SVR, pit2 channels, page regs).
    #[test]
    fn first_park_dumps_armed_state() {
        let leg = read_anchor(LINUX_LEG);
        assert!(
            leg.contains("if w15_halt_entries == 1 {"),
            "first-park dump gate missing"
        );
        let start = leg.find("if w15_halt_entries == 1 {").unwrap();
        let body = &leg[start..start + 700];
        assert!(
            body.contains("w10_lapic_dump(&gmap, &lapic, &pit2)"),
            "park dump call missing"
        );
    }

    /// The fresh canonical log records the mechanism firing: the
    /// `w15 done:` census and at least one delivered wake (`w15
    /// wake vec=`) -- the parked vCPU resumed on a deliverable
    /// vector instead of churning the 48-bound. If the guest armed
    /// no source the honest park bound stands in for the wake line;
    /// either way the run closes by a named path.
    #[test]
    fn new_tail_records_the_wake_path() {
        let log = read_anchor(NEW_LOG);
        assert!(
            log.contains("[vmm_smoke] w15 done: halt_entries="),
            "w15 census missing"
        );
        let woke = log.contains("[vmm_smoke] w15 wake vec=");
        let bounded = log.contains("[vmm_smoke] w15 park bound:");
        assert!(
            woke || bounded,
            "park exited with neither a wake nor the named bound"
        );
        if woke {
            let done = log.find("[vmm_smoke] w15 done: halt_entries=").unwrap();
            let line_end = log[done..].find('\n').unwrap() + done;
            let line = &log[done..=line_end];
            assert!(
                !line.contains("wake_deliveries=0 "),
                "wake lines printed but the delivery tally stayed 0"
            );
        }
        // The run still closes by its own designed path.
        assert!(log.contains("[vmm_smoke] w4 run done: exits="));
    }

    /// Docs carry the mechanism verbatim: the dead-park cause, the
    /// IF-gate semantics, the same-door rule, and the parked items.
    #[test]
    fn docs_hold_mechanism() {
        let adr = read_anchor(LANE_ADR);
        for needle in [
            "pv_native_safe_halt",
            "rf & 0x200",
            "W15_PARK_POLL_BOUND",
            "vm_inject_interrupt",
            "peek_pending",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "pv_native_safe_halt",
            "w15_park_service",
            "rf & 0x200",
            "wake_deliveries=",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: the END-row, the MODS/ROWS sorted admits,
    /// the END decl, the sidecar, and the gitignore negation for
    /// the new canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w15-halt-wake |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w15_halt_wake\"",
            "\"| w15-halt-wake |\"",
            "pub mod r_w15_halt_wake;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w15-halt-wake", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w15-halt-wake/**/*.log"),
            "gitignore negation missing"
        );
        // The union admits the successor lane: decl form, not the
        // bare name.
        assert!(successor_admits("pub mod r_w15_halt_wake;"));
        assert!(successor_admits("| w15-halt-wake |"));
    }
}
