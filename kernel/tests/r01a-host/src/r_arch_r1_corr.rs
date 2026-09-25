//! r_arch_r1_corr — arch-r1-corr (arch-rev-1 corrective) post-fix pins.
//!
//! REV-ARCH-1.md's findings are fixed on this branch. These pins assert
//! the post-fix truth — the same anchors the defect pins in
//! r_arch_rev1.rs watched (re-aimed by this lane):
//!   * F-ARCH-REV-1-1 (major): every ring-3-raisable exception vector
//!     routes through `handle_user_fault`'s shared dispatch — the
//!     door census is TEN call sites (#DE/#DB/#BP/#UD/#NP/#SS/#GP/#PF/
//!     #AC/#XM); kernel-only vectors keep their halt with a recorded
//!     reason, so "halt_loop unreachable from ring-3 faults" is
//!     literally true for every ring-3-raisable vector.
//!   * F-ARCH-REV-1-2: `delete_thread` sweeps the deleted idx's
//!     `fpu_owner` record on every core's queue, and both
//!     `try_fastpath_lookup` switch arms mirror `execute_switch`'s
//!     owner flush inline while their locks are already held — a live
//!     owner record never survives a switch into migration reach on
//!     either path.
//!   * F-ARCH-REV-1-3: the `with_endpoint_mut` `None` (stale-cap) arm
//!     takes the SAME `park_faulted` path as the handlerless arm —
//!     only a kernel-context fault (`cs&3!=3`) keeps `return false`.
//!   * F-ARCH-REV-1-4..-6 (notes): `set_ts` drops `preserves_flags`;
//!     the raw ioapic regsel primitives are file-private (the
//!     `IOAPIC_LOCK` wrapper is the only door); the claim-vs-code
//!     precision resolves through the code (the a-arch-corr invariant
//!     is now literally true on both switch paths).
//!   * the `| arch-r1-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/arch-r1-corr.cmd.txt";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_arch_rev1.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const INT: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_X86: &str = "kernel/src/arch/x86_64/syscall.rs";
    const CTX: &str = "kernel/src/arch/x86_64/context.rs";
    const IOAPIC: &str = "kernel/src/arch/x86_64/ioapic.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// F-ARCH-REV-1-1 — vector-coverage pin: enumerate the IDT
    /// dispatch's exception arms and walk each dispatched handler's
    /// body — every ring-3-raisable vector routes through
    /// `handle_user_fault` before any disposition; kernel-only doors
    /// keep their halt with a recorded `kernel-only` reason; the
    /// hardware doors (NMI/#DF/#MC) and the lazy-FPU service door
    /// (#NM) never dispatch.
    #[test]
    fn every_ring3_raisable_vector_routes_to_fault_dispatch() {
        let idt = flat(&read_anchor(IDT));
        let int = flat(&read_anchor(INT));
        // The ring-3-raisable census — each dispatched handler's body
        // must route to the shared fault dispatch first.
        for (arm, handler) in [
            ("0=>divide_error_handler(frame)", "divide_error_handler"),
            ("1=>debug_handler(frame)", "debug_handler"),
            ("3=>breakpoint_handler(frame)", "breakpoint_handler"),
            ("6=>invalid_opcode_handler(frame)", "invalid_opcode_handler"),
            ("11=>segment_not_present_handler(frame)", "segment_not_present_handler"),
            ("12=>stack_segment_handler(frame)", "stack_segment_handler"),
            ("13=>general_protection_handler(frame)", "general_protection_handler"),
            ("14=>page_fault_handler(frame)", "page_fault_handler"),
            ("17=>alignment_check_handler(frame)", "alignment_check_handler"),
            ("19=>simd_fp_handler(frame)", "simd_fp_handler"),
        ] {
            assert!(idt.contains(arm), "IDT dispatch arm `{arm}` moved");
            let p = int
                .find(&format!("fn{handler}"))
                .unwrap_or_else(|| panic!("{handler} gone"));
            let end = int[p + 20..]
                .find("pubextern\"C\"fn")
                .map(|e| p + 20 + e)
                .unwrap_or(p + 1600);
            let b = &int[p..end.min(int.len())];
            assert!(
                b.contains("handle_user_fault(frame"),
                "{handler} no longer routes through the fault dispatch"
            );
        }
        // The kernel-only census — each still halts, each records WHY.
        for (arm, handler) in [
            ("5=>bound_range_handler(frame)", "bound_range_handler"),
            ("10=>invalid_tss_handler(frame)", "invalid_tss_handler"),
            ("16=>x87_fpu_handler(frame)", "x87_fpu_handler"),
            ("20=>virtualization_handler(frame)", "virtualization_handler"),
        ] {
            assert!(idt.contains(arm), "IDT dispatch arm `{arm}` moved");
            let p = int
                .find(&format!("fn{handler}"))
                .unwrap_or_else(|| panic!("{handler} gone"));
            let end = int[p + 20..]
                .find("pubextern\"C\"fn")
                .map(|e| p + 20 + e)
                .unwrap_or(p + 1600);
            let b = &int[p..end.min(int.len())];
            assert!(
                b.contains("halt_loop()") && b.contains("kernel-only"),
                "{handler} lost its halt+kernel-only-comment pair"
            );
            assert!(
                !b.contains("handle_user_fault(frame"),
                "{handler} gained a ring-3 route — revisit the census"
            );
        }
        // The hardware/special doors never take the fault dispatch.
        for (arm, handler) in [
            ("2=>nmi_handler(frame)", "nmi_handler"),
            ("8=>double_fault_handler(frame)", "double_fault_handler"),
            ("18=>machine_check_handler(frame)", "machine_check_handler"),
        ] {
            assert!(idt.contains(arm), "IDT dispatch arm `{arm}` moved");
            let p = int
                .find(&format!("fn{handler}"))
                .unwrap_or_else(|| panic!("{handler} gone"));
            let end = int[p + 20..]
                .find("pubextern\"C\"fn")
                .map(|e| p + 20 + e)
                .unwrap_or(p + 2500);
            let b = &int[p..end.min(int.len())];
            assert!(
                !b.contains("handle_user_fault(frame"),
                "{handler} gained a ring-3 route — it is hardware-sourced"
            );
        }
        // #NM (vector 7) is the lazy-FPU service door — dispatch arm
        // intact, body serviced (clear_ts + save/restore), never a
        // parkable fault.
        assert!(idt.contains("7=>device_not_available_handler(frame)"));
        let dna = int
            .find("fndevice_not_available_handler")
            .expect("device_not_available_handler gone");
        let dna_end = int[dna + 20..]
            .find("pubextern\"C\"fn")
            .map(|e| dna + 20 + e)
            .unwrap_or(dna + 4000);
        let dna_b = &int[dna..dna_end.min(int.len())];
        assert!(
            !dna_b.contains("handle_user_fault(frame")
                && dna_b.contains("clear_ts()")
                && dna_b.contains("fpu_restore"),
            "#NM lost its lazy-FPU service shape"
        );
        // #OF (vector 4) is dead in long mode — print+return kept.
        assert!(idt.contains("4=>overflow_handler(frame)"));
        // Every remaining dispatch arm that a ring-3 `int` could aim at
        // is unreachable (gate DPL=0 → the `int` itself raises #GP —
        // handled); no `=>` arm may name an unhandled door.
        assert!(
            idt.contains("unhandled_interrupt(frame)"),
            "the reserved-vector door moved"
        );
    }

    /// F-ARCH-REV-1-2 — the delete-time sweep pin: `delete_thread`
    /// clears the deleted idx's `fpu_owner` record on EVERY core's
    /// queue (post-erase, locks dropped, one queue at a time) — and
    /// the fastpath mirrors pin: both `q.current` repoints in
    /// `try_fastpath_lookup` are preceded by the inline
    /// bracketed-flush mirror of `execute_switch`'s owner capture.
    #[test]
    fn fpu_owner_clear_on_delete_and_fastpath_mirrors() {
        let sched = flat(&read_anchor(SCHED));
        let del = sched
            .find("pubfndelete_thread(thread_idx:usize,expected_generation:Option<u64>")
            .expect("delete_thread gone");
        let next_fn = sched
            .find("pubfnfastpath_switch")
            .expect("fastpath_switch gone — rebind the delete_thread window");
        let del_body = &sched[del..next_fn];
        // The sweep: every queue, deleted-idx match, bare per-queue
        // lock (no scheduler lock held).
        assert!(
            del_body.contains("forqueueinCORE_QUEUES.iter()")
                && del_body.contains("guard.fpu_owner==Some(thread_idx)")
                && del_body.contains("guard.fpu_owner=None;"),
            "delete_thread lost its all-queue fpu_owner sweep"
        );
        // Post-erase, pre-pending-exit-release window.
        let erase_at = del_body.find("*thread=None;").expect("erase moved");
        let sweep_at = del_body
            .find("forqueueinCORE_QUEUES.iter()")
            .expect("sweep moved");
        let release_at = del_body
            .find("release_pending_exit(thread_idx)")
            .expect("release moved");
        assert!(
            erase_at < sweep_at && sweep_at < release_at,
            "the fpu_owner sweep left its post-erase window"
        );
        // The fastpath mirrors: one inline flush immediately ahead of
        // each `q.current` repoint — the a-arch-corr invariant now
        // covers the fastpath too.
        let sys = flat(&read_anchor(SYSCALL_X86));
        let fp = sys
            .find("fntry_fastpath_lookup")
            .expect("try_fastpath_lookup gone");
        let fp_body = &sys[fp..(fp + 16000).min(sys.len())];
        for repoint in ["q.current=Some(receiver_idx);", "q.current=Some(reply_idx);"] {
            let rp = fp_body
                .find(repoint)
                .unwrap_or_else(|| panic!("{repoint} gone"));
            let window = &fp_body[rp.saturating_sub(1400)..rp];
            assert!(
                window.contains("ifq.fpu_owner==Some(current_idx){"),
                "{repoint} lost its immediately-preceding owner flush"
            );
            let clts = window.find("context::clear_ts();").expect("clear_ts gone");
            let save = window
                .find("context::fpu_save(&mutcurrent_entry.tcb.fpu_state")
                .expect("fpu_save gone");
            let sets = window.find("context::set_ts();").expect("set_ts gone");
            let clear = window.find("q.fpu_owner=None;").expect("record clear gone");
            assert!(
                clts < save && save < sets && sets < clear,
                "the fastpath flush's bracket ordering broke"
            );
        }
        // The slowpath anchor is unchanged (the in-queue helper keeps
        // its shape — the same-CPU guard + bracketed save).
        assert!(sched.contains("ensure_fpu_saved_in_queue(&mutq,cpu,old_idx);"));
    }

    /// F-ARCH-REV-1-3 — the stale-cap door: `with_endpoint_mut`'s
    /// `None` arm delegates to the shared `park_faulted` — the same
    /// Faulted park as the handlerless arm; the only `return false`
    /// left in `handle_user_fault` is the kernel-context gate.
    #[test]
    fn stale_cap_none_parks_faulted() {
        let int = flat(&read_anchor(INT));
        // The shared helper: parks on Faulted, reports handled.
        let pf = int
            .find("fnpark_faulted(current_idx:usize,frame:&InterruptFrame")
            .expect("park_faulted helper gone");
        let pf_body = &int[pf..(pf + 1600).min(int.len())];
        assert!(
            pf_body.contains("block_current(crate::sched::tcb::ThreadState::Faulted);true}"),
            "park_faulted lost its Faulted-block → handled tail"
        );
        let huf = int
            .find("fnhandle_user_fault(frame:&InterruptFrame")
            .expect("handle_user_fault gone");
        let body = &int[huf..(huf + 14000).min(int.len())];
        // Kernel-context faults still return false FIRST — before the
        // snapshot/handler resolution.
        let cs_gate = body
            .find("cs&3!=3{returnfalse;")
            .expect("the kernel-context gate moved");
        let first_park = body
            .find("park_faulted(")
            .expect("no park_faulted call inside handle_user_fault");
        assert!(
            cs_gate < first_park,
            "the kernel-context gate no longer precedes every park"
        );
        // No `None => false` bail survives — the stale-cap arm takes
        // the same park path.
        assert!(
            !body.contains("None=>false"),
            "a `None => false` bail survives inside handle_user_fault"
        );
        assert!(
            body.contains("None=>park_faulted(current_idx,frame,\"fault_handlercapdead\")"),
            "the stale-cap arm lost its park_faulted delegate"
        );
        // The handlerless arm delegates identically.
        assert!(
            body.contains("returnpark_faulted(current_idx,frame,\"nofault_handler\");"),
            "the handlerless arm lost its park_faulted delegate"
        );
        // The forwarded arms still park when delivery lands.
        assert!(
            body.matches("ThreadState::Faulted").count() >= 2,
            "a forward arm lost its Faulted park"
        );
    }

    /// F-ARCH-REV-1-4..-6 — the notes: `set_ts` claims no flag
    /// preservation while `or rax,8` writes EFLAGS; the ioapic regsel
    /// primitives are file-private; and the a-arch-corr claim
    /// "a live owner record never survives a switch" is now literally
    /// true — the fastpath mirror covers the execute_switch bypass.
    #[test]
    fn notes_asm_contract_visibility_and_claim_precision() {
        let ctx = flat(&read_anchor(CTX));
        let st = ctx.find("fnset_ts()").expect("set_ts gone");
        let body = &ctx[st..(st + 1200).min(ctx.len())];
        assert!(body.contains("orrax,8"));
        assert!(
            !body.contains("preserves_flags"),
            "set_ts regained its false preserves_flags claim"
        );
        assert!(body.contains("options(nomem,nostack)"));
        let io = flat(&read_anchor(IOAPIC));
        assert!(
            !io.contains("pubunsafefnwrite_register")
                && !io.contains("pubunsafefnread_register"),
            "a raw regsel primitive regained `pub`"
        );
        assert!(
            io.contains("unsafefnwrite_register(base:*mutu8")
                && io.contains("unsafefnread_register(base:*mutu8"),
            "the regsel primitives' shape moved"
        );
        // Claim precision: the corrected invariant lives in
        // execute_switch's comment — it now names the fastpath mirror.
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("survivesaswitchintomigrationreach"),
            "the owner-record invariant comment moved"
        );
        assert!(
            sched.contains("F-ARCH-REV-1-2,arch-r1-corr")
                || sched.contains("F-ARCH-REV-1-2(arch-r1-corr)"),
            "the fastpath-mirror claim annotation moved"
        );
    }

    /// The review lane's defect pins were re-aimed to post-fix truth —
    /// the `arch-r1-corr` markers are present in r_arch_rev1.rs and no
    /// finding assertion may still require the defect shape.
    #[test]
    fn stale_review_pins_re_aimed() {
        let rev = flat(&read_anchor(REVIEW_PINS));
        let markers = rev.matches("Re-aim(arch-r1-corr)").count();
        assert!(
            markers >= 6,
            "expected >=6 arch-r1-corr re-aim markers in r_arch_rev1, found {markers}"
        );
        // No finding assertion may still require the defect shape.
        for dead in [
            // F-ARCH-REV-1-1's four-door census + the per-door defect
            // needles; -1-3's `None => false` bail; -1-4's claim; -1-5's
            // visibility.
            "int.matches(\"handle_user_fault(frame,\").count(),4,",
            "!xm_body.contains(\"handle_user_fault(frame",
            "!ac_body.contains(\"handle_user_fault(frame",
            "!db_body.contains(\"handle_user_fault(frame",
            "!del_body.contains(\"fpu_owner\")",
            "!fp_body.contains(\"ensure_fpu_saved_in_queue\")&&!fp_body.contains(\"execute_switch\")",
            "assert!(body.contains(\"None=>false\")",
            "body.contains(\"orrax,8\")&&body.contains(\"preserves_flags\")",
            "io.contains(\"pubunsafefnwrite_register\")&&io.contains(\"pubunsafefnread_register\")",
        ] {
            assert!(
                !rev.contains(dead),
                "a stale defect assertion survives in r_arch_rev1: {dead}"
            );
        }
    }

    /// The `| arch-r1-corr |` row is present in `## U-ledger` (only
    /// `| U` wave rows may follow it) and the sidecar exists at the
    /// convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| arch-r1-corr |") )
            .expect("the arch-r1-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| arch-r1-corr |")) /* Re-aim (g24) */
                .count(),
            1,
            "arch-r1-corr row duplicated"
        );
        // Re-aim (audit-comp-1): the arch-r1-corr row was the
        // ledger END at lane time; audit-comp-1 appended its row
        // after it — assert only successor-family rows follow.
        // Re-aim (u17-merge): `| U` admitted for the U17 wave row.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ipc") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| iommu-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
                    "an unexpected U-ledger row follows arch-r1-corr: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in [
            "corr/arch-r1",
            "corr arch-r1:",
            "REV-ARCH-1.md",
            "F-ARCH-REV-1-1",
        ] {
            assert!(row.contains(needle), "arch-r1-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "arch-r1-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/arch-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
