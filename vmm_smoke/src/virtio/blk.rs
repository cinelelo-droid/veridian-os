//! virtio-blk device model — spec §5.2 (lane `w11-virtio-blk`,
//! `docs/adr/W11_VIRTIO_BLK.md`).
//!
//! One requestq (queue 0; `VIRTIO_BLK_F_MQ` is never offered), the
//! §5.2.4 config image, and the §5.2.6.4 request state machine on top
//! of the 31.1 PCI transport and the split-virtqueue engine — no
//! second virtqueue implementation exists here.
//!
//! Offered device features: [`VIRTIO_BLK_F_FLUSH`] only, so `IN`,
//! `OUT`, `FLUSH`, and `GET_ID` are the legal request types. Every
//! spec-assigned type behind an unoffered feature (`GET_LIFETIME`,
//! `DISCARD`, `WRITE_ZEROES`, `SECURE_ERASE`, the zoned family) and
//! every unassigned type value is a routed protocol violation: a
//! named [`BlkError`] plus `DEVICE_NEEDS_RESET` — the same two-class
//! split the hostile suite pins on the console/vsock models (routed
//! violations latch; unroutable accesses pass through as transport
//! errors with the device clean). Backend execution failures are the
//! other class: the chain completes with `VIRTIO_BLK_S_IOERR` in its
//! status byte.
//!
//! The disk itself is the caller's through [`BlkBackend`] — a
//! `capacity` in 512-byte sectors plus sector-granular read/write/
//! flush. The K leg binds a generated scratch image (provenance:
//! zero + `0x55AA` MBR signature + an ASCII tag; ADR §decision);
//! host pins bind arrays.
//!
//! `no_std`, `forbid(unsafe_code)`, no alloc — request data streams
//! descriptor-by-descriptor in sector-size chunks through a stack
//! bounce buffer; nothing here prints. Evidence class H (host pins
//! `r_w11_virtio_blk`); the guest probe leg is attempted verbatim in
//! `kernel/logs/w11-virtio-blk/` or parked with its blocker named in
//! `docs/tracku/W11_VIRTIO_BLK.md`.

#![forbid(unsafe_code)]

use super::guestmem::{GuestMem, MemError};
use super::pci::{InjectDecision, VirtioPciDevice, VirtioPciError};
use super::queue::{AvailChain, TableKind, ValidatedDesc, VirtqError};

/// virtio device id for block (spec §5.2).
pub const VIRTIO_DEV_BLK: u16 = 2;
/// Non-transitional PCI device id (`0x1040 + virtio id`).
pub const BLK_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_BLK;
/// PCI class code in the transport's `{class,subclass,prog_if}` packing:
/// mass storage / SCSI — what QEMU exposes for virtio-blk.
pub const BLK_CLASS: u32 = 0x01_00_00;

/// Queue count — the single requestq (no MQ feature, no controlq).
pub const BLK_NQ: usize = 1;
/// Queue index of the requestq.
pub const Q_REQ: u16 = 0;

/// `VIRTIO_BLK_T_IN` — device-to-driver sector read.
pub const REQ_IN: u32 = 0;
/// `VIRTIO_BLK_T_OUT` — driver-to-device sector write.
pub const REQ_OUT: u32 = 1;
/// `VIRTIO_BLK_T_FLUSH` — volatile-writecache flush.
pub const REQ_FLUSH: u32 = 4;
/// `VIRTIO_BLK_T_GET_ID` — serial-number string into the data buffer.
pub const REQ_GET_ID: u32 = 8;

/// `VIRTIO_BLK_F_FLUSH` (bit 9) — the FLUSH request type exists.
pub const VIRTIO_BLK_F_FLUSH: u64 = 1 << 9;

/// Every per-device feature this model offers.
pub const BLK_FEATURES: u64 = VIRTIO_BLK_F_FLUSH;

/// `virtio_blk_config` byte length (spec §5.2.4), the no-MQ layout:
/// `{capacity: u64, size_max: u32, seg_max: u32, geometry:
/// {cylinders: u16, heads: u8, sectors: u8}, blk_size: u32, topology:
/// {physical_block_exp: u8, alignment_offset: u8, min_io_size: u16,
/// opt_io_size: u32}, writeback: u8, unused0: u8, num_queues: u16}`.
/// Every field except `capacity` is only meaningful behind a feature
/// this model never offers, so they are constant zeros.
pub const BLK_CFG_LEN: usize = 36;

