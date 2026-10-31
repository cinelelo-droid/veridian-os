//! Phase 26.9 lane (p26/e) — corrective hotfix pins for
//! REVIEW-INTERNAL-CORRECTIVE-2026-09-19 (C-1…m-4).
//!
//! C-1 is a source-shape pin: the host harness has no MMIO model, so the
//! 24.8b physmap regression was invisible to every behavioral pin. The
//! pins here lock the deref path to the physmap-translation shape so the
//! regression cannot return unnoticed.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// C-1: every IOAPIC MMIO dereference must go through the physmap
    /// (`IOAPIC_PHYS + DIRECT_MAP_OFFSET`) — never the raw physical
    /// address. Post-teardown (mm step 4.5) a raw-phys dereference is a
    /// guaranteed #PF, and `ioapic::mask` sits on the every-IRQ ack path.
    #[test]
    fn c1_ioapic_derefs_through_physmap() {
        let src = read_anchor("kernel/src/arch/x86_64/ioapic.rs");
        for needle in [
            "use crate::mm::address::DIRECT_MAP_OFFSET;",
            "pub const IOAPIC_PHYS: u64 = 0xFEC0_0000;",
            "fn ioapic_virt_base(",
            "IOAPIC_PHYS + DIRECT_MAP_OFFSET",
        ] {
            assert!(src.contains(needle), "ioapic.rs missing {needle}");
        }
        // All three dereference sites route through the helper.
        assert!(
            src.matches("ioapic_virt_base()").count() >= 3,
            "configure_irq/mask/unmask must all take the translated base"
        );
        // The raw-physical deref that shipped in 24.8b must not return.
        assert!(
            !src.contains("0xFEC0_0000 as *mut u8"),
            "raw-phys IOAPIC base dereference"
        );
        assert!(
            !src.contains("IOAPIC_PHYS as *mut u8"),
            "raw-phys IOAPIC base dereference"
        );
    }

    /// M-2: IRTE writes are invisible to the interrupt-entry cache until
    /// an IEC invalidation runs through the queued-invalidation
    /// interface (§6.5.2.7-8) — the pin locks in the QI queue, the
    /// IEC + Wait-descriptor submission, and its presence at every IRTE
    /// program/drop site and at IR arm.
    #[test]
    fn m2_irte_writes_ended_by_iec_invalidation() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "fn qi_iec_sync(",
            "fn iec_invalidate_irte(",
            "fn iec_invalidate_global(",
            "encode_qi_iec_index(iidx, 0)",
            "encode_qi_iec_global()",
            "VT_D_IQA_REG",
            "VT_D_IQT_REG",
            "VT_D_IECTL_REG, VTD_IECTL_IM",
            "GSTS_QIES",
            "IommuTableKind::IntelInvQueue",
            "IommuTableKind::IntelInvStatus",
        ] {
            assert!(vtd.contains(needle), "intel_vtd.rs missing {needle}");
        }
        // Every IRTE program/drop path submits the selective invalidate.
        assert!(
            vtd.matches("iec_invalidate_irte(manager, unit_index, index as u16)")
                .count()
                >= 2,
            "program and drop sites must both invalidate the IEC"
        );
        let enc = read_anchor("kernel/src/iommu/intel_encoding.rs");
        for needle in [
            "pub const QI_IEC_TYPE: u64 = 0x4;",
            "pub const QI_WAIT_TYPE: u64 = 0x5;",
            "pub const fn encode_qi_iec_global()",
            "pub const fn encode_qi_iec_index(",
            "pub const fn encode_qi_wait_sw(",
            "pub const fn encode_iqa(",
            "pub const VTD_IECTL_IM",
        ] {
            assert!(enc.contains(needle), "intel_encoding.rs missing {needle}");
        }
        let modrs = read_anchor("kernel/src/iommu/mod.rs");
        assert!(modrs.contains("IntelInvQueue,"));
        assert!(modrs.contains("IntelInvStatus,"));
        let tables = read_anchor("kernel/src/iommu/tables.rs");
        assert!(tables.contains("pub struct IntelInvQueue"));
        assert!(tables.contains("pub intel_invq: Option<IntelInvQueue>"));
    }

    /// m-1: `note_sid` must claim the sid BEFORE the volatile IRTE
    /// writes — a CapacityFull after them left a live, untracked IRTE
    /// (an orphan route nothing could drop).
    #[test]
    fn m1_note_sid_before_irte_writes() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let note = vtd
            .find(".note_sid(sid)")
            .expect("note_sid call missing");
        let write = vtd
            .find("write_volatile(slots.add(index as usize * 2 + 1), hi)")
            .expect("IRTE hi write missing");
        assert!(
            note < write,
            "note_sid must precede the volatile IRTE writes"
        );
    }

    /// m-3: the framebuffer hint must produce a page-aligned window that
    /// covers the declared region — an unaligned GOP base must not fail
    /// `MmioWindow::new` (and kill the whole manifest install); the
    /// covering span (base aligned down, end aligned up) is what gets
    /// mapped.
    #[test]
    fn m3_framebuffer_hint_covers_aligned_span() {
        let main = read_anchor("kernel/src/main.rs");
        for needle in [
            "fb.address & !(mm::address::PAGE_SIZE - 1)",
            ".checked_add(mm::address::PAGE_SIZE - 1)?",
            "Some((base, (end - base).next_power_of_two()))",
        ] {
            assert!(main.contains(needle), "main.rs missing {needle}");
        }
        // The raw unaligned tuple must not return.
        assert!(
            !main.contains("info.framebuffer\n            .map(|fb| (fb.address, fb.size.next_power_of_two()))"),
            "unaligned framebuffer hint shape"
        );
    }

    /// m-2: an AMD-Vi covering unit must not wedge quarantine or detach
    /// — quarantine skips it (no Intel CE exists to clear) and detach
    /// still re-points the assignment to the blocked domain.
    #[test]
    fn m2_amd_units_fall_back_safely() {
        let modrs = read_anchor("kernel/src/iommu/mod.rs");
        // quarantine_domain: no early Err on non-Intel covering units.
        // 35.1: the sequence lives on `clear_domain_contexts` — the
        // shared inner `quarantine_domain`/`quiesce_domain_devices`
        // delegate to.
        let quarantine = modrs
            .find("fn clear_domain_contexts(")
            .expect("clear_domain_contexts missing");
        let flush = modrs[quarantine..]
            .find("intel_vtd::flush_domain")
            .map(|o| quarantine + o)
            .expect("clear_domain_contexts body missing flush");
        let body = &modrs[quarantine..flush];
        assert!(
            !body.contains("return Err(IommuError::UnsupportedIommu)"),
            "quarantine must not wedge on AMD-Vi covering units"
        );
        assert!(
            body.contains("no CE to clear; skipped"),
            "AMD-Vi fallback in quarantine missing"
        );
        // detach: the AMD arm no longer returns UnsupportedIommu — it
        // falls through to set_blocked_domain (denied, not wedged).
        // 34.1: the sequence lives on `IommuManager::detach_and_deprogram`
        // (the free fn delegates to it under SMOKE_MANAGER).
        let detach = modrs
            .find("fn detach_and_deprogram(&mut self,")
            .expect("detach_and_deprogram tail missing");
        let body = &modrs[detach..];
        let amd_arm = body
            .find("IommuBackendKind::AmdVi =>")
            .expect("detach AMD arm missing");
        let arm_end = body[amd_arm..]
            .find("self.set_blocked_domain(bdf)")
            .map(|o| amd_arm + o)
            .expect("set_blocked_domain missing");
        assert!(
            !body[amd_arm..arm_end].contains("UnsupportedIommu"),
            "AMD-Vi detach arm must not return UnsupportedIommu"
        );
        assert!(
            body.contains("assignment blocked"),
            "AMD-Vi detach fallback log missing"
        );
    }

    /// m-4: the SYS_INTERRUPT_BIND dedupe+insert must run under the same
    /// CAP_SPACE hold as the cap liveness recheck — a cap killed in the
    /// reap↔insert window otherwise lands a zombie binding the finished
    /// sweep never revisits (bounded TOCTOU, 16 slots).
    #[test]
    fn m4_bind_insert_atomic_under_cap_space() {
        let sc = read_anchor("kernel/src/syscall/mod.rs");
        let bind = sc
            .find("SYS_INTERRUPT_BIND")
            .expect("SYS_INTERRUPT_BIND arm missing");
        let body = &sc[bind..bind + 12_000.min(sc.len() - bind)];
        // The lock and the liveness recheck exist — `cap_usable` for the
        // registry-backed Notification cap, CDT-edge validity for the
        // non-registry Interrupt cap (its liveness is the edge, as in
        // `irq_ack_allowed`).
        assert!(body.contains("crate::cap::space::CAP_SPACE.lock()"));
        assert!(body.contains("space.cap_usable(&notification_cap)"));
        assert!(body.contains("is_valid_at(interrupt_cap.cdt_node"));
        // Order: CAP_SPACE acquired AFTER the reap, BEFORE the
        // BOUND_INTERRUPTS dedupe+insert (lock order CAP_SPACE →
        // BOUND_INTERRUPTS matches the claim sweep).
        let reap = body.find("reap_dead_bound_interrupts()").unwrap();
        let space_lock = body.find("CAP_SPACE.lock()").unwrap();
        let registry = body.find("BOUND_INTERRUPTS.lock()").unwrap();
        assert!(
            reap < space_lock && space_lock < registry,
            "reap → CAP_SPACE → BOUND_INTERRUPTS order required"
        );
    }
}
