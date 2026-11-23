#[path = "../../../src/arch/x86_64/tss.rs"]
mod production_tss;

#[test]
fn revocation_refresh_clears_stale_bitmap_bits_and_keeps_remaining_grants() {
    let mut tss = production_tss::TaskStateSegment::new();
    tss.enable_port(0x2A0);
    tss.enable_port(0x2A1);

    tss.replace_ioport_ranges(&[(0x2A1, 0x2A1), (0, 0), (0, 0), (0, 0)]);

    assert!(!tss.io_port_is_enabled(0x2A0));
    assert!(tss.io_port_is_enabled(0x2A1));
}

#[test]
fn revocation_refresh_blocks_every_port_when_no_grant_remains() {
    let mut tss = production_tss::TaskStateSegment::new();
    tss.enable_port(0x3F8);

    tss.replace_ioport_ranges(&[(0, 0); 4]);

    assert!(!tss.io_port_is_enabled(0x3F8));
}

#[test]
fn revocation_refresh_ignores_inverted_ranges_and_reserved_empty_sentinel() {
    let mut tss = production_tss::TaskStateSegment::new();
    tss.enable_port(0);
    tss.enable_port(0x20);
    tss.enable_port(0x21);

    // (0, 0) is the empty-slot sentinel, not a grant for port zero. An
    // inverted range must fail closed rather than wrapping through the bitmap.
    tss.replace_ioport_ranges(&[(0x20, 0x10), (0, 0), (0xFFFF, 0xFFFF), (0, 0)]);

    assert!(!tss.io_port_is_enabled(0));
    assert!(!tss.io_port_is_enabled(0x20));
    assert!(!tss.io_port_is_enabled(0x21));
    assert!(tss.io_port_is_enabled(0xFFFF));
}

#[test]
fn revocation_refresh_unions_overlaps_and_repeated_rebuilds_leave_no_stale_bits() {
    let mut tss = production_tss::TaskStateSegment::new();
    tss.enable_port(0xFFFF);
    tss.enable_port(0x100);

    let ranges = [(0x10, 0x18), (0x14, 0x20), (0x10, 0x18), (0, 0)];
    tss.replace_ioport_ranges(&ranges);
    tss.replace_ioport_ranges(&ranges);

    for port in 0x10..=0x20 {
        assert!(tss.io_port_is_enabled(port), "port {port:#x}");
    }
    assert!(!tss.io_port_is_enabled(0xF));
    assert!(!tss.io_port_is_enabled(0x21));
    assert!(!tss.io_port_is_enabled(0x100));
    assert!(!tss.io_port_is_enabled(0xFFFF));

    tss.replace_ioport_ranges(&[(0, 0); 4]);
    for port in 0x10..=0x20 {
        assert!(!tss.io_port_is_enabled(port), "stale port {port:#x}");
    }
}

#[test]
fn revocation_refresh_accepts_full_u16_range_without_overflow() {
    let mut tss = production_tss::TaskStateSegment::new();

    tss.replace_ioport_ranges(&[(0, u16::MAX), (0, 0), (0, 0), (0, 0)]);

    for port in [0, 1, 7, 8, 0x3F8, 0xFFF8, u16::MAX] {
        assert!(tss.io_port_is_enabled(port), "port {port:#x}");
    }
    assert_eq!(tss.iopb_end, 0xFF, "IOPB sentinel must remain deny-all");
}
