//! FIX leg -- lane `w25-fix-vmexit-dispatch` (branched off
//! `origin/wave1/integration` tip `88370ea46`, which carries the
//! audit being healed): heals F-VXD-1..8 from
//! `docs/tracku/AUDIT_VMEXIT_DISPATCH_W1.md` -- the w25-audit
//! lane's verdict-1C/0M/4m/3n findings against the VM-exit
//! dispatch + guest-instruction emulation layer.
//!
//! Heals (one arm each, verified against the code):
//!  F-VXD-2 (CRITICAL): `SvmInterceptBitmaps::new` now fills BOTH
//!      the IOPM and the MSRPM `0xff` unconditionally -- the
//!      default-deny posture the VMX arm already holds. A plain
//!      `hypervisor-svm` build no longer lets 64k ports + every MSR
//!      run on real hardware. The guest-apic-bus arm is additive
//!      over the deny base: the security-relevant intercept set
//!      stays named (idempotent on `0xff`), and the VMCB
//!      VMLOAD/VMSAVE-owned vCPU-context MSRs (STAR/LSTAR/CSTAR/
//!      SFMASK/KERNEL_GS_BASE + the SYSENTER window) carve OUT of
//!      the base so the device model keeps its native surface.
//!  F-VXD-1: `exit_advances_rip` shrank to the six emulated exit
//!      classes (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS). The
//!      never-emulated unconditional instruction exits
//!      (VMCALL/GETSEC/INVD/VMX insns/INVEPT/INVVPID/VMFUNC ...) no
//!      longer retire -- they re-fault at the same RIP in a
//!      bounded, leg-visible loop instead of `Unknown{raw}` on a
//!      silently retired instruction.
//!  F-VXD-3: the `kick_pending` consume moved BEFORE the guest-RIP
//!      advance on both arms -- a pending kick re-takes the exit on
//!      the next entry (the instruction never retired, so the re-run
//!      reproduces the record) instead of dropping the decoded event
//!      of an already-retired instruction.
//!  F-VXD-4: the IO decoders refuse string/REP accesses as
//!      `Unknown{raw}` (VMX qualification bits 4/5; SVM IOIO
//!      attribute bits 2/3) -- a repeat-prefixed block move is not a
//!      scalar element the leg could emulate.
//!  F-VXD-5: `emulate_cr0_write` reconciles through the fixed
//!      windows -- `(authored | (fixed0 minus the unrestricted-
//!      waived PE/PG) | NE) & fixed1`, the same fold
//!      `sreg_effective` runs at the sreg door and
//!      `emulate_cr4_write` already ran. The read shadow keeps the
//!      authored word verbatim.
//!  F-VXD-6: the retire is the LAST fallible step of the VMX exit
//!      fold -- CR0/CR4 emulation (and the PDPT repair) run before
//!      `advance_guest_rip`, whose `Err` now propagates (`?`)
//!      instead of the `let _ =` swallow. An emulation failure
//!      leaves the instruction unretired and re-faults cleanly.
//!  F-VXD-7: the SVM arm gains the EFER-`WRMSR` legality fold --
//!      `VmcbPage::efer_wrmsr_illegal` (reserved-bit operand or an
//!      `LME` flip under `CR0.PG`) faults `#GP(0)`, skipping the
//!      NRIP fold so the fault lands on the raising instruction;
//!      fail-closed on a VMCB read error, twin of the VMX W21 gate.
//!      DISCLOSED RESIDUALS (integrator-owned): `EXIT_NMI =>
//!      ExternalInterrupt{vector:2}` is frozen-pinned as correct by
//!      `r29_4`/`r41_2` (direct value + SVM<->VMX parity asserts) --
//!      a taxonomy split would break frozen pins outside this
//!      lane's production grant; and the single-deep V_IRQ slot
//!      vs the VMX staged queue is a capacity-parity note (the
//!      `InjectOccupied` refusal is already typed and visible --
//!      nothing drops silently).
//!  F-VXD-8: `map_range_typed` refuses any overlap of the LAPIC
//!      GPA window `0xfee0_0000..0xfee0_1000` under
//!      `guest-apic-bus` -- the kernel's APIC-write emulation is
//!      the window's sole owner at the guest-physical layer;
//!      `observe` has no read arm, so a mapped frame would serve
//!      reads the emulation cannot answer.
//!
//! kernel/src grant: vm.rs + arch/x86_64/{vmx,vmxrun,svm}.rs.
//! Sidecar `kernel/logs/solo-integration/fix-vmexit-dispatch.cmd.txt`;
//! evidence `kernel/logs/fix-vmexit-dispatch/`; TRACK-U +1 END row
//! `| w25-fix-vmexit-dispatch |`. The `defect_vxd*` pins keep their
//! pre-heal needles untouched -- the integrator re-aims them.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_vmexit_dispatch.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "3e6469b7504306b2b46f55f4847ef28030da803a";
    const BASE: &str = "88370ea46c05dcbcba2ef31a384f4bd24218de9f";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vmexit_dispatch.rs";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VMEXIT_DISPATCH_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-vmexit-dispatch.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "w25-fix-vmexit-dispatch";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window.
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The `svm_vcpu_run` body slice -- position needles inside it.
    fn svm_vcpu_run_body(vm: &str) -> &str {
        let start = vm.find("fn svm_vcpu_run").expect("svm_vcpu_run");
        &vm[start..]
    }

    // === F-VXD-2 (CRITICAL): both maps born default-deny ======

    /// The healed ctor: both `write_bytes(..., 0xff, ...)` fills run
    /// BEFORE the `#[cfg(feature = "guest-apic-bus")]` block -- the
    /// deny base is unconditional; the feature arm is additive. The
    /// defect pin's own literal (`msrpm.virt as *mut u8, 0xff` must
    /// exist) is asserted verbatim.
    #[test]
    fn fix_vxd2_maps_default_deny() {
        let svm = read_anchor(SVM_RS);
        // The healed MSRPM fill -- the literal the healed shape names.
        assert!(
            svm.contains("msrpm.virt as *mut u8, 0xff"),
            "MSRPM default-deny fill absent"
        );
        assert!(
            svm.contains("iopm.virt as *mut u8, 0xff"),
            "IOPM default-deny fill absent"
        );
        // Both fills precede the feature-gated block inside the ctor:
        // `SvmInterceptBitmaps::new` to its cfg gate, fills inside.
        let ctor = svm
            .find("fn new() -> Result<Self, SvmError>")
            .expect("ctor");
        let cfg_gate = svm
            .find("#[cfg(feature = \"guest-apic-bus\")]\n        {")
            .expect("feature gate");
        let iopm_fill = svm.find("iopm.virt as *mut u8, 0xff").expect("iopm fill");
        let msrpm_fill = svm.find("msrpm.virt as *mut u8, 0xff").expect("msrpm fill");
        assert!(
            ctor < iopm_fill && iopm_fill < cfg_gate && ctor < msrpm_fill && msrpm_fill < cfg_gate,
            "the deny fills are not unconditional -- feature gate still owns a fill"
        );
        // The gab arm's carve-outs are additive over the base: the
        // VMSAVE-owned vCPU-context set is DISARMED under the feature.
        assert!(
            svm.contains("intercept_msr(msr, true, true, false)?"),
            "the VMSAVE-owned carve-out disarm is absent"
        );
        // The defect-literal shape is gone: the cfg'd block no longer
        // opens with the pinned comment verbatim.
        assert!(
            !svm.contains("#[cfg(feature = \"guest-apic-bus\")]\n        {\n            // The Linux device model owns guest port I/O and APIC MSRs."),
            "the defect-shape cfg block still stands"
        );
    }

    // === F-VXD-1: the retire table names only emulated classes ===

    /// `exit_advances_rip` carries only the six emulated reasons; the
    /// defect pin's instruction literals are gone verbatim.
    #[test]
    fn fix_vxd1_unhandled_exits_no_retire() {
        let run = read_anchor(VMXRUN_RS);
        for lit in [
            "| 11  // GETSEC",
            "| 13  // INVD",
            "| 18  // VMCALL",
            "| 50  // INVEPT",
            "| 53  // INVVPID",
            "| 59  // VMFUNC",
        ] {
            assert!(
                !run.contains(lit),
                "unemulated reason {lit} still advances the retire"
            );
        }
        // The emulated set survives: the six named constants.
        for konst in [
            "VM_VMX_EXIT_REASON_CPUID",
            "VM_VMX_EXIT_REASON_HLT",
            "VM_VMX_EXIT_REASON_IO_INSTRUCTION",
            "VM_VMX_EXIT_REASON_RDMSR",
            "VM_VMX_EXIT_REASON_WRMSR",
            "VM_VMX_EXIT_REASON_CR_ACCESS",
        ] {
            let table = run.find("fn exit_advances_rip").expect("advance table");
            let tail = &run[table..table + 1400.min(run.len() - table)];
            assert!(
                tail.contains(konst),
                "emulated reason {konst} dropped from the table"
            );
        }
    }

    // === F-VXD-3: kick consume precedes the retire ===============

    /// VMX: `return Ok(VmExit::Kick)` sits before
    /// `advance_guest_rip()` in the fold. SVM: the
    /// `kick_pending.swap` consume sits before `set_guest_rip(next)`
    /// inside `svm_vcpu_run`.
    #[test]
    fn fix_vxd3_kick_before_advance() {
        let run = read_anchor(VMXRUN_RS);
        let kick = run.find("return Ok(VmExit::Kick);").expect("kick consume");
        let adv = run.find("advance_guest_rip()").expect("rip advance");
        assert!(
            kick < adv,
            "VMX kick consume still follows the RIP advance (kick@{kick} vs adv@{adv})"
        );
        let vm = read_anchor(VM_RS);
        let body = svm_vcpu_run_body(&vm);
        let kick2 = body
            .find("kick_pending.swap(false, Ordering::AcqRel)")
            .expect("svm kick consume");
        let adv2 = body.find("set_guest_rip(next)").expect("svm nrip fold");
        assert!(
            kick2 < adv2,
            "SVM kick consume still follows the NRIP fold (kick@{kick2} vs adv@{adv2})"
        );
    }

    // === F-VXD-4: string/REP I/O refused as Unknown{raw} =========

    /// Both IO decode arms carry the string/REP refuse arm inside
    /// their ~1500-char windows, and each refuses with the verbatim
    /// word (`Unknown{raw}` on the qualifier itself).
    #[test]
    fn fix_vxd4_string_io_refused() {
        let vm = read_anchor(VM_RS);
        let svm_arm = vm.find("VM_SVM_EXIT_IOIO => {").expect("svm ioio arm");
        let svm_window = &vm[svm_arm..svm_arm + 1500.min(vm.len() - svm_arm)];
        assert!(
            svm_window.contains("(info >> 2) & 1") || svm_window.contains("(info >> 3) & 1"),
            "SVM IOIO arm lacks the STR/REP consult"
        );
        assert!(
            svm_window.contains("VmExit::Unknown { raw: info }"),
            "SVM IOIO arm lacks the verbatim-word refusal"
        );
        let vmx_arm = vm
            .find("VM_VMX_EXIT_REASON_IO_INSTRUCTION => {")
            .expect("vmx io arm");
        let vmx_window = &vm[vmx_arm..vmx_arm + 1500.min(vm.len() - vmx_arm)];
        assert!(
            vmx_window.contains("(qual >> 4) & 1") || vmx_window.contains("(qual >> 5) & 1"),
            "VMX IO arm lacks the string/REP consult"
        );
        assert!(
            vmx_window.contains("VmExit::Unknown { raw: qual }"),
            "VMX IO arm lacks the verbatim-word refusal"
        );
    }

    // === F-VXD-5: CR0 write reconciles the fixed windows =========

    /// `emulate_cr0_write` stores the fixed-window-reconciled value
    /// into `VMCS_GUEST_CR0` (never the authored word verbatim); the
    /// read shadow still carries the authored word.
    #[test]
    fn fix_vxd5_cr0_fixed_reconcile() {
        let vmx = read_anchor(VMX_RS);
        assert!(
            !vmx.contains("vmwrite(VMCS_GUEST_CR0, value)?;"),
            "the verbatim guest-CR0 store still stands"
        );
        assert!(
            vmx.contains(
                "let effective = (value | (fixed0 & !(CR0_PE | CR0_PG)) | CR0_NE) & fixed1;"
            ),
            "the fixed-window reconcile fold is absent"
        );
        assert!(
            vmx.contains("vmwrite(VMCS_GUEST_CR0, effective)?;"),
            "the reconciled store is absent"
        );
        assert!(
            vmx.contains("vmwrite(VMCS_CTRL_CR0_READ_SHADOW, value)?;"),
            "the authored read-shadow write was lost"
        );
    }

    // === F-VXD-6: emulate-first, retire-last, Err propagates =====

    /// The `let _ = advance_guest_rip()` swallow is gone; the advance
    /// propagates its own error, and the CR0/CR4 emulation arms run
    /// BEFORE the retire inside the fold.
    #[test]
    fn fix_vxd6_emulate_then_retire() {
        let run = read_anchor(VMXRUN_RS);
        assert!(
            !run.contains("let _ = vmx::advance_guest_rip()"),
            "the swallow-on-Err advance still stands"
        );
        assert!(
            run.contains("advance_guest_rip()\n            .map_err"),
            "the propagating advance is absent"
        );
        let cr0 = run.find("emulate_cr0_write(value)").expect("cr0 arm");
        let cr4 = run.find("emulate_cr4_write(value)").expect("cr4 arm");
        let adv = run.find("advance_guest_rip()").expect("rip advance");
        assert!(
            cr0 < adv && cr4 < adv,
            "the CR emulation arms do not precede the retire"
        );
    }

    // === F-VXD-7: SVM EFER legality fold (+ disclosed residuals) =

    /// `svm_vcpu_run` consults `VmcbPage::efer_wrmsr_illegal` and
    /// reports `Exception{0x0d}`; the helper lives in svm.rs next to
    /// the guest-EFER door with its AMD-side write mask.
    /// RESIDUAL (frozen-pinned, integrator-owned): the
    /// `VM_SVM_EXIT_NMI => ExternalInterrupt{vector:2}` conflation is
    /// asserted verbatim elsewhere (`r29_4` value + `r41_2` parity) --
    /// this pin re-asserts it stands, documenting the disclosure.
    #[test]
    fn fix_vxd7_svm_efer_legality() {
        let vm = read_anchor(VM_RS);
        let body = svm_vcpu_run_body(&vm);
        assert!(
            body.contains("efer_wrmsr") || body.contains("EFER_LME"),
            "svm_vcpu_run carries no EFER-WRMSR legality fold"
        );
        assert!(
            body.contains("vector: 0x0d"),
            "the SVM #GP reflect for an illegal EFER write is absent"
        );
        let svm = read_anchor(SVM_RS);
        assert!(
            svm.contains("pub fn efer_wrmsr_illegal"),
            "the SVM EFER legality helper is absent"
        );
        assert!(
            svm.contains("EFER_GUEST_WRITE_MASK"),
            "the AMD guest-writable EFER mask is absent"
        );
        // Frozen-pinned residual disclosure: the NMI decode still
        // stands verbatim (re-aim of the taxonomy is integrator-owned).
        assert!(
            vm.contains("VM_SVM_EXIT_NMI => VmExit::ExternalInterrupt { vector: 2 }"),
            "the frozen NMI decode moved -- re-aim the frozen pins first"
        );
    }

    // === F-VXD-8: LAPIC window sole kernel ownership =============

    /// `map_range_typed` refuses overlaps of `0xfee0_0000..0xfee0_1000`
    /// under `guest-apic-bus` -- the literal the defect pin names, in
    /// the funnel every map door walks.
    #[test]
    fn fix_vxd8_lapic_window_owner() {
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("0xfee0_0000..0xfee0_1000"),
            "the LAPIC-window overlap refusal is absent"
        );
        let door = vm.find("fn map_range_typed").expect("map_range_typed");
        let window = &vm[door..door + 6000.min(vm.len() - door)];
        assert!(
            window.contains("0xfee0_0000..0xfee0_1000"),
            "the LAPIC-window refusal sits outside the map funnel"
        );
        assert!(
            window.contains("guest-apic-bus"),
            "the refusal is not gated to the emulation's feature"
        );
    }

    // === Witnesses stand untouched ===============================

    /// The audit pin file, the findings ledger, and the audit doc
    /// carry no lane-window bytes -- the `defect_vxd*` needles and
    /// the OPEN F-VXD rows are integrator-owned re-aim surfaces.
    #[test]
    fn fix_witness_surfaces_untouched() {
        for p in [AUDIT_PIN, FINDINGS, AUDIT_DOC] {
            assert!(
                diff_names(BASE, &[p]).is_empty(),
                "{p} carries lane bytes -- the witness surfaces stand verbatim"
            );
        }
    }

    // === Scope: kernel/src delta == the four granted files =======

    /// Literal-window scope guard over `88370ea46..LANE_HEAD`.
    #[test]
    fn fix_scope_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD is unfrozen -- the pin-only freeze commit lands first"
        );
        // kernel/src grant: exactly the four production files.
        let mut ksrc = diff_names(BASE, &["kernel/src"]);
        ksrc.sort();
        let grant = [
            "kernel/src/arch/x86_64/svm.rs",
            "kernel/src/arch/x86_64/vmx.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/vm.rs",
        ];
        let grant_sorted: Vec<String> = grant.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            ksrc, grant_sorted,
            "kernel/src delta beyond the grant: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(BASE, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(BASE, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-fix-vmexit-dispatch |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the x3 admits
        // (MODS + ROWS + the END decl's lane comment block).
        for l in diff_text(BASE, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.trim_start().starts_with("//")
                            || b.trim_start().starts_with("/*")
                            || b.contains("r_fix_w25_vmexit_dispatch")
                            || b.contains("w25-fix-vmexit-dispatch"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VM_RS, VMX_RS, VMXRUN_RS, SVM_RS, TRACKER, LIB_RS, SELF_RS, SIDECAR, GITIGNORE,
        ];
        for f in diff_names(BASE, &["."]) {
            if f.starts_with("kernel/logs/fix-vmexit-dispatch/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3 admits,
    //        sidecar exists, authored surfaces US-ASCII ============

    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-fix-vmexit-dispatch |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, MARK);
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_vmexit_dispatch;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_vmexit_dispatch;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_vmexit_dispatch\""), "MODS admit");
        assert!(
            lib.contains("\"| w25-fix-vmexit-dispatch |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: "r_fix_w25_pci_config" <
        // "r_fix_w25_vmexit_dispatch" < "r_fix_w25_virtio_dev".
        let mine = line_idx(&lib, "\"r_fix_w25_vmexit_dispatch\"");
        let prev = line_idx(&lib, "\"r_fix_w25_pci_config\"");
        let next = line_idx(&lib, "\"r_fix_w25_virtio_dev\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-fix-pci-config |" <
        // "| w25-fix-vmexit-dispatch |" < "| w25-fix-vspace-ucv-rev |".
        let my_row = line_idx(&lib, "\"| w25-fix-vmexit-dispatch |\"");
        let prev_row = line_idx(&lib, "\"| w25-fix-pci-config |\"");
        let next_row = line_idx(&lib, "\"| w25-fix-vspace-ucv-rev |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/fix-vmexit-dispatch/**/*.{log,txt}",
            "!kernel/logs/fix-vmexit-dispatch/**/*.log",
            "!kernel/logs/fix-vmexit-dispatch/**/*.txt",
            "!kernel/logs/solo-integration/fix-vmexit-dispatch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_vmexit_dispatch") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
