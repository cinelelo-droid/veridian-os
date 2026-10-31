//! DNS client (RFC 1035 subset): A-record queries over UDP, one
//! in-flight query, bounded messages (≤512 bytes), no EDNS, no TCP
//! fallback (documented limitations). Replies are validated by
//! transaction id AND question echo; name decompression carries an
//! explicit pointer-hop budget.

use crate::iface::{Event, EventSink};
use crate::limits;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsState {
    Idle,
    InFlight,
    Answered,
    Failed,
}

pub struct DnsQuery {
    pub server: [u8; 4],
    pub local_port: u16,
    pub bytes: [u8; limits::DNS_MSG_MAX],
    pub len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DnsAnswer {
    pub id: u16,
    pub addr: [u8; 4],
    pub ttl: u32,
}

pub struct Resolver {
    pub state: DnsState,
    id: u16,
    rng: u64,
    qname_wire: [u8; limits::DNS_NAME_MAX],
    qname_len: usize,
    local_port: u16,
    server: [u8; 4],
    attempt: u32,
    next_retry_at: u64,
    outbox: Option<DnsQuery>,
    answers: [Option<DnsAnswer>; limits::DNS_ANSWERS_MAX],
    pub malformed: u64,
}

fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Resolver {
    pub const fn new() -> Self {
        Self {
            state: DnsState::Idle,
            id: 0,
            rng: 0xD15E_A5E,
            qname_wire: [0; limits::DNS_NAME_MAX],
            qname_len: 0,
            local_port: 0,
            server: [0; 4],
            attempt: 0,
            next_retry_at: u64::MAX,
            outbox: None,
            answers: [None; limits::DNS_ANSWERS_MAX],
            malformed: 0,
        }
    }

    pub fn set_rng_seed(&mut self, seed: u64) {
        self.rng = seed;
    }

    /// Whether an incoming datagram belongs to the resolver.
    pub fn owns_socket(&self, from: ([u8; 4], u16), dst_port: u16) -> bool {
        self.state == DnsState::InFlight && dst_port == self.local_port && from.1 == 53 && from.0 == self.server
    }

    pub fn take_outbox(&mut self) -> Option<DnsQuery> {
        self.outbox.take()
    }

    pub fn take_answer(&mut self, i: usize) -> Option<DnsAnswer> {
        self.answers.get_mut(i)?.take()
    }

    /// Encode a dotted name into wire labels; total bounded by 255.
    fn encode_qname(&mut self, name: &[u8]) -> Result<(), &'static str> {
        if name.is_empty() || name.len() > limits::DNS_NAME_MAX {
            return Err("name length");
        }
        let mut out = [0u8; limits::DNS_NAME_MAX];
        let mut o = 0;
        let mut label_start = 0usize;
        for (i, &c) in name.iter().enumerate() {
            if c == b'.' {
                let l = i - label_start;
                if l == 0 || l > 63 {
                    return Err("label length");
                }
                out[o] = l as u8;
                o += 1;
                out[o..o + l].copy_from_slice(&name[label_start..i]);
                o += l;
                label_start = i + 1;
            } else if c == 0 || c > 127 {
                return Err("label charset");
            }
        }
        let tail = name.len() - label_start;
        if tail > 63 {
            return Err("label length");
        }
        if tail > 0 {
            out[o] = tail as u8;
            o += 1;
            out[o..o + tail].copy_from_slice(&name[label_start..]);
            o += tail;
        }
        out[o] = 0;
        o += 1;
        if o > limits::DNS_NAME_MAX {
            return Err("name length");
        }
        self.qname_wire = out;
        self.qname_len = o;
        Ok(())
    }

