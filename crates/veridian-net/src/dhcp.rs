//! DHCPv4 client (RFC 2131 subset): bounded FSM with outbox emission.
//!
//! States: Init(discover) → Selecting(offer) → Requesting → Bound, and
//! the renewal legs Renewing (T1, unicast REQUEST) and Rebinding (T2,
//! broadcast REQUEST). A NAK or lease expiry returns to Init; the retry
//! budget is bounded per phase, after which the client reports Failed
//! and stays idle until restarted. Only the first valid OFFER is used
//! (no collection/contrast phase — documented profile choice).

use crate::iface::{Event, EventSink};
use crate::limits;

pub const DHCP_MAGIC: [u8; 4] = [99, 130, 83, 99];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DhcpState {
    Idle,
    Discovering,
    Selecting,
    Requesting,
    Bound,
    Renewing,
    Rebinding,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DhcpConfig {
    pub yiaddr: [u8; 4],
    pub netmask: [u8; 4],
    pub gateway: [u8; 4],
    pub dns: [u8; 4],
    pub server_id: [u8; 4],
    pub lease_s: u32,
    pub t1_s: u32,
    pub t2_s: u32,
}

/// One prepared client→server message.
pub struct DhcpOutbox {
    pub bytes: [u8; 576],
    pub len: usize,
}

#[derive(Debug, Clone, Copy)]
struct Lease {
    bound_at: u64,
    cfg: DhcpConfig,
}

pub struct DhcpClient {
    pub state: DhcpState,
    xid: u32,
    attempt: u32,
    next_retry_at: u64,
    outbox: Option<DhcpOutbox>,
    offered: Option<DhcpConfig>,
    lease: Option<Lease>,
    rng: u64,
    pub transactions: u64,
    pub naks: u64,
    pub malformed: u64,
}

fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl DhcpClient {
    pub const fn new() -> Self {
        Self {
            state: DhcpState::Idle,
            xid: 0,
            attempt: 0,
            next_retry_at: u64::MAX,
            outbox: None,
            offered: None,
            lease: None,
            rng: 0xC0FFEE,
            transactions: 0,
            naks: 0,
            malformed: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.state, DhcpState::Idle | DhcpState::Failed)
    }

    pub fn bound_config(&self) -> Option<DhcpConfig> {
        self.lease.map(|l| l.cfg)
    }

    /// Test seam.
    pub fn set_rng_seed(&mut self, seed: u64) {
        self.rng = seed;
    }

    fn next_xid(&mut self) -> u32 {
        splitmix64(&mut self.rng) as u32
    }

    /// Begin discovery.
    pub fn start(&mut self, now: u64) {
        self.state = DhcpState::Discovering;
        self.attempt = 0;
        self.offered = None;
        self.lease = None;
        self.xid = self.next_xid();
        self.next_retry_at = now;
    }

    pub fn take_outbox(&mut self) -> Option<DhcpOutbox> {
        self.outbox.take()
    }

    fn build_message(&mut self, mac: [u8; 6], msg_type: u8, requested_ip: Option<[u8; 4]>, server_id: Option<[u8; 4]>, ciaddr: [u8; 4]) {
        let mut m = DhcpOutbox { bytes: [0; 576], len: 0 };
        let b = &mut m.bytes;
        b[0] = 1; // BOOTREQUEST
        b[1] = 1; // htype ethernet
        b[2] = 6; // hlen
        b[3] = 0; // hops
        b[4..8].copy_from_slice(&self.xid.to_be_bytes());
        b[8..10].copy_from_slice(&0u16.to_be_bytes()); // secs
        b[10..12].copy_from_slice(&0x8000u16.to_be_bytes()); // broadcast flag
        b[12..16].copy_from_slice(&ciaddr);
        // yiaddr/siaddr/giaddr stay 0
        b[28..34].copy_from_slice(&mac);
        b[236..240].copy_from_slice(&DHCP_MAGIC);
        let mut off = 240;
        // 53: message type
        b[off] = 53;
        b[off + 1] = 1;
        b[off + 2] = msg_type;
        off += 3;
        // 61: client identifier (type 1 + mac)
        b[off] = 61;
        b[off + 1] = 7;
        b[off + 2] = 1;
        b[off + 3..off + 9].copy_from_slice(&mac);
        off += 9;
        // 55: parameter request list
        let params = [1u8, 3, 6, 51, 54, 58, 59]; // mask, router, dns, lease, sid, t1, t2
        b[off] = 55;
        b[off + 1] = params.len() as u8;
        b[off + 2..off + 2 + params.len()].copy_from_slice(&params);
        off += 2 + params.len();
        if let Some(ip) = requested_ip {
            b[off] = 50;
            b[off + 1] = 4;
            b[off + 2..off + 6].copy_from_slice(&ip);
            off += 6;
        }
        if let Some(sid) = server_id {
            b[off] = 54;
            b[off + 1] = 4;
            b[off + 2..off + 6].copy_from_slice(&sid);
            off += 6;
        }
        b[off] = 255; // END
        off += 1;
        m.len = off;
        self.outbox = Some(m);
        self.transactions += 1;
    }

    /// Feed a server→client datagram (UDP payload). Returns the bound
    /// configuration when an ACK completes REQUESTING.
    pub fn on_packet(
        &mut self,
        now: u64,
        _src: [u8; 4],
        payload: &[u8],
        ev: &mut EventSink,
    ) -> Option<DhcpConfig> {
        if payload.len() < 240 || payload.len() > 240 + limits::DHCP_OPTIONS_MAX {
            self.malformed += 1;
            return None;
        }
        if payload[0] != 2 || payload[1] != 1 || payload[2] != 6 {
            self.malformed += 1;
            return None;
        }
        let xid = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
        if xid != self.xid || !self.is_active() {
            return None; // foreign transaction — ignore silently
        }
        if payload[236..240] != DHCP_MAGIC {
            self.malformed += 1;
            return None;
        }
        let mut msg_type = 0u8;
        let mut netmask = None;
        let mut router = None;
        let mut dns = None;
        let mut lease_s = 0u32;
        let mut t1_s = 0u32;
        let mut t2_s = 0u32;
        let mut server_id = None;
        let yiaddr = [payload[16], payload[17], payload[18], payload[19]];

        let mut i = 240;
        while i < payload.len() {
            let kind = payload[i];
            if kind == 0 {
                break; // pad — but treat as end for strictness
            }
            if kind == 255 {
                break;
            }
            if i + 1 >= payload.len() {
                self.malformed += 1;
                return None;
            }
            let olen = payload[i + 1] as usize;
            if i + 2 + olen > payload.len() {
                self.malformed += 1;
                return None;
            }
            let val = &payload[i + 2..i + 2 + olen];
            match (kind, olen) {
                (53, 1) => msg_type = val[0],
                (1, 4) => netmask = Some([val[0], val[1], val[2], val[3]]),
                (3, 4) => router = Some([val[0], val[1], val[2], val[3]]),
                (6, 4) => dns = Some([val[0], val[1], val[2], val[3]]),
                (51, 4) => lease_s = u32::from_be_bytes([val[0], val[1], val[2], val[3]]),
                (58, 4) => t1_s = u32::from_be_bytes([val[0], val[1], val[2], val[3]]),
                (59, 4) => t2_s = u32::from_be_bytes([val[0], val[1], val[2], val[3]]),
                (54, 4) => server_id = Some([val[0], val[1], val[2], val[3]]),
                _ => {}
            }
            i += 2 + olen;
        }

        match (msg_type, self.state) {
            (2, DhcpState::Discovering) => {
                // OFFER — first valid one wins (documented profile).
                if crate::wire::ipv4_is_unspecified(yiaddr) || server_id.is_none() {
                    self.malformed += 1;
                    return None;
                }
                let cfg = DhcpConfig {
                    yiaddr,
                    netmask: netmask.unwrap_or([255, 255, 255, 0]),
                    gateway: router.unwrap_or([0, 0, 0, 0]),
                    dns: dns.unwrap_or([0, 0, 0, 0]),
                    server_id: server_id.unwrap_or([0, 0, 0, 0]),
                    lease_s: lease_s.max(60),
                    t1_s: t1_s.max(lease_s / 2),
                    t2_s: t2_s.max(lease_s * 7 / 8),
                };
                self.offered = Some(cfg);
                self.state = DhcpState::Requesting;
                self.attempt = 0;
                self.next_retry_at = now;
                None
            }
            (5, DhcpState::Requesting | DhcpState::Renewing | DhcpState::Rebinding) => {
                // ACK — binding confirmed.
                let Some(offered) = self.offered else {
                    return None;
                };
                if crate::wire::ipv4_is_unspecified(yiaddr) && self.state == DhcpState::Requesting {
                    self.malformed += 1;
                    return None;
                }
                let cfg = DhcpConfig {
                    yiaddr: if crate::wire::ipv4_is_unspecified(yiaddr) { offered.yiaddr } else { yiaddr },
                    ..offered
                };
                self.lease = Some(Lease { bound_at: now, cfg });
                self.state = DhcpState::Bound;
                ev.push(Event::DhcpBound);
                Some(cfg)
            }
            (6, _) => {
                // NAK: back to discovery with a fresh xid.
                self.naks += 1;
                self.start(now);
                None
            }
            _ => None,
        }
    }

    /// Timer pass (retransmits and lease legs).
    pub fn poll(&mut self, now: u64, mac: [u8; 6], ev: &mut EventSink) {
        // Lease timers while Bound.
        if let Some(l) = self.lease {
            let t1 = l.bound_at + u64::from(l.cfg.t1_s) * 1000;
            let t2 = l.bound_at + u64::from(l.cfg.t2_s) * 1000;
            let expiry = l.bound_at + u64::from(l.cfg.lease_s) * 1000;
            if self.state == DhcpState::Bound && now >= t1 {
                self.state = DhcpState::Renewing;
                self.attempt = 0;
                self.next_retry_at = now;
                ev.push(Event::DhcpRenewing);
            } else if self.state == DhcpState::Renewing && now >= t2 {
                self.state = DhcpState::Rebinding;
                self.attempt = 0;
                self.next_retry_at = now;
            } else if matches!(self.state, DhcpState::Renewing | DhcpState::Rebinding) && now >= expiry {
                self.start(now); // lease lost — rediscover
                ev.push(Event::DhcpFailed);
            }
        }
        if self.next_retry_at == u64::MAX || now < self.next_retry_at {
            return;
        }
        match self.state {
            DhcpState::Discovering => {
                if self.attempt >= limits::DHCP_RETRIES {
                    self.state = DhcpState::Failed;
                    self.next_retry_at = u64::MAX;
                    ev.push(Event::DhcpFailed);
                    return;
                }
                self.attempt += 1;
                self.next_retry_at = now + limits::DHCP_RETRY_MS;
                self.build_message(mac, 1, None, None, [0, 0, 0, 0]);
            }
            DhcpState::Requesting => {
                if self.attempt >= limits::DHCP_RETRIES {
                    // No ACK: fall back to discovery.
                    self.start(now);
                    return;
                }
                self.attempt += 1;
                self.next_retry_at = now + limits::DHCP_RETRY_MS;
                let offered = self.offered;
                self.build_message(mac, 3, offered.map(|c| c.yiaddr), offered.map(|c| c.server_id), [0, 0, 0, 0]);
            }
            DhcpState::Renewing => {
                if self.attempt >= limits::DHCP_RETRIES {
                    self.state = DhcpState::Rebinding; // wait for T2
                    return;
                }
                self.attempt += 1;
                self.next_retry_at = now + limits::DHCP_RETRY_MS;
                let cfg = self.lease.map(|l| l.cfg);
                self.build_message(mac, 3, cfg.map(|c| c.yiaddr), cfg.map(|c| c.server_id), cfg.map(|c| c.yiaddr).unwrap_or([0, 0, 0, 0]));
            }
            DhcpState::Rebinding => {
                if self.attempt >= limits::DHCP_RETRIES {
                    return; // lease-expiry leg above takes over
                }
                self.attempt += 1;
                self.next_retry_at = now + limits::DHCP_RETRY_MS;
                let cfg = self.lease.map(|l| l.cfg);
                self.build_message(mac, 3, cfg.map(|c| c.yiaddr), None, cfg.map(|c| c.yiaddr).unwrap_or([0, 0, 0, 0]));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(xid: u32, yiaddr: [u8; 4], sid: [u8; 4]) -> Vec<u8> {
        let mut p = vec![0u8; 240];
        p[0] = 2;
        p[1] = 1;
        p[2] = 6;
        p[4..8].copy_from_slice(&xid.to_be_bytes());
        p[16..20].copy_from_slice(&yiaddr);
        p[236..240].copy_from_slice(&DHCP_MAGIC);
        let mut opts = vec![53, 1, 2, 1, 4, 255, 255, 255, 0, 3, 4, 10, 1, 2, 1, 6, 4, 10, 1, 2, 53, 51, 4, 0, 0, 1, 44, 54, 4];
        opts.extend_from_slice(&sid);
        opts.push(255);
        p.extend_from_slice(&opts);
        p
    }

    fn ack(xid: u32, yiaddr: [u8; 4]) -> Vec<u8> {
        let mut p = offer(xid, yiaddr, [10, 1, 2, 1]);
        // flip message type to ACK (5)
        let n = p.len();
        p[n - 1 - 10] = 5;
        p
    }

    #[test]
    fn discover_offer_request_ack_flow() {
        let mut c = DhcpClient::new();
        c.set_rng_seed(42);
        let mut ev = EventSink::new();
        c.start(0);
        c.poll(0, [0x52, 0x54, 0, 0, 0, 1], &mut ev);
        let msg = c.take_outbox().expect("DISCOVER queued");
        assert_eq!(msg.bytes[240], 53);
        assert_eq!(msg.bytes[242], 1);
        let xid = u32::from_be_bytes([msg.bytes[4], msg.bytes[5], msg.bytes[6], msg.bytes[7]]);
        // Foreign xid ignored.
        assert!(c.on_packet(0, [10, 1, 2, 1], &offer(xid.wrapping_add(1), [10, 1, 2, 77], [10, 1, 2, 1]), &mut ev).is_none());
        // Real OFFER accepted → REQUESTING.
        assert!(c.on_packet(0, [10, 1, 2, 1], &offer(xid, [10, 1, 2, 77], [10, 1, 2, 1]), &mut ev).is_none());
        assert_eq!(c.state, DhcpState::Requesting);
        c.poll(0, [0x52, 0x54, 0, 0, 0, 1], &mut ev);
        let req = c.take_outbox().expect("REQUEST queued");
        assert_eq!(req.bytes[242], 3);
        // ACK binds.
        let cfg = c.on_packet(5, [10, 1, 2, 1], &ack(xid, [10, 1, 2, 77]), &mut ev).expect("config");
        assert_eq!(cfg.yiaddr, [10, 1, 2, 77]);
        assert_eq!(cfg.netmask, [255, 255, 255, 0]);
        assert_eq!(cfg.gateway, [10, 1, 2, 1]);
        assert_eq!(c.state, DhcpState::Bound);
    }

    #[test]
    fn malformed_and_nak() {
        let mut c = DhcpClient::new();
        let mut ev = EventSink::new();
        c.start(0);
        c.poll(0, [0x52, 0x54, 0, 0, 0, 1], &mut ev);
        let msg = c.take_outbox().unwrap();
        let xid = u32::from_be_bytes([msg.bytes[4], msg.bytes[5], msg.bytes[6], msg.bytes[7]]);
        // Bad magic.
        let mut bad = offer(xid, [10, 1, 2, 9], [10, 1, 2, 1]);
        bad[236] = 0;
        assert!(c.on_packet(0, [10, 1, 2, 1], &bad, &mut ev).is_none());
        assert!(c.malformed >= 1);
        // OFFER then NAK returns to discovery with a fresh xid.
        assert!(c.on_packet(0, [10, 1, 2, 1], &offer(xid, [10, 1, 2, 9], [10, 1, 2, 1]), &mut ev).is_none());
        let mut nak = offer(xid, [10, 1, 2, 9], [10, 1, 2, 1]);
        let n = nak.len();
        nak[n - 1 - 10] = 6; // NAK
        assert!(c.on_packet(0, [10, 1, 2, 1], &nak, &mut ev).is_none());
        assert_eq!(c.state, DhcpState::Discovering);
        assert_eq!(c.naks, 1);
    }

    #[test]
    fn bounded_retry_budget_fails() {
        let mut c = DhcpClient::new();
        let mut ev = EventSink::new();
        c.start(0);
        let mut t = 0;
        for _ in 0..(limits::DHCP_RETRIES + 2) {
            c.poll(t, [0x52, 0x54, 0, 0, 0, 1], &mut ev);
            let _ = c.take_outbox();
            t += limits::DHCP_RETRY_MS;
        }
        assert_eq!(c.state, DhcpState::Failed);
        assert!(ev.iter().any(|e| matches!(e, Event::DhcpFailed)));
    }
}
