//! The connector-side double — a mirrored implementation of the guest
//! `vbridge` role (C) over the same `contract` consts, so the harness
//! drives the accepter machine through a byte pipe the way the real
//! daemon will (the AF_VSOCK binding is K-parked; §2's stream
//! abstraction is all this needs).
//!
//! `CONNECTING → HELLO_SENT → OPEN → CLOSING → CLOSED` (§3), the same
//! EN-03 validation applied inbound (§1: `vbridge` validates the `vmm`
//! identically), the same §5.2 tag windows, and the mirror of the §4
//! registry: C mints function handles on inbound ATTACH and learns its
//! export ids from EXPORT_ACK. A deferred-answer mode parks FUNC_REQs
//! so the inbound `VB_MAX_INFLIGHT` window is reachable on this side.

use super::codec::*;
use super::contract::*;
use super::pipe::Q;
use super::session::WIRE_CAP;

/// §3's connector-side state names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CState {
    /// No stream yet (or torn down).
    Closed,
    /// Transport up; `connect` not yet called.
    Connecting,
    /// HELLO on the wire, awaiting HELLO_ACK/ERR.
    HelloSent,
    /// Session live.
    Open,
    /// We sent BYE, awaiting BYE_ACK.
    Closing,
}

/// Local bookkeeping bounds — exhaustion is a typed refusal
/// (`VB_ERR_FAULT`/`VB_ERR_FUNCTION_BUSY`), never a panic.
pub const MAX_EXPORTS: usize = 16;
pub const MAX_HANDLES: usize = 16;

/// One function the connector announced. `id == 0` until EXPORT_ACK
/// lands (0 is never allocated on the wire — §4).
#[derive(Clone, Copy)]
struct CExport {
    id: u32,
    func_class: u16,
    name: [u8; VB_NAME_MAX as usize],
    nlen: u8,
    /// The function declines another attachment (DQ-VB-2's refusable
    /// half — drives `VB_ERR_FUNCTION_BUSY`).
    busy: bool,
}

#[derive(Clone, Copy)]
struct CHandle {
    fh: u32,
    export_id: u32,
}

/// The guest-side `vbridge` double.
pub struct Connector {
    state: CState,
    /// Version window we offered on the wire.
    offered_min: u16,
    offered_max: u16,
    /// Epoch learned from HELLO_ACK, and the highest epoch ever seen —
    /// a later HELLO_ACK naming a lesser-or-equal epoch is a stale
    /// replay: `VB_ERR_BAD_STATE`, not a reopen.
    epoch: u32,
    last_epoch: u32,
    granted: u32,
    exports: [Option<CExport>; MAX_EXPORTS],
    n_exports: usize,
    handles: [Option<CHandle>; MAX_HANDLES],
    n_handles: usize,
    next_fh: u32,
    our_inflight: TagTable,
    peer_inflight: TagTable,
    next_tag: u32,
    /// When set, inbound FUNC_REQs park in flight awaiting
    /// `answer_func` instead of drawing an immediate echo RESP —
    /// exercises the in-flight window and tag-reuse pins.
    defer_func: bool,
    events: Events,
}

impl Connector {
    pub fn new() -> Self {
        Connector {
            state: CState::Connecting,
            offered_min: 0,
            offered_max: 0,
            epoch: 0,
            last_epoch: 0,
            granted: 0,
            exports: [const { None }; MAX_EXPORTS],
            n_exports: 0,
            handles: [const { None }; MAX_HANDLES],
            n_handles: 0,
            next_fh: 0,
            our_inflight: TagTable::new(),
            peer_inflight: TagTable::new(),
            next_tag: 0,
            defer_func: false,
            events: Events::new(),
        }
    }

