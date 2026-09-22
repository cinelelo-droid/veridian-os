//! Device-arming surface — the `r31_2::host` builder idioms, re-issued
//! for this crate (the host-suite module isn't importable; the
//! sequence here is the same negotiated-BAR/queue bring-up the r31_x
//! pins ride, so a hostile input lands on the identical production
//! state machine).
//!
//! Plus `MockDoor`, the `PtDoor` the cfg-shadow harness builds on:
//! a 256-byte config image the corpus controls, with switchable
//! write-refusal so `DoorRefused` verdicts stay reachable.

use crate::vmm_pt::PtDoor;
use crate::vmm_virtio::guestmem::GuestMem;
use crate::vmm_virtio::pci::{self as vpci, VirtioPciDevice, VirtioPciError};
use crate::vmm_virtio::queue as vq;
use crate::vmm_virtio::vsock::VsockDevice;

/// 2 MiB test RAM — matches r31_2's extent so the >64 KiB indirect
/// bound stays constructible.
pub const RAM_LEN: usize = 0x20_0000;
/// Per-queue size every harness arms.
pub const QMAX: u16 = 8;
/// I/O BAR base.
pub const IO_BASE: u16 = 0xC000;
/// Notify BAR base — decode space only, never mapped.
pub const NOTIFY_BASE: u64 = 0x8000_0000;
/// MSI-X BAR base — inside the RAM image.
pub const MSIX_BASE: u64 = 0x6_0000;
/// Device-cfg blob (length is what decodes).
pub const DEVCFG: &[u8] = &[0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02, 0x03, 0x04];
/// In-RAM buffer GPA for packet/table images.
pub const BUF: u64 = 0x4_0000;
/// Indirect-table GPA.
pub const ITAB: u64 = 0x5_0000;

/// Queue ring geometry inside the RAM image.
#[derive(Clone, Copy, Debug)]
pub struct Geom {
    pub desc: u64,
    pub avail: u64,
    pub used: u64,
}

/// q0 ring geometry.
pub const G0: Geom = Geom {
    desc: 0x1_0000,
    avail: 0x2_0000,
    used: 0x3_0000,
};
/// q1 ring geometry.
pub const G1: Geom = Geom {
    desc: 0x1_1000,
    avail: 0x2_1000,
    used: 0x3_1000,
};
/// q2 ring geometry.
pub const G2: Geom = Geom {
    desc: 0x1_2000,
    avail: 0x2_2000,
    used: 0x3_2000,
};

/// `Geom` for queue `qid` (0..=2).
pub const fn geom(qid: u16) -> Geom {
    match qid {
        0 => G0,
        1 => G1,
        _ => G2,
    }
}

/// A leaked zeroed RAM image of `len` bytes.
pub fn ram_with(len: usize) -> GuestMem<'static> {
    GuestMem::new(Box::leak(vec![0u8; len].into_boxed_slice()))
}

/// The register-write surface both device types expose: I/O-BAR
/// register writes (offset inside the BAR window) and PCI cfg-space
/// writes. `VirtioPciDevice` and `VsockDevice` both carry these
/// (vsock delegates to its pci).
pub trait IoRegs {
    /// `io_write` at common-cfg register `reg` (BAR-relative offset).
    fn iow(&mut self, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError>;
    /// `cfg_write` at config-space `offset`.
    fn cfgw(&mut self, offset: u16, size: u8, v: u32) -> Result<bool, VirtioPciError>;
}

impl<const NQ: usize> IoRegs for VirtioPciDevice<'_, NQ> {
    fn iow(&mut self, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        self.io_write(IO_BASE + reg, size, v)
    }
    fn cfgw(&mut self, offset: u16, size: u8, v: u32) -> Result<bool, VirtioPciError> {
        self.cfg_write(offset, size, v)
    }
}

impl IoRegs for VsockDevice<'_> {
    fn iow(&mut self, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        self.io_write(IO_BASE + reg, size, v)
    }
    fn cfgw(&mut self, offset: u16, size: u8, v: u32) -> Result<bool, VirtioPciError> {
        self.cfg_write(offset, size, v).map(|_| true)
    }
}

/// Program BAR0 (I/O), BAR1 (notify, 64-bit), BAR3 (MSI-X, RAM), then
/// set `PCI_COMMAND.IO|MEM`.
pub fn program_bars(d: &mut impl IoRegs) {
    d.cfgw(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE)).unwrap();
    d.cfgw(vpci::CFG_BAR0 as u16 + 4, 4, NOTIFY_BASE as u32).unwrap();
    d.cfgw(vpci::CFG_BAR0 as u16 + 8, 4, (NOTIFY_BASE >> 32) as u32).unwrap();
    d.cfgw(vpci::CFG_BAR0 as u16 + 12, 4, MSIX_BASE as u32).unwrap();
    d.cfgw(
        vpci::CFG_COMMAND as u16,
        2,
        u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM),
    )
    .unwrap();
}

