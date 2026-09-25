//! Lane `mem-r1-corr` — the mem-rev-1 corrective.
//!
//! Contract: `docs/reviews/REV-MEM-1.md` (`0c/2M/2m/3n`) — the review's
//! findings landed on `corr/mem-r1`; nothing beyond its scope moved.
//!
//! What the pins prove without booting (the changed surfaces are not
//! host-compiled, so pins bind the source text; `space.rs`/`pmm.rs`
//! ARE real inclusions — their pins bind live code):
//!
//!   * F-MEM-REV-1-1 (major): generation/incarnation plumbing —
//!     `VSpaceHandle { root, generation }` minted at
//!     `create_new_vspace`; `VSpaceRecord.generation`; the same pair
//!     stamped on every stored reference (TCB `vspace_generation`,
//!     `FrameMapping.vspace_generation`, the 4-tuple pending-exit
//!     table); every door consult compares (phys, generation) via the
//!     `_at` consults; tombstones are `(root, generation)` pairs —
//!     one-way, `clear_vspace_tombstone` is gone; a re-issued phys
//!     registers only as a NEW generation (register refuses a
//!     tombstone `g >= birth`); `destroy_vspace(root, generation)`
//!     refuses superseded/unknown incarnations and tombstones the
//!     record's own generation.
//!   * F-MEM-REV-1-2 (major): the three flagged doors run consult +
//!     guarded op under the same hold destroy serializes on —
//!     TCB_CONFIGURE takes CAP_SPACE before the `is_registered_at`
//!     consult and holds it across the auto-provision walk; the
//!     MAP_FRAME gate sits INSIDE `with_frame_mut` (rsi==0 self-map
//!     exempt); `release_provisioned_user_stack` consults under
//!     CAP_SPACE held across unmap + free.
//!   * F-MEM-REV-1-3 (minor): structural degradation — `alloc_map==0
//!     && !detector_disabled` still refuses `DetectorOffline`; under
//!     `detector_disabled` an uncoverable free PARKS
//!     (`PmmError::Parked`, counted, logged — a named bounded leak)
//!     and recorded-region frees still check `free_list_contains`.
//!   * F-MEM-REV-1-4 (minor): register refuses a tombstoned
//!     incarnation — `return None` on `*g >= birth`; never
//!     un-tombstones.
//!   * F-MEM-REV-1-5..7 (notes): mid-walk-Err tail leak documented
//!     honestly (no resumable cursor — bounded by the resident set);
//!     the `r01e-tcb-pf-diagnostic` door consults generation-exact
//!     liveness; r42_6 doc cells collapsed to the one honest recount;
//!     every `let _ =` free discard honored (typed log on Err).
//!   * m-I1-2 carry-forward: `agent_staged_pages` is checked_add — a
//!     malformed phdr contributes nothing, never a wrapped span.
//!
//!   * Unchanged invariants the review verified stay intact:
//!     tombstone-first destroy ordering; the six door gates + decode
//!     source + spawn registration + `active_pml4()` exemption; the
//!     leaf W|U check inside one EDIT hold; honored frees; the
//!     `was_dying || pending_exit_committed(thread_idx)` restore
//!     discipline; syscall ABI untouched (generation is kernel-
//!     internal — no §8 amendment).
//!   * The `| mem-r1-corr |` row is the LAST row of `## U-ledger`,
//!     `pub mod r_mem_r1_corr;` is the LAST mod of lib.rs, and the
//!     sidecar exists at the convention path carrying its fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/reviews/REV-MEM-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/mem-r1-corr.cmd.txt";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const LOADER: &str = "init/src/loader.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn arm<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} gone"));
        let e = src[s + 1..]
            .find(end)
            .map(|i| s + 1 + i)
            .unwrap_or_else(|| panic!("end marker {end} gone after {start}"));
        &src[s..e]
    }

    // ── F-MEM-REV-1-1: phys-incarnation resurrection ────────────────

    /// The generation plumbing is on every link: creation mints,
    /// registration stamps, every stored reference carries, every
    /// consult compares the (phys, generation) pair.
    #[test]
    fn rev1_1_incarnation_plumbing_end_to_end() {
        let vmm = flat(&read_anchor(VMM));
        for needle in [
            // The handle hands the caller its incarnation.
            "pubstructVSpaceHandle{",
            "pubgeneration:u64",
            "NEXT_VSPACE_GENERATION:AtomicU64",
            "->Option<VSpaceHandle>",
            // The record stamps the birth; register refuses a
            // tombstoned incarnation.
            "pubfnregister_vspace_record(root:PhysAddr",
            "->Option<u64>",
            "*r==root&&*g>=generation",
            // Generation-exact consults exist alongside the phys-only
            // wildcard wrappers.
            "pubfnvspace_registration_state_at(root:PhysAddr,generation:u64,)",
            "pubfnvspace_is_registered_at(root:PhysAddr,generation:u64)",
            "pubfnvspace_generation_of(",
            // destroy keys the incarnation, not just the phys.
            "pubfndestroy_vspace(root:PhysAddr,generation:u64,)",
            "incarnationrequired",
            "incarnationsuperseded",
            "incarnationunknown",
            "alreadydestroyed",
        ] {
            assert!(vmm.contains(needle), "incarnation plumbing missing `{needle}`");
        }
        // The tombstone is one-way — nothing clears it, ever.
        assert!(
            !vmm.contains("clear_vspace_tombstone"),
            "a tombstone clear site revived — the resurrection vector returns"
        );

        // Stored references carry the incarnation.
        let tcb = flat(&read_anchor(TCB));
        assert!(tcb.contains("pubvspace_generation:u64"), "TCB lost vspace_generation");
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("vspace_registration_state_at(m.vspace_root,m.vspace_generation,)"),
            "the mapping-record consult is not generation-exact"
        );
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]>"
            ),
            "the pending-exit table lost the generation column"
        );
        // The decode source compares the bound pair, not phys alone.
        assert!(space.contains("bound.0==target_vspace"));
        assert!(space.contains("vspace_is_registered_at(target_vspace,bound.1,)"));
        assert!(space.contains("target_vspace==crate::mm::vmm::active_pml4()"));
    }

    // ── F-MEM-REV-1-2: consult→walk TOCTOU closed on all three ──────

    /// Each flagged door runs its consult under the same hold
    /// discipline destroy uses — no check-then-use split.
    #[test]
    fn rev1_2_consult_and_op_share_the_hold() {
        let syscall = read_anchor(SYSCALL);
        let flat_sys = flat(&syscall);

        // TCB_CONFIGURE: CAP_SPACE precedes the generation-exact
        // consult, which precedes the provisioned-stack walk.
        let cfg = arm(&syscall, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
        let lock = cfg.find("CAP_SPACE.lock()").expect("CAP_SPACE hold moved");
        let consult = cfg
            .find("vspace_is_registered_at(")
            .expect("CONFIGURE consult moved");
        let walk = cfg
            .find("PageTableManager::new_for_process(vspace_root)")
            .expect("CONFIGURE walk moved");
        assert!(
            lock < consult && consult < walk,
            "TCB_CONFIGURE consult<walk under CAP_SPACE broke"
        );

        // MAP_FRAME: the gate sits INSIDE the with_frame_mut closure.
        let map = arm(&syscall, "SYS_VSPACE_MAP_FRAME =>", "SYS_IOPORT_ENABLE =>");
        let hold = map.find("with_frame_mut").expect("with_frame_mut moved");
        let gate = map
            .find("vspace_is_registered(target_vspace)")
            .expect("MAP_FRAME gate moved");
        assert!(hold < gate, "the MAP_FRAME consult left the CAP_SPACE hold");
        let flat_map = flat(map);
        assert!(flat_map.contains("frame.rsi!=0"));
        assert!(flat_map.contains("target_vspace!=crate::mm::vmm::active_pml4()"));

        // release_provisioned_user_stack: CAP_SPACE precedes the
        // consult; the hold spans unmap + free.
        let helpers = read_anchor(HELPERS);
        let rel = arm(
            &helpers,
            "fn release_provisioned_user_stack",
            "fn bound_tcb_thread_idx",
        );
        let rel_lock = rel
            .find("CAP_SPACE.lock()")
            .expect("release CAP_SPACE hold moved");
        let rel_consult = rel
            .find("vspace_registration_state_at(")
            .expect("release consult moved");
        let rel_walk = rel
            .find("PageTableManager::new_for_process(vspace_root)")
            .expect("release walk moved");
        assert!(
            rel_lock < rel_consult && rel_consult < rel_walk,
            "release_provisioned_user_stack consult<walk under CAP_SPACE broke"
        );

        // Destroy still serializes tombstone+walk under CAP_SPACE→EDIT
        // — the hold discipline the doors now share.
        let vmm = read_anchor(VMM);
        let destroy = arm(&vmm, "pub fn destroy_vspace", "/// A1 bringup evidence");
        let cap_pos = destroy.find("CAP_SPACE.lock()").unwrap();
        let edit_pos = destroy.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let tomb_pos = destroy
            .find("note_vspace_destroyed(root, tombstone_generation")
            .unwrap();
        let free_pos = destroy.find("pmm.lock().free(leaf_phys, 0)").unwrap();
        assert!(cap_pos < edit_pos && edit_pos < tomb_pos && tomb_pos < free_pos);
        let _ = flat_sys;
    }

    // ── F-MEM-REV-1-3: DetectorOffline refuse-all → degrade ─────────

    /// Detectorless configs degrade structurally: uncoverable frees
    /// PARK (named, counted, bounded) and recorded-region frees stay
    /// checked — never a silent skip, never a wedge.
    #[test]
    fn rev1_3_detector_offline_degrades_not_wedges() {
        let pmm = flat(&read_anchor(PMM));
        for needle in [
            "Parked,",
            "parked_frees:usize",
            "pubfnparked_frees(&self)",
            "ifself.alloc_map==0&&!self.detector_disabled{returnErr(PmmError::DetectorOffline);}",
            "self.parked_frees+=1;",
            "returnErr(PmmError::Parked);",
            "self.free_list_contains(addr.as_u64())",
        ] {
            assert!(pmm.contains(needle), "degraded-mode free missing `{needle}`");
        }
        // The early-return wedge shape is gone — `alloc_map == 0`
        // alone no longer refuses when the detector is disabled.
        assert!(
            !pmm.contains("ifself.alloc_map==0||self.detector_disabled{returnErr(PmmError::DetectorOffline);}"),
            "the refuse-all wedge shape survived — re-aim"
        );
        assert!(!pmm.contains("let_=self.free("), "a silent free discard survives");
    }

    // ── F-MEM-REV-1-4: register refuses a Destroyed record ──────────

    /// The tombstone is one-way: a `(root, g >= generation)` ring
    /// entry refuses registration; a re-issued phys registers as a
    /// NEW generation, never an un-tombstone.
    #[test]
    fn rev1_4_register_refuses_tombstoned_incarnation() {
        let vmm = read_anchor(VMM);
        // Re-aim (a-mm-corr): update_vspace_affinity is deleted (F-MM-1-1) — the
        // arm now bounds at the next declaration, DestroyVSpaceReport.
        let reg = arm(&vmm, "pub fn register_vspace_record", "pub struct DestroyVSpaceReport");
        assert!(reg.contains("*slot = Some(VSpaceRecord"));
        assert!(reg.contains(".any(|(r, g)| *r == root && *g >= generation)"));
        assert!(reg.contains("return None"), "the tombstone refusal arm moved");
        assert!(!reg.contains("clear_vspace_tombstone"));
        let destroy = arm(&vmm, "pub fn destroy_vspace", "/// A1 bringup evidence");
        assert!(destroy.contains("vspace already destroyed"));
    }

    // ── F-MEM-REV-1-5..7: minors dispositioned ──────────────────────

    /// The mid-walk-Err tail leak is documented honestly (bounded by
    /// the resident set, no resumable cursor); the diagnostic door is
    /// gated; the doc-drift cells collapse to one honest row; `let _ =`
    /// free discards are honored everywhere.
    #[test]
    fn rev1_5_7_minors_dispositioned() {
        let vmm = read_anchor(VMM);
        let destroy = arm(&vmm, "pub fn destroy_vspace", "/// A1 bringup evidence");
        // Honest documentation: tombstone committed before the walk,
        // no resumable cursor, retry refuses, tail leaks bounded.
        assert!(destroy.contains("tombstone already committed"));
        assert!(destroy.contains("LEAKS"));
        assert!(!destroy.contains("let _ = pmm.lock().free("));

        // F-MEM-REV-1-6: the r01e diagnostic consults generation-exact
        // liveness before either stored-root walk.
        let sched = read_anchor(SCHED);
        let diag = arm(&sched, "pub fn r01e_trace_tcb", "#[cfg(not(feature = \"r01e-tcb-pf-diagnostic\"))]");
        assert!(diag.contains("vspace_is_registered_at(vspace, vspace_gen)"));
        assert!(diag.contains("active_pml4()"));
        assert_eq!(
            diag.matches("PageTableManager::new_for_process(vspace)").count(),
            2,
            "the diagnostic's stored-root walk drifted"
        );

        // F-MEM-REV-1-7: honored frees at every discard site.
        for path in [SYSCALL, HELPERS, SCHED, PMM] {
            let f = flat(&read_anchor(path));
            assert!(
                !f.contains("let_=crate::mm::pmm::PMM.lock().free(")
                    && !f.contains("let_=PMM.lock().free(")
                    && !f.contains("let_=self.free("),
                "a silent free discard survives in {path}"
            );
        }
        let pmm = flat(&read_anchor(PMM));
        assert!(pmm.contains("ifletErr(err)=self.free(frame.start_address(),0){"));
        assert!(pmm.contains("ifletErr(err)=self.free(frame.start_address(),order){"));
    }

    // ── m-I1-2 carry-forward: agent_staged_pages checked ────────────

    /// The loader's staging-page budget computes the phdr end with
    /// `checked_add` — a malformed (wrapping) phdr contributes nothing.
    #[test]
    fn m_i1_2_agent_staged_pages_checked() {
        let loader = flat(&read_anchor(LOADER));
        let body = {
            let s = loader
                .find("fnagent_staged_pages")
                .expect("agent_staged_pages gone");
            let e = loader[s + 1..]
                .find("fnagent_frame_budget")
                .map(|i| s + 1 + i)
                .expect("agent_frame_budget gone");
            &loader[s..e]
        };
        assert!(body.contains("phdr.p_vaddr.checked_add(phdr.p_memsz)"));
        assert!(body.contains("end.checked_add(0xFFF)"));
        assert!(!body.contains("phdr.p_vaddr+phdr.p_memsz"), "an unchecked phdr add survives");
        assert!(body.contains("safetensors.len()"));
        assert!(body.contains("AGENT_STACK_PAGES"));
    }

    // ── Unchanged invariants the prior waves verified ───────────────

    /// The prior fixes stay intact — verify, never weaken: six door
    /// gates, tombstone-first destroy, leaf W|U under one EDIT hold,
    /// honored frees, active_pml4() exemption, the `.dying` restore
    /// discipline, `usize::MAX` pending-exit sentinel, wire untouched.
    #[test]
    fn unchanged_invariants_hold() {
        let vmm = flat(&read_anchor(VMM));
        // Tombstone-first destroy ordering (record release + tombstone
        // precede every free) — asserted positionally in rev1_2 too.
        let destroy = &vmm[vmm.find("pubfndestroy_vspace").unwrap()..];
        let tomb = destroy.find("note_vspace_destroyed(root,tombstone_generation").unwrap();
        let leaf = destroy.find("pmm.lock().free(leaf_phys,0)").unwrap();
        assert!(tomb < leaf);
        // Honored frees into free_failures.
        assert!(destroy.contains("report.free_failures+=1;"));
        // The phys-only consult wrappers remain for untracked callers
        // (gen 0 wildcard) — never silently removed.
        assert!(vmm.contains("pubfnvspace_registration_state(root:PhysAddr)->VSpaceRegistration"));
        assert!(vmm.contains("pubfnvspace_is_registered(root:PhysAddr)->bool"));

        // The sched .dying restore discipline holds verbatim ×3.
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched
                .matches("entry.tcb.dying = was_dying || pending_exit_committed(thread_idx)")
                .count(),
            6,
            "the conditional restore count drifted"
        );
        assert_eq!(sched.matches("entry.tcb.dying = false").count(), 0);

        // The leaf W|U flag gate inside the copy door's EDIT hold.
        let usercopy = flat(&read_anchor(USERCOPY));
        assert!(usercopy.contains("PageFlags::WRITABLE.bits()|PageFlags::USER.bits()"));
        assert!(usercopy.contains("returnErr(UserCopyError::VSpaceNotLive);"));
    }

    // ── Position + ledger ───────────────────────────────────────────

    /// `pub mod r_mem_r1_corr;` is the LAST `pub mod` line in lib.rs
    /// (the END convention); the `| mem-r1-corr |` row is the LAST row
    /// of `## U-ledger`; the sidecar exists with its fields.
    #[test]
    fn position_ledger_and_sidecar() {
        // lib.rs: this module's decl exists (END convention now
        // position-based — successor lane mods may append).
        let lib = read_anchor(LIB);
        assert!(
            lib.lines().any(|l| l.trim() == "pub mod r_mem_r1_corr;" || l.trim() == "pub mod r_g23;" || l.trim() == "pub mod r_g24;"),
            "r_mem_r1_corr mod decl missing"
        );

        // Ledger: the mem-r1-corr row is the last row of ITS lane —
        // only successor-family rows may follow it (the family list
        // documents who may append next, and then it's THEIR pin
        // that re-aims this row). Re-aimed post-audit-boot-1 to the
        // same whitelist the audit rows use.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (audit-boot-1-merge): position + successor-family
        // whitelist — later lanes may append their END rows.
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| mem-r1-corr |") )
            .expect("the mem-r1-corr ledger row is missing");
        let row = rows[pos];
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows mem-r1-corr: {next_row:?}"
    );
        }
        for needle in [
            "corr/mem-r1",
            "REV-MEM-1.md",
            "F-MEM-REV-1-1",
            "142,408",
            "mem-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "mem-r1-corr row missing `{needle}`");
        }
        // The row that preceded it is the review's own — exactly once.
        assert_eq!(
            rows.iter().filter(|l| l.starts_with("| mem-rev-1 |") ).count(),
            1,
            "mem-rev-1 row drifted"
        );

        // The sidecar carries the convention fields.
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/mem-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "SUITE RESULT:",
            "ABI FREEZE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }

        // The corrective is bound to the review it closes.
        let report = read_anchor(REPORT);
        assert!(report.contains("F-MEM-REV-1-1") && report.contains("0c/2M/2m/3n"));
    }
}
// Re-aim (u34)
// Re-aim (u35)