    pub fn state(&self) -> CState {
        self.state
    }
    pub fn alive(&self) -> bool {
        self.state != CState::Closed
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn granted_features(&self) -> u32 {
        self.granted
    }
    /// Park inbound FUNC_REQs for manual `answer_func`.
    pub fn set_defer_func(&mut self, on: bool) {
        self.defer_func = on;
    }
    /// Mark an export busy — the next ATTACH declines FUNCTION_BUSY.
    pub fn set_export_busy(&mut self, export_id: u32, busy: bool) {
        if let Some(e) = self
            .exports
            .iter_mut()
            .flatten()
            .find(|e| e.id == export_id)
        {
            e.busy = busy;
        }
    }
    pub fn export_acked(&self, name: &[u8]) -> Option<u32> {
        self.exports.iter().flatten().find_map(|e| {
            if e.nlen as usize == name.len() && &e.name[..name.len()] == name {
                Some(e.id)
            } else {
                None
            }
        })
    }
    pub fn fh_live(&self, fh: u32) -> bool {
        self.handles.iter().flatten().any(|x| x.fh == fh)
    }
    pub fn inflight(&self) -> usize {
        self.our_inflight.len()
    }
    pub fn peer_inflight(&self) -> usize {
        self.peer_inflight.len()
    }
    pub fn poll_event(&mut self) -> Option<Event> {
        self.events.pop()
    }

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

    /// §7 order — membership → direction → state → tags → fields —
    /// identical to the accepter's (§1: hostility is symmetric).
    pub fn on_frame(&mut self, h: VbHeader, p: &[u8]) -> Outcome {
        if self.state == CState::Closed {
            return Outcome::close();
        }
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
        let fl = flow(h.class, h.op).unwrap_or(Flow::Request);
        if !dir_legal(Role::Connector, h.class, h.op) {
            return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
        }
        match self.state {
            CState::Closed => return Outcome::close(),
            CState::Connecting => {
                // No inbound is legal before our HELLO goes out.
                return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
            }
            CState::HelloSent => {
                // Only the HELLO's answer (HELLO_ACK / ERR) is legal.
                let legal = h.class == VB_CLASS_CTL
                    && (h.op == VB_OP_HELLO_ACK || h.op == VB_OP_ERR);
                if !legal {
                    return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
                }
            }
            CState::Open | CState::Closing => {
                if h.class == VB_CLASS_CTL && h.op == VB_OP_HELLO_ACK {
                    // A fresh HELLO_ACK mid-session is the stale-epoch
                    // artifact on the wire — a second session-open is
                    // never legal in v1.
                    return self.violate(&h, VB_ERR_BAD_STATE, true);
                }
                if self.state == CState::Closing {
                    let legal = h.class == VB_CLASS_CTL
                        && (h.op == VB_OP_BYE_ACK || h.op == VB_OP_BYE);
                    if !legal {
                        return self.violate(&h, VB_ERR_BAD_STATE, fl == Flow::Response);
                    }
                }
            }
        }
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
                let unattributed_err =
                    h.class == VB_CLASS_CTL && h.op == VB_OP_ERR && h.tag == VB_TAG_NONE;
                if !unattributed_err && self.our_inflight.get(h.tag).is_none() {
                    return self.violate(&h, VB_ERR_REQ_UNKNOWN, true);
                }
            }
        }
        let out = self.dispatch(&h, p, fl);
        if fl == Flow::Request && !out.hold_tag {
            self.peer_inflight.take(h.tag);
        }
        out
    }

    fn dispatch(&mut self, h: &VbHeader, p: &[u8], _fl: Flow) -> Outcome {
        match (h.class, h.op) {
            (VB_CLASS_CTL, VB_OP_HELLO_ACK) => self.on_hello_ack(h, p),
            (VB_CLASS_CTL, VB_OP_ATTACH) => self.on_attach(h, p),
            (VB_CLASS_FUNC, VB_OP_FUNC_REQ) => self.on_func_req(h, p),
            (VB_CLASS_CTL, VB_OP_DETACH) => self.on_detach(h, p),
            (VB_CLASS_CTL, VB_OP_BYE) => {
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
                // An ERR answering HELLO or BYE finishes the stream
                // (both rows name ERR as the refusal answer + close).
                if self.state == CState::HelloSent || self.state == CState::Closing {
                    self.events.push(Event::Closed);
                    return Outcome::close();
                }
                Outcome::quiet()
            }
            _ => {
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

    fn on_response(&mut self, h: &VbHeader, p: &[u8], ent: TagEnt) -> Outcome {
        match h.op {
            VB_OP_EXPORT_ACK => {
                let id = r32(p, 0);
                if id == 0 {
                    // §4/§5.1: export-id 0 is never allocated.
                    return self.violate(h, VB_ERR_MALFORMED, true);
                }
                let idx = ent.aux as usize;
                if let Some(Some(e)) = self.exports.get_mut(idx) {
                    e.id = id;
                }
                self.events.push(Event::Exported { export_id: id });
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
                self.events.push(Event::Closed);
                Outcome::close()
            }
            VB_OP_PONG => {
                let nonce = r64(p, 0);
                if nonce != ent.aux {
                    return self.violate(h, VB_ERR_MALFORMED, true);
                }
                self.events.push(Event::Pong { nonce });
                Outcome::quiet()
            }
            _ => self.violate(h, VB_ERR_MALFORMED, true),
        }
    }

    // ── Request handlers ────────────────────────────────────────────

    fn on_hello_ack(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        // Reached only from HelloSent; the tag step already resolved
        // our HELLO's request-id.
        let ent = match self.our_inflight.take(h.tag) {
            Some(e) => e,
            None => return self.violate(h, VB_ERR_REQ_UNKNOWN, true),
        };
        if ent.op != VB_OP_HELLO {
            return self.violate(h, VB_ERR_BAD_STATE, true);
        }
        let version = r16(p, 0);
        let reserved = r16(p, 2);
        let features = r32(p, 4);
        let epoch = r32(p, 8);
        // §5.1: reserved must be 0 — nonzero is MALFORMED (DQ-VB-5's
        // strict half).
        if reserved != 0 {
            return self.violate(h, VB_ERR_MALFORMED, true);
        }
        // The answered version must sit inside the window we offered —
        // a version outside it is a byte pattern that does not decode
        // to a legitimate negotiation result.
        if version < self.offered_min || version > self.offered_max {
            return self.violate(h, VB_ERR_MALFORMED, true);
        }
        // Stale epoch: the counter is monotonic; an epoch that does not
        // advance past the last one we saw is a dead session's artifact.
        if self.last_epoch != 0 && epoch <= self.last_epoch {
            return self.violate(h, VB_ERR_BAD_STATE, true);
        }
        self.epoch = epoch;
        self.last_epoch = epoch;
        self.granted = features & VB_FEATURES_V1;
        self.state = CState::Open;
        self.events.push(Event::SessionOpen {
            epoch,
            features: self.granted,
        });
        Outcome::quiet()
    }

    fn on_attach(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        let export_id = r32(p, 0);
        let idx = self
            .exports
            .iter()
            .position(|e| matches!(e, Some(x) if x.id == export_id && x.id != 0));
        let idx = match idx {
            None => return self.violate(h, VB_ERR_FUNCTION_UNKNOWN, false),
            Some(i) => i,
        };
        let busy = self.exports[idx].map(|e| e.busy).unwrap_or(false);
        if busy || self.n_handles >= MAX_HANDLES {
            // DQ-VB-2: the function may decline an attachment; a full
            // handle table is the same refusal.
            return self.violate(h, VB_ERR_FUNCTION_BUSY, false);
        }
        let mut fh = self.next_fh;
        loop {
            fh = fh.wrapping_add(1);
            if fh != 0 && !self.fh_live(fh) {
                break;
            }
        }
        self.next_fh = fh;
        let mut i = 0;
        while i < MAX_HANDLES {
            if self.handles[i].is_none() {
                self.handles[i] = Some(CHandle { fh, export_id });
                self.n_handles += 1;
                break;
            }
            i += 1;
        }
        let mut e = Emit::new(VB_CLASS_CTL, VB_OP_ATTACH_ACK, h.tag);
        e.put_u32(fh);
        self.events.push(Event::Attached { fh, export_id });
        Outcome::emit(e)
    }

    fn on_func_req(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        let fh = r32(p, 0);
        let func_op = r32(p, 4);
        if !self.fh_live(fh) {
            return self.violate(h, VB_ERR_FUNCTION_UNKNOWN, false);
        }
        if self.defer_func {
            // Park the request-id — `answer_func` emits the RESP.
            if let Some(mut ent) = self.peer_inflight.get(h.tag) {
                ent.aux = fh as u64;
                let _ = self.peer_inflight.take(h.tag);
                let _ = self.peer_inflight.add(ent.tag, ent.op, ent.aux);
            }
            self.events.push(Event::FuncReq {
                fh,
                func_op,
                tag: h.tag,
            });
            return Outcome::deferred();
        }
        // Default double behaviour: status 0, body echoes the args
        // (bounded by the emit cap — family-owned tail semantics).
        let mut e = Emit::new(VB_CLASS_FUNC, VB_OP_FUNC_RESP, h.tag);
        e.put_u32(fh);
        e.put_u32(0);
        let _ = e.put(&p[8..]);
        Outcome::emit(e)
    }

    fn on_detach(&mut self, h: &VbHeader, p: &[u8]) -> Outcome {
        let fh = r32(p, 0);
        if !self.fh_live(fh) {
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

    // ── Stream feed ─────────────────────────────────────────────────

    pub fn feed_wire<const M: usize, const N: usize>(
        &mut self,
        rx: &mut Q<M>,
        tx: &mut Q<N>,
    ) -> FeedReport {
        if self.state == CState::Closed {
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

    pub fn feed_bytes(&mut self, bytes: &[u8]) -> FeedReport {
        let mut rx: Q<WIRE_CAP> = Q::new();
        let mut tx: Q<WIRE_CAP> = Q::new();
        let _ = rx.push(bytes);
        self.feed_wire(&mut rx, &mut tx)
    }

    /// Local teardown — every in-flight request in either direction
    /// surfaces as `VB_ERR_FAULT` (§3.6) and the epoch-scoped tables die.
    pub fn close(&mut self) {
        if self.state == CState::Closed {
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
        while let Some(ent) = self.peer_inflight.take_any() {
            self.events.push(Event::Err {
                code: VB_ERR_FAULT,
                orig_class: VB_CLASS_FUNC,
                orig_op: ent.op,
                tag: ent.tag,
            });
        }
        self.exports = [const { None }; MAX_EXPORTS];
        self.n_exports = 0;
        self.handles = [const { None }; MAX_HANDLES];
        self.n_handles = 0;
        self.state = CState::Closed;
        self.events.push(Event::Closed);
    }

    // ── Outbound ops (C→A + ↔ ops we initiate) ─────────────────────

    fn send_req(&mut self, class: u16, op: u16, aux: u64) -> Result<Emit, u32> {
        if self.state != CState::Open {
            return Err(VB_ERR_BAD_STATE);
        }
        let tag = mint_tag(&mut self.next_tag, &self.our_inflight);
        self.our_inflight.add(tag, op, aux)?;
        Ok(Emit::new(class, op, tag))
    }

    /// `VB_OP_HELLO {version_min, version_max, features}` — opens the
    /// session; the only legal op off Connecting, or a re-dial off
    /// Closed (the daemon outlives its streams — `last_epoch` survives
    /// teardown, which is what makes a stale-epoch HELLO_ACK legible
    /// as `VB_ERR_BAD_STATE`).
    pub fn connect(&mut self, vmin: u16, vmax: u16, features: u32) -> Result<Emit, u32> {
        if !matches!(self.state, CState::Connecting | CState::Closed) {
            return Err(VB_ERR_BAD_STATE);
        }
        self.our_inflight.clear();
        let tag = mint_tag(&mut self.next_tag, &self.our_inflight);
        self.our_inflight.add(tag, VB_OP_HELLO, 0)?;
        let mut e = Emit::new(VB_CLASS_CTL, VB_OP_HELLO, tag);
        e.put_u16(vmin);
        e.put_u16(vmax);
        e.put_u32(features);
        self.offered_min = vmin;
        self.offered_max = vmax;
        self.state = CState::HelloSent;
        Ok(e)
    }

    /// `VB_OP_EXPORT {func_class, name_len, name}` — announce a served
    /// function (§4). `busy` makes the double decline attachments.
    pub fn send_export(&mut self, func_class: u16, name: &[u8]) -> Result<Emit, u32> {
        if name.len() > VB_NAME_MAX as usize || self.n_exports >= MAX_EXPORTS {
            return Err(VB_ERR_MALFORMED);
        }
        // Find the slot first so aux can carry it for the ACK.
        let mut idx = usize::MAX;
        for i in 0..MAX_EXPORTS {
            if self.exports[i].is_none() {
                idx = i;
                break;
            }
        }
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_EXPORT, idx as u64)?;
        e.put_u16(func_class);
        e.put_u16(name.len() as u16);
        if !e.put(name) {
            self.our_inflight.take(e.tag);
            return Err(VB_ERR_MALFORMED);
        }
        let mut slot = CExport {
            id: 0,
            func_class,
            name: [0u8; VB_NAME_MAX as usize],
            nlen: name.len() as u8,
            busy: false,
        };
        slot.name[..name.len()].copy_from_slice(name);
        self.exports[idx] = Some(slot);
        self.n_exports += 1;
        Ok(e)
    }

    /// `VB_OP_DETACH {fh}` — kill an attachment (either direction).
    pub fn send_detach(&mut self, fh: u32) -> Result<Emit, u32> {
        if !self.fh_live(fh) {
            return Err(VB_ERR_FUNCTION_UNKNOWN);
        }
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_DETACH, fh as u64)?;
        e.put_u32(fh);
        Ok(e)
    }

    /// `VB_OP_FUNC_RESP {fh, status, body}` — the deferred answer to a
    /// parked FUNC_REQ (`tag` names the parked request-id). Echoes the
    /// REQ's tag; `status` is family-owned but mandatory.
    pub fn answer_func(
        &mut self,
        tag: u32,
        status: u32,
        body: &[u8],
    ) -> Result<Emit, u32> {
        let ent = match self.peer_inflight.take(tag) {
            Some(e) if e.op == VB_OP_FUNC_REQ => e,
            Some(e) => {
                let _ = self.peer_inflight.add(e.tag, e.op, e.aux);
                return Err(VB_ERR_BAD_STATE);
            }
            None => return Err(VB_ERR_REQ_UNKNOWN),
        };
        let mut e = Emit::new(VB_CLASS_FUNC, VB_OP_FUNC_RESP, tag);
        e.put_u32(ent.aux as u32);
        e.put_u32(status);
        if !e.put(body) {
            let _ = self.peer_inflight.add(ent.tag, ent.op, ent.aux);
            return Err(VB_ERR_MALFORMED);
        }
        Ok(e)
    }

    /// `VB_OP_PING {nonce}` (either direction).
    pub fn send_ping(&mut self, nonce: u64) -> Result<Emit, u32> {
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_PING, nonce)?;
        e.put_u64(nonce);
        Ok(e)
    }

    /// `VB_OP_BYE {reason}` — orderly teardown; no further ops.
    pub fn send_bye(&mut self, reason: u32) -> Result<Emit, u32> {
        let mut e = self.send_req(VB_CLASS_CTL, VB_OP_BYE, 0)?;
        e.put_u32(reason);
        self.state = CState::Closing;
        Ok(e)
    }
}
