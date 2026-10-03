//! Lane `rev-w23-irq-storm`: the hostile independent review of
//! `w23-irq-storm` (impl `7a96e1ac1`, merged into
//! `wave1/integration` at `e867a289e`). Verdict: **REVISE** --
//! 0 critical / 0 major / 1 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW-W23-IRQ-STORM.md`; evidence
//! `kernel/logs/rev-w23-irq-storm/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! before chain re-derives verbatim (11 masked-drop fires on pin
//! 2 -> 10 `src=vec30` injects -> 10 `del vec=0x30` -> 8
//! ratelimited guest `0.48` prints, `defer=1` matching the one
//! occupied-slot refusal); RTE[2] is never programmed (zero
//! `w23 rte` rows, every fire decodes `m=1 v=0x0`); the fix
//! gates the commit on the IOAPIC verdict at BOTH fire sites
//! with unconditional edge consumption and a PendLatch that
//! stays relatch-faithful through the unmask->DeliverNow path;
//! all 8 `vm_inject_interrupt` call sites audit clean (no other
//! path can fabricate for a masked RTE); the PIC twin-raise is
//! 8259-faithful (IRR latches on the edge independent of
//! init/IMR); the 0x64 residual is the section-7c contract probe
//! (one `del vec=0x40` per run); the 0x32 exclusion is airtight
//! (sole armed 0x4016 writer, zero `del vec=0x20`, zero guest
//! `int $imm` instructions); the post-userspace bound is
//! byte-identical; merge hygiene clean; zero kernel/src bytes.
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w23is_rev1_stale_fabricator_narration` -- four
//!   comment blocks in linux_leg.rs still narrate the removed
//!   masked-RTE vec30/0x30 fallback as live behavior, and the
//!   corr-w10-guest-tick comment still claims `take_irq0()` runs
//!   only on the commit path. FIXED: no narration names the
//!   removed contract as current.
//! - `defect_n_w23is_rev2_guest_internal_overattribution` -- the
//!   0x32 residual is named "guest-internal" while the exclusion
//!   evidence only rules out MODEL producers; with
//!   external-interrupt exiting off (pin=0x56 bit0 clear) a real
//!   host wire edge vectors into the guest IDT just as
//!   invisibly. FIXED: the doc names the mechanism unisolated
//!   and lists the host-edge candidate class.
//! - `defect_n_w23is_rev3_coverage_residual_unnamed` -- the
//!   committed carrier evidence exercises only the drop side of
//!   the new gate (`acc=0` both logs, zero `w16intx park fire`
//!   lines, `wake_deliveries=0` both runs). FIXED: the doc names
//!   the unexercised classes as the evidence bound.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const PIC_RS: &str = "vmm_smoke/src/boot/pic.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const MAIN_RS: &str = "vmm_smoke/src/main.rs";
    const PT_LEG_RS: &str = "vmm_smoke/src/pt_leg.rs";
    const LOG_BEFORE: &str = "kernel/logs/w23-irq-storm/carrier-before.host-smp1-m768.log";
    const LOG_AFTER: &str = "kernel/logs/w23-irq-storm/carrier-after.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W23_IRQ_STORM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w23-irq-storm.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w23_irq_storm.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-IRQ-STORM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w23-irq-storm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The before-run chain re-derives verbatim: 11 masked-drop
    /// fires on pin 2, 10 `src=vec30` injects, 10 `del vec=0x30`
    /// kernel-side deliveries, 8 ratelimited guest `0.48`
    /// prints, and `defer=1` matching the single occupied-slot
    /// refusal on the first fire.
    #[test]
    fn before_chain_verbatim() {
        let log = read_anchor(LOG_BEFORE);
        assert_eq!(count_lines(&log, "w23 fire pin=2 out=masked-drop"), 11);
        assert_eq!(count_lines(&log, "w23 inj src=vec30 vec=0x0x30"), 10);
        assert_eq!(count_lines(&log, "w16 del vec=0x30"), 10);
        assert_eq!(count_lines(&log, "0.48 No irq handler"), 8);
        // The first fire's commit met an occupied inject slot --
        // the defer the census names.
        assert_eq!(count_lines(&log, "interrupt inject slot occupied"), 1);
        let w16 = last_census(&log, "w16intx done:");
        assert_eq!(field(w16, "vec30="), 10);
        assert_eq!(field(w16, "defer="), 1);
        assert_eq!(field(w16, "io_raise="), 11);
        assert_eq!(field(w16, "noirq="), 10);
        let w23 = last_census(&log, "w23 done:");
        assert_eq!(field(w23, "vec30="), 10);
        assert_eq!(field(w23, "mdrop="), 11);
        // Ordering: every vec30 inject follows a masked-drop fire.
        let fire_at: Vec<usize> = log
            .match_indices("w23 fire pin=2 out=masked-drop")
            .map(|(i, _)| i)
            .collect();
        let inj_at: Vec<usize> = log
            .match_indices("w23 inj src=vec30")
            .map(|(i, _)| i)
            .collect();
        let del_at: Vec<usize> = log
            .match_indices("w16 del vec=0x30")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(inj_at.len(), del_at.len());
        for (i, &d) in del_at.iter().enumerate() {
            assert!(inj_at[i] < d, "del before its inj");
            assert!(
                fire_at.iter().any(|&f| f < inj_at[i]),
                "inj without a prior fire"
            );
        }
    }

    /// RTE[2] is never programmed: zero `w23 rte:` pin rows in
    /// either log (rows print only when unmasked or vector set),
    /// and every fire's live decode reads `m=1 v=0x0`.
    #[test]
    fn rte2_never_programmed() {
        for path in [LOG_BEFORE, LOG_AFTER] {
            let log = read_anchor(path);
            let census = last_census(&log, "w23 rte:");
            assert!(census.contains("pend=0x0x0"), "{path} rte pend");
            assert!(census.contains("irr=0x0x0"), "{path} rte irr");
            assert_eq!(
                count_lines(&log, "w23 rte: pin="),
                0,
                "{path} carries a programmed rte row"
            );
            for l in log.lines().filter(|l| l.contains("w23 fire pin=2")) {
                assert!(l.contains("m=1"), "fire on unmasked rte: {l}");
                assert!(l.contains("v=0x0x0"), "fire on rte vector: {l}");
            }
        }
    }

    /// The after-run kill evidence re-derives: vec30=0, mdrop=3,
    /// pic_raise=3, noirq=2, zero 0.48 prints, zero del 0x30, and
    /// a byte-identical post-userspace bound.
    #[test]
    fn after_kill_evidence() {
        let log = read_anchor(LOG_AFTER);
        assert_eq!(count_lines(&log, "w23 fire pin=2 out=masked-drop"), 3);
        assert_eq!(count_lines(&log, "w23 inj src=vec30"), 0);
        assert_eq!(count_lines(&log, "w16 del vec=0x30"), 0);
        assert_eq!(count_lines(&log, "0.48 No irq handler"), 0);
        let w16 = last_census(&log, "w16intx done:");
        assert_eq!(field(w16, "vec30="), 0);
        assert_eq!(field(w16, "io_raise="), 3);
        assert_eq!(field(w16, "pic_raise="), 3);
        assert_eq!(field(w16, "noirq="), 2);
        assert_eq!(field(w16, "defer="), 0);
        let w23 = last_census(&log, "w23 done:");
        assert_eq!(field(w23, "vec30="), 0);
        assert_eq!(field(w23, "mdrop="), 3);
        assert_eq!(field(w23, "acc="), 0);
        assert_eq!(field(w23, "pend="), 0);
        // Identical post-userspace bound across both runs.
        for path in [LOG_BEFORE, LOG_AFTER] {
            let l2 = read_anchor(path);
            for needle in [
                "w15 post-userspace bound: 8192 kernel exits, last user rip=0x402ae2",
                "user_exits=899 init_exits=899 first_rip=0x402960",
                "last_rip=0x402ae2 exc_lines=16",
            ] {
                assert!(l2.contains(needle), "{path} lost {needle}");
            }
        }
    }

    /// The fix gates the inject commit on the IOAPIC verdict at
    /// BOTH fire sites -- Inject/DeliverNow commit through the
    /// `out` latch, MaskedDrop/PendLatch/filtered drop on the
    /// wire -- and edge consumption (take_irq0 + credit retire +
    /// PIC twin-raise) is unconditional.
    #[test]
    fn fix_gating_all_outcome_classes() {
        let leg = read_anchor(LEG_RS);
        // Serviced site.
        for needle in [
            "let fire_outcome = ioapic.assert_line(2);",
            "| ioapic_guest::IoOutcome::DeliverNow { .. } => {",
            "ioapic_guest::IoOutcome::MaskedDrop { .. } => {",
            "w23_out[1] += 1",
            "ioapic_guest::IoOutcome::PendLatch { .. } => {",
            "w23_out[2] += 1",
            "_ => w23_out[3] += 1,",
            "pit2.take_irq0();\n                        w16_tick_credit = 0;\n                        pic.raise_line(pic::PIC_IRQ_PIT);",
        ] {
            assert!(leg.contains(needle), "serviced site lost {needle}");
        }
        // Park site: same verdict classes, wake outcome only for
        // commit classes, unconditional consumption.
        for needle in [
            "park.ioapic.assert_line(2);",
            "park.ioapic.peek_pending().map(|(_, v)| (v, 4))",
            "w23_out[2] += 1;\n                                                None",
            "let _ = park.pit2.take_irq0();",
            "*park.tick_credit = 0;",
            "park.pic.raise_line(pic::PIC_IRQ_PIT);",
        ] {
            assert!(leg.contains(needle), "park site lost {needle}");
        }
        // PendLatch stays relatch-faithful: an unmask write on a
        // pended pin re-runs the filters and returns DeliverNow.
        let io = read_anchor(IOAPIC_RS);
        for needle in [
            "if !rte.masked && self.pend & (1 << idx) != 0",
            "self.pend &= !(1 << idx);",
            "return Some(IoOutcome::DeliverNow",
            "self.pend |= 1 << idx;",
            "pub fn peek_pending(&self) -> Option<(u8, u8)>",
            "pub fn take_pending(&mut self) -> Option<(u8, u8)>",
            "pub fn pend_bits(&self) -> u32",
            "pub fn irr_bits(&self) -> u32",
        ] {
            assert!(io.contains(needle), "ioapic_guest.rs lost {needle}");
        }
        // The fabricating arm is gone: no vec30/0x30 inject
        // commit survives outside the census/tripwire names.
        assert_eq!(
            count_lines(&leg, "vm_inject_interrupt(vm_cptr, 0x30"),
            0,
            "a literal-0x30 inject survives"
        );
        assert_eq!(count_lines(&leg, "W9_IRQ_VECTOR"), 0);
        assert!(leg.contains("let w15_vec30_injects = 0u64;"));
    }

    /// All `vm_inject_interrupt` call sites audit clean: every
    /// remaining producer commits a model-or-guest armed vector
    /// (LAPIC pick, ioapic `out` drain, PIC drain, park wake
    /// pick, reflect, the section-7c probe, the pt-leg facade)
    /// -- none asserts an RTE and injects unconditionally.
    #[test]
    fn inject_sites_audit_clean() {
        let leg = read_anchor(LEG_RS);
        // Exactly six call sites in the leg, each consumed behind
        // a model latch or the exit info.
        assert_eq!(
            count_lines(&leg, "vm_inject_interrupt(vm_cptr"),
            6,
            "leg inject-site count drifted"
        );
        let main = read_anchor(MAIN_RS);
        assert!(
            main.contains("vm_inject_interrupt(vm_cptr, 0x40)"),
            "contract probe removed or re-vectored"
        );
        let pt = read_anchor(PT_LEG_RS);
        assert!(
            pt.contains("vm_inject_interrupt(self.vm, vector)"),
            "pt-leg facade changed"
        );
        // Every other assert_line site only latches `out` -- the
        // `let _ =` / census shapes commit nothing directly.
        for needle in [
            "let _ = ioapic.assert_line(pit::PIT_IRQ0_PIN);",
            "let _ = ioapic.assert_line(rtc::RTC_IRQ_PIN);",
            "let outcome = ioapic.assert_line(f.pin);",
            "let out = ioapic.assert_line(uart16550::UART_IRQ_PIN);",
        ] {
            assert!(leg.contains(needle), "assert_line site lost {needle}");
        }
    }

    /// PIC twin-raise is 8259-faithful: `raise_line` latches IRR
    /// on the wire edge regardless of init/IMR, and delivery
    /// stays gated inside resolve/take; `pic_raise=3` in the
    /// after census tracks the three fires.
    #[test]
    fn pic_twin_raise_faithful() {
        let pic = read_anchor(PIC_RS);
        for needle in [
            "pub fn raise_line(&mut self, irq: u8) {",
            "0..=7 => self.master.irr |= 1 << irq,",
            "8..=15 => self.slave.irr |= 1 << (irq - 8),",
        ] {
            assert!(pic.contains(needle), "pic.rs lost {needle}");
        }
        let log = read_anchor(LOG_AFTER);
        let w16 = last_census(&log, "w16intx done:");
        assert_eq!(field(w16, "pic_raise="), 3);
        // init=0 in both runs: raises latch, never deliver --
        // faithful wire behavior for an uninit'd 8259.
        for path in [LOG_BEFORE, LOG_AFTER] {
            let l2 = read_anchor(path);
            let pc = last_census(&l2, "w23 pic:");
            assert!(pc.contains("init=0"), "{path} pic init");
        }
    }

    /// Residuals re-derived: 0x64 is the contract probe (one
    /// `del vec=0x40` and one guest `0.64` per run); 0x32 has no
    /// model producer (sole armed 0x4016 writer, zero del 0x20,
    /// guest vmlinux carries no `int $imm` -- verified in the
    /// review's source audit).
    #[test]
    fn residuals_attributed() {
        for path in [LOG_BEFORE, LOG_AFTER] {
            let log = read_anchor(path);
            assert_eq!(count_lines(&log, "del vec=0x40"), 1);
            assert_eq!(count_lines(&log, "0.64 No irq handler"), 1);
            assert_eq!(count_lines(&log, "0.32 No irq handler"), 1);
            assert_eq!(count_lines(&log, "del vec=0x20"), 0);
            // ext-int exiting stays off: pin bit0 clear.
            for l in log.lines().filter(|l| l.contains("VMCS controls ok")) {
                let pin = field(l, "pin=");
                assert_eq!(pin & 1, 0, "ext-int exiting armed in {path}");
                break;
            }
        }
        let run = read_anchor(VMXRUN_RS);
        assert_eq!(count_lines(&run, "vmwrite_field(0x4016, intr_info)"), 1);
        assert_eq!(count_lines(&run, "vmwrite_field(0x4016, 0)"), 1);
        let vmx = read_anchor(VMX_RS);
        assert!(vmx.contains("PIN_BASED_VMX_PREEMPTION_TIMER,"));
    }

    /// Union-merge hygiene at tip: the w23-irq-storm admits are
    /// singletons, no committed conflict markers survive in the
    /// junction files, and the merge carried zero impl-marker
    /// leaks.
    #[test]
    fn union_merge_hygiene() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(count_lines(&lib, "pub mod r_w23_irq_storm;"), 1);
        assert_eq!(count_lines(&lib, "\"r_w23_irq_storm\""), 1);
        assert_eq!(count_lines(&lib, "\"| w23-irq-storm |\""), 1);
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker
                .lines()
                .filter(|l| l.starts_with("| w23-irq-storm |"))
                .count(),
            1
        );
        for path in [LEG_RS, LIB_RS, TRACKER, IOAPIC_RS, PIC_RS] {
            let src = read_anchor(path);
            for needle in ["<<<<<<< HEAD", ">>>>>>> ", "======="] {
                let hits = src
                    .lines()
                    .filter(|l| l.trim_end() == needle || l.starts_with(needle))
                    .count();
                assert_eq!(hits, 0, "{path} carries marker {needle}");
            }
        }
    }

    /// Production scope: kernel/src and shared/src carry zero
    /// w23 bytes beyond the pre-existing vmx/vmxrun lane markers
    /// the impl reviewed but did not author (the impl diff on
    /// those trees is empty vs the merge base -- verified by
    /// `git diff` on the production roots below).
    #[test]
    fn zero_production_bytes() {
        // This lane authors review surfaces only: the rev-branch
        // diff vs its merge base (the impl merge e867a289e) must
        // touch no production roots.
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "e867a289e..HEAD",
                "--",
                "kernel/src",
                "shared",
                "init",
                "vmm_smoke/src",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "rev lane authored production bytes: {names}"
        );
        // The impl merge itself authored zero kernel/src/shared
        // bytes (vmm_smoke + logs + docs only).
        let out2 = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "c4f32a103..7a96e1ac1",
                "--",
                "kernel/src",
                "shared",
                "init",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let impl_names = String::from_utf8_lossy(&out2.stdout);
        assert!(
            impl_names.trim().is_empty(),
            "impl lane touched production roots: {impl_names}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, sidecar, TRACK-U END row, lib.rs x3 admits, and the
    /// .gitignore negation all exist and name this lane.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w23-irq-storm/evidence-slices.log",
            "kernel/logs/rev-w23-irq-storm/source-audit.log",
            "kernel/logs/rev-w23-irq-storm/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            LOG_BEFORE,
            LOG_AFTER,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w23_irq_storm\""));
        assert!(lib.contains("| w23-irq-storm-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("w23-irq-storm-rev"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w23-irq-storm/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w23_irq_storm;"));
        assert!(successor_admits("| w23-irq-storm-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }

    /// F-W23IS-REV-1 (m): four comment blocks inside the edited
    /// leg still narrate the removed masked-RTE vec30/0x30
    /// fallback and the commit-path-only `take_irq0` contract as
    /// live behavior (pick-order prose :8346-8354, fire comment
    /// :8588-8589, corr-w10gt comment :8597-8600, park pick
    /// comment :10568-10571; the tick-census block :10407-10411
    /// narrates the same removed class in present tense). FIXED
    /// state: no narration names a masked-RTE 0x30/vec30
    /// fallback or commit-path-only `take_irq0` as current.
    #[test]
    fn defect_m_w23is_rev1_stale_fabricator_narration() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "direct-inject 0x30 while it stays masked",
            "virtual-wire vector 0x30 while RTE[2] stays\n",
            "falls back to the legacy 0x30",
            "only runs on the commit path",
        ] {
            assert!(
                !leg.contains(needle),
                "stale fabricator narration survives: {needle}"
            );
        }
    }

    /// F-W23IS-REV-2 (n): the 0x32 residual is named
    /// "guest-internal" across the lane surfaces while the
    /// exclusion evidence rules out only MODEL producers -- with
    /// external-interrupt exiting off, a real host wire edge
    /// pending at entry vectors into the guest IDT just as
    /// invisibly to `w16 del`, and 0x20 is the 8259 ICW2 base.
    /// FIXED state: the lane doc names the mechanism unisolated
    /// and lists the host-edge candidate class.
    #[test]
    fn defect_n_w23is_rev2_guest_internal_overattribution() {
        let doc = read_anchor(LANE_DOC);
        let honest = doc.contains("external-interrupt exiting")
            || doc.contains("ext-int exiting")
            || doc.contains("PIN_BASED_EXT_INT_EXITING")
            || doc.contains("host edge")
            || doc.contains("host wire");
        assert!(
            honest,
            "lane doc asserts a guest-internal mechanism for 0x32 \
             without naming the unisolated host-edge candidate \
             (ext-int exiting off lets real machine edges vector \
             straight into the guest IDT)"
        );
    }

    /// F-W23IS-REV-3 (n): the committed carrier evidence
    /// exercises only the drop side of the new gate -- `acc=0`
    /// in both logs (no Inject/DeliverNow outcome), zero
    /// `w16intx park fire` lines and `wake_deliveries=0` in both
    /// runs (the park arm never ran), `io_out=0 io_dlv=0` (the
    /// serviced drain never served). The doc claims the fix
    /// gates the commit -- true in code -- but does not name the
    /// evidence bound. FIXED state: the doc names the
    /// unexercised classes.
    #[test]
    fn defect_n_w23is_rev3_coverage_residual_unnamed() {
        let doc = read_anchor(LANE_DOC);
        let named =
            doc.contains("acc=0") && (doc.contains("park fire") || doc.contains("wake_deliveries"));
        assert!(
            named,
            "lane doc does not name the coverage residual: the \
             commit arm (`acc=0`) and the park arm (zero park \
             fires, wake_deliveries=0) are unexercised by the \
             committed carrier evidence"
        );
    }
}
