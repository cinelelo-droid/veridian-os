//! Bounded ARP engine (RFC 826 subset): resolve IPv4 → Ethernet on one
//! interface, with a fixed neighbour table, fixed pending set, retry
//! timers, entry expiry and a documented drop policy (drop-newest on
//! park-queue overflow; refuse-resolution on pending-set overflow).

use crate::limits;
use crate::wire::{ArpPkt, EthHdr, ARP_OP_REPLY, ARP_OP_REQUEST, ETHERTYPE_ARP};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpError {
    TableFull,
    PendingFull,
    NoEntry,
}

/// What the caller must do after feeding a packet in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpAction {
    None,
    /// Answer a request aimed at our address.
    Reply { tha: [u8; 6], tpa: [u8; 4] },
    /// A pending resolution completed; drain parked frames now.
    Resolved { ip: [u8; 4], mac: [u8; 6] },
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    ip: [u8; 4],
    mac: [u8; 6],
    /// Expiry instant; 0 = free slot.
    expires_at: u64,
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    ip: [u8; 4],
    /// Frames parked while resolving (drop-newest when full).
    parked: [[u8; limits::ETH_FRAME_MAX]; limits::ARP_QUEUE_PER_PENDING],
    parked_len: [usize; limits::ARP_QUEUE_PER_PENDING],
    attempts: u32,
    next_retry_ms: u64,
}

impl Pending {
    const fn new() -> Self {
        Self {
            ip: [0; 4],
            parked: [[0; limits::ETH_FRAME_MAX]; limits::ARP_QUEUE_PER_PENDING],
            parked_len: [0; limits::ARP_QUEUE_PER_PENDING],
            attempts: 0,
            next_retry_ms: 0,
        }
    }
}

/// Fixed-size ARP state for one interface.
pub struct Arp {
    entries: [Entry; limits::ARP_TABLE_MAX],
    pending: [Pending; limits::ARP_PENDING_MAX],
    /// Monotonic counters for diagnostics and quotas.
    pub replies_seen: u64,
    pub requests_seen: u64,
    pub dropped_no_slot: u64,
}

impl Arp {
    pub const fn new() -> Self {
        Self {
            entries: [Entry { ip: [0; 4], mac: [0; 6], expires_at: 0 }; limits::ARP_TABLE_MAX],
            pending: [Pending::new(); limits::ARP_PENDING_MAX],
            replies_seen: 0,
            requests_seen: 0,
            dropped_no_slot: 0,
        }
    }

    /// Look up a live (unexpired) entry.
    pub fn lookup(&self, ip: [u8; 4], now: u64) -> Option<[u8; 6]> {
        for e in &self.entries {
            if e.expires_at != 0 && e.ip == ip && now < e.expires_at {
                return Some(e.mac);
            }
        }
        None
    }

    /// Live-entry snapshot (diagnostics).
    pub fn for_each_live(&self, now: u64, mut f: impl FnMut([u8; 4], [u8; 6])) {
        for e in &self.entries {
            if e.expires_at != 0 && now < e.expires_at {
                f(e.ip, e.mac);
            }
        }
    }

    fn insert_or_refresh(&mut self, ip: [u8; 4], mac: [u8; 6], now: u64) -> bool {
        let mut free: Option<usize> = None;
        let mut oldest: (usize, u64) = (0, u64::MAX);
        for (i, e) in self.entries.iter_mut().enumerate() {
            if e.expires_at == 0 {
                if free.is_none() {
                    free = Some(i);
                }
                continue;
            }
            if e.ip == ip {
                e.mac = mac;
                e.expires_at = now + limits::ARP_ENTRY_TTL_MS;
                return true;
            }
            if e.expires_at < oldest.1 {
                oldest = (i, e.expires_at);
            }
        }
        let slot = free.or(if oldest.1 != u64::MAX { Some(oldest.0) } else { None });
        match slot {
            Some(i) => {
                self.entries[i] = Entry {
                    ip,
                    mac,
                    expires_at: now + limits::ARP_ENTRY_TTL_MS,
                };
                true
            }
            None => false,
        }
    }

