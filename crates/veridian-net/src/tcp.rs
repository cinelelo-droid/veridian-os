//! TCP (RFC 9293 subset) with an explicit state machine.
//!
//! Implemented: active/passive open, three-way handshake, sequence and
//! acknowledgement validation with 32-bit wraparound, retransmission
//! with per-connection RTO (RFC 6298, Karn's rule, bounded retries),
//! flow control (peer window + zero-window persist probes), a
//! documented congestion policy (slow start, congestion avoidance,
//! fast retransmit, NewReno-style fast recovery without SACK), limited
//! receive-side reordering (strictly in-order delivery; out-of-order
//! segments are counted and answered with a duplicate ACK), FIN/RST,
//! half-close, and TIME_WAIT.
//!
//! Not implemented (documented limits, NET-PROFILE.md): SACK, window
//! scaling, timestamps, delayed ACK, urgent data, ECN, simultaneous
//! open. Receive-side reordering is not queued — a reordered segment
//! is dropped and duplicate-ACKed, relying on the peer's
//! retransmission.

use crate::iface::{ClosedReason, Egress, Event, EventSink};
use crate::limits;
use crate::wire::{
    self, seq_in_window, seq_le, seq_lt, Ipv4Hdr, TcpHdr, TCP_FLAG_ACK, TCP_FLAG_FIN,
    TCP_FLAG_PSH, TCP_FLAG_RST, TCP_FLAG_SYN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpState {
    Closed,
    SynSent,
    SynRcvd,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
}

impl TcpState {
    pub fn name(self) -> &'static str {
        match self {
            TcpState::Closed => "CLOSED",
            TcpState::SynSent => "SYN-SENT",
            TcpState::SynRcvd => "SYN-RCVD",
            TcpState::Established => "ESTABLISHED",
            TcpState::FinWait1 => "FIN-WAIT-1",
            TcpState::FinWait2 => "FIN-WAIT-2",
            TcpState::CloseWait => "CLOSE-WAIT",
            TcpState::Closing => "CLOSING",
            TcpState::LastAck => "LAST-ACK",
            TcpState::TimeWait => "TIME-WAIT",
        }
    }
}

/// One outstanding (unacked) segment: a seq range plus flags. Data
/// bytes stay in the send ring until acked; SYN/FIN occupy one seq
/// unit each without ring storage.
#[derive(Debug, Clone, Copy)]
struct RtxSeg {
    live: bool,
    first: u32,
    /// Exclusive end (first + payload_len + (SYN|FIN ? 1 : 0)).
    end: u32,
    syn: bool,
    fin: bool,
    sent_at: u64,
    /// Karn: a retransmitted segment never contributes an RTT sample.
    retransmitted: bool,
}

impl RtxSeg {
    const fn new() -> Self {
        Self { live: false, first: 0, end: 0, syn: false, fin: false, sent_at: 0, retransmitted: false }
    }
}

pub struct Conn {
    live: bool,
    pub state: TcpState,
    pub local_port: u16,
    pub remote_port: u16,
    pub remote_ip: [u8; 4],
    // send side
    iss: u32,
    snd_una: u32,
    snd_nxt: u32,
    snd_wnd: u16,
    snd_wl1: u32,
    snd_wl2: u32,
    send_ring: [u8; limits::TCP_SEND_RING],
    send_head: usize,
    send_len: usize,
    fin_requested: bool,
    fin_seq: Option<u32>,
    // receive side
    irs: u32,
    rcv_nxt: u32,
    rcv_fin: bool,
    recv_ring: [u8; limits::TCP_RECV_RING],
    recv_head: usize,
    recv_len: usize,
    // retransmission
    rtx: [RtxSeg; limits::TCP_RTX_SLOTS],
    rto_ms: u64,
    rto_at: u64, // absolute deadline; u64::MAX = disarmed
    rto_attempts: u32,
    srtt: u32,
    rttvar: u32,
    sampled: bool,
    // congestion (documented policy: slow start / CA / fast rtx /
    // NewReno-lite recovery, no SACK)
    cwnd: u32,
    ssthresh: u32,
    dupacks: u32,
    fast_recovery: bool,
    recover: u32,
    // timers
    persist_at: u64,
    timewait_at: u64,
    finwait2_at: u64,
    // peer MSS (RFC default 536; ours is always TCP_MSS)
    peer_mss: u32,
    pub close_reason: Option<ClosedReason>,
    /// Parked in a listener backlog awaiting accept.
    accepted_pending: bool,
    /// Creation instant (TIME_WAIT recycling policy).
    created_at: u64,
}

impl Conn {
    const fn new() -> Self {
        Self {
            live: false,
            state: TcpState::Closed,
            local_port: 0,
            remote_port: 0,
            remote_ip: [0; 4],
            iss: 0,
            snd_una: 0,
            snd_nxt: 0,
            snd_wnd: 0,
            snd_wl1: 0,
            snd_wl2: 0,
            send_ring: [0; limits::TCP_SEND_RING],
            send_head: 0,
            send_len: 0,
            fin_requested: false,
            fin_seq: None,
            irs: 0,
            rcv_nxt: 0,
            rcv_fin: false,
            recv_ring: [0; limits::TCP_RECV_RING],
            recv_head: 0,
            recv_len: 0,
            rtx: [RtxSeg::new(); limits::TCP_RTX_SLOTS],
            rto_ms: limits::TCP_RTO_INIT_MS,
            rto_at: u64::MAX,
            rto_attempts: 0,
            srtt: 0,
            rttvar: 0,
            sampled: false,
            cwnd: limits::TCP_MSS as u32,
            ssthresh: u16::MAX as u32,
            dupacks: 0,
            fast_recovery: false,
            recover: 0,
            persist_at: u64::MAX,
            timewait_at: u64::MAX,
            finwait2_at: u64::MAX,
            peer_mss: 536,
            close_reason: None,
            accepted_pending: false,
            created_at: 0,
        }
    }

    fn unsent(&self) -> u32 {
        let tail = self.send_head as u64 + self.send_len as u64;
        let nxt = self.seq_to_ring_off(self.snd_nxt) as u64;
        tail.saturating_sub(nxt) as u32
    }

    fn seq_to_ring_off(&self, seq: u32) -> usize {
        self.send_head + (seq.wrapping_sub(self.snd_una) as usize)
    }

    fn flight(&self) -> u32 {
        self.snd_nxt.wrapping_sub(self.snd_una)
    }

    fn effective_window(&self) -> u32 {
        let win = (self.snd_wnd as u32).min(self.cwnd);
        win.saturating_sub(self.flight())
    }

    fn recv_free(&self) -> usize {
        limits::TCP_RECV_RING - self.recv_len
    }

