//! virtio-net device model — spec §5.1 (lane `w12-virtio-net`,
//! `docs/adr/W12_VIRTIO_NET.md`).
//!
//! Two queues (queue 0 = **receiveq**, queue 1 = **transmitq**) on top of
//! the 31.1 PCI transport and the split-virtqueue engine — no second
//! virtqueue implementation exists here.
//!
//! Offered device features: [`VIRTIO_NET_F_MAC`] only, so the 6-byte
//! `mac` device-cfg field is the single valid cfg member. Every other
//! spec-assigned feature bit is never offered — a driver asking for one
//! draws the transport's `FeaturesRejected`, exactly like the
//! blk/console models.
//!
//! Packet framing is the §5.1.6 header (`virtio_net_hdr`, 12 bytes,
//! all-zero on TX emit, length-checked on RX fill) followed by raw
//! Ethernet payload bytes. The model is a **loopback comfort**: staged
//! host→guest ingress bytes are served on the receiveq; guest TX bytes
//! are handed to the model's [`NetSink`] (the K leg binds a pcap-tap
//! recorder; host pins bind a capture vec). No ARP/NDP/IP parsing —
//! the model moves frames, never interprets them.
//!
//! Failure policy, same doctrine as the blk/console/vsock models
//! (P31-R4/R8): a chain that is *structurally* corrupt or lies about
//! the wire is a named [`NetError`] and the device latches
//! `DEVICE_NEEDS_RESET`. Well-formed packets that merely race teardown
//! complete silently.
//!
//! `no_std`, `forbid(unsafe_code)`, no alloc: staged ingress is a
//! fixed [`RX_PENDING_CAP`]-byte FIFO and TX payloads chunk through a
//! stack buffer — nothing here prints. Evidence class H (host pins
//! `r_w12_virtio_net`); the guest DHCP/ping leg is attempted verbatim
//! in `kernel/logs/w12-virtio-net/` or parked with its blocker named
//! in `docs/tracku/W12_VIRTIO_NET.md`.

#![forbid(unsafe_code)]

use super::guestmem::{GuestMem, MemError};
use super::pci::{InjectDecision, VirtioPciDevice, VirtioPciError};
use super::queue::{AvailChain, TableKind, ValidatedDesc, VirtqError};

/// virtio device id for network (spec §5.1).
pub const VIRTIO_DEV_NET: u16 = 1;
/// Non-transitional PCI device id (`0x1040 + virtio id`).
pub const NET_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_NET;
/// PCI class code in the transport's `{class,subclass,prog_if}` packing:
/// network controller / Ethernet — what QEMU exposes for virtio-net.
pub const NET_CLASS: u32 = 0x02_00_00;

/// Queue count — receiveq + transmitq only; no controlq exists because
/// `VIRTIO_NET_F_CTRL_VQ` is never offered.
pub const NET_NQ: usize = 2;
/// Queue index of the receiveq (device → guest ingress frames).
pub const Q_RX: u16 = 0;
/// Queue index of the transmitq (guest → device egress frames).
pub const Q_TX: u16 = 1;

/// `VIRTIO_NET_F_MAC` (bit 5) — the 6-byte `mac` device-cfg field is valid.
pub const VIRTIO_NET_F_MAC: u64 = 1 << 5;
/// `VIRTIO_NET_F_MRG_RXBUF` (bit 15) — never offered; every RX chain is
/// exactly one header + payload segment run.
pub const VIRTIO_NET_F_MRG_RXBUF: u64 = 1 << 15;
/// `VIRTIO_NET_F_STATUS` (bit 16) — never offered; no status field exists.
pub const VIRTIO_NET_F_STATUS: u64 = 1 << 16;
/// `VIRTIO_NET_F_CTRL_VQ` (bit 17) — never offered; no controlq exists.
pub const VIRTIO_NET_F_CTRL_VQ: u64 = 1 << 17;
/// `VIRTIO_NET_F_MQ` (bit 22) — never offered; one queue pair only.
pub const VIRTIO_NET_F_MQ: u64 = 1 << 22;

