//! Guards the real BSP bootstrap ordering that caused the observed #PF.
//! Runtime readback is exercised separately by the native IRQ probe.
#[cfg(test)]
mod tests {
    const INIT: &str = include_str!("../../../src/mm/mod.rs");

    #[test]
    fn bsp_registration_is_after_apic_maps_and_before_runtime_map_users() {
        let direct = INIT.find("vmm.setup_direct_map(total_physical);").unwrap();
        let lapic = INIT
            .find("vmm.map_page_no_flush(lapic_virt, lapic_phys, mmio_flags)")
            .unwrap();
        let ioapic = INIT
            .find("vmm.map_page_no_flush(ioapic_virt, ioapic_phys, mmio_flags)")
            .unwrap();
        let propagate = INIT.find("vmm::propagate_kernel_half();").unwrap();
        let registrations: Vec<_> = INIT
            .match_indices("tlb::register_online_cpu(")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            registrations.len(),
            2,
            "preserve logical and raw APIC branches"
        );
        assert!(direct < lapic && lapic < ioapic);
        for position in registrations {
            assert!(
                ioapic < position,
                "BSP registration must not read LAPIC before its mapping exists"
            );
            assert!(
                position < propagate,
                "register before normal shared kernel mapping users"
            );
        }
        assert!(
            INIT.contains("tlb::current_apic_id() as usize"),
            "keep real raw APIC identity"
        );
        assert!(
            INIT.contains("LogicalCpuId::BSP"),
            "keep the logical-topology branch"
        );
    }
}
