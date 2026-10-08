//! Phase 25.13b / R0.7 — host pins for the internal-audit attach/
//! quarantine control-surface fixes (majors F-3/F-4/F-5, minors
//! F-10/F-11 from REVIEW-INTERNAL-PHASE25-2026-09-19).
//!
//! The MMIO legs (CE/IRTE writes, invalidate plans) are hardware-gated
//! and never run on host — what is pinned here is everything reachable:
//!
//!   - **F-3 — `map_iova` record atomicity** (source-pinned + live):
//!     the `mappings.is_full()` capacity check sits BEFORE any hardware
//!     programming, and a push that still fails unwinds the leaf write
//!     and runs the domain-scoped invalidate before returning
//!     `CapacityFull` — a live translation is never left without its
//!     record. Live half: `DmaDomain::mappings` at `MAX_DMA_MAPPINGS`
//!     really refuses the push, so the pre-check is the gate.
//!   - **F-4 — real `dma_domain_attempt_quarantine`** (source-pinned):
//!     `IommuManager::quarantine_domain` iterates EVERY assignment bound
//!     to the domain's stamped DID (siblings — same domain, same DID,
//!     same blast radius), clears each covering-unit CE via
//!     `quarantine_device_context`, then runs the domain-scoped
//!     `flush_domain`; `containment_confirmed` is set only from its
//!     `Ok`. `drain_unit_faults` threads the borrowed manager into
//!     `dma_domain_process_fault` (CAP_SPACE → SMOKE_MANAGER is already
//!     held — never re-locked).
//!   - **F-5 — §5.1 gate circularity** (source-pinned + live): the
//!     production attach arm runs coverage → broker policy →
//!     `attach_gate_program_irte` → issuance → context program →
//!     bookkeeping, and the gate leg itself is program → record →
//!     `attach_verdict` on the covering unit's LIVE `ir` state — never
//!     the frozen inventory. Live half: `IommuIrState` refuses a sid it
//!     never recorded and admits it once `note_sid` lands — a legal
//!     first attach passes.
//!   - **F-10 — fences before invalidate** (source-pinned):
//!     `unmap_domain_range`, `quarantine_device_context`, and
//!     `unprogram_device_context` each fence `SeqCst` between the
//!     volatile table writes and the invalidate — the map path's
//!     ordering precedent.
//!   - **F-11 — stale `ir.sids`** (source-pinned + live):
//!     `unprogram_device_irte` clears present → binding → record;
//!     `forget_sid` drops the claim so the gate never reads a stale
//!     "programmed" entry, and re-attach re-programs.

