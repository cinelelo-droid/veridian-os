//! Phase 31.4 — the virtio-vsock device model (virtio spec §5.10;
//! P31-R2..R8, DQ-31-6).
//!
//! Shape (matches the ratified plan row):
//!
//! - One `VirtioPciDevice<3>` core (31.1 transport): queue 0 = **RX**
//!   (device→guest packets), queue 1 = **TX** (guest→device packets),
//!   queue 2 = **event** (`virtio_vsock_event` fills, id
//!   `VIRTIO_VSOCK_EVENT_TRANSPORT_RESET`).
//! - Device config is the 8-byte `virtio_vsock_config` — `guest_cid`
//!   little-endian ([`VSOCK_GUEST_CID`] = 3, the contract's
//!   `VB_VSOCK_GUEST_CID`).
//! - The host CID is read from the spawn spec (DQ-31-6):
//!   [`VsockDevice::new`] takes it as a parameter;
//!   [`DEFAULT_HOST_CID`] = 2 (`VB_VSOCK_HOST_CID`) is the default.
//! - `VIRTIO_VSOCK_TYPE_STREAM` only. No device feature bits are
//!   offered — per spec §5.10.2 "if no feature bit has been
//!   negotiated, the driver SHOULD act as if `VIRTIO_VSOCK_F_STREAM`
//!   has been negotiated"; `F_SEQPACKET` / `F_NO_IMPLIED_STREAM` /
//!   datagram are never offered (a driver asking for them draws the
//!   transport's `FeaturesRejected`).
//! - Stream flow control is honoured per §5.10.6.9: the guest's
//!   `buf_alloc`/`fwd_cnt` advertise its receive window (a peer may
//!   send while `tx_cnt - peer_fwd_cnt < peer_buf_alloc`); ours are
//!   carried on every emitted packet and refreshed via
//!   `CREDIT_UPDATE` when the endpoint drains.
//!
//! Connection direction is **connect-from-guest only** this phase:
//! the model never emits `REQUEST`. A guest `REQUEST` lands on the
//! in-process endpoint surface — [`VsockEndpoint`] — the trait the
//! VB1 accepter binds at the K phase (defined here, wired there).
//!
//! Failure policy, same doctrine as the transport (P31-R4/R8): a
//! packet that is *structurally* corrupt or lies about the wire —
//! short header, `len` over the chain's payload, bogus CIDs, a
//! non-stream `type`, an illegal op/flags, a credit violation — is a
//! named [`VsockError`] and the device latches `DEVICE_NEEDS_RESET`.
//! Well-formed packets that merely race teardown (a `RST` on an
//! already-dead tuple, a `SHUTDOWN`/`RW`/`CREDIT_*` on an unknown
//! tuple, a `REQUEST` to a port the endpoint refuses, a table-full
//! connect) get the protocol answer — `RST` or absorption — and the
//! device stays clean. Nothing panics and nothing is silently
//! dropped.
//!
//! `no_std`, no allocation, `forbid(unsafe_code)` — every table is a
//! fixed-capacity array; exhaustion is a named refusal or a defined
//! empty completion, never a drop. Dormant-compiled in `vmm_smoke`
//! like the rest of `virtio/`; host pins `r31_4` mount this file.

#![forbid(unsafe_code)]

use super::guestmem::{GuestMem, MemError};
use super::pci::{InjectDecision, VirtioPciDevice, VirtioPciError};
use super::queue::{AvailChain, TableKind, ValidatedDesc, VirtqError};

// ── Device identity (spec §5.10.1/§5.10.2 + QEMU's PCI convention) ──

/// virtio device type for vsock.
pub const VSOCK_DEV_TYPE: u16 = 19;
/// Non-transitional PCI device id (`0x1040 + 19`).
pub const VSOCK_PCI_ID: u16 = 0x1040 + VSOCK_DEV_TYPE;
/// PCI class code `{class=0x00, subclass=0xff, prog-if=0x00}` —
/// QEMU's generic `PCI_CLASS_OTHERS` convention for virtio devices
/// that carry no class-specific driver binding (the vendor/device id
/// pair is what binds).
pub const VSOCK_CLASS: u32 = 0x00FF_00;

/// The guest's context id (the contract's `VB_VSOCK_GUEST_CID` = 3).
/// The 8-byte device-cfg image carries exactly this value.
pub const VSOCK_GUEST_CID: u64 = 3;
/// Default host CID when the spawn spec does not supply one
/// (DQ-31-6; `VB_VSOCK_HOST_CID` = 2).
pub const DEFAULT_HOST_CID: u64 = 2;

/// vsock queue count: RX (0), TX (1), EVENT (2).
pub const VSOCK_NQ: usize = 3;
/// Queue index: device→guest packets.
pub const Q_RX: u16 = 0;
/// Queue index: guest→device packets.
pub const Q_TX: u16 = 1;
/// Queue index: `virtio_vsock_event` buffers.
pub const Q_EVENT: u16 = 2;
/// Per-queue max size the device advertises.
pub const VSOCK_QMAX: u16 = 128;

/// The 8-byte device-cfg image: `virtio_vsock_config { le64
/// guest_cid }` fixed at [`VSOCK_GUEST_CID`].
static VSOCK_DEVCFG: [u8; 8] = VSOCK_GUEST_CID.to_le_bytes();

// ── Wire constants (spec §5.10.6; uapi `linux/virtio_vsock.h`) ─────

/// `virtio_vsock_hdr` byte length (44 B, all little-endian).
pub const VSOCK_HDR_LEN: u64 = 44;

/// `type` — stream socket.
pub const VIRTIO_VSOCK_TYPE_STREAM: u16 = 1;
/// `type` — seqpacket socket (never offered by this device).
pub const VIRTIO_VSOCK_TYPE_SEQPACKET: u16 = 2;

/// `op` — invalid/none.
pub const VIRTIO_VSOCK_OP_INVALID: u16 = 0;
/// `op` — connection request (guest→host this phase).
pub const VIRTIO_VSOCK_OP_REQUEST: u16 = 1;
/// `op` — connection accepted (host→guest only).
pub const VIRTIO_VSOCK_OP_RESPONSE: u16 = 2;
/// `op` — abort / refuse.
pub const VIRTIO_VSOCK_OP_RST: u16 = 3;
/// `op` — graceful direction shutdown.
pub const VIRTIO_VSOCK_OP_SHUTDOWN: u16 = 4;
/// `op` — payload-bearing packet.
pub const VIRTIO_VSOCK_OP_RW: u16 = 5;
/// `op` — peer's `buf_alloc`/`fwd_cnt` refresh.
pub const VIRTIO_VSOCK_OP_CREDIT_UPDATE: u16 = 6;
/// `op` — ask the peer to emit a CREDIT_UPDATE.
pub const VIRTIO_VSOCK_OP_CREDIT_REQUEST: u16 = 7;

/// `flags` bit for `SHUTDOWN`: the sender will not receive more data.
pub const VIRTIO_VSOCK_SHUTDOWN_RCV: u32 = 1;
/// `flags` bit for `SHUTDOWN`: the sender will not send more data.
pub const VIRTIO_VSOCK_SHUTDOWN_SEND: u32 = 2;
/// Both shutdown directions.
pub const VIRTIO_VSOCK_SHUTDOWN_BOTH: u32 = VIRTIO_VSOCK_SHUTDOWN_RCV | VIRTIO_VSOCK_SHUTDOWN_SEND;

/// Feature bit: stream supported (implied when nothing negotiates).
pub const VIRTIO_VSOCK_F_STREAM: u64 = 1 << 0;
/// Feature bit: seqpacket supported — never offered.
pub const VIRTIO_VSOCK_F_SEQPACKET: u64 = 1 << 1;
/// Feature bit: stream not implied — never offered.
pub const VIRTIO_VSOCK_F_NO_IMPLIED_STREAM: u64 = 1 << 2;

/// `virtio_vsock_event.id` — transport reset: every connection died.
pub const VIRTIO_VSOCK_EVENT_TRANSPORT_RESET: u32 = 0;
/// `virtio_vsock_event` byte length.
pub const VSOCK_EVENT_LEN: u64 = 4;

/// Well-known CIDs (uapi `vsock_addr`): hypervisor / local / any.
pub const VMADDR_CID_HYPERVISOR: u64 = 0;
/// Loopback context id.
pub const VMADDR_CID_LOCAL: u64 = 1;
/// Wildcard context id.
pub const VMADDR_CID_ANY: u64 = 0xFFFF_FFFF;

// ── Model bounds (closed-capacity, no allocation) ───────────────────

/// Live-connection table bound.
pub const MAX_CONNS: usize = 8;
/// Our advertised receive window per connection — the `buf_alloc`
/// every emitted packet carries (4 KiB; a guest payload per RW
/// packet larger than this can never satisfy credit anyway).
pub const VSOCK_RX_CAP: usize = 4096;
/// Per-connection outbound staging bound (bytes the endpoint has
/// written and the wire has not yet carried).
pub const VSOCK_TX_CAP: usize = 4096;
/// Largest packet the gather buffer holds — header + one full
/// receive window of payload.
pub const PKT_BYTES: usize = VSOCK_HDR_LEN as usize + VSOCK_RX_CAP;
/// Descriptor cap of one parked guest buffer.
pub const MAX_BUF_DESCS: usize = 8;
/// Parked RX-buffer bound (drivers keep a few posted ahead).
pub const MAX_PARKED_RX: usize = 8;
/// Parked event-buffer bound.
pub const MAX_PARKED_EV: usize = 4;
/// Pending-outbound FIFO bound (control headers + data markers).
pub const MAX_PENDING: usize = 16;
/// Interrupt decisions surfaced per service call.
pub const MAX_FX: usize = 16;