    /// Start one query (A record for `name`).
    pub fn query(
        &mut self,
        now: u64,
        name: &[u8],
        server: [u8; 4],
        local_port: u16,
    ) -> Result<u16, &'static str> {
        if self.state == DnsState::InFlight {
            return Err("busy");
        }
        self.encode_qname(name)?;
        self.id = (splitmix64(&mut self.rng) as u16) ^ (now as u16);
        self.server = server;
        self.local_port = local_port;
        self.state = DnsState::InFlight;
        self.attempt = 0;
        self.answers = [None; limits::DNS_ANSWERS_MAX];
        self.next_retry_at = now;
        Ok(self.id)
    }

    fn build_query(&mut self) {
        let mut q = DnsQuery { server: self.server, local_port: self.local_port, bytes: [0; limits::DNS_MSG_MAX], len: 0 };
        let b = &mut q.bytes;
        b[0..2].copy_from_slice(&self.id.to_be_bytes());
        b[2] = 0x01; // RD
        b[3] = 0x00;
        b[4..6].copy_from_slice(&1u16.to_be_bytes()); // QDCOUNT
        b[6..8].copy_from_slice(&0u16.to_be_bytes());
        b[8..10].copy_from_slice(&0u16.to_be_bytes());
        b[10..12].copy_from_slice(&0u16.to_be_bytes());
        let ql = self.qname_len;
        b[12..12 + ql].copy_from_slice(&self.qname_wire[..ql]);
        let mut off = 12 + ql;
        b[off..off + 2].copy_from_slice(&1u16.to_be_bytes()); // A
        off += 2;
        b[off..off + 2].copy_from_slice(&1u16.to_be_bytes()); // IN
        off += 2;
        q.len = off;
        self.outbox = Some(q);
    }

    /// Handle a reply datagram (UDP payload).
    pub fn on_packet(&mut self, now: u64, payload: &[u8], ev: &mut EventSink) {
        let _ = now;
        if self.state != DnsState::InFlight || payload.is_empty() || payload.len() > limits::DNS_MSG_MAX {
            self.malformed += 1;
            return;
        }
        if payload.len() < 12 {
            self.malformed += 1;
            return;
        }
        let id = u16::from_be_bytes([payload[0], payload[1]]);
        if id != self.id {
            return; // foreign id — ignore
        }
        let qr = payload[2] & 0x80 != 0;
        let rcode = payload[3] & 0x0F;
        if !qr {
            self.malformed += 1;
            return;
        }
        if rcode != 0 {
            self.state = DnsState::Failed;
            self.next_retry_at = u64::MAX;
            ev.push(Event::DnsFailed { id });
            return;
        }
        let qd = u16::from_be_bytes([payload[4], payload[5]]);
        let an = u16::from_be_bytes([payload[6], payload[7]]) as usize;
        // Question echo must match our qname verbatim (no compression
        // pointers in the question of a sane reply; we require the
        // literal echo — a documented strictness).
        let ql = self.qname_len;
        if qd != 1 || 12 + ql + 4 > payload.len() {
            self.malformed += 1;
            return;
        }
        if payload[12..12 + ql] != self.qname_wire[..ql] {
            self.malformed += 1;
            return;
        }
        if payload[12 + ql..12 + ql + 4] != [0, 1, 0, 1] {
            self.malformed += 1;
            return;
        }
        let mut off = 12 + ql + 4;
        let mut found = 0usize;
        for _ in 0..an {
            // Owner name: skip with compression budget.
            match skip_name(payload, &mut off) {
                Ok(()) => {}
                Err(()) => {
                    self.malformed += 1;
                    return;
                }
            }
            if off + 10 > payload.len() {
                self.malformed += 1;
                return;
            }
            let rtype = u16::from_be_bytes([payload[off], payload[off + 1]]);
            let rclass = u16::from_be_bytes([payload[off + 2], payload[off + 3]]);
            let ttl = u32::from_be_bytes([payload[off + 4], payload[off + 5], payload[off + 6], payload[off + 7]]);
            let rdlen = u16::from_be_bytes([payload[off + 8], payload[off + 9]]) as usize;
            off += 10;
            if off + rdlen > payload.len() {
                self.malformed += 1;
                return;
            }
            if rtype == 1 && rclass == 1 && rdlen == 4 && found < limits::DNS_ANSWERS_MAX {
                self.answers[found] = Some(DnsAnswer {
                    id,
                    addr: [payload[off], payload[off + 1], payload[off + 2], payload[off + 3]],
                    ttl,
                });
                found += 1;
            }
            off += rdlen;
        }
        if found == 0 {
            self.state = DnsState::Failed;
            ev.push(Event::DnsFailed { id });
            return;
        }
        self.state = DnsState::Answered;
        self.next_retry_at = u64::MAX;
        ev.push(Event::DnsAnswered { id, answers: found as u8 });
    }

    /// Timer pass: emit / re-emit the query, fail after the budget.
    pub fn poll(&mut self, now: u64, ev: &mut EventSink) {
        if self.state != DnsState::InFlight || self.next_retry_at == u64::MAX || now < self.next_retry_at {
            return;
        }
        if self.attempt > limits::DNS_RETRIES {
            self.state = DnsState::Failed;
            self.next_retry_at = u64::MAX;
            ev.push(Event::DnsFailed { id: self.id });
            return;
        }
        self.attempt += 1;
        self.next_retry_at = now + limits::DNS_RETRY_MS;
        self.build_query();
    }
}

