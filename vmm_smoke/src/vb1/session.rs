//! The `vmm`-side VB1 session machine — the accepter (A) of
//! `kernel/docs/VBRIDGE-CONTRACT.md` §3: `CLOSED → HELLO → OPEN →
//! CLOSING → CLOSED` over the §2 stream, with the §4 export/attach/
//! detach bookkeeping, the §5.2 tag windows bounded by
//! `VB_MAX_INFLIGHT`, and the §3 epoch carried in HELLO_ACK (bumped per
//! accepted HELLO on the owning `Accepter`; every id/tag minted under a
//! dead epoch is unknown to the next — a stale-epoch reference is a
//! typed ERR, never a zombie).
//!
//! Validation runs in §7 order: header bounds (the codec), class/op
//! membership, direction, session-state legality, tag rules, then
//! payload fields — every failure the named ERR, request-class
//! violations answered and survived, response-class violations answered
//! at most once then closed, inbound ERR frames never answered (§6).

use super::codec::*;
use super::contract::*;
use super::pipe::Q;

/// §3's accepter-side state names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AState {
    /// No live stream (initial, or post-teardown).
    Closed,
    /// Stream open, awaiting HELLO — only `VB_OP_HELLO` is legal.
    Hello,
    /// Session live — the §5 table applies.
    Open,
    /// We sent BYE — only BYE_ACK (or a crossed BYE) is legal; every
    /// other post-BYE op draws `VB_ERR_BAD_STATE` until the stream dies.
    Closing,
}

/// Local bookkeeping bounds — the contract bounds the wire, not the
/// tables; exhaustion is a typed refusal (`VB_ERR_FAULT`), never a
/// panic or a partial apply.
pub const MAX_EXPORTS: usize = 16;
pub const MAX_HANDLES: usize = 16;

#[derive(Clone, Copy)]
struct Export {
    id: u32,
    func_class: u16,
    name: [u8; VB_NAME_MAX as usize],
    nlen: u8,
}

#[derive(Clone, Copy)]
struct Handle {
    fh: u32,
    export_id: u32,
}

/// One live accepter-side session (one stream). Construct via
/// [`Accepter::accept`] so the epoch counter threads across reconnects.
pub struct Session {
    state: AState,
    /// Epoch counter value at stream open; `HELLO_ACK` carries
    /// `epoch = base + 1` once negotiation succeeds.
    epoch_base: u32,
    epoch: u32,
    negotiated: u16,
    granted: u32,
    exports: [Option<Export>; MAX_EXPORTS],
    n_exports: usize,
    handles: [Option<Handle>; MAX_HANDLES],
    n_handles: usize,
    next_export: u32,
    /// Requests we sent awaiting an answer (bounded §5.2).
    our_inflight: TagTable,
    /// Peer requests we've seen (answered synchronously — a resident
    /// entry means the frame is mid-dispatch, or the answer was held).
    peer_inflight: TagTable,
    next_tag: u32,
    events: Events,
}

/// The epoch-owning endpoint: `vbridge` reconnects begin a fresh
/// `Session`; the counter bumps once per accepted HELLO and every id
/// minted under a dead epoch is dead with it.
pub struct Accepter {
    epoch: u32,
}

impl Accepter {
    pub const fn new() -> Self {
        Accepter { epoch: 0 }
    }

    /// The endpoint's session counter as last absorbed.
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// A new inbound stream: state `Hello` — the §3 lifecycle starts.
    pub fn accept(&self) -> Session {
        Session::new(self.epoch)
    }

    /// Reclaim a finished session's epoch advance (a HELLO-accepted
    /// session leaves the counter one higher than it found it).
    pub fn absorb(&mut self, s: &Session) {
        self.epoch = s.epoch();
    }
}

impl Session {
    pub fn new(epoch_base: u32) -> Self {
        Session {
            state: AState::Hello,
            epoch_base,
            epoch: epoch_base,
            negotiated: 0,
            granted: 0,
            exports: [const { None }; MAX_EXPORTS],
            n_exports: 0,
            handles: [const { None }; MAX_HANDLES],
            n_handles: 0,
            next_export: 0,
            our_inflight: TagTable::new(),
            peer_inflight: TagTable::new(),
            next_tag: 0,
            events: Events::new(),
        }
    }