/// On-the-wire sector size (virtio-blk is always 512-byte units; the
/// logical `blk_size` field exists only under `VIRTIO_BLK_F_BLK_SIZE`,
/// which this model does not offer).
pub const SECTOR_BYTES: u64 = 512;

/// Request-header byte length (§5.2.6.4 `{type, ioprio, sector}`).
pub const REQ_HDR_LEN: u32 = 16;

/// `VIRTIO_BLK_S_OK` — request completed.
pub const STATUS_S_OK: u8 = 0;
/// `VIRTIO_BLK_S_IOERR` — device-side execution failure.
pub const STATUS_S_IOERR: u8 = 1;
/// `VIRTIO_BLK_S_UNSUPP` — defined for spec completeness; unreachable
/// here because unsupported request types are protocol violations.
pub const STATUS_S_UNSUPP: u8 = 2;

/// GET_ID payload size (spec §5.2.6.4.3: a 100-byte serial field).
pub const GET_ID_LEN: usize = 100;

/// Device-cfg image — the §5.2.4 layout with `capacity` live and every
/// feature-gated field zero (the features are never offered, so the
/// fields are spec-dead; a conformant driver never reads them).
#[derive(Debug)]
pub struct BlkDeviceCfg {
    img: [u8; BLK_CFG_LEN],
}

impl BlkDeviceCfg {
    /// Build the image: `capacity` in 512-byte sectors, all else zero.
    #[must_use]
    pub const fn new(capacity: u64) -> Self {
        let mut img = [0u8; BLK_CFG_LEN];
        let b = capacity.to_le_bytes();
        img[0] = b[0];
        img[1] = b[1];
        img[2] = b[2];
        img[3] = b[3];
        img[4] = b[4];
        img[5] = b[5];
        img[6] = b[6];
        img[7] = b[7];
        Self { img }
    }

    /// The raw image bytes (what the transport serves at `DEVCFG_OFF`).
    #[must_use]
    pub fn image(&self) -> &[u8; BLK_CFG_LEN] {
        &self.img
    }

    /// `capacity` field (sectors).
    #[must_use]
    pub fn capacity(&self) -> u64 {
        u64::from_le_bytes(self.img[0..8].try_into().unwrap_or([0; 8]))
    }
}

/// The disk itself — sector-granular storage the model serves requests
/// against. Implemented by the leg's generated image and by pin arrays.
/// `sector`/`len` have already been validated (512-multiple, inside
/// `capacity`) before a call lands — a backend may still refuse
/// (`Err(())`) and the chain completes `IOERR`.
pub trait BlkBackend {
    /// Capacity in 512-byte sectors — what the cfg image reports.
    fn capacity(&self) -> u64;
    /// Fill `dst` (`len % 512 == 0`) starting at `sector`.
    fn read(&mut self, sector: u64, dst: &mut [u8]) -> Result<(), ()>;
    /// Write `src` (`len % 512 == 0`) starting at `sector`.
    fn write(&mut self, sector: u64, src: &[u8]) -> Result<(), ()>;
    /// Flush volatile state. The generated image is non-volatile —
    /// `Ok(())` unconditionally.
    fn flush(&mut self) -> Result<(), ()>;
    /// GET_ID payload, up to [`GET_ID_LEN`] bytes (shorter is
    /// zero-padded in the guest buffer).
    fn serial(&self) -> &[u8];
}