#[cfg(test)]
mod tests {
    use crate::iommu_domain::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa, Iova,
        MAX_DMA_MAPPINGS,
    };
    use crate::platform::device_tree::{IommuIrState, IrAttachDeny};
    use crate::source_pins::read_anchor;

    /// Byte position of `needle` in `src`, for ordering assertions.
    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    /// The fn body starting at `anchor`, sliced at the next
    /// `#[cfg(feature = "iommu-program")]` boundary so a later item
    /// cannot satisfy the anchors.
    fn cfg_body<'a>(src: &'a str, anchor: &str) -> &'a str {
        let start = pos(src, anchor);
        let tail = &src[start..];
        let end = pos(tail, "\n#[cfg(feature = \"iommu-program\")]");
        &tail[..end]
    }

    /// An impl-member body starting at `anchor`, sliced at the next
    /// member-level item (doc comment, `fn`/`pub`/`#[` at column 4) so
    /// the fn's own indented `#[cfg]` arms don't truncate it.
    fn member_body<'a>(src: &'a str, anchor: &str) -> &'a str {
        // Start markers search after the anchor text — an anchor like
        // `#[cfg(feature = "iommu-program")]\n    pub fn …(` itself ends
        // in a member-level marker.
        let start = pos(src, anchor) + anchor.len();
        let tail = &src[start..];
        let end = ["\n    ///", "\n    fn ", "\n    pub", "\n    #["]
            .iter()
            .filter_map(|marker| tail.find(marker))
            .min()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    // ── F-3: map_iova record-after-program atomicity ───────────────────

    #[test]
    fn map_iova_reserves_record_capacity_before_programming() {
        let src = read_anchor("kernel/src/iommu/mod.rs");
        // The gated `map_iova` (a cfg'd dry-run twin precedes it).
        let body = member_body(
            &src,
            "#[cfg(feature = \"iommu-program\")]\n    pub fn map_iova(",
        );
        // Capacity pre-check must precede the hardware legs — the manager
        // lock is held for the whole call, so the check reserves the slot.
        let precheck = pos(body, "mappings.is_full()");
        let program = pos(body, "map_domain_range");
        let push = pos(body, ".push(DmaMapping");
        assert!(
            precheck < program && program < push,
            "capacity pre-check must precede hardware programming, which precedes the record push"
        );
        assert!(
            body.contains("return Err(IommuError::CapacityFull);"),
            "a full record must refuse before any side effect"
        );
    }

    #[test]
    fn map_iova_failed_push_unwinds_the_live_translation() {
        let src = read_anchor("kernel/src/iommu/mod.rs");
        let body = member_body(
            &src,
            "#[cfg(feature = \"iommu-program\")]\n    pub fn map_iova(",
        );
        // If the push still fails, the hardware leg unwinds -- Re-aim
        // (w25-dma-atomicity, F-DMA-1): leaf unmap -> fence -> invalidate
        // moved into the shared `unwind_installed_range` teardown; the
        // `!recorded` arm delegates and maps the clean/dirty verdict
        // onto the typed error. Never programmed without a record.
        let unwind = pos(body, "if !recorded");
        let tail = &body[unwind..];
        let delegate = pos(tail, "unwind_installed_range");
        let err = pos(tail, "IommuError::CapacityFull");
        assert!(
            delegate < err,
            "failed-push unwind must teardown before the error"
        );
        assert!(
            tail.contains("IommuError::TranslationResidue"),
            "a dirty unwind must surface the quarantine error"
        );
        let belt = member_body(&src, "fn unwind_installed_range(");
        let unmap = pos(belt, "unmap_domain_range");
        let fence = pos(belt, "fence(core::sync::atomic::Ordering::SeqCst)");
        let flush = pos(belt, "flush_domain");
        assert!(
            unmap < fence && fence < flush,
            "the unwind path fences between the leaf clear and the invalidate"
        );
    }

    #[test]
    fn domain_mapping_record_is_bounded_and_full_refuses() {
        // Live half of the F-3 pin: the record's bound is real — a push
        // past MAX_DMA_MAPPINGS fails, which is exactly what the
        // pre-check and unwind protect.
        let mut domain =
            DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
        for i in 0..MAX_DMA_MAPPINGS {
            domain
                .mappings
                .push(DmaMapping {
                    iova: Iova(0x1000 * (i as u64 + 1)),
                    hpa: Hpa(0x80_0000 + 0x1000 * i as u64),
                    len: 0x1000,
                    perms: DmaPerms {
                        read: true,
                        write: false,
                    },
                })
                .expect("capacity slot");
        }
        assert!(domain.mappings.is_full());
        assert!(
            domain
                .mappings
                .push(DmaMapping {
                    iova: Iova(0x9000),
                    hpa: Hpa(0x90_0000),
                    len: 0x1000,
                    perms: DmaPerms {
                        read: true,
                        write: false,
                    },
                })
                .is_err(),
            "a full record must refuse — this is the failure map_iova unwinds"
        );
    }

    // ── F-4: real dma_domain_attempt_quarantine ────────────────────────

    #[test]
    fn quarantine_domain_clears_every_sibling_ce_then_flushes() {
        let src = read_anchor("kernel/src/iommu/mod.rs");
        // 35.1: the sequence lives on `clear_domain_contexts` — the
        // shared inner `quarantine_domain` and `quiesce_domain_devices`
        // both delegate to.
        let body = member_body(&src, "fn clear_domain_contexts(");
        // Iterate EVERY assignment on the domain's DID — the faulting
        // device's siblings share the blast radius.
        let iter = pos(body, "entry.domain == domain");
        let clear = pos(body, "quarantine_device_context(root, sid)");
        let flush = pos(body, "flush_domain(self, domain, None)");
        let done = pos(body, "Ok(quiesced)");
        assert!(
            iter < clear && clear < flush && flush < done,
            "quarantine must clear every sibling CE before the domain-scoped invalidate"
        );
    }

    #[test]
    fn quarantine_attempt_borrows_the_manager_and_confirms_containment() {
        let src = read_anchor("kernel/src/cap/space.rs");
        // The iommu-program arm threads the borrowed manager (never
        // re-locks SMOKE_MANAGER) into the real leg.
        let body = member_body(&src, "fn dma_domain_attempt_quarantine(");
        let leg = pos(body, "quarantine_domain(crate::iommu::DmaDomainId(did))");
        let verdict = pos(body, ".is_ok()");
        assert!(
            leg < verdict,
            "containment is confirmed only when the whole quarantine leg proves out"
        );
        // The no-backend arm still fails closed.
        assert!(
            body.contains("#[cfg(not(feature = \"iommu-program\"))]"),
            "the no-backend arm must remain"
        );
        // `dma_domain_process_fault` takes the borrowed manager under
        // iommu-program so the quarantine leg can reach the live units.
        let pf = pos(&src, "pub(crate) fn dma_domain_process_fault(");
        let sig_end = pos(&src[pf..], ") {");
        let sig = &src[pf..pf + sig_end];
        assert!(
            sig.contains("#[cfg(feature = \"iommu-program\")] manager: &crate::iommu::IommuManager"),
            "the fault path must borrow the manager, never re-lock it"
        );
    }

    #[test]
    fn drain_threads_the_borrowed_manager_into_process_fault() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let call = pos(&src, "space.dma_domain_process_fault(");
        let tail = &src[call..];
        let end = pos(tail, ");");
        let args = &tail[..end];
        assert!(
            args.contains("manager,"),
            "drain_unit_faults must pass its borrowed manager into the quarantine path"
        );
    }

    // ── F-5: §5.1 gate reads live runtime IR state ─────────────────────

    #[test]
    fn gate_leg_orders_program_record_verdict_on_live_state() {
        let src = read_anchor("kernel/src/iommu/mod.rs");
        let body = cfg_body(&src, "pub fn attach_gate_program_irte(");
        let cover = pos(body, "covering_unit_index(bdf)");
        let program = pos(body, "program_device_irte(&mut manager, bdf)");
        let verdict = pos(body, "attach_verdict(sid)");
        let unwind = pos(body, "unprogram_device_irte(&mut manager, unit_index, bdf)");
        assert!(
            cover < program && program < verdict && verdict < unwind,
            "the gate must program → record → verdict on the live unit, unwinding on refusal"
        );
    }

    #[test]
    fn program_device_irte_records_the_sid_before_the_write() {
        // m-1 (26.9): the sid record moved BEFORE the volatile writes —
        // a CapacityFull after them orphaned a live, untracked IRTE.
        // The verdict still reads the record (it runs post-program); the
        // pinned invariant is now record → write → fence → invalidate.
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let body = cfg_body(&src, "pub fn program_device_irte(");
        let record = pos(body, "note_sid(sid)");
        let write = pos(body, "write_volatile");
        let fence = pos(body, "fence(Ordering::SeqCst)");
        let iec = pos(body, "iec_invalidate_irte");
        assert!(
            record < write && write < fence && fence < iec,
            "sid record → IRTE write → fence → IEC invalidate — the verdict then reads the record"
        );
    }

    #[test]
    fn cap_attach_orders_policy_live_gate_issuance_program_bookkeeping() {
        let src = read_anchor("kernel/src/cap/space.rs");
        let start = pos(&src, "pub(crate) fn dma_domain_attach_device");
        let tail = &src[start..];
        // coverage → broker policy → live §5.1 gate → issuance →
        // context program → bookkeeping (DID stamp, then the record).
        let policy = pos(tail, "broker.may_be_assigned(&input)");
        let gate = pos(tail, "crate::iommu::attach_gate_program_irte(bdf)");
        let issuance = pos(tail, "issue_dma_attachment(device_id, domain, domain_token)");
        let program = pos(tail, "crate::iommu::attach_and_program_device(iommu_did, bdf)");
        let stamp = pos(tail, "domain.bind_iommu_did(iommu_did.0)");
        let record = pos(tail, "push(attachment_token)");
        assert!(
            policy < gate && gate < issuance && issuance < program,
            "attach order must be policy → live IR gate → issuance → program"
        );
        assert!(
            program < stamp && stamp < record,
            "the DID stamp and attachment record trail the hardware leg"
        );
        // Post-gate failures unwind BOTH the issuance and the gate's
        // IRTE — a denied or half-failed attach leaves no programmed
        // interrupt route behind.
        assert!(tail.contains("unwind_issuance(device_id, domain_token)"));
        assert!(tail.contains("crate::iommu::unprogram_irte_for_attach(irte_lease)"));
    }

    #[test]
    fn live_ir_state_admits_a_legal_first_attach() {
        // The gate's own predicate, exercised on the real IommuIrState:
        // enabled with no recorded sid → refuse; after note_sid (the
        // record program_device_irte writes) → admit. Program → record →
        // verdict is the order F-5 pins.
        let sid: u16 = (0 << 8) | (9 << 3) | 2;
        let mut state = IommuIrState::enabled(&[]).expect("enabled IR state");
        assert!(matches!(
            state.attach_verdict(sid),
            Err(IrAttachDeny::SourceIdNotProgrammed)
        ));
        state.note_sid(sid).expect("record the programmed slot");
        assert!(state.attach_verdict(sid).is_ok());
        // An un-enabled unit refuses regardless.
        let absent = IommuIrState::absent();
        assert!(matches!(
            absent.attach_verdict(sid),
            Err(IrAttachDeny::NotEnabled)
        ));
    }

    // ── F-10: SeqCst fences before invalidate on unmap/quiesce/detach ──

    #[test]
    fn unmap_domain_range_fences_before_the_caller_invalidate() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let body = cfg_body(&src, "pub fn unmap_domain_range(");
        let clear = pos(body, "write_volatile(leaf, 0)");
        let fence = pos(body, "fence(Ordering::SeqCst)");
        assert!(
            clear < fence,
            "cleared leaves must be globally visible before the caller's invalidate"
        );
    }

    #[test]
    fn quarantine_device_context_fences_after_the_ce_clear() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let body = cfg_body(&src, "pub(crate) fn quarantine_device_context(");
        let hi_clear = pos(body, "write_volatile(context.add(ce_index + 1), 0)");
        let fence = pos(body, "fence(Ordering::SeqCst)");
        assert!(
            hi_clear < fence,
            "the not-present CE must be visible before the scoped invalidate"
        );
    }

    #[test]
    fn unprogram_device_context_fences_before_the_domain_invalidate() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let body = cfg_body(&src, "pub fn unprogram_device_context(");
        let clear = pos(body, "quarantine_device_context");
        let irte = pos(body, "unprogram_device_irte(manager");
        let fence = pos(body, "fence(Ordering::SeqCst)");
        let flush = pos(body, "run_invalidate_plan(");
        assert!(
            clear < irte && irte < fence && fence < flush,
            "detach order: CE-clear → IRTE drop → fence → scoped invalidate"
        );
    }

    // ── F-11: unprogram drops the sid record ───────────────────────────

    #[test]
    fn unprogram_irte_clears_present_then_binding_then_record() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let body = cfg_body(&src, "fn unprogram_device_irte(");
        let lo = pos(body, "index as usize * 2), 0");
        let hi = pos(body, "index as usize * 2 + 1), 0");
        let fence = pos(body, "fence(Ordering::SeqCst)");
        let forget = pos(body, "forget_sid(sid)");
        assert!(
            lo < hi && hi < fence && fence < forget,
            "IRTE lo → hi → fence → sid record drop"
        );
    }

    #[test]
    fn forget_sid_drops_the_claim_and_reprogram_restores_it() {
        let sid: u16 = (0 << 8) | (9 << 3) | 2;
        let mut state = IommuIrState::enabled(&[sid]).expect("enabled IR state");
        assert!(state.attach_verdict(sid).is_ok());
        // Unprogram: the record drops — the gate no longer reads a stale
        // "programmed" claim for a slot the hardware cleared.
        state.forget_sid(sid);
        assert!(!state.sid_programmed(sid));
        assert!(matches!(
            state.attach_verdict(sid),
            Err(IrAttachDeny::SourceIdNotProgrammed)
        ));
        // Re-attach re-programs + re-records — the gate passes again.
        state.note_sid(sid).expect("re-record on re-attach");
        assert!(state.attach_verdict(sid).is_ok());
    }
}
