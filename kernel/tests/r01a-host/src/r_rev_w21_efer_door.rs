//! Lane `rev-w21-efer-door`: the hostile independent review
//! of `w21-efer-door` (impl PR #286 -> `wave1/integration`,
//! head `82455cbe0` over merge-base `970158236`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 2 minor / 3 notes.
//! Review doc
//! `kernel/logs/rev-w21-efer-door/REVIEW-W21-EFER-DOOR.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! SDM legality predicate bit-for-bit (reserved = !0xD01, LME
//! toggle under CR0.PG in both directions, LMA tolerated and
//! recomputed by `sreg_effective`), the fold placement with
//! RIP held on the faulting insn and the
//! `VmExit::Exception{0xd, Some(0)}` remap, every cited
//! carrier-log needle verbatim (legal writes, image
//! efer=0x500->0xd01, refusals x2, deliveries x2 with
//! ty=3+EC, guest `0000` frames naming rip=0x9a099), the
//! sreg-door verbatim authoring semantics, the one-boot
//! reality of the evidence (gen=0), and the production scope
//! (exactly vmx.rs + vmxrun.rs + linux_leg.rs).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w21ed_rev1_one_boot_two_traversals` -- the doc
//!   claims a "second boot"; the committed log carries ONE
//!   boot with two machine_restart traversals (w17r gen=0,
//!   monotonic stamps, terminal "reboot is needed").
//! - `defect_m_w21ed_rev2_sidecar_names_observed_reds` -- the
//!   impl sidecar's EXPECTED-RED enumerates eight
//!   r_rev_w18/w19 bookkeeping pins that never fired; the
//!   observed +9 is the kernel/src recount family +
//!   unsafe-docs + audit-merge22 census + w4bz.
//! - `defect_n_w21ed_rev3_residual_names_cr0_lma` --
//!   `emulate_cr0_write` sets LMA=1 on any PG=1 write
//!   regardless of LME (LMA=1/LME=0 composes); the residual
//!   bound does not name the path.
//! - `defect_n_w21ed_rev4_legality_fails_closed` -- the fold
//!   gate's `.unwrap_or(false)` fails open on a vmread error;
//!   a legality gate should fail closed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const CARRIER_LOG: &str = "kernel/logs/w21-efer-door/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W21_EFER_DOOR.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-efer-door.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w21-efer-door/REVIEW-W21-EFER-DOOR.md";
    const REV_DOC: &str = "docs/tracku/REV_W21_EFER_DOOR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w21-efer-door.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the legality predicate is the exact SDM verdict --
    /// reserved operand bits are everything outside
    /// SCE|LME|LMA|NXE (0xD01), an LME toggle under CR0.PG is
    /// illegal in BOTH directions (xor predicate), and an
    /// operand carrying LMA is tolerated then recomputed.
    #[test]
    fn sdm_legality_predicate_rederived() {
        let vmx = read_anchor(VMX);
        for n in [
            "pub(crate) const IA32_EFER: u32 = 0xc000_0080;",
            "const EFER_SCE: u64 = 1 << 0;",
            "const EFER_LME: u64 = 1 << 8;",
            "pub(crate) const EFER_LMA: u64 = 1 << 10;",
            "const EFER_NXE: u64 = 1 << 11;",
            "const EFER_WRITE_MASK: u64 = EFER_SCE | EFER_LME | EFER_LMA | EFER_NXE;",
            "if value & !EFER_WRITE_MASK != 0",
            "return Ok(true);",
            "vmread(VMCS_GUEST_CR0)",
            "vmread(VMCS_GUEST_EFER)",
            "Ok(cr0 & CR0_PG != 0 && (efer ^ value) & EFER_LME != 0)",
        ] {
            assert!(vmx.contains(n), "vmx.rs missing {n}");
        }
        // Arithmetic re-derived: !0xD01 leaves exactly bits
        // {0,8,10,11} writable.
        let mask = (1u64 << 0) | (1u64 << 8) | (1u64 << 10) | (1u64 << 11);
        assert_eq!(mask, 0xD01);
        // sreg_effective recomputes LMA = LME && CR0.PG
        // (ignore-on-write, silicon's apply-time recompute).
        for n in [
            "if value & EFER_LME != 0 && cr0 & CR0_PG != 0",
            "(value & !EFER_LMA) | lma",
        ] {
            assert!(vmx.contains(n), "vmx.rs sreg_effective missing {n}");
        }
    }

    /// C-2: the check runs in the vmxrun exit fold before the
    /// write reaches the leg; refused writes skip the RIP
    /// advance and remap to Exception{0xd, Some(0)} so the
    /// reported-exception arm pairs the error code.
    #[test]
    fn fold_refusal_rip_hold_and_remap() {
        let vmxrun = read_anchor(VMXRUN);
        for n in [
            "let w21_efer_gp = !entry_failed",
            "ctx.basic_reason == crate::vm::VM_VMX_EXIT_REASON_WRMSR",
            "frame.rcx as u32 == vmx::IA32_EFER",
            "vmx::efer_wrmsr_illegal((frame.rdx << 32) | (frame.rax & 0xffff_ffff))",
            "if !entry_failed && !w21_efer_gp && exit_advances_rip(ctx.basic_reason)",
            "let _ = vmx::advance_guest_rip();",
            "let exit = if w21_efer_gp",
            "vector: 0x0d,",
            "error_code: Some(0),",
            "crate::vm::vmx_exit_reason_to_vmexit(&record)",
        ] {
            assert!(vmxrun.contains(n), "vmxrun.rs missing {n}");
        }
        // vm.rs: the reported-exception arm carries the code --
        // p0 packs `vector | (error_code.unwrap_or(MAX) << 8)`
        // and `reported_exception` records Some((v, code)).
        let vm = read_anchor(VM_RS);
        for n in ["reported_exception", "error_code"] {
            assert!(vm.contains(n), "vm.rs missing {n}");
        }
    }

    /// C-3: every cited needle is verbatim in the committed
    /// carrier log -- legal writes, LMA recompute, refusals x2,
    /// delivered #GP(0) x2 at the held rip, census tail.
    #[test]
    fn carrier_log_e2e_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w8 msr w0xc0000080=0x100",
            "w8 msr w0xc0000080=0x901",
            "w7 entry image: efer=0x500",
            "w7 entry image: efer=0xd01",
            "sysrq: Trigger a crash",
            "Kernel panic - not syncing: sysrq triggered crash",
            "general protection fault: 0000 [#1]",
            "general protection fault: 0000 [#2]",
            "Attempted to kill init! exitcode=0x0000000b",
            "Fixing recursive fault but reboot is needed!",
            "w21 done: gp=2 efer_ok=2",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
        // Refusals and deliveries: exactly two each at the same
        // held rip.
        assert_eq!(
            count_lines(&log, "w21 efer wrmsr #GP val=0x0 rip=0x9a099"),
            2
        );
        assert_eq!(count_lines(&log, "w4 exception vector=0xd rip=0x9a099"), 2);
        assert_eq!(count_lines(&log, "w16 del vec=0xd ty=3 rip=0x9a099"), 2);
        // The refused operand never reaches the apply line.
        assert!(
            !log.contains("w8 msr w0xc0000080=0x0\n"),
            "refused EFER operand appears in an apply line"
        );
    }

    /// C-4 (F-W21ED-REV-1's evidence, stated affirmatively):
    /// the log carries ONE boot -- zero reset-generation
    /// commits, monotonic guest timestamps, a single clean
    /// 0.000000 banner -- with TWO machine_restart traversals
    /// re-faulting the same insn. The honest
    /// permanent-illegal verdict.
    #[test]
    fn one_boot_two_traversals_rederived() {
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0"));
        assert!(log.contains("gen=0"));
        assert_eq!(
            count_lines(&log, "[    0.000000] Linux version"),
            1,
            "a completed second boot would re-print the \
             0.000000 banner"
        );
        // Two clean (non-logbuf-replay) restart notices and one
        // terminal recursive-fault verdict.
        let clean_reboots = log
            .lines()
            .filter(|l| l.contains("Rebooting in 1 seconds") && l.starts_with("[guest]"))
            .count();
        assert_eq!(clean_reboots, 2);
        let clean_recursive = log
            .lines()
            .filter(|l| l.contains("Fixing recursive fault") && l.starts_with("[guest]"))
            .count();
        assert_eq!(clean_recursive, 1);
    }

    /// C-5: the leg's EFER arm keeps verbatim authoring
    /// semantics (`efer = p1;` + `vcpu_sreg_write` through the
    /// sreg door), the legal-write and #GP censuses are wired,
    /// and the reflect path injects the armed exception.
    #[test]
    fn sreg_door_and_leg_census_verbatim() {
        let leg = read_anchor(LEG);
        for n in [
            "efer = p1;",
            "w21_efer_writes += 1",
            "vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)",
            "w21_gp += 1",
            "w21 done",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        let doc = read_anchor(LANE_DOC);
        for n in [
            "exit fold",
            "sreg door keeps verbatim authoring semantics",
            "VmExit::Exception",
        ] {
            assert!(doc.contains(n), "lane doc missing {n}");
        }
    }

    /// C-6: production scope -- the merge-range diff on
    /// production roots (kernel/src, shared/, vmm_smoke/, init/,
    /// tools/) is exactly the three named files.
    #[test]
    fn production_scope_exactly_three_files() {
        let root = repo_root();
        let out = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                // Recorded pair: fused base .. this lane's tip.
                "49fcee82065671d9e87de23593bc06cab91f9f29",
                "2a078fe083666968c83b915c64b0e1730c48b487",
                "--",
                "kernel/src",
                "shared",
                "vmm_smoke",
                "init",
                "tools",
            ])
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        let names = String::from_utf8_lossy(&out.stdout);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort();
        assert_eq!(
            got,
            vec![
                "kernel/src/arch/x86_64/vmx.rs",
                "kernel/src/arch/x86_64/vmxrun.rs",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "production scope drifted"
        );
    }

    /// F-W21ED-REV-1 (m): the doc claims "drives a second boot"
    /// (:108) and "the machine still reboots through the
    /// guest's own machinery" (:124); the impl claim says the
    /// delivery ran "on BOTH boots". The committed log carries
    /// ONE boot with two machine_restart traversals: w17r
    /// gen=0, monotonic guest timestamps, a single clean
    /// 0.000000 banner, terminal "reboot is needed". Corrected
    /// state: the doc names one boot + two traversals (no
    /// completed reboot).
    #[test]
    fn defect_m_w21ed_rev1_one_boot_two_traversals() {
        let doc = read_anchor(LANE_DOC);
        let overclaims = doc.contains("second boot")
            || doc.contains("both boots")
            || doc.contains("BOTH boots")
            || doc.contains("still reboots");
        assert!(
            !overclaims,
            "F-W21ED-REV-1: doc still claims a second boot -- \
             the carrier log carries one boot with two \
             machine_restart traversals (w17r gen=0, monotonic \
             stamps, terminal 'reboot is needed')"
        );
    }

    /// F-W21ED-REV-2 (m): the impl sidecar's EXPECTED-RED names
    /// eight r_rev_w18/w19 ::review_bookkeeping pins that never
    /// fired at either tip (they assert their own lanes'
    /// artifacts). The observed +9 set is the kernel/src
    /// recount family + unsafe-docs + audit-merge22 + w4bz.
    /// Corrected state: the sidecar names the observed set.
    #[test]
    fn defect_m_w21ed_rev2_sidecar_names_observed_reds() {
        let sc = read_anchor(LANE_SIDECAR);
        let names_observed = sc.contains("r_rev_w15_blk_mount")
            && sc.contains("r_rev_w16_nohz_broadcast")
            && sc.contains("r_rev_w16_unsafe_docs")
            && sc.contains("r_audit_merge22")
            && sc.contains("r_rev_w20_pdptr_shadow")
            && sc.contains("r_rev_w4_bzimage_consumer");
        let names_phantom = sc.contains("r_rev_w18_starve_bound");
        assert!(
            names_observed && !names_phantom,
            "F-W21ED-REV-2: sidecar EXPECTED-RED still names \
             pins that never fired (r_rev_w18/w19 \
             review_bookkeeping) instead of the observed +9 \
             recount-class set"
        );
    }

    /// F-W21ED-REV-3 (n): `emulate_cr0_write` (vmx.rs:2432)
    /// synthesizes EFER.LMA=1 on any CR0 write with PG=1
    /// regardless of LME -- a legal CR0 sequence composes
    /// LMA=1/LME=0, a silicon-impossible EFER (LMA reads
    /// LME&&PG on hardware). The named w19 wedge stays
    /// unreachable, but the doc's "impossible state cannot
    /// compose" (:18) is broader than proven. Corrected state:
    /// the doc names the residual (e.g. the LMA=1/LME=0
    /// composition) or bounds the claim to the wedge.
    #[test]
    fn defect_n_w21ed_rev3_residual_names_cr0_lma() {
        let doc = read_anchor(LANE_DOC);
        let names_residual = (doc.contains("LMA=1") || doc.contains("LMA=1/LME=0"))
            && (doc.contains("emulate_cr0_write")
                || doc.contains("CR0 write")
                || doc.contains("cr0 write"));
        assert!(
            names_residual,
            "F-W21ED-REV-3: doc does not name the \
             emulate_cr0_write LMA=1/LME=0 residual -- the \
             wedge claim is proven but 'impossible state \
             cannot compose' is broader than that"
        );
    }

    /// F-W21ED-REV-4 (n): the fold gate's `.unwrap_or(false)`
    /// (vmxrun.rs:1111) fails OPEN on a vmread error -- an
    /// illegal write would pass. Dead-defensive today (the
    /// VMCS is guaranteed current in the fold), but a legality
    /// gate should fail closed. Corrected state:
    /// `.unwrap_or(true)` or an explicit Err-to-#GP arm at the
    /// fold call site.
    #[test]
    fn defect_n_w21ed_rev4_legality_fails_closed() {
        let vmxrun = read_anchor(VMXRUN);
        assert!(
            !vmxrun.contains(
                "vmx::efer_wrmsr_illegal((frame.rdx << 32) | (frame.rax & 0xffff_ffff)).unwrap_or(false)"
            ),
            "F-W21ED-REV-4: the EFER legality gate still fails \
             open on vmread error (unwrap_or(false)) -- a \
             legality gate should fail closed"
        );
    }

    /// Review-lane bookkeeping: TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, both docs + sidecar
    /// present and US-ASCII, successor-admit hatches.
    #[test]
    fn review_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w21-efer-door-rev |"));
        let lib = read_anchor(LIB);
        for n in [
            "\"r_rev_w21_efer_door\"",
            "\"| w21-efer-door-rev |\"",
            "pub mod r_rev_w21_efer_door;",
        ] {
            assert!(lib.contains(n), "lib.rs missing {n}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w21-efer-door/**/*.log"));
        for n in [REVIEW_DOC, REV_DOC, SIDECAR, LANE_SIDECAR] {
            let src = read_anchor(n);
            assert!(!src.is_empty(), "{n} empty");
        }
        for n in [REVIEW_DOC, REV_DOC, SIDECAR] {
            let src = read_anchor(n);
            assert!(src.is_ascii(), "{n} carries non-ASCII authored bytes");
        }
        assert!(successor_admits("pub mod r_rev_w21_efer_door;"));
        assert!(successor_admits("| w21-efer-door-rev |"));
    }
}
