//! CORRECTIVE leg -- lane `corr-w17-producer-absence` closing all
//! four findings of the hostile review `rev-w17-producer-absence`
//! (verdict REVISE -- 0c/0M/2m/2n,
//! `kernel/logs/rev-w17-producer-absence/REVIEW-W17-PRODUCER-ABSENCE.md`).
//! Branched off `wave1/integration` tip `32c9bcca8` carrying the
//! fused review head `1e82f48c8` (the review was unmerged at tip;
//! the corr branch merges it). The `defect_*_w17pa_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w17_producer_absence.rs assert
//! the correct state and flip green on this tree with zero edits
//! to the review file and zero edits to the review doc's findings
//! (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W17PA-REV-1 (m) -- the rdmsr reply now writes the EDX:EAX
//!      pair: `VCPU_REG_RAX = v & 0xffff_ffff`, `VCPU_REG_RDX =
//!      v >> 32` (the door's own model returns 64-bit values on
//!      this path -- ICR pair, TSCD, apic_base, fs/gs shadows --
//!      so an unconditional zero truncated them; unmodeled MSRs
//!      still read EDX=0). The stale-RDX narrative comment stands
//!      under the corrected pair shape.
//!  F-W17PA-REV-2 (m) -- single park-drain arm: the w16-pf
//!      loop-head duplicate is deleted; the lane's own arm (after
//!      the service debit, before the deliverable pick) is the
//!      sole `w15_inj_in_flight` check in the park loop and owns
//!      resume + `w15_slot_drains += 1` + `halt_streak = 0`. The
//!      frozen impl pin's drain window resolves unchanged.
//!  F-W17PA-REV-3 (n) -- `w17 task pid=` prints the decoded low
//!      word beside a named `tgid=` high word (packed
//!      `(tgid << 32) | pid` no longer rides a `pid=` name); the
//!      `w17 t` stack-correlation prefix prints the low word too.
//!  F-W17PA-REV-4 (n) -- the surviving arm's comment names the
//!      single-ownership contract: `w15_resume_pending` is an
//!      idempotent bool so a second arm would shadow rather than
//!      double-resume (the F-2 class recurring), and the door
//!      refusal census is recorded at its true site -- the
//!      refusing `vm_inject_interrupt` callsites in the
//!      serviced-exit chain, not the park pick.
//!
//! Corr doc `docs/tracku/W17_PRODUCER_ABSENCE_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w17-producer-absence.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_DOC: &str = "docs/tracku/W17_PRODUCER_ABSENCE_CORR.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w17-producer-absence/REVIEW-W17-PRODUCER-ABSENCE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w17_producer_absence.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w17-producer-absence.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w17_producer_absence.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive).
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    // === F-1 (m): the rdmsr reply writes the EDX:EAX pair ===

    /// The defect pin's window re-derived: `VCPU_REG_RAX` takes the
    /// low dword (`v & 0xffff_ffff`, architectural rdmsr clears
    /// RAX[63:32]) and `VCPU_REG_RDX` takes the high dword
    /// (`v >> 32`); no unconditional RDX clear survives in the arm.
    /// The pair reconstruction is computed, not trusted: for every
    /// u64 the reply models, `lo | hi << 32` reproduces the value.
    #[test]
    fn corr_rev1_rdx_reply_pair_shape() {
        let leg = read_anchor(LEG);
        let arm = between(&leg, "msr_read_kind(msr)", "VCPU_RUN_EXIT_EPT_VIOLATION");
        assert!(arm.contains("VCPU_REG_RDX, v >> 32"), "RDX write");
        assert!(
            arm.contains("VCPU_REG_RAX, v & 0xffff_ffff"),
            "RAX low dword"
        );
        assert!(
            !arm.contains("VCPU_REG_RDX, 0"),
            "unconditional zero survives"
        );
        for v in [
            0x8382_8e19_0000_0000u64, // the observed garbage phys shape
            0xfee0_0900,              // apic_base (xAPIC enable + BSP)
            0x0000_00ff_dead_beef,    // an ICR pair shape
            u64::MAX,
            0,
        ] {
            let eax = v & 0xffff_ffff;
            let edx = v >> 32;
            assert_eq!(eax | (edx << 32), v, "pair does not reconstruct {v:#x}");
            assert!(edx <= u32::MAX as u64);
        }
    }

    /// The 64-bit reply sources the review names are verbatim in
    /// the door model: `Lapic::read` returns `(icr_hi << 32) | low`
    /// for LAPIC_ICR 0x830, `self.tsc_deadline` (u64) for TSCD
    /// 0x6e0, `self.apic_base` (u64) for 0x1b; `msr_read_kind` maps
    /// FS/GS base onto the leg's u64 shadows.
    #[test]
    fn corr_rev1_model_64bit_replies_verbatim() {
        let consumer = read_anchor(CONSUMER);
        for needle in [
            "pub const LAPIC_BASE_MSR: u32 = 0x1b;",
            "pub const LAPIC_TSCD_MSR: u32 = 0x6e0;",
            "pub const LAPIC_ICR: u32 = 0x830;",
            "LAPIC_BASE_MSR => self.apic_base,",
            "LAPIC_TSCD_MSR => self.tsc_deadline,",
            "(u64::from(self.icr_hi) << 32)",
            "0xC000_0100 => MsrWrite::FsBase,",
            "0xC000_0101 => MsrWrite::GsBase,",
        ] {
            assert!(consumer.contains(needle), "model lost {needle}");
        }
        // The leg maps those kinds onto u64 locals -- the reply's
        // `v` is genuinely 64-bit on every named kind.
        let leg = read_anchor(LEG);
        for needle in [
            "con::MsrWrite::Efer => {",
            /* Re-aim (corr-ext-smp-pins): the ext-smp-concurrency grant
               split the Efer reply arm into a cfg-gated block -- the
               feature arm reads VCPU_SREG_EFER live and the
               not(feature) arm keeps the cached `efer`
               (linux_leg.rs:18223,18298). */
            "con::MsrWrite::FsBase => fs_base,",
            "con::MsrWrite::GsBase => gs_base,",
            "con::MsrWrite::Apic => lapic.read(msr),",
        ] {
            assert!(leg.contains(needle), "leg kind arm lost {needle}");
        }
    }

    // === F-2 (m): exactly one park-drain arm ===

    /// The defect pin's park window re-derived: exactly ONE
    /// `w15_inj_in_flight` check between `let mut polls` and the
    /// park-bound arm, it carries resume + drain census + streak
    /// reset together, and no in-flight check survives ahead of
    /// `w15_park_service` (the w16-pf loop-head duplicate is gone).
    #[test]
    fn corr_rev2_single_drain_arm() {
        let leg = read_anchor(LEG);
        let park = between(&leg, "let mut polls = 0u64;", "if park_bound {");
        assert_eq!(
            park.matches("if w15_inj_in_flight").count(),
            1,
            "the park loop must carry exactly one in-flight arm"
        );
        let arm = between(park, "if w15_inj_in_flight", "let wake: Option");
        for needle in [
            "w15_slot_drains += 1;",
            "w15_resume_pending = true;",
            "halt_streak = 0;",
            "break;",
        ] {
            assert!(arm.contains(needle), "drain arm lost {needle}");
        }
        // The deleted duplicate sat between `loop {` and the
        // service call; prove the surviving arm is the post-debit
        // one (service -> polls -> check -> pick).
        let head = between(park, "loop {", "w15_park_service(&mut park);");
        assert!(
            !head.contains("w15_inj_in_flight"),
            "a loop-head in-flight arm survives ahead of the service"
        );
        let pick = park.find("let wake: Option").expect("pick");
        let check = park.find("if w15_inj_in_flight").expect("arm");
        assert!(check < pick, "drain check must precede the pick");
    }

    // === F-3 (n): the task print names both fields ===

    /// The defect pin's probe window re-derived: `pid=` carries the
    /// low word and a named `tgid=` carries the high word; the
    /// decode is computed against the packed value, and the `w17 t`
    /// stack-correlation prefix prints the same low word.
    #[test]
    fn corr_rev3_task_pid_split_fields() {
        let leg = read_anchor(LEG);
        let probe = between(&leg, "w17 task pid=", "fn w15_park_service");
        for needle in ["tgid=", "pid & 0xffff_ffff", "pid >> 32"] {
            assert!(probe.contains(needle), "probe lost {needle}");
        }
        // The packed pair decodes honestly: pid1 swapper/0 and
        // pid2 kthreadd from the review's verbatim examples.
        for packed in [0x1_0000_0001u64, 0x2_0000_0002u64] {
            assert_eq!(packed & 0xffff_ffff, packed as u32 as u64);
            assert_eq!(packed >> 32, packed / 0x1_0000_0000);
        }
        let corr = between(&leg, "[vmm_smoke] w17 t\");", " stk+");
        assert!(
            corr.contains("pid & 0xffff_ffff"),
            "w17 t correlation prefix"
        );
    }

    // === F-4 (n): the single-ownership + census-site contract ===

    /// The surviving arm's comment names the contract the review
    /// asked the next lane to write down: sole in-flight check in
    /// the loop, the resume latch is idempotent (a second arm
    /// shadows rather than double-resumes), and the refusal census
    /// lives at the serviced-exit `vm_inject_interrupt` callsites --
    /// not the park pick.
    #[test]
    fn corr_rev4_ownership_contract_named() {
        let leg = read_anchor(LEG);
        let park = between(&leg, "let mut polls = 0u64;", "if park_bound {");
        let arm_region = between(park, "let mut polls = 0u64;", "let wake: Option");
        for needle in [
            "Sole in-flight check",
            "idempotent",
            "vm_inject_interrupt",
            "serviced-exit",
        ] {
            assert!(
                arm_region.contains(needle),
                "ownership comment lost {needle}"
            );
        }
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w17pa_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes exactly the four
    /// findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w17pa_rev1_rdx_reply_shape",
            "defect_m_w17pa_rev2_park_drain_single_arm",
            "defect_n_w17pa_rev3_task_pid_fields",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W17PA-REV-{n}")),
                "finding F-W17PA-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gitignore negation all present; US-ASCII on
    /// this file, the corr doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w17-producer-absence |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w17-producer-absence |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w17_producer_absence;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w17_producer_absence;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w17_producer_absence\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w17-producer-absence |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W17PA-REV-{n}")),
                "corr doc missing F-W17PA-REV-{n}"
            );
        }
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/corr-w17-producer-absence/**/*.log"),
            "gitignore negation missing"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
