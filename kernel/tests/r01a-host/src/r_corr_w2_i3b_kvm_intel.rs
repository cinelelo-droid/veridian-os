//! Corrective pins closing `rev/w2-i3b-kvm-intel`'s REVISE findings on
//! `corr/w2-i3b-kvm-intel`:
//! F-W2I3B-REV-1 (m) — d-W2I3B-2's deterministic panic is fixed
//! kernel-side per the review's recommended shape: `cspace_dispatch_
//! self_test` now allocates a Minimal root (self CNode + one bootstrap
//! Untyped — everything the CNode-syscall exercise needs) instead of a
//! full SystemManager grant set (~7 order-10 blocks ≈28 MiB), and BOTH
//! disposable test roots get an explicit `destroy_cspace` teardown
//! (T8b's leaked SystemManager root returned its ~28 MiB to the PMM;
//! the dispatcher test's Minimal root returns its block after the
//! restore). Re-executed under nested-VMX KVM on this host: the
//! `bringup-self-tests` combo AND the storm combo both run the suite to
//! completion — `[SYSCALL] CSpace dispatcher self-test passed` lands
//! where `kernel/src/syscall/mod.rs:7519` panic'd, then IPC/A2/exit-
//! status PASS and userland spawns. No panic marker.
//! F-W2I3B-REV-2 (n) — env-gate `verify.txt` records carry a
//! `provenance:` line naming the hand-authored class/absent format.
//! F-W2I3B-REV-3 (n) — the 13 committed cmd.txt sidecars that record
//! leg-shared/reused ESP dir names carry a `note=esp-dir-name-reuse`
//! disclosure line; `command=` stays the verbatim invocation.
//! Surfaced (disclosed, not this finding): A1 `vspace destroy` now
//! prints `FAIL reason=vspace incarnation unknown` — a preexisting
//! F-MEM-REV-1-1 fail-closed gate vs the self-test's unregistered
//! create_new_vspace, masked until now by the member-5 panic.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const LOG_ROOT: &str = "kernel/logs/w2-i3b-kvm-intel";
    const CORR_ROOT: &str = "kernel/logs/w2-i3b-kvm-intel/corr-selftest";
    const REVIEW_DOC: &str = "docs/reviews/REV_W2_I3B_KVM_INTEL.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W2_I3B_KVM_INTEL.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w2_i3b_kvm_intel.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w2-i3b-kvm-intel.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} lost"));
        let rest = &src[start..];
        let end = rest.find("\npub ").map(|e| start + e).unwrap_or(src.len());
        &src[start..end]
    }

    /// F-W2I3B-REV-1 closed, part 1 — the dispatcher self-test no
    /// longer allocates a SystemManager root: the body carries the
    /// Minimal-profile constructor and not the grant-set one. This is
    /// the pinned FIXED shape the review's expected-red defect pin
    /// asserted.
    #[test]
    fn f1_dispatcher_selftest_uses_minimal_root() {
        let body = {
            let src = read_anchor(SYSCALL);
            fn_body(&src, "pub(crate) fn cspace_dispatch_self_test()").to_string()
        };
        assert!(
            body.contains("create_minimal_root_cspace()"),
            "cspace_dispatch_self_test lost the Minimal root"
        );
        assert!(
            !body.contains("create_process_root_cspace()"),
            "F-W2I3B-REV-1: SystemManager root allocation is back"
        );
    }

    /// F-W2I3B-REV-1 closed, part 2 — both disposable test roots have
    /// an explicit teardown path: T8b's SystemManager root (which the
    /// exercise genuinely needs for its IoPort cap) is destroyed after
    /// the managed thread is deleted, and the dispatcher test destroys
    /// its Minimal root after the previous root is restored — a real
    /// free path between suite members where none existed.
    #[test]
    fn f1_test_roots_teardown_to_pmm() {
        let src = read_anchor(SYSCALL);
        let t8b = fn_body(&src, "fn test_ioport_recompute()").to_string();
        let del = t8b
            .find("scheduler::delete_thread(idx")
            .expect("T8b lost its thread teardown");
        let des = t8b
            .find("crate::cap::space::destroy_cspace(&root_cap)")
            .expect("T8b lost its root teardown");
        assert!(
            del < des,
            "T8b root must be destroyed after its thread is deleted"
        );
        let st = fn_body(&src, "pub(crate) fn cspace_dispatch_self_test()").to_string();
        let restore = st
            .find(".expect(\"restore BSP idle TCB\")")
            .expect("self-test lost the root restore");
        let des2 = st
            .find("crate::cap::space::destroy_cspace(&root)")
            .expect("self-test lost its root teardown");
        assert!(
            restore < des2,
            "self-test root must be destroyed after the restore"
        );
        // The destroy returns owned untypeds to the PMM — the exercised
        // path is the production exit teardown (destroy_cspace_on_exit).
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(space.contains("pub fn destroy_cspace("));
    }

    /// Validation leg 1 — the storm combo re-executed under nested-VMX
    /// KVM on this host: `[R01S] alloc storm: PASS` lands, then the
    /// member-5 marker prints where the panic used to fire; the suite
    /// runs to completion and userland spawns. Zero panic markers.
    #[test]
    fn validation_storm_leg_completes_past_member5() {
        let log = read_anchor(&format!("{CORR_ROOT}/selftest-storm/run01.log"));
        let storm = log
            .find("[R01S] alloc storm: PASS cpus=4 claims=32 all distinct")
            .expect("storm verdict lost");
        let t8b = log
            .find("[T8b] IoPort revocation recompute: PASS")
            .expect("T8b verdict lost");
        let member5 = log
            .find("[SYSCALL] CSpace dispatcher self-test passed")
            .expect("member-5 verdict lost — d-W2I3B-2 panic returned?");
        assert!(storm < t8b && t8b < member5, "verdict ordering drifted");
        for needle in [
            "[IPC] All self-tests passed",
            "[A2] cspace destroy: PASS",
            "[B012] exit-status table: PASS",
            "VeridianOS Phase V: Userland Transition",
        ] {
            let idx = log
                .find(needle)
                .unwrap_or_else(|| panic!("storm leg lost {needle}"));
            assert!(idx > member5, "{needle} precedes member-5 verdict");
        }
        assert!(
            !log.contains("KERNEL PANIC") && !log.contains("panic at"),
            "storm leg carries a panic"
        );
        assert!(
            !log.contains("self-test CSpace root allocation"),
            "storm leg still shows the d-W2I3B-2 allocation failure"
        );
        let side = read_anchor(&format!("{CORR_ROOT}/selftest-storm/run01.cmd.txt"));
        for needle in [
            "features=r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm",
            "backend=nested-VMX-KVM-Intel",
            "carrier_cpu=Icelake-Server-v5,+invtsc",
            "smp=4",
        ] {
            assert!(side.contains(needle), "storm sidecar lost {needle}");
        }
    }

    /// Validation leg 2 — the isolation combo (no storm feature):
    /// the same ordered completion, proving the fix closes the panic
    /// independent of the storm arm.
    #[test]
    fn validation_nostorm_leg_completes_past_member5() {
        let log = read_anchor(&format!("{CORR_ROOT}/selftest-nostorm/run01.log"));
        assert!(!log.contains("alloc storm:"));
        let member5 = log
            .find("[SYSCALL] CSpace dispatcher self-test passed")
            .expect("member-5 verdict lost");
        assert!(
            log.find("[T8b] IoPort revocation recompute: PASS")
                .expect("T8b verdict lost")
                < member5,
            "T8b must precede member 5"
        );
        assert!(log.contains("VeridianOS Phase V: Userland Transition"));
        assert!(
            !log.contains("KERNEL PANIC") && !log.contains("panic at"),
            "nostorm leg carries a panic"
        );
        let side = read_anchor(&format!("{CORR_ROOT}/selftest-nostorm/run01.cmd.txt"));
        assert!(side.contains("features=r02b-i3ar2-linearizable,bringup-self-tests"));
        assert!(!side.contains("r01s-alloc-storm"));
    }

    /// Surfaced wedge disclosed honestly: the A1 vspace-destroy member
    /// now prints `FAIL reason=vspace incarnation unknown` — the
    /// F-MEM-REV-1-1 fail-closed incarnation gate refuses a
    /// `create_new_vspace` root that no spawn path registered. This is
    /// preexisting on the hardened tree (the hardening postdates the
    /// last A1-PASS serial by ~11 days) and was masked on every prior
    /// `bringup-self-tests` leg by the member-5 panic. Non-fatal by
    /// design (print-and-continue); pinned verbatim so the next lane
    /// sees it classified, not new.
    #[test]
    fn surfaced_a1_wedge_disclosed() {
        let log = read_anchor(&format!("{CORR_ROOT}/selftest-storm/run01.log"));
        assert!(log.contains("[A1] vspace destroy: FAIL reason=vspace incarnation unknown"));
        let doc = read_anchor(CORR_DOC);
        assert!(
            doc.contains("vspace incarnation unknown"),
            "corr doc must disclose the A1 wedge"
        );
    }

    /// F-W2I3B-REV-2 closed: both env-gate verify.txt records carry an
    /// explicit provenance line naming the hand-authored class/absent
    /// format — the filename no longer implies strict-verifier output.
    #[test]
    fn f2_envgate_verify_provenance_labeled() {
        for smp in ["smp2", "smp4"] {
            let verify = read_anchor(&format!("{LOG_ROOT}/env-gate/{smp}-run01.verify.txt"));
            assert!(
                verify.contains("provenance: hand-authored"),
                "{smp} env-gate verify.txt lost the provenance label"
            );
            assert!(
                verify.contains("env-gated-canonical-carrier"),
                "{smp} env-gate record content drifted"
            );
        }
    }

    /// F-W2I3B-REV-3 closed: every committed cmd.txt that records a
    /// leg-shared/reused ESP dir name (smp4×5 + env-gate×2 carry the
    /// `esp-smp2` name; storm×5 `esp-storm`; isolation `esp-nostorm`)
    /// carries a `note=esp-dir-name-reuse` disclosure line. The
    /// `command=` field stays the verbatim invocation — the note only
    /// names the reuse.
    #[test]
    fn f3_esp_dir_reuse_disclosed() {
        for (dir, runs) in [("smp4", 5), ("storm-smp4", 5)] {
            for rep in 1..=runs {
                let side = read_anchor(&format!("{LOG_ROOT}/{dir}/run{rep:02}.cmd.txt"));
                assert!(
                    side.contains("note=esp-dir-name-reuse"),
                    "{dir}/run{rep:02} cmd.txt lost the reuse note"
                );
            }
        }
        for f in [
            "env-gate/smp2-run01",
            "env-gate/smp4-run01",
            "isolation/run01",
        ] {
            let side = read_anchor(&format!("{LOG_ROOT}/{f}.cmd.txt"));
            assert!(
                side.contains("note=esp-dir-name-reuse"),
                "{f} cmd.txt lost the reuse note"
            );
        }
    }

    /// Lane bookkeeping: the review's expected-red defect pin is now
    /// GREEN on this head (asserted here by construction — the pin file
    /// is read back and its asserted shape is re-checked); own lib.rs
    /// END decl + MODS/ROWS sorted admissions; TRACK-U END row appends
    /// (census 459→454); own sidecar fields; corr doc exists with the
    /// finding verbatim.
    #[test]
    fn evidence_and_bookkeeping() {
        // The rev pin's defect cell re-derived on this head's source.
        let rev_pin = read_anchor(REV_PIN);
        assert!(rev_pin.contains("defect_m_w2i3b_rev1_selftest_systemmanager_root"));
        let src = read_anchor(SYSCALL);
        let body = fn_body(&src, "pub(crate) fn cspace_dispatch_self_test()").to_string();
        assert!(
            !body.contains("create_process_root_cspace()"),
            "review defect pin would still be red"
        );

        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w2_i3b_kvm_intel;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(lib.contains("\"r_corr_w2_i3b_kvm_intel\","));
        assert!(lib.contains("\"| corr-w2-i3b-kvm-intel |\","));

        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| corr-w2-i3b-kvm-intel |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w2-i3b-kvm-intel |"))
            .expect("corr row");
        assert!(
            own_row.contains("create_minimal_root_cspace") || own_row.contains("Minimal"),
            "corr row lost the fix name"
        );
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (corr-w2-i3b-kvm-intel): +1 END row */ /* Re-aim (merge-corr-w2-i3b): union +2 w2-vcpu-sregs-72 rows */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w2_i3b_kvm_intel::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);

        let doc = read_anchor(CORR_DOC);
        for needle in ["F-W2I3B-REV-1", "Minimal", "teardown"] {
            assert!(doc.contains(needle), "corr doc lost {needle}");
        }
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w2-i3b-kvm-intel",
            "F-W2I3B-REV-1",
        ] {
            assert!(review.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w2-i3b-kvm-intel", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
    }
}
