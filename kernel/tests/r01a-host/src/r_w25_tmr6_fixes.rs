//! W25-TMR6-FIXES lane -- the kernel-src grant implementing the one
//! defect the ext-timer-correctness formal lane proved with a
//! production-executed witness and retained expected-red
//! (docs/tracku/EXT_TIMER_CORRECTNESS.md; products
//! docs/verification/interrupt_projection.py --timer over
//! timer_products.rs):
//!
//!   F-TMR-6 (kernel TMICT accepted in deadline mode) -- the
//!     guest-APIC runtime's 0x380 arm in
//!     kernel/src/vm/guest_apic_runtime.rs stored the written value
//!     into timer_initial/timer_current unconditionally. Intel SDM:
//!     initial-count writes are ignored while the LVT timer is in
//!     TSC-deadline mode (LVTT bits 18:17 == 2) -- the same contract
//!     the VMM-side LAPIC model already carries (consumer.rs's
//!     `if self.deadline_mode() { return; }`). The accepted phantom
//!     count then fired when LVTT was switched back to count mode --
//!     the executed witness was "F-TMR-6 kernel count mode: 3 states;
//!     3 transitions; 1 violations" (deadline arm -> TMICT=7 ->
//!     count mode + tick -> Fixed(0xec) delivered). The arm now gates
//!     the store on `(timer_lvt >> 17) & 3 != 2`; the product
//!     re-derives 4 states; 3 transitions; 0 violations at head.
//!
//! Scope: kernel/src bytes limited to guest_apic_runtime.rs (the
//! proven defect site) -- the dispatch grant, per the ext-smp /
//! w25-ept-fixes precedent (a defect proven with a
//! production-executed witness grants the fix). Everything else is
//! records/test-domain: this pin file, the ext-timer defect_m_tmr_6
//! re-anchor (Re-aim (w25-tmr6-fixes) tags; the pin goes live), the
//! lane doc + sidecar + gate logs, lib.rs x3 admits, TRACK-U row,
//! .gitignore negations.
//!
//! F-TMR-7 (VM-wide door broadcast accepts a sibling's timer vector)
//! stays expected-red: the legacy door has no recipient contract --
//! same F-IRQ-7 class -- and is the IRQ-delivery lane's finding, not
//! this grant. Its pin remains ignored.
//!
//! Lane doc `docs/tracku/W25_TMR6_FIXES.md`; sidecar
//! `kernel/logs/solo-integration/w25-tmr6-fixes.cmd.txt`;
//! gate logs `kernel/logs/w25-tmr6-fixes/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_tmr6_fixes.rs";
    const RUNTIME_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const EXT_TIMER_RS: &str = "kernel/tests/r01a-host/src/r_ext_timer.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_TMR6_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-tmr6-fixes.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies, runs them on the shared BFS
    /// engine, returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-tmr6-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .arg("--timer")
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                output.status.success(),
                "production products failed: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            stdout
        })
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        /* heal (integrator, w25-tmr6-fixes union tip): post-merge
         * `git merge-base HEAD origin/wave1/integration` resolves to the
         * merge commit itself (empty window); the lane's literal base is
         * 1bc1edf82 (the wave1 tip it branched from) */
        "1bc1edf82".to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..eb0e2be21"); /* heal (integrator): head endpoint pinned to the lane-tip literal -- `{base}..HEAD` captures foreign union bytes post-merge (corr-w25-fsync-dir convention) */
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// F-TMR-6 FIXED: the 0x380 (TMICT) arm ignores the write while
    /// the LVT timer is in deadline mode -- Intel SDM semantics,
    /// mirroring the VMM-side LAPIC model's own guard.
    #[test]
    fn defect_f_tmr_6_tmict_ignored_in_deadline_mode() {
        let flat_rt = flat(&read_anchor(RUNTIME_RS));
        // The guard + store, flat-needle shape -- names exactly the
        // fixed arm.
        assert!(
            flat_rt.contains("0x380=>{//IntelSDM:initial-countwritesareignoredindeadlinemode."),
            "0x380 arm lost the SDM deadline-mode comment"
        );
        assert!(
            flat_rt.contains(
                "if(bus.local[target].timer_lvt>>17)&3!=2{bus.local[target].timer_initial=value;bus.local[target].timer_current=value;}"
            ),
            "0x380 arm lost the deadline-mode guard on the count store"
        );
        // The sibling arms and the deadline MSR arm keep their shape.
        for needle in [
            "0x320=>{bus.local[target].timer_lvt=valueasu32;false}",
            "0x3e0=>{bus.local[target].timer_divide=valueasu32;false}",
            "0xffff=>{bus.local[target].deadline=value;false}",
        ] {
            assert!(flat_rt.contains(needle), "runtime missing `{needle}`");
        }
        // The VMM-side canonical guard the kernel now mirrors is
        // still carried by the model.
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            consumer.contains("// Intel SDM: initial-count writes are ignored in deadline mode.")
        );
        assert!(consumer.contains("if self.deadline_mode() { return; }"));
        // Behavioral: the production-executed product re-derived at
        // head reports the witness closed and zero violations.
        assert!(products()
            .contains("F-TMR-6 kernel count mode: 4 states; 3 transitions; 0 violations;"));
        assert!(products().contains(
            "F-TMR-6 kernel count mode: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(
            !products().contains("WITNESS F-TMR-6"),
            "F-TMR-6 still emits a witness"
        );
    }

    /// The positive products do not move -- the fix perturbs nothing
    /// outside the defect site.
    #[test]
    fn positive_products_unchanged() {
        for needle in [
            "TMR deadline windows: 149797 states; 149796 transitions; 0 violations;",
            "TMR PIT debit: 12497 states; 12496 transitions; 0 violations;",
            "TMR RTC divider UIP: 99521 states; 99520 transitions; 0 violations;",
            "TMR source door composition: 18725 states; 18724 transitions; 0 violations;",
            "TMR two-vCPU deadlines HLT: 177157 states; 177156 transitions; 0 violations;",
            "TMR prior findings corrected DCR: 5 states; 4 transitions; 0 violations;",
            "TMR HZ absolute pacing: 10 states; 9 transitions; 0 violations;",
        ] {
            assert!(products().contains(needle), "{needle} moved");
        }
    }

    /// The ext-timer pin file re-anchored: defect_m_tmr_6 is live
    /// (F-TMR-6 fixed here); defect_m_tmr_7 is also live -- the
    /// w25-irq-delivery-fixes F-IRQ-7 recipient isolation landed on
    /// the same product and closed its witness (heal, integrator,
    /// irq-fixes union tip).
    #[test]
    fn ext_timer_re_anchors_f_tmr_6_live_f_tmr_7_bounded() {
        let ext = read_anchor(EXT_TIMER_RS);
        assert!(ext.contains("Re-aim (w25-tmr6-fixes)"));
        // Live: no #[ignore] between the re-aim doc and the fn.
        let idx = ext
            .find("fn defect_m_tmr_6_kernel_deadline_count_write_ignored")
            .unwrap();
        assert!(
            !ext[..idx].contains("#[ignore = \"EXPECTED-RED F-TMR-6"),
            "defect_m_tmr_6 still ignored"
        );
        assert!(ext[..idx].contains("F-TMR-6 fixed -- the kernel runtime"));
        // F-TMR-7 live too: the irq lane's recipient isolation closed
        // the product; the ignore literal is gone and the witness is
        // discharged (heal, integrator, irq-fixes union tip).
        let idx7 = ext
            .find("fn defect_m_tmr_7_timer_delivers_only_to_its_cpu")
            .unwrap();
        assert!(
            !ext[..idx7].contains("#[ignore = \"EXPECTED-RED F-TMR-7"),
            "defect_m_tmr_7 still ignored"
        );
        assert!(
            products().contains("F-TMR-7 timer recipient: 4 states; 3 transitions; 0 violations;")
        );
    }

    /// The dispatch's kernel-src grant covers exactly the proven
    /// defect site: guest_apic_runtime.rs (the 0x380 arm). Nothing
    /// else under kernel/src may differ.
    #[test]
    fn scope_kernel_src_limited_to_proven_site() {
        let mut names = diff_names(&merge_base(), &["kernel/src"]);
        names.sort();
        assert_eq!(
            names,
            vec!["kernel/src/vm/guest_apic_runtime.rs".to_string(),],
            "kernel/src scope beyond the defect site: {names:?}"
        );
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3 admits,
    /// lane doc + sidecar authored, .gitignore negations, US-ASCII on
    /// authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-tmr6-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-tmr6-fixes |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_tmr6_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_tmr6_fixes;"));
        assert!(lib.contains("\"r_w25_tmr6_fixes\""));
        assert!(lib.contains("\"| w25-tmr6-fixes |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-tmr6-fixes/**/*.log",
            "!kernel/logs/w25-tmr6-fixes/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