    fn advertised_window(&self) -> u16 {
        self.recv_free().min(0xFFFF) as u16
    }
}

pub struct Listener {
    pub port: u16,
    backlog: [usize; limits::TCP_BACKLOG_MAX], // usize::MAX = free
    live: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TcpStats {
    pub segments_in: u64,
    pub bad_checksum: u64,
    pub bad_state: u64,
    pub resets_sent: u64,
    pub resets_received: u64,
    pub out_of_order: u64,
    pub zero_window_drops: u64,
    pub retransmits: u64,
    pub syn_dropped_full: u64,
    pub invalid_acks: u64,
    pub dup_acks: u64,
    pub timewait_recycled: u64,
}

pub struct Tcp {
    conns: [Conn; limits::TCP_CONNS_MAX],
    listeners: [Listener; limits::TCP_LISTENERS_MAX],
    isn_state: u64,
    ephe_next: u16,
    pub stats: TcpStats,
}

/// splitmix64 — a documented, non-cryptographic ISN mixer. ISN
/// predictability is an accepted limitation of this profile; the
/// mixer is test-seedable for deterministic FSM tests.
fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpError {
    TableFull,
    PortInUse,
    NoSuchConn,
    NoSuchListener,
    WrongState,
}

impl Tcp {
    pub const fn new() -> Self {
        Self {
            conns: [Conn::new(); limits::TCP_CONNS_MAX],
            listeners: [Listener { port: 0, backlog: [usize::MAX; limits::TCP_BACKLOG_MAX], live: false }; limits::TCP_LISTENERS_MAX],
            isn_state: 0x0123_4567_89AB_CDEF,
            ephe_next: 32768,
            stats: TcpStats::default(),
        }
    }

    /// Test seam: deterministic ISNs and ephemeral port base.
    pub fn set_isn_seed(&mut self, seed: u64) {
        self.isn_state = seed;
    }

    fn next_isn(&mut self) -> u32 {
        splitmix64(&mut self.isn_state) as u32
    }

    /// Ephemeral source port allocator (bounded, wrapping).
    pub fn next_ephemeral(&mut self) -> u16 {
        self.ephe_next = self.ephe_next.wrapping_add(1);
        if self.ephe_next < 32768 {
            self.ephe_next = 32768;
        }
        self.ephe_next
    }

    // ── service surface ─────────────────────────────────────────────

    pub fn listen(&mut self, port: u16) -> Result<usize, TcpError> {
        if port == 0 || self.listeners.iter().any(|l| l.live && l.port == port) {
            return Err(TcpError::PortInUse);
        }
        match self.listeners.iter().position(|l| !l.live) {
            Some(i) => {
                self.listeners[i] = Listener { port, backlog: [usize::MAX; limits::TCP_BACKLOG_MAX], live: true };
                Ok(i)
            }
            None => Err(TcpError::TableFull),
        }
    }

    pub fn unlisten(&mut self, listener: usize) -> Result<(), TcpError> {
        let busy = {
            let l = self.listeners.get(listener).ok_or(TcpError::NoSuchListener)?;
            if !l.live {
                return Err(TcpError::NoSuchListener);
            }
            l.backlog.iter().any(|&c| c != usize::MAX && self.conns[c].live)
        };
        if busy {
            return Err(TcpError::WrongState); // accept or abort children first
        }
        *self.listeners.get_mut(listener).unwrap() = Listener {
            port: 0,
            backlog: [usize::MAX; limits::TCP_BACKLOG_MAX],
            live: false,
        };
        Ok(())
    }

    /// Active open: emit SYN, enter SYN-SENT. Under table pressure the
    /// oldest TIME_WAIT connection is recycled (documented policy).
    pub fn connect(
        &mut self,
        now: u64,
        remote_ip: [u8; 4],
        remote_port: u16,
        local_port: u16,
        eg: &mut Egress,
    ) -> Result<usize, TcpError> {
        if local_port == 0 {
            return Err(TcpError::WrongState);
        }
        if self
            .conns
            .iter()
            .any(|c| c.live && c.local_port == local_port && c.remote_port == remote_port && c.remote_ip == remote_ip)
        {
            return Err(TcpError::PortInUse);
        }
        let slot = match self.free_or_recycle_slot(now) {
            Some(s) => s,
            None => return Err(TcpError::TableFull),
        };
        let iss = self.next_isn();
        {
            let c = &mut self.conns[slot];
            c.live = true;
            c.state = TcpState::SynSent;
            c.local_port = local_port;
            c.remote_port = remote_port;
            c.remote_ip = remote_ip;
            c.iss = iss;
            c.snd_una = iss;
            c.snd_nxt = iss.wrapping_add(1); // SYN consumes one seq unit
            c.rtx[0] = RtxSeg { live: true, first: iss, end: iss.wrapping_add(1), syn: true, fin: false, sent_at: now, retransmitted: false };
            c.rto_at = now + c.rto_ms;
            c.created_at = now;
        }
        self.emit_segment(slot, TCP_FLAG_SYN, iss, 0, &[], Some(limits::TCP_MSS as u16), eg);
        Ok(slot)
    }

    fn free_or_recycle_slot(&mut self, now: u64) -> Option<usize> {
        if let Some(i) = self.conns.iter().position(|c| !c.live) {
            return Some(i);
        }
        // Recycle the oldest TIME_WAIT (bounded-table policy).
        let mut best: Option<(u64, usize)> = None;
        for (i, c) in self.conns.iter().enumerate() {
            if c.live && c.state == TcpState::TimeWait {
                let age = now.saturating_sub(c.timewait_at.saturating_sub(limits::TCP_TIME_WAIT_MS));
                if best.map_or(true, |(b, _)| age > b) {
                    best = Some((age, i));
                }
            }
        }
        if let Some((_, i)) = best {
            self.conns[i] = Conn::new();
            self.stats.timewait_recycled += 1;
            return Some(i);
        }
        None
    }

    pub fn send(&mut self, slot: usize, data: &[u8]) -> Result<usize, TcpError> {
        let c = self.conns.get_mut(slot).ok_or(TcpError::NoSuchConn)?;
        if !c.live || (c.state != TcpState::Established && c.state != TcpState::CloseWait) {
            return Err(TcpError::WrongState);
        }
        if c.fin_requested {
            return Err(TcpError::WrongState);
        }
        let free = limits::TCP_SEND_RING - c.send_len;
        let n = data.len().min(free);
        let tail = c.send_head + c.send_len;
        c.send_ring[tail..tail + n].copy_from_slice(&data[..n]);
        c.send_len += n;
        Ok(n)
    }