/// Named blk-model errors. Transport-layer failures carry the
/// transport's [`VirtioPciError`] through unchanged — including which
/// side of the routed/unroutable line they sit on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlkError {
    /// Transport-layer failure (notify decode, queue engine, MSI-X).
    /// `NEEDS_RESET` state is whatever the transport's own rule latched.
    Transport(VirtioPciError),
    /// The chain held fewer than 2 real descriptors — header + status
    /// is the minimum legal request shape.
    ChainTooShort {
        /// Real descriptor count after the indirect shell is removed.
        descs: usize,
    },
    /// The first real descriptor is not a ≥16-byte device-readable
    /// header (`WRITE` set means the driver declared it
    /// device-writable).
    HeaderBad {
        /// Ring/table index of the offending entry.
        index: u16,
        /// Its `writable` flag.
        writable: bool,
        /// Its byte length.
        len: u32,
    },
    /// The last real descriptor is not device-writable — the status
    /// byte has nowhere to land.
    StatusBad {
        /// Ring/table index of the offending entry.
        index: u16,
        /// Its `writable` flag.
        writable: bool,
    },
    /// A data descriptor's `WRITE` flag contradicts the request
    /// direction: IN/GET_ID fill device-writable buffers, OUT drains
    /// device-readable ones.
    DataDirection {
        /// Ring/table index of the offending entry.
        index: u16,
        /// Its `writable` flag.
        writable: bool,
        /// The request type that ruled the direction.
        req_type: u32,
    },
    /// A request type the spec assigns behind a feature this device
    /// never offered — the driver used an unnegotiated feature
    /// (`GET_LIFETIME`, `DISCARD`, `WRITE_ZEROES`, `SECURE_ERASE`, the
    /// zoned family).
    FeatureNotNegotiated {
        /// The request type value on the wire.
        req_type: u32,
    },
    /// A request type value the spec does not assign at all.
    UnknownType {
        /// The request type value on the wire.
        req_type: u32,
    },
    /// FLUSH carrying data descriptors — the request shape §5.2.6.4.4
    /// does not allow.
    FlushWithData {
        /// Number of data descriptors present.
        descs: usize,
    },
    /// Data payload length is not a multiple of 512.
    DataLenNotMultiple {
        /// The summed data byte count.
        bytes: u64,
    },
    /// `sector + len/512` reaches past `capacity` — a driver contract
    /// violation (the spec's "beyond the end of the device" bound).
    SectorOutOfCapacity {
        /// First sector of the request.
        sector: u64,
        /// Sector count the payload implied.
        sectors: u64,
        /// The device's capacity.
        capacity: u64,
    },
    /// A guest-memory copy failed inside a descriptor the engine had
    /// already bounds-validated — unreachable under a consistent
    /// `GuestMem`, named anyway (never a panic path).
    Payload {
        /// The guest-memory bounds failure.
        source: MemError,
    },
    /// The descriptor overlaps the leg-injected coverage gap — a GPA
    /// range inside `ram_len` that the VMM's memory view does not
    /// back (the linux_leg flat window's index-0 hole). Completing
    /// the request would trust a scratch stand-in, so the chain
    /// fails routed instead.
    MemGap {
        /// Ring/table index of the overlapping entry.
        index: u16,
    },
}

impl core::fmt::Display for BlkError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use BlkError::*;
        let s = match self {
            Transport(_) => "transport error",
            ChainTooShort { .. } => "blk chain shorter than header+status",
            HeaderBad { .. } => "blk header desc malformed",
            StatusBad { .. } => "blk status desc malformed",
            DataDirection { .. } => "blk data desc direction violation",
            FeatureNotNegotiated { .. } => "blk request uses unnegotiated feature",
            UnknownType { .. } => "blk request type unassigned",
            FlushWithData { .. } => "blk FLUSH carries data",
            DataLenNotMultiple { .. } => "blk data length not 512-multiple",
            SectorOutOfCapacity { .. } => "blk sector window past capacity",
            Payload { .. } => "blk payload copy failed",
            MemGap { .. } => "blk desc overlaps unbacked memory gap",
        };
        f.write_str(s)
    }
}

/// Outcome of one chain's service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlkChain {
    /// Head descriptor index (the used-ring `id`).
    pub head: u16,
    /// Validated descriptor count in the chain (shell included).
    pub descs: usize,
    /// The request type served.
    pub req_type: u32,
    /// First sector of the request (0 for FLUSH/GET_ID).
    pub sector: u64,
    /// Data bytes moved (IN/GET_ID: written to guest; OUT: read).
    pub bytes: u64,
    /// The status byte written back.
    pub status: u8,
}

