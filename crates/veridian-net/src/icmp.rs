//! ICMP echo: client side (bounded in-flight identifiers with reply
//! correlation) and server side (answer requests aimed at our address).
//!
//! The server leg cannot emit through `Iface::send_ip` re-entrantly
//! from inside `recv_frame`, so a completed echo-reply parks in a fixed
//! slab here and `Iface::poll` (which owns the outbound path) drains
//! it. No globals, no threads — the whole stack is single-owner.

use crate::iface::{Event, EventSink, FrameSink, Iface};
use crate::limits;
use crate::wire::{IcmpEcho, Ipv4Hdr, ICMP_ECHO_REPLY, ICMP_ECHO_REQUEST};

#[derive(Debug, Clone, Copy)]
struct EchoSlot {
    id: u16,
    sent_seq: u16,
    sent_at_ms: u64,
    live: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EchoReply {
    pub from: [u8; 4],
    pub id: u16,
    pub seq: u16,
    pub rtt_ms: u64,
    pub data_len: usize,
}

/// Parked echo-request answers (server leg) — drained by `poll`.
#[derive(Debug, Clone, Copy)]
struct PendingAnswer {
    to: [u8; 4],
    id: u16,
    seq: u16,
    data: [u8; 56],
    data_len: usize,
    live: bool,
}

pub struct IcmpTracker {
    slots: [EchoSlot; limits::ICMP_ECHO_SLOTS],
    replies: [EchoReply; limits::ICMP_ECHO_QUEUE],
    reply_head: usize,
    reply_count: usize,
    pending: [PendingAnswer; 4],
    pub requests_answered: u64,
    pub bogus_drops: u64,
}

impl IcmpTracker {
    pub const fn new() -> Self {
        Self {
            slots: [EchoSlot { id: 0, sent_seq: 0, sent_at_ms: 0, live: false }; limits::ICMP_ECHO_SLOTS],
            replies: [EchoReply { from: [0; 4], id: 0, seq: 0, rtt_ms: 0, data_len: 0 }; limits::ICMP_ECHO_QUEUE],
            reply_head: 0,
            reply_count: 0,
            pending: [PendingAnswer { to: [0; 4], id: 0, seq: 0, data: [0; 56], data_len: 0, live: false }; 4],
            requests_answered: 0,
            bogus_drops: 0,
        }
    }

    /// Send one echo request (client leg). One identifier in flight at
    /// a time per id; the tracker bounds concurrency by slot count.
    pub fn send_echo(
        &mut self,
        ifc: &mut Iface,
        now: u64,
        dst: [u8; 4],
        id: u16,
        seq: u16,
        data: &[u8],
        out: &mut FrameSink,
    ) -> Result<(), &'static str> {
        if self.slots.iter().any(|s| s.live && s.id == id) {
            return Err("id in flight");
        }
        let free = match self.slots.iter().position(|s| !s.live) {
            Some(i) => i,
            None => return Err("no echo slots"),
        };
        if data.len() > 56 {
            return Err("payload too large");
        }
        let mut payload = [0u8; limits::MTU];
        let n = IcmpEcho::emit(&mut payload, ICMP_ECHO_REQUEST, id, seq, data);
        match ifc.send_ip(now, dst, Ipv4Hdr::PROTO_ICMP, &payload[..n], out) {
            crate::iface::SendStatus::Sent | crate::iface::SendStatus::ArpPending => {
                self.slots[free] = EchoSlot { id, sent_seq: seq, sent_at_ms: now, live: true };
                Ok(())
            }
            _ => Err("send refused"),
        }
    }

    /// Take one parked reply (FIFO).
    pub fn take_reply(&mut self) -> Option<EchoReply> {
        if self.reply_count == 0 {
            return None;
        }
        let r = self.replies[self.reply_head];
        self.replies[self.reply_head] = EchoReply { from: [0; 4], id: 0, seq: 0, rtt_ms: 0, data_len: 0 };
        self.reply_head = (self.reply_head + 1) % limits::ICMP_ECHO_QUEUE;
        self.reply_count -= 1;
        Some(r)
    }

    /// Handle an ICMP message (the exact IPv4 payload slice).
    pub fn on_packet(
        &mut self,
        now: u64,
        from: [u8; 4],
        msg: &[u8],
        drop_ctr: &mut u64,
        ev: &mut EventSink,
    ) {
        let (typ, echo, data) = match IcmpEcho::parse(msg) {
            Ok(v) => v,
            Err(_) => {
                *drop_ctr += 1;
                return;
            }
        };
        match typ {
            ICMP_ECHO_REQUEST => {
                // Server leg: park the answer; poll() emits it.
                if let Some(p) = self.pending.iter_mut().find(|p| !p.live) {
                    p.to = from;
                    p.id = echo.id;
                    p.seq = echo.seq;
                    p.data = [0; 56];
                    let n = data.len().min(56);
                    p.data[..n].copy_from_slice(&data[..n]);
                    p.data_len = n;
                    p.live = true;
                    self.requests_answered += 1;
                } else {
                    self.bogus_drops += 1;
                }
            }
            ICMP_ECHO_REPLY => {
                // Client leg: correlate by id.
                let Some(slot) = self.slots.iter_mut().find(|s| s.live && s.id == echo.id) else {
                    self.bogus_drops += 1;
                    return;
                };
                let rtt = now.saturating_sub(slot.sent_at_ms);
                slot.live = false;
                if self.reply_count < limits::ICMP_ECHO_QUEUE {
                    let idx = (self.reply_head + self.reply_count) % limits::ICMP_ECHO_QUEUE;
                    self.replies[idx] = EchoReply {
                        from,
                        id: echo.id,
                        seq: echo.seq,
                        rtt_ms: rtt,
                        data_len: data.len(),
                    };
                    self.reply_count += 1;
                    ev.push(Event::IcmpEchoReply { from, id: echo.id, seq: echo.seq, data_len: data.len() });
                }
            }
            _ => {
                *drop_ctr += 1;
            }
        }
    }

    /// Drain pending echo answers (server leg) through the interface.
    pub fn poll(&mut self, now: u64, ifc: &mut Iface, out: &mut FrameSink) {
        for p in self.pending.iter_mut() {
            if !p.live {
                continue;
            }
            let mut payload = [0u8; limits::MTU];
            let n = IcmpEcho::emit(
                &mut payload,
                ICMP_ECHO_REPLY,
                p.id,
                p.seq,
                &p.data[..p.data_len],
            );
            let status = ifc.send_ip(now, p.to, Ipv4Hdr::PROTO_ICMP, &payload[..n], out);
            if matches!(status, crate::iface::SendStatus::Sent | crate::iface::SendStatus::ArpPending) {
                p.live = false;
            } else {
                // Refused egress: drop the answer (bounded memory wins);
                // do not spin on a dead destination.
                p.live = false;
            }
        }
        // Client-side slot expiry.
        for s in self.slots.iter_mut() {
            if s.live && now.saturating_sub(s.sent_at_ms) > limits::ICMP_ECHO_TTL_MS {
                s.live = false;
            }
        }
    }
}
