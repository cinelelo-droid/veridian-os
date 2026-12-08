//! Lane 5 (linux-bridge) — the K-phase adapter binding the VB1
//! accepter (`crate::vb1::session::Session`, role A of
//! `kernel/docs/VBRIDGE-CONTRACT.md`) to the virtio-vsock device
//! model (`crate::virtio::vsock::VsockEndpoint`, spec §5.10).
//!
//! This is the join the two dormant models named but neither owned:
//! `vsock.rs`'s per-connection byte queue documents "the K-phase
//! adapter between `VsockConn` and the VB1 harness drains/fills
//! this", and `vb1/mod.rs` parks the AF_VSOCK binding as K-pending.
//! Until now a guest `vbridge` daemon had no path to a VB1 session:
//! the device-side endpoint surface existed, the session machine
//! existed, and nothing connected them. This file is that connection.
//!
//! Binding (contract §2, ratified): the guest connector dials
//! CID `VB_VSOCK_GUEST_CID` (3, the device's fixed `guest_cid`) →
//! host CID `VB_VSOCK_HOST_CID` (2) port `VB_VSOCK_PORT` (1024),
//! `SOCK_STREAM`. The adapter therefore:
//!
//! - **accepts** only `REQUEST`s at local port 1024 from peer CID 3
//!   (the device already rejects off-cid packets, so the CID check
//!   here is defense in depth at the trust boundary), and only one
//!   live VB1 session at a time — a second guest connection while a
//!   session is live is refused (`RST`), never queued;
//! - **pumps** stream bytes in both directions: `ConnEvent::Data`
//!   drains `VsockConn::recv` through `Session::feed_wire` and
//!   stages whatever the session emits back via `VsockConn::send`;
//!   `Accepted`/`Credit` (and any leg-loop `flush` call) retry the
//!   staged tail that a credit-stalled `send` left behind;
//! - **threads the epoch**: each accepted connection mints a fresh
//!   `Session` from the endpoint-owned `Accepter`; on teardown the
//!   session's epoch is absorbed back, so the next HELLO_ACK carries
//!   a strictly higher epoch (contract §3.3) and every id minted
//!   under the dead epoch stays dead;
//! - **tears down in both directions**: a VB1 close (BYE completed,
//!   framing fatal) flushes the final ERR/BYE_ACK bytes then
//!   `SHUTDOWN_BOTH`s the vsock connection; peer `SHUTDOWN` drains
//!   the last inbound bytes through the session before closing it
//!   (in-flight requests surface `VB_ERR_FAULT`, §3.6); peer `RST`
//!   closes the session immediately.
//!
//! Bounds (named, never silent): inbound/outbound staging queues
//! are `ADAPTER_WIRE_CAP` bytes — the same 8 KiB the harness pipe
//! uses (`session::WIRE_CAP`). A guest frame whose payload would
//! exceed the inbound queue can never complete; that is a fault
//! close (`VB_ERR_FAULT` locally, `RST` on the wire after the staged
//! tail drains), not a stall. Outbound VB1 requests the consumer
//! issues through `send_attach`/`send_func_req`/… are encoded into
//! the staging queue by `queue_emit` and are not on the wire until
//! a `flush` (event-driven or leg-loop) hands them to
//! `VsockConn::send` — `send` itself only stages into the device's
//! per-connection TX queue, and the device carries them when a
//! parked guest RX buffer and peer credit allow.
//!
//! Dormant-compiled in `vmm_smoke` like `vb1/` and `virtio/` until
//! the Linux leg instantiates the vsock device in its PCI topology
//! (Lane 4/boot coordination); host pins `r_lane5_vbvsock` mount
//! this file and drive it through the real device model.
//! `no_std`, no allocation, no `unsafe`.

use super::vb1::codec::{EMIT_PAY_CAP, Emit, Event};
use super::vb1::contract::{
    VB_ERR_BAD_STATE, VB_ERR_FAULT, VB_HDR_LEN, VB_VSOCK_GUEST_CID, VB_VSOCK_PORT,
};
use super::vb1::pipe::Q;
use super::vb1::session::{Accepter, Session};
use super::virtio::vsock::{
    ConnEvent, VIRTIO_VSOCK_SHUTDOWN_BOTH, Verdict, VsockConn, VsockEndpoint,
};

/// Byte staging bound per direction — mirrors `session::WIRE_CAP`:
/// every v1 control frame fits whole (largest emit payload is
/// `EMIT_PAY_CAP`), and function bodies up to the queue fill ride
/// stream-chunked through `feed_wire`'s frame pump.
pub const ADAPTER_WIRE_CAP: usize = 8192;

/// Recv staging chunk — one `VsockConn::recv` per pump iteration.
const RECV_CHUNK: usize = 512;