/// Every per-device feature this model offers.
pub const NET_FEATURES: u64 = VIRTIO_NET_F_MAC;

/// `virtio_net_config` byte length (spec §5.1.4), the no-MQ layout:
/// `{mac: [u8; 6], status: u16}` — `status` is spec-dead behind the
/// unoffered `VIRTIO_NET_F_STATUS`, so it reads constant zero.
pub const NET_CFG_LEN: usize = 8;
/// MAC byte length.
pub const MAC_LEN: usize = 6;

/// §5.1.6 `virtio_net_hdr` byte length (12 bytes, all zero on TX emit).
pub const NET_HDR_LEN: u32 = 12;

/// Staged ingress capacity in bytes. Ingress the guest has not yet
/// drained is the VMM's obligation — a full FIFO refuses (typed error),
/// it never silently drops.
pub const RX_PENDING_CAP: usize = 8192;
/// TX payloads are copied to the sink in chunks of this size.
pub const TX_CHUNK: usize = 512;

/// Device-cfg image — the §5.1.4 layout with the programmed `mac` live
/// and the `status` field constant zero (STATUS never offered).
#[derive(Debug)]
pub struct NetDeviceCfg {
    img: [u8; NET_CFG_LEN],
}

impl NetDeviceCfg {
    /// Build the image: `{mac, status = 0}`.
    #[must_use]
    pub fn new(mac: [u8; MAC_LEN]) -> Self {
        let mut img = [0u8; NET_CFG_LEN];
        img[0..MAC_LEN].copy_from_slice(&mac);
        // img[6..8] = status — stays 0 (feature never offered).
        Self { img }
    }

    /// The raw image bytes (what the transport serves at `DEVCFG_OFF`).
    #[must_use]
    pub fn image(&self) -> &[u8; NET_CFG_LEN] {
        &self.img
    }

    /// The programmed `mac` field.
    #[must_use]
    pub fn mac(&self) -> [u8; MAC_LEN] {
        [
            self.img[0], self.img[1], self.img[2], self.img[3], self.img[4], self.img[5],
        ]
    }
}

/// The model's defined egress sink — the consumer of every frame the
/// guest puts on the transmitq (header stripped; payload only). The K
/// leg binds a pcap-tap recorder; host pins bind a capture vec. Bytes
/// arrive in chain order in ≤ [`TX_CHUNK`]-byte pieces.
pub trait NetSink {
    /// Consume one chunk of guest egress payload (header already stripped).
    fn emit(&mut self, bytes: &[u8]);
}

impl<F: FnMut(&[u8])> NetSink for F {
    fn emit(&mut self, bytes: &[u8]) {
        self(bytes);
    }
}
/// Named net-model errors. Transport-layer failures carry the
/// transport's [`VirtioPciError`] through unchanged — including which
/// side of the routed/unroutable line they sit on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetError {
    /// Transport-layer failure (notify decode, queue engine, MSI-X).
    /// `NEEDS_RESET` state is whatever the transport's own rule latched.
    Transport(VirtioPciError),
    /// A receiveq chain held a descriptor without `WRITE` — the device
    /// cannot fill a read-only buffer; the chain is a protocol violation.
    RxDescNotWritable {
        /// Descriptor-table index of the offending entry.
        index: u16,
    },
    /// A transmitq chain held a descriptor with `WRITE` — guest egress
    /// buffers are device-readable only.
    TxDescWritable {
        /// Descriptor-table index of the offending entry.
        index: u16,
    },
    /// A receiveq chain is too short for the 12-byte header — the device
    /// cannot frame ingress into it.
    RxChainTooShort {
        /// Payload bytes the chain offers.
        have: u32,
    },
    /// A transmitq chain is too short for the 12-byte header.
    TxChainTooShort {
        /// Payload bytes the chain offers.
        have: u32,
    },
    /// A payload copy failed inside a descriptor the engine had already
    /// bounds-validated — unreachable under a consistent `GuestMem`,
    /// named anyway (never a panic path).
    Payload {
        /// The guest-memory bounds failure.
        source: MemError,
    },
    /// `push_rx` could not stage all of the offered ingress: `staged`
    /// bytes were accepted, `offered - staged` were refused.
    RxPendingFull {
        /// Bytes that made it into the FIFO.
        staged: usize,
        /// Bytes the caller tried to stage.
        offered: usize,
    },
}

