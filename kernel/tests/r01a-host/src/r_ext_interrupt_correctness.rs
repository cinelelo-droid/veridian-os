//! EXT-INTERRUPT: production-executed bounded proofs and explicit refutations.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};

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
                "vmm_smoke/src/boot/ioapic_guest.rs",
                include_str!("../../../../vmm_smoke/src/boot/ioapic_guest.rs"),
            ),
            (
                "vmm_smoke/src/boot/pit.rs",
                include_str!("../../../../vmm_smoke/src/boot/pit.rs"),
            ),
            (
                "kernel/src/guest_apic.rs",
                include_str!("../../../src/guest_apic.rs"),
            ),
            ("kernel/src/vm.rs", include_str!("../../../src/vm.rs")),
            (
                "kernel/src/arch/x86_64/vmxrun.rs",
                include_str!("../../../src/arch/x86_64/vmxrun.rs"),
            ),
            (
                "kernel/src/cap/space.rs",
                include_str!("../../../src/cap/space.rs"),
            ),
            (
                "vmm_smoke/src/linux_leg.rs",
                include_str!("../../../../vmm_smoke/src/linux_leg.rs"),
            ),
        ] {
            assert_eq!(
                compiled,
                source(path),
                "compiled/current production mismatch: {path}"
            );
        }
    }
    fn report() -> &'static str {
        static REPORT: OnceLock<String> = OnceLock::new();
        REPORT.get_or_init(|| {
            identity();
            let repo = root();
            let out = repo.join("target/ext-interrupt-products");
            let output = Command::new("python3")
                .arg(repo.join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(&repo)
                .arg("--harness")
                .arg(&repo)
                .arg("--out")
                .arg(&out)
                .output()
                .unwrap();
            let text = String::from_utf8(output.stdout).unwrap();
            print!("{text}");
            assert!(
                output.status.success(),
                "production compilation/execution failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let compiler = fs::read_to_string(out.join("production-executed.rs")).unwrap();
            let leg = source("vmm_smoke/src/linux_leg.rs");
            let start = leg
                .find("let want_vector = if lapic.pending_nmi()")
                .unwrap();
            let end = start
                + leg[start..]
                    .find("if let Some(vector) = want_vector {")
                    .unwrap();
            assert!(
                compiler.contains(leg[start..end].trim_end()),
                "edited production injection pick"
            );
            // The extractor appends complete source slices and verifies their
            // exact bytes in the compiler input before invoking rustc.
            let extractor = source("docs/verification/interrupt_projection.py");
            assert!(extractor.contains("assert body in code"));
            for path in [
                "boot/mod.rs",
                "kernel/src/guest_apic.rs",
                "pm_tests/virtq_graph_products.rs",
            ] {
                assert!(compiler.contains(path));
            }
            text
        })
    }
    fn counts(name: &str) -> (usize, u64, u64) {
        let line = report()
            .lines()
            .find(|l| l.starts_with(&format!("{name}: ")) && l.contains(" states;"))
            .unwrap();
        let numbers: Vec<u64> = line
            .split_once(": ")
            .unwrap()
            .1
            .split(';')
            .take(3)
            .map(|s| s.trim().split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        (numbers[0] as usize, numbers[1], numbers[2])
    }
    fn green() {
        identity();
        for (name, expected) in [
            ("IRQ IO edge composition", (37450, 37449, 0)),
            ("IRQ IO level unmask bound", (37450, 37449, 0)),
            ("IRQ timer composition", (55981, 55980, 0)),
            ("IRQ PIT composition", (15621, 15620, 0)),
            ("IRQ two-vCPU ICR entry composition", (82743, 82742, 0)),
            ("IRQ two-vCPU complete retry schedules", (9871, 9870, 0)),
            ("IRQ production arbitration", (37450, 37449, 0)),
            ("F-IRQ-5 complete divide decode", (33, 32, 0)),
        ] {
            assert_eq!(
                counts(name),
                expected,
                "re-derived production product {name}"
            );
            assert!(report().contains(&format!(
                "{name}: 0 states cannot reach a terminal via safe edges"
            )));
        }
    }
    #[test]
    fn i1_edge_token_conservation() {
        green();
    }
    #[test]
    fn i2_level_mask_coalescing_with_eoi_refutation() {
        green();
        /* Re-aim (corr-w25-irq-delivery-fixes): F-IRQ-6 fixed -- the
           EOI->IOAPIC deassert bridge retires remote-IRR and
           retriggers the still-asserted level line, so the witness
           closes green at (4, 3, 0) with no I2 violation. */
        assert_eq!(counts("F-IRQ-6 missing level EOI bridge"), (4, 3, 0));
    }
    #[test]
    fn i3_acceptance_masks_and_guest_if_gate() {
        green();
        assert_eq!(counts("SPEC original mask invariant"), (4679, 4681, 3));
        assert!(
            report().contains("masking after acceptance does not recall a pending IRR request")
        );
    }
    #[test]
    fn i4_icr_isolation_with_legacy_door_refutation() {
        green();
        /* Re-aim (corr-w25-irq-delivery-fixes): F-IRQ-7 fixed -- the
           designate-kick isolates the IOAPIC physical destination, so
           the 26 leaked deliveries now fire on the named vCPU alone
           (26 fired edges, 0 violations) and the graph closes at
           (1563, 1562, 0). */
        assert_eq!(
            counts("F-IRQ-7 legacy VM door destination"),
            (1563, 1562, 0)
        );
    }
    #[test]
    fn i5_exact_prefix_double_execution() {
        green();
    }
    #[test]
    fn i6_no_vector_without_producer_witness() {
        green();
    }
    fn fixed(name: &str) {
        green();
        assert_eq!(counts(name), (3, 2, 0));
    }
    #[test]
    fn defect_f_irq_1_masked_timer_advances() {
        fixed("F-IRQ-1 masked countdown");
    }
    #[test]
    fn defect_f_irq_2_accepted_vector_is_immutable() {
        fixed("F-IRQ-2 accepted vector");
    }
    #[test]
    fn defect_f_irq_3_pit_mode2_out_pulse() {
        fixed("F-IRQ-3 PIT rate OUT");
    }
    #[test]
    fn defect_f_irq_4_level_mask_cycle_cannot_duplicate() {
        fixed("F-IRQ-4 level mask cycle");
    }
    #[test]
    fn defect_f_irq_5_divisor_uses_architectural_bits() {
        fixed("F-IRQ-5 divide selector");
    }
    #[test]
    fn defect_f_irq_6_eoi_must_retrigger_asserted_level() {
        identity();
        assert_eq!(counts("F-IRQ-6 missing level EOI bridge").2, 0);
    }
    #[test]
    fn defect_f_irq_7_ioapic_must_not_inject_on_sibling() {
        identity();
        assert_eq!(counts("F-IRQ-7 legacy VM door destination").2, 0);
    }
    #[test]
    fn machinery_wired_production_identity() {
        green();
        let lapic = source("vmm_smoke/src/boot/consumer.rs");
        assert!(lapic.contains("self.tick_at(guest_tsc());"));
        let graph = source("kernel/tests/r01a-host/src/interrupt_products.rs");
        assert!(graph.contains("I5 unequal exact-prefix executions"));
        assert!(graph.contains("projection::io_drain"));
        assert!(graph.contains("bus.local[cpu].take(flags, 0)"));
        let leg = source("vmm_smoke/src/linux_leg.rs");
        assert!(leg.contains("let pit_edges = pit.advance(pit::PIT_TICKS_PER_EXIT)"));
        assert!(leg.contains("let _ = ioapic.take_pending();"));
    }
    #[test]
    fn bookkeeping_successor_hatch() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_interrupt_correctness\","));
        assert!(lib.contains("\"| ext-interrupt-correctness |\","));
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        // heal (integrator): keep the `pub mod ` prefix so the
        // hatch's MODS-admission path sees the declared form (same
        // heal class as r_ext_cap_rights); successor decls moved the
        // last decl off this lane's own.
        let label = last.trim_end_matches(';');
        assert!(label == "pub mod r_ext_interrupt_correctness" || crate::successor_admits(label));
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        assert!(
            tracker
                .lines()
                .any(|l| l.starts_with("| ext-interrupt-correctness |"))
        );
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        let row = format!("| {} |", last.split('|').nth(1).unwrap().trim());
        assert!(row == "| ext-interrupt-correctness |" || crate::successor_admits(&row));
        for n in [
            "!kernel/logs/ext-interrupt-correctness/**/*.log",
            "!kernel/logs/ext-interrupt-correctness/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(n));
        }
    }
    #[test]
    fn carrier_and_census_bound_is_explicit() {
        let sidecar = source("kernel/logs/ext-interrupt-correctness/cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
        let graph = source("kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs");
        assert!(
            graph.find("if let Some(reason) = violation").unwrap()
                < graph.find("println!(\"WITNESS").unwrap()
        );
    }
}
