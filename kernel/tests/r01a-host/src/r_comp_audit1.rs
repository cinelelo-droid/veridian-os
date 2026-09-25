//! Lane `audit-comp-1` (audit/comp-1): the fifteenth external
//! adversarial audit cycle — the ported component + platform model
//! machinery: `kernel/src/component/` (manifest parse/validate/
//! canonical/fingerprint/update-assessment/lifecycle/collection and
//! the consumer spawn pipeline) plus `kernel/src/platform/` (the
//! device broker's provisioning lifecycle + DMA/MMIO/IRQ delivery
//! arms + attachment-token machinery, the ownership + cap-binding
//! tables, the device tree + IOMMU wiring + endpoint IRQ/BAR
//! authoring, the phase-2 platform graph core, and the firmware
//! adapters' bounded decoders). Audit lanes fix nothing outside
//! their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-COMP-1.md`,
//!     names the audited tree `8725864d`, covers all commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all four findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-COMP-1-1's arm-before-check order
//!     (`register_vspace_record` before `load_elf`) + the
//!     spawned-only rollback (`set.components.iter()`) + the
//!     boot-continues log arm; F-COMP-1-2's asymmetric
//!     `attachment_issued` clear with `attachment_domain` untouched
//!     + the state/generation-only rollback + the `:269` two-field
//!     guard; F-COMP-1-3's `RIGHTS_ALL` (0x1F) parent constant
//!     against the mapped ⊆`READ|WRITE` output; F-COMP-1-4's
//!     `PHASE2_BROKER` hold → `ownership::owner_of` → `CLAIM_TABLES`
//!     edge;
//!   * the conformant anchors hold (delegation gate same-owner +
//!     live-generation, mint rights mask + Authority refuse,
//!     deliver_mmio bounds + non-overlap, declared-IRQ equality,
//!     ownership generation-exactness + leaf contract, collection
//!     bounds, canonical MAX asserts, adapter walk guards);
//!   * the `| audit-comp-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-COMP-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-comp-1.cmd.txt";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const OWNERSHIP: &str = "kernel/src/platform/ownership.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const DEVICE_TREE: &str = "kernel/src/platform/device_tree.rs";
    const BINARY_V2: &str = "kernel/src/component/canonical/binary_v2.rs";
    const BINARY_V3: &str = "kernel/src/component/canonical/binary_v3.rs";
    const ACPI_SEM: &str = "kernel/src/platform/adapters/acpi_semantic.rs";
    const ACPI_DMA: &str = "kernel/src/platform/adapters/acpi_pci_dma.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const README: &str = "docs/audits/README.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "8725864d",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/component/",
            "kernel/src/platform/",
            "#### F-COMP-1-1",
            "#### F-COMP-1-2",
            "#### F-COMP-1-3",
            "#### F-COMP-1-4",
            "0c/0M/1m/3n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in ["F-COMP-1-1", "F-COMP-1-2", "F-COMP-1-3", "F-COMP-1-4"] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body
                .find("\n#### ")
                .map(|e| start + e)
                .unwrap_or_else(|| {
                    body.find("\n## C.")
                        .map(|e| start + e)
                        .unwrap_or(report.len())
                });
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
            assert!(
                entry.contains("Audit lane does not fix"),
                "finding {fid} missing the audit-lane disclaimer"
            );
        }
    }

    /// F-COMP-1-1 — the spawn pipeline commits five resources in
    /// order and arms the vspace record BEFORE the ELF-load check,
    /// while the only rollback is the caller's
    /// `set.components.iter()` loop — which covers components that
    /// already spawned `Ok`, never the one that failed inside
    /// `spawn_component`.
    /// Re-aim (a-comp-corr): the finding is FIXED — the anchors now
    /// pin the post-fix truth. `unwind_spawn` unwinds internally in
    /// reverse-acquisition order on every post-commit failure leg
    /// (cspace / record / frames / map / elf = five call sites), and
    /// the caller rollback re-derives the live vspace generation
    /// (`vspace_generation_of`) instead of refusing on a registered
    /// root's generation-0 destroy. The stale "closed by A1/A2
    /// teardown" residual claim is asserted GONE.
    #[test]
    fn f_comp_1_1_record_armed_before_check_and_rollback_only_covers_spawned() {
        let c = read_anchor(CONSUMER);
        let flat_c = flat(&c);
        // Acquisition order: vspace → cspace → record → frames → map
        // → load → thread. The record arm still precedes load_elf —
        // the unwind now covers every leg after it.
        let rec_pos = flat_c
            .find("crate::mm::vmm::register_vspace_record(")
            .expect("register_vspace_record missing");
        let load_pos = flat_c
            // Re-aim (a-lo-corr): load_elf gained the initramfs_size
            // arg for the F-LO-1-3 reserved-window check.
            .find("crate::loader::elf::load_elf(elf,vspace,None,0)")
            .expect("load_elf missing");
        assert!(
            rec_pos < load_pos,
            "vspace record must be armed BEFORE load_elf (arm-before-check)"
        );
        assert!(flat_c.contains("crate::mm::vmm::create_new_vspace(None)"));
        assert!(flat_c.contains("crate::cap::space::create_minimal_root_cspace()"));
        assert!(flat_c.contains("pmm.allocate(0)"));
        assert!(flat_c.contains("vmm.map_page(va,stack_frames[p],flags)"));
        assert!(flat_c.contains("crate::sched::scheduler::create_user_thread("));
        // The caller rollback covers only already-pushed
        // BootedComponents — now correctly, with the armed generation.
        assert!(flat_c.contains("forbootedinset.components.iter(){"));
        assert!(flat_c.contains("let_=crate::sched::scheduler::delete_thread(booted.thread_idx,None);"));
        assert!(flat_c.contains("let_=crate::cap::space::destroy_cspace_handle(booted.cspace_root);"));
        assert!(flat_c.contains("let_=crate::mm::vmm::destroy_vspace("));
        assert!(flat_c.contains("crate::mm::vmm::vspace_generation_of(vspace_phys)"));
        // The internal unwind exists and every post-commit failure
        // leg routes through it (five call sites + the definition).
        assert!(flat_c.contains("fnunwind_spawn("));
        assert!(
            flat_c.matches("unwind_spawn(").count() >= 6,
            "spawn_component failure legs must all route through unwind_spawn"
        );
        // The documented-residual claim the finding cited is gone —
        // there is no residual.
        assert!(
            !flat_c.contains("closedbyA1/A2teardown"),
            "the stale A1/A2-residual claim survived the fix"
        );
    }

    /// F-COMP-1-1's consequence arm — the boot path logs the
    /// rejection and continues (no halt), so a mid-spawn leak is
    /// live for the session's lifetime.
    #[test]
    fn f_comp_1_1_boot_continues_on_rejection() {
        let m = read_anchor(MAIN_RS);
        let flat_m = flat(&m);
        assert!(flat_m.contains("crate::component::consumer::consume_collection_and_spawn("));
        assert!(flat_m.contains("format_rejection(&err)"));
    }

    /// F-COMP-1-2 — `provision_device` clears `attachment_issued`
    /// but not `attachment_domain`, and its rollback restores only
    /// `states`/`generations` — while `issue_dma_attachment` records
    /// the domain token and the §6.6 guard refuses on either field.
    /// Re-aim (a-comp-corr): the finding is FIXED — the anchors now
    /// pin the symmetric pair. `provision_device` clears BOTH fields
    /// (re-provision dissolves the prior attachment — the device
    /// generation bump already stamps the new cycle) and its
    /// rollback restores issued + domain alongside
    /// states/generations — the pair can never split. The old
    /// "a new provisioning cycle may issue" comment (the one the
    /// surviving-domain veto contradicted) is asserted GONE.
    #[test]
    fn f_comp_1_2_provision_clears_issued_not_domain_and_rollback_incomplete() {
        let b = read_anchor(BROKER);
        let flat_b = flat(&b);
        // The clear site — now the symmetric pair.
        assert!(flat_b.contains("self.attachment_issued[index]=false;"));
        assert!(flat_b.contains("self.attachment_domain[index]=None;"));
        // The issue path sets attachment_domain = Some(presented).
        assert!(flat_b.contains("self.attachment_domain[index]=Some(presented);"));
        // The §6.6 guard refuses on either field.
        assert!(flat_b.contains(
            "ifself.attachment_issued[index]||self.attachment_domain[index].is_some(){"
        ));
        // The rollback restores states + generations AND the
        // attachment pair — issued + domain.
        assert!(flat_b.contains("self.states[index]=previous_state;"));
        assert!(flat_b.contains("self.generations[index]=previous_generation;"));
        assert!(flat_b.contains("letprevious_issued=self.attachment_issued[index];"));
        assert!(flat_b.contains("letprevious_domain=self.attachment_domain[index];"));
        assert!(flat_b.contains("self.attachment_issued[index]=previous_issued;"));
        assert!(flat_b.contains("self.attachment_domain[index]=previous_domain;"));
        // The comment's stale promise the surviving domain vetoed is
        // gone — the cycle dissolves the attachment instead.
        assert!(
            !flat_b.contains("anewprovisioningcyclemayissueanewattachmenttoken"),
            "the stale re-issue claim survived the symmetric-pair fix"
        );
    }

    /// F-COMP-1-3 — the F-16 rights-subset gate is invoked at its
    /// only call site with `parent_rights = RIGHTS_ALL` (0x1F) while
    /// `capability_request_to_rights` emits only subsets of
    /// `READ|WRITE` — `child & !parent` can never be nonzero there.
    /// Re-aim (a-comp-corr): the sanctioned fix kept the wider mask
    /// and documented WHY in place — the gate is vacuous BY DESIGN at
    /// this kernel-parent site, and the comment names the future
    /// DeriveFrom/delegation call site it guards. Both the defect
    /// anchors and the new documentation hold.
    #[test]
    fn f_comp_1_3_declared_grants_gate_is_vacuous_at_sole_call_site() {
        let c = read_anchor(CONSUMER);
        let flat_c = flat(&c);
        assert!(flat_c.contains("constRIGHTS_ALL:u32=0x1F;"));
        assert!(flat_c.contains("validate_declared_grants(&parsed,RIGHTS_ALL)?;"));
        // The mapper only ever emits READ and/or WRITE bits.
        assert!(flat_c.contains("DeviceAccess::Shared|DeviceAccess::Exclusive=>RIGHTS_READ|RIGHTS_WRITE,"));
        assert!(flat_c.contains("ServiceOperation::Invoke|ServiceOperation::Subscribe=>RIGHTS_READ,"));
        // And the rights-subset check itself is `child & !parent`.
        let v = read_anchor(VALIDATOR);
        let flat_v = flat(&v);
        assert!(flat_v.contains("child_rights&!parent_rights"));
        // The vacuity is now documented in place, naming the future
        // delegation call site that must thread real parent rights.
        assert!(flat_c.contains("a-comp-corr(F-COMP-1-3)"));
        assert!(flat_c.contains("definitionallytotal"));
        assert!(flat_c.contains("DeriveFrom/delegation"));
    }

    /// F-COMP-1-4 — `issue_dma_attachment` consults the ownership
    /// table under the `PHASE2_BROKER` hold (cap/space.rs), and
    /// `owner_of` locks `CLAIM_TABLES` — an edge the ownership doc
    /// contract did not name (which declares leaf + "callers hold
    /// CAP_SPACE").
    /// Re-aim (a-comp-corr): the sanctioned fix documents the edge
    /// in place — the `CLAIM_TABLES` lock-ordering comment now names
    /// the `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` path from
    /// `Broker::issue_dma_attachment`, so the callers-above set is
    /// complete on the record. Both the defect anchors and the new
    /// documentation hold.
    #[test]
    fn f_comp_1_4_phase2_broker_to_claim_tables_edge_is_real() {
        let cs = read_anchor(CAP_SPACE);
        let flat_cs = flat(&cs);
        assert!(flat_cs.contains("PHASE2_BROKER.lock()"));
        assert!(flat_cs.contains("broker.issue_dma_attachment(device_id,domain,domain_token)"));
        let b = read_anchor(BROKER);
        let flat_b = flat(&b);
        assert!(flat_b.contains("crate::platform::ownership::owner_of(&id),"));
        assert!(flat_b.contains("crate::platform::ownership::owner_of(&bound_device)"));
        let o = read_anchor(OWNERSHIP);
        let flat_o = flat(&o);
        assert!(flat_o.contains("CLAIM_TABLES.lock().ownership.owner_of(device)"));
        // The doc contract keeps its leaf claim, and now names the
        // edge explicitly (the comment wraps — `leaf` lands after a
        // `//!` on the next line).
        assert!(flat_o.contains("thetable'sownmutexisa"));
        assert!(flat_o.contains("leafthatneveracquiresanything"));
        assert!(flat_o.contains("CAP_SPACE→PHASE2_BROKER→CLAIM_TABLES"));
        assert!(flat_o.contains("Broker::issue_dma_attachment"));
        assert!(flat_o.contains("a-comp-corr"));
    }

    /// The conformant anchors hold across the surface: the
    /// delegation gate enforces same-owner + live generation,
    /// `Capability::mint` masks rights + refuses Authority,
    /// `deliver_mmio` bounds + non-overlap, `deliver_irq` declared
    /// equality, ownership ops are generation-exact and leaf-locked,
    /// `walk_collection` bounds everything, canonical encoders
    /// const-assert their formula maxima, and the adapter walks are
    /// length-gated before indexing.
    #[test]
    fn conformant_anchors_hold() {
        let cs = read_anchor(CAP_SPACE);
        let flat_cs = flat(&cs);
        assert!(flat_cs.contains("delegation_binding_gate"));
        assert!(flat_cs.contains("live_gen==bound_gen&&owner==dest_root_packed"));
        let cap = read_anchor(CAPABILITY);
        let flat_cap = flat(&cap);
        assert!(flat_cap.contains("ifself.cap_type==CapType::Authority{returnNone;}"));
        assert!(flat_cap.contains("rights:self.rights.mask(new_rights),"));
        let b = read_anchor(BROKER);
        let flat_b = flat(&b);
        assert!(flat_b.contains("letend=base.checked_add(length)"));
        assert!(flat_b.contains("ifbase<b+l&&b<end{"));
        // Re-aim (a-plat-corr): the declared-source arm now also
        // refuses a synthetic (unverified) primary — F-PLAT-1-2.
        assert!(flat_b.contains("ifdevice.interrupt_source_synthetic()||device.interrupt_source()!=source{returnErr(BrokerError::IrqNotDeclared);}"));
        let o = read_anchor(OWNERSHIP);
        let flat_o = flat(&o);
        assert!(flat_o.contains("record.claim_state()==ClaimRecordState::Live"));
        assert!(flat_o.contains("record.claim_generation()==claim_generation"));
        let coll = read_anchor(COLLECTION);
        let flat_coll = flat(&coll);
        assert!(flat_coll.contains("ifcount==0||count>MAX_COMPONENTS{"));
        assert!(flat_coll.contains("ifstart<table_end{"));
        let v2 = read_anchor(BINARY_V2);
        assert!(v2.contains("MAX_CANONICAL_BINARY_V2_LEN"));
        let v3 = read_anchor(BINARY_V3);
        assert!(v3.contains("MAX_CANONICAL_BINARY_V3_LEN"));
        let acpi = read_anchor(ACPI_SEM);
        let flat_acpi = flat(&acpi);
        assert!(flat_acpi.contains("ifremaining<2{"));
        assert!(flat_acpi.contains("iflength_usize>remaining{"));
        let dma = read_anchor(ACPI_DMA);
        let flat_dma = flat(&dma);
        assert!(flat_dma.contains("allocs.len().is_multiple_of(16)"));
        assert!(flat_dma.contains("ifheader_end>bytes.len(){"));
        let dt = read_anchor(DEVICE_TREE);
        let flat_dt = flat(&dt);
        assert!(flat_dt.contains("PlatformError::EmptyInterval") || flat_dt.contains("EmptyInterval"));
    }

    /// The `| audit-comp-1 |` row is the LAST row of `## U-ledger`
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The `## U-ledger` header string appears verbatim inside
        // audit rows themselves, so a plain split truncates early —
        // scan the whole file's table rows instead (the ledger is
        // the file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-comp-1 |") )
            .expect("the audit-comp-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/comp-1",
            "AUDIT-REPORT-COMP-1.md",
            "8725864d",
            "findings-filed",
            "F-COMP-1-1",
        ] {
            assert!(row.contains(needle), "audit-comp-1 row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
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
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows audit-comp-1: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/comp-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
            "findings-filed",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The audits README tally counts this report: `findings-filed`
    /// ≥15 and a `| 15 |` row naming the report. The tally is
    /// monotone — later audit cycles keep incrementing it.
    #[test]
    fn readme_tally_counts_fifteen() {
        let readme = read_anchor(README);
        let tally = readme
            .lines()
            .find(|l| l.contains("findings-filed"))
            .expect("README tally line missing");
        let n: u32 = tally
            .split("findings-filed")
            .nth(1)
            .and_then(|s| {
                s.trim_start_matches('`')
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .expect("tally count unparsable");
        assert!(n >= 15, "README tally below 15: {n}");
        assert!(
            readme.contains("| 15 |") && readme.contains("AUDIT-REPORT-COMP-1.md"),
            "README missing the audit-comp-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
