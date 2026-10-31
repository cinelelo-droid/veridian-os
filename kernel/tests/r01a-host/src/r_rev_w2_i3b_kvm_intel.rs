//! Independent hostile-review pins for `w2-i3b-kvm-intel` @c04b16e8
//! (PR #35) — the KI-7 leg (I.3B re-attempt's Intel half): multi-AP +
//! T1-storm serials under nested-VMX KVM on the named-model carrier
//! `Icelake-Server-v5,+invtsc`.
//!
//! Verified-good pins re-derive every committed verdict independently
//! of the lane's own asserts: the strict-verifier contract (exact
//! final-mask marker, per-AP ordered quadruple, deadline protocol,
//! hpet-calibrated source, zero panic) is checked straight against the
//! committed serials — and both legs were additionally re-executed on
//! this host (same box: Xeon Platinum 8559C, QEMU 6.2, vmx ×16):
//! `run-w2-i3b-kvm.sh --smp 4 --cpu Icelake-Server-v5,+invtsc` →
//! `PASS: R2 Success aps=3 mask=0xf`, and the storm feature set →
//! storm verdict then the d-W2I3B-2 panic verbatim at
//! `syscall/mod.rs:7519` (strict verifier `FAIL: forbidden: KERNEL
//! PANIC`). Committed evidence is genuine.
//!
//! One `defect_*` pin asserts the FIXED shape of the residual finding
//! — F-W2I3B-REV-1 (m): d-W2I3B-2 is a deterministic, fixable suite
//! defect (self-test SystemManager-root order-10 exhaustion on the
//! 256 MiB fixture), not an env bound — disclosure alone under-sells
//! it; a corr lane is required. The pin stays red until the self-test
//! stops allocating a SystemManager root.
//!
//! Verdict: REVISE — 0c/0M/1m/2n. Evidence sound; fix the classification.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOG_ROOT: &str = "kernel/logs/w2-i3b-kvm-intel";
    const RUNNER: &str = "tools/run-w2-i3b-kvm.sh";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const LANE_DOC: &str = "docs/tracku/W2_I3B_KVM_INTEL.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w2_i3b_kvm_intel.rs";
    const LANE_SIDECAR: &str =
        "kernel/logs/solo-integration/w2-i3b-kvm-intel.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REV_W2_I3B_KVM_INTEL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w2-i3b-kvm-intel.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Census: the lane's committed evidence tree is exactly 18 runs —
    /// 18 `.log`, 18 `.cmd.txt`, 17 `.verify.txt` (isolation carries
    /// none) = 53 files under `kernel/logs/w2-i3b-kvm-intel/`, split
    /// smp2×5, smp4×5, storm-smp4×5, env-gate×2, isolation×1. Any
    /// trimming, dropping, or padding fails this pin.
    #[test]
    fn evidence_census_18_runs_53_files() {
        for (dir, runs) in
            [("smp2", 5), ("smp4", 5), ("storm-smp4", 5)] {
            for rep in 1..=runs {
                for ext in ["log", "cmd.txt", "verify.txt"] {
                    read_anchor(&format!(
                        "{LOG_ROOT}/{dir}/run{rep:02}.{ext}"
                    ));
                }
            }
        }
        for smp in ["smp2", "smp4"] {
            for ext in ["log", "cmd.txt", "verify.txt"] {
                read_anchor(&format!(
                    "{LOG_ROOT}/env-gate/{smp}-run01.{ext}"
                ));
            }
        }
        read_anchor(&format!("{LOG_ROOT}/isolation/run01.log"));
        read_anchor(&format!("{LOG_ROOT}/isolation/run01.cmd.txt"));
    }

    /// Multi-AP serials: strict-verifier contract re-derived — the
    /// exact final-mask marker, the per-AP ordered quadruple
    /// (arbitration → commit → mask → deadline, one epoch per AP,
    /// sequential epochs across APs), `architectural deadline protocol
    /// passed`, the F.0E `hpet-calibrated` frequency source, and zero
    /// panic markers. This is the same contract the lane's own
    /// verify.txt asserts (`PASS: R2 Success`) — re-checked here from
    /// the raw serials, and independently re-executed on this host.
    #[test]
    fn multiap_serials_reverified_independent() {
        for (dir, aps, mask) in
            [("smp2", 1u32, "mask=0x3"), ("smp4", 3u32, "mask=0xf")] {
            for rep in 1..=5 {
                let log = read_anchor(&format!(
                    "{LOG_ROOT}/{dir}/run{rep:02}.log"
                ));
                assert!(
                    log.contains(&format!(
                        "[R02BI3AR2] final online mask {mask} expected_aps={aps}"
                    )),
                    "{dir}/run{rep:02} final mask marker lost"
                );
                assert!(
                    log.contains(
                        "[R02BI3A] architectural deadline protocol passed"
                    ),
                    "{dir}/run{rep:02} deadline protocol lost"
                );
                assert!(log.contains(
                    "frequency source selected source=hpet-calibrated"
                ));
                assert!(log.contains("HPET configuration restore verified"));
                let mut pos = 0usize;
                let mut prev_epoch: Option<String> = None;
                for ap in 1..=aps {
                    let mut epoch_of: Option<String> = None;
                    for marker in [
                        "AP Online arbitration won",
                        "Online commit completed",
                        "online mask updated",
                        "AP deadline honored",
                    ] {
                        let hit = log[pos..]
                            .find(marker)
                            .unwrap_or_else(|| {
                                panic!("{dir}/run{rep:02} AP{ap} lost {marker}")
                            });
                        let line_start = pos + hit;
                        let line_end = log[line_start..]
                            .find('\n')
                            .map(|e| line_start + e)
                            .unwrap_or(log.len());
                        let line = &log[line_start..line_end];
                        assert!(
                            line.contains(&format!("logical_id={ap} ")),
                            "{dir}/run{rep:02} {marker} not for logical_id={ap}: {line}"
                        );
                        let epoch = line
                            .split("attempt_epoch=")
                            .nth(1)
                            .and_then(|s| s.split_whitespace().next())
                            .expect("attempt_epoch field");
                        match &epoch_of {
                            None => epoch_of = Some(epoch.to_string()),
                            Some(e) => assert_eq!(e, epoch, "AP{ap} epoch split"),
                        }
                        pos = line_end;
                    }
                    if let Some(prev) = &prev_epoch {
                        assert_ne!(
                            prev,
                            epoch_of.as_ref().unwrap(),
                            "{dir}/run{rep:02} AP{ap} shares an epoch — \
                             attempts must be serialized"
                        );
                    }
                    prev_epoch = epoch_of;
                }
                assert!(
                    !log.contains("KERNEL PANIC") && !log.contains("panic at"),
                    "{dir}/run{rep:02} carries a panic"
                );
                let verify = read_anchor(&format!(
                    "{LOG_ROOT}/{dir}/run{rep:02}.verify.txt"
                ));
                assert!(
                    verify.contains(&format!(
                        "PASS: R2 Success aps={aps} {mask}"
                    )),
                    "{dir}/run{rep:02} verify.txt drifts from contract"
                );
            }
        }
    }

    /// Storm serials: `[R01S] alloc storm: PASS cpus=4 claims=32 all
    /// distinct` lands BEFORE the disclosed d-W2I3B-2 panic on every
    /// rep — re-verified byte-ordered; the strict verifier's own
    /// `FAIL: forbidden: KERNEL PANIC` is recorded verbatim in each
    /// verify.txt (the run's terminal state is honestly labeled, never
    /// rounded to PASS).
    #[test]
    fn storm_verdict_precedes_disclosed_panic() {
        for rep in 1..=5 {
            let log = read_anchor(&format!(
                "{LOG_ROOT}/storm-smp4/run{rep:02}.log"
            ));
            let verdict = log
                .find("[R01S] alloc storm: PASS cpus=4 claims=32 all distinct")
                .expect("storm verdict lost");
            let panic = log
                .find(
                    "self-test CSpace root allocation: \"failed to allocate \
                     bootstrap untyped memory\"",
                )
                .expect("d-W2I3B-2 panic verbatim lost");
            assert!(
                verdict < panic,
                "storm run{rep:02}: panic precedes verdict — ordering drifted"
            );
            assert!(log.contains("kernel/src/syscall/mod.rs:7519"));
            assert!(log.contains(
                "[R02BI3AR2] final online mask mask=0xf expected_aps=3"
            ));
            let verify = read_anchor(&format!(
                "{LOG_ROOT}/storm-smp4/run{rep:02}.verify.txt"
            ));
            for needle in [
                "FAIL: forbidden: KERNEL PANIC",
                "claims=32 all distinct",
                "syscall/mod.rs:7519",
            ] {
                assert!(
                    verify.contains(needle),
                    "storm run{rep:02} verify.txt lost {needle}"
                );
            }
        }
    }

    /// env-gate + isolation re-verified: both canonical-carrier reps
    /// carry the designed fail-closed `ZeroDenominator` → `BSP-only
    /// before INIT` posture verbatim (no AP online, no panic); the
    /// isolation rep reproduces the identical panic WITHOUT
    /// `r01s-alloc-storm` in its feature set — the storm exoneration
    /// is genuinely supported.
    #[test]
    fn env_gate_and_isolation_reverified() {
        for smp in ["smp2", "smp4"] {
            let log = read_anchor(&format!(
                "{LOG_ROOT}/env-gate/{smp}-run01.log"
            ));
            for needle in [
                "calibration rejected reason=ZeroDenominator restore=none",
                "bootstrap clock unavailable error=ZeroDenominator",
                "BSP-only before INIT",
            ] {
                assert!(log.contains(needle), "{smp} env-gate lost {needle}");
            }
            assert!(!log.contains("AP Online arbitration won"));
            assert!(!log.contains("KERNEL PANIC"));
            assert!(!log.contains("final online mask"));
            let side = read_anchor(&format!(
                "{LOG_ROOT}/env-gate/{smp}-run01.cmd.txt"
            ));
            assert!(side.contains("carrier_cpu=host,migratable=off"));
        }
        let iso = read_anchor(&format!("{LOG_ROOT}/isolation/run01.log"));
        assert!(!iso.contains("alloc storm:"));
        assert!(iso.contains(
            "self-test CSpace root allocation: \"failed to allocate \
             bootstrap untyped memory\""
        ));
        assert!(iso.contains("kernel/src/syscall/mod.rs:7519"));
        let iso_side =
            read_anchor(&format!("{LOG_ROOT}/isolation/run01.cmd.txt"));
        assert!(iso_side.contains(
            "features=r02b-i3ar2-linearizable,bringup-self-tests"
        ));
        assert!(!iso_side.contains("r01s-alloc-storm"));
    }

    /// Evidence-class honesty: every sidecar records
    /// `backend=nested-VMX-KVM-Intel` and the verbatim carrier — the
    /// named-model accommodation `Icelake-Server-v5,+invtsc` is never
    /// rounded to `host`, and the canonical `-cpu host,migratable=off`
    /// reps are confined to the env-gate records. The runner's
    /// fail-closed probe (no /dev/kvm, no vmx → exit 3) keeps the leg
    /// authored-run-ready-parked off KVM — the TCG bound is structurally
    /// respected (no TCG fallback exists to be violated).
    #[test]
    fn evidence_classes_and_tcg_bound_honest() {
        for (dir, n) in [("smp2", 5), ("smp4", 5), ("storm-smp4", 5)] {
            for rep in 1..=n {
                let side = read_anchor(&format!(
                    "{LOG_ROOT}/{dir}/run{rep:02}.cmd.txt"
                ));
                for needle in [
                    "backend=nested-VMX-KVM-Intel",
                    "carrier_cpu=Icelake-Server-v5,+invtsc",
                    "command=qemu-system-x86_64 -accel kvm",
                    "-cpu Icelake-Server-v5,+invtsc",
                    "exit_status=124",
                ] {
                    assert!(
                        side.contains(needle),
                        "{dir}/run{rep:02} cmd.txt lost {needle}"
                    );
                }
                assert!(
                    !side.contains("-cpu host"),
                    "{dir}/run{rep:02} rounds named-model to host"
                );
            }
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "backend=nested-VMX-KVM-Intel",
            "grep -qx vmx",
            "exit 3",
            "-accel kvm",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        // No TCG fallback arm: the only accel literal is kvm.
        for line in runner.lines() {
            if line.contains("-accel") && !line.trim_start().starts_with('#') {
                assert!(
                    line.contains("-accel kvm") && !line.contains("tcg"),
                    "runner gained a TCG arm: {line}"
                );
            }
        }
    }

    /// d-W2I3B-1 fix shape: the `pci` gate sits directly on the
    /// `install_door_mcfg` persist if-let, and `r02b-i3ar2-linearizable`
    /// does not transitively pull `pci` (verified: the feature maps to
    /// `r02b-i3af-hpet-tsc-calibration` only), so the ungated base call
    /// was a genuine E0433 and the lane head compiles on the non-pci
    /// profile (re-checked: `cargo check -p veridian-kernel --features
    /// r02b-i3ar2-linearizable` clean).
    #[test]
    fn defect_d_w2i3b1_fix_shape_and_no_collateral() {
        let src = read_anchor(MAIN_RS);
        let gate_idx = src
            .find("#[cfg(feature = \"pci\")]\n    if let Some(table) = mcfg")
            .expect("pci gate must sit directly on the mcfg persist if-let");
        let call_idx = src
            .find("pci::ecam::install_door_mcfg(table);")
            .expect("mcfg persist call");
        assert!(gate_idx < call_idx);
        // mod pci stays gated — the gate is load-bearing.
        assert!(src.contains("#[cfg(feature = \"pci\")]\nmod pci;"));
        // The persist call remains unconditional in shape: no extra cfg
        // leaks into surrounding platform wiring (mcfg still feeds
        // boot_resource_hints on every profile).
        assert!(src.contains("boot_resource_hints(dmar, mcfg)"));
        let manifest = read_anchor("kernel/Cargo.toml");
        assert!(manifest.contains(
            "r02b-i3ar2-linearizable = [\"r02b-i3af-hpet-tsc-calibration\"]"
        ));
    }

    /// .gitignore scope: the un-ignore covers ONLY
    /// `kernel/logs/w2-i3b-kvm-intel/**/*.log` — build-stage/esp/ovmf/
    /// target under it stay ignored. No other log dir is re-admitted.
    #[test]
    fn gitignore_scope_limited_to_lane_evidence() {
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w2-i3b-kvm-intel/**/*.log"));
        for still_ignored in [
            "kernel/logs/w2-i3b-kvm-intel/**/build-stage/",
            "kernel/logs/w2-i3b-kvm-intel/**/esp/",
            "kernel/logs/w2-i3b-kvm-intel/**/ovmf/",
            "kernel/logs/w2-i3b-kvm-intel/**/target/",
        ] {
            assert!(
                gi.contains(still_ignored),
                ".gitignore lost re-ignore {still_ignored}"
            );
        }
        // Every `!*.log` un-ignore stays inside evidence dirs — the
        // per-lane precedent the lane followed exactly.
        for line in gi.lines() {
            if line.starts_with('!') && line.contains(".log") {
                assert!(
                    line.starts_with("!kernel/logs/")
                        || line.starts_with("!kernel/docs/hardening/logs/"),
                    "log un-ignore outside evidence dirs: {line}"
                );
            }
        }
    }

    /// F-W2I3B-REV-1 (m, expected-red until corr): d-W2I3B-2 is a
    /// deterministic, fixable suite defect — `cspace_dispatch_self_test`
    /// allocates a full SystemManager root (~7 order-10 blocks ≈ 28 MiB
    /// against the 256 MiB fixture's drained pool) with no free path,
    /// so the 5th `run_bringup_self_tests` member panics identically
    /// with and without the storm (isolation reproduces it). That is
    /// resource accounting in self-test code — a kernel-side defect,
    /// not an env bound — and it permanently reds the strict verifier
    /// for every lane that enables the committed
    /// `bringup-self-tests,…` combo. FIXED shape: the self-test no
    /// longer allocates a SystemManager root (Minimal profile or an
    /// explicit teardown in-corr). Today it still calls
    /// `create_process_root_cspace()` — red until corr.
    #[test]
    fn defect_m_w2i3b_rev1_selftest_systemmanager_root() {
        let src = read_anchor(SYSCALL);
        let fn_idx = src
            .find("pub(crate) fn cspace_dispatch_self_test()")
            .expect("cspace_dispatch_self_test lost");
        let body = &src[fn_idx..];
        let end = body
            .find("\npub ")
            .map(|e| fn_idx + e)
            .unwrap_or(src.len());
        let body = &src[fn_idx..end];
        assert!(
            !body.contains("create_process_root_cspace()"),
            "F-W2I3B-REV-1: cspace_dispatch_self_test still allocates a \
             SystemManager root — d-W2I3B-2 unfixed (needs corr lane)"
        );
    }

    /// Lane + own bookkeeping: lane pin file, doc, sidecar, TRACK-U row
    /// and END decl all landed; this review's doc/sidecar/row/mod land
    /// at END; TRACK-U census re-aimed 468→453 by this row.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w2_i3b_kvm_intel;"));
        read_anchor(LANE_PIN);
        let ledger = read_anchor(TRACKER);
        let lane_row = ledger
            .lines()
            .find(|l| l.starts_with("| w2-i3b-kvm-intel |"))
            .expect("lane row missing");
        assert!(lane_row.contains("`feat/w2-i3b-kvm-intel`"));
        assert!(lane_row.contains("W2_I3B_KVM_INTEL.md"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["d-W2I3B-1", "d-W2I3B-2", "d-W2I3B-3", "KVM-Intel"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let lane_side = read_anchor(LANE_SIDECAR);
        for needle in ["BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(lane_side.contains(needle), "lane sidecar lost {needle}");
        }
        // Own admissions.
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w2_i3b_kvm_intel;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w2_i3b_kvm_intel\","));
        assert!(lib.contains("\"| rev-w2-i3b-kvm-intel |\","));
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w2-i3b-kvm-intel |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|l| l.starts_with("| rev-w2-i3b-kvm-intel |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost verdict");
        let rev_doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W2I3B-REV-1", "0c/0M/1m/2n"] {
            assert!(rev_doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w2-i3b-kvm-intel", "GATES:"] {
            assert!(sidecar.contains(needle), "own sidecar lost {needle}");
        }
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (rev-w2-i3b-kvm-intel): +1 END row */, /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
        );
    }
}
