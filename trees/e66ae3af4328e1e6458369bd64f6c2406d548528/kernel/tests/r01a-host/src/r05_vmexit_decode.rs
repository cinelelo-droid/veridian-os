//! R0.5 B2 (Phase 12 step 12.3) — host decode skeleton for the unified
//! `VmExit` taxonomy (docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md §3).
//!
//! The kernel backends' exit record types (`VmExitContext`, `PortIoExit`,
//! `SvmExitSnapshot`, `SvmIoioExit`) are NOT host-reachable — they live in
//! `no_std` kernel sources that perform VMCS/VMCB accesses — so this module
//! is a **pure decode-model over the captured field layout** (the honest
//! form per PLAN-PHASE12 B2): raw records mirror the exact fields the
//! backends capture at exit, and the decode tables mirror the audited §3.1/
//! §5.2 mapping. No kernel code is compiled or changed by this test.
//!
//! Kernel anchors mirrored here:
//!   - vmx.rs:214-219  EXIT_REASON_* (CPUID=10, HLT=12, IO=30, RDMSR=31,
//!                     WRMSR=32, EPT_VIOLATION=48)
//!   - vmx.rs:2298     VmExitContext::read (reason & 0xffff, qualification,
//!                     instruction_len, guest_rip, guest_gpa)
//!   - vmx.rs:~3171    PortIoExit::decode (qualification layout)
//!   - svm.rs:202-208  SVM_EXIT_* (CPUID 0x72, HLT 0x78, IOIO 0x7b,
//!                     MSR 0x7c, SHUTDOWN 0x7f, NPF 0x400, INVALID=u64::MAX)
//!   - svm.rs:839-861  SvmExitSnapshot (exitcode, exitinfo1/2, rip, nrip)
//!   - svm.rs:890-905  SvmIoioExit::decode (exitinfo1 layout)
//!   - svm.rs:2753-2820 Linux smoke dispatch arms