    pub fn state(&self) -> AState {
        self.state
    }
    pub fn alive(&self) -> bool {
        self.state != AState::Closed
    }
    /// The epoch this session minted (base+1 after HELLO accepted).
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn negotiated_version(&self) -> u16 {
        self.negotiated
    }
    pub fn granted_features(&self) -> u32 {
        self.granted
    }
    pub fn export_live(&self, export_id: u32) -> bool {
        self.exports.iter().flatten().any(|e| e.id == export_id)
    }
    pub fn fh_live(&self, fh: u32) -> bool {
        self.handles.iter().flatten().any(|x| x.fh == fh)
    }
    pub fn inflight(&self) -> usize {
        self.our_inflight.len()
    }
    pub fn poll_event(&mut self) -> Option<Event> {
        self.events.pop()
    }

    // ── §7 order: membership → direction → state → tags → fields ────

    /// A violation reply: the named ERR echoing the offending frame's
    /// tag (`VB_TAG_NONE` when the header's is 0 — unattributable).
    /// `resp` marks a response-class frame violation — §6: at most one
    /// ERR then close, and ERRs never answer ERRs.
    fn violate(&mut self, h: &VbHeader, code: u32, resp: bool) -> Outcome {
        if h.class == VB_CLASS_CTL && h.op == VB_OP_ERR {
            return Outcome::close();
        }
        let e = Emit::err(code, h.class, h.op, h.tag);
        if resp {
            Outcome::emit_close(e)
        } else {
            Outcome::emit(e)
        }
    }

    /// One inbound frame — header already past `decode_header`'s
    /// bounds (`h.len` bytes of payload present in `p`).
    pub fn on_frame(&mut self, h: VbHeader, p: &[u8]) -> Outcome {
        if self.state == AState::Closed {
            return Outcome::close();
        }
        // (2) class/op membership + the op's minimum payload.
        if !class_known(h.class) {
            return self.violate(&h, VB_ERR_UNKNOWN_CLASS, false);
        }
        let min = match op_min_payload(h.class, h.op) {
            None => return self.violate(&h, VB_ERR_UNKNOWN_OP, false),
            Some(m) => m,
        };
        if h.len < min || (p.len() as u32) < min {
            return self.violate(&h, VB_ERR_MALFORMED, false);
        }
        // (3) direction.
        let fl = flow(h.class, h.op).unwrap_or(Flow::Request);
        if !dir_legal(Role::Accepter, h.class, h.op) {
            return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
        }
        // (4) session-state legality.
        match self.state {
            AState::Closed => return Outcome::close(),
            AState::Hello => {
                // §3.4: only HELLO is legal before OPEN.
                if !(h.class == VB_CLASS_CTL && h.op == VB_OP_HELLO) {
                    return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
                }
            }
            AState::Open => {
                // §3.4: a second HELLO inside OPEN.
                if h.class == VB_CLASS_CTL && h.op == VB_OP_HELLO {
                    return self.violate(&h, VB_ERR_BAD_STATE, false);
                }
            }
            AState::Closing => {
                // §3.5: only BYE_ACK (our tag) or a crossed BYE are
                // legal once our BYE is on the wire.
                let legal = h.class == VB_CLASS_CTL
                    && (h.op == VB_OP_BYE_ACK || h.op == VB_OP_BYE);
                if !legal {
                    return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
                }
            }
        }
        // (5) §5.2 tag rules.
        match fl {
            Flow::Request => {
                if h.tag == VB_TAG_NONE {
                    return self.violate(&h, VB_ERR_MALFORMED, false);
                }
                if self.peer_inflight.contains(h.tag) {
                    return self.violate(&h, VB_ERR_BAD_STATE, false);
                }
                if self.peer_inflight.add(h.tag, h.op, 0).is_err() {
                    return self.violate(&h, VB_ERR_INFLIGHT_FULL, false);
                }
            }
            Flow::Response => {
                // An ERR with VB_TAG_NONE is unattributable-by-design
                // and needs no in-flight match; every other response
                // must name one of ours.
                let unattributed_err =
                    h.class == VB_CLASS_CTL && h.op == VB_OP_ERR && h.tag == VB_TAG_NONE;
                if !unattributed_err && self.our_inflight.get(h.tag).is_none() {
                    return self.violate(&h, VB_ERR_REQ_UNKNOWN, true);
                }
            }
        }
        // (6) payload fields + dispatch.
        let out = self.dispatch(&h, p, fl);
        // The request's tag is resolved by its answer — ERR or real
        // reply — unless the handler parked it (none on the accepter:
        // every inbound request here is answered in-line).
        if fl == Flow::Request && !out.hold_tag {
            self.peer_inflight.take(h.tag);
        }
        out
    }

