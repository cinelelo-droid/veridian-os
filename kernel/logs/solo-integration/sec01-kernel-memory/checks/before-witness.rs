#[test]
fn complete_kernel_window_is_claimed_before_copy() {
    let root = std::env::var("R01A_HOST_REPO_ROOT").unwrap();
    let source = std::fs::read_to_string(format!("{root}/bootloader/src/main.rs")).unwrap();
    let claim = source.find("kernel_memory::claim_kernel_memory(");
    let copy = source.find("core::ptr::copy_nonoverlapping(kernel_data.as_ptr()").unwrap();
    assert!(claim.is_some_and(|claim| claim < copy),
        "F-BH2-1: kernel bytes are copied without claiming the complete mapped window");
}