    /// Force-remove entries for `ip` (conflict handling).
    pub fn invalidate(&mut self, ip: [u8; 4]) {
        for e in self.entries.iter_mut() {
            if e.expires_at != 0 && e.ip == ip {
                e.expires_at = 0;
            }
        }
    }

    /// Feed a parsed ARP packet.
    pub fn on_packet(
        &mut self,
        pkt: &ArpPkt,
        our_ip: [u8; 4],
        our_mac: [u8; 6],
        now: u64,
    ) -> ArpAction {
        match pkt.op {
            ARP_OP_REPLY => {
                self.replies_seen += 1;
                // Trust model: a reply resolves only a pending or
                // already-known sender IP — an unsolicited reply cannot
                // plant a new entry (anti-poisoning posture).
                let wanted = self.pending.iter().any(|p| p.attempts > 0 && p.ip == pkt.spa);
                let known = self.entries.iter().any(|e| e.expires_at != 0 && e.ip == pkt.spa);
                if !wanted && !known {
                    return ArpAction::None;
                }
                // Sanity: broadcast/multicast MACs are never legitimate
                // Ethernet unicast answers.
                if pkt.sha == [0xFF; 6] || pkt.sha[0] & 1 == 1 {
                    return ArpAction::None;
                }
                self.insert_or_refresh(pkt.spa, pkt.sha, now);
                if wanted {
                    ArpAction::Resolved {
                        ip: pkt.spa,
                        mac: pkt.sha,
                    }
                } else {
                    ArpAction::None
                }
            }
            ARP_OP_REQUEST => {
                self.requests_seen += 1;
                if pkt.tpa == our_ip && !crate::wire::ipv4_is_unspecified(our_ip) {
                    ArpAction::Reply { tha: pkt.sha, tpa: pkt.tpa }
                } else {
                    ArpAction::None
                }
            }
            _ => ArpAction::None,
        }
    }

    /// Park a frame pending resolution; queues a request when needed.
    /// Returns whether the frame was parked (caller drops it otherwise).
    pub fn park_or_request(
        &mut self,
        ip: [u8; 4],
        frame: &[u8],
        now: u64,
        out: &mut crate::iface::FrameSink,
    ) -> bool {
        for p in self.pending.iter_mut() {
            if p.attempts > 0 && p.ip == ip {
                for i in 0..limits::ARP_QUEUE_PER_PENDING {
                    if p.parked_len[i] == 0 {
                        p.parked[i][..frame.len()].copy_from_slice(frame);
                        p.parked_len[i] = frame.len();
                        return true;
                    }
                }
                self.dropped_no_slot += 1;
                return false;
            }
        }
        let slot = match self.pending.iter().position(|p| p.attempts == 0) {
            Some(s) => s,
            None => {
                self.dropped_no_slot += 1;
                return false;
            }
        };
        let p = &mut self.pending[slot];
        p.ip = ip;
        p.attempts = 1;
        p.next_retry_ms = now + limits::ARP_RETRY_MS;
        p.parked_len = [0; limits::ARP_QUEUE_PER_PENDING];
        p.parked[0][..frame.len()].copy_from_slice(frame);
        p.parked_len[0] = frame.len();
        out.arp_request(ip);
        true
    }

    /// Timer pass: retries and timeouts (requests re-emitted directly).
    pub fn poll(&mut self, now: u64, our_mac: [u8; 6], our_ip: [u8; 4], ev: &mut crate::iface::EventSink, out: &mut crate::iface::FrameSink) {
        for p in self.pending.iter_mut() {
            if p.attempts == 0 {
                continue;
            }
            if now >= p.next_retry_ms {
                if p.attempts >= limits::ARP_RETRIES {
                    let ip = p.ip;
                    p.attempts = 0;
                    p.parked_len = [0; limits::ARP_QUEUE_PER_PENDING];
                    ev.arp_failed(ip);
                } else {
                    p.attempts += 1;
                    p.next_retry_ms = now + limits::ARP_RETRY_MS;
                    out.arp_request_with(p.ip, our_mac, our_ip);
                }
            }
        }
    }

