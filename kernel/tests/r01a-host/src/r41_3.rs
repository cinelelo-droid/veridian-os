//! Phase 41.3 (p41/3-tcggrid) — the TCG SVM regression grid pins
//! (row 41.3, T — the live column): structural assertions over the
//! re-run's committed evidence. The pins cover (a) the runner set
//! armed — `tools/run-r38-2-tcg.sh` carrying the
//! pt/ptvblk/ptgpu × `intremap`{0,1} cell shape verbatim and
//! `tools/run-r30-{1,2,6}-tcg.sh` carrying the vmentry-gate chains;
//! (b) the cell roster — every grid cell + vmentry leg landed its
//! sidecar + serial log under `kernel/logs/r41-3/`; (c) every cell's
//! bound recorded verbatim in `kernel/logs/r41-3/NOTES.md` — TCG is
//! emulated SVM-only, `nrip-save` is absent on `qemu64,+svm,+npt` so
//! the run arm's typed refusal IS the cell's verdict, no guest
//! executes (DQ-29-1's answer stands, quoted, never probed-around),
//! and no VMX TCG leg exists (TCG cannot emulate VT-x — the vendor
//! twin bound). Executed coverage where the mechanism is
//! host-mounted (`VmmError`'s nrips refusal → `SYS_ERR_VM_UNSUPPORTED`
//! — the `[VM] SYS_VCPU_RUN: nrips` wire's own leaf); `read_anchor`
//! source/log pins everywhere else (P41-R6: real coverage, never
//! `assert!(true)`).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vm::VmmError;

    const GRID_RUNNER: &str = "tools/run-r38-2-tcg.sh";
    const R39_6_RUNNER: &str = "tools/run-r39-6-tcg.sh";
    const VMENTRY_RUNNERS: [&str; 3] = [
            "tools/run-r30-1-tcg.sh",
            "tools/run-r30-2-tcg.sh",
            "tools/run-r30-6-tcg.sh",
        ];
    const NOTES: &str = "kernel/logs/r41-3/NOTES.md";
    const PLAN: &str = "PLAN-PHASE41.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-3-tcggrid.cmd.txt";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";

    /// The six mechanism-grid cells and the three vmentry-gate cells.
    const GRID_CELLS: [(&str, &str); 6] = [
        ("pt-ir0", "0"),
        ("pt-ir1", "1"),
        ("ptvblk-ir0", "0"),
        ("ptvblk-ir1", "1"),
        ("ptgpu-ir0", "0"),
        ("ptgpu-ir1", "1"),
    ];
    const VMENTRY_CELLS: [&str; 3] = [
            "vmentry-r30-1",
            "vmentry-r30-2",
            "vmentry-r30-6",
        ];

    /// (a) — the mechanism-grid runner is armed verbatim: the surviving
    /// `run-r38-2-tcg.sh` still carries the pt/ptvblk/ptgpu whitelist,
    /// the `--intremap 0|1` posture switch, the pinned TCG profile
    /// `qemu64,+svm,+npt`, the hypervisor-svm feature set, and the
    /// `marker_chains` verdict write — the 39.4 non-regression shape
    /// the cell evidence is byte-compared through.
    #[test]
    fn mechanism_grid_runner_armed() {
        let runner = read_anchor(GRID_RUNNER);
        for needle in [
            "pt|ptvblk|ptgpu",
            "--init-features must be pt, ptvblk or ptgpu",
            "--intremap",
            "qemu64,+svm,+npt",
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm",
            "marker_chains=present_in_order",
            "marker_chains=broken",
            "serial_interleave_suspect",
            "-device intel-iommu,intremap=",
        ] {
            assert!(
                runner.contains(needle),
                "run-r38-2-tcg.sh lost the armed shape `{needle}`"
            );
        }
    }

    /// (b) — the vmentry-gate carriers: the run-r30-1/2/6 runners
    /// survived the removal and still arm the typed-refusal pair +
    /// the `SYS_VCPU_REGS` door chain on the created-but-refused vcpu,
    /// each under the same pinned TCG profile + feature set.
    #[test]
    fn vmentry_gate_carriers_armed() {
        for runner_path in VMENTRY_RUNNERS {
            let runner = read_anchor(runner_path);
            for needle in [
                "qemu64,+svm,+npt",
                "r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm",
                "[VM] SYS_VCPU_RUN: nrips",
                "[VMM] VCPU_RUN refused: nrips",
                "vcpu_regs rax write+read-back",
                "vcpu_regs nrip read",
                "vcpu_regs unallocated reg refused",
                "vcpu_regs nrip write refused",
                "vcpu_regs unallocated op refused",
            ] {
                assert!(
                    runner.contains(needle),
                    "{runner_path} lost the vmentry-gate shape `{needle}`"
                );
            }
        }
        // Leg-specific shapes: r30-2's bulk-map window chain and
        // r30-6's door sweep + §9 never-entered teardown markers.
        let r30_2 = read_anchor(VMENTRY_RUNNERS[1]);
        for needle in [
            "r30-2 window cnode minted",
            "r30-2 gmem_map_range mapped=",
            "r30-2 overlap refused",
            "r30-2 unmap head+tail+interior ok",
        ] {
            assert!(r30_2.contains(needle), "run-r30-2 lost `{needle}`");
        }
        let r30_6 = read_anchor(VMENTRY_RUNNERS[2]);
        for needle in [
            "vm_inject_interrupt accepted vector=0x40",
            "vcpu paused (ever_entered=false)", /* Re-aim (corr-w4-vcpu-sregs-live-write): F-1 marker renamed posture-honest */
            "gmem_unmap re-unmap refused",
            "ever_entered=false",
            "run_cpu_mask=0x0",
            "flush_cpu_mask=0x0",
        ] {
            assert!(r30_6.contains(needle), "run-r30-6 lost `{needle}`");
        }
    }

    /// (b) — the mechanism the grid exercises, executed host-side:
    /// `MissingCapability("nrips")` carries the capability name
    /// verbatim into the serial token AND maps to the frozen
    /// `SYS_ERR_VM_UNSUPPORTED` wire code — the refusal IS the T-class
    /// cell's verdict. Source pins lock the gate order: `nested_paging`
    /// then `nrips`, both before any guest state is touched.
    #[test]
    fn vmentry_refusal_mechanism_executed() {
        let err = VmmError::MissingCapability("nrips");
        assert_eq!(err.as_str(), "nrips");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_VM_UNSUPPORTED,
            "the nrips refusal must surface as SYS_ERR_VM_UNSUPPORTED"
        );
        let vm = read_anchor(VM_RS);
        let run_arm = vm
            .find("fn svm_vcpu_run(")
            .expect("vm.rs lost svm_vcpu_run");
        let np_gate = vm[run_arm..]
            .find("caps.features.nested_paging")
            .expect("svm_vcpu_run lost the NP gate");
        let nrips_gate = vm[run_arm..]
            .find("caps.features.nrips")
            .expect("svm_vcpu_run lost the nrips gate");
        let nrips_err = vm[run_arm..]
            .find("MissingCapability(\"nrips\")")
            .expect("svm_vcpu_run lost the nrips refusal");
        assert!(
            np_gate < nrips_gate && nrips_gate < nrips_err,
            "the nrips gate must refuse MissingCapability verbatim after the NP gate"
        );
        let set_intercepts = vm[run_arm..]
            .find("vmcb.set_intercepts_basic()")
            .expect("svm_vcpu_run lost the intercept programming");
        assert!(
            nrips_err < set_intercepts,
            "the nrips refusal must fire BEFORE any VMCB/guest state is touched"
        );
    }

    /// (b) — the door chain's wire surface is still served on the
    /// created-but-refused vcpu: `SYS_VCPU_REGS` dispatch exists in the
    /// kernel syscall table and prints the typed refusal token.
    #[test]
    fn vmentry_door_chain_surface_pinned() {
        let sys = read_anchor("kernel/src/syscall/mod.rs");
        for needle in [
            "crate::syscall::abi::SYS_VCPU_RUN =>",
            "crate::syscall::abi::SYS_VCPU_REGS =>",
            "[VM] SYS_VCPU_RUN: {}",
            "[VM] SYS_VCPU_REGS: {}",
        ] {
            assert!(sys.contains(needle), "syscall table lost `{needle}`");
        }
        let svm = read_anchor(SVM_RS);
        assert!(
            svm.contains("svm_vmrun_stub"),
            "svm.rs lost the entry stub (never executes on TCG — its existence is the pin, never its run)"
        );
    }

    /// (a)+(b) — the cell roster: every mechanism-grid cell landed its
    /// sidecar + three iteration logs, each carrying the feature set,
    /// the intremap posture, and `marker_chains=present_in_order` — the
    /// evidence contract the 38.2b row established, verbatim.
    #[test]
    fn mechanism_grid_cell_roster_committed() {
        for (cell, ir) in GRID_CELLS {
            let dir = format!("kernel/logs/r41-3/{cell}");
            let side = read_anchor(&format!("{dir}/r38-2-pttcg.cmd.txt"));
            for needle in [
                "features=r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm",
                &format!("intremap={ir}"),
                "qemu64,+svm,+npt",
                "iter1_marker_chains=present_in_order",
                "iter2_marker_chains=present_in_order",
                "iter3_marker_chains=present_in_order",
                "iter1_log_sha256=",
                "iter2_log_sha256=",
                "iter3_log_sha256=",
                "exit_status=",
            ] {
                assert!(side.contains(needle), "{cell} sidecar lost `{needle}`");
            }
            for n in 1..=3 {
                let log = read_anchor(&format!("{dir}/r38-2-pttcg.r{n}.log"));
                assert!(
                    log.len() > 4096,
                    "{cell} r{n} log is implausibly small ({} bytes)",
                    log.len()
                );
                assert!(
                    log.contains("[vmm_smoke] pt"),
                        "{cell} r{n} log lost the pt marker family"
                );
            }
        }
    }

    /// (b) — the vmentry-gate cell roster: each leg's sidecar + serial
    /// log committed, the refusal pair verbatim in the log, and the
    /// bound on evidence — `guest exit matrix observed` never appears
    /// (no guest executes under TCG; the refusal is the verdict).
    #[test]
    fn vmentry_cell_roster_committed() {
        for (cell, leg) in [
            ("vmentry-r30-1", "r30-1-tcg"),
            ("vmentry-r30-2", "r30-2-tcg"),
            ("vmentry-r30-6", "r30-6-tcg"),
        ] {
            let dir = format!("kernel/logs/r41-3/{cell}");
            let side = read_anchor(&format!("{dir}/{leg}.cmd.txt"));
            assert!(
                side.contains("hypervisor-svm") && side.contains("qemu64,+svm,+npt"),
                "{cell} sidecar lost the pinned profile/features"
            );
            let log = read_anchor(&format!("{dir}/{leg}.log"));
            for needle in [
                "[VM] SYS_VCPU_RUN: nrips",
                "[VMM] VCPU_RUN refused: nrips",
                "[vmm_smoke] vcpu_regs rax write+read-back 0xa1a1",
                "[vmm_smoke] vcpu_regs rip write+read-back 0x1000",
                "[vmm_smoke] vcpu_regs nrip read ",
                "[vmm_smoke] vcpu_regs unallocated reg refused",
                "[vmm_smoke] vcpu_regs nrip write refused",
                "[vmm_smoke] vcpu_regs unallocated op refused",
            ] {
                assert!(log.contains(needle), "{cell} log lost `{needle}`");
            }
            assert!(
                !log.contains("guest exit matrix observed"),
                "{cell} log shows a guest exit matrix on TCG — impossible without nrip-save; treat as a finding"
            );
        }
        // r30-6's §9 teardown arm: the never-entered Vm frees clean.
        let r6 = read_anchor("kernel/logs/r41-3/vmentry-r30-6/r30-6-tcg.log");
        for needle in [
            "[TEARDOWN] vCPU 1 freed ever_entered=false",
            "[TEARDOWN] Vm 1 freed run_cpu_mask=0x0",
            "[TEARDOWN] GuestMemory 1 flush_cpu_mask=0x0",
        ] {
            assert!(r6.contains(needle), "vmentry-r30-6 lost `{needle}`");
        }
    }

    /// (c) — the marker table exists and names every cell's verdict
    /// class against its baseline (byte-identical / named-drift /
    /// new-cell), plus each cell's bound verbatim.
    #[test]
    fn marker_table_and_cell_bounds_verbatim() {
        let notes = read_anchor(NOTES);
        for (cell, _) in GRID_CELLS {
            assert!(
                notes.contains(cell),
                "NOTES.md marker table lost the {cell} row"
            );
        }
        for cell in VMENTRY_CELLS {
            assert!(
                notes.contains(cell),
                "NOTES.md marker table lost the {cell} row"
            );
        }
        for bound in [
            "TCG = emulated SVM-only",
            "nrip-save",
            "the refusal IS the cell's verdict",
            "no guest executes",
            "DQ-29-1",
            "no VMX TCG leg exists",
            "TCG cannot emulate VT-x",
        ] {
            assert!(notes.contains(bound), "NOTES.md lost the bound `{bound}`");
        }
    }

    /// (c) — the vendor twin bound: no VMX TCG runner can exist (QEMU
    /// TCG cannot emulate VT-x) — asserted structurally against the
    /// tools/ directory, never probed-around.
    #[test]
    fn no_vmx_tcg_leg_exists() {
        let tools = std::fs::read_dir(anchor_path("tools"))
            .expect("tools/ unreadable");
        for entry in tools.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(
                !(name.contains("vmx") && name.contains("tcg")),
                "a VMX TCG runner appeared: {name} — TCG cannot emulate VT-x (the DQ-29-1 vendor twin bound)"
            );
        }
        // The surviving fault-campaign carrier stays named (its file
        // is 39.6-corr-owned — recorded, never edited).
        assert!(
            anchor_path(R39_6_RUNNER).exists(),
            "run-r39-6-tcg.sh missing — the surviving fault-campaign carrier"
        );
    }

    /// P41-R7 — the sidecar exists and the `| 41.3 |` row is appended
    /// at END of `## Ledger` (only the phase's own remaining rows may
    /// follow it).
    #[test]
    fn ledger_row_and_sidecar() {
        assert!(
            anchor_path(SIDECAR).exists(),
            "the r41-3-tcggrid.cmd.txt sidecar is absent"
        );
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
            .find(|l| l.starts_with("| 41.3 |") )
            .expect("ledger missing the 41.3 row");
        assert!(
            row.contains("done") && row.contains("phase41 41.3:"),
            "the 41.3 ledger row is incomplete: {row}"
        );
        let tail_after = ledger.split("| 41.3 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(row_id, "41.4" | "41.5" | "41.6" | "41-inv" | "41-corr" | "41-rev" | "41-ev"),
                "unexpected ledger row after 41.3's: {row_id}"
            );
        }
    }
}
