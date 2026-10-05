//! virtio-net device model — spec §5.1 (lane `w12-virtio-net`,
//! `docs/adr/W12_VIRTIO_NET.md`).
//!
//! One queue pair — receiveq (index 0) + transmitq (index 1); no
//! controlq (`VIRTIO_NET_F_CTRL_*` are never offered) and no
//! multi-queue pairs (`VIRTIO_NET_F_MQ` is never offered) — plus
//! the §5.1.4 config image and the §5.1.6 packet service on top of
//! the 31.1 PCI transport and the split-virtqueue engine. No second
//! virtqueue implementation exists here.
//!
//! Offered device features: [`VIRTIO_NET_F_MAC`] and
//! [`VIRTIO_NET_F_STATUS`] only. `VIRTIO_F_VERSION_1` is
//! transport-mandatory, so the packet header is always the 12-byte
//! `virtio_net_hdr_v1` (`num_buffers` present, spec §5.1.6.2) and
//! every offload field usage is an unnegotiated-feature violation. Every routed protocol violation
//! (writable desc on the txq, readable desc on the rxq, a header
//! desc too short or device-writable, `flags`/`gso_type` bits used
//! without the matching negotiated feature, a descriptor
//! overlapping the leg-declared memory gap, the transport's own
//! notify/queue violations) is a named [`NetError`] plus
//! `DEVICE_NEEDS_RESET` — the same two-class split the hostile
//! suite pins on console/vsock/blk. Transmit is fire-and-forget:
//! a backend `tx` failure completes the chain (there is no status
//! byte in the net shape — consumed, counted, done).
//!
//! The wire itself is the caller's through [`NetBackend`] — `tx`
//! for frames the guest pushes and `rx_len`/`rx_fill` for packets
//! the wire has to deliver. Posted rx buffers are *held* while
//! `rx_len() == 0` (the spec's real behavior: buffers fill when
//! packets arrive; a device with nothing to deliver consumes
//! nothing). The K leg binds `W12Wire` — a null sink/source: this
//! model grows the virtio control surface, not a network datapath
//! (ADR R-5 bound). Host pins bind a scripted backend.
//!
//! `no_std`, `forbid(unsafe_code)`, no alloc — payload streams
//! descriptor-by-descriptor in MTU-size chunks through a stack
//! bounce buffer; nothing here prints. Evidence class H (host
//! pins `r_w12_virtio_net`); the guest probe leg is attempted
//! verbatim in `kernel/logs/w12-virtio-net/` or parked with its
//! blocker named in `docs/tracku/W12_VIRTIO_NET.md`.

#![forbid(unsafe_code)]

use super::guestmem::{GuestMem, MemError};
use super::pci::{InjectDecision, VirtioPciDevice, VirtioPciError};
use super::queue::{AvailChain, TableKind, ValidatedDesc, VirtqError};

/// virtio device id for network (spec §5.1).
pub const VIRTIO_DEV_NET: u16 = 1;
/// Non-transitional PCI device id (`0x1040 + virtio id`).
pub const NET_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_NET;
/// PCI class code in the transport's `{class,subclass,prog_if}`
/// packing: network / ethernet — what QEMU exposes for virtio-net.
pub const NET_CLASS: u32 = 0x02_00_00;

/// Queue count — the rx/tx pair (no MQ feature, no controlq).
pub const NET_NQ: usize = 2;
/// Queue index of the receiveq.
pub const Q_RX: u16 = 0;
/// Queue index of the transmitq.
pub const Q_TX: u16 = 1;

/// `VIRTIO_NET_F_MAC` (bit 5) — the device has a real MAC.
pub const VIRTIO_NET_F_MAC: u64 = 1 << 5;
/// `VIRTIO_NET_F_STATUS` (bit 16) — the cfg `status` field exists.
pub const VIRTIO_NET_F_STATUS: u64 = 1 << 16;

/// Every per-device feature this model offers.
pub const NET_FEATURES: u64 = VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS;

/// `virtio_net_config` byte length for the offered set (spec
/// §5.1.4): `{mac: [u8; 6], status: u16}`. `max_virtqueue_pairs`,
/// `mtu`, `speed`, `duplex` exist only behind `MQ`/`MTU`/
/// `SPEED_DUPLEX`, none of which is offered.
pub const NET_CFG_LEN: usize = 8;