    /// Drain parked frames for `ip` (after resolution) in FIFO order,
    /// patching the resolved destination MAC into each frame.
    pub fn drain_parked(&mut self, ip: [u8; 4], dst_mac: [u8; 6], out: &mut crate::iface::FrameSink) {
        for p in self.pending.iter_mut() {
            if p.attempts > 0 && p.ip == ip {
                for i in 0..limits::ARP_QUEUE_PER_PENDING {
                    if p.parked_len[i] > 0 {
                        let len = p.parked_len[i];
                        let mut frame = [0u8; limits::ETH_FRAME_MAX];
                        frame.copy_from_slice(&p.parked[i]);
                        frame[0..6].copy_from_slice(&dst_mac);
                        out.raw(&frame[..len]);
                        p.parked_len[i] = 0;
                    }
                }
                p.attempts = 0;
            }
        }
    }

    /// Age out expired entries.
    pub fn expire(&mut self, now: u64) {
        for e in self.entries.iter_mut() {
            if e.expires_at != 0 && now >= e.expires_at {
                e.expires_at = 0;
            }
        }
    }

    /// Build an ARP request frame for `ip`.
    pub fn build_request(our_mac: [u8; 6], our_ip: [u8; 4], ip: [u8; 4], out: &mut [u8]) -> usize {
        let pkt = ArpPkt {
            op: ARP_OP_REQUEST,
            sha: our_mac,
            spa: our_ip,
            tha: [0; 6],
            tpa: ip,
        };
        let hdr = EthHdr {
            dst: [0xFF; 6],
            src: our_mac,
            ethertype: ETHERTYPE_ARP,
        };
        let n = hdr.emit(out);
        n + pkt.emit(&mut out[n..])
    }

