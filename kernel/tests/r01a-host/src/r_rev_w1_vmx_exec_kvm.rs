//! Independent review pins for `w1-vmx-exec-kvm` @1bffec48 (PR #27)
//! — a hostile pass over the lane's claimed KI-1/KI-5/KI-6 real-VMX
//! legs under KVM nested VMX. Verified-good pins re-derive both
//! committed serial chains byte-offset-ordered straight from the
//! runner's own arrays, re-derive the refusal leg's pre-arm provenance
//! (zero VMXON/vmlaunch markers), and pin the fixed shapes of
//! d-W1KVM-1/d-W1KVM-2 plus the d-W1KVM-3 disclosure. Two
//! `defect_*` pins assert the FIXED shape of the residual findings —
//! F-W1-vmx-exec-kvm-1 (no BSP-wide run serialization; `vmxrun.rs`
//! carries no `static` lock/gate over the per-BSP VMX session) and
//! F-W1-vmx-exec-kvm-2 (KI-1's executed payload never named or
//! contrasted with the authored e1000-STATUS trigger) — and stay red
//! on this head until correctives land.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w1-vmx-kvm.sh";
    const EXEC_LOG: &str = "kernel/logs/kvm-vmx-exec/ki1-carrier/logs/w1-vmx-kvm.log";
    const REFUSAL_LOG: &str = "kernel/logs/kvm-vmx-exec/ki5-refusal/logs/w1-vmx-kvm.log";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const LANE_DOC: &str = "docs/tracku/W1_VMX_EXEC_KVM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/vmx-exec-kvm.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w1_vmx_exec_kvm.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W1-VMX_EXEC_KVM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w1-vmx-exec-kvm.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Re-derive the runner's marker arrays at source level: every
    /// `"..."` literal inside the named `ARR=(` … `)` block, with
    /// `"${SPINE[@]}"` spliced to the SPINE block's literals (the
    /// runner composes both chains over the shared boot spine).
    fn chain(name: &str) -> Vec<String> {
        let script = read_anchor(RUNNER);
        let spine = array_literals(&script, "SPINE=(");
        let mut out = Vec::new();
        let start = script
            .find(&format!("{name}=("))
            .unwrap_or_else(|| panic!("runner lost {name}"));
        let rest = &script[start..];
        let end = rest.find("\n)").map(|e| start + e).unwrap_or(script.len());
        for line in script[start..end].lines() {
            if line.contains("${SPINE[@]}") {
                out.extend(spine.iter().cloned());
                continue;
            }
            if let Some(q0) = line.find('"') {
                if let Some(q1) = line[q0 + 1..].find('"') {
                    out.push(line[q0 + 1..q0 + 1 + q1].to_string());
                }
            }
        }
        out
    }

    fn array_literals(script: &str, header: &str) -> Vec<String> {
        let start = script.find(header).expect("array header");
        let rest = &script[start..];
        let end = rest.find("\n)").map(|e| start + e).unwrap_or(script.len());
        script[start..end]
            .lines()
            .filter_map(|line| {
                let q0 = line.find('"')?;
                let q1 = line[q0 + 1..].find('"')?;
                Some(line[q0 + 1..q0 + 1 + q1].to_string())
            })
            .collect()
    }

    /// The runner's own `assert_chain`: each marker must appear at a
    /// strictly increasing byte offset — re-verified here against the
    /// committed log, independent of the shell implementation.
    fn assert_ordered(log: &str, markers: &[String]) {
        let mut pos = 0usize;
        for (i, m) in markers.iter().enumerate() {
            let hit = log[pos..]
                .find(m.as_str())
                .unwrap_or_else(|| panic!("marker {i} missing: {m}"));
            pos += hit + m.len();
        }
    }

    /// KI-1 + KI-6 re-derived on the committed exec serial: the full
    /// 43-marker CHAIN_EXEC chain is byte-offset-ordered, the A-29-1
    /// exit matrix names decode through the 41.2 contract in order,
    /// the kicked run and post-kick EPT re-entry are present, and the
    /// live-VMCS §9 teardown carries its currency masks.
    #[test]
    fn exec_chain_and_matrix_reverified() {
        let chain = chain("CHAIN_EXEC");
        assert_eq!(chain.len(), 43, "runner CHAIN_EXEC census drifted");
        let log = read_anchor(EXEC_LOG);
        assert_ordered(&log, &chain);
        let mut pos = 0usize;
        for name in [
            "exit=CPUID",
            "exit=IO",
            "exit=MSR",
            "exit=MSR",
            "exit=EPT_VIOLATION",
            "exit=HALT",
        ] {
            let hit = log[pos..]
                .find(name)
                .unwrap_or_else(|| panic!("exit matrix lost {name}"));
            pos += hit + name.len();
        }
        for needle in [
            "guest exit matrix observed (K-class)",
            "kicked run reports KICK",
            "post-kick run exit EPT_VIOLATION",
            "run_cpu_mask=0x1",
            "flush_cpu_mask=0x1",
            "INVEPT",
            "ever_entered=true",
        ] {
            assert!(log.contains(needle), "exec log lost {needle}");
        }
        // Runner's panic-window gate: no KERNEL PANIC at or before the
        // last chain marker's byte offset.
        if let Some(panic_pos) = log.find("KERNEL PANIC") {
            let last_marker = chain.last().unwrap();
            let last_pos = log.rfind(last_marker.as_str()).unwrap();
            assert!(panic_pos > last_pos, "panic inside the evidence window");
        }
    }

    /// KI-5 re-derived: the committed refusal serial carries the whole
    /// 42-marker CHAIN_REFUSAL chain in order AND is genuinely the
    /// pre-arm tree — zero VMXON/vmlaunch/VMCS-controls markers appear
    /// anywhere in it — with the refused arm's `ever_entered=false`
    /// teardown (both currency masks 0x0).
    #[test]
    fn refusal_chain_genuinely_prearm() {
        let chain = chain("CHAIN_REFUSAL");
        assert_eq!(chain.len(), 42, "runner CHAIN_REFUSAL census drifted");
        let log = read_anchor(REFUSAL_LOG);
        assert_ordered(&log, &chain);
        assert!(
            log.contains("VMX vmlaunch is host-gated in A3"),
            "typed refusal literal lost"
        );
        for banned in ["[HYP] VMXON ok", "VM-entry vmlaunch", "VMCS controls ok"] {
            assert!(
                !log.contains(banned),
                "refusal log carries an arm-side marker {banned} — not pre-arm"
            );
        }
        for needle in [
            "ever_entered=false",
            "run_cpu_mask=0x0",
            "flush_cpu_mask=0x0",
        ] {
            assert!(log.contains(needle), "refusal teardown lost {needle}");
        }
    }

    /// Verified-good pins: both defect fixes and the env-bound
    /// disclosure are committed in their correct shapes.
    #[test]
    fn defect_fix_shapes_verified() {
        let smp = read_anchor(SMP);
        assert!(
            smp.contains("LegacyBootstrapDeadline::new(50_000_000)"),
            "d-W1KVM-1 fix lost (50M deadline)"
        );
        let vmx = read_anchor(VMX);
        for needle in [
            "\"vmwrite {field}, {value}\"",
            "\"vmread {value}, {field}\"",
            "SMBASE stays at its zeroed-alloc value",
        ] {
            assert!(vmx.contains(needle), "vmx.rs lost {needle}");
        }
        let vmxrun = read_anchor(VMXRUN);
        assert!(
            vmxrun.contains("vmx run arm is BSP-only"),
            "BSP-only refusal literal lost"
        );
    }

    /// The lane landed every convention: pin file, lib.rs END decl,
    /// TRACK-U END row, sidecar fields, named lane doc with all three
    /// KI legs.
    #[test]
    fn lane_conventions_landed() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w1_vmx_exec_kvm;"));
        read_anchor(LANE_PIN);
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w1-vmx-exec-kvm |"))
            .expect("lane row missing");
        assert!(row.contains("`feat/w1-vmx-exec-kvm`"));
        assert!(row.contains("W1_VMX_EXEC_KVM.md"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["KI-1", "KI-5", "KI-6", "KVM-Intel"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(needle), "lane sidecar lost {needle}");
        }
    }

    /// F-W1-vmx-exec-kvm-1 (expected-red): `vcpu_run` mutates the
    /// per-BSP VMX session singletons (`BSP_HOST`/`current_vmcs_phys`/
    /// `vmcs_launched`/`LAST_VMEXIT`) through short lock windows while
    /// the door holds only the per-vCPU latch — a preempted arm lets a
    /// second vCPU's run displace the current VMCS mid-call, and the
    /// resumed arm then `vmresume`s the foreign VMCS with this vCPU's
    /// stashed frame and `advance_guest_rip`s its `GUEST_RIP`. Fixed
    /// shape: the arm carries a BSP-wide run-serialization construct —
    /// a `static` item in `vmxrun.rs` typed `Mutex`/`AtomicBool`/
    /// `Semaphore`/`Once` — spanning `ensure_current_vmcs` →
    /// `advance_guest_rip`. Today `vmxrun.rs` declares no `static`
    /// item at all (the word appears only in comments).
    #[test]
    fn defect_m_w1kvm1_bsp_vmx_run_unserialized() {
        let src = read_anchor(VMXRUN);
        let gate = src
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("//") && !line.starts_with("//!"))
            .filter(|line| line.contains("static "))
            .any(|line| {
                line.contains("Mutex")
                    || line.contains("AtomicBool")
                    || line.contains("Semaphore")
                    || line.contains("Once")
            });
        assert!(
            gate,
            "F-W1-vmx-exec-kvm-1: no BSP-wide run serialization in vmxrun.rs \
             — concurrent vCPU runs share the per-BSP VMX session unlocked"
        );
    }

    /// F-W1-vmx-exec-kvm-2 (expected-red): KI-1 executed the checked-in
    /// traversal blob `vmm_smoke/payload/blob.bin` (CPUID/OUT 0xe9/
    /// RDMSR/WRMSR/MOV[0x2000]/HLT), not the authored leg's e1000-STATUS
    /// passthrough trigger — the lane doc never names the payload nor
    /// discloses the delta. Fixed shape: the doc names `blob.bin` and
    /// states the authored e1000/passthrough shape is unexercised.
    #[test]
    fn defect_m_w1kvm2_ki1_payload_undisclosed() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("blob.bin") && doc.contains("e1000"),
            "F-W1-vmx-exec-kvm-2: lane doc does not disclose that KI-1 ran \
             the traversal blob, not the authored e1000-STATUS passthrough trigger"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w1_vmx_exec_kvm;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w1-vmx-exec-kvm |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w1-vmx-exec-kvm |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W1-vmx-exec-kvm-1", "0c/1M/1m/3n"] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w1-vmx-exec-kvm", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_w1_vmx_exec_kvm::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