/// `virtio_net_hdr_v1` byte length — `VIRTIO_F_VERSION_1` is
/// transport-mandatory on this device, so the header is always the
/// 12-byte shape (`num_buffers` present, spec §5.1.6.2); a legacy
/// driver never reaches FEATURES_OK. `{flags:u8, gso_type:u8,
/// hdr_len:u16, gso_size:u16, csum_start:u16, csum_offset:u16,
/// num_buffers:u16}`.
pub const NET_HDR_LEN: u32 = 12;

/// `VIRTIO_NET_HDR_GSO_NONE` — the only `gso_type` reachable when
/// no GSO feature is negotiated.
pub const HDR_GSO_NONE: u8 = 0;

/// `VIRTIO_NET_S_LINK_UP` — carrier. Never set here (no wire).
pub const STATUS_LINK_UP: u16 = 1;
/// `VIRTIO_NET_S_ANNOUNCE` — defined for completeness; only legal
/// behind `VIRTIO_NET_F_GUEST_ANNOUNCE`, never offered.
pub const STATUS_ANNOUNCE: u16 = 2;

/// The leg's locally administered MAC — `02` (LAA bit, unicast)
/// then the ASCII bytes of `verid`.
pub const LEG_MAC: [u8; 6] = [0x02, 0x76, 0x65, 0x72, 0x69, 0x64];

/// Chunk bound for packet streaming — one Ethernet frame worth
/// (desc tails may split a frame; each copy is bounded by both the
/// desc tail and this stack buffer).
pub const CHUNK: usize = 1518;

/// Device-cfg image — the §5.1.4 reduced layout: `mac` live,
/// `status` live (LINK_DOWN here — the honest register state for
/// a device with no wire), nothing else (the gated fields do not
/// exist in the image — conformant drivers read only negotiated
/// fields).
#[derive(Debug)]
pub struct NetDeviceCfg {
    img: [u8; NET_CFG_LEN],
}

impl NetDeviceCfg {
    /// Build the image: `mac` verbatim, `status` in the
    /// `VIRTIO_NET_S_*` bit shape.
    #[must_use]
    pub const fn new(mac: [u8; 6], status: u16) -> Self {
        let mut img = [0u8; NET_CFG_LEN];
        img[0] = mac[0];
        img[1] = mac[1];
        img[2] = mac[2];
        img[3] = mac[3];
        img[4] = mac[4];
        img[5] = mac[5];
        let s = status.to_le_bytes();
        img[6] = s[0];
        img[7] = s[1];
        Self { img }
    }

    /// The raw image bytes (what the transport serves at
    /// `DEVCFG_OFF`).
    #[must_use]
    pub fn image(&self) -> &[u8; NET_CFG_LEN] {
        &self.img
    }

    /// `mac` field.
    #[must_use]
    pub fn mac(&self) -> [u8; 6] {
        self.img[0..6].try_into().unwrap_or([0; 6])
    }

    /// `status` field (`VIRTIO_NET_S_*` bits).
    #[must_use]
    pub fn status(&self) -> u16 {
        u16::from_le_bytes([self.img[6], self.img[7]])
    }
}

/// The wire — where transmitted frames go and received packets come
/// from. Implemented by the leg's null sink/source (`W12Wire`) and
/// by pin scripts. `tx` payloads are already bounds- and
/// direction-validated before a call lands; a backend may still
/// refuse (`Err(())`) and the chain completes regardless —
/// transmit has no status byte to report through.
pub trait NetBackend {
    /// Consume the next contiguous span of the transmitted frame.
    /// Called in order, once per bounce-buffer fill; the spans
    /// concatenated are the whole post-header frame.
    fn tx_write(&mut self, bytes: &[u8]) -> Result<(), ()>;
    /// Bytes the wire has to deliver, 0 = nothing pending. The
    /// model never pops an rx chain while this is 0 — posted
    /// buffers are held (the spec's link-down behavior).
    fn rx_len(&self) -> usize;
    /// Fill `dst` with the pending packet — returns bytes written
    /// (≤ `dst.len()`; truncation is the caller's problem).
    fn rx_fill(&mut self, dst: &mut [u8]) -> usize;
}

