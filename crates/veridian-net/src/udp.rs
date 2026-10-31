//! Bounded UDP socket table: fixed slots, per-socket receive rings in
//! datagram units (length-prefixed), duplicate-bind refusal, and a
//! drop-newest policy when a ring fills.

use crate::limits;

#[derive(Debug, Clone, Copy)]
struct Slot {
    port: u16,
    /// Ring storage, length-prefixed datagrams: [len u16][src_ip 4][src_port u16][bytes].
    ring: [u8; limits::UDP_RECV_RING],
    head: usize, // read offset
    len: usize,  // bytes stored (contiguous; compacted on read)
    live: bool,
}

impl Slot {
    const fn new() -> Self {
        Self {
            port: 0,
            ring: [0; limits::UDP_RECV_RING],
            head: 0,
            len: 0,
            live: false,
        }
    }
}

/// One datagram unit in the ring: 8-byte header + payload.
const UNIT_HDR: usize = 8;

pub struct UdpTable {
    slots: [Slot; limits::UDP_SOCKETS_MAX],
    pub datagrams_dropped: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UdpError {
    TableFull,
    PortInUse,
    NoSuchSlot,
    TooLarge,
}

impl UdpTable {
    pub const fn new() -> Self {
        Self {
            slots: [Slot::new(); limits::UDP_SOCKETS_MAX],
            datagrams_dropped: 0,
        }
    }

    pub fn bind(&mut self, port: u16) -> Result<usize, &'static str> {
        if port == limits::DHCP_CLIENT_PORT {
            return Err("reserved port");
        }
        if self.slots.iter().any(|s| s.live && s.port == port) {
            return Err("port in use");
        }
        match self.slots.iter().position(|s| !s.live) {
            Some(i) => {
                self.slots[i] = Slot { port, live: true, ..Slot::new() };
                Ok(i)
            }
            None => Err("table full"),
        }
    }

    pub fn unbind(&mut self, slot: usize) {
        if let Some(s) = self.slots.get_mut(slot) {
            *s = Slot::new();
        }
    }