/// `(peer_cid, peer_port, local_port)` — the live connection's key.
type ConnKey = (u64, u32, u32);

/// The VB1-accepter-on-vsock endpoint. One live session at a time;
/// the `Accepter` epoch counter threads across reconnects.
pub struct VbVsockEndpoint {
    accepter: Accepter,
    session: Option<Session>,
    key: Option<ConnKey>,
    /// Encoded outbound VB1 bytes not yet accepted by
    /// `VsockConn::send` (credit/staging backpressure lives here,
    /// visibly — never dropped).
    tx_pending: Q<ADAPTER_WIRE_CAP>,
    /// Pump scratch (fields, not locals: the doorbell call chain in
    /// the leg runs on a tight domain stack).
    rxq: Q<ADAPTER_WIRE_CAP>,
    txq: Q<ADAPTER_WIRE_CAP>,
}

impl VbVsockEndpoint {
    pub const fn new() -> Self {
        VbVsockEndpoint {
            accepter: Accepter::new(),
            session: None,
            key: None,
            tx_pending: Q::new(),
            rxq: Q::new(),
            txq: Q::new(),
        }
    }

    /// The epoch counter as last absorbed from a finished session.
    pub fn epoch(&self) -> u32 {
        self.accepter.epoch()
    }

    /// The live (or just-closed, events-undrained) session, if any.
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// A session is live from `Accept` until its VB1 close completes.
    pub fn alive(&self) -> bool {
        self.session.as_ref().is_some_and(Session::alive)
    }

    /// Outbound VB1 bytes staged but not yet handed to the device.
    pub fn pending_bytes(&self) -> usize {
        self.tx_pending.len()
    }

    /// Drain one local-consumer event from the session, if live.
    pub fn poll_event(&mut self) -> Option<Event> {
        self.session.as_mut().and_then(Session::poll_event)
    }

    /// Encode one session emit into the outbound staging queue.
    /// `Err(VB_ERR_FAULT)` when the queue cannot hold it whole —
    /// the caller sees the refusal; nothing is truncated.
    pub fn queue_emit(&mut self, e: &Emit) -> Result<(), u32> {
        let mut buf = [0u8; VB_HDR_LEN + EMIT_PAY_CAP];
        let n = e.encode(&mut buf);
        self.tx_pending.push(&buf[..n]).map_err(|_| VB_ERR_FAULT)
    }

    /// Hand staged bytes to the connection; returns the count the
    /// device accepted this call (the remainder stays staged).
    pub fn flush(&mut self, conn: &mut VsockConn) -> usize {
        let n = conn.send(self.tx_pending.as_slice());
        self.tx_pending.consume(n);
        n
    }

    // ── Outbound requests (issued by the leg consumer; flush after) ──

    fn send_via(&mut self, emit: Result<Emit, u32>) -> Result<(), u32> {
        let e = emit?;
        self.queue_emit(&e)
    }

    /// `VB_OP_ATTACH {export_id}` on the live session.
    pub fn send_attach(&mut self, export_id: u32) -> Result<(), u32> {
        let s = self.session.as_mut().ok_or(VB_ERR_BAD_STATE)?;
        let e = s.send_attach(export_id);
        self.send_via(e)
    }

    /// `VB_OP_DETACH {fh}` on the live session.
    pub fn send_detach(&mut self, fh: u32) -> Result<(), u32> {
        let s = self.session.as_mut().ok_or(VB_ERR_BAD_STATE)?;
        let e = s.send_detach(fh);
        self.send_via(e)
    }

    /// `VB_OP_FUNC_REQ {fh, func_op, args…}` — the application
    /// execution verb: one function invocation against the guest
    /// function the accepter attached to.
    pub fn send_func_req(&mut self, fh: u32, func_op: u32, args: &[u8]) -> Result<(), u32> {
        let s = self.session.as_mut().ok_or(VB_ERR_BAD_STATE)?;
        let e = s.send_func_req(fh, func_op, args);
        self.send_via(e)
    }

    /// `VB_OP_PING {nonce}` on the live session.
    pub fn send_ping(&mut self, nonce: u64) -> Result<(), u32> {
        let s = self.session.as_mut().ok_or(VB_ERR_BAD_STATE)?;
        let e = s.send_ping(nonce);
        self.send_via(e)
    }

    /// `VB_OP_BYE {reason}` on the live session.
    pub fn send_bye(&mut self, reason: u32) -> Result<(), u32> {
        let s = self.session.as_mut().ok_or(VB_ERR_BAD_STATE)?;
        let e = s.send_bye(reason);
        self.send_via(e)
    }

    // ── Pump + teardown ─────────────────────────────────────────────

