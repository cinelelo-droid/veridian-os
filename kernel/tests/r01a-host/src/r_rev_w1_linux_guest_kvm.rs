//! Independent hostile review pins for `feat/w1-linux-guest-kvm`
//! @`a6e8f6a7` (PR #25, base `wave1/integration` tip `83cfef9f`) —
//! read-only on production files. Verified-good pins re-derive the
//! lane's claims at committed-serial level: every claimed marker
//! verbatim, the `/init` marker absent from serials while present in
//! the authored overlay, every parked leg recorded parked with its
//! reason, the minimal `--vendor`/`--linux-guest-carrier` runner diff,
//! and zero production/ABI drift in the lane's commit range.
//! Four `defect_*` pins assert the FIXED shapes of findings
//! F-W1-LINUX_GUEST_KVM-1..4 (uncommitted sideband quantification,
//! KV-SMP-1 "environment" overclaim vs the kernel deadline marginal
//! its own serial proves, unevidenced reproduction variants, and the
//! unnarrated orphan TCG serial); they stay red on this head until a
//! corrective lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::PathBuf;

    const DOC: &str = "docs/tracku/W1_LINUX_GUEST_KVM.md";
    const RUNNER: &str = "tools/run-qemu-linux-kvm.sh";
    const VM: &str = "kernel/src/vm.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const INIT_SRC: &str = "tools/linux-guest/rootfs-overlay/init";
    const LOGS: &str = "kernel/logs/kvm-linux-guest";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W1-LINUX_GUEST_KVM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w1-linux-guest-kvm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn log_file(name: &str) -> String {
        read_anchor(&format!("{LOGS}/{name}"))
    }

    /// Recursive walk of a directory returning every file path.
    fn walk(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(&dir).expect("logs dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(path, out);
            } else {
                out.push(path);
            }
        }
    }

    /// All committed files under kernel/logs/ (any subdirectory).
    fn committed_log_files() -> Vec<PathBuf> {
        let mut out = Vec::new();
        walk(repo_root().join("kernel/logs"), &mut out);
        out
    }

    /// Every claimed marker appears verbatim in the committed evidence
    /// logs — the mission's hard check. Also pins the negative claim:
    /// the `/init` guest marker is absent from every serial capture
    /// (it is only in the build validation log's expected-outputs note
    /// and the authored overlay), matching the parked verdict.
    #[test]
    fn claimed_markers_verbatim_in_committed_logs() {
        let probe = log_file("hypervisor-probe.kvm-intel.log");
        for needle in [
            "[HYP] probe complete: HypervisorCapabilities { backend: IntelVmx",
            "unrestricted_guest=true",
            "EXIT=0",
            "kvm_intel",
        ] {
            assert!(probe.contains(needle), "probe log missing {needle}");
        }
        let kv = log_file("userland-kv-smoke.kvm-intel.log");
        for needle in [
            "[SCHED] Scheduler started",
            "[TIMER DEBUG] cpu=0 tick=1",
            "[TIMER DEBUG] cpu=0 tick=3",
            "userland kv smoke did not complete",
        ] {
            assert!(kv.contains(needle), "kv-smoke log missing {needle}");
        }
        assert!(
            !kv.contains("[init] Initramfs loaded successfully at ring 3"),
            "kv-smoke serial claims a ring-3 print it never reached"
        );
        let carrier = log_file("linux-guest-carrier.kvm-intel.log");
        for needle in [
            "[SMP] post-INIT AP timeout is terminal",
            "kernel/src/arch/x86_64/smp.rs:1230",
            "started_mask=0x3",
            "[BUILD] Building kernel (release)",
            "kvm_intel",
        ] {
            assert!(carrier.contains(needle), "carrier log missing {needle}");
        }
        let oom = log_file("linux-guest-carrier-smp1.kvm-intel.log");
        for needle in [
            "Failed to create process CSpace root",
            "agent-memory untyped",
            "kernel/src/loader/mod.rs:219",
        ] {
            assert!(oom.contains(needle), "smp1 OOM log missing {needle}");
        }
        let wall = log_file("linux-guest-carrier-smp1-m512.kvm-intel.log");
        assert!(wall.contains("[TIMER DEBUG] cpu=0 tick=3"));
        assert!(
            !wall.contains("[init] Initramfs loaded successfully at ring 3"),
            "smp1-m512 serial claims a ring-3 print it never reached"
        );
        let tcg = log_file("linux-guest-carrier-release.tcg.log");
        for needle in [
            "[vmm_smoke] vm_create OK backend=SVM",
            "[VMM] VCPU_RUN refused: nrips",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4",
            "[A3] process exit: thread 6",
        ] {
            assert!(tcg.contains(needle), "tcg release log missing {needle}");
        }
        let dbg = log_file("linux-guest-carrier-m512.tcg.log");
        for needle in [
            "[init] Initramfs loaded successfully at ring 3",
            "staging demand 405 exceeds declared span 3888..3947; denied",
        ] {
            assert!(dbg.contains(needle), "tcg debug log missing {needle}");
        }
        let build = log_file("build-run.log");
        for needle in [
            "bzImage bytes=14513152 boot_flag=0xaa55 magic=HdrS protocol=0x020f",
            "magic=070701",
            "/init + busybox + usr/bin/vsock-probe",
            "[LDD-GUEST] expected outputs",
            "buildroot=2026.08 kernel=7.1.13",
            "20m25",
        ] {
            assert!(build.contains(needle), "build log missing {needle}");
        }
        // the /init marker: present in the authored overlay, absent from
        // every committed serial — the lane's parked claim is honest.
        assert!(read_anchor(INIT_SRC).contains("veridian-ldd guest: /init reached"));
        for serial in committed_log_files() {
            let name = serial.file_name().unwrap().to_string_lossy().to_string();
            if !(name.ends_with(".kvm-intel.log") || name.ends_with(".tcg.log")) {
                continue;
            }
            let body = std::fs::read_to_string(&serial).expect("serial read");
            assert!(
                !body.contains("veridian-ldd guest: /init reached"),
                "{name} carries a claimed-emitted /init marker"
            );
        }
    }

    /// The parked roster is honest: every carried leg is individually
    /// present in the doc's verdict table with
    /// `authored-run-ready-parked` — none silently skipped.
    #[test]
    fn parked_roster_each_leg_recorded() {
        let doc = read_anchor(DOC);
        for leg in [
            "33-K1", "33-K3", "34-K1", "35-K1", "36-K1", "36-K2", "37-K1", "37-K2", "38-K-1",
            "38-K-2", "38-K-4", "39-K-1", "39-K-5", "32-K1", "32-K5",
        ] {
            assert!(doc.contains(leg), "doc roster dropped leg {leg}");
        }
        assert_eq!(
            doc.matches("authored-run-ready-parked").count() >= 12,
            true,
            "parked rows collapsed — each leg must carry its own parked row"
        );
        assert!(doc.contains("VMX vmlaunch is host-gated in A3"));
        // the run-arm floor is a typed refusal in-tree, not a doc claim
        let vm = read_anchor(VM);
        assert!(vm.contains("VcpuBackendState::Vmx"));
        assert!(vm.contains("VMX vmlaunch is host-gated in A3"));
    }

    /// KV-SMP-1's committed serial carries the self-indicting stage
    /// sequence the review cites: panic after stage 16, then AP1
    /// completing 17–19 + OnlinePublished after the "terminal" halt.
    /// (Verified-good pin: the serial itself is honest; the finding is
    /// about the doc's "environment" label, not the serial.)
    #[test]
    fn kv_smp1_serial_shows_progressing_ap_after_panic() {
        let carrier = log_file("linux-guest-carrier.kvm-intel.log");
        let panic_pos = carrier
            .find("[SMP] post-INIT AP timeout is terminal")
            .expect("panic marker");
        let after = &carrier[panic_pos..];
        for needle in [
            "stage=OnlinePublished online_mask=0x3",
            "[SCHED] AP Core 1 scheduler idle loop started",
        ] {
            assert!(
                after.contains(needle),
                "serial no longer shows AP1 completing post-panic: {needle}"
            );
        }
        // the bound the panic arm enforces is the legacy spin-pause
        // deadline, not a wall-clock budget — kernel-bound by construction
        let smp = read_anchor(SMP);
        assert!(
            smp.contains("LegacyBootstrapDeadline::new(50_000_000)") /* Re-aim (merge-w1-vmx-exec-kvm): deadline widened by vmx lane fix */
        );
    }

    /// Runner diff stays minimal and authored: vendor autodetect with
    /// the AMD shape verbatim, the Intel `-cpu host` arm, the carrier
    /// feature list, §3 staging members, teardown-stop, and no `-accel
    /// tcg` surface added to the script (TCG controls remain manual
    /// QEMU invocations in the doc).
    #[test]
    fn runner_changes_minimal_and_tcg_untouched() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "--vendor)",
            "auto|amd|intel",
            "\"host,+nx,+xsave,+svm,+npt,+nrip-save\"",
            "-cpu host)",
            "kvm_intel nested",
            "--linux-guest-carrier)",
            "mode=\"linux-guest-carrier\"",
            "vmm_smoke.elf bzImage initramfs.cpio",
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
        assert!(
            !runner.contains("-accel tcg"),
            "runner gained a TCG surface — the TCG control path must stay manual"
        );
    }

    /// The lane's own commit range (`83cfef9f..a6e8f6a7`) touches no
    /// production source -- its recorded file set is pinned verbatim on
    /// committed bytes: every admitted path exists in the tree and none
    /// is under kernel/src, shared/src, init/src, bootloader/src, or
    /// abi/, and no lane-identifying marker ever reached a production
    /// source. (The `git diff <sha>` shell-out was SHA-dependent --
    /// CI's depth-1 checkouts lack the objects; the union-faithful
    /// hunks are committed bytes instead. F-IPC5-REV-3.)
    #[test]
    fn lane_range_has_zero_production_or_abi_drift() {
        const LANE_RANGE_FILES: &[&str] = &[
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W1_LINUX_GUEST_KVM.md",
            "kernel/logs/kvm-linux-guest/build-run.log",
            "kernel/logs/kvm-linux-guest/hypervisor-probe.kvm-intel.log",
            "kernel/logs/kvm-linux-guest/linux-guest-carrier-m512.tcg.log",
            "kernel/logs/kvm-linux-guest/linux-guest-carrier-release.tcg.log",
            "kernel/logs/kvm-linux-guest/linux-guest-carrier-smp1-m512.kvm-intel.log",
            "kernel/logs/kvm-linux-guest/linux-guest-carrier-smp1.kvm-intel.log",
            "kernel/logs/kvm-linux-guest/linux-guest-carrier.kvm-intel.log",
            "kernel/logs/kvm-linux-guest/linux-guest-carrier.tcg.log",
            "kernel/logs/kvm-linux-guest/userland-kv-smoke-long.kvm-intel.log",
            "kernel/logs/kvm-linux-guest/userland-kv-smoke.kvm-intel.log",
            "kernel/logs/solo-integration/linux-guest-kvm.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_audit_merge13.rs",
            "kernel/tests/r01a-host/src/r_audit_merge14.rs",
            "kernel/tests/r01a-host/src/r_corr2_echo_gate_defaults.rs",
            "kernel/tests/r01a-host/src/r_corr_echo_gate_defaults.rs",
            "kernel/tests/r01a-host/src/r_echo_bounds.rs",
            "kernel/tests/r01a-host/src/r_echo_envp_argc0.rs",
            "kernel/tests/r01a-host/src/r_echo_readback_r1.rs",
            "kernel/tests/r01a-host/src/r_rev2_corr_echo_gate_defaults.rs",
            "kernel/tests/r01a-host/src/r_rev_echo_gate_chain.rs",
            "kernel/tests/r01a-host/src/r_rev_probe_death_siblings.rs",
            "kernel/tests/r01a-host/src/r_rev_registry_2_r1.rs",
            "kernel/tests/r01a-host/src/r_rev_tcg_echo_readback_1.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r3.rs",
            "kernel/tests/r01a-host/src/r_rev_user_elf_args.rs",
            "kernel/tests/r01a-host/src/r_rev_vfs_reap.rs",
            "kernel/tests/r01a-host/src/r_w1_linux_guest_kvm.rs",
            "tools/run-qemu-linux-kvm.sh",
        ];
        assert_eq!(LANE_RANGE_FILES.len(), 34, "lane range census drifted");
        for f in LANE_RANGE_FILES {
            assert!(anchor_path(f).exists(), "committed lane file missing: {f}");
            for prod in [
                "kernel/src/",
                "shared/src/",
                "init/src/",
                "bootloader/src/",
                "abi/",
            ] {
                assert!(!f.starts_with(prod), "lane touched production/ABI path {f}");
            }
        }
        // The union-faithful complement: a lane touching production
        // would have marked it -- no lane-identifying tag lives inside
        // a production source (non-UTF-8 blobs cannot carry a marker
        // and are skipped).
        for dir in ["kernel/src", "shared/src", "init/src", "bootloader/src"] {
            let mut files = Vec::new();
            walk(repo_root().join(dir), &mut files);
            for path in &files {
                let body = std::fs::read_to_string(path).unwrap_or_default();
                for tag in [
                    "linux-guest-kvm",
                    "linux_guest_kvm",
                    "LINUX_GUEST_KVM",
                    "kvm-linux-guest",
                ] {
                    assert!(
                        !body.contains(tag),
                        "lane marker {tag} inside production file {path:?}"
                    );
                }
            }
        }
    }

    /// F-W1-LINUX_GUEST_KVM-1 (expected-red, m): three uncommitted
    /// evidence claims presented as committed — (a) the `-d
    /// int,guest_errors` sideband (`0xFED40000`, ~833/s "for the whole
    /// window") asserted verbatim in doc :99-103 / lane sidecar
    /// :48-49 / TRACK-U row, with no committed capture under the
    /// lane's own evidence dir (a prior lane's r26-2/qemu-dbg.log
    /// carries the same reject stream for ITS run — corroborated
    /// class, not this run's evidence); (b) the bzImage/initramfs
    /// sha256 pair inside E1's "Validation tail" quote, absent from
    /// build-run.log's real tail; (c) the kv-smoke TCG-control serial.
    /// Fixed shape: the captures/digests are committed in the lane's
    /// evidence dir, or the doc/sidecar/ledger marks them
    /// uncommitted.
    #[test]
    fn defect_m_lgk1_uncommitted_evidence() {
        let mut lane_dir = Vec::new();
        walk(repo_root().join(LOGS), &mut lane_dir);
        let mut sideband_committed = false;
        for path in &lane_dir {
            if let Ok(body) = std::fs::read_to_string(path) {
                if body.contains("0xFED40000")
                    || body.contains("Invalid read")
                    || body.contains("guest_errors")
                {
                    sideband_committed = true;
                }
            }
        }
        let mut sha_committed = false;
        for path in committed_log_files() {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if name.ends_with(".cmd.txt") {
                continue; // sidecars are claims, not captures
            }
            if let Ok(body) = std::fs::read_to_string(path) {
                if body.contains("cb96e81b3501ee54e65c61517e7b11431d8d09e9a902f7a154e9a09ec1749515")
                    || body.contains(
                        "a932d87293893e90f9fd4cc0bb609241d1e1c6dcca373ee83ab13dba080858ac",
                    )
                {
                    sha_committed = true;
                }
            }
        }
        let doc = read_anchor(DOC);
        let sidecar = read_anchor("kernel/logs/solo-integration/linux-guest-kvm.cmd.txt");
        let ledger = read_anchor(TRACKER);
        let lgk_row = ledger
            .lines()
            .find(|l| l.starts_with("| linux-guest-kvm |"))
            .expect("subject row");
        let qualified = ["uncommitted", "not committed", "local observation"]
            .iter()
            .any(|q| doc.contains(q) || sidecar.contains(q) || lgk_row.contains(q));
        assert!(
            (sideband_committed && sha_committed) || qualified,
            "F-W1-LINUX_GUEST_KVM-1: the 0xFED40000 sideband and the E1 \
             sha256 pair are asserted as evidence with no committed \
             capture — commit them or mark them uncommitted \
             (sideband_committed={sideband_committed}, \
             sha_committed={sha_committed})"
        );
    }

    /// F-W1-LINUX_GUEST_KVM-2 (expected-red, m): the doc files KV-SMP-1
    /// as an environment finding, but its own committed serial shows
    /// AP1 completing stages 17–19 + `OnlinePublished` after the
    /// "terminal" panic — the legacy 100k-spin deadline fired on a
    /// progressing AP (kernel deadline-policy marginal, not pure
    /// environment). Fixed shape: the doc names the kernel-bound
    /// mechanism in the KV-SMP-1 finding.
    #[test]
    fn defect_m_lgk2_kv_smp1_environment_overclaim() {
        let doc = read_anchor(DOC);
        assert!(
            [
                "LegacyBootstrapDeadline",
                "spin_loop",
                "deadline",
                "post-panic",
                "progressing",
            ]
            .iter()
            .any(|q| doc.contains(q)),
            "F-W1-LINUX_GUEST_KVM-2: KV-SMP-1 is still labeled environment \
             without the kernel deadline mechanism its own serial proves"
        );
    }

    /// F-W1-LINUX_GUEST_KVM-3 (expected-red, n): the doc claims the
    /// ring-3 wall reproduces at "128/256/512 MiB" (:15) but no
    /// committed serial shows a ≤130 MiB usable-RAM run (committed
    /// values: 135/136/142/143/159/391/415 MiB). Fixed shape: the
    /// 128-MiB variant is evidenced or the claim stops asserting it.
    #[test]
    fn defect_n_lgk3_repro_claims_uncommitted() {
        let doc = read_anchor(DOC);
        let claims_128 = doc.contains("128/256/512") || doc.contains("128 MiB");
        let mut evidenced = false;
        let mut dir = Vec::new();
        walk(repo_root().join(LOGS), &mut dir);
        for path in dir {
            if let Ok(body) = std::fs::read_to_string(&path) {
                for line in body.lines() {
                    if let Some(pos) = line.find("Total usable RAM: ") {
                        let num = line[pos + 18..]
                            .split_whitespace()
                            .next()
                            .unwrap_or("0")
                            .parse::<u32>()
                            .unwrap_or(0);
                        if num > 0 && num <= 130 {
                            evidenced = true;
                        }
                    }
                }
            }
        }
        assert!(
            !claims_128 || evidenced,
            "F-W1-LINUX_GUEST_KVM-3: doc claims a 128 MiB reproduction with \
             no committed serial"
        );
    }

    /// F-W1-LINUX_GUEST_KVM-4 (expected-red, n): the committed
    /// `linux-guest-carrier.tcg.log` — a different, earlier denial
    /// shape (`0 devices + 0 authority records` →
    /// `request does not resolve against inventory; spawn denied`) —
    /// is never narrated in the doc. Fixed shape: the doc names the
    /// file or its denial shape, or the file is removed.
    #[test]
    fn defect_n_lgk4_orphan_tcg_log_unnarrated() {
        let orphan = repo_root().join(LOGS).join("linux-guest-carrier.tcg.log");
        let doc = read_anchor(DOC);
        let narrated = [
            "linux-guest-carrier.tcg.log",
            "does not resolve against inventory",
            "0 devices + 0 authority",
        ]
        .iter()
        .any(|q| doc.contains(q));
        assert!(
            !orphan.exists() || narrated,
            "F-W1-LINUX_GUEST_KVM-4: linux-guest-carrier.tcg.log committed \
             but never narrated"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w1_linux_guest_kvm\","));
        assert!(lib.contains("\"| rev-w1-linux-guest-kvm |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_w1_linux_guest_kvm;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-w1-linux-guest-kvm |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_w1_linux_guest_kvm;"));
        assert!(successor_admits("| rev-w1-linux-guest-kvm |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w1-linux-guest-kvm |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REVIEW_DOC).contains("SOUND"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w1-linux-guest-kvm", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_w1_linux_guest_kvm::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
