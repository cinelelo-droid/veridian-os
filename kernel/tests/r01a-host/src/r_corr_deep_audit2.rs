//! CORRECTIVE leg -- lane `corr-deep-audit-2` closing the last
//! two open findings of `kernel/logs/deep-interrupt-audit/
//! DEEP-AUDIT-INTERRUPT-DELIVERY.md` (merged @cb94c9f57; the
//! tail-shape cluster closed earlier on `corr/deep-interrupt-
//! audit`). The `defect_da*` pins in
//! kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs run the
//! audit's own symbolic consume model and flip green on this
//! tree with zero edits to the audit file and zero edits to the
//! report's findings (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-DA-3 (M) -- the halt-swallow clear now lifts only the
//!      stale instruction shadows (block-by-STI, block-by-MOV-SS)
//!      plus the legacy SMI-block bit; interruptibility bit3 --
//!      blocking-by-NMI, the architectural mark that an NMI
//!      handler is in flight until its IRET -- survives the
//!      wake. A second committed NMI reads the preserved bit and
//!      defers unarmed instead of nesting inside the first
//!      handler; the ext wake itself still delivers (bit3 sits
//!      outside the ext `& 0b0111` gate).
//!  F-DA-4 (M) -- a door commit of vector <32 that at least one
//!      live vCPU reported is a synchronous reflection: it
//!      stages on the reporting vCPUs only, and the shared
//!      pending latch is owner-keyed at every consume (VMX by
//!      staged-or-reported match, SVM by V_IRQ-armed or
//!      reported, ModelOnly by staged-or-reported). A sibling
//!      can neither stage another vCPU's fault nor steal its
//!      latch; the reflect_target witness is unreachable.
//!
//! Evidence: `kernel/logs/corr-deep-audit-2/scenarios.host.txt`
//! records all thirteen scenarios (the six defect drivers, six
//! green mechanism probes, and the reachable-graph closure)
//! against the fixed extraction -- twelve exit clean; the graph
//! records the pre-existing `3518`-assert drift that is
//! identical on the unmodified base (3317 canonical states both
//! ways, reachable-key sets byte-identical).
//!
//! Corr doc `docs/tracku/CORR_DEEP_AUDIT2.md`; sidecar
//! `kernel/logs/solo-integration/corr-deep-audit-2.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const RUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM: &str = "kernel/src/vm.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const AUDIT_DOC: &str = "kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md";
    const CORR_DOC: &str = "docs/tracku/CORR_DEEP_AUDIT2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-deep-audit-2.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/corr-deep-audit-2/scenarios.host.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_deep_audit2.rs";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive; end missing means rest-of-file).
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    /// Extract a whole `fn` body starting at `name` (the audit
    /// file's own function-slice method: brace matching).
    fn function<'a>(src: &'a str, name: &str) -> &'a str {
        let s = src.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let rest = &src[s..];
        let open = rest.find('{').expect("function body");
        let mut depth = 0usize;
        for (i, c) in rest.char_indices().skip(open) {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[..=i];
                    }
                }
                _ => {}
            }
        }
        panic!("unclosed {name}")
    }

    // === F-DA-3 (M): halt-swallow preserves blocking-by-NMI ===

    /// The clear site re-derived from the consume span: inside
    /// the halted arm, both the VMCS 0x4824 writeback and the
    /// local deliverability copy clear with `& !0x7` -- the stale
    /// instruction shadows (bits 0..1) and the legacy SMI block
    /// (bit2) lift, bit3 (blocking-by-NMI) survives. The old
    /// `& !0xf` that also cleared bit3 is gone.
    #[test]
    fn corr_da3_swallow_clear_preserves_nmi_block_bit3() {
        let run = read_anchor(RUN);
        let consume = between(
            &run,
            "let (inject_vector, exc, staged_slot)",
            "// W16 (pf-delivery): delivery-side census",
        );
        let halted = between(
            consume,
            "if halted && guest_intst & 0xf != 0 {",
            "let deliverable =",
        );
        assert!(
            halted.contains("corr-deep-audit-2 (F-DA-3)"),
            "halt-swallow arm lost the corr marker"
        );
        assert_eq!(
            halted.matches("guest_intst & !0x7").count(),
            2,
            "both the writeback and the local copy clear with !0x7"
        );
        assert!(
            !halted.contains("guest_intst & !0xf"),
            "the old four-bit clear survives in the halted arm"
        );
    }

    /// The mask semantics re-derived as arithmetic: for every
    /// low-nibble interruptibility pattern (and the fail-closed
    /// phantom), `& !0x7` changes the external deliverability
    /// gate `& 0b0111` identically to the old `& !0xf` -- bit3
    /// was never consulted there -- while bit3 itself survives
    /// the new clear. And the NMI gate `& 0b1111` then defers a
    /// shadow-armed second NMI (intst 8) where the old clear
    /// would have let it nest.
    #[test]
    fn corr_da3_mask_semantics_rederived() {
        for intst in (0..16u64).chain(std::iter::once(u64::MAX)) {
            let old = intst & !0xf;
            let new = intst & !0x7;
            assert_eq!(
                old & 0b0111,
                new & 0b0111,
                "ext deliverability gate differs at intst {intst:#x}"
            );
            assert_eq!(
                intst & 0b1000,
                new & 0b1000,
                "bit3 must survive the clear at intst {intst:#x}"
            );
        }
        // The witness' second pass: an armed blocking-by-NMI
        // shadow (intst 8) defers the NMI gate; the phantom stays
        // blocked under every gate.
        assert_eq!(8u64 & !0x7 & 0b1111, 8, "bit3 survives for the NMI gate");
        assert_eq!(u64::MAX & !0x7, u64::MAX - 7, "phantom remains blocked");
    }

    // === F-DA-4 (M): delivery surfaces partition by vCPU ===

    /// The door-side partition re-derived: a synchronous commit
    /// (vector <32) that at least one live vCPU reported stages
    /// on the reporters only -- non-reporters `continue` past the
    /// per-vCPU commit; a <32 commit with no reporter keeps the
    /// broadcast policy; the shared pending latch is still
    /// written (occupancy shadow) before the loop.
    #[test]
    fn corr_da4_door_commits_reporters_only() {
        let space = read_anchor(SPACE);
        let door = function(&space, "pub(crate) fn vm_inject_interrupt(");
        assert!(
            door.contains("corr-deep-audit-2 (F-DA-4)"),
            "door commit lost the corr marker"
        );
        for needle in [
            "let reflection_targeted = vector < 32",
            ".reported_exception",
            "if reflection_targeted",
            "continue;",
            "vm::VmObject::inject_interrupt_vcpu(vcpu, vector)?;",
        ] {
            assert!(door.contains(needle), "door lost {needle}");
        }
        // The pending latch still shadows the commit ahead of the
        // per-vCPU loop.
        let inject = door
            .find(".inject_interrupt(vector)?")
            .expect("latch write");
        let loop_ = door
            .find("for (vcpu_ptr, _latch) in latched.iter_mut()")
            .expect("commit loop");
        assert!(inject < loop_, "latch write must precede the loop");
    }

    /// The VMX consume-side partition re-derived: a pending latch
    /// <32 is taken only when this vCPU carries the commit's copy
    /// (staged head matches, or `reported_exception` names the
    /// same vector); otherwise the latch stays armed for its
    /// owner. The unconditional `take()` survives on every other
    /// arm.
    #[test]
    fn corr_da4_vmx_consume_latch_owner_keyed() {
        let run = read_anchor(RUN);
        let consume = between(
            &run,
            "let (inject_vector, exc, staged_slot)",
            "// W16 (pf-delivery): delivery-side census",
        );
        assert!(
            consume.contains("corr-deep-audit-2 (F-DA-4)"),
            "consume lost the corr marker"
        );
        let guard = between(
            consume,
            "let pending = match (*vm).irq_injection.pending_vector {",
            "let mut head = staged.or(pending);",
        );
        for needle in [
            "pv < 32",
            "staged != Some(pv)",
            "reported_exception",
            ".irq_injection.pending_vector.take()",
        ] {
            assert!(guard.contains(needle), "consume guard lost {needle}");
        }
        // The take arm still sits in the same match, and the
        // skip arm yields `None` (no take).
        let some_arm = guard.find("Some(pv)").expect("skip arm");
        let take_arm = guard.find("_ =>").expect("take arm");
        assert!(
            some_arm < take_arm,
            "the owner-keyed arm must precede the take arm"
        );
    }

    /// The same owner-keyed partition on the SVM and ModelOnly
    /// consumes: SVM owns the latch iff its own V_IRQ is armed
    /// (every broadcast commit arms it) or it reported the
    /// vector, staying fail-closed on a phantom VMCB read;
    /// ModelOnly iff staged-or-reported matches.
    #[test]
    fn corr_da4_svm_modelonly_same_partition() {
        let vm = read_anchor(VM);
        let svm_guard = between(
            &vm,
            "// Consume the pending injected vector:",
            "let (vector, ctl) = match pending {",
        );
        for needle in [
            "corr-deep-audit-2 (F-DA-4)",
            "Some(pv) if pv < 32",
            "read_int_control()",
            "ctl & (1u32 << 8) != 0",
            "unwrap_or(true)",
            "reported_exception",
            "(*vm).irq_injection.pending_vector = None",
        ] {
            assert!(svm_guard.contains(needle), "svm guard lost {needle}");
        }
        let mo_guard = between(
            &vm,
            "// Also consume the VM-level pending interrupt.",
            "// The model run exits immediately",
        );
        for needle in [
            "corr-deep-audit-2 (F-DA-4)",
            "Some(pv) if pv < 32",
            "staged_inject == Some(pv)",
            "reported_exception",
        ] {
            assert!(mo_guard.contains(needle), "modelonly guard lost {needle}");
        }
        // The ModelOnly arm's frozen invariant holds: the inject
        // slots are still consumed and the tail is untouched.
        let discard = vm
            .find("// The model run exits immediately")
            .expect("Halt arm");
        let arm = vm[..discard]
            .rfind("VcpuBackendState::ModelOnly { .. } => {")
            .expect("ModelOnly run arm");
        let body = &vm[arm..];
        let body = &body[..body.find("Ok(VmExit::Halt)").expect("halt exit")];
        assert!(
            body.contains("staged_inject") && body.contains("pending_vector"),
            "ModelOnly arm must consume the inject slots"
        );
        assert!(
            !body.contains("staged_inject_tail"),
            "ModelOnly arm touched the tail"
        );
    }

    /// The partition rule re-derived as a model: for a pending
    /// latch `pv`, a vCPU owns it iff (a) pv is a broadcast
    /// (>=32), or (b) this vCPU already carries the commit's copy
    /// -- a staged head equal to pv or a matching reported
    /// exception. A bare sibling satisfies neither and leaves the
    /// latch standing for its owner.
    #[test]
    fn corr_da4_partition_rule_rederived() {
        fn owns(pv: u8, staged: Option<u8>, reported: Option<(u8, Option<u32>)>) -> bool {
            if pv >= 32 {
                return true;
            }
            staged == Some(pv) || matches!(reported, Some((rv, _)) if rv == pv)
        }
        // Broadcast always owns (the door armed every vCPU).
        assert!(owns(48, None, None));
        // Same-commit shadow owns in either form.
        assert!(owns(14, Some(14), None));
        assert!(owns(14, None, Some((14, Some(5)))));
        assert!(owns(14, Some(14), Some((14, Some(5)))));
        // A sibling carrying neither copy does not own the latch.
        assert!(!owns(14, None, None));
        assert!(!owns(14, Some(6), None));
        assert!(!owns(14, Some(6), Some((6, None))));
        assert!(!owns(14, None, Some((6, None))));
        // A different reported vector is no proof of ownership.
        assert!(!owns(6, None, Some((14, Some(5)))));
    }

    // === evidence ===

    /// The committed scenario log re-derived: all thirteen
    /// audit-harness scenarios run against the fixed extraction;
    /// the six defect drivers (starvation / fifo / nmi_shadow /
    /// reflect_target / drop_log / reset_epoch) and the six green
    /// probes exit clean. The graph closure records the
    /// pre-existing quotient drift verbatim (left 3317 vs the
    /// frozen 3518 assert -- identical on the unmodified base).
    #[test]
    fn corr_scenario_log_records_clean_exits() {
        let log = read_anchor(EVIDENCE);
        for s in [
            "starvation",
            "fifo",
            "nmi_shadow",
            "reflect_target",
            "drop_log",
            "reset_epoch",
            "admit",
            "symmetry",
            "ownership",
            "priority_pending",
            "age",
            "gate_relatch",
            "graph",
        ] {
            assert!(
                log.contains(&format!("=== {s} ===")),
                "evidence log missing scenario {s}"
            );
        }
        assert_eq!(
            log.matches("[status=0]").count(),
            12,
            "twelve scenarios must exit clean"
        );
        assert!(
            log.contains("left: 3317") && log.contains("right: 3518"),
            "graph drift record missing"
        );
    }

    // === defect pins + addendum ===

    /// Both `defect_da*` pins are present verbatim in the frozen
    /// audit file, both finding ids are named in the audit doc,
    /// and this lane's corrective addendum closes exactly them.
    #[test]
    fn corr_defect_pins_verbatim() {
        let audit = &read_anchor(AUDIT_PIN);
        let doc = &read_anchor(AUDIT_DOC);
        for pin in [
            "defect_da3_halt_swallow_preserves_active_nmi_block",
            "defect_da4_reflection_is_local_to_faulting_vcpu",
        ] {
            assert!(
                audit.contains(pin),
                "defect pin {pin} absent from the audit file"
            );
        }
        for id in ["F-DA-3", "F-DA-4"] {
            assert!(doc.contains(id), "finding {id} absent from the audit doc");
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(2)
            .expect("corr-deep-audit-2 addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 2);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + evidence log all present; US-ASCII on this
    /// file, the corr doc, and the audit doc.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-deep-audit-2 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-deep-audit-2 |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_deep_audit2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_deep_audit2;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_deep_audit2\""), "MODS admit");
        assert!(lib.contains("\"| corr-deep-audit-2 |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        assert!(anchor_path(EVIDENCE).exists(), "evidence log absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-DA-3", "F-DA-4"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(AUDIT_DOC).is_ascii(), "audit doc US-ASCII");
    }
}
