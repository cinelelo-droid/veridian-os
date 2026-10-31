//! Shared VB1 wire machinery for both session endpoints — stream
//! decode, emitted frames, the tag tables §5.2 binds, the event ring
//! both machines surface to their local consumer, and the per-op
//! shape tables (request/response class, direction legality) the
//! legality matrix is built from.
//!
//! Total over the wire space: every byte pattern decodes or names its
//! §6 ERR code; every table access is bounds-checked; nothing panics.

use super::contract::*;
use super::pipe::Q;

// ── Stream decode (§7 steps 1–2) ─────────────────────────────────────

/// Outcome of decoding the head of a byte stream. Total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    /// Not enough bytes yet — feed `n` more to finish header/payload.
    Need(usize),
    /// One frame decoded: `consumed` bytes off the head (`VB_HDR_LEN +
    /// hdr.len`), header. Class/op/payload-field checks are the
    /// session machine's, not the decoder's.
    Frame { consumed: usize, hdr: VbHeader },
    /// Framing failure (§2/§6: bad magic or `len > VB_MAX_PAYLOAD`) —
    /// one typed ERR on the wire, then the stream closes; a peer that
    /// cannot be resynchronized is never trusted with a second frame.
    Fatal(u32),
}

/// Decode the head of `buf`. `decode_header` + waiting for `len`
/// payload bytes is all the transport owes us; everything past the
/// header's own bounds is session-level legality.
pub fn try_decode(buf: &[u8]) -> Decode {
    if buf.len() < VB_HDR_LEN {
        return Decode::Need(VB_HDR_LEN - buf.len());
    }
    let mut raw = [0u8; VB_HDR_LEN];
    raw.copy_from_slice(&buf[..VB_HDR_LEN]);
    let hdr = match decode_header(&raw) {
        Ok(h) => h,
        Err(code) => return Decode::Fatal(code),
    };
    let total = VB_HDR_LEN + hdr.len as usize;
    if buf.len() < total {
        return Decode::Need(total - buf.len());
    }
    Decode::Frame {
        consumed: total,
        hdr,
    }
}

// ── Payload readers (caller has bounds-checked `p.len()`) ────────────

pub fn r16(p: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([p[o], p[o + 1]])
}
pub fn r32(p: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([p[o], p[o + 1], p[o + 2], p[o + 3]])
}
pub fn r64(p: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(p[o..o + 8].try_into().unwrap_or([0; 8]))
}

// ── Emitted frames ───────────────────────────────────────────────────

/// Largest payload an endpoint emit ever needs: the ERR tail bound
/// (`code:u32, orig_class:u16, orig_op:u16` + `detail ≤
/// VB_ERR_DETAIL_MAX`). Outbound request payloads the caller authors
/// are bounded by the same cap — the wire itself allows
/// `VB_MAX_PAYLOAD`, but the harness's own emits never need more.
pub const EMIT_PAY_CAP: usize = 8 + VB_ERR_DETAIL_MAX as usize;

/// A frame the session machine wants on the wire.
#[derive(Clone)]
pub struct Emit {
    pub class: u16,
    pub op: u16,
    pub tag: u32,
    pub pay: [u8; EMIT_PAY_CAP],
    pub plen: usize,
}

impl Emit {
    pub fn new(class: u16, op: u16, tag: u32) -> Self {
        Emit {
            class,
            op,
            tag,
            pay: [0u8; EMIT_PAY_CAP],
            plen: 0,
        }
    }

    /// `{code:u32, orig_class:u16, orig_op:u16}` — the ERR surface
    /// (§5.1); `detail` omitted (the bound permits, the pins need only
    /// the typed code).
    pub fn err(code: u32, orig_class: u16, orig_op: u16, tag: u32) -> Self {
        let mut e = Emit::new(VB_CLASS_CTL, VB_OP_ERR, tag);
        e.put_u32(code);
        e.put_u16(orig_class);
        e.put_u16(orig_op);
        e
    }

    pub fn put_u16(&mut self, v: u16) -> bool {
        self.put(&v.to_le_bytes())
    }
    pub fn put_u32(&mut self, v: u32) -> bool {
        self.put(&v.to_le_bytes())
    }
    pub fn put_u64(&mut self, v: u64) -> bool {
        self.put(&v.to_le_bytes())
    }
    pub fn put(&mut self, bytes: &[u8]) -> bool {
        if self.plen + bytes.len() > EMIT_PAY_CAP {
            return false;
        }
        self.pay[self.plen..self.plen + bytes.len()].copy_from_slice(bytes);
        self.plen += bytes.len();
        true
    }

