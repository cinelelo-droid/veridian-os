//! VirtIO-PCI transport fuzz target driving the REAL kernel code:
//!   * `virtio/transport.rs`: `VirtioPciDevice::parse_capabilities` (device
//!     config space), `mmio_bar`, `compute_notify_offset`, `checked_mmio_addr`
//!   * `virtio/msix.rs`: MSI-X decode -> `table_grant_len`,
//!     `table_entry_in_grant`
//!   * `virtio/queue_gate.rs`: the SYS_VIRTIO_SETUP_QUEUE / SYS_VIRTIO_NOTIFY
//!     gates (`mmio_within_grant`, `index_selectable`,
//!     `validate_queue_setup`, `notify_target`) over a real
//!     `DmaDomainAuthority`
//!
//! The glue below follows `kernel/src/syscall/mod.rs` SYS_VIRTIO_SETUP_QUEUE
//! (pci-program arm) step by step, with the MMIO reads replaced by fuzzed
//! device facts. Untrusted inputs: the 256-byte config dump (device), the
//! device-reported num_queues / queue max / queue_notify_off (device), the
//! BAR grant length, and the syscall registers (ring-3 driver).
//!
//! Input layout:
//!   data[0..256]   PCI config dump (zero-padded), exactly what
//!                  `ecam::read_config_dump` hands the parser
//!   data[256..]    facts, LE, zero when absent:
//!     +0  u16 num_queues        +2  u16 device queue max
//!     +4  u16 queue_notify_off  +6  u64 BAR grant length (0 -> 0x4000)
//!     +14 u64 rsi (queue index) +22 u64 rdx (size)
//!     +30 u64 r10 (desc iova)   +38 u64 r8 (avail iova)  +46 u64 r9 (used)
//!     +54 u16 pre-armed queue bitmask
//!     +56 u64 notify rsi        +64 u8 MSI-X grant BAR
//!     +65 u64 MSI-X grant len   +73 u16 MSI-X entry   +75 u64 MSI-X BAR size
//!
//! The old model-only corpus (raw config blobs, cap ptr at 0x34) is kept
//! verbatim: it is a valid prefix of this layout.
#![no_main]

use libfuzzer_sys::fuzz_target;
use phase4_fuzz::pci::device::Bdf;
use phase4_fuzz::platform::broker::authority::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId, DmaDomainToken,
    DmaPermissions, MemoryDomainId,
};
use phase4_fuzz::virtio::handoff::MAX_DEVICE_RANGES;
use phase4_fuzz::virtio::msix;
use phase4_fuzz::virtio::queue_gate::{self as gate, ArmedQueue, MAX_TRACKED_QUEUES, QueueSetupArgs};
use phase4_fuzz::virtio::transport::*;

struct Facts<'a>(&'a [u8]);
impl Facts<'_> {
    fn bytes<const N: usize>(&self, off: usize) -> [u8; N] {
        let mut b = [0u8; N];
        for (i, x) in b.iter_mut().enumerate() {
            *x = self.0.get(off + i).copied().unwrap_or(0);
        }
        b
    }
    fn u8(&self, off: usize) -> u8 {
        self.bytes::<1>(off)[0]
    }
    fn u16(&self, off: usize) -> u16 {
        u16::from_le_bytes(self.bytes(off))
    }
    fn u64(&self, off: usize) -> u64 {
        u64::from_le_bytes(self.bytes(off))
    }
}

/// Same shape as r01a-host `virtio_tests::handoff::create_mock_authority`:
/// RW [0x1000_0000, +64K), device-read-only [0x2000_0000, +4K).
fn authority() -> DmaDomainAuthority<MAX_DEVICE_RANGES> {
    let dom = DmaDomainToken::new(DmaDomainId::new(1).unwrap(), DmaDomainGeneration::initial());
    let att = DeviceAttachmentToken::new(
        DeviceAttachmentId::new(1).unwrap(),
        DeviceAttachmentGeneration::initial(),
        DeviceAttachmentGeneration::initial(),
        dom,
        DeviceIdentity::new(1, 1).unwrap(),
    );
    let mut a =
        DmaDomainAuthority::new_for_test(MemoryDomainId::allocate().unwrap(), dom, att).unwrap();
    a.add_range(0x1000_0000, 0x10000, DmaPermissions { read: true, write: true }, DmaBufferKind::Pinned)
        .unwrap();
    a.add_range(0x2000_0000, 0x1000, DmaPermissions::DEVICE_READ, DmaBufferKind::Pinned).unwrap();
    a
}