impl core::fmt::Display for NetError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use NetError::*;
        let s = match self {
            Transport(_) => "transport error",
            RxDescNotWritable { .. } => "receiveq descriptor not writable",
            TxDescWritable { .. } => "transmitq descriptor writable",
            RxChainTooShort { .. } => "receiveq chain shorter than header",
            TxChainTooShort { .. } => "transmitq chain shorter than header",
            Payload { .. } => "net payload copy failed",
            RxPendingFull { .. } => "net ingress staging full",
        };
        f.write_str(s)
    }
}

/// Outcome of one chain's service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetChain {
    /// Head descriptor index (the used-ring `id`).
    pub head: u16,
    /// Validated descriptor count in the chain.
    pub descs: usize,
    /// RX: frame bytes written into the guest's buffers (header +
    /// payload). TX: payload bytes emitted to the sink (header excluded).
    pub bytes: u64,
}

/// Outcome of one service step — `doorbell`/`service_rx`/`service_tx`
/// consume at most one chain per call (the transport's convention; the
/// VMM loops until `chain` comes back `None`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetStep {
    /// The queue that ran ([`Q_RX`] or [`Q_TX`]).
    pub qid: u16,
    /// The consumed chain, or `None` when nothing was runnable — RX:
    /// no staged ingress or no posted buffers; TX: ring empty.
    pub chain: Option<NetChain>,
    /// The interrupt decision the completion produced (`None` =
    /// suppressed by EVENT_IDX/NO_INTERRUPT, or no chain ran). The VMM
    /// owns the actual `SYS_VM_INJECT_INTERRUPT` call.
    pub irq: Option<InjectDecision>,
}
/// The virtio-net model: the transport core plus the ingress staging
/// FIFO and the programmed cfg image. PCI config, negotiation, I/O BAR
/// decode, doorbell dispatch and MSI-X are all the 31.1 transport's;
/// this type adds the §5.1 device shape and the RX/TX frame mechanics.
#[derive(Debug)]
pub struct VirtioNet<'a> {
    dev: VirtioPciDevice<'a, NET_NQ>,
    rx_pending: [u8; RX_PENDING_CAP],
    rx_len: usize,
}