    fn dispatch(&mut self, h: &VbHeader, p: &[u8], _fl: Flow) -> Outcome {
        match (h.class, h.op) {
            (VB_CLASS_CTL, VB_OP_HELLO) => self.on_hello(h, p),
            (VB_CLASS_CTL, VB_OP_EXPORT) => self.on_export(h, p),
            (VB_CLASS_CTL, VB_OP_DETACH) => self.on_detach(h, p),
            (VB_CLASS_CTL, VB_OP_BYE) => {
                // §3.5: peer tore down — answer and both close. Unknown
                // reasons tolerated-but-reserved (DQ-VB-5).
                self.events.push(Event::Bye { reason: r32(p, 0) });
                let e = Emit::new(VB_CLASS_CTL, VB_OP_BYE_ACK, h.tag);
                self.events.push(Event::Closed);
                Outcome::emit_close(e)
            }
            (VB_CLASS_CTL, VB_OP_PING) => {
                let mut e = Emit::new(VB_CLASS_CTL, VB_OP_PONG, h.tag);
                e.put_u64(r64(p, 0));
                Outcome::emit(e)
            }
            (VB_CLASS_CTL, VB_OP_ERR) => {
                let code = r32(p, 0);
                let orig_class = r16(p, 4);
                let orig_op = r16(p, 6);
                if p.len() as u32 > 8 + VB_ERR_DETAIL_MAX {
                    return self.violate(h, VB_ERR_MALFORMED, true);
                }
                self.events.push(Event::Err {
                    code,
                    orig_class,
                    orig_op,
                    tag: h.tag,
                });
                if h.tag != VB_TAG_NONE {
                    self.our_inflight.take(h.tag);
                }
                // An ERR answering our BYE completes the teardown
                // (§5: BYE is answered by BYE_ACK / ERR).
                if self.state == AState::Closing {
                    self.events.push(Event::Closed);
                    return Outcome::close();
                }
                Outcome::quiet()
            }
            _ => {
                // Response-class: the tag matched something in flight —
                // the response kind must match the request's op
                // (§5's answered-by column).
                let ent = match self.our_inflight.take(h.tag) {
                    Some(e) => e,
                    None => return self.violate(h, VB_ERR_REQ_UNKNOWN, true),
                };
                if h.op != response_op(h.class, ent.op) {
                    return self.violate(h, VB_ERR_BAD_STATE, true);
                }
                self.on_response(h, p, ent)
            }
        }
    }

    /// Response-class dispatch (tag already resolved to `ent`).
    fn on_response(&mut self, h: &VbHeader, p: &[u8], ent: TagEnt) -> Outcome {
        match h.op {
            VB_OP_ATTACH_ACK => {
                let fh = r32(p, 0);
                if fh == 0 {
                    // §5.1: nonzero on success — a zero handle is no
                    // valid answer to a granted ATTACH.
                    return self.violate(h, VB_ERR_MALFORMED, true);
                }
                if self.n_handles >= MAX_HANDLES {
                    return self.violate(h, VB_ERR_FAULT, true);
                }
                let export_id = ent.aux as u32;
                let mut i = 0;
                while i < MAX_HANDLES {
                    if self.handles[i].is_none() {
                        self.handles[i] = Some(Handle { fh, export_id });
                        self.n_handles += 1;
                        break;
                    }
                    i += 1;
                }
                self.events.push(Event::Attached { fh, export_id });
                Outcome::quiet()
            }
            VB_OP_DETACH_ACK => {
                self.kill_fh(ent.aux as u32);
                self.events.push(Event::Detached {
                    fh: ent.aux as u32,
                });
                Outcome::quiet()
            }
            VB_OP_BYE_ACK => {
                // ent.op == VB_OP_BYE was checked by response_op.
                self.events.push(Event::Closed);
                Outcome::close()
            }
            VB_OP_PONG => {
                let nonce = r64(p, 0);
                if nonce != ent.aux {
                    // §5.1: a mismatched echo is VB_ERR_MALFORMED.
                    return self.violate(h, VB_ERR_MALFORMED, true);
                }
                self.events.push(Event::Pong { nonce });
                Outcome::quiet()
            }
            VB_OP_FUNC_RESP => {
                let fh = r32(p, 0);
                if fh != ent.aux as u32 {
                    return self.violate(h, VB_ERR_MALFORMED, true);
                }
                if !self.fh_live(fh) {
                    return self.violate(h, VB_ERR_FUNCTION_UNKNOWN, true);
                }
                let status = r32(p, 4);
                self.events.push(Event::FuncResp {
                    fh,
                    status,
                    body_len: p.len() - 8,
                });
                Outcome::quiet()
            }
            _ => self.violate(h, VB_ERR_MALFORMED, true),
        }
    }

    // ── Request handlers ────────────────────────────────────────────

