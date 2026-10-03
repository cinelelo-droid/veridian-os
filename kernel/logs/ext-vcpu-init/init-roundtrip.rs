pub fn init_roundtrip(block: u64, paging: bool) -> (u64, bool) {
    let mut image = seed(block, paging);
    image.evolved.activity = 1;
    image.evolved.pending_debug = 0x1000;
    image.reset_init_delivery();
    let result = restore(&mut image);
    assert_eq!(result, (0, paging));
    unsafe {
        assert_eq!(vmread(VMCS_GUEST_ACTIVITY_STATE).unwrap(), 0);
        assert_eq!(vmread(VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS).unwrap(), 0);
    }
    result
}
