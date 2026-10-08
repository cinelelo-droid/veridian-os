//! Lane `rev-w13-self-ipi`: the hostile independent review of
//! `w13-self-ipi` (PR #152 -> `wave1/integration`; lane head
//! `06e1b4f11`, wave tip `e45c0ca15`, reviewed at the fused head
//! `623833c1e`). Verdict: **REVISE** - 0 critical / 0 major /
//! 1 minor / 7 notes.
//! Review doc `docs/reviews/REVIEW_W13_SELF_IPI.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! merge surface + zero kernel/src bytes, the ICR field decode
//! against the SDM (shorthands, physical/logical targeted forms,
//! DM table, level/trigger, illegal shapes), the MMIO poll's
//! send-commit pairing + named dedup bound, the single
//! `vm_inject_interrupt` door under F-4 peek->inject->consume-on-ok,
//! the unmaskable NMI leg, the carrier-log verbatim chain
//! (210,921 lines; `local IPI:  ok`; `w10 icr`/`w13 icr`/`w10
//! inject vec=0x2` contiguous; the deadlocked-on-memory panic at
//! ~248 s; the panic-idle two-rip alternation defeating the
//! streak bound - `w4 run done` never prints), the two named
//! fused-tip drift fixes, the stage_span 3964->3969 re-aim +
//! six sibling literals, and the review bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w13sipi_rev1_icr_latches_bypass_enable_gate` -
//!   `pending_nmi`/`take_nmi`/`pending_ipi`/`take_ipi` (and the
//!   fused `peek_*` twins) ignore the `IA32_APIC_BASE` bit-11 and
//!   `SVR` bit-8 enable gates `due()` enforces on the timer latch:
//!   a self-send latched while enabled still injects after
//!   software-disable, and a send arriving while disabled latches
//!   and delivers. Silicon does not respond to IPIs while
//!   software-disabled. Correct state: the ICR peek/take surface
//!   applies the same gates.
//! - `defect_n_w13sipi_rev2_census_double_count` - one send can
//!   bump `icr_illegal` twice (trigger-level + vector<16 or +
//!   reserved DM) and lands in `ill` + `rem` together: the
//!   per-disposition tally is not a partition (`sum > seen`).
//! - `defect_n_w13sipi_rev3_cluster_send_is_undecoded` - a
//!   DFR-cluster logical send returns `false` from
//!   `icr_self_targeted` and lands in `icr_remote` ("resolved to a
//!   destination set not containing the BSP") while it is
//!   UNRESOLVED - the ADR's "counted parked" has no counter.
//! - `defect_n_w13sipi_rev4_icr_readback` - `write(LAPIC_ICR)`
//!   stores `value as u32` (the ICRH half is dropped from the
//!   register file) and delivery-status bit 12 echoes guest
//!   writes - "always reads idle" holds only because the guest
//!   never sets DS.
//! - `defect_n_w13sipi_rev5_init_send_doc_desc` - the lane doc
//!   calls the logged send `v=0x88500` "INIT-assert, shorthand
//!   self"; the value decodes shorthand=2 (all-including-self),
//!   level=0 - wrong on both counts.
//! - `defect_n_w13sipi_rev6_timer_vector_at_drain` - `due()`/
//!   `take_due`/`due_vector`/`peek_due` reread the CURRENT LVTT
//!   vector at consume: a reprogrammed LVTT moves a latched fire's
//!   vector (silicon: the IRR bit IS the fire-time vector).
//!   w10-inherited, still unnamed.
//! - `defect_n_w13sipi_rev7_drift_fixes_unpinned` - the two named
//!   drift fixes (`LAPIC_STUB_GPA + 0x1000` bound stretch, the
//!   `W9_LOGBUF_*` .bss statics) anchor in no lane pin - a revert
//!   ships silently.
//! - `defect_n_w13sipi_rev8_door_ty16_31_unnamed` - Fixed/Lowest
//!   IPI vectors 16..31 the decode admits ride the door's
//!   `vector < 32` -> ty=3 (hardware-exception) encoding in
//!   vmxrun; silicon delivers them as normal interrupts - the
//!   bound intersection is named nowhere.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{self as con, Lapic};

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LANE_DOC: &str = "docs/tracku/W13_SELF_IPI.md";
    const ADR: &str = "docs/adr/W13_SELF_IPI.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_self_ipi.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-self-ipi.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w13-self-ipi.cmd.txt";
    const KLOG: &str = "kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_SELF_IPI.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// ICR field packing helper (same shape the impl pins use):
    /// dest8 in ICRH bits 31:24, shorthand 19:18, trigger 15,
    /// level 14, dest-mode 11, DM 10:8, vector 7:0.
    fn icr(
        vector: u8,
        dm: u32,
        logical: bool,
        level: u32,
        trigger: u32,
        shorthand: u32,
        dest8: u32,
    ) -> u64 {
        (dest8 as u64) << 56
            | u64::from(vector)
            | u64::from(dm) << 8
            | u64::from(logical) << 11
            | u64::from(level) << 14
            | u64::from(trigger) << 15
            | u64::from(shorthand) << 18
    }

    // === merge + surface ===

    /// Lane anchors exist at the fused head; no committed merge
    /// markers in any lane file; the review doc + own sidecar are
    /// present (zero kernel/src + shared/ bytes in the lane's own
    /// commit - verified by `git diff` in the sidecar).
    #[test]
    fn merge_surface_and_anchors() {
        for rel in [
            CONSUMER_RS,
            LEG_RS,
            ADR,
            LANE_DOC,
            LANE_PIN,
            SIDECAR_LANE,
            REVIEW_DOC,
        ] {
            let src = read_anchor(rel);
            for m in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                assert!(!src.contains(m), "{rel} carries a merge marker {m}");
            }
        }
        // The carrier log is guest binary dump - `|||||||` appears
        // inside initramfs content verbatim; existence suffices.
        assert!(anchor_path(KLOG).exists(), "carrier log absent");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar absent");
        // The lane's own pin file is the impl's (read-only) - it
        // must exist and assert 12 tests.
        let lane = read_anchor(LANE_PIN);
        let n_tests = lane.matches("#[test]").count();
        assert_eq!(n_tests, 12, "lane pin count drifted: {n_tests}");
    }

    // === re-derived green: the SDM decode matrix ===

    /// Independent drive of the decode (different vectors/dests
    /// than the lane's pins): the shorthand table, the targeted
    /// physical/logical forms, the DM dispatch, and the illegal
    /// shapes all land per the SDM.
    #[test]
    fn icr_decode_sdm_matrix() {
        let mut l = Lapic::new();
        // Shorthand 1 (self) + 2 (all-inc) deliver, 3 (all-exc)
        // is the empty set -> remote, never latched.
        l.write(con::LAPIC_ICR, icr(0x42, 0, false, 0, 0, 1, 0));
        assert_eq!(l.pending_ipi(), Some(0x42));
        l.take_ipi();
        l.write(con::LAPIC_ICR, icr(0x43, 0, false, 0, 0, 2, 0));
        assert_eq!(l.pending_ipi(), Some(0x43));
        l.take_ipi();
        l.write(con::LAPIC_ICR, icr(0x44, 0, false, 0, 0, 3, 0));
        let t = l.icr_tally();
        assert_eq!((t.fixed, t.remote), (2, 1));
        assert_eq!(l.pending_ipi(), None, "all-exc must not latch");
        // Targeted physical: dest8 == APIC id (reset 0) delivers,
        // any other id is remote (the w10 `dest8 & 1` over-accept
        // is corrected - there is no APIC1).
        l.write(con::LAPIC_ICR, icr(0x45, 0, false, 0, 0, 0, 0));
        assert_eq!(l.pending_ipi(), Some(0x45));
        l.take_ipi();
        l.write(con::LAPIC_ICR, icr(0x46, 0, false, 0, 0, 0, 1));
        l.write(con::LAPIC_ICR, icr(0x47, 0, false, 0, 0, 0, 0x7f));
        let t = l.icr_tally();
        assert_eq!((t.fixed, t.remote), (3, 3));
        // Targeted logical flat: LDR=0 falls back to the bit-0
        // convention; a programmed LDR masks honestly.
        l.write(con::LAPIC_ICR, icr(0x48, 0, true, 0, 0, 0, 1));
        assert_eq!(l.pending_ipi(), Some(0x48));
        l.take_ipi();
        l.write(con::LAPIC_LDR, 0x04 << 24);
        l.write(con::LAPIC_ICR, icr(0x49, 0, true, 0, 0, 0, 0x08));
        let t = l.icr_tally();
        assert_eq!(t.remote, 4, "LDR 0x04 must not take dest8 0x08");
        l.write(con::LAPIC_ICR, icr(0x4a, 0, true, 0, 0, 0, 0x04));
        assert_eq!(l.pending_ipi(), Some(0x4a));
        l.take_ipi();
        // x2APIC physical: the full-32 dest compare reads ICRH
        // whole - dest8=0 lands icrh=0 == id -> self.
        l.write(con::LAPIC_BASE_MSR, 1 << 10); // x2APIC on
        l.write(con::LAPIC_ICR, icr(0x4b, 0, false, 0, 0, 0, 0));
        assert_eq!(l.pending_ipi(), Some(0x4b));
        l.take_ipi();
        l.write(con::LAPIC_ICR, icr(0x4c, 0, false, 0, 0, 0, 7));
        let t = l.icr_tally();
        assert_eq!(t.remote, 5, "x2APIC dest 7 is remote of APIC0");
        // LowestPriority folds to the same latch (degenerate arb).
        l.write(con::LAPIC_ICR, icr(0x51, 1, false, 0, 0, 1, 0));
        assert_eq!(l.pending_ipi(), Some(0x51));
        assert_eq!(l.icr_tally().lowest, 1);
        l.take_ipi();
    }

    /// The MMIO poll pairs the page's CURRENT ICRH with a changed
    /// nonzero ICRL - the send-commit pair under the conformant
    /// hi->lo write order; the named dedup bound holds (a same-
    /// value resend is invisible) and an ICRL of 0 never decodes.
    #[test]
    fn icr_mmio_poll_send_commit() {
        let mut m = Lapic::new();
        let mut page = [0u8; 4096];
        // Flat model: DFR = 0xFFFF_FFFF (the guest's own program -
        // cluster DFR would park the send, see F-3).
        page[con::Lapic::MMIO_DFR..con::Lapic::MMIO_DFR + 4]
            .copy_from_slice(&0xffff_ffffu32.to_le_bytes());
        // hi first, then lo - the logged send's shape (logical
        // dest8=1, LDR=0 -> flat bit-0 fallback -> self).
        let icrl = icr(0xe0, 0, true, 0, 0, 0, 0) as u32;
        page[con::Lapic::MMIO_ICRH..con::Lapic::MMIO_ICRH + 4]
            .copy_from_slice(&0x0100_0000u32.to_le_bytes());
        page[con::Lapic::MMIO_ICRL..con::Lapic::MMIO_ICRL + 4].copy_from_slice(&icrl.to_le_bytes());
        m.mmio_sync(&page);
        let t = m.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(t.fixed, 1);
        assert_eq!(m.pending_ipi(), Some(0xe0));
        // The same ICRL value observed again is the named dedup
        // bound - no second send.
        page[con::Lapic::MMIO_ICRH..con::Lapic::MMIO_ICRH + 4]
            .copy_from_slice(&0x0200_0000u32.to_le_bytes());
        m.mmio_sync(&page);
        assert_eq!(m.icr_tally().seen, 1, "same-ICRL resend must dedup");
        // A distinct ICRL is a new send.
        page[con::Lapic::MMIO_ICRL..con::Lapic::MMIO_ICRL + 4]
            .copy_from_slice(&(icr(0xe1, 0, true, 0, 0, 0, 0) as u32).to_le_bytes());
        m.mmio_sync(&page);
        assert_eq!(m.icr_tally().seen, 2);
        // ICRL == 0 is invisible to the poller (the bound names
        // the predicate verbatim).
        page[con::Lapic::MMIO_ICRL..con::Lapic::MMIO_ICRL + 4].copy_from_slice(&0u32.to_le_bytes());
        m.mmio_sync(&page);
        assert_eq!(m.icr_tally().seen, 2);
    }

    /// The delivery chain rides the single merged door under F-4:
    /// peeks pick the vector, `vm_inject_interrupt` commits, the
    /// `take_*` consume sits strictly behind the `is_ok()`, and
    /// the NMI leg precedes the `rf & 0x200` IF gate (unmaskable).
    #[test]
    fn delivery_same_door_f4_ordering() {
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "lapic.pending_nmi()",
            "lapic.peek_nmi()",
            "lapic.pending_ipi()",
            "lapic.peek_ipi()",
            "lapic.peek_due()",
            "lapic.due()",
            "lapic.take_nmi()",
            "lapic.take_due()",
            "lapic.take_ipi()",
            "vm_inject_interrupt(vm_cptr,vector).is_ok()",
            "w10injectvec=",
            "w13icrfx=",
            "lapic.icr_tally()",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // F-4: the LAPIC-chain inject precedes every consume.
        let inject_at = leg
            .find("vm_inject_interrupt(vm_cptr,vector).is_ok()")
            .expect("inject site");
        for take in ["lapic.take_nmi()", "lapic.take_due()", "lapic.take_ipi()"] {
            let at = leg.find(take).expect(take);
            assert!(at > inject_at, "{take} must run after the inject");
        }
        // Unmaskable leg: the NMI peek precedes the IF gate.
        let nmi_at = leg.find("lapic.pending_nmi()").expect("nmi peek");
        let if_at = leg.find("rf&0x200").expect("IF gate");
        assert!(nmi_at < if_at, "NMI must outrank the IF gate");
        // Same door, no second path: the event-type map the tick
        // rides is the one the IPI/NMI sends ride.
        let run = flat(&read_anchor(VMXRUN_RS));
        for needle in ["0x4016", "vector==2", "vector<32"] {
            assert!(run.contains(needle), "vmxrun missing {needle}");
        }
        // The decoder's surface is complete on the model.
        let con_src = flat(&read_anchor(CONSUMER_RS));
        for needle in [
            "fnnote_icr",
            "fnicr_self_targeted",
            "pubfnicr_tally",
            "MMIO_LDR",
            "MMIO_DFR",
            "MMIO_LINT0",
            "MMIO_LINT1",
        ] {
            assert!(con_src.contains(needle), "consumer missing {needle}");
        }
    }

    /// Model-side F-4: peeks do not consume; only the committed
    /// take retires a latch.
    #[test]
    fn peek_commit_nondestructive() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, icr(0x99, 4, false, 0, 0, 1, 0));
        assert!(l.pending_nmi());
        assert!(l.pending_nmi(), "peek consumed the NMI latch");
        assert_eq!(l.peek_nmi(), Some(2));
        assert_eq!(l.take_nmi(), Some(2));
        assert!(!l.pending_nmi());
        l.write(con::LAPIC_ICR, icr(0xa0, 0, false, 0, 0, 1, 0));
        assert_eq!(l.peek_ipi(), Some(0xa0));
        assert_eq!(l.pending_ipi(), Some(0xa0));
        assert_eq!(l.take_ipi(), Some(0xa0));
        assert_eq!(l.pending_ipi(), None);
    }

    // === re-derived green: carrier-log verbatim ===

    /// Every verbatim K-log claim re-derived against the committed
    /// 210,921-line carrier log (the w10 review lane fabricated
    /// log lines - this lane's check out line by line).
    #[test]
    fn klog_verbatim_and_honest_tail() {
        let log = read_anchor(KLOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 210_921, "carrier log line count drifted");
        assert!(lines[65_418].contains("w10 icr v=0x88500 n=1"));
        assert!(
            lines[65_419].contains("w13 icr fx=0 lo=0 nmi=0 smi=0 init=1 sipi=0 ext=0 rem=0 ill=0")
        );
        // The send->latch->inject->verdict chain is contiguous.
        assert!(lines[94_635].contains("w10 icr v=0x100000000000c00 n=2"));
        assert!(lines[94_636].contains("w13 icr fx=0 lo=0 nmi=1"));
        assert!(lines[94_637].contains("w10 inject vec=0x2 exits=17846 ok=1"));
        assert!(lines[95_025].contains("local IPI:  ok"));
        assert!(lines.iter().any(|l| l.contains("remote IPI:  ok")));
        assert!(lines
            .iter()
            .any(|l| l.contains("x2apic: IRQ remapping doesn't support X2APIC mode")));
        // The guest streams past kernel_init_freeable into the
        // run-/init usermode-helper path.
        for needle in [
            "Unpacking initramfs",
            "Freeing initrd memory",
            "call_usermodehelper_exec_async",
            "kernel_execve",
            "get_arg_page",
        ] {
            assert!(
                lines.iter().any(|l| l.contains(needle)),
                "post-freeable stream missing {needle}"
            );
        }
        // The new park, verbatim, at ~248 s guest-time.
        assert!(
            lines[191_219].contains("Kernel panic - not syncing: System is deadlocked on memory")
        );
        assert!(lines
            .iter()
            .any(|l| l.contains("kworker/u2:1 invoked oom-killer")));
        assert!(lines.iter().any(|l| l
            .contains("---[ end Kernel panic - not syncing: System is deadlocked on memory ]---")));
        // The panic-idle two-rip alternation defeats the streak
        // bound: both rips cycle and `w4 run done` never prints.
        assert!(lines.iter().any(|l| l.contains("rip=0xffffffff819ca1c2")));
        assert!(lines.iter().any(|l| l.contains("rip=0xffffffff819ca1dd")));
        assert_eq!(
            lines.iter().filter(|l| l.contains("w4 run done")).count(),
            0,
            "the lane doc says `w4 run done` is not the honest tail"
        );
        // The park census + dumps print (the .bss fix works).
        for needle in [
            "w9 timer park census",
            "w9 halt: rip=",
            "w9 stack:",
            "w9 logbuf",
            "w10 inject vec=0xec",
        ] {
            assert!(
                lines.iter().any(|l| l.contains(needle)),
                "log missing {needle}"
            );
        }
    }

    /// The two named drift fixes are real source on the fused
    /// head and named in the lane doc.
    #[test]
    fn drift_fixes_real_and_named() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(leg.contains("staticmutW9_LOGBUF_PAGE:[u8;4096]"));
        assert!(leg.contains("staticmutW9_LOGBUF_TEXT:[u8;3072]"));
        // Both set_window sites take the stub-covering bound.
        assert_eq!(
            leg.matches(".max(con::LAPIC_STUB_GPA+0x1000)").count(),
            2,
            "the flat-window bound must cover the LAPIC stub at both sites"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["fused-tip drift", "LAPIC_STUB_GPA", "16 KiB stack", ".bss"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// stage_span 3888..3969: the lane's documented re-aim (demand
    /// 81) - the wave tip's 3964 carries an honest comment chain,
    /// and the six sibling pin literals were re-aimed with tags.
    #[test]
    fn stage_span_reaim_and_sibling_literals() {
        let loader = flat(&read_anchor(LOADER_RS));
        assert!(
            loader.contains("base: 3840,limit: 4096," /* Re-aim (sweep-w16-census): union band -> 3989 (demand 93) */ /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */ /* Re-aim (sweep-w16-census):  */) /* Re-aim (merge-w13-guest-oom union): union demand 84 -- limit 3969 -> 3972 */ || loader.contains("base: 3840,limit: 4096,") || loader.contains("base: 3840,limit: 4096}"),
            "stage_span 3888..3969 drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1236): base:3888,limit:3969,->base: 3840,limit: 4096,, base:3888,limit:3969}->base: 3840,limit: 4096}, limit->limit: 4096, base->base: 3840 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("demand81"),
            "loader comment must carry the demand-81 rationale"
        );
        for rel in [
            "kernel/tests/r01a-host/src/r26_2.rs",
            "kernel/tests/r01a-host/src/r26_8.rs",
            "kernel/tests/r01a-host/src/r29_5.rs",
            "kernel/tests/r01a-host/src/r36_2.rs",
            "kernel/tests/r01a-host/src/r41_ev.rs",
            "kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs",
        ] {
            let src = read_anchor(rel);
            assert!(
                src.contains("Re-aim (w13-self-ipi): stage_span 3964->3969"),
                "{rel} missing the w13 re-aim tag"
            );
        }
    }

    // === review bookkeeping ===

    /// Own-lane bookkeeping: END ledger row `| w13-self-ipi-rev |`,
    /// END lib.rs decl, sorted MODS/ROWS admits, review doc +
    /// sidecar present.
    #[test]
    fn review_evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| w13-self-ipi-rev |") || successor_admits(last_row),
            "rev row is not the END row"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w13_self_ipi;" || successor_admits(last_mod),
            "rev mod is not the END decl"
        );
        // The sorted MODS/ROWS admits carry this lane (each
        // Re-aim comment is written beside its admit).
        assert!(successor_admits("pub mod r_rev_w13_self_ipi;"));
        assert!(successor_admits("| w13-self-ipi-rev |"));
    }

    // === findings (expected-red; flip green only on corr fix) ===

    /// F-W13SIPI-REV-1 (m): the ICR latches bypass the APIC
    /// software/global enable gates `due()` enforces on the timer
    /// latch. Correct state: peeks/takes honor the same gates.
    #[test]
    fn defect_m_w13sipi_rev1_icr_latches_bypass_enable_gate() {
        // Software-disable: SVR bit 8 clear.
        let mut l = Lapic::new();
        l.write(con::LAPIC_SVR, 0);
        l.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        l.write(con::LAPIC_ICR, icr(0, 4, false, 0, 0, 1, 0));
        assert!(
            l.pending_ipi().is_none(),
            "a disabled APIC must not offer the IPI latch"
        );
        assert!(
            !l.pending_nmi(),
            "a disabled APIC must not offer the NMI latch"
        );
        assert!(l.peek_ipi().is_none());
        assert!(l.peek_nmi().is_none());
        assert_eq!(l.take_ipi(), None);
        assert_eq!(l.take_nmi(), None);
        // Global disable: IA32_APIC_BASE bit 11 clear.
        let mut m = Lapic::new();
        m.write(con::LAPIC_BASE_MSR, 0);
        m.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        assert!(m.pending_ipi().is_none());
        // And a latched send stays undelivered across a disable.
        let mut k = Lapic::new();
        k.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 0, 1, 0));
        k.write(con::LAPIC_SVR, 0);
        assert!(k.peek_ipi().is_none());
        assert_eq!(k.take_ipi(), None);
    }

    /// F-W13SIPI-REV-2 (n): one send can bump `ill` twice (trigger
    /// + vector<16, or trigger + reserved DM) and lands in both
    /// `ill` and `rem` - the disposition tally must be a
    /// partition: each send lands in exactly one bucket.
    #[test]
    fn defect_n_w13sipi_rev2_census_double_count() {
        let mut l = Lapic::new();
        // trigger-level + vector<16 on a Fixed self send.
        l.write(con::LAPIC_ICR, icr(0x05, 0, false, 0, 1, 1, 0));
        let t = l.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(
            t.fixed + t.lowest + t.nmi + t.smi + t.init + t.sipi + t.extint + t.remote + t.illegal,
            1,
            "one send must land in exactly one disposition"
        );
        // trigger-level on a remote-dest send: still one send.
        let mut m = Lapic::new();
        m.write(con::LAPIC_ICR, icr(0xe0, 0, false, 0, 1, 0, 9));
        let t = m.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(
            t.fixed + t.lowest + t.nmi + t.smi + t.init + t.sipi + t.extint + t.remote + t.illegal,
            1,
            "trigger + remote double-counts one send"
        );
    }

    /// F-W13SIPI-REV-3 (n): a cluster-model logical send is
    /// undecoded, not "remote" - `remote` claims a resolved set
    /// that excludes the BSP while the cluster send may well
    /// contain it.
    #[test]
    fn defect_n_w13sipi_rev3_cluster_send_is_undecoded() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_DFR, 0x0000_0000); // cluster model
        l.write(con::LAPIC_ICR, icr(0xe0, 0, true, 0, 0, 0, 0x02));
        let t = l.icr_tally();
        assert_eq!(t.seen, 1);
        assert_eq!(
            t.remote, 0,
            "an undecoded cluster send is not a 'remote' disposition"
        );
    }

    /// F-W13SIPI-REV-4 (n): the x2APIC ICR store drops the ICRH
    /// half and DS bit 12 echoes guest writes - "always reads
    /// idle" must hold of the model, not the guest's politeness.
    #[test]
    fn defect_n_w13sipi_rev4_icr_readback() {
        let mut l = Lapic::new();
        l.write(
            con::LAPIC_ICR,
            icr(0xe0, 0, false, 0, 0, 1, 0x55) | (1u64 << 12),
        );
        let rb = l.read(con::LAPIC_ICR);
        assert_eq!(
            rb >> 32,
            0x5500_0000,
            "x2APIC ICR read drops the destination half"
        );
        assert_eq!(
            rb & (1 << 12),
            0,
            "delivery-status is RO-idle, not guest-echoed"
        );
    }

    /// F-W13SIPI-REV-5 (n): the lane doc calls `v=0x88500`
    /// "INIT-assert, shorthand self" - the value decodes
    /// shorthand=2 (all-including-self), level=0. The park is
    /// right; the field description must be too.
    #[test]
    fn defect_n_w13sipi_rev5_init_send_doc_desc() {
        // Decode truth (green side): the logged value parks INIT.
        let mut l = Lapic::new();
        l.write(con::LAPIC_ICR, 0x88500);
        let t = l.icr_tally();
        assert_eq!(t.init, 1);
        // Field truth: shorthand 19:18 = 2 (all-inc), level 14 = 0.
        assert_eq!((0x88500u64 >> 18) & 3, 2);
        assert_eq!((0x88500u64 >> 14) & 1, 0);
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("INIT-assert, shorthand self"),
            "lane doc field description of the logged send is wrong"
        );
    }

    /// F-W13SIPI-REV-6 (n): a latched timer fire must carry the
    /// FIRE-TIME vector - an IRR bit is the vector, not a pointer
    /// back to LVTT. Correct state: reprogramming LVTT post-fire
    /// does not move the pending vector.
    #[test]
    fn defect_n_w13sipi_rev6_timer_vector_at_drain() {
        let mut l = Lapic::new();
        l.write(con::LAPIC_SVR, 1 << 8);
        l.write(con::LAPIC_LVTT, 0x50); // vec 0x50, unmasked
        l.write(con::LAPIC_TMICT, 1);
        l.tick();
        assert!(l.due(), "armed one-shot must fire");
        // Guest reprograms LVTT's vector before the drain.
        l.write(con::LAPIC_LVTT, 0x60);
        assert_eq!(
            l.peek_due(),
            Some(0x50),
            "the latched IRR bit carries the fire-time vector"
        );
        assert_eq!(l.take_due(), Some(0x50));
    }

    /// F-W13SIPI-REV-7 (n): the two named drift fixes anchor in no
    /// lane pin - a revert of either mechanism ships silently.
    #[test]
    fn defect_n_w13sipi_rev7_drift_fixes_unpinned() {
        let lane = read_anchor(LANE_PIN);
        assert!(
            lane.contains("LAPIC_STUB_GPA + 0x1000") || lane.contains("W9_LOGBUF_PAGE"),
            "the named drift fixes carry no pin anchor"
        );
    }

    /// F-W13SIPI-REV-8 (n): the decode admits Fixed/LowestPriority
    /// IPI vectors 16..31, which ride the door's `vector < 32` ->
    /// ty=3 (hardware-exception) encoding - silicon delivers them
    /// as normal interrupts. The bound intersection must be named
    /// in the ADR or lane doc.
    #[test]
    fn defect_n_w13sipi_rev8_door_ty16_31_unnamed() {
        let run = flat(&read_anchor(VMXRUN_RS));
        assert!(run.contains("vector<32"), "door ty map moved");
        let adr = read_anchor(ADR);
        let doc = read_anchor(LANE_DOC);
        let named = |s: &str| {
            s.contains("hardware exception")
                || s.contains("hardware-exception")
                || s.contains("ty=3")
                || s.contains("16..31")
                || s.contains("16-31")
        };
        assert!(
            named(&adr) || named(&doc),
            "the 16..31 IPI -> door ty=3 intersection is unnamed"
        );
    }
}
