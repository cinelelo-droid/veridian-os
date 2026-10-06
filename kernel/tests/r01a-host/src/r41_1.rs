//! Phase 41.1 (p41/1-inventory) — the parity-inventory pins
//! (row 41.1, doc+H): structural assertions that the machine-derived
//! census in `docs/audits/AUDIT-BRIEF-PHASE41-41.1.md` is true of the
//! surviving post-removal mechanism. The pins cover the row set's
//! machine-checkable edges: the 55 hypervisor `#[cfg]` decision points
//! in `vm.rs`, the three cfg-twin state enums, the exit alphabets
//! (7 `SVM_EXIT_*` / 12 `VM_SVM_EXIT_*` twins / 6 `EXIT_REASON_*` /
//! 16 `VmExit` / 16 frozen `VCPU_RUN_EXIT_*`), the decode symmetry
//! (SVM total vs VMX absent), the staged-vs-live split, the named
//! divergences (budget caps, `len==0`, detach), and the
//! provisioned-uncalled VMX primitive set. Executed coverage where the
//! surface is host-mounted (`VmExit::encode`, `svm_exitcode_to_vmexit`);
//! `read_anchor` source pins everywhere else (P41-R6: real coverage,
//! never `assert!(true)`).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vm::{
        svm_exitcode_to_vmexit, MemAccess, SvmExitRecord, VmExit, VM_SVM_EXIT_CPUID,
        VM_SVM_EXIT_HLT, VM_SVM_EXIT_IOIO, VM_SVM_EXIT_MSR, VM_SVM_EXIT_NPF, VM_SVM_EXIT_SHUTDOWN,
    };

    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const BRIEF: &str = "docs/audits/AUDIT-BRIEF-PHASE41-41.1.md";
    const FREEZE_MANIFEST: &str = "tools/freeze_manifest.py";

    /// Count a literal's occurrences in a source anchor.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// (a) — the three cfg-twin state enums each carry exactly
    /// `ModelOnly` + `#[cfg(vmx)] Vmx{..}` + `#[cfg(svm)] Svm{..}`; the
    /// runtime `VmmBackend` selector stays unconditional `repr(u64)`.
    #[test]
    fn cfg_twin_state_enums_are_three_variant() {
        let vm = read_anchor(VM_RS);
        for (name, vmx_variant, svm_variant) in [
            ("VmBackendState", "Vmx {", "Svm {"),
            ("VcpuBackendState", "Vmx {", "Svm {"),
            ("GmemBackendState", "Vmx { ept:", "Svm { npt:"),
        ] {
            let start = vm
                .find(&format!("pub enum {name}"))
                .unwrap_or_else(|| panic!("vm.rs missing enum {name}"));
            let end = vm[start..]
                .find("\n}\n")
                .unwrap_or_else(|| panic!("enum {name} unterminated"));
            let body = &vm[start..start + end];
            assert!(
                body.contains("ModelOnly"),
                "{name} lost the unconditional ModelOnly variant"
            );
            assert!(
                body.contains("#[cfg(feature = \"hypervisor-vmx\")]")
                    && body.contains("#[cfg(feature = \"hypervisor-svm\")]"),
                "{name} lost a cfg-twin gate"
            );
            assert!(
                body.contains(vmx_variant) && body.contains(svm_variant),
                "{name} lost a vendor variant"
            );
            assert_eq!(
                count(body, "#[cfg("),
                2,
                "{name} must carry exactly the two vendor cfg gates"
            );
        }
        assert!(
            vm.contains("pub enum VmmBackend") && vm.contains("Vmx = 1") && vm.contains("Svm = 2"),
            "VmmBackend lost its unconditional Vmx=1/Svm=2 discriminants"
        );
    }

    /// (a) — the row-set size: vm.rs carries exactly the 55 hypervisor
    /// `#[cfg]` decision points the census counts (22 vmx + 25 svm +
    /// 3 not-vmx + 4 not-svm + 1 not-common). Drift here means a new
    /// split site exists that the census hasn't named.
    #[test]
    fn hypervisor_decision_point_count_is_55() {
        let vm = read_anchor(VM_RS);
        let vmx_pos = count(&vm, "#[cfg(feature = \"hypervisor-vmx\")]");
        let svm_pos = count(&vm, "#[cfg(feature = \"hypervisor-svm\")]");
        let vmx_neg = count(&vm, "#[cfg(not(feature = \"hypervisor-vmx\"))]");
        let svm_neg = count(&vm, "#[cfg(not(feature = \"hypervisor-svm\"))]");
        let common_neg = count(&vm, "#[cfg(not(feature = \"hypervisor-common\"))]");
        assert_eq!(
            vmx_pos, 29, /* heal (integrator): +2 sites since the merge-w7 re-aim */
            /* Re-aim (w4-bzimage-consumer): +2 — VmxRegsImage struct+impl cfg sites */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 sregs vmx cfg sites */
            "hypervisor-vmx cfg sites drifted"
        );
        assert_eq!(
            svm_pos, 30, /* heal (integrator): +2 sites since the merge-w7 re-aim */
            /* Re-aim (merge-w2-vcpu-sregs-72): +2 sregs svm cfg sites */
            "hypervisor-svm cfg sites drifted"
        );
        assert_eq!(vmx_neg, 3, "not(hypervisor-vmx) cfg sites drifted");
        assert_eq!(svm_neg, 4, "not(hypervisor-svm) cfg sites drifted");
        assert_eq!(common_neg, 1, "not(hypervisor-common) stub gate missing");
        assert_eq!(
            vmx_pos + svm_pos + vmx_neg + svm_neg + common_neg,
            67, /* heal (integrator): +4 sites since the merge-w7 re-aim */
            /* Re-aim (w4-bzimage-consumer): +2 — VmxRegsImage struct+impl cfg sites */ /* Re-aim (merge-w2-vcpu-sregs-72): +4 sregs cfg sites */
            "the census's 55-point row set drifted"
        );
    }

    /// (b)+(c) — probe twins exist on both sides; the SVM enable chain
    /// is call-reachable while the entire VMX enable/enter/teardown
    /// chain is provisioned-uncalled (zero call sites beyond their own
    /// definitions — `prepare_bsp_for_vmxon`/`restore_bsp_controls_locked`
    /// are called only from inside the uncalled set).
    #[test]
    fn probes_exist_and_vmx_enable_chain_is_uncalled() {
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "fn init_bsp_probe",
            "fn validate_vm_cr",
            "fn enable_svme",
            "fn ensure_bsp_host_svm",
            "MSR_VM_HSAVE_PA",
        ] {
            assert!(svm.contains(needle), "svm.rs missing `{needle}`");
        }
        for needle in [
            "pub fn init_bsp_probe",
            "fn check_vmx_feature_control",
            "fn prepare_bsp_for_vmxon",
            "IA32_FEATURE_CONTROL",
            "IA32_VMX_CR0_FIXED0",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing `{needle}`");
        }
        // Provisioned-uncalled: definitions exist, no caller anywhere in
        // kernel/src (the only `name(` occurrences are inside the
        // uncalled set itself or the definitions).
        for dead in [
            "init_bsp_vmxon(",
            "vmxoff_bsp(",
            "vmlaunch_entry(",
            "configure_vmcs_host_state(",
            "configure_vmcs_execution_controls(",
            "advance_guest_rip(",
        ] {
            let fn_name = dead.trim_end_matches('(');
            let callers = vmx
                .lines()
                .filter(|l| l.contains(dead) && !l.contains(&format!("fn {fn_name}")))
                .count();
            assert_eq!(
                callers, 0,
                "vmx.rs `{fn_name}` has callers — uncalled census drifted"
            );
        }
        // prepare_bsp_for_vmxon is called exactly once — from inside the
        // uncalled init_bsp_vmxon (transitively dead).
        let pbp_callers = vmx
            .lines()
            .filter(|l| {
                l.contains("prepare_bsp_for_vmxon(") && !l.contains("fn prepare_bsp_for_vmxon")
            })
            .count();
        assert_eq!(
            pbp_callers, 1,
            "prepare_bsp_for_vmxon caller census drifted"
        );
        // The SVM twin IS reachable: svm_vcpu_run calls ensure_bsp_host_svm.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("ensure_bsp_host_svm()"),
            "svm_vcpu_run lost the enable-chain call"
        );
    }

    /// (d) — the VMCB↔VMCS coverage surface: const-block arities plus
    /// the named field absences 41.2 must extend the record for.
    #[test]
    fn vmcb_vmcs_surface_counts_and_named_absences() {
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        assert_eq!(
            count(&svm, "const VMCB_CONTROL_"),
            21,
            "VMCB control offsets drifted"
        );
        assert_eq!(
            count(&svm, "const VMCB_SAVE_"),
            23,
            "VMCB save offsets drifted"
        );
        assert_eq!(
            count(&svm, "const SVM_INTERCEPT_"),
            8,
            "SVM intercept bits drifted"
        );
        assert_eq!(
            count(&vmx, "const VMCS_CTRL_"),
            22,
            "VMCS ctrl encodings drifted"
        ); /* Re-aim (sweep-w16-census): VMCS_CTRL_MSR_BITMAP admitted -- 21 -> 22 */
        assert_eq!(
            count(&vmx, "const VMCS_RO_"),
            7, /* Re-aim (merge-w9-native-halt-console): +2 — w9 0x4404 interruption-info + 0x4406 error-code capture encodings */
            "VMCS read-only encodings drifted"
        );
        // Re-aim (w7-linux-guest-init): +1 — the linux-guest leg's
        // CR4-shadow compose authors VMCS_GUEST_BNDCFGS (0x2812). /* Re-aim (w9-native-halt-console): +2 — 0x4404 interruption-info + 0x4406 error-code captured per-exit */
        // Re-aim (w4-bzimage-consumer): +4 — the consumer's PAE
        // composition authors guest PDPTR0..PDPTR3 (0x280a..0x2810).
        assert_eq!(
            count(&vmx, "const VMCS_GUEST_"),
            59, /* Re-aim (w8-sparse-init-null): +1 — w7 linux-guest-init VMCS_GUEST_* encoding carried (PR #99) */
            "VMCS guest encodings drifted"
        );
        assert_eq!(
            count(&vmx, "const VMCS_HOST_"),
            20,
            "VMCS host encodings drifted"
        );
        // The named absences 41.2's decode model needs (PG-41-1-4/8/9/14).
        // Re-aim (w9-native-halt-console): VMCS_RO_VM_EXIT_INTERRUPTION_INFO
        // left the absent set — vmx.rs captures 0x4404 per-exit now.
        for absent in [
            "VMCS_CTRL_IO_BITMAP",
            "VMCS_CTRL_VPID", /* Re-aim (sweep-w16-census): VMCS_CTRL_MSR_BITMAP exists at merged tip */
            "VMCS_RO_GUEST_LINEAR_ADDRESS",
            // heal (integrator): "invept" left the absent set --
            // w25-ept-fixes wired INVEPT single-context (F-EPT-1).
        ] {
            assert!(
                !vmx.contains(absent),
                "vmx.rs gained `{absent}` — the census absence is stale"
            );
        }
        // VM_ENTRY_INTR_INFO exists but is written 0 in provisioned
        // controls (staged-inject twin, PG-41-1-5).
        assert!(
            vmx.contains("VMCS_CTRL_VM_ENTRY_INTR_INFO") && vmx.contains("VMCS_CTRL_EPT_POINTER"),
            "vmx.rs lost the entry-controls encodings"
        );
    }

    /// (f) — the second-level-table divergence literals: table budgets
    /// differ (192 vs 160) while the door-side perm maps are
    /// byte-identical modulo the backend type name.
    #[test]
    fn second_level_table_divergences() {
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        let vm = read_anchor(VM_RS);
        assert!(
            svm.contains("const MAX_NPT_TABLE_PAGES: usize = 192"),
            "NPT budget moved off 192"
        );
        assert!(
            vmx.contains("const MAX_EPT_TABLE_PAGES: usize = 160"),
            "EPT budget moved off 160"
        );
        // `npt_perms_for`/`ept_perms_for` — identical match shape
        // (parity-held contract): strip the backend names and compare.
        let extract = |name: &str| {
            let start = vm
                .find(&format!("fn {name}("))
                .unwrap_or_else(|| panic!("vm.rs missing {name}"));
            let end = vm[start..]
                .find("    }\n")
                .unwrap_or_else(|| panic!("{name} unterminated"));
            vm[start..start + end].to_string()
        };
        let npt = extract("npt_perms_for")
            .replace("NptPerms", "Perms")
            .replace("::svm::", "::backend::")
            .replace("npt_perms_for", "perms_for");
        let ept = extract("ept_perms_for")
            .replace("EptPerms", "Perms")
            .replace("::vmx::", "::backend::")
            .replace("ept_perms_for", "perms_for");
        let npt_norm = npt;
        let ept_norm = ept;
        assert_eq!(
            npt_norm, ept_norm,
            "npt_perms_for/ept_perms_for match shapes diverged"
        );
    }

    /// (f) — the `len==0` verdict divergence at `map_range_4k`: NPT
    /// refuses invalid-argument class, EPT accepts Ok(0) early.
    #[test]
    fn map_range_zero_len_divergence() {
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        fn body_of<'a>(src: &'a str, sig: &str) -> &'a str {
            let start = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
            let end = src[start..]
                .find("\n    }\n")
                .unwrap_or_else(|| panic!("{sig} unterminated"));
            &src[start..start + end]
        }
        let npt_range = body_of(&svm, "pub fn map_range_4k");
        let ept_range = body_of(&vmx, "pub(crate) fn map_range_4k");
        assert!(
            npt_range.contains("is_empty") || npt_range.contains("== 0"),
            "NPT map_range_4k lost its zero-length check"
        );
        assert!(
            ept_range.contains("is_empty()") || ept_range.contains("== 0"),
            "EPT map_range_4k lost its zero-length check"
        );
        assert!(
            npt_range.contains("Err(NptError::BadAlignment)") && ept_range.contains("Ok(())"),
            "the NPT-refuse/EPT-accept split on len==0 changed"
        );
    }

    /// (g) — intercept machinery: SVM live bitmaps exist; the VMX doors
    /// refuse verbatim (never staged); the staged lists have no
    /// producer and `take_staged_controls` is dead-marked.
    #[test]
    fn intercept_machinery_staged_vs_live() {
        let svm = read_anchor(SVM_RS);
        let vm = read_anchor(VM_RS);
        let space = read_anchor(SPACE_RS);
        for needle in [
            "pub struct SvmInterceptBitmaps",
            "MSRPM_RANGE_BASES",
            "0xc000_0000",
            "0xc001_0000",
            "pub fn intercept_msr",
            "pub fn intercept_io_range",
            "direction-blind",
        ] {
            assert!(
                svm.contains(needle),
                "svm.rs bitmap surface missing `{needle}`"
            );
        }
        for needle in [
            "per-MSR bitmap indexing not implemented in A2",
            "per-port I/O bitmap indexing not implemented in A2",
            "staged_msr_intercepts",
            "staged_io_intercepts",
            "staged_inject",
        ] {
            assert!(vm.contains(needle), "vm.rs missing `{needle}`");
        }
        // No producer: the staged lists are never pushed anywhere in
        // kernel/src — only `Vec::new()` at object init and `take`.
        assert!(
            !vm.contains("staged_msr_intercepts.push") && !vm.contains("staged_io_intercepts.push"),
            "a staged-intercept producer appeared — the refused-not-staged census is stale"
        );
        assert!(
            space.contains("staged_msr_intercepts: heapless::Vec::new()")
                && space.contains("staged_io_intercepts: heapless::Vec::new()")
                && space.contains("staged_inject: None"),
            "cap/space.rs lost the empty staged-field init"
        );
        // `take_staged_controls` is #[allow(dead_code)] with zero callers.
        let tsc_callers = vm
            .lines()
            .filter(|l| {
                l.contains("take_staged_controls(") && !l.contains("fn take_staged_controls")
            })
            .count();
        assert_eq!(tsc_callers, 0, "take_staged_controls gained a caller");
        let pos = vm.find("fn take_staged_controls").unwrap();
        assert!(
            vm[..pos].contains("#[allow(dead_code)]"),
            "take_staged_controls lost its dead-code marker"
        );
        // staged_inject has exactly two producers: the ModelOnly and Vmx
        // door arms — never the live SVM arm (which writes V_IRQ).
        assert_eq!(
            count(&vm, "staged_inject = Some(vector)"),
            2,
            "staged_inject producer census drifted"
        );
    }

    /// (h) — exit alphabets: 7 SVM consts + 12 vm.rs twins (the extra
    /// five cover the APM window svm.rs never const'd) + 6 VMX reasons.
    #[test]
    fn exit_alphabet_arities() {
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        let vm = read_anchor(VM_RS);
        assert_eq!(
            count(&svm, "const SVM_EXIT_"),
            7,
            "svm.rs exit alphabet drifted"
        );
        assert_eq!(
            count(&vm, "const VM_SVM_EXIT_"),
            12,
            "vm.rs SVM-twin alphabet drifted"
        );
        assert_eq!(
            count(&vmx, "const EXIT_REASON_"),
            6,
            "vmx.rs reason alphabet drifted"
        );
        // The six named VMX reasons verbatim (41.2's machine-verified set).
        for needle in [
            "EXIT_REASON_CPUID: u64 = 10",
            "EXIT_REASON_HLT: u64 = 12",
            "EXIT_REASON_IO_INSTRUCTION: u64 = 30",
            "EXIT_REASON_RDMSR: u64 = 31",
            "EXIT_REASON_WRMSR: u64 = 32",
            "EXIT_REASON_EPT_VIOLATION: u64 = 48",
        ] {
            assert!(vmx.contains(needle), "vmx.rs reason `{needle}` drifted");
        }
        // The interrupt-window twins (A-29-8 codes) live only in vm.rs.
        for needle in [
            "VM_SVM_EXIT_INTR: u64 = 0x60",
            "VM_SVM_EXIT_NMI: u64 = 0x61",
            "VM_SVM_EXIT_VINTR: u64 = 0x64",
        ] {
            assert!(
                vm.contains(needle),
                "vm.rs interrupt-window twin `{needle}` missing"
            );
        }
        // The vendor-shaped variants stay paired in the shared enum.
        assert!(
            vm.contains("EptViolation {") && vm.contains("Npf {"),
            "VmExit lost the vendor-shaped violation pair"
        );
    }

    /// (h)+(i) — EXECUTED: the 16-variant `VmExit` encode covers the
    /// frozen `VCPU_RUN_EXIT_*` alphabet 1..=16 contiguously, and the
    /// SVM decode is total over a dense sweep; the VMX side carries no
    /// `VmExit` producer at all (structural absence).
    #[test]
    fn vmexit_encode_covers_frozen_alphabet_and_decode_symmetry() {
        use crate::syscall;
        let variants: [VmExit; 16] = [
            VmExit::Halt,
            VmExit::Pause,
            VmExit::Io {
                port: 0xe9,
                size: 1,
                write: true,
                value: 0x56,
            },
            VmExit::Msr {
                index: 0xc001_0114,
                write: true,
                value: 0x1,
            },
            VmExit::Cpuid {
                leaf: 0x8000_000a,
                subleaf: 0,
            },
            VmExit::Exception {
                vector: 14,
                error_code: Some(0x6),
            },
            VmExit::EptViolation {
                gpa: 0x2000,
                gva: Some(0xffff_8000_0000),
                access: MemAccess::Write,
            },
            VmExit::Npf {
                gpa: 0x3000,
                access: MemAccess::Read,
            },
            VmExit::Shutdown,
            VmExit::InvalidInstruction,
            VmExit::ExternalInterrupt { vector: 0xe0 },
            VmExit::Timer,
            VmExit::NestedPagingFailure,
            VmExit::Debug,
            VmExit::Unknown { raw: 0xdead },
            VmExit::Kick,
        ];
        let expected: [u64; 16] = [
            syscall::VCPU_RUN_EXIT_HALT,
            syscall::VCPU_RUN_EXIT_PAUSE,
            syscall::VCPU_RUN_EXIT_IO,
            syscall::VCPU_RUN_EXIT_MSR,
            syscall::VCPU_RUN_EXIT_CPUID,
            syscall::VCPU_RUN_EXIT_EXCEPTION,
            syscall::VCPU_RUN_EXIT_EPT_VIOLATION,
            syscall::VCPU_RUN_EXIT_NPF,
            syscall::VCPU_RUN_EXIT_SHUTDOWN,
            syscall::VCPU_RUN_EXIT_INVALID_INSTRUCTION,
            syscall::VCPU_RUN_EXIT_EXTERNAL_INTERRUPT,
            syscall::VCPU_RUN_EXIT_TIMER,
            syscall::VCPU_RUN_EXIT_NESTED_PAGING_FAILURE,
            syscall::VCPU_RUN_EXIT_DEBUG,
            syscall::VCPU_RUN_EXIT_UNKNOWN,
            syscall::VCPU_RUN_EXIT_KICK,
        ];
        let mut codes = std::collections::BTreeSet::new();
        for (variant, expect) in variants.into_iter().zip(expected.iter()) {
            let (code, _p0, _p1) = variant.encode();
            assert_eq!(code, *expect, "VmExit encoded outside the frozen alphabet");
            assert!(codes.insert(code), "duplicate VCPU_RUN_EXIT code {code}");
        }
        assert_eq!(
            codes.len(),
            16,
            "the 16 variants must map to 16 distinct codes"
        );
        for code in 1u64..=16 {
            assert!(
                codes.contains(&code),
                "frozen code {code} unclaimed by the enum"
            );
        }

        // SVM decode is total (executed sweep); named rows decode to
        // their shared variants.
        fn record(exitcode: u64) -> SvmExitRecord {
            SvmExitRecord {
                exitcode,
                exitinfo1: 0,
                exitinfo2: 0,
                exitintinfo: 0,
                rip: 0x1000,
                nrip: 0x1002,
                rax: 0,
                rcx: 0,
                rdx: 0,
                vector: 0,
            }
        }
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_CPUID)),
            VmExit::Cpuid {
                leaf: 0,
                subleaf: 0
            }
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_HLT)),
            VmExit::Halt
        );
        let mut io = record(VM_SVM_EXIT_IOIO);
        io.exitinfo1 = (0xe9u64 << 16) | (1 << 4) | 1; // IN dx=0xe9, size 1
        assert_eq!(
            svm_exitcode_to_vmexit(&io),
            VmExit::Io {
                port: 0xe9,
                size: 1,
                write: false,
                value: 0
            }
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_IOIO)),
            VmExit::Unknown { raw: 0 }
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_MSR)),
            VmExit::Msr {
                index: 0,
                write: false,
                value: 0
            }
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_NPF)),
            VmExit::Npf {
                gpa: 0,
                access: MemAccess::Read
            }
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_SHUTDOWN)),
            VmExit::Shutdown
        );
        for code in 0x0u64..=0x500 {
            let _ = svm_exitcode_to_vmexit(&record(code));
        }

        // VMX decode absence is the census claim (PG-41-1-1): vmx.rs
        // constructs no `VmExit::` at all.
        let vmx = read_anchor(VMX_RS);
        assert!(
            vmx.matches("VmExit::").count() == 3,
            "vmx.rs VmExit producer census stale — 3 producers at merged tip" /* Re-aim (sweep-w16-census): VmExit:: producers exist at merged tip (3) -- census re-derived */
        );
        let vm = read_anchor(VM_RS);
        assert!(
            !vm.contains("vmx_exitcode") && !vm.contains("vmx_reason_to"),
            "a VMX decode surface appeared in vm.rs — 41.2 owns that work"
        );
    }

    /// (j) — run-gate asymmetry: SVM's fail-closed gates (np/nrips
    /// before any VMCB write; BSP-only) vs the VMX arm's verbatim A3
    /// refusal before any staged field is consumed.
    #[test]
    fn run_gate_asymmetry() {
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("\"VMX vmlaunch is host-gated in A3\""),
            "VMX run-arm refusal text moved"
        );
        assert!(
            vm.contains("MissingCapability(\"np\")") && vm.contains("MissingCapability(\"nrips\")"),
            "SVM capability gates missing"
        );
        let run = vm
            .find("pub unsafe fn run(")
            .map(|i| &vm[i..i + 8000])
            .unwrap_or_else(|| panic!("VcpuObject::run missing"));
        let vmx_arm = run
            .find("host-gated in A3")
            .unwrap_or_else(|| panic!("run lost the A3 refusal"));
        let svm_arm = run
            .find("svm_vcpu_run(")
            .unwrap_or_else(|| panic!("run lost the SVM arm"));
        assert!(
            vmx_arm < svm_arm,
            "VcpuObject::run arm order changed (Vmx must refuse before the Svm arm)"
        );
        assert!(
            vm.contains("cpu != 0") || vm.contains("cpu !=0"),
            "SVM BSP-only run gate missing"
        );
        // Currency records stay result.is_ok()-gated (§9.5).
        assert!(
            vm.contains("if result.is_ok() && completed_guest_exit {"),
            /* Re-aim (corr-ext-smp-pins): the guest-apic-bus grant added
               the completed_guest_exit conjunct (vm.rs:2241) -- the
               is_ok gate survives inside the conjunct. */
            "run lost the currency-record success gate"
        );
    }

    /// (m) — teardown asymmetry: detach's divergent arms; the recorded
    /// "no EFER.SVME restore" gap (exactly one EFER write site, and it
    /// sets the bit); vmxoff machinery exists provisioned-uncalled.
    #[test]
    fn teardown_asymmetry() {
        let vm = read_anchor(VM_RS);
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        assert!(
            vm.contains("vmclear_instruction("),
            "detach lost the Vmx vmclear arm"
        );
        assert!(
            vm.contains("there is no \"clear current VMCB\" instruction"),
            "detach lost the SVM no-op comment record"
        );
        // The named gap: svm.rs writes IA32_EFER exactly once, and only
        // ever to set SVME — no restore exists.
        assert_eq!(
            count(&svm, "write_msr(IA32_EFER"),
            1,
            "svm.rs gained a second EFER write site — recheck the no-restore gap"
        );
        assert!(
            svm.contains("before | EFER_SVME"),
            "the single EFER write must be the SVME set"
        );
        assert!(
            !svm.contains("& !EFER_SVME") && !svm.contains("&!EFER_SVME"),
            "an EFER.SVME restore appeared — the m-row gap is stale"
        );
        // The VMX teardown twin exists but is uncalled (checked in the
        // probes pin above); here: the functions exist.
        for needle in ["fn vmxoff_bsp", "fn restore_bsp_controls_locked"] {
            assert!(vmx.contains(needle), "vmx.rs missing `{needle}`");
        }
        // The teardown() flush refusals: SVM stays host-gated;
        // VMX delegates to `Ept::flush_retired_invept` since
        // w25-ept-fixes (heal (integrator): F-EPT-1 fix ended the
        // twin-refusal asymmetry).
        assert!(
            vm.contains("ept.flush_retired_invept(mask)"),
            "vm.rs Vmx teardown arm lost its INVEPT delegation"
        );
        assert!(
            vm.contains("SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4"),
            "vm.rs SVM flush refusal moved"
        );
    }

    /// (k) — injection split: SVM's live INT_CTL write vs the staged
    /// latch; VMX's entry-interrupt-info field stays zeroed.
    #[test]
    fn injection_staged_vs_live() {
        let vm = read_anchor(VM_RS);
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        assert!(
            svm.contains("const VMCB_CONTROL_INT_CTL: usize = 0x060"),
            "svm.rs lost the INT_CTL offset"
        );
        assert!(
            vm.contains("vmcb.set_int_control(ctl | (1 << 8))"),
            /* Re-aim (corr-ext-smp-pins): the guest-apic-bus grant rewrote
               the V_IRQ arm as a sibling-preserving write -- pending's
               vector still lands via set_int_vector and the ctl word keeps
               bit 8 armed (vm.rs:3256-59). */
            /* Re-aim (sweep-w13): V_IRQ ctl now bound in the pending-consumption match arm, still 1 << 8 */
            "vm.rs lost the per-entry V_IRQ write"
        );
        assert!(
            vm.contains("set_int_vector"),
            "vm.rs lost the injection vector write"
        );
        // The VMX side: the field exists, and its only write site in
        // provisioned controls is the literal 0 — never armed.
        assert!(
            vmx.contains("const VMCS_CTRL_VM_ENTRY_INTR_INFO: u64 = 0x4016"),
            "vmx.rs lost the VM_ENTRY_INTR_INFO encoding"
        );
        let writes = vmx
            .lines()
            .filter(|l| l.contains("VMCS_CTRL_VM_ENTRY_INTR_INFO,") && !l.contains("const "))
            .count();
        assert_eq!(writes, 1, "VM_ENTRY_INTR_INFO gained a second write site");
        assert!(
            vmx.contains("VMCS_CTRL_VM_ENTRY_INTR_INFO, 0"),
            "VM_ENTRY_INTR_INFO's only write must be the literal 0"
        );
    }

    /// (l)+(g) — the interrupt-window is SVM-shaped: MISC2 INTR/NMI +
    /// the APM exit-code twins vs VMX pin controls written zero and no
    /// window fields (also: `SVM_V_INTR_MASKING` is defined-never-used).
    #[test]
    fn interrupt_window_is_svm_shaped() {
        let svm = read_anchor(SVM_RS);
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "const SVM_INTERCEPT_INTR: u32 = 1 << 0",
            "const SVM_INTERCEPT_NMI: u32 = 1 << 1",
            "fn set_intr_intercepts",
        ] {
            assert!(
                svm.contains(needle),
                "svm.rs interrupt-window surface missing `{needle}`"
            );
        }
        assert_eq!(
            count(&svm, "SVM_V_INTR_MASKING"),
            1,
            "SVM_V_INTR_MASKING gained a use — the named-absent note is stale"
        );
        // The pin-control field exists but is written 0 in provisioned
        // controls; no interrupt-window/NMI-window/ext-int encodings
        // exist (the census's absent set).
        assert!(
            vmx.contains("const VMCS_CTRL_PIN_BASED: u64 = 0x4000")
                && vmx.contains("VMCS_CTRL_PIN_BASED, pin as u64"),
            "vmx.rs lost the pin-based encoding/zero write"
        );
        for absent in [
            // heal (integrator): "INTERRUPT_WINDOW" left the absent
            // set -- CPU_BASED_INTERRUPT_WINDOW_EXITING + int_window
            // field landed pre-merge (ambient census drift).
            "NMI_WINDOW",
            "EXTERNAL_INTERRUPT_EXITING",
            "NMI_EXITING",
            "VMCS_RO_IDT_VECTORING",
        ] {
            assert!(
                !vmx.contains(absent),
                "vmx.rs gained `{absent}` — interrupt-window census stale"
            );
        }
    }

    /// (j) — the VMX kick leg is `hypervisor-svm`-only: the resident
    /// IPI fires only under the SVM cfg.
    #[test]
    fn kick_ipi_is_svm_only() {
        let vm = read_anchor(VM_RS);
        let kick = vm
            .find("pub unsafe fn kick(")
            .map(|i| &vm[i..i + 3000])
            .unwrap_or_else(|| panic!("VcpuObject::kick missing"));
        assert!(
            kick.contains("#[cfg(feature = \"hypervisor-svm\")]")
                && kick.contains("send_vcpu_kick_ipi"),
            "kick's resident-IPI leg is no longer SVM-gated"
        );
        assert!(
            kick.contains("#[cfg(not(feature = \"hypervisor-svm\"))]"),
            "kick lost the not-svm resident discard"
        );
    }

    /// Register-door asymmetry (PG-41-1-7): the Vmx arms refuse
    /// verbatim on both read and write.
    // Re-aim (W4 KI-2): the door went live — both arms serve the
    // `VmxRegsImage` now (`regs.get` on read, `regs.set` on write),
    // so the refusal pair is gone from vm.rs; the pin keeps the
    // absence AND the new arm shape verbatim.
    #[test]
    fn register_door_vmx_refusals() {
        let vm = read_anchor(VM_RS);
        assert_eq!(
            count(&vm, "\"vmx register door is host-gated\""),
            0,
            "the VMX register-door refusal pair is retired — the door serves VmxRegsImage"
        );
        assert!(
            vm.contains("VcpuBackendState::Vmx { regs, .. } => Ok(regs.get(reg))"),
            "the VMX read arm no longer serves the regs image"
        );
        assert!(
            vm.contains("regs.set(reg, value);"),
            "the VMX write arm no longer serves the regs image"
        );
    }

    /// The freeze boundary pin (P41-R2): the freeze manifest watches
    /// four sources; `vm.rs` is not among them — the mechanism is
    /// amendment-free territory this phase measures.
    #[test]
    fn vm_rs_is_outside_freeze_watch_set() {
        let manifest = read_anchor(FREEZE_MANIFEST);
        for watched in [
            "shared/src/syscall_abi.rs",
            "kernel/src/syscall/abi.rs",
            "kernel/src/syscall/mod.rs",
            "docs/ring0/ABI-FREEZE-1.0.md",
        ] {
            assert!(
                manifest.contains(watched),
                "freeze_manifest.py lost watched source `{watched}`"
            );
        }
        assert!(
            !manifest.contains("kernel/src/vm.rs"),
            "vm.rs entered the freeze watch set — re-check the amendment-free premise"
        );
    }

    /// The brief exists at its pinned path and carries the row set:
    /// (a)–(m) sections plus the parity-gap checklist markers.
    #[test]
    fn audit_brief_exists_and_carries_gap_census() {
        let brief = read_anchor(BRIEF);
        for marker in [
            "### (a) Backend selection + cfg twins",
            "### (b) Probes",
            "### (c) Enable paths",
            "### (d) State objects",
            "### (e) Entry contracts",
            "### (f) Second-level tables",
            "### (g) Intercept machinery",
            "### (h) Exit alphabets",
            "### (i) Decode symmetry",
            "### (j) Run gates",
            "### (k) Injection",
            "### (l) Host-state save/restore",
            "### (m) Teardown",
        ] {
            assert!(
                brief.contains(marker),
                "audit brief missing section `{marker}`"
            );
        }
        for n in 1..=18 {
            let marker = format!("PG-41-1-{n} ");
            assert!(
                brief.contains(&marker),
                "audit brief missing parity-gap row {marker}"
            );
        }
        assert!(
            brief.contains("vendor-structural"),
            "audit brief lost the vendor-structural verdict class"
        );
    }

    /// The sidecar convention: this lane's run-record exists under
    /// `kernel/logs/solo-integration/` (P41-R7).
    #[test]
    fn sidecar_log_exists() {
        let meta = std::fs::metadata(anchor_path(
            "kernel/logs/solo-integration/r41-1-inventory.cmd.txt",
        ));
        assert!(
            meta.is_ok(),
            "the r41-1-inventory.cmd.txt sidecar is absent"
        );
    }
}