    /// The wire header for this emit (`len` = the payload it carries).
    pub fn header(&self) -> VbHeader {
        VbHeader {
            len: self.plen as u32,
            class: self.class,
            op: self.op,
            tag: self.tag,
        }
    }

    /// Serialize header + payload; returns bytes written. `out` must
    /// hold at least `VB_HDR_LEN + self.plen`.
    pub fn encode(&self, out: &mut [u8]) -> usize {
        let hb = encode_header(&self.header());
        out[..VB_HDR_LEN].copy_from_slice(&hb);
        out[VB_HDR_LEN..VB_HDR_LEN + self.plen].copy_from_slice(&self.pay[..self.plen]);
        VB_HDR_LEN + self.plen
    }

    /// Serialize straight into a stream queue.
    pub fn write_to<const N: usize>(&self, q: &mut Q<N>) -> bool {
        let mut buf = [0u8; VB_HDR_LEN + EMIT_PAY_CAP];
        let n = self.encode(&mut buf);
        q.push(&buf[..n]).is_ok()
    }
}

// ── Op shape tables (§5) ─────────────────────────────────────────────

/// Whether an op is request-class (exactly one answer owed) or
/// response-class (answers a named request-id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Request,
    Response,
}

/// §5's "answered by" column: request-class ops are the rows that name
/// a response; everything else is response-class.
pub const fn flow(class: u16, op: u16) -> Option<Flow> {
    Some(match (class, op) {
        (VB_CLASS_CTL, VB_OP_HELLO)
        | (VB_CLASS_CTL, VB_OP_EXPORT)
        | (VB_CLASS_CTL, VB_OP_ATTACH)
        | (VB_CLASS_CTL, VB_OP_DETACH)
        | (VB_CLASS_CTL, VB_OP_BYE)
        | (VB_CLASS_CTL, VB_OP_PING)
        | (VB_CLASS_FUNC, VB_OP_FUNC_REQ) => Flow::Request,
        (VB_CLASS_CTL, VB_OP_HELLO_ACK)
        | (VB_CLASS_CTL, VB_OP_EXPORT_ACK)
        | (VB_CLASS_CTL, VB_OP_ATTACH_ACK)
        | (VB_CLASS_CTL, VB_OP_DETACH_ACK)
        | (VB_CLASS_CTL, VB_OP_BYE_ACK)
        | (VB_CLASS_CTL, VB_OP_ERR)
        | (VB_CLASS_CTL, VB_OP_PONG)
        | (VB_CLASS_FUNC, VB_OP_FUNC_RESP) => Flow::Response,
        _ => return None,
    })
}

/// Which end of the wire a machine speaks for — the accepter (`vmm`,
/// A) or the connector (`vbridge`, C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Accepter,
    Connector,
}

/// §5's direction column: whether `(class, op)` may arrive inbound at
/// `role`. A direction violation is `VB_ERR_BAD_STATE` (§5 table note).
pub const fn dir_legal(role: Role, class: u16, op: u16) -> bool {
    match (class, op) {
        // ↔ rows.
        (VB_CLASS_CTL, VB_OP_DETACH)
        | (VB_CLASS_CTL, VB_OP_DETACH_ACK)
        | (VB_CLASS_CTL, VB_OP_BYE)
        | (VB_CLASS_CTL, VB_OP_BYE_ACK)
        | (VB_CLASS_CTL, VB_OP_ERR)
        | (VB_CLASS_CTL, VB_OP_PING)
        | (VB_CLASS_CTL, VB_OP_PONG) => true,
        // C→A rows.
        (VB_CLASS_CTL, VB_OP_HELLO)
        | (VB_CLASS_CTL, VB_OP_EXPORT)
        | (VB_CLASS_CTL, VB_OP_ATTACH_ACK)
        | (VB_CLASS_FUNC, VB_OP_FUNC_RESP) => matches!(role, Role::Accepter),
        // A→C rows.
        (VB_CLASS_CTL, VB_OP_HELLO_ACK)
        | (VB_CLASS_CTL, VB_OP_EXPORT_ACK)
        | (VB_CLASS_CTL, VB_OP_ATTACH)
        | (VB_CLASS_FUNC, VB_OP_FUNC_REQ) => matches!(role, Role::Connector),
        _ => false,
    }
}

/// The response op a request-class op is answered by — keyed on
/// (class, op) since op spaces are per-class (`ERR` answers any
/// request — §5's "or ERR" on every row).
pub const fn response_op(class: u16, request_op: u16) -> u16 {
    match (class, request_op) {
        (VB_CLASS_CTL, VB_OP_HELLO) => VB_OP_HELLO_ACK,
        (VB_CLASS_CTL, VB_OP_EXPORT) => VB_OP_EXPORT_ACK,
        (VB_CLASS_CTL, VB_OP_ATTACH) => VB_OP_ATTACH_ACK,
        (VB_CLASS_CTL, VB_OP_DETACH) => VB_OP_DETACH_ACK,
        (VB_CLASS_CTL, VB_OP_BYE) => VB_OP_BYE_ACK,
        (VB_CLASS_CTL, VB_OP_PING) => VB_OP_PONG,
        (VB_CLASS_FUNC, VB_OP_FUNC_REQ) => VB_OP_FUNC_RESP,
        _ => 0,
    }
}

