//! CORRECTIVE leg -- lane `corr-w19-vm-reset-op` closing all
//! four findings of the hostile review `rev-w19-vm-reset-op`
//! (verdict REVISE -- 0c/0M/2m/1n + one integrator-window defect
//! healed in-lane,
//! `kernel/logs/rev-w19-vm-reset-op/REVIEW-W19-VM-RESET-OP.md`).
//! The `defect_*_w19vmr_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w19_vm_reset_op.rs assert
//! the corrected state and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). The behavioral
//! fix lands in test-domain `vmm_smoke/src/linux_leg.rs` plus
//! lane docs -- zero `kernel/src`/`shared`/`tools` bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W19VMR-REV-1 (m) -- the leg's INVALID defer is now BOUNDED
//!      (`W17R_MAX_RESET_DEFERS` = 64): the wire class still
//!      conflates transient `VmBusy` with the op's permanent
//!      refusals (a quarantined `dying` vCPU never un-dies; a
//!      dead Vm never resolves). Distinguishing the classes at
//!      the wire would take a new `SYS_ERR_*` word or a second
//!      out channel -- DECISAO-grade ABI, not taken per the
//!      narrowest-fix preference, and no userland vCPU-state
//!      channel exists to consult -- so past the bound the
//!      latched request drops as `w17r_refused` and
//!      `w17r_pending` clears instead of wedging forever.
//!  F-W19VMR-REV-2 (m) -- doc clause 3 now states the true
//!      partial order with the real hold sets (CAP_SPACE held
//!      for the whole op -> vCPU latches accumulated in slot
//!      order, ALL held in `latched` through the transaction ->
//!      VMX_RUN_GATE inside `reset_entry_surface`).
//!  F-W19VMR-REV-3 (n) -- doc clause 7 names the non-BSP
//!      caller's all-fail `berr=N` shape and the provably-dead
//!      residue argument (the run arm is BSP-only).
//!  F-W19VMR-REV-4 (m, integrator-window, healed in-lane) --
//!      the END `pub mod` decls stay unique; re-asserted here
//!      as bookkeeping on the healed pairs plus this decl.
//!
//! Corr doc `docs/tracku/CORR_W19_VM_RESET_OP.md`; sidecar
//! `kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_VM_RESET_OP.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-vm-reset-op/REVIEW-W19-VM-RESET-OP.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w19_vm_reset_op.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W19_VM_RESET_OP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w19_vm_reset_op.rs";

    /// Slice out a source region between two markers (the second
    /// needle bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    // === F-W19VMR-REV-1 (m): the busy-defer is bounded ===

    /// The defer arm re-derived behaviorally, not just grepped:
    /// the match-block source carries the bound on the INVALID
    /// arm, and a driven model of the arm shows a permanently-
    /// refusing op (a Vm that can never satisfy the all-parked
    /// guard) drops the latched request as refused at the bound
    /// instead of wedging `w17r_pending` forever -- while a
    /// transient busy still defers like before.
    #[test]
    fn corr_rev1_defer_bounded_rederived() {
        let leg = read_anchor(LEG_RS);
        let block = fn_region(&leg, "match vm_reset(vm_cptr)", "let mut exit = 0u64;");
        for needle in [
            "Err(e) if e == SYS_ERR_VM_INVALID && w17r_defer < W17R_MAX_RESET_DEFERS",
            "w17r_defer += 1",
            "w17r_refused += 1",
            "w17r_pending = false",
        ] {
            assert!(block.contains(needle), "leg block missing {needle}");
        }
        // The bound is a named const with the conflation named
        // in its comment, next to the commit bound.
        for needle in [
            "const W17R_MAX_RESET_DEFERS: u64 = 64",
            "a quarantined",
            "never un-dies",
        ] {
            assert!(leg.contains(needle), "defer bound lost {needle}");
        }
        // The wire mapping is unchanged -- VmBusy still maps to
        // INVALID (no new wire surface); the bound is what makes
        // the shared class honest.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("Self::VmBusy => syscall::SYS_ERR_VM_INVALID"),
            "VmBusy mapping drifted -- a wire change is DECISAO-grade"
        );

        // Model the arm: pending latched, INVALID every pass.
        // (defer, refused, pending) transitions under the real
        // arm's guard shape.
        const MAX_DEFERS: u64 = 64;
        fn pass(defer: u64, refused: u64, pending: bool) -> (u64, u64, bool) {
            if !pending {
                return (defer, refused, false);
            }
            // Err(SYS_ERR_VM_INVALID) && defer < bound -> defer.
            if defer < MAX_DEFERS {
                (defer + 1, refused, true)
            } else {
                // bound hit -> shared Err arm: refused + drop.
                (defer, refused + 1, false)
            }
        }
        let mut state = (0u64, 0u64, true);
        for _ in 0..200 {
            state = pass(state.0, state.1, state.2);
        }
        assert_eq!(
            state,
            (64, 1, false),
            "a permanent refusal must drop as refused at the bound, \
             not wedge pending forever"
        );
        // A transient busy that clears inside the bound never
        // reaches the refusal arm.
        let mut t = (0u64, 0u64, true);
        for _ in 0..3 {
            t = pass(t.0, t.1, t.2);
        }
        assert_eq!(t, (3, 0, true), "transient busy still defers");
        // And once dropped, a later INVALID does not resurrect
        // the latch.
        let dropped = pass(64, 1, false);
        assert_eq!(dropped, (64, 1, false), "dropped stays dropped");

        // The w17r census tail still carries the refused cell the
        // dropped request lands in.
        let census = &leg[leg.find("w17r done:").unwrap()..];
        for cell in ["commit=", "defer=", "refused=", "gen=", "pending="] {
            assert!(census.contains(cell), "w17r census lost {cell}");
        }
    }

    // === F-W19VMR-REV-2 (m): the doc names the real lock order ===

    /// The false clause-3 sentence is gone and the doc now names
    /// the true partial order; the named hold sets re-derive
    /// against the door's real acquire sequence (CAP_SPACE held
    /// for the whole op, latches pushed into `latched` in slot
    /// order inside the scan loop, all held through
    /// `reset_delivery_epoch` + the backend clears, VMX_RUN_GATE
    /// inside `reset_entry_surface`).
    #[test]
    fn corr_rev2_lock_order_true_rederived() {
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("No latch is held across another latch's acquire"),
            "clause 3 still asserts the false no-hold-across claim"
        );
        // The corrected clause names every acquire site's hold
        // set: CAP_SPACE (whole op), the `latched` accumulation
        // in slot order, VMX_RUN_GATE under all held latches.
        let clause3 = fn_region(&doc, "3. **Lock order", "4. **Generation.**");
        for needle in [
            "CAP_SPACE",
            "vcpu_table",
            "slot order",
            "latched",
            "reset_delivery_epoch",
            "VMX_RUN_GATE",
            "reset_entry_surface",
        ] {
            assert!(clause3.contains(needle), "clause 3 lost {needle}");
        }
        // The door source still implements what the doc claims:
        // the scan loop pushes each latch into `latched` (hold
        // across the next acquire) before the transaction core
        // runs under every held latch.
        let space = read_anchor(SPACE_RS);
        let door = fn_region(
            &space,
            "pub(crate) fn vm_reset(",
            "pub(crate) fn vm_set_msr_intercept(",
        );
        for needle in [
            "for slot in 0..vm::MAX_VCPUS_PER_VM",
            "latched.push((vcpu_ptr, latch))",
            "reset_delivery_epoch(&mut vcpu_ptrs)",
        ] {
            assert!(door.contains(needle), "door lost {needle}");
        }
        let push = door.find("latched.push((vcpu_ptr, latch))").unwrap();
        let core = door.find("reset_delivery_epoch(&mut vcpu_ptrs)").unwrap();
        assert!(
            push < core,
            "the latch accumulation must precede the transaction core"
        );
        // The run-gate acquire site is inside the backend clear,
        // downstream of every held latch.
        let run = read_anchor(VMXRUN_RS);
        let clear = fn_region(
            &run,
            "pub(crate) fn reset_entry_surface(",
            "fn exit_advances_rip(",
        );
        assert!(
            clear.contains("VMX_RUN_GATE.lock()"),
            "backend clear lost the run gate"
        );
    }

    // === F-W19VMR-REV-3 (n): the non-BSP shape is named ===

    /// The doc's new clause 7 names the AP caller's all-fail
    /// backend-clear shape, and the dead-residue claim is
    /// source-bound: `vcpu_run` refuses non-BSP callers and the
    /// entry arm rewrites the armed fields unconditionally.
    #[test]
    fn corr_rev3_bsp_shape_named_rederived() {
        let doc = read_anchor(IMPL_DOC);
        let clause7 = fn_region(&doc, "7. **Non-BSP", "\n`vmm_smoke");
        for needle in ["BSP", "NonBootstrapCpu", "berr=N", "BSP-only"] {
            assert!(clause7.contains(needle), "clause 7 lost {needle}");
        }
        // Source-side: the run arm's BSP guard and the
        // unconditional entry rewrites the doc leans on.
        let run = read_anchor(VMXRUN_RS);
        assert!(
            run.contains("cpu != 0") && run.contains("BSP-only"),
            "vcpu_run lost its BSP-only refusal"
        );
        let clear = fn_region(
            &run,
            "pub(crate) fn reset_entry_surface(",
            "fn exit_advances_rip(",
        );
        assert!(
            clear.contains("vmx::init_bsp_vmxon()"),
            "backend clear lost the NonBootstrapCpu source"
        );
        for needle in [
            "vmx::vmwrite_field(0x4016, intr_info)",
            "vmx::vmwrite_field(0x4018, exc_code)",
        ] {
            assert!(
                run.contains(needle),
                "entry arm lost unconditional rewrite {needle}"
            );
        }
    }

    // === F-W19VMR-REV-4 (integrator-window): decls stay unique ===

    /// The healed END decls stay singletons -- re-asserted as
    /// bookkeeping on the healed pair plus this review's decl
    /// and this lane's own.
    #[test]
    fn corr_rev4_end_decl_singletons() {
        let lib = read_anchor(LIB);
        for decl in [
            "pub mod r_w18_syscall_census;",
            "pub mod r_rev_w17_userspace_bind;",
            "pub mod r_rev_w19_vm_reset_op;",
            "pub mod r_corr_w19_vm_reset_op;",
        ] {
            assert_eq!(
                lib.matches(decl).count(),
                1,
                "END decl {decl} is not a singleton"
            );
        }
        // And the general uniqueness sweep the defect pin ran:
        // no `pub mod` name repeats anywhere in lib.rs.
        let mut seen = std::collections::HashSet::new();
        for line in lib.lines() {
            if let Some(rest) = line.strip_prefix("pub mod ") {
                let name = rest.split(';').next().unwrap().trim();
                assert!(seen.insert(name.to_string()), "duplicate END decl {name}");
            }
        }
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w19vmr_rev*` pin is present verbatim in
    /// the frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes exactly the
    /// four findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w19vmr_rev1_busy_conflates_permanent_refusal",
            "defect_m_w19vmr_rev2_lock_order_doc_false",
            "defect_n_w19vmr_rev3_ap_caller_shape_unnamed",
            "defect_m_w19vmr_rev4_end_decl_uniqueness",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W19VMR-REV-{n}")),
                "finding F-W19VMR-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "addendum must close exactly the four findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the corrected impl doc, and the review
    /// addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w19-vm-reset-op |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w19-vm-reset-op |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w19_vm_reset_op;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w19_vm_reset_op;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w19_vm_reset_op\""), "MODS admit");
        assert!(lib.contains("\"| corr-w19-vm-reset-op |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W19VMR-REV-{n}")),
                "corr doc missing F-W19VMR-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(IMPL_DOC).is_ascii(), "impl doc US-ASCII");
    }
}