    pub fn port_of(&self, slot: usize) -> Result<u16, &'static str> {
        match self.slots.get(slot) {
            Some(s) if s.live => Ok(s.port),
            _ => Err("no such slot"),
        }
    }

    pub fn is_live(&self, slot: usize) -> bool {
        self.slots.get(slot).map_or(false, |s| s.live)
    }

    /// Deliver one datagram (already validated). The ring stores a
    /// unit; drop-newest when the ring cannot fit the whole datagram.
    pub fn on_packet(
        &mut self,
        from: ([u8; 4], u16),
        dst_port: u16,
        payload: &[u8],
    ) -> Result<usize, UdpError> {
        let Some(idx) = self.slots.iter().position(|s| s.live && s.port == dst_port) else {
            return Err(UdpError::NoSuchSlot); // unbound port: counted by caller
        };
        let unit = UNIT_HDR + payload.len();
        let s = &mut self.slots[idx];
        if s.head > 0 && s.head + s.len + unit > limits::UDP_RECV_RING {
            // Compact first (cheap memmove on a small ring).
            s.ring.copy_within(s.head..s.head + s.len, 0);
            s.head = 0;
        }
        if s.len + unit > limits::UDP_RECV_RING {
            self.datagrams_dropped += 1;
            return Err(UdpError::TooLarge);
        }
        let base = s.head + s.len;
        s.ring[base..base + 2].copy_from_slice(&(payload.len() as u16).to_be_bytes());
        s.ring[base + 2..base + 6].copy_from_slice(&from.0);
        s.ring[base + 6..base + 8].copy_from_slice(&from.1.to_be_bytes());
        s.ring[base + UNIT_HDR..base + unit].copy_from_slice(payload);
        s.len += unit;
        Ok(idx)
    }

    /// Take one datagram (FIFO). Returns (src_ip, src_port, n_copied).
    pub fn recv(&mut self, slot: usize, out: &mut [u8]) -> Option<([u8; 4], u16, usize)> {
        let s = self.slots.get_mut(slot)?;
        if !s.live || s.len == 0 {
            return None;
        }
        let base = s.head;
        let plen = u16::from_be_bytes([s.ring[base], s.ring[base + 1]]) as usize;
        let mut ip = [0u8; 4];
        ip.copy_from_slice(&s.ring[base + 2..base + 6]);
        let port = u16::from_be_bytes([s.ring[base + 6], s.ring[base + 7]]);
        let n = plen.min(out.len());
        out[..n].copy_from_slice(&s.ring[base + UNIT_HDR..base + UNIT_HDR + n]);
        let unit = UNIT_HDR + plen;
        s.head += unit;
        s.len -= unit;
        if s.len == 0 {
            s.head = 0;
        }
        Some((ip, port, n))
    }

    /// Readable datagram count (service status surface).
    pub fn pending(&self, slot: usize) -> usize {
        match self.slots.get(slot) {
            Some(s) if s.live => {
                let mut n = 0;
                let mut off = s.head;
                let end = s.head + s.len;
                while off < end {
                    let plen = u16::from_be_bytes([s.ring[off], s.ring[off + 1]]) as usize;
                    off += UNIT_HDR + plen;
                    n += 1;
                }
                n
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_refuses_duplicates_and_full_table() {
        let mut t = UdpTable::new();
        let a = t.bind(5000).unwrap();
        assert!(t.bind(5000).is_err());
        assert_eq!(a, 0);
        let mut ports = 0;
        for p in 5001..5001 + limits::UDP_SOCKETS_MAX + 2 {
            if t.bind(p).is_err() {
                ports = p;
                break;
            }
        }
        // The table filled exactly at UDP_SOCKETS_MAX live slots.
        let live = t.slots.iter().filter(|s| s.live).count();
        assert_eq!(live, limits::UDP_SOCKETS_MAX);
        assert!(t.bind(ports).is_err());
    }

    #[test]
    fn deliver_fifo_and_drain() {
        let mut t = UdpTable::new();
        let s = t.bind(7000).unwrap();
        assert_eq!(
            t.on_packet(([10, 1, 2, 9], 7), 7000, b"first").unwrap(),
            s
        );
        assert_eq!(t.on_packet(([10, 1, 2, 9], 8), 7000, b"second").unwrap(), s);
        assert_eq!(t.pending(s), 2);
        let mut buf = [0u8; 64];
        let (ip, port, n) = t.recv(s, &mut buf).unwrap();
        assert_eq!(ip, [10, 1, 2, 9]);
        assert_eq!(port, 7);
        assert_eq!(&buf[..n], b"first");
        let (_, p2, n2) = t.recv(s, &mut buf).unwrap();
        assert_eq!(p2, 8);
        assert_eq!(&buf[..n2], b"second");
        assert!(t.recv(s, &mut buf).is_none());
    }

    #[test]
    fn drop_newest_on_ring_overflow() {
        let mut t = UdpTable::new();
        let s = t.bind(7100).unwrap();
        // Fill the ring: 2048 / (8 + 900) → 2 fit, 3rd partially drops.
        let big = [0xABu8; 900];
        assert!(t.on_packet(([1, 1, 1, 1], 1), 7100, &big).is_ok());
        assert!(t.on_packet(([1, 1, 1, 1], 1), 7100, &big).is_ok());
        assert!(matches!(
            t.on_packet(([1, 1, 1, 1], 1), 7100, &big),
            Err(UdpError::TooLarge)
        ));
        assert_eq!(t.datagrams_dropped, 1);
        assert_eq!(t.pending(s), 2);
    }

    #[test]
    fn unbind_frees_and_port_reusable() {
        let mut t = UdpTable::new();
        let s = t.bind(7200).unwrap();
        t.unbind(s);
        assert!(!t.is_live(s));
        assert!(t.bind(7200).is_ok());
    }
}
