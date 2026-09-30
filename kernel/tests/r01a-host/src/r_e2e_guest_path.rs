//! e2e-guest-path (feat/e2e-guest-path): the Linux guest driven to the
//! deepest honest point on the TCG-SVM carrier.
//!
//! What this lane lands and what these pins hold:
//! - decision (a): STAR/LSTAR/CSTAR/SFMASK/KERNEL_GS_BASE are
//!   kernel-owned guest MSRs on both vendors -- the exact set, the
//!   in-kernel exit service semantics (driven against the mounted
//!   `kernel/src/vm.rs`), the VMX entry-window exchange and the SVM
//!   MSRPM pass-through;
//! - the SVM intercept-all IOPM/MSRPM posture, the EFER door
//!   SVME force + LMA compose, the kernel-side `RIP := NRIP` advance
//!   (semantics driven against vm.rs) and the untouched NRIPS gate;
//! - the carrier evidence verbatim (stock refusal, patched stall), the
//!   parked init/shell legs, the lane doc, the TRACK-U END row, the
//!   sidecar and this module's lib.rs END decl.
//!
//! The carrier is emulated silicon (QEMU TCG-SVM), not KVM-Intel
//! evidence; host pins are the ceiling of proof past the stall.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vm::{
        kernel_owned_guest_msr_slot, service_kernel_owned_msr_exit, svm_exit_advances_rip,
        svm_exitcode_to_vmexit, SvmExitRecord, VmExit, KERNEL_OWNED_GUEST_MSRS, VM_SVM_EXIT_CPUID, VM_SVM_EXIT_HLT, VM_SVM_EXIT_IOIO,
        VM_SVM_EXIT_MSR, VM_SVM_EXIT_NPF, VM_SVM_EXIT_SHUTDOWN,
    };

    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LANE_DOC: &str = "docs/tracku/E2E_GUEST_PATH.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-guest-path.cmd.txt";
    const LOG_DIR: &str = "kernel/logs/e2e-guest-path";
    const RUNNER: &str = "tools/run-e2e-guest-tcg.sh";

    fn body_of<'a>(src: &'a str, sig: &str) -> &'a str {
        let at = src.find(sig).unwrap_or_else(|| panic!("`{sig}` gone"));
        let rest = &src[at..];
        let open = rest.find('{').expect("fn body open");
        let mut depth = 0usize;
        for (i, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("`{sig}` body unterminated")
    }

    fn read_bytes_lossy(rel: &str) -> String {
        let bytes = std::fs::read(anchor_path(rel)).unwrap_or_else(|_| panic!("{rel} unreadable"));
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Decision (a): the kernel-owned set is exactly the five syscall
    /// MSRs, in the order the VMX image and the exchange use.
    #[test]
    fn kernel_owned_set_is_the_syscall_msrs() {
        assert_eq!(
            KERNEL_OWNED_GUEST_MSRS,
            [0xc000_0081, 0xc000_0082, 0xc000_0083, 0xc000_0084, 0xc000_0102]
        );
        for (i, &m) in KERNEL_OWNED_GUEST_MSRS.iter().enumerate() {
            assert_eq!(kernel_owned_guest_msr_slot(m), Some(i));
        }
        // The VMM-owned neighbours stay VMM-owned: EFER, FS/GS base,
        // TSC_AUX, SYSENTER.
        for m in [0xc000_0080u32, 0xc000_0100, 0xc000_0101, 0xc000_0103, 0x174, 0x175, 0x176] {
            assert_eq!(kernel_owned_guest_msr_slot(m), None, "{m:#x} must reach the VMM");
        }
    }

    /// The in-kernel service: writes land in the per-vCPU image, reads
    /// return it as EDX:EAX halves, and every other exit passes through
    /// untouched.
    #[test]
    fn kernel_owned_exit_service_semantics() {
        let mut image = [0u64; 5];
        let mut out = Some((1, 1));
        let w = VmExit::Msr { index: 0xc000_0082, write: true, value: 0xffff_ffff_8160_0000 };
        assert!(service_kernel_owned_msr_exit(&w, &mut image, &mut out));
        assert_eq!(image[1], 0xffff_ffff_8160_0000);
        assert_eq!(out, None);
        let r = VmExit::Msr { index: 0xc000_0082, write: false, value: 0 };
        assert!(service_kernel_owned_msr_exit(&r, &mut image, &mut out));
        assert_eq!(out, Some((0x8160_0000, 0xffff_ffff)));
        let before = image;
        let efer = VmExit::Msr { index: 0xc000_0080, write: true, value: 0x901 };
        assert!(!service_kernel_owned_msr_exit(&efer, &mut image, &mut out));
        assert!(!service_kernel_owned_msr_exit(&VmExit::Halt, &mut image, &mut out));
        assert_eq!(image, before, "a VMM-owned exit touched the kernel image");
        // A write the host could not load at the next entry is refused
        // (reaches the VMM) and leaves the image untouched.
        for (index, value) in [
            (0xc000_0082u32, 0x0000_8000_0000_0000u64),
            (0xc000_0083, 0xffff_7fff_ffff_ffff),
            (0xc000_0102, 0x0001_0000_0000_0000),
            (0xc000_0084, 1u64 << 32),
        ] {
            let bad = VmExit::Msr { index, write: true, value };
            assert!(!service_kernel_owned_msr_exit(&bad, &mut image, &mut out), "{index:#x} {value:#x}");
            assert_eq!(image, before, "a refused write touched the kernel image");
        }
        let ok = VmExit::Msr { index: 0xc000_0102, write: true, value: 0xffff_8000_0000_0000 };
        assert!(service_kernel_owned_msr_exit(&ok, &mut image, &mut out));
        let star = VmExit::Msr { index: 0xc000_0081, write: true, value: u64::MAX };
        assert!(service_kernel_owned_msr_exit(&star, &mut image, &mut out), "STAR has no canonical form");
    }

    /// VMX arm: the exits are serviced in-kernel inside a re-entry loop
    /// that still ends on a latched kick; the pinned run call is intact.
    #[test]
    fn vmx_services_kernel_owned_exits_in_kernel() {
        let vm = read_anchor(VM_RS);
        let at = vm.find("service_kernel_owned_msr_exit(\n").expect("VMX arm service call gone");
        let arm = &vm[at.saturating_sub(900)..at + 700];
        for needle in [
            "loop {",
            "crate::arch::x86_64::vmxrun::vcpu_run(vcpu, vm, gmem, cpu, vmcs, regs)?",
            "&mut vmcs.guest_syscall_msrs,",
            "break Ok(exit);",
            "regs.frame.rax = rax;",
            "regs.frame.rdx = rdx;",
            "kick_pending.swap(false, Ordering::AcqRel)",
            "break Ok(VmExit::Kick);",
        ] {
            assert!(arm.contains(needle), "VMX kernel-owned loop lost `{needle}`");
        }
        // No MSR bitmap: the r41 census keeps VMCS_CTRL_MSR_BITMAP absent.
        assert!(!read_anchor(VMX_RS).contains("VMCS_CTRL_MSR_BITMAP"));
    }

    /// VMX entry window: the image is exchanged in before and out after
    /// both entry flavours, inside the two IRQ-masked closures.
    #[test]
    fn vmx_exchange_brackets_both_entries() {
        let vmx = read_anchor(VMX_RS);
        let ex = body_of(&vmx, "pub(crate) unsafe fn exchange_guest_syscall_msrs(");
        for needle in ["crate::vm::KERNEL_OWNED_GUEST_MSRS", "read_msr(msr)", "write_msr(msr, load[i])"] {
            assert!(ex.contains(needle), "exchange lost `{needle}`");
        }
        assert!(vmx.contains("guest_syscall_msrs: [0; 5]"), "Vmcs image not zero-initialised");
        let run = read_anchor(VMXRUN_RS);
        assert_eq!(run.matches("without_interrupts").count(), 2);
        for entry in ["vmlaunch_entry", "vmresume_entry"] {
            let seq = format!(
                "let host_msrs = vmx::exchange_guest_syscall_msrs(guest_msrs);\n            \
                 let status = vmx::{entry}(&regs.frame);\n            \
                 *guest_msrs = vmx::exchange_guest_syscall_msrs(&host_msrs);"
            );
            assert!(run.contains(&seq), "{entry} not bracketed by the exchange");
        }
    }

    /// SVM posture: intercept-all IOPM/MSRPM, then the kernel-owned set
    /// passed through (VMLOAD/VMSAVE switch it); armed from `new()`.
    #[test]
    fn svm_intercept_all_posture() {
        let svm = read_anchor(SVM_RS);
        let arm = body_of(&svm, "fn arm_default_posture(");
        for needle in [
            "write_bytes(self.iopm.virt as *mut u8, 0xff, IOPM_MAP_BYTES)",
            "MSRPM_RANGE_BASES.len() * MSRPM_RANGE_BYTES",
            "for msr in crate::vm::KERNEL_OWNED_GUEST_MSRS",
            "self.intercept_msr(msr, true, true, false)?",
        ] {
            assert!(arm.contains(needle), "posture lost `{needle}`");
        }
        assert!(svm.contains("const IOPM_MAP_BYTES: usize = 12 * 1024;"));
        assert!(svm.contains("const IOPM_ORDER: usize = 2;"), "IOPM must stay 16 KiB (>= 12 KiB fill)");
        assert!(svm.contains("const MSRPM_ORDER: usize = 1;"), "MSRPM must stay 8 KiB (>= 6 KiB fill)");
        let new = body_of(&svm, "impl SvmInterceptBitmaps {");
        assert!(new.contains("arm_default_posture()"), "new() no longer arms the posture");
        // VMLOAD/VMSAVE still ride the run stub -- the pass-through is
        // only sound while they switch the set.
        let stub = body_of(&svm, "pub(crate) unsafe fn svm_vmrun_stub(");
        assert!(stub.contains("VMSAVE") && stub.contains("VMLOAD"));
    }

    /// SVM EFER door: SVME forced (VMEXIT_INVALID otherwise), LMA
    /// composed from LME && CR0.PG, reads return the VMCB word; no
    /// teardown SVME restore appears (r41_1 invariant kept).
    #[test]
    fn svm_efer_door_compose() {
        let svm = read_anchor(SVM_RS);
        for needle in [
            "36..=39 => self.read_u64(SREG_CR_FIELDS[idx - 36]),",
            "let cr0 = self.read_u64(VMCB_SAVE_CR0)?;",
            "if value & EFER_LME != 0 && cr0 & CR0_PG != 0 {",
            "self.write_u64(VMCB_SAVE_EFER, (value & !EFER_LMA) | lma | EFER_SVME)",
            "const CR0_PG: u64 = 1 << 31;",
            "36 => {",
            "self.sreg_write(39, efer)",
            "37..=38 => self.write_u64(SREG_CR_FIELDS[idx - 36], value),",
        ] {
            assert!(svm.contains(needle), "EFER door lost `{needle}`");
        }
        assert!(!svm.contains("& !EFER_SVME") && !svm.contains("&!EFER_SVME"));
    }

    /// SVM `RIP := NRIP`: instruction intercepts only, valid forward
    /// NRIP only, after the kick fold; the NRIPS gate is untouched.
    #[test]
    fn svm_rip_advance_semantics_and_gate() {
        for code in [VM_SVM_EXIT_CPUID, VM_SVM_EXIT_HLT, VM_SVM_EXIT_IOIO, VM_SVM_EXIT_MSR, 0x077, 0x080, 0x081] {
            assert!(svm_exit_advances_rip(code, 0, 0x1000, 0x1002), "{code:#x} must advance");
        }
        for code in [VM_SVM_EXIT_NPF, VM_SVM_EXIT_SHUTDOWN, 0x040, 0x04e, 0x060, 0x061] {
            assert!(!svm_exit_advances_rip(code, 0, 0x1000, 0x1002), "{code:#x} must re-run");
        }
        assert!(!svm_exit_advances_rip(VM_SVM_EXIT_CPUID, 0, 0x1000, 0), "zero NRIP");
        assert!(!svm_exit_advances_rip(VM_SVM_EXIT_CPUID, 0, 0x1000, 0x1000), "non-forward NRIP");
        assert!(!svm_exit_advances_rip(VM_SVM_EXIT_CPUID, 0, 0x1000, 0x0fff), "backward NRIP");
        assert!(!svm_exit_advances_rip(VM_SVM_EXIT_CPUID, 0, 0x1000, 0x1010), "> 15-byte insn");
        assert!(svm_exit_advances_rip(VM_SVM_EXIT_IOIO, 0x1, 0x1000, 0x100f));
        // String INS/OUTS (EXITINFO1 bit 2) is never retired unemulated.
        assert!(!svm_exit_advances_rip(VM_SVM_EXIT_IOIO, 0x4, 0x1000, 0x1002), "string IO retired");
        assert!(!svm_exit_advances_rip(VM_SVM_EXIT_IOIO, 0x5, 0x1000, 0x1002), "string IN retired");
        assert!(svm_exit_advances_rip(VM_SVM_EXIT_CPUID, 0x4, 0x1000, 0x1002), "bit 2 is IOIO-only");
        // OUTSB to 0x3f8 (size8, string) decodes Unknown, never a scalar Io.
        let outs = SvmExitRecord {
            exitcode: VM_SVM_EXIT_IOIO,
            exitinfo1: (0x3f8 << 16) | 0x10 | 0x4,
            exitinfo2: 0,
            exitintinfo: 0,
            rip: 0x1000,
            nrip: 0x1002,
            rax: 0x41,
            rcx: 0,
            rdx: 0,
            vector: 0,
        };
        assert!(matches!(svm_exitcode_to_vmexit(&outs), VmExit::Unknown { .. }), "string IO decoded scalar");
        let outb = SvmExitRecord { exitinfo1: (0x3f8 << 16) | 0x10, ..outs };
        assert!(matches!(svm_exitcode_to_vmexit(&outb), VmExit::Io { port: 0x3f8, write: true, .. }));
        let vm = read_anchor(VM_RS);
        let run = body_of(&vm, "fn svm_vcpu_run(");
        assert!(run.contains("if !caps.features.nrips {"), "NRIPS gate weakened");
        assert!(run.contains("return Err(VmmError::MissingCapability(\"nrips\"));"));
        let kick = run.find("kick_pending.swap(false, Ordering::AcqRel)").expect("kick fold");
        let adv = run
            .find("if svm_exit_advances_rip(raw_exitcode, record.exitinfo1, record.rip, record.nrip) {")
            .expect("advance gone");
        let hlt = run.find("raw_exitcode == VM_SVM_EXIT_HLT && pause_consumed").expect("HLT fold");
        assert!(kick < adv && adv < hlt, "advance must sit after the kick fold, before HLT/pause");
        assert!(run.contains("vmcb.set_guest_rip(record.nrip)"));
    }

    /// The VMM's `Unsupported` row names the whole kernel-owned set;
    /// only a refused VMX write (non-canonical / reserved bits) reaches it.
    #[test]
    fn vmm_unsupported_row_kept_verbatim() {
        let c = read_anchor(CONSUMER_RS);
        assert!(c.contains("Only a VMX write the host cannot load"));
        assert!(c.contains("0xC000_0102 | 0xC000_0081 | 0xC000_0082 | 0xC000_0083 | 0xC000_0084 => MsrWrite::Unsupported,"));
        assert!(c.contains("e2e-guest-path (decision a): the `Unsupported` arm is now"));
        // Every kernel-owned MSR a refused write can surface is classified
        // Unsupported (counted + logged), never silently swallowed.
        for msr in KERNEL_OWNED_GUEST_MSRS {
            assert_eq!(
                crate::vmm_boot::consumer::msr_write_kind(msr),
                crate::vmm_boot::consumer::MsrWrite::Unsupported,
                "{msr:#x} not Unsupported"
            );
        }
    }

    /// Carrier evidence, verbatim: stock TCG keeps the pinned refusal;
    /// the patched carrier boots Linux to the named stall, and the
    /// kernel-owned MSRs never surface to the VMM.
    #[test]
    fn carrier_logs_verbatim() {
        let stock = read_bytes_lossy(&format!("{LOG_DIR}/carrier-stock-qemu.tcg-svm.log"));
        for needle in ["[SVM] feature nrips=false", "[VMM] VCPU_RUN refused: nrips"] {
            assert!(stock.contains(needle), "stock log missing `{needle}`");
        }
        assert!(!stock.contains("[guest]"), "stock carrier cannot reach the guest");
        let log = read_bytes_lossy(&format!("{LOG_DIR}/carrier-patched-qemu.tcg-svm.log"));
        for needle in [
            "-accel tcg -cpu max,+svm,+npt,+nrip-save",
            "[SVM] feature nrips=true",
            "[vmm_smoke] vcpu_run[0] exit=CPUID p0=0x0 p1=0x0",
            "[vmm_smoke] vcpu_run[1] exit=IO p0=0x10100e9 p1=0x56",
            "[vmm_smoke] vcpu_run[2] exit=MSR p0=0xc0010114 p1=0x0",
            "[vmm_smoke] vcpu_run[3] exit=MSR p0=0x1c0010114 p1=0x0",
            "[vmm_smoke] vcpu_run[4] exit=NPF p0=0x6000 p1=0x0",
            "[vmm_smoke] w4 vcpu authored: flat-32 entry at gpa 0x100000",
            "[vmm_smoke] w8 msr w0xc0000080=0x901",
            "[guest] [    0.000000] Command line: console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr",
            "[guest] [    0.000000] tsc: Unable to calibrate against PIT",
            "[guest] [    0.000000] tsc: Marking TSC unstable due to could not calculate TSC khz",
        ] {
            assert!(log.contains(needle), "patched log missing `{needle}`");
        }
        for dead in ["w4 exit 15 p0=0xffffffff", "w4 guest shutdown", "Run /init as init process"] {
            assert!(!log.contains(dead), "patched log carries `{dead}`");
        }
        for msr in ["c0000081", "c0000082", "c0000083", "c0000084", "c0000102"] {
            assert!(!log.contains(&format!("w8 msr w0x{msr}")), "{msr} surfaced to the VMM");
            assert!(!log.contains(&format!("w8 msr r0x{msr}")), "{msr} surfaced to the VMM");
        }
        assert!(log.contains("[vmm_smoke] w8 msr w0x174=0x10"), "SYSENTER must still reach the VMM");
        let last_guest = log.lines().filter(|l| l.starts_with("[guest]")).last().expect("guest lines");
        assert_eq!(
            last_guest,
            "[guest] [    0.000000] tsc: Marking TSC unstable due to could not calculate TSC khz"
        );
        let regs = read_anchor(&format!("{LOG_DIR}/carrier-patched-qemu.stall-regs.txt"));
        let rips: Vec<&str> = regs.lines().filter(|l| l.starts_with("RIP=")).collect();
        assert_eq!(rips.len(), 3, "three stall samples");
        assert!(rips.iter().all(|l| l.starts_with("RIP=ffffffff810023e8 RFL=00000246")));
        let patch = read_anchor(&format!("{LOG_DIR}/qemu-tcg-nrips.patch"));
        for needle in ["CPUID_SVM_NRIPSAVE", "svm_next_rip", "b/target/i386/tcg/sysemu/excp_helper.c", "use_stage2"] {
            assert!(patch.contains(needle), "qemu patch missing `{needle}`");
        }
        let runner = read_anchor(RUNNER);
        assert!(runner.contains("qemu_bin=\"${E2E_QEMU:-qemu-system-x86_64}\""));
        assert!(runner.contains("hypervisor-svm"));
    }

    /// Doc, TRACK-U END row, sidecar and lib.rs END decl.
    #[test]
    fn evidence_and_bookkeeping() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "does NOT reach live userspace",
            "RIP=ffffffff810023e8",
            "PARKED verbatim until a",
            "KVM-Intel host with nested VMX exists",
            "emulated silicon -- not KVM-Intel evidence",
            "KERNEL_OWNED_GUEST_MSRS",
            "no longer surface through `SYS_VCPU_RUN`",
            "impl/w12-guest-clock",
        ] {
            assert!(doc.contains(needle), "lane doc missing `{needle}`");
        }
        let track = read_anchor(TRACK_U);
        let last_row = track.lines().filter(|l| l.starts_with("| ")).last().expect("rows");
        assert!(
            last_row.starts_with("| e2e-guest-path | `feat/e2e-guest-path` |")
                || successor_admits(last_row),
            "own row not at TRACK-U END"
        );
        assert!(successor_admits("| e2e-guest-path |"));
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with(concat!("pub", " mod ")))
            .last()
            .unwrap();
        assert!(
            last_mod == concat!("pub", " mod r_e2e_guest_path;") || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits(concat!("pub", " mod r_e2e_guest_path;")));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE: wave1/integration @a7ca99ea6",
            "BRANCH: feat/e2e-guest-path",
            "GATES:",
            "RESULT:",
            "NO LONGER reach vmm_smoke",
            "7834 passed; 125 failed; 19 ignored",
            "emulated silicon, NOT KVM-Intel evidence",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        for f in [LANE_DOC, SIDECAR] {
            assert!(read_anchor(f).is_ascii(), "{f} not US-ASCII");
        }
        assert!(last_row.is_ascii() || !last_row.starts_with("| e2e-guest-path |"));
    }
}