    /// Read received bytes (FIFO). Returns (bytes, peer_fin_seen).
    pub fn recv(&mut self, slot: usize, out: &mut [u8]) -> Result<(usize, bool), TcpError> {
        let c = self.conns.get_mut(slot).ok_or(TcpError::NoSuchConn)?;
        if !c.live {
            return Err(TcpError::NoSuchConn);
        }
        let n = c.recv_len.min(out.len());
        let head = c.recv_head;
        out[..n].copy_from_slice(&c.recv_ring[head..head + n]);
        c.recv_head += n;
        c.recv_len -= n;
        if c.recv_len == 0 {
            c.recv_head = 0;
        }
        Ok((n, c.rcv_fin))
    }

    /// Half-close: request FIN after the send ring drains.
    pub fn shutdown_write(&mut self, slot: usize) -> Result<(), TcpError> {
        let c = self.conns.get_mut(slot).ok_or(TcpError::NoSuchConn)?;
        if !c.live || c.fin_requested {
            return Err(TcpError::WrongState);
        }
        match c.state {
            TcpState::Established | TcpState::SynSent | TcpState::SynRcvd | TcpState::CloseWait => {
                c.fin_requested = true;
                Ok(())
            }
            _ => Err(TcpError::WrongState),
        }
    }

    /// Abort: RST when anything is outstanding, free immediately.
    pub fn abort(&mut self, slot: usize, eg: &mut Egress, ev: &mut EventSink) -> Result<(), TcpError> {
        let (rip, seq, outstanding) = {
            let c = self.conns.get(slot).ok_or(TcpError::NoSuchConn)?;
            if !c.live {
                return Err(TcpError::NoSuchConn);
            }
            (c.remote_ip, c.snd_nxt, c.flight() > 0 || c.send_len > 0)
        };
        if outstanding {
            self.emit_segment(slot, TCP_FLAG_RST | TCP_FLAG_ACK, seq, 0, &[], None, eg);
            self.stats.resets_sent += 1;
        }
        self.conns[slot] = Conn::new();
        ev.push(Event::TcpClosed { slot, reason: ClosedReason::Aborted });
        Ok(())
    }

    /// Release a connection that reached CLOSED (after the service saw
    /// the event).
    pub fn release(&mut self, slot: usize) {
        if let Some(c) = self.conns.get_mut(slot) {
            *c = Conn::new();
        }
    }

    pub fn state_of(&self, slot: usize) -> Result<TcpState, TcpError> {
        match self.conns.get(slot) {
            Some(c) if c.live => Ok(c.state),
            _ => Err(TcpError::NoSuchConn),
        }
    }

    pub fn listener_port(&self, listener: usize) -> Result<u16, TcpError> {
        match self.listeners.get(listener) {
            Some(l) if l.live => Ok(l.port),
            _ => Err(TcpError::NoSuchListener),
        }
    }

    pub fn snapshot(&self, slot: usize) -> Result<ConnSnapshot, TcpError> {
        match self.conns.get(slot) {
            Some(c) if c.live => Ok(ConnSnapshot {
                state: c.state,
                local_port: c.local_port,
                remote_port: c.remote_port,
                remote_ip: c.remote_ip,
                snd_una: c.snd_una,
                snd_nxt: c.snd_nxt,
                rcv_nxt: c.rcv_nxt,
                snd_wnd: c.snd_wnd,
                cwnd: c.cwnd,
                ssthresh: c.ssthresh,
                rto_ms: c.rto_ms,
                inflight: c.flight(),
                send_buf_used: c.send_len,
                recv_buf_used: c.recv_len,
                peer_fin: c.rcv_fin,
                close_reason: c.close_reason,
            }),
            _ => Err(TcpError::NoSuchConn),
        }
    }

    /// Take one completed connection from a listener's backlog.
    pub fn accept(&mut self, listener: usize) -> Result<usize, TcpError> {
        let l = self.listeners.get_mut(listener).ok_or(TcpError::NoSuchListener)?;
        if !l.live {
            return Err(TcpError::NoSuchListener);
        }
        for i in 0..limits::TCP_BACKLOG_MAX {
            let cand = l.backlog[i];
            if cand != usize::MAX && self.conns.get(cand).map_or(false, |c| c.live && c.accepted_pending) {
                l.backlog[i] = usize::MAX;
                self.conns[cand].accepted_pending = false;
                return Ok(cand);
            }
        }
        Err(TcpError::WrongState) // backlog empty
    }

    pub fn backlog_len(&self, listener: usize) -> Result<usize, TcpError> {
        match self.listeners.get(listener) {
            Some(l) if l.live => Ok(l.backlog.iter().filter(|&&c| c != usize::MAX).count()),
            _ => Err(TcpError::NoSuchListener),
        }
    }

    // ── inbound ──────────────────────────────────────────────────────

    /// Handle one TCP segment (the exact IPv4 payload slice).
    pub fn on_segment(
        &mut self,
        now: u64,
        src: [u8; 4],
        seg: &[u8],
        pseudo: u32,
        eg: &mut Egress,
        ev: &mut EventSink,
        drops: &mut u64,
    ) {
        self.stats.segments_in += 1;
        let (hdr, payload) = match TcpHdr::parse(seg, pseudo) {
            Ok(v) => v,
            Err(_) => {
                self.stats.bad_checksum += 1;
                *drops += 1;
                return;
            }
        };
        let mss = parse_mss_option(&seg[..hdr.hdr_len]);
        let idx = match self
            .conns
            .iter()
            .position(|c| c.live && c.local_port == hdr.dst && c.remote_port == hdr.src && c.remote_ip == src)
        {
            Some(i) => i,
            None => {
                self.on_orphan_segment(src, hdr, payload, mss, eg);
                return;
            }
        };

        // RST first. Validation: SYN-SENT accepts only the RST that
        // answers our SYN (ack == iss+1); every other state requires an
        // in-window sequence number.
        if hdr.flags & TCP_FLAG_RST != 0 {
            let c = &self.conns[idx];
            let ok = match c.state {
                TcpState::SynSent => hdr.flags & TCP_FLAG_ACK != 0 && hdr.ack == c.iss.wrapping_add(1),
                TcpState::SynRcvd | TcpState::Established | TcpState::FinWait1 | TcpState::FinWait2
                | TcpState::CloseWait | TcpState::Closing | TcpState::LastAck => {
                    seq_in_window(hdr.seq, c.rcv_nxt, c.advertised_window().max(1))
                }
                TcpState::TimeWait => true,
                TcpState::Closed => false,
            };
            if ok {
                self.stats.resets_received += 1;
                self.conns[idx].state = TcpState::Closed;
                self.conns[idx].close_reason = Some(ClosedReason::Reset);
                ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Reset });
            } else {
                self.stats.bad_state += 1;
            }
            return;
        }

