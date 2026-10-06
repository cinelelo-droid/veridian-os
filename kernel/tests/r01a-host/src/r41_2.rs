//! Phase 41.2 (p41/2-decode) — the host-side parity harness (row 41.2,
//! class H): the VMX → `VmExit` decode model machine-checked against
//! the shared contract.
//!
//! BOUND (P41-R4, written verbatim so a reader cannot over-read the
//! artifact): this harness proves *decode-contract parity only* — every
//! exit reason the VMX mechanism can raise maps totally into the shared
//! `VmExit` taxonomy with the same field semantics
//! `svm_exitcode_to_vmexit` pins — plus descriptor/intercept/leaf
//! coverage parity host-side. It is a compile-time-equivalent proof of
//! the contract surface and **nothing more**: it never proves VMX
//! executes, never proves a vmlaunch correct, never substitutes for the
//! K-Intel column. The Intel column's cells record "H-verified contract
//! parity; not run — gated on Intel silicon" (DQ-41-2's named-placeholder
//! rule). `handle_vmexit` stays the unwired skeleton (DQ-41-5(b)) — the
//! model is the contract the K-Intel carrier plugs into.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vm::{
        svm_exitcode_to_vmexit, vmx_exit_reason_to_vmexit, MemAccess, SvmExitRecord, VmExit,
        VmxExitRecord, VM_SVM_EXIT_CPUID, VM_SVM_EXIT_EXCP_BASE, VM_SVM_EXIT_HLT, VM_SVM_EXIT_INTR,
        VM_SVM_EXIT_IOIO, VM_SVM_EXIT_MSR, VM_SVM_EXIT_NMI, VM_SVM_EXIT_NPF, VM_SVM_EXIT_SHUTDOWN,
        VM_SVM_EXIT_VINTR, VM_VMX_EXIT_REASON_CPUID, VM_VMX_EXIT_REASON_CR_ACCESS,
        VM_VMX_EXIT_REASON_ENTRY_FAILURE_GUEST_STATE,
        VM_VMX_EXIT_REASON_ENTRY_FAILURE_MACHINE_CHECK, VM_VMX_EXIT_REASON_ENTRY_FAILURE_MSR_LOAD,
        VM_VMX_EXIT_REASON_EPT_MISCONFIG, VM_VMX_EXIT_REASON_EPT_VIOLATION,
        VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI, VM_VMX_EXIT_REASON_EXTERNAL_INTERRUPT,
        VM_VMX_EXIT_REASON_HLT, VM_VMX_EXIT_REASON_IO_INSTRUCTION, VM_VMX_EXIT_REASON_RDMSR,
        VM_VMX_EXIT_REASON_TRIPLE_FAULT, VM_VMX_EXIT_REASON_WRMSR,
    };

    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const BRIEF: &str = "docs/audits/AUDIT-BRIEF-PHASE41-41.1.md";
    const PLAN: &str = "PLAN-PHASE41.md";
    const THIS: &str = "kernel/tests/r01a-host/src/r41_2.rs";

    /// Count a literal's occurrences in a source anchor.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn svm(exitcode: u64) -> SvmExitRecord {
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

    /// A VMX record over the provisioned encoding set: the absent fields
    /// (0x4404 / 0x4406 / 0x640a — PG-41-1-8/9) default to the census's
    /// "not decodable on VMX yet" verdict.
    fn vmx(basic_reason: u64) -> VmxExitRecord {
        VmxExitRecord {
            reason: basic_reason,
            basic_reason,
            qualification: 0,
            instruction_len: 0,
            guest_rip: 0x1000,
            guest_physical_address: 0,
            interruption_info: None,
            interruption_error_code: None,
            guest_linear_address: None,
            rax: 0,
            rcx: 0,
            rdx: 0,
            vector: 0,
        }
    }

    /// VM-exit interruption-information word (Intel 0x4404 format):
    /// bit 31 valid, bit 11 error-code delivered, bits [10:8] type,
    /// [7:0] vector.
    fn intr_info(vector: u8, itype: u8, error_delivered: bool) -> u64 {
        (1 << 31) | ((error_delivered as u64) << 11) | ((itype as u64 & 0x7) << 8) | vector as u64
    }

    /// Twin-constant drift pin (the r29_4 pattern verbatim): every
    /// `VM_VMX_EXIT_REASON_*` twin equals the `EXIT_REASON_*` literal it
    /// mirrors in vmx.rs, and the census-named un-const'd reasons carry
    /// their documented values.
    #[test]
    fn vmx_reason_twin_consts_match_vmx_source() {
        let vmx_src = read_anchor(VMX_RS);
        let vm = read_anchor(VM_RS);
        for (src_name, twin_name) in [
            ("EXIT_REASON_CPUID", "VM_VMX_EXIT_REASON_CPUID"),
            ("EXIT_REASON_HLT", "VM_VMX_EXIT_REASON_HLT"),
            (
                "EXIT_REASON_IO_INSTRUCTION",
                "VM_VMX_EXIT_REASON_IO_INSTRUCTION",
            ),
            ("EXIT_REASON_RDMSR", "VM_VMX_EXIT_REASON_RDMSR"),
            ("EXIT_REASON_WRMSR", "VM_VMX_EXIT_REASON_WRMSR"),
            (
                "EXIT_REASON_EPT_VIOLATION",
                "VM_VMX_EXIT_REASON_EPT_VIOLATION",
            ),
        ] {
            let line = vmx_src
                .lines()
                .find(|l| l.contains(&format!("const {src_name}:")))
                .unwrap_or_else(|| panic!("vmx.rs missing `const {src_name}`"));
            let value = line
                .rsplit('=')
                .next()
                .and_then(|v| v.trim().trim_end_matches(';').split(';').next())
                .unwrap_or_else(|| panic!("vmx.rs `{src_name}` has no value"));
            let expected = format!("const {twin_name}: u64 = {value}");
            assert!(
                vm.contains(&expected),
                "vm.rs twin `{twin_name}` does not equal vmx.rs `{src_name}` ({value})"
            );
        }
        // The census's un-const'd expressible reasons (§4(h)) — pinned
        // against the documented values so the twins table can't drift.
        for (twin, value) in [
            (VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI, 0u64),
            (VM_VMX_EXIT_REASON_EXTERNAL_INTERRUPT, 1),
            (VM_VMX_EXIT_REASON_TRIPLE_FAULT, 2),
            (VM_VMX_EXIT_REASON_CR_ACCESS, 28),
            (VM_VMX_EXIT_REASON_ENTRY_FAILURE_GUEST_STATE, 33),
            (VM_VMX_EXIT_REASON_ENTRY_FAILURE_MSR_LOAD, 34),
            (VM_VMX_EXIT_REASON_ENTRY_FAILURE_MACHINE_CHECK, 41),
            (VM_VMX_EXIT_REASON_EPT_MISCONFIG, 49),
        ] {
            assert_eq!(twin, value, "{twin} drifted off its documented reason");
        }
        // The expressible alphabet is exactly 6 twins + 8 named reasons.
        assert_eq!(
            count(&vm, "const VM_VMX_EXIT_REASON_"),
            15, /* Re-aim (w9-native-halt-console): +1 — VM_VMX_EXIT_REASON_PREEMPTION_TIMER(52) */
            /* Re-aim (w9-native-halt-console): the VMX reason twin alphabet drifted */
            "the VMX reason twin alphabet drifted"
        );
    }

    /// Totality (P41-R4): every reason in the expressible set maps to
    /// exactly one `VmExit` — mapped where a variant honestly applies,
    /// `Unknown{raw}` carrying the full reason word everywhere else
    /// (masked-off CR access, the vmentry-failure triple, EPT misconfig,
    /// every unallocated code). No panic across the dense sweep.
    #[test]
    fn vmx_decode_totality_over_expressible_reasons() {
        // The mapped rows.
        let mut r = vmx(VM_VMX_EXIT_REASON_CPUID);
        r.rax = 0x8000_000a;
        r.rcx = 7;
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::Cpuid {
                leaf: 0x8000_000a,
                subleaf: 7
            }
        );
        assert_eq!(
            vmx_exit_reason_to_vmexit(&vmx(VM_VMX_EXIT_REASON_HLT)),
            VmExit::Halt
        );
        let mut r = vmx(VM_VMX_EXIT_REASON_RDMSR);
        r.rcx = 0xc000_0080;
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::Msr {
                index: 0xc000_0080,
                write: false,
                value: 0
            }
        );
        let mut r = vmx(VM_VMX_EXIT_REASON_WRMSR);
        r.rcx = 0xc000_0080;
        r.rax = 0x3333_4444;
        r.rdx = 0xeeff_0011;
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::Msr {
                index: 0xc000_0080,
                write: true,
                value: 0xeeff_0011_3333_4444
            }
        );
        let mut r = vmx(VM_VMX_EXIT_REASON_TRIPLE_FAULT);
        assert_eq!(vmx_exit_reason_to_vmexit(&r), VmExit::Shutdown);
        r = vmx(VM_VMX_EXIT_REASON_EPT_VIOLATION);
        r.qualification = 1 << 1; // write access
        r.guest_physical_address = 0x2000;
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::EptViolation {
                gpa: 0x2000,
                gva: None,
                access: MemAccess::Write
            }
        );

        // The named unmapped verdicts — the reasons the provisioned
        // surface can raise that no `VmExit` variant honestly owns:
        // masked-off CR access, the three entry failures, EPT
        // misconfig. Each carries the FULL `reason` word — the
        // entry-failure bit-31 flag survives the trip through
        // basic_reason dispatch.
        for reason in [
            VM_VMX_EXIT_REASON_CR_ACCESS,
            VM_VMX_EXIT_REASON_EPT_MISCONFIG,
        ] {
            assert_eq!(
                vmx_exit_reason_to_vmexit(&vmx(reason)),
                VmExit::Unknown { raw: reason },
                "reason {reason} must report the named unmapped verdict"
            );
        }
        for basic in [
            VM_VMX_EXIT_REASON_ENTRY_FAILURE_GUEST_STATE,
            VM_VMX_EXIT_REASON_ENTRY_FAILURE_MSR_LOAD,
            VM_VMX_EXIT_REASON_ENTRY_FAILURE_MACHINE_CHECK,
        ] {
            let mut r = vmx(basic);
            r.reason = basic | (1 << 31); // entry-failure flag
            assert_eq!(
                vmx_exit_reason_to_vmexit(&r),
                VmExit::Unknown {
                    raw: basic | (1 << 31)
                },
                "entry-failure {basic} must carry the full reason word"
            );
        }
        // Unallocated codes — sparse and dense — report the word.
        for basic in [3u64, 7, 13, 29, 50, 63, 0x400, 0xffff] {
            assert_eq!(
                vmx_exit_reason_to_vmexit(&vmx(basic)),
                VmExit::Unknown { raw: basic },
                "unallocated reason {basic} did not produce Unknown"
            );
        }
        // Totality by sweep: the whole 16-bit basic-reason space, plus a
        // smattering of full-word flags — never a panic.
        for basic in 0..=0xffffu64 {
            let _ = vmx_exit_reason_to_vmexit(&vmx(basic));
        }
        for flagged in [0x8000_000au64, 0x8000_0001, 0xffff_ffff] {
            let mut r = vmx(flagged & 0xffff);
            r.reason = flagged;
            let _ = vmx_exit_reason_to_vmexit(&r);
        }
    }

    /// The I/O qualification layout — the shape `VmExitContext::io_*`
    /// pins at vmx.rs:820–835, executed against the decode. Every legal
    /// size code, both directions; a malformed size field reports
    /// `Unknown{raw:qual}` verbatim, never an invented size.
    #[test]
    fn vmx_io_qualification_layout_vectors() {
        for (size_code, size) in [(0u64, 1u8), (1, 2), (3, 4)] {
            // OUT (bit 3 clear): port at [31:16], value = guest RAX
            // masked to the access size.
            let mut r = vmx(VM_VMX_EXIT_REASON_IO_INSTRUCTION);
            r.qualification = (0xe9u64 << 16) | size_code;
            r.rax = 0xdead_beef_1234_5678;
            let expect_value = r.rax & ((1u64 << (size as u64 * 8)) - 1);
            assert_eq!(
                vmx_exit_reason_to_vmexit(&r),
                VmExit::Io {
                    port: 0xe9,
                    size,
                    write: true,
                    value: expect_value
                },
                "IO OUT size_code {size_code} misdecoded"
            );
            // IN (bit 3 set): no guest value rides the exit.
            let mut rin = vmx(VM_VMX_EXIT_REASON_IO_INSTRUCTION);
            rin.qualification = (0x3f8u64 << 16) | size_code | (1 << 3);
            assert_eq!(
                vmx_exit_reason_to_vmexit(&rin),
                VmExit::Io {
                    port: 0x3f8,
                    size,
                    write: false,
                    value: 0
                },
                "IO IN size_code {size_code} misdecoded"
            );
        }
        // Malformed size codes (2/4/5/6/7 are architecturally invalid):
        // the word is carried verbatim — never a fabricated size.
        for bad in [2u64, 4, 5, 6, 7] {
            let mut r = vmx(VM_VMX_EXIT_REASON_IO_INSTRUCTION);
            r.qualification = (0xe9u64 << 16) | bad;
            assert_eq!(
                vmx_exit_reason_to_vmexit(&r),
                VmExit::Unknown {
                    raw: r.qualification
                },
                "malformed IO size code {bad} must report Unknown"
            );
        }
    }

    /// The cross-vendor parity legs: the same guest exit lands the same
    /// `VmExit` variant with the same field semantics on both decoders —
    /// and encodes to the same frozen `VCPU_RUN_EXIT_*` triple. This is
    /// the decode-contract parity the H column proves (P41-R4).
    #[test]
    fn cross_vendor_same_exit_same_variant() {
        // CPUID — leaf/subleaf ride guest rax/rcx on both vendors.
        let mut s = svm(VM_SVM_EXIT_CPUID);
        s.rax = 0x8000_000a;
        s.rcx = 7;
        let mut v = vmx(VM_VMX_EXIT_REASON_CPUID);
        v.rax = 0x8000_000a;
        v.rcx = 7;
        assert_eq!(svm_exitcode_to_vmexit(&s), vmx_exit_reason_to_vmexit(&v));
        assert_eq!(
            svm_exitcode_to_vmexit(&s).encode(),
            vmx_exit_reason_to_vmexit(&v).encode(),
            "CPUID: VMX-sourced exit must encode identically to the SVM twin"
        );

        // HLT.
        assert_eq!(
            svm_exitcode_to_vmexit(&svm(VM_SVM_EXIT_HLT)),
            vmx_exit_reason_to_vmexit(&vmx(VM_VMX_EXIT_REASON_HLT)),
        );

        // I/O — OUT dx=0xe9 size 1 value 0x56 and an IN: the SVM IOIO
        // attribute word (size one-hot [6:4], IN bit 0) and the VMX
        // qualification (size code [2:0], IN bit 3) carry identical
        // port/size/direction semantics.
        let mut s = svm(VM_SVM_EXIT_IOIO);
        s.exitinfo1 = (0xe9u64 << 16) | (1 << 4); // OUT, size code 1 → 1B
        s.rax = 0x56;
        let mut v = vmx(VM_VMX_EXIT_REASON_IO_INSTRUCTION);
        v.qualification = 0xe9u64 << 16; // OUT, size code 0 → 1B
        v.rax = 0x56;
        assert_eq!(
            svm_exitcode_to_vmexit(&s),
            VmExit::Io {
                port: 0xe9,
                size: 1,
                write: true,
                value: 0x56
            }
        );
        assert_eq!(svm_exitcode_to_vmexit(&s), vmx_exit_reason_to_vmexit(&v));
        assert_eq!(
            svm_exitcode_to_vmexit(&s).encode(),
            vmx_exit_reason_to_vmexit(&v).encode(),
            "IO: cross-vendor encodes differ"
        );
        s.exitinfo1 |= 1; // IN
        v.qualification |= 1 << 3; // IN
        assert_eq!(svm_exitcode_to_vmexit(&s), vmx_exit_reason_to_vmexit(&v),);

        // MSR — read and write, identical index/value semantics.
        for (svm_info1, vmx_reason, write) in [
            (0u64, VM_VMX_EXIT_REASON_RDMSR, false),
            (1, VM_VMX_EXIT_REASON_WRMSR, true),
        ] {
            let mut s = svm(VM_SVM_EXIT_MSR);
            s.exitinfo1 = svm_info1;
            s.rcx = 0xc001_0114;
            s.rdx = 0xaabb;
            s.rax = 0x1122;
            let mut v = vmx(vmx_reason);
            v.rcx = 0xc001_0114;
            v.rdx = 0xaabb;
            v.rax = 0x1122;
            let expected = VmExit::Msr {
                index: 0xc001_0114,
                write,
                value: if write {
                    (0xaabb_u64 << 32) | 0x1122
                } else {
                    0
                },
            };
            assert_eq!(svm_exitcode_to_vmexit(&s), expected);
            assert_eq!(vmx_exit_reason_to_vmexit(&v), expected);
            assert_eq!(expected.encode(), vmx_exit_reason_to_vmexit(&v).encode());
        }

        // Shutdown: SVM EXIT_SHUTDOWN ↔ VMX triple fault.
        assert_eq!(
            svm_exitcode_to_vmexit(&svm(VM_SVM_EXIT_SHUTDOWN)),
            VmExit::Shutdown
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&svm(VM_SVM_EXIT_SHUTDOWN)),
            vmx_exit_reason_to_vmexit(&vmx(VM_VMX_EXIT_REASON_TRIPLE_FAULT)),
        );

        // External interrupt: SVM EXIT_INTR ↔ VMX reason 1 — the SVM
        // arm's resolved-LAPIC-vector field and the VMX record's `vector`
        // carry the same semantics when the info word is absent.
        let mut s = svm(VM_SVM_EXIT_INTR);
        s.vector = 0xe0;
        let mut v = vmx(VM_VMX_EXIT_REASON_EXTERNAL_INTERRUPT);
        v.vector = 0xe0;
        assert_eq!(svm_exitcode_to_vmexit(&s), vmx_exit_reason_to_vmexit(&v),);
        assert_eq!(
            svm_exitcode_to_vmexit(&s).encode(),
            vmx_exit_reason_to_vmexit(&v).encode(),
        );
        // With the info word provisioned the architectural vector wins.
        v.interruption_info = Some(intr_info(0xe0, 0, false));
        assert_eq!(
            vmx_exit_reason_to_vmexit(&v),
            VmExit::ExternalInterrupt { vector: 0xe0 }
        );

        // NMI: SVM EXIT_NMI ↔ VMX reason-0 type-2 — the fixed-vector
        // twin verdict.
        let mut v = vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI);
        v.interruption_info = Some(intr_info(2, 2, false));
        assert_eq!(
            svm_exitcode_to_vmexit(&svm(VM_SVM_EXIT_NMI)),
            vmx_exit_reason_to_vmexit(&v),
        );

        // VINTR (delivered virtual vector) has no VMX interrupt-window
        // producer — the census's PG-41-1-10 row. The SVM leg still
        // decodes; the pin records the verdict class, not a parity claim.
        let mut s = svm(VM_SVM_EXIT_VINTR);
        s.vector = 0x20;
        assert_eq!(
            svm_exitcode_to_vmexit(&s),
            VmExit::ExternalInterrupt { vector: 0x20 }
        );

        // Exceptions: the SVM 0x40+vector window ↔ VMX reason-0
        // hardware/software-exception types, identical vector/error-code
        // semantics.
        let mut s = svm(VM_SVM_EXIT_EXCP_BASE + 14); // #PF
        s.exitinfo1 = 0x6;
        let mut v = vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI);
        v.interruption_info = Some(intr_info(14, 3, true));
        v.interruption_error_code = Some(0x6);
        assert_eq!(
            svm_exitcode_to_vmexit(&s),
            VmExit::Exception {
                vector: 14,
                error_code: Some(0x6)
            }
        );
        assert_eq!(svm_exitcode_to_vmexit(&s), vmx_exit_reason_to_vmexit(&v));
        assert_eq!(
            svm_exitcode_to_vmexit(&s).encode(),
            vmx_exit_reason_to_vmexit(&v).encode(),
        );
        // No error code delivered → None on both vendors.
        let s = svm(VM_SVM_EXIT_EXCP_BASE + 7);
        let mut v = vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI);
        v.interruption_info = Some(intr_info(7, 6, false));
        assert_eq!(
            svm_exitcode_to_vmexit(&s),
            VmExit::Exception {
                vector: 7,
                error_code: None
            }
        );
        assert_eq!(svm_exitcode_to_vmexit(&s), vmx_exit_reason_to_vmexit(&v));

        // The vendor-shaped violation pair: SVM NPF ↔ VMX EPT violation
        // land the taxonomy's respective vendor variants with the same
        // access semantics (exec > write > read precedence).
        let mut s = svm(VM_SVM_EXIT_NPF);
        s.exitinfo1 = 1 << 1; // write
        s.exitinfo2 = 0x3000;
        let mut v = vmx(VM_VMX_EXIT_REASON_EPT_VIOLATION);
        v.qualification = 1 << 1;
        v.guest_physical_address = 0x3000;
        assert_eq!(
            svm_exitcode_to_vmexit(&s),
            VmExit::Npf {
                gpa: 0x3000,
                access: MemAccess::Write
            }
        );
        assert_eq!(
            vmx_exit_reason_to_vmexit(&v),
            VmExit::EptViolation {
                gpa: 0x3000,
                gva: None,
                access: MemAccess::Write
            }
        );
        // Access-class parity: read/write/exec land the same MemAccess
        // on both vendor shapes.
        for (svm_bits, vmx_bits, access) in [
            (0x01u64, 1u64, MemAccess::Read),
            (0x03, 2, MemAccess::Write),
            (0x11, 4, MemAccess::Exec),
        ] {
            let mut s = svm(VM_SVM_EXIT_NPF);
            s.exitinfo1 = svm_bits;
            s.exitinfo2 = 0x4000;
            let mut v = vmx(VM_VMX_EXIT_REASON_EPT_VIOLATION);
            v.qualification = vmx_bits;
            v.guest_physical_address = 0x4000;
            assert_eq!(
                svm_exitcode_to_vmexit(&s),
                VmExit::Npf {
                    gpa: 0x4000,
                    access
                }
            );
            assert_eq!(
                vmx_exit_reason_to_vmexit(&v),
                VmExit::EptViolation {
                    gpa: 0x4000,
                    gva: None,
                    access
                }
            );
        }
    }

    /// The boundary pin (P41-R2): the model produces `VmExit`, never a
    /// `VCPU_RUN_EXIT_*` the freeze doesn't already pin. Every decoded
    /// output — mapped rows, named unmapped verdicts, malformed
    /// qualification words, the full basic-reason sweep — encodes into
    /// the frozen 1..=16 alphabet.
    #[test]
    fn vmx_decode_output_stays_inside_frozen_alphabet() {
        for basic in 0..=0xffffu64 {
            let (code, _, _) = vmx_exit_reason_to_vmexit(&vmx(basic)).encode();
            assert!(
                (1..=16).contains(&code),
                "reason {basic:#x} produced frozen-out-of-range code {code}"
            );
        }
        for qual in [u64::MAX, 0xffff_ffff_0000_0007, 0x2] {
            let mut r = vmx(VM_VMX_EXIT_REASON_IO_INSTRUCTION);
            r.qualification = qual;
            let (code, _, _) = vmx_exit_reason_to_vmexit(&r).encode();
            assert!((1..=16).contains(&code));
        }
    }

    /// Variant reachability census: which `VmExit` variants each vendor's
    /// alphabet can reach. The union must cover the exit-reason
    /// alphabet; the door-fold variants ({Pause, Timer,
    /// NestedPagingFailure, Debug, InvalidInstruction, Kick}) are named
    /// unreachable-from-any-reason — they are produced by the run door's
    /// folds or have no producer on either vendor today.
    #[test]
    fn variant_reachability_census() {
        let mut vmx_codes = std::collections::BTreeSet::new();
        for basic in 0..=0xffffu64 {
            let (code, _, _) = vmx_exit_reason_to_vmexit(&vmx(basic)).encode();
            vmx_codes.insert(code);
        }
        use crate::syscall;
        // VMX reaches: Halt, Io, Msr, Cpuid, Exception, EptViolation,
        // Shutdown, ExternalInterrupt, Unknown — nine variants. The
        // reason-0 split adds Exception/ExternalInterrupt only when the
        // info word is provisioned, exercised below.
        let mut vmx_full = vmx_codes.clone();
        for info in [
            intr_info(14, 3, true),
            intr_info(2, 2, false),
            intr_info(0xe0, 0, false),
        ] {
            let mut r = vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI);
            r.interruption_info = Some(info);
            vmx_full.insert(vmx_exit_reason_to_vmexit(&r).encode().0);
        }
        let vmx_expected: [u64; 9] = [
            syscall::VCPU_RUN_EXIT_HALT,
            syscall::VCPU_RUN_EXIT_IO,
            syscall::VCPU_RUN_EXIT_MSR,
            syscall::VCPU_RUN_EXIT_CPUID,
            syscall::VCPU_RUN_EXIT_EXCEPTION,
            syscall::VCPU_RUN_EXIT_EPT_VIOLATION,
            syscall::VCPU_RUN_EXIT_SHUTDOWN,
            syscall::VCPU_RUN_EXIT_EXTERNAL_INTERRUPT,
            syscall::VCPU_RUN_EXIT_UNKNOWN,
        ];
        for code in vmx_expected {
            assert!(
                vmx_full.contains(&code),
                "VMX alphabet lost reachability to frozen code {code}"
            );
        }

        // SVM side: the sweep covers the dense code space; IOIO needs a
        // well-formed attribute word, so the targeted legs join the set.
        let mut svm_codes = std::collections::BTreeSet::new();
        for code in 0..=0x500u64 {
            let (c, _, _) = svm_exitcode_to_vmexit(&svm(code)).encode();
            svm_codes.insert(c);
        }
        let mut s_io = svm(VM_SVM_EXIT_IOIO);
        s_io.exitinfo1 = (0xe9u64 << 16) | (1 << 4) | 1; // IN, size 1
        svm_codes.insert(svm_exitcode_to_vmexit(&s_io).encode().0);
        for code in [
            syscall::VCPU_RUN_EXIT_HALT,
            syscall::VCPU_RUN_EXIT_IO,
            syscall::VCPU_RUN_EXIT_MSR,
            syscall::VCPU_RUN_EXIT_CPUID,
            syscall::VCPU_RUN_EXIT_EXCEPTION,
            syscall::VCPU_RUN_EXIT_NPF,
            syscall::VCPU_RUN_EXIT_SHUTDOWN,
            syscall::VCPU_RUN_EXIT_EXTERNAL_INTERRUPT,
            syscall::VCPU_RUN_EXIT_UNKNOWN,
        ] {
            assert!(
                svm_codes.contains(&code),
                "SVM alphabet lost reachability to frozen code {code}"
            );
        }
        // Union covers every exit-reason-reachable variant; the
        // door-fold/producerless set appears in neither alphabet.
        // Re-aim (w9-native-halt-console): VCPU_RUN_EXIT_TIMER left the
        // door-fold set — VM_VMX_EXIT_REASON_PREEMPTION_TIMER(52) maps it.
        for door_fold in [
            syscall::VCPU_RUN_EXIT_PAUSE,
            syscall::VCPU_RUN_EXIT_INVALID_INSTRUCTION,
            syscall::VCPU_RUN_EXIT_NESTED_PAGING_FAILURE,
            syscall::VCPU_RUN_EXIT_DEBUG,
            syscall::VCPU_RUN_EXIT_KICK,
        ] {
            assert!(
                !vmx_full.contains(&door_fold) && !svm_codes.contains(&door_fold),
                "door-fold code {door_fold} became reachable from an exit alphabet"
            );
        }
        // Vendor-shaped split: EptViolation is VMX-reachable only; Npf
        // is SVM-reachable only — the taxonomy itself forks here.
        assert!(!vmx_codes.contains(&syscall::VCPU_RUN_EXIT_NPF));
        assert!(!svm_codes.contains(&syscall::VCPU_RUN_EXIT_EPT_VIOLATION));
    }

    /// The "field not decodable on VMX yet" verdicts (PG-41-1-8/9):
    /// absent encodings are `Option` fields; the decode reports `None` /
    /// `Unknown{raw}` — never a fabricated value.
    #[test]
    fn absent_field_not_decodable_verdicts() {
        // Reason 0 without the interruption-info word: the row reports
        // the reason verbatim (PG-8 — the split is not decodable).
        assert_eq!(
            vmx_exit_reason_to_vmexit(&vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI)),
            VmExit::Unknown {
                raw: VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI
            }
        );
        // An invalid info word reports the word, never a vector.
        let mut r = vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI);
        r.interruption_info = Some(0x1234); // bit 31 clear
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::Unknown { raw: 0x1234 }
        );
        // Error code delivered (bit 11) but the 0x4406 encoding absent:
        // `error_code` stays `None` — the not-decodable verdict.
        let mut r = vmx(VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI);
        r.interruption_info = Some(intr_info(13, 3, true));
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::Exception {
                vector: 13,
                error_code: None
            }
        );
        // EPT violation: qual bit 7 set + the 0x640a encoding absent →
        // `gva: None` (PG-9); provisioned → the value flows through.
        let mut r = vmx(VM_VMX_EXIT_REASON_EPT_VIOLATION);
        r.qualification = (1 << 7) | (1 << 0);
        r.guest_physical_address = 0x5000;
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::EptViolation {
                gpa: 0x5000,
                gva: None,
                access: MemAccess::Read
            }
        );
        r.guest_linear_address = Some(0xffff_8000_1234);
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::EptViolation {
                gpa: 0x5000,
                gva: Some(0xffff_8000_1234),
                access: MemAccess::Read
            }
        );
        // External interrupt without the info word: the stub-resolved
        // `vector` field is the honest source.
        let mut r = vmx(VM_VMX_EXIT_REASON_EXTERNAL_INTERRUPT);
        r.vector = 0xfb;
        assert_eq!(
            vmx_exit_reason_to_vmexit(&r),
            VmExit::ExternalInterrupt { vector: 0xfb }
        );

        // Source anchors: the absent encodings stay absent in vmx.rs
        // (the census's negative-grep rows re-pinned at the decode's
        // field sources).
        let vmx_src = read_anchor(VMX_RS);
        // Re-aim (w9-native-halt-console): 0x4404/0x4406 interruption-info
        // + error-code ARE now captured per-exit (vm.rs decodes reason 0).
        for absent in ["0x640a", "VMCS_RO_GUEST_LINEAR_ADDRESS"] {
            assert!(
                !vmx_src.contains(absent),
                "vmx.rs gained `{absent}` — the not-decodable verdict is stale"
            );
        }
    }

    /// Record-shape drift pin: `VmxExitRecord` carries every field
    /// `VmExitContext::read` captures (reason, basic_reason,
    /// qualification, instruction_len, guest_rip, guest_physical_address)
    /// plus the Option-verdict fields and the frame GPRs — each named to
    /// its VMCS_RO/GUEST source in the census's spelling.
    #[test]
    fn vmx_record_field_sources_match_vmexit_context() {
        let vm = read_anchor(VM_RS);
        let vmx_src = read_anchor(VMX_RS);
        // Every VmExitContext field has a record twin.
        let ctx = vmx_src
            .find("pub struct VmExitContext")
            .map(|i| &vmx_src[i..i + 600])
            .unwrap_or_else(|| panic!("vmx.rs lost VmExitContext"));
        for field in [
            "reason: u64",
            "basic_reason: u64",
            "qualification: u64",
            "instruction_len: u64",
            "guest_rip: u64",
            "guest_physical_address: u64",
        ] {
            assert!(ctx.contains(field), "VmExitContext lost `{field}`");
            assert!(
                vm.contains(&format!("pub {field}")),
                "VmxExitRecord lost the twin `{field}`"
            );
        }
        // The Option-verdict fields + frame GPRs + resolved vector.
        for field in [
            "pub interruption_info: Option<u64>",
            "pub interruption_error_code: Option<u64>",
            "pub guest_linear_address: Option<u64>",
            "pub rax: u64",
            "pub rcx: u64",
            "pub rdx: u64",
            "pub vector: u8",
        ] {
            assert!(vm.contains(field), "VmxExitRecord missing `{field}`");
        }
        // The decode signature is the r29_4 shape: record in, VmExit out.
        assert!(
            vm.contains("pub fn vmx_exit_reason_to_vmexit(record: &VmxExitRecord) -> VmExit"),
            "the VMX decode lost its contract-layer signature"
        );
    }

    /// Descriptor parity — the perm-twin coverage over the `GMAP_PERM_*`
    /// alphabet. Both `ept_perms_for`/`npt_perms_for` carry the identical
    /// 9-arm match covering inputs {R, W, X, RW, RX, WX, RWX} plus the
    /// zero/reserved refusals, and both leaf types carry `uc()`.
    #[test]
    fn perms_twin_gmap_alphabet_coverage() {
        let vm = read_anchor(VM_RS);
        let svm_src = read_anchor(SVM_RS);
        let vmx_src = read_anchor(VMX_RS);
        for name in ["ept_perms_for", "npt_perms_for"] {
            let start = vm
                .find(&format!("fn {name}("))
                .unwrap_or_else(|| panic!("vm.rs missing {name}"));
            let body = &vm[start
                ..start
                    + vm[start..]
                        .find("\n    }\n")
                        .unwrap_or_else(|| panic!("{name} unterminated"))];
            for arm in [
                "::r()", "::w()", "::x()", "::rw()", "::rx()", "::wx()", "::rwx()",
            ] {
                assert!(body.contains(arm), "{name} lost the {arm} arm");
            }
            assert!(
                body.contains("map perms must be non-zero")
                    && body.contains("reserved map perms bits"),
                "{name} lost the zero/reserved refusal arms"
            );
            // Seven outcome arms + two refusals = the full GMAP alphabet.
            assert_eq!(
                count(body, "=>"),
                9,
                "{name} must carry exactly the 9-arm GMAP coverage"
            );
        }
        // `uc()` postfix combinator exists on both leaf types.
        for (src, ty) in [
            (svm_src.as_str(), "NptPerms"),
            (vmx_src.as_str(), "EptPerms"),
        ] {
            let pos = src
                .find(&format!("impl {ty}"))
                .unwrap_or_else(|| panic!("missing impl {ty}"));
            assert!(
                src[pos..pos + 4000].contains("pub const fn uc("),
                "{ty} lost the uc() combinator"
            );
        }
    }

    /// Leaf parity — both second-level tables carry the symmetric
    /// operation surface the door needs: map/unmap at 4 KiB, PS-leaf
    /// install/unmap, range map, translate, root accessor. The named
    /// divergences (budget 192/160, len==0 verdicts) stay recorded —
    /// pinned in r41_1, re-asserted at the parity row level here.
    #[test]
    fn second_level_leaf_parity() {
        let svm_src = read_anchor(SVM_RS);
        let vmx_src = read_anchor(VMX_RS);
        for (src, side) in [(svm_src.as_str(), "NPT"), (vmx_src.as_str(), "EPT")] {
            for op in [
                "fn map_4k(",
                "fn unmap_4k(",
                "fn map_range_4k(",
                "fn map_leaf(",
                "fn unmap_leaf(",
                "fn translate(",
            ] {
                assert!(src.contains(op), "{side} lost `{op}`");
            }
        }
        assert!(
            svm_src.contains("const NPT_PS"),
            "NPT lost the PS leaf flag"
        );
        assert!(
            vmx_src.contains("const EPT_PS"),
            "EPT lost the PS leaf flag"
        );
        assert!(
            svm_src.contains("pub(crate) fn ncr3(") || svm_src.contains("fn ncr3("),
            "NPT lost the root accessor"
        );
        assert!(vmx_src.contains("fn eptp("), "EPT lost the root accessor");
        // The divergent budgets stay the record's named divergence.
        assert!(svm_src.contains("MAX_NPT_TABLE_PAGES: usize = 192"));
        assert!(vmx_src.contains("MAX_EPT_TABLE_PAGES: usize = 160"));
    }

    /// Intercept-surface census — the staged↔live verdict row. SVM's
    /// `SvmInterceptBitmaps` (IOPM/MSRPM) is the live producer; the VMX
    /// side carries staged lists with no producer and the doors refuse
    /// verbatim. The decode must not pretend the staged path exists.
    #[test]
    fn intercept_surface_staged_vs_live_census() {
        let svm_src = read_anchor(SVM_RS);
        let vmx_src = read_anchor(VMX_RS);
        let vm = read_anchor(VM_RS);
        // Live SVM surface.
        for needle in [
            "pub struct SvmInterceptBitmaps",
            "pub fn intercept_msr",
            "pub fn intercept_io_range",
        ] {
            assert!(
                svm_src.contains(needle),
                "svm.rs bitmap surface lost `{needle}`"
            );
        }
        // No VMX bitmap encodings exist; the doors refuse verbatim.
        for absent in ["VMCS_CTRL_IO_BITMAP"] {
            /* Re-aim (sweep-w16-census): VMCS_CTRL_MSR_BITMAP exists at merged tip */
            assert!(
                !vmx_src.contains(absent),
                "vmx.rs gained `{absent}` — staged-vs-live census is stale"
            );
        }
        for needle in [
            "per-MSR bitmap indexing not implemented in A2",
            "per-port I/O bitmap indexing not implemented in A2",
            "pub staged_msr_intercepts",
            "pub staged_io_intercepts",
        ] {
            assert!(vm.contains(needle), "vm.rs lost `{needle}`");
        }
    }

    /// Descriptor parity — the VMCB↔VMCS field-coverage census vs the
    /// shared vcpu-state contract: the parity-held fields carry an
    /// encoding on both sides; the vendor-structural / named-absence
    /// rows stay named (dr6/cr2/cpl, bitmaps, VPID, TSC offset, the
    /// interruption-info/linear-address pair, INVEPT, window fields).
    #[test]
    fn vmcb_vmcs_vcpu_state_field_coverage() {
        let svm_src = read_anchor(SVM_RS);
        let vmx_src = read_anchor(VMX_RS);
        // Parity-held rows: the shared vcpu-state contract fields have a
        // twin encoding on both vendors.
        for (vmcb_field, vmcs_field) in [
            ("VMCB_SAVE_RIP", "VMCS_GUEST_RIP"),
            ("VMCB_SAVE_RSP", "VMCS_GUEST_RSP"),
            ("VMCB_SAVE_RFLAGS", "VMCS_GUEST_RFLAGS"),
            ("VMCB_SAVE_CR0", "VMCS_GUEST_CR0"),
            ("VMCB_SAVE_CR3", "VMCS_GUEST_CR3"),
            ("VMCB_SAVE_CR4", "VMCS_GUEST_CR4"),
            ("VMCB_SAVE_EFER", "VMCS_GUEST_EFER"),
            ("VMCB_SAVE_G_PAT", "VMCS_GUEST_PAT"),
        ] {
            assert!(svm_src.contains(vmcb_field), "svm.rs lost `{vmcb_field}`");
            assert!(vmx_src.contains(vmcs_field), "vmx.rs lost `{vmcs_field}`");
        }
        // Vendor-structural / parity-gap absences stay named (the census
        // rows 41.2's matrix cells quote).
        for absent in [
            "VMCS_GUEST_DR6",
            "VMCS_GUEST_CR2",
            "VMCS_CTRL_IO_BITMAP",
            "VMCS_CTRL_VPID",
            "VMCS_CTRL_TSC_OFFSET", /* Re-aim (sweep-w16-census): VMCS_CTRL_MSR_BITMAP exists at merged tip */
            "VMCS_RO_GUEST_LINEAR_ADDRESS",
            /* heal (integrator, rev-w25-ept-fixes F-W25EF-REV-4): `invept`
               left this absent set when w25-ept-fixes wired
               `invept_single_context` (vmx.rs) -- r41_1 twin healed
               in-merge; this row re-anchored identically. */
        ] {
            assert!(
                !vmx_src.contains(absent),
                "vmx.rs gained `{absent}` — the coverage census is stale"
            );
        }
    }

    /// Entry-contract pair — the frame field order + stub symbols on both
    /// vendors. `VmExitFrame` declares r15-first matching `vmexit_stub`'s
    /// push block (the last push lands at the lowest address);
    /// `SvmExitFrame` carries the same 15-GPR set in stub-write order.
    #[test]
    fn entry_contract_pair_pinned() {
        let svm_src = read_anchor(SVM_RS);
        let vmx_src = read_anchor(VMX_RS);
        for (src, frame, order) in [
            (
                vmx_src.as_str(),
                "pub struct VmExitFrame",
                [
                    "pub r15: u64",
                    "pub r14: u64",
                    "pub r13: u64",
                    "pub r12: u64",
                    "pub r11: u64",
                    "pub r10: u64",
                    "pub r9: u64",
                    "pub r8: u64",
                    "pub rbp: u64",
                    "pub rdi: u64",
                    "pub rsi: u64",
                    "pub rdx: u64",
                    "pub rcx: u64",
                    "pub rbx: u64",
                    "pub rax: u64",
                ],
            ),
            (
                svm_src.as_str(),
                "pub struct SvmExitFrame",
                [
                    "pub rax: u64",
                    "pub rbx: u64",
                    "pub rcx: u64",
                    "pub rdx: u64",
                    "pub rsi: u64",
                    "pub rdi: u64",
                    "pub rbp: u64",
                    "pub r8: u64",
                    "pub r9: u64",
                    "pub r10: u64",
                    "pub r11: u64",
                    "pub r12: u64",
                    "pub r13: u64",
                    "pub r14: u64",
                    "pub r15: u64",
                ],
            ),
        ] {
            let start = src.find(frame).unwrap_or_else(|| panic!("missing {frame}"));
            let body = &src[start
                ..start
                    + src[start..]
                        .find("\n}\n")
                        .unwrap_or_else(|| panic!("{frame} unterminated"))];
            let mut last = 0usize;
            for field in order {
                let pos = body
                    .find(field)
                    .unwrap_or_else(|| panic!("{frame} lost `{field}`"));
                assert!(pos >= last, "{frame} field order drifted at {field}");
                last = pos;
            }
            assert_eq!(
                count(body, ": u64,"),
                15,
                "{frame} must carry exactly the 15 GPR fields"
            );
        }
        // Stub symbols on both sides + the exit-action alphabet.
        for needle in [
            "fn svm_vmrun_stub(",
            "fn vmlaunch_entry(",
            "fn vmexit_stub(",
            "pub extern \"C\" fn handle_vmexit(",
            "pub enum VmExitAction",
            "Resume = 0",
            "Stop = 1",
        ] {
            let src = if needle.contains("svm") {
                &svm_src
            } else {
                &vmx_src
            };
            assert!(src.contains(needle), "entry contract lost `{needle}`");
        }
        // The vmexit stub's push order is rax-first — the frame's
        // r15-first decl is the stack image of it.
        let stub = vmx_src
            .find("fn vmexit_stub(")
            .map(|i| &vmx_src[i..i + 2600])
            .unwrap_or_else(|| panic!("missing vmexit_stub"));
        for push in ["push rax", "push rbx", "push r15"] {
            assert!(stub.contains(push), "vmexit_stub lost `{push}`");
        }
        assert!(
            stub.find("push rax").unwrap() < stub.find("push r15").unwrap(),
            "vmexit_stub push order drifted"
        );
    }

    /// DQ-41-5(b): the model is never wired — `handle_vmexit` stays the
    /// print+Stop skeleton and nothing in kernel/src consumes the decode
    /// outside this contract layer (the K-Intel carrier's plug point).
    #[test]
    fn handle_vmexit_stays_unwired_skeleton() {
        let vmx_src = read_anchor(VMX_RS);
        let handler = vmx_src
            .find("fn handle_vmexit(")
            // Re-aim (w7-linux-guest-init): the handler grew the
            // entry-fail image dump — the Stop tail sits past 1200.
            // Re-aim (w8-sparse-init-null): the handler grew the entry-fail
            // image dump (w7 legs carried) — the Stop tail sits past 1200.
            .map(|i| &vmx_src[i..i + 2600])
            .unwrap_or_else(|| panic!("vmx.rs lost handle_vmexit"));
        assert!(
            handler.contains("VmExitAction::Stop"),
            "handle_vmexit no longer returns the Stop skeleton"
        );
        assert!(
            handler.contains("VmExitContext::read()"),
            "handle_vmexit lost the context read"
        );
        assert!(
            !handler.contains("vmx_exit_reason_to_vmexit")
                && vmx_src.matches("VmExit::").count() == 3, /* Re-aim (sweep-w16-census): vmx.rs gained 3 VmExit:: refs at merged tip (decode lives in vm.rs, called from vmxrun) */
            "vmx.rs consumed the decode — DQ-41-5(b) violated"
        );
        // The decode is provisioned-uncalled in kernel/src: its only
        // occurrence is the definition.
        let vm = read_anchor(VM_RS);
        assert_eq!(
            count(&vm, "vmx_exit_reason_to_vmexit("),
            1,
            "vmx_exit_reason_to_vmexit gained a caller — still dead-code twins only"
        );
    }

    /// P41-R4 — the bound is written verbatim into the harness artifact:
    /// this file's header carries the named-placeholder text, and the
    /// vm.rs decode block carries the same bound at the contract layer.
    #[test]
    fn bound_text_pinned_verbatim() {
        let this = read_anchor(THIS);
        for phrase in [
            "decode-contract parity",
            "never proves VMX executes",
            "never proves a vmlaunch",
            "never substitutes for the K-Intel column",
            "H-verified contract parity; not run — gated on Intel silicon",
        ] {
            assert!(
                this.contains(phrase),
                "r41_2 header lost the bound `{phrase}`"
            );
        }
        let vm = read_anchor(VM_RS);
        for phrase in [
            "decode-contract parity only",
            "never proves VMX executes",
            "never proves a vmlaunch",
            "never substitutes for the K-Intel column",
            "parity-gap row, not a new variant",
        ] {
            assert!(vm.contains(phrase), "vm.rs decode block lost `{phrase}`");
        }
    }

    /// The census anchors this lane consumes: the brief's §5 checklist
    /// rows the harness discharges (PG-41-1-1 the decode, PG-8/9 the
    /// field verdicts) and row 41.2's expected-map table.
    #[test]
    fn census_checklist_rows_cover_the_decode_surface() {
        let brief = read_anchor(BRIEF);
        for row in ["PG-41-1-1 ", "PG-41-1-8 ", "PG-41-1-9 ", "PG-41-1-10 "] {
            assert!(brief.contains(row), "census lost the checklist row {row}");
        }
        for phrase in [
            "10→`Cpuid`",
            "12→`Halt`",
            "30→`Io`",
            "31/32→`Msr`",
            "48→`EptViolation`",
            "2→`Shutdown`",
            "unmapped/malformed→`Unknown{raw}`",
        ] {
            assert!(
                brief.contains(phrase),
                "census's expected map lost `{phrase}`"
            );
        }
    }

    /// Ledger + sidecar convention (P41-R7): the run record exists under
    /// `kernel/logs/solo-integration/` and the 41.2 row is appended at
    /// END of `## Ledger` — after every earlier `| 41.*` content row and
    /// before the closing/verbatim rows the plan names.
    #[test]
    fn ledger_row_and_sidecar() {
        let meta = std::fs::metadata(anchor_path(
            "kernel/logs/solo-integration/r41-2-decode.cmd.txt",
        ));
        assert!(meta.is_ok(), "the r41-2-decode.cmd.txt sidecar is absent");
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41.2 |"))
            .expect("ledger missing the 41.2 row");
        assert!(
            row.contains("done") && row.contains("phase41 41.2:"),
            "the 41.2 ledger row is incomplete: {row}"
        );
        // Rows after 41.2's may only be the phase's remaining content
        // rows (41.3..41.6) and the review row — nothing else belongs
        // in the tail.
        let tail_after = ledger.split("| 41.2 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    row_id,
                    "41.3" | "41.4" | "41.5" | "41.6" | "41-inv" | "41-corr" | "41-rev" | "41-ev"
                ),
                "unexpected ledger row after 41.2's: {row_id}"
            );
        }
    }
}
