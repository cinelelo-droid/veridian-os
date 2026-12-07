//! rev-w10-guest-tick — hostile-review pins for lane
//! `w10-guest-tick` (PR #143, lane head `fb9641045`, carrying
//! `wave1/integration` @`a7ca99ea6` via merge `a74a63a72` —
//! `git merge-base --is-ancestor` re-derived, not trusted).
//! Verified legs are GREEN at this head; the `defect_*_w10gt_rev*`
//! pins are expected-red — each asserts the FIXED shape so it
//! flips green when a corr lane lands the fix in the tree (zero
//! edits to this file downstream).
//!
//! Findings (docs/reviews/REVIEW_W10_GUEST_TICK.md — verdict
//! REVISE, 0c/0M/7m/4n):
//!
//! - F-W10GT-REV-1 (m): lane-doc §Evidence claims "136k+ lines of
//!   `w10 inject vec=0xec` timer delivery" — the canonical log
//!   holds exactly 7 such lines (all ok=1, exits 15,248..29,717).
//! - F-W10GT-REV-2 (m): "the send is recorded" — zero `w10 icr`
//!   census lines exist in v18; v18's build predates the committed
//!   tree (ADR's own "the v19+ fix (v18 predates it)"; sidecar's
//!   "Byte-identical lane code" is self-contradictory). The ICR
//!   arm has zero run evidence at the committed code.
//! - F-W10GT-REV-3 (m): reflected exceptions drop the error code —
//!   vmxrun `intr_info` never sets bit 11, 0x4018 never written,
//!   `staged_inject`/`pending_vector` carry `Option<u8>` only, and
//!   the leg truncates `p0 & 0xFF` (the kernel DOES pack the exit
//!   error code into p0's upper bits — vm.rs:478).
//! - F-W10GT-REV-4 (m): `pit2.take_irq0()` consumed before the
//!   `rf & 0x200` gate — an IF=0 exit silently drops a latched ch0
//!   edge; same shape for `take_due`/`take_ipi`/`take_nmi` consumed
//!   before inject-ok is known.
//! - F-W10GT-REV-5 (m): `PIT2_TICKS_PER_EXIT = 11` debits ~9µs per
//!   ~10ms exit (~1,000x starved) — the "guest-armed ch0" leg is
//!   dead in practice and the w9 cadence stays the IRQ0 driver,
//!   contradicting ADR §3's "cadence retired/removed".
//! - F-W10GT-REV-6 (m): periodic TMCCT wrap `tmict - (elapse -
//!   tmcct)` underflows u64 when `elapse > tmict` (divisor-1 /
//!   small-program LAPIC timers) — debug panics, release wraps to
//!   ~1.8e19 and the periodic timer never goes due again.
//! - F-W10GT-REV-7 (m): sorted-admits convention violated — both
//!   `"r_w10_guest_tick"` and `"| w10-guest-tick |"` appended at
//!   end-of-w-block instead of between the w10-ddenv and w11-hpet
//!   entries (F-W11VB-REV-4 class).
//! - F-W10GT-REV-8..11 (n): sel==1 misroutes to the ch2 slot;
//!   armed-before-count produces a phantom terminal on tick 1;
//!   modes 6/7 not aliased to 2/3 (and access==0 count-latch is a
//!   bare return); `due()` ignores APIC_BASE bit 11.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{
        guest_tsc, Lapic, Pit2, LAPIC_BASE_MSR, LAPIC_DCR, LAPIC_ICR, LAPIC_LVTT,
        LAPIC_SVR, LAPIC_TMICT, LAPIC_TSCD_MSR, PIT2_TICKS_PER_EXIT,
    };

    const LOG: &str = "kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log";
    const LANE_DOC: &str = "docs/tracku/W10_GUEST_TICK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w10-guest-tick.cmd.txt";
    const ADR: &str = "docs/adr/W10_GUEST_TICK.md";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W10_GUEST_TICK.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w10-guest-tick.cmd.txt";

    // -- Verified legs (green at this head) ----------------------

    /// The serial evidence is a single ordered chain, re-walked at
    /// the impl head — including the honest `local IPI:TIMEOUT`, the
    /// halt census, and the run's own done record.
    #[test]
    fn rev_log_serial_chain_and_park_verbatim() {
        let log = read_anchor(LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "Linux version 6.6.14-0-virt",
            "printk: console [ttyS0] enabled",
            "x2apic: IRQ remapping doesn't support X2APIC mode",
            "Calibrating delay loop (skipped)",
            "remote IPI:  ok",
            "local IPI:TIMEOUT",
            "kernel_init_freeable+0x1c2/0x5d0",
            "Freeing unused kernel image (initmem) memory: 2636K",
            "w9 halt: rip=0xffffffff819d2a1f",
            "w9 halt loop bound: 48 consecutive halt-class exits",
            "w4 run done: exits=29764 guest_bytes=13885 \
             unsupported_msrs=3",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        for absent in ["Attempted to kill init", "Run /init", "[FAIL]"] {
            assert!(!log.contains(absent), "forbidden line present: {absent}");
        }
    }

    /// The canonical delivery census, pinned honestly forever: the
    /// log carries exactly SEVEN `w10 inject` lines, every one
    /// `vec=0xec ok=1`, at exits 15,248..29,717 — and zero `w10
    /// icr`/`w10 lapic`/`w10 pit`/`w10 pic` census lines (v18's
    /// build predates the committed instrumentation). This is the
    /// datum F-1/F-2's doc re-aims must stay consistent with.
    #[test]
    fn rev_inject_census_exactly_seven() {
        let log = read_anchor(LOG);
        let injects: Vec<&str> = log.lines().filter(|l| l.contains("w10 inject")).collect();
        assert_eq!(injects.len(), 7, "w10 inject line census drifted");
        let mut last_exit = 0u64;
        for line in &injects {
            assert!(line.contains("vec=0xec"), "non-LAPIC-timer inject: {line}");
            assert!(line.contains("ok=1"), "failed inject: {line}");
            let exits = line
                .split("exits=")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| s.parse::<u64>().ok())
                .expect("exits field");
            assert!(exits > last_exit, "inject exits not increasing");
            last_exit = exits;
        }
        for absent in ["w10 icr", "w10 lapic", "w10 pit", "w10 pic"] {
            assert!(
                !log.contains(absent),
                "v18 carries post-commit instrumentation: {absent}"
            );
        }
    }

    /// The kernel/src recount re-derived live at the impl head:
    /// 248 files / 160,146 LoC / 638 unsafe / 141 asm — the lane's
    /// `160_188` census arm is true (160_153 + vmxrun +17).
    #[test]
    fn rev_kernel_census_rederived() {
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut unsafe_n = 0usize;
        let mut asm_n = 0usize;
        let dir = repo_root().join("kernel/src");
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("readdir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |n: &[u8]| line.windows(n.len()).any(|w| w == n);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES, /* heal (integrator, w25-fsync-dir union tip): kernel/src files 248 -> 250 */
                crate::pins::KERNEL_SRC_LOC, /* heal (integrator, w25-iommu2-fixes union tip): kernel/src LoC 165_085 -> 165_086 (+1 net line: intel_vtd.rs map_domain_page perms.read fix + F-20 comment retraction) */ /* heal (integrator, w25-handle-at union tip): kernel/src LoC 165_023 -> 165_085 (+62 net lines: irq-kick-wedge fix -- VmExit::HaltResident + delivery_staged gates + post-run transform in vm.rs) */ /* heal (integrator, w25-irq-delivery-fixes union tip): kernel/src LoC 164_832 -> 165_023 (+191 net lines: inject_dest/pending_dest + VmExit::Eoi + EOI bridge) */ /* heal (integrator, w25-tmr6-fixes union tip): kernel/src LoC 164_829 -> 164_832 (+3 net lines: TMICT deadline-mode guard) */ /* heal (integrator, w25-fsync-dir union tip): kernel/src LoC 161_421 -> 164_829 */ /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                crate::pins::KERNEL_SRC_UNSAFE, /* heal (integrator, w25-handle-at union tip): kernel/src unsafe 730 -> 733 (+3: kick-wedge delivery_staged unsafe reads) */ /* heal (integrator, w25-irq-delivery-fixes union tip): kernel/src unsafe 721 -> 730 (+9: irq delivery fix sites) */ /* heal (integrator, w25-fsync-dir union tip): kernel/src unsafe 645 -> 721 */ /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                crate::pins::KERNEL_SRC_ASM /* heal (integrator, w25-fsync-dir union tip): kernel/src asm 141 -> 144 */
            ),
            "kernel/src census drifted"
        );
    }

    /// The LAPIC model's working legs, re-driven host-side:
    /// SVR-bit8 gates delivery, TMICT arm + DCR debit + periodic
    /// reload fire `due()`, TSCD MSR (re-aimed w24) stores the
    /// absolute deadline verbatim and fires only when the guest's
    /// real TSC crosses it (a far-future arm never fires early),
    /// `note_icr` decodes self/all-inc/targeted-dest8-bit0
    /// and refuses all-but-self. These all pass — the defects are
    /// elsewhere.
    #[test]
    fn rev_lapic_model_verified_legs() {
        let mut apic = Lapic::new();
        // Software enable off (SVR bit8 clear): a fired timer stays
        // parked.
        apic.write(LAPIC_LVTT, 0xec); // one-shot, vec 0xec
        apic.write(LAPIC_TMICT, 10_000);
        for _ in 0..3 {
            apic.tick();
        }
        assert!(!apic.due(), "due without SVR bit8");
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        assert!(apic.due(), "armed+SVR-on should be due");
        assert_eq!(apic.take_due(), Some(0xec));
        assert!(!apic.due(), "take_due consumed");
        // TSCD (re-aimed w24): a far-future arm must NOT fire on
        // the next tick -- the w10 anchor fired every arm ~1 exit
        // early and that was the guest's whole freeze. An
        // already-past arm fires once.
        let mut apic2 = Lapic::new();
        apic2.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic2.write(LAPIC_LVTT, (0b10 << 17) | 0xec); // TSCD mode
        apic2.write(LAPIC_TSCD_MSR, guest_tsc() + 1_000_000_000_000);
        for _ in 0..16 {
            apic2.tick();
        }
        assert!(!apic2.due(), "TSCD fired before the real expiry");
        assert_eq!(apic2.tsc_fires(), 0);
        apic2.write(LAPIC_TSCD_MSR, guest_tsc() - 1); // already past
        apic2.tick();
        assert!(apic2.due(), "TSCD past deadline did not fire");
        assert_eq!(apic2.take_due(), Some(0xec));
        assert!(!apic2.due(), "TSCD fire did not latch once");
        // note_icr via the ICR MSR: self-NMI shorthand (DM=4,
        // shorthand=1).
        let mut apic3 = Lapic::new();
        apic3.write(LAPIC_ICR, (4 << 8) | (1 << 18));
        assert_eq!(apic3.take_nmi(), Some(2), "self-NMI shorthand");
        // All-but-self never reaches the BSP.
        apic3.write(LAPIC_ICR, (4 << 8) | (3 << 18));
        assert_eq!(apic3.take_nmi(), None, "all-but-self delivered");
        // Targeted flat-logical dest bit0 set → fixed IPI staged.
        apic3.write(LAPIC_ICR, (0 << 8) | 0x40 | (1 << 11) | (1u64 << 56)); /* Re-aim (merge-w13-guest-oom union): corr-w13-self-ipi exact-match dest decode -- the targeted send carries icrl bit11 (flat-logical) honestly */
        assert_eq!(apic3.take_ipi(), Some(0x40), "targeted IPI vector");
    }

    /// The Pit2 model's working legs at real counts: periodic ch0
    /// latches irq0 on terminal count and wraps at the reload latch;
    /// port-B bit5 tracks ch2 OUT.
    #[test]
    fn rev_pit2_model_verified_legs() {
        let mut pit = Pit2::new();
        // ch0, lobyte/hibyte, mode 2 (periodic), reload 30.
        pit.write_mode(0x34);
        pit.write_data(0, 30);
        pit.write_data(0, 0);
        assert!(!pit.irq0_due());
        // count 30, debit 11/exit -> wraps on exit 3.
        pit.tick();
        pit.tick();
        assert!(!pit.irq0_due(), "early terminal count");
        pit.tick();
        assert!(pit.irq0_due(), "periodic ch0 never latched");
        pit.take_irq0();
        assert!(!pit.irq0_due());
        // ch2 gate+oneshot drives port-B bit5.
        let mut pit2 = Pit2::new();
        pit2.write_mode(0xB0); // sel=2 -> ch[1], lobyte/hibyte, mode 0
        pit2.write_gate(1);
        pit2.write_data(1, 30);
        pit2.write_data(1, 0);
        pit2.tick();
        pit2.tick();
        assert_eq!(pit2.read_port_b() & (1 << 5), 0, "OUT2 early");
        pit2.tick();
        assert_ne!(
            pit2.read_port_b() & (1 << 5),
            0,
            "OUT2 never rose at terminal count"
        );
    }

    /// vmxrun's vector→event-type map is real (the part that is
    /// correct — the defect is the missing error-code delivery,
    /// pinned separately).
    #[test]
    fn rev_vmxrun_ty_map_and_door_present() {
        let run = read_anchor(VMXRUN_RS);
        for needle in ["0x4016", "vector == 2", "vector < 32", "(1u64 << 31)"] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
        // The kernel DOES capture the exit error code and pack it
        // into p0 — the loss is downstream (F-3).
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("error_code: Option<u64>")
                && vm.contains("error_code.unwrap_or(u64::MAX) << 8"),
            "vm.rs exit error-code packing missing"
        );
    }

    /// The lane's honest bounds are on the record — TPR
    /// unarbitrated, EOI swallowed, IRR/TMR/ISR read 0, SELF_IPI
    /// swallowed — and the parked-leg evidence is verbatim.
    #[test]
    fn rev_honest_bounds_on_record() {
        let adr = read_anchor(ADR);
        for needle in ["TPR", "EOI", "IRR", "SELF_IPI"] {
            assert!(adr.contains(needle), "ADR missing bound {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in ["local IPI: TIMEOUT", "154,562", "BOUNDED-ADVANCED"] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// This review's own bookkeeping: TRACK-U END row + census
    /// 554→555, lib.rs END decl + sorted MODS/ROWS admits, review
    /// doc + sidecar committed.
    #[test]
    fn rev_bookkeeping_end_and_census() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w10-guest-tick-rev |") || successor_admits(last_row),
            "rev row not at END: {last_row}"
        );
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            1026, /* heal (integrator, rev-w25-mincore union tip): TRACK-U | rows 1025 -> 1026 (w25-mincore-rev END row) */ /* heal (integrator, w25-iommu2-fixes union tip): TRACK-U | rows 1024 -> 1025 (w25-iommu2-fixes END row) */ /* heal (integrator, rev-w25-rseq union tip): TRACK-U | rows 1023 -> 1024 (w25-rseq-rev END row) */ /* heal (integrator, corr-w25-handle-at union tip): TRACK-U | rows 1022 -> 1023 (corr-w25-handle-at END row) */ /* heal (integrator, w25-mincore union tip): TRACK-U | rows 1021 -> 1022 (w25-mincore END row) */ /* heal (integrator, ext-iommu-dma union tip): TRACK-U | rows 1020 -> 1021 (ext-iommu-dma END row) */ /* heal (integrator, corr-w25-membarrier union tip): TRACK-U | rows 1019 -> 1020 (corr-w25-membarrier END row) */ /* heal (integrator, w25-rseq union tip): TRACK-U | rows 1018 -> 1019 (w25-rseq END row) */ /* heal (integrator, rev-w25-handle-at union tip): TRACK-U | rows 1017 -> 1018 (w25-handle-at-rev END row) */ /* heal (integrator, rev-w25-membarrier union tip): TRACK-U | rows 1016 -> 1017 (w25-membarrier-rev END row) */ /* heal (integrator, w25-handle-at union tip): TRACK-U | rows 1008 -> 1016 (END rows: w25-copy-file-range, corr-w25-statx, corr-w25-sendfile, rev-w25-copy-file-range, w25-membarrier, irq-kick-wedge-fix, corr-w25-copy-file-range, w25-handle-at) */ /* heal (integrator, w25-sched-affinity union tip): TRACK-U | rows 1007 -> 1008 (w25-sched-affinity END row) */ /* heal (integrator, rev-w25-sendfile union tip): TRACK-U | rows 1006 -> 1007 (w25-sendfile-rev END row) */ /* heal (integrator, rev-w25-statx union tip): TRACK-U | rows 1005 -> 1006 (w25-statx-rev END row) */ /* heal (integrator, w25-sendfile union tip): TRACK-U | rows 1004 -> 1005 (w25-sendfile END row) */ /* heal (integrator, w25-irq-delivery-fixes union tip): TRACK-U | rows 1003 -> 1004 (irq-fixes END row) */ /* heal (integrator, w25-statfs union tip): TRACK-U | rows 997 -> 998 (w25-statfs END row) */ /* heal (integrator, rev-w25-vfs-links union tip): TRACK-U | rows 996 -> 997 (rev-vfs-links END row) */ /* heal (integrator, corr-w25-futex union tip): TRACK-U | rows 995 -> 996 (corr-futex END row) */ /* heal (integrator, ext-timer-correctness union tip): TRACK-U | rows 994 -> 995 (ext-timer END row) */ /* heal (integrator, corr-w25-syncfs union tip): TRACK-U | rows 993 -> 994 (corr-syncfs END row) */ /* heal (integrator, rev-w25-futex union tip): TRACK-U | rows 991 -> 993 (w25-vfs-links + rev-futex END rows) */ /* heal (integrator, corr-w25-fsync-dir union tip): TRACK-U | rows 990 -> 991 */ /* heal (integrator, rev-w25-syncfs union tip): TRACK-U | rows 984 -> 990 (END rows: rev-fsync-dir, corr-ppoll was in-window before the 984 heal recount verified 984->985->986, w25-futex, rev-syncfs = 990) */ /* heal (integrator, w25-fsync-dir union tip): TRACK-U | rows 625 -> 984 */ /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 555 -> 565 — both merged chains admitted at sweep tip */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_rev_w10_guest_tick::rev_bookkeeping_end_and_census): == 1026 -> >= 1026 -- rows-through-lane; later END rows appended  */);
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w10_guest_tick;" || successor_admits(last_mod),
            "rev mod not at END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_rev_w10_guest_tick;"));
        assert!(successor_admits("| w10-guest-tick-rev |"));
        let review = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W10GT-REV-1", "F-W10GT-REV-7", "136k"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        let rside = read_anchor(REV_SIDECAR);
        for needle in ["BASE:", "rev/w10-guest-tick", "GATES", "REVISE"] {
            assert!(rside.contains(needle), "rev sidecar missing {needle}");
        }
    }

    // -- Expected-red defect pins (assert the FIXED shape) --------

    /// F-W10GT-REV-1: the lane doc must stop quoting a fabricated
    /// delivery census — the real count is seven (see
    /// `rev_inject_census_exactly_seven`).
    #[test]
    fn defect_m_w10gt_rev1_fabricated_inject_census() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("136k"),
            "lane doc still carries the fabricated 136k+ inject census"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("entries stream"),
            "sidecar still overclaims a timer-delivery stream"
        );
    }

    /// F-W10GT-REV-2: the canonical run recorded no ICR send — the
    /// doc's "the send is recorded" and the sidecar's
    /// "Byte-identical lane code to v18" must be re-aimed to the
    /// honest bound (v18 predates the committed instrumentation;
    /// v19..v22 wedged at spawn; the ICR arm is run-unproven).
    #[test]
    fn defect_m_w10gt_rev2_icr_send_recorded_overclaim() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("send is recorded"),
            "lane doc still claims a recorded ICR send with zero log lines"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("Byte-identical lane code"),
            "sidecar still claims v18 ran byte-identical lane code"
        );
    }

    /// F-W10GT-REV-3: reflected exceptions must deliver the error
    /// code end-to-end — vmxrun writes VM_ENTRY_EXCEPTION_ERROR_CODE
    /// (0x4018) and sets intr-info bit 11 for error-code vectors,
    /// and the leg stops truncating p0 to u8.
    #[test]
    fn defect_m_w10gt_rev3_reflection_drops_error_code() {
        let run = read_anchor(VMXRUN_RS);
        assert!(
            run.contains("0x4018"),
            "vmxrun still never writes VM_ENTRY_EXCEPTION_ERROR_CODE"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("vm_inject_interrupt(vm_cptr, (p0 & 0xFF) as u8)"),
            "leg still truncates the packed error code out of p0"
        );
    }

    /// F-W10GT-REV-4: latched edges are consumed only inside the IF
    /// gate / after inject success — `pit2.take_irq0()` must sit
    /// after the `rf & 0x200` gate that follows `irq0_due()`.
    #[test]
    fn defect_m_w10gt_rev4_edge_consumed_before_if_gate() {
        let leg = read_anchor(LEG_RS);
        let due = leg.find("pit2.irq0_due()").expect("irq0_due call");
        let take = leg.find("pit2.take_irq0()").expect("take_irq0 call");
        let gate = leg[due..]
            .find("rf & 0x200")
            .map(|g| due + g)
            .expect("IF gate after irq0_due");
        assert!(
            take > gate,
            "pit2.take_irq0() still consumed before the IF gate"
        );
    }

    /// F-W10GT-REV-5: the PIT debit must cover the model's own
    /// ~10ms/exit quantum (~11,932 ticks at 1.1932 MHz) so a
    /// guest-armed ch0 can actually fire.
    #[test]
    fn defect_m_w10gt_rev5_pit_debit_starves_ch0() {
        assert!(
            PIT2_TICKS_PER_EXIT >= 11_932,
            "PIT2_TICKS_PER_EXIT={PIT2_TICKS_PER_EXIT} starves ch0 ~1000x"
        );
    }

    /// F-W10GT-REV-6: a periodic program whose initial count is
    /// smaller than one exit's debit must wrap modulo the reload —
    /// not underflow u64 (debug panic / release wrap to ~1.8e19).
    #[test]
    fn defect_m_w10gt_rev6_tmcct_periodic_wrap_underflow() {
        let mut apic = Lapic::new();
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic.write(LAPIC_LVTT, (0b01 << 17) | 0xec); // periodic
        /* heal (integrator, ext-timer union): corrected SDM divisor
         * selector (bits 3,1,0) maps field 0b0111 -> /16; write the
         * /1 field 0b111 to keep the 2.5M debit the pin asserts. */
        apic.write(LAPIC_DCR, 0b1011); // divisor 1 -> elapse 2.5M
        apic.write(LAPIC_TMICT, 1_000_000);
        apic.tick();
        assert!(apic.due(), "periodic timer must be due after debit");
        assert!(
            (apic.tmcct_value() as u64) <= 1_000_000,
            "TMCCT wrapped past TMICT — underflow: {:#x}",
            apic.tmcct_value()
        );
    }

    /// F-W10GT-REV-7: the lane's MODS/ROWS admits sit in sorted
    /// position — `"r_w10_guest_tick"` between
    /// `"r_w10_ddenv_effective_scope"` and `"r_w11_hpet_ioapic"`;
    /// `"| w10-guest-tick |"` between `"| w10-ddenv-effective-scope |"`
    /// and `"| w11-hpet-ioapic |"`.
    #[test]
    fn defect_m_w10gt_rev7_sorted_mods_rows_admits() {
        let lib = read_anchor(LIB_RS);
        let mods = |n: &str| lib.find(n).unwrap_or_else(|| panic!("MODS {n}"));
        assert!(
            mods("\"r_w10_ddenv_effective_scope\"") < mods("\"r_w10_guest_tick\"")
                && mods("\"r_w10_guest_tick\"") < mods("\"r_w11_hpet_ioapic\""),
            "r_w10_guest_tick MODS admit unsorted"
        );
        let rows = |n: &str| lib.find(n).unwrap_or_else(|| panic!("ROWS {n}"));
        assert!(
            rows("\"| w10-ddenv-effective-scope |\"") < rows("\"| w10-guest-tick |\"")
                && rows("\"| w10-guest-tick |\"") < rows("\"| w11-hpet-ioapic |\""),
            "| w10-guest-tick | ROWS admit unsorted"
        );
    }

    /// F-W10GT-REV-8 (n): a channel-1 control byte must not land on
    /// the channel-2 slot — `idx = if sel == 0 { 0 } else { 1 }`
    /// routes sel∈{1,2} to ch[1], so a guest ch1 program clobbers
    /// ch2's state.
    #[test]
    fn defect_n_w10gt_rev8_ch1_misroutes_to_ch2() {
        let mut pit = Pit2::new();
        pit.write_gate(1);
        pit.write_mode(0xB0); // sel=2 -> ch2, lobyte/hibyte, mode 0
        pit.write_data(1, 40);
        pit.write_data(1, 0);
        let before = pit.state().4;
        // sel=1 (channel 1, no model) must not disturb ch2.
        pit.write_mode(0x74); // sel=1, lobyte/hibyte, mode 2
        pit.write_data(1, 0xFF);
        pit.write_data(1, 0xFF);
        assert_eq!(
            pit.state().4,
            before,
            "a ch1 program clobbered the ch2 count"
        );
    }

    /// F-W10GT-REV-9 (n): arming without a count must not produce a
    /// terminal count — armed + count=0 currently hits on the very
    /// first tick instead of running the silicon's 0→65,536 wrap.
    #[test]
    fn defect_n_w10gt_rev9_armed_zero_phantom_hit() {
        let mut pit = Pit2::new();
        pit.write_mode(0x34); // ch0 periodic, no count write
        pit.tick();
        assert!(
            !pit.irq0_due(),
            "armed-empty ch0 produced a phantom IRQ0 on tick 1"
        );
    }

    /// F-W10GT-REV-10 (n): 8254 modes 6/7 are aliases of 2/3 —
    /// `periodic = mode == 2 || mode == 3` leaves them one-shot.
    #[test]
    fn defect_n_w10gt_rev10_mode67_alias() {
        let con = read_anchor(CONSUMER_RS);
        assert!(
            con.contains("mode == 6 || mode == 7")
                || con.contains("mode & 6 == 6")
                || con.contains("(mode >> 1) & 1 == 1"),
            "modes 6/7 still not aliased to periodic"
        );
    }

    /// F-W10GT-REV-11 (n): `due()` gates only on SVR bit 8 —
    /// clearing IA32_APIC_BASE bit 11 (global APIC disable) leaves
    /// delivery live.
    #[test]
    fn defect_n_w10gt_rev11_due_ignores_apic_base() {
        let mut apic = Lapic::new();
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic.write(LAPIC_LVTT, (0b10 << 17) | 0xec); // TSCD
        apic.write(LAPIC_TSCD_MSR, 1_000);
        apic.tick();
        assert!(apic.due(), "precondition: pending+SVR-on is due");
        // Guest globally disables the APIC (bit11 clear).
        apic.write(LAPIC_BASE_MSR, 0xFEE0_0000 | (1 << 10) | (1 << 8));
        assert!(!apic.due(), "due() still fires with APIC_BASE bit11 clear");
    }
}