/// Named net-model errors. Transport-layer failures carry the
/// transport's [`VirtioPciError`] through unchanged — including
/// which side of the routed/unroutable line they sit on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetError {
    /// Transport-layer failure (notify decode, queue engine, MSI-X).
    /// `NEEDS_RESET` state is whatever the transport's own rule
    /// latched.
    Transport(VirtioPciError),
    /// A txq descriptor is device-writable — transmit buffers are
    /// device-readable only (§5.1.6.3.1).
    TxDescNotReadable {
        /// Ring/table index of the offending entry.
        index: u16,
    },
    /// The first real tx descriptor cannot hold the 12-byte header —
    /// too short, or device-writable.
    TxHeaderBad {
        /// Ring/table index of the offending entry.
        index: u16,
        /// Its `writable` flag.
        writable: bool,
        /// Its byte length.
        len: u32,
    },
    /// The header carries offload bits whose features were never
    /// negotiated: `flags != 0` (`NEEDS_CSUM` needs `GUEST_CSUM`,
    /// `DATA_VALID` is rx-only) or `gso_type != NONE` (needs a
    /// `GUEST_TSO*`/`GUEST_UFO` feature).
    TxFeatureNotNegotiated {
        /// The wire `flags` byte.
        flags: u8,
        /// The wire `gso_type` byte.
        gso_type: u8,
    },
    /// An rxq descriptor is device-readable — receive buffers are
    /// device-writable only (§5.1.6.3.2).
    RxDescNotWritable {
        /// Ring/table index of the offending entry.
        index: u16,
    },
    /// The first real rx descriptor cannot hold the 12-byte header
    /// — too short, or not device-writable.
    RxHeaderBad {
        /// Ring/table index of the offending entry.
        index: u16,
        /// Its `writable` flag.
        writable: bool,
        /// Its byte length.
        len: u32,
    },
    /// A guest-memory copy failed inside a descriptor the engine
    /// had already bounds-validated — unreachable under a
    /// consistent `GuestMem`, named anyway (never a panic path).
    Payload {
        /// The guest-memory bounds failure.
        source: MemError,
    },
    /// The descriptor overlaps the leg-injected coverage gap — a
    /// GPA range inside `ram_len` that the VMM's memory view does
    /// not back (the linux_leg flat window's index-0 hole).
    /// Serving it would trust a scratch stand-in, so the chain
    /// fails routed instead.
    MemGap {
        /// Ring/table index of the overlapping entry.
        index: u16,
    },
}

impl core::fmt::Display for NetError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use NetError::*;
        let s = match self {
            Transport(_) => "transport error",
            TxDescNotReadable { .. } => "net tx desc not device-readable",
            TxHeaderBad { .. } => "net tx header desc malformed",
            TxFeatureNotNegotiated { .. } => {
                "net tx header uses unnegotiated offload feature"
            }
            RxDescNotWritable { .. } => "net rx desc not device-writable",
            RxHeaderBad { .. } => "net rx header desc malformed",
            Payload { .. } => "net payload copy failed",
            MemGap { .. } => "net desc overlaps unbacked memory gap",
        };
        f.write_str(s)
    }
}

/// Outcome of one chain's service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetChain {
    /// Head descriptor index (the used-ring `id`).
    pub head: u16,
    /// Validated descriptor count in the chain (shell included).
    pub descs: usize,
    /// The queue that ran (`Q_RX`/`Q_TX`).
    pub qid: u16,
    /// Bytes moved — post-header frame bytes transmitted, or
    /// packet bytes written guest-side on receive.
    pub bytes: u64,
    /// The packet did not fit the offered rx space — the tail was
    /// truncated (`false` on tx and on a clean rx).
    pub truncated: bool,
}

/// Outcome of one service step — at most one chain per call (the
/// transport's convention; the VMM loops until `chain` comes back
/// `None`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetStep {
    /// The queue that ran.
    pub qid: u16,
    /// The consumed chain, or `None` when nothing was posted (or
    /// the backend had no packet for the rxq — posted buffers stay
    /// held).
    pub chain: Option<NetChain>,
    /// The interrupt decision the completion produced (`None` =
    /// suppressed by EVENT_IDX/NO_INTERRUPT, or no chain ran). The
    /// VMM owns the actual `SYS_VM_INJECT_INTERRUPT` call.
    pub irq: Option<InjectDecision>,
}

/// The virtio-net model: the transport core plus the §5.1.6
/// packet state machine. PCI config, negotiation, I/O BAR decode,
/// doorbell dispatch and MSI-X are all the 31.1 transport's; this
/// type adds the network device shape.
#[derive(Debug)]
pub struct VirtioNet<'a> {
    dev: VirtioPciDevice<'a, NET_NQ>,
    /// Leg-injected coverage gap `[lo, hi)` — a GPA range the
    /// memory view does not back even though the descriptor
    /// engine's `ram_len` bound admits it (the linux_leg flat
    /// window's index-0 hole). `None` = complete coverage.
    mem_gap: Option<(u64, u64)>,
}

