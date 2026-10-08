//! Pins for lane `feat/w3-linux-guest-r2` — the wave-3 retry of the
//! KI-2 leg ("boot a Linux guest inside the VMM on nested-VMX KVM")
//! parked by `feat/w1-linux-guest-kvm` and re-bounded by
//! `feat/w2-i3b-kvm-intel`. The lane ran the linux-guest carrier
//! (`vmm_smoke` + authored blob.bin riding the bzImage-bearing
//! initramfs tar) under `-accel kvm` on QEMU 6.2 nested-VMX.
//!
//! Evidence classes (both pinned):
//! - **ran** — the *release* carrier completed the full vmlaunch→
//!   exit→vmresume K-class matrix under nested-VMX KVM, 3/3 reps:
//!   `-cpu Icelake-Server-v5,+invtsc,+vmx` ×2 and `-cpu host` ×1, each
//!   to the terminal marker `[vmm_smoke] exiting; teardown via
//!   SYS_PROCESS_EXIT`. That is KI-2's honest floor achieved: a flat
//!   binary guest exercises the real VMCS path end-to-end (VMXON →
//!   VMCS authored → vmlaunch → CPUID/IO/MSR-R/MSR-W/EPT@0x6000/HALT
//!   exits → vmresume → inject/pause/kick matrix → teardown).
//! - **parked** — the *debug* carrier parks at **KV-U-1**, W1's
//!   ring-3 dispatch finding now root-caused by this lane (gdb on
//!   the QEMU stub): a leaked `CORE_QUEUES[0]` spin-mutex held from
//!   before the first armed tick → every timer IRQ fails `try_lock`
//!   and re-arms 10 µs (`scheduler.rs:2284-2287`) → BSP ~100 % inside
//!   `timer_tick`/`rollback_expired_migrations`, zero dispatches,
//!   `vmm_smoke` never runs. Deterministic in debug builds under KVM
//!   LAPIC timing; dodged by release timing; absent under TCG. The
//!   defect is a scheduler kernel-src bug — out of this lane's
//!   allowed range — so the lane names the mechanism and records the
//!   timing bound verbatim rather than fixing it.
//!
//! The W1 wall "VMX vmlaunch is host-gated in A3" is gone — wave 2's
//! live `vmxrun::vcpu_run` arm carried the real vmlaunch here.
//!
//! The literal "Linux guest" consumer (`/init` on a real bzImage) is
//! still out of reach: the bzImage+initramfs.cpio ride the tar as
//! inert members — no domain-side bzImage consumer exists, and the
//! r30-2 gmem window (960 frames ≈ 3.75 MiB) is under the ~14 MiB
//! bzImage anyway. Documented as a carrier-coverage bound, not an
//! environment bound.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const SMOKE_RS: &str = "vmm_smoke/src/main.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const LOG_REL1: &str =
        "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.log";
    const LOG_REL2: &str =
        "kernel/logs/w3-linux-guest-r2/carrier-release.icelake-vmx-smp1-m512.rep2.log";
    const LOG_HOST: &str = "kernel/logs/w3-linux-guest-r2/carrier-release.host-smp1-m512.log";
    const LOG_DBG_VMX: &str = "kernel/logs/w3-linux-guest-r2/carrier.icelake-vmx-smp1-m512.log";
    const LOG_DBG_NOVMX: &str = "kernel/logs/w3-linux-guest-r2/carrier.icelake-smp1-m512.log";
    const LOG_KV_SERIAL: &str = "kernel/logs/w3-linux-guest-r2/kv-u1-serial.icelake-smp1-m512.log";
    const LOG_KV_SIDEBAND: &str =
        "kernel/logs/w3-linux-guest-r2/kv-u1-sideband.icelake-smp1-m512.log";
    const LOG_KV_SMOKE: &str =
        "kernel/logs/w3-linux-guest-r2/userland-kv-smoke.icelake-smp1-m512.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W3_LINUX_GUEST_R2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Runner shape: nested-VMX probe, carrier/userland modes, the
    /// verbatim `carrier_cpu=` sidecar field, and the fail-closed
    /// linux-guest payload requirement.
    #[test]
    fn runner_shape_and_env_probe() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "/dev/kvm",
            "nested-VMX-KVM-Intel",
            "linux-guest-carrier",
            "carrier_cpu=",
            "--release",
            "bzImage",
            "initramfs.cpio",
            "_terminal_marker=observed",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }

    /// Ran-class evidence (release, icelake+vmx rep 1): the ordered
    /// K-class chain — HYP probe/VMXON/VMCS, real vmlaunch, the six
    /// named exits incl. the door-shifted EPT@0x6000, inject/pause/
    /// kick legs, the matrix marker, and the teardown terminal marker.
    #[test]
    fn release_carrier_carries_full_kclass_matrix_in_order() {
        let log = read_anchor(LOG_REL1);
        let mut pos = 0usize;
        for needle in [
            "[HYP] selected backend=VMX",
            "[HYP] VMXON ok at phys",
            "[HYP] VMCS controls ok:",
            "[HYP] VM-entry vmlaunch phys=",
            "[vmm_smoke] vcpu_run[0] exit=CPUID",
            "[vmm_smoke] vcpu_run[1] exit=IO",
            "[vmm_smoke] vcpu_run[2] exit=MSR",
            "[vmm_smoke] vcpu_run[3] exit=MSR",
            "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
            "[vmm_smoke] vcpu_run[5] exit=HALT",
            "[vmm_smoke] guest exit matrix observed (K-class)",
            "[vmm_smoke] kicked run reports KICK (class 16)",
            "[vmm_smoke] post-kick run exit EPT_VIOLATION",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// Ran-class stability + env reps: rep 2 (same cpu) and the
    /// `-cpu host` rep both reached the terminal marker with the same
    /// exit matrix — the release build dodges KV-U-1 on 3/3 nested-
    /// VMX reps, and `host` no longer hits the W2 leaf-0x15/0x16
    /// ZeroDenominator bound on this code path.
    #[test]
    fn release_stability_and_host_reps_ran() {
        for (f, cpu) in [
            (LOG_REL2, "Icelake-Server-v5,+invtsc,+vmx rep2"),
            (LOG_HOST, "-cpu host rep"),
        ] {
            let log = read_anchor(f);
            for needle in [
                "[HYP] selected backend=VMX",
                "[HYP] VM-entry vmlaunch phys=",
                "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
                "[vmm_smoke] guest exit matrix observed (K-class)",
                "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            ] {
                assert!(log.contains(needle), "{cpu} ({f}) missing {needle}");
            }
        }
    }

    /// Parked-class evidence (debug build): the icelake+vmx debug
    /// carrier passes the HYP probe then parks at KV-U-1 — the serial
    /// ends after the third timer-debug tick with NO vmlaunch and NO
    /// terminal marker; vmm_smoke is never dispatched. The no-`+vmx`
    /// debug carrier instead fails closed at the HYP probe
    /// (`UnsupportedCpu`), the env-gate verdict that forced `+vmx`.
    #[test]
    fn debug_carrier_parks_at_kv_u1_and_env_gate_fails_closed() {
        let dbg = read_anchor(LOG_DBG_VMX);
        assert!(dbg.contains("[HYP] selected backend=VMX"));
        assert!(dbg.contains("[SCHED] Scheduler started"));
        assert!(dbg.contains("[TIMER DEBUG] cpu=0 tick=3"));
        assert!(!dbg.contains("[HYP] VM-entry vmlaunch"));
        assert!(!dbg.contains("[vmm_smoke] exiting; teardown"));
        let novmx = read_anchor(LOG_DBG_NOVMX);
        for needle in ["CPUID VMX: unsupported", "probe failed", "UnsupportedCpu"] {
            assert!(novmx.contains(needle), "no-vmx debug log missing {needle}");
        }
    }

    /// Sideband + kv-smoke captures: the -d int,guest_errors capture
    /// (50k rejected TPM-TIS reads, early-boot burst) and the kv-smoke
    /// stall serials are committed per F-W1-LINUX_GUEST_KVM-1's
    /// sideband-commit rule.
    #[test]
    fn sideband_and_kv_smoke_captures_committed() {
        let sideband = read_anchor(LOG_KV_SIDEBAND);
        assert!(sideband.len() > 1_000_000);
        assert!(sideband.contains("0xFED40000"));
        assert!(sideband.contains("reason: rejected"));
        let kv_serial = read_anchor(LOG_KV_SERIAL);
        assert!(kv_serial.contains("[SCHED] Scheduler started"));
        assert!(!kv_serial.contains("static kv cache smoke passed"));
        let smoke = read_anchor(LOG_KV_SMOKE);
        assert!(smoke.contains("[SCHED] Scheduler started"));
    }

    /// KV-U-1 (W1's ring-3 finding, root-caused here) is named in
    /// the lane doc and its mechanism anchors are real: the failed-
    /// try_lock 10 µs re-arm site in scheduler.rs. (The defect itself
    /// is kernel-src — outside this lane's allowed range; naming the
    /// mechanism is the deliverable.)
    #[test]
    fn kv_u1_mechanism_anchors_and_doc_names_bound() {
        let sched = read_anchor(SCHED_RS);
        for needle in ["try_lock()", "set_oneshot(10)"] {
            assert!(sched.contains(needle), "scheduler missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "KV-U-1",
            "nested-VMX",
            "vmlaunch",
            "EPT_VIOLATION",
            "0x6000",
            "terminal marker",
            "bzImage",
            "debug",
            "release",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// vmm_smoke still carries the authored-blob program the carrier
    /// ran (flat-binary floor) — the leg did not move the goalposts.
    #[test]
    fn vmm_smoke_flat_binary_floor_program_unchanged() {
        let smoke = read_anchor(SMOKE_RS);
        for needle in [
            "blob.bin",
            "guest exit matrix observed",
            "post-kick run exit",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(smoke.contains(needle), "vmm_smoke missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census 463 (462 + this lane's row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w3-linux-guest-r2 |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w3_linux_guest_r2;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w3-linux-guest-r2", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (merge-w4-scheduler-mutex-leak): +3 ledger rows */ /* Re-aim (merge-w3-linux-guest-r2): merged-tip census */ /* this lane's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_w3_linux_guest_r2::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
