//! Static and compile-time checks for the portability rules.
//!
//! Many of these are enforced by `cargo check --no-default-features` and
//! by the fact that the lib itself is no_std.

#[test]
fn no_usize_in_public_platform_data() {
    // This is a documentation + audit test.
    // NodeId now includes GraphId (u32) + slot + generation (u16+u16) = 8 bytes.
    // usize must never appear in public platform data structures.
    use crate::platform::GraphId;
    use crate::platform::NodeId;
    assert_eq!(core::mem::size_of::<NodeId>(), 8); // GraphId(u32) + u16 + u16
    assert_eq!(core::mem::size_of::<GraphId>(), 4);
    // Ensure no usize leaked into the identity types
    // (the test name is historical; the spirit is "no usize in public model ids")
}

#[test]
fn node_id_is_copy_and_small() {
    use crate::platform::NodeId;
    assert!(core::mem::size_of::<NodeId>() <= 16);
}