// ── Tag tables (§5.2) ────────────────────────────────────────────────

pub const INFLIGHT_CAP: usize = VB_MAX_INFLIGHT as usize;

/// One in-flight request-id: the tag, the op sent under it, and an
/// auxiliary value the sender needs matched on the answer (PING's
/// full nonce, ATTACH's export id, DETACH/FUNC_REQ's fh, EXPORT's
/// table slot on the connector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagEnt {
    pub tag: u32,
    pub op: u16,
    pub aux: u64,
}

/// A direction's outstanding-request window, bounded by
/// `VB_MAX_INFLIGHT` — a request arriving past the window is
/// `VB_ERR_INFLIGHT_FULL`, never a dropped frame.
pub struct TagTable {
    ent: [Option<TagEnt>; INFLIGHT_CAP],
    n: usize,
}

impl TagTable {
    pub const fn new() -> Self {
        TagTable {
            ent: [const { None }; INFLIGHT_CAP],
            n: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn get(&self, tag: u32) -> Option<TagEnt> {
        let mut i = 0;
        while i < INFLIGHT_CAP {
            if let Some(e) = self.ent[i] {
                if e.tag == tag {
                    return Some(e);
                }
            }
            i += 1;
        }
        None
    }

    pub fn contains(&self, tag: u32) -> bool {
        self.get(tag).is_some()
    }

    /// Insert; `Err(VB_ERR_INFLIGHT_FULL)` past the window — the
    /// refusal is typed, never a drop.
    pub fn add(&mut self, tag: u32, op: u16, aux: u64) -> Result<(), u32> {
        if self.n >= INFLIGHT_CAP {
            return Err(VB_ERR_INFLIGHT_FULL);
        }
        let mut i = 0;
        while i < INFLIGHT_CAP {
            if self.ent[i].is_none() {
                self.ent[i] = Some(TagEnt { tag, op, aux });
                self.n += 1;
                return Ok(());
            }
            i += 1;
        }
        Err(VB_ERR_INFLIGHT_FULL)
    }

    /// Resolve a tag (the response consumes it).
    pub fn take(&mut self, tag: u32) -> Option<TagEnt> {
        let mut i = 0;
        while i < INFLIGHT_CAP {
            if let Some(e) = self.ent[i] {
                if e.tag == tag {
                    self.ent[i] = None;
                    self.n -= 1;
                    return Some(e);
                }
            }
            i += 1;
        }
        None
    }

    /// Take one arbitrary live entry (drain order is unspecified).
    pub fn take_any(&mut self) -> Option<TagEnt> {
        let mut i = 0;
        while i < INFLIGHT_CAP {
            if self.ent[i].is_some() {
                let e = self.ent[i];
                self.ent[i] = None;
                self.n -= 1;
                return e;
            }
            i += 1;
        }
        None
    }

    pub fn clear(&mut self) {
        self.ent = [const { None }; INFLIGHT_CAP];
        self.n = 0;
    }
}

/// Mint a nonzero tag not currently live in `used` (§5.2: request ops
/// never carry `VB_TAG_NONE`; an id is unique among the sender's
/// in-flight set). Bounded by construction — the window is 64 entries
/// in a u32 space.
pub fn mint_tag(next: &mut u32, used: &TagTable) -> u32 {
    loop {
        *next = next.wrapping_add(1);
        if *next != VB_TAG_NONE && !used.contains(*next) {
            return *next;
        }
    }
}

// ── Local-consumer events + the frame outcome ────────────────────────

/// What the machine surfaces to its local consumer — every event is a
/// typed result; nothing is a silent success and nothing panics.
/// `Err` carries the peer's ERR frame fields verbatim; a session
/// teardown surfaces each abandoned in-flight request as
/// `Err{VB_ERR_FAULT, ..}` (§3.6/§6's local-surface rule).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Accepter answered HELLO — session open at this epoch.
    HelloDone { epoch: u32 },
    /// Connector accepted HELLO_ACK — session open.
    SessionOpen { epoch: u32, features: u32 },
    /// An export id was minted/acked.
    Exported { export_id: u32 },
    /// An attachment completed (either direction).
    Attached { fh: u32, export_id: u32 },
    /// An fh died on the wire (either direction, either sender).
    Detached { fh: u32 },
    /// Connector: a function request needs service (deferred mode).
    FuncReq { fh: u32, func_op: u32, tag: u32 },
    /// Accepter: a function response arrived.
    FuncResp { fh: u32, status: u32, body_len: usize },
    /// PONG echoed our nonce.
    Pong { nonce: u64 },
    /// A peer ERR frame (or the locally surfaced VB_ERR_FAULT of an
    /// epoch-abandoned request: `orig_class`/`orig_op` name the op we
    /// sent, `tag` its request-id).
    Err {
        code: u32,
        orig_class: u16,
        orig_op: u16,
        tag: u32,
    },
    /// Peer tore down (BYE received).
    Bye { reason: u32 },
    /// The stream died (any cause).
    Closed,
}

pub const EV_CAP: usize = 16;

/// Bounded event ring — overflow drops oldest and counts the drop
/// (the count itself is observable; pins drain promptly).
pub struct Events {
    ring: [Event; EV_CAP],
    head: usize,
    len: usize,
    pub dropped: u32,
}

impl Events {
    pub const fn new() -> Self {
        Events {
            ring: [const { Event::Closed }; EV_CAP],
            head: 0,
            len: 0,
            dropped: 0,
        }
    }