/// A decoded `virtio_vsock_hdr` (the 44-byte wire header).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VsockHdr {
    /// Sender context id.
    pub src_cid: u64,
    /// Destination context id.
    pub dst_cid: u64,
    /// Sender port.
    pub src_port: u32,
    /// Destination port.
    pub dst_port: u32,
    /// Payload bytes following the header (RW only).
    pub len: u32,
    /// `VIRTIO_VSOCK_TYPE_*`.
    pub ty: u16,
    /// `VIRTIO_VSOCK_OP_*`.
    pub op: u16,
    /// Op flags (`SHUTDOWN_*` on SHUTDOWN; 0 elsewhere on stream).
    pub flags: u32,
    /// Sender's advertised receive buffer size.
    pub buf_alloc: u32,
    /// Sender's total bytes consumed so far.
    pub fwd_cnt: u32,
}

impl VsockHdr {
    /// Parse the 44 wire bytes (caller checked `bytes.len() == 44`).
    pub fn decode(bytes: &[u8]) -> Self {
        Self {
            src_cid: u64::from_le_bytes(bytes[0..8].try_into().unwrap_or([0; 8])),
            dst_cid: u64::from_le_bytes(bytes[8..16].try_into().unwrap_or([0; 8])),
            src_port: u32::from_le_bytes(bytes[16..20].try_into().unwrap_or([0; 4])),
            dst_port: u32::from_le_bytes(bytes[20..24].try_into().unwrap_or([0; 4])),
            len: u32::from_le_bytes(bytes[24..28].try_into().unwrap_or([0; 4])),
            ty: u16::from_le_bytes(bytes[28..30].try_into().unwrap_or([0; 2])),
            op: u16::from_le_bytes(bytes[30..32].try_into().unwrap_or([0; 2])),
            flags: u32::from_le_bytes(bytes[32..36].try_into().unwrap_or([0; 4])),
            buf_alloc: u32::from_le_bytes(bytes[36..40].try_into().unwrap_or([0; 4])),
            fwd_cnt: u32::from_le_bytes(bytes[40..44].try_into().unwrap_or([0; 4])),
        }
    }

    /// Emit the 44 wire bytes.
    pub fn encode(&self) -> [u8; VSOCK_HDR_LEN as usize] {
        let mut b = [0u8; VSOCK_HDR_LEN as usize];
        b[0..8].copy_from_slice(&self.src_cid.to_le_bytes());
        b[8..16].copy_from_slice(&self.dst_cid.to_le_bytes());
        b[16..20].copy_from_slice(&self.src_port.to_le_bytes());
        b[20..24].copy_from_slice(&self.dst_port.to_le_bytes());
        b[24..28].copy_from_slice(&self.len.to_le_bytes());
        b[28..30].copy_from_slice(&self.ty.to_le_bytes());
        b[30..32].copy_from_slice(&self.op.to_le_bytes());
        b[32..36].copy_from_slice(&self.flags.to_le_bytes());
        b[36..40].copy_from_slice(&self.buf_alloc.to_le_bytes());
        b[40..44].copy_from_slice(&self.fwd_cnt.to_le_bytes());
        b
    }
}

/// Named vsock-surface errors. Every one is a routed-and-illegal
/// guest input: the device latches `DEVICE_NEEDS_RESET` and the only
/// recovery is the status-0 reset write — the same doctrine the
/// transport applies to descriptor violations (P31-R4/R8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VsockError {
    /// A transport/queue failure (`VirtioPciError::Queue(..)` etc.).
    Transport(VirtioPciError),
    /// A guest-memory access inside a validated chain still failed.
    Mem { source: MemError },
    /// TX chain payload shorter than the 44-byte header.
    ShortPacket { have: u64 },
    /// `hdr.len` exceeds the payload the chain actually carries.
    LenMismatch { claimed: u32, have: u64 },
    /// `hdr.len` exceeds the per-packet payload bound
    /// ([`VSOCK_RX_CAP`]).
    PacketTooLarge { len: u32 },
    /// `type` is not `VIRTIO_VSOCK_TYPE_STREAM` (seqpacket/dgram are
    /// never offered — their ops are meaningless here).
    BadType { ty: u16 },
    /// `op` is `INVALID`, out of the 1..=7 range, or direction-illegal
    /// (`RESPONSE` is host→guest only — the model never connects out).
    BadOp { op: u16 },
    /// `flags` carries bits outside the op's legal set (`SHUTDOWN_*`
    /// on SHUTDOWN; zero on every other stream op).
    BadFlags { op: u16, flags: u32 },
    /// `dst_cid` is not this device's host CID (not addressed to us).
    BadDstCid { cid: u64 },
    /// `src_cid` is not the configured guest CID (a lie about who
    /// sent the packet; also catches a guest claiming the host CID).
    BadSrcCid { cid: u64 },
    /// `src_port` or `dst_port` is 0 (reserved).
    BadPort { port: u32 },
    /// `REQUEST` on a 4-tuple that already owns a live connection.
    DupRequest,
    /// Non-RW op carried a nonzero `len` (only RW bears payload).
    LenOnCtrl { op: u16 },
    /// `RW` arrived while the inbound direction was shut (the peer's
    /// `SHUTDOWN_SEND` or our `SHUTDOWN_RCV`).
    InboundShut,
    /// Inbound `RW` would exceed the receive window we advertise:
    /// `peer_tx_cnt + len - fwd_cnt > buf_alloc`.
    CreditExceeded { have: u64, window: u64 },
    /// An RX/event buffer chain carries a non-device-writable
    /// descriptor (the device may only write those buffers).
    RxDescNotWritable { index: u16 },
    /// A TX chain carries a device-writable descriptor (guest→device
    /// traffic is read-only to the device).
    TxDescWritable { index: u16 },
    /// A parked RX buffer cannot hold the next pending packet.
    RxBufTooSmall { need: u64, have: u64 },
    /// A parked event buffer is smaller than `virtio_vsock_event`.
    EventBufTooSmall { have: u64 },
    /// The pending-outbound FIFO is full — the model cannot even
    /// queue the protocol answer the packet requires.
    CtrlBackpressure,
}

impl core::fmt::Display for VsockError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Variant names only — guest addresses/values are redacted.
        use VsockError::*;
        let s = match self {
            Transport(_) => "virtio transport error",
            Mem { .. } => "guest memory access failed",
            ShortPacket { .. } => "packet shorter than vsock header",
            LenMismatch { .. } => "packet len over chain payload",
            PacketTooLarge { .. } => "packet payload too large",
            BadType { .. } => "packet type not stream",
            BadOp { .. } => "packet op illegal",
            BadFlags { .. } => "packet flags illegal",
            BadDstCid { .. } => "packet dst cid not host",
            BadSrcCid { .. } => "packet src cid not guest",
            BadPort { .. } => "packet port zero",
            DupRequest => "duplicate connection request",
            LenOnCtrl { .. } => "control op carried payload len",
            InboundShut => "rw on shut inbound direction",
            CreditExceeded { .. } => "peer exceeded advertised credit",
            RxDescNotWritable { .. } => "rx buffer descriptor not writable",
            TxDescWritable { .. } => "tx chain descriptor writable",
            RxBufTooSmall { .. } => "rx buffer smaller than packet",
            EventBufTooSmall { .. } => "event buffer too small",
            CtrlBackpressure => "outbound control queue full",
        };
        f.write_str(s)
    }
}

// ── Byte queue (per-connection stream staging) ─────────────────────

/// A bounded FIFO byte queue — the same shape `vb1::pipe::Q` carries,
/// kept local so the `virtio` tree stays free of `vb1` paths (the
/// `#[path]` mounts give them different `crate::` roots). The K-phase
/// adapter between `VsockConn` and the VB1 harness drains/fills this.
pub struct ByteQ<const N: usize> {
    buf: [u8; N],
    head: usize,
    len: usize,
}

/// The queue ran out of space — a typed refusal, never a silent drop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QFull;

impl<const N: usize> ByteQ<N> {
    /// An empty queue.
    pub const fn new() -> Self {
        Self {
            buf: [0u8; N],
            head: 0,
            len: 0,
        }
    }

    /// Buffered bytes in stream order.
    pub fn as_slice(&self) -> &[u8] {
        &self.buf[self.head..self.head + self.len]
    }

    /// Buffered byte count.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Empty?
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Free capacity.
    pub fn free(&self) -> usize {
        N - self.len
    }

    /// Drop `n` bytes off the head.
    pub fn consume(&mut self, n: usize) {
        let n = n.min(self.len);
        self.head += n;
        self.len -= n;
        if self.len == 0 {
            self.head = 0;
        }
    }

