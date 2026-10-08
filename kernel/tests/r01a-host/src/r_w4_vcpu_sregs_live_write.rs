//! Pins for lane `feat/w4-vcpu-sregs-live-write` — the SYS_VCPU_SREGS
//! live-write leg. W2's A-30-1 adjoined the row-72 door (READ/WRITE
//! ops over the 19–58 sreg-id space, both twins, closed-extensible
//! append at `VCPU_REG_END`); this lane's question was whether
//! `OP_WRITE` on a RUNNING-capable vCPU actually reaches the VMCS
//! before the next VM-entry or only via the first-entry image.
//!
//! Verdict: **verified-complete** — the live-write leg was already
//! end-to-end at source: the door's `sreg_write` lands on the staged
//! `VcpuSregImage` and marks the field dirty (`dirty |= 1 << idx`);
//! a KICK-consume run never dispatches a backend so the bit rides
//! through; the next REAL entry's resume arm applies exactly the
//! dirty set (`apply_sregs_to_vmcs` → `vmwrite_checked` per dirty idx
//! → `clear_dirty`) and post-exit `sync_sregs_from_vmcs` folds the
//! VMCS back into the image. Zero production bytes this lane — the
//! deliverable is the missing K-class evidence leg + pins.
//!
//! The in-flight write shape is named the **parked window**: `run()`
//! holds the vCPU latch for the whole in-flight span (Entered at
//! vm.rs:1470 → Parked at :1586), so the door can never observe a
//! vCPU inside VMX non-root — a mid-flight write is inexpressible,
//! and `VcpuNotParked` stays the typed backstop. Host-only fields
//! remain unreachable: `SREG_VMCS_FIELDS` is a 40-entry
//! `VMCS_GUEST_*` table — no host-field id exists in the wire space.
//!
//! Evidence class: **KVM-Intel** — `tools/run-w4-sregs-live-write.sh`
//! booted the kernel under QEMU-KVM nested-VMX (`-accel kvm -cpu
//! Icelake-Server-v5,+invtsc,+vmx`). The carrier writes
//! `ds.base 0x4000 → 0xc000` on a parked, previously-entered vCPU;
//! the write rode through two KICK-consume runs untouched and applied
//! at the post-kick entry's vmresume (`[HYP] vmcs guest sregs: 1
//! door fields applied`), shifting the zeros-tail `add [bx+si],al`
//! write fault from gpa `0x4000` to `EPT_VIOLATION p0=0xc000` —
//! mid-run write → next-entry effect on the real VMCS. Committed
//! serial at `kernel/logs/w4-vcpu-sregs-live-write/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SMOKE_RS: &str = "vmm_smoke/src/main.rs";
    const RUNNER: &str = "tools/run-w4-sregs-live-write.sh";
    const LANE_DOC: &str = "docs/tracku/W4_VCPU_SREGS_LIVE_WRITE.md";
    const EXEC_LOG: &str = "kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.log";
    const RUN_SIDECAR: &str = "kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/w4-vcpu-sregs-live-write.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The live-write path is end-to-end at source: the door's write
    /// arm lands on the staged image and marks the field dirty, the
    /// VMX resume arm applies ONLY the dirty set and clears it, and
    /// post-exit sync folds the VMCS back so a parked read observes
    /// the effective entered state.
    #[test]
    fn live_write_path_is_end_to_end_at_source() {
        let space = read_anchor(SPACE_RS);
        let decl = space
            .find("pub(crate) fn vcpu_sregs(")
            .expect("vcpu_sregs door");
        let win = &space[decl..decl + 3000];
        for needle in [
            "VcpuDying",
            "VcpuNotParked",
            "CapRights::WRITE",
            "vm::VcpuObject::sregs",
        ] {
            assert!(win.contains(needle), "space door missing {needle}");
        }
        let vm = read_anchor(VM_RS);
        for needle in [
            "a::VCPU_SREGS_OP_READ | a::VCPU_SREGS_OP_WRITE",
            "fn sreg_write(",
            "vmcs.sregs.set(sreg.index(), value)",
            "self.dirty |= 1 << idx",
            "pub fn dirty_mask(",
            "pub fn dirty_count(",
            "pub fn clear_dirty(",
            "pub fn sync(",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "fn apply_sregs_to_vmcs(",
            "let dirty = sregs.dirty_mask()",
            "if dirty & (1u64 << idx) == 0",
            "vmwrite_checked(*field, sreg_effective(idx, sregs.get(idx))",
            "sregs.clear_dirty()",
            "fn sync_sregs_from_vmcs(",
            "fn sreg_effective(",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        let vmxrun = read_anchor(VMXRUN_RS);
        for needle in [
            "let first_entry = vmcs_clear || !unsafe { (*vcpu).ever_entered }",
            "configure_vmcs_guest_state(&mut vmcs.sregs)",
            "door fields applied (first-entry image)",
            "apply_sregs_to_vmcs(&mut vmcs.sregs)",
            "[HYP] vmcs guest sregs: {} door fields applied",
            "sync_sregs_from_vmcs",
        ] {
            assert!(vmxrun.contains(needle), "vmxrun.rs missing {needle}");
        }
    }

    /// The in-flight write shape is the parked window: `run()` holds
    /// the vCPU latch for the whole in-flight span (Entered set at
    /// entry, Parked restored post-exit), so the door can never
    /// observe a vCPU inside VMX non-root — a mid-flight write is
    /// inexpressible and `VcpuNotParked` is the typed backstop. A
    /// KICK latched while Parked is consumed at generic entry
    /// (`VmExit::Kick`) WITHOUT backend dispatch — dirty bits ride
    /// through kick runs untouched.
    #[test]
    fn in_flight_write_shape_is_the_parked_window() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "latch.run_state = VcpuRunState::Entered { cpu, runner }",
            "latch.run_state = VcpuRunState::Parked",
            "VmExit::Kick",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let space = read_anchor(SPACE_RS);
        assert!(space.contains("if latch.run_state != vm::VcpuRunState::Parked"));
    }

    /// Host-only fields stay unreachable by construction: the
    /// image→VMCS map is a 40-entry table and every entry is a
    /// `VMCS_GUEST_*` encoding — there is no host-field id in the
    /// sreg wire space for a door write to reach.
    #[test]
    fn sregs_vmcs_table_is_guest_only() {
        let vmx = read_anchor(VMX_RS);
        let start = vmx
            .find("const SREG_VMCS_FIELDS: [u64; crate::vm::VCPU_SREG_IMAGE_LEN]")
            .expect("sreg field table");
        let end = vmx[start..].find("];").expect("table end") + start;
        let table = &vmx[start..end];
        assert_eq!(table.matches("VMCS_GUEST_").count(), 40);
        assert!(!table.contains("VMCS_HOST_"));
    }

    /// The carrier's new leg: a mid-run door write on a parked,
    /// previously-entered vCPU and the shifted-fault verdict.
    #[test]
    fn vmm_smoke_carries_mid_run_leg() {
        let smoke = read_anchor(SMOKE_RS);
        for needle in [
            "vcpu_sreg_write(vcpu_cptr, VCPU_SREG_DS_BASE, 0xc000)",
            "vcpu_sregs mid-run ds.base write 0x4000->0xc000",
            "post-kick run exit ",
            "mid-run ds.base write shifted next-entry fault gpa to 0xc000",
        ] {
            assert!(smoke.contains(needle), "vmm_smoke missing {needle}");
        }
    }

    /// Committed serial (KVM-Intel, nested-VMX): the ordered chain —
    /// W2's first-entry door block and the steered EPT@0x6000, the
    /// mid-run ds.base write, the kick band (KICK-consume runs leave
    /// the dirty bit untouched), the single-field resume apply at the
    /// post-kick vmresume, the shifted EPT@0xc000, verdict, teardown.
    #[test]
    fn exec_log_carries_live_write_chain_in_order() {
        let log = read_anchor(EXEC_LOG);
        let mut pos = 0usize;
        for needle in [
            "[vmm_smoke] vcpu_sregs ds.base=0x4000",
            "[HYP] vmcs guest sregs: 7 door fields applied (first-entry image)",
            "[HYP] VM-entry vmlaunch phys=",
            "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
            "[vmm_smoke] guest exit matrix observed (K-class)",
            "[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000",
            "[vmm_smoke] vcpu_sregs post ds.base=0x4000",
            "[vmm_smoke] vcpu_sregs mid-run ds.base write 0x4000->0xc000",
            "[vmm_smoke] kicked run reports KICK (class 16)",
            "[vmm_smoke] double vcpu_kick coalesced",
            "[vmm_smoke] latched kick reports KICK once",
            "[HYP] vmcs guest sregs: 1 door fields applied",
            "[HYP] VM-entry vmresume phys=",
            "[vmm_smoke] post-kick run exit EPT_VIOLATION p0=0xc000",
            "[vmm_smoke] mid-run ds.base write shifted next-entry fault gpa to 0xc000",
            "[TEARDOWN] vCPU 1 freed ever_entered=true",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The mid-run write's dirty bit rode through BOTH kick runs:
        // no door-apply marker exists between the write and the
        // post-kick entry's resume arm (a kick consumes at generic
        // entry — no backend dispatch, no apply, no sync).
        let write_at = log
            .find("mid-run ds.base write 0x4000->0xc000")
            .expect("mid-run write line");
        let apply_at = log
            .find("[HYP] vmcs guest sregs: 1 door fields applied")
            .expect("resume apply line");
        let between = &log[write_at..apply_at];
        assert!(!between.contains("door fields applied"));
        assert!(!between.contains("VM-entry"));
    }

    /// The runner carries the ordered chain, the fail-closed env
    /// probe, and the verbatim `carrier_cpu=` discipline; the run
    /// sidecar records it.
    #[test]
    fn runner_shape_and_run_sidecar() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "CHAIN_EXEC=(",
            "--run-root",
            "/dev/kvm",
            "nested-VMX",
            "w4-sregs-live-write.log",
            "Icelake-Server-v5,+invtsc,+vmx",
            "--cpu",
            "carrier_cpu=",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
        let run_sidecar = read_anchor(RUN_SIDECAR);
        for needle in [
            "carrier_cpu=Icelake-Server-v5,+invtsc,+vmx",
            "backend=QEMU-KVM nested-VMX",
            "nested=Y",
        ] {
            assert!(run_sidecar.contains(needle), "run sidecar missing {needle}");
        }
    }

    /// The lane doc names the verified-complete verdict and the
    /// parked-window shape honestly — no fabricated feature.
    #[test]
    fn lane_doc_names_verified_complete_and_parked_window() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "verified-complete",
            "SYS_VCPU_SREGS",
            "parked",
            "VcpuNotParked",
            "apply_sregs_to_vmcs",
            "0xc000",
            "KVM-Intel",
            "nested-VMX",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census 475 (474 + this lane's row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w4-vcpu-sregs-live-write |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w4_vcpu_sregs_live_write;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w4-vcpu-sregs-live-write", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w4-vcpu-sregs-live-write): +6 rows over this lane's head (rev + corr + merge re-aims) */ /* Re-aim (corr-w4-vcpu-sregs-live-write): +2 — rev + corr END rows over this lane's head */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_w4_vcpu_sregs_live_write::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