    pub fn push(&mut self, e: Event) {
        if self.len == EV_CAP {
            self.head = (self.head + 1) % EV_CAP;
            self.len -= 1;
            self.dropped += 1;
        }
        let tail = (self.head + self.len) % EV_CAP;
        self.ring[tail] = e;
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<Event> {
        if self.len == 0 {
            return None;
        }
        let e = self.ring[self.head];
        self.head = (self.head + 1) % EV_CAP;
        self.len -= 1;
        Some(e)
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Per-feed tally — every outcome a typed result, counted.
#[derive(Clone, Copy, Debug, Default)]
pub struct FeedReport {
    pub frames: u32,
    pub emitted: u32,
    pub closed: bool,
    pub tx_dropped: u32,
}

/// The shared feed loop both endpoints ride: pull complete frames off
/// `rx`, pass each to `on_frame`, push whatever it emits into `tx`.
/// A `Decode::Fatal` gets its one ERR then terminates the stream;
/// `Outcome::close` terminates it too. Returns `(report, terminated)`
/// — the endpoint marks itself closed and drains `rx` on `terminated`.
pub fn pump_frames<const M: usize, const N: usize, F>(
    rx: &mut Q<M>,
    tx: &mut Q<N>,
    mut onf: F,
) -> (FeedReport, bool)
where
    F: FnMut(VbHeader, &[u8]) -> Outcome,
{
    let mut rep = FeedReport::default();
    loop {
        let (consumed, out) = {
            let view = rx.as_slice();
            match try_decode(view) {
                Decode::Need(_) => break,
                Decode::Fatal(code) => (
                    0usize,
                    Outcome::emit_close(Emit::err(code, 0, 0, VB_TAG_NONE)),
                ),
                Decode::Frame { consumed, hdr } => {
                    let p = &view[VB_HDR_LEN..consumed];
                    (consumed, onf(hdr, p))
                }
            }
        };
        rx.consume(consumed);
        rep.frames += 1;
        if let Some(e) = out.emit {
            if !e.write_to(tx) {
                rep.tx_dropped += 1;
            } else {
                rep.emitted += 1;
            }
        }
        if out.close {
            rx.clear();
            return (rep, true);
        }
    }
    (rep, false)
}

/// The machine's answer to one inbound frame: at most one emitted
/// frame (§6's "at most one ERR"), possibly the end of the stream,
/// possibly holding the peer's request-id parked (the connector's
/// deferred FUNC_RESP — the only request answered asynchronously).
pub struct Outcome {
    pub emit: Option<Emit>,
    pub close: bool,
    /// Keep the inbound request-id in flight — the answer lands later.
    pub hold_tag: bool,
}

impl Outcome {
    pub fn quiet() -> Self {
        Outcome {
            emit: None,
            close: false,
            hold_tag: false,
        }
    }
    pub fn emit(e: Emit) -> Self {
        Outcome {
            emit: Some(e),
            close: false,
            hold_tag: false,
        }
    }
    pub fn emit_close(e: Emit) -> Self {
        Outcome {
            emit: Some(e),
            close: true,
            hold_tag: false,
        }
    }
    pub fn close() -> Self {
        Outcome {
            emit: None,
            close: true,
            hold_tag: false,
        }
    }
    /// Request parked — no emit now, the tag stays in flight.
    pub fn deferred() -> Self {
        Outcome {
            emit: None,
            close: false,
            hold_tag: true,
        }
    }
}