        match self.conns[idx].state {
            TcpState::SynSent => self.on_syn_sent(idx, now, hdr, payload, mss, eg, ev),
            TcpState::SynRcvd => self.on_syn_rcvd(idx, now, hdr, eg, ev),
            TcpState::Established
            | TcpState::FinWait1
            | TcpState::FinWait2
            | TcpState::CloseWait
            | TcpState::Closing
            | TcpState::LastAck
            | TcpState::TimeWait => self.on_open_family(idx, now, hdr, payload, eg, ev),
            TcpState::Closed => {
                self.stats.bad_state += 1;
            }
        }
    }

    fn on_orphan_segment(
        &mut self,
        src: [u8; 4],
        hdr: TcpHdr,
        payload: &[u8],
        mss: Option<u16>,
        eg: &mut Egress,
    ) {
        if hdr.flags & TCP_FLAG_RST != 0 {
            return; // never answer a RST
        }
        // A fresh SYN for a bound listener port: passive open.
        if hdr.flags & TCP_FLAG_SYN != 0 && hdr.flags & TCP_FLAG_ACK == 0 {
            if let Some(li) = self.listeners.iter().position(|l| l.live && l.port == hdr.dst) {
                self.open_passive(li, src, hdr, mss, eg);
                return;
            }
        }
        // Unowned 4-tuple: ACK → RST(seq=ack); bare → RST+ACK.
        let cfg = eg.cfg;
        let (flags, seq, ack) = if hdr.flags & TCP_FLAG_ACK != 0 {
            (TCP_FLAG_RST, hdr.ack, 0)
        } else {
            let seg_len = payload.len() as u32
                + u32::from(hdr.flags & TCP_FLAG_SYN != 0)
                + u32::from(hdr.flags & TCP_FLAG_FIN != 0);
            (TCP_FLAG_RST | TCP_FLAG_ACK, 0, hdr.seq.wrapping_add(seg_len))
        };
        let mut buf = [0u8; limits::MTU];
        let n = TcpHdr::emit(&mut buf, hdr.dst, hdr.src, seq, ack, flags, 0, &[], None, cfg.ip, src);
        let _ = eg.send_l4(src, Ipv4Hdr::PROTO_TCP, &buf[..n]);
        self.stats.resets_sent += 1;
    }

    fn open_passive(
        &mut self,
        _listener: usize,
        src: [u8; 4],
        hdr: TcpHdr,
        mss: Option<u16>,
        eg: &mut Egress,
    ) {
        let syn_rcvd = self.conns.iter().filter(|c| c.live && c.state == TcpState::SynRcvd).count();
        if syn_rcvd >= limits::TCP_SYN_RCVD_MAX {
            self.stats.syn_dropped_full += 1;
            return;
        }
        let now = eg.now;
        let slot = match self.free_or_recycle_slot(now) {
            Some(s) => s,
            None => {
                self.stats.syn_dropped_full += 1;
                return;
            }
        };
        let iss = self.next_isn();
        {
            let c = &mut self.conns[slot];
            c.live = true;
            c.state = TcpState::SynRcvd;
            c.local_port = hdr.dst;
            c.remote_port = hdr.src;
            c.remote_ip = src;
            c.iss = iss;
            c.snd_una = iss;
            c.snd_nxt = iss.wrapping_add(1);
            c.irs = hdr.seq;
            c.rcv_nxt = hdr.seq.wrapping_add(1);
            c.snd_wnd = hdr.window;
            c.snd_wl1 = hdr.seq;
            c.snd_wl2 = hdr.ack;
            c.peer_mss = mss.map(|m| m.clamp(64, limits::TCP_MSS as u16) as u32).unwrap_or(536);
            c.rtx[0] = RtxSeg { live: true, first: iss, end: iss.wrapping_add(1), syn: true, fin: false, sent_at: now, retransmitted: false };
            c.rto_at = now + c.rto_ms;
            c.created_at = now;
        }
        let rcv = self.conns[slot].rcv_nxt;
        self.emit_segment(slot, TCP_FLAG_SYN | TCP_FLAG_ACK, iss, rcv, &[], Some(limits::TCP_MSS as u16), eg);
    }

    fn on_syn_sent(
        &mut self,
        idx: usize,
        now: u64,
        hdr: TcpHdr,
        payload: &[u8],
        mss: Option<u16>,
        eg: &mut Egress,
        ev: &mut EventSink,
    ) {
        let iss = self.conns[idx].iss;
        if hdr.flags & TCP_FLAG_SYN == 0 {
            // A bare ACK in SYN-SENT: nothing to do (our SYN was not
            // answered); an acceptable RST path already ran.
            self.stats.bad_state += 1;
            return;
        }
        if hdr.flags & TCP_FLAG_ACK != 0 {
            if hdr.ack != iss.wrapping_add(1) {
                // Invalid ACK answering our SYN → RST (§3.4), keep waiting.
                self.stats.invalid_acks += 1;
                let (rip, rport, lport) = {
                    let c = &self.conns[idx];
                    (c.remote_ip, c.remote_port, c.local_port)
                };
                let cfg = eg.cfg;
                let mut buf = [0u8; limits::MTU];
                let n = TcpHdr::emit(&mut buf, lport, rport, hdr.ack, 0, TCP_FLAG_RST, 0, &[], None, cfg.ip, rip);
                let _ = eg.send_l4(rip, Ipv4Hdr::PROTO_TCP, &buf[..n]);
                self.stats.resets_sent += 1;
                return;
            }
            // Established: record IRS, window, MSS; sample the SYN RTT.
            self.ack_sample_rtt(idx, now);
            {
                let c = &mut self.conns[idx];
                c.state = TcpState::Established;
                c.irs = hdr.seq;
                c.rcv_nxt = hdr.seq.wrapping_add(1);
                c.snd_una = hdr.ack;
                c.snd_wnd = hdr.window;
                c.snd_wl1 = hdr.seq;
                c.snd_wl2 = hdr.ack;
                c.peer_mss = mss.map(|m| m.clamp(64, limits::TCP_MSS as u16) as u32).unwrap_or(536);
                c.rtx[0] = RtxSeg::new();
                c.rto_at = u64::MAX;
                c.rto_attempts = 0;
            }
            if !payload.is_empty() {
                self.deliver_payload(idx, hdr.seq.wrapping_add(1), payload, eg, ev);
            }
            self.send_ack(idx, eg);
            ev.push(Event::TcpEstablished { slot: idx });
            return;
        }
        // Bare SYN from the peer = simultaneous open — unsupported,
        // documented: re-answer nothing, count it.
        self.stats.bad_state += 1;
    }

    fn on_syn_rcvd(&mut self, idx: usize, now: u64, hdr: TcpHdr, eg: &mut Egress, ev: &mut EventSink) {
        let iss = self.conns[idx].iss;
        if hdr.flags & TCP_FLAG_ACK != 0 && hdr.ack == iss.wrapping_add(1) && hdr.seq == self.conns[idx].rcv_nxt {
            self.ack_sample_rtt(idx, now);
            let port = self.conns[idx].local_port;
            {
                let c = &mut self.conns[idx];
                c.state = TcpState::Established;
                c.snd_una = hdr.ack;
                c.snd_wnd = hdr.window.max(c.snd_wnd);
                c.snd_wl1 = hdr.seq;
                c.snd_wl2 = hdr.ack;
                c.rtx[0] = RtxSeg::new();
                c.rto_at = u64::MAX;
                c.rto_attempts = 0;
            }
            if let Some(li) = self.listeners.iter().position(|l| l.live && l.port == port) {
                if let Some(bi) = self.listeners[li].backlog.iter().position(|&b| b == usize::MAX) {
                    self.listeners[li].backlog[bi] = idx;
                    self.conns[idx].accepted_pending = true;
                    self.send_ack(idx, eg);
                    ev.push(Event::TcpAcceptReady { listener: li });
                    return;
                }
            }
            // Listener gone or backlog full: reset the peer honestly.
            self.stats.bad_state += 1;
            let (rip, lport, rport) = {
                let c = &self.conns[idx];
                (c.remote_ip, c.local_port, c.remote_port)
            };
            let cfg = eg.cfg;
            let mut buf = [0u8; limits::MTU];
            let n = TcpHdr::emit(&mut buf, lport, rport, iss.wrapping_add(1), 0, TCP_FLAG_RST, 0, &[], None, cfg.ip, rip);
            let _ = eg.send_l4(rip, Ipv4Hdr::PROTO_TCP, &buf[..n]);
            self.stats.resets_sent += 1;
            self.conns[idx] = Conn::new();
            ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Refused });
            return;
        }
        if hdr.flags & TCP_FLAG_SYN != 0 && hdr.seq == self.conns[idx].irs {
            // Retransmitted peer SYN: re-answer the SYN-ACK.
            let rcv = self.conns[idx].rcv_nxt;
            self.emit_segment(idx, TCP_FLAG_SYN | TCP_FLAG_ACK, iss, rcv, &[], Some(limits::TCP_MSS as u16), eg);
            return;
        }
        self.stats.bad_state += 1;
    }

    fn on_open_family(
        &mut self,
        idx: usize,
        now: u64,
        hdr: TcpHdr,
        payload: &[u8],
        eg: &mut Egress,
        ev: &mut EventSink,
    ) {
        // TIME_WAIT: answer only a retransmitted FIN.
        if self.conns[idx].state == TcpState::TimeWait {
            let rcv = self.conns[idx].rcv_nxt;
            if hdr.flags & TCP_FLAG_FIN != 0 && hdr.seq.wrapping_add(payload.len() as u32) == rcv.wrapping_sub(1) {
                self.conns[idx].timewait_at = now + limits::TCP_TIME_WAIT_MS;
                self.send_ack(idx, eg);
            }
            return;
        }
        // A SYN inside an open connection is a violation → reset.
        if hdr.flags & TCP_FLAG_SYN != 0 {
            self.stats.bad_state += 1;
            self.conns[idx].state = TcpState::Closed;
            self.conns[idx].close_reason = Some(ClosedReason::Reset);
            ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Reset });
            return;
        }

        // ACK processing.
        if hdr.flags & TCP_FLAG_ACK != 0 {
            self.process_ack(idx, now, hdr, eg, ev);
        }
        if !self.conns[idx].live || self.conns[idx].state == TcpState::Closed {
            return;
        }

        // Window update (SND.WL1/WL2 guard).
        {
            let c = &mut self.conns[idx];
            if c.snd_wl1 == 0 && c.snd_wl2 == 0 {
                c.snd_wnd = hdr.window;
                c.snd_wl1 = hdr.seq;
                c.snd_wl2 = hdr.ack;
            } else if seq_lt(c.snd_wl1, hdr.seq) || (hdr.seq == c.snd_wl1 && seq_le(c.snd_wl2, hdr.ack)) {
                if hdr.window > c.snd_wnd {
                    c.persist_at = u64::MAX; // the window opened: disarm persist
                }
                c.snd_wnd = hdr.window;
                c.snd_wl1 = hdr.seq;
                c.snd_wl2 = hdr.ack;
            }
        }

        // Data.
        if !payload.is_empty() {
            self.deliver_payload(idx, hdr.seq, payload, eg, ev);
        }

        // Peer FIN.
        if hdr.flags & TCP_FLAG_FIN != 0 {
            let fin_seq = hdr.seq.wrapping_add(payload.len() as u32);
            let rcv = self.conns[idx].rcv_nxt;
            let already = self.conns[idx].rcv_fin;
            if fin_seq == rcv && !already {
                let c = &mut self.conns[idx];
                c.rcv_fin = true;
                c.rcv_nxt = c.rcv_nxt.wrapping_add(1);
                match c.state {
                    TcpState::Established => c.state = TcpState::CloseWait,
                    TcpState::FinWait1 => {
                        if c.fin_seq.map_or(false, |f| seq_le(f.wrapping_add(1), c.snd_una)) {
                            c.state = TcpState::TimeWait;
                            c.timewait_at = now + limits::TCP_TIME_WAIT_MS;
                        } else {
                            c.state = TcpState::Closing;
                        }
                    }
                    TcpState::FinWait2 => {
                        c.state = TcpState::TimeWait;
                        c.timewait_at = now + limits::TCP_TIME_WAIT_MS;
                    }
                    _ => {}
                }
                self.send_ack(idx, eg);
                ev.push(Event::TcpReadable { slot: idx }); // EOF signal
            } else if !seq_lt(fin_seq, rcv) {
                self.stats.out_of_order += 1;
                self.send_ack(idx, eg);
            }
        }

        // Our FIN acked transitions.
        let (fin_seq, snd_una, state) = {
            let c = &self.conns[idx];
            (c.fin_seq, c.snd_una, c.state)
        };
        if let Some(fs) = fin_seq {
            if seq_le(fs.wrapping_add(1), snd_una) {
                let c = &mut self.conns[idx];
                match c.state {
                    TcpState::FinWait1 => {
                        if c.rcv_fin {
                            c.state = TcpState::TimeWait;
                            c.timewait_at = now + limits::TCP_TIME_WAIT_MS;
                        } else {
                            c.state = TcpState::FinWait2;
                            c.finwait2_at = now + limits::TCP_FIN_WAIT2_MS;
                        }
                    }
                    TcpState::Closing => {
                        c.state = TcpState::TimeWait;
                        c.timewait_at = now + limits::TCP_TIME_WAIT_MS;
                    }
                    TcpState::LastAck => {
                        c.state = TcpState::Closed;
                        c.close_reason = Some(ClosedReason::Closed);
                        ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Closed });
                    }
                    _ => {}
                }
            }
        }
    }

    fn process_ack(
        &mut self,
        idx: usize,
        now: u64,
        hdr: TcpHdr,
        eg: &mut Egress,
        ev: &mut EventSink,
    ) {
        let (una, nxt) = {
            let c = &self.conns[idx];
            (c.snd_una, c.snd_nxt)
        };
        if hdr.ack == una || seq_lt(hdr.ack, una) {
            if hdr.ack == una
                && nxt != una
                && hdr.window == self.conns[idx].snd_wnd
                && !self.conns[idx].fast_recovery
            {
                self.conns[idx].dupacks += 1;
                self.stats.dup_acks += 1;
                if self.conns[idx].dupacks >= limits::TCP_DUPACK_THRESH {
                    self.fast_retransmit(idx, eg);
                }
            }
            return;
        }
        if seq_lt(nxt, hdr.ack) {
            self.stats.invalid_acks += 1;
            self.send_ack(idx, eg); // challenge ACK
            return;
        }
        // Acceptable ACK.
        let old_una = una;
        let sample = {
            let c = &mut self.conns[idx];
            c.snd_una = hdr.ack;
            let freed = hdr.ack.wrapping_sub(old_una) as usize;
            let data_acked = freed.min(c.send_len);
            c.send_head += data_acked;
            c.send_len -= data_acked;
            if c.send_len == 0 {
                c.send_head = 0;
            }
            let mut sample: Option<u64> = None;
            for e in c.rtx.iter_mut() {
                if e.live && seq_le(e.end, hdr.ack) {
                    if !e.retransmitted {
                        sample = Some(e.sent_at);
                    }
                    *e = RtxSeg::new();
                }
            }
            if c.rtx.iter().all(|e| !e.live) {
                c.rto_at = u64::MAX;
                c.rto_attempts = 0;
            }
            sample
        };
        if let Some(t0) = sample {
            self.update_rtt(idx, now.saturating_sub(t0));
        }
        // Window opens also disarm persist (covers first-window ACKs).
        if hdr.window > self.conns[idx].snd_wnd {
            self.conns[idx].persist_at = u64::MAX;
        }
        self.on_new_ack(idx, eg);
    }

    fn on_new_ack(&mut self, idx: usize, _eg: &mut Egress) {
        let c = &mut self.conns[idx];
        if c.fast_recovery {
            if seq_le(c.recover, c.snd_una) {
                c.fast_recovery = false;
                c.dupacks = 0;
                c.cwnd = c.ssthresh;
            } else {
                c.cwnd = c.ssthresh.max(c.flight() + c.peer_mss);
            }
            return;
        }
        c.dupacks = 0;
        if c.cwnd < c.ssthresh {
            c.cwnd = c.cwnd.saturating_add(c.peer_mss); // slow start
        } else {
            let add = c.peer_mss.saturating_mul(c.peer_mss) / c.cwnd.max(1);
            c.cwnd = c.cwnd.saturating_add(add.max(1)); // congestion avoidance
        }
        if c.cwnd > 0xFFF0 {
            c.cwnd = 0xFFF0;
        }
    }

    fn fast_retransmit(&mut self, idx: usize, eg: &mut Egress) {
        {
            let c = &mut self.conns[idx];
            if c.fast_recovery {
                return;
            }
            c.fast_recovery = true;
            c.recover = c.snd_nxt;
            let flight = c.flight();
            c.ssthresh = (flight / 2).max(2 * c.peer_mss).min(0xFFFF);
            c.cwnd = c.ssthresh + limits::TCP_DUPACK_THRESH as u32 * c.peer_mss;
        }
        self.retransmit_head(idx, eg);
    }

    fn update_rtt(&mut self, idx: usize, rtt_ms: u64) {
        let c = &mut self.conns[idx];
        let r = rtt_ms.clamp(1, 60_000) as u32;
        if !c.sampled {
            c.sampled = true;
            c.srtt = r;
            c.rttvar = r / 2;
        } else {
            let err = (c.srtt as i64 - r as i64).unsigned_abs() as u32;
            c.rttvar = (c.rttvar * 3 + err) / 4;
            c.srtt = (c.srtt * 7 + r) / 8;
        }
        let base = c.srtt as u64 + 4 * c.rttvar as u64;
        c.rto_ms = base.clamp(limits::TCP_RTO_MIN_MS, limits::TCP_RTO_MAX_MS);
    }

    fn ack_sample_rtt(&mut self, idx: usize, now: u64) {
        let t0 = {
            let c = &self.conns[idx];
            match c.rtx.iter().find(|e| e.live && e.syn && !e.retransmitted) {
                Some(e) => Some(e.sent_at),
                None => None,
            }
        };
        if let Some(t0) = t0 {
            self.update_rtt(idx, now.saturating_sub(t0));
        }
    }

    // ── payload delivery (strictly in-order) ─────────────────────────

    fn deliver_payload(
        &mut self,
        idx: usize,
        seq: u32,
        payload: &[u8],
        eg: &mut Egress,
        ev: &mut EventSink,
    ) {
        let expected = self.conns[idx].rcv_nxt;
        if seq != expected {
            if seq_lt(seq, expected) {
                self.stats.dup_acks += 1; // fully duplicate data
            } else {
                self.stats.out_of_order += 1; // reorder: drop + dup-ACK
            }
            self.send_ack(idx, eg);
            return;
        }
        let free = self.conns[idx].recv_free();
        if payload.len() > free {
            self.stats.zero_window_drops += 1;
            self.send_ack(idx, eg);
            return;
        }
        {
            let c = &mut self.conns[idx];
            let tail = c.recv_head + c.recv_len;
            c.recv_ring[tail..tail + payload.len()].copy_from_slice(payload);
            c.recv_len += payload.len();
            c.rcv_nxt = c.rcv_nxt.wrapping_add(payload.len() as u32);
        }
        self.send_ack(idx, eg);
        ev.push(Event::TcpReadable { slot: idx });
    }

    fn send_ack(&mut self, idx: usize, eg: &mut Egress) {
        let (live, seq, ack) = {
            let c = &self.conns[idx];
            (c.live, c.snd_nxt, c.rcv_nxt)
        };
        if !live {
            return;
        }
        self.emit_segment(idx, TCP_FLAG_ACK, seq, ack, &[], None, eg);
    }

    // ── emission ─────────────────────────────────────────────────────

    fn emit_segment(
        &mut self,
        idx: usize,
        flags: u8,
        seq: u32,
        ack: u32,
        payload: &[u8],
        mss: Option<u16>,
        eg: &mut Egress,
    ) {
        let (live, lport, rport, rip, win) = {
            let c = &self.conns[idx];
            (c.live, c.local_port, c.remote_port, c.remote_ip, c.advertised_window())
        };
        if !live {
            return;
        }
        let cfg = eg.cfg;
        let mut buf = [0u8; limits::MTU];
        let n = TcpHdr::emit(&mut buf, lport, rport, seq, ack, flags, win, payload, mss, cfg.ip, rip);
        let _ = eg.send_l4(rip, Ipv4Hdr::PROTO_TCP, &buf[..n]);
    }

    // ── timers / segmenter (poll) ────────────────────────────────────

    pub fn poll(&mut self, now: u64, eg: &mut Egress, ev: &mut EventSink) {
        for idx in 0..limits::TCP_CONNS_MAX {
            if !self.conns[idx].live {
                continue;
            }
            self.conn_poll(idx, now, eg, ev);
        }
    }

    fn conn_poll(&mut self, idx: usize, now: u64, eg: &mut Egress, ev: &mut EventSink) {
        // RTO expiry.
        if self.conns[idx].rto_at != u64::MAX && self.conns[idx].rto_at <= now {
            self.on_rto(idx, now, eg, ev);
            if !self.conns[idx].live || self.conns[idx].state == TcpState::Closed {
                return;
            }
        }
        // Persist (zero-window) probe.
        if self.conns[idx].persist_at != u64::MAX && self.conns[idx].persist_at <= now {
            self.on_persist(idx, now, eg);
        }
        // TIME_WAIT expiry.
        if self.conns[idx].state == TcpState::TimeWait && self.conns[idx].timewait_at <= now {
            let c = &mut self.conns[idx];
            c.state = TcpState::Closed;
            c.close_reason = Some(ClosedReason::Closed);
            ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Closed });
            return;
        }
        // FIN_WAIT_2 abandonment.
        if self.conns[idx].state == TcpState::FinWait2 && self.conns[idx].finwait2_at <= now {
            let c = &mut self.conns[idx];
            c.state = TcpState::Closed;
            c.close_reason = Some(ClosedReason::Timeout);
            ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Timeout });
            return;
        }
        // Segmenter.
        self.segmenter(idx, eg);
    }

    fn on_rto(&mut self, idx: usize, now: u64, eg: &mut Egress, ev: &mut EventSink) {
        {
            let c = &mut self.conns[idx];
            c.rto_attempts += 1;
            let is_syn = c.state == TcpState::SynSent || c.state == TcpState::SynRcvd;
            let limit = if is_syn { limits::TCP_SYN_RTX_LIMIT } else { limits::TCP_RTX_LIMIT };
            if c.rto_attempts > limit {
                c.state = TcpState::Closed;
                c.close_reason = Some(ClosedReason::Timeout);
                ev.push(Event::TcpClosed { slot: idx, reason: ClosedReason::Timeout });
                return;
            }
            let flight = c.flight();
            c.ssthresh = (flight / 2).max(2 * c.peer_mss).min(0xFFFF);
            c.cwnd = c.peer_mss;
            c.dupacks = 0;
            c.fast_recovery = false;
            c.rto_ms = (c.rto_ms * 2).min(limits::TCP_RTO_MAX_MS);
            c.rto_at = now + c.rto_ms;
        }
        self.retransmit_head(idx, eg);
    }

    fn retransmit_head(&mut self, idx: usize, eg: &mut Egress) {
        let head = {
            let c = &self.conns[idx];
            let mut best: Option<u32> = None;
            let mut best_idx = usize::MAX;
            for (i, e) in c.rtx.iter().enumerate() {
                if e.live && best.map_or(true, |b| seq_lt(e.first, b)) {
                    best = Some(e.first);
                    best_idx = i;
                }
            }
            if best_idx == usize::MAX {
                None
            } else {
                Some(c.rtx[best_idx])
            }
        };
        let Some(e) = head else { return };
        self.stats.retransmits += 1;
        if e.syn || e.fin || e.end == e.first {
            // Control re-send: SYN / SYN-ACK / FIN.
            let (state, rcv) = {
                let c = &self.conns[idx];
                (c.state, c.rcv_nxt)
            };
            let (flags, ack, mss) = if e.syn {
                if state == TcpState::SynSent {
                    (TCP_FLAG_SYN, 0, Some(limits::TCP_MSS as u16))
                } else {
                    (TCP_FLAG_SYN | TCP_FLAG_ACK, rcv, Some(limits::TCP_MSS as u16))
                }
            } else if e.fin {
                (TCP_FLAG_FIN | TCP_FLAG_ACK, rcv, None)
            } else {
                (TCP_FLAG_ACK, rcv, None)
            };
            self.emit_segment(idx, flags, e.first, ack, &[], mss, eg);
            self.mark_retransmitted(idx, e.first, eg.now);
            return;
        }
        // Data: bytes still sit in the send ring at [off, off+len).
        let len = (e.end.wrapping_sub(e.first)) as usize;
        let off = self.conns[idx].seq_to_ring_off(e.first);
        if off + len <= limits::TCP_SEND_RING {
            let mut data = [0u8; limits::TCP_MSS];
            let n = len.min(limits::TCP_MSS);
            {
                let c = &self.conns[idx];
                data[..n].copy_from_slice(&c.send_ring[off..off + n]);
            }
            let rcv = self.conns[idx].rcv_nxt;
            self.emit_segment(idx, TCP_FLAG_ACK | TCP_FLAG_PSH, e.first, rcv, &data[..n], None, eg);
            self.mark_retransmitted(idx, e.first, eg.now);
        }
    }

    fn mark_retransmitted(&mut self, idx: usize, first: u32, now: u64) {
        for e in self.conns[idx].rtx.iter_mut() {
            if e.live && e.first == first {
                e.retransmitted = true;
                e.sent_at = now;
            }
        }
    }

    fn on_persist(&mut self, idx: usize, now: u64, eg: &mut Egress) {
        let unsent = self.conns[idx].unsent();
        if unsent > 0 {
            let seq = self.conns[idx].snd_nxt;
            let off = self.conns[idx].seq_to_ring_off(seq);
            if off < limits::TCP_SEND_RING {
                let byte = self.conns[idx].send_ring[off];
                self.conns[idx].snd_nxt = seq.wrapping_add(1);
                self.queue_rtx(idx, seq, seq.wrapping_add(1), now);
                let rcv = self.conns[idx].rcv_nxt;
                self.emit_segment(idx, TCP_FLAG_ACK, seq, rcv, &[byte], None, eg);
            }
        } else {
            self.send_ack(idx, eg);
        }
        self.conns[idx].persist_at = now + limits::TCP_PERSIST_MS;
    }

    fn queue_rtx(&mut self, idx: usize, first: u32, end: u32, now: u64) -> bool {
        let c = &mut self.conns[idx];
        match c.rtx.iter().position(|e| !e.live) {
            Some(slot) => {
                c.rtx[slot] = RtxSeg { live: true, first, end, syn: false, fin: false, sent_at: now, retransmitted: false };
                if c.rto_at == u64::MAX {
                    c.rto_at = now + c.rto_ms;
                }
                true
            }
            None => false,
        }
    }

    fn segmenter(&mut self, idx: usize, eg: &mut Egress) {
        loop {
            let state = self.conns[idx].state;
            if state != TcpState::Established
                && state != TcpState::CloseWait
                && state != TcpState::FinWait1
                && state != TcpState::LastAck
                && state != TcpState::SynRcvd
            {
                return;
            }
            let (win, unsent) = {
                let c = &self.conns[idx];
                (c.effective_window(), c.unsent())
            };
            if win == 0 {
                let c = &mut self.conns[idx];
                if (unsent > 0 || (c.fin_requested && c.fin_seq.is_none())) && c.persist_at == u64::MAX {
                    c.persist_at = eg.now + limits::TCP_PERSIST_MS;
                }
                return;
            }
            if unsent > 0 {
                let (mss, seq, off) = {
                    let c = &self.conns[idx];
                    (c.peer_mss, c.snd_nxt, c.seq_to_ring_off(c.snd_nxt))
                };
                let n = (unsent.min(mss).min(win)) as usize;
                if off + n > limits::TCP_SEND_RING || n == 0 {
                    return;
                }
                let mut data = [0u8; limits::TCP_MSS];
                {
                    let c = &self.conns[idx];
                    data[..n].copy_from_slice(&c.send_ring[off..off + n]);
                }
                let end = seq.wrapping_add(n as u32);
                self.conns[idx].snd_nxt = end;
                self.queue_rtx(idx, seq, end, eg.now);
                let rcv = self.conns[idx].rcv_nxt;
                self.emit_segment(idx, TCP_FLAG_ACK | TCP_FLAG_PSH, seq, rcv, &data[..n], None, eg);
                continue;
            }
            // FIN.
            let (fin_req, fin_sent, rtx_free) = {
                let c = &self.conns[idx];
                (c.fin_requested, c.fin_seq.is_some(), c.rtx.iter().any(|e| !e.live))
            };
            if fin_req && !fin_sent && rtx_free {
                let seq = self.conns[idx].snd_nxt;
                {
                    let c = &mut self.conns[idx];
                    c.fin_seq = Some(seq);
                    c.snd_nxt = seq.wrapping_add(1);
                    let end = seq.wrapping_add(1);
                    if let Some(s) = c.rtx.iter().position(|e| !e.live) {
                        c.rtx[s] = RtxSeg { live: true, first: seq, end, syn: false, fin: true, sent_at: eg.now, retransmitted: false };
                        if c.rto_at == u64::MAX {
                            c.rto_at = eg.now + c.rto_ms;
                        }
                    }
                    match c.state {
                        TcpState::Established => c.state = TcpState::FinWait1,
                        TcpState::CloseWait => c.state = TcpState::LastAck,
                        _ => {}
                    }
                }
                let rcv = self.conns[idx].rcv_nxt;
                self.emit_segment(idx, TCP_FLAG_FIN | TCP_FLAG_ACK, seq, rcv, &[], None, eg);
                continue;
            }
            return;
        }
    }
}

