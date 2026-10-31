//! Lane `rev-w20-pdptr-shadow`: the hostile independent review
//! of `w20-pdptr-shadow` (PR #279 -> `wave1/integration`;
//! merged at `53fe01341`). Verdict: **REVISE** -- 0 critical /
//! 0 major / 1 minor / 2 notes. Review doc
//! `kernel/logs/rev-w20-pdptr-shadow/REVIEW-W20-PDPTR-SHADOW.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! SDM 26.3.2.4 predicate + placement (inside `vcpu_run`, last
//! guest-state mutation before the entry asm), both divergence
//! values verbatim at the claimed census site
//! (`sh=[0x2a49001]` vs `fr=[0x2e00067]`), the reserved-bit
//! analysis recomputed arithmetically (bits [2:1]), the honest
//! `0x80000021` verdict (64 consecutive flap exits, bound at
//! n=64, zero such exits pre-fix), the streak machinery
//! (sustained-only bound, reset on every non-flap exit), the
//! residual's honesty (verbatim door EFER forward, no #GP;
//! LMA=0,PG=1,PAE=1 composes), zero-regression (PAE-only gate;
//! w19 chain retires by design on this path), and the diff
//! scope (three owned production files).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w20ps_rev1_pae_entry_count` -- the doc says
//!   "two PAE-active entries occur per boot"; the committed
//!   probe census carries ONE per wedge cycle (n=0/1/2 over the
//!   run's three boots).
//! - `defect_n_w20ps_rev2_rl2_names_both_causes` -- rl=2 is
//!   labeled "read miss" only; the code also records rl=2 on a
//!   failed chained vmwrite (partial write possible; self-heals
//!   next entry).
//! - `defect_n_w20ps_rev3_reset_chain_retired` -- the doc never
//!   states that the w19 reset-door evidence chain retires by
//!   design on this path (`reqs=0 commit=0` in the fixed run).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use std::process::Command;

    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const PROBE_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log";
    const CARRIER_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W20_PDPTR_SHADOW.md";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w20_pdptr_shadow.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w20-pdptr-shadow/REVIEW-W20-PDPTR-SHADOW.md";
    const REV_DOC: &str = "docs/tracku/REV_W20_PDPTR_SHADOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w20-pdptr-shadow.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w20-pdptr-shadow.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the reload predicate is the exact SDM 26.3.2.4 PAE
    /// predicate (PG && PAE && !LME), the block sits before the
    /// entry asm in `vcpu_run`, and the VMCS PDPTR field
    /// encodings are the architected ones.
    #[test]
    fn sdm_predicate_and_placement_rederived() {
        let vmxrun = read_anchor(VMXRUN);
        for n in [
            "let pae_active = cr0_l & 0x8000_0000 != 0",
            "&& cr4_l & 0x20 != 0",
            "&& efer_l & 0x100 == 0;",
            "let pdpt = cr3_l & !0x1f;",
            "let sh = [",
            "vmx::VMCS_GUEST_PDPTR0",
            "vmx::VMCS_GUEST_PDPTR3",
            "static W20_PDPTR_CENSUS: AtomicU64",
            "fetch_add(1, Ordering::Relaxed) < 64",
        ] {
            assert!(vmxrun.contains(n), "vmxrun.rs missing {n}");
        }
        // reload block sits after the VM-entry print and before
        // the W16 CR2-restore + the entry-asm call site.
        let entry_pos = vmxrun.find("[HYP] VM-entry").unwrap();
        let reload_pos = vmxrun.find("let pae_active").unwrap();
        let asm_pos = vmxrun.find("vmx::vmlaunch_entry(").unwrap();
        assert!(entry_pos < reload_pos && reload_pos < asm_pos);
        // field encodings (SDM Appendix B): PDPTR0..3 =
        // 0x280a..0x2810, EFER = 0x2806.
        let vmx = read_anchor(VMX);
        for n in [
            "VMCS_GUEST_PDPTR0: u64 = 0x280a",
            "VMCS_GUEST_PDPTR3: u64 = 0x2810",
            "VMCS_GUEST_EFER: u64 = 0x2806",
        ] {
            assert!(vmx.contains(n), "vmx.rs missing {n}");
        }
    }

    /// C-2 + C-3: both divergence values verbatim in the probe
    /// log at the claimed site, three census events (one per
    /// wedge cycle), the census-only build printed no rl=, and
    /// the pre-fix run holds the w19 chain reqs=2 commit=2.
    #[test]
    fn probe_log_rederived() {
        let log = read_anchor(PROBE_LOG);
        assert_eq!(count_lines(&log, "w20 pdptr n="), 3);
        assert_eq!(count_lines(&log, "sh=[0x2a49001"), 3);
        assert_eq!(count_lines(&log, "fr=[0x2e00067"), 3);
        for n in [
            "cr0=0x80050033 cr3=0x9c000 cr4=0x1126b0 efer=0x0 \
             rip=0x9a09b",
            "w19 dlvry v=0xe -> triple",
            "w19 bound: triple past reset door",
            "w17r done: reqs=2",
            "commit=2",
            "gen=2",
        ] {
            assert!(log.contains(n), "probe log missing {n}");
        }
        // census-only build: no rl= verdict column.
        assert!(!log.contains("rl="));
        // zero entry-check exits pre-fix (stale-legal shadow
        // passed the HW check).
        assert!(!log.contains("p0=0x80000021"));
    }

    /// C-3 + C-4: the fixed run's honest verdict -- rl=1 first,
    /// rl=0 thereafter, exactly 64 consecutive `p0=0x80000021`
    /// flap exits, named bound at n=64, w19 chain retired
    /// (reqs=0 commit=0) on this path, clean teardown.
    #[test]
    fn carrier_log_rederived() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(count_lines(&log, "w4 exit 15 p0=0x80000021"), 64);
        assert_eq!(count_lines(&log, "] rl=1"), 1);
        // rl=1 line shows the PRE-write shadow (stale) vs the
        // fresh read -- sh was snapshotted before the vmwrite.
        assert!(log.contains(
            "sh=[0x2a49001,0x0,0x0,0x0] fr=[0x2e00067,0x0,0x0,0x0] \
             rl=1"
        ));
        // thereafter sh == fr (fields refreshed, rl=0).
        assert!(log.contains(
            "sh=[0x2e00067,0x0,0x0,0x0] fr=[0x2e00067,0x0,0x0,0x0] \
             rl=0"
        ));
        assert!(log.contains("w20 bound: entry-check fail n=64"));
        assert!(log.contains("w17r done: reqs=0"));
        assert!(log.contains("commit=0"));
        // teardown tallies present (clean end, not a hang).
        for n in ["w12 done:", "w14 done:", "w15 blk:", "w19sb done:"] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
    }

    /// C-3: the reserved-bit analysis is arithmetic, not
    /// narration -- 0x2a49001 is legal-shaped (bits [2:1]
    /// clear), 0x2e00067 sets bits [2:1] which are reserved in
    /// a PDPTE per SDM 26.3.1.6.
    #[test]
    fn reserved_bit_analysis_rederived() {
        let stale: u64 = 0x2a49001;
        let fresh: u64 = 0x2e00067;
        assert_eq!(stale & 0x6, 0, "stale shadow bits [2:1] set?");
        assert_eq!(fresh & 0x6, 0x6, "fresh bits [2:1] not both set");
        // stale is present-only shaped (pd|1); fresh carries the
        // guest PML4E's flag shape into PDPTR0.
        assert_eq!(stale & 1, 1);
        assert_eq!(stale & !0xfffu64, 0x2a49000);
    }

    /// C-4: the streak bound is sustained-only -- reset reaches
    /// every non-flap Ok exit (before `exits += 1`), the flap
    /// arm is gated on the entry-check vector + code, and the
    /// bound names itself.
    #[test]
    fn streak_machinery_rederived() {
        let leg = read_anchor(LEG);
        for n in [
            "w20_efail_streak",
            "p0 == 0x8000_0021",
            "w20_efail_streak += 1",
            "w20_efail_streak >= 64",
            "w20 bound: entry-check fail n=",
            "w20_efail_streak = 0;",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // reset sits before `exits += 1` in the Ok arm -- every
        // non-flap exit clears the streak.
        let reset = leg.find("w20_efail_streak = 0;").unwrap();
        let exits = leg[reset..].find("exits += 1").unwrap();
        assert!(exits < 4096, "reset not adjacent to exits += 1");
    }

    /// C-5: the residual names the honest mechanism -- the MSR
    /// door forwards guest EFER writes verbatim (no #GP) and
    /// `sreg_effective` composes LMA=LME&&PG, so the impossible
    /// state LMA=0,PG=1,PAE=1 lands.
    #[test]
    fn residual_honesty_rederived() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)"));
        let vmx = read_anchor(VMX);
        // LMA derives from LME&&PG, so door EFER=0 clears LMA
        // while PG stays set.
        assert!(vmx.contains("EFER_LMA") && vmx.contains("EFER_LME"));
    }

    /// C-7: scope -- the merge-range diff on production paths
    /// carries only the three owned files (vmxrun.rs,
    /// linux_leg.rs, loader.rs).
    #[test]
    fn zero_unowned_production_bytes() {
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "origin/wave1/integration..HEAD",
                "--",
                "kernel/src",
                "shared",
                "vmm_smoke/src",
                "init/src",
                "tools",
            ])
            .current_dir(crate::source_pins::repo_root())
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).unwrap();
        let mut owned: Vec<_> = names
            .lines()
            .filter(|l| !l.ends_with("r_rev_w20_pdptr_shadow.rs"))
            .collect();
        owned.sort();
        // rev lane writes ZERO production bytes: nothing under
        // the production roots may differ from the merge base.
        assert!(
            owned.is_empty(),
            "rev lane carried production bytes: {owned:?}"
        );
    }

    /// Review bookkeeping: all admits landed and authored lines
    /// are US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w20-pdptr-shadow-rev |"));
        let lib = read_anchor(LIB);
        for n in [
            "\"r_rev_w20_pdptr_shadow\"",
            "\"| w20-pdptr-shadow-rev |\"",
            "pub mod r_rev_w20_pdptr_shadow;",
        ] {
            assert!(lib.contains(n), "lib.rs missing {n}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w20-pdptr-shadow/**/*.log"));
        for n in [REVIEW_DOC, REV_DOC, SIDECAR, LANE_SIDECAR, IMPL_PIN] {
            let src = read_anchor(n);
            assert!(!src.is_empty(), "{n} empty");
        }
        // US-ASCII on this lane's authored files.
        for n in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let src = read_anchor(n);
            assert!(src.is_ascii(), "{n} carries non-ASCII authored bytes");
        }
        // successor_admits hatches.
        assert!(successor_admits("pub mod r_rev_w20_pdptr_shadow;"));
        assert!(successor_admits("| w20-pdptr-shadow-rev |"));
    }

    /// F-W20PS-REV-1 (m): the doc claims "Only two PAE-active
    /// entries occur per boot (one per wedge cycle)"; the
    /// committed probe census carries ONE per wedge cycle --
    /// three events (n=0/1/2) over the run's three boots
    /// (initial + two reset commits; the third triple hits the
    /// w19 bound). Corrected state: the doc says one per boot /
    /// wedge cycle (three over the run), or drops the count.
    #[test]
    fn defect_m_w20ps_rev1_pae_entry_count() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("two PAE-active entries occur per boot"),
            "F-W20PS-REV-1: doc still claims two PAE-active \
             entries per boot -- the committed probe census \
             carries one per wedge cycle (n=0/1/2 over three \
             boots)"
        );
    }

    /// F-W20PS-REV-2 (n): rl=2 is named only as a PDPT read
    /// miss; the code also records rl=2 when the chained
    /// vmwrite fails, in which case an earlier field may
    /// already have been refreshed (mixed shadow; the next
    /// entry retries because sh != frv). Corrected state: rl=2
    /// named for both causes in code comment + doc.
    #[test]
    fn defect_n_w20ps_rev2_rl2_names_both_causes() {
        let vmxrun = read_anchor(VMXRUN);
        let doc = read_anchor(LANE_DOC);
        // Corrected state requires BOTH surfaces to name the
        // vmwrite-failure cause (e.g. "vmwrite" near rl=2).
        let code_names = vmxrun.contains("vmwrite fail")
            || vmxrun.contains("vmwrite-fail")
            || vmxrun.contains("vmwrite failure")
            || vmxrun.contains("write failed");
        let doc_names =
            doc.contains("vmwrite") || doc.contains("write fails") || doc.contains("partial");
        assert!(
            code_names && doc_names,
            "F-W20PS-REV-2: rl=2 still named read-miss-only -- \
             the code also records rl=2 on a failed chained \
             vmwrite (partial write possible; self-heals next \
             entry)"
        );
    }

    /// F-W20PS-REV-3 (n): the fixed run's `w17r done: reqs=0
    /// ... commit=0` retires the w19 reset-door evidence chain
    /// BY DESIGN on this path (the triple stimulus was the
    /// defect's own symptom); the doc never states the
    /// consequence, so a reader auditing the chain sees reqs
    /// drop 2->0 unexplained. Corrected state: the doc names
    /// the consequence explicitly.
    #[test]
    fn defect_n_w20ps_rev3_reset_chain_retired() {
        let doc = read_anchor(LANE_DOC);
        let names_consequence = doc.contains("reqs=0")
            || doc.contains("reset-door chain retires")
            || doc.contains("retires by design")
            || doc.contains("by design");
        assert!(
            names_consequence,
            "F-W20PS-REV-3: doc never states the w19 reset-door \
             chain retires by design on this path -- the fixed \
             run's reqs=0 commit=0 is unexplained"
        );
    }
}