    /// Append bytes; `Err(QFull)` when capacity is exhausted.
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), QFull> {
        if self.head > 0 && self.head + self.len + bytes.len() > N {
            self.buf.copy_within(self.head..self.head + self.len, 0);
            self.head = 0;
        }
        if self.head + self.len + bytes.len() > N {
            return Err(QFull);
        }
        self.buf[self.head + self.len..self.head + self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }

    /// Discard all buffered bytes.
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

// ── The connection surface (`VsockConn`) ───────────────────────────

/// §5.10.6.9 stream connection state. A connection exists from the
/// guest's `REQUEST` until teardown removes it — `Closed` is the
/// absent slot, not a stored state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnState {
    /// Both directions usable unless a shutdown bit says otherwise.
    Established,
    /// At least one direction was shut (either peer); the connection
    /// is still tracked until both directions are down.
    Closing,
}

/// Endpoint verdict on a guest `REQUEST`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// Answer `RESPONSE`; the connection is established.
    Accept,
    /// Answer `RST`; nothing is tracked.
    Refuse,
}

/// Events delivered to the endpoint's `on_conn` while a connection is
/// live (teardown events arrive before the slot is freed).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnEvent {
    /// The `REQUEST` was accepted and the `RESPONSE` queued — the
    /// endpoint may stage outbound bytes immediately.
    Accepted,
    /// Inbound payload landed in `conn`'s receive queue — drain via
    /// [`VsockConn::recv`].
    Data,
    /// The peer refreshed its credit fields (`buf_alloc`/`fwd_cnt` —
    /// a stalled send may now fit).
    Credit,
    /// The peer's `SHUTDOWN` arrived; `flags` are the `SHUTDOWN_*`
    /// bits it asserted (cumulative).
    PeerShutdown { flags: u8 },
    /// The peer's `RST` arrived — the connection is torn down when the
    /// callback returns.
    PeerReset,
}

/// One live connection — the surface the VB1 accepter rides
/// in-process at the K phase. The endpoint receives `&mut VsockConn`
/// in its callbacks and drives the byte stream through
/// [`VsockConn::recv`]/[`VsockConn::send`] plus the close verbs
/// [`VsockConn::shutdown`]/[`VsockConn::rst`].
pub struct VsockConn {
    peer_cid: u64,
    peer_port: u32,
    local_port: u32,
    state: ConnState,
    /// `SHUTDOWN_*` bits the peer asserted (cumulative).
    peer_shut: u8,
    /// `SHUTDOWN_*` bits we asserted (endpoint-driven).
    our_shut: u8,
    /// The `our_shut` bits already queued onto the wire (each new bit
    /// set re-queues a SHUTDOWN carrying the cumulative mask).
    shut_sent: u8,
    /// Inbound bytes staged for the endpoint (guest→host).
    rx: ByteQ<VSOCK_RX_CAP>,
    /// Outbound bytes staged by the endpoint (host→guest).
    tx: ByteQ<VSOCK_TX_CAP>,
    /// Peer's advertised receive buffer.
    peer_buf_alloc: u32,
    /// Peer's consumed-byte counter.
    peer_fwd_cnt: u32,
    /// Bytes we sent the peer (our `tx_cnt`).
    tx_cnt: u32,
    /// Bytes the peer sent us (its `tx_cnt`, tracked).
    peer_tx_cnt: u32,
    /// Bytes we consumed — the `fwd_cnt` we advertise.
    fwd_cnt: u32,
    /// The rx queue was drained since the last queued credit refresh —
    /// a `CREDIT_UPDATE` is owed to the peer.
    credit_dirty: bool,
    /// Endpoint asked for an abortive close — emit RST then free.
    rst_pending: bool,
    /// `tx` has bytes not yet covered by a `Data` marker in the
    /// pending FIFO.
    data_queued: bool,
}

impl VsockConn {
    fn new(peer_cid: u64, peer_port: u32, local_port: u32, hdr: &VsockHdr) -> Self {
        Self {
            peer_cid,
            peer_port,
            local_port,
            state: ConnState::Established,
            peer_shut: 0,
            our_shut: 0,
            shut_sent: 0,
            rx: ByteQ::new(),
            tx: ByteQ::new(),
            peer_buf_alloc: hdr.buf_alloc,
            peer_fwd_cnt: hdr.fwd_cnt,
            tx_cnt: 0,
            peer_tx_cnt: 0,
            fwd_cnt: 0,
            credit_dirty: false,
            rst_pending: false,
            data_queued: false,
        }
    }

    /// The peer's (guest's) context id.
    pub fn peer_cid(&self) -> u64 {
        self.peer_cid
    }
    /// The peer's port.
    pub fn peer_port(&self) -> u32 {
        self.peer_port
    }
    /// Our local port the guest connected to.
    pub fn local_port(&self) -> u32 {
        self.local_port
    }
    /// Lifecycle state.
    pub fn state(&self) -> ConnState {
        self.state
    }
    /// Peer's cumulative `SHUTDOWN_*` bits.
    pub fn peer_shut(&self) -> u8 {
        self.peer_shut
    }
    /// Our cumulative `SHUTDOWN_*` bits.
    pub fn our_shut(&self) -> u8 {
        self.our_shut
    }
    /// Inbound bytes staged for the endpoint.
    pub fn rx_avail(&self) -> usize {
        self.rx.len()
    }
    /// Free outbound staging capacity.
    pub fn tx_free(&self) -> usize {
        self.tx.free()
    }
    /// Bytes we may still send under the peer's advertised window —
    /// `peer_buf_alloc - (tx_cnt - peer_fwd_cnt)`, saturated at 0. The
    /// counters are spec u32 and wrap by design past 4 GiB, so the
    /// in-flight difference is modular; a `peer_fwd_cnt` ahead of
    /// `tx_cnt` (hostile or wrapped) reads as max-inflight, never
    /// negative.
    pub fn peer_credit(&self) -> u64 {
        let inflight = u64::from(self.tx_cnt.wrapping_sub(self.peer_fwd_cnt));
        u64::from(self.peer_buf_alloc).saturating_sub(inflight)
    }
    /// Bytes the peer may still send us under our advertised window —
    /// `VSOCK_RX_CAP - (peer_tx_cnt - fwd_cnt)` with the same modular
    /// u32 difference.
    pub fn our_credit(&self) -> u64 {
        let inflight = u64::from(self.peer_tx_cnt.wrapping_sub(self.fwd_cnt));
        (VSOCK_RX_CAP as u64).saturating_sub(inflight)
    }
    /// The `fwd_cnt` we advertise (bytes consumed so far).
    pub fn fwd_cnt(&self) -> u32 {
        self.fwd_cnt
    }
    /// The `tx_cnt` we advertise (bytes sent so far).
    pub fn tx_cnt(&self) -> u32 {
        self.tx_cnt
    }
    /// Bytes the peer has sent us (its `tx_cnt`, tracked).
    pub fn peer_tx_cnt(&self) -> u32 {
        self.peer_tx_cnt
    }
    /// The peer's advertised receive buffer.
    pub fn peer_buf_alloc(&self) -> u32 {
        self.peer_buf_alloc
    }
    /// The peer's consumed-byte counter (its `fwd_cnt`).
    pub fn peer_fwd_cnt(&self) -> u32 {
        self.peer_fwd_cnt
    }

    /// Drain inbound bytes into `out` — the endpoint's read verb.
    /// Every byte consumed advances the advertised `fwd_cnt` and arms
    /// a `CREDIT_UPDATE` on the next flush.
    pub fn recv(&mut self, out: &mut [u8]) -> usize {
        let n = out.len().min(self.rx.len());
        out[..n].copy_from_slice(&self.rx.as_slice()[..n]);
        self.rx.consume(n);
        if n > 0 {
            self.fwd_cnt = self.fwd_cnt.wrapping_add(n as u32);
            self.credit_dirty = true;
        }
        n
    }

    /// Stage outbound bytes — the endpoint's write verb. Returns the
    /// count accepted (bounded by [`VSOCK_TX_CAP`] staging); the wire
    /// carries them once a parked RX buffer and peer credit allow.
    /// Bytes offered after we shut our send direction are refused.
    pub fn send(&mut self, bytes: &[u8]) -> usize {
        if self.our_shut & VIRTIO_VSOCK_SHUTDOWN_SEND as u8 != 0 {
            return 0;
        }
        let n = bytes.len().min(self.tx.free());
        if n == 0 {
            return 0;
        }
        // `n <= free` so push cannot fail; `QFull` stays a typed
        // refusal on the defensive path.
        if self.tx.push(&bytes[..n]).is_err() {
            return 0;
        }
        self.data_queued = true;
        n
    }

    /// Graceful close — assert `SHUTDOWN_*` bits (sent on the next
    /// flush). Asserting `SEND` also makes later [`send`](Self::send)
    /// calls refuse.
    pub fn shutdown(&mut self, flags: u8) {
        self.our_shut |= flags & VIRTIO_VSOCK_SHUTDOWN_BOTH as u8;
        if self.our_shut != 0 {
            self.state = ConnState::Closing;
        }
    }

    /// Abortive close — an RST goes out on the next flush and the
    /// connection is freed. Staged rx/tx bytes die with it.
    pub fn rst(&mut self) {
        self.rst_pending = true;
    }

    /// Endpoint introspection — the pending RST abort flag.
    pub fn rst_pending(&self) -> bool {
        self.rst_pending
    }