/// The legal §3.1.1 negotiation: ACK → DRIVER → feature windows →
/// FEATURES_OK → DRIVER_OK.
pub fn negotiate_mask(d: &mut impl IoRegs, lo: u32, hi: u32) {
    d.iow(vpci::REG_DEVICE_STATUS as u16, 1, u32::from(vpci::STATUS_ACKNOWLEDGE))
        .unwrap();
    d.iow(
        vpci::REG_DEVICE_STATUS as u16,
        1,
        u32::from(vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER),
    )
    .unwrap();
    d.iow(vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
    d.iow(vpci::REG_DRIVER_FEATURE as u16, 4, lo).unwrap();
    d.iow(vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
    d.iow(vpci::REG_DRIVER_FEATURE as u16, 4, hi).unwrap();
    d.iow(
        vpci::REG_DEVICE_STATUS as u16,
        1,
        u32::from(vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK),
    )
    .unwrap();
    d.iow(
        vpci::REG_DEVICE_STATUS as u16,
        1,
        u32::from(
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        ),
    )
    .unwrap();
}

/// Program `qid`'s ring registers + `queue_enable = 1`.
pub fn enable_queue(d: &mut impl IoRegs, qid: u16, size: u16, g: Geom) -> Result<(), VirtioPciError> {
    d.iow(vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid))?;
    d.iow(vpci::REG_QUEUE_SIZE as u16, 2, u32::from(size))?;
    d.iow(vpci::REG_QUEUE_DESC as u16, 4, g.desc as u32)?;
    d.iow(vpci::REG_QUEUE_DESC as u16 + 4, 4, (g.desc >> 32) as u32)?;
    d.iow(vpci::REG_QUEUE_AVAIL as u16, 4, g.avail as u32)?;
    d.iow(vpci::REG_QUEUE_AVAIL as u16 + 4, 4, (g.avail >> 32) as u32)?;
    d.iow(vpci::REG_QUEUE_USED as u16, 4, g.used as u32)?;
    d.iow(vpci::REG_QUEUE_USED as u16 + 4, 4, (g.used >> 32) as u32)?;
    d.iow(vpci::REG_QUEUE_ENABLE as u16, 2, 1)
}

/// Write a 16-byte descriptor-table entry at `table + index*16`.
pub fn put_desc(m: &mut GuestMem, table: u64, index: u16, addr: u64, len: u32, flags: u16, next: u16) {
    m.copy_in(
        table + u64::from(index) * vq::DESC_ENTRY_BYTES,
        &vq::encode_desc(addr, len, flags, next),
    )
    .unwrap();
}

/// Write descriptor `index` of geometry `g`'s direct table.
pub fn put_gdesc(m: &mut GuestMem, g: Geom, index: u16, addr: u64, len: u32, flags: u16, next: u16) {
    put_desc(m, g.desc, index, addr, len, flags, next);
}

/// Driver-post a chain head: `avail.ring[slot] = head`, `avail.idx = idx`.
pub fn post_avail(m: &mut GuestMem, g: Geom, slot: u16, head: u16, idx: u16) {
    m.write_obj_unaligned::<u16>(g.avail + 4 + u64::from(slot) * 2, head)
        .unwrap();
    m.write_obj_unaligned::<u16>(g.avail + 2, idx).unwrap();
}

/// A `PtDoor` whose config reads come from a corpus-controlled 256-byte
/// image; command/MSI-X writes are journaled, and either write door can
/// be armed to refuse (hostile door → `DoorRefused` verdict path).
pub struct MockDoor {
    /// The 256-byte config image `device_cfg_read` serves.
    pub img: [u8; 256],
    /// COMMAND door writes seen (masked `0x0407` values).
    pub command_writes: Vec<u16>,
    /// MSI-X `msg_ctrl` door writes seen `(offset, mc)`.
    pub msix_writes: Vec<(u16, u32)>,
    /// When set, `device_cfg_write_command` returns `Err(1)`.
    pub refuse_command: bool,
    /// When set, `device_cfg_write_msix_mc` returns `Err(1)`.
    pub refuse_msix: bool,
}

impl MockDoor {
    /// A door serving `img`; writes accepted.
    pub fn new(img: [u8; 256]) -> Self {
        MockDoor {
            img,
            command_writes: Vec::new(),
            msix_writes: Vec::new(),
            refuse_command: false,
            refuse_msix: false,
        }
    }
}

impl PtDoor for MockDoor {
    fn device_cfg_read(&mut self, offset: u16) -> Result<u32, u64> {
        let o = offset as usize;
        if o + 4 > self.img.len() {
            return Err(1);
        }
        Ok(u32::from_le_bytes(self.img[o..o + 4].try_into().unwrap()))
    }

    fn device_cfg_write_command(&mut self, command: u16) -> Result<(), u64> {
        if self.refuse_command {
            return Err(1);
        }
        self.command_writes.push(command);
        Ok(())
    }

    fn device_cfg_write_msix_mc(&mut self, offset: u16, mc: u32) -> Result<(), u64> {
        if self.refuse_msix {
            return Err(1);
        }
        self.msix_writes.push((offset, mc));
        Ok(())
    }

    // The remaining door verbs are off-surface for config writes; they
    // answer a typed refusal, never a panic.
    fn interrupt_msi_bind(&mut self, _: u64, _: u64, _: u64, _: u64) -> Result<(u32, u32), u64> {
        Err(1)
    }
    fn gmem_map_iomem(&mut self, _: u64, _: u64, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn gmem_unmap(&mut self, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn dma_domain_create(&mut self, _: u64) -> Result<u64, u64> {
        Err(1)
    }
    fn dma_map(&mut self, _: u64, _: u64, _: u64, _: u64, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn dma_unmap(&mut self, _: u64, _: u64, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn dma_attach(&mut self, _: u64, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn dma_detach(&mut self, _: u64, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn dma_quiesce(&mut self, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn interrupt_bind(&mut self, _: u64, _: u64, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn irq_ack(&mut self, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn vm_inject(&mut self, _: u8) -> Result<(), u64> {
        Err(1)
    }
    fn frame_free(&mut self, _: u64) -> Result<(), u64> {
        Err(1)
    }
    fn anchor_revoke(&mut self, _: u64) -> Result<(), u64> {
        Err(1)
    }
}
