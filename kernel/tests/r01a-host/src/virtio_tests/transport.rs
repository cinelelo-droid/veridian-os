//! Host tests for S2: PCI-VirtIO Transport capability parsing and model.

use crate::pci::device::Bdf;
use crate::virtio::transport::{
    TransportError, VirtioPciCapType, VirtioPciDevice, PCI_CAP_ID_VNDR,
    VIRTIO_PCI_DEVICE_ID_BLOCK, VIRTIO_PCI_DEVICE_ID_BLOCK_TRANSITIONAL, VIRTIO_PCI_VENDOR_ID,
};

fn mock_bdf() -> Bdf {
    Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    }
}

#[test]
fn unknown_vendor_is_rejected_fail_closed() {
    let mut dev = VirtioPciDevice::new(mock_bdf(), 0x8086, 0x1234);
    assert!(!dev.is_virtio_blk());
    let cfg = [0u8; 256];
    assert_eq!(
        dev.parse_capabilities(&cfg),
        Err(TransportError::NotVirtioDevice)
    );
}

#[test]
fn device_id_classification_modern_and_transitional() {
    let dev_modern = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
    assert!(dev_modern.is_virtio_blk());

    let dev_trans = VirtioPciDevice::new(
        mock_bdf(),
        VIRTIO_PCI_VENDOR_ID,
        VIRTIO_PCI_DEVICE_ID_BLOCK_TRANSITIONAL,
    );
    assert!(dev_trans.is_virtio_blk());

    let dev_net = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, 0x1000);
    assert!(!dev_net.is_virtio_blk());
}

#[test]
fn missing_capabilities_status_bit_rejected() {
    let mut dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
    let mut cfg = [0u8; 256];
    // Status at 0x06 has bit 4 = 0
    cfg[0x06] = 0x00;
    cfg[0x07] = 0x00;
    cfg[0x34] = 0x40; // cap_ptr
    assert_eq!(
        dev.parse_capabilities(&cfg),
        Err(TransportError::InvalidCapList)
    );
}

#[test]
fn short_config_space_rejected() {
    let mut dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
    let short_cfg = [0u8; 64];
    assert_eq!(
        dev.parse_capabilities(&short_cfg),
        Err(TransportError::InvalidCapList)
    );
}

#[test]
fn looping_capability_list_terminates_safely() {
    let mut dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
    let mut cfg = [0u8; 256];
    cfg[0x06] = 0x10; // Cap list bit set
    cfg[0x34] = 0x40;

    // Offset 0x40: cap points back to 0x40
    cfg[0x40] = PCI_CAP_ID_VNDR;
    cfg[0x41] = 0x40; // Loop next = 0x40
    cfg[0x42] = 16;
    cfg[0x43] = 1; // CommonCfg

    let res = dev.parse_capabilities(&cfg);
    assert!(res.is_ok());
    assert!(dev.common_cfg.is_some());
}

