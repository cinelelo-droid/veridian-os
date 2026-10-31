//! Lane `rev-w17-producer-absence`: the hostile independent review of
//! `w17-producer-absence` (PR #226 -> `wave1/integration`; lane commit
//! `077a21112` over base `a3c05eddd`, merged at the END-admit union
//! `6a44692ff`; reviewed at merged truth `db3121b0e`). Verdict:
//! **REVISE** - 0 critical / 0 major / 2 minor / 2 notes. Review doc
//! `kernel/logs/rev-w17-producer-absence/REVIEW-W17-PRODUCER-ABSENCE.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! canonical log's sha256 (`10e9f448...`) + 222,209 line count, the
//! drive-past chain verbatim and in order (`x86/mm: Checking user
//! space page tables` -> `w17 rodata bound: 2048` -> `w4 run done`
//! -> `w15 done: halt_entries=249 wake_deliveries=0 resumed_exits=249
//! park_polls=249 slot_drains=249` -> `SYS_PROCESS_EXIT` teardown),
//! the pre-fix evidence verbatim in the probe logs
//! (`ioremap: invalid physical address 83828e1900000000`; 2,002
//! `interrupt inject slot occupied` -> `w15 park bound: 2048 polls`
//! on `halt_entries=1`), the rdmsr reply mechanism (unconditional
//! RDX write on the single RAX rdmsr reply path), the park-drain
//! mechanism surface (`w15_slot_drains` + resume + streak reset),
//! the w17 instruments (`w17_halt_probe`, `W17_RODATA_WARN_BOUND`
//! = 2048, warn-site dump), and the honest-absence markers (zero
//! `invalid physical address`, zero `w15 park bound` in canonical).
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr leg
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_w17pa_rev1_rdx_reply_shape` - the rdmsr reply writes
//!   `VCPU_REG_RDX = 0` unconditionally where the door's own model
//!   returns 64-bit values (`Lapic::read` carries `icr_hi << 32`
//!   for ICR 0x830, `tsc_deadline` for TSCD 0x6e0, `apic_base` for
//!   0x1b; FS/GS base shadows are u64). The correct reply shape is
//!   `RDX = v >> 32`; unconditional zero truncates the pair the
//!   model exists to restore. Latent in the canonical run (MMIO
//!   APIC driven, FSGSBASE advertised) but the stated invariant is
//!   wrong.
//! - `defect_m_w17pa_rev2_park_drain_single_arm` - at merged truth
//!   the lane's park-drain arm is unreachable: w16-pf-delivery's
//!   top-of-loop `w15_inj_in_flight` check intercepts every
//!   entry-committed occupant before `w15_park_service`, and
//!   nothing inside the service call commits injects, so the W17
//!   arm's flag can never transition between the two checks. The
//!   drain census (`w15_slot_drains`) and the progress reset
//!   (`halt_streak = 0`) ride the dead arm; the surviving arm
//!   resumes without counting or declaring progress. Correct
//!   state: exactly one in-flight arm in the park loop, carrying
//!   resume + `w15_slot_drains` + `halt_streak = 0`.
//! - `defect_n_w17pa_rev3_task_pid_fields` - `w17 task pid=`
//!   prints the packed `(tgid << 32) | pid` u64 under the name
//!   `pid` (`4294967297` for pid1). Correct state: the print names
//!   both fields (or the packing is decoded in the text).
//!
//! (F-W17PA-REV-4, the starvation-lane overlap contract, is
//! documented in the review doc only - it depends on a lane not
//! yet in tree.)

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const CARRIER_LOG: &str = "kernel/logs/w17-producer-absence/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str =
        "kernel/logs/w17-producer-absence/probe.carrier-release.host-smp1-m768.log";
    const PROBE3_LOG: &str =
        "kernel/logs/w17-producer-absence/probe3.carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_PRODUCER_ABSENCE.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w17-producer-absence/REVIEW-W17-PRODUCER-ABSENCE.md";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w17-producer-absence.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive).
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === A. The committed numbers re-derived ===

    /// The canonical log's integrity pins plus the census tail
    /// verbatim -- every headline figure re-grepped from the
    /// committed artifact, not trusted.
    #[test]
    fn canonical_log_integrity() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 222_209, "carrier log line count");
        for needle in [
            "w15 done: halt_entries=249 wake_deliveries=0 resumed_exits=249 park_polls=249 slot_drains=249",
            "w17 rodata bound: 2048 ptdump warns -- rodata=off storm",
            "w4 run done: exits=40925",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        let out = Command::new("sha256sum")
            .arg(anchor_path(CARRIER_LOG))
            .output()
            .expect("sha256sum");
        let hex = String::from_utf8_lossy(&out.stdout);
        assert!(
            hex.starts_with("10e9f44862a17fbd9d47331a7a1850ff119389a71481f749f6e473cfb65b776f"),
            "canonical log sha drifted: {hex}"
        );
    }

    /// The drive-past chain verbatim and in order -- serial marker,
    /// rodata bound, run census, park census, teardown.
    #[test]
    fn drive_past_chain_in_order() {
        let log = read_anchor(CARRIER_LOG);
        let chain = [
            "x86/mm: Checking user space page tables",
            "w17 rodata bound: 2048 ptdump warns -- rodata=off storm",
            "w4 run done: exits=40925",
            "w15 done: halt_entries=249",
            "w16intx done:",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ];
        let mut at = 0usize;
        for marker in chain {
            let rel = log[at..]
                .find(marker)
                .unwrap_or_else(|| panic!("missing {marker}"));
            at += rel + marker.len();
        }
    }

    /// The pre-fix failure evidence is verbatim in the probe logs,
    /// and the canonical run carries neither failure marker.
    #[test]
    fn prefix_evidence_verbatim() {
        let probe = read_anchor(PROBE_LOG);
        assert!(
            probe.contains("ioremap: invalid physical address 83828e1900000000"),
            "probe log missing the stale-RDX phys"
        );
        let probe3 = read_anchor(PROBE3_LOG);
        assert_eq!(
            count_lines(&probe3, "interrupt inject slot occupied"),
            2_002,
            "probe3 refusal count drifted"
        );
        assert!(
            probe3.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "probe3 missing the park bound"
        );
        assert!(
            probe3.contains(
                "w15 done: halt_entries=1 wake_deliveries=0 resumed_exits=0 park_polls=2048"
            ),
            "probe3 census tail drifted"
        );
        let log = read_anchor(CARRIER_LOG);
        assert!(
            !log.contains("invalid physical address"),
            "canonical log still carries the uncore ioremap WARN"
        );
        assert!(
            !log.contains("w15 park bound"),
            "canonical log still carries a park bound"
        );
    }

    // === B. Mechanism surface at merged truth ===

    /// The rdmsr reply is a single site writing RAX then RDX
    /// unconditionally on every read kind -- the claimed fix shape
    /// exists (its VALUE is F-W17PA-REV-1's subject).
    #[test]
    fn rdmsr_reply_single_site_unconditional() {
        let leg = read_anchor(LEG_RS);
        let arm = between(&leg, "msr_read_kind(msr)", "VCPU_RUN_EXIT_EPT_VIOLATION");
        let rax_pos = arm.find("VCPU_REG_RAX").expect("rdmsr arm writes RAX");
        let after = &arm[rax_pos..];
        assert!(
            after.contains("VCPU_REG_RDX"),
            "rdmsr reply does not write RDX after RAX"
        );
        // The reply kind table the claim relies on.
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            consumer.contains("fn msr_read_kind"),
            "msr_read_kind missing"
        );
        // Exactly one rdmsr reply site: RAX is written nowhere
        // else in an MSR-exit context.
        assert_eq!(
            count_lines(&leg, "msr_read_kind(msr)"),
            1,
            "more than one rdmsr reply site exists"
        );
    }

    /// The park-drain mechanism the lane pinned is present in
    /// merged code: the `w15_slot_drains` field, its increment
    /// inside a `w15_inj_in_flight` arm, the resume latch, the
    /// streak reset, and the census print. (Its reachability is
    /// F-W17PA-REV-2's subject -- this pin asserts surface only.)
    #[test]
    fn park_drain_mechanism_present() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("w15_slot_drains"),
            "drain census field missing"
        );
        let park = between(&leg, "let mut polls = 0u64;", "if park_bound {");
        let w17_arm = between(park, "w15_slot_drains += 1;", "let wake: Option");
        assert!(
            w17_arm.contains("w15_resume_pending = true;"),
            "drain arm lost the resume latch"
        );
        assert!(
            w17_arm.contains("halt_streak = 0;"),
            "drain arm lost the progress reset"
        );
        assert!(
            leg.contains(" slot_drains="),
            "census tail does not print slot_drains"
        );
        assert!(
            leg.contains("W15_PARK_POLL_BOUND"),
            "park poll bound constant missing"
        );
    }

    /// The w17 instruments exist: the halt probe, the warn-site
    /// dump, and the rodata bound that closes the run.
    #[test]
    fn w17_instruments_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w17_halt_probe",
            "w17_halt_probe(&gmap, vcpu_cptr, &ioapic)",
            "W17_RODATA_WARN_BOUND",
            "w17_rodata_warns",
            "w17 ioapic:",
            "w17 task ",
            "w17 rodata bound:",
        ] {
            assert!(leg.contains(needle), "instrument {needle} missing");
        }
    }

    /// The lane doc and sidecar carry the claims the review
    /// re-derived (root causes verbatim, the drive-past chain, the
    /// census tail).
    #[test]
    fn docs_hold_claims() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "stale",
            "RDX",
            "w15_slot_drains",
            "w15_inj_in_flight",
            "W17_RODATA_WARN_BOUND",
            "x86/mm: Checking user space page tables",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor("kernel/logs/solo-integration/w17-producer-absence.cmd.txt");
        assert!(
            sidecar.contains("10e9f44862a17fbd9d47331a7a1850ff119389a71481f749f6e473cfb65b776f"),
            "lane sidecar lost the canonical sha"
        );
    }

    /// The review's own bookkeeping: doc US-ASCII with the verdict
    /// and finding ids, TRACK-U END row, lib.rs END decl + sorted
    /// admits, sidecar present, .gitignore negation.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(doc.contains("REVISE"), "review doc must carry the verdict");
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W17PA-REV-{n}")),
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
            last_row.starts_with("| w17-producer-absence-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w17_producer_absence;")
                || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar missing");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w17-producer-absence/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w17_producer_absence;"));
        assert!(successor_admits("| w17-producer-absence-rev |"));
    }

    // === C. Expected-red defect pins (assert the FIXED state) ===

    /// F-W17PA-REV-1 (m): `VCPU_REG_RDX = 0` on every reply
    /// truncates the door's own 64-bit answers -- `Lapic::read`
    /// returns `(icr_hi << 32) | low` for `LAPIC_ICR`,
    /// `tsc_deadline` for `LAPIC_TSCD`, `apic_base` for `APIC_BASE`,
    /// and the FS/GS base shadows are u64. Correct state: the reply
    /// writes `VCPU_REG_RDX = v >> 32` (so 32-bit answers still
    /// read EDX=0) -- and RAX takes `v` masked or truncated to its
    /// low half if the pair is to match architectural EDX:EAX.
    #[test]
    fn defect_m_w17pa_rev1_rdx_reply_shape() {
        let leg = read_anchor(LEG_RS);
        let arm = between(&leg, "msr_read_kind(msr)", "VCPU_RUN_EXIT_EPT_VIOLATION");
        let fixed = arm.contains("VCPU_REG_RDX, v >> 32")
            || arm.contains("VCPU_REG_RDX, (v >> 32)")
            || arm.contains("VCPU_REG_RDX, v.wrapping_shr(32)")
            || arm.contains("VCPU_REG_RDX, hi")
            || arm.contains("VCPU_REG_RDX, edx");
        assert!(
            fixed && !arm.contains("VCPU_REG_RDX, 0"),
            "F-W17PA-REV-1: the rdmsr reply still zeroes RDX \
             unconditionally -- modeled 64-bit replies (ICR pair, \
             TSCD, apic_base, fs/gs base) lose their EDX half; \
             write `v >> 32` so the pair restores"
        );
    }

    /// F-W17PA-REV-2 (m): at merged truth the W17 drain arm is
    /// unreachable -- the w16-pf top-of-loop `w15_inj_in_flight`
    /// arm intercepts the occupant before `w15_park_service`, and
    /// nothing inside the service call commits an inject. The
    /// drain census and the `halt_streak = 0` progress reset ride
    /// the dead arm. Correct state: exactly ONE `w15_inj_in_flight`
    /// arm in the park loop, and it carries resume +
    /// `w15_slot_drains` + the streak reset together.
    #[test]
    fn defect_m_w17pa_rev2_park_drain_single_arm() {
        let leg = read_anchor(LEG_RS);
        let park = between(&leg, "let mut polls = 0u64;", "if park_bound {");
        let arms = park.matches("if w15_inj_in_flight").count();
        assert_eq!(
            arms, 1,
            "F-W17PA-REV-2: the park loop still carries {arms} \
             in-flight arms -- the top arm intercepts the drain \
             while the counting arm is dead code; fold resume + \
             w15_slot_drains + the halt_streak reset into one arm"
        );
        let arm = between(park, "if w15_inj_in_flight", "let wake: Option");
        assert!(
            arm.contains("w15_resume_pending = true;")
                && arm.contains("w15_slot_drains += 1;")
                && arm.contains("halt_streak = 0;"),
            "F-W17PA-REV-2: the surviving drain arm does not count \
             the drain or declare progress"
        );
    }

    /// F-W17PA-REV-3 (n): `w17 task pid=` prints the packed
    /// `(tgid << 32) | pid` u64 under the name `pid` --
    /// `4294967297` for pid1. Correct state: the probe print names
    /// the pair (`tgid=` present beside `pid=`) or decodes it.
    #[test]
    fn defect_n_w17pa_rev3_task_pid_fields() {
        let leg = read_anchor(LEG_RS);
        let probe = between(&leg, "w17 task pid=", "fn w15_park_service");
        let named = probe.contains("tgid=")
            || probe.contains("pid=%u")
            || probe.contains("pid_lo")
            || probe.contains(">> 32");
        assert!(
            named,
            "F-W17PA-REV-3: `w17 task pid=` still prints the packed \
             (tgid << 32) | pid pair as one u64 -- name both fields"
        );
    }
}