/// Skip a possibly-compressed name starting at `*off`; returns Err(())
/// on malformed pointers/overruns. Budget: DNS_POINTER_HOPS.
fn skip_name(msg: &[u8], off: &mut usize) -> Result<(), ()> {
    let mut hops = 0usize;
    let mut i = *off;
    let mut followed = false;
    let mut return_to: Option<usize> = None;
    loop {
        if i >= msg.len() {
            return Err(());
        }
        let l = msg[i];
        if l == 0 {
            i += 1;
            break;
        }
        if l & 0xC0 == 0xC0 {
            if i + 1 >= msg.len() {
                return Err(());
            }
            hops += 1;
            if hops > limits::DNS_POINTER_HOPS {
                return Err(());
            }
            let ptr = (((l & 0x3F) as usize) << 8) | msg[i + 1] as usize;
            if ptr >= msg.len() || ptr == 0 && !followed && ptr >= *off {
                // A pointer to itself or beyond the buffer is malformed.
                return Err(());
            }
            if !followed {
                return_to = Some(i + 2);
                followed = true;
            }
            i = ptr;
            continue;
        }
        if l > 63 {
            return Err(());
        }
        i += 1 + l as usize;
        if i > msg.len() {
            return Err(());
        }
    }
    *off = match return_to {
        Some(r) => r,
        None => i,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(id: u16, qname: &[u8], answers: &[[u8; 4]]) -> Vec<u8> {
        let mut m = vec![0u8; 12];
        m[0..2].copy_from_slice(&id.to_be_bytes());
        m[2] = 0x80 | 0x01; // QR + RD echo
        m[3] = 0;
        m[4..6].copy_from_slice(&1u16.to_be_bytes());
        m[6..8].copy_from_slice(&(answers.len() as u16).to_be_bytes());
        // question echo (labels + root + A/IN)
        let mut qlabels = vec![4];
        qlabels.extend_from_slice(qname);
        qlabels.push(0);
        m.extend_from_slice(&qlabels);
        m.extend_from_slice(&[0, 1, 0, 1]);
        for a in answers {
            m.push(0xC0); m.push(12); // pointer to question name
            m.extend_from_slice(&[0, 1, 0, 1]); // A IN
            m.extend_from_slice(&60u32.to_be_bytes());
            m.extend_from_slice(&4u16.to_be_bytes());
            m.extend_from_slice(a);
        }
        m
    }

    #[test]
    fn query_roundtrip_and_answer() {
        let mut r = Resolver::new();
        r.set_rng_seed(7);
        let mut ev = EventSink::new();
        let id = r.query(0, b"test.veridian", [10, 1, 2, 53], 40912).unwrap();
        r.poll(0, &mut ev);
        let q = r.take_outbox().expect("query queued");
        assert_eq!(&q.bytes[12..26], b"\x04test\x08veridian\x00");
        // Foreign id ignored.
        r.on_packet(1, &reply(id.wrapping_add(1), b"test", &[[1, 2, 3, 4]]), &mut ev);
        assert_eq!(r.state, DnsState::InFlight);
        // Wrong qname echo → malformed.
        r.on_packet(1, &reply(id, b"other", &[[1, 2, 3, 4]]), &mut ev);
        assert!(r.malformed >= 1);
        // Correct reply (compression pointer in the answer).
        r.on_packet(1, &reply(id, b"test", &[[10, 1, 2, 53]]), &mut ev);
        assert_eq!(r.state, DnsState::Answered);
        let a = r.take_answer(0).unwrap();
        assert_eq!(a.addr, [10, 1, 2, 53]);
        assert_eq!(a.id, id);
    }

    #[test]
    fn timeout_fails_after_budget() {
        let mut r = Resolver::new();
        let mut ev = EventSink::new();
        r.query(0, b"x.test", [10, 1, 2, 53], 40913).unwrap();
        let mut t = 0;
        let mut failed = false;
        for _ in 0..(limits::DNS_RETRIES + 4) {
            r.poll(t, &mut ev);
            let _ = r.take_outbox();
            t += limits::DNS_RETRY_MS;
            if r.state == DnsState::Failed {
                failed = true;
            }
        }
        assert!(failed);
        assert!(ev.iter().any(|e| matches!(e, Event::DnsFailed { .. })));
    }

    #[test]
    fn name_encoding_bounds() {
        let mut r = Resolver::new();
        assert!(r.query(0, b"", [1, 1, 1, 1], 1).is_err());
        assert!(r.query(0, &[b'a'; 300], [1, 1, 1, 1], 1).is_err());
        // Label > 63 chars.
        let mut long = [b'a'; 70];
        long[69] = b'.';
        assert!(r.query(0, &long, [1, 1, 1, 1], 1).is_err());
        // Empty interior label.
        assert!(r.query(0, b"a..b", [1, 1, 1, 1], 1).is_err());
    }

    #[test]
    fn pointer_loop_rejected() {
        // A name made of a self-referencing pointer must be refused.
        let mut m = vec![0u8; 32];
        m[0..2].copy_from_slice(&1u16.to_be_bytes());
        m[2] = 0x81;
        m[6..8].copy_from_slice(&1u16.to_be_bytes());
        m[12] = 0xC0;
        m[13] = 12; // points at itself
        let mut off = 12usize;
        assert_eq!(skip_name(&m, &mut off), Err(()));
    }
}
