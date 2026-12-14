use crate::arch::x86_64::interrupts;

#[path = "../../../src/arch/x86_64/io_bitmap.rs"]
mod io_bitmap;

#[path = "../../../src/arch/x86_64/tss.rs"]
mod production_tss;

#[test]
fn revocation_refresh_clears_stale_bitmap_bits_and_keeps_remaining_grants() {
    let mut tss = production_tss::TaskStateSegment::new();
    tss.enable_port(0x2A0);
    tss.enable_port(0x2A1);
    tss.iopb_end = 0;

    tss.replace_ioport_ranges(&[(0x2A1, 0x2A1), (0, 0), (0, 0), (0, 0)]);

    assert!(!tss.io_port_is_enabled(0x2A0));
    assert!(tss.io_port_is_enabled(0x2A1));
    assert_eq!(tss.iopb_end, 0xff);
}

#[test]
fn revocation_refresh_blocks_every_port_when_no_grant_remains() {
    let mut tss = production_tss::TaskStateSegment::new();
    tss.enable_port(0x3F8);

    tss.replace_ioport_ranges(&[(0, 0); 4]);

    assert!(!tss.io_port_is_enabled(0x3F8));
    assert_eq!(tss.iopb_end, 0xff);
}