/// Outcome of one service step — `doorbell`/`service` consume at most
/// one chain per call (the transport's convention; the VMM loops until
/// `chain` comes back `None`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlkStep {
    /// The queue that ran (always [`Q_REQ`] — one queue exists).
    pub qid: u16,
    /// The consumed chain, or `None` when nothing was posted.
    pub chain: Option<BlkChain>,
    /// The interrupt decision the completion produced (`None` =
    /// suppressed by EVENT_IDX/NO_INTERRUPT, or no chain ran). The VMM
    /// owns the actual `SYS_VM_INJECT_INTERRUPT` call.
    pub irq: Option<InjectDecision>,
}

/// The virtio-blk model: the transport core plus the §5.2.6.4 request
/// state machine. PCI config, negotiation, I/O BAR decode, doorbell
/// dispatch and MSI-X are all the 31.1 transport's; this type adds the
/// block device shape.
#[derive(Debug)]
pub struct VirtioBlk<'a> {
    dev: VirtioPciDevice<'a, BLK_NQ>,
    /// Leg-injected coverage gap `[lo, hi)` — a GPA range the memory
    /// view does not back even though the descriptor engine's
    /// `ram_len` bound admits it (the linux_leg flat window's
    /// index-0 hole). `None` = complete coverage.
    mem_gap: Option<(u64, u64)>,
}

impl<'a> VirtioBlk<'a> {
    /// Build the device: PCI id `0x1042`, mass-storage class code, the
    /// §5.2.4 cfg image, `BLK_FEATURES` on top of the transport set,
    /// and the requestq's max `queue_max_size`.
    #[must_use]
    pub fn new(cfg: &'a BlkDeviceCfg, queue_max_size: u16, ram_len: u64) -> Self {
        Self {
            dev: VirtioPciDevice::new(
                BLK_PCI_ID,
                BLK_CLASS,
                cfg.image(),
                BLK_FEATURES,
                queue_max_size,
                ram_len,
            ),
            mem_gap: None,
        }
    }

    /// Declare a `[lo, hi)` GPA gap the memory view does not back —
    /// request descriptors overlapping it fail `MemGap` at service
    /// time. Leg-side injection; the model needs no other coverage
    /// knowledge.
    pub fn set_mem_gap(&mut self, lo: u64, hi: u64) {
        self.mem_gap = Some((lo, hi));
    }