    fn on_hello(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        let version_min = r16(p, 0);
        let version_max = r16(p, 2);
        let features = r32(p, 4);
        match negotiate_version(version_min, version_max) {
            None => {
                // §3.2: typed refusal then close — never a silent
                // fallback to a version nobody offered.
                let e = Emit::err(VB_ERR_UNSUPPORTED_VERSION, h.class, h.op, h.tag);
                Outcome::emit_close(e)
            }
            Some(version) => {
                self.epoch = self.epoch_base.wrapping_add(1);
                self.negotiated = version;
                self.granted = negotiate_features(features);
                self.state = AState::Open;
                let mut e = Emit::new(VB_CLASS_CTL, VB_OP_HELLO_ACK, h.tag);
                e.put_u16(version);
                e.put_u16(0); // reserved — §5.1
                e.put_u32(self.granted);
                e.put_u32(self.epoch);
                self.events.push(Event::HelloDone { epoch: self.epoch });
                Outcome::emit(e)
            }
        }
    }

    fn on_export(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        let func_class = r16(p, 0);
        let name_len = r16(p, 2) as usize;
        // §5.1: name_len ≤ VB_NAME_MAX and must consume the payload
        // exactly.
        if name_len > VB_NAME_MAX as usize || 4 + name_len != p.len() {
            return self.violate(h, VB_ERR_MALFORMED, false);
        }
        // §4: an export in a reserved class is VB_ERR_UNKNOWN_OP.
        if func_class != VB_FUNC_CLASS_BLK && func_class != VB_FUNC_CLASS_NET {
            return self.violate(h, VB_ERR_UNKNOWN_OP, false);
        }
        let name = &p[4..4 + name_len];
        if self.exports.iter().flatten().any(|e| {
            e.nlen as usize == name_len && &e.name[..name_len] == name
        }) {
            // §4: a duplicate live name.
            return self.violate(h, VB_ERR_BAD_STATE, false);
        }
        if self.n_exports >= MAX_EXPORTS {
            return self.violate(h, VB_ERR_FAULT, false);
        }
        let mut id = self.next_export;
        loop {
            id = id.wrapping_add(1);
            if id != 0 && !self.export_live(id) {
                break;
            }
        }
        self.next_export = id;
        let mut slot = Export {
            id,
            func_class,
            name: [0u8; VB_NAME_MAX as usize],
            nlen: name_len as u8,
        };
        slot.name[..name_len].copy_from_slice(name);
        let mut i = 0;
        while i < MAX_EXPORTS {
            if self.exports[i].is_none() {
                self.exports[i] = Some(slot);
                self.n_exports += 1;
                break;
            }
            i += 1;
        }
        let mut e = Emit::new(VB_CLASS_CTL, VB_OP_EXPORT_ACK, h.tag);
        e.put_u32(id);
        self.events.push(Event::Exported { export_id: id });
        Outcome::emit(e)
    }

    fn on_detach(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        let fh = r32(p, 0);
        if !self.fh_live(fh) {
            // §4: further DETACH/FUNC_REQ naming a dead fh.
            return self.violate(h, VB_ERR_FUNCTION_UNKNOWN, false);
        }
        self.kill_fh(fh);
        self.events.push(Event::Detached { fh });
        Outcome::emit(Emit::new(VB_CLASS_CTL, VB_OP_DETACH_ACK, h.tag))
    }

    fn kill_fh(&mut self, fh: u32) {
        let mut i = 0;
        while i < MAX_HANDLES {
            if let Some(x) = self.handles[i] {
                if x.fh == fh {
                    self.handles[i] = None;
                    self.n_handles -= 1;
                    return;
                }
            }
            i += 1;
        }
    }

    // ── Stream feed (§2 bytes → frames → machine) ───────────────────

    /// Feed raw inbound bytes off `rx`; emitted frames land in `tx`.
    /// On a framing failure or terminal violation the ERR is emitted
    /// and the stream is drained + closed — a peer that cannot be
    /// resynchronized is never trusted with a second frame.
    pub fn feed_wire<const M: usize, const N: usize>(
        &mut self,
        rx: &mut Q<M>,
        tx: &mut Q<N>,
    ) -> FeedReport {
        if self.state == AState::Closed {
            rx.clear();
            return FeedReport {
                closed: true,
                ..FeedReport::default()
            };
        }
        let (mut rep, term) = pump_frames(rx, tx, |h, p| self.on_frame(h, p));
        if term {
            self.close();
            rep.closed = true;
        }
        rep
    }