/// MSS option parser for a SYN segment (bytes = the full header).
fn parse_mss_option(hdr_bytes: &[u8]) -> Option<u16> {
    let mut i = 20;
    while i + 1 < hdr_bytes.len() {
        match hdr_bytes[i] {
            0 => return None, // EOL
            1 => i += 1,      // NOP
            2 => {
                if i + 4 <= hdr_bytes.len() && hdr_bytes[i + 1] == 4 {
                    return Some(u16::from_be_bytes([hdr_bytes[i + 2], hdr_bytes[i + 3]]));
                }
                return None; // malformed
            }
            other => {
                let len = hdr_bytes[i + 1];
                if len < 2 {
                    return None; // malformed
                }
                i += len as usize; // skip unknown option
            }
        }
    }
    None
}

/// Readable connection snapshot (service status surface).
#[derive(Debug, Clone, Copy)]
pub struct ConnSnapshot {
    pub state: TcpState,
    pub local_port: u16,
    pub remote_port: u16,
    pub remote_ip: [u8; 4],
    pub snd_una: u32,
    pub snd_nxt: u32,
    pub rcv_nxt: u32,
    pub snd_wnd: u16,
    pub cwnd: u32,
    pub ssthresh: u32,
    pub rto_ms: u64,
    pub inflight: u32,
    pub send_buf_used: usize,
    pub recv_buf_used: usize,
    pub peer_fin: bool,
    pub close_reason: Option<ClosedReason>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_deterministic() {
        let mut a = 0x1111_2222_3333_4444u64;
        let mut b = 0x1111_2222_3333_4444u64;
        for _ in 0..10 {
            assert_eq!(splitmix64(&mut a), splitmix64(&mut b));
        }
    }

    #[test]
    fn mss_option_parse() {
        // 20-byte header + NOP + MSS(4).
        let mut hdr = [0u8; 26];
        hdr[12] = (26 / 4) << 4;
        hdr[20] = 1;
        hdr[21] = 2;
        hdr[22] = 4;
        hdr[23] = 0x05;
        hdr[24] = 0xB4; // 1460
        assert_eq!(parse_mss_option(&hdr), Some(1460));
        // Malformed: MSS option with wrong LEN.
        let mut bad = hdr;
        bad[22] = 3;
        assert_eq!(parse_mss_option(&bad), None);
        // EOL before MSS.
        let mut eol = hdr;
        eol[20] = 0;
        assert_eq!(parse_mss_option(&eol), None);
    }

    #[test]
    fn backlog_slots_start_free() {
        let t = Tcp::new();
        for l in &t.listeners {
            assert!(!l.live);
            assert_eq!(t.backlog_len(0).unwrap_err(), TcpError::NoSuchListener);
        }
    }
}
