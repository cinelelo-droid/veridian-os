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
}