    /// Counter seeding for the host pin suite — the r31_10 credit-wrap
    /// pins install a post-4 GiB counter state directly rather than
    /// streaming 4 GiB through the wire. `cfg(test)`: absent from the
    /// vehicle build.
    #[cfg(test)]
    pub fn seed_rx_counters(&mut self, peer_tx_cnt: u32, fwd_cnt: u32) {
        self.peer_tx_cnt = peer_tx_cnt;
        self.fwd_cnt = fwd_cnt;
    }
}

/// The in-process endpoint a guest connection lands on — the trait
/// the VB1 accepter binds at the K phase (defined here, wired there;
/// `vmm_smoke` never constructs a real one this phase).
///
/// The model calls `on_connect` synchronously inside a `REQUEST`'s
/// dispatch and `on_conn` for each live-connection event. During
/// `on_conn` the endpoint uses `conn`'s verbs; the wire emissions they
/// stage drain on the enclosing flush.
pub trait VsockEndpoint {
    /// Verdict for an inbound `REQUEST` at `local_port` from
    /// `(peer_cid, peer_port)` — `Accept` answers `RESPONSE`,
    /// `Refuse` answers `RST`.
    fn on_connect(&mut self, local_port: u32, peer_cid: u64, peer_port: u32) -> Verdict;
    /// One live-connection event.
    fn on_conn(&mut self, conn: &mut VsockConn, event: ConnEvent);
}

/// An endpoint that refuses every connect — the device still answers
/// `RST` correctly with nothing bound.
pub struct NullEndpoint;

impl VsockEndpoint for NullEndpoint {
    fn on_connect(&mut self, _local_port: u32, _peer_cid: u64, _peer_port: u32) -> Verdict {
        Verdict::Refuse
    }
    fn on_conn(&mut self, _conn: &mut VsockConn, _event: ConnEvent) {}
}

// ── Parked buffers and the pending FIFO ─────────────────────────────

/// A parked guest buffer — an RX/event chain's descriptor geometry
/// copied out at park time (the pop scratch is borrowed only for the
/// doorbell drain).
#[derive(Clone, Copy)]
struct ParkedBuf {
    head: u16,
    cap: u64,
    descs: [Option<ValidatedDesc>; MAX_BUF_DESCS],
    ndescs: usize,
}

/// A fixed-capacity FIFO of parked buffers.
struct Parked<const N: usize> {
    bufs: [Option<ParkedBuf>; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Parked<N> {
    const fn new() -> Self {
        Self {
            bufs: [None; N],
            head: 0,
            len: 0,
        }
    }
    fn len(&self) -> usize {
        self.len
    }
    fn is_full(&self) -> bool {
        self.len >= N
    }
    fn pop(&mut self) -> Option<ParkedBuf> {
        if self.len == 0 {
            return None;
        }
        let b = self.bufs[self.head];
        self.bufs[self.head] = None;
        self.head = (self.head + 1) % N;
        self.len -= 1;
        b
    }
    /// `Err(())` when full — the caller completes the buffer empty.
    fn push(&mut self, b: ParkedBuf) -> Result<(), ()> {
        if self.is_full() {
            return Err(());
        }
        let tail = (self.head + self.len) % N;
        self.bufs[tail] = Some(b);
        self.len += 1;
        Ok(())
    }
    fn front(&self) -> Option<&ParkedBuf> {
        if self.len == 0 {
            None
        } else {
            self.bufs[self.head].as_ref()
        }
    }
    fn clear(&mut self) {
        self.bufs = [None; N];
        self.head = 0;
        self.len = 0;
    }
}

/// A pending outbound emission — control headers and per-connection
/// data markers share one FIFO so wire order is the event order.
#[derive(Clone, Copy)]
enum Pending {
    /// Header-only packet (`RESPONSE`/`RST`/`SHUTDOWN`/`CREDIT_UPDATE`).
    Ctrl(VsockHdr),
    /// The slot's `tx` queue has bytes to flush — the payload is
    /// chopped to buffer space and peer credit at fill time.
    Data(usize),
}

/// A fixed-capacity FIFO of `Pending` entries.
struct Pend {
    buf: [Option<Pending>; MAX_PENDING],
    head: usize,
    len: usize,
}

impl Pend {
    const fn new() -> Self {
        Self {
            buf: [None; MAX_PENDING],
            head: 0,
            len: 0,
        }
    }
    fn len(&self) -> usize {
        self.len
    }
    fn push(&mut self, p: Pending) -> Result<(), VsockError> {
        if self.len >= MAX_PENDING {
            return Err(VsockError::CtrlBackpressure);
        }
        let tail = (self.head + self.len) % MAX_PENDING;
        self.buf[tail] = Some(p);
        self.len += 1;
        Ok(())
    }
    /// Push, latching `NEEDS_RESET` on `pci` when the FIFO is full —
    /// a `CtrlBackpressure` failure. The model could not even queue
    /// the protocol answer it owes, and absorbing the drop would
    /// leave a popped-never-completed TX chain with no guest-visible
    /// recovery — the same disposition `on_conn_pkt` gives every
    /// internal-invariant arm of the identical error. Field-disjoint
    /// (`pending`/`pci`) so a live `conns` borrow may cross the call.
    fn pend(
        &mut self,
        p: Pending,
        pci: &mut VirtioPciDevice<'_, VSOCK_NQ>,
    ) -> Result<(), VsockError> {
        match self.push(p) {
            Ok(()) => Ok(()),
            Err(e) => {
                pci.set_needs_reset();
                Err(e)
            }
        }
    }
    fn pop(&mut self) -> Option<Pending> {
        if self.len == 0 {
            return None;
        }
        let p = self.buf[self.head];
        self.buf[self.head] = None;
        self.head = (self.head + 1) % MAX_PENDING;
        self.len -= 1;
        p
    }
    fn front(&self) -> Option<&Pending> {
        if self.len == 0 {
            None
        } else {
            self.buf[self.head].as_ref()
        }
    }
    /// A `Data(slot)` marker already rides the FIFO?
    fn has_data(&self, slot: usize) -> bool {
        let mut i = 0;
        while i < self.len {
            let idx = (self.head + i) % MAX_PENDING;
            if let Some(Pending::Data(s)) = self.buf[idx] {
                if s == slot {
                    return true;
                }
            }
            i += 1;
        }
        false
    }
    /// Drop every `Data(slot)` marker — called when a conn slot is
    /// allocated so a marker pushed under a previous owner can never
    /// head-of-line the FIFO behind the fresh conn's empty `tx`.
    /// Order of the surviving entries is preserved.
    fn drop_data(&mut self, slot: usize) {
        let mut w = 0usize;
        let mut i = 0;
        while i < self.len {
            let p = self.buf[(self.head + i) % MAX_PENDING];
            if !matches!(p, Some(Pending::Data(s)) if s == slot) {
                self.buf[(self.head + w) % MAX_PENDING] = p;
                w += 1;
            }
            i += 1;
        }
        // Vacate the tail slots the compaction shrank past.
        while w < self.len {
            self.buf[(self.head + w) % MAX_PENDING] = None;
            w += 1;
        }
        self.len = w;
    }
    fn clear(&mut self) {
        self.buf = [None; MAX_PENDING];
        self.head = 0;
        self.len = 0;
    }
}

/// The virtio-vsock device model. Owns the 31.1 transport core plus
/// the connection table and the buffer bookkeeping the wire needs.
pub struct VsockDevice<'a> {
    pci: VirtioPciDevice<'a, VSOCK_NQ>,
    host_cid: u64,
    conns: [Option<VsockConn>; MAX_CONNS],
    parked_rx: Parked<MAX_PARKED_RX>,
    parked_ev: Parked<MAX_PARKED_EV>,
    pending: Pend,
    /// A `TRANSPORT_RESET` event is owed to the driver (armed by the
    /// device-reset transition; delivered once, on the next parked
    /// event buffer after queues are re-enabled).
    reset_event: bool,
    /// Gather/scatter buffer for one packet (header + payload).
    pkt: [u8; PKT_BYTES],
}

/// What a doorbell/pump service did — the VMM turns `injects` into
/// `SYS_VM_INJECT_INTERRUPT` calls.
#[derive(Clone, Copy, Debug)]
pub struct VsockOutcome {
    /// Queue the doorbell decoded to (`u16::MAX` for a pure pump).
    pub qid: u16,
    /// Avail chains consumed from the doorbell queue.
    pub chains: u16,
    /// Used entries published across all queues this service.
    pub completed: u16,
    /// MSI-X injection decisions in emission order — `Some(d)` per
    /// evaluated interrupt (`d` itself encodes inject/masked/unmapped/
    /// disabled), a `None` entry means `needs_irq` suppressed it.
    pub injects: [Option<InjectDecision>; MAX_FX],
    /// Live prefix length of `injects`.
    pub n_injects: usize,
}

impl VsockOutcome {
    fn new(qid: u16) -> Self {
        Self {
            qid,
            chains: 0,
            completed: 0,
            injects: [None; MAX_FX],
            n_injects: 0,
        }
    }

