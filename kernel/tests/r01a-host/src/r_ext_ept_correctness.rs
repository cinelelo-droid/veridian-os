//! EXT-EPT bounded evidence. Frozen-kernel findings are deliberately unresolved.
//! These are evidence/bound pins, never defect_* assertions of a fabricated fix.
//! Re-aim (w25-ept-fixes): F-EPT-1/F-EPT-2 are now fixed in kernel/src
//! (branch feat/w25-ept-fixes); the two bound_f_ept_* pins re-anchor to
//! the post-fix product contract -- the fixed-state assertions live in
//! kernel/tests/r01a-host/src/r_w25_ept_fixes.rs.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};

    const BASE: &str = "04632c341d932aa46b4a28d86803e0c69c82a84a";
    /// The lane's own branch tip as merged. Diff windows are pinned
    /// `BASE..LANE_HEAD` literally: `BASE..HEAD` on the merged tree
    /// also names the unioned bytes of every successor lane
    /// (integrator re-anchor, head-relative class).
    const LANE_HEAD: &str = "e2cbaf6833f2238875756114840bed9709ac9c9f";
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = root().join("target/ext-ept-correctness-host");
            let output = Command::new("python3")
                .arg(root().join("docs/verification/run-ept-products.py"))
                .arg("--repo").arg(root()).arg("--out").arg(&dir)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output().unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(output.status.success(), "production products failed: {stdout}\n{}", String::from_utf8_lossy(&output.stderr));
            // Independent manifest validation: every snapshotted input must
            // still match production, including the unmodified frozen files.
            let check = Command::new("python3").arg("-c").arg(
                "import hashlib,json,pathlib,sys; r=pathlib.Path(sys.argv[1]); d=pathlib.Path(sys.argv[2]); i=json.loads((d/'inputs.json').read_text()); assert all(hashlib.sha256((r/f).read_bytes()).hexdigest()==h for f,h in i.items()); p=(d/'ept_projection.rs').read_text(); v=(r/'kernel/src/arch/x86_64/vmx.rs').read_text(); start=v.index('impl Ept {'); depth=0; end=None\nfor n in range(v.index('{',start),len(v)):\n c=v[n]; depth+=(c=='{')-(c=='}')\n if depth==0: end=n+1; break\nassert v[start:end] in p; assert len(i)>=20; assert 'hardware_cache' not in p"
            ).arg(root()).arg(&dir).output().unwrap();
            assert!(check.status.success(), "snapshot/body identity failed: {}", String::from_utf8_lossy(&check.stderr));
            print!("{stdout}");
            stdout
        })
    }
    fn count(name: &str, states: usize, edges: u64, violations: u64) {
        assert!(products().contains(&format!(
            "{name}: {states} states; {edges} transitions; {violations} violations;"
        )));
        assert!(products().contains(&format!(
            "{name}: 0 states cannot reach a terminal via safe edges"
        )));
    }
    #[test]
    fn machinery_executes_unchanged_production_ept_walk() {
        count("software lifecycle aggregate", 1728, 6912, 0);
        let runner = source("docs/verification/run-ept-products.py");
        for needle in [
            "extract(vmx, \"impl Ept {\")",
            "extract(vm, \"pub fn teardown(&self)\")",
            "extract(vm, \"pub fn vmx_exit_reason_to_vmexit(\")",
            "hashlib.sha256",
        ] {
            assert!(runner.contains(needle));
        }
        let engine = source("kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs");
        for needle in [
            "VecDeque",
            "parents",
            "Violating edges are terminal",
            "500_000",
        ] {
            assert!(engine.contains(needle));
        }
    }
    #[test]
    fn heterogeneous_software_lookup_and_uc_leaf_encoding() {
        count("software lifecycle aggregate", 1728, 6912, 0);
        for bits in [1, 3, 5, 7] {
            for uc in [false, true] {
                for ad in [false, true] {
                    count(
                        &format!("software lifecycle perms={bits} uc={uc} ad={ad}"),
                        108,
                        432,
                        0,
                    );
                }
            }
        }
        assert!(products().contains("leaf overlap/split/merge refusal: 8 production sequences; 0 corrupted translations; merge into retained table refused"));
    }
    /// Re-aim (w25-ept-fixes): F-EPT-2 is fixed -- translate_gpa
    /// carries the same pre-index bound `translate` carries, so the
    /// aperture graph reports zero violations and the edge witnesses
    /// the refusal instead of the old aliased HPA.
    #[test]
    fn f_ept_2_fixed_aperture_guarded() {
        count("F-EPT-2 software aperture aggregate", 6, 6, 0);
        for size in [12, 21, 30] {
            count(&format!("F-EPT-2 software aperture size={size}"), 2, 2, 0);
        }
        assert!(
            products().contains(
                "translate_gpa GPA=0x1000000003000 -> None; translate -> None"
            )
        );
    }
    /// Re-aim (w25-ept-fixes): F-EPT-1 is fixed -- teardown's Vmx arm
    /// delivers the retired EPTP's single-context invalidation in place
    /// on the issuing CPU (mask 0x0/0x1 -> Ok). Recorded remote run-CPUs
    /// have no delivery machinery: the set is then undeliverable and the
    /// root stays retained fail-closed -- the honest residual bound, the
    /// remaining 2 violations, never a fabricated broadcast.
    #[test]
    fn f_ept_1_fixed_invept_wired_remote_bound() {
        count("F-EPT-1 VMX invalidation prerequisite", 12, 24, 2);
        for needle in [
            "production teardown mask=0x0 -> Ok(()); issued=0",
            "production teardown mask=0x1 -> Ok(()); issued=1",
            "production teardown mask=0x2 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "production teardown mask=0x3 -> Err(\"VMX EPT flush (INVEPT): remote run-CPU delivery is not wired\"); issued=0",
            "undelivered flush; root retained fail-closed",
        ] {
            assert!(products().contains(needle), "{needle} missing");
        }
        let svm = source("kernel/src/vm.rs");
        assert!(svm.contains("vmcb.set_tlb_control(0x3).map_err(svm_err_to_vmm)?;"));
        let run = source("kernel/src/arch/x86_64/vmxrun.rs");
        assert!(run.contains("//! - No INVEPT:"));
    }
    #[test]
    fn exit_decode_distinguishes_48_and_49_and_is_deterministic() {
        count("exit taxonomy and decode determinism", 9217, 9216, 0);
        assert!(
            source("kernel/src/vm.rs")
                .contains("pub const VM_VMX_EXIT_REASON_EPT_MISCONFIG: u64 = 49;")
        );
        assert!(products().contains(
            "I2/I3/I4 hardware walk/cache/A-D: not-run; no processor transition reimplementation"
        ));
    }
    #[test]
    fn bound_ad_is_hardware_owned_and_shared_root_is_architectural() {
        count("software lifecycle aggregate", 1728, 6912, 0);
        assert!(
            source("kernel/src/arch/x86_64/vmx.rs")
                .contains("if caps.ept_ad_bits {\n            eptp |= EPTP_ENABLE_AD;")
        );
        let vm = source("kernel/src/vm.rs");
        assert!(vm.contains("pub gmem_id: u64,"));
        assert!(
            source("kernel/src/arch/x86_64/vmxrun.rs")
                .contains("GmemBackendState::Vmx { ept } => ept,")
        );
        assert!(products().contains("I5: architectural shared GuestMemory/EPT root per VM; per-vCPU private EPT views not implemented; STOP (b) thread bound"));
    }
    #[test]
    fn mmio_ram_exclusion_is_bounded_to_recorded_plans() {
        assert!(products().contains("MMIO zero-run exclusion: 9 production plan/window checks; 0 RAM overlaps; bound to RAM 256/512/768 MiB"));
        let leg = source("vmm_smoke/src/linux_leg.rs");
        assert!(leg.contains("(!cfg!(feature = \"ext-smp-ipi\")\n            && gmem_map(gmem_cptr, slot, con::LAPIC_STUB_GPA, perms_rw).is_err())"));
        // Legacy LAPIC RAM stub is named, not silently certified as faithful.
        assert!(source("docs/tracku/EXT_EPT_CORRECTNESS.md").contains("BOUND-EPT-LAPIC-STUB"));
    }
    #[test]
    fn carrier_bounds_and_report_do_not_claim_fixed_defects() {
        let report = source("docs/tracku/EXT_EPT_CORRECTNESS.md");
        for needle in [
            "STOP (a)",
            "F-EPT-1",
            "F-EPT-2",
            "carrier unavailable: no /dev/kvm",
            "guest-mark coverage: not-run",
            "No defect_* fixed-state pins",
        ] {
            assert!(report.contains(needle));
        }
        let sidecar = source("kernel/logs/ext-ept-correctness/cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
    }
    #[test]
    fn frozen_and_elf_surfaces_are_unchanged() {
        let output = Command::new("git")
            .arg("-C")
            .arg(root())
            .args([
                "diff",
                "--name-only",
                &format!("{BASE}..{LANE_HEAD}"),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
                "vmm_smoke",
                "init/src/loader.rs",
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(
            output.stdout.is_empty(),
            "scope stop changed production: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
    #[test]
    fn bookkeeping_mounts_and_end_row() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_ept_correctness\","));
        assert!(lib.contains("\"| ext-ept-correctness |\","));
        // Successor lanes keep appending END decls/rows: ours must
        // remain a decl/row the successor admits, never assert last.
        let last_decl = lib
            .lines()
            .rev()
            .find(|line| line.starts_with("pub mod "))
            .unwrap();
        assert!(
            last_decl == "pub mod r_ext_ept_correctness;"
                || crate::successor_admits(last_decl),
            "last END decl is {last_decl:?}; ours must append"
        );
        let track = source("TRACK-U-NATIVE-USERLAND.md");
        let last_row = track
            .lines()
            .rev()
            .find(|line| line.starts_with('|'))
            .unwrap();
        assert!(
            last_row.starts_with("| ext-ept-correctness |")
                || crate::successor_admits(last_row),
            "last TRACK-U row is {last_row:?}; ours must append"
        );
        let ignore = source(".gitignore");
        for needle in [
            "!kernel/logs/ext-ept-correctness/**/*.log",
            "!kernel/logs/ext-ept-correctness/**/*.txt",
        ] {
            assert!(ignore.contains(needle));
        }
    }
}
