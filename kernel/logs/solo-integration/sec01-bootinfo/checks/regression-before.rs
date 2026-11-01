//! SEC-01 / F-BH2-7: the producer must initialize BootInfo before borrowing it.
//! The real shared definition is used, rather than the PMM harness facade.
#[path = "../../../../shared/src/boot_info.rs"]
mod production;

#[test]
fn bootloader_initializes_storage_before_borrowing_boot_info_fields() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = std::fs::read_to_string(root.join("bootloader/src/main.rs")).unwrap();
    let compact: String = source.split_whitespace().collect();
    assert!(
        !compact.contains("&mut*(boot_info_physas*mutBootInfo)"),
        "F-BH2-7: a BootInfo reference is formed over uninitialized firmware pages"
    );
    let storage = compact.find("as*mutMaybeUninit<BootInfo>").unwrap();
    let initialized = compact.find("BootInfo::initialize_in(").unwrap();
    let first_field_use = compact.find("boot_info.add_reserved(").unwrap();
    assert!(storage < initialized && initialized < first_field_use);
}
