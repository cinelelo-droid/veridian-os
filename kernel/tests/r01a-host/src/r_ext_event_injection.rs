//! EXT-INJECTION: typed transactions and exact native kick/entry bodies.
//! Re-aim (w25-inj-fixes): F-INJ-2/3/4 are fixed in kernel/src (branch
//! devin/w25-inj-fixes) -- a valid IDT-vectoring word relatches the
//! interrupted legacy event, a blocked retry on a full tail re-parks
//! the vacated head slot instead of evicting an accepted element, and
//! `inject_dest` survives every kick consume until its inject commit.
//! The three expected-red corrected-state pins go live; the former
//! shortest-witness pin now asserts the corrected products. Fixed-state
//! detail lives in r_w25_inj_fixes.rs.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};
    const BASE: &str = "8f858235baedacc979a2a958ef005b2b9c6a5178";
    const SOURCE_HEAD: &str = "1fc66fa817c95f01fb663bb4ebe89185d317a5a6";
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
                "vmm_smoke/src/event_injection.rs",
                include_str!("../../../../vmm_smoke/src/event_injection.rs"),
            ),
            (
                "vmm_smoke/src/linux_leg.rs",
                include_str!("../../../../vmm_smoke/src/linux_leg.rs"),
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
            (
                "kernel/src/arch/x86_64/vmx.rs",
                include_str!("../../../src/arch/x86_64/vmx.rs"),
            ),
            (
                "kernel/src/vm/guest_apic_runtime.rs",
                include_str!("../../../src/vm/guest_apic_runtime.rs"),
            ),
            (
                "kernel/src/guest_apic.rs",
                include_str!("../../../src/guest_apic.rs"),
            ),
            (
                "shared/src/syscall_abi.rs",
                include_str!("../../../../shared/src/syscall_abi.rs"),
            ),
        ] {
            assert_eq!(compiled, source(path), "production source identity: {path}");
        }
    }
    fn body(text: &str, needle: &str) -> String {
        let start = text.find(needle).unwrap();
        let search = start
            + if needle.starts_with("if unsafe {") {
                needle.len()
            } else {
                0
            };
        let brace = search + text[search..].find('{').unwrap();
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
        panic!("unclosed production body")
    }
    fn report() -> &'static str {
        static REPORT: OnceLock<String> = OnceLock::new();
        REPORT.get_or_init(|| {
            identity();
            let repo = root();
            let out = repo.join("target/ext-event-injection-products");
            let _generator_turn = crate::source_pins::generator_turn();
            let result = Command::new("python3")
                .arg(repo.join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(&repo)
                .arg("--harness")
                .arg(&repo)
                .arg("--out")
                .arg(&out)
                .arg("--injection")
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
                    "kernel/src/vm.rs",
                    &[
                        "pub unsafe fn kick(vcpu:",
                        "pub fn take_inject_dest(&mut self)",
                        "VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI => {",
                    ] as &[&str],
                ),
                (
                    "kernel/src/arch/x86_64/vmxrun.rs",
                    &[
                        "if entry_failed && intr_info & (1u64 << 31) != 0",
                        "if !entry_failed {\n        let vectoring =",
                    ],
                ),
                (
                    "kernel/src/vm/guest_apic_runtime.rs",
                    &[
                        "pub struct Claim {",
                        "impl Claim {",
                        "impl Drop for Claim {",
                        "pub fn claim(",
                    ],
                ),
                ("vmm_smoke/src/linux_leg.rs", &["if p0 != 0 {"]),
            ] {
                for needle in needles {
                    assert!(
                        compiler.contains(&body(&source(path), needle)),
                        "extracted body modified: {path} {needle}"
                    );
                }
            }
            let vm = source("kernel/src/vm.rs");
            let gate = &vm[vm.find("            if latch.dying {").unwrap()..];
            let gate = &gate[..gate
                .find("            #[cfg(feature = \"guest-apic-bus\")]")
                .unwrap()];
            assert!(compiler.contains(gate), "generic kick gate modified");
            let cap = body(
                &source("kernel/src/cap/space.rs"),
                "pub(crate) fn vcpu_kick(",
            );
            assert!(
                compiler.contains(&cap[cap.find("let vm_id = vcpu.vm_id;").unwrap()..]),
                "designation door modified"
            );
            let run = source("kernel/src/arch/x86_64/vmxrun.rs");
            assert!(
                compiler.contains(
                    &run[run.find("let (inject_vector, exc, staged_slot)").unwrap()
                        ..run
                            .find("// W16 (pf-delivery): delivery-side census")
                            .unwrap()]
                ),
                "consume body modified"
            );
            for needle in [
                "vmm_smoke/src/event_injection.rs",
                "event_injection_products.rs",
                "interrupt_products.rs",
                "pm_tests/virtq_graph_products.rs",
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
            .map(|s| s.split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        (n[0], n[1], n[2])
    }
    fn green() {
        identity();
        for (name, expected) in [
            ("INJ typed transactions", (222223, 222222, 0)),
            ("INJ two-vCPU transactions", (90485, 90484, 0)),
            ("INJ class blocking windows", (6145, 6144, 0)),
            ("INJ event word census", (32769, 32768, 0)),
            ("INJ deep retry IRET replay", (81, 80, 0)),
            ("INJ native kick entry composition", (18725, 18724, 0)),
            ("INJ native refusal Claim retry", (43, 42, 0)),
            ("INJ native admissible reflections", (16, 15, 0)),
            ("INJ native HaltResident reentry", (13, 12, 0)),
            ("INJ corrected kick wedge", (3, 2, 0)),
        ] {
            assert_eq!(counts(name), expected, "re-derived product {name}");
            assert!(report().contains(&format!(
                "{name}: 0 states cannot reach a terminal via safe edges"
            )));
        }
    }
    #[test]
    fn i1_token_conservation_including_refused_entries() {
        green();
    }
    #[test]
    fn i2_synchronous_nmi_external_fifo_and_replay_priority() {
        green();
        assert_eq!(counts("SPEC priority direction"), (1, 1, 1));
    }
    #[test]
    fn i3_class_blocking_windows_and_fail_closed_reads() {
        green();
    }
    #[test]
    fn i4_kick_consumed_without_destroying_staged_event() {
        green();
        assert_eq!(counts("REGRESSION historical kick wedge"), (2, 2, 1));
    }
    #[test]
    fn i5_two_cpu_typed_and_committed_recipient_isolation() {
        green();
    }
    #[test]
    fn i6_identical_initial_state_and_exact_prefix_determinism() {
        green();
    }
    #[test]
    fn defect_m_inj_1_absent_typed_host_model_is_implemented() {
        green();
        let absent = Command::new("git")
            .args([
                "cat-file",
                "-e",
                &format!("{BASE}:vmm_smoke/src/event_injection.rs"),
            ])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(
            !absent.status.success(),
            "baseline already had the claimed absent model"
        );
        assert!(source("vmm_smoke/src/main.rs").contains("mod event_injection;"));
        assert!(source("vmm_smoke/src/event_injection.rs")
            .contains("does not expose this typed interface"));
    }
    /// Re-aim (w25-inj-fixes): F-INJ-2/3/4 are fixed -- each product
    /// re-derives its corrected bounded state (zero violations, the
    /// witness edges are gone, not retained).
    #[test]
    fn m_inj_2_3_4_fixed_corrected_products_no_witness() {
        identity();
        for (name, expected) in [
            ("F-INJ-2 legacy vectoring loss", (3, 2, 0)),
            ("F-INJ-3 accepted capacity loss", (11, 10, 0)),
            ("F-INJ-4 designation consumed before commit", (5, 4, 0)),
        ] {
            assert_eq!(counts(name), expected);
        }
        for stem in ["F-INJ-2", "F-INJ-3", "F-INJ-4"] {
            assert!(
                !report().contains(&format!("WITNESS {stem}")),
                "corrected state still emits a {stem} witness"
            );
        }
    }
    /// Re-aim (w25-inj-fixes): live -- a valid IDT-vectoring word
    /// relatches the interrupted legacy event through the deferred
    /// channel, so the corrected product reports zero violations.
    #[test]
    fn defect_m_inj_2_legacy_vectoring_is_retained() {
        identity();
        assert_eq!(counts("F-INJ-2 legacy vectoring loss").2, 0);
    }
    /// Re-aim (w25-inj-fixes): live -- a blocked retry on a full tail
    /// re-parks its vacated head slot; no accepted element is dropped.
    #[test]
    fn defect_m_inj_3_accepted_capacity_is_conserved() {
        identity();
        assert_eq!(counts("F-INJ-3 accepted capacity loss").2, 0);
    }
    /// Re-aim (w25-inj-fixes): live -- `inject_dest` is commit-consumed
    /// only, so a designate -> wake -> commit interleave keeps its
    /// destination.
    #[test]
    fn defect_m_inj_4_designation_survives_consuming_entry() {
        identity();
        assert_eq!(counts("F-INJ-4 designation consumed before commit").2, 0);
    }
    #[test]
    fn a1_typed_word_code_length_roundtrip_and_reserved_refusal() {
        green();
    }
    #[test]
    fn a5_ordinary_vectoring_replay_nmi_escalation_is_bounded() {
        green();
    }
    #[test]
    fn production_body_identity_and_shared_engine() {
        green();
        assert!(
            source("kernel/tests/r01a-host/src/event_injection_products.rs")
                .contains("products::{Trace, prefixes}")
        );
    }
    #[test]
    fn literal_scope_and_ascii() {
        let r = Command::new("git")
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
        assert!(r.status.success() && r.stdout.is_empty());
        for path in [
            "vmm_smoke/src/event_injection.rs",
            "kernel/tests/r01a-host/src/event_injection_products.rs",
            "kernel/tests/r01a-host/src/r_ext_event_injection.rs",
            "docs/verification/event_projection.py",
        ] {
            assert!(source(path).is_ascii());
        }
    }
    #[test]
    fn bookkeeping_successor_prefix_and_honest_carrier_bound() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_event_injection\","));
        assert!(lib.contains("\"| ext-event-injection |\","));
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        assert!(last == "pub mod r_ext_event_injection;" || crate::successor_admits(last));
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        assert!(last.starts_with("| ext-event-injection |") || crate::successor_admits(last));
        for needle in [
            "!kernel/logs/ext-event-injection/**/*.log",
            "!kernel/logs/ext-event-injection/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(needle));
        }
        let sidecar = source("kernel/logs/ext-event-injection/cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
        assert!(source("docs/tracku/EXT_EVENT_INJECTION_CORRECTNESS.md").contains("F-INJ-4"));
    }
    #[test]
    fn emit_after_production_checks_and_guest_frontend_bound() {
        green();
        assert!(report()
            .starts_with("INJ model_present=true; host API only; guest-mark coverage: not-run\n"));
        assert!(report().ends_with(
            "EMIT-AFTER-CHECK: injection production products completed; guest marks not-run\n"
        ));
    }
}
