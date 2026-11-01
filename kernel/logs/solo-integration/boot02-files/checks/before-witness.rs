//! BOOT-02: reject file metadata before allocation and consume the complete file.

#[test]
fn bootloader_uses_bounded_loading_instead_of_unchecked_preallocation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = std::fs::read_to_string(root.join("bootloader/src/main.rs")).unwrap();
    let compact: String = source.split_whitespace().collect();
    assert!(
        !compact.contains("alloc::vec![0u8;file_size]"),
        "F-BH2-6: firmware file size reaches an unbounded allocation"
    );
    assert!(compact.contains("file_load::load_bounded("));
    for cap in ["MAX_KERNEL_BYTES", "MAX_INITRD_BYTES", "MAX_INITRAMFS_BYTES"] {
        assert!(source.contains(cap));
    }
}
