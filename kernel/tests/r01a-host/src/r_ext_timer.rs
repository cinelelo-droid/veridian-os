//! EXT-TIMER: corrected production products and preserved kernel/spec witnesses.
//! Re-aim (w25-tmr6-fixes): F-TMR-6 is now fixed in kernel/src
//! (branch feat/w25-tmr6-fixes); defect_m_tmr_6 goes live -- the
//! fixed-state assertions live in
//! kernel/tests/r01a-host/src/r_w25_tmr6_fixes.rs. F-TMR-7 also
//! closed (heal, integrator, w25-irq-delivery-fixes union tip): the
//! F-IRQ-7 recipient-isolation fix landed on the same product -- the
//! re-derived F-TMR-7 timer recipient product now reports 4 states;
//! 3 transitions; 0 violations and defect_m_tmr_7 goes live.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};
    const BASE: &str = "11ce31ceac1a6cb78b05f5a19b6a237e77c067fc";
    const SOURCE_HEAD: &str = "43a32475c13a2c72c928c1f5ff10bcdc5b076b50";
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn identity() {
        for (path, compiled) in [
            (
                "vmm_smoke/src/boot/consumer.rs",
                include_str!("../../../../vmm_smoke/src/boot/consumer.rs"),
            ),
            (
                "vmm_smoke/src/boot/rtc.rs",
                include_str!("../../../../vmm_smoke/src/boot/rtc.rs"),
            ),
            (
                "vmm_smoke/src/boot/pit.rs",
                include_str!("../../../../vmm_smoke/src/boot/pit.rs"),
            ),
            (
                "vmm_smoke/src/boot/ioapic_guest.rs",
                include_str!("../../../../vmm_smoke/src/boot/ioapic_guest.rs"),
            ),
            (
                "vmm_smoke/src/linux_leg.rs",
                include_str!("../../../../vmm_smoke/src/linux_leg.rs"),
            ),
            (
                "kernel/src/guest_apic.rs",
                include_str!("../../../src/guest_apic.rs"),
            ),
            (
                "kernel/src/vm/guest_apic_runtime.rs",
                include_str!("../../../src/vm/guest_apic_runtime.rs"),
            ),
            ("kernel/src/vm.rs", include_str!("../../../src/vm.rs")),
            (
                "kernel/src/cap/space.rs",
                include_str!("../../../src/cap/space.rs"),
            ),
            (
                "kernel/src/arch/x86_64/vmxrun.rs",
                include_str!("../../../src/arch/x86_64/vmxrun.rs"),
            ),
        ] {
            assert_eq!(compiled, source(path), "production source identity: {path}");
        }
    }
    fn report() -> &'static str {
        static REPORT: OnceLock<String> = OnceLock::new();
        REPORT.get_or_init(|| {
            identity();
            let repo = root();
            let out = repo.join("target/ext-timer-products");
            let _generator_turn = crate::source_pins::generator_turn();
            let result = Command::new("python3")
                .arg(repo.join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(&repo)
                .arg("--harness")
                .arg(&repo)
                .arg("--out")
                .arg(&out)
                .arg("--timer")
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "production execution: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let compiler = fs::read_to_string(out.join("production-executed.rs")).unwrap();
            let runtime = source("kernel/src/vm/guest_apic_runtime.rs");
            let start = runtime.find("        0x320 => {").unwrap();
            // A 0x300 range-check arm also sits ABOVE 0x320, so the end
            // anchor must be searched after the start; a plain find()
            // from 0 slices backwards and panics.
            let end = start
                + runtime[start..]
                    .find("        0x300 if matches!")
                    .expect("0x300 arm after the 0x320 body");
            assert!(
                compiler.contains(&runtime[start..end]),
                "modified runtime timer-write body"
            );
            let extractor = source("docs/verification/interrupt_projection.py");
            assert!(extractor.contains("assert body in code"));
            assert!(compiler.contains("pm_tests/virtq_graph_products.rs"));
            assert!(compiler.contains("timer_products.rs"));
            let stdout = String::from_utf8(result.stdout).unwrap();
            print!("{stdout}");
            stdout
        })
    }
    fn counts(name: &str) -> (u64, u64, u64) {
        let line = report()
            .lines()
            .find(|l| l.starts_with(&format!("{name}: ")) && l.contains(" states;"))
            .unwrap();
        let n: Vec<u64> = line
            .split_once(": ")
            .unwrap()
            .1
            .split(';')
            .take(3)
            .map(|s| s.trim().split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        (n[0], n[1], n[2])
    }
    fn green() {
        identity();
        for (name, n) in [
            ("TMR deadline windows", (149797, 149796, 0)),
            ("TMR PIT debit", (12497, 12496, 0)),
            ("TMR RTC divider UIP", (99521, 99520, 0)),
            ("TMR source door composition", (18725, 18724, 0)),
            ("TMR two-vCPU deadlines HLT", (177157, 177156, 0)),
            ("TMR prior findings corrected DCR", (5, 4, 0)),
            ("TMR HZ absolute pacing", (10, 9, 0)),
        ] {
            assert_eq!(counts(name), n, "re-derived product {name}");
            assert!(report().contains(&format!(
                "{name}: 0 states cannot reach a terminal via safe edges"
            )));
        }
    }
    #[test]
    fn i1_no_early_deadline_and_absolute_hz() {
        green();
    }
    #[test]
    fn i2_arm_retirement_with_legal_overwrite() {
        green();
        assert_eq!(counts("SPEC I2 overwrite"), (2, 2, 1));
    }
    #[test]
    fn i3_raw_unsigned_wrap_semantics() {
        green();
        assert_eq!(counts("SPEC I3 unsigned wrap"), (2, 2, 1));
    }
    #[test]
    fn i4_per_cpu_deadline_hlt_and_legacy_refutation() {
        green();
        // heal (integrator, w25-irq-delivery-fixes union tip): the
        // F-IRQ-7 fix closed this product -- it re-derives 4 states /
        // 3 transitions / 0 violations (the designation step grew the
        // product one state); the refutation witness is discharged
        // by the fix itself.
        assert_eq!(counts("F-TMR-7 timer recipient"), (4, 3, 0));
    }
    #[test]
    fn i5_pit_rtc_due_after_debit_and_uip() {
        green();
    }
    #[test]
    fn i6_full_state_exact_prefix_determinism() {
        green();
        assert_eq!(counts("SPEC I6 omitted pending"), (2, 2, 1));
    }
    #[test]
    fn defect_m_tmr_1_deadline_count_registers() {
        green();
        assert_eq!(counts("F-TMR-1 count registers"), (3, 2, 0));
    }
    #[test]
    fn defect_m_tmr_2_mmio_zero_stops_count_timer() {
        green();
        assert_eq!(counts("F-TMR-2 MMIO zero stop"), (3, 2, 0));
    }
    #[test]
    fn defect_m_tmr_3_rtc_rate_aliases() {
        green();
        for name in ["F-TMR-3 RTC RS1", "F-TMR-3 RTC RS2"] {
            assert_eq!(counts(name), (4, 3, 0));
        }
    }
    #[test]
    fn defect_m_tmr_4_rate_change_preserves_divider_phase() {
        green();
        assert_eq!(counts("F-TMR-4 RTC rate phase"), (4, 3, 0));
    }
    #[test]
    fn defect_m_tmr_5_divider_reset_and_release_uip() {
        green();
        assert_eq!(counts("F-TMR-5 RTC divider reset"), (5, 4, 0));
    }
    #[test]
    fn defect_m_tmr_8_past_arm_latches_before_wrap() {
        green();
        assert_eq!(counts("F-TMR-8 past deadline arm"), (3, 2, 0));
    }
    /// Re-aim (w25-tmr6-fixes): F-TMR-6 fixed -- the kernel runtime
    /// ignores initial-count writes while the LVT timer is in
    /// deadline mode (Intel SDM), so the product re-derives zero
    /// violations and this pin goes live.
    #[test]
    fn defect_m_tmr_6_kernel_deadline_count_write_ignored() {
        identity();
        assert_eq!(counts("F-TMR-6 kernel count mode").2, 0);
    }
    #[test]
    fn defect_m_tmr_7_timer_delivers_only_to_its_cpu() {
        identity();
        assert_eq!(counts("F-TMR-7 timer recipient").2, 0);
    }
    #[test]
    fn production_body_identity_and_shared_engine() {
        green();
        assert!(source("kernel/tests/r01a-host/src/timer_products.rs")
            .contains("products::{Trace, prefixes}"));
        assert!(source("vmm_smoke/src/boot/consumer.rs")
            .contains("self.write_deadline_at(value, guest_tsc());"));
    }
    #[test]
    fn literal_source_scope_window() {
        let output = Command::new("git")
            .args([
                "diff",
                "--name-only",
                BASE,
                SOURCE_HEAD,
                "--",
                "kernel/src",
                "shared",
                "libveridian",
                "init/src",
            ])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(
            output.stdout.is_empty(),
            "frozen/loader bytes in implementation window"
        );
        assert!(source("kernel/tests/r01a-host/src/r_ext_timer.rs").is_ascii());
    }
    #[test]
    fn bookkeeping_successor_prefix_and_carrier_bound() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_timer\","));
        assert!(lib.contains("\"| ext-timer-correctness |\","));
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        assert!(last == "pub mod r_ext_timer;" || crate::successor_admits(last));
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        assert!(last.starts_with("| ext-timer-correctness |") || crate::successor_admits(last));
        for n in [
            "!kernel/logs/ext-timer-correctness/**/*.log",
            "!kernel/logs/ext-timer-correctness/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(n));
        }
        let sidecar = source("kernel/logs/ext-timer-correctness/cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
    }
}
