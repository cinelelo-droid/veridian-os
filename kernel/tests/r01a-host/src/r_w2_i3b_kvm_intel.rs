//! Pins for lane `feat/w2-i3b-kvm-intel` — KI-7, the I.3B re-attempt's
//! Intel half (roadmap-41.4 verbatim: "I.3B multi-AP KVM matrix
//! (WS4-CANON-1 + T1 storm)"), executed on nested-VMX KVM Intel silicon
//! (Xeon Platinum 8559C, vmx ×16, kvm_intel nested=Y).
//!
//! Evidence classes, verbatim:
//!   * KVM-Intel named-model carrier (`-cpu Icelake-Server-v5,+invtsc`)
//!     — the accommodation that reaches real multi-AP evidence on this
//!     host; smp2×5 + smp4×5 strict-verifier PASS, T1 storm smp4×5
//!     `claims=32 all distinct`.
//!   * env-gated canonical carrier (`-cpu host,migratable=off`) —
//!     deterministic `ZeroDenominator` → BSP-only, recorded verbatim
//!     (d-W2I3B-3 env bound, not a kernel failure).
//!
//! Findings:
//!   * d-W2I3B-1 FIXED — `pci::ecam::install_door_mcfg` needed the
//!     `pci` feature gate (`mod pci` is gated; the A-32-4 call was not).
//!   * d-W2I3B-2 DISCLOSED — `bringup-self-tests` deterministically
//!     panics at `syscall/mod.rs:7519` ("failed to allocate bootstrap
//!     untyped memory") after the storm verdict; storm-exonerated by
//!     the isolation run (identical panic without `r01s-alloc-storm`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const MAIN_RS: &str = "kernel/src/main.rs";
    const RUNNER: &str = "tools/run-w2-i3b-kvm.sh";
    const LANE_DOC: &str = "docs/tracku/W2_I3B_KVM_INTEL.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/w2-i3b-kvm-intel.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOG_ROOT: &str = "kernel/logs/w2-i3b-kvm-intel";

    /// d-W2I3B-1 is load-bearing: the A-32-4 mcfg persist call must stay
    /// behind the `pci` feature gate so `r02a1-topology-reconcile`-family
    /// builds without `pci` compile.
    #[test]
    fn defect_d_w2i3b1_mcfg_pci_gate() {
        let src = read_anchor(MAIN_RS);
        let gate_idx = src
            .find("#[cfg(feature = \"pci\")]\n    if let Some(table) = mcfg")
            .expect("pci gate must sit directly on the mcfg persist if-let");
        let call_idx = src
            .find("pci::ecam::install_door_mcfg(table);")
            .expect("mcfg persist call");
        assert!(gate_idx < call_idx);
    }

    /// KI-7 multi-AP serials (KVM-Intel named-model carrier): every rep
    /// carries the exact final mask, the deadline protocol line, and the
    /// per-AP quadruple in order for each expected AP.
    #[test]
    fn multiap_serials_carry_quadruple_and_mask() {
        for (dir, aps, mask) in [("smp2", 1u32, "mask=0x3"), ("smp4", 3u32, "mask=0xf")] {
            for rep in 1..=5 {
                let log = read_anchor(&format!(
                    "{LOG_ROOT}/{dir}/run{rep:02}.log"
                ));
                let final_line = format!(
                    "[R02BI3AR2] final online mask {mask} expected_aps={aps}"
                );
                assert!(
                    log.contains(&final_line),
                    "{dir}/run{rep:02} missing {final_line}"
                );
                assert!(
                    log.contains("[R02BI3A] architectural deadline protocol passed"),
                    "{dir}/run{rep:02} missing deadline protocol"
                );
                // Ordered quadruple per AP logical id; AP attempts are
                // serialized, so the scan cursor persists across APs.
                let mut pos = 0usize;
                for ap in 1..=aps {
                    for marker in [
                        "AP Online arbitration won",
                        "Online commit completed",
                        "online mask updated",
                        "AP deadline honored",
                    ] {
                        let needle = format!("logical_id={ap} ");
                        let span = log[pos..].find(marker).unwrap_or_else(|| {
                            panic!("{dir}/run{rep:02} AP{ap} missing {marker}")
                        });
                        let region_start = pos + span;
                        let line_end =
                            log[region_start..].find('\n').unwrap_or(0) + region_start;
                        assert!(
                            log[pos..=line_end].contains(&needle),
                            "{dir}/run{rep:02} {marker} not for logical_id={ap}"
                        );
                        pos = line_end;
                    }
                }
                assert!(
                    !log.contains("KERNEL PANIC") && !log.contains("panic at"),
                    "{dir}/run{rep:02} carries a panic"
                );
                // HPET-calibrated source: the F.0E transaction ran and
                // restored before first INIT.
                assert!(log.contains(
                    "frequency source selected source=hpet-calibrated"
                ));
                assert!(log.contains("HPET configuration restore verified"));
                let verify = read_anchor(&format!(
                    "{LOG_ROOT}/{dir}/run{rep:02}.verify.txt"
                ));
                assert!(verify.contains("PASS: R2 Success"));
            }
        }
    }

    /// T1 storm serials (KVM-Intel, storm feature set): the parked
    /// verdict landed 5/5 — and the disclosed d-W2I3B-2 panic is pinned
    /// verbatim (recorded, not hidden).
    #[test]
    fn storm_serials_carry_verdict_and_disclosed_panic() {
        for rep in 1..=5 {
            let log = read_anchor(&format!(
                "{LOG_ROOT}/storm-smp4/run{rep:02}.log"
            ));
            for needle in [
                "[R01S] alloc storm: PASS cpus=4 claims=32 all distinct",
                "[R02BI3AR2] final online mask mask=0xf expected_aps=3",
                "[R02BI3A] architectural deadline protocol passed",
            ] {
                assert!(log.contains(needle), "storm run{rep:02} missing {needle}");
            }
            // d-W2I3B-2 verbatim — the suite panic lands AFTER the storm
            // verdict on every rep.
            let verdict_idx = log
                .find("[R01S] alloc storm: PASS")
                .expect("storm verdict");
            let panic_idx = log
                .find("self-test CSpace root allocation: \"failed to allocate bootstrap untyped memory\"")
                .expect("d-W2I3B-2 panic verbatim");
            assert!(verdict_idx < panic_idx);
            assert!(log.contains("kernel/src/syscall/mod.rs:7519"));
            let verify = read_anchor(&format!(
                "{LOG_ROOT}/storm-smp4/run{rep:02}.verify.txt"
            ));
            assert!(verify.contains("FAIL: forbidden: KERNEL PANIC"));
            assert!(verify.contains("claims=32 all distinct"));
        }
    }

    /// env-gate record (canonical carrier): both reps deterministic
    /// ZeroDenominator → BSP-only, no panic, no AP online.
    #[test]
    fn env_gate_serials_carry_zerodenominator_verbatim() {
        for smp in ["smp2", "smp4"] {
            let log =
                read_anchor(&format!("{LOG_ROOT}/env-gate/{smp}-run01.log"));
            for needle in [
                "calibration rejected reason=ZeroDenominator restore=none",
                "bootstrap clock unavailable error=ZeroDenominator",
                "BSP-only before INIT",
            ] {
                assert!(log.contains(needle), "{smp} env-gate missing {needle}");
            }
            assert!(!log.contains("AP Online arbitration won"));
            assert!(!log.contains("KERNEL PANIC"));
            let verify = read_anchor(&format!(
                "{LOG_ROOT}/env-gate/{smp}-run01.verify.txt"
            ));
            assert!(verify.contains("env-gated-canonical-carrier"));
        }
    }

    /// Isolation leg: bringup-self-tests WITHOUT the storm reproduces the
    /// same panic — the storm is exonerated (pinned, not asserted away).
    #[test]
    fn isolation_log_exonerates_storm() {
        let log = read_anchor(&format!("{LOG_ROOT}/isolation/run01.log"));
        assert!(log.contains("architectural deadline protocol passed"));
        assert!(!log.contains("alloc storm:"));
        assert!(log.contains(
            "self-test CSpace root allocation: \"failed to allocate bootstrap untyped memory\""
        ));
        assert!(log.contains("kernel/src/syscall/mod.rs:7519"));
    }

    /// Evidence class labels: every cmd.txt sidecar carries the honest
    /// backend and the verbatim carrier CPU; the lane doc names all
    /// three findings.
    #[test]
    fn evidence_classes_and_sidecars() {
        let runner = read_anchor(RUNNER);
        assert!(runner.contains("backend=nested-VMX-KVM-Intel"));
        assert!(runner.contains("carrier_cpu="));
        assert!(runner.contains("vmx"));
        for (dir, n) in [("smp2", 5), ("smp4", 5), ("storm-smp4", 5)] {
            for rep in 1..=n {
                let side = read_anchor(&format!(
                    "{LOG_ROOT}/{dir}/run{rep:02}.cmd.txt"
                ));
                assert!(side.contains("backend=nested-VMX-KVM-Intel"));
                assert!(side.contains("carrier_cpu=Icelake-Server-v5,+invtsc"));
            }
        }
        for smp in ["smp2", "smp4"] {
            let side = read_anchor(&format!(
                "{LOG_ROOT}/env-gate/{smp}-run01.cmd.txt"
            ));
            assert!(side.contains("carrier_cpu=host,migratable=off"));
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["d-W2I3B-1", "d-W2I3B-2", "d-W2I3B-3", "KVM-Intel"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, sorted MODS /
    /// ROWS admissions, own sidecar fields, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w2-i3b-kvm-intel |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w2_i3b_kvm_intel;" || successor_admits(last_mod));
        assert!(lib.contains("\"r_w2_i3b_kvm_intel\","));
        assert!(lib.contains("\"| w2-i3b-kvm-intel |\","));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE: a6ddd2b5",
            "BRANCH: feat/w2-i3b-kvm-intel",
            "GATES:",
            "Icelake-Server-v5,+invtsc",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
       assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (w2-i3b-kvm-intel): +1 END row */, "TRACK-U row census drifted"); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