    /// Build an ARP reply frame.
    pub fn build_reply(our_mac: [u8; 6], our_ip: [u8; 4], tha: [u8; 6], tpa: [u8; 4], out: &mut [u8]) -> usize {
        let pkt = ArpPkt {
            op: ARP_OP_REPLY,
            sha: our_mac,
            spa: our_ip,
            tha,
            tpa,
        };
        let hdr = EthHdr {
            dst: tha,
            src: our_mac,
            ethertype: ETHERTYPE_ARP,
        };
        let n = hdr.emit(out);
        n + pkt.emit(&mut out[n..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iface::{EventSink, FrameSink};

    const OUR_MAC: [u8; 6] = [0x52, 0x54, 0, 0, 0, 1];
    const OUR_IP: [u8; 4] = [10, 1, 2, 5];

    #[test]
    fn request_then_reply_resolves_and_unparks() {
        let mut arp = Arp::new();
        let mut fs = FrameSink::new();
        let frame = [7u8; 60];
        assert!(arp.park_or_request([10, 1, 2, 9], &frame, 0, &mut fs));
        assert_eq!(fs.len(), 1);
        let mac = [0x52, 0x54, 0, 0, 0, 9];
        let reply = ArpPkt {
            op: ARP_OP_REPLY,
            sha: mac,
            spa: [10, 1, 2, 9],
            tha: OUR_MAC,
            tpa: OUR_IP,
        };
        match arp.on_packet(&reply, OUR_IP, OUR_MAC, 10) {
            ArpAction::Resolved { ip, mac: m } => {
                assert_eq!(ip, [10, 1, 2, 9]);
                assert_eq!(m, mac);
            }
            other => panic!("expected Resolved, got {:?}", other),
        }
        assert_eq!(arp.lookup([10, 1, 2, 9], 10), Some(mac));
        let mut fs2 = FrameSink::new();
        arp.drain_parked([10, 1, 2, 9], mac, &mut fs2);
        assert_eq!(fs2.len(), 1);
        assert_eq!(&fs2.frame(0)[0..6], &mac);
        assert_eq!(fs2.frame(0)[59], 7);
    }

    #[test]
    fn unsolicited_reply_does_not_poison() {
        let mut arp = Arp::new();
        let stray = ArpPkt {
            op: ARP_OP_REPLY,
            sha: [1, 2, 3, 4, 5, 6],
            spa: [10, 9, 9, 9],
            tha: [0; 6],
            tpa: OUR_IP,
        };
        assert_eq!(arp.on_packet(&stray, OUR_IP, OUR_MAC, 0), ArpAction::None);
        assert_eq!(arp.lookup([10, 9, 9, 9], 0), None);
    }

    #[test]
    fn multicast_mac_reply_refused() {
        let mut arp = Arp::new();
        let mut fs = FrameSink::new();
        let frame = [1u8; 60];
        assert!(arp.park_or_request([10, 1, 2, 9], &frame, 0, &mut fs));
        let reply = ArpPkt {
            op: ARP_OP_REPLY,
            sha: [0x01, 2, 3, 4, 5, 6], // multicast bit set
            spa: [10, 1, 2, 9],
            tha: OUR_MAC,
            tpa: OUR_IP,
        };
        assert_eq!(arp.on_packet(&reply, OUR_IP, OUR_MAC, 10), ArpAction::None);
        assert_eq!(arp.lookup([10, 1, 2, 9], 10), None);
    }

    #[test]
    fn retry_then_fail_emits_event() {
        let mut arp = Arp::new();
        let mut fs = FrameSink::new();
        let mut es = EventSink::new();
        let frame = [9u8; 64];
        assert!(arp.park_or_request([10, 1, 2, 77], &frame, 0, &mut fs));
        let mut t = 0u64;
        for _ in 0..(limits::ARP_RETRIES + 2) {
            t += limits::ARP_RETRY_MS;
            arp.poll(t, [0x52, 0x54, 0, 0, 0, 1], [10, 1, 2, 5], &mut es, &mut fs);
        }
        assert!(es
            .iter()
            .any(|e| matches!(e, crate::iface::Event::ArpFailed(ip) if *ip == [10, 1, 2, 77])));
    }

    #[test]
    fn request_for_us_gets_reply_action() {
        let mut arp = Arp::new();
        let req = ArpPkt {
            op: ARP_OP_REQUEST,
            sha: [0x52, 0x54, 0, 0, 0, 9],
            spa: [10, 1, 2, 9],
            tha: [0; 6],
            tpa: OUR_IP,
        };
        match arp.on_packet(&req, OUR_IP, OUR_MAC, 0) {
            ArpAction::Reply { tha, tpa } => {
                assert_eq!(tha, [0x52, 0x54, 0, 0, 0, 9]);
                assert_eq!(tpa, OUR_IP);
            }
            other => panic!("expected Reply, got {:?}", other),
        }
    }

    #[test]
    fn entry_expiry_sweep() {
        let mut arp = Arp::new();
        let mut fs = FrameSink::new();
        let frame = [3u8; 60];
        assert!(arp.park_or_request([10, 1, 2, 9], &frame, 0, &mut fs));
        let reply = ArpPkt {
            op: ARP_OP_REPLY,
            sha: [0x52, 0x54, 0, 0, 0, 9],
            spa: [10, 1, 2, 9],
            tha: OUR_MAC,
            tpa: OUR_IP,
        };
        let _ = arp.on_packet(&reply, OUR_IP, OUR_MAC, 0);
        assert!(arp.lookup([10, 1, 2, 9], 0).is_some());
        arp.expire(limits::ARP_ENTRY_TTL_MS + 1);
        assert!(arp.lookup([10, 1, 2, 9], limits::ARP_ENTRY_TTL_MS + 1).is_none());
    }
}
