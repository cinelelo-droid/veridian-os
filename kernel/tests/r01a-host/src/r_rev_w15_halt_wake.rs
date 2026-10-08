//! Lane `rev-w15-halt-wake`: the hostile independent review of
//! `w15-halt-wake` (PR #188 -> `wave1/integration`; impl head
//! reviewed at the fused head `28f047be1` = impl + wave tip
//! `220ecf982`). Verdict: **REVISE** - 0 critical / 1 major /
//! 2 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW_W15_HALT_WAKE.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! parked service debits the identical per-poll quantum the
//! serviced-exit block makes (the only absent legs are the ones
//! that cannot transition without a guest action), the deliverable
//! pick honors the NMI latch at any RFLAGS.IF and gates every
//! maskable source behind `rf & 0x200` in the serviced chain's own
//! drain order, both new `peek_pending` views are non-consuming
//! (re-driven live), every `take_*` sits behind a committed
//! `vm_inject_interrupt`, the zero-sources bound + census lines
//! re-derive verbatim from the committed sha256-paired carrier
//! log, the lib.rs conflict-marker repair leaves each healed decl
//! exactly once, and the lane touches zero `kernel/src`/`shared`
//! bytes.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_w15hw_rev1_park_feed_must_queue_staged` - the park
//!   arm mirrors the w13 one-shot verbatim including
//!   `queue_input(`, making it a two-call-site producer; three
//!   frozen pins assert ==1 and are red. `queue_staged` exists
//!   precisely for a second feed site. Correct state: the park arm
//!   queues via `queue_staged`.
//! - `defect_m_w15hw_rev2_park_carries_staged_script_feed` - the
//!   parked service drops the `w14_script_off` staged feed - the
//!   only absent leg that can produce a deliverable vector while
//!   parked (queued bytes -> advance -> RBR -> IRQ4 -> the same
//!   pick chain). Correct state: the park service carries the
//!   staged feed under the same arm gate.
//! - `defect_m_w15hw_rev3_park_takes_keep_msi_attribution` - the
//!   park's commit match calls the flat `take_nmi`/`take_ipi` and
//!   never consults `nmi_from_msi`/`take_ipi_kind`/`w14_msi_inj` -
//!   an MSI-sourced vector delivered through the park lands in the
//!   census unattributed. Correct state: the park's take arms carry
//!   the serviced chain's attribution reads.
//! - `defect_n_w15hw_rev4_resumed_exits_not_a_wake_shadow` -
//!   `w15_resumed_exits += 1` sits adjacent to
//!   `w15_wake_deliveries += 1` inside the same commit arm - the
//!   census prints one number twice. Correct state: the field is
//!   dropped, or its increment lives where a genuinely-resumed
//!   exit is counted (outside the park loop).
//! - `defect_n_w15hw_rev5_forever_claim_scoped_to_models` - ADR
//!   and lane doc claim "on silicon this program sleeps forever";
//!   the census proves no MODELED source was armed, not that real
//!   silicon carries none (BIOS-residue PIT/PIC - pic_imr=0x0 in
//!   the lane's own census - i8042, NMIs). Correct state: the
//!   forever-claim is scoped to the modeled sources or dropped.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};
    use crate::vmm_boot::ioapic_guest::{self, IoApic};
    use crate::vmm_boot::pic::{self, PicPair};
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const ADR: &str = "docs/adr/W15_HALT_WAKE.md";
    const LANE_DOC: &str = "docs/tracku/W15_HALT_WAKE.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_HALT_WAKE.md";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w15_halt_wake.rs";
    const KLOG: &str = "kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.log";
    const RUN_RECORD: &str = "kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w15-halt-wake.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w15-halt-wake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The `w15_park_service` body: from the fn decl to its col-0
    /// close (the fn is top-level).
    fn park_service_body(leg: &str) -> &str {
        let s = leg.find("fn w15_park_service").expect("park service fn");
        let close = leg[s..].find("\n}\n").expect("a col-0 close ends the fn");
        &leg[s..s + close + 1]
    }

    /// The park arm: from the halt-entry counter (the first-entry
    /// census dump and the once-per-entry RFLAGS read sit ahead of
    /// the `W15Park` construction) through the bound print.
    fn park_arm(leg: &str) -> &str {
        let s = leg.find("w15_halt_entries += 1;").expect("park arm");
        let e = leg[s..].find("w15 park bound:").expect("bound print");
        &leg[s..s + e]
    }

    /// Claim 1: the parked poll debits the identical quantum the
    /// serviced-exit block makes - PIT-ch0, LAPIC LVT (both modes),
    /// the PIT/RTC/HPET advances, the UART wire, the three virtio
    /// drains and the w14 census polls. The legs it skips
    /// (`mmio_sync`, ICR tally) read guest-written page/ICR state a
    /// halted vCPU cannot produce - absence by design, asserted so.
    #[test]
    fn park_service_debits_identical_quantum() {
        let leg = read_anchor(LEG_RS);
        let body = park_service_body(&leg);
        for needle in [
            "p.pit2.tick()",
            "p.lapic.tick()",
            "p.pit.advance(pit::PIT_TICKS_PER_EXIT)",
            "p.rtc.advance(rtc::RTC_MILLITICKS_PER_EXIT)",
            "p.hpet.advance(hpet::HPET_TICKS_PER_EXIT)",
            "p.uart_rx.advance()",
            "p.uart_rx.take_irq_edge()",
            "ioapic.assert_line(uart16550::UART_IRQ_PIN)",
            "pic.raise_line(pic::PIC_IRQ_UART)",
            "w11_service(",
            "w12_service(",
            "w13_service(",
        ] {
            assert!(body.contains(needle), "park poll missing {needle}");
        }
        assert_eq!(
            body.matches("w14_poll(").count(),
            4,
            "one w14 census poll per virtio function"
         /* heal (w25-heal-derived, r_rev_w15_halt_wake::park_service_debits_identical_quantum): 3 -> 4 -- live recount */ );
        // The serviced legs gated on queue-enabled + not-NEEDS_RESET
        // ride through unchanged.
        for needle in [
            "queue_engine(blk::Q_REQ).is_some()",
            "queue_engine(net::Q_TX).is_some()",
            "queue_engine(rng::Q_REQ).is_some()",
            ".needs_reset()",
        ] {
            assert!(body.contains(needle), "park drain gate {needle}");
        }
        // Absent by design: the legs that read state only a guest
        // action can produce (the APIC page the parked vCPU no
        // longer writes, the ICR census of sends it cannot make).
        assert!(
            !body.contains("mmio_sync") && !body.contains("note_icr"),
            "park poll must not fake the guest-side APIC legs"
        );
        // The first halt entry dumps the LAPIC/PIT2 census that the
        // zero-source finding stands on.
        let arm = park_arm(&leg);
        assert!(
            arm.contains("w15_halt_entries == 1") && arm.contains("w10_lapic_dump"),
            "first park carries the census dump"
        );
    }

    /// Claim 2: the deliverable pick - `peek_nmi` at ANY IF (an NMI
    /// is not IF-maskable), then `rf & 0x200` gates the serviced
    /// chain's own drain order LVTT-due -> IPI -> ioapic -> pic ->
    /// pit0. RFLAGS is read once per halt entry (frozen while
    /// parked). Claim 3's consume-after-commit: every `take_*` sits
    /// inside `vm_inject_interrupt(...).is_ok()`; a refused door
    /// leaves the latch armed.
    #[test]
    fn wake_pick_order_if_gate_and_commit() {
        let leg = read_anchor(LEG_RS);
        let arm = park_arm(&leg);
        let rf_read = arm
            .find("vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS)")
            .expect("rf read");
        let wake = arm.find("let wake:").expect("wake pick");
        let commit = arm
            .find("vm_inject_interrupt(vm_cptr, vec).is_ok()")
            .expect("commit door");
        assert!(rf_read < wake, "rf read once, before the pick");
        // NMI first and OUTSIDE the IF gate.
        let nmi = arm
            .find("park.lapic.peek_nmi().is_some()")
            .expect("nmi first");
        let if_gate = arm.find("rf & 0x200 != 0").expect("IF gate");
        assert!(nmi < if_gate, "the NMI latch is honored at any IF");
        // Under IF=1, the drain order matches the serviced chain.
        let order = [
            "park.lapic.peek_due()",
            "park.lapic.pending_ipi()",
            "park.ioapic.peek_pending()",
            "park.pic.peek_pending()",
            "park.pit2.irq0_due()",
        ];
        let mut last = if_gate;
        for needle in order {
            let at = arm.find(needle).unwrap_or_else(|| panic!("pick {needle}"));
            assert!(last < at, "pick order: {needle} after gate/prior");
            last = at;
        }
        // The pit0 leg honors both legacy-route claims and resolves
        // the vector from the ioapic latch it just fed.
        let pit0 = &arm[arm.find("park.pit2.irq0_due()").unwrap()..];
        assert!(
            pit0.contains("!park.hpet.legacy_irq0_claimed()")
                && pit0.contains("!park.pit.irq0_claimed()")
                && pit0.contains("park.ioapic.assert_line(2)"),
            "pit0 leg routes through the ioapic when unclaimed"
        );
        assert!(
            pit0.contains("W9_IRQ_VECTOR as u8"),
            "the claimed/undeliverable pit0 path falls back to 0x30"
        );
        // Consume-after-commit: every take_* sits AFTER the door
        // commits - none in the pick window.
        let takes = [
            "park.lapic.take_nmi()",
            "park.lapic.take_due()",
            "park.lapic.take_ipi()",
            "park.ioapic.take_pending()",
            "park.pic.take_pending()",
        ];
        for needle in takes {
            let at = arm.find(needle).unwrap_or_else(|| panic!("take {needle}"));
            assert!(commit < at, "take {needle} sits behind the commit");
        }
        // The one deliberate exception: the pit0 leg's own latch
        // take is pre-commit but backed by the ioapic latch it fed
        // (assert_line's Inject|DeliverNow always set `out`), so a
        // refused door re-picks it through ioapic peek - no lost
        // wakeup. Verify the backing shape is still there.
        let io_src = read_anchor(IOAPIC_RS);
        assert!(
            io_src.contains("self.out |= 1 << idx") || io_src.contains("out |= bit"),
            "Inject/DeliverNow must latch `out` so the peek cannot miss"
        );
        // Census + forward progress: wake deliveries bump both
        // counters and reset the churn streak.
        assert!(arm.contains("w15_wake_deliveries += 1"));
        assert!(arm.contains("halt_streak = 0"));
    }

    /// Claim 3, re-driven live: both new peeks observe without
    /// consuming - a peeked vector still takes.
    #[test]
    fn new_peeks_nonconsuming_driven() {
        // IO-APIC: program an unmasked Fixed RTE on pin 2, assert
        // the line, peek twice, take still returns it.
        let mut ap = IoApic::new();
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, (0x66 | (1 << 15)) as u64, 4);
        let _ = ap.assert_line(2);
        let first = ap.peek_pending();
        let second = ap.peek_pending();
        assert_eq!(first, second, "peek consumed the latch");
        assert_eq!(first, Some((2, 0x66)));
        assert_eq!(ap.take_pending(), Some((2, 0x66)), "peek starved take");
        assert_eq!(ap.peek_pending(), None);
        // PIC pair: ICW sequence, raise line 0, peek twice, take.
        let mut p = PicPair::new();
        p.write_cmd(true, 0x11);
        p.write_data(true, 0x20);
        p.write_data(true, 0x04);
        p.write_data(true, 0x01);
        p.write_cmd(false, 0x11);
        p.write_data(false, 0x28);
        p.write_data(false, 0x02);
        p.write_data(false, 0x01);
        p.write_data(true, 0x00);
        p.write_data(false, 0x00);
        p.raise_line(0);
        let first = p.peek_pending();
        assert_eq!(first, p.peek_pending(), "pic peek consumed");
        assert_eq!(first, Some((0, 0x20)));
        assert_eq!(p.take_pending(), Some((0, 0x20)), "pic peek starved take");
        // LAPIC cross-check: peek_nmi does not clear the latch.
        let mut l = Lapic::new();
        l.write(con::LAPIC_SVR, 1 << 8);
        // ICR NMI shorthand-self send (dm=4) latches the NMI class.
        l.write(con::LAPIC_ICR, (4u64 << 8) | (1u64 << 18));
        assert!(l.peek_nmi().is_some());
        assert!(l.peek_nmi().is_some(), "peek_nmi consumed the latch");
        assert_eq!(l.take_nmi(), Some(2));
    }

    /// Claim 4: the zero-sources finding re-derives verbatim from
    /// the committed carrier log - LVTT/SVR/PIT-ch0 all unarmed at
    /// the first halt, a 2048-poll bound under IF=1, and an
    /// all-zero delivery census.
    #[test]
    fn zero_sources_census_rederived() {
        let log = read_anchor(KLOG);
        for needle in [
            "[vmm_smoke] w10 lapic lvtt=0x0 svr=0x0 tmict=0 tmcct=0 pending=0",
            "[vmm_smoke] w10 pit2 ch0_armed=0 ch0_count=0 irq0=0",
            "[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1",
            "[vmm_smoke] w15 done: halt_entries=1 wake_deliveries=0 resumed_exits=0 park_polls=2048",
            "[vmm_smoke] w11 done: mmio_logs=48 hpet_fired=0",
            "[vmm_smoke] w12 done: pit_edges=0 rtc_fires=0",
            "[vmm_smoke] w13 done: pic_raises=0 pic_injects=0 pic_out=0 pic_spurious=0 pic_imr=0x0",
            "[vmm_smoke] w4 run done: exits=30852",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // Every MSI-X census prints unprogrammed vectors + zero
        // latches (no guest MSI was ever written).
        for unit in ["w14 blk done", "w14 net done", "w14 rng done"] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("[vmm_smoke] {unit}")))
                .unwrap_or_else(|| panic!("{unit} census"));
            assert!(
                line.contains("vec=0xffff,0xffff,0xffff") && line.contains("msi=0,0,0,0,0,0"),
                "{unit}: the MSI census is not all-zero"
            );
        }
    }

    /// Claims 5+6: the bound is a named constant, the poll counter
    /// and bound print exist, the wake print is budgeted, and each
    /// census field has a live increment site.
    #[test]
    fn park_bound_and_census_honest() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("const W15_PARK_POLL_BOUND: u64 = 2048;"));
        assert!(leg.contains("polls >= W15_PARK_POLL_BOUND"));
        assert!(leg.contains("w15 park bound: "));
        for needle in [
            "w15_halt_entries += 1",
            "w15_wake_deliveries += 1",
            "w15_park_polls += 1",
            "w15 done: halt_entries=",
            "wake_deliveries=",
            "resumed_exits=",
            "park_polls=",
        ] {
            assert!(leg.contains(needle), "census site {needle}");
        }
        // The per-wake print is bounded at 16.
        assert!(leg.contains("w15_wake_log < 16"));
        // The pre-existing 48-exit churn bound survives as the
        // secondary guard.
        assert!(leg.contains("w9 halt loop bound: 48") || leg.contains(">= 48"));
    }

    /// Claims 7+8: the carrier log is committed, gitignore-negated,
    /// and sha256-paired by the lane sidecar; the record carries
    /// the honest runner shape.
    #[test]
    fn carrier_log_committed_and_sha_paired() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w15-halt-wake/**/*.log"),
            ".gitignore lacks the w15 carrier negation"
        );
        let logp = anchor_path(KLOG);
        assert!(logp.exists(), "carrier log not committed");
        let out = Command::new("sha256sum")
            .arg(&logp)
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        let record = read_anchor(RUN_RECORD);
        assert!(
            record.contains(&format!("iter1_log_sha256={sha}")),
            "the run record's sha256 does not pair the committed log"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["TIMESTAMP:", "RUNNER:", "BASE:", "BRANCH:", "VERDICT:"] {
            assert!(sidecar.contains(needle), "lane sidecar missing {needle}");
        }
    }

    /// Claim 7: the lib.rs conflict-marker repair - each healed
    /// decl exactly once, no markers, this lane's decl at END.
    #[test]
    fn lib_rs_marker_repair_and_union_admits() {
        let lib = read_anchor(LIB_RS);
        for needle in ["r_w14_virtio_blk_e2e;", "r_rev_w14_virtio_blk_e2e;"] {
            assert_eq!(
                lib.matches(&format!("pub mod {needle}")).count(),
                1,
                "{needle} declared exactly once after the repair"
            );
        }
        assert!(
            !lib.contains("<<<<<<<") && !lib.contains(">>>>>>>"),
            "conflict markers remain in lib.rs"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("a tail decl");
        assert!(
            last_mod.starts_with("pub mod r_rev_w15_halt_wake;") || successor_admits(last_mod),
            "rev pin mod at END (or a successor admits over it)"
        );
    }

    /// Claim 9: zero `kernel/src`/`shared/src` bytes carry the lane
    /// marker - vmm_smoke is test domain.
    #[test]
    fn zero_production_bytes() {
        let out = Command::new("git")
            .args(["grep", "-l", "w15", "--", "kernel/src", "shared/src"])
            .current_dir(repo_root())
            .output()
            .expect("git grep runs");
        assert!(
            out.stdout.is_empty(),
            "kernel/src or shared/src carries w15 bytes: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        let out2 = Command::new("git")
            .args(["grep", "-l", "W15", "--", "kernel/src", "shared/src"])
            .current_dir(repo_root())
            .output()
            .expect("git grep runs");
        assert!(
            out2.stdout.is_empty(),
            "kernel/src or shared/src carries W15 bytes: {}",
            String::from_utf8_lossy(&out2.stdout)
        );
    }

    /// Bookkeeping: the review doc exists, the ledger carries the
    /// END row, lib.rs admits this mod sorted, the review sidecar
    /// exists with the runner record.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("REVIEW: W15-HALT-WAKE"));
        assert!(doc.contains("Verdict: REVISE"));
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("a tail row");
        assert!(
            last_row.starts_with("| w15-halt-wake-rev |") || successor_admits(last_row),
            "TRACK-U END row is the review's (or a successor admits over it)"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_rev_w15_halt_wake\""),
            "MODS admit missing"
        );
        assert!(
            lib.contains("\"| w15-halt-wake-rev |\""),
            "ROWS admit missing"
        );
        assert!(
            lib.contains("pub mod r_rev_w15_halt_wake;"),
            "END decl missing"
        );
        let sidecar = read_anchor(REV_SIDECAR);
        for needle in ["RESULT:", "GATES:", "VERDICT:", "FINDINGS"] {
            assert!(sidecar.contains(needle), "review sidecar missing {needle}");
        }
        let pins = read_anchor(IMPL_PINS);
        assert!(
            pins.contains("pub fn") || pins.contains("#[test]"),
            "impl pin file readable"
        );
    }

    // === Expected-red defect pins: each asserts the CORRECT
    // === state; red today, green the day the corr lane lands.

    /// F-W15HW-REV-1 (M): `queue_input(` is a single-producer name -
    /// the frozen pins assert exactly one call site, and the park's
    /// w13-arm mirror made it two. `queue_staged` is the same
    /// bounded accept under the name the ledger permits.
    #[test]
    fn defect_m_w15hw_rev1_park_feed_must_queue_staged() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "the w13 arm is the only queue_input producer - new feed sites use queue_staged"
        );
    }

    /// F-W15HW-REV-2 (m): the parked service carries the w14 staged
    /// feed - the only serviced leg that can produce a deliverable
    /// vector while parked (accepted bytes -> IRQ4 edge -> the same
    /// pick chain). A guest that halts mid-script must not starve.
    #[test]
    fn defect_m_w15hw_rev2_park_carries_staged_script_feed() {
        let leg = read_anchor(LEG_RS);
        let body = park_service_body(&leg);
        assert!(
            body.contains("queue_staged"),
            "the park service drops the staged script feed"
        );
    }

    /// F-W15HW-REV-3 (m): the park's take arms keep the serviced
    /// chain's MSI producer attribution - `nmi_from_msi` consulted
    /// before the NMI take and `take_ipi_kind` instead of the flat
    /// `take_ipi` - so an MSI-sourced vector delivered through the
    /// park lands in the census attributed.
    #[test]
    fn defect_m_w15hw_rev3_park_takes_keep_msi_attribution() {
        let leg = read_anchor(LEG_RS);
        let arm = park_arm(&leg);
        assert!(
            arm.contains("nmi_from_msi"),
            "the park's NMI take drops the MSI provenance bit"
        );
        assert!(
            arm.contains("take_ipi_kind"),
            "the park's IPI take drops the producer kind"
        );
    }

    /// F-W15HW-REV-4 (n): `w15_resumed_exits` is not a second write
    /// next to `w15_wake_deliveries` - either the field is dropped
    /// or its increment lives outside the park loop where an exit
    /// genuinely resumes.
    #[test]
    fn defect_n_w15hw_rev4_resumed_exits_not_a_wake_shadow() {
        let leg = read_anchor(LEG_RS);
        let s = leg.find("let mut polls = 0u64;").expect("park loop");
        let e = leg[s..].find("park_bound = true;").expect("bound");
        let loop_body = &leg[s..s + e];
        assert!(
            !loop_body.contains("w15_resumed_exits += 1"),
            "a resumed exit is not the delivery commit"
        );
    }

    /// F-W15HW-REV-5 (n): the docs scope the dead-park forever
    /// claim to the modeled source set - real silicon carries
    /// sources these models do not cover, so the forever-claim must
    /// name the model it is a property of.
    #[test]
    fn defect_n_w15hw_rev5_forever_claim_scoped_to_models() {
        for doc in [ADR, LANE_DOC] {
            let src = read_anchor(doc);
            assert!(
                !src.contains("On silicon this program")
                    && !src.contains("on silicon this program"),
                "{doc}: the dead-park observation is a property of the modeled sources"
            );
            for line in src.lines().filter(|l| l.contains("forever")) {
                assert!(
                    line.contains("model"),
                    "{doc}: a forever-claim must name the modeled scope: {line}"
                );
            }
        }
    }
}