#[test]
fn capability_walk_golden_vector() {
    let mut dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
    let mut cfg = [0u8; 256];

    // Status: Capabilities list bit enabled (bit 4)
    cfg[0x06] = 0x10;
    cfg[0x07] = 0x00;

    // Cap pointer at 0x34 -> 0x40
    cfg[0x34] = 0x40;

    // Cap 1 at 0x40: CommonCfg (type 1), next = 0x54, BAR = 4, offset = 0x0000, len = 0x0038
    cfg[0x40] = PCI_CAP_ID_VNDR;
    cfg[0x41] = 0x54; // next
    cfg[0x42] = 16;   // len
    cfg[0x43] = 1;    // type 1 (CommonCfg)
    cfg[0x44] = 4;    // BAR 4
    cfg[0x48..0x4C].copy_from_slice(&0x0000_0000u32.to_le_bytes()); // offset 0
    cfg[0x4C..0x50].copy_from_slice(&0x0000_0038u32.to_le_bytes()); // length 56

    // Cap 2 at 0x54: NotifyCfg (type 2), next = 0x68, BAR = 4, offset = 0x1000, len = 0x1000, mult = 2
    cfg[0x54] = PCI_CAP_ID_VNDR;
    cfg[0x55] = 0x68; // next
    cfg[0x56] = 20;   // len
    cfg[0x57] = 2;    // type 2 (NotifyCfg)
    cfg[0x58] = 4;    // BAR 4
    cfg[0x5C..0x60].copy_from_slice(&0x0000_1000u32.to_le_bytes()); // offset 0x1000
    cfg[0x60..0x64].copy_from_slice(&0x0000_1000u32.to_le_bytes()); // length 0x1000
    cfg[0x64..0x68].copy_from_slice(&2u32.to_le_bytes());          // multiplier 2

    // Cap 3 at 0x68: IsrCfg (type 3), next = 0x78, BAR = 4, offset = 0x0800, len = 0x0001
    cfg[0x68] = PCI_CAP_ID_VNDR;
    cfg[0x69] = 0x78; // next
    cfg[0x6A] = 16;   // len
    cfg[0x6B] = 3;    // type 3 (IsrCfg)
    cfg[0x6C] = 4;    // BAR 4
    cfg[0x70..0x74].copy_from_slice(&0x0000_0800u32.to_le_bytes()); // offset 0x0800
    cfg[0x74..0x78].copy_from_slice(&0x0000_0001u32.to_le_bytes()); // length 1

    // Cap 4 at 0x78: DeviceCfg (type 4), next = 0x00, BAR = 4, offset = 0x2000, len = 0x0100
    cfg[0x78] = PCI_CAP_ID_VNDR;
    cfg[0x79] = 0x00; // next (end of list)
    cfg[0x7A] = 16;   // len
    cfg[0x7B] = 4;    // type 4 (DeviceCfg)
    cfg[0x7C] = 4;    // BAR 4
    cfg[0x80..0x84].copy_from_slice(&0x0000_2000u32.to_le_bytes()); // offset 0x2000
    cfg[0x84..0x88].copy_from_slice(&0x0000_0100u32.to_le_bytes()); // length 256

    assert!(dev.parse_capabilities(&cfg).is_ok());

    let common = dev.common_cfg.expect("common cfg expected");
    assert_eq!(common.cap_type, VirtioPciCapType::CommonCfg);
    assert_eq!(common.bar, 4);
    assert_eq!(common.offset, 0x0000);
    assert_eq!(common.length, 0x0038);

    let notify = dev.notify_cfg.expect("notify cfg expected");
    assert_eq!(notify.cap_type, VirtioPciCapType::NotifyCfg);
    assert_eq!(notify.bar, 4);
    assert_eq!(notify.offset, 0x1000);
    assert_eq!(notify.length, 0x1000);
    assert_eq!(notify.notify_off_multiplier, Some(2));

    let isr = dev.isr_cfg.expect("isr cfg expected");
    assert_eq!(isr.cap_type, VirtioPciCapType::IsrCfg);
    assert_eq!(isr.bar, 4);
    assert_eq!(isr.offset, 0x0800);
    assert_eq!(isr.length, 1);

    let device = dev.device_cfg.expect("device cfg expected");
    assert_eq!(device.cap_type, VirtioPciCapType::DeviceCfg);
    assert_eq!(device.bar, 4);
    assert_eq!(device.offset, 0x2000);
    assert_eq!(device.length, 256);

    // Test notify offset calculation
    let (bar, off0) = dev.compute_notify_offset(0).unwrap();
    assert_eq!(bar, 4);
    assert_eq!(off0, 0x1000);

    let (bar, off1) = dev.compute_notify_offset(1).unwrap();
    assert_eq!(bar, 4);
    assert_eq!(off1, 0x1002);

    let (bar, off7) = dev.compute_notify_offset(7).unwrap();
    assert_eq!(bar, 4);
    assert_eq!(off7, 0x100E);
}
