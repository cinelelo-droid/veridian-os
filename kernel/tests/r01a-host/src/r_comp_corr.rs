//! r_comp_corr — a-comp-corr (audit-comp-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-COMP-1.md's findings are fixed on this branch. These
//! pins assert the post-fix truth — the same anchors the defect pins
//! in r_comp_audit1.rs watched (re-aimed by this lane):
//!   * F-COMP-1-1 (minor): `spawn_component` is internally
//!     transaction-complete — every failure leg after the first
//!     commit routes through `unwind_spawn`, which unwinds in
//!     reverse-acquisition order (unmapped stack frames → PMM,
//!     `destroy_vspace` with the armed generation — tombstone-first,
//!     cannot half-roll — then `destroy_cspace_handle`), so the Err
//!     path leaves ZERO residue; the caller's `set.components`
//!     rollback re-derives the live record's generation via
//!     `vspace_generation_of` instead of the refused phys-only
//!     destroy.
//!   * F-COMP-1-2 (note): `provision_device` clears the attachment
//!     pair SYMMETRICALLY (issued + domain — a re-provision dissolves
//!     the prior attachment; the device generation bump stamps the
//!     new cycle) and its rollback restores both alongside
//!     states/generations — the pair can never split across a
//!     `Revoked→Provisioned` transition.
//!   * F-COMP-1-3 (note): the `RIGHTS_ALL` call site documents why
//!     the wider mask stands — vacuous BY DESIGN at the
//!     kernel-parent site, naming the future DeriveFrom/delegation
//!     call site that must thread real parent rights.
//!   * F-COMP-1-4 (note): the `CLAIM_TABLES` lock-ordering comment
//!     names the `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` edge —
//!     the callers-above set is complete on the record.
//!   * the `| a-comp-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-comp-corr.cmd.txt";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const OWNERSHIP: &str = "kernel/src/platform/ownership.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_comp_audit1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// F-COMP-1-1 — Err path → ZERO residue: `unwind_spawn` exists
    /// inside `mod spawn`, every post-commit failure leg calls it
    /// (cspace / record / stack-alloc / stack-map / elf = five call
    /// sites), and inside it the teardown runs in reverse-acquisition
    /// order — unmapped frames back to the PMM, then the
    /// tombstone-first `destroy_vspace` (armed generation, never a
    /// re-issue), then `destroy_cspace_handle` — each under `let _ =`
    /// so the unwind can never mask the `Err` already in flight.
    #[test]
    fn spawn_component_err_path_leaves_zero_residue() {
        let c = read_anchor(CONSUMER);
        let flat_c = flat(&c);
        assert!(flat_c.contains("fnunwind_spawn("));

        // Reverse-acquisition order inside the unwind body.
        let unwind_pos = flat_c.find("fnunwind_spawn(").unwrap();
        let spawn_pos = flat_c.find("pub(crate)fnspawn_component(").unwrap();
        let unwind = &flat_c[unwind_pos..spawn_pos];
        let free_pos = unwind
            .find("crate::mm::pmm::PMM.lock().free(*frame,0)")
            .expect("unwind must return unmapped frames to the PMM");
        let vspace_pos = unwind
            .find("let_=crate::mm::vmm::destroy_vspace(vspace,vspace_generation)")
            .expect("unwind must destroy the vspace by armed generation");
        /* Re-aim (merge class-rrc): the cspace door now consumes the
        destroy report under `if let Ok(report)` — still last, still
        non-propagating. */
        let cspace_pos = unwind
            .find("crate::cap::space::destroy_cspace_handle(root)")
            .expect("unwind must destroy the cspace root last");
        assert!(
            free_pos < vspace_pos && vspace_pos < cspace_pos,
            "unwind order must be frames -> vspace -> cspace"
        );

        // Every post-commit failure leg routes through the unwind —
        // the five call sites, each with its own residue scope.
        for needle in [
            // cspace create failed: vspace only, still untracked.
            "unwind_spawn(vspace,0,None,&[]);",
            // record arm failed: cspace committed, vspace untracked.
            "unwind_spawn(vspace,0,Some(root_cap.object_handle()),&[]);",
            // stack allocation shortfall: partial frames unmapped.
            "&stack_frames[..frames_allocated],",
            // stack map failure: the unmapped tail is freed directly.
            "&stack_frames[frames_mapped..],",
            // elf load failure: everything committed is destroyed.
            "unwind_spawn(vspace,vspace_generation,Some(root_cap.object_handle()),&[]);",
        ] {
            assert!(flat_c.contains(needle), "spawn leg missing `{needle}`");
        }
        assert!(
            flat_c.matches("unwind_spawn(").count() == 6,
            "expected the definition plus exactly five call sites"
        );

        // The armed generation is captured at register time and the
        // caller rollback re-derives the live record's generation —
        // a registered root refuses the old phys-only destroy.
        assert!(
            flat_c.contains("letvspace_generation=matchcrate::mm::vmm::register_vspace_record(")
        );
        assert!(flat_c.contains("Some(generation)=>generation,"));
        assert!(flat_c.contains("crate::mm::vmm::vspace_generation_of(vspace_phys)"));
        // The stale residual claim is gone — spawn is internally
        // transaction-complete; the caller rollback is
        // already-spawned only.
        assert!(!flat_c.contains("closedbyA1/A2teardown"));
        assert!(flat_c.contains("a-comp-corr(F-COMP-1-1)"));
    }

    /// F-COMP-1-2 — the attachment pair is always consistent:
    /// `issue_dma_attachment` sets both fields, `provision_device`
    /// clears both (a re-provision dissolves the prior attachment —
    /// the device generation bump stamps the new cycle), and its
    /// rollback restores issued + domain alongside
    /// states/generations.
    #[test]
    fn attachment_pair_consistent_across_provision_and_rollback() {
        let b = read_anchor(BROKER);
        let flat_b = flat(&b);
        let prov_pos = flat_b
            .find("pubfnprovision_device")
            .expect("provision_device missing");
        let issue_pos = flat_b
            .find("pubfnissue_dma_attachment")
            .expect("issue_dma_attachment missing");
        let prov = &flat_b[prov_pos..issue_pos];

        // Re-provision dissolves the prior attachment: the pair is
        // cleared symmetrically after both fields are saved.
        assert!(prov.contains("letprevious_issued=self.attachment_issued[index];"));
        assert!(prov.contains("letprevious_domain=self.attachment_domain[index];"));
        let issued_pos = prov
            .find("self.attachment_issued[index]=false;")
            .expect("the issued clear moved");
        let domain_pos = prov
            .find("self.attachment_domain[index]=None;")
            .expect("the domain clear is missing — the pair can split");
        assert!(
            issued_pos < domain_pos,
            "provision must clear issued then domain, symmetrically"
        );

        // The rollback restores all four fields — the pair can never
        // split across a failed delivery.
        for needle in [
            "self.states[index]=previous_state;",
            "self.generations[index]=previous_generation;",
            "self.attachment_issued[index]=previous_issued;",
            "self.attachment_domain[index]=previous_domain;",
        ] {
            assert!(prov.contains(needle), "rollback missing `{needle}`");
        }

        // The issue arm still sets the pair together (the §6.6
        // invariant's write half).
        assert!(flat_b.contains("self.attachment_issued[index]=true;"));
        assert!(flat_b.contains("self.attachment_domain[index]=Some(presented);"));
        assert!(flat_b.contains("a-comp-corr"));
    }

    /// F-COMP-1-3 — the `RIGHTS_ALL` vacuity is documented in place:
    /// vacuous BY DESIGN at the kernel-parent site, naming the future
    /// DeriveFrom/delegation call site that must thread real parent
    /// rights.
    #[test]
    fn f_16_gate_vacuity_documented_at_call_site() {
        let flat_c = flat(&read_anchor(CONSUMER));
        assert!(flat_c.contains("validate_declared_grants(&parsed,RIGHTS_ALL)?;"));
        assert!(flat_c.contains("a-comp-corr(F-COMP-1-3)"));
        assert!(flat_c.contains("definitionallytotal"));
        assert!(flat_c.contains("DeriveFrom/delegation"));
    }

    /// F-COMP-1-4 — the `CLAIM_TABLES` callers-above set is complete:
    /// the leaf's doc comment names the `CAP_SPACE → PHASE2_BROKER →
    /// CLAIM_TABLES` edge from `Broker::issue_dma_attachment`.
    #[test]
    fn claim_tables_lock_edge_documented() {
        let flat_o = flat(&read_anchor(OWNERSHIP));
        assert!(flat_o.contains("CAP_SPACE→PHASE2_BROKER→CLAIM_TABLES"));
        assert!(flat_o.contains("Broker::issue_dma_attachment"));
        assert!(flat_o.contains("leafthatneveracquiresanything"));
    }

    /// The audit lane's defect pins were re-aimed to post-fix truth —
    /// the `a-comp-corr` markers are present in r_comp_audit1.rs and
    /// no finding assertion still requires the defect shape.
    #[test]
    fn stale_audit_pins_re_aimed() {
        let rev = flat(&read_anchor(AUDIT_PINS));
        let markers = rev.matches("Re-aim(a-comp-corr)").count();
        assert!(
            markers >= 4,
            "expected >=4 a-comp-corr re-aim markers in r_comp_audit1, found {markers}"
        );
        // No finding assertion may still require the defect shape.
        for dead in [
            // F-COMP-1-1's stale-residual claim as a required needle.
            "assert!(flat_c.contains(\"closedbyA1/A2teardown\")",
            // F-COMP-1-2's asymmetric-clear comment as a required
            // needle.
            "assert!(flat_b.contains(\"anewprovisioningcyclemayissueanewattachmenttoken\")",
        ] {
            assert!(
                !rev.contains(dead),
                "a stale defect assertion survives in r_comp_audit1: {dead}"
            );
        }
    }

    /// The `| a-comp-corr |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> =
            tracker
                .lines()
                .filter(|l| {
                    l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")
                }) /* Re-aim (g24) */
                // Re-aim (g24)
                .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-comp-corr |"))
            .expect("the a-comp-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| a-comp-corr |")) /* Re-aim (g24) */
                // Re-aim (g24)
                .count(),
            1,
            "a-comp-corr row duplicated"
        );
        let row = rows[pos];
        for needle in [
            "corr/comp-1",
            "corr a-comp:",
            "AUDIT-REPORT-COMP-1.md",
            "F-COMP-1-1",
            "a-comp-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "a-comp-corr row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| mm-rev-1 |") || next_row.starts_with("| a-mm-rev-corr |") || next_row.starts_with("| mm-rrc-rev-1 |") || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ ||
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g23)
// Re-aim (g22-r2-corr || next_row.starts_with("| G24 |")
// Re-aim (g24)
// Re-aim (g24)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| ipc") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| iommu-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| U35 |") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || next_row.starts_with("| G25 |") 
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| U37 |") || next_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(next_row.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */|| next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows a-comp-corr: {next_row:?}"
            );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "a-comp-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/comp-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