impl<'a> VirtioNet<'a> {
    /// Build the device: PCI id `0x1041`, network class code, the
    /// §5.1.4 cfg image, `NET_FEATURES` on top of the transport
    /// set, and each queue's max `queue_max_size`.
    #[must_use]
    pub fn new(cfg: &'a NetDeviceCfg, queue_max_size: u16, ram_len: u64) -> Self {
        Self {
            dev: VirtioPciDevice::new(
                NET_PCI_ID,
                NET_CLASS,
                cfg.image(),
                NET_FEATURES,
                queue_max_size,
                ram_len,
            ),
            mem_gap: None,
        }
    }

    /// Declare a `[lo, hi)` GPA gap the memory view does not back —
    /// descriptors overlapping it fail `MemGap` at service time.
    /// Leg-side injection; the model needs no other coverage
    /// knowledge.
    pub fn set_mem_gap(&mut self, lo: u64, hi: u64) {
        self.mem_gap = Some((lo, hi));
    }

    /// The transport core, read-only — status byte, feature masks,
    /// ISR, BAR bases, queue engines, `queue_notify_gpa`.
    #[must_use]
    pub fn transport(&self) -> &VirtioPciDevice<'a, NET_NQ> {
        &self.dev
    }

    // ── guest-facing surfaces (the exit-driven paths) ──────────────

    /// PCI config-space read — forwarded verbatim.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.cfg_read(offset, size)
    }

    /// PCI config-space write — forwarded verbatim (BAR probe/base
    /// and MSI-X enable are transport semantics; the net layer adds
    /// nothing to them).
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        self.dev.cfg_write(offset, size, value)
    }

    /// I/O BAR read — forwarded verbatim (ISR clear-on-read
    /// included).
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
    /// service. `qid` is `< NET_NQ` by `notify_decode` construction.
    /// A kick on `Q_RX` means "buffers posted" — the model honors it
    /// as a service opportunity (the service itself yields idle
    /// while the wire has no packet, holding the buffers).
    pub fn doorbell(
        &mut self,
        mem: &mut GuestMem,
        gpa: u64,
        backend: &mut impl NetBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let qid = self.dev.notify_decode(gpa).map_err(NetError::Transport)?;
        match qid {
            Q_TX => self.service_tx(mem, backend, scratch),
            // RX kicks post buffers, they do not request service —
            // and a packet arriving without a kick still fills them.
            _ => self.service_rx(mem, backend, scratch),
        }
    }

    /// Serve the transmitq: pop one validated chain, check the
    /// §5.1.6.3.1 packet shape (all readable, 12-byte header in the
    /// first desc, no unnegotiated offload bits), stream the
    /// post-header frame into `backend.tx_write`, complete the
    /// chain, evaluate the interrupt. At most one chain per call —
    /// the VMM loops.
    pub fn service_tx(
        &mut self,
        mem: &mut GuestMem,
        backend: &mut impl NetBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let chain = match self.pop(Q_TX, mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle(Q_TX)),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        self.check_gap(descs)?;
        // Direction + header gates — the whole chain is checked
        // before a byte moves, so a violation never leaves a
        // partial transmit.
        let Some(hdr) = Self::packet_descs(descs).next() else {
            return Err(self.fail(NetError::TxHeaderBad {
                index: chain.head,
                writable: true,
                len: 0,
            }));
        };
        if hdr.writable {
            return Err(self.fail(NetError::TxDescNotReadable { index: hdr.index }));
        }
        if hdr.len < NET_HDR_LEN {
            return Err(self.fail(NetError::TxHeaderBad {
                index: hdr.index,
                writable: hdr.writable,
                len: hdr.len,
            }));
        }
        for d in Self::packet_descs(descs) {
            if d.writable {
                return Err(self.fail(NetError::TxDescNotReadable { index: d.index }));
            }
        }
        // The 12-byte header sits at the head of the first desc —
        // read it, then rule the offload fields.
        let mut raw = [0u8; NET_HDR_LEN as usize];
        mem.copy_out(hdr.addr, &mut raw)
            .map_err(|source| self.fail(NetError::Payload { source }))?;
        let (flags, gso_type) = (raw[0], raw[1]);
        if flags != 0 || gso_type != HDR_GSO_NONE {
            return Err(self.fail(NetError::TxFeatureNotNegotiated { flags, gso_type }));
        }
        // Stream the post-header frame: first desc's tail then the
        // remaining readable descs, chunked at CHUNK through the
        // bounce buffer.
        let mut buf = [0u8; CHUNK];
        let mut bytes = 0u64;
        for (i, d) in Self::packet_descs(descs).enumerate() {
            let skip = if i == 0 { u64::from(NET_HDR_LEN) } else { 0 };
            let mut at = skip;
            while at < u64::from(d.len) {
                let n = (u64::from(d.len) - at).min(CHUNK as u64) as usize;
                mem.copy_out(d.addr + at, &mut buf[..n])
                    .map_err(|source| self.fail(NetError::Payload { source }))?;
                // Backend failure is an execution outcome — the
                // chain still completes (net has no status byte);
                // the drop is the wire's own accounting.
                let _ = backend.tx_write(&buf[..n]);
                bytes += n as u64;
                at += n as u64;
            }
        }
        // used.len = 0 — the device wrote nothing guest-side.
        let irq = self.complete_and_raise(mem, &chain, Q_TX, 0)?;
        Ok(NetStep {
            qid: Q_TX,
            chain: Some(NetChain {
                head: chain.head,
                descs: chain.len,
                qid: Q_TX,
                bytes,
                truncated: false,
            }),
            irq,
        })
    }

    /// Serve the receiveq while the wire has a packet: pop one
    /// validated chain, check §5.1.6.3.2 (all writable, first desc
    /// holds the header), write the 12-byte VERSION_1 header
    /// (`flags=0`/`gso_type=NONE` — nothing negotiated — and
    /// `num_buffers = 1`: each packet lands in one buffer,
    /// MRG_RXBUF never offered) plus `backend.rx_fill` bytes,
    /// complete with the written count.
    /// While `rx_len() == 0` the call yields an idle step and no
    /// buffer is consumed — posted buffers are held, never burned.
    pub fn service_rx(
        &mut self,
        mem: &mut GuestMem,
        backend: &mut impl NetBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        // A kick/service on a queue the driver never enabled is a
        // routed violation — checked before the empty-wire early-out
        // so it can never hide behind `rx_len() == 0`.
        if self.dev.queue_engine(Q_RX).is_none() {
            return Err(self.fail(NetError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX },
            )));
        }
        if backend.rx_len() == 0 {
            return Ok(Self::idle(Q_RX));
        }
        let chain = match self.pop(Q_RX, mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle(Q_RX)),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        self.check_gap(descs)?;
        let Some(hdr) = Self::packet_descs(descs).next() else {
            return Err(self.fail(NetError::RxHeaderBad {
                index: chain.head,
                writable: false,
                len: 0,
            }));
        };
        if !hdr.writable {
            return Err(self.fail(NetError::RxDescNotWritable { index: hdr.index }));
        }
        if hdr.len < NET_HDR_LEN {
            return Err(self.fail(NetError::RxHeaderBad {
                index: hdr.index,
                writable: hdr.writable,
                len: hdr.len,
            }));
        }
        for d in Self::packet_descs(descs) {
            if !d.writable {
                return Err(self.fail(NetError::RxDescNotWritable { index: d.index }));
            }
        }
        // The VERSION_1 header: no feature bit is negotiated, so
        // every field is its reset value except `num_buffers = 1`
        // — one buffer holds the packet (spec §5.1.6.2; MRG_RXBUF
        // is never offered).
        let mut raw = [0u8; NET_HDR_LEN as usize];
        raw[10..12].copy_from_slice(&1u16.to_le_bytes());
        mem.copy_in(hdr.addr, &raw)
            .map_err(|source| self.fail(NetError::Payload { source }))?;
        // Packet bytes: first desc's tail then the remaining
        // writable descs, until the packet or the space ends.
        // `want` is the pending packet's length BEFORE fill —
        // `rx_fill` drains the backend, so asking after the loop
        // would always read a drained 0 and hide truncation.
        let want = backend.rx_len() as u64;
        let mut buf = [0u8; CHUNK];
        let mut filled = 0u64;
        'fill: for (i, d) in Self::packet_descs(descs).enumerate() {
            let skip = if i == 0 { u64::from(NET_HDR_LEN) } else { 0 };
            let mut at = skip;
            while at < u64::from(d.len) {
                let n = (u64::from(d.len) - at).min(CHUNK as u64) as usize;
                let got = backend.rx_fill(&mut buf[..n]);
                if got == 0 {
                    break 'fill;
                }
                mem.copy_in(d.addr + at, &buf[..got])
                    .map_err(|source| self.fail(NetError::Payload { source }))?;
                filled += got as u64;
                at += got as u64;
                if got < n {
                    break 'fill;
                }
            }
        }
        let truncated = filled < want;
        // used.len = header + packet bytes written guest-side.
        let irq = self.complete_and_raise(mem, &chain, Q_RX, filled as u32 + NET_HDR_LEN)?;
        Ok(NetStep {
            qid: Q_RX,
            chain: Some(NetChain {
                head: chain.head,
                descs: chain.len,
                qid: Q_RX,
                bytes: filled,
                truncated,
            }),
            irq,
        })
    }

    // ── internals ────────────────────────────────────────────────────

    fn idle(qid: u16) -> NetStep {
        NetStep {
            qid,
            chain: None,
            irq: None,
        }
    }

    /// Pop one validated chain off `qid` — the transport's doorbell
    /// semantics mirrored: unconfigured queue is
    /// `NotifyUnconfiguredQueue` + `NEEDS_RESET`; engine violations
    /// are `Queue(..)` + `NEEDS_RESET`.
    fn pop(
        &mut self,
        qid: u16,
        mem: &GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<Option<AvailChain>, NetError> {
        if self.dev.needs_reset() {
            return Err(NetError::Transport(VirtioPciError::DeviceNeedsReset));
        }
        if self.dev.queue_engine(qid).is_none() {
            return Err(self.fail(NetError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid },
            )));
        }
        match self.dev.queue_engine_mut(qid) {
            Some(e) => match e.pop_avail(mem, scratch) {
                Ok(chain) => Ok(chain),
                Err(e) => Err(self.fail(NetError::Transport(VirtioPciError::Queue(e)))),
            },
            // Checked live above; fail closed rather than panic.
            None => Err(self.fail(NetError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid },
            ))),
        }
    }

    /// The validated-descriptor prefix of `scratch` for `chain` —
    /// `pop`/`walk_chain` bounded `chain.len` to the scratch length
    /// (`ScratchTooSmall` otherwise), so this is a re-check, not
    /// trust.
    fn chain_descs<'s>(
        &mut self,
        chain: &AvailChain,
        scratch: &'s [Option<ValidatedDesc>],
    ) -> Result<&'s [Option<ValidatedDesc>], NetError> {
        scratch.get(..chain.len).ok_or_else(|| {
            self.fail(NetError::Transport(VirtioPciError::Queue(
                VirtqError::ScratchTooSmall {
                    need: chain.len,
                    have: scratch.len(),
                },
            )))
        })
    }

    /// Iterate the chain's real descriptors — every validated desc
    /// except an indirect table's outer shell (same construction as
    /// the blk model: the engine pushes the shell as a
    /// `TableKind::Direct` entry immediately before the table's
    /// `Indirect` entries, so the shell is exactly the last
    /// `Direct` desc iff any `Indirect` desc exists).
    fn packet_descs<'s>(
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

    /// Coverage gap: a descriptor overlapping the leg-injected
    /// unbacked range must not move a byte through its scratch
    /// stand-in — the chain fails routed, never silently wrong.
    fn check_gap(&mut self, descs: &[Option<ValidatedDesc>]) -> Result<(), NetError> {
        if let Some((lo, hi)) = self.mem_gap {
            for d in Self::packet_descs(descs) {
                if d.addr < hi && d.addr + u64::from(d.len) > lo {
                    return Err(self.fail(NetError::MemGap { index: d.index }));
                }
            }
        }
        Ok(())
    }

    /// Complete the chain (`written` bytes reported to the driver)
    /// then evaluate the queue's interrupt suppression — the IRQ
    /// decision the VMM turns into `SYS_VM_INJECT_INTERRUPT`.
    fn complete_and_raise(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        qid: u16,
        written: u32,
    ) -> Result<Option<InjectDecision>, NetError> {
        let r = self
            .dev
            .queue_engine_mut(qid)
            .map(|e| e.complete(mem, chain, written));
        match r {
            Some(Ok(_)) => {}
            Some(Err(e)) => {
                return Err(self.fail(NetError::Transport(VirtioPciError::Queue(e))))
            }
            None => {
                return Err(self.fail(NetError::Transport(
                    VirtioPciError::NotifyUnconfiguredQueue { qid },
                )))
            }
        }
        self.dev
            .raise_queue_irq(mem, qid)
            .map_err(NetError::Transport)
    }

    /// Fail with `NEEDS_RESET` latched; the caller returns the error.
    fn fail(&mut self, e: NetError) -> NetError {
        self.dev.set_needs_reset();
        e
    }
}