    /// The live interrupt decisions.
    pub fn inject_list(&self) -> &[Option<InjectDecision>] {
        &self.injects[..self.n_injects]
    }
}

impl<'a> VsockDevice<'a> {
    /// A vsock device: guest CID fixed at [`VSOCK_GUEST_CID`] (the
    /// device-cfg image), host CID from the spawn spec — pass
    /// [`DEFAULT_HOST_CID`] (2) when it supplies none (DQ-31-6).
    #[must_use]
    pub fn new(host_cid: u64, ram_len: u64) -> Self {
        Self {
            pci: VirtioPciDevice::new(
                VSOCK_PCI_ID,
                VSOCK_CLASS,
                &VSOCK_DEVCFG,
                0, // no device feature bits — stream is implied (§5.10.2)
                VSOCK_QMAX,
                ram_len,
            ),
            host_cid,
            conns: [const { None }; MAX_CONNS],
            parked_rx: Parked::new(),
            parked_ev: Parked::new(),
            pending: Pend::new(),
            reset_event: false,
            pkt: [0u8; PKT_BYTES],
        }
    }

    /// The transport core (config space, I/O BAR, negotiation,
    /// doorbell decode) — the pin suite's builders drive it directly.
    pub fn pci(&self) -> &VirtioPciDevice<'a, VSOCK_NQ> {
        &self.pci
    }