    /// The transport core, read-only — status byte, feature masks, ISR,
    /// BAR bases, queue engines, `queue_notify_gpa`.
    #[must_use]
    pub fn transport(&self) -> &VirtioPciDevice<'a, BLK_NQ> {
        &self.dev
    }

    // ── guest-facing surfaces (the exit-driven paths) ────────────────

    /// PCI config-space read — forwarded verbatim.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.cfg_read(offset, size)
    }

    /// PCI config-space write — forwarded verbatim (BAR probe/base and
    /// MSI-X enable are transport semantics; the blk layer adds nothing
    /// to them).
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        self.dev.cfg_write(offset, size, value)
    }

    /// I/O BAR read — forwarded verbatim (ISR clear-on-read included).
    pub fn io_read(&mut self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.io_read(port, size)
    }

    /// I/O BAR write — forwarded verbatim (the model keeps no
    /// session-bound state a reset could drop, so the status-0 write
    /// needs no extra arm).
    pub fn io_write(&mut self, port: u16, size: u8, value: u32) -> Result<(), VirtioPciError> {
        self.dev.io_write(port, size, value)
    }

    /// The notify-BAR `Npf` — decode the queue, run its one-chain
    /// service. `qid` is `< BLK_NQ` by `notify_decode` construction, so
    /// it is always [`Q_REQ`].
    pub fn doorbell(
        &mut self,
        mem: &mut GuestMem,
        gpa: u64,
        backend: &mut impl BlkBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<BlkStep, BlkError> {
        let _qid = self.dev.notify_decode(gpa).map_err(BlkError::Transport)?;
        self.service(mem, backend, scratch)
    }

    /// Serve the requestq: pop one validated chain, decode the
    /// §5.2.6.4 request shape, run it against `backend`, write the
    /// status byte, complete the chain, evaluate the interrupt.
    /// At most one chain per call — the VMM loops.
    pub fn service(
        &mut self,
        mem: &mut GuestMem,
        backend: &mut impl BlkBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<BlkStep, BlkError> {
        let chain = match self.pop(mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle()),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        let nreal = Self::request_descs(descs).count();
        if nreal < 2 {
            return Err(self.fail(BlkError::ChainTooShort { descs: nreal }));
        }
        // Coverage gap: a descriptor overlapping the leg-injected
        // unbacked range must not move a byte through its scratch
        // stand-in — the chain fails routed, never silently wrong.
        if let Some((lo, hi)) = self.mem_gap {
            for d in Self::request_descs(descs) {
                if d.addr < hi && d.addr + u64::from(d.len) > lo {
                    return Err(self.fail(BlkError::MemGap { index: d.index }));
                }
            }
        }
        // nreal ≥ 2 proven — the unwrap-free `else` arms stay fail-
        // closed rather than trust the count twice.
        let Some(hdr) = Self::request_descs(descs).next() else {
            return Err(self.fail(BlkError::ChainTooShort { descs: nreal }));
        };
        let Some(tail) = Self::request_descs(descs).last() else {
            return Err(self.fail(BlkError::ChainTooShort { descs: nreal }));
        };
        // Header: device-readable (the driver wrote it), ≥ REQ_HDR_LEN.
        if hdr.writable || hdr.len < REQ_HDR_LEN {
            return Err(self.fail(BlkError::HeaderBad {
                index: hdr.index,
                writable: hdr.writable,
                len: hdr.len,
            }));
        }
        // Status: device-writable and non-empty — the status byte is
        // the chain's last byte and must land inside the offered desc
        // (a len-0 desc would place it at `tail.addr - 1`, outside
        // every offered descriptor).
        if !tail.writable || tail.len == 0 {
            return Err(self.fail(BlkError::StatusBad {
                index: tail.index,
                writable: tail.writable,
            }));
        }
        let mut raw = [0u8; REQ_HDR_LEN as usize];
        mem.copy_out(hdr.addr, &mut raw)
            .map_err(|source| self.fail(BlkError::Payload { source }))?;
        let req_type = u32::from_le_bytes(raw[0..4].try_into().unwrap_or([0; 4]));
        let sector = u64::from_le_bytes(raw[8..16].try_into().unwrap_or([0; 8]));

        // Direction gates — the whole chain is checked before a byte
        // moves, so a violation never leaves a partial transfer.
        let data_len = nreal - 2;
        match req_type {
            REQ_IN | REQ_GET_ID => {
                for d in Self::request_descs(descs).skip(1).take(data_len) {
                    if !d.writable {
                        return Err(self.fail(BlkError::DataDirection {
                            index: d.index,
                            writable: d.writable,
                            req_type,
                        }));
                    }
                }
            }
            REQ_OUT => {
                for d in Self::request_descs(descs).skip(1).take(data_len) {
                    if d.writable {
                        return Err(self.fail(BlkError::DataDirection {
                            index: d.index,
                            writable: d.writable,
                            req_type,
                        }));
                    }
                }
            }
            REQ_FLUSH => {
                if self.dev.features_accepted() & VIRTIO_BLK_F_FLUSH == 0 {
                    return Err(self.fail(BlkError::FeatureNotNegotiated { req_type }));
                }
                if data_len != 0 {
                    return Err(self.fail(BlkError::FlushWithData { descs: data_len }));
                }
            }
            // Spec-assigned types behind features never offered — the
            // driver used an unnegotiated feature (GET_LIFETIME=9,
            // DISCARD=11, WRITE_ZEROES=13, SECURE_ERASE=14, and the
            // zoned family 15..=21). Values the spec does not assign
            // (10, 12, >=22) fall through to UnknownType.
            9 | 11 | 13..=21 => {
                return Err(self.fail(BlkError::FeatureNotNegotiated { req_type }));
            }
            _ => return Err(self.fail(BlkError::UnknownType { req_type })),
        }

        // Every routing violation is out of the way: from here the
        // chain completes — the only question is the status byte.
        let mut bytes = 0u64; // data bytes actually moved guest-side
        let mut status = STATUS_S_OK;
        match req_type {
            REQ_IN | REQ_OUT => {
                let mut total = 0u64;
                for d in Self::request_descs(descs).skip(1).take(data_len) {
                    total = total.saturating_add(u64::from(d.len));
                }
                if total % SECTOR_BYTES != 0 {
                    return Err(self.fail(BlkError::DataLenNotMultiple { bytes: total }));
                }
                let sectors = total / SECTOR_BYTES;
                let capacity = backend.capacity();
                if sector.checked_add(sectors).map_or(true, |end| end > capacity) {
                    return Err(self.fail(BlkError::SectorOutOfCapacity {
                        sector,
                        sectors,
                        capacity,
                    }));
                }
                // Global 512-byte stream: descs may split sectors, so
                // chunks are bounded by BOTH the desc tail and the
                // current sector boundary — a partial sector crossing a
                // desc edge accumulates in `buf` and commits on fill.
                let mut buf = [0u8; SECTOR_BYTES as usize];
                let mut g_off = 0u64;
                let mut io_err = false;
                'descs: for d in Self::request_descs(descs).skip(1).take(data_len) {
                    let mut at = 0u64;
                    while at < u64::from(d.len) {
                        let soff = (g_off % SECTOR_BYTES) as usize;
                        let n = (u64::from(d.len) - at)
                            .min(SECTOR_BYTES - g_off % SECTOR_BYTES)
                            as usize;
                        let sec = sector + g_off / SECTOR_BYTES;
                        if req_type == REQ_OUT {
                            if let Err(source) =
                                mem.copy_out(d.addr + at, &mut buf[soff..soff + n])
                            {
                                return Err(self.fail(BlkError::Payload { source }));
                            }
                            bytes += n as u64;
                            if soff + n == SECTOR_BYTES as usize
                                && backend.write(sec, &buf).is_err()
                            {
                                io_err = true;
                                break 'descs;
                            }
                        } else {
                            if backend.read(sec, &mut buf).is_err() {
                                io_err = true;
                                break 'descs;
                            }
                            if let Err(source) =
                                mem.copy_in(d.addr + at, &buf[soff..soff + n])
                            {
                                return Err(self.fail(BlkError::Payload { source }));
                            }
                            bytes += n as u64;
                        }
                        at += n as u64;
                        g_off += n as u64;
                    }
                }
                if io_err {
                    status = STATUS_S_IOERR;
                }
            }
            REQ_FLUSH => {
                if backend.flush().is_err() {
                    status = STATUS_S_IOERR;
                }
            }
            REQ_GET_ID => {
                let mut id = [0u8; GET_ID_LEN];
                let s = backend.serial();
                let n = s.len().min(GET_ID_LEN);
                id[..n].copy_from_slice(&s[..n]);
                let mut done = 0usize;
                for d in Self::request_descs(descs).skip(1).take(data_len) {
                    if done >= GET_ID_LEN {
                        break;
                    }
                    let n = (d.len as usize).min(GET_ID_LEN - done);
                    mem.copy_in(d.addr, &id[done..done + n])
                        .map_err(|source| self.fail(BlkError::Payload { source }))?;
                    done += n;
                }
                bytes = done as u64;
            }
            // The dispatch above has already returned on every other
            // value — this arm is unreachable by construction.
            _ => {}
        }

        // Status byte — last byte of the chain's last descriptor.
        let status_gpa = tail.addr + u64::from(tail.len) - 1;
        mem.copy_in(status_gpa, &[status])
            .map_err(|source| self.fail(BlkError::Payload { source }))?;
        // used.len = bytes the device wrote guest-side + the status.
        let written = match req_type {
            REQ_IN | REQ_GET_ID => bytes as u32 + 1,
            _ => 1,
        };
        let irq = self.complete_and_raise(mem, &chain, written)?;
        Ok(BlkStep {
            qid: Q_REQ,
            chain: Some(BlkChain {
                head: chain.head,
                descs: chain.len,
                req_type,
                sector,
                bytes,
                status,
            }),
            irq,
        })
    }

    // ── internals ────────────────────────────────────────────────────

    fn idle() -> BlkStep {
        BlkStep {
            qid: Q_REQ,
            chain: None,
            irq: None,
        }
    }

    /// Pop one validated chain off the requestq — the transport's
    /// doorbell semantics mirrored: unconfigured queue is
    /// `NotifyUnconfiguredQueue` + `NEEDS_RESET`; engine violations are
    /// `Queue(..)` + `NEEDS_RESET`.
    fn pop(
        &mut self,
        mem: &GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<Option<AvailChain>, BlkError> {
        if self.dev.needs_reset() {
            return Err(BlkError::Transport(VirtioPciError::DeviceNeedsReset));
        }
        if self.dev.queue_engine(Q_REQ).is_none() {
            return Err(self.fail(BlkError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid: Q_REQ },
            )));
        }
        match self.dev.queue_engine_mut(Q_REQ) {
            Some(e) => match e.pop_avail(mem, scratch) {
                Ok(chain) => Ok(chain),
                Err(e) => Err(self.fail(BlkError::Transport(VirtioPciError::Queue(e)))),
            },
            // Checked live above; fail closed rather than panic.
            None => Err(self.fail(BlkError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid: Q_REQ },
            ))),
        }
    }

    /// The validated-descriptor prefix of `scratch` for `chain` —
    /// `pop`/`walk_chain` bounded `chain.len` to the scratch length
    /// (`ScratchTooSmall` otherwise), so this is a re-check, not trust.
    fn chain_descs<'s>(
        &mut self,
        chain: &AvailChain,
        scratch: &'s [Option<ValidatedDesc>],
    ) -> Result<&'s [Option<ValidatedDesc>], BlkError> {
        scratch.get(..chain.len).ok_or_else(|| {
            self.fail(BlkError::Transport(VirtioPciError::Queue(
                VirtqError::ScratchTooSmall {
                    need: chain.len,
                    have: scratch.len(),
                },
            )))
        })
    }

    /// Iterate the chain's real descriptors — every validated desc
    /// except an indirect table's outer shell. The engine pushes the
    /// shell as a `TableKind::Direct` entry immediately before the
    /// table's `Indirect` entries and the walk ends at the table (a
    /// post-shell direct desc cannot exist under `walk_chain`), so the
    /// shell is exactly the last `Direct` desc iff any `Indirect` desc
    /// exists. A `Direct` desc ahead of the shell is legal chain data
    /// in a mixed chain and stays — e.g. a direct header with the
    /// payload+status carried indirect.
    fn request_descs<'s>(
        descs: &'s [Option<ValidatedDesc>],
    ) -> impl Iterator<Item = ValidatedDesc> + 's {
        let shell = if descs
            .iter()
            .flatten()
            .any(|d| d.table == TableKind::Indirect)
        {
            descs.iter()
                .rposition(|d| matches!(d, Some(d) if d.table == TableKind::Direct))
        } else {
            None
        };
        descs.iter().enumerate().filter_map(move |(i, d)| {
            if Some(i) == shell {
                None
            } else {
                *d
            }
        })
    }

    /// Complete the chain (`written` bytes reported to the driver) then
    /// evaluate the queue's interrupt suppression — the IRQ decision the
    /// VMM turns into `SYS_VM_INJECT_INTERRUPT`.
    fn complete_and_raise(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        written: u32,
    ) -> Result<Option<InjectDecision>, BlkError> {
        let r = self
            .dev
            .queue_engine_mut(Q_REQ)
            .map(|e| e.complete(mem, chain, written));
        match r {
            Some(Ok(_)) => {}
            Some(Err(e)) => {
                return Err(self.fail(BlkError::Transport(VirtioPciError::Queue(e))))
            }
            None => {
                return Err(self.fail(BlkError::Transport(
                    VirtioPciError::NotifyUnconfiguredQueue { qid: Q_REQ },
                )))
            }
        }
        self.dev
            .raise_queue_irq(mem, Q_REQ)
            .map_err(BlkError::Transport)
    }

    /// Fail with `NEEDS_RESET` latched; the caller returns the error.
    fn fail(&mut self, e: BlkError) -> BlkError {
        self.dev.set_needs_reset();
        e
    }
}
