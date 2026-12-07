//! EXT-ENUM: production filter/dispatch execution on the existing ext BFS.
//! Re-aim (w25-enum6-fixes): F-ENUM-6 is fixed in vmm_smoke's LAPIC
//! register model (branch fix/w25-enum6-fixes) -- the read-only
//! x2APIC VERSION register (0x803) drops guest stores the way every
//! non-binding write on the file is dropped, so the architected
//! reset value always reads back and the product proves the
//! corrected state (4 states, 3 transitions, 0 violations, no
//! WITNESS edge). The expected-red corrected-state pin goes live
//! renamed f_enum_6_fixed_*; fixed-state detail lives in
//! r_w25_enum6_fixes.rs.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};
    // Re-aim (ext-cpuid-msr union): literal scope is relative to the new
    // integration parent; original a742a967d witnesses remain immutable.
    /* Re-anchor (s06-l8): 2dcf8d5d -> 5c793c97f. The old anchor predates 91
     * scoped file changes on the integration lineage, so the frozen-scope
     * diff could never be empty. 5c793c97f is this lane's base (worktree
     * reflog) and the lane adds no scoped file. */
    const BASE: &str = "5c793c97ff9d466d57f62a92bc84e864220d3ae6";
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(root())
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
    fn body(text: &str, needle: &str) -> String {
        let start = text.find(needle).unwrap();
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed production item {needle}")
    }
    fn identity() {
        for (path, compiled) in [
            (
                "vmm_smoke/src/boot/consumer.rs",
                include_str!("../../../../vmm_smoke/src/boot/consumer.rs"),
            ),
            (
                "vmm_smoke/src/boot/enumeration.rs",
                include_str!("../../../../vmm_smoke/src/boot/enumeration.rs"),
            ),
            (
                "vmm_smoke/src/boot/smp.rs",
                include_str!("../../../../vmm_smoke/src/boot/smp.rs"),
            ),
            (
                "vmm_smoke/src/linux_leg.rs",
                include_str!("../../../../vmm_smoke/src/linux_leg.rs"),
            ),
            (
                "vmm_smoke/src/linux_leg/smp_entry.rs",
                include_str!("../../../../vmm_smoke/src/linux_leg/smp_entry.rs"),
            ),
            (
                "kernel/src/arch/x86_64/vmx.rs",
                include_str!("../../../src/arch/x86_64/vmx.rs"),
            ),
            (
                "kernel/src/arch/x86_64/svm.rs",
                include_str!("../../../src/arch/x86_64/svm.rs"),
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
            let out = repo.join("target/ext-cpuid-msr-policy-products");
            let _generator_turn = crate::source_pins::generator_turn();
            let result = Command::new("python3")
                .arg(repo.join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(&repo)
                .arg("--harness")
                .arg(&repo)
                .arg("--out")
                .arg(&out)
                .arg("--enum")
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "production execution: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let compiler = fs::read_to_string(out.join("production-executed.rs")).unwrap();
            for (path, needles) in [
                (
                    "vmm_smoke/src/linux_leg.rs",
                    [
                        "Some(HostDuty::AnswerCpuid) => {",
                        "Some(HostDuty::EmulateMsr) => {",
                    ],
                ),
                (
                    "vmm_smoke/src/linux_leg/smp_entry.rs",
                    ["VCPU_RUN_EXIT_CPUID => {", "VCPU_RUN_EXIT_MSR => {"],
                ),
            ] {
                for needle in needles {
                    assert!(
                        compiler.contains(&body(&source(path), needle)),
                        "changed carrier arm {path}:{needle}"
                    );
                }
            }
            for (path, needle) in [
                (
                    "kernel/tests/r01a-host/src/interrupt_products.rs",
                    "pub(crate) struct Trace {",
                ),
                (
                    "kernel/tests/r01a-host/src/interrupt_products.rs",
                    "pub(crate) fn prefixes(",
                ),
                ("kernel/src/arch/x86_64/vmx.rs", "fn w15_msr_bitmap_pass("),
                (
                    "kernel/src/arch/x86_64/vmx.rs",
                    "pub(crate) fn efer_wrmsr_illegal(",
                ),
                ("kernel/src/arch/x86_64/svm.rs", "pub fn intercept_msr("),
            ] {
                assert!(
                    compiler.contains(&body(&source(path), needle)),
                    "changed production/shared item {needle}"
                );
            }
            for needle in [
                "pm_tests/virtq_graph_products.rs",
                "boot/mod.rs",
                "enumeration_products.rs",
            ] {
                assert!(compiler.contains(needle));
            }
            assert!(
                source("docs/verification/interrupt_projection.py").contains("assert body in code")
            );
            let stdout = String::from_utf8(result.stdout).unwrap();
            print!("{stdout}");
            stdout
        })
    }
    fn counts(name: &str) -> Vec<(u64, u64, u64)> {
        report()
            .lines()
            .filter(|l| l.starts_with(&format!("{name}: ")) && l.contains(" states;"))
            .map(|l| {
                let n: Vec<u64> = l
                    .split_once(": ")
                    .unwrap()
                    .1
                    .split(';')
                    .take(3)
                    .map(|s| s.split_whitespace().next().unwrap().parse().unwrap())
                    .collect();
                (n[0], n[1], n[2])
            })
            .collect()
    }
    fn green(name: &str, states: u64, transitions: u64) {
        assert_eq!(
            counts(name),
            vec![(states, transitions, 0); 3],
            "three compiler modes {name}"
        );
    }
    #[test]
    fn i1_claimed_domain_and_indexed_termination() {
        green("ENUM CPUID contract I1 I2 I4 I6", 1961, 1960);
    }
    #[test]
    fn i2_exact_documented_capability_subset() {
        green("ENUM CPUID contract I1 I2 I4 I6", 1961, 1960);
        let table = source("vmm_smoke/src/boot/enumeration.rs");
        for machinery in [
            "native SSE3",
            "native FSGSBASE",
            "kernel VMCS SYSENTER swap",
            "MCE/MCA/MTRR/PAT",
        ] {
            assert!(table.contains(machinery));
        }
        assert!(report().contains("real native MSR reads and instruction support=not-run"));
    }
    #[test]
    fn i3_total_msr_classes_and_write_mask() {
        green("ENUM SVM MSRPM all 24576 indexes", 169, 168);
        green("ENUM classes all 16384 indexes", 57, 56);
        green("ENUM bitmap all 16384 indexes", 169, 168);
        green("ENUM APIC_BASE masked policy", 313, 312);
        green("ENUM EFER legality classes", 293, 292);
        green("ENUM fallback policy I3 I4 I5 I6", 778, 777);
    }
    #[test]
    fn i4_architected_topology_and_per_cpu_state_exceptions() {
        green("ENUM CPUID contract I1 I2 I4 I6", 1961, 1960);
        assert_eq!(counts("SPEC-ENUM-1 raw symmetry"), vec![(3, 3, 1); 2]);
        assert!(report().contains("SPEC-ENUM-2 address widths: phys=40 virt=48"));
    }
    #[test]
    fn i5_four_slot_two_domain_isolation() {
        green("ENUM MSR live state I3 I5 I6", 1555, 1554);
    }
    #[test]
    fn i6_exact_prefix_replay_and_ordering() {
        green("ENUM MSR live state I3 I5 I6", 1555, 1554);
        green("ENUM CPUID contract I1 I2 I4 I6", 1961, 1960);
        let shared = source("kernel/tests/r01a-host/src/interrupt_products.rs");
        assert!(body(&shared, "pub(crate) fn prefixes(")
            .contains("let (second, _, _) = execute(&next)"));
    }
    #[test]
    fn defect_m_enum_1_nonzero_leaf7_subleaves_are_zero() {
        green("F-ENUM-1 indexed leaf7", 3, 2);
    }
    #[test]
    fn defect_m_enum_2_fs_gs_reads_use_live_image() {
        green("F-ENUM-2 FS GS live read", 4, 3);
    }
    #[test]
    fn defect_m_enum_3_efer_read_observes_evolved_lma() {
        green("F-ENUM-3 EFER LMA live read", 4, 3);
    }
    #[test]
    fn defect_m_enum_4_ap_fallback_matches_bsp() {
        green("F-ENUM-4 AP fallback symmetry", 3, 2);
    }
    #[test]
    fn defect_m_enum_5_zero_drop_facilities_not_advertised() {
        green("F-ENUM-5 absent MSR facilities", 3, 2);
    }
    /// Re-aim (w25-enum6-fixes): the EXPECTED-RED corrected-state pin
    /// is now live -- the LAPIC register model drops the VERSION
    /// store, so the corrected product reports zero violations and
    /// no read-only-overlap witness in every compiler mode.
    #[test]
    fn f_enum_6_fixed_read_only_x2apic_version_never_mutates() {
        green("F-ENUM-6 APIC read-only overlap", 4, 3);
        assert!(
            !report().contains("WITNESS F-ENUM-6"),
            "corrected state still emits a read-only-overlap witness"
        );
    }
    #[test]
    fn defect_m_enum_7_large_topology_subleaf_terminates() {
        assert_eq!(counts("F-ENUM-7 topology terminator"), vec![(3, 2, 0); 2]);
    }
    #[test]
    fn defect_m_enum_8_intel_reserved_extended_bits_are_zero() {
        green("F-ENUM-8 Intel reserved extended bits", 3, 2);
    }
    #[test]
    fn source_scope_excludes_sibling_mechanisms_and_kernel_abi() {
        assert!(git(&[
            "diff",
            BASE,
            "--",
            "kernel/src",
            "shared",
            "libveridian",
            "init/src",
            "vmm_smoke/src/event_injection.rs",
            "vmm_smoke/src/virtio",
            "vmm_smoke/src/pt"
        ])
        .is_empty());
        for (path, needle) in [
            ("vmm_smoke/src/linux_leg.rs", "Some(HostDuty::EmulateMsr) => {"),
            (
                "vmm_smoke/src/linux_leg/smp_entry.rs",
                "VCPU_RUN_EXIT_MSR => {",
            ),
        ] {
            let old = git(&["show", &format!("{BASE}:{path}")]);
            let new = source(path);
            assert_eq!(
                old.replacen(&body(&old, needle), "MSR_ARM", 1),
                new.replacen(&body(&new, needle), "MSR_ARM", 1),
                "non-MSR carrier bytes changed: {path}"
            );
        }
        let path = "vmm_smoke/src/boot/consumer.rs";
        let old = git(&["show", &format!("{BASE}:{path}")]);
        let new = source(path);
        assert_eq!(
            old.replacen(&body(&old, "pub fn cpuid_result("), "CPUID_FILTER", 1),
            new.replacen(&body(&new, "pub fn cpuid_result("), "CPUID_FILTER", 1),
            "non-CPUID consumer bytes changed (including all LAPIC/timer code)"
        );
        let path = "vmm_smoke/src/boot/smp.rs";
        let old = git(&["show", &format!("{BASE}:{path}")]);
        let new = source(path);
        assert_eq!(
            old.replacen(&body(&old, "pub fn cpuid("), "CPUID_SMP", 1),
            new.replacen(&body(&new, "pub fn cpuid("), "CPUID_SMP", 1)
        );
    }
    #[test]
    fn preserved_shortest_witnesses_and_fence_measure() {
        let evidence = source("kernel/logs/ext-cpuid-msr-policy/products-base.log");
        for n in 1..=8 {
            assert!(evidence.contains(&format!("WITNESS F-ENUM-{n}")));
        }
        let head = source("kernel/logs/ext-cpuid-msr-policy/elf-head.log");
        let base = source("kernel/logs/ext-cpuid-msr-policy/elf-base.log");
        for log in [&head, &base] {
            assert!(log.contains("load-pages=189 stack-pages=18 DDENV-pages=1 demand=208"));
            assert!(log.contains("fits=True"));
        }
        assert!(head.contains("PT_LOAD-delta=0"));
    }
    #[test]
    fn bookkeeping_and_honest_carrier_bound() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        for n in [
            "\"r_ext_cpuid_msr_policy\",",
            "\"| ext-cpuid-msr |\",",
            "pub mod r_ext_cpuid_msr_policy;",
        ] {
            assert!(lib.contains(n));
        }
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        assert!(last == "pub mod r_ext_cpuid_msr_policy;" || crate::successor_admits(last));
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        assert!(last.starts_with("| ext-cpuid-msr |") || crate::successor_admits(last));
        for n in [
            "!kernel/logs/ext-cpuid-msr-policy/**/*.log",
            "!kernel/logs/ext-cpuid-msr-policy/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(n));
        }
        let sidecar = source("kernel/logs/solo-integration/ext-cpuid-msr-policy.cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
    }
}