    /// Mutable transport core.
    pub fn pci_mut(&mut self) -> &mut VirtioPciDevice<'a, VSOCK_NQ> {
        &mut self.pci
    }

    /// The configured host CID (spawn spec, default 2).
    pub fn host_cid(&self) -> u64 {
        self.host_cid
    }

    /// The guest CID the device config advertises.
    pub fn guest_cid(&self) -> u64 {
        VSOCK_GUEST_CID
    }

    /// Live connection slot access (slot order = insertion order).
    pub fn conn(&self, slot: usize) -> Option<&VsockConn> {
        self.conns.get(slot).and_then(|c| c.as_ref())
    }

    /// Mutable slot access — endpoint-side verbs outside a callback.
    pub fn conn_mut(&mut self, slot: usize) -> Option<&mut VsockConn> {
        self.conns.get_mut(slot).and_then(|c| c.as_mut())
    }

    /// Find a live connection by its 4-tuple
    /// `(peer_cid, peer_port) → local_port`.
    pub fn find_conn(&self, peer_cid: u64, peer_port: u32, local_port: u32) -> Option<usize> {
        let mut i = 0;
        while i < MAX_CONNS {
            if let Some(c) = &self.conns[i] {
                if c.peer_cid == peer_cid && c.peer_port == peer_port && c.local_port == local_port
                {
                    return Some(i);
                }
            }
            i += 1;
        }
        None
    }

    /// Count of live connections.
    pub fn conn_count(&self) -> usize {
        self.conns.iter().filter(|c| c.is_some()).count()
    }

    /// Parked RX buffers awaiting packets.
    pub fn parked_rx_len(&self) -> usize {
        self.parked_rx.len()
    }

    /// Parked event buffers.
    pub fn parked_ev_len(&self) -> usize {
        self.parked_ev.len()
    }

    /// A TRANSPORT_RESET event is armed but undelivered.
    pub fn reset_event_pending(&self) -> bool {
        self.reset_event
    }

    // ── pci delegates (the reset transition is observed here) ──────

    /// `io_write` delegate — watches for the status-0 reset write: a
    /// reset drops every connection, clears parked buffers and the
    /// pending FIFO, and arms the `TRANSPORT_RESET` event the next
    /// event buffer carries to the driver (spec §5.10.6.10).
    pub fn io_write(&mut self, port: u16, size: u8, value: u32) -> Result<(), VirtioPciError> {
        let was = self.pci.device_status();
        let r = self.pci.io_write(port, size, value);
        if was != 0 && self.pci.device_status() == 0 {
            self.on_device_reset();
        }
        r
    }

    /// `io_read` delegate.
    pub fn io_read(&mut self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.pci.io_read(port, size)
    }

    /// `cfg_read` delegate.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.pci.cfg_read(offset, size)
    }

    /// `cfg_write` delegate.
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        self.pci.cfg_write(offset, size, value)
    }

    fn on_device_reset(&mut self) {
        self.conns = [const { None }; MAX_CONNS];
        self.parked_rx.clear();
        self.parked_ev.clear();
        self.pending.clear();
        self.reset_event = true;
    }

    /// Latch `NEEDS_RESET` and return the named violation — the one
    /// routed-and-illegal path the suite pins.
    fn fail(&mut self, e: VsockError) -> VsockError {
        self.pci.set_needs_reset();
        e
    }

    // ── emission helpers ───────────────────────────────────────────

    /// Queue a header-only control packet answering `dst`'s tuple —
    /// the cid/ports flip (host→guest); `buf_alloc`/`fwd_cnt` carry
    /// the connection's snapshot where the caller has one
    /// (`fwd_cnt = 0` here is the dead-tuple/new-conn case, which the
    /// peer ignores on RST-class packets).
    fn emit_hdr(&mut self, dst: &VsockHdr, op: u16, flags: u32) -> Result<(), VsockError> {
        self.pending.pend(Pending::Ctrl(VsockHdr {
            src_cid: self.host_cid,
            dst_cid: dst.src_cid,
            src_port: dst.dst_port,
            dst_port: dst.src_port,
            len: 0,
            ty: VIRTIO_VSOCK_TYPE_STREAM,
            op,
            flags,
            buf_alloc: VSOCK_RX_CAP as u32,
            fwd_cnt: 0,
        }), &mut self.pci)
    }

    /// Queue an RST answering `hdr`'s tuple.
    fn emit_rst(&mut self, dst: &VsockHdr) -> Result<(), VsockError> {
        self.emit_hdr(dst, VIRTIO_VSOCK_OP_RST, 0)
    }

    /// The chain's validated prefix of `scratch` — `pop_avail`'s
    /// `walk_chain` bound `chain.len` to the scratch length
    /// (`ScratchTooSmall` otherwise), so this is a re-check, not trust.
    fn chain_descs<'s>(
        &mut self,
        scratch: &'s [Option<ValidatedDesc>],
        chain: &AvailChain,
    ) -> Result<&'s [Option<ValidatedDesc>], VsockError> {
        scratch.get(..chain.len).ok_or_else(|| {
            self.fail(VsockError::Transport(VirtioPciError::Queue(
                VirtqError::ScratchTooSmall {
                    need: chain.len,
                    have: scratch.len(),
                },
            )))
        })
    }

    /// Iterate a chain's data descriptors — every validated desc except
    /// an indirect table's outer shell. The engine pushes the shell
    /// into scratch as the last `TableKind::Direct` entry immediately
    /// before the table's `Indirect` entries, so the shell is exactly
    /// that last `Direct` desc iff any `Indirect` desc exists (spec
    /// §2.7.5.3: the shell's `addr`/`len` name the table itself — never
    /// packet bytes — and its `WRITE` flag carries no direction
    /// meaning). A `Direct` desc ahead of the shell is legal chain data
    /// in a mixed chain and stays.
    fn data_descs(descs: &[Option<ValidatedDesc>]) -> impl Iterator<Item = ValidatedDesc> + '_ {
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

    /// Write `bytes` across a parked buffer's descriptors (each a
    /// validated writable range).
    fn scatter_write(mem: &mut GuestMem, buf: &ParkedBuf, bytes: &[u8]) -> Result<(), VsockError> {
        let mut off = 0usize;
        let mut i = 0;
        while i < buf.ndescs && off < bytes.len() {
            if let Some(d) = buf.descs[i] {
                let room = (d.len as usize).min(bytes.len() - off);
                mem.copy_in(d.addr, &bytes[off..off + room])
                    .map_err(|source| VsockError::Mem { source })?;
                off += room;
            }
            i += 1;
        }
        Ok(())
    }

    /// Read `out` from a TX chain's data descriptors, `skip` chain
    /// payload bytes in. Returns the count actually copied
    /// (≤ `out.len()`).
    fn gather_read(
        mem: &GuestMem,
        descs: &[Option<ValidatedDesc>],
        skip: u64,
        out: &mut [u8],
    ) -> Result<usize, VsockError> {
        let mut skipped = 0u64;
        let mut filled = 0usize;
        for d in Self::data_descs(descs) {
            if filled >= out.len() {
                break;
            }
            if skipped + u64::from(d.len) <= skip {
                skipped += u64::from(d.len);
                continue;
            }
            // Past the skip point the offset saturates to 0 — `skipped`
            // overshoots `skip` after a partially-read desc.
            let d_off = skip.saturating_sub(skipped) as usize;
            let room = (d.len as usize - d_off).min(out.len() - filled);
            mem.copy_out(d.addr + d_off as u64, &mut out[filled..filled + room])
                .map_err(|source| VsockError::Mem { source })?;
            filled += room;
            skipped += u64::from(d.len);
        }
        Ok(filled)
    }

    /// Publish `written` bytes on `chain.head`'s used entry, then run
    /// the queue's interrupt evaluation; the decision lands in
    /// `out.injects` (`None` entry = `needs_irq` suppressed it).
    fn complete_irq(
        &mut self,
        mem: &mut GuestMem,
        qid: u16,
        head: u16,
        written: u32,
        out: &mut VsockOutcome,
    ) -> Result<(), VsockError> {
        // `complete` consumes `chain.head` only — the parked/TX chain's
        // descriptor list has already served its purpose.
        let chain = AvailChain {
            head,
            len: 0,
            total_bytes: 0,
        };
        let Some(engine) = self.pci.queue_engine_mut(qid) else {
            let e = VirtioPciError::QueueSelectOutOfRange { sel: qid };
            self.pci.set_needs_reset();
            return Err(VsockError::Transport(e));
        };
        engine
            .complete(mem, &chain, written)
            .map_err(|e| VsockError::Transport(VirtioPciError::Queue(e)))?;
        match self.pci.raise_queue_irq(mem, qid) {
            Ok(d) => {
                out.completed = out.completed.saturating_add(1);
                if out.n_injects < MAX_FX {
                    out.injects[out.n_injects] = d;
                    out.n_injects += 1;
                }
                Ok(())
            }
            Err(e) => Err(VsockError::Transport(e)),
        }
    }

    /// Copy a chain's data-descriptor geometry into a `ParkedBuf` —
    /// the indirect shell is never parked (it names the table, not a
    /// writable range). `Err(())` when the chain carries more than
    /// `MAX_BUF_DESCS` data descriptors; a shell does not count
    /// against the bound.
    fn park_buf(descs: &[Option<ValidatedDesc>], chain: &AvailChain) -> Result<ParkedBuf, ()> {
        let mut out = [None; MAX_BUF_DESCS];
        let mut n = 0usize;
        for d in Self::data_descs(descs) {
            if n >= MAX_BUF_DESCS {
                return Err(());
            }
            out[n] = Some(d);
            n += 1;
        }
        Ok(ParkedBuf {
            head: chain.head,
            cap: chain.total_bytes,
            descs: out,
            ndescs: n,
        })
    }

    // ── doorbell service ───────────────────────────────────────────

    /// Service a notify-region doorbell: decode the queue, drain its
    /// available ring, then flush outbound work. `ep` receives the
    /// connect verdict and per-connection callbacks.
    ///
    /// Queue roles: `Q_RX` — posted buffers park for outbound packets;
    /// `Q_TX` — each chain is one inbound packet, validated then
    /// dispatched; `Q_EVENT` — buffers park for the `TRANSPORT_RESET`
    /// event. Errors latch `DEVICE_NEEDS_RESET` (routed violation) or
    /// return clean (unroutable doorbell — the transport's rule).
    pub fn service_doorbell<E: VsockEndpoint>(
        &mut self,
        mem: &mut GuestMem,
        gpa: u64,
        ep: &mut E,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<VsockOutcome, VsockError> {
        let qid = self.pci.notify_decode(gpa).map_err(VsockError::Transport)?;
        if self.pci.queue_engine(qid).is_none() {
            let e = VirtioPciError::NotifyUnconfiguredQueue { qid };
            self.pci.set_needs_reset();
            return Err(VsockError::Transport(e));
        }
        let mut out = VsockOutcome::new(qid);
        loop {
            let popped = match self.pci.queue_engine_mut(qid) {
                Some(engine) => engine.pop_avail(mem, scratch),
                None => {
                    let e = VirtioPciError::NotifyUnconfiguredQueue { qid };
                    self.pci.set_needs_reset();
                    return Err(VsockError::Transport(e));
                }
            };
            let chain = match popped {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(e) => {
                    return Err(self.fail(VsockError::Transport(VirtioPciError::Queue(e))));
                }
            };
            out.chains = out.chains.saturating_add(1);
            match qid {
                Q_RX => self.on_rx_chain(mem, &chain, scratch, &mut out)?,
                Q_TX => self.on_tx_chain(mem, &chain, scratch, ep, &mut out)?,
                Q_EVENT => self.on_ev_chain(mem, &chain, scratch, &mut out)?,
                _ => {
                    // `notify_decode` bounds qid < NQ == 3; fail closed
                    // anyway, never panic.
                    self.pci.set_needs_reset();
                    return Err(VsockError::Transport(
                        VirtioPciError::QueueSelectOutOfRange { sel: qid },
                    ));
                }
            }
        }
        self.flush(mem, &mut out)?;
        Ok(out)
    }

    /// Flush without a doorbell — endpoint-initiated sends/closes and
    /// a pending reset event drain into parked buffers here. The VMM
    /// calls this whenever its endpoint produced work outside an exit.
    pub fn pump(&mut self, mem: &mut GuestMem) -> Result<VsockOutcome, VsockError> {
        let mut out = VsockOutcome::new(u16::MAX);
        self.flush(mem, &mut out)?;
        Ok(out)
    }

    /// RX-queue chain: every data descriptor must be device-writable
    /// (an indirect shell names the table, not a buffer, and is not
    /// gated or parked), then the buffer parks. A full park ring — or
    /// a chain carrying more than `MAX_BUF_DESCS` data descriptors —
    /// hands the buffer back with an empty (`len = 0`) completion:
    /// the driver reposts; nothing is silently held, and an oversized
    /// chain consumed with an empty completion cannot livelock the
    /// avail ring the way a repost-and-refail loop would.
    fn on_rx_chain(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        scratch: &[Option<ValidatedDesc>],
        out: &mut VsockOutcome,
    ) -> Result<(), VsockError> {
        let descs = self.chain_descs(scratch, chain)?;
        for d in Self::data_descs(descs) {
            if !d.writable {
                return Err(self.fail(VsockError::RxDescNotWritable { index: d.index }));
            }
        }
        match Self::park_buf(descs, chain) {
            Ok(b) => {
                if self.parked_rx.is_full() {
                    self.complete_irq(mem, Q_RX, chain.head, 0, out)?;
                } else {
                    let _ = self.parked_rx.push(b);
                }
            }
            Err(()) => {
                self.complete_irq(mem, Q_RX, chain.head, 0, out)?;
            }
        }
        Ok(())
    }

    /// EVENT-queue chain: buffers park exactly like RX (the indirect
    /// shell is neither gated nor parked); when a `TRANSPORT_RESET` is
    /// armed the buffer is filled immediately.
    fn on_ev_chain(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        scratch: &[Option<ValidatedDesc>],
        out: &mut VsockOutcome,
    ) -> Result<(), VsockError> {
        let descs = self.chain_descs(scratch, chain)?;
        for d in Self::data_descs(descs) {
            if !d.writable {
                return Err(self.fail(VsockError::RxDescNotWritable { index: d.index }));
            }
        }
        match Self::park_buf(descs, chain) {
            Ok(b) => {
                if self.reset_event {
                    self.fill_event(mem, b, out)?;
                } else if self.parked_ev.is_full() {
                    self.complete_irq(mem, Q_EVENT, chain.head, 0, out)?;
                } else {
                    let _ = self.parked_ev.push(b);
                }
            }
            Err(()) => {
                self.complete_irq(mem, Q_EVENT, chain.head, 0, out)?;
            }
        }
        Ok(())
    }

    /// Fill an event buffer with the armed `TRANSPORT_RESET` event and
    /// complete it; an undersized buffer is a named violation.
    fn fill_event(
        &mut self,
        mem: &mut GuestMem,
        buf: ParkedBuf,
        out: &mut VsockOutcome,
    ) -> Result<(), VsockError> {
        if buf.cap < VSOCK_EVENT_LEN {
            return Err(self.fail(VsockError::EventBufTooSmall { have: buf.cap }));
        }
        Self::scatter_write(mem, &buf, &VIRTIO_VSOCK_EVENT_TRANSPORT_RESET.to_le_bytes())?;
        self.reset_event = false;
        self.complete_irq(mem, Q_EVENT, buf.head, VSOCK_EVENT_LEN as u32, out)
    }

    // ── inbound (TX-queue) packet path ─────────────────────────────

    /// One TX chain = one packet: gather the 44-byte header, run the
    /// fixed validation order (structure → length → cids → ports →
    /// type → op → flags → per-op payload), dispatch, then complete
    /// the chain empty.
    fn on_tx_chain<E: VsockEndpoint>(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        scratch: &[Option<ValidatedDesc>],
        ep: &mut E,
        out: &mut VsockOutcome,
    ) -> Result<(), VsockError> {
        let descs = self.chain_descs(scratch, chain)?;
        for d in Self::data_descs(descs) {
            if d.writable {
                return Err(self.fail(VsockError::TxDescWritable { index: d.index }));
            }
        }
        let total = chain.total_bytes;
        if total < VSOCK_HDR_LEN {
            return Err(self.fail(VsockError::ShortPacket { have: total }));
        }
        // Header first — exactly 44 bytes across the descriptor
        // boundary (the payload leg gathers separately). `data_descs`
        // skips an indirect shell — its `len` is already excluded from
        // `total_bytes`, and its `addr` names the table, never packet
        // bytes.
        let got = Self::gather_read(mem, descs, 0, &mut self.pkt[..VSOCK_HDR_LEN as usize])?;
        if got as u64 != VSOCK_HDR_LEN {
            return Err(self.fail(VsockError::ShortPacket { have: got as u64 }));
        }
        let hdr = VsockHdr::decode(&self.pkt[..VSOCK_HDR_LEN as usize]);

        // ── fixed validation order (equal inputs, equal errors) ──
        if u64::from(hdr.len) > total - VSOCK_HDR_LEN {
            return Err(self.fail(VsockError::LenMismatch {
                claimed: hdr.len,
                have: total - VSOCK_HDR_LEN,
            }));
        }
        if hdr.len > VSOCK_RX_CAP as u32 {
            return Err(self.fail(VsockError::PacketTooLarge { len: hdr.len }));
        }
        if hdr.dst_cid != self.host_cid {
            return Err(self.fail(VsockError::BadDstCid { cid: hdr.dst_cid }));
        }
        if hdr.src_cid != VSOCK_GUEST_CID {
            return Err(self.fail(VsockError::BadSrcCid { cid: hdr.src_cid }));
        }
        if hdr.src_port == 0 || hdr.dst_port == 0 {
            return Err(self.fail(VsockError::BadPort {
                port: hdr.src_port.min(hdr.dst_port),
            }));
        }
        if hdr.ty != VIRTIO_VSOCK_TYPE_STREAM {
            return Err(self.fail(VsockError::BadType { ty: hdr.ty }));
        }
        match hdr.op {
            VIRTIO_VSOCK_OP_REQUEST
            | VIRTIO_VSOCK_OP_RST
            | VIRTIO_VSOCK_OP_SHUTDOWN
            | VIRTIO_VSOCK_OP_RW
            | VIRTIO_VSOCK_OP_CREDIT_UPDATE
            | VIRTIO_VSOCK_OP_CREDIT_REQUEST => {}
            _ => {
                return Err(self.fail(VsockError::BadOp { op: hdr.op }));
            }
        }
        let legal_flags = if hdr.op == VIRTIO_VSOCK_OP_SHUTDOWN {
            VIRTIO_VSOCK_SHUTDOWN_BOTH
        } else {
            0
        };
        if hdr.flags & !legal_flags != 0 {
            return Err(self.fail(VsockError::BadFlags {
                op: hdr.op,
                flags: hdr.flags,
            }));
        }
        if hdr.op != VIRTIO_VSOCK_OP_RW && hdr.len != 0 {
            return Err(self.fail(VsockError::LenOnCtrl { op: hdr.op }));
        }

        // Payload — only RW carries any, and the credit check bounds
        // it to `VSOCK_RX_CAP` before it lands.
        if hdr.op == VIRTIO_VSOCK_OP_RW && hdr.len > 0 {
            let got = Self::gather_read(
                mem,
                descs,
                VSOCK_HDR_LEN,
                &mut self.pkt[VSOCK_HDR_LEN as usize..],
            )?;
            if got as u32 != hdr.len {
                return Err(self.fail(VsockError::LenMismatch {
                    claimed: hdr.len,
                    have: got as u64,
                }));
            }
        }

        self.dispatch(&hdr, ep)?;
        self.complete_irq(mem, Q_TX, chain.head, 0, out)
    }

    /// Dispatch a validated inbound packet. The connection-table rules:
    /// `REQUEST` creates a slot (or draws `RST`); a non-`REQUEST`/
    /// `RST` on an unknown tuple is answered `RST`; a `RST` on an
    /// unknown tuple is absorbed (the out-of-order/duplicate case —
    /// legal teardown noise).
    fn dispatch<E: VsockEndpoint>(&mut self, hdr: &VsockHdr, ep: &mut E) -> Result<(), VsockError> {
        let idx = self.find_conn(hdr.src_cid, hdr.src_port, hdr.dst_port);
        match hdr.op {
            VIRTIO_VSOCK_OP_REQUEST => {
                if idx.is_some() {
                    return Err(self.fail(VsockError::DupRequest));
                }
                self.on_request(hdr, ep)
            }
            VIRTIO_VSOCK_OP_RST => match idx {
                Some(i) => {
                    if let Some(mut c) = self.conns[i].take() {
                        ep.on_conn(&mut c, ConnEvent::PeerReset);
                    }
                    Ok(())
                }
                // Out-of-order/duplicate RST — absorbed, device clean.
                None => Ok(()),
            },
            _ => match idx {
                Some(i) => self.on_conn_pkt(i, hdr, ep),
                // Packet for a dead tuple — the protocol answer is RST.
                None => self.emit_rst(hdr),
            },
        }
    }

    /// `REQUEST` → endpoint verdict → `RESPONSE` (slot stays, the
    /// endpoint's `Accepted` callback may stage a greeting) or `RST`
    /// (refuse; also the table-full path — a bounded-capacity refusal
    /// is the protocol answer, not a fault). The endpoint only ever
    /// sees feasible connects: the slot check precedes the verdict.
    fn on_request<E: VsockEndpoint>(
        &mut self,
        hdr: &VsockHdr,
        ep: &mut E,
    ) -> Result<(), VsockError> {
        let slot = match self.conns.iter().position(|c| c.is_none()) {
            Some(s) => s,
            None => return self.emit_rst(hdr),
        };
        if ep.on_connect(hdr.dst_port, hdr.src_cid, hdr.src_port) == Verdict::Refuse {
            return self.emit_rst(hdr);
        }
        // RESPONSE precedes anything the endpoint stages in the
        // Accepted callback — wire order is connection order.
        self.emit_hdr(hdr, VIRTIO_VSOCK_OP_RESPONSE, 0)?;
        let mut conn = VsockConn::new(hdr.src_cid, hdr.src_port, hdr.dst_port, hdr);
        ep.on_conn(&mut conn, ConnEvent::Accepted);
        // A `Data(slot)` marker outliving the slot's previous owner
        // would head-of-line the FIFO behind the fresh conn's empty
        // staging — drop it as part of the alloc.
        self.pending.drop_data(slot);
        self.conns[slot] = Some(conn);
        // Whatever the callback staged (data / shutdown / rst) queues
        // behind the RESPONSE in FIFO order.
        self.sync_conns()
    }

    /// A live-connection packet: `SHUTDOWN`/`RW`/`CREDIT_UPDATE`/
    /// `CREDIT_REQUEST` (`RST` is handled in `dispatch`; `RESPONSE`
    /// already failed validation).
    fn on_conn_pkt<E: VsockEndpoint>(
        &mut self,
        i: usize,
        hdr: &VsockHdr,
        ep: &mut E,
    ) -> Result<(), VsockError> {
        // Credit fields refresh on every packet of the live conn.
        if let Some(c) = self.conns[i].as_mut() {
            c.peer_buf_alloc = hdr.buf_alloc;
            c.peer_fwd_cnt = hdr.fwd_cnt;
        }
        match hdr.op {
            VIRTIO_VSOCK_OP_SHUTDOWN => {
                let flags = (hdr.flags & VIRTIO_VSOCK_SHUTDOWN_BOTH) as u8;
                let conn = match self.conns[i].as_mut() {
                    Some(c) => c,
                    None => return Err(self.fail(VsockError::CtrlBackpressure)),
                };
                conn.peer_shut |= flags;
                if conn.peer_shut != 0 {
                    conn.state = ConnState::Closing;
                }
                ep.on_conn(conn, ConnEvent::PeerShutdown { flags });
                // The conn stays put — `sync_conns` emits the
                // endpoint's answering SHUTDOWN and frees the slot
                // once both directions are fully shut.
                Ok(())
            }
            VIRTIO_VSOCK_OP_RW => {
                {
                    let c = match self.conns[i].as_ref() {
                        Some(c) => c,
                        None => return Err(self.fail(VsockError::CtrlBackpressure)),
                    };
                    if c.peer_shut & VIRTIO_VSOCK_SHUTDOWN_SEND as u8 != 0
                        || c.our_shut & VIRTIO_VSOCK_SHUTDOWN_RCV as u8 != 0
                    {
                        return Err(self.fail(VsockError::InboundShut));
                    }
                    // The credit rule: the peer may have at most
                    // `buf_alloc` bytes in flight past our `fwd_cnt`.
                    // The counters are spec u32 and wrap past 4 GiB —
                    // the in-flight difference is modular, then the
                    // packet's add lands in u64.
                    let inflight = u64::from(c.peer_tx_cnt.wrapping_sub(c.fwd_cnt));
                    let would = inflight + u64::from(hdr.len);
                    if would > VSOCK_RX_CAP as u64 {
                        return Err(self.fail(VsockError::CreditExceeded {
                            have: would,
                            window: VSOCK_RX_CAP as u64,
                        }));
                    }
                }
                if hdr.len > 0 {
                    let c = match self.conns[i].as_mut() {
                        Some(c) => c,
                        None => return Err(self.fail(VsockError::CtrlBackpressure)),
                    };
                    c.peer_tx_cnt = c.peer_tx_cnt.wrapping_add(hdr.len);
                    // The credit check bounds `len` to the rx queue's
                    // free space; a defensive `QFull` maps to the same
                    // named violation rather than a silent drop.
                    let free = c.rx.free() as u64;
                    let pushed = c.rx.push(
                        &self.pkt
                            [VSOCK_HDR_LEN as usize..VSOCK_HDR_LEN as usize + hdr.len as usize],
                    );
                    if pushed.is_err() {
                        return Err(self.fail(VsockError::CreditExceeded {
                            have: u64::from(hdr.len),
                            window: free,
                        }));
                    }
                }
                let c = match self.conns[i].as_mut() {
                    Some(c) => c,
                    None => return Err(self.fail(VsockError::CtrlBackpressure)),
                };
                ep.on_conn(c, ConnEvent::Data);
                Ok(())
            }
            VIRTIO_VSOCK_OP_CREDIT_UPDATE => {
                let c = match self.conns[i].as_mut() {
                    Some(c) => c,
                    None => return Err(self.fail(VsockError::CtrlBackpressure)),
                };
                ep.on_conn(c, ConnEvent::Credit);
                Ok(())
            }
            VIRTIO_VSOCK_OP_CREDIT_REQUEST => {
                // Answer with our current window snapshot.
                let fwd_cnt = match self.conns[i].as_ref() {
                    Some(c) => c.fwd_cnt,
                    None => return Err(self.fail(VsockError::CtrlBackpressure)),
                };
                self.pending.pend(Pending::Ctrl(VsockHdr {
                    src_cid: self.host_cid,
                    dst_cid: hdr.src_cid,
                    src_port: hdr.dst_port,
                    dst_port: hdr.src_port,
                    len: 0,
                    ty: VIRTIO_VSOCK_TYPE_STREAM,
                    op: VIRTIO_VSOCK_OP_CREDIT_UPDATE,
                    flags: 0,
                    buf_alloc: VSOCK_RX_CAP as u32,
                    fwd_cnt,
                }), &mut self.pci)
            }
            _ => {
                // `dispatch` already excluded every other op; fail
                // closed anyway.
                Err(self.fail(VsockError::BadOp { op: hdr.op }))
            }
        }
    }

    // ── outbound (RX-queue) fill ───────────────────────────────────

    /// Drain the pending FIFO into parked RX buffers, then deliver a
    /// pending `TRANSPORT_RESET` into a parked event buffer. Interrupt
    /// evaluation runs per completion via [`Self::complete_irq`].
    fn flush(&mut self, mem: &mut GuestMem, out: &mut VsockOutcome) -> Result<(), VsockError> {
        // Endpoint-staged work enters the FIFO here: send() data
        // markers, rst() aborts, shutdown() asserts, and the
        // CREDIT_UPDATE a drained rx owes.
        self.sync_conns()?;
        loop {
            if self.pending.len() == 0 {
                break;
            }
            let Some(buf) = self.parked_rx.front().copied() else {
                break;
            };
            match self.pending.front().copied() {
                Some(Pending::Ctrl(hdr)) => {
                    if buf.cap < VSOCK_HDR_LEN {
                        return Err(self.fail(VsockError::RxBufTooSmall {
                            need: VSOCK_HDR_LEN,
                            have: buf.cap,
                        }));
                    }
                    let _ = self.pending.pop();
                    let buf = match self.parked_rx.pop() {
                        Some(b) => b,
                        None => break,
                    };
                    Self::scatter_write(mem, &buf, &hdr.encode())?;
                    self.complete_irq(mem, Q_RX, buf.head, VSOCK_HDR_LEN as u32, out)?;
                }
                Some(Pending::Data(slot)) => {
                    // Decide the payload chop inside the conn borrow;
                    // `self.pkt`/`self.conns`/`self.parked_rx` are
                    // disjoint fields so the staging copies are legal
                    // inside it.
                    let emit = match self.conns.get_mut(slot).and_then(|c| c.as_mut()) {
                        None => {
                            // Dead conn — the marker is consumed and
                            // its staged bytes died with the slot.
                            let _ = self.pending.pop();
                            None
                        }
                        Some(c) => {
                            if buf.cap < VSOCK_HDR_LEN + 1 {
                                return Err(self.fail(VsockError::RxBufTooSmall {
                                    need: VSOCK_HDR_LEN + 1,
                                    have: buf.cap,
                                }));
                            }
                            let room = buf.cap - VSOCK_HDR_LEN;
                            let n = (c.tx.len() as u64).min(c.peer_credit()).min(room) as usize;
                            if n == 0 {
                                // Stalled on peer credit (the
                                // buf_alloc=0 path) — head-of-line:
                                // the FIFO keeps wire order.
                                break;
                            }
                            let hb = VsockHdr {
                                src_cid: self.host_cid,
                                dst_cid: c.peer_cid,
                                src_port: c.local_port,
                                dst_port: c.peer_port,
                                len: n as u32,
                                ty: VIRTIO_VSOCK_TYPE_STREAM,
                                op: VIRTIO_VSOCK_OP_RW,
                                flags: 0,
                                buf_alloc: VSOCK_RX_CAP as u32,
                                fwd_cnt: c.fwd_cnt,
                            }
                            .encode();
                            self.pkt[..VSOCK_HDR_LEN as usize].copy_from_slice(&hb);
                            self.pkt[VSOCK_HDR_LEN as usize..VSOCK_HDR_LEN as usize + n]
                                .copy_from_slice(&c.tx.as_slice()[..n]);
                            c.tx.consume(n);
                            c.tx_cnt = c.tx_cnt.wrapping_add(n as u32);
                            Some(n)
                        }
                    };
                    let Some(n) = emit else { continue };
                    let buf = match self.parked_rx.pop() {
                        Some(b) => b,
                        None => break,
                    };
                    let written = VSOCK_HDR_LEN as usize + n;
                    Self::scatter_write(mem, &buf, &self.pkt[..written])?;
                    self.complete_irq(mem, Q_RX, buf.head, written as u32, out)?;
                    // Marker consumed when the conn's staging drained;
                    // a partial chop leaves it at the head for the
                    // next parked buffer.
                    let drained = match self.conns.get_mut(slot).and_then(|c| c.as_mut()) {
                        Some(c) => {
                            c.data_queued = !c.tx.is_empty();
                            c.tx.is_empty()
                        }
                        None => true,
                    };
                    if drained {
                        let _ = self.pending.pop();
                    }
                }
                None => {
                    let _ = self.pending.pop();
                }
            }
        }
        // A pending TRANSPORT_RESET rides the event queue — deliver on
        // the first parked event buffer.
        if self.reset_event {
            if let Some(buf) = self.parked_ev.pop() {
                self.fill_event(mem, buf, out)?;
            }
        }
        Ok(())
    }

    /// Sweep live conns for endpoint-staged work into the pending
    /// FIFO: `send()` data markers, `rst()` aborts, `shutdown()` bits
    /// not yet on the wire, and the CREDIT_UPDATE a drained rx owes.
    fn sync_conns(&mut self) -> Result<(), VsockError> {
        let mut i = 0;
        while i < MAX_CONNS {
            let Some(c) = self.conns[i].as_mut() else {
                i += 1;
                continue;
            };
            if c.rst_pending {
                // Abortive close: staged data dies with the conn; the
                // RST carries the tuple and the slot frees now (the
                // packet still rides the FIFO order).
                c.tx.clear();
                c.rst_pending = false;
                let hdr = VsockHdr {
                    src_cid: self.host_cid,
                    dst_cid: c.peer_cid,
                    src_port: c.local_port,
                    dst_port: c.peer_port,
                    len: 0,
                    ty: VIRTIO_VSOCK_TYPE_STREAM,
                    op: VIRTIO_VSOCK_OP_RST,
                    flags: 0,
                    buf_alloc: VSOCK_RX_CAP as u32,
                    fwd_cnt: c.fwd_cnt,
                };
                self.pending.pend(Pending::Ctrl(hdr), &mut self.pci)?;
                self.conns[i] = None;
                i += 1;
                continue;
            }
            if c.data_queued && !self.pending.has_data(i) {
                self.pending.pend(Pending::Data(i), &mut self.pci)?;
                c.data_queued = false;
            }
            if c.our_shut != c.shut_sent {
                let hdr = VsockHdr {
                    src_cid: self.host_cid,
                    dst_cid: c.peer_cid,
                    src_port: c.local_port,
                    dst_port: c.peer_port,
                    len: 0,
                    ty: VIRTIO_VSOCK_TYPE_STREAM,
                    op: VIRTIO_VSOCK_OP_SHUTDOWN,
                    flags: u32::from(c.our_shut),
                    buf_alloc: VSOCK_RX_CAP as u32,
                    fwd_cnt: c.fwd_cnt,
                };
                c.shut_sent = c.our_shut;
                self.pending.pend(Pending::Ctrl(hdr), &mut self.pci)?;
            }
            if c.credit_dirty {
                c.credit_dirty = false;
                let hdr = VsockHdr {
                    src_cid: self.host_cid,
                    dst_cid: c.peer_cid,
                    src_port: c.local_port,
                    dst_port: c.peer_port,
                    len: 0,
                    ty: VIRTIO_VSOCK_TYPE_STREAM,
                    op: VIRTIO_VSOCK_OP_CREDIT_UPDATE,
                    flags: 0,
                    buf_alloc: VSOCK_RX_CAP as u32,
                    fwd_cnt: c.fwd_cnt,
                };
                self.pending.pend(Pending::Ctrl(hdr), &mut self.pci)?;
            }
            // Both directions fully shut → the connection closes (the
            // endpoint's own SHUTDOWN completed the pair).
            let drop_conn = c.peer_shut == VIRTIO_VSOCK_SHUTDOWN_BOTH as u8
                && c.our_shut == VIRTIO_VSOCK_SHUTDOWN_BOTH as u8;
            if drop_conn {
                self.conns[i] = None;
            }
            i += 1;
        }
        Ok(())
    }
}