/// Unified exit reported to the VMM component handler (R0_5 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmExit {
    Halt,
    Io {
        port: u16,
        size: u8,
        write: bool,
        value: u64,
    },
    Msr {
        index: u32,
        write: bool,
        value: u64,
    },
    Cpuid {
        leaf: u32,
        subleaf: u32,
    },
    Exception {
        vector: u8,
        error_code: Option<u64>,
    },
    EptViolation {
        gpa: u64,
        gva: Option<u64>,
        access: MemAccess,
    },
    Npf {
        gpa: u64,
        access: MemAccess,
    },
    Shutdown,
    InvalidInstruction,
    ExternalInterrupt {
        vector: u8,
    },
    Timer,
    NestedPagingFailure,
    Debug,
    Pause,
    Unknown {
        raw: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemAccess {
    pub read: bool,
    pub write: bool,
    pub exec: bool,
}

/// Raw VMX exit record — mirrors `VmExitContext` (vmx.rs:465-475,2298).
#[derive(Debug, Clone, Copy)]
pub struct VmxExitRecord {
    pub basic_reason: u64,
    pub qualification: u64,
    pub instruction_len: u64,
    pub guest_rip: u64,
    pub guest_gpa: u64,
    /// `frame.rax` / `frame.rcx` for CPUID and I/O data.
    pub rax: u64,
    pub rcx: u64,
}

/// Raw SVM exit record — mirrors `SvmExitSnapshot` (svm.rs:839-845).
#[derive(Debug, Clone, Copy)]
pub struct SvmExitRecord {
    pub exitcode: u64,
    pub exitinfo1: u64,
    pub exitinfo2: u64,
    pub rip: u64,
    pub nrip: u64,
    /// Guest RAX for CPUID/IO data; guest ECX for the MSR index.
    pub rax: u64,
    pub rcx: u64,
}

// Backend constants — mirror kernel sources (vmx.rs:214-219,
// svm.rs:202-208). The audited §3.1/§5.2 table lists these as hex.
pub const VMX_REASON_CPUID: u64 = 10; // 0x000a
pub const VMX_REASON_HLT: u64 = 12; // 0x000c
pub const VMX_REASON_IO_INSTRUCTION: u64 = 30; // 0x001e
pub const VMX_REASON_RDMSR: u64 = 31; // 0x001f
pub const VMX_REASON_WRMSR: u64 = 32; // 0x0020
pub const VMX_REASON_EPT_VIOLATION: u64 = 48; // 0x0030

pub const SVM_EXIT_CPUID: u64 = 0x072;
pub const SVM_EXIT_HLT: u64 = 0x078;
pub const SVM_EXIT_IOIO: u64 = 0x07b;
pub const SVM_EXIT_MSR: u64 = 0x07c;
pub const SVM_EXIT_SHUTDOWN: u64 = 0x07f;
pub const SVM_EXIT_NPF: u64 = 0x400;
pub const SVM_EXIT_INVALID: u64 = u64::MAX;

/// VMX I/O qualification decode — mirrors `PortIoExit::decode`
/// (SDM: size [2:0] {0:1B,1:2B,3:4B}, direction bit 3, string bit 4,
/// rep bit 5, port [31:16]).
fn vmx_io_decode(qualification: u64, rax: u64) -> Option<VmExit> {
    let size = match qualification & 0x7 {
        0 => 1u8,
        1 => 2,
        3 => 4,
        _ => return None,
    };
    let mask = match size {
        1 => 0xffu64,
        2 => 0xffff,
        4 => 0xffff_ffff,
        _ => return None,
    };
    Some(VmExit::Io {
        port: ((qualification >> 16) & 0xffff) as u16,
        size,
        write: qualification & (1 << 3) == 0, // bit 3 clear = OUT
        value: rax & mask,
    })
}

/// SVM IOIO exitinfo1 decode — mirrors `SvmIoioExit::decode` (svm.rs:890):
/// type bit 0, string bit 2, rep bit 3, size one-hot [6:4] {1:1B,2:2B,4:4B},
/// port [31:16].
fn svm_ioio_decode(exitinfo1: u64, rax: u64) -> Option<VmExit> {
    let size = match (exitinfo1 >> 4) & 0x7 {
        1 => 1u8,
        2 => 2,
        4 => 4,
        _ => return None,
    };
    let mask = match size {
        1 => 0xffu64,
        2 => 0xffff,
        4 => 0xffff_ffff,
        _ => return None,
    };
    Some(VmExit::Io {
        port: ((exitinfo1 >> 16) & 0xffff) as u16,
        size,
        write: exitinfo1 & 1 == 0, // bit 0 set = IN
        value: rax & mask,
    })
}

/// Decode a VMX exit record into the unified taxonomy — mirrors the
/// `handle_vmexit` dispatch arms (vmx.rs:3025-3168): every reason the
/// backend can emit on the Linux-smoke path maps to a `VmExit` variant;
/// anything else is `Unknown` (the kernel logs and stops on it).
pub fn decode_vmx(rec: &VmxExitRecord) -> VmExit {
    match rec.basic_reason {
        VMX_REASON_CPUID => VmExit::Cpuid {
            leaf: rec.rax as u32,
            subleaf: rec.rcx as u32,
        },
        VMX_REASON_IO_INSTRUCTION => {
            vmx_io_decode(rec.qualification, rec.rax).unwrap_or(VmExit::Unknown {
                raw: rec.qualification,
            })
        }
        VMX_REASON_RDMSR | VMX_REASON_WRMSR => VmExit::Msr {
            index: rec.rcx as u32,
            write: rec.basic_reason == VMX_REASON_WRMSR,
            value: rec.rax,
        },
        VMX_REASON_EPT_VIOLATION => VmExit::EptViolation {
            gpa: rec.guest_gpa,
            gva: None,
            access: MemAccess {
                read: rec.qualification & 1 != 0,
                write: rec.qualification & 2 != 0,
                exec: rec.qualification & 4 != 0,
            },
        },
        VMX_REASON_HLT => VmExit::Halt,
        other => VmExit::Unknown { raw: other },
    }
}

/// Decode an SVM exit record into the unified taxonomy — mirrors the Linux
/// smoke dispatch (svm.rs:2753-2819). `SVM_EXIT_INVALID` is a host-side
/// VMRUN entry failure, not a guest exit — it surfaces as `Unknown` here;
/// the VMM observes it as a `run()` error (named coverage note, §8.3).
pub fn decode_svm(rec: &SvmExitRecord) -> VmExit {
    match rec.exitcode {
        SVM_EXIT_CPUID => VmExit::Cpuid {
            leaf: rec.rax as u32,
            subleaf: rec.rcx as u32,
        },
        SVM_EXIT_IOIO => svm_ioio_decode(rec.exitinfo1, rec.rax).unwrap_or(VmExit::Unknown {
            raw: rec.exitinfo1,
        }),
        SVM_EXIT_MSR => VmExit::Msr {
            index: rec.rcx as u32,
            write: rec.exitinfo1 & 1 != 0, // EXITINFO1 bit 0: 0=rdmsr, 1=wrmsr
            value: rec.rax,
        },
        SVM_EXIT_NPF => VmExit::Npf {
            gpa: rec.exitinfo2,
            access: MemAccess {
                read: rec.exitinfo1 & 1 != 0,
                write: rec.exitinfo1 & 2 != 0,
                exec: rec.exitinfo1 & 4 != 0,
            },
        },
        SVM_EXIT_HLT => VmExit::Halt,
        SVM_EXIT_SHUTDOWN => VmExit::Shutdown,
        other => VmExit::Unknown { raw: other },
    }
}

/// Exits each backend can emit on the Linux-smoke path → unified class.
/// Mirrors vmx.rs:3025-3168 dispatch + svm.rs:2753-2819 dispatch.
#[cfg(test)]
const VMX_SMOKE_EXITS: [u64; 6] = [10, 12, 30, 31, 32, 48];
#[cfg(test)]
const SVM_SMOKE_EXITS: [u64; 6] = [0x072, 0x078, 0x07b, 0x07c, 0x07f, 0x400];

#[cfg(test)]
mod tests {
    use super::*;

    fn vmx(reason: u64) -> VmxExitRecord {
        VmxExitRecord {
            basic_reason: reason,
            qualification: 0,
            instruction_len: 1,
            guest_rip: 0x1000,
            guest_gpa: 0x2000,
            rax: 0,
            rcx: 0,
        }
    }

    fn svm(exitcode: u64) -> SvmExitRecord {
        SvmExitRecord {
            exitcode,
            exitinfo1: 0,
            exitinfo2: 0,
            rip: 0x1000,
            nrip: 0x1001,
            rax: 0,
            rcx: 0,
        }
    }

    /// Every exit the VMX backend can emit on the smoke path decodes to a
    /// non-Unknown unified variant (coverage, R0_5 §7 checklist).
    #[test]
    fn vmx_smoke_exits_all_covered() {
        for &reason in &VMX_SMOKE_EXITS {
            let mut rec = vmx(reason);
            if reason == VMX_REASON_IO_INSTRUCTION {
                rec.qualification = 0xe9 << 16; // port 0xe9, size code 0 = 1B, OUT
            }
            let exit = decode_vmx(&rec);
            assert!(
                !matches!(exit, VmExit::Unknown { .. }),
                "VMX reason {reason:#x} must decode to a named variant"
            );
        }
    }

    /// Same coverage over the SVM Linux-smoke dispatch set.
    #[test]
    fn svm_smoke_exits_all_covered() {
        for &code in &SVM_SMOKE_EXITS {
            let mut rec = svm(code);
            if code == SVM_EXIT_IOIO {
                rec.exitinfo1 = (0xe9u64 << 16) | (1 << 4); // port 0xe9, SZ8, OUT
            }
            let exit = decode_svm(&rec);
            assert!(
                !matches!(exit, VmExit::Unknown { .. }),
                "SVM exitcode {code:#x} must decode to a named variant"
            );
        }
    }

    /// Cross-backend parity: the same logical exit decodes to the same
    /// unified class on both backends.
    #[test]
    fn cross_backend_parity_for_shared_classes() {
        let pairs = [
            (VmExit::Halt, decode_vmx(&vmx(VMX_REASON_HLT)), decode_svm(&svm(SVM_EXIT_HLT))),
            (
                VmExit::Shutdown,
                VmExit::Unknown { raw: 2 }, // VMX has no shutdown exit: triple fault → Unknown
                decode_svm(&svm(SVM_EXIT_SHUTDOWN)),
            ),
        ];
        assert!(matches!(pairs[0].1, VmExit::Halt) && matches!(pairs[0].2, VmExit::Halt));
        assert!(matches!(pairs[1].2, VmExit::Shutdown));

        let cpuid_v = decode_vmx(&VmxExitRecord { rax: 7, rcx: 1, ..vmx(VMX_REASON_CPUID) });
        let cpuid_s = decode_svm(&SvmExitRecord { rax: 7, rcx: 1, ..svm(SVM_EXIT_CPUID) });
        assert_eq!(
            cpuid_v,
            VmExit::Cpuid { leaf: 7, subleaf: 1 },
            "VMX CPUID decode"
        );
        assert_eq!(cpuid_v, cpuid_s, "CPUID must decode identically");

        let wrmsr = decode_vmx(&VmxExitRecord { rcx: 0xc000_0080, ..vmx(VMX_REASON_WRMSR) });
        assert!(matches!(wrmsr, VmExit::Msr { index: 0xc000_0080, write: true, .. }));
        let svm_wrmsr = decode_svm(&SvmExitRecord { exitinfo1: 1, rcx: 0xc000_0080, ..svm(SVM_EXIT_MSR) });
        assert!(matches!(svm_wrmsr, VmExit::Msr { index: 0xc000_0080, write: true, .. }));
    }

    /// Golden vectors for both I/O decodes — identical logical OUT to port
    /// 0xe9 must produce identical `VmExit::Io` on both backends.
    #[test]
    fn io_decode_golden_vectors_parity() {
        // VMX: qualification = port<<16 | size-code(0=1B) | direction(0=OUT).
        let vmx_io = vmx_io_decode(0xe9 << 16, 0x41).unwrap();
        // SVM: exitinfo1 = port<<16 | SZ8(1<<4) | type(0=OUT).
        let svm_io = svm_ioio_decode((0xe9u64 << 16) | (1 << 4), 0x41).unwrap();
        let expected = VmExit::Io { port: 0xe9, size: 1, write: true, value: 0x41 };
        assert_eq!(vmx_io, expected);
        assert_eq!(svm_io, expected);

        // IN, word, port 0x3f8.
        let vmx_in = vmx_io_decode((0x3f8 << 16) | 1 | (1 << 3), 0xaa55).unwrap();
        let svm_in = svm_ioio_decode((0x3f8u64 << 16) | (2 << 4) | 1, 0xaa55).unwrap();
        let expected_in = VmExit::Io { port: 0x3f8, size: 2, write: false, value: 0xaa55 };
        assert_eq!(vmx_in, expected_in);
        assert_eq!(svm_in, expected_in);

        // Bad size codes reject, never panic.
        assert!(vmx_io_decode(2, 0).is_none()); // size code 2 invalid on VMX
        assert!(svm_ioio_decode(3 << 4, 0).is_none()); // non-one-hot invalid on SVM
    }

    /// Unmapped/unknown codes are classified, not lost — mirrors the
    /// backends' `_` arms that log + stop.
    #[test]
    fn unknown_exits_classify_not_panic() {
        assert_eq!(
            decode_vmx(&vmx(0xffff)),
            VmExit::Unknown { raw: 0xffff }
        );
        assert_eq!(
            decode_svm(&svm(0x062)),
            VmExit::Unknown { raw: 0x062 } // SMI — unmapped by design
        );
        // SVM_EXIT_INVALID (VMRUN entry failure) surfaces as Unknown here.
        assert_eq!(
            decode_svm(&svm(SVM_EXIT_INVALID)),
            VmExit::Unknown { raw: u64::MAX }
        );
    }

    /// The audited §3.1/§5.2 constants (post-12.2 corrections) are what the
    /// decode table uses — guards the doc fix against regression.
    #[test]
    fn constants_match_audited_table() {
        assert_eq!(VMX_REASON_IO_INSTRUCTION, 0x001e);
        assert_eq!(VMX_REASON_HLT, 0x000c);
        assert_eq!(VMX_REASON_RDMSR, 0x001f);
        assert_eq!(VMX_REASON_WRMSR, 0x0020);
        assert_eq!(VMX_REASON_EPT_VIOLATION, 0x0030);
        assert_eq!(SVM_EXIT_CPUID, 0x072);
        assert_eq!(SVM_EXIT_HLT, 0x078);
        assert_eq!(SVM_EXIT_IOIO, 0x07b);
        assert_eq!(SVM_EXIT_MSR, 0x07c);
        assert_eq!(SVM_EXIT_SHUTDOWN, 0x07f);
        assert_eq!(SVM_EXIT_NPF, 0x400);
        assert_eq!(SVM_EXIT_INVALID, u64::MAX);
    }
}
