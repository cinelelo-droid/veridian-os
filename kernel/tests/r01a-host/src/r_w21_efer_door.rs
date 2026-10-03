//! Pins for lane `w21-efer-door` -- the EFER.WRMSR door
//! semantics, the named upstream residual from
//! w20-pdptr-shadow. The door-write model accepted guest
//! `WRMSR` writes to `IA32_EFER` verbatim: the guest could
//! compose the architecturally-impossible state (LMA lost
//! while CR0.PG=1, CR4.PAE=1) that powered the w19 trampoline
//! wedge.
//!
//! FIX -- silicon's legality verdict at the vmxrun exit fold.
//! `vmx::efer_wrmsr_illegal` raises #GP(0) on (a) any reserved
//! operand bit (`!EFER_WRITE_MASK`, mask = SCE|LME|LMA|NXE =
//! 0xD01; LMA-in-operand is tolerated and recomputed at apply
//! time by `sreg_effective`, matching ignore-on-write) and
//! (b) any operand that changes `EFER.LME` while `CR0.PG`
//! holds -- both directions, per SDM. The fold refuses the
//! write (W21_EFER_GP census + bounded print), keeps RIP on
//! the faulting `wrmsr` (no `exit_advances_rip`), and remaps
//! the reported exit to `VmExit::Exception { 0xd, Some(0) }`
//! so the w16/w19 reported-exception machinery delivers vector
//! 0xd WITH its error code -- the pairing the inject door
//! cannot express for a leg-synthesized fault. The sreg door
//! keeps verbatim authoring semantics deliberately: loading a
//! vCPU image is not executing an instruction.
//!
//! EVIDENCE (`carrier-release.host-smp1-m768.log`): legal
//! writes pass (EFER <- 0x100 pre-paging LME set; EFER <- 0x901
//! LME-unchanged NXE+SCE; entry image efer=0xd01 shows the
//! recomputed LMA); the trampoline's EFER=0 wrmsr under PG=1
//! is refused at the fold and delivered as vector 0xd at the
//! faulting rip=0x9a099, twice -- once per machine_restart
//! traversal of the same boot (w17r gen=0; the guest never
//! completes a reboot); the guest converges through its
//! own panic path (`Attempted to kill init` -> panic_timeout
//! -> machine_restart); census `w21 done: gp=2 efer_ok=2`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const KERNEL_VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const KERNEL_RUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W21_EFER_DOOR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w21-efer-door.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w21-efer-door/carrier-release.host-smp1-m768.log";

    /// The legality predicate + its mask, and the fold-side
    /// refusal that maps the refused write to the delivered
    /// fault with RIP held on the instruction.
    #[test]
    fn efer_wrmsr_legality_mechanism() {
        let vmx = read_anchor(KERNEL_VMX);
        for needle in [
            "pub(crate) const IA32_EFER: u32 = 0xc000_0080;",
            "const EFER_WRITE_MASK: u64 = EFER_SCE | EFER_LME | EFER_LMA | EFER_NXE;",
            "pub(crate) fn efer_wrmsr_illegal(value: u64) -> Result<bool, VmxError>",
            "if value & !EFER_WRITE_MASK != 0 {",
            "cr0 & CR0_PG != 0 && (efer ^ value) & EFER_LME != 0",
        ] {
            assert!(vmx.contains(needle), "vmx lost {needle}");
        }
        let run = read_anchor(KERNEL_RUN);
        for needle in [
            "static W21_EFER_GP: AtomicU64",
            "let w21_efer_gp = !entry_failed",
            "frame.rcx as u32 == vmx::IA32_EFER",
            "vmx::efer_wrmsr_illegal((frame.rdx << 32) | (frame.rax & 0xffff_ffff))",
            "\"[HYP] w21 efer wrmsr #GP val={:#x} rip={:#x}\"",
            "!w21_efer_gp && exit_advances_rip(ctx.basic_reason)",
            "vector: 0x0d,",
            "error_code: Some(0),",
        ] {
            assert!(run.contains(needle), "vmxrun lost {needle}");
        }
        let leg = read_anchor(LEG);
        for needle in [
            "let mut w21_gp = 0u64;",
            "let mut w21_efer_writes = 0u64;",
            "w21_efer_writes += 1;",
            "if p0 & 0xFF == 0x0d {",
            "w21_gp += 1;",
            "\"[vmm_smoke] w21 done: gp=\"",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The carrier run: the fold refuses the trampoline's
    /// EFER=0 wrmsr on both machine_restart traversals of the
    /// one boot (identical rip), the leg sees the delivered
    /// vector 0xd, the w16 machinery injects it, legal EFER
    /// writes still apply, and the census names the tally.
    #[test]
    fn carrier_log_records_refusal_and_delivery() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[HYP] w21 efer wrmsr #GP val=0x0 rip=0x9a099",
            "[vmm_smoke] w4 exception vector=0xd rip=0x9a099",
            "[HYP] w16 del vec=0xd ty=3 rip=0x9a099",
            "[vmm_smoke] w8 msr w0xc0000080=0x100",
            "[vmm_smoke] w8 msr w0xc0000080=0x901",
            "[HYP] w7 entry image: efer=0xd01",
            "[vmm_smoke] w21 done: gp=2 efer_ok=2",
            "sysrq: Trigger a crash",
            "Attempted to kill init",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The refusal fires once per restart traversal -- two
        // traversals, two refusals (one boot; w17r gen=0); and
        // the impossible EFER=0-under-PG state never reaches
        // the leg's msr-write arm.
        assert_eq!(
            log.matches("[HYP] w21 efer wrmsr #GP").count(),
            2,
            "expected exactly two fold refusals (one per traversal)"
        );
        assert!(
            !log.contains("[vmm_smoke] w8 msr w0xc0000080=0x0\n"),
            "the refused EFER=0 write must not reach the leg"
        );
    }

    /// Docs carry the SDM semantics named, the layer decision
    /// (fold not leg, verbatim-authoring sreg door), and the
    /// honest residual bound.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "efer_wrmsr_illegal",
            "EFER_WRITE_MASK",
            "#GP(0)",
            "CR0.PG",
            "sreg_effective",
            "w21 done",
            "rip=0x9a099",
            "exit fold",
            "VMCS_GUEST_EFER",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-efer-door |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w21_efer_door\"",
            "\"| w21-efer-door |\"",
            "pub mod r_w21_efer_door;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w21-efer-door", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w21-efer-door/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w21_efer_door.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w21_efer_door;"));
        assert!(successor_admits("| w21-efer-door |"));
    }
}
