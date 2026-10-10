//! Phase 29.4 (p29/c-vmm) — host pins for the vmm_smoke bare-payload
//! runner legs.
//!
//! Class-H evidence (P29-R8): the NRIPS precondition's source ordering,
//! the total SVM EXITCODE→`VmExit` table (exercised directly — `vm.rs`
//! is host-mounted), the twin-constant drift pins against `svm.rs`, and
//! the checked-in payload blob layout. The TCG refusal log under
//! `kernel/logs/r29-4/` is the T-class leg; the real vmrun exit matrix
//! is K-pending (AMD nested-KVM box provisioning — user-owned).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vm::{
        svm_exitcode_to_vmexit, MemAccess, SvmExitRecord, VmExit, VM_SVM_EXIT_CPUID,
        VM_SVM_EXIT_EXCP_BASE, VM_SVM_EXIT_EXCP_MAX, VM_SVM_EXIT_HLT, VM_SVM_EXIT_INTR,
        VM_SVM_EXIT_INVALID, VM_SVM_EXIT_IOIO, VM_SVM_EXIT_MSR, VM_SVM_EXIT_NMI, VM_SVM_EXIT_NPF,
        VM_SVM_EXIT_SHUTDOWN, VM_SVM_EXIT_VINTR,
    };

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

    /// The 4 KiB hand-assembled payload (P29-R7): opcode layout pinned
    /// byte-for-byte at the offsets `blob.asm` documents, tail zeroed.
    #[test]
    fn blob_layout_pinned() {
        let blob = std::fs::read(anchor_path("vmm_smoke/payload/blob.bin"))
            .unwrap_or_else(|e| panic!("blob.bin unreadable: {e}"));
        assert_eq!(blob.len(), 4096, "blob is not exactly one page");
        // mov eax,0 ; cpuid
        assert_eq!(&blob[0x00..0x08], &[0x66, 0xb8, 0, 0, 0, 0, 0x0f, 0xa2]);
        // mov edx,0xe9 ; mov al,'V' ; out dx,al
        assert_eq!(
            &blob[0x08..0x11],
            &[0x66, 0xba, 0xe9, 0, 0, 0, 0xb0, 0x56, 0xee]
        );
        // mov ecx,0xc0010114 ; rdmsr
        assert_eq!(
            &blob[0x11..0x19],
            &[0x66, 0xb9, 0x14, 0x01, 0x01, 0xc0, 0x0f, 0x32]
        );
        // mov eax,0 ; mov edx,0 ; wrmsr
        assert_eq!(
            &blob[0x19..0x27],
            &[0x66, 0xb8, 0, 0, 0, 0, 0x66, 0xba, 0, 0, 0, 0, 0x0f, 0x30]
        );
        // mov ax,[0x2000] ; hlt
        assert_eq!(&blob[0x27..0x2b], &[0xa1, 0x00, 0x20, 0xf4]);
        assert!(
            blob[0x2b..].iter().all(|b| *b == 0),
            "blob tail past the payload program is not zero-padded"
        );
        let asm = read_anchor("vmm_smoke/payload/blob.asm");
        for needle in ["[bits 16]", "cpuid", "0xC0010114", "rdmsr", "wrmsr", "hlt"] {
            assert!(asm.contains(needle), "blob.asm listing missing `{needle}`");
        }
    }

    /// Twin-constant drift pin: every `VM_SVM_EXIT_*` twin in vm.rs must
    /// match the `SVM_EXIT_*` definition it mirrors in svm.rs, plus the
    /// APM interrupt/exception window literals.
    #[test]
    fn svm_exitcode_constants_match_svm_source() {
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        let vm = read_anchor("kernel/src/vm.rs");
        for (svm_name, vm_name) in [
            ("SVM_EXIT_CPUID", "VM_SVM_EXIT_CPUID"),
            ("SVM_EXIT_HLT", "VM_SVM_EXIT_HLT"),
            ("SVM_EXIT_IOIO", "VM_SVM_EXIT_IOIO"),
            ("SVM_EXIT_MSR", "VM_SVM_EXIT_MSR"),
            ("SVM_EXIT_SHUTDOWN", "VM_SVM_EXIT_SHUTDOWN"),
            ("SVM_EXIT_NPF", "VM_SVM_EXIT_NPF"),
            ("SVM_EXIT_INVALID", "VM_SVM_EXIT_INVALID"),
        ] {
            let svm_line = svm
                .lines()
                .find(|l| l.contains(&format!("const {svm_name}:")))
                .unwrap_or_else(|| panic!("svm.rs missing `const {svm_name}`"));
            let value = svm_line
                .rsplit('=')
                .next()
                .and_then(|v| v.trim().trim_end_matches(';').split(';').next())
                .unwrap_or_else(|| panic!("svm.rs `{svm_name}` has no value"));
            let expected = format!("const {vm_name}: u64 = {value}");
            assert!(
                vm.contains(&expected),
                "vm.rs twin `{vm_name}` does not equal svm.rs `{svm_name}` ({value})"
            );
        }
        // APM interrupt-window literals the twins carry.
        assert_eq!(VM_SVM_EXIT_INTR, 0x60, "EXIT_INTR must be 0x60 (APM)");
        assert_eq!(VM_SVM_EXIT_NMI, 0x61, "EXIT_NMI must be 0x61 (APM)");
        assert_eq!(VM_SVM_EXIT_VINTR, 0x64, "EXIT_VINTR must be 0x64 (APM)");
        assert_eq!(VM_SVM_EXIT_EXCP_BASE, 0x40);
        assert_eq!(VM_SVM_EXIT_EXCP_MAX, 0x5f);
    }

    /// P29-R6: `svm_exitcode_to_vmexit` is total — every exit code maps
    /// to exactly one `VmExit`; unmapped codes produce `Unknown{raw}`.
    /// Exercised as a function (not just a source pin): the table is
    /// host-mounted through `vm.rs`.
    #[test]
    fn exit_table_is_total() {
        // CPUID — leaf/subleaf read from guest rax/rcx.
        let mut r = record(VM_SVM_EXIT_CPUID);
        r.rax = 0x8000_000a;
        r.rcx = 7;
        assert_eq!(
            svm_exitcode_to_vmexit(&r),
            VmExit::Cpuid {
                leaf: 0x8000_000a,
                subleaf: 7
            }
        );

        // IOIO — every legal size code, both directions; malformed size
        // codes land in Unknown carrying the raw attribute word.
        for (size_code, size) in [(1u8, 1u8), (2, 2), (4, 4)] {
            let mut r = record(VM_SVM_EXIT_IOIO);
            r.exitinfo1 = (0xe9u64 << 16) | ((size_code as u64) << 4); // OUT (bit0=0)
            r.rax = 0xdead_beef_1234_5678;
            let expect_value = r.rax & ((1u64 << (size as u64 * 8)) - 1);
            match svm_exitcode_to_vmexit(&r) {
                VmExit::Io {
                    port,
                    size: s,
                    write,
                    value,
                } => {
                    assert_eq!(port, 0xe9);
                    assert_eq!(s, size);
                    assert!(write);
                    assert_eq!(value, expect_value);
                }
                other => panic!("IOIO size_code {size_code} mapped to {other:?}"),
            }
            let mut rin = record(VM_SVM_EXIT_IOIO);
            rin.exitinfo1 = (0xe9u64 << 16) | ((size_code as u64) << 4) | 0x1; // IN (bit0=1)
            match svm_exitcode_to_vmexit(&rin) {
                VmExit::Io { write, value, .. } => {
                    assert!(!write);
                    assert_eq!(value, 0, "IN exits carry no guest value");
                }
                other => panic!("IOIO IN mapped to {other:?}"),
            }
        }
        let mut bad = record(VM_SVM_EXIT_IOIO);
        bad.exitinfo1 = 3 << 4; // size code 3 is architecturally invalid
        assert_eq!(
            svm_exitcode_to_vmexit(&bad),
            VmExit::Unknown { raw: bad.exitinfo1 },
            "malformed IOIO attribute word must report Unknown, not invent a size"
        );

        // MSR — read (exitinfo1 bit0=0) vs write (bit0=1, RDX:RAX).
        let mut r = record(VM_SVM_EXIT_MSR);
        r.rcx = 0xc001_0114;
        assert_eq!(
            svm_exitcode_to_vmexit(&r),
            VmExit::Msr {
                index: 0xc001_0114,
                write: false,
                value: 0
            }
        );
        let mut w = record(VM_SVM_EXIT_MSR);
        w.exitinfo1 = 1;
        w.rcx = 0xc000_0080;
        w.rax = 0x1111_2222_3333_4444;
        w.rdx = 0xaabb_ccdd_eeff_0011;
        assert_eq!(
            svm_exitcode_to_vmexit(&w),
            VmExit::Msr {
                index: 0xc000_0080,
                write: true,
                value: 0xeeff_0011_3333_4444
            }
        );

        // NPF — access decoded from the nested-#PF fault bits, GPA from
        // exitinfo2.
        for (bits, access) in [
            (0x01u64, MemAccess::Read), // P, not-present read
            (0x03, MemAccess::Write),   // P|RW
            (0x11, MemAccess::Exec),    // P|ID
            (0x10, MemAccess::Exec),    // ID without P still Exec
        ] {
            let mut r = record(VM_SVM_EXIT_NPF);
            r.exitinfo1 = bits;
            r.exitinfo2 = 0x2000;
            assert_eq!(
                svm_exitcode_to_vmexit(&r),
                VmExit::Npf {
                    gpa: 0x2000,
                    access
                },
                "NPF fault bits {bits:#x} misdecoded"
            );
        }

        // Terminals.
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_HLT)),
            VmExit::Halt
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_SHUTDOWN)),
            VmExit::Shutdown
        );

        // Interrupt window (DQ-29-8): INTR/NMI/VINTR → ExternalInterrupt,
        // vector from the resolved LAPIC line (INTR) or the delivered
        // virtual vector (VINTR).
        let mut r = record(VM_SVM_EXIT_INTR);
        r.vector = 0xe0; // e.g. LAPIC timer vector
        assert_eq!(
            svm_exitcode_to_vmexit(&r),
            VmExit::ExternalInterrupt { vector: 0xe0 }
        );
        assert_eq!(
            svm_exitcode_to_vmexit(&record(VM_SVM_EXIT_NMI)),
            VmExit::ExternalInterrupt { vector: 2 }
        );
        let mut r = record(VM_SVM_EXIT_VINTR);
        r.vector = 0x20;
        assert_eq!(
            svm_exitcode_to_vmexit(&r),
            VmExit::ExternalInterrupt { vector: 0x20 }
        );

        // All 32 exception codes — error-code vectors carry
        // `Some(exitinfo1)`, the rest carry `None`.
        const ERROR_VECTORS: [u8; 8] = [8, 10, 11, 12, 13, 14, 17, 21];
        for code in VM_SVM_EXIT_EXCP_BASE..=VM_SVM_EXIT_EXCP_MAX {
            let vector = (code - VM_SVM_EXIT_EXCP_BASE) as u8;
            let mut r = record(code);
            r.exitinfo1 = 0x5a5a;
            let expect = if ERROR_VECTORS.contains(&vector) {
                Some(0x5a5a)
            } else {
                None
            };
            assert_eq!(
                svm_exitcode_to_vmexit(&r),
                VmExit::Exception {
                    vector,
                    error_code: expect
                },
                "exception code {code:#x} misdecoded"
            );
        }

        // Every unmapped code — including the INVALID sentinel — must
        // surface as Unknown{raw}: never panic, never silent-resume.
        for code in [
            VM_SVM_EXIT_INVALID,
            0x000,
            0x62,        // SMI — a real intercept code the table leaves unmapped
            0x401,       // just past NPF
            0xffff_ffff, // sparse unallocated
        ] {
            assert_eq!(
                svm_exitcode_to_vmexit(&record(code)),
                VmExit::Unknown { raw: code },
                "unmapped exit code {code:#x} did not produce Unknown"
            );
        }
        // Sweep a dense band — totality demonstrated by absence of panic.
        for code in 0x0u64..=0x500 {
            let _ = svm_exitcode_to_vmexit(&record(code));
        }
    }

    /// P29-R5 ordering pin inside `svm_vcpu_run`: the typed
    /// `MissingCapability` gates fire BEFORE any VMCB control field or
    /// guest state is written, and before `svm_vmrun_stub` is ever
    /// reached. Currency records stay `result.is_ok()`-gated in `run()`.
    /// Under DQ-30-1(b) (Phase 30.1) `set_guest_boot_real_mode` moved to
    /// `provision_vcpu_state`, so the first VMCB write in the run arm is
    /// `set_intercepts_basic` — `VCPU_RUN` never touches guest state.
    #[test]
    fn nrips_precondition_precedes_guest_state() {
        let vm = read_anchor("kernel/src/vm.rs");
        let start = vm
            .find("fn svm_vcpu_run(")
            .unwrap_or_else(|| panic!("vm.rs missing svm_vcpu_run"));
        let body = &vm[start..];
        let pos = |needle: &str| {
            body.find(needle)
                .unwrap_or_else(|| panic!("svm_vcpu_run missing `{needle}`"))
        };
        let np = pos("MissingCapability(\"np\")");
        let nrips = pos("MissingCapability(\"nrips\")");
        let ncr3 = pos("npt.ncr3()");
        let first_vmcb_write = pos("vmcb.set_intercepts_basic()");
        let stub = pos("svm_vmrun_stub(");
        assert!(
            np < nrips && nrips < ncr3 && ncr3 < first_vmcb_write && first_vmcb_write < stub,
            "svm_vcpu_run must order np -> nrips -> ncr3 -> vmcb writes -> vmrun \
             (np={np} nrips={nrips} ncr3={ncr3} write={first_vmcb_write} stub={stub})"
        );
        // The gates must not touch the VMCB, the frame, the IRQ window,
        // or the pause flag — nothing guest-visible precedes them.
        let gate_window = &body[..nrips];
        for banned in [
            "vmcb.",
            "frame.",
            "irq_injection",
            "pause_pending",
            "svm_vmrun_stub",
        ] {
            assert!(
                !gate_window.contains(banned),
                "svm_vcpu_run touches `{banned}` before the capability gates"
            );
        }
        // §9.5: currency records are written only on a successful run.
        assert!(
            vm.contains("if result.is_ok() && completed_guest_exit {"),
            /* Re-aim (corr-ext-smp-pins): the ext-smp-concurrency grant
            added the completed_guest_exit conjunct to the currency
            gate (vm.rs:2241) so non-committed AP exits skip the
            records -- the is_ok guard survives inside the conjunct. */
            "VcpuObject::run lost the result.is_ok() currency guard"
        );
    }

    /// Refusal-path source pins: the wire marker text the TCG leg pins
    /// on, and the vmm_smoke runner carries the complete K legs behind
    /// the refusal (blob staging, both GMEM_MAPs, intercepts, run loop).
    #[test]
    fn refusal_path_source_pins() {
        let vm = read_anchor("kernel/src/vm.rs");
        for needle in [
            "MissingCapability(\"nrips\")",
            "Self::MissingCapability(s) => s",
            "SYS_ERR_VM_UNSUPPORTED",
        ] {
            assert!(vm.contains(needle), "vm.rs missing `{needle}`");
        }
        let smoke = read_anchor("vmm_smoke/src/main.rs");
        for needle in [
            "include_bytes!(\"../payload/blob.bin\")",
            "gmem_map(gmem_cptr, BLOB_FRAME_SLOT, GPA_BLOB",
            "gmem_map(gmem_cptr, SCRATCH_FRAME_SLOT, GPA_SCRATCH",
            "vm_set_io_intercept(",
            "vm_set_msr_intercept(",
            "vcpu_run(vcpu_cptr",
            "[VMM] VCPU_RUN refused: nrips",
            "vcpu_pause(vcpu_cptr)",
        ] {
            assert!(smoke.contains(needle), "vmm_smoke missing `{needle}`");
        }
    }
}