    /// Absorb the session's epoch and drop the connection key. The
    /// (closed) session stays stored so its events remain drainable
    /// via `poll_event` until the next accept replaces it.
    fn absorb(&mut self) {
        if let Some(s) = self.session.as_ref() {
            self.accepter.absorb(s);
        }
        self.key = None;
    }

    /// Close the vsock connection gracefully when the staged tail
    /// drained whole; abortively when bytes would die either way —
    /// RST names that loss on the wire instead of hiding it.
    fn close_conn(&mut self, conn: &mut VsockConn) {
        if self.tx_pending.is_empty() {
            conn.shutdown(VIRTIO_VSOCK_SHUTDOWN_BOTH as u8);
        } else {
            conn.rst();
        }
    }

    /// Drain every available inbound byte through the session and
    /// move emitted frames to the staging queue, flushing as we go.
    /// Returns `false` on a staging fault (queue overflow): the
    /// caller tears the connection down — a frame that can never
    /// complete in the queue must not stall silently.
    fn pump(&mut self, conn: &mut VsockConn) -> bool {
        let mut stage = [0u8; RECV_CHUNK];
        loop {
            let n = conn.recv(&mut stage);
            if n == 0 {
                break;
            }
            if self.rxq.push(&stage[..n]).is_err() {
                return false;
            }
            let Some(s) = self.session.as_mut() else {
                return false;
            };
            let _ = s.feed_wire(&mut self.rxq, &mut self.txq);
            if !self.txq.is_empty() {
                if self.tx_pending.push(self.txq.as_slice()).is_err() {
                    self.txq.clear();
                    return false;
                }
                self.txq.clear();
            }
            self.flush(conn);
            if !self.alive() {
                break;
            }
        }
        true
    }

    /// After a pump: a session that closed itself (BYE done, framing
    /// fatal) ends the vsock connection too (§3.5 observable teardown
    /// on the stream).
    fn after_pump(&mut self, conn: &mut VsockConn) {
        if self.key.is_some() && !self.alive() {
            self.close_conn(conn);
            self.absorb();
        }
    }

    /// Fault teardown: close the session locally (in-flight surfaces
    /// `VB_ERR_FAULT`), flush what staged, then RST — the bytes that
    /// could not be staged are named by the reset, not dropped.
    fn fault_teardown(&mut self, conn: &mut VsockConn) {
        if let Some(s) = self.session.as_mut() {
            s.close();
        }
        self.flush(conn);
        conn.rst();
        self.tx_pending.clear();
        self.absorb();
    }

    fn peer_gone(&mut self, conn: &mut VsockConn, reset: bool) {
        if let Some(s) = self.session.as_mut() {
            s.close();
        }
        self.absorb();
        if reset {
            // The device frees the slot when this callback returns;
            // staged bytes die with the descriptor — clear visibly.
            self.tx_pending.clear();
        } else {
            self.close_conn(conn);
        }
    }
}

impl VsockEndpoint for VbVsockEndpoint {
    fn on_connect(&mut self, local_port: u32, peer_cid: u64, peer_port: u32) -> Verdict {
        if local_port != VB_VSOCK_PORT || peer_cid != u64::from(VB_VSOCK_GUEST_CID) {
            return Verdict::Refuse;
        }
        if self.alive() {
            // One VB1 session at a time (§3: one stream, one epoch);
            // a parallel guest connection is refused, not queued.
            return Verdict::Refuse;
        }
        self.session = Some(self.accepter.accept());
        self.key = Some((peer_cid, peer_port, local_port));
        self.tx_pending.clear();
        self.rxq.clear();
        self.txq.clear();
        Verdict::Accept
    }

    fn on_conn(&mut self, conn: &mut VsockConn, event: ConnEvent) {
        let mine = self.key == Some((conn.peer_cid(), conn.peer_port(), conn.local_port()));
        if !mine {
            return;
        }
        match event {
            ConnEvent::Accepted | ConnEvent::Credit => {
                self.flush(conn);
            }
            ConnEvent::Data => {
                if self.pump(conn) {
                    self.after_pump(conn);
                } else {
                    self.fault_teardown(conn);
                }
            }
            ConnEvent::PeerShutdown { .. } => {
                // Drain any final bytes first (a BYE may be among
                // them), then close the session locally regardless
                // of which direction the peer shut: no more VB1
                // traffic can arrive on a closing stream.
                if !self.pump(conn) {
                    self.fault_teardown(conn);
                    return;
                }
                if self.key.is_some() && self.alive() {
                    self.peer_gone(conn, false);
                } else {
                    self.after_pump(conn);
                }
            }
            ConnEvent::PeerReset => {
                self.peer_gone(conn, true);
            }
        }
    }
}
