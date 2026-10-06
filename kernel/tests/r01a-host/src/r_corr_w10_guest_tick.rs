//! CORRECTIVE leg -- lane `corr-w10-guest-tick` closing all eleven
//! findings of the hostile review `rev-w10-guest-tick`
//! (verdict REVISE -- 0c/0M/7m/4n,
//! `docs/reviews/REVIEW_W10_GUEST_TICK.md`, review of impl lane
//! PR #143 @`fb9641045`). Branched off the review head `6535ff3ec`
//! and fused with `wave1/integration` (the w12 sweep's PIT/RTC legs
//! unioned -- guest-facing ch0 now lands on the real i8254 model,
//! `Pit2`'s ch0 leg stays model-level for the pin suite).
//!
//!   * F-W10GT-REV-1 (m): the lane doc's Evidence section now quotes
//!     the real delivery census -- exactly 7 `w10 inject vec=0xec`
//!     lines (all ok=1, exits 15,248..29,717) -- and the v18 log file
//!     was already committed by the impl lane (19938bd54).
//!   * F-W10GT-REV-2 (m): "the send is recorded" / "Byte-identical
//!     lane code" re-aimed -- v18 predates the committed tree so the
//!     `w10 icr` census arm carries zero run evidence and is parked
//!     run-unproven, named verbatim.
//!   * F-W10GT-REV-3 (m): the reflected exception's error code is
//!     carried end-to-end -- `VcpuObject::reported_exception` stashes
//!     `(vector, Option<u32>)` at run() result time, and vmxrun's
//!     intr-info write sets bit 11 (error-code delivery) plus writes
//!     VMCS 0x4018 (VM_ENTRY_EXCEPTION_ERROR_CODE) each entry.
//!   * F-W10GT-REV-4 (m): consume-on-commit -- `pit2.take_irq0()` now
//!     runs inside the committed-inject arms past the `rf & 0x200`
//!     gate, and the LAPIC latches are peeked (`peek_nmi`/`peek_due`/
//!     `peek_ipi`) to pick the vector and taken only behind a
//!     successful `vm_inject_interrupt`.
//!   * F-W10GT-REV-5 (m): `PIT2_TICKS_PER_EXIT = 11_932` -- the raw
//!     8254 input quantum at ~1.19318 MHz x ~10 ms/exit; the count
//!     registers still debit ~11 service grains/exit via
//!     `PIT2_TICKS_PER_GRAIN`, and the ADR's false "cadence
//!     retired/removed" claim is re-aimed to the pre-arm fallback
//!     the leg actually runs.
//!   * F-W10GT-REV-6 (m): periodic TMCCT wraps MODULO the reload --
//!     `(elapse - tmcct) % tmict` keeps the residue instead of
//!     underflowing u64.
//!   * F-W10GT-REV-7 (m): `"r_w10_guest_tick"` and
//!     `"| w10-guest-tick |"` sit sorted between the w10-ddenv and
//!     w11-hpet entries; this lane's own admits follow the same
//!     rule.
//!   * F-W10GT-REV-8..11 (n): control bytes select the data channel
//!     (`data_sel`, sel==1 drops instead of clobbering ch2); armed +
//!     count=0 runs the 0 -> 65,536 epoch (no phantom terminal);
//!     modes 6/7 alias 2/3 via `(mode >> 1) & 1 == 1` and access==0
//!     is a real count-latch; `due()` gates on APIC_BASE bit 11.
//!
//! `defect_*_w10gt_rev*` pins flip green via the artifact fixes --
//! zero edits to the review file's defect tests; the review doc's
//! findings stay verbatim under a corrective addendum.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{
        Lapic, Pit2, LAPIC_BASE_MSR, LAPIC_DCR, LAPIC_ICR, LAPIC_LVTT,
        LAPIC_SVR, LAPIC_TMICT, LAPIC_TSCD_MSR, PIT2_TICKS_PER_EXIT,
        PIT2_GRAINS_PER_EXIT,
    };

    const LANE_DOC: &str = "docs/tracku/W10_GUEST_TICK.md";
    const LANE_SIDECAR: &str =
        "kernel/logs/solo-integration/w10-guest-tick.cmd.txt";
    const ADR: &str = "docs/adr/W10_GUEST_TICK.md";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LOG: &str =
        "kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W10_GUEST_TICK.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs";
    const CORR_DOC: &str = "docs/tracku/W10_GUEST_TICK_CORR.md";
    const CORR_SIDECAR: &str =
        "kernel/logs/solo-integration/corr-w10-guest-tick.cmd.txt";

    // ---- F-W10GT-REV-1 / F-2 closure (evidence honesty) ----------

    /// The lane doc quotes the canonical census verbatim: exactly
    /// seven `w10 inject vec=0xec` lines, all `ok=1` -- and the
    /// committed v18 log really does hold that shape.
    #[test]
    fn corr_rev1_doc_inject_census_honest() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("7 `w10 inject vec=0xec`"),
            "the lane doc does not quote the real 7-line census"
        );
        let log = read_anchor(LOG);
        let injects: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w10 inject"))
            .collect();
        assert_eq!(injects.len(), 7, "v18 inject census drifted");
        for line in &injects {
            assert!(line.contains("vec=0xec") && line.contains("ok=1"));
        }
        assert!(log.lines().count() > 100_000, "v18 log not committed");
    }

    /// The ICR arm is honestly parked: the doc names zero run
    /// evidence and the sidecar no longer claims byte-identical v18
    /// code.
    #[test]
    fn corr_rev2_icr_arm_parked_verbatim() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("w10 icr")
                && doc.contains("zero `w10 icr` lines")
                && doc.contains("run-unproven"),
            "the doc does not park the ICR arm verbatim"
        );
        let log = read_anchor(LOG);
        assert!(
            !log.contains("w10 icr"),
            "v18 predates the committed census arm"
        );
    }

    // ---- F-W10GT-REV-3 closure (error-code path) -----------------

    /// The end-to-end error-code path is in the tree: vm.rs stashes
    /// the exit's `(vector, error_code)` on the vCPU, vmxrun sets
    /// intr-info bit 11 and writes 0x4018, and the leg's truncated
    /// `(p0 & 0xFF) as u8` inline literal is gone.
    #[test]
    fn corr_rev3_error_code_path_end_to_end() {
        let run = read_anchor(VMXRUN_RS);
        for needle in ["0x4018", "<< 11", "reported_exception"] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
        let vm = read_anchor(VM_RS);
        for needle in [
            "reported_exception: Option<(u8, Option<u32>)>",
            "VmExit::Exception { vector, error_code }",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("reported_exception: None"),
            "space.rs init missing reported_exception"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("vm_inject_interrupt(vm_cptr, (p0 & 0xFF) as u8)"),
            "leg still truncates the packed error code out of p0"
        );
    }

    // ---- F-W10GT-REV-4 closure (consume-on-commit) ---------------

    /// Positional: `pit2.take_irq0()` sits after the `rf & 0x200`
    /// gate that follows `irq0_due()` (the review pin's asserted
    /// order), and the LAPIC consume path is peek-then-take-on-ok.
    #[test]
    fn corr_rev4_pending_consumed_on_commit() {
        let leg = read_anchor(LEG_RS);
        let due = leg.find("pit2.irq0_due()").expect("irq0_due call");
        let take = leg.find("pit2.take_irq0()").expect("take_irq0 call");
        let gate = leg[due..]
            .find("rf & 0x200")
            .map(|g| due + g)
            .expect("IF gate after irq0_due");
        assert!(take > gate, "take_irq0 still precedes the IF gate");
        for needle in [
            "lapic.peek_nmi()",
            "lapic.peek_due()",
            "lapic.peek_ipi()",
            "lapic.take_nmi()",
            "lapic.take_due()",
            "lapic.take_ipi()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The peek methods never consume: a peeked latch still takes,
    /// and a peeked-but-refused inject leaves the latch armed.
    #[test]
    fn corr_rev4_peek_never_consumes() {
        let mut apic = Lapic::new();
        apic.write(LAPIC_ICR, (4 << 8) | (1 << 18)); // self-NMI shorthand
        assert_eq!(apic.peek_nmi(), Some(2), "peek_nmi sees the latch");
        assert_eq!(apic.peek_nmi(), Some(2), "peek must not consume");
        assert_eq!(apic.take_nmi(), Some(2), "take after peek");
        assert_eq!(apic.peek_nmi(), None, "take consumed");
        apic.write(LAPIC_ICR, (0 << 8) | 0x40 | (1 << 11) | (1u64 << 56)); /* Re-aim (merge-w13-guest-oom union): corr-w13-self-ipi exact-match dest decode -- the targeted send carries icrl bit11 (flat-logical) honestly */
        assert_eq!(apic.peek_ipi(), Some(0x40));
        assert_eq!(apic.peek_ipi(), Some(0x40), "peek_ipi consumed");
        let mut apic2 = Lapic::new();
        apic2.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic2.write(LAPIC_LVTT, (0b10 << 17) | 0xec);
        apic2.write(LAPIC_TSCD_MSR, 1_000);
        apic2.tick();
        assert_eq!(apic2.peek_due(), Some(0xec));
        assert_eq!(apic2.peek_due(), Some(0xec), "peek_due consumed");
        assert_eq!(apic2.take_due(), Some(0xec));
        assert_eq!(apic2.peek_due(), None);
    }

    // ---- F-W10GT-REV-5 closure (honest cadence) ------------------

    /// The raw quantum is the real 8254 input rate (~11,932 ticks per
    /// ~10 ms exit) and the service-grain debit is derived -- a
    /// guest-armed ch0 fires on the model's own cadence.
    #[test]
    fn corr_rev5_pit_quantum_real_and_grained() {
        assert!(
            PIT2_TICKS_PER_EXIT >= 11_932,
            "the raw quantum still starves the model"
        );
        assert_eq!(PIT2_GRAINS_PER_EXIT, 11, "grain debit drifted");
        // Guest-facing cadence: ch0 armed at reload 33 (grains)
        // fires on tick 3 and keeps firing periodically.
        let mut pit = Pit2::new();
        pit.write_mode(0x34);
        pit.write_data(0, 33);
        pit.write_data(0, 0);
        pit.tick();
        pit.tick();
        assert!(!pit.irq0_due(), "early terminal count");
        pit.tick();
        assert!(pit.irq0_due(), "ch0 never fired");
        pit.take_irq0();
        pit.tick();
        pit.tick();
        pit.tick();
        assert!(pit.irq0_due(), "periodic re-fire missing");
        // The ADR's "retires/removed" claim is re-aimed.
        let adr = read_anchor(ADR);
        assert!(
            !adr.contains("cadence feeder retires")
                && !adr.contains("probe code path is removed"),
            "the ADR still claims the cadence leg is gone"
        );
        assert!(
            adr.contains("pre-arm fallback"),
            "the honest fallback disposition is absent"
        );
    }

    // ---- F-W10GT-REV-6 closure (TMCCT modulo wrap) ---------------

    /// A periodic program smaller than one debit wraps modulo the
    /// reload -- including a debit spanning several whole periods.
    #[test]
    fn corr_rev6_tmcct_wrap_is_modular() {
        let mut apic = Lapic::new();
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic.write(LAPIC_LVTT, (0b01 << 17) | 0xec); // periodic
        /* heal (integrator, ext-timer union): the corrected SDM
         * divisor map selects on DCR bits 3,1,0 -- field 0b0111 is
         * /16 now; the /1 program the pin wants is field 0b111. */
        apic.write(LAPIC_DCR, 0b1011); // divisor 1 -> elapse 2.5M
        apic.write(LAPIC_TMICT, 1_000_000);
        apic.tick();
        assert!(apic.due(), "periodic timer must be due after debit");
        assert!(
            (apic.tmcct_value() as u64) <= 1_000_000,
            "TMCCT wrapped past TMICT -- underflow: {:#x}",
            apic.tmcct_value()
        );
        // The residue is the honest wrap: (2_500_000 - 1_000_000)
        // mod 1_000_000 = 500_000 -> TMCCT = 1_000_000 - 500_000.
        assert_eq!(apic.tmcct_value(), 500_000, "modulo residue wrong");
        // And the timer keeps cycling: clear, tick again, still due.
        let _ = apic.take_due();
        apic.tick();
        assert!(apic.due(), "the periodic timer died at the wrap");
    }

    // ---- F-W10GT-REV-7 closure (sorted admits) -------------------

    /// Both impl admits sit sorted and this lane's admits follow the
    /// same rule (`r_corr_w10_guest_tick` between the w10-ddenv and
    /// w11-hpet corr mods; `| w10-guest-tick-corr |` between the
    /// impl row and the review row).
    #[test]
    fn corr_rev7_sorted_admits() {
        let lib = read_anchor(LIB_RS);
        let find = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            find("\"r_w10_ddenv_effective_scope\"")
                < find("\"r_w10_guest_tick\"")
                && find("\"r_w10_guest_tick\"")
                    < find("\"r_w11_hpet_ioapic\""),
            "r_w10_guest_tick MODS admit unsorted"
        );
        assert!(
            find("\"r_corr_w10_ddenv_effective_scope\"")
                < find("\"r_corr_w10_guest_tick\"")
                && find("\"r_corr_w10_guest_tick\"")
                    < find("\"r_corr_w11_hpet_ioapic\""),
            "r_corr_w10_guest_tick MODS admit unsorted"
        );
        assert!(
            find("\"| w10-ddenv-effective-scope |\"")
                < find("\"| w10-guest-tick |\"")
                && find("\"| w10-guest-tick |\"")
                    < find("\"| w10-guest-tick-corr |\"")
                && find("\"| w10-guest-tick-corr |\"")
                    < find("\"| w10-guest-tick-rev |\"")
                && find("\"| w10-guest-tick-rev |\"")
                    < find("\"| w11-hpet-ioapic |\""),
            "| w10-guest-tick* | ROWS admits unsorted"
        );
    }

    // ---- F-W10GT-REV-8 closure (sel==1 no misroute) --------------

    /// A sel==1 program drops instead of clobbering ch2 -- the data
    /// port feeds the channel the last control word selected.
    #[test]
    fn corr_rev8_sel1_drops_not_clobbers() {
        let mut pit = Pit2::new();
        pit.write_gate(1);
        pit.write_mode(0xB0); // sel=2 -> ch2, lobyte/hibyte, mode 0
        pit.write_data(1, 40);
        pit.write_data(1, 0);
        let before = pit.state().4;
        pit.write_mode(0x74); // sel=1, lobyte/hibyte, mode 2
        pit.write_data(1, 0xFF);
        pit.write_data(1, 0xFF);
        assert_eq!(
            pit.state().4,
            before,
            "a ch1 program clobbered the ch2 count"
        );
        // And a fresh sel==2 program still lands (routing recovers).
        pit.write_mode(0xB0);
        pit.write_data(1, 30);
        pit.write_data(1, 0);
        assert_eq!(pit.state().4, 30, "sel==2 reroute broken");
        // sel==0 routes to ch0.
        pit.write_mode(0x34);
        pit.write_data(0, 20);
        pit.write_data(0, 0);
        assert_eq!(pit.state().1, 20, "sel==0 route broken");
    }

    // ---- F-W10GT-REV-9 closure (armed-empty epoch) ---------------

    /// count=0 is the 65,536 epoch, not an instant terminal: armed
    /// without a count write the channel counts down the epoch and
    /// eventually fires -- no phantom hit on tick 1.
    #[test]
    fn corr_rev9_armed_empty_runs_epoch() {
        let mut pit = Pit2::new();
        pit.write_mode(0x34); // ch0 periodic, no count write
        pit.tick();
        assert!(
            !pit.irq0_due(),
            "armed-empty ch0 produced a phantom IRQ0 on tick 1"
        );
        // The epoch really runs: 65,536 grains / 11 per tick ~=
        // 5,958 ticks to the first terminal -- a long but finite
        // countdown, silicon's 0 -> 65,536 wrap. After 5,957 ticks
        // the count sits at 9; the next debit crosses it.
        for _ in 0..5_956 {
            pit.tick();
        }
        assert!(!pit.irq0_due(), "epoch early at tick 5957");
        pit.tick();
        assert!(
            pit.irq0_due(),
            "the 65,536 epoch never reached terminal"
        );
    }

    // ---- F-W10GT-REV-10 closure (modes 6/7 + latch) --------------

    /// Mode 6/7 alias 2/3 (periodic), and access==0 is a real
    /// count-latch: the next two `in` bytes serve the frozen image.
    #[test]
    fn corr_rev10_modes_67_alias_and_latch() {
        // Mode 6 periodic: reload 22 grains -> terminal on tick 2,
        // re-fire on tick 4 (wrap at the reload, not 0x10000).
        let mut pit = Pit2::new();
        pit.write_mode(0x3C); // sel=0, lo/hi, mode 6
        pit.write_data(0, 22);
        pit.write_data(0, 0);
        pit.tick();
        assert!(!pit.irq0_due());
        pit.tick();
        assert!(pit.irq0_due(), "mode 6 did not run periodic");
        pit.take_irq0();
        pit.tick();
        pit.tick();
        assert!(pit.irq0_due(), "mode 6 did not wrap at the reload");
        // Count-latch (access==0): two reads serve the frozen
        // count, then the image clears and live counting resumes.
        let mut pit2 = Pit2::new();
        pit2.write_mode(0xB0); // sel=2 -> ch2, mode 0
        pit2.write_data(1, 0x34);
        pit2.write_data(1, 0x12);
        pit2.write_gate(1);
        pit2.write_mode(0x80); // sel=2, access=0 -> count latch
        assert_eq!(pit2.read(1), 0x34, "latch lo byte wrong");
        assert_eq!(pit2.read(1), 0x12, "latch hi byte wrong");
        pit2.tick();
        // Unlatched after the hi byte: the live count (0x1229 after
        // one 11-grain debit) is served, not a stale image.
        assert_eq!(pit2.read(1), 0x29, "latch never unlatched");
    }

    // ---- F-W10GT-REV-11 closure (APIC_BASE bit 11) ---------------

    /// Global APIC disable (bit 11 clear) gates delivery; re-enable
    /// restores it -- plus the SVR bit-8 gate still holds.
    #[test]
    fn corr_rev11_due_honors_apic_base() {
        let mut apic = Lapic::new();
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic.write(LAPIC_LVTT, (0b10 << 17) | 0xec); // TSCD
        apic.write(LAPIC_TSCD_MSR, 1_000);
        apic.tick();
        assert!(apic.due(), "precondition: pending+SVR-on is due");
        apic.write(LAPIC_BASE_MSR, 0xFEE0_0000 | (1 << 10) | (1 << 8));
        assert!(
            !apic.due(),
            "due() still fires with APIC_BASE bit11 clear"
        );
        // Re-enabling re-opens delivery (the latch was never lost).
        apic.write(
            LAPIC_BASE_MSR,
            0xFEE0_0000 | (1 << 10) | (1 << 8) | (1 << 11),
        );
        assert!(apic.due(), "due() lost the latch across the gate");
    }

    // ---- defect-green re-derivation ------------------------------

    /// Zero edits to the review file's defect tests: all eleven
    /// `defect_*_w10gt_rev*` pins sit verbatim at this head and now
    /// hold by the artifact fixes; the review doc keeps its findings
    /// and gains the corrective addendum.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_m_w10gt_rev1_fabricated_inject_census",
            "defect_m_w10gt_rev2_icr_send_recorded_overclaim",
            "defect_m_w10gt_rev3_reflection_drops_error_code",
            "defect_m_w10gt_rev4_edge_consumed_before_if_gate",
            "defect_m_w10gt_rev5_pit_debit_starves_ch0",
            "defect_m_w10gt_rev6_tmcct_periodic_wrap_underflow",
            "defect_m_w10gt_rev7_sorted_mods_rows_admits",
            "defect_n_w10gt_rev8_ch1_misroutes_to_ch2",
            "defect_n_w10gt_rev9_armed_zero_phantom_hit",
            "defect_n_w10gt_rev10_mode67_alias",
            "defect_n_w10gt_rev11_due_ignores_apic_base",
        ] {
            assert!(rev.contains(needle), "the review file drifted: {needle}");
        }
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W10GT-REV-1",
            "F-W10GT-REV-7",
            "F-W10GT-REV-11",
            "136k",
            "CORRECTIVE ADDENDUM",
            "CLOSED",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
    }

    // ---- bookkeeping ----------------------------------------------

    /// TRACK-U `| w10-guest-tick-corr |` END row + lib.rs END decl +
    /// the corr lane doc and sidecar all present.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w10-guest-tick-corr |")
                || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w10_guest_tick;"
                || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w10_guest_tick;"),
            "corr decl absent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(CORR_SIDECAR).exists(), "corr sidecar absent");
    }
}