fn caps(d: &VirtioPciDevice) -> [Option<VirtioPciCap>; 4] {
    [d.common_cfg, d.notify_cfg, d.isr_cfg, d.device_cfg]
}

fuzz_target!(|data: &[u8]| {
    let mut cfg = [0u8; 256];
    let n = data.len().min(256);
    cfg[..n].copy_from_slice(&data[..n]);
    let f = Facts(data.get(256..).unwrap_or(&[]));

    let bdf = Bdf { segment: 0, bus: 0, device: 4, function: 0 };
    let device_id = u16::from_le_bytes([cfg[2], cfg[3]]);

    // Non-virtio vendor is refused before touching config space.
    let mut other = VirtioPciDevice::new(bdf, 0x8086, device_id);
    assert_eq!(other.parse_capabilities(&cfg), Err(TransportError::NotVirtioDevice));
    // Short config space is refused.
    let mut short = VirtioPciDevice::new(bdf, VIRTIO_PCI_VENDOR_ID, device_id);
    assert_eq!(short.parse_capabilities(&cfg[..255]), Err(TransportError::InvalidCapList));

    // ── capability parse (device-controlled bytes) ──────────────────────
    let mut dev = VirtioPciDevice::new(bdf, VIRTIO_PCI_VENDOR_ID, device_id);
    let parsed = dev.parse_capabilities(&cfg);
    // Deterministic: a second parse of the same dump agrees exactly.
    let mut again = VirtioPciDevice::new(bdf, VIRTIO_PCI_VENDOR_ID, device_id);
    assert_eq!(again.parse_capabilities(&cfg), parsed);
    assert_eq!(again, dev);
    if u16::from_le_bytes([cfg[6], cfg[7]]) & (1 << 4) == 0 {
        assert_eq!(parsed, Err(TransportError::InvalidCapList));
    }
    match parsed {
        Ok(()) => {}
        Err(TransportError::InvalidBarIndex(b)) => {
            assert!(b > MAX_PCI_BAR_INDEX);
            return;
        }
        Err(TransportError::InvalidCapList) => return,
        Err(e) => panic!("unexpected parse error {e:?}"),
    }
    for cap in caps(&dev).into_iter().flatten() {
        assert!(cap.bar <= MAX_PCI_BAR_INDEX, "recorded cap names BAR {}", cap.bar);
        assert!(!matches!(cap.cap_type, VirtioPciCapType::Unknown(_) | VirtioPciCapType::PciCfg));
    }
    assert!(dev.common_cfg.is_none_or(|c| c.cap_type == VirtioPciCapType::CommonCfg));
    assert!(dev.notify_cfg.is_none_or(|c| c.cap_type == VirtioPciCapType::NotifyCfg));
    if let Some(m) = dev.msix {
        assert_eq!(cfg[m.cap_offset as usize], msix::PCI_CAP_ID_MSIX, "msix cap_offset");
        assert!(m.table_bir <= 7 && m.table_offset & 7 == 0 && m.pba_offset & 7 == 0);
        assert!((1..=2048).contains(&m.table_entries()));
    }

    // ── single-BAR rule ─────────────────────────────────────────────────
    match dev.mmio_bar() {
        Ok(b) => {
            for cap in caps(&dev).into_iter().flatten() {
                assert_eq!(cap.bar, b, "mmio_bar accepted divergent cap BARs");
            }
        }
        Err(_) => {
            // register_device refuses such a device; nothing below runs.
            return;
        }
    }

    // ── SYS_VIRTIO_SETUP_QUEUE glue (syscall/mod.rs, pci-program arm) ───
    let common = dev.common_cfg.expect("mmio_bar Ok implies common_cfg");
    let bar_len = match f.u64(6) {
        0 => 0x4000,
        v => v,
    };
    let common_ok = gate::mmio_within_grant(u64::from(common.offset), gate::COMMON_CFG_EXTENT, bar_len);
    assert_eq!(
        common_ok,
        u64::from(common.offset) + gate::COMMON_CFG_EXTENT <= bar_len,
        "common_cfg grant check"
    );
    if !common_ok {
        return;
    }
    let num_queues = f.u16(0);
    let rsi = f.u64(14);
    let selectable = gate::index_selectable(rsi, num_queues);
    assert_eq!(selectable, rsi < u64::from(num_queues) && rsi < MAX_TRACKED_QUEUES as u64);
    let device_max = if selectable { f.u16(2) } else { 0 };
    let auth = authority();
    let mut queues: [Option<ArmedQueue>; MAX_TRACKED_QUEUES] = [None; MAX_TRACKED_QUEUES];
    let prearm = f.u16(54);
    for (i, q) in queues.iter_mut().enumerate() {
        if prearm & (1 << i) != 0 {
            *q = Some(ArmedQueue { notify_offset: 0x100 + 4 * i as u64, size: 8 });
        }
    }
    let args = QueueSetupArgs {
        queue_index: rsi,
        queue_size: f.u64(22),
        desc_iova: f.u64(30),
        avail_iova: f.u64(38),
        used_iova: f.u64(46),
    };
    if let Ok(v) = gate::validate_queue_setup(&auth, num_queues, device_max, &queues, &args) {
        assert!(v.index < num_queues && usize::from(v.index) < MAX_TRACKED_QUEUES);
        assert_eq!(u64::from(v.index), rsi);
        assert!(queues[usize::from(v.index)].is_none(), "re-armed an armed queue");
        assert!(v.size.is_power_of_two() && v.size <= device_max);
        assert_eq!(u64::from(v.size), args.queue_size);
        assert!(v.desc_iova % 16 == 0 && v.avail_iova % 2 == 0 && v.used_iova % 4 == 0);
        let (dl, al, ul) = gate::ring_extents(v.size).unwrap();
        assert!(auth.authorize(v.desc_iova, dl, DmaPermissions::DEVICE_READ).is_ok());
        assert!(auth.authorize(v.avail_iova, al, DmaPermissions::DEVICE_READ).is_ok());
        assert!(auth.authorize(v.used_iova, ul, DmaPermissions::DEVICE_WRITE).is_ok());

        // Device answers setup_queue with its queue_notify_off.
        let qno = f.u16(4);
        if let Ok((bar, off)) = dev.compute_notify_offset(qno) {
            let notify = dev.notify_cfg.unwrap();
            assert_eq!(bar, notify.bar);
            let mult = u64::from(notify.notify_off_multiplier.unwrap_or(0));
            assert_eq!(off, u64::from(notify.offset) + u64::from(qno) * mult);
            if gate::mmio_within_grant(off, gate::NOTIFY_REG_WIDTH, bar_len) {
                assert!(off + gate::NOTIFY_REG_WIDTH <= bar_len);
                // setup_queue_epilogue -> handoff::mark_queue_armed
                queues[usize::from(v.index)] = Some(ArmedQueue { notify_offset: off, size: v.size });
                let addr = checked_mmio_addr(0xFEB0_0000, off);
                assert!(addr.is_ok());
            }
        } else {
            assert!(dev.notify_cfg.is_none());
        }
    }

    // ── SYS_VIRTIO_NOTIFY gate ──────────────────────────────────────────
    let nrsi = f.u64(56);
    match gate::notify_target(&queues, nrsi) {
        Ok((idx, off)) => {
            assert_eq!(u64::from(idx), nrsi);
            assert_eq!(queues[usize::from(idx)].map(|q| q.notify_offset), Some(off));
        }
        Err(_) => {
            assert!(usize::try_from(nrsi).ok().and_then(|i| queues.get(i)).copied().flatten().is_none());
        }
    }

    // ── MSI-X placement policy (device-claimed table geometry) ──────────
    if let Some(m) = dev.msix {
        let bar_size = f.u64(75);
        if let Some(len) = msix::table_grant_len(&m, bar_size) {
            assert!(len % 4096 == 0 && len <= bar_size && len >= msix::table_bytes_needed(&m));
        }
        let grant_bar = f.u8(64);
        let grant_len = f.u64(65);
        let entry = f.u16(73);
        if let Ok(off) = msix::table_entry_in_grant(&m, grant_bar, grant_len, entry) {
            assert!(entry < m.table_entries());
            assert_eq!(m.table_bir, grant_bar);
            assert!(off.checked_add(16).is_some_and(|e| e <= grant_len));
            assert_eq!(off, u64::from(m.table_offset) + 16 * u64::from(entry));
        }
    }
});
