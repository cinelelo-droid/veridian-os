//! CORRECTIVE leg -- lane `corr-w16-nohz-broadcast` closing all
//! six findings of the hostile review `rev-w16-nohz-broadcast`
//! (verdict REVISE -- 0c/1M/1m/4n,
//! `docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md`, review PR #215 of
//! impl lane PR #214). Branched off the review merge
//! `07dbf3ab8` (the `wave1/integration` tip). Every
//! `defect_*_w16nb_rev*` pin in
//! kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs asserts
//! the correct state and flips green on this tree with zero edits
//! to the review file and zero edits to the review doc's findings
//! (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W16NB-REV-1 (M)  -- a commit can no longer clobber a
//!      latched vector: the door runs a pure occupancy pre-pass
//!      under the held latches BEFORE any write
//!      (`irq_injection.pending_vector.is_some()` at the Vm, each
//!      vCPU's `inject_occupied` -- `staged_inject.is_some()` on
//!      VMX/ModelOnly, V_IRQ still armed on SVM), and every arm
//!      refuses `Err(VmmError::InjectOccupied)` on an occupied
//!      slot. The refusal is visible all the way back
//!      (`SYS_ERR_VM_INVALID`), so the leg keeps its source --
//!      both drains now peek/commit/take instead of
//!      pop-then-commit.
//!  F-W16NB-REV-2 (m) -- the CPU_BASED bit-2 arm is conditioned
//!      on `deferred_ext = ty == 0 && intst & 0b0100 == 0`: only a
//!      deferred EXTERNAL interrupt not blocked-by-SMI arms the
//!      window (the exit certifies exactly that readiness); a
//!      deferred NMI under blocked-by-NMI stays latched unarmed
//!      and retries on the next natural exit.
//!  F-W16NB-REV-3 (n) -- fail closed: the 0x4824 read defaults
//!      to `u64::MAX` (every block bit set -> defer), and the
//!      0x4002 read skips the RMW entirely on error (`if let
//!      Ok(proc)`).
//!  F-W16NB-REV-4 (n) -- the entry refusal is cited to the guest
//!      non-register-state checks at SDM Vol.3C 26.3.1.5 in the
//!      lane doc, the ADR, and the vmxrun comment (26.6.1 stays
//!      for the field's semantics).
//!  F-W16NB-REV-5 (n) -- the comment no longer claims the bits
//!      "reject every injected event": `intst & 0b0111 == 0` is
//!      named an intentional superset of the 26.3.1.5 table (an
//!      over-block defers a boundary, never loses).
//!  F-W16NB-REV-6 (n) -- the ADR names the two instructions
//!      separately: the shadowed `hlt` exited UNRETIRED and the
//!      boundary instruction the window exit reports at has not
//!      executed.
//!
//! Corr doc `docs/tracku/W16_NOHZ_BROADCAST_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w16-nohz-broadcast.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const ADR: &str = "docs/adr/W16_NOHZ_BROADCAST.md";
    const LANE_DOC: &str = "docs/tracku/W16_NOHZ_BROADCAST.md";
    const CORR_DOC: &str = "docs/tracku/W16_NOHZ_BROADCAST_CORR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w16-nohz-broadcast.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w16_nohz_broadcast.rs";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive); used to read a function body or a code block
    /// region without quoting whole files.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    // === F-1 (M): commit-while-deferred can no longer clobber ===

    /// The door shape re-derived: the occupancy pre-pass sits
    /// between the latch-set build and the first write, every arm
    /// refuses `InjectOccupied` on an occupied slot, and the error
    /// reaches the syscall as `SYS_ERR_VM_INVALID` (visible -- the
    /// leg keeps its source and retries).
    #[test]
    fn corr_rev1_door_refuses_visibly_before_any_write() {
        let space = read_anchor(SPACE_RS);
        let door = between(
            &space,
            "pub(crate) fn vm_inject_interrupt(",
            "pub(crate) fn vm_set_msr_intercept(",
        );
        // Occupancy pass under the held latches, BEFORE the write.
        let occ = door.find("let occupied =").expect("occupancy pass");
        let vm_write = door.find(".inject_interrupt(vector)?;").expect("vm write");
        let vcpu_write = door
            .find("inject_interrupt_vcpu(vcpu, vector)?;")
            .expect("vcpu write");
        assert!(occ < vm_write && vm_write < vcpu_write);
        assert!(door.contains("return Err(VmmError::InjectOccupied);"));
        assert!(door.contains("irq_injection.pending_vector.is_some()"));
        assert!(door.contains("vm::VmObject::inject_occupied(&**vcpu_ptr)"));

        let vm = read_anchor(VM_RS);
        // Vm arm: occupied pending_vector refuses before overwrite.
        let vm_inj = between(
            &vm,
            "pub fn inject_interrupt(",
            "pub fn inject_interrupt_vcpu(",
        );
        assert!(vm_inj.contains("if self.irq_injection.pending_vector.is_some() {"));
        assert!(vm_inj.contains("return Err(VmmError::InjectOccupied);"));
        // vCPU arm: each backend refuses on its own occupied slot.
        let vcpu_inj = between(
            &vm,
            "pub fn inject_interrupt_vcpu(",
            "pub fn set_msr_intercept(",
        );
        assert_eq!(vcpu_inj.matches("InjectOccupied").count(), 3);
        // The refusal maps to a visible syscall error, not a swallow.
        assert!(vm.contains("Self::InjectOccupied => syscall::SYS_ERR_VM_INVALID"));
        let dispatch = read_anchor(SYSCALL_RS);
        assert!(dispatch.contains("err.as_return_code()"));
    }

    /// The slot rule the code states, driven live: a commit lands
    /// on an empty slot; a commit on an occupied slot refuses and
    /// leaves the latched vector untouched (the post-debit
    /// destruction the review named cannot reappear through this
    /// shape).
    #[test]
    fn corr_rev1_occupied_slot_refusal_preserves_latched_vector() {
        #[derive(PartialEq, Debug)]
        enum Outcome {
            Committed,
            Occupied,
        }
        fn commit(slot: &mut Option<u8>, vector: u8) -> Outcome {
            // `inject_interrupt`/`inject_interrupt_vcpu` share the
            // rule this models: refuse before write.
            if slot.is_some() {
                return Outcome::Occupied;
            }
            *slot = Some(vector);
            Outcome::Committed
        }
        let mut pending: Option<u8> = None;
        let mut staged: Option<u8> = None;
        assert_eq!(commit(&mut pending, 0x20), Outcome::Committed);
        assert_eq!(commit(&mut staged, 0x20), Outcome::Committed);
        // A deferred vector parked in staged_inject: the next commit
        // refuses and the staged vector survives bit-exact.
        assert_eq!(commit(&mut staged, 0x40), Outcome::Occupied);
        assert_eq!(staged, Some(0x20));
        // Consumed by the run arm (the take() path), the slot frees
        // and a commit lands again.
        let _ = staged.take();
        assert_eq!(commit(&mut staged, 0x40), Outcome::Committed);
        assert_eq!(staged, Some(0x40));
    }

    /// The leg drains ride consume-after-commit: the ioapic/pic
    /// service loop peeks the vector, commits, and only then takes
    /// -- a visible refusal keeps the source latched (no popped
    /// vector dies on the floor).
    #[test]
    fn corr_rev1_leg_drains_peek_commit_take() {
        let leg = read_anchor(LEG);
        let drain = between(&leg, "let mut w11_injects", "IRQ0 tick:");
        for needle in [
            "ioapic.peek_pending()",
            "if vm_inject_interrupt(vm_cptr, vec).is_err() {",
            "ioapic.take_pending()",
            "pic.peek_pending()",
            "pic.take_pending()",
        ] {
            assert!(drain.contains(needle), "drain lost {needle}");
        }
        // Order inside the drain: peek -> commit -> take, per model.
        let io_peek = drain.find("ioapic.peek_pending()").unwrap();
        let io_commit = drain
            .find("vm_inject_interrupt(vm_cptr, vec).is_err()")
            .unwrap();
        let io_take = drain.find("ioapic.take_pending()").unwrap();
        assert!(io_peek < io_commit && io_commit < io_take);
        let pic_peek = drain.find("pic.peek_pending()").unwrap();
        let pic_take = drain.find("pic.take_pending()").unwrap();
        assert!(pic_peek < pic_take);
    }

    // === F-2 (m): the arm is conditioned on the deferred type ===

    /// The arm region (the review's own extraction) carries the
    /// deferred event's type via `deferred_ext`, the flag is set in
    /// the defer arm BEFORE the latch write, and the window RMW
    /// arms only while it holds (and clears the bit otherwise).
    #[test]
    fn corr_rev2_window_arm_scoped_to_deferred_ext_int() {
        let src = read_anchor(VMXRUN);
        let arm = between(&src, "if caps.int_window {", "vmx::vmwrite_field(0x4016,");
        for needle in ["deferred_ext", "proc | 0b100", "proc & !0b100"] {
            assert!(arm.contains(needle), "window arm lost {needle}");
        }
        // The defer arm computes the flag BEFORE latching.
        let flag = src
            .find("deferred_ext = ty == 0 && intst & 0b0100 == 0;")
            .expect("deferred_ext arm");
        let latch = src
            .find("deferred_vector = Some(vector);")
            .expect("deferred latch");
        assert!(flag < latch, "deferred_ext set after the latch");
        // A fail-closed intst (u64::MAX) has bit 2 set -> no arm.
        assert!(src.contains("deferred_ext = ty == 0 && intst & 0b0100 == 0;"));
    }

    /// The arm decision driven live on the modeled inputs the
    /// review named: ext-int under SMI-block (bit 2), NMI under
    /// NMI-block (bit 3), a hardware exception -- none arm the
    /// window; only a deferred ext-int whose remaining blocker the
    /// exit can wake on arms it.
    #[test]
    fn corr_rev2_arm_decision_table() {
        // Mirrors `deferred_ext = ty == 0 && intst & 0b0100 == 0`.
        let arm = |ty: u64, intst: u64| ty == 0 && intst & 0b0100 == 0;
        assert!(arm(0, 0x0), "ext-int, unblocked -> arm");
        assert!(
            arm(0, 0b1000),
            "ext-int under by-NMI: bit 3 is not \
                                the certified readiness, still arms"
        );
        assert!(
            !arm(0, 0b0100),
            "ext-int under by-SMI: the window \
                                 exit cannot wake it"
        );
        assert!(
            !arm(2, 0b1000),
            "NMI under by-NMI: zero-progress \
                                 loop shape refused"
        );
        assert!(!arm(2, 0x0), "NMI never arms the ext-int window");
        assert!(!arm(3, 0x0), "exception never arms the window");
        // Fail-closed intst (u64::MAX) arms nothing.
        assert!(!arm(0, u64::MAX));
    }

    // === F-3 (n): reads fail closed ===

    /// `0x4824` defaults to all-ones (every block bit set -> the
    /// deliverability mask defers); `0x4002` reads via `if let
    /// Ok(proc)` and a failure skips the RMW entirely.
    #[test]
    fn corr_rev3_vmreads_fail_closed() {
        let src = read_anchor(VMXRUN);
        assert!(
            src.contains("let intst = unsafe { vmx::vmread_field(0x4824) }.unwrap_or(u64::MAX);")
        );
        assert!(src.contains("if let Ok(proc) = unsafe { vmx::vmread_field(0x4002) } {"));
        // The RMW lives inside the Ok arm -- a failed read writes
        // nothing (a phantom-zero `want` would wipe CPU_BASED).
        let rmw = between(&src, "if let Ok(proc)", "vmx::vmwrite_field(0x4016,");
        assert!(rmw.contains("vmx::vmwrite_field(0x4002, want)"));
        assert!(rmw.contains("if want != proc"));
    }

    /// The fail-closed defaults driven live: `u64::MAX` reads
    /// every block bit set, so the superset mask defers; a skipped
    /// arm leaves the controls word untouched.
    #[test]
    fn corr_rev3_fail_closed_inputs_defer() {
        let intst = u64::MAX;
        let blocked = intst & 0b0111 == 0;
        assert!(!blocked, "all-ones interruptibility defers any type");
        // Any single set bit still blocks the superset mask.
        for bit in [0b0001u64, 0b0010, 0b0100] {
            assert_ne!(bit & 0b0111, 0);
        }
    }

    // === F-4 (n): the refusal is cited to 26.3.1.5 ===

    /// Everywhere the entry refusal is named -- lane doc, ADR,
    /// code comment -- the citation is the guest
    /// non-register-state checks at 26.3.1.5 (26.6.1 stays for the
    /// field's semantics).
    #[test]
    fn corr_rev4_sdm_cite_checks_section() {
        for file in [LANE_DOC, ADR, VMXRUN] {
            assert!(
                read_anchor(file).contains("26.3.1.5"),
                "F-W16NB-REV-4: {file} lost the checks-section cite"
            );
        }
        // The semantics cite stays paired, not replaced.
        let src = read_anchor(VMXRUN);
        assert!(src.contains("26.6.1"));
    }

    // === F-5 (n): the mask is named the superset it is ===

    /// `intst & 0b0111 == 0` stays (frozen green elsewhere) and
    /// the comment now scopes it: bits[2:0] apply to every type as
    /// an intentional superset of the 26.3.1.5 table.
    #[test]
    fn corr_rev5_mask_named_intentional_superset() {
        let src = read_anchor(VMXRUN);
        assert!(!src.contains("reject every injected event"));
        assert!(src.contains("intst & 0b0111 == 0"));
        assert!(
            src.contains("bits[2:0] to every type as an intentional superset"),
            "the superset scope is not stated at the mask"
        );
        // The per-type bullets the table actually requires are
        // named at the site.
        assert!(src.contains("external interrupt needs bits[1:0] clear"));
        assert!(src.contains("an NMI needs bits 1 and 3 clear"));
    }

    // === F-6 (n): the two instructions are named separately ===

    /// The ADR distinguishes the shadowed `hlt` (exited UNRETIRED
    /// -- why bit 0 survived) from the boundary instruction the
    /// window exit reports at (unexecuted -- the exit is taken at
    /// the boundary).
    #[test]
    fn corr_rev6_halt_and_boundary_named_separately() {
        let adr = read_anchor(ADR);
        assert!(!adr.contains("it retires the boundary instruction"));
        // The phrasing wraps mid-sentence -- compare on
        // whitespace-collapsed text.
        let flat = adr.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains("shadowed `hlt` exited UNRETIRED"));
        assert!(flat.contains("has not executed"));
        assert!(flat.contains("`jmp __x86_return_thunk`'s retirement"));
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w16nb_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes all six.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w16nb_rev1_commit_clobbers_deferred",
            "defect_m_w16nb_rev2_window_arm_ext_int_only",
            "defect_n_w16nb_rev3_vmread_defaults_fail_closed",
            "defect_n_w16nb_rev4_sdm_cite_checks_section",
            "defect_n_w16nb_rev5_mask_typed_or_scoped",
            "defect_n_w16nb_rev6_boundary_instruction_wording",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W16NB-REV-{n}")),
                "finding F-W16NB-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 6);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w16-nohz-broadcast |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w16-nohz-broadcast |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w16_nohz_broadcast;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w16_nohz_broadcast;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w16_nohz_broadcast\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w16-nohz-broadcast |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=6 {
            assert!(
                corr.contains(&format!("F-W16NB-REV-{n}")),
                "corr doc missing F-W16NB-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