    /// Convenience leg: feed a byte chunk without a wire (the fuzz
    /// path); emitted frames are drained internally.
    pub fn feed_bytes(&mut self, bytes: &[u8]) -> FeedReport {
        let mut rx: Q<WIRE_CAP> = Q::new();
        let mut tx: Q<WIRE_CAP> = Q::new();
        let _ = rx.push(bytes);
        self.feed_wire(&mut rx, &mut tx)
    }

    /// Tear the stream down locally: every in-flight request we still
    /// hold surfaces as `VB_ERR_FAULT` to the local consumer (§3.6 —
    /// the no-silent-success rule binds the local surface too), and
    /// every epoch-scoped id dies with the session.
    pub fn close(&mut self) {
        if self.state == AState::Closed {
            return;
        }
        while let Some(ent) = self.our_inflight.take_any() {
            self.events.push(Event::Err {
                code: VB_ERR_FAULT,
                orig_class: if ent.op == VB_OP_FUNC_REQ {
                    VB_CLASS_FUNC
                } else {
                    VB_CLASS_CTL
                },
                orig_op: ent.op,
                tag: ent.tag,
            });
        }
        self.peer_inflight.clear();
        self.exports = [const { None }; MAX_EXPORTS];
        self.n_exports = 0;
        self.handles = [const { None }; MAX_HANDLES];
        self.n_handles = 0;
        self.state = AState::Closed;
        self.events.push(Event::Closed);
    }

    // ── Outbound requests (A→C + ↔ ops we initiate) ─────────────────

    /// Mint a tag, record the request in flight, hand back the Emit.
    /// `aux` is what the answer must match (PING's full nonce, ATTACH's
    /// export-id, DETACH/FUNC_REQ's fh).
    fn send_req(&mut self, class: u16, op: u16, aux: u64) -> Result<Emit, u32> {
        if self.state != AState::Open {
            return Err(VB_ERR_BAD_STATE);
        }
        let tag = mint_tag(&mut self.next_tag, &self.our_inflight);
        self.our_inflight.add(tag, op, aux)?;
        Ok(Emit::new(class, op, tag))
    }

    /// `VB_OP_ATTACH {export_id}` — attach to a live export (§4).
    pub fn send_attach(&mut self, export_id: u32) -> Result<Emit, u32> {
        if !self.export_live(export_id) {
            return Err(VB_ERR_FUNCTION_UNKNOWN);
        }
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_ATTACH, export_id as u64)?;
        e.put_u32(export_id);
        Ok(e)
    }

    /// `VB_OP_DETACH {fh}` — close an attachment (§4, either direction).
    pub fn send_detach(&mut self, fh: u32) -> Result<Emit, u32> {
        if !self.fh_live(fh) {
            return Err(VB_ERR_FUNCTION_UNKNOWN);
        }
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_DETACH, fh as u64)?;
        e.put_u32(fh);
        Ok(e)
    }

    /// `VB_OP_FUNC_REQ {fh, func_op, args…}` — A→C only (§4/§5). `args`
    /// is the function family's own payload — opaque to this contract;
    /// the local emit bound is `EMIT_PAY_CAP` (the wire's own bound is
    /// `VB_MAX_PAYLOAD` — bigger args stream through `encode` directly).
    pub fn send_func_req(&mut self, fh: u32, func_op: u32, args: &[u8]) -> Result<Emit, u32> {
        if !self.fh_live(fh) {
            return Err(VB_ERR_FUNCTION_UNKNOWN);
        }
        let mut e = self.send_req(VB_CLASS_FUNC, VB_OP_FUNC_REQ, fh as u64)?;
        e.put_u32(fh);
        e.put_u32(func_op);
        if !e.put(args) {
            self.our_inflight.take(e.tag);
            return Err(VB_ERR_MALFORMED);
        }
        Ok(e)
    }

    /// `VB_OP_PING {nonce}` — liveness; PONG must echo tag + nonce
    /// verbatim (§5.1 — a mismatched echo is `VB_ERR_MALFORMED` at the
    /// requester, enforced in `on_response`).
    pub fn send_ping(&mut self, nonce: u64) -> Result<Emit, u32> {
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_PING, nonce)?;
        e.put_u64(nonce);
        Ok(e)
    }

    /// `VB_OP_BYE {reason}` — orderly teardown (§3.5); we emit no
    /// further ops after it.
    pub fn send_bye(&mut self, reason: u32) -> Result<Emit, u32> {
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_BYE, 0)?;
        e.put_u32(reason);
        self.state = AState::Closing;
        Ok(e)
    }
}

/// Default wire-queue depth for `feed_bytes` (frames are small; the
/// scripted exchanges are tiny; 8 KiB holds ~30 max-size ERRs).
pub const WIRE_CAP: usize = 8192;