impl<'a> VirtioNet<'a> {
    /// Build the device: PCI id `0x1041`, network-controller class code,
    /// the §5.1.4 cfg image, `NET_FEATURES` on top of the transport set,
    /// and both queues' max `queue_max_size`.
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
            rx_pending: [0; RX_PENDING_CAP],
            rx_len: 0,
        }
    }

    /// The transport core, read-only — status byte, feature masks, ISR,
    /// BAR bases, queue engines, `queue_notify_gpa`.
    #[must_use]
    pub fn transport(&self) -> &VirtioPciDevice<'a, NET_NQ> {
        &self.dev
    }

    /// Bytes of staged ingress awaiting a posted RX buffer.
    #[must_use]
    pub fn rx_pending_len(&self) -> usize {
        self.rx_len
    }

    /// PCI config-space read — forwarded verbatim.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.cfg_read(offset, size)
    }

    /// PCI config-space write — forwarded verbatim (BAR probe/base and
    /// MSI-X enable are transport semantics; the net layer adds
    /// nothing to them).
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        self.dev.cfg_write(offset, size, value)
    }

    /// I/O BAR read — forwarded verbatim (ISR clear-on-read included).
    pub fn io_read(&mut self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.io_read(port, size)
    }

    /// I/O BAR write — the transport handles every rule; the model adds
    /// one: a status-0 reset drops staged ingress with the rest of the
    /// session state (ingress is bound to a live session, not to a
    /// device back at ACK-less reset).
    pub fn io_write(&mut self, port: u16, size: u8, value: u32) -> Result<(), VirtioPciError> {
        let was = self.dev.device_status();
        let r = self.dev.io_write(port, size, value);
        if was != 0 && self.dev.device_status() == 0 {
            self.rx_len = 0;
        }
        r
    }

    /// Stage host→guest ingress. Stages `min(free, offered)`;
    /// returns `Err(RxPendingFull { staged, offered })` when the FIFO
    /// could not take it all — the refused tail is never silent.
    pub fn push_rx(&mut self, bytes: &[u8]) -> Result<usize, NetError> {
        let free = RX_PENDING_CAP - self.rx_len;
        let n = free.min(bytes.len());
        self.rx_pending[self.rx_len..self.rx_len + n].copy_from_slice(&bytes[..n]);
        self.rx_len += n;
        if n < bytes.len() {
            return Err(NetError::RxPendingFull {
                staged: n,
                offered: bytes.len(),
            });
        }
        Ok(n)
    }

    /// The notify-BAR `Npf` — decode the queue, run its one-chain
    /// service. `qid` is `< NET_NQ` by `notify_decode` construction,
    /// so non-RX is TX.
    pub fn doorbell(
        &mut self,
        mem: &mut GuestMem,
        gpa: u64,
        sink: &mut impl NetSink,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let qid = self.dev.notify_decode(gpa).map_err(NetError::Transport)?;
        if qid == Q_RX {
            self.service_rx(mem, scratch)
        } else {
            self.service_tx(mem, sink, scratch)
        }
    }
    /// Serve the receiveq: if ingress is staged and a chain is posted,
    /// write the 12-byte zero header then the staged bytes across the
    /// chain's writable descriptors in order, drain the FIFO, complete
    /// the chain, evaluate the interrupt. At most one chain per call —
    /// the VMM loops.
    pub fn service_rx(
        &mut self,
        mem: &mut GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        if self.rx_len == 0 {
            return Ok(Self::idle(Q_RX));
        }
        let chain = match self.pop(Q_RX, mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle(Q_RX)),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        // Direction gate: every data descriptor must be device-writable.
        // No byte is written before the whole chain passes.
        for d in Self::data_descs(descs) {
            if !d.writable {
                return Err(self.fail(NetError::RxDescNotWritable { index: d.index }));
            }
        }
        let total: u64 = Self::data_descs(descs).map(|d| u64::from(d.len)).sum();
        if total < u64::from(NET_HDR_LEN) {
            return Err(self.fail(NetError::RxChainTooShort { have: total as u32 }));
        }
        // Frame = zero header + staged ingress, capped by chain capacity.
        let zeros = [0u8; NET_HDR_LEN as usize];
        let mut hdr_off = 0usize;
        let mut consumed = 0usize;
        for d in Self::data_descs(descs) {
            let mut doff = 0u64;
            while hdr_off < zeros.len() && doff < u64::from(d.len) {
                let n = ((zeros.len() - hdr_off) as u64).min(u64::from(d.len) - doff) as usize;
                mem.copy_in(d.addr + doff, &zeros[hdr_off..hdr_off + n])
                    .map_err(|source| self.fail(NetError::Payload { source }))?;
                hdr_off += n;
                doff += n as u64;
            }
            while consumed < self.rx_len && doff < u64::from(d.len) {
                let n = (self.rx_len - consumed).min((u64::from(d.len) - doff) as usize);
                if n == 0 {
                    break;
                }
                mem.copy_in(d.addr + doff, &self.rx_pending[consumed..consumed + n])
                    .map_err(|source| self.fail(NetError::Payload { source }))?;
                consumed += n;
                doff += n as u64;
            }
        }
        self.rx_pending.copy_within(consumed..self.rx_len, 0);
        self.rx_len -= consumed;
        let written = (hdr_off + consumed) as u32;
        let irq = self.complete_and_raise(Q_RX, mem, &chain, written)?;
        Ok(NetStep {
            qid: Q_RX,
            chain: Some(NetChain {
                head: chain.head,
                descs: chain.len,
                bytes: u64::from(written),
            }),
            irq,
        })
    }
    /// Serve the transmitq: pop one chain, gate every data descriptor on
    /// device-readable, skip the 12-byte header, then stream the payload
    /// to the sink in [`TX_CHUNK`] pieces and complete the chain (used
    /// len 0 — the device writes nothing back). At most one chain per
    /// call.
    pub fn service_tx(
        &mut self,
        mem: &mut GuestMem,
        sink: &mut impl NetSink,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let chain = match self.pop(Q_TX, mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle(Q_TX)),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        for d in Self::data_descs(descs) {
            if d.writable {
                return Err(self.fail(NetError::TxDescWritable { index: d.index }));
            }
        }
        let total: u64 = Self::data_descs(descs).map(|d| u64::from(d.len)).sum();
        if total < u64::from(NET_HDR_LEN) {
            return Err(self.fail(NetError::TxChainTooShort { have: total as u32 }));
        }
        let mut emitted = 0u64;
        let mut chunk = [0u8; TX_CHUNK];
        let mut skip = u64::from(NET_HDR_LEN);
        for d in Self::data_descs(descs) {
            let mut off = 0u64;
            if skip > 0 {
                let s = skip.min(u64::from(d.len));
                off += s;
                skip -= s;
            }
            while off < u64::from(d.len) {
                // `addr + off` cannot overflow: addr+len was validated.
                let n = (u64::from(d.len) - off).min(TX_CHUNK as u64) as usize;
                mem.copy_out(d.addr + off, &mut chunk[..n])
                    .map_err(|source| self.fail(NetError::Payload { source }))?;
                sink.emit(&chunk[..n]);
                off += n as u64;
                emitted += n as u64;
            }
        }
        let irq = self.complete_and_raise(Q_TX, mem, &chain, 0)?;
        Ok(NetStep {
            qid: Q_TX,
            chain: Some(NetChain {
                head: chain.head,
                descs: chain.len,
                bytes: emitted,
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

    /// Pop one validated chain off `qid`'s avail ring — the transport's
    /// doorbell semantics mirrored: unconfigured queue is
    /// `NotifyUnconfiguredQueue` + `NEEDS_RESET`; engine violations are
    /// `Queue(..)` + `NEEDS_RESET`.
    fn pop(
        &mut self,
        qid: u16,
        mem: &GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<Option<AvailChain>, NetError> {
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
    /// (`ScratchTooSmall` otherwise), so this is a re-check, not trust.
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

    /// Iterate the chain's data descriptors — every validated desc
    /// except an indirect table's outer shell (spec §2.7.5.3: the
    /// shell's `addr`/`len` name the table itself — never data bytes).
    /// A `Direct` desc ahead of the shell is legal chain data in a
    /// mixed chain and stays.
    fn data_descs(descs: &[Option<ValidatedDesc>]) -> impl Iterator<Item = ValidatedDesc> + '_ {
        let shell = if descs
            .iter()
            .flatten()
            .any(|d| d.table == TableKind::Indirect)
        {
            descs
                .iter()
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
        qid: u16,
        mem: &mut GuestMem,
        chain: &AvailChain,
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
        self.dev.raise_queue_irq(mem, qid).map_err(NetError::Transport)
    }

    /// Fail with `NEEDS_RESET` latched; the caller returns the error.
    fn fail(&mut self, e: NetError) -> NetError {
        self.dev.set_needs_reset();
        e
    }
}
